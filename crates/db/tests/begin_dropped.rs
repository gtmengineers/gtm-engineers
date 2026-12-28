//! A page left mid-request drops its work at any point, a `begin` on its way included. The connection must come back to
//! the pool with no transaction open: the next requests are quick, nothing stays locked, and what they save is kept.
use gtm_db::testing::TempPg;
use sqlx::{Acquire, PgPool};
use std::{
    future::Future,
    path::Path,
    task::{Context, Poll, Waker},
    time::{Duration, Instant},
};

/// Starts a transaction and drops it the moment `begin` is sent. True: its answer was still on the way (a fast machine
/// can have it already, and then an open transaction is what's dropped).
async fn drop_midway(db: &PgPool) -> bool {
    let mut c = db.acquire().await.expect("connection");
    let mut begin = std::pin::pin!(c.begin());
    let first = begin.as_mut().poll(&mut Context::from_waker(Waker::noop()));
    matches!(first, Poll::Pending)
}

/// A request like the app's: the person's own row, then a save.
async fn request(db: PgPool, id: i32) {
    sqlx::query("update person set seen = now() where id = 1")
        .execute(&db)
        .await
        .expect("person");
    sqlx::query("insert into saved values ($1)")
        .bind(id)
        .execute(&db)
        .await
        .expect("save");
}

async fn open_transactions(db: &PgPool) -> i64 {
    sqlx::query_scalar("select count(*) from pg_stat_activity where datname = current_database() and state like 'idle in transaction%'")
        .fetch_one(db)
        .await
        .expect("state")
}

#[tokio::test(flavor = "multi_thread")]
async fn work_dropped_midway_leaves_no_transaction_open() {
    let Some(pg) = TempPg::start().await else {
        return;
    };
    let db = gtm_db::connect(&pg.url, 3).await.expect("pool");
    let other = gtm_db::connect(&pg.url, 1).await.expect("other");
    for q in [
        "create table saved (id int primary key)",
        "create table person (id int primary key, seen timestamptz)",
        "insert into person values (1)",
    ] {
        sqlx::query(q).execute(&other).await.expect("table");
    }
    let mut midway = 0;
    for round in 0..40 {
        let (a, b, c) = tokio::join!(drop_midway(&db), drop_midway(&db), drop_midway(&db));
        midway += usize::from(a) + usize::from(b) + usize::from(c);
        // The next requests, more than the pool has connections.
        let t = Instant::now();
        let next: Vec<_> = (0..6)
            .map(|i| tokio::spawn(request(db.clone(), round * 6 + i)))
            .collect();
        for n in next {
            tokio::time::timeout(Duration::from_secs(5), n)
                .await
                .expect("no request waits on a lock left behind")
                .expect("request");
        }
        assert!(t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());
        let kept: i64 = sqlx::query_scalar("select count(*) from saved")
            .fetch_one(&other)
            .await
            .expect("read");
        assert_eq!(kept, i64::from(round + 1) * 6, "every save is kept");
        assert_eq!(open_transactions(&other).await, 0, "nothing left open");
    }
    assert!(midway > 0, "some were dropped with the answer on its way");
    // Dropped at any other point of a transaction: all of it or none of it, and nothing left open.
    for i in 0..60_u64 {
        let db = db.clone();
        let work = tokio::spawn(async move {
            let mut tx = db.begin().await?;
            sqlx::query("update person set seen = now() where id = 1")
                .execute(&mut *tx)
                .await?;
            tx.commit().await
        });
        tokio::time::sleep(Duration::from_micros(i * 40)).await;
        work.abort();
        let _ = work.await;
    }
    tokio::time::timeout(Duration::from_secs(5), request(db.clone(), -1))
        .await
        .expect("quick");
    assert_eq!(open_transactions(&other).await, 0);
}

/// What cleaning costs, measured: `cargo test -p gtm-db --test begin_dropped -- --ignored --nocapture`.
#[tokio::test]
#[ignore = "a measurement"]
async fn what_the_clean_return_costs() {
    let Some(pg) = TempPg::start().await else {
        return;
    };
    for (what, opts) in [
        (
            "sqlx's own",
            sqlx::postgres::PgPoolOptions::new().max_connections(16),
        ),
        ("ours", gtm_db::pool_options(16)),
        (
            "sqlx's own",
            sqlx::postgres::PgPoolOptions::new().max_connections(16),
        ),
        ("ours", gtm_db::pool_options(16)),
    ] {
        let db = opts.connect(&pg.url).await.expect("pool");
        // A page load: 12 requests at once, 6 queries each.
        let t = Instant::now();
        for _ in 0..200 {
            let page: Vec<_> = (0..12)
                .map(|_| {
                    let db = db.clone();
                    tokio::spawn(async move {
                        for _ in 0..6 {
                            sqlx::query("select 1").execute(&db).await.expect("query");
                        }
                    })
                })
                .collect();
            for p in page {
                p.await.expect("page");
            }
        }
        println!("{what}: {:?} a page load", t.elapsed() / 200);
    }
}

/// Every pool is made by `gtm_db::pool_options`, so none misses this.
#[test]
fn every_pool_comes_from_one_place() {
    fn walk(dir: &Path, found: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).expect("folder").flatten() {
            let p = e.path();
            if p.is_dir() {
                if !p.ends_with("target") && !p.ends_with("db") {
                    walk(&p, found);
                }
            } else if p.extension().is_some_and(|x| x == "rs")
                && std::fs::read_to_string(&p).is_ok_and(|s| s.contains("PgPoolOptions::new"))
            {
                found.push(p.display().to_string());
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found = vec![];
    walk(&root.join("crates"), &mut found);
    walk(&root.join("desktop/src-tauri/src"), &mut found);
    assert!(found.is_empty(), "use gtm_db::pool_options: {found:?}");
}
