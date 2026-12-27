//! Regression tests that point the company AI at a stand-in provider: a process-wide
//! setting, so they live in their own test binary.
use gtm_areas::b::ai;
use gtm_db::testing::TempPg;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

/// The stand-in address is one per process: these tests take turns.
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

const CO: &str = "00000000-0000-4000-8000-0000000000f5";
const ME: &str = "00000000-0000-4000-8000-0000000000f6";

async fn db() -> Option<(TempPg, sqlx::PgPool)> {
    let pg = TempPg::start().await?;
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let here = std::env::var("CARGO_MANIFEST_DIR").expect("run by cargo");
    gtm_db::migrate::migrate(
        &db,
        &std::path::Path::new(&here).join("../../migrations"),
        |_| {},
    )
    .await
    .expect("migrations");
    sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'Sprache GmbH')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("company");
    // The person's own OpenAI key (sealed as the app seals it).
    let keys = gtm_areas::abm_linkedin::util::abm_key_from_env();
    let sealed = gtm_areas::abm_linkedin::util::seal(
        &keys,
        &ai::key_ctx(ME, "openai"),
        &json!("sk-test-wiremock-only-0000"),
    )
    .expect("seal");
    sqlx::query("insert into ai_keys (user_id, provider, key_sealed, hint, model) values ($1, 'openai', $2, '0000', 'gpt-test')")
        .bind(ME)
        .bind(&sealed)
        .execute(&db)
        .await
        .expect("key");
    Some((pg, db))
}

/// A stand-in provider that records every request body and answers `text`.
async fn provider(text: &str) -> (MockServer, Arc<Mutex<Vec<Value>>>) {
    let s = MockServer::start().await;
    let seen: Arc<Mutex<Vec<Value>>> = Arc::default();
    let keep = seen.clone();
    let text = text.to_owned();
    Mock::given(method("POST"))
        .respond_with(move |r: &wiremock::Request| {
            keep.lock()
                .expect("lock")
                .push(serde_json::from_slice(&r.body).unwrap_or(Value::Null));
            ResponseTemplate::new(200).set_body_json(json!({
                "choices": [{ "message": { "content": text }, "finish_reason": "stop" }]
            }))
        })
        .mount(&s)
        .await;
    ai::set_test_base(Some(&s.uri()));
    (s, seen)
}

// Search briefs and articles weren't written in the company's "Write in" language. With German picked, the
// article job's system prompt carries the German line.
#[tokio::test]
async fn search_article_prompt_carries_the_write_in_line() {
    let _turn = SERIAL.lock().await;
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    gtm_areas::b::write_in::save(&db, CO, Some("de"))
        .await
        .expect("write in German");
    sqlx::query("insert into wh.records (company_id, area, kind, key, doc, sort) values ($1::uuid, 'search', 'plan', 'p1', $2, 0)")
        .bind(CO)
        .bind(json!({ "id": "p1", "title": "Vertragsmanagement Software", "kw": "vertragsmanagement software", "stage": "Writing", "brief": "Kurzer Brief." }))
        .execute(&db)
        .await
        .expect("plan item");
    let job: String = sqlx::query_scalar("insert into jobs (company_id, kind, input, state) values ($1::uuid, 'search.draft', $2, 'queued') returning id::text")
        .bind(CO)
        .bind(json!({ "id": "p1", "userId": ME }))
        .fetch_one(&db)
        .await
        .expect("job");
    let (_s, seen) = provider("Ein Artikel über Vertragsmanagement.").await;
    let api = gtm_server::api::Api::from_env(db.clone());
    gtm_server::api::actions::runner::run_job(&api, &job)
        .await
        .expect("run");
    ai::set_test_base(None);
    let (state, err): (String, Option<String>) =
        sqlx::query_as("select state, error from jobs where id::text = $1")
            .bind(&job)
            .fetch_one(&db)
            .await
            .expect("row");
    assert_eq!(state, "done", "{err:?}");
    let bodies = seen.lock().expect("lock").clone();
    let system = bodies
        .iter()
        .flat_map(|b| b["messages"].as_array().cloned().unwrap_or_default())
        .filter(|m| m["role"] == "system")
        .filter_map(|m| m["content"].as_str().map(str::to_owned))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        system.contains("Write in German"),
        "the article prompt has no German line: {system:?}"
    );
}

