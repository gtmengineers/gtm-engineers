//! Table tools (Node `pipeline/outbound/tabletools.ts` and `upkeep.ts`): the linked people table, saved views, removing
//! duplicates, comments with @mentions, the read-only share link, table templates, and the columns that re-run when an
//! input changes.

use super::tbl::{cols, cut, js_string, s, truthy, ts};
use super::{Result, say};
use serde_json::{Value, json};
use sqlx::PgPool;

fn trim(x: &str) -> &str {
    crate::toolkit::js::trim(x)
}

// ---- Find people → rows ------------------------------------------------------------------------------------------------------
/// The people table a "Find people" column writes to: made once, named after the source table.
pub async fn child_table(db: &PgPool, ws: &str, parent: &str, col_name: &str) -> Result<String> {
    let name: Option<String> = sqlx::query_scalar("select name from tables where id::text = $1")
        .bind(parent)
        .fetch_optional(db)
        .await?;
    let name = name
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "Table".into());
    let id =
        gtm_engine::tables::create_table(db, ws, &format!("{name} · {col_name}"), "person").await?;
    sqlx::query("update tables set brief = coalesce(brief, '{}'::jsonb) || $2 where id = $1")
        .bind(id)
        .bind(json!({ "parent_table": parent }))
        .execute(db)
        .await?;
    Ok(id.to_string())
}

// ---- Upkeep: columns that re-run when an input they use changes --------------------------------------------------------
pub async fn on_changed(
    db: &PgPool,
    table: &str,
    rows: &[String],
    keys: &[String],
    skip: &[String],
) -> Result<usize> {
    if rows.is_empty() || keys.is_empty() {
        return Ok(0);
    }
    let deps: Vec<String> = sqlx::query_scalar("select key from columns where table_id::text = $1 and (config->>'rerun_on_change')::boolean is true and depends_on && $2::text[] and not (key = any($3))")
        .bind(table).bind(keys).bind(skip).fetch_all(db).await?;
    if deps.is_empty() {
        return Ok(0);
    }
    let keep: Option<Option<bool>> = sqlx::query_scalar(
        "select (brief->>'keep_results')::boolean from tables where id::text = $1",
    )
    .bind(table)
    .fetch_optional(db)
    .await?;
    if keep.flatten() == Some(true) {
        let mut n = 0;
        for d in &deps {
            let open: Vec<String> = sqlx::query_scalar("select r.id::text from rows r left join cells c on c.row_id = r.id and c.column_id = (select id from columns where table_id::text = $1 and key = $2) where r.id::text = any($3) and coalesce(c.status, 'empty') <> 'done'")
                .bind(table).bind(d).bind(rows).fetch_all(db).await?;
            if !open.is_empty() {
                super::tbl::run(db, table, std::slice::from_ref(d), "auto", Some(&open)).await?;
                n += 1;
            }
        }
        return Ok(n);
    }
    super::tbl::run(db, table, &deps, "auto", Some(rows)).await?;
    Ok(deps.len())
}
/// A cell's earlier values, newest first.
pub async fn cell_history(db: &PgPool, row: &str, column: uuid::Uuid) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(&format!("select jsonb_build_object('display', value->>'display', 'replaced_at', {}) from cell_history where row_id::text = $1 and column_id = $2 order by replaced_at desc limit 20", ts("replaced_at")))
        .bind(row).bind(column).fetch_all(db).await?)
}

