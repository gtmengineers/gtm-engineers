//! Every paid provider request goes through the one spending guard. Each test does a finding's scenario on a real Postgres with every provider faked on this computer, and
//! uses only what existed before the guard, so it also runs (and fails) on the code it was written against.
use gtm_areas::ads::engine::{Ads, BoxFut as AdFut, Ports};
use gtm_areas::gads::{Gads, Memory, make::MakeAd};
use gtm_db::testing::TempPg;
use gtm_engine::{executor::Engine, ledger};
use gtm_providers::{HttpPolicy, Mode, Providers};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::BTreeMap;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;
use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

type Log = Arc<Mutex<Vec<(String, f64)>>>;

/// A data gateway that bills as much as each request allows it to (none said: $1): what a provider may do.
/// `answer`: path → (status, body, what it costs at most). Returns the client and the log of (path, billed).
async fn gateway(
    answer: impl Fn(&str) -> (u16, Value, f64) + Send + Sync + 'static,
) -> (MockServer, Providers, Log) {
    let s = MockServer::start().await;
    let log: Log = Default::default();
    let l = log.clone();
    Mock::given(any())
        .respond_with(move |r: &Request| {
            let ep = r.url.path().trim_start_matches("/call/").to_owned();
            let cap = r
                .headers
                .get("X-Treg-Route-Max-Cost")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(1.0);
            let (status, body, most) = answer(&ep);
            let bill = cap.min(most);
            l.lock().expect("log").push((ep, bill));
            ResponseTemplate::new(status)
                .insert_header("X-Treg-Cost-Micro", format!("{:.0}", bill * 1e6).as_str())
                .set_body_json(body)
        })
        .mount(&s)
        .await;
    let p = live(&s.uri());
    (s, p, log)
}
fn live(uri: &str) -> Providers {
    let policy = HttpPolicy {
        timeout: Duration::from_secs(20),
        max_attempts: 1,
        backoff: Duration::from_millis(1),
    };
    Providers::new(Mode::Live, uri, Some("test-token".into()), policy).expect("providers")
}
fn billed(l: &Log) -> f64 {
    l.lock().expect("log").iter().map(|x| x.1).sum()
}
fn calls(l: &Log) -> usize {
    l.lock().expect("log").len()
}

struct World {
    _pg: TempPg,
    url: String,
    db: PgPool,
    co: String,
}
async fn world() -> Option<World> {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 10).await.expect("connect");
    ledger::ensure_prices(&db).await.expect("prices");
    // What the app does when it starts: this database keeps the accounts.
    let _ = Engine::mock(db.clone());
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("workspace");
    Some(World {
        url: pg.url.clone(),
        _pg: pg,
        db,
        co,
    })
}
impl World {
    /// A running plan with `limit` dollars a month and a job of it whose card allowed at most `max` (0: no maximum).
    async fn plan_job(&self, limit: f64, max: f64) -> (String, String) {
        let plan: String = sqlx::query_scalar(
            "insert into goal_plans (company_id, goal, title, state, limit_usd, round) values ($1::uuid, 'g', 'Autumn push', 'running', $2, 1) returning id::text",
        )
        .bind(&self.co)
        .bind(limit)
        .fetch_one(&self.db)
        .await
        .expect("plan");
        let input = if max > 0. {
            json!({ "maxUsd": max })
        } else {
            json!({})
        };
        let job: String = sqlx::query_scalar(
            "insert into jobs (company_id, kind, state, input, plan_id, plan_round, plan_step, plan_attempt) values ($1::uuid, 'test.job', 'running', $2, $3::uuid, 1, 0, 0) returning id::text",
        )
        .bind(&self.co)
        .bind(input)
        .bind(&plan)
        .fetch_one(&self.db)
        .await
        .expect("job");
        (plan, job)
    }
    async fn pause(&self, plan: &str) {
        sqlx::query("update goal_plans set state = 'paused' where id::text = $1")
            .bind(plan)
            .execute(&self.db)
            .await
            .expect("pause");
    }
    /// Dollars counted for the company: held and settled.
    async fn counted(&self) -> f64 {
        sqlx::query_scalar("select coalesce(sum(case when usd_cost > 0 then usd_cost else credits * 0.01 end), 0)::float8 from ledger where company_id = $1::uuid and status in ('reserved', 'settled')")
            .bind(&self.co)
            .fetch_one(&self.db)
            .await
            .expect("ledger")
    }
}
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}
fn companies(ep: &str) -> (u16, Value, f64) {
    let _ = ep;
    (
        200,
        json!({ "output": { "items": [{ "name": "Northwind", "domain": "northwind.com" }], "totalItems": 1 } }),
        f64::INFINITY,
    )
}
async fn company_search(
    w: &World,
    p: &Providers,
) -> gtm_engine::Result<gtm_engine::data::CallResult> {
    let op = gtm_engine::registry::get_operation("company.search").expect("op");
    let mut o = gtm_engine::data::CallOptions::new(uuid::Uuid::parse_str(&w.co).expect("id"));
    o.providers = Some(p.clone());
    gtm_engine::data::call_operation(
        &w.db,
        &op,
        &json!({ "keywords": ["legal"], "limit": 25 }),
        &o,
        chrono::Utc::now(),
    )
    .await
}

