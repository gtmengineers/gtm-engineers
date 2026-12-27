//! LinkedIn › Ask AI and Ask CMO (`/api/ask/{agent}`) on real Postgres, the AI a local fake (Node
//! `pipeline/ask/ask.check.ts`): the numbers, the read (written, cleaned, kept on a failed rewrite), the chat (repair,
//! steps, sources, unknown actions dropped), questions answered, cards decided once, and the read written after a
//! LinkedIn research run on the company's writer.
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use gtm_areas::competitors::net::{BoxFut, DataCall, DataResponse, Fetched, Net};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

async fn call(app: &axum::Router, method: &str, url: &str, b: Value) -> (StatusCode, Value) {
    let r = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method)
                .uri(url)
                .header("host", "127.0.0.1")
                .header("origin", "http://127.0.0.1")
                .header("content-type", "application/json")
                .body(Body::from(b.to_string()))
                .expect("request"),
        )
        .await
        .expect("response");
    let status = r.status();
    let bytes = axum::body::to_bytes(r.into_body(), 12_000_000)
        .await
        .expect("body");
    (status, serde_json::from_slice(&bytes).unwrap_or_default())
}

/// The canned AI, as in Node's check: a LinkedIn read, a CMO review, and a chat turn (the first chat reply is
/// unusable, so the engine's one repair round is used).
fn canned(prompt: &str) -> Option<Value> {
    if prompt.contains("Make the call for LinkedIn") {
        Some(
            json!({ "bets": [{ "name": "VAPT proof", "title": "Show real findings", "why": "Vaultreach's image posts get 43", "format": "image" }], "cadence": "Founder 3 a week", "notNow": "Polls", "firstPosts": [{ "title": "3 chains scanners miss", "pillar": "VAPT", "format": "carousel", "account": "profile", "why": "x" }, { "title": "Bad format", "format": "video", "account": "ceo" }] }),
        )
    } else if prompt.contains("As the CMO") {
        Some(
            json!({ "byAgent": [{ "agent": "search", "working": "a", "notWorking": "b", "next": "c" }, { "agent": "tiktok", "working": "x" }], "effort": [{ "title": "Links first", "why": "4 linking sites" }], "bet": { "name": "India rules", "lanes": [{ "agent": "social", "move": "4 founder posts" }, { "agent": "myspace", "move": "x" }] }, "notNow": "UAE" }),
        )
    } else if prompt.contains("Your last reply couldn't be used") {
        Some(
            json!({ "text": "Post the chain story first.", "used": ["Competitors' LinkedIn"], "actions": [{ "kind": "add_post", "label": "Add the chain story to the plan", "args": { "title": "3 chains scanners miss", "format": "carousel" } }, { "kind": "delete_everything", "label": "x", "args": {} }, { "kind": "make_card", "label": "Card", "args": { "title": "Get the team posting" } }], "questions": [{ "q": "Who posts?", "options": ["Founder", "Team", "Both", "Page", "Nobody"] }] }),
        )
    } else {
        None
    }
}

struct WriterFake(Arc<Mutex<Vec<String>>>);
impl wiremock::Respond for WriterFake {
    fn respond(&self, r: &wiremock::Request) -> ResponseTemplate {
        let body: Value = serde_json::from_slice(&r.body).expect("AI body");
        let prompt = body["messages"]
            .as_array()
            .and_then(|m| m.last())
            .and_then(|m| m["content"].as_str())
            .unwrap_or("")
            .to_owned();
        let reply = canned(&prompt);
        self.0.lock().expect("lock").push(prompt);
        ResponseTemplate::new(200).set_body_json(json!({"choices":[{"message":{"role":"assistant","content":reply.map_or("invalid JSON".into(), |r| format!("```json\n{r}\n```"))},"finish_reason":"stop"}]}))
    }
}

