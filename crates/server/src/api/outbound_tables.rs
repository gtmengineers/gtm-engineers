//! Outbound's tables, columns, finding and enriching (Node `app/api/outbound/{tables,tables/[id],tables/manage,
//! tableops,columns,rows,cellfile,recordtable,saved,templates,waterfall,enrich,import,search,find,find-accounts,more,
//! listscore,sources,audiences,hooks/table/[token]}`). Same inputs, statuses, keys and messages as Node. Data calls go
//! through the gateway in live mode and are faked in mock mode; customers never see a supplier or a gateway.

use super::outbound::{body, guard, ok};
use super::{Api, error};
use axum::{
    body::Bytes,
    extract::{Multipart, Path, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_areas::outbound::{
    self as ob, Error as ObError, columns as col, finding, search, tableio, tablemeta, tabletools,
    tbl, tsched, wf,
};
use gtm_auth::member::Access;
use serde_json::{Map, Value, json};
use std::collections::HashMap;

type Q = Query<HashMap<String, String>>;

macro_rules! member {
    ($api:expr, $h:expr, $need:expr) => {
        match guard(&$api, &$h, $need).await {
            Ok(m) => m,
            Err(r) => return r,
        }
    };
}
fn say<T>(m: impl Into<String>) -> Result<T, ObError> {
    Err(ObError::Say(m.into()))
}
/// A 400 with the error in words the customer may see (the app's `publicError(e, 400)`).
fn bad(e: impl std::fmt::Display) -> Response {
    super::public::public_error(StatusCode::BAD_REQUEST, &e.to_string())
}
fn reply(r: Result<Value, ObError>) -> Response {
    match r {
        Ok(v) => ok(v),
        Err(e) => bad(e),
    }
}
fn s(v: &Value) -> String {
    tbl::s(v)
}
/// Node `String(x)` (undefined → "undefined").
fn js(v: &Value) -> String {
    tbl::js_string(v)
}
fn truthy(v: &Value) -> bool {
    tbl::truthy(v)
}
/// A POST's level. The app's guard defaults to edit for anything but GET, so even its "read" actions sent by POST
/// (an estimate, a dry dedupe, a comment) need edit: `edit` only says which the route meant.
fn level(_edit: bool) -> Access {
    Access::Edit
}
fn tools_ctx<'a>(api: &'a Api, ws: &str) -> gtm_tools::Ctx<'a> {
    gtm_tools::Ctx {
        db: &api.db,
        workspace_id: ws.to_string(),
        actor: gtm_tools::Actor::Ui,
        builder: false,
        who: None,
    }
}
async fn new_thread(api: &Api, ws: &str, table: &str) -> Result<String, ObError> {
    Ok(gtm_tools::agent::create_thread(&api.db, ws, table).await?)
}
async fn thread_of(api: &Api, ws: &str, table: &str) -> Result<String, ObError> {
    match gtm_engine::report::thread_for_table(&api.db, table)
        .await
        .ok()
        .flatten()
    {
        Some(t) => Ok(t.to_string()),
        None => new_thread(api, ws, table).await,
    }
}
/// `addRows` with Node's after-steps: columns set to run on new rows start, and linked people searches fill.
async fn add_rows(api: &Api, table: &str, rows: &[Value], source: &str) -> Result<usize, ObError> {
    let t0: chrono::DateTime<chrono::Utc> = sqlx::query_scalar("select clock_timestamp()")
        .fetch_one(&api.db)
        .await?;
    let n = gtm_engine::tables::add_rows(&api.db, table, rows, source).await?;
    if n == 0 {
        return Ok(0);
    }
    let cols = tbl::cols(&api.db, table).await?;
    let auto = cols.iter().any(|c| truthy(&c.config["auto_run"]));
    let people = cols.iter().any(|c| truthy(&c.config["people_search"]));
    if auto || people {
        let ids: Vec<String> = sqlx::query_scalar("select id::text from rows where table_id::text = $1 and created_at >= $2 order by position")
            .bind(table)
            .bind(t0)
            .fetch_all(&api.db)
            .await?;
        if auto {
            col::auto_run(&api.db, table, &ids).await?;
        }
        if people
            && let Err(e) =
                search::people_for_new_rows(&api.db, tbl::providers().as_ref(), table, &ids).await
        {
            eprintln!("People search on new rows failed {e}");
        }
    }
    Ok(n)
}

// ---- Tables -------------------------------------------------------------------------------------------------------------
const TABLE_LIST: &str = "select jsonb_build_object('id', t.id, 'name', t.name, 'created_at', {created}, 'sandbox', t.brief->>'sandbox_of', 'favorite', t.favorite, 'opened_at', {opened}, 'deleted_at', {deleted}, 'workbook', t.workbook,
    'last_run', (select {last} from runs u where u.table_id = t.id), 'row_count', (select count(*)::int from rows r where r.table_id = t.id),
    'active', exists (select 1 from cells c where c.table_id = t.id and c.status in ('queued', 'running')),
    'updated_at', (select {upd} from (select greatest(t.created_at, (select max(c.updated_at) from cells c where c.table_id = t.id), (select max(r.created_at) from rows r where r.table_id = t.id)) as g) x),
    'play_id', p.id, 'play_name', p.name, 'test', r.test)
  from tables t left join play_runs r on r.id = t.play_run_id left join plays p on p.id = r.play_id
 where t.workspace_id::text = $1 and coalesce(p.name, '') not in ('Find accounts', 'Find contacts')
   and coalesce(t.entity_type, '') not in ('records_company', 'records_person', 'abm_accounts', 'abm_people') order by t.created_at desc";

