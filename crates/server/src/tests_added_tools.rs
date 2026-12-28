//! Add a tool on real Postgres, with fake MCP servers on this machine (HTTP and a local command): add →
//! list its tools with read/change labels → a read tool runs in chat → a change asks first and runs only after a yes
//! → every call logged. Keys never come back to the screen; an agent that's switched off isn't offered the tool; a
//! local command is refused outside the Mac app.
use axum::{
    Router,
    body::{Body, Bytes},
    extract::State,
    http::{HeaderMap, Request, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_auth::member::Auth;
use gtm_connections::mcp;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

use crate::api::actions::added_tools::{self as AT, Turn, TurnAt};

const KEY: &str = "fake-mcp-key-0123456789";
type Seen = Arc<Mutex<Vec<(String, Value)>>>;
/// Reaching a server on this machine is one setting for the whole process: one test here at a time.
static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The fake server: streamable HTTP, a session id, tools/list answered as an event stream, the rest as JSON.
async fn fake_mcp(State(seen): State<Seen>, h: HeaderMap, body: Bytes) -> Response {
    if h.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) != Some(&format!("Bearer {KEY}"))
    {
        return (StatusCode::UNAUTHORIZED, "no").into_response();
    }
    let m: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let method = m["method"].as_str().unwrap_or("").to_owned();
    if m.get("id").is_none() {
        return StatusCode::ACCEPTED.into_response();
    }
    if method != "initialize"
        && h.get("mcp-session-id").and_then(|v| v.to_str().ok()) != Some("s-1")
    {
        return (StatusCode::BAD_REQUEST, "no session").into_response();
    }
    seen.lock()
        .expect("lock")
        .push((method.clone(), m["params"].clone()));
    let id = m["id"].clone();
    let result = match method.as_str() {
        "initialize" => json!({ "protocolVersion": "2025-06-18", "capabilities": { "tools": {} }, "serverInfo": { "name": "fake" } }),
        "tools/list" => {
            let r = json!({ "jsonrpc": "2.0", "id": id, "result": { "tools": [
                { "name": "list_campaigns", "description": "Your campaigns", "annotations": { "readOnlyHint": true }, "inputSchema": { "type": "object" } },
                { "name": "create_campaign", "description": "Make a campaign", "inputSchema": { "type": "object", "properties": { "name": { "type": "string" } } } },
                { "name": "get_and_pause", "description": "x", "annotations": { "destructiveHint": true }, "inputSchema": { "type": "object" } },
            ] } });
            return ([(header::CONTENT_TYPE, "text/event-stream"), (header::HeaderName::from_static("mcp-session-id"), "s-1")], format!("event: message\ndata: {r}\n\n")).into_response();
        }
        "tools/call" => match m["params"]["name"].as_str() {
            Some("list_campaigns") => json!({ "content": [{ "type": "text", "text": "3 campaigns: Legal ops Q1, CFOs, Renewals" }] }),
            Some("create_campaign") => json!({ "content": [{ "type": "text", "text": format!("Created {}", m["params"]["arguments"]["name"].as_str().unwrap_or("?")) }] }),
            _ => json!({ "content": [{ "type": "text", "text": "no such tool" }], "isError": true }),
        },
        _ => return axum::Json(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "unknown" } })).into_response(),
    };
    (
        [(header::HeaderName::from_static("mcp-session-id"), "s-1")],
        axum::Json(json!({ "jsonrpc": "2.0", "id": id, "result": result })),
    )
        .into_response()
}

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

type Asked = Arc<Mutex<Vec<String>>>;
type Reply = std::future::Ready<Result<String, String>>;
/// The company AI, scripted: picks then answers.
fn scripted(replies: Vec<&'static str>) -> (Asked, impl Fn(String, String) -> Reply) {
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let left = Arc::new(Mutex::new(replies.into_iter().rev().collect::<Vec<_>>()));
    let a = asked.clone();
    (asked, move |system: String, prompt: String| {
        a.lock()
            .expect("lock")
            .push(format!("{system}\n---\n{prompt}"));
        std::future::ready(
            left.lock()
                .expect("lock")
                .pop()
                .map(str::to_owned)
                .ok_or_else(|| "no more".to_owned()),
        )
    })
}

