//! Rows in (Node `pipeline/outbound/table-io.ts`, the "in" half): the table's key (webhook URL and table API), skipping
//! rows already there, scheduled sources, and the ad audience lists the audience action column fills.

use super::tbl::{cut, js_string, s, truthy, ts};
use super::{Result, say};
use gtm_providers::Providers;
use serde_json::{Map, Value, json};
use sqlx::PgPool;

fn trim(x: &str) -> &str {
    crate::toolkit::js::trim(x)
}

// ---- The table's key ------------------------------------------------------------------------------------------------------
pub async fn table_key(db: &PgPool, table: &str, rotate: bool) -> Result<String> {
    let cur: Option<String> =
        sqlx::query_scalar("select token from table_keys where table_id::text = $1")
            .bind(table)
            .fetch_optional(db)
            .await?;
    if let Some(c) = cur
        && !rotate
    {
        return Ok(c);
    }
    use base64::Engine;
    let mut b = [0u8; 18];
    getrandom::fill(&mut b).map_err(|e| super::Error::Say(e.to_string()))?;
    let token = format!(
        "tk_{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
    );
    if rotate {
        sqlx::query("insert into table_keys (table_id, token) values ($1::uuid,$2) on conflict (table_id) do update set token = excluded.token, created_at = now()")
            .bind(table).bind(&token).execute(db).await?;
        return Ok(token);
    }
    // Two first loads at once: the first key saved wins and both get it back, so the URL shown always works.
    sqlx::query("insert into table_keys (table_id, token) values ($1::uuid,$2) on conflict (table_id) do nothing")
        .bind(table)
        .bind(&token)
        .execute(db)
        .await?;
    Ok(
        sqlx::query_scalar("select token from table_keys where table_id::text = $1")
            .bind(table)
            .fetch_one(db)
            .await?,
    )
}
/// `(table id, workspace id)` for a key.
pub async fn table_for_key(db: &PgPool, token: &str) -> Result<Option<(String, String)>> {
    let ok = token.len() >= 23
        && token.starts_with("tk_")
        && token[3..]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if !ok {
        return Ok(None);
    }
    Ok(sqlx::query_as("select t.id::text, t.workspace_id::text from table_keys k join tables t on t.id = k.table_id where k.token = $1").bind(token).fetch_optional(db).await?)
}
/// Rows from a webhook or the API: one object, an array, or `{ rows: [...] }`.
pub fn rows_from(body: &Value) -> Vec<Value> {
    let list: Vec<Value> = match body {
        Value::Array(a) => a.clone(),
        Value::Object(o) => match o.get("rows") {
            Some(Value::Array(a)) => a.clone(),
            _ => vec![body.clone()],
        },
        _ => vec![],
    };
    list.into_iter()
        .filter(Value::is_object)
        .map(|r| {
            let o: Map<String, Value> = r
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(k, _)| *k != "_source")
                .map(|(k, v)| {
                    (
                        k.clone(),
                        if v.is_object() || v.is_array() {
                            json!(v.to_string())
                        } else {
                            v.clone()
                        },
                    )
                })
                .collect();
            Value::Object(o)
        })
        .collect()
}
/// The table's rows as plain values, for the table API.
pub async fn read_rows(db: &PgPool, table: &str, offset: i64, limit: i64) -> Result<Value> {
    let cols = super::tbl::cols(db, table).await?;
    let rows: Vec<uuid::Uuid> = sqlx::query_scalar(
        "select id from rows where table_id::text = $1 order by position offset $2 limit $3",
    )
    .bind(table)
    .bind(offset)
    .bind(limit.min(500))
    .fetch_all(db)
    .await?;
    let cells: Vec<(uuid::Uuid, uuid::Uuid, String, Option<Value>)> = if rows.is_empty() {
        vec![]
    } else {
        sqlx::query_as("select row_id, column_id, status, value from cells where row_id = any($1)")
            .bind(&rows)
            .fetch_all(db)
            .await?
    };
    let mut by: std::collections::HashMap<uuid::Uuid, Map<String, Value>> = Default::default();
    for (row, col, status, v) in cells {
        if status != "done" {
            continue;
        }
        let Some(key) = cols.iter().find(|c| c.id == col).map(|c| c.key.clone()) else {
            continue;
        };
        let v = v.unwrap_or(Value::Null);
        let val = if !v["data"].is_null() {
            v["data"].clone()
        } else {
            v["display"].clone()
        };
        by.entry(row).or_default().insert(key, val);
    }
    let total = super::tbl::row_count(db, table).await?;
    let out: Vec<Value> = rows
        .iter()
        .map(|r| {
            let mut o = Map::new();
            o.insert("id".into(), json!(r.to_string()));
            for (k, v) in by.remove(r).unwrap_or_default() {
                o.insert(k, v);
            }
            Value::Object(o)
        })
        .collect();
    Ok(json!({ "total": total, "offset": offset, "rows": out }))
}

