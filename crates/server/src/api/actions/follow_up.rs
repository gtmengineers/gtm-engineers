//! An answer given from saved numbers while its tools were read again behind it. The answer keeps the queries it was
//! given from (`progress.behind` on its job); when the tools have been read and the answer is written, the same queries
//! run again, and the chat gets one line when their numbers changed. The queue's own job (`data_again`, one per answer)
//! does it, so it happens whether or not the chat is open, and after a restart.
use super::chat_tools::At;
use super::{Cx, sv};
use crate::api::Api;
use chrono::{DateTime, Duration, Utc};
use gtm_areas::toolkit::js;
use gtm_areas::wh::{ask, fresh};
use regex::Regex;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::LazyLock;

/// The queue's task.
pub const TASK: &str = "data_again";
/// The most rows of a result kept to compare, and the most queries of one answer.
const ROWS: usize = 100;
const QUERIES: i32 = 12;
/// An update that takes longer than this isn't waited for: the next question reads it.
const GIVE_UP: i64 = 30;
/// Changes said in the line; the rest are counted.
const SAID: usize = 3;

/// When the tools behind an answer were last updated, and the ones being read again behind it.
pub struct Looked {
    pub tools: Vec<Value>,
    behind: Vec<String>,
    at: DateTime<Utc>,
    job: Option<String>,
}

/// The job whose answer a person reads in a chat, where a line can follow it. None: a scheduled task or a plan's step
/// (its work goes on from the numbers it gets), Slack, or no chat; those wait for old tools instead.
async fn place(at: &At<'_>, cx: &Cx<'_>) -> Option<String> {
    let job = at
        .ask_job
        .map(str::to_owned)
        .or_else(|| gtm_areas::b::runs::current().map(|r| r.id))?;
    sqlx::query_scalar::<_, String>(
        "select id::text from jobs where id::text = $1 and company_id::text = $2 and (
            (kind = 'chief.ask' and coalesce(chat_id, input->>'chatId', '') <> '' and coalesce(input->>'stored', '') <> 'true'
               and coalesce(input->>'clientKey', '') not like 'schedule:%')
            or (kind = 'chief.chatAnswer' and coalesce(input->>'chatId', '') <> '' and coalesce(input->>'msgId', '') <> ''))",
    )
    .bind(&job)
    .bind(cx.co())
    .fetch_optional(cx.db())
    .await
    .unwrap_or_else(|e| {
        eprintln!("[follow-up] {job}: {e}");
        None
    })
}

/// The tools an answer needs: from what is saved, the old ones read again behind it. `calendars`: booked calls too.
pub async fn look(at: &At<'_>, cx: &Cx<'_>, sources: &[&str], calendars: bool) -> Looked {
    let (db, co, now) = (cx.db(), cx.co(), Utc::now());
    let mut l = Looked {
        tools: vec![],
        behind: vec![],
        at: now,
        job: None,
    };
    if sources.is_empty() && !calendars {
        return l;
    }
    l.job = place(at, cx).await;
    let mut calls = vec![];
    if calendars {
        let old = Duration::minutes(15);
        let behind = match &l.job {
            Some(_) => fresh::calendars_behind(db, co, old).await,
            None => None,
        };
        match behind {
            Some(b) => calls = b,
            None => super::posts::calendars(cx.api, co, old).await,
        }
    }
    if !sources.is_empty() {
        let wh = super::data::wh_of(cx.api);
        let tz = gtm_areas::b::schedules::company_tz(db, co).await;
        if l.job.is_some() {
            (l.tools, l.behind) = fresh::answer_first(&wh, co, &tz, sources).await;
        } else {
            l.tools = fresh::update(&wh, co, &tz, sources).await;
        }
    }
    l.behind.extend(calls);
    l
}

impl Looked {
    /// The calendars and posts `sql` reads, with when each was last read.
    pub async fn add_calendars_and_posts(&mut self, cx: &Cx<'_>, sql: &str) {
        let tz = gtm_areas::b::schedules::company_tz(cx.db(), cx.co()).await;
        let mut said = fresh::calendars_and_posts(cx.db(), cx.co(), &tz, sql).await;
        fresh::mark_calendars(&mut said, &self.behind);
        self.tools.extend(said);
    }

