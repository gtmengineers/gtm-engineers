//! outbound.find on a real Postgres with the data client's test doubles (no network). A live app never answers with
//! the recorded stand-in: a company with no data key is refused in plain words, nothing called and $0 spent; with one,
//! the rows are exactly what the people (or company) search returned, and the call and its spend are recorded. Only the
//! demo company outside a live app gets the stand-in.
use crate::api::actions::outbound_jobs::{FIND_NOT_SET_UP, find_with};
use gtm_areas::b::frame_company::{DEMO_COMPANY_ID, stand_in_ok};
use gtm_areas::b::outbound_data as od;
use gtm_areas::b::records::{self, Rec};
use gtm_providers::{HttpPolicy, Mode, Providers, Response};
use serde_json::{Value, json};

const CO: &str = "00000000-0000-4000-8000-0000000000c3";

fn response(body: Value, cost: f64) -> Response {
    Response {
        body,
        status: 200,
        cost_usd: cost,
        call_id: Some("fixture-call".into()),
        treg_error: false,
        pending: false,
        served_by: None,
        metered: false,
    }
}
/// The data client with fixed answers (no network).
fn client(people: Value, companies: Value) -> Providers {
    Providers::new(
        Mode::Mock,
        "invalid://no-network",
        None,
        HttpPolicy::default(),
    )
    .expect("mock client")
    .with_mock("treg.people.search", response(people, 0.05))
    .with_mock("treg.companies.search", response(companies, 0.03))
}
async fn count(db: &gtm_db::PgPool, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(db).await.expect(sql)
}
async fn spent(db: &gtm_db::PgPool) -> (i64, f64) {
    (
        count(db, "select count(*) from provider_calls").await,
        sqlx::query_scalar("select coalesce(sum(usd_cost), 0)::float8 from ledger")
            .fetch_one(db)
            .await
            .expect("ledger"),
    )
}
async fn found(db: &gtm_db::PgPool, co: &str) -> Vec<Value> {
    records::of_kind(db, co, "outbound.FOUND")
        .await
        .expect("found")
        .into_iter()
        .map(|r| r.doc["value"].clone())
        .collect()
}
async fn icp(db: &gtm_db::PgPool, co: &str) {
    records::put(
        db,
        co,
        "outbound",
        "outbound.ICPS",
        &[Rec {
            key: "i1".into(),
            doc: json!({ "value": { "id": "i1", "name": "Legal ops", "titles": "Head of Legal Ops, General Counsel",
                "industry": "Software", "size": "50–500 people", "where": "United States" } }),
            sort: 0,
        }],
        true,
    )
    .await
    .expect("icp");
}

#[test]
fn only_the_demo_company_outside_live_gets_a_stand_in() {
    assert!(stand_in_ok(DEMO_COMPANY_ID, false));
    assert!(!stand_in_ok(DEMO_COMPANY_ID, true));
    assert!(!stand_in_ok(CO, false));
    assert!(!stand_in_ok(CO, true));
}

