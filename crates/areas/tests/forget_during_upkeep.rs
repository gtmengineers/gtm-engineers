//! A Forget that lands after the memory upkeep's last check, before its writes, can't bring the
//! fact back: neither as a note saved after it (pinned, which used to mark the forgotten note replaced too), nor as a
//! chat summary saved after it. The upkeep's check and writes are one transaction under the generation lock every
//! forget takes, so the forget waits for them and then forgets what they kept.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use gtm_areas::b::memory::{self, AiFut, Source};
use gtm_db::testing::TempPg;
use serde_json::json;
use sqlx::PgPool;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const CO: &str = "00000000-0000-4000-8000-0000000000c7";
const ME: &str = "00000000-0000-4000-8000-0000000000a7";

async fn setup() -> Option<(TempPg, PgPool)> {
    let Some(pg) = TempPg::start().await else {
        assert!(
            std::env::var_os("PG_BIN").is_none(),
            "Postgres didn't start or a migration failed"
        );
        eprintln!("skipped: no Postgres binaries");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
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

async fn asked(db: &PgPool, chat: &str, ask: &str, answer: &str) {
    let id: String = sqlx::query_scalar("insert into jobs (company_id, kind, input, state, progress, created_by, done_at) values ($1::uuid, 'chief.ask', $2, 'done', $3, $4::uuid, now() - interval '10 minutes') returning id::text")
        .bind(CO)
        .bind(json!({ "agent": "chief", "ask": ask, "chatId": chat }))
        .bind(json!({ "text": answer }))
        .bind(ME)
        .fetch_one(db)
        .await
        .expect("job");
    memory::record_ask(db, CO, ME, "chief", chat, &json!([]), ask, Some(&id), None)
        .await
        .expect("record");
}

async fn quiet(db: &PgPool) {
    sqlx::query("update chat set updated_at = now() - interval '5 minutes', tried_at = null")
        .execute(db)
        .await
        .expect("quiet");
}

async fn note(db: &PgPool, text: &str) -> String {
    let src = Source {
        user: ME,
        agent: "chief",
        chat: None,
    };
    memory::save_note(db, CO, text, "fact", None, false, None, &src)
        .await
        .expect("note")
        .expect("id")
}

type Pending = Arc<Mutex<Option<tokio::task::JoinHandle<()>>>>;

/// At upkeep step `at`, once: start forgetting `id` and give it time to land (it lands at once without the lock; with
/// the lock it waits for the upkeep's writes).
fn forget_at(db: &PgPool, at: &'static str, id: &str, pending: &Pending) {
    let (db, id, pending) = (db.clone(), id.to_owned(), pending.clone());
    let once = Arc::new(AtomicBool::new(false));
    memory::set_upkeep_hook(Some(Arc::new(move |co: String, step: &'static str| {
        let (db, id, pending, once) = (db.clone(), id.clone(), pending.clone(), once.clone());
        Box::pin(async move {
            if step != at || once.swap(true, Ordering::SeqCst) {
                return;
            }
            let h = tokio::spawn(async move {
                memory::forget_note(&db, &co, ME, &id)
                    .await
                    .expect("forget succeeds");
            });
            *pending.lock().unwrap() = Some(h);
            tokio::time::sleep(Duration::from_millis(600)).await;
        })
    })));
}

async fn landed(pending: &Pending) {
    let h = pending
        .lock()
        .unwrap()
        .take()
        .expect("the forget ran at the hook");
    tokio::time::timeout(Duration::from_secs(10), h)
        .await
        .expect("forget finished")
        .expect("forget task");
}

#[tokio::test]
async fn forget_after_the_last_check_wins() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    let fact = "Brightloom's renewal price is 48,000 dollars a year";
    let secret = "Tallyspring acquisition talks";

    // The fake company AI: a summary that says the acquisition; notes that keep the price, as a core fact.
    let ai: Box<memory::Ai> = Box::new(
        move |_: String, _: Option<String>, system: String, _prompt: String| -> AiFut {
            Box::pin(async move {
                if system.contains("keep the memory") {
                    Ok(json!({
                        "notes": [{ "text": fact, "kind": "fact", "core": true }],
                        "summary": "Talked about pricing."
                    })
                    .to_string())
                } else {
                    Ok("They went over the Tallyspring acquisition talks in detail.".to_owned())
                }
            })
        },
    );

    // 1. Summary: a long chat gets its first summary; Forget lands after the check.
    let y = note(&db, secret).await;
    let long = "x".repeat(1500);
    for i in 0..60 {
        asked(
            &db,
            "c-sum",
            &format!("long {i} {long}"),
            &format!("reply {i}"),
        )
        .await;
    }
    quiet(&db).await;
    let pending: Pending = Arc::new(Mutex::new(None));
    forget_at(&db, "summary", &y, &pending);
    memory::tick(&db, &*ai).await.expect("tick");
    landed(&pending).await;
    let sums: Vec<String> =
        sqlx::query_scalar("select text from chat_summary where chat_id = 'c-sum'")
            .fetch_all(&db)
            .await
            .expect("sums");
    assert!(
        !sums
            .iter()
            .any(|s| s.to_lowercase().contains("tallyspring")),
        "a summary saved after the forget says it: {sums:?}"
    );

    // 2. Notes: the price is kept, the person forgets it, and the upkeep proposes it again (pinned).
    let x = note(&db, fact).await;
    asked(
        &db,
        "c-notes",
        "What's our renewal price?",
        "48,000 dollars a year.",
    )
    .await;
    quiet(&db).await;
    let pending: Pending = Arc::new(Mutex::new(None));
    forget_at(&db, "notes", &x, &pending);
    memory::tick(&db, &*ai).await.expect("tick");
    landed(&pending).await;
    memory::set_upkeep_hook(None);
    let active: Vec<String> = sqlx::query_scalar(
        "select text from memory_notes where company_id = $1::uuid and forgotten_at is null and replaced_at is null
            and text like '%48,000%'",
    )
    .bind(CO)
    .fetch_all(&db)
    .await
    .expect("notes");
    assert!(
        active.is_empty(),
        "the forgotten fact came back: {active:?}"
    );
    let still: bool = sqlx::query_scalar(
        "select forgotten_at is not null and replaced_at is null from memory_notes where id::text = $1",
    )
    .bind(&x)
    .fetch_one(&db)
    .await
    .expect("x");
    assert!(still, "the forgotten note still holds the fact back");
}
