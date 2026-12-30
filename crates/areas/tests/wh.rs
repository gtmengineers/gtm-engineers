//! The warehouse against a real Postgres, every outside call a fake on 127.0.0.1 (Node `wh.check.ts`,
//! `sync-every.check.ts`, the warehouse half of `google-ads.check.ts` and `bing.check.ts`): writes and the company
//! wall, the sync engine (history in chunks, slow down, failing with plain words, one run at a time), each company's
//! rhythm, every connector end to end into `wh`, connections turning syncs on and off, and the facts AI CMO quotes.
use chrono::{Duration, Utc};
use futures::future::BoxFuture;
use gtm_areas::wh::store::{self, Metric, dims};
use gtm_areas::wh::{
    BUILTIN, Connector, Meta, RunCtx, RunResult, SR, SyncError, Wh, facts, link, metrics, sync,
};
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};
use wiremock::{
    Mock, MockServer, Request, Respond, ResponseTemplate,
    matchers::{any, method, path, path_regex},
};

async fn db() -> Option<(gtm_db::testing::TempPg, PgPool)> {
    let pg = gtm_db::testing::TempPg::start().await?;
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    Some((pg, db))
}
async fn company(db: &PgPool, name: &str, site: &str) -> String {
    let id: String =
        sqlx::query_scalar("insert into workspaces (name) values ($1) returning id::text")
            .bind(name)
            .fetch_one(db)
            .await
            .expect("ws");
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'search', $2)")
        .bind(&id)
        .bind(json!({ "context": { "site": site } }))
        .execute(db)
        .await
        .expect("doc");
    id
}
async fn connect(db: &PgPool, co: &str, tool: &str) {
    gtm_connections::keys::save(db, co, "ak_test")
        .await
        .expect("key");
    sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status) values ($1::uuid, $2, 'composio', $3, 'active')
                 on conflict (company_id, tool_key) do update set status = 'active'")
        .bind(co)
        .bind(tool)
        .bind(format!("ca_{tool}"))
        .execute(db)
        .await
        .expect("connection");
}
fn wh_on(db: &PgPool, fake: &str) -> Wh {
    let mut w = Wh::from_env(db.clone());
    w.composio_base = fake.into();
    w.search.composio_base = fake.into();
    w.search.bing_api = format!("{fake}/bing");
    w.search.data = None;
    w.search.ai = None;
    w.graph = "https://graph.facebook.com/v26.0".into();
    w.gads.api = fake.into();
    w.gads.token_url = format!("{fake}/token");
    w.gads.developer_token = Some("dev".into());
    w.gads.key = gtm_auth::sealed::Keys::fixed(gtm_auth::sealed::Purpose::Abm, [7u8; 32]);
    w.li.rest = fake.into();
    w.li.oauth = fake.into();
    w.li.key = gtm_auth::sealed::Keys::fixed(gtm_auth::sealed::Purpose::Abm, [7u8; 32]);
    w.li.providers = None;
    w
}
/// Seconds until this source's booked job runs.
async fn booked(db: &PgPool, co: &str, source: &str) -> f64 {
    sqlx::query_scalar(
        "select extract(epoch from run_at - now())::float8 from pipeline.job_queue where key = $1",
    )
    .bind(format!("wh:{co}:{source}"))
    .fetch_one(db)
    .await
    .expect("job")
}
async fn source_row(db: &PgPool, co: &str, source: &str) -> (String, Option<String>, Value, bool) {
    sqlx::query_as("select status, last_error, cursor, enabled from wh.sources where company_id::text = $1 and source = $2")
        .bind(co)
        .bind(source)
        .fetch_one(db)
        .await
        .expect("source")
}
async fn start_at(db: &PgPool, co: &str, source: &str, days_back: i64) {
    sqlx::query("update wh.sources set history_from = current_date - $3::int where company_id::text = $1 and source = $2")
        .bind(co)
        .bind(source)
        .bind(days_back as i32)
        .execute(db)
        .await
        .expect("history");
}
async fn count(db: &PgPool, sql: &str, co: &str) -> i64 {
    sqlx::query_scalar(sql)
        .bind(co)
        .fetch_one(db)
        .await
        .expect(sql)
}
/// Run until the source has loaded its history (or `max` runs).
async fn run_until_ok(w: &Wh, co: &str, source: &str, max: usize) -> usize {
    for i in 1..=max {
        w.run_sync(co, source).await.expect("run");
        let (status, err, _, _) = source_row(&w.db, co, source).await;
        assert_ne!(status, "failing", "{source}: {err:?}");
        if status == "ok" {
            return i;
        }
    }
    panic!("{source} never caught up");
}

/// A fake Composio proxy: the tool's answer for each request (status, body, headers).
type Route = dyn Fn(&Value) -> (u16, Value, Value) + Send + Sync;
struct Proxy(Arc<Route>);
impl Respond for Proxy {
    fn respond(&self, r: &Request) -> ResponseTemplate {
        let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
        let (status, data, headers) = (self.0)(&b);
        ResponseTemplate::new(200)
            .set_body_json(json!({ "data": data, "status": status, "headers": headers }))
    }
}
async fn mount_proxy(
    fake: &MockServer,
    f: impl Fn(&Value) -> (u16, Value, Value) + Send + Sync + 'static,
) {
    Mock::given(method("POST"))
        .and(path("/api/v3/tools/execute/proxy"))
        .respond_with(Proxy(Arc::new(f)))
        .mount(fake)
        .await;
}
fn param(b: &Value, name: &str) -> Option<String> {
    b["parameters"]
        .as_array()?
        .iter()
        .find(|p| p["name"] == name)
        .and_then(|p| p["value"].as_str().map(str::to_owned))
}
fn ok(v: Value) -> (u16, Value, Value) {
    (200, v, json!({}))
}

// ---- writes, the wall, roll-up ------------------------------------------------------------------------------------
#[tokio::test(flavor = "multi_thread")]
async fn store_and_wall() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let parts: i64 = sqlx::query_scalar("select count(*) from pg_inherits i join pg_class p on p.oid = i.inhparent join pg_namespace s on s.oid = p.relnamespace where s.nspname = 'wh' and p.relname = 'metrics_daily'")
        .fetch_one(&db).await.expect("parts");
    assert!(parts >= 20, "monthly partitions: {parts}");
    let a = company(&db, "A Co", "a.com").await;
    let b = company(&db, "B Co", "b.com").await;
    let day = (Utc::now() - Duration::days(3))
        .format("%Y-%m-%d")
        .to_string();
    let old = (Utc::now() - Duration::days(400))
        .format("%Y-%m-%d")
        .to_string();
    store::put_metrics(
        &db,
        &a,
        "search_console",
        &[
            Metric::new(
                &day,
                "clicks",
                &dims(&[("page", "/vapt"), ("query", "vapt services")]),
                14.,
            ),
            Metric::new(
                &old,
                "clicks",
                &dims(&[("page", "/vapt"), ("query", "vapt")]),
                3.,
            ),
        ],
    )
    .await
    .expect("put");
    // Same dimensions, other key order: one row.
    store::put_metrics(
        &db,
        &a,
        "search_console",
        &[Metric::new(
            &day,
            "clicks",
            &dims(&[("query", "vapt services"), ("page", "/vapt")]),
            15.,
        )],
    )
    .await
    .expect("put");
    let v: Vec<String> = sqlx::query_scalar(
        "select value::text from wh.metrics_daily where company_id::text = $1 and day = $2::date",
    )
    .bind(&a)
    .bind(&day)
    .fetch_all(&db)
    .await
    .expect("rows");
    assert_eq!(v, vec!["15"]);
    // The same row twice in one save: the last one kept; a '(not set)' page stays apart from the total.
    let n = store::put_metrics(
        &db,
        &a,
        "google_analytics",
        &[
            Metric::new(&day, "sessions", &Map::new(), 10.),
            Metric::new(&day, "sessions", &dims(&[("page", "")]), 2.),
            Metric::new(&day, "sessions", &Map::new(), 11.),
        ],
    )
    .await
    .expect("dupes");
    assert_eq!(n, 1);
    let ga: Vec<String> = sqlx::query_scalar("select value::text from wh.metrics_daily where company_id::text = $1 and source = 'google_analytics'")
        .bind(&a).fetch_all(&db).await.expect("ga");
    assert_eq!(ga, vec!["11"]);
    assert_ne!(
        store::dims_key(&dims(&[("page", "(not set)")])),
        store::dims_key(&Map::new())
    );
    store::put_metrics(
        &db,
        &b,
        "search_console",
        &[Metric::new(
            &day,
            "clicks",
            &dims(&[("page", "/other")]),
            99.,
        )],
    )
    .await
    .expect("b");

    let deal = |s: &str| vec![("1".to_owned(), json!({ "stage": s }))];
    assert_eq!(
        store::put_raw(&db, &a, "hubspot", "deal", &deal("won"))
            .await
            .expect("raw"),
        1
    );
    assert_eq!(
        store::put_raw(&db, &a, "hubspot", "deal", &deal("won"))
            .await
            .expect("raw"),
        0
    );
    assert_eq!(
        store::put_raw(&db, &a, "hubspot", "deal", &deal("lost"))
            .await
            .expect("raw"),
        1
    );

    let ev = |at: String| store::WhEvent {
        at,
        kind: "reply".into(),
        external_id: "r1".into(),
        ..Default::default()
    };
    assert_eq!(
        store::put_events(
            &db,
            &a,
            "smartlead",
            &[ev((Utc::now() - Duration::seconds(1)).to_rfc3339())]
        )
        .await
        .expect("ev"),
        1
    );
    assert_eq!(
        store::put_events(&db, &a, "smartlead", &[ev(Utc::now().to_rfc3339())])
            .await
            .expect("ev"),
        1
    );

    // The company wall: A sees only A; B can't see A's numbers or raw data, even with no filter; the reader can't write.
    let mut tx = store::wall(&db, &a).await.expect("wall");
    let seen: Vec<String> = sqlx::query_scalar("select company_id::text from wh.metrics_daily")
        .fetch_all(&mut *tx)
        .await
        .expect("a");
    assert!(seen.len() >= 2 && seen.iter().all(|c| *c == a));
    drop(tx);
    let mut tx = store::wall(&db, &b).await.expect("wall");
    let seen: Vec<String> = sqlx::query_scalar("select company_id::text from wh.metrics_daily union all select company_id::text from wh.raw").fetch_all(&mut *tx).await.expect("b");
    assert_eq!(seen, vec![b.clone()]);
    drop(tx);
    let mut tx = store::wall(&db, &a).await.expect("wall");
    assert!(sqlx::query("insert into wh.raw (company_id, source, object, external_id, data, hash) values ($1::uuid, 'x', 'y', 'z', '{}', 'h')").bind(&a).execute(&mut *tx).await.is_err());
    drop(tx);

    // Roll-up: old page × query detail → weekly totals (position weighted by impressions), site total kept.
    let c = company(&db, "C Co", "c.com").await;
    let mon = sqlx::query_scalar::<_, chrono::NaiveDate>(
        "select date_trunc('week', current_date - 120)::date",
    )
    .fetch_one(&db)
    .await
    .expect("monday");
    let (d1, d2) = (
        mon.format("%Y-%m-%d").to_string(),
        (mon + Duration::days(1)).format("%Y-%m-%d").to_string(),
    );
    let pq = dims(&[("page", "/a"), ("query", "q")]);
    store::put_metrics(
        &db,
        &c,
        "search_console",
        &[
            Metric::new(&d1, "clicks", &pq, 2.),
            Metric::new(&d1, "impressions", &pq, 10.),
            Metric::new(&d1, "position", &pq, 4.),
            Metric::new(&d2, "clicks", &pq, 3.),
            Metric::new(&d2, "impressions", &pq, 30.),
            Metric::new(&d2, "position", &pq, 8.),
            Metric::new(&d1, "clicks", &Map::new(), 9.),
        ],
    )
    .await
    .expect("old");
    store::rollup(&db).await.expect("rollup");
    let wk: Vec<(String, f64)> = sqlx::query_as("select metric, value::float8 from wh.metrics_daily where company_id::text = $1 and source = 'search_console_week' order by metric")
        .bind(&c).fetch_all(&db).await.expect("week");
    assert_eq!(
        wk,
        vec![
            ("clicks".into(), 5.),
            ("impressions".into(), 40.),
            ("position".into(), 7.)
        ]
    );
    assert_eq!(count(&db, "select count(*) from wh.metrics_daily where company_id::text = $1 and source = 'search_console'", &c).await, 1);
    let (total, whs) = store::db_size(&db).await.expect("size");
    assert!(total > 0. && whs > 0.);
    sync::daily(&db).await.expect("daily");
}

