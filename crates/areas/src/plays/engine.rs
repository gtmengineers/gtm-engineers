//! Plays (Node `plays/engine.ts`): a trigger, steps and destinations. Each run builds a table: rows come from the
//! trigger (a search, a segment, a webhook, a CSV, engagers), steps are its columns, and when the cells finish the run
//! writes back to Audiences and sends results on. Drafts are tested on 10 records; only a published version runs live.

use super::{audiences, templates};
use gtm_db::effects;
use gtm_engine::{runs, tables, template as tpl};
use serde_json::{Map, Value, json};
use sqlx::{PgPool, Row};
use std::collections::HashSet;

#[derive(Debug)]
pub enum Error {
    Db(sqlx::Error),
    /// Words the person (or the AI) is shown.
    Say(String),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Db(e) => e.fmt(f),
            Error::Say(s) => f.write_str(s),
        }
    }
}
impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        Error::Db(e)
    }
}
impl From<gtm_engine::Error> for Error {
    fn from(e: gtm_engine::Error) -> Self {
        match e {
            gtm_engine::Error::Database(d) => Error::Db(d),
            other => Error::Say(other.to_string()),
        }
    }
}
pub type Result<T> = std::result::Result<T, Error>;
fn say<T>(s: &str) -> Result<T> {
    Err(Error::Say(s.into()))
}

const DAY: i64 = 86_400;
fn every_secs(e: &Value) -> Option<i64> {
    match e.as_str()? {
        "daily" => Some(DAY),
        "weekly" => Some(7 * DAY),
        "monthly" => Some(30 * DAY),
        _ => None,
    }
}

/// A play row as JSON (the columns Node's `select *` gives the screens and tools).
pub async fn get_play(db: &PgPool, id: &str) -> Result<Value> {
    let v: Option<Value> =
        sqlx::query_scalar("select to_jsonb(p) from plays p where id::text = $1")
            .bind(id)
            .fetch_optional(db)
            .await?;
    v.ok_or_else(|| Error::Say("Play not found".into()))
}

/// The ICP answers from Outbound setup, as the template fields they fill.
pub fn icp_inputs(icp: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    let list = |k: &str| icp[k].as_array().filter(|a| !a.is_empty()).cloned();
    if let Some(i) = list("industries") {
        let words: Vec<String> = i
            .iter()
            .map(|x| x.as_str().map_or_else(|| x.to_string(), str::to_owned))
            .collect();
        out.insert("industry".into(), json!(words.join(" or ")));
    }
    if icp.get("employees_min").is_some() {
        out.insert("employees_min".into(), icp["employees_min"].clone());
        out.insert(
            "employees_max".into(),
            if icp["employees_max"].is_null() {
                json!(100_000)
            } else {
                icp["employees_max"].clone()
            },
        );
    }
    if let Some(c) = list("countries") {
        out.insert("countries".into(), json!(c));
    }
    if let Some(t) = list("titles") {
        out.insert("personas".into(), json!(t));
    }
    if let Some(n) = list("never") {
        out.insert("exclusions".into(), json!(n));
    }
    out
}

/// Customers and do-not-contact companies and people: cold plays never reach them.
pub async fn excluded(db: &PgPool, ws: &str) -> Result<HashSet<String>> {
    let rows: Vec<Option<String>> = sqlx::query_scalar(
        "select coalesce(attrs->>'domain', key) from entities where workspace_id::text = $1 and kind = 'company' and (attrs->>'customer' = 'yes' or attrs->>'dnc' = 'yes')
         union all select attrs->>'email' from entities where workspace_id::text = $1 and kind = 'person' and attrs->>'dnc' = 'yes'",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .flatten()
        .filter(|x| !x.is_empty())
        .map(|x| x.to_lowercase())
        .collect())
}

/// A draft play that already knows who the client sells to (setup), so it only asks what's specific to it.
pub async fn create_play(
    db: &PgPool,
    ws: &str,
    template: &str,
    name: Option<&str>,
    answers: &Map<String, Value>,
) -> Result<Value> {
    let Some(t) = templates::get(template) else {
        return say("No such play");
    };
    let id: String = sqlx::query_scalar("insert into plays (workspace_id, name, template, trigger, spec) values ($1::uuid, $2, $3, $4, '{}') returning id::text")
        .bind(ws)
        .bind(name.unwrap_or(&t.name))
        .bind(&t.key)
        .bind(&t.trigger)
        .fetch_one(db)
        .await?;
    // Who it's for: plays that search by who (industry, size, country) start on the first ICP; plays whose
    // source already decides who (a post's engagers, a CSV, a segment, a webhook) start "Not tied to an ICP".
    use crate::outbound::icp_pick::{NO_ICP, icp_by_id, resolve_icp};
    let searches = t.questions.iter().any(|q| {
        ["industry", "employees", "countries"].contains(&q["field"].as_str().unwrap_or(""))
    });
    let icp_id: String = match answers.get("icp_id").filter(|v| !v.is_null()) {
        Some(v) => crate::toolkit::js::string(v),
        None if searches => resolve_icp(db, ws, None)
            .await
            .map_err(|e| Error::Say(e.to_string()))?
            .map_or_else(
                || NO_ICP.to_owned(),
                |r| crate::toolkit::js::string(&r["id"]),
            ),
        None => NO_ICP.to_owned(),
    };
    let icp = if icp_id == NO_ICP {
        None
    } else {
        icp_by_id(db, ws, &icp_id)
            .await
            .map_err(|e| Error::Say(e.to_string()))?
    };
    let mut known = icp_inputs(&icp.map_or_else(|| json!({}), |r| r["fields"].clone()));
    known.extend(answers.clone());
    known.insert("icp_id".into(), json!(icp_id));
    let mut fields: HashSet<String> = HashSet::from(["exclusions".to_owned(), "icp_id".to_owned()]);
    for q in &t.questions {
        match q["field"].as_str().unwrap_or("") {
            "employees" => {
                fields.insert("employees_min".into());
                fields.insert("employees_max".into());
            }
            f => {
                fields.insert(f.into());
            }
        }
    }
    let patch: Map<String, Value> = known
        .into_iter()
        .filter(|(k, _)| fields.contains(k))
        .collect();
    if patch.is_empty() {
        return get_play(db, &id).await;
    }
    Ok(super::answers::set_answers(db, &id, patch)
        .await
        .map_err(|e| Error::Say(e.to_string()))?
        .0)
}

