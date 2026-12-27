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
