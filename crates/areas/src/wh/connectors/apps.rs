//! Any other tool → warehouse, through the company's own sign-in: what it can list is copied (`app_pick`), and what an
//! agent read live is kept and updated too (`keep_read`). Each record is stored whole under its tool and kind, once,
//! under its own id. The first load reads every page (up to a limit); later ones stop where nothing is new, and once a
//! week everything is read again, so what was deleted there goes here too.

use super::super::store::{hash_of, put_raw};
use super::super::{Connector, Meta, RunCtx, RunResult, SR, SyncError, Wh};
use super::app_pick::{self, Read};
use chrono::{DateTime, Duration, Utc};
use futures::future::BoxFuture;
use gtm_connections::apps::{App, Refused};
use serde_json::{Map, Value, json};
use sqlx::PgPool;

/// Calls in one run; the rest of a first load follows half a minute later.
const CALLS: usize = 12;
/// An update is done in one go (a page or two of each list), so what is read is never half new.
const CALLS_UPDATE: usize = 80;
/// Pages of one list (about 2,000 records), and how many records another list is read for.
const PAGES: i64 = 20;
const PARENTS: i64 = 25;
/// At a daily update only for the ones that changed last.
const PARENTS_DAILY: i64 = 10;
/// Reads an agent made that are kept up to date, and for how long after the last time somebody asked.
const SAVED: i64 = 10;
const SAVED_DAYS: i64 = 30;

pub struct Apps;

pub const META: Meta = Meta {
    source: "app",
    history_months: 0,
    every_ms: 86_400_000,
};
pub fn is_app(source: &str) -> bool {
    source.starts_with("app:")
}

fn fail(e: Refused) -> SyncError {
    match e.status {
        429 => SyncError::RateLimited(10 * 60_000),
        _ => SyncError::Failed(e.why),
    }
}

/// The tool as the company signed in to it now.
async fn app_of(w: &Wh, company: &str, slug: &str) -> SR<App> {
    let account: Option<Option<String>> = sqlx::query_scalar(
        "select args->>1 from added_tools where company_id::text = $1 and transport = 'app' and args->>0 = $2 and status = 'ok' limit 1",
    )
    .bind(company)
    .bind(slug)
    .fetch_optional(&w.db)
    .await?;
    let Some(account) = account else {
        return Err(SyncError::NotConnected);
    };
    let key = gtm_connections::keys::for_company(&w.db, company)
        .await
        .map_err(|e| SyncError::Failed(e.to_string()))?
        .ok_or(SyncError::NotConnected)?;
    Ok(App {
        base: w.composio_base.clone(),
        key: key.value,
        company: company.to_owned(),
        toolkit: slug.to_owned(),
        account: account.filter(|a| !a.is_empty()),
    })
}

/// Where a load is.
#[derive(Default, serde::Serialize, serde::Deserialize, Clone)]
#[serde(default)]
struct At {
    account: String,
    lists: Vec<Value>,
    listed_at: Option<DateTime<Utc>>,
    /// The list being read, the record it's read for, its page, and where the next page starts.
    i: usize,
    parent: usize,
    page: i64,
    token: Option<Value>,
    /// This pass: when it began, and whether it reads everything.
    began: Option<DateTime<Utc>>,
    whole: bool,
    whole_at: Option<DateTime<Utc>>,
    last: Option<DateTime<Utc>>,
    /// Lists with more in the tool than is kept here.
    capped: Vec<String>,
    /// Lists it said no to, in its words.
    refused: Map<String, Value>,
    /// The agents' own reads, still to do in this pass.
    saved: Option<usize>,
}

