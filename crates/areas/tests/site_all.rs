//! Every page a site lists is read, many
//! at a time so 95 pages take seconds; above 1,000 pages the first 1,000 are read now ("read 1,000 of N") and the rest
//! by a background job that resumes from what's left, shows on the same progress card, and is listed by `site_pages`.
use gtm_areas::b::site_first::{self as sf, AiFn, Deps, FetchFn, Fetched};
use gtm_areas::b::{site_pages, site_rest};
use gtm_db::testing::TempPg;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

const CO: &str = "00000000-0000-4000-8000-0000000000e5";

/// A site listing `n` pages (home included) in its sitemap; each page fetch takes `delay`.
fn site(n: usize, delay: Duration) -> FetchFn {
    let mut m: HashMap<String, String> = HashMap::new();
    let paths: Vec<String> = (1..n).map(|i| format!("/page-{i}")).collect();
    let locs: String = paths
        .iter()
        .map(|p| format!("<url><loc>https://bigco.com{p}</loc></url>"))
        .collect();
    m.insert(
        "https://bigco.com/sitemap.xml".into(),
        format!("<?xml version=\"1.0\"?><urlset>{locs}</urlset>"),
    );
    m.insert(
        "https://bigco.com/".into(),
        "<html><head><title>Bigco</title></head><body><h1>Bigco</h1><p>Contract software for legal teams.</p></body></html>".into(),
    );
    for p in &paths {
        m.insert(
            format!("https://bigco.com{p}"),
            format!("<html><head><title>Page {p}</title></head><body><h1>Page {p}</h1><p>What {p} says about Bigco.</p></body></html>"),
        );
    }
    let m = Arc::new(m);
    Arc::new(move |url: String| {
        let hit = m.get(&url).cloned();
        Box::pin(async move {
            if !delay.is_zero() && !url.ends_with(".xml") && !url.ends_with(".txt") {
                tokio::time::sleep(delay).await;
            }
            hit.map(|html| Fetched {
                url,
                html,
                refused: false,
            })
        })
    })
}

fn ai() -> AiFn {
    Arc::new(|_s: String, _p: String| {
        let a = json!({
            "sell": "Contract software", "buyers": [], "proof": [], "competitors": [], "tone": "Plain",
            "topics": [], "keywords": [], "market": "United States", "sources": {},
        });
        Box::pin(async move { Ok(a.to_string()) })
    })
}

async fn wait(db: &sqlx::PgPool, id: &str) -> Value {
    for _ in 0..2_400 {
        let v = sf::view(db, CO, id).await.expect("view");
        if v["state"] != "reading" {
            return v;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the read never finished");
}

async fn db() -> Option<(TempPg, sqlx::PgPool)> {
    let pg = TempPg::start().await?;
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'Bigco')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("ws");
    Some((pg, db))
}

#[tokio::test]
async fn reads_all_95_listed_pages_in_seconds() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    // 95 pages listed, each taking half a second to open (a slow site).
    let started = Instant::now();
    let id = sf::start(
        db.clone(),
        CO,
        "bigco.com",
        Deps {
            fetch: site(95, Duration::from_millis(500)),
            ai: Some(ai()),
        },
    )
    .await
    .expect("start");
    let v = wait(&db, &id).await;
    let took = started.elapsed();
    assert_eq!(v["state"], "done", "{v}");
    let pr = &v["progress"];
    assert_eq!(pr["found"], 95, "{pr}");
    assert_eq!(pr["read"], 95, "every listed page read, not 61: {pr}");
    assert!(pr.get("rest").is_none(), "nothing left for later: {pr}");
    assert_eq!(v["facts"]["pagesRead"].as_array().map(Vec::len), Some(95));
    assert_eq!(site_pages::list(&db, CO).await.len(), 95);
    // 95 × 0.5 s one at a time would be 48 s; several at once keeps it to a few seconds.
    eprintln!("95 pages at 0.5 s each read in {:.1} s", took.as_secs_f64());
    assert!(took < Duration::from_secs(12), "took {took:?}");
    let jobs: i64 = sqlx::query_scalar("select count(*) from jobs where kind = 'site.readRest'")
        .fetch_one(&db)
        .await
        .expect("jobs");
    assert_eq!(jobs, 0, "no background read when every page was read");
}

#[tokio::test]
async fn above_1000_reads_1000_now_and_the_rest_in_a_job() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let fetch = site(1_205, Duration::ZERO);
    let id = sf::start(
        db.clone(),
        CO,
        "bigco.com",
        Deps {
            fetch: fetch.clone(),
            ai: Some(ai()),
        },
    )
    .await
    .expect("start");
    let v = wait(&db, &id).await;
    assert_eq!(v["state"], "done", "{v}");
    let pr = &v["progress"];
    assert_eq!(pr["found"], 1_205, "{pr}");
    // The home page and the first 1,000 listed now; 204 queued.
    assert_eq!(pr["read"], 1_001, "{pr}");
    assert_eq!(pr["rest"], 204, "{pr}");
    assert_eq!(pr["restState"], "queued", "{pr}");
    let lines = v["lines"].to_string();
    assert!(
        lines.contains("Read 1,001 of 1,205 · reading the other 204 in the background"),
        "{lines}"
    );

    // A job that survives restarts: a queued row in jobs (the runner picks it up after a restart too).
    let (kind, state): (String, String) =
        sqlx::query_as("select kind, state from jobs where company_id::text = $1")
            .bind(CO)
            .fetch_one(&db)
            .await
            .expect("job");
    assert_eq!((kind.as_str(), state.as_str()), ("site.readRest", "queued"));

    // site_pages lists what's still unread, so "read the rest" can find it.
    let sp = site_pages::site_pages(&db, CO).await.expect("site_pages");
    assert_eq!(sp["pages"], 1_001, "{sp}");
    assert_eq!(sp["unread"], 204, "{sp}");
    assert!(
        sp["unreadList"]
            .as_str()
            .unwrap_or("")
            .contains("/page-1001"),
        "{sp}"
    );

    // The job reads the rest; the same card then shows every page read and says so.
    let note = site_rest::run(&db, CO, &fetch).await.expect("run");
    assert_eq!(note, "Read the other 204 pages of bigco.com");
    let v = sf::view(&db, CO, &id).await.expect("view");
    let pr = &v["progress"];
    assert_eq!(pr["read"], 1_205, "{pr}");
    assert_eq!(pr["rest"], 0, "{pr}");
    assert_eq!(pr["restState"], "done", "{pr}");
    assert!(
        v["lines"]
            .to_string()
            .contains("Read the other 204 pages in the background · 1,205 pages read in all"),
        "{v}"
    );
    assert_eq!(site_pages::list(&db, CO).await.len(), 1_205);
    let sp = site_pages::site_pages(&db, CO).await.expect("site_pages");
    assert!(sp.get("unread").is_none(), "{sp}");
    // Run again (a restart after it finished): nothing more to read, nothing read twice.
    let again = site_rest::run(&db, CO, &fetch).await.expect("again");
    assert_eq!(again, "Read the other 204 pages of bigco.com");
    assert_eq!(site_pages::list(&db, CO).await.len(), 1_205);
}