/// The next question the play still needs answered, or None when its steps can be built.
pub fn next_question(play: &Value) -> Option<Value> {
    let t = templates::get(play["template"].as_str().unwrap_or(""))?;
    let a = &play["inputs"];
    t.questions
        .iter()
        .find(|q| {
            let f = q["field"].as_str().unwrap_or("");
            if f == "employees" {
                a.get("employees_min").is_none()
            } else {
                a.get(f).is_none()
            }
        })
        .cloned()
}

/// Saves answers; when every question is answered the steps are (re)built from the template.
/// Returns the play, whether it is ready, and the summary when it is.
pub async fn set_inputs(
    db: &PgPool,
    id: &str,
    mut patch: Map<String, Value>,
) -> Result<(Value, bool, Option<String>)> {
    let play = get_play(db, id).await?;
    let ws = play["workspace_id"].as_str().unwrap_or("").to_owned();
    let Some(t) = templates::get(play["template"].as_str().unwrap_or("")) else {
        return say("No such play");
    };
    // A segment given by name becomes the play's trigger list; "All …" means every record.
    if let Some(name) = patch
        .get("segment")
        .and_then(Value::as_str)
        .map(str::to_owned)
    {
        let segs = audiences::list_segments(db, &ws).await?;
        let want = name.to_lowercase();
        let found = segs
            .iter()
            .filter(|s| s["kind"] == t.entity.as_str())
            .find(|s| s["name"].as_str().map(str::to_lowercase).as_deref() == Some(want.as_str()))
            .or_else(|| {
                want.starts_with("all ")
                    .then(|| {
                        segs.iter()
                            .filter(|s| s["kind"] == t.entity.as_str())
                            .find(|s| s["filters"].as_array().is_none_or(Vec::is_empty))
                    })
                    .flatten()
            })
            .cloned();
        let seg = match found {
            Some(s) => s,
            None => audiences::create_segment(db, &ws, &t.entity, &name, &json!([])).await?,
        };
        let mut trig = patch
            .get("trigger")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        trig.insert("segment_id".into(), seg["id"].clone());
        patch.insert("trigger".into(), Value::Object(trig));
    }
    let mut inputs = play["inputs"].as_object().cloned().unwrap_or_default();
    inputs.extend(patch.clone());
    let inputs = Value::Object(inputs);
    let mut probe = play.clone();
    probe["inputs"] = inputs.clone();
    let ready = next_question(&probe).is_none();
    // Steps edited on the canvas are kept: answers change the trigger, not the steps built by hand.
    let edited = tpl::is_truthy(&play["inputs"]["_edited"]);
    let spec = if ready && t.key != "custom" && !edited {
        templates::build(&t.key, &inputs).map_err(Error::Say)?
    } else {
        play["spec"].clone()
    };
    let mut trigger = play["trigger"].as_object().cloned().unwrap_or_default();
    if let Some(p) = patch.get("trigger").and_then(Value::as_object) {
        trigger.extend(p.clone());
    }
    sqlx::query("update plays set inputs = $2, spec = $3, trigger = $4, updated_at = now() where id::text = $1")
        .bind(id)
        .bind(&inputs)
        .bind(&spec)
        .bind(Value::Object(trigger))
        .execute(db)
        .await?;
    let summary = if ready {
        Some(templates::summary(&t.key, &inputs).map_err(Error::Say)?)
    } else {
        None
    };
    Ok((get_play(db, id).await?, ready, summary))
}

pub async fn update_play(
    db: &PgPool,
    id: &str,
    name: Option<&str>,
    trigger: Option<&Value>,
    spec: Option<&Value>,
) -> Result<Value> {
    let p = get_play(db, id).await?;
    sqlx::query("update plays set name = $2, trigger = $3, spec = $4, updated_at = now() where id::text = $1")
        .bind(id)
        .bind(name.map_or_else(|| p["name"].clone(), |n| json!(n)).as_str())
        .bind(trigger.unwrap_or(&p["trigger"]))
        .bind(spec.unwrap_or(&p["spec"]))
        .execute(db)
        .await?;
    get_play(db, id).await
}

fn has_columns(spec: &Value) -> bool {
    spec["columns"].as_array().is_some_and(|c| !c.is_empty())
}

/// Review 1: the person approves the play; this version is what runs live from now on.
pub async fn publish_play(db: &PgPool, id: &str, version_name: Option<&str>) -> Result<Value> {
    let p = get_play(db, id).await?;
    if !has_columns(&p["spec"]) {
        return say("Answer the play's questions first");
    }
    let version = p["version"].as_i64().unwrap_or(0) + 1;
    let trig = &p["trigger"];
    let next = ["schedule", "segment"]
        .contains(&trig["type"].as_str().unwrap_or(""))
        .then(|| {
            chrono::Utc::now()
                + chrono::Duration::seconds(every_secs(&trig["every"]).unwrap_or(DAY))
        });
    let name = version_name
        .filter(|n| !n.is_empty())
        .map_or_else(|| format!("Version {version}"), str::to_owned);
    sqlx::query("insert into play_versions (play_id, version, name, spec, trigger) values ($1::uuid, $2, $3, $4, $5)")
        .bind(id)
        .bind(i32::try_from(version).unwrap_or(i32::MAX))
        .bind(name)
        .bind(&p["spec"])
        .bind(trig)
        .execute(db)
        .await?;
    sqlx::query("update plays set status = 'live', version = $2, live_spec = spec, live_trigger = trigger, next_run_at = $3, updated_at = now() where id::text = $1")
        .bind(id)
        .bind(i32::try_from(version).unwrap_or(i32::MAX))
        .bind(next)
        .execute(db)
        .await?;
    get_play(db, id).await
}

