//! Port of `pipeline/migrate.ts`: numbered SQL files run once each, in order, each in its own transaction, recorded
//! in `pipeline.schema_migrations` with a sha256 checksum of the file's SQL without its comments (so a comment can be
//! reworded, as the public copy's are, without breaking installs). Rows recorded by older builds hold the checksum of
//! the whole file; they still match and are moved to the new checksum. Same advisory lock key, same table, same
//! "-- migrate: no-transaction" rule, same baseline adoption, same error messages.

use regex::Regex;
use sha2::{Digest, Sha256};
use sqlx::{Connection, Executor, PgConnection, PgPool, Row};
use std::{
    path::Path,
    sync::LazyLock,
    time::{Duration, Instant},
};

const LOCK: i64 = 8_190_188;
const LOCK_WAIT: Duration = Duration::from_secs(600);
static FILE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d{4})_([a-z0-9_]+)\.sql$").expect("re"));
static NO_TX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^--\s*migrate:\s*no-transaction\b").expect("re"));
static STMT_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m);[ \t\r\f\v]*$").expect("re"));
static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\s*--.*$").expect("re"));

#[derive(Debug, Clone)]
pub struct MigrationFile {
    pub id: i32,
    pub name: String,
    pub file: String,
    pub sql: String,
    pub checksum: String,
    /// The whole file's checksum, as builds before comment-free checksums recorded it.
    pub legacy_checksum: String,
    /// Whole-file checksums of this file's earlier versions (`checksums-earlier.txt`): a database that recorded one
    /// of them ran this file before only its comments changed.
    pub earlier: Vec<String>,
    pub no_tx: bool,
}

/// The SQL that a checksum covers: comments (from `--` at a line start or after a space) and blank lines left out.
pub fn code_only(sql: &str) -> String {
    let mut out = String::new();
    for line in sql.split('\n') {
        let cut = if line.starts_with("--") {
            0
        } else {
            [" --", "\t--"]
                .iter()
                .filter_map(|m| line.find(m))
                .min()
                .unwrap_or(line.len())
        };
        let code = line[..cut].trim_end();
        if !code.trim().is_empty() {
            out.push_str(code);
            out.push('\n');
        }
    }
    out
}

impl MigrationFile {
    /// Does a recorded checksum belong to this file (today's or an older build's)?
    pub fn matches(&self, recorded: &str) -> bool {
        recorded == self.checksum
            || recorded == self.legacy_checksum
            || self.earlier.iter().any(|e| e == recorded)
    }
}

#[derive(Debug, Clone)]
pub struct Applied {
    pub id: i32,
    pub name: String,
    pub checksum: String,
}

pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// The numbered files, in order. Two files with one number is an error.
pub fn files(dir: &Path) -> Result<Vec<MigrationFile>, Error> {
    let mut names: Vec<String> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect();
    names.sort();
    let earlier = std::fs::read_to_string(dir.join("checksums-earlier.txt")).unwrap_or_default();
    let earlier_of = |id: i32| -> Vec<String> {
        earlier
            .lines()
            .filter_map(|l| l.split_once(' '))
            .filter(|(n, _)| n.trim().parse::<i32>().ok() == Some(id))
            .map(|(_, h)| h.trim().to_string())
            .collect()
    };
    let mut out: Vec<MigrationFile> = Vec::new();
    for file in names {
        let Some(m) = FILE_RE.captures(&file) else {
            if file.ends_with(".sql") {
                return Err(format!("Migration {file}: name it like 0002_add_thing.sql").into());
            }
            continue;
        };
        let sql = std::fs::read_to_string(dir.join(&file))?.replace("\r\n", "\n");
        let id: i32 = m[1].parse()?;
        if let Some(x) = out.iter().find(|x| x.id == id) {
            return Err(format!("Two migrations numbered {}: {} and {file}", &m[1], x.file).into());
        }
        let head = sql.split('\n').take(5).collect::<Vec<_>>().join("\n");
        out.push(MigrationFile {
            id,
            name: m[2].to_string(),
            checksum: hex::encode(Sha256::digest(code_only(&sql).as_bytes())),
            legacy_checksum: hex::encode(Sha256::digest(sql.as_bytes())),
            earlier: earlier_of(id),
            no_tx: NO_TX.is_match(&head),
            file,
            sql,
        });
    }
    Ok(out)
}

