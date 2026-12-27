//! Finding (Node `pipeline/outbound/recordtable.ts`, `finder.ts`, `accounts.ts`): the one table over every list of
//! records (Accounts, People), Find contacts (websites in, the right person and a verified work email out) and Find
//! accounts (companies that fit the ICP, kept or skipped one by one). Sources are counted, never named.

use super::tbl::{cols, cut, js_string, s, truthy, ts};
use super::{Error, Result, say};
use crate::plays::engine as plays;
use serde_json::{Map, Value, json};
use sqlx::PgPool;

fn trim(x: &str) -> &str {
    crate::toolkit::js::trim(x)
}

// ---- Record tables ------------------------------------------------------------------------------------------------------
const RENAME: &[(&str, &str, &str)] = &[
    ("priority", "Priority", "Tier"),
    ("committee", "Committee", "Buying group"),
    ("dnc", "Dnc", "Do not contact"),
    ("route", "Route", "Timing"),
    ("abm_role", "Abm role", "Buying role"),
    ("abm_left", "Abm left", "Left the company"),
    ("last_play_at", "Last play at", "Last play date"),
    ("new_domain", "New domain", "New company website"),
    ("job", "Job", "New job"),
];
pub struct RecIn {
    pub id: String,
    pub fields: Map<String, Value>,
}
fn display(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        v => crate::toolkit::js::string(v),
    }
}
/// Node `syncRecords`: bring a table in step with its records.
pub async fn sync_records(
    db: &PgPool,
    table: &str,
    records: Vec<RecIn>,
    id_key: &str,
    tag: &str,
    order: &[&str],
) -> Result<Value> {
    sqlx::query("delete from rows r using rows o where r.table_id::text = $1 and o.table_id::text = $1 and r.data->>$2 = o.data->>$2 and (r.position, r.id::text) > (o.position, o.id::text)")
        .bind(table).bind(id_key).execute(db).await?;
    let recs: Vec<RecIn> = records
        .into_iter()
        .filter(|r| !r.id.is_empty())
        .take(10000)
        .collect();
    let existing: Vec<(String, Option<String>)> =
        sqlx::query_as("select id::text, data->>$2 from rows where table_id::text = $1")
            .bind(table)
            .bind(id_key)
            .fetch_all(db)
            .await?;
    let ex: std::collections::HashMap<String, String> = existing
        .into_iter()
        .filter_map(|(id, rid)| rid.map(|r| (r, id)))
        .collect();
    let fresh: Vec<&RecIn> = recs.iter().filter(|r| !ex.contains_key(&r.id)).collect();
    for chunk in fresh.chunks(500) {
        let rows: Vec<Value> = chunk
            .iter()
            .map(|r| {
                let mut o = Value::Object(r.fields.clone());
                o["_source"] = json!({ id_key: r.id });
                o
            })
            .collect();
        gtm_engine::tables::add_rows(db, table, &rows, tag).await?;
    }
    let have: Vec<String> = cols(db, table).await?.into_iter().map(|c| c.key).collect();
    let mut missing: Vec<String> = vec![];
    for r in &recs {
        for k in r.fields.keys() {
            if super::tbl::is_key(k) && !have.contains(k) && !missing.contains(k) {
                missing.push(k.clone());
            }
        }
    }
    for k in &missing {
        let name = RENAME
            .iter()
            .find(|x| x.0 == k)
            .map_or_else(|| super::tbl::title_case_key(k), |x| x.2.to_string());
        let _ = gtm_engine::tables::add_column(
            db,
            table,
            &gtm_engine::tables::ColumnSpec {
                key: k.clone(),
                name,
                kind: "input".into(),
                config: json!({}),
                run_condition: None,
            },
        )
        .await;
    }
    for (key, from, to) in RENAME {
        sqlx::query(
            "update columns set name = $4 where table_id::text = $1 and key = $2 and name = $3",
        )
        .bind(table)
        .bind(key)
        .bind(from)
        .bind(to)
        .execute(db)
        .await?;
    }
    let inputs: Vec<gtm_engine::ColumnRecord> = cols(db, table)
        .await?
        .into_iter()
        .filter(|c| c.kind == "input")
        .collect();
    let mut changed = 0;
    let mut changed_rows: Vec<(String, String)> = vec![];
    for r in recs.iter().filter(|r| ex.contains_key(&r.id)) {
        let row = &ex[&r.id];
        for (k, v) in &r.fields {
            let Some(col) = inputs.iter().find(|c| &c.key == k) else {
                continue;
            };
            let res: Vec<uuid::Uuid> = sqlx::query_scalar("insert into cells (row_id, column_id, table_id, status, value, column_version, payer) values ($1::uuid,$2,$3,'done',$4,$5,'included') on conflict (row_id, column_id) do update set value = excluded.value, updated_at = now() where cells.value->>'display' is distinct from excluded.value->>'display' returning row_id")
                .bind(row).bind(col.id).bind(col.table_id).bind(json!({ "display": display(v), "data": v })).bind(col.version).fetch_all(db).await?;
            changed += res.len();
            if !res.is_empty() {
                changed_rows.push((row.clone(), k.clone()));
            }
        }
    }
    let mut keys: Vec<String> = vec![];
    for (_, k) in &changed_rows {
        if !keys.contains(k) {
            keys.push(k.clone());
        }
    }
    for k in keys {
        let rows: Vec<String> = changed_rows
            .iter()
            .filter(|c| c.1 == k)
            .map(|c| c.0.clone())
            .collect();
        super::tabletools::on_changed(db, table, &rows, &[k], &[]).await?;
    }
    let keep: Vec<&String> = recs.iter().map(|r| &r.id).collect();
    let gone: Vec<String> = ex
        .iter()
        .filter(|(id, _)| !keep.contains(id))
        .map(|(_, row)| row.clone())
        .collect();
    if !gone.is_empty() {
        sqlx::query("delete from rows where id::text = any($1)")
            .bind(&gone)
            .execute(db)
            .await?;
    }
    if !order.is_empty() {
        let mut all = cols(db, table).await?;
        let rank = |k: &str| order.iter().position(|o| *o == k).unwrap_or(order.len());
        all.sort_by(|a, b| {
            let ia = i32::from(a.kind != "input");
            let ib = i32::from(b.kind != "input");
            ia.cmp(&ib)
                .then(rank(&a.key).cmp(&rank(&b.key)))
                .then(a.position.cmp(&b.position))
        });
        for (i, c) in all.iter().enumerate() {
            if c.position != i as i32 {
                sqlx::query("update columns set position = $2 where id = $1")
                    .bind(c.id)
                    .bind(i as i32)
                    .execute(db)
                    .await?;
            }
        }
    }
    Ok(
        json!({ "table_id": table, "added": fresh.len(), "refreshed": changed, "removed": gone.len() }),
    )
}