    /// Keep what the answer was given from: each query and its rows, to run again once its tools are read. A query run
    /// again from numbers that are up to date takes back what was kept for it.
    pub async fn keep(&self, cx: &Cx<'_>, asked: &[(&str, &Value)]) {
        let Some(job) = &self.job else { return };
        let sqls: Vec<&str> = asked.iter().map(|a| a.0).collect();
        let kept: Vec<Value> = asked
            .iter()
            .filter(|_| !self.behind.is_empty())
            .filter_map(|(sql, rows)| {
                let rows: Vec<&Value> = rows.as_array()?.iter().take(ROWS).collect();
                Some(json!({ "sql": sql, "rows": rows, "tools": self.behind, "at": self.at.to_rfc3339() }))
            })
            .collect();
        let r = sqlx::query(
            "update jobs set progress = jsonb_set(coalesce(progress, '{}'::jsonb), '{behind}',
                (select coalesce(jsonb_agg(x), '[]'::jsonb) from jsonb_array_elements(coalesce(progress->'behind', '[]'::jsonb)) x where x->>'sql' <> all($3))
                 || $4::jsonb)
              where id::text = $1 and company_id::text = $2 and (progress ? 'behind' or $4::jsonb <> '[]'::jsonb)
                and jsonb_array_length(coalesce(progress->'behind', '[]'::jsonb)) < $5",
        )
        .bind(job)
        .bind(cx.co())
        .bind(&sqls)
        .bind(json!(kept))
        .bind(QUERIES)
        .execute(cx.db())
        .await;
        let r = match r {
            Ok(r) if r.rows_affected() > 0 && !kept.is_empty() => {
                again(cx.db(), cx.co(), job, Duration::zero()).await
            }
            Ok(_) => Ok(()),
            Err(e) => Err(e),
        };
        if let Err(e) = r {
            eprintln!("[follow-up] {job}: {e}");
        }
    }
}

/// Look at an answer's updates in `wait`: one queued job per answer.
async fn again(
    db: &gtm_db::PgPool,
    co: &str,
    job: &str,
    wait: Duration,
) -> Result<(), sqlx::Error> {
    gtm_jobs::route::enqueue_many(
        db,
        vec![
            gtm_jobs::NewJob::new(TASK, json!({ "companyId": co, "job": job }))
                .key(format!("again:{job}"))
                .run_at(Utc::now() + wait)
                .max_attempts(3),
        ],
    )
    .await
}

/// The queue's job: once the answer is written and its tools are read, the line when its numbers changed.
pub async fn run(api: &Api, p: &Value) -> Result<(), String> {
    let (co, job) = (sv(&p["companyId"]), sv(&p["job"]));
    look_again(api, &co, &job).await.map_err(|e| e.to_string())
}

