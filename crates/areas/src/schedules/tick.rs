//! `schedules_tick`, every 15 minutes (Node: `tick` in `pipeline/schedules/engine.ts`). Works out which company
//! schedules are due and hands each to a `schedule_run` job on the side that runs it today, instead of running them
//! one after another inside the tick (cleanup.md 4.1). Same rules as Node: a row is made for each schedule the first
//! time (off, except competitor ad checks); a due schedule that doesn't apply yet moves to its next time; a skipped
//! one is marked skipped. One query for every company's rows instead of one per company and schedule.

use super::timing::{Cadence, next_at};
use gtm_jobs::{
    NewJob,
    route::{Added, enqueue},
};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use std::collections::HashMap;

/// What each schedule needs before it can run, on the company's Search doc (and its own settings when added).
#[derive(Clone, Copy)]
pub(super) enum Needs {
    Site,
    Pages,
    Published,
    Questions,
    Competitor,
    Nothing,
    Domain,
    KeywordsOrPages,
    ChosenQuestions,
    EmailAndRecipients,
}

pub(super) struct Def {
    pub(super) key: String,
    pub(super) dflt: Value,
    max: Option<i32>,
    starts_on: bool,
    needs: Needs,
    params: Value,
}

pub(super) fn registry() -> Vec<Def> {
    let d = |key: &str, dflt: Value, needs: Needs| Def {
        key: key.into(),
        dflt,
        max: None,
        starts_on: false,
        needs,
        params: json!({}),
    };
    let mut v = vec![
        d(
            "search.competitor_refresh",
            json!({"every":"month","weekday":1,"nth":1,"time":"10:30"}),
            Needs::Site,
        ),
        d(
            "search.new_fill",
            json!({"every":"week","weekday":1,"time":"10:00"}),
            Needs::Site,
        ),
        d(
            "search.rank_check",
            json!({"every":"week","weekday":1,"time":"11:30"}),
            Needs::Pages,
        ),
        d(
            "search.page_check",
            json!({"every":"week","weekday":1,"time":"11:45"}),
            Needs::Published,
        ),
        d(
            "search.ai_check",
            json!({"every":"week","weekday":1,"time":"12:30"}),
            Needs::Questions,
        ),
        d(
            "workspace.site_reread",
            json!({"every":"week","weekday":3,"time":"09:00"}),
            Needs::Site,
        ),
        d(
            "competitors.watch_daily",
            json!({"every":"night","weekday":1,"time":"07:00"}),
            Needs::Competitor,
        ),
    ];
    for p in ["linkedin", "google", "meta", "tiktok"] {
        let mut ads = d(
            &format!("competitors.ads_{p}"),
            json!({"every":"week","weekday":1,"time":"09:00"}),
            Needs::Competitor,
        );
        ads.starts_on = true;
        v.push(ads);
    }
    v.push(d(
        "competitors.people_posts",
        json!({"every":"week","weekday":1,"time":"09:30"}),
        Needs::Competitor,
    ));
    v.push(d(
        "social.trending",
        json!({"every":"night","time":"07:00"}),
        Needs::Nothing,
    ));
    // `search.triggered` is a rule, not timed: never run by the tick.
    v
}

/// Schedules a company added itself (Node: `ADDABLE`), by type.
pub(super) fn addable(kind: &str) -> Option<(Value, Needs)> {
    Some(match kind {
        "search.watch_competitor" => (
            json!({"every":"week","weekday":1,"time":"10:00"}),
            Needs::Domain,
        ),
        "search.rank_market" => (
            json!({"every":"week","weekday":1,"time":"11:30"}),
            Needs::KeywordsOrPages,
        ),
        "search.ai_questions" => (
            json!({"every":"week","weekday":1,"time":"12:30"}),
            Needs::ChosenQuestions,
        ),
        "social.linkedin_read" => (
            json!({"every":"week","weekday":1,"time":"09:30"}),
            Needs::Site,
        ),
        "workspace.cmo_email" => (
            json!({"every":"month","weekday":1,"nth":1,"time":"09:00"}),
            Needs::EmailAndRecipients,
        ),
        _ => return None,
    })
}

/// JavaScript truthiness.
pub(super) fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