// ---- Skip rows already there ---------------------------------------------------------------------------------------------
pub async fn set_dedupe_key(db: &PgPool, table: &str, key: Option<&str>) -> Result<()> {
    sqlx::query("update tables set brief = case when $2::text is null then brief - 'dedupe_key' else coalesce(brief, '{}'::jsonb) || jsonb_build_object('dedupe_key', $2::text) end where id::text = $1")
        .bind(table).bind(key).execute(db).await?;
    Ok(())
}
fn norm(v: &Value) -> String {
    let x = trim(&s(v)).to_lowercase();
    let x = x
        .strip_prefix("https://")
        .or_else(|| x.strip_prefix("http://"))
        .map_or(x.clone(), str::to_owned);
    let x = x.strip_prefix("www.").map_or(x.clone(), str::to_owned);
    x.trim_end_matches('/').to_string()
}
fn key_like(k: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in trim(k).to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' {
            if gap {
                out.push('_');
                gap = false;
            }
            out.push(c);
        } else {
            gap = true;
        }
    }
    if gap {
        out.push('_');
    }
    out
}
/// Incoming rows whose value in the dedupe column is already there (or repeats within the batch) are dropped.
pub async fn without_duplicates(
    db: &PgPool,
    table: &str,
    key: &str,
    records: Vec<Value>,
) -> Result<Vec<Value>> {
    let have: Vec<Option<String>> = sqlx::query_scalar("select c.value->>'display' from cells c join columns col on col.id = c.column_id where col.table_id::text = $1 and col.key = $2")
        .bind(table).bind(key).fetch_all(db).await?;
    let mut have: std::collections::HashSet<String> = have
        .iter()
        .map(|v| norm(&json!(v)))
        .filter(|v| !v.is_empty())
        .collect();
    let mut out = vec![];
    for r in records {
        let raw = match r.get(key).filter(|v| !v.is_null()) {
            Some(v) => v.clone(),
            None => r
                .as_object()
                .into_iter()
                .flatten()
                .find(|(k, _)| key_like(k) == key)
                .map(|(_, v)| v.clone())
                .unwrap_or(Value::Null),
        };
        let v = norm(&raw);
        if !v.is_empty() && have.contains(&v) {
            continue;
        }
        if !v.is_empty() {
            have.insert(v);
        }
        out.push(r);
    }
    Ok(out)
}

