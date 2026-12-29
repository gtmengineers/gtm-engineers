//! The company's own set-up (the app's `pipeline/views/frame-company.ts`): Settings › Company, Competitors,
//! Connections, Keys, Team, the plan board, added agents, the recipe, each agent's saved set-up parts and the Library
//! index, from its records (area "frame") and the team tables. Version = the company's "frame" area version.
use super::records::{Rec, area_records, area_version, list, of, one};
use super::{R, ViewQuery, page, same};
use serde_json::{Map, Value, json};
use sqlx::{PgPool, Postgres, Row, Transaction};
use std::sync::LazyLock;

pub const DEMO_COMPANY_ID: &str = "00000000-0000-4000-8000-00000000fe00";

/// A recorded stand-in (made-up people, emails, replies, rankings, AI text) may answer for this company: only the demo
/// company, and only while the app isn't live. Every other case does the real work or says what to set up.
pub fn stand_in_ok(company: &str, live: bool) -> bool {
    company == DEMO_COMPANY_ID && !live
}

/// A saved Connections row with what its Composio account really is: active is on; expired, failed or inactive is
/// failing; revoked is off. A tool with no account there keeps its saved row.
pub fn with_real_status(mut row: Value, real: &[(String, String)]) -> Value {
    let id = row["id"].as_str().unwrap_or("");
    let key = match id {
        "gsc" => "search-console",
        other => other,
    };
    let Some((_, st)) = real.iter().find(|(k, _)| k == key) else {
        return row;
    };
    let (state, sync) = match st.as_str() {
        "active" => ("on", Some("Signed in")),
        "initiated" => ("off", Some("Sign-in not finished · connect again")),
        "revoked" => ("off", Some("Disconnected")),
        _ => ("failing", Some("Sign-in expired · connect again")),
    };
    if row["state"] != state {
        row["state"] = json!(state);
        if let Some(s) = sync {
            row["sync"] = json!(s);
        }
    }
    row
}

/// Not in Connections on the Mac app: the AI has its own page, and our Slack alerts need a public address (Slack can
/// still be signed in to from All tools, for the agents to use).
pub fn hidden(id: &str) -> bool {
    std::env::var("GTM_DESKTOP").as_deref() == Ok("1") && ["claude", "slack"].contains(&id)
}

/// The tools a company can connect (the product's list), each off until the company connects it.
pub static TOOL_CATALOG: LazyLock<Vec<Value>> = LazyLock::new(|| {
    let all: Vec<Value> =
        serde_json::from_str(include_str!("connections.json")).expect("connections.json");
    all.iter()
        .map(|c| {
            let mut m = Map::new();
            for k in ["id", "tool", "domain"] {
                m.insert(k.into(), c[k].clone());
            }
            m.insert("state".into(), json!("off"));
            m.insert("used".into(), c["used"].clone());
            if let Some(h) = c
                .get("how")
                .filter(|h| !h.is_null() && h.as_str() != Some(""))
            {
                m.insert("how".into(), h.clone());
            }
            Value::Object(m)
        })
        .collect()
});

type Recs = Vec<(String, Vec<Rec>)>;

/// The open "frame" read: the transaction behind the company wall, the area's records and version.
struct Frame<'a> {
    c: Transaction<'a, Postgres>,
    m: Recs,
    version: i64,
    updated: String,
}
/// Inside the company wall, the "frame" version first: an unchanged screen gets "same" (the `Err`).
async fn open<'a>(
    db: &'a PgPool,
    company: &str,
    since: Option<i64>,
) -> R<Result<Frame<'a>, Value>> {
    let mut c = crate::wh::store::wall(db, company).await?;
    let (version, updated) = area_version(&mut c, "frame").await?;
    if since == Some(version) {
        return Ok(Err(same(version)));
    }
    let m = area_records(&mut c, "frame").await?;
    Ok(Ok(Frame {
        c,
        m,
        version,
        updated,
    }))
}
/// The app's `withFrame`: `$body` reads the records (`$m`) and the wall (`$c`), and builds the answer with `$page`.
macro_rules! with_frame {
    ($db:expr, $co:expr, $since:expr, |$m:ident, $c:ident, $page:ident| $body:block) => {
        async {
            let mut f = match open($db, $co, $since).await? {
                Ok(f) => f,
                Err(same) => return Ok::<Value, super::Error>(same),
            };
            let out: R<Value> = {
                let (ver, upd) = (f.version, f.updated.clone());
                let $page = |summary: Value, rows: Vec<Value>| page(ver, summary, rows, &upd);
                #[allow(unused_variables)]
                let $m = &f.m;
                #[allow(unused_variables)]
                let $c = &mut f.c;
                async { $body }.await
            };
            let out = out?;
            f.c.commit().await?;
            Ok(out)
        }
        .await
    };
}

