//! ABM core routes (api/abm.rs) on a real database: pick accounts from Outbound's records (customers, competitors and
//! do-not-contact refused), the committee filled and judged, settings with Node's messages, signals scoring an account
//! and moving its stage, the account page, reports, overview, people and removal.
use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{Map, Value, json};
use tower::ServiceExt;

#[tokio::test]
async fn abm_core_routes() {
    if std::env::var("TREG_TOKEN").is_ok_and(|t| !t.is_empty()) {
        eprintln!("skipped: TREG_TOKEN is set and this test must never make a paid call");
        return;
    }
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::query("insert into workspaces (name) values ('Fernway')")
        .execute(&db)
        .await
        .expect("workspace");
    let app = crate::api::routes(crate::api::Api::from_env(db.clone()), true);
    let call = |method: &str, uri: &str, body: Value| {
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
            let bytes = axum::body::to_bytes(res.into_body(), 1 << 24)
                .await
                .expect("body");
            (
                status,
                serde_json::from_slice::<Value>(&bytes).unwrap_or_default(),
            )
        }
    };
    let (_, me) = call("GET", "/api/abm/settings", Value::Null).await;
    assert_eq!(me["settings"]["threshold"], 40);
    assert!(me["prices"].is_array(), "the owner sees prices");
    let ws: String = sqlx::query_scalar("select id::text from workspaces limit 1")
        .fetch_one(&db)
        .await
        .expect("ws");
    let obj = |v: Value| v.as_object().cloned().unwrap_or_else(Map::new);
    let rec = |kind: &'static str, key: &'static str, name: &'static str, f: Value| {
        let (db, ws) = (db.clone(), ws.clone());
        async move {
            gtm_areas::plays::audiences::upsert_record(&db, &ws, kind, key, Some(name), &obj(f))
                .await
                .expect("record")
        }
    };
    rec(
        "company",
        "acme.com",
        "Acme",
        json!({ "domain": "acme.com", "list": "target", "industry": "Logistics" }),
    )
    .await;
    rec(
        "company",
        "globex.com",
        "Globex",
        json!({ "domain": "globex.com", "fit": "keep", "fit_score": 0.82 }),
    )
    .await;
    rec(
        "company",
        "initech.com",
        "Initech",
        json!({ "domain": "initech.com", "customer": "yes" }),
    )
    .await;
    rec(
        "company",
        "rival.io",
        "Rival",
        json!({ "domain": "rival.io" }),
    )
    .await;
    rec(
        "person",
        "ana@acme.com",
        "Ana Diaz",
        json!({ "domain": "acme.com", "title": "VP Operations", "email": "ana@acme.com" }),
    )
    .await;
    rec(
        "person",
        "bo@acme.com",
        "Bo Chen",
        json!({ "domain": "acme.com", "title": "Ops Manager" }),
    )
    .await;

    // Settings: Node's words for bad values; a good save comes back merged.
    let (s, v) = call("POST", "/api/abm/settings", json!({ "weeklyCap": 60 })).await;
    assert_eq!(
        (s, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Pick a whole number from 1 to 50 a week" })
        )
    );
    let (_, v) = call("POST", "/api/abm/settings", json!({ "owners": ["nope"] })).await;
    assert_eq!(v["error"], "nope doesn't look like an email");
    let (s, v) = call("POST", "/api/abm/settings", json!({ "competitors": ["https://www.Rival.io/x"], "threshold": 30, "tier1Max": 1, "slackChannel": " #abm alerts! " })).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["settings"]["competitors"], json!(["rival.io"]));
    assert_eq!(v["settings"]["slackChannel"], "#abmalerts");
    assert_eq!(v["settings"]["tier1Max"], 5, "clamped to 5–30");

    // Bad JSON and too large, as Node's wrapper answers.
    for (raw, want) in [
        ("{".to_owned(), StatusCode::BAD_REQUEST),
        ("x".repeat(100_001), StatusCode::PAYLOAD_TOO_LARGE),
    ] {
        let req = Request::builder()
            .method("POST")
            .uri("/api/abm/settings")
            .body(Body::from(raw))
            .expect("request");
        assert_eq!(
            app.clone().oneshot(req).await.expect("response").status(),
            want
        );
    }

    // Suggestions: target first, then fit; the customer and the competitor are left out with why.
    let (_, v) = call("GET", "/api/abm/accounts/suggestions", Value::Null).await;
    let names: Vec<&str> = v["suggestions"]
        .as_array()
        .expect("list")
        .iter()
        .map(|x| x["name"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(names, ["Acme", "Globex"]);
    assert_eq!(v["suggestions"][1]["why"], "Fits your ICP · 82");
    let left = v["left"].as_array().cloned().unwrap_or_default();
    assert_eq!(left.len(), 2, "{left:?}");
    assert!(
        left.contains(&json!({ "domain": "initech.com", "name": "Initech", "why": "Customer" }))
    );
    assert!(left.contains(&json!({ "domain": "rival.io", "name": "Rival", "why": "Competitor" })));
    assert_eq!(v["caps"]["tier1Max"], 5);

    // Pick: refusals in Node's words, then two accounts with the committee filled from Outbound's people.
    let (s, v) = call("POST", "/api/abm/accounts", json!({ "picks": [] })).await;
    assert_eq!(
        (s, v["error"].clone()),
        (StatusCode::BAD_REQUEST, json!("Pick at least one account"))
    );
    let (s, v) = call(
        "POST",
        "/api/abm/accounts",
        json!({ "picks": [{ "domain": "initech.com" }] }),
    )
    .await;
    assert_eq!(
        (s, v["error"].clone()),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!("Initech is a customer")
        )
    );
    let (_, v) = call(
        "POST",
        "/api/abm/accounts",
        json!({ "picks": [{ "domain": "rival.io" }] }),
    )
    .await;
    assert_eq!(v["error"], "Rival is a competitor");
    let (s, v) = call("POST", "/api/abm/accounts", json!({ "picks": [{ "domain": "acme.com", "tier": 1, "owner": "Sam@Fernway.com" }, { "domain": "globex.com", "tier": 2 }] })).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["added"], 2);
    let acme = v["accounts"]
        .as_array()
        .expect("accounts")
        .iter()
        .find(|a| a["domain"] == "acme.com")
        .cloned()
        .expect("acme");
    assert_eq!(
        (
            acme["tier"].clone(),
            acme["owner"].clone(),
            acme["people"].clone()
        ),
        (json!(1), json!("sam@fernway.com"), json!(2))
    );
    assert_eq!(acme["stage"], "unknown");
    let id = acme["id"].as_str().expect("id").to_owned();

    // A pricing visit and a form: score 50 with two people → Engaged (threshold 30).
    for (kind, key) in [("visit_high", "v1"), ("form", "f1")] {
        gtm_areas::abm::signals::add_signal(
            &db,
            &ws,
            gtm_areas::abm::signals::NewSignal {
                account: Some(&id),
                domain: Some("acme.com"),
                person: None,
                kind,
                at: None,
                source: "tag",
                detail: json!({ "path": "/pricing" }),
                dedupe_key: key.into(),
            },
            false,
        )
        .await
        .expect("signal");
    }
    let dup = gtm_areas::abm::signals::add_signal(
        &db,
        &ws,
        gtm_areas::abm::signals::NewSignal {
            account: Some(&id),
            domain: None,
            person: None,
            kind: "visit",
            at: None,
            source: "tag",
            detail: json!({}),
            dedupe_key: "v1".into(),
        },
        false,
    )
    .await
    .expect("dup");
    assert!(dup.is_none(), "deduped by key");
    let (s, v) = call("GET", &format!("/api/abm/accounts/{id}"), Value::Null).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        (v["account"]["score"].clone(), v["account"]["stage"].clone()),
        (json!(50), json!("engaged"))
    );
    assert_eq!(
        v["signals"][0]["label"]
            .as_str()
            .map(|l| l == "Form filled" || l == "High-intent visit"),
        Some(true)
    );
    let stages: Vec<&str> = v["history"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|h| h["stage"].as_str())
        .collect();
    assert_eq!(stages, ["aware", "engaged"]);
    // Roles are judged by the AI when live data is on; here only hand-set roles count.
    assert!(v["coverage"]["missing"].is_array());
    let jobs: i64 =
        sqlx::query_scalar("select count(*) from pipeline.job_queue where task = 'abm_plays'")
            .fetch_one(&db)
            .await
            .expect("jobs");
    assert!(jobs >= 1, "plays woken");

    // Visits through record_visit: a subdomain matches, an outsider is kept as not in the list.
    let r = gtm_areas::abm::signals::record_visit(
        &db,
        &ws,
        gtm_areas::abm::signals::Visit {
            domain: Some("eu.globex.com"),
            account: None,
            url: "https://fernway.com/demo",
            path: "",
            at: None,
            source: "provider",
            session: Some("x1"),
            name: "",
            provider: Some("rb2b"),
        },
    )
    .await
    .expect("visit");
    assert_eq!(
        (r["status"].clone(), r["kind"].clone()),
        (json!("signal"), json!("visit_high"))
    );
    let r = gtm_areas::abm::signals::record_visit(
        &db,
        &ws,
        gtm_areas::abm::signals::Visit {
            domain: Some("stranger.org"),
            account: None,
            url: "https://fernway.com/blog",
            path: "/blog",
            at: None,
            source: "tag",
            session: None,
            name: "Stranger",
            provider: None,
        },
    )
    .await
    .expect("visit");
    assert_eq!(r["status"], "unmatched");

    // Tier 1 cap, owner, opportunity by hand.
    let (_, v) = call(
        "PATCH",
        &format!("/api/abm/accounts/{id}"),
        json!({ "tier": 4 }),
    )
    .await;
    assert_eq!(v["error"], "Pick tier 1, 2 or 3");
    let (_, v) = call(
        "PATCH",
        &format!("/api/abm/accounts/{id}"),
        json!({ "owner": "", "opportunity": true }),
    )
    .await;
    assert_eq!(
        (v["owner"].clone(), v["stage"].clone()),
        (Value::Null, json!("opportunity"))
    );

    // People: add by hand (also an Outbound record), Node's words for bad input, do-not-contact and left.
    let (_, v) = call(
        "POST",
        &format!("/api/abm/accounts/{id}/people"),
        json!({ "name": " " }),
    )
    .await;
    assert_eq!(v["error"], "Add a name");
    let (_, v) = call(
        "POST",
        &format!("/api/abm/accounts/{id}/people"),
        json!({ "name": "Cy", "email": "bad@" }),
    )
    .await;
    assert_eq!(v["error"], "That email doesn't look right");
    let (s, v) = call(
        "POST",
        &format!("/api/abm/accounts/{id}/people"),
        json!({ "name": "Cy Lee", "title": "CTO", "email": "Cy@Acme.com", "role": "Technical" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(
        (
            v["person"]["role"].clone(),
            v["person"]["email"].clone(),
            v["person"]["email_status"].clone()
        ),
        (json!("Technical"), json!("cy@acme.com"), json!("found"))
    );
    let pid = v["person"]["id"].as_str().expect("pid").to_owned();
    let (_, v) = call(
        "PATCH",
        &format!("/api/abm/people/{pid}"),
        json!({ "role": "Boss" }),
    )
    .await;
    assert_eq!(v["error"], "Pick a role");
    let (_, v) = call(
        "PATCH",
        &format!("/api/abm/people/{pid}"),
        json!({ "dnc": true, "left": true }),
    )
    .await;
    assert_eq!(v, json!({ "ok": true }));
    let dnc: bool = sqlx::query_scalar("select exists (select 1 from entities where key = 'cy@acme.com' and attrs->>'dnc' = 'yes')").fetch_one(&db).await.expect("dnc");
    assert!(dnc, "on Outbound's do-not-contact list");
    let (s, _) = call("PATCH", "/api/abm/people/pp_nope", json!({ "left": false })).await;
    assert_eq!(s, StatusCode::NOT_FOUND);

    // Finding people needs live data: refunded, Node's words.
    let (s, v) = call(
        "POST",
        &format!("/api/abm/accounts/{id}/find-people"),
        json!({ "role": "Champion" }),
    )
    .await;
    assert_eq!(
        (s, v["error"].clone()),
        (
            StatusCode::SERVICE_UNAVAILABLE,
            json!("That search didn't work this time. Try again.")
        )
    );
    let held: i64 = sqlx::query_scalar(
        "select count(*) from ledger where action_key = 'abm.find_people' and status = 'reserved'",
    )
    .fetch_one(&db)
    .await
    .expect("ledger");
    assert_eq!(held, 0, "nothing left on hold");

    // Reports and overview.
    let (_, v) = call("GET", "/api/abm/reports?kind=friday", Value::Null).await;
    assert_eq!(v["numbers"][0]["value"], 2, "two accounts with signals");
    assert_eq!(v["numbers"][6]["last"], 1, "one outside visit");
    assert_eq!(v["needsCrm"], json!(["Meetings", "Pipeline", "Win rate"]));
    let (_, v) = call("GET", "/api/abm/reports", Value::Null).await;
    assert!(
        v["moved"]
            .as_array()
            .is_some_and(|m| m.iter().any(|x| x["name"] == "Acme")),
        "{v}"
    );
    let (s, v) = call("GET", "/api/abm/overview", Value::Null).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        (v["accounts"].clone(), v["tier1"].clone()),
        (json!(2), json!(1))
    );
    assert!(v["monday"]["moved"].is_array() && v["friday"]["numbers"].is_array());
    let (_, v) = call("POST", "/api/abm/refresh", Value::Null).await;
    assert_eq!(v, json!({ "queued": true }));

    // Remove: off the list, gone from the page.
    let (_, v) = call("DELETE", &format!("/api/abm/accounts/{id}"), Value::Null).await;
    assert_eq!(v, json!({ "ok": true }));
    let (s, v) = call("GET", &format!("/api/abm/accounts/{id}"), Value::Null).await;
    assert_eq!(
        (s, v),
        (StatusCode::NOT_FOUND, json!({ "error": "Not found" }))
    );
    let (_, v) = call("GET", "/api/abm/accounts", Value::Null).await;
    assert_eq!(v["accounts"].as_array().map(Vec::len), Some(1));
}
