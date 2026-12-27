//! gtm-mcp over stdio: `claude mcp add outbound -e DATABASE_URL=… -e WORKSPACE_ID=… -- gtm-mcp`.
//! THREAD_ID (set by the in-app AI panel) logs every call to that thread.

use gtm_mcp::Server;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let Some(workspace_id) = env("WORKSPACE_ID") else {
        eprintln!("Set WORKSPACE_ID (your workspace's id)");
        std::process::exit(1);
    };
    let Some(url) = env("DATABASE_URL") else {
        eprintln!("Set DATABASE_URL");
        std::process::exit(1);
    };
    let db = match gtm_db::connect(&url, 4).await {
        Ok(db) => db,
        Err(e) => {
            eprintln!("Can't reach the database: {e}");
            std::process::exit(1);
        }
    };
    let server = Server {
        db,
        workspace_id,
        thread: env("THREAD_ID"),
        outside: None,
        host: None,
    };
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut out = tokio::io::stdout();
    while let Ok(Some(line)) = lines.next_line().await {
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(Value::Array(batch)) => {
                let mut all = vec![];
                for m in &batch {
                    if let Some(r) = server.handle(m).await {
                        all.push(r);
                    }
                }
                (!all.is_empty()).then(|| Value::Array(all))
            }
            Ok(m) => server.handle(&m).await,
            Err(_) => Some(
                json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "Parse error" } }),
            ),
        };
        if let Some(r) = reply {
            let mut s = r.to_string();
            s.push('\n');
            if out.write_all(s.as_bytes()).await.is_err() || out.flush().await.is_err() {
                break;
            }
        }
    }
}