// ---- Scheduled sources ------------------------------------------------------------------------------------------------------
pub const SOURCE_LABEL: &[(&str, &str)] = &[
    ("page", "An exhibitor, sponsor or member list"),
    ("visitors", "Your website visitors"),
    ("search", "Find companies"),
    ("maps", "Google Maps places"),
    ("jobs", "Companies hiring for a role"),
    ("crm", "A CRM list"),
    ("post", "People who engaged with a post"),
    ("heyreach", "A HeyReach list"),
    ("luma", "A Luma event's guests"),
    ("instagram", "Instagram accounts"),
    ("meta_ads", "Meta ads (ads library)"),
    ("google", "Google search results"),
    ("apify", "An Apify scraper"),
    ("tool", "More tools"),
];
pub fn labels() -> Value {
    Value::Object(
        SOURCE_LABEL
            .iter()
            .map(|(k, v)| (k.to_string(), json!(v)))
            .collect(),
    )
}
fn source_json() -> String {
    format!(
        "jsonb_build_object('id', id, 'table_id', table_id, 'kind', kind, 'params', params, 'every', every, 'paused', paused, 'next_at', {}, 'last_at', {}, 'last_note', last_note)",
        ts("next_at"),
        ts("last_at")
    )
}
pub async fn list_sources(db: &PgPool, table: &str) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(&format!(
        "select {} from table_sources where table_id::text = $1 order by created_at",
        source_json()
    ))
    .bind(table)
    .fetch_all(db)
    .await?)
}
fn next_at(every: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    let days = match every {
        "once" => return None,
        "daily" => 1,
        "weekly" => 7,
        _ => 30,
    };
    Some(chrono::Utc::now() + chrono::Duration::days(days))
}
/// The most rows one run of a source can bring: what its provider gives at a time.
fn most_rows(kind: &str) -> f64 {
    match kind {
        "maps" | "jobs" | "search" => 200.,
        "google" => 20.,
        _ => 1000.,
    }
}
/// Keeps the rows asked for; the rest aren't lost: they're new on the next run, and the note says so.
fn keep(fresh: &mut Vec<Value>, limit: usize) -> String {
    let more = fresh.len().saturating_sub(limit);
    fresh.truncate(limit);
    if more > 0 {
        format!(" · {more} more found, run it again to add them")
    } else {
        String::new()
    }
}
pub async fn save_source(db: &PgPool, table: &str, src: &Value) -> Result<Value> {
    let kind = s(&src["kind"]);
    if !SOURCE_LABEL.iter().any(|x| x.0 == kind) {
        return say("Pick a source");
    }
    let p = if src["params"].is_null() {
        json!({})
    } else {
        src["params"].clone()
    };
    let t = |k: &str| trim(&s(&p[k])).to_string();
    let most = most_rows(&kind);
    if kind != "google" && super::tbl::numd(&p["limit"], 25.) > most {
        return say(format!(
            "This source gives up to {most} rows each time. Pick {most} or fewer, and run it again for more"
        ));
    }
    match kind.as_str() {
        "maps" if t("q").is_empty() => return say("Say what to search on Google Maps"),
        "jobs" if t("role").is_empty() => return say("Name the role companies are hiring for"),
        "crm" if !(p["app"] == "hubspot" || p["app"] == "salesforce") => {
            return say("Pick HubSpot or Salesforce");
        }
        "heyreach" if t("list").is_empty() => return say("Pick the HeyReach list"),
        "luma" if t("event").is_empty() => return say("Paste the Luma event link or ID"),
        "instagram" | "google" if t("q").is_empty() => return say("Say what to search for"),
        "meta_ads" if t("q").is_empty() && t("page").is_empty() => {
            return say("Say what to search for, or give a Facebook page");
        }
        "apify" if t("actor").is_empty() => return say("Name the Apify actor (its ID or link)"),
        "tool" => {
            let t =
                crate::toolkit::get(&s(&p["tool"])).map_err(|e| super::Error::Say(e.message))?;
            crate::toolkit::request(
                t,
                p.get("input")
                    .filter(|v| !v.is_null())
                    .unwrap_or(&json!({})),
            )
            .map_err(|e| super::Error::Say(e.message))?;
        }
        "page"
            if !regex::Regex::new(r"(?i)^https?://[^\s]+\.[a-z]{2,}")
                .expect("re")
                .is_match(&t("url")) =>
        {
            return say("Paste the link of the exhibitor, sponsor or member page");
        }
        "post"
            if !regex::Regex::new(
                r"(?i)^https?://(www\.)?(linkedin\.com|x\.com|twitter\.com)/",
            )
            .expect("re")
            .is_match(&t("post")) =>
        {
            return say("Paste a LinkedIn or X post link");
        }
        _ => {}
    }
    if kind == "visitors" && p.get("identify").is_some() {
        let ws: Option<String> =
            sqlx::query_scalar("select workspace_id::text from tables where id::text = $1")
                .bind(table)
                .fetch_optional(db)
                .await?;
        if let Some(ws) = ws {
            sqlx::query("update abm_tags set identify_visitors = $2 where company_id::text = $1")
                .bind(ws)
                .bind(truthy(&p["identify"]))
                .execute(db)
                .await?;
        }
    }
    let every = ["once", "daily", "weekly", "monthly"]
        .into_iter()
        .find(|e| src["every"] == *e)
        .unwrap_or("once");
    let out: Option<Value> = if truthy(&src["id"]) {
        sqlx::query_scalar(&format!("update table_sources set params = $3, every = $4, paused = $5, next_at = coalesce(next_at, $6) where id::text = $1 and table_id::text = $2 returning {}", source_json()))
            .bind(js_string(&src["id"])).bind(table).bind(&p).bind(every).bind(truthy(&src["paused"])).bind(next_at(every)).fetch_optional(db).await?
    } else {
        Some(sqlx::query_scalar(&format!("insert into table_sources (table_id, kind, params, every, next_at) values ($1::uuid,$2,$3,$4,$5) returning {}", source_json()))
            .bind(table).bind(&kind).bind(&p).bind(every).bind(next_at(every)).fetch_one(db).await?)
    };
    out.ok_or_else(|| super::Error::Say("Expected a row, got none".into()))
}
pub async fn delete_source(db: &PgPool, table: &str, id: &str) -> Result<()> {
    sqlx::query("delete from table_sources where id::text = $1 and table_id::text = $2")
        .bind(id)
        .bind(table)
        .execute(db)
        .await?;
    Ok(())
}

