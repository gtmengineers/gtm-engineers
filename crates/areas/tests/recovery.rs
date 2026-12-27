//! A test run, on real Postgres with the outside faked: long or multi-stage work keeps each
//! finished stage, so an interruption (a quit, a timeout's cancel) never buys again, never loses a paid result, never
//! leaves anything queued, running or writing for good, and never leaves a lock held.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use gtm_areas::abm_flow::outside::Outside;
use gtm_areas::abm_flow::{research as abm_research, store};
use gtm_areas::competitors::net::{BoxFut, Comp, DataCall, DataResponse, Fetched, Net};
use gtm_areas::competitors::search_research::{self as R, ResearchOpts};
use gtm_areas::competitors::structure::{self as S, RunOpts};
use gtm_db::testing::TempPg;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const CO: &str = "00000000-0000-4000-8000-0000000000e1";
const ANN: &str = "00000000-0000-4000-8000-0000000000a1";

async fn setup() -> Option<(TempPg, PgPool)> {
    let Some(pg) = TempPg::start().await else {
        assert!(
            std::env::var_os("PG_BIN").is_none(),
            "Postgres didn't start or a migration failed"
        );
        eprintln!("skipped: no Postgres binaries");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'Fernway')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("workspace");
    Some((pg, db))
}

/// The minute sweep's recovery (the worker runs it every minute).
async fn recover(db: &PgPool) {
    gtm_areas::recovery::sweep(db).await;
}

// ---- #9: a cancelled run lets go of its lock ------------------------------------------------------------------------