#[tokio::test]
async fn live_find_never_makes_up_people_or_companies() {
    if std::env::var("TREG_TOKEN").is_ok_and(|t| !t.is_empty())
        || std::env::var("PROVIDER_MODE").as_deref() == Ok("mock")
        || std::env::var("APP_MODE").as_deref() == Ok("live")
    {
        eprintln!("skipped: this process has a server data key, runs on samples or is live");
        return;
    }
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    // As in the app: this database keeps the companies' spending.
    gtm_engine::spend::install(&db);
    sqlx::raw_sql(&format!(
        "insert into workspaces (id, name) values ('{CO}', 'Fernway'), ('{DEMO_COMPANY_ID}', 'Demo');"
    ))
    .execute(&db)
    .await
    .expect("seed");
    icp(&db, CO).await;
    icp(&db, DEMO_COMPANY_ID).await;
    let people = json!({ "count": 2, "people": [
        { "name": "Ana Gomez", "title": "General Counsel", "linkedin_url": "https://www.linkedin.com/in/ana-gomez", "company": "Gamma Legal", "company_domain": "gamma.example", "location": "Austin, TX" },
        { "name": "Ben Ortiz", "title": "Head of Legal Ops", "linkedin_url": "https://www.linkedin.com/in/ben-ortiz", "company": "Delta Soft", "company_domain": "https://www.delta.example/about", "location": "Boston, MA" },
        { "name": "Ana Gomez", "title": "General Counsel", "linkedin_url": "https://www.linkedin.com/in/ana-gomez", "company": "Gamma Legal", "company_domain": "gamma.example" }
    ] });
    let companies = json!({ "count": 1, "companies": [
        { "name": "Gamma Legal", "domain": "gamma.example", "employees": 120, "location": "Austin, TX" }
    ] });
    let data = client(people.clone(), companies.clone());
    let stand_in: Vec<String> = od::people_by_icp(
        &json!({ "name": "Legal ops", "titles": "Head of Legal Ops, General Counsel" }),
        25,
    )
    .into_iter()
    .map(|p| p.name)
    .collect();

    // Live, no data key: refused in plain words; nothing called, nothing spent, nothing found.
    for (co, d) in [
        (CO, Some(&data)),
        (CO, None),
        (DEMO_COMPANY_ID, Some(&data)),
        (DEMO_COMPANY_ID, None),
    ] {
        let e = find_with(&db, d, co, &json!({ "mode": "people" }), true, "job:t")
            .await
            .err()
            .expect("refused");
        assert_eq!(e, FIND_NOT_SET_UP, "{co}");
        assert!(found(&db, co).await.is_empty(), "{co}");
    }
    assert_eq!(spent(&db).await, (0, 0.0));

    // A data key saved but no data client in this process (samples): still refused in a live app, $0.
    gtm_connections::keys::data::save(&db, CO, "test-data-key")
        .await
        .expect("data key");
    let e = find_with(&db, None, CO, &json!({}), true, "job:t")
        .await
        .err()
        .expect("refused");
    assert_eq!(e, FIND_NOT_SET_UP);
    assert_eq!(spent(&db).await, (0, 0.0));

    // Set up: exactly the search's people (deduped), none of the stand-in's; the call and its cost are recorded.
    let d = find_with(
        &db,
        Some(&data),
        CO,
        &json!({ "mode": "people", "limit": 25 }),
        true,
        "job:t",
    )
    .await
    .expect("run");
    let rows = found(&db, CO).await;
    let names: Vec<&str> = rows.iter().filter_map(|r| r["name"].as_str()).collect();
    assert_eq!(names, ["Ana Gomez", "Ben Ortiz"]);
    assert_eq!(rows[1]["domain"], "delta.example");
    assert_eq!(rows[1]["company"], "Delta Soft");
    assert_eq!(rows[0]["title"], "General Counsel");
    assert_eq!(rows[0]["email"], "", "no email is made up");
    assert!(names.iter().all(|n| !stand_in.iter().any(|s| s == n)));
    assert_eq!(d.note, "2 people match Legal ops");
    assert_eq!(d.provider.as_deref(), Some("People search"));
    assert!((d.cost_usd - 0.05).abs() < 1e-9, "{}", d.cost_usd);
    let (calls, usd) = spent(&db).await;
    assert_eq!(calls, 1);
    assert!((usd - 0.05).abs() < 1e-9, "{usd}");
    let q: String = sqlx::query_scalar("select request->>'q' from provider_calls limit 1")
        .fetch_one(&db)
        .await
        .expect("request");
    assert!(
        q.contains("Head of Legal Ops") && q.contains("United States"),
        "{q}"
    );

    // Companies: exactly the search's companies.
    let d = find_with(
        &db,
        Some(&data),
        CO,
        &json!({ "mode": "companies" }),
        true,
        "job:t",
    )
    .await
    .expect("run");
    let rows = found(&db, CO).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["company"], "Gamma Legal");
    assert_eq!(rows[0]["domain"], "gamma.example");
    assert_eq!(rows[0]["name"], "");
    assert_eq!(d.note, "1 companies match Legal ops");
    assert_eq!(spent(&db).await.0, 2);

    // The search finds nobody: nobody is listed (the stand-in would have listed 25).
    let empty = client(json!({ "count": 0, "people": [] }), companies);
    let d = find_with(
        &db,
        Some(&empty),
        CO,
        &json!({ "mode": "people", "limit": 10 }),
        true,
        "job:t",
    )
    .await
    .expect("run");
    assert_eq!(d.note, "0 people match Legal ops");
    assert!(found(&db, CO).await.is_empty());

    // Not live, a real company: the real search too (never the stand-in).
    let d = find_with(
        &db,
        Some(&client(people, json!({}))),
        CO,
        &json!({ "limit": 5 }),
        false,
        "job:t",
    )
    .await
    .expect("run");
    assert_eq!(d.provider.as_deref(), Some("People search"));
    assert_eq!(found(&db, CO).await.len(), 2);

    // The demo company outside a live app: its recorded stand-in, free, nothing called.
    let before = spent(&db).await;
    let d = find_with(
        &db,
        None,
        DEMO_COMPANY_ID,
        &json!({ "limit": 5 }),
        false,
        "job:t",
    )
    .await
    .expect("run");
    assert_eq!(d.provider.as_deref(), Some("Recorded answers"));
    assert_eq!(d.cost_usd, 0.0);
    assert_eq!(found(&db, DEMO_COMPANY_ID).await.len(), 5);
    assert_eq!(spent(&db).await, before);
}

