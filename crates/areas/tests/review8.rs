//! The sidebar search finds the company's own records as they are after a forget (this replaces a test run), on real Postgres.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use gtm_db::testing::TempPg;
use sqlx::PgPool;

const CO: &str = "00000000-0000-4000-8000-0000000000d8";
const ANN: &str = "00000000-0000-4000-8000-0000000000a8";

async fn setup() -> Option<(TempPg, PgPool)> {
    let Some(pg) = TempPg::start().await else {
        assert!(
            std::env::var_os("PG_BIN").is_none(),
            "Postgres didn't start or a migration failed"
        );
        eprintln!("skipped: no Postgres binaries");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let here = std::env::var("CARGO_MANIFEST_DIR").expect("run by cargo");
    gtm_db::migrate::migrate(
        &db,
        &std::path::Path::new(&here).join("../../migrations"),
        |_| {},
    )
    .await
    .expect("migrations");
    sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'Brightloom')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("workspace");
    sqlx::query(
        "insert into users (id, email, name) values ($1::uuid, 'ann@example.com', 'Ann Lee')",
    )
    .bind(ANN)
    .execute(&db)
    .await
    .expect("user");
    Some((pg, db))
}

#[tokio::test]
async fn find_still_shows_work_after_a_forget() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    sqlx::query("insert into memory_notes (company_id, text, kind, forgotten_at) values ($1::uuid, 'Brightloom is in acquisition talks with Tallyspring', 'fact', now())")
        .bind(CO)
        .execute(&db)
        .await
        .expect("note");
    // A LinkedIn post saved before the forget, waiting for review in Work, and one with nothing forgotten in it.
    sqlx::query(
        "insert into needs_attention (company_id, id, agent, grp, title, sub) values
           ($1::uuid, 'li-1', 'linkedin', 'needs', 'LinkedIn post: Tallyspring acquisition announcement', 'Draft · Tallyspring acquisition talks'),
           ($1::uuid, 'li-2', 'linkedin', 'needs', 'LinkedIn post: Spring announcement of the new pricing', 'Draft')",
    )
    .bind(CO)
    .execute(&db)
    .await
    .expect("work");
    for q in ["announcement", "Tallyspring", "acquisition"] {
        let rows = gtm_areas::b::find::find(&db, CO, ANN, q)
            .await
            .expect("find");
        let t = serde_json::Value::Array(rows.clone())
            .to_string()
            .to_lowercase();
        assert!(
            t.contains("tallyspring acquisition announcement"),
            "search for {q:?} lost a Work item: {t}"
        );
        if q == "announcement" {
            assert!(
                t.contains("new pricing"),
                "other Work items still found: {t}"
            );
        }
    }
}
