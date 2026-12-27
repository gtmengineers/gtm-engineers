//! Chat with the agents in Slack (the app's pipeline/slack/app.ts + pipeline/b/slack-jobs.ts) against a stand-in for
//! Slack's web API on this machine, real Postgres. Own Slack app → Add to Slack → back from Slack → the Connections
//! view; signed events only; a mention answered in the thread under the agent's name; a stranger told to link; Link
//! my Slack by code; an action proposed with Allow / Deny and the role checked; a Work item to the person's DM, its
//! button clicked in Slack, the message struck through; the morning brief to the post channel; disconnect. No real
//! Slack calls.

use axum::{
    Router,
    body::{Body, Bytes},
    extract::State,
    http::{Request, StatusCode, Uri, header},
    response::IntoResponse,
};
use gtm_auth::member::Auth;
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

const SIGNING: &str = "signing-secret-0123456789abcdef";
type Seen = Arc<Mutex<Vec<(String, Value)>>>;
/// The stand-in's address is one setting for the whole process: one test here at a time.
static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The stand-in for slack.com/api.
async fn slack_api(State(seen): State<Seen>, uri: Uri, body: Bytes) -> axum::response::Response {
    let method = uri.path().trim_start_matches('/').to_owned();
    let b: Value = serde_json::from_slice(&body)
        .unwrap_or_else(|_| json!({ "form": String::from_utf8_lossy(&body) }));
    seen.lock().expect("lock").push((method.clone(), b.clone()));
    let j = match method.as_str() {
        "oauth.v2.access" => {
            json!({ "ok": true, "access_token": "xoxb-test-token", "bot_user_id": "B1", "team": { "id": "T1", "name": "Mailco HQ" } })
        }
        "users.info" => match b["user"].as_str() {
            Some("U1") => {
                json!({ "ok": true, "user": { "profile": { "email": "Ann@Mailco.example" } } })
            }
            _ => json!({ "ok": true, "user": { "profile": { "email": "someone@else.example" } } }),
        },
        "conversations.info" => json!({ "ok": true, "channel": { "name": "marketing" } }),
        "conversations.list" => {
            json!({ "ok": true, "channels": [{ "id": "C1", "name": "marketing", "is_member": true }, { "id": "C2", "name": "random", "is_member": false }] })
        }
        "chat.postMessage" => {
            json!({ "ok": true, "ts": "1700000000.000100", "channel": if b["channel"] == "U1" { json!("D1") } else { b["channel"].clone() } })
        }
        "chat.update" | "chat.postEphemeral" => json!({ "ok": true }),
        _ => json!({ "ok": false, "error": "unknown_method" }),
    };
    axum::Json(j).into_response()
}

fn sign(body: &str) -> (String, String) {
    let ts = (chrono::Utc::now().timestamp()).to_string();
    let mut m = Hmac::<Sha256>::new_from_slice(SIGNING.as_bytes()).expect("hmac");
    m.update(format!("v0:{ts}:{body}").as_bytes());
    let sig = format!(
        "v0={}",
        m.finalize()
            .into_bytes()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    );
    (ts, sig)
}