/// The company's writer after a LinkedIn research run (competitors' `Net`): only writing is used here.
struct CompanyWriter;
impl Net for CompanyWriter {
    fn fetch<'a>(&'a self, _u: &'a str, _a: &'a str, _t: u64) -> BoxFut<'a, Option<Fetched>> {
        Box::pin(async { None })
    }
    fn data_connected(&self, _company: &str) -> bool {
        false
    }
    fn data(&self, _c: DataCall) -> BoxFut<'_, Result<DataResponse, String>> {
        Box::pin(async { Err("no paid data here".into()) })
    }
    fn write<'a>(
        &'a self,
        _u: &'a str,
        _c: &'a str,
        prompt: &'a str,
        _s: Option<&'a str>,
        _t: u64,
    ) -> BoxFut<'a, Result<String, gtm_ai::Error>> {
        Box::pin(async move {
            let mut r = canned(prompt).ok_or_else(|| gtm_ai::Error::new("unexpected"))?;
            if let Some(b) = r["bets"].as_array_mut() {
                b[0]["name"] = json!("After research");
            }
            Ok(r.to_string())
        })
    }
    fn see<'a>(
        &'a self,
        _u: &'a str,
        _c: &'a str,
        _p: &'a str,
        _i: Vec<Vec<u8>>,
    ) -> BoxFut<'a, Result<(String, String), String>> {
        Box::pin(async { Err("no".into()) })
    }
}