/// Area 1: a job approved for $0.60 can't be charged more, however much the provider may bill per request.
#[tokio::test(flavor = "multi_thread")]
async fn area1_a_request_never_costs_more_than_was_approved() {
    let Some(w) = world().await else { return };
    let (_s, p, log) = gateway(companies).await;
    let (_, job) = w.plan_job(50., 0.6).await;
    let _ = ledger::for_job(&job, company_search(&w, &p)).await;
    assert!(calls(&log) > 0, "the search ran");
    assert!(billed(&log) <= 0.6 + 1e-9, "billed ${}", billed(&log));
    assert!(
        near(w.counted().await, billed(&log)),
        "counted what it cost"
    );
}

/// Area 2: a lookup cut off while the provider works on it stays counted (it may be billed).
#[tokio::test(flavor = "multi_thread")]
async fn area2_a_cut_off_request_stays_held() {
    let Some(w) = world().await else { return };
    let s = MockServer::start().await;
    Mock::given(any())
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({}))
                .set_delay(Duration::from_secs(15)),
        )
        .mount(&s)
        .await;
    let p = live(&s.uri());
    let (_, job) = w.plan_job(50., 0.6).await;
    let run = ledger::for_job(&job, company_search(&w, &p));
    // Stopped by the person once the request is out.
    let _ = tokio::time::timeout(Duration::from_secs(3), run).await;
    assert_eq!(s.received_requests().await.expect("requests").len(), 1);
    let held: i64 = sqlx::query_scalar(
        "select count(*) from ledger where job_id::text = $1 and status = 'reserved' and credits > 0",
    )
    .bind(&job)
    .fetch_one(&w.db)
    .await
    .expect("held");
    assert_eq!(held, 1);
}

/// Area 3: a judgment or a web answer for a paused plan buys nothing.
#[tokio::test(flavor = "multi_thread")]
async fn area3_judgments_and_research_ask_first() {
    let Some(w) = world().await else { return };
    let (_s, p, log) = gateway(|_| (200, json!({}), 0.01)).await;
    let (plan, job) = w.plan_job(50., 0.).await;
    w.pause(&plan).await;
    let ctx = Default::default();
    let _ = ledger::for_job(&job, async {
        let _ = gtm_engine::managed::judge(Some(&p), "Do they fit?", &ctx, 0.7, 0.3, &w.co).await;
        let _ = gtm_engine::managed::research(Some(&p), "Who runs legal?", None, &w.co).await;
    })
    .await;
    assert_eq!(calls(&log), 0, "{:?}", log.lock().expect("log"));
}

