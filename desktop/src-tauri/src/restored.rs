//! What a restore must remember. The backup also puts back work that was waiting to go
//! out, so before the database is replaced its once-only receipts since the backup are read, and a note travels inside
//! the restored database folder (it goes live in the same swap). At the next start, before the server and the worker,
//! `gtm_areas::restored` holds what may already have gone out and lists it on one Work card.

use serde_json::{Value, json};
use std::path::Path;

/// The note, inside the database folder.
pub const NOTE: &str = "gtm-restored.json";

/// The receipts since `made`, from the database about to be replaced (stopped). None when it can't be read: a new
/// computer, a damaged database, other keys. A restore never fails for it: those items are asked about instead.
fn receipts(app_data: &Path, secrets: Option<&Value>, made: &str) -> Option<Value> {
    let data = app_data.join("postgres");
    if !data.join("PG_VERSION").exists() || made.is_empty() {
        return None;
    }
    let password = secrets?["DB_PASSWORD"].as_str()?.to_owned();
    let bin = crate::pgtools::dir()?.to_owned();
    let logs = app_data.join("logs-restore");
    let made = made.to_owned();
    // Its own thread and runtime: a restore runs from sync code that may itself be inside a runtime.
    let r = std::thread::spawn(move || -> Result<Value, String> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        rt.block_on(async move {
            let port = crate::pg::free_port(54420).ok_or("no free port")?;
            let mut pg = crate::pg::start(crate::pg::Start {
                bin,
                data,
                port,
                password: password.clone(),
                logs: logs.clone(),
            })
            .await
            .map_err(|e| format!("{e:?}"))?;
            let r = match gtm_db::connect(&crate::pg::url(port, &password), 1).await {
                Ok(db) => {
                    let v = gtm_areas::restored::receipts(&db, &made).await;
                    db.close().await;
                    Ok(v)
                }
                Err(e) => Err(e.to_string()),
            };
            pg.stop();
            let _ = std::fs::remove_dir_all(&logs);
            r
        })
    })
    .join();
    match r {
        Ok(Ok(v)) => Some(v),
        Ok(Err(e)) => {
            eprintln!("gtm desktop: what went out since the backup couldn't be read: {e}");
            None
        }
        Err(_) => None,
    }
}

/// Write the note into the staged database.
pub fn note(
    app_data: &Path,
    secrets: Option<&Value>,
    made: &str,
    stage_db: &Path,
) -> Result<(), String> {
    let n = json!({
        "id": chrono::Utc::now().to_rfc3339(), "made": made, "receipts": receipts(app_data, secrets, made),
    });
    std::fs::write(stage_db.join(NOTE), n.to_string())
        .map_err(|e| format!("Couldn't note the restore: {e}"))
}
