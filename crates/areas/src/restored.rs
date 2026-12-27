//! After a backup is put back. The restore also puts back what was waiting to go out, so
//! posts, emails, mail and paid work that went out since the backup would go out again. Before anything runs:
//!
//! 1. `receipts` (from the database being replaced, while it can still be read): the once-only records made since the
//!    backup, and which waiting work finished. A new computer has none.
//! 2. `hold` (one transaction, after the migrations and before the server and worker start): the receipts go in, and
//!    everything outward that was due by now, approved or already started is held. If that fails for a kind, the app opens
//!    but nothing goes out until it works (`open`, `try_again`). What a receipt shows as finished is
//!    marked so and asks nothing. The rest is on one Work card, "These may already have gone out". Later things keep
//!    their time.
//! 3. `answer`: each item's "It went out" or "Send it now". "Send it now" puts the item back as it was, due now, so it
//!    goes the usual way with all its usual checks.
//!
//! Work that runs from the queue is held by a run time far away (`PARKED`), so every rule for lost or stopped work still
//! sees it as waiting.
use crate::b::schedules as sch;
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, Row};
use std::collections::HashSet;

type R<T> = Result<T, sqlx::Error>;

/// When held queue work runs: never by itself.
pub const PARKED: &str = "2999-01-01 00:00:00+00";
/// The Work card's kind (`needs_attention.action`): only its own buttons answer it.
pub const CARD: &str = "restored";
pub const TITLE: &str = "These may already have gone out";
const WENT: &str = "It went out before the backup was restored";
/// On the Approve card of paid or in-app work that finished after the backup: it asks for a new yes.
pub const LOST: &str = "This finished after the backup, but its result isn't in it";
/// The same, for work still going when the backup was put back.
pub const CUT_OFF: &str = "This was still running when the backup was restored. It may have finished and been charged, but its result isn't here";
const WAY_ON: &str = "Approve runs it again at its price. Not now goes on without it.";

/// Chat-first jobs that send nothing and buy nothing: they carry on by themselves. Any other kind is asked about.
const FREE_JOBS: &[&str] = &[
    "chief.ask",
    "chief.chatAnswer",
    "chief.brief",
    "chief.weekly",
    "chief.teamReview",
    "plan.advance",
    "plan.round",
    "plan.task",
    "triggers.match",
    "trigger.ask",
    "pages.check",
    "site.readRest",
    "outbound.pollReplies",
    "search.gscSync",
    "linkedin.planWeek",
    "linkedin.writePost",
    "newsletter.plan",
    "search.draft",
];
/// Queue tasks that buy data (`run_cell`, `b_run` and `search_job` have their own items).
const PAID_TASKS: &[(&str, &str)] = &[
    ("find_import", "Find and add people"),
    ("schedule_run", "Scheduled check"),
    ("weekly_run", "Weekly check"),
    ("weekly_ranks", "Weekly rank check"),
    ("weekly_ai", "Weekly AI answers check"),
    ("competitor_research", "Competitor research"),
    ("competitor_structure", "Competitor site read"),
    ("linkedin_research", "Competitor LinkedIn research"),
    ("abm_signals_refresh", "Account signals check"),
];
/// Long work in the app's own process that buys or sends.
const PAID_DURABLE: &[(&str, &str)] = &[
    ("video", "Video"),
    ("ad", "Ad"),
    ("creative_render", "Ad picture"),
    ("creative_edit", "Ad picture change"),
    ("infographic", "Infographic"),
    ("site_read", "Website read"),
    ("lp_form_crm", "Form to the CRM"),
];

fn kinds(list: &[(&str, &str)]) -> Vec<String> {
    list.iter().map(|(k, _)| (*k).to_owned()).collect()
}
fn name_in(list: &[(&str, &str)], k: &str) -> String {
    list.iter()
        .find(|(x, _)| *x == k)
        .map_or_else(|| sch::plain_kind(k), |(_, n)| (*n).to_owned())
}
fn cut(s: &str, n: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() > n {
        format!("{}…", s.chars().take(n).collect::<String>().trim_end())
    } else {
        s
    }
}
fn iso(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
fn at_of(v: &Value) -> Option<DateTime<Utc>> {
    v.as_str()
        .and_then(crate::toolkit::js::parse_date)
        .and_then(|ms| DateTime::from_timestamp_millis(ms as i64))
}

// ---- 1. receipts --------------------------------------------------------------------------------------------------

/// What went out, or finished, in this database since `since` (RFC 3339, when the backup was made). A part that can't
/// be read (an older database) is left out: those items are asked about.
pub async fn receipts(db: &PgPool, since: &str) -> Value {
    let all = |sql: &'static str| async move {
        sqlx::query_scalar::<_, Value>(&format!(
            "select coalesce(jsonb_agg(x.v), '[]'::jsonb) from ({sql}) x"
        ))
        .bind(since)
        .fetch_one(db)
        .await
        .unwrap_or_else(|e| {
            eprintln!("receipts: {e}");
            json!([])
        })
    };
    let mut rows = json!({});
    for (table, sql) in [
        (
            "external_actions",
            "select to_jsonb(t) as v from external_actions t where greatest(claimed_at, coalesce(done_at, claimed_at)) >= $1::timestamptz - interval '10 minutes'",
        ),
        (
            "social_publishes",
            "select to_jsonb(t) as v from social_publishes t where at >= $1::timestamptz - interval '10 minutes'",
        ),
        (
            "side_effects",
            "select to_jsonb(t) as v from side_effects t where greatest(started_at, coalesce(done_at, started_at)) >= $1::timestamptz - interval '10 minutes'",
        ),
        (
            "sends",
            "select to_jsonb(t) as v from sends t where created_at >= $1::timestamptz - interval '10 minutes'",
        ),
        (
            "paid_requests",
            "select to_jsonb(t) as v from paid_requests t where updated_at >= $1::timestamptz - interval '10 minutes'",
        ),
    ] {
        rows[table] = all(sql).await;
    }
    let mut done = json!({});
    for (kind, sql) in [
        (
            "job",
            "select to_jsonb(id::text) as v from jobs where state = 'done' and done_at >= $1::timestamptz - interval '10 minutes'",
        ),
        (
            "approval",
            "select to_jsonb(key) as v from side_effects where state = 'done' and done_at >= $1::timestamptz - interval '10 minutes'",
        ),
        (
            "durable",
            "select to_jsonb(id) as v from durable_jobs where state = 'done' and done_at >= $1::timestamptz - interval '10 minutes'",
        ),
        (
            "search",
            "select to_jsonb(id) as v from search_jobs where status = 'done' and updated_at >= $1::timestamptz - interval '10 minutes'",
        ),
        (
            "run",
            "select to_jsonb(id::text) as v from runs where status = 'done' and finished_at >= $1::timestamptz - interval '10 minutes'",
        ),
        (
            "reminder",
            "select to_jsonb(id::text) as v from outbound_reminders where status = 'sent' and sent_at >= $1::timestamptz - interval '10 minutes'",
        ),
        (
            "adwrite",
            "select to_jsonb(id::text) as v from ad_writes where status = 'done' and done_at >= $1::timestamptz - interval '10 minutes'",
        ),
        (
            "mail",
            "select to_jsonb(f.company_id || ':' || (m->>'id')) as v from abm_flow f, jsonb_array_elements(case when jsonb_typeof(f.doc->'mail') = 'array' then f.doc->'mail' else '[]'::jsonb end) m
              where $1::timestamptz is not null and coalesce(m->>'status', '') not in ('', 'waiting', 'approved', 'unknown', 'failed', 'skipped')",
        ),
        (
            "ask",
            "select to_jsonb(f.company_id || ':' || (k->>'id')) as v from abm_flow f, jsonb_array_elements(case when jsonb_typeof(f.doc->'asks') = 'array' then f.doc->'asks' else '[]'::jsonb end) k
              where $1::timestamptz is not null and coalesce(k->>'sentAt', '') <> ''",
        ),
    ] {
        done[kind] = all(sql).await;
    }
    // Timers that moved on in the meantime ran: they carry on from there.
    let mut next = json!({});
    for (table, sql) in [
        (
            "agent_schedules",
            "select jsonb_build_object('company', company_id, 'id', id, 'next', next_at, 'last', last_at) as v from agent_schedules where next_at > $1::timestamptz",
        ),
        (
            "schedules",
            "select jsonb_build_object('company', company_id, 'id', key, 'next', next_at, 'last', last_at) as v from schedules where next_at > $1::timestamptz",
        ),
        (
            "plays",
            "select jsonb_build_object('company', workspace_id, 'id', id, 'next', next_run_at) as v from plays where next_run_at > $1::timestamptz",
        ),
        (
            "table_sources",
            "select jsonb_build_object('id', id, 'next', next_at, 'last', last_at) as v from table_sources where next_at > $1::timestamptz",
        ),
        (
            "cron_runs",
            "select jsonb_build_object('id', name, 'next', last_run_at) as v from pipeline.cron_runs where last_run_at > $1::timestamptz",
        ),
        (
            "approvals",
            // With what the yes came to: its card, its record, and every job below it.
            "select jsonb_build_object('id', a.id, 'state', a.state, 'next', a.answered_at,
                    'card', (select j.progress->'approve'->>'state' from jobs j where j.id = a.job_id),
                    'effect', (select e.state from side_effects e where e.key = 'approval:' || a.id),
                    'work', (with recursive d (id) as (
                               select child_job from job_links where parent_job = a.job_id and kind = 'approved'
                               union select l.child_job from job_links l join d on l.parent_job = d.id)
                             select case when bool_or(w.state not in ('done', 'failed')) then 'running' when bool_or(w.state = 'failed') then 'failed'
                                         when count(*) > 0 then 'done' end from jobs w where w.id in (select id from d))) as v
               from approvals a where a.state <> 'pending' and a.answered_at >= $1::timestamptz - interval '10 minutes'",
        ),
        (
            // Added tools' cards.
            "added_tool_calls",
            "select jsonb_build_object('id', id, 'state', state, 'next', done_at, 'result', result, 'error', error) as v from added_tool_calls
              where kind = 'change' and state <> 'asked' and coalesce(done_at, started_at, created_at) >= $1::timestamptz - interval '10 minutes'",
        ),
        (
            // Team chats' cards keep no time of their answer: every answered one, matched to those the backup has asking.
            "chat_messages",
            "select jsonb_build_object('company', company_id, 'chat', chat_id, 'id', id, 'done', event->>'done') as v from chat_messages
              where event->>'k' = 'approve' and coalesce(event->>'done', '') <> '' and $1::timestamptz is not null",
        ),
    ] {
        next[table] = all(sql).await;
    }
    json!({ "rows": rows, "done": done, "next": next })
}

