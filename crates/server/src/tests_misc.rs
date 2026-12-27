//! Hand-written Node expectations; all HTTP targets below are 127.0.0.1 fakes.
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use serde_json::{Value, json};
use tower::ServiceExt;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path, query_param},
};
async fn call(app: &axum::Router, method: &str, url: &str, b: Value) -> (StatusCode, Value) {
    let r = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(url)
                .header("host", "127.0.0.1")
                .header("origin", "http://127.0.0.1")
                .header("content-type", "application/json")
                .body(Body::from(b.to_string()))
                .expect("test value"),
        )
        .await
        .expect("test value");
    let status = r.status();
    let bytes = axum::body::to_bytes(r.into_body(), 12_000_000)
        .await
        .expect("test value");
    (status, serde_json::from_slice(&bytes).unwrap_or_default())
}
#[tokio::test]
async fn misc_routes() {
    let pg = gtm_db::testing::TempPg::start()
        .await
        .expect("PG_BIN must provide real Postgres");
    let db = gtm_db::connect(&pg.url, 4).await.expect("test value");
    let ws: String =
        sqlx::query_scalar("insert into workspaces(name) values('Misc') returning id::text")
            .fetch_one(&db)
            .await
            .expect("test value");
    let mut api = crate::api::Api::from_env(db.clone());
    // The Ask answer runs in the background: never on a real AI.
    api.search.ai = None;
    let app = crate::api::routes(api, true);
    assert_eq!(
        call(&app, "GET", "/api/ask/nope", Value::Null).await,
        (StatusCode::NOT_FOUND, json!({"error":"Unknown"}))
    );
    assert_eq!(
        call(&app, "POST", "/api/ask/cmo", json!({})).await,
        (
            StatusCode::BAD_REQUEST,
            json!({"error":"Type a question first"})
        )
    );
    let (status, asked) = call(&app, "POST", "/api/ask/cmo", json!({"message":"Hello"})).await;
    assert_eq!(status, StatusCode::OK, "{asked}");
    assert_eq!(asked["messages"][1]["pending"], true);
    assert_eq!(
        call(&app, "POST", "/api/todo", json!({})).await,
        (StatusCode::BAD_REQUEST, json!({"error":"Which card?"}))
    );
    sqlx::query("insert into todo_cards(id,company_id,title) values('card',$1,'Review'),('other','another-company','Hidden')").bind(&ws).execute(&db).await.expect("test value");
    let (status, v) = call(&app, "GET", "/api/todo", Value::Null).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(v["cards"].as_array().expect("test value").len(), 1);
    assert_eq!(v["cards"][0]["id"], "card");
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/todo",
            json!({"id":"other","status":"done"})
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/todo",
            json!({"id":"card","status":"unknown"})
        )
        .await
        .1,
        json!({"ok":true})
    );
    let status: String = sqlx::query_scalar("select status from todo_cards where id='card'")
        .fetch_one(&db)
        .await
        .expect("test value");
    assert_eq!(status, "dismissed");
    assert_eq!(
        call(&app, "GET", "/api/todo", Value::Null).await.1,
        json!({"cards":[]})
    );
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/content/image",
            json!({"data":"invalid"})
        )
        .await,
        (
            StatusCode::BAD_REQUEST,
            json!({"error":"Pick a PNG, JPG or WebP picture"})
        )
    );
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/content/image",
            json!({"data":"data:image/png;base64,YWJj"})
        )
        .await,
        (
            StatusCode::BAD_REQUEST,
            json!({"error":"Pick a PNG, JPG or WebP picture under 8 MB"})
        )
    );
    let (_, v) = call(
        &app,
        "POST",
        "/api/content/image",
        json!({"data":"data:image/png;base64,iVBORw=="}),
    )
    .await;
    assert!(
        v["key"]
            .as_str()
            .expect("test value")
            .starts_with(&format!("infographics/{ws}/blog-"))
    );
    assert_eq!(
        call(&app, "GET", "/api/oauth/meta/nope", Value::Null).await,
        (StatusCode::NOT_FOUND, json!({"error":"not_found"}))
    );
    let (_, v) = call(
        &app,
        "GET",
        "/api/oauth/meta/authorization-server",
        Value::Null,
    )
    .await;
    assert_eq!(v["scopes_supported"], json!(["read", "draft"]));
    assert_eq!(
        call(&app, "GET", "/api/imports/x/status", Value::Null)
            .await
            .1,
        json!({"configured":false,"connected":false})
    );
    for verb in ["POST", "PATCH", "DELETE"] {
        assert_eq!(
            call(&app, verb, "/api/imports/x/sync", json!({})).await,
            (
                StatusCode::SERVICE_UNAVAILABLE,
                json!({"error":"not_configured"})
            )
        );
    }
    let (_, v) = call(&app, "GET", "/api/tools?q=zzzznoresult", Value::Null).await;
    assert_eq!(v["tools"], json!([]));
    assert_eq!(v["live"], false);
    assert_eq!(
        call(&app, "POST", "/api/tools", json!({"id":"unknown"})).await,
        (StatusCode::NOT_FOUND, json!({"error":"No such tool"}))
    );
    let (_, v) = call(&app, "GET", "/api/alerts", Value::Null).await;
    assert!(v["alerts"].is_array());
}
#[tokio::test]
async fn misc_x_oauth_and_bookmarks() {
    let pg = gtm_db::testing::TempPg::start()
        .await
        .expect("PG_BIN must provide real Postgres");
    let db = gtm_db::connect(&pg.url, 4).await.expect("test value");
    let mock = MockServer::start().await;
    let x = crate::api::misc::XImport {
        id: "fake-id".into(),
        secret: "fake-secret".into(),
        key: gtm_auth::sealed::Keys::fixed(gtm_auth::sealed::Purpose::X, [7; 32]),
        base: mock.uri(),
        auth: format!("{}/authorize", mock.uri()),
        redirect: "http://127.0.0.1/callback".into(),
    };
    let mut q = std::collections::HashMap::from([
        ("code".into(), "fake-code".into()),
        ("state".into(), "state".into()),
    ]);
    assert_eq!(
        x.callback(&db, "workspace", &q, "different.verifier")
            .await
            .expect_err("expected refusal"),
        "bad_state"
    );
    q.insert("error".into(), "access_denied".into());
    assert_eq!(
        x.callback(&db, "workspace", &q, "state.verifier")
            .await
            .expect_err("expected refusal"),
        "denied"
    );
    q.remove("error");
    Mock::given(method("POST"))
        .and(path("/oauth2/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({"access_token":"fake-access","refresh_token":"fake-refresh","expires_in":3600}),
        ))
        .expect(1)
        .mount(&mock)
        .await;
    Mock::given(path("/users/me"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"data":{"id":"123","username":"reader"}})),
        )
        .expect(1)
        .mount(&mock)
        .await;
    x.callback(&db, "workspace", &q, "state.verifier")
        .await
        .expect("test value");
    let sealed: String =
        sqlx::query_scalar("select sealed from x_import_tokens where workspace_id='workspace'")
            .fetch_one(&db)
            .await
            .expect("test value");
    assert!(!sealed.contains("fake-access"));
    assert!(sealed.starts_with("v2."), "sealed secrets v2");
    let token: Value = x.open("workspace", &sealed).expect("test value");
    assert!(
        x.open("other-workspace", &sealed).is_none(),
        "tied to its row"
    );
    assert_eq!(token["access"], "fake-access");
    Mock::given(path("/users/123/bookmarks")).and(query_param("pagination_token","next")).respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[{"id":"1","text":"updated","author_id":"missing"},{"id":"2","text":"second","author_id":"missing"}]}))).expect(1).mount(&mock).await;
    Mock::given(path("/users/123/bookmarks")).and(query_param("max_results","100")).respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[{"id":"1","text":"first","author_id":"a"}],"includes":{"users":[{"id":"a","username":"author","name":"Author"}]},"meta":{"next_token":"next"}}))).with_priority(10).expect(1).mount(&mock).await;
    let items = x.fetch(&db, "workspace").await.expect("test value");
    assert_eq!(items,json!([{"id":"1","text":"updated","url":"https://x.com/i/status/1","author":"","handle":"","at":""},{"id":"2","text":"second","url":"https://x.com/i/status/2","author":"","handle":"","at":""}]).as_array().expect("test value").clone());
    assert_eq!(
        x.fetch(&db, "missing").await.expect_err("expected refusal"),
        "not_connected"
    );
    let n: i32 =
        sqlx::query_scalar("select imported from x_import_tokens where workspace_id='workspace'")
            .fetch_one(&db)
            .await
            .expect("test value");
    assert_eq!(n, 2);
}

