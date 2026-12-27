//! Outbound's `outbound.send` and `outbound.pollReplies` on a real company's own Instantly, on a real database, with
//! Instantly a wiremock fake set for this workspace only (`sender::set_out`): nothing ever reaches the real Instantly.
//! Replies: read since a stored cursor, one per Instantly email id, auto-replies kept off Work, no key = nothing read.
//! Sending: only approved drafts, only when a person asked, never twice, never to Never contact, only from inboxes that
//! may cold-send, at each inbox's cap.
use crate::api::actions::outbound_jobs::{
    POLL_NO_KEY, SEND_NEEDS_PERSON, SEND_NO_KEY, asked_by_person, poll_with, send_with,
};
use gtm_areas::b::records::{self, Rec};
use gtm_areas::outbound::{self as ob, sender::Out};
use serde_json::{Value, json};
use wiremock::matchers::{method, path, query_param};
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
    Some((pg, db, ws, server))
}
async fn connect(db: &gtm_db::PgPool, ws: &str) {
    sqlx::query("insert into client_secrets (workspace_id, name, value) values ($1::uuid, 'INSTANTLY_API_KEY', 'test-instantly-key')")
        .bind(ws)
        .execute(db)
        .await
        .expect("key");
}
async fn requests(server: &MockServer, m: &str, p: &str) -> Vec<wiremock::Request> {
    server
        .received_requests()
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.method.as_str() == m && r.url.path() == p)
        .collect()
}
async fn values(db: &gtm_db::PgPool, ws: &str, kind: &str) -> Vec<Value> {
    records::of_kind(db, ws, kind)
        .await
        .expect("records")
        .into_iter()
        .map(|r| r.doc["value"].clone())
        .collect()
}

fn email(id: &str, from: &str, text: &str, auto: bool) -> Value {
    json!({
        "id": id, "thread_id": format!("t-{id}"), "eaccount": "ana@fernway.io", "lead": from,
        "from_address_email": "ana@fernway.io", "subject": "Re: quick idea", "body": { "text": text },
        "campaign_id": "c1", "timestamp_email": "2026-12-22T10:00:00.000Z", "timestamp_created": "2026-12-22T10:00:01.000Z",
        "is_auto_reply": if auto { 1 } else { 0 }, "ue_type": 2,
    })
}

