//! Health.
//! - `GET /api/health`: `{"ok":true}`, exactly as Node; never touches the database, so a database blip doesn't get
//!   the app restarted by the host's load balancer. The first route Rust answers itself.
//! - `GET /_gateway/health`: the numbers (this process's memory, uptime, whether Node answers, the job queue and when
//!   a job last finished). Answered only to requests from this machine.

use axum::{
    Json,
    extract::{ConnectInfo, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde_json::{Value, json};
use std::{net::SocketAddr, time::Instant};

pub async fn ok() -> Json<Value> {
    Json(json!({ "ok": true }))
}

#[derive(Clone)]
pub struct Health {
    pub started: Instant,
    pub upstream: String,
    pub db: Option<gtm_db::PgPool>,
}

pub async fn details(
    State(h): State<Health>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
) -> Response {
    if !peer.ip().is_loopback() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let mem = memory_stats::memory_stats().map(|m| m.physical_mem / 1_048_576);
    let node = node_up(&h.upstream).await;
    let queue = match &h.db {
        Some(db) => queue(db)
            .await
            .unwrap_or_else(|e| json!({ "error": e.to_string() })),
        None => Value::Null,
    };
    Json(json!({
        "ok": true,
        "rss_mb": mem,
        "uptime_s": h.started.elapsed().as_secs(),
        "node": node,
        "queue": queue,
    }))
    .into_response()
}

/// Node's own health route answers 200 within 2 s.
async fn node_up(upstream: &str) -> bool {
    let Some(addr) = upstream.strip_prefix("http://") else {
        return false;
    };
    let probe = async {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut s = tokio::net::TcpStream::connect(addr).await.ok()?;
        s.write_all(b"GET /api/health HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\n\r\n")
            .await
            .ok()?;
        let mut head = [0u8; 12];
        s.read_exact(&mut head).await.ok()?;
        Some(head.ends_with(b"200"))
    };
    tokio::time::timeout(std::time::Duration::from_secs(2), probe)
        .await
        .ok()
        .flatten()
        .unwrap_or(false)
}

/// graphile-worker's queue: jobs waiting now, running, failing, and the oldest wait.
async fn queue(db: &gtm_db::PgPool) -> Result<Value, sqlx::Error> {
    let has: Option<String> =
        sqlx::query_scalar("select to_regclass('graphile_worker._private_jobs')::text")
            .fetch_one(db)
            .await?;
    if has.is_none() {
        return Ok(json!({ "jobs": "no queue tables" }));
    }
    let (ready, running, failing, oldest): (i64, i64, i64, Option<f64>) = sqlx::query_as(
        "select count(*) filter (where locked_at is null and run_at <= now() and attempts < max_attempts),
                count(*) filter (where locked_at is not null),
                count(*) filter (where last_error is not null and attempts < max_attempts),
                extract(epoch from now() - min(run_at) filter (where locked_at is null and run_at <= now()))::float8
           from graphile_worker._private_jobs",
    )
    .fetch_one(db)
    .await?;
    Ok(
        json!({ "ready": ready, "running": running, "retrying": failing, "oldest_wait_s": oldest.map(|s| s.round()) }),
    )
}
