//! Small remaining API routes, and the per-agent Ask (LinkedIn, CMO) over `gtm_areas::ask`.
use super::{Api, error, origin};
use axum::{
    Json,
    body::Bytes,
    extract::{Path, Query, State},
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
};
use base64::Engine;
use gtm_areas::{toolkit as tk, toolkit::js};
use gtm_auth::member::Access;
use serde_json::{Value, json};
use std::collections::HashMap;
type Q = Query<HashMap<String, String>>;
fn ok(v: Value) -> Response {
    Json(v).into_response()
}
fn body(b: &Bytes) -> Value {
    serde_json::from_slice(b).unwrap_or_else(|_| json!({}))
}
fn string(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js::string(v)
    }
}
fn fail() -> Response {
    error(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong")
}
macro_rules! member {
    ($a:expr,$h:expr) => {
        match $a.member(&$h).await {
            Ok(m) => m,
            Err(r) => return r,
        }
    };
}
fn tool_result(r: Result<Value, tk::ToolError>) -> Response {
    match r {
        Ok(v) => ok(v),
        Err(e) => error(
            StatusCode::from_u16(if e.status == 202 { 409 } else { e.status })
                .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            &e.message,
        ),
    }
}
pub async fn tools_get(State(api): State<Api>, h: HeaderMap, Query(q): Q) -> Response {
    let m = member!(api, h);
    let arg = |k: &str| q.get(k).map(String::as_str).filter(|x| !x.is_empty());
    if let Some(id) = arg("tables_for") {
        return tool_result(
            tk::to_table::tables_for(&api.db, &m.company_id, id)
                .await
                .map(|tables| json!({"tables":tables})),
        );
    }
    if let Some(id) = arg("run") {
        return tool_result(tk::saved_run(&api.db, &m.company_id, id).await);
    }
    if arg("runs").is_some() {
        return tool_result(
            tk::recent_runs(&api.db, &m.company_id, arg("agent"), 30)
                .await
                .map(|runs| json!({"runs":runs})),
        );
    }
    tool_result(
        tk::list_for(
            &api.db,
            &m.company_id,
            arg("agent"),
            arg("q"),
            api.ig.credits,
        )
        .await
        .map(|tools| json!({"tools":tools,"live":api.comp.net.data_connected(&m.company_id)})),
    )
}
pub async fn tools_post(State(api): State<Api>, h: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, h);
    let b = body(&b);
    let id = string(&b["id"]);
    if b["action"] == "to_column" {
        return match tk::to_table::tool_to_column(
            &api.db,
            &m.company_id,
            &id,
            &string(&b["table_id"]),
        )
        .await
        {
            Ok(v) => ok(v),
            Err(e) => super::public::public_error(StatusCode::BAD_REQUEST, &e.message),
        };
    }
    if b["action"] == "to_table" {
        return tool_result(
            tk::to_table::tool_to_table(
                &api.db,
                api.search.data.as_ref(),
                &m.company_id,
                &id,
                b.get("input")
                    .filter(|v| !v.is_null())
                    .unwrap_or(&json!({})),
                tk::to_table::TableOptions {
                    every: b["every"].as_str(),
                    table_id: b["table_id"].as_str(),
                    who: Some(&m.user.id),
                    ..Default::default()
                },
            )
            .await,
        );
    }
    let sample = gtm_providers::Providers::new(
        gtm_providers::Mode::Mock,
        "http://127.0.0.1",
        None,
        Default::default(),
    )
    .expect("mock provider");
    let providers = api.search.data.as_ref().unwrap_or(&sample);
    tool_result(
        tk::run_charged(
            &api.db,
            providers,
            &m.company_id,
            &m.user.id,
            &id,
            &b.get("input").cloned().unwrap_or_else(|| json!({})),
            tk::RunOpts {
                fresh: js::truthy(&b["fresh"]),
                provider: b["provider"].as_str().map(str::to_owned),
                ..Default::default()
            },
        )
        .await,
    )
}
pub async fn todo_get(State(api): State<Api>, h: HeaderMap) -> Response {
    let m = member!(api, h);
    let cards:Vec<Value>=sqlx::query_scalar("select to_jsonb(t) from (select id,agent,kind,title,reasoning,action,source,to_char(created_at at time zone 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"') as created_at from todo_cards where company_id=$1 and status='open' order by created_at desc limit 50) t").bind(&m.company_id).fetch_all(&api.db).await.unwrap_or_default();
    ok(json!({"cards":cards}))
}
pub async fn todo_post(State(api): State<Api>, h: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, h);
    let b = body(&b);
    if !js::truthy(&b["id"]) {
        return error(StatusCode::BAD_REQUEST, "Which card?");
    }
    match sqlx::query("update todo_cards set status=$3,decided_at=now(),decided_by=$4 where company_id=$1 and id=$2 and status='open'").bind(&m.company_id).bind(string(&b["id"])).bind(if b["status"]=="done" {"done"} else {"dismissed"}).bind(&m.user.email).execute(&api.db).await {Ok(_)=>ok(json!({"ok":true})),Err(_)=>fail()}
}
type AlertCache = std::sync::Mutex<HashMap<String, (std::time::Instant, Vec<Value>)>>;
static ALERT_CACHE: std::sync::LazyLock<AlertCache> =
    std::sync::LazyLock::new(|| std::sync::Mutex::new(HashMap::new()));