#[tokio::test]
async fn add_a_tool_read_freely_change_after_yes() {
    let _one = ONE.lock().await;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    mcp::allow_local_for_tests(true);
    let seen: Seen = Arc::default();
    let l = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = l.local_addr().expect("addr");
    let fake = Router::new()
        .route("/mcp", axum::routing::post(fake_mcp))
        .with_state(seen.clone());
    tokio::spawn(async move {
        let _ = axum::serve(l, fake).await;
    });
    let url = format!("http://{addr}/mcp");
    let methods = || {
        seen.lock()
            .expect("lock")
            .iter()
            .map(|(m, p)| format!("{m}:{}", p["name"].as_str().unwrap_or("")))
            .collect::<Vec<_>>()
    };

    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Toolco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, "ann@toolco.example", "Ann Owner")
        .await
        .expect("ann");
    let vic = gtm_auth::own::user_by_email(&db, "vic@toolco.example", "Vic Viewer")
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

    // Test connection with a wrong key: plain words, nothing saved.
    let (s, r) = post(
        &app,
        "tools.test",
        json!({ "name": "Acme", "url": url, "key": "wrong-key" }),
        &ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(r["ok"], false);
    assert!(
        r["error"]
            .as_str()
            .unwrap_or("")
            .contains("said no to the key"),
        "{r}"
    );
    // The right key: its tools, each labelled (a read only when the server says so).
    let (_, r) = post(
        &app,
        "tools.test",
        json!({ "name": "Acme", "url": url, "key": KEY }),
        &ca,
    )
    .await;
    assert_eq!(r["ok"], true, "{r}");
    let kinds: Vec<(String, String)> = r["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .map(|t| {
            (
                t["name"].as_str().unwrap_or("").to_owned(),
                t["kind"].as_str().unwrap_or("").to_owned(),
            )
        })
        .collect();
    assert_eq!(
        kinds,
        vec![
            ("list_campaigns".into(), "read".into()),
            ("create_campaign".into(), "change".into()),
            ("get_and_pause".into(), "change".into())
        ]
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("select count(*) from added_tools")
            .fetch_one(&db)
            .await
            .expect("n"),
        0
    );

    // A viewer can't add one; the owner can, for Outbound only.
    let (s, _) = post(
        &app,
        "tools.add",
        json!({ "name": "Acme", "url": url, "key": KEY, "agents": ["outbound"] }),
        &cv,
    )
    .await;
    assert_ne!(s, StatusCode::OK);
    let (s, r) = post(
        &app,
        "tools.add",
        json!({ "name": "Acme", "url": url, "key": KEY, "agents": ["outbound", "nonsense"] }),
        &ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let tool_id = r["tool"]["id"].as_str().expect("id").to_owned();
    assert_eq!(r["tool"]["agents"], json!(["outbound"]));
    assert_eq!(r["tool"]["headers"], json!(["Authorization"]));
    assert!(!r.to_string().contains(KEY));
    let (_, r) = post(
        &app,
        "tools.add",
        json!({ "name": "Acme", "url": url, "key": KEY }),
        &ca,
    )
    .await;
    assert_eq!(r["error"], "You already have a tool called Acme");
    // Kept sealed, and never in what the screen reads (a viewer included).
    let stored: String = sqlx::query_scalar("select value from client_secrets where name = $1")
        .bind(format!("mcp:{tool_id}"))
        .fetch_one(&db)
        .await
        .expect("secret");
    assert!(!stored.contains(KEY));
    let (s, r) = post(&app, "tools.added", json!({}), &cv).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert!(!r.to_string().contains(KEY));
    assert_eq!(r["tools"][0]["tools"].as_array().map(Vec::len), Some(3));

    // In chat: Outbound reads freely.
    let at = |agent: &'static str, ask: &'static str, ask_id: Option<String>| (agent, ask, ask_id);
    let turn = |a: (&'static str, &'static str, Option<String>), replies: Vec<&'static str>| {
        let (db, co) = (db.clone(), co.clone());
        async move {
            let (asked, decide) = scripted(replies);
            let t = TurnAt {
                db: &db,
                company: &co,
                agent: a.0,
                agent_name: "Outbound",
                ask: a.1,
                user: None,
                ask_id: a.2.as_deref(),
                chat_id: None,
            };
            let out = AT::chat_turn(&t, decide).await.expect("turn");
            let n = asked.lock().expect("lock").len();
            (out, n, asked.lock().expect("lock").clone())
        }
    };
    let (out, n, asked) = turn(
        at("outbound", "How many campaigns do we have?", None),
        vec![r#"{"use": "T1", "args": {}}"#, "You have 3 campaigns."],
    )
    .await;
    assert_eq!(
        out,
        Some(Turn::Answer(
            "You have 3 campaigns.\n\nUsed Acme › list_campaigns".into()
        ))
    );
    assert_eq!(n, 2);
    assert!(
        asked[0].contains("T2: Acme › create_campaign (change)"),
        "{}",
        asked[0]
    );
    assert!(asked[1].contains("3 campaigns: Legal ops Q1"));
    assert!(methods().contains(&"tools/call:list_campaigns".to_owned()));
    // Switched off for Search: not offered, the AI isn't even asked.
    let (out, n, _) = turn(at("search", "How many campaigns?", None), vec![]).await;
    assert_eq!((out, n), (None, 0));
    // Nothing fits: the chat answers as before.
    let (out, _, _) = turn(at("outbound", "Hi", None), vec![r#"{"use": null}"#]).await;
    assert_eq!(out, None);

    // A change asks first: nothing runs until a yes.
    let job: String = sqlx::query_scalar("insert into jobs (company_id, kind, why, input, state, created_by) values ($1::uuid, 'chief.ask', 'asked', '{\"agent\":\"outbound\",\"via\":\"server\"}'::jsonb, 'running', $2::uuid) returning id::text")
        .bind(&co).bind(&ann.id).fetch_one(&db).await.expect("job");
    let (out, _, _) = turn(
        at(
            "outbound",
            "Make a campaign called Q2 CFOs",
            Some(job.clone()),
        ),
        vec![r#"{"use": "T2", "args": {"name": "Q2 CFOs"}}"#],
    )
    .await;
    let Some(Turn::Asked {
        call_id,
        title,
        line,
        ..
    }) = out
    else {
        panic!("expected an ask, got {out:?}")
    };
    assert_eq!(
        (title.as_str(), line.as_str()),
        ("Run create_campaign in Acme", "name: Q2 CFOs")
    );
    assert!(!methods().contains(&"tools/call:create_campaign".to_owned()));
    // The ask job ends as the runner leaves it (text + approve), then the yes.
    sqlx::query("update jobs set state = 'done', progress = $2 where id = $1::uuid")
        .bind(&job)
        .bind(
            json!({ "text": "I can do that.", "approve": { "callId": call_id, "state": "asked" } }),
        )
        .execute(&db)
        .await
        .expect("done");
    let (s, _) = post(&app, "tools.runCall", json!({ "callId": call_id }), &cv).await;
    assert_ne!(s, StatusCode::OK, "a viewer can't approve");
    let (s, r) = post(&app, "tools.runCall", json!({ "callId": call_id }), &ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(r["result"], "Created Q2 CFOs");
    assert!(methods().contains(&"tools/call:create_campaign".to_owned()));
    let p: Value = sqlx::query_scalar("select progress from jobs where id = $1::uuid")
        .bind(&job)
        .fetch_one(&db)
        .await
        .expect("p");
    assert_eq!(p["approve"]["state"], "done");
    assert!(
        p["text"]
            .as_str()
            .unwrap_or("")
            .ends_with("Done in Acme › create_campaign: Created Q2 CFOs"),
        "{p}"
    );
    let (_, r) = post(&app, "tools.runCall", json!({ "callId": call_id }), &ca).await;
    assert_eq!(r["error"], "Already decided: done");
    // The chat's list shows the card's state.
    let asks = gtm_areas::b::chief::asks(
        &db,
        &gtm_areas::b::CompanySession {
            user: ann.clone(),
            company_id: co.clone(),
            role: gtm_areas::b::Role::Owner,
            session_id: None,
        },
        &Default::default(),
    )
    .await
    .expect("asks");
    assert_eq!(asks["rows"][0]["approve"]["state"], "done", "{asks}");

    // Not now: declined, never run.
    let (out, _, _) = turn(
        at("outbound", "Make a campaign called Nope", None),
        vec![r#"{"use": "T2", "args": {"name": "Nope"}}"#],
    )
    .await;
    let Some(Turn::Asked { call_id: c2, .. }) = out else {
        panic!("ask")
    };
    let (s, _) = post(&app, "tools.declineCall", json!({ "callId": c2 }), &ca).await;
    assert_eq!(s, StatusCode::OK);
    let (_, r) = post(&app, "tools.runCall", json!({ "callId": c2 }), &ca).await;
    assert_eq!(r["error"], "Already decided: declined");

    // Flip a label: the agent is then offered it as a read.
    let (s, _) = post(
        &app,
        "tools.setKind",
        json!({ "id": tool_id, "tool": "create_campaign", "kind": "read" }),
        &ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let (_, r) = post(&app, "tools.added", json!({}), &ca).await;
    let ct = r["tools"][0]["tools"]
        .as_array()
        .expect("t")
        .iter()
        .find(|t| t["name"] == "create_campaign")
        .cloned()
        .expect("ct");
    assert_eq!(
        (ct["kind"].as_str(), ct["flipped"].as_bool()),
        (Some("read"), Some(true))
    );
    // A fresh test keeps the flip.
    let (_, r) = post(&app, "tools.test", json!({ "id": tool_id }), &ca).await;
    assert_eq!(r["ok"], true);
    let (_, r) = post(&app, "tools.added", json!({}), &ca).await;
    assert_eq!(r["tools"][0]["tools"][1]["kind"], "read");
    // Switch it on for Search too.
    let (s, _) = post(
        &app,
        "tools.setAgents",
        json!({ "id": tool_id, "agents": ["outbound", "search"] }),
        &ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let (out, _, _) = turn(
        at("search", "How many campaigns?", None),
        vec![r#"{"use": "T1"}"#, "Three."],
    )
    .await;
    assert!(matches!(out, Some(Turn::Answer(ref t)) if t.starts_with("Three.")));

    // Every call is in the log: which tool, which agent, the outcome.
    let log: Vec<(String, String, String, String)> = sqlx::query_as("select tool, agent, kind, state from added_tool_calls where company_id = $1::uuid order by created_at")
        .bind(&co).fetch_all(&db).await.expect("log");
    assert_eq!(
        log,
        vec![
            (
                "list_campaigns".into(),
                "outbound".into(),
                "read".into(),
                "done".into()
            ),
            (
                "create_campaign".into(),
                "outbound".into(),
                "change".into(),
                "done".into()
            ),
            (
                "create_campaign".into(),
                "outbound".into(),
                "change".into(),
                "declined".into()
            ),
            (
                "list_campaigns".into(),
                "search".into(),
                "read".into(),
                "done".into()
            ),
        ]
    );

    // A local command: refused outside the Mac app; in it, listed over stdio.
    mcp::allow_stdio_for_tests(false);
    let (_, r) = post(
        &app,
        "tools.test",
        json!({ "name": "Local", "command": "python3 server.py" }),
        &ca,
    )
    .await;
    assert_eq!(
        r["error"],
        "A tool that runs on this computer works only in the Mac app."
    );
    let py = std::process::Command::new("python3")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success());
    if py {
        let dir = std::env::temp_dir().join(format!("fake-mcp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let script = dir.join("server.py");
        std::fs::write(&script, STDIO_SERVER).expect("script");
        mcp::allow_stdio_for_tests(true);
        let (_, r) = post(&app, "tools.add", json!({ "name": "Local", "command": format!("python3 \"{}\"", script.display()), "env": [{ "name": "GREETING", "value": "hi-secret" }], "agents": ["chief"] }), &ca).await;
        assert_eq!(r["tool"]["tools"][0]["name"], "search_notes", "{r}");
        assert_eq!(r["tool"]["env"], json!(["GREETING"]));
        let (out, _, _) = turn(
            at("chief", "Find my notes", None),
            vec![r#"{"use": "T1", "args": {"q": "x"}}"#, "Found one."],
        )
        .await;
        assert!(
            matches!(out, Some(Turn::Answer(ref t)) if t.contains("Used Local › search_notes")),
            "{out:?}"
        );
        let res: Option<String> =
            sqlx::query_scalar("select result from added_tool_calls where tool = 'search_notes'")
                .fetch_one(&db)
                .await
                .expect("r");
        assert_eq!(res.as_deref(), Some("note for hi-secret"));
        mcp::allow_stdio_for_tests(false);
        let _ = std::fs::remove_dir_all(dir);
    } else {
        eprintln!("stdio part skipped: no python3");
    }

    // Remove: gone, and its sealed key with it.
    let (s, _) = post(&app, "tools.remove", json!({ "id": tool_id }), &ca).await;
    assert_eq!(s, StatusCode::OK);
    let left: i64 = sqlx::query_scalar("select count(*) from client_secrets where name = $1")
        .bind(format!("mcp:{tool_id}"))
        .fetch_one(&db)
        .await
        .expect("n");
    assert_eq!(left, 0);
    mcp::allow_local_for_tests(false);
}

/// #18: an added tool made the campaign and its answer never came (a timeout at its gateway). It isn't called a
/// plain failure, and the same change asked for and allowed again doesn't run a second time. Uses only what the app had
/// before the fix, so it runs on the old code too, where it fails.
#[tokio::test]
async fn f18_a_lost_answer_is_not_a_failure() {
    use wiremock::{Mock, MockServer, ResponseTemplate, matchers::any};
    let _one = ONE.lock().await;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    mcp::allow_local_for_tests(true);
    let net = MockServer::start().await;
    Mock::given(any())
        .respond_with(|r: &wiremock::Request| {
            let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
            let result = match b["method"].as_str() {
                Some("initialize") => json!({ "protocolVersion": "2025-06-18", "capabilities": { "tools": {} }, "serverInfo": { "name": "fake" } }),
                Some("tools/list") => json!({ "tools": [{ "name": "create_campaign", "inputSchema": { "type": "object" } }] }),
                Some("tools/call") => return ResponseTemplate::new(504).set_body_string("gateway timeout"),
                _ => return ResponseTemplate::new(202),
            };
            ResponseTemplate::new(200).set_body_json(json!({ "jsonrpc": "2.0", "id": b["id"], "result": result }))
        })
        .mount(&net)
        .await;
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Toolco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, "ann@toolco.example", "Ann Owner")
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
    let (_, r) = post(
        &app,
        "tools.add",
        json!({ "name": "Acme", "url": format!("{}/mcp", net.uri()), "agents": ["outbound"] }),
        &ca,
    )
    .await;
    assert!(r["tool"]["id"].is_string(), "{r}");
    let mut states = vec![];
    for _ in 0..2 {
        let (_, decide) = scripted(vec![r#"{"use": "T1", "args": {"name": "Q2 CFOs"}}"#]);
        let t = TurnAt {
            db: &db,
            company: &co,
            agent: "outbound",
            agent_name: "Outbound",
            ask: "Make a campaign called Q2 CFOs",
            user: None,
            ask_id: None,
            chat_id: None,
        };
        let Some(Turn::Asked { call_id, .. }) = AT::chat_turn(&t, decide).await.expect("turn")
        else {
            panic!("expected an ask")
        };
        post(&app, "tools.runCall", json!({ "callId": call_id }), &ca).await;
        states.push(
            sqlx::query_scalar::<_, String>(
                "select state from added_tool_calls where id::text = $1",
            )
            .bind(&call_id)
            .fetch_one(&db)
            .await
            .expect("state"),
        );
    }
    mcp::allow_local_for_tests(false);
    let ran = net
        .received_requests()
        .await
        .expect("requests")
        .iter()
        .filter(|r| {
            serde_json::from_slice::<Value>(&r.body).is_ok_and(|b| b["method"] == "tools/call")
        })
        .count();
    assert_eq!(
        (ran, states[0].as_str()),
        (1, "unknown"),
        "(times it ran, what the first one is called)"
    );
}

/// A local tool over stdio: one read tool that answers with an environment value it was given.
const STDIO_SERVER: &str = r#"
import sys, json, os
for line in sys.stdin:
    m = json.loads(line)
    if "id" not in m:
        continue
    meth = m["method"]
    if meth == "initialize":
        r = {"protocolVersion": "2025-06-18", "capabilities": {"tools": {}}, "serverInfo": {"name": "local"}}
    elif meth == "tools/list":
        r = {"tools": [{"name": "search_notes", "description": "Search notes", "annotations": {"readOnlyHint": True}, "inputSchema": {"type": "object"}}]}
    elif meth == "tools/call":
        r = {"content": [{"type": "text", "text": "note for " + os.environ.get("GREETING", "?")}]}
    else:
        print(json.dumps({"jsonrpc": "2.0", "id": m["id"], "error": {"code": -32601, "message": "unknown"}}), flush=True)
        continue
    print("log line the client should skip", flush=True)
    print(json.dumps({"jsonrpc": "2.0", "id": m["id"], "result": r}), flush=True)
"#;

// ---- the Mac app: the chat answered by the person's own AI through the app's AI bridge --------------------------------

const DESKTOP_CHILD: &str = "GTM_ADDED_TOOLS_DESKTOP_CHILD";

/// The Mac app's AI bridge (the person's Claude Code / Codex behind AI_BASE_URL): picks a tool, then answers from it.
async fn fake_bridge(State(seen): State<Seen>, body: Bytes) -> Response {
    let b: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let all: String = b["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["content"].as_str())
        .collect::<Vec<_>>()
        .join("\n");
    seen.lock()
        .expect("lock")
        .push(("bridge".into(), json!(all)));
    let reply = if all.contains("The team added these tools for you") {
        if all.contains("How many campaigns") {
            r#"{"use": "T1", "args": {}}"#
        } else if all.contains("Make a campaign") {
            r#"{"use": "T2", "args": {"name": "Q2 CFOs"}}"#
        } else {
            r#"{"use": null}"#
        }
    } else if all.contains("from what the tool gave back") {
        "You have 3 campaigns."
    } else {
        "A plain answer."
    };
    axum::Json(json!({ "choices": [{ "message": { "role": "assistant", "content": reply }, "finish_reason": "stop" }] })).into_response()
}

/// Runs [`desktop_child`] in a copy of this binary as the Mac app runs the server (GTM_DESKTOP=1, the AI bridge set),
/// with a fake bridge served from here (a test can't set its own process's environment).
#[tokio::test(flavor = "multi_thread")]
async fn desktop_chat_uses_added_tools() {
    if std::env::var(DESKTOP_CHILD).is_ok() {
        return;
    }
    if std::env::var("PG_BIN").map_or(true, |p| p.is_empty()) {
        eprintln!("skipped: no Postgres");
        return;
    }
    let seen: Seen = Arc::default();
    let l = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = l.local_addr().expect("addr");
    let bridge = Router::new()
        .route("/v1/chat/completions", axum::routing::post(fake_bridge))
        .with_state(seen.clone());
    tokio::spawn(async move {
        let _ = axum::serve(l, bridge).await;
    });
    let exe = std::env::current_exe().expect("test binary");
    let out = tokio::task::spawn_blocking(move || {
        let mut c = std::process::Command::new(exe);
        c.args([
            "tests_added_tools::desktop_child",
            "--exact",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(DESKTOP_CHILD, "1")
        .env("GTM_DESKTOP", "1")
        .env("AI_BASE_URL", format!("http://{addr}/v1"))
        .env("AI_API_KEY", "bridge-token")
        .env("AI_MODEL", "your-ai");
        for k in [
            "APP_MODE",
            "AI_SHARED",
            "ANTHROPIC_API_KEY",
            "OPENAI_API_KEY",
            "OPENROUTER_API_KEY",
        ] {
            c.env_remove(k);
        }
        c.output().expect("run the desktop copy")
    })
    .await
    .expect("join");
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.status.success() && text.contains("1 passed"),
        "the desktop copy failed:\n{text}"
    );
    // The person's own AI did the picking and the answering.
    let asked = seen.lock().expect("lock").len();
    // The search ask only (the app's own tools offered, one turn): no side script asks the AI which added tool to use.
    assert_eq!(asked, 1, "the bridge was asked {asked} times");
    assert!(
        seen.lock()
            .expect("lock")
            .iter()
            .any(|(m, p)| m == "bridge" && p.as_str().unwrap_or("").contains("search_console")),
        "the bridge was offered the app's tools"
    );
}

#[tokio::test]
#[ignore = "run by desktop_chat_uses_added_tools in a copy started as the Mac app"]
async fn desktop_child() {
    if std::env::var(DESKTOP_CHILD).is_err() {
        return;
    }
    assert!(mcp::desktop());
    let pg = gtm_db::testing::TempPg::start()
        .await
        .expect("PG_BIN must start real Postgres");
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let seen: Seen = Arc::default();
    let l = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = l.local_addr().expect("addr");
    let fake = Router::new()
        .route("/mcp", axum::routing::post(fake_mcp))
        .with_state(seen.clone());
    tokio::spawn(async move {
        let _ = axum::serve(l, fake).await;
    });
    let url = format!("http://{addr}/mcp");
    let called = |tool: &str| {
        seen.lock()
            .expect("lock")
            .iter()
            .any(|(m, p)| m == "tools/call" && p["name"] == json!(tool))
    };

    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Macco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, "ann@macco.example", "Ann Owner")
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
    let app = crate::api::routes(api.clone(), true);
    // On the Mac, a tool on this computer's network is fine.
    let (_, r) = post(
        &app,
        "tools.add",
        json!({ "name": "Acme", "url": url, "key": KEY, "agents": ["outbound"] }),
        &ca,
    )
    .await;
    assert_eq!(r["ok"], true, "{r}");

    let ask = |agent: &'static str, text: &'static str| {
        let (app, ca) = (app.clone(), ca.clone());
        async move {
            post(
                &app,
                "chief.ask",
                json!({ "agent": agent, "ask": text, "via": "desktop" }),
                &ca,
            )
            .await
            .1
        }
    };
    let progress = |id: String| {
        let db = db.clone();
        async move {
            sqlx::query_scalar::<_, Value>("select progress from jobs where id = $1::uuid")
                .bind(id)
                .fetch_one(&db)
                .await
                .expect("p")
        }
    };

    // An agent without added tools: answered on the server too, through the person's own AI, with the app's own
    // tools offered (the bridge sees them in the prompt).
    let r = ask("search", "What should I write next?").await;
    assert_eq!(r["via"], "server", "{r}");
    let id = r["id"].as_str().expect("id").to_owned();
    crate::api::actions::runner::run_job(&api, &id)
        .await
        .expect("run");
    let p = progress(id).await;
    assert_eq!(p["text"], "A plain answer.", "{p}");

    // Outbound has added tools: they are in the same conversation as the app's own (a side script used to pick
    // one from the last message and answer in its place), each with its whole schema; the AI picks and combines them.
    use crate::api::actions::{added_tools, chat_mcp};
    let on = added_tools::offered(&db, &co, "outbound").await;
    assert!(added_tools::offered(&db, &co, "search").await.is_empty());
    let named = |end: &str| {
        let o = on.iter().find(|o| o.name.ends_with(end)).expect("offered");
        let l = o.listed();
        assert!(o.name.len() <= 53 && l["inputSchema"].is_object(), "{l}");
        o.name.clone()
    };
    let (list, create) = (named("list_campaigns"), named("create_campaign"));
    let job: String = sqlx::query_scalar("insert into jobs (company_id, kind, why, input, state, created_by) values ($1::uuid, 'chief.ask', 'asked', '{\"agent\":\"outbound\",\"via\":\"server\"}'::jsonb, 'running', $2::uuid) returning id::text")
        .bind(&co).bind(&ann.id).fetch_one(&db).await.expect("job");
    let g = chat_mcp::Grant {
        company: co.clone(),
        user: ann.id.clone(),
        agent: "outbound".into(),
        agent_name: "Outbound".into(),
        ask: "How many campaigns, and make one called Q2 CFOs".into(),
        ask_job: job.clone(),
        asked: Default::default(),
        fence: None,
        replay_root: job.clone(),
    };
    let r = chat_mcp::call(&api, &g, &list, &json!({})).await;
    assert!(
        r["isError"].is_null() && r.to_string().contains("3 campaigns"),
        "{r}"
    );
    assert!(called("list_campaigns"));

    // A change asks first, on the same Approve card as everything else, then runs after the yes and says what came back.
    let r = chat_mcp::call(&api, &g, &create, &json!({ "name": "Q2 CFOs" })).await;
    assert!(r.to_string().contains("Nothing has run yet"), "{r}");
    assert!(!called("create_campaign"));
    let p = progress(job.clone()).await;
    assert_eq!(p["approve"]["state"], "asked", "{p}");
    let card = p["approve"]["callId"].as_str().expect("card").to_owned();
    sqlx::query("update jobs set state = 'done' where id::text = $1")
        .bind(&job)
        .execute(&db)
        .await
        .expect("done");
    let (s, r) = post(&app, "chief.runCall", json!({ "callId": card }), &ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert!(called("create_campaign"));
    let p = progress(job).await;
    assert_eq!(p["approve"]["state"], "done", "{p}");
    assert!(p["text"].as_str().unwrap_or("").contains("Done: "), "{p}");

    // Switched off since: a tool the AI still remembers isn't there any more.
    let tool = on[0].server.id.clone();
    let (_, r) = post(
        &app,
        "tools.setAgents",
        json!({ "id": tool, "agents": ["search"] }),
        &ca,
    )
    .await;
    assert_eq!(r["ok"], true, "{r}");
    let r = chat_mcp::call(&api, &g, &list, &json!({})).await;
    assert_eq!(r["isError"], true, "{r}");
}

/// A tool whose server gives no read-only label always asks, whatever its name (get_, list_, search_), also one saved as
/// a read before this rule; a person's own label still counts, and a yes sends exactly what was asked, whatever was forgotten since.
#[tokio::test]
async fn unlabelled_tools_always_ask() {
    use wiremock::{Mock, MockServer, ResponseTemplate, matchers::any};
    let _one = ONE.lock().await;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    mcp::allow_local_for_tests(true);
    let net = MockServer::start().await;
    Mock::given(any())
        .respond_with(|r: &wiremock::Request| {
            let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
            let t = |n: &str| json!({ "name": n, "inputSchema": { "type": "object" } });
            let result = match b["method"].as_str() {
                Some("initialize") => json!({ "protocolVersion": "2025-06-18", "capabilities": { "tools": {} }, "serverInfo": { "name": "fake" } }),
                Some("tools/list") => json!({ "tools": [t("get_leads"), t("list_leads"), t("search_leads")] }),
                Some("tools/call") => json!({ "content": [{ "type": "text", "text": "ok" }] }),
                _ => return ResponseTemplate::new(202),
            };
            ResponseTemplate::new(200).set_body_json(json!({ "jsonrpc": "2.0", "id": b["id"], "result": result }))
        })
        .mount(&net)
        .await;
    let calls = || async {
        net.received_requests()
            .await
            .expect("requests")
            .iter()
            .filter_map(|r| serde_json::from_slice::<Value>(&r.body).ok())
            .filter(|b| b["method"] == "tools/call")
            .map(|b| b["params"].clone())
            .collect::<Vec<_>>()
    };
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Toolco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, "ann@toolco.example", "Ann Owner")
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
    let (_, r) = post(
        &app,
        "tools.add",
        json!({ "name": "Acme", "url": format!("{}/mcp", net.uri()), "agents": ["outbound"] }),
        &ca,
    )
    .await;
    let id = r["tool"]["id"].as_str().expect("id").to_owned();
    let turn = |pick: &'static str| {
        let (db, co) = (db.clone(), co.clone());
        async move {
            let (_, decide) = scripted(vec![pick, "Two leads."]);
            let t = TurnAt {
                db: &db,
                company: &co,
                agent: "outbound",
                agent_name: "Outbound",
                ask: "Show my leads",
                user: None,
                ask_id: None,
                chat_id: None,
            };
            AT::chat_turn(&t, decide).await.expect("turn")
        }
    };
    for pick in [r#"{"use": "T1"}"#, r#"{"use": "T2"}"#, r#"{"use": "T3"}"#] {
        assert!(
            matches!(turn(pick).await, Some(Turn::Asked { .. })),
            "{pick}"
        );
    }
    // Saved as the app saved them before: a read, guessed from the name.
    sqlx::query("update added_tools set tools = (select jsonb_agg((t - 'readOnly') || '{\"kind\": \"read\", \"auto\": \"read\"}') from jsonb_array_elements(tools) t)")
        .execute(&db).await.expect("old rows");
    assert!(matches!(
        turn(r#"{"use": "T1"}"#).await,
        Some(Turn::Asked { .. })
    ));
    assert!(calls().await.is_empty(), "one ran without a yes");
    // A yes runs it as it was asked, also when something in it was forgotten since.
    let Some(Turn::Asked { call_id, .. }) =
        turn(r#"{"use": "T3", "args": {"query": "CFOs. Tallyspring acquisition talks."}}"#).await
    else {
        panic!("expected an ask")
    };
    sqlx::query("insert into memory_notes (company_id, text, kind, forgotten_at) values ($1::uuid, 'Toolco is in acquisition talks with Tallyspring', 'fact', now())")
        .bind(&co).execute(&db).await.expect("forgotten");
    let (_, r) = post(&app, "tools.runCall", json!({ "callId": call_id }), &ca).await;
    assert_eq!(r["result"], "ok", "{r}");
    assert_eq!(
        calls().await[0]["arguments"],
        json!({ "query": "CFOs. Tallyspring acquisition talks." })
    );
    // The person says this one only reads.
    post(
        &app,
        "tools.setKind",
        json!({ "id": id, "tool": "list_leads", "kind": "read" }),
        &ca,
    )
    .await;
    assert!(matches!(
        turn(r#"{"use": "T2"}"#).await,
        Some(Turn::Answer(_))
    ));
    mcp::allow_local_for_tests(false);
}