async fn advisory_locks(db: &PgPool) -> i64 {
    let mut held = 0;
    for _ in 0..50 {
        held = sqlx::query_scalar("select count(*) from pg_locks where locktype = 'advisory'")
            .fetch_one(db)
            .await
            .expect("locks");
        if held == 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    held
}

#[tokio::test]
async fn recovery_a_cancelled_schedule_run_lets_go_of_its_lock() {
    use gtm_areas::schedules::run::{Ctx, run_one};
    let Some((_pg, db)) = setup().await else {
        return;
    };
    let key = "search.competitor_refresh";
    sqlx::query("insert into schedules (company_id, key) values ($1, $2)")
        .bind(CO)
        .bind(key)
        .execute(&db)
        .await
        .expect("schedule");
    let cx = Ctx {
        comp: Comp::from_env(db.clone()),
        search: gtm_areas::search::Search::from_env(db.clone()),
        social: gtm_areas::social::Social::from_env(db.clone()),
        email_ready: false,
    };
    // Another session holds the schedule's row, so the run's last write waits: its time limit cancels it there.
    let mut blocker = db.begin().await.expect("begin");
    sqlx::query("select 1 from schedules where company_id = $1 and key = $2 for update")
        .bind(CO)
        .bind(key)
        .execute(&mut *blocker)
        .await
        .expect("row lock");
    let r = tokio::time::timeout(Duration::from_secs(3), run_one(&cx, CO, key, None, true)).await;
    assert!(r.is_err(), "the run was cancelled by its time limit");
    blocker.commit().await.expect("commit");
    assert_eq!(
        advisory_locks(&db).await,
        0,
        "the cancelled run's connection went back to the pool still holding its lock"
    );
    let again = run_one(&cx, CO, key, None, true).await.expect("again");
    assert_ne!(again.note, "Already running", "nothing is running");
}

#[tokio::test]
async fn recovery_a_session_lock_is_released_on_every_exit() {
    use gtm_db::lock::SessionLock;
    let Some((_pg, db)) = setup().await else {
        return;
    };
    // Released: the next take gets it.
    let l = SessionLock::try_take(&db, "t:one")
        .await
        .expect("take")
        .expect("free");
    assert!(
        SessionLock::try_take(&db, "t:one")
            .await
            .expect("take")
            .is_none(),
        "held"
    );
    l.release().await;
    let l = SessionLock::try_take(&db, "t:one")
        .await
        .expect("take")
        .expect("free again");
    // Dropped without a release (a cancel, an early return): the session is closed, the lock freed.
    drop(l);
    assert_eq!(advisory_locks(&db).await, 0, "dropped lock still held");
    // A waiting take cancelled before it is granted leaves nothing behind either.
    let holder = SessionLock::try_take(&db, 7_i64)
        .await
        .expect("take")
        .expect("free");
    assert!(
        tokio::time::timeout(Duration::from_millis(300), SessionLock::take(&db, 7_i64))
            .await
            .is_err(),
        "waits while held"
    );
    holder.release().await;
    assert_eq!(advisory_locks(&db).await, 0, "a cancelled wait left a lock");
}

// ---- #3: Search jobs are never stranded --------------------------------------------------------------------------------

fn search(db: &PgPool) -> gtm_areas::search::Search {
    let mut s = gtm_areas::search::Search::from_env(db.clone());
    s.inline = false;
    s
}

#[tokio::test]
async fn recovery_a_search_job_that_cant_be_queued_leaves_nothing_behind() {
    use gtm_areas::search::{Ctx, jobs as J};
    let Some((_pg, db)) = setup().await else {
        return;
    };
    let s = search(&db);
    let ctx = Ctx::new(CO, ANN);
    // The queue entry can't be added (the connection fails between the job and its entry).
    sqlx::query(
        "create function pipeline.queue_down() returns trigger language plpgsql as $$ begin raise exception 'queue down'; end $$",
    )
    .execute(&db)
    .await
    .expect("fn");
    sqlx::query("create trigger queue_down before insert on pipeline.job_queue for each row execute function pipeline.queue_down()")
        .execute(&db)
        .await
        .expect("trigger");
    let r = J::create_job(
        &s,
        &ctx,
        "serp",
        "crm software",
        &json!({ "keyword": "crm software" }),
    )
    .await;
    assert!(r.is_err(), "the ask failed");
    let left: i64 = sqlx::query_scalar("select count(*) from search_jobs")
        .fetch_one(&db)
        .await
        .expect("jobs");
    assert_eq!(
        left, 0,
        "a job nothing will ever run was left (and asking again would return it)"
    );
    let holds: i64 = sqlx::query_scalar("select count(*) from ledger where status = 'reserved'")
        .fetch_one(&db)
        .await
        .expect("holds");
    assert_eq!(holds, 0, "its hold was left open");
    sqlx::query("drop trigger queue_down on pipeline.job_queue")
        .execute(&db)
        .await
        .expect("drop");
    let (id, reused) = J::create_job(
        &s,
        &ctx,
        "serp",
        "crm software",
        &json!({ "keyword": "crm software" }),
    )
    .await
    .expect("again");
    assert!(!reused, "a new job");
    let queued: i64 =
        sqlx::query_scalar("select count(*) from pipeline.job_queue where key = 'search:' || $1")
            .bind(&id)
            .fetch_one(&db)
            .await
            .expect("queue");
    assert_eq!(queued, 1, "with its queue entry");
}

#[tokio::test]
async fn recovery_a_search_job_whose_tries_ran_out_ends_and_refunds() {
    use gtm_areas::search::{Ctx, jobs as J};
    let Some((_pg, db)) = setup().await else {
        return;
    };
    let s = search(&db);
    let ctx = Ctx::new(CO, ANN);
    let (id, _) = J::create_job(
        &s,
        &ctx,
        "research",
        "contract renewals",
        &json!({ "keyword": "contract renewals" }),
    )
    .await
    .expect("job");
    let hold: Option<String> = sqlx::query_scalar("select hold_id from search_jobs where id = $1")
        .bind(&id)
        .fetch_one(&db)
        .await
        .expect("hold");
    // Both tries ran past the worker's time limit: the queue keeps the entry with its tries used up, and the job still
    // says running (nothing moved it on).
    sqlx::query("update pipeline.job_queue set attempts = max_attempts, last_error = 'took too long' where key = 'search:' || $1")
        .bind(&id)
        .execute(&db)
        .await
        .expect("used up");
    sqlx::query("update search_jobs set status = 'running', updated_at = now() - interval '15 minutes' where id = $1")
        .bind(&id)
        .execute(&db)
        .await
        .expect("running");
    recover(&db).await;
    let (status, error, left): (String, Option<String>, Option<String>) =
        sqlx::query_as("select status, error, hold_id from search_jobs where id = $1")
            .bind(&id)
            .fetch_one(&db)
            .await
            .expect("job");
    assert_eq!(status, "failed", "the job stayed {status} for good");
    assert!(error.is_some_and(|e| !e.is_empty()), "it says why");
    assert!(left.is_none(), "its hold is let go");
    if let Some(h) = hold {
        let st: String = sqlx::query_scalar("select status from ledger where id::text = $1")
            .bind(&h)
            .fetch_one(&db)
            .await
            .expect("ledger");
        assert_ne!(st, "reserved", "its hold stayed open");
    }
    let (again, reused) = J::create_job(
        &s,
        &ctx,
        "research",
        "contract renewals",
        &json!({ "keyword": "contract renewals" }),
    )
    .await
    .expect("again");
    assert!(!reused && again != id, "asking again starts fresh");
}

// ---- #6: ABM research keeps each paid report ---------------------------------------------------------------------------

struct Abm {
    reports: AtomicUsize,
    /// The report for this account never comes back (the app quits while it's being fetched).
    hang_on: Mutex<Option<String>>,
}
impl Outside for Abm {
    fn icp<'a>(&'a self, _: &'a str) -> gtm_areas::write::BoxFut<'a, Value> {
        Box::pin(async { Value::Null })
    }
    fn search<'a>(
        &'a self,
        _: &'a str,
        _: &'a Value,
    ) -> gtm_areas::write::BoxFut<'a, Result<(Vec<Value>, f64), String>> {
        Box::pin(async { Ok((vec![], 0.0)) })
    }
    fn facts<'a>(&'a self, _: &'a str, row: Value) -> gtm_areas::write::BoxFut<'a, (Value, f64)> {
        Box::pin(async move { (row, 0.0) })
    }
    fn judge<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: Value,
    ) -> gtm_areas::write::BoxFut<'a, Result<(f64, String, f64), String>> {
        Box::pin(async { Ok((0.5, String::new(), 0.0)) })
    }
    fn charge<'a>(&'a self, _: &'a str, _: f64, _: &'a str) -> gtm_areas::write::BoxFut<'a, ()> {
        Box::pin(async {})
    }
    fn report<'a>(
        &'a self,
        _: &'a str,
        name: &'a str,
        domain: &'a str,
        now_ms: f64,
    ) -> gtm_areas::write::BoxFut<'a, Result<(Value, f64), String>> {
        Box::pin(async move {
            if self.hang_on.lock().expect("lock").as_deref() == Some(domain) {
                std::future::pending::<()>().await;
            }
            self.reports.fetch_add(1, Ordering::SeqCst);
            let now = chrono::DateTime::from_timestamp_millis(now_ms as i64).expect("now");
            Ok(gtm_engine::research_report::mock_report(
                name,
                domain,
                &json!({ "length": "full" }),
                now,
            ))
        })
    }
    fn writer_ready<'a>(&'a self, _: &'a str) -> gtm_areas::write::BoxFut<'a, bool> {
        Box::pin(async { true })
    }
    fn write<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        c: Value,
    ) -> gtm_areas::write::BoxFut<'a, Result<String, Option<String>>> {
        Box::pin(async move {
            Ok(gtm_ai::writer::mock_write(&c)["text"]
                .as_str()
                .unwrap_or("")
                .to_owned())
        })
    }
}

