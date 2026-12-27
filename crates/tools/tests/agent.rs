//! The demo agent's whole conversation (WRITER=mock): describe who to reach, answer its questions, approve the plan;
//! it searches, adds the five columns and starts the run. A vague answer gets a follow-up instead of a guess.
use gtm_tools::agent::{self, Input, Writer};
use serde_json::{Value, json};

#[tokio::test]
async fn scripted_build() {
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
    let table = gtm_engine::tables::create_table(&db, &ws, "Untitled table", "company")
        .await
        .expect("table")
        .to_string();
    let th = agent::create_thread(&db, &ws, &table)
        .await
        .expect("thread");
    let send = |i: Input| agent::send(&db, &Writer::Mock, &th, i, 16);

    let v = send(Input::Text(
        "DTC skincare brands that run paid social".into(),
    ))
    .await
    .expect("1");
    assert_eq!(
        (
            v["status"].as_str(),
            v["pending"]["input"]["field"].as_str()
        ),
        (Some("waiting_user"), Some("employees"))
    );
    let v = send(Input::Answer("mid-size".into())).await.expect("vague");
    assert!(
        v["pending"]["input"]["question"]
            .as_str()
            .expect("q")
            .contains("hard to search on")
    );
    send(Input::Answer("11 to 200".into())).await.expect("2");
    send(Input::Answer("United States".into()))
        .await
        .expect("3");
    send(Input::Answer("Founder or CEO, Head of Growth".into()))
        .await
        .expect("4");
    let v = send(Input::Answer("No exclusions".into()))
        .await
        .expect("5");
    assert_eq!(v["status"], "waiting_approval");
    let plan = v["items"]
        .as_array()
        .expect("items")
        .iter()
        .find(|i| i["kind"] == "plan")
        .expect("plan card");
    assert_eq!(plan["columns"].as_array().expect("cols").len(), 5);
    assert!(
        plan["columns"][3].get("config").is_none(),
        "no configs on the card"
    );

    let v = send(Input::Approve {
        approve: true,
        feedback: None,
    })
    .await
    .expect("go");
    assert_eq!(v["status"], "idle");
    let texts: Vec<&str> = v["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter_map(|i| i["text"].as_str())
        .collect();
    assert!(texts.iter().any(|t| t.starts_with("Found ")), "{texts:?}");
    assert!(
        texts.iter().any(|t| t.starts_with("Run started on ")),
        "{texts:?}"
    );
    assert!(texts.last().expect("last").starts_with("Running now."));
    let (name, cols): (String, i64) = sqlx::query_as("select t.name, (select count(*) from columns c where c.table_id = t.id) from tables t where t.id::text = $1")
        .bind(&table).fetch_one(&db).await.expect("t");
    assert_eq!(name, "DTC skincare");
    assert!(cols >= 9, "base columns plus the five planned ({cols})");
}

/// An AI that answers each request with the next of these turns, each a list of tool calls (name, arguments).
async fn scripted_ai(turns: Vec<Vec<(&'static str, Value)>>) -> gtm_ai::Client {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let l = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let addr = l.local_addr().expect("addr");
    tokio::spawn(async move {
        let mut turns = turns.into_iter();
        let mut n = 0;
        while let Ok((mut c, _)) = l.accept().await {
            let mut got = vec![];
            let mut buf = [0u8; 65536];
            loop {
                let k = c.read(&mut buf).await.unwrap_or(0);
                got.extend_from_slice(&buf[..k]);
                let text = String::from_utf8_lossy(&got).to_lowercase();
                let whole = text.split_once("\r\n\r\n").is_some_and(|(h, _)| {
                    let len: usize = h
                        .split("content-length:")
                        .nth(1)
                        .and_then(|x| x.split("\r\n").next())
                        .and_then(|x| x.trim().parse().ok())
                        .unwrap_or(0);
                    got.len() >= h.len() + 4 + len
                });
                if k == 0 || whole {
                    break;
                }
            }
            let calls: Vec<Value> = turns
                .next()
                .unwrap_or_default()
                .into_iter()
                .map(|(name, args)| {
                    n += 1;
                    json!({ "id": format!("call_{n}"), "type": "function", "function": { "name": name, "arguments": args.to_string() } })
                })
                .collect();
            let msg = if calls.is_empty() {
                json!({ "role": "assistant", "content": "Done." })
            } else {
                json!({ "role": "assistant", "content": "", "tool_calls": calls })
            };
            let body =
                json!({ "choices": [{ "message": msg, "finish_reason": "stop" }] }).to_string();
            let _ = c
                .write_all(format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).as_bytes())
                .await;
        }
    });
    gtm_ai::Client::new(gtm_ai::Config {
        key: "test".into(),
        base_url: format!("http://{addr}/v1"),
        model: "test".into(),
        fast_model: "test".into(),
        ..Default::default()
    })
    .expect("client")
}

/// Nothing paid runs before the person's yes, and the yes covers only the search, columns and rows on the plan.
#[tokio::test]
async fn a_yes_binds_what_runs() {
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
    let table = gtm_engine::tables::create_table(&db, &ws, "Untitled table", "company")
        .await
        .expect("table")
        .to_string();
    let th = agent::create_thread(&db, &ws, &table)
        .await
        .expect("thread");
    let search = json!({ "keywords": ["law firms"], "countries": ["United States"], "limit": 5 });
    let fit = json!({ "key": "fit", "name": "Fit", "kind": "judge", "config": { "question": "Fits?", "context": { "company": "{{company}}" }, "accept_above": 0.6, "reject_below": 0.3 } });
    let plan = json!({ "summary": "Law firms", "search": search, "columns": [fit], "estimate_note": "About 5 rows" });
    let ask = |mut s: Value| {
        s["table_id"] = json!(table);
        s
    };
    let run = json!({ "table_id": table, "column_keys": ["fit"] });
    let wide = json!({ "keywords": ["law firms"], "countries": ["United States"], "limit": 100 });
    let ai = scripted_ai(vec![
        // A paid search in the same answer as the plan.
        vec![
            ("search_companies", ask(search.clone())),
            ("propose_plan", plan.clone()),
        ],
        // After the yes: a wider search, a tool with no plan, then the approved search and the column.
        vec![
            ("search_companies", ask(wide)),
            ("tool_run", json!({ "tool": "x", "input": {} })),
            ("search_companies", ask(search.clone())),
            ("add_column", json!({ "table_id": table, "column": fit })),
            ("run_columns", run.clone()),
        ],
        // The same column again, and the same search again.
        vec![
            ("run_columns", run.clone()),
            ("search_companies", ask(search)),
        ],
        vec![],
    ])
    .await;
    let runs = || async {
        sqlx::query_scalar::<_, i64>("select count(*) from runs")
            .fetch_one(&db)
            .await
            .expect("runs")
    };
    let rows = || async {
        sqlx::query_scalar::<_, i64>("select count(*) from rows")
            .fetch_one(&db)
            .await
            .expect("rows")
    };
    let v = agent::send(
        &db,
        &Writer::Api(&ai),
        &th,
        Input::Text("Law firms".into()),
        16,
    )
    .await
    .expect("ask");
    assert_eq!(v["status"], "waiting_approval", "{v}");
    assert_eq!(rows().await, 0, "nothing was searched before the yes");
    assert_eq!(v["pending"]["input"]["rows"], 5);

    let v = agent::send(
        &db,
        &Writer::Api(&ai),
        &th,
        Input::Approve {
            approve: true,
            feedback: None,
        },
        16,
    )
    .await
    .expect("yes");
    let n = rows().await;
    assert!((1..=5).contains(&n), "{n} rows: {v}");
    assert_eq!(runs().await, 1, "one run: {v}");
    let said = v["items"].to_string();
    for why in [
        "isn't the search the person approved",
        "isn't part of a table's plan",
        "more rows is over the 5",
        "has already been done",
    ] {
        assert!(said.contains(why), "{why}: {said}");
    }
}