// ---- the engine, with a fake source -------------------------------------------------------------------------------
#[derive(Default)]
struct Fake {
    calls: AtomicUsize,
    mode: Mutex<&'static str>,
}
impl Connector for Fake {
    fn meta(&self) -> Meta {
        Meta {
            source: "fake",
            history_months: 1,
            every_ms: 3_600_000,
        }
    }
    fn run<'a>(&'a self, _w: &'a Wh, c: RunCtx) -> BoxFuture<'a, SR<RunResult>> {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::SeqCst);
            match *self.mode.lock().expect("mode") {
                "rate" => Err(SyncError::RateLimited(60_000)),
                "signed_out" => Err(SyncError::Failed("Request failed: 401 Unauthorized".into())),
                _ => {
                    let page = c.cursor.get("page").and_then(Value::as_i64).unwrap_or(0) + 1;
                    Ok(RunResult {
                        rows: 10,
                        cursor: json!({ "page": page }),
                        more: page < 3,
                    })
                }
            }
        })
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn engine_and_rhythm() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let a = company(&db, "A Co", "a.com").await;
    let fake = Arc::new(Fake::default());
    let mut w = Wh::from_env(db.clone());
    w.connectors.push(fake.clone());
    let metas = w.metas();
    sync::enable_source(&db, &metas, &a, "fake", None)
        .await
        .expect("enable");
    assert!(booked(&db, &a, "fake").await < 2.);
    // History in chunks (a short pause between), then the normal cadence.
    for _ in 0..2 {
        assert_eq!(w.run_sync(&a, "fake").await.expect("run"), 10);
        assert!(booked(&db, &a, "fake").await < 31.);
        assert_eq!(source_row(&db, &a, "fake").await.0, "loading_history");
    }
    w.run_sync(&a, "fake").await.expect("run");
    let (status, _, cursor, _) = source_row(&db, &a, "fake").await;
    assert_eq!((status.as_str(), cursor["page"].as_i64()), ("ok", Some(3)));
    assert!(booked(&db, &a, "fake").await > 3000.);
    // "Slow down" waits and retries, nothing marked failing.
    *fake.mode.lock().expect("m") = "rate";
    assert_eq!(w.run_sync(&a, "fake").await.expect("run"), 0);
    let (status, err, cursor, _) = source_row(&db, &a, "fake").await;
    assert_eq!(
        (status.as_str(), err, cursor["page"].as_i64()),
        ("ok", None, Some(3))
    );
    assert!(booked(&db, &a, "fake").await >= 59.);
    // A failure says why in plain words and backs off longer each time.
    *fake.mode.lock().expect("m") = "signed_out";
    w.run_sync(&a, "fake").await.expect("run");
    let first = booked(&db, &a, "fake").await;
    w.run_sync(&a, "fake").await.expect("run");
    let (status, err, _, _) = source_row(&db, &a, "fake").await;
    assert_eq!(
        (status.as_str(), err.as_deref()),
        ("failing", Some("Signed out · connect it again"))
    );
    assert!(booked(&db, &a, "fake").await > first + 1000.);
    // Waiting after a failure clears the stale error.
    *fake.mode.lock().expect("m") = "rate";
    w.run_sync(&a, "fake").await.expect("run");
    let (status, err, _, _) = source_row(&db, &a, "fake").await;
    assert_eq!((status.as_str(), err), ("loading_history", None));
    // Never two runs at once; the busy one tries again in a minute. A crashed run's lease runs out.
    *fake.mode.lock().expect("m") = "ok";
    sqlx::query("update wh.sources set lease_until = now() + interval '10 minutes' where company_id::text = $1 and source = 'fake'").bind(&a).execute(&db).await.expect("lease");
    let before = fake.calls.load(Ordering::SeqCst);
    assert_eq!(w.run_sync(&a, "fake").await.expect("run"), 0);
    assert_eq!(fake.calls.load(Ordering::SeqCst), before);
    let b = booked(&db, &a, "fake").await;
    assert!((55. ..=65.).contains(&b), "{b}");
    sqlx::query("update wh.sources set lease_until = now() - interval '1 minute' where company_id::text = $1 and source = 'fake'").bind(&a).execute(&db).await.expect("lease");
    w.run_sync(&a, "fake").await.expect("run");
    assert_eq!(fake.calls.load(Ordering::SeqCst), before + 1);
    let lease: Option<chrono::DateTime<Utc>> = sqlx::query_scalar(
        "select lease_until from wh.sources where company_id::text = $1 and source = 'fake'",
    )
    .bind(&a)
    .fetch_one(&db)
    .await
    .expect("lease");
    assert!(lease.is_none());
    // An unknown source does nothing.
    assert_eq!(w.run_sync(&a, "nope").await.expect("run"), 0);

    // ---- each company's own rhythm (sync-every.check.ts) ------------------------------------------------------
    let metas = [Meta {
        source: "fake_ads",
        history_months: 1,
        every_ms: 3_600_000,
    }];
    let b = company(&db, "B Co", "b.com").await;
    sync::enable_source(&db, &metas, &a, "fake_ads", None)
        .await
        .expect("a");
    sync::enable_source(&db, &metas, &b, "fake_ads", None)
        .await
        .expect("b");
    let s = sync::schedules(&db, &metas, &a).await.expect("s");
    assert_eq!(
        (
            s[0]["everyMinutes"].clone(),
            s[0]["isDefault"].clone(),
            s[0]["defaultMinutes"].clone()
        ),
        (json!(60), json!(true), json!(60))
    );
    let e = sync::set_every(&db, &metas, &a, "fake_ads", Some(7.))
        .await
        .expect_err("odd");
    assert_eq!(
        e.to_string(),
        "Pick every hour, 6 hours, 12 hours, day, 2 days or week"
    );
    assert_eq!(
        sync::set_every(&db, &metas, &a, "nope", Some(60.))
            .await
            .expect_err("unknown")
            .to_string(),
        "Unknown source"
    );
    let s = sync::set_every(&db, &metas, &a, "fake_ads", Some(2880.))
        .await
        .expect("every");
    assert_eq!(
        (s[0]["everyMinutes"].clone(), s[0]["isDefault"].clone()),
        (json!(2880), json!(false))
    );
    assert_eq!(
        sync::schedules(&db, &metas, &b).await.expect("b")[0]["everyMinutes"],
        60
    );
    // After a sync, the next one is booked on each company's own rhythm.
    let mut w2 = Wh::from_env(db.clone());
    w2.connectors = vec![Arc::new(FakeAds)];
    w2.run_sync(&a, "fake_ads").await.expect("a");
    w2.run_sync(&b, "fake_ads").await.expect("b");
    let h = booked(&db, &a, "fake_ads").await / 3600.;
    assert!(h > 47.9 && h < 48.1, "{h}");
    assert!((booked(&db, &b, "fake_ads").await / 60. - 60.).abs() < 1.);
    // Changing the rhythm moves the next run at once (from the last sync).
    sync::set_every(&db, &metas, &a, "fake_ads", Some(60.))
        .await
        .expect("hourly");
    assert!((booked(&db, &a, "fake_ads").await / 60. - 60.).abs() < 2.);
    let s = sync::sync_now(&db, &metas, &a, "fake_ads")
        .await
        .expect("now");
    assert!(booked(&db, &a, "fake_ads").await < 30.);
    assert!(s[0]["nextRunAt"].as_str().is_some_and(|t| t.ends_with('Z')));
    sync::disable_source(&db, &a, "fake_ads")
        .await
        .expect("pause");
    assert_eq!(
        sync::schedules(&db, &metas, &a).await.expect("s")[0]["enabled"],
        false
    );
    assert_eq!(
        sync::sync_now(&db, &metas, &a, "fake_ads")
            .await
            .expect_err("paused")
            .to_string(),
        "That source isn't connected or is paused"
    );
    assert_eq!(w2.run_sync(&a, "fake_ads").await.expect("paused run"), 0);
    sync::enable_source(&db, &metas, &a, "fake_ads", None)
        .await
        .expect("resume");
    assert_eq!(
        sync::schedules(&db, &metas, &a).await.expect("s")[0]["enabled"],
        true
    );
    let s = sync::set_every(&db, &metas, &a, "fake_ads", None)
        .await
        .expect("default");
    assert_eq!(
        (s[0]["everyMinutes"].clone(), s[0]["isDefault"].clone()),
        (json!(60), json!(true))
    );
    assert!(
        sync::set_every(&db, &metas, &b, "fake_ads", Some(60.))
            .await
            .is_ok()
    );
    let c = company(&db, "C Co", "c.com").await;
    assert_eq!(
        sync::set_every(&db, &metas, &c, "fake_ads", Some(60.))
            .await
            .expect_err("none")
            .to_string(),
        "That source isn't connected"
    );
    // The daily safety net books a job for any enabled source that lost its own.
    sqlx::query("delete from pipeline.job_queue where key = $1")
        .bind(format!("wh:{b}:fake_ads"))
        .execute(&db)
        .await
        .expect("del");
    assert!(sync::reconcile(&db).await.expect("reconcile") >= 1);
    assert!(booked(&db, &b, "fake_ads").await < 2.);
}
struct FakeAds;
impl Connector for FakeAds {
    fn meta(&self) -> Meta {
        Meta {
            source: "fake_ads",
            history_months: 1,
            every_ms: 3_600_000,
        }
    }
    fn run<'a>(&'a self, _w: &'a Wh, _c: RunCtx) -> BoxFuture<'a, SR<RunResult>> {
        Box::pin(async {
            Ok(RunResult {
                rows: 1,
                cursor: json!({ "x": 1 }),
                more: false,
            })
        })
    }
}