fn account(id: &str, name: &str, domain: &str) -> Value {
    json!({ "id": id, "name": name, "domain": domain, "stage": "sales", "owner": "Dana O.", "people": [], "history": [],
        "signals": [], "findings": [], "sales": [], "checks": [], "latest": "", "next": { "who": "sales", "text": "Book the call" } })
}

#[tokio::test]
async fn recovery_abm_research_never_buys_a_finished_report_again() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    let co = "co_recovery";
    let mut doc = store::empty_flow("Ana R.");
    doc["setup"]["done"] = json!(true);
    doc["accounts"] = json!([
        account("acme", "Acme", "acme.com"),
        account("beta", "Beta", "beta.com")
    ]);
    store::save(&db, co, &doc, 0).await.expect("save");
    let now = gtm_areas::abm_linkedin::util::now_ms() as f64;
    // Acme's report is bought; the app quits while Beta's is being fetched.
    let first = Abm {
        reports: AtomicUsize::new(0),
        hang_on: Mutex::new(Some("beta.com".into())),
    };
    let r = tokio::time::timeout(
        Duration::from_secs(5),
        abm_research::run_research(&db, &first, co, now),
    )
    .await;
    assert!(r.is_err(), "interrupted");
    assert_eq!(
        first.reports.load(Ordering::SeqCst),
        1,
        "Acme's report was bought"
    );
    // Reopened a little later: only Beta is still to check.
    let second = Abm {
        reports: AtomicUsize::new(0),
        hang_on: Mutex::new(None),
    };
    abm_research::run_research(&db, &second, co, now + 60_000.0)
        .await
        .expect("research");
    assert_eq!(
        second.reports.load(Ordering::SeqCst),
        1,
        "Acme's paid report was lost and bought again"
    );
    let (d, _) = store::load(&db, co).await.expect("load");
    for a in d["accounts"].as_array().expect("accounts") {
        assert!(a["report"].is_object(), "{} has its report", a["id"]);
        assert!(
            a["report"]["angle"]["text"].is_string(),
            "{} has its angle: {}",
            a["id"],
            a["report"]["angle"]
        );
    }
}

