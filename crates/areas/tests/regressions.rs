//! Regression tests: problems found once that must not come back. The ones still open are ignored, with the reason:
//! switch them on when the fix lands.
use chrono::Utc;
use gtm_areas::b::ViewQuery;
use gtm_areas::b::memory::{self, AiFut};
use gtm_areas::b::suggest as S;
use gtm_db::testing::TempPg;
use serde_json::Value;
use serde_json::json;
use std::sync::{Arc, Mutex};

const CO: &str = "00000000-0000-4000-8000-0000000000e1";
const ME: &str = "00000000-0000-4000-8000-0000000000e2";

async fn db() -> Option<(TempPg, sqlx::PgPool)> {
    let pg = TempPg::start().await?;
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    // This worktree's migrations (a shared target folder can hold another checkout's compiled-in path).
    let here = std::env::var("CARGO_MANIFEST_DIR").expect("run by cargo");
    gtm_db::migrate::migrate(
        &db,
        &std::path::Path::new(&here).join("../../migrations"),
        |_| {},
    )
    .await
    .expect("migrations");
    sqlx::query("insert into users (id, email) values ($1::uuid, 'me@example.com')")
        .bind(ME)
        .execute(&db)
        .await
        .expect("user");
    sqlx::query(
        "insert into workspaces (id, name, tz) values ($1::uuid, 'Regress Co', 'America/New_York')",
    )
    .bind(CO)
    .execute(&db)
    .await
    .expect("company");
    Some((pg, db))
}

// the first morning brief on a fresh company said "Quiet since the last brief"; it must say it's the first.
#[tokio::test]
async fn first_brief_on_a_fresh_company_says_it_is_the_first() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    // Due now (the view reads today's brief).
    gtm_areas::b::suggest_prefs::set_brief(&db, CO, "00:00")
        .await
        .expect("time");
    let p = S::run(&db, CO, Utc::now()).await.expect("pass");
    assert!(p.failed.is_empty(), "{:?}", p.failed);
    assert!(p.brief, "the first brief was made");
    let v = S::view(&db, CO, &ViewQuery::default()).await.expect("view");
    let happened: Vec<String> = v["summary"]["brief"]["happened"]
        .as_array()
        .expect("happened")
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect();
    let all = happened.join(" | ");
    assert!(!all.contains("Quiet since the last brief"), "{all}");
    assert!(all.contains("Your first brief"), "{all}");
    // Nothing in it yet, so the small window offers something to start instead.
    assert_eq!(v["summary"]["brief"]["quiet"], true);
}

// the AI's company context kept only 4 proof points and 8 topics; a profile with 12 of each must give the chat
// all of them.
#[tokio::test]
#[ignore = "partly: chat_line still takes(4) proof points and take(8) topics (b/profile.rs)"]
async fn chat_line_keeps_every_proof_point_and_topic() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let proof: Vec<String> = (1..=12)
        .map(|i| format!("Proof point number {i}"))
        .collect();
    let topics: Vec<String> = (1..=12).map(|i| format!("topic-{i}")).collect();
    gtm_areas::b::records::put_one(
        &db,
        CO,
        "frame",
        "frame.COMPANY",
        serde_json::json!({ "name": "Regress Co", "site": "https://regress.example", "proof": proof, "topics": topics }),
    )
    .await
    .expect("company");
    let line = gtm_areas::b::profile::chat_line(&db, CO).await;
    for p in &proof {
        assert!(
            line.contains(&format!("{p};")) || line.contains(&format!("{p}.")),
            "missing {p:?}: {line}"
        );
    }
    for t in &topics {
        assert!(
            line.contains(&format!("{t},")) || line.contains(&format!("{t}.")),
            "missing {t:?}: {line}"
        );
    }
}

