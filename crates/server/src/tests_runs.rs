//! Runs that can't get stuck on real Postgres: a launch that died mid-run hands its work
//! back (safe work queued again, a chat answer interrupted, a send "may have gone out"), a run that lost its lease
//! sees it at once, the same send twice queues one job, one answer per chat, an approval answered twice counts once
//! and expires as a no, a schedule failing 5 times of one kind pauses (signed out backs off first), a schedule late
//! past its deadline is skipped while a late one inside it runs once and says it is late, and a run's events read back
//! after any seq.
use crate::api::actions::runs;
use gtm_areas::b::jobs::{Opts, enqueue};
use serde_json::{Value, json};
use std::time::Duration;

async fn pg() -> Option<(gtm_db::testing::TempPg, gtm_db::PgPool, String)> {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres (set PG_BIN)");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Runco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    Some((pg, db, co))
}

async fn job(
    db: &gtm_db::PgPool,
    co: &str,
    kind: &str,
    state: &str,
    owner: &str,
    input: Value,
) -> String {
    sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input, attempts, started_at, lease_owner, lease_fence, lease_expires_at, chat_id)
         values ($1::uuid, $2, $3, $4, 1, now(), $5, 1, now() + interval '5 minutes', $4->>'chatId') returning id::text",
    )
    .bind(co)
    .bind(kind)
    .bind(state)
    .bind(&input)
    .bind(owner)
    .fetch_one(db)
    .await
    .expect("job")
}

async fn row(db: &gtm_db::PgPool, id: &str) -> (String, Option<String>, Value) {
    sqlx::query_as("select state, error, progress from jobs where id::text = $1")
        .bind(id)
        .fetch_one(db)
        .await
        .expect("row")
}

#[tokio::test]
async fn a_dead_launch_hands_its_work_back() {
    let Some((_pg, db, co)) = pg().await else {
        return;
    };
    // The app was killed mid-run: three jobs still "running", owned by a launch that is gone.
    let safe = job(&db, &co, "chief.brief", "running", "boot-dead", json!({})).await;
    let send = job(&db, &co, "outbound.send", "running", "boot-dead", json!({})).await;
    let ask = job(
        &db,
        &co,
        "chief.ask",
        "running",
        "boot-dead",
        json!({ "chatId": "c1" }),
    )
    .await;
    sqlx::query("insert into run_events (run_id, seq, kind, data) values ($1::uuid, 1, 'text', '{\"t\": \"Half an ans\"}')")
        .bind(&ask)
        .execute(&db)
        .await
        .expect("event");
    // Before the restart, the dead running brief would have blocked a new one; with a live lease it still does.
    let (same, existing) = enqueue(&db, &co, "chief.brief", &json!({}), Opts::default())
        .await
        .expect("enqueue");
    assert!(
        existing && same == safe,
        "a live lease still counts as running"
    );
    // Restart (the desktop is the only worker): everything another launch held is handed back.
    let n = runs::sweep(&db, true).await.expect("sweep");
    assert_eq!(n, 3);
    let (st, _, p) = row(&db, &safe).await;
    assert_eq!(st, "queued", "safe work is queued again");
    assert_eq!(p["retry"]["why"], "interrupted");
    let q: i64 = sqlx::query_scalar(
        "select count(*) from pipeline.job_queue where key = $1 and locked_at is null",
    )
    .bind(&safe)
    .fetch_one(&db)
    .await
    .expect("queue");
    assert_eq!(q, 1, "with a queue entry to run it");
    let (st, err, _) = row(&db, &send).await;
    assert_eq!(st, "failed");
    assert_eq!(
        err.as_deref(),
        Some(runs::MAYBE_SENT),
        "a send is never repeated by itself"
    );
    let (st, err, p) = row(&db, &ask).await;
    assert_eq!(st, "failed");
    assert!(err.unwrap_or_default().starts_with("Interrupted"));
    assert_eq!(p["interrupted"], true);
    assert_eq!(p["partial"], "Half an ans", "what it had written is kept");
    // A Work card for the send, whose Try again runs it again with its original inputs.
    let action: Value = sqlx::query_scalar("select action from needs_attention where company_id = $1::uuid and id = 'failed:outbound.send'")
        .bind(&co)
        .fetch_one(&db)
        .await
        .expect("card");
    assert_eq!(action["kind"], "job");
    assert_eq!(action["job"], "outbound.send");
    // An expired lease from a launch still "alive" by name is handed back by the minute sweep too.
    let stale = job(
        &db,
        &co,
        "chief.weekly",
        "running",
        "boot-asleep",
        json!({}),
    )
    .await;
    sqlx::query(
        "update jobs set lease_expires_at = now() - interval '1 second' where id::text = $1",
    )
    .bind(&stale)
    .execute(&db)
    .await
    .expect("expire");
    assert_eq!(runs::sweep(&db, false).await.expect("sweep"), 1);
    assert_eq!(row(&db, &stale).await.0, "queued");
    // And a dead run never blocks a new one of its kind.
    let blocked = job(
        &db,
        &co,
        "chief.teamReview",
        "running",
        "boot-gone",
        json!({}),
    )
    .await;
    sqlx::query(
        "update jobs set lease_expires_at = now() - interval '1 second' where id::text = $1",
    )
    .bind(&blocked)
    .execute(&db)
    .await
    .expect("expire");
    let (fresh, existing) = enqueue(&db, &co, "chief.teamReview", &json!({}), Opts::default())
        .await
        .expect("enqueue");
    assert!(!existing && fresh != blocked);
}