pub const RECORD_ENTITIES: &[&str] = &[
    "records_company",
    "records_person",
    "abm_accounts",
    "abm_people",
];
fn nice(n: &str) -> String {
    if !n.is_empty() && n == n.to_lowercase() && !n.contains(' ') && !n.contains('@') {
        let re = regex::Regex::new(r"\.[a-z.]+$").expect("re");
        super::tbl::upper_first(&re.replace(n, ""))
    } else {
        n.to_string()
    }
}
/// Node `recordFields`: a record's fields as the table's row.
pub fn record_fields(kind: &str, r: &Value) -> Map<String, Value> {
    let a = if r["attrs"].is_object() {
        r["attrs"].clone()
    } else {
        json!({})
    };
    let or = |x: &Value, y: &Value| if x.is_null() { y.clone() } else { x.clone() };
    let mut out = Map::new();
    if kind == "company" {
        out.insert(
            "company".into(),
            json!(nice(&display(&or(
                &or(&r["name"], &a["company"]),
                &r["key"]
            )))),
        );
        out.insert("domain".into(), or(&a["domain"], &r["key"]));
    } else {
        out.insert(
            "full_name".into(),
            or(&or(&r["name"], &a["full_name"]), &r["key"]),
        );
    }
    let first: &[&str] = if kind == "company" {
        &[
            "employees",
            "country",
            "industry",
            "fit",
            "fit_score",
            "route",
            "last_play",
            "last_play_at",
            "about",
        ]
    } else {
        &[
            "title",
            "company",
            "domain",
            "email",
            "linkedin",
            "route",
            "last_play",
            "last_play_at",
        ]
    };
    for k in first {
        let v = &a[*k];
        if !v.is_null() && *v != "" && !out.contains_key(*k) {
            out.insert(
                k.to_string(),
                if v.is_object() || v.is_array() {
                    json!(v.to_string())
                } else {
                    v.clone()
                },
            );
        }
    }
    const SKIP: &[&str] = &["email_status", "email_sources", "full_name", "company_name"];
    for (k, v) in a.as_object().into_iter().flatten() {
        if out.contains_key(k)
            || SKIP.contains(&k.as_str())
            || v.is_null()
            || *v == ""
            || v.is_object()
            || v.is_array()
        {
            continue;
        }
        if out.len() >= 18 {
            break;
        }
        out.insert(k.clone(), v.clone());
    }
    out.insert(
        "list".into(),
        if a["list"].is_null() {
            json!("")
        } else {
            a["list"].clone()
        },
    );
    out.insert(
        "customer".into(),
        json!(if a["customer"] == "yes" { "yes" } else { "" }),
    );
    if a["dnc"] == "yes" {
        out.insert("never_contact".into(), json!("yes"));
    }
    out
}
pub async fn record_table(db: &PgPool, ws: &str, kind: &str) -> Result<Value> {
    let entity = if kind == "company" {
        "records_company"
    } else {
        "records_person"
    };
    let t: Option<String> = sqlx::query_scalar("select id::text from tables where workspace_id::text = $1 and entity_type = $2 order by created_at limit 1").bind(ws).bind(entity).fetch_optional(db).await?;
    let table = match t {
        Some(t) => t,
        None => gtm_engine::tables::create_table(
            db,
            ws,
            if kind == "company" {
                "Accounts"
            } else {
                "People"
            },
            entity,
        )
        .await?
        .to_string(),
    };
    let recs = crate::plays::audiences::list_records(db, ws, kind, &[], 10000).await?;
    let records = recs
        .rows
        .iter()
        .map(|r| RecIn {
            id: s(&r["id"]),
            fields: record_fields(kind, r),
        })
        .collect();
    let order: &[&str] = if kind == "company" {
        &[
            "company",
            "domain",
            "fit",
            "fit_score",
            "employees",
            "country",
            "industry",
            "route",
            "last_play",
            "last_play_at",
        ]
    } else {
        &[
            "full_name",
            "title",
            "company",
            "email",
            "linkedin",
            "domain",
            "route",
            "last_play",
            "last_play_at",
        ]
    };
    sync_records(db, &table, records, "entity_id", "records", order).await
}

