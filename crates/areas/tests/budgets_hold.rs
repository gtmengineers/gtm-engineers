//! Monthly budgets a person sets (Settings › Spend): checked before money is spent, on the ledger row that
//! pays, and counted the way the Spend screen counts them.
use gtm_areas::b::{budgets as B, jobs::paying_from};
use gtm_engine::{
    executor::Engine,
    ledger::{self, Credits, Reserve, for_job},
    runs,
    tables::{self, ColumnSpec},
};
use gtm_providers::spend::{Ask, hold};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::time::Duration;

const SAM: &str = "sam@fernway.io";
const ALEX: &str = "alex@fernway.io";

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
    let db = gtm_db::connect(&pg.url, 12).await.expect("connect");
    let _ = Engine::mock(db.clone());
    let co = sqlx::query_scalar("insert into workspaces (name) values ('F') returning id::text")
        .fetch_one(&db)
        .await
        .expect("workspace");
    Some(World { _pg: pg, db, co })
}
impl World {
    /// A budget as the Spend screen saves it.
    async fn budget(&self, b: Value) -> String {
        B::ensure_catch_all(&self.db, &self.co).await.expect("ca");
        let r = B::save_budget(&self.db, &self.co, &b).await.expect("save");
        r["id"].as_str().expect("id").to_owned()
    }
    async fn everything_else(&self, limit: Option<f64>) -> String {
        let id = B::ensure_catch_all(&self.db, &self.co).await.expect("ca");
        self.budget(json!({ "id": id, "limitUsd": limit })).await
    }
    /// An operation's hold of `usd` for `user` in `agent`; its ledger id.
    async fn spend(&self, user: &str, agent: &str, usd: f64) -> Result<String, String> {
        let o = Reserve {
            company: &self.co,
            user,
            agent,
            action_key: "search.keyword_research",
            units: 1.,
            reference: "x",
            credits: Some(usd * 100.),
            why: "",
        };
        ledger::reserve(&self.db, o, Credits::default())
            .await
            .map(|r| {
                // Each spend here is its own operation: later requests of this task aren't part of it.
                gtm_providers::spend::closed(&r.id.to_string());
                r.id.to_string()
            })
            .map_err(|e| e.to_string())
    }
    /// One paid request on its own, as a provider client makes it: held, then settled at its price.
    async fn request(&self, agent: &str, usd: f64) -> Result<String, String> {
        let h = hold(self.ask(agent, usd)).await?.expect("a guard");
        let id = h.id.clone();
        h.settle(usd, None).await;
        Ok(id)
    }
    fn ask(&self, agent: &str, usd: f64) -> Ask {
        Ask {
            company: self.co.clone(),
            what: "test".into(),
            ceiling_usd: usd,
            own_key: false,
            spend_as: Some((agent.into(), "data.call".into())),
            parent: gtm_providers::spend::parent_for(&self.co),
            can_shrink: false,
        }
    }
    async fn paid_by(&self, ledger: &str) -> Option<String> {
        sqlx::query_scalar("select budget_id from ledger where id = $1::uuid")
            .bind(ledger)
            .fetch_one(&self.db)
            .await
            .expect("row")
    }
    async fn view(&self, id: &str) -> B::View {
        B::list_budgets(&self.db, &self.co)
            .await
            .expect("list")
            .into_iter()
            .find(|v| v.b.id == id)
            .expect("budget")
    }
    async fn job(&self, kind: &str, input: Value, schedule: Option<&str>) -> String {
        sqlx::query_scalar("insert into jobs (company_id, kind, state, input, schedule_id) values ($1::uuid, $2, 'running', $3, $4) returning id::text")
            .bind(&self.co).bind(kind).bind(input).bind(schedule)
            .fetch_one(&self.db).await.expect("job")
    }
}
fn refused(r: Result<String, String>, name: &str) -> String {
    let e = r.expect_err("refused");
    assert!(e.contains(name), "names the budget: {e}");
    e
}

