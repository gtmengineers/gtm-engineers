//! The spending guard's accounts: what is held, settled, taken into an operation and kept on a refund.
use gtm_engine::{
    executor::Engine,
    ledger::{self, Credits, Reserve},
    spend,
};
use gtm_providers::spend::{Ask, Held, WRITING, hold};
use serde_json::json;
use sqlx::PgPool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct World {
    _pg: gtm_db::testing::TempPg,
    db: PgPool,
    co: String,
}
async fn world() -> Option<World> {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("SKIP: TempPg unavailable");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let _ = Engine::mock(db.clone());
    let co = sqlx::query_scalar("insert into workspaces (name) values ('F') returning id::text")
        .fetch_one(&db)
        .await
        .expect("workspace");
    Some(World { _pg: pg, db, co })
}
impl World {
    async fn job(&self, max: f64, limit: f64) -> String {
        let plan: String = sqlx::query_scalar("insert into goal_plans (company_id, goal, title, state, limit_usd, round) values ($1::uuid, 'g', 'Autumn push', 'running', $2, 1) returning id::text")
            .bind(&self.co).bind(limit).fetch_one(&self.db).await.expect("plan");
        sqlx::query_scalar("insert into jobs (company_id, kind, state, input, plan_id, plan_round, plan_step, plan_attempt) values ($1::uuid, 'test.job', 'running', $2, $3::uuid, 1, 0, 0) returning id::text")
            .bind(&self.co).bind(json!({ "maxUsd": max })).bind(&plan).fetch_one(&self.db).await.expect("job")
    }
    fn ask(&self, usd: f64) -> Ask {
        Ask {
            company: self.co.clone(),
            what: "test".into(),
            ceiling_usd: usd,
            own_key: false,
            spend_as: None,
            parent: gtm_providers::spend::parent_for(&self.co),
            can_shrink: false,
        }
    }
    async fn reserve(&self, credits: f64) -> String {
        ledger::reserve(
            &self.db,
            Reserve {
                company: &self.co,
                user: "u",
                agent: "pr",
                action_key: "pr.angle_scan",
                units: 1.,
                reference: "x",
                credits: Some(credits),
                why: "",
            },
            Credits::default(),
        )
        .await
        .expect("reserve")
        .id
        .to_string()
    }
    async fn settle(&self, h: &str, usd: f64) {
        ledger::settle(&self.db, h, usd, None, None, None, Credits::default())
            .await
            .expect("settle");
    }
    async fn counted(&self) -> f64 {
        sqlx::query_scalar("select coalesce(sum(case when usd_cost > 0 then usd_cost else credits * 0.01 end), 0)::float8 from ledger where company_id = $1::uuid and status in ('reserved', 'settled')")
            .bind(&self.co).fetch_one(&self.db).await.expect("sum")
    }
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}
async fn held(a: Ask) -> Held {
    hold(a).await.expect("allowed").expect("a guard")
}