/// Area 4: a table's queued cells spend for the job that started them: its plan paused, they buy nothing.
#[tokio::test(flavor = "multi_thread")]
async fn area4_queued_cells_keep_their_job() {
    use gtm_engine::{runs, tables, tables::ColumnSpec};
    let Some(w) = world().await else { return };
    let (_s, p, log) = gateway(companies).await;
    let t = tables::create_table(&w.db, &w.co, "Leads", "company")
        .await
        .expect("table")
        .to_string();
    tables::add_column(
        &w.db,
        &t,
        &ColumnSpec {
            key: "hiring".into(),
            name: "Hiring".into(),
            kind: "enrichment".into(),
            config: json!({ "op": "hiring.signals", "input": { "domain": "{{domain}}" } }),
            run_condition: None,
        },
    )
    .await
    .expect("column");
    let rows: Vec<Value> = (0..3)
        .map(|n| json!({ "company": format!("C{n}"), "domain": format!("c{n}.com") }))
        .collect();
    tables::add_rows(&w.db, &t, &rows, "test")
        .await
        .expect("rows");
    let (plan, job) = w.plan_job(50., 5.).await;
    let r = ledger::for_job(
        &job,
        runs::create_run(&w.db, &t, &["hiring".to_owned()], "test", None, false),
    )
    .await
    .expect("run");
    w.pause(&plan).await;
    let e = Engine::live(w.db.clone(), p);
    let runner = gtm_jobs::Runner::new(w.db.clone(), e.tasks(), 4, "spend-test");
    let stop = runner.stopper();
    let h = tokio::spawn(async move { runner.run().await });
    for _ in 0..600 {
        let r = runs::get_run(&w.db, &r.run_id.to_string())
            .await
            .expect("run");
        if r["status"] == "done" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    stop();
    let _ = h.await;
    assert_eq!(calls(&log), 0, "{:?}", log.lock().expect("log"));
}

fn social(w: &World, p: &Providers) -> gtm_areas::social::Social {
    let mut s = gtm_areas::social::Social::from_env(w.db.clone());
    s.trends = Arc::new(gtm_areas::social::LiveTrends {
        providers: Some(p.clone()),
    });
    s
}

/// Area 5: one topic is approved at $0.003; its LinkedIn and X searches together never pass it.
#[tokio::test(flavor = "multi_thread")]
async fn area5_an_operations_requests_share_its_maximum() {
    let Some(w) = world().await else { return };
    let (_s, p, log) =
        gateway(|_| (200, json!({ "output": { "results": [] } }), f64::INFINITY)).await;
    let (_, job) = w.plan_job(50., 0.003).await;
    let s = social(&w, &p);
    let _ = ledger::for_job(
        &job,
        gtm_areas::social::trending::run_trending(
            &s,
            &w.co,
            None,
            Some(vec!["contracts".into()]),
            "asked",
        ),
    )
    .await;
    assert!(calls(&log) > 0, "it searched");
    assert!(billed(&log) <= 0.003 + 1e-9, "billed ${}", billed(&log));
}

/// Area 6: tagging a saved example is a paid judgment: it is in the ledger.
#[tokio::test(flavor = "multi_thread")]
async fn area6_side_classification_is_recorded() {
    let Some(w) = world().await else { return };
    let (_s, p, log) = gateway(|_| (200, json!({ "answers": {} }), 0.002)).await;
    let i = gtm_areas::swipe::TagInput {
        url: "https://northwind.com/ad".into(),
        title: "Contracts signed in a day, not a week".into(),
        text: Some("Northwind helps legal teams sign faster.".into()),
        desc: None,
        hint: None,
    };
    gtm_areas::swipe::auto_tag(&i, &w.co, Some(&p)).await;
    assert_eq!(calls(&log), 1);
    assert!(near(w.counted().await, 0.002), "{}", w.counted().await);
}

/// Visitor recognition never just stops: at its monthly budget one Work card asks, and a yes allows the same again.
#[tokio::test(flavor = "multi_thread")]
async fn visitors_ask_before_going_past_the_month() {
    use gtm_areas::abm::tag::{more_visitors_rule, visitor_room};
    let Some(w) = world().await else { return };
    let spend = async |usd: f64| {
        sqlx::query("insert into ledger (company_id, user_id, agent, action_key, credits, usd_cost, status, ref) values ($1::uuid, 'system', 'abm', $2, 0, $3::float8, 'settled', $4)")
            .bind(&w.co)
            .bind(gtm_engine::spend::VISITOR_ACTION)
            .bind(usd)
            .bind(format!("v{usd}"))
            .execute(&w.db)
            .await
            .expect("spent");
    };
    let cards = async || -> Vec<(String, String)> {
        sqlx::query_as("select id, grp from needs_attention where company_id = $1::uuid and id like 'visitors.more:%' order by id")
            .bind(&w.co)
            .fetch_all(&w.db)
            .await
            .expect("cards")
    };
    assert!(near(visitor_room(&w.db, &w.co).await.expect("room"), 5.));
    assert!(cards().await.is_empty());
    spend(5.).await;
    for _ in 0..3 {
        assert!(visitor_room(&w.db, &w.co).await.expect("room") < 0.02);
    }
    let c = cards().await;
    assert_eq!(c.len(), 1, "asked once: {c:?}");
    let month: String = sqlx::query_scalar("select to_char(now(), 'YYYY-MM')")
        .fetch_one(&w.db)
        .await
        .expect("month");
    assert_eq!(c[0].0, more_visitors_rule(&month, 1));
    // A yes, said twice, allows it once.
    for _ in 0..2 {
        gtm_db::effects::set_rule(&w.db, &w.co, &more_visitors_rule(&month, 1), true, None)
            .await
            .expect("yes");
    }
    assert!(near(visitor_room(&w.db, &w.co).await.expect("room"), 5.));
    spend(5.).await;
    assert!(visitor_room(&w.db, &w.co).await.expect("room") < 0.02);
    assert_eq!(cards().await.len(), 2, "asked again at the next step");
}

/// Area 10: writing on an API key counts, and a paused plan stops it. (0.0.0.0 is this computer, without being the
/// desktop app's own AI address.)
#[tokio::test(flavor = "multi_thread")]
async fn area10_api_key_writing_is_counted_and_checked() {
    let Some(w) = world().await else { return };
    let s = MockServer::start().await;
    Mock::given(any())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "model": "claude-opus-5-6",
            "choices": [{ "message": { "content": "A post" }, "finish_reason": "stop" }],
            "usage": { "prompt_tokens": 100_000, "completion_tokens": 10_000 }
        })))
        .mount(&s)
        .await;
    let base = s.uri().replace("127.0.0.1", "0.0.0.0");
    let ai = gtm_ai::Client::new(gtm_ai::Config::from_lookup(|k: &str| match k {
        "AI_BASE_URL" => Some(base.clone()),
        "AI_API_KEY" => Some("sk-test".into()),
        "AI_MODEL" => Some("claude-opus-5-6".into()),
        _ => None,
    }))
    .expect("client");
    let (plan, job) = w.plan_job(50., 0.01).await;
    let o = gtm_ai::ChatOptions::default();
    ledger::for_job(&job, ai.complete("Write a post", None, false, &o))
        .await
        .expect("written");
    let c = w.counted().await;
    assert!(
        c > 0.5 && c < 1.,
        "100k in and 10k out cost real money: {c}"
    );
    w.pause(&plan).await;
    let r = ledger::for_job(&job, ai.complete("Write another", None, false, &o)).await;
    assert!(r.is_err(), "the plan is paused");
    assert_eq!(s.received_requests().await.expect("requests").len(), 1);
}

/// Area 11: searches that were billed but found nothing usable stay counted when the operation is refunded.
#[tokio::test(flavor = "multi_thread")]
async fn area11_a_refund_keeps_what_was_billed() {
    let Some(w) = world().await else { return };
    let (_s, p, log) = gateway(|_| (500, json!({ "error": "down" }), 0.001)).await;
    let s = social(&w, &p);
    let _ = gtm_areas::social::trending::run_trending(
        &s,
        &w.co,
        None,
        Some(vec!["contracts".into()]),
        "asked",
    )
    .await;
    assert!(billed(&log) > 0.);
    let c = w.counted().await;
    assert!(near(c, billed(&log)), "billed {} counted {c}", billed(&log));
}