impl Connector for Apps {
    fn meta(&self) -> Meta {
        META
    }
    fn run<'a>(&'a self, w: &'a Wh, c: RunCtx) -> BoxFuture<'a, SR<RunResult>> {
        Box::pin(async move {
            let slug = c.source.trim_start_matches("app:").to_owned();
            let app = app_of(w, &c.company, &slug).await?;
            let mut at: At =
                serde_json::from_value(Value::Object(c.cursor.clone())).unwrap_or_default();
            let account = app.account.clone().unwrap_or_default();
            if at.account != account {
                // Another account signed in: nothing of the last one stays.
                if !at.account.is_empty() {
                    sqlx::query("delete from wh.raw where company_id::text = $1 and source = $2")
                        .bind(&c.company)
                        .bind(&c.source)
                        .execute(&w.db)
                        .await?;
                }
                at = At {
                    account,
                    ..At::default()
                };
            }
            if at.began.is_none() {
                // Its list of actions changes rarely: looked at again once a week.
                if at.listed_at.is_none_or(|t| c.now - t > Duration::days(7)) {
                    let all = app.actions().await.map_err(fail)?;
                    at.lists = app_pick::pick(&slug, &all)
                        .iter()
                        .map(Read::to_json)
                        .collect();
                    at.listed_at = Some(c.now);
                }
                at.began = Some(c.now);
                at.whole = at.whole_at.is_none_or(|t| c.now - t > Duration::days(7));
                (at.i, at.parent, at.page, at.token, at.saved) = (0, 0, 0, None, None);
                at.refused = Map::new();
            }
            let lists: Vec<Read> = at.lists.iter().filter_map(Read::from_json).collect();
            let (mut rows, mut calls) = (0, 0);
            let most = if at.last.is_some() {
                CALLS_UPDATE
            } else {
                CALLS
            };
            while calls < most && at.i < lists.len() {
                // As it is now: a page limit just learned counts from the next page on.
                let now = at.lists.get(at.i).and_then(Read::from_json);
                let l = now.as_ref().unwrap_or(&lists[at.i]);
                let did = step(w, &c, &app, l, &mut at).await;
                match did {
                    Ok(Some(n)) => {
                        calls += 1;
                        rows += n;
                    }
                    // Nothing to ask (no record to read it for): the next list.
                    Ok(None) => next_list(&mut at),
                    Err(e) if matches!(e, SyncError::RateLimited(_)) => return Err(e),
                    Err(SyncError::Failed(why)) => {
                        // One list refused (no access to it, not on their plan) never stops the others.
                        calls += 1;
                        if at.parent > 0 {
                            // One of the records it's read for: the others still are.
                            cap(&mut at, &l.object);
                            at.parent += 1;
                            (at.page, at.token) = (0, None);
                            continue;
                        }
                        at.refused.insert(
                            l.object.clone(),
                            json!(gtm_connections::mcp::cut(&why, 160)),
                        );
                        next_list(&mut at);
                    }
                    Err(e) => return Err(e),
                }
            }
            if at.i >= lists.len() {
                let mine = saved(&w.db, &c.company, &c.source).await?;
                let mut n = at.saved.unwrap_or(0);
                while calls < most && n < mine.len() {
                    let (action, args, again) = &mine[n];
                    n += 1;
                    let again = match again {
                        Some(a) => *a,
                        None => {
                            let a = app_pick::again(
                                &slug,
                                &app.definition(action).await.map_err(fail)?,
                            );
                            sqlx::query("update wh.saved_reads set again = $4 where company_id::text = $1 and source = $2 and action = $3")
                                .bind(&c.company)
                                .bind(&c.source)
                                .bind(action)
                                .bind(a)
                                .execute(&w.db)
                                .await?;
                            a
                        }
                    };
                    if !again {
                        continue;
                    }
                    calls += 1;
                    match app.read(action, args).await {
                        Ok(v) => {
                            rows += put_read(&w.db, &c.company, &c.source, &slug, action, args, &v)
                                .await?
                        }
                        Err(e) if e.status == 429 => return Err(fail(e)),
                        Err(e) => {
                            at.refused.insert(
                                action.clone(),
                                json!(gtm_connections::mcp::cut(&e.why, 160)),
                            );
                        }
                    }
                }
                at.saved = Some(n);
                if n >= mine.len() {
                    let asked = lists.len() + mine.iter().filter(|m| m.2 != Some(false)).count();
                    // Everything refused: that's the tool not working, not a tool with nothing in it.
                    if asked > 0 && at.refused.len() >= asked {
                        let why = at
                            .refused
                            .values()
                            .next()
                            .and_then(Value::as_str)
                            .unwrap_or("It didn't answer")
                            .to_owned();
                        return Err(SyncError::Failed(why));
                    }
                    if at.whole {
                        at.whole_at = at.began;
                    }
                    at.last = at.began.take();
                }
            }
            let more = at.began.is_some();
            Ok(RunResult {
                rows,
                cursor: serde_json::to_value(&at).unwrap_or_default(),
                more,
            })
        })
    }
}

