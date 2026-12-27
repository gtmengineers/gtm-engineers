//! Competitor research and the LinkedIn read on a fake outside (no paid call): Node's brand test and page metrics
//! (vectors/research.json from vectors/gen-research.mts), snapshots written, the hold settled at the real cost or
//! refunded when nothing was read, `force` vs pairs already read, `onlyNew`, and the monthly tick's first-week rule.
use gtm_areas::competitors::linkedin::{self as L, LiOpts};
use gtm_areas::competitors::net::{BoxFut, Comp, DataCall, DataResponse, Fetched, Net};
use gtm_areas::competitors::search_research::{self as R, ResearchOpts};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

fn vectors() -> Value {
    serde_json::from_str(include_str!("../vectors/research.json")).expect("vectors")
}

#[test]
fn brand_test_matches_node() {
    for c in vectors()["brand"].as_array().expect("brand") {
        let extra: Vec<String> = c["extra"]
            .as_array()
            .expect("test value")
            .iter()
            .map(|x| x.as_str().expect("test value").to_owned())
            .collect();
        let t = R::brand_test(c["domain"].as_str().expect("test value"), &extra);
        for k in c["out"].as_array().expect("test value") {
            assert_eq!(
                t(k[0].as_str().expect("test value")),
                k[1].as_bool().expect("test value"),
                "{} {}",
                c["domain"],
                k[0]
            );
        }
    }
}

#[test]
fn linkedin_metrics_match_node() {
    let v = vectors();
    for p in v["pages"].as_array().expect("pages") {
        let (posts, metrics) =
            L::page_metrics(p["items"].as_array().expect("test value")).expect("metrics");
        assert_eq!(Value::Array(posts), p["out"]["posts"]);
        assert_eq!(metrics, p["out"]["metrics"]);
    }
    for c in v["clip"].as_array().expect("test value") {
        assert_eq!(
            L::clip(c["in"].as_str().expect("test value"), 2),
            c["out"].as_str().expect("test value")
        );
    }
    assert_eq!(R::thousands(1234567), "1,234,567");
    assert_eq!(R::thousands(999), "999");
}

type Answer = Box<dyn Fn(&DataCall) -> Result<DataResponse, String> + Send + Sync>;
struct Fake {
    answer: Answer,
    calls: Mutex<Vec<DataCall>>,
}
impl Net for Fake {
    fn fetch<'a>(&'a self, _u: &'a str, _a: &'a str, _t: u64) -> BoxFut<'a, Option<Fetched>> {
        Box::pin(async { None })
    }
    fn data_connected(&self, _company: &str) -> bool {
        true
    }
    fn data(&self, c: DataCall) -> BoxFut<'_, Result<DataResponse, String>> {
        let r = (self.answer)(&c);
        self.calls.lock().expect("test value").push(c);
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
fn resp(status: u16, body: Value, usd: f64) -> DataResponse {
    DataResponse {
        status,
        body,
        cost_usd: usd,
        call_id: None,
        treg_error: false,
        pending: false,
        served_by: None,
        metered: false,
    }
}
/// Keywords for every domain except `broken.com`; backlinks; a company lookup and posts for LinkedIn.
fn answer(c: &DataCall) -> Result<DataResponse, String> {
    let domain = c.body["params"]["domain"].as_str().unwrap_or("");
    Ok(match c.endpoint.as_str() {
        "serpstat.google.domain.ranked_keywords" if domain == "broken.com" => {
            resp(500, json!({}), 0.001)
        }
        "serpstat.google.domain.ranked_keywords" => resp(
            200,
            json!({ "result": { "summary_info": { "total": "1200" }, "data": [
                { "keyword": format!("{} login", domain.split('.').next().expect("test value")), "region_queries_count": 900, "difficulty": 20, "cost": "1.5", "position": 1, "url": format!("https://{domain}/"), "traff": 50.04 },
                { "keyword": "Close software", "search_volume": 400, "position": "4", "url": format!("https://{domain}/close"), "traff": 12.35 },
                { "keyword": "month end close", "position": 14, "url": format!("https://{domain}/close"), "traff": 2.25 },
                { "keyword": "  ", "traff": 9 }
            ] } }),
            0.02,
        ),
        "treg.web.backlinks.summary" => resp(
            200,
            json!({ "output": { "summary": { "refdomains": "340", "domain_rank": 51 } } }),
            0.03,
        ),
        "treg.companies.search" => resp(
            200,
            json!({ "results": [{ "linkedin": format!("https://www.linkedin.com/company/{}/", c.body["domain"].as_str().expect("test value").split('.').next().expect("test value")) }] }),
            0.004,
        ),
        "anyapi.linkedin.company_posts" => resp(
            200,
            json!({ "output": { "data": { "items": [
                { "text": "Hi", "shareUrl": "https://li/1", "createdUtc": 1700000000, "engagement": { "likes": 4, "comments": 1, "shares": 0 }, "author": { "followers": 2000 } },
                { "text": "Yo", "shareUrl": "https://li/2", "createdUtc": 1699395200, "engagement": { "likes": 2 } }
            ] } } }),
            0.01,
        ),
        other => return Err(format!("unexpected {other}")),
    })
}

