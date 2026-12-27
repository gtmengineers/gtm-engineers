//! Audiences (Node `plays/audiences.ts`): People and Companies records that outlive any one play. Every play run
//! writes back what it learned, and those fields become filters for segments that start the next plays.

use serde_json::{Map, Value, json};
use sqlx::{PgPool, Postgres, QueryBuilder, Row};

pub type Result<T> = std::result::Result<T, sqlx::Error>;

fn norm(s: &str) -> String {
    let s = s.trim().to_lowercase();
    let s = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
        .unwrap_or(&s);
    let s = s.strip_prefix("www.").unwrap_or(s);
    s.split('/').next().unwrap_or("").to_owned()
}

fn present(v: &Value) -> bool {
    !(v.is_null() || v.as_str() == Some(""))
}

pub async fn upsert_record(
    db: &PgPool,
    ws: &str,
    kind: &str,
    key: &str,
    name: Option<&str>,
    fields: &Map<String, Value>,
) -> Result<(String, bool)> {
    let clean: Map<String, Value> = fields
        .iter()
        .filter(|(_, v)| present(v))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let key = if kind == "company" {
        norm(key)
    } else {
        key.trim().to_lowercase()
    };
    let r = sqlx::query(
        "insert into entities (workspace_id, kind, key, name, attrs) values ($1::uuid, $2, $3, $4, $5)
         on conflict (workspace_id, kind, key) do update set name = coalesce(excluded.name, entities.name), attrs = entities.attrs || excluded.attrs, updated_at = now()
         returning id::text as id, (xmax = 0) as inserted",
    )
    .bind(ws)
    .bind(kind)
    .bind(key)
    .bind(name)
    .bind(Value::Object(clean))
    .fetch_one(db)
    .await?;
    Ok((r.get("id"), r.get("inserted")))
}

/// Field names as a person reads them.
pub fn field_label(k: &str) -> String {
    let s = k.replace('_', " ");
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

fn text_of(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// `and …` conditions for the filters (the field name is always a bound value).
fn push_where(b: &mut QueryBuilder<'_, Postgres>, filters: &[Value]) {
    for f in filters {
        let field = f["field"].as_str().unwrap_or("").to_owned();
        let value = &f["value"];
        b.push(" and ");
        let fld = |b: &mut QueryBuilder<'_, Postgres>| {
            b.push("attrs->>").push_bind(field.clone());
        };
        match f["op"].as_str().unwrap_or("is") {
            "exists" => {
                b.push("coalesce(");
                fld(b);
                b.push(", '') <> ''");
            }
            "missing" => {
                b.push("coalesce(");
                fld(b);
                b.push(", '') = ''");
            }
            "contains" => {
                fld(b);
                b.push(" ilike ").push_bind(format!("%{}%", text_of(value)));
            }
            op @ ("gte" | "lte") => {
                let n = match value {
                    Value::Number(n) => n.as_f64(),
                    Value::String(s) => s.trim().parse().ok(),
                    _ => None,
                };
                b.push("(case when ");
                fld(b);
                b.push(" ~ '^-?[0-9.]+$' then (");
                fld(b);
                b.push(")::float end) ")
                    .push(if op == "gte" { ">= " } else { "<= " })
                    .push_bind(n);
            }
            "is_not" => {
                b.push("lower(coalesce(");
                fld(b);
                b.push(", '')) <> ")
                    .push_bind(text_of(value).to_lowercase());
            }
            _ => {
                b.push("lower(coalesce(");
                fld(b);
                b.push(", '')) = ").push_bind(text_of(value).to_lowercase());
            }
        }
    }
}

pub struct Records {
    pub total: i64,
    pub rows: Vec<Value>,
}

pub async fn list_records(
    db: &PgPool,
    ws: &str,
    kind: &str,
    filters: &[Value],
    limit: i64,
) -> Result<Records> {
    let mut b = QueryBuilder::new(
        "select id::text as id, key, name, attrs, updated_at from entities where workspace_id::text = ",
    );
    b.push_bind(ws.to_owned())
        .push(" and kind = ")
        .push_bind(kind.to_owned());
    push_where(&mut b, filters);
    b.push(" order by updated_at desc limit ").push_bind(limit);
    let rows = b.build().fetch_all(db).await?;
    let mut c = QueryBuilder::new("select count(*) from entities where workspace_id::text = ");
    c.push_bind(ws.to_owned())
        .push(" and kind = ")
        .push_bind(kind.to_owned());
    push_where(&mut c, filters);
    let total: i64 = c.build_query_scalar().fetch_one(db).await?;
    let rows = rows
        .iter()
        .map(|r| {
            let at: chrono::DateTime<chrono::Utc> = r.get("updated_at");
            json!({ "id": r.get::<String, _>("id"), "key": r.get::<String, _>("key"), "name": r.get::<Option<String>, _>("name"),
                    "attrs": r.get::<Value, _>("attrs"), "updated_at": at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true) })
        })
        .collect();
    Ok(Records { total, rows })
}