async fn fetch_source(db: &PgPool, data: Option<&Providers>, s_: &Value) -> Result<String> {
    let table = s(&s_["table_id"]);
    let (ws, brief): (String, Option<Value>) =
        sqlx::query_as("select workspace_id::text, brief from tables where id::text = $1")
            .bind(&table)
            .fetch_one(db)
            .await?;
    let brief = brief.unwrap_or(Value::Null);
    let dk = brief["dedupe_key"].as_str().map(str::to_owned);
    let p = &s_["params"];
    let kind = s(&s_["kind"]);
    let lim_raw = super::tbl::numd(&p["limit"], 25.);
    let limit = if lim_raw.is_nan() {
        1
    } else {
        lim_raw.clamp(1., most_rows(&kind)) as usize
    };
    let call = |op: &'static str, input: Value, col: String| {
        let ws = ws.clone();
        async move { super::tbl::call(db, data, &ws, op, &input, &col).await }
    };
    match kind.as_str() {
        "heyreach" | "luma" | "apify" => {
            let input = super::ownkeys::actor_input(&s(&p["input"]));
            let id = s(&p[if kind == "heyreach" {
                "list"
            } else if kind == "luma" {
                "event"
            } else {
                "actor"
            }]);
            let items = super::ownkeys::rows_from(
                db,
                &ws,
                &kind,
                &id,
                limit,
                p["account"].as_str().filter(|s| !s.is_empty()),
                &input,
            )
            .await?;
            let key = dk.unwrap_or_else(|| match kind.as_str() {
                "heyreach" => "linkedin_url".into(),
                "luma" => "email".into(),
                _ => items
                    .first()
                    .and_then(Value::as_object)
                    .and_then(|o| {
                        o.keys().find(|k| {
                            regex::Regex::new("(?i)url|email|id")
                                .expect("re")
                                .is_match(k)
                        })
                    })
                    .cloned()
                    .unwrap_or_default(),
            });
            let n = items.len();
            let fresh = without_duplicates(db, &table, &key, items).await?;
            if !fresh.is_empty() {
                gtm_engine::tables::add_rows(db, &table, &fresh, &kind).await?;
            }
            Ok(format!(
                "{} new ({} already here)",
                fresh.len(),
                n - fresh.len()
            ))
        }
        "tool" => {
            let tool = s(&p["tool"]);
            let kind = crate::toolkit::things::kind_of(&tool);
            let mut input = p["input"].as_object().cloned().unwrap_or_default();
            input.insert("__list".into(), json!(true));
            let r = super::tbl::call(
                db,
                data,
                &ws,
                &format!("tool.{tool}"),
                &json!(input),
                &format!("_source:tool:{tool}"),
            )
            .await?;
            if r.kind == "error" {
                return say(r.message.unwrap_or_else(|| "The tool failed".into()));
            }
            let mut items: Vec<Value> = if r.kind == "hit" {
                r.data
                    .and_then(|d| d.as_array().cloned())
                    .unwrap_or_default()
            } else {
                vec![]
            };
            if kind == "engager" {
                let list = items
                    .iter()
                    .filter_map(|x| x.as_object().cloned())
                    .collect::<Vec<_>>();
                items = crate::toolkit::things::fold_engagers(&list)
                    .into_iter()
                    .map(Value::Object)
                    .collect();
            }
            let limit = if p["limit"].is_null() { 100 } else { limit };
            let n = items.len();
            let key = dk
                .as_deref()
                .or_else(|| crate::toolkit::to_table::same_on(kind))
                .unwrap_or("");
            let mut fresh = if key.is_empty() {
                items
            } else {
                without_duplicates(db, &table, key, items).await?
            };
            let here = n - fresh.len();
            let more = keep(&mut fresh, limit);
            if !fresh.is_empty() {
                gtm_engine::tables::add_rows(db, &table, &fresh, "tool").await?;
            }
            Ok(if r.kind == "miss" || n == 0 {
                "Nothing found".into()
            } else {
                format!("{} new ({here} already here){more}", fresh.len())
            })
        }
        "page" => {
            let mut items: Vec<Value> = vec![];
            let mut url = Some(trim(&s(&p["url"])).to_string());
            let pages = super::tbl::numd(&p["pages"], 3.);
            let pages = if pages.is_nan() {
                1
            } else {
                pages.clamp(1., 10.) as usize
            };
            let label = if truthy(&p["label"]) {
                s(&p["label"])
            } else {
                url::Url::parse(&s(&p["url"]))
                    .ok()
                    .and_then(|u| u.host_str().map(str::to_owned))
                    .unwrap_or_default()
            };
            for _ in 0..pages {
                let Some(u) = url.take() else { break };
                let r = call("web.list", json!({ "url": u }), "_source:page".into()).await?;
                if r.kind != "hit" {
                    break;
                }
                let d = r.data.unwrap_or(Value::Null);
                for x in d["items"].as_array().into_iter().flatten() {
                    if truthy(&x["company"]) {
                        let mut o = json!({ "company": x["company"], "domain": if x["domain"].is_null() { json!("") } else { x["domain"].clone() }, "listed_in": label });
                        for k in ["city", "country", "profile_url"] {
                            if truthy(&x[k]) {
                                o[k] = x[k].clone();
                            }
                        }
                        items.push(o);
                    }
                }
                url = d["next"]
                    .as_str()
                    .filter(|n| !n.is_empty())
                    .map(str::to_owned);
            }
            let n = items.len();
            let mut fresh =
                without_duplicates(db, &table, dk.as_deref().unwrap_or("company"), items).await?;
            let here = n - fresh.len();
            let more = keep(&mut fresh, limit);
            if !fresh.is_empty() {
                gtm_engine::tables::add_rows(db, &table, &fresh, "page").await?;
            }
            Ok(format!("{} new ({here} already here){more}", fresh.len()))
        }
        "visitors" => {
            let days = super::tbl::numd(&p["days"], 30.);
            let days = if days.is_nan() {
                1
            } else {
                days.clamp(1., 90.) as i32
            };
            #[allow(clippy::type_complexity)]
        let rows: Vec<(Option<String>, Option<String>, i64, i64, chrono::DateTime<chrono::Utc>, Option<String>)> = sqlx::query_as("select coalesce(e.visitor_domain, e.account_id) as who, max(e.visitor_name), count(*), count(distinct e.path), max(e.at), string_agg(distinct e.path, ', ') from abm_tag_events e where e.company_id::text = $1 and e.at > now() - make_interval(days => $2) and (e.visitor_domain is not null or e.account_id is not null) group by 1 order by 5 desc limit $3")
                .bind(&ws).bind(days).bind(limit as i64).fetch_all(db).await?;
            let items: Vec<Value> = rows.iter().map(|(who, name, visits, pages, last, paths)| {
                let who = who.clone().unwrap_or_default();
                json!({ "company": name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| who.clone()), "domain": if who.contains('.') { who.clone() } else { String::new() },
                    "visits": visits, "pages_seen": pages, "last_visit": last.format("%Y-%m-%d").to_string(), "pages": cut(paths.as_deref().unwrap_or(""), 300) })
            }).collect();
            let n = items.len();
            let fresh =
                without_duplicates(db, &table, dk.as_deref().unwrap_or("domain"), items).await?;
            if !fresh.is_empty() {
                gtm_engine::tables::add_rows(db, &table, &fresh, "visitors").await?;
            }
            Ok(if rows.is_empty() {
                "No companies seen yet: put your website tag on (ABM › Setup) and turn on company look-up".into()
            } else {
                format!("{} new ({} already here)", fresh.len(), n - fresh.len())
            })
        }
        "search" => {
            let mut input = if p["filters"].is_object() {
                p["filters"].clone()
            } else {
                json!({})
            };
            // The search gives 100 at a time, and leaves out of each page what doesn't fit: a short page isn't the last.
            let mut items: Vec<Value> = vec![];
            let mut got = std::collections::HashSet::new();
            input["limit"] = json!(limit.min(100));
            for page in 0..limit.div_ceil(100) {
                if page > 0 {
                    input["offset"] = json!(page * 100);
                }
                let r = call("company.search", input.clone(), "_source:search".into()).await?;
                if r.kind == "error" && items.is_empty() {
                    return say(r.message.unwrap_or_else(|| "Search failed".into()));
                }
                let found = r
                    .data
                    .filter(|_| r.kind == "hit")
                    .and_then(|d| d.as_array().cloned())
                    .unwrap_or_default();
                if found.is_empty() {
                    break;
                }
                items.extend(
                    found
                        .into_iter()
                        .filter(|i| got.insert(s(&i["domain"]).to_lowercase())),
                );
            }
            items.truncate(limit);
            let existing: Vec<Option<String>> = sqlx::query_scalar("select c.value->>'display' from cells c join columns col on col.id = c.column_id where col.table_id::text = $1 and col.key = 'domain'").bind(&table).fetch_all(db).await?;
            let fresh: Vec<Value> = items.iter().filter(|i| i["domain"].as_str().is_some_and(|d| !existing.iter().any(|e| e.as_deref() == Some(d))))
                .map(|i| json!({ "company": i["company"], "domain": i["domain"], "employees": i["employees"], "country": i["country"], "_source": i })).collect();
            gtm_engine::tables::add_rows(db, &table, &fresh, "search").await?;
            Ok(format!(
                "{} new companies ({} already here)",
                fresh.len(),
                items.len() - fresh.len()
            ))
        }
        _ => {
            let op = match kind.as_str() {
                "maps" => "maps.search",
                "jobs" => "companies.hiring",
                "post" => "social.engagers",
                "instagram" => "instagram.search",
                "meta_ads" => "meta_ads.search",
                "google" => "web.search",
                _ => "crm.list",
            };
            let opt = |k: &str| {
                if truthy(&p[k]) {
                    p[k].clone()
                } else {
                    Value::Null
                }
            };
            let mut input = match kind.as_str() {
                "maps" => {
                    json!({ "q": p["q"], "country": if p["country"].is_null() { json!("us") } else { p["country"].clone() }, "limit": limit })
                }
                "jobs" => json!({ "role": p["role"], "limit": limit }),
                "post" => {
                    json!({ "platform": if s(&p["post"]).to_lowercase().contains("linkedin.com") { "linkedin" } else { "x" }, "post": trim(&s(&p["post"])) })
                }
                "instagram" => {
                    json!({ "q": trim(&s(&p["q"])), "place": opt("place"), "language": opt("language") })
                }
                "meta_ads" => {
                    let qq = trim(&s(&p["q"])).to_string();
                    let pg = trim(&s(&p["page"])).to_string();
                    let c = s(&p["country"]).to_uppercase();
                    json!({ "q": if qq.is_empty() { Value::Null } else { json!(qq) }, "page": if pg.is_empty() { Value::Null } else { json!(pg) }, "country": if c.is_empty() { Value::Null } else { json!(c) },
                        "status": opt("status"), "start": opt("start"), "end": opt("end"), "sort": opt("sort"), "per": opt("per"), "limit": limit })
                }
                "google" => {
                    json!({ "q": trim(&s(&p["q"])), "limit": limit.min(20), "country": if truthy(&p["country"]) { p["country"].clone() } else { json!("us") } })
                }
                _ => {
                    json!({ "app": p["app"], "list": if p["list"].is_null() { json!("") } else { p["list"].clone() }, "limit": limit })
                }
            };
            if let Some(o) = input.as_object_mut() {
                o.retain(|_, v| !v.is_null());
            }
            let r = call(op, input, format!("_source:{kind}")).await?;
            if r.kind == "error" {
                return say(r.message.unwrap_or_else(|| "The source failed".into()));
            }
            let items: Vec<Value> = if r.kind == "hit" {
                r.data
                    .and_then(|d| d.as_array().cloned())
                    .unwrap_or_default()
            } else {
                vec![]
            };
            let key = dk.unwrap_or_else(|| match kind.as_str() {
                "crm" => "email".into(),
                "post" | "instagram" => "profile_url".into(),
                "meta_ads" => {
                    if p["per"] == "ad" {
                        "ad_url".into()
                    } else {
                        "advertiser".into()
                    }
                }
                "google" => "url".into(),
                _ => "domain".into(),
            });
            let n = items.len();
            let mut fresh = without_duplicates(db, &table, &key, items).await?;
            let here = n - fresh.len();
            let mut more = keep(&mut fresh, limit);
            if kind == "google" && lim_raw > most_rows("google") {
                more += " · Google gives up to 20 results a search";
            }
            if !fresh.is_empty() {
                gtm_engine::tables::add_rows(db, &table, &fresh, &kind).await?;
            }
            Ok(format!("{} new ({here} already here){more}", fresh.len()))
        }
    }
}