#[tokio::test(flavor = "multi_thread")]
async fn an_operation_and_its_requests_count_once() {
    let Some(w) = world().await else { return };
    let job = w.job(0.10, 5.).await;
    ledger::for_job(&job, async {
        let op = w.reserve(10.).await;
        assert!(near(w.counted().await, 0.10));
        // Its request uses what the operation reserved: nothing more is held.
        let a = held(w.ask(0.06)).await;
        assert!(near(w.counted().await, 0.10), "{}", w.counted().await);
        a.settle(0.02, None).await;
        // $0.04 of the operation's hold and $0.02 spent: $0.04 is left of its $0.10, so $0.09 doesn't fit.
        assert!(hold(w.ask(0.09)).await.is_err());
        // Settled below what its requests cost: their cost stands, once.
        w.settle(&op, 0.001).await;
        assert!(near(w.counted().await, 0.02), "{}", w.counted().await);
        // Refunded even then: what was billed stays.
        ledger::refund(&w.db, &op).await.expect("refund");
        assert!(near(w.counted().await, 0.02), "{}", w.counted().await);
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn never_sent_gives_back_and_unknown_keeps() {
    let Some(w) = world().await else { return };
    held(w.ask(0.05)).await.release().await;
    assert!(near(w.counted().await, 0.));
    drop(held(w.ask(0.05)).await);
    assert!(near(w.counted().await, 0.05));
}

/// The person's own metered AI counts against the plan's month, not against the card's maximum.
#[tokio::test(flavor = "multi_thread")]
async fn writing_counts_for_the_plan_not_the_card() {
    let Some(w) = world().await else { return };
    let job = w.job(0.05, 0.40).await;
    ledger::for_job(&job, async {
        let mut a = w.ask(0.20);
        a.spend_as = Some(("writing".into(), WRITING.into()));
        a.parent = None;
        held(a.clone()).await.settle(0.20, None).await;
        // The card's $0.05 is still whole.
        held(w.ask(0.05)).await.settle(0.05, None).await;
        assert!(hold(w.ask(0.01)).await.is_err(), "past the card");
        // $0.25 of $0.40 is spent: another $0.20 of writing is past the month.
        let e = hold(a).await.err().expect("past the plan's limit");
        assert!(e.contains("monthly limit"), "{e}");
    })
    .await;
}

/// Requests made side by side for one job never hold more than it may spend; the later one waits for the first.
#[tokio::test(flavor = "multi_thread")]
async fn side_by_side_requests_share_what_is_left() {
    let Some(w) = world().await else { return };
    let job = w.job(0.10, 5.).await;
    let one = || {
        let mut a = w.ask(0.08);
        a.can_shrink = true;
        ledger::for_job(&job, async move {
            let h = held(a).await;
            tokio::time::sleep(Duration::from_millis(400)).await;
            h.settle(0.01, None).await;
        })
    };
    tokio::join!(one(), one(), one());
    assert!(near(w.counted().await, 0.03), "{}", w.counted().await);
}

/// Work put on the queue spends for the job that queued it.
#[tokio::test(flavor = "multi_thread")]
async fn queued_work_keeps_its_job() {
    let Some(w) = world().await else { return };
    let job = w.job(0.10, 5.).await;
    type Seen = Option<(Option<String>, serde_json::Value)>;
    let seen: Arc<Mutex<Seen>> = Arc::default();
    let s = seen.clone();
    let mut tasks = gtm_jobs::Tasks::default();
    tasks.add(
        "spend_probe",
        Duration::from_secs(20),
        move |j: gtm_jobs::Job| {
            let s = s.clone();
            async move {
                *s.lock().expect("seen") =
                    Some((ledger::current_job().map(|j| j.to_string()), j.payload));
                Ok(())
            }
        },
    );
    ledger::for_job(
        &job,
        gtm_jobs::add(
            &w.db,
            gtm_jobs::NewJob::new("spend_probe", json!({ "a": 1 })),
        ),
    )
    .await
    .expect("queued");
    // A schedule's next run is its own work: it doesn't spend for the job that set it up.
    ledger::for_job(
        &job,
        gtm_jobs::add(
            &w.db,
            gtm_jobs::NewJob::new("spend_later", json!({ "b": 1 }))
                .run_at(chrono::Utc::now() + chrono::Duration::days(1)),
        ),
    )
    .await
    .expect("queued");
    let later: serde_json::Value =
        sqlx::query_scalar("select payload from job_queue where task = 'spend_later'")
            .fetch_one(&w.db)
            .await
            .expect("later");
    assert_eq!(later, json!({ "b": 1 }));
    let r = gtm_jobs::Runner::new(w.db.clone(), tasks, 1, "probe");
    let stop = r.stopper();
    let h = tokio::spawn(async move { r.run().await });
    for _ in 0..200 {
        if seen.lock().expect("seen").is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    stop();
    let _ = h.await;
    let got = seen.lock().expect("seen").clone().expect("it ran");
    assert_eq!(
        got,
        (Some(job), json!({ "a": 1 })),
        "its own payload, unchanged"
    );
}

/// "May this owner spend $N now?"
#[tokio::test(flavor = "multi_thread")]
async fn may_spend_answers_for_the_job_in_scope() {
    let Some(w) = world().await else { return };
    let co = uuid::Uuid::parse_str(&w.co).expect("id");
    assert!(spend::may_spend(&w.db, co, 100.).await.is_ok(), "no plan");
    let job = w.job(0.10, 5.).await;
    ledger::for_job(&job, async {
        assert!(spend::may_spend(&w.db, co, 0.10).await.is_ok());
        assert!(spend::may_spend(&w.db, co, 0.11).await.is_err());
    })
    .await;
}
