//! Meta with the company's own key, against a fake Graph API: connect, pick, a paused upload, Meta's slow-down, a dead
//! key, approvals, undo, and the media buyer's suggestions with their numbers.
use gtm_areas::meta::{buyer, publish::Meta};
use serde_json::{Value, json};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_string_contains, method, path},
};

const KEY: &str = concat!("EA", "AB1234567890abcdefghijklmnopqrstuvwxyzABCDEFG");

async fn mount(fake: &MockServer, m: &str, p: &str, body: Value) {
    Mock::given(method(m))
        .and(path(format!("/v26.0/{p}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(fake)
        .await;
}

#[tokio::test]
async fn meta_own_key() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let fake = MockServer::start().await;
    let dir = std::env::temp_dir().join(format!("gtm-meta-{}", std::process::id()));
    let files = gtm_files::Store {
        r2: None,
        local: dir.clone(),
        production: false,
    };
    files
        .put(
            &format!("ads/{co}/pic.png"),
            &[0x89, 0x50, 0x4e, 0x47],
            "image/png",
        )
        .await
        .expect("picture");
    let m = Meta {
        db: db.clone(),
        graph: fake.uri(),
        version: "v26.0".into(),
        key: gtm_auth::sealed::Keys::fixed(gtm_auth::sealed::Purpose::Meta, [7u8; 32]),
        files,
    };

    // Connect: a bad-looking key never reaches Meta; a key without ads_management is refused with what to tick.
    assert!(
        m.connect(&co, "nope", "Ann")
            .await
            .expect_err("refused")
            .message
            .contains("starts with EAA")
    );
    Mock::given(method("GET")).and(path("/v26.0/debug_token")).respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": { "is_valid": true, "scopes": ["ads_management", "ads_read"], "expires_at": 0 } }))).mount(&fake).await;
    mount(
        &fake,
        "GET",
        "me",
        json!({ "id": "1", "name": "GTM system user" }),
    )
    .await;
    mount(&fake, "GET", "me/adaccounts", json!({ "data": [{ "id": "act_111", "name": "Fernway US", "account_status": 1, "currency": "USD" }, { "id": "act_222", "name": "Closed", "account_status": 2 }] })).await;
    let c = m
        .connect(&co, &format!(" {KEY}\n"), "Ann")
        .await
        .expect("connect");
    assert_eq!(
        c["accounts"].as_array().map(Vec::len),
        Some(1),
        "closed accounts aren't offered"
    );
    let sealed: String = sqlx::query_scalar("select sealed from meta_access")
        .fetch_one(&db)
        .await
        .expect("row");
    assert!(!sealed.contains("EAA"), "the key is sealed");
    assert!(
        m.ad_sets(&co)
            .await
            .expect_err("refused")
            .message
            .contains("Pick the ad account")
    );
    mount(
        &fake,
        "GET",
        "act_111/promote_pages",
        json!({ "data": [{ "id": "555", "name": "Fernway" }] }),
    )
    .await;
    mount(&fake, "GET", "act_111/adspixels", json!({ "data": [] })).await;
    assert!(
        m.choose(&co, "act_111", "999", None, None)
            .await
            .expect_err("refused")
            .message
            .contains("Page can't run")
    );
    let v = m
        .choose(&co, "act_111", "555", None, Some(150.))
        .await
        .expect("choose");
    assert_eq!(
        (v["status"].as_str(), v["dailyCapUsd"].as_f64()),
        (Some("ok"), Some(150.))
    );

    // Ask: uploads are checked and queued; turning on from an outside AI waits for a person.
    let ask = |extra: Value| {
        let mut a = json!({ "adSetId": "12345678", "imageKey": format!("ads/{co}/pic.png"), "headline": "Close in 3 days", "primaryText": "Your books, done.", "link": "https://fernway.com/demo?ref=x" });
        a.as_object_mut()
            .expect("o")
            .extend(extra.as_object().expect("o").clone());
        a
    };
    assert!(
        m.ask_upload(
            &co,
            &ask(json!({ "imageKey": "ads/other/pic.png" })),
            "AI",
            "mcp"
        )
        .await
        .expect_err("refused")
        .message
        .contains("this company's ad pictures")
    );
    assert!(
        m.ask_upload(&co, &ask(json!({ "link": "http://x.com" })), "AI", "mcp")
            .await
            .expect_err("refused")
            .message
            .contains("https://")
    );
    let up = m
        .ask_upload(&co, &ask(json!({ "cta": "NOT_A_CTA" })), "AI", "mcp")
        .await
        .expect("upload");
    assert_eq!(
        up["status"], "needs_approval",
        "an AI's upload waits for a person too"
    );
    m.decide(&co, up["id"].as_str().expect("id"), true, "Ann")
        .await
        .expect("approve the upload");
    let on = m
        .ask_status(&co, "98765432", "ACTIVE", "AI", "mcp")
        .await
        .expect("on");
    assert_eq!(on["status"], "needs_approval");

    // Tick: one change per company; the upload goes up PAUSED with utm_content = the request id.
    mount(
        &fake,
        "POST",
        "act_111/adimages",
        json!({ "images": { "pic.png": { "hash": "abc123" } } }),
    )
    .await;
    mount(&fake, "POST", "act_111/adcreatives", json!({ "id": "c1" })).await;
    Mock::given(method("POST"))
        .and(path("/v26.0/act_111/ads"))
        .and(body_string_contains("status=PAUSED"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "id": "777001" })))
        .expect(1)
        .mount(&fake)
        .await;
    let t = m.tick().await.expect("tick");
    assert_eq!(t["done"], 1);
    let s = m
        .write_status(&co, up["id"].as_str().expect("id"))
        .await
        .expect("status");
    assert_eq!(s["result"]["ad_id"], "777001");
    assert!(
        s["result"]["link"]
            .as_str()
            .expect("link")
            .contains(&format!("utm_content={}", up["id"].as_str().expect("id")))
    );
    assert!(
        s["result"]["link"]
            .as_str()
            .expect("link")
            .contains("ref=x"),
        "the page's own query is kept"
    );
    let calls = fake.received_requests().await.expect("calls");
    let creative = calls
        .iter()
        .find(|r| r.url.path().ends_with("adcreatives"))
        .expect("creative call");
    assert!(
        String::from_utf8_lossy(&creative.body).contains("LEARN_MORE"),
        "an unknown CTA becomes Learn more"
    );
    assert_eq!(
        m.tick().await.expect("tick")["done"],
        0,
        "turning on waits for a person"
    );

    // A person approves; Meta says slow down (code 17): back in the queue, 5 minutes later.
    m.decide(&co, on["id"].as_str().expect("id"), true, "Ann")
        .await
        .expect("approve");
    assert!(
        m.decide(&co, on["id"].as_str().expect("id"), true, "Ann")
            .await
            .is_err(),
        "decided once"
    );
    Mock::given(method("POST"))
        .and(path("/v26.0/98765432"))
        .respond_with(ResponseTemplate::new(400).set_body_json(
            json!({ "error": { "message": "User request limit reached", "code": 17 } }),
        ))
        .up_to_n_times(1)
        .mount(&fake)
        .await;
    assert_eq!(m.tick().await.expect("tick")["waiting"], 1);
    let w = m
        .write_status(&co, on["id"].as_str().expect("id"))
        .await
        .expect("w");
    assert_eq!(w["status"], "queued");
    assert!(w["error"].as_str().expect("e").contains("5 min"));
    sqlx::query("update ad_writes set not_before = now() where id::text = $1")
        .bind(on["id"].as_str())
        .execute(&db)
        .await
        .expect("due");
    mount(&fake, "POST", "98765432", json!({ "success": true })).await;
    assert_eq!(m.tick().await.expect("tick")["done"], 1);
    let undo = m
        .undo(&co, on["id"].as_str().expect("id"), "Ann")
        .await
        .expect("undo");
    assert_eq!(undo["status"], "queued", "pausing runs at once");

    // The media buyer: a big spender with no leads is suggested for a pause; a winning set for more budget (capped).
    sqlx::query("select wh.ensure_partitions()")
        .execute(&db)
        .await
        .expect("partitions");
    for (metric, v) in [("ad_spend", 80.), ("ad_leads", 0.)] {
        sqlx::query("insert into wh.metrics_daily (company_id, day, source, metric, dims, dims_key, value) values ($1::uuid, current_date - 1, 'meta_ads', $2, '{\"ad\":\"777001\"}', '777001', $3)")
            .bind(&co).bind(metric).bind(v).execute(&db).await.expect("metric");
    }
    assert!(
        buyer::set_rules(&m, &co, &json!({ "enabled": true }), "Ann")
            .await
            .expect_err("refused")
            .message
            .contains("target cost per lead")
    );
    let r = buyer::set_rules(
        &m,
        &co,
        &json!({ "enabled": true, "target_cpl_usd": 30, "raise_pct": 90 }),
        "Ann",
    )
    .await
    .expect("rules");
    assert_eq!(r["raise_pct"], 50, "clamped");
    let sug = buyer::evaluate(&m, &co).await.expect("evaluate");
    assert_eq!(sug.len(), 1, "{sug:?}");
    assert_eq!(
        sug[0]["reason"],
        "Spent $80 with no leads in 7 days (target $30 a lead)"
    );
    assert_eq!(sug[0]["status"], "needs_approval");
    assert!(
        buyer::evaluate(&m, &co).await.expect("again").is_empty(),
        "never suggested twice"
    );
    let won = buyer::what_won(&m, &co, 6).await.expect("won");
    assert_eq!(won[0]["worst"]["ad_id"], "777001");
    assert_eq!(buyer::money(12.5), "$12.50");
    assert_eq!(buyer::money(140.4), "$140");

    // Meta stops accepting the key (code 190): the change fails with Meta's words and the connection says so.
    let p = m
        .ask_status(&co, "55555555", "PAUSED", "Ann", "app")
        .await
        .expect("pause");
    Mock::given(method("POST"))
        .and(path("/v26.0/55555555"))
        .respond_with(ResponseTemplate::new(400).set_body_json(
            json!({ "error": { "message": "Error validating access token", "code": 190 } }),
        ))
        .mount(&fake)
        .await;
    sqlx::query("update ad_writes set status = 'done' where status = 'queued' and id::text <> $1")
        .bind(p["id"].as_str())
        .execute(&db)
        .await
        .expect("clear");
    assert_eq!(m.tick().await.expect("tick")["failed"], 1);
    assert_eq!(m.view(&co).await.expect("view")["status"], "failing");
    let _ = std::fs::remove_dir_all(dir);
}

