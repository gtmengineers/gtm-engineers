//! Stopping the server with a page open: its live-updates stream never ends by itself, and used to hold every quit of
//! the desktop app until its time ran out (22 s).
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_open_page_does_not_hold_the_stop() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres (set PG_BIN)");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    sqlx::query("insert into workspaces (name) values ('Stopco')")
        .execute(&db)
        .await
        .expect("ws");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let at = listener.local_addr().expect("addr");
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    let app = crate::api::routes(crate::api::Api::from_env(db), true);
    let server = tokio::spawn(crate::until(listener, app, async {
        let _ = rx.await;
    }));
    let mut page = tokio::net::TcpStream::connect(at).await.expect("connect");
    page.write_all(format!("GET /api/live HTTP/1.1\r\nhost: {at}\r\n\r\n").as_bytes())
        .await
        .expect("ask");
    let mut text = String::new();
    while !text.contains("event: ready") {
        let mut b = [0u8; 4096];
        let Ok(n) = tokio::time::timeout(Duration::from_secs(10), page.read(&mut b)).await else {
            panic!("no live stream: {text}");
        };
        let n = n.expect("read");
        assert!(n > 0, "closed early: {text}");
        text.push_str(&String::from_utf8_lossy(&b[..n]));
    }
    let t = Instant::now();
    let _ = tx.send(());
    tokio::time::timeout(Duration::from_secs(5), server)
        .await
        .expect("the server still waits for the open page")
        .expect("join")
        .expect("served");
    assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
}