fn next_list(at: &mut At) {
    at.i += 1;
    (at.parent, at.page, at.token) = (0, 0, None);
}

/// One page of one list. `None`: there was nothing to ask.
async fn step(w: &Wh, c: &RunCtx, app: &App, l: &Read, at: &mut At) -> SR<Option<i64>> {
    let mut inputs = l.inputs.clone();
    let mut belongs = None;
    // The record this list is read for: the ones that changed last come first.
    if let Some((parent, key, number)) = &l.inside {
        let id: Option<String> = sqlx::query_scalar(
            "select external_id from wh.raw where company_id::text = $1 and source = $2 and object = $3
              order by coalesce(data->>'changed', data->>'made') desc nulls last, external_id limit 1 offset $4",
        )
        .bind(&c.company)
        .bind(&c.source)
        .bind(parent)
        .bind(at.parent as i64)
        .fetch_optional(&w.db)
        .await?;
        let most = if at.whole { PARENTS } else { PARENTS_DAILY };
        let Some(id) = id else {
            // Read for every one of them: what this pass didn't see is gone there.
            if at.whole && at.parent > 0 && !at.capped.contains(&l.object) {
                gone(w, c, l, at).await?;
            }
            return Ok(None);
        };
        if at.parent as i64 >= most {
            if at.whole {
                cap(at, &l.object);
            }
            return Ok(None);
        }
        let v = if *number {
            id.parse::<i64>().map_or_else(|_| json!(id), |n| json!(n))
        } else {
            json!(id)
        };
        inputs.insert(key.clone(), v);
        // Each of its records says which one it belongs to.
        belongs = Some(json!(id));
    }
    if let (Some(k), false, Some(last)) = (&l.since, at.whole, at.last) {
        // A day back: a record saved while the last one ran isn't missed.
        inputs.insert(
            k.clone(),
            json!((last - Duration::days(1)).to_rfc3339_opts(chrono::SecondsFormat::Secs, true)),
        );
    }
    if let Some((k, kind)) = &l.next {
        match kind.as_str() {
            "page" if at.page > 0 => drop(inputs.insert(k.clone(), json!(at.page + 1))),
            "offset" if at.page > 0 => {
                drop(inputs.insert(k.clone(), json!(at.page * l.size.max(1) as i64)))
            }
            "id" => drop(inputs.insert(k.clone(), at.token.clone().unwrap_or(json!(0)))),
            "cursor" => {
                if let Some(t) = &at.token {
                    inputs.insert(k.clone(), t.clone());
                }
            }
            _ => {}
        }
    }
    let mut size = l.size;
    let got = match app.read(&l.action, &Value::Object(inputs.clone())).await {
        // A page smaller than we asked for is its limit: its own page size, from now on.
        Err(e) if e.status != 429 && at.page == 0 && too_big(l, &e.why) => {
            let key = l
                .inputs
                .iter()
                .find(|(_, v)| **v == json!(l.size))
                .map(|x| x.0.clone())
                .unwrap_or_default();
            inputs.remove(&key);
            let got = app
                .read(&l.action, &Value::Object(inputs))
                .await
                .map_err(fail)?;
            size = app_pick::records(&got).len();
            if let Some(p) = at.lists.get_mut(at.i) {
                p["size"] = json!(size);
                if let Some(m) = p["inputs"].as_object_mut() {
                    m.remove(&key);
                }
            }
            got
        }
        r => r.map_err(fail)?,
    };
    let found = app_pick::records(&got);
    let mut items = Vec::with_capacity(found.len());
    for r in &found {
        let (id, mut v) = app_pick::kept(&l.object, r);
        if let (Some((parent, ..)), Some(b)) = (&l.inside, &belongs) {
            v["record"][format!("in_{parent}")] = b.clone();
        }
        items.push((id.unwrap_or_else(|| hash_of(&v)), v));
    }
    let new = put_raw(&w.db, &c.company, &c.source, &l.object, &items).await?;
    let ids: Vec<&str> = items.iter().map(|x| x.0.as_str()).collect();
    // Seen in this pass, changed or not: what a whole pass doesn't see is gone there.
    sqlx::query("update wh.raw set synced_at = now() where company_id::text = $1 and source = $2 and object = $3 and external_id = any($4)")
        .bind(&c.company)
        .bind(&c.source)
        .bind(&l.object)
        .bind(&ids)
        .execute(&w.db)
        .await?;
    at.page += 1;
    let last = || {
        found
            .last()
            .and_then(|r| r.get("id"))
            .filter(|v| v.is_string() || v.is_number())
            .cloned()
    };
    let way = l.next.as_ref().map(|n| (n.0.as_str(), n.1.as_str()));
    let token = match way {
        Some((_, "id")) => last(),
        // "There is more", with no word of where: after the last one's own id.
        Some((k, "cursor"))
            if k.to_lowercase().ends_with("after") && app_pick::says_more(&got, 0) =>
        {
            app_pick::next_token(&got).or_else(last)
        }
        _ => app_pick::next_token(&got),
    };
    let filled = size > 0 && found.len() >= size;
    let next = match way.map(|n| n.1) {
        Some("cursor") => token.is_some() && token != at.token,
        Some("id") => filled && token.is_some() && token != at.token,
        // No page size of its own: until a page brings nothing.
        Some(_) => filled || (size == 0 && new > 0),
        None => false,
    };
    // A full page and no way to the next one: there may be more there than is kept here.
    if !next
        && filled
        && way.is_none_or(|n| n.1 == "cursor")
        && size > 1
        && !app_pick::says_no_more(&got, 0)
    {
        cap(at, &l.object);
    } else if at.page == 1 && at.parent == 0 && at.whole {
        at.capped.retain(|o| *o != l.object);
    }
    at.token = token;
    // Newest first and this page brought nothing: the rest is older still.
    let newest = l.newest || falling(&items);
    let done = !next || found.is_empty() || (!at.whole && newest && new == 0);
    let full = at.page >= PAGES && !done;
    if full {
        cap(at, &l.object);
    }
    if done || full {
        if l.inside.is_some() {
            at.parent += 1;
            (at.page, at.token) = (0, None);
        } else {
            if at.whole && !at.capped.contains(&l.object) {
                gone(w, c, l, at).await?;
            }
            next_list(at);
        }
    }
    Ok(Some(new))
}

