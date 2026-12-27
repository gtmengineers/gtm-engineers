//! A tool's results as Outbound tables, sources and columns (Node tools/to-table.ts).
use super::{ToolError, get, js, runs, things};
use crate::outbound::{columns, finding, tableio};
use gtm_engine::tables::{self, ColumnSpec};
use gtm_providers::Providers;
use regex::Regex;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex, Weak},
};

type Result<T> = std::result::Result<T, ToolError>;
fn internal(e: impl std::fmt::Display) -> ToolError {
    ToolError::new(500, e.to_string())
}
fn spec(key: &str, name: &str, kind: &str, config: Value) -> ColumnSpec {
    ColumnSpec {
        key: key.into(),
        name: name.into(),
        kind: kind.into(),
        config,
        run_condition: None,
    }
}
pub fn same_on(kind: &str) -> Option<&'static str> {
    match kind {
        "person" | "engager" => Some("linkedin"),
        "company" => Some("domain"),
        "post" | "ad" | "video" | "page" | "job" | "article" | "episode" | "paper" => Some("url"),
        "keyword" => Some("keyword"),
        "place" => Some("phone"),
        _ => None,
    }
}
fn entity(kind: &str) -> &str {
    match kind {
        "person" | "engager" => "person",
        "company" | "place" | "event" | "job" | "tech" => "company",
        _ => kind,
    }
}
pub async fn prepare_table(
    db: &PgPool,
    ws: &str,
    name: &str,
    kind: &str,
    brief: &Value,
) -> Result<String> {
    let id = tables::create_table(db, ws, &js::slice(name, 120), entity(kind))
        .await
        .map_err(internal)?
        .to_string();
    let have = tables::get_columns(db, &id).await.map_err(internal)?;
    let mut cols = things::columns(kind).to_vec();
    if kind == "engager" {
        cols.push(("engagements".into(), "Times engaged".into()));
    }
    for (key, label) in cols {
        if have.iter().any(|c| c.key == key) {
            sqlx::query("update columns set name = $3 where table_id::text = $1 and key = $2")
                .bind(&id)
                .bind(&key)
                .bind(&label)
                .execute(db)
                .await
                .map_err(internal)?;
        } else {
            tables::add_column(db, &id, &spec(&key, &label, "input", json!({})))
                .await
                .map_err(internal)?;
        }
    }
    let mut brief = brief.as_object().cloned().unwrap_or_default();
    brief.insert("things".into(), json!(kind));
    if let Some(key) = same_on(kind) {
        brief.insert("dedupe_key".into(), json!(key));
    }
    sqlx::query("update tables set brief = coalesce(brief, '{}'::jsonb) || $2 where id::text = $1")
        .bind(&id)
        .bind(json!(brief))
        .execute(db)
        .await
        .map_err(internal)?;
    let rec = match kind {
        "person" | "engager" => Some("person"),
        _ if entity(kind) == "company" => Some("company"),
        _ => None,
    };
    if let Some(rec) = rec {
        let _ = finding::record_table(db, ws, rec).await;
        let target: Option<String> = sqlx::query_scalar("select id::text from tables where workspace_id::text = $1 and entity_type = $2 order by created_at limit 1").bind(ws).bind(format!("records_{rec}")).fetch_optional(db).await.map_err(internal)?;
        if let Some(target) = target {
            let (key, name, there) = if rec == "person" {
                ("linkedin", "Already in People", "In People")
            } else {
                ("domain", "Already in Accounts", "In Accounts")
            };
            tables::add_column(db, &id, &spec("yours", name, "link", json!({ "table_id": target, "match": format!("{{{{{key}}}}}"), "there": key, "take": "__count", "say": ["New", there], "auto_run": true }))).await.map_err(internal)?;
        }
    }
    Ok(id)
}

