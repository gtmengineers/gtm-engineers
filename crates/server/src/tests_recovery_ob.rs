//! Recovery of an interrupted hand-off to the company's own Instantly: each stage
//! (campaign made, people uploaded, campaign started) is saved before the next, so pressing Send again (or a restart)
//! resumes the same campaign: never a second campaign, never people stranded in one that never started. Instantly is a
//! wiremock fake set for this workspace only; nothing reaches the real Instantly. A quit is a cancelled send followed by
//! the start's sweep, which makes whatever was on its way "unknown" (`gtm_db::effects`).
use crate::api::actions::outbound_jobs::send_with;
use gtm_areas::b::records::{self, Rec};
use gtm_areas::outbound::{self as ob, sender::Out};
use serde_json::{Value, json};
use std::time::Duration;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn start() -> Option<(gtm_db::testing::TempPg, gtm_db::PgPool, String, MockServer)> {
    let pg = gtm_db::testing::TempPg::start().await?;
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let ws: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("workspace");
    let server = MockServer::start().await;
    let mut o = Out::fake(&server.uri());
    o.writer_mock = true;
    ob::sender::set_out(&ws, o);
    sqlx::query("insert into client_secrets (workspace_id, name, value) values ($1::uuid, 'INSTANTLY_API_KEY', 'test-instantly-key')")
        .bind(&ws)
        .execute(&db)
        .await
        .expect("key");
    let lead = |id: &str, name: &str, email: &str| Rec {
        key: id.into(),
        doc: json!({ "value": { "id": id, "name": name, "email": email, "domain": email.split('@').nth(1).unwrap_or("") } }),
        sort: 0,
    };
    let draft = |id: &str, to: &str| Rec {
        key: id.into(),
        doc: json!({ "value": { "id": id, "to": to, "company": "Acme", "subject": "Quick idea", "first": "Saw the role.", "body": "Hi there,\nA line.", "checks": [], "state": "approved" } }),
        sort: 0,
    };
    records::put(
        &db,
        &ws,
        "outbound",
        "outbound.LEADS",
        &[
            lead("l1", "Jane Doe", "jane@acme.example"),
            lead("l2", "Max Pole", "max@delta.example"),
        ],
        false,
    )
    .await
    .expect("leads");
    records::put(
        &db,
        &ws,
        "outbound",
        "outbound.DRAFTS",
        &[draft("d1", "Jane Doe"), draft("d2", "Max Pole")],
        false,
    )
    .await
    .expect("drafts");
    Mock::given(method("GET"))
        .and(path("/instantly/accounts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [
            { "email": "ana@fernway.io", "status": 1, "warmup_status": 1, "daily_limit": 40 },
        ] })))
        .mount(&server)
        .await;
    Some((pg, db, ws, server))
}

