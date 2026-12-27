//! The Connections screens' routes and the teammate LinkedIn invite on a real Postgres, with
//! Composio and Bing faked on 127.0.0.1 (nothing leaves the machine).

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{Value, json};
use tower::ServiceExt;
use wiremock::matchers::{body_partial_json, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

type Call = (StatusCode, Value, Option<String>);

async fn setup() -> Option<(gtm_db::testing::TempPg, gtm_db::PgPool, String, MockServer)> {
    let pg = gtm_db::testing::TempPg::start().await?;
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let fake = MockServer::start().await;
    Some((pg, db, co, fake))
}

fn app(db: &gtm_db::PgPool, fake: &MockServer) -> axum::Router {
    let mut api = crate::api::Api::from_env(db.clone());
    api.composio_base = fake.uri();
    api.app_url = "https://app.example.com".into();
    api.search.composio_base = fake.uri();
    api.search.bing_api = format!("{}/bing", fake.uri());
    crate::api::routes(api, true)
}

async fn call(app: &axum::Router, m: &str, uri: &str, body: Value) -> Call {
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
    let res = app.clone().oneshot(req).await.expect("res");
    let status = res.status();
    let loc = res
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .expect("body");
    let v = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into()));
    (status, v, loc)
}

fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}
/// Composio's proxy answering one LinkedIn / GitHub / Google endpoint for one connected account.
async fn proxied(fake: &MockServer, account: &str, endpoint: &str, data: Value) {
    Mock::given(method("POST"))
        .and(path("/api/v3/tools/execute/proxy"))
        .and(body_partial_json(
            json!({ "endpoint": endpoint, "connected_account_id": account }),
        ))
        .respond_with(ok(json!({ "data": data, "status": 200 })))
        .mount(fake)
        .await;
}