// ---- #7, #8: competitor research keeps its hold and queues its follow-ups -----------------------------------------------

struct Fake {
    calls: Mutex<Vec<DataCall>>,
    /// Keyword reads of this domain never come back (the app quits mid-run).
    hang_on: Mutex<Option<String>>,
    hung: AtomicBool,
}
impl Net for Fake {
    fn fetch<'a>(&'a self, _u: &'a str, _a: &'a str, _t: u64) -> BoxFut<'a, Option<Fetched>> {
        Box::pin(async { None })
    }
    fn data_connected(&self, _company: &str) -> bool {
        true
    }
    fn data(&self, c: DataCall) -> BoxFut<'_, Result<DataResponse, String>> {
        let domain = c.body["params"]["domain"].as_str().unwrap_or("").to_owned();
        let hang = self.hang_on.lock().expect("lock").as_deref() == Some(domain.as_str());
        let r = answer(&c);
        self.calls.lock().expect("lock").push(c);
        if hang {
            self.hung.store(true, Ordering::SeqCst);
            return Box::pin(std::future::pending());
        }
        Box::pin(async move { r })
    }
    fn write<'a>(
        &'a self,
        _u: &'a str,
        _c: &'a str,
        _p: &'a str,
        _s: Option<&'a str>,
        _t: u64,
    ) -> BoxFut<'a, Result<String, gtm_ai::Error>> {
        Box::pin(async { Err(gtm_ai::Error::new("no AI here")) })
    }
    fn see<'a>(
        &'a self,
        _u: &'a str,
        _c: &'a str,
        _p: &'a str,
        _i: Vec<Vec<u8>>,
    ) -> BoxFut<'a, Result<(String, String), String>> {
        Box::pin(async { Err("no AI here".into()) })
    }
}
fn resp(body: Value, usd: f64) -> DataResponse {
    DataResponse {
        status: 200,
        body,
        cost_usd: usd,
        call_id: None,
        treg_error: false,
        pending: false,
        served_by: None,
        metered: false,
    }
}
fn answer(c: &DataCall) -> Result<DataResponse, String> {
    let domain = c.body["params"]["domain"].as_str().unwrap_or("");
    Ok(match c.endpoint.as_str() {
        "serpstat.google.domain.ranked_keywords" => resp(
            json!({ "result": { "summary_info": { "total": "1200" }, "data": [
                { "keyword": "month end close", "region_queries_count": 900, "difficulty": 20, "cost": "1.5", "position": 3, "url": format!("https://{domain}/close"), "traff": 50.0 }
            ] } }),
            0.02,
        ),
        "treg.web.backlinks.summary" => resp(
            json!({ "output": { "summary": { "refdomains": "340", "domain_rank": 51 } } }),
            0.03,
        ),
        other => return Err(format!("unexpected {other}")),
    })
}