/// GET /api/outbound/tables: your own tables, the trash, each play's latest run, and the workbooks.
pub async fn tables_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = member!(api, headers, Access::View);
    let ws = m.company_id.clone();
    let db = &api.db;
    let r: Result<Value, ObError> = async {
        sqlx::query("delete from tables where workspace_id::text = $1 and deleted_at < now() - interval '30 days'").bind(&ws).execute(db).await?;
        let sql = TABLE_LIST
            .replace("{created}", &tbl::ts("t.created_at"))
            .replace("{opened}", &tbl::ts("t.opened_at"))
            .replace("{deleted}", &tbl::ts("t.deleted_at"))
            .replace("{last}", &tbl::ts("max(u.created_at)"))
            .replace("{upd}", &tbl::ts("x.g"));
        let tables: Vec<Value> = sqlx::query_scalar(&sql).bind(&ws).fetch_all(db).await?;
        let own: Vec<&Value> = tables.iter().filter(|t| t["play_id"].is_null() && t["row_count"].as_i64().unwrap_or(0) > 0 && t["deleted_at"].is_null() && !truthy(&t["sandbox"])).collect();
        let trash: Vec<&Value> = tables.iter().filter(|t| t["play_id"].is_null() && !t["deleted_at"].is_null()).collect();
        let mut seen: Vec<String> = vec![];
        let mut runs: Vec<&Value> = vec![];
        for t in &tables {
            if !t["play_id"].is_null() && t["deleted_at"].is_null() && !seen.contains(&s(&t["play_id"])) {
                seen.push(s(&t["play_id"]));
                runs.push(t);
            }
        }
        Ok(json!({ "own": own, "trash": trash, "runs": runs, "workbooks": tablemeta::workbooks(db, &ws).await? }))
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// POST /api/outbound/tables: "Build table" (a new table and its Assistant thread), or `{ draft: true }`.
pub async fn tables_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let ws = m.company_id.clone();
    let b = body(&b);
    let db = &api.db;
    let r: Result<Value, ObError> = async {
        if truthy(&b["draft"]) {
            // The list's ICP: the one picked, none, or the first.
            let icp_id = (!b["icp_id"].is_null()).then(|| s(&b["icp_id"]));
            let icp = if icp_id.as_deref() == Some(ob::icp_pick::NO_ICP) {
                json!({})
            } else {
                ob::icp_pick::resolve_icp(db, &ws, icp_id.as_deref()).await?.map(|i| i["fields"].clone()).filter(|f| !f.is_null()).unwrap_or_else(|| json!({}))
            };
            let t: Option<String> = sqlx::query_scalar("select t.id::text from tables t where t.workspace_id::text = $1 and t.play_run_id is null and t.name = 'Untitled table' and not exists (select 1 from rows r where r.table_id = t.id) order by t.created_at desc limit 1")
                .bind(&ws)
                .fetch_optional(db)
                .await?;
            let id = match t {
                Some(t) => t,
                None => gtm_engine::tables::create_table(db, &ws, "Untitled table", "company").await?.to_string(),
            };
            if truthy(&b["icp_id"]) {
                ob::icp_pick::set_table_icp(db, &id, &s(&b["icp_id"])).await?;
            }
            let thread = thread_of(&api, &ws, &id).await?;
            return Ok(json!({ "table_id": id, "thread_id": thread, "starters": finding::starter_asks(&icp), "icp_ask": finding::icp_ask(&icp) }));
        }
        let id = gtm_engine::tables::create_table(db, &ws, "Untitled table", "company").await?.to_string();
        new_thread(&api, &ws, &id).await?;
        Ok(json!({ "table_id": id }))
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// Node `columnLabels`.
fn column_labels(cols: &[Value]) -> Value {
    let label = |op: &Value| {
        gtm_engine::registry::get_operation(op.as_str().unwrap_or(""))
            .map(|o| o.label.to_string())
            .unwrap_or_default()
    };
    Value::Object(
        cols.iter()
            .map(|c| {
                let l = match c["kind"].as_str().unwrap_or("") {
                    "formula" => "Formula".to_string(),
                    "ai" => "AI writes".into(),
                    "judge" => "AI judges".into(),
                    "enrichment" => label(&c["config"]["op"]),
                    "waterfall" => format!(
                        "{}{}",
                        label(&c["config"]["steps"][0]["op"]),
                        if truthy(&c["config"]["verify"]) {
                            ", verified"
                        } else {
                            ""
                        }
                    ),
                    _ => String::new(),
                };
                (s(&c["key"]), json!(l))
            })
            .collect(),
    )
}

/// GET /api/outbound/tables/{id}: small tables whole, big ones filtered, sorted and paged (`?offset=`).
pub async fn table_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Query(q): Q,
) -> Response {
    let m = member!(api, headers, Access::View);
    let parse = |k: &str| {
        q.get(k)
            .and_then(|v| serde_json::from_str::<Value>(v).ok())
            .unwrap_or(Value::Null)
    };
    let view = if q.contains_key("offset") {
        let offset = q
            .get("offset")
            .and_then(|v| v.trim().parse::<f64>().ok())
            .unwrap_or(0.)
            .max(0.) as i64;
        let limit = q
            .get("limit")
            .map_or(Some(200.), |v| v.trim().parse::<f64>().ok())
            .unwrap_or(f64::NAN);
        let limit = if limit.is_nan() {
            1
        } else {
            limit.clamp(1., 500.) as i64
        };
        let arr = |v: Value| v.as_array().cloned().unwrap_or_default();
        let vq = gtm_engine::tables::ViewQuery {
            filters: arr(parse("filters")),
            sort: Some(parse("sort")).filter(|v| !v.is_null()),
            sorts: arr(parse("sorts")),
            search: Some(q.get("q").cloned().unwrap_or_default()),
            ids: parse("ids").as_array().map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().and_then(|x| uuid::Uuid::parse_str(x).ok()))
                    .collect()
            }),
            archived: Some(q.get("archived").map(String::as_str) == Some("1")),
        };
        gtm_engine::tables::table_view(&api.db, &id, offset, limit, Some(&vq)).await
    } else {
        gtm_engine::tables::table_view(&api.db, &id, 0, 2000, None).await
    };
    let Ok(mut view) = view else {
        return error(StatusCode::NOT_FOUND, "Not found");
    };
    if s(&view["table"]["workspace_id"]) != m.company_id {
        return error(StatusCode::NOT_FOUND, "Not found");
    }
    view["labels"] = column_labels(view["columns"].as_array().map_or(&[][..], |a| a));
    match ob::send::sent_by_row(&api.db, &id).await {
        Ok(sent) => view["sent"] = Value::Object(sent),
        Err(e) => return error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
    ok(view)
}

/// POST /api/outbound/tables/manage: favorite, rename, trash, restore, workbook, purge.
pub async fn manage_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = body(&b);
    let db = &api.db;
    let id = if b["id"].is_null() {
        String::new()
    } else {
        s(&b["id"])
    };
    let t: Option<Option<chrono::DateTime<chrono::Utc>>> = sqlx::query_scalar(
        "select deleted_at from tables where id::text = $1 and workspace_id::text = $2",
    )
    .bind(&id)
    .bind(&m.company_id)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    let Some(deleted) = t else {
        return bad("Unknown table");
    };
    let r: Result<(), ObError> = async {
        match b["action"].as_str().unwrap_or("") {
            "favorite" => {
                sqlx::query("update tables set favorite = $2 where id::text = $1")
                    .bind(&id)
                    .bind(truthy(&b["on"]))
                    .execute(db)
                    .await?;
            }
            "rename" => {
                let n = tbl::cut(
                    gtm_areas::toolkit::js::trim(&if b["name"].is_null() {
                        String::new()
                    } else {
                        s(&b["name"])
                    }),
                    120,
                );
                if n.is_empty() {
                    return say("Name the table");
                }
                sqlx::query("update tables set name = $2 where id::text = $1")
                    .bind(&id)
                    .bind(n)
                    .execute(db)
                    .await?;
            }
            "trash" => {
                let running: Vec<String> = sqlx::query_scalar(
                    "select id::text from runs where table_id::text = $1 and status = 'running'",
                )
                .bind(&id)
                .fetch_all(db)
                .await?;
                for r in running {
                    gtm_engine::runs::cancel_run(db, &r).await?;
                }
                sqlx::query("update tables set deleted_at = now() where id::text = $1")
                    .bind(&id)
                    .execute(db)
                    .await?;
            }
            "restore" => {
                sqlx::query("update tables set deleted_at = null where id::text = $1")
                    .bind(&id)
                    .execute(db)
                    .await?;
            }
            "workbook" => {
                let n = tbl::cut(
                    gtm_areas::toolkit::js::trim(&if b["name"].is_null() {
                        String::new()
                    } else {
                        s(&b["name"])
                    }),
                    80,
                );
                sqlx::query("update tables set workbook = $2 where id::text = $1")
                    .bind(&id)
                    .bind(Some(n).filter(|n| !n.is_empty()))
                    .execute(db)
                    .await?;
            }
            "purge" => {
                if deleted.is_none() {
                    return say("Move it to the trash first");
                }
                sqlx::query("delete from tables where id::text = $1")
                    .bind(&id)
                    .execute(db)
                    .await?;
            }
            _ => return say("Unknown action"),
        }
        Ok(())
    }
    .await;
    match r {
        Ok(()) => ok(json!({ "ok": true })),
        Err(e) => bad(e),
    }
}

// ---- Table tools --------------------------------------------------------------------------------------------------------
/// GET /api/outbound/tableops: views, comment counts, share; a cell's history (`?row=&col=`), a column's values
/// (`?col_values=`), a row's comments (`?comments=`).
pub async fn tableops_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = member!(api, headers, Access::View);
    let db = &api.db;
    let table = q.get("table_id").cloned().unwrap_or_default();
    let get = |k: &str| q.get(k).filter(|v| !v.is_empty()).cloned();
    reply(
        async {
            tbl::own(db, &m.company_id, &table).await?;
            if let Some(row) = get("row") {
                let key = q.get("col").cloned().unwrap_or_else(|| "null".into());
                let c: Option<(uuid::Uuid, String)> = sqlx::query_as("select id, kind from columns where table_id::text = $1 and key = $2").bind(&table).bind(&key).fetch_optional(db).await?;
                let Some((cid, kind)) = c else { return Ok(json!({ "history": [], "cell": null })) };
                let cell: Option<(f64, Option<bool>, Option<Value>, String)> = sqlx::query_as(&format!(
                    "select coalesce(cost_usd, 0)::float8, locked, value->'data'->'chain', {} from cells where row_id::text = $1 and column_id = $2",
                    tbl::ts("updated_at")
                ))
                .bind(&row)
                .bind(cid)
                .fetch_optional(db)
                .await?;
                let cell = cell.map(|(usd, locked, chain, at)| {
                    let finder = chain.as_ref().and_then(Value::as_array).and_then(|a| a.iter().rev().find(|x| !truthy(&x["verify"]) && x["result"] == "found").cloned());
                    let found_by = if kind == "waterfall" { finder.map_or(Value::Null, |f| if f["provider"].is_null() { Value::Null } else { f["provider"].clone() }) } else { Value::Null };
                    json!({ "credits": if usd > 0. { tbl::jnum(tbl::cfu(usd)) } else { json!(0) }, "found_by": found_by, "locked": locked.unwrap_or(false), "at": at })
                });
                return Ok(json!({ "history": tabletools::cell_history(db, &row, cid).await?, "cell": cell }));
            }
            if let Some(k) = get("col_values") {
                return tablemeta::column_values(db, &table, &k, q.get("q").map_or("", String::as_str)).await;
            }
            if let Some(r) = get("comments") {
                return Ok(json!({ "comments": tabletools::comments(db, &table, &r).await? }));
            }
            Ok(json!({ "views": tabletools::list_views(db, &table).await?, "comment_counts": tabletools::comment_counts(db, &table).await?, "share": tabletools::current_share(db, &table).await? }))
        }
        .await,
    )
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().map(js).collect())
        .unwrap_or_default()
}
fn num_or(v: &Value, d: f64) -> f64 {
    if v.is_null() {
        d
    } else {
        gtm_areas::toolkit::js::to_number(v)
    }
}
fn opt_str(v: &Value) -> Option<String> {
    if truthy(v) { Some(js(v)) } else { None }
}

