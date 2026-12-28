//! The customer's own AI over `/api/mcp`, as an MCP client drives it: the handshake, the app's tool list, and the
//! company, Search, LinkedIn, newsletter, ABM, PR and review tools on a fresh company (mock data, no network).
use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tower::ServiceExt;

struct Client {
    app: axum::Router,
    key: String,
}
impl Client {
    async fn rpc(&self, method: &str, params: Value) -> (StatusCode, Value) {
        let req = Request::builder()
            .method("POST")
            .uri("/api/mcp")
            .header("content-type", "application/json")
            .header("accept", "application/json, text/event-stream")
            .header("authorization", format!("Bearer {}", self.key))
            .body(Body::from(
                json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })
                    .to_string(),
            ))
            .expect("req");
        let res = self.app.clone().oneshot(req).await.expect("res");
        let s = res.status();
        let b = axum::body::to_bytes(res.into_body(), 4_000_000)
            .await
            .expect("body");
        (s, serde_json::from_slice(&b).unwrap_or(Value::Null))
    }
    /// A tool call: Ok(the answer) or Err(the error the AI is shown).
    async fn tool(&self, name: &str, args: Value) -> Result<Value, String> {
        let (s, v) = self
            .rpc("tools/call", json!({ "name": name, "arguments": args }))
            .await;
        assert_eq!(s, StatusCode::OK, "{name}: {v}");
        if let Some(e) = v.get("error") {
            return Err(e["message"].as_str().unwrap_or("").to_owned());
        }
        let text = v["result"]["content"][0]["text"]
            .as_str()
            .expect("text")
            .to_owned();
        if v["result"]["isError"] == json!(true) {
            return Err(text.trim_start_matches("Error: ").to_owned());
        }
        Ok(serde_json::from_str(&text).expect("json answer"))
    }
    /// A call that must fail with a message that has `part` in it.
    async fn fails(&self, name: &str, args: Value, part: &str) {
        match self.tool(name, args).await {
            Err(e) => assert!(e.contains(part), "{name}: {e}"),
            Ok(v) => panic!("{name} should fail: {v}"),
        }
    }
    async fn ok(&self, name: &str, args: Value) -> Value {
        self.tool(name, args)
            .await
            .unwrap_or_else(|e| panic!("{name}: {e}"))
    }
}