async fn setup() -> Option<(gtm_db::testing::TempPg, Comp, Arc<Fake>, String)> {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'search', $2)")
        .bind(&co)
        .bind(json!({ "context": { "site": "https://www.fernway.com/", "company": "Fernway", "country": "United States" }, "competitors": [
            { "domain": "rival.com" }, { "domain": "https://www.Other.io/x" }, { "domain": "off.com", "on": false }, { "domain": "broken.com" }
        ] }))
        .execute(&db)
        .await
        .expect("doc");
    let fake = Arc::new(Fake {
        answer: Box::new(answer),
        calls: Mutex::new(vec![]),
    });
    let c = Comp {
        db,
        net: fake.clone(),
        credits: Default::default(),
        files: gtm_files::Store {
            r2: None,
            local: std::env::temp_dir().join("gtm-research-test"),
            production: false,
        },
        app_url: "http://localhost:3300".into(),
    };
    Some((pg, c, fake, co))
}

async fn ledger(c: &Comp, co: &str, action: &str) -> Vec<(String, f64, f64)> {
    sqlx::query_as("select status, usd_cost::float8, units::float8 from ledger where company_id::text = $1 and action_key = $2 order by at")
        .bind(co)
        .bind(action)
        .fetch_all(&c.db)
        .await
        .expect("ledger")
}

async fn snap(c: &Comp, co: &str, domain: &str) -> Value {
    sqlx::query_scalar("select to_jsonb(t) from (select mine, metrics, keywords, pages, cost_usd::float8 as cost, why, period from competitor_snapshots where company_id = $1 and domain = $2 order by period desc limit 1) t")
        .bind(co)
        .bind(domain)
        .fetch_one(&c.db)
        .await
        .expect("snapshot")
}

