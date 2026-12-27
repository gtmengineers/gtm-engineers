//! outbound.enrich on a real Postgres with the data client's test doubles (no network): ABM people and a list's leads
//! go through the table cells' own email waterfall. Nothing set up: refused, nothing called, nothing spent. Set up: only
//! what the waterfall found and its verifier accepted is written, never a made-up `first@domain`, and every call and its
//! spend is recorded.
use crate::api::actions::outbound_jobs::{enrich_abm_with, enrich_leads_with};
use gtm_areas::b::records::{self, Rec};
use gtm_engine::executor::Engine;
use gtm_providers::{HttpPolicy, Mode, Providers, Response};
use serde_json::{Value, json};

const CO: &str = "00000000-0000-4000-8000-0000000000c2";
/// The second test's: each has its own database, and a company's spending is kept in one.
const CO3: &str = "00000000-0000-4000-8000-0000000000c4";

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
/// The data client with fixed answers (no network): the finder says `found`, the verifier says `result`.
fn engine(db: &gtm_db::PgPool, found: &str, result: &str) -> Engine {
    let p = Providers::new(
        Mode::Mock,
        "invalid://no-network",
        None,
        HttpPolicy::default(),
    )
    .expect("mock client")
    .with_mock(
        "treg.people.email.find",
        response(json!({ "email": found }), 0.02),
    )
    .with_mock(
        "millionverifier.people.email.verify",
        response(
            json!({ "email": found, "result": result, "role": false, "free": false }),
            0.005,
        ),
    );
    Engine::live(db.clone(), p)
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
async fn emails(db: &gtm_db::PgPool) -> Vec<(String, Option<String>)> {
    sqlx::query_as("select id, email from abm_people where company_id = $1 order by id")
        .bind(CO)
        .fetch_all(db)
        .await
        .expect("people")
}

#[tokio::test]
async fn abm_and_list_emails_only_from_the_real_waterfall() {
    if std::env::var("TREG_TOKEN").is_ok_and(|t| !t.is_empty())
        || std::env::var("PROVIDER_MODE").as_deref() == Ok("mock")
    {
        eprintln!("skipped: this process has a server data key or runs on samples");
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
        "insert into workspaces (id, name) values ('{CO}', 'Fernway');
         insert into abm_accounts (id, company_id, domain, name, tier, stage, stage_since) values
           ('a-acme', '{CO}', 'acme.example', 'Acme', 1, 'aware', now()),
           ('a-beta', '{CO}', 'beta.example', 'Beta', 1, 'aware', now());
         insert into abm_people (id, company_id, account_id, name, title, email) values
           ('p1', '{CO}', 'a-acme', 'Jane Doe', 'COO', null),
           ('p2', '{CO}', 'a-beta', 'Sam Ortiz', 'CFO', ''),
           ('p3', '{CO}', 'a-beta', 'Kim Lee', 'CEO', 'kim@beta.example');"
    ))
    .execute(&db)
    .await
    .expect("seed");
    let ids = |a: &[&str]| a.iter().map(|x| json!(x)).collect::<Vec<_>>();

    // No email finding set up (no data key): refused in plain words, nothing called, nothing spent, nothing written.
    let e = enrich_abm_with(
        &db,
        &engine(&db, "jane@acme.example", "ok"),
        CO,
        &ids(&["p1", "p2"]),
    )
    .await
    .err()
    .expect("refused");
    assert_eq!(
        e,
        "Set up email finding in Settings › Where data comes from first"
    );
    assert_eq!(spent(&db).await, (0, 0.0));
    assert_eq!(
        emails(&db).await,
        vec![
            ("p1".into(), None),
            ("p2".into(), Some(String::new())),
            ("p3".into(), Some("kim@beta.example".into()))
        ]
    );

    gtm_connections::keys::data::save(&db, CO, "test-data-key")
        .await
        .expect("data key");

    // Set up, but the verifier rejects the address: nothing written (the stand-in would have written jane@acme.example
    // as verified), and what the calls cost is on the ledger.
    let d = enrich_abm_with(
        &db,
        &engine(&db, "jane@acme.example", "invalid"),
        CO,
        &ids(&["p1"]),
    )
    .await
    .expect("run");
    assert_eq!(d.note, "Work emails: 0 of 1 found");
    assert_eq!(emails(&db).await[0], ("p1".into(), None));
    let (calls, usd) = spent(&db).await;
    assert_eq!(calls, 2, "one find, one check");
    assert!((usd - 0.025).abs() < 1e-9, "{usd}");
    assert!((d.cost_usd - 0.025).abs() < 1e-9);

    // Found and valid: exactly the provider's address, only for people still without one (Kim keeps hers).
    let d = enrich_abm_with(
        &db,
        &engine(&db, "sam.ortiz@beta.example", "ok"),
        CO,
        &ids(&["p2", "p3"]),
    )
    .await
    .expect("run");
    assert_eq!(d.note, "Work emails: 1 of 1 found");
    assert_eq!(
        emails(&db).await[1..],
        [
            ("p2".into(), Some("sam.ortiz@beta.example".into())),
            ("p3".into(), Some("kim@beta.example".into()))
        ]
    );
    for (_, em) in emails(&db).await {
        assert_ne!(
            em.as_deref(),
            Some("sam@beta.example"),
            "never the made-up first@domain"
        );
    }
    assert_eq!(spent(&db).await.0, 4);

    // A list's leads (a real company): the same waterfall on Outbound's order; never the stand-in.
    let lead = |id: &str, name: &str, domain: &str| Rec {
        key: id.into(),
        doc: json!({ "value": { "id": id, "name": name, "domain": domain, "email": "", "emailState": "none" } }),
        sort: 0,
    };
    records::put(
        &db,
        CO,
        "outbound",
        "outbound.LEADS",
        &[lead("l1", "Ana Gomez", "gamma.example")],
        false,
    )
    .await
    .expect("leads");
    let d = enrich_leads_with(
        &db,
        &engine(&db, "agomez@gamma.example", "ok"),
        CO,
        &json!({}),
    )
    .await
    .expect("run");
    assert_eq!(d.note, "Work emails: 1 of 1 found");
    let l = records::of_kind(&db, CO, "outbound.LEADS")
        .await
        .expect("leads");
    let v = &l[0].doc["value"];
    assert_eq!(v["email"], "agomez@gamma.example");
    assert_eq!(v["emailState"], "verified");
    assert_eq!(spent(&db).await.0, 6);

    // A lead the waterfall can't find: no address appears, and the lead says none.
    records::put(
        &db,
        CO,
        "outbound",
        "outbound.LEADS",
        &[lead("l2", "Bo Chen", "delta.example")],
        false,
    )
    .await
    .expect("leads");
    let d = enrich_leads_with(
        &db,
        &engine(&db, "bo@delta.example", "invalid"),
        CO,
        &json!({ "ids": ["l2"] }),
    )
    .await
    .expect("run");
    assert_eq!(d.note, "Work emails: 0 of 1 found");
    let l = records::of_kind(&db, CO, "outbound.LEADS")
        .await
        .expect("leads");
    let v = &l.iter().find(|r| r.key == "l2").expect("l2").doc["value"];
    assert_eq!(v["email"], "");
    assert_eq!(v["emailState"], "none");
}