/// Statements of a no-transaction file: split at ";" at a line end, comment lines removed (as Node does).
pub fn statements(sql: &str) -> Vec<String> {
    STMT_END
        .split(sql)
        .map(|x| COMMENT.replace_all(x, "").trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

async fn applied(c: &mut PgConnection) -> Result<Vec<Applied>, Error> {
    let has: Option<String> =
        sqlx::query_scalar("select to_regclass('pipeline.schema_migrations')::text")
            .fetch_one(&mut *c)
            .await?;
    if has.is_none() {
        return Ok(vec![]);
    }
    let rows = sqlx::query("select id, name, checksum from pipeline.schema_migrations order by id")
        .fetch_all(&mut *c)
        .await?;
    Ok(rows
        .iter()
        .map(|r| Applied {
            id: r.get("id"),
            name: r.get("name"),
            checksum: r.get("checksum"),
        })
        .collect())
}

pub struct Status {
    pub applied: Vec<Applied>,
    pub pending: Vec<MigrationFile>,
    pub edited: Vec<MigrationFile>,
    pub missing: Vec<Applied>,
}

/// What's applied, what's waiting, and any applied file that changed or went missing.
pub async fn status(pool: &PgPool, dir: &Path) -> Result<Status, Error> {
    let files = files(dir)?;
    let mut c = pool.acquire().await?;
    let applied = applied(&mut c).await?;
    Ok(Status {
        pending: files
            .iter()
            .filter(|f| !applied.iter().any(|a| a.id == f.id))
            .cloned()
            .collect(),
        edited: files
            .iter()
            .filter(|f| {
                applied
                    .iter()
                    .any(|a| a.id == f.id && !f.matches(&a.checksum))
            })
            .cloned()
            .collect(),
        missing: applied
            .iter()
            .filter(|a| !files.iter().any(|f| f.id == a.id))
            .cloned()
            .collect(),
        applied,
    })
}

/// What starting this build on this database would do, worked out without changing anything.
#[derive(Debug)]
pub enum Verdict {
    /// Fine to go on: these files are waiting (`fresh`: nothing was ever applied, a new install).
    Ready {
        pending: Vec<MigrationFile>,
        fresh: bool,
    },
    /// The database was changed by a newer build (it holds migrations past this build's last file): this build must
    /// not touch it.
    Newer { database: i32, app: i32 },
    /// An applied file is gone (not past the end) or was edited: a broken build, not the person's doing.
    Damaged(String),
}

/// Look before migrating: reads only (no schema or table is created).
pub async fn verdict(pool: &PgPool, dir: &Path) -> Result<Verdict, Error> {
    let files = files(dir)?;
    let mut c = pool.acquire().await?;
    let applied = applied(&mut c).await?;
    let last = files.iter().map(|f| f.id).max().unwrap_or(0);
    if let Some(top) = applied.iter().map(|a| a.id).filter(|id| *id > last).max() {
        return Ok(Verdict::Newer {
            database: top,
            app: last,
        });
    }
    for a in &applied {
        match files.iter().find(|f| f.id == a.id) {
            None => {
                return Ok(Verdict::Damaged(format!(
                    "Migration {:04}_{} was applied but this build doesn't have it",
                    a.id, a.name
                )));
            }
            Some(f) if !f.matches(&a.checksum) => {
                return Ok(Verdict::Damaged(format!(
                    "Migration {} differs from the one applied",
                    f.file
                )));
            }
            _ => {}
        }
    }
    Ok(Verdict::Ready {
        fresh: applied.is_empty(),
        pending: files
            .into_iter()
            .filter(|f| !applied.iter().any(|a| a.id == f.id))
            .collect(),
    })
}

/// Apply the missing migrations. Returns the files applied this run.
pub async fn migrate(pool: &PgPool, dir: &Path, log: impl Fn(&str)) -> Result<Vec<String>, Error> {
    let files = files(dir)?;
    let t0 = Instant::now();
    // Closed, not pooled, if the run is cancelled while it holds the lock.
    let mut held = loop {
        if let Some(l) = crate::lock::SessionLock::try_take(pool, LOCK).await? {
            break l;
        }
        if t0.elapsed() > LOCK_WAIT {
            return Err("Another migration run has held the lock for 10 minutes; nothing was applied. Check for a stuck release.".into());
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    };
    let out = run(held.conn(), &files, &log).await;
    let _ = held.conn().execute(crate::SEARCH_PATH).await;
    held.release().await;
    out
}

async fn run(
    c: &mut PgConnection,
    files: &[MigrationFile],
    log: &impl Fn(&str),
) -> Result<Vec<String>, Error> {
    c.execute("create schema if not exists pipeline").await?;
    c.execute(
        "create table if not exists pipeline.schema_migrations (
    id int primary key, name text not null, checksum text not null,
    applied_at timestamptz not null default now(), duration_ms int not null default 0, adopted boolean not null default false)",
    )
    .await?;
    let applied = applied(c).await?;
    for a in &applied {
        let Some(f) = files.iter().find(|x| x.id == a.id) else {
            return Err(format!("Migration {:04}_{} was applied but its file is gone. Put it back; fix forward with a new file.", a.id, a.name).into());
        };
        if !f.matches(&a.checksum) {
            return Err(format!("Migration {} was edited after it was applied. Undo the edit and put the change in a new numbered file (npm run db:new -- <name>).", f.file).into());
        }
        if a.checksum != f.checksum {
            sqlx::query("update pipeline.schema_migrations set checksum = $1 where id = $2")
                .bind(&f.checksum)
                .bind(f.id)
                .execute(&mut *c)
                .await?;
        }
    }
    let mut done = Vec::new();
    for f in files {
        if applied.iter().any(|a| a.id == f.id) {
            continue;
        }
        let adopted = f.id == 1
            && sqlx::query_scalar::<_, Option<String>>(
                "select to_regclass('pipeline.workspaces')::text",
            )
            .fetch_one(&mut *c)
            .await?
            .is_some();
        let t0 = Instant::now();
        c.execute(crate::SEARCH_PATH).await?;
        let record = "insert into pipeline.schema_migrations (id, name, checksum, duration_ms, adopted) values ($1,$2,$3,$4,$5)";
        if f.no_tx {
            for st in statements(&f.sql) {
                sqlx::raw_sql(&st).execute(&mut *c).await?;
            }
            let ms = i32::try_from(t0.elapsed().as_millis()).unwrap_or(i32::MAX);
            sqlx::query(record)
                .bind(f.id)
                .bind(&f.name)
                .bind(&f.checksum)
                .bind(ms)
                .bind(adopted)
                .execute(&mut *c)
                .await?;
        } else {
            let mut tx = c.begin().await?;
            let res: Result<(), sqlx::Error> = async {
                sqlx::raw_sql(&f.sql).execute(&mut *tx).await?;
                let ms = i32::try_from(t0.elapsed().as_millis()).unwrap_or(i32::MAX);
                sqlx::query(record)
                    .bind(f.id)
                    .bind(&f.name)
                    .bind(&f.checksum)
                    .bind(ms)
                    .bind(adopted)
                    .execute(&mut *tx)
                    .await?;
                Ok(())
            }
            .await;
            match res {
                Ok(()) => tx.commit().await?,
                Err(e) => {
                    let _ = tx.rollback().await;
                    return Err(format!(
                        "Migration {} failed, nothing from it was kept: {e}",
                        f.file
                    )
                    .into());
                }
            }
        }
        let how = if adopted {
            "adopted (tables were already there)"
        } else {
            "applied"
        };
        log(&format!(
            "Migration {} {how} in {} ms",
            f.file,
            t0.elapsed().as_millis()
        ));
        done.push(f.file.clone());
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_do_not_change_the_checksum() {
        let a = "-- note one\ncreate table t (a int); -- why\n\nselect '--x';\n";
        let b = "-- reworded\n\ncreate table t (a int);\nselect '--x';\n";
        assert_eq!(code_only(a), code_only(b));
        assert_eq!(code_only(a), "create table t (a int);\nselect '--x';\n");
        assert_ne!(
            code_only(a),
            code_only("create table t (a bigint);\nselect '--x';\n")
        );
    }

    #[test]
    fn splits_like_node() {
        let sql = "-- migrate: no-transaction\n-- why\ncreate index concurrently a on t (x);\n\ncreate index concurrently b on t (y);  \n";
        assert_eq!(
            statements(sql),
            [
                "create index concurrently a on t (x)",
                "create index concurrently b on t (y)"
            ]
        );
        assert!(NO_TX.is_match(sql));
    }

    #[test]
    fn reads_the_real_files() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../migrations");
        let f = files(&dir).expect("files");
        // Every .sql file is read, none skipped for its name.
        let sql = std::fs::read_dir(&dir)
            .expect("migrations")
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "sql"))
            .count();
        assert_eq!(f.len(), sql);
        assert_eq!(f[0].id, 1);
        assert!(f.iter().all(|x| x.checksum.len() == 64));
    }
}
