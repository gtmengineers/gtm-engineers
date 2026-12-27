//! Recovery of an interrupted reply to a prospect: the send is claimed before the
//! call (`gtm_db::effects`) and Instantly's answer is saved, so a failed write or a quit mid-send never sends the same
//! reply twice; an unknown outcome is looked up in Instantly, else a person decides on its card.
//! Instantly is a wiremock fake set for this workspace only; nothing reaches the real Instantly.
use gtm_areas::outbound::{self as ob, replies as RP, sender::Out};
use serde_json::json;
use std::time::Duration;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn start() -> Option<(
    gtm_db::testing::TempPg,
    gtm_db::PgPool,
    String,
    MockServer,
    String,
)> {
    let pg = gtm_db::testing::TempPg::start().await?;
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let ws: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("workspace");
    let server = MockServer::start().await;
    ob::sender::set_out(&ws, Out::fake(&server.uri()));
    sqlx::query("insert into client_secrets (workspace_id, name, value) values ($1::uuid, 'INSTANTLY_API_KEY', 'test-instantly-key')")
        .bind(&ws)
        .execute(&db)
        .await
        .expect("key");
    let id: String = sqlx::query_scalar(
        "insert into outbound_replies (workspace_id, app, external_id, thread_id, mailbox, email, subject, body, intent, status)
         values ($1::uuid, 'instantly', 'e1', 't-e1', 'ana@fernway.io', 'jane@acme.example', 'Re: quick idea', 'Tuesday works', 'meeting', 'open')
         returning id::text",
    )
    .bind(&ws)
    .fetch_one(&db)
    .await
    .expect("reply");
    Some((pg, db, ws, server, id))
}
async fn posts(server: &MockServer) -> usize {
    server
        .received_requests()
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|r| r.method.as_str() == "POST" && r.url.path() == "/instantly/emails/reply")
        .count()
}
/// The app starts again after a quit: whatever was on its way has an unknown outcome.
async fn restarted(db: &gtm_db::PgPool) {
    let n = gtm_db::effects::sweep(db, true).await.expect("sweep");
    assert_eq!(n, 1, "the interrupted send is unknown now");
}
async fn status(db: &gtm_db::PgPool, id: &str) -> String {
    sqlx::query_scalar("select status from outbound_replies where id::text = $1")
        .bind(id)
        .fetch_one(db)
        .await
        .expect("status")
}

/// Instantly sends the reply, then saving "answered" fails: Send again saves it and sends nothing.
#[tokio::test]
async fn recovery_reply_sent_but_not_saved_never_goes_twice() {
    let Some((_pg, db, _ws, server, id)) = start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let ws = _ws;
    Mock::given(method("POST"))
        .and(path("/instantly/emails/reply"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "id": "sent-1" })))
        .mount(&server)
        .await;
    // The database refuses the "answered" write once (a lost connection, a full disk).
    sqlx::raw_sql(
        "create function no_answer() returns trigger language plpgsql as $$ begin
           if new.status = 'answered' then raise exception 'disk full'; end if; return new; end $$;
         create trigger no_answer before update on outbound_replies for each row execute function no_answer();",
    )
    .execute(&db)
    .await
    .expect("trigger");
    let first = RP::send_reply(&db, &ws, &id, "Tuesday at 10 works. Here's an invite.").await;
    assert!(first.is_err(), "the write failed: {first:?}");
    assert_eq!(posts(&server).await, 1);
    sqlx::raw_sql("drop trigger no_answer on outbound_replies")
        .execute(&db)
        .await
        .expect("drop");

    let again = RP::send_reply(&db, &ws, &id, "Tuesday at 10 works. Here's an invite.").await;
    assert!(again.is_ok(), "{again:?}");
    assert_eq!(posts(&server).await, 1, "the reply went once");
    assert_eq!(status(&db, &id).await, "answered");
    let e = RP::send_reply(&db, &ws, &id, "again")
        .await
        .expect_err("answered");
    assert!(e.to_string().contains("Already answered"), "{e}");
}

