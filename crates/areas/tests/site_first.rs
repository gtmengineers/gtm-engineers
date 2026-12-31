//! The first run's site read and the one company profile, against real Postgres with page fetches and the AI faked:
//! pages picked and read with plain-words lines, partial reads, no AI, a retry after the AI failed that reuses the
//! pages, confirming into both copies of the profile, the person's edits surviving a re-read, and every reader of
//! Search's copy falling back to set-up's.
use gtm_areas::b::search_act as engine;
use gtm_areas::b::site_first::{self as sf, AiFn, Deps, FetchFn, Fetched};
use gtm_areas::b::{ViewQuery, profile};
use gtm_db::testing::TempPg;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const CO: &str = "00000000-0000-4000-8000-0000000000f1";
const CO2: &str = "00000000-0000-4000-8000-0000000000f2";

fn site() -> HashMap<String, String> {
    let page = |body: &str| format!("<html><body><nav>Menu</nav>{body}</body></html>");
    let mut m = HashMap::new();
    m.insert(
        "https://fernway.com/".into(),
        r##"<html><head><title>Fernway | Contract software</title><meta name="theme-color" content="#123456"><link rel="icon" href="/i.png"></head>
        <body><h1>Contracts without the chase</h1><p>Fernway helps legal teams close contracts faster.</p>
        <img src="/l/acme.png" alt="Acme logo"><img src="/l/beta.png" alt="Beta logo"><img src="/l/gamma.png" class="customer-logo">
        <a href="/about">About</a><a href="/pricing">Pricing</a><a href="/customers">Customers</a><a href="/vs/ironclad">vs Ironclad</a>
        <a href="/blog">Blog</a><a href="/product">Product</a><a href="/privacy">Privacy</a></body></html>"##
            .into(),
    );
    m.insert(
        "https://fernway.com/about".into(),
        page("<p>We are a team in Austin.</p>"),
    );
    m.insert(
        "https://fernway.com/pricing".into(),
        page("<p>Starter $49 a month</p><p>Team $199 a month</p>"),
    );
    m.insert(
        "https://fernway.com/customers".into(),
        page(r#"<p>400 legal teams</p><a href="/customers/acme">Acme</a><a href="/customers/beta">Beta</a>"#),
    );
    m.insert(
        "https://fernway.com/vs/ironclad".into(),
        page("<p>Fernway vs Ironclad: simpler and cheaper.</p>"),
    );
    m.insert(
        "https://fernway.com/blog".into(),
        page(r#"<a href="/blog/contract-risk-101">Contract risk 101</a><a href="/blog/redlines">Redlines</a><a href="/blog/old-one">Old</a>"#),
    );
    m.insert(
        "https://fernway.com/blog/contract-risk-101".into(),
        page("<h1>Contract risk 101</h1><p>How to spot risk.</p>"),
    );
    m.insert(
        "https://fernway.com/blog/redlines".into(),
        page("<h1>Faster redlines</h1><p>Redline tips.</p>"),
    );
    m
}

fn fetcher(pages: HashMap<String, String>, count: Arc<AtomicUsize>) -> FetchFn {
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

fn answer(sell: &str) -> String {
    json!({
        "sell": sell,
        "buyers": [{ "name": "Legal ops", "titles": ["General Counsel", "Legal Ops Manager"], "size": "50-500 employees", "industry": "SaaS" }],
        "proof": ["400 legal teams", "Acme closes 3x faster"],
        "competitors": [{ "name": "Ironclad", "site": "ironclad.com", "guess": false }, { "name": "DocuSign", "site": "docusign.com", "guess": false }],
        "tone": "Plain and calm",
        "topics": ["Contract risk", "Legal ops", "Redlining", "AI in legal"],
        "keywords": ["contract management software", "clm for startups", "contract approval workflow", "redline tool", "contract tracking"],
        "market": "United States",
        "sources": { "sell": "/", "proof": "/customers", "competitors": "/vs/ironclad", "tone": "/nowhere" },
    })
    .to_string()
}

/// An AI that answers with `text`, or fails with it when `fail` is set; counts its turns.
fn ai(text: String, fail: bool, turns: Arc<AtomicUsize>, prompts: Arc<Mutex<Vec<String>>>) -> AiFn {
    Arc::new(move |_system: String, prompt: String| {
        turns.fetch_add(1, Ordering::SeqCst);
        prompts.lock().expect("lock").push(prompt);
        let t = text.clone();
        Box::pin(async move { if fail { Err(t) } else { Ok(t) } })
    })
}

async fn wait(db: &sqlx::PgPool, co: &str, id: &str) -> Value {
    for _ in 0..200 {
        let v = sf::view(db, co, id).await.expect("view");
        if v["state"] != "reading" {
            return v;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    panic!("the read never finished");
}

fn has(lines: &Value, want: &str) -> bool {
    lines
        .as_array()
        .into_iter()
        .flatten()
        .any(|l| l.as_str().is_some_and(|l| l.contains(want)))
}

async fn search_doc(db: &sqlx::PgPool, co: &str) -> Value {
    sqlx::query_scalar::<_, Value>(
        "select doc from company_state where company_id = $1 and key = 'search'",
    )
    .bind(co)
    .fetch_optional(db)
    .await
    .expect("doc")
    .unwrap_or(Value::Null)
}

/// What `frame.confirmProfile` does: set-up's copy, then Search's through its own step.
async fn confirm(db: &sqlx::PgPool, co: &str, facts: &Value) -> Vec<String> {
    let edited = profile::confirm_a(db, co, facts, &[])
        .await
        .expect("confirm");
    let mut s = engine::with_initial(&search_doc(db, co).await);
    let mut e = engine::Cx::new(
        chrono::Utc::now().timestamp_millis(),
        engine::local_zone,
        None,
    );
    profile::apply_to_search(&mut e, &mut s, facts).expect("apply");
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'search', $2) on conflict (company_id, key) do update set doc = excluded.doc")
        .bind(co)
        .bind(&s)
        .execute(db)
        .await
        .expect("save");
    edited
}

#[tokio::test]
async fn first_run_read_confirm_and_fallbacks() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    for (id, name) in [(CO, "Fernway"), (CO2, "Oldway")] {
        sqlx::query("insert into workspaces (id, name) values ($1::uuid, $2)")
            .bind(id)
            .bind(name)
            .execute(&db)
            .await
            .expect("workspace");
    }
    let fetches = Arc::new(AtomicUsize::new(0));
    let turns = Arc::new(AtomicUsize::new(0));
    let prompts = Arc::new(Mutex::new(vec![]));

    // ---- no AI: fails at once with the set-up words, nothing fetched ----
    let id = sf::start(
        db.clone(),
        CO,
        "fernway.com",
        Deps {
            fetch: fetcher(site(), fetches.clone()),
            ai: None,
        },
    )
    .await
    .expect("start");
    let v = wait(&db, CO, &id).await;
    assert_eq!(v["state"], "failed");
    assert_eq!(v["error"], gtm_areas::b::ai::NO_AI);
    assert_eq!(fetches.load(Ordering::SeqCst), 0);
    assert!(
        sf::start(
            db.clone(),
            CO,
            "localhost",
            Deps {
                fetch: fetcher(site(), fetches.clone()),
                ai: None
            }
        )
        .await
        .is_err()
    );

    // ---- the AI hits its limit: failed with its words, the pages kept ----
    let deps = |text: String, fail: bool| Deps {
        fetch: fetcher(site(), fetches.clone()),
        ai: Some(ai(text, fail, turns.clone(), prompts.clone())),
    };
    let id = sf::start(
        db.clone(),
        CO,
        "https://fernway.com",
        deps("Claude Code hit its limit".into(), true),
    )
    .await
    .expect("start");
    let v = wait(&db, CO, &id).await;
    assert_eq!(v["state"], "failed");
    assert!(
        v["error"]
            .as_str()
            .unwrap_or("")
            .starts_with("Claude Code hit its limit"),
        "{v}"
    );
    let lines = v["lines"].clone();
    for want in [
        "Opening fernway.com",
        "Found 7 pages on fernway.com",
        "wouldn't open.",
        "/product",
        "Found your pricing, from $49",
        "Found 2 customer stories",
        "Found a comparison page",
        "2 blog posts",
        "“Contract risk 101”",
        "“Faster redlines”",
    ] {
        assert!(has(&lines, want), "{want} in {lines}");
    }
    // Logos with no customers heading are not claimed as customers.
    assert!(!has(&lines, "customer logos"), "{lines}");
    // The screen's progress: every page read, by kind.
    let pr = &v["progress"];
    assert_eq!(pr["read"], 8, "{pr}");
    assert!(
        pr["pages"].as_array().is_some_and(|a| a
            .iter()
            .any(|p| p["path"] == "/vs/ironclad" && p["kind"] == "compare")),
        "{pr}"
    );
    assert!(!has(&lines, "/privacy"));
    let fetched = fetches.load(Ordering::SeqCst);
    let prompt = prompts.lock().expect("lock")[0].clone();
    assert!(
        prompt.contains("=== /pricing (pricing)") && prompt.contains("Starter $49"),
        "{prompt}"
    );
    assert!(!prompt.contains("Menu"), "menus are dropped");

    // ---- retried: the kept pages, only the AI asked again ----
    let id = sf::start(
        db.clone(),
        CO,
        "fernway.com",
        deps(answer("Contract software for legal teams"), false),
    )
    .await
    .expect("start");
    let v = wait(&db, CO, &id).await;
    assert_eq!(v["state"], "done", "{v}");
    assert_eq!(
        fetches.load(Ordering::SeqCst),
        fetched,
        "no page fetched again"
    );
    assert!(has(&v["lines"], "Using the 8 pages read a moment ago"));
    assert!(has(
        &v["lines"],
        "You write about contract risk and legal ops"
    ));
    let f = &v["facts"];
    assert_eq!(f["sell"], "Contract software for legal teams");
    assert_eq!(f["name"], "Fernway");
    assert_eq!(f["site"], "fernway.com");
    assert_eq!(f["colour"], "#123456");
    assert_eq!(f["logo"], "https://fernway.com/i.png");
    assert_eq!(
        f["competitors"][0],
        json!({ "name": "Ironclad", "site": "ironclad.com", "guess": false })
    );
    assert_eq!(
        f["competitors"][1]["guess"], true,
        "not on a comparison page: a guess"
    );
    assert_eq!(
        f["sources"],
        json!({ "sell": "/", "proof": "/customers", "competitors": "/vs/ironclad" })
    );
    assert_eq!(f["edited"], json!([]));
    // A reload shows the finished read.
    let again = sf::view(&db, CO, "").await.expect("view");
    assert_eq!(again["id"], json!(id));
    assert_eq!(again["facts"]["sell"], f["sell"]);

    // ---- confirm, with the pitch changed by the person: both copies written ----
    let mut mine = f.clone();
    mine["sell"] = json!("Contract software for in-house legal");
    let edited = confirm(&db, CO, &mine).await;
    assert_eq!(edited, vec!["sell".to_owned()]);
    let a = profile::load_a(&db, CO).await;
    assert_eq!(a.company["pitch"], "Contract software for in-house legal");
    assert_eq!(a.company["tone"], "Plain and calm");
    assert_eq!(a.company["keywords"].as_array().map(Vec::len), Some(5));
    assert_eq!(a.icps[0]["titles"], "General Counsel, Legal Ops Manager");
    assert_eq!(a.competitors.len(), 2);
    assert_eq!(a.competitors[1]["guess"], true);
    assert_eq!(a.brand["voice"], "Plain and calm");
    assert_eq!(a.brand["colours"], json!(["#123456"]));
    // What you sell: the read's offer, as Company brain's first product (it was left empty).
    assert_eq!(a.products.len(), 1, "{:?}", a.products);
    assert_eq!(a.products[0]["name"], "Fernway");
    assert_eq!(
        a.products[0]["line"],
        "Contract software for in-house legal"
    );
    assert_eq!(
        a.offerings(),
        vec!["Contract software for in-house legal".to_owned()]
    );
    assert!(
        a.buyers_text()
            .starts_with("General Counsel, Legal Ops Manager")
    );
    let doc = search_doc(&db, CO).await;
    assert_eq!(
        doc["context"]["pitch"],
        "Contract software for in-house legal"
    );
    assert_eq!(
        doc["context"]["offerings"],
        json!(["Contract software for in-house legal"])
    );
    assert_eq!(doc["context"]["company"], "Fernway");
    assert_eq!(doc["context"]["country"], "United States");
    assert_eq!(doc["context"]["voice"], "Plain and calm");
    assert_eq!(doc["competitors"].as_array().map(Vec::len), Some(2));
    assert_eq!(doc["topics"].as_array().map(Vec::len), Some(4));
    assert_eq!(doc["onboard"]["icps"][0]["employees_max"], 500);
    let topics: Value =
        sqlx::query_scalar("select doc->'topics' from pr_settings where company_id = $1")
            .bind(CO)
            .fetch_one(&db)
            .await
            .expect("pr topics");
    assert_eq!(topics.as_array().map(Vec::len), Some(4));
    let ws: String = sqlx::query_scalar("select domain from workspaces where id = $1::uuid")
        .bind(CO)
        .fetch_one(&db)
        .await
        .expect("ws");
    assert_eq!(ws, "fernway.com");

    // ---- a re-read keeps the person's pitch ----
    let id = sf::start(
        db.clone(),
        CO,
        "fernway.com",
        deps(answer("Something the site says now"), false),
    )
    .await
    .expect("start");
    let v = wait(&db, CO, &id).await;
    assert_eq!(v["state"], "done");
    assert_eq!(v["facts"]["sell"], "Contract software for in-house legal");
    assert_eq!(v["facts"]["edited"], json!(["sell"]));
    confirm(&db, CO, &v["facts"]).await;
    assert_eq!(
        profile::load_a(&db, CO).await.company["pitch"],
        "Contract software for in-house legal"
    );

    // ---- a company set up the old way (set-up records only): every reader sees it ----
    profile::confirm_a(&db, CO2, &json!({
        "sell": "Payroll for restaurants", "market": "Canada", "tone": "Warm",
        "buyers": [{ "name": "Owners", "titles": ["Owner", "General Manager"], "industry": "Restaurants" }],
        "competitors": [{ "name": "Gusto", "site": "gusto.com" }], "topics": ["Tips and wages"], "site": "oldway.com", "name": "Oldway",
    }), &[]).await.expect("old way");
    assert!(
        search_doc(&db, CO2).await.is_null(),
        "Search's copy is empty"
    );
    // A near-white brand colour saved before (a page background) is replaced by the read's real one; a near-white
    // read colour is never saved.
    sqlx::query("update wh.records set doc = jsonb_set(doc, '{value,colours}', '[\"#f7f9fc\"]') where company_id::text = $1 and kind = 'frame.BRAND'")
        .bind(CO2)
        .execute(&db)
        .await
        .expect("old colour");
    let again = json!({ "sell": "Payroll for restaurants", "market": "Canada", "tone": "Warm", "colour": "#ffffff",
        "buyers": [{ "name": "Owners", "titles": ["Owner", "General Manager"], "industry": "Restaurants" }],
        "competitors": [{ "name": "Gusto", "site": "gusto.com" }], "topics": ["Tips and wages"], "site": "oldway.com", "name": "Oldway" });
    profile::confirm_a(&db, CO2, &again, &[])
        .await
        .expect("again");
    assert_eq!(
        profile::load_a(&db, CO2).await.brand["colours"],
        json!(["#f7f9fc"]),
        "white never replaces"
    );
    let mut real = again.clone();
    real["colour"] = json!("#1667c4");
    profile::confirm_a(&db, CO2, &real, &[])
        .await
        .expect("real colour");
    assert_eq!(
        profile::load_a(&db, CO2).await.brand["colours"],
        json!(["#1667c4"])
    );
    let w = gtm_areas::b::search::workspace(&db, CO2, &ViewQuery::default())
        .await
        .expect("workspace");
    let ctx = &w["summary"]["context"];
    assert_eq!(ctx["pitch"], "Payroll for restaurants", "{w}");
    assert_eq!(ctx["country"], "Canada");
    assert_eq!(w["summary"]["competitors"][0]["domain"], "gusto.com");
    let pr = gtm_areas::pr::Pr::from_env(db.clone());
    let p = gtm_areas::pr::settings::profile_for(&pr, CO2)
        .await
        .expect("pr profile");
    assert_eq!(p.offerings, vec!["Payroll for restaurants".to_owned()]);
    assert_eq!(p.competitors[0].domain, "gusto.com");
    assert!(
        p.topics.contains(&"Tips and wages".to_owned()),
        "{:?}",
        p.topics
    );
    let comp = gtm_areas::competitors::net::Comp::from_env(db.clone());
    let (domains, brand, site) = gtm_areas::competitors::research::domains_of(&comp, CO2)
        .await
        .expect("domains");
    assert_eq!(
        (domains, brand.as_str(), site.as_str()),
        (vec!["gusto.com".to_owned()], "Oldway", "oldway.com")
    );
    let g = gtm_areas::gads::Gads::from_env(db.clone());
    let inputs = g.defaults(CO2).await.expect("gads defaults");
    assert_eq!(inputs.site, "oldway.com");
    assert_eq!(inputs.competitors, vec!["gusto.com".to_owned()]);
    gtm_areas::outbound::icps::ensure_icps(&db, CO2)
        .await
        .expect("icps");
    let icp: (String, Value) =
        sqlx::query_as("select name, fields from outbound_icps where workspace_id = $1::uuid")
            .bind(CO2)
            .fetch_one(&db)
            .await
            .expect("icp");
    assert_eq!(icp.0, "Owners");
    assert_eq!(icp.1["titles"], json!(["Owner", "General Manager"]));
    assert_eq!(icp.1["industries"], json!(["Restaurants"]));
    assert_eq!(icp.1["offer"], "Payroll for restaurants");
}

/// A site that is up but blocks apps: said so, never "check the address".
#[tokio::test]
async fn a_site_that_turns_us_away_is_said_so() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'Fernway')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("workspace");
    let fetch: FetchFn = Arc::new(|url: String| {
        Box::pin(async move {
            Some(Fetched {
                url,
                html: String::new(),
                refused: true,
            })
        })
    });
    let none = Arc::new(AtomicUsize::new(0));
    let deps = Deps {
        fetch,
        ai: Some(ai(String::new(), false, none.clone(), Arc::default())),
    };
    let id = sf::start(db.clone(), CO, "fernway.com", deps)
        .await
        .expect("start");
    let v = wait(&db, CO, &id).await;
    let e = v["error"].as_str().unwrap_or("").to_owned();
    assert!(
        e.contains("bot protection") && !e.contains("check the address"),
        "{v}"
    );
    assert_eq!(none.load(Ordering::SeqCst), 0, "no AI asked about nothing");
}