fn segment_json(r: &sqlx::postgres::PgRow) -> Value {
    let at: chrono::DateTime<chrono::Utc> = r.get("created_at");
    json!({ "id": r.get::<String, _>("id"), "workspace_id": r.get::<String, _>("workspace_id"), "kind": r.get::<String, _>("kind"),
            "name": r.get::<String, _>("name"), "filters": r.get::<Value, _>("filters"), "created_at": at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true) })
}

const SEG: &str = "select id::text as id, workspace_id::text as workspace_id, kind, name, filters, created_at from segments";

pub async fn segment_members(db: &PgPool, segment: &str) -> Result<(Value, Records)> {
    let s = sqlx::query(&format!("{SEG} where id::text = $1"))
        .bind(segment)
        .fetch_one(db)
        .await?;
    let seg = segment_json(&s);
    let filters = seg["filters"].as_array().cloned().unwrap_or_default();
    let r = list_records(
        db,
        seg["workspace_id"].as_str().unwrap_or(""),
        seg["kind"].as_str().unwrap_or(""),
        &filters,
        5000,
    )
    .await?;
    Ok((seg, r))
}

pub async fn list_segments(db: &PgPool, ws: &str) -> Result<Vec<Value>> {
    let segs = sqlx::query(&format!(
        "{SEG} where workspace_id::text = $1 order by kind, created_at"
    ))
    .bind(ws)
    .fetch_all(db)
    .await?;
    let mut out = vec![];
    for s in &segs {
        let mut v = segment_json(s);
        let filters = v["filters"].as_array().cloned().unwrap_or_default();
        v["count"] = json!(
            list_records(db, ws, v["kind"].as_str().unwrap_or(""), &filters, 1)
                .await?
                .total
        );
        out.push(v);
    }
    Ok(out)
}

pub async fn create_segment(
    db: &PgPool,
    ws: &str,
    kind: &str,
    name: &str,
    filters: &Value,
) -> Result<Value> {
    let r = sqlx::query(&format!(
        "with s as (insert into segments (workspace_id, kind, name, filters) values ($1::uuid, $2, $3, $4) returning *) {}",
        SEG.replace("from segments", "from s")
    ))
    .bind(ws)
    .bind(kind)
    .bind(name)
    .bind(filters)
    .fetch_one(db)
    .await?;
    Ok(segment_json(&r))
}

/// A record as a play's input row: the keys the templates reference plus its fields.
pub fn as_input_row(kind: &str, r: &Value) -> Value {
    let a = &r["attrs"];
    let or = |x: &Value, y: &Value| if x.is_null() { y.clone() } else { x.clone() };
    if kind == "company" {
        json!({ "company": or(&or(&r["name"], &a["company"]), &r["key"]), "domain": or(&a["domain"], &r["key"]),
                "employees": a["employees"], "country": a["country"] })
    } else {
        json!({ "full_name": or(&r["name"], &a["full_name"]), "title": a["title"], "company": a["company"], "domain": a["domain"],
                "email": a["email"], "linkedin": a["linkedin"] })
    }
}

