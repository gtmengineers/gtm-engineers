//! Building plays step by step (Node `outbound/builder.ts`): edits checked before saving, saved steps, export and
//! import, CSV out, and the client's own API keys for API-call steps.

use super::engine::{Error, Result, get_play};
use gtm_engine::{tables, template};
use serde_json::{Map, Value, json};
use sqlx::{PgPool, Row};

fn base(entity: &str) -> &'static [&'static str] {
    match entity {
        "company" => &["company", "domain", "employees", "country"],
        "person" => &[
            "full_name",
            "title",
            "company",
            "domain",
            "email",
            "linkedin",
        ],
        _ => &[],
    }
}
fn say<T>(s: impl Into<String>) -> Result<T> {
    Err(Error::Say(s.into()))
}
fn key_ok(k: &str) -> bool {
    let b = k.as_bytes();
    !b.is_empty()
        && b.len() <= 41
        && b[0].is_ascii_lowercase()
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_')
}

/// Every step's settings are valid and it only uses columns that exist before it (inputs, or earlier steps).
pub fn check_spec(spec: &Value, extra: &[String]) -> Vec<String> {
    let mut known: Vec<String> = base(spec["entity"].as_str().unwrap_or(""))
        .iter()
        .map(|s| (*s).to_owned())
        .chain(extra.iter().cloned())
        .collect();
    let mut problems = vec![];
    for s in spec["columns"].as_array().into_iter().flatten() {
        let key = s["key"].as_str().unwrap_or("").to_owned();
        let kind = s["kind"].as_str().unwrap_or("");
        if !key_ok(&key) {
            problems.push(format!(
                "{key}: keys are lowercase letters, digits and underscores"
            ));
        }
        if known.contains(&key) {
            problems.push(format!("{key}: already used"));
        }
        if let Err(e) = tables::validate_column_config(kind, &s["config"]) {
            problems.push(format!(
                "{key}: {}",
                e.to_string().trim_start_matches("Bad input: ")
            ));
        }
        let missing: Vec<String> =
            template::step_refs(kind, &s["config"], s["run_condition"].as_str())
                .into_iter()
                .filter(|r| !known.contains(r))
                .collect();
        if !missing.is_empty() {
            let verb = if missing.len() > 1 {
                "don't"
            } else {
                "doesn't"
            };
            problems.push(format!(
                "{key}: uses {}, which {verb} exist before this step",
                missing.join(", ")
            ));
        }
        known.push(key);
    }
    for d in spec["destinations"].as_array().into_iter().flatten() {
        let missing: Vec<String> = template::refs_in(&json!(d["when"].as_str().unwrap_or("")))
            .into_iter()
            .filter(|r| !known.contains(r))
            .collect();
        if !missing.is_empty() {
            problems.push(format!(
                "{}: uses {}",
                d["label"].as_str().unwrap_or(""),
                missing.join(", ")
            ));
        }
    }
    problems
}

/// The draft's spec, or an empty one of the template's kind.
pub async fn draft_spec(db: &PgPool, play: &str) -> Result<(Value, Value)> {
    let p = get_play(db, play).await?;
    let spec = if p["spec"]["columns"].is_array() {
        p["spec"].clone()
    } else {
        let entity = super::templates::get(p["template"].as_str().unwrap_or(""))
            .map_or("company", |t| t.entity.as_str())
            .to_owned();
        json!({ "entity": entity, "source": { "type": "input" }, "columns": [], "writeback": true, "destinations": [] })
    };
    Ok((p, spec))
}

pub async fn save_spec(db: &PgPool, play: &str, spec: &Value, extra: &[String]) -> Result<Value> {
    let problems = check_spec(spec, extra);
    if !problems.is_empty() {
        return say(format!("Not saved: {}", problems.join("; ")));
    }
    sqlx::query("update plays set spec = $2, updated_at = now() where id::text = $1")
        .bind(play)
        .bind(spec)
        .execute(db)
        .await?;
    Ok(spec.clone())
}

