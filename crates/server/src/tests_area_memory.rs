//! Private stays private (team chats), and forgetting leaves the company's own
//! records and other people's running answers alone.
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use gtm_auth::member::Auth;
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;

use crate::api::actions::chat_tools::script;

const SECRET: &str = "Brightloom is in acquisition talks with Tallyspring";

struct W {
    db: gtm_db::PgPool,
    co: String,
    ann: String,
    cookie: String,
    api: crate::api::Api,
    app: Router,
    _pg: gtm_db::testing::TempPg,
}

async fn world(name: &str) -> Option<W> {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ($1) returning id::text")
            .bind(name)
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, "ann@brightloom.example", "Ann Owner")
        .await
        .expect("ann");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(&ann.id)
        .bind(&co)
        .execute(&db)
        .await
        .expect("role");
    let cookie = format!(
        "gtm_sid={}",
        gtm_auth::own::start_session(&db, &ann.id)
            .await
            .expect("sid")
    );
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    let app = crate::api::routes(api.clone(), true);
    Some(W {
        db,
        co,
        ann: ann.id,
        cookie,
        api,
        app,
        _pg: pg,
    })
}

impl W {
    async fn send(&self, m: &str, uri: &str, body: Option<Value>) -> (StatusCode, Vec<u8>) {
        let mut b = Request::builder()
            .method(m)
            .uri(uri)
            .header("host", "app.test")
            .header(header::COOKIE, &self.cookie);
        if m != "GET" {
            b = b
                .header("origin", "http://app.test")
                .header("content-type", "application/json");
        }
        let r = self
            .app
            .clone()
            .oneshot(
                b.body(Body::from(body.map(|v| v.to_string()).unwrap_or_default()))
                    .expect("req"),
            )
            .await
            .expect("res");
        let st = r.status();
        let bytes = axum::body::to_bytes(r.into_body(), 1 << 22)
            .await
            .expect("body");
        (st, bytes.to_vec())
    }
    async fn act(&self, name: &str, b: Value) -> Value {
        let (st, body) = self.send("POST", &format!("/api/a/{name}"), Some(b)).await;
        let v: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        assert_eq!(st, StatusCode::OK, "{name}: {v}");
        v
    }
    /// A company note said, then forgotten from the Memory screen.
    async fn forget(&self, text: &str) {
        let src = gtm_areas::b::memory::Source {
            user: &self.ann,
            agent: "chief",
            chat: None,
        };
        let id = gtm_areas::b::memory::save_note(
            &self.db, &self.co, text, "fact", None, false, None, &src,
        )
        .await
        .expect("note")
        .expect("id");
        self.act("chief.memoryForget", json!({ "id": id })).await;
    }
}