#[tokio::test(flavor = "multi_thread")]
async fn named_budget_stops_at_its_limit() {
    let Some(w) = world().await else { return };
    let b = w
        .budget(
            json!({ "name": "Q1 launch", "limitUsd": 1, "everyone": true, "areas": ["search"] }),
        )
        .await;
    let first = w.spend(SAM, "search", 0.6).await.expect("fits");
    assert_eq!(w.paid_by(&first).await.as_deref(), Some(b.as_str()));
    let e = refused(w.spend(SAM, "search", 0.6).await, "Q1 launch");
    assert!(e.contains(" is used up for "), "{e}");
    // What still fits goes through, and work in another area pays from Everything else.
    w.spend(SAM, "search", 0.4).await.expect("exactly the rest");
    let other = w.spend(SAM, "pr", 5.).await.expect("another area");
    assert_ne!(w.paid_by(&other).await.as_deref(), Some(b.as_str()));
    // A paid request with no operation around it is stopped by the same budget.
    refused(w.request("search", 0.01).await, "Q1 launch");
}

#[tokio::test(flavor = "multi_thread")]
async fn paused_budget_pays_for_nothing() {
    let Some(w) = world().await else { return };
    let b = w
        .budget(json!({ "name": "Events", "everyone": true, "areas": ["search"] }))
        .await;
    w.spend(SAM, "search", 1.).await.expect("on");
    B::pause_budget(&w.db, &w.co, &b, true).await.expect("p");
    let e = refused(w.spend(SAM, "search", 0.1).await, "Events");
    assert!(e.contains("paused"), "{e}");
    refused(w.request("search", 0.1).await, "Events");
    // Paying from another budget carries on; so does turning it on again.
    let other = w.everything_else(None).await;
    B::set_pay_from(&w.db, &w.co, SAM, "search", &other)
        .await
        .expect("pick");
    let id = w.spend(SAM, "search", 0.1).await.expect("picked another");
    assert_eq!(w.paid_by(&id).await, Some(other));
    B::pause_budget(&w.db, &w.co, &b, false).await.expect("on");
    w.spend(ALEX, "search", 0.1).await.expect("on again");
}

#[tokio::test(flavor = "multi_thread")]
async fn schedule_pays_from_its_budget() {
    let Some(w) = world().await else { return };
    let b = w
        .budget(json!({ "name": "Scheduled", "limitUsd": 1, "people": [ALEX] }))
        .await;
    sqlx::query("insert into agent_schedules (company_id, id, agent, name, job, frequency, budget_id) values ($1::uuid, 's1', 'search', 'Weekly check', 'search.weekly', 'weekly', $2)")
        .bind(&w.co).bind(&b).execute(&w.db).await.expect("schedule");
    let job = w.job("search.weekly", json!({}), Some("s1")).await;
    // As the runner does it.
    let id = paying_from(
        Some(&b),
        "The schedule “Weekly check”",
        for_job(&job, w.request("search", 0.6)),
    )
    .await
    .expect("fits");
    assert_eq!(w.paid_by(&id).await.as_deref(), Some(b.as_str()));
    // Work that job started is the schedule's too (no scope around it, only the work graph).
    let child = w.job("search.brief", json!({}), None).await;
    sqlx::query("select job_link($1::uuid, $2::uuid, 'handed')")
        .bind(&job)
        .bind(&child)
        .execute(&w.db)
        .await
        .expect("link");
    let e = refused(for_job(&child, w.request("search", 0.6)).await, "Scheduled");
    assert!(e.contains("Weekly check"), "says what pays from it: {e}");
    // Try again on Work starts a new job with no schedule of its own: still the schedule's budget.
    let again = w
        .job(
            "search.weekly",
            json!({ "retryOf": job, "userId": SAM }),
            None,
        )
        .await;
    refused(for_job(&again, w.request("search", 0.6)).await, "Scheduled");
}

#[tokio::test(flavor = "multi_thread")]
async fn trigger_pays_from_its_budget() {
    let Some(w) = world().await else { return };
    let b = w
        .budget(json!({ "name": "Triggers", "limitUsd": 1, "people": [ALEX] }))
        .await;
    let input = json!({ "payFrom": b, "startedBy": "A page changes: pricing" });
    let job = w.job("chief.ask", input, None).await;
    let id = for_job(&job, w.request("search", 0.6)).await.expect("fits");
    assert_eq!(w.paid_by(&id).await.as_deref(), Some(b.as_str()));
    assert!(!gtm_engine::budgets::stopped(&job));
    refused(for_job(&job, w.request("search", 0.6)).await, "Triggers");
    // Its answer is told, so the chat offers the ways on.
    assert!(gtm_engine::budgets::stopped(&job));
    // The look a person asks for now is paid from the trigger's budget as well.
    let r = paying_from(Some(&b), "The trigger “Page”", w.request("search", 0.6)).await;
    refused(r, "Triggers");
}

