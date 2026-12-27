//! Who builds plays and the operator view (the app's `lib/auth.ts` canBuildPlays / playsWho, `app/api/plays/who`,
//! `app/api/outbound/operator`, `pipeline/outbound/builder.ts` keys and clients, `pipeline/plays/requests.ts`
//! requestsFor / setRequestStatus, `pipeline/engine/credits.ts` balance / grant).
//!
//! Plays are built by our team: an operator signed in with their key who can reach the company, or, with sign-in on,
//! GTM Engineers staff. Without sign-in (a demo copy) the demo's own "Team view" switch decides.

use super::public::{is_staff, public_error};
use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_auth::member::Member;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// The cookie holding a signed-in operator's key.
pub const OPERATOR_COOKIE: &str = "outbound_operator";
/// The demo's "Team view" switch (ignored with sign-in on).
pub const DEMO_VIEW_COOKIE: &str = "gtm_demo_view";
/// What a customer is told when they try to build a play.
pub const NOT_BUILDER: &str = "Plays are built by your GTM Engineers team · Ask for a play";

/// Someone must be signed in (our own sign-in or Supabase): the app's `signInOn`.
pub fn sign_in_on(api: &Api) -> bool {
    super::public::sign_in_on(api)
}

fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|p| p.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v)
}

/// An operator key's row: who they are and which companies they reach.
#[derive(Debug, Clone)]
pub struct Operator {
    pub id: String,
    pub name: String,
    pub all_clients: bool,
    pub workspace_ids: Vec<String>,
}
impl Operator {
    /// The app's `canReach`.
    pub fn can_reach(&self, ws: &str) -> bool {
        self.all_clients || self.workspace_ids.iter().any(|w| w == ws)
    }
}

fn to_hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
fn hash(key: &str) -> String {
    to_hex(&Sha256::digest(key.as_bytes()))
}

/// The operator for a key (only its hash is stored), or None.
pub async fn operator_by_key(db: &gtm_db::PgPool, key: Option<&str>) -> Option<Operator> {
    let key = key.filter(|k| !k.is_empty())?;
    let r: Option<(String, String, bool, Vec<String>)> = sqlx::query_as(
        "select id::text, name, all_clients, workspace_ids::text[] from operators where key_hash = $1",
    )
    .bind(hash(key))
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    r.map(|(id, name, all_clients, workspace_ids)| Operator {
        id,
        name,
        all_clients,
        workspace_ids,
    })
}

/// The operator signed in on this browser (their key in the cookie), or None.
pub async fn current_operator(api: &Api, headers: &HeaderMap) -> Option<Operator> {
    operator_by_key(&api.db, cookie(headers, OPERATOR_COOKIE)).await
}

/// May this person build plays (change a play's steps, start a blank play)?
pub async fn can_build_plays(api: &Api, headers: &HeaderMap, m: &Member) -> bool {
    if let Some(op) = current_operator(api, headers).await
        && op.can_reach(&m.company_id)
    {
        return true;
    }
    if sign_in_on(api) {
        return is_staff(&api.db, &m.user.email).await;
    }
    cookie(headers, DEMO_VIEW_COOKIE) == Some("team")
}

/// GET /api/plays/who → { builder, canSwitch }.
pub async fn plays_who_get(
    axum::extract::State(api): axum::extract::State<Api>,
    headers: HeaderMap,
) -> Response {
    let on = sign_in_on(&api);
    match api.member(&headers).await {
        Ok(m) => {
            Json(json!({ "builder": can_build_plays(&api, &headers, &m).await, "canSwitch": !on }))
                .into_response()
        }
        Err(_) if on => error(StatusCode::UNAUTHORIZED, "Sign in first"),
        Err(_) => Json(json!({ "builder": false, "canSwitch": true })).into_response(),
    }
}