async fn restarted(db: &gtm_db::PgPool) {
    let n = gtm_db::effects::sweep(db, true).await.expect("sweep");
    assert_eq!(n, 1, "the interrupted step is unknown now");
}
/// Instantly's campaigns: `before` the first time, then with c-new.
async fn mount_campaigns(server: &MockServer, before: Value) {
    Mock::given(method("GET"))
        .and(path("/instantly/campaigns"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": before })))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(server)
        .await;
    let mut after = before;
    after
        .as_array_mut()
        .expect("list")
        .push(json!({ "id": "c-new", "name": "Q1 legal ops", "status": 0 }));
    Mock::given(method("GET"))
        .and(path("/instantly/campaigns"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": after })))
        .mount(server)
        .await;
}
async fn count(server: &MockServer, m: &str, p: &str) -> usize {
    server
        .received_requests()
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.method.as_str() == m && r.url.path() == p)
        .count()
}
async fn drafts(db: &gtm_db::PgPool, ws: &str) -> Vec<Value> {
    records::of_kind(db, ws, "outbound.DRAFTS")
        .await
        .expect("records")
        .into_iter()
        .map(|r| r.doc["value"].clone())
        .collect()
}
fn uploaded() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(json!({
        "leads_uploaded": 2, "in_blocklist": 0,
        "created_leads": [{ "id": "L1", "email": "jane@acme.example" }, { "id": "L2", "email": "max@delta.example" }],
    }))
}
async fn mount_ok(server: &MockServer, campaign_delay: Option<Duration>) {
    let mut c =
        ResponseTemplate::new(200).set_body_json(json!({ "id": "c-new", "name": "Q1 legal ops" }));
    if let Some(d) = campaign_delay {
        c = c.set_delay(d);
    }
    Mock::given(method("POST"))
        .and(path("/instantly/campaigns"))
        .respond_with(c)
        .mount(server)
        .await;
    Mock::given(method("POST"))
        .and(path("/instantly/leads/add"))
        .respond_with(uploaded())
        .mount(server)
        .await;
    Mock::given(method("POST"))
        .and(path("/instantly/campaigns/c-new/activate"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .mount(server)
        .await;
}
fn sent_in(d: &[Value]) -> usize {
    d.iter().filter(|x| x["sentAt"].is_string()).count()
}

/// Instantly takes the people, then refuses to start the campaign: pressing Send again starts that same campaign
/// (no second campaign, no second upload) and marks both drafts sent.
#[tokio::test]
async fn recovery_handoff_activation_failure_resumes_the_same_campaign() {
    let Some((_pg, db, ws, server)) = start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    mount_campaigns(&server, json!([])).await;
    // The first start fails once.
    Mock::given(method("POST"))
        .and(path("/instantly/campaigns/c-new/activate"))
        .respond_with(
            ResponseTemplate::new(500).set_body_json(json!({ "message": "Try again later" })),
        )
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&server)
        .await;
    mount_ok(&server, None).await;
    let input = json!({ "campaign": "Q1 legal ops" });
    let first = send_with(&db, &ws, &input, "job:t", true).await;
    assert!(first.is_err(), "the start failed");
    assert_eq!(sent_in(&drafts(&db, &ws).await), 0);

    let d = send_with(&db, &ws, &input, "job:t2", true)
        .await
        .expect("resumed");
    assert_eq!(
        count(&server, "POST", "/instantly/campaigns").await,
        1,
        "no second campaign"
    );
    assert_eq!(
        count(&server, "POST", "/instantly/leads/add").await,
        1,
        "the people were uploaded once"
    );
    assert_eq!(
        count(&server, "POST", "/instantly/campaigns/c-new/activate").await,
        2,
        "the same campaign started on the retry"
    );
    assert_eq!(d.progress["campaign"]["id"], "c-new", "{}", d.progress);
    let all = drafts(&db, &ws).await;
    assert_eq!(sent_in(&all), 2, "{all:?}");
    // And Send once more: nothing new, nothing to Instantly.
    let e = send_with(&db, &ws, &input, "job:t3", true)
        .await
        .err()
        .expect("nothing new");
    assert!(e.starts_with("Nothing new to send"), "{e}");
    assert_eq!(count(&server, "POST", "/instantly/campaigns").await, 1);
}

/// The app quits while Instantly is taking the people (after the campaign was made): Send again asks Instantly who is
/// there, uploads only the one it doesn't have to that same campaign, starts it and marks both sent.
#[tokio::test]
async fn recovery_handoff_quit_during_upload_resumes_the_same_campaign() {
    let Some((_pg, db, ws, server)) = start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    mount_campaigns(&server, json!([])).await;
    // The first upload reaches Instantly, whose answer the app never sees.
    Mock::given(method("POST"))
        .and(path("/instantly/leads/add"))
        .respond_with(uploaded().set_delay(Duration::from_secs(15)))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&server)
        .await;
    // It took Jane before it stopped; Max isn't there.
    Mock::given(method("POST"))
        .and(path("/instantly/leads/list"))
        .and(wiremock::matchers::body_string_contains(
            "jane@acme.example",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [
            { "id": "L1", "status": 1, "campaign": "c-new" },
        ] })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/instantly/leads/list"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [] })))
        .with_priority(9)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/instantly/leads/add"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "leads_uploaded": 1, "created_leads": [{ "id": "L2", "email": "max@delta.example" }],
        })))
        .with_priority(2)
        .mount(&server)
        .await;
    mount_ok(&server, None).await;
    let input = json!({ "campaign": "Q1 legal ops" });
    // The quit: the upload reached Instantly, the app stopped before its answer.
    let quit = tokio::time::timeout(
        Duration::from_secs(5),
        send_with(&db, &ws, &input, "job:t", true),
    )
    .await;
    assert!(quit.is_err(), "stopped mid-upload");
    restarted(&db).await;
    assert_eq!(count(&server, "POST", "/instantly/leads/add").await, 1);

    let d = send_with(&db, &ws, &input, "job:t2", true)
        .await
        .expect("resumed");
    assert_eq!(
        count(&server, "POST", "/instantly/campaigns").await,
        1,
        "no second campaign"
    );
    let adds = server
        .received_requests()
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.url.path() == "/instantly/leads/add")
        .map(|r| {
            let b: Value = serde_json::from_slice(&r.body).expect("json");
            (
                b["campaign_id"].clone(),
                b["leads"].as_array().map_or(0, Vec::len),
                b["leads"][0]["email"].clone(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(adds.len(), 2, "{adds:?}");
    assert!(
        adds.iter().all(|a| a.0 == "c-new"),
        "same campaign: {adds:?}"
    );
    assert_eq!(
        (adds[1].1, &adds[1].2),
        (1, &json!("max@delta.example")),
        "only Max again"
    );
    assert_eq!(d.progress["added"], 2, "{}", d.progress);
    assert_eq!(
        count(&server, "POST", "/instantly/campaigns/c-new/activate").await,
        1,
        "started once"
    );
    assert_eq!(d.progress["campaign"]["id"], "c-new");
    let all = drafts(&db, &ws).await;
    assert_eq!(sent_in(&all), 2, "both are in c-new: {all:?}");
}

/// The app quits while Instantly makes the campaign: Send again finds that campaign by its name (one that wasn't there
/// before) and carries on with it instead of making another.
#[tokio::test]
async fn recovery_handoff_quit_during_create_adopts_the_campaign() {
    let Some((_pg, db, ws, server)) = start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    // An older campaign with the same name was already there; after the quit, c-new is there too.
    mount_campaigns(
        &server,
        json!([{ "id": "c-old", "name": "Q1 legal ops", "status": 2 }]),
    )
    .await;
    mount_ok(&server, Some(Duration::from_secs(15))).await;
    let input = json!({ "campaign": "Q1 legal ops" });
    let quit = tokio::time::timeout(
        Duration::from_secs(5),
        send_with(&db, &ws, &input, "job:t", true),
    )
    .await;
    assert!(quit.is_err(), "stopped mid-create");
    restarted(&db).await;
    assert_eq!(count(&server, "POST", "/instantly/campaigns").await, 1);

    let d = send_with(&db, &ws, &input, "job:t2", true)
        .await
        .expect("resumed");
    assert_eq!(
        count(&server, "POST", "/instantly/campaigns").await,
        1,
        "no second campaign"
    );
    assert_eq!(d.progress["campaign"]["id"], "c-new", "{}", d.progress);
    assert_eq!(
        count(&server, "POST", "/instantly/campaigns/c-new/activate").await,
        1
    );
    assert_eq!(sent_in(&drafts(&db, &ws).await), 2);
}
