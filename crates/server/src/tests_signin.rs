//! Sign-in routes against a fake Supabase Auth (wiremock on 127.0.0.1) and real Postgres: the session cookie, the
//! approval check (membership, invite link, company domain; anyone else signed straight out), the email link with
//! PKCE, join links, and sign-out.

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_partial_json, method, path, query_param},
};

struct Res {
    status: StatusCode,
    body: Value,
    cookies: Vec<String>,
    location: String,
}

async fn send(app: &axum::Router, m: &str, uri: &str, b: Value, cookie: &str) -> Res {
    let mut req = Request::builder()
        .method(m)
        .uri(uri)
        .header("host", "app.test")
        .header("x-forwarded-proto", "https")
        .header("x-forwarded-for", "10.0.0.9")
        .header("content-type", "application/json");
    if !cookie.is_empty() {
        req = req.header(header::COOKIE, cookie);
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
    let cookies = r
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|v| v.to_str().unwrap_or("").to_owned())
        .collect();
    let location = r
        .headers()
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_owned();
    let bytes = axum::body::to_bytes(r.into_body(), 1_000_000)
        .await
        .expect("body");
    Res {
        status,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        cookies,
        location,
    }
}

fn session(id: &str, email: &str) -> Value {
    json!({ "access_token": format!("at-{email}"), "token_type": "bearer", "expires_in": 3600, "refresh_token": "rt", "user": { "id": id, "email": email } })
}

const ANN: &str = "11111111-1111-1111-1111-111111111111";
const BO: &str = "22222222-2222-2222-2222-222222222222";
const CY: &str = "33333333-3333-3333-3333-333333333333";
const DEE: &str = "44444444-4444-4444-4444-444444444444";

