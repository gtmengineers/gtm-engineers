//! Google Ads and LinkedIn Ads on the company's own app in the desktop app (api/desktop_signin.rs): the sign-in comes
//! back to `http://localhost:<port>` in the person's browser, with the sealed state as the OAuth state and no cookie;
//! only a member of the company finishes it; the app's secret never reaches a response or the log; with no app of the
//! company's and none on the server, there is no sign-in to start (no broken consent page).

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::Value;
use std::collections::HashMap;
use tower::ServiceExt;

const CHILD: &str = "GTM_DESKTOP_SIGNIN_CHILD";
const SECRET: &str = "own-secret-0f3c9a7e51";
const LI_SECRET: &str = "li-secret-6d2b8e14c0";

/// Runs [`desktop_child`] in a copy of this binary as the Mac app runs the server (GTM_DESKTOP=1, our own sign-in),
/// since a test can't set its own process's environment; then checks the copy's whole output for the secrets.
#[tokio::test(flavor = "multi_thread")]
async fn desktop_own_app_signin() {
    if std::env::var(CHILD).is_ok() {
        return;
    }
    let exe = std::env::current_exe().expect("test binary");
    let out = tokio::task::spawn_blocking(move || {
        let mut c = std::process::Command::new(exe);
        c.args([
            "tests_desktop_signin::desktop_child",
            "--exact",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, "1")
        .env("GTM_DESKTOP", "1")
        .env("AUTH_MODE", "local");
        for k in [
            "APP_URL",
            "NEXT_PUBLIC_APP_URL",
            "GOOGLE_ADS_CLIENT_ID",
            "GOOGLE_ADS_CLIENT_SECRET",
            "GOOGLE_ADS_DEVELOPER_TOKEN",
            "GOOGLE_ADS_REDIRECT_URI",
            "LINKEDIN_CLIENT_ID",
            "LINKEDIN_CLIENT_SECRET",
            "LINKEDIN_REDIRECT_URI",
        ] {
            c.env_remove(k);
        }
        c.output().expect("run the desktop copy")
    })
    .await
    .expect("join");
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if text.contains("skipped: no Postgres binaries") {
        eprintln!("skipped: no Postgres binaries");
        return;
    }
    assert!(
        out.status.success() && text.contains("1 passed"),
        "the desktop copy failed:\n{text}"
    );
    assert!(
        !text.contains(SECRET) && !text.contains(LI_SECRET),
        "a client secret reached the log"
    );
}

fn query(url: &str) -> HashMap<String, String> {
    url::Url::parse(url)
        .expect("url")
        .query_pairs()
        .into_owned()
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "run by desktop_own_app_signin in a copy with GTM_DESKTOP=1"]
async fn desktop_child() {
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
    let me = gtm_auth::own::user_by_email(&db, "ana@fernway.com", "Ana")
        .await
        .expect("user");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(&me.id)
        .bind(&co)
        .execute(&db)
        .await
        .expect("member");
    let sid = gtm_auth::own::start_session(&db, &me.id)
        .await
        .expect("session");
    let session = gtm_auth::own::session_cookie_new(&sid)
        .split(';')
        .next()
        .expect("cookie")
        .to_owned();

    let mut api = crate::api::Api::from_env(db.clone());
    api.gads.conn.client_id = None;
    api.gads.conn.client_secret = None;
    api.gads.conn.redirect = None;
    api.abm_li.client_id = None;
    api.abm_li.client_secret = None;
    let app = crate::api::routes(api, true);
    let get = |uri: String, host: &'static str, cookie: Option<String>| {
        let app = app.clone();
        async move {
            let mut r = Request::builder()
                .method("GET")
                .uri(uri)
                .header("host", host);
            if let Some(c) = cookie {
                r = r.header("cookie", c);
            }
            let res = app
                .oneshot(r.body(Body::empty()).expect("req"))
                .await
                .expect("res");
            let st = res.status();
            let b = axum::body::to_bytes(res.into_body(), 1 << 20)
                .await
                .expect("body");
            (st, String::from_utf8_lossy(&b).into_owned())
        }
    };
    let window = "127.0.0.1:3471";
    let browser = "localhost:3471";

    // No app of the company's and none on the server: nothing to start, so no consent page that can't work.
    for start in [
        "/api/connections/google-ads/start?json=1",
        "/api/abm/linkedin/start?json=1",
    ] {
        let (st, b) = get(start.into(), window, Some(session.clone())).await;
        assert_eq!(st, StatusCode::OK, "{start}: {b}");
        assert_eq!(
            serde_json::from_str::<Value>(&b).expect("json")["error"],
            "not_ready",
            "{start}"
        );
    }

    // The company's own apps, saved as Settings saves them (sealed per company).
    for (name, v) in [
        ("app.google-ads.client_id", "own-client.apps.example"),
        ("app.google-ads.client_secret", SECRET),
        ("app.google-ads.developer_token", "dev-token-1"),
        ("app.linkedin.client_id", "li-client"),
        ("app.linkedin.client_secret", LI_SECRET),
    ] {
        gtm_connections::keys::secrets::put(&db, &co, name, Some(v))
            .await
            .expect("save");
    }
    let stored: Vec<String> =
        sqlx::query_scalar("select value from client_secrets where workspace_id::text = $1")
            .bind(&co)
            .fetch_all(&db)
            .await
            .expect("rows");
    assert!(
        stored
            .iter()
            .all(|v| !v.contains(SECRET) && !v.contains(LI_SECRET)),
        "secrets are sealed at rest"
    );

    // ---- Google Ads ----
    let (st, b) = get(
        "/api/connections/google-ads/start?json=1".into(),
        window,
        Some(session.clone()),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{b}");
    assert!(!b.contains(SECRET), "the start never carries the secret");
    let url = serde_json::from_str::<Value>(&b).expect("json")["url"]
        .as_str()
        .expect("url")
        .to_owned();
    let q = query(&url);
    assert!(url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?"));
    assert_eq!(q["client_id"], "own-client.apps.example");
    assert_eq!(
        q["redirect_uri"],
        "http://localhost:3471/api/connections/google-ads/callback"
    );
    assert!(q["scope"].contains("https://www.googleapis.com/auth/adwords"));
    let sealed = q["state"].clone();
    assert!(
        gtm_auth::sealed::looks_sealed(&sealed),
        "the state is the sealed state"
    );
    let enc = |s: &str| url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>();

    // Back in the browser: no cookie, no session; the sealed state is enough for a member of the company.
    let (st, page) = get(
        format!(
            "/api/connections/google-ads/callback?error=access_denied&state={}",
            enc(&sealed)
        ),
        browser,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        page.contains("data-result=\"denied\"") && page.contains("Go back to GTM Engineers"),
        "{page}"
    );
    // A made-up or changed state is refused.
    let (_, page) = get(
        "/api/connections/google-ads/callback?code=x&state=v2.made.up.state.value".into(),
        browser,
        None,
    )
    .await;
    assert!(page.contains("data-result=\"expired\""), "{page}");
    let mut bad = sealed.clone();
    let last = bad.pop().expect("char");
    bad.push(if last == 'A' { 'B' } else { 'A' });
    let (_, page) = get(
        format!(
            "/api/connections/google-ads/callback?code=x&state={}",
            enc(&bad)
        ),
        browser,
        None,
    )
    .await;
    assert!(page.contains("data-result=\"expired\""), "{page}");

    // The company's status never shows the secret.
    let (st, b) = get(
        "/api/connections/google-ads".into(),
        window,
        Some(session.clone()),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{b}");
    assert!(!b.contains(SECRET), "{b}");
    assert_eq!(
        serde_json::from_str::<Value>(&b).expect("json")["configured"],
        true
    );

    // ---- LinkedIn Ads ----
    let (st, b) = get(
        "/api/abm/linkedin/start?json=1".into(),
        window,
        Some(session.clone()),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{b}");
    assert!(!b.contains(LI_SECRET));
    let url = serde_json::from_str::<Value>(&b).expect("json")["url"]
        .as_str()
        .expect("url")
        .to_owned();
    let q = query(&url);
    assert_eq!(q["client_id"], "li-client");
    assert_eq!(
        q["redirect_uri"],
        "http://localhost:3471/api/abm/linkedin/callback"
    );
    let li_sealed = q["state"].clone();
    let (st, page) = get(
        format!(
            "/api/abm/linkedin/callback?error=user_cancelled_authorize&state={}",
            enc(&li_sealed)
        ),
        browser,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(page.contains("data-result=\"denied\""), "{page}");
    let (st, b) = get("/api/abm/linkedin".into(), window, Some(session.clone())).await;
    assert_eq!(st, StatusCode::OK, "{b}");
    assert!(!b.contains(LI_SECRET), "{b}");

    // Someone no longer in the company can't finish a sign-in started before.
    sqlx::query("delete from memberships where user_id = $1::uuid")
        .bind(&me.id)
        .execute(&db)
        .await
        .expect("leave");
    for cb in [
        format!(
            "/api/connections/google-ads/callback?error=access_denied&state={}",
            enc(&sealed)
        ),
        format!(
            "/api/abm/linkedin/callback?error=user_cancelled_authorize&state={}",
            enc(&li_sealed)
        ),
    ] {
        let (_, page) = get(cb.clone(), browser, None).await;
        assert!(page.contains("data-result=\"signin\""), "{cb}: {page}");
    }
}