pub async fn set_status(db: &PgPool, id: &str, status: &str) -> Result<Value> {
    let p = get_play(db, id).await?;
    if status == "live" && p["live_spec"].is_null() {
        return say("Publish the play first");
    }
    sqlx::query("update plays set status = $2, updated_at = now() where id::text = $1")
        .bind(id)
        .bind(status)
        .execute(db)
        .await?;
    get_play(db, id).await
}

fn domain_of(site: &str) -> String {
    let s = site
        .strip_prefix("https://")
        .or_else(|| site.strip_prefix("http://"))
        .unwrap_or(site);
    let s = s.strip_prefix("www.").unwrap_or(s);
    s.split('/').next().unwrap_or("").to_lowercase()
}

/// Inputs from webhooks and CSVs arrive with whatever names the sender used.
pub fn normalize_input(entity: &str, row: &Value) -> Value {
    let mut r = Map::new();
    for (k, v) in row.as_object().into_iter().flatten() {
        let key: String = k
            .trim()
            .to_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .collect::<Vec<_>>()
            .join("_");
        // Node collapses each run of other characters into one "_".
        let mut collapsed = String::new();
        for ch in key.chars() {
            if !(ch == '_' && collapsed.ends_with('_')) {
                collapsed.push(ch);
            }
        }
        r.insert(collapsed, v.clone());
    }
    let site = ["domain", "website", "company_website", "url"]
        .iter()
        .find_map(|k| r.get(*k).filter(|v| !v.is_null()).cloned());
    if let Some(s) = site.filter(|s| s.as_str() != Some("") && s != &json!(0) && s != &json!(false))
    {
        let s = s.as_str().map_or_else(|| s.to_string(), str::to_owned);
        r.insert("domain".into(), json!(domain_of(&s)));
    }
    let has_domain = r.get("domain").is_some_and(|d| {
        d.as_str().is_some_and(|s| !s.is_empty()) || (!d.is_null() && !d.is_string())
    });
    if !has_domain
        && let Some(e) = r
            .get("email")
            .and_then(Value::as_str)
            .filter(|e| e.contains('@'))
    {
        let d = e.split('@').nth(1).unwrap_or("").to_lowercase();
        r.insert("domain".into(), json!(d));
    }

    if entity == "person" && r.get("full_name").is_none_or(Value::is_null) {
        let v = r
            .get("name")
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or_else(|| {
                let parts: Vec<String> = ["first_name", "last_name"]
                    .iter()
                    .filter_map(|k| r.get(*k))
                    .filter(|v| tpl::is_truthy(v))
                    .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
                    .collect();
                json!(parts.join(" "))
            });
        r.insert("full_name".into(), v);
    }
    let company_set = r.get("company").is_some_and(tpl::is_truthy);
    if !company_set && let Some(d) = r.get("domain").filter(|d| tpl::is_truthy(d)) {
        let d = d.as_str().map_or_else(|| d.to_string(), str::to_owned);
        let first = d.split('.').next().unwrap_or("");
        let mut c = first.chars();
        let name = c
            .next()
            .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
            .unwrap_or_default();
        r.insert("company".into(), json!(name));
    }

    for k in [
        "website",
        "company_website",
        "url",
        "name",
        "first_name",
        "last_name",
    ] {
        r.remove(k);
    }
    Value::Object(r)
}