// ---- Find contacts ------------------------------------------------------------------------------------------------------
const FINDER: &str = "Find contacts";

/// Node `parseTargets`: what was typed or imported as play input rows.
pub fn parse_targets(text: &str) -> Vec<Value> {
    let url_re = regex::Regex::new(r"(?i)([a-z0-9-]+\.)+[a-z]{2,}").expect("re");
    let li_re = regex::Regex::new(r"(?i)linkedin\.com/in/").expect("re");
    let http_re = regex::Regex::new(r"https?://\S+").expect("re");
    text.split(['\n', ';'])
        .map(trim)
        .filter(|l| !l.is_empty())
        .filter_map(|l| {
            let url = url_re.find(l).map(|m| {
                let u = m.as_str();
                u.strip_prefix("www.").unwrap_or(u).to_lowercase()
            });
            let linkedin = li_re.is_match(l);
            let first = l.split([',', '|', '·']).next().unwrap_or("");
            let company = trim(&http_re.replace(first, "")).to_string();
            let company = if !company.is_empty()
                && !url
                    .as_ref()
                    .is_some_and(|u| u.starts_with(&company.to_lowercase()))
            {
                company
            } else {
                url.as_ref()
                    .map_or(company, |u| u.split('.').next().unwrap_or("").to_string())
            };
            let domain = if linkedin {
                String::new()
            } else {
                url.clone().unwrap_or_default()
            };
            let mut o = json!({ "domain": domain, "company": company });
            if linkedin {
                o["linkedin"] = json!(l);
            }
            (!domain.is_empty() || linkedin).then_some(o)
        })
        .collect()
}

async fn play_named(db: &PgPool, ws: &str, name: &str, template: &str) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar("select to_jsonb(p) from plays p where workspace_id::text = $1 and name = $2 and template = $3 order by created_at limit 1").bind(ws).bind(name).bind(template).fetch_optional(db).await?)
}
fn obj(v: Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}
fn answers(v: Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}
async fn finder_play(db: &PgPool, ws: &str, personas: &[String]) -> Result<Value> {
    let p = match play_named(db, ws, FINDER, "websites").await? {
        Some(p) => p,
        None => {
            plays::create_play(
                db,
                ws,
                "websites",
                Some(FINDER),
                &answers(json!({ "personas": personas, "send": "Just keep them in Audiences" })),
            )
            .await?
        }
    };
    let mut spec = if p["spec"].is_object() {
        p["spec"].clone()
    } else {
        json!({})
    };
    let columns: Vec<Value> = spec["columns"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|c| c["key"] != "first_line")
        .map(|c| {
            let mut c = c.clone();
            if c["key"] == "contact" {
                c["config"]["input"]["titles"] = json!(personas);
            }
            c
        })
        .collect();
    if columns.is_empty() {
        return say("Find contacts isn't set up yet");
    }
    spec["columns"] = json!(columns);
    spec["destinations"] = json!([]);
    spec["writeback"] = json!(true);
    Ok(plays::update_play(db, &s(&p["id"]), None, None, Some(&spec)).await?)
}
async fn icp_of(db: &PgPool, ws: &str) -> Result<Value> {
    let st = super::settings::get_settings(db, ws).await?;
    Ok(if st["icp"].is_object() {
        st["icp"].clone()
    } else {
        json!({})
    })
}
pub async fn start_find(db: &PgPool, ws: &str, b: &Value) -> Result<Value> {
    let rows = parse_targets(&s(&b["text"]));
    if rows.is_empty() {
        return say("Add a website, a domain or a LinkedIn link");
    }
    let asked = super::tbl::strs(&b["personas"]);
    let personas = if !asked.is_empty() {
        asked
    } else {
        let t = super::tbl::strs(&icp_of(db, ws).await?["titles"]);
        if t.is_empty() {
            vec!["Founder or CEO".into()]
        } else {
            t
        }
    };
    let p = finder_play(db, ws, &personas).await?;
    let save = truthy(&b["save"]);
    if save && (p["status"] != "live" || p["live_spec"] != p["spec"]) {
        plays::publish_play(db, &s(&p["id"]), Some("Find contacts")).await?;
    }
    let count = rows.len();
    let mut run = plays::start_run(db, &s(&p["id"]), !save, "manual", Some(rows)).await?;
    run["play_id"] = p["id"].clone();
    run["preview"] = json!(!save);
    run["count"] = json!(count);
    Ok(run)
}

