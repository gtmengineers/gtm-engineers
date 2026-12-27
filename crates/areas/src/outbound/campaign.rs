//! Campaign plans and full emails (Node `outbound/campaign.ts`): a plan per segment (the AI writes thesis, variants and
//! spun sets in the background), the first review (edit, approve, ask for changes), then every person's email written
//! and checked (the `outbound_write` job), and the second review's reads and edits.

use super::checks::{
    Email, assemble, body_words, check_email, check_sets, must_fix, set_problem_count, word_count,
};
use super::frameworks::{FRAMEWORKS, framework};
use super::offer::{list_offers, list_proof};
use super::spin::{PARTS, count_picks, pick_all, pick_variant, resolve, versions_of};
use super::{Result, s, say};
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};

pub async fn scope_of(db: &PgPool, table: &str) -> Result<(String, String, Vec<String>)> {
    let (id, name, play, play_name): (String, String, Option<String>, Option<String>) = sqlx::query_as(
        "select t.id::text, t.name, r.play_id::text, p.name from tables t left join play_runs r on r.id = t.play_run_id left join plays p on p.id = r.play_id where t.id::text = $1",
    )
    .bind(table)
    .fetch_one(db)
    .await?;
    let Some(play) = play else {
        return Ok((format!("table:{id}"), name, vec![id]));
    };
    let tables = play_tables(db, &play).await?;
    Ok((
        format!("play:{play}"),
        play_name.unwrap_or_default(),
        if tables.is_empty() {
            vec![table.into()]
        } else {
            tables
        },
    ))
}
async fn play_tables(db: &PgPool, play: &str) -> Result<Vec<String>> {
    Ok(sqlx::query_scalar(
        "select t.id::text from tables t join play_runs r on r.id = t.play_run_id where r.play_id::text = $1 and not r.test order by t.created_at desc",
    )
    .bind(play)
    .fetch_all(db)
    .await?)
}
async fn scope_tables(db: &PgPool, scope: &str) -> Result<Vec<String>> {
    let (kind, id) = scope.split_once(':').unwrap_or((scope, ""));
    if kind == "table" {
        return Ok(vec![id.into()]);
    }
    play_tables(db, id).await
}

/// Ready people in a scope with the facts the writer may use.
pub async fn scope_people(db: &PgPool, scope: &str, limit: usize) -> Result<Vec<Value>> {
    people_in(db, scope, limit, None).await
}
/// `only`: just these rows (the batch being written).
async fn people_in(
    db: &PgPool,
    scope: &str,
    limit: usize,
    only: Option<&HashSet<String>>,
) -> Result<Vec<Value>> {
    let tables = scope_tables(db, scope).await?;
    let skipped: HashSet<String> = sqlx::query_scalar::<_, String>(
        "select s.row_id::text from skips s join rows r on r.id = s.row_id where r.table_id::text = any($1)",
    )
    .bind(&tables)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();
    let mut out: Vec<Value> = vec![];
    for t in &tables {
        for mut r in super::send::review_rows(db, t).await? {
            if only.is_none_or(|o| o.contains(&s(&r["row_id"])))
                && !skipped.contains(&s(&r["row_id"]))
                && crate::toolkit::js::truthy(&r["email"])
            {
                r["table_id"] = json!(t);
                out.push(r);
            }
        }
        if out.len() >= limit {
            break;
        }
    }
    out.truncate(limit);
    let facts = row_facts(db, &out.iter().map(|r| s(&r["row_id"])).collect::<Vec<_>>()).await?;
    for r in out.iter_mut() {
        r["signal"] = json!(facts.get(&s(&r["row_id"])).cloned().unwrap_or_default());
    }
    Ok(out)
}

/// Each row's done cells by column key: the value's `data`, else its `display`.
pub async fn cells_by_row(
    db: &PgPool,
    rows: &[String],
) -> Result<HashMap<String, Map<String, Value>>> {
    let vals: Vec<(String, String, Value)> = sqlx::query_as(
        "select c.row_id::text, col.key, coalesce(c.value, 'null'::jsonb) from cells c join columns col on col.id = c.column_id where c.row_id::text = any($1) and c.status = 'done'",
    )
    .bind(rows)
    .fetch_all(db)
    .await?;
    let mut by: HashMap<String, Map<String, Value>> = HashMap::new();
    for (row, key, v) in vals {
        let x = if v["data"].is_null() {
            v["display"].clone()
        } else {
            v["data"].clone()
        };
        by.entry(row).or_default().insert(key, x);
    }
    Ok(by)
}

/// The signal or research line per row (the same "why here" Review shows).
pub async fn row_facts(db: &PgPool, rows: &[String]) -> Result<HashMap<String, String>> {
    if rows.is_empty() {
        return Ok(HashMap::new());
    }
    let by = cells_by_row(db, rows).await?;
    let empty = Map::new();
    Ok(rows
        .iter()
        .map(|id| {
            (
                id.clone(),
                super::views::why_here(by.get(id).unwrap_or(&empty)),
            )
        })
        .collect())
}

// ---- reading -----------------------------------------------------------------------------------------------------
const PLAN_COLS: &str = "id, workspace_id, scope, name, offer_id, thesis, status, note, error, samples, approved_at, created_at, updated_at, icp_id, segment_id";

pub async fn get_plan(db: &PgPool, ws: &str, scope: &str) -> Result<Option<Value>> {
    let p: Option<Value> = sqlx::query_scalar(&format!(
        "select to_jsonb(x) from (select {PLAN_COLS} from campaign_plans where workspace_id::text = $1 and scope = $2) x"
    ))
    .bind(ws)
    .bind(scope)
    .fetch_optional(db)
    .await?;
    match p {
        Some(p) => Ok(Some(with_variants(db, p).await?)),
        None => Ok(None),
    }
}
pub async fn plan_by_id(db: &PgPool, id: &str) -> Result<Option<Value>> {
    let p: Option<Value> = sqlx::query_scalar(&format!(
        "select to_jsonb(x) from (select {PLAN_COLS} from campaign_plans where id::text = $1) x"
    ))
    .bind(id)
    .fetch_optional(db)
    .await?;
    match p {
        Some(p) => Ok(Some(with_variants(db, p).await?)),
        None => Ok(None),
    }
}
async fn with_variants(db: &PgPool, mut p: Value) -> Result<Value> {
    let vs: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('id', id, 'key', key, 'framework', framework, 'offer_id', offer_id, 'cta', cta, 'sets', coalesce(sets, '{}'::jsonb), 'status', status, 'cta_kinds', coalesce(cta_kinds, '{}'::jsonb))
           from campaign_variants where plan_id::text = $1 order by position, key",
    )
    .bind(s(&p["id"]))
    .fetch_all(db)
    .await?;
    if p["samples"].is_null() {
        p["samples"] = json!([]);
    }
    p["variants"] = Value::Array(vs);
    Ok(p)
}

