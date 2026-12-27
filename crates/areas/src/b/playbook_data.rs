//! Playbooks in the database (the app's `pipeline/b/playbook-jobs.ts` playbooksOf/playbookOf, the finder's records in
//! `pipeline/b/goal-jobs.ts`, and the views chief.playbooks and chief.finder in `pipeline/actions/playbooks.ts`). The
//! rules themselves are in [`super::pb`].
use super::playbook_triggers::{hook_url, trigger_rows, when_of};
use super::records::{self, Rec};
use super::{R, ViewQuery, iso, js_ms, now_iso, page, same};
use crate::toolkit::js;
use chrono::{DateTime, Utc};
use serde_json::{Map, Value, json};
use sqlx::{PgPool, Row};

/// What each job kind is called in a playbook's Activity.
const WHAT: &[(&str, &str)] = &[
    ("playbook.test", "Test on 10 people"),
    ("playbook.run", "Run"),
    ("goal.plan", "Made the plan"),
    ("goal.approvePlan", "Plan approved"),
    ("goal.review", "Daily review"),
    ("goal.moveBudget", "Budget move"),
    ("goal.boost", "Boost"),
    ("goal.addDrafts", "Added to the plan"),
    ("goal.rateBatch", "Price asks"),
    ("goal.pick", "Picks"),
];

/// A JSON value from the database that JavaScript would read as truthy (`null` columns and JSON nulls are not).
fn some(v: Option<Value>) -> Option<Value> {
    v.filter(js::truthy)
}

/// The company's playbooks (or the ones named), newest first, each with its trigger's "when" and its last 10 jobs.
pub async fn playbooks_of(db: &PgPool, company: &str, ids: Option<&[String]>) -> R<Vec<Value>> {
    let sql = format!(
        "select id, name, prompt, steps, state, url, tested, last_run, created_at, goal from playbooks where company_id = $1::uuid {} order by created_at desc limit 100",
        if ids.is_some() {
            "and id = any($2)"
        } else {
            ""
        }
    );
    let mut q = sqlx::query(&sql).bind(company);
    if let Some(ids) = ids {
        q = q.bind(ids.to_vec());
    }
    let rows = q.fetch_all(db).await?;
    if rows.is_empty() {
        return Ok(vec![]);
    }
    let pids: Vec<String> = rows.iter().map(|r| r.get("id")).collect();
    // The last 10 jobs per playbook (index jobs_by_input_id).
    let jobs = sqlx::query(
        "select j.pid, j.created_at, j.kind, j.state, j.note, j.error, j.sb from unnest($2::text[]) as p(id)
           cross join lateral (select p.id as pid, created_at, kind, state, note, error, input->>'startedBy' as sb from jobs where company_id = $1::uuid and input ? 'id' and input->>'id' = p.id order by created_at desc limit 10) j",
    )
    .bind(company)
    .bind(&pids)
    .fetch_all(db)
    .await?;
    let trg = trigger_rows(db, company, Some(&pids)).await?;
    let mut urls: Vec<(String, String)> = vec![];
    for t in trg
        .iter()
        .filter(|t| t.event == "webhook" || t.event == "reply")
    {
        urls.push((t.id.clone(), hook_url(db, company, &t.id, false).await?));
    }
    let mut out = vec![];
    for r in &rows {
        let id: String = r.get("id");
        let t = trg.iter().find(|x| x.pid.as_deref() == Some(id.as_str()));
        let when = t.map(|t| {
            let hook = urls
                .iter()
                .rev()
                .find(|(k, _)| *k == t.id)
                .map(|(_, u)| u.as_str());
            when_of(t, hook)
        });
        let activity: Vec<Value> = jobs
            .iter()
            .filter(|j| j.get::<String, _>("pid") == id)
            .map(|j| {
                let kind: String = j.get("kind");
                let what = WHAT
                    .iter()
                    .find(|(k, _)| *k == kind)
                    .map_or(kind.as_str(), |(_, w)| *w);
                let sb: Option<String> = j.get("sb");
                let note: Option<String> = j.get("note");
                let error: Option<String> = j.get("error");
                let mut line = what.to_owned();
                if let Some(sb) = sb.filter(|s| !s.is_empty()) {
                    line.push_str(&format!(" (started by {sb})"));
                }
                let full = |x: &Option<String>| x.as_ref().is_some_and(|s| !s.is_empty());
                if full(&note) || full(&error) {
                    line.push_str(": ");
                    line.push_str(note.as_deref().or(error.as_deref()).unwrap_or(""));
                }
                let state: String = j.get("state");
                let state = if ["done", "failed", "running"].contains(&state.as_str()) {
                    state
                } else {
                    "queued".into()
                };
                json!({ "at": iso(j.get("created_at")), "what": line, "state": state })
            })
            .collect();
        let mut m = Map::new();
        m.insert("id".into(), json!(id));
        m.insert("name".into(), json!(r.get::<String, _>("name")));
        m.insert("prompt".into(), json!(r.get::<String, _>("prompt")));
        m.insert("steps".into(), r.get::<Value, _>("steps"));
        m.insert("state".into(), json!(r.get::<String, _>("state")));
        if let Some(u) = r.get::<Option<String>, _>("url").filter(|u| !u.is_empty()) {
            m.insert("url".into(), json!(u));
        }
        if let Some(t) = some(r.get("tested")) {
            m.insert("tested".into(), t);
        }
        if let Some(l) = r
            .get::<Option<String>, _>("last_run")
            .filter(|u| !u.is_empty())
        {
            m.insert("lastRun".into(), json!(l));
        }
        m.insert(
            "createdAt".into(),
            json!(iso(r.get::<DateTime<Utc>, _>("created_at"))),
        );
        if let Some(g) = some(r.get("goal")) {
            m.insert("goal".into(), g);
        }
        if let Some(w) = when {
            m.insert("when".into(), w);
        }
        m.insert("activity".into(), Value::Array(activity));
        out.push(Value::Object(m));
    }
    Ok(out)
}

