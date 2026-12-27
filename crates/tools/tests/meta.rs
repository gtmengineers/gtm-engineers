//! The Meta tools answer in the customer's words before anything is connected, and check their inputs.
use gtm_tools::{Actor, Ctx, run};
use serde_json::json;

#[tokio::test]
async fn meta_tools_before_connecting() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ctx = Ctx {
        db: &db,
        workspace_id: co,
        actor: Actor::Mcp,
        builder: false,
        who: Some("Ann (Claude Code)".into()),
    };
    let e = run("meta_ad_sets", &json!({}), &ctx)
        .await
        .expect_err("not connected");
    assert_eq!(e, "Connect Meta Ads first (Connections → Meta Ads)");
    let e = run("meta_upload_paused_ad", &json!({ "ad_set_id": "1", "headline": "h", "primary_text": "p", "link": "https://x.com", "cta": "BUY" }), &ctx).await.expect_err("bad cta");
    assert!(e.contains("cta"), "{e}");
    let r = run("media_buyer_rules", &json!({}), &ctx)
        .await
        .expect("defaults");
    assert_eq!(
        (r["enabled"].as_bool(), r["pause_after_x"].as_i64()),
        (Some(false), Some(2))
    );
    assert!(
        run("media_buyer_set_rules", &json!({ "raise_pct": 90 }), &ctx)
            .await
            .is_err()
    );
    let r = run(
        "media_buyer_set_rules",
        &json!({ "target_cpl_usd": 40 }),
        &ctx,
    )
    .await
    .expect("set");
    assert_eq!(r["target_cpl_usd"], 40);
    assert_eq!(
        run("ads_what_won", &json!({}), &ctx).await.expect("won"),
        json!([])
    );
    assert_eq!(
        run("media_buyer_run", &json!({}), &ctx).await.expect("run"),
        json!({ "suggested": [] })
    );
}

/// #9: an AI over MCP can ask for automatic pausing but not switch it on: that is a person's yes. Runs on the
/// old code too, where it was switched on at once.
#[tokio::test]
async fn f09_an_ai_cannot_switch_on_automatic_pausing() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ctx = Ctx {
        db: &db,
        workspace_id: co,
        actor: Actor::Mcp,
        builder: false,
        who: Some("Ann (Claude Code)".into()),
    };
    run(
        "media_buyer_set_rules",
        &json!({ "enabled": true, "target_cpl_usd": 40, "auto_pause": true }),
        &ctx,
    )
    .await
    .expect("asked");
    let r = run("media_buyer_rules", &json!({}), &ctx)
        .await
        .expect("rules");
    assert_ne!(r["auto_pause"], true, "the AI authorised itself: {r}");
}