// ---- Saved views ---------------------------------------------------------------------------------------------------------------
pub async fn list_views(db: &PgPool, table: &str) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(&format!("select jsonb_build_object('id', id, 'name', name, 'spec', spec, 'created_by', created_by, 'created_at', {}) from table_views where table_id::text = $1 order by created_at", ts("created_at")))
        .bind(table).fetch_all(db).await?)
}
pub async fn save_view(
    db: &PgPool,
    table: &str,
    name: &Value,
    spec: &Value,
    by: &str,
    id: Option<&str>,
) -> Result<Value> {
    let n = cut(trim(&s(name)), 60);
    if n.is_empty() {
        return say("Name the view");
    }
    let take = |v: &Value, k: usize| {
        json!(
            v.as_array()
                .map(|a| a.iter().take(k).cloned().collect::<Vec<_>>())
                .unwrap_or_default()
        )
    };
    let clean = json!({ "filters": take(&spec["filters"], 20), "sort": spec["sort"], "hidden": take(&spec["hidden"], 200) });
    let out: Option<Value> = match id {
        Some(id) => sqlx::query_scalar("update table_views set name = $3, spec = $4 where id::text = $1 and table_id::text = $2 returning jsonb_build_object('id', id, 'name', name, 'spec', spec)")
            .bind(id).bind(table).bind(&n).bind(&clean).fetch_optional(db).await?,
        None => Some(sqlx::query_scalar("insert into table_views (table_id, name, spec, created_by) values ($1::uuid,$2,$3,$4) returning jsonb_build_object('id', id, 'name', name, 'spec', spec)")
            .bind(table).bind(&n).bind(&clean).bind(by).fetch_one(db).await?),
    };
    out.ok_or_else(|| super::Error::Say("Expected a row, got none".into()))
}
pub async fn delete_view(db: &PgPool, table: &str, id: &str) -> Result<()> {
    sqlx::query("delete from table_views where id::text = $1 and table_id::text = $2")
        .bind(id)
        .bind(table)
        .execute(db)
        .await?;
    Ok(())
}

// ---- Remove duplicates ---------------------------------------------------------------------------------------------------------
pub async fn dedupe(
    db: &PgPool,
    table: &str,
    keys: &[String],
    keep: &str,
    dry: bool,
) -> Result<Value> {
    if keys.is_empty() {
        return say("Pick the columns that make two rows the same");
    }
    #[allow(clippy::type_complexity)]
    let cells: Vec<(String, i64, Option<String>, Option<String>, Option<String>)> = sqlx::query_as("select r.id::text, r.position::int8, col.key, c.status, c.value->>'display' from rows r left join cells c on c.row_id = r.id left join columns col on col.id = c.column_id where r.table_id::text = $1")
        .bind(table).fetch_all(db).await?;
    struct R {
        id: String,
        pos: i64,
        vals: std::collections::HashMap<String, String>,
        filled: i64,
    }
    let mut rows: Vec<R> = vec![];
    let mut at: std::collections::HashMap<String, usize> = Default::default();
    for (id, pos, key, status, v) in cells {
        let i = *at.entry(id.clone()).or_insert_with(|| {
            rows.push(R {
                id: id.clone(),
                pos,
                vals: Default::default(),
                filled: 0,
            });
            rows.len() - 1
        });
        if let Some(k) = key {
            let v = v.unwrap_or_default();
            if status.as_deref() == Some("done") && !trim(&v).is_empty() {
                rows[i].filled += 1;
            }
            rows[i].vals.insert(k, v);
        }
    }
    let ws = regex::Regex::new(r"\s+").expect("re");
    let mut groups: Vec<(String, Vec<usize>)> = vec![];
    for (i, r) in rows.iter().enumerate() {
        let parts: Vec<String> = keys
            .iter()
            .map(|k| {
                ws.replace_all(
                    &trim(r.vals.get(k).map_or("", String::as_str)).to_lowercase(),
                    " ",
                )
                .to_string()
            })
            .collect();
        if parts.iter().any(String::is_empty) {
            continue;
        }
        let k = parts.join("|");
        match groups.iter_mut().find(|g| g.0 == k) {
            Some(g) => g.1.push(i),
            None => groups.push((k, vec![i])),
        }
    }
    let mut drop: Vec<String> = vec![];
    let mut with = 0;
    for (_, g) in groups {
        if g.len() < 2 {
            continue;
        }
        with += 1;
        let mut sorted = g.clone();
        sorted.sort_by(|a, b| {
            let (a, b) = (&rows[*a], &rows[*b]);
            if keep == "complete" {
                b.filled.cmp(&a.filled).then(a.pos.cmp(&b.pos))
            } else {
                a.pos.cmp(&b.pos)
            }
        });
        drop.extend(sorted.iter().skip(1).map(|i| rows[*i].id.clone()));
    }
    if !dry && !drop.is_empty() {
        sqlx::query("delete from rows where table_id::text = $1 and id::text = any($2)")
            .bind(table)
            .bind(&drop)
            .execute(db)
            .await?;
    }
    Ok(
        json!({ "duplicates": drop.len(), "groups": with, "removed": if dry { 0 } else { drop.len() } }),
    )
}

