use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

/// A raw HTTP/1.1 upstream that echoes what it got and streams a chunked body in two parts with a pause between.
async fn upstream() -> String {
    let l = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = l.local_addr().expect("addr");
    tokio::spawn(async move {
        loop {
            let Ok((mut s, _)) = l.accept().await else {
                return;
            };
            tokio::spawn(async move {
                let mut buf = vec![0u8; 65536];
                let mut got = Vec::new();
                loop {
                    let n = s.read(&mut buf).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    got.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&got).to_string();
                    if let Some(end) = text.find("\r\n\r\n") {
                        let len = text[..end]
                            .lines()
                            .find_map(|l| {
                                l.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                            })
                            .unwrap_or(0);
                        if got.len() >= end + 4 + len {
                            break;
                        }
                    }
                }
                let echo = String::from_utf8_lossy(&got).replace("\r\n", "\n");
                let head = "HTTP/1.1 201 Created\r\nset-cookie: a=1\r\nset-cookie: b=2\r\nx-up: yes\r\nconnection: x-up\r\ntransfer-encoding: chunked\r\n\r\n";
                let _ = s.write_all(head.as_bytes()).await;
                let part = format!("{:x}\r\n{echo}\r\n", echo.len());
                let _ = s.write_all(part.as_bytes()).await;
                tokio::time::sleep(Duration::from_millis(300)).await;
                let _ = s.write_all(b"5\r\nlater\r\n0\r\n\r\n").await;
            });
        }
    });
    format!("http://{addr}")
}

async fn gateway(up: &str) -> String {
    let l = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = l.local_addr().expect("addr");
    let app = super::app(up, None);
    tokio::spawn(async move {
        let _ = axum::serve(
            l,
            app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .await;
    });
    addr.to_string()
}

async fn raw(addr: &str, req: &str) -> String {
    let mut s = TcpStream::connect(addr).await.expect("connect");
    s.write_all(req.as_bytes()).await.expect("write");
    let mut out = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), s.read_to_end(&mut out)).await;
    String::from_utf8_lossy(&out).to_string()
}

#[tokio::test]
async fn passes_everything_through_and_streams() {
    let g = gateway(&upstream().await).await;
    let body = r#"{"x":1}"#;
    let req = format!(
        "POST /api/thing?a=1&b=two HTTP/1.1\r\nhost: localhost:3300\r\ncookie: sb=abc\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    let t0 = std::time::Instant::now();
    let out = raw(&g, &req).await;
    assert!(
        t0.elapsed() >= Duration::from_millis(250),
        "second chunk came after the pause"
    );
    assert!(out.starts_with("HTTP/1.1 201"), "{out}");
    let lower = out.to_ascii_lowercase();
    assert!(
        lower.contains("set-cookie: a=1") && lower.contains("set-cookie: b=2"),
        "both cookies kept: {out}"
    );
    assert!(
        !lower.contains("x-up: yes"),
        "header named in Connection is hop-by-hop: {out}"
    );
    // What Node received:
    assert!(out.contains("POST /api/thing?a=1&b=two HTTP/1.1"), "{out}");
    assert!(out.contains("host: localhost:3300"), "Host kept: {out}");
    assert!(out.contains("cookie: sb=abc"), "{out}");
    assert!(out.contains("x-forwarded-for: 127.0.0.1"), "{out}");
    assert!(out.contains(body), "{out}");
    assert!(out.contains("later"), "{out}");
}

#[tokio::test]
async fn upstream_down_is_502_and_own_health_works() {
    let g = gateway("http://127.0.0.1:1").await;
    let out = raw(
        &g,
        "GET /api/x HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n",
    )
    .await;
    assert!(out.starts_with("HTTP/1.1 502"), "{out}");
    let get =
        |path: &str| format!("GET {path} HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n");
    let out = raw(&g, &get("/api/health")).await;
    assert!(
        out.starts_with("HTTP/1.1 200") && out.ends_with(r#"{"ok":true}"#),
        "Rust answers Node's health itself: {out}"
    );
    let out = raw(&g, &get("/_gateway/health")).await;
    assert!(
        out.starts_with("HTTP/1.1 200")
            && out.contains(r#""node":false"#)
            && out.contains("rss_mb"),
        "{out}"
    );
}

/// `/api/state` against a real database, sign-in off (the local owner): load, first save, save on the current
/// version, a stale save gets 409 with the newer copy, a copy for another company is refused, bad input is 400,
/// and a brand change queues one rebuild of live pages.
#[tokio::test]
async fn state_route() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("workspace");
    let app = crate::api::routes(crate::api::Api::from_env(db.clone()), true);
    let call = |method: &str, uri: &str, body: serde_json::Value| {
        let app = app.clone();
        let req = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .body(if body.is_null() {
                Body::empty()
            } else {
                Body::from(body.to_string())
            })
            .expect("request");
        async move {
            let res = app.oneshot(req).await.expect("response");
            let status = res.status();
            let bytes = axum::body::to_bytes(res.into_body(), 1 << 20)
                .await
                .expect("body");
            (
                status,
                serde_json::from_slice::<serde_json::Value>(&bytes).unwrap_or_default(),
            )
        }
    };

    assert_eq!(
        call("GET", "/api/state?key=search", serde_json::json!(null)).await,
        (
            StatusCode::OK,
            serde_json::json!({"doc": null, "version": 0, "company": co})
        )
    );
    assert_eq!(
        call("GET", "/api/state?key=nope", serde_json::json!(null)).await,
        (
            StatusCode::BAD_REQUEST,
            serde_json::json!({"error": "Unknown state"})
        )
    );
    assert_eq!(
        call(
            "PUT",
            "/api/state",
            serde_json::json!({"key": "gtm", "doc": "text"})
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );

    let first = serde_json::json!({"key": "gtm", "doc": {"a": 1}, "version": 0, "company": co});
    assert_eq!(
        call("PUT", "/api/state", first.clone()).await,
        (StatusCode::OK, serde_json::json!({"version": 1}))
    );
    // A second "first save" (another tab) finds the row taken: 409 with what's there.
    assert_eq!(
        call("PUT", "/api/state", first).await,
        (
            StatusCode::CONFLICT,
            serde_json::json!({"conflict": true, "doc": {"a": 1}, "version": 1})
        )
    );
    let brand = serde_json::json!({"key": "gtm", "doc": {"a": 2, "creatives": {"brand": {"logoText": "Fernway"}}}, "version": 1});
    assert_eq!(
        call("PUT", "/api/state", brand).await,
        (StatusCode::OK, serde_json::json!({"version": 2}))
    );
    let stale = serde_json::json!({"key": "gtm", "doc": {"a": 3}, "version": 1});
    let (s, b) = call("PUT", "/api/state", stale).await;
    assert_eq!(
        (s, b["version"].clone(), b["doc"]["a"].clone()),
        (
            StatusCode::CONFLICT,
            serde_json::json!(2),
            serde_json::json!(2)
        )
    );
    let other = serde_json::json!({"key": "gtm", "doc": {"a": 9}, "version": 2, "company": "00000000-0000-4000-8000-00000000dead"});
    assert_eq!(
        call("PUT", "/api/state", other).await,
        (
            StatusCode::CONFLICT,
            serde_json::json!({"conflict": true, "otherCompany": true})
        )
    );
    let (s, b) = call("GET", "/api/state?key=gtm", serde_json::json!(null)).await;
    assert_eq!(
        (s, b["version"].clone()),
        (StatusCode::OK, serde_json::json!(2))
    );

    let jobs: Vec<String> =
        sqlx::query_scalar("select key from pipeline.job_queue where task = 'lp_brand_rebuild'")
            .fetch_all(&db)
            .await
            .expect("jobs");
    assert_eq!(
        jobs,
        [format!("lp-brand:{co}")],
        "the brand changed once: one rebuild queued"
    );
}

/// Connections routes on a fake Composio: paste the company's key (checked first), Connect gives the sign-in link,
/// the return from signing in lands on Connections at that tool, an unsigned webhook is refused.
#[tokio::test]
async fn connections_routes() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::json;
    use tower::ServiceExt;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{method, path},
    };
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::query("insert into workspaces (name) values ('Fernway')")
        .execute(&db)
        .await
        .expect("ws");
    let fake = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v3/connected_accounts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": []})))
        .mount(&fake)
        .await;
    Mock::given(method("GET")).and(path("/api/v3.1/auth_configs")).respond_with(ResponseTemplate::new(200).set_body_json(json!({"items": [{"id": "ac_1", "is_composio_managed": true, "toolkit": {"slug": "slack"}}]}))).mount(&fake).await;
    Mock::given(method("POST"))
        .and(path("/api/v3/connected_accounts/link"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"redirect_url": "https://connect.example/x", "connected_account_id": "ca_1"}),
        ))
        .mount(&fake)
        .await;
    let mut api = crate::api::Api::from_env(db.clone());
    api.composio_base = fake.uri();
    api.app_url = "https://app.example.com".into();
    let app = crate::api::routes(api, true);
    let call = |m: &str, uri: &str, body: &str| {
        let app = app.clone();
        let req = Request::builder()
            .method(m)
            .uri(uri)
            .header("content-type", "application/json")
            .body(Body::from(body.to_owned()))
            .expect("req");
        async move { app.oneshot(req).await.expect("res") }
    };
    let res = call("POST", "/api/connections/connect", r#"{"tool":"slack"}"#).await;
    assert_eq!(res.status(), StatusCode::CONFLICT, "no key yet");
    assert_eq!(
        call(
            "PUT",
            "/api/connections/key",
            r#"{"key":"ak_company_key_123"}"#
        )
        .await
        .status(),
        StatusCode::OK
    );
    let res = call("POST", "/api/connections/connect", r#"{"tool":"slack"}"#).await;
    assert_eq!(res.status(), StatusCode::OK);
    let body = axum::body::to_bytes(res.into_body(), 1 << 16)
        .await
        .expect("body");
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&body).expect("json"),
        json!({"url": "https://connect.example/x"})
    );
    let back = call(
        "GET",
        "/api/connections/callback?tool=slack&status=success",
        "",
    )
    .await;
    assert_eq!(
        (
            back.status(),
            back.headers()["location"].to_str().expect("loc")
        ),
        (
            StatusCode::SEE_OTHER,
            "https://app.example.com/connections#slack"
        )
    );
    let evil = call("GET", "/api/connections/callback?tool=//evil.com", "").await;
    assert_eq!(
        evil.headers()["location"].to_str().expect("loc"),
        "https://app.example.com/connections"
    );
    assert_eq!(
        call("POST", "/api/connections/webhook", "{}")
            .await
            .status(),
        StatusCode::UNAUTHORIZED
    );
}