/// (table, its once-only key, columns that point at people or jobs this database may not have)
type Ledger = (
    &'static str,
    &'static [&'static str],
    &'static [(&'static str, &'static str)],
);
const LEDGERS: &[Ledger] = &[
    (
        "external_actions",
        &["company_id", "kind", "target", "revision"],
        &[("approved_by", "users"), ("resolved_by", "users")],
    ),
    ("social_publishes", &["company_id", "post_id"], &[]),
    (
        "side_effects",
        &["key"],
        &[("approved_by", "users"), ("job_id", "jobs")],
    ),
    ("sends", &["row_id", "app", "campaign_id"], &[]),
    ("paid_requests", &["key"], &[]),
];

/// The receipts into this database. The newer record wins; one that doesn't fit (its table row or company isn't in the
/// backup) is left out.
async fn carry_over(c: &mut PgConnection, r: &Value) -> R<()> {
    for (table, key, refs) in LEDGERS {
        let same = key
            .iter()
            .map(|k| format!("t.{k} = n.{k}"))
            .collect::<Vec<_>>()
            .join(" and ");
        for row in r["rows"][*table].as_array().into_iter().flatten() {
            let mut row = row.clone();
            // Its "Check this first" card isn't in the backup: still open, the sweep at the start makes it again.
            if *table == "external_actions" && row["state"] == "uncertain" {
                row["state"] = json!("claimed");
            }
            for (col, to) in *refs {
                let Some(id) = row[*col].as_str().map(str::to_owned) else {
                    continue;
                };
                let there: bool = sqlx::query_scalar(&format!(
                    "select exists (select 1 from {to} where id::text = $1)"
                ))
                .bind(&id)
                .fetch_one(&mut *c)
                .await?;
                if !there {
                    row[*col] = Value::Null;
                }
            }
            sqlx::query("savepoint one").execute(&mut *c).await?;
            let put = async {
                sqlx::query(&format!("delete from {table} t using jsonb_populate_record(null::{table}, $1) n where {same}"))
                    .bind(&row)
                    .execute(&mut *c)
                    .await?;
                sqlx::query(&format!(
                    "insert into {table} select (jsonb_populate_record(null::{table}, $1)).*"
                ))
                .bind(&row)
                .execute(&mut *c)
                .await
            }
            .await;
            match put {
                Ok(_) => {
                    sqlx::query("release savepoint one")
                        .execute(&mut *c)
                        .await?
                }
                Err(e) => {
                    eprintln!("receipt for {table} left out: {e}");
                    sqlx::query("rollback to savepoint one")
                        .execute(&mut *c)
                        .await?
                }
            };
        }
    }
    for (table, sql) in [
        (
            "agent_schedules",
            "update agent_schedules t set next_at = (x->>'next')::timestamptz, last_at = coalesce((x->>'last')::timestamptz, t.last_at) from jsonb_array_elements($1) x
              where t.company_id::text = x->>'company' and t.id = x->>'id' and t.next_at < (x->>'next')::timestamptz",
        ),
        (
            "schedules",
            "update schedules t set next_at = (x->>'next')::timestamptz, last_at = coalesce((x->>'last')::timestamptz, t.last_at) from jsonb_array_elements($1) x
              where t.company_id = x->>'company' and t.key = x->>'id' and t.next_at < (x->>'next')::timestamptz",
        ),
        (
            "plays",
            "update plays t set next_run_at = (x->>'next')::timestamptz from jsonb_array_elements($1) x
              where t.id::text = x->>'id' and t.next_run_at < (x->>'next')::timestamptz",
        ),
        (
            "table_sources",
            "update table_sources t set next_at = (x->>'next')::timestamptz, last_at = coalesce((x->>'last')::timestamptz, t.last_at) from jsonb_array_elements($1) x
              where t.id::text = x->>'id' and t.next_at < (x->>'next')::timestamptz",
        ),
        (
            "cron_runs",
            "insert into pipeline.cron_runs (name, last_run_at) select x->>'id', (x->>'next')::timestamptz from jsonb_array_elements($1) x
              on conflict (name) do update set last_run_at = greatest(pipeline.cron_runs.last_run_at, excluded.last_run_at)",
        ),
        // Its card and its plan's step follow from the call (`runs::reconcile_outcomes`, every minute).
        (
            "added_tool_calls",
            "update added_tool_calls t set state = case x->>'state' when 'running' then 'unknown' else x->>'state' end, result = x->>'result',
                    error = case x->>'state' when 'running' then 'It was running when the backup was restored: it may have run there' else x->>'error' end,
                    done_at = coalesce((x->>'next')::timestamptz, now())
               from jsonb_array_elements($1) x where t.id::text = x->>'id' and t.state = 'asked'",
        ),
    ] {
        if r["next"][table].as_array().is_some_and(|a| !a.is_empty()) {
            sqlx::query(sql)
                .bind(&r["next"][table])
                .execute(&mut *c)
                .await?;
        }
    }
    for x in r["next"]["approvals"].as_array().into_iter().flatten() {
        decided(c, x).await?;
    }
    for x in r["next"]["chat_messages"].as_array().into_iter().flatten() {
        team_card(c, x).await?;
    }
    Ok(())
}

/// Words added to an answer, and its Approve card's state, while the card still asks.
async fn card_is(c: &mut PgConnection, ask: &str, state: &str, line: &str) -> R<()> {
    sqlx::query(
        "update jobs set progress = jsonb_set(progress || jsonb_build_object('text', coalesce(progress->>'text', '') || $3::text), '{approve,state}', to_jsonb($2::text))
          where id::text = $1 and kind = 'chief.ask' and progress->'approve'->>'state' = 'asked'",
    )
    .bind(ask)
    .bind(state)
    .bind(format!("\n\n{line}"))
    .execute(&mut *c)
    .await
    .map(|_| ())
}

