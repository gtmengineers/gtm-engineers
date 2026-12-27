//! gtm-db: the Postgres pool and the migrator (PLAN step 2.2). Same database, schema and migration table as the
//! Node app (`pipeline/db.ts`, `pipeline/migrate.ts`), so either app can run against one database.

pub mod effects;
pub mod lock;
pub mod migrate;
pub mod paused;
pub mod snapshot;
pub mod tasks;
pub mod testing;

use sqlx::{Executor, postgres::PgPoolOptions};
use std::time::Duration;

pub use sqlx::PgPool;

pub const SEARCH_PATH: &str = "set search_path to pipeline, public, extensions";

/// How every pool in the app starts (nothing else calls `PgPoolOptions::new`, see tests/begin_dropped.rs): no connection
/// goes back to its pool with a transaction open, whoever dropped the work. A `begin` dropped while its answer is on the
/// way (a page left or reloaded mid-request) leaves one open in sqlx 0.8: the next request ran inside it, its writes were
/// never committed, and the rows it touched stayed locked, so every other request of that person waited.
///
/// One short round trip after the work is done, not while anyone waits for its answer. With nothing open it does nothing
/// (a bare `rollback` would log a warning each time); if it fails, the pool closes the connection.
pub fn pool_options(max: u32) -> PgPoolOptions {
    PgPoolOptions::new()
        .max_connections(max)
        .after_release(|c, _| {
            Box::pin(async move {
                c.execute("begin; rollback").await?;
                Ok(true)
            })
        })
}

/// A small pool of its own on the same database as `db`, opened when first used: for work that must commit while every
/// connection of the main pool may be waiting on it (the spending guard's holds).
pub fn beside(db: &PgPool, max: u32) -> PgPool {
    pool_options(max)
        .min_connections(0)
        .idle_timeout(Duration::from_secs(30))
        .acquire_timeout(Duration::from_secs(30))
        .after_connect(|c, _| {
            Box::pin(async move {
                c.execute(SEARCH_PATH).await?;
                Ok(())
            })
        })
        .connect_lazy_with((*db.connect_options()).clone())
}

/// The server's own pool, in the binary and in the desktop app. Every screen and action shares it and the live updates
/// keep one connection for good, so with 2 (or 4) one action that needs a second connection waited 30 seconds and failed
/// ("Finish the last run first", 27 Dec).
pub const SERVER_POOL: u32 = 16;

/// One pool per process: `max` = `DB_POOL_MAX` (20), idle 30 s. The search path is set on every new connection,
/// because poolers (Supabase's Supavisor) may drop start-up options.
pub async fn connect(url: &str, max: u32) -> Result<PgPool, sqlx::Error> {
    pool_options(max)
        .idle_timeout(Duration::from_secs(30))
        .acquire_timeout(Duration::from_secs(30))
        .after_connect(|c, _| {
            Box::pin(async move {
                c.execute(SEARCH_PATH).await?;
                Ok(())
            })
        })
        .connect(url)
        .await
}
