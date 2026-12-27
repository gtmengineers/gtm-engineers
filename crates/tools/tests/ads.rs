//! The ad and data-tools tools on a server without live data: findings saved for a research pass, approval before
//! pictures, stand-in pictures, approve, input checks, and the data tools catalog on samples. No network.
use gtm_tools::{Actor, Ctx, run};
use serde_json::{Value, json};
use std::time::Duration;

#[tokio::test]
async fn ad_and_data_tools() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    assert!(
        std::env::var("TREG_TOKEN").is_err(),
        "run without a data token"
    );
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let rid: String = sqlx::query_scalar("insert into ad_research (company_id, url, status, evidence) values ($1::uuid, 'https://fernway.com', 'ready', $2) returning id::text")
        .bind(&co)
        .bind(json!({ "reddit": [{ "title": "Close takes two weeks" }], "brand": { "name": "Fernway", "own": true } }))
        .fetch_one(&db)
        .await
        .expect("research");
    let ctx = Ctx {
        db: &db,
        workspace_id: co,
        actor: Actor::Mcp,
        builder: false,
        who: Some("Ann (Claude Code)".into()),
    };

    let saved = run("ad_save_findings", &json!({ "research_id": rid, "pains": [{ "text": "Slow close", "quote": "Close takes two weeks" }], "ideas": [{ "headline": "Close in 3 days", "picture_idea": "A calendar" }] }), &ctx).await.expect("save");
    assert_eq!(saved["saved"]["pains"], 1);
    let idea = saved["idea_ids"][0].as_str().expect("idea").to_owned();
    let got = run("ad_research_get", &json!({ "id": rid }), &ctx)
        .await
        .expect("get");
    assert_eq!(
        got["ideas"][0]["written_by"],
        json!(null),
        "the list shows ideas without who wrote them"
    );
    assert_eq!(
        run("ad_ideas", &json!({ "status": "proposed" }), &ctx)
            .await
            .expect("ideas")["ideas"][0]["written_by"],
        "Ann (Claude Code)"
    );
    assert!(
        run("ad_ideas", &json!({ "status": "nope" }), &ctx)
            .await
            .is_err()
    );

    assert!(
        run(
            "ad_make",
            &json!({ "idea_ids": [idea], "sizes": ["li-1x1"] }),
            &ctx
        )
        .await
        .expect_err("unapproved")
        .starts_with("Approve the idea first")
    );
    assert!(
        run(
            "ad_make",
            &json!({ "idea_ids": [idea], "sizes": ["tiktok"] }),
            &ctx
        )
        .await
        .expect_err("size")
        .contains("sizes")
    );
    assert!(
        run(
            "ad_make",
            &json!({ "idea_ids": [idea], "sizes": ["li-1x1"], "versions": 5 }),
            &ctx
        )
        .await
        .expect_err("versions")
        .contains("versions")
    );
    assert!(
        run("ad_ask_approval", &json!({ "ids": [] }), &ctx)
            .await
            .is_err()
    );
    // The AI can't approve: it asks, and the person says yes on their Home.
    let asked = run(
        "ad_ask_approval",
        &json!({ "ids": [idea], "why": "Strongest pain" }),
        &ctx,
    )
    .await
    .expect("ask");
    assert_eq!(asked["waiting_on_person"], true, "{asked}");
    let card: (String, Value) = sqlx::query_as("select title, reasoning from todo_cards where company_id = $1 and kind = 'yes' and source = 'ai'")
        .bind(&ctx.workspace_id)
        .fetch_one(ctx.db)
        .await
        .expect("card");
    assert_eq!(card.0, "Approve an ad idea your AI picked");
    assert_eq!(card.1["suggest"], "Strongest pain");
    sqlx::query("update ad_concepts set status = 'approved' where id::text = $1")
        .bind(&idea)
        .execute(ctx.db)
        .await
        .expect("person approves");
    let made = run(
        "ad_make",
        &json!({ "idea_ids": [idea], "sizes": ["li-1x1"] }),
        &ctx,
    )
    .await
    .expect("make");
    assert_eq!(made["note"], "Sample pictures (live data isn't connected).");
    let id = made["creatives"][0]["id"].as_str().expect("id").to_owned();
    let mut c = json!(null);
    for _ in 0..100 {
        c = run("creative_get", &json!({ "id": id }), &ctx)
            .await
            .expect("get");
        if c["status"] != "making" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(
        (c["status"].as_str(), c["width"].as_i64()),
        (Some("made"), Some(1024)),
        "{c}"
    );
    assert!(c.get("view_url").is_some());
    assert!(
        run(
            "ad_edit",
            &json!({ "creative_id": id, "instruction": "x", "box": { "x": 0.1 } }),
            &ctx
        )
        .await
        .expect_err("box")
        .contains("box")
    );
    assert!(
        run(
            "ad_remix",
            &json!({ "creative_id": id, "change": "wider", "size": "huge" }),
            &ctx
        )
        .await
        .expect_err("size")
        .contains("size")
    );
    assert!(
        run(
            "creative_ask_approval",
            &json!({ "ids": ["not-an-id"] }),
            &ctx
        )
        .await
        .is_err()
    );
    let asked = run("creative_ask_approval", &json!({ "ids": [id] }), &ctx)
        .await
        .expect("ask");
    assert_eq!(asked["asked"], "Approve a creative for ads");
    sqlx::query("update creatives set status = 'approved' where id::text = $1")
        .bind(&id)
        .execute(ctx.db)
        .await
        .expect("person approves");
    assert_eq!(
        run("creatives_list", &json!({ "status": "approved" }), &ctx)
            .await
            .expect("list")
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    assert!(
        run("creatives_list", &json!({ "limit": 500 }), &ctx)
            .await
            .is_err()
    );
    assert!(
        run("ad_research", &json!({ "url": "localhost" }), &ctx)
            .await
            .expect_err("guard")
            .contains("public website")
    );

    // The data tools catalog: found by job, at most 25, run on samples without a token.
    let found = run("tools_find", &json!({ "query": "work email" }), &ctx)
        .await
        .expect("find");
    let list = found.as_array().expect("list");
    assert!(!list.is_empty() && list.len() <= 25);
    assert!(
        run("tools_find", &json!({ "agent": "ads" }), &ctx)
            .await
            .is_err()
    );
    assert!(
        run("tool_run", &json!({ "id": "nope", "input": {} }), &ctx)
            .await
            .is_err()
    );
    assert!(
        run("tool_run", &json!({ "id": list[0]["id"] }), &ctx)
            .await
            .expect_err("input")
            .contains("input")
    );
}