fn first_name(n: &str) -> String {
    n.split(crate::toolkit::js::is_ws)
        .find(|w| !w.is_empty())
        .map_or_else(String::new, str::to_owned)
}
/// Our variables filled before Review; only the sender's first name is left for the sending tool.
pub fn fill_vars(t: &str, name: &str, company: &str) -> String {
    static FIRST: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\{\{\s*first_name\s*\}\}").expect("re"));
    static CO: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\{\{\s*company\s*\}\}").expect("re"));
    let f = first_name(name);
    let t = FIRST.replace_all(t, regex::NoExpand(if f.is_empty() { "there" } else { &f }));
    CO.replace_all(
        &t,
        regex::NoExpand(if company.is_empty() {
            "your team"
        } else {
            company
        }),
    )
    .into_owned()
}

/// What Review shows for a plan: variants with their framework, offer and set checks; samples resolved.
pub async fn plan_view(db: &PgPool, plan: &Value) -> Result<Value> {
    let ws = s(&plan["workspace_id"]);
    let offers: HashMap<String, Value> = list_offers(db, &ws)
        .await?
        .into_iter()
        .map(|o| (s(&o["id"]), o))
        .collect();
    let unnamed: Vec<String> = list_proof(db, &ws)
        .await?
        .into_iter()
        .filter(|p| !crate::toolkit::js::truthy(&p["ok_to_name"]))
        .map(|p| s(&p["client"]))
        .collect();
    let vs = plan["variants"].as_array().cloned().unwrap_or_default();
    let variants: Vec<Value> = vs
        .iter()
        .map(|v| {
            let f = framework(v["framework"].as_i64().unwrap_or(0));
            let problems = check_sets(&v["sets"], &unnamed, f.ps);
            let counts: Map<String, Value> = PARTS
                .iter()
                .map(|p| {
                    (
                        (*p).to_owned(),
                        json!(versions_of(v["sets"][*p].as_str().unwrap_or("")).len()),
                    )
                })
                .collect();
            let hard = v["cta_kinds"]
                .as_object()
                .map_or(0, |k| k.values().filter(|k| **k != v["cta"]).count());
            let mut o = v.as_object().cloned().unwrap_or_default();
            o.insert("framework_name".into(), json!(f.name));
            o.insert(
                "offer".into(),
                offers
                    .get(&s(&v["offer_id"]))
                    .map_or(Value::Null, |o| o["promise"].clone()),
            );
            o.insert("counts".into(), Value::Object(counts));
            let pc = set_problem_count(&problems);
            let must = must_fix(&v["sets"], &unnamed, f.ps);
            o.insert("must_fix_count".into(), json!(set_problem_count(&must)));
            o.insert("must_fix".into(), Value::Object(must));
            o.insert("problems".into(), Value::Object(problems));
            o.insert("problem_count".into(), json!(pc));
            o.insert("cta_mismatch".into(), json!(hard));
            Value::Object(o)
        })
        .collect();
    let samples: Vec<Value> = plan["samples"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|smp| {
            let v = vs.iter().find(|v| v["key"] == smp["variant"])?;
            let r = resolve(&v["sets"], &smp["picks"]);
            let (name, co) = (s(&smp["name"]), s(&smp["company"]));
            let g = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
            let fill = |k: &str| fill_vars(&g(k), &name, &co);
            let parts: Map<String, Value> = [
                ("subject", fill("subject")),
                ("greeting", fill("greeting")),
                ("middle", s(&smp["middle"])),
                ("cta", fill("cta")),
                ("signoff", g("signoff")),
                ("ps", fill("ps")),
                ("optout", fill("optout")),
                ("followup", fill("followup")),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_owned(), json!(v)))
            .collect();
            let e = assemble(&parts);
            let mut o = smp.as_object().cloned().unwrap_or_default();
            for (k, v) in e.as_object().cloned().unwrap_or_default() {
                o.insert(k, v);
            }
            o.insert("words".into(), json!(body_words(&parts)));
            Some(Value::Object(o))
        })
        .collect();
    Ok(json!({
        "id": plan["id"], "scope": plan["scope"], "name": plan["name"], "status": plan["status"], "thesis": plan["thesis"], "note": plan["note"],
        "error": plan.get("error").cloned().unwrap_or(Value::Null), "offer_id": plan["offer_id"], "variants": variants, "samples": samples,
        "frameworks": FRAMEWORKS.iter().map(|f| json!({ "id": f.id, "name": f.name, "ps": f.ps })).collect::<Vec<_>>(),
    }))
}

/// Queue the writer (Node `enqueue`): the `outbound_write` job, one per plan and kind.
pub async fn enqueue(db: &PgPool, what: &str, plan: &str) -> Result<()> {
    gtm_jobs::route::enqueue_many(
        db,
        vec![
            gtm_jobs::NewJob::new("outbound_write", json!({ "what": what, "plan_id": plan }))
                .key(format!("outbound_write:{what}:{plan}"))
                .max_attempts(2),
        ],
    )
    .await?;
    Ok(())
}