/// Run one source now: fetch, skip what's already there, add the rest.
pub async fn run_source(db: &PgPool, data: Option<&Providers>, id: &str) -> Result<Value> {
    let src: Option<Value> = sqlx::query_scalar(&format!(
        "select {} from table_sources where id::text = $1",
        source_json()
    ))
    .bind(id)
    .fetch_optional(db)
    .await?;
    let Some(src) = src else {
        return say("Unknown source");
    };
    let note = match fetch_source(db, data, &src).await {
        Ok(n) => n,
        Err(e) => format!("Failed: {}", cut(&e.to_string(), 160)),
    };
    let every = s(&src["every"]);
    let next: Option<chrono::DateTime<chrono::Utc>> = if truthy(&src["paused"]) {
        src["next_at"]
            .as_str()
            .and_then(|x| chrono::DateTime::parse_from_rfc3339(x).ok())
            .map(|d| d.with_timezone(&chrono::Utc))
    } else {
        next_at(&every)
    };
    sqlx::query("update table_sources set last_at = now(), last_note = $2, next_at = $3 where id::text = $1").bind(id).bind(&note).bind(next).execute(db).await?;
    Ok(json!({ "note": note }))
}

/// Worker tick: run every source that's due.
pub async fn tick_sources(
    db: &PgPool,
    data: Option<&Providers>,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<usize> {
    let due: Vec<String> = sqlx::query_scalar("select id::text from table_sources where not paused and next_at is not null and next_at <= $1 order by next_at limit 50").bind(now).fetch_all(db).await?;
    for d in &due {
        if let Err(e) = run_source(db, data, d).await {
            eprintln!("table source {e}");
        }
    }
    Ok(due.len())
}

// ---- Ad audiences ---------------------------------------------------------------------------------------------------------
pub async fn audience_csv(db: &PgPool, ws: &str, platform: &str, audience: &str) -> Result<String> {
    let rows: Vec<String> = sqlx::query_scalar("select email from ad_audience_members where workspace_id::text = $1 and platform = $2 and audience = $3 order by added_at")
        .bind(ws).bind(platform).bind(audience).fetch_all(db).await?;
    let mut out = vec!["email".to_string()];
    out.extend(rows);
    Ok(out.join("\n"))
}
pub async fn list_audiences(db: &PgPool, ws: &str) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(&format!("select jsonb_build_object('platform', platform, 'audience', audience, 'people', people, 'last', {}) from (select platform, audience, count(*)::int as people, max(added_at) as last from ad_audience_members where workspace_id::text = $1 group by 1, 2 order by 4 desc) x", ts("last")))
        .bind(ws).fetch_all(db).await?)
}

#[cfg(test)]
mod row_limit_tests {
    use super::*;
    #[test]
    fn keeps_what_was_asked_and_says_what_is_left() {
        let mut v: Vec<Value> = (0..30).map(|i| json!({ "n": i })).collect();
        assert_eq!(
            keep(&mut v, 25),
            " · 5 more found, run it again to add them"
        );
        assert_eq!(v.len(), 25);
        assert_eq!(keep(&mut v, 25), "");
    }
}