// ---- Search Console, link, facts, metrics ------------------------------------------------------------------------
#[tokio::test(flavor = "multi_thread")]
async fn search_console_link_facts() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let fake = MockServer::start().await;
    let asked = Arc::new(Mutex::new(Vec::<String>::new()));
    let a2 = asked.clone();
    mount_proxy(&fake, move |b| {
        let ep = b["endpoint"].as_str().unwrap_or("");
        if ep.ends_with("/sites") {
            return ok(json!({ "siteEntry": [{ "siteUrl": "sc-domain:acme.com", "permissionLevel": "siteOwner" }, { "siteUrl": "https://other.com/", "permissionLevel": "siteOwner" }] }));
        }
        let body = &b["body"];
        let day = body["startDate"].as_str().unwrap_or("").to_owned();
        a2.lock().expect("asked").push(day.clone());
        let dims: Vec<String> = serde_json::from_value(body["dimensions"].clone()).unwrap_or_default();
        let rows = match dims.len() {
            1 if dims[0] == "date" => json!([{ "keys": [day], "clicks": 10, "impressions": 100, "ctr": 0.1, "position": 4.567 }]),
            1 => json!([{ "keys": ["https://acme.com/a"], "clicks": 6, "impressions": 60, "ctr": 0.1, "position": 3.0 }, { "keys": ["https://acme.com/b"], "clicks": 4, "impressions": 40, "ctr": 0.1, "position": 6.0 }]),
            _ => json!([{ "keys": ["https://acme.com/a", "acme"], "clicks": 6, "impressions": 50, "ctr": 0.1, "position": 1.2 }]),
        };
        ok(json!({ "rows": rows }))
    }).await;
    let w = wh_on(&db, &fake.uri());
    let a = company(&db, "Acme", "acme.com").await;
    connect(&db, &a, "search-console").await;
    // Connecting turns its sync on (16 months of history) and books one job.
    link::sync_warehouse(&db, &a).await.expect("link");
    let (en, hist): (bool, chrono::NaiveDate) = sqlx::query_as("select enabled, history_from from wh.sources where company_id::text = $1 and source = 'search_console'").bind(&a).fetch_one(&db).await.expect("src");
    assert!(en && hist < (Utc::now() - Duration::days(450)).date_naive());
    assert_eq!(
        count(
            &db,
            "select count(*) from pipeline.job_queue where key like 'wh:' || $1 || ':%'",
            &a
        )
        .await,
        1
    );
    start_at(&db, &a, "search_console", 14).await;
    let runs = run_until_ok(&w, &a, "search_console", 6).await;
    let (_, _, cur, _) = source_row(&db, &a, "search_console").await;
    let end = (Utc::now() - Duration::days(3))
        .format("%Y-%m-%d")
        .to_string();
    assert_eq!(
        (cur["done_until"].as_str(), cur["site"].as_str()),
        (Some(end.as_str()), Some("sc-domain:acme.com"))
    );
    assert!((2..=3).contains(&runs), "{runs}");
    let n = count(&db, "select count(*) from wh.metrics_daily where company_id::text = $1 and source = 'search_console' and metric = 'clicks'", &a).await;
    assert_eq!(n, 12 * 4, "site + 2 pages + page×query, 12 days");
    let pos: f64 = sqlx::query_scalar("select value::float8 from wh.metrics_daily where company_id::text = $1 and source = 'search_console' and metric = 'position' and dims_key = '' limit 1").bind(&a).fetch_one(&db).await.expect("pos");
    assert_eq!(pos, 4.57);
    // Daily after that: re-reads the last 2 days.
    asked.lock().expect("a").clear();
    w.run_sync(&a, "search_console").await.expect("daily");
    let mut days: Vec<String> = asked.lock().expect("a").clone();
    days.sort();
    days.dedup();
    assert_eq!(days.len(), 2);
    // Disconnecting pauses it; a paused source's leftover job does nothing.
    sqlx::query("update connections set status = 'revoked' where company_id::text = $1")
        .bind(&a)
        .execute(&db)
        .await
        .expect("revoke");
    link::sync_warehouse(&db, &a).await.expect("link");
    let (status, _, _, en) = source_row(&db, &a, "search_console").await;
    assert_eq!((status.as_str(), en), ("paused", false));
    assert_eq!(w.run_sync(&a, "search_console").await.expect("paused"), 0);
    // Not connected through Composio any more: plain words.
    sqlx::query("update wh.sources set enabled = true where company_id::text = $1")
        .bind(&a)
        .execute(&db)
        .await
        .expect("on");
    w.run_sync(&a, "search_console").await.expect("run");
    assert_eq!(
        source_row(&db, &a, "search_console").await.1.as_deref(),
        Some("Connect Search Console first")
    );

    // ---- facts (wh.check.ts's numbers) ---------------------------------------------------------------------
    let f = company(&db, "Facts Co", "vapt.io").await;
    let none = facts::warehouse_facts(&db, &f, None).await.expect("facts");
    assert!(
        none.iter().all(|x| !x.connected)
            && none[0].lines[0].contains("connect Zoho CRM or HubSpot")
            && !facts::has_data(&none)
    );
    for s in ["search_console", "hubspot", "linkedin_ads"] {
        sync::enable_source(&db, BUILTIN, &f, s, Some("x"))
            .await
            .expect("on");
    }
    sqlx::query("update wh.sources set status = 'ok' where company_id::text = $1")
        .bind(&f)
        .execute(&db)
        .await
        .expect("ok");
    let d = |n: i64| {
        (Utc::now() - Duration::days(n))
            .format("%Y-%m-%d")
            .to_string()
    };
    let none_d = Map::new();
    store::put_metrics(
        &db,
        &f,
        "search_console",
        &[
            Metric::new(&d(3), "clicks", &none_d, 840.),
            Metric::new(&d(3), "impressions", &none_d, 28000.),
            Metric::new(&d(33), "clicks", &none_d, 560.),
            Metric::new(&d(33), "impressions", &none_d, 28000.),
            Metric::new(&d(3), "clicks", &dims(&[("page", "/vapt")]), 560.),
            Metric::new(&d(3), "impressions", &dims(&[("page", "/vapt")]), 9000.),
            Metric::new(&d(3), "clicks", &dims(&[("page", "/pricing")]), 0.),
            Metric::new(&d(3), "impressions", &dims(&[("page", "/pricing")]), 2800.),
            Metric::new(
                &d(3),
                "clicks",
                &dims(&[("page", "/vapt"), ("query", "vapt services")]),
                120.,
            ),
            Metric::new(
                &d(33),
                "clicks",
                &dims(&[("page", "/vapt"), ("query", "vapt services")]),
                8.,
            ),
            Metric::new(&d(4), "spend", &dims(&[("campaign", "55")]), 82000.),
            Metric::new(&d(4), "clicks", &dims(&[("campaign", "55")]), 410.),
            Metric::new(&d(4), "conversions", &dims(&[("campaign", "55")]), 12.),
        ][..10],
    )
    .await
    .expect("sc");
    store::put_metrics(
        &db,
        &f,
        "linkedin_ads",
        &[
            Metric::new(&d(4), "spend", &dims(&[("campaign", "55")]), 82000.),
            Metric::new(&d(4), "clicks", &dims(&[("campaign", "55")]), 410.),
            Metric::new(&d(4), "conversions", &dims(&[("campaign", "55")]), 12.),
        ],
    )
    .await
    .expect("li");
    store::put_raw(
        &db,
        &f,
        "linkedin_ads",
        "campaign",
        &[("55".into(), json!({ "name": "Q4 retargeting" }))],
    )
    .await
    .expect("raw");
    sqlx::query(
        "insert into abm_linkedin (company_id, status, currency) values ($1, 'active', 'INR')",
    )
    .bind(&f)
    .execute(&db)
    .await
    .expect("li");
    let ent: String = sqlx::query_scalar("insert into entities (workspace_id, kind, key) values ($1::uuid, 'company', 'bigco.com') returning id::text").bind(&f).fetch_one(&db).await.expect("ent");
    for (i, (won, amt, heard, days, acc)) in [
        (Some(true), 500_000., "LinkedIn", 10, Some(ent.clone())),
        (Some(true), 200_000., "LinkedIn", 20, None),
        (Some(true), 100_000., "Webinar", 30, None),
        (Some(false), 50_000., "", 40, None),
        (None, 300_000., "", 5, None),
    ]
    .into_iter()
    .enumerate()
    {
        sqlx::query("insert into wh.deals (company_id, source, external_id, account_id, name, amount, currency, created_at, closed_at, won, heard_about)
                     values ($1::uuid, 'hubspot', $2, $3::uuid, $4, $5, 'INR', now() - make_interval(days => $6 + 5), case when $7::boolean is null then null else now() - make_interval(days => $6) end, $7, $8)")
            .bind(&f).bind(format!("w{i}")).bind(acc).bind(format!("Deal w{}", i + 1)).bind(amt).bind(days).bind(won).bind(heard)
            .execute(&db).await.expect("deal");
    }
    let fs = facts::warehouse_facts(&db, &f, None).await.expect("facts");
    let all = facts::fact_lines(&fs).join("\n");
    assert!(
        all.contains("3 won (INR 800,000), 1 lost, win rate 75%"),
        "{all}"
    );
    assert!(
        all.contains("open pipeline now: 1 deals, INR 300,000"),
        "{all}"
    );
    assert!(
        all.contains("LinkedIn 2 (INR 700,000); Webinar 1 (INR 100,000)"),
        "{all}"
    );
    assert!(all.contains("Deal w1 (bigco.com) INR 500,000"), "{all}");
    assert!(
        all.contains("840 clicks (+50% vs the 28 days before), 28,000 impressions (+0%)"),
        "{all}"
    );
    assert!(all.contains("top pages by clicks: /vapt 560"), "{all}");
    assert!(all.contains("\"vapt services\" +112"), "{all}");
    assert!(
        all.contains(
            "seen but rarely clicked (under 1% click rate): /pricing 2,800 impressions, 0 clicks"
        ),
        "{all}"
    );
    assert!(
        all.contains(
            "spend INR 82,000, 0 impressions, 410 clicks (INR 200 a click), 12 conversions"
        ),
        "{all}"
    );
    assert!(all.contains("Q4 retargeting INR 82,000"), "{all}");
    assert!(facts::has_data(&fs));
    // A deal in another currency: its own total, never added to the rupees.
    sqlx::query("insert into wh.deals (company_id, source, external_id, name, amount, currency, created_at, closed_at, won, heard_about)
                 values ($1::uuid, 'hubspot', 'usd1', 'Dollar deal', 9000, 'usd', now() - interval '12 days', now() - interval '2 days', true, 'LinkedIn')")
        .bind(&f).execute(&db).await.expect("usd deal");
    let two =
        facts::fact_lines(&facts::warehouse_facts(&db, &f, None).await.expect("facts")).join("\n");
    assert!(
        two.contains("4 won (INR 800,000 + USD 9,000)")
            && two.contains("LinkedIn 3 (INR 700,000 + USD 9,000); Webinar 1 (INR 100,000)")
            && two.contains("Dollar deal USD 9,000")
            && two.contains("open pipeline now: 1 deals, INR 300,000"),
        "{two}"
    );
    sqlx::query("delete from wh.deals where external_id = 'usd1'")
        .execute(&db)
        .await
        .expect("gone");
    let only = facts::warehouse_facts(&db, &f, Some(&["search", "bing"]))
        .await
        .expect("only");
    assert_eq!(
        only.iter().map(|x| x.key).collect::<Vec<_>>(),
        vec!["search", "bing"]
    );
    let other =
        facts::fact_lines(&facts::warehouse_facts(&db, &a, None).await.expect("other")).join("\n");
    assert!(
        !other.contains("bigco")
            && !other.contains("Q4 retargeting")
            && !other.contains("INR 800,000")
    );
    // The metrics reader: organic clicks this window against the one before; a ratio with nothing to divide by.
    let m = metrics::metric(
        &db,
        &f,
        "organic_clicks",
        Some(30),
        None,
        Utc::now().date_naive(),
    )
    .await
    .expect("metric");
    assert_eq!(
        m["rows"],
        json!([{ "slice": "", "value": 840.0, "previous": 560.0, "change": 0.5 }]),
        "{m}"
    );
    let r = metrics::metric(
        &db,
        &f,
        "cost_per_won_deal",
        None,
        Some("total"),
        Utc::now().date_naive(),
    )
    .await
    .expect("ratio");
    assert_eq!(r["metric"], "cost_per_won_deal");
}

// ---- Google Analytics and Meta Ads ---------------------------------------------------------------------------------
#[tokio::test(flavor = "multi_thread")]
async fn analytics_and_meta() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let fake = MockServer::start().await;
    let limited = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let lim = limited.clone();
    let seen = Arc::new(Mutex::new(Vec::<Value>::new()));
    let s2 = seen.clone();
    mount_proxy(&fake, move |b| {
        s2.lock().expect("seen").push(b.clone());
        let ep = b["endpoint"].as_str().unwrap_or("");
        if ep.contains("accountSummaries") {
            return ok(json!({ "accountSummaries": [{ "propertySummaries": [{ "property": "properties/1", "displayName": "Old site" }, { "property": "properties/2", "displayName": "hco.io - GA4" }] }] }));
        }
        if ep.contains(":runReport") {
            let body = &b["body"];
            let day = body["dateRanges"][0]["endDate"].as_str().unwrap_or("").replace('-', "");
            let dims = body["dimensions"].as_array().map_or(0, Vec::len);
            let mv = |xs: &[&str]| xs.iter().map(|v| json!({ "value": v })).collect::<Vec<_>>();
            let rows = match (dims, body["dimensions"][1]["name"].as_str()) {
                (1, _) => json!([{ "dimensionValues": [{ "value": day }], "metricValues": mv(&["50", "40", "10", "30", "5"]) }]),
                (_, Some("sessionDefaultChannelGroup")) => json!([
                    { "dimensionValues": [{ "value": day }, { "value": "Organic Search" }], "metricValues": mv(&["30", "20", "5", "20", "3"]) },
                    { "dimensionValues": [{ "value": day }, { "value": "Paid Social" }], "metricValues": mv(&["20", "20", "5", "10", "2"]) }]),
                _ => json!([{ "dimensionValues": [{ "value": day }, { "value": "/pricing" }], "metricValues": mv(&["20", "3"]) }]),
            };
            return ok(json!({ "rows": rows }));
        }
        if ep.ends_with("me/adaccounts") {
            return ok(json!({ "data": [{ "id": "act_1", "name": "Old", "currency": "EUR", "account_status": 2 }, { "id": "act_7", "name": "H Co", "currency": "USD", "account_status": 1 }] }));
        }
        if ep.ends_with("act_7/insights") {
            if lim.load(Ordering::SeqCst) {
                return (400, json!({ "error": { "message": "(#17) User request limit reached", "code": 17 } }), json!({}));
            }
            let day = serde_json::from_str::<Value>(&param(b, "time_range").unwrap_or_default()).unwrap_or_default()["until"].as_str().unwrap_or("").to_owned();
            let after = param(b, "after");
            return ok(match (param(b, "level").as_deref(), after.as_deref()) {
                (Some("campaign"), None) => json!({ "data": [{ "campaign_id": "c1", "campaign_name": "Demo leads", "date_start": day, "spend": "123.456", "impressions": "1000", "clicks": "50",
                    "actions": [{ "action_type": "lead", "value": "3" }, { "action_type": "offsite_conversion.fb_pixel_lead", "value": "2" }] }], "paging": { "next": "https://x", "cursors": { "after": "p2" } } }),
                (Some("campaign"), Some(_)) => json!({ "data": [{ "campaign_id": "c2", "campaign_name": "Brand", "date_start": day, "spend": "10", "impressions": "100", "clicks": "5" }] }),
                _ => json!({ "data": [{ "ad_id": "ad1", "adset_id": "as1", "campaign_id": "c1", "date_start": day, "spend": "123.456", "impressions": "1000", "clicks": "50", "actions": [{ "action_type": "lead", "value": "3" }] }] }),
            });
        }
        (404, json!({ "error": "unknown" }), json!({}))
    }).await;
    let w = wh_on(&db, &fake.uri());
    let h = company(&db, "H Co", "https://www.hco.io/").await;
    connect(&db, &h, "analytics").await;
    connect(&db, &h, "meta-ads").await;
    link::sync_warehouse(&db, &h).await.expect("link");
    // Connecting Google Analytics turns its sync on, and Meta Ads its own.
    assert_eq!(count(&db, "select count(*) from wh.sources where company_id::text = $1 and source = 'google_analytics' and enabled", &h).await, 1);
    assert_eq!(
        count(
            &db,
            "select count(*) from wh.sources where company_id::text = $1 and source = 'meta_ads'",
            &h
        )
        .await,
        1
    );
    start_at(&db, &h, "google_analytics", 40).await;
    let runs = run_until_ok(&w, &h, "google_analytics", 4).await;
    assert_eq!(runs, 2);
    let (_, _, cur, _) = source_row(&db, &h, "google_analytics").await;
    assert_eq!(
        (cur["property"].as_str(), cur["property_name"].as_str()),
        (Some("properties/2"), Some("hco.io - GA4"))
    );
    let rb = seen
        .lock()
        .expect("s")
        .iter()
        .find(|b| {
            b["endpoint"]
                .as_str()
                .is_some_and(|e| e.contains(":runReport"))
        })
        .cloned()
        .expect("report");
    assert!(
        rb["endpoint"]
            .as_str()
            .expect("ep")
            .starts_with("https://analyticsdata.googleapis.com/v1beta/properties/2:runReport")
    );
    assert!(
        rb["body"]["metrics"]
            .as_array()
            .expect("m")
            .iter()
            .any(|m| m["name"] == "keyEvents")
    );
    let ch: Vec<String> = sqlx::query_scalar("select distinct dims->>'channel' from wh.metrics_daily where company_id::text = $1 and dims ? 'channel' order by 1").bind(&h).fetch_all(&db).await.expect("ch");
    assert_eq!(ch, vec!["Organic Search", "Paid Social"]);
    let users: f64 = sqlx::query_scalar("select sum(value)::float8 from wh.metrics_daily where company_id::text = $1 and metric = 'users' and dims_key = ''").bind(&h).fetch_one(&db).await.expect("users");
    assert_eq!(users, 80.);

    // Meta: picks the active ad account, daily by campaign (both pages) and by ad, leads and pixel conversions, names.
    sync::enable_source(&db, BUILTIN, &h, "meta_ads", Some("meta-ads"))
        .await
        .expect("meta");
    start_at(&db, &h, "meta_ads", 5).await;
    run_until_ok(&w, &h, "meta_ads", 2).await;
    let (_, _, mcur, _) = source_row(&db, &h, "meta_ads").await;
    assert_eq!(
        (mcur["account"].as_str(), mcur["currency"].as_str()),
        (Some("act_7"), Some("USD"))
    );
    let mi = seen
        .lock()
        .expect("s")
        .iter()
        .find(|b| {
            b["endpoint"]
                .as_str()
                .is_some_and(|e| e.ends_with("/insights"))
        })
        .cloned()
        .expect("insights");
    assert!(
        mi["endpoint"]
            .as_str()
            .expect("ep")
            .starts_with("https://graph.facebook.com/v26.0/")
    );
    assert_eq!(
        (
            param(&mi, "time_increment").as_deref(),
            param(&mi, "level").as_deref()
        ),
        (Some("1"), Some("campaign"))
    );
    let leads: Vec<(String, f64)> = sqlx::query_as("select metric, value::float8 from wh.metrics_daily where company_id::text = $1 and source = 'meta_ads' and metric in ('leads', 'conversions', 'spend') and dims->>'campaign' = 'c1' order by metric")
        .bind(&h).fetch_all(&db).await.expect("leads");
    assert_eq!(
        leads,
        vec![
            ("conversions".into(), 2.),
            ("leads".into(), 3.),
            ("spend".into(), 123.46)
        ]
    );
    assert_eq!(count(&db, "select count(*) from wh.raw where company_id::text = $1 and source = 'meta_ads' and object = 'campaign'", &h).await, 2);
    assert_eq!(count(&db, "select count(*) from wh.metrics_daily where company_id::text = $1 and source = 'meta_ads' and metric = 'ad_spend' and dims->>'ad' = 'ad1'", &h).await, 1);
    let hf =
        facts::fact_lines(&facts::warehouse_facts(&db, &h, None).await.expect("facts")).join("\n");
    assert!(
        hf.contains("Google Analytics (hco.io - GA4), 28 days"),
        "{hf}"
    );
    assert!(hf.contains("by channel: Organic Search 60 sessions, 6 key events; Paid Social 40 sessions, 4 key events"), "{hf}");
    assert!(hf.contains("/pricing 6 from 40 sessions"), "{hf}");
    assert!(hf.contains("Meta Ads, last 30 days: spend USD 133, 1,100 impressions, 55 clicks (USD 2 a click), 3 leads (USD 44 a lead), 2 website conversions"), "{hf}");
    assert!(hf.contains("Demo leads USD 123"), "{hf}");
    // Meta's "request limit reached" waits an hour, not a failure.
    limited.store(true, Ordering::SeqCst);
    w.run_sync(&h, "meta_ads").await.expect("limited");
    assert!(booked(&db, &h, "meta_ads").await >= 59. * 60.);
    assert_eq!(source_row(&db, &h, "meta_ads").await.0, "ok");
}