/// Area 12: finding companies that fit records its search once.
#[tokio::test(flavor = "multi_thread")]
async fn area12_fit_discovery_counts_a_search_once() {
    use gtm_areas::abm_flow::outside::{Live, Outside};
    let Some(w) = world().await else { return };
    let (_s, p, log) = gateway(|ep| {
        let (a, b, _) = companies(ep);
        (a, b, 0.6)
    })
    .await;
    let out = Live {
        db: w.db.clone(),
        providers: Some(p),
    };
    let (_, usd) = out
        .search(&w.co, &json!({ "industries": ["legal"], "countries": [] }))
        .await
        .expect("search");
    if usd > 0. {
        out.charge(&w.co, usd, "search").await;
    }
    assert!(near(billed(&log), 0.6));
    let c = w.counted().await;
    assert!(near(c, 0.6), "counted {c}");
}

struct NoWriter;
impl gtm_areas::pr::Writer for NoWriter {
    fn write<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: &'a str,
        _: &'a str,
        _: u64,
    ) -> gtm_areas::pr::BoxFut<'a, Result<String, gtm_ai::Error>> {
        Box::pin(async { Ok("[]".into()) })
    }
}

/// A $0.01 story-ideas scan of many topics never bills more than $0.01.
#[tokio::test(flavor = "multi_thread")]
async fn review12_1_a_news_scan_stays_within_its_card() {
    let Some(w) = world().await else { return };
    sqlx::query("insert into company_state (company_id, key, doc, version, updated_by) values ($1, 'search', $2::jsonb, 1, 't')")
        .bind(&w.co)
        .bind(json!({ "context": { "site": "fernway.com", "company": "Fernway", "country": "United States", "offerings": [{ "name": "Contract repository" }] },
            "competitors": [{ "domain": "stonehelm.com", "name": "Stonehelm" }, { "domain": "quillbase.com", "name": "Quillbase" }] }))
        .execute(&w.db)
        .await
        .expect("profile");
    let (_s, p, log) =
        gateway(|_| (200, json!({ "output": { "results": [] } }), f64::INFINITY)).await;
    let mut pr = gtm_areas::pr::Pr::from_env(w.db.clone());
    pr.providers = p;
    pr.mock = false;
    pr.writer = Arc::new(NoWriter);
    pr.inline = true;
    let (_, job) = w.plan_job(50., 0.01).await;
    let _ = ledger::for_job(&job, gtm_areas::pr::angles::scan_angles(&pr, &w.co, "u1")).await;
    assert!(calls(&log) > 0, "it searched");
    assert!(billed(&log) <= 0.01 + 1e-9, "billed ${}", billed(&log));
}

// ---- Make an ad on the customer's own fal account --------------------------------------------------------------------

struct NoData;
impl Ports for NoData {
    fn live(&self, _: &str) -> bool {
        true
    }
    fn data<'a>(
        &'a self,
        _: &'a str,
        _: BTreeMap<String, String>,
        _: &'a str,
        _: &'a str,
    ) -> AdFut<'a, Result<(Value, f64), String>> {
        Box::pin(async { Err("no".into()) })
    }
    fn write<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: &'a str,
    ) -> AdFut<'a, Result<Option<String>, String>> {
        Box::pin(async { Ok(None) })
    }
    fn home<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
    ) -> AdFut<'a, Option<gtm_areas::site::style::Home>> {
        Box::pin(async { None })
    }
    fn style<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
    ) -> AdFut<'a, Option<gtm_areas::site::style::SiteStyle>> {
        Box::pin(async { None })
    }
    fn picture<'a>(
        &'a self,
        _: &'a str,
        _: Value,
        _: &'a str,
    ) -> AdFut<'a, Result<Vec<u8>, String>> {
        Box::pin(async { Err("own key only".into()) })
    }
}

/// Live data whose pictures cost nothing here, so what is counted is the clip.
struct FreePictures(Vec<u8>);
impl Ports for FreePictures {
    fn live(&self, _: &str) -> bool {
        true
    }
    fn data<'a>(
        &'a self,
        _: &'a str,
        _: BTreeMap<String, String>,
        _: &'a str,
        _: &'a str,
    ) -> AdFut<'a, Result<(Value, f64), String>> {
        Box::pin(async { Err("no".into()) })
    }
    fn write<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: &'a str,
    ) -> AdFut<'a, Result<Option<String>, String>> {
        Box::pin(async { Ok(None) })
    }
    fn home<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
    ) -> AdFut<'a, Option<gtm_areas::site::style::Home>> {
        Box::pin(async { None })
    }
    fn style<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
    ) -> AdFut<'a, Option<gtm_areas::site::style::SiteStyle>> {
        Box::pin(async { None })
    }
    fn picture<'a>(
        &'a self,
        _: &'a str,
        _: Value,
        _: &'a str,
    ) -> AdFut<'a, Result<Vec<u8>, String>> {
        Box::pin(async { Ok(self.0.clone()) })
    }
}