type Job = (String, String, Value, Value);
async fn look_again(api: &Api, co: &str, job: &str) -> Result<(), sqlx::Error> {
    let db = &api.db;
    let row: Option<Job> = sqlx::query_as(
        "select kind, state, coalesce(input, '{}'::jsonb) || jsonb_build_object('chatId', coalesce(chat_id, input->>'chatId')), progress
           from jobs where id::text = $1 and company_id::text = $2 and progress ? 'behind'",
    )
    .bind(job)
    .bind(co)
    .fetch_optional(db)
    .await?;
    let Some((kind, state, input, progress)) = row else {
        return Ok(());
    };
    let kept: Vec<Value> = progress["behind"].as_array().cloned().unwrap_or_default();
    let tools = |k: &Value| -> Vec<String> {
        k["tools"]
            .as_array()
            .into_iter()
            .flatten()
            .map(sv)
            .collect()
    };
    // The calendars are read here (not twice within minutes); the other tools have jobs of their own.
    if kept.iter().flat_map(&tools).any(|t| fresh::is_calendar(&t)) {
        super::posts::calendars(api, co, Duration::minutes(15)).await;
    }
    if matches!(state.as_str(), "queued" | "running") {
        return again(db, co, job, Duration::seconds(5)).await;
    }
    // Stopped or failed: there's no answer to add to.
    if state != "done" || progress["stopped"] == json!(true) {
        return clear(db, co, job).await;
    }
    let mut came: HashMap<String, (String, DateTime<Utc>)> = HashMap::new();
    let mut fresh_ones: Vec<(&Value, Vec<String>)> = vec![];
    for k in &kept {
        let at = sv(&k["at"]).parse::<DateTime<Utc>>().unwrap_or_default();
        let mut updated = vec![];
        for t in tools(k) {
            let r = if fresh::is_calendar(&t) {
                fresh::calendar_since(db, co, &t, at).await
            } else {
                fresh::since(db, co, &t, at).await
            };
            match r {
                fresh::Since::Updated(name, when) => {
                    came.insert(t.clone(), (name, when));
                    updated.push(t);
                }
                fresh::Since::Going if Utc::now() - at < Duration::minutes(GIVE_UP) => {
                    let young = Utc::now() - at < Duration::minutes(3);
                    let wait = Duration::seconds(if young { 5 } else { 30 });
                    return again(db, co, job, wait).await;
                }
                _ => {}
            }
        }
        if !updated.is_empty() {
            fresh_ones.push((k, updated));
        }
    }
    let mut found: Vec<(Changes, Vec<String>)> = vec![];
    for (k, updated) in fresh_ones {
        let Ok(now) = ask::query(db, co, &sv(&k["sql"])).await else {
            continue;
        };
        let rows = |v: &Value| v.as_array().cloned().unwrap_or_default();
        let c = compare(&rows(&k["rows"]), &rows(&now["rows"]));
        if !c.is_empty() {
            found.push((c, updated));
        }
    }
    let chat = sv(&input["chatId"]);
    let team = kind == "chief.chatAnswer";
    let text: String = if team {
        sqlx::query_scalar("select text from chat_messages where company_id::text = $1 and chat_id = $2 and id = $3")
            .bind(co)
            .bind(&chat)
            .bind(sv(&input["msgId"]))
            .fetch_optional(db)
            .await?
            .unwrap_or_default()
    } else {
        sv(&progress["text"])
    };
    let Some((what, of)) = worth_saying(found, &text) else {
        return clear(db, co, job).await;
    };
    let tz = gtm_areas::b::schedules::company_tz(db, co).await;
    let mut names: Vec<&str> = vec![];
    let mut when = DateTime::<Utc>::default();
    for (name, t) in of.iter().filter_map(|t| came.get(t)) {
        if !names.contains(&name.as_str()) {
            names.push(name);
        }
        when = when.max(*t);
    }
    let from = format!(
        "{}, updated {}",
        listed(&names),
        fresh::local(when, &tz).unwrap_or_default()
    );
    let names_of: Vec<(String, String)> = came.into_iter().map(|(k, v)| (k, v.0)).collect();
    let what = what.line(&names_of);

    // Said once: whoever takes `behind` off the answer says it, in the same commit.
    let mut tx = db.begin().await?;
    let mine = sqlx::query(
        "update jobs set progress = progress - 'behind' where id::text = $1 and company_id::text = $2 and progress ? 'behind'",
    )
    .bind(job)
    .bind(co)
    .execute(&mut *tx)
    .await?
    .rows_affected()
        > 0;
    if !mine {
        return tx.rollback().await;
    }
    if team {
        // A team chat's answer is one message: the line goes under it.
        sqlx::query("update chat_messages set text = text || $4 where company_id::text = $1 and chat_id = $2 and id = $3")
            .bind(co)
            .bind(&chat)
            .bind(sv(&input["msgId"]))
            .bind(format!("\n\nNew numbers: {what}. {from}."))
            .execute(&mut *tx)
            .await?;
        return tx.commit().await;
    }
    // The answer is in the chat before the line that follows it.
    let settled = gtm_areas::b::chat_store::settle_in(&mut tx, co, &chat).await;
    // Something else was asked meanwhile: the line says which question it is about.
    let about: Option<String> = sqlx::query_scalar(
        "select q.text from chat_message q where q.company_id::text = $1 and q.chat_id = $2 and q.role = 'user' and q.job_id = $3
            and exists (select 1 from chat_message l where l.company_id = q.company_id and l.chat_id = q.chat_id and l.role = 'user' and l.seq > q.seq)",
    )
    .bind(co)
    .bind(&chat)
    .bind(job)
    .fetch_optional(&mut *tx)
    .await?;
    let about = about.map_or(String::new(), |q| {
        let q = gtm_areas::b::chat_store::without_files(&q);
        let q = js::trim(&q).replace('\n', " ");
        let cut = js::slice(&q, 80);
        format!(" for “{cut}{}”", if cut.len() < q.len() { "…" } else { "" })
    });
    let said = match settled {
        Ok(_) => gtm_areas::b::chat_store::append_in(
            &mut tx,
            co,
            &chat,
            "assistant",
            &format!("New numbers{about}: {what}. {from}."),
            None,
            Some(&key_of(job)),
            None,
        )
        .await
        .map(|_| ()),
        Err(e) => Err(e),
    };
    if let Err(e) = said {
        // The chat was deleted: nowhere to say it.
        eprintln!("[follow-up] {job}: {e}");
        tx.rollback().await?;
        return clear(db, co, job).await;
    }
    sqlx::query("select pipeline.notify_views($1::uuid, array['chief.chat'])")
        .bind(co)
        .execute(&mut *tx)
        .await?;
    tx.commit().await
}