/// `a ?? b` for a JSON field: missing or null falls back.
fn or<'a>(v: &'a Value, fallback: &'a Value) -> &'a Value {
    if v.is_null() { fallback } else { v }
}
fn frame(k: &str) -> String {
    format!("frame.{k}")
}

/// A company with its own ABM (the app's `ownAbm`): not the demo company, and either an ABM document of its own, an
/// id that isn't a uuid, or no demo ABM accounts in its records.
pub async fn own_abm(db: &PgPool, company: &str) -> R<bool> {
    if company == DEMO_COMPANY_ID {
        return Ok(false);
    }
    let has: Option<i32> = sqlx::query_scalar("select 1 from abm_flow where company_id::text = $1")
        .bind(company)
        .fetch_optional(db)
        .await?;
    if has.is_some() {
        return Ok(true);
    }
    if !(company.len() == 36 && company.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')) {
        return Ok(true);
    }
    let demo: Option<i32> = sqlx::query_scalar(
        "select 1 from wh.records where company_id = $1::uuid and kind = 'abm.ACCOUNTS' limit 1",
    )
    .bind(company)
    .fetch_optional(db)
    .await?;
    Ok(demo.is_none())
}

pub async fn view(
    db: &PgPool,
    comp: &crate::competitors::Comp,
    id: &str,
    company: &str,
    q: &ViewQuery,
) -> Option<R<Value>> {
    let co = company.to_owned();
    Some(match id {
        "frame.company" => {
            // Plain reads first: one connection at a time (holding the wall's while asking for another starved the pool).
            let w = sqlx::query("select name, domain from workspaces where id = $1::uuid")
                .bind(&co)
                .fetch_optional(db)
                .await;
            let w = match w {
                Ok(w) => w,
                Err(e) => return Some(Err(e.into())),
            };
            let (wname, wdomain): (String, Option<String>) = w
                .map(|r| (r.get("name"), r.get("domain")))
                .unwrap_or_default();
            // "Write in": the language the agents write the company's content in.
            let write_in = match super::write_in::view(db, &co).await {
                Ok(v) => v,
                Err(e) => return Some(Err(e)),
            };
            with_frame!(db, company, q.since, |m, _c, page| {
                let saved = one(m, &frame("COMPANY")).unwrap_or(Value::Null);
                let name = saved["name"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .unwrap_or(wname);
                let site = or(&saved["site"], &json!(wdomain.unwrap_or_default())).clone();
                let mut company = json!({ "name": name, "site": site, "pitch": or(&saved["pitch"], &json!("")), "market": or(&saved["market"], &json!("")) });
                // What the first run's site read confirmed, so screens prefill instead of asking again.
                for (k, empty) in [
                    ("buyers", json!([])),
                    ("proof", json!([])),
                    ("tone", json!("")),
                    ("topics", json!([])),
                    ("keywords", json!([])),
                    ("sources", json!({})),
                    ("edited", json!([])),
                ] {
                    company[k] = or(&saved[k], &empty).clone();
                }
                // "Who you sell to": the person's words, else the buyer groups the site read found (never left empty
                // when the read knows them).
                let own = saved["audience"].as_str().map(str::trim).unwrap_or("");
                company["audience"] = json!(if own.is_empty() {
                    company["buyers"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(super::profile::describe)
                        .filter(|x| !x.is_empty())
                        .collect::<Vec<_>>()
                        .join("; ")
                } else {
                    own.to_owned()
                });
                let mut brand = json!({ "colours": [], "heading": "", "body": "", "voice": "", "look": "", "products": [] });
                if let (Some(b), Some(saved)) = (
                    brand.as_object_mut(),
                    one(m, &frame("BRAND")).and_then(|v| v.as_object().cloned()),
                ) {
                    for (k, v) in saved {
                        b.insert(k, v);
                    }
                }
                Ok(page(
                    json!({ "company": company, "brand": brand, "styles": list(m, &frame("STYLES")), "icps": list(m, &frame("ICPS")), "products": list(m, &frame("PRODUCTS")), "writeIn": write_in }),
                    list(m, &frame("FACTS")),
                ))
            })
        }
        "frame.competitors" => {
            let doc: Option<Value> = sqlx::query_scalar(
                "select doc from company_state where company_id = $1 and key = 'search'",
            )
            .bind(&co)
            .fetch_optional(db)
            .await
            .ok()
            .flatten();
            with_frame!(db, company, q.since, |m, c, page| {
                let saved = list(m, &frame("COMPETITORS"));
                let watched: Vec<(String, String)> =
                    sqlx::query("select domain, name from wh_mart.competitors order by name")
                        .fetch_all(&mut **c)
                        .await?
                        .iter()
                        .map(|r| (r.get("domain"), r.get("name")))
                        .collect();
                let list_of = doc
                    .as_ref()
                    .and_then(|d| d["competitors"].as_array())
                    .cloned()
                    .unwrap_or_default();
                let norm = |d: &str| {
                    let d = d
                        .strip_prefix("https://")
                        .or_else(|| d.strip_prefix("http://"))
                        .unwrap_or(d);
                    let d = d.strip_prefix("www.").unwrap_or(d);
                    d.split('/').next().unwrap_or("").to_lowercase()
                };
                let tracked: Vec<String> = list_of
                    .iter()
                    .filter(|x| {
                        x["domain"].as_str().is_some_and(|d| !d.is_empty())
                            && x["on"] != json!(false)
                    })
                    .map(|x| {
                        norm(&match &x["domain"] {
                            Value::String(s) => s.clone(),
                            v => v.to_string(),
                        })
                    })
                    .collect();
                let mut rows: Vec<Value> = if list_of.is_empty() {
                    saved
                } else {
                    saved
                        .into_iter()
                        .filter(|x| {
                            x["domain"]
                                .as_str()
                                .is_some_and(|d| tracked.iter().any(|t| t == d))
                        })
                        .collect()
                };
                for domain in &tracked {
                    let name = watched
                        .iter()
                        .find(|(d, _)| d == domain)
                        .map(|(_, n)| n.clone())
                        .filter(|n| !n.is_empty())
                        .unwrap_or_else(|| {
                            let first = domain.split('.').next().unwrap_or("");
                            let mut ch = first.chars();
                            ch.next()
                                .map(|f| f.to_uppercase().collect::<String>() + ch.as_str())
                                .unwrap_or_default()
                        });
                    if !rows.iter().any(|s| s["domain"].as_str() == Some(domain)) {
                        rows.push(json!({ "slug": domain.split('.').next().unwrap_or(""), "name": name, "domain": domain, "shared": 0, "beats": 0, "ai": "" }));
                    }
                }
                Ok(page(json!({ "total": rows.len() }), rows))
            })
        }
        "frame.connections" => {
            // What the tools themselves say (Composio accounts, kept fresh by webhooks and the backup check) wins over
            // the badge we saved at the last click.
            let real: Vec<(String, String)> = sqlx::query_as(
                "select tool_key, status from connections where company_id::text = $1 and provider = 'composio'",
            )
            .bind(&co)
            .fetch_all(db)
            .await
            .unwrap_or_default();
            with_frame!(db, company, q.since, |m, _c, page| {
                let saved: Vec<Value> = list(m, &frame("CONNECTIONS"))
                    .into_iter()
                    .map(|r| with_real_status(r, &real))
                    .collect();
                let rows: Vec<Value> = saved
                    .iter()
                    .cloned()
                    .chain(
                        TOOL_CATALOG
                            .iter()
                            .filter(|t| !saved.iter().any(|s| s["id"] == t["id"]))
                            .cloned(),
                    )
                    .filter(|r| !r["id"].as_str().is_some_and(hidden))
                    .collect();
                let n = |st: &str| rows.iter().filter(|r| r["state"] == json!(st)).count();
                Ok(page(
                    json!({ "total": rows.len(), "on": n("on"), "failing": n("failing") }),
                    rows.clone(),
                ))
            })
        }
        "frame.keys" | "frame.board" | "frame.customAgents" => {
            let kind = match id {
                "frame.keys" => "KEYS",
                "frame.board" => "BOARD",
                _ => "CUSTOM_AGENTS",
            };
            with_frame!(db, company, q.since, |m, _c, page| {
                let rows = list(m, &frame(kind));
                Ok(page(json!({ "total": rows.len() }), rows))
            })
        }
        "frame.recipe" => {
            with_frame!(db, company, q.since, |m, _c, page| {
                let name = one(m, &frame("RECIPE_NAME"))
                    .filter(|v| !v.is_null())
                    .unwrap_or(json!(""));
                Ok(page(json!({ "name": name }), list(m, &frame("RECIPE"))))
            })
        }
        "frame.team" => {
            let people = sqlx::query(
                    "select u.id::text as id, u.name, u.email, mb.role, exists (select 1 from sessions s where s.user_id = u.id) as seen
                       from memberships mb join users u on u.id = mb.user_id where mb.scope = 'company' and mb.scope_id = $1::uuid order by (mb.role = 'owner') desc, u.email",
                )
                .bind(&co)
                .fetch_all(db)
                .await;
            let people = match people {
                Ok(p) => p,
                Err(e) => return Some(Err(e.into())),
            };
            with_frame!(db, company, q.since, |m, _c, page| {
                let rows: Vec<Value> = people
                    .iter()
                    .map(|p| {
                        let (name, email, role, seen): (String, String, String, bool) = (p.get("name"), p.get("email"), p.get("role"), p.get("seen"));
                        let mut r = json!({
                            "id": p.get::<String, _>("id"),
                            "name": if name.is_empty() { email.split('@').next().unwrap_or("").to_owned() } else { name },
                            "email": email,
                            "role": match role.as_str() { "owner" => "Owner", "viewer" => "Viewer", _ => "Member" },
                            "access": if role == "viewer" { "Looks only" } else { "All agents" },
                        });
                        if !seen {
                            r["state"] = json!("invited");
                        }
                        r
                    })
                    .collect();
                let invited = rows
                    .iter()
                    .filter(|r| r["state"] == json!("invited"))
                    .count();
                Ok(page(
                    json!({ "total": rows.len(), "invited": invited, "budgets": list(m, &frame("BUDGETS")) }),
                    rows,
                ))
            })
        }
        "frame.setup" => {
            let agent = q.param("agent").unwrap_or("").to_owned();
            let part = q.param("part").unwrap_or("").to_owned();
            let a = super::profile::load_a(db, &co).await;
            with_frame!(db, company, q.since, |m, _c, page| {
                let v = of(m, &format!("setup.{agent}.{part}"))
                    .iter()
                    .find(|r| r.key == "=")
                    .and_then(|r| r.doc.get("value").cloned());
                // Nothing saved for this agent: the company profile's facts, read live (only an override is saved).
                let (v, from) = match v {
                    Some(v) => (Some(v), "agent"),
                    None => (
                        super::profile::profile_default(&a, &format!("{agent}.{part}")),
                        "profile",
                    ),
                };
                let saved = v.is_some();
                Ok(page(
                    json!({ "agent": agent, "part": part, "value": v.unwrap_or(Value::Null), "saved": saved, "from": from }),
                    vec![],
                ))
            })
        }
        "frame.library" => library(db, comp, &co, q).await,
        _ => return None,
    })
}

/// An agent's name as the Library's "Made by" says it.
fn agent_name(agent: &str) -> &'static str {
    match agent {
        "search" => "Search & AI answers",
        "abm" => "ABM",
        "outbound" => "Outbound",
        "linkedin" => "LinkedIn",
        "newsletter" => "Newsletter",
        "creatives" => "Creatives",
        "pr" => "PR & Media",
        "ads" => "Ads",
        _ => "Chief of staff",
    }
}
/// "Dec 25" from an RFC 3339 time (empty when there's none).
fn short_day(at: Option<&str>) -> String {
    at.and_then(|a| chrono::DateTime::parse_from_rfc3339(a).ok())
        .map(|d| d.format("%b %-d").to_string())
        .unwrap_or_default()
}

/// Who made a list, from where it came (the app's `madeBy`).
fn made_by(from: Option<&str>) -> &'static str {
    let f = from.unwrap_or("").to_lowercase();
    if f.contains("linkedin") || f.contains("post") || f.contains("engag") {
        "LinkedIn"
    } else if f.contains("abm") {
        "ABM"
    } else {
        "Outbound"
    }
}