/// POST /api/plays/who { team }: flips the demo's Team view; refused with sign-in on.
pub async fn plays_who_post(
    axum::extract::State(api): axum::extract::State<Api>,
    headers: HeaderMap,
    b: Bytes,
) -> Response {
    if sign_in_on(&api) {
        return match api.member(&headers).await {
            Ok(_) => error(StatusCode::FORBIDDEN, "Only in the demo"),
            Err(_) => error(StatusCode::UNAUTHORIZED, "Sign in first"),
        };
    }
    let b: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
    let team = gtm_areas::toolkit::js::truthy(&b["team"]);
    let set = if team {
        format!(
            "{DEMO_VIEW_COOKIE}=team; Path=/; Max-Age={}; HttpOnly; SameSite=Strict",
            60 * 60 * 24 * 30
        )
    } else {
        format!("{DEMO_VIEW_COOKIE}=; Path=/; Max-Age=0")
    };
    (
        [(header::SET_COOKIE, set)],
        Json(json!({ "builder": team, "canSwitch": true })),
    )
        .into_response()
}

// ---- credits for the operator view (the app's engine/credits.ts) -----------------------------------------------------

fn credit_usd() -> f64 {
    std::env::var("CREDIT_USD")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.01)
}
fn to_credits(usd: f64) -> f64 {
    (usd / credit_usd() * 100.).round() / 100.
}
fn period() -> String {
    chrono::Utc::now().format("%Y-%m").to_string()
}

/// This month's budget row (made from the company's monthly allowance the first time): cap, spent, reserved in dollars.
async fn budget_row(db: &gtm_db::PgPool, ws: &str) -> Result<(f64, f64, f64), sqlx::Error> {
    let per = period();
    sqlx::query("insert into budgets (workspace_id, capability, period, cap_usd) select id, '*', $2, managed_cap_usd from workspaces where id::text = $1 on conflict do nothing")
        .bind(ws)
        .bind(&per)
        .execute(db)
        .await?;
    sqlx::query_as("select cap_usd::float8, spent_usd::float8, reserved_usd::float8 from budgets where workspace_id::text = $1 and capability = '*' and period = $2")
        .bind(ws)
        .bind(&per)
        .fetch_one(db)
        .await
}

/// A client's credits this month: granted (monthly + top-ups), used, held for runs in flight, left.
pub async fn balance(db: &gtm_db::PgPool, ws: &str) -> Result<Value, sqlx::Error> {
    let (cap, spent, reserved) = budget_row(db, ws).await?;
    let monthly: f64 =
        sqlx::query_scalar("select managed_cap_usd::float8 from workspaces where id::text = $1")
            .bind(ws)
            .fetch_one(db)
            .await?;
    let n = gtm_areas::toolkit::js::jnum;
    Ok(json!({
        "period": period(), "monthly": n(to_credits(monthly)), "granted": n(to_credits(cap)), "used": n(to_credits(spent)),
        "held": n(to_credits(reserved)), "left": n(to_credits(cap - spent - reserved).max(0.)),
    }))
}

/// Owner's team only: set the monthly allowance, or add a one-off top-up to this month. Work on hold resumes.
async fn grant(
    db: &gtm_db::PgPool,
    ws: &str,
    credits: f64,
    monthly: bool,
) -> Result<Value, String> {
    let e = |x: sqlx::Error| x.to_string();
    budget_row(db, ws).await.map_err(e)?;
    let usd = credits * credit_usd();
    let per = period();
    if monthly {
        let mut t = db.begin().await.map_err(e)?;
        let old: f64 = sqlx::query_scalar(
            "select managed_cap_usd::float8 from workspaces where id::text = $1",
        )
        .bind(ws)
        .fetch_one(&mut *t)
        .await
        .map_err(e)?;
        sqlx::query("update workspaces set managed_cap_usd = $2 where id::text = $1")
            .bind(ws)
            .bind(usd)
            .execute(&mut *t)
            .await
            .map_err(e)?;
        sqlx::query("update budgets set cap_usd = cap_usd + $3 where workspace_id::text = $1 and capability = '*' and period = $2")
            .bind(ws).bind(&per).bind(usd - old).execute(&mut *t).await.map_err(e)?;
        t.commit().await.map_err(e)?;
    } else {
        sqlx::query("update budgets set cap_usd = cap_usd + $3 where workspace_id::text = $1 and capability = '*' and period = $2")
            .bind(ws).bind(&per).bind(usd).execute(db).await.map_err(e)?;
    }
    let held: Vec<String> = sqlx::query_scalar("select distinct c.table_id::text from cells c join tables t on t.id = c.table_id where t.workspace_id::text = $1 and c.status = 'on_hold'")
        .bind(ws)
        .fetch_all(db)
        .await
        .map_err(e)?;
    for t in held {
        // Nothing left on hold is fine.
        let _ = gtm_engine::report::perform_action(db, &t, "resume", "operator").await;
    }
    balance(db, ws).await.map_err(e)
}