/// The key of the line that follows the answer `job`.
pub fn key_of(job: &str) -> String {
    format!("again:{job}")
}

async fn clear(db: &gtm_db::PgPool, co: &str, job: &str) -> Result<(), sqlx::Error> {
    sqlx::query("update jobs set progress = progress - 'behind' where id::text = $1 and company_id::text = $2")
        .bind(job)
        .bind(co)
        .execute(db)
        .await
        .map(|_| ())
}

fn listed(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [a] => (*a).to_owned(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

// ---- what changed --------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
struct Change {
    /// The row's own words ("Brand"), when there is more than one row.
    of: Vec<String>,
    name: String,
    old: Option<f64>,
    new: Option<f64>,
}
#[derive(Debug, Clone, Default, PartialEq)]
struct Changes {
    numbers: Vec<Change>,
    /// Rows that weren't there before, and rows that are gone.
    new: Vec<String>,
    gone: Vec<String>,
}

fn num(v: &Value, text_too: bool) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) if text_too => s.trim().parse().ok().filter(|x: &f64| x.is_finite()),
        _ => None,
    }
}
fn word(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        x => x.to_string(),
    }
}

/// What differs between a query's rows then and now: rows are matched by their words, their numbers compared as they
/// are shown.
fn compare(was: &[Value], is: &[Value]) -> Changes {
    let cols: Vec<String> = was
        .first()
        .or(is.first())
        .and_then(Value::as_object)
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default();
    let one = was.len() <= 1 && is.len() <= 1;
    // A number in every row that has a value.
    let (numbers, words): (Vec<&String>, Vec<&String>) = cols.iter().partition(|c| {
        let mut all = was
            .iter()
            .chain(is)
            .map(|r| &r[c.as_str()])
            .filter(|v| !v.is_null())
            .peekable();
        all.peek().is_some() && all.all(|v| num(v, one).is_some())
    });
    let mut out = Changes::default();
    let mut differ = |of: Vec<String>, a: &Value, b: &Value| {
        for c in &numbers {
            let (old, new) = (num(&a[c.as_str()], one), num(&b[c.as_str()], one));
            if old.map(shown) != new.map(shown) {
                out.numbers.push(Change {
                    of: of.clone(),
                    name: (*c).clone(),
                    old,
                    new,
                });
            }
        }
    };
    if one {
        if !(was.is_empty() && is.is_empty()) {
            let none = Value::Null;
            differ(
                vec![],
                was.first().unwrap_or(&none),
                is.first().unwrap_or(&none),
            );
        }
        return out;
    }
    let of = |r: &Value| -> Vec<String> {
        words
            .iter()
            .map(|c| word(&r[c.as_str()]))
            .filter(|w| !w.is_empty())
            .collect()
    };
    // Rows with the same words are told apart by their order.
    let keyed = |rows: &[Value]| -> Vec<((Vec<String>, usize), Value)> {
        let mut seen: HashMap<Vec<String>, usize> = HashMap::new();
        rows.iter()
            .map(|r| {
                let k = of(r);
                let n = seen.entry(k.clone()).or_default();
                *n += 1;
                ((k, *n), r.clone())
            })
            .collect()
    };
    let (before, after) = (keyed(was), keyed(is));
    let now: HashMap<_, _> = after.iter().map(|(k, r)| (k, r)).collect();
    let then: HashMap<_, _> = before.iter().map(|(k, r)| (k, r)).collect();
    let mut gone = vec![];
    for (k, r) in &before {
        match now.get(k) {
            Some(n) => differ(k.0.clone(), r, n),
            None => gone.push(k.0.first().cloned().unwrap_or_default()),
        }
    }
    // A cut list says nothing about which rows are new or gone.
    if was.len() < ROWS && is.len() < ROWS {
        out.new = after
            .iter()
            .filter(|(k, _)| !then.contains_key(k))
            .map(|(k, _)| k.0.first().cloned().unwrap_or_default())
            .collect();
        out.gone = gone;
    }
    out
}