async fn library(
    db: &PgPool,
    comp: &crate::competitors::Comp,
    co: &str,
    q: &ViewQuery,
) -> R<Value> {
    // A company's own ABM changes outside the frame's records: its version is part of the answer's.
    let flow: Option<Option<(Value, i64)>> = if own_abm(db, co).await? {
        let (doc, version) = crate::abm_flow::store::load(db, co)
            .await
            .map_err(|e| super::Error::Other(e.to_string()))?;
        Some((version != 0).then_some((doc, version)))
    } else {
        None
    };
    // The Library also lists what's kept outside the frame's records (the one competitor list, chat drafts, LinkedIn
    // posts and newsletter issues in the company's `gtm` document, accounts a chat added): the answer is always built
    // whole and its version covers all of it (M7 and the Library's 5-second test).
    let since = None;
    let comp_list = super::search::competitor_list(db, co).await;
    let drafts: Vec<Value> = super::records::of_kind(db, co, "frame.DRAFT")
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|r| r.doc["value"].clone())
        .filter(Value::is_object)
        .collect();
    let gtm: Value = sqlx::query_scalar(
        "select doc from company_state where company_id::text = $1 and key = 'gtm'",
    )
    .bind(co)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .unwrap_or(Value::Null);
    let posts_waiting = gtm["social"]["posts"]
        .as_array()
        .map_or(0, |a| a.iter().filter(|p| p["state"] != "skipped").count());
    let issues = gtm["newsletter"]["issues"].as_array().map_or(0, Vec::len);
    let table_accounts: Vec<String> = sqlx::query_scalar(
        "select lower(domain) from abm_accounts where company_id::text = $1 and domain is not null and excluded is distinct from 'removed'",
    )
    .bind(co)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    // Plain reads first: one connection at a time (holding the wall's while asking for another starved the pool).
    let pages: i64 =
        sqlx::query_scalar("select count(*)::int8 from abm_lp_pages where company_id::text = $1")
            .bind(co)
            .fetch_one(db)
            .await
            .unwrap_or(0);
    let schedules: i64 = sqlx::query_scalar("select (select count(*) from agent_schedules where company_id::text = $1) + (select count(*) from agent_triggers where company_id::text = $1)")
        .bind(co)
        .fetch_one(db)
        .await
        .unwrap_or(0);
    let watching: Option<i32> =
        sqlx::query_scalar("select 1 from wh.competitors where company_id::text = $1 limit 1")
            .bind(co)
            .fetch_optional(db)
            .await?;
    let comp_pages = if watching.is_some() {
        crate::competitors::landing::landing_view(comp, co)
            .await
            .ok()
            .and_then(|v| v["pages"].as_array().map(Vec::len))
            .unwrap_or(0)
    } else {
        0
    };

    let flow2 = flow.clone();
    let r = with_frame!(db, co, since, |m, c, page| {
        let counts: Vec<(String, i64)> =
            sqlx::query("select kind, count(*)::int8 as n from wh_mart.records group by kind")
                .fetch_all(&mut **c)
                .await?
                .iter()
                .map(|r| (r.get("kind"), r.get("n")))
                .collect();
        let n = |k: &str| {
            counts
                .iter()
                .find(|(x, _)| x == k)
                .map(|x| x.1)
                .unwrap_or(0)
        };
        let lists = sqlx::query(
            "select key, doc from wh_mart.records where kind = 'outbound.LISTS' order by sort",
        )
        .fetch_all(&mut **c)
        .await?;
        let today = "Today";
        let mut rows: Vec<Value> = vec![];
        for l in &lists {
            let key: String = l.get("key");
            let doc: Value = l.get("doc");
            let v = &doc["value"];
            let count = match &v["rows"] {
                Value::Array(a) => a.len() as f64,
                x => js_number(or(x, or(&v["count"], &json!(0)))),
            };
            rows.push(json!({
                "id": format!("ob-list-{key}"), "kind": "Lists", "name": or(&v["name"], &json!("List")), "by": made_by(v["from"].as_str()),
                "rows": num(count), "updated": today, "list": "outbound.list", "params": { "id": or(&v["id"], &json!(key)) },
            }));
        }
        // Chat drafts first: what people look for ("where's the post it wrote?").
        for d in &drafts {
            let id = d["id"].as_str().unwrap_or("");
            let agent = super::chief::draft_place(d);
            rows.push(json!({ "id": format!("draft-{id}"), "kind": "Drafts", "name": or(&d["title"], &json!("Draft")), "by": agent_name(agent), "rows": 1, "updated": short_day(d["at"].as_str()), "open": format!("draft:{id}") }));
        }
        if posts_waiting > 0 {
            rows.push(json!({ "id": "li-drafts", "kind": "Drafts", "name": "LinkedIn posts", "by": "LinkedIn", "rows": posts_waiting, "updated": today, "open": "/agent/linkedin?view=posts" }));
        }
        if issues > 0 {
            rows.push(json!({ "id": "nl-issues", "kind": "Drafts", "name": "Newsletter issues", "by": "Newsletter", "rows": issues, "updated": today, "open": "/agent/newsletter?view=issues" }));
        }
        match &flow2 {
            Some(f) => {
                // The plan's accounts and any a chat added that the plan hasn't picked up yet, once each.
                let mut domains: Vec<String> = f
                    .as_ref()
                    .and_then(|(d, _)| d["accounts"].as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x["domain"].as_str().map(str::to_lowercase))
                            .collect()
                    })
                    .unwrap_or_default();
                for d in &table_accounts {
                    if !domains.contains(d) {
                        domains.push(d.clone());
                    }
                }
                let accounts = domains.len();
                let people: usize = f
                    .as_ref()
                    .and_then(|(d, _)| d["accounts"].as_array())
                    .map(|a| {
                        a.iter()
                            .map(|x| x["people"].as_array().map_or(0, Vec::len))
                            .sum()
                    })
                    .unwrap_or(0);
                if accounts > 0 {
                    rows.push(json!({ "id": "abm-accounts", "kind": "Accounts", "name": "All target accounts", "by": "ABM", "rows": accounts, "updated": today, "list": "abm.list.accounts", "open": "/agent/abm?open=accounts" }));
                }
                if people > 0 {
                    rows.push(json!({ "id": "abm-people", "kind": "People", "name": "Every buying group", "by": "ABM", "rows": people, "updated": today, "list": "abm.list.people", "open": "/agent/abm?open=people" }));
                }
            }
            None => {
                let accounts = (n("abm.ACCOUNTS") as usize).max(table_accounts.len());
                if accounts > 0 {
                    rows.push(json!({ "id": "acc-all", "kind": "Accounts", "name": "All target accounts", "by": "ABM", "rows": accounts, "updated": today, "list": "abm.list.accounts" }));
                }
                if n("abm.PEOPLE") > 0 {
                    rows.push(json!({ "id": "ppl-all", "kind": "People", "name": "Every buying group", "by": "ABM", "rows": n("abm.PEOPLE"), "updated": today, "list": "abm.list.people" }));
                }
            }
        }
        // The one competitor list (the same one Settings › Competitors and Search show).
        for x in &comp_list {
            let (d, name) = (
                x["domain"].as_str().unwrap_or(""),
                x["name"].as_str().unwrap_or(""),
            );
            rows.push(json!({ "id": format!("comp-{d}"), "kind": "Competitors", "name": format!("{name} · {d}"), "by": "Search & AI answers", "rows": 1, "updated": if x["on"] == json!(false) { "Paused" } else { "Watched" }, "open": format!("thing:{d}") }));
        }
        // Landing pages only once there is one (an empty row was the Library's "1 saved thing").
        if pages > 0 {
            rows.push(json!({ "id": "landing", "kind": "Pages", "name": "Landing pages", "by": "Landing pages", "rows": pages, "updated": today, "open": "landing" }));
        }
        if watching.is_some() {
            rows.push(json!({ "id": "comp-pages", "kind": "Pages", "name": "Competitors' landing pages", "by": "Search & AI answers", "rows": comp_pages, "updated": today }));
        }
        if n("linkedin.WEEK") > 0 {
            rows.push(json!({ "id": "li-posts", "kind": "Posts", "name": "LinkedIn posts", "by": "LinkedIn", "rows": n("linkedin.WEEK"), "updated": today, "list": "linkedin.libraryPosts" }));
        }
        let mut by_kind = Map::new();
        for r in &rows {
            let k = r["kind"].as_str().unwrap_or("").to_owned();
            let c = by_kind.get(&k).and_then(Value::as_i64).unwrap_or(0);
            by_kind.insert(k, json!(c + 1));
        }
        // A count that isn't a number (NaN, written as null) makes the total NaN too, as in the app.
        let total: f64 = rows
            .iter()
            .map(|r| r["rows"].as_f64().unwrap_or(f64::NAN))
            .sum();
        let competitors: Vec<Value> = comp_list
            .iter()
            .map(|x| json!({ "name": x["name"], "domain": x["domain"] }))
            .collect();
        Ok(page(
            json!({ "items": rows.len(), "kinds": by_kind.len(), "rows": num(total), "schedules": schedules, "byKind": by_kind, "competitors": competitors }),
            rows,
        ))
    })?;
    if r.get("same").is_some() {
        return Ok(r);
    }
    let fv = flow.and_then(|f| f.map(|(_, v)| v)).unwrap_or(0);
    let version = i64::from(super::hash_of(&json!([
        r["version"],
        fv,
        r["summary"],
        r["rows"]
    ])));
    if q.since == Some(version) {
        return Ok(same(version));
    }
    let mut r = r;
    r["version"] = json!(version);
    Ok(r)
}

/// `Number(x)` for a JSON value.
fn js_number(v: &Value) -> f64 {
    match v {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) if s.trim().is_empty() => 0.0,
        Value::String(s) => s.trim().parse().unwrap_or(f64::NAN),
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Null => 0.0,
        _ => f64::NAN,
    }
}
/// A whole number as an integer (as JavaScript writes it), NaN as null.
fn num(x: f64) -> Value {
    if x.is_nan() {
        Value::Null
    } else if x.fract() == 0.0 && x.abs() < 9e15 {
        json!(x as i64)
    } else {
        json!(x)
    }
}
