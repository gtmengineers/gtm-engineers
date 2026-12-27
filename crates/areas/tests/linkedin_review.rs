//! Reviewing a list before LinkedIn shows every person on it, past the first 2,000 rows.
use serde_json::{Value, json};

#[tokio::test]
async fn review_sees_every_row() {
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
    let t = gtm_engine::tables::create_table(&db, &ws, "People", "person")
        .await
        .expect("table")
        .to_string();
    let rows: Vec<Value> = (0..2050)
        .map(|i| json!({ "full_name": format!("Person {i}"), "linkedin_url": format!("https://www.linkedin.com/in/p{i}") }))
        .collect();
    gtm_engine::tables::add_rows(&db, &t, &rows, "test")
        .await
        .expect("rows");
    let seen = gtm_areas::outbound::linkedin_send::review_linkedin(&db, &t)
        .await
        .expect("review");
    assert_eq!(seen.len(), 2050);
}