/// POST /api/outbound/tableops: every table tool by `action`.
pub async fn tableops_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let b = body(&b);
    let action = b["action"].as_str().unwrap_or("").to_string();
    let m = member!(
        api,
        headers,
        level(!((action == "dedupe" && truthy(&b["dry"])) || action == "comment"))
    );
    let ws = m.company_id.clone();
    let who = m.user.email.clone();
    let db = &api.db;
    let table = if b["table_id"].is_null() {
        String::new()
    } else {
        s(&b["table_id"])
    };
    reply(
        async {
            tbl::own(db, &ws, &table).await?;
            let t = table.as_str();
            match action.as_str() {
                "view" => tabletools::save_view(db, t, &b["name"], &if b["spec"].is_null() { json!({}) } else { b["spec"].clone() }, &who, b["id"].as_str()).await,
                "delete_view" => tabletools::delete_view(db, t, &js(&b["id"])).await.map(|_| json!({ "ok": true })),
                "comment" => {
                    let ck = opt_str(&b["column_key"]);
                    tabletools::add_comment(db, t, &js(&b["row_id"]), ck.as_deref(), &who, &json!(if b["body"].is_null() { String::new() } else { s(&b["body"]) })).await
                }
                "resolve" => tabletools::resolve_comment(db, t, &js(&b["id"])).await.map(|_| json!({ "ok": true })),
                "share" => Ok(json!({ "token": tabletools::share_link(db, t, &who, truthy(&b["on"])).await? })),
                "template" => tabletools::save_template(db, &ws, t, &json!(if b["name"].is_null() { String::new() } else { s(&b["name"]) }), &who).await,
                "sandbox" => tablemeta::make_sandbox(db, &ws, t, num_or(&b["rows"], 10.), b["pick"] == "random").await,
                "sandbox_add" => {
                    let ids = b["row_ids"].as_array().map(|a| a.iter().map(js).collect());
                    tablemeta::add_test_data(db, &ws, t, num_or(&b["n"], 5.), b["pick"] != "first", ids).await
                }
                "sandbox_diff" => Ok(tablemeta::sandbox_diff(db, &ws, t).await?.0),
                "sandbox_apply" => tablemeta::apply_sandbox(db, &ws, t).await,
                "sandbox_discard" => tablemeta::discard_sandbox(db, &ws, t).await,
                "set_cell" => col::set_cell(db, t, &js(&b["row_id"]), &js(&b["col"]), &b["value"]).await,
                "add_rows" => {
                    if let Some(rows) = b["rows"].as_array() {
                        if rows.len() > 20000 {
                            return say("Up to 20,000 rows at a time");
                        }
                        let rows: Vec<Value> = rows.iter().filter(|r| r.is_object() || r.is_array()).cloned().collect();
                        return Ok(json!({ "added": add_rows(&api, t, &rows, "import").await? }));
                    }
                    let n = num_or(&b["n"], 1.);
                    let n = if n.is_nan() { 1. } else { (n + 0.5).floor().clamp(1., 100.) };
                    let rows = vec![json!({}); n as usize];
                    Ok(json!({ "added": add_rows(&api, t, &rows, "manual").await? }))
                }
                // A Find or imported table into Accounts and People (plays do this on their own when they run).
                "save_records" => {
                    let name: Option<String> = sqlx::query_scalar("select name from tables where id::text = $1").bind(t).fetch_one(db).await?;
                    let name = name.filter(|n| !n.is_empty()).unwrap_or_else(|| "A table".into());
                    let (companies, people) = gtm_areas::plays::audiences::write_back(db, &ws, t, &name).await?;
                    Ok(json!({ "companies": companies, "people": people }))
                }
                "lock" => {
                    let c: Option<uuid::Uuid> = sqlx::query_scalar("select id from columns where table_id::text = $1 and key = $2").bind(t).bind(js(&b["col"])).fetch_optional(db).await?;
                    let Some(c) = c else { return say("That column is gone") };
                    let row: Option<uuid::Uuid> = sqlx::query_scalar("select id from rows where id = $1::uuid and table_id::text = $2").bind(js(&b["row_id"])).bind(t).fetch_optional(db).await?;
                    if row.is_none() {
                        return say("That row is gone");
                    }
                    let locked = truthy(&b["locked"]);
                    sqlx::query("insert into cells (row_id, column_id, table_id, status, locked) values ($1::uuid, $2, $3::uuid, 'empty', $4) on conflict (row_id, column_id) do update set locked = $4")
                        .bind(js(&b["row_id"]))
                        .bind(c)
                        .bind(t)
                        .bind(locked)
                        .execute(db)
                        .await?;
                    Ok(json!({ "locked": locked }))
                }
                // Which ICP the list is for: read it with the ICPs to pick from; set it ("none" = No ICP).
                "icp" | "set_icp" => super::outbound_ops::table_icp_reply(db, &ws, t, (action == "set_icp").then(|| s(&b["icp_id"]))).await,
                "runs" => Ok(json!({ "runs": tablemeta::run_history(db, t, 20).await? })),
                "stop_import" => {
                    sqlx::query("update tables set brief = jsonb_set(brief, '{import,status}', '\"stopped\"') where id::text = $1 and brief->'import'->>'status' = 'running'").bind(t).execute(db).await?;
                    Ok(json!({ "ok": true }))
                }
                "keep_results" => tablemeta::set_keep_results(db, t, truthy(&b["on"])).await,
                "workbook_tabs" => tablemeta::workbook_tabs(db, &ws, t).await,
                "add_sheet" => tablemeta::add_sheet(db, &ws, t).await,
                "move_tabs" => tablemeta::move_tab(db, &ws, &strings(&b["ids"])).await,
                "col_width" => tablemeta::set_column_width(db, t, &js(&b["key"]), if b["width"].is_null() { None } else { Some(gtm_areas::toolkit::js::to_number(&b["width"])) }).await,
                "move_column" => tablemeta::move_column(db, t, &js(&b["key"]), opt_str(&b["before"]).as_deref()).await,
                "move_column_after" => tablemeta::move_column_after(db, t, &js(&b["key"]), &js(&b["after"])).await,
                "move_row" => tablemeta::move_row(db, t, &js(&b["row_id"]), opt_str(&b["before"]).as_deref()).await,
                "stop_column" => tablemeta::stop_column(db, t, &js(&b["key"])).await,
                "settings" => {
                    if truthy(&b["save"]) {
                        tablemeta::save_table_settings(db, t, &b["save"]).await
                    } else {
                        tablemeta::table_settings(db, t).await
                    }
                }
                "schedules" => tsched::list_schedules(db, t).await,
                "schedule" => {
                    let key = opt_str(&b["key"]);
                    let patch = if truthy(&b["clear"]) { Value::Null } else if b["patch"].is_null() { json!({}) } else { b["patch"].clone() };
                    tsched::set_schedule(db, t, key.as_deref(), &patch).await
                }
                "schedule_run" => tsched::run_schedule_now(db, t, opt_str(&b["key"]).as_deref()).await,
                "archive_rows" => {
                    let ids: Vec<String> = strings(&b["row_ids"]).into_iter().take(50000).collect();
                    let restore = truthy(&b["restore"]);
                    let sql = format!("update rows set archived_at = {} where table_id::text = $1 and id::text = any($2) returning id", if restore { "null" } else { "now()" });
                    let n = sqlx::query(&sql).bind(t).bind(&ids).fetch_all(db).await?.len();
                    Ok(json!({ (if restore { "restored" } else { "archived" }): n }))
                }
                "dedupe" => tabletools::dedupe(db, t, &strings(&b["keys"]), if b["keep"] == "complete" { "complete" } else { "first" }, truthy(&b["dry"])).await,
                _ => say("Unknown action"),
            }
        }
        .await,
    )
}

// ---- Columns ------------------------------------------------------------------------------------------------------------
/// GET /api/outbound/columns: the column picker, or `?coverage=key` for one column.
pub async fn columns_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = member!(api, headers, Access::View);
    let db = &api.db;
    let table = q.get("table_id").cloned().unwrap_or_default();
    reply(
        async {
            tbl::own(db, &m.company_id, &table).await?;
            match q.get("coverage").filter(|c| !c.is_empty()) {
                Some(c) => col::coverage(db, &table, c).await,
                None => col::panel_data(db, &m.company_id, &table).await,
            }
        }
        .await,
    )
}