/// The AI panel and the remote MCP route: thread access per company, writing off without an AI key, MCP needs a
/// sign-in or key and a read-only key lists only read tools.
#[tokio::test]
async fn agent_and_mcp_routes() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::{Value, json};
    use sha2::{Digest, Sha256};
    use tower::ServiceExt;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let ws: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let table = gtm_engine::tables::create_table(&db, &ws, "Untitled table", "company")
        .await
        .expect("t")
        .to_string();
    let th = gtm_tools::agent::create_thread(&db, &ws, &table)
        .await
        .expect("thread");
    let key = "gtm_testkey_0123456789";
    let hash: String = Sha256::digest(key.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    sqlx::query("insert into api_keys (workspace_id, name, prefix, hash, scopes) values ($1::uuid, 'CI key', 'gtm_test', $2, '{read}')")
        .bind(&ws).bind(&hash).execute(&db).await.expect("key");
    let app = crate::api::routes(crate::api::Api::from_env(db.clone()), true);
    let call = |m: &str, uri: String, auth: Option<&str>, body: Value| {
        let app = app.clone();
        let mut b = Request::builder()
            .method(m)
            .uri(uri)
            .header("content-type", "application/json");
        if let Some(a) = auth {
            b = b.header("authorization", format!("Bearer {a}"));
        }
        let req = b.body(Body::from(body.to_string())).expect("req");
        async move {
            let res = app.oneshot(req).await.expect("res");
            let status = res.status();
            let www = res
                .headers()
                .get("www-authenticate")
                .map(|v| v.to_str().unwrap_or("").to_owned());
            let bytes = axum::body::to_bytes(res.into_body(), 1 << 22)
                .await
                .expect("body");
            (
                status,
                serde_json::from_slice::<Value>(&bytes).unwrap_or(Value::Null),
                www,
            )
        }
    };
    let (s, v, _) = call(
        "GET",
        format!("/api/outbound/agent/{th}"),
        None,
        Value::Null,
    )
    .await;
    assert_eq!((s, v["status"].as_str()), (StatusCode::OK, Some("idle")));
    let (s, _, _) = call(
        "GET",
        "/api/outbound/agent/00000000-0000-0000-0000-000000000000".into(),
        None,
        Value::Null,
    )
    .await;
    assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, v, _) = call(
        "POST",
        format!("/api/outbound/agent/{th}"),
        None,
        json!({"text": "Skincare brands"}),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert!(v["items"].as_array().expect("items").iter().any(|i| {
        i["text"]
            .as_str()
            .is_some_and(|t| t.starts_with("Writing is off"))
    }));
    assert_eq!(
        call("POST", format!("/api/outbound/agent/{th}"), None, json!({}))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );

    let (s, _, www) = call(
        "POST",
        "/api/mcp".into(),
        None,
        json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    assert!(
        www.expect("www")
            .contains("/.well-known/oauth-protected-resource/api/mcp")
    );
    assert_eq!(
        call("POST", "/api/mcp".into(), Some("gtm_wrong"), json!({}))
            .await
            .0,
        StatusCode::UNAUTHORIZED
    );
    let (s, v, _) = call(
        "POST",
        "/api/mcp".into(),
        Some(key),
        json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["result"]["tools"].as_array().expect("tools").len(), 40);
    let (s, v, _) = call("POST", "/api/mcp".into(), Some(key), json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"list_tables","arguments":{}}})).await;
    assert_eq!(s, StatusCode::OK);
    assert!(
        v["result"]["content"][0]["text"]
            .as_str()
            .expect("t")
            .contains("Untitled table")
    );
    let used: bool = sqlx::query_scalar("select last_used_at is not null from api_keys")
        .fetch_one(&db)
        .await
        .expect("used");
    assert!(used);
}