async fn comp(db: &PgPool) -> (Comp, Arc<Fake>, String) {
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Larkfield') returning id::text")
            .fetch_one(db)
            .await
            .expect("ws");
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'search', $2)")
        .bind(&co)
        .bind(json!({ "context": { "site": "https://www.larkfield.com/", "company": "Larkfield", "country": "United States" }, "competitors": [
            { "domain": "rival.com" }, { "domain": "other.io" }
        ] }))
        .execute(db)
        .await
        .expect("doc");
    let fake = Arc::new(Fake {
        calls: Mutex::new(vec![]),
        hang_on: Mutex::new(None),
        hung: AtomicBool::new(false),
    });
    let c = Comp {
        db: db.clone(),
        net: fake.clone(),
        credits: Default::default(),
        files: gtm_files::Store {
            r2: None,
            local: std::env::temp_dir().join("gtm-recovery-test"),
            production: false,
        },
        app_url: "http://localhost:3300".into(),
    };
    (c, fake, co)
}

fn keyword_reads(f: &Fake, domain: &str) -> usize {
    f.calls
        .lock()
        .expect("lock")
        .iter()
        .filter(|c| {
            c.endpoint == "serpstat.google.domain.ranked_keywords"
                && c.body["params"]["domain"] == domain
        })
        .count()
}

fn asked() -> ResearchOpts {
    ResearchOpts {
        why: "asked".into(),
        user_id: Some("me@x.com".into()),
        force: true,
        ..Default::default()
    }
}

