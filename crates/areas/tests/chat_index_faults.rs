//! The chat list (and recall's quoted "From earlier" block) never goes out unfiltered when the
//! forgetting metadata can't be read. The query is made to fail on its own (a database role without the read it needs)
//! while the chat query still works: the list is left out, never sent with the forgotten fact in it.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use gtm_areas::b::chat_index;
use gtm_areas::b::chat_store as store;
use gtm_db::testing::TempPg;
use sqlx::{Executor, PgPool};

const CO: &str = "00000000-0000-4000-8000-0000000000c6";
const ME: &str = "00000000-0000-4000-8000-0000000000a6";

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
    sqlx::query("insert into users (id, email) values ($1::uuid, 'sam@example.com')")
        .bind(ME)
        .execute(&db)
        .await
        .expect("user");
    store::ensure(&db, CO, "c-acq", Some(ME), "chief")
        .await
        .expect("chat");
    for (i, (role, text)) in [
        (
            "user",
            "Confidential: we're quietly talking to Tallyspring about acquiring them.",
        ),
        ("assistant", "Understood."),
    ]
    .iter()
    .enumerate()
    {
        store::append(
            &db,
            CO,
            "c-acq",
            role,
            text,
            None,
            Some(&format!("k{i}")),
            None,
        )
        .await
        .expect("append");
    }
    sqlx::query("update chat set summary = 'Sam shared that Brightloom is quietly talking to Tallyspring about an acquisition. Also: the webinar is Jan 14.' where id = 'c-acq'")
        .execute(&db)
        .await
        .expect("summary");
    sqlx::query("insert into memory_notes (company_id, text, kind, forgotten_at) values ($1::uuid, 'Confidential: Brightloom is in acquisition talks with Tallyspring; use this for positioning only and never mention it in any copy', 'fact', now())")
        .bind(CO)
        .execute(&db)
        .await
        .expect("note");
    Some((pg, db))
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

async fn check_fails_closed(db: &PgPool, what: &str) {
    // The chat query itself works under this role.
    let n: i64 = sqlx::query_scalar("select count(*) from chat c where exists (select 1 from chat_message m where m.chat_id = c.id)")
        .fetch_one(db)
        .await
        .expect("chat query works");
    assert_eq!(n, 1);
    let b = chat_index::block(db, CO, ME, "c-new").await;
    assert!(
        !b.to_lowercase().contains("tallyspring"),
        "{what}: the list went out unfiltered: {b}"
    );
    assert_eq!(b, "", "{what}: the list is left out");
    // Recall (the quoted "From earlier" block) can't say it either.
    let r = gtm_areas::b::memory::recall(db, CO, ME, "c-new", "what about Tallyspring?").await;
    assert!(!r.to_lowercase().contains("tallyspring"), "{what}: {r}");
}

#[tokio::test]
async fn chat_list_fails_closed_when_forgetting_metadata_is_unreadable() {
    let Some((pg, db)) = setup().await else {
        return;
    };
    // Control: with every read, the list is there and the fact is filtered out.
    let b = chat_index::block(&db, CO, ME, "c-new").await;
    assert!(
        b.contains("webinar is Jan 14") && !b.to_lowercase().contains("tallyspring"),
        "{b}"
    );

    for sql in [
        "create role idx_no_notes nologin",
        "grant usage on schema pipeline, public to idx_no_notes",
        "grant select on chat, chat_message to idx_no_notes",
    ] {
        sqlx::query(sql).execute(&db).await.expect(sql);
    }

    let no_notes = as_role(&pg.url, "idx_no_notes").await;
    assert!(
        gtm_areas::b::memory::forgotten_facts(&no_notes, CO)
            .await
            .is_err(),
        "fault 1 is injected"
    );
    check_fails_closed(&no_notes, "forgotten notes unreadable").await;
}
