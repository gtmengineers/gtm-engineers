//! "done when": 10,000 jobs over 4 workers, none lost, none run twice, retries respected; keys replace;
//! a stopped worker hands its job back.
use gtm_db::testing::TempPg;
use gtm_jobs::{NewJob, Runner, Tasks, add, add_many};
use serde_json::json;
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

async fn pg() -> Option<(TempPg, gtm_db::PgPool)> {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries (set PG_BIN)");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 30).await.expect("connect");
    Some((pg, db))
}

async fn wait_empty(db: &gtm_db::PgPool, secs: u64) -> i64 {
    for _ in 0..secs * 10 {
        let n: i64 = sqlx::query_scalar(
            "select count(*) from pipeline.job_queue where attempts < max_attempts",
        )
        .fetch_one(db)
        .await
        .expect("count");
        if n == 0 {
            return 0;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    sqlx::query_scalar("select count(*) from pipeline.job_queue")
        .fetch_one(db)
        .await
        .expect("count")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ten_thousand_jobs_four_workers_none_lost_none_twice() {
    let Some((_pg, db)) = pg().await else { return };
    const N: usize = 10_000;
    let seen = Arc::new((0..N).map(|_| AtomicUsize::new(0)).collect::<Vec<_>>());
    let mut stops = vec![];
    let mut handles = vec![];
    for w in 0..4 {
        let mut tasks = Tasks::default();
        let s = seen.clone();
        tasks.add("count", Duration::from_secs(10), move |j| {
            let s = s.clone();
            async move {
                let i = j.payload["i"].as_u64().ok_or("no i")? as usize;
                s[i].fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
        });
        let r = Runner::new(db.clone(), tasks, 8, &format!("w{w}"));
        stops.push(r.stopper());
        handles.push(tokio::spawn(async move { r.run().await }));
    }
    for chunk in (0..N).collect::<Vec<_>>().chunks(2_000) {
        add_many(
            &db,
            chunk
                .iter()
                .map(|i| NewJob::new("count", json!({ "i": i })))
                .collect(),
        )
        .await
        .expect("add");
    }
    assert_eq!(wait_empty(&db, 120).await, 0, "every job done");
    for s in &stops {
        s();
    }
    for h in handles {
        h.await.expect("join").expect("run");
    }
    let twice = seen
        .iter()
        .filter(|c| c.load(Ordering::SeqCst) != 1)
        .count();
    assert_eq!(twice, 0, "each job ran exactly once");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn retries_then_gives_up_and_keys_replace() {
    let Some((_pg, db)) = pg().await else { return };
    let tries = Arc::new(AtomicUsize::new(0));
    let mut tasks = Tasks::default();
    let t = tries.clone();
    tasks.add("flaky", Duration::from_secs(5), move |j| {
        let t = t.clone();
        async move {
            t.fetch_add(1, Ordering::SeqCst);
            if j.attempts < 2 {
                Err("not yet".into())
            } else {
                Ok(())
            }
        }
    });
    tasks.add("always_fails", Duration::from_secs(5), |_| async {
        Err("broken".to_string())
    });
    // Backoff is e^attempts seconds (e ≈ 2.7 s after the first failure): the worker must wake for it on its own.
    let r = Runner::new(db.clone(), tasks, 4, "r1");
    let stop = r.stopper();
    let h = tokio::spawn(async move { r.run().await });
    add(
        &db,
        NewJob {
            max_attempts: Some(3),
            ..NewJob::new("flaky", json!({}))
        },
    )
    .await
    .expect("add");
    add(
        &db,
        NewJob {
            max_attempts: Some(2),
            ..NewJob::new("always_fails", json!({}))
        },
    )
    .await
    .expect("add");
    tokio::time::sleep(Duration::from_secs(8)).await;
    stop();
    h.await.expect("join").expect("run");
    assert_eq!(
        tries.load(Ordering::SeqCst),
        2,
        "flaky: failed once, then succeeded"
    );
    let left: Vec<(String, i32, Option<String>)> =
        sqlx::query_as("select task, attempts, last_error from pipeline.job_queue")
            .fetch_all(&db)
            .await
            .expect("rows");
    assert_eq!(
        left,
        vec![("always_fails".into(), 2, Some("broken".into()))],
        "gave up after max_attempts, error kept"
    );

    // Keys: a waiting job with the same key is replaced, not doubled.
    add(&db, NewJob::new("later", json!({"v": 1})).key("k1"))
        .await
        .expect("add");
    add(&db, NewJob::new("later", json!({"v": 2})).key("k1"))
        .await
        .expect("add");
    let rows: Vec<serde_json::Value> =
        sqlx::query_scalar("select payload from pipeline.job_queue where task = 'later'")
            .fetch_all(&db)
            .await
            .expect("rows");
    assert_eq!(rows, vec![json!({"v": 2})]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stopping_hands_back_a_running_job() {
    let Some((_pg, db)) = pg().await else { return };
    let mut tasks = Tasks::default();
    tasks.add("slow", Duration::from_secs(60), |_| async {
        tokio::time::sleep(Duration::from_secs(30)).await;
        Ok(())
    });
    let mut r = Runner::new(db.clone(), tasks, 1, "s1");
    r.grace = Duration::from_millis(200);
    let stop = r.stopper();
    let h = tokio::spawn(async move { r.run().await });
    add(&db, NewJob::new("slow", json!({}))).await.expect("add");
    tokio::time::sleep(Duration::from_millis(500)).await;
    stop();
    h.await.expect("join").expect("run");
    let (locked, attempts): (Option<String>, i32) =
        sqlx::query_as("select locked_by, attempts from pipeline.job_queue")
            .fetch_one(&db)
            .await
            .expect("row");
    assert_eq!((locked, attempts), (None, 0), "released, try not counted");
}

/// A send that is on its way out is finished, not cut, when the app quits; other work in the same worker is handed back
/// once the send is done.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stopping_lets_a_send_finish() {
    let Some((_pg, db)) = pg().await else { return };
    let mut tasks = Tasks::default();
    tasks.add("send", Duration::from_secs(60), |_| async {
        tokio::time::sleep(Duration::from_millis(1500)).await;
        Ok(())
    });
    tasks.add("think", Duration::from_secs(60), |_| async {
        tokio::time::sleep(Duration::from_secs(30)).await;
        Ok(())
    });
    tasks.finish_first(&["send"]);
    let mut r = Runner::new(db.clone(), tasks, 2, "s1");
    r.grace = Duration::from_millis(100);
    let stop = r.stopper();
    let h = tokio::spawn(async move { r.run().await });
    for t in ["send", "think"] {
        add(&db, NewJob::new(t, json!({}))).await.expect("add");
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    let t = std::time::Instant::now();
    stop();
    h.await.expect("join").expect("run");
    assert!(t.elapsed() < Duration::from_secs(4), "{:?}", t.elapsed());
    let left: Vec<(String, Option<String>, i32)> =
        sqlx::query_as("select task, locked_by, attempts from pipeline.job_queue")
            .fetch_all(&db)
            .await
            .expect("rows");
    assert_eq!(left, [("think".to_owned(), None, 0)]);
}

/// The worker keeps going when its database connections drop (Postgres restarted, the Mac slept):
/// it logs, waits and reconnects, and runs what's added after.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_worker_survives_its_connections_dropping() {
    let Some((_pg, db)) = pg().await else { return };
    let done = Arc::new(AtomicUsize::new(0));
    let mut tasks = Tasks::default();
    let d = done.clone();
    tasks.add("tick", Duration::from_secs(10), move |_| {
        let d = d.clone();
        async move {
            d.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    });
    let r = Runner::new(db.clone(), tasks, 2, "survivor");
    let stop = r.stopper();
    let h = tokio::spawn(async move { r.run().await });
    add(&db, NewJob::new("tick", json!({}))).await.expect("add");
    assert_eq!(wait_empty(&db, 20).await, 0);
    // Every other connection cut, the worker's listener and pool connections included.
    let admin = gtm_db::connect(&_pg.url, 1).await.expect("admin");
    sqlx::query("select pg_terminate_backend(pid) from pg_stat_activity where pid <> pg_backend_pid() and datname = current_database()")
        .execute(&admin)
        .await
        .expect("cut");
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(
        !h.is_finished(),
        "still running after its connections dropped"
    );
    add(&admin, NewJob::new("tick", json!({})))
        .await
        .expect("add after");
    assert_eq!(wait_empty(&admin, 40).await, 0, "and runs work added after");
    assert_eq!(done.load(Ordering::SeqCst), 2);
    stop();
    h.await.expect("join").expect("run");
}
