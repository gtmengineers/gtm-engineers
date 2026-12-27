//! A live app never shows made-up data. The checks run in a copy of this test binary started with APP_MODE=live (the workspace forbids
//! `unsafe`, so a test can't set the environment of its own process), with PROVIDER_MODE=mock and WRITER=mock set too
//! and no data key anywhere: every path below must say a key is needed (or stay empty), never answer from samples,
//! recordings or stand-ins.
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use serde_json::{Value, json};
use tower::ServiceExt;

const CHILD: &str = "GTM_LIVE_NO_MADE_UP_CHILD";

#[test]
fn live_refuses_the_sample_switches() {
    let env = |pairs: &'static [(&'static str, &'static str)]| {
        move |k: &str| {
            pairs
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| (*v).to_owned())
        }
    };
    let why =
        gtm_providers::live_mock_refusal(&env(&[("APP_MODE", "live"), ("PROVIDER_MODE", "mock")]))
            .expect("refused");
    assert!(why.contains("PROVIDER_MODE=mock"), "{why}");
    let why = gtm_providers::live_mock_refusal(&env(&[
        ("APP_MODE", "live"),
        ("PROVIDER_MODE", "mock"),
        ("WRITER", "mock"),
    ]))
    .expect("refused");
    assert!(why.contains("PROVIDER_MODE=mock and WRITER=mock"), "{why}");
    assert!(gtm_providers::live_mock_refusal(&env(&[("APP_MODE", "live")])).is_none());
    assert!(
        gtm_providers::live_mock_refusal(&env(&[("APP_MODE", "demo"), ("PROVIDER_MODE", "mock")]))
            .is_none()
    );
    assert!(gtm_providers::live_mock_refusal(&env(&[("PROVIDER_MODE", "mock")])).is_none());
}

/// Runs [`live_child`] in a copy of this binary with APP_MODE=live (and the sample switches on, no data key).
#[test]
fn live_never_answers_with_made_up_data() {
    if std::env::var(CHILD).is_ok() {
        return;
    }
    assert!(
        std::env::var("PG_BIN").is_ok_and(|p| !p.is_empty()),
        "PG_BIN must point at Postgres binaries"
    );
    let exe = std::env::current_exe().expect("test binary");
    let mut c = std::process::Command::new(exe);
    c.args([
        "tests_live_no_made_up::live_child",
        "--exact",
        "--ignored",
        "--nocapture",
        "--test-threads=1",
    ])
    .env(CHILD, "1")
    .env("APP_MODE", "live")
    .env("PROVIDER_MODE", "mock")
    .env("WRITER", "mock");
    for k in [
        "TREG_TOKEN",
        "PROVIDERS_LIVE",
        "PAID_CALLS_APPROVED",
        "AI_SHARED",
        "AI_API_KEY",
        "AI_BASE_URL",
        "ANTHROPIC_API_KEY",
        "OPENAI_API_KEY",
        "OPENROUTER_API_KEY",
        "GTM_DESKTOP",
    ] {
        c.env_remove(k);
    }
    let out = c.output().expect("run the live copy");
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.status.success() && text.contains("1 passed"),
        "the live copy failed:\n{text}"
    );
}

async fn call(app: &axum::Router, method: &str, url: &str, body: Value) -> (StatusCode, Value) {
    let r = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(url)
                .header("host", "127.0.0.1")
                .header("origin", "http://127.0.0.1")
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .expect("request"),
        )
        .await
        .expect("response");
    let s = r.status();
    let b = axum::body::to_bytes(r.into_body(), 4_000_000)
        .await
        .expect("body");
    (s, serde_json::from_slice(&b).unwrap_or(Value::Null))
}

async fn job(
    api: &crate::api::Api,
    co: &str,
    kind: &str,
    input: Value,
) -> (String, Option<String>, Option<String>) {
    let id: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, input) values ($1::uuid, $2, $3) returning id::text",
    )
    .bind(co)
    .bind(kind)
    .bind(&input)
    .fetch_one(&api.db)
    .await
    .expect("job");
    crate::api::actions::runner::run_job(api, &id)
        .await
        .expect("run");
    sqlx::query_as("select state, note, error from jobs where id::text = $1")
        .bind(&id)
        .fetch_one(&api.db)
        .await
        .expect("job row")
}

