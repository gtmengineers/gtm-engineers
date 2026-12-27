//! The live hub (the app's `pipeline/live/hub.ts`): one `LISTEN gtm_changed` connection for the whole server, its
//! signals fanned out to every open `/api/live` stream (each keeps only its company's). Started by the first stream;
//! sqlx's listener reconnects by itself when the connection drops.
use serde_json::Value;
use sqlx::{PgPool, postgres::PgListener};
use std::sync::OnceLock;
use tokio::sync::broadcast;

static HUB: OnceLock<broadcast::Sender<Value>> = OnceLock::new();

pub fn subscribe(db: &PgPool) -> broadcast::Receiver<Value> {
    HUB.get_or_init(|| {
        let (tx, _) = broadcast::channel(256);
        let (db, out) = (db.clone(), tx.clone());
        tokio::spawn(async move {
            let mut wait = 1u64;
            loop {
                match PgListener::connect_with(&db).await {
                    Ok(mut l) => match l.listen("gtm_changed").await {
                        Ok(()) => {
                            wait = 1;
                            loop {
                                match l.recv().await {
                                    Ok(n) => {
                                        if let Ok(v) = serde_json::from_str::<Value>(n.payload()) {
                                            let _ = out.send(v);
                                        }
                                    }
                                    Err(e) => {
                                        eprintln!("[live] listen connection lost {e}");
                                        break;
                                    }
                                }
                            }
                        }
                        Err(e) => eprintln!("[live] listen failed {e}"),
                    },
                    Err(e) => eprintln!("[live] listen connection failed {e}"),
                }
                tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
                wait = (wait * 2).min(30);
            }
        });
        tx
    })
    .subscribe()
}