#[tokio::test]
async fn a_run_that_slept_past_its_lease_writes_nothing() {
    let Some((_pg, db, co)) = pg().await else {
        return;
    };
    let (id, _) = enqueue(&db, &co, "chief.brief", &json!({}), Opts::default())
        .await
        .expect("enqueue");
    let c = runs::claim(&db, &id)
        .await
        .expect("claim")
        .expect("claimed");
    // While it "slept", the lease ran out and another launch took the job (fence moved on).
    sqlx::query("update jobs set lease_owner = 'boot-other', lease_fence = lease_fence + 1 where id::text = $1")
        .bind(&id)
        .execute(&db)
        .await
        .expect("take");
    let (_g, stop) = runs::register(&id);
    let w = tokio::time::timeout(Duration::from_secs(6), runs::watch(&db, &id, c.fence, stop))
        .await
        .expect("noticed within seconds");
    assert_eq!(w, runs::Watch::Lost);
    // Its end, fenced, changes nothing.
    let r = sqlx::query("update jobs set state = 'done' where id::text = $1 and lease_owner = $2 and lease_fence = $3")
        .bind(&id)
        .bind(runs::owner())
        .bind(c.fence)
        .execute(&db)
        .await
        .expect("write");
    assert_eq!(r.rows_affected(), 0);
    assert_eq!(row(&db, &id).await.0, "running");
}

/// A normal quit with work running: work that is safe to repeat doesn't lose its try (quit twice and it would have been
/// given up), and the next start queues it again. A chat answer is left for the sweep.
#[tokio::test]
async fn a_quit_does_not_use_up_a_try() {
    let Some((_pg, db, co)) = pg().await else {
        return;
    };
    for _ in 0..3 {
        let (id, _) = enqueue(&db, &co, "chief.brief", &json!({}), Opts::default())
            .await
            .expect("enqueue");
        runs::claim(&db, &id)
            .await
            .expect("claim")
            .expect("claimed");
        assert_eq!(runs::closed(&db).await.expect("closed"), 1);
        let (state, attempts): (String, i32) =
            sqlx::query_as("select state, attempts from jobs where id::text = $1")
                .bind(&id)
                .fetch_one(&db)
                .await
                .expect("row");
        assert_eq!((state.as_str(), attempts), ("running", 0));
        // The next launch (another owner) hands it back.
        sqlx::query("update jobs set lease_owner = 'boot-before' where id::text = $1")
            .bind(&id)
            .execute(&db)
            .await
            .expect("owner");
        runs::sweep(&db, true).await.expect("sweep");
        assert_eq!(row(&db, &id).await.0, "queued");
    }
}

