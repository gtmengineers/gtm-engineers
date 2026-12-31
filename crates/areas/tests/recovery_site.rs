//! Recovery of the first-open site read after the app is quit mid-read, against real Postgres with page fetches and
//! the AI faked: the read is a saved job before it runs, its id still answers for its company after the restart (and
//! for no other), it carries on from the pages it had (none fetched again, only the AI asked), and one that's never
//! carried on says it stopped instead of reading forever.
use gtm_areas::b::site_first::{self as sf, AiFn, Deps, FetchFn, Fetched};
use gtm_areas::durable;
use gtm_db::testing::TempPg;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

const CO: &str = "00000000-0000-4000-8000-0000000000e1";
const CO2: &str = "00000000-0000-4000-8000-0000000000e2";

fn site() -> HashMap<String, String> {
    let page = |body: &str| format!("<html><body><nav>Menu</nav>{body}</body></html>");
    let mut m = HashMap::new();
    m.insert(
        "https://fernway.com/".into(),
        r##"<html><head><title>Fernway | Contract software</title></head>
        <body><h1>Contracts without the chase</h1><p>Fernway helps legal teams close contracts faster.</p>
        <a href="/about">About</a><a href="/pricing">Pricing</a><a href="/customers">Customers</a><a href="/vs/ironclad">vs Ironclad</a></body></html>"##
            .into(),
    );
    m.insert(
        "https://fernway.com/about".into(),
        page("<p>We are a team in Austin.</p>"),
    );
    m.insert(
        "https://fernway.com/pricing".into(),
        page("<p>Starter $49 a month</p>"),
    );
    m.insert(
        "https://fernway.com/customers".into(),
        page("<p>400 legal teams</p>"),
    );
    m.insert(
        "https://fernway.com/vs/ironclad".into(),
        page("<p>Fernway vs Ironclad: simpler and cheaper.</p>"),
    );
    m
}

fn fetcher(count: Arc<AtomicUsize>) -> FetchFn {
    let pages = site();
    Arc::new(move |url: String| {
        count.fetch_add(1, Ordering::SeqCst);
        let hit = pages.get(&url).cloned();
        Box::pin(async move {
            hit.map(|html| Fetched {
                url,
                html,
                refused: false,
            })
        })
    })
}

fn answer() -> String {
    json!({
        "sell": "Contract software for legal teams",
        "buyers": [{ "name": "Legal ops", "titles": ["General Counsel"], "size": "50-500 employees", "industry": "SaaS" }],
        "proof": ["400 legal teams"],
        "competitors": [{ "name": "Ironclad", "site": "ironclad.com", "guess": false }],
        "tone": "Plain and calm",
        "topics": ["Contract risk"],
        "keywords": ["contract management software"],
        "market": "United States",
        "sources": { "sell": "/", "competitors": "/vs/ironclad" },
    })
    .to_string()
}

async fn view_until(db: &sqlx::PgPool, id: &str, done: impl Fn(&Value) -> bool) -> Value {
    for _ in 0..400 {
        if let Ok(v) = sf::view(db, CO, id).await
            && done(&v)
        {
            return v;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    panic!(
        "the read {id} never got there: {:?}",
        sf::view(db, CO, id).await
    );
}

#[tokio::test]
async fn recovery_first_read_resumes_from_saved_pages_after_restart() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    for (id, name) in [(CO, "Fernway"), (CO2, "Other")] {
        sqlx::query("insert into workspaces (id, name) values ($1::uuid, $2)")
            .bind(id)
            .bind(name)
            .execute(&db)
            .await
            .expect("workspace");
    }
    let fetches = Arc::new(AtomicUsize::new(0));
    // An AI that never answers: the app is quit while it sums the site up.
    let hang: AiFn = Arc::new(|_s: String, _p: String| Box::pin(futures::future::pending()));
    let id = sf::start(
        db.clone(),
        CO,
        "fernway.com",
        Deps {
            fetch: fetcher(fetches.clone()),
            ai: Some(hang),
        },
    )
    .await
    .expect("start");
    view_until(&db, &id, |v| v["progress"]["phase"] == "thinking").await;
    // The screen says so a moment before the pages are saved: wait for the saved row, which is what a restart finds.
    let mut kept = false;
    for _ in 0..200 {
        kept = sqlx::query_scalar(
            "select coalesce(progress ? 'ready', false) from durable_jobs where id = $1",
        )
        .bind(&id)
        .fetch_one(&db)
        .await
        .expect("saved");
        if kept {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    assert!(kept, "the pages were never saved");
    let fetched = fetches.load(Ordering::SeqCst);
    assert!(fetched >= 5, "{fetched}");

    // The restart: this process is gone and the saved row is all that's left (nobody has beaten it for 4 minutes).
    let copy = "sr-restarted0001";
    let saved = sqlx::query("insert into durable_jobs (id, kind, owner, state, input, progress, beat, started_at) select $2, kind, owner, state, input, progress, now() - interval '4 minutes', started_at from durable_jobs where id = $1")
        .bind(&id)
        .bind(copy)
        .execute(&db)
        .await
        .expect("copy")
        .rows_affected();
    assert_eq!(
        saved, 1,
        "the read is a saved job before it runs, not only in memory"
    );

    // A second one the app never came back to for a month.
    let old = "sr-abandoned0001";
    sqlx::query("insert into durable_jobs (id, kind, owner, state, input, progress, beat, started_at) select $2, kind, owner, state, input, progress, now() - interval '31 days', now() - interval '31 days' from durable_jobs where id = $1")
        .bind(&id)
        .bind(old)
        .execute(&db)
        .await
        .expect("old");
    // Its id still answers for its company, and for no other.
    let v = sf::view(&db, CO, copy).await.expect("still there");
    assert_eq!(v["state"], "reading", "{v}");
    assert!(sf::view(&db, CO2, copy).await.is_err(), "another company's");

    // The worker carries it on: the AI is asked, no page fetched again.
    let asked = Arc::new(AtomicUsize::new(0));
    let (f, a) = (fetches.clone(), asked.clone());
    durable::define(
        sf::JOB,
        sf::runner(
            db.clone(),
            Arc::new(move |_db, _co, _user| {
                let (f, a) = (f.clone(), a.clone());
                Box::pin(async move {
                    let ai: AiFn = Arc::new(move |_s: String, _p: String| {
                        a.fetch_add(1, Ordering::SeqCst);
                        Box::pin(async { Ok(answer()) })
                    });
                    Deps {
                        fetch: fetcher(f),
                        ai: Some(ai),
                    }
                })
            }),
        ),
    );
    assert_eq!(durable::resume(&db).await.expect("resume"), 1);
    let v = view_until(&db, copy, |v| v["state"] != "reading").await;
    assert_eq!(v["state"], "done", "{v}");
    assert_eq!(v["facts"]["competitors"][0]["name"], "Ironclad", "{v}");
    assert_eq!(
        fetches.load(Ordering::SeqCst),
        fetched,
        "no page read again"
    );
    assert_eq!(asked.load(Ordering::SeqCst), 1);
    // The abandoned one says it stopped, instead of reading for good.
    let v = sf::view(&db, CO, old).await.expect("old");
    assert_eq!(v["state"], "failed", "{v}");
    assert_eq!(v["error"], durable::STOPPED, "{v}");
}
