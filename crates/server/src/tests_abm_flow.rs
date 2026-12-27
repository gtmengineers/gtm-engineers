//! ABM's LinkedIn Ads connection and ABM flows against a real database, with LinkedIn and the mail tools as local
//! fakes (wiremock on 127.0.0.1). Sign-in off: the local owner, who can't build plays (as Node).

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{Value, json};
use tower::ServiceExt;
use wiremock::matchers::{header, method, path, path_regex, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

struct Got {
    status: StatusCode,
    headers: axum::http::HeaderMap,
    json: Value,
}

async fn send(
    app: &axum::Router,
    m: &str,
    uri: &str,
    ty: &str,
    body: Vec<u8>,
    cookie: Option<&str>,
) -> Got {
    let mut b = Request::builder().method(m).uri(uri);
    if !ty.is_empty() {
        b = b.header("content-type", ty);
    }
    if let Some(c) = cookie {
        b = b.header("cookie", c);
    }
    let res = app
        .clone()
        .oneshot(b.body(Body::from(body)).expect("req"))
        .await
        .expect("res");
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 22)
        .await
        .expect("body");
    Got {
        status,
        headers,
        json: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    }
}
async fn call(app: &axum::Router, m: &str, uri: &str, body: Value) -> (StatusCode, Value) {
    let b = if body.is_null() {
        vec![]
    } else {
        body.to_string().into_bytes()
    };
    let g = send(app, m, uri, "application/json", b, None).await;
    (g.status, g.json)
}
fn location(g: &Got) -> String {
    g.headers
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_owned()
}
fn set_cookie(g: &Got) -> String {
    g.headers
        .get("set-cookie")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_owned()
}

/// The fake LinkedIn: OAuth, ad accounts, typeahead, audience counts, creating and updating campaigns.
async fn fake_linkedin(fake: &MockServer) {
    Mock::given(method("POST"))
        .and(path("/accessToken"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "at_secret_1", "expires_in": 5_184_000, "refresh_token": "rt_secret_1", "refresh_token_expires_in": 31_536_000, "scope": "r_ads rw_ads",
        })))
        .mount(fake)
        .await;
    Mock::given(method("GET"))
        .and(path("/adAccountUsers"))
        .and(header("authorization", "Bearer at_secret_1"))
        .and(header("Linkedin-Version", "202610"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "elements": [{ "account": "urn:li:sponsoredAccount:5001", "role": "ACCOUNT_BILLING_ADMIN" }] })))
        .mount(fake)
        .await;
    Mock::given(method("GET"))
        .and(path("/adAccounts/5001"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "name": "Fernway Ads", "currency": "USD", "status": "ACTIVE", "reference": "urn:li:organization:777", "test": false,
        })))
        .mount(fake)
        .await;
    Mock::given(method("GET"))
        .and(path("/adTargetingEntities"))
        .and(query_param("q", "typeahead"))
        .respond_with(|req: &wiremock::Request| {
            let facet = req.url.query_pairs().find(|(k, _)| k == "facet").map(|(_, v)| v.into_owned()).unwrap_or_default();
            let els = if facet.ends_with("employers") {
                json!([{ "urn": "urn:li:organization:9001", "name": "Acme Corp" }])
            } else if facet.ends_with("titles") {
                json!([{ "urn": "urn:li:title:68", "name": "Chief Financial Officer" }, { "urn": "urn:li:title:1", "name": "CFO" }])
            } else {
                json!([{ "urn": "urn:li:geo:103644278", "name": "United States" }])
            };
            ResponseTemplate::new(200).set_body_json(json!({ "elements": els }))
        })
        .mount(fake)
        .await;
    Mock::given(method("GET"))
        .and(path("/audienceCounts"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({ "elements": [{ "total": 5200 }] })),
        )
        .mount(fake)
        .await;
    Mock::given(method("POST"))
        .and(path_regex(r"^/adAccounts/5001/adCampaignGroups$"))
        .respond_with(ResponseTemplate::new(201).insert_header("x-restli-id", "11"))
        .mount(fake)
        .await;
    Mock::given(method("POST"))
        .and(path_regex(r"^/adAccounts/5001/adCampaigns$"))
        .respond_with(ResponseTemplate::new(201).insert_header("x-restli-id", "22"))
        .mount(fake)
        .await;
    Mock::given(method("POST"))
        .and(path_regex(r"^/adAccounts/5001/creatives$"))
        .respond_with(
            ResponseTemplate::new(201).insert_header("x-restli-id", "urn:li:sponsoredCreative:33"),
        )
        .mount(fake)
        .await;
    // Updates (X-RestLi-Method: PARTIAL_UPDATE) on groups, campaigns and creatives.
    Mock::given(method("POST"))
        .and(path_regex(
            r"^/adAccounts/5001/(adCampaignGroups|adCampaigns|creatives)/.+$",
        ))
        .and(header("X-RestLi-Method", "PARTIAL_UPDATE"))
        .respond_with(ResponseTemplate::new(204))
        .mount(fake)
        .await;
}