#[tokio::test]
async fn competitor_research_runs() {
    let Some((_pg, c, fake, co)) = setup().await else {
        return;
    };
    // other.io has Google search data switched off in What to track; off.com is off on the list.
    sqlx::query("insert into competitor_watch (company_id, domain, track_search) values ($1, 'other.io', false)").bind(&co).execute(&c.db).await.expect("watch");
    // No country in the company profile: it asks, reads nothing and charges nothing (never the US by default).
    let set = |v: &'static str| {
        sqlx::query("update company_state set doc = jsonb_set(doc, '{context,country}', to_jsonb($2::text)) where company_id = $1 and key = 'search'")
            .bind(co.clone())
            .bind(v)
            .execute(&c.db)
    };
    set("").await.expect("unset");
    let r = R::run_competitor_research(&c, &co, ResearchOpts::default())
        .await
        .expect("run");
    assert_eq!(r["status"], "failed");
    assert!(
        r["error"]
            .as_str()
            .is_some_and(|e| e.starts_with("Pick the country to read competitors in")),
        "{r}"
    );
    set("United States").await.expect("set");
    let r = R::run_competitor_research(
        &c,
        &co,
        ResearchOpts {
            why: "triggered".into(),
            user_id: Some("me@x.com".into()),
            ..Default::default()
        },
    )
    .await
    .expect("run");
    assert_eq!(
        r,
        json!({ "status": "done", "sites": 2, "credits": 10.1, "usd": 0.101, "note": "2 sites · United States · 4 non-brand keywords" })
    );
    assert_eq!(
        ledger(&c, &co, "search.competitor_research").await,
        vec![("settled".into(), 0.101, 3.)]
    );
    let me = snap(&c, &co, "fernway.com").await;
    assert_eq!(me["mine"], true);
    assert_eq!(
        me["metrics"],
        json!({ "traffic": 65, "nonbrand": 15, "brandShare": 77, "keywords": 1200, "top10": 2, "tracked": 3, "refDomains": 340, "authority": 51 })
    );
    assert_eq!(
        me["keywords"][0],
        json!({ "k": "fernway login", "sv": 900, "kd": 20, "cpc": 1.5, "pos": 1, "url": "https://fernway.com/", "t": 50, "brand": true })
    );
    assert_eq!(
        me["keywords"][1],
        json!({ "k": "close software", "sv": 400, "kd": null, "cpc": null, "pos": 4, "url": "https://fernway.com/close", "t": 12.4, "brand": false })
    );
    assert_eq!(
        me["pages"],
        json!([{ "url": "https://fernway.com/close", "t": 15, "keywords": 2, "top": "close software" }])
    );
    assert_eq!(
        (me["cost"].clone(), me["why"].clone()),
        (json!(0.02), json!("triggered"))
    );
    let progress: Value = sqlx::query_scalar("select jsonb_build_object('steps', steps, 'status', status) from run_progress where company_id = $1 and kind = 'competitors'").bind(&co).fetch_one(&c.db).await.expect("progress");
    assert_eq!(progress["status"], "done");
    assert_eq!(
        progress["steps"][0],
        json!({ "label": "fernway.com · United States", "done": true })
    );
    assert_eq!(
        progress["steps"][2],
        json!({ "label": "broken.com · United States", "done": false })
    );
    // Idempotency keys as Node's: cr:<12 hex of sha256>.
    let keys: Vec<String> = fake
        .calls
        .lock()
        .expect("test value")
        .iter()
        .map(|x| x.key.clone())
        .collect();
    assert!(
        keys.iter().all(|k| k.starts_with("cr:") && k.len() == 15),
        "{keys:?}"
    );

    // Not forced: only the pair still missing (broken.com) is read, it fails, the hold goes back.
    let r = R::run_competitor_research(
        &c,
        &co,
        ResearchOpts {
            why: "setup".into(),
            ..Default::default()
        },
    )
    .await
    .expect("run");
    assert_eq!(
        r,
        json!({ "status": "failed", "sites": 0, "credits": 0, "usd": 0.001, "note": "", "error": "Couldn't read competitors this time. We'll try again tomorrow." })
    );
    assert_eq!(
        ledger(&c, &co, "search.competitor_research").await[1].0,
        "refunded"
    );
    // Forced, for one site: read again, with its backlinks again.
    let r = R::run_competitor_research(
        &c,
        &co,
        ResearchOpts {
            why: "asked".into(),
            domains: Some(vec!["https://www.Rival.com".into()]),
            force: true,
            ..Default::default()
        },
    )
    .await
    .expect("run");
    assert_eq!(r["note"], "1 site · United States · 2 non-brand keywords");
    assert_eq!(r["usd"], 0.05);
    assert_eq!(
        snap(&c, &co, "rival.com").await["cost"],
        json!(0.04),
        "costs add up on the same month's row"
    );

    // onlyNew: pairs read last month wait for the monthly refresh.
    sqlx::query("update competitor_snapshots set period = to_char(now() - interval '1 month', 'YYYY-MM') where company_id = $1").bind(&co).execute(&c.db).await.expect("age");
    sqlx::query("insert into competitor_snapshots (company_id, market, domain, period) values ($1, 'United States', 'broken.com', to_char(now() - interval '1 month', 'YYYY-MM'))").bind(&co).execute(&c.db).await.expect("old");
    let r = R::run_competitor_research(
        &c,
        &co,
        ResearchOpts {
            why: "setup".into(),
            only_new: true,
            ..Default::default()
        },
    )
    .await
    .expect("run");
    assert_eq!(
        r,
        json!({ "status": "done", "sites": 1, "credits": 0, "usd": 0, "note": "Your site from Search Console" })
    );
    // The monthly tick: only in the first week; then every pair again.
    assert!(
        R::tick_competitor_research_on(&c, "monthly", 8)
            .await
            .expect("tick")
            .is_empty()
    );
    let out = R::tick_competitor_research_on(&c, "monthly", 2)
        .await
        .expect("tick");
    assert_eq!(out.len(), 1);
    assert_eq!(
        out[0]["note"],
        "2 sites · United States · 4 non-brand keywords"
    );
    let snaps = R::snapshots(&c.db, &co).await.expect("snapshots");
    assert_eq!(snaps["rows"].as_array().expect("test value").len(), 2);
    assert_eq!(snaps["prev"].as_array().expect("test value").len(), 3);
}