/// A number as people write it: 1,240 · 12.5 · 0.034.
fn shown(x: f64) -> String {
    let places = if x == 0. || x.abs() >= 1. { 2 } else { 3 };
    let s = format!("{:.places$}", x.abs());
    let (whole, part) = s.split_once('.').unwrap_or((&s, ""));
    let mut out = String::new();
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if !part.trim_end_matches('0').is_empty() {
        out = format!(
            "{out}.{}",
            if x.abs() >= 1. {
                part
            } else {
                part.trim_end_matches('0')
            }
        );
    }
    if x < 0. && out != "0" {
        out.insert(0, '-');
    }
    out
}

static NUMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d[\d,]*)(\.\d+)?\s?([kKmM%])?").expect("re"));
/// Is this number in the answer's words, however it was rounded there?
fn told(text: &str, x: f64) -> bool {
    NUMBER.captures_iter(text).any(|c| {
        let part = c.get(2).map_or("", |p| p.as_str());
        let Ok(n) = format!("{}{part}", c[1].replace(',', "")).parse::<f64>() else {
            return false;
        };
        let ten = 10f64.powi(part.len().saturating_sub(1) as i32);
        let same = |v: f64| ((v.abs() * ten).round() / ten - n).abs() < 1e-9;
        match c.get(3).map(|u| u.as_str()) {
            Some("k" | "K") => same(x / 1e3),
            Some("m" | "M") => same(x / 1e6),
            Some("%") => same(x) || same(x * 100.),
            _ => same(x),
        }
    })
}

/// The changes to say: the numbers the answer gave, when any of those changed; else what changed in the last query (an
/// answer can be worked out from its rows). None: nothing did. With the tools they came from.
fn worth_saying(
    found: Vec<(Changes, Vec<String>)>,
    answer: &str,
) -> Option<(Changes, Vec<String>)> {
    let mut said = Changes::default();
    let mut from: Vec<String> = vec![];
    let mut rest = vec![];
    for (mut c, tools) in found {
        let (given, other): (Vec<Change>, Vec<Change>) = c
            .numbers
            .into_iter()
            .partition(|n| n.old.is_some_and(|x| told(answer, x)));
        if !given.is_empty() {
            for n in given {
                let twice = |s: &Change| s.of == n.of && s.old == n.old && s.new == n.new;
                if !said.numbers.iter().any(twice) {
                    said.numbers.push(n);
                }
            }
            from.extend(tools.clone());
        }
        // The answer already gives the new one (it looked again before it was written).
        c.numbers = other
            .into_iter()
            .filter(|n| !n.new.is_some_and(|x| told(answer, x)))
            .collect();
        if !c.is_empty() {
            rest.push((c, tools));
        }
    }
    if said.is_empty() {
        rest.pop()
    } else {
        Some((said, from))
    }
}

/// Column names that say nothing about what was counted.
const PLAIN: &[&str] = &[
    "?column?", "count", "sum", "total", "value", "n", "avg", "min", "max", "round", "coalesce",
    "number", "result", "int4", "int8", "float8", "numeric",
];