/// Starts a run: a test of the draft on up to 10 records, or the live version.
pub async fn start_run(
    db: &PgPool,
    id: &str,
    test: bool,
    trigger: &str,
    rows: Option<Vec<Value>>,
) -> Result<Value> {
    let p = get_play(db, id).await?;
    let ws = p["workspace_id"].as_str().unwrap_or("").to_owned();
    let spec = if test { &p["spec"] } else { &p["live_spec"] };
    let trig = if test {
        &p["trigger"]
    } else {
        &p["live_trigger"]
    };
    if !has_columns(spec) {
        return say(if test {
            "Answer the play's questions first"
        } else {
            "Publish the play first"
        });
    }
    if !test && p["status"] != "live" {
        return say("The play is paused");
    }
    let entity = spec["entity"].as_str().unwrap_or("company");
    let run: String = sqlx::query_scalar("insert into play_runs (play_id, version, test, trigger) values ($1::uuid, $2, $3, $4) returning id::text")
        .bind(id)
        .bind(if test { 0 } else { i32::try_from(p["version"].as_i64().unwrap_or(0)).unwrap_or(0) })
        .bind(test)
        .bind(if test { "test" } else { trigger })
        .fetch_one(db)
        .await?;
    let stamp = chrono::Utc::now().format("%b %-d").to_string();
    let name = format!(
        "{} · {stamp}{}",
        p["name"].as_str().unwrap_or(""),
        if test { " · test" } else { "" }
    );
    let table = tables::create_table(db, &ws, &name, entity)
        .await?
        .to_string();
    sqlx::query("update tables set play_run_id = $2::uuid where id::text = $1")
        .bind(&table)
        .bind(&run)
        .execute(db)
        .await?;
    sqlx::query("update play_runs set table_id = $2::uuid where id::text = $1")
        .bind(&run)
        .bind(&table)
        .execute(db)
        .await?;

    // A test is a few rows; a run is every row given.
    let cap = if test { 10 } else { usize::MAX };
    let mut added: i64 = 0;
    let mut note: Option<String> = None;
    match spec["source"]["type"].as_str() {
        Some("engagers") => {
            // Social engagers: today's net-new people who engaged with the watched accounts, within the admin's caps.
            let pull = super::engagers::pull_engagers(
                db,
                &ws,
                id,
                &spec["source"],
                test,
                chrono::Utc::now(),
            )
            .await?;
            note = Some(pull.note.clone());
            let skip = excluded(db, &ws).await?;
            let low = |v: &Value| v.as_str().map(str::to_lowercase).filter(|x| !x.is_empty());
            let rows: Vec<Value> = pull
                .rows
                .iter()
                .filter(|r| {
                    !low(&r["domain"]).is_some_and(|d| skip.contains(&d))
                        && !low(&r["linkedin"]).is_some_and(|l| skip.contains(&l))
                })
                .map(|r| normalize_input(entity, r))
                .collect();
            if !rows.is_empty() {
                added =
                    i64::try_from(tables::add_rows(db, &table, &rows, trigger).await?).unwrap_or(0);
            }
            sqlx::query("update play_runs set summary = coalesce(summary, '{}'::jsonb) || $2 where id::text = $1")
                .bind(&run)
                .bind(json!({ "source": pull.stats, "note": pull.note }))
                .execute(db)
                .await?;
        }
        Some("search") => {
            let limit = if test {
                10
            } else {
                spec["source"]["limit"]
                    .as_f64()
                    .filter(|l| *l >= 0.)
                    .map_or(25, |l| l as u64)
            };
            let r = crate::outbound::search_into::search_into_table(
                db,
                &table,
                &spec["source"]["search"],
                Some(limit),
            )
            .await?;
            added = r["added"].as_i64().unwrap_or(0);
            // Everything the list is short of, in one note.
            let mut said: Vec<String> = vec![];
            if !test && limit > 100 && added < i64::try_from(limit).unwrap_or(i64::MAX) {
                let why = if r["stopped"] == true {
                    "the search stopped working"
                } else if r["source"] == "job posts" {
                    "each job post search gives 200 posts at most"
                } else {
                    "no more fit"
                };
                said.push(format!("Found {added} of {limit}: {why}"));
            }
            if let Some(n) = r["not_searched"].as_array() {
                let n: Vec<&str> = n.iter().filter_map(Value::as_str).collect();
                said.push(format!("Not searched: {}", n.join(" · ")));
            }
            if !said.is_empty() {
                note = Some(said.join(". "));
                sqlx::query("update play_runs set summary = coalesce(summary, '{}'::jsonb) || $2 where id::text = $1")
                    .bind(&run)
                    .bind(json!({ "note": note }))
                    .execute(db)
                    .await?;
            }
            let skip: Vec<String> = excluded(db, &ws).await?.into_iter().collect();
            if !skip.is_empty() {
                let n = sqlx::query("delete from rows where table_id::text = $1 and lower(data->>'domain') = any($2)").bind(&table).bind(&skip).execute(db).await?;
                added -= i64::try_from(n.rows_affected()).unwrap_or(0);
            }
        }
        _ => {
            let mut rows = rows;
            if rows.is_none()
                && trig["type"] == "segment"
                && let Some(seg) = trig["segment_id"].as_str()
            {
                let (s, m) = audiences::segment_members(db, seg).await?;
                let mut members = m.rows;
                if trig["only_new"] == true && !test {
                    let seen: HashSet<String> = sqlx::query_scalar::<_, String>("select entity_id::text from segment_seen where segment_id::text = $1 and play_id::text = $2")
                            .bind(seg)
                            .bind(id)
                            .fetch_all(db)
                            .await?
                            .into_iter()
                            .collect();
                    members.retain(|r| !seen.contains(r["id"].as_str().unwrap_or("")));
                    for r in &members {
                        sqlx::query("insert into segment_seen (segment_id, play_id, entity_id) values ($1::uuid, $2::uuid, $3::uuid) on conflict do nothing")
                                .bind(seg)
                                .bind(id)
                                .bind(r["id"].as_str())
                                .execute(db)
                                .await?;
                    }
                }
                let kind = s["kind"].as_str().unwrap_or("company").to_owned();
                rows = Some(
                    members
                        .iter()
                        .map(|r| audiences::as_input_row(&kind, r))
                        .collect(),
                );
            }

            let rows: Vec<Value> = rows
                .unwrap_or_default()
                .iter()
                .take(cap)
                .map(|r| normalize_input(entity, r))
                .collect();
            if !rows.is_empty() {
                added =
                    i64::try_from(tables::add_rows(db, &table, &rows, trigger).await?).unwrap_or(0);
            }
        }
    }
    sqlx::query("update play_runs set records_in = $2 where id::text = $1")
        .bind(&run)
        .bind(i32::try_from(added).unwrap_or(0))
        .execute(db)
        .await?;
    if added <= 0 {
        let summary = json!({ "note": note.unwrap_or_else(|| "No records came in".into()) });
        sqlx::query("update play_runs set status = 'done', finished_at = now(), summary = coalesce(summary, '{}'::jsonb) || $2 where id::text = $1")
            .bind(&run)
            .bind(summary)
            .execute(db)
            .await?;
        return Ok(json!({ "run_id": run, "table_id": table, "records": 0 }));
    }
    let mut keys = vec![];
    for col in spec["columns"].as_array().into_iter().flatten() {
        let c: tables::ColumnSpec =
            serde_json::from_value(col.clone()).map_err(|e| Error::Say(e.to_string()))?;
        keys.push(c.key.clone());
        tables::add_column(db, &table, &c).await?;
    }
    runs::create_run(db, &table, &keys, "play", None, false).await?;
    Ok(json!({ "run_id": run, "table_id": table, "records": added }))
}

/// Every minute: start live plays whose schedule is due.
pub async fn tick_plays(db: &PgPool, now: chrono::DateTime<chrono::Utc>) -> Result<Vec<Value>> {
    let due = sqlx::query("select id::text as id, live_trigger from plays where status = 'live' and next_run_at is not null and next_run_at <= $1")
        .bind(now)
        .fetch_all(db)
        .await?;
    let mut started = vec![];
    for p in due {
        let id: String = p.get("id");
        let trig: Option<Value> = p.get("live_trigger");
        let trig = trig.unwrap_or(Value::Null);
        let next = now + chrono::Duration::seconds(every_secs(&trig["every"]).unwrap_or(DAY));
        sqlx::query("update plays set next_run_at = $2 where id::text = $1")
            .bind(&id)
            .bind(next)
            .execute(db)
            .await?;
        let kind = if trig["type"] == "segment" {
            "segment"
        } else {
            "schedule"
        };
        match start_run(db, &id, false, kind, None).await {
            Ok(r) => started.push(r),
            Err(e) => eprintln!("Play run failed to start {id}: {e}"),
        }
    }
    Ok(started)
}