/// `/api/meta` on a fake Graph API, sign-in off (the local owner, an admin): not connected, connect, pick with
/// `?options`, decide on a queued change, rules, Conversions API settings, and unknown actions.
#[tokio::test]
async fn meta_route() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::{Value, json};
    use tower::ServiceExt;
    use wiremock::{
        Mock, MockServer, ResponseTemplate,
        matchers::{method, path},
    };
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let fake = MockServer::start().await;
    let get = |p: &str, body: Value| {
        Mock::given(method("GET"))
            .and(path(format!("/v26.0/{p}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
    };
    get(
        "debug_token",
        json!({ "data": { "is_valid": true, "scopes": ["ads_management"], "expires_at": 0 } }),
    )
    .mount(&fake)
    .await;
    get("me", json!({ "id": "1", "name": "System user" }))
        .mount(&fake)
        .await;
    get("me/adaccounts", json!({ "data": [{ "id": "act_111", "name": "Fernway US", "account_status": 1, "currency": "USD" }] })).mount(&fake).await;
    get(
        "act_111/promote_pages",
        json!({ "data": [{ "id": "555", "name": "Fernway" }] }),
    )
    .mount(&fake)
    .await;
    get(
        "act_111/adspixels",
        json!({ "data": [{ "id": "777", "name": "Site pixel" }] }),
    )
    .mount(&fake)
    .await;
    let mut api = crate::api::Api::from_env(db.clone());
    api.meta.graph = fake.uri();
    api.meta.version = "v26.0".into();
    api.meta.key = gtm_auth::sealed::Keys::fixed(gtm_auth::sealed::Purpose::Meta, [7u8; 32]);
    let app = crate::api::routes(api, true);
    let call = |m: &str, uri: &str, body: Value| {
        let app = app.clone();
        let req = Request::builder()
            .method(m)
            .uri(uri)
            .header("content-type", "application/json")
            .body(Body::from(if body.is_null() {
                String::new()
            } else {
                body.to_string()
            }))
            .expect("req");
        async move {
            let res = app.oneshot(req).await.expect("res");
            let status = res.status();
            let b = axum::body::to_bytes(res.into_body(), 1 << 20)
                .await
                .expect("body");
            (
                status,
                serde_json::from_slice::<Value>(&b).unwrap_or_default(),
            )
        }
    };
    let (st, v) = call("GET", "/api/meta", Value::Null).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        v,
        json!({ "connected": false, "writes": [], "admin": true, "canDecide": true })
    );
    let (st, v) = call(
        "POST",
        "/api/meta",
        json!({ "action": "connect", "token": "nope" }),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert!(v["error"].as_str().unwrap_or("").contains("EAA"), "{v}");
    let (st, _) = call(
        "POST",
        "/api/meta",
        json!({ "action": "connect", "token": concat!("EA", "AB1234567890abcdefghijklmnopqrstuvwxyzABCDEFG") }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, v) = call("GET", "/api/meta?options=1&account=act_111", Value::Null).await;
    assert_eq!(v["options"]["pixels"][0]["id"], "777", "{v}");
    assert_eq!(v["capi"]["enabled"], false);
    let (st, v) = call("POST", "/api/meta", json!({ "action": "choose", "adAccountId": "act_111", "pageId": "555", "pixelId": "777", "dailyCapUsd": "150" })).await;
    assert_eq!(
        (st, v["dailyCapUsd"].as_f64()),
        (StatusCode::OK, Some(150.)),
        "{v}"
    );
    let (st, v) = call("POST", "/api/meta", json!({ "action": "capi", "enabled": true, "map": { "customer": "Purchase", "x": "Lead" } })).await;
    assert_eq!(
        (st, &v["map"]),
        (StatusCode::OK, &json!({ "customer": "Purchase" })),
        "{v}"
    );
    let (st, v) = call(
        "POST",
        "/api/meta",
        json!({ "action": "rules", "rules": { "enabled": true, "target_cpl_usd": 80 } }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let (_, v) = call("GET", "/api/meta", Value::Null).await;
    assert_eq!(
        (
            v["rules"]["enabled"].as_bool(),
            v["capi"]["enabled"].as_bool()
        ),
        (Some(true), Some(true)),
        "{v}"
    );
    assert_eq!(v["conversions"], json!([]));
    // A change an outside AI asked for waits for a person; deciding it here queues it.
    let id: String = sqlx::query_scalar("insert into ad_writes (company_id, platform, kind, payload, status, requested_by, via) values ($1::uuid, 'meta', 'set_status', '{\"adId\":\"123\",\"status\":\"ACTIVE\"}', 'needs_approval', 'AI', 'mcp') returning id::text")
        .bind(&co)
        .fetch_one(&db)
        .await
        .expect("write");
    let (st, v) = call(
        "POST",
        "/api/meta",
        json!({ "action": "decide", "id": id, "approve": false }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let status: String = sqlx::query_scalar("select status from ad_writes")
        .fetch_one(&db)
        .await
        .expect("s");
    assert_eq!(status, "declined");
    let (st, v) = call("POST", "/api/meta", json!({ "action": "what" })).await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Unknown request" })
        )
    );
    let (st, v) = call("POST", "/api/meta", json!({ "action": "disconnect" })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
}

/// Creatives' ad routes, sign-in off: empty lists, a missing research is 404, a finished picture shows with its
/// idea count, approve it, its file streams from the local folder (another company's key is 404), bad input is 400.
#[tokio::test]
async fn ads_routes() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::{Value, json};
    use tower::ServiceExt;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let dir = std::env::temp_dir().join(format!("gtm-ads-route-{}", std::process::id()));
    let mut api = crate::api::Api::from_env(db.clone());
    api.ads.files = gtm_files::Store {
        r2: None,
        local: dir.clone(),
        production: false,
    };
    let key = format!("ads/{co}/pic.png");
    api.ads
        .files
        .put(&key, &[0x89, 0x50, 0x4e, 0x47], "image/png")
        .await
        .expect("put");
    let app = crate::api::routes(api, true);
    let call = |m: &str, uri: &str, body: Value| {
        let app = app.clone();
        let req = Request::builder()
            .method(m)
            .uri(uri)
            .header("content-type", "application/json")
            .body(Body::from(if body.is_null() {
                String::new()
            } else {
                body.to_string()
            }))
            .expect("req");
        async move { app.oneshot(req).await.expect("res") }
    };
    let json_of = |res: axum::response::Response| async move {
        let st = res.status();
        let b = axum::body::to_bytes(res.into_body(), 1 << 20)
            .await
            .expect("body");
        (st, serde_json::from_slice::<Value>(&b).unwrap_or_default())
    };
    let (st, v) = json_of(call("GET", "/api/ads/engine", Value::Null).await).await;
    assert_eq!((st, v), (StatusCode::OK, json!({ "research": [] })));
    let (st, v) = json_of(
        call(
            "GET",
            "/api/ads/engine?view=research&id=00000000-0000-0000-0000-000000000000",
            Value::Null,
        )
        .await,
    )
    .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::NOT_FOUND,
            json!({ "error": "No such research" })
        )
    );
    let (st, _) = json_of(call("GET", "/api/ads/engine?view=nope", Value::Null).await).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (_, v) = json_of(call("GET", "/api/ads/engine?view=meta", Value::Null).await).await;
    assert_eq!(v, json!({ "meta": { "connected": false }, "adSets": [] }));

    let id: String = sqlx::query_scalar("insert into creatives (company_id, size, request, asset_key, status) values ($1::uuid, 'meta-4x5', '{}', $2, 'made') returning id::text")
        .bind(&co)
        .bind(&key)
        .fetch_one(&db)
        .await
        .expect("creative");
    let (_, v) = json_of(call("GET", "/api/ads/engine?view=creatives", Value::Null).await).await;
    assert_eq!(v["creatives"][0]["id"], json!(id));
    assert!(
        v["creatives"][0]["view"].is_null(),
        "no R2: the screen streams the file"
    );
    let (st, v) = json_of(
        call(
            "GET",
            &format!("/api/ads/engine?view=creative&id={id}"),
            Value::Null,
        )
        .await,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (v["children"].as_i64(), v["idea"].is_null()),
        (Some(0), true)
    );
    let (st, v) = json_of(
        call(
            "POST",
            "/api/ads/engine",
            json!({ "action": "status", "id": id, "status": "launched" }),
        )
        .await,
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{v}");
    let (st, v) = json_of(
        call(
            "POST",
            "/api/ads/engine",
            json!({ "action": "status", "id": id, "status": "approved" }),
        )
        .await,
    )
    .await;
    assert_eq!((st, v), (StatusCode::OK, json!({ "ok": true })));
    let (st, v) = json_of(
        call(
            "POST",
            "/api/ads/engine",
            json!({ "action": "upload", "id": id, "headline": "Close in 3 days" }),
        )
        .await,
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "Meta isn't connected: {v}");
    let (st, _) = json_of(call("POST", "/api/ads/engine", json!({ "action": "?" })).await).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    let res = call("GET", &format!("/api/ads/file?k={key}"), Value::Null).await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()["content-type"], "image/png");
    let other = call(
        "GET",
        "/api/ads/file?k=ads/00000000-0000-0000-0000-000000000000/pic.png",
        Value::Null,
    )
    .await;
    assert_eq!(other.status(), StatusCode::NOT_FOUND);
    let up = call(
        "GET",
        &format!("/api/ads/file?k=ads/{co}/../x.png"),
        Value::Null,
    )
    .await;
    assert_eq!(up.status(), StatusCode::NOT_FOUND);
    let _ = std::fs::remove_dir_all(dir);
}

/// Settings › Usage, sign-in off (the local owner): this month per agent, by day, and the history with CSV.
#[tokio::test]
async fn usage_routes() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::{Value, json};
    use tower::ServiceExt;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    for (agent, key, credits, status, user, steps) in [
        (
            "search",
            "search.rank_check",
            2.5,
            "settled",
            "engine",
            json!([{ "provider": "DataForSEO", "what": "rank", "outcome": "ok", "usd": 0.025 }]),
        ),
        (
            "outbound",
            "outbound.data",
            7.5,
            "settled",
            "local-owner",
            json!([]),
        ),
        (
            "search",
            "search.serp_analyze",
            1.0,
            "refunded",
            "engine",
            json!([]),
        ),
    ] {
        sqlx::query("insert into ledger (company_id, user_id, agent, action_key, credits, usd_cost, units, status, note, steps) values ($1::uuid,$2,$3,$4,$5,$6,1,$7,'',$8)")
            .bind(&co).bind(user).bind(agent).bind(key).bind(credits).bind(credits / 100.).bind(status).bind(steps)
            .execute(&db).await.expect("ledger");
    }
    let app = crate::api::routes(crate::api::Api::from_env(db.clone()), true);
    let get = |uri: &str| {
        let app = app.clone();
        let req = Request::builder()
            .uri(uri)
            .body(Body::empty())
            .expect("req");
        async move {
            let res = app.oneshot(req).await.expect("res");
            let st = res.status();
            let ct = res
                .headers()
                .get("content-type")
                .map(|v| v.to_str().unwrap_or("").to_owned());
            let b = axum::body::to_bytes(res.into_body(), 1 << 20)
                .await
                .expect("body");
            (st, ct, String::from_utf8_lossy(&b).into_owned())
        }
    };
    let (st, _, b) = get("/api/usage").await;
    assert_eq!(st, StatusCode::OK);
    let v: Value = serde_json::from_str(&b).expect("json");
    assert_eq!(v["used"], json!(10));
    assert_eq!(v["agents"].as_array().map(Vec::len), Some(2));
    assert!(
        v["prices"]["search.rank_check"]
            .as_f64()
            .is_some_and(|p| (p - 2.5).abs() < 1e-9),
        "measured: {}",
        v["prices"]["search.rank_check"]
    );
    let (_, _, b) = get("/api/usage/daily").await;
    let v: Value = serde_json::from_str(&b).expect("json");
    assert_eq!(
        (
            v["by"].as_str(),
            v["days"].as_array().map(Vec::len),
            &v["total"]
        ),
        (Some("day"), Some(30), &json!(10))
    );
    assert_eq!(
        v["days"][29]["pct"],
        json!(100),
        "today is last: {}",
        v["days"][29]
    );
    let (_, _, b) = get("/api/usage/daily?by=month").await;
    let v: Value = serde_json::from_str(&b).expect("json");
    assert_eq!(v["days"].as_array().map(Vec::len), Some(12));
    assert!(
        v["days"][11]["d"]
            .as_str()
            .is_some_and(|d| d.ends_with("-01"))
    );
    let (_, _, b) = get("/api/usage/history").await;
    let v: Value = serde_json::from_str(&b).expect("json");
    let rows = v["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 2, "refunded charges are left out");
    assert_eq!(
        (v["admin"].as_bool(), v["more"].is_null()),
        (Some(true), true)
    );
    let who: Vec<&str> = rows.iter().filter_map(|r| r["who"].as_str()).collect();
    assert!(
        who.contains(&"Outbound engine") && who.contains(&"You"),
        "{who:?}"
    );
    let (_, ct, csv) = get("/api/usage/history?csv=1").await;
    assert_eq!(ct.as_deref(), Some("text/csv; charset=utf-8"));
    assert!(csv.starts_with("When,Who,What,Result,Provider,Providers tried,Cost (USD)\n"));
    assert!(csv.contains("DataForSEO rank ok $0.025000"), "{csv}");
    let (st, _, _) = get("/api/usage/history?before=nope").await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}

/// Settings › Members, sign-in off (the local owner): list, invite by email (bad email, already on the team), invite
/// link, change a member, the owner can't be removed or demoted, domain join needs a real company domain.
#[tokio::test]
async fn members_route() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::{Value, json};
    use tower::ServiceExt;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String = sqlx::query_scalar(
        "insert into workspaces (name, domain) values ('Fernway', 'gmail.com') returning id::text",
    )
    .fetch_one(&db)
    .await
    .expect("ws");
    for (email, role) in [("ann@fernway.com", "owner"), ("bo@fernway.com", "member")] {
        sqlx::query(
            "insert into members (workspace_id, email, role, name) values ($1::uuid, $2, $3, '')",
        )
        .bind(&co)
        .bind(email)
        .bind(role)
        .execute(&db)
        .await
        .expect("member");
    }
    let app = crate::api::routes(crate::api::Api::from_env(db.clone()), true);
    let call = |m: &str, body: Value| {
        let app = app.clone();
        let req = Request::builder()
            .method(m)
            .uri("/api/access/members")
            .header("content-type", "application/json")
            .body(if body.is_null() {
                Body::empty()
            } else {
                Body::from(body.to_string())
            })
            .expect("req");
        async move {
            let res = app.oneshot(req).await.expect("res");
            let st = res.status();
            let b = axum::body::to_bytes(res.into_body(), 1 << 20)
                .await
                .expect("body");
            (st, serde_json::from_slice::<Value>(&b).unwrap_or_default())
        }
    };
    let (st, v) = call("GET", Value::Null).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["members"][0]["email"], "ann@fernway.com", "owner first");
    assert_eq!(
        (v["domain"].as_str(), v["domain_join"].as_bool()),
        (Some("gmail.com"), Some(false))
    );
    let post = |b: Value| call("POST", b);
    assert_eq!(
        post(json!({ "action": "invite_email", "email": "nope" })).await,
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "That email doesn't look right" })
        )
    );
    assert_eq!(
        post(json!({ "action": "invite_email", "email": " BO@fernway.com " }))
            .await
            .1,
        json!({ "error": "Already on the team" })
    );
    let (st, v) = post(json!({ "action": "invite_email", "email": "cy@fernway.com", "role": "owner", "access": { "pr": "edit", "x": "edit", "ads": "all" } })).await;
    // No email set up: the join link comes back to copy.
    assert_eq!(
        (st, &v["ok"], &v["emailed"], v["why"].as_str()),
        (
            StatusCode::OK,
            &json!(true),
            &json!(false),
            Some("Email isn't set up yet: Settings › Email and files")
        )
    );
    assert!(
        v["url"].as_str().is_some_and(|u| u.contains("/join?t=")),
        "{v}"
    );
    let (role, access): (String, Value) =
        sqlx::query_as("select role, access from invites where email = 'cy@fernway.com'")
            .fetch_one(&db)
            .await
            .expect("invite");
    assert_eq!(
        (role.as_str(), access),
        ("member", json!({ "pr": "edit" })),
        "owner isn't offered; unknown agents and levels dropped"
    );
    let (st, v) = post(json!({ "action": "invite_link", "role": "admin" })).await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        v["url"].as_str().is_some_and(|u| u.contains("/join?t=")) && !v["expires_at"].is_null(),
        "{v}"
    );
    let (_, v) = call("GET", Value::Null).await;
    assert_eq!(v["invites"].as_array().map(Vec::len), Some(2));
    assert_eq!(
        post(
            json!({ "action": "update", "email": "bo@fernway.com", "role": "admin", "name": "Bo" })
        )
        .await
        .0,
        StatusCode::OK
    );
    let (r, n): (String, String) =
        sqlx::query_as("select role, name from members where email = 'bo@fernway.com'")
            .fetch_one(&db)
            .await
            .expect("bo");
    assert_eq!((r.as_str(), n.as_str()), ("admin", "Bo"));
    assert_eq!(
        post(json!({ "action": "update", "email": "ann@fernway.com", "role": "member" }))
            .await
            .1,
        json!({ "error": "An owner's role can't change here" })
    );
    assert_eq!(
        post(json!({ "action": "remove", "email": "ann@fernway.com" }))
            .await
            .1,
        json!({ "error": "An owner can't be removed" })
    );
    assert_eq!(
        post(json!({ "action": "domain_join", "on": true })).await.1,
        json!({ "error": "Set a company domain first (not a free email domain)" })
    );
    sqlx::query("update workspaces set domain = 'fernway.com'")
        .execute(&db)
        .await
        .expect("domain");
    assert_eq!(
        post(json!({ "action": "domain_join", "on": true })).await,
        (StatusCode::OK, json!({ "ok": true }))
    );
    assert_eq!(
        post(json!({ "action": "remove", "email": "bo@fernway.com" }))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        post(json!({ "action": "x" })).await,
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Unknown action" })
        )
    );
}

