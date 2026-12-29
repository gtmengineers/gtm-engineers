//! Connections, end to end against a stand-in sign-in service: the goal card's Cal.com can be signed in to, any of the
//! 1,500 tools can be found, signed in to and used by an agent (reads run, changes ask), a wrong key is said when it's
//! saved, and a real company never gets a made-up answer from Flows › Tools. In a copy of this binary, so the
//! service's address is this run's own.
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use gtm_auth::member::Auth;
use gtm_connections::mcp::{self, Transport};
use gtm_connections::mcp_store as store;
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;
use wiremock::{
    Mock, MockServer, Request as Got, ResponseTemplate,
    matchers::{header as has, method, path, path_regex},
};

use crate::api::actions::{added_tools as AT, chat_tools::Used};

const KEY: &str = "ak_stand_in_only_123";

async fn post(app: &Router, name: &str, b: Value, cookie: &str) -> (StatusCode, Value) {
    let r = app
        .clone()
        .oneshot(
            Request::post(format!("/api/a/{name}"))
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::COOKIE, cookie)
                .header(header::HOST, "localhost:3471")
                .header(header::ORIGIN, "http://localhost:3471")
                .body(Body::from(b.to_string()))
                .expect("req"),
        )
        .await
        .expect("res");
    let s = r.status();
    let b = axum::body::to_bytes(r.into_body(), 1 << 22)
        .await
        .expect("body");
    let v: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
    (
        s,
        if v["result"].is_object() {
            v["result"].clone()
        } else {
            v
        },
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn any_tool() {
    if gtm_db::testing::TempPg::start().await.is_none() {
        eprintln!("skipped: no Postgres");
        return;
    }
    let fake = MockServer::start().await;
    let on = |m: &'static str, p: &'static str| {
        Mock::given(method(m))
            .and(path(p))
            .and(has("x-api-key", KEY))
    };
    let ok = |v: Value| ResponseTemplate::new(200).set_body_json(v);
    Mock::given(has("x-api-key", "ak_wrong_key_000"))
        .respond_with(
            ResponseTemplate::new(401).set_body_json(json!({ "error": { "message": "bad key" } })),
        )
        .mount(&fake)
        .await;
    on("GET", "/api/v3/connected_accounts").respond_with(ok(json!({ "items": [
        { "id": "ca_n", "status": "ACTIVE", "updated_at": "2026-12-01", "toolkit": { "slug": "notion" } },
        { "id": "ca_g", "status": "ACTIVE", "updated_at": "2026-12-01", "toolkit": { "slug": "googleads" } },
        { "id": "ca_m", "status": "ACTIVE", "updated_at": "2026-12-01", "toolkit": { "slug": "metaads" } },
        { "id": "ca_old", "status": "EXPIRED", "updated_at": "2026-12-05", "toolkit": { "slug": "notion" } } ] }))).mount(&fake).await;
    on("GET", "/api/v3.1/toolkits").respond_with(|r: &Got| {
        let q = r.url.query_pairs().find(|(k, _)| k == "search").map(|(_, v)| v.to_string()).unwrap_or_default();
        let all = vec![
            json!({ "slug": "notion", "name": "Notion", "composio_managed_auth_schemes": ["OAUTH2"], "meta": { "description": "Docs", "tools_count": 40, "logo": "https://logos.example/n.png" } }),
            json!({ "slug": "cal", "name": "Cal.com", "composio_managed_auth_schemes": ["OAUTH2"], "meta": {} }),
            json!({ "slug": "apollo", "name": "Apollo", "auth_schemes": ["API_KEY"], "composio_managed_auth_schemes": [], "meta": {} }),
            json!({ "slug": "acme", "name": "Acme", "auth_schemes": ["OAUTH2"], "composio_managed_auth_schemes": [], "meta": {} }),
        ];
        let rows: Vec<Value> = all.into_iter().filter(|t| t["name"].as_str().unwrap_or("").to_lowercase().contains(&q.to_lowercase())).collect();
        ResponseTemplate::new(200).set_body_json(json!({ "items": rows, "total_items": 1512 }))
    }).mount(&fake).await;
    on("GET", "/api/v3/toolkits/notion").respond_with(ok(json!({ "slug": "notion", "name": "Notion", "composio_managed_auth_schemes": ["OAUTH2"] }))).mount(&fake).await;
    on("GET", "/api/v3/toolkits/apollo")
        .respond_with(ok(
            json!({ "slug": "apollo", "name": "Apollo", "auth_schemes": ["API_KEY"] }),
        ))
        .mount(&fake)
        .await;
    on("GET", "/api/v3/toolkits/acme")
        .respond_with(ok(
            json!({ "slug": "acme", "name": "Acme", "auth_schemes": ["OAUTH2"] }),
        ))
        .mount(&fake)
        .await;
    on("GET", "/api/v3.1/auth_configs")
        .respond_with(ok(json!({ "items": [] })))
        .mount(&fake)
        .await;
    on("POST", "/api/v3.1/auth_configs").respond_with(|r: &Got| {
        let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
        ResponseTemplate::new(200).set_body_json(json!({ "auth_config": { "id": format!("ac_{}", b["toolkit"]["slug"].as_str().unwrap_or("")) } }))
    }).mount(&fake).await;
    Mock::given(method("POST")).and(path_regex("^/api/v3(.1)?/connected_accounts/link$")).respond_with(|r: &Got| {
        let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
        ResponseTemplate::new(200).set_body_json(json!({ "redirect_url": format!("https://signin.example/{}", b["auth_config_id"].as_str().unwrap_or("")) }))
    }).mount(&fake).await;
    on("GET", "/api/v3.1/tools").respond_with(ok(json!({ "items": [
        { "slug": "NOTION_SEARCH", "description": "Search pages", "tags": ["readOnlyHint"], "input_parameters": { "properties": { "q": { "type": "string", "description": "Words" } }, "required": ["q"] } } ] }))).mount(&fake).await;
    on("GET", "/api/v3.1/tools/NOTION_SEARCH").respond_with(ok(json!({ "slug": "NOTION_SEARCH", "tags": ["readOnlyHint"], "toolkit": { "slug": "notion" } }))).mount(&fake).await;
    on("GET", "/api/v3.1/tools/NOTION_ADD_PAGE")
        .respond_with(ok(
            json!({ "slug": "NOTION_ADD_PAGE", "tags": [], "toolkit": { "slug": "notion" } }),
        ))
        .mount(&fake)
        .await;
    on("GET", "/api/v3.1/tools/GMAIL_SEND_EMAIL")
        .respond_with(ok(
            json!({ "slug": "GMAIL_SEND_EMAIL", "tags": [], "toolkit": { "slug": "gmail" } }),
        ))
        .mount(&fake)
        .await;
    on("POST", "/api/v3.1/tools/execute/NOTION_SEARCH")
        .respond_with(ok(
            json!({ "successful": true, "data": { "pages": ["Launch plan"] }, "error": null }),
        ))
        .expect(1)
        .mount(&fake)
        .await;
    on("POST", "/api/v3.1/tools/execute/NOTION_ADD_PAGE")
        .respond_with(ok(
            json!({ "successful": true, "data": { "id": "p1" }, "error": null }),
        ))
        .expect(1)
        .mount(&fake)
        .await;
    on("DELETE", "/api/v3/connected_accounts/ca_g")
        .respond_with(ok(json!({})))
        .expect(1)
        .mount(&fake)
        .await;
    on("DELETE", "/api/v3/connected_accounts/ca_m")
        .respond_with(ok(json!({})))
        .expect(1)
        .mount(&fake)
        .await;
    // Google and Meta themselves, as the sign-in's proxy answers for them.
    on("POST", "/api/v3/tools/execute/proxy").respond_with(|r: &Got| {
        let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
        let ep = b["endpoint"].as_str().unwrap_or("");
        let login = b["parameters"].as_array().into_iter().flatten().any(|p| p["type"] == "header" && p["name"] == "login-customer-id" && p["value"] == "900");
        let data = if ep.ends_with("customers:listAccessibleCustomers") {
            json!({ "resourceNames": ["customers/900"] })
        } else if ep.ends_with("/customers/900/googleAds:searchStream") {
            json!([{ "results": [{ "customerClient": { "id": "900", "manager": true, "descriptiveName": "Agency" } }, { "customerClient": { "id": "111", "descriptiveName": "Toolco Ads", "currencyCode": "USD" } }] }])
        } else if ep.ends_with("/customers/111/googleAds:searchStream") && login {
            json!([{ "results": [{ "campaign": { "id": "5" } }] }])
        } else if ep.ends_with("/me") {
            json!({ "id": "1", "name": "Ann" })
        } else if ep.ends_with("/me/adaccounts") {
            json!({ "data": [{ "id": "act_7", "name": "Toolco Meta", "account_status": 1, "currency": "USD" }] })
        } else if ep.ends_with("/promote_pages") {
            json!({ "data": [{ "id": "p1", "name": "Toolco Page" }] })
        } else if ep.ends_with("/adspixels") {
            json!({ "data": [] })
        } else if ep.ends_with("/act_7/campaigns") && b["method"] == "POST" && b["body"]["status"] == "PAUSED" {
            json!({ "id": "c9" })
        } else {
            return ResponseTemplate::new(200).set_body_json(json!({ "status": 400, "data": { "error": { "message": format!("unexpected {ep}") } } }));
        };
        ResponseTemplate::new(200).set_body_json(json!({ "status": 200, "data": data, "headers": {} }))
    }).mount(&fake).await;
    on("DELETE", "/api/v3/connected_accounts/ca_n")
        .respond_with(ok(json!({})))
        .expect(1)
        .mount(&fake)
        .await;

    let out = tokio::process::Command::new(std::env::current_exe().expect("exe"))
        .args([
            "tests_any_tool::child",
            "--exact",
            "--ignored",
            "--nocapture",
        ])
        .env("COMPOSIO_BASE_URL", fake.uri())
        .env_remove("PROVIDERS_LIVE")
        .env_remove("PAID_CALLS_APPROVED")
        .output()
        .await
        .expect("run");
    assert!(
        out.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "run by any_tool with its stand-in service's address"]
async fn child() {
    if std::env::var("COMPOSIO_BASE_URL").is_err() {
        return;
    }
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Toolco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, "ann@toolco.example", "Ann Owner")
        .await
        .expect("ann");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(&ann.id).bind(&co).execute(&db).await.expect("role");
    let c = format!(
        "gtm_sid={}",
        gtm_auth::own::start_session(&db, &ann.id)
            .await
            .expect("sid")
    );
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    let hooked = api.gads.conn.clone();
    let app = crate::api::routes(api, true);

    // Before the key: the directory says so.
    let (_, r) = post(&app, "tools.directory", json!({}), &c).await;
    assert_eq!(r["ready"], false, "{r}");
    // A wrong key isn't saved.
    let (s, r) = post(
        &app,
        "frame.saveKey",
        json!({ "tool": "Composio", "key": "ak_wrong_key_000" }),
        &c,
    )
    .await;
    assert!(
        s.is_client_error() && r.to_string().contains("didn't work"),
        "{s} {r}"
    );
    let (s, r) = post(
        &app,
        "frame.saveKey",
        json!({ "tool": "Composio", "key": KEY }),
        &c,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");

    // Cal.com, as the goal card offers it (and every other row the goal card can offer).
    for id in [
        "cal-com",
        "calendly",
        "analytics",
        "webflow",
        "kit",
        "hubspot",
        "gads",
        "meta-ads",
    ] {
        let (s, r) = post(&app, "frame.connectTool", json!({ "id": id }), &c).await;
        assert_eq!(
            (s, r["state"].as_str()),
            (StatusCode::OK, Some("link")),
            "{id}: {r}"
        );
    }

    let (_, r) = post(&app, "tools.directory", json!({ "q": "" }), &c).await;
    assert_eq!(
        (r["total"].as_i64(), r["rows"].as_array().map(Vec::len)),
        (Some(1512), Some(4)),
        "{r}"
    );
    let how = |n: &str| {
        r["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|x| x["slug"] == n)
            .map(|x| (x["how"].clone(), x["row"].clone()))
            .expect("row")
    };
    assert_eq!(how("cal"), (json!("sign-in"), json!("cal-com")));
    assert_eq!(how("apollo"), (json!("key"), Value::Null));
    assert_eq!(how("acme").0, "own-app");

    for slug in ["notion", "apollo"] {
        let (_, r) = post(&app, "tools.connectApp", json!({ "slug": slug }), &c).await;
        assert_eq!(r["url"], format!("https://signin.example/ac_{slug}"), "{r}");
    }
    let (s, r) = post(&app, "tools.connectApp", json!({ "slug": "acme" }), &c).await;
    assert!(
        s.is_client_error() && r.to_string().contains("developer app"),
        "{r}"
    );

    // Back from Notion's page: on for every agent.
    let back = Request::get(format!(
        "/api/b/connections/return?tool=app%3Anotion&co={co}"
    ))
    .header(header::COOKIE, &c)
    .body(Body::empty())
    .expect("req");
    let r = app.clone().oneshot(back).await.expect("res");
    assert_eq!(r.status(), StatusCode::FOUND);
    let all = AT::offered(&db, &co, "chief").await;
    assert_eq!(all.len(), 2);
    let a = store::list(&db, &co).await.expect("list").remove(0);
    assert_eq!(
        (a.name.as_str(), a.args.get(1).map(String::as_str)),
        ("Notion", Some("ca_n"))
    );
    let used = |i: usize, v: Value| {
        let (db, co, user, o) = (&db, &co, &ann.id, &all[i]);
        async move { AT::use_offered(db, co, user, "chief", "", o, &v).await }
    };
    let got = |u: Used| match u {
        Used::Got(v) => v.to_string(),
        Used::Failed(m) => format!("FAILED {m}"),
        Used::Ask(_) => "ASK".into(),
        Used::NoTool => "NONE".into(),
    };
    let r = got(used(0, json!({ "query": "search" })).await);
    assert!(
        r.contains("NOTION_SEARCH") && r.contains("onlyReads"),
        "{r}"
    );
    let r = got(used(
        1,
        json!({ "action": "NOTION_SEARCH", "inputs": { "q": "plan" } }),
    )
    .await);
    assert!(r.contains("Launch plan"), "{r}");
    // A change asks; another tool's action is refused.
    assert_eq!(
        got(used(1, json!({ "action": "NOTION_ADD_PAGE", "inputs": {} })).await),
        "ASK"
    );
    let r = got(used(1, json!({ "action": "GMAIL_SEND_EMAIL", "inputs": {} })).await);
    assert!(r.starts_with("FAILED"), "{r}");
    // The yes runs it, once.
    let (s, r) = post(
        &app,
        "tools.run",
        json!({ "toolId": a.id, "tool": "NOTION_ADD_PAGE", "agent": "chief", "args": {} }),
        &c,
    )
    .await;
    assert_eq!((s, r["ok"].clone()), (StatusCode::OK, json!(true)), "{r}");
    assert!(matches!(
        store::transport(&db, &co, &a).await.expect("t"),
        Transport::App(_)
    ));
    assert!(
        mcp::list_tools(&store::transport(&db, &co, &a).await.expect("t"))
            .await
            .is_ok()
    );
    // Removed: signed out there too.
    let (s, r) = post(&app, "tools.remove", json!({ "id": a.id }), &c).await;
    assert_eq!(s, StatusCode::OK, "{r}");

    // Google Ads and Meta Ads on one click: back from the page, pick the account, read, change, disconnect.
    for id in ["gads", "meta-ads"] {
        let back = Request::get(format!("/api/b/connections/return?tool={id}&co={co}"))
            .header(header::COOKIE, &c)
            .body(Body::empty())
            .expect("req");
        assert_eq!(
            app.clone().oneshot(back).await.expect("res").status(),
            StatusCode::FOUND
        );
    }
    let g = hooked;
    let st = g.status(&co, true).await;
    assert_eq!(
        (st["state"].as_str(), st["configured"].as_bool()),
        (Some("pick_accounts"), Some(true)),
        "{st}"
    );
    assert!(st.to_string().contains("Toolco Ads"), "{st}");
    g.pick_accounts(&co, &["111".into()]).await.expect("pick");
    let rows = g
        .search(&co, "111", "SELECT campaign.id FROM campaign", Some("900"))
        .await
        .expect("read");
    assert_eq!(rows[0]["campaign"]["id"], "5");
    let m = gtm_areas::meta::publish::Meta::from_env(db.clone());
    assert_eq!(m.view(&co).await.expect("view")["status"], "choose");
    m.choose(&co, "act_7", "p1", None, None)
        .await
        .expect("choose");
    let made = m
        .call(
            &co,
            "POST",
            "act_7/campaigns",
            &[("name", json!("T")), ("status", json!("PAUSED"))],
        )
        .await
        .expect("make");
    assert_eq!(made["id"], "c9");
    let on: Vec<String> = sqlx::query_scalar(
        "select source from wh.sources where company_id::text = $1 and enabled order by 1",
    )
    .bind(&co)
    .fetch_all(&db)
    .await
    .expect("sources");
    assert_eq!(
        on,
        ["google_ads", "meta_ads"],
        "their numbers go into the warehouse"
    );
    // Signing in again keeps the account and Page.
    m.connect_signed_in(&co).await.expect("again");
    assert_eq!(m.view(&co).await.expect("view")["status"], "ok");
    for id in ["gads", "meta-ads"] {
        let (s, r) = post(&app, "frame.removeConnection", json!({ "id": id }), &c).await;
        assert_eq!(s, StatusCode::OK, "{r}");
        if id == "gads" {
            assert_eq!(g.status(&co, false).await["state"], "not_connected");
        } else {
            assert_eq!(m.view(&co).await.expect("view")["connected"], false);
        }
    }
    // Flows › Tools never makes up people, emails or volumes for a real company.
    for (t, b) in [
        (
            "outbound.tool.people",
            json!({ "domain": "acme.com", "role": "CMO" }),
        ),
        (
            "outbound.tool.email",
            json!({ "name": "Ann Lee", "domain": "acme.com" }),
        ),
        ("ads.tool.volume", json!({ "kws": "crm" })),
    ] {
        let (s, r) = post(&app, t, b, &c).await;
        assert!(
            s.is_client_error() && r.to_string().contains("in the chat"),
            "{t}: {s} {r}"
        );
    }
}