/// One playbook, or None when it's gone.
pub async fn playbook_of(db: &PgPool, company: &str, id: &str) -> R<Option<Value>> {
    Ok(playbooks_of(db, company, Some(&[id.to_owned()]))
        .await?
        .into_iter()
        .next())
}

// ---- records (the app's putRecords with its default sort: the place in the list) ----------------------------------

/// `putRecords(company, area, kind, recs, { replace })`: each record's sort is its own, else its place in `recs`.
pub async fn put_recs(
    db: &PgPool,
    company: &str,
    area: &str,
    kind: &str,
    recs: Vec<(String, Value, Option<i32>)>,
    replace: bool,
) -> R<()> {
    let recs: Vec<Rec> = recs
        .into_iter()
        .enumerate()
        .map(|(i, (key, doc, sort))| Rec {
            key,
            doc,
            sort: sort.unwrap_or(i as i32),
        })
        .collect();
    records::put(db, company, area, kind, &recs, replace).await?;
    Ok(())
}
/// Every record of a kind (`recordsOf`), docs only.
pub async fn docs_of(db: &PgPool, company: &str, kind: &str) -> R<Vec<Value>> {
    Ok(records::of_kind(db, company, kind)
        .await?
        .into_iter()
        .map(|r| r.doc)
        .collect())
}

// ---- the influencer finder's records -----------------------------------------------------------------------------

pub fn launches_kind(id: &str) -> String {
    format!("goal.LAUNCHES.{id}")
}
pub fn people_kind(id: &str) -> String {
    format!("goal.PEOPLE.{id}")
}
pub fn outreach_kind(id: &str) -> String {
    format!("goal.OUTREACH.{id}")
}
/// The finder's launches and people.
pub async fn finder_of(db: &PgPool, company: &str, id: &str) -> R<(Vec<Value>, Vec<Value>)> {
    Ok((
        docs_of(db, company, &launches_kind(id)).await?,
        docs_of(db, company, &people_kind(id)).await?,
    ))
}
/// People saved by key (`replace` removes everyone else).
pub async fn save_people(
    db: &PgPool,
    company: &str,
    id: &str,
    people: &[Value],
    replace: bool,
) -> R<()> {
    let recs = people
        .iter()
        .map(|x| (js::string(&x["key"]), x.clone(), None))
        .collect();
    put_recs(db, company, "chief", &people_kind(id), recs, replace).await
}
/// How the asks go out (`{}` before any).
pub async fn outreach_of(db: &PgPool, company: &str, id: &str) -> R<Value> {
    Ok(docs_of(db, company, &outreach_kind(id))
        .await?
        .into_iter()
        .next()
        .filter(|v| !v.is_null())
        .unwrap_or_else(|| json!({})))
}
pub async fn save_outreach(db: &PgPool, company: &str, id: &str, o: &Value) -> R<()> {
    put_recs(
        db,
        company,
        "chief",
        &outreach_kind(id),
        vec![("outreach".into(), o.clone(), None)],
        false,
    )
    .await
}