// ---- HubSpot and Zoho CRM -----------------------------------------------------------------------------------------
#[tokio::test(flavor = "multi_thread")]
async fn crms() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let fake = MockServer::start().await;
    let phase = Arc::new(Mutex::new("load"));
    let ph = phase.clone();
    let zh = Arc::new(Mutex::new(Vec::<Value>::new()));
    let zh2 = zh.clone();
    static BASE: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    // An hour from now: changes are read from when the first load started, so a fixed date goes stale once it passes.
    let changed = (chrono::Utc::now() + chrono::Duration::hours(1))
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string();
    let changed_in = changed.clone();
    mount_proxy(&fake, move |b| {
        let changed = changed_in.as_str();
        let ep = b["endpoint"].as_str().unwrap_or("").to_owned();
        let p = *ph.lock().expect("phase");
        // ---- HubSpot
        if let Some(rest) = ep.strip_prefix("https://api.hubapi.com") {
            if p == "hs_slow" {
                return (429, json!({ "message": "slow down" }), json!({ "Retry-After": "7" }));
            }
            if rest == "/crm/v3/properties/deals" {
                return ok(json!({ "results": [{ "name": "dealname", "label": "Deal name" }, { "name": "how_did_you_hear", "label": "How did you hear about us?" }] }));
            }
            if rest.starts_with("/crm/v3/objects/companies?") {
                let after: usize = rest.split("&after=").nth(1).and_then(|a| a.parse().ok()).unwrap_or(0);
                let res: Vec<Value> = (after..(after + 100).min(1150)).map(|i| json!({ "id": format!("c{i}"), "properties": { "name": format!("Co {i}"), "domain": if i == 0 { "acme.com".to_owned() } else { format!("co{i}.com") } } })).collect();
                let next = if after + 100 < 1150 { json!({ "next": { "after": (after + 100).to_string() } }) } else { json!({}) };
                return ok(json!({ "results": res, "paging": next }));
            }
            if rest.starts_with("/crm/v3/objects/deals?") {
                assert!(rest.contains("how_did_you_hear") && rest.contains("associations=companies"));
                return ok(json!({ "results": [{ "id": "d1", "properties": { "dealname": "Acme pilot", "hs_is_closed": "true", "hs_is_closed_won": "true", "how_did_you_hear": "Podcast", "amount": "5000", "createdate": "2026-11-01T00:00:00.000Z", "closedate": "2026-12-01T00:00:00.000Z" },
                    "associations": { "companies": { "results": [{ "id": "c0", "type": "deal_to_company" }] } } }] }));
            }
            let co = |i: usize| json!({ "id": format!("c{i}"), "properties": { "name": format!("Co {i}"), "domain": if i == 0 { "acme.com".to_owned() } else { format!("co{i}.com") } } });
            let person = |i: usize| json!({ "id": format!("p{i}"), "properties": { "email": format!("p{i}@acme.com"), "firstname": "Ann", "lastname": format!("No {i}") } });
            let many = if p == "hs_large" { 300_000 } else { 1 };
            if rest.starts_with("/crm/v3/objects/contacts?") {
                let after: usize = rest.split("&after=").nth(1).and_then(|a| a.parse().ok()).unwrap_or(0);
                let next = if after + 100 < many { json!({ "next": { "after": (after + 100).to_string() } }) } else { json!({}) };
                return ok(json!({ "results": (after..(after + 100).min(many)).map(person).collect::<Vec<_>>(), "paging": next }));
            }
            if rest == "/crm/v3/objects/companies/batch/read" {
                assert_eq!(b["body"]["inputs"], json!([{ "id": "c0" }]));
                return ok(json!({ "results": [co(0)] }));
            }
            // How many in all.
            if rest.ends_with("/search") && b["body"]["limit"] == 1 {
                return ok(json!({ "total": if rest.contains("companies") { 1150 } else { many }, "results": [] }));
            }
            // Newest first, one a second, 10,000 a search at most; 12,000 people changed in the last 3 months.
            if rest.ends_with("/search") && b["body"]["sorts"][0]["direction"] == "DESCENDING" {
                let people = !rest.contains("companies");
                let n = if people { many.min(12_000) } else { 1150 };
                let f = &b["body"]["filterGroups"][0]["filters"];
                let bound = |i: usize| f[i]["value"].as_str().and_then(|v| v.parse::<i64>().ok());
                let (now, from) = (chrono::Utc::now().timestamp(), bound(0).expect("from") / 1000);
                assert!((now - from - 92 * 86_400).abs() < 600, "the last 3 months");
                let top = now + 86_400;
                let skip = bound(1).map_or(0, |u| (BASE.get_or_init(|| top) - u / 1000).max(0) as usize);
                let base = *BASE.get_or_init(|| top);
                let after: usize = b["body"]["after"].as_str().and_then(|a| a.parse().ok()).unwrap_or(0);
                assert!(after + 200 <= 10_000);
                let next = if skip + after + 200 < n { json!({ "next": { "after": (after + 200).to_string() } }) } else { json!({}) };
                let res: Vec<Value> = (skip + after..(skip + after + 200).min(n)).map(|i| {
                    let mut r = if people { person(i) } else { co(i) };
                    r["properties"][if people { "lastmodifieddate" } else { "hs_lastmodifieddate" }] = json!(chrono::DateTime::from_timestamp(base - i as i64, 0).expect("t").to_rfc3339());
                    r
                }).collect();
                return ok(json!({ "total": n - skip, "results": res, "paging": next }));
            }
            if rest == "/crm/v3/objects/deals/search" {
                assert_eq!(b["body"]["filterGroups"][0]["filters"][0]["propertyName"], "hs_lastmodifieddate");
                return ok(json!({ "results": [{ "id": "d1", "properties": { "dealname": "Acme pilot", "hs_is_closed": "true", "hs_is_closed_won": "false", "hs_lastmodifieddate": changed } }] }));
            }
            if rest.ends_with("/search") {
                return ok(json!({ "results": [] }));
            }
            if rest == "/crm/v4/associations/deals/companies/batch/read" {
                return ok(json!({ "results": [{ "from": { "id": "d1" }, "to": [{ "toObjectId": "c0" }] }] }));
            }
            return (404, json!({ "message": "unknown" }), json!({}));
        }
        // ---- Zoho (relative paths: Composio keeps the account's region)
        zh2.lock().expect("zh").push(b.clone());
        let low = if p == "zoho_low" { json!({ "X-API-CREDITS-REMAINING": "500" }) } else { json!({ "x-api-credits-remaining": "90000" }) };
        if ep.starts_with("/crm/v8/settings/fields") {
            return (200, json!({ "fields": [{ "api_name": "Deal_Name", "field_label": "Deal Name" }, { "api_name": "How_heard", "field_label": "How did you hear about us" }] }), low);
        }
        let modified = b["parameters"].as_array().is_some_and(|ps| ps.iter().any(|x| x["name"] == "If-Modified-Since"));
        if ep.starts_with("/crm/v8/Accounts?") {
            assert!(ep.contains("sort_by=Modified_Time") && ep.contains("fields="));
            if modified {
                return (304, Value::Null, low);
            }
            let page = if ep.contains("page_token=t2") { 2 } else if ep.contains("page_token=t1") { 1 } else { 0 };
            let n = if page == 2 { 50 } else { 200 };
            let data: Vec<Value> = (0..n).map(|i| json!({ "id": format!("a{page}_{i}"), "Account_Name": format!("Acc {page}/{i}"), "Website": if page == 0 && i == 0 { "https://www.corvanelabs.com".to_owned() } else { String::new() } })).collect();
            let info = if page < 2 { json!({ "more_records": true, "next_page_token": format!("t{}", page + 1) }) } else { json!({ "more_records": false }) };
            return (200, json!({ "data": data, "info": info }), low);
        }
        if ep.starts_with("/crm/v8/Deals?") {
            assert!(ep.contains("How_heard"));
            let stage = if modified { "Closed Lost" } else { "Closed Won" };
            return (200, json!({ "data": [{ "id": "z1", "Deal_Name": "Corvane annual", "Stage": stage, "Amount": 9000, "Currency": "USD", "Account_Name": { "id": "a0_0", "name": "Acc" },
                "How_heard": "Webinar", "Created_Time": "2026-11-01T10:00:00+05:30", "Closing_Date": "2026-12-01", "Modified_Time": "2099-01-01T10:00:00+05:30" }], "info": { "more_records": false } }), low);
        }
        if modified {
            return (304, Value::Null, low);
        }
        (200, json!({ "data": [], "info": { "more_records": false } }), low)
    }).await;
    let w = wh_on(&db, &fake.uri());

    // HubSpot: first load in 3 runs (deals with their company, the companies, the people); deal → Acme's account, heard about: Podcast.
    let d4 = company(&db, "D Co", "d.com").await;
    connect(&db, &d4, "hubspot").await;
    link::sync_warehouse(&db, &d4).await.expect("link");
    let hruns = run_until_ok(&w, &d4, "hubspot", 6).await;
    assert_eq!(hruns, 3);
    let acme: Vec<(String, Option<bool>, Option<String>, String)> = sqlx::query_as("select d.name, d.won, d.heard_about, e.key from wh.deals d join entities e on e.id = d.account_id where d.company_id::text = $1")
        .bind(&d4).fetch_all(&db).await.expect("deals");
    assert_eq!(
        acme,
        vec![(
            "Acme pilot".into(),
            Some(true),
            Some("Podcast".into()),
            "acme.com".into()
        )]
    );
    assert_eq!(count(&db, "select count(*) from wh.raw where company_id::text = $1 and source = 'hubspot' and object = 'company'", &d4).await, 1150);
    assert_eq!(count(&db, "select count(*) from wh.raw where company_id::text = $1 and source = 'hubspot' and object = 'contact'", &d4).await, 1);
    // After that only changes; a deal lost later updates, still linked.
    w.run_sync(&d4, "hubspot").await.expect("changes");
    let lost: Vec<(Option<bool>, bool)> = sqlx::query_as(
        "select won, account_id is not null from wh.deals where company_id::text = $1",
    )
    .bind(&d4)
    .fetch_all(&db)
    .await
    .expect("lost");
    assert_eq!(lost, vec![(Some(false), true)]);
    let cur = source_row(&db, &d4, "hubspot").await.2;
    assert_eq!(
        cur["since"]["deals"].as_f64(),
        gtm_areas::toolkit::js::parse_date(&changed)
    );
    assert_eq!(cur["heard"], "how_did_you_hear");
    // "Slow down" waits as long as HubSpot asks.
    *phase.lock().expect("p") = "hs_slow";
    w.run_sync(&d4, "hubspot").await.expect("slow");
    let b = booked(&db, &d4, "hubspot").await;
    assert!((6. ..8.).contains(&b), "{b}");
    assert_eq!(source_row(&db, &d4, "hubspot").await.0, "ok");
    *phase.lock().expect("p") = "load";

    // A large HubSpot (300,000 people): the deals are in after the first run, then the 12,000 people changed in the last 3
    // months (past search's 10,000), and it can be asked about. The rest needs 3,000 calls: nothing more until the person says.
    *phase.lock().expect("p") = "hs_large";
    let big = company(&db, "Big Co", "big.com").await;
    connect(&db, &big, "hubspot").await;
    link::sync_warehouse(&db, &big).await.expect("link");
    w.run_sync(&big, "hubspot").await.expect("deals");
    assert_eq!(
        count(
            &db,
            "select count(*) from wh.deals where company_id::text = $1 and account_id is not null",
            &big
        )
        .await,
        1,
        "deals first, linked"
    );
    run_until_ok(&w, &big, "hubspot", 12).await;
    let people = "select count(*) from wh.raw where company_id::text = $1 and source = 'hubspot' and object = 'contact'";
    assert_eq!(count(&db, people, &big).await, 12_000);
    let t = gtm_areas::wh::ask::tables(&db, &big).await.expect("tables");
    let l = &t["stillComing"][0];
    assert_eq!(
        (&l["have"], &l["total"], &l["state"], &l["calls"]),
        (
            &json!(12_000),
            &json!(300_000),
            &json!("ask"),
            &json!(3_000)
        )
    );
    let kinds = t["tool_records"].as_array().expect("kinds");
    assert!(
        kinds.iter().any(|k| k["tool_name"] == "HubSpot"
            && k["record_type"] == "contact"
            && k["is_partial"] == true
            && k["fields"].as_str().is_some_and(|f| f.contains("email"))),
        "{kinds:?}"
    );
    w.run_sync(&big, "hubspot").await.expect("changes");
    assert!(
        count(&db, people, &big).await == 12_000 && booked(&db, &big, "hubspot").await > 3000.,
        "it waits for the person"
    );
    let lost: Option<bool> =
        sqlx::query_scalar("select won from wh.deals where company_id::text = $1")
            .bind(&big)
            .fetch_one(&db)
            .await
            .expect("deal");
    assert_eq!(
        lost,
        Some(false),
        "a deal that changed is still updated while it waits"
    );
    // A question about its people says they aren't all in.
    let named = gtm_areas::wh::fresh::app_sources(
        &db,
        &big,
        "select count(*) from wh_mart.fct_tool_record where tool_name = 'HubSpot'",
    )
    .await;
    assert_eq!(named, ["hubspot"]);
    let (said, _) =
        gtm_areas::wh::fresh::answer_first(&w, &big, "America/New_York", &["hubspot"]).await;
    assert!(
        said[0]["notAllIn"]
            .as_str()
            .is_some_and(|n| n.contains("300000 contacts; 12000 are in")),
        "{said:?}"
    );
    // The last 3 months are enough: the same, and it isn't asked again.
    let choose = |v: &'static str| {
        sqlx::query("update wh.sources set older = $2 where company_id::text = $1")
            .bind(big.clone())
            .bind(v)
            .execute(&db)
    };
    choose("recent").await.expect("keep");
    w.run_sync(&big, "hubspot").await.expect("changes");
    assert_eq!(
        gtm_areas::wh::fresh::still_coming(&db, &big).await[0]["state"],
        "recent"
    );
    assert_eq!(count(&db, people, &big).await, 12_000);
    // Everything: chunk after chunk, half a minute apart, also with half of the month's free calls used.
    sqlx::query("insert into composio_calls (company_id, day, calls) values ($1::uuid, (now() at time zone 'UTC')::date, 5000) on conflict (company_id, day) do update set calls = 5000").bind(&big).execute(&db).await.expect("used");
    sqlx::query("insert into wh.sync_runs (company_id, source, status, calls) values ($1::uuid, 'hubspot', 'done', 1000)").bind(&big).execute(&db).await.expect("used");
    choose("all").await.expect("all");
    for _ in 0..14 {
        w.run_sync(&big, "hubspot").await.expect("older");
    }
    assert_eq!(count(&db, people, &big).await, 14_000);
    assert!(booked(&db, &big, "hubspot").await < 40.);
    let l = gtm_areas::wh::fresh::still_coming(&db, &big).await[0].clone();
    assert_eq!(
        (&l["state"], &l["calls"]),
        (&json!("copying"), &json!(2_860))
    );
    // Few enough to come by itself, with half of the free calls used: it waits for next month, and changes are still read.
    sqlx::query("update wh.sources set older = null, cursor = jsonb_set(cursor, '{rest,totals,contacts}', '200000') where company_id::text = $1").bind(&big).execute(&db).await.expect("fewer");
    w.run_sync(&big, "hubspot").await.expect("paused");
    let r = source_row(&db, &big, "hubspot").await;
    assert!(
        r.0 == "ok"
            && r.2["paused"] == true
            && count(&db, people, &big).await == 14_000
            && booked(&db, &big, "hubspot").await > 3000.,
        "{}",
        r.2
    );
    // Its own HubSpot key: straight from HubSpot, none of it through Composio, and all of it, with the calls used up.
    let direct = MockServer::start().await;
    let asked = Arc::new(Mutex::new((0usize, false)));
    let a2 = asked.clone();
    Mock::given(any()).respond_with(move |r: &wiremock::Request| {
        let mut a = a2.lock().expect("asked");
        assert_eq!(r.headers.get("authorization").and_then(|v| v.to_str().ok()), Some("Bearer not-a-real-hubspot-key"));
        a.0 += 1;
        // Once "slow down": it waits and goes on.
        if a.0 == 5 && !a.1 {
            a.1 = true;
            return ResponseTemplate::new(429).set_body_json(json!({ "policyName": "TEN_SECONDLY_ROLLING" }));
        }
        let path = r.url.path();
        let q = |k: &str| r.url.query_pairs().find(|(n, _)| n == k).map(|(_, v)| v.to_string());
        let ok = |v: Value| ResponseTemplate::new(200).set_body_json(v);
        if path == "/account-info/v3/details" {
            return ResponseTemplate::new(403).set_body_json(json!({ "category": "MISSING_SCOPES" }));
        }
        if path == "/crm/v3/objects/contacts" {
            let after: usize = q("after").and_then(|a| a.parse().ok()).unwrap_or(0);
            let next = if after + 100 < 30_000 { json!({ "next": { "after": (after + 100).to_string() } }) } else { json!({}) };
            return ok(json!({ "results": (after..after + 100).map(|i| json!({ "id": format!("k{i}"), "properties": { "email": format!("k{i}@acme.com") } })).collect::<Vec<_>>(), "paging": next }));
        }
        if path.ends_with("/contacts/search") {
            return ok(json!({ "total": 30_000, "results": [] }));
        }
        ok(json!({ "total": 0, "results": [] }))
    }).mount(&direct).await;
    let mut wk = w.clone();
    wk.hubspot_base = direct.uri();
    let used =
        "select coalesce(sum(calls), 0)::int8 from composio_calls where company_id::text = $1";
    gtm_connections::usage::flush(&db).await;
    let before = count(&db, used, &big).await;
    gtm_connections::keys::secrets::put(
        &db,
        &big,
        gtm_connections::hubspot_key::SECRET,
        Some("not-a-real-hubspot-key"),
    )
    .await
    .expect("key");
    for _ in 0..14 {
        wk.run_sync(&big, "hubspot").await.expect("direct");
    }
    assert_eq!(
        count(&db, people, &big).await,
        30_000,
        "all of it, and nothing of the other sign-in's"
    );
    assert_eq!(count(&db, "select count(*) from wh.raw where company_id::text = $1 and external_id like 'p%' and object = 'contact'", &big).await, 0);
    assert!(
        gtm_areas::wh::fresh::still_coming(&db, &big)
            .await
            .is_empty()
    );
    gtm_connections::usage::flush(&db).await;
    assert_eq!(count(&db, used, &big).await, before, "no Composio call");
    // Only the key, no sign-in: on. Both gone: off, what came in stays.
    sqlx::query("delete from connections where company_id::text = $1 and tool_key = 'hubspot'")
        .bind(&big)
        .execute(&db)
        .await
        .expect("off");
    link::sync_warehouse(&db, &big).await.expect("link");
    assert!(source_row(&db, &big, "hubspot").await.3);
    gtm_connections::keys::secrets::put(&db, &big, gtm_connections::hubspot_key::SECRET, None)
        .await
        .expect("no key");
    link::sync_warehouse(&db, &big).await.expect("link");
    assert!(!source_row(&db, &big, "hubspot").await.3 && count(&db, people, &big).await == 30_000);
    // Checked before it's saved.
    let bad = MockServer::start().await;
    Mock::given(any())
        .respond_with(|r: &wiremock::Request| {
            ResponseTemplate::new(if r.url.path().ends_with("contacts") {
                403
            } else {
                200
            })
            .set_body_json(json!({ "results": [] }))
        })
        .mount(&bad)
        .await;
    let said = gtm_connections::hubspot_key::check(&bad.uri(), "not-a-real-hubspot-key")
        .await
        .expect_err("no scope");
    assert!(said.contains("crm.objects.contacts.read"), "{said}");
    *phase.lock().expect("p") = "load";

    // Zoho CRM: first load over page tokens, deals, then 450 accounts, contacts, leads; deal → Corvane's account, won.
    let f6 = company(&db, "F Co", "f.com").await;
    connect(&db, &f6, "zoho-crm").await;
    link::sync_warehouse(&db, &f6).await.expect("link");
    run_until_ok(&w, &f6, "zoho_crm", 6).await;
    type Deal = (String, Option<bool>, Option<String>, f64, String);
    let zd: Vec<Deal> = sqlx::query_as("select d.name, d.won, d.heard_about, d.amount::float8, e.key from wh.deals d join entities e on e.id = d.account_id where d.company_id::text = $1")
        .bind(&f6).fetch_all(&db).await.expect("zd");
    assert_eq!(
        zd,
        vec![(
            "Corvane annual".into(),
            Some(true),
            Some("Webinar".into()),
            9000.,
            "corvanelabs.com".into()
        )]
    );
    assert_eq!(count(&db, "select count(*) from wh.raw where company_id::text = $1 and source = 'zoho_crm' and object = 'account'", &f6).await, 450);
    // After that only changes (If-Modified-Since; nothing changed = no data); a deal lost later updates.
    w.run_sync(&f6, "zoho_crm").await.expect("changes");
    let last = zh.lock().expect("zh").last().cloned().expect("last");
    assert!(param(&last, "If-Modified-Since").is_some());
    let won: Vec<Option<bool>> =
        sqlx::query_scalar("select won from wh.deals where company_id::text = $1")
            .bind(&f6)
            .fetch_all(&db)
            .await
            .expect("won");
    assert_eq!(won, vec![Some(false)]);
    let since = source_row(&db, &f6, "zoho_crm").await.2["since"]["Deals"].clone();
    assert_eq!(since, "2099-01-01T04:30:00.000Z");
    // Low daily credits: stops until tomorrow, the customer's own Zoho use stays safe.
    *phase.lock().expect("p") = "zoho_low";
    w.run_sync(&f6, "zoho_crm").await.expect("low");
    assert_eq!(source_row(&db, &f6, "zoho_crm").await.0, "ok");
    assert!(booked(&db, &f6, "zoho_crm").await > 30. * 60.);
    // CRM facts name the CRM.
    let ff = facts::warehouse_facts(&db, &f6, Some(&["crm"]))
        .await
        .expect("facts");
    assert_eq!(ff[0].lines[0], "Source: Zoho CRM");
}