#[derive(Default)]
pub struct TableOptions<'a> {
    pub every: Option<&'a str>,
    pub table_id: Option<&'a str>,
    pub name: Option<&'a str>,
    pub who: Option<&'a str>,
}
pub async fn tool_to_table(
    db: &PgPool,
    data: Option<&Providers>,
    ws: &str,
    tool_id: &str,
    input: &Value,
    o: TableOptions<'_>,
) -> Result<Value> {
    let t = get(tool_id)?;
    // A live app never fills a table with sample rows: it says a data key is needed.
    if gtm_providers::app_live() && !data.is_some_and(|p| p.data_connected_for(ws)) {
        return Err(super::runs::needs_data_key());
    }
    let kind = things::kind_of(tool_id);
    let what = things::first_text(input);
    let what = Regex::new(r"^https?://(www\.)?")
        .expect("re")
        .replace(&what, "");
    let what = js::slice(&what, 60);
    let name = o
        .name
        .map(js::trim)
        .filter(|n| !n.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            format!(
                "{}{}",
                t.name,
                if what.is_empty() {
                    String::new()
                } else {
                    format!(": {what}")
                }
            )
        });
    let table = match o.table_id.filter(|s| !s.is_empty()) {
        Some(id) => id.to_string(),
        None => prepare_table(db, ws, &name, kind, &json!({"tool":tool_id})).await?,
    };
    super::request(t, input)?;
    let every = o.every.unwrap_or("once");
    let src = tableio::save_source(db, &table, &json!({"kind":"tool","params":{"tool":tool_id,"name":t.name,"input":input,"limit":100},"every":every})).await.map_err(internal)?;
    let run = tableio::run_source(db, data, src["id"].as_str().unwrap_or(""))
        .await
        .map_err(internal)?;
    let rows: Vec<Value> = sqlx::query_scalar(
        "select data from rows where table_id::text = $1 order by position limit 500",
    )
    .bind(&table)
    .fetch_all(db)
    .await
    .map_err(internal)?;
    let mut r = super::sample_run(t, input);
    r.sample = !data.is_some_and(|p| p.data_connected_for(ws));
    r.rows = rows
        .into_iter()
        .map(|v| v.as_object().cloned().unwrap_or_default())
        .collect();
    r.items.clear();
    r.columns.clear();
    r.home = "table".into();
    r.names.clear();
    let _ = runs::save_run(db, ws, o.who, t, input, &r, Some(&table)).await;
    Ok(json!({"tableId":table,"kind":kind,"note":run["note"],"every":every}))
}

/// Patterns are ordered: an exact Domain wins over any other domain-like key.
pub fn feeds_for(tool_id: &str, keys: &[String]) -> Result<Map<String, Value>> {
    let t = get(tool_id)?;
    let rules: &[(&str, &[&str])] = &[
        (
            r"^(domain|company_domain|company_id_or_domain|key|website|target)$",
            &[r"^domain$", "domain", r"^website$", "website"],
        ),
        (
            r"^(linkedin_url|profile_url|url)$",
            &[r"^linkedin(_url)?$", "linkedin", r"^profile_url$"],
        ),
        (r"^email$", &[r"^work_email$", r"^email$", "email"]),
        (r"^(full_name|name)$", &[r"^full_name$", r"^name$"]),
        (
            r"^(company|company_name)$",
            &[r"^company(_name)?$", "company"],
        ),
    ];
    let mut out = Map::new();
    for field in t
        .fields
        .iter()
        .filter(|f| f.key != "limit" && f.key != "country")
    {
        if let Some((_, patterns)) = rules
            .iter()
            .find(|(pattern, _)| Regex::new(pattern).expect("re").is_match(&field.key))
            && let Some(key) = patterns.iter().find_map(|pattern| {
                let re = Regex::new(pattern).expect("re");
                keys.iter().find(|k| re.is_match(k))
            })
        {
            out.insert(field.key.clone(), json!(key));
        }
    }
    Ok(out)
}
fn column_item(tool: &str) -> Option<&'static Value> {
    things::TABLES
        .jobs
        .get(tool)
        .and_then(|j| j["column"].as_str())
        .and_then(columns::item)
}
pub async fn tool_to_column(db: &PgPool, ws: &str, tool_id: &str, table: &str) -> Result<Value> {
    let t = get(tool_id)?;
    let owner: Option<String> =
        sqlx::query_scalar("select workspace_id::text from tables where id::text = $1")
            .bind(table)
            .fetch_optional(db)
            .await
            .map_err(internal)?;
    if owner.as_deref() != Some(ws) {
        return Err(ToolError::bad("That table is gone"));
    }
    let keys: Vec<String> = tables::get_columns(db, table)
        .await
        .map_err(internal)?
        .into_iter()
        .map(|c| c.key)
        .collect();
    if let Some(item) = column_item(tool_id) {
        let options = columns::map_options(db, table).await.map_err(internal)?;
        let mapping = columns::guess_mapping(item, &options);
        let r = columns::add_by_hand(
            db,
            ws,
            table,
            &json!({"item":item["id"],"mapping":mapping,"run":"first10"}),
        )
        .await
        .map_err(internal)?;
        return Ok(json!({"tableId":table,"key":r["key"],"name":r["name"],"ran":r["ran"]}));
    }
    let feeds = feeds_for(tool_id, &keys)?;
    if feeds.is_empty() {
        let label = t
            .fields
            .iter()
            .find(|f| f.key != "limit" && f.key != "country")
            .map_or("matching".into(), |f| f.label.to_lowercase());
        return Err(ToolError::bad(format!(
            "{} needs a {label} column in that table",
            t.name
        )));
    }
    let base = Regex::new("[^a-z0-9]+")
        .expect("re")
        .replace_all(&t.name.to_lowercase(), "_")
        .trim_matches('_')
        .to_string();
    let mut key = js::slice(&base, 30);
    if key.is_empty() {
        key = "tool".into();
    }
    let suffix = Regex::new(r"_\d+$").expect("re");
    let mut n = 2;
    while keys.contains(&key) {
        key = format!("{}_{n}", suffix.replace(&key, ""));
        n += 1;
    }
    let input: Map<String, Value> = feeds
        .into_iter()
        .map(|(k, v)| (k, json!(format!("{{{{{}}}}}", v.as_str().unwrap_or("")))))
        .collect();
    tables::add_column(
        db,
        table,
        &spec(
            &key,
            &t.name,
            "enrichment",
            json!({"op":format!("tool.{tool_id}"),"input":input}),
        ),
    )
    .await
    .map_err(internal)?;
    let r = columns::run_column(db, table, &key, "first10", &[])
        .await
        .unwrap_or_else(|_| json!({"ran":0}));
    Ok(json!({"tableId":table,"key":key,"name":t.name,"ran":r["ran"]}))
}