impl Changes {
    fn is_empty(&self) -> bool {
        self.numbers.is_empty() && self.new.is_empty() && self.gone.is_empty()
    }
    /// "Brand, spend 1,240 (was 1,180); leads 14 (was 12)". `names`: tools as the tables call them, and their names.
    fn line(&self, names: &[(String, String)]) -> String {
        let name = |w: &String| {
            names
                .iter()
                .find(|(k, _)| k == w)
                .map_or_else(|| js::slice(w, 60), |n| n.1.clone())
        };
        let n = |x: Option<f64>| x.map_or_else(|| "none".to_owned(), shown);
        let mut parts: Vec<String> = self
            .numbers
            .iter()
            .take(SAID)
            .map(|c| {
                let mut of: Vec<String> = c.of.iter().map(name).collect();
                if !PLAIN.contains(&c.name.as_str()) {
                    of.push(c.name.replace('_', " "));
                }
                format!("{} {} (was {})", of.join(", "), n(c.new), n(c.old))
                    .trim_start()
                    .to_owned()
            })
            .collect();
        if self.numbers.len() > SAID {
            parts.push(format!("{} more changed", self.numbers.len() - SAID));
        }
        if self.numbers.is_empty() {
            for (what, rows) in [("new", &self.new), ("no longer there", &self.gone)] {
                let first: Vec<String> = rows
                    .iter()
                    .filter(|r| !r.is_empty())
                    .take(SAID)
                    .map(name)
                    .collect();
                if rows.is_empty() {
                    continue;
                }
                parts.push(if first.is_empty() {
                    format!("{} {what}", rows.len())
                } else if rows.len() > first.len() {
                    format!(
                        "{what}: {} and {} more",
                        first.join(", "),
                        rows.len() - first.len()
                    )
                } else {
                    format!("{what}: {}", first.join(", "))
                });
            }
        }
        parts.join("; ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(was: Value, is: Value, answer: &str) -> Option<String> {
        let rows = |v: Value| v.as_array().cloned().expect("rows");
        let c = compare(&rows(was), &rows(is));
        if c.is_empty() {
            return None;
        }
        worth_saying(vec![(c, vec!["google_ads".into()])], answer)
            .map(|c| c.0.line(&[("google_ads".into(), "Google Ads".into())]))
    }

    #[test]
    fn one_row() {
        let was = json!([{ "spend": 1180, "leads": 12, "through": "2026-12-28" }]);
        let is = json!([{ "spend": 1240.5, "leads": 12, "through": "2026-12-29" }]);
        assert_eq!(
            said(was.clone(), is, "You spent $1,180.").as_deref(),
            Some("spend 1,240.50 (was 1,180)")
        );
        // The same numbers, up to another day: nothing changed.
        let same = json!([{ "spend": 1180.001, "leads": 12, "through": "2026-12-29" }]);
        assert_eq!(said(was, same, ""), None);
        // Nothing there before.
        assert_eq!(
            said(json!([{ "sum": null }]), json!([{ "sum": 5 }]), "").as_deref(),
            Some("5 (was none)")
        );
        assert_eq!(said(json!([]), json!([]), ""), None);
    }

    #[test]
    fn rows_are_matched_by_their_words() {
        let was =
            json!([{ "campaign": "Brand", "spend": 100 }, { "campaign": "Generic", "spend": 50 }]);
        // Another order isn't a change.
        let turned =
            json!([{ "campaign": "Generic", "spend": 50 }, { "campaign": "Brand", "spend": 100 }]);
        assert_eq!(said(was.clone(), turned, ""), None);
        let is =
            json!([{ "campaign": "Generic", "spend": 170 }, { "campaign": "Brand", "spend": 101 }]);
        // What the answer gave comes first, and alone.
        assert_eq!(
            said(was.clone(), is.clone(), "Generic cost $50").as_deref(),
            Some("Generic, spend 170 (was 50)")
        );
        assert_eq!(
            said(was.clone(), is, "Generic costs most").as_deref(),
            Some("Brand, spend 101 (was 100); Generic, spend 170 (was 50)")
        );
        let more =
            json!([{ "campaign": "Brand", "spend": 100 }, { "campaign": "Launch", "spend": 9 }]);
        assert_eq!(
            said(was, more, "").as_deref(),
            Some("new: Launch; no longer there: Generic")
        );
        assert_eq!(
            said(
                json!([{ "source": "google_ads", "total": 1 }, { "source": "x", "total": 2 }]),
                json!([{ "source": "google_ads", "total": 7 }, { "source": "x", "total": 2 }]),
                ""
            )
            .as_deref(),
            Some("Google Ads 7 (was 1)")
        );
    }

    #[test]
    fn numbers_as_people_write_them() {
        for (x, s) in [
            (1_234_567., "1,234,567"),
            (999.999, "1,000"),
            (12.5, "12.50"),
            (0.0342, "0.034"),
            (-1500., "-1,500"),
            (0., "0"),
        ] {
            assert_eq!(shown(x), s);
        }
        for (text, x) in [
            ("$1,180.50 spent", 1180.5),
            ("about 1,181", 1180.5),
            ("12.3k views", 12_345.),
            ("3.4% of them", 0.0342),
        ] {
            assert!(told(text, x), "{text}");
        }
        assert!(!told("1,180 spent", 1240.));
        // Looked again before it was written: the answer has the new number.
        let (was, is) = (json!([{ "leads": 40 }]), json!([{ "leads": 42 }]));
        assert_eq!(said(was, is, "42 leads"), None);
    }
}