// ---- the operator view -----------------------------------------------------------------------------------------------

const REQUEST_ROW: &str = r#"jsonb_build_object('id', r.id, 'workspace_id', r.workspace_id, 'agent', r.agent, 'text', r.text, 'by_email', r.by_email,
    'status', r.status, 'play_id', r.play_id, 'created_at', to_char(r.created_at at time zone 'utc', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'),
    'updated_at', to_char(r.updated_at at time zone 'utc', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'))"#;

/// Requests from the clients this operator reaches, open ones first, each with its client and the client's plays.
async fn requests_for(db: &gtm_db::PgPool, op: &Operator) -> Result<Vec<Value>, sqlx::Error> {
    let filter = if op.all_clients {
        "true"
    } else {
        "r.workspace_id::text = any($1)"
    };
    let sql = format!(
        "select {REQUEST_ROW} || jsonb_build_object('client', w.name,
           'play_name', case when r.agent = 'abm' then (select p->>'name' from abm_flow f, jsonb_array_elements(f.doc->'plays') p where f.company_id = r.workspace_id::text and p->>'id' = r.play_id limit 1)
             else (select p.name from plays p where p.id::text = r.play_id::text) end,
           'plays', case when r.agent = 'abm' then coalesce((select json_agg(json_build_object('id', p->>'id', 'name', p->>'name')) from abm_flow f, jsonb_array_elements(coalesce(f.doc->'plays', '[]'::jsonb)) p where f.company_id = r.workspace_id::text), '[]')
             else coalesce((select json_agg(json_build_object('id', p.id, 'name', p.name) order by p.created_at desc) from plays p where p.workspace_id = r.workspace_id), '[]') end)
         from play_requests r join workspaces w on w.id = r.workspace_id where {filter}
         order by (r.status = 'done'), r.created_at desc limit 200"
    );
    sqlx::query_scalar(&sql)
        .bind(&op.workspace_ids)
        .fetch_all(db)
        .await
}

/// Staff only (the app's `guard(req, { admin: true })`): signed in, and in ADMIN_EMAILS or the staff list.
async fn staff(api: &Api, headers: &HeaderMap) -> Result<Member, Response> {
    let m = api.member(headers).await?;
    if !is_staff(&api.db, &m.user.email).await {
        return Err(error(StatusCode::FORBIDDEN, "Admins only"));
    }
    Ok(m)
}

/// GET /api/outbound/operator: the clients this operator reaches (credits, plays, what's failing or on hold) and their
/// play requests; `{ signed_in: false }` without an operator key.
pub async fn operator_get(
    axum::extract::State(api): axum::extract::State<Api>,
    headers: HeaderMap,
) -> Response {
    if let Err(r) = staff(&api, &headers).await {
        return r;
    }
    let Some(op) = current_operator(&api, &headers).await else {
        return Json(json!({ "signed_in": false })).into_response();
    };
    let db = &api.db;
    let r: Result<Value, sqlx::Error> = async {
        let ws: Vec<(String, String)> = if op.all_clients {
            sqlx::query_as("select id::text, name from workspaces order by name")
                .fetch_all(db)
                .await?
        } else {
            sqlx::query_as("select id::text, name from workspaces where id::text = any($1) order by name")
                .bind(&op.workspace_ids)
                .fetch_all(db)
                .await?
        };
        let mut clients = vec![];
        for (id, name) in ws {
            let count = |sql: &'static str| sqlx::query_scalar::<_, i32>(sql).bind(id.clone()).fetch_one(db);
            let live = count("select count(*)::int from plays where workspace_id::text = $1 and status = 'live'").await?;
            let on_hold = count("select count(*)::int from cells c join tables t on t.id = c.table_id where t.workspace_id::text = $1 and c.status = 'on_hold'").await?;
            let failing = count("select count(*)::int from cells c join tables t on t.id = c.table_id where t.workspace_id::text = $1 and c.status = 'error' and c.updated_at > now() - interval '7 days'").await?;
            let plays: Vec<Value> = sqlx::query_scalar("select jsonb_build_object('id', id, 'name', name, 'status', status, 'version', version) from plays where workspace_id::text = $1 order by updated_at desc limit 8")
                .bind(&id)
                .fetch_all(db)
                .await?;
            clients.push(json!({ "id": id, "name": name, "credits": balance(db, &id).await?, "live_plays": live, "on_hold": on_hold, "failing": failing, "plays": plays }));
        }
        let requests = requests_for(db, &op).await.unwrap_or_default();
        Ok(json!({ "signed_in": true, "operator": { "name": op.name, "owner": op.all_clients }, "clients": clients, "requests": requests }))
    }
    .await;
    match r {
        Ok(v) => Json(v).into_response(),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string()),
    }
}

