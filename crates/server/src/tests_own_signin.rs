//! Our own sign-in (AUTH_MODE=local, the chat-first app's): email link → session cookie → companies and roles →
//! switching → the older routes see the same person → desktop token → sign-out. Real Postgres. Answers as recorded
//! from the app (contracts/replay/pa-signin replays all of them).

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use gtm_auth::member::Auth;
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;

struct Res {
    status: StatusCode,
    body: Value,
    cookie: String,
}
async fn send(app: &axum::Router, m: &str, uri: &str, b: Value, cookie: &str, auth: &str) -> Res {
    let mut req = Request::builder()
        .method(m)
        .uri(uri)
        .header("host", "app.test")
        .header("content-type", "application/json");
    if !cookie.is_empty() {
        req = req.header(header::COOKIE, cookie);
    }
    if !auth.is_empty() {
        req = req.header(header::AUTHORIZATION, auth);
    }
    let body = if b.is_null() {
        Body::empty()
    } else {
        Body::from(b.to_string())
    };
    let r = app
        .clone()
        .oneshot(req.body(body).expect("req"))
        .await
        .expect("res");
    let status = r.status();
    let cookie = r
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_owned();
    let bytes = axum::body::to_bytes(r.into_body(), 1_000_000)
        .await
        .expect("body");
    Res {
        status,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        cookie,
    }
}
fn sid(set_cookie: &str) -> String {
    set_cookie.split(';').next().unwrap_or("").to_owned()
}