/// #2: a team chat answer got the asker's personal notes and the titles of their private chats in its prompt, and the
/// whole team reads the answer.
#[tokio::test]
async fn area2_team_chats_never_get_one_persons_private_memory() {
    let Some(w) = world("Brightloom").await else {
        return;
    };
    let src = gtm_areas::b::memory::Source {
        user: &w.ann,
        agent: "chief",
        chat: None,
    };
    gtm_areas::b::memory::save_note(
        &w.db,
        &w.co,
        "I am interviewing at Orbitly next week",
        "fact",
        None,
        true,
        None,
        &src,
    )
    .await
    .expect("personal note");
    gtm_areas::b::memory::save_note(
        &w.db,
        &w.co,
        "We sell contract software to legal teams",
        "fact",
        None,
        false,
        None,
        &src,
    )
    .await
    .expect("company note");
    gtm_areas::b::memory::record_ask(
        &w.db,
        &w.co,
        &w.ann,
        "chief",
        "c-private",
        &json!([]),
        "Draft my resignation letter to Brightloom",
        None,
        None,
    )
    .await
    .expect("private chat");
    let chat = w
        .act(
            "frame.createTeamChat",
            json!({ "name": "Launch", "people": [], "agents": ["chief"] }),
        )
        .await;
    let chat_id = chat["id"].as_str().expect("chat id").to_owned();
    sqlx::query("insert into chat_messages (company_id, chat_id, id, author, text, thinking) values ($1::uuid, $2, 'm1', 'chief', '', true)")
        .bind(&w.co)
        .bind(&chat_id)
        .execute(&w.db)
        .await
        .expect("thinking");
    w.act(
        "frame.askInChat",
        json!({ "chatId": chat_id, "msgId": "m1", "agent": "chief", "ask": "What should we post this week?" }),
    )
    .await;
    let job: String = sqlx::query_scalar(
        "select id::text from jobs where company_id = $1::uuid and kind = 'chief.chatAnswer'",
    )
    .bind(&w.co)
    .fetch_one(&w.db)
    .await
    .expect("job");
    script::set(&w.co, &[r#"{"answer": "Post about contract reviews."}"#]);
    crate::api::actions::runner::run_job(&w.api, &job)
        .await
        .expect("run");
    let seen = script::seen(&w.co);
    assert!(!seen.is_empty(), "the AI wasn't asked");
    let all = seen
        .iter()
        .map(|(s, p)| format!("{s}\n{p}"))
        .collect::<Vec<_>>()
        .join("\n---\n");
    assert!(
        !all.contains("Orbitly"),
        "a personal note went to a team chat:\n{all}"
    );
    assert!(
        !all.contains("resignation"),
        "a private chat's title went to a team chat:\n{all}"
    );
    assert!(
        all.contains("contract software"),
        "company notes still go:\n{all}"
    );
}

///: forgetting never removes or changes the company's own records: tables, Work, the outside MCP, the ad
/// audience and Google Ads downloads. Not even when the forgotten notes can't be read.
#[tokio::test]
async fn forgetting_leaves_the_companys_records_alone() {
    let Some(w) = world("Brightloom").await else {
        return;
    };
    const ROW: &str = "We're launching Atlas in Boston on March 14";
    w.act(
        "search.addPrompts",
        json!({ "prompts": ["Best contract software in Boston", ROW] }),
    )
    .await;
    gtm_engine::tables::create_table(&w.db, &w.co, "Boston law firms", "company")
        .await
        .expect("table");
    crate::api::actions::work::put_need_db(
        &w.db,
        &w.co,
        &json!({ "id": "b1", "agent": "linkedin", "grp": "needs", "title": ROW,
        "sub": "Draft", "action": { "kind": "done", "say": "Kept" } }),
    )
    .await
    .expect("work");
    sqlx::query("insert into ad_audience_members (workspace_id, platform, audience, email) values ($1::uuid, 'meta', 'Boston Atlas launch', 'boston@acme.example')")
        .bind(&w.co)
        .execute(&w.db)
        .await
        .expect("audience");
    let id = "00000000-0000-4000-8000-0000000006aa";
    let kw = "launching atlas in boston on march 14";
    let plan = json!({ "keywords": [
            { "k": kw, "text": kw, "volume": 10, "low": null, "high": null, "competition": null, "from": [], "bidders": [], "pile": "keep" }],
        "campaigns": [{ "name": "Search - Boston", "rung": "high_intent", "adGroups": [
            { "id": "g1", "name": "Boston", "promise": "", "keywords": [kw], "landing": "", "needsPage": "" }] }],
        "negatives": [], "unplaced": [], "spent": [], "grouped": "done", "decided": {} });
    sqlx::query("insert into ads_keyword_plans (id, company_id, state, inputs, result) values ($1::uuid, $2, 'ready', $3::jsonb, $4::jsonb)")
        .bind(id)
        .bind(&w.co)
        .bind(json!({ "site": "brightloom.com", "brand": "Brightloom", "competitors": [], "seeds": [], "country": "United States", "location": 2840, "lang": "en", "icp": "", "sells": "" }))
        .bind(&plan)
        .execute(&w.db)
        .await
        .expect("plan");
    let all = || async {
        let mut out = vec![];
        for u in [
            "/api/l/search.prompts".to_owned(),
            "/api/v/frame.work".to_owned(),
            "/api/v/frame.find?q=Boston".to_owned(),
            "/api/outbound/sources?audience=Boston%20Atlas%20launch&platform=meta".to_owned(),
            format!("/api/ads/keyword-plan/export?id={id}"),
        ] {
            let (st, b) = w.send("GET", &u, None).await;
            let b = String::from_utf8_lossy(&b).into_owned();
            assert_eq!(st, StatusCode::OK, "{u}: {b}");
            out.push((u, b.to_lowercase()));
        }
        let s = gtm_mcp::Server {
            db: w.db.clone(),
            workspace_id: w.co.clone(),
            thread: None,
            outside: None,
            host: None,
        };
        let r = s
            .handle(&json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": "list_tables", "arguments": {} } }))
            .await
            .expect("answer");
        out.push(("mcp".into(), r.to_string().to_lowercase()));
        out
    };
    let check = |out: Vec<(String, String)>, when: &str| {
        for (u, b) in out {
            let want: &[&str] = match u.as_str() {
                "/api/l/search.prompts" => &[
                    "software in boston",
                    "launching atlas in boston on march 14",
                ],
                "/api/v/frame.work" | "/api/v/frame.find?q=Boston" => {
                    &["launching atlas in boston on march 14"]
                }
                "mcp" => &["boston law firms"],
                x if x.contains("sources") => &["boston@acme.example"],
                _ => &["launching atlas in boston on march 14"],
            };
            for t in want {
                assert!(b.contains(t), "{when}, {u} lost “{t}”: {b}");
            }
        }
    };
    check(all().await, "before");
    w.forget(ROW).await;
    check(all().await, "after the forget");
    sqlx::query("alter table memory_notes rename to memory_notes_away")
        .execute(&w.db)
        .await
        .expect("away");
    for u in ["/api/l/search.prompts", "/api/v/frame.work"] {
        let (st, b) = w.send("GET", u, None).await;
        assert_eq!(st, StatusCode::OK, "{u}: {}", String::from_utf8_lossy(&b));
    }
}

///: a forget doesn't stop the answers other people (or this one) are waiting for.
#[tokio::test]
async fn forgetting_stops_no_running_answer() {
    let Some(w) = world("Brightloom").await else {
        return;
    };
    let job: String = sqlx::query_scalar("insert into jobs (company_id, kind, input, state, progress, created_by, lease_fence) values ($1::uuid, 'chief.ask', $2, 'running', '{}'::jsonb, $3::uuid, 1) returning id::text")
        .bind(&w.co)
        .bind(json!({ "agent": "chief", "ask": "Write about contracts", "chatId": "c1" }))
        .bind(&w.ann)
        .fetch_one(&w.db)
        .await
        .expect("job");
    w.forget(SECRET).await;
    let p: Value = sqlx::query_scalar("select progress from jobs where id = $1::uuid")
        .bind(&job)
        .fetch_one(&w.db)
        .await
        .expect("progress");
    assert!(p.get("stopAsked").is_none(), "{p}");
}

impl W {
    async fn note(&self, text: &str, personal: bool) {
        let src = gtm_areas::b::memory::Source {
            user: &self.ann,
            agent: "chief",
            chat: None,
        };
        gtm_areas::b::memory::save_note(
            &self.db, &self.co, text, "fact", None, personal, None, &src,
        )
        .await
        .expect("note");
    }
    /// How many live notes hold these words, personal or the team's.
    async fn live(&self, like: &str, personal: bool) -> i64 {
        sqlx::query_scalar("select count(*) from memory_notes where company_id = $1::uuid and forgotten_at is null and replaced_at is null and text ilike $2 and (user_id is not null) = $3")
            .bind(&self.co)
            .bind(format!("%{like}%"))
            .bind(personal)
            .fetch_one(&self.db)
            .await
            .expect("count")
    }
    /// One answer in a team chat, the AI calling `tool` once: everything the AI read, and all the chat shows.
    async fn team_tool(&self, chat: &str, msg: &str, tool: &str, text: &str) -> (String, String) {
        sqlx::query("insert into chat_messages (company_id, chat_id, id, author, text, thinking) values ($1::uuid, $2, $3, 'chief', '', true)")
            .bind(&self.co)
            .bind(chat)
            .bind(msg)
            .execute(&self.db)
            .await
            .expect("thinking");
        self.act(
            "frame.askInChat",
            json!({ "chatId": chat, "msgId": msg, "agent": "chief", "ask": format!("{tool} {text}") }),
        )
        .await;
        let job: String = sqlx::query_scalar("select id::text from jobs where company_id = $1::uuid and kind = 'chief.chatAnswer' and input->>'msgId' = $2")
            .bind(&self.co)
            .bind(msg)
            .fetch_one(&self.db)
            .await
            .expect("job");
        let before = script::seen(&self.co).len();
        script::set(
            &self.co,
            &[
                &json!({ "use": tool, "args": { "text": text, "restriction": false } }).to_string(),
                r#"{"answer": "Done."}"#,
            ],
        );
        crate::api::actions::runner::run_job(&self.api, &job)
            .await
            .expect("run");
        let read = script::seen(&self.co)[before..]
            .iter()
            .map(|(s, p)| format!("{s}\n{p}"))
            .collect::<Vec<_>>()
            .join("\n---\n");
        let shown: String = sqlx::query_scalar("select coalesce(string_agg(concat(m.text, m.event::text), ' '), '') || (select concat(progress::text, note) from jobs where id::text = $3) from chat_messages m where m.company_id = $1::uuid and m.chat_id = $2")
            .bind(&self.co)
            .bind(chat)
            .bind(&job)
            .fetch_one(&self.db)
            .await
            .expect("shown");
        (read, shown)
    }
}

///: "remember" and "forget" in a team chat matched the asker's personal notes and said them there.
#[tokio::test]
async fn remember_and_forget_in_a_team_chat_never_show_a_personal_note() {
    let Some(w) = world("Brightloom").await else {
        return;
    };
    w.note("Budget for the Orbitly offer is $180,000", true)
        .await;
    let chat = w
        .act(
            "frame.createTeamChat",
            json!({ "name": "Launch", "people": [], "agents": ["chief"] }),
        )
        .await;
    let chat = chat["id"].as_str().expect("chat id").to_owned();
    let clean = |what: &str, (read, shown): &(String, String)| {
        for t in [read, shown] {
            assert!(!t.contains("180,000"), "{what} showed a personal note: {t}");
        }
    };
    let r = w.team_tool(&chat, "m1", "forget", "Orbitly offer").await;
    clean("forget", &r);
    assert!(r.0.contains("team's notes"), "{}", r.0);
    let r = w
        .team_tool(&chat, "m2", "remember", "Budget for the Orbitly offer")
        .await;
    clean("remember", &r);
    assert!(r.0.contains("for the whole team"), "{}", r.0);
    assert!(
        !r.0.contains("under your answer"),
        "no Undo in a team chat: {}",
        r.0
    );
    assert_eq!(
        w.live("Orbitly offer", true).await,
        1,
        "the personal note stays"
    );
    assert_eq!(
        w.live("Orbitly offer", false).await,
        1,
        "a team note was kept"
    );
    // Choices: two team notes fit, and the personal one isn't among them.
    w.note("The Orbitly offer goes out Monday", false).await;
    let r = w
        .team_tool(&chat, "m3", "forget", "the Orbitly offer")
        .await;
    clean("choices", &r);
    assert!(r.0.contains("Also close"), "{}", r.0);
    assert_eq!(
        w.live("Orbitly offer", true).await,
        1,
        "the personal note stays"
    );
    assert_eq!(
        w.live("Orbitly offer", false).await,
        1,
        "one team note went"
    );
}

///: the `company` tool gave the raw profile on the API-key path, so a forgotten fact came back. The same
/// clean answer on both paths, the stored profile as it was, and nothing when the forgotten notes can't be read.
#[tokio::test]
async fn the_company_tool_never_brings_back_a_forgotten_fact() {
    let Some(w) = world("Brightloom").await else {
        return;
    };
    let pitch = format!("Contract software for legal teams. {SECRET}.");
    gtm_areas::b::records::put_one(
        &w.db,
        &w.co,
        "frame",
        "frame.COMPANY",
        json!({ "name": "Brightloom", "pitch": pitch }),
    )
    .await
    .expect("profile");
    w.note("We sell to legal teams in Boston", false).await;
    w.forget(SECRET).await;
    let job = |chat: &'static str| {
        let w = &w;
        async move {
            sqlx::query_scalar::<_, String>("insert into jobs (company_id, kind, input, state, created_by) values ($1::uuid, 'chief.ask', $2, 'queued', $3::uuid) returning id::text")
                .bind(&w.co)
                .bind(json!({ "agent": "chief", "ask": "What do we do?", "chatId": chat, "userId": w.ann, "history": [] }))
                .bind(&w.ann)
                .fetch_one(&w.db)
                .await
                .expect("job")
        }
    };
    // The app's own tool loop (an API key).
    let id = job("c-key").await;
    script::set(
        &w.co,
        &[
            r#"{"use": "company", "args": {}}"#,
            r#"{"answer": "Contract software."}"#,
        ],
    );
    crate::api::actions::runner::run_job(&w.api, &id)
        .await
        .expect("run");
    let seen = script::seen(&w.co);
    assert_eq!(seen.len(), 2, "the tool ran: {seen:?}");
    // Claude Code / Codex, over the chat's tool server.
    let id = job("c-cli").await;
    sqlx::query("update jobs set state = 'running', lease_fence = 1, lease_owner = 'boot-1', lease_expires_at = now() + interval '10 minutes' where id::text = $1")
        .bind(&id)
        .execute(&w.db)
        .await
        .expect("running");
    let g = crate::api::actions::chat_mcp::Grant {
        company: w.co.clone(),
        user: w.ann.clone(),
        agent: "chief".into(),
        agent_name: "Chief".into(),
        ask: "What do we do?".into(),
        ask_job: id.clone(),
        asked: std::sync::Mutex::new(None),
        fence: Some(1),
        replay_root: id,
    };
    let cli = crate::api::actions::chat_mcp::call(&w.api, &g, "company", &json!({}))
        .await
        .to_string();
    for (path, t) in [
        ("key", format!("{}\n{}", seen[1].0, seen[1].1)),
        ("cli", cli),
    ] {
        assert!(!t.contains("Tallyspring"), "{path}: {t}");
        assert!(
            t.contains("Contract software for legal teams"),
            "{path}: {t}"
        );
        assert!(t.contains("legal teams in Boston"), "{path}: {t}");
    }
    let kept: String = sqlx::query_scalar("select doc->'value'->>'pitch' from wh.records where company_id = $1::uuid and kind = 'frame.COMPANY'")
        .bind(&w.co)
        .fetch_one(&w.db)
        .await
        .expect("profile");
    assert_eq!(kept, pitch, "the stored profile stays as it is");
    sqlx::query("alter table memory_notes rename to memory_notes_away")
        .execute(&w.db)
        .await
        .expect("away");
    let t = crate::api::actions::chat_mcp::call(&w.api, &g, "company", &json!({}))
        .await
        .to_string();
    assert!(!t.contains("Tallyspring"), "unreadable: {t}");
    assert!(t.contains("couldn't be read"), "{t}");
}