/// Open → building → done; a play id must be one of that client's plays.
async fn set_request_status(
    db: &gtm_db::PgPool,
    id: &str,
    status: &str,
    play: Option<&str>,
) -> Result<Value, String> {
    let e = |x: sqlx::Error| x.to_string();
    if !["open", "building", "done"].contains(&status) {
        return Err("Pick open, building or done".into());
    }
    if let Some(play) = play {
        let req: Option<(String, String)> = sqlx::query_as(
            "select workspace_id::text, agent from play_requests where id::text = $1",
        )
        .bind(id)
        .fetch_optional(db)
        .await
        .map_err(e)?;
        let Some((ws, agent)) = req else {
            return Err("That request isn't there".into());
        };
        let theirs: Option<i32> = if agent == "abm" {
            sqlx::query_scalar("select 1 from abm_flow f, jsonb_array_elements(coalesce(f.doc->'plays', '[]'::jsonb)) p where f.company_id = $1 and p->>'id' = $2 limit 1")
                .bind(&ws).bind(play).fetch_optional(db).await.map_err(e)?
        } else {
            sqlx::query_scalar(
                "select 1 from plays where workspace_id::text = $1 and id::text = $2 limit 1",
            )
            .bind(&ws)
            .bind(play)
            .fetch_optional(db)
            .await
            .map_err(e)?
        };
        if theirs.is_none() {
            return Err(if agent == "abm" {
                "That play isn't in their ABM › Plays".into()
            } else {
                "That play isn't theirs".into()
            });
        }
    }
    let sql = format!(
        "update play_requests r set status = $2, play_id = coalesce($3, r.play_id), updated_at = now() where r.id::text = $1 returning {REQUEST_ROW}"
    );
    let r: Option<Value> = sqlx::query_scalar(&sql)
        .bind(id)
        .bind(status)
        .bind(play)
        .fetch_optional(db)
        .await
        .map_err(e)?;
    r.ok_or_else(|| "That request isn't there".into())
}