#[tokio::test]
async fn stop_reaches_a_running_job() {
    let Some((_pg, db, co)) = pg().await else {
        return;
    };
    let (id, _) = enqueue(&db, &co, "chief.brief", &json!({}), Opts::default())
        .await
        .expect("enqueue");
    let c = runs::claim(&db, &id)
        .await
        .expect("claim")
        .expect("claimed");
    let (_g, stop) = runs::register(&id);
    // From another process: the flag on the row, seen within 2 s.
    sqlx::query(
        "update jobs set progress = progress || '{\"stopAsked\": true}' where id::text = $1",
    )
    .bind(&id)
    .execute(&db)
    .await
    .expect("flag");
    let w = tokio::time::timeout(Duration::from_secs(6), runs::watch(&db, &id, c.fence, stop))
        .await
        .expect("seen");
    assert_eq!(w, runs::Watch::Stopped);
}

#[tokio::test]
async fn the_same_send_twice_queues_one_job_and_a_chat_answers_one_at_a_time() {
    let Some((_pg, db, co)) = pg().await else {
        return;
    };
    let input = json!({ "agent": "chief", "ask": "How are we doing?", "chatId": "c-1", "clientKey": "k-123" });
    let o = || Opts {
        many: true,
        ..Default::default()
    };
    let (a, ex_a) = enqueue(&db, &co, "chief.ask", &input, o())
        .await
        .expect("first");
    let (b, ex_b) = enqueue(&db, &co, "chief.ask", &input, o())
        .await
        .expect("again");
    assert!(!ex_a && ex_b && a == b, "a double click is one job");
    // Two windows at once.
    let race = json!({ "chatId": "c-2", "clientKey": "k-race" });
    let (x, y) = tokio::join!(
        enqueue(&db, &co, "chief.ask", &race, o()),
        enqueue(&db, &co, "chief.ask", &race, o())
    );
    assert_eq!(x.expect("x").0, y.expect("y").0);
    let n: i64 = sqlx::query_scalar("select count(*) from jobs where client_key = 'k-race'")
        .fetch_one(&db)
        .await
        .expect("count");
    assert_eq!(n, 1);
    // Another message in a chat that is still answering: refused (a partial unique index backs the check).
    let busy = enqueue(
        &db,
        &co,
        "chief.ask",
        &json!({ "chatId": "c-1", "clientKey": "k-other" }),
        o(),
    )
    .await;
    assert!(matches!(busy, Err(gtm_areas::b::Error::Bad(m)) if m.starts_with("Still answering")));
}

#[tokio::test]
async fn an_approval_counts_once_and_expires_as_a_no() {
    let Some((_pg, db, co)) = pg().await else {
        return;
    };
    runs::put_approval(
        &db,
        "ap-1",
        &co,
        None,
        "Send 40 emails",
        Some(&json!({ "name": "outbound.send" })),
        true,
    )
    .await
    .expect("put");
    let (first, second) = tokio::join!(
        runs::claim_approval(&db, "ap-1", &co, true, None),
        runs::claim_approval(&db, "ap-1", &co, true, None)
    );
    let oks = [first.expect("1"), second.expect("2")]
        .iter()
        .filter(|r| r.is_ok())
        .count();
    assert_eq!(oks, 1, "two windows approving: it runs once");
    assert!(
        matches!(runs::claim_approval(&db, "ap-1", &co, false, None).await.expect("3"), Err(m) if m.starts_with("Already decided"))
    );
    // Watched or not, 30 days; nobody answered: expired, a no.
    assert_eq!(runs::APPROVAL_WAIT, Duration::from_secs(30 * 86_400));
    runs::put_approval(&db, "ap-2", &co, None, "Post", None, false)
        .await
        .expect("put");
    sqlx::query("update approvals set expires_at = now() - interval '1 second' where id = 'ap-2'")
        .execute(&db)
        .await
        .expect("age");
    assert!(
        runs::claim_approval(&db, "ap-2", &co, true, None)
            .await
            .expect("late")
            .is_err()
    );
    assert_eq!(runs::expire_approvals(&db).await.expect("expire"), 1);
    let st: String = sqlx::query_scalar("select state from approvals where id = 'ap-2'")
        .fetch_one(&db)
        .await
        .expect("state");
    assert_eq!(st, "expired");
    // A send left open by a crash: "unknown", never sent again by itself.
    assert!(
        runs::effect_begin(&db, "approval:ap-1", &co, None, "Send 40 emails")
            .await
            .expect("begin")
    );
    assert!(
        !runs::effect_begin(&db, "approval:ap-1", &co, None, "Send 40 emails")
            .await
            .expect("again")
    );
    runs::sweep(&db, true).await.expect("sweep");
    let st: String =
        sqlx::query_scalar("select state from side_effects where key = 'approval:ap-1'")
            .fetch_one(&db)
            .await
            .expect("effect");
    assert_eq!(st, "unknown");
}