// ---- LinkedIn Ads, Google Ads (our own sign-ins) and Bing (the pasted key) ----------------------------------------
#[tokio::test(flavor = "multi_thread")]
async fn own_sign_ins_and_bing() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let fake = MockServer::start().await;
    let yday = (Utc::now() - Duration::days(2)).date_naive();
    let ymd = |d: chrono::NaiveDate| json!({ "year": chrono::Datelike::year(&d), "month": chrono::Datelike::month(&d), "day": chrono::Datelike::day(&d) });
    let li_qs = Arc::new(Mutex::new(Vec::<String>::new()));
    let lq = li_qs.clone();
    let slow = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let sl = slow.clone();
    let start = ymd(yday);
    Mock::given(method("GET")).and(path("/adAnalytics")).respond_with(move |r: &Request| {
        let q = r.url.query().unwrap_or("").to_owned();
        lq.lock().expect("q").push(q.clone());
        if sl.load(Ordering::SeqCst) {
            return ResponseTemplate::new(429).set_body_json(json!({ "message": "Too many requests" }));
        }
        if q.contains("pivot=ACCOUNT") {
            return ResponseTemplate::new(200).set_body_json(json!({ "elements": [{ "approximateMemberReach": 4200 }] }));
        }
        ResponseTemplate::new(200).set_body_json(json!({ "elements": [{ "dateRange": { "start": start, "end": start }, "pivotValues": ["urn:li:sponsoredCampaign:55"],
            "costInLocalCurrency": "31.456", "impressions": 1000, "clicks": 20, "oneClickLeads": 0 }] }))
    }).mount(&fake).await;
    Mock::given(method("GET"))
        .and(path("/adAccounts/777/adCampaigns"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({ "elements": [{ "id": 55, "name": "Q4 retargeting", "status": "ACTIVE" }] }),
        ))
        .mount(&fake)
        .await;
    let d = yday.format("%Y-%m-%d").to_string();
    Mock::given(method("POST")).and(path_regex(r"^/customers/1234567890/googleAds:searchStream$")).respond_with(move |r: &Request| {
        let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
        let q = b["query"].as_str().unwrap_or("");
        if q.contains("segments.date") {
            ResponseTemplate::new(200).set_body_json(json!([{ "results": [{ "segments": { "date": d }, "campaign": { "id": "9" }, "metrics": { "costMicros": "12345678", "impressions": "100", "clicks": "7", "conversions": 2.5, "conversionsValue": 100.123 } }] }]))
        } else {
            ResponseTemplate::new(200).set_body_json(json!([{ "results": [{ "campaign": { "id": "9", "name": "Brand · Search", "status": "ENABLED", "advertisingChannelType": "SEARCH" } }] }]))
        }
    }).mount(&fake).await;
    let ms = (yday
        .and_hms_opt(0, 0, 0)
        .expect("t")
        .and_utc()
        .timestamp_millis())
    .to_string();
    let bing_date = format!("/Date({ms})/");
    let bing_slow = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let bs = bing_slow.clone();
    Mock::given(method("GET")).and(path_regex(r"^/bing/")).respond_with(move |r: &Request| {
        if bs.load(Ordering::SeqCst) {
            return ResponseTemplate::new(429);
        }
        let d = match r.url.path() {
            "/bing/GetUserSites" => json!([{ "Url": "https://acme.com/", "IsVerified": true }]),
            "/bing/GetRankAndTrafficStats" => json!([{ "Date": bing_date, "Clicks": 5, "Impressions": 50 }]),
            "/bing/GetQueryStats" => json!([{ "Query": "acme", "Date": bing_date, "Clicks": 3, "Impressions": 30, "AvgImpressionPosition": 3.456 }]),
            _ => json!([{ "Query": "https://acme.com/a", "Date": bing_date, "Clicks": 2, "Impressions": 20, "AvgImpressionPosition": 0 }]),
        };
        ResponseTemplate::new(200).set_body_json(json!({ "d": d }))
    }).mount(&fake).await;
    let w = wh_on(&db, &fake.uri());

    // LinkedIn Ads: picking an ad account turns the sync on; whole account by campaign per day, reach per month.
    let c3 = company(&db, "C3", "c3.com").await;
    let tokens = json!({ "access": "li_tok", "expires": (Utc::now() + Duration::days(30)).timestamp_millis() });
    sqlx::query("insert into abm_linkedin (company_id, sealed, status, ad_account_id, currency) values ($1, $2, 'active', '777', 'USD')")
        .bind(&c3).bind(gtm_areas::abm_linkedin::util::seal(&gtm_auth::sealed::Keys::fixed(gtm_auth::sealed::Purpose::Abm, [7u8; 32]), &format!("abm_linkedin|{c3}"), &tokens).expect("seal")).execute(&db).await.expect("li");
    link::sync_warehouse(&db, &c3).await.expect("link");
    assert!(source_row(&db, &c3, "linkedin_ads").await.3);
    start_at(&db, &c3, "linkedin_ads", 40).await;
    let lruns = run_until_ok(&w, &c3, "linkedin_ads", 4).await;
    assert_eq!(lruns, 2);
    let q0 = li_qs.lock().expect("q")[0].clone();
    assert!(
        q0.contains("sponsoredAccount%3A777")
            && q0.contains("pivot=CAMPAIGN")
            && q0.contains("timeGranularity=DAILY"),
        "{q0}"
    );
    let sp: Vec<f64> = sqlx::query_scalar("select value::float8 from wh.metrics_daily where company_id::text = $1 and source = 'linkedin_ads' and metric = 'spend'").bind(&c3).fetch_all(&db).await.expect("spend");
    assert_eq!(sp, vec![31.46]);
    let reach: Vec<f64> = sqlx::query_scalar("select value::float8 from wh.metrics_daily where company_id::text = $1 and metric = 'reach' and dims->>'period' = 'month'").bind(&c3).fetch_all(&db).await.expect("reach");
    assert!(!reach.is_empty() && reach[0] == 4200.);
    assert_eq!(count(&db, "select count(*) from wh.raw where company_id::text = $1 and source = 'linkedin_ads' and object = 'campaign'", &c3).await, 1);
    // LinkedIn's "slow down" waits 15 minutes, not a failure.
    slow.store(true, Ordering::SeqCst);
    w.run_sync(&c3, "linkedin_ads").await.expect("slow");
    assert!(booked(&db, &c3, "linkedin_ads").await >= 14. * 60.);
    assert_eq!(source_row(&db, &c3, "linkedin_ads").await.0, "ok");
    // Disconnecting pauses it.
    sqlx::query("update abm_linkedin set status = 'off' where company_id = $1")
        .bind(&c3)
        .execute(&db)
        .await
        .expect("off");
    link::sync_warehouse(&db, &c3).await.expect("link");
    assert!(!source_row(&db, &c3, "linkedin_ads").await.3);

    // Google Ads: the picked accounts' history; spend from micros, clicks, conversions and value; names saved.
    let g = company(&db, "G Co", "g.com").await;
    let mut iv = [0u8; 12];
    iv[0] = 1;
    let sealed = gtm_auth::compat::seal(&[7u8; 32], &iv, json!({ "access": "gtok", "refresh": "r", "expires": (Utc::now() + Duration::hours(2)).timestamp_millis(), "email": "ads@g.com" }).to_string().as_bytes()).expect("seal");
    sqlx::query("insert into client_secrets (workspace_id, name, value) values ($1::uuid, 'google_ads_oauth', $2)").bind(&g).bind(sealed).execute(&db).await.expect("tok");
    sqlx::query("insert into connections (company_id, tool_key, provider, status, prefs) values ($1::uuid, 'google-ads', 'native', 'active', $2)")
        .bind(&g).bind(json!({ "accounts": [{ "id": "1234567890", "name": "Main", "via": "", "manager": false, "currency": "USD", "test": false }] }))
        .execute(&db).await.expect("conn");
    link::sync_warehouse(&db, &g).await.expect("link");
    start_at(&db, &g, "google_ads", 30).await;
    run_until_ok(&w, &g, "google_ads", 3).await;
    let ga: Vec<(String, f64)> = sqlx::query_as("select metric, value::float8 from wh.metrics_daily where company_id::text = $1 and source = 'google_ads' order by metric").bind(&g).fetch_all(&db).await.expect("ga");
    assert_eq!(
        ga,
        vec![
            ("clicks".into(), 7.),
            ("conversion_value".into(), 100.12),
            ("conversions".into(), 2.5),
            ("impressions".into(), 100.),
            ("spend".into(), 12.35)
        ]
    );
    let gcur = source_row(&db, &g, "google_ads").await.2;
    assert_eq!(
        (gcur["key"].as_str(), gcur["currency"].as_str()),
        (Some("1234567890"), Some("USD"))
    );
    assert!(gcur["names_at"].is_string());
    let gf = facts::fact_lines(
        &facts::warehouse_facts(&db, &g, Some(&["google_ads"]))
            .await
            .expect("facts"),
    )
    .join("\n");
    assert!(gf.contains("Google Ads, last 30 days: spend USD 12, 100 impressions, 7 clicks (USD 2 a click), 3 conversions (USD 5 a conversion), conversion value USD 100"), "{gf}");
    assert!(gf.contains("Brand · Search USD 12, 3 conversions"), "{gf}");
    // No picked accounts: not connected.
    sqlx::query("update connections set prefs = '{}' where company_id::text = $1")
        .bind(&g)
        .execute(&db)
        .await
        .expect("unpick");
    w.run_sync(&g, "google_ads").await.expect("none");
    assert_eq!(
        source_row(&db, &g, "google_ads").await.1.as_deref(),
        Some("Not connected · connect it again")
    );

    // Bing: daily site clicks/impressions and weekly searches and pages (position from impressions).
    let bco = company(&db, "B Co", "acme.com").await;
    sqlx::query("insert into client_secrets (workspace_id, name, value) values ($1::uuid, 'BING_WEBMASTER_API_KEY', 'key1234567890abcdef')").bind(&bco).execute(&db).await.expect("key");
    sqlx::query("insert into connections (company_id, tool_key, provider, status) values ($1::uuid, 'bing-webmaster', 'native', 'active')").bind(&bco).execute(&db).await.expect("conn");
    link::sync_warehouse(&db, &bco).await.expect("link");
    start_at(&db, &bco, "bing_webmaster", 30).await;
    run_until_ok(&w, &bco, "bing_webmaster", 1).await;
    let bm: Vec<(String, String, f64)> = sqlx::query_as("select coalesce(dims->>'query', dims->>'page', ''), metric, value::float8 from wh.metrics_daily where company_id::text = $1 and source = 'bing_webmaster' order by 1, 2")
        .bind(&bco).fetch_all(&db).await.expect("bing");
    assert_eq!(
        bm,
        vec![
            ("".into(), "clicks".into(), 5.),
            ("".into(), "impressions".into(), 50.),
            ("acme".into(), "clicks".into(), 3.),
            ("acme".into(), "impressions".into(), 30.),
            ("acme".into(), "position".into(), 3.46),
            ("https://acme.com/a".into(), "clicks".into(), 2.),
            ("https://acme.com/a".into(), "impressions".into(), 20.),
        ]
    );
    assert_eq!(
        source_row(&db, &bco, "bing_webmaster").await.2["site"],
        "https://acme.com/"
    );
    let bf = facts::fact_lines(
        &facts::warehouse_facts(&db, &bco, Some(&["bing"]))
            .await
            .expect("facts"),
    )
    .join("\n");
    assert!(
        bf.contains("5 clicks (new vs the 28 days before), 50 impressions"),
        "{bf}"
    );
    bing_slow.store(true, Ordering::SeqCst);
    w.run_sync(&bco, "bing_webmaster").await.expect("slow");
    assert!(booked(&db, &bco, "bing_webmaster").await >= 59. * 60.);
    assert_eq!(source_row(&db, &bco, "bing_webmaster").await.0, "ok");
}