// older "always remember" rules dropped out of prompts after 300 notes or 4,000 characters of pinned notes. With
// 350 notes and 30 long pinned rules, every rule reaches the prompt, or the prompt says how many were left out.
#[tokio::test]
async fn every_pinned_rule_reaches_the_prompt_or_the_cut_is_said() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    // 30 long pinned rules first (oldest), then 350 newer everyday notes.
    let mut rules = vec![];
    for i in 0..30 {
        let text = format!(
            "Standing rule {i:02}: never email anyone in the healthcare segment on a Friday afternoon, always cc the account owner, and keep subject lines under sixty characters (rule {i:02})"
        );
        memory::add(&db, CO, ME, &text, None).await.expect("rule");
        rules.push(format!("Standing rule {i:02}:"));
    }
    sqlx::query("update memory_notes set updated_at = now() - interval '30 days' where company_id = $1::uuid")
        .bind(CO)
        .execute(&db)
        .await
        .expect("age rules");
    let pinned: i64 = sqlx::query_scalar(
        "select count(*) from memory_notes where company_id = $1::uuid and pinned",
    )
    .bind(CO)
    .fetch_one(&db)
    .await
    .expect("pinned");
    assert_eq!(pinned, 30, "the rules are kept pinned");
    for i in 0..350 {
        sqlx::query(
            "insert into memory_notes (company_id, user_id, text, kind) values ($1::uuid, $2::uuid, $3, 'fact')",
        )
        .bind(CO)
        .bind(ME)
        .bind(format!("Everyday fact number {i} about a webinar"))
        .execute(&db)
        .await
        .expect("note");
    }
    let bg = memory::background(&db, CO, ME, "chief", "chat-r99")
        .await
        .expect("background");
    let missing: Vec<&String> = rules.iter().filter(|r| !bg.contains(r.as_str())).collect();
    let says_cut = regex::Regex::new(
        r"(?i)\b\d+ (more )?(standing )?(notes|rules)\b[^.]*(left out|not shown|omitted)",
    )
    .expect("re")
    .is_match(&bg);
    assert!(
        missing.is_empty() || says_cut,
        "{} of 30 pinned rules missing and the prompt doesn't say so: {missing:?}",
        missing.len()
    );
}

// a failing memory pass was retried every 10 minutes for ever on the person's plan. After 5 failures the chat
// is marked failed and the AI isn't called a 6th time.
#[tokio::test]
#[ignore = "partly: memory::tick has no give-up; it retries a failing chat every 10 minutes for ever (b/memory.rs)"]
async fn memory_pass_gives_up_after_five_failures() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let job: String = sqlx::query_scalar("insert into jobs (company_id, kind, input, state, progress, created_by, done_at) values ($1::uuid, 'chief.ask', $2, 'done', $3, $4::uuid, now() - interval '10 minutes') returning id::text")
        .bind(CO)
        .bind(json!({ "agent": "chief", "ask": "we launch in March", "chatId": "chat-r104" }))
        .bind(json!({ "text": "Noted." }))
        .bind(ME)
        .fetch_one(&db)
        .await
        .expect("job");
    memory::record_ask(
        &db,
        CO,
        ME,
        "chief",
        "chat-r104",
        &json!([]),
        "we launch in March",
        Some(&job),
        None,
    )
    .await
    .expect("record");
    let calls = Arc::new(Mutex::new(0usize));
    let c2 = calls.clone();
    let failing: Box<memory::Ai> = Box::new(
        move |_: String, _: Option<String>, _: String, _: String| -> AiFut {
            *c2.lock().expect("lock") += 1;
            Box::pin(async { Err("upstream 500".to_owned()) })
        },
    );
    for _ in 0..8 {
        // Quiet for long enough, and past the 10-minute wait.
        sqlx::query("update chat set updated_at = now() - interval '1 hour', tried_at = case when tried_at is null then null else now() - interval '11 minutes' end")
            .execute(&db)
            .await
            .expect("age");
        memory::tick(&db, &*failing).await.expect("tick");
    }
    let n = *calls.lock().expect("lock");
    assert!(n > 0, "the pass ran");
    assert!(
        n <= 5,
        "the AI was called {n} times for one failing chat (give up after 5)"
    );
}