pub async fn list_plays(db: &PgPool, ws: &str) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(
        "select to_jsonb(x) from (select p.id, p.name, p.template, p.status, p.trigger, p.live_trigger, p.version, p.next_run_at, p.updated_at,
                r.created_at as last_run_at, r.status as last_run_status, r.records_in as last_records, r.test as last_run_test, r.summary as last_summary, r.table_id as last_table_id,
                (select s.name from segments s where s.id::text = coalesce(p.live_trigger, p.trigger)->>'segment_id') as segment_name
           from plays p left join lateral (select * from play_runs where play_id = p.id order by created_at desc limit 1) r on true
          where p.workspace_id::text = $1 order by p.updated_at desc) x",
    )
    .bind(ws)
    .fetch_all(db)
    .await?)
}

pub async fn play_runs(db: &PgPool, id: &str) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(
        "select to_jsonb(x) from (select id, version, test, trigger, table_id, status, records_in, summary, created_at, finished_at
           from play_runs where play_id::text = $1 order by created_at desc limit 50) x",
    )
    .bind(id)
    .fetch_all(db)
    .await?)
}

pub fn trigger_label(t: &Value, template: Option<&str>) -> String {
    if !t.is_object() {
        return String::new();
    }
    let span = |e: &Value| match e.as_str() {
        Some("daily") => "day",
        Some("monthly") => "month",
        _ => "week",
    };
    match t["type"].as_str().unwrap_or("") {
        "manual" => "Run when you start it".into(),
        "csv" => "When you upload a CSV".into(),
        "webhook" => match template {
            Some("precall") => "When a meeting is booked".into(),
            Some("inbound") => "When a form is filled".into(),
            Some("visitors") => "When a visitor is identified".into(),
            _ => "When a form is filled or a meeting is booked".into(),
        },
        "schedule" => format!("Every {}", span(&t["every"])),
        _ => {
            if t["only_new"] == true {
                "New members of a segment".into()
            } else {
                format!("Every {} over a segment", span(&t["every"]))
            }
        }
    }
}

/// Where results go (Slack, the CRM, a webhook): the client's own tools, sent through the destinations module.
pub trait Destinations: Send + Sync {
    fn slack<'a>(
        &'a self,
        ws: &'a str,
        channel: &'a str,
        text: &'a str,
    ) -> BoxFut<'a, std::result::Result<String, String>>;
    fn crm<'a>(
        &'a self,
        ws: &'a str,
        app: &'a str,
        people: Vec<Value>,
    ) -> BoxFut<'a, std::result::Result<String, String>>;
    fn webhook<'a>(
        &'a self,
        url: &'a str,
        payload: Value,
    ) -> BoxFut<'a, std::result::Result<String, String>>;
}
pub type BoxFut<'a, T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + Send + 'a>>;

async fn matching(
    db: &PgPool,
    table: &str,
    when: Option<&str>,
) -> Result<Vec<(String, gtm_engine::RowValues)>> {
    let ids: Vec<String> =
        sqlx::query_scalar("select id::text from rows where table_id::text = $1 order by position")
            .bind(table)
            .fetch_all(db)
            .await?;
    let mut out = vec![];
    for id in ids {
        let values = tables::row_values(db, &id).await?;
        if tpl::truthy(when, &values) {
            out.push((id, values));
        }
    }
    Ok(out)
}