struct Res {
    status: StatusCode,
    body: Value,
    location: String,
}
async fn send(
    app: &Router,
    m: &str,
    uri: &str,
    body: String,
    ctype: &str,
    cookie: &str,
    signed: bool,
) -> Res {
    let mut req = Request::builder()
        .method(m)
        .uri(uri)
        .header("host", "app.test")
        .header("content-type", ctype)
        .header(header::COOKIE, cookie);
    if signed {
        let (ts, sig) = sign(&body);
        req = req
            .header("x-slack-request-timestamp", ts)
            .header("x-slack-signature", sig);
    }
    let r = app
        .clone()
        .oneshot(req.body(Body::from(body)).expect("req"))
        .await
        .expect("res");
    let status = r.status();
    let location = r
        .headers()
        .get(header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_owned();
    let bytes = axum::body::to_bytes(r.into_body(), 1 << 20)
        .await
        .expect("body");
    Res {
        status,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        location,
    }
}

#[tokio::test]
async fn slack_connect_chat_approve_and_post() {
    let _one = ONE.lock().await;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    if std::env::var("SLACK_SIGNING_SECRET").is_ok() {
        eprintln!("skipped: the server's own Slack app is set in this environment");
        return;
    }
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let seen: Seen = Arc::default();
    let l = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = l.local_addr().expect("addr");
    let fake = Router::new().fallback(slack_api).with_state(seen.clone());
    tokio::spawn(async move {
        let _ = axum::serve(l, fake).await;
    });
    crate::slack::set_test_base(Some(&format!("http://{addr}")));
    let posted = |method: &str| -> Vec<Value> {
        seen.lock()
            .expect("lock")
            .iter()
            .filter(|(m, _)| m == method)
            .map(|(_, b)| b.clone())
            .collect()
    };

    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Mailco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, "ann@mailco.example", "Ann Owner")
        .await
        .expect("ann");
    let vic = gtm_auth::own::user_by_email(&db, "vic@mailco.example", "Vic Viewer")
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
    let j = "application/json";
    let post = |b: Value, c: &str| {
        let (app, c) = (app.clone(), c.to_owned());
        async move { send(&app, "POST", "/api/slack", b.to_string(), j, &c, false).await }
    };
    let get = |c: &str| {
        let (app, c) = (app.clone(), c.to_owned());
        async move {
            send(&app, "GET", "/api/slack", String::new(), j, &c, false)
                .await
                .body
        }
    };
    let run_jobs = || {
        let (db, api) = (db.clone(), api.clone());
        async move {
            loop {
                let ids: Vec<String> = sqlx::query_scalar("select id::text from jobs where state = 'queued' and kind like 'slack.%' order by created_at")
                    .fetch_all(&db).await.expect("jobs");
                if ids.is_empty() {
                    break;
                }
                for id in ids {
                    crate::api::actions::runner::run_job(&api, &id)
                        .await
                        .expect("run");
                }
            }
        }
    };
    let event = |id: &str, e: Value| {
        let app = app.clone();
        let body = json!({ "type": "event_callback", "team_id": "T1", "event_id": id, "event": e })
            .to_string();
        async move {
            send(&app, "POST", "/api/slack/events", body, j, "", true)
                .await
                .status
        }
    };

    // Nothing yet: no app, so Connections shows the "make your own Slack app" steps (owners only).
    assert_eq!(
        get(&ca).await,
        json!({ "ready": false, "connected": false, "admin": true })
    );
    assert_eq!(get(&cv).await["admin"], false);
    let r = post(json!({ "action": "save_app", "clientId": "1.2", "clientSecret": "x".repeat(20), "signingSecret": SIGNING }), &cv).await;
    assert_eq!(
        (r.status, r.body["error"].as_str()),
        (
            StatusCode::FORBIDDEN,
            Some("Only owners and admins change the Slack connection")
        )
    );
    let r = post(json!({ "action": "install" }), &ca).await;
    assert_eq!(r.body["error"], "Add your Slack app first");
    let r = post(json!({ "action": "save_app", "clientId": "abc", "clientSecret": "x".repeat(20), "signingSecret": SIGNING }), &ca).await;
    assert_eq!(
        r.body["error"],
        "The Client ID looks like 1234567890.1234567890 (Basic Information in your Slack app)"
    );
    let r = post(json!({ "action": "save_app", "clientId": "1234567890.987654321", "clientSecret": "client-secret-0123456789", "signingSecret": SIGNING }), &ca).await;
    assert_eq!(r.body, json!({ "ok": true }));
    let stored: Vec<String> =
        sqlx::query_scalar("select value from client_secrets where workspace_id = $1::uuid")
            .bind(&co)
            .fetch_all(&db)
            .await
            .expect("secrets");
    assert!(
        stored
            .iter()
            .all(|v| !v.contains("client-secret") && !v.contains(SIGNING)),
        "kept sealed"
    );
    assert_eq!(get(&ca).await["ready"], true);

    // Add to Slack → Slack's page → back with a code: the install is saved, the token kept sealed.
    let r = post(json!({ "action": "install" }), &ca).await;
    let url = url::Url::parse(r.body["url"].as_str().expect("url")).expect("parse");
    let q: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(
        (url.host_str(), q["client_id"].as_str()),
        (Some("slack.com"), "1234567890.987654321")
    );
    assert!(
        q["scope"].contains("chat:write.customize")
            && q["redirect_uri"].ends_with("/api/slack/oauth")
    );
    let r = send(
        &app,
        "GET",
        "/api/slack/oauth?error=access_denied",
        String::new(),
        j,
        "",
        false,
    )
    .await;
    assert!(
        r.location
            .ends_with("/agent?open=flows:connections&slack=cancelled"),
        "{}",
        r.location
    );
    let r = send(
        &app,
        "GET",
        "/api/slack/oauth?code=c1&state=forged",
        String::new(),
        j,
        "",
        false,
    )
    .await;
    assert!(
        r.location
            .contains("slack_error=That%20Slack%20sign-in%20took%20too%20long"),
        "{}",
        r.location
    );
    let back = format!(
        "/api/slack/oauth?code=c1&state={}",
        url::form_urlencoded::byte_serialize(q["state"].as_bytes()).collect::<String>()
    );
    let r = send(&app, "GET", &back, String::new(), j, "", false).await;
    assert!(
        r.status.is_redirection()
            && r.location
                .ends_with("/agent?open=flows:connections&slack=connected"),
        "{} {}",
        r.status,
        r.location
    );
    assert!(
        posted("oauth.v2.access")[0]["form"]
            .as_str()
            .is_some_and(|f| f.contains("code=c1") && f.contains("client_secret=client-secret"))
    );
    let v = get(&ca).await;
    assert_eq!(
        (
            v["connected"].clone(),
            v["team"].clone(),
            v["by"].clone(),
            v["linked"].clone(),
            v["me"].clone()
        ),
        (
            json!(true),
            json!("Mailco HQ"),
            json!("ann@mailco.example"),
            json!(0),
            json!(false)
        ),
        "{v}"
    );
    assert_eq!(v["postable"], json!([{ "id": "C1", "name": "marketing" }]));
    assert_eq!(v["agents"]["pr"], "PR & Media");

    // The post channel: only one the app is in.
    let r = post(json!({ "action": "post_channel", "channel": "C2" }), &ca).await;
    assert_eq!(
        r.body["error"],
        "Invite the app to that channel first (/invite @GTM Engineers)"
    );
    post(json!({ "action": "post_channel", "channel": "C1" }), &ca).await;
    assert_eq!(
        get(&ca).await["post"],
        json!({ "id": "C1", "name": "marketing" })
    );

    // Slack's requests count only when signed with this company's secret.
    let body = json!({ "type": "url_verification", "challenge": "ch4ll" }).to_string();
    assert_eq!(
        send(
            &app,
            "POST",
            "/api/slack/events",
            body.clone(),
            j,
            "",
            false
        )
        .await
        .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        send(&app, "POST", "/api/slack/events", body, j, "", true)
            .await
            .body,
        json!({ "challenge": "ch4ll" })
    );

    // A mention in a channel: Ann is linked by her Slack email, the channel is remembered, Chief answers in the thread.
    assert_eq!(event("E1", json!({ "type": "app_mention", "channel": "C1", "ts": "1.1", "user": "U1", "text": "<@B1> what fell this week?" })).await, StatusCode::OK);
    assert_eq!(event("E1", json!({ "type": "app_mention", "channel": "C1", "ts": "1.1", "user": "U1", "text": "<@B1> what fell this week?" })).await, StatusCode::OK);
    let n: i64 = sqlx::query_scalar("select count(*) from jobs where kind = 'slack.reply'")
        .fetch_one(&db)
        .await
        .expect("n");
    assert_eq!(n, 1, "each event once");
    run_jobs().await;
    let said = posted("chat.postMessage").pop().expect("answer");
    assert_eq!(
        (
            said["channel"].as_str(),
            said["thread_ts"].as_str(),
            said["username"].as_str()
        ),
        (Some("C1"), Some("1.1"), Some("Chief of staff"))
    );
    assert!(
        said["text"]
            .as_str()
            .is_some_and(|t| t.starts_with("Chief of staff here:")),
        "{said}"
    );
    let ch: (String, String) =
        sqlx::query_as("select name, agent from slack_channels where channel_id = 'C1'")
            .fetch_one(&db)
            .await
            .expect("channel");
    assert_eq!(ch, ("marketing".into(), "chief".into()));
    let v = get(&ca).await;
    assert_eq!(
        (
            v["linked"].clone(),
            v["me"].clone(),
            v["channels"][0]["name"].clone()
        ),
        (json!(1), json!(true), json!("marketing"))
    );
    // The channel's agent answers there unless someone names another.
    post(
        json!({ "action": "channel", "channel": "C1", "agent": "search" }),
        &ca,
    )
    .await;
    event("E2", json!({ "type": "app_mention", "channel": "C1", "ts": "2.1", "thread_ts": "2.0", "user": "U1", "text": "<@B1> anything new?" })).await;
    event("E3", json!({ "type": "app_mention", "channel": "C1", "ts": "3.1", "user": "U1", "text": "<@B1> PR & Media: anything new?" })).await;
    run_jobs().await;
    let p = posted("chat.postMessage");
    let (a, b) = (&p[p.len() - 2], &p[p.len() - 1]);
    assert_eq!(
        (a["username"].as_str(), a["thread_ts"].as_str()),
        (Some("Search & AI answers"), Some("2.0"))
    );
    assert_eq!(b["username"], "PR & Media");
    // Memory words in a channel: Slack answers have no notes and change none, so a personal note is never said there
    //.
    let src = gtm_areas::b::memory::Source {
        user: &ann.id,
        agent: "chief",
        chat: None,
    };
    gtm_areas::b::memory::save_note(
        &db,
        &co,
        "The Orbitly offer is $180,000",
        "fact",
        None,
        true,
        None,
        &src,
    )
    .await
    .expect("personal note");
    for (id, ts, text) in [
        (
            "M1",
            "3.2",
            "<@B1> Chief: /remember the Orbitly offer is $90,000",
        ),
        ("M2", "3.3", "<@B1> Chief: /forget the Orbitly offer"),
        ("M3", "3.4", "<@B1> Chief: forget the Orbitly offer note"),
        (
            "M4",
            "3.5",
            "<@B1> Chief: what do you remember about Orbitly?",
        ),
    ] {
        event(
            id,
            json!({ "type": "app_mention", "channel": "C1", "ts": ts, "user": "U1", "text": text }),
        )
        .await;
    }
    run_jobs().await;
    let after = posted("chat.postMessage");
    assert_eq!(after.len(), p.len() + 4, "each is answered");
    assert!(!json!(after).to_string().contains("180,000"), "{after:?}");
    let n: (i64, i64) = sqlx::query_as("select count(*), count(*) filter (where forgotten_at is null and replaced_at is null) from memory_notes")
        .fetch_one(&db)
        .await
        .expect("notes");
    assert_eq!(n, (1, 1), "no note changed");
    // The bot's own messages and other subtypes are ignored.
    event("E4", json!({ "type": "message", "channel_type": "im", "channel": "D9", "ts": "4.1", "user": "U1", "bot_id": "B1", "text": "x" })).await;
    let n: i64 = sqlx::query_scalar("select count(*) from jobs where kind = 'slack.reply'")
        .fetch_one(&db)
        .await
        .expect("n");
    assert_eq!(n, 7);

    // A stranger in a DM is told how to link; Vic gets a code and links by DM.
    event("E5", json!({ "type": "message", "channel_type": "im", "channel": "D2", "ts": "5.1", "user": "U2", "text": "hello" })).await;
    run_jobs().await;
    let m = posted("chat.postMessage").pop().expect("msg");
    assert!(
        m["text"]
            .as_str()
            .is_some_and(|t| t.starts_with("I don't know you yet."))
            && m.get("thread_ts").is_none(),
        "{m}"
    );
    let code = post(json!({ "action": "link" }), &cv).await.body["code"]
        .as_str()
        .expect("code")
        .to_owned();
    assert!(
        code.len() == 6
            && code
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
    );
    event("E6", json!({ "type": "message", "channel_type": "im", "channel": "D2", "ts": "6.1", "user": "U2", "text": format!("link {}", code.to_lowercase()) })).await;
    event("E7", json!({ "type": "message", "channel_type": "im", "channel": "D2", "ts": "7.1", "user": "U2", "text": format!("link {code}") })).await;
    run_jobs().await;
    let p = posted("chat.postMessage");
    assert!(
        p[p.len() - 2]["text"]
            .as_str()
            .is_some_and(|t| t.starts_with("Linked to vic@mailco.example."))
    );
    assert!(
        p[p.len() - 1]["text"]
            .as_str()
            .is_some_and(|t| t.starts_with("That code didn't work")),
        "a code works once"
    );
    assert_eq!(get(&cv).await["me"], true);

    // An ask that maps to an action waits for Allow / Deny; a viewer can't allow it, an owner can, once. One that
    // can't start says why on the message.
    let ask = |eid: &'static str, text: &'static str| async move {
        event(eid, json!({ "type": "app_mention", "channel": "C1", "ts": "8.1", "user": "U1", "text": text })).await;
        run_jobs().await;
        posted("chat.postMessage").pop().expect("ask")
    };
    let click = |ask_id: String, user: &'static str, choice: &'static str| {
        let app = app.clone();
        let p = json!({ "type": "block_actions", "team": { "id": "T1" }, "user": { "id": user }, "channel": { "id": "C1" }, "actions": [{ "action_id": choice, "value": ask_id }] });
        let body = format!(
            "payload={}",
            url::form_urlencoded::byte_serialize(p.to_string().as_bytes()).collect::<String>()
        );
        async move {
            send(
                &app,
                "POST",
                "/api/slack/interact",
                body,
                "application/x-www-form-urlencoded",
                "",
                true,
            )
            .await
            .status
        }
    };
    // Plain words go to the AI whole, never to a word match: no Allow / Deny card for them.
    let m = ask("E7", "<@B1> search: check the competitors").await;
    assert!(m["blocks"][1]["elements"][0]["action_id"].is_null(), "{m}");
    assert_ne!(m["text"], "I can do that: Reading the watched competitors.");
    // Only an explicit command maps to an action.
    let m = ask("E8", "<@B1> search: /check the competitors").await;
    assert_eq!(m["text"], "I can do that: Reading the watched competitors.");
    assert_eq!(m["blocks"][1]["elements"][0]["action_id"], "allow");
    let id = m["blocks"][1]["elements"][0]["value"]
        .as_str()
        .expect("id")
        .to_owned();
    assert_eq!(click(id.clone(), "U2", "allow").await, StatusCode::OK);
    run_jobs().await;
    assert_eq!(
        posted("chat.postEphemeral").pop().expect("whisper")["text"],
        "You can look but not allow this."
    );
    click(id.clone(), "U1", "allow").await;
    run_jobs().await;
    assert_eq!(
        posted("chat.update").pop().expect("update")["text"],
        "*Reading the watched competitors* · allowed by Ann, but it didn't start: Add a competitor first, then we'll check them."
    );
    click(id, "U1", "deny").await;
    run_jobs().await;
    assert_eq!(
        posted("chat.postEphemeral").pop().expect("whisper")["text"],
        "Already failed by Ann."
    );
    let m = ask("E9", "<@B1> search: /add acme.com as a competitor").await;
    let id = m["blocks"][1]["elements"][0]["value"]
        .as_str()
        .expect("id")
        .to_owned();
    click(id.clone(), "U1", "allow").await;
    run_jobs().await;
    let u = posted("chat.update").pop().expect("update");
    assert!(
        u["text"]
            .as_str()
            .is_some_and(|t| t.starts_with("✓ *Added acme.com to your competitors")
                && t.contains("· allowed by Ann. It's in Work:")),
        "{u}"
    );
    let state: String = sqlx::query_scalar("select state from slack_asks where id = $1")
        .bind(&id)
        .fetch_one(&db)
        .await
        .expect("state");
    assert_eq!(state, "allowed");
    let m = ask("E10", "<@B1> search: /add beta.io as a competitor").await;
    let id = m["blocks"][1]["elements"][0]["value"]
        .as_str()
        .expect("id")
        .to_owned();
    click(id.clone(), "U1", "deny").await;
    run_jobs().await;
    assert_eq!(
        posted("chat.update").pop().expect("update")["text"]
            .as_str()
            .map(|t| t.ends_with("~ · denied by Ann")),
        Some(true)
    );

    // A Work item for Ann goes to her DM with its buttons; clicked in Slack, it's done in Work and struck through.
    sqlx::query("delete from slack_need_posts")
        .execute(&db)
        .await
        .expect("clear");
    crate::api::actions::work::put_need_db(&db, &co, &json!({ "id": "n1", "agent": "abm", "grp": "needs", "title": "Approve the Acme play", "sub": "3 accounts",
        "who": "Ann", "primary": { "label": "Keep" }, "action": { "kind": "done", "say": "Kept" } })).await.expect("need");
    run_jobs().await;
    let m = posted("chat.postMessage").pop().expect("need");
    assert_eq!(
        (m["channel"].as_str(), m["username"].as_str()),
        (Some("U1"), Some("ABM"))
    );
    assert_eq!(
        m["blocks"][0]["text"]["text"],
        "*Approve the Acme play*\n3 accounts"
    );
    assert_eq!(m["blocks"][1]["elements"][0]["action_id"], "work_primary");
    let dm: String =
        sqlx::query_scalar("select channel from slack_need_posts where need_id = 'n1'")
            .fetch_one(&db)
            .await
            .expect("post");
    assert_eq!(dm, "D1", "the DM's own channel, for the update later");
    let p = json!({ "type": "block_actions", "team": { "id": "T1" }, "user": { "id": "U1" }, "container": { "channel_id": "D1" }, "actions": [{ "action_id": "work_primary", "value": "n1" }] });
    let body = format!(
        "payload={}",
        url::form_urlencoded::byte_serialize(p.to_string().as_bytes()).collect::<String>()
    );
    send(
        &app,
        "POST",
        "/api/slack/interact",
        body,
        "application/x-www-form-urlencoded",
        "",
        true,
    )
    .await;
    run_jobs().await;
    let grp: String = sqlx::query_scalar("select grp from needs_attention where id = 'n1'")
        .fetch_one(&db)
        .await
        .expect("grp");
    assert_eq!(grp, "done");
    let u = posted("chat.update").pop().expect("struck");
    assert_eq!(
        (u["channel"].as_str(), u["text"].as_str()),
        (
            Some("D1"),
            Some("✓ ~Approve the Acme play~ · Kept · Ann Owner")
        )
    );

    // A forgotten note never changes what Slack gets: cards are the company's own work. A card for
    // someone whose Slack isn't linked goes to the channel without its words.
    crate::api::actions::work::put_need_db(&db, &co, &json!({ "id": "n3", "agent": "abm", "grp": "needs", "title": "Research Tallyspring acquisition",
        "sub": "Tallyspring acquisition talks", "primary": { "label": "Keep" }, "action": { "kind": "done", "say": "Kept" } })).await.expect("need");
    run_jobs().await;
    let m = posted("chat.postMessage").pop().expect("n3");
    assert!(
        m["text"]
            .as_str()
            .is_some_and(|t| t.contains("Tallyspring")),
        "{m}"
    );
    sqlx::query("insert into memory_notes (company_id, text, kind, forgotten_at) values ($1::uuid, 'We are in acquisition talks with Tallyspring', 'fact', now())")
        .bind(&co)
        .execute(&db)
        .await
        .expect("forgotten");
    let before = seen.lock().expect("lock").len();
    sqlx::query("update needs_attention set grp = 'done' where id = 'n3'")
        .execute(&db)
        .await
        .expect("done");
    crate::slack::to_slack(&db, &co, "slack.needDone", "n3").await;
    run_jobs().await;
    crate::api::actions::work::put_need_db(&db, &co, &json!({ "id": "n4", "agent": "abm", "grp": "needs", "title": "Tallyspring acquisition talks brief",
        "sub": "Ready", "primary": { "label": "Keep" }, "action": { "kind": "done", "say": "Kept" } })).await.expect("need");
    run_jobs().await;
    crate::api::actions::work::put_need_db(&db, &co, &json!({ "id": "n5", "agent": "abm", "grp": "needs", "title": "Approve the Orbitly offer",
        "sub": "For your eyes", "who": "Mara", "primary": { "label": "Keep" }, "action": { "kind": "done", "say": "Kept" } })).await.expect("need");
    run_jobs().await;
    let after: Vec<String> = seen.lock().expect("lock")[before..]
        .iter()
        .filter(|(m, _)| m.starts_with("chat."))
        .map(|(m, b)| format!("{m} {b}"))
        .collect();
    assert!(
        after.iter().any(|a| a.starts_with("chat.update")),
        "{after:?}"
    );
    assert!(
        after.iter().any(
            |a| a.starts_with("chat.update") && a.contains("Research Tallyspring acquisition")
        ),
        "{after:?}"
    );
    assert!(
        after
            .iter()
            .any(|a| a.contains("Tallyspring acquisition talks brief")),
        "{after:?}"
    );
    assert!(!after.iter().any(|a| a.contains("Orbitly")), "{after:?}");
    assert!(
        after.iter().any(|a| a.contains("waiting for Mara")),
        "{after:?}"
    );
    sqlx::query("delete from needs_attention where id in ('n3', 'n4', 'n5')")
        .execute(&db)
        .await
        .expect("clear");

    // The morning brief goes to the post channel under Chief's name.
    let (job, _) =
        gtm_areas::b::jobs::enqueue(&db, &co, "chief.brief", &json!({}), Default::default())
            .await
            .expect("brief");
    sqlx::query("insert into needs_attention (company_id, id, agent, grp, title) values ($1::uuid, 'n2', 'search', 'needs', 'Approve the plan')").bind(&co).execute(&db).await.expect("n2");
    crate::api::actions::runner::run_job(&api, &job)
        .await
        .expect("brief run");
    let m = posted("chat.postMessage").pop().expect("brief");
    assert_eq!(
        (m["channel"].as_str(), m["username"].as_str()),
        (Some("C1"), Some("Chief of staff"))
    );
    assert!(
        m["text"]
            .as_str()
            .is_some_and(|t| t.starts_with("*Morning brief*\n")),
        "{m}"
    );

    // Uninstalled in Slack, or Disconnect here: no longer connected, the token gone.
    let r = post(json!({ "action": "disconnect" }), &ca).await;
    assert_eq!(r.body, json!({ "ok": true }));
    assert_eq!(
        get(&ca).await,
        json!({ "ready": true, "connected": false, "admin": true })
    );
    let tok: Option<String> = sqlx::query_scalar("select value from client_secrets where workspace_id = $1::uuid and name = 'slack.bot_token'")
        .bind(&co).fetch_optional(&db).await.expect("tok");
    assert_eq!(tok, None);
    crate::slack::set_test_base(None);
}

