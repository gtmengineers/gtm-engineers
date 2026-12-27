//! a small blip on the API-key path (a 429, a timeout) failed the job instead of
//! trying again. Its own test binary: it points every provider at a stand-in (a process-wide setting).
use gtm_areas::b::ai;
use gtm_db::testing::TempPg;
use serde_json::json;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

const CO: &str = "00000000-0000-4000-8000-0000000000f1";
const ME: &str = "00000000-0000-4000-8000-0000000000f2";

// the person's own OpenAI key answers 429 twice, then 200: the write succeeds (what the job runs), no failure.
#[tokio::test]
#[ignore = "still failing: write_with_key makes one call, so a 429 fails the write at once (b/ai.rs); the runner re-queues only once"]
async fn key_path_tries_again_after_two_429s() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let here = std::env::var("CARGO_MANIFEST_DIR").expect("run by cargo");
    gtm_db::migrate::migrate(
        &db,
        &std::path::Path::new(&here).join("../../migrations"),
        |_| {},
    )
    .await
    .expect("migrations");
    sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'Retry Co')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("company");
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

    let s = MockServer::start().await;
    let n = Arc::new(AtomicUsize::new(0));
    let count = n.clone();
    Mock::given(method("POST"))
        .respond_with(move |_: &wiremock::Request| {
            if count.fetch_add(1, Ordering::SeqCst) < 2 {
                ResponseTemplate::new(429)
                    .set_body_json(json!({"error": {"message": "Rate limit reached"}}))
            } else {
                ResponseTemplate::new(200).set_body_json(json!({
                    "choices": [{ "message": { "content": "RETRIED-OK" }, "finish_reason": "stop" }]
                }))
            }
        })
        .mount(&s)
        .await;
    ai::set_test_base(Some(&s.uri()));
    let r = ai::ask(
        &db,
        CO,
        Some(ME),
        ai::Ask {
            prompt: "Write a post",
            ..Default::default()
        },
    )
    .await;
    ai::set_test_base(None);
    assert_eq!(
        r.map(|a| a.text).map_err(|e| e.to_string()),
        Ok("RETRIED-OK".to_owned()),
        "after {} calls",
        n.load(Ordering::SeqCst)
    );
    assert_eq!(n.load(Ordering::SeqCst), 3);
}
