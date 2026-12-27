//! A structure run on a fake outside (no network, no paid call): sitemaps counted (robots-listed, guessed, an index
//! with a gzipped child), sample pages read free or by the page reader when blocked, rows saved, the hold settled at
//! the real cost or refunded when nothing was read, takeaways written (with the one retry) or waiting for the AI.
use gtm_areas::competitors::net::{BoxFut, Comp, DataCall, DataResponse, Fetched, Net};
use gtm_areas::competitors::structure::{self as S, RunOpts};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::Write;
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq)]
enum Ai {
    BadThenGood,
    Off,
}
struct Fake {
    pages: HashMap<String, (String, Vec<u8>)>,
    ai: Mutex<Ai>,
    data: Mutex<Vec<DataCall>>,
    prompts: Mutex<Vec<String>>,
}
impl Net for Fake {
    fn fetch<'a>(&'a self, u: &'a str, _a: &'a str, _t: u64) -> BoxFut<'a, Option<Fetched>> {
        let r = self.pages.get(u).map(|(ct, b)| Fetched {
            status: 200,
            body: b.clone(),
            content_type: ct.clone(),
            url: u.to_owned(),
        });
        Box::pin(async move { r })
    }
    fn data_connected(&self, _company: &str) -> bool {
        true
    }
    fn data(&self, c: DataCall) -> BoxFut<'_, Result<DataResponse, String>> {
        let r = if c.endpoint == "treg.web.extract"
            && c.body["url"]
                .as_str()
                .unwrap_or("")
                .starts_with("https://blocked.com/")
        {
            Ok(DataResponse {
                status: 200,
                body: json!({ "output": { "pages": [{ "html": "<h1>Acme vs Rival</h1><p>Why teams pick Acme over Rival for contracts.</p><h2>Compare</h2><button>Get started</button>" }] } }),
                cost_usd: 0.004,
                call_id: None,
                treg_error: false,
                pending: false,
                served_by: None,
                metered: false,
            })
        } else {
            Err("down".into())
        };
        self.data.lock().expect("ok").push(c);
        Box::pin(async move { r })
    }
    fn write<'a>(
        &'a self,
        _u: &'a str,
        _c: &'a str,
        p: &'a str,
        _s: Option<&'a str>,
        _t: u64,
    ) -> BoxFut<'a, Result<String, gtm_ai::Error>> {
        let ai = *self.ai.lock().expect("ok");
        let mut prompts = self.prompts.lock().expect("ok");
        prompts.push(p.to_owned());
        let r = match ai {
            Ai::Off => Err(gtm_ai::Error { message: "Claude isn't connected".into(), not_connected: true }),
            Ai::BadThenGood if prompts.len() % 2 == 1 => Ok("Sure! Here you go: not json".into()),
            Ai::BadThenGood => Ok(r#"```json
{"takeaways":[{"text":"Integration pages bring most of their traffic.","section":"/integrations/","action":"plan"},{"text":"Comparison pages.","section":"/vs/"}]}
```"#
                .into()),
        };
        Box::pin(async move { r })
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

fn xml(s: &str) -> (String, Vec<u8>) {
    ("application/xml".into(), s.as_bytes().to_vec())
}
fn html(s: &str) -> (String, Vec<u8>) {
    ("text/html; charset=utf-8".into(), s.as_bytes().to_vec())
}
fn urlset(urls: impl Iterator<Item = String>) -> String {
    format!(
        "<urlset>{}</urlset>",
        urls.map(|u| format!("<url><loc>{u}</loc><lastmod>2023-05-01</lastmod></url>"))
            .collect::<String>()
    )
}
fn gz(s: &str) -> Vec<u8> {
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(s.as_bytes()).expect("ok");
    e.finish().expect("ok")
}

fn fake() -> Fake {
    let mut p: HashMap<String, (String, Vec<u8>)> = HashMap::new();
    // Your own site: robots lists the sitemap.
    p.insert("https://fernway.com/robots.txt".into(), ("text/plain".into(), b"User-agent: *\nAllow: /\nSitemap: https://fernway.com/sm.xml\nSitemap: https://evil.com/x.xml".to_vec()));
    p.insert(
        "https://fernway.com/sm.xml".into(),
        xml(&urlset(
            [
                "https://fernway.com/".to_owned(),
                "https://fernway.com/integrations/app-1".into(),
                "https://fernway.com/pricing".into(),
            ]
            .into_iter(),
        )),
    );
    // rival.com: no robots, a guessed index with a gzipped child; a sample page read free.
    p.insert(
        "https://rival.com/sitemap.xml".into(),
        xml("<sitemapindex><sitemap><loc>https://rival.com/s1.xml.gz</loc></sitemap><sitemap><loc>https://rival.com/missing.xml</loc></sitemap></sitemapindex>"),
    );
    let s1 = urlset(
        (0..25)
            .map(|i| format!("https://rival.com/integrations/app-{i}"))
            .chain([
                "https://rival.com/pricing".into(),
                "https://rival.com/".into(),
            ]),
    );
    p.insert(
        "https://rival.com/s1.xml.gz".into(),
        ("application/octet-stream".into(), gz(&s1)),
    );
    let page = format!(
        "<html><body><main><h1>Rival + Salesforce</h1><p>Connect Salesforce to Rival in minutes, keep every record in sync.</p><h2>How it works</h2><ol><li>a</li><li>b</li></ol><a class=\"btn\" href=\"/signup\">Start free</a>{}</main></body></html>",
        "<p>filler text for length.</p>".repeat(30)
    );
    p.insert("https://rival.com/integrations/app-1".into(), html(&page));
    // blocked.com: robots-listed sitemap; its pages answer with a bot check, so the page reader reads one.
    p.insert(
        "https://blocked.com/robots.txt".into(),
        (
            "text/plain".into(),
            b"Sitemap: https://blocked.com/map.txt".to_vec(),
        ),
    );
    p.insert(
        "https://blocked.com/map.txt".into(),
        (
            "text/plain".into(),
            (0..22)
                .map(|i| format!("https://blocked.com/vs/rival-{i}\n"))
                .collect::<String>()
                .into_bytes(),
        ),
    );
    p.insert(
        "https://blocked.com/vs/rival-0".into(),
        html("<html>Just a moment...</html>"),
    );
    Fake {
        pages: p,
        ai: Mutex::new(Ai::BadThenGood),
        data: Mutex::new(vec![]),
        prompts: Mutex::new(vec![]),
    }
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
        .bind(json!({ "context": { "site": "https://www.fernway.com/", "company": "Fernway" }, "competitors": [
            { "domain": "rival.com" }, { "domain": "blocked.com" }, { "domain": "empty.com" }, { "domain": "off.com", "on": false }
        ] }))
        .execute(&db)
        .await
        .expect("doc");
    // Last month's research for rival.com (traffic per folder).
    sqlx::query(
        "insert into competitor_snapshots (company_id, market, domain, period, mine, metrics, keywords, pages, cost_usd, why, at)
         values ($1, 'United States', 'rival.com', '2026-11', false, $2, $3, '[]'::jsonb, 0, 'monthly', now())",
    )
    .bind(&co)
    .bind(json!({ "traffic": 1000 }))
    .bind(json!([{ "k": "salesforce integration", "url": "https://rival.com/integrations/app-1", "t": 600 }, { "k": "rival", "url": "https://rival.com/", "t": 300, "brand": true }]))
    .execute(&db)
    .await
    .expect("snap");
    let fake = Arc::new(fake());
    let c = Comp {
        db,
        net: fake.clone(),
        credits: Default::default(),
        files: gtm_files::Store {
            r2: None,
            local: std::env::temp_dir().join("gtm-structure-test"),
            production: false,
        },
        app_url: "http://localhost:3300".into(),
    };
    Some((pg, c, fake, co))
}

async fn ledger(c: &Comp, co: &str) -> Vec<(String, f64, f64)> {
    sqlx::query_as("select status, usd_cost::float8, units::float8 from ledger where company_id::text = $1 and action_key = $2 order by at")
        .bind(co)
        .bind(S::ACTION)
        .fetch_all(&c.db)
        .await
        .expect("ledger")
}
async fn rows(c: &Comp, co: &str) -> Vec<(String, bool, String, f64, Value, Option<Value>)> {
    sqlx::query_as("select domain, mine, take_status, cost_usd::float8, outlines, takeaways from competitor_structure where company_id = $1 order by domain")
        .bind(co)
        .fetch_all(&c.db)
        .await
        .expect("rows")
}

#[tokio::test]
async fn run_saves_settles_and_writes_takeaways() {
    let Some((_pg, c, fake, co)) = setup().await else {
        return;
    };
    let r = S::run_structure(
        &c,
        &co,
        RunOpts {
            why: "asked".into(),
            user_id: Some("u1".into()),
            ..Default::default()
        },
    )
    .await
    .expect("run");
    assert_eq!(
        r,
        json!({ "status": "done", "sites": 2, "usd": 0.004, "note": "2 competitors · 2 sample pages" })
    );
    // One paid read, only for the blocked site, keyed by page and month.
    let calls = fake
        .data
        .lock()
        .expect("ok")
        .iter()
        .map(|d| (d.endpoint.clone(), d.key.clone(), d.max_usd))
        .collect::<Vec<_>>();
    assert_eq!(
        calls,
        vec![(
            "treg.web.extract".to_owned(),
            format!(
                "structure:https://blocked.com/vs/rival-0:{}",
                gtm_areas::competitors::net::period()
            ),
            0.006
        )]
    );
    // Each takeaway prompt was retried once after a reply that wasn't JSON.
    let prompts = fake.prompts.lock().expect("ok").clone();
    assert_eq!(prompts.len(), 4);
    assert!(prompts[1].contains(
        "Your last reply wasn't valid JSON in that shape (no JSON object in the reply)."
    ));
    assert!(prompts[0].starts_with("Fernway want to learn"));

    let saved = rows(&c, &co).await;
    let by: HashMap<&str, _> = saved.iter().map(|r| (r.0.as_str(), r)).collect();
    assert_eq!(saved.len(), 4, "{saved:?}");
    assert!(by["fernway.com"].1 && by["fernway.com"].2 == "none");
    assert_eq!(by["empty.com"].2, "none");
    assert_eq!(
        (by["blocked.com"].2.as_str(), by["blocked.com"].3),
        ("done", 0.004)
    );
    assert_eq!(
        (by["rival.com"].2.as_str(), by["rival.com"].3),
        ("done", 0.0)
    );
    assert_eq!(
        by["rival.com"].4["/integrations/"]["blocks"][0],
        json!({ "tag": "H1", "text": "Rival + Salesforce", "note": "" })
    );
    assert_eq!(
        by["blocked.com"].4["/vs/"]["blocks"][0]["text"],
        "Acme vs Rival"
    );
    let t = by["rival.com"].5.clone().expect("takeaways");
    assert_eq!(
        t[0],
        json!({ "text": "Integration pages bring most of their traffic.", "section": "/integrations/", "kind": "integrations", "keywords": ["salesforce integration"] })
    );

    assert_eq!(
        ledger(&c, &co).await,
        vec![("settled".to_owned(), 0.004, 3.0)]
    );

    // What the screen gets: your site, then competitors on the list by traffic, with your numbers beside.
    let all = S::structures(&c, &co).await.expect("structures");
    assert_eq!(all["period"], json!(gtm_areas::competitors::net::period()));
    assert_eq!(all["mine"]["domain"], "fernway.com");
    assert_eq!(all["mine"]["slugs"], json!(["app-1", "pricing"]));
    let sites: Vec<&str> = all["sites"]
        .as_array()
        .expect("ok")
        .iter()
        .map(|s| s["domain"].as_str().expect("ok"))
        .collect();
    assert_eq!(sites[0], "rival.com");
    assert_eq!(sites.len(), 3);
    let rival = &all["sites"][0];
    assert_eq!(rival["traffic"], 1000);
    assert_eq!(
        rival["files"],
        json!({ "read": 3, "total": 3, "capped": false })
    );
    assert_eq!(rival["folders"][0]["path"], "/integrations/");
    assert_eq!(rival["folders"][0]["you"], 1);
    assert_eq!(rival["you"]["pages"], 3);
    assert_eq!(rival["takeawayStatus"], "done");
    assert_eq!(rival["patterns"][0]["shape"], "/integrations/{app}");

    // Nothing new this month: free, nothing done.
    let again = S::run_structure(
        &c,
        &co,
        RunOpts {
            why: "monthly".into(),
            ..Default::default()
        },
    )
    .await
    .expect("again");
    assert_eq!(
        again,
        json!({ "status": "nothing", "sites": 0, "usd": 0, "note": "" })
    );
    assert_eq!(
        S::after_research(&c, &co, "monthly", None)
            .await
            .expect("after"),
        Some(again)
    );

    // Rewrite with the AI signed out: waiting for it.
    *fake.ai.lock().expect("ok") = Ai::Off;
    assert_eq!(
        S::rewrite_takeaways(&c, &co, "https://www.rival.com/", "u1")
            .await
            .expect("rewrite"),
        "waiting_ai"
    );
    assert_eq!(
        rows(&c, &co)
            .await
            .iter()
            .find(|r| r.0 == "rival.com")
            .expect("ok")
            .2,
        "waiting_ai"
    );
    assert_eq!(
        S::rewrite_takeaways(&c, &co, "nowhere.com", "u1")
            .await
            .expect("none"),
        "none"
    );

    // Forced on a site with nothing to read: the hold is refunded.
    let failed = S::run_structure(
        &c,
        &co,
        RunOpts {
            why: "asked".into(),
            domains: Some(vec!["https://empty.com".into(), "off.com".into()]),
            force: true,
            ..Default::default()
        },
    )
    .await
    .expect("forced");
    assert_eq!(
        failed,
        json!({ "status": "failed", "sites": 0, "usd": 0, "note": "", "error": "Couldn't read their sites this time." })
    );
    let l = ledger(&c, &co).await;
    assert_eq!((l[1].0.as_str(), l[1].2), ("refunded", 1.0));
}

#[tokio::test]
async fn no_site_or_doc_is_nothing() {
    let Some((_pg, c, _fake, co)) = setup().await else {
        return;
    };
    sqlx::query("update company_state set doc = '{\"competitors\":[{\"domain\":\"rival.com\"}]}'::jsonb where company_id = $1").bind(&co).execute(&c.db).await.expect("upd");
    let r = S::run_structure(&c, &co, RunOpts::default())
        .await
        .expect("run");
    assert_eq!(
        r,
        json!({ "status": "nothing", "sites": 0, "usd": 0, "note": "" })
    );
    assert_eq!(
        S::structures(&c, &co).await.expect("s"),
        json!({ "period": null, "mine": null, "sites": [] })
    );
    assert!(ledger(&c, &co).await.is_empty());
}