pub async fn edit_steps(
    db: &PgPool,
    play: &str,
    edit: impl FnOnce(Vec<Value>) -> Result<Vec<Value>>,
    extra: &[String],
) -> Result<Value> {
    let (_, mut spec) = draft_spec(db, play).await?;
    let cols = spec["columns"].as_array().cloned().unwrap_or_default();
    spec["columns"] = Value::Array(edit(cols)?);
    save_spec(db, play, &spec, extra).await
}

/// A blank play (template "custom"): the builder adds the steps.
pub async fn create_custom_play(db: &PgPool, ws: &str, name: &str, entity: &str) -> Result<String> {
    let spec = json!({ "entity": entity, "source": { "type": "input" }, "columns": [], "writeback": true, "destinations": [] });
    Ok(sqlx::query_scalar("insert into plays (workspace_id, name, template, trigger, spec) values ($1::uuid, $2, 'custom', '{\"type\":\"manual\"}', $3) returning id::text")
        .bind(ws)
        .bind(name)
        .bind(spec)
        .fetch_one(db)
        .await?)
}

// ---- Saved steps ----------------------------------------------------------------------------------------------------
pub async fn save_function(
    db: &PgPool,
    name: &str,
    description: Option<&str>,
    step: &Value,
    operator: Option<&str>,
) -> Result<Value> {
    let mut rest = step.as_object().cloned().unwrap_or_default();
    rest.remove("key");
    // Who saved it (the builder's operator), so Saved steps says who made each one.
    let r = sqlx::query("insert into functions (name, description, step, created_by) values ($1, $2, $3, $4::uuid) returning id::text, name")
        .bind(name)
        .bind(description)
        .bind(Value::Object(rest))
        .bind(operator)
        .fetch_one(db)
        .await?;
    Ok(json!({ "id": r.get::<String, _>("id"), "name": r.get::<String, _>("name") }))
}
pub async fn list_functions(db: &PgPool) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(
        "select jsonb_build_object('id', f.id, 'name', f.name, 'description', f.description, 'kind', f.step->>'kind', 'by', o.name, 'created_at', f.created_at)
           from functions f left join operators o on o.id = f.created_by order by f.created_at desc",
    )
    .fetch_all(db)
    .await?)
}
pub async fn get_function(db: &PgPool, id: &str) -> Result<Value> {
    let f: Option<Value> = sqlx::query_scalar("select step from functions where id::text = $1")
        .bind(id)
        .fetch_optional(db)
        .await?;
    f.map_or_else(|| say("No such saved step"), Ok)
}

// ---- Export and import ----------------------------------------------------------------------------------------------
pub async fn export_play(db: &PgPool, play: &str) -> Result<Value> {
    let p = get_play(db, play).await?;
    Ok(
        json!({ "format": "outbound-play/1", "name": p["name"], "template": p["template"], "trigger": p["trigger"], "spec": p["spec"], "live_version": p["version"], "live_spec": p["live_spec"] }),
    )
}

pub async fn import_play(db: &PgPool, ws: &str, doc: &Value) -> Result<Value> {
    if doc["format"] != "outbound-play/1" || !doc["spec"]["columns"].is_array() {
        return say("Not an exported play (format outbound-play/1)");
    }
    let problems = check_spec(&doc["spec"], &[]);
    if !problems.is_empty() {
        return say(format!("Not imported: {}", problems.join("; ")));
    }
    let mut trigger = doc["trigger"].as_object().cloned().unwrap_or_default();
    trigger.remove("segment_id"); // segments belong to the old client
    let template = doc["template"]
        .as_str()
        .filter(|t| !t.is_empty() && *t != "visitors")
        .unwrap_or("custom");
    let r = sqlx::query("insert into plays (workspace_id, name, template, trigger, spec) values ($1::uuid, $2, $3, $4, $5) returning id::text, name")
        .bind(ws)
        .bind(format!("{} (imported)", doc["name"].as_str().unwrap_or("")))
        .bind(template)
        .bind(Value::Object(trigger))
        .bind(&doc["spec"])
        .fetch_one(db)
        .await?;
    Ok(json!({ "id": r.get::<String, _>("id"), "name": r.get::<String, _>("name") }))
}