pub(super) fn js_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        Value::Array(a) => a
            .iter()
            .map(|x| {
                if x.is_null() {
                    String::new()
                } else {
                    js_string(x)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
        other => other.to_string(),
    }
}

/// Node's `clean`: a list, or text split on new lines and commas; trimmed, blanks dropped, at most `max`.
pub(super) fn clean(v: &Value, max: usize) -> Vec<String> {
    let parts: Vec<String> = match v {
        Value::Array(a) => a.iter().map(js_string).collect(),
        Value::Null => vec![],
        other => js_string(other)
            .split(['\n', ','])
            .map(str::to_owned)
            .collect(),
    };
    parts
        .into_iter()
        .map(|x| x.trim().to_owned())
        .filter(|x| !x.is_empty())
        .take(max)
        .collect()
}

pub(super) fn list<'a>(doc: &'a Value, key: &str) -> &'a [Value] {
    doc.get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

pub(super) fn live_pages(doc: &Value) -> usize {
    list(doc, "pages")
        .iter()
        .filter(|p| {
            p.get("keyword").is_some_and(truthy)
                && !matches!(
                    p.get("state").and_then(Value::as_str),
                    Some("proposed" | "stopped")
                )
        })
        .count()
}

fn applies(needs: Needs, doc: &Value, params: &Value, email_ready: bool) -> bool {
    let site = doc.pointer("/context/site").is_some_and(truthy);
    match needs {
        Needs::Site => site,
        Needs::Pages => live_pages(doc) > 0,
        Needs::Published => !crate::search::page_check::published(doc).is_empty(),
        Needs::Questions => list(doc, "prompts").iter().any(|p| {
            p.get("text")
                .and_then(Value::as_str)
                .is_some_and(|t| !t.trim().is_empty())
        }),
        Needs::Competitor => list(doc, "competitors").iter().any(|c| {
            c.get("domain").is_some_and(truthy) && c.get("on") != Some(&Value::Bool(false))
        }),
        Needs::Nothing => true,
        Needs::Domain => params.get("domain").is_some_and(truthy),
        Needs::KeywordsOrPages => {
            !clean(params.get("keywords").unwrap_or(&Value::Null), 25).is_empty()
                || live_pages(doc) > 0
        }
        Needs::ChosenQuestions => {
            !clean(params.get("questions").unwrap_or(&Value::Null), 25).is_empty()
        }
        Needs::EmailAndRecipients => {
            email_ready && !clean(params.get("recipients").unwrap_or(&Value::Null), 20).is_empty()
        }
    }
}

/// The schedule's default timing with the company's changes on top, in the company's zone.
pub(super) fn cadence_of(dflt: &Value, saved: Option<&Value>, tz: &str) -> Cadence {
    let mut c = dflt.clone();
    if let (Some(o), Some(Value::Object(s))) = (c.as_object_mut(), saved) {
        for (k, v) in s {
            o.insert(k.clone(), v.clone());
        }
    }
    c["tz"] = json!(tz);
    serde_json::from_value(c).unwrap_or_else(|_| {
        let mut d = dflt.clone();
        d["tz"] = json!(tz);
        serde_json::from_value(d).expect("defaults are valid")
    })
}

#[derive(Debug, PartialEq, Eq)]
pub struct Outcome {
    pub company_id: String,
    pub key: String,
    /// queued | skipped | not_yet (doesn't apply yet, moved to its next time)
    pub status: &'static str,
}

/// Settings from the environment that decide whether schedules run at all.
pub struct Env {
    /// Node: `dataConnected()`, asked about each company: its own data key or the server's is set. A company
    /// without one runs no schedule.
    pub data_connected: Box<dyn Fn(&str) -> bool + Send + Sync>,
    /// Node: `emailReady()`, email sending is set up.
    pub email_ready: bool,
}