/// One row per target: who was found, the email and how sure we are, and the search behind it.
pub async fn find_results(db: &PgPool, table: &str) -> Result<Value> {
    let t: Option<(Option<bool>, Option<String>)> = sqlx::query_as("select pr.test, pr.status from tables t left join play_runs pr on pr.table_id = t.id where t.id::text = $1").bind(table).fetch_optional(db).await?;
    let rows: Vec<(uuid::Uuid, Value)> =
        sqlx::query_as("select id, data from rows where table_id::text = $1 order by position")
            .bind(table)
            .fetch_all(db)
            .await?;
    let cells: Vec<(uuid::Uuid, String, String, Option<Value>)> = sqlx::query_as("select c.row_id, col.key, c.status, c.value from cells c join columns col on col.id = c.column_id where c.table_id::text = $1").bind(table).fetch_all(db).await?;
    let ids: Vec<uuid::Uuid> = rows.iter().map(|r| r.0).collect();
    let calls: Vec<(uuid::Uuid, i64)> = sqlx::query_as("select row_id, coalesce(sum(latency_ms), 0)::int8 from provider_calls where row_id = any($1) group by row_id, column_key").bind(&ids).fetch_all(db).await?;
    let out: Vec<Value> = rows
        .iter()
        .map(|(id, data)| {
            let c = |k: &str| cells.iter().find(|x| x.0 == *id && x.1 == k);
            let contact = c("contact");
            let email = c("email");
            let em = email.and_then(|e| e.3.as_ref()).map(|v| v["data"].clone()).filter(Value::is_object).unwrap_or_else(|| json!({}));
            let tried: Vec<String> = super::tbl::strs(&em["tried"]);
            let sources = tried.iter().filter(|x| !x.starts_with("verify")).count();
            let ms: i64 = calls.iter().filter(|x| x.0 == *id).map(|x| x.1).sum();
            let busy = [contact, email].iter().any(|x| x.is_some_and(|x| ["queued", "running", "empty"].contains(&x.2.as_str())));
            let verified = if em["verified"].is_null() { if truthy(&em["email"]) { json!("found") } else { Value::Null } } else { em["verified"].clone() };
            let cd = contact.and_then(|c| c.3.as_ref()).map(|v| v["data"].clone()).unwrap_or(Value::Null);
            let or_null = |v: &Value| if v.is_null() { Value::Null } else { v.clone() };
            let status = if busy {
                json!("searching")
            } else if truthy(&em["email"]) {
                json!(if verified == "valid" { "verified" } else if verified == "accept_all" || verified == "catch_all" { "risky" } else { "found" })
            } else if contact.is_some_and(|c| c.2 == "no_result") {
                json!("no_person")
            } else if email.is_some_and(|e| e.2 == "no_result") {
                json!("not_found")
            } else {
                json!(email.map(|e| e.2.clone()).or_else(|| contact.map(|c| c.2.clone())).unwrap_or_else(|| "searching".into()))
            };
            let steps: Vec<Value> = match em["chain"].as_array().filter(|a| !a.is_empty()) {
                Some(chain) => {
                    let mut k = 0;
                    chain.iter().map(|c| {
                        let verify = truthy(&c["verify"]);
                        if !verify {
                            k += 1;
                        }
                        let outcome = if c["result"] == "found" { "hit".to_string() } else if c["result"] == "no result" { "miss".to_string() } else { js_string(&c["result"]).replacen('-', "_", 1) };
                        json!({ "n": if verify { 90 + k } else { k }, "outcome": outcome, "verify": verify, "provider": or_null(&c["provider"]) })
                    }).collect()
                }
                None => {
                    let mut k = 0;
                    let mut v: Vec<Value> = tried.iter().map(|x| {
                        let verify = x.starts_with("verify");
                        if !verify {
                            k += 1;
                        }
                        json!({ "n": k, "outcome": x.split(':').nth(1).unwrap_or(x), "verify": verify, "provider": null })
                    }).collect();
                    if truthy(&em["verified"]) {
                        v.push(json!({ "n": 99, "outcome": em["verified"], "verify": true, "provider": null }));
                    }
                    v
                }
            };
            json!({
                "id": id.to_string(), "company": or_null(&data["company"]), "domain": or_null(&data["domain"]),
                "name": or_null(&cd["name"]), "title": or_null(&cd["title"]), "linkedin": or_null(&cd["linkedin"]),
                "email": or_null(&em["email"]), "status": status, "sources": sources.max(usize::from(truthy(&em["email"]))), "ms": ms, "steps": steps,
            })
        })
        .collect();
    let (test, st) = t.unwrap_or((None, None));
    let done = st.as_deref() == Some("done") || out.iter().all(|x| x["status"] != "searching");
    Ok(json!({ "table_id": table, "preview": test.unwrap_or(false), "done": done, "rows": out }))
}