pub async fn alerts(State(api): State<Api>, h: HeaderMap) -> Response {
    let m = member!(api, h);
    let mut alerts = vec![];
    if m.require("outbound", Access::View).is_ok() {
        let limits = gtm_areas::outbound::settings::get_settings(&api.db, &m.company_id)
            .await
            .ok()
            .map(|v| v["setup"]["diag_limits"].clone())
            .unwrap_or(Value::Null);
        let key = format!("{}|{}", m.company_id, limits);
        let hit = ALERT_CACHE.lock().ok().and_then(|cache| {
            cache
                .get(&key)
                .filter(|(at, _)| at.elapsed().as_secs() < 300)
                .map(|(_, v)| v.clone())
        });
        if let Some(hit) = hit {
            alerts.extend(hit);
        } else {
            let mut out = vec![];
            if let Ok(r) = gtm_areas::outbound::views::results(&api.db, &m.company_id).await {
                let d = &r["diagnosis"];
                if js::truthy(&d["step"]) {
                    out.push(json!({"id":format!("outbound:{}",string(&d["step"])),"agent":"outbound","level":"bad","title":format!("Outbound · {}",string(&d["title"])),"why":d["why"],"href":d["fix"].get("href").filter(|v|!v.is_null()).unwrap_or(&json!("/outbound/results")),"button":d["fix"].get("label").filter(|v|!v.is_null()).unwrap_or(&json!("Open Results"))}));
                }
                if let Ok(mut cache) = ALERT_CACHE.lock() {
                    cache.insert(key, (std::time::Instant::now(), out.clone()));
                }
            }
            alerts.extend(out);
        }
    }
    let row:Option<(i32,String,String)>=sqlx::query_as("select count(*) over ()::int,text,domain from competitor_changes where company_id=$1 and seen_at is null and at > now()-interval '7 days' order by at desc limit 1").bind(&m.company_id).fetch_optional(&api.db).await.ok().flatten();
    if let Some((n, text, domain)) = row {
        alerts.push(json!({"id":"competitors:changes","agent":"competitors","level":"warn","title":format!("Competitors · {n} new change{}",if n==1 {""} else {"s"}),"why":format!("{domain}: {text}"),"href":"/competitors","button":"See changes"}));
    }
    ok(json!({"alerts":alerts}))
}
pub async fn image(State(api): State<Api>, h: HeaderMap, b: Bytes) -> Response {
    if !origin::allowed_origin(&Method::POST, &h) {
        return origin::refuse();
    }
    let m = member!(api, h);
    if let Err(e) = m.require("search", Access::Edit) {
        return error(StatusCode::FORBIDDEN, &e.message);
    }
    let b = body(&b);
    let data = b["data"].as_str().unwrap_or("");
    let Some((prefix, payload)) = data.split_once(";base64,") else {
        return error(StatusCode::BAD_REQUEST, "Pick a PNG, JPG or WebP picture");
    };
    if !["data:image/png", "data:image/jpeg", "data:image/webp"].contains(&prefix)
        || payload.is_empty()
        || payload.contains(['\n', '\r', '\u{2028}', '\u{2029}'])
    {
        return error(StatusCode::BAD_REQUEST, "Pick a PNG, JPG or WebP picture");
    }
    let bytes = decode_image_base64(payload);
    let Some((ext, kind)) = gtm_files::sniff_image(&bytes).filter(|_| bytes.len() <= 8_000_000)
    else {
        return error(
            StatusCode::BAD_REQUEST,
            "Pick a PNG, JPG or WebP picture under 8 MB",
        );
    };
    let key = format!(
        "{}blog-{}-{}.{}",
        gtm_areas::infographics::company_prefix(&m.company_id),
        chrono::Utc::now().timestamp_millis(),
        &uuid::Uuid::new_v4().simple().to_string()[..6],
        ext
    );
    match api.ig.files.put(&key, &bytes, kind).await {
        Ok(_) => ok(json!({"key":key})),
        Err(_) => fail(),
    }
}
pub async fn discovery(State(api): State<Api>, Path(kind): Path<String>, h: HeaderMap) -> Response {
    let configured = std::env::var("APP_URL")
        .ok()
        .filter(|s| !s.trim_end_matches('/').is_empty());
    let request_origin = format!(
        "{}://{}",
        h.get("x-forwarded-proto")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("http"),
        h.get("x-forwarded-host")
            .or_else(|| h.get("host"))
            .and_then(|v| v.to_str().ok())
            .unwrap_or("localhost:3300")
    );
    let base = configured.as_deref().unwrap_or(if h.contains_key("host") {
        &request_origin
    } else {
        &api.app_url
    });
    let o = base.trim_end_matches('/');
    let v = match kind.as_str() {
        "protected-resource" => {
            json!({"resource":format!("{o}/api/mcp"),"authorization_servers":[o],"scopes_supported":["read","draft"],"bearer_methods_supported":["header"],"resource_name":"GTM Engineers"})
        }
        "authorization-server" => {
            json!({"issuer":o,"authorization_endpoint":format!("{o}/oauth/authorize"),"token_endpoint":format!("{o}/api/oauth/token"),"registration_endpoint":format!("{o}/api/oauth/register"),"scopes_supported":["read","draft"],"response_types_supported":["code"],"grant_types_supported":["authorization_code","refresh_token"],"code_challenge_methods_supported":["S256"],"token_endpoint_auth_methods_supported":["none"]})
        }
        _ => return error(StatusCode::NOT_FOUND, "not_found"),
    };
    (
        [
            ("access-control-allow-origin", "*"),
            ("cache-control", "public, max-age=3600"),
        ],
        Json(v),
    )
        .into_response()
}
pub async fn ask_get(State(api): State<Api>, Path(agent): Path<String>, h: HeaderMap) -> Response {
    ask(&api, &agent, &h, None).await
}
pub async fn ask_post(
    State(api): State<Api>,
    Path(agent): Path<String>,
    h: HeaderMap,
    b: Bytes,
) -> Response {
    ask(&api, &agent, &h, Some(body(&b))).await
}
async fn ask(api: &Api, agent: &str, h: &HeaderMap, b: Option<Value>) -> Response {
    use gtm_areas::ask::{Agent, Ask, Writer};
    let Some(p) = Agent::parse(agent) else {
        return error(StatusCode::NOT_FOUND, "Unknown");
    };
    let m = match api.member(h).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    // LinkedIn needs that module; the CMO needs any membership.
    if p == Agent::Social
        && let Err(e) = m.require(
            "social",
            if b.is_some() {
                Access::Edit
            } else {
                Access::View
            },
        )
    {
        return error(StatusCode::FORBIDDEN, &e.message);
    }
    let a = Ask {
        comp: api.comp.clone(),
        writer: Writer::Server(Box::new(api.search.clone())),
    };
    let co = m.company_id.clone();
    let who = m.user.email.clone();
    let Some(b) = b else {
        let run = async {
            let r = a.get_read(p, &co).await?;
            let messages = a.thread(p, &co).await?;
            let progress = gtm_areas::search::jobs::get_progress(&api.search, &co).await?;
            let read = match &r {
                Some(r) => r["read"].clone(),
                None => {
                    json!({"numbers":p.numbers(&a, &co).await?,"ai":null,"writtenAt":null})
                }
            };
            let r = r.unwrap_or(Value::Null);
            Ok::<_, gtm_areas::search::Fail>(json!({
                "read": read, "hasNumbers": p.has_numbers(&read["numbers"]),
                "status": r["status"].as_str().unwrap_or("none"), "error": r["error"], "at": r["at"],
                "messages": messages, "progress": progress,
            }))
        };
        return match run.await {
            Ok(v) => ok(v),
            Err(e) => {
                eprintln!("ask get {agent}: {}", e.message());
                error(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Couldn't load this. Try again.",
                )
            }
        };
    };
    let failed = || {
        error(
            StatusCode::SERVICE_UNAVAILABLE,
            "That didn't work. Try again.",
        )
    };
    if js::truthy(&b["rewrite"]) {
        tokio::spawn(gtm_engine::spend::carry(async move {
            if let Err(e) = a.write_read(p, &co, &who).await {
                eprintln!("ask read {}: {}", p.key(), e.message());
            }
        }));
        return ok(json!({"ok":true}));
    }
    if js::truthy(&b["refresh"]) && p == Agent::Social {
        let mut payload = json!({"companyId":co,"userId":who});
        if let Some(domains) = b["domains"].as_array() {
            payload["domains"] = json!(domains.iter().take(12).map(js::string).collect::<Vec<_>>());
        }
        let job = gtm_jobs::NewJob::new("linkedin_research", payload)
            .key(format!("linkedin:{co}"))
            .max_attempts(1);
        return match gtm_jobs::route::enqueue(&api.db, job, false).await {
            Ok(_) => ok(json!({"queued":true})),
            Err(_) => failed(),
        };
    }
    if js::truthy(&b["answers"]) {
        let x = &b["answers"];
        let items: Vec<(String, String)> = x["items"]
            .as_array()
            .map(|v| v.iter().take(3).collect::<Vec<_>>())
            .unwrap_or_default()
            .into_iter()
            .map(|i| {
                let f = |v: &Value| {
                    if v.is_null() {
                        String::new()
                    } else {
                        js::string(v)
                    }
                };
                (js::slice(&f(&i["q"]), 160), js::slice(&f(&i["a"]), 200))
            })
            .filter(|(_, a)| !js::trim(a).is_empty())
            .collect();
        return match a
            .answer_questions(p, &co, &who, &js::tpl(&x["msg"]), &items)
            .await
        {
            Ok(messages) => ok(json!({"messages":messages})),
            Err(_) => failed(),
        };
    }
    if js::truthy(&b["decide"]) {
        return match ask_decide(&api.db, &co, agent, &who, &b["decide"]).await {
            Ok(v) => ok(v),
            Err(_) => failed(),
        };
    }
    let text = js::trim(&string(&b["message"])).to_owned();
    if text.is_empty() {
        return error(StatusCode::BAD_REQUEST, "Type a question first");
    }
    match a.ask(p, &co, &who, &text).await {
        Ok(messages) => ok(json!({"messages":messages})),
        Err(_) => failed(),
    }
}

