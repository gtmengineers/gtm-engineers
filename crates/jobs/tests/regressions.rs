//! Regression tests: problems found once that must not come back.
use chrono::{DateTime, TimeZone, Utc};
use gtm_jobs::cron;

fn at(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(y, mo, d, h, mi, 0)
        .single()
        .expect("time")
}

// daily system jobs at fixed UTC hours were missed on a laptop closed overnight: a Mac opened at 10 am New York
// (15:00 UTC) after yesterday's runs still gets today's warehouse sync and ABM scores, once each.
#[test]
#[ignore = "partly: the 12 h fill window misses 02:25 UTC jobs on a Mac opened after 14:25 UTC (jobs/src/cron.rs)"]
fn a_mac_opened_at_10am_new_york_runs_the_missed_daily_jobs_once() {
    let c = cron::crontab().expect("crontab");
    let last = |k: &str| match k {
        "wh_daily" => Some(at(2027, 1, 4, 2, 25)),
        "abm_score" => Some(at(2027, 1, 4, 2, 10)),
        _ => Some(at(2027, 1, 4, 23, 0)),
    };
    let d = cron::due(&c, &last, at(2027, 1, 5, 15, 0), true);
    for task in ["wh_daily", "abm_score"] {
        let n = d.iter().filter(|(s, _)| s.task == task).count();
        assert_eq!(n, 1, "{task} after a night asleep: {n} runs");
    }
}

mod with_db {
    use gtm_db::testing::TempPg;
    use gtm_jobs::{NewJob, Runner, Tasks, add};
    use serde_json::json;
    use std::time::Duration;

    async fn pg() -> Option<(TempPg, gtm_db::PgPool)> {
        let Some(pg) = TempPg::start().await else {
            eprintln!("skipped: no Postgres binaries (set PG_BIN)");
            return None;
        };
        let db = gtm_db::connect(&pg.url, 10).await.expect("connect");
        Some((pg, db))
    }

    // a crash (panic) inside a job left it locked until its 5-minute lease ran out. A panicking handler's job is
    // failed (or handed back) within one sweep.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "partly: a panicking handler's job stays locked until its lease expires (5 min) and a sweep (jobs/src/lib.rs)"]
    async fn a_panicking_job_is_failed_or_handed_back_within_one_sweep() {
        let Some((_pg, db)) = pg().await else { return };
        let mut tasks = Tasks::default();
        tasks.add("boom", Duration::from_secs(30), |_| async {
            if std::env::var("NEVER_SET_R127").is_err() {
                panic!("handler crashed");
            }
            Ok(())
        });
        let r = Runner::new(db.clone(), tasks, 2, "r127");
        let stop = r.stopper();
        let h = tokio::spawn(async move { r.run().await });
        add(&db, NewJob::new("boom", json!({})).max_attempts(1))
            .await
            .expect("add");
        let mut row: Option<(Option<String>, i32, Option<String>)> = None;
        for _ in 0..((gtm_jobs::SWEEP.as_secs() + 5) * 4) {
            tokio::time::sleep(Duration::from_millis(250)).await;
            row = sqlx::query_as("select locked_by, attempts, last_error from pipeline.job_queue where task = 'boom'")
                .fetch_optional(&db)
                .await
                .expect("row");
            if row.as_ref().is_none_or(|r| r.0.is_none()) {
                break;
            }
        }
        stop();
        let _ = h.await;
        assert!(
            row.as_ref().is_none_or(|r| r.0.is_none()),
            "still locked after one sweep: {row:?}"
        );
    }

    // helper: a worker in a child process that does a job's work (writes its mark) and is killed before the result
    // is recorded. Runs only when the parent test starts it.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[ignore = "helper: runs only as the child process of kill_9_between_work_and_result_loses_no_job"]
    async fn child_worker() {
        let Ok(url) = std::env::var("TEST_DB") else {
            return;
        };
        let db = gtm_db::connect(&url, 4).await.expect("connect");
        let mut tasks = Tasks::default();
        let d = db.clone();
        tasks.add("boundary", Duration::from_secs(120), move |_| {
            let d = d.clone();
            async move {
                sqlx::query("insert into marks (who) values ('child')")
                    .execute(&d)
                    .await
                    .map_err(|e| e.to_string())?;
                // The work is done; the parent kills this process before the result is written.
                tokio::time::sleep(Duration::from_secs(120)).await;
                Ok(())
            }
        });
        Runner::new(db, tasks, 1, "r133-child")
            .run()
            .await
            .expect("run");
    }

    // crash-safety tests didn't kill a real process. A worker process killed with SIGKILL between doing a job's
    // work and recording its result loses no job: once its lease is over, another worker runs it to the end.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn kill_9_between_work_and_result_loses_no_job() {
        let Some((pg, db)) = pg().await else { return };
        sqlx::query(
            "create table marks (who text not null, at timestamptz not null default now())",
        )
        .execute(&db)
        .await
        .expect("marks");
        add(&db, NewJob::new("boundary", json!({})).max_attempts(5))
            .await
            .expect("add");
        let mut child = std::process::Command::new(std::env::current_exe().expect("exe"))
            .args([
                "--exact",
                "with_db::child_worker",
                "--ignored",
                "--nocapture",
            ])
            .env("TEST_DB", &pg.url)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("child");
        let mut marked = false;
        for _ in 0..240 {
            tokio::time::sleep(Duration::from_millis(250)).await;
            let n: i64 = sqlx::query_scalar("select count(*) from marks")
                .fetch_one(&db)
                .await
                .expect("count");
            if n > 0 {
                marked = true;
                break;
            }
        }
        assert!(marked, "the child worker never did the work");
        child.kill().expect("kill -9");
        let _ = child.wait();
        let locked: Option<String> =
            sqlx::query_scalar("select locked_by from pipeline.job_queue where task = 'boundary'")
                .fetch_one(&db)
                .await
                .expect("row");
        assert_eq!(
            locked.as_deref(),
            Some("r133-child"),
            "the killed worker held it"
        );
        // Its lease runs out (time passes).
        sqlx::query("update pipeline.job_queue set lease_expires_at = now() - interval '1 second', locked_at = now() - interval '1 hour' where task = 'boundary'")
            .execute(&db)
            .await
            .expect("expire");
        let mut tasks = Tasks::default();
        let d = db.clone();
        tasks.add("boundary", Duration::from_secs(30), move |_| {
            let d = d.clone();
            async move {
                sqlx::query("insert into marks (who) values ('second')")
                    .execute(&d)
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(())
            }
        });
        let r = Runner::new(db.clone(), tasks, 1, "r133-second");
        let stop = r.stopper();
        let h = tokio::spawn(async move { r.run().await });
        let mut left = 1i64;
        for _ in 0..120 {
            tokio::time::sleep(Duration::from_millis(250)).await;
            left = sqlx::query_scalar(
                "select count(*) from pipeline.job_queue where task = 'boundary'",
            )
            .fetch_one(&db)
            .await
            .expect("left");
            if left == 0 {
                break;
            }
        }
        stop();
        h.await.expect("join").expect("run");
        assert_eq!(left, 0, "the job a killed worker held was lost or stuck");
        let second: i64 = sqlx::query_scalar("select count(*) from marks where who = 'second'")
            .fetch_one(&db)
            .await
            .expect("second");
        assert_eq!(second, 1, "run to the end exactly once more");
    }
}
