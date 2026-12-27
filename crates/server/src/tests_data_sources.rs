//! Settings › Where data comes from (`/api/b/data-sources`) on a real Postgres, the free checks against a local stub
//! (nothing leaves the machine): the view, picking a source, the Cloudflare account, the DataForSEO login, the
//! company's own Crawl4AI server, and the keys kept where the app keeps them.
use axum::body::Body;
use axum::http::{Request, StatusCode};
use gtm_connections::keys::secrets;
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn call(app: &axum::Router, m: &str, body: &str) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(m)
        .uri("/api/b/data-sources")
        .header("content-type", "application/json")
        .body(Body::from(body.to_owned()))
        .expect("req");
    let res = app.clone().oneshot(req).await.expect("res");
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .expect("body");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}
async fn post(app: &axum::Router, b: Value) -> (StatusCode, Value) {
    call(app, "POST", &b.to_string()).await
}
fn view(sources: [&str; 4], keys: Value) -> Value {
    json!({
        "sources": { "pages": sources[0], "search": sources[1], "seo": sources[2], "ai": sources[3] },
        "supports": { "pages": ["treg", "firecrawl", "crawl4ai", "composio", "cloudflare"], "search": ["treg", "firecrawl", "dataforseo"],
            "seo": ["treg", "dataforseo"], "ai": ["treg", "dataforseo"] },
        "keys": keys,
    })
}
fn keys(on: &[&str]) -> Value {
    let mut m = serde_json::Map::new();
    for k in [
        "treg",
        "firecrawl",
        "composio",
        "cloudflare",
        "dataforseo",
        "crawl4ai",
    ] {
        m.insert(k.into(), json!(on.contains(&k)));
    }
    Value::Object(m)
}