#[tokio::test]
async fn email_link_session_companies_roles_signout() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let ws: String = sqlx::query_scalar(
        "insert into workspaces (name) values ('My company') returning id::text",
    )
    .fetch_one(&db)
    .await
    .expect("ws");
    let other: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Acme') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws2");
    let ann = gtm_auth::own::user_by_email(&db, "Ann@Example.com", "")
        .await
        .expect("user");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner'), ($1::uuid, 'company', $3::uuid, 'viewer')")
        .bind(&ann.id).bind(&ws).bind(&other).execute(&db).await.expect("roles");

    // Off (the old sign-in): the routes answer as the app does without its own sign-in.
    let off = crate::api::routes(crate::api::Api::from_env(db.clone()), true);
    let r = send(
        &off,
        "POST",
        "/api/auth/email",
        json!({ "email": "ann@example.com" }),
        "",
        "",
    )
    .await;
    assert_eq!(
        (r.status, r.body),
        (
            StatusCode::NOT_FOUND,
            json!({ "error": "Email sign-in is off here" })
        )
    );
    let r = send(&off, "GET", "/api/auth/companies", Value::Null, "", "").await;
    assert_eq!(
        r.body,
        json!({ "current": null, "email": "", "companies": [] })
    );
    let r = send(&off, "GET", "/api/auth/link?token=x", Value::Null, "", "").await;
    assert_eq!(r.body, json!({ "state": "off" }));

    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    let app = crate::api::routes(api, true);
    let call = |m: &'static str, u: &'static str, b: Value, c: String| {
        let app = app.clone();
        async move { send(&app, m, u, b, &c, "").await }
    };

    // Nobody signed in.
    let r = call("GET", "/api/auth/companies", Value::Null, String::new()).await;
    assert_eq!(
        (r.status, r.body),
        (
            StatusCode::UNAUTHORIZED,
            json!({ "error": "Sign in first", "signIn": "/auth/local" })
        )
    );
    let r = call("GET", "/api/account", Value::Null, String::new()).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);

    // Ask for a link: bad address, then a good one (a development build shows it: no mail here).
    let r = call(
        "POST",
        "/api/auth/email",
        json!({ "email": "nope" }),
        String::new(),
    )
    .await;
    assert_eq!(
        (r.status, r.body),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Enter your work email" })
        )
    );
    let r = call(
        "POST",
        "/api/auth/email",
        json!({ "email": " ANN@example.com ", "next": "//evil.com" }),
        String::new(),
    )
    .await;
    assert_eq!(r.status, StatusCode::OK);
    let link = r.body["link"].as_str().expect("link").to_owned();
    assert!(
        link.starts_with("http://app.test/auth/local/link?token="),
        "{link}"
    );
    let token = link.rsplit('=').next().expect("token").to_owned();
    let next: String =
        sqlx::query_scalar("select next from login_links where email = 'ann@example.com'")
            .fetch_one(&db)
            .await
            .expect("next");
    assert_eq!(next, "/agent", "a link never sends anyone off the app");

    // Peek, spend, spend again.
    let peek = format!("/api/auth/link?token={token}");
    let r = send(&app, "GET", &peek, Value::Null, "", "").await;
    assert_eq!(
        r.body,
        json!({ "state": "ok", "invite": false, "email": "ann@example.com", "company": null })
    );
    let r = call(
        "POST",
        "/api/auth/link",
        json!({ "token": token }),
        String::new(),
    )
    .await;
    assert_eq!(
        (r.status, r.body.clone()),
        (StatusCode::OK, json!({ "ok": true, "next": "/agent" }))
    );
    assert!(
        r.cookie.starts_with("gtm_sid=")
            && r.cookie.contains("HttpOnly; SameSite=Lax; Max-Age=2592000"),
        "{}",
        r.cookie
    );
    let me = sid(&r.cookie);
    let r = send(&app, "GET", &peek, Value::Null, "", "").await;
    assert_eq!(r.body["state"], "used");
    let r = call(
        "POST",
        "/api/auth/link",
        json!({ "token": token }),
        String::new(),
    )
    .await;
    assert_eq!(
        (r.status, r.body),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "That link has expired or was already used · ask for a new one" })
        )
    );

    // Companies: both, by name; working in the first (Acme sorts before My company).
    let r = call("GET", "/api/auth/companies", Value::Null, me.clone()).await;
    assert_eq!(
        r.body,
        json!({ "current": other, "email": "ann@example.com", "companies": [
        { "id": other, "name": "Acme", "group": null, "role": "viewer" },
        { "id": ws, "name": "My company", "group": null, "role": "owner" },
    ] })
    );
    // A viewer can look but not change (the older routes see the same person and role).
    let r = call("GET", "/api/account", Value::Null, me.clone()).await;
    assert_eq!(r.body["current"], json!(other));
    // Switch: nothing, a stranger's, their own.
    let r = call("POST", "/api/auth/companies", json!({}), me.clone()).await;
    assert_eq!(
        (r.status, r.body),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Pick a company" })
        )
    );
    let r = call(
        "POST",
        "/api/auth/companies",
        json!({ "companyId": "00000000-0000-4000-8000-000000000000" }),
        me.clone(),
    )
    .await;
    assert_eq!(
        (r.status, r.body),
        (
            StatusCode::FORBIDDEN,
            json!({ "error": "You don't have access to that company" })
        )
    );
    let r = call(
        "POST",
        "/api/auth/companies",
        json!({ "companyId": "not-a-uuid" }),
        me.clone(),
    )
    .await;
    assert_eq!(
        r.status,
        StatusCode::FORBIDDEN,
        "the app crashed here (500); Rust refuses"
    );
    let r = call(
        "POST",
        "/api/auth/companies",
        json!({ "companyId": ws }),
        me.clone(),
    )
    .await;
    assert_eq!(r.body, json!({ "ok": true, "role": "owner" }));
    let r = call("GET", "/api/account", Value::Null, me.clone()).await;
    assert_eq!(
        r.body,
        json!({ "email": "ann@example.com", "name": "", "current": ws, "domain": "", "workspaces": [
        { "id": other, "name": "Acme", "role": "viewer" }, { "id": ws, "name": "My company", "role": "owner" } ] })
    );
    let r = call(
        "POST",
        "/api/account/password",
        json!({ "password": "long enough" }),
        me.clone(),
    )
    .await;
    assert_eq!(
        (r.status, r.body),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Sign-in isn't switched on here" })
        )
    );

    // The desktop app's token works as a bearer; a short one doesn't.
    let r = call("POST", "/api/desktop/token", Value::Null, me.clone()).await;
    let t = r.body["token"].as_str().expect("token").to_owned();
    let r = send(
        &app,
        "GET",
        "/api/auth/companies",
        Value::Null,
        "",
        &format!("Bearer {t}"),
    )
    .await;
    assert_eq!(r.body["current"], json!(ws));
    let r = send(
        &app,
        "GET",
        "/api/auth/companies",
        Value::Null,
        "",
        "Bearer short",
    )
    .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);

    // Pairing off (no PAIR_CODE here).
    let r = call(
        "POST",
        "/api/auth/pair",
        json!({ "code": "whatever-123" }),
        String::new(),
    )
    .await;
    assert_eq!(
        (r.status, r.body),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Pairing is off on this server (no PAIR_CODE)" })
        )
    );

    // Five links in 15 minutes, then refused.
    for i in 0..6 {
        let r = call(
            "POST",
            "/api/auth/email",
            json!({ "email": "busy@example.com" }),
            String::new(),
        )
        .await;
        assert_eq!(
            r.status,
            if i < 5 {
                StatusCode::OK
            } else {
                StatusCode::TOO_MANY_REQUESTS
            }
        );
    }

    // Sign out: the cookie is cleared and the session is gone.
    let r = call("POST", "/api/auth/signout", Value::Null, me.clone()).await;
    assert_eq!(r.body, json!({ "ok": true }));
    assert!(
        r.cookie.starts_with("gtm_sid=; ") && r.cookie.contains("Max-Age=0"),
        "{}",
        r.cookie
    );
    let r = call("GET", "/api/auth/companies", Value::Null, me).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
}