/// A fal stand-in: pictures and clips asked for (paths), finished once `done` is set.
async fn fal(done: Arc<AtomicBool>) -> (MockServer, Arc<Mutex<Vec<String>>>) {
    let s = MockServer::start().await;
    let asked: Arc<Mutex<Vec<String>>> = Default::default();
    let (a, u) = (asked.clone(), s.uri());
    let mut png = std::io::Cursor::new(vec![]);
    image::RgbImage::from_pixel(1024, 1536, image::Rgb([20, 90, 200]))
        .write_to(&mut png, image::ImageFormat::Png)
        .expect("png");
    let png = png.into_inner();
    Mock::given(any())
        .respond_with(move |r: &Request| {
            let p = r.url.path().to_owned();
            if r.method.as_str() == "POST" {
                a.lock().expect("asked").push(p);
                return ResponseTemplate::new(200).set_body_json(
                    json!({ "status_url": format!("{u}/q/status"), "response_url": format!("{u}/q/result") }),
                );
            }
            match p.as_str() {
                "/q/status" if done.load(Ordering::SeqCst) => {
                    ResponseTemplate::new(200).set_body_json(json!({ "status": "COMPLETED" }))
                }
                "/q/status" => {
                    ResponseTemplate::new(200).set_body_json(json!({ "status": "IN_PROGRESS" }))
                }
                "/q/result" => ResponseTemplate::new(200).set_body_json(
                    json!({ "images": [{ "url": format!("{u}/x.png") }], "video": { "url": format!("{u}/x.png") } }),
                ),
                _ => ResponseTemplate::new(200).set_body_bytes(png.clone()),
            }
        })
        .mount(&s)
        .await;
    (s, asked)
}
fn gads(db: &PgPool, fal: &str) -> Gads {
    let mut g = Gads::from_env(db.clone());
    g.providers = None;
    g.gen_key = gtm_auth::sealed::Keys::fixed(gtm_auth::sealed::Purpose::Gen, [7u8; 32]);
    g.fal_base = fal.to_owned();
    g.hf_base = fal.to_owned();
    g.poll_ms = Some(20);
    g.mem = Arc::new(Mutex::new(Memory::default()));
    g
}
fn ads(db: &PgPool, dir: &std::path::Path) -> Ads {
    Ads {
        db: db.clone(),
        files: gtm_files::Store {
            r2: None,
            local: dir.to_owned(),
            production: false,
        },
        ports: Arc::new(NoData),
        credits: Default::default(),
        checks: false,
    }
}
fn an_ad(co: &str, video: bool) -> MakeAd {
    MakeAd {
        company: co.to_owned(),
        video,
        size: gtm_areas::ads::make::size("meta-4x5").expect("size"),
        versions: 1.,
        headline: "Close in 3 days".into(),
        sub: None,
        cta: None,
        brief: "A calendar".into(),
        motion: None,
        brand: gtm_areas::ads::make::BrandLook {
            name: "Fernway".into(),
            colors: vec!["#0f5132".into()],
            fonts: gtm_areas::ads::make::Fonts {
                head: "Inter".into(),
                body: "Inter".into(),
            },
            tone: None,
        },
        ref_key: None,
        show_name: false,
        own: Some(("fal".into(), "fal-test".into())),
        user: Some("u1".into()),
    }
}
async fn until(what: &str, f: impl AsyncFn() -> bool) {
    for _ in 0..400 {
        if f().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("never: {what}");
}

/// A video on the customer's own key, its plan paused while the picture is made: the clip isn't bought.
/// (Not paused, it is: so the pause is what stopped it.)
#[tokio::test(flavor = "multi_thread")]
async fn review12_2_a_paused_plan_stops_the_next_stage() {
    let Some(w) = world().await else { return };
    for paused in [false, true] {
        let done = Arc::new(AtomicBool::new(false));
        let (s, asked) = fal(done.clone()).await;
        let dir = std::env::temp_dir().join(format!("gtm-spend-a-{}", std::process::id()));
        let g = gads(&w.db, &s.uri());
        let mut a = ads(&w.db, &dir);
        // Picture storage with links: a clip starts from the picture's link.
        a.files.r2 = Some(gtm_files::R2 {
            account: "a".into(),
            id: "id".into(),
            secret: "test".into(),
            bucket: "b".into(),
            endpoint: s.uri(),
        });
        let (plan, job) = w.plan_job(50., 0.).await;
        let j = ledger::for_job(&job, g.start_ad(&a, an_ad(&w.co, true))).await;
        until("the picture is asked for", async || {
            asked.lock().expect("asked").len() == 1
        })
        .await;
        if paused {
            w.pause(&plan).await;
        }
        done.store(true, Ordering::SeqCst);
        until("the job ends", async || {
            g.get_ad_job(&j.id)
                .await
                .is_some_and(|j| j.state != "making")
        })
        .await;
        let j = g.get_ad_job(&j.id).await.expect("job");
        let asked = asked.lock().expect("asked").clone();
        assert_eq!(
            asked.len(),
            if paused { 1 } else { 2 },
            "paused {paused}: {asked:?} {:?}",
            j.versions
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Our own gateway's ports: the picture is ready once `done` is set (its request was let through before).
struct Managed {
    asked: Arc<AtomicBool>,
    done: Arc<AtomicBool>,
}
impl Ports for Managed {
    fn live(&self, _: &str) -> bool {
        true
    }
    fn data<'a>(
        &'a self,
        co: &'a str,
        q: BTreeMap<String, String>,
        a: &'a str,
        b: &'a str,
    ) -> AdFut<'a, Result<(Value, f64), String>> {
        NoData.data(co, q, a, b)
    }
    fn write<'a>(
        &'a self,
        a: &'a str,
        b: &'a str,
        c: &'a str,
    ) -> AdFut<'a, Result<Option<String>, String>> {
        NoData.write(a, b, c)
    }
    fn home<'a>(
        &'a self,
        a: &'a str,
        b: &'a str,
    ) -> AdFut<'a, Option<gtm_areas::site::style::Home>> {
        NoData.home(a, b)
    }
    fn style<'a>(
        &'a self,
        a: &'a str,
        b: &'a str,
    ) -> AdFut<'a, Option<gtm_areas::site::style::SiteStyle>> {
        NoData.style(a, b)
    }
    fn picture<'a>(
        &'a self,
        _: &'a str,
        _: Value,
        _: &'a str,
    ) -> AdFut<'a, Result<Vec<u8>, String>> {
        Box::pin(async {
            self.asked.store(true, Ordering::SeqCst);
            while !self.done.load(Ordering::SeqCst) {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            let mut png = std::io::Cursor::new(vec![]);
            image::RgbImage::from_pixel(1024, 1536, image::Rgb([20, 90, 200]))
                .write_to(&mut png, image::ImageFormat::Png)
                .map_err(|e| e.to_string())?;
            Ok(png.into_inner())
        })
    }
}