fn line_for_json(v: &Value) -> String {
    line_for(&v.as_object().cloned().unwrap_or_default())
}
fn line_for(v: &gtm_engine::RowValues) -> String {
    let v = Value::Object(v.clone());
    let g = |path: &str| {
        tpl::lookup(&v, path)
            .filter(|x| tpl::is_truthy(x))
            .map(|x| x.as_str().map_or_else(|| x.to_string(), str::to_owned))
    };
    [
        g("company").or_else(|| g("full_name")),
        g("contact.name"),
        g("route.label").or_else(|| g("tier.label")),
        g("email.email"),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ")
}

/// When a play run's cells are done: write back, send on, summarize. Lines for the run report, or None for tables
/// that aren't a play run (or a run already finished).
pub async fn finish_play_run(
    db: &PgPool,
    out: &dyn Destinations,
    table: &str,
) -> Result<Option<Vec<String>>> {
    let t = sqlx::query(
        "select play_run_id::text as run, workspace_id::text as ws from tables where id::text = $1",
    )
    .bind(table)
    .fetch_optional(db)
    .await?;
    let Some(t) = t else { return Ok(None) };
    let (Some(run_id), ws): (Option<String>, String) = (t.get("run"), t.get("ws")) else {
        return Ok(None);
    };
    let run: Value = sqlx::query_scalar(
        "select jsonb_build_object('status', r.status, 'test', r.test, 'name', p.name, 'spec', p.spec, 'live_spec', p.live_spec)
           from play_runs r join plays p on p.id = r.play_id where r.id::text = $1",
    )
    .bind(&run_id)
    .fetch_one(db)
    .await?;
    if run["status"] != "running" {
        return Ok(None);
    }
    let test = run["test"] == true;
    let name = run["name"].as_str().unwrap_or("").to_owned();
    let spec = if test {
        &run["spec"]
    } else {
        &run["live_spec"]
    };
    let mut lines = vec![];
    let mut summary = json!({ "by_branch": {}, "destinations": [] });
    let branches = sqlx::query("select id, key, name from columns where table_id::text = $1 and kind = 'branch' order by position").bind(table).fetch_all(db).await?;
    for b in branches {
        let col: uuid::Uuid = b.get("id");
        let counts: Vec<(Option<String>, i32)> = sqlx::query_as(
            "select value->'data'->>'label', count(*)::int from cells where column_id = $1 and status = 'done' group by 1 order by 2 desc",
        )
        .bind(col)
        .fetch_all(db)
        .await?;
        let key: String = b.get("key");
        let label = |l: &Option<String>| l.clone().unwrap_or_else(|| "null".into());
        summary["by_branch"][&key] =
            Value::Object(counts.iter().map(|(l, n)| (label(l), json!(n))).collect());
        if !counts.is_empty() {
            let parts: Vec<String> = counts
                .iter()
                .map(|(l, n)| format!("{n} {}", l.clone().unwrap_or_else(|| "null".into())))
                .collect();
            lines.push(format!(
                "{}: {}",
                b.get::<String, _>("name"),
                parts.join(", ")
            ));
        }
    }
    if !test && tpl::is_truthy(&spec["writeback"]) {
        let (companies, people) = audiences::write_back(db, &ws, table, &name).await?;
        summary["written"] = json!({ "companies": companies, "people": people });
        lines.push(format!(
            "Saved to Audiences: {companies} companies, {people} people"
        ));
    }
    let mut waiting: Vec<Value> = vec![];
    for d in spec["destinations"].as_array().into_iter().flatten() {
        let text = destination(db, out, &ws, table, test, &name, d, &mut waiting)
            .await
            .unwrap_or_else(|e| {
                let e: String = e.chars().take(120).collect();
                format!("Failed: {e}")
            });
        let label = d["label"].as_str().unwrap_or("").to_owned();
        if let Some(a) = summary["destinations"].as_array_mut() {
            a.push(json!({ "label": label, "text": text }));
        }
        lines.push(format!("{label}: {text}"));
    }
    if !waiting.is_empty() {
        summary["waiting"] = Value::Array(waiting);
    }
    sqlx::query("update play_runs set status = 'done', finished_at = now(), summary = coalesce(summary, '{}'::jsonb) || $2 where id::text = $1")
        .bind(&run_id)
        .bind(summary)
        .execute(db)
        .await?;
    Ok(Some(lines))
}

#[allow(clippy::too_many_arguments)]
async fn destination(
    db: &PgPool,
    out: &dyn Destinations,
    ws: &str,
    table: &str,
    test: bool,
    name: &str,
    d: &Value,
    waiting: &mut Vec<Value>,
) -> std::result::Result<String, String> {
    let e = |x: Error| x.to_string();
    if d["type"] == "sequencer" {
        let n = gtm_engine::report::sendable_rows(db, table)
            .await
            .map_err(|x| x.to_string())?
            .len();
        // When nothing is ready, say why: first lines held for the AI, or no work emails found.
        if n > 0 {
            let app = if d["config"]["app"] == "instantly" {
                "Instantly"
            } else {
                "Smartlead"
            };
            return Ok(format!("{n} ready for your review before {app}"));
        }
        let held: i64 = sqlx::query_scalar(
            "select count(*) from cells where table_id::text = $1 and status = 'on_hold'",
        )
        .bind(table)
        .fetch_one(db)
        .await
        .map_err(|x| x.to_string())?;
        return Ok(if held > 0 {
            format!("{held} first lines wait for your AI")
        } else {
            "Nothing to send: no work emails found".into()
        });
    }
    let rows = matching(db, table, d["when"].as_str()).await.map_err(e)?;
    if rows.is_empty() {
        return Ok("None matched".into());
    }
    if test {
        return Ok(format!("{} would go (test run, nothing sent)", rows.len()));
    }
    // Not connected yet (the owner): the rows wait, and go once it's connected.
    if !dest_connected(db, ws, d).await.map_err(e)? {
        let ids: Vec<&str> = rows.iter().map(|(id, _)| id.as_str()).collect();
        waiting.push(json!({ "dest": d, "row_ids": ids }));
        return Ok(format!(
            "{} waiting: connect {} to {}",
            rows.len(),
            dest_name(d),
            if d["type"] == "slack" {
                "post them"
            } else {
                "add them"
            }
        ));
    }
    let rows: Vec<(String, Value)> = rows
        .into_iter()
        .map(|(id, v)| (id, serde_json::to_value(v).unwrap_or(Value::Null)))
        .collect();
    deliver(db, out, ws, table, name, d, &rows)
        .await
        .map_err(|(e, _)| e)
}
/// One batch of one destination: its place (type and settings) and its rows.
fn batch_key(d: &Value, ids: &[String]) -> (String, String) {
    (
        effects::Key::content_revision(&json!([d["type"], d["config"], d["label"]])),
        effects::Key::content_revision(&json!(ids)),
    )
}
/// The external-action kind of a play's results going to a destination.
pub const RESULTS_KIND: &str = "outbound.results";

/// Slack and a CRM must be connected before rows go; a webhook needs nothing.
async fn dest_connected(db: &PgPool, ws: &str, d: &Value) -> Result<bool> {
    let app = match d["type"].as_str() {
        Some("slack") => "slack",
        Some("crm") => d["config"]["app"].as_str().unwrap_or(""),
        _ => return Ok(true),
    };
    crate::outbound::settings::is_connected(db, ws, app)
        .await
        .map_err(|x| Error::Say(x.to_string()))
}
fn dest_name(d: &Value) -> String {
    if d["type"] == "slack" {
        return "Slack".into();
    }
    crate::outbound::settings::app_label(d["config"]["app"].as_str().unwrap_or(""))
        .unwrap_or("your CRM")
        .to_owned()
}
/// Send one batch at most once: claimed by the table, the destination and its rows before anything leaves. The error
/// says whether it may have gone out.
async fn deliver(
    db: &PgPool,
    out: &dyn Destinations,
    ws: &str,
    table: &str,
    name: &str,
    d: &Value,
    rows: &[(String, Value)],
) -> std::result::Result<String, (String, bool)> {
    let ids: Vec<String> = rows.iter().map(|(id, _)| id.clone()).collect();
    let (place, batch) = batch_key(d, &ids);
    let to = d["label"].as_str().unwrap_or("a destination");
    let act = effects::act(
        db,
        &effects::Key::new(ws, RESULTS_KIND, format!("{table}:{place}"), batch),
        &effects::Who::approval(None, format!("play:{table}")),
        &format!("{} results of “{name}” to {to}", rows.len()),
        &json!({ "table": table, "rows": ids, "dest": d }),
        |_| async {
            let text = post_batch(out, ws, name, d, rows)
                .await
                .map_err(effects::Fail::from_text)?;
            Ok((None, json!({ "text": text })))
        },
    )
    .await
    .map_err(|e| (e.to_string(), false))?;
    match &act {
        effects::Act::Did(_, v) => Ok(v["text"].as_str().unwrap_or("Sent").to_owned()),
        effects::Act::Already(s) => Ok(s.result["text"].as_str().unwrap_or("Sent").to_owned()),
        a => Err((a.why(), matches!(a, effects::Act::Uncertain(_)))),
    }
}
async fn post_batch(
    out: &dyn Destinations,
    ws: &str,
    name: &str,
    d: &Value,
    rows: &[(String, Value)],
) -> std::result::Result<String, String> {
    let values: Vec<Value> = rows.iter().map(|(_, v)| v.clone()).collect();
    match d["type"].as_str() {
        Some("slack") => {
            let list: Vec<String> = values
                .iter()
                .take(20)
                .map(|v| format!("• {}", line_for_json(v)))
                .collect();
            let text = format!("*{name}*: {} new\n{}", rows.len(), list.join("\n"));
            out.slack(ws, d["config"]["channel"].as_str().unwrap_or(""), &text)
                .await
        }
        Some("crm") => {
            let people = values
                .iter()
                .map(|v| {
                    let or = |a: &Value, b: &Value| if a.is_null() { b.clone() } else { a.clone() };
                    json!({ "email": or(&v["email"]["email"], &v["email"]), "full_name": or(&v["contact"]["name"], &v["full_name"]),
                            "company": v["company"], "title": or(&v["contact"]["title"], &v["title"]) })
                })
                .collect();
            out.crm(ws, d["config"]["app"].as_str().unwrap_or(""), people)
                .await
        }
        _ => {
            out.webhook(
                d["config"]["url"].as_str().unwrap_or(""),
                json!({ "play": name, "rows": values }),
            )
            .await
        }
    }
}

/// Rows that waited for Slack or a CRM (they never expire; the owner): once it's connected, Work asks before
/// anything old goes out, and a batch with a yes goes once. How many rows went.
pub async fn deliver_waiting(db: &PgPool, out: &dyn Destinations) -> Result<usize> {
    let runs = sqlx::query(
        "select r.id::text as id, p.name, p.workspace_id::text as ws, r.table_id::text as table_id, r.summary from play_runs r join plays p on p.id = r.play_id
          where jsonb_array_length(coalesce(r.summary->'waiting', '[]'::jsonb)) > 0",
    )
    .fetch_all(db)
    .await?;
    let mut sent = 0;
    for r in runs {
        let id: String = r.get("id");
        let ws: String = r.get("ws");
        let name: String = r.get("name");
        let table: String = r
            .get::<Option<String>, _>("table_id")
            .unwrap_or_else(|| id.clone());
        let summary: Value = r.get("summary");
        for w in summary["waiting"].as_array().cloned().unwrap_or_default() {
            let d = &w["dest"];
            if !dest_connected(db, &ws, d).await.unwrap_or(false) {
                continue;
            }
            let ids: Vec<String> = w["row_ids"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|x| x.as_str().unwrap_or("").to_owned())
                .collect();
            let (place, batch) = batch_key(d, &ids);
            let key = format!("{place}:{batch}");
            let target = format!("{table}:{place}");
            // What an earlier try left: out already (or a person said so) ends it; still unsure waits for a person.
            let before = effects::latest(db, &ws, RESULTS_KIND, &target).await?;
            let state = before.as_ref().map_or("", |s| s.state.as_str());
            if state == "uncertain" || state == "claimed" {
                continue;
            }
            let tried = state == "failed";
            if state != "done" && w["yes"] != json!(true) {
                let sub = if tried {
                    format!(
                        "It didn't go out: {}. Send it again?",
                        before.and_then(|s| s.error).unwrap_or_default()
                    )
                } else {
                    format!(
                        "They waited since the play ran, before {} was connected.",
                        dest_name(d)
                    )
                };
                let n = ids.len();
                crate::sent::ask(
                    db,
                    &ws,
                    &crate::sent::Ask {
                        id: &format!("waiting:{id}:{place}{}", if tried { ":again" } else { "" }),
                        agent: "outbound",
                        title: &format!(
                            "Send {n} waiting {} of “{name}” to {}?",
                            if n == 1 { "result" } else { "results" },
                            dest_name(d)
                        ),
                        sub: &sub,
                        yes: (
                            "Send them",
                            "effects.sendWaiting",
                            json!({ "run": id, "key": key, "send": true }),
                            "Sending",
                        ),
                        other: (
                            "Don't send",
                            "effects.sendWaiting",
                            json!({ "run": id, "key": key, "send": false }),
                            "Not sent",
                        ),
                    },
                )
                .await?;
                continue;
            }
            let mut rows = vec![];
            for rid in &ids {
                let v = tables::row_values(db, rid)
                    .await
                    .ok()
                    .and_then(|v| serde_json::to_value(v).ok())
                    .unwrap_or_else(|| json!({}));
                rows.push((rid.clone(), v));
            }
            match deliver(db, out, &ws, &table, &name, d, &rows).await {
                Ok(text) => {
                    let line = json!({ "label": d["label"], "text": format!("{text} (after {} was connected)", dest_name(d)) });
                    waiting_after(db, &id, &key, Some(&line), None).await?;
                    sent += rows.len();
                }
                Err((e, _)) => {
                    eprintln!("waiting rows {id}: {e}");
                    // That yes is used up: a person says what happened, or says yes again.
                    waiting_after(db, &id, &key, None, Some(false)).await?;
                }
            }
        }
    }
    Ok(sent)
}

/// Change one waiting batch of a run where it's stored now, never from an older copy: take it off (with the line that
/// says what happened), or set its yes. Rows of the batch; None when it isn't waiting any more.
async fn waiting_after(
    db: &PgPool,
    run: &str,
    key: &str,
    done: Option<&Value>,
    yes: Option<bool>,
) -> Result<Option<usize>> {
    let mut tx = db.begin().await?;
    let cur: Option<Option<Value>> =
        sqlx::query_scalar("select summary from play_runs where id::text = $1 for update")
            .bind(run)
            .fetch_optional(&mut *tx)
            .await?;
    let mut summary = cur.flatten().unwrap_or_else(|| json!({}));
    let mut found = None;
    let mut left = vec![];
    for mut w in summary["waiting"].as_array().cloned().unwrap_or_default() {
        let ids: Vec<String> = w["row_ids"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|x| x.as_str().unwrap_or("").to_owned())
            .collect();
        let (p, b) = batch_key(&w["dest"], &ids);
        if format!("{p}:{b}") != key {
            left.push(w);
            continue;
        }
        found = Some(ids.len());
        if let Some(y) = yes {
            w["yes"] = json!(y);
            left.push(w);
        } else if let Some(line) = done {
            match summary["destinations"].as_array_mut() {
                Some(a) => a.push(line.clone()),
                None => summary["destinations"] = json!([line]),
            }
        }
    }
    summary["waiting"] = Value::Array(left);
    sqlx::query("update play_runs set summary = $2 where id::text = $1")
        .bind(run)
        .bind(&summary)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(found)
}

/// A person's answer about one waiting batch: send it with the next tick, or drop it. How many rows it has.
pub async fn decide_waiting(
    db: &PgPool,
    ws: &str,
    run: &str,
    key: &str,
    send: bool,
) -> Result<usize> {
    let mine: bool = sqlx::query_scalar(
        "select exists(select 1 from play_runs r join plays p on p.id = r.play_id where r.id::text = $1 and p.workspace_id::text = $2)",
    )
    .bind(run)
    .bind(ws)
    .fetch_one(db)
    .await?;
    if !mine {
        return Err(Error::Say("Those results are gone".into()));
    }
    let n = if send {
        waiting_after(db, run, key, None, Some(true)).await?
    } else {
        waiting_after(db, run, key, None, None).await?
    };
    Ok(n.unwrap_or(0))
}

/// Why one record went where it did: each step's result and reason, and which destinations it matched.
pub async fn trace_row(db: &PgPool, table: &str, row: &str) -> Result<Value> {
    let cols = tables::get_columns(db, table)
        .await
        .map_err(|e| Error::Say(e.to_string()))?;
    let cells: Vec<(uuid::Uuid, String, Option<Value>, Option<String>)> =
        sqlx::query_as("select column_id, status, value, error from cells where row_id::text = $1")
            .bind(row)
            .fetch_all(db)
            .await?;
    let values = tables::row_values(db, row)
        .await
        .map_err(|e| Error::Say(e.to_string()))?;
    let text = |v: &Value| {
        v.as_str().map_or_else(
            || {
                if v.is_null() {
                    String::new()
                } else {
                    v.to_string()
                }
            },
            str::to_owned,
        )
    };
    let mut steps = vec![];
    for col in cols.iter().filter(|c| c.kind != "input") {
        let c = cells.iter().find(|x| x.0 == col.id);
        let v = c.and_then(|x| x.2.clone()).unwrap_or(Value::Null);
        let d = &v["data"];
        let mut result = text(&v["display"]);
        let mut why = String::new();
        match c.map(|x| x.1.as_str()) {
            Some("skipped") => {
                result = "Skipped".into();
                why = format!(
                    "Runs only if {}",
                    gtm_engine::template::readable(col.run_condition.as_deref())
                );
            }
            Some("no_result") => {
                result = "No data found".into();
                if let Some(t) = d["tried"].as_array() {
                    why = format!(
                        "Tried {} ways",
                        t.iter()
                            .filter(|x| !x.as_str().unwrap_or("").starts_with("verify"))
                            .count()
                    );
                }
            }
            Some("on_hold") => result = "On hold".into(),
            Some("error") => {
                result = "Error".into();
                why = c.and_then(|x| x.3.clone()).unwrap_or_default();
            }
            None | Some("empty" | "queued" | "running") => {
                result = if c.map(|x| x.1.as_str()) == Some("running") {
                    "Running"
                } else {
                    "Not run yet"
                }
                .into();
            }
            Some(_) => match col.kind.as_str() {
                "judge" => {
                    result = format!("{} ({})", text(&d["verdict"]), text(&d["probability"]));
                    why = text(&d["reason"]);
                }
                "branch" => {
                    result = text(&d["label"]);
                    why = text(&d["why"]);
                }
                "research" => {
                    why = d["citations"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .take(2)
                        .map(|x| text(&x["url"]))
                        .collect::<Vec<_>>()
                        .join(", ");
                }
                "waterfall" if tpl::is_truthy(&d["verified"]) => {
                    why = format!(
                        "Verified {}{}",
                        text(&d["verified"]),
                        if tpl::is_truthy(&d["pattern"]) {
                            ", from the company's email pattern"
                        } else {
                            ""
                        }
                    );
                }
                _ => {}
            },
        }
        steps.push(json!({ "step": col.name, "kind": col.kind, "result": result, "why": why }));
    }
    let spec: Option<Value> = sqlx::query_scalar(
        "select case when r.test then p.spec else p.live_spec end from tables t join play_runs r on r.id = t.play_run_id join plays p on p.id = r.play_id where t.id::text = $1",
    )
    .bind(table)
    .fetch_optional(db)
    .await?
    .flatten();
    let destinations: Vec<Value> = spec
        .as_ref()
        .and_then(|s| s["destinations"].as_array())
        .into_iter()
        .flatten()
        .map(|d| {
            let matched = if d["type"] == "sequencer" {
                values.get("first_line").is_some_and(tpl::is_truthy)
            } else {
                tpl::truthy(d["when"].as_str(), &values)
            };
            json!({ "label": d["label"], "matched": matched })
        })
        .collect();
    Ok(json!({ "steps": steps, "destinations": destinations }))
}