/// Skills, play requests and who builds plays, sign-in off (the local owner).
#[tokio::test]
async fn skills_and_requests_routes() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::{Value, json};
    use tower::ServiceExt;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::query("insert into workspaces (name) values ('Fernway')")
        .execute(&db)
        .await
        .expect("ws");
    let app = crate::api::routes(crate::api::Api::from_env(db.clone()), true);
    let call = |m: &str, uri: &str, body: Value| {
        let app = app.clone();
        let req = Request::builder()
            .method(m)
            .uri(uri)
            .header("content-type", "application/json")
            .body(if body.is_null() {
                Body::empty()
            } else {
                Body::from(body.to_string())
            })
            .expect("req");
        async move {
            let res = app.oneshot(req).await.expect("res");
            let st = res.status();
            let b = axum::body::to_bytes(res.into_body(), 1 << 20)
                .await
                .expect("body");
            (st, serde_json::from_slice::<Value>(&b).unwrap_or_default())
        }
    };
    let (st, v) = call("GET", "/api/skills", Value::Null).await;
    assert_eq!(st, StatusCode::OK);
    let built = v["skills"].as_array().map_or(0, Vec::len);
    assert!(
        built > 0
            && v["mcpUrl"]
                .as_str()
                .is_some_and(|u| u.ends_with("/api/mcp")),
        "{v}"
    );
    let md = "---\nname: weekly-report\ndescription: Builds the weekly report every Monday for the team\n---\n\nStep one: read the numbers. Step two: write them up.";
    assert_eq!(
        call(
            "POST",
            "/api/skills",
            json!({ "action": "save", "markdown": md })
        )
        .await,
        (
            StatusCode::OK,
            json!({ "slug": "weekly-report", "version": 1 })
        )
    );
    call(
        "POST",
        "/api/skills",
        json!({ "action": "save", "markdown": md }),
    )
    .await;
    let (_, v) = call("GET", "/api/skills?slug=weekly-report", Value::Null).await;
    assert_eq!(
        (
            v["version"].as_i64(),
            v["versions"].as_array().map(Vec::len)
        ),
        (Some(2), Some(2)),
        "{v}"
    );
    assert_eq!(
        call("GET", "/api/skills?slug=nope", Value::Null).await,
        (
            StatusCode::NOT_FOUND,
            json!({ "error": "No skill called nope" })
        )
    );
    assert_eq!(
        call(
            "POST",
            "/api/skills",
            json!({ "action": "save", "markdown": "hi" })
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        call(
            "POST",
            "/api/skills",
            json!({ "action": "archive", "slug": "weekly-report" })
        )
        .await
        .1,
        json!({ "ok": true })
    );
    assert_eq!(
        call(
            "POST",
            "/api/skills",
            json!({ "action": "archive", "slug": "weekly-report" })
        )
        .await
        .1,
        json!({ "error": "Only the team's own skills can be removed" })
    );
    let (_, v) = call("GET", "/api/skills", Value::Null).await;
    assert_eq!(v["skills"].as_array().map_or(0, Vec::len), built);

    assert_eq!(
        call("POST", "/api/plays/requests", json!({ "text": "short" })).await,
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Say what the play should do" })
        )
    );
    let (st, v) = call(
        "POST",
        "/api/plays/requests",
        json!({ "agent": "abm", "text": "  Find companies hiring a RevOps lead  " }),
    )
    .await;
    assert_eq!(
        (
            st,
            v["status"].as_str(),
            v["text"].as_str(),
            v["agent"].as_str()
        ),
        (
            StatusCode::OK,
            Some("open"),
            Some("Find companies hiring a RevOps lead"),
            Some("abm")
        )
    );
    let (_, v) = call("GET", "/api/plays/requests?agent=abm", Value::Null).await;
    assert_eq!(v.as_array().map(Vec::len), Some(1));
    let (_, v) = call("GET", "/api/plays/requests", Value::Null).await;
    assert_eq!(v, json!([]), "outbound by default");
    assert_eq!(
        call("GET", "/api/plays/who", Value::Null).await.1,
        json!({ "builder": false, "canSwitch": true }),
        "not without the demo's Team view"
    );
}

