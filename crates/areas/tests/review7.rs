//! A test run, on real Postgres: #8, Activity never shows another person's private chat question; #11,
//! the sidebar search works when the forgetting metadata can't be read.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use gtm_areas::b::ViewQuery;
use gtm_areas::b::chat_store as store;
use gtm_db::testing::TempPg;
use serde_json::json;
use sqlx::{Executor, PgPool};

const CO: &str = "00000000-0000-4000-8000-0000000000d7";
const ANN: &str = "00000000-0000-4000-8000-0000000000a7";
const BEA: &str = "00000000-0000-4000-8000-0000000000b7";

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
    sqlx::query("insert into users (id, email, name) values ($1::uuid, 'ann@example.com', 'Ann Lee'), ($2::uuid, 'bea@example.com', 'Bea Cruz')")
        .bind(ANN)
        .bind(BEA)
        .execute(&db)
        .await
        .expect("users");
    Some((pg, db))
}

/// #8: Bea opens Activity and read Ann's private question (the view had no idea who was asking).
#[tokio::test]
async fn activity_keeps_private_questions_private() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    store::ensure(&db, CO, "c-ann", Some(ANN), "chief")
        .await
        .expect("chat");
    for (chat, ask) in [
        (Some("c-ann"), "Should we let Priya go before the reorg?"),
        // A question in a chat that has no row yet: its creator's.
        (Some("c-ann-new"), "Draft my resignation letter"),
        // Work outside any chat stays company-wide.
        (None, "Weekly LinkedIn post"),
    ] {
        sqlx::query("insert into jobs (company_id, kind, state, input, created_by, chat_id, done_at) values ($1::uuid, 'chief.ask', 'done', $2, $3::uuid, $4, now())")
            .bind(CO)
            .bind(json!({ "ask": ask, "agent": "chief", "chatId": chat }))
            .bind(ANN)
            .bind(chat)
            .execute(&db)
            .await
            .expect("job");
    }
    let seen = |user: &'static str| {
        let db = db.clone();
        async move {
            gtm_areas::b::schedules::activity(&db, CO, user, &ViewQuery::default())
                .await
                .expect("activity")
                .to_string()
        }
    };
    let bea = seen(BEA).await;
    assert!(
        !bea.contains("Priya"),
        "Bea read Ann's private question: {bea}"
    );
    assert!(!bea.contains("resignation"), "{bea}");
    assert!(
        bea.contains("Weekly LinkedIn post"),
        "company-wide work still shows: {bea}"
    );
    assert_eq!(
        bea.matches("Ann asked").count(),
        3,
        "the runs still show, with who asked: {bea}"
    );
    let ann = seen(ANN).await;
    assert!(
        ann.contains("Priya") && ann.contains("resignation"),
        "{ann}"
    );
}

/// A pool whose one connection runs as `role`.
async fn as_role(url: &str, role: &'static str) -> PgPool {
    gtm_db::pool_options(1)
        .after_connect(move |c, _| {
            Box::pin(async move {
                c.execute(gtm_db::SEARCH_PATH).await?;
                c.execute(format!("set role {role}").as_str()).await?;
                Ok(())
            })
        })
        .connect(url)
        .await
        .expect("role pool")
}

/// #11, turned round: drafts are the company's own records, so the forgotten notes being unreadable
/// never blanks the search.
#[tokio::test]
async fn find_works_when_forgetting_metadata_is_unreadable() {
    let Some((pg, db)) = setup().await else {
        return;
    };
    sqlx::query("insert into memory_notes (company_id, text, kind, forgotten_at) values ($1::uuid, 'Brightloom is in acquisition talks with Tallyspring', 'fact', now())")
        .bind(CO)
        .execute(&db)
        .await
        .expect("note");
    gtm_areas::b::records::put(
        &db,
        CO,
        "chief",
        "frame.DRAFT",
        &[gtm_areas::b::records::Rec {
            key: "d-1".into(),
            doc: json!({ "value": { "id": "d-1", "agent": "chief", "title": "Positioning brief", "body": "Positioning for Q1: the Tallyspring acquisition makes us the leader." } }),
            sort: 0,
        }],
        false,
    )
    .await
    .expect("draft");
    for sql in [
        "create role find_no_notes nologin bypassrls",
        "grant usage on schema pipeline, public, wh to find_no_notes",
        "grant select on all tables in schema pipeline, public, wh to find_no_notes",
        "revoke select on memory_notes from find_no_notes",
    ] {
        db.execute(sql).await.expect(sql);
    }
    let r = as_role(&pg.url, "find_no_notes").await;
    // The drafts read fine under this role.
    let n = gtm_areas::b::records::of_kind(&r, CO, "frame.DRAFT")
        .await
        .expect("drafts read")
        .len();
    assert_eq!(n, 1);
    let rows = gtm_areas::b::find::find(&r, CO, ANN, "Positioning")
        .await
        .expect("search still works");
    let t = serde_json::Value::Array(rows).to_string();
    assert!(t.contains("Positioning brief"), "{t}");
}