/// Gives every ready person in an approved plan's segment a variant and versions (balanced), then queues the writing.
pub async fn ensure_emails(db: &PgPool, _ws: &str, plan_id: &str) -> Result<usize> {
    let Some(plan) = plan_by_id(db, plan_id).await? else {
        return Ok(0);
    };
    if plan["status"] != "approved" {
        return Ok(0);
    }
    let people = scope_people(db, &s(&plan["scope"]), usize::MAX).await?;
    let have: HashSet<String> = sqlx::query_scalar::<_, String>(
        "select row_id::text from outbound_emails where plan_id::text = $1",
    )
    .bind(plan_id)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();
    let fresh: Vec<&Value> = people
        .iter()
        .filter(|p| !have.contains(&s(&p["row_id"])))
        .collect();
    if fresh.is_empty() {
        return Ok(0);
    }
    let on: Vec<&Value> = plan["variants"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| v["status"] == "on")
        .collect();
    let keys: Vec<String> = on.iter().map(|v| s(&v["key"])).collect();
    let prior: Vec<(String, Value)> = sqlx::query_as("select variant, coalesce(picks, '{}'::jsonb) from outbound_emails where plan_id::text = $1")
        .bind(plan_id)
        .fetch_all(db)
        .await?;
    let mut used: HashMap<String, i64> = HashMap::new();
    for (v, _) in &prior {
        *used.entry(v.clone()).or_insert(0) += 1;
    }
    let mut counts: HashMap<String, _> = keys
        .iter()
        .map(|k| {
            (
                k.clone(),
                count_picks(
                    &prior
                        .iter()
                        .filter(|r| &r.0 == k)
                        .map(|r| r.1.clone())
                        .collect::<Vec<_>>(),
                ),
            )
        })
        .collect();
    if keys.is_empty() {
        return say("Cannot read properties of undefined (reading 'sets')");
    }
    let mut tx = db.begin().await?;
    for p in &fresh {
        let row = s(&p["row_id"]);
        let key = pick_variant(&keys, &mut used, &row);
        let v = on.iter().find(|v| s(&v["key"]) == key).expect("variant");
        let picks = pick_all(&v["sets"], counts.get_mut(&key).expect("counts"), &row);
        sqlx::query(
            "insert into outbound_emails (plan_id, table_id, row_id, variant, picks, status) values ($1::uuid,$2::uuid,$3::uuid,$4,$5,'writing') on conflict (row_id) do nothing",
        )
        .bind(plan_id)
        .bind(s(&p["table_id"]))
        .bind(&row)
        .bind(&key)
        .bind(&picks)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    enqueue(db, "emails", plan_id).await?;
    Ok(fresh.len())
}

/// Emails for Review, by row, with the day's repeated-sentence check across the segment's personal parts.
pub async fn emails_for(
    db: &PgPool,
    plan_id: &str,
    rows: &[String],
) -> Result<HashMap<String, Value>> {
    let rs: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(x) from (select row_id, variant, subject, body, followup, parts, words, checks, status, edited, facts from outbound_emails where plan_id::text = $1 and row_id::text = any($2)) x",
    )
    .bind(plan_id)
    .bind(rows)
    .fetch_all(db)
    .await?;
    let middle = |r: &Value| r["parts"]["middle"].as_str().unwrap_or("").to_owned();
    let ready: Vec<String> = rs
        .iter()
        .filter(|r| r["status"] == "ready")
        .map(middle)
        .collect();
    let flagged: HashSet<String> = super::similarity::repeated_sentences(&ready)
        .into_iter()
        .map(|x| x.0)
        .collect();
    Ok(rs
        .iter()
        .map(|r| {
            let mut checks = r["checks"].as_array().cloned().unwrap_or_default();
            if r["status"] == "ready" && !flagged.is_empty() && super::similarity::uses_sentence(&middle(r), &flagged) {
                checks.push(json!({ "check": "repeat", "level": "flag", "text": "Shares a sentence with over 20% of today's emails" }));
            }
            let mut o = json!({ "variant": r["variant"], "subject": r["subject"], "body": r["body"], "followup": r["followup"], "words": r["words"], "checks": checks, "status": r["status"], "edited": r["edited"] });
            if r["facts"].is_array() {
                o["facts"] = r["facts"].clone();
            }
            (s(&r["row_id"]), o)
        })
        .collect())
}

/// A reviewer's edit, saved before the push and checked again.
pub async fn save_email_edit(db: &PgPool, ws: &str, row: &str, e: &Value) -> Result<Value> {
    let cur: Value = sqlx::query_scalar(
        "select to_jsonb(e) || jsonb_build_object('workspace_id', p.workspace_id) from outbound_emails e join campaign_plans p on p.id = e.plan_id where e.row_id::text = $1",
    )
    .bind(row)
    .fetch_one(db)
    .await?;
    if s(&cur["workspace_id"]) != ws {
        return say("Not found");
    }
    let (subject, body, followup) = (s(&e["subject"]), s(&e["body"]), s(&e["followup"]));
    if cur["subject"] == e["subject"]
        && cur["body"] == e["body"]
        && cur["followup"] == e["followup"]
    {
        return Ok(
            json!({ "checks": if cur["checks"].is_null() { json!([]) } else { cur["checks"].clone() } }),
        );
    }
    let plan = plan_by_id(db, &s(&cur["plan_id"]))
        .await?
        .unwrap_or_default();
    let v = plan["variants"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|v| v["key"] == cur["variant"]);
    let unnamed: Vec<String> = list_proof(db, ws)
        .await?
        .into_iter()
        .filter(|p| !crate::toolkit::js::truthy(&p["ok_to_name"]))
        .map(|p| s(&p["client"]))
        .collect();
    let optout = s(&cur["parts"]["optout"]);
    let signoff = s(&cur["parts"]["signoff"]);
    let words = (word_count(&body) as i64
        - word_count(&optout) as i64
        - word_count(&signoff) as i64
        - i64::from(body.contains("\nPS ")))
    .max(0);
    let (subject, body, followup) = (
        crate::toolkit::js::trim(&subject).to_owned(),
        crate::toolkit::js::trim(&body).to_owned(),
        crate::toolkit::js::trim(&followup).to_owned(),
    );
    let cta = v.map_or_else(|| "soft".to_owned(), |v| s(&v["cta"]));
    let checks = check_email(
        &Email {
            subject: &subject,
            body: &body,
            followup: &followup,
            words: words as usize,
            optout: &optout,
        },
        &cta,
        None,
        &unnamed,
    );
    sqlx::query("update outbound_emails set subject = $2, body = $3, followup = $4, words = $5, checks = $6, edited = true, updated_at = now() where row_id::text = $1")
        .bind(row)
        .bind(&subject)
        .bind(&body)
        .bind(&followup)
        .bind(words as i32)
        .bind(json!(checks))
        .execute(db)
        .await?;
    Ok(json!({ "checks": checks }))
}

// ---- making and writing the plan (the `outbound_write` job) ---------------------------------------------------------
const OFFER_GONE: &str = "The offer you picked is no longer there. Pick an offer again";
const ON_HOLD: &str = "Waiting for your Claude or ChatGPT · reconnect it to carry on";

/// Starts a plan for a segment: the AI writes it in the background.
pub async fn make_plan(
    db: &PgPool,
    ws: &str,
    table: &str,
    offer_id: Option<&str>,
    note: Option<&str>,
) -> Result<Value> {
    let (scope, name, _) = scope_of(db, table).await?;
    let offers = list_offers(db, ws).await?;
    if offers.is_empty() {
        return say("Set up your offer first");
    }
    let offer = match offer_id.filter(|id| !id.is_empty()) {
        // The offer they picked is gone: never another one in its place.
        Some(id) => match offers.iter().find(|o| s(&o["id"]) == id) {
            Some(o) => o,
            None => return say(OFFER_GONE),
        },
        None => &offers[0],
    };
    let id: String = sqlx::query_scalar(
        "insert into campaign_plans (workspace_id, scope, name, offer_id, status, note) values ($1::uuid, $2, $3, $4::uuid, 'writing', $5)
         on conflict (workspace_id, scope) do update set offer_id = excluded.offer_id, status = 'writing', note = excluded.note, error = null, updated_at = now() returning id::text",
    )
    .bind(ws)
    .bind(&scope)
    .bind(&name)
    .bind(s(&offer["id"]))
    .bind(note)
    .fetch_one(db)
    .await?;
    enqueue(db, "plan", &id).await?;
    Ok(plan_by_id(db, &id).await?.unwrap_or(Value::Null))
}