// ---- Comments with @mentions -------------------------------------------------------------------------
/// "@dana" or "@dana@kestrel.com" in the text: who it's for.
pub fn mentions_in(body: &str) -> Vec<String> {
    let re = regex::Regex::new(r"@([\w.+-]+(?:@[\w-]+\.[\w.-]+)?)").expect("re");
    let mut out: Vec<String> = vec![];
    for m in re.find_iter(body) {
        let x = m.as_str()[1..].to_lowercase();
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}
fn comment_json() -> String {
    format!(
        "jsonb_build_object('id', id, 'row_id', row_id, 'column_key', column_key, 'author', author, 'body', body, 'mentions', mentions, 'created_at', {})",
        ts("created_at")
    )
}
pub async fn add_comment(
    db: &PgPool,
    table: &str,
    row: &str,
    column_key: Option<&str>,
    author: &str,
    body: &Value,
) -> Result<Value> {
    let text = cut(trim(&s(body)), 2000);
    if text.is_empty() {
        return say("Write a comment");
    }
    let r: Option<i32> =
        sqlx::query_scalar("select 1 from rows where id::text = $1 and table_id::text = $2")
            .bind(row)
            .bind(table)
            .fetch_optional(db)
            .await?;
    if r.is_none() {
        return say("That row is gone");
    }
    let mentions = mentions_in(&text);
    let mut c: Value = sqlx::query_scalar(&format!("insert into table_comments (table_id, row_id, column_key, author, body, mentions) values ($1::uuid,$2::uuid,$3,$4,$5,$6) returning {}", comment_json()))
        .bind(table).bind(row).bind(column_key).bind(author).bind(&text).bind(&mentions).fetch_one(db).await?;
    let told = if mentions.is_empty() {
        vec![]
    } else {
        notify_mentions(db, table, author, &text, &mentions).await?
    };
    if !told.is_empty() {
        sqlx::query("update table_comments set notified = $2 where id::text = $1")
            .bind(s(&c["id"]))
            .bind(&told)
            .execute(db)
            .await?;
    }
    c["notified"] = json!(told);
    Ok(c)
}

/// Node `sendEmail` (lib/server/email.ts): the install's email server, else Resend; true when it went.
pub async fn send_email(db: &PgPool, to: &[String], subject: &str, text: &str) -> bool {
    crate::b::mail::send_email(db, to, subject, text)
        .await
        .is_ok()
}

async fn notify_mentions(
    db: &PgPool,
    table: &str,
    author: &str,
    body: &str,
    mentions: &[String],
) -> Result<Vec<String>> {
    let t: Option<(String, String)> =
        sqlx::query_as("select workspace_id::text, name from tables where id::text = $1")
            .bind(table)
            .fetch_optional(db)
            .await?;
    let Some((ws, name)) = t else {
        return Ok(vec![]);
    };
    let team: Vec<(String, Option<String>)> =
        sqlx::query_as("select email, name from members where workspace_id::text = $1")
            .bind(&ws)
            .fetch_all(db)
            .await?;
    let mut who: Vec<String> = vec![];
    for m in mentions {
        let hit = team.iter().find(|(e, n)| {
            e == m
                || e.split('@').next() == Some(m.as_str())
                || n.as_deref()
                    .map(|n| {
                        trim(n)
                            .split_whitespace()
                            .next()
                            .unwrap_or("")
                            .to_lowercase()
                    })
                    .as_deref()
                    == Some(m.as_str())
        });
        let e = match hit {
            Some(h) => Some(h.0.clone()),
            None if m.contains('@') => Some(m.clone()),
            None => None,
        };
        if let Some(e) = e
            && !who.contains(&e)
        {
            who.push(e);
        }
    }
    let mut told = vec![];
    let app = std::env::var("APP_URL").unwrap_or_else(|_| "http://localhost:3300".into());
    let msg = format!(
        "{author} mentioned you on “{name}”:\n\n{body}\n\nOpen the table: {app}/outbound/t/{table}"
    );
    // One mention, one email and one Slack message.
    let mention = uuid::Uuid::new_v4().to_string();
    if !who.is_empty() {
        let once = crate::b::mail::Once {
            company: &ws,
            kind: "email.mention",
            target: &mention,
            rev: "1",
            who: gtm_db::effects::Who::approval(None, format!("comment:{author}")),
        };
        let subject = format!("{author} mentioned you on {name}");
        let sent = crate::b::mail::send_once_said(db, &once, &who, &subject, &msg)
            .await
            .is_ok();
        for e in &who {
            told.push(format!(
                "{e} ({})",
                if sent { "email" } else { "email not set up" }
            ));
        }
    }
    if super::settings::is_connected(db, &ws, "slack")
        .await
        .unwrap_or(false)
    {
        let at = mentions
            .iter()
            .map(|m| format!("@{m}"))
            .collect::<Vec<_>>()
            .join(", ");
        if super::replies::slack_once(
            db,
            &ws,
            "outbound.slack.mention",
            &mention,
            "1",
            "#general",
            &format!("{author} mentioned {at} on “{name}”: {body}"),
        )
        .await
        .unwrap_or(false)
        {
            told.push("Slack".into());
        }
    }
    Ok(told)
}
pub async fn comments(db: &PgPool, table: &str, row: &str) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(&format!("select jsonb_build_object('id', id, 'column_key', column_key, 'author', author, 'body', body, 'mentions', mentions, 'notified', notified, 'created_at', {}, 'resolved_at', {}) from table_comments where table_id::text = $1 and row_id::text = $2 order by created_at", ts("created_at"), ts("resolved_at")))
        .bind(table).bind(row).fetch_all(db).await?)
}
pub async fn comment_counts(db: &PgPool, table: &str) -> Result<Value> {
    let rows: Vec<(String, i64)> = sqlx::query_as("select row_id::text, count(*) from table_comments where table_id::text = $1 and resolved_at is null group by row_id")
        .bind(table).fetch_all(db).await?;
    Ok(Value::Object(
        rows.into_iter().map(|(r, n)| (r, json!(n))).collect(),
    ))
}
pub async fn resolve_comment(db: &PgPool, table: &str, id: &str) -> Result<()> {
    sqlx::query(
        "update table_comments set resolved_at = now() where id::text = $1 and table_id::text = $2",
    )
    .bind(id)
    .bind(table)
    .execute(db)
    .await?;
    Ok(())
}