/// What the company sells and to whom, from its profile: (company, offer, buyers).
pub async fn company_context(db: &PgPool, company: &str) -> R<(String, String, String)> {
    let c = docs_of(db, company, "frame.COMPANY")
        .await?
        .into_iter()
        .next()
        .map(|d| d["value"].clone())
        .filter(|v| !v.is_null())
        .unwrap_or_else(|| json!({}));
    let icps: Vec<String> = docs_of(db, company, "frame.ICPS")
        .await?
        .iter()
        .map(|d| d["value"]["name"].clone())
        .filter(js::truthy)
        .map(|v| js::string(&v))
        .collect();
    // What it is, from the pitch ("Contract software for small legal and ops teams" → "contract").
    let pitch = if c["pitch"].is_null() {
        String::new()
    } else {
        js::string(&c["pitch"])
    };
    let head_re = crate::search::jre(r"[.,·]| for | that | to ", "i");
    let head = head_re.split(&pitch).next().unwrap_or("");
    let head = js::trim(head);
    let words = crate::search::jre(
        r"\b(software|platform|tools?|app|solution|suite|saas)\b",
        "gi",
    );
    let ws = crate::search::jre(r"\s+", "g");
    let offer = ws
        .replace_all(&words.replace_all(head, ""), " ")
        .to_string();
    let offer = js::slice(&js::trim(&offer).to_lowercase(), 60);
    let offer = if offer.is_empty() {
        "your product".into()
    } else {
        offer
    };
    let name = if c["name"].is_null() {
        "Your company".into()
    } else {
        js::string(&c["name"])
    };
    let buyers = icps
        .iter()
        .take(2)
        .cloned()
        .collect::<Vec<_>>()
        .join(" and ");
    let buyers = if buyers.is_empty() {
        "Your buyers".into()
    } else {
        buyers
    };
    Ok((name, offer, buyers))
}

// ---- views --------------------------------------------------------------------------------------------------------

/// The CRM's stage names (`stageNames`): every source's id → name, merged as `Object.assign` would.
pub async fn stage_names(db: &PgPool, company: &str) -> R<Vec<(String, Value)>> {
    let d: Option<Value> = sqlx::query_scalar(
        "select doc from company_state where company_id = $1 and key = 'crm_stages'",
    )
    .bind(company)
    .fetch_optional(db)
    .await?;
    let mut out: Vec<(String, Value)> = vec![];
    if let Some(Value::Object(d)) = d {
        for (_, per) in js_order(&d) {
            if let Value::Object(per) = per {
                for (k, v) in js_order(per) {
                    match out.iter_mut().find(|(x, _)| x == k) {
                        Some(slot) => slot.1 = v.clone(),
                        None => out.push((k.clone(), v.clone())),
                    }
                }
            }
        }
    }
    // A JavaScript object lists integer keys first, ascending.
    let (mut ints, rest): (Vec<_>, Vec<_>) =
        out.into_iter().partition(|(k, _)| array_index(k).is_some());
    ints.sort_by_key(|(k, _)| array_index(k));
    ints.extend(rest);
    Ok(ints)
}
/// A key JavaScript treats as an array index (listed first, ascending).
fn array_index(k: &str) -> Option<u64> {
    (!k.is_empty() && (k == "0" || !k.starts_with('0')) && k.bytes().all(|b| b.is_ascii_digit()))
        .then(|| k.parse::<u64>().ok())
        .flatten()
        .filter(|n| *n < 4_294_967_295)
}
/// An object's entries in JavaScript's order (integer keys first, ascending).
fn js_order(m: &Map<String, Value>) -> Vec<(&String, &Value)> {
    let (mut ints, rest): (Vec<_>, Vec<_>) = m.iter().partition(|(k, _)| array_index(k).is_some());
    ints.sort_by_key(|(k, _)| array_index(k));
    ints.extend(rest);
    ints
}