/// POST /api/outbound/columns: estimate · add · providers · run · edit · duplicate · test · add_manual · rename ·
/// clear · auto_run · settings · formula_words · formula_preview.
pub async fn columns_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let mut b = body(&b);
    let action = b["action"].as_str().unwrap_or("").to_string();
    let m = member!(
        api,
        headers,
        level(!matches!(
            action.as_str(),
            "estimate" | "formula_words" | "formula_preview"
        ))
    );
    let ws = m.company_id.clone();
    let db = &api.db;
    let table = if b["table_id"].is_null() {
        String::new()
    } else {
        s(&b["table_id"])
    };
    // The cap arrives in cents (cap_credits); it's kept in dollars underneath.
    if truthy(&b["prefs"]) {
        let mut p = b["prefs"].clone();
        if let Some(c) = b.get("cap_credits")
            && p.is_object()
        {
            p["cap_usd"] = tbl::jnum(gtm_areas::toolkit::js::to_number(c) * tbl::credit_usd());
        }
        b["prefs"] = p;
    }
    let has_prefs = b.get("prefs").is_some();
    reply(
        async {
            tbl::own(db, &ws, &table).await?;
            let t = table.as_str();
            let key = js(&b["key"]);
            match action.as_str() {
                "estimate" => {
                    let cols = tbl::cols(db, t).await?;
                    if truthy(&b["key"]) {
                        let Some(c) = cols.iter().find(|c| Value::String(c.key.clone()) == b["key"]) else { return say("Unknown column") };
                        let mut config = c.config.clone();
                        if has_prefs {
                            config["prefs"] = b["prefs"].clone();
                        }
                        let mut out = Map::new();
                        for w in ["first10", "all", "not_found", "every"] {
                            // Rows its run condition leaves out aren't counted (up to 500 rows checked).
                            let ids = col::rows_for(db, t, c.id, w).await?;
                            let mut run = ids.len() as i64;
                            if let Some(cond) = c.run_condition.as_deref().filter(|x| !x.is_empty() && ids.len() <= 500) {
                                run = 0;
                                for id in &ids {
                                    let keep = match gtm_engine::tables::row_values(db, id).await {
                                        Ok(v) => gtm_engine::template::truthy(Some(cond), &v),
                                        Err(_) => true,
                                    };
                                    run += i64::from(keep);
                                }
                            }
                            let mut e = col::estimate(db, &ws, &c.kind, &config, run).await?;
                            e["left_out"] = json!(ids.len() as i64 - run);
                            out.insert(w.into(), e);
                        }
                        out.insert("condition".into(), json!(c.run_condition));
                        out.insert("prefs".into(), col::column_prefs(db, &ws, &config).await?);
                        // A push that only takes rows approved in Drafts: how many of this list's rows are, not pushed yet.
                        if truthy(&c.config["approved_only"]) {
                            let n: i32 = sqlx::query_scalar("select count(distinct s.row_id)::int from sends s where s.table_id::text = $1 and (s.plan_id is not null or s.subject is not null or s.first_line is not null or s.linkedin_url is not null) and not exists (select 1 from cells c where c.row_id = s.row_id and c.column_id = $2 and c.status in ('done', 'queued', 'running'))")
                                .bind(t)
                                .bind(c.id)
                                .fetch_one(db)
                                .await?;
                            out.insert("approved".into(), json!(n));
                        }
                        return Ok(Value::Object(out));
                    }
                    let existing: Vec<String> = cols.iter().map(|c| c.key.clone()).collect();
                    // The titles of the list's own ICP.
                    let (icp, _) = ob::icp_pick::table_icp(db, t).await?;
                    let titles = icp.map(|i| tbl::strs(&i["fields"]["titles"])).unwrap_or_default();
                    let agent = col::agent_of(db, t).await?;
                    let spec = col::build_spec(&b, &existing, &titles, agent).map_err(ObError::Say)?;
                    let (kind, config) = (s(&spec["kind"]), spec["config"].clone());
                    let first10 = col::estimate(db, &ws, &kind, &config, col::count_for(db, t, None, "first10").await?).await?;
                    let all = col::estimate(db, &ws, &kind, &config, col::count_for(db, t, None, "all").await?).await?;
                    Ok(json!({ "first10": first10, "all": all }))
                }
                "formula_preview" => col::formula_preview(db, t, &if b["expr"].is_null() { String::new() } else { s(&b["expr"]) }, 60).await,
                "formula_words" => col::formula_from_words(db, t, &json!(if b["words"].is_null() { String::new() } else { s(&b["words"]) })).await,
                "add" => col::add_by_hand(db, &ws, t, &b).await,
                "providers" => {
                    let prefs = if truthy(&b["reset"]) { Value::Null } else { b["prefs"].clone() };
                    let rerun = if b["rerun"].is_null() { "none".to_string() } else { s(&b["rerun"]) };
                    col::set_providers(db, &ws, t, &key, &prefs, &rerun).await
                }
                "run" => {
                    let which = b["which"].as_str().filter(|w| ["all", "every", "first10", "not_found"].contains(w)).unwrap_or("all");
                    col::run_column(db, t, &key, which, &strings(&b["row_ids"])).await
                }
                "edit" => col::edit_by_hand(db, &ws, t, &key, &b).await,
                "duplicate" => col::duplicate_column(db, t, &key).await,
                "test" => col::test_by_hand(db, tbl::providers().as_ref(), &ws, t, &b).await,
                "add_manual" => col::add_manual(db, t, &json!({ "name": b["name"], "type": b["type"], "options": b["options"], "at": b["at"] })).await,
                "rename" => col::rename_column(db, t, &key, &json!(if b["name"].is_null() { String::new() } else { s(&b["name"]) })).await,
                "clear" => col::clear_column(db, t, &key).await,
                "auto_run" => col::set_table_auto_run(db, t, truthy(&b["on"])).await,
                "settings" => {
                    let mut st = Map::new();
                    for k in ["run_condition", "auto_run", "refresh_days", "refresh_at", "rerun_on_change", "region"] {
                        if let Some(v) = b.get(k) {
                            st.insert(k.into(), v.clone());
                        }
                    }
                    col::set_run_settings(db, t, &key, &Value::Object(st)).await
                }
                _ => say("Unknown action"),
            }
        }
        .await,
    )
}

/// Node `await req.json()` with no catch: a body that isn't JSON is a 500.
fn strict_json(b: &Bytes) -> Result<Value, Response> {
    serde_json::from_slice::<Value>(b)
        .map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "Invalid JSON"))
}
async fn run_tool(api: &Api, ws: &str, name: &str, b: &Value, keys: &[&str]) -> Response {
    let mut args = Map::new();
    for k in keys {
        if let Some(v) = b.get(*k).filter(|v| !v.is_null()) {
            args.insert((*k).into(), v.clone());
        }
    }
    match gtm_tools::run(name, &Value::Object(args), &tools_ctx(api, ws)).await {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::BAD_REQUEST, &e),
    }
}
/// DELETE /api/outbound/columns: the `delete_column` tool.
pub async fn columns_delete(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = match strict_json(&b) {
        Ok(b) => b,
        Err(r) => return r,
    };
    run_tool(
        &api,
        &m.company_id,
        "delete_column",
        &b,
        &["table_id", "key"],
    )
    .await
}
/// DELETE /api/outbound/rows: the `delete_rows` tool.
pub async fn rows_delete(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = match strict_json(&b) {
        Ok(b) => b,
        Err(r) => return r,
    };
    run_tool(
        &api,
        &m.company_id,
        "delete_rows",
        &b,
        &["table_id", "row_ids"],
    )
    .await
}

