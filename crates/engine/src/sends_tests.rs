//! #16: an API column that changes something in the tool it calls. Its answer is lost: the engine doesn't send
//! the row again. A run nobody pressed doesn't send at all. (Unit tests may reach a fake on 127.0.0.1; see `call_live`.)
use crate::{
    executor::Engine,
    runs,
    tables::{self, ColumnSpec},
};
use serde_json::json;
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// How many requests reached a tool that takes them and answers 503, for one run started by `by`.
async fn sent(by: &str) -> Option<usize> {
    let pg = gtm_db::testing::TempPg::start().await?;
    let db = gtm_db::connect(&pg.url, 12).await.expect("connect");
    let hits = Arc::new(AtomicUsize::new(0));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let port = l.local_addr().expect("addr").port();
    let n = hits.clone();
    tokio::spawn(async move {
        while let Ok((mut s, _)) = l.accept().await {
            let mut b = [0; 4096];
            let _ = s.read(&mut b).await;
            n.fetch_add(1, Ordering::SeqCst);
            let _ = s
                .write_all(b"HTTP/1.1 503 x\r\ncontent-length: 0\r\nconnection: close\r\n\r\n")
                .await;
        }
    });
    let ws = tables::create_workspace(&db, "Once").await.expect("ws");
    let t = tables::create_table(&db, &ws.to_string(), "People", "person")
        .await
        .expect("table")
        .to_string();
    tables::add_rows(&db, &t, &[json!({ "name": "Pat" })], "test")
        .await
        .expect("row");
    tables::add_column(
        &db,
        &t,
        &ColumnSpec {
            key: "push".into(),
            name: "Push".into(),
            kind: "api".into(),
            config: json!({ "url": "https://crm.example.com/contacts", "method": "POST", "body": { "name": "{{name}}" } }),
            run_condition: None,
        },
    )
    .await
    .expect("column");
    // The test's own server isn't https, which a column needs when it's made.
    sqlx::query(
        "update columns set config = config || $2 where table_id::text = $1 and key = 'push'",
    )
    .bind(&t)
    .bind(json!({ "url": format!("http://127.0.0.1:{port}/contacts") }))
    .execute(&db)
    .await
    .expect("url");
    // Live, with no way to reach any data provider.
    let providers = gtm_providers::Providers::new(
        gtm_providers::Mode::Live,
        "http://127.0.0.1:1",
        Some("t".into()),
        Default::default(),
    )
    .expect("providers");
    let e = Engine::live(db.clone(), providers);
    let r = runs::create_run(&db, &t, &["push".to_owned()], by, None, false)
        .await
        .expect("run");
    let runner = gtm_jobs::Runner::new(db.clone(), e.tasks(), 4, "sends-test");
    let stop = runner.stopper();
    let h = tokio::spawn(async move { runner.run().await });
    for _ in 0..600 {
        let v = runs::get_run(&db, &r.run_id.to_string())
            .await
            .expect("run");
        if v["status"] == "done" || hits.load(Ordering::SeqCst) > 1 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    stop();
    h.await.expect("join").expect("runner");
    Some(hits.load(Ordering::SeqCst))
}

#[tokio::test]
async fn f16_a_lost_answer_is_not_sent_again() {
    let Some(n) = sent("ui").await else { return };
    assert_eq!(n, 1, "the row was sent again");
}
#[tokio::test]
async fn f16_a_run_nobody_pressed_sends_nothing() {
    let Some(n) = sent("schedule").await else {
        return;
    };
    assert_eq!(n, 0, "it went out without a yes");
}