// ---- Find accounts ------------------------------------------------------------------------------------------------------
pub const ACCOUNTS_PLAY: &str = "Find accounts";
const LIMIT: f64 = 40.;
fn arr_join(v: &Value, sep: &str) -> String {
    super::tbl::strs(v).join(sep)
}
fn has_items(v: &Value) -> bool {
    v.as_array().is_some_and(|a| !a.is_empty())
}
/// `icp.x ?? d` as text.
fn or_t(v: &Value, d: &str) -> String {
    if v.is_null() {
        d.into()
    } else {
        crate::toolkit::js::string(v)
    }
}
pub fn icp_line(icp: &Value) -> String {
    let tpl = |v: Option<&Value>| match v {
        None => "undefined".to_string(),
        Some(Value::Null) => "null".to_string(),
        Some(v) => crate::toolkit::js::string(v),
    };
    let size = icp.get("employees_min").map(|min| {
        let max = if icp["employees_max"].is_null() {
            0.
        } else {
            crate::toolkit::js::to_number(&icp["employees_max"])
        };
        let max = if max >= 100000. {
            "any size".to_string()
        } else {
            tpl(icp.get("employees_max"))
        };
        format!("{} to {max} people", tpl(Some(min)))
    });
    let parts = [
        has_items(&icp["industries"]).then(|| arr_join(&icp["industries"], " or ")),
        size,
        has_items(&icp["countries"]).then(|| arr_join(&icp["countries"], ", ")),
    ];
    parts
        .into_iter()
        .flatten()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}