#[cfg(test)]
mod pure_tests {
    use crate::api::misc::{XImport, decode_image_base64, same_state};
    use serde_json::json;
    #[test]
    fn misc_handwritten_node_cases() {
        assert_eq!(decode_image_base64("iVBORw=="), vec![137, 80, 78, 71]);
        assert_eq!(decode_image_base64("iV!BO Rw"), vec![137, 80, 78, 71]);
        assert_eq!(decode_image_base64("__8"), vec![255, 255]);
        assert_eq!(decode_image_base64("a"), Vec::<u8>::new());
        assert!(same_state("state", "state"));
        assert!(!same_state("state", "different"));
        let x = XImport {
            id: String::new(),
            secret: String::new(),
            key: gtm_auth::sealed::Keys::fixed(gtm_auth::sealed::Purpose::X, [7; 32]),
            base: String::new(),
            auth: String::new(),
            redirect: String::new(),
        };
        let t = json!({"access":"fake", "userId":"123", "expires":12345});
        let sealed = x.seal("ws", &t).expect("seal");
        assert_eq!(x.open("ws", &sealed), Some(t.clone()));
        assert!(x.open("ws2", &sealed).is_none());
        assert!(x.open("ws", "bad.seal").is_none());
        // An X token sealed the old way (v1, with the old key) still opens.
        let mut iv = [3u8; 12];
        iv[0] = 9;
        let old = gtm_auth::compat::seal(&[7; 32], &iv, t.to_string().as_bytes()).expect("v1");
        assert_eq!(x.open("ws", &old), Some(t));
    }
}

