//! The first run's site read and the shared profile through the routes, on real Postgres: `frame.readSite` with no AI
//! connected fails with the set-up words (nothing fetched), viewers can't start one, `frame.confirmProfile` fills
//! both copies of the profile and `frame.company` returns the new fields.
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use gtm_auth::member::Auth;
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;

async fn call(
    app: &Router,
    method: &str,
    uri: &str,
    b: Value,
    cookie: &str,
) -> (StatusCode, Value) {
    let r = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .header("host", "app.test")
                .header("origin", "http://app.test")
                .header("content-type", "application/json")
                .header(header::COOKIE, cookie)
                .body(if b.is_null() {
                    Body::empty()
                } else {
                    Body::from(b.to_string())
                })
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
async fn read_site_and_confirm_profile_routes() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, "ann@fernway.example", "Ann")
        .await
        .expect("ann");
    let vic = gtm_auth::own::user_by_email(&db, "vic@fernway.example", "Vic")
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
    let app = crate::api::routes(api, true);

    // Viewers can't start a read; a bad address is refused in plain words.
    let (s, _) = call(
        &app,
        "POST",
        "/api/a/frame.readSite",
        json!({ "site": "fernway.com" }),
        &cv,
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, r) = call(
        &app,
        "POST",
        "/api/a/frame.readSite",
        json!({ "site": "localhost" }),
        &ca,
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{r}");

    // No AI connected: the read starts, then fails asking for the AI first.
    let (s, r) = call(
        &app,
        "POST",
        "/api/a/frame.readSite",
        json!({ "site": "fernway.com" }),
        &ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let id = r["id"].as_str().expect("id").to_owned();
    let mut v = Value::Null;
    for _ in 0..100 {
        let (s, x) = call(
            &app,
            "GET",
            &format!("/api/v/frame.siteRead?id={id}"),
            Value::Null,
            &ca,
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{x}");
        v = x;
        if v["state"] != "reading" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(v["state"], "failed");
    assert_eq!(v["error"], gtm_areas::b::ai::NO_AI);

    // Confirm: both copies, and the company view prefills from it.
    let facts = json!({
        "name": "Fernway", "site": "fernway.com", "sell": "Contract software for legal teams",
        "buyers": [{ "name": "Legal ops", "titles": ["General Counsel"], "industry": "SaaS" }],
        "proof": ["400 legal teams"], "competitors": [{ "name": "Ironclad", "site": "ironclad.com", "guess": true }],
        "tone": "Plain", "topics": ["Contract risk", "Legal ops"], "keywords": ["clm software"], "market": "United States",
        "sources": { "sell": "/" },
    });
    let (s, _) = call(
        &app,
        "POST",
        "/api/a/frame.confirmProfile",
        json!({ "facts": facts }),
        &cv,
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, r) = call(
        &app,
        "POST",
        "/api/a/frame.confirmProfile",
        json!({ "facts": facts, "edited": ["tone"] }),
        &ca,
    )
    .await;
    assert_eq!(
        (s, &r),
        (StatusCode::OK, &json!({ "ok": true, "edited": ["tone"] }))
    );
    let (_, c) = call(&app, "GET", "/api/v/frame.company", Value::Null, &ca).await;
    let company = &c["summary"]["company"];
    assert_eq!(company["pitch"], "Contract software for legal teams", "{c}");
    assert_eq!(company["topics"], json!(["Contract risk", "Legal ops"]));
    assert_eq!(company["keywords"], json!(["clm software"]));
    assert_eq!(company["buyers"][0]["name"], "Legal ops");
    assert_eq!(company["edited"], json!(["tone"]));
    assert_eq!(company["sources"], json!({ "sell": "/" }));
    assert_eq!(c["summary"]["icps"][0]["name"], "Legal ops");
    let (_, w) = call(&app, "GET", "/api/v/search.workspace", Value::Null, &ca).await;
    assert_eq!(
        w["summary"]["context"]["pitch"], "Contract software for legal teams",
        "{w}"
    );
    assert_eq!(w["summary"]["competitors"][0]["domain"], "ironclad.com");
    assert_eq!(w["summary"]["setup"], "found");
}

// The person's answer to "What matters most this quarter?" is a normal chat message to their own AI, which is told where
// things stand; the app says nothing of its own in the chat. "Add a company" makes a second company, switches to it,
// and it opens with the first run.
#[tokio::test]
async fn the_goal_goes_to_the_ai_and_a_second_company() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Acme') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, "ann@acme.example", "Ann")
        .await
        .expect("ann");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(&ann.id).bind(&co).execute(&db).await.expect("role");
    let ca = format!(
        "gtm_sid={}",
        gtm_auth::own::start_session(&db, &ann.id)
            .await
            .expect("sid")
    );
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    let app = crate::api::routes(api, true);
    // Their goal, saved as the first run saves it, with the browser's time zone.
    let goal = "I need to establish my personal brand";
    let (s, v) = call(
        &app,
        "POST",
        "/api/a/frame.saveSetup",
        json!({ "agent": "chief", "part": "welcome", "value": { "done": true, "goal": goal, "goalKind": "other", "crm": "hubspot", "tz": "America/Chicago" } }),
        &ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let tz: Option<String> = sqlx::query_scalar("select tz from workspaces where id::text = $1")
        .bind(&co)
        .fetch_one(&db)
        .await
        .expect("tz");
    assert_eq!(tz.as_deref(), Some("America/Chicago"));
    // The AI hears it's the first conversation, with what's true; only for that message, and only when it opens the chat.
    let hears = crate::api::actions::first_run::context(&db, &co, goal, "").await;
    assert!(
        hears.contains("first conversation") && hears.contains("Nothing is connected yet"),
        "{hears}"
    );
    assert!(hears.contains("They use hubspot"), "{hears}");
    assert!(
        crate::api::actions::first_run::context(&db, &co, "Write me a post", "")
            .await
            .is_empty()
    );
    assert!(
        crate::api::actions::first_run::context(&db, &co, goal, "Person: hi")
            .await
            .is_empty()
    );
    // Nothing is written in the chat as the agent.
    let wrote: i64 =
        sqlx::query_scalar("select count(*) from chat_message where company_id = $1::uuid")
            .bind(&co)
            .fetch_one(&db)
            .await
            .expect("messages");
    assert_eq!(wrote, 0);

    // Add a company: made, owned, switched to; it has no website yet, so the first run opens on it.
    let (s, v) = call(&app, "POST", "/api/a/frame.addCompany", json!({}), &ca).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let new = v["id"].as_str().unwrap_or("").to_owned();
    assert!(!new.is_empty() && new != co, "{v}");
    let (_, sess) = call(&app, "GET", "/api/v/frame.session", Value::Null, &ca).await;
    let summary = &sess["summary"];
    assert_eq!(summary["company"]["name"], json!("New company"), "{sess}");
    assert_eq!(
        summary["company"]["site"].as_str().unwrap_or(""),
        "",
        "{sess}"
    );
    let all: Vec<String> = summary["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|g| g["companies"].as_array().cloned().unwrap_or_default())
        .filter_map(|c| c["id"].as_str().map(str::to_owned))
        .collect();
    assert!(all.contains(&co) && all.contains(&new), "{sess}");
    let role: String = sqlx::query_scalar(
        "select role from memberships where user_id = $1::uuid and scope_id = $2::uuid",
    )
    .bind(&ann.id)
    .bind(&new)
    .fetch_one(&db)
    .await
    .expect("role");
    assert_eq!(role, "owner");

    // Left halfway: back in the first company, the empty one isn't in the menu; a new sign-in doesn't open it either;
    // "Add a company" opens the same one again.
    let listed = |sess: &Value| -> Vec<String> {
        sess["summary"]["groups"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|g| g["companies"].as_array().cloned().unwrap_or_default())
            .filter_map(|c| c["id"].as_str().map(str::to_owned))
            .collect()
    };
    let hdr = ca.as_str();
    gtm_auth::own::switch_company(&db, hdr, "", &co)
        .await
        .expect("back");
    let (_, sess) = call(&app, "GET", "/api/v/frame.session", Value::Null, &ca).await;
    assert_eq!(listed(&sess), vec![co.clone()], "{sess}");
    let again = format!(
        "gtm_sid={}",
        gtm_auth::own::start_session(&db, &ann.id)
            .await
            .expect("sid")
    );
    let (_, sess) = call(&app, "GET", "/api/v/frame.session", Value::Null, &again).await;
    assert_eq!(sess["summary"]["company"]["id"], json!(co), "{sess}");
    let (_, v) = call(&app, "POST", "/api/a/frame.addCompany", json!({}), &ca).await;
    assert_eq!(v["id"], json!(new), "the same one, not another");

    // Set-up skipped there: it's a company in use now, listed, and the next "Add a company" makes a new one.
    let (s, v) = call(
        &app,
        "POST",
        "/api/a/frame.saveSetup",
        json!({ "agent": "chief", "part": "welcome", "value": { "done": true, "skipped": true } }),
        &ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (_, v) = call(&app, "POST", "/api/a/frame.addCompany", json!({}), &ca).await;
    let third = v["id"].as_str().unwrap_or("").to_owned();
    assert!(!third.is_empty() && third != new, "{v}");
    let (_, sess) = call(&app, "GET", "/api/v/frame.session", Value::Null, &ca).await;
    let l = listed(&sess);
    assert!(l.contains(&new) && l.contains(&third), "{sess}");
}
