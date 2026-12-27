//! Tools by job against a real Postgres: the list a company sees (its provider pick on the tool), a run with no data
//! connected (sample rows, nothing charged, kept), a live run against a fake data service on 127.0.0.1 (held,
//! settled at the real cost, provider noted, kept), the same question again (reused, free), nothing found (refunded)
//! and a bad input (refused before anything is charged).
use gtm_areas::toolkit::{self as T, RunOpts};
use gtm_engine::ledger::Credits;
use gtm_providers::{HttpPolicy, Mode, Providers};
use serde_json::{Value, json};
use std::time::Duration;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_partial_json, method, path},
};

async fn ledger(db: &sqlx::PgPool, company: &str) -> Vec<(String, f64, f64, Option<String>)> {
    sqlx::query_as("select status, credits::float8, usd_cost::float8, provider from ledger where company_id = $1::uuid order by at")
        .bind(company)
        .fetch_all(db)
        .await
        .expect("ledger")
}
async fn runs(db: &sqlx::PgPool, company: &str) -> Vec<(String, bool, i32, f64, String)> {
    sqlx::query_as("select tool, sample, row_count, credits::float8, by_who from wh.tool_runs where company_id = $1::uuid order by created_at")
        .bind(company)
        .fetch_all(db)
        .await
        .expect("runs")
}