#[tokio::test]
async fn a_list_without_email_finding_is_refused() {
    if std::env::var("TREG_TOKEN").is_ok_and(|t| !t.is_empty())
        || std::env::var("PROVIDER_MODE").as_deref() == Ok("mock")
    {
        eprintln!("skipped: this process has a server data key or runs on samples");
        return;
    }
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    // As in the app: this database keeps the companies' spending.
    gtm_engine::spend::install(&db);
    sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'Fernway')")
        .bind(CO3)
        .execute(&db)
        .await
        .expect("workspace");
    records::put(
        &db,
        CO3,
        "outbound",
        "outbound.LEADS",
        &[Rec {
            key: "l1".into(),
            doc: json!({ "value": { "id": "l1", "name": "Ana Gomez", "domain": "gamma.example" } }),
            sort: 0,
        }],
        false,
    )
    .await
    .expect("leads");
    let e = enrich_leads_with(
        &db,
        &engine(&db, "ana@gamma.example", "ok"),
        CO3,
        &json!({}),
    )
    .await
    .err()
    .expect("refused");
    assert_eq!(
        e,
        "Set up email finding in Settings › Where data comes from first"
    );
    assert_eq!(spent(&db).await, (0, 0.0));
    let l = records::of_kind(&db, CO3, "outbound.LEADS")
        .await
        .expect("leads");
    assert!(l[0].doc["value"].get("email").is_none(), "nothing written");
}