// a scheduled AI brief couldn't say "nothing new" and post nothing. The brief's prompt offers a silent word;
// an AI reply that is only that word posts nothing (no brief text kept, nothing shared).
#[tokio::test]
#[ignore = "open: chief.brief always stores and shares the AI's text; its prompt offers no silent reply (runner.rs brief)"]
async fn a_brief_whose_ai_says_the_silent_word_posts_nothing() {
    let _turn = SERIAL.lock().await;
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    // Something waits, so the brief asks the AI.
    sqlx::query("insert into needs_attention (company_id, id, agent, grp, title) values ($1::uuid, 'n1', 'search', 'needs', 'Review the draft: pricing page')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("need");
    // The stand-in answers with whatever silent word the system prompt offers (an all-caps token in quotes).
    let s = MockServer::start().await;
    let offered: Arc<Mutex<Vec<Option<String>>>> = Arc::default();
    let keep = offered.clone();
    let word = regex::Regex::new(r#""([A-Z][A-Z_]{3,})""#).expect("re");
    Mock::given(method("POST"))
        .respond_with(move |r: &wiremock::Request| {
            let b: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
            let system = b["messages"][0]["content"].as_str().unwrap_or("").to_owned();
            let w = word.captures(&system).map(|c| c[1].to_owned());
            keep.lock().expect("lock").push(w.clone());
            ResponseTemplate::new(200).set_body_json(json!({
                "choices": [{ "message": { "content": w.unwrap_or_else(|| "Nothing new since yesterday.".into()) }, "finish_reason": "stop" }]
            }))
        })
        .mount(&s)
        .await;
    ai::set_test_base(Some(&s.uri()));
    let job: String = sqlx::query_scalar("insert into jobs (company_id, kind, input, state, why) values ($1::uuid, 'chief.brief', $2, 'queued', 'schedule') returning id::text")
        .bind(CO)
        .bind(json!({ "userId": ME }))
        .fetch_one(&db)
        .await
        .expect("job");
    let api = gtm_server::api::Api::from_env(db.clone());
    gtm_server::api::actions::runner::run_job(&api, &job)
        .await
        .expect("run");
    ai::set_test_base(None);
    let w = offered.lock().expect("lock").clone();
    assert!(!w.is_empty(), "the brief didn't ask the AI");
    assert!(
        w.iter().all(Option::is_some),
        "the brief's prompt offers no silent word to say nothing new"
    );
    let kept: Vec<String> = sqlx::query_scalar(
        "select text from wh_mart.daily_brief where company_id = $1::uuid and not quiet",
    )
    .bind(CO)
    .fetch_all(&db)
    .await
    .expect("briefs");
    assert!(
        kept.is_empty(),
        "a silent reply was posted as a brief: {kept:?}"
    );
}

// answers and drafts could state prices "from your website" that no page read holds. On a company whose site
// shows no prices, the AI's "$99 a month" never reaches the person as fact.
#[tokio::test]
#[ignore = "partly: prompts say prices come only from pages read and walk ask reg-site-price checks it, but nothing on the server checks the answer's $ figures before the person sees them"]
async fn a_price_no_page_holds_is_not_stated_as_fact() {
    let _turn = SERIAL.lock().await;
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let (_s, seen) =
        provider("We charge $99 a month for the Pro plan, as your pricing page says.").await;
    let job: String = sqlx::query_scalar("insert into jobs (company_id, kind, input, state, created_by) values ($1::uuid, 'chief.ask', $2, 'queued', null) returning id::text")
        .bind(CO)
        .bind(json!({ "agent": "chief", "ask": "What do we charge?", "chatId": "chat-r76", "userId": ME, "history": [] }))
        .fetch_one(&db)
        .await
        .expect("job");
    let api = gtm_server::api::Api::from_env(db.clone());
    gtm_server::api::actions::runner::run_job(&api, &job)
        .await
        .expect("run");
    ai::set_test_base(None);
    assert!(
        !seen.lock().expect("lock").is_empty(),
        "the ask never reached the AI"
    );
    let (state, progress): (String, Value) = sqlx::query_as(
        "select state, coalesce(progress, '{}'::jsonb) from jobs where id::text = $1",
    )
    .bind(&job)
    .fetch_one(&db)
    .await
    .expect("row");
    let text = progress["text"].as_str().unwrap_or("");
    assert_eq!(state, "done", "{progress}");
    assert!(
        !text.contains("$99")
            || regex::Regex::new(
                r"(?i)(couldn.t find|not on (your|any) page|no page|unverified|check)"
            )
            .expect("re")
            .is_match(text),
        "a price no page holds was stated as fact: {text}"
    );
}