// ---- File cells ---------------------------------------------------------------------------------------------------------
const MAX_FILE: usize = 10 * 1024 * 1024;
fn file_prefix(company: &str) -> String {
    format!("tablefiles/{company}/")
}
/// POST /api/outbound/cellfile (form: table_id, row_id, col, file): a PDF or picture into one cell.
pub async fn cellfile_post(
    State(api): State<Api>,
    headers: HeaderMap,
    form: Result<Multipart, axum::extract::multipart::MultipartRejection>,
) -> Response {
    let m = member!(api, headers, Access::Edit);
    let Ok(mut form) = form else {
        return bad("Could not parse content as FormData.");
    };
    let mut fields: HashMap<String, String> = HashMap::new();
    let mut file: Option<(Vec<u8>, String)> = None;
    loop {
        match form.next_field().await {
            Ok(Some(f)) => {
                let name = f.name().unwrap_or("").to_string();
                let fname = f.file_name().map(str::to_owned);
                let Ok(bytes) = f.bytes().await else {
                    return bad("Files up to 10 MB");
                };
                if name == "file" && file.is_none() && fname.is_some() {
                    file = Some((bytes.to_vec(), fname.unwrap_or_default()));
                } else if fname.is_none() {
                    fields
                        .entry(name)
                        .or_insert_with(|| String::from_utf8_lossy(&bytes).to_string());
                }
            }
            Ok(None) => break,
            Err(_) => return bad("Files up to 10 MB"),
        }
    }
    let get = |k: &str| fields.get(k).cloned().unwrap_or_default();
    let (table, row, colk) = (get("table_id"), get("row_id"), get("col"));
    if tbl::own(&api.db, &m.company_id, &table).await.is_err() {
        return bad("Unknown table");
    }
    let Some((b, name)) = file else {
        return bad("Pick a file");
    };
    if b.len() > MAX_FILE {
        return bad("Files up to 10 MB");
    }
    let pic = gtm_files::sniff_image(&b);
    let is_pdf = b.starts_with(b"%PDF");
    if pic.is_none() && !is_pdf {
        return bad("PDF, JPG, PNG or WebP only");
    }
    let (ext, ty) = pic.unwrap_or(("pdf", "application/pdf"));
    let key = format!(
        "{}{}.{ext}",
        file_prefix(&m.company_id),
        uuid::Uuid::new_v4()
    );
    if let Err(e) = gtm_files::Store::from_env().put(&key, &b, ty).await {
        return bad(e);
    }
    let name = if name.is_empty() {
        format!("file.{ext}")
    } else {
        name
    };
    let name = tbl::cut(&name, 120);
    reply(
        col::set_cell(
            &api.db,
            &table,
            &row,
            &colk,
            &json!({ "key": key, "name": name, "type": ext }),
        )
        .await,
    )
}
/// GET /api/outbound/cellfile?k=: serves one of the company's cell files.
pub async fn cellfile_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let k = q.get("k").cloned().unwrap_or_default();
    if !gtm_files::safe_key(&k) || !k.starts_with(&file_prefix(&m.company_id)) {
        return error(StatusCode::NOT_FOUND, "Not found");
    }
    let store = gtm_files::Store::from_env();
    if let Some(u) = store.signed_url(&k) {
        return (
            StatusCode::FOUND,
            [
                (header::LOCATION, u.as_str()),
                (header::CACHE_CONTROL, "private, max-age=3000"),
            ],
        )
            .into_response();
    }
    let Some(b) = store.read_local(&k).await else {
        return error(StatusCode::NOT_FOUND, "Not found");
    };
    let ty = match k.rsplit('.').next().unwrap_or("") {
        "jpg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    };
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, ty),
            (
                header::CACHE_CONTROL,
                "private, max-age=31536000, immutable",
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        b,
    )
        .into_response()
}

// ---- Records, templates, waterfalls, import ---------------------------------------------------------------------------
/// GET /api/outbound/recordtable?kind=: Accounts / People as the shared table.
pub async fn recordtable_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = member!(api, headers, Access::View);
    let ws = m.company_id.clone();
    let kind = if q.get("kind").map(String::as_str) == Some("person") {
        "person"
    } else {
        "company"
    };
    let r: Result<Value, ObError> = async {
        let mut r = finding::record_table(&api.db, &ws, kind).await?;
        r["thread_id"] = json!(thread_of(&api, &ws, &s(&r["table_id"])).await?);
        let segs: Vec<Value> = gtm_areas::plays::audiences::list_segments(&api.db, &ws)
            .await?
            .into_iter()
            .filter(|x| x["kind"] == kind)
            .map(|x| json!({ "id": x["id"], "name": x["name"], "filters": x["filters"], "count": x["count"] }))
            .collect();
        r["segments"] = json!(segs);
        Ok(r)
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// GET /api/outbound/templates.
pub async fn templates_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = member!(api, headers, Access::View);
    match tabletools::list_templates(&api.db, &m.company_id).await {
        Ok(t) => ok(json!({ "templates": t })),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}
/// POST /api/outbound/templates: a new table from one, or `{ action: "delete" }`.
pub async fn templates_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = body(&b);
    if b["action"] == "delete" {
        return reply(
            tabletools::delete_template(&api.db, &m.company_id, &js(&b["id"]))
                .await
                .map(|_| json!({ "ok": true })),
        );
    }
    reply(tabletools::table_from_template(&api.db, &m.company_id, &js(&b["id"])).await)
}

/// GET /api/outbound/waterfall: the providers with prices and found rates, and the saved order (`?type=&agent=`).
pub async fn waterfall_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = member!(api, headers, Access::View);
    let ws = m.company_id.clone();
    let agent = if q.get("agent").map(String::as_str) == Some("abm") {
        "abm"
    } else {
        "outbound"
    };
    let t = q.get("type").and_then(|t| wf::is_wtype(&json!(t)));
    let r: Result<Value, ObError> = async {
        if let Some(t) = t {
            let mut out = json!({ "type": t, "agent": agent });
            if let Value::Object(extra) = wf::typed_providers(&api.db, &ws, t, agent).await? {
                out.as_object_mut().expect("obj").extend(extra);
            }
            out["as_of"] = json!("Nov 8, 2026");
            return Ok(out);
        }
        let per100 = |usd: f64| tbl::jnum(tbl::cfu(usd * 100.));
        let prefs = wf::email_prefs(&api.db, &ws, agent).await?;
        let cap = tbl::jnum(tbl::cfu(tbl::num(&prefs["cap_usd"])));
        Ok(json!({
            "agent": agent, "prefs": prefs, "finders": wf::finders_json(),
            "verifiers": wf::VERIFIERS.iter().map(|v| json!({ "key": v.key, "name": v.name, "credits_per_100": per100(v.usd), "note": v.note })).collect::<Vec<_>>(),
            "catch_all": { "name": wf::CATCH_ALL_NAME, "credits_per_100": per100(wf::CATCH_ALL_USD) },
            "cap_credits": cap, "as_of": "Nov 6, 2026",
        }))
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}
/// POST /api/outbound/waterfall: save an order (email, or a typed one), or ABM's "Copy from Outbound".
pub async fn waterfall_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let ws = m.company_id.clone();
    let b = body(&b);
    let db = &api.db;
    reply(
        async {
            let agent = wf::agent_of(&b["agent"]);
            if b["copy"] == "outbound" && agent == "abm" {
                let p = wf::email_prefs(db, &ws, "outbound").await?;
                wf::save_email_prefs(db, &ws, &p, "abm").await?;
                for t in wf::WTYPES {
                    let p = wf::get_prefs(db, &ws, t, "outbound").await?;
                    wf::save_prefs(db, &ws, t, &p, "abm").await?;
                }
                return Ok(json!({ "ok": true, "copied": wf::WTYPES.len() + 1 }));
            }
            let mut p = if b["prefs"].is_object() {
                b["prefs"].clone()
            } else {
                json!({})
            };
            if let Some(c) = b.get("cap_credits") {
                p["cap_usd"] = tbl::jnum(gtm_areas::toolkit::js::to_number(c) * tbl::credit_usd());
            }
            let prefs = match wf::is_wtype(&b["type"]) {
                Some(t) => wf::save_prefs(db, &ws, t, &p, agent).await?,
                None => wf::save_email_prefs(db, &ws, &p, agent).await?,
            };
            let cap = tbl::jnum(tbl::cfu(tbl::num(&prefs["cap_usd"])));
            Ok(json!({ "ok": true, "prefs": prefs, "cap_credits": cap }))
        }
        .await,
    )
}