/// Suggestion cards in the screen's language: GET /api/v/chief.suggestions with `x-gtm-lang: de` answers in German,
/// without it in English (cards are stored once as messages and rendered for whoever looks).
#[tokio::test]
async fn suggestion_cards_follow_the_screen_language() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let ws: String = sqlx::query_scalar(
        "insert into workspaces (name, tz) values ('Lang', 'America/New_York') returning id::text",
    )
    .fetch_one(&db)
    .await
    .expect("ws");
    let me = gtm_auth::own::user_by_email(&db, "lang@example.com", "Lea Lang")
        .await
        .expect("me");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(&me.id)
        .bind(&ws)
        .execute(&db)
        .await
        .expect("role");
    let m = gtm_core::i18n::msg;
    sqlx::query(
        "insert into suggestions (company_id, agent, kind, subject_key, title, why, source, action, texts, day)
         values ($1::uuid, 'linkedin', 'linkedin.nothingScheduled', 'linkedin:calendar', 'Nothing is scheduled on LinkedIn for the next 7 days.',
                 'Nothing is on the calendar through Dec 30.', 'from your post calendar', $2, $3, current_date)",
    )
    .bind(&ws)
    .bind(json!({ "label": m("Plan next week", &[]), "open": { "agent": "linkedin", "panel": "plan", "params": {} } }))
    .bind(json!({
        "title": m("Nothing is scheduled on LinkedIn for the next 7 days.", &[]),
        "why": m("Nothing is on the calendar through {date}.", &[("date", gtm_core::i18n::date(12, 30))]),
        "source": m("from your post calendar", &[]),
    }))
    .execute(&db)
    .await
    .expect("card");
    let cookie = format!(
        "gtm_sid={}",
        gtm_auth::own::start_session(&db, &me.id)
            .await
            .expect("sid")
    );
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = std::sync::Arc::new(gtm_auth::member::Auth::Own);
    let app = crate::api::routes(api, true);
    let get = |lang: Option<&'static str>| {
        let (app, cookie) = (app.clone(), cookie.clone());
        async move {
            let mut req = Request::builder()
                .method("GET")
                .uri("/api/v/chief.suggestions")
                .header("host", "app.test")
                .header(axum::http::header::COOKIE, cookie);
            if let Some(l) = lang {
                req = req.header("x-gtm-lang", l);
            }
            let r = app
                .oneshot(req.body(Body::empty()).expect("req"))
                .await
                .expect("res");
            let st = r.status();
            let b = axum::body::to_bytes(r.into_body(), 1 << 20)
                .await
                .expect("body");
            (
                st,
                serde_json::from_slice::<Value>(&b).unwrap_or(Value::Null),
            )
        }
    };
    let (st, en) = get(None).await;
    assert_eq!(st, StatusCode::OK, "{en}");
    let c = &en["summary"]["items"][0];
    assert_eq!(
        c["title"],
        "Nothing is scheduled on LinkedIn for the next 7 days."
    );
    assert_eq!(c["why"], "Nothing is on the calendar through Dec 30.");
    assert_eq!(c["action"]["label"], "Plan next week");
    let (st, de) = get(Some("de-DE")).await;
    assert_eq!(st, StatusCode::OK, "{de}");
    let c = &de["summary"]["items"][0];
    assert_eq!(
        c["title"],
        "Für die nächsten 7 Tage ist auf LinkedIn nichts geplant."
    );
    assert_eq!(c["why"], "Bis 30. Dez. steht nichts im Kalender.");
    assert_eq!(c["when"], "aus Ihrem Beitragskalender");
    assert_eq!(c["action"]["label"], "Nächste Woche planen");
}