/// The public table API with workspace keys: no key / bad key 401, read keys can't write, rows in (an auto-run
/// column starts on them), rows out, run a column.
#[tokio::test]
async fn v1_tables_routes() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::{Value, json};
    use tower::ServiceExt;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let t = gtm_engine::tables::create_table(&db, &co, "Leads", "company")
        .await
        .expect("table")
        .to_string();
    sqlx::query("insert into columns (table_id, key, name, kind, config, position) values ($1::uuid, 'score', 'Score', 'enrichment', '{\"op\":\"web.search\",\"auto_run\":true}', 99)")
        .bind(&t)
        .execute(&db)
        .await
        .expect("column");
    for (token, role) in [("gtm_readkey_123", "read"), ("gtm_editkey_123", "edit")] {
        sqlx::query("insert into api_keys (workspace_id, name, role, prefix, hash, scopes) values ($1::uuid, $2, $2, 'gtm_', $3, '{read}')")
            .bind(&co)
            .bind(role)
            .bind(gtm_auth::compat::hash_token(token))
            .execute(&db)
            .await
            .expect("key");
    }
    let app = crate::api::routes(crate::api::Api::from_env(db.clone()), true);
    let call = |m: &str, uri: String, auth: &str, body: Value| {
        let app = app.clone();
        let mut req = Request::builder()
            .method(m)
            .uri(uri)
            .header("content-type", "application/json");
        if !auth.is_empty() {
            req = req.header("authorization", format!("Bearer {auth}"));
        }
        let req = req
            .body(if body.is_null() {
                Body::empty()
            } else {
                Body::from(body.to_string())
            })
            .expect("req");
        async move {
            let res = app.oneshot(req).await.expect("res");
            let st = res.status();
            let b = axum::body::to_bytes(res.into_body(), 1 << 20)
                .await
                .expect("body");
            (st, serde_json::from_slice::<Value>(&b).unwrap_or_default())
        }
    };
    assert_eq!(
        call("GET", "/api/v1/tables".into(), "", Value::Null).await,
        (
            StatusCode::UNAUTHORIZED,
            json!({ "error": "Send your API key as Authorization: Bearer gtm_…" })
        )
    );
    assert_eq!(
        call("GET", "/api/v1/tables".into(), "gtm_nope", Value::Null).await,
        (
            StatusCode::UNAUTHORIZED,
            json!({ "error": "That key isn't valid" })
        )
    );
    let (st, v) = call(
        "GET",
        "/api/v1/tables".into(),
        "gtm_readkey_123",
        Value::Null,
    )
    .await;
    assert_eq!(
        (
            st,
            v["tables"][0]["name"].as_str(),
            v["tables"][0]["rows"].as_i64()
        ),
        (StatusCode::OK, Some("Leads"), Some(0))
    );
    let rows = format!("/api/v1/tables/{t}/rows");
    assert_eq!(
        call(
            "POST",
            rows.clone(),
            "gtm_readkey_123",
            json!({ "rows": [{ "name": "Acme" }] })
        )
        .await,
        (
            StatusCode::FORBIDDEN,
            json!({ "error": "This key can only read" })
        )
    );
    assert_eq!(
        call(
            "POST",
            rows.clone(),
            "gtm_editkey_123",
            json!({ "rows": [] })
        )
        .await
        .1,
        json!({ "error": "Send { rows: [...] }" })
    );
    assert_eq!(
        call(
            "POST",
            rows.clone(),
            "gtm_editkey_123",
            json!({ "rows": [{ "name": "Acme", "domain": "acme.com" }, { "name": "Globex" }] })
        )
        .await,
        (StatusCode::OK, json!({ "added": 2 }))
    );
    let auto: i64 = sqlx::query_scalar("select count(*) from runs")
        .fetch_one(&db)
        .await
        .expect("runs");
    assert_eq!(auto, 1, "the auto-run column started on the new rows");
    let (st, v) = call(
        "GET",
        format!("{rows}?limit=1"),
        "gtm_readkey_123",
        Value::Null,
    )
    .await;
    assert_eq!(
        (st, v["total"].as_i64(), v["rows"].as_array().map(Vec::len)),
        (StatusCode::OK, Some(2), Some(1)),
        "{v}"
    );
    assert_eq!(v["rows"][0]["values"]["name"], "Acme");
    assert!(v["rows"][0]["values"]["score"].is_null());
    assert_eq!(
        call(
            "GET",
            "/api/v1/tables/00000000-0000-0000-0000-000000000000/rows".into(),
            "gtm_readkey_123",
            Value::Null
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    let run = format!("/api/v1/tables/{t}/run");
    assert_eq!(
        call(
            "POST",
            run.clone(),
            "gtm_editkey_123",
            json!({ "column": "name" })
        )
        .await
        .1,
        json!({ "error": "That column has nothing to run" })
    );
    let (st, v) = call(
        "POST",
        run,
        "gtm_editkey_123",
        json!({ "column": "score", "which": "all" }),
    )
    .await;
    assert_eq!((st, v["ran"].as_i64()), (StatusCode::OK, Some(2)), "{v}");
}

/// An AI app signs in (OAuth 2.1 with PKCE): register, approve (local owner), swap the code, refresh (the old
/// refresh token stops working), and the access token opens the remote MCP.
#[tokio::test]
async fn oauth_routes() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use base64::Engine;
    use serde_json::{Value, json};
    use sha2::Digest;
    use tower::ServiceExt;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::query("insert into workspaces (name) values ('Fernway')")
        .execute(&db)
        .await
        .expect("ws");
    let app = crate::api::routes(crate::api::Api::from_env(db.clone()), true);
    let send = |m: &str, uri: &str, ct: &str, body: String| {
        let app = app.clone();
        let req = Request::builder()
            .method(m)
            .uri(uri)
            .header("content-type", ct)
            // Approving comes from our own page (the app's fromOurApp).
            .header("host", "app.test")
            .header("origin", "http://app.test")
            .body(Body::from(body))
            .expect("req");
        async move { app.oneshot(req).await.expect("res") }
    };
    let json_of = |res: axum::response::Response| async move {
        let st = res.status();
        let b = axum::body::to_bytes(res.into_body(), 1 << 20)
            .await
            .expect("body");
        (st, serde_json::from_slice::<Value>(&b).unwrap_or_default())
    };
    let (st, v) = json_of(
        send(
            "POST",
            "/api/oauth/register",
            "application/json",
            json!({ "client_name": "Claude", "redirect_uris": ["javascript:alert(1)"] })
                .to_string(),
        )
        .await,
    )
    .await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("invalid_redirect_uri"))
    );
    let (st, v) = json_of(
        send(
            "POST",
            "/api/oauth/register",
            "application/json",
            json!({ "client_name": "Claude", "redirect_uris": ["http://127.0.0.1:3000/cb"] })
                .to_string(),
        )
        .await,
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{v}");
    let client = v["client_id"].as_str().expect("id").to_owned();
    let verifier = "a".repeat(50);
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .encode(sha2::Sha256::digest(verifier.as_bytes()));
    // A loopback redirect on another port is allowed (RFC 8252).
    let form = format!(
        "client_id={client}&redirect_uri=http%3A%2F%2F127.0.0.1%3A4567%2Fcb&state=xyz&decision=approve&draft=1&code_challenge={challenge}"
    );
    let res = send(
        "POST",
        "/api/oauth/authorize",
        "application/x-www-form-urlencoded",
        form,
    )
    .await;
    assert_eq!(res.status(), StatusCode::SEE_OTHER);
    let loc = res.headers()["location"].to_str().expect("loc").to_owned();
    assert!(
        loc.starts_with("http://127.0.0.1:4567/cb?code=gtmk_") && loc.ends_with("&state=xyz"),
        "{loc}"
    );
    let code = url::Url::parse(&loc)
        .expect("url")
        .query_pairs()
        .find(|(k, _)| k == "code")
        .expect("code")
        .1
        .into_owned();
    let deny = send(
        "POST",
        "/api/oauth/authorize",
        "application/x-www-form-urlencoded",
        format!(
            "client_id={client}&redirect_uri=http%3A%2F%2F127.0.0.1%3A3000%2Fcb&decision=cancel"
        ),
    )
    .await;
    assert_eq!(
        deny.headers()["location"],
        "http://127.0.0.1:3000/cb?error=access_denied"
    );
    let (st, v) = json_of(
        send(
            "POST",
            "/api/oauth/token",
            "application/x-www-form-urlencoded",
            format!(
                "grant_type=authorization_code&client_id={client}&code={code}&code_verifier=wrong"
            ),
        )
        .await,
    )
    .await;
    assert_eq!(
        (st, v["error_description"].as_str()),
        (StatusCode::BAD_REQUEST, Some("code_verifier doesn't match"))
    );
    let (st, v) = json_of(send("POST", "/api/oauth/token", "application/json", json!({ "grant_type": "authorization_code", "client_id": client, "code": code, "code_verifier": verifier }).to_string()).await).await;
    assert_eq!(
        (st, v["scope"].as_str(), v["expires_in"].as_i64()),
        (StatusCode::OK, Some("read draft"), Some(3600)),
        "{v}"
    );
    let (st, _) = json_of(send("POST", "/api/oauth/token", "application/json", json!({ "grant_type": "authorization_code", "client_id": client, "code": code, "code_verifier": verifier }).to_string()).await).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "a code works once");
    let refresh = v["refresh_token"].as_str().expect("rt").to_owned();
    let (st, v2) = json_of(
        send(
            "POST",
            "/api/oauth/token",
            "application/x-www-form-urlencoded",
            format!("grant_type=refresh_token&refresh_token={refresh}"),
        )
        .await,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, v3) = json_of(
        send(
            "POST",
            "/api/oauth/token",
            "application/x-www-form-urlencoded",
            format!("grant_type=refresh_token&refresh_token={refresh}"),
        )
        .await,
    )
    .await;
    assert_eq!(
        (st, v3["error_description"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Sign in again"))
    );
    let access = v2["access_token"].as_str().expect("at");
    let req = Request::builder()
        .method("POST")
        .uri("/api/mcp")
        .header("authorization", format!("Bearer {access}"))
        .header("content-type", "application/json")
        .header("accept", "application/json, text/event-stream")
        .body(Body::from(
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }).to_string(),
        ))
        .expect("req");
    let res = app.clone().oneshot(req).await.expect("res");
    assert_eq!(
        res.status(),
        StatusCode::OK,
        "the new access token opens the MCP"
    );
}

