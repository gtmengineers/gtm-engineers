//! Google Ads, keyword plan, Make an ad and own-key routes answer like Node (statuses, JSON keys, words, cookies).

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use tower::ServiceExt;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[tokio::test]
async fn google_ads_routes() {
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
    sqlx::query("insert into company_state (company_id, key, doc, version, updated_by) values ($1, 'search', $2::jsonb, 1, 't')")
        .bind(&co)
        .bind(json!({ "context": { "site": "fernway.com", "company": "Fernway", "country": "United States" } }))
        .execute(&db)
        .await
        .expect("search doc");
    let fake = MockServer::start().await;
    let dir = std::env::temp_dir().join(format!("gtm-gads-route-{}", std::process::id()));
    let mut api = crate::api::Api::from_env(db.clone());
    api.ads.files = gtm_files::Store {
        r2: None,
        local: dir.clone(),
        production: false,
    };
    api.gads.conn.client_id = None;
    api.gads.conn.client_secret = None;
    api.gads.conn.app_url = "http://localhost:3300".into();
    api.gads.providers = None;
    api.gads.gen_key = gtm_auth::sealed::Keys::fixed(gtm_auth::sealed::Purpose::Gen, [9u8; 32]);
    api.gads.fal_base = fake.uri();
    api.gads.hf_base = fake.uri();
    let unconfigured = crate::api::routes(api.clone(), true);
    api.gads.conn.client_id = Some("cid".into());
    api.gads.conn.client_secret = Some("secret".into());
    let gads = api.gads.clone();
    let app = crate::api::routes(api, true);

    let send =
        |app: axum::Router, m: &str, uri: &str, body: Value, extra: Vec<(&'static str, String)>| {
            let mut req = Request::builder()
                .method(m)
                .uri(uri)
                .header("content-type", "application/json");
            for (k, v) in extra {
                req = req.header(k, v);
            }
            let req = req
                .body(Body::from(if body.is_null() {
                    String::new()
                } else {
                    body.to_string()
                }))
                .expect("req");
            async move { app.oneshot(req).await.expect("res") }
        };
    // The app's own pages send their origin (APP_URL, else the request's own).
    let own = std::env::var("APP_URL")
        .map(|u| u.trim_end_matches('/').to_owned())
        .unwrap_or_else(|_| "http://localhost:3300".into());
    let same = vec![("host", "localhost:3300".to_owned()), ("origin", own)];
    let call = |m: &str, uri: &str, body: Value| {
        send(
            app.clone(),
            m,
            uri,
            body,
            if m == "GET" { vec![] } else { same.clone() },
        )
    };
    let json_of = |res: axum::response::Response| async move {
        let st = res.status();
        let b = axum::body::to_bytes(res.into_body(), 1 << 22)
            .await
            .expect("body");
        (
            st,
            serde_json::from_slice::<Value>(&b)
                .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&b).into_owned())),
        )
    };
    let loc = |res: &axum::response::Response| {
        res.headers()
            .get(header::LOCATION)
            .map(|v| v.to_str().expect("test").to_owned())
            .unwrap_or_default()
    };
    let cookie = |res: &axum::response::Response| {
        res.headers()
            .get(header::SET_COOKIE)
            .map(|v| v.to_str().expect("test").to_owned())
            .unwrap_or_default()
    };

    // ---- the connection ----
    let (st, v) = json_of(call("GET", "/api/connections/google-ads", Value::Null).await).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        (
            v["configured"].clone(),
            v["connected"].clone(),
            v["state"].clone(),
            v["accounts"].clone()
        ),
        (
            json!(true),
            json!(false),
            json!("not_connected"),
            Value::Null
        ),
        "{v}"
    );
    assert_eq!(
        v.as_object().expect("test").keys().collect::<Vec<_>>(),
        [
            "configured",
            "serviceAccount",
            "connected",
            "state",
            "picked",
            "error"
        ]
    );
    let (st, v) = json_of(call("POST", "/api/connections/google-ads", json!({})).await).await;
    assert_eq!(
        (st, v),
        (StatusCode::BAD_REQUEST, json!({ "error": "Bad request" }))
    );
    let (st, v) = json_of(
        call(
            "POST",
            "/api/connections/google-ads",
            json!({ "disconnect": true }),
        )
        .await,
    )
    .await;
    assert_eq!((st, v), (StatusCode::OK, json!({ "ok": true })));
    let res = send(
        unconfigured.clone(),
        "GET",
        "/api/connections/google-ads/start",
        Value::Null,
        vec![],
    )
    .await;
    assert_eq!(
        (res.status(), loc(&res)),
        (
            StatusCode::SEE_OTHER,
            "http://localhost:3300/agent?settings=setup&gads=not_ready".to_owned()
        )
    );
    let res = call("GET", "/api/connections/google-ads/start", Value::Null).await;
    assert_eq!(res.status(), StatusCode::SEE_OTHER);
    let to = loc(&res);
    assert!(
        to.starts_with("https://accounts.google.com/o/oauth2/v2/auth?")
            && to.contains("client_id=cid")
            && to.contains("access_type=offline"),
        "{to}"
    );
    let c = cookie(&res);
    assert!(
        c.starts_with("gads_oauth=")
            && c.contains("; Path=/api/connections/google-ads; Expires=")
            && c.ends_with("; Max-Age=600; HttpOnly; SameSite=lax"),
        "{c}"
    );
    let state = to
        .split(['?', '&'])
        .find_map(|kv| kv.strip_prefix("state="))
        .expect("test")
        .to_owned();
    let jar = c.split(';').next().expect("test").to_owned();
    let res = call(
        "GET",
        "/api/connections/google-ads/callback?code=x&state=y",
        Value::Null,
    )
    .await;
    assert_eq!(
        (loc(&res), cookie(&res)),
        (
            "http://localhost:3300/agent?settings=setup&gads=expired".to_owned(),
            "gads_oauth=; Path=/api/connections/google-ads; Max-Age=0".to_owned()
        )
    );
    let res = send(
        app.clone(),
        "GET",
        &format!("/api/connections/google-ads/callback?error=access_denied&state={state}"),
        Value::Null,
        vec![("cookie", jar.clone())],
    )
    .await;
    assert_eq!(
        loc(&res),
        "http://localhost:3300/agent?settings=setup&gads=denied"
    );
    let res = send(
        app.clone(),
        "GET",
        "/api/connections/google-ads/callback?code=x&state=wrong",
        Value::Null,
        vec![("cookie", jar.clone())],
    )
    .await;
    assert_eq!(
        loc(&res),
        "http://localhost:3300/agent?settings=setup&gads=expired"
    );

    // ---- the Ads screens ----
    let (st, v) = json_of(call("GET", "/api/ads/overview?range=7", Value::Null).await).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        (
            v["state"].clone(),
            v["campaigns"].clone(),
            v["accounts"].clone()
        ),
        (json!("not_connected"), json!([]), json!([])),
        "{v}"
    );
    let (st, v) = json_of(call("GET", "/api/ads/campaign?account=12a", Value::Null).await).await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Which campaign?" })
        )
    );
    let (st, v) = json_of(call("GET", "/api/ads/keyword-plan", Value::Null).await).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        v.as_object().expect("test").keys().collect::<Vec<_>>(),
        [
            "plan",
            "inputs",
            "google",
            "accounts",
            "estimate",
            "countries"
        ]
    );
    assert_eq!(
        (
            v["plan"].clone(),
            v["google"].clone(),
            v["accounts"].clone(),
            v["inputs"]["site"].clone()
        ),
        (Value::Null, json!(false), json!([]), json!("fernway.com"))
    );
    assert_eq!(v["countries"][0], "United States");
    let (st, v) = json_of(
        send(
            app.clone(),
            "POST",
            "/api/ads/keyword-plan",
            json!({}),
            vec![("origin", "https://evil.example".into())],
        )
        .await,
    )
    .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::FORBIDDEN,
            json!({ "error": "Not allowed from here" })
        )
    );
    let (st, v) = json_of(
        call(
            "POST",
            "/api/ads/keyword-plan",
            json!({ "competitors": [] }),
        )
        .await,
    )
    .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Add at least one competitor or one thing you sell" })
        )
    );
    let (st, v) =
        json_of(call("GET", "/api/ads/keyword-plan/export?id=nope", Value::Null).await).await;
    assert_eq!(
        (st, v),
        (
            StatusCode::NOT_FOUND,
            json!("No campaigns in this plan yet")
        )
    );

    // A grouped plan: edits, picks, the Editor file.
    let id = "00000000-0000-4000-8000-0000000000aa";
    let plan = json!({ "keywords": [{ "k": "clm software", "text": "clm software", "volume": 100, "low": null, "high": null, "competition": null, "from": [], "bidders": [], "pile": "keep" }],
        "campaigns": [{ "name": "Search - High intent - US", "rung": "high_intent", "adGroups": [{ "id": "g1", "name": "CLM", "promise": "", "keywords": ["clm software"], "landing": "", "needsPage": "" }] }],
        "negatives": [], "unplaced": [], "spent": [], "grouped": "done", "decided": { "clm software": "keep" } });
    sqlx::query("insert into ads_keyword_plans (id, company_id, state, inputs, result) values ($1::uuid, $2, 'ready', $3::jsonb, $4::jsonb)")
        .bind(id)
        .bind(&co)
        .bind(json!({ "site": "fernway.com", "brand": "Fernway", "competitors": [], "seeds": [], "country": "United States", "location": 2840, "lang": "en", "icp": "", "sells": "" }))
        .bind(&plan)
        .execute(&db)
        .await
        .expect("plan");
    let (st, v) = json_of(
        call(
            "POST",
            "/api/ads/keyword-plan",
            json!({ "id": id, "edit": { "op": "rename", "group": "CLM", "name": "CLM tools" } }),
        )
        .await,
    )
    .await;
    assert_eq!(
        (
            st,
            v["result"]["campaigns"][0]["adGroups"][0]["name"].clone()
        ),
        (StatusCode::OK, json!("CLM tools"))
    );
    let (st, v) = json_of(
        call(
            "POST",
            "/api/ads/keyword-plan",
            json!({ "id": id, "action": "push", "account": "1", "dailyBudget": 10 }),
        )
        .await,
    )
    .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Pick one of your ad accounts" })
        )
    );
    let (st, v) = json_of(
        call(
            "POST",
            "/api/ads/keyword-plan",
            json!({ "id": id, "action": "make_pages" }),
        )
        .await,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let res = call(
        "GET",
        &format!("/api/ads/keyword-plan/export?id={id}"),
        Value::Null,
    )
    .await;
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(
        res.headers()[header::CONTENT_DISPOSITION],
        "attachment; filename=\"google-ads-plan-fernway.com.csv\""
    );
    let (_, csv) = json_of(res).await;
    assert!(
        csv.as_str()
            .expect("test")
            .contains("Search - High intent - US,,,,,,CLM tools,,clm software,Phrase,"),
        "{csv}"
    );
    let (st, v) = json_of(
        call(
            "POST",
            "/api/ads/keyword-plan",
            json!({ "id": id, "keys": ["clm software"], "pile": "check" }),
        )
        .await,
    )
    .await;
    assert_eq!(
        (st, v["result"]["decided"].clone()),
        (StatusCode::OK, json!({}))
    );
    assert_eq!(
        v["result"]["campaigns"],
        json!([]),
        "unpicking takes it out of its ad group"
    );

    // ---- own keys ----
    let (st, v) = json_of(call("GET", "/api/ads/keys", Value::Null).await).await;
    assert_eq!(
        (st, v),
        (
            StatusCode::OK,
            json!({ "keys": {}, "pay": "credits", "dataKey": false })
        )
    );
    let (st, v) = json_of(
        call(
            "POST",
            "/api/ads/keys",
            json!({ "provider": "fal", "key": "short" }),
        )
        .await,
    )
    .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Paste the whole key" })
        )
    );
    let (st, v) = json_of(
        call(
            "POST",
            "/api/ads/keys",
            json!({ "provider": "higgsfield", "key": "has a space in it ok" }),
        )
        .await,
    )
    .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Paste the key ID and secret" })
        )
    );
    Mock::given(method("POST"))
        .and(path(
            "/fal-ai/minimax/hailuo-2.3-fast/standard/image-to-video",
        ))
        .respond_with(ResponseTemplate::new(422).set_body_json(json!({ "detail": "missing" })))
        .mount(&fake)
        .await;
    Mock::given(method("POST"))
        .and(path("/minimax/hailuo-2.3/standard/image-to-video"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&fake)
        .await;
    let (st, v) = json_of(
        call(
            "POST",
            "/api/ads/keys",
            json!({ "provider": "higgsfield", "key": "hf-id:hf-secret-0000" }),
        )
        .await,
    )
    .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Higgsfield didn't accept that key" })
        )
    );
    let (st, v) = json_of(
        call(
            "POST",
            "/api/ads/keys",
            json!({ "provider": "fal", "key": "fal-abcdefghijklmn-9876" }),
        )
        .await,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["keys"]["fal"]["last4"], "9876");
    assert_eq!(v["pay"], "fal");
    assert!(v["keys"]["fal"].get("sealed").is_none());
    let (st, v) = json_of(call("PATCH", "/api/ads/keys", json!({ "pay": "nope" })).await).await;
    assert_eq!(
        (st, v),
        (StatusCode::BAD_REQUEST, json!({ "error": "Bad request" }))
    );
    let (st, v) =
        json_of(call("PATCH", "/api/ads/keys", json!({ "pay": "higgsfield" })).await).await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Connect that account first" })
        )
    );
    let (st, v) = json_of(call("PATCH", "/api/ads/keys", json!({ "pay": "credits" })).await).await;
    assert_eq!((st, v["pay"].clone()), (StatusCode::OK, json!("credits")));
    let (st, v) = json_of(call("DELETE", "/api/ads/keys?provider=fal", Value::Null).await).await;
    assert_eq!(
        (st, v),
        (
            StatusCode::OK,
            json!({ "keys": {}, "pay": "credits", "dataKey": false })
        )
    );
    let (st, _) = json_of(call("DELETE", "/api/ads/keys?provider=x", Value::Null).await).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);

    // ---- Make an ad ----
    let (st, v) = json_of(call("POST", "/api/ads/make", json!({ "headline": "Hi" })).await).await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Say what the ad is about" })
        )
    );
    let (st, v) = json_of(
        call(
            "POST",
            "/api/ads/make",
            json!({ "brief": "A calendar", "pay": "fal" }),
        )
        .await,
    )
    .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Connect your fal key in Settings › Pictures first" })
        )
    );
    let (st, v) = json_of(call("POST", "/api/ads/make", json!({ "brief": "A calendar", "headline": "Close in 3 days", "size": "meta-4x5", "versions": 1, "brand": { "name": "Fernway", "colors": ["#0f5132", "blue"] } })).await).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        v.as_object().expect("test").keys().collect::<Vec<_>>(),
        ["job", "live", "pay"]
    );
    assert_eq!(
        (v["live"].clone(), v["pay"].clone()),
        (json!(false), json!("credits"))
    );
    let job = v["job"].as_str().expect("test").to_owned();
    let mut last = Value::Null;
    for _ in 0..50 {
        let (st, v) =
            json_of(call("GET", &format!("/api/ads/make?job={job}"), Value::Null).await).await;
        assert_eq!(st, StatusCode::OK);
        last = v;
        if last["state"] != "making" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(
        (
            last["state"].clone(),
            last["kind"].clone(),
            last["size"].clone(),
            last["versions"][0]["state"].clone()
        ),
        (
            json!("ready"),
            json!("image"),
            json!("meta-4x5"),
            json!("ready")
        ),
        "{last}"
    );
    assert!(last["seconds"].is_number());
    let (st, v) = json_of(call("GET", "/api/ads/make?job=nope", Value::Null).await).await;
    assert_eq!(
        (st, v),
        (StatusCode::NOT_FOUND, json!({ "error": "Not found" }))
    );
    let now = chrono::Utc::now().timestamp_millis();
    gads.mem
        .lock()
        .expect("test")
        .hits
        .insert(co.clone(), vec![now; 40]);
    let (st, v) = json_of(call("POST", "/api/ads/make", json!({ "brief": "x" })).await).await;
    assert_eq!(
        (st, v),
        (
            StatusCode::TOO_MANY_REQUESTS,
            json!({ "error": "That's a lot of ads in an hour. Try again a little later." })
        )
    );
    let _ = std::fs::remove_dir_all(&dir);
}
