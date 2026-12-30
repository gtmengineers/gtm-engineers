//! Clarity's visits and Salesforce's deals in the warehouse, against fakes that behave as the real ones do, and the
//! rule for every answer: read again first, or say when the numbers are from.
use chrono::{Duration, Utc};
use gtm_areas::wh::{Wh, ask, fresh, link, store};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};
use wiremock::{
    Mock, MockServer, Request, ResponseTemplate,
    matchers::{any, method, path},
};

async fn company(db: &PgPool, name: &str) -> String {
    sqlx::query_scalar("insert into workspaces (name) values ($1) returning id::text")
        .bind(name)
        .fetch_one(db)
        .await
        .expect("ws")
}
async fn sql(db: &PgPool, co: &str, q: &str) -> Vec<Value> {
    ask::query(db, co, q)
        .await
        .unwrap_or_else(|e| panic!("{q}: {e}"))["rows"]
        .as_array()
        .cloned()
        .expect("rows")
}
async fn source(db: &PgPool, co: &str, s: &str) -> (String, Option<String>, Value) {
    sqlx::query_as("select status, last_error, cursor from wh.sources where company_id::text = $1 and source = $2")
        .bind(co)
        .bind(s)
        .fetch_one(db)
        .await
        .expect("source")
}

#[derive(Default)]
struct Clarity {
    asked: Vec<String>,
    slow: bool,
    zero: bool,
}

