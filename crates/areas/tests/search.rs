//! Search against a real Postgres, every outside call a fake on 127.0.0.1 (Node `weekly.check.ts` and the site-reading
//! half of `readiness.check.ts`): the weekly rank and AI answer checks (rows written, a rerun is free, held then settled
//! for the work done, a partial failure charges its share, paused companies skipped, one run at a time), and AI
//! readiness reading a site (hosts, robots.txt, llms.txt, sitemap, key pages, AI bots turned away, a day's cache, drafts).
use gtm_areas::search::{Search, readiness as R, weekly as W};
use gtm_providers::{Mode, Providers};
use serde_json::{Value, json};
use std::sync::LazyLock;
use wiremock::{
    Mock, MockServer, Request, Respond, ResponseTemplate,
    matchers::{header_regex, method, path, query_param},
};

static V: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../vectors/search.json")).expect("vectors")
});
fn fx(n: &str) -> Value {
    V["tracking"]["fixtures"][n].clone()
}
fn priced(body: Value, usd: f64) -> ResponseTemplate {
    ResponseTemplate::new(200)
        .set_body_json(body)
        .insert_header(
            "X-Treg-Cost-Micro",
            ((usd * 1e6).round() as i64).to_string().as_str(),
        )
}
/// Gemini down while `DOWN` is set.
static DOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
struct Gemini;
impl Respond for Gemini {
    fn respond(&self, _: &Request) -> ResponseTemplate {
        if DOWN.load(std::sync::atomic::Ordering::SeqCst) {
            ResponseTemplate::new(502).set_body_json(json!({ "error": "down" }))
        } else {
            priced(fx("track-gemini.json"), 0.0024)
        }
    }
}

async fn search_on(db: &sqlx::PgPool, data: &str) -> Search {
    let mut s = Search::from_env(db.clone());
    s.data = Some(
        Providers::new(Mode::Live, data, Some("t".into()), Default::default()).expect("providers"),
    );
    s.ai = None;
    s.composio_base = format!("{data}/composio");
    s.bing_api = format!("{data}/bing");
    s.inline = true;
    s
}
fn doc(site: &str) -> Value {
    json!({
        "context": { "site": site, "company": "Larkfield", "country": "United States", "language": "English", "offerings": ["Contract renewals"] },
        "competitors": [{ "domain": "foliodesk.example", "on": true }, { "domain": "zephro.example", "on": true }, { "domain": "stonehelm.example", "on": false }],
        "prompts": [{ "id": "p1", "text": "What is the best contract renewal reminder software for a small business?" }, { "id": "p2", "text": "How do I track contract renewals?" }],
        "pages": [
            { "keyword": "contract renewal reminder", "state": "published", "order": 2 },
            { "keyword": "contract reminder software", "state": "queued", "order": 1 },
            { "keyword": "ignored idea", "state": "proposed", "order": 0 },
        ],
    })
}
async fn company(db: &sqlx::PgPool, name: &str, site: &str, paused: bool) -> String {
    let id: String = sqlx::query_scalar(
        "insert into workspaces (name, paused) values ($1, $2) returning id::text",
    )
    .bind(name)
    .bind(paused)
    .fetch_one(db)
    .await
    .expect("ws");
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'search', $2)")
        .bind(&id)
        .bind(doc(site))
        .execute(db)
        .await
        .expect("doc");
    id
}
async fn ledger(db: &sqlx::PgPool, co: &str, r: &str) -> Vec<(String, f64, f64, f64)> {
    sqlx::query_as("select status, credits::float8, coalesce(usd_cost, 0)::float8, units::float8 from ledger where company_id = $1::uuid and ref = $2 order by at")
        .bind(co)
        .bind(r)
        .fetch_all(db)
        .await
        .expect("ledger")
}