fn first_of(v: &Value) -> Option<String> {
    v.as_array()
        .and_then(|a| a.first())
        .filter(|x| !x.is_null())
        .map(crate::toolkit::js::string)
}
fn ws_collapse(x: &str) -> String {
    regex::Regex::new(r"\s+")
        .expect("re")
        .replace_all(x, " ")
        .to_string()
}
pub fn starter_asks(icp: &Value) -> Value {
    let ind = first_of(&icp["industries"]).unwrap_or_else(|| "B2B SaaS".into());
    let max = if icp["employees_max"].is_null() {
        200.
    } else {
        crate::toolkit::js::to_number(&icp["employees_max"])
    };
    let size = format!(
        "{}–{} person",
        or_t(&icp["employees_min"], "11"),
        if max >= 100000. {
            "any size".into()
        } else {
            or_t(&icp["employees_max"], "200")
        }
    );
    let c0 = first_of(&icp["countries"]);
    let where_ = if c0.as_deref() == Some("United States") {
        "US".into()
    } else {
        c0.unwrap_or_default()
    };
    let role = first_of(&icp["titles"]).unwrap_or_else(|| "Head of Operations".into());
    let short = role.strip_prefix("Head of ").unwrap_or(&role).to_string();
    let short = short
        .strip_prefix("VP of ")
        .or_else(|| short.strip_prefix("VP "))
        .unwrap_or(&short)
        .to_string();
    let lead = format!("{short} leads");
    let countries = arr_join(&icp["countries"], " and ");
    json!([
        { "title": format!("{lead} hiring now"), "sub": ws_collapse(&format!("at {size} {where_} {} companies", ind.to_lowercase())), "ask": ws_collapse(&format!("{role} at {size} {where_} {ind} companies hiring for ops")) },
        { "title": "Just raised money", "sub": format!("{} companies, last 6 months", ind.to_lowercase()), "ask": format!("{ind} companies in {} that raised money in the last 6 months, and their {role}", if countries.is_empty() { "the US".into() } else { countries }) },
        { "title": "Like my best customers", "sub": format!("with a {role} to email"), "ask": format!("Companies like my best customers, with a {role} to email") },
        { "title": "Still on spreadsheets", "sub": format!("or DocuSign for contracts, {size}"), "ask": format!("{size} {ind} companies using DocuSign or spreadsheets for contracts") },
    ])
}
pub fn icp_ask(icp: &Value) -> String {
    let max = if icp["employees_max"].is_null() {
        200.
    } else {
        crate::toolkit::js::to_number(&icp["employees_max"])
    };
    let inds = arr_join(&icp["industries"], " or ");
    let cs = arr_join(&icp["countries"], ", ");
    let ts_ = arr_join(&icp["titles"], " or ");
    format!(
        "Find {} with {} to {} people in {}, and get me their {} to email.",
        if inds.is_empty() {
            "companies".into()
        } else {
            inds
        },
        or_t(&icp["employees_min"], "11"),
        if max >= 100000. {
            "any number of".into()
        } else {
            or_t(&icp["employees_max"], "200")
        },
        if cs.is_empty() { "the US".into() } else { cs },
        if ts_.is_empty() {
            "decision maker".into()
        } else {
            ts_
        }
    )
}
pub fn default_criteria(icp: &Value) -> Value {
    let or = |v: &Value, d: Value| if v.is_null() { d } else { v.clone() };
    json!({ "industries": or(&icp["industries"], json!([])), "employees_min": or(&icp["employees_min"], json!(11)), "employees_max": or(&icp["employees_max"], json!(200)),
        "countries": or(&icp["countries"], json!([])), "titles": or(&icp["titles"], json!([])), "signals": ["hiring"], "exclude": or(&icp["never"], json!([])), "limit": 40 })
}
fn signal_col(k: &str) -> Option<Value> {
    let cond = "{{fit.verdict}} !== 'drop'";
    Some(match k {
        "hiring" => {
            json!({ "key": "hiring", "name": "Signal", "kind": "enrichment", "config": { "op": "hiring.signals", "input": { "domain": "{{domain}}", "roles": ["growth", "marketing", "sales", "operations"] } }, "run_condition": cond })
        }
        "funding" => {
            json!({ "key": "funding", "name": "Funding", "kind": "enrichment", "config": { "op": "signal.funding", "input": { "domain": "{{domain}}" } }, "run_condition": cond })
        }
        "news" => {
            json!({ "key": "news", "name": "News", "kind": "enrichment", "config": { "op": "signal.news", "input": { "domain": "{{domain}}" } }, "run_condition": cond })
        }
        "tech" => {
            json!({ "key": "tech", "name": "Tech stack", "kind": "enrichment", "config": { "op": "tech.stack", "input": { "domain": "{{domain}}" } }, "run_condition": cond })
        }
        _ => return None,
    })
}
fn after_about(cols: Vec<Value>, add: Vec<Value>) -> Vec<Value> {
    let at = cols
        .iter()
        .position(|c| c["key"] == "about")
        .map_or(0, |i| i + 1);
    let mut out: Vec<Value> = cols[..at].to_vec();
    out.extend(add);
    out.extend(cols[at..].iter().cloned());
    out
}
/// The Find accounts play as these criteria make it: the play and its steps, before they are saved to it.
async fn accounts_spec(
    db: &PgPool,
    ws: &str,
    ask: Option<&str>,
    c: Option<&Value>,
) -> Result<(Value, Value)> {
    let p = match play_named(db, ws, ACCOUNTS_PLAY, "tam").await? {
        Some(p) => p,
        None => {
            plays::create_play(
                db,
                ws,
                "tam",
                Some(ACCOUNTS_PLAY),
                &answers(json!({ "send": "Just keep them in Audiences" })),
            )
            .await?
        }
    };
    let spec = if p["spec"].is_object() {
        p["spec"].clone()
    } else {
        json!({})
    };
    if !has_items(&spec["columns"]) {
        return say("Finish your ICP in Settings first");
    }
    let icp = icp_of(db, ws).await?;
    let ask_t = trim(ask.unwrap_or("")).to_string();
    let keywords = match c {
        Some(c) if has_items(&c["industries"]) => {
            json!([cut(&arr_join(&c["industries"], " or "), 200)])
        }
        _ if !ask_t.is_empty() && ask_t != icp_line(&icp) => json!([cut(&ask_t, 200)]),
        _ => spec["source"]["search"]["keywords"].clone(),
    };
    let mut search = if spec["source"]["search"].is_object() {
        spec["source"]["search"].clone()
    } else {
        json!({})
    };
    search["keywords"] = keywords;
    if let Some(c) = c {
        search["countries"] = if has_items(&c["countries"]) {
            c["countries"].clone()
        } else {
            Value::Null
        };
        search["employees_min"] = c["employees_min"].clone();
        search["employees_max"] = c["employees_max"].clone();
        if let Some(o) = search.as_object_mut() {
            for k in ["countries", "employees_min", "employees_max"] {
                if o.get(k).is_some_and(Value::is_null) {
                    o.remove(k);
                }
            }
        }
    }
    let mut columns: Vec<Value> = spec["columns"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| x["key"] != "first_line")
        .cloned()
        .collect();
    match c {
        Some(c) => {
            columns = columns
                .into_iter()
                .map(|mut x| {
                    if x["key"] == "contact" && has_items(&c["titles"]) {
                        x["config"]["input"]["titles"] = c["titles"].clone();
                    } else if x["key"] == "fit" && has_items(&c["exclude"]) {
                        let q = s(&x["config"]["question"]);
                        let q = regex::Regex::new(r" Exclude: .*$")
                            .expect("re")
                            .replace(&q, "")
                            .to_string();
                        x["config"]["question"] =
                            json!(format!("{q} Exclude: {}.", arr_join(&c["exclude"], ", ")));
                    }
                    x
                })
                .collect();
            let keys = ["hiring", "funding", "news", "tech"];
            let base: Vec<Value> = columns
                .into_iter()
                .filter(|x| !keys.iter().any(|k| x["key"] == *k))
                .collect();
            let picked: Vec<Value> = c["signals"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|k| signal_col(&s(k)))
                .collect();
            columns = after_about(base, picked);
        }
        None => {
            if !columns.iter().any(|x| x["key"] == "hiring") {
                columns = after_about(columns, vec![signal_col("hiring").expect("hiring")]);
            }
        }
    }
    let mut next = spec.clone();
    next["writeback"] = json!(false);
    next["destinations"] = json!([]);
    next["columns"] = json!(columns);
    let lim = c.map_or(LIMIT, |c| {
        if c["limit"].is_null() {
            LIMIT
        } else {
            crate::toolkit::js::to_number(&c["limit"])
        }
    });
    let mut source = if spec["source"].is_object() {
        spec["source"].clone()
    } else {
        json!({})
    };
    if !lim.is_finite() || lim < 1. {
        return say("Say how many companies to find");
    }
    source["limit"] = super::tbl::jnum(lim.floor());
    source["search"] = search;
    next["source"] = source;
    Ok((p, next))
}
/// The most a find with these criteria can cost, in cents, for the number asked for.
pub async fn accounts_price(
    db: &PgPool,
    ws: &str,
    ask: Option<&str>,
    c: Option<&Value>,
) -> Result<Value> {
    let (_, spec) = accounts_spec(db, ws, ask, c).await?;
    crate::plays::price::play_price(
        db,
        ws,
        &json!({ "live_spec": spec, "live_trigger": { "type": "manual" } }),
        false,
    )
    .await
}
async fn accounts_play(
    db: &PgPool,
    ws: &str,
    ask: Option<&str>,
    c: Option<&Value>,
) -> Result<Value> {
    let (p, next) = accounts_spec(db, ws, ask, c).await?;
    let p = plays::update_play(db, &s(&p["id"]), None, None, Some(&next)).await?;
    if p["status"] != "live" || p["live_spec"] != p["spec"] {
        return Ok(plays::publish_play(db, &s(&p["id"]), Some(ACCOUNTS_PLAY)).await?);
    }
    Ok(p)
}
pub async fn start_accounts(
    db: &PgPool,
    ws: &str,
    ask: Option<&str>,
    criteria: Option<&Value>,
) -> Result<Value> {
    let p = accounts_play(db, ws, ask, criteria).await?;
    let mut run = plays::start_run(db, &s(&p["id"]), false, "manual", None).await?;
    run["play_id"] = p["id"].clone();
    Ok(run)
}