#[tokio::test]
async fn replies_come_from_the_companys_own_instantly() {
    let Some((_pg, db, ws, server)) = start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    // No key: a plain line, and not one request to Instantly.
    let err = poll_with(&db, &ws, "job:t").await.err().expect("refused");
    assert_eq!(err, POLL_NO_KEY);
    assert!(
        server
            .received_requests()
            .await
            .unwrap_or_default()
            .is_empty()
    );
    assert!(values(&db, &ws, "outbound.REPLIES").await.is_empty());

    connect(&db, &ws).await;
    // Two pages of received mail: a meeting ask, an out-of-office auto-reply, an opt-out, then a price ask.
    Mock::given(method("GET"))
        .and(path("/instantly/emails"))
        .and(query_param("email_type", "received"))
        .and(query_param("starting_after", "e3"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [email("e4", "max@delta.example", "How much is it for a team of 5?", false)],
        })))
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/instantly/emails"))
        .and(query_param("email_type", "received"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "items": [
                email("e1", "jane@acme.example", "Sounds useful. Do you have time Tuesday for a call?", false),
                email("e2", "sam@beta.example", "I'm out of the office until Monday with limited access to email.", true),
                email("e3", "kim@gamma.example", "unsubscribe", false),
            ],
            "next_starting_after": "e3",
        })))
        .with_priority(2)
        .mount(&server)
        .await;

    let d = poll_with(&db, &ws, "job:t").await.expect("poll");
    assert_eq!(d.cost_usd, 0.0);
    assert_eq!(d.provider.as_deref(), Some("Instantly"));
    assert_eq!(d.progress["read"], 4, "{}", d.progress);
    // The first read looks back 7 days; the request carries the key as a bearer and asks for received mail only.
    let first = &requests(&server, "GET", "/instantly/emails").await[0];
    let q: std::collections::HashMap<String, String> =
        first.url.query_pairs().into_owned().collect();
    let since = chrono::DateTime::parse_from_rfc3339(&q["min_timestamp_created"]).expect("since");
    let back = chrono::Utc::now() - since.with_timezone(&chrono::Utc);
    assert!(
        back > chrono::Duration::days(6) && back < chrono::Duration::days(8),
        "{back}"
    );
    assert_eq!(
        first
            .headers
            .get("authorization")
            .and_then(|h| h.to_str().ok()),
        Some("Bearer test-instantly-key")
    );

    // Every email is in the inbox once, as Instantly's id; the auto-reply is closed there.
    let rows: Vec<(String, String, String, String)> = sqlx::query_as(
        "select external_id, email, coalesce(intent, ''), status from outbound_replies where workspace_id::text = $1 order by external_id",
    )
    .bind(&ws)
    .fetch_all(&db)
    .await
    .expect("rows");
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0].0, "e1");
    assert_eq!(rows[0].1, "jane@acme.example");
    assert_eq!((rows[1].2.as_str(), rows[1].3.as_str()), ("ooo", "closed"));
    assert_eq!(rows[2].3, "closed", "an opt-out is closed");

    // Outbound's reply records: not the auto-reply; open ones get a Work card, the opt-out doesn't.
    let reps = values(&db, &ws, "outbound.REPLIES").await;
    let keys: Vec<String> = reps
        .iter()
        .map(|r| r["id"].as_str().unwrap_or("").to_owned())
        .collect();
    assert_eq!(keys.len(), 3, "{keys:?}");
    assert!(!keys.contains(&"in-e2".to_owned()), "auto-reply kept off");
    let jane = reps.iter().find(|r| r["id"] == "in-e1").expect("jane");
    assert_eq!(jane["intent"], "Meeting");
    assert_eq!(
        reps.iter().find(|r| r["id"] == "in-e3").expect("kim")["intent"],
        "No"
    );
    assert_eq!(
        reps.iter().find(|r| r["id"] == "in-e4").expect("max")["intent"],
        "More info"
    );
    let cards: Vec<String> = sqlx::query_scalar("select id from needs_attention where company_id = $1::uuid and id like 'reply:%' order by id")
        .bind(&ws)
        .fetch_all(&db)
        .await
        .expect("cards");
    assert_eq!(cards, vec!["reply:in-e1", "reply:in-e4"]);
    // Each one is a "When a reply comes in" event.
    let events: i64 = sqlx::query_scalar("select count(*) from trigger_events where company_id = $1::uuid and kind = 'reply' and source = 'instantly'")
        .bind(&ws)
        .fetch_one(&db)
        .await
        .expect("events");
    assert_eq!(events, 3);

    // Second read: from the stored cursor (just before the first read), and the same emails add nothing.
    let d = poll_with(&db, &ws, "job:t2").await.expect("poll again");
    assert_eq!(d.note, "0 new replies from Instantly");
    let reqs = requests(&server, "GET", "/instantly/emails").await;
    let last = reqs
        .iter()
        .rfind(|r| !r.url.query().unwrap_or("").contains("starting_after"))
        .expect("second read");
    let q: std::collections::HashMap<String, String> =
        last.url.query_pairs().into_owned().collect();
    let since = chrono::DateTime::parse_from_rfc3339(&q["min_timestamp_created"]).expect("since");
    let back = chrono::Utc::now() - since.with_timezone(&chrono::Utc);
    assert!(back < chrono::Duration::minutes(10), "cursor moved: {back}");
    let n: i64 =
        sqlx::query_scalar("select count(*) from outbound_replies where workspace_id::text = $1")
            .bind(&ws)
            .fetch_one(&db)
            .await
            .expect("count");
    assert_eq!(n, 4);
    assert_eq!(values(&db, &ws, "outbound.REPLIES").await.len(), 3);
    // Nothing was ever sent while reading.
    assert!(
        requests(&server, "POST", "/instantly/leads/add")
            .await
            .is_empty()
    );
}

fn draft(id: &str, to: &str, state: &str) -> Rec {
    Rec {
        key: id.into(),
        doc: json!({ "value": { "id": id, "to": to, "company": "Acme", "subject": "Quick idea", "first": "Saw the role.", "body": "Hi there,\nA line.", "checks": [], "state": state } }),
        sort: 0,
    }
}
fn lead(id: &str, name: &str, email: &str) -> Rec {
    Rec {
        key: id.into(),
        doc: json!({ "value": { "id": id, "name": name, "email": email, "domain": email.split('@').nth(1).unwrap_or("") } }),
        sort: 0,
    }
}

