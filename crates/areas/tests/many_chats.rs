//! Many chats: with 60 past chats a new chat's prompt lists every one of them (one line each, not only the
//! last 5), and a fact the person asked to forget stays out of that list and out of search_chat even when the kept
//! note was worded differently from the chat ("acquisition talks with Tallyspring" vs "quietly talking to Tallyspring").
#![allow(clippy::unwrap_used, clippy::expect_used)]
use gtm_areas::b::chat_index;
use gtm_areas::b::chat_store as store;
use gtm_areas::b::memory;
use gtm_db::testing::TempPg;
use sqlx::PgPool;

const CO: &str = "00000000-0000-4000-8000-0000000000c5";
const ME: &str = "00000000-0000-4000-8000-0000000000a5";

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
    Some((pg, db))
}

async fn chat(
    db: &PgPool,
    id: &str,
    agent: &str,
    days_ago: i32,
    said: &[(&str, &str)],
    summary: Option<&str>,
) {
    store::ensure(db, CO, id, Some(ME), agent)
        .await
        .expect("chat");
    for (i, (role, text)) in said.iter().enumerate() {
        store::append(db, CO, id, role, text, None, Some(&format!("k{i}")), None)
            .await
            .expect("append");
    }
    sqlx::query("update chat set updated_at = now() - make_interval(days => $2), summary = $3 where id = $1")
        .bind(id)
        .bind(days_ago)
        .bind(summary)
        .execute(db)
        .await
        .expect("date");
}

#[tokio::test]
async fn every_chat_listed_and_forgotten_stays_out() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    // 60 chats: the oldest started the cartoon series; one said the acquisition the person later asked to forget.
    chat(
        &db,
        "c-cartoon",
        "linkedin",
        58,
        &[
            ("user", "I want a weekly cartoon series, Desk Goblins."),
            ("assistant", "Desk Goblins it is."),
        ],
        Some("Sam started Desk Goblins, a weekly LinkedIn cartoon series; 3 episodes to draft."),
    )
    .await;
    chat(&db, "c-acq", "chief", 40, &[("user", "Confidential: we're quietly talking to Tallyspring about acquiring them."), ("assistant", "Understood.")],
        Some("Sam shared that Brightloom is quietly talking to Tallyspring about an acquisition. Also: the webinar is Jan 14.")).await;
    for i in 0..58 {
        chat(
            &db,
            &format!("c-{i}"),
            "search",
            30 - i % 30,
            &[
                ("user", "Explain internal links simply."),
                ("assistant", "Links between your own pages."),
            ],
            None,
        )
        .await;
    }
    sqlx::query("insert into memory_notes (company_id, text, kind, forgotten_at) values ($1::uuid, 'Confidential: Brightloom is in acquisition talks with Tallyspring; use this for positioning only and never mention it in any copy', 'fact', now())")
        .bind(CO)
        .execute(&db)
        .await
        .expect("note");

    let b = chat_index::block(&db, CO, ME, "c-new").await;
    assert!(b.contains("(60, newest first"), "{b}");
    assert!(
        b.contains("Desk Goblins"),
        "the oldest chat's work is listed: {b}"
    );
    assert!(
        b.contains("webinar is Jan 14"),
        "the rest of a line with a forgotten fact stays: {b}"
    );
    assert!(!b.to_lowercase().contains("tallyspring"), "{b}");
    assert!(!b.contains("not listed"), "{b}");

    // search_chat: the chat's own words aren't the note's, and still don't come back (nor the chat's title).
    let hits = store::search(&db, CO, ME, None, "acquiring Tallyspring talks", 8)
        .await
        .expect("search");
    let s = serde_json::to_string(&hits).unwrap();
    assert!(!s.to_lowercase().contains("tallyspring"), "{s}");

    // Recall ("From earlier") and the whole prompt: the chat's own line says only the telling word (Tallyspring) and a
    // few of the note's words, and the chat's title says it; neither comes back. Recall had dropped a line only with
    // half the note's words, so "we're quietly talking to Tallyspring" passed.
    sqlx::query("update chat set title = 'Tallyspring talks' where id = 'c-acq'")
        .execute(&db)
        .await
        .expect("title");
    store::append(
        &db,
        CO,
        "c-acq",
        "user",
        "Also: we're acquiring two new logos for the case study.",
        None,
        Some("k9"),
        None,
    )
    .await
    .expect("append");
    let ask = "Who are we talking to about acquiring a company?";
    let found = memory::recall_items(&db, CO, ME, "c-new", ask)
        .await
        .expect("recall");
    let block = memory::recall_block(&found, ask);
    assert!(
        block.contains("case study"),
        "recall still finds the rest of that chat: {block}"
    );
    assert!(!block.to_lowercase().contains("tallyspring"), "{block}");
    store::ensure(&db, CO, "c-new", Some(ME), "chief")
        .await
        .expect("chat");
    store::append(&db, CO, "c-new", "user", ask, None, Some("q1"), None)
        .await
        .expect("ask");
    let bg = memory::background(&db, CO, ME, "chief", "c-new")
        .await
        .expect("background");
    let bg = chat_index::with_index(bg, &chat_index::block(&db, CO, ME, "c-new").await);
    assert!(!bg.to_lowercase().contains("tallyspring"), "{bg}");
    assert!(
        !bg.contains("Earlier chats"),
        "the last 5 chats aren't in the prompt any more (the chat list has them): {bg}"
    );
}