async fn ask_decide(
    db: &gtm_db::PgPool,
    company: &str,
    agent: &str,
    who: &str,
    d: &Value,
) -> Result<Value, sqlx::Error> {
    let mut tx = db.begin().await?;
    let mut messages: Value = sqlx::query_scalar(
        "select messages from ask_threads where company_id=$1 and agent=$2 for update",
    )
    .bind(company)
    .bind(agent)
    .fetch_optional(&mut *tx)
    .await?
    .unwrap_or_else(|| json!([]));
    let action = messages
        .as_array_mut()
        .and_then(|ms| {
            ms.iter_mut()
                .find(|m| string(&m["id"]) == string(&d["msg"]))
        })
        .and_then(|m| m["actions"].as_array_mut())
        .and_then(|a| {
            a.iter_mut()
                .find(|a| string(&a["id"]) == string(&d["action"]))
        });
    let Some(a) = action.filter(|a| !js::truthy(&a["status"])) else {
        return Ok(json!({"ok":false}));
    };
    let status = if d["status"] == "done" {
        "done"
    } else {
        "declined"
    };
    if status == "done" && a["kind"] == "make_card" {
        let args = &a["args"];
        let title = args
            .get("title")
            .filter(|v| !v.is_null())
            .unwrap_or(&a["label"]);
        let reasoning = json!({"saw":string(&args["saw"]),"matters":string(&args["matters"]),"suggest":string(&args["suggest"]),"ifYes":"You do it, or ask to plan it","ifNo":"Nothing changes","source":if agent=="cmo" {"Ask CMO"}else{"Ask AI"}});
        sqlx::query("insert into todo_cards(id,company_id,agent,title,reasoning,source) values($1,$2,$3,$4,$5,'ask') on conflict do nothing").bind(format!("td_{}",uuid::Uuid::new_v4().simple())).bind(company).bind(if agent=="cmo" {"search"}else{agent}).bind(js::slice(&js::string(title),160)).bind(reasoning).execute(&mut *tx).await?;
    }
    a["status"] = json!(status);
    if let Some(ms) = messages.as_array_mut() {
        let n = ms.len().saturating_sub(60);
        ms.drain(..n);
    }
    sqlx::query(
        "update ask_threads set messages=$3,updated_at=now() where company_id=$1 and agent=$2",
    )
    .bind(company)
    .bind(agent)
    .bind(messages)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    let _ = who;
    Ok(json!({"ok":true}))
}