#[tokio::test(flavor = "multi_thread")]
async fn clarity_visits_are_kept_and_joined() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let site = MockServer::start().await;
    let state: Arc<Mutex<Clarity>> = Arc::default();
    let st = state.clone();
    Mock::given(any())
        .respond_with(move |r: &Request| {
            let mut s = st.lock().expect("state");
            if s.slow {
                return ResponseTemplate::new(429);
            }
            let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
            if r.url.path() == "/mcp/recordings/sample" {
                assert_eq!(b["count"], 250);
                let from = b["start"].as_str().expect("start")[..10].to_owned();
                s.asked.push(format!("visits {from}"));
                let visit = |n: &str| json!({ "timestamp": format!("{from} 10:20:00"), "link": format!("https://clarity.microsoft.com/player/p2/{from}/{n}"),
                    "totalDuration": "30 seconds and 1 minutes", "activeDuration": "50 seconds", "pagesCount": 2, "sessionClickCount": 4, "timeline": [
                      { "url": "https://www.toolco.example/pricing/?email=ann@x.example#plans", "duration": 41000, "timelineEvents": [
                          { "eventtype": "Dead click", "text": "Compare plans" }, { "eventtype": "Rage click", "text": "Compare plans" }, { "eventtype": "Entered Text", "text": "ann@x.example" }] },
                      { "url": "https://www.toolco.example/", "duration": 3000, "timelineEvents": [{ "eventtype": "Click", "text": "Home" }] }] });
                return ResponseTemplate::new(200).set_body_json(json!([visit("a"), visit("b")]));
            }
            assert_eq!(b["timezone"], "UTC");
            let q = b["query"].as_str().expect("query").to_owned();
            s.asked.push(q.clone());
            let page = "https://www.toolco.example/pricing";
            let data = if q.starts_with("Total sessions") {
                json!([{ "TotalSessions": if s.zero { "0" } else { "1,204" } }])
            } else if q.starts_with("Session count") {
                json!([{ "Url": page, "SessionCount": "900" }, { "Url": "https://www.toolco.example/", "SessionCount": "304" }])
            } else if q.starts_with("Dead") {
                json!([{ "Url": page, "DeadClicks": "70" }])
            } else {
                // It couldn't work this one out: says so with a 200.
                return ResponseTemplate::new(200).set_body_json(json!({ "data": null, "dataErrorType": 4 }));
            };
            ResponseTemplate::new(200).set_body_json(json!({ "data": data, "dataErrorType": 0 }))
        })
        .mount(&site)
        .await;
    gtm_connections::clarity::base_for_tests(&site.uri());
    let co = company(&db, "Toolco").await;
    let other = company(&db, "Other").await;
    let sign_in = |project: &str| {
        json!({ "refresh": "r", "access": "a", "until": Utc::now().timestamp() + 86_400, "project": project, "name": "Toolco" }).to_string()
    };
    let put = |v: Option<String>| {
        let (db, co) = (db.clone(), co.clone());
        async move {
            gtm_connections::keys::secrets::put(&db, &co, "clarity:sign-in", v.as_deref())
                .await
                .expect("secret");
        }
    };
    put(Some(sign_in("p2"))).await;
    sqlx::query("insert into added_tools (company_id, name, transport, url, preset, agents, status) values ($1::uuid, 'Microsoft Clarity', 'http', 'https://clarity.microsoft.com/mcp', 'clarity', '{chief}', 'ok')")
        .bind(&co)
        .execute(&db)
        .await
        .expect("tool");
    // As when the app starts: connected before it could be stored, it begins by itself.
    link::sync_all(&db).await.expect("link");
    let w = Wh::from_env(db.clone());
    w.run_sync(&co, "clarity").await.expect("run");
    let (status, error, cursor) = source(&db, &co, "clarity").await;
    assert_eq!((status.as_str(), error), ("ok", None));
    // Never more questions than Clarity answers in a day, the newest first.
    let asked = state.lock().expect("s").asked.clone();
    assert!(asked.len() <= 10, "{asked:?}");
    assert_eq!(cursor["spent"], json!(asked.len()));
    let today = Utc::now().date_naive();
    assert_eq!(asked[0], format!("visits {today}"));
    assert_eq!(asked[1], format!("visits {}", today - Duration::days(1)));

    let r = sql(&db, &co, "select page_url, url_path, page_seconds, dead_click_count, rage_click_count, stuck_on from wh_mart.fct_session_page where page_number = 1 order by session_start desc limit 1").await;
    assert_eq!(
        r[0],
        json!({ "page_url": "https://www.toolco.example/pricing/", "url_path": "/pricing", "page_seconds": 41, "dead_click_count": 1, "rage_click_count": 1,
            "stuck_on": "dead click on “Compare plans”; rage click on “Compare plans”" })
    );
    let r = sql(&db, &co, "select session_minutes::float8 as minutes, page_count, click_count, first_page_path, last_page_path, dead_click_count from wh_mart.fct_session limit 1").await;
    assert_eq!(
        r[0],
        json!({ "minutes": 1.5, "page_count": 2, "click_count": 4, "first_page_path": "/pricing", "last_page_path": "/", "dead_click_count": 1 })
    );
    let kept: String = sqlx::query_scalar(
        "select string_agg(data::text, '') from wh.raw where source = 'clarity'",
    )
    .fetch_one(&db)
    .await
    .expect("raw");
    assert!(!kept.contains("ann@"), "what people typed is never kept");
    // What Clarity couldn't count is empty, not 0.
    let r = sql(&db, &co, "select is_whole_site, url_path, sessions, dead_click_count, rage_click_count from wh_mart.fct_session_page_daily order by sessions desc limit 2").await;
    assert_eq!(
        r,
        [
            json!({ "is_whole_site": true, "url_path": null, "sessions": 1204, "dead_click_count": null, "rage_click_count": null }),
            json!({ "is_whole_site": false, "url_path": "/pricing", "sessions": 900, "dead_click_count": 70, "rage_click_count": null })
        ]
    );
    // One page is one page: searches, visits and problems in one answer.
    let day = (today - Duration::days(1)).to_string();
    store::put_metrics(
        &db,
        &co,
        "search_console",
        &[store::Metric::new(
            &day,
            "clicks",
            &store::dims(&[("page", "https://toolco.example/pricing?ref=x")]),
            40.,
        )],
    )
    .await
    .expect("gsc");
    store::put_metrics(
        &db,
        &co,
        "google_analytics",
        &[store::Metric::new(
            &day,
            "sessions",
            &store::dims(&[("page", "/pricing")]),
            800.,
        )],
    )
    .await
    .expect("ga");
    let r = sql(&db, &co, "select s.url_path, s.clicks, g.sessions, p.dead_click_count from wh_mart.fct_search_page_daily s join wh_mart.fct_web_page_daily g using (url_path) join wh_mart.fct_session_page_daily p using (url_path)").await;
    assert_eq!(
        r,
        [json!({ "url_path": "/pricing", "clicks": 40, "sessions": 800, "dead_click_count": 70 })]
    );
    assert!(
        sql(&db, &other, "select * from wh_mart.fct_session")
            .await
            .is_empty()
    );
    assert!(
        sql(&db, &other, "select * from wh_mart.fct_session_page")
            .await
            .is_empty()
    );

    // Asked again: the same visits aren't counted twice.
    let visits = |db: PgPool| async move {
        sqlx::query_scalar::<_, i64>("select count(*) from wh.raw where source = 'clarity'")
            .fetch_one(&db)
            .await
            .expect("n")
    };
    let n = visits(db.clone()).await;
    let again = "update wh.sources set cursor = cursor || '{\"spent\": 0}'::jsonb, last_sync_at = now() - interval '2 hours' where source = 'clarity'";
    let old_runs = "update wh.sync_runs set started_at = now() - interval '1 hour'";
    sqlx::query(again).execute(&db).await.expect("again");
    w.run_sync(&co, "clarity").await.expect("again");
    let more = visits(db.clone()).await;
    let days: i64 = sqlx::query_scalar(
        "select count(distinct left(data->>'at', 10)) * 2 from wh.raw where source = 'clarity'",
    )
    .fetch_one(&db)
    .await
    .expect("days");
    assert!(more >= n && more == days, "{more} visits, {days} expected");

    // An answer: up to date as it is; when it's old, read again first; when that can't be, it says since when.
    let q = fresh::sources_of("select count(*) from wh_mart.fct_session");
    let u = fresh::update(&w, &co, "America/New_York", &q).await;
    assert_eq!(
        (&u[0]["tool"], &u[0]["upToDate"]),
        (&json!("Microsoft Clarity"), &json!(true)),
        "{u:?}"
    );
    for (slow, up) in [(false, true), (true, false)] {
        sqlx::query(again).execute(&db).await.expect("old");
        sqlx::query(old_runs).execute(&db).await.expect("old runs");
        state.lock().expect("s").slow = slow;
        let u = fresh::update(&w, &co, "America/New_York", &q).await;
        assert_eq!(u[0]["upToDate"], up, "{u:?}");
        assert!(
            u[0]["lastUpdated"]
                .as_str()
                .is_some_and(|t| t.ends_with('M')),
            "{u:?}"
        );
        assert_eq!(u[0]["note"].is_string(), !up, "{u:?}");
    }
    state.lock().expect("s").slow = false;

    // "0 visits" on a day people came is Clarity misreading the date: not kept.
    sqlx::query("delete from wh.metrics_daily where source = 'clarity'")
        .execute(&db)
        .await
        .expect("clear");
    sqlx::query("update wh.sources set cursor = cursor - 'numbers_to' || '{\"spent\": 0}'::jsonb where source = 'clarity'").execute(&db).await.expect("back");
    state.lock().expect("s").zero = true;
    w.run_sync(&co, "clarity").await.expect("zero");
    assert!(
        sql(&db, &co, "select * from wh_mart.fct_session_page_daily")
            .await
            .is_empty()
    );

    // Another project: the last one's visits go. Removed: it stops, and nothing is asked.
    put(Some(sign_in("p9"))).await;
    w.run_sync(&co, "clarity").await.expect("other project");
    assert_eq!(source(&db, &co, "clarity").await.2["project"], "p9");
    sqlx::query("delete from added_tools")
        .execute(&db)
        .await
        .expect("removed");
    link::sync_warehouse(&db, &co).await.expect("link");
    let before = state.lock().expect("s").asked.len();
    w.run_sync(&co, "clarity").await.expect("off");
    assert_eq!(state.lock().expect("s").asked.len(), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn salesforce_deals() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let fake = MockServer::start().await;
    // (which Salesforce, what changed)
    let phase = Arc::new(Mutex::new(("org1", "load")));
    let ph = phase.clone();
    let queries: Arc<Mutex<Vec<String>>> = Arc::default();
    let qs = queries.clone();
    Mock::given(method("POST"))
        .and(path("/api/v3/tools/execute/proxy"))
        .respond_with(move |r: &Request| {
            let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
            assert_eq!(b["endpoint"], "/services/data/v60.0/queryAll");
            let q = b["parameters"][0]["value"].as_str().expect("soql").to_owned();
            qs.lock().expect("q").push(q.clone());
            let (org, now) = *ph.lock().expect("phase");
            let say = |status: u16, data: Value| ResponseTemplate::new(200).set_body_json(json!({ "status": status, "data": data, "headers": {} }));
            let records = |r: Vec<Value>| say(200, json!({ "done": true, "records": r }));
            if q.contains("FROM Organization") {
                return records(vec![json!({ "Id": org })]);
            }
            if now == "limit" {
                return say(403, json!([{ "errorCode": "REQUEST_LIMIT_EXCEEDED", "message": "TotalRequests Limit exceeded." }]));
            }
            // Only one currency here: no such column.
            if q.contains("CurrencyIsoCode") {
                return say(400, json!([{ "errorCode": "INVALID_FIELD", "message": "No such column 'CurrencyIsoCode'" }]));
            }
            if q.contains("FROM Lead") {
                return say(400, json!([{ "errorCode": "INVALID_TYPE", "message": "sObject type 'Lead' is not supported" }]));
            }
            let first = q.contains("> 1970-01-01T00:00:00Z ");
            if q.contains("FROM Account") {
                // 1,000 that all changed at the same moment, then three more: none is missed or read twice.
                let acc = |i: usize| json!({ "attributes": {}, "Id": format!("001{i:04}"), "Name": format!("Co {i}"), "Website": if i == 1002 { "https://www.acme.com".to_owned() } else { format!("co{i}.com") }, "IsDeleted": false, "SystemModstamp": "2026-12-01T10:00:00.000+0000" });
                return records(if first { (0..1000).map(acc).collect() } else if q.contains("Id > '0010999'") { (1000..1003).map(acc).collect() } else { vec![] });
            }
            if q.contains("FROM Opportunity") {
                let deal = |won: Value, gone: bool, at: &str| json!({ "Id": "0061", "Name": "Acme pilot", "AccountId": "0011002", "StageName": "Closed", "Amount": 5000.0, "IsClosed": true, "IsWon": won, "CloseDate": "2026-12-01",
                    "Type": "Existing Business", "LeadSource": "Webinar", "CreatedDate": "2026-11-01T00:00:00.000+0000", "SystemModstamp": at, "IsDeleted": gone });
                return records(match now {
                    "load" if first => vec![deal(json!(true), false, "2026-12-01T10:00:00.000+0000")],
                    "lost" => vec![deal(json!(false), false, "2026-12-02T10:00:00.000+0000")],
                    "gone" => vec![deal(json!(false), true, "2026-12-03T10:00:00.000+0000")],
                    _ => vec![],
                });
            }
            records(vec![])
        })
        .mount(&fake)
        .await;
    let co = company(&db, "Toolco").await;
    gtm_connections::keys::save(&db, &co, "ak_test")
        .await
        .expect("key");
    let connect = |account: &'static str| {
        let (db, co) = (db.clone(), co.clone());
        async move {
            sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status) values ($1::uuid, 'salesforce', 'composio', $2, 'active')
                         on conflict (company_id, tool_key) do update set account_id = excluded.account_id")
                .bind(&co)
                .bind(account)
                .execute(&db)
                .await
                .expect("connection");
        }
    };
    connect("ca_1").await;
    link::sync_warehouse(&db, &co).await.expect("link");
    let mut w = Wh::from_env(db.clone());
    w.composio_base = fake.uri();
    let run = |phase_: (&'static str, &'static str)| {
        *phase.lock().expect("p") = phase_;
        let (w, co) = (w.clone(), co.clone());
        async move { w.run_sync(&co, "salesforce").await.expect("run") }
    };
    run(("org1", "load")).await;
    let (status, error, _) = source(&db, &co, "salesforce").await;
    assert_eq!((status.as_str(), error), ("ok", None));
    let accounts: i64 = sqlx::query_scalar(
        "select count(*) from wh.raw where source = 'salesforce' and object = 'account'",
    )
    .fetch_one(&db)
    .await
    .expect("n");
    assert_eq!(accounts, 1003);
    let deal = || {
        let db = db.clone();
        async move {
            sqlx::query_as::<_, (String, bool, f64, String, String, String)>("select f.deal_name, f.is_won, f.amount::float8, f.deal_type, f.heard_about_raw, a.domain from wh_mart.fct_deal f join wh_mart.dim_account a on a.account_id = f.account_id")
                .fetch_all(&db)
                .await
                .expect("deal")
        }
    };
    let row = |won: bool| {
        vec![(
            "Acme pilot".to_owned(),
            won,
            5000.,
            "expansion".to_owned(),
            "Webinar".to_owned(),
            "acme.com".to_owned(),
        )]
    };
    assert_eq!(deal().await, row(true));
    // Only changes after that: lost later, then deleted there.
    run(("org1", "lost")).await;
    assert_eq!(deal().await, row(false));
    assert!(
        queries
            .lock()
            .expect("q")
            .last()
            .is_some_and(|q| q.contains("FROM Lead"))
    );
    run(("org1", "gone")).await;
    assert!(deal().await.is_empty());
    // The day's calls are used up: it waits, it isn't broken.
    run(("org1", "limit")).await;
    assert_eq!(source(&db, &co, "salesforce").await.0, "ok");
    // Another Salesforce: nothing of the first stays.
    connect("ca_2").await;
    run(("org2", "none")).await;
    let left: i64 = sqlx::query_scalar(
        "select count(*) from wh.raw where source = 'salesforce' and object = 'deal'",
    )
    .fetch_one(&db)
    .await
    .expect("left");
    assert_eq!(left, 0);
    assert_eq!(source(&db, &co, "salesforce").await.2["org"], "org2");
}