/// Final review #1: a video on our own data account holds its whole price at the start. Its plan stopped, or its limit
/// lowered below what is held, while the picture is made: the clip isn't bought, and nothing stays held.
#[tokio::test(flavor = "multi_thread")]
async fn final1_a_stopped_plan_or_lowered_limit_stops_the_clip_under_its_hold() {
    let Some(w) = world().await else { return };
    let (s, _asked) = fal(Arc::new(AtomicBool::new(true))).await;
    for (change, buys) in [
        ("limit_usd = 50", true),
        ("state = 'cancelled'", false),
        ("state = 'paused'", false),
        ("limit_usd = 0.05", false),
    ] {
        let (_gw, p, log) = gateway(|ep| {
            let body = if ep.contains("from_image") {
                json!({ "task_id": "t1" })
            } else {
                json!({ "status": "Fail" })
            };
            (200, body, 0.2)
        })
        .await;
        let dir = std::env::temp_dir().join(format!("gtm-spend-f-{}", std::process::id()));
        let mut g = gads(&w.db, &s.uri());
        g.providers = Some(p);
        let (asked, done) = (
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
        );
        let mut a = ads(&w.db, &dir);
        a.ports = Arc::new(Managed {
            asked: asked.clone(),
            done: done.clone(),
        });
        a.files.r2 = Some(gtm_files::R2 {
            account: "a".into(),
            id: "id".into(),
            secret: "test".into(),
            bucket: "b".into(),
            endpoint: s.uri(),
        });
        let (plan, job) = w.plan_job(50., 0.).await;
        let mut ad = an_ad(&w.co, true);
        ad.own = None;
        let j = ledger::for_job(&job, g.start_ad(&a, ad)).await;
        until("the picture is asked for", async || {
            asked.load(Ordering::SeqCst)
        })
        .await;
        sqlx::query(&format!(
            "update goal_plans set {change} where id::text = $1"
        ))
        .bind(&plan)
        .execute(&w.db)
        .await
        .expect("change");
        done.store(true, Ordering::SeqCst);
        until("the job ends", async || {
            g.get_ad_job(&j.id)
                .await
                .is_some_and(|j| j.state != "making")
        })
        .await;
        let j = g.get_ad_job(&j.id).await.expect("job");
        let bought = log
            .lock()
            .expect("log")
            .iter()
            .filter(|x| x.0.contains("from_image"))
            .count();
        assert_eq!(bought, usize::from(buys), "{change}: {:?}", j.versions);
        if !buys {
            let why = j.versions[0]["error"].to_string();
            assert!(why.contains("Autumn push"), "{change}: {why}");
            let held: i64 = sqlx::query_scalar(
                "select count(*) from ledger where job_id::text = $1 and status in ('reserved', 'settled')",
            )
            .bind(&job)
            .fetch_one(&w.db)
            .await
            .expect("held");
            assert_eq!(held, 0, "{change}: its hold went back");
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Final review #1: what an operation holds is counted once: a request that uses it fits a limit that is exactly full.
#[tokio::test(flavor = "multi_thread")]
async fn final1_a_held_part_is_not_counted_twice() {
    let Some(w) = world().await else { return };
    let (plan, job) = w.plan_job(1., 0.).await;
    let ask = |usd: f64, parent: &str| gtm_providers::spend::Ask {
        company: w.co.clone(),
        what: "test.call".into(),
        ceiling_usd: usd,
        own_key: false,
        spend_as: None,
        parent: Some(parent.to_owned()),
        can_shrink: false,
    };
    ledger::for_job(&job, async {
        let hold: String = sqlx::query_scalar(
            "insert into ledger (company_id, user_id, agent, action_key, credits, units, ref, status, job_id, note)
             values ($1::uuid, 'app', 'creatives', 'creatives.ad_video', 100, 1, 'x', 'reserved', $2::uuid, '') returning id::text",
        )
        .bind(&w.co)
        .bind(&job)
        .fetch_one(&w.db)
        .await
        .expect("hold");
        gtm_engine::spend::hold_in(&w.db, &ask(0.4, &hold), false)
            .await
            .expect("fits: it was held");
        assert!(near(w.counted().await, 1.0));
        sqlx::query("update goal_plans set limit_usd = 0.9 where id::text = $1")
            .bind(&plan)
            .execute(&w.db)
            .await
            .expect("lower");
        let e = gtm_engine::spend::hold_in(&w.db, &ask(0.4, &hold), false)
            .await
            .expect_err("the limit was lowered")
            .to_string();
        assert!(gtm_engine::work_graph::is_limit(&e), "{e}");
        assert!(near(w.counted().await, 1.0), "nothing moved");
    })
    .await;
}

/// The app closes while fal makes the picture; opened again, it asks for that picture, not a new one.
#[test]
fn review12_3_a_restart_does_not_buy_twice() {
    let main = tokio::runtime::Runtime::new().expect("runtime");
    let Some(w) = main.block_on(world()) else {
        return;
    };
    let done = Arc::new(AtomicBool::new(false));
    let (s, asked) = main.block_on(fal(done.clone()));
    let dir = std::env::temp_dir().join(format!("gtm-spend-b-{}", std::process::id()));
    main.block_on(async {
        gads(&w.db, &s.uri())
            .put_key(&w.co, "fal", "fal-test")
            .await
            .expect("key");
    });
    // The first process: it asks for the picture, then is gone.
    let first = tokio::runtime::Runtime::new().expect("runtime");
    let id = first.block_on(async {
        let db = gtm_db::connect(&w.url, 4).await.expect("connect");
        let g = gads(&db, &s.uri());
        let j = g.start_ad(&ads(&db, &dir), an_ad(&w.co, false)).await;
        until("the picture is asked for", async || {
            asked.lock().expect("asked").len() == 1
        })
        .await;
        tokio::time::sleep(Duration::from_millis(500)).await;
        j.id
    });
    first.shutdown_timeout(Duration::from_secs(2));
    done.store(true, Ordering::SeqCst);
    // The second process carries it on (under another id: this test process still remembers the first as running).
    main.block_on(async {
        let new = format!("{id}x");
        for sql in [
            "update durable_jobs set id = $2, beat = now() - interval '10 minutes' where id = $1",
            "update ad_jobs set id = $2 where id = $1",
        ] {
            sqlx::query(sql)
                .bind(&id)
                .bind(&new)
                .execute(&w.db)
                .await
                .expect("moved");
        }
        let has: bool = sqlx::query_scalar("select to_regclass('paid_requests') is not null")
            .fetch_one(&w.db)
            .await
            .expect("table");
        if has {
            sqlx::query("update paid_requests set key = replace(key, $1, $2)")
                .bind(&id)
                .bind(&new)
                .execute(&w.db)
                .await
                .expect("moved");
        }
        let g = gads(&w.db, &s.uri());
        gtm_areas::durable::define(
            "ad",
            gtm_areas::gads::make::ad_runner(g.clone(), ads(&w.db, &dir)),
        );
        assert_eq!(gtm_areas::durable::resume(&w.db).await.expect("resume"), 1);
        until("the job ends", async || {
            g.get_ad_job(&new)
                .await
                .is_some_and(|j| j.state != "making")
        })
        .await;
        let j = g.get_ad_job(&new).await.expect("job");
        assert_eq!(j.state, "ready", "{:?}", j.versions);
    });
    let asked = asked.lock().expect("asked").clone();
    assert_eq!(asked.len(), 1, "bought once: {asked:?}");
    let _ = std::fs::remove_dir_all(dir);
}

// ---- nothing pays a provider around the guard --------------------------------------------------------------------------

/// A file, how many times it asks, and the guard it must name.
type Place = (&'static str, usize, &'static str);
/// How a paid provider is asked, in code: where it may be written, how many times, and the guard it goes through there.
const ASKS: &[(&str, &[Place])] = &[
    // The data gateway: `Providers::call` (and the reads of the balance, of tasks already bought, and the free
    // hosting of a picture sent along).
    (
        "\"X-Treg-Token\"",
        &[("crates/providers/src/client.rs", 5, ".hold(")],
    ),
    // fal and Higgsfield keys.
    (
        "\"Key {",
        &[
            ("crates/areas/src/own_gen.rs", 2, "spend::hold("),
            // The free look at whether a key works (no picture or video is asked for).
            ("crates/areas/src/gads/keys.rs", 1, ""),
            // The free upload of a picture sent along to Higgsfield (the ask itself is own_gen's).
            ("crates/areas/src/pic_ref.rs", 1, ""),
        ],
    ),
    (
        "/text-to-speech/",
        &[("crates/areas/src/video/paid.rs", 1, "spend::paid(")],
    ),
    // Only the free check of a key; the recipe that listens is held in `run_cli`.
    (
        "/speech-to-text\"",
        &[("crates/areas/src/video/mod.rs", 1, "spend::hold(")],
    ),
    (
        "\"HEAR_PASS\"",
        &[("crates/areas/src/video/mod.rs", 1, "spend::hold(")],
    ),
    ("audio/transcriptions", &[]),
    (
        "/chat/completions\"",
        &[
            ("crates/ai/src/lib.rs", 1, "metered::hold("),
            ("crates/areas/src/b/ai.rs", 1, "metered::hold("),
            // One asks OpenRouter; the other is the app's own address.
            ("desktop/src-tauri/src/ai.rs", 2, "metered::hold("),
        ],
    ),
    (
        "{}/messages\"",
        &[("crates/areas/src/b/ai.rs", 2, "metered::hold(")],
    ),
    ("/images/generations", &[]),
    ("/v1/responses", &[]),
    ("generativelanguage.googleapis", &[]),
];
/// Paid providers' addresses: only these files may name them (each reads the address and hands it to a guarded ask).
const HOSTS: &[&str] = &[
    "queue.fal.run",
    "fal.run/",
    "api.higgsfield.ai",
    "api.elevenlabs.io",
    "api.anthropic.com",
    "api.openai.com",
    "openrouter.ai/api",
];
const MAY_NAME: &[&str] = &[
    "crates/ai/src/lib.rs",
    "crates/areas/src/b/ai.rs",
    "crates/areas/src/gads/mod.rs",
    "crates/areas/src/infographics/maker.rs",
    "crates/areas/src/video/mod.rs",
    "crates/areas/src/video/paid.rs",
    "crates/core/src/config.rs",
    "desktop/src-tauri/src/ai.rs",
];

fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if name != "tests" {
                sources(&p, out);
            }
        } else if name.ends_with(".rs") && !name.contains("test") {
            out.push(p);
        }
    }
}

