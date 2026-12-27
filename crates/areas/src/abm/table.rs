//! ABM tables (Node `pipeline/abm/table.ts` with `outbound/recordtable.ts` `syncRecords` and `upkeep.ts` `onChanged`):
//! the shared table on target accounts and buying groups, one per kind per workspace, kept in step with the ABM
//! records. What a column finds goes back to the ABM record (`write_back`); ABM tables use ABM's provider order.
use super::{Result, signals};
use crate::toolkit::js;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use uuid::Uuid;

pub fn entity(kind: &str) -> &'static str {
    if kind == "people" {
        "abm_people"
    } else {
        "abm_accounts"
    }
}
pub fn is_abm_entity(e: Option<&str>) -> bool {
    matches!(e, Some("abm_accounts" | "abm_people"))
}
const ACCOUNT_ORDER: [&str; 13] = [
    "company",
    "icp",
    "stage",
    "priority",
    "hot",
    "latest",
    "committee",
    "next",
    "owner",
    "domain",
    "industry",
    "employees",
    "location",
];
const PEOPLE_ORDER: [&str; 7] = [
    "full_name",
    "title",
    "role",
    "company",
    "email",
    "linkedin",
    "domain",
];
/// No raw field names on screen.
const RENAME: [(&str, &str, &str); 10] = [
    ("icp", "Icp", "ICP"),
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

fn or_empty(v: &Value) -> Value {
    if v.is_null() { json!("") } else { v.clone() }
}
/// What each row shows as its own (input) columns.
pub fn fields(kind: &str, r: &Value) -> Map<String, Value> {
    let mut m = Map::new();
    let keys: &[(&str, &str)] = if kind == "accounts" {
        &[
            ("company", "name"),
            ("domain", "domain"),
            ("stage", "stage"),
            ("priority", "priority"),
            ("latest", "latest"),
            ("committee", "committee"),
            ("next", "next"),
            ("owner", "owner"),
            ("industry", "industry"),
            ("employees", "employees"),
            ("location", "place"),
        ]
    } else {
        &[
            ("full_name", "name"),
            ("title", "title"),
            ("role", "role"),
            ("email", "email"),
            ("linkedin", "linkedin"),
            ("company", "company"),
            ("domain", "domain"),
        ]
    };
    for (to, from) in keys {
        m.insert((*to).into(), or_empty(&r[*from]));
        // The ICPs the account was found for, right after its name.
        if *to == "company"
            && kind == "accounts"
            && let Some(icps) = r["icp"].as_array()
        {
            let icps: Vec<Value> = icps.iter().take(5).map(|x| json!(js::string(x))).collect();
            m.insert("icp".into(), Value::Array(icps));
        }
    }
    if kind == "accounts" && js::truthy(&r["hot"]) {
        m.insert("hot".into(), r["hot"].clone());
    }
    m
}

pub async fn ensure_table(db: &PgPool, ws: &str, kind: &str, abm_company: &str) -> Result<String> {
    let t: Option<Uuid> = sqlx::query_scalar(
        "select id from tables where workspace_id::text = $1 and entity_type = $2 order by created_at limit 1",
    )
    .bind(ws)
    .bind(entity(kind))
    .fetch_optional(db)
    .await?;
    if let Some(t) = t {
        return Ok(t.to_string());
    }
    let name = if kind == "people" {
        "ABM buying groups"
    } else {
        "ABM accounts"
    };
    let id = gtm_engine::tables::create_table(db, ws, name, entity(kind)).await?;
    sqlx::query("update tables set brief = coalesce(brief, '{}'::jsonb) || $2 where id = $1")
        .bind(id)
        .bind(json!({ "abm_company": abm_company, "abm_kind": kind }))
        .execute(db)
        .await?;
    Ok(id.to_string())
}

/// One record for `sync_records`: its id, its own fields, and what goes in the row's hidden source.
pub struct RecIn {
    pub id: String,
    pub fields: Map<String, Value>,
    pub source: Map<String, Value>,
}

fn valid_key(k: &str) -> bool {
    let b = k.as_bytes();
    !b.is_empty()
        && b.len() <= 41
        && b[0].is_ascii_lowercase()
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_')
}

/// Bring a table in step with its records: add new ones, refresh changed fields, remove records that are gone.
pub async fn sync_records(
    db: &PgPool,
    table: &str,
    records: &[RecIn],
    id_key: &str,
    source_tag: &str,
    order: &[&str],
) -> Result<Value> {
    let tid: Uuid = table
        .parse()
        .map_err(|_| super::Error::Other("bad table id".into()))?;
    sqlx::query("delete from rows r using rows o where r.table_id = $1 and o.table_id = $1 and r.data->>$2 = o.data->>$2 and (r.position, r.id::text) > (o.position, o.id::text)")
        .bind(tid).bind(id_key).execute(db).await?;
    let recs: Vec<&RecIn> = records
        .iter()
        .filter(|r| !r.id.is_empty())
        .take(10000)
        .collect();
    let existing: Vec<(Uuid, Option<String>)> =
        sqlx::query_as("select id, data->>$2 from rows where table_id = $1")
            .bind(tid)
            .bind(id_key)
            .fetch_all(db)
            .await?;
    let find = |rid: &str| {
        existing
            .iter()
            .find(|e| e.1.as_deref() == Some(rid))
            .map(|e| e.0)
    };
    let fresh: Vec<&&RecIn> = recs.iter().filter(|r| find(&r.id).is_none()).collect();
    for chunk in fresh.chunks(500) {
        let rows: Vec<Value> = chunk
            .iter()
            .map(|r| {
                let mut o = r.fields.clone();
                let mut src = Map::new();
                src.insert(id_key.into(), json!(r.id));
                for (k, v) in &r.source {
                    src.insert(k.clone(), v.clone());
                }
                o.insert("_source".into(), Value::Object(src));
                Value::Object(o)
            })
            .collect();
        gtm_engine::tables::add_rows(db, table, &rows, source_tag).await?;
    }
    let have: Vec<String> = gtm_engine::tables::get_columns(db, table)
        .await?
        .into_iter()
        .map(|c| c.key)
        .collect();
    let mut missing: Vec<String> = vec![];
    for r in &recs {
        for k in r.fields.keys() {
            if valid_key(k) && !have.contains(k) && !missing.contains(k) {
                missing.push(k.clone());
            }
        }
    }
    for k in &missing {
        let name = RENAME.iter().find(|x| x.0 == k).map_or_else(
            || {
                let s = k.replace('_', " ");
                let mut ch = s.chars();
                ch.next()
                    .map(|c| format!("{}{}", c.to_uppercase(), ch.as_str()))
                    .unwrap_or_default()
            },
            |x| x.2.to_owned(),
        );
        let spec = gtm_engine::tables::ColumnSpec {
            key: k.clone(),
            name,
            kind: "input".into(),
            config: json!({}),
            run_condition: None,
        };
        let _ = gtm_engine::tables::add_column(db, table, &spec).await;
    }
    for (key, from, to) in RENAME {
        sqlx::query("update columns set name = $4 where table_id = $1 and key = $2 and name = $3")
            .bind(tid)
            .bind(key)
            .bind(from)
            .bind(to)
            .execute(db)
            .await?;
    }
    let cols: Vec<gtm_engine::ColumnRecord> = gtm_engine::tables::get_columns(db, table)
        .await?
        .into_iter()
        .filter(|c| c.kind == "input")
        .collect();
    let mut changed = 0;
    let mut changed_rows: Vec<(Uuid, String)> = vec![];
    for r in &recs {
        let Some(row) = find(&r.id) else { continue };
        for (k, v) in &r.fields {
            let Some(col) = cols.iter().find(|c| c.key == *k) else {
                continue;
            };
            let display = if v.is_null() {
                String::new()
            } else {
                js::string(v)
            };
            let res: Option<Uuid> = sqlx::query_scalar("insert into cells (row_id, column_id, table_id, status, value, column_version, payer) values ($1,$2,$3,'done',$4,$5,'included')
                on conflict (row_id, column_id) do update set value = excluded.value, updated_at = now() where cells.value->>'display' is distinct from excluded.value->>'display' returning row_id")
                .bind(row).bind(col.id).bind(tid).bind(json!({ "display": display, "data": v })).bind(col.version).fetch_optional(db).await?;
            if res.is_some() {
                changed += 1;
                changed_rows.push((row, k.clone()));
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
        let rows: Vec<Uuid> = changed_rows
            .iter()
            .filter(|c| c.1 == k)
            .map(|c| c.0)
            .collect();
        on_changed(db, table, &rows, &[k]).await?;
    }
    let gone: Vec<Uuid> = existing
        .iter()
        .filter(|(_, rid)| !recs.iter().any(|r| Some(r.id.as_str()) == rid.as_deref()))
        .map(|e| e.0)
        .collect();
    if !gone.is_empty() {
        sqlx::query("delete from rows where id = any($1)")
            .bind(&gone)
            .execute(db)
            .await?;
    }
    if !order.is_empty() {
        let mut all = gtm_engine::tables::get_columns(db, table).await?;
        let rank = |k: &str| order.iter().position(|x| *x == k).unwrap_or(order.len());
        all.sort_by(|a, b| {
            (u8::from(a.kind != "input"))
                .cmp(&u8::from(b.kind != "input"))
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

/// Node `onChanged`: columns set to re-run when an input changes run again on those rows.
pub async fn on_changed(db: &PgPool, table: &str, rows: &[Uuid], keys: &[String]) -> Result<usize> {
    if rows.is_empty() || keys.is_empty() {
        return Ok(0);
    }
    let tid: Uuid = table
        .parse()
        .map_err(|_| super::Error::Other("bad table id".into()))?;
    let deps: Vec<String> = sqlx::query_scalar("select key from columns where table_id = $1 and (config->>'rerun_on_change')::boolean is true and depends_on && $2::text[]")
        .bind(tid).bind(keys).fetch_all(db).await?;
    if deps.is_empty() {
        return Ok(0);
    }
    let keep: Option<bool> =
        sqlx::query_scalar("select (brief->>'keep_results')::boolean from tables where id = $1")
            .bind(tid)
            .fetch_optional(db)
            .await?
            .flatten();
    if keep == Some(true) {
        let mut n = 0;
        for d in &deps {
            let open: Vec<Uuid> = sqlx::query_scalar("select r.id from rows r left join cells c on c.row_id = r.id and c.column_id = (select id from columns where table_id = $1 and key = $2) where r.id = any($3) and coalesce(c.status, 'empty') <> 'done'")
                .bind(tid).bind(d).bind(rows).fetch_all(db).await?;
            if !open.is_empty() {
                gtm_engine::runs::create_run(
                    db,
                    table,
                    std::slice::from_ref(d),
                    "auto",
                    Some(&open),
                    false,
                )
                .await?;
                n += 1;
            }
        }
        return Ok(n);
    }
    gtm_engine::runs::create_run(db, table, &deps, "auto", Some(rows), false).await?;
    Ok(deps.len())
}

/// Bring the table in step with the records the ABM screen holds.
pub async fn sync_table(
    db: &PgPool,
    ws: &str,
    kind: &str,
    abm_company: &str,
    records: &[Value],
) -> Result<Value> {
    // One sync at a time per table: two at once would add the same rows and columns.
    let held = gtm_db::lock::SessionLock::take(db, format!("abm_table:{ws}:{kind}")).await?;
    let r = async {
        let table = ensure_table(db, ws, kind, abm_company).await?;
        let recs: Vec<RecIn> = records
            .iter()
            .filter(|r| r.is_object() && js::truthy(&r["id"]))
            .map(|r| {
                let mut source = Map::new();
                source.insert("kind".into(), json!(kind));
                if kind == "people" {
                    source.insert("account_id".into(), r["account_id"].clone());
                }
                RecIn {
                    id: js::string(&r["id"]),
                    fields: fields(kind, r),
                    source,
                }
            })
            .collect();
        let order: &[&str] = if kind == "accounts" {
            &ACCOUNT_ORDER
        } else {
            &PEOPLE_ORDER
        };
        let out = sync_records(db, &table, &recs, "abm_id", "abm", order).await?;
        if kind == "accounts" {
            sqlx::query("update columns set config = coalesce(config, '{}'::jsonb) || '{\"type\":\"multiselect\"}'::jsonb
                where table_id = $1 and key = 'icp' and config->>'type' is distinct from 'multiselect'")
                .bind(table.parse::<Uuid>().map_err(|_| super::Error::Other("bad table id".into()))?)
                .execute(db)
                .await?;
        }
        Ok(out)
    }
    .await;
    held.release().await;
    r
}

/// A finished cell in an ABM table goes back to its record (called by the cell executor).
pub async fn write_back(
    db: &PgPool,
    table: &str,
    row: &str,
    col: &Value,
    display: &str,
    data: &Value,
) -> Result<()> {
    let t: Option<(Option<String>, Value)> =
        sqlx::query_as("select entity_type, brief from tables where id::text = $1")
            .bind(table)
            .fetch_optional(db)
            .await?;
    let Some((et, brief)) = t.filter(|t| is_abm_entity(t.0.as_deref())) else {
        return Ok(());
    };
    let company = brief["abm_company"].as_str().unwrap_or("").to_owned();
    let abm_id: Option<String> =
        sqlx::query_scalar("select data->>'abm_id' from rows where id::text = $1")
            .bind(row)
            .fetch_optional(db)
            .await?
            .flatten();
    let Some(abm_id) = abm_id.filter(|_| !company.is_empty()) else {
        return Ok(());
    };
    let mut value = Map::new();
    value.insert("display".into(), json!(display));
    if let Some(o) = data.as_object() {
        for (k, v) in o {
            if k != "tried" && k != "chain" && !v.is_object() && !v.is_array() {
                value.insert(k.clone(), v.clone());
            }
        }
    }
    value.insert(
        "at".into(),
        json!(js::iso(chrono::Utc::now().timestamp_millis() as f64)),
    );
    value.insert("column".into(), col["name"].clone());
    let value = Value::Object(value);
    let key = js::string(&col["key"]);
    let kind = col["kind"].as_str().unwrap_or("");
    let cfg = &col["config"];
    let mut detail = value.clone();
    detail["title"] = json!(display);
    if et.as_deref() == Some("abm_accounts") {
        let name = if cfg["wtype"] == "company" && !data["name"].is_null() {
            Some(js::string(&data["name"]))
        } else {
            None
        };
        let acc: Option<(String, String)> = sqlx::query_as("update abm_accounts set fields = coalesce(fields, '{}'::jsonb) || jsonb_build_object($3::text, $4::jsonb),
              name = case when coalesce(name, '') = '' and $5::text is not null then $5 else name end
            where id = $1 and company_id = $2 returning id, domain")
            .bind(&abm_id).bind(&company).bind(&key).bind(&value).bind(name).fetch_optional(db).await?;
        let Some((id, domain)) = acc else {
            return Ok(());
        };
        let sk = if kind == "enrichment" {
            match cfg["op"].as_str() {
                Some("hiring.signals") => Some("hiring"),
                Some("signal.funding") => Some("funding"),
                Some("signal.news") => Some("news"),
                _ => None,
            }
        } else {
            None
        };
        if let Some(sk) = sk {
            signals::add_signal(
                db,
                &company,
                signals::NewSignal {
                    account: Some(&id),
                    domain: Some(&domain),
                    person: None,
                    kind: sk,
                    at: None,
                    source: "table",
                    detail,
                    dedupe_key: js::slice(&format!("table:{id}:{sk}:{display}"), 300),
                },
                false,
            )
            .await?;
        }
    } else {
        let email = if kind == "waterfall" && cfg["wtype"].is_null() && !data["email"].is_null() {
            Some(js::string(&data["email"]))
        } else {
            None
        };
        let linkedin = if cfg["wtype"] == "linkedin" && !data["linkedin_url"].is_null() {
            Some(js::string(&data["linkedin_url"]))
        } else {
            None
        };
        let p: Option<(String, String)> = sqlx::query_as("update abm_people set fields = coalesce(fields, '{}'::jsonb) || jsonb_build_object($3::text, $4::jsonb),
              email = coalesce(nullif(email, ''), $5), linkedin = coalesce(nullif(linkedin, ''), $6)
            where id = $1 and company_id = $2 returning id, account_id")
            .bind(&abm_id).bind(&company).bind(&key).bind(&value).bind(email).bind(linkedin).fetch_optional(db).await?;
        let Some((pid, acc)) = p else { return Ok(()) };
        if kind == "enrichment" && cfg["op"] == "signal.job_change" {
            signals::add_signal(
                db,
                &company,
                signals::NewSignal {
                    account: Some(&acc),
                    domain: None,
                    person: Some(&pid),
                    kind: "job_change",
                    at: None,
                    source: "table",
                    detail,
                    dedupe_key: js::slice(&format!("table:{pid}:job_change:{display}"), 300),
                },
                false,
            )
            .await?;
        }
    }
    Ok(())
}

/// The agent a table belongs to, for provider orders: ABM tables use ABM's.
pub async fn agent_of(db: &PgPool, table: &str) -> &'static str {
    let e: Option<Option<String>> =
        sqlx::query_scalar("select entity_type from tables where id::text = $1")
            .bind(table)
            .fetch_optional(db)
            .await
            .unwrap_or(None);
    if is_abm_entity(e.flatten().as_deref()) {
        "abm"
    } else {
        "outbound"
    }
}

/// The ABM company a table belongs to (its brief's `abm_company`).
pub async fn abm_company_of(db: &PgPool, table: &str) -> Result<Option<String>> {
    let b: Option<Value> = sqlx::query_scalar("select brief from tables where id::text = $1")
        .bind(table)
        .fetch_optional(db)
        .await?;
    Ok(b.and_then(|b| b["abm_company"].as_str().map(str::to_owned)))
}