/// An Approve card answered since the backup. The approval, its card and its record change together, so none of them
/// still waits for what another says is over; a plan's step reads its card in the next minute's sweep.
/// What went out is done. Anything else ran for a result this backup doesn't have: the card asks again.
async fn decided(c: &mut PgConnection, x: &Value) -> R<()> {
    let s = |k: &str| x[k].as_str().unwrap_or("");
    let id = s("id");
    let mine = sqlx::query(
        "update approvals set state = $2, answered_at = $3::timestamptz where id = $1 and state = 'pending'",
    )
    .bind(id)
    .bind(s("state"))
    .bind(x["next"].as_str())
    .execute(&mut *c)
    .await?;
    if mine.rows_affected() == 0 {
        return Ok(());
    }
    match s("state") {
        "denied" => {
            let line = "Declined after the backup: nothing ran and nothing was charged.";
            return card_is(c, id, "declined", line).await;
        }
        "expired" => {
            return card_is(
                c,
                id,
                "expired",
                "Nobody answered in 30 days, so it didn't run.",
            )
            .await;
        }
        "superseded" => {
            return card_is(c, id, "superseded", "No longer current, so it won't run.").await;
        }
        "approved" => {}
        _ => return Ok(()),
    }
    let (card, effect, work) = (s("card"), s("effect"), s("work"));
    let name: Option<String> = sqlx::query_scalar(
        "select progress->'pending'->>'name' from jobs where id::text = $1 and kind = 'chief.ask'",
    )
    .bind(id)
    .fetch_optional(&mut *c)
    .await?
    .flatten();
    if card == "failed" || effect == "failed" {
        return card_is(
            c,
            id,
            "failed",
            "Approved after the backup, and it didn't work.",
        )
        .await;
    }
    if name.is_some_and(|n| crate::b::jobs::SENDS.contains(&n.as_str())) {
        return match (effect, work) {
            ("done", "" | "done") => card_is(c, id, "done", &format!("{WENT}.")).await,
            // Its record is held or checked like any other yes that was being carried out.
            ("queued" | "started", _) => {
                card_is(c, id, "running", "Approved after the backup.").await
            }
            _ => {
                let line =
                    "Approved after the backup. It may have gone out: check before trying again.";
                card_is(c, id, "unknown", line).await
            }
        };
    }
    if effect == "done" && work == "failed" {
        return card_is(
            c,
            id,
            "failed",
            "Approved after the backup, and it didn't work.",
        )
        .await;
    }
    let over = effect == "done" && work != "running";
    ask_again(c, id, if over { LOST } else { CUT_OFF })
        .await
        .map(|_| ())
}

/// The card waits for a new yes, saying why: that yes checks its price first, as a late one does, and no plan's "spend
/// without asking" switch gives it. False: not a card that can ask again.
async fn ask_again(c: &mut PgConnection, ask: &str, why: &str) -> R<bool> {
    let r = sqlx::query(
        "update jobs set progress = jsonb_set(progress, '{approve}', ((progress->'approve') - 'auto' - 'autoNote' - 'jobId' - 'sync')
                  || jsonb_build_object('state', 'asked', 'changed', $2::text, 'restored', true, 'checkedAt', '2000-01-01T00:00:00Z',
                                        'rev', coalesce((progress->'approve'->>'rev')::bigint, 0) + 1))
                || jsonb_build_object('text', coalesce(progress->>'text', '') || $3::text)
          where id::text = $1 and kind = 'chief.ask' and progress->'approve'->>'kind' = 'action' and jsonb_typeof(progress->'pending') = 'object'
            and progress->'approve'->>'state' in ('asked', 'running', 'done')
            and exists (select 1 from approvals a where a.id = $1)",
    )
    .bind(ask)
    .bind(why)
    .bind(format!("\n\n{why}. {WAY_ON}"))
    .execute(&mut *c)
    .await?;
    if r.rows_affected() == 0 {
        return Ok(false);
    }
    sqlx::query("update approvals set state = 'pending', answered_at = null, answered_by = null, expires_at = greatest(expires_at, now() + interval '30 days') where id = $1")
        .bind(ask)
        .execute(&mut *c)
        .await?;
    // The record of the first yes would refuse the second.
    sqlx::query("delete from side_effects where key = 'approval:' || $1")
        .bind(ask)
        .execute(&mut *c)
        .await?;
    Ok(true)
}

/// A team chat's card answered since the backup: the same rule, on its message.
async fn team_card(c: &mut PgConnection, x: &Value) -> R<()> {
    let s = |k: &str| x[k].as_str().unwrap_or("");
    let ev: Option<Value> = sqlx::query_scalar(
        "select event from chat_messages where company_id::text = $1 and chat_id = $2 and id = $3 and event->>'k' = 'approve'
            and coalesce(event->>'done', '') = '' for update",
    )
    .bind(s("company"))
    .bind(s("chat"))
    .bind(s("id"))
    .fetch_optional(&mut *c)
    .await?;
    let Some(mut ev) = ev else { return Ok(()) };
    let key = format!("chat:{}:{}", s("chat"), s("id"));
    let ran: bool = sqlx::query_scalar(
        "select exists (select 1 from side_effects where key = $1 and state = 'done')",
    )
    .bind(&key)
    .fetch_one(&mut *c)
    .await?;
    let name = ev["action"]["name"].as_str().unwrap_or("");
    // An added tool did its work outside the app: nothing is missing here.
    if ran && name != "tools.runCall" && !crate::b::jobs::SENDS.contains(&name) {
        let line = ev["line"].as_str().unwrap_or("");
        ev["line"] = json!(if line.is_empty() {
            LOST.to_owned()
        } else {
            format!("{line} · {LOST}")
        });
        ev["checkedAt"] = json!("2000-01-01T00:00:00Z");
        if let Some(o) = ev.as_object_mut() {
            o.shift_remove("claimed");
        }
        sqlx::query("delete from side_effects where key = $1")
            .bind(&key)
            .execute(&mut *c)
            .await?;
    } else {
        ev["done"] = x["done"].clone();
    }
    sqlx::query("update chat_messages set event = $4 where company_id::text = $1 and chat_id = $2 and id = $3")
        .bind(s("company"))
        .bind(s("chat"))
        .bind(s("id"))
        .bind(&ev)
        .execute(&mut *c)
        .await
        .map(|_| ())
}

// ---- 2. the hold --------------------------------------------------------------------------------------------------

struct Item {
    co: String,
    kind: &'static str,
    /// The row it is about.
    target: String,
    title: String,
    when: Option<DateTime<Utc>>,
}
fn item(
    co: impl Into<String>,
    kind: &'static str,
    target: impl Into<String>,
    title: impl Into<String>,
    when: Option<DateTime<Utc>>,
) -> Item {
    Item {
        co: co.into(),
        kind,
        target: target.into(),
        title: title.into(),
        when,
    }
}

/// The kinds of thing held, each on its own: one that can't be read never stops the others.
const STEPS: &[&str] = &[
    "receipts", "post", "abm", "reminder", "adwrite", "approval", "durable", "job", "search",
    "run", "queue", "schedule", "check", "play", "source", "column", "table", "plan",
];

/// What one try held, and the kinds that couldn't be.
#[derive(Debug, Default)]
pub struct Held {
    pub n: usize,
    pub failed: Vec<&'static str>,
}

/// Hold what may have gone out since the backup was made, before anything goes out. `id`: this restore; `made`: when
/// the backup was made; `receipts`: from the database it replaced (null when there was none). Each kind is its own
/// transaction and is written down as done with it, so trying again only takes the kinds that failed and never asks
/// twice. Until `failed` is empty nothing may go out.
pub async fn hold(db: &PgPool, id: &str, made: &str, receipts: &Value, now: DateTime<Utc>) -> Held {
    let mut h = Held::default();
    for step in STEPS {
        match hold_one(db, step, id, made, receipts, now).await {
            Ok(n) => h.n += n,
            Err(e) => {
                eprintln!("after the restore, {step} couldn't be held: {e}");
                h.failed.push(step);
            }
        }
    }
    h
}