#[tokio::test]
async fn a_schedule_failing_five_times_pauses_and_signed_out_backs_off() {
    let Some((_pg, db, co)) = pg().await else {
        return;
    };
    sqlx::query("insert into agent_schedules (company_id, id, agent, name, job, frequency, time, enabled, next_at) values ($1::uuid, 'search.rank', 'search', 'Rank check', 'chief.brief', 'daily', '09:00', true, now() + interval '1 day')")
        .bind(&co)
        .execute(&db)
        .await
        .expect("schedule");
    for i in 0..5 {
        let id: String = sqlx::query_scalar("insert into jobs (company_id, kind, state, schedule_id, error) values ($1::uuid, 'chief.brief', 'failed', 'search.rank', 'Claude Code needs you to sign in again') returning id::text")
            .bind(&co)
            .fetch_one(&db)
            .await
            .expect("job");
        runs::after_schedule_run(&db, &id).await;
        let (enabled, backoff_min): (bool, Option<f64>) = sqlx::query_as("select enabled, extract(epoch from backoff_until - now())::float8 / 60 from agent_schedules where company_id = $1::uuid and id = 'search.rank'")
            .bind(&co)
            .fetch_one(&db)
            .await
            .expect("sched");
        if i == 0 {
            let m = backoff_min.expect("backoff");
            assert!(
                (4.0..=5.1).contains(&m),
                "signed out: 5 minutes first ({m})"
            );
        }
        if i == 1 {
            assert!(backoff_min.expect("backoff") > 9.0, "then doubling");
        }
        assert_eq!(enabled, i < 4, "paused at the 5th failure in a row");
    }
    let card: String = sqlx::query_scalar("select title from needs_attention where company_id = $1::uuid and id = 'paused:search.rank'")
        .bind(&co)
        .fetch_one(&db)
        .await
        .expect("card");
    assert!(card.contains("paused after 5 failures"));
}