const DONE: &[&str] = &["done", "no_result", "error", "skipped"];
/// The latest find (or one table), one row per company. `thread` makes the find's Assistant thread when it has none.
pub async fn accounts_view<F, Fut>(
    db: &PgPool,
    ws: &str,
    table: Option<&str>,
    thread: F,
) -> Result<Value>
where
    F: FnOnce(String) -> Fut,
    Fut: std::future::Future<Output = Option<String>>,
{
    let icp = icp_of(db, ws).await?;
    type Found = (String, String, Option<String>, String, Option<String>);
    let t: Option<Found> = sqlx::query_as(&format!("select t.id::text, {}, pr.status, p.id::text, pr.summary->>'note' from tables t join play_runs pr on pr.table_id = t.id join plays p on p.id = pr.play_id where t.workspace_id::text = $1 and p.name = $2 and ($3::text is null or t.id::text = $3) order by t.created_at desc limit 1", ts("t.created_at")))
        .bind(ws).bind(ACCOUNTS_PLAY).bind(table).fetch_optional(db).await?;
    let past: Vec<Value> = sqlx::query_scalar(&format!("select jsonb_build_object('id', t.id, 'created_at', {}, 'n', (select count(*)::int from rows r where r.table_id = t.id), 'kept', (select count(*)::int from rows r where r.table_id = t.id and r.data->>'_decision' = 'keep')) from tables t join play_runs pr on pr.table_id = t.id join plays p on p.id = pr.play_id where t.workspace_id::text = $1 and p.name = $2 order by t.created_at desc limit 6", ts("t.created_at")))
        .bind(ws).bind(ACCOUNTS_PLAY).fetch_all(db).await?;
    let criteria = default_criteria(&icp);
    let Some((tid, at, status, play_id, note)) = t else {
        return Ok(
            json!({ "ask": icp_line(&icp), "criteria": criteria, "table_id": null, "running": false, "total": 0, "checked": 0, "fit": 0, "rows": [], "past": past }),
        );
    };
    let rows: Vec<(uuid::Uuid, Value)> =
        sqlx::query_as("select id, data from rows where table_id::text = $1 order by position")
            .bind(&tid)
            .fetch_all(db)
            .await?;
    let cells: Vec<(uuid::Uuid, String, String, Option<Value>)> = sqlx::query_as("select c.row_id, col.key, c.status, c.value from cells c join columns col on col.id = c.column_id where c.table_id::text = $1").bind(&tid).fetch_all(db).await?;
    let or_null = |v: &Value| if v.is_null() { Value::Null } else { v.clone() };
    let out: Vec<Value> = rows
        .iter()
        .map(|(id, data)| {
            let c = |k: &str| cells.iter().find(|x| x.0 == *id && x.1 == k);
            let val = |x: Option<&(uuid::Uuid, String, String, Option<Value>)>| x.and_then(|x| x.3.clone()).unwrap_or(Value::Null);
            let (fit, contact, email, about) = (c("fit"), c("contact"), c("email"), c("about"));
            let fit_done = fit.is_some_and(|f| DONE.contains(&f.2.as_str()));
            let fv = val(fit);
            let fit_j = if fit_done {
                json!({ "verdict": or_null(&fv["data"]["verdict"]), "score": or_null(&fv["data"]["probability"]), "why": if fv["data"]["reason"].is_null() { or_null(&fv["display"]) } else { fv["data"]["reason"].clone() } })
            } else {
                Value::Null
            };
            let is_done = |x: Option<&(uuid::Uuid, String, String, Option<Value>)>| x.is_some_and(|x| x.2 == "done");
            let cv = val(contact);
            let ev = val(email);
            let busy = [fit, about, contact, email].iter().any(|x| x.is_some_and(|x| ["queued", "running", "empty"].contains(&x.2.as_str())));
            let person = if is_done(contact) && truthy(&cv["data"]["name"]) { json!({ "name": cv["data"]["name"], "title": or_null(&cv["data"]["title"]), "linkedin": or_null(&cv["data"]["linkedin"]) }) } else { Value::Null };
            json!({
                "id": id.to_string(), "company": or_null(&data["company"]), "domain": or_null(&data["domain"]), "employees": or_null(&data["employees"]), "country": or_null(&data["country"]),
                "fit": fit_j, "about": if is_done(about) { or_null(&val(about)["display"]) } else { Value::Null }, "person": person,
                "email": if is_done(email) { or_null(&ev["data"]["email"]) } else { Value::Null },
                "email_status": if is_done(email) { json!(if ev["data"]["verified"] == "valid" { "verified" } else if truthy(&ev["data"]["verified"]) { "risky" } else { "found" }) } else { Value::Null },
                "busy": busy,
                "decision": or_null(&data["_decision"]),
            })
        })
        .collect();
    let checked = out.iter().filter(|x| !x["fit"].is_null()).count();
    let thread_id = match gtm_engine::report::thread_for_table(db, &tid)
        .await
        .ok()
        .flatten()
    {
        Some(t) => Some(t.to_string()),
        None => thread(tid.clone()).await,
    };
    let running = status.as_deref() != Some("done") || out.iter().any(|x| x["busy"] == true);
    let fit = out.iter().filter(|x| x["fit"]["verdict"] == "keep").count();
    Ok(
        json!({ "ask": icp_line(&icp), "criteria": criteria, "table_id": tid, "play_id": play_id, "note": note, "at": at, "thread_id": thread_id, "running": running, "total": out.len(), "checked": checked, "fit": fit, "rows": out, "past": past }),
    )
}

