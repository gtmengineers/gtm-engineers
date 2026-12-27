//!, #8: an answer being written when something is forgotten finishes. The AI already has the fact, so
//! a sentence that says it is left out, and the person is told; an answer that doesn't say it is kept whole. Points the company AI at a stand-in provider (a
//! process-wide setting), so it lives in its own test binary.
#![allow(clippy::expect_used)]
use gtm_areas::b::{ai, memory};
use gtm_db::testing::TempPg;
use serde_json::{Value, json};
use std::time::Duration;
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

const CO: &str = "00000000-0000-4000-8000-0000000008c1";
const SECRET: &str = "Brightloom is in acquisition talks with Tallyspring";

#[tokio::test]
async fn area8_an_answer_finishes_after_a_forget_without_the_fact() {
    let Some(pg) = TempPg::start().await else {
        assert!(
            std::env::var_os("PG_BIN").is_none(),
            "Postgres didn't start"
        );
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'Brightloom')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("company");
    let me = gtm_auth::own::user_by_email(&db, "me@brightloom.example", "Ann Owner")
        .await
        .expect("me")
        .id;
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(&me)
        .bind(CO)
        .execute(&db)
        .await
        .expect("member");
    let keys = gtm_areas::abm_linkedin::util::abm_key_from_env();
    let sealed = gtm_areas::abm_linkedin::util::seal(
        &keys,
        &ai::key_ctx(&me, "openai"),
        &json!("sk-test-wiremock-only-0008"),
    )
    .expect("seal");
    sqlx::query("insert into ai_keys (user_id, provider, key_sealed, hint, model) values ($1, 'openai', $2, '0008', 'gpt-test')")
        .bind(&me)
        .bind(&sealed)
        .execute(&db)
        .await
        .expect("key");
    // The AI takes a second and says the fact.
    let s = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_millis(1000))
                .set_body_json(json!({ "choices": [{ "message": { "content":
                    "{\"answer\": \"Post about contract reviews on Tuesday. We're also buying Tallyspring.\"}" }, "finish_reason": "stop" }] })),
        )
        .mount(&s)
        .await;
    ai::set_test_base(Some(&s.uri()));
    let api = gtm_server::api::Api::from_env(db.clone());
    sqlx::query("insert into team_chats (company_id, id, name) values ($1::uuid, 'tc1', 'Launch')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("team chat");
    sqlx::query("insert into chat_messages (company_id, chat_id, id, author, text, thinking) values ($1::uuid, 'tc1', 'm1', 'chief', '', true)")
        .bind(CO)
        .execute(&db)
        .await
        .expect("thinking");
    for (kind, input) in [
        (
            "chief.chatAnswer",
            json!({ "chatId": "tc1", "msgId": "m1", "agent": "chief", "ask": "What should we post?", "userId": me }),
        ),
        (
            "chief.ask",
            json!({ "agent": "chief", "ask": "What should we post?", "chatId": "c1", "userId": me, "history": [] }),
        ),
    ] {
        let src = memory::Source {
            user: &me,
            agent: "chief",
            chat: None,
        };
        let note = memory::save_note(&db, CO, SECRET, "fact", None, false, None, &src)
            .await
            .expect("note")
            .expect("id");
        let job: String = sqlx::query_scalar("insert into jobs (company_id, kind, input, state, created_by) values ($1::uuid, $2, $3, 'queued', $4::uuid) returning id::text")
            .bind(CO)
            .bind(kind)
            .bind(&input)
            .bind(&me)
            .fetch_one(&db)
            .await
            .expect("job");
        let asked = s.received_requests().await.unwrap_or_default().len();
        let run = {
            let (api, job) = (api.clone(), job.clone());
            tokio::spawn(async move { gtm_server::api::actions::runner::run_job(&api, &job).await })
        };
        // Forgotten while the AI is answering.
        for _ in 0..200 {
            if s.received_requests().await.unwrap_or_default().len() > asked {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert!(
            s.received_requests().await.unwrap_or_default().len() > asked,
            "{kind}: the AI wasn't asked"
        );
        memory::forget_note(&db, CO, &me, &note)
            .await
            .expect("forget");
        run.await.expect("join").expect("run");
        let (state, progress, note): (String, Value, Option<String>) =
            sqlx::query_as("select state, progress, note from jobs where id::text = $1")
                .bind(&job)
                .fetch_one(&db)
                .await
                .expect("row");
        let shown: String =
            sqlx::query_scalar("select coalesce(string_agg(text, ' '), '') from chat_messages")
                .fetch_one(&db)
                .await
                .expect("chat");
        assert_eq!(state, "done", "{kind}: the answer finishes");
        assert!(progress.get("stopped").is_none(), "{kind}: {progress}");
        let said = if kind == "chief.ask" {
            progress["text"].as_str().unwrap_or("").to_owned()
        } else {
            shown.clone()
        };
        assert_eq!(
            said,
            format!(
                "Post about contract reviews on Tuesday.\n\n{}",
                memory::LEFT_OUT
            ),
            "{kind}"
        );
        for t in [progress.to_string(), note.unwrap_or_default(), shown] {
            assert!(!t.contains("Tallyspring"), "{kind} kept it: {t}");
        }
        let thinking: i64 = sqlx::query_scalar("select count(*) from chat_messages where thinking")
            .fetch_one(&db)
            .await
            .expect("thinking");
        assert_eq!(
            thinking, 0,
            "{kind}: the team chat still says it's thinking"
        );
        // Nothing saved it back, and the chat never gives it to the AI again.
        assert!(
            memory::notes(&db, CO, &me, "chief")
                .await
                .expect("notes")
                .is_empty(),
            "{kind}"
        );
    }
    // Forgetting something the answer doesn't say: it is kept whole, and nobody is told anything.
    let src = memory::Source {
        user: &me,
        agent: "chief",
        chat: None,
    };
    let note = memory::save_note(
        &db,
        CO,
        "We open an office in Austin",
        "fact",
        None,
        false,
        None,
        &src,
    )
    .await
    .expect("note")
    .expect("id");
    let job: String = sqlx::query_scalar("insert into jobs (company_id, kind, input, state, created_by) values ($1::uuid, 'chief.ask', $2, 'queued', $3::uuid) returning id::text")
        .bind(CO)
        .bind(json!({ "agent": "chief", "ask": "What should we post next?", "chatId": "c2", "userId": me, "history": [] }))
        .bind(&me)
        .fetch_one(&db)
        .await
        .expect("job");
    let asked = s.received_requests().await.unwrap_or_default().len();
    let run = {
        let (api, job) = (api.clone(), job.clone());
        tokio::spawn(async move { gtm_server::api::actions::runner::run_job(&api, &job).await })
    };
    for _ in 0..200 {
        if s.received_requests().await.unwrap_or_default().len() > asked {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    memory::forget_note(&db, CO, &me, &note)
        .await
        .expect("forget");
    run.await.expect("join").expect("run");
    let text: String =
        sqlx::query_scalar("select coalesce(progress->>'text', '') from jobs where id::text = $1")
            .bind(&job)
            .fetch_one(&db)
            .await
            .expect("text");
    assert_eq!(
        text,
        "Post about contract reviews on Tuesday. We're also buying Tallyspring."
    );
    ai::set_test_base(None);
}