///. #11: the app closed after Slack took a Work notification and before its timestamp was saved: the job run
/// again posts nothing more. #12: two teammates click Allow on the same card at once: it is allowed once. Uses only
/// what the app had before the fix, so it runs on the old code too, where it fails.
#[tokio::test]
async fn f11_f12_slack_posts_and_decides_once() {
    let _one = ONE.lock().await;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let seen: Seen = Arc::default();
    let l = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = l.local_addr().expect("addr");
    let fake = Router::new().fallback(slack_api).with_state(seen.clone());
    tokio::spawn(async move {
        let _ = axum::serve(l, fake).await;
    });
    crate::slack::set_test_base(Some(&format!("http://{addr}")));
    let said = |method: &str, has: &str| {
        seen.lock()
            .expect("lock")
            .iter()
            .filter(|(m, b)| m == method && b["text"].as_str().is_some_and(|t| t.contains(has)))
            .count()
    };
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Mailco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, "ann@mailco.example", "Ann Owner")
        .await
        .expect("ann");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(&ann.id).bind(&co).execute(&db).await.expect("role");
    for sql in [
        "insert into slack_installs (team_id, company_id, team_name, post_channel) values ('T1', $1::uuid, 'Mailco HQ', 'C1')",
        "insert into slack_people (team_id, slack_user, company_id, email) values ('T1', 'U1', $1::uuid, 'ann@mailco.example')",
        "insert into client_secrets (workspace_id, name, value) values ($1::uuid, 'slack.bot_token', 'xoxb-test-token')",
        "insert into needs_attention (company_id, id, agent, grp, title) values ($1::uuid, 'n1', 'abm', 'needs', 'Approve the Acme play')",
        "insert into slack_asks (id, company_id, team_id, channel, ts, agent, did, action) values ('a1', $1::uuid, 'T1', 'C1', '9.1', 'search', 'Reading the watched competitors', '{\"name\": \"competitors.check\", \"body\": {}}')",
    ] {
        sqlx::query(sql).bind(&co).execute(&db).await.expect(sql);
    }
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    let job = |kind: &'static str, input: Value| {
        let (db, co) = (db.clone(), co.clone());
        async move {
            sqlx::query_scalar::<_, String>("insert into jobs (company_id, kind, why, input, state) values ($1::uuid, $2, 'event', $3, 'queued') returning id::text")
                .bind(co).bind(kind).bind(input).fetch_one(&db).await.expect("job")
        }
    };
    // Two clicks land together.
    let click = json!({ "askId": "a1", "team": "T1", "user": "U1", "choice": "allow" });
    let (a, b) = (
        job("slack.decide", click.clone()).await,
        job("slack.decide", click).await,
    );
    let (x, y) = tokio::join!(
        crate::api::actions::runner::run_job(&api, &a),
        crate::api::actions::runner::run_job(&api, &b)
    );
    x.expect("first");
    y.expect("second");
    let allowed = said("chat.update", "allowed by Ann");
    // The notification, then the restart: the row that says it was posted never got saved.
    let id = job("slack.need", json!({ "needId": "n1" })).await;
    crate::api::actions::runner::run_job(&api, &id)
        .await
        .expect("run");
    assert_eq!(said("chat.postMessage", "Approve the Acme play"), 1);
    sqlx::query("delete from slack_need_posts")
        .execute(&db)
        .await
        .expect("not saved");
    sqlx::query("update jobs set state = 'queued', done_at = null where id::text = $1")
        .bind(&id)
        .execute(&db)
        .await
        .expect("again");
    crate::api::actions::runner::run_job(&api, &id)
        .await
        .expect("run again");
    let posts = said("chat.postMessage", "Approve the Acme play");
    crate::slack::set_test_base(None);
    assert_eq!(
        (posts, allowed),
        (1, 1),
        "(times the notification was posted, times the ask was allowed)"
    );
}

