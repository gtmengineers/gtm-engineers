//! One booking is one row, a deleted one stops counting, another account never mixes with the last one, and the
//! schedules a company starts with run on its own clock. On a real Postgres.
use chrono::{Duration, Utc};
use gtm_areas::b::{measure as M, schedules as S};
use gtm_areas::wh::{Wh, link};
use gtm_db::testing::TempPg;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};
use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

async fn company(db: &PgPool, tool: &str) -> String {
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Co') returning id::text")
            .fetch_one(db)
            .await
            .expect("ws");
    gtm_connections::keys::secrets::put(db, &co, "key:composio", Some("ak_stand_in_123"))
        .await
        .expect("key");
    sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status) values ($1::uuid, $2, 'composio', 'ca_1', 'active')")
        .bind(&co).bind(tool).execute(db).await.expect("connection");
    co
}
async fn ids(db: &PgPool, co: &str) -> Vec<String> {
    sqlx::query_scalar(
        "select external_id from calendar_bookings where company_id::text = $1 order by 1",
    )
    .bind(co)
    .fetch_all(db)
    .await
    .expect("ids")
}

#[tokio::test]
async fn bookings_match_the_calendar() {
    let Some(pg) = TempPg::start().await else {
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let rows: Arc<Mutex<Vec<&'static str>>> = Arc::new(Mutex::new(vec!["a", "b"]));
    let r2 = rows.clone();
    let fake = MockServer::start().await;
    let at = (Utc::now() - Duration::days(3)).to_rfc3339();
    Mock::given(any()).respond_with(move |_: &Request| {
        let data: Vec<Value> = r2.lock().expect("rows").iter().map(|id| json!({ "id": id, "uid": id, "status": "accepted", "createdAt": at, "start": at, "eventType": { "slug": "demo" } })).collect();
        let body = json!({ "status": "success", "data": data, "pagination": {} });
        ResponseTemplate::new(200).set_body_json(json!({ "successful": true, "status": 200, "data": body }))
    }).mount(&fake).await;
    let mut search = gtm_areas::search::Search::from_env(db.clone());
    search.composio_base = fake.uri();
    let co = company(&db, "cal-com").await;
    let read = || async {
        M::read_calendars(&db, &search, Some(&co), Duration::zero(), Utc::now())
            .await
            .expect("read")
    };
    read().await;
    read().await;
    let why: Option<String> =
        sqlx::query_scalar("select last_error from calendar_reads where company_id::text = $1")
            .bind(&co)
            .fetch_one(&db)
            .await
            .expect("why");
    assert_eq!(why, None);
    assert_eq!(ids(&db, &co).await, ["a", "b"], "read twice, counted once");
    // An old one from before the window stays while it's the same calendar.
    sqlx::query("insert into calendar_bookings values ($1::uuid, 'cal-com', 'old', 'demo', now() - interval '200 days', false)").bind(&co).execute(&db).await.expect("old");
    *rows.lock().expect("rows") = vec!["a"];
    read().await;
    assert_eq!(
        ids(&db, &co).await,
        ["a", "old"],
        "a deleted booking stops counting"
    );
    // Every recent one deleted, the same sign-in: the old one still happened.
    *rows.lock().expect("rows") = vec![];
    read().await;
    assert_eq!(ids(&db, &co).await, ["old"], "history stays");
    *rows.lock().expect("rows") = vec!["a"];
    read().await;
    // Another account.
    sqlx::query("update connections set account_id = 'ca_2' where company_id::text = $1")
        .bind(&co)
        .execute(&db)
        .await
        .expect("again");
    *rows.lock().expect("rows") = vec!["z"];
    read().await;
    assert_eq!(
        ids(&db, &co).await,
        ["z"],
        "nothing of the last account is left"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn another_analytics_account_starts_clean() {
    let Some(pg) = TempPg::start().await else {
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let prop = Arc::new(Mutex::new("properties/1"));
    let p2 = prop.clone();
    let fake = MockServer::start().await;
    Mock::given(any()).respond_with(move |r: &Request| {
        let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
        let ep = b["endpoint"].as_str().unwrap_or("");
        let p = *p2.lock().expect("p");
        let data = if ep.contains("accountSummaries") {
            json!({ "accountSummaries": [{ "propertySummaries": [{ "property": p, "displayName": "co.io" }] }] })
        } else {
            let day = b["body"]["dateRanges"][0]["endDate"].as_str().unwrap_or("").replace('-', "");
            let v = if p == "properties/1" { "50" } else { "7" };
            if b["body"]["dimensions"].as_array().map_or(0, Vec::len) == 1 {
                json!({ "rows": [{ "dimensionValues": [{ "value": day }], "metricValues": vec![json!({ "value": v }); 5] }] })
            } else { json!({ "rows": [] }) }
        };
        ResponseTemplate::new(200).set_body_json(json!({ "data": data, "status": 200, "headers": {} }))
    }).mount(&fake).await;
    let mut w = Wh::from_env(db.clone());
    w.composio_base = fake.uri();
    w.search.composio_base = fake.uri();
    let co = company(&db, "analytics").await;
    link::sync_warehouse(&db, &co).await.expect("link");
    sqlx::query(
        "update wh.sources set history_from = current_date - 40 where company_id::text = $1",
    )
    .bind(&co)
    .execute(&db)
    .await
    .expect("history");
    for _ in 0..3 {
        w.run_sync(&co, "google_analytics").await.expect("run");
    }
    let vals = || async {
        sqlx::query_scalar::<_, f64>("select distinct value::float8 from wh.metrics_daily where company_id::text = $1 order by 1").bind(&co).fetch_all(&db).await.expect("vals")
    };
    assert_eq!(vals().await, [50.0]);
    // Connected again with the same account: nothing is lost.
    sqlx::query("update connections set account_id = 'ca_2' where company_id::text = $1")
        .bind(&co)
        .execute(&db)
        .await
        .expect("again");
    let n: i64 =
        sqlx::query_scalar("select count(*) from wh.metrics_daily where company_id::text = $1")
            .bind(&co)
            .fetch_one(&db)
            .await
            .expect("n");
    w.run_sync(&co, "google_analytics").await.expect("run");
    let m: i64 =
        sqlx::query_scalar("select count(*) from wh.metrics_daily where company_id::text = $1")
            .bind(&co)
            .fetch_one(&db)
            .await
            .expect("n");
    assert_eq!(n, m);
    // With another one: only its numbers.
    *prop.lock().expect("p") = "properties/2";
    sqlx::query("update connections set account_id = 'ca_3' where company_id::text = $1")
        .bind(&co)
        .execute(&db)
        .await
        .expect("other");
    for _ in 0..3 {
        w.run_sync(&co, "google_analytics").await.expect("run");
    }
    assert_eq!(vals().await, [7.0], "the last account's days are gone");
}

#[tokio::test]
async fn first_schedules_run_on_the_companys_clock() {
    let Some(pg) = TempPg::start().await else {
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String = sqlx::query_scalar(
        "insert into workspaces (name, tz) values ('Co', 'Asia/Kolkata') returning id::text",
    )
    .fetch_one(&db)
    .await
    .expect("ws");
    S::tick(&db, Utc::now()).await.expect("tick");
    let at: Vec<(String, String)> = sqlx::query_as("select tz, to_char(next_at at time zone 'Asia/Kolkata', 'HH24:MI') from agent_schedules where company_id::text = $1 and id = 'chief.brief.daily'")
        .bind(&co).fetch_all(&db).await.expect("at");
    assert_eq!(at, [("Asia/Kolkata".to_owned(), "09:00".to_owned())]);
}

#[tokio::test(flavor = "multi_thread")]
async fn another_hubspot_never_mixes_with_the_last_one() {
    let Some(pg) = TempPg::start().await else {
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    // The portal signed in to; 0: HubSpot can't say just now.
    let portal = Arc::new(Mutex::new(1));
    let p2 = portal.clone();
    let fake = MockServer::start().await;
    Mock::given(any()).respond_with(move |r: &Request| {
        let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
        let ep = b["endpoint"].as_str().unwrap_or("");
        let p = *p2.lock().expect("p");
        let (status, data) = if ep.contains("account-info") {
            if p == 0 { (503, json!({ "message": "busy" })) } else { (200, json!({ "portalId": p })) }
        } else if ep.contains("/objects/companies") {
            (200, json!({ "results": [{ "id": format!("c{p}"), "properties": { "name": format!("Co {p}"), "domain": format!("c{p}.com") }, "updatedAt": "2026-12-01T00:00:00Z" }] }))
        } else {
            (200, json!({ "results": [] }))
        };
        ResponseTemplate::new(200).set_body_json(json!({ "data": data, "status": status, "headers": {} }))
    }).mount(&fake).await;
    let mut w = Wh::from_env(db.clone());
    w.composio_base = fake.uri();
    w.search.composio_base = fake.uri();
    let co = company(&db, "hubspot").await;
    link::sync_warehouse(&db, &co).await.expect("link");
    let have = || async {
        sqlx::query_scalar::<_, String>("select external_id from wh.raw where company_id::text = $1 and object = 'company' order by 1").bind(&co).fetch_all(&db).await.expect("have")
    };
    // Deals first, then the companies.
    for _ in 0..2 {
        w.run_sync(&co, "hubspot").await.expect("run");
    }
    assert_eq!(have().await, ["c1"]);
    sqlx::query("update connections set account_id = 'ca_2' where company_id::text = $1")
        .bind(&co)
        .execute(&db)
        .await
        .expect("again");
    *portal.lock().expect("p") = 0;
    let _ = w.run_sync(&co, "hubspot").await;
    assert_eq!(have().await, ["c1"], "not sure which one: nothing is read");
    *portal.lock().expect("p") = 2;
    sqlx::query("update wh.sources set next_run_at = now() where company_id::text = $1")
        .bind(&co)
        .execute(&db)
        .await
        .expect("due");
    for _ in 0..2 {
        let _ = w.run_sync(&co, "hubspot").await;
    }
    assert_eq!(have().await, ["c2"], "only the new one's");
}