/// POST /api/outbound/operator: sign_in · sign_out · grant (owner's team) · request_status · create_operator (owner's
/// team).
pub async fn operator_post(
    axum::extract::State(api): axum::extract::State<Api>,
    headers: HeaderMap,
    b: Bytes,
) -> Response {
    if let Err(r) = staff(&api, &headers).await {
        return r;
    }
    let b: Value = serde_json::from_slice(&b).unwrap_or_else(|_| json!({}));
    let db = &api.db;
    let s = |v: &Value| gtm_areas::outbound::tbl::js_string(v);
    match b["action"].as_str() {
        Some("sign_in") => {
            if operator_by_key(db, b["key"].as_str()).await.is_none() {
                return error(StatusCode::UNAUTHORIZED, "That key isn't valid");
            }
            let set = format!(
                "{OPERATOR_COOKIE}={}; Path=/; Max-Age={}; HttpOnly; SameSite=Strict",
                s(&b["key"]),
                60 * 60 * 24 * 30
            );
            return ([(header::SET_COOKIE, set)], Json(json!({ "ok": true }))).into_response();
        }
        Some("sign_out") => {
            let set = format!("{OPERATOR_COOKIE}=; Path=/; Max-Age=0");
            return ([(header::SET_COOKIE, set)], Json(json!({ "ok": true }))).into_response();
        }
        _ => {}
    }
    let Some(op) = current_operator(&api, &headers).await else {
        return error(StatusCode::UNAUTHORIZED, "Sign in with an operator key");
    };
    let r: Result<Value, String> = async {
        match b["action"].as_str() {
            Some("grant") => {
                if !op.all_clients {
                    return Err("Only the owner's team can add money".into());
                }
                let client = s(&b["client_id"]);
                if !op.can_reach(&client) {
                    return Err("Not your client".into());
                }
                let credits = gtm_areas::outbound::tbl::numd(&b["credits"], f64::NAN);
                grant(db, &client, credits, b["kind"] == "monthly").await
            }
            Some("request_status") => {
                let id = if b["id"].is_null() { String::new() } else { s(&b["id"]) };
                let ws: Option<String> = sqlx::query_scalar("select workspace_id::text from play_requests where id::text = $1")
                    .bind(&id)
                    .fetch_optional(db)
                    .await
                    .map_err(|e| e.to_string())?;
                if !ws.is_some_and(|w| op.can_reach(&w)) {
                    return Err("Not your client".into());
                }
                let play = gtm_areas::toolkit::js::truthy(&b["play_id"]).then(|| s(&b["play_id"]));
                set_request_status(db, &id, &s(&b["status"]), play.as_deref()).await
            }
            Some("create_operator") => {
                if !op.all_clients {
                    return Err("Only the owner's team can create keys".into());
                }
                let mut raw = [0u8; 24];
                getrandom::fill(&mut raw).map_err(|e| e.to_string())?;
                let key = format!("op_{}", to_hex(&raw));
                let ids: Vec<String> = b["client_ids"].as_array().map(|a| a.iter().map(s).collect()).unwrap_or_default();
                let r: Value = sqlx::query_scalar("insert into operators (name, key_hash, all_clients, workspace_ids) values ($1, $2, $3, $4::uuid[]) returning jsonb_build_object('id', id, 'name', name)")
                    .bind(s(&b["name"]))
                    .bind(hash(&key))
                    .bind(gtm_areas::toolkit::js::truthy(&b["all_clients"]))
                    .bind(&ids)
                    .fetch_one(db)
                    .await
                    .map_err(|e| e.to_string())?;
                let mut r = r;
                r["key"] = json!(key);
                Ok(r)
            }
            _ => Err(String::new()),
        }
    }
    .await;
    match r {
        Ok(v) => Json(v).into_response(),
        Err(e) if e.is_empty() => error(StatusCode::BAD_REQUEST, "Unknown action"),
        Err(e) => public_error(StatusCode::BAD_REQUEST, &e),
    }
}

// ---- which ICP a list is for (tableops icp / set_icp) ---------------------------------------------------------------

/// The list's ICP (or None for "No ICP"), whether one was chosen, whether the ICP changed since, and the ICPs to pick
/// from. `set` saves a choice first: an ICP id or "none".
pub async fn table_icp_reply(
    db: &gtm_db::PgPool,
    ws: &str,
    table: &str,
    set: Option<String>,
) -> Result<Value, gtm_areas::outbound::Error> {
    use gtm_areas::outbound::icp_pick as I;
    if let Some(id) = set {
        if id != I::NO_ICP && I::icp_by_id(db, ws, &id).await?.is_none() {
            return Err(gtm_areas::outbound::Error::Say("Unknown ICP".into()));
        }
        I::set_table_icp(db, table, &id).await?;
    }
    let (icp, chosen) = I::table_icp(db, table).await?;
    let (icp_id, newer): (Option<String>, Option<bool>) = sqlx::query_as(
        "select brief->>'icp_id', $2::timestamptz > coalesce((brief->>'icp_at')::timestamptz, created_at) from tables where id::text = $1",
    )
    .bind(table)
    .bind(
        icp.as_ref()
            .and_then(|i| i["updated_at"].as_str())
            .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok()),
    )
    .fetch_optional(db)
    .await?
    .unwrap_or((None, None));
    let none = icp_id.as_deref() == Some(I::NO_ICP);
    let changed = !none && icp.is_some() && newer == Some(true);
    let list: Vec<Value> = gtm_areas::outbound::icps::list_icps(db, ws, false)
        .await?
        .iter()
        .map(|x| json!({ "id": x["id"], "name": x["name"] }))
        .collect();
    let icp = match (&icp, none) {
        (Some(i), false) => json!({ "id": i["id"], "name": i["name"], "fields": i["fields"] }),
        _ => Value::Null,
    };
    Ok(json!({ "icp": icp, "chosen": chosen, "none": none, "changed": changed, "list": list }))
}
