//! Named actions go out through Composio's proxy as the company's own connection, shaped like the tool's own API.
use gtm_connections::{actions::Conn, keys};
use serde_json::json;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_partial_json, method, path},
};

#[tokio::test]
async fn slack_hubspot_through_the_proxy() {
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
    keys::save(&db, &co, "ak_test_company_key")
        .await
        .expect("key");
    for (tool, acct) in [("slack", "ca_slack"), ("hubspot", "ca_hs")] {
        sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status) values ($1::uuid, $2, 'composio', $3, 'active')")
            .bind(&co).bind(tool).bind(acct).execute(&db).await.expect("conn");
    }
    let fake = MockServer::start().await;
    Mock::given(method("POST")).and(path("/api/v3/tools/execute/proxy"))
        .and(body_partial_json(json!({ "endpoint": "https://slack.com/api/chat.postMessage", "connected_account_id": "ca_slack", "body": { "channel": "#sales" } })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": { "ok": false, "error": "channel_not_found" }, "status": 200, "successful": true })))
        .expect(1).mount(&fake).await;
    Mock::given(method("POST")).and(path("/api/v3/tools/execute/proxy"))
        .and(body_partial_json(json!({ "endpoint": "https://api.hubapi.com/crm/v3/lists/42/memberships", "method": "GET", "connected_account_id": "ca_hs" })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": { "results": [{ "recordId": "7" }, { "recordId": "9" }] }, "status": 200, "successful": true })))
        .expect(1).mount(&fake).await;
    Mock::given(method("POST")).and(path("/api/v3/tools/execute/proxy"))
        .and(body_partial_json(json!({ "endpoint": "https://api.hubapi.com/crm/v3/objects/contacts/batch/read", "body": { "inputs": [{ "id": "7" }, { "id": "9" }] } })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": { "results": [{ "id": "7" }, { "id": "9" }] }, "status": 200, "successful": true })))
        .expect(1).mount(&fake).await;
    let base = fake.uri();
    let slack = Conn {
        db: &db,
        base: &base,
        company: &co,
        tool: "slack",
    };
    let e = slack
        .run(
            "SLACK_SEND_MESSAGE",
            &json!({ "channel": "#sales", "markdown_text": "hi" }),
        )
        .await
        .expect_err("ok:false is a failure");
    assert!(e.contains("channel_not_found"), "{e}");
    let hs = Conn {
        db: &db,
        base: &base,
        company: &co,
        tool: "hubspot",
    };
    let r = hs
        .run(
            "HUBSPOT_LIST_CONTACTS",
            &json!({ "list_id": "42", "limit": 500 }),
        )
        .await
        .expect("list");
    assert_eq!(r["results"].as_array().map(Vec::len), Some(2));
    assert!(
        hs.run("NOPE", &json!({}))
            .await
            .expect_err("unknown action")
            .contains("Unknown action")
    );
    let none = Conn {
        db: &db,
        base: &base,
        company: &co,
        tool: "salesforce",
    };
    assert!(
        none.run("SALESFORCE_WHO_AM_I", &json!({})).await.is_err(),
        "not connected"
    );
}

/// GitHub says whether a pull request was merged with a status and no body: 204 yes, 404 no.
#[tokio::test]
async fn github_pull_request_state() {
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
    keys::save(&db, &co, "ak_test_company_key")
        .await
        .expect("key");
    sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status) values ($1::uuid, 'github', 'composio', 'ca_gh', 'active')")
        .bind(&co).execute(&db).await.expect("conn");
    let fake = MockServer::start().await;
    let pulls = "https://api.github.com/repos/team/site/pulls";
    for (end, status, data) in [
        ("7", 200, json!({ "state": "closed", "number": 7 })),
        ("7/merge", 204, json!(null)),
        ("8/merge", 404, json!({ "message": "Not Found" })),
        ("9/merge", 403, json!({ "message": "Forbidden" })),
    ] {
        Mock::given(method("POST"))
            .and(path("/api/v3/tools/execute/proxy"))
            .and(body_partial_json(
                json!({ "endpoint": format!("{pulls}/{end}"), "method": "GET" }),
            ))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({ "data": data, "status": status })),
            )
            .mount(&fake)
            .await;
    }
    let base = fake.uri();
    let gh = Conn {
        db: &db,
        base: &base,
        company: &co,
        tool: "github",
    };
    let pr = |n: u32| json!({ "owner": "team", "repo": "site", "pull_number": n });
    let merged = "GITHUB_CHECK_IF_A_PULL_REQUEST_HAS_BEEN_MERGED";
    let got = gh.run("GITHUB_GET_A_PULL_REQUEST", &pr(7)).await;
    assert_eq!(got.expect("pr")["state"], "closed");
    assert_eq!(gh.run(merged, &pr(7)).await, Ok(json!({ "merged": true })));
    assert_eq!(gh.run(merged, &pr(8)).await, Ok(json!({ "merged": false })));
    assert!(gh.run(merged, &pr(9)).await.is_err());
}

/// Their own Instagram posts and one post's numbers, from Instagram's own address.
#[tokio::test]
async fn instagram_posts_and_their_numbers() {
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
    keys::save(&db, &co, "ak_test_company_key")
        .await
        .expect("key");
    sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status) values ($1::uuid, 'instagram-business', 'composio', 'ca_ig', 'active')")
        .bind(&co).execute(&db).await.expect("conn");
    let fake = MockServer::start().await;
    for (end, data) in [
        ("me/media", json!({ "data": [{ "id": "17" }] })),
        (
            "17/insights",
            json!({ "data": [{ "name": "reach", "values": [{ "value": 240 }] }] }),
        ),
    ] {
        Mock::given(method("POST"))
            .and(path("/api/v3/tools/execute/proxy"))
            .and(body_partial_json(json!({ "endpoint": format!("https://graph.instagram.com/v24.0/{end}"), "method": "GET", "connected_account_id": "ca_ig" })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": data, "status": 200 })))
            .expect(1)
            .mount(&fake)
            .await;
    }
    let base = fake.uri();
    let ig = Conn {
        db: &db,
        base: &base,
        company: &co,
        tool: "instagram-business",
    };
    let got = ig
        .run(
            "INSTAGRAM_GET_IG_USER_MEDIA",
            &json!({ "ig_user_id": "me", "limit": 25, "fields": "id,caption" }),
        )
        .await
        .expect("posts");
    assert_eq!(got["data"][0]["id"], "17", "{got}");
    let got = ig
        .run(
            "INSTAGRAM_GET_IG_MEDIA_INSIGHTS",
            &json!({ "ig_media_id": "17", "metric": ["reach", "views"] }),
        )
        .await
        .expect("numbers");
    assert_eq!(got["data"][0]["values"][0]["value"], 240, "{got}");
}

/// Calls booked: Calendly needs who the calendar belongs to first; Cal.com needs its version header.
#[tokio::test]
async fn booked_calls_from_calendly_and_cal_com() {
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
    keys::save(&db, &co, "ak_test_company_key")
        .await
        .expect("key");
    for (tool, acct) in [("calendly", "ca_cly"), ("cal-com", "ca_cal")] {
        sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status) values ($1::uuid, $2, 'composio', $3, 'active')")
            .bind(&co).bind(tool).bind(acct).execute(&db).await.expect("conn");
    }
    let fake = MockServer::start().await;
    let answer = |d: serde_json::Value| {
        ResponseTemplate::new(200)
            .set_body_json(json!({ "data": d, "status": 200, "successful": true }))
    };
    let me = "https://api.calendly.com/users/U1";
    Mock::given(method("POST")).and(path("/api/v3/tools/execute/proxy"))
        .and(body_partial_json(json!({ "endpoint": "https://api.calendly.com/users/me", "method": "GET", "connected_account_id": "ca_cly" })))
        .respond_with(answer(json!({ "resource": { "uri": me } }))).expect(1).mount(&fake).await;
    Mock::given(method("POST"))
        .and(path("/api/v3/tools/execute/proxy"))
        .and(body_partial_json(
            json!({ "endpoint": "https://api.calendly.com/scheduled_events", "method": "GET" }),
        ))
        .respond_with(answer(
            json!({ "collection": [{ "uri": "e1" }], "pagination": {} }),
        ))
        .expect(1)
        .mount(&fake)
        .await;
    Mock::given(method("POST")).and(path("/api/v3/tools/execute/proxy"))
        .and(body_partial_json(json!({ "endpoint": "https://api.cal.com/v2/bookings", "method": "GET", "connected_account_id": "ca_cal" })))
        .respond_with(answer(json!({ "status": "success", "data": [{ "uid": "b1" }], "pagination": {} }))).expect(1).mount(&fake).await;
    let base = fake.uri();
    let args = json!({ "since": "2026-10-01T00:00:00.000Z", "page": null });
    let conn = |tool: &'static str| Conn {
        db: &db,
        base: &base,
        company: &co,
        tool,
    };
    let r = conn("calendly")
        .run("CALENDLY_LIST_SCHEDULED_EVENTS", &args)
        .await
        .expect("calendly");
    assert_eq!(r["collection"][0]["uri"], "e1");
    let r = conn("cal-com")
        .run("CAL_FETCH_ALL_BOOKINGS", &args)
        .await
        .expect("cal.com");
    assert_eq!(r["data"][0]["uid"], "b1");
    let sent: Vec<String> = fake
        .received_requests()
        .await
        .expect("requests")
        .iter()
        .map(|r| String::from_utf8_lossy(&r.body).into_owned())
        .collect();
    assert!(
        sent[1].contains(me)
            && sent[1].contains("min_start_time")
            && !sent[1].contains("page_token"),
        "{}",
        sent[1]
    );
    assert!(
        sent[2].contains("cal-api-version")
            && sent[2].contains("2026-05-01")
            && sent[2].contains("afterCreatedAt"),
        "{}",
        sent[2]
    );
}