#[tokio::test]
async fn abm_linkedin_and_flow() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("workspace");
    let fake = MockServer::start().await;
    fake_linkedin(&fake).await;

    let mut api = crate::api::Api::from_env(db.clone());
    api.app_url = "https://app.example.com".into();
    let li = &mut api.abm_li;
    li.rest = fake.uri();
    li.oauth = fake.uri();
    li.version = "202610".into();
    li.client_id = Some("cid_1".into());
    li.client_secret = Some("csecret_1".into());
    li.redirect = "https://app.example.com/api/abm/linkedin/callback".into();
    li.app_url = "https://app.example.com".into();
    li.providers = None;
    li.readonly = vec![];
    li.standard = false;
    li.key = gtm_auth::sealed::Keys::fixed(gtm_auth::sealed::Purpose::Abm, [7u8; 32]);
    let mb = &mut api.abm_mail;
    mb.app_url = "https://app.example.com".into();
    let base = fake.uri();
    mb.bases = gtm_areas::abm_flow::mail::Bases {
        lob: format!("{base}/lob/v1"),
        goody_live: format!("{base}/goody"),
        goody_test: format!("{base}/goody-sandbox"),
        postgrid: format!("{base}/postgrid"),
        thanks: format!("{base}/thanks"),
        snappy: format!("{base}/snappy"),
    };
    let li_for_worker = api.abm_li.clone();
    let mail_for_worker = api.abm_mail.clone();
    let files = api.ads.files.clone();
    let app = crate::api::routes(api, true);

    // ---- LinkedIn connection -------------------------------------------------------------------------------------
    let (s, b) = call(&app, "GET", "/api/abm/linkedin", Value::Null).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        (b["configured"].clone(), b["connected"].clone()),
        (json!(true), json!(false)),
        "{b}"
    );

    let g = send(&app, "GET", "/api/abm/linkedin/start", "", vec![], None).await;
    assert_eq!(g.status, StatusCode::SEE_OTHER);
    let loc = location(&g);
    assert!(
        loc.starts_with(&format!(
            "{base}/authorization?response_type=code&client_id=cid_1&redirect_uri="
        )),
        "{loc}"
    );
    let sc = set_cookie(&g);
    assert!(sc.starts_with("abm_li_oauth="), "{sc}");
    assert!(
        sc.contains("; Path=/api/abm/linkedin; Expires=")
            // Secure only on an https address (the app's originOf); this test runs on http.
            && sc.ends_with("; Max-Age=600; HttpOnly; SameSite=lax"),
        "{sc}"
    );
    let cookie = sc.split(';').next().unwrap_or("").to_owned();
    let state = url::Url::parse(&loc)
        .expect("url")
        .query_pairs()
        .find(|(k, _)| k == "state")
        .map(|(_, v)| v.into_owned())
        .expect("state");

    let back = |g: &Got| location(g).rsplit("lads=").next().unwrap_or("").to_owned();
    let g = send(
        &app,
        "GET",
        "/api/abm/linkedin/callback?code=c1&state=x",
        "",
        vec![],
        None,
    )
    .await;
    assert_eq!(
        (g.status, back(&g)),
        (StatusCode::SEE_OTHER, "expired".to_owned())
    );
    assert_eq!(
        set_cookie(&g),
        "abm_li_oauth=; Path=/api/abm/linkedin; Max-Age=0"
    );
    assert!(location(&g).contains("/agent?settings=setup&lads="));
    let g = send(
        &app,
        "GET",
        "/api/abm/linkedin/callback?code=c1&state=wrong",
        "",
        vec![],
        Some(&cookie),
    )
    .await;
    assert_eq!(back(&g), "expired");
    let g = send(
        &app,
        "GET",
        &format!("/api/abm/linkedin/callback?error=user_cancelled&state={state}"),
        "",
        vec![],
        Some(&cookie),
    )
    .await;
    assert_eq!(back(&g), "denied");
    let g = send(
        &app,
        "GET",
        &format!("/api/abm/linkedin/callback?code=c1&state={state}"),
        "",
        vec![],
        Some(&cookie),
    )
    .await;
    assert_eq!(
        back(&g),
        "connected",
        "the one ad account it can write to is picked"
    );
    let (st, acct, org, sealed): (String, Option<String>, Option<String>, Option<String>) =
        sqlx::query_as(
            "select status, ad_account_id, org_urn, sealed from abm_linkedin where company_id = $1",
        )
        .bind(&co)
        .fetch_one(&db)
        .await
        .expect("row");
    assert_eq!(
        (st.as_str(), acct.as_deref(), org.as_deref()),
        ("active", Some("5001"), Some("urn:li:organization:777"))
    );
    assert!(
        !sealed.unwrap_or_default().contains("at_secret_1"),
        "tokens are sealed"
    );
    let token_call = fake
        .received_requests()
        .await
        .unwrap_or_default()
        .into_iter()
        .find(|r| r.url.path() == "/accessToken")
        .expect("token call");
    let form = String::from_utf8_lossy(&token_call.body).into_owned();
    assert!(
        form.contains("grant_type=authorization_code")
            && form.contains("code=c1")
            && form.contains("client_id=cid_1"),
        "{form}"
    );

    let (s, b) = call(&app, "GET", "/api/abm/linkedin?accounts=1", Value::Null).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(b["connected"], true);
    assert!(
        !b.to_string().contains("at_secret_1") && !b.to_string().contains("rt_secret_1"),
        "never a token: {b}"
    );
    assert_eq!(b["accounts"][0]["id"], "5001", "{b}");
    assert_eq!(b["accounts"][0]["canWrite"], true);

    let (s, b) = call(
        &app,
        "GET",
        "/api/abm/linkedin/typeahead?facet=titles&q=CFO",
        Value::Null,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        b["items"][1],
        json!({ "urn": "urn:li:title:1", "name": "CFO" })
    );
    let (s, b) = call(
        &app,
        "GET",
        "/api/abm/linkedin/typeahead?facet=nope&q=CFO",
        Value::Null,
    )
    .await;
    assert_eq!(
        (s, b["error"].clone()),
        (
            StatusCode::BAD_REQUEST,
            json!("Pick companies, titles or locations")
        )
    );

    // ---- Tier campaigns ------------------------------------------------------------------------------------------
    sqlx::query("insert into abm_accounts (id, company_id, domain, name, tier, score, li_org_urn, li_status) values ('ac1', $1, 'acme.com', 'Acme Corp', 1, 50, 'urn:li:organization:9001', 'found')")
        .bind(&co)
        .execute(&db)
        .await
        .expect("account");
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/linkedin/campaigns",
        json!({ "tier": 1, "name": "Tier 1 · LinkedIn" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let id = b["campaign"]["id"].as_str().expect("id").to_owned();
    assert_eq!(b["campaign"]["accountIds"], json!(["ac1"]));
    assert_eq!(b["checks"][1]["text"], "1 of 1 companies found on LinkedIn");
    let (s, b) = call(
        &app,
        "POST",
        &format!("/api/abm/linkedin/campaigns/{id}"),
        json!({ "do": "push" }),
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        b["error"].as_str().unwrap_or("").starts_with("Fix first: "),
        "{b}"
    );
    let (s, b) = call(
        &app,
        "POST",
        &format!("/api/abm/linkedin/campaigns/{id}"),
        json!({ "do": "save", "titles": [{ "urn": "urn:li:title:1", "name": "CFO" }], "locations": [{ "urn": "urn:li:geo:103644278", "name": "United States" }],
                "daily": 25, "total": 500, "notPolitical": true, "creative": { "kind": "tla", "post": "https://www.linkedin.com/embed/feed/update/urn:li:share:7000000001", "author": "Maya" } }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");
    assert_eq!(
        b["campaign"]["creative"],
        json!({ "kind": "tla", "postUrn": "urn:li:share:7000000001", "author": "Maya" })
    );
    assert_eq!(
        (
            b["campaign"]["daily"].clone(),
            b["campaign"]["total"].clone()
        ),
        (json!(25), json!(500))
    );
    let (s, b) = call(
        &app,
        "POST",
        &format!("/api/abm/linkedin/campaigns/{id}"),
        json!({ "do": "save", "daily": 3 }),
    )
    .await;
    assert_eq!(
        (s, b["error"].clone()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("At least $10 a day · LinkedIn's minimum")
        )
    );
    let (s, b) = call(
        &app,
        "POST",
        &format!("/api/abm/linkedin/campaigns/{id}"),
        json!({ "do": "audience" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");
    assert_eq!(
        (b["total"].clone(), b["onHold"].clone()),
        (json!(5200), json!(false))
    );
    let (s, b) = call(
        &app,
        "POST",
        &format!("/api/abm/linkedin/campaigns/{id}/launch"),
        Value::Null,
    )
    .await;
    assert_eq!(
        (s, b["error"].clone()),
        (StatusCode::CONFLICT, json!("Create it on LinkedIn first"))
    );
    let (s, b) = call(
        &app,
        "POST",
        &format!("/api/abm/linkedin/campaigns/{id}"),
        json!({ "do": "push" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");
    assert_eq!(
        (
            b["campaign"]["status"].clone(),
            b["campaign"]["onLinkedIn"].clone(),
            b["campaign"]["tlaState"].clone()
        ),
        (json!("pushed"), json!(true), json!("ok"))
    );
    let made = fake.received_requests().await.unwrap_or_default();
    let camp = made
        .iter()
        .find(|r| r.url.path() == "/adAccounts/5001/adCampaigns" && r.method.as_str() == "POST")
        .expect("campaign made");
    let body: Value = serde_json::from_slice(&camp.body).expect("json");
    assert_eq!(body["status"], "DRAFT", "made as a draft, never live");
    assert_eq!(body["campaignGroup"], "urn:li:sponsoredCampaignGroup:11");
    assert_eq!(
        body["targetingCriteria"]["include"]["and"][0]["or"]["urn:li:adTargetingFacet:employers"],
        json!(["urn:li:organization:9001"])
    );
    let before = fake.received_requests().await.unwrap_or_default().len();
    let (s, b) = call(
        &app,
        "POST",
        &format!("/api/abm/linkedin/campaigns/{id}/launch"),
        Value::Null,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");
    assert_eq!(b["campaign"]["status"], "active");
    assert_eq!(b["campaign"]["approvedBy"], "owner@localhost");
    // Launch sets the group, campaign and creative ACTIVE (PARTIAL_UPDATE), once; then pause, resume, budget.
    let sets = |rs: &[wiremock::Request]| -> Vec<(String, Value)> {
        rs.iter()
            .filter(|r| {
                r.headers
                    .get("X-RestLi-Method")
                    .is_some_and(|v| v == "PARTIAL_UPDATE")
            })
            .map(|r| {
                let b: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
                let set = &b["patch"]["$set"];
                let st = if set["status"].is_null() {
                    set["intendedStatus"].clone()
                } else {
                    set["status"].clone()
                };
                (
                    r.url.path().split('/').nth(3).unwrap_or("").to_owned(),
                    if st.is_null() { set.clone() } else { st },
                )
            })
            .collect()
    };
    let rs = fake.received_requests().await.unwrap_or_default();
    assert_eq!(
        sets(&rs[before..]),
        [
            ("adCampaignGroups".to_owned(), json!("ACTIVE")),
            ("adCampaigns".into(), json!("ACTIVE")),
            ("creatives".into(), json!("ACTIVE"))
        ]
    );
    let (s, b) = call(
        &app,
        "POST",
        &format!("/api/abm/linkedin/campaigns/{id}/launch"),
        Value::Null,
    )
    .await;
    assert_eq!(
        (s, b["already"].clone()),
        (StatusCode::OK, json!(true)),
        "{b}"
    );
    let n = fake.received_requests().await.unwrap_or_default().len();
    let (_, b) = call(
        &app,
        "POST",
        &format!("/api/abm/linkedin/campaigns/{id}"),
        json!({ "do": "pause" }),
    )
    .await;
    assert_eq!(b["campaign"]["status"], "paused", "{b}");
    let (_, b) = call(
        &app,
        "POST",
        &format!("/api/abm/linkedin/campaigns/{id}"),
        json!({ "do": "resume" }),
    )
    .await;
    assert_eq!(b["campaign"]["status"], "active", "{b}");
    let (s, _) = call(
        &app,
        "POST",
        &format!("/api/abm/linkedin/campaigns/{id}"),
        json!({ "do": "budget", "daily": 9, "total": 100 }),
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let (s, b) = call(
        &app,
        "POST",
        &format!("/api/abm/linkedin/campaigns/{id}"),
        json!({ "do": "budget", "daily": 30, "total": 900 }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let rs = fake.received_requests().await.unwrap_or_default();
    let after = sets(&rs[n..]);
    assert_eq!(
        after.len(),
        3,
        "pause, resume and budget each go to LinkedIn: {after:?}"
    );
    assert_eq!(
        after[2].1["dailyBudget"],
        json!({ "amount": "30", "currencyCode": "USD" })
    );
    let (s, b) = call(
        &app,
        "POST",
        &format!("/api/abm/linkedin/campaigns/{id}"),
        json!({ "do": "save", "titles": [] }),
    )
    .await;
    assert_eq!(s, StatusCode::CONFLICT);
    assert!(
        b["error"].as_str().is_some_and(|e| e.contains("live")),
        "{b}"
    );

    // Thought Leader Ad: the member's post waits for LinkedIn approval; launch refused until it's approved.
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/linkedin/campaigns",
        json!({ "tier": 1, "name": "Founder post" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let tid = b["campaign"]["id"].as_str().expect("id").to_owned();
    let (s, b) = call(&app, "POST", &format!("/api/abm/linkedin/campaigns/{tid}"),
        json!({ "do": "save", "creative": { "kind": "tla", "post": "https://www.linkedin.com/posts/maya_contracts-activity-7123456789012345678-abcd" } })).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        b["error"]
            .as_str()
            .is_some_and(|e| e.contains("Embed this post")),
        "{b}"
    );
    let (s, b) = call(&app, "POST", &format!("/api/abm/linkedin/campaigns/{tid}"),
        json!({ "do": "save", "titles": [{ "urn": "urn:li:title:1", "name": "CFO" }], "locations": [{ "urn": "urn:li:geo:103644278", "name": "United States" }],
                "daily": 25, "total": 500, "notPolitical": true,
                "creative": { "kind": "tla", "author": "Maya (founder)", "post": "<iframe src=\"https://www.linkedin.com/embed/feed/update/urn:li:ugcPost:7123456789012345678\" />" } })).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let (s, _) = call(
        &app,
        "POST",
        &format!("/api/abm/linkedin/campaigns/{tid}"),
        json!({ "do": "audience" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    // LinkedIn refuses to sponsor the member's post until the member approves it.
    let approved = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let ok = approved.clone();
    Mock::given(method("POST"))
        .and(path("/adAccounts/5001/creatives"))
        .and(wiremock::matchers::body_string_contains("urn:li:ugcPost:"))
        .respond_with(move |_: &wiremock::Request| {
            if ok.load(std::sync::atomic::Ordering::SeqCst) {
                ResponseTemplate::new(201).insert_header("x-restli-id", "urn:li:sponsoredCreative:33")
            } else {
                ResponseTemplate::new(403).set_body_json(json!({ "status": 403, "message": "Not enough permissions to sponsor this post" }))
            }
        })
        .with_priority(1)
        .mount(&fake)
        .await;
    let (s, b) = call(
        &app,
        "POST",
        &format!("/api/abm/linkedin/campaigns/{tid}"),
        json!({ "do": "push" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");
    assert_eq!(
        (
            b["campaign"]["tlaState"].clone(),
            b["campaign"]["objective"].clone(),
            b["campaign"]["creativeOnLinkedIn"].clone()
        ),
        (json!("needs_approval"), json!("ENGAGEMENT"), json!(false))
    );
    let (s, b) = call(
        &app,
        "POST",
        &format!("/api/abm/linkedin/campaigns/{tid}/launch"),
        Value::Null,
    )
    .await;
    assert_eq!(s, StatusCode::CONFLICT);
    assert!(
        b["error"]
            .as_str()
            .is_some_and(|e| e.starts_with("Needs LinkedIn approval")),
        "{b}"
    );
    approved.store(true, std::sync::atomic::Ordering::SeqCst);
    let (s, b) = call(
        &app,
        "POST",
        &format!("/api/abm/linkedin/campaigns/{tid}"),
        json!({ "do": "recheck" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");
    assert_eq!(
        (
            b["campaign"]["tlaState"].clone(),
            b["campaign"]["creativeOnLinkedIn"].clone()
        ),
        (json!("ok"), json!(true))
    );
    let rs = fake.received_requests().await.unwrap_or_default();
    let last = rs
        .iter()
        .rev()
        .find(|r| r.url.path() == "/adAccounts/5001/creatives" && r.method.as_str() == "POST")
        .expect("creative");
    let body: Value = serde_json::from_slice(&last.body).expect("json");
    assert_eq!(
        body["content"]["reference"],
        "urn:li:ugcPost:7123456789012345678"
    );
    let (s, b) = call(
        &app,
        "GET",
        &format!("/api/abm/linkedin/campaigns/{id}"),
        Value::Null,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        b["note"],
        "Companies with fewer than 3 events don't show · data is 12–24 h late"
    );
    let (s, b) = call(
        &app,
        "POST",
        &format!("/api/abm/linkedin/campaigns/{id}"),
        json!({ "do": "nope" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (StatusCode::BAD_REQUEST, json!({ "error": "Bad request" }))
    );
    let g = send(
        &app,
        "POST",
        "/api/abm/linkedin/reach",
        "application/json",
        b"{not json".to_vec(),
        None,
    )
    .await;
    assert_eq!(
        (g.status, g.json),
        (StatusCode::BAD_REQUEST, json!({ "error": "Bad request" }))
    );
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/linkedin/reach",
        json!({ "accountIds": [] }),
    )
    .await;
    assert_eq!(
        (s, b),
        (StatusCode::BAD_REQUEST, json!({ "error": "Pick accounts" }))
    );
    let (s, b) = call(&app, "GET", "/api/abm/linkedin/accounts", Value::Null).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(b["accounts"].as_array().map(Vec::len), Some(1), "{b}");

    // ---- Ads per account, and the daily results sync (ad signals) --------------------------------------------------
    let (s, b) = call(&app, "GET", "/api/abm/linkedin/account/ac1", Value::Null).await;
    assert_eq!(s, StatusCode::OK, "{b}");
    assert_eq!(
        (
            b["reach"]["reach"].clone(),
            b["reach"]["source"].clone(),
            b["reach"]["mode"].clone()
        ),
        (json!(5200), json!("linkedin"), json!("one"))
    );
    assert_eq!(b["matched"]["available"], false);
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/linkedin/account/ac1",
        json!({ "do": "committee" }),
    )
    .await;
    assert_eq!(
        (s, b["code"].clone()),
        (StatusCode::CONFLICT, json!("matched_audiences"))
    );
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/linkedin/account/ac1",
        json!({ "do": "one" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");
    assert_eq!(b["campaign"]["name"], "1:1 · Acme Corp");
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/linkedin/account/nope",
        json!({ "do": "cluster" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::NOT_FOUND,
            json!({ "error": "That account isn't in ABM" })
        )
    );
    Mock::given(method("GET"))
        .and(path("/adAnalytics"))
        .respond_with(|req: &wiremock::Request| {
            let pivot = req.url.query_pairs().find(|(k, _)| k == "pivot").map(|(_, v)| v.into_owned()).unwrap_or_default();
            let els = if pivot == "MEMBER_COMPANY" {
                json!([{ "pivotValues": ["urn:li:organization:9001"], "impressions": 400, "clicks": 9, "landingPageClicks": 4, "reactions": 2, "comments": 0, "shares": 1, "costInLocalCurrency": "20.1" }])
            } else {
                json!([{ "impressions": 1200, "clicks": 30, "costInLocalCurrency": "84.5" }])
            };
            ResponseTemplate::new(200).set_body_json(json!({ "elements": els }))
        })
        .mount(&fake)
        .await;
    let (s, b) = call(&app, "POST", "/api/abm/linkedin/sync", Value::Null).await;
    assert_eq!(
        (s, b),
        (
            StatusCode::OK,
            json!({ "result": { "campaigns": 1, "companies": 1, "signals": 3 } })
        )
    );
    let (s, b) = call(&app, "POST", "/api/abm/linkedin/sync", Value::Null).await;
    assert_eq!(
        (s, b["result"]["signals"].clone()),
        (StatusCode::OK, json!(0)),
        "nothing grew: no new signals"
    );
    let kinds: Vec<String> = sqlx::query_scalar(
        "select kind from abm_signals where company_id = $1 and account_id = 'ac1' order by kind",
    )
    .bind(&co)
    .fetch_all(&db)
    .await
    .expect("signals");
    assert_eq!(kinds, ["ad_click", "ad_engaged", "ad_impression"]);
    let plays: i64 = sqlx::query_scalar(
        "select count(*) from pipeline.job_queue where task = 'abm_plays' and key = $1",
    )
    .bind(format!("abm_plays:{co}"))
    .fetch_one(&db)
    .await
    .expect("jobs");
    assert_eq!(plays, 1, "new signals let the plays look");
    let spend: f64 = sqlx::query_scalar("select spend::float8 from abm_li_campaigns where id = $1")
        .bind(&id)
        .fetch_one(&db)
        .await
        .expect("spend");
    assert_eq!(spend, 84.5);

    // ---- The ABM document ----------------------------------------------------------------------------------------
    let (s, b) = call(&app, "GET", "/api/abm/flow", Value::Null).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        (
            b["version"].clone(),
            b["doc"]["v"].clone(),
            b["doc"]["plan"]["lead"].clone()
        ),
        (json!(0), json!(1), json!("Owner"))
    );
    let mut doc = b["doc"].clone();
    doc["setup"]["done"] = json!(true);
    doc["accounts"] = json!([{ "id": "a1", "name": "Acme Corp", "domain": "acme.com", "stage": "target", "industry": "Software", "employees": 400, "notes": [], "checks": [], "findings": [] }]);
    doc["campaigns"] = json!([{
        "id": "c1", "name": "Acme renewal", "stage": "target", "daily": 50, "status": "waiting", "impressions": 0, "clicks": 0, "spend": 0,
        "li": { "objective": "visits", "format": "thought", "ad": { "post": "urn:li:ugcPost:7123456789", "author": "Maya" },
                "audience": { "titles": ["CFO"], "functions": ["Finance"], "seniority": ["VP"], "locations": ["United States"], "language": "English" },
                "budget": { "kind": "daily", "daily": 50, "start": "2027-01-05" }, "bid": { "kind": "max" }, "notPolitical": true },
    }]);
    doc["mail"] = json!([{ "id": "m1", "via": "lob", "kind": "postcard", "status": "approved", "playId": "warm", "accountId": "a1", "stepKey": "mail",
        "to": { "name": "Jo Park", "company": "Acme Corp" }, "address": { "line1": "1 Main St", "city": "Austin", "state": "TX", "zip": "78701" }, "message": "Hello" }]);
    let (s, b) = call(
        &app,
        "PUT",
        "/api/abm/flow",
        json!({ "doc": doc, "version": 0 }),
    )
    .await;
    assert_eq!(
        (s, b.clone()),
        (StatusCode::OK, json!({ "version": 1 })),
        "{b}"
    );
    let kicked: i64 = sqlx::query_scalar(
        "select count(*) from pipeline.job_queue where task = 'abm_flow_sync' and key = $1",
    )
    .bind(format!("abm_flow_sync:{co}"))
    .fetch_one(&db)
    .await
    .expect("jobs");
    assert_eq!(kicked, 1, "a save queues one run");
    let (s, b) = call(
        &app,
        "PUT",
        "/api/abm/flow",
        json!({ "doc": doc, "version": 0 }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::CONFLICT,
            json!({ "error": "Changed somewhere else · reloaded", "code": "conflict" })
        )
    );
    let (s, b) = call(
        &app,
        "PUT",
        "/api/abm/flow",
        json!({ "doc": { "v": 2 }, "version": 1 }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "That isn't an ABM document" })
        )
    );
    let mut changed = doc.clone();
    if let Some(p) = changed["plays"].as_array_mut() {
        p.pop();
    }
    let (s, b) = call(
        &app,
        "PUT",
        "/api/abm/flow",
        json!({ "doc": changed, "version": 1 }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::FORBIDDEN,
            json!({ "error": "Plays are built by your GTM Engineers team · Ask for a play", "code": "not_builder" })
        ),
        "removing a play needs an owner or admin"
    );
    let big = format!(
        "{{\"doc\":{{\"v\":1}},\"pad\":\"{}\"}}",
        "x".repeat(4_000_100)
    );
    let g = send(
        &app,
        "PUT",
        "/api/abm/flow",
        "application/json",
        big.into_bytes(),
        None,
    )
    .await;
    assert_eq!(
        (g.status, g.json),
        (
            StatusCode::PAYLOAD_TOO_LARGE,
            json!({ "error": "Too large" })
        )
    );

    // ---- A flow campaign on LinkedIn: draft (nothing runs), then start ------------------------------------------------
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/flow/campaigns/c1/linkedin",
        json!({ "action": "draft" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let l = &b["linkedin"];
    assert_eq!(
        (
            l["state"].clone(),
            l["groupUrn"].clone(),
            l["campaignUrn"].clone(),
            l["creativeUrn"].clone(),
            l["tla"].clone(),
            l["audience"].clone(),
            l["companies"].clone()
        ),
        (
            json!("draft"),
            json!("urn:li:sponsoredCampaignGroup:11"),
            json!("urn:li:sponsoredCampaign:22"),
            json!("urn:li:sponsoredCreative:33"),
            json!("ok"),
            json!(5200),
            json!(["Acme Corp"])
        ),
        "{b}"
    );
    let reqs = fake.received_requests().await.unwrap_or_default();
    let flow_camp: Value = reqs
        .iter()
        .rfind(|r| r.url.path() == "/adAccounts/5001/adCampaigns" && r.method.as_str() == "POST")
        .map(|r| serde_json::from_slice(&r.body).expect("json"))
        .expect("flow campaign");
    assert_eq!(flow_camp["objectiveType"], "WEBSITE_VISIT");
    assert_eq!(
        flow_camp["dailyBudget"],
        json!({ "amount": "50", "currencyCode": "USD" })
    );
    assert_eq!(flow_camp["status"], "DRAFT");
    let and = flow_camp["targetingCriteria"]["include"]["and"].to_string();
    assert!(
        and.contains("urn:li:function:11")
            && and.contains("urn:li:seniority:7")
            && and.contains("urn:li:title:1")
            && and.contains("urn:li:locale:en_US"),
        "{and}"
    );
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/flow/campaigns/c1/linkedin",
        json!({ "action": "start" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");
    assert_eq!(b["linkedin"]["state"], "active");
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/flow/campaigns/c1/linkedin",
        json!({ "action": "fly" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Pick draft, start, pause, resume or companies" })
        )
    );
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/flow/campaigns/nope/linkedin",
        json!({ "action": "draft" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (StatusCode::NOT_FOUND, json!({ "error": "Not found" }))
    );

    // ---- Picture upload ------------------------------------------------------------------------------------------
    let png = [
        &[0x89u8, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a][..],
        &[0u8; 32][..],
    ]
    .concat();
    let g = send(&app, "POST", "/api/abm/flow/upload", "image/png", png, None).await;
    assert_eq!(g.status, StatusCode::OK, "{}", g.json);
    let url = g.json["url"].as_str().unwrap_or("").to_owned();
    assert!(
        url.starts_with("/api/ads/file?k=ads%2F") && url.ends_with(".png"),
        "{url}"
    );
    let g = send(
        &app,
        "POST",
        "/api/abm/flow/upload",
        "image/png",
        vec![],
        None,
    )
    .await;
    assert_eq!(
        (g.status, g.json),
        (StatusCode::BAD_REQUEST, json!({ "error": "No picture" }))
    );
    let g = send(
        &app,
        "POST",
        "/api/abm/flow/upload",
        "text/plain",
        b"hello".to_vec(),
        None,
    )
    .await;
    assert_eq!(
        (g.status, g.json),
        (
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            json!({ "error": "Use a PNG or JPG" })
        )
    );

    // ---- Mail tools, the worker sending approved mail, and delivery webhooks -------------------------------------------
    Mock::given(method("GET"))
        .and(path("/lob/v1/addresses"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": [] })))
        .mount(&fake)
        .await;
    Mock::given(method("POST"))
        .and(path("/lob/v1/postcards"))
        .and(wiremock::matchers::header_exists("idempotency-key"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "id": "psc_1", "expected_delivery_date": "2027-01-12" })),
        )
        .mount(&fake)
        .await;
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/mail",
        json!({ "app": "fax", "api_key": "x" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Pick a mail tool" })
        )
    );
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/mail",
        json!({ "app": "lob", "api_key": "test_pub_1" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "That's Lob's publishable key; use the secret key (test_… or live_…)" })
        )
    );
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/mail",
        json!({ "app": "lob", "api_key": "test_sk_1" }),
    )
    .await;
    assert_eq!((s, b), (StatusCode::OK, json!({ "mode": "test" })));
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/mail",
        json!({ "app": "thanks", "webhook_secret": "abcdefghij" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (StatusCode::OK, json!({ "signed": true })),
        "Thanks.io signs its webhooks too"
    );

    let worker = gtm_areas::abm_flow::sync::Sync {
        li: &li_for_worker,
        mail: &mail_for_worker,
        store: &files,
        composio: "http://127.0.0.1:9",
        outside: &gtm_areas::abm_flow::outside::Live::from_env(db.clone()),
        signals: &gtm_areas::abm_flow::signals::LiveIo::from_env(db.clone()),
        blocks: &gtm_areas::abm_flow::blocks::LiveBlocks::from_env(db.clone()),
    };
    worker.sync_company(&co).await.expect("flow run");
    let (stored, _) = gtm_areas::abm_flow::store::load(&db, &co)
        .await
        .expect("load");
    assert_eq!(stored["mail"][0]["status"], "sent", "{}", stored["mail"]);
    assert_eq!(stored["mail"][0]["ref"], "psc_1");
    assert_eq!(stored["mail"][0]["test"], true);
    assert_eq!(
        stored["plays"][0]["cells"]["a1"]["mail"],
        json!({ "state": "ok", "v": "Sent", "s": "Arrives 2027-01-12 · test" })
    );
    assert_eq!(
        stored["accounts"][0]["notes"][0]["text"],
        "Postcard sent to Jo Park · Lob (test, nothing mailed)"
    );
    assert_eq!(stored["setup"]["connected"]["linkedin"], true);
    assert_eq!(
        (
            stored["campaigns"][0]["impressions"].clone(),
            stored["campaigns"][0]["spend"].clone()
        ),
        (json!(1200), json!(84.5)),
        "flow results synced"
    );
    assert!(stored["plays"][0]["liveAt"].is_null() || stored["plays"][0]["liveAt"].is_string());

    let (s, b) = call(&app, "GET", "/api/abm/mail?hooks=1", Value::Null).await;
    assert_eq!(s, StatusCode::OK);
    let hook = b["hooks"]["lob"].as_str().unwrap_or("").to_owned();
    assert!(
        hook.starts_with("https://app.example.com/api/abm/hooks/mail/lob/"),
        "{b}"
    );
    let hook_path = hook
        .trim_start_matches("https://app.example.com")
        .to_owned();
    let delivered = json!({ "event_type": { "id": "postcard.delivered" }, "body": { "id": "psc_1", "metadata": { "abm_mail": "m1" } }, "date_created": "2027-01-11T15:00:00.000Z" });
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/hooks/mail/lob/not-a-real-token-at-all",
        delivered.clone(),
    )
    .await;
    assert_eq!(
        (s, b),
        (StatusCode::NOT_FOUND, json!({ "error": "Unknown webhook" }))
    );
    // No signing secret saved: refused, never read unsigned (security hole 9).
    let (s, b) = call(&app, "POST", &hook_path, delivered.clone()).await;
    assert_eq!(
        (s, b),
        (
            StatusCode::UNAUTHORIZED,
            json!({ "error": "Save Lob's signing secret in Settings › Connections to read its events" })
        )
    );
    let (s, _) = call(
        &app,
        "POST",
        "/api/abm/mail",
        json!({ "app": "lob", "webhook_secret": "lob_sign_secret" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let (s, b) = call(&app, "POST", &hook_path, delivered.clone()).await;
    assert_eq!(
        (s, b),
        (
            StatusCode::UNAUTHORIZED,
            json!({ "error": "Bad signature" })
        )
    );
    // Signed with the saved secret: read once, never twice. Through the whole server (the Host/Origin guard too):
    // the tool calls from outside, on another address, with no Origin.
    let signed = |raw: String| {
        let ts = chrono::Utc::now().timestamp().to_string();
        let sig = {
            use hmac::Mac;
            let mut m =
                <hmac::Hmac<sha2::Sha256> as Mac>::new_from_slice(b"lob_sign_secret").expect("key");
            m.update(format!("{ts}.{raw}").as_bytes());
            m.finalize()
                .into_bytes()
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        };
        Request::builder()
            .method("POST")
            .uri(&hook_path)
            .header("host", "hooks-relay.example.net")
            .header("content-type", "application/json")
            .header("lob-signature", sig)
            .header("lob-signature-timestamp", ts)
            .body(Body::from(raw))
            .expect("req")
    };
    let guarded = crate::guard::Guard::new("https://app.example.com", "").layer(app.clone());
    for want in [1, 0] {
        let res = guarded
            .clone()
            .oneshot(signed(delivered.to_string()))
            .await
            .expect("res");
        assert_eq!(res.status(), StatusCode::OK);
        let b: Value = serde_json::from_slice(
            &axum::body::to_bytes(res.into_body(), 1 << 20)
                .await
                .expect("body"),
        )
        .expect("json");
        assert_eq!(b, json!({ "received": true, "updated": want }));
    }
    let (stored, _) = gtm_areas::abm_flow::store::load(&db, &co)
        .await
        .expect("load");
    assert_eq!(stored["mail"][0]["delivery"], "delivered");
    assert_eq!(
        stored["plays"][0]["cells"]["a1"]["mail"]["s"],
        "Delivered Jan 11"
    );
    let raw =
        json!({ "event_type": { "id": "postcard.returned_to_sender" }, "body": { "id": "psc_1" } })
            .to_string();
    let res = app.clone().oneshot(signed(raw)).await.expect("res");
    assert_eq!(res.status(), StatusCode::OK);

    // ---- Mailboxes and sending tools -----------------------------------------------------------------------------
    let (s, b) = call(&app, "GET", "/api/abm/mailbox", Value::Null).await;
    assert_eq!(
        (s, b),
        (
            StatusCode::OK,
            json!({ "mailboxes": [], "me": "owner@localhost", "ready": true, "replies": "manual" })
        )
    );
    let (s, b) = call(&app, "POST", "/api/abm/mailbox", json!({})).await;
    assert_eq!(
        (s, b),
        (
            StatusCode::CONFLICT,
            json!({ "error": "Mailboxes aren't set up on this server" })
        )
    );
    let (s, b) = call(&app, "GET", "/api/abm/email-campaigns", Value::Null).await;
    assert_eq!((s, b), (StatusCode::OK, json!({ "tools": [] })));

    // ---- Own mailbox through Composio ------------------------------------------------------------
    let cx = MockServer::start().await;
    gtm_areas::abm_flow::mailbox::use_base(&cx.uri());
    gtm_connections::keys::save(&db, &co, "ck_test")
        .await
        .expect("key");
    Mock::given(method("GET"))
        .and(path("/api/v3.1/auth_configs"))
        .and(query_param("toolkit_slug", "gmail"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [{ "id": "ac_gmail", "is_composio_managed": true, "status": "ENABLED", "toolkit": { "slug": "gmail" } }] })))
        .mount(&cx)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v3/connected_accounts/link"))
        .and(header("x-api-key", "ck_test"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "redirect_url": "https://connect.test/go", "connected_account_id": "ca_owner" })))
        .mount(&cx)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/v3/connected_accounts/ca_owner"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "id": "ca_owner", "status": "ACTIVE", "user_id": co })),
        )
        .mount(&cx)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v3/tools/execute/proxy"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "status": 200, "data": { "id": "m1", "threadId": "t1" } })),
        )
        .mount(&cx)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/api/v3/connected_accounts/ca_owner"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "success": true })))
        .mount(&cx)
        .await;
    let (s, b) = call(&app, "GET", "/api/abm/mailbox", Value::Null).await;
    assert_eq!((s, b["ready"].clone()), (StatusCode::OK, json!(true)));
    let (s, b) = call(&app, "POST", "/api/abm/mailbox", json!({ "box": "yahoo" })).await;
    // Anything but Outlook connects Gmail, as the app does; the account isn't active until the person signs in.
    assert_eq!(
        (s, b),
        (StatusCode::OK, json!({ "url": "https://connect.test/go" }))
    );
    let mb = gtm_areas::abm_flow::mailbox::send_from(
        &db,
        &co,
        "owner@localhost",
        "jo@acme.com",
        "Hi",
        "Hello",
    )
    .await
    .expect_err("not connected");
    assert!(mb.to_string().contains("Outlook or Gmail first"), "{mb}");
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/mailbox",
        json!({ "provider": "gmail" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (StatusCode::OK, json!({ "url": "https://connect.test/go" }))
    );
    // Back from the sign-in: the callback reads the account again.
    gtm_areas::abm_flow::mailbox::refresh_mailbox(&db, &co, "owner@localhost")
        .await
        .expect("refresh");
    let (s, b) = call(&app, "GET", "/api/abm/mailbox", Value::Null).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        (
            b["mailboxes"][0]["provider"].clone(),
            b["mailboxes"][0]["status"].clone()
        ),
        (json!("gmail"), json!("active")),
        "{b}"
    );
    let sent = gtm_areas::abm_flow::mailbox::send_from(
        &db,
        &co,
        "Owner@Localhost",
        "jo@acme.com",
        "Quick idea",
        "Hello Jo",
    )
    .await
    .expect("sent");
    assert_eq!(
        sent,
        json!({ "id": "m1", "threadId": "t1", "via": "gmail" })
    );
    let reqs = cx.received_requests().await.expect("requests");
    let proxied: Value = reqs
        .iter()
        .find(|r| r.url.path() == "/api/v3/tools/execute/proxy")
        .map(|r| serde_json::from_slice(&r.body).expect("json"))
        .expect("proxied");
    assert_eq!(
        (
            &proxied["endpoint"],
            &proxied["connected_account_id"],
            &proxied["user_id"],
            &proxied["method"]
        ),
        (
            &json!("https://gmail.googleapis.com/gmail/v1/users/me/messages/send"),
            &json!("ca_owner"),
            &json!(co),
            &json!("POST")
        )
    );
    assert!(
        proxied["body"]["raw"]
            .as_str()
            .is_some_and(|r| !r.is_empty())
    );
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/mailbox",
        json!({ "disconnect": true }),
    )
    .await;
    assert_eq!((s, b), (StatusCode::OK, json!({ "mailboxes": [] })));
    assert!(
        cx.received_requests()
            .await
            .expect("requests")
            .iter()
            .any(|r| r.method.as_str() == "DELETE")
    );

    // ---- Disconnect ----------------------------------------------------------------------------------------------
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/linkedin",
        json!({ "disconnect": true }),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(b["connected"], false, "{b}");
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/flow/campaigns/c1/linkedin",
        json!({ "action": "pause" }),
    )
    .await;
    assert_eq!(
        (s, b),
        (
            StatusCode::CONFLICT,
            json!({ "error": "Connect LinkedIn Ads first · Setup", "code": "not_connected" })
        )
    );
}

/// #8: LinkedIn made the campaign and its answer was lost: Create on LinkedIn again doesn't make another. Uses
/// only what the app had before the fix, so it runs on the old code too, where it fails.
#[tokio::test]
async fn f08_a_linkedin_campaign_is_made_once() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("workspace");
    let fake = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/adAccounts/5001/adCampaigns"))
        .respond_with(ResponseTemplate::new(503).set_body_json(json!({ "message": "timed out" })))
        .with_priority(1)
        .mount(&fake)
        .await;
    fake_linkedin(&fake).await;
    let mut api = crate::api::Api::from_env(db.clone());
    api.app_url = "https://app.example.com".into();
    let li = &mut api.abm_li;
    li.rest = fake.uri();
    li.oauth = fake.uri();
    li.version = "202610".into();
    li.client_id = Some("cid_1".into());
    li.client_secret = Some("csecret_1".into());
    li.redirect = "https://app.example.com/api/abm/linkedin/callback".into();
    li.app_url = "https://app.example.com".into();
    li.providers = None;
    li.readonly = vec![];
    li.standard = false;
    li.key = gtm_auth::sealed::Keys::fixed(gtm_auth::sealed::Purpose::Abm, [7u8; 32]);
    let app = crate::api::routes(api, true);
    let g = send(&app, "GET", "/api/abm/linkedin/start", "", vec![], None).await;
    let state = url::Url::parse(&location(&g))
        .expect("url")
        .query_pairs()
        .find(|(k, _)| k == "state")
        .map(|(_, v)| v.into_owned())
        .expect("state");
    let cookie = set_cookie(&g).split(';').next().unwrap_or("").to_owned();
    send(
        &app,
        "GET",
        &format!("/api/abm/linkedin/callback?code=c1&state={state}"),
        "",
        vec![],
        Some(&cookie),
    )
    .await;
    sqlx::query("insert into abm_accounts (id, company_id, domain, name, tier, score, li_org_urn, li_status) values ('ac1', $1, 'acme.com', 'Acme Corp', 1, 50, 'urn:li:organization:9001', 'found')")
        .bind(&co)
        .execute(&db)
        .await
        .expect("account");
    let (s, b) = call(
        &app,
        "POST",
        "/api/abm/linkedin/campaigns",
        json!({ "tier": 1, "name": "Tier 1" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{b}");
    let uri = format!(
        "/api/abm/linkedin/campaigns/{}",
        b["campaign"]["id"].as_str().expect("id")
    );
    for b in [
        json!({ "do": "save", "titles": [{ "urn": "urn:li:title:1", "name": "CFO" }], "locations": [{ "urn": "urn:li:geo:103644278", "name": "United States" }],
                "daily": 25, "total": 500, "notPolitical": true, "creative": { "kind": "tla", "post": "https://www.linkedin.com/embed/feed/update/urn:li:share:7000000001", "author": "Maya" } }),
        json!({ "do": "audience" }),
    ] {
        let (s, b) = call(&app, "POST", &uri, b).await;
        assert_eq!(s, StatusCode::OK, "{b}");
    }
    let made = || async {
        fake.received_requests()
            .await
            .unwrap_or_default()
            .iter()
            .filter(|r| {
                r.method.as_str() == "POST" && r.url.path() == "/adAccounts/5001/adCampaigns"
            })
            .count()
    };
    let (_, b) = call(&app, "POST", &uri, json!({ "do": "push" })).await;
    let first = made().await;
    assert!(first >= 1, "it reached LinkedIn: {b}");
    let (_, b) = call(&app, "POST", &uri, json!({ "do": "push" })).await;
    assert_eq!(made().await, first, "a second campaign was made: {b}");
}