fn cap(at: &mut At, object: &str) {
    if !at.capped.iter().any(|o| o == object) {
        at.capped.push(object.to_owned());
    }
}
/// Everything of this list was read again: what wasn't seen was deleted there.
async fn gone(w: &Wh, c: &RunCtx, l: &Read, at: &At) -> Result<(), sqlx::Error> {
    sqlx::query("delete from wh.raw where company_id::text = $1 and source = $2 and object = $3 and synced_at < $4")
        .bind(&c.company)
        .bind(&c.source)
        .bind(&l.object)
        .bind(at.began)
        .execute(&w.db)
        .await?;
    Ok(())
}
fn too_big(l: &Read, why: &str) -> bool {
    let w = why.to_lowercase();
    l.size > 1
        && (["limit", "size", "maximum", "per_page", "count", "less than"]
            .iter()
            .any(|k| w.contains(k))
            || l.inputs
                .iter()
                .any(|(k, v)| *v == json!(l.size) && w.contains(&k.to_lowercase())))
}

/// Is this page newest first? Only when its own dates say so.
fn falling(items: &[(String, Value)]) -> bool {
    ["changed", "made"].iter().any(|k| {
        let t: Vec<&str> = items.iter().filter_map(|(_, v)| v[*k].as_str()).collect();
        t.len() > 2
            && t.len() == items.len()
            && t.windows(2).all(|p| p[0] >= p[1])
            && t.first() != t.last()
    })
}