/// After a play run: one Companies record per row (by domain) and one People record per contact found (by email,
/// else name@domain). Each step's result is written as a field named after its column.
pub async fn write_back(db: &PgPool, ws: &str, table: &str, play_name: &str) -> Result<(i64, i64)> {
    let cols: Vec<(String, String)> =
        sqlx::query_as("select key, kind from columns where table_id::text = $1 order by position")
            .bind(table)
            .fetch_all(db)
            .await?;
    let cells = sqlx::query(
        "select r.id::text as row_id, col.key, c.value from rows r join cells c on c.row_id = r.id join columns col on col.id = c.column_id
         where r.table_id::text = $1 and c.status = 'done' order by r.position",
    )
    .bind(table)
    .fetch_all(db)
    .await?;
    let mut order: Vec<String> = vec![];
    let mut by_row: std::collections::HashMap<String, Map<String, Value>> = Default::default();
    // Rows with no finished cell still count (Node keeps every row that has any cell).
    let all: Vec<String> = sqlx::query_scalar("select r.id::text from rows r where r.table_id::text = $1 and exists (select 1 from cells c where c.row_id = r.id) order by r.position")
        .bind(table)
        .fetch_all(db)
        .await?;
    for id in all {
        by_row.entry(id.clone()).or_default();
        order.push(id);
    }
    for c in &cells {
        let v: Value = c.get("value");
        by_row
            .entry(c.get("row_id"))
            .or_default()
            .insert(c.get("key"), v);
    }
    let at = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let (mut companies, mut people) = (0, 0);
    for id in &order {
        let m = &by_row[id];
        let v = |k: &str| {
            m.get(k)
                .map(|x| x["display"].clone())
                .filter(|d| !d.is_null())
        };
        let domain = v("domain");
        let mut fields = Map::new();
        fields.insert("last_play".into(), json!(play_name));
        fields.insert("last_play_at".into(), json!(at));
        let mut contact: Option<Value> = None;
        let mut email: Option<Value> = None;
        for (key, kind) in &cols {
            let Some(x) = m.get(key) else { continue };
            let d = &x["data"];
            match kind.as_str() {
                "input" => {
                    fields.insert(key.clone(), x["display"].clone());
                }
                "judge" => {
                    fields.insert(key.clone(), d["verdict"].clone());
                    fields.insert(format!("{key}_score"), d["probability"].clone());
                }
                "branch" => {
                    fields.insert(key.clone(), d["label"].clone());
                }
                "waterfall" if present(&d["email"]) => {
                    email = Some(d["email"].clone());
                    let status = if d["verified"] == "valid" {
                        "verified"
                    } else if present(&d["verified"]) {
                        "risky"
                    } else {
                        "found"
                    };
                    fields.insert("email_status".into(), json!(status));
                    let tried: Vec<String> = d["tried"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|t| t.as_str())
                        .filter(|t| !t.starts_with("verify"))
                        .map(str::to_owned)
                        .collect();
                    fields.insert("email_sources".into(), json!(tried.join(", ")));
                }
                "enrichment" if present(&d["name"]) && present(&d["title"]) => {
                    contact = Some(d.clone())
                }
                _ => {
                    fields.insert(key.clone(), x["display"].clone());
                }
            }
        }
        if let Some(domain) = domain
            .as_ref()
            .filter(|_| cols.iter().any(|(k, _)| k == "domain"))
        {
            let mut cf = fields.clone();
            cf.remove("first_line");
            cf.insert("domain".into(), domain.clone());
            upsert_record(
                db,
                ws,
                "company",
                &text_of(domain),
                v("company").as_ref().and_then(Value::as_str),
                &cf,
            )
            .await?;
            companies += 1;
        }
        let person = contact
            .as_ref()
            .map(|c| c["name"].clone())
            .filter(present)
            .or_else(|| v("full_name"));
        if let Some(person) = person.filter(present) {
            let name = text_of(&person);
            let key = email.clone().or_else(|| v("email")).map_or_else(
                || {
                    format!(
                        "{name}@{}",
                        domain.as_ref().map_or("unknown".into(), text_of)
                    )
                },
                |e| text_of(&e),
            );
            let mut pf = Map::new();
            pf.insert("full_name".into(), person.clone());
            pf.insert(
                "title".into(),
                contact
                    .as_ref()
                    .map(|c| c["title"].clone())
                    .filter(present)
                    .or_else(|| v("title"))
                    .unwrap_or(Value::Null),
            );
            pf.insert("company".into(), v("company").unwrap_or(Value::Null));
            pf.insert("domain".into(), domain.clone().unwrap_or(Value::Null));
            pf.insert(
                "email".into(),
                email.clone().or_else(|| v("email")).unwrap_or(Value::Null),
            );
            pf.insert(
                "linkedin".into(),
                contact
                    .as_ref()
                    .map(|c| c["linkedin"].clone())
                    .filter(present)
                    .or_else(|| v("linkedin"))
                    .unwrap_or(Value::Null),
            );
            for (k, val) in &fields {
                if !["company", "domain", "employees", "country"].contains(&k.as_str()) {
                    pf.insert(k.clone(), val.clone());
                }
            }
            upsert_record(db, ws, "person", &key, Some(&name), &pf).await?;
            people += 1;
        }
    }
    Ok((companies, people))
}
