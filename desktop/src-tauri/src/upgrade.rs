//! Database changes at start, made safe. Before anything is applied the app looks (reads only): a database changed by
//! a newer version (an older app was installed over it) is never touched; a broken build is refused. When an update
//! brings new changes for a database that already has data, a backup is made and test-opened first (`backup.rs`); if
//! that fails, nothing is changed. Each change then runs in its own transaction (`gtm_db::migrate`), so a failing one
//! leaves nothing behind, and the window says so in plain words with Try again / Restore (`recover.rs`).

use std::future::Future;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum Problem {
    /// Made by a newer version: install the latest.
    Newer,
    /// This build doesn't match what the database has applied (a broken build).
    Damaged(String),
    /// The safety backup before the update failed: nothing was changed.
    BackupFailed(String),
    /// A change failed and was rolled back; `backup`: the safety copy made just before.
    Failed {
        detail: String,
        backup: Option<PathBuf>,
    },
}

/// Look, back up when an update has changes for existing data, then apply (`apply`: the migrations and the first
/// company). Returns the backup made, if any.
pub async fn run<B, BF, A, AF>(
    url: &str,
    dir: &Path,
    backup: B,
    apply: A,
) -> Result<Option<PathBuf>, Problem>
where
    B: FnOnce() -> BF,
    BF: Future<Output = Result<PathBuf, String>>,
    A: FnOnce() -> AF,
    AF: Future<Output = Result<(), String>>,
{
    let failed = |detail: String| Problem::Failed {
        detail,
        backup: None,
    };
    let pool = gtm_db::connect(url, 1)
        .await
        .map_err(|e| failed(e.to_string()))?;
    let verdict = gtm_db::migrate::verdict(&pool, dir).await;
    pool.close().await;
    let made = match verdict.map_err(|e| failed(e.to_string()))? {
        gtm_db::migrate::Verdict::Newer { database, app } => {
            eprintln!(
                "gtm desktop: the database has change {database}, this app knows up to {app}: not touching it"
            );
            return Err(Problem::Newer);
        }
        gtm_db::migrate::Verdict::Damaged(why) => return Err(Problem::Damaged(why)),
        gtm_db::migrate::Verdict::Ready { pending, fresh } if !pending.is_empty() && !fresh => {
            eprintln!(
                "gtm desktop: {} database change(s) to apply; backing up first",
                pending.len()
            );
            Some(backup().await.map_err(Problem::BackupFailed)?)
        }
        gtm_db::migrate::Verdict::Ready { .. } => None,
    };
    apply().await.map_err(|detail| Problem::Failed {
        detail,
        backup: made.clone(),
    })?;
    Ok(made)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pg;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// On a real Postgres: a new install applies without a backup; an update backs up first; a failing change is
    /// rolled back (its table isn't there) and reported with the backup; a newer database is refused and left exactly
    /// as it was; a failed backup changes nothing.
    #[tokio::test]
    async fn backup_first_rollback_and_newer_refusal() {
        let Some(bin) = pg::test_pg_dir() else {
            eprintln!("skipped: set GTM_PG_DIR or PG_BIN");
            return;
        };
        let root = std::env::temp_dir().join(format!("gtm-upgrade-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let mig = root.join("migrations");
        std::fs::create_dir_all(&mig).expect("dir");
        let port = pg::free_port(55760).expect("port");
        let mut db = pg::start(pg::Start {
            bin,
            data: root.join("postgres"),
            port,
            password: "upgrade-pw".into(),
            logs: root.join("logs"),
        })
        .await
        .expect("start");
        let url = pg::url(port, "upgrade-pw");
        let backups = AtomicUsize::new(0);
        let back_up = || async {
            backups.fetch_add(1, Ordering::SeqCst);
            Ok::<PathBuf, String>(root.join("backup-1"))
        };
        let apply = || async {
            let pool = gtm_db::connect(&url, 1).await.map_err(|e| e.to_string())?;
            gtm_db::migrate::migrate(&pool, &mig, |_| {})
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        };
        let count = |sql: &'static str| {
            let url = url.clone();
            async move {
                let pool = gtm_db::connect(&url, 1).await.expect("pool");
                sqlx::query_scalar::<_, i64>(sql)
                    .fetch_one(&pool)
                    .await
                    .unwrap_or(-1)
            }
        };
        std::fs::write(
            mig.join("0001_notes.sql"),
            "create table pipeline.notes (id int);\ninsert into pipeline.notes values (1);\n",
        )
        .expect("write");
        // A new install: no backup needed.
        assert!(
            run(&url, &mig, back_up, apply)
                .await
                .expect("fresh")
                .is_none()
        );
        assert_eq!(backups.load(Ordering::SeqCst), 0);
        // An update whose change fails half way: backed up first, nothing from it kept.
        std::fs::write(
            mig.join("0002_broken.sql"),
            "create table pipeline.half (id int);\nselect 1/0;\n",
        )
        .expect("write");
        match run(&url, &mig, back_up, apply).await {
            Err(Problem::Failed { backup, detail }) => {
                assert_eq!(backup, Some(root.join("backup-1")));
                assert!(detail.contains("0002_broken"), "{detail}");
            }
            other => panic!("expected a failure: {other:?}"),
        }
        assert_eq!(backups.load(Ordering::SeqCst), 1);
        assert_eq!(
            count("select count(*) from pg_tables where tablename = 'half'").await,
            0,
            "rolled back"
        );
        assert_eq!(count("select count(*) from pipeline.notes").await, 1);
        // A failed backup: nothing is applied.
        std::fs::write(
            mig.join("0002_broken.sql"),
            "create table pipeline.later (id int);\n",
        )
        .expect("write");
        let no_backup = || async { Err::<PathBuf, String>("disk full".into()) };
        assert!(matches!(
            run(&url, &mig, no_backup, apply).await,
            Err(Problem::BackupFailed(_))
        ));
        assert_eq!(
            count("select count(*) from pg_tables where tablename = 'later'").await,
            0
        );
        // A newer version changed it (change 0050 this build doesn't have): refused, nothing touched.
        {
            let pool = gtm_db::connect(&url, 1).await.expect("pool");
            sqlx::query("insert into pipeline.schema_migrations (id, name, checksum) values (50, 'from_the_future', 'x')")
                .execute(&pool)
                .await
                .expect("future");
        }
        let before = count("select count(*) from pipeline.schema_migrations").await;
        assert!(matches!(
            run(&url, &mig, back_up, apply).await,
            Err(Problem::Newer)
        ));
        assert_eq!(
            count("select count(*) from pipeline.schema_migrations").await,
            before
        );
        assert_eq!(
            count("select count(*) from pg_tables where tablename = 'later'").await,
            0
        );
        assert_eq!(backups.load(Ordering::SeqCst), 1, "no backup for a refusal");
        db.stop();
        let _ = std::fs::remove_dir_all(&root);
    }
}