async fn hold_one(
    db: &PgPool,
    step: &str,
    id: &str,
    made: &str,
    receipts: &Value,
    now: DateTime<Utc>,
) -> R<usize> {
    // A held post leaves the schedule, so who it was approved for is written on it first: a "Post as" changed while it
    // waits never moves it.
    if step == "post" {
        crate::social::publish::keep_all_authors(db).await?;
    }
    let mut tx = db.begin().await?;
    let c = &mut *tx;
    let seen: Option<String> =
        sqlx::query_scalar("select value from install_settings where key = 'restored' for update")
            .fetch_optional(&mut *c)
            .await?;
    let mut seen: Value = seen
        .and_then(|s| serde_json::from_str(&s).ok())
        .filter(|v: &Value| v["id"] == id)
        .unwrap_or_else(|| json!({ "id": id, "done": [] }));
    if seen["done"]
        .as_array()
        .is_some_and(|a| a.iter().any(|x| x == step))
    {
        return Ok(0);
    }
    let items = match step {
        "receipts" => {
            if receipts.is_object() {
                carry_over(c, receipts).await?;
            }
            vec![]
        }
        "post" => posts(c, now).await?,
        "abm" => abm_docs(c).await?,
        "reminder" | "adwrite" | "approval" | "durable" => rows(c, step, now).await?,
        "job" | "search" | "run" | "queue" => queue(c, step).await?,
        "plan" => plans(c).await?,
        _ => timers(c, step, now).await?,
    };
    let done: HashSet<String> = receipts["done"]
        .as_object()
        .into_iter()
        .flatten()
        .flat_map(|(k, v)| {
            v.as_array()
                .into_iter()
                .flatten()
                .filter_map(move |x| x.as_str().map(|x| format!("{k}|{x}")))
        })
        .collect();
    let mut by: std::collections::BTreeMap<String, Vec<Item>> = Default::default();
    for i in items {
        let id = match i.kind {
            "mail" | "ask" => format!("{}|{}:{}", i.kind, i.co, i.target),
            k => format!("{k}|{}", i.target),
        };
        if done.contains(&id) {
            settle(c, &i.co, i.kind, &i.target, true, now).await?;
        } else {
            by.entry(i.co.clone()).or_default().push(i);
        }
    }
    let mut n = 0;
    for (co, list) in by {
        let here: bool =
            sqlx::query_scalar("select exists (select 1 from workspaces where id::text = $1)")
                .bind(&co)
                .fetch_one(&mut *c)
                .await?;
        if here {
            n += list.len();
            card(c, id, &co, at_of(&json!(made)), &list).await?;
        }
    }
    if let Some(a) = seen["done"].as_array_mut() {
        a.push(json!(step));
    }
    sqlx::query(
        "insert into install_settings (key, value, updated_by) values ('restored', $1, 'restore')
         on conflict (key) do update set value = excluded.value, updated_at = now()",
    )
    .bind(seen.to_string())
    .execute(&mut *c)
    .await?;
    tx.commit().await?;
    Ok(n)
}

/// The restore's note still to be dealt with (its file), one try at a time.
static NOTE: tokio::sync::Mutex<Option<std::path::PathBuf>> = tokio::sync::Mutex::const_new(None);

/// At start, before the server and the worker: if a backup was just restored (its note is at `file`), hold what may
/// have gone out. When something can't be held the app still opens, but nothing goes out (`gtm_db::paused`) until
/// `try_again` works, here or at the next start. True: nothing is in the way.
pub async fn open(db: &PgPool, file: &std::path::Path) -> bool {
    *NOTE.lock().await = Some(file.to_owned());
    try_again(db).await
}

/// Hold what couldn't be held before. True: all of it is, and things go out again.
pub async fn try_again(db: &PgPool) -> bool {
    let mut note = NOTE.lock().await;
    let Some(file) = note.clone() else {
        return !gtm_db::paused::on();
    };
    let text = match std::fs::read_to_string(&file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            *note = None;
            gtm_db::paused::set(false);
            return true;
        }
        Err(e) => {
            eprintln!("the restore's note couldn't be read: {e}");
            gtm_db::paused::set(true);
            return false;
        }
    };
    gtm_db::paused::set(true);
    // Damaged: everything due is held and asked about.
    let n: Value = serde_json::from_str(&text).unwrap_or_default();
    let id = n["id"].as_str().map_or_else(
        || {
            let at = std::fs::metadata(&file).and_then(|m| m.modified()).ok();
            format!(
                "damaged {}",
                at.map(DateTime::<Utc>::from).map(iso).unwrap_or_default()
            )
        },
        str::to_owned,
    );
    let h = hold(
        db,
        &id,
        n["made"].as_str().unwrap_or(""),
        &n["receipts"],
        Utc::now(),
    )
    .await;
    eprintln!(
        "after the restore: {} thing(s) wait for a yes, not held: {:?}",
        h.n, h.failed
    );
    if !h.failed.is_empty() {
        return false;
    }
    // Left behind, it does nothing at the next start: every kind is written down as done.
    if let Err(e) = std::fs::remove_file(&file) {
        eprintln!("the restore's note couldn't be cleared: {e}");
    }
    *note = None;
    gtm_db::paused::set(false);
    true
}

/// The company's card for this restore: made, or these added to it.
async fn card(
    c: &mut PgConnection,
    restore: &str,
    co: &str,
    made: Option<DateTime<Utc>>,
    list: &[Item],
) -> R<()> {
    let id = format!(
        "restored:{}",
        restore
            .chars()
            .filter(char::is_ascii_digit)
            .collect::<String>()
    );
    let was: Option<Option<Value>> = sqlx::query_scalar(
        "select primary_action from needs_attention where company_id::text = $1 and id = $2 for update",
    )
    .bind(co)
    .bind(&id)
    .fetch_optional(&mut *c)
    .await?;
    let mut shown: Vec<Value> = was
        .flatten()
        .and_then(|p| p["items"].as_array().cloned())
        .unwrap_or_default();
    shown.extend(list.iter().map(|i| {
        json!({ "id": format!("{}|{}", i.kind, i.target), "title": i.title, "when": i.when.map(iso) })
    }));
    shown.sort_by_key(|i| {
        let w = i["when"].as_str().map(str::to_owned);
        (w.is_none(), w)
    });
    sqlx::query(
        "insert into needs_attention (company_id, id, agent, grp, urgent, title, sub, primary_action, source, action)
           values ($1::uuid, $2, 'chief', 'needs', 'stopped', $3, $4, $5, 'restore', $6)
         on conflict (company_id, id) do update set grp = 'needs', urgent = 'stopped', done_at = null, sub = excluded.sub, primary_action = excluded.primary_action",
    )
    .bind(co)
    .bind(&id)
    .bind(TITLE)
    .bind("You restored an earlier backup. Say which went out, so nothing goes twice.")
    .bind(json!({ "label": "Answer", "made": made.map(iso), "items": shown }))
    .bind(json!({ "kind": CARD }))
    .execute(&mut *c)
    .await?;
    Ok(())
}

/// The company documents with a scheduled LinkedIn post whose time has come. One with a "posted" receipt is left as it
/// is: the worker writes it back as posted without calling LinkedIn.
async fn posts(c: &mut PgConnection, now: DateTime<Utc>) -> R<Vec<Item>> {
    let docs: Vec<(String, Value)> = sqlx::query_as(
        "select company_id, doc from company_state where key = 'gtm' and doc #> '{social,posts}' @> '[{\"state\": \"scheduled\"}]' for update",
    )
    .fetch_all(&mut *c)
    .await?;
    let mut out = vec![];
    for (co, mut doc) in docs {
        let posted: Vec<String> = sqlx::query_scalar(
            "select post_id from social_publishes where company_id = $1 and status = 'posted'
             union select target from external_actions where company_id::text = $1 and kind = $2 and state = 'done'",
        )
        .bind(&co)
        .bind(crate::social::publish::POST_KIND)
        .fetch_all(&mut *c)
        .await?;
        let mut held = false;
        for p in doc["social"]["posts"].as_array_mut().into_iter().flatten() {
            let Some(slot) = at_of(&p["slot"]).filter(|t| *t <= now) else {
                continue;
            };
            let id = p["id"].as_str().unwrap_or("").to_owned();
            if p["state"] != "scheduled" || id.is_empty() || posted.contains(&id) {
                continue;
            }
            p["state"] = json!("review");
            note(
                p,
                now,
                "Held: it may have gone out before the backup was restored",
            );
            let words = ["text", "title", "body", "hook"]
                .iter()
                .find_map(|k| p[*k].as_str().filter(|t| !t.trim().is_empty()))
                .unwrap_or("");
            let title = if words.is_empty() {
                "LinkedIn post".to_owned()
            } else {
                format!("LinkedIn post: “{}”", cut(words, 70))
            };
            let_go(c, &co, crate::social::publish::POST_KIND, &id).await?;
            sqlx::query("update social_publishes set status = 'failed', error = 'restored' where company_id = $1 and post_id = $2 and status = 'posting'")
                .bind(&co)
                .bind(&id)
                .execute(&mut *c)
                .await?;
            out.push(item(&co, "post", id, title, Some(slot)));
            held = true;
        }
        if held {
            save_gtm(c, &co, &doc).await?;
        }
    }
    Ok(out)
}
/// A held item's open claim (it was going out when the backup was made, or nobody knew): the card's answer settles it,
/// so it doesn't also get a "Check this first" card, and "Send it now" isn't refused.
async fn let_go(c: &mut PgConnection, co: &str, kind: &str, target: &str) -> R<()> {
    sqlx::query(
        "with x as (update external_actions set state = 'failed', error = 'Held after a restore', done_at = now()
                     where company_id::text = $1 and kind = $2 and target = $3 and state in ('claimed', 'uncertain') returning id)
         delete from needs_attention n using x where n.company_id::text = $1 and n.id = 'effect:' || x.id::text",
    )
    .bind(co)
    .bind(kind)
    .bind(target)
    .execute(&mut *c)
    .await
    .map(|_| ())
}
fn note(p: &mut Value, now: DateTime<Utc>, text: &str) {
    if !p["log"].is_array() {
        p["log"] = json!([]);
    }
    if let Some(l) = p["log"].as_array_mut() {
        l.insert(0, json!({ "at": iso(now), "text": text }));
    }
}
async fn save_gtm(c: &mut PgConnection, co: &str, doc: &Value) -> R<()> {
    sqlx::query("update company_state set doc = $2, version = version + 1, updated_at = now(), updated_by = 'restore' where company_id = $1 and key = 'gtm'")
        .bind(co)
        .bind(doc)
        .execute(&mut *c)
        .await
        .map(|_| ())
}