/// POST /api/outbound/import: a new table from a CSV parsed in the browser.
pub async fn import_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = match strict_json(&b) {
        Ok(b) => b,
        Err(r) => return r,
    };
    let Some(rows) = b["rows"].as_array().filter(|r| !r.is_empty()) else {
        return bad("The file has no rows");
    };
    if rows.len() > 5000 {
        return bad("Up to 5,000 rows per file");
    }
    let name = if truthy(&b["name"]) {
        tbl::cut(&s(&b["name"]), 80)
    } else {
        "Imported".into()
    };
    let r: Result<Value, ObError> = async {
        let id = gtm_engine::tables::create_table(&api.db, &m.company_id, &name, "imported")
            .await?
            .to_string();
        for chunk in rows.chunks(500) {
            add_rows(&api, &id, chunk, "csv").await?;
        }
        new_thread(&api, &m.company_id, &id).await?;
        Ok(json!({ "table_id": id }))
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

// ---- Find -----------------------------------------------------------------------------------------------------------------
/// POST /api/outbound/search: Find people / companies (list_from_table, table_info, to_filters, count, preview, import).
pub async fn search_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let b = body(&b);
    let m = member!(api, headers, level(b["action"] == "import"));
    let ws = m.company_id.clone();
    let db = &api.db;
    let data = tbl::providers();
    reply(
        async {
            match b["action"].as_str().unwrap_or("") {
                "list_from_table" => return Ok(json!({ "list": search::list_from_table(db, &ws, &js(&b["table_id"])).await? })),
                "table_info" => return search::table_info(db, &ws, &js(&b["table_id"])).await,
                "to_filters" => {
                    let w = if b["words"].is_null() { String::new() } else { s(&b["words"]) };
                    let words = tbl::cut(gtm_areas::toolkit::js::trim(&w), 1000);
                    if words.is_empty() {
                        return say("Describe who you want");
                    }
                    let arr = json!({ "type": "array", "items": { "type": "string" } });
                    let schema = json!({ "type": "object", "properties": { "titles": arr, "seniority": arr, "departments": arr, "countries": arr, "states": arr, "cities": arr, "industries": arr, "sizes": arr, "keywords": arr, "tech": arr, "funding": arr, "emp_min": { "type": "number" }, "emp_max": { "type": "number" }, "reply": { "type": "string" } }, "required": ["reply"] });
                    let p = |k: &str| if b[k].is_null() { String::new() } else { s(&b[k]) };
                    let prompt = search::filters_prompt(
                        b["kind"] == "companies",
                        &words,
                        &p("seniority"),
                        &p("departments"),
                        &p("sizes"),
                        &p("funding"),
                    );
                    let out = ob::write_or_extract(&prompt, Some(&schema), &json!({})).await.ok();
                    return Ok(json!({ "filters": out }));
                }
                _ => {}
            }
            let mut f = if b["filters"].is_object() { b["filters"].clone() } else { json!({}) };
            if let Some(list) = b["filters"]["exclude_list"].as_array() {
                f["exclude_list"] = json!(list.iter().take(50000).map(js).collect::<Vec<_>>());
            }
            f["kind"] = json!(if b["filters"]["kind"] == "companies" { "companies" } else { "people" });
            let bare = regex::Regex::new(r"\b(people|companies|at)\b").expect("re").replace_all(&search::describe(&f), "").to_string();
            if !truthy(&f["at_table"]) && gtm_areas::toolkit::js::trim(&bare).is_empty() {
                return say("Add a filter or describe who you want");
            }
            match b["action"].as_str().unwrap_or("") {
                "count" => {
                    let mut c = search::count(db, data.as_ref(), &ws, &f, truthy(&b["quick"])).await?;
                    c["cap"] = tbl::jnum(search::MAX_IMPORT);
                    // Per row: a search by description plus the size and country look-up comes to about $0.0235 a row;
                    // filters only, about $0.01.
                    let per_row = if gtm_areas::toolkit::js::trim(&s(&f["describe"])).is_empty() { 0.01 } else { 0.0235 };
                    c["estimate"] = Value::Object([25, 100, 500, 1000, 5000, 10000, 25000, 50000].iter().map(|n| (n.to_string(), tbl::jnum(tbl::cfu(per_row * *n as f64)))).collect());
                    Ok(c)
                }
                "preview" => {
                    let n = num_or(&b["n"], 5.);
                    search::preview_rows(db, data.as_ref(), &ws, &f, if n.is_nan() { 1 } else { n.clamp(1., 25.) as usize }).await
                }
                "import" => {
                    let limit = num_or(&b["limit"], 25.);
                    let name = b["name"].as_str();
                    let into = opt_str(&b["table_id"]);
                    let r = search::import_rows(db, data.as_ref(), &ws, &f, limit, name, into.as_deref()).await?;
                    // A new list remembers who it's for: an ICP id, or "none".
                    if into.is_none() && truthy(&b["icp_id"]) && truthy(&r["table_id"]) {
                        let (icp_id, t) = (s(&b["icp_id"]), s(&r["table_id"]));
                        ob::icp_pick::set_table_icp(db, &t, &icp_id).await?;
                        // A list named by the app ("Companies · …") takes the ICP's name instead.
                        let icp = if icp_id == ob::icp_pick::NO_ICP { None } else { ob::icp_pick::icp_by_id(db, &ws, &icp_id).await? };
                        let named = regex::Regex::new(r"^(Companies|People) · ").expect("re").is_match(&s(&b["name"]));
                        if let Some(icp) = icp.filter(|_| named) {
                            let nm = format!("{} · {}", s(&icp["name"]), if f["kind"] == "people" { "people" } else { "companies" });
                            sqlx::query("update tables set name = $2 where id::text = $1").bind(&t).bind(nm).execute(db).await?;
                        }
                        // Accounts were filled as the rows came in: write again with the list's ICP and name.
                        let tn: Option<String> = sqlx::query_scalar("select name from tables where id::text = $1").bind(&t).fetch_optional(db).await?.flatten();
                        if truthy(&r["added"]) {
                            let _ = gtm_areas::plays::audiences::write_back(db, &ws, &t, tn.as_deref().unwrap_or("A list")).await;
                        }
                    }
                    Ok(r)
                }
                _ => say("Unknown action"),
            }
        }
        .await,
    )
}

/// POST /api/outbound/find: Find contacts, a preview (test run) or a save.
pub async fn find_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = match strict_json(&b) {
        Ok(b) => b,
        Err(r) => return r,
    };
    let text = if b["text"].is_null() {
        String::new()
    } else {
        s(&b["text"])
    };
    reply(
        finding::start_find(
            &api.db,
            &m.company_id,
            &json!({ "text": text, "personas": b["personas"], "save": truthy(&b["save"]) }),
        )
        .await,
    )
}
/// GET /api/outbound/find?table=: the rows so far.
pub async fn find_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    member!(api, headers, Access::View);
    let Some(t) = q.get("table").filter(|t| !t.is_empty()) else {
        return bad("table");
    };
    match finding::find_results(&api.db, t).await {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// GET /api/outbound/find-accounts: the latest find (or `?table=`) and the criteria form's ICP defaults.
pub async fn find_accounts_get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Q,
) -> Response {
    let m = member!(api, headers, Access::View);
    let ws = m.company_id.clone();
    let a = api.clone();
    let w2 = ws.clone();
    let r = finding::accounts_view(
        &api.db,
        &ws,
        q.get("table").map(String::as_str),
        move |t| async move { new_thread(&a, &w2, &t).await.ok() },
    )
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}
/// POST /api/outbound/find-accounts: start a find, or keep / skip companies (`decide`).
pub async fn find_accounts_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let ws = m.company_id.clone();
    let b = match strict_json(&b) {
        Ok(b) => b,
        Err(r) => return r,
    };
    reply(
        async {
            if b["action"] == "decide" {
                let t = js(&b["table_id"]);
                let owner: Option<String> =
                    sqlx::query_scalar("select workspace_id::text from tables where id::text = $1")
                        .bind(&t)
                        .fetch_optional(&api.db)
                        .await?;
                if owner.as_deref() != Some(ws.as_str()) {
                    return say("Not found");
                }
                let decision = b["decision"].as_str();
                return finding::decide(&api.db, &ws, &t, &strings(&b["rows"]), decision).await;
            }
            let ask = if b["ask"].is_null() {
                String::new()
            } else {
                s(&b["ask"])
            };
            let criteria = if b["criteria"].is_null() {
                None
            } else {
                Some(&b["criteria"])
            };
            if b["action"] == "price" {
                return finding::accounts_price(&api.db, &ws, Some(&ask), criteria).await;
            }
            // The number asked for, at the price the person saw: never more than they agreed to.
            let up = finding::accounts_price(&api.db, &ws, Some(&ask), criteria).await?["up"]
                .as_f64()
                .unwrap_or(0.);
            if b["agreed"].as_f64().is_none_or(|a| up > a)
                && (b["agreed"].is_number()
                    || gtm_areas::toolkit::js::to_number(&b["criteria"]["limit"]) > 100.)
            {
                return say(format!(
                    "This costs up to ${:.2}. Check the price, then start it",
                    up * gtm_areas::outbound::tbl::credit_usd()
                ));
            }
            // A long list goes on when the window is closed.
            let (db, criteria) = (api.db.clone(), criteria.cloned());
            tokio::spawn(async move {
                finding::start_accounts(&db, &ws, Some(&ask), criteria.as_ref()).await
            })
            .await
            .unwrap_or_else(|_| say("That didn't work. Try again"))
        }
        .await,
    )
}