#[tokio::test]
async fn linkedin_research_runs() {
    let Some((_pg, c, _fake, co)) = setup().await else {
        return;
    };
    let r = L::run_linkedin_research(
        &c,
        &co,
        LiOpts {
            why: "setup".into(),
            ..Default::default()
        },
    )
    .await
    .expect("run");
    assert_eq!(
        r,
        json!({ "status": "done", "pages": 4, "credits": 5.6, "usd": 0.056, "note": "4 of 4 LinkedIn pages found · 8 posts read" })
    );
    assert_eq!(
        ledger(&c, &co, "social.competitor_research").await,
        vec![("settled".into(), 0.056, 4.)]
    );
    let s: Value = sqlx::query_scalar("select to_jsonb(t) from (select mine, page_url, metrics, posts, cost_usd::float8 as cost from linkedin_snapshots where company_id = $1 and domain = 'fernway.com') t")
        .bind(&co)
        .fetch_one(&c.db)
        .await
        .expect("snapshot");
    assert_eq!(s["mine"], true);
    assert_eq!(s["page_url"], "https://www.linkedin.com/company/fernway");
    assert_eq!(
        s["metrics"],
        json!({ "followers": 2000, "posts": 2, "perWeek": 1, "avgEng": 3.5, "engPer1k": 1.75, "formats": { "text": 2 } })
    );
    assert_eq!(
        s["posts"][1],
        json!({ "text": "Yo", "url": "https://li/2", "at": "2023-11-07T22:13:20.000Z", "format": "text", "likes": 2, "comments": 0, "shares": 0 })
    );
    assert_eq!(s["cost"], json!(0.014));
    // Read this month already: nothing to do. The page is known now, so finding it is free.
    let r = L::run_linkedin_research(
        &c,
        &co,
        LiOpts {
            why: "setup".into(),
            ..Default::default()
        },
    )
    .await
    .expect("run");
    assert_eq!(r["status"], "nothing");
    assert_eq!(
        L::find_linkedin_page(&c, &co, "rival.com", "me", false)
            .await
            .as_deref(),
        Some("https://www.linkedin.com/company/rival")
    );
    assert_eq!(
        ledger(&c, &co, "social.competitor_research").await[1].0,
        "settled",
        "a known page settles at 0 USD, as Node"
    );
    assert_eq!(
        L::li_snapshots(&c, &co).await.expect("snaps")["rows"]
            .as_array()
            .expect("test value")
            .len(),
        4
    );
    assert!(
        L::tick_linkedin_research_on(&c, "monthly", 9)
            .await
            .expect("tick")
            .is_empty()
    );

    // Nothing answers: the hold goes back and the run says failed.
    let dead = Comp {
        net: Arc::new(Fake {
            answer: Box::new(|_| Err("down".into())),
            calls: Mutex::new(vec![]),
        }),
        ..c.clone()
    };
    sqlx::query("delete from linkedin_snapshots")
        .execute(&c.db)
        .await
        .expect("clear");
    let r = L::run_linkedin_research(
        &dead,
        &co,
        LiOpts {
            why: "asked".into(),
            force: true,
            domains: Some(vec!["rival.com".into()]),
            ..Default::default()
        },
    )
    .await
    .expect("run");
    assert_eq!(
        r,
        json!({ "status": "failed", "pages": 0, "credits": 0, "usd": 0, "note": "" })
    );
    assert_eq!(
        ledger(&c, &co, "social.competitor_research").await[2].0,
        "refunded"
    );
}

/// The app's nameOfAd: headline, else hook, else the text; none for a blank ad or an unfilled template.
#[test]
fn an_ads_name() {
    use gtm_areas::competitors::research::name_of_ad;

    assert_eq!(
        name_of_ad(
            &json!({ "headline": null, "tags": { "hook": "  Stop  chasing\nrenewals " }, "body": "x" })
        ),
        Some("Stop chasing renewals".into())
    );
    assert_eq!(
        name_of_ad(&json!({ "headline": null, "body": "Read the guide" })),
        Some("Read the guide".into())
    );
    assert_eq!(
        name_of_ad(&json!({ "headline": "", "body": "Read the guide" })),
        None,
        "an empty headline isn't skipped, as ??"
    );
    assert_eq!(
        name_of_ad(&json!({ "headline": "Try {{product.name}} today" })),
        None
    );
    assert_eq!(
        name_of_ad(&json!({ "headline": null, "tags": null, "body": null })),
        None
    );
}