/// ABM: approved cards, postcards and gifts, and approved emails that hadn't gone to the sending tool.
async fn abm_docs(c: &mut PgConnection) -> R<Vec<Item>> {
    let docs: Vec<(String, Value)> =
        sqlx::query_as("select company_id, doc from abm_flow for update")
            .fetch_all(&mut *c)
            .await?;
    let mut out = vec![];
    for (co, mut doc) in docs {
        // One with a "done" receipt is left approved: its claim answers with what was saved, nothing is bought again.
        let gone: Vec<String> = sqlx::query_scalar(
            "select target from external_actions where company_id::text = $1 and kind = $2 and state = 'done'",
        )
        .bind(&co)
        .bind(crate::abm_flow::mail::MAIL_KIND)
        .fetch_all(&mut *c)
        .await?;
        let n = out.len();
        for m in doc["mail"].as_array_mut().into_iter().flatten() {
            let id = m["id"].as_str().unwrap_or("").to_owned();
            if m["status"] != "approved" || gone.contains(&id) {
                continue;
            }
            m["status"] = json!("unknown");
            m["note"] = json!("It may have gone out before the backup was restored");
            let what = crate::abm_flow::mail::mail_kind(m["kind"].as_str().unwrap_or(""));
            let to = m["to"]["name"].as_str().unwrap_or("");
            let_go(c, &co, crate::abm_flow::mail::MAIL_KIND, &id).await?;
            out.push(item(
                &co,
                "mail",
                id,
                format!("{what} to {}", cut(to, 60)),
                None,
            ));
        }
        for k in doc["asks"].as_array_mut().into_iter().flatten() {
            let has = |v: &Value| v.as_str().is_some_and(|s| !s.is_empty());
            if k["kind"] != "email"
                || k["status"] != "approved"
                || has(&k["sentAt"])
                || has(&k["sendError"])
            {
                continue;
            }
            k["sendError"] = json!("It may have gone out before the backup was restored");
            let id = k["id"].as_str().unwrap_or("").to_owned();
            let to = k["to"]["name"]
                .as_str()
                .or(k["to"]["email"].as_str())
                .unwrap_or("");
            out.push(item(
                &co,
                "ask",
                id,
                format!("ABM email to {}", cut(to, 60)),
                None,
            ));
        }
        if out.len() > n {
            save_flow(c, &co, &doc).await?;
        }
    }
    Ok(out)
}
async fn save_flow(c: &mut PgConnection, co: &str, doc: &Value) -> R<()> {
    sqlx::query("update abm_flow set doc = $2, version = version + 1, updated_at = now() where company_id = $1")
        .bind(co)
        .bind(doc)
        .execute(&mut *c)
        .await
        .map(|_| ())
}

/// Meeting reminders, ad changes, approved work that hadn't started, and long paid work.
async fn rows(c: &mut PgConnection, k: &str, now: DateTime<Utc>) -> R<Vec<Item>> {
    let mut out = vec![];
    if k == "reminder" {
        // A reminder for a meeting that has been is no use to anyone.
        sqlx::query("update outbound_reminders m set status = 'skipped' from outbound_bookings b where b.id = m.booking_id and m.status = 'due' and m.due_at <= $1 and b.starts_at <= $1")
        .bind(now)
        .execute(&mut *c)
        .await?;
        for r in sqlx::query(
        "update outbound_reminders m set status = 'held' from outbound_bookings b
          where b.id = m.booking_id and m.status = 'due' and m.due_at <= $1 and b.status = 'booked'
         returning m.id::text as id, b.id::text || ':' || m.kind as claim, m.due_at, b.workspace_id::text as co, coalesce(nullif(b.name, ''), b.email) as who",
    )
    .bind(now)
    .fetch_all(&mut *c)
    .await?
    {
        let_go(
            c,
            &r.get::<String, _>("co"),
            crate::outbound::bookings::REMINDER,
            &r.get::<String, _>("claim"),
        )
        .await?;
        out.push(item(
            r.get::<String, _>("co"),
            "reminder",
            r.get::<String, _>("id"),
            format!("Meeting reminder to {}", cut(&r.get::<String, _>("who"), 60)),
            Some(r.get("due_at")),
        ));
    }
    }
    if k == "adwrite" {
        for r in sqlx::query(
        "update ad_writes set status = 'unknown', error = 'It may have gone through before the backup was restored'
          where status = 'queued' returning id::text as id, company_id::text as co, kind, created_at",
    )
    .fetch_all(&mut *c)
    .await?
    {
        let what = match r.get::<String, _>("kind").as_str() {
            "upload_paused_ad" => "Ad added to Meta",
            "set_status" => "Meta ad switched on or off",
            "set_budget" => "Meta ad budget changed",
            _ => "Meta ad change",
        };
        out.push(item(
            r.get::<String, _>("co"),
            "adwrite",
            r.get::<String, _>("id"),
            what,
            Some(r.get("created_at")),
        ));
    }
    }
    if k == "approval" {
        for r in sqlx::query(
        "update side_effects set state = 'unknown' where state = 'queued' returning key, company_id::text as co, what, started_at",
    )
    .fetch_all(&mut *c)
    .await?
    {
        out.push(item(
            r.get::<String, _>("co"),
            "approval",
            r.get::<String, _>("key"),
            cut(&r.get::<String, _>("what"), 90),
            Some(r.get("started_at")),
        ));
    }
    }
    if k == "durable" {
        // Held by its beat: only work nobody has touched for three minutes is carried on.
        for r in sqlx::query(
        "update durable_jobs set beat = $2::timestamptz where state = 'running' and kind = any($1)
            and owner in (select id::text from workspaces) returning id, kind, owner, started_at",
    )
    .bind(kinds(PAID_DURABLE))
    .bind(PARKED)
    .fetch_all(&mut *c)
    .await?
    {
        out.push(item(
            r.get::<String, _>("owner"),
            "durable",
            r.get::<String, _>("id"),
            name_in(PAID_DURABLE, &r.get::<String, _>("kind")),
            Some(r.get("started_at")),
        ));
    }
    }
    Ok(out)
}

/// Park queue rows: they stay, unlocked, and never come due by themselves.
async fn park(c: &mut PgConnection, ids: &[i64]) -> R<()> {
    sqlx::query(
        "update pipeline.job_queue set run_at = $2::timestamptz, locked_by = null, locked_at = null, lease_expires_at = null, attempts = 0 where id = any($1)",
    )
    .bind(ids)
    .bind(PARKED)
    .execute(&mut *c)
    .await
    .map(|_| ())
}

