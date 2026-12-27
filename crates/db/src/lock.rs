//! Session advisory locks that are released on every exit, cancellation included.
//!
//! A session lock belongs to the connection, not to the future that took it. Taken on a pooled connection and then
//! dropped (a timeout cancels the future, an early `?`), the connection went back to the pool still holding it: every
//! later run on another connection saw "Already running", and the same connection could take it again recursively.
//! `SessionLock` owns its connection. `release` unlocks and returns it to the pool; any other exit closes the
//! connection instead, which ends the session and so frees the lock.

use sqlx::Postgres;
use sqlx::pool::PoolConnection;

/// How the lock is named: a text key hashed by Postgres (`hashtext`) or a fixed number.
#[derive(Clone, Debug)]
pub enum LockKey {
    Text(String),
    Id(i64),
}

impl From<&str> for LockKey {
    fn from(s: &str) -> Self {
        LockKey::Text(s.to_owned())
    }
}
impl From<String> for LockKey {
    fn from(s: String) -> Self {
        LockKey::Text(s)
    }
}
impl From<i64> for LockKey {
    fn from(n: i64) -> Self {
        LockKey::Id(n)
    }
}

/// A held session advisory lock and the connection that holds it.
pub struct SessionLock {
    conn: Option<PoolConnection<Postgres>>,
    key: LockKey,
}

impl SessionLock {
    /// Try once. `None` when another session holds it.
    pub async fn try_take(
        db: &sqlx::PgPool,
        key: impl Into<LockKey>,
    ) -> Result<Option<SessionLock>, sqlx::Error> {
        let key = key.into();
        let mut conn = db.acquire().await?;
        let got: bool = match &key {
            LockKey::Text(k) => {
                sqlx::query_scalar("select pg_try_advisory_lock(hashtext($1))")
                    .bind(k)
                    .fetch_one(&mut *conn)
                    .await?
            }
            LockKey::Id(n) => {
                sqlx::query_scalar("select pg_try_advisory_lock($1)")
                    .bind(n)
                    .fetch_one(&mut *conn)
                    .await?
            }
        };
        Ok(got.then(|| SessionLock {
            conn: Some(conn),
            key,
        }))
    }

    /// Wait until it's free.
    pub async fn take(
        db: &sqlx::PgPool,
        key: impl Into<LockKey>,
    ) -> Result<SessionLock, sqlx::Error> {
        let key = key.into();
        let mut conn = db.acquire().await?;
        // Closed (not pooled) if this wait is cancelled after the lock was granted.
        conn.close_on_drop();
        match &key {
            LockKey::Text(k) => {
                sqlx::query("select pg_advisory_lock(hashtext($1))")
                    .bind(k)
                    .execute(&mut *conn)
                    .await?;
            }
            LockKey::Id(n) => {
                sqlx::query("select pg_advisory_lock($1)")
                    .bind(n)
                    .execute(&mut *conn)
                    .await?;
            }
        }
        // `close_on_drop` can't be undone: release still unlocks first, and the connection is then closed rather
        // than pooled (one reconnect per waited lock).
        Ok(SessionLock {
            conn: Some(conn),
            key,
        })
    }

    /// The connection holding the lock, for work that must run on that session.
    pub fn conn(&mut self) -> &mut sqlx::PgConnection {
        #[allow(clippy::expect_used)]
        self.conn.as_mut().expect("held until release")
    }

    /// Unlock and give the connection back. If the unlock fails, the connection is closed instead.
    pub async fn release(mut self) {
        let Some(mut conn) = self.conn.take() else {
            return;
        };
        let r: Result<bool, sqlx::Error> = match &self.key {
            LockKey::Text(k) => {
                sqlx::query_scalar("select pg_advisory_unlock(hashtext($1))")
                    .bind(k)
                    .fetch_one(&mut *conn)
                    .await
            }
            LockKey::Id(n) => {
                sqlx::query_scalar("select pg_advisory_unlock($1)")
                    .bind(n)
                    .fetch_one(&mut *conn)
                    .await
            }
        };
        if !matches!(r, Ok(true)) {
            conn.close_on_drop();
        }
    }
}

impl Drop for SessionLock {
    fn drop(&mut self) {
        // Not released (cancelled, an early return, a panic): close the session so Postgres frees the lock.
        if let Some(c) = self.conn.as_mut() {
            c.close_on_drop();
        }
    }
}