#[tokio::test]
async fn recovery_interrupted_competitor_research_keeps_one_hold_and_buys_nothing_twice() {
    interrupted_research("1 minute").await;
}
#[tokio::test]
async fn recovery_competitor_research_carries_on_after_a_night_closed() {
    interrupted_research("10 hours").await;
}
#[tokio::test]
async fn recovery_competitor_research_carries_on_after_three_days_closed() {
    interrupted_research("3 days").await;
}
async fn interrupted_research(away: &str) {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    let (c, fake, co) = comp(&db).await;
    // A forced re-read: the app quits while rival.com is being read (larkfield.com is done and paid for).
    *fake.hang_on.lock().expect("lock") = Some("rival.com".into());
    let r = tokio::time::timeout(
        Duration::from_secs(5),
        R::run_competitor_research(&c, &co, asked()),
    )
    .await;
    assert!(
        r.is_err() && fake.hung.load(Ordering::SeqCst),
        "interrupted mid-run"
    );
    assert_eq!(keyword_reads(&fake, "larkfield.com"), 1);
    assert_eq!(advisory_locks(&db).await, 0, "the interrupted run let go");
    // Reopened after `away`: the sweep that runs first leaves the hold alone, then the queue runs it again.
    sqlx::query("update op_holds set updated_at = now() - $1::text::interval, created_at = now() - $1::text::interval")
        .bind(away)
        .execute(&db)
        .await
        .expect("age");

    if away == "3 days" {
        // The month turned meanwhile: still the same run.
        let n = sqlx::query("update op_holds set op = replace(op, $1, $2)")
            .bind(gtm_areas::competitors::net::period())
            .bind(gtm_areas::competitors::net::prev_period(
                &gtm_areas::competitors::net::period(),
            ))
            .execute(&db)
            .await
            .expect("month")
            .rows_affected();
        assert_eq!(n, 1);
    }
    recover(&db).await;
    let open: i64 = sqlx::query_scalar("select count(*) from ledger where status = 'reserved' and action_key = 'search.competitor_research'")
        .fetch_one(&db)
        .await
        .expect("open");
    assert_eq!(open, 1, "the hold waits for the run");
    *fake.hang_on.lock().expect("lock") = None;
    let r = R::run_competitor_research(&c, &co, asked())
        .await
        .expect("again");
    assert_eq!(r["status"], "done", "{r}");
    assert_eq!(
        keyword_reads(&fake, "larkfield.com"),
        1,
        "the pair finished before the restart was bought again"
    );
    let rows: Vec<(String, f64)> = sqlx::query_as(
        "select status, coalesce(usd_cost, 0)::float8 from ledger where company_id::text = $1 and action_key = 'search.competitor_research' order by at",
    )
    .bind(&co)
    .fetch_all(&db)
    .await
    .expect("ledger");
    assert!(
        rows.iter().all(|(s, _)| s != "reserved"),
        "a hold was left reserved for good: {rows:?}"
    );
    assert_eq!(rows.len(), 1, "one hold for the whole run: {rows:?}");
    // The whole run's cost, the part before the restart included: 3 sites × (keywords $0.02 + links $0.03).
    assert!((rows[0].1 - 0.15).abs() < 1e-9, "{rows:?}");
}

#[tokio::test]
async fn recovery_an_abandoned_research_hold_is_settled_by_the_sweep() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    let (c, fake, co) = comp(&db).await;
    *fake.hang_on.lock().expect("lock") = Some("rival.com".into());
    let r = tokio::time::timeout(
        Duration::from_secs(5),
        R::run_competitor_research(&c, &co, asked()),
    )
    .await;
    assert!(r.is_err(), "interrupted mid-run");
    assert_eq!(advisory_locks(&db).await, 0, "the interrupted run let go");
    // Nobody resumed it in hours with the app open (the queue gave up): the sweep settles what finished and lets go of
    // the rest.
    sqlx::query("update op_holds set updated_at = now() - interval '3 hours'")
        .execute(&db)
        .await
        .expect("age");
    let day = Duration::from_secs(86_400);
    // While the queue still has it, it waits.
    sqlx::query("insert into pipeline.job_queue (task, payload) values ('competitor_research', jsonb_build_object('companyId', $1::text))")
        .bind(&co)
        .execute(&db)
        .await
        .expect("queued");
    let n = gtm_areas::recovery::sweep_ops(&db, Default::default(), day).await;
    assert_eq!(n.expect("sweep"), 0, "the queue carries it on");
    sqlx::query("delete from pipeline.job_queue")
        .execute(&db)
        .await
        .expect("gone");
    let n = gtm_areas::recovery::sweep_ops(&db, Default::default(), day).await;
    assert_eq!(n.expect("sweep"), 1);
    let rows: Vec<(String, f64)> = sqlx::query_as(
        "select status, coalesce(usd_cost, 0)::float8 from ledger where company_id::text = $1 and action_key = 'search.competitor_research'",
    )
    .bind(&co)
    .fetch_all(&db)
    .await
    .expect("ledger");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(
        rows[0].0, "settled",
        "the abandoned hold kept counting: {rows:?}"
    );
    assert!(
        (rows[0].1 - 0.05).abs() < 1e-9,
        "charged for the finished site only: {rows:?}"
    );
}