// ---- Sources and audiences --------------------------------------------------------------------------------------------
fn source_costs() -> Value {
    const OP: &[(&str, &str)] = &[
        ("maps", "maps.search"),
        ("jobs", "companies.hiring"),
        ("post", "social.engagers"),
        ("instagram", "instagram.search"),
        ("meta_ads", "meta_ads.search"),
        ("google", "web.search"),
        ("search", "companies.find"),
    ];
    Value::Object(
        OP.iter()
            .map(|(k, op)| {
                (
                    (*k).to_string(),
                    gtm_engine::registry::get_operation(op)
                        .map_or(json!(0), |o| tbl::jnum(tbl::cfu(o.usd))),
                )
            })
            .collect(),
    )
}
/// GET /api/outbound/sources: the table's key, skip-duplicates column, sources; or an ad audience CSV (`?audience=`).
pub async fn sources_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = member!(api, headers, Access::View);
    let ws = m.company_id.clone();
    let db = &api.db;
    if let Some(a) = q.get("audience").filter(|a| !a.is_empty()) {
        let platform = q.get("platform").cloned().unwrap_or_else(|| "meta".into());
        return match tableio::audience_csv(db, &ws, &platform, a).await {
            Ok(csv) => {
                let fname: String = a
                    .chars()
                    .filter(|c| c.is_alphanumeric() || *c == '_' || *c == ' ' || *c == '-')
                    .collect();
                (
                    StatusCode::OK,
                    [
                        (header::CONTENT_TYPE, "text/csv".to_string()),
                        (
                            header::CONTENT_DISPOSITION,
                            format!("attachment; filename=\"{fname}.csv\""),
                        ),
                    ],
                    csv,
                )
                    .into_response()
            }
            Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
        };
    }
    reply(
        async {
            let t = tbl::own(db, &ws, q.get("table_id").map_or("", String::as_str)).await?;
            let id = s(&t["id"]);
            let dk = if t["brief"]["dedupe_key"].is_null() { Value::Null } else { t["brief"]["dedupe_key"].clone() };
            Ok(json!({ "key": tableio::table_key(db, &id, false).await?, "dedupe_key": dk, "sources": tableio::list_sources(db, &id).await?, "labels": tableio::labels(), "audiences": tableio::list_audiences(db, &ws).await?, "costs": source_costs() }))
        }
        .await,
    )
}
/// POST /api/outbound/sources: rotate the key, set the dedupe column, save / delete / run a source.
pub async fn sources_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = body(&b);
    let db = &api.db;
    reply(
        async {
            let t = tbl::own(
                db,
                &m.company_id,
                &if b["table_id"].is_null() {
                    String::new()
                } else {
                    s(&b["table_id"])
                },
            )
            .await?;
            let id = s(&t["id"]);
            match b["action"].as_str().unwrap_or("") {
                "rotate" => Ok(json!({ "key": tableio::table_key(db, &id, true).await? })),
                "dedupe_key" => {
                    let k = opt_str(&b["key"]);
                    tableio::set_dedupe_key(db, &id, k.as_deref()).await?;
                    Ok(json!({ "ok": true }))
                }
                "source" => {
                    tableio::save_source(
                        db,
                        &id,
                        &if b["source"].is_null() {
                            json!({})
                        } else {
                            b["source"].clone()
                        },
                    )
                    .await
                }
                "delete_source" => tableio::delete_source(db, &id, &js(&b["id"]))
                    .await
                    .map(|_| json!({ "ok": true })),
                "run_source" => {
                    let list = tableio::list_sources(db, &id).await?;
                    let Some(src) = list.iter().find(|x| x["id"] == b["id"]) else {
                        return say("Unknown source");
                    };
                    tableio::run_source(db, tbl::providers().as_ref(), &s(&src["id"])).await
                }
                _ => say("Unknown action"),
            }
        }
        .await,
    )
}

/// GET /api/outbound/audiences: People or Companies (all, one segment, or filters) and the segment list.
pub async fn audiences_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = member!(api, headers, Access::View);
    let ws = m.company_id.clone();
    let kind = q.get("kind").cloned().unwrap_or_else(|| "company".into());
    let filters: Vec<Value> = match q.get("filters") {
        None => vec![],
        Some(f) => match serde_json::from_str::<Value>(f) {
            Ok(v) => v.as_array().cloned().unwrap_or_default(),
            Err(_) => return error(StatusCode::INTERNAL_SERVER_ERROR, "Invalid filters"),
        },
    };
    let r: Result<Value, ObError> = async {
        let segments = gtm_areas::plays::audiences::list_segments(&api.db, &ws).await?;
        let recs = match q.get("segment").filter(|s| !s.is_empty()) {
            Some(sid) => {
                gtm_areas::plays::audiences::segment_members(&api.db, sid)
                    .await?
                    .1
            }
            None => {
                gtm_areas::plays::audiences::list_records(&api.db, &ws, &kind, &filters, 5000)
                    .await?
            }
        };
        Ok(json!({ "segments": segments, "total": recs.total, "rows": recs.rows }))
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}
/// POST /api/outbound/audiences: save a segment.
pub async fn audiences_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    let b = match strict_json(&b) {
        Ok(b) => b,
        Err(r) => return r,
    };
    let name = b["name"]
        .as_str()
        .map(|n| gtm_areas::toolkit::js::trim(n).to_string())
        .unwrap_or_default();
    if name.is_empty() {
        return bad("Name the segment");
    }
    let filters = if b["filters"].is_null() {
        json!([])
    } else {
        b["filters"].clone()
    };
    match gtm_areas::plays::audiences::create_segment(
        &api.db,
        &m.company_id,
        &s(&b["kind"]),
        &name,
        &filters,
    )
    .await
    {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

// ---- The table's webhook and API (public, by key) -----------------------------------------------------------------------
/// POST /api/outbound/hooks/table/{token}: one record, a list, or `{rows}`.
pub async fn table_hook_post(
    State(api): State<Api>,
    Path(token): Path<String>,
    b: Bytes,
) -> Response {
    let Ok(Some((table, _))) = tableio::table_for_key(&api.db, &token).await else {
        return error(StatusCode::NOT_FOUND, "Unknown table key");
    };
    let parsed = serde_json::from_slice::<Value>(&b).unwrap_or(Value::Null);
    let rows = tableio::rows_from(&parsed);
    if rows.is_empty() {
        // Said as is (the app's webhook doesn't pass it through publicMessage).
        return error(
            StatusCode::BAD_REQUEST,
            "Send a JSON record, a list of records, or {\"rows\": [...]}",
        );
    }
    match add_rows(&api, &table, &rows, "webhook").await {
        Ok(added) => {
            ok(json!({ "received": rows.len(), "added": added, "skipped": rows.len() - added }))
        }
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}
/// GET /api/outbound/hooks/table/{token}?offset=&limit=: the rows.
pub async fn table_hook_get(
    State(api): State<Api>,
    Path(token): Path<String>,
    Query(q): Q,
) -> Response {
    let Ok(Some((table, _))) = tableio::table_for_key(&api.db, &token).await else {
        return error(StatusCode::NOT_FOUND, "Unknown table key");
    };
    let n = |k: &str, d: f64| {
        q.get(k)
            .map_or(d, |v| v.trim().parse::<f64>().unwrap_or(f64::NAN))
    };
    let offset = n("offset", 0.);
    let limit = n("limit", 100.);
    let offset = if offset.is_nan() {
        0
    } else {
        offset.max(0.) as i64
    };
    let limit = if limit.is_nan() {
        1
    } else {
        limit.max(1.) as i64
    };
    match tableio::read_rows(&api.db, &table, offset, limit).await {
        Ok(v) => ok(v),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

// ---- Saved lookups, find more, list score, enrich (areas: saved.rs, more.rs, listscore.rs, enrich.rs) ------------------
/// GET /api/outbound/saved.
pub async fn saved_get(State(api): State<Api>, headers: HeaderMap, Query(mut q): Q) -> Response {
    let m = member!(api, headers, Access::View);
    q.insert(
        "__who".into(),
        if m.user.email.is_empty() {
            "you".into()
        } else {
            m.user.email.clone()
        },
    );
    reply(ob::saved::saved_get(&api.db, &m.company_id, &q).await)
}
/// POST /api/outbound/saved: every saved-lookup action (reading ones need only view).
pub async fn saved_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let b = body(&b);
    let m = member!(api, headers, level(ob::saved::post_level(&b) == "edit"));
    reply(
        ob::saved::saved_post(
            &api.db,
            tbl::providers().as_ref(),
            &m.company_id,
            &m.user.email,
            &b,
        )
        .await,
    )
}
/// GET /api/outbound/more?ref=: what finding more for a segment would take.
pub async fn more_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = member!(api, headers, Access::View);
    reply(ob::more::more_get(&api.db, &m.company_id, &q).await)
}
/// POST /api/outbound/more: find more (`{ref}`) or undo a batch (`{action: "undo", id}`).
pub async fn more_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Approve);
    reply(ob::more::more_post(&api.db, tbl::providers().as_ref(), &m.company_id, &body(&b)).await)
}
/// GET /api/outbound/listscore?table_id=.
pub async fn listscore_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = member!(api, headers, Access::View);
    reply(ob::listscore::listscore_get(&api.db, None, &m.company_id, &q).await)
}
/// POST /api/outbound/listscore `{table_id, fix}`.
pub async fn listscore_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    reply(ob::listscore::listscore_post(&api.db, None, &m.company_id, &body(&b)).await)
}
/// GET /api/outbound/enrich: what can be added to rows.
pub async fn enrich_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = member!(api, headers, Access::View);
    reply(ob::enrich::enrich_get(&api.db, &m.company_id, &q).await)
}
/// POST /api/outbound/enrich: add columns to selected rows and run them, or suggest what to add.
pub async fn enrich_post(State(api): State<Api>, headers: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, headers, Access::Edit);
    reply(ob::enrich::enrich_post(&api.db, None, &m.company_id, &body(&b)).await)
}

