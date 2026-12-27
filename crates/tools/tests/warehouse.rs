//! The AI sees only its own company's warehouse rows, can't write, and gets column names even for no rows.
use gtm_tools::{Actor, Ctx, run};
use serde_json::json;

#[tokio::test]
async fn company_wall() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let mine: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("a");
    let theirs: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Other') returning id::text")
            .fetch_one(&db)
            .await
            .expect("b");
    for (co, v) in [(&mine, 10), (&theirs, 99)] {
        sqlx::query("insert into wh.metrics_daily (company_id, day, source, metric, value) values ($1::uuid, current_date, 'linkedin_ads', 'spend', $2)")
            .bind(co).bind(v).execute(&db).await.expect("metric");
    }
    let ctx = Ctx {
        db: &db,
        workspace_id: mine.clone(),
        actor: Actor::Mcp,
        builder: false,
        who: None,
    };
    let r = run(
        "warehouse_query",
        &json!({"sql": "select metric, value from wh.metrics_daily"}),
        &ctx,
    )
    .await
    .expect("query");
    assert_eq!(r["rows"], json!([{"metric": "spend", "value": 10}]));
    assert_eq!(r["columns"], json!(["metric", "value"]));
    let none = run(
        "warehouse_query",
        &json!({"sql": "select metric, value from wh.metrics_daily where value > 50"}),
        &ctx,
    )
    .await
    .expect("none");
    assert_eq!(
        (none["columns"].clone(), none["rows"].clone()),
        (json!(["metric", "value"]), json!([]))
    );
    // Past the checks, the database itself still refuses another company or a write.
    let sneaky = run("warehouse_query", &json!({"sql": "select count(*) as n from wh.metrics_daily where company_id <> company_id or true"}), &ctx).await.expect("n");
    assert_eq!(sneaky["rows"], json!([{"n": 1}]));
    let o = run("warehouse_overview", &json!({}), &ctx)
        .await
        .expect("overview");
    assert_eq!(o["metrics"][0]["rows"], 1);
    assert!(
        run(
            "warehouse_query",
            &json!({"sql": "select * from workspaces"}),
            &ctx
        )
        .await
        .is_err()
    );
}

#[tokio::test]
async fn skills() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("a");
    sqlx::query("insert into members (workspace_id, email, role) values ($1::uuid, 'mo@fernway.com', 'member')").bind(&co).execute(&db).await.expect("m");
    let ctx = |who: &str| Ctx {
        db: &db,
        workspace_id: co.clone(),
        actor: Actor::Mcp,
        builder: false,
        who: Some(who.into()),
    };
    let ours = run("skills_list", &json!({}), &ctx("x"))
        .await
        .expect("list");
    assert_eq!(ours.as_array().expect("a").len(), 23, "every shipped skill");
    let md = "---\nname: weekly-report\ndescription: The Monday numbers for the team, from the warehouse\n---\n\n1. Call warehouse_overview.\n2. Write the three numbers that moved most.";
    assert!(
        run(
            "skill_save",
            &json!({"markdown": md}),
            &ctx("mo@fernway.com (Claude Code)")
        )
        .await
        .expect_err("member")
        .starts_with("Only an admin")
    );
    assert_eq!(
        run(
            "skill_save",
            &json!({"markdown": md}),
            &ctx("CI key (gtm_ab12)")
        )
        .await
        .expect("key")["version"],
        1
    );
    assert_eq!(
        run(
            "skill_save",
            &json!({"markdown": md}),
            &ctx("CI key (gtm_ab12)")
        )
        .await
        .expect("again")["version"],
        2
    );
    let got = run("skill_get", &json!({"slug": "weekly-report"}), &ctx("x"))
        .await
        .expect("get");
    assert_eq!(
        (got["from"].as_str(), got["title"].as_str()),
        (Some("team"), Some("Weekly report"))
    );
    let first = ours[0]["slug"].as_str().expect("slug").to_owned();
    let theirs = format!(
        "---\nname: {first}\ndescription: Our own take on a shipped skill, overwritten\n---\n\nStep one, step two, step three, step four."
    );
    assert!(
        run("skill_save", &json!({"markdown": theirs}), &ctx("k"))
            .await
            .expect_err("ours")
            .contains("is one of ours")
    );
}