/// Work waiting or running in the queue that sends or buys.
async fn queue(c: &mut PgConnection, k: &str) -> R<Vec<Item>> {
    let mut out = vec![];
    if k == "job" {
        for r in sqlx::query(
            "update jobs set state = 'queued', lease_owner = null, lease_expires_at = null
          where state in ('queued', 'running') and kind <> all($1)
         returning id::text as id, company_id::text as co, kind, created_at, schedule_id",
        )
        .bind(
            FREE_JOBS
                .iter()
                .map(|k| (*k).to_owned())
                .collect::<Vec<_>>(),
        )
        .fetch_all(&mut *c)
        .await?
        {
            let (id, co, kind): (String, String, String) =
                (r.get("id"), r.get("co"), r.get("kind"));
            sqlx::query(
            "insert into pipeline.job_queue (task, payload, key, max_attempts, priority, run_at) values ('b_run', jsonb_build_object('id', $1::text), $1, 1, 1, $2::timestamptz)
             on conflict (key) do update set run_at = excluded.run_at, attempts = 0, locked_by = null, locked_at = null, lease_expires_at = null",
        )
        .bind(&id)
        .bind(PARKED)
        .execute(&mut *c)
        .await?;
            let named: Option<String> =
                match r.get::<Option<String>, _>("schedule_id") {
                    Some(s) => sqlx::query_scalar(
                        "select name from agent_schedules where company_id = $1::uuid and id = $2",
                    )
                    .bind(&co)
                    .bind(s)
                    .fetch_optional(&mut *c)
                    .await?,
                    None => None,
                };
            let title = named.unwrap_or_else(|| {
                sch::what(&kind).map_or_else(|| sch::plain_kind(&kind), str::to_owned)
            });
            out.push(item(co, "job", id, title, Some(r.get("created_at"))));
        }
    }
    if k == "search" {
        // Search checks: one item each.
        for r in sqlx::query(
        "select q.id as q, s.id, s.company_id, s.kind, s.created_at from search_jobs s join pipeline.job_queue q on q.task = 'search_job' and q.payload->>'id' = s.id
          where s.status in ('queued', 'running')",
    )
    .fetch_all(&mut *c)
    .await?
    {
        park(c, &[r.get("q")]).await?;
        out.push(item(
            r.get::<String, _>("company_id"),
            "search",
            r.get::<String, _>("id"),
            sch::plain_kind(&r.get::<String, _>("kind")),
            Some(r.get("created_at")),
        ));
    }
    }
    if k == "run" {
        // Table columns being filled: one item per run.
        for r in sqlx::query(
        "select r.id::text as id, t.workspace_id::text as co, t.name, r.created_at,
                (select string_agg(c.name, ', ' order by c.position) from columns c where c.table_id = r.table_id and c.key = any(r.column_keys)) as cols
           from runs r join tables t on t.id = r.table_id where r.status = 'running'",
    )
    .fetch_all(&mut *c)
    .await?
    {
        let id: String = r.get("id");
        let ids: Vec<i64> = sqlx::query_scalar("select id from pipeline.job_queue where task = 'run_cell' and payload->>'runId' = $1")
            .bind(&id)
            .fetch_all(&mut *c)
            .await?;
        if ids.is_empty() {
            continue;
        }
        park(c, &ids).await?;
        let cols: String = r.get::<Option<String>, _>("cols").unwrap_or_default();
        out.push(item(
            r.get::<String, _>("co"),
            "run",
            id,
            format!(
                "Fill {} in “{}”",
                cut(&cols, 60),
                cut(&r.get::<String, _>("name"), 40)
            ),
            Some(r.get("created_at")),
        ));
    }
    }
    if k == "queue" {
        for r in sqlx::query(
        "select q.id, q.task, coalesce(q.payload->>'companyId', q.payload->>'ws', q.payload->>'company') as co, q.created_at
           from pipeline.job_queue q where q.task = any($1) and q.attempts < q.max_attempts and q.run_at < '2900-01-01'",
    )
    .bind(kinds(PAID_TASKS))
    .fetch_all(&mut *c)
    .await?
    {
        // Work for every company at once (the weekly round) has nobody to ask: it waits for its next time.
        let Some(co) = r.get::<Option<String>, _>("co") else {
            sqlx::query("delete from pipeline.job_queue where id = $1")
                .bind(r.get::<i64, _>("id"))
                .execute(&mut *c)
                .await?;
            continue;
        };
        park(c, &[r.get("id")]).await?;
        out.push(item(
            co,
            "queue",
            r.get::<i64, _>("id").to_string(),
            name_in(PAID_TASKS, &r.get::<String, _>("task")),
            Some(r.get("created_at")),
        ));
    }
    }
    Ok(out)
}

/// Timers whose time came: their next one is set, and the one that was due is asked about.
async fn timers(c: &mut PgConnection, k: &str, now: DateTime<Utc>) -> R<Vec<Item>> {
    let mut out = vec![];
    if k == "schedule" {
        for r in sqlx::query(
        "select *, company_id::text as co from agent_schedules where enabled and next_at <= $1 and job <> all($2) for update",
    )
    .bind(now)
    .bind(
        FREE_JOBS
            .iter()
            .filter(|k| !matches!(**k, "plan.round" | "plan.task"))
            .map(|k| (*k).to_owned())
            .collect::<Vec<_>>(),
    )
    .fetch_all(&mut *c)
    .await?
    {
        let s = sch::from_row(&r);
        let (co, due, tz): (String, DateTime<Utc>, String) =
            (r.get("co"), r.get("next_at"), r.get("tz"));
        let next = sch::on_cycle(
            &sch::value_of(&s),
            due.timestamp_millis(),
            now.timestamp_millis(),
            &tz,
        )
        .and_then(DateTime::from_timestamp_millis);
        sqlx::query("update agent_schedules set next_at = $3 where company_id = $1::uuid and id = $2")
            .bind(&co)
            .bind(&s.id)
            .bind(next)
            .execute(&mut *c)
            .await?;
        out.push(item(co, "schedule", s.id, s.name, Some(due)));
    }
    }
    if k == "check" {
        // The company's paid checks: the tick passes this one over and sets the next time itself.
        for r in sqlx::query(
        "update schedules set skip_next = true where enabled and next_at <= $1 and not skip_next and key <> all($2)
            and company_id in (select id::text from workspaces) returning company_id as co, key, title, next_at",
    )
    .bind(now)
    .bind(
        crate::b::coworker::FREE_SCHEDULES
            .iter()
            .map(|k| (*k).to_owned())
            .collect::<Vec<_>>(),
    )
    .fetch_all(&mut *c)
    .await?
    {
        let key: String = r.get("key");
        let title = r
            .get::<Option<String>, _>("title")
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| sch::plain_kind(&key).replace('_', " "));
        out.push(item(
            r.get::<String, _>("co"),
            "check",
            key,
            title,
            Some(r.get("next_at")),
        ));
    }
    }
    if k == "play" {
        for r in sqlx::query(
        "with due as (select id, next_run_at from plays where status = 'live' and next_run_at <= $1 for update)
         update plays p set next_run_at = $1::timestamptz + case p.live_trigger->>'every' when 'weekly' then interval '7 days' when 'monthly' then interval '30 days' else interval '1 day' end
           from due where p.id = due.id returning p.id::text as id, p.workspace_id::text as co, p.name, due.next_run_at as due",
    )
    .bind(now)
    .fetch_all(&mut *c)
    .await?
    {
        out.push(item(
            r.get::<String, _>("co"),
            "play",
            r.get::<String, _>("id"),
            format!("Play: {}", cut(&r.get::<String, _>("name"), 60)),
            Some(r.get("due")),
        ));
    }
    }
    if k == "source" {
        for r in sqlx::query(
        "with due as (select id, next_at from table_sources where not paused and next_at <= $1 for update)
         update table_sources s set next_at = $1::timestamptz + case s.every when 'daily' then interval '1 day' when 'weekly' then interval '7 days' else interval '30 days' end
           from due, tables t where s.id = due.id and t.id = s.table_id returning s.id::text as id, t.workspace_id::text as co, t.name, due.next_at as due",
    )
    .bind(now)
    .fetch_all(&mut *c)
    .await?
    {
        out.push(item(
            r.get::<String, _>("co"),
            "source",
            r.get::<String, _>("id"),
            format!("Add new rows to “{}”", cut(&r.get::<String, _>("name"), 50)),
            Some(r.get("due")),
        ));
    }
    }
    if k == "column" {
        // Columns and tables that re-run every few days: this round is passed over (their own "skip the next one").
        for r in sqlx::query(
        "update columns c set config = jsonb_set(c.config, '{refresh_at}', coalesce(nullif(c.config->'refresh_at', 'null'::jsonb), '{}'::jsonb)
                || jsonb_build_object('skip_until', to_jsonb($1::timestamptz + make_interval(days => (c.config->>'refresh_days')::int))))
           from tables t where t.id = c.table_id and t.deleted_at is null and coalesce(c.config->>'refresh_days', '') ~ '^[1-9][0-9]*$'
            and c.kind not in ('input', 'action', 'wait') and coalesce(c.config->'refresh_at'->>'paused', '') <> 'true'
            and exists (select 1 from cells x where x.column_id = c.id and x.updated_at < $1::timestamptz - make_interval(days => (c.config->>'refresh_days')::int))
         returning c.id::text as id, c.name as col, t.name, t.workspace_id::text as co",
    )
    .bind(now)
    .fetch_all(&mut *c)
    .await?
    {
        out.push(item(
            r.get::<String, _>("co"),
            "column",
            r.get::<String, _>("id"),
            format!(
                "Re-run {} in “{}”",
                cut(&r.get::<String, _>("col"), 40),
                cut(&r.get::<String, _>("name"), 40)
            ),
            None,
        ));
    }
    }
    if k == "table" {
        for r in sqlx::query(
        "update tables t set brief = jsonb_set(t.brief, '{schedule,skip_until}', to_jsonb($1::timestamptz + make_interval(days => (t.brief->'schedule'->>'days')::int)))
          where t.deleted_at is null and coalesce(t.brief->'schedule'->>'days', '') ~ '^[1-9][0-9]*$' and coalesce(t.brief->'schedule'->>'paused', '') <> 'true'
            and exists (select 1 from cells x where x.table_id = t.id and x.updated_at < $1::timestamptz - make_interval(days => (t.brief->'schedule'->>'days')::int))
         returning t.id::text as id, t.name, t.workspace_id::text as co",
    )
    .bind(now)
    .fetch_all(&mut *c)
    .await?
    {
        out.push(item(
            r.get::<String, _>("co"),
            "table",
            r.get::<String, _>("id"),
            format!("Re-run “{}”", cut(&r.get::<String, _>("name"), 60)),
            None,
        ));
    }
    }
    Ok(out)
}

