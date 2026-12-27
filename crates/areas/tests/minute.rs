//! minute_tick: asks what's due, adds one job per area with work, on the side that owns the task; never a second
//! one while the first is waiting or running. graphile's job tables and `add_job` are stand-ins with its layout.
use gtm_db::testing::TempPg;

#[tokio::test]
async fn adds_one_job_per_due_area_on_its_owners_side() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::raw_sql(
        "create schema graphile_worker;
         create table graphile_worker._private_tasks (id serial primary key, identifier text not null unique);
         create table graphile_worker._private_jobs (id bigserial primary key, task_id int not null, payload json not null default '{}', key text unique);
         create function graphile_worker.add_job(identifier text, payload json = null, queue_name text = null, run_at timestamptz = null,
           max_attempts int = null, job_key text = null, priority int = null, flags text[] = null, job_key_mode text = 'replace')
           returns void language sql as $$
             insert into graphile_worker._private_tasks (identifier) values (identifier) on conflict do nothing;
             insert into graphile_worker._private_jobs (task_id, payload, key)
               select id, coalesce(payload, '{}'), job_key from graphile_worker._private_tasks t where t.identifier = add_job.identifier
             on conflict (key) do update set payload = excluded.payload $$;
         -- Something due in two areas: a live play, and a LinkedIn post whose time has come.
         insert into workspaces (id, name) values ('00000000-0000-4000-8000-000000000001', 'Fernway');
         insert into plays (workspace_id, name, status, next_run_at) values ('00000000-0000-4000-8000-000000000001', 'Hiring', 'live', now() - interval '1 minute');
         insert into company_state (company_id, key, doc) values ('00000000-0000-4000-8000-000000000001', 'gtm',
           '{\"social\":{\"posts\":[{\"state\":\"scheduled\",\"slot\":\"2026-01-01T09:00:00Z\"},{\"state\":\"scheduled\",\"slot\":\"tomorrow\"}]}}');",
    )
    .execute(&db)
    .await
    .expect("seed");
    // Plays still run on Node; LinkedIn posting has moved to Rust.
    gtm_db::tasks::sync(
        &db,
        "task,owner,notes\ntick_plays,node,\nsocial_publish,rust,\n",
    )
    .await
    .expect("owners");

    let due = gtm_areas::platform::whats_due(&db).await.expect("due");
    assert_eq!(
        (due.plays, due.posts, due.replies, due.reminders),
        (true, true, false, false)
    );
    assert_eq!(
        gtm_areas::platform::minute_tick(&db).await.expect("tick"),
        ["tick_plays", "social_publish"]
    );
    let node: Vec<String> = sqlx::query_scalar("select key from graphile_worker._private_jobs")
        .fetch_all(&db)
        .await
        .expect("node jobs");
    let rust: Vec<String> = sqlx::query_scalar("select task from pipeline.job_queue")
        .fetch_all(&db)
        .await
        .expect("rust jobs");
    assert_eq!(node, ["minute:tick_plays"]);
    assert_eq!(rust, ["social_publish"]);
    // Next minute, both still waiting: nothing added twice.
    assert!(
        gtm_areas::platform::minute_tick(&db)
            .await
            .expect("tick")
            .is_empty()
    );
}