// ---- Read-only share link ------------------------------------------------------------------------------------------------
pub async fn share_link(db: &PgPool, table: &str, by: &str, make: bool) -> Result<Option<String>> {
    if !make {
        sqlx::query("delete from table_shares where table_id::text = $1")
            .bind(table)
            .execute(db)
            .await?;
        return Ok(None);
    }
    let cur: Option<String> =
        sqlx::query_scalar("select token from table_shares where table_id::text = $1")
            .bind(table)
            .fetch_optional(db)
            .await?;
    if cur.is_some() {
        return Ok(cur);
    }
    use base64::Engine;
    let mut bytes = [0u8; 18];
    getrandom::fill(&mut bytes).map_err(|e| super::Error::Say(e.to_string()))?;
    let token = format!(
        "sh_{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
    );
    sqlx::query("insert into table_shares (table_id, token, created_by) values ($1::uuid,$2,$3)")
        .bind(table)
        .bind(&token)
        .bind(by)
        .execute(db)
        .await?;
    Ok(Some(token))
}
pub async fn current_share(db: &PgPool, table: &str) -> Result<Value> {
    let r: Option<Value> = sqlx::query_scalar(&format!("select jsonb_build_object('token', token, 'created_at', {}) from table_shares where table_id::text = $1", ts("created_at"))).bind(table).fetch_optional(db).await?;
    Ok(r.unwrap_or(Value::Null))
}