#[tokio::test(flavor = "multi_thread")]
async fn weekly_ranks_and_ai_answers() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 12).await.expect("connect");
    let data = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/call/crawl4ai.google.serp.organic"))
        .and(query_param("num", "100"))
        .respond_with(priced(fx("track-crawl4ai-100.json"), 0.0015))
        .with_priority(1)
        .mount(&data)
        .await;
    Mock::given(method("GET"))
        .and(path("/call/crawl4ai.google.serp.organic"))
        .respond_with(priced(fx("track-crawl4ai-20.json"), 0.0003))
        .mount(&data)
        .await;
    Mock::given(method("POST"))
        .and(path("/call/cloro.ai-search.chatgpt.scrape"))
        .respond_with(priced(fx("track-chatgpt.json"), 0.0028))
        .mount(&data)
        .await;
    Mock::given(method("POST"))
        .and(path("/call/cloro.ai-search.gemini.scrape"))
        .respond_with(Gemini)
        .mount(&data)
        .await;
    Mock::given(method("POST"))
        .and(path("/call/cloro.google.serp.organic"))
        .respond_with(priced(fx("track-aioverview.json"), 0.0028))
        .mount(&data)
        .await;
    let s = search_on(&db, &data.uri()).await;
    let co = company(&db, "weekly-a", "larkfield.example", false).await;
    let off = company(&db, "weekly-paused", "larkfield.example", true).await;
    let (week, next) = ("2026-11-02", "2026-11-09");
    let calls = || async { data.received_requests().await.map_or(0, |r| r.len()) };

    // 0. What's tracked.
    let plan = W::plan_from(&co, &doc("larkfield.example")).expect("plan");
    assert_eq!(
        plan.keywords,
        ["contract renewal reminder", "contract reminder software"]
    );
    let mut domains: Vec<&str> = plan.brands.iter().map(|b| b.0.as_str()).collect();
    domains.sort();
    assert_eq!(
        domains,
        ["foliodesk.example", "larkfield.example", "zephro.example"]
    );
    assert_eq!(W::week_of("2026-11-08T23:00:00Z".parse().expect("d")), week);

    // 1. Ranks: all companies, the paused one skipped.
    let r = W::run_weekly(&s, "ranks", None, None, Some(week))
        .await
        .expect("ranks");
    assert_eq!(r.len(), 1);
    assert_eq!(
        (r[0].company_id.as_str(), r[0].status, r[0].written),
        (co.as_str(), "done", 2)
    );
    let rows: Vec<(String, Option<i32>, Option<String>, i32)> = sqlx::query_as("select keyword, pos, url, depth from rank_checks where company_id = $1 and week = $2::date order by keyword")
        .bind(&co)
        .bind(week)
        .fetch_all(&db)
        .await
        .expect("rows");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].1, Some(2));
    assert!(
        rows[0]
            .2
            .as_deref()
            .unwrap_or("")
            .contains("larkfield.example")
    );
    let none: i64 = sqlx::query_scalar("select count(*) from rank_checks where company_id = $1")
        .bind(&off)
        .fetch_one(&db)
        .await
        .expect("n");
    assert_eq!(none, 0);
    let rl = ledger(&db, &co, &format!("ranks:{week}")).await;
    assert_eq!(rl.len(), 1);
    assert_eq!(rl[0].0, "settled");
    assert!(rl[0].1 > 0. && rl[0].2 > 0., "{rl:?}");

    // 2. The same week again: nothing called, nothing charged.
    let before = calls().await;
    let again = W::run_weekly(&s, "ranks", Some(&co), None, Some(week))
        .await
        .expect("again");
    assert_eq!(again[0].status, "nothing");
    assert_eq!(calls().await, before);
    assert_eq!(ledger(&db, &co, &format!("ranks:{week}")).await.len(), 1);

    // 3. AI: 2 prompts × 3 assistants × 3 runs, held for 2 prompts.
    let a = W::run_weekly(&s, "ai", Some(&co), None, Some(week))
        .await
        .expect("ai");
    assert_eq!((a[0].status, a[0].written), ("done", 18));
    let al = ledger(&db, &co, &format!("ai:{week}")).await;
    assert_eq!((al[0].0.as_str(), al[0].3), ("settled", 2.));
    assert!(al[0].1 > 0.);
    let runs: Vec<i64> = sqlx::query_scalar("select count(distinct run) from ai_checks where company_id = $1 and week = $2::date group by engine order by engine")
        .bind(&co)
        .bind(week)
        .fetch_all(&db)
        .await
        .expect("runs");
    assert_eq!(runs, [3, 3, 3]);
    let before = calls().await;
    assert_eq!(
        W::run_weekly(&s, "ai", Some(&co), None, Some(week))
            .await
            .expect("ai")[0]
            .status,
        "nothing"
    );
    assert_eq!(calls().await, before);
    let rows = W::ai_rows(&s, &co, 520).await.expect("rows");
    assert_eq!(rows.len(), 18);
    assert!(
        rows.iter()
            .any(|r| r["brands"].as_array().is_some_and(|b| !b.is_empty())),
        "brands found in the answers"
    );

    // 4. Next week with Gemini down: 12 of 18, charged a share; the retry gets the rest without passing the full price.
    DOWN.store(true, std::sync::atomic::Ordering::SeqCst);
    let b = W::run_weekly(&s, "ai", Some(&co), None, Some(next))
        .await
        .expect("ai");
    DOWN.store(false, std::sync::atomic::Ordering::SeqCst);
    assert_eq!((b[0].written, b[0].failed), (12, 6));
    let c = W::run_weekly(&s, "ai", Some(&co), None, Some(next))
        .await
        .expect("ai");
    assert_eq!(c[0].written, 6);
    let nl = ledger(&db, &co, &format!("ai:{next}")).await;
    assert_eq!(nl.len(), 2);
    assert!(nl.iter().all(|l| l.0 == "settled" && l.1 > 0.), "{nl:?}");

    // 5. One run at a time.
    let mut holder = db.acquire().await.expect("conn");
    sqlx::query("select pg_advisory_lock(hashtext($1))")
        .bind(format!("weekly:ranks:{co}"))
        .execute(&mut *holder)
        .await
        .expect("lock");
    let busy = W::run_weekly(&s, "ranks", Some(&co), None, Some(next))
        .await
        .expect("busy");
    sqlx::query("select pg_advisory_unlock(hashtext($1))")
        .bind(format!("weekly:ranks:{co}"))
        .execute(&mut *holder)
        .await
        .expect("unlock");
    assert_eq!(busy[0].status, "busy");

    // 6. Run now: queued as one weekly_run job per company and kind.
    let mut queued = s.clone();
    queued.inline = false;
    sqlx::query("insert into pipeline.task_owner (task, owner) values ('weekly_run', 'rust') on conflict (task) do update set owner = 'rust'").execute(&db).await.expect("owner");
    W::start_weekly(&queued, "ai", &co, "u1")
        .await
        .expect("queued");
    let job: (Value, i32) = sqlx::query_as(
        "select payload, max_attempts from pipeline.job_queue where task = 'weekly_run' and key = $1",
    )
    .bind(format!("weekly:ai:{co}"))
    .fetch_one(&db)
    .await
    .expect("job");
    assert_eq!(
        job,
        (json!({ "kind": "ai", "companyId": co, "userId": "u1" }), 1)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn readiness_reads_a_site() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    // The site, served through a proxy on 127.0.0.1: http://fernway.test (https never answers through it).
    let site = MockServer::start().await;
    let home = V["readiness"]["html"][0]["html"]
        .as_str()
        .expect("home")
        .to_owned();
    let spa = V["readiness"]["html"][1]["html"]
        .as_str()
        .expect("spa")
        .to_owned();
    let robots = V["readiness"]["robots"][0]["text"]
        .as_str()
        .expect("robots")
        .replace(
            "https://www.fernway.io/sitemap.xml",
            "http://fernway.test/sitemap.xml",
        );
    let llms = V["readiness"]["llms"][0]["text"]
        .as_str()
        .expect("llms")
        .to_owned();
    let html =
        |b: &str| ResponseTemplate::new(200).set_body_raw(b.as_bytes().to_vec(), "text/html");
    Mock::given(method("GET"))
        .and(path("/"))
        .and(header_regex("user-agent", "PerplexityBot"))
        .respond_with(ResponseTemplate::new(403))
        .with_priority(1)
        .mount(&site)
        .await;
    Mock::given(method("GET"))
        .and(path("/"))
        .respond_with(html(&home))
        .mount(&site)
        .await;
    Mock::given(method("GET"))
        .and(path("/robots.txt"))
        .respond_with(ResponseTemplate::new(200).set_body_string(robots))
        .mount(&site)
        .await;
    Mock::given(method("GET"))
        .and(path("/llms.txt"))
        .respond_with(ResponseTemplate::new(200).set_body_string(llms))
        .mount(&site)
        .await;
    let sm = "<urlset><url><loc>http://fernway.test/</loc></url><url><loc>http://fernway.test/pricing</loc></url><url><loc>http://fernway.test/product/contract-review</loc></url><url><loc>http://fernway.test/blog/contract-review-checklist</loc></url></urlset>";
    Mock::given(method("GET"))
        .and(path("/sitemap.xml"))
        .respond_with(ResponseTemplate::new(200).set_body_string(sm))
        .mount(&site)
        .await;
    Mock::given(method("GET"))
        .and(path("/pricing"))
        .respond_with(html(&home.replace("Organization", "Product")))
        .mount(&site)
        .await;
    Mock::given(method("GET"))
        .and(path("/product/contract-review"))
        .respond_with(html(&spa))
        .mount(&site)
        .await;
    Mock::given(method("GET"))
        .and(path("/blog/contract-review-checklist"))
        .respond_with(html(&home.replace("\"Organization\"", "\"BlogPosting\"")))
        .mount(&site)
        .await;
    let data = MockServer::start().await;
    let mut s = search_on(&db, &data.uri()).await;
    s.http = gtm_providers::http_builder()
        .redirect(reqwest::redirect::Policy::none())
        .proxy(reqwest::Proxy::all(site.uri()).expect("proxy"))
        .build()
        .expect("client");

    let raw = R::read_site(&s, &co, "fernway.test", None).await;
    assert_eq!(raw.home.as_deref(), Some("http://fernway.test/"));
    assert_eq!(raw.sitemap.pages, 4.);
    assert!(raw.sitemap.in_robots);
    let paths: Vec<String> = raw
        .pages
        .iter()
        .map(|p| url::Url::parse(&p.url).expect("url").path().to_owned())
        .collect();
    assert_eq!(
        paths,
        [
            "/",
            "/pricing",
            "/product/contract-review",
            "/blog/contract-review-checklist"
        ],
        "home, key pages, then an article"
    );
    let walls: Vec<(String, f64)> = raw
        .firewall
        .iter()
        .map(|f| (f.bot.clone(), f.status))
        .collect();
    assert_eq!(
        walls,
        [
            ("OAI-SearchBot".into(), 200.),
            ("Claude-SearchBot".into(), 200.),
            ("PerplexityBot".into(), 403.)
        ]
    );
    assert!(raw.pages[0].ms.is_some() && raw.pages[0].kb.is_some());

    let r = R::readiness(&s, &co, "fernway.test", false, false, None)
        .await
        .expect("checklist");
    let status = |id: &str| {
        r["items"]
            .as_array()
            .expect("items")
            .iter()
            .find(|i| i["id"] == id)
            .map(|i| i["status"].clone())
            .unwrap_or(Value::Null)
    };
    assert_eq!(status("bots-search"), "fix");
    assert_eq!(status("firewall"), "warn");
    assert_eq!(status("render"), "warn");
    assert_eq!(status("llms"), "pass");
    assert_eq!(status("sitemap"), "pass");
    assert_eq!(status("https"), "fix", "plain http doesn't redirect");
    assert_eq!(
        r["pages"].as_array().map(Vec::len),
        Some(4),
        "the page list is kept for the llms.txt draft"
    );
    // A day's cache: the cached-only read finds it without touching the site.
    let before = site.received_requests().await.map_or(0, |x| x.len());
    let hit = R::readiness(&s, &co, "fernway.test", false, true, None)
        .await
        .expect("cached");
    assert_eq!(hit["at"], r["at"]);
    assert_eq!(
        site.received_requests().await.map_or(0, |x| x.len()),
        before
    );
    assert!(
        R::readiness(&s, &co, "other.test", false, true, None)
            .await
            .is_none(),
        "another site isn't the cached one"
    );
    // Drafts: robots from facts; llms.txt falls back to the page list when no AI is set up.
    let d = R::draft(&s, &co, "fernway.test", "robots")
        .await
        .expect("robots");
    assert_eq!(d["by"], "facts");
    assert!(
        d["text"]
            .as_str()
            .expect("t")
            .contains("User-agent: PerplexityBot\nAllow: /")
    );
    let l = R::draft(&s, &co, "fernway.test", "llms")
        .await
        .expect("llms");
    assert_eq!(
        (l["by"].as_str(), l["note"].as_str()),
        (
            Some("template"),
            Some("Connect your AI to write the summary and one line per page")
        )
    );
    assert!(
        l["text"]
            .as_str()
            .expect("t")
            .starts_with("# fernway.test\n")
    );
}
