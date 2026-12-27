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

// : the first run ends with the Chief's first message in the first chat instead of cards. With
// nothing known and nothing connected it asks for the tools that matter (linked to Settings › Connections, naming
// Composio and treg); while the rest of the site is still being read it says so, and the same chat gets where to start
// when that work ends. "Add a company" makes a second company, switches to it, and it opens with the first run.
#[tokio::test]
async fn first_note_in_the_first_chat_and_a_second_company() {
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
    let said = |chat: &'static str| {
        let db = db.clone();
        let co = co.clone();
        async move {
            sqlx::query_scalar::<_, String>(
                "select text from chat_message where company_id = $1::uuid and chat_id = $2 and role = 'assistant' order by seq",
            )
            .bind(&co)
            .bind(chat)
            .fetch_all(&db)
            .await
            .expect("messages")
        }
    };

    // Nothing known, nothing connected: connections first, never a made-up start.
    let (s, v) = call(
        &app,
        "POST",
        "/api/a/chief.firstNote",
        json!({ "chat": "first-chat" }),
        &ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let text = v["text"].as_str().unwrap_or("");
    assert!(
        text.starts_with("I don't know enough about Acme yet"),
        "{text}"
    );
    assert!(
        text.contains("](/agent?settings=connections)")
            && text.contains("Composio")
            && text.contains("treg"),
        "{text}"
    );
    assert!(!text.to_lowercase().contains("cartoon"), "{text}");
    // Said in the chat once (a second call doesn't repeat it).
    let _ = call(
        &app,
        "POST",
        "/api/a/chief.firstNote",
        json!({ "chat": "first-chat" }),
        &ca,
    )
    .await;
    assert_eq!(said("first-chat").await, vec![text.to_owned()]);

    // The profile confirmed, the rest of the site still being read: it says so and waits.
    let (s, v) = call(
        &app,
        "POST",
        "/api/a/frame.confirmProfile",
        json!({ "facts": { "name": "Acme", "site": "acme-legal.com", "sell": "Contract software for legal teams",
            "buyers": [{ "name": "Heads of legal ops" }], "competitors": [{ "name": "Ironclad", "site": "ironclad.com", "guess": false }],
            "topics": ["contract renewals"], "keywords": ["contract management software"] }, "edited": [] }),
        &ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    sqlx::query("insert into wh.records (company_id, area, kind, key, doc) values ($1::uuid, 'site', 'frame.SITE_UNREAD', '=', $2)")
        .bind(&co)
        .bind(json!({ "value": { "id": "r1", "total": 180, "done": 40, "paths": [["/a", "other"]], "state": "reading" } }))
        .execute(&db)
        .await
        .expect("unread");
    let job: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input) values ($1::uuid, 'site.readRest', 'queued', '{}') returning id::text",
    )
    .bind(&co)
    .fetch_one(&db)
    .await
    .expect("job");
    let (_, v) = call(
        &app,
        "POST",
        "/api/a/chief.firstNote",
        json!({ "chat": "chat-2" }),
        &ca,
    )
    .await;
    let text = v["text"].as_str().unwrap_or("");
    assert_eq!(v["pending"], json!(true), "{v}");
    assert!(
        text.contains("40 of 180 pages")
            && text.contains("Ironclad")
            && text.contains("come back to this chat"),
        "{text}"
    );
    // Still going: nothing more is said.
    crate::api::actions::first_note::after_job(&db, &co, "site.readRest").await;
    assert_eq!(said("chat-2").await.len(), 1);
    // The read ends: the same chat gets one start with its reason, once.
    sqlx::query("update jobs set state = 'done' where id::text = $1")
        .bind(&job)
        .execute(&db)
        .await
        .expect("done");
    crate::api::actions::first_note::after_job(&db, &co, "site.readRest").await;
    crate::api::actions::first_note::after_job(&db, &co, "site.readRest").await;
    let lines = said("chat-2").await;
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(
        lines[1].starts_with("I've finished reading acme-legal.com."),
        "{}",
        lines[1]
    );
    assert!(
        lines[1].contains(
            "Here's where I'd start: **talking points for when buyers bring up Ironclad**"
        ),
        "{}",
        lines[1]
    );
    assert!(
        lines[1].contains("Your site compares you with Ironclad"),
        "{}",
        lines[1]
    );
    assert!(!lines[1].to_lowercase().contains("cartoon"), "{}", lines[1]);

    // Someone else's chat can't be written into.
    let bob = gtm_auth::own::user_by_email(&db, "bob@acme.example", "Bob")
        .await
        .expect("bob");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'editor')")
        .bind(&bob.id).bind(&co).execute(&db).await.expect("role");
    let cb = format!(
        "gtm_sid={}",
        gtm_auth::own::start_session(&db, &bob.id)
            .await
            .expect("sid")
    );
    let (s, _) = call(
        &app,
        "POST",
        "/api/a/chief.firstNote",
        json!({ "chat": "chat-2" }),
        &cb,
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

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