#[tokio::test]
#[ignore = "run by live_never_answers_with_made_up_data in a copy with APP_MODE=live"]
async fn live_child() {
    if std::env::var(CHILD).is_err() || !gtm_providers::app_live() {
        eprintln!("skipped: only the live copy runs this");
        return;
    }
    let need = gtm_providers::NEED_DATA_KEY;

    // The sample switches are ignored, even though they're set in this process.
    assert!(
        !gtm_areas::outbound::is_mock(),
        "PROVIDER_MODE=mock ignored"
    );
    assert!(!gtm_areas::outbound::writer_mock(), "WRITER=mock ignored");
    assert_eq!(
        gtm_providers::Mode::from_provider_mode(Some("mock")),
        gtm_providers::Mode::Live
    );
    assert!(
        !gtm_ai::Config::from_lookup(|k| std::env::var(k).ok()).mock,
        "the AI stand-in is off"
    );

    let pg = gtm_db::testing::TempPg::start()
        .await
        .expect("PG_BIN must start real Postgres");
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let co = gtm_engine::tables::create_workspace(&db, "Live company")
        .await
        .expect("workspace")
        .to_string();
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = std::sync::Arc::new(gtm_auth::member::Auth::Local {
        workspace_id: Some(co.clone()),
    });
    let app = crate::api::routes(api.clone(), true);

    // A data tool with no key: says a key is needed, never the catalog's sample rows; nothing saved, nothing spent.
    let (s, b) = call(
        &app,
        "POST",
        "/api/tools",
        json!({ "id": "people-search", "input": { "company_domain": "example.test", "limit": 2 } }),
    )
    .await;
    assert_eq!(
        (s, b["error"].as_str()),
        (StatusCode::CONFLICT, Some(need)),
        "{b}"
    );
    let (s, b) = call(&app, "POST", "/api/tools", json!({ "action": "to_table", "id": "people-search", "input": { "company_domain": "example.test", "limit": 2 } })).await;
    assert_eq!(
        (s, b["error"].as_str()),
        (StatusCode::CONFLICT, Some(need)),
        "{b}"
    );
    let runs: i64 = sqlx::query_scalar("select count(*) from wh.tool_runs")
        .fetch_one(&db)
        .await
        .expect("runs");
    assert_eq!(runs, 0, "no sample run kept");

    // A table cell running a tool with no data client: an error that says so, no made-up rows.
    let tool = gtm_engine::toolkit::get("people-search").expect("tool");
    let r = gtm_engine::toolkit::run(
        None,
        tool,
        &json!({ "company_domain": "example.test" }),
        &co,
        "k",
    )
    .await
    .expect("op");
    assert_eq!(
        (r.kind.as_str(), r.message.as_deref()),
        ("error", Some(need))
    );

    // A goal playbook: no recorded research in the plan, no sample launches.
    sqlx::query("insert into playbooks (company_id, id, name, prompt, state, goal) values ($1::uuid, 'pb1', 'Grow followers', 'Grow followers', 'draft', $2)")
        .bind(&co)
        .bind(json!({ "kind": "followers", "target": 1000, "channels": ["LinkedIn"] }))
        .execute(&db)
        .await
        .expect("playbook");
    let (state, note, error) = job(&api, &co, "goal.plan", json!({ "id": "pb1" })).await;
    assert_eq!(state, "done", "{error:?}");
    assert!(!note.unwrap_or_default().contains("test research"));
    let goal: Value =
        sqlx::query_scalar("select goal from playbooks where company_id = $1::uuid and id = 'pb1'")
            .bind(&co)
            .fetch_one(&db)
            .await
            .expect("goal");
    assert_eq!(
        goal["plan"]["research"],
        json!([]),
        "no recorded research: {goal}"
    );
    assert_ne!(goal["source"], json!("test"), "{goal}");
    assert!(goal["plan"]["test"].is_null(), "{goal}");

    sqlx::query("insert into playbooks (company_id, id, name, prompt, state, goal) values ($1::uuid, 'pb2', 'Find influencers', 'Find influencers', 'draft', $2)")
        .bind(&co)
        .bind(json!({ "kind": "influencers", "target": 20 }))
        .execute(&db)
        .await
        .expect("playbook");
    let (state, _, error) = job(&api, &co, "goal.findLaunches", json!({ "id": "pb2" })).await;
    assert_eq!(state, "failed");
    assert!(
        error
            .unwrap_or_default()
            .starts_with("Paste the launches' X links"),
        "no sample launches"
    );
    let launches: i64 = sqlx::query_scalar("select count(*) from wh.records where company_id = $1::uuid and kind like 'goal.LAUNCHES%'")
        .bind(&co)
        .fetch_one(&db)
        .await
        .unwrap_or(0);
    assert_eq!(launches, 0);
}