// ---- what an agent read live -------------------------------------------------------------------------------------------

async fn saved(
    db: &PgPool,
    company: &str,
    source: &str,
) -> Result<Vec<(String, Value, Option<bool>)>, sqlx::Error> {
    sqlx::query_as(
        "select action, args, again from wh.saved_reads where company_id::text = $1 and source = $2 and used_at > now() - make_interval(days => $3)
          and again is distinct from false order by used_at desc limit $4",
    )
    .bind(company)
    .bind(source)
    .bind(SAVED_DAYS as i32)
    .bind(SAVED)
    .fetch_all(db)
    .await
}

/// The records of one read. Without ids of their own they're this read's rows: the next time replaces them.
async fn put_read(
    db: &PgPool,
    company: &str,
    source: &str,
    slug: &str,
    action: &str,
    args: &Value,
    got: &Value,
) -> Result<i64, sqlx::Error> {
    let object = app_pick::object_of(slug, action);
    let mine = format!("{}:", &hash_of(&json!([action, args]))[..12]);
    let mut own = vec![];
    let items: Vec<(String, Value)> = app_pick::records(got)
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let (id, mut v) = app_pick::kept(&object, r);
            let id = id.unwrap_or_else(|| {
                // What was asked goes with it, or the number means nothing ("visits: 900" of which site?).
                if args.as_object().is_some_and(|a| !a.is_empty()) {
                    v["record"]["asked"] = app_pick::clean(args);
                }
                let id = format!("{mine}{i}");
                own.push(id.clone());
                id
            });
            (id, v)
        })
        .collect();
    let n = put_raw(db, company, source, &object, &items).await?;
    sqlx::query("delete from wh.raw where company_id::text = $1 and source = $2 and object = $3 and external_id like $4 || '%' and external_id <> all($5)")
        .bind(company)
        .bind(source)
        .bind(&object)
        .bind(&mine)
        .bind(&own)
        .execute(db)
        .await?;
    Ok(n)
}

/// An agent just read this from a tool: its records are kept, and it is read again whenever the tool is
/// updated (never one that costs money each time: that keeps the time it was read).
pub async fn keep_read(
    db: &PgPool,
    company: &str,
    slug: &str,
    action: &str,
    args: &Value,
    got: &Value,
) -> Result<(), sqlx::Error> {
    let source = format!("app:{slug}");
    let args = if args.is_object() {
        args.clone()
    } else {
        json!({})
    };
    let on: Option<bool> = sqlx::query_scalar(
        "select enabled from wh.sources where company_id::text = $1 and source = $2",
    )
    .bind(company)
    .bind(&source)
    .fetch_optional(db)
    .await?;
    if on != Some(true) {
        return Ok(());
    }
    put_read(db, company, &source, slug, action, &args, got).await?;
    sqlx::query(
        "insert into wh.saved_reads (company_id, source, action, args, args_hash) values ($1::uuid, $2, $3, $4, $5)
         on conflict (company_id, source, action, args_hash) do update set used_at = now()",
    )
    .bind(company)
    .bind(&source)
    .bind(action)
    .bind(&args)
    .bind(hash_of(&args))
    .execute(db)
    .await?;
    Ok(())
}
