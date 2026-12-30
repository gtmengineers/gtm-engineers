//! How many calls go through the company's own sign-in account (Composio): its free plan stops at 10,000 a month. Each
//! call is counted here as it's sent and written down every minute, and a warehouse update counts its own.

use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

/// Calls a month on the free plan (composio.dev/pricing).
pub const FREE: i64 = 10_000;

static SENT: LazyLock<Mutex<HashMap<String, i64>>> = LazyLock::new(Mutex::default);
tokio::task_local! { static RUN: Arc<AtomicI64>; }

pub fn add(company: &str) {
    *SENT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .entry(company.to_owned())
        .or_default() += 1;
    let _ = RUN.try_with(|n| n.fetch_add(1, Ordering::Relaxed));
}

/// Run `f` and count the calls it sends.
pub async fn counted<F: Future>(f: F) -> (F::Output, i64) {
    let n = Arc::new(AtomicI64::new(0));
    let out = RUN.scope(n.clone(), f).await;
    (out, n.load(Ordering::Relaxed))
}

/// Write down what was sent since the last time. What can't be written is kept for the next.
pub async fn flush(db: &PgPool) {
    let sent = std::mem::take(&mut *SENT.lock().unwrap_or_else(|e| e.into_inner()));
    for (co, n) in sent {
        let r = sqlx::query(
            "insert into pipeline.composio_calls (company_id, day, calls) select id, (now() at time zone 'UTC')::date, $2 from pipeline.workspaces where id::text = $1
             on conflict (company_id, day) do update set calls = pipeline.composio_calls.calls + excluded.calls",
        )
        .bind(&co)
        .bind(n)
        .execute(db)
        .await;
        if let Err(e) = r {
            eprintln!("[composio] count: {e}");
            *SENT
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .entry(co)
                .or_default() += n;
        }
    }
}

/// May a first copy go on reading `source`? It leaves half of the month's free calls for everything else, unless the
/// person wants it all now. One that has used little itself always may, so a tool connected late still comes in.
pub async fn room(db: &PgPool, company: &str, source: &str) -> bool {
    flush(db).await;
    sqlx::query_scalar(
        "select coalesce((select older = 'all' from wh.sources where company_id::text = $1 and source = $2), false)
             or (select coalesce(sum(calls), 0) from pipeline.composio_calls where company_id::text = $1 and day >= date_trunc('month', now() at time zone 'UTC')::date) < $3
             or (select coalesce(sum(calls), 0) from wh.sync_runs where company_id::text = $1 and source = $2
                  and started_at >= date_trunc('month', now() at time zone 'UTC') at time zone 'UTC') < 1000",
    )
    .bind(company)
    .bind(source)
    .bind(FREE / 2)
    .fetch_one(db)
    .await
    .unwrap_or(true)
}
