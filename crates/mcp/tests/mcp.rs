//! The MCP server as Claude Code drives it: handshake, tool list per caller, a table built and run end to end,
//! ask_user ending the turn in a thread, a read-only outside key refused and audited.
use gtm_mcp::{Outside, Server};
use serde_json::{Value, json};

async fn call(s: &Server, name: &str, args: Value) -> Value {
    let r = s.handle(&json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":args}})).await.expect("reply");
    let res = &r["result"];
    let text = res["content"][0]["text"].as_str().expect("text");
    assert!(res["isError"].is_null(), "{name}: {text}");
    serde_json::from_str(text).expect("json")
}

#[tokio::test]
async fn claude_code_session() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let ws: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let own = Server {
        db: db.clone(),
        workspace_id: ws.clone(),
        thread: None,
        outside: None,
        host: None,
    };

    let hi = own.handle(&json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"claude-code","version":"2"}}})).await.expect("init");
    assert_eq!(hi["result"]["serverInfo"]["name"], "gtm-engineers");
    assert!(
        hi["result"]["instructions"]
            .as_str()
            .is_some_and(|i| i.contains("review_list"))
    );
    assert!(
        own.handle(&json!({"jsonrpc":"2.0","method":"notifications/initialized"}))
            .await
            .is_none()
    );
    let list = own
        .handle(&json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}))
        .await
        .expect("list");
    let names: Vec<&str> = list["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .map(|t| t["name"].as_str().expect("name"))
        .collect();
    assert_eq!(names.len(), 114, "116 less ask_user and propose_plan");
    assert!(names.contains(&"list_lookups") && !names.contains(&"ask_user"));

    let t = call(&own, "create_table", json!({"name":"Agencies"})).await["table_id"]
        .as_str()
        .expect("id")
        .to_owned();
    assert_eq!(
        call(
            &own,
            "set_brief",
            json!({"table_id":t,"brief":{"industry":"agencies","offer":"x"}})
        )
        .await["missing_required"],
        json!(["employees_min", "countries", "personas"])
    );
    assert_eq!(call(&own, "add_rows", json!({"table_id":t,"rows":[{"company":"A","domain":"a.com"},{"company":"B","domain":"b.com"}]})).await["added"], 2);
    call(&own, "add_column", json!({"table_id":t,"column":{"key":"loud","name":"Loud","kind":"formula","config":{"expr":"{{company}} + '!'"}}})).await;
    let run = call(
        &own,
        "run_columns",
        json!({"table_id":t,"column_keys":["loud"]}),
    )
    .await;
    assert_eq!(run["cells"], 2);
    let desc = call(&own, "describe_table", json!({"table_id":t})).await;
    assert_eq!(
        (desc["name"].as_str(), desc["rows"].as_i64()),
        (Some("Agencies"), Some(2))
    );
    let ops = call(&own, "list_operations", json!({})).await;
    assert!(ops.as_array().expect("ops").len() > 30);

    // Someone else's table is not there.
    let other: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Other') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws2");
    let theirs = Server {
        db: db.clone(),
        workspace_id: other,
        thread: None,
        outside: None,
        host: None,
    };
    let r = theirs.handle(&json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"describe_table","arguments":{"table_id":t}}})).await.expect("r");
    assert_eq!(
        (
            r["result"]["isError"].as_bool(),
            r["result"]["content"][0]["text"].as_str()
        ),
        (
            Some(true),
            Some(format!("Error: No table with id \"{t}\" · list_tables shows yours").as_str())
        )
    );

    // In a thread: ask_user parks the question and ends the turn; calls are logged.
    let th: String = sqlx::query_scalar(
        "insert into agent_threads (workspace_id) values ($1::uuid) returning id::text",
    )
    .bind(&ws)
    .fetch_one(&db)
    .await
    .expect("thread");
    let panel = Server {
        db: db.clone(),
        workspace_id: ws.clone(),
        thread: Some(th.clone()),
        outside: None,
        host: None,
    };
    let r = panel.handle(&json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"ask_user","arguments":{"question":"Which country?"}}})).await.expect("ask");
    assert!(
        r["result"]["content"][0]["text"]
            .as_str()
            .expect("t")
            .starts_with("Shown to the person")
    );
    let status: String = sqlx::query_scalar("select status from agent_threads where id::text = $1")
        .bind(&th)
        .fetch_one(&db)
        .await
        .expect("st");
    assert_eq!(status, "waiting_user");
    call(&panel, "list_tables", json!({})).await;
    let logged: i64 =
        sqlx::query_scalar("select count(*) from agent_messages where thread_id::text = $1")
            .bind(&th)
            .fetch_one(&db)
            .await
            .expect("n");
    assert_eq!(logged, 3, "ask_user use + list_tables use and result");

    // A read-only key: no tools that change things, refused if called anyway, audited.
    let ro = Server {
        db: db.clone(),
        workspace_id: ws.clone(),
        thread: None,
        outside: Some(Outside {
            scopes: vec!["read".into()],
            actor: "CI key".into(),
            via: "key:gtm_ab12".into(),
            member: None,
        }),
        host: None,
    };
    let list = ro
        .handle(&json!({"jsonrpc":"2.0","id":5,"method":"tools/list"}))
        .await
        .expect("list");
    let n = list["result"]["tools"].as_array().expect("tools").len();
    assert_eq!(n, 40, "only the read tools, as the app lists them");
    let r = ro.handle(&json!({"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"create_table","arguments":{"name":"x"}}})).await.expect("r");
    assert_eq!(r["error"]["code"], -32602);
    call(&ro, "list_tables", json!({})).await;
    let audited: (String, bool, bool) = sqlx::query_as("select tool, writes, ok from action_audit")
        .fetch_one(&db)
        .await
        .expect("audit");
    assert_eq!(audited, ("list_tables".into(), false, true));
}