async fn key(db: &sqlx::PgPool, ws: &str, k: &str, scopes: &str) {
    let hash: String = Sha256::digest(k.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    sqlx::query("insert into api_keys (workspace_id, name, prefix, hash, scopes) values ($1::uuid, 'Claude Code', $2, $3, $4::text[])")
        .bind(ws)
        .bind(&k[..8])
        .bind(&hash)
        .bind(scopes)
        .execute(db)
        .await
        .expect("key");
}

#[tokio::test]
async fn customer_ai_tools() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let ws: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    key(&db, &ws, "gtm_drafts_0123456789", "{read,draft}").await;
    key(&db, &ws, "gtm_reads_0123456789", "{read}").await;
    let mut api = crate::api::Api::from_env(db.clone());
    api.search.ai = None;
    let app = crate::api::routes(api, true);
    let ai = Client {
        app: app.clone(),
        key: "gtm_drafts_0123456789".into(),
    };
    let ro = Client {
        app,
        key: "gtm_reads_0123456789".into(),
    };

    // The handshake: the app's name, version and instructions; an older protocol is answered in kind.
    let (s, hi) = ai
        .rpc("initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "claude-code", "version": "2" } }))
        .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(hi["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(
        hi["result"]["serverInfo"],
        json!({ "name": "gtm-engineers", "version": "0.4.0" })
    );
    assert!(
        hi["result"]["instructions"]
            .as_str()
            .expect("instructions")
            .starts_with("GTM Engineers: AI agents")
    );

    // The list: every customer tool, reads marked, deleting ones flagged; no builder or in-app-only tools.
    let (_, list) = ai.rpc("tools/list", json!({})).await;
    let tools = list["result"]["tools"].as_array().expect("tools");
    let find = |n: &str| tools.iter().find(|t| t["name"] == n);
    for n in [
        "status",
        "company_get",
        "company_update",
        "search_plan_add",
        "search_draft_save",
        "social_post_save",
        "newsletter_issue_save",
        "abm_accounts",
        "pr_pitch_draft",
        "review_list",
        "list_plays",
        "ad_ask_approval",
        "get_play_run",
    ] {
        assert!(find(n).is_some(), "{n} listed");
    }
    for n in [
        "ask_user",
        "propose_plan",
        "add_step",
        "credits_balance",
        "ad_approve_ideas",
    ] {
        assert!(find(n).is_none(), "{n} not listed");
    }
    assert_eq!(
        find("company_get").expect("t")["annotations"],
        json!({ "readOnlyHint": true, "destructiveHint": false, "openWorldHint": false })
    );
    assert_eq!(
        find("abm_remove_account").expect("t")["annotations"]["destructiveHint"],
        true
    );
    assert!(
        find("search_plan").expect("t")["inputSchema"]["$schema"]
            .as_str()
            .is_some_and(|s| s.contains("draft-07"))
    );
    let (_, rl) = ro.rpc("tools/list", json!({})).await;
    assert_eq!(
        rl["result"]["tools"].as_array().expect("tools").len(),
        40,
        "the app lists 40 read tools"
    );

    // Before set-up.
    let st = ai.ok("status", json!({})).await;
    assert_eq!(st["wallet"], Value::Null);
    assert!(
        st["rules"]
            .as_str()
            .expect("rules")
            .contains("nothing is published")
    );
    let co = ai.ok("company_get", json!({})).await;
    assert_eq!(
        co["missing"],
        json!([
            "company",
            "website",
            "offerings",
            "buyers",
            "competitors",
            "icp"
        ])
    );
    ai.fails(
        "search_plan_add",
        json!({ "pages": [{ "keyword": "x" }] }),
        "Set up the company first",
    )
    .await;
    ai.fails(
        "company_update",
        json!({ "finish_setup": true }),
        "Setup needs company, website, offerings, buyers first",
    )
    .await;
    ai.fails(
        "company_update",
        json!({ "agents": ["video"] }),
        "company_update: agents",
    )
    .await;

    // The company.
    let co = ai
        .ok("company_update", json!({ "company": "Fernway", "website": "https://www.Fernway.com/about", "offerings": ["Contract reminders"], "buyers": "Legal ops", "finish_setup": true, "agents": ["search", "abm"] }))
        .await;
    assert_eq!(
        (
            co["saved"].clone(),
            co["website"].clone(),
            co["setup_done"].clone()
        ),
        (json!(true), json!("fernway.com"), json!(true))
    );
    assert_eq!(co["agents_on"], json!(["search", "abm"]));
    let added = ai
        .ok(
            "competitors_add",
            json!({ "domains": ["https://rival.io/x", "rival.io", "other.com"] }),
        )
        .await;
    assert_eq!(added["added"], json!(["rival.io", "other.com"]));
    assert_eq!(
        ai.ok("competitors_remove", json!({ "domains": ["OTHER.com"] }))
            .await["removed"],
        json!(["other.com"])
    );
    let co = ai.ok("company_get", json!({})).await;
    assert_eq!(
        co["competitors"],
        json!([{ "domain": "rival.io", "why": "Added by your AI", "on": true }])
    );
    let icp = ai
        .ok(
            "icp_save",
            json!({ "name": "Mid-size law firms", "industries": ["Legal"], "employees_min": 50 }),
        )
        .await;
    assert_eq!(icp["name"], "Mid-size law firms");
    ai.fails(
        "icp_save",
        json!({ "id": "nope" }),
        "company_get lists them",
    )
    .await;
    assert!(
        ai.ok("company_get", json!({})).await["icps"]
            .as_array()
            .expect("icps")
            .iter()
            .any(|i| i["name"] == "Mid-size law firms")
    );

    // Search: plan, a draft for review.
    let plan = ai
        .ok("search_plan_add", json!({ "pages": [{ "keyword": "Contract Renewal Reminders", "volume": 320, "kd": 12 }, { "keyword": "contract renewal reminders" }, { "keyword": "docusign vs fernway" }] }))
        .await;
    assert_eq!(plan["added"].as_array().expect("added").len(), 2);
    assert_eq!(plan["skipped"], json!(["contract renewal reminders"]));
    let page = plan["added"][0]["page_id"].as_str().expect("id").to_owned();
    assert_eq!(plan["added"][0]["state"], "queued");
    assert!(
        plan["added"][0]["due"].is_string(),
        "dated at the company's pace"
    );
    let listed = ai.ok("search_plan", json!({})).await;
    assert_eq!(listed["pages"].as_array().expect("pages").len(), 2);
    ai.fails(
        "search_draft_save",
        json!({ "page_id": page, "title": "T", "markdown": "short" }),
        "at least 200",
    )
    .await;
    let md = format!(
        "## Why reminders matter\n\n{}\n\n- one\n- two\n\nQ: Why?\nA: Because.",
        "Renewal reminders keep contracts from rolling over. ".repeat(6)
    );
    let d = ai.ok("search_draft_save", json!({ "page_id": page, "title": "Contract renewal reminders", "meta": "m", "markdown": md })).await;
    assert_eq!(
        (
            d["version"].clone(),
            d["state"].clone(),
            d["waiting_on_person"].clone()
        ),
        (json!(1), json!("review"), json!(true))
    );
    assert_eq!(
        d["content_score"],
        "Run search_brief first to score it against the top results"
    );
    let saved: Value = sqlx::query_scalar(
        "select doc from company_state where company_id = $1 and key = 'search'",
    )
    .bind(&ws)
    .fetch_one(&db)
    .await
    .expect("doc");
    let p = saved["pages"]
        .as_array()
        .expect("pages")
        .iter()
        .find(|p| p["id"] == json!(page))
        .expect("page");
    assert_eq!(
        p["versions"][0]["blocks"][0],
        json!({ "id": p["versions"][0]["blocks"][0]["id"], "kind": "h1", "text": "Contract renewal reminders" })
    );
    assert_eq!(
        p["versions"][0]["blocks"]
            .as_array()
            .expect("b")
            .iter()
            .map(|b| b["kind"].as_str().unwrap_or(""))
            .collect::<Vec<_>>(),
        ["h1", "h2", "p", "list", "faq"]
    );
    assert_eq!(p["outline"]["meta"], "m");

    // LinkedIn and the newsletter.
    ai.fails(
        "social_post_save",
        json!({ "text": "too short" }),
        "at least 40",
    )
    .await;
    let post = ai.ok("social_post_save", json!({ "text": "Renewals slip when nobody owns the date. Here's how legal ops teams fix it.\nMore below." })).await;
    assert_eq!(
        (post["account"].clone(), post["state"].clone()),
        (json!("page"), json!("review"))
    );
    assert!(
        post["slot"]
            .as_str()
            .is_some_and(|s| s.ends_with(":00:00.000Z"))
    );
    let issue = ai.ok("newsletter_issue_save", json!({ "subject": "December notes", "preview": "What changed", "markdown": format!("## Hello\n\n{}\n\n[Read more](https://fernway.com/blog)\n\n---", "A line about renewals. ".repeat(12)) })).await;
    assert_eq!(
        (issue["no"].clone(), issue["blocks"].clone()),
        (json!(1), json!(4))
    );
    assert_eq!(
        ai.ok("newsletter_get", json!({})).await["issues"]
            .as_array()
            .expect("i")
            .len(),
        1
    );
    assert_eq!(
        ai.ok("social_get", json!({})).await["posts"]
            .as_array()
            .expect("p")
            .len(),
        1
    );

    // What's waiting.
    let w = ai.ok("review_list", json!({})).await;
    let what: Vec<&str> = w["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|i| i["what"].as_str().unwrap_or(""))
        .collect();
    assert!(
        what.contains(&"Draft to review: “Contract renewal reminders”"),
        "{what:?}"
    );
    assert!(
        what.iter()
            .any(|x| x.starts_with("LinkedIn post to review"))
    );
    assert!(what.contains(&"Issue #1 to review: “December notes”"));

    // ABM (this company has its own ABM: the list changes only in ABM), PR, plays, creatives, video.
    let abm = ai.ok("abm_accounts", json!({})).await;
    assert_eq!(abm["accounts"], json!([]));
    ai.fails(
        "abm_add_accounts",
        json!({ "domains": ["acme.com"] }),
        "Nothing added",
    )
    .await;
    ai.fails("abm_accounts", json!({ "tier": 4 }), "abm_accounts: tier")
        .await;
    assert_eq!(ai.ok("pr_pitches", json!({})).await["pitches"], json!([]));
    assert_eq!(
        ai.ok("pr_journalists", json!({ "search": "x" })).await["journalists"],
        json!([])
    );
    ai.fails(
        "pr_pitch_draft",
        json!({ "journalist_ids": ["j1"], "title": "t", "subject": "s", "body": "b".repeat(90) }),
        "None of those journalists",
    )
    .await;
    assert_eq!(ai.ok("list_plays", json!({})).await, json!([]));
    ai.fails(
        "ad_ask_approval",
        json!({ "ids": ["00000000-0000-0000-0000-000000000000"] }),
        "None of those ideas",
    )
    .await;
    ai.fails(
        "presenter_video_make",
        json!({ "script": "hi", "presenter_id": "x" }),
        // Two words are fine: it goes on to the key it films with; with no AI signed in here, it asks for that first.
        if gtm_areas::video::Video::from_env(db.clone())
            .engine()
            .await
            .is_some()
        {
            "key"
        } else {
            gtm_areas::video::NEED_AI
        },
    )
    .await;
    ai.fails(
        "presenter_make",
        json!({ "persona": "a finance manager" }),
        // No fal / Higgsfield key in the test company: nothing is made, it says what to add.
        "key",
    )
    .await;
    assert_eq!(ai.ok("presenters_list", json!({})).await, json!([]));
    ai.fails(
        "trash_table",
        json!({ "table_id": "nope" }),
        "list_tables shows yours",
    )
    .await;

    // A read-only key: tools that change things aren't there, and every call is in the audit log.
    ro.fails(
        "company_update",
        json!({ "company": "X" }),
        "Tool company_update not found",
    )
    .await;
    assert_eq!(ro.ok("company_get", json!({})).await["company"], "Fernway");
    let audited: i64 =
        sqlx::query_scalar("select count(*) from action_audit where tool = 'company_get'")
            .fetch_one(&db)
            .await
            .expect("audit");
    assert!(audited >= 2);
}