fn cell(v: &Value) -> String {
    let t = match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    if t.contains([',', '"', '\n']) {
        format!("\"{}\"", t.replace('"', "\"\""))
    } else {
        t
    }
}

/// A run's rows: each done cell's email (if any) or display text; others empty.
pub async fn export_rows(db: &PgPool, table: &str, format: &str) -> Result<String> {
    let v = tables::table_view(db, table, 0, 50_000, None)
        .await
        .map_err(|e| Error::Say(e.to_string()))?;
    let cols = v["columns"].as_array().cloned().unwrap_or_default();
    let rows: Vec<Map<String, Value>> = v["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            cols.iter()
                .map(|c| {
                    let k = c["key"].as_str().unwrap_or("").to_owned();
                    let x = &r["cells"][&k];
                    let val = if x["status"] == "done" {
                        let e = &x["data"]["email"];
                        if e.is_null() {
                            x["display"].clone()
                        } else {
                            e.clone()
                        }
                    } else {
                        json!("")
                    };
                    (k, val)
                })
                .collect()
        })
        .collect();
    if format == "json" {
        return Ok(serde_json::to_string(&rows).unwrap_or_default());
    }
    let mut out = vec![
        cols.iter()
            .map(|c| cell(&c["name"]))
            .collect::<Vec<_>>()
            .join(","),
    ];
    for r in &rows {
        out.push(
            cols.iter()
                .map(|c| {
                    cell(
                        r.get(c["key"].as_str().unwrap_or(""))
                            .unwrap_or(&Value::Null),
                    )
                })
                .collect::<Vec<_>>()
                .join(","),
        );
    }
    Ok(out.join("\n"))
}

pub async fn export_audience(db: &PgPool, ws: &str, kind: &str) -> Result<String> {
    let rows = sqlx::query("select key, name, attrs from entities where workspace_id::text = $1 and kind = $2 order by updated_at desc").bind(ws).bind(kind).fetch_all(db).await?;
    let mut fields: Vec<String> = rows
        .iter()
        .flat_map(|r| {
            r.get::<Option<Value>, _>("attrs")
                .and_then(|a| a.as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()))
                .unwrap_or_default()
        })
        .collect();
    fields.sort();
    fields.dedup();
    let mut out = vec![
        ["key".to_owned(), "name".to_owned()]
            .into_iter()
            .chain(fields.iter().cloned())
            .collect::<Vec<_>>()
            .join(","),
    ];
    for r in rows {
        let attrs: Value = r.get::<Option<Value>, _>("attrs").unwrap_or(Value::Null);
        let mut line = vec![
            cell(&json!(r.get::<Option<String>, _>("key"))),
            cell(&json!(r.get::<Option<String>, _>("name"))),
        ];
        line.extend(fields.iter().map(|f| cell(&attrs[f])));
        out.push(line.join(","));
    }
    Ok(out.join("\n"))
}

pub async fn set_secret(db: &PgPool, ws: &str, name: &str, value: &str) -> Result<Value> {
    let b = name.as_bytes();
    if b.is_empty()
        || b.len() > 41
        || !b[0].is_ascii_uppercase()
        || !b
            .iter()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == b'_')
    {
        return say("Secret names are UPPER_CASE, e.g. HUBSPOT_KEY");
    }
    gtm_connections::keys::secrets::put(db, ws, name, Some(value)).await?;
    Ok(json!({ "saved": name, "use_as": format!("{{{{secret.{name}}}}}") }))
}