pub async fn tables_for(db: &PgPool, ws: &str, tool_id: &str) -> Result<Vec<Value>> {
    let item = column_item(tool_id);
    let rows: Vec<(String,String,i32,Vec<String>)> = sqlx::query_as("select id::text, name, row_count, keys from (select t.id, t.name, (select count(*)::int from rows r where r.table_id=t.id) as row_count, array(select key from columns c where c.table_id=t.id) as keys, coalesce(t.opened_at,t.created_at) as at from tables t where t.workspace_id::text=$1 and t.deleted_at is null and t.play_run_id is null and coalesce(t.entity_type,'') not like 'records_%' and (t.brief->>'sandbox_of') is null) x where row_count > 0 order by at desc limit 200").bind(ws).fetch_all(db).await.map_err(internal)?;
    let mut out = vec![];
    for (id, name, row_count, keys) in rows {
        let keys: Vec<String> = if let Some(item) = item {
            let options: Vec<Value> = keys.iter().map(|k| json!({"value":k,"label":k})).collect();
            let mapping = columns::guess_mapping(item, &options);
            let required = item["inputs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|i| !js::truthy(&i["optional"]));
            if !required
                .into_iter()
                .all(|i| js::truthy(&mapping[js::string(&i["key"])]))
            {
                continue;
            }
            mapping
                .as_object()
                .into_iter()
                .flatten()
                .map(|(_, v)| js::string(v).split('.').next().unwrap_or("").to_string())
                .collect()
        } else {
            feeds_for(tool_id, &keys)?
                .into_values()
                .map(|v| js::string(&v))
                .collect()
        };
        if keys.is_empty() {
            continue;
        }
        let filled: bool = sqlx::query_scalar("select exists(select 1 from cells c join columns col on col.id=c.column_id where col.table_id::text=$1 and col.key=any($2::text[]) and coalesce(c.value->>'display','') <> '')").bind(&id).bind(&keys).fetch_one(db).await.map_err(internal)?;
        if filled {
            out.push(json!({"id":id,"name":name,"row_count":row_count}));
        }
        if out.len() >= 60 {
            break;
        }
    }
    Ok(out)
}

// Node serializes cells writing into the same child table, including engagement increments.
type ChildLock = tokio::sync::Mutex<()>;
static TURNS: LazyLock<Mutex<HashMap<String, Weak<ChildLock>>>> = LazyLock::new(Mutex::default);
fn child_lock(child: &str) -> Arc<ChildLock> {
    let mut turns = TURNS.lock().unwrap_or_else(|e| e.into_inner());
    turns.retain(|_, v| v.strong_count() > 0);
    if let Some(lock) = turns.get(child).and_then(Weak::upgrade) {
        return lock;
    }
    let lock = Arc::new(ChildLock::new(()));
    turns.insert(child.into(), Arc::downgrade(&lock));
    lock
}
fn norm(v: &Value) -> String {
    let text = if v.is_null() {
        String::new()
    } else {
        js::string(v)
    };
    let text = js::trim(&text).to_lowercase();
    Regex::new(r"^https?://(www\.)?")
        .expect("re")
        .replace(&text, "")
        .trim_end_matches('/')
        .to_string()
}
pub async fn spawn_things(
    db: &PgPool,
    parent_table: &str,
    row: &str,
    child: &str,
    kind: &str,
    items: &[Value],
) -> Result<Value> {
    let lock = child_lock(child);
    let _guard = lock.lock().await;
    let parent = tables::row_values(db, row).await.map_err(internal)?;
    let mut list: Vec<Map<String, Value>> = items
        .iter()
        .filter_map(|v| match v {
            Value::Object(m) => Some(m.clone()),
            Value::Array(a) => Some(
                a.iter()
                    .enumerate()
                    .map(|(i, v)| (i.to_string(), v.clone()))
                    .collect(),
            ),
            _ => None,
        })
        .collect();
    if kind == "engager" {
        list = things::fold_engagers(&list);
    }
    let key = same_on(kind);
    let mut have: HashMap<String, String> = HashMap::new();
    if let Some(key) = key {
        let rows: Vec<(String,Option<String>)> = sqlx::query_as("select c.row_id::text,c.value->>'display' from cells c join columns col on col.id=c.column_id where col.table_id::text=$1 and col.key=$2").bind(child).bind(key).fetch_all(db).await.map_err(internal)?;
        for (row, v) in rows {
            if let Some(v) = v.filter(|v| !v.is_empty()) {
                have.insert(norm(&json!(v)), row);
            }
        }
    }
    let mut fresh = vec![];
    let mut bumped = 0;
    for mut it in list {
        let k = key
            .map(|k| norm(it.get(k).unwrap_or(&Value::Null)))
            .unwrap_or_default();
        if let Some(there) = have.get(&k).filter(|_| !k.is_empty()) {
            if kind == "engager" {
                let v = tables::row_values(db, there).await.map_err(internal)?;
                let number = |v: Option<&Value>| {
                    js::to_number(v.filter(|v| !v.is_null()).unwrap_or(&json!(1)))
                };
                columns::set_cell(
                    db,
                    child,
                    there,
                    "engagements",
                    &js::jnum(number(v.get("engagements")) + number(it.get("engagements"))),
                )
                .await
                .map_err(internal)?;
                if !v.get("said").is_some_and(js::truthy) && it.get("said").is_some_and(js::truthy)
                {
                    columns::set_cell(db, child, there, "said", &it["said"])
                        .await
                        .map_err(internal)?;
                    columns::set_cell(db, child, there, "how", &json!("Commented"))
                        .await
                        .map_err(internal)?;
                }
                bumped += 1;
            }
            continue;
        }
        if !k.is_empty() {
            have.insert(k, "new".into());
        }
        let mut source = it.clone();
        source.insert("parent_table".into(), json!(parent_table));
        source.insert("parent_row".into(), json!(row));
        if kind == "person"
            && !it.get("domain").is_some_and(js::truthy)
            && parent.get("domain").is_some_and(js::truthy)
        {
            if let Some(company) = parent
                .get("company")
                .filter(|v| !v.is_null())
                .or_else(|| parent.get("name"))
            {
                it.insert("company".into(), company.clone());
            }
            it.insert("domain".into(), parent["domain"].clone());
        }
        it.insert("_source".into(), json!(source));
        fresh.push(json!(it));
    }
    if !fresh.is_empty() {
        tables::add_rows(db, child, &fresh, "tool")
            .await
            .map_err(internal)?;
    }
    Ok(json!({"added":fresh.len(),"bumped":bumped}))
}