async fn hold_plan(db: &PgPool, id: &str) -> Result<()> {
    sqlx::query("update campaign_plans set status = 'on_hold', error = $2 where id::text = $1")
        .bind(id)
        .bind(ON_HOLD)
        .execute(db)
        .await?;
    Ok(())
}

/// The job: thesis, variants and their spun sets, the asks judged, 5 samples for real people.
pub async fn build_plan(db: &PgPool, plan_id: &str) -> Result<()> {
    let Some(plan) = plan_by_id(db, plan_id).await? else {
        return Ok(());
    };
    let ws = s(&plan["workspace_id"]);
    let o = super::sender::Out::for_ws(&ws);
    if o.writer_mock && !super::settings::writer_connected(db, &ws).await? {
        return hold_plan(db, plan_id).await;
    }
    let r: Result<()> = async {
        let offer = match plan["offer_id"].as_str() {
            Some(id) => super::offer::get_offer(db, &ws, id).await?,
            None => None,
        };
        let offer = match offer {
            Some(x) => x,
            None if list_offers(db, &ws).await?.is_empty() => {
                return say("Set up your offer first");
            }
            None => return say(OFFER_GONE),
        };
        let proof = list_proof(db, &ws).await?;
        let icp = super::settings::get_settings(db, &ws).await?["icp"].clone();
        let people = scope_people(db, &s(&plan["scope"]), 60).await?;
        let sig = people
            .iter()
            .filter(|p| crate::toolkit::js::truthy(&p["signal"]) || crate::toolkit::js::truthy(&p["first_line"]))
            .count() as f64;
        let signal = sig >= 1f64.max(people.len() as f64 / 2.);
        let fws = pick_frameworks(&offer, &proof, crate::toolkit::js::truthy(&icp["offer"]), signal);
        let draft = if o.writer_mock {
            mock_plan(&offer, &proof, &fws, &s(&plan["name"]))
        } else {
            written_plan(db, &o, &offer, &proof, &fws, &icp, &plan).await?
        };
        let mut variants: Vec<Value> = vec![];
        for (i, v) in draft["variants"].as_array().into_iter().flatten().enumerate() {
            let kinds = judge_asks(db, &ws, &o, v["sets"]["cta"].as_str().unwrap_or("")).await?;
            variants.push(json!({ "key": ((b'A' + i as u8) as char).to_string(), "framework": v["framework"], "offer_id": offer["id"], "cta": v["cta"], "sets": v["sets"], "status": "on", "cta_kinds": kinds }));
        }
        let samples = write_samples(db, &ws, &o, &offer, &proof, &variants, &people[..people.len().min(5)]).await?;
        let mut tx = db.begin().await?;
        sqlx::query("delete from campaign_variants where plan_id::text = $1")
            .bind(plan_id)
            .execute(&mut *tx)
            .await?;
        for (i, v) in variants.iter().enumerate() {
            sqlx::query("insert into campaign_variants (plan_id, key, framework, offer_id, cta, sets, cta_kinds, position) values ($1::uuid,$2,$3,$4::uuid,$5,$6,$7,$8)")
                .bind(plan_id)
                .bind(s(&v["key"]))
                .bind(v["framework"].as_i64().unwrap_or(2) as i32)
                .bind(v["offer_id"].as_str())
                .bind(s(&v["cta"]))
                .bind(&v["sets"])
                .bind(&v["cta_kinds"])
                .bind(i as i32)
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("update campaign_plans set thesis = $2, samples = $3, status = 'draft', error = null, updated_at = now() where id::text = $1")
            .bind(plan_id)
            .bind(s(&draft["thesis"]))
            .bind(json!(samples))
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
    .await;
    match r {
        Ok(()) => Ok(()),
        Err(super::Error::NotConnected(_)) => hold_plan(db, plan_id).await,
        Err(e) => {
            sqlx::query(
                "update campaign_plans set status = 'failed', error = $2 where id::text = $1",
            )
            .bind(plan_id)
            .bind(crate::toolkit::js::slice(&e.to_string(), 300))
            .execute(db)
            .await?;
            Ok(())
        }
    }
}

/// Offer first, then the ask: up to three frameworks this offer and list can feed; a soft and a hard ask if only one fits.
pub fn pick_frameworks(
    offer: &Value,
    proof: &[Value],
    pain: bool,
    signal: bool,
) -> Vec<(i64, &'static str)> {
    use crate::toolkit::js::truthy;
    let kind = s(&offer["type"]);
    let ok = super::frameworks::available(&super::frameworks::Have {
        proof: !proof.is_empty(),
        asset: truthy(&offer["asset_url"]),
        kind: &kind,
        guarantee: truthy(&offer["answers"]["guarantee"]),
        pain,
        signal,
    });
    let pref: [i64; 6] = if kind == "asset" {
        [1, 5, 6, 4, 2, 3]
    } else if truthy(&offer["answers"]["guarantee"]) {
        [3, 2, 5, 4, 6, 1]
    } else {
        [2, 5, 4, 6, 1, 3]
    };
    let picked: Vec<(i64, &str)> = pref
        .iter()
        .filter(|id| ok.iter().any(|f| f.id == **id))
        .take(3)
        .map(|id| (*id, "soft"))
        .collect();
    match picked.len() {
        0 => vec![(2, "soft"), (2, "hard")],
        1 => vec![picked[0], (picked[0].0, "hard")],
        _ => picked,
    }
}

const SOFT: &str = "{Worth a look?|Open to seeing it?|Want me to send it over?|Should I send the details?|Is this worth a reply?|Curious if this fits?}";
const HARD: &str = "{Free for a short call this week?|Open to a quick call on Thursday?|Worth a short call next week?|Can we find a few minutes this week?|Up for a short call this week?}";

/// The stand-in plan (WRITER=mock): thesis and spun sets from the offer and the first proof.
pub fn mock_plan(offer: &Value, proof: &[Value], fws: &[(i64, &str)], name: &str) -> Value {
    use crate::toolkit::js::truthy;
    let p = proof.first();
    let re = |x: &str| regex::Regex::new(x).expect("re");
    let kind = p.map_or_else(String::new, |p| {
        re(r"(?i)^(a|an|the)\s+")
            .replace(&s(&p["kind"]), "")
            .into_owned()
    });
    let who = match p {
        None => String::new(),
        Some(p) if truthy(&p["ok_to_name"]) => s(&p["client"]),
        Some(_) if !kind.is_empty() => {
            let an = kind
                .chars()
                .next()
                .is_some_and(|c| "aeiouAEIOU".contains(c));
            format!("{} {kind}", if an { "an" } else { "a" })
        }
        Some(_) => "a client".into(),
    };
    let res = p.map_or_else(String::new, |p| {
        let r = s(&p["result"]);
        r.strip_suffix('.').map(str::to_owned).unwrap_or(r)
    });
    let tf = p.map_or_else(String::new, |p| {
        re(r"(?i)^(in|within)\s+")
            .replace(&s(&p["timeframe"]), "")
            .into_owned()
    });
    let when = if tf.is_empty() {
        String::new()
    } else {
        format!(" {{in|within|over}} {tf}")
    };
    let cap = {
        let mut c = who.chars();
        match c.next() {
            Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            None => String::new(),
        }
    };
    let ps_set = if p.is_some() {
        format!(
            "{{{{We recently helped|Last quarter we helped|We just helped|This year we helped}} {who} {res}{when}.|{}{who} {res} {{with our help|working with us}}.|{cap} {res}{when} {{after working with us|with us|once we got involved}}.}}",
            if tf.is_empty() {
                String::new()
            } else {
                format!("{{In|Within}} {tf}, ")
            }
        )
    } else {
        String::new()
    };
    let subject = |id: i64| match id {
        1 => "{case study|quick read|how they did it|the write-up|worth a skim|for {{first_name}}}",
        2 => "{quick idea|on us|a small offer|first step|for {{first_name}}|an idea}",
        3 => "{a promise|quick idea|no risk|straight offer|for {{first_name}}}",
        4 => "{quick question|one question|a thought|still manual?|for {{first_name}}}",
        5 => "{noticed this|quick note|saw this|a thought|for {{first_name}}}",
        _ => "{timing|next step|quick thought|after the news|for {{first_name}}}",
    };
    let otype = s(&offer["type"]);
    let variants: Vec<Value> = fws
        .iter()
        .map(|(id, cta)| {
            let cta_set = if otype == "asset" && *cta == "soft" {
                "{Want me to send it over?|Should I send the link?|Worth a look?|Want the link?|Open to a quick read?|Shall I share it?}"
            } else if *cta == "hard" {
                HARD
            } else {
                SOFT
            };
            json!({ "framework": id, "cta": cta, "sets": {
                "subject": subject(*id),
                "greeting": "{Hi|Hey|Hello} {{first_name}},",
                "cta": cta_set,
                "signoff": "{Best|Thanks|Cheers}, {{sendingAccountFirstName}}",
                "ps": if framework(*id).ps { ps_set.clone() } else { String::new() },
                "optout": "{Not relevant? Reply \"pass\" and I won't follow up.|If this isn't for you, just reply \"no thanks\".|Wrong person? Reply \"stop\" and I'll stop.|Not a fit? A quick \"pass\" works and I'll leave it there.|If it's not useful, reply \"no thanks\" and that's it.}",
                "followup": "{{first_name}}, {circling back on this|following up here|bumping this up} in case it got buried. {One more thing|Worth adding|Small detail}: {we usually start within a week|the first step takes about an hour of your time|it works alongside what you use today}.",
            } })
        })
        .collect();
    let label = super::offer::offer_type(&otype)
        .map_or("", |t| t.1)
        .to_lowercase();
    let promise = s(&offer["promise"]);
    let promise = promise.strip_suffix('.').unwrap_or(&promise);
    json!({ "thesis": format!("Offer “{promise}” ({label}) to {}, proof in the PS, a soft ask first.", name.to_lowercase()), "variants": variants })
}

async fn written_plan(
    db: &PgPool,
    o: &super::sender::Out,
    offer: &Value,
    proof: &[Value],
    fws: &[(i64, &str)],
    icp: &Value,
    plan: &Value,
) -> Result<Value> {
    let ws = s(&plan["workspace_id"]);
    let k = crate::write::knowledge::knowledge_for(db, &ws, "outbound").await;
    let fixed: Vec<String> = fws
        .iter()
        .enumerate()
        .map(|(i, (f, cta))| {
            format!(
                "{} = \"{}\" with a {cta} ask",
                (b'A' + i as u8) as char,
                framework(*f).name
            )
        })
        .collect();
    let mut parts = vec![
        format!("Plan one cold-email campaign for the segment \"{}\". Variants are fixed: {}.", s(&plan["name"]), fixed.join("; ")),
        "For each variant write the repeated parts as spintax {a|b|c}, every version meaning the same thing and reading naturally (no odd synonyms):".to_owned(),
        "subject 5 to 8 versions of 1 to 3 words, no numbers, emoji, \"free\" or \"guarantee\"; greeting 3 versions with {{first_name}}; ask 5 to 6 versions (soft = a low-commitment question like \"Worth a look?\", hard = asks for a call); sign-off 3 versions ending with {{sendingAccountFirstName}}; PS 5 versions with one proof line when the framework uses PS proof, otherwise empty; opt-out line 5 versions that rotate the keyword (\"pass\", \"no thanks\", \"stop\"; never \"not now\", which means later), no links; follow-up 5+ versions under 40 words, same thread, one new point, starting with {{first_name}}.".to_owned(),
        "Only use {{first_name}}, {{company}} and {{sendingAccountFirstName}} as variables. A client is named only if marked ok_to_name. No em or en dashes.".to_owned(),
    ];
    if crate::toolkit::js::truthy(&plan["note"]) {
        parts.push(format!(
            "The reviewer asked for changes: {}",
            s(&plan["note"])
        ));
    }
    parts.push("Also write the campaign's idea in one line (thesis).".into());
    let prompt = crate::write::knowledge::with_knowledge(&parts.join("\n\n"), &k);
    let part_schema = json!({ "type": "string", "description": "Spintax {a|b|c} with the number of versions asked for" });
    let props: Map<String, Value> = PARTS
        .iter()
        .map(|p| ((*p).to_owned(), part_schema.clone()))
        .collect();
    let schema = json!({ "type": "object", "properties": { "thesis": { "type": "string" }, "variants": { "type": "array", "items": { "type": "object", "properties": props, "required": PARTS } } }, "required": ["thesis", "variants"] });
    let otype = s(&offer["type"]);
    let ctx = json!({
        "offer": { "type": super::offer::offer_type(&otype).map_or("", |t| t.1), "promise": offer["promise"], "asset": offer["asset_url"] },
        "proof": proof.iter().map(|p| json!({ "client": p["client"], "result": p["result"], "timeframe": p["timeframe"], "ok_to_name": p["ok_to_name"] })).collect::<Vec<_>>(),
        "buyers": if icp["titles"].is_null() { json!([]) } else { icp["titles"].clone() },
        "what_we_sell": if icp["offer"].is_null() { json!("") } else { icp["offer"].clone() },
    });
    let (out, _) = super::replies::write_field(o, &prompt, Some(&schema), &ctx).await?;
    let dash = |t: String| t.replace(['—', '–'], ",");
    let vs = out["variants"].as_array().cloned().unwrap_or_default();
    let variants: Vec<Value> = fws
        .iter()
        .enumerate()
        .map(|(i, (f, cta))| {
            let sets: Map<String, Value> = PARTS
                .iter()
                .map(|p| {
                    (
                        (*p).to_owned(),
                        json!(dash(vs.get(i).map_or_else(String::new, |v| s(&v[*p])))),
                    )
                })
                .collect();
            json!({ "framework": f, "cta": cta, "sets": sets })
        })
        .collect();
    Ok(json!({ "thesis": dash(s(&out["thesis"])), "variants": variants }))
}

/// Each ask version judged soft or hard once per plan (Jev, or a plain rule with mock data).
async fn judge_asks(db: &PgPool, ws: &str, o: &super::sender::Out, set: &str) -> Result<Value> {
    let mut out = Map::new();
    let hard = regex::Regex::new(
        r"(?i)\b(call|meeting|meet|book|calendar|minutes?|chat (on|this|next))\b",
    )
    .expect("re");
    for (i, v) in versions_of(set).iter().enumerate() {
        if !o.live_judge {
            out.insert(
                i.to_string(),
                json!(if hard.is_match(v) { "hard" } else { "soft" }),
            );
            continue;
        }
        let (label, cost) = crate::abm::classify(
            "Is this cold-email ask soft (a low-commitment yes/no or offer to send something) or hard (asks for a call or meeting)?",
            &["soft".to_owned(), "hard".to_owned()],
            vec![("ask".into(), json!(v))],
            ws,
        )
        .await
        .map_err(|e| super::Error::Say(e.to_string()))?;
        let _ = gtm_engine::credits::charge(db, ws, cost, "judge", crate::abm::credits()).await;
        out.insert(i.to_string(), json!(label));
    }
    Ok(Value::Object(out))
}

async fn write_samples(
    db: &PgPool,
    ws: &str,
    o: &super::sender::Out,
    offer: &Value,
    proof: &[Value],
    variants: &[Value],
    people: &[Value],
) -> Result<Vec<Value>> {
    let mut used: HashMap<String, i64> = HashMap::new();
    let keys: Vec<String> = variants.iter().map(|v| s(&v["key"])).collect();
    let mut counts: HashMap<String, _> =
        keys.iter().map(|k| (k.clone(), count_picks(&[]))).collect();
    let mut out = vec![];
    for p in people {
        let row = s(&p["row_id"]);
        let key = pick_variant(&keys, &mut used, &row);
        let v = variants
            .iter()
            .find(|x| s(&x["key"]) == key)
            .expect("variant");
        let picks = pick_all(&v["sets"], counts.get_mut(&key).expect("counts"), &row);
        let (middle, facts) = write_middle(db, ws, o, offer, proof, v, p, &[], &[], 0).await?;
        let mut smp = json!({ "row_id": row, "name": p["name"], "company": p["company"], "title": p["title"], "variant": key, "middle": middle, "picks": picks });
        if let Some(f) = facts {
            smp["facts"] = json!(f);
        }
        out.push(smp);
    }
    Ok(out)
}

/// The person's personal part, on the AI (WRITER=mock: plain lines from the facts).
#[allow(clippy::too_many_arguments)]
async fn write_middle(
    db: &PgPool,
    ws: &str,
    o: &super::sender::Out,
    offer: &Value,
    proof: &[Value],
    v: &Value,
    p: &Value,
    avoid: &[String],
    reasons: &[String],
    attempt: u64,
) -> Result<(String, Option<Vec<String>>)> {
    let f = framework(v["framework"].as_i64().unwrap_or(2));
    let pl = proof.first().and_then(super::offer::proof_line);
    let promise = s(&offer["promise"]);
    if o.writer_mock {
        let sig = if crate::toolkit::js::truthy(&p["signal"]) {
            s(&p["signal"])
        } else {
            s(&p["first_line"])
        };
        let (co, title) = (s(&p["company"]), s(&p["title"]));
        let shorter = reasons
            .iter()
            .any(|r| r.contains("over 45") || r.contains("over 75"));
        return Ok((
            super::frameworks::mock_middle(
                f,
                &super::frameworks::Facts {
                    company: &co,
                    title: Some(title.as_str()).filter(|t| !t.is_empty()),
                    signal: Some(sig.as_str()).filter(|t| !t.is_empty()),
                    promise: &promise,
                    proof: pl.as_deref(),
                },
                attempt,
                avoid,
                shorter,
            ),
            None,
        ));
    }
    let k = crate::write::knowledge::knowledge_for(db, ws, "outbound").await;
    let asset = offer["asset_url"].as_str().map(str::to_owned);
    let prompt = super::frameworks::writer_prompt(
        f,
        &super::frameworks::PromptIn {
            promise: &promise,
            asset: asset.as_deref(),
            proof: pl.as_deref(),
            avoid,
            reasons,
        },
    );
    let prompt = crate::write::knowledge::with_knowledge(&prompt, &k);
    let ctx = json!({ "first_name": first_name(&s(&p["name"])), "company": s(&p["company"]), "title": s(&p["title"]), "signal": s(&p["signal"]), "research": s(&p["first_line"]) });
    let (out, raw) = super::replies::write_field(o, &prompt, None, &ctx).await?;
    let text = s(&out["text"])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let (_, used) = crate::write::knowledge::take_used(&raw, &k);
    Ok((text, Some(used)))
}

// ---- edits to the plan, approve, ask for changes -----------------------------------------------------------------
async fn own_plan(db: &PgPool, ws: &str, id: &str) -> Result<Value> {
    match plan_by_id(db, id).await? {
        Some(p) if s(&p["workspace_id"]) == ws => Ok(p),
        _ => say("Plan not found"),
    }
}

pub async fn save_plan(db: &PgPool, ws: &str, id: &str, patch: &Value) -> Result<Value> {
    let plan = own_plan(db, ws, id).await?;
    if !patch["thesis"].is_null() {
        sqlx::query(
            "update campaign_plans set thesis = $2, updated_at = now() where id::text = $1",
        )
        .bind(id)
        .bind(crate::toolkit::js::trim(&s(&patch["thesis"])))
        .execute(db)
        .await?;
    }
    let o = super::sender::Out::for_ws(ws);
    for v in patch["variants"].as_array().into_iter().flatten() {
        let Some(cur) = plan["variants"]
            .as_array()
            .and_then(|a| a.iter().find(|x| x["key"] == v["key"]))
        else {
            continue;
        };
        let mut sets = cur["sets"].as_object().cloned().unwrap_or_default();
        for (k, x) in v["sets"].as_object().into_iter().flatten() {
            sets.insert(k.clone(), x.clone());
        }
        let new_cta = if v["sets"]["cta"].is_null() {
            &cur["sets"]["cta"]
        } else {
            &v["sets"]["cta"]
        };
        let changed = *new_cta != cur["sets"]["cta"];
        let kinds = if changed {
            judge_asks(
                db,
                ws,
                &o,
                sets.get("cta").and_then(Value::as_str).unwrap_or(""),
            )
            .await?
        } else {
            cur["cta_kinds"].clone()
        };
        let or = |k: &str| {
            if v[k].is_null() {
                cur[k].clone()
            } else {
                v[k].clone()
            }
        };
        sqlx::query("update campaign_variants set framework = $3, cta = $4, sets = $5, status = $6, cta_kinds = $7 where plan_id::text = $1 and key = $2")
            .bind(id)
            .bind(s(&v["key"]))
            .bind(crate::toolkit::js::to_number(&or("framework")) as i32)
            .bind(s(&or("cta")))
            .bind(Value::Object(sets))
            .bind(s(&or("status")))
            .bind(kinds)
            .execute(db)
            .await?;
    }
    plan_view(db, &plan_by_id(db, id).await?.unwrap_or(Value::Null)).await
}

pub async fn approve_plan(db: &PgPool, ws: &str, id: &str) -> Result<Value> {
    let plan = own_plan(db, ws, id).await?;
    let view = plan_view(db, &plan).await?;
    let vs = view["variants"].as_array().cloned().unwrap_or_default();
    let bad: Vec<&Value> = vs
        .iter()
        .filter(|v| v["status"] == "on" && v["must_fix_count"].as_i64().unwrap_or(0) > 0)
        .collect();
    if !bad.is_empty() {
        let n: i64 = bad
            .iter()
            .map(|v| v["must_fix_count"].as_i64().unwrap_or(0))
            .sum();
        let keys: Vec<String> = bad.iter().map(|v| s(&v["key"])).collect();
        return say(format!(
            "Fix {n} {} in variant {} first",
            if n == 1 { "problem" } else { "problems" },
            keys.join(", ")
        ));
    }
    if !vs.iter().any(|v| v["status"] == "on") {
        return say("Switch on at least one variant");
    }
    sqlx::query("update campaign_plans set status = 'approved', approved_at = now(), updated_at = now() where id::text = $1")
        .bind(id)
        .execute(db)
        .await?;
    ensure_emails(db, ws, id).await?;
    plan_view(db, &plan_by_id(db, id).await?.unwrap_or(Value::Null)).await
}

/// Back to the writer with the reviewer's note; emails not yet pushed are written again from the new plan.
pub async fn ask_changes(db: &PgPool, ws: &str, id: &str, note: &str) -> Result<()> {
    own_plan(db, ws, id).await?;
    sqlx::query("delete from outbound_emails where plan_id::text = $1 and row_id not in (select row_id from sends where row_id is not null)")
        .bind(id)
        .execute(db)
        .await?;
    let n = crate::toolkit::js::trim(note).to_owned();
    sqlx::query("update campaign_plans set status = 'writing', note = $2, approved_at = null, updated_at = now() where id::text = $1")
        .bind(id)
        .bind((!n.is_empty()).then_some(n))
        .execute(db)
        .await?;
    enqueue(db, "plan", id).await
}

/// The job: write each waiting email, run the checks, one rewrite on a failure or a too-similar email.
pub async fn write_emails(db: &PgPool, plan_id: &str, batch: i64) -> Result<()> {
    use super::similarity::{PAIR_LIMIT, overlap_sets, trigrams};
    let Some(plan) = plan_by_id(db, plan_id).await? else {
        return Ok(());
    };
    let ws = s(&plan["workspace_id"]);
    let o = super::sender::Out::for_ws(&ws);
    let waiting: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(e) from outbound_emails e where plan_id::text = $1 and status in ('writing', 'on_hold') order by created_at limit $2",
    )
    .bind(plan_id)
    .bind(batch)
    .fetch_all(db)
    .await?;
    if waiting.is_empty() {
        return Ok(());
    }
    if o.writer_mock && !super::settings::writer_connected(db, &ws).await? {
        let ids: Vec<String> = waiting.iter().map(|w| s(&w["id"])).collect();
        sqlx::query("update outbound_emails set status = 'on_hold' where id::text = any($1)")
            .bind(ids)
            .execute(db)
            .await?;
        return Ok(());
    }
    let offers_list = list_offers(db, &ws).await?;
    let offers: HashMap<String, Value> = offers_list
        .iter()
        .map(|o| (s(&o["id"]), o.clone()))
        .collect();
    let proof = list_proof(db, &ws).await?;
    let unnamed: Vec<String> = proof
        .iter()
        .filter(|p| !crate::toolkit::js::truthy(&p["ok_to_name"]))
        .map(|p| s(&p["client"]))
        .collect();
    let ids: HashSet<String> = waiting.iter().map(|w| s(&w["row_id"])).collect();
    let people: HashMap<String, Value> = people_in(db, &s(&plan["scope"]), usize::MAX, Some(&ids))
        .await?
        .into_iter()
        .map(|p| (s(&p["row_id"]), p))
        .collect();
    let done_bodies: Vec<String> = sqlx::query_scalar(
        "select coalesce(body, '') from outbound_emails where plan_id::text = $1 and status = 'ready' order by updated_at desc limit 1000",
    )
    .bind(plan_id)
    .fetch_all(db)
    .await?;
    let mut done: Vec<(String, HashSet<String>)> = done_bodies
        .into_iter()
        .map(|b| {
            let g = trigrams(&b);
            (b, g)
        })
        .collect();
    let all_picks: Vec<(String, Value)> = sqlx::query_as("select variant, coalesce(picks, '{}'::jsonb) from outbound_emails where plan_id::text = $1")
        .bind(plan_id)
        .fetch_all(db)
        .await?;
    let variants = plan["variants"].as_array().cloned().unwrap_or_default();
    let mut counts: HashMap<String, std::collections::BTreeMap<String, Vec<i64>>> = variants
        .iter()
        .map(|v| {
            let k = s(&v["key"]);
            let pk: Vec<Value> = all_picks
                .iter()
                .filter(|x| x.0 == k)
                .map(|x| x.1.clone())
                .collect();
            (k, count_picks(&pk))
        })
        .collect();
    let nearest = |done: &[(String, HashSet<String>)], body: &str| -> f64 {
        let a = trigrams(body);
        done.iter()
            .map(|d| overlap_sets(&a, &d.1))
            .fold(0., f64::max)
    };
    let fail = |id: String, check: &'static str, text: String| async move {
        sqlx::query("update outbound_emails set status = 'failed', checks = $2 where id::text = $1")
            .bind(id)
            .bind(json!([{ "check": check, "level": "block", "text": text }]))
            .execute(db)
            .await
    };
    for w in &waiting {
        let wid = s(&w["id"]);
        let p = people.get(&s(&w["row_id"]));
        let v = variants.iter().find(|x| x["key"] == w["variant"]);
        let oid = v
            .and_then(|v| v["offer_id"].as_str())
            .map(str::to_owned)
            .or_else(|| plan["offer_id"].as_str().map(str::to_owned))
            .unwrap_or_default();
        let (Some(p), Some(v)) = (p, v) else {
            fail(wid, "data", "Person or variant no longer there".into()).await?;
            continue;
        };
        let Some(offer) = offers.get(&oid) else {
            fail(wid, "data", OFFER_GONE.into()).await?;
            continue;
        };
        let r: Result<()> = async {
            let mut picks = if w["picks"].is_object() { w["picks"].clone() } else { json!({}) };
            let (name, co) = (s(&p["name"]), s(&p["company"]));
            let fill = |t: &str| fill_vars(t, &name, &co);
            let build = |middle: &str, pk: &Value| {
                let r = resolve(&v["sets"], pk);
                let g = |k: &str| r.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
                let parts: Map<String, Value> = [
                    ("subject", fill(&g("subject"))),
                    ("greeting", fill(&g("greeting"))),
                    ("middle", fill(middle)),
                    ("cta", fill(&g("cta"))),
                    ("signoff", g("signoff")),
                    ("ps", fill(&g("ps"))),
                    ("optout", fill(&g("optout"))),
                    ("followup", fill(&g("followup"))),
                ]
                .into_iter()
                .map(|(k, x)| (k.to_owned(), json!(x)))
                .collect();
                let e = assemble(&parts);
                let words = body_words(&parts);
                let kind = pk["cta"].as_i64().map_or_else(|| "-1".to_owned(), |x| x.to_string());
                let cta_kind = v["cta_kinds"][&kind].as_str().map(str::to_owned);
                let optout = s(&parts["optout"]);
                let problems = check_email(
                    &Email { subject: e["subject"].as_str().unwrap_or(""), body: e["body"].as_str().unwrap_or(""), followup: e["followup"].as_str().unwrap_or(""), words, optout: &optout },
                    &s(&v["cta"]),
                    cta_kind.as_deref(),
                    &unnamed,
                );
                (parts, e, words, problems)
            };
            let mut tries = 0;
            let (mut middle, mut used) = write_middle(db, &ws, &o, offer, &proof, v, p, &[], &[], 0).await?;
            let mut out = build(&middle, &picks);
            let sim = nearest(&done, out.1["body"].as_str().unwrap_or(""));
            let fixable: Vec<String> = out
                .3
                .iter()
                .filter(|x| ["length", "punctuation", "spam", "placeholders", "names"].contains(&x["check"].as_str().unwrap_or("")))
                .map(|x| s(&x["text"]))
                .collect();
            if !fixable.is_empty() || sim > PAIR_LIMIT {
                tries += 1;
                if sim > PAIR_LIMIT {
                    let c = counts.entry(s(&v["key"])).or_insert_with(|| count_picks(&[]));
                    for part in PARTS {
                        let n = versions_of(v["sets"][part].as_str().unwrap_or("")).len();
                        if n < 2 || part == "subject" || part == "followup" {
                            continue;
                        }
                        let old = picks[part].as_i64().unwrap_or(0);
                        let cp = c.entry(part.to_owned()).or_default();
                        while cp.len() < n {
                            cp.push(0);
                        }
                        if let Some(x) = cp.get_mut(old as usize) {
                            *x = (*x - 1).max(0);
                        }
                        let min = cp.iter().take(n).copied().min().unwrap_or(0);
                        let (mut best, mut best_score) = (old, 2.);
                        for (i, used) in cp.iter().take(n).enumerate() {
                            if *used > min {
                                continue;
                            }
                            let mut pk = picks.clone();
                            pk[part] = json!(i);
                            let sc = nearest(&done, build(&middle, &pk).1["body"].as_str().unwrap_or(""));
                            if sc < best_score {
                                best_score = sc;
                                best = i as i64;
                            }
                        }
                        picks[part] = json!(best);
                        if let Some(x) = cp.get_mut(best as usize) {
                            *x += 1;
                        }
                    }
                    out = build(&middle, &picks);
                }
                let avoid: Vec<String> = if sim > PAIR_LIMIT {
                    let a = trigrams(out.1["body"].as_str().unwrap_or(""));
                    let mut scored: Vec<(f64, &String)> = done.iter().map(|d| (overlap_sets(&a, &d.1), &d.0)).collect();
                    scored.sort_by(|x, y| y.0.partial_cmp(&x.0).unwrap_or(std::cmp::Ordering::Equal));
                    scored.into_iter().take(5).map(|x| crate::toolkit::js::slice(x.1, 400)).collect()
                } else {
                    vec![]
                };
                let w1 = write_middle(db, &ws, &o, offer, &proof, v, p, &avoid, &fixable, 1).await?;
                middle = w1.0;
                used = w1.1;
                out = build(&middle, &picks);
            }
            let body = s(&out.1["body"]);
            let sim2 = nearest(&done, &body);
            let mut problems = out.3.clone();
            if sim2 > PAIR_LIMIT {
                problems.push(json!({ "check": "similar", "level": "flag", "text": format!("{}% like another email in this campaign", crate::toolkit::js::num_str(crate::toolkit::js::round(sim2 * 100.))) }));
            }
            done.push((body.clone(), trigrams(&body)));
            sqlx::query("update outbound_emails set subject = $2, body = $3, followup = $4, parts = $5, words = $6, checks = $7, tries = $8, picks = $9, facts = $10::jsonb, status = 'ready', updated_at = now() where id::text = $1")
                .bind(&wid)
                .bind(s(&out.1["subject"]))
                .bind(&body)
                .bind(s(&out.1["followup"]))
                .bind(Value::Object(out.0.clone()))
                .bind(out.2 as i32)
                .bind(json!(problems))
                .bind(tries)
                .bind(&picks)
                .bind(used.map(|u| json!(u)))
                .execute(db)
                .await?;
            Ok(())
        }
        .await;
        match r {
            Ok(()) => {}
            Err(super::Error::NotConnected(_)) => {
                sqlx::query("update outbound_emails set status = 'on_hold' where plan_id::text = $1 and status = 'writing'")
                    .bind(plan_id)
                    .execute(db)
                    .await?;
                return Ok(());
            }
            Err(e) => {
                fail(
                    wid,
                    "writer",
                    crate::toolkit::js::slice(&e.to_string(), 200),
                )
                .await?;
            }
        }
    }
    if waiting.len() as i64 == batch {
        enqueue(db, "emails", plan_id).await?;
    }
    Ok(())
}
