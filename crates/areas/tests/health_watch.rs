//! The health watch (the app's pipeline/ops/watch.check.ts, on the worker's checks): a worker with no heartbeat opens
//! one alert and one email; still down later, no second email the same day; back up, one "fixed" email and it leaves
//! Admin. Real Postgres, a stand-in sender (no mail goes out).
use gtm_areas::b::health::{self, Alert};
use gtm_db::testing::TempPg;
use std::sync::{Arc, Mutex};

type Mails = Arc<Mutex<Vec<(String, String)>>>;

async fn run(db: &gtm_db::PgPool, mails: &Mails, ok: bool) -> Vec<Alert> {
    let firing = health::b_checks(db).await;
    let m = mails.clone();
    health::run_watch(db, firing, "b:", move |s, t| async move {
        if !ok {
            return Err("not sent".into());
        }
        m.lock().expect("lock").push((s, t));
        Ok(())
    })
    .await
}

#[tokio::test]
async fn worker_down_opens_mails_once_and_clears() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let mails: Mails = Arc::default();

    // Never started: one bad alert, one email (when sending fails, it goes again next run).
    let a = run(&db, &mails, false).await;
    assert!(
        a.iter()
            .any(|x| x.key == "b:worker_down" && x.title == "The worker has never started"),
        "{a:?}"
    );
    assert!(mails.lock().expect("lock").is_empty());
    run(&db, &mails, true).await;
    {
        let m = mails.lock().expect("lock");
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].0, "GTM Engineers health: 1 still open");
        assert!(
            m[0].1
                .starts_with("STILL OPEN · The worker has never started"),
            "{}",
            m[0].1
        );
        assert!(m[0].1.ends_with("/admin"));
    }
    assert!(
        health::open_alerts(&db)
            .await
            .iter()
            .any(|v| v["key"] == "b:worker_down" && v["level"] == "bad")
    );

    // Still down: no second email the same day.
    run(&db, &mails, true).await;
    assert_eq!(mails.lock().expect("lock").len(), 1);

    // The worker beats: one "fixed" email, gone from Admin; an old-watch alert is left alone.
    sqlx::query(
        "insert into ops_alerts (key, level, title) values ('disk', 'warn', 'Database is big')",
    )
    .execute(&db)
    .await
    .expect("old alert");
    health::beat(&db, "worker", &serde_json::json!({}))
        .await
        .expect("beat");
    let a = run(&db, &mails, true).await;
    assert!(a.is_empty(), "{a:?}");
    {
        let m = mails.lock().expect("lock");
        assert_eq!(m.len(), 2);
        assert_eq!(m[1].0, "GTM Engineers health: 1 fixed");
        assert!(m[1].1.starts_with("FIXED · The worker has never started"));
    }
    let open = health::open_alerts(&db).await;
    assert_eq!(open.len(), 1, "{open:?}");
    assert_eq!(open[0]["key"], "disk");

    // Down again later: a new alert, a new email.
    sqlx::query("update ops_heartbeats set at = now() - interval '12 minutes'")
        .execute(&db)
        .await
        .expect("old beat");
    run(&db, &mails, true).await;
    let m = mails.lock().expect("lock");
    assert_eq!(m.len(), 3);
    assert_eq!(
        m[2].0,
        "GTM Engineers health: The worker is down: no heartbeat for 12 minutes"
    );
}