/// Where recovery meets the spending guard: a run left half done keeps one hold through a restart, and the
/// sweep that settles it never gives back a request that may have gone out without an answer (it may be charged).
#[tokio::test]
async fn recovery_the_sweep_keeps_a_hold_for_a_request_that_may_have_gone_out() {
    use gtm_areas::recovery::Op;
    use gtm_engine::{ledger::Reserve, spend};
    let Some((_pg, db)) = setup().await else {
        return;
    };
    spend::install(&db);
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Larkfield') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let reserve = || Reserve {
        company: &co,
        user: "me",
        agent: "search",
        action_key: "search.competitor_research",
        units: 3.,
        reference: "t",
        credits: Some(30.),
        why: "asked",
    };
    let ask = |parent: &str| gtm_providers::spend::Ask {
        company: co.clone(),
        what: "keywords".into(),
        ceiling_usd: 0.03,
        own_key: false,
        spend_as: None,
        parent: Some(parent.to_owned()),
        can_shrink: false,
    };
    let status = async |id: &str| -> (String, f64) {
        sqlx::query_as(
            "select status, coalesce(usd_cost, 0)::float8 from ledger where id::text = $1",
        )
        .bind(id)
        .fetch_one(&db)
        .await
        .expect("row")
    };
    // One run: a site read and paid for, then a request whose answer never came. Another: only the unanswered request.
    let mut unanswered = vec![];
    let mut holds = vec![];
    for (name, finished) in [("half", true), ("none", false)] {
        let mut op = Op::begin(&db, name, &co, "competitors")
            .await
            .expect("begin")
            .expect("free");
        let hold = op
            .hold_new(reserve(), Default::default())
            .await
            .expect("hold");
        if finished {
            let (id, _) = spend::hold_in(&db, &ask(&hold), false)
                .await
                .expect("asked");
            spend::settle_in(&db, id, 0.02, None)
                .await
                .expect("answered");
            op.progress(0.02, Some("us|a.com")).await.expect("saved");
        }
        let (id, _) = spend::hold_in(&db, &ask(&hold), false)
            .await
            .expect("asked");
        unanswered.push(id.to_string());
        op.pause().await;
        // The app opens again and the run carries on under the same hold, which is the parent of what it buys now.
        let op = Op::begin(&db, name, &co, "competitors")
            .await
            .expect("begin")
            .expect("free");
        assert_eq!(op.hold.as_deref(), Some(hold.as_str()), "one hold");
        assert_eq!(
            gtm_providers::spend::parent_for(&co).as_deref(),
            Some(hold.as_str())
        );
        op.pause().await;
        assert_eq!(gtm_providers::spend::parent_for(&co), None);
        holds.push(hold);
    }
    // Nobody carried them on.
    for _ in 0..2 {
        sqlx::query("update op_holds set updated_at = now() - interval '40 days'")
            .execute(&db)
            .await
            .expect("age");
        recover(&db).await;
    }
    assert_eq!(status(&holds[0]).await, ("settled".into(), 0.02));
    assert_eq!(status(&holds[1]).await.0, "refunded");
    for id in &unanswered {
        assert_eq!(status(id).await.0, "reserved", "it may have been charged");
    }
}

