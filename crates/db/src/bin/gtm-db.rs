//! `gtm-db migrate|status|snapshot`: DATABASE_URL, MIGRATIONS_DIR (default ./migrations).
use std::path::PathBuf;

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("gtm-db: {e}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), gtm_db::migrate::Error> {
    let cmd = std::env::args().nth(1).unwrap_or_default();
    let url = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL is not set")?;
    let dir =
        PathBuf::from(std::env::var("MIGRATIONS_DIR").unwrap_or_else(|_| "migrations".into()));
    let pool = gtm_db::connect(&url, 2).await?;
    match cmd.as_str() {
        "migrate" => {
            let done = gtm_db::migrate::migrate(&pool, &dir, |l| println!("{l}")).await?;
            println!("{} applied", done.len());
        }
        "status" => {
            let s = gtm_db::migrate::status(&pool, &dir).await?;
            println!(
                "applied {} pending {} edited {} missing {}",
                s.applied.len(),
                s.pending.len(),
                s.edited.len(),
                s.missing.len()
            );
        }
        "snapshot" => print!("{}", gtm_db::snapshot::snapshot(&pool).await?),
        "tasks" => {
            // contracts/tasks.csv → pipeline.task_owner: who runs each background task.
            let path = std::env::args()
                .nth(2)
                .unwrap_or_else(|| "contracts/tasks.csv".into());
            let n = gtm_db::tasks::sync(&pool, &std::fs::read_to_string(path)?).await?;
            println!("{n} tasks");
        }
        _ => return Err("usage: gtm-db migrate|status|snapshot|tasks [csv]".into()),
    }
    Ok(())
}