/// A people search that answers what it is asked: `limit` people for each search, their names saying which search found
/// them, a cent a person.
struct Everyone(std::sync::Arc<std::sync::Mutex<Vec<(String, u64)>>>);
impl wiremock::Respond for Everyone {
    fn respond(&self, r: &wiremock::Request) -> wiremock::ResponseTemplate {
        let b: Value = serde_json::from_slice(&r.body).unwrap_or(Value::Null);
        let (q, n) = (
            b["q"].as_str().unwrap_or("").to_owned(),
            b["limit"].as_u64().unwrap_or(0),
        );
        let mut asked = self.0.lock().expect("lock");
        let at = asked.len();
        asked.push((q, n));
        let people: Vec<Value> = (0..n)
            .map(|i| json!({ "name": format!("Person {at} {i}"), "title": "CFO", "company": "Bank", "company_domain": "bank.example",
                "linkedin_url": format!("https://www.linkedin.com/in/p-{at}-{i}"), "location": "Berlin" }))
            .collect();
        wiremock::ResponseTemplate::new(200)
            .set_body_json(json!({ "count": 90_000, "people": people }))
            .insert_header("X-Treg-Cost-Micro", (n * 10_000).to_string().as_str())
    }
}

/// "Don't set unnecessary arbitrary rules". "Find 50 CFOs at German banks" bought people for the first
/// saved ICP: now the approved filters are the search. The number asked for is the number bought (2 used to become 5,
/// 500 became 100), and words no saved ICP or filter stands for buy nothing.
#[tokio::test]
async fn finds_exactly_who_and_how_many_were_approved() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    const CO2: &str = "00000000-0000-4000-8000-0000000000c4";
    sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'Fernway')")
        .bind(CO2)
        .execute(&db)
        .await
        .expect("seed");
    icp(&db, CO2).await;
    gtm_connections::keys::data::save(&db, CO2, "test-data-key")
        .await
        .expect("data key");
    let asked = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
    let server = wiremock::MockServer::start().await;
    wiremock::Mock::given(wiremock::matchers::any())
        .respond_with(Everyone(asked.clone()))
        .mount(&server)
        .await;
    let data = Providers::new(
        Mode::Live,
        server.uri(),
        Some("test-token".into()),
        HttpPolicy::default(),
    )
    .expect("client");
    let banks = json!({ "kind": "people", "titles": ["CFO"], "industries": ["Banking"], "locations": ["Germany"] });

    // The approved filters, not the saved ICP's; 2 people is 2.
    let d = find_with(
        &db,
        Some(&data),
        CO2,
        &json!({ "filters": banks, "limit": 2, "mode": "people" }),
        true,
        "job:t",
    )
    .await
    .expect("run");
    assert_eq!(found(&db, CO2).await.len(), 2);
    assert_eq!(d.note, "2 people match CFO at Banking companies in Germany");
    assert_eq!(
        *asked.lock().expect("lock"),
        [("CFO at Banking companies in Germany".to_owned(), 2)]
    );

    // 500: read a hundred at a time, every search inside the approved filters and the approved price.
    asked.lock().expect("lock").clear();
    let d = find_with(
        &db,
        Some(&data),
        CO2,
        &json!({ "filters": banks, "limit": 500, "mode": "people" }),
        true,
        "job:t",
    )
    .await
    .expect("run");
    assert_eq!(found(&db, CO2).await.len(), 500, "{}", d.note);
    assert!(d.cost_usd <= 5.0 + 1e-9, "{}", d.cost_usd);
    let calls = asked.lock().expect("lock").clone();
    assert_eq!(calls.len(), 5, "{calls:?}");
    for (q, n) in &calls {
        assert_eq!(*n, 100);
        assert!(
            q.contains("CFO") && q.contains("Banking") && q.contains("Germany"),
            "{q}"
        );
    }

    // Words kept where an ICP's id belongs (a card from before): nothing searched, no other ICP used.
    asked.lock().expect("lock").clear();
    let e = find_with(
        &db,
        Some(&data),
        CO2,
        &json!({ "icp": "CFOs at German banks", "limit": 50 }),
        true,
        "job:t",
    )
    .await
    .err()
    .expect("refused");
    assert!(e.contains("nothing was searched"), "{e}");
    assert!(asked.lock().expect("lock").is_empty());
}