/// Every place that asks a paid provider goes through the guard. A new one fails here until it does (and is listed).
#[test]
fn every_paid_ask_goes_through_the_guard() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = vec![];
    for c in std::fs::read_dir(root.join("crates"))
        .expect("crates")
        .flatten()
    {
        sources(&c.path().join("src"), &mut files);
    }
    sources(&root.join("desktop/src-tauri/src"), &mut files);
    assert!(files.len() > 200, "found the code: {}", files.len());
    let root = root.canonicalize().expect("root");
    let mut bad = vec![];
    let mut seen: BTreeMap<(&str, String), usize> = BTreeMap::new();
    for f in files {
        let name = f
            .canonicalize()
            .expect("file")
            .strip_prefix(&root)
            .expect("inside")
            .to_string_lossy()
            .into_owned();
        let all = std::fs::read_to_string(&f).expect("read");
        let code: Vec<&str> = all
            .split("#[cfg(test)]\nmod tests {")
            .next()
            .unwrap_or("")
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect();
        for (ask, places) in ASKS {
            let n = code.iter().filter(|l| l.contains(ask)).count();
            if n == 0 {
                continue;
            }
            seen.insert((ask, name.clone()), n);
            match places.iter().find(|p| p.0 == name) {
                Some((_, most, guard)) => {
                    if n != *most {
                        bad.push(format!(
                            "{name}: {ask} is asked {n} times, {most} are checked"
                        ));
                    }
                    if !code.iter().any(|l| l.contains(guard)) {
                        bad.push(format!("{name}: {ask} without {guard}"));
                    }
                }
                None => bad.push(format!("{name}: {ask} is a paid ask outside the guard")),
            }
        }
        for h in HOSTS {
            if !MAY_NAME.contains(&name.as_str()) && code.iter().any(|l| l.contains(h)) {
                bad.push(format!("{name}: names {h}"));
            }
        }
    }
    assert!(seen.len() >= 6, "the asks were found: {seen:?}");
    assert!(bad.is_empty(), "{bad:#?}");
}