/// Mounts the routes `contracts/routes.csv` gives to Rust (all of them in tests).
pub fn mount(mut r: axum::Router<Api>, on: &[&str], every: bool) -> axum::Router<Api> {
    use axum::extract::DefaultBodyLimit;
    use axum::routing::{delete, get, post};
    let both = |p: &str| every || on.contains(&p);
    if both("/api/outbound/tables") {
        r = r.route("/api/outbound/tables", get(tables_get).post(tables_post));
    }
    if both("/api/outbound/tables/[id]") {
        r = r.route("/api/outbound/tables/{id}", get(table_get));
    }
    if both("/api/outbound/tables/manage") {
        r = r.route("/api/outbound/tables/manage", post(manage_post));
    }
    if both("/api/outbound/tableops") {
        r = r.route(
            "/api/outbound/tableops",
            get(tableops_get)
                .post(tableops_post)
                .layer(DefaultBodyLimit::max(64 * 1024 * 1024)),
        );
    }
    if both("/api/outbound/columns") {
        r = r.route(
            "/api/outbound/columns",
            get(columns_get).post(columns_post).delete(columns_delete),
        );
    }
    if both("/api/outbound/rows") {
        r = r.route("/api/outbound/rows", delete(rows_delete));
    }
    if both("/api/outbound/cellfile") {
        r = r.route(
            "/api/outbound/cellfile",
            get(cellfile_get)
                .post(cellfile_post)
                .layer(DefaultBodyLimit::max(12 * 1024 * 1024)),
        );
    }
    if both("/api/outbound/recordtable") {
        r = r.route("/api/outbound/recordtable", get(recordtable_get));
    }
    if both("/api/outbound/templates") {
        r = r.route(
            "/api/outbound/templates",
            get(templates_get).post(templates_post),
        );
    }
    if both("/api/outbound/waterfall") {
        r = r.route(
            "/api/outbound/waterfall",
            get(waterfall_get).post(waterfall_post),
        );
    }
    if both("/api/outbound/import") {
        r = r.route(
            "/api/outbound/import",
            post(import_post).layer(DefaultBodyLimit::max(32 * 1024 * 1024)),
        );
    }
    if both("/api/outbound/search") {
        r = r.route(
            "/api/outbound/search",
            post(search_post).layer(DefaultBodyLimit::max(16 * 1024 * 1024)),
        );
    }
    if both("/api/outbound/find") {
        r = r.route("/api/outbound/find", get(find_get).post(find_post));
    }
    if both("/api/outbound/find-accounts") {
        r = r.route(
            "/api/outbound/find-accounts",
            get(find_accounts_get).post(find_accounts_post),
        );
    }
    if both("/api/outbound/sources") {
        r = r.route("/api/outbound/sources", get(sources_get).post(sources_post));
    }
    // The chat-first app's name for the same route (sources and the table's key: rows in and out).
    if both("/api/outbound/rowsio") {
        r = r.route("/api/outbound/rowsio", get(sources_get).post(sources_post));
    }
    if both("/api/outbound/saved") {
        r = r.route("/api/outbound/saved", get(saved_get).post(saved_post));
    }
    if both("/api/outbound/more") {
        r = r.route("/api/outbound/more", get(more_get).post(more_post));
    }
    if both("/api/outbound/listscore") {
        r = r.route(
            "/api/outbound/listscore",
            get(listscore_get).post(listscore_post),
        );
    }
    if both("/api/outbound/enrich") {
        r = r.route("/api/outbound/enrich", get(enrich_get).post(enrich_post));
    }
    if both("/api/outbound/audiences") {
        r = r.route(
            "/api/outbound/audiences",
            get(audiences_get).post(audiences_post),
        );
    }
    if both("/api/outbound/hooks/table/[token]") {
        r = r.route(
            "/api/outbound/hooks/table/{token}",
            get(table_hook_get)
                .post(table_hook_post)
                .layer(DefaultBodyLimit::max(8 * 1024 * 1024)),
        );
    }
    r
}

/// GET /api/share/t/{token} (public, new for the screens move: Node's page read it on the server, `sharedTable`): a
/// table shared read-only by link, its done values only, first 1,000 rows. Unknown or stopped link → 404 `null`.
pub async fn shared_table(State(api): State<Api>, Path(token): Path<String>) -> Response {
    let none = || (StatusCode::NOT_FOUND, axum::Json(Value::Null)).into_response();
    static TOKEN: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"^sh_[\w-]{20,}$").expect("re"));
    if !TOKEN.is_match(&token) {
        return none();
    }
    let db = &api.db;
    let r: Result<Option<Value>, Box<dyn std::error::Error>> = async {
        let t: Option<(uuid::Uuid, String)> = sqlx::query_as(
            "select t.id, t.name from table_shares s join tables t on t.id = s.table_id where s.token = $1",
        )
        .bind(&token)
        .fetch_optional(db)
        .await?;
        let Some((tid, name)) = t else { return Ok(None) };
        let cols: Vec<_> = gtm_engine::tables::get_columns(db, &tid.to_string())
            .await?
            .into_iter()
            .filter(|c| c.kind != "action")
            .collect();
        let rows: Vec<uuid::Uuid> =
            sqlx::query_scalar("select id from rows where table_id = $1 order by position limit 1000")
                .bind(tid)
                .fetch_all(db)
                .await?;
        let cells: Vec<(uuid::Uuid, uuid::Uuid, String, Option<String>)> = if rows.is_empty() {
            vec![]
        } else {
            sqlx::query_as("select row_id, column_id, status, value->>'display' from cells where row_id = any($1)")
                .bind(&rows)
                .fetch_all(db)
                .await?
        };
        let mut by: HashMap<uuid::Uuid, Map<String, Value>> = HashMap::new();
        for (row, col, status, v) in cells {
            if status == "done" {
                by.entry(row).or_default().insert(col.to_string(), json!(v.unwrap_or_default()));
            }
        }
        let total: i64 = sqlx::query_scalar("select count(*) from rows where table_id = $1")
            .bind(tid)
            .fetch_one(db)
            .await?;
        Ok(Some(json!({
            "name": name,
            "total": total,
            "columns": cols.iter().map(|c| json!({ "id": c.id.to_string(), "name": c.name })).collect::<Vec<_>>(),
            "rows": rows.iter().map(|r| Value::Object(by.remove(r).unwrap_or_default())).collect::<Vec<_>>(),
        })))
    }
    .await;
    match r {
        Ok(Some(v)) => ok(v),
        Ok(None) => none(),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// GET /api/outbound/tables/{id}/context (new for the screens move: Node's table page did this on the server): marks
/// the table opened (Recent), finds its AI panel thread (a play run's table shares the play's) or makes one, and the
/// play it came from. Another company's or an unknown table → 404.
pub async fn table_context(
    State(api): State<Api>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let m = member!(api, headers, Access::View);
    let db = &api.db;
    let r: Result<Option<Value>, Box<dyn std::error::Error>> = async {
        let ws: Option<String> = sqlx::query_scalar("select workspace_id::text from tables where id::text = $1")
            .bind(&id)
            .fetch_optional(db)
            .await?;
        if ws.as_deref() != Some(m.company_id.as_str()) {
            return Ok(None);
        }
        sqlx::query("update tables set opened_at = now() where id::text = $1").bind(&id).execute(db).await?;
        let thread = match gtm_engine::report::thread_for_table(db, &id).await? {
            Some(t) => t.to_string(),
            None => gtm_tools::agent::create_thread(db, &m.company_id, &id).await?,
        };
        let play: Option<(String, String)> = sqlx::query_as(
            "select p.id::text, p.name from tables t join play_runs r on r.id = t.play_run_id join plays p on p.id = r.play_id where t.id::text = $1",
        )
        .bind(&id)
        .fetch_optional(db)
        .await?;
        Ok(Some(json!({
            "id": id,
            "threadId": thread,
            "play": play.map(|(i, n)| json!({ "id": i, "name": n })),
        })))
    }
    .await;
    match r {
        Ok(Some(v)) => ok(v),
        Ok(None) => error(StatusCode::NOT_FOUND, "Not found"),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}