/// X OAuth uses the same AES-GCM wire format as Node, with no tokens in responses or errors.
#[derive(Clone)]
pub(crate) struct XImport {
    pub id: String,
    pub secret: String,
    pub key: gtm_auth::sealed::Keys,
    pub base: String,
    pub auth: String,
    pub redirect: String,
}
impl XImport {
    fn from_env(api: &Api) -> Option<Self> {
        let id = std::env::var("X_CLIENT_ID")
            .ok()
            .filter(|s| !s.is_empty())?;
        let secret = std::env::var("X_CLIENT_SECRET")
            .ok()
            .filter(|s| !s.is_empty())?;
        // Sealed secrets v2 (X_TOKEN_KEY or SEAL_MASTER_KEY); the old `x-tokens:<client secret>` key only opens old rows.
        let key = gtm_auth::sealed::Keys::from_env(gtm_auth::sealed::Purpose::X);
        Some(Self {
            id,
            secret,
            key,
            base: "https://api.x.com/2".into(),
            auth: "https://x.com/i/oauth2/authorize".into(),
            redirect: std::env::var("X_REDIRECT_URI")
                .ok()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("{}/api/imports/x/callback", api.app_url)),
        })
    }
    /// What a company's X tokens seal is tied to (its `x_import_tokens` row).
    pub(crate) fn ctx(ws: &str) -> String {
        format!("x_import_tokens|{ws}")
    }
    pub(crate) fn seal(&self, ws: &str, t: &Value) -> Result<String, String> {
        self.key
            .seal(&Self::ctx(ws), t.to_string().as_bytes())
            .map_err(|_| "failed".into())
    }
    pub(crate) fn open(&self, ws: &str, s: &str) -> Option<Value> {
        serde_json::from_slice(&self.key.open(&Self::ctx(ws), s)?.plain).ok()
    }
    fn http(&self) -> reqwest::Client {
        gtm_providers::http_builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(60))
            .build()
            .expect("http")
    }
    async fn token(&self, params: &[(&str, &str)]) -> Result<Value, String> {
        let r = self
            .http()
            .post(format!("{}/oauth2/token", self.base))
            .basic_auth(&self.id, Some(&self.secret))
            .form(params)
            .send()
            .await
            .map_err(|_| "failed")?;
        if !r.status().is_success() {
            return Err(format!("token_{}", r.status().as_u16()));
        }
        r.json().await.map_err(|_| "failed".into())
    }
    pub(crate) async fn callback(
        &self,
        db: &gtm_db::PgPool,
        ws: &str,
        q: &HashMap<String, String>,
        cookie: &str,
    ) -> Result<(), String> {
        let get = |k: &str| q.get(k).map_or("", String::as_str);
        if !get("error").is_empty() {
            return Err("denied".into());
        }
        let mut parts = cookie.split('.');
        let state = parts.next().unwrap_or("");
        let verifier = parts.next().unwrap_or("");
        if get("code").is_empty()
            || state.is_empty()
            || verifier.is_empty()
            || !same_state(get("state"), state)
        {
            return Err("bad_state".into());
        }
        let t = self
            .token(&[
                ("grant_type", "authorization_code"),
                ("code", get("code")),
                ("redirect_uri", &self.redirect),
                ("code_verifier", verifier),
                ("client_id", &self.id),
            ])
            .await?;
        let r = self
            .http()
            .get(format!("{}/users/me", self.base))
            .bearer_auth(string(&t["access_token"]))
            .send()
            .await
            .map_err(|_| "failed")?;
        if !r.status().is_success() {
            return Err(format!("me_{}", r.status().as_u16()));
        }
        let me: Value = r.json().await.map_err(|_| "failed")?;
        let mut tokens = json!({"access":t["access_token"],"expires":chrono::Utc::now().timestamp_millis()+t["expires_in"].as_i64().unwrap_or(0)*1000,"userId":me["data"]["id"],"handle":me["data"]["username"]});
        if let Some(r) = t.get("refresh_token") {
            tokens["refresh"] = r.clone();
        }
        sqlx::query("insert into x_import_tokens(workspace_id,sealed) values($1,$2) on conflict(workspace_id) do update set sealed=excluded.sealed,updated_at=now()").bind(ws).bind(self.seal(ws, &tokens)?).execute(db).await.map_err(|_|"failed")?;
        Ok(())
    }
    pub(crate) async fn fetch(&self, db: &gtm_db::PgPool, ws: &str) -> Result<Vec<Value>, String> {
        let sealed: Option<String> =
            sqlx::query_scalar("select sealed from x_import_tokens where workspace_id=$1")
                .bind(ws)
                .fetch_optional(db)
                .await
                .map_err(|_| "failed")?;
        let Some(sealed) = sealed else {
            return Err("not_connected".into());
        };
        let opened = self.key.open(&Self::ctx(ws), &sealed).ok_or("failed")?;
        let mut t: Value = serde_json::from_slice(&opened.plain).map_err(|_| "failed")?;
        // Sealed the old way: written back as v2 (only if the row still holds what was read).
        if opened.stale
            && let Ok(now) = self.seal(ws, &t)
        {
            let _ = sqlx::query(
                "update x_import_tokens set sealed=$3 where workspace_id=$1 and sealed=$2",
            )
            .bind(ws)
            .bind(&sealed)
            .bind(now)
            .execute(db)
            .await;
        }
        if t["expires"].as_i64().unwrap_or(0) - 60_000 < chrono::Utc::now().timestamp_millis()
            && js::truthy(&t["refresh"])
        {
            let n = self
                .token(&[
                    ("grant_type", "refresh_token"),
                    ("refresh_token", &string(&t["refresh"])),
                    ("client_id", &self.id),
                ])
                .await?;
            t["access"] = n["access_token"].clone();
            if let Some(r) = n.get("refresh_token") {
                t["refresh"] = r.clone();
            }
            t["expires"] = json!(
                chrono::Utc::now().timestamp_millis()
                    + n["expires_in"].as_i64().unwrap_or(0) * 1000
            );
            sqlx::query(
                "update x_import_tokens set sealed=$2,updated_at=now() where workspace_id=$1",
            )
            .bind(ws)
            .bind(self.seal(ws, &t)?)
            .execute(db)
            .await
            .map_err(|_| "failed")?;
        }
        let mut items: Vec<Value> = vec![];
        let mut cursor = String::new();
        loop {
            let mut url = url::Url::parse(&format!(
                "{}/users/{}/bookmarks",
                self.base,
                string(&t["userId"])
            ))
            .map_err(|_| "failed")?;
            {
                let mut q = url.query_pairs_mut();
                q.extend_pairs([
                    ("max_results", "100"),
                    ("expansions", "author_id"),
                    ("tweet.fields", "created_at,text"),
                    ("user.fields", "name,username"),
                ]);
                if !cursor.is_empty() {
                    q.append_pair("pagination_token", &cursor);
                }
            }
            let mut page = None;
            for attempt in 0..4 {
                let r = self
                    .http()
                    .get(url.clone())
                    .bearer_auth(string(&t["access"]))
                    .send()
                    .await
                    .map_err(|_| "failed")?;
                if r.status().as_u16() == 429 {
                    let reset = r
                        .headers()
                        .get("x-rate-limit-reset")
                        .and_then(|x| x.to_str().ok())
                        .and_then(|x| x.parse::<i64>().ok())
                        .unwrap_or(0)
                        * 1000;
                    let ms = (reset - chrono::Utc::now().timestamp_millis()).clamp(2000, 60000)
                        * (attempt + 1);
                    tokio::time::sleep(std::time::Duration::from_millis(ms as u64)).await;
                    continue;
                }
                if !r.status().is_success() {
                    return Err(format!("bookmarks_{}", r.status().as_u16()));
                }
                page = Some(r.json::<Value>().await.map_err(|_| "failed")?);
                break;
            }
            let p = page.ok_or("rate_limited")?;
            for tw in p["data"].as_array().into_iter().flatten() {
                let a = p["includes"]["users"]
                    .as_array()
                    .and_then(|a| a.iter().find(|a| a["id"] == tw["author_id"]));
                let handle = a.and_then(|a| a["username"].as_str());
                let item = json!({"id":tw["id"],"text":tw["text"],"url":format!("https://x.com/{}/status/{}",handle.unwrap_or("i"),string(&tw["id"])),"author":a.and_then(|a|a["name"].as_str()).unwrap_or(""),"handle":handle.unwrap_or(""),"at":tw["created_at"].as_str().unwrap_or("")});
                if let Some(i) = items.iter().position(|x| x["id"] == item["id"]) {
                    items[i] = item;
                } else {
                    items.push(item);
                }
            }
            cursor = string(&p["meta"]["next_token"]);
            if cursor.is_empty() || items.len() >= 800 {
                break;
            }
        }
        sqlx::query("update x_import_tokens set last_sync=now(),imported=$2 where workspace_id=$1")
            .bind(ws)
            .bind(items.len() as i32)
            .execute(db)
            .await
            .map_err(|_| "failed")?;
        Ok(items)
    }
}
fn not_configured() -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(json!({"error":"not_configured"})),
    )
        .into_response()
}
pub async fn x_start(State(api): State<Api>, h: HeaderMap) -> Response {
    let _m = member!(api, h);
    let Some(x) = XImport::from_env(&api) else {
        return (StatusCode::SERVICE_UNAVAILABLE,Json(json!({"error":"not_configured","message":"X import isn't set up on this server yet"}))).into_response();
    };
    let mut state = [0; 24];
    let mut verifier = [0; 48];
    if getrandom::fill(&mut state).is_err() || getrandom::fill(&mut verifier).is_err() {
        return fail();
    }
    let state = gtm_auth::compat::token("", &state);
    let verifier = gtm_auth::compat::token("", &verifier);
    let mut url = url::Url::parse(&x.auth).expect("url");
    url.query_pairs_mut().extend_pairs([
        ("response_type", "code"),
        ("client_id", &x.id),
        ("redirect_uri", &x.redirect),
        (
            "scope",
            "bookmark.read tweet.read users.read offline.access",
        ),
        ("state", &state),
        (
            "code_challenge",
            &gtm_auth::compat::pkce_challenge(&verifier),
        ),
        ("code_challenge_method", "S256"),
    ]);
    (StatusCode::TEMPORARY_REDIRECT,[("location",url.to_string()),("set-cookie",format!("x_oauth={state}.{verifier}; Path=/api/imports/x; Max-Age=600; HttpOnly; SameSite=Lax{}",if std::env::var("NODE_ENV").as_deref()==Ok("production"){"; Secure"}else{""}))]).into_response()
}
pub async fn x_callback(State(api): State<Api>, h: HeaderMap, Query(q): Q) -> Response {
    let Some(x) = XImport::from_env(&api) else {
        return not_configured();
    };
    let cookie = h
        .get("cookie")
        .and_then(|x| x.to_str().ok())
        .unwrap_or("")
        .split(';')
        .filter_map(|x| x.trim().split_once('='))
        .find(|(k, _)| *k == "x_oauth")
        .map_or("", |(_, v)| v);
    let result = match api.member(&h).await {
        Ok(m) => x.callback(&api.db, &m.company_id, &q, cookie).await,
        Err(_) => Err("failed".into()),
    };
    let result = match result {
        Ok(_) => "connected",
        Err(e) if e == "denied" => "denied",
        Err(e) if e == "bad_state" => "expired",
        _ => "failed",
    };
    (
        StatusCode::TEMPORARY_REDIRECT,
        [
            (
                "location",
                format!(
                    "{}/swipe?import=x&result={result}",
                    api.app_url.trim_end_matches('/')
                ),
            ),
            (
                "set-cookie",
                "x_oauth=; Path=/api/imports/x; Max-Age=0".into(),
            ),
        ],
    )
        .into_response()
}
pub async fn x_status(State(api): State<Api>, h: HeaderMap) -> Response {
    let m = member!(api, h);
    let Some(x) = XImport::from_env(&api) else {
        return ok(json!({"configured":false,"connected":false}));
    };
    let row: Option<(bool, Option<chrono::DateTime<chrono::Utc>>, i32, String)> = sqlx::query_as(
        "select sync_daily,last_sync,imported,sealed from x_import_tokens where workspace_id=$1",
    )
    .bind(&m.company_id)
    .fetch_optional(&api.db)
    .await
    .ok()
    .flatten();
    if let Some((daily, at, n, sealed)) = row
        && let Some(t) = x.open(&m.company_id, &sealed)
    {
        let mut out = json!({"configured":true,"connected":true,"syncDaily":daily,"lastSync":at.map(|d|d.to_rfc3339_opts(chrono::SecondsFormat::Millis,true)),"imported":n});
        if let Some(handle) = t.get("handle") {
            out["handle"] = handle.clone();
        }
        return ok(out);
    }
    ok(json!({"configured":true,"connected":false}))
}
pub async fn x_sync(State(api): State<Api>, h: HeaderMap) -> Response {
    let m = member!(api, h);
    let Some(x) = XImport::from_env(&api) else {
        return not_configured();
    };
    match x.fetch(&api.db, &m.company_id).await {
        Ok(items) => ok(json!({"items":items})),
        Err(e) => error(
            if e == "not_connected" {
                StatusCode::CONFLICT
            } else {
                StatusCode::BAD_GATEWAY
            },
            if e == "not_connected" {
                "not_connected"
            } else {
                "failed"
            },
        ),
    }
}
pub async fn x_patch(State(api): State<Api>, h: HeaderMap, b: Bytes) -> Response {
    let m = member!(api, h);
    if XImport::from_env(&api).is_none() {
        return not_configured();
    }
    match sqlx::query("update x_import_tokens set sync_daily=$2 where workspace_id=$1")
        .bind(&m.company_id)
        .bind(js::truthy(&body(&b)["syncDaily"]))
        .execute(&api.db)
        .await
    {
        Ok(_) => ok(json!({"ok":true})),
        Err(_) => fail(),
    }
}
pub async fn x_delete(State(api): State<Api>, h: HeaderMap) -> Response {
    let m = member!(api, h);
    if XImport::from_env(&api).is_none() {
        return not_configured();
    }
    match sqlx::query("delete from x_import_tokens where workspace_id=$1")
        .bind(&m.company_id)
        .execute(&api.db)
        .await
    {
        Ok(_) => ok(json!({"ok":true})),
        Err(_) => fail(),
    }
}

pub(crate) fn same_state(a: &str, b: &str) -> bool {
    use sha2::{Digest, Sha256};
    let a = Sha256::digest(a.as_bytes());
    let b = Sha256::digest(b.as_bytes());
    a.iter().zip(b.iter()).fold(0u8, |v, (a, b)| v | (a ^ b)) == 0
}

// Buffer.from(text, "base64") accepts URL-safe letters, omitted padding and ignored nonalphabet bytes.
pub(crate) fn decode_image_base64(text: &str) -> Vec<u8> {
    use base64::{
        alphabet,
        engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
    };
    let mut clean = String::new();
    for c in text.chars() {
        if c == '=' {
            break;
        }
        match c {
            '-' => clean.push('+'),
            '_' => clean.push('/'),
            c if c.is_ascii_alphanumeric() || c == '+' || c == '/' => clean.push(c),
            _ => {}
        }
    }
    if clean.len() % 4 == 1 {
        clean.pop();
    }
    GeneralPurpose::new(
        &alphabet::STANDARD,
        GeneralPurposeConfig::new()
            .with_decode_padding_mode(DecodePaddingMode::Indifferent)
            .with_decode_allow_trailing_bits(true),
    )
    .decode(clean)
    .unwrap_or_default()
}