/// A video ad on the company's data key is settled at what its clip cost, or at its listed price when the gateway
/// didn't say; what was held above that goes back (its $0.20 hold used to stay, settled at $0).
#[tokio::test(flavor = "multi_thread")]
async fn a_video_on_the_data_key_settles_at_its_price() {
    let Some(w) = world().await else { return };
    let (files, _) = fal(Arc::new(AtomicBool::new(true))).await;
    let clip = format!("{}/x.png", files.uri());
    let mut jpg = std::io::Cursor::new(vec![]);
    image::RgbImage::from_pixel(1024, 1536, image::Rgb([20, 90, 200]))
        .write_to(&mut jpg, image::ImageFormat::Png)
        .expect("picture");
    let mut before = 0.;
    for (bills, counts) in [(0.15, 0.15), (0., 0.22)] {
        let url = clip.clone();
        let (_s, p, log) = gateway(move |ep| {
            let body = if ep.contains("task.status") || ep.contains("query") {
                json!({ "status": "Success", "file_id": "f1" })
            } else if ep.contains("retrieve") {
                json!({ "file": { "download_url": url } })
            } else {
                return (200, json!({ "task_id": "t1" }), bills);
            };
            (200, body, 0.)
        })
        .await;
        let dir = std::env::temp_dir().join(format!("gtm-spend-c-{}", std::process::id()));
        let mut g = gads(&w.db, &files.uri());
        g.providers = Some(p);
        let mut a = ads(&w.db, &dir);
        a.ports = Arc::new(FreePictures(jpg.get_ref().clone()));
        let mut ad = an_ad(&w.co, true);
        ad.own = None;
        let j = g.start_ad(&a, ad).await;
        until("the video is made", async || {
            g.get_ad_job(&j.id)
                .await
                .is_some_and(|j| j.state != "making")
        })
        .await;
        let j = g.get_ad_job(&j.id).await.expect("job");
        assert_eq!(j.versions[0]["state"], json!("ready"), "{:?}", j.versions);
        assert!(near(billed(&log), bills), "{log:?}");
        let held: i64 = sqlx::query_scalar(
            "select count(*) from ledger where company_id = $1::uuid and status = 'reserved'",
        )
        .bind(&w.co)
        .fetch_one(&w.db)
        .await
        .expect("held");
        assert_eq!(held, 0, "nothing stays held");
        let now = w.counted().await;
        assert!(
            near(now - before, counts),
            "billed {bills}: {}",
            now - before
        );
        before = now;
        let _ = std::fs::remove_dir_all(dir);
    }
}