async fn wait(app: &axum::Router, url: &str, done: impl Fn(&Value) -> bool) -> Value {
    for _ in 0..200 {
        let (s, v) = call(app, "GET", url, Value::Null).await;
        assert_eq!(s, StatusCode::OK, "{v}");
        if done(&v) {
            return v;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("{url} never got there");
}
fn last(v: &Value) -> Value {
    v["messages"]
        .as_array()
        .and_then(|m| m.last())
        .cloned()
        .unwrap_or(Value::Null)
}

#[tokio::test]
async fn ask_linkedin_and_cmo() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String = sqlx::query_scalar(
        "insert into workspaces (name) values ('Corvane Labs') returning id::text",
    )
    .fetch_one(&db)
    .await
    .expect("ws");
    let search = json!({ "context": { "site": "corvanelabs.com", "company": "Corvane Labs", "country": "India", "language": "English", "offerings": ["VAPT"] }, "competitors": [{ "domain": "vaultreach.com", "on": true }, { "domain": "nolinkedin.com", "on": true }], "pages": [] });
    let gtm = json!({ "social": { "setup": "done", "accounts": { "profile": { "connected": true }, "page": { "connected": false } }, "voice": { "pillars": ["VAPT", "DPDP"] }, "people": [], "posts": [
        { "id": "p1", "title": "Why pen tests miss chains", "state": "posted", "kind": "text", "stats": { "reactions": 9, "comments": 1, "reposts": 0 } },
        { "id": "p2", "title": "DPDP in 90 days", "state": "planned", "kind": "image" }] }, "newsletter": { "setup": "connect" } });
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'search', $2), ($1, 'gtm', $3)")
        .bind(&co)
        .bind(&search)
        .bind(&gtm)
        .execute(&db)
        .await
        .expect("docs");
    // What a LinkedIn read leaves (the research itself is checked with the competitor routes).
    let post = |likes: i64, at: &str, format: &str| json!({ "text": format!("Post with {likes}   likes\nabout VAPT"), "url": format!("https://www.linkedin.com/posts/x-{likes}"), "at": at, "format": format, "likes": likes, "comments": 2, "shares": 1 });
    for (domain, mine, page, metrics, posts) in [
        (
            "corvanelabs.com",
            true,
            Some("https://www.linkedin.com/company/corvanelabs"),
            json!({ "followers": 18296, "posts": 2, "perWeek": 0.2, "avgEng": 5, "engPer1k": 0.3, "formats": { "text": 2 } }),
            json!([
                post(3, "2026-12-17T10:00:00.000Z", "text"),
                post(1, "2026-11-30T10:00:00.000Z", "text")
            ]),
        ),
        (
            "vaultreach.com",
            false,
            Some("https://www.linkedin.com/company/vaultreach"),
            json!({ "followers": 18296, "posts": 4, "perWeek": 3, "avgEng": 22, "engPer1k": 1.2, "formats": { "image": 3, "text": 1 } }),
            json!([
                post(40, "2026-12-17T10:00:00.000Z", "image"),
                post(20, "2026-12-15T10:00:00.000Z", "image"),
                post(12, "2026-12-12T10:00:00.000Z", "text"),
                post(8, "2026-12-10T10:00:00.000Z", "image")
            ]),
        ),
        (
            "nolinkedin.com",
            false,
            None,
            json!({ "followers": null, "posts": 0, "perWeek": null, "avgEng": null, "engPer1k": null, "formats": {} }),
            json!([]),
        ),
    ] {
        sqlx::query("insert into linkedin_snapshots (company_id, domain, period, mine, page_url, metrics, posts) values ($1, $2, '2026-12', $3, $4, $5, $6)")
            .bind(&co).bind(domain).bind(mine).bind(page).bind(metrics).bind(posts)
            .execute(&db).await.expect("snapshot");
    }

    let fake = MockServer::builder()
        .listener(std::net::TcpListener::bind("127.0.0.1:0").expect("listener"))
        .start()
        .await;
    let prompts = Arc::new(Mutex::new(vec![]));
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(WriterFake(prompts.clone()))
        .mount(&fake)
        .await;
    let mut api = crate::api::Api::from_env(db.clone());
    api.search.ai = Some(Arc::new(
        gtm_ai::Client::new(gtm_ai::Config {
            key: "local-fake-value".into(),
            base_url: fake.uri(),
            model: "fake".into(),
            ..Default::default()
        })
        .expect("fake AI"),
    ));
    let app = crate::api::routes(api.clone(), true);

    assert_eq!(
        call(&app, "GET", "/api/ask/tiktok", Value::Null).await,
        (StatusCode::NOT_FOUND, json!({"error":"Unknown"}))
    );
    assert_eq!(
        call(&app, "POST", "/api/ask/social", json!({"message":"  "})).await,
        (
            StatusCode::BAD_REQUEST,
            json!({"error":"Type a question first"})
        )
    );

    // LinkedIn numbers, before any read.
    let (s, v) = call(&app, "GET", "/api/ask/social", Value::Null).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(
        (&v["status"], &v["hasNumbers"], &v["read"]["ai"], &v["at"]),
        (&json!("none"), &json!(true), &Value::Null, &Value::Null)
    );
    let n = &v["read"]["numbers"];
    assert_eq!(n["you"]["posted90"], 1);
    assert_eq!(n["you"]["avgEng"], 10);
    assert_eq!(n["you"]["planned"], 1);
    assert_eq!(n["you"]["perWeek"], 0.1);
    assert_eq!(n["top"][0]["eng"], 43);
    assert_eq!(n["top"][0]["text"], "Post with 40 likes about VAPT");
    assert_eq!(n["top"][0]["at"], "2026-12-17");
    assert_eq!(n["top"].as_array().map(Vec::len), Some(4), "theirs only");
    assert_eq!(n["stand"][0]["mine"], true);
    assert_eq!(n["stand"][1]["domain"], "vaultreach.com");
    assert_eq!(n["stand"][1]["topFormat"], "image");
    let blockers: Vec<&str> = n["blockers"]
        .as_array()
        .expect("blockers")
        .iter()
        .filter_map(|b| b["title"].as_str())
        .collect();
    assert_eq!(
        blockers,
        [
            "You post 0.1 a week; competitors post 3",
            "Only one account posts"
        ]
    );

    // The read, on the AI; formats and accounts cleaned.
    assert_eq!(
        call(&app, "POST", "/api/ask/social", json!({"rewrite":true})).await,
        (StatusCode::OK, json!({"ok":true}))
    );
    let v = wait(&app, "/api/ask/social", |v| v["status"] == "done").await;
    let ai = &v["read"]["ai"];
    assert_eq!(ai["bets"][0]["name"], "VAPT proof");
    assert_eq!(ai["firstPosts"][0]["format"], "carousel");
    assert_eq!(ai["firstPosts"][1]["format"], "text");
    assert_eq!(ai["firstPosts"][1]["account"], "profile");
    assert_eq!(ai["firstPosts"][1]["pillar"], "", "defaults filled");
    assert!(v["read"]["writtenAt"].is_string());
    assert_eq!(v["error"], Value::Null);
    assert_eq!(v["progress"]["read:social"]["status"], "done");
    assert!(
        v["progress"]["read:social"]["steps"]
            .as_array()
            .expect("steps")
            .iter()
            .all(|s| s["done"] == true)
    );
    let read_prompt = prompts.lock().expect("lock")[0].clone();
    assert!(
        read_prompt.contains("  vaultreach.com: 18,296 | 3 | 22 | 1.2 | image"),
        "{read_prompt}"
    );
    assert!(read_prompt.contains("  nolinkedin.com: no company page found"));
    assert!(read_prompt.contains("  corvanelabs.com (you): 18,296 | 0.2 | 5 | 0.3 | text"));
    assert!(read_prompt.contains("YOU: connected, 1 posts in 90 days (0.1/week), avg engagement 10, 1 planned, 1 account(s) posting, pillars: VAPT, DPDP"));
    assert!(read_prompt.starts_with("Company: Corvane Labs (corvanelabs.com)\nSells: VAPT\nBuyers: \nFacts: \n\nLINKEDIN COMPANY PAGES"));

    // The chat: one repair round, unknown actions dropped, steps and the sources trail.
    let (s, v) = call(
        &app,
        "POST",
        "/api/ask/social",
        json!({"message":"What should we post?"}),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let msgs = v["messages"].as_array().expect("messages");
    assert_eq!(msgs.len(), 2);
    assert_eq!(
        (&msgs[0]["role"], &msgs[0]["text"], &msgs[0]["by"]),
        (
            &json!("me"),
            &json!("What should we post?"),
            &json!("owner@localhost")
        )
    );
    assert_eq!(msgs[1]["pending"], true);
    let pending = msgs[1]["id"].clone();
    let v = wait(&app, "/api/ask/social", |v| last(v)["pending"].is_null()).await;
    let ans = last(&v);
    assert_eq!(ans["id"], pending);
    assert_eq!(ans["text"], "Post the chain story first.", "{ans}");
    let kinds: Vec<&str> = ans["actions"]
        .as_array()
        .expect("actions")
        .iter()
        .filter_map(|a| a["kind"].as_str())
        .collect();
    assert_eq!(kinds, ["add_post", "make_card"]);
    assert_eq!(ans["sources"][0]["label"], "Competitors' LinkedIn");
    assert_eq!(ans["sources"][0]["cited"], true);
    assert_eq!(ans["sources"][1]["cited"], false);
    assert_eq!(
        ans["sources"][0]["detail"],
        "2026-12 · 2 pages · 4 top posts"
    );
    assert_eq!(ans["sources"][2]["detail"], "1 account posting");
    assert_eq!(ans["steps"].as_array().map(Vec::len), Some(4));
    assert!(
        ans["steps"]
            .as_array()
            .expect("steps")
            .iter()
            .all(|s| s["done"] == true)
    );
    assert_eq!(
        ans["questions"][0]["options"].as_array().map(Vec::len),
        Some(4)
    );
    assert_eq!(ans["questions"][0]["why"], "");
    let chat_prompt = prompts
        .lock()
        .expect("lock")
        .iter()
        .rev()
        .find(|p| p.contains("CONVERSATION:"))
        .cloned()
        .expect("chat prompt");
    assert!(chat_prompt.contains("THE BETS:\n- VAPT proof: Show real findings\nCADENCE: Founder 3 a week\nTHEIR LINKEDIN PLAN (latest):\n- Why pen tests miss chains (text, posted, 10 engagement)\n- DPDP in 90 days (image, planned)\nRECENT ACTIVITY:\n(none)\nOPEN TO-DO CARDS:\n(none)\n\nCONVERSATION:\nTHEM: What should we post?\n"), "{chat_prompt}");
    assert!(chat_prompt.contains("- add_post {\"title\":\"working title\""));
    assert!(chat_prompt.contains(
        "\"used\":[\"which of: Competitors' LinkedIn, Your posts, Your plan, Activity\"]"
    ));

    // A card from the chat lands once, under LinkedIn.
    let card = ans["actions"][1]["id"].clone();
    let decide = json!({"decide":{"msg":pending,"action":card,"status":"done"}});
    assert_eq!(
        call(&app, "POST", "/api/ask/social", decide.clone()).await,
        (StatusCode::OK, json!({"ok":true}))
    );
    assert_eq!(
        call(&app, "POST", "/api/ask/social", decide).await,
        (StatusCode::OK, json!({"ok":false}))
    );
    let cards: Vec<(String, Value)> = sqlx::query_as("select title, reasoning from todo_cards where company_id = $1 and agent = 'social' and source = 'ask'")
        .bind(&co)
        .fetch_all(&db)
        .await
        .expect("cards");
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].0, "Get the team posting");
    assert_eq!(cards[0].1["source"], "Ask AI");
    let add = ans["actions"][0]["id"].clone();
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/ask/social",
            json!({"decide":{"msg":pending,"action":add,"status":"nope"}})
        )
        .await
        .1,
        json!({"ok":true})
    );
    let v = wait(&app, "/api/ask/social", |_| true).await;
    assert_eq!(last(&v)["actions"][0]["status"], "declined");

    // Answering the AI's questions asks again, once.
    let answers = json!({"answers":{"msg":pending,"items":[{"q":"Who posts?","a":" Founder "},{"q":"Skipped","a":"  "}]}});
    let (s, v) = call(&app, "POST", "/api/ask/social", answers.clone()).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let msgs = v["messages"].as_array().expect("messages");
    assert_eq!(msgs.len(), 4);
    assert_eq!(msgs[1]["answered"], true);
    assert_eq!(msgs[2]["text"], "Who posts?  Founder ");
    wait(&app, "/api/ask/social", |v| last(v)["pending"].is_null()).await;
    let (_, again) = call(&app, "POST", "/api/ask/social", answers).await;
    assert_eq!(again["messages"].as_array().map(Vec::len), Some(4));

    // Ask CMO: every agent's numbers, the review cleaned, a failed rewrite keeps it.
    let (s, v) = call(&app, "GET", "/api/ask/cmo", Value::Null).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let n = &v["read"]["numbers"];
    let agents = n["agents"].as_array().expect("agents");
    assert_eq!(
        agents
            .iter()
            .map(|a| a["agent"].clone())
            .collect::<Vec<_>>(),
        ["search", "social", "outbound", "newsletter"]
    );
    assert_eq!(
        agents[0],
        json!({"agent":"search","unlocked":true,"setUp":true,"output":0,"facts":["0 pages live, 0 in the plan","no competitor research yet"]})
    );
    assert_eq!(
        agents[1]["facts"],
        json!([
            "1 posts in 90 days (0.1/week), 1 planned, from 1 account(s)",
            "LinkedIn connected",
            "competitors post 3–3 a week",
            "Major: You post 0.1 a week; competitors post 3",
            "Major: Only one account posts"
        ])
    );
    assert_eq!(agents[1]["setUp"], true);
    assert_eq!(
        agents[3],
        json!({"agent":"newsletter","unlocked":true,"setUp":false,"output":0,"facts":["not set up"]})
    );
    assert_eq!(n["ready"], true);
    assert_eq!(v["hasNumbers"], true);
    assert_eq!(
        n["company"],
        json!({"name":"Corvane Labs","site":"corvanelabs.com","sells":["VAPT"],"buyers":""})
    );
    assert_eq!(
        (&n["credits"]["used"], &n["credits"]["byAgent"]),
        (&json!(0), &json!({}))
    );
    assert!(n["credits"]["left"].is_number());
    assert!(n["data"].as_array().is_some_and(|d| !d.is_empty()));
    assert_eq!(
        call(&app, "POST", "/api/ask/cmo", json!({"rewrite":true})).await,
        (StatusCode::OK, json!({"ok":true}))
    );
    let v = wait(&app, "/api/ask/cmo", |v| v["status"] == "done").await;
    let ai = &v["read"]["ai"];
    assert_eq!(
        ai["byAgent"],
        json!([{"agent":"search","working":"","notWorking":"b","next":"c"}]),
        "unknown agents dropped; nothing out yet so nothing is working"
    );
    assert_eq!(
        ai["bet"]["lanes"],
        json!([{"agent":"social","move":"4 founder posts"}])
    );
    assert_eq!(ai["effort"][0]["title"], "Links first");
    let cmo_prompt = prompts
        .lock()
        .expect("lock")
        .iter()
        .rev()
        .find(|p| p.contains("As the CMO"))
        .cloned()
        .expect("cmo prompt");
    assert!(cmo_prompt.starts_with("Company: Corvane Labs (corvanelabs.com)\nSells: VAPT\nBuyers: \nMarkets: India\nFacts: \n\n"), "{cmo_prompt}");
    assert!(cmo_prompt.contains("EACH AGENT THIS MONTH:\n- Search & AI: 0 pages live, 0 in the plan; no competitor research yet (nothing has gone out yet)\n- LinkedIn: 1 posts in 90 days"));
    assert!(cmo_prompt.contains("- Outbound (not set up): "));
    assert!(
        cmo_prompt.contains("- Newsletter (not set up): not set up\nSEARCH BETS: none yet\nCREDITS THIS MONTH: 0 used, "),
        "{cmo_prompt}"
    );
    assert!(cmo_prompt.contains("; by agent: none\nNEEDS THEIR YES: nothing\n"));
    assert!(cmo_prompt.contains("Use these agent keys: search, social, outbound, newsletter."));

    // With writing off: a failed rewrite keeps the last good review; the chat says writing is off.
    api.search.ai = None;
    let off = crate::api::routes(api.clone(), true);
    assert_eq!(
        call(&off, "POST", "/api/ask/cmo", json!({"rewrite":true}))
            .await
            .1,
        json!({"ok":true})
    );
    let v = wait(&off, "/api/ask/cmo", |v| v["error"].is_string()).await;
    assert_eq!(v["status"], "done");
    assert_eq!(
        v["error"],
        "Connect your AI in Settings › Your AI to get the read"
    );
    assert_eq!(v["read"]["ai"]["effort"][0]["title"], "Links first");
    call(
        &off,
        "POST",
        "/api/ask/cmo",
        json!({"message":"How are we doing?"}),
    )
    .await;
    let v = wait(&off, "/api/ask/cmo", |v| last(v)["pending"].is_null()).await;
    let ans = last(&v);
    assert_eq!(
        ans["text"],
        "Connect your AI in Settings › Your AI to chat."
    );
    assert_eq!(ans["error"], true);

    // After a LinkedIn research run, both reads are written on the company's writer.
    let mut comp = api.comp.clone();
    comp.net = Arc::new(CompanyWriter);
    gtm_areas::competitors::linkedin::write_reads(&comp, &co, Some("u1")).await;
    let (_, v) = call(&off, "GET", "/api/ask/social", Value::Null).await;
    assert_eq!(v["read"]["ai"]["bets"][0]["name"], "After research");
    let (_, v) = call(&off, "GET", "/api/ask/cmo", Value::Null).await;
    assert_eq!(v["status"], "done");
    assert_eq!(v["error"], Value::Null);
    assert_eq!(v["read"]["ai"]["effort"][0]["title"], "Links first");

    // A first read with writing off waits for the AI.
    let other: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Other') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    sqlx::query("insert into linkedin_snapshots (company_id, domain, period, mine, page_url, metrics, posts) values ($1, 'other.com', '2026-12', false, null, '{}', '[]')")
        .bind(&other)
        .execute(&db)
        .await
        .expect("snapshot");
    let a = gtm_areas::ask::Ask {
        comp: api.comp.clone(),
        writer: gtm_areas::ask::Writer::Server(Box::new(api.search.clone())),
    };
    let r = a
        .write_read(gtm_areas::ask::Agent::Social, &other, "u1")
        .await
        .expect("read");
    assert_eq!(r["ai"], Value::Null);
    let saved = a
        .get_read(gtm_areas::ask::Agent::Social, &other)
        .await
        .expect("read")
        .expect("saved");
    assert_eq!(saved["status"], "waiting_ai");
    // No numbers: nothing to write, saved as done.
    let r = a
        .write_read(gtm_areas::ask::Agent::Cmo, &other, "u1")
        .await
        .expect("read");
    assert_eq!(r["numbers"]["ready"], false);
    let saved = a
        .get_read(gtm_areas::ask::Agent::Cmo, &other)
        .await
        .expect("read")
        .expect("saved");
    assert_eq!(
        (&saved["status"], &saved["error"]),
        (&json!("done"), &Value::Null)
    );
}