#[tokio::test]
async fn sign_in_routes() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let ws: String = sqlx::query_scalar(
        "insert into workspaces (name, domain, domain_join) values ('Fernway', 'fernway.com', true) returning id::text",
    )
    .fetch_one(&db)
    .await
    .expect("ws");
    let other: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Acme') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws2");
    sqlx::query("insert into members (workspace_id, email, role) values ($1::uuid, 'ann@fernway.com', 'owner')")
        .bind(&ws)
        .execute(&db)
        .await
        .expect("member");

    let sb = MockServer::start().await;
    let ok = |v: Value| ResponseTemplate::new(200).set_body_json(v);
    let bad =
        || ResponseTemplate::new(400).set_body_json(json!({ "msg": "Invalid login credentials" }));
    for (email, id) in [
        ("ann@fernway.com", ANN),
        ("bo@gmail.com", BO),
        ("cy@acme.io", CY),
        ("dee@fernway.com", DEE),
    ] {
        Mock::given(method("POST"))
            .and(path("/auth/v1/token"))
            .and(query_param("grant_type", "password"))
            .and(body_partial_json(
                json!({ "email": email, "password": "right-pass" }),
            ))
            .respond_with(ok(session(id, email)))
            .mount(&sb)
            .await;
    }
    Mock::given(method("POST"))
        .and(path("/auth/v1/token"))
        .and(query_param("grant_type", "password"))
        .respond_with(bad())
        .mount(&sb)
        .await;
    Mock::given(method("POST"))
        .and(path("/auth/v1/logout"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&sb)
        .await;
    Mock::given(method("POST"))
        .and(path("/auth/v1/otp"))
        .respond_with(ok(json!({})))
        .mount(&sb)
        .await;
    Mock::given(method("POST"))
        .and(path("/auth/v1/verify"))
        .and(body_partial_json(
            json!({ "email": "cy@acme.io", "token": "123456" }),
        ))
        .respond_with(ok(session(CY, "cy@acme.io")))
        .mount(&sb)
        .await;
    Mock::given(method("POST"))
        .and(path("/auth/v1/verify"))
        .respond_with(bad())
        .mount(&sb)
        .await;
    Mock::given(method("POST"))
        .and(path("/auth/v1/token"))
        .and(query_param("grant_type", "pkce"))
        .and(body_partial_json(json!({ "auth_code": "code-1" })))
        .respond_with(ok(session(DEE, "dee@fernway.com")))
        .mount(&sb)
        .await;
    Mock::given(method("GET"))
        .and(path("/auth/v1/admin/users"))
        .respond_with(ok(json!({ "users": [] })))
        .mount(&sb)
        .await;
    Mock::given(method("POST"))
        .and(path("/auth/v1/admin/users"))
        .respond_with(ok(json!({ "id": "x" })))
        .mount(&sb)
        .await;

    // Sign-in off: every route says so.
    let off = crate::api::routes(crate::api::Api::from_env(db.clone()), true);
    let r = send(
        &off,
        "POST",
        "/api/access/password",
        json!({ "email": "ann@fernway.com", "password": "x" }),
        "",
    )
    .await;
    assert_eq!(
        (r.status, r.body),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Sign-in isn't switched on here" })
        )
    );

    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(gtm_auth::member::Auth::Supabase(Box::new(
        gtm_auth::session::Supabase::new(&sb.uri(), "anon"),
    )));
    api.gotrue = Some(gtm_auth::gotrue::GoTrue::new(
        &sb.uri(),
        "anon",
        Some("svc"),
    ));
    let app = crate::api::routes(api, true);
    let cname = "sb-127-auth-token";

    // ---- Password ----------------------------------------------------------------------------------------------------
    let r = send(
        &app,
        "POST",
        "/api/access/password",
        json!({ "email": "Ann@Fernway.com", "password": "wrong" }),
        "",
    )
    .await;
    assert_eq!(
        (r.status, r.body),
        (
            StatusCode::UNAUTHORIZED,
            json!({ "error": "Wrong email or password" })
        )
    );
    let r = send(
        &app,
        "POST",
        "/api/access/password",
        json!({ "email": "ann@fernway.com", "password": "right-pass", "next": "//evil.com" }),
        "",
    )
    .await;
    assert_eq!(
        (r.status, r.body.clone()),
        (StatusCode::OK, json!({ "ok": true, "next": "/home" }))
    );
    let set = r
        .cookies
        .iter()
        .find(|c| c.starts_with(&format!("{cname}=")))
        .expect("session cookie");
    assert!(
        set.ends_with("; Path=/; Max-Age=34560000; SameSite=Lax; Secure"),
        "{set}"
    );
    let pair = set.split(';').next().expect("pair");
    assert_eq!(
        gtm_auth::session::access_token(pair, "127").as_deref(),
        Some("at-ann@fernway.com")
    );
    let uid: Option<String> =
        sqlx::query_scalar("select user_id::text from members where email = 'ann@fernway.com'")
            .fetch_one(&db)
            .await
            .expect("uid");
    assert_eq!(uid.as_deref(), Some(ANN));
    // Not approved anywhere (free mail, no invite): signed straight out.
    let r = send(
        &app,
        "POST",
        "/api/access/password",
        json!({ "email": "bo@gmail.com", "password": "right-pass" }),
        "",
    )
    .await;
    assert_eq!(
        (r.status, r.body),
        (StatusCode::FORBIDDEN, json!({ "error": "not_approved" }))
    );
    assert!(
        !r.cookies
            .iter()
            .any(|c| c.starts_with(&format!("{cname}=")))
    );
    let logouts = |reqs: &[wiremock::Request], tok: &str| {
        reqs.iter()
            .filter(|q| q.url.path() == "/auth/v1/logout")
            .any(|q| {
                q.headers.get("authorization").and_then(|v| v.to_str().ok())
                    == Some(&format!("Bearer {tok}"))
            })
    };
    assert!(logouts(
        &sb.received_requests().await.expect("reqs"),
        "at-bo@gmail.com"
    ));

    // ---- Invite link carried through sign-in (cookie), then a password sign-in joins that company ------------------
    let (raw, _) =
        gtm_areas::access::create_invite_link(&db, &other, "member", None, &json!({}), "test")
            .await
            .expect("link");
    let r = send(
        &app,
        "GET",
        &format!("/join/accept?t={raw}&peek=1"),
        Value::Null,
        "",
    )
    .await;
    assert_eq!(
        r.body,
        json!({ "ok": true, "company": "Acme", "email": null })
    );
    let r = send(
        &app,
        "GET",
        &format!("/join/accept?t={raw}"),
        Value::Null,
        "",
    )
    .await;
    assert_eq!(
        (r.status, r.location.as_str()),
        (StatusCode::TEMPORARY_REDIRECT, "https://app.test/signin")
    );
    assert_eq!(
        r.cookies,
        vec![format!(
            "gtm_invite={raw}; Path=/; Max-Age=3600; HttpOnly; SameSite=Lax; Secure"
        )]
    );
    let r = send(&app, "GET", "/join/accept?t=short&peek=1", Value::Null, "").await;
    assert_eq!(
        r.body,
        json!({ "ok": false, "reason": "This invite link isn't valid" })
    );
    // The code sign-in spends it.
    let r = send(
        &app,
        "POST",
        "/api/access/otp",
        json!({ "email": "cy@acme.io", "code": "000000" }),
        "",
    )
    .await;
    assert_eq!(
        (r.status, r.body),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "That code is wrong or has expired. Send a new one." })
        )
    );
    let r = send(
        &app,
        "POST",
        "/api/access/otp",
        json!({ "email": "cy@acme.io", "code": "12 34 56", "next": "/abm" }),
        &format!("gtm_invite={raw}"),
    )
    .await;
    assert_eq!(
        (r.status, r.body),
        (StatusCode::OK, json!({ "next": "/abm" }))
    );
    assert!(
        r.cookies.iter().any(|c| c.starts_with("gtm_invite=; ")),
        "{:?}",
        r.cookies
    );
    let joined: Option<String> =
        sqlx::query_scalar("select workspace_id::text from members where email = 'cy@acme.io'")
            .fetch_optional(&db)
            .await
            .expect("joined");
    assert_eq!(joined.as_deref(), Some(other.as_str()));
    let r = send(
        &app,
        "GET",
        &format!("/join/accept?t={raw}&peek=1"),
        Value::Null,
        "",
    )
    .await;
    assert_eq!(
        r.body,
        json!({ "ok": false, "reason": "This invite has already been used" })
    );

    // ---- Email link: only people allowed in get one; the PKCE verifier rides in its cookie -------------------------
    let r = send(
        &app,
        "POST",
        "/api/access/link",
        json!({ "email": "nope" }),
        "",
    )
    .await;
    assert_eq!(
        (r.status, r.body),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "That email doesn't look right" })
        )
    );
    let r = send(
        &app,
        "POST",
        "/api/access/link",
        json!({ "email": "zed@gmail.com" }),
        "",
    )
    .await;
    assert_eq!(
        (r.status, r.body),
        (StatusCode::FORBIDDEN, json!({ "error": "not_approved" }))
    );
    // A teammate at the company's domain (domain join is on).
    let r = send(
        &app,
        "POST",
        "/api/access/link",
        json!({ "email": "dee@fernway.com", "next": "/outbound" }),
        "",
    )
    .await;
    assert_eq!((r.status, r.body), (StatusCode::OK, json!({ "ok": true })));
    let vcookie = r
        .cookies
        .iter()
        .find(|c| c.starts_with(&format!("{cname}-code-verifier=")))
        .expect("verifier")
        .clone();
    let otp = sb
        .received_requests()
        .await
        .expect("reqs")
        .into_iter()
        .find(|q| q.url.path() == "/auth/v1/otp")
        .expect("otp sent");
    let sent: Value = serde_json::from_slice(&otp.body).expect("json");
    assert_eq!(
        (sent["email"].clone(), sent["code_challenge_method"].clone()),
        (json!("dee@fernway.com"), json!("s256"))
    );
    assert!(
        otp.url.query().unwrap_or("").contains(
            "redirect_to=https%3A%2F%2Fapp.test%2Fauth%2Fcallback%3Fnext%3D%252Foutbound"
        ),
        "{}",
        otp.url
    );
    // Back from the link.
    let r = send(
        &app,
        "GET",
        "/auth/callback?code=code-1&next=/outbound",
        Value::Null,
        "",
    )
    .await;
    assert_eq!(
        (r.status, r.location.as_str()),
        (
            StatusCode::TEMPORARY_REDIRECT,
            "https://app.test/signin?e=link"
        )
    );
    let vpair = vcookie.split(';').next().expect("pair");
    let r = send(
        &app,
        "GET",
        "/auth/callback?code=code-1&next=/outbound",
        Value::Null,
        vpair,
    )
    .await;
    assert_eq!(
        (r.status, r.location.as_str()),
        (StatusCode::TEMPORARY_REDIRECT, "https://app.test/outbound")
    );
    assert!(
        r.cookies
            .iter()
            .any(|c| c.starts_with(&format!("{cname}=base64-"))),
        "{:?}",
        r.cookies
    );
    let pkce = sb
        .received_requests()
        .await
        .expect("reqs")
        .into_iter()
        .find(|q| q.url.query() == Some("grant_type=pkce"))
        .expect("pkce");
    let pv: Value = serde_json::from_slice(&pkce.body).expect("json");
    let challenge = {
        use base64::Engine;
        use sha2::Digest;
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sha2::Sha256::digest(
            pv["code_verifier"].as_str().unwrap_or("").as_bytes(),
        ))
    };
    assert_eq!(json!(challenge), sent["code_challenge"]);
    let (role, card): (String, Option<String>) =
        sqlx::query_as("select role, card from members where email = 'dee@fernway.com'")
            .fetch_one(&db)
            .await
            .expect("domain join");
    assert_eq!((role.as_str(), card.as_deref()), ("member", Some("viewer")));

    // ---- Join link with a password ---------------------------------------------------------------------------------
    let raw2 = gtm_areas::access::invite_email(
        &db,
        &ws,
        "eve@fernway.com",
        "member",
        None,
        &json!({}),
        "test",
    )
    .await
    .expect("invite");
    let r = send(
        &app,
        "POST",
        "/api/access/join",
        json!({ "t": "x".repeat(10), "password": "longenough" }),
        "",
    )
    .await;
    assert_eq!(
        r.body,
        json!({ "error": "This link has expired or was already used · ask for a new one" })
    );
    let r = send(
        &app,
        "POST",
        "/api/access/join",
        json!({ "t": raw2, "password": "short" }),
        "",
    )
    .await;
    assert_eq!(
        r.body,
        json!({ "error": "Use at least 8 characters for your password" })
    );
    // The account is made, confirmed, and a code is emailed to prove the address before the password is set.
    let r = send(
        &app,
        "POST",
        "/api/access/join",
        json!({ "t": raw2, "password": "longenough", "name": "Eve" }),
        "",
    )
    .await;
    assert_eq!(
        (r.status, r.body),
        (
            StatusCode::OK,
            json!({ "code_sent": true, "email": "eve@fernway.com" })
        )
    );
    let r = send(
        &app,
        "POST",
        "/api/access/join",
        json!({ "t": raw2, "password": "longenough", "code": "12" }),
        "",
    )
    .await;
    assert_eq!(
        (r.status, r.body),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Type the code from the email" })
        )
    );
    let made = sb
        .received_requests()
        .await
        .expect("reqs")
        .into_iter()
        .find(|q| q.url.path() == "/auth/v1/admin/users" && q.method.as_str() == "POST")
        .expect("created");
    let mv: Value = serde_json::from_slice(&made.body).expect("json");
    assert_eq!(
        (
            mv["email"].clone(),
            mv["email_confirm"].clone(),
            mv["user_metadata"].clone()
        ),
        (
            json!("eve@fernway.com"),
            json!(true),
            json!({ "name": "Eve" })
        )
    );
    assert_eq!(
        made.headers
            .get("authorization")
            .and_then(|v| v.to_str().ok()),
        Some("Bearer svc")
    );

    // ---- Sign out ----------------------------------------------------------------------------------------------------
    let r = send(
        &app,
        "POST",
        "/signout",
        Value::Null,
        &format!("{pair}; {cname}.0=x"),
    )
    .await;
    assert_eq!(
        (r.status, r.location.as_str()),
        (StatusCode::SEE_OTHER, "https://app.test/signin")
    );
    assert!(
        r.cookies.contains(&format!(
            "{cname}=; Path=/; Max-Age=0; SameSite=Lax; Secure"
        )),
        "{:?}",
        r.cookies
    );
    assert!(r.cookies.contains(&format!(
        "{cname}.0=; Path=/; Max-Age=0; SameSite=Lax; Secure"
    )));
    assert!(logouts(
        &sb.received_requests().await.expect("reqs"),
        "at-ann@fernway.com"
    ));
}