/// Settings › Account, Organization and Your AI, sign-in off (the local owner).
#[tokio::test]
async fn account_org_agent_access_routes() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::{Value, json};
    use tower::ServiceExt;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String = sqlx::query_scalar(
        "insert into workspaces (name, domain, status) values ('Fernway', 'fernway.com', 'approved') returning id::text",
    )
    .fetch_one(&db)
    .await
    .expect("ws");
    sqlx::query("insert into members (workspace_id, email, role, name, joined_at) values ($1::uuid, 'bo@fernway.com', 'member', 'Bo', now())")
        .bind(&co)
        .execute(&db)
        .await
        .expect("member");
    let app = crate::api::routes(crate::api::Api::from_env(db.clone()), true);
    let call = |m: &str, uri: &str, body: Value| {
        let app = app.clone();
        let req = Request::builder()
            .method(m)
            .uri(uri)
            .header("content-type", "application/json")
            .body(if body.is_null() {
                Body::empty()
            } else {
                Body::from(body.to_string())
            })
            .expect("req");
        async move {
            let res = app.oneshot(req).await.expect("res");
            let st = res.status();
            let b = axum::body::to_bytes(res.into_body(), 1 << 20)
                .await
                .expect("body");
            (st, serde_json::from_slice::<Value>(&b).unwrap_or_default())
        }
    };
    let (st, v) = call("GET", "/api/account", Value::Null).await;
    assert_eq!(
        (
            st,
            v["domain"].as_str(),
            v["workspaces"][0]["role"].as_str()
        ),
        (StatusCode::OK, Some("fernway.com"), Some("owner")),
        "{v}"
    );
    assert_eq!(
        call("POST", "/api/account", json!({ "workspace": co }))
            .await
            .1,
        json!({ "ok": true })
    );
    let (st, v) = call("GET", "/api/org", Value::Null).await;
    assert_eq!(
        (
            st,
            v["org"]["name"].as_str(),
            v["workspaces"][0]["current"].as_bool()
        ),
        (StatusCode::OK, Some("Fernway"), Some(true)),
        "{v}"
    );
    assert_eq!(v["people"][0]["email"], "bo@fernway.com");
    assert_eq!(
        call(
            "POST",
            "/api/org",
            json!({ "action": "update", "name": "  " })
        )
        .await
        .1,
        json!({ "error": "Name the organization" })
    );
    assert_eq!(
        call(
            "POST",
            "/api/org",
            json!({ "action": "update", "logo": "http://x/a.png" })
        )
        .await
        .1,
        json!({ "error": "The logo must be an image" })
    );
    assert_eq!(
        call(
            "POST",
            "/api/org",
            json!({ "action": "update", "name": "Fernway Group", "logo": "https://x/a.png" })
        )
        .await
        .1,
        json!({ "ok": true })
    );
    let (st, v) = call(
        "POST",
        "/api/org",
        json!({ "action": "create_workspace", "name": "Fernway EU" }),
    )
    .await;
    assert_eq!(
        (st, v["name"].as_str()),
        (StatusCode::OK, Some("Fernway EU")),
        "{v}"
    );
    assert_eq!(
        call(
            "POST",
            "/api/org",
            json!({ "action": "create_workspace", "name": "fernway eu" })
        )
        .await
        .1,
        json!({ "error": "A workspace has that name" })
    );
    let (_, v) = call("GET", "/api/org", Value::Null).await;
    assert_eq!(
        (
            v["org"]["name"].as_str(),
            v["workspaces"].as_array().map(Vec::len)
        ),
        (Some("Fernway Group"), Some(2))
    );
    assert_eq!(
        call(
            "POST",
            "/api/org",
            json!({ "action": "transfer", "email": "nobody@x.com" })
        )
        .await
        .1,
        json!({ "error": "They need to be a member here first" })
    );
    assert_eq!(
        call(
            "POST",
            "/api/org",
            json!({ "action": "transfer", "email": "bo@fernway.com" })
        )
        .await
        .1,
        json!({ "ok": true })
    );
    let owners: i64 = sqlx::query_scalar(
        "select count(*) from members where email = 'bo@fernway.com' and role = 'owner'",
    )
    .fetch_one(&db)
    .await
    .expect("n");
    assert_eq!(owners, 1);
    assert_eq!(
        call("POST", "/api/org", json!({ "action": "?" })).await.1,
        json!({ "error": "Unknown action" })
    );
    let (st, v) = call("GET", "/api/agent-access", Value::Null).await;
    assert_eq!(
        (st, &v["apps"], &v["actions"]),
        (StatusCode::OK, &json!([]), &json!([])),
        "{v}"
    );
    assert_eq!(
        call(
            "POST",
            "/api/agent-access",
            json!({ "action": "disconnect", "id": "00000000-0000-0000-0000-000000000000" })
        )
        .await,
        (
            StatusCode::NOT_FOUND,
            json!({ "error": "That app isn't connected" })
        )
    );
    assert_eq!(
        call("POST", "/api/agent-access", json!({ "action": "x" }))
            .await
            .0,
        StatusCode::BAD_REQUEST
    );
}