/// Connections list (statuses from our database plus Composio, "Connected as", LinkedIn's account and Post as, a
/// Nango row reads expired), and the teammate LinkedIn invite end to end.
#[tokio::test]
async fn connections_list_and_linkedin_invite() {
    let Some((_pg, db, co, fake)) = setup().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let app = app(&db, &fake);
    sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status) values ($1::uuid, 'webflow', 'nango', 'n1', 'active')")
        .bind(&co).execute(&db).await.expect("nango row");

    // No key yet: nothing from Composio offered, the Nango row asks for a reconnect.
    let (s, b, _) = call(&app, "GET", "/api/connections", Value::Null).await;
    assert_eq!(s, StatusCode::OK);
    // Each company brings its own key, so the list is "ready" (the app's configured()) even before it's saved.
    assert_eq!(b["ready"], json!(true));
    // The app no longer lists what Composio offers here.
    assert!(b.get("available").is_none());
    assert_eq!(
        b["connections"],
        json!([{ "key": "webflow", "status": "expired", "by": "", "at": null, "checked": null, "error": null }])
    );

    Mock::given(method("GET"))
        .and(path("/api/v3/connected_accounts"))
        .and(query_param("limit", "1"))
        .respond_with(ok(json!({ "items": [] })))
        .mount(&fake)
        .await;
    let (s, _, _) = call(
        &app,
        "PUT",
        "/api/connections/key",
        json!({ "key": "ak_company_key_123" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK);

    // The company's accounts at Composio: LinkedIn (the founder) and GitHub.
    Mock::given(method("GET"))
        .and(path("/api/v3/connected_accounts"))
        .and(query_param("user_ids", co.as_str()))
        .respond_with(ok(json!({ "items": [
            { "id": "ca_li", "status": "ACTIVE", "toolkit": { "slug": "linkedin" } },
            { "id": "ca_gh", "status": "ACTIVE", "toolkit": { "slug": "github" } },
        ] })))
        .mount(&fake)
        .await;
    proxied(
        &fake,
        "ca_li",
        "https://api.linkedin.com/v2/userinfo",
        json!({ "sub": "founder1", "name": "Ana Diaz", "picture": "https://p/a.jpg" }),
    )
    .await;
    proxied(&fake, "ca_li", "https://api.linkedin.com/rest/organizationAcls?q=roleAssignee&role=ADMINISTRATOR&state=APPROVED&start=0&count=1", json!({ "elements": [{ "organization": "urn:li:organization:123" }] })).await;
    proxied(
        &fake,
        "ca_li",
        "https://api.linkedin.com/rest/organizations/123",
        json!({ "localizedName": "Fernway", "vanityName": "fernway" }),
    )
    .await;
    proxied(
        &fake,
        "ca_gh",
        "https://api.github.com/user",
        json!({ "login": "ana" }),
    )
    .await;
    proxied(
        &fake,
        "ca_gh",
        "https://api.github.com/user/orgs",
        json!([{ "login": "fernway" }]),
    )
    .await;

    let (s, b, _) = call(&app, "GET", "/api/connections", Value::Null).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    assert_eq!(b["ready"], json!(true));
    // The app no longer lists what Composio offers here.
    assert!(b.get("available").is_none());
    let row = |k: &str| {
        b["connections"]
            .as_array()
            .expect("rows")
            .iter()
            .find(|r| r["key"] == k)
            .cloned()
            .unwrap_or(Value::Null)
    };
    let li = row("linkedin");
    assert_eq!(li["status"], "active");
    let page = json!({ "urn": "urn:li:organization:123", "name": "Fernway", "url": "https://www.linkedin.com/company/fernway" });
    assert_eq!(li["account"]["name"], "Ana Diaz");
    assert_eq!(li["account"]["pages"], json!([page]));
    assert_eq!(li["account"]["postAs"], "urn:li:person:founder1");
    assert_eq!(
        li["people"],
        json!([{ "person": "profile", "name": "Ana Diaz", "photo": "https://p/a.jpg", "url": null, "pages": 1, "status": "active" }])
    );
    assert_eq!(
        row("github")["account"],
        json!({ "label": "Connected as ana (1 organisation)", "hover": "Organizations: fernway" })
    );
    assert_eq!(
        row("webflow")["status"],
        "expired",
        "Nango rows read expired"
    );
    let text = b.to_string();
    assert!(
        !text.contains("ca_li") && !text.to_lowercase().contains("composio"),
        "no account ids, no supplier: {text}"
    );

    // Post as: a page the founder runs; anything else is refused.
    let (s, b, _) = call(
        &app,
        "POST",
        "/api/connections",
        json!({ "tool": "linkedin", "postAs": "urn:li:organization:123" }),
    )
    .await;
    assert_eq!(
        (s, b["ok"].clone(), b["postAs"].clone()),
        (
            StatusCode::OK,
            json!(true),
            json!("urn:li:organization:123")
        )
    );
    assert_eq!(b["authors"].as_array().map(Vec::len), Some(2));
    let (s, b, _) = call(
        &app,
        "POST",
        "/api/connections",
        json!({ "tool": "linkedin", "postAs": "urn:li:person:other" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::CONFLICT,
            json!({ "error": "That isn't you or one of your pages · reconnect LinkedIn" })
        )
    );
    let (s, _, _) = call(&app, "POST", "/api/connections", json!({ "tool": "x" })).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // A connect link for a teammate.
    let (s, inv, _) = call(
        &app,
        "POST",
        "/api/connections/linkedin/people",
        json!({ "action": "invite", "person": "p1", "name": " Bo " }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{inv}");
    let url = inv["url"].as_str().expect("url");
    let token = url
        .strip_prefix("https://app.example.com/connect/linkedin/")
        .expect("link")
        .to_owned();
    assert_eq!(token.len(), 43);
    let (s, b, _) = call(&app, "GET", "/api/connections/linkedin/people", Value::Null).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        b["invites"],
        json!([{ "id": inv["id"], "person": "p1", "name": "Bo", "by": inv_by(&b), "expires": inv["expires"], "opened": false }])
    );
    assert_eq!(b["people"][1]["status"], "invited");
    let (s, _, _) = call(
        &app,
        "POST",
        "/api/connections/linkedin/people",
        json!({ "action": "invite", "person": "bad person" }),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // The teammate opens the link (no sign-in): LinkedIn's sign-in under their own Composio user.
    Mock::given(method("GET"))
        .and(path("/api/v3.1/auth_configs"))
        .respond_with(ok(json!({ "items": [{ "id": "ac_li", "is_composio_managed": true, "toolkit": { "slug": "linkedin" } }] })))
        .mount(&fake)
        .await;
    let mate = format!("{co}_li_p1");
    Mock::given(method("POST"))
        .and(path("/api/v3/connected_accounts/link"))
        .and(body_partial_json(json!({ "user_id": mate, "auth_config_id": "ac_li",
            "callback_url": format!("https://app.example.com/api/connect/linkedin/{token}/done") })))
        .respond_with(ok(json!({ "redirect_url": "https://connect.example/li", "connected_account_id": "ca_p1" })))
        .mount(&fake)
        .await;
    // The connect page's data (new for the screens move): open, then missing for a made-up token.
    let (s, v, _) = call(
        &app,
        "GET",
        &format!("/api/connect/linkedin/{token}"),
        Value::Null,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        (v["state"].clone(), v["company"].clone(), v["name"].clone()),
        (json!("open"), json!("Fernway"), json!("Bo")),
        "{v}"
    );
    assert!(v["by"].as_str().is_some_and(|b| !b.is_empty()), "{v}");
    assert!(
        v.get("invite").is_none(),
        "the invite row itself never leaves the server"
    );
    let (_, v, _) = call(
        &app,
        "GET",
        &format!("/api/connect/linkedin/{}", "z".repeat(43)),
        Value::Null,
    )
    .await;
    assert_eq!(v, json!({ "state": "missing" }));
    let (s, b, _) = call(
        &app,
        "POST",
        &format!("/api/connect/linkedin/{token}"),
        Value::Null,
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::OK,
            json!({ "url": "https://connect.example/li" })
        )
    );
    let (s, b, _) = call(
        &app,
        "POST",
        &format!("/api/connect/linkedin/{}", "z".repeat(43)),
        Value::Null,
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::CONFLICT,
            json!({ "error": "This link no longer works" })
        )
    );

    // Back from LinkedIn: the person's state is read from Composio, the link is used, the page opens.
    Mock::given(method("GET"))
        .and(path("/api/v3/connected_accounts"))
        .and(query_param("user_ids", mate.as_str()))
        .respond_with(ok(json!({ "items": [{ "id": "ca_p1", "status": "ACTIVE", "toolkit": { "slug": "linkedin" } }] })))
        .mount(&fake)
        .await;
    proxied(
        &fake,
        "ca_p1",
        "https://api.linkedin.com/v2/userinfo",
        json!({ "sub": "bo1", "name": "Bo Li" }),
    )
    .await;
    let (s, _, loc) = call(
        &app,
        "GET",
        &format!("/api/connect/linkedin/{token}/done?status=success"),
        Value::Null,
    )
    .await;
    assert_eq!(
        (s, loc.as_deref()),
        (
            StatusCode::SEE_OTHER,
            Some(format!("https://app.example.com/connect/linkedin/{token}").as_str())
        )
    );
    let (status, name, used): (String, Option<String>, bool) = sqlx::query_as(
        "select p.status, p.account_info->>'name', i.used_at is not null from linkedin_people p join linkedin_invites i using (company_id, person_id)
          where p.company_id::text = $1 and p.person_id = 'p1'",
    )
    .bind(&co)
    .fetch_one(&db)
    .await
    .expect("person");
    assert_eq!(
        (status.as_str(), name.as_deref(), used),
        ("active", Some("Bo Li"), true)
    );
    let (_, _, loc) = call(
        &app,
        "GET",
        "/api/connect/linkedin/bad.token/done?status=failed",
        Value::Null,
    )
    .await;
    assert_eq!(
        loc.as_deref(),
        Some("https://app.example.com/connect/linkedin/x?failed=1")
    );

    // Everyone's LinkedIn: both people, the teammate counts as an author.
    let (_, b, _) = call(&app, "GET", "/api/connections/linkedin/people", Value::Null).await;
    assert_eq!(b["people"][1]["name"], "Bo Li");
    assert_eq!(b["people"][1]["status"], "active");
    assert_eq!(b["postAs"], "urn:li:organization:123");
    assert_eq!(b["invites"][0]["opened"], json!(true));

    // Stop the link, then take the teammate off (their account removed at Composio).
    let (_, b, _) = call(
        &app,
        "POST",
        "/api/connections/linkedin/people",
        json!({ "action": "revoke", "id": inv["id"] }),
    )
    .await;
    assert_eq!(b, json!({ "ok": true }));
    let (_, b, _) = call(
        &app,
        "POST",
        "/api/connections/linkedin/people",
        json!({ "action": "revoke", "id": inv["id"] }),
    )
    .await;
    assert_eq!(b, json!({ "ok": false }));
    Mock::given(method("DELETE"))
        .and(path("/api/v3/connected_accounts/ca_p1"))
        .respond_with(ok(json!({})))
        .expect(1)
        .mount(&fake)
        .await;
    let (_, b, _) = call(
        &app,
        "POST",
        "/api/connections/linkedin/people",
        json!({ "action": "remove", "person": "p1" }),
    )
    .await;
    assert_eq!(b, json!({ "ok": true }));
    let left: i64 =
        sqlx::query_scalar("select count(*) from linkedin_people where company_id::text = $1")
            .bind(&co)
            .fetch_one(&db)
            .await
            .expect("n");
    assert_eq!(left, 0);

    // Reconnect for the founder: a sign-in link under the company's own Composio user.
    Mock::given(method("POST"))
        .and(path("/api/v3/connected_accounts/link"))
        .and(body_partial_json(json!({ "user_id": co, "callback_url": "https://app.example.com/api/connections/callback?tool=linkedin" })))
        .respond_with(ok(json!({ "redirect_url": "https://connect.example/founder", "connected_account_id": "ca_li2" })))
        .mount(&fake)
        .await;
    let (s, b, _) = call(
        &app,
        "POST",
        "/api/connections/linkedin/people",
        json!({ "action": "reconnect", "person": "profile" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::OK,
            json!({ "url": "https://connect.example/founder" })
        )
    );
}

/// Who sent the invite: the local owner's name (or email), whatever the test machine calls it.
fn inv_by(b: &Value) -> Value {
    b["invites"][0]["by"].clone()
}

/// CRM history (Composio connection → warehouse source), the old Nango routes, Bing's pasted key and the Search
/// Console property choice.
#[tokio::test]
async fn crm_bing_search_console_and_nango() {
    let Some((_pg, db, co, fake)) = setup().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let app = app(&db, &fake);

    let (s, b, _) = call(&app, "GET", "/api/connections/crm", Value::Null).await;
    assert_eq!(
        (s, b),
        (StatusCode::OK, json!({ "ready": false, "crms": {} }))
    );
    let (s, b, _) = call(
        &app,
        "POST",
        "/api/connections/crm",
        json!({ "source": "pipedrive", "action": "connect" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (StatusCode::BAD_REQUEST, json!({ "error": "Unknown tool" }))
    );
    let (s, b, _) = call(
        &app,
        "POST",
        "/api/connections/crm",
        json!({ "source": "hubspot", "action": "pause" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (StatusCode::CONFLICT, json!({ "error": "Not connected" }))
    );
    let (s, b, _) = call(
        &app,
        "POST",
        "/api/connections/crm",
        json!({ "source": "hubspot", "action": "connect" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::CONFLICT,
            json!({ "error": "Connections aren't set up yet" })
        )
    );

    Mock::given(method("GET"))
        .and(path("/api/v3/connected_accounts"))
        .and(query_param("limit", "1"))
        .respond_with(ok(json!({ "items": [] })))
        .mount(&fake)
        .await;
    call(
        &app,
        "PUT",
        "/api/connections/key",
        json!({ "key": "ak_company_key_123" }),
    )
    .await;
    Mock::given(method("GET"))
        .and(path("/api/v3.1/auth_configs"))
        .respond_with(ok(json!({ "items": [{ "id": "ac_hs", "is_composio_managed": true, "toolkit": { "slug": "hubspot" } }] })))
        .mount(&fake)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v3/connected_accounts/link"))
        .respond_with(ok(json!({ "redirect_url": "https://connect.example/hs", "connected_account_id": "ca_hs" })))
        .mount(&fake)
        .await;
    let (s, b, _) = call(
        &app,
        "POST",
        "/api/connections/crm",
        json!({ "source": "hubspot", "action": "connect" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::OK,
            json!({ "url": "https://connect.example/hs" })
        )
    );
    let (s, b, _) = call(
        &app,
        "POST",
        "/api/connections/nango",
        json!({ "source": "hubspot" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::OK,
            json!({ "url": "https://connect.example/hs" })
        ),
        "the old Nango route starts the same sign-in"
    );
    let (s, b, _) = call(&app, "POST", "/api/connections/nango", json!({})).await;
    assert_eq!(
        (s, b),
        (StatusCode::BAD_REQUEST, json!({ "error": "Unknown tool" }))
    );
    let (s, b, _) = call(
        &app,
        "POST",
        "/api/connections/nango/webhook",
        json!({ "type": "auth" }),
    )
    .await;
    assert_eq!((s, b), (StatusCode::UNAUTHORIZED, json!("Bad signature")));

    // Signed in at HubSpot: the waiting check asks Composio once and turns the warehouse source on.
    Mock::given(method("GET"))
        .and(path("/api/v3/connected_accounts"))
        .and(query_param("user_ids", co.as_str()))
        .respond_with(ok(json!({ "items": [{ "id": "ca_hs", "status": "ACTIVE", "toolkit": { "slug": "hubspot" } }] })))
        .mount(&fake)
        .await;
    let (s, b, _) = call(&app, "GET", "/api/connections/crm?waiting=1", Value::Null).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        b,
        json!({ "ready": true, "crms": { "hubspot": { "status": "new", "enabled": true, "at": null, "error": null, "accounts": 0, "deals": 0, "connected": true } } })
    );
    let jobs: Vec<String> =
        sqlx::query_scalar("select key from pipeline.job_queue where task = 'wh_sync'")
            .fetch_all(&db)
            .await
            .expect("jobs");
    assert_eq!(jobs, [format!("wh:{co}:hubspot")]);
    let (_, b, _) = call(
        &app,
        "POST",
        "/api/connections/crm",
        json!({ "source": "hubspot", "action": "pause" }),
    )
    .await;
    assert_eq!(b, json!({ "ok": true }));
    let (_, b, _) = call(&app, "GET", "/api/connections/crm", Value::Null).await;
    assert_eq!(
        (
            b["crms"]["hubspot"]["enabled"].clone(),
            b["crms"]["hubspot"]["status"].clone()
        ),
        (json!(false), json!("paused"))
    );
    let (_, b, _) = call(
        &app,
        "POST",
        "/api/connections/crm",
        json!({ "source": "hubspot", "action": "resume" }),
    )
    .await;
    assert_eq!(b, json!({ "ok": true }));
    let (s, b, _) = call(
        &app,
        "POST",
        "/api/connections/crm",
        json!({ "source": "hubspot", "action": "sing" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Unknown action" })
        )
    );
    Mock::given(method("DELETE"))
        .and(path("/api/v3/connected_accounts/ca_hs"))
        .respond_with(ok(json!({})))
        .expect(1)
        .mount(&fake)
        .await;
    let (_, b, _) = call(
        &app,
        "POST",
        "/api/connections/crm",
        json!({ "source": "hubspot", "action": "disconnect" }),
    )
    .await;
    assert_eq!(b, json!({ "ok": true }));
    let (st, enabled): (String, bool) = sqlx::query_as(
        "select c.status, s.enabled from connections c join wh.sources s on s.company_id = c.company_id and s.source = 'hubspot'
          where c.company_id::text = $1 and c.tool_key = 'hubspot'",
    )
    .bind(&co).fetch_one(&db).await.expect("crm row");
    assert_eq!((st.as_str(), enabled), ("revoked", false));

    // Bing: a pasted key, checked with Bing first; the site picked; disconnect.
    Mock::given(method("GET"))
        .and(path("/bing/GetUserSites"))
        .and(query_param("apikey", "ABCDEF0123456789XYZ1"))
        .respond_with(ok(json!({ "d": [{ "Url": "https://fernway.com/", "IsVerified": true }, { "Url": "http://other.com", "IsVerified": false }] })))
        .mount(&fake)
        .await;
    let (_, b, _) = call(&app, "GET", "/api/connections/bing", Value::Null).await;
    assert_eq!(
        b,
        json!({ "connected": false, "sites": [], "chosen": null, "auto": null })
    );
    let (s, b, _) = call(
        &app,
        "POST",
        "/api/connections/bing",
        json!({ "key": "short" }),
    )
    .await;
    assert_eq!(
        (s, b["code"].clone()),
        (StatusCode::BAD_REQUEST, json!("bad_key"))
    );
    let (s, b, _) = call(
        &app,
        "POST",
        "/api/connections/bing",
        json!({ "key": " ABCDEF0123456789XYZ1 " }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::OK,
            json!({ "ok": true, "label": "Key …XYZ1 · 1 site", "sites": 2 })
        )
    );
    let on: bool = sqlx::query_scalar(
        "select enabled from wh.sources where company_id::text = $1 and source = 'bing_webmaster'",
    )
    .bind(&co)
    .fetch_one(&db)
    .await
    .expect("bing source");
    assert!(on, "connecting Bing starts its warehouse sync");
    let (_, b, _) = call(&app, "GET", "/api/connections", Value::Null).await;
    let bing_row = b["connections"]
        .as_array()
        .expect("rows")
        .iter()
        .find(|r| r["key"] == "bing-webmaster")
        .cloned()
        .expect("bing row");
    assert_eq!(
        bing_row["account"],
        json!({ "label": "Key …XYZ1 · 1 site", "hover": "Sites: fernway.com" })
    );
    let (_, b, _) = call(
        &app,
        "GET",
        "/api/connections/bing?domain=https://www.Fernway.com/x",
        Value::Null,
    )
    .await;
    assert_eq!(
        b,
        json!({ "connected": true, "sites": [{ "url": "https://fernway.com/", "verified": true }, { "url": "http://other.com", "verified": false }], "chosen": null, "auto": "https://fernway.com/" })
    );
    let (s, b, _) = call(
        &app,
        "POST",
        "/api/connections/bing",
        json!({ "site": "https://nope.com/" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "That site isn't in your Bing Webmaster Tools" })
        )
    );
    let (_, b, _) = call(
        &app,
        "POST",
        "/api/connections/bing",
        json!({ "site": "http://other.com" }),
    )
    .await;
    assert_eq!(b, json!({ "ok": true, "chosen": "http://other.com" }));
    let (_, b, _) = call(&app, "GET", "/api/connections/bing", Value::Null).await;
    assert_eq!(b["chosen"], "http://other.com");
    let (_, b, _) = call(
        &app,
        "POST",
        "/api/connections/bing",
        json!({ "site": null }),
    )
    .await;
    assert_eq!(b, json!({ "ok": true, "chosen": null }));
    let (s, _, _) = call(&app, "POST", "/api/connections/bing", json!({})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (_, b, _) = call(
        &app,
        "POST",
        "/api/connections/bing",
        json!({ "disconnect": true }),
    )
    .await;
    assert_eq!(b, json!({ "ok": true }));
    let (_, b, _) = call(&app, "GET", "/api/connections/bing", Value::Null).await;
    assert_eq!(b["connected"], json!(false));
    let (s, b, _) = call(
        &app,
        "POST",
        "/api/connections/bing",
        json!({ "site": "x" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::CONFLICT,
            json!({ "error": "Connect Bing Webmaster Tools first" })
        )
    );

    // Search Console: the properties the connected Google account sees, the one we'd pick, and a pick.
    let (s, b, _) = call(&app, "GET", "/api/connections/search-console", Value::Null).await;
    assert_eq!(
        (s, b),
        (
            StatusCode::BAD_GATEWAY,
            json!({ "error": "Connect Search Console first" })
        )
    );
    sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status) values ($1::uuid, 'search-console', 'composio', 'ca_gsc', 'active')")
        .bind(&co).execute(&db).await.expect("gsc row");
    proxied(
        &fake,
        "ca_gsc",
        "https://www.googleapis.com/webmasters/v3/sites",
        json!({ "siteEntry": [
        { "siteUrl": "https://www.fernway.com/", "permissionLevel": "siteFullUser" },
        { "siteUrl": "sc-domain:fernway.com", "permissionLevel": "siteOwner" },
        { "siteUrl": "https://old.fernway.com/", "permissionLevel": "siteUnverifiedUser" },
    ] }),
    )
    .await;
    let (s, b, _) = call(
        &app,
        "GET",
        "/api/connections/search-console?domain=fernway.com",
        Value::Null,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");
    assert_eq!(
        b,
        json!({ "sites": [
            { "siteUrl": "https://www.fernway.com/", "permission": "siteFullUser", "kind": "url-prefix" },
            { "siteUrl": "sc-domain:fernway.com", "permission": "siteOwner", "kind": "domain" },
        ], "chosen": null, "auto": "sc-domain:fernway.com" })
    );
    let (s, b, _) = call(&app, "POST", "/api/connections/search-console", json!({})).await;
    assert_eq!(
        (s, b),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Pick a property from the list" })
        )
    );
    let (s, b, _) = call(
        &app,
        "POST",
        "/api/connections/search-console",
        json!({ "site": "https://nope.com/" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "That property isn't in your Search Console" })
        )
    );
    let (_, b, _) = call(
        &app,
        "POST",
        "/api/connections/search-console",
        json!({ "site": "https://www.fernway.com/" }),
    )
    .await;
    assert_eq!(
        b,
        json!({ "ok": true, "chosen": "https://www.fernway.com/" })
    );
    let (_, b, _) = call(&app, "GET", "/api/connections/search-console", Value::Null).await;
    assert_eq!(
        (b["chosen"].clone(), b["auto"].clone()),
        (json!("https://www.fernway.com/"), Value::Null)
    );
    let (_, b, _) = call(
        &app,
        "POST",
        "/api/connections/search-console",
        json!({ "site": null }),
    )
    .await;
    assert_eq!(b, json!({ "ok": true, "chosen": null }));
}

/// Settings › Data source: a pasted key is checked (free), kept sealed, used for that company's data calls, removable.
#[tokio::test]
async fn data_source_key() {
    if std::env::var("TREG_TOKEN").is_ok_and(|v| !v.is_empty()) {
        eprintln!("skipped: this shell has its own TREG_TOKEN (the setting is read-only then)");
        return;
    }
    let Some((_pg, db, co, fake)) = setup().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let mut api = crate::api::Api::from_env(db.clone());
    api.data_base = fake.uri();
    let app = crate::api::routes(api, true);
    Mock::given(method("GET"))
        .and(path("/auth/me"))
        .and(wiremock::matchers::header(
            "X-Treg-Token",
            "tk_good_key_123",
        ))
        .respond_with(ok(json!({ "org_id": "o1" })))
        .mount(&fake)
        .await;
    Mock::given(method("GET"))
        .and(path("/auth/me"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&fake)
        .await;

    let (s, b, _) = call(&app, "GET", "/api/settings/data-source", Value::Null).await;
    assert_eq!(
        (s, b.clone()),
        (
            StatusCode::OK,
            json!({ "provider": "treg", "connected": false, "own": false, "managed": false })
        )
    );
    let (s, b, _) = call(
        &app,
        "PUT",
        "/api/settings/data-source",
        json!({ "key": "tk_bad_key_123" }),
    )
    .await;
    assert_eq!(
        (s, b["error"].clone()),
        (
            StatusCode::BAD_REQUEST,
            json!("That key didn't work · check it and paste it again")
        )
    );
    let (s, b, _) = call(
        &app,
        "PUT",
        "/api/settings/data-source",
        json!({ "provider": "other", "key": "tk_good_key_123" }),
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{b}");
    let (s, b, _) = call(
        &app,
        "PUT",
        "/api/settings/data-source",
        json!({ "key": "tk_good_key_123" }),
    )
    .await;
    assert_eq!(
        (s, b["connected"].clone(), b["own"].clone()),
        (StatusCode::OK, json!(true), json!(true)),
        "{b}"
    );
    assert!(b.get("key").is_none(), "the key never comes back");
    let stored: String =
        sqlx::query_scalar("select value from client_secrets where name = 'key:treg'")
            .fetch_one(&db)
            .await
            .expect("row");
    assert!(!stored.contains("tk_good_key_123"), "kept sealed");

    // The company's data calls now carry its key.
    Mock::given(method("POST"))
        .and(path("/call/treg.companies.search"))
        .and(wiremock::matchers::header(
            "X-Treg-Token",
            "tk_good_key_123",
        ))
        .respond_with(ok(json!({ "output": { "companies": [] } })))
        .mount(&fake)
        .await;
    let p = gtm_providers::Providers::new(
        gtm_providers::Mode::Live,
        fake.uri(),
        None,
        Default::default(),
    )
    .expect("providers");
    assert!(p.data_connected_for(&co));
    let mut attempts = gtm_providers::Attempts::default();
    let r = p
        .call(
            "treg.companies.search",
            &json!({ "q": "x" }),
            &gtm_providers::CallOptions::new(&co, "t1"),
            &mut attempts,
            0,
        )
        .await
        .expect("call");
    assert_eq!(r.status, 200);

    // Removed (this test signs in as the local owner, as the desktop does: the members-only refusal is the same
    // check as the Composio key's).
    let (s, b, _) = call(&app, "DELETE", "/api/settings/data-source", Value::Null).await;
    assert_eq!((s, b["connected"].clone()), (StatusCode::OK, json!(false)));
    assert!(!p.data_connected_for(&co));
}