#[tokio::test(flavor = "multi_thread")]
async fn tools_by_job() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let company: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("workspace");

    // The list: Outbound's tools, less-used last, the company's provider pick on the tool it applies to.
    sqlx::query("insert into provider_prefs (company_id, job, provider, fallback, set_by) values ($1::uuid, 'companies.search', 'hunter', false, 'u1')")
        .bind(&company)
        .execute(&db)
        .await
        .expect("pref");
    let list = T::list_for(&db, &company, Some("outbound"), None, Credits::default())
        .await
        .expect("list");
    assert!(list.len() > 10 && list.iter().all(|t| t["agent"] == "outbound"));
    assert!(
        list.iter().all(|t| t.get("endpoint").is_none()),
        "the endpoint never leaves the server"
    );
    let search = list
        .iter()
        .find(|t| t["id"] == "companies-search")
        .expect("companies-search");
    assert_eq!(
        search["pref"],
        json!({ "provider": "hunter", "fallback": false, "setBy": "u1" })
    );
    let later = |t: &Value| {
        T::job(t["id"].as_str().unwrap_or(""))
            .get("later")
            .is_some_and(|v| v == true)
    };
    let first_later = list.iter().position(later).unwrap_or(list.len());
    assert!(
        list[first_later..].iter().all(later),
        "less-used tools come last"
    );
    assert_eq!(
        T::list_for(&db, &company, None, Some("backlinks"), Credits::default())
            .await
            .expect("query")
            .len(),
        T::find(None, Some("backlinks")).len()
    );

    // No data connected: sample rows, marked, free, and kept.
    let off = Providers::new(
        Mode::Mock,
        "http://127.0.0.1:1",
        None,
        HttpPolicy::default(),
    )
    .expect("mock providers");
    let s = T::run_charged(
        &db,
        &off,
        &company,
        "u1",
        "companies-search",
        &json!({ "q": "freight software" }),
        RunOpts::default(),
    )
    .await
    .expect("sample run");
    assert_eq!(s["sample"], true);
    assert_eq!(s["credits"], 0);
    assert!(!s["rows"].as_array().expect("rows").is_empty());
    assert!(
        s.get("asked").is_some()
            && s["tried"] == json!([])
            && s["reused"].is_null()
            && s["run_id"].is_string()
    );
    assert!(
        ledger(&db, &company).await.is_empty(),
        "a sample charges nothing"
    );
    let kept = runs(&db, &company).await;
    assert_eq!(kept.len(), 1);
    assert_eq!(
        (kept[0].0.as_str(), kept[0].1, kept[0].3, kept[0].4.as_str()),
        ("companies-search", true, 0., "u1")
    );
    let back = T::saved_run(&db, &company, s["run_id"].as_str().expect("id"))
        .await
        .expect("saved");
    assert_eq!(back["items"], s["items"]);
    assert_eq!(
        T::saved_run(&db, &company, "00000000-0000-0000-0000-000000000000")
            .await
            .expect_err("gone")
            .message,
        "That run is gone"
    );

    // Live: a fake data service on 127.0.0.1.
    let gw = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/call/treg.companies.search"))
        .and(body_partial_json(json!({ "q": "freight software" })))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("X-Treg-Cost-Micro", "2000")
                .insert_header("X-Treg-Served-By", "hunter.companies.search")
                .set_body_json(json!({ "output": { "companies": [{ "name": "Northwind Freight", "domain": "northwindfreight.com" }, { "name": "Tallypay", "domain": "tallypay.io" }] }, "_treg": { "served_by": "hunter.companies.search" } })),
        )
        .expect(1)
        .mount(&gw)
        .await;
    Mock::given(method("POST"))
        .and(path("/call/treg.companies.search"))
        .and(body_partial_json(json!({ "q": "nobody at all" })))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("X-Treg-Cost-Micro", "0")
                .set_body_json(json!({ "output": { "companies": [] }, "_treg": {} })),
        )
        .expect(1)
        .mount(&gw)
        .await;
    let policy = HttpPolicy {
        timeout: Duration::from_secs(5),
        max_attempts: 1,
        backoff: Duration::from_millis(1),
    };
    let on = Providers::new(Mode::Live, gw.uri(), Some("test-token".into()), policy)
        .expect("live providers");
    let r = T::run_charged(
        &db,
        &on,
        &company,
        "u1",
        "companies-search",
        &json!({ "q": "freight software" }),
        RunOpts::default(),
    )
    .await
    .expect("live run");
    assert_eq!(r["sample"], false);
    assert_eq!(r["rows"].as_array().expect("rows").len(), 2);
    assert_eq!(r["items"][0]["title"], "Northwind Freight");
    assert_eq!(r["provider"], "Hunter");
    assert_eq!(
        r["credits"], 0.2,
        "settled at the real cost: $0.002 at 1 credit = $0.01"
    );
    assert!(r["reused"].is_null() && r["run_id"].is_string() && r.get("asked").is_none());
    let l = ledger(&db, &company).await;
    assert_eq!(l.len(), 1);
    assert_eq!(
        (l[0].0.as_str(), l[0].1, l[0].2, l[0].3.as_deref()),
        ("settled", 0.2, 0.002, Some("Hunter"))
    );
    assert_eq!(runs(&db, &company).await.len(), 2);

    // The same question again: the saved answer, free, no new call or charge.
    let again = T::run_charged(
        &db,
        &on,
        &company,
        "u1",
        "companies-search",
        &json!({ "q": " Freight Software " }),
        RunOpts::default(),
    )
    .await
    .expect("reuse");
    assert_eq!(again["credits"], 0);
    assert_eq!(again["run_id"], r["run_id"]);
    assert!(again["reused"].is_string());
    assert_eq!(again["items"], r["items"]);
    assert_eq!(ledger(&db, &company).await.len(), 1);
    assert_eq!(runs(&db, &company).await.len(), 2);

    // Nothing found: refunded.
    let none = T::run_charged(
        &db,
        &on,
        &company,
        "u1",
        "companies-search",
        &json!({ "q": "nobody at all" }),
        RunOpts::default(),
    )
    .await
    .expect("empty run");
    assert_eq!(none["rows"], json!([]));
    assert_eq!(none["credits"], 0);
    let l = ledger(&db, &company).await;
    assert_eq!((l.len(), l[1].0.as_str()), (2, "refunded"));

    // A bad input: refused before anything is reused or charged.
    let bad = T::run_charged(
        &db,
        &on,
        &company,
        "u1",
        "companies-search",
        &json!({ "q": "x", "limit": "lots" }),
        RunOpts::default(),
    )
    .await
    .expect_err("bad input");
    assert_eq!(
        (bad.status, bad.message.as_str()),
        (400, "How many must be a number")
    );
    let unknown = T::run_charged(
        &db,
        &on,
        &company,
        "u1",
        "no-such-tool",
        &json!({}),
        RunOpts::default(),
    )
    .await
    .expect_err("unknown");
    assert_eq!(
        (unknown.status, unknown.message.as_str()),
        (404, "No such tool")
    );
    assert_eq!(ledger(&db, &company).await.len(), 2);
    assert_eq!(runs(&db, &company).await.len(), 3);

    let recent = T::recent_runs(&db, &company, Some("outbound"), 10)
        .await
        .expect("recent");
    assert_eq!(recent.len(), 3);
    assert_eq!(recent[0]["tool"], "companies-search");
    gw.verify().await;
}