/// Running plans that may spend without asking: what they did since is not in this backup, so the next step could buy
/// again. Any other plan asks before it sends or spends, and carries on.
async fn plans(c: &mut PgConnection) -> R<Vec<Item>> {
    let mut out = vec![];
    for r in sqlx::query(
        "update goal_plans p set state = 'paused', paused_why = 'A backup was restored. Say on Work if its next step already ran'
          where p.state = 'running' and p.auto_spend
            and not exists (select 1 from goal_plan_runs r where r.plan_id = p.id and r.round = p.round and r.state in ('running', 'waiting'))
         returning id::text as id, company_id::text as co, title, steps, round",
    )
    .fetch_all(&mut *c)
    .await?
    {
        let id: String = r.get("id");
        let steps: Value = r.get("steps");
        let n = next_step(c, &id, r.get("round")).await?;
        let what = steps[(n - 1).max(0) as usize]["what"].as_str().unwrap_or("");
        out.push(item(
            r.get::<String, _>("co"),
            "plan",
            id,
            format!(
                "Plan “{}”: step {n}{}",
                cut(&r.get::<String, _>("title"), 50),
                if what.is_empty() {
                    String::new()
                } else {
                    format!(", {}", cut(what, 60))
                }
            ),
            None,
        ));
    }
    Ok(out)
}
async fn next_step(c: &mut PgConnection, plan: &str, round: i32) -> R<i32> {
    sqlx::query_scalar("select coalesce(max(n), 0) + 1 from goal_plan_runs where plan_id = $1::uuid and round = $2 and state in ('done', 'skipped')")
        .bind(plan)
        .bind(round)
        .fetch_one(&mut *c)
        .await
}

// ---- 3. the answers -----------------------------------------------------------------------------------------------

/// What the screen says once an item is answered.
pub const SAID_WENT: &str = "Marked as gone out";
pub const SAID_NOW: &str = "On its way";