// on a connected account. Only what the app had before the fix is used, so these run on the old code too.
async fn connected() -> Option<(gtm_db::testing::TempPg, Meta, String, MockServer)> {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let fake = MockServer::start().await;
    let files = gtm_files::Store {
        r2: None,
        local: std::env::temp_dir().join(format!("gtm-meta-once-{}-{co}", std::process::id())),
        production: false,
    };
    files
        .put(
            &format!("ads/{co}/pic.png"),
            &[0x89, 0x50, 0x4e, 0x47],
            "image/png",
        )
        .await
        .expect("picture");
    let m = Meta {
        db,
        graph: fake.uri(),
        version: "v26.0".into(),
        key: gtm_auth::sealed::Keys::fixed(gtm_auth::sealed::Purpose::Meta, [7u8; 32]),
        files,
    };
    mount(&fake, "GET", "debug_token", json!({ "data": { "is_valid": true, "scopes": ["ads_management", "ads_read"], "expires_at": 0 } })).await;
    mount(
        &fake,
        "GET",
        "me",
        json!({ "id": "1", "name": "GTM system user" }),
    )
    .await;
    mount(&fake, "GET", "me/adaccounts", json!({ "data": [{ "id": "act_111", "name": "Fernway US", "account_status": 1, "currency": "USD" }] })).await;
    mount(
        &fake,
        "GET",
        "act_111/promote_pages",
        json!({ "data": [{ "id": "555", "name": "Fernway" }] }),
    )
    .await;
    mount(&fake, "GET", "act_111/adspixels", json!({ "data": [] })).await;
    m.connect(&co, KEY, "Ann").await.expect("connect");
    m.choose(&co, "act_111", "555", None, Some(150.))
        .await
        .expect("choose");
    Some((pg, m, co, fake))
}
async fn posts(fake: &MockServer) -> usize {
    fake.received_requests()
        .await
        .expect("requests")
        .iter()
        .filter(|r| r.method.as_str() == "POST")
        .count()
}
/// #9: an AI over MCP asks for an upload; nothing goes to Meta until a person says yes.
#[tokio::test]
async fn f09_an_ai_cannot_upload_by_itself() {
    let Some((_pg, m, co, fake)) = connected().await else {
        return;
    };
    m.ask_upload(&co, &json!({ "adSetId": "12345678", "imageKey": format!("ads/{co}/pic.png"), "headline": "Close in 3 days", "primaryText": "Your books, done.", "link": "https://fernway.com/demo" }), "AI", "mcp")
        .await
        .expect("asked");
    m.tick().await.expect("tick");
    assert_eq!(posts(&fake).await, 0, "it reached Meta without a yes");
}
/// #10: the app closed while a change was going to Meta: later approved changes still go, and the one that was cut off
/// is not repeated by itself.
#[tokio::test]
async fn f10_a_cut_off_change_does_not_block_the_next() {
    let Some((_pg, m, co, fake)) = connected().await else {
        return;
    };
    mount(&fake, "POST", "98765432", json!({ "success": true })).await;
    mount(&fake, "POST", "11112222", json!({ "success": true })).await;
    let cut = m
        .ask_status(&co, "98765432", "PAUSED", "Ann", "app")
        .await
        .expect("first");
    sqlx::query("update ad_writes set status = 'running', attempts = 1, created_at = now() - interval '1 hour' where id::text = $1")
        .bind(cut["id"].as_str())
        .execute(&m.db)
        .await
        .expect("the app closed here");
    let next = m
        .ask_status(&co, "11112222", "PAUSED", "Ann", "app")
        .await
        .expect("second");
    for _ in 0..3 {
        m.tick().await.expect("tick");
    }
    let s = m
        .write_status(&co, next["id"].as_str().expect("id"))
        .await
        .expect("status");
    assert_eq!(s["status"], "done", "the queue is stuck behind it: {s}");
    assert_eq!(
        fake.received_requests()
            .await
            .expect("requests")
            .iter()
            .filter(|r| r.method.as_str() == "POST" && r.url.path().ends_with("/98765432"))
            .count(),
        0,
        "the cut-off change was sent again by itself"
    );
}