/// Running: a queued Meta change shows with Cancel and can be cancelled once; the AI status names no key.
#[tokio::test]
async fn running_and_ai_routes() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::{Value, json};
    use tower::ServiceExt;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let id: String = sqlx::query_scalar("insert into ad_writes (company_id, platform, kind, payload, status, requested_by, via) values ($1::uuid, 'meta', 'set_budget', '{\"dailyBudgetUsd\":25}', 'queued', 'AI', 'mcp') returning id::text")
        .bind(&co)
        .fetch_one(&db)
        .await
        .expect("write");
    let app = crate::api::routes(crate::api::Api::from_env(db.clone()), true);
    let call = |m: &str, uri: &str, body: Value| {
        let app = app.clone();
        let req = Request::builder()
            .method(m)
            .uri(uri)
            .header("content-type", "application/json")
            .body(if body.is_null() {
                Body::empty()
            } else {
                Body::from(body.to_string())
            })
            .expect("req");
        async move {
            let res = app.oneshot(req).await.expect("res");
            let st = res.status();
            let b = axum::body::to_bytes(res.into_body(), 1 << 20)
                .await
                .expect("body");
            (st, serde_json::from_slice::<Value>(&b).unwrap_or_default())
        }
    };
    let (st, v) = call("GET", "/api/running", Value::Null).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["items"][0]["title"], "Setting a Meta ad set to $25 a day");
    assert_eq!(v["items"][0]["stop"], "Cancel");
    assert_eq!(
        call(
            "POST",
            "/api/running",
            json!({ "id": format!("meta:{id}") })
        )
        .await
        .1,
        json!({ "stopped": true })
    );
    let (st, v) = call(
        "POST",
        "/api/running",
        json!({ "id": format!("meta:{id}") }),
    )
    .await;
    assert_eq!(
        (st, v["error"].as_str()),
        (
            StatusCode::BAD_REQUEST,
            Some("It already started, so it can't be canceled; you can undo it once it's done")
        )
    );
    assert_eq!(
        call("POST", "/api/running", json!({ "id": "play:1" }))
            .await
            .1["error"],
        "This one can't be stopped; it finishes on its own"
    );
    assert_eq!(
        call("GET", "/api/running", Value::Null).await.1,
        json!({ "items": [] })
    );
    let (st, v) = call("GET", "/api/ai", Value::Null).await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        v.get("ready").is_some() && v.get("claude").is_some() && v["key"].is_null(),
        "{v}"
    );
}

/// Schedules: cards for every built-in (competitor ad checks start on), change timing, add and delete one, run now;
/// Activity: a ledger row in plain words and what's coming up.
#[tokio::test]
async fn schedules_and_activity_routes() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::{Value, json};
    use tower::ServiceExt;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String = sqlx::query_scalar("insert into workspaces (name, tz) values ('Fernway', 'America/Chicago') returning id::text")
        .fetch_one(&db)
        .await
        .expect("ws");
    let doc = json!({ "context": { "site": "https://fernway.com/", "country": "United States" }, "competitors": [{ "domain": "ironclad.com" }, { "domain": "off.com", "on": false }],
        "pages": [{ "keyword": "contract software", "state": "published" }], "prompts": [{ "id": "p1", "text": "best clm?" }] });
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'search', $2)")
        .bind(&co)
        .bind(&doc)
        .execute(&db)
        .await
        .expect("doc");
    sqlx::query("insert into ledger (company_id, agent, action_key, credits, usd_cost, units, why, status) values ($1::uuid, 'search', 'search.rank_check', 12, 0.12, 3, 'weekly', 'settled')")
        .bind(&co)
        .execute(&db)
        .await
        .expect("ledger");
    let app = crate::api::routes(crate::api::Api::from_env(db.clone()), true);
    let call = |m: &str, uri: &str, body: Value| {
        let app = app.clone();
        let req = Request::builder()
            .method(m)
            .uri(uri)
            .header("content-type", "application/json")
            .body(if body.is_null() {
                Body::empty()
            } else {
                Body::from(body.to_string())
            })
            .expect("req");
        async move {
            let res = app.oneshot(req).await.expect("res");
            let st = res.status();
            let b = axum::body::to_bytes(res.into_body(), 1 << 20)
                .await
                .expect("body");
            (st, serde_json::from_slice::<Value>(&b).unwrap_or_default())
        }
    };
    let (st, v) = call("GET", "/api/schedules", Value::Null).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["tz"], "America/Chicago");
    let cards = v["cards"].as_array().expect("cards");
    assert_eq!(cards.len(), 14);
    let card = |k: &str| cards.iter().find(|c| c["key"] == k).cloned().expect(k);
    assert_eq!(card("competitors.ads_linkedin")["enabled"], true);
    assert_eq!(card("search.rank_check")["enabled"], false);
    assert_eq!(
        card("search.rank_check")["covers"],
        "1 keyword from your plan"
    );
    assert_eq!(
        card("search.competitor_refresh")["covers"],
        "Your site and 1 competitor · Google in United States · their LinkedIn pages · competitors' site structure"
    );
    assert_eq!(
        card("workspace.site_reread")["covers"],
        "fernway.com · changed pages only"
    );
    assert_eq!(
        card("search.triggered")["describe"],
        "Automatic · once a week per competitor · up to 5 a month"
    );
    assert_eq!(
        card("search.rank_check")["next3"].as_array().map(Vec::len),
        Some(3)
    );
    assert_eq!(v["choices"]["competitors"], json!(["ironclad.com"]));
    assert_eq!(v["addable"].as_array().map(Vec::len), Some(4));
    let (st, v) = call(
        "POST",
        "/api/schedules",
        json!({ "key": "search.rank_check", "enabled": true, "cadence": { "every": "night" } }),
    )
    .await;
    assert_eq!(
        (st, v["error"].as_str()),
        (
            StatusCode::BAD_REQUEST,
            Some("Not a choice for this schedule")
        )
    );
    let (st, v) = call("POST", "/api/schedules", json!({ "key": "search.rank_check", "enabled": true, "cadence": { "every": "2weeks", "weekday": 2, "time": "08:15" } })).await;
    assert_eq!((st, v["ok"].as_bool()), (StatusCode::OK, Some(true)), "{v}");
    let (_, v) = call("GET", "/api/schedules", Value::Null).await;
    let rc = v["cards"]
        .as_array()
        .expect("cards")
        .iter()
        .find(|c| c["key"] == "search.rank_check")
        .cloned()
        .expect("rc");
    assert_eq!(
        (rc["enabled"].as_bool(), rc["describe"].as_str()),
        (Some(true), Some("Every 2 weeks · Tuesday · 8:15 AM"))
    );
    let (st, v) = call(
        "POST",
        "/api/schedules",
        json!({ "add": { "type": "search.rank_market", "params": { "market": "Mars" } } }),
    )
    .await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Pick a market"))
    );
    let (st, v) = call("POST", "/api/schedules", json!({ "add": { "type": "search.watch_competitor", "params": { "domain": "https://www.Ironclad.com/x", "market": "Canada" } } })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let key = v["key"].as_str().expect("key").to_owned();
    assert!(key.starts_with("search.watch_competitor#"));
    let (_, v) = call("GET", "/api/schedules", Value::Null).await;
    let w = v["cards"]
        .as_array()
        .expect("cards")
        .iter()
        .find(|c| c["key"] == json!(key))
        .cloned()
        .expect("added");
    assert_eq!(
        (
            w["title"].as_str(),
            w["covers"].as_str(),
            w["added"].as_bool()
        ),
        (
            Some("Watch ironclad.com"),
            Some("ironclad.com · Canada · Google and LinkedIn"),
            Some(true)
        )
    );
    assert_eq!(
        call(
            "POST",
            "/api/schedules",
            json!({ "key": "search.rank_check", "remove": true })
        )
        .await
        .1["error"],
        "Built-in schedules can be switched off, not deleted"
    );
    assert_eq!(
        call(
            "POST",
            "/api/schedules",
            json!({ "key": key, "remove": true })
        )
        .await
        .1,
        json!({ "ok": true })
    );
    assert_eq!(
        call(
            "POST",
            "/api/schedules",
            json!({ "key": "search.rank_check", "run": true })
        )
        .await
        .1,
        json!({ "queued": true })
    );
    let jobs: i64 =
        sqlx::query_scalar("select count(*) from pipeline.job_queue where task = 'schedule_run'")
            .fetch_one(&db)
            .await
            .unwrap_or(-1);
    assert_eq!(jobs, 1);
    assert_eq!(call("POST", "/api/schedules", json!({ "estimate": { "type": "search.ai_questions", "params": { "questions": "a\nb" } } })).await.0, StatusCode::OK);
    let (st, v) = call("GET", "/api/activity", Value::Null).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (
            v["rows"][0]["label"].as_str(),
            v["rows"][0]["unit"].as_str(),
            v["rows"][0]["units"].as_i64(),
            v["rows"][0]["agentLabel"].as_str()
        ),
        (
            Some("Checked rankings"),
            Some("keyword"),
            Some(3),
            Some("Search & AI")
        )
    );
    assert!(v["rows"][0].get("usd").is_none());
    assert_eq!(v["month"]["used"], 12);
    assert!(
        v["upcoming"]
            .as_array()
            .expect("up")
            .iter()
            .any(|u| u["label"]
                .as_str()
                .is_some_and(|l| l.starts_with("Rank check · "))),
        "{v}"
    );
    assert_eq!(
        call("GET", "/api/activity?why=monthly", Value::Null)
            .await
            .1["rows"],
        json!([])
    );
}

