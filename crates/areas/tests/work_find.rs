//! A test run against a real Postgres: Work reads as a person would want it (M15: the right agent's face, the chat it
//! came from, no doubled "Draft ready:" prefix, a line of what to do, older versions folded under the newest) and Find
//! searches the company's own work (M7: "cartoon" found nothing though drafts and a chat were on file).
use gtm_areas::b::{ViewQuery, chief, find, records};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn db() -> Option<(gtm_db::testing::TempPg, PgPool)> {
    let pg = gtm_db::testing::TempPg::start().await?;
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    Some((pg, db))
}

#[allow(clippy::too_many_arguments)]
async fn draft(
    db: &PgPool,
    co: &str,
    id: &str,
    agent: &str,
    kind: &str,
    title: &str,
    body: &str,
    job: &str,
    mins_ago: i32,
) {
    let rec = records::Rec {
        key: id.into(),
        doc: json!({ "value": { "id": id, "agent": agent, "kind": kind, "title": title, "body": body } }),
        sort: -mins_ago,
    };
    records::put(db, co, "chief", "frame.DRAFT", &[rec], false)
        .await
        .expect("draft");
    let what = match kind {
        "email" => "Email",
        "plan" => "Plan",
        _ => "Draft",
    };
    sqlx::query(
        "insert into needs_attention (company_id, id, agent, grp, title, sub, primary_action, source, created_at)
         values ($1::uuid, $2, 'chief', 'needs', $3, 'Written in a chat · read it, edit or copy it', $4, $5, now() - make_interval(mins => $6))",
    )
    .bind(co)
    .bind(format!("chief:draft:{id}"))
    .bind(format!("{what} ready: {title}"))
    .bind(json!({ "label": "Open the draft", "open": format!("draft:{id}") }))
    .bind(format!("job:{job}"))
    .bind(mins_ago)
    .execute(db)
    .await
    .expect("need");
}

#[tokio::test]
async fn work_is_shaped_and_find_searches_own_work() {
    let Some((_pg, db)) = db().await else { return };
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Acme') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    // One chat (the "project"), its question's job, and a message that says "cartoon".
    sqlx::query("insert into chat (company_id, id, agent, title) values ($1::uuid, 'chat-cartoon', 'chief', 'Weekly cartoon series')").bind(&co).execute(&db).await.expect("chat");
    sqlx::query("insert into chat_message (company_id, chat_id, seq, role, text) values ($1::uuid, 'chat-cartoon', 1, 'user', 'I want a weekly cartoon series for LinkedIn')").bind(&co).execute(&db).await.expect("msg");
    let job: String = sqlx::query_scalar("insert into jobs (company_id, kind, input, state, chat_id) values ($1::uuid, 'chief.ask', '{\"ask\":\"cartoon\",\"agent\":\"chief\"}', 'done', 'chat-cartoon') returning id::text")
        .bind(&co).fetch_one(&db).await.expect("job");
    // Three versions of one newsletter (newest first by time), and a plan Creatives wrote.
    draft(
        &db,
        &co,
        "d-n3",
        "newsletter",
        "email",
        "Newsletter issue 1, Jan 7 (final)",
        "Final issue",
        &job,
        1,
    )
    .await;
    draft(
        &db,
        &co,
        "d-n2",
        "newsletter",
        "email",
        "Newsletter, Jan 7 v2",
        "Second go",
        &job,
        5,
    )
    .await;
    draft(
        &db,
        &co,
        "d-n1",
        "newsletter",
        "email",
        "Newsletter, Jan 7",
        "First go",
        &job,
        9,
    )
    .await;
    draft(
        &db,
        &co,
        "d-art",
        "creatives",
        "plan",
        "Pipeline Pending: episode 1 art brief",
        "The cartoon's first panel",
        &job,
        3,
    )
    .await;

    let rows = chief::work_rows(&db, &co).await.expect("work");
    let needs: Vec<&Value> = rows
        .iter()
        .filter(|r| r["group"] == json!("needs"))
        .collect();
    assert_eq!(
        needs.len(),
        2,
        "three newsletter versions read as one piece: {needs:#?}"
    );
    let news = needs
        .iter()
        .find(|r| r["id"] == json!("chief:draft:d-n3"))
        .expect("newest stays on top");
    assert_eq!(
        news["name"],
        json!("Newsletter issue 1, Jan 7 (final)"),
        "no doubled prefix"
    );
    assert_eq!(
        news["agent"],
        json!("newsletter"),
        "the face of the agent that wrote it"
    );
    assert_eq!(news["kind"], json!("Newsletter"));
    assert_eq!(
        news["sub"],
        json!("Newsletter · Read it, then approve or copy it")
    );
    assert_eq!(
        news["project"],
        json!("Weekly cartoon series"),
        "grouped by the chat it came from"
    );
    let older: Vec<&str> = news["older"]
        .as_array()
        .expect("older")
        .iter()
        .map(|o| o["id"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(older, ["chief:draft:d-n2", "chief:draft:d-n1"]);
    let art = needs
        .iter()
        .find(|r| r["id"] == json!("chief:draft:d-art"))
        .expect("art");
    assert_eq!(art["agent"], json!("creatives"));
    assert_eq!(art["kind"], json!("Plan"));
    // The count everyone reads is the folded one.
    let v = chief::work(&db, &co, &ViewQuery::default())
        .await
        .expect("view");
    assert_eq!(v["summary"]["needs"], json!(2));

    // Find: the chat (by a word said in it), the drafts (by body), never anything for one letter.
    let hits = find::find(&db, &co, "", "cartoon").await.expect("find");
    let kinds: Vec<(&str, &str)> = hits
        .iter()
        .map(|h| {
            (
                h["kind"].as_str().unwrap_or(""),
                h["id"].as_str().unwrap_or(""),
            )
        })
        .collect();
    assert!(kinds.contains(&("chat", "chat-cartoon")), "{kinds:?}");
    assert!(kinds.contains(&("draft", "d-art")), "{kinds:?}");
    let chat = hits
        .iter()
        .find(|h| h["kind"] == json!("chat"))
        .expect("chat hit");
    assert_eq!(chat["title"], json!("Weekly cartoon series"));
    assert_eq!(chat["href"], json!("/agent/chief"));
    let art = hits
        .iter()
        .find(|h| h["id"] == json!("d-art"))
        .expect("art hit");
    assert_eq!(art["href"], json!("/agent/creatives?open=draft:d-art"));
    // An account opens by its website: ABM's own list keeps other ids, so by this one's it said "isn't on your list".
    sqlx::query("insert into abm_accounts (id, company_id, domain, name, tier) values ('ac_1', $1, 'cartoonco.example', 'CartoonCo', 1)")
        .bind(&co)
        .execute(&db)
        .await
        .expect("account");
    let found = find::find(&db, &co, "", "cartoonco").await.expect("find");
    let account = found
        .iter()
        .find(|h| h["kind"] == json!("account"))
        .expect("account hit");
    assert_eq!(
        account["href"],
        json!("/agent/abm?open=account:cartoonco.example")
    );
    let hits = find::find(&db, &co, "", "cartoon").await.expect("find");
    // Forgetting a note leaves the person's own chats and drafts findable as they are.
    sqlx::query("insert into memory_notes (company_id, text, forgotten_at) values ($1::uuid, 'weekly cartoon series for LinkedIn', now())").bind(&co).execute(&db).await.expect("note");
    let after = find::find(&db, &co, "", "cartoon").await.expect("find");
    assert_eq!(after, hits);
}
