//! schedules_tick: rows made the first time; due + applies → one schedule_run job (never two); due but not
//! applying yet → moved to its next time; skipped once → marked skipped; nothing at all without a data token.
use gtm_areas::schedules::tick::{Env, tick};
use gtm_db::testing::TempPg;

const CO: &str = "00000000-0000-4000-8000-000000000001";

#[tokio::test]
async fn due_schedules_go_to_their_owner() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::raw_sql(&format!(
        "insert into workspaces (id, name, paused, tz) values ('{CO}', 'Fernway', false, 'America/Chicago');
         insert into company_state (company_id, key, doc) values ('{CO}', 'search',
           '{{\"context\":{{\"site\":\"https://fernway.com\"}},\"competitors\":[{{\"domain\":\"ironclad.com\"}}],\"pages\":[]}}');"
    ))
    .execute(&db)
    .await
    .expect("seed");
    gtm_db::tasks::sync(&db, "task,owner,notes\nschedule_run,rust,\n")
        .await
        .expect("owners");
    let env = Env {
        data_connected: Box::new(|_| true),
        email_ready: false,
    };
    let now = jiff::Timestamp::now().as_millisecond();

    // No token: nothing happens.
    assert!(
        tick(
            &db,
            now,
            &Env {
                data_connected: Box::new(|_| false),
                email_ready: false
            }
        )
        .await
        .expect("tick")
        .is_empty()
    );

    // First tick makes the 13 rows (the published pages check included); only the 4 ad checks start on, and none is due yet.
    assert!(tick(&db, now, &env).await.expect("tick").is_empty());
    let on: Vec<String> =
        sqlx::query_scalar("select key from schedules where enabled order by key")
            .fetch_all(&db)
            .await
            .expect("rows");
    assert_eq!(
        on,
        [
            "competitors.ads_google",
            "competitors.ads_linkedin",
            "competitors.ads_meta",
            "competitors.ads_tiktok"
        ]
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("select count(*) from schedules")
            .fetch_one(&db)
            .await
            .expect("n"),
        13
    );

    // Make three due: one that applies, one that doesn't yet (no pages), one skipped once. Plus an added one.
    sqlx::raw_sql(&format!(
        "update schedules set enabled = true, next_at = now() - interval '1 minute' where key in ('search.new_fill', 'search.rank_check', 'competitors.watch_daily');
         update schedules set skip_next = true where key = 'competitors.watch_daily';
         insert into schedules (company_id, key, enabled, next_at, type, params) values ('{CO}', 'added.cmo', true, now() - interval '1 minute', 'workspace.cmo_email', '{{\"recipients\":\"a@b.com\"}}');"
    ))
    .execute(&db)
    .await
    .expect("due");
    let ran = tick(&db, now, &env).await.expect("tick");
    let got: Vec<(&str, &str)> = ran.iter().map(|o| (o.key.as_str(), o.status)).collect();
    assert_eq!(
        got,
        [
            ("search.new_fill", "queued"),
            ("search.rank_check", "not_yet"),
            ("competitors.watch_daily", "skipped"),
            ("added.cmo", "not_yet")
        ],
        "cmo email needs email set up"
    );
    let jobs: Vec<String> = sqlx::query_scalar("select key from pipeline.job_queue")
        .fetch_all(&db)
        .await
        .expect("jobs");
    assert_eq!(jobs, [format!("schedule:{CO}:search.new_fill")]);
    let later: bool = sqlx::query_scalar("select bool_and(next_at > now()) from schedules where key in ('search.rank_check', 'competitors.watch_daily')")
        .fetch_one(&db)
        .await
        .expect("moved");
    assert!(later, "not-yet and skipped ones move to their next time");
    let skipped: (bool, String) = sqlx::query_as(
        "select skip_next, last_status from schedules where key = 'competitors.watch_daily'",
    )
    .fetch_one(&db)
    .await
    .expect("skip");
    assert_eq!(skipped, (false, "skipped".into()));

    // 15 minutes later the run is still waiting: not queued twice.
    let again = tick(&db, now + 900_000, &env).await.expect("tick");
    // (Only the waiting run: the skipped daily one may legitimately be due again within 15 minutes, depending on the
    // wall clock, since its next slot is read from the real time.)
    assert!(
        again
            .iter()
            .all(|o| o.key != "search.new_fill" || o.status != "queued"),
        "{again:?}"
    );
}
