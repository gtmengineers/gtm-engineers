//! CRM stages sent to Meta's Conversions API, against a fake Graph API: settings checks, hashed emails, once per
//! contact and stage, a failed batch tried again next run, old syncs left out.
use gtm_areas::meta::{capi, publish::Meta};
use serde_json::{Value, json};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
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
async fn capi_sends_stages_once() {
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
    let m = Meta {
        db: db.clone(),
        graph: fake.uri(),
        version: "v26.0".into(),
        key: gtm_auth::sealed::Keys::fixed(gtm_auth::sealed::Purpose::Meta, [7u8; 32]),
        files: gtm_files::Store {
            r2: None,
            local: std::env::temp_dir().join(format!("gtm-capi-{}", std::process::id())),
            production: false,
        },
    };
    assert!(capi::settings(&m, &co).await.expect("s").is_null());
    assert!(
        capi::set_settings(&m, &co, Some(true), None)
            .await
            .expect_err("no Meta")
            .message
            .contains("Connect Meta Ads first")
    );

    Mock::given(method("GET"))
        .and(path("/v26.0/debug_token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({ "data": { "is_valid": true, "scopes": ["ads_management"], "expires_at": 0 } }),
        ))
        .mount(&fake)
        .await;
    mount(
        &fake,
        "GET",
        "me",
        json!({ "id": "1", "name": "System user" }),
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
    mount(
        &fake,
        "GET",
        "act_111/adspixels",
        json!({ "data": [{ "id": "777", "name": "Site pixel" }] }),
    )
    .await;
    m.connect(&co, KEY, "Ann").await.expect("connect");
    m.choose(&co, "act_111", "555", None, None)
        .await
        .expect("choose");
    assert!(
        capi::set_settings(&m, &co, Some(true), None)
            .await
            .expect_err("no pixel")
            .message
            .contains("Pick your Pixel")
    );
    m.choose(&co, "act_111", "555", Some("777"), None)
        .await
        .expect("choose pixel");
    // Bad stage names and events are dropped from the map.
    let s = capi::set_settings(
        &m,
        &co,
        Some(true),
        Some(&json!({ "salesqualifiedlead": "Schedule", "customer": "Purchase", "Bad Key": "Lead", "lead": "Nope" })),
    )
    .await
    .expect("set");
    assert_eq!(
        s["map"],
        json!({ "salesqualifiedlead": "Schedule", "customer": "Purchase" })
    );
    assert_eq!(s["pixel"]["id"], "777");

    let contact = |id: &str, stage: &str, email: &str, old: bool| {
        let db = db.clone();
        let co = co.clone();
        let (id, stage, email) = (id.to_owned(), stage.to_owned(), email.to_owned());
        async move {
            sqlx::query("insert into wh.raw (company_id, source, object, external_id, data, hash, synced_at) values ($1::uuid,'hubspot','contact',$2,$3,'h', now() - make_interval(days => $4))
                         on conflict (company_id, source, object, external_id) do update set data = excluded.data, synced_at = excluded.synced_at")
                .bind(&co)
                .bind(&id)
                .bind(json!({ "properties": { "email": email, "lifecyclestage": stage, "firstname": "Ann", "lastmodifieddate": "2026-12-17T10:00:00Z" } }))
                .bind(if old { 9 } else { 0 })
                .execute(&db)
                .await
                .expect("raw");
        }
    };
    contact("1", "salesqualifiedlead", " Ann@Fernway.com ", false).await;
    contact("2", "customer", "bo@fernway.com", false).await;
    contact("3", "lead", "cy@fernway.com", false).await; // not mapped
    contact("4", "customer", "", false).await; // no email
    contact("5", "customer", "old@fernway.com", true).await; // synced 9 days ago

    // Meta fails first: both rows marked failed, then sent next run.
    let fail = Mock::given(method("POST"))
        .and(path("/v26.0/777/events"))
        .respond_with(
            ResponseTemplate::new(400)
                .set_body_json(json!({ "error": { "message": "Invalid pixel" } })),
        )
        .up_to_n_times(1)
        .mount_as_scoped(&fake)
        .await;
    let now = 1797588000;
    assert_eq!(capi::send(&m, &co, now).await.expect("send"), (0, 2));
    drop(fail);
    mount(&fake, "POST", "777/events", json!({ "events_received": 2 })).await;
    assert_eq!(capi::send(&m, &co, now).await.expect("send"), (2, 0));
    assert_eq!(
        capi::send(&m, &co, now).await.expect("send"),
        (0, 0),
        "sent once per contact and stage"
    );

    let reqs = fake.received_requests().await.expect("reqs");
    let last = reqs
        .iter()
        .rev()
        .find(|r| r.url.path().ends_with("/events"))
        .expect("events call");
    let form: Vec<(String, String)> = url::form_urlencoded::parse(&last.body)
        .into_owned()
        .collect();
    let data: Value =
        serde_json::from_str(&form.iter().find(|(k, _)| k == "data").expect("data").1)
            .expect("json");
    let body = data.to_string();
    assert!(!body.contains("fernway.com"), "emails go hashed");
    let ann = data
        .as_array()
        .expect("arr")
        .iter()
        .find(|e| e["event_id"] == "hubspot:1:salesqualifiedlead")
        .expect("ann");
    // sha256("ann@fernway.com"): trimmed and lower-cased first.
    assert_eq!(
        ann["user_data"]["em"][0],
        "6c97f2a9233e24e2b9e50ddddb610167b88cd93943b888e9dc2a66abb1b46260"
    );
    assert_eq!(ann["event_name"], "Schedule");
    assert_eq!(ann["action_source"], "system_generated");
    // Event time is the CRM's change time, inside Meta's 7-day window.
    assert_eq!(ann["event_time"], json!(1797501600));

    let r = capi::recent(&m, &co, 8).await.expect("recent");
    assert_eq!(r.len(), 2);
    assert!(
        r.iter()
            .all(|e| e["status"] == "sent" && e["error"].is_null())
    );
    assert_eq!(capi::tick(&m).await.expect("tick"), 0);
}