/// Keep or skip companies; "keep" saves the company and its person to Accounts and People. null undoes either.
pub async fn decide(
    db: &PgPool,
    ws: &str,
    table: &str,
    row_ids: &[String],
    decision: Option<&str>,
) -> Result<Value> {
    let v = accounts_view(db, ws, Some(table), |_| async { None }).await?;
    let mut saved = 0;
    let rows = v["rows"].as_array().cloned().unwrap_or_default();
    for id in row_ids {
        let Some(r) = rows.iter().find(|x| x["id"] == *id) else {
            continue;
        };
        sqlx::query("update rows set data = case when $2::text is null then data - '_decision' else jsonb_set(data, '{_decision}', to_jsonb($2::text)) end where id::text = $1").bind(id).bind(decision).execute(db).await?;
        if !truthy(&r["domain"]) {
            continue;
        }
        let domain = s(&r["domain"]);
        let person_key = if truthy(&r["email"]) {
            s(&r["email"])
        } else {
            format!("{}@{domain}", s(&r["person"]["name"]))
        };
        if decision == Some("keep") {
            let at = chrono::Utc::now().format("%Y-%m-%d").to_string();
            let company = r["company"].as_str();
            crate::plays::audiences::upsert_record(db, ws, "company", &domain, company, &obj(json!({ "domain": domain, "company": r["company"], "employees": r["employees"], "country": r["country"], "fit": r["fit"]["verdict"], "fit_score": r["fit"]["score"], "about": r["about"], "last_play": ACCOUNTS_PLAY, "last_play_at": at }))).await?;
            if !r["person"].is_null() {
                crate::plays::audiences::upsert_record(db, ws, "person", &person_key, r["person"]["name"].as_str(), &obj(json!({ "full_name": r["person"]["name"], "title": r["person"]["title"], "company": r["company"], "domain": domain, "email": r["email"], "email_status": r["email_status"], "linkedin": r["person"]["linkedin"], "last_play": ACCOUNTS_PLAY, "last_play_at": at }))).await?;
            }
            saved += 1;
        } else if r["decision"] == "keep" {
            sqlx::query("delete from entities where workspace_id::text = $1 and kind = 'company' and key = lower($2) and attrs->>'last_play' = $3").bind(ws).bind(&domain).bind(ACCOUNTS_PLAY).execute(db).await?;
            if !r["person"].is_null() {
                sqlx::query("delete from entities where workspace_id::text = $1 and kind = 'person' and key = lower(trim($2)) and attrs->>'last_play' = $3").bind(ws).bind(&person_key).bind(ACCOUNTS_PLAY).execute(db).await?;
            }
        }
    }
    Ok(json!({ "ok": true, "saved": saved }))
}
#[allow(dead_code)]
fn _e(e: Error) -> Error {
    e
}