#[tokio::test]
async fn recovery_research_follow_ups_are_queued_and_stale_takeaways_resume() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    let (c, _fake, co) = comp(&db).await;
    let r = R::run_competitor_research(&c, &co, asked())
        .await
        .expect("research");
    assert_eq!(r["status"], "done", "{r}");
    // Ask AI's read and the site-structure read are queue jobs (a quit doesn't lose them), not detached tasks.
    let parts: Vec<String> = sqlx::query_scalar(
        "select payload->>'part' from pipeline.job_queue where task = 'competitor_followups' and payload->>'companyId' = $1 order by 1",
    )
    .bind(&co)
    .fetch_all(&db)
    .await
    .expect("queue");
    assert_eq!(
        parts,
        vec!["ask".to_owned(), "structure".to_owned()],
        "follow-ups queued"
    );

    // A structure read saved (and paid for) whose takeaways were still being written when the app quit.
    let per = chrono::Utc::now().format("%Y-%m").to_string();
    for (d, mine) in [
        ("larkfield.com", true),
        ("rival.com", false),
        ("other.io", false),
    ] {
        sqlx::query(
            "insert into competitor_structure (company_id, domain, period, mine, counts, outlines, take_status, cost_usd, why, at)
             values ($1, $2, $3, $4, '{}'::jsonb, '{}'::jsonb, $5, 0.01, 'setup', now() - interval '1 hour')",
        )
        .bind(&co)
        .bind(d)
        .bind(&per)
        .bind(mine)
        .bind(if d == "rival.com" { "writing" } else { "none" })
        .execute(&db)
        .await
        .expect("structure");
    }
    // The next ordinary fill: every site is saved already, but the takeaways left writing are carried on.
    S::run_structure(
        &c,
        &co,
        RunOpts {
            why: "setup".into(),
            user_id: None,
            domains: None,
            force: false,
        },
    )
    .await
    .expect("structure run");
    let st: String = sqlx::query_scalar(
        "select take_status from competitor_structure where company_id = $1 and domain = 'rival.com'",
    )
    .bind(&co)
    .fetch_one(&db)
    .await
    .expect("status");
    assert_ne!(st, "writing", "the takeaways stayed writing for good");
}

// ---- In-process AI work a quit ended ------------------------------------------------------------------

/// At the desktop's start (the worker's `at_start`).
async fn restart(db: &PgPool) {
    gtm_areas::recovery::at_start(db).await;
}

#[tokio::test]
async fn recovery_ai_work_a_quit_ended_never_stays_pending() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    // An Ask AI answer being written, an ABM page draft and a keyword plan being built when the app quit.
    sqlx::query(
        "insert into ask_threads (company_id, agent, messages) values ($1, 'search', $2)",
    )
    .bind(CO)
    .bind(json!([
        { "id": "m1", "role": "me", "text": "What should we write next?", "at": "2026-12-27T09:00:00Z" },
        { "id": "m2", "role": "ai", "text": "", "at": "2026-12-27T09:00:00Z", "pending": true }
    ]))
    .execute(&db)
    .await
    .expect("thread");
    sqlx::query(
        "insert into abm_page_versions (id, company_id, scope, scope_value, draft_state) values ('pv1', $1, 'tier', '1', 'writing')",
    )
    .bind(CO)
    .execute(&db)
    .await
    .expect("page");
    sqlx::query(
        "insert into ads_keyword_plans (id, company_id, state, inputs) values (gen_random_uuid(), $1, 'running', '{}'::jsonb)",
    )
    .bind(CO)
    .execute(&db)
    .await
    .expect("plan");
    restart(&db).await;
    let msgs: Value = sqlx::query_scalar("select messages from ask_threads where company_id = $1")
        .bind(CO)
        .fetch_one(&db)
        .await
        .expect("thread");
    assert!(
        msgs.as_array()
            .expect("msgs")
            .iter()
            .all(|m| m["pending"] != true),
        "the answer stayed pending, so Ask AI took no new question: {msgs}"
    );
    assert_eq!(msgs[1]["error"], true, "{msgs}");
    let page: String =
        sqlx::query_scalar("select draft_state from abm_page_versions where id = 'pv1'")
            .fetch_one(&db)
            .await
            .expect("page");
    assert_eq!(
        page, "failed",
        "the draft stayed writing (and Redraft refused)"
    );
    let plan: String =
        sqlx::query_scalar("select state from ads_keyword_plans where company_id = $1")
            .bind(CO)
            .fetch_one(&db)
            .await
            .expect("plan");
    assert_eq!(plan, "failed", "the plan stayed running");
}