/// One answer on the card: `went` = it went out; else it goes now. `item` "*": all still open. Answered once; a second
/// click changes nothing. Returns what happened, or None when there's nothing like that to answer.
pub async fn answer(
    db: &PgPool,
    co: &str,
    card: &str,
    item: &str,
    went: bool,
    who: &str,
    now: DateTime<Utc>,
) -> R<Option<(&'static str, bool)>> {
    let mut tx = db.begin().await?;
    let row: Option<Option<Value>> = sqlx::query_scalar(
        "select primary_action from needs_attention where company_id::text = $1 and id = $2 and grp = 'needs' and action->>'kind' = $3 for update",
    )
    .bind(co)
    .bind(card)
    .bind(CARD)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(Some(mut p)) = row else {
        return Ok(None);
    };
    let said = if went { SAID_WENT } else { SAID_NOW };
    let mut hit = false;
    for i in p["items"].as_array_mut().into_iter().flatten() {
        let id = i["id"].as_str().unwrap_or("").to_owned();
        if item != "*" && id != item {
            continue;
        }
        hit = true;
        if i["said"].is_string() {
            continue;
        }
        if let Some((kind, target)) = id.split_once('|') {
            settle(&mut tx, co, kind, target, went, now).await?;
        }
        i["said"] = json!(said);
    }
    if !hit {
        return Ok(None);
    }
    let left = p["items"]
        .as_array()
        .is_some_and(|a| a.iter().any(|i| !i["said"].is_string()));
    if left {
        sqlx::query("update needs_attention set primary_action = $3 where company_id::text = $1 and id = $2")
            .bind(co)
            .bind(card)
            .bind(&p)
            .execute(&mut *tx)
            .await?;
    } else {
        sqlx::query("update needs_attention set grp = 'done', done_at = now(), urgent = null, primary_action = null, sub = $3 where company_id::text = $1 and id = $2")
            .bind(co)
            .bind(card)
            .bind(format!("All answered · {who}"))
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(Some((said, !left)))
}

/// One held item, answered: `went` marks it as gone; else it is back as it was, due now.
async fn settle(
    c: &mut PgConnection,
    co: &str,
    kind: &str,
    target: &str,
    went: bool,
    now: DateTime<Utc>,
) -> R<()> {
    match kind {
        "post" => {
            let doc: Option<Value> = sqlx::query_scalar(
                "select doc from company_state where company_id = $1 and key = 'gtm' for update",
            )
            .bind(co)
            .fetch_optional(&mut *c)
            .await?;
            let Some(mut doc) = doc else { return Ok(()) };
            let Some(p) = doc["social"]["posts"]
                .as_array_mut()
                .and_then(|a| a.iter_mut().find(|x| x["id"] == target))
            else {
                return Ok(()); // deleted since
            };
            // Changed by the person since (scheduled again, posted): theirs stands.
            if p["state"] != "review" {
                return Ok(());
            }
            if went {
                p["state"] = json!("posted");
                p["postedAt"] =
                    json!(at_of(&p["slot"]).unwrap_or(now).format("%Y-%m-%d").to_string());
                note(p, now, WENT);
                sqlx::query("insert into social_publishes (company_id, post_id, status) values ($1, $2, 'posted') on conflict (company_id, post_id) do update set status = 'posted', error = null")
                    .bind(co)
                    .bind(target)
                    .execute(&mut *c)
                    .await?;
            } else {
                p["state"] = json!("scheduled");
                p["slot"] = json!(iso(now));
                if let Some(o) = p.as_object_mut() {
                    o.shift_remove("failed");
                }
                note(p, now, "Set to post now");
            }
            save_gtm(c, co, &doc).await
        }
        "mail" | "ask" => {
            let doc: Option<Value> =
                sqlx::query_scalar("select doc from abm_flow where company_id = $1 for update")
                    .bind(co)
                    .fetch_optional(&mut *c)
                    .await?;
            let Some(mut doc) = doc else { return Ok(()) };
            let list = if kind == "mail" { "mail" } else { "asks" };
            let Some(m) = doc[list]
                .as_array_mut()
                .and_then(|a| a.iter_mut().find(|x| x["id"] == target))
                .and_then(Value::as_object_mut)
            else {
                return Ok(());
            };
            if kind == "mail" {
                m.insert(
                    "status".into(),
                    json!(if went { "sent" } else { "approved" }),
                );
                m.shift_remove("note");
            } else {
                m.shift_remove("sendError");
                if went {
                    m.insert("sentAt".into(), json!(iso(now)));
                }
            }
            save_flow(c, co, &doc).await
        }
        "reminder" => sqlx::query(if went {
            "update outbound_reminders set status = 'sent', sent_at = due_at where id::text = $1 and status = 'held' and $2::timestamptz is not null"
        } else {
            "update outbound_reminders set status = 'due', due_at = $2 where id::text = $1 and status = 'held'"
        })
        .bind(target)
        .bind(now)
        .execute(&mut *c)
        .await
        .map(|_| ()),
        "adwrite" => sqlx::query("update ad_writes set status = case when $2 then 'done' else 'queued' end, error = null, not_before = now(), done_at = case when $2 then now() end where id::text = $1 and status = 'unknown'")
            .bind(target)
            .bind(went)
            .execute(&mut *c)
            .await
            .map(|_| ()),
        // The worker starts approved work left waiting two minutes.
        "approval" => sqlx::query("update side_effects set state = case when $2 then 'done' else 'queued' end, done_at = case when $2 then now() end, started_at = case when $2 then started_at else now() - interval '5 minutes' end where key = $1 and state = 'unknown'")
            .bind(target)
            .bind(went)
            .execute(&mut *c)
            .await
            .map(|_| ()),
        "durable" => {
            if !went {
                sqlx::query("update durable_jobs set beat = now() - interval '10 minutes', runs = 1 where id = $1 and state = 'running'")
                    .bind(target)
                    .execute(&mut *c)
                    .await?;
                return Ok(());
            }
            let hold: Option<Option<String>> = sqlx::query_scalar(
                "update durable_jobs set state = 'failed', error = $2, beat = now(), done_at = now() where id = $1 and state = 'running'
                 returning coalesce(progress->>'hold', input->>'costRow')",
            )
            .bind(target)
            .bind(format!("{WENT}. Its result isn't in this backup"))
            .fetch_optional(&mut *c)
            .await?;
            sqlx::query("update ad_jobs set state = 'failed', done_at = now() where id = $1 and state = 'making'")
                .bind(target)
                .execute(&mut *c)
                .await?;
            spent(c, hold.flatten()).await
        }
        "search" => {
            if !went {
                return due_now(c, "task = 'search_job' and payload->>'id' = $1", target).await;
            }
            sqlx::query("delete from pipeline.job_queue where task = 'search_job' and payload->>'id' = $1")
                .bind(target)
                .execute(&mut *c)
                .await?;
            let hold: Option<Option<String>> = sqlx::query_scalar(
                "update search_jobs set status = 'failed', error = $2, updated_at = now() where id = $1 and status in ('queued', 'running') returning hold_id",
            )
            .bind(target)
            .bind(format!("{WENT}. Its result isn't in this backup"))
            .fetch_optional(&mut *c)
            .await?;
            spent(c, hold.flatten()).await
        }
        "job" => {
            if !went {
                return due_now(c, "task = 'b_run' and key = $1", target).await;
            }
            sqlx::query("delete from pipeline.job_queue where task = 'b_run' and key = $1")
                .bind(target)
                .execute(&mut *c)
                .await?;
            let kind: Option<String> =
                sqlx::query_scalar("select kind from jobs where id::text = $1 and state = 'queued'")
                    .bind(target)
                    .fetch_optional(&mut *c)
                    .await?;
            let Some(kind) = kind else { return Ok(()) };
            // Work done for its result, which this backup doesn't have: the card it was approved on asks again; with
            // no card, it says so and can be tried again.
            let (mut state, mut note, mut error) = ("done", Some(WENT), None);
            if !crate::b::jobs::SENDS.contains(&kind.as_str()) {
                let asks: Vec<String> = sqlx::query_scalar(
                    "select parent_job::text from job_links where child_job::text = $1 and kind = 'approved'",
                )
                .bind(target)
                .fetch_all(&mut *c)
                .await?;
                let mut asked = false;
                for a in &asks {
                    asked |= ask_again(c, a, LOST).await?;
                }
                note = Some(LOST);
                if !asked {
                    (state, note, error) = ("failed", None, Some(LOST));
                }
            }
            sqlx::query("update jobs set state = $2, done_at = now(), note = $3, error = $4 where id::text = $1 and state = 'queued'")
                .bind(target)
                .bind(state)
                .bind(note)
                .bind(error)
                .execute(&mut *c)
                .await
                .map(|_| ())
        }
        "run" => {
            if !went {
                return due_now(c, "task = 'run_cell' and payload->>'runId' = $1", target).await;
            }
            sqlx::query("delete from pipeline.job_queue where task = 'run_cell' and payload->>'runId' = $1")
                .bind(target)
                .execute(&mut *c)
                .await?;
            sqlx::query(
                "with r as (update runs set status = 'done', finished_at = now() where id::text = $1 and status = 'running' returning table_id, column_keys),
                      p as (update play_runs set status = 'done', finished_at = now() where status = 'running' and table_id in (select table_id from r))
                 update cells x set status = 'error', error = 'It ran before the backup was restored: run it again to get its answer', updated_at = now()
                   from r join columns c on c.table_id = r.table_id and c.key = any(r.column_keys) where x.column_id = c.id and x.status in ('queued', 'running')",
            )
            .bind(target)
            .execute(&mut *c)
            .await
            .map(|_| ())
        }
        "queue" => {
            if !went {
                return due_now(c, "id::text = $1", target).await;
            }
            sqlx::query("delete from pipeline.job_queue where id::text = $1")
                .bind(target)
                .execute(&mut *c)
                .await
                .map(|_| ())
        }
        // Timers already have their next time: "it went out" needs nothing more.
        _ if went && kind != "plan" => Ok(()),
        "schedule" => {
            let r: Option<(String, Value)> = sqlx::query_as(
                "select job, input from agent_schedules where company_id::text = $1 and id = $2",
            )
            .bind(co)
            .bind(target)
            .fetch_optional(&mut *c)
            .await?;
            let Some((job, input)) = r else { return Ok(()) };
            let q = crate::b::jobs::enqueue_in(
                &mut *c,
                co,
                &job,
                &input,
                crate::b::jobs::Opts {
                    why: Some("asked"),
                    schedule_id: Some(target),
                    ..Default::default()
                },
            )
            .await;
            let (id, _) = match q {
                Ok(x) => x,
                Err(crate::b::Error::Db(e)) => return Err(e),
                Err(e) => return Err(sqlx::Error::Protocol(e.to_string())),
            };
            sqlx::query("update agent_schedules set last_job = $3::uuid where company_id::text = $1 and id = $2")
                .bind(co)
                .bind(target)
                .bind(id)
                .execute(&mut *c)
                .await
                .map(|_| ())
        }
        // Not passed over any more, and due: the next tick runs it.
        "check" => sqlx::query("update schedules set skip_next = false, next_at = now() where company_id = $1 and key = $2")
            .bind(co)
            .bind(target)
            .execute(&mut *c)
            .await
            .map(|_| ()),
        "play" => sqlx::query("update plays set next_run_at = now() where id::text = $1 and status = 'live'")
            .bind(target)
            .execute(&mut *c)
            .await
            .map(|_| ()),
        "source" => sqlx::query("update table_sources set next_at = now() where id::text = $1")
            .bind(target)
            .execute(&mut *c)
            .await
            .map(|_| ()),
        "column" => sqlx::query("update columns set config = config #- '{refresh_at,skip_until}' where id::text = $1")
            .bind(target)
            .execute(&mut *c)
            .await
            .map(|_| ()),
        "table" => sqlx::query("update tables set brief = brief #- '{schedule,skip_until}' where id::text = $1")
            .bind(target)
            .execute(&mut *c)
            .await
            .map(|_| ()),
        "plan" => {
            let r: Option<(Value, i32, i32)> = sqlx::query_as(
                "select steps, round, version from goal_plans where id::text = $1 and state = 'paused' for update",
            )
            .bind(target)
            .fetch_optional(&mut *c)
            .await?;
            let Some((steps, round, version)) = r else {
                return Ok(());
            };
            if went {
                let n = next_step(c, target, round).await?;
                if let Some(s) = steps.get((n - 1).max(0) as usize) {
                    sqlx::query(
                        "insert into goal_plan_runs (plan_id, round, n, company_id, agent, state, version, note, done_at) values ($1::uuid, $2, $3, $4::uuid, $5, 'done', $6, $7, now())
                         on conflict (plan_id, round, n) do update set state = 'done', note = excluded.note, done_at = now()",
                    )
                    .bind(target)
                    .bind(round)
                    .bind(n)
                    .bind(co)
                    .bind(s["agent"].as_str().unwrap_or("chief"))
                    .bind(version)
                    .bind(WENT)
                    .execute(&mut *c)
                    .await?;
                }
            }
            // The Chief's own sweep starts the next step.
            sqlx::query("update goal_plans set state = 'running', paused_why = null, updated_at = now() - interval '5 minutes' where id::text = $1")
                .bind(target)
                .execute(&mut *c)
                .await
                .map(|_| ())
        }
        _ => Ok(()),
    }
}

async fn due_now(c: &mut PgConnection, which: &str, target: &str) -> R<()> {
    let n = sqlx::query(&format!(
        "update pipeline.job_queue set run_at = now(), attempts = 0 where {which}"
    ))
    .bind(target)
    .execute(&mut *c)
    .await?
    .rows_affected();
    if n > 0 {
        sqlx::query("select pg_notify('pipeline_jobs', 'restored')")
            .execute(&mut *c)
            .await?;
    }
    Ok(())
}
/// Money held for work that ran before the restore: it was spent.
async fn spent(c: &mut PgConnection, hold: Option<String>) -> R<()> {
    let Some(h) = hold else { return Ok(()) };
    sqlx::query("update ledger set status = 'settled', settled_at = now(), note = $2 where id::text = $1 and status = 'reserved'")
        .bind(h)
        .bind(WENT)
        .execute(&mut *c)
        .await
        .map(|_| ())
}