/// + 069: a Work notification posted, its record lost, one of its facts then forgotten: the same job run again
/// posts nothing.
#[tokio::test]
async fn a_forget_never_posts_a_notification_again() {
    let _one = ONE.lock().await;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let seen: Seen = Arc::default();
    let l = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = l.local_addr().expect("addr");
    let fake = Router::new().fallback(slack_api).with_state(seen.clone());
    tokio::spawn(async move {
        let _ = axum::serve(l, fake).await;
    });
    crate::slack::set_test_base(Some(&format!("http://{addr}")));
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Mailco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    for sql in [
        "insert into slack_installs (team_id, company_id, team_name, post_channel) values ('T1', $1::uuid, 'Mailco HQ', 'C1')",
        "insert into client_secrets (workspace_id, name, value) values ($1::uuid, 'slack.bot_token', 'xoxb-test-token')",
        "insert into needs_attention (company_id, id, agent, grp, title, sub) values ($1::uuid, 'n1', 'abm', 'needs', 'Approve the Acme play', 'Tallyspring acquisition talks moved on.')",
    ] {
        sqlx::query(sql).bind(&co).execute(&db).await.expect(sql);
    }
    let api = crate::api::Api::from_env(db.clone());
    let id: String = sqlx::query_scalar("insert into jobs (company_id, kind, why, input, state) values ($1::uuid, 'slack.need', 'event', '{\"needId\": \"n1\"}', 'queued') returning id::text")
        .bind(&co).fetch_one(&db).await.expect("job");
    for turn in 0..2 {
        crate::api::actions::runner::run_job(&api, &id)
            .await
            .expect("run");
        // The brief, posted by its day, the same way.
        crate::slack::share(
            &db,
            &co,
            "brief:2026-12-27",
            "chief",
            "*Morning brief*\n2 replies today.\nTallyspring acquisition talks moved on.",
            None,
        )
        .await
        .expect("share");
        if turn == 0 {
            for sql in [
                "delete from slack_need_posts where company_id = $1::uuid",
                "update jobs set state = 'queued', done_at = null where company_id = $1::uuid",
                "insert into memory_notes (company_id, text, kind, forgotten_at) values ($1::uuid, 'Mailco is in acquisition talks with Tallyspring', 'fact', now())",
            ] {
                sqlx::query(sql).bind(&co).execute(&db).await.expect(sql);
            }
        }
    }
    crate::slack::set_test_base(None);
    let posts: Vec<String> = seen
        .lock()
        .expect("lock")
        .iter()
        .filter(|(m, _)| m == "chat.postMessage")
        .map(|(_, b)| b["text"].as_str().unwrap_or("").to_owned())
        .collect();
    assert_eq!(posts.len(), 2, "one notification, one brief: {posts:?}");
}