/// GET chief.playbooks: the company's playbooks, newest first, with what "When something happens" offers.
pub async fn playbooks_view(db: &PgPool, company: &str, q: &ViewQuery) -> R<Value> {
    let v = sqlx::query(
        "select (select max(updated_at) from playbooks where company_id = $1::uuid) pb, (select count(*)::int from playbooks where company_id = $1::uuid) n,
           (select max(coalesce(done_at, created_at)) from jobs where company_id = $1::uuid and (kind like 'playbook.%' or kind like 'goal.%') and created_at > now() - interval '2 days') jb,
           (select greatest(max(t.updated_at), (select max(at) from trigger_runs r where r.company_id = $1::uuid)) from agent_triggers t where t.company_id = $1::uuid) tg",
    )
    .bind(company)
    .fetch_one(db)
    .await?;
    let ms = |k: &str| v.get::<Option<DateTime<Utc>>, _>(k).map_or(0, js_ms);
    let version = ms("pb").max(ms("jb")).max(ms("tg")) + i64::from(v.get::<i32, _>("n"));
    if q.since == Some(version) {
        return Ok(same(version));
    }
    let list = playbooks_of(db, company, None).await?;
    let names = stage_names(db, company).await?;
    let budgets = super::schedules::named_choices(db, company)
        .await
        .unwrap_or_default();
    let crm: Vec<String> = sqlx::query_scalar("select distinct source from wh.sources where company_id = $1::uuid and source in ('hubspot', 'zoho') and enabled")
        .bind(company)
        .fetch_all(db)
        .await
        .unwrap_or_default();
    let mut stages: Vec<Value> = vec![];
    for (_, s) in names {
        if !stages.iter().any(|x| js::strict_eq(x, &s)) {
            stages.push(s);
        }
    }
    stages.truncate(60);
    let summary = json!({
        "total": list.len(),
        "on": list.iter().filter(|p| p["state"] == "on").count(),
        "steps": super::pb::CATALOGUE.as_array().map_or(0, Vec::len),
        "crm": crm.iter().map(|c| if c == "hubspot" { "HubSpot" } else { "Zoho CRM" }).collect::<Vec<_>>(),
        "stages": stages,
        "budgets": budgets.iter().map(|(id, name, _)| json!({ "id": id, "name": name })).collect::<Vec<_>>(),
    });
    Ok(page(version, summary, list, &now_iso()))
}

/// GET chief.finder (?id, ?state): one influencer playbook's launches, one group of people and every group's count.
pub async fn finder_view(db: &PgPool, company: &str, q: &ViewQuery) -> R<Value> {
    let id = js::slice(q.param("id").unwrap_or(""), 60);
    let v = sqlx::query("select max(updated_at) at, count(*)::int n from wh.records where company_id = $1::uuid and kind = any($2::text[])")
        .bind(company)
        .bind(vec![launches_kind(&id), people_kind(&id)])
        .fetch_one(db)
        .await?;
    let at: Option<DateTime<Utc>> = v.get("at");
    let version = at.map_or(0, js_ms) + i64::from(v.get::<i32, _>("n"));
    if q.since == Some(version) {
        return Ok(same(version));
    }
    let pb = playbook_of(db, company, &id).await?;
    let (launches, people) = finder_of(db, company, &id).await?;
    let grp = super::pb::finder_group(&people, q.param("state"));
    let o = outreach_of(db, company, &id).await?;
    let budget = pb
        .as_ref()
        .and_then(|p| p["goal"]["budget"].as_f64())
        .unwrap_or(0.);
    let mut summary = match super::pb::finder_summary(&launches, &people, budget) {
        Value::Object(m) => m,
        _ => Map::new(),
    };
    summary.insert("launchList".into(), Value::Array(launches.clone()));
    summary.insert("state".into(), grp["state"].clone());
    summary.insert("counts".into(), grp["counts"].clone());
    let day = super::pb::iso_day(chrono::Utc::now().timestamp_millis() as f64);
    summary.insert("today".into(), super::pb::today_of(&people, &o, &day));
    let rows = grp["rows"].as_array().cloned().unwrap_or_default();
    let updated = at.map_or_else(now_iso, iso);
    Ok(page(version, Value::Object(summary), rows, &updated))
}

/// The records a playbook reads for a slug (`s.toLowerCase().replace(/[^a-z0-9]+/g, "-")…`, 40 at most).
pub fn slug(s: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for c in s.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            if dash && !out.is_empty() {
                out.push('-');
            }
            dash = false;
            out.push(c);
        } else {
            dash = true;
        }
    }
    // A leading or trailing run became one dash, which `replace(/^-|-$/g, "")` drops.
    js::slice(&out, 40)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slugs_like_the_app() {
        // node: s.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 40)
        assert_eq!(slug("  Harbor Point Health! "), "harbor-point-health");
        assert_eq!(slug("summitridgebank.example"), "summitridgebank-example");
        assert_eq!(slug(""), "");
    }
}