pub async fn tick(db: &PgPool, now_ms: i64, env: &Env) -> Result<Vec<Outcome>, sqlx::Error> {
    let companies = sqlx::query(
        "select s.company_id as id, s.doc, w.tz from company_state s join workspaces w on w.id::text = s.company_id
         where s.key = 'search' and not w.paused",
    )
    .fetch_all(db)
    .await?;
    let ids: Vec<String> = companies.iter().map(|r| r.get("id")).collect();
    let rows = sqlx::query(
        "select company_id, key, enabled, cadence, skip_next, (extract(epoch from next_at) * 1000)::bigint as next_ms, type, params
         from schedules where company_id = any($1) order by updated_at",
    )
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let mut by_company: HashMap<String, Vec<sqlx::postgres::PgRow>> = HashMap::new();
    for r in rows {
        by_company.entry(r.get("company_id")).or_default().push(r);
    }
    let base = registry();
    let mut out = vec![];
    for c in &companies {
        let id: String = c.get("id");
        if !(env.data_connected)(&id) {
            continue;
        }
        let doc: Value = c.get("doc");
        let tz_name = {
            let tz: Option<String> = c.get("tz");
            let valid = tz
                .as_deref()
                .is_some_and(|t| jiff::tz::TimeZone::get(t).is_ok());
            if valid {
                tz.unwrap_or_default()
            } else {
                super::timing::DEFAULT_TZ.to_owned()
            }
        };
        let saved = by_company.remove(&id).unwrap_or_default();
        let added = saved.iter().filter_map(|r| {
            let kind: Option<String> = r.get("type");
            let (dflt, needs) = addable(kind.as_deref()?)?;
            Some(Def {
                key: r.get("key"),
                dflt,
                max: None,
                starts_on: false,
                needs,
                params: r.get("params"),
            })
        });
        let defs: Vec<Def> = base
            .iter()
            .map(|d| Def {
                key: d.key.clone(),
                dflt: d.dflt.clone(),
                params: json!({}),
                ..*d
            })
            .chain(added)
            .collect();
        for d in &defs {
            if let Err(e) = one(
                db,
                &id,
                &doc,
                &tz_name,
                d,
                saved.iter().find(|r| r.get::<String, _>("key") == d.key),
                now_ms,
                env,
                &mut out,
            )
            .await
            {
                eprintln!("schedule {id} {}: {e}", d.key);
            }
        }
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
async fn one(
    db: &PgPool,
    id: &str,
    doc: &Value,
    tz: &str,
    d: &Def,
    row: Option<&sqlx::postgres::PgRow>,
    now_ms: i64,
    env: &Env,
    out: &mut Vec<Outcome>,
) -> Result<(), sqlx::Error> {
    let at = |ms: i64| {
        jiff::Timestamp::from_millisecond(ms)
            .map(|t| t.to_string())
            .unwrap_or_default()
    };
    let Some(row) = row else {
        // First time: make the row with its first time (off, except the ones that start on). Not due this tick.
        let first = next_at(&cadence_of(&d.dflt, None, tz), now_ms, None);
        sqlx::query(
            "insert into schedules (company_id, key, next_at, max_per_month, enabled) values ($1, $2, $3::timestamptz, $4, $5)
             on conflict do nothing",
        )
        .bind(id)
        .bind(&d.key)
        .bind(at(first))
        .bind(d.max)
        .bind(d.starts_on)
        .execute(db)
        .await?;
        return Ok(());
    };
    let next: Option<i64> = row.get("next_ms");
    if !row.get::<bool, _>("enabled") || next.is_none_or(|n| n > now_ms) {
        return Ok(());
    }
    let saved: Option<Value> = row.get("cadence");
    let cad = cadence_of(&d.dflt, saved.as_ref(), tz);
    if !applies(d.needs, doc, &d.params, env.email_ready) {
        sqlx::query(
            "update schedules set next_at = $3::timestamptz where company_id = $1 and key = $2",
        )
        .bind(id)
        .bind(&d.key)
        .bind(at(next_at(&cad, now_ms, None)))
        .execute(db)
        .await?;
        out.push(Outcome {
            company_id: id.into(),
            key: d.key.clone(),
            status: "not_yet",
        });
        return Ok(());
    }
    if row.get::<bool, _>("skip_next") {
        // Skipped once; a missed run never piles up (the next time is worked out from now).
        sqlx::query(
            "update schedules set skip_next = false, last_status = 'skipped', last_at = now(), next_at = $3::timestamptz
             where company_id = $1 and key = $2",
        )
        .bind(id)
        .bind(&d.key)
        .bind(at(next_at(&cad, now_ms, Some(now_ms))))
        .execute(db)
        .await?;
        out.push(Outcome {
            company_id: id.into(),
            key: d.key.clone(),
            status: "skipped",
        });
        return Ok(());
    }
    queue(db, id, d, out).await
}

/// One `schedule_run` per company and schedule, with the job key Node's own Run now uses; never a second while one
/// waits or runs. The run itself (Node: `runOne`) works out the next time when it finishes.
async fn queue(db: &PgPool, id: &str, d: &Def, out: &mut Vec<Outcome>) -> Result<(), sqlx::Error> {
    // `scheduled`: a failed run retries once an hour later and the next time is worked out from now (Node's tick calls
    // runOne without `now`); Run now (cards.rs) keeps the time that was already set.
    let job = NewJob::new(
        "schedule_run",
        json!({"companyId": id, "key": d.key, "scheduled": true}),
    )
    .key(format!("schedule:{id}:{}", d.key))
    .max_attempts(1);
    if enqueue(db, job, true).await? != Added::Skipped {
        out.push(Outcome {
            company_id: id.into(),
            key: d.key.clone(),
            status: "queued",
        });
    }
    Ok(())
}
