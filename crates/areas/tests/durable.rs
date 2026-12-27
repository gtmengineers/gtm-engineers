//! Durable jobs (Node `pipeline/jobs/durable.check.ts`): a job is saved first and read back by its owner only; its
//! progress is saved as it goes; one nobody has beaten for 3 minutes is carried on once with the progress it had;
//! after 6 hours it says it stopped; a plain error is shown, a code error isn't.
use gtm_areas::durable::{self, Ctx, Runner};
use gtm_db::testing::TempPg;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

fn runner(f: fn(Ctx) -> Result<Option<Value>, String>) -> Runner {
    Arc::new(move |c: Ctx| Box::pin(async move { f(c) }))
}

async fn until_done(db: &sqlx::PgPool, kind: &str, id: &str, owner: &str) -> durable::JobRow {
    for _ in 0..200 {
        let r = durable::get(db, kind, id, owner).await.expect("job");
        if r.state != "running" {
            return r;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("job {id} never finished");
}

#[tokio::test]
async fn saved_run_resumed_and_stopped() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");

    // Saved and run here: progress saved as it goes, the result merged in, only its owner reads it.
    let save_then_done: Runner = Arc::new(|c: Ctx| {
        Box::pin(async move {
            c.save(json!({ "step": "half" })).await;
            assert_eq!(c.progress()["step"], "half");
            Ok(Some(
                json!({ "result": c.input["n"].as_i64().unwrap_or(0) * 2 }),
            ))
        })
    });
    let id = durable::start(
        &db,
        "test_kind",
        "co1",
        json!({ "n": 21 }),
        json!({}),
        None,
        save_then_done,
    )
    .await
    .expect("start");
    let r = until_done(&db, "test_kind", &id, "co1").await;
    assert_eq!(r.state, "done");
    assert_eq!(r.progress, json!({ "step": "half", "result": 42 }));
    assert!(
        durable::get(&db, "test_kind", &id, "co2").await.is_none(),
        "another company"
    );
    assert!(
        durable::get(&db, "other_kind", &id, "co1").await.is_none(),
        "another kind"
    );
    assert!(
        durable::get(&db, "test_kind", "x", "co1").await.is_none(),
        "a bad id"
    );

    // Plain words are shown; a code error is not.
    let id = durable::start(
        &db,
        "test_kind",
        "co1",
        json!({}),
        json!({}),
        None,
        runner(|_| Err("Your AI didn't answer".into())),
    )
    .await
    .expect("start");
    let r = until_done(&db, "test_kind", &id, "co1").await;
    assert_eq!(
        (r.state.as_str(), r.error.as_deref()),
        ("failed", Some("Your AI didn't answer"))
    );
    let id = durable::start(
        &db,
        "test_kind",
        "co1",
        json!({}),
        json!({}),
        None,
        runner(|_| Err("\0index out of range".into())),
    )
    .await
    .expect("start");
    let r = until_done(&db, "test_kind", &id, "co1").await;
    assert_eq!(
        r.error.as_deref(),
        Some("Something went wrong. Start it again.")
    );

    // A process stopped mid-way: the row is running and nobody beats it. The worker carries it on once, resumed, with
    // the progress it had.
    sqlx::query("insert into durable_jobs (id, kind, owner, input, progress, beat) values ('stale-01', 'resume_kind', 'co1', '{\"n\": 5}', '{\"made\": 2}', now() - interval '4 minutes')")
        .execute(&db)
        .await
        .expect("seed");
    // Fresh (beaten a minute ago): left alone.
    sqlx::query("insert into durable_jobs (id, kind, owner, beat) values ('fresh-01', 'resume_kind', 'co1', now() - interval '1 minute')")
        .execute(&db)
        .await
        .expect("seed");
    // The app was closed for a night, and for three days: both carry on.
    for (id, ago) in [("night-01", "9 hours"), ("days-001", "3 days")] {
        sqlx::query("insert into durable_jobs (id, kind, owner, input, progress, beat, started_at) values ($1, 'resume_kind', 'co1', '{\"n\": 5}', '{\"made\": 2}', now() - $2::text::interval, now() - $2::text::interval)")
            .bind(id)
            .bind(ago)
            .execute(&db)
            .await
            .expect("seed");
    }
    // Stopped ten times in a row right after it started: the job itself is at fault, so it says so.
    sqlx::query("insert into durable_jobs (id, kind, owner, beat, runs) values ('again-001', 'resume_kind', 'co1', now() - interval '4 minutes', 10)")
        .execute(&db)
        .await
        .expect("seed");
    // Not carried on for over 30 days: says it stopped.
    sqlx::query("insert into durable_jobs (id, kind, owner, beat, started_at) values ('old-001', 'resume_kind', 'co1', now() - interval '31 days', now() - interval '31 days')")
        .execute(&db)
        .await
        .expect("seed");
    durable::define(
        "resume_kind",
        runner(|c| {
            assert!(c.resumed);
            Ok(Some(
                json!({ "made": c.progress()["made"].as_i64().unwrap_or(0) + c.input["n"].as_i64().unwrap_or(0) }),
            ))
        }),
    );
    assert_eq!(durable::resume(&db).await.expect("resume"), 3);
    for id in ["night-01", "days-001"] {
        let r = until_done(&db, "resume_kind", id, "co1").await;
        assert_eq!(
            (r.state.as_str(), r.progress["made"].as_i64()),
            ("done", Some(7)),
            "{id}"
        );
    }
    let again = durable::get(&db, "resume_kind", "again-001", "co1")
        .await
        .expect("again");
    assert_eq!(
        (again.state.as_str(), again.error.as_deref()),
        ("failed", Some(durable::STOPPED))
    );
    let r = until_done(&db, "resume_kind", "stale-01", "co1").await;
    assert_eq!(
        (r.state.as_str(), r.progress["made"].as_i64(), r.runs),
        ("done", Some(7), 2)
    );
    let old = durable::get(&db, "resume_kind", "old-001", "co1")
        .await
        .expect("old");
    assert_eq!(
        (old.state.as_str(), old.error.as_deref()),
        ("failed", Some(durable::STOPPED))
    );
    assert_eq!(
        durable::get(&db, "resume_kind", "fresh-01", "co1")
            .await
            .expect("fresh")
            .state,
        "running"
    );
    assert_eq!(
        durable::resume(&db).await.expect("again"),
        0,
        "claimed once"
    );

    // Finished jobs go after 7 days.
    sqlx::query(
        "update durable_jobs set done_at = now() - interval '8 days' where id = 'stale-01'",
    )
    .execute(&db)
    .await
    .expect("age");
    assert_eq!(durable::sweep(&db).await.expect("sweep"), 1);
}

/// A form fill whose process was replaced before it reached the CRM: the worker sends it on; a fill no longer queued
/// is left alone (safe to run again). No email in the fill: nothing to send, marked off.
#[tokio::test]
async fn lp_form_crm_carried_on() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    for (id, state) in [("lf_a", "queued"), ("lf_b", "sent")] {
        sqlx::query("insert into abm_lp_forms (id, company_id, page_id, data, hubspot) values ($1, 'co1', 'p1', '{\"company\":\"Acme\"}', $2)")
            .bind(id)
            .bind(state)
            .execute(&db)
            .await
            .expect("form");
        sqlx::query("insert into durable_jobs (id, kind, owner, input, progress, beat) values ($1, 'lp_form_crm', 'co1', $2, '{}'::jsonb, now() - interval '10 minutes')")
            .bind(format!("job_{id}"))
            .bind(json!({ "formId": id, "pageName": "Demo" }))
            .execute(&db)
            .await
            .expect("job");
    }
    durable::define(
        "lp_form_crm",
        gtm_areas::abm_lp::serve::form_crm_runner(gtm_areas::abm_lp::Lp::from_env(db.clone())),
    );
    assert_eq!(durable::resume(&db).await.expect("resume"), 2);
    for id in ["job_lf_a", "job_lf_b"] {
        assert_eq!(
            until_done(&db, "lp_form_crm", id, "co1").await.state,
            "done"
        );
    }
    let states: Vec<String> = sqlx::query_scalar("select hubspot from abm_lp_forms order by id")
        .fetch_all(&db)
        .await
        .expect("states");
    assert_eq!(states, ["off", "sent"]);
}