#[tokio::test]
async fn sending_goes_only_after_a_persons_yes() {
    let Some((_pg, db, ws, server)) = start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    records::put(
        &db,
        &ws,
        "outbound",
        "outbound.LEADS",
        &[
            lead("l1", "Jane Doe", "jane@acme.example"),
            lead("l2", "Sam Ortiz", "sam@beta.example"),
            lead("l3", "Kim Lee", "kim@blocked.example"),
            lead("l4", "Max Pole", "max@delta.example"),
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
        &[
            draft("d1", "Jane Doe", "approved"),
            draft("d2", "Sam Ortiz", "ready"),
            draft("d3", "Kim Lee", "approved"),
            draft("d4", "Max Pole", "approved"),
        ],
        false,
    )
    .await
    .expect("drafts");
    let input = json!({ "campaign": "Q1 legal ops" });

    // Nothing approved: refused before anything.
    let none_ws: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Empty') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    assert_eq!(
        send_with(&db, &none_ws, &input, "job:t", true)
            .await
            .err()
            .expect("refused"),
        "No approved drafts to send"
    );

    // Queued by a schedule or an event (nobody pressed Send): refused, not one request to Instantly.
    connect(&db, &ws).await;
    let e = send_with(&db, &ws, &input, "job:t", false)
        .await
        .err()
        .expect("refused");
    assert_eq!(e, SEND_NEEDS_PERSON);
    assert!(
        server
            .received_requests()
            .await
            .unwrap_or_default()
            .is_empty()
    );

    // The jobs table says who asked: a schedule's job isn't a person's, a click with a signed-in person is.
    let user: String = sqlx::query_scalar(
        "insert into users (email) values ('owner@fernway.example') returning id::text",
    )
    .fetch_one(&db)
    .await
    .expect("user");
    let job = |why: &'static str, by: Option<String>| {
        let (db, ws) = (db.clone(), ws.clone());
        async move {
            sqlx::query_scalar::<_, String>("insert into jobs (company_id, kind, why, input, created_by) values ($1::uuid, 'outbound.send', $2, '{}'::jsonb, $3::uuid) returning id::text")
                .bind(ws).bind(why).bind(by).fetch_one(&db).await.expect("job")
        }
    };
    assert!(
        !asked_by_person(&db, &job("schedule", None).await)
            .await
            .expect("why")
    );
    assert!(
        !asked_by_person(&db, &job("asked", None).await)
            .await
            .expect("why")
    );
    assert!(
        asked_by_person(&db, &job("asked", Some(user)).await)
            .await
            .expect("why")
    );

    // Asked, but no Instantly key: refused, nothing sent.
    let other: String =
        sqlx::query_scalar("insert into workspaces (name) values ('No key') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    ob::sender::set_out(&other, Out::fake(&server.uri()));
    records::put(
        &db,
        &other,
        "outbound",
        "outbound.LEADS",
        &[lead("l1", "Jane Doe", "jane@acme.example")],
        false,
    )
    .await
    .expect("l");
    records::put(
        &db,
        &other,
        "outbound",
        "outbound.DRAFTS",
        &[draft("d1", "Jane Doe", "approved")],
        false,
    )
    .await
    .expect("d");
    assert_eq!(
        send_with(&db, &other, &input, "job:t", true)
            .await
            .err()
            .expect("refused"),
        SEND_NO_KEY
    );
    assert!(
        server
            .received_requests()
            .await
            .unwrap_or_default()
            .is_empty()
    );

    // Instantly: one active inbox at 40 a day, one still warming on a ramp, one in reserve, one paused.
    Mock::given(method("GET"))
        .and(path("/instantly/accounts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [
            { "email": "ana@fernway.io", "status": 1, "warmup_status": 1, "daily_limit": 40 },
            { "email": "new@fernway.io", "status": 1, "warmup_status": 1, "daily_limit": 40 },
            { "email": "spare@fernway.io", "status": 1, "warmup_status": 1, "daily_limit": 40 },
            { "email": "bo@fernway.io", "status": 2, "warmup_status": 1, "daily_limit": 40 },
        ] })))
        .mount(&server)
        .await;
    // Asked first which campaigns are there, so a lost answer can be told from a new one.
    Mock::given(method("GET"))
        .and(path("/instantly/campaigns"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [] })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/instantly/campaigns"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "id": "c-new", "name": "Q1 legal ops" })),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/instantly/leads/add"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "leads_uploaded": 2, "in_blocklist": 0,
            "created_leads": [{ "id": "L1", "email": "jane@acme.example" }, { "id": "L4", "email": "max@delta.example" }],
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/instantly/campaigns/c-new/activate"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .mount(&server)
        .await;
    sqlx::query("insert into outbound_ramp (workspace_id, name, mailboxes, start_date, warmup_days, reserve) values ($1::uuid, 'New', '{new@fernway.io}', current_date, 14, '{spare@fernway.io}')")
        .bind(&ws)
        .execute(&db)
        .await
        .expect("ramp");
    // Never contact; and the company's own cap: 25 a day per inbox.
    gtm_areas::outbound::settings::add_do_not_contact(&db, &ws, &[json!("blocked.example")])
        .await
        .expect("never contact");
    assert!(
        gtm_areas::outbound::settings::excluded_domains(&db, &ws)
            .await
            .expect("never")
            .contains("blocked.example")
    );
    records::put_one(
        &db,
        &ws,
        "frame",
        "setup.outbound.sending",
        json!({ "tool": "Instantly", "cap": "25" }),
    )
    .await
    .expect("cap");

    let d = send_with(&db, &ws, &input, "job:t", true)
        .await
        .expect("send");
    assert_eq!(d.provider.as_deref(), Some("Instantly"));
    assert_eq!(d.cost_usd, 0.0);
    let create = &requests(&server, "POST", "/instantly/campaigns").await;
    assert_eq!(create.len(), 1);
    let body: Value = serde_json::from_slice(&create[0].body).expect("json");
    assert_eq!(
        body["email_list"],
        json!(["ana@fernway.io"]),
        "only the inbox that may cold-send"
    );
    assert_eq!(body["daily_limit"], 25, "the lowest cap a day");
    assert_eq!(
        body["sequences"][0]["steps"].as_array().map(Vec::len),
        Some(1),
        "one email, no empty follow-up"
    );
    let add = &requests(&server, "POST", "/instantly/leads/add").await;
    assert_eq!(add.len(), 1);
    let body: Value = serde_json::from_slice(&add[0].body).expect("json");
    assert_eq!(body["campaign_id"], "c-new");
    let sent_to: Vec<&str> = body["leads"]
        .as_array()
        .expect("leads")
        .iter()
        .filter_map(|l| l["email"].as_str())
        .collect();
    // Approved only (Sam's draft is still "ready"), never the Never-contact domain when it is on the list.
    assert!(
        sent_to.contains(&"jane@acme.example") && sent_to.contains(&"max@delta.example"),
        "{sent_to:?}"
    );
    assert!(!sent_to.contains(&"sam@beta.example"));
    assert_eq!(
        sent_to.len(),
        2,
        "never the Never-contact domain: {sent_to:?}"
    );
    assert_eq!(
        body["leads"][0]["custom_variables"]["subject"],
        "Quick idea"
    );
    assert_eq!(body["skip_if_in_workspace"], true);
    assert_eq!(
        requests(&server, "POST", "/instantly/campaigns/c-new/activate")
            .await
            .len(),
        1
    );
    // The drafts that went are marked sent.
    let drafts = values(&db, &ws, "outbound.DRAFTS").await;
    let d1 = drafts.iter().find(|d| d["id"] == "d1").expect("d1");
    assert!(
        d1["sentAt"].is_string() && d1["campaign"] == "Q1 legal ops",
        "{d1}"
    );
    assert!(drafts.iter().find(|d| d["id"] == "d2").expect("d2")["sentAt"].is_null());

    // Pressing Send again: nothing goes twice (no new campaign, no new leads).
    let e = send_with(&db, &ws, &input, "job:t", true)
        .await
        .err()
        .expect("nothing new");
    assert_eq!(e, "Nothing new to send: 2 already sent");
    assert_eq!(
        requests(&server, "POST", "/instantly/campaigns")
            .await
            .len(),
        1
    );
    assert_eq!(
        requests(&server, "POST", "/instantly/leads/add")
            .await
            .len(),
        1
    );
}