/// Providers: jobs with more than one provider and setting a default; brand logo: upload, read back, public link.
#[tokio::test]
async fn providers_and_logo_routes() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::{Value, json};
    use tower::ServiceExt;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::query("insert into workspaces (name) values ('Fernway')")
        .execute(&db)
        .await
        .expect("ws");
    let app = crate::api::routes(crate::api::Api::from_env(db.clone()), true);
    let send = |req: Request<Body>| {
        let app = app.clone();
        async move {
            let res = app.oneshot(req).await.expect("res");
            let st = res.status();
            let headers = res.headers().clone();
            let b = axum::body::to_bytes(res.into_body(), 1 << 22)
                .await
                .expect("body");
            (st, headers, b)
        }
    };
    let json_req = |m: &str, uri: &str, body: Value| {
        Request::builder()
            .method(m)
            .uri(uri)
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .expect("req")
    };
    let (st, _, b) = send(
        Request::get("/api/providers")
            .body(Body::empty())
            .expect("req"),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let v: Value = serde_json::from_slice(&b).expect("json");
    assert_eq!(v["canSet"], true);
    let jobs = v["jobs"].as_array().expect("jobs");
    assert!(!jobs.is_empty(), "{v}");
    let job = jobs[0]["job"].as_str().expect("job").to_owned();
    let provider = jobs[0]["choices"][0]["provider"]
        .as_str()
        .expect("p")
        .to_owned();
    let (st, _, b) = send(json_req(
        "POST",
        "/api/providers",
        json!({ "job": "nope", "provider": "x" }),
    ))
    .await;
    assert_eq!(
        (
            st,
            serde_json::from_slice::<Value>(&b).expect("j")["error"].as_str()
        ),
        (StatusCode::BAD_REQUEST, Some("That job has one provider"))
    );
    let (st, _, b) = send(json_req(
        "POST",
        "/api/providers",
        json!({ "job": job, "provider": "nobody" }),
    ))
    .await;
    assert_eq!(
        (
            st,
            serde_json::from_slice::<Value>(&b).expect("j")["error"].as_str()
        ),
        (StatusCode::BAD_REQUEST, Some("Not a provider for that job"))
    );
    let (st, _, _) = send(json_req(
        "POST",
        "/api/providers",
        json!({ "job": job, "provider": provider, "fallback": false }),
    ))
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, _, b) = send(
        Request::get("/api/providers")
            .body(Body::empty())
            .expect("req"),
    )
    .await;
    let v: Value = serde_json::from_slice(&b).expect("json");
    let j = v["jobs"]
        .as_array()
        .expect("jobs")
        .iter()
        .find(|x| x["job"] == json!(job))
        .cloned()
        .expect("job");
    assert_eq!(
        (
            j["pref"]["provider"].as_str(),
            j["pref"]["fallback"].as_bool()
        ),
        (Some(provider.as_str()), Some(false))
    );
    // A 1×1 PNG.
    let png: Vec<u8> = vec![
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, 0x49, 0x48, 0x44, 0x52, 0, 0,
        0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0x1F, 0x15, 0xC4, 0x89, 0, 0, 0, 13, 0x49, 0x44, 0x41,
        0x54, 0x78, 0x9C, 0x63, 0, 1, 0, 0, 5, 0, 1, 0x0D, 0x0A, 0x2D, 0xB4, 0, 0, 0, 0, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    let mut body = b"--X\r\ncontent-disposition: form-data; name=\"file\"; filename=\"logo.png\"\r\ncontent-type: image/png\r\n\r\n".to_vec();
    body.extend_from_slice(&png);
    body.extend_from_slice(b"\r\n--X--\r\n");
    let up = |origin: &'static str, body: Vec<u8>| {
        Request::post("/api/brand/logo")
            .header("content-type", "multipart/form-data; boundary=X")
            .header("origin", origin)
            .header("host", "localhost:3300")
            .body(Body::from(body))
            .expect("req")
    };
    assert_eq!(
        send(up("https://evil.example", body.clone())).await.0,
        StatusCode::FORBIDDEN
    );
    let (st, _, b) = send(up("http://localhost:3300", body)).await;
    let v: Value = serde_json::from_slice(&b).unwrap_or_default();
    if st == StatusCode::SERVICE_UNAVAILABLE {
        eprintln!("skipped logo read-back: uploads not set up");
        return;
    }
    assert_eq!(st, StatusCode::OK, "{v}");
    let key = v["key"].as_str().expect("key").to_owned();
    assert!(key.starts_with("brand/") && key.ends_with(".png"));
    let (st, h, b) = send(
        Request::get(format!("/api/brand/logo?k={key}"))
            .body(Body::empty())
            .expect("req"),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        (h["content-type"].to_str().ok(), b.len()),
        (Some("image/png"), png.len())
    );
    assert_eq!(
        send(
            Request::get(format!("/api/brand/logo/public?k={key}"))
                .body(Body::empty())
                .expect("req")
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        send(
            Request::get("/api/brand/logo/public?k=ads/x/a.png")
                .body(Body::empty())
                .expect("req")
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        send(
            Request::get("/api/brand/logo?k=brand/other/logo-a.png")
                .body(Body::empty())
                .expect("req")
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
}

/// Results reads the warehouse behind the company wall: another company's rows never show.
#[tokio::test]
async fn results_route() {
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use serde_json::Value;
    use tower::ServiceExt;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let other: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Other') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    for c in [&co, &other] {
        sqlx::query("insert into wh.sources (company_id, source, status, enabled) values ($1::uuid, 'google_analytics', 'ok', true)")
            .bind(c)
            .execute(&db)
            .await
            .expect("source");
    }
    let yesterday = (chrono::Utc::now().date_naive() - chrono::Duration::days(1)).to_string();
    for (c, v) in [(&co, 40.0), (&other, 1000.0)] {
        sqlx::query("insert into wh.metrics_daily (company_id, source, day, metric, dims, dims_key, value) values ($1::uuid, 'google_analytics', $2::date, 'sessions', '{}', '', $3)")
            .bind(c)
            .bind(&yesterday)
            .bind(v)
            .execute(&db)
            .await
            .expect("metric");
    }
    let app = crate::api::routes(crate::api::Api::from_env(db.clone()), true);
    let res = app
        .clone()
        .oneshot(
            Request::get("/api/results?range=30d")
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);
    let b = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .expect("body");
    let v: Value = serde_json::from_slice(&b).expect("json");
    assert_eq!(v["data"]["web"]["sessions"]["now"], 40, "{v}");
    assert_eq!(v["data"]["range"], "30d");
    assert_eq!(v["data"]["sources"]["analytics"]["on"], true);
}

/// A page left mid-request: a change it asked for still runs to its end; a read stops with it.
#[tokio::test]
async fn a_change_finishes_when_the_page_is_left() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    let done = Arc::new(AtomicUsize::new(0));
    let d = done.clone();
    let slow = move || {
        let d = d.clone();
        async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            d.fetch_add(1, Ordering::SeqCst);
            "saved"
        }
    };
    let app = axum::Router::new()
        .route("/save", axum::routing::get(slow.clone()).post(slow))
        .route_layer(axum::middleware::from_fn(super::finish));
    let l = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = l.local_addr().expect("addr");
    tokio::spawn(async move { axum::serve(l, app).await.ok() });
    for (method, ends) in [("GET", 0), ("POST", 1)] {
        let mut s = TcpStream::connect(addr).await.expect("connect");
        s.write_all(
            format!("{method} /save HTTP/1.1\r\nhost: x\r\ncontent-length: 0\r\n\r\n").as_bytes(),
        )
        .await
        .expect("send");
        tokio::time::sleep(Duration::from_millis(80)).await;
        drop(s);
        tokio::time::sleep(Duration::from_millis(700)).await;
        assert_eq!(done.load(Ordering::SeqCst), ends, "{method}");
    }
}