#[tokio::test]
async fn where_data_comes_from() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String = sqlx::query_scalar(
        "insert into workspaces (name, created_at) values ('Fernway', now() - interval '1 day') returning id::text",
    )
    .fetch_one(&db)
    .await
    .expect("ws");
    let other: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Later Co') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let api = crate::api::Api::from_env(db.clone());
    let mut later = api.clone();
    later.auth = Arc::new(gtm_auth::member::Auth::Local {
        workspace_id: Some(other.clone()),
    });
    let app = crate::api::routes(api, true);
    let later = crate::api::routes(later, true);

    let (s, b) = call(&app, "GET", "").await;
    assert_eq!(
        (s, b),
        (
            StatusCode::OK,
            view(["treg", "treg", "treg", "treg"], keys(&[]))
        )
    );

    // Picking a source: kept as the app keeps it (sealed), back to treg removes it.
    let (s, b) = post(&app, json!({ "kind": "pages", "source": "firecrawl" })).await;
    assert_eq!(
        (s, b),
        (
            StatusCode::OK,
            view(["firecrawl", "treg", "treg", "treg"], keys(&[]))
        )
    );
    let row: String = sqlx::query_scalar(
        "select value from client_secrets where workspace_id::text = $1 and name = 'source:pages'",
    )
    .bind(&co)
    .fetch_one(&db)
    .await
    .expect("row");
    assert!(secrets::looks_sealed(&row));
    assert_eq!(
        secrets::get(&db, &co, "source:pages").await.expect("get"),
        Some("firecrawl".into())
    );
    let (s, b) = post(&app, json!({ "kind": "seo", "source": "firecrawl" })).await;
    assert_eq!(
        (s, b),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "That source doesn't cover this kind of data" })
        )
    );
    let (s, b) = post(&app, json!({ "kind": "toString", "source": "treg" })).await;
    assert_eq!(
        (s, b),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Something went wrong · try again" })
        )
    );
    let (s, b) = post(&app, json!({ "kind": ["pages"], "source": "treg" })).await;
    assert_eq!(
        (s, b),
        (
            StatusCode::OK,
            view(["treg", "treg", "treg", "treg"], keys(&[]))
        )
    );
    assert_eq!(
        secrets::get(&db, &co, "source:pages").await.expect("get"),
        None
    );
    // Nothing to do, or a body that isn't JSON: the view. A `null` body: the catch-all.
    assert_eq!(call(&app, "POST", "not json").await.0, StatusCode::OK);
    assert_eq!(
        call(&app, "POST", "null").await,
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Something went wrong · try again" })
        )
    );

    // Cloudflare: the account id next to its token; both make it count.
    let (s, b) = post(&app, json!({ "cloudflareAccount": "nope" })).await;
    assert_eq!(
        (s, b),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "The account ID is 32 letters and numbers (Cloudflare › your account › Overview)" })
        )
    );
    let (s, b) = post(
        &app,
        json!({ "cloudflareAccount": " 0123456789ABCDEF0123456789abcdef ", "kind": "pages", "source": "cloudflare" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::OK,
            view(["cloudflare", "treg", "treg", "treg"], keys(&[]))
        )
    );
    secrets::put(&db, &co, "key:cloudflare", Some("cf-token"))
        .await
        .expect("put");
    // The app's Settings › Keys saves the data key as `key:treg`: the old Settings screen reads the same row.
    secrets::put(&db, &co, "key:treg", Some("tk_saved_in_keys"))
        .await
        .expect("put");
    let (_, b) = call(&app, "GET", "").await;
    assert_eq!(b["keys"], keys(&["treg", "cloudflare"]));
    let req = Request::builder()
        .uri("/api/settings/data-source")
        .body(Body::empty())
        .expect("req");
    let res = app.clone().oneshot(req).await.expect("res");
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .expect("body");
    let old: Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(old["own"], true, "{old}");
    assert_eq!(
        gtm_connections::keys::data::get(&db, &co)
            .await
            .expect("get"),
        Some("tk_saved_in_keys".into())
    );

    // Crawl4AI for a company that isn't the install's first: only public addresses, refused before connecting.
    let (s, b) = post(&later, json!({ "crawl4aiUrl": "http://127.0.0.1:11235/" })).await;
    assert_eq!(
        (s, b),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Couldn't reach your Crawl4AI server: check its address. It must be a public address (port 80, 443 or 11235)" })
        )
    );
    let (s, b) = post(&app, json!({ "crawl4aiUrl": "localhost:11235" })).await;
    assert_eq!(
        (s, b),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Add your Crawl4AI server's address, like http://localhost:11235" })
        )
    );

    // The free checks go to a local stub.
    let stub = MockServer::start().await;
    let basic = |s: &str| {
        use base64::Engine;
        format!(
            "Basic {}",
            base64::engine::general_purpose::STANDARD.encode(s)
        )
    };
    Mock::given(method("GET"))
        .and(path("/appendix/user_data"))
        .and(header("authorization", basic("me@x.com:goodpass").as_str()))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({ "status_code": 20000, "tasks": [{ "result": [{ "money": { "balance": 12.5 } }] }] }),
        ))
        .mount(&stub)
        .await;
    Mock::given(method("GET"))
        .and(path("/appendix/user_data"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({ "status_code": 40100 })))
        .mount(&stub)
        .await;
    Mock::given(method("GET"))
        .and(path("/c4/health"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "status": "ok" })))
        .mount(&stub)
        .await;
    Mock::given(method("GET"))
        .and(path("/down/health"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&stub)
        .await;

    // The install's admin may use this machine's address (no stubbed sources yet: the admin's own rule).
    let (s, b) = post(
        &app,
        json!({ "crawl4aiUrl": format!("{}/c4//", stub.uri()), "crawl4aiToken": "  c4-token " }),
    )
    .await;
    assert_eq!(
        (s, b["said"].clone(), b["keys"]["crawl4ai"].clone()),
        (StatusCode::OK, json!("Crawl4AI connected"), json!(true)),
        "{b}"
    );
    assert_eq!(
        secrets::get(&db, &co, "key:crawl4ai-url")
            .await
            .expect("get"),
        Some(format!("{}/c4", stub.uri()))
    );
    assert_eq!(
        secrets::get(&db, &co, "key:crawl4ai-private")
            .await
            .expect("get"),
        Some("1".into())
    );
    assert_eq!(
        secrets::get(&db, &co, "key:crawl4ai").await.expect("get"),
        Some("c4-token".into())
    );
    let (s, b) = post(
        &app,
        json!({ "crawl4aiUrl": format!("{}/down", stub.uri()) }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Your Crawl4AI server answered 503" })
        )
    );

    gtm_providers::sources::set_source_bases(Some(gtm_providers::sources::Bases {
        dataforseo: stub.uri(),
        ..Default::default()
    }));
    for bad in ["nocolon", ":password", "me@x.com:abc", "me @x.com:password"] {
        let (s, b) = post(&app, json!({ "dataforseo": bad })).await;
        assert_eq!(
            (s, b),
            (
                StatusCode::BAD_REQUEST,
                json!({ "error": "Add the API login and API password" })
            ),
            "{bad}"
        );
    }
    let (s, b) = post(&app, json!({ "dataforseo": "me@x.com:wrongpass" })).await;
    assert_eq!(
        (s, b),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "DataForSEO didn't accept that login and password (from its API access page, not your site password)" })
        )
    );
    let (s, b) = post(&app, json!({ "dataforseo": " me@x.com:goodpass " })).await;
    gtm_providers::sources::set_source_bases(None);
    let mut want = view(
        ["cloudflare", "treg", "treg", "treg"],
        keys(&["treg", "cloudflare", "dataforseo", "crawl4ai"]),
    );
    want["said"] = json!("DataForSEO connected · $12.50 balance");
    assert_eq!((s, b), (StatusCode::OK, want));
    // Cloudflare picked for pages with both its token and account saved: live data counts as on for this company's
    // page reads, not for rankings, and not for anyone else.
    let p = gtm_providers::Providers::new(
        gtm_providers::Mode::Live,
        "http://127.0.0.1:9",
        None,
        Default::default(),
    )
    .expect("providers");
    gtm_providers::set_saved_key(&co, None);
    assert!(p.data_connected_for_endpoint(&co, "treg.web.extract"));
    assert!(!p.data_connected_for_endpoint(&co, "dataforseo.google.keywords.volume"));
    assert!(p.data_connected_for(&co));
    assert!(!p.data_connected_for(&other));
    assert!(!p.data_connected_for(""));
    assert_eq!(
        secrets::get(&db, &co, "key:dataforseo").await.expect("get"),
        Some("me@x.com:goodpass".into())
    );
    // Another company sees none of it.
    let (_, b) = call(&later, "GET", "").await;
    assert_eq!(b, view(["treg", "treg", "treg", "treg"], keys(&[])));
    // A data key still in Rust's old row counts as connected on the screen, as it does for calls.
    sqlx::query("insert into client_secrets (workspace_id, name, value) values ($1::uuid, 'TREG_TOKEN', $2)")
        .bind(&other)
        .bind(gtm_connections::keys::data::seal_old("tk_old_row").expect("seal"))
        .execute(&db)
        .await
        .expect("old row");
    let (_, b) = call(&later, "GET", "").await;
    assert_eq!(b["keys"], keys(&["treg"]));
}
