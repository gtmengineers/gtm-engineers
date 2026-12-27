//! search_companies with hiring_roles (the app's searchIntoTable): the list starts from job posts and each row shows
//! the post; set_brief keeps the chosen ICP. Mock data, real Postgres.
use gtm_tools::{Actor, Ctx, run};
use serde_json::json;

#[tokio::test]
async fn hiring_roles_start_the_list() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    gtm_areas::outbound::force_mock();
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let ws: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let c = Ctx {
        db: &db,
        workspace_id: ws.clone(),
        actor: Actor::Mcp,
        builder: false,
        who: Some("Ann (Claude Code)".into()),
    };
    let t = run("create_table", &json!({ "name": "Law firms" }), &c)
        .await
        .expect("table");
    let tid = t["table_id"].as_str().expect("tid").to_owned();
    let v = run(
        "set_brief",
        &json!({ "table_id": tid, "brief": { "icp_id": "none", "industry": "legal" } }),
        &c,
    )
    .await
    .expect("brief");
    assert_eq!(v["brief"]["icp_id"], "none");
    let v = run(
        "search_companies",
        &json!({ "table_id": tid, "hiring_roles": ["Account Executive"], "limit": 5 }),
        &c,
    )
    .await
    .expect("search");
    assert_eq!(v["source"], "job posts", "{v}");
    assert!(v["added"].as_u64().unwrap_or(0) > 0, "{v}");
    let post: Option<String> = sqlx::query_scalar(
        "select c.value->>'display' from cells c join columns col on col.id = c.column_id where col.table_id::text = $1 and col.key = 'hiring_post' limit 1",
    )
    .bind(&tid)
    .fetch_optional(&db)
    .await
    .expect("cells")
    .flatten();
    assert!(
        post.as_deref()
            .is_some_and(|p| p.starts_with("Account Executive")),
        "{post:?}"
    );
    // Several countries: each one is searched, the number asked for is shared, and one that can't be read asks first.
    let v = run(
        "search_companies",
        &json!({ "table_id": tid, "hiring_roles": ["Controller"], "countries": ["United States", "Germany"], "limit": 5 }),
        &c,
    )
    .await
    .expect("two countries");
    assert!(v["not_searched"].is_null(), "{v}");
    let asked: Vec<serde_json::Value> = sqlx::query_scalar(
        "select request from provider_calls where operation = 'companies.hiring' and request->>'role' = 'Controller' order by created_at, id",
    )
    .fetch_all(&db)
    .await
    .expect("calls");
    let mut places: Vec<&str> = asked.iter().filter_map(|a| a["country"].as_str()).collect();
    places.sort_unstable();
    assert_eq!(places, ["DE", "US"], "{asked:?}");
    assert!(asked.iter().all(|a| a["limit"] == 5), "{asked:?}");
    let e = run(
        "search_companies",
        &json!({ "table_id": tid, "hiring_roles": ["Auditor"], "countries": ["Germany", "Narnia"], "limit": 5 }),
        &c,
    )
    .await
    .expect_err("asks");
    assert!(e.contains("Narnia"), "{e}");
    let paid: i64 = sqlx::query_scalar(
        "select count(*) from provider_calls where request->>'role' = 'Auditor'",
    )
    .fetch_one(&db)
    .await
    .expect("none");
    assert_eq!(paid, 0);
    let e = run(
        "search_companies",
        &json!({ "table_id": tid, "hiring_roles": ["a", "b", "c", "d", "e"] }),
        &c,
    )
    .await;
    assert!(e.is_err(), "at most 4 roles");
}