// if saved notes failed to load, the agent answered as if it knew nothing about the person. The context must
// say the notes couldn't be loaded.
#[tokio::test]
#[ignore = "open: background() turns a failed notes query into no notes (pick().unwrap_or_default(), b/memory.rs)"]
async fn context_says_when_notes_could_not_load() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    memory::add(&db, CO, ME, "We never email on Sundays", None)
        .await
        .expect("note");
    let ok = memory::background(&db, CO, ME, "chief", "chat-r105")
        .await
        .expect("background");
    assert!(ok.contains("never email on Sundays"), "{ok}");
    // The notes table can't be read (a broken query, a lock, a dropped connection).
    sqlx::query("alter table memory_notes rename to memory_notes_gone")
        .execute(&db)
        .await
        .expect("break");
    let bg = memory::background(&db, CO, ME, "chief", "chat-r105")
        .await
        .expect("background");
    assert!(
        regex::Regex::new(r"(?i)notes?[^.]*(couldn.t|could not|failed to|didn.t) (be )?load")
            .expect("re")
            .is_match(&bg),
        "the prompt doesn't say the notes failed to load: {bg}"
    );
}

// Activity couldn't show runs older than the latest 50. With 80 runs, the next page (its cursor) returns the
// older 30.
#[tokio::test]
#[ignore = "open: schedules::activity always reads the newest page and ignores the cursor (b/schedules.rs)"]
async fn activity_pages_back_to_older_runs() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    sqlx::query(
        "insert into jobs (company_id, kind, state, created_at, done_at, note)
           select $1::uuid, 'search.rankCheck', 'done', now() - make_interval(mins => g), now() - make_interval(mins => g), 'run ' || g
             from generate_series(1, 80) g",
    )
    .bind(CO)
    .execute(&db)
    .await
    .expect("jobs");
    let first = gtm_areas::b::schedules::activity(&db, CO, "", &ViewQuery::default())
        .await
        .expect("first page");
    let ids = |v: &Value| -> Vec<String> {
        v["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| r["id"].as_str().map(str::to_owned))
            .collect()
    };
    let a = ids(&first);
    assert_eq!(a.len(), 50, "{first}");
    let cursor: i64 = first["nextCursor"]
        .as_str()
        .and_then(|c| c.parse().ok())
        .expect("a next cursor");
    let second = gtm_areas::b::schedules::activity(
        &db,
        CO,
        "",
        &ViewQuery {
            cursor,
            ..ViewQuery::default()
        },
    )
    .await
    .expect("second page");
    let b = ids(&second);
    assert_eq!(b.len(), 30, "the older 30 runs");
    assert!(
        b.iter().all(|x| !a.contains(x)),
        "the second page repeats the first"
    );
}

// health alerts were only emailed (to me@gtm-engineers.local, which doesn't exist on a desktop) and never shown
// in the app. An alert that fires shows in the company's inbox even when the email can't go.
#[tokio::test]
#[ignore = "open: run_watch only emails ADMIN_EMAILS and writes ops_alerts (Admin); nothing reaches the app's inbox (b/health.rs)"]
async fn a_health_alert_reaches_the_apps_inbox() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let firing = gtm_areas::b::health::b_checks(&db).await;
    assert!(
        firing.iter().any(|a| a.key == "b:worker_down"),
        "the worker has never beaten"
    );
    gtm_areas::b::health::run_watch(&db, firing, "b:", |_s, _t| async {
        Err("no mailbox on this computer".to_owned())
    })
    .await;
    let shown: i64 = sqlx::query_scalar(
        "select (select count(*) from needs_attention where company_id = $1::uuid and grp <> 'done')
              + (select count(*) from suggestions where company_id = $1::uuid and status = 'open')",
    )
    .bind(CO)
    .fetch_one(&db)
    .await
    .expect("inbox");
    assert!(shown > 0, "the alert isn't in the app's inbox");
}