#[tokio::test]
async fn after_sleep_a_schedule_runs_once_or_is_skipped_past_its_deadline() {
    use chrono::DurationRound;
    let Some((_pg, db, co)) = pg().await else {
        return;
    };
    sqlx::query("update agent_schedules set enabled = false where company_id = $1::uuid")
        .bind(&co)
        .execute(&db)
        .await
        .expect("others off");
    // this test once failed before 10:00 UTC (it wrote "5:26" where the column wants "05:26"). The clock is
    // fixed here and walked across the day (after midnight, single-digit hours, the old 10:00 edge, late evening), so
    // it passes whatever time it runs.
    for clock in [
        "2026-12-25T00:30:00Z",
        "2026-12-25T01:59:00Z",
        "2026-12-25T07:26:00Z",
        "2026-12-25T09:59:00Z",
        "2026-12-25T10:00:00Z",
        "2026-12-25T23:45:00Z",
    ] {
        let now: chrono::DateTime<chrono::Utc> = clock.parse().expect("clock");
        // Daily, 2 hours late (deadline 6 h): one catch-up, told it's late. Hourly, 3 hours late (deadline 30 min):
        // its missed slots are skipped, and this hour's runs only when it's in time. Each next_at on its own slot, as the app sets it (the daily's time is its clock time 2 hours ago).
        let daily_at = now - chrono::Duration::hours(2);
        let hourly_at = now
            .duration_trunc(chrono::Duration::hours(1))
            .expect("hour")
            - chrono::Duration::hours(3);
        sqlx::query("delete from agent_schedules where company_id = $1::uuid and id in ('d', 'h')")
            .bind(&co)
            .execute(&db)
            .await
            .expect("clear");
        sqlx::query("insert into agent_schedules (company_id, id, agent, name, job, frequency, time, tz, enabled, next_at) values
            ($1::uuid, 'd', 'chief', 'Daily', 'chief.brief', 'daily', $2, 'UTC', true, $3),
            ($1::uuid, 'h', 'chief', 'Hourly', 'chief.weekly', 'hourly', '00:00', 'UTC', true, $4)")
            .bind(&co)
            .bind(daily_at.format("%H:%M").to_string())
            .bind(daily_at)
            .bind(hourly_at)
            .execute(&db)
            .await
            .expect("schedules");
        let n = gtm_areas::b::schedules::tick(&db, now).await.expect("tick");
        let this_hour = hourly_at + chrono::Duration::hours(3);
        let in_time = now - this_hour <= chrono::Duration::minutes(30);
        assert_eq!(
            n,
            1 + usize::from(in_time),
            "{clock}: one catch-up each at most"
        );
        let jobs: Vec<(String, Value)> = sqlx::query_as(
            "select schedule_id, input from jobs where company_id = $1::uuid and why = 'schedule' and input->>'clientKey' in ($2, $3)",
        )
        .bind(&co)
        .bind(format!("schedule:d:{}", daily_at.timestamp()))
        .bind(format!("schedule:h:{}", hourly_at.timestamp()))
        .fetch_all(&db)
        .await
        .expect("jobs");
        assert_eq!(
            jobs.len(),
            1,
            "{clock}: the hourly's missed slot never runs"
        );
        assert_eq!(jobs[0].0, "d", "{clock}");
        assert!(
            jobs[0].1["_late"]["minutes"].as_i64().unwrap_or(0) >= 119,
            "{clock}: the agent is told it's late"
        );
        // Both moved on to their next time: ticking again adds nothing.
        assert_eq!(
            gtm_areas::b::schedules::tick(&db, now).await.expect("tick"),
            0,
            "{clock}: nothing twice"
        );
        // An open chief.brief would stand in for the next clock's (one open job per kind): clear this clock's.
        sqlx::query("delete from jobs where company_id = $1::uuid and why = 'schedule'")
            .bind(&co)
            .execute(&db)
            .await
            .expect("clear jobs");
    }
}

#[tokio::test]
async fn a_runs_events_read_back_after_any_seq() {
    let Some((_pg, db, co)) = pg().await else {
        return;
    };
    let (id, _) = enqueue(&db, &co, "chief.brief", &json!({}), Opts::default())
        .await
        .expect("enqueue");
    let e = gtm_areas::b::runs::Events::open(&db, &id).await;
    e.emit("text", json!({ "t": "Hel" }));
    e.emit("text", json!({ "t": "lo" }));
    e.emit("tool", json!({ "name": "work", "state": "start" }));
    e.emit("retry", json!({ "in_s": 8 }));
    e.close().await;
    let all = gtm_areas::b::runs::after(&db, &id, 0).await.expect("all");
    assert_eq!(all.len(), 3, "text pieces next to each other are one event");
    assert_eq!(all[0]["data"]["t"], "Hello");
    let later = gtm_areas::b::runs::after(&db, &id, 1)
        .await
        .expect("after 1");
    assert_eq!(later.len(), 2);
    assert_eq!(later[0]["kind"], "tool");
    assert_eq!(gtm_areas::b::runs::text_so_far(&db, &id).await, "Hello");
    // A second writer (a retry) carries the numbers on.
    let e2 = gtm_areas::b::runs::Events::open(&db, &id).await;
    e2.emit("done", json!({}));
    e2.close().await;
    assert_eq!(
        gtm_areas::b::runs::after(&db, &id, 3).await.expect("next")[0]["seq"],
        4
    );
}

/// A chat run's tool calls: done once per job (a retried run gets the saved result, the work isn't done again), and
/// refused once the job was stopped or handed to another run (its lease fence moved on).
#[tokio::test]
async fn tool_calls_are_fenced_and_done_once() {
    use crate::api::actions::chat_mcp::{Grant, call};
    let Some((_pg, db, co)) = pg().await else {
        return;
    };
    let user: String =
        sqlx::query_scalar("insert into users (email) values ('me@runco.test') returning id::text")
            .fetch_one(&db)
            .await
            .expect("user");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(&user)
        .bind(&co)
        .execute(&db)
        .await
        .expect("member");
    let api = crate::api::Api::from_env(db.clone());
    let ask = job(&db, &co, "chief.ask", "running", "boot-1", json!({})).await;
    let grant = |fence: Option<i64>| Grant {
        company: co.clone(),
        user: user.clone(),
        agent: "chief".into(),
        agent_name: "Chief".into(),
        ask: "Remember that we never email on Sundays".into(),
        ask_job: ask.clone(),
        asked: std::sync::Mutex::new(None),
        fence,
        replay_root: ask.clone(),
    };
    let live = || async {
        sqlx::query_scalar::<_, i64>("select count(*) from memory_notes where company_id = $1::uuid and forgotten_at is null and text ilike '%Sundays%'")
            .bind(&co)
            .fetch_one(&db)
            .await
            .expect("count")
    };
    let args = json!({ "text": "we never email on Sundays" });
    let first = call(&api, &grant(Some(1)), "remember", &args).await;
    assert_eq!(live().await, 1, "{first}");
    // The note is dropped by hand (deleted: a forgotten one is filtered out of a replayed result); the CLI broke off
    // and the run is retried: the same call replays, nothing is redone.
    sqlx::query("delete from memory_notes where company_id = $1::uuid")
        .bind(&co)
        .execute(&db)
        .await
        .expect("drop");
    let again = call(
        &api,
        &grant(Some(1)),
        "remember",
        &json!({ "text": "we never email on Sundays" }),
    )
    .await;
    assert_eq!(again, first, "the saved result");
    assert_eq!(live().await, 0, "not done twice");
    let keys: i64 =
        sqlx::query_scalar("select count(*) from chat_tool_calls where job_id::text = $1")
            .bind(&ask)
            .fetch_one(&db)
            .await
            .expect("keys");
    assert_eq!(keys, 1);
    // Another run holds the job now (its fence is 2): this run's tool calls do nothing.
    let other = json!({ "text": "we never email on Saturdays" });
    let r = call(&api, &grant(Some(2)), "remember", &other).await;
    assert!(r.to_string().contains("stopped"), "{r}");
    // Stop was asked: refused too.
    sqlx::query(
        "update jobs set progress = progress || '{\"stopAsked\": true}'::jsonb where id::text = $1",
    )
    .bind(&ask)
    .execute(&db)
    .await
    .expect("stop");
    let r = call(&api, &grant(Some(1)), "remember", &other).await;
    assert!(r.to_string().contains("stopped"), "{r}");
    let n: i64 = sqlx::query_scalar("select count(*) from memory_notes where company_id = $1::uuid and text ilike '%Saturdays%'")
        .bind(&co)
        .fetch_one(&db)
        .await
        .expect("n");
    assert_eq!(n, 0, "nothing done after Stop or a lost lease");
}