#[tokio::test(flavor = "multi_thread")]
async fn everything_else_has_a_limit_too() {
    let Some(w) = world().await else { return };
    // Spent before budgets existed: it counts for Everything else, as the screen says.
    let old = w.spend(SAM, "pr", 0.7).await.expect("no budgets yet");
    assert_eq!(w.paid_by(&old).await, None);
    let ca = w.everything_else(Some(1.)).await;
    refused(w.spend(SAM, "pr", 0.5).await, "Everything else");
    let id = w.spend(SAM, "pr", 0.3).await.expect("the rest");
    assert_eq!(w.paid_by(&id).await, Some(ca));
}

#[tokio::test(flavor = "multi_thread")]
async fn more_from_an_admin_carries_on() {
    let Some(w) = world().await else { return };
    let b = w
        .budget(json!({ "name": "Creatives", "limitUsd": 1, "everyone": true }))
        .await;
    w.spend(SAM, "creatives", 1.).await.expect("all of it");
    refused(w.spend(SAM, "creatives", 0.5).await, "Creatives");
    let more = |how: &'static str| {
        let (w, b) = (&w, &b);
        async move {
            let (r, _) = B::ask_for_more(&w.db, &w.co, SAM, "Sam", b, 0.5, "", "http://x")
                .await
                .expect("ask");
            let id = r["id"].as_str().expect("id").to_owned();
            B::decide(&w.db, &w.co, ALEX, &id, how, "", "http://x")
                .await
                .expect("decide");
            // Request ids are made from the clock.
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    more("decline").await;
    refused(w.spend(SAM, "creatives", 0.5).await, "Creatives");
    more("give").await;
    w.spend(SAM, "creatives", 0.5).await.expect("given once");
    refused(w.spend(SAM, "creatives", 0.5).await, "Creatives");
    more("raise").await;
    w.spend(SAM, "creatives", 0.5).await.expect("raised");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_persons_budget_is_theirs() {
    let Some(w) = world().await else { return };
    let sams = w
        .budget(json!({ "name": "Sam", "limitUsd": 1, "people": [SAM] }))
        .await;
    let user: String = sqlx::query_scalar("insert into members (workspace_id, email, user_id, role) values ($1::uuid, $2, gen_random_uuid(), 'member') returning user_id::text")
        .bind(&w.co).bind(SAM).fetch_one(&w.db).await.expect("member");
    // By their account id, as every screen charges.
    let id = w.spend(&user, "abm", 0.8).await.expect("fits");
    assert_eq!(w.paid_by(&id).await, Some(sams.clone()));
    refused(w.spend(&user, "abm", 0.8).await, "Sam");
    // Their job's requests carry no person of their own: the job says whose they are.
    let job = w.job("search.brief", json!({ "userId": user }), None).await;
    refused(for_job(&job, w.request("search", 0.8)).await, "Sam");
    // No one else is held to it.
    let id = w.spend(ALEX, "abm", 5.).await.expect("alex");
    assert_ne!(w.paid_by(&id).await, Some(sams));
}

#[tokio::test(flavor = "multi_thread")]
async fn at_the_same_moment_only_what_fits() {
    let Some(w) = world().await else { return };
    let b = w
        .budget(json!({ "name": "Tight", "limitUsd": 1, "everyone": true }))
        .await;
    let mut jobs = vec![];
    for _ in 0..6 {
        jobs.push(w.job("search.brief", json!({}), None).await);
    }
    let reserves = futures::future::join_all((0..6).map(|_| w.spend(SAM, "search", 0.4)));
    let holds =
        futures::future::join_all(jobs.iter().map(|j| for_job(j, w.request("search", 0.4))));
    let (a, h) = tokio::join!(reserves, holds);
    let ok = a.iter().chain(&h).filter(|r| r.is_ok()).count();
    assert_eq!(ok, 2, "room for two of $0.40 in $1: {a:?} {h:?}");
    assert!(w.view(&b).await.spent <= 1.0);
}

#[tokio::test(flavor = "multi_thread")]
async fn no_budget_and_no_limit_never_refuse() {
    let Some(w) = world().await else { return };
    w.spend(SAM, "search", 5000.).await.expect("no budgets");
    w.request("search", 5000.).await.expect("no budgets");
    let ca = w.everything_else(None).await;
    let b = w
        .budget(json!({ "name": "Open", "everyone": true, "areas": ["search"] }))
        .await;
    let id = w.spend(SAM, "search", 5000.).await.expect("no limit");
    assert_eq!(w.paid_by(&id).await, Some(b));
    let id = w.spend(SAM, "pr", 5000.).await.expect("no limit");
    assert_eq!(w.paid_by(&id).await, Some(ca));
}

/// What the Spend screen shows is what the guard counts: held, settled, taken into an operation, given back.
#[tokio::test(flavor = "multi_thread")]
async fn the_screen_and_the_guard_count_the_same() {
    let Some(w) = world().await else { return };
    let b = w
        .budget(json!({ "name": "Search", "limitUsd": 2, "everyone": true, "areas": ["search"] }))
        .await;
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let settle = |id: String, usd: f64| {
        let db = w.db.clone();
        async move {
            ledger::settle(&db, &id, usd, None, None, None, Credits::default())
                .await
                .expect("settle")
        }
    };
    let held = w.spend(SAM, "search", 0.5).await.expect("held");
    assert!(near(w.view(&b).await.spent, 0.5));
    settle(held, 0.2).await;
    assert!(near(w.view(&b).await.spent, 0.2));
    let back = w.spend(SAM, "search", 0.5).await.expect("held");
    ledger::refund(&w.db, &back).await.expect("refund");
    assert!(near(w.view(&b).await.spent, 0.2));
    // An operation and the request it makes count once, on the same budget.
    let op = w.spend(SAM, "search", 0.5).await.expect("operation");
    let mut ask = w.ask("data", 0.3);
    ask.parent = Some(op.clone());
    let child = hold(ask).await.expect("in it").expect("guard");
    assert_eq!(w.paid_by(&child.id).await, Some(b.clone()));
    assert!(near(w.view(&b).await.spent, 0.7));
    child.settle(0.1, None).await;
    settle(op, 0.).await;
    // Last month's isn't this month's.
    let old = w.spend(SAM, "search", 0.3).await.expect("old");
    sqlx::query("update ledger set at = $2 where id = $1::uuid")
        .bind(&old)
        .bind(B::ny_month_start(chrono::Utc::now()) - chrono::Duration::seconds(1))
        .execute(&w.db)
        .await
        .expect("age it");
    let left = w.view(&b).await.left.expect("a limit");
    assert!(left > 1. && left < 2., "{left}");
    refused(w.spend(SAM, "search", left + 0.01).await, "Search");
    w.spend(SAM, "search", left).await.expect("what it shows");
    assert_eq!(w.view(&b).await.pct, Some(100.));
}

/// The tightest wins: the plan's limit, the approved maximum and the budget all still apply.
#[tokio::test(flavor = "multi_thread")]
async fn the_tightest_limit_wins() {
    let Some(w) = world().await else { return };
    let b = w
        .budget(json!({ "name": "Growth", "limitUsd": 1, "everyone": true }))
        .await;
    let plan: String = sqlx::query_scalar("insert into goal_plans (company_id, goal, title, state, limit_usd, round) values ($1::uuid, 'g', 'Autumn push', 'running', 0.5, 1) returning id::text")
        .bind(&w.co).fetch_one(&w.db).await.expect("plan");
    let job = w.job("search.brief", json!({}), None).await;
    sqlx::query("update jobs set plan_id = $2::uuid, plan_round = 1, plan_step = 0, plan_attempt = 0 where id = $1::uuid")
        .bind(&job).bind(&plan).execute(&w.db).await.expect("owned");
    let r = for_job(&job, w.request("search", 0.6)).await;
    refused(r, "Autumn push");
    let card = w.job("search.brief", json!({ "maxUsd": 0.2 }), None).await;
    refused(for_job(&card, w.request("search", 0.3)).await, "card");
    sqlx::query("update goal_plans set limit_usd = 50 where id = $1::uuid")
        .bind(&plan)
        .execute(&w.db)
        .await
        .expect("raise");
    refused(for_job(&job, w.request("search", 1.2)).await, "Growth");
    let id = for_job(&job, w.request("search", 0.6)).await.expect("fits");
    assert_eq!(w.paid_by(&id).await, Some(b));
}

/// A table run started by a schedule or a key that names a budget: its cells, run later by the queue, pay from it.
#[tokio::test(flavor = "multi_thread")]
async fn table_cells_pay_from_the_runs_budget() {
    let Some(w) = world().await else { return };
    let b = w
        .budget(json!({ "name": "Tables", "limitUsd": 50, "people": [ALEX] }))
        .await;
    let t = tables::create_table(&w.db, &w.co, "T", "company")
        .await
        .expect("t")
        .to_string();
    let col = |key: &str, kind: &str, config: Value| ColumnSpec {
        key: key.into(),
        name: key.into(),
        kind: kind.into(),
        config,
        run_condition: None,
    };
    let c = json!({ "op": "hiring.signals", "input": { "domain": "{{domain}}" } });
    tables::add_column(&w.db, &t, &col("co", "enrichment", c))
        .await
        .expect("co");
    tables::add_rows(&w.db, &t, &[json!({ "domain": "acme.com" })], "test")
        .await
        .expect("rows");
    let run = paying_from(
        Some(&b),
        "The key",
        runs::create_run(&w.db, &t, &["co".into()], "ui", None, false),
    )
    .await
    .expect("run");
    let e = Engine::mock(w.db.clone());
    let runner = gtm_jobs::Runner::new(w.db.clone(), e.tasks(), 4, "budgets");
    let stop = runner.stopper();
    let h = tokio::spawn(async move { runner.run().await });
    for _ in 0..600 {
        let r = runs::get_run(&w.db, &run.run_id.to_string())
            .await
            .expect("run");
        if r["status"] == "done" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    stop();
    let _ = h.await;
    let paid: Vec<Option<String>> = sqlx::query_scalar("select budget_id from ledger")
        .fetch_all(&w.db)
        .await
        .expect("ledger");
    assert!(!paid.is_empty(), "the cell was charged");
    assert!(paid.iter().all(|p| p.as_ref() == Some(&b)), "{paid:?}");
}

/// Final review #1: an operation's hold doesn't outlive its budget: paused, or lowered below what is held, the next
/// request under it is refused; unchanged, it goes on.
#[tokio::test(flavor = "multi_thread")]
async fn a_hold_stops_with_its_budget() {
    let Some(w) = world().await else { return };
    let b = w
        .budget(json!({ "name": "Clips", "limitUsd": 1, "everyone": true, "areas": ["creatives"] }))
        .await;
    let hold = w.spend(ALEX, "creatives", 1.0).await.expect("held");
    let next = async || {
        gtm_engine::spend::hold_in(
            &w.db,
            &gtm_providers::spend::Ask {
                company: w.co.clone(),
                what: "test.clip".into(),
                ceiling_usd: 0.2,
                own_key: false,
                spend_as: None,
                parent: Some(hold.clone()),
                can_shrink: false,
            },
            false,
        )
        .await
        .map(|h| h.0.to_string())
        .map_err(|e| e.to_string())
    };
    next()
        .await
        .expect("held already: the full budget lets it go on");
    let set = async |set: &str| {
        sqlx::query(&format!("update spend_budgets set {set} where id = $1"))
            .bind(&b)
            .execute(&w.db)
            .await
            .expect("set");
    };
    set("paused = true").await;
    refused(next().await, "Clips");
    set("paused = false, limit_usd = 0.5").await;
    refused(next().await, "Clips");
    set("limit_usd = 1").await;
    next().await.expect("back as it was");
}

/// Work held last month and resumed now: what `parent` holds, bought under.
async fn resume(w: &World, parent: &str, usd: f64) -> Result<String, String> {
    let mut ask = w.ask("creatives", usd);
    ask.parent = Some(parent.into());
    gtm_engine::spend::hold_in(&w.db, &ask, false)
        .await
        .map(|h| h.0.to_string())
        .map_err(|e| e.to_string())
}
async fn set(w: &World, sql: &str, id: &str) {
    sqlx::query(sql).bind(id).execute(&w.db).await.expect("set");
}
/// Two minutes before this New York month began: already this month in UTC.
const LAST_MONTH: &str = "date_trunc('month', now(), 'America/New_York') - interval '2 minutes'";
async fn made_last_month(w: &World, id: &str) {
    let q = format!("update ledger set at = {LAST_MONTH} where id = $1::uuid");
    set(w, &q, id).await;
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} is not {b}");
}

#[tokio::test(flavor = "multi_thread")]
async fn work_resumed_in_a_new_month_counts_against_it() {
    let Some(w) = world().await else { return };
    let b = w
        .budget(json!({ "name": "Clips", "limitUsd": 2, "everyone": true, "areas": ["creatives"] }))
        .await;
    let old = w.spend(ALEX, "creatives", 0.5).await.expect("held");
    made_last_month(&w, &old).await;
    near(w.view(&b).await.spent, 0.5);
    refused(w.spend(ALEX, "creatives", 1.6).await, "Clips");
    w.spend(ALEX, "creatives", 1.).await.expect("room for it");

    // Full: this month's own spending has used it all, so the resumed purchase doesn't run.
    set(
        &w,
        "update spend_budgets set limit_usd = 1 where id = $1",
        &b,
    )
    .await;
    refused(resume(&w, &old, 0.2).await, "Clips");
    set(
        &w,
        "update spend_budgets set limit_usd = 2 where id = $1",
        &b,
    )
    .await;

    // Room left: it goes on under its hold (nothing asked twice), and what it cost is this month's, taken into it.
    let clip = resume(&w, &old, 0.2).await.expect("goes on");
    near(w.view(&b).await.spent, 1.5);
    gtm_engine::spend::settle_in(&w.db, clip.parse().expect("id"), 0.2, None)
        .await
        .expect("bought");
    near(w.view(&b).await.spent, 1.5);
    ledger::settle(&w.db, &old, 0.1, None, None, None, Credits::default())
        .await
        .expect("done");
    near(w.view(&b).await.spent, 1.2);
    // Given back after all: the clip it bought stays counted.
    ledger::refund(&w.db, &old).await.expect("back");
    near(w.view(&b).await.spent, 1.2);
}

/// A budget and a plan start their month at the same moment, New York's, and count the same rows.
#[tokio::test(flavor = "multi_thread")]
async fn budgets_and_plans_count_the_same_month() {
    let Some(w) = world().await else { return };
    let b = w
        .budget(json!({ "name": "Clips", "limitUsd": 9, "everyone": true, "areas": ["creatives"] }))
        .await;
    let plan: String = sqlx::query_scalar("insert into goal_plans (company_id, goal, title, state, limit_usd, round) values ($1::uuid, 'g', 'Autumn push', 'running', 9, 1) returning id::text")
        .bind(&w.co).fetch_one(&w.db).await.expect("plan");
    let job = w.job("search.brief", json!({}), None).await;
    sqlx::query("update jobs set plan_id = $2::uuid, plan_round = 1, plan_step = 0, plan_attempt = 0 where id = $1::uuid")
        .bind(&job).bind(&plan).execute(&w.db).await.expect("owned");
    let both = async |usd: f64| {
        near(w.view(&b).await.spent, usd);
        let p = gtm_areas::b::goal_plans::spent_this_month(&w.db, &w.co, &plan);
        near(p.await.expect("plan"), usd);
    };
    let spend = async |usd: f64| {
        for_job(&job, w.spend(ALEX, "creatives", usd))
            .await
            .expect("held")
    };
    let settle = async |id: &str, usd: f64| {
        ledger::settle(&w.db, id, usd, None, None, None, Credits::default())
            .await
            .expect("settle");
    };
    // Settled just before the New York month: last month's for both, though UTC says this month.
    let before = spend(1.).await;
    settle(&before, 1.).await;
    let q = format!(
        "update ledger set at = {LAST_MONTH}, settled_at = {LAST_MONTH} where id = $1::uuid"
    );
    set(&w, &q, &before).await;
    both(0.).await;
    // Held then, still open: this month's for both; settled now: this month's too.
    let open = spend(2.).await;
    made_last_month(&w, &open).await;
    both(2.).await;
    settle(&open, 1.5).await;
    both(1.5).await;
}
