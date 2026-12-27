//!: a job Node adds for a task Rust owns lands in Rust's queue (and not graphile's); other tasks stay with
//! Node; moving a task is a tasks.csv edit. graphile's two tables are mimicked with its real column layout (v0.18).
use gtm_db::testing::TempPg;

#[tokio::test]
async fn node_jobs_for_rust_tasks_move_over() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::raw_sql(
        "create schema graphile_worker;
         create table graphile_worker._private_tasks (id serial primary key, identifier text not null unique);
         create table graphile_worker._private_jobs (id bigserial primary key, job_queue_id int, task_id int not null,
           payload json not null default '{}', priority smallint not null default 0, run_at timestamptz not null default now(),
           attempts smallint not null default 0, max_attempts smallint not null default 25, last_error text,
           created_at timestamptz not null default now(), updated_at timestamptz not null default now(), key text unique,
           locked_at timestamptz, locked_by text, revision int not null default 0, flags jsonb, is_available boolean not null default true);
         insert into graphile_worker._private_tasks (identifier) values ('minute_tick'), ('run_cell');",
    )
    .execute(&db)
    .await
    .expect("graphile tables");
    let installed: bool = sqlx::query_scalar("select pipeline.install_handover()")
        .fetch_one(&db)
        .await
        .expect("install");
    assert!(installed);
    let add = |task: &'static str, payload: &'static str, key: Option<&'static str>| {
        let db = db.clone();
        async move {
            sqlx::query("insert into graphile_worker._private_jobs (task_id, payload, key) select id, $2::json, $3 from graphile_worker._private_tasks where identifier = $1")
                .bind(task).bind(payload).bind(key).execute(&db).await.expect("node adds a job");
        }
    };
    let count = |sql: &'static str| {
        let db = db.clone();
        async move {
            sqlx::query_scalar::<_, i64>(sql)
                .fetch_one(&db)
                .await
                .expect("count")
        }
    };

    // Everything on Node: jobs stay in graphile.
    gtm_db::tasks::sync(&db, "task,owner,notes\nminute_tick,node,\nrun_cell,node,\n")
        .await
        .expect("sync");
    add(
        "minute_tick",
        r#"{"_cron":{"ts":"2026-12-18T05:00:00.000Z"}}"#,
        None,
    )
    .await;
    assert_eq!(
        count("select count(*) from graphile_worker._private_jobs").await,
        1
    );
    assert_eq!(count("select count(*) from pipeline.job_queue").await, 0);

    // minute_tick moves to Rust with a CSV edit: Node's next cron job goes to Rust's queue, keyed like Rust's cron.
    gtm_db::tasks::sync(&db, "task,owner,notes\nminute_tick,rust,\nrun_cell,node,\n")
        .await
        .expect("sync");
    add(
        "minute_tick",
        r#"{"_cron":{"ts":"2026-12-18T05:01:00.000Z"}}"#,
        None,
    )
    .await;
    add(
        "minute_tick",
        r#"{"_cron":{"ts":"2026-12-18T05:02:00.000Z"}}"#,
        None,
    )
    .await;
    add("run_cell", r#"{"runId":"r"}"#, Some("cell:r:1:c")).await;
    assert_eq!(
        count("select count(*) from graphile_worker._private_jobs").await,
        2,
        "the old minute_tick + run_cell stay with Node"
    );
    assert_eq!(count("select count(*) from pipeline.job_queue where task = 'minute_tick' and key = 'cron:minute_tick'").await, 1, "two cron adds, one waiting job");
    let ts: String = sqlx::query_scalar("select payload->'_cron'->>'ts' from pipeline.job_queue")
        .fetch_one(&db)
        .await
        .expect("ts");
    assert_eq!(ts, "2026-12-18T05:02:00.000Z", "the newer one replaced it");
}

/// Jobs Rust adds go where their owner runs them: a task Node still owns goes through graphile's `add_job`, any
/// other to `pipeline.job_queue`, in one call.
#[tokio::test]
async fn rust_enqueues_follow_the_owner() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    // graphile's add_job, cut down to what Rust passes (its real signature, v0.18).
    sqlx::raw_sql(
        "create schema graphile_worker;
         create table graphile_worker.added (task text, payload json, run_at timestamptz, max_attempts int, key text, priority int);
         create function graphile_worker.add_job(identifier text, payload json default null, queue_name text default null,
           run_at timestamptz default null, max_attempts int default null, job_key text default null,
           priority int default null, flags text[] default null, job_key_mode text default 'replace')
           returns void language sql as $$ insert into graphile_worker.added values (identifier, payload, run_at, max_attempts, job_key, priority) $$;",
    )
    .execute(&db)
    .await
    .expect("graphile add_job");
    gtm_db::tasks::sync(&db, "task,owner,notes\nrun_cell,node,\nwh_sync,rust,\n")
        .await
        .expect("owners");
    let job = |task: &str, key: &str| {
        gtm_jobs::NewJob::new(task, serde_json::json!({ "k": key }))
            .key(key.to_owned())
            .max_attempts(5)
    };
    gtm_jobs::route::enqueue_many(
        &db,
        vec![
            job("run_cell", "cell:1"),
            job("run_cell", "cell:2"),
            job("wh_sync", "wh:1"),
            job("new_task", "n:1"),
        ],
    )
    .await
    .expect("enqueue");
    let node: Vec<(String, String, i32)> =
        sqlx::query_as("select task, key, max_attempts from graphile_worker.added order by key")
            .fetch_all(&db)
            .await
            .expect("node");
    assert_eq!(
        node,
        vec![
            ("run_cell".into(), "cell:1".into(), 5),
            ("run_cell".into(), "cell:2".into(), 5)
        ]
    );
    let rust: Vec<String> = sqlx::query_scalar("select task from pipeline.job_queue order by task")
        .fetch_all(&db)
        .await
        .expect("rust");
    assert_eq!(
        rust,
        vec!["new_task", "wh_sync"],
        "Rust's own and unlisted tasks stay in Rust's queue"
    );
}