// ---- Table templates ------------------------------------------------------------------------------------------------------
pub async fn save_template(
    db: &PgPool,
    ws: &str,
    table: &str,
    name: &Value,
    by: &str,
) -> Result<Value> {
    let n = cut(trim(&s(name)), 80);
    if n.is_empty() {
        return say("Name the template");
    }
    let list: Vec<Value> = cols(db, table)
        .await?
        .into_iter()
        .map(|c| json!({ "key": c.key, "name": c.name, "kind": c.kind, "config": if c.kind == "input" { json!({}) } else { c.config }, "run_condition": c.run_condition }))
        .filter(|c| !(c["kind"] == "enrichment" && truthy(&c["config"]["spawn"])))
        .collect();
    Ok(sqlx::query_scalar("insert into table_templates (workspace_id, name, columns, created_by) values ($1::uuid,$2,$3,$4) returning jsonb_build_object('id', id, 'name', name)")
        .bind(ws).bind(&n).bind(json!(list)).bind(by).fetch_one(db).await?)
}
pub async fn list_templates(db: &PgPool, ws: &str) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(&format!("select jsonb_build_object('id', id, 'name', name, 'columns', jsonb_array_length(columns), 'created_at', {}) from table_templates where workspace_id::text = $1 order by created_at desc", ts("created_at")))
        .bind(ws).fetch_all(db).await?)
}
pub async fn delete_template(db: &PgPool, ws: &str, id: &str) -> Result<()> {
    sqlx::query("delete from table_templates where id::text = $1 and workspace_id::text = $2")
        .bind(id)
        .bind(ws)
        .execute(db)
        .await?;
    Ok(())
}
pub async fn table_from_template(db: &PgPool, ws: &str, id: &str) -> Result<Value> {
    let t: Option<(String, Value)> = sqlx::query_as(
        "select name, columns from table_templates where id::text = $1 and workspace_id::text = $2",
    )
    .bind(id)
    .bind(ws)
    .fetch_optional(db)
    .await?;
    let Some((name, columns)) = t else {
        return say("That template is gone");
    };
    let table = gtm_engine::tables::create_table(db, ws, &name, "imported")
        .await?
        .to_string();
    let columns = match columns {
        Value::String(x) => serde_json::from_str(&x).unwrap_or(Value::Null),
        v => v,
    };
    for c in columns.as_array().into_iter().flatten() {
        gtm_engine::tables::add_column(
            db,
            &table,
            &gtm_engine::tables::ColumnSpec {
                key: s(&c["key"]),
                name: s(&c["name"]),
                kind: s(&c["kind"]),
                config: if c["config"].is_null() {
                    json!({})
                } else {
                    c["config"].clone()
                },
                run_condition: c["run_condition"].as_str().map(str::to_owned),
            },
        )
        .await?;
    }
    Ok(json!({ "table_id": table }))
}
#[allow(dead_code)]
fn _js(v: &Value) -> String {
    js_string(v)
}
