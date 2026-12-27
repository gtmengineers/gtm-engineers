//! chief.delegate on real Postgres (the owner's rule): free-typed words go to the agent's AI in a chat
//! (a chief.ask job for that agent, with its tools), never to a word match; only a slash command is a shortcut; the
//! role check stays (an editor's action).
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use gtm_auth::member::Auth;
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;

async fn post(app: &Router, name: &str, b: Value, cookie: &str) -> (StatusCode, Value) {
    let r = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/a/{name}"))
                .header("host", "app.test")
                .header("origin", "http://app.test")
                .header("content-type", "application/json")
                .header(header::COOKIE, cookie)
                .body(Body::from(b.to_string()))
                .expect("req"),
        )
        .await
        .expect("res");
    let st = r.status();
    let bytes = axum::body::to_bytes(r.into_body(), 1 << 20)
        .await
        .expect("body");
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn free_words_go_to_the_ai_slash_commands_are_shortcuts() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Delco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, "ann@delco.example", "Ann Owner")
        .await
        .expect("ann");
    let vic = gtm_auth::own::user_by_email(&db, "vic@delco.example", "Vic Viewer")
        .await
        .expect("vic");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $3::uuid, 'owner'), ($2::uuid, 'company', $3::uuid, 'viewer')")
        .bind(&ann.id).bind(&vic.id).bind(&co).execute(&db).await.expect("roles");
    let ca = format!(
        "gtm_sid={}",
        gtm_auth::own::start_session(&db, &ann.id)
            .await
            .expect("sid")
    );
    let cv = format!(
        "gtm_sid={}",
        gtm_auth::own::start_session(&db, &vic.id)
            .await
            .expect("sid")
    );
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    let app = crate::api::routes(api.clone(), true);
    let jobs = |kind: &'static str| {
        let db = db.clone();
        async move {
            sqlx::query_as::<_, (String, Value)>(
                "select id::text, input from jobs where kind = $1 order by created_at",
            )
            .bind(kind)
            .fetch_all(&db)
            .await
            .expect("jobs")
        }
    };

    // Words that the old router mapped to a paid run go to the agent's AI whole: a chat answer, nothing run.
    let (s, r) = post(
        &app,
        "chief.delegate",
        json!({ "agent": "search", "ask": "check the competitors and track \"clm tool\"" }),
        &ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(r["did"], "search will answer in chat", "{r}");
    let asked = jobs("chief.ask").await;
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(r["jobId"], asked[0].0, "{r}");
    assert_eq!(asked[0].1["agent"], "search");
    assert_eq!(
        asked[0].1["ask"],
        "check the competitors and track \"clm tool\""
    );
    assert!(jobs("search.readCompetitors").await.is_empty());
    let tracked: i64 = sqlx::query_scalar("select count(*) from records where kind = 'tracked'")
        .fetch_one(&db)
        .await
        .unwrap_or(0);
    assert_eq!(tracked, 0);

    // A slash command is the exact shortcut: answered from the company's own list, no AI turn.
    let (s, r) = post(
        &app,
        "chief.delegate",
        json!({ "agent": "search", "ask": "/what keywords am I tracking?" }),
        &ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert!(
        r["answer"]
            .as_str()
            .is_some_and(|a| a.starts_with("You're tracking 0 keywords")),
        "{r}"
    );
    assert_eq!(jobs("chief.ask").await.len(), 1);

    // The role check stays: a viewer can't delegate (free words or a command).
    for ask in ["check the competitors", "/check the competitors"] {
        let (s, r) = post(
            &app,
            "chief.delegate",
            json!({ "agent": "search", "ask": ask }),
            &cv,
        )
        .await;
        assert_ne!(s, StatusCode::OK, "{ask}: {r}");
    }
    assert_eq!(jobs("chief.ask").await.len(), 1);
}