/// The app quits while Instantly is sending the reply (its outcome unknown): Send again checks Instantly. While
/// Instantly shows nothing it refuses with a plain line; once Instantly shows the reply in the thread it is marked
/// answered without sending again.
#[tokio::test]
async fn recovery_reply_quit_mid_send_is_checked_not_resent() {
    let Some((_pg, db, ws, server, id)) = start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    Mock::given(method("POST"))
        .and(path("/instantly/emails/reply"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "id": "sent-1" }))
                .set_delay(Duration::from_secs(15)),
        )
        .mount(&server)
        .await;
    // Instantly's mail list: nothing sent in the thread yet, then the reply.
    Mock::given(method("GET"))
        .and(path("/instantly/emails"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [] })))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/instantly/emails"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [
            { "id": "sent-1", "thread_id": "t-e1", "eaccount": "ana@fernway.io", "lead": "jane@acme.example",
              "ue_type": 3, "subject": "Re: quick idea", "timestamp_created": chrono::Utc::now().to_rfc3339() },
        ] })))
        .mount(&server)
        .await;
    let quit = tokio::time::timeout(
        Duration::from_secs(5),
        RP::send_reply(&db, &ws, &id, "Tuesday at 10 works."),
    )
    .await;
    assert!(quit.is_err(), "stopped mid-send");
    assert_eq!(posts(&server).await, 1);
    restarted(&db).await;

    let held = RP::send_reply(&db, &ws, &id, "Tuesday at 10 works.").await;
    assert!(held.is_err(), "unknown outcome: held, {held:?}");
    let msg = held.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(msg.contains("may already have gone"), "{msg}");
    assert_eq!(posts(&server).await, 1, "not sent again");

    let ok = RP::send_reply(&db, &ws, &id, "Tuesday at 10 works.").await;
    assert!(ok.is_ok(), "{ok:?}");
    assert_eq!(
        posts(&server).await,
        1,
        "found in Instantly, not sent again"
    );
    assert_eq!(status(&db, &id).await, "answered");
    let open = gtm_db::effects::open_list(&db, &ws).await.expect("open");
    assert!(open.is_empty(), "nothing left to check: {open:?}");
}

/// A send whose outcome stayed unknown and that Instantly doesn't show is never sent again on its own, however long
/// ago: a person says "It didn't go out" on its card, then Send works again (once).
#[tokio::test]
async fn recovery_reply_unknown_and_not_in_instantly_goes_once_a_person_says_so() {
    let Some((_pg, db, ws, server, id)) = start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    Mock::given(method("POST"))
        .and(path("/instantly/emails/reply"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "id": "sent-1" }))
                .set_delay(Duration::from_secs(15)),
        )
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/instantly/emails/reply"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "id": "sent-2" })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/instantly/emails"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [] })))
        .mount(&server)
        .await;
    let quit = tokio::time::timeout(
        Duration::from_secs(5),
        RP::send_reply(&db, &ws, &id, "Tuesday at 10 works."),
    )
    .await;
    assert!(quit.is_err(), "stopped mid-send");
    restarted(&db).await;
    let held = RP::send_reply(&db, &ws, &id, "Tuesday at 10 works.").await;
    assert!(held.is_err(), "held while fresh: {held:?}");
    assert_eq!(posts(&server).await, 1);
    // A day on, Instantly still has nothing: still held.
    sqlx::query("update external_actions set claimed_at = now() - interval '1 day', done_at = now() - interval '1 day' where target = $1")
        .bind(&id)
        .execute(&db)
        .await
        .expect("age");
    let held = RP::send_reply(&db, &ws, &id, "Tuesday at 10 works.").await;
    assert!(held.is_err(), "never sent again on its own: {held:?}");
    assert_eq!(posts(&server).await, 1);
    // The person checked the thread: it isn't there.
    let open = gtm_db::effects::open_list(&db, &ws).await.expect("open");
    let action = open[0]["id"].as_str().expect("action").to_owned();
    let cards: i64 = sqlx::query_scalar(
        "select count(*) from needs_attention where company_id = $1::uuid and grp <> 'done' and title ilike '%check%'",
    )
    .bind(&ws)
    .fetch_one(&db)
    .await
    .expect("cards");
    assert_eq!(cards, 1, "one card asks a person");
    gtm_db::effects::resolve(&db, &ws, &action, false, None)
        .await
        .expect("resolved");
    RP::send_reply(&db, &ws, &id, "Tuesday at 10 works.")
        .await
        .expect("sent");
    assert_eq!(posts(&server).await, 2);
    assert_eq!(status(&db, &id).await, "answered");
}
