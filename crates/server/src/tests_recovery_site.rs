//! Recovery of the paid website read (`/api/site/read`) after the app is quit mid-read, against real Postgres with
//! every outside call faked: the read is a saved job before it runs, its id still answers for its company after the
//! restart (and for no other), it carries on from what it had (no page list or page bought again) and the cost lands.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use gtm_areas::competitors::net::{BoxFut, DataCall, DataResponse, Fetched, Net};
use serde_json::{Value, json};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use tower::ServiceExt;

/// Every outside data call answered; the first brand lookup never answers (the app is quit while it waits).
struct Fake {
    calls: Mutex<Vec<String>>,
    brand: AtomicUsize,
}
fn ok(body: Value) -> DataResponse {
    DataResponse {
        status: 200,
        body,
        cost_usd: 0.001,
        call_id: Some("c1".into()),
        treg_error: false,
        pending: false,
        served_by: None,
        metered: false,
    }
}
impl Net for Fake {
    fn fetch<'a>(
        &'a self,
        _url: &'a str,
        _accept: &'a str,
        _t: u64,
    ) -> BoxFut<'a, Option<Fetched>> {
        Box::pin(async { None })
    }
    fn data_connected(&self, _company: &str) -> bool {
        true
    }
    fn data(&self, c: DataCall) -> BoxFut<'_, Result<DataResponse, String>> {
        Box::pin(async move {
            self.calls.lock().expect("lock").push(c.endpoint.clone());
            Ok(match c.endpoint.as_str() {
                "treg.web.map" => ok(
                    json!({ "output": { "results": ["https://fernway.com/pricing", "https://fernway.com/customers"] } }),
                ),
                "treg.web.extract" => {
                    let url = c.body["url"].as_str().unwrap_or("");
                    let path = url.split_once("fernway.com").map_or("", |x| x.1);
                    ok(
                        json!({ "output": { "pages": [{ "markdown": format!("# Page {path}\nClose your books faster."), "metadata": { "language": "en" } }] } }),
                    )
                }
                "branddev.brand.retrieve-simplified" => {
                    if self.brand.fetch_add(1, Ordering::SeqCst) == 0 {
                        std::future::pending::<()>().await;
                    }
                    ok(json!({ "brand": { "title": "Fernway Inc", "colors": ["#112233"] } }))
                }
                "treg.web.extract.structured" => {
                    if c.body["url"].as_str().unwrap_or("").contains("customers") {
                        ok(
                            json!({ "output": { "data": [{ "proof": ["Acme closed 3 days faster"] }] } }),
                        )
                    } else {
                        ok(
                            json!({ "output": { "data": [{ "company": "Fernway", "pitch": "Close software for finance teams", "offerings": [{ "name": "Close Manager", "line": "x" }], "buyers": "Controllers", "proof": [], "tone": "Plain" }] } }),
                        )
                    }
                }
                "serpstat.google.domain.competitors" => ok(
                    json!({ "result": { "data": [{ "domain": "rival.com", "common": 12 }, { "domain": "closeco.io", "common": 3 }, { "domain": "third.com", "common": 1 }] } }),
                ),
                "openrouter.ai-judge.decide" => ok(
                    json!({ "answers": { "c0": { "noul": 0.9 }, "c1": { "noul": 0.2 }, "c2": { "noul": 0.7 } } }),
                ),
                "exa.web.answer" => ok(
                    json!({ "answer": { "competitors": [{ "domain": "fourth.com", "sells": "Close tools" }] } }),
                ),
                e => return Err(format!("unexpected {e}")),
            })
        })
    }
    fn write<'a>(
        &'a self,
        _u: &'a str,
        _c: &'a str,
        _p: &'a str,
        _s: Option<&'a str>,
        _t: u64,
    ) -> BoxFut<'a, Result<String, gtm_ai::Error>> {
        Box::pin(async { Err(gtm_ai::Error::new("no")) })
    }
    fn see<'a>(
        &'a self,
        _u: &'a str,
        _c: &'a str,
        _p: &'a str,
        _i: Vec<Vec<u8>>,
    ) -> BoxFut<'a, Result<(String, String), String>> {
        Box::pin(async { Err("no".into()) })
    }
}

fn no_style(_o: String, _d: String) -> BoxFut<'static, Option<gtm_areas::site::style::SiteStyle>> {
    Box::pin(async { None })
}

#[tokio::test]
async fn recovery_paid_read_resumes_after_restart() {
    paid_read_after("4 minutes").await;
}
#[tokio::test]
async fn recovery_paid_read_resumes_after_a_night_closed() {
    paid_read_after("10 hours").await;
}
#[tokio::test]
async fn recovery_paid_read_resumes_after_three_days_closed() {
    paid_read_after("3 days").await;
}
/// The app was closed for `away` in the middle of a paid read.
async fn paid_read_after(away: &str) {
    // One at a time: a kind of job has one runner in a process, so two of these would carry on each other's reads.
    static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _one = ONE.lock().await;
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    sqlx::query("insert into workspaces (name) values ('Fernway')")
        .execute(&db)
        .await
        .expect("ws");
    gtm_areas::site::reader::set_style_reader(Some(no_style));
    let fake = std::sync::Arc::new(Fake {
        calls: Mutex::new(vec![]),
        brand: AtomicUsize::new(0),
    });
    let mut api = crate::api::Api::from_env(db.clone());
    api.comp.net = fake.clone();
    let comp = api.comp.clone();
    let app = crate::api::routes(api, true);
    let call = |m: &str, uri: &str, body: Value| {
        let app = app.clone();
        let req = Request::builder()
            .method(m)
            .uri(uri)
            .header("content-type", "application/json")
            .header("x-forwarded-for", "9.9.9.8")
            .body(Body::from(if body.is_null() {
                String::new()
            } else {
                body.to_string()
            }))
            .expect("req");
        async move {
            let res = app.oneshot(req).await.expect("res");
            let st = res.status();
            let b = axum::body::to_bytes(res.into_body(), 1 << 22)
                .await
                .expect("body");
            (
                st,
                serde_json::from_slice::<Value>(&b).unwrap_or(Value::Null),
            )
        }
    };
    let count = |e: &str| {
        fake.calls
            .lock()
            .expect("lock")
            .iter()
            .filter(|c| *c == e)
            .count()
    };

    // A full read: its pages are read, then the brand lookup never answers (the app is quit right then).
    let (st, v) = call("POST", "/api/site/read", json!({ "url": "fernway.com" })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let id = v["id"].as_str().expect("id").to_owned();
    let mut job = Value::Null;
    for _ in 0..250 {
        job = call("GET", &format!("/api/site/read?id={id}"), Value::Null)
            .await
            .1;
        if job["steps"][1]["state"] == "running" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(job["steps"][0]["state"], "done", "{job}");
    assert_eq!(job["steps"][1]["state"], "running", "{job}");
    assert_eq!((count("treg.web.map"), count("treg.web.extract")), (1, 3));

    // The restart: this process is gone, the saved row is all that's left (nobody has beaten it for 4 minutes). The
    // same read under the id the screen holds; a copy owned by another company shows that ownership comes from the row.
    // Its own id for each time away: these run side by side, and one process carries an id on once.
    let copy = &format!("sr_restartedread{}", away.replace(' ', ""));
    let saved = sqlx::query("insert into durable_jobs (id, kind, owner, state, input, progress, beat, started_at) select $2, kind, owner, state, input, progress, now() - $3::text::interval, now() - $3::text::interval from durable_jobs where id = $1")
        .bind(&id)
        .bind(copy)
        .bind(away)
        .execute(&db)
        .await
        .expect("copy")
        .rows_affected();
    assert_eq!(
        saved, 1,
        "the read is a saved job before it runs, not only in memory"
    );
    let other = "sr_anothercompany1";
    sqlx::query("insert into durable_jobs (id, kind, owner, state, input, progress) select $2, kind, 'someone-else', 'done', input, progress from durable_jobs where id = $1")
        .bind(&id)
        .bind(other)
        .execute(&db)
        .await
        .expect("other");
    let get = |id: &str| call("GET", &format!("/api/site/read?id={id}"), Value::Null);
    let (st, v) = get(copy).await;
    assert_eq!(
        (st, v["status"].as_str()),
        (StatusCode::OK, Some("running")),
        "{v}"
    );
    assert!(
        v.get("paid").is_none(),
        "what it saved for itself stays inside: {v}"
    );
    assert_eq!(
        get(other).await.0,
        StatusCode::NOT_FOUND,
        "another company's read"
    );

    // The worker carries it on: nothing it had is bought again, the rest is, and the whole cost lands.
    gtm_areas::durable::define(
        gtm_areas::site::reader::JOB_KIND,
        gtm_areas::site::reader::runner(comp),
    );
    assert_eq!(gtm_areas::durable::resume(&db).await.expect("resume"), 1);
    let mut job = Value::Null;
    for _ in 0..500 {
        job = get(copy).await.1;
        if job["status"] != "running" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(job["status"], "done", "{job}");
    assert_eq!(job["result"]["company"], "Fernway Inc", "{job}");
    assert_eq!(
        (count("treg.web.map"), count("treg.web.extract")),
        (1, 3),
        "the page list and the pages weren't bought again"
    );
    let mut cost = 0f64;
    for _ in 0..100 {
        cost = sqlx::query_scalar("select coalesce(usd_cost, 0)::float8 from ledger where action_key = 'workspace.site_read'")
            .fetch_one(&db)
            .await
            .expect("cost");
        if cost > 0. {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    // Every answered call once ($0.001 each); the lookup that never answered cost nothing.
    let paid = (fake.calls.lock().expect("lock").len() - 1) as f64 * 0.001;
    assert!((cost - paid).abs() < 1e-9, "cost {cost}, paid {paid}");
    // Carried on for good, not once more: one ledger row, settled.
    let rows: Vec<String> =
        sqlx::query_scalar("select status from ledger where action_key = 'workspace.site_read'")
            .fetch_all(&db)
            .await
            .expect("rows");
    assert_eq!(rows, vec!["settled".to_owned()]);

    // A read that stops again and again ends, and what it had spent is recorded.
    let stuck = "sr_stoppedagain01";
    let hold: String = sqlx::query_scalar(
        "insert into ledger (company_id, user_id, agent, action_key, credits, ref, status) select id, 'me', 'workspace', 'workspace.site_read', 25, 'stuck', 'reserved' from workspaces limit 1 returning id::text",
    )
    .fetch_one(&db)
    .await
    .expect("hold");
    sqlx::query("insert into durable_jobs (id, kind, owner, state, input, progress, beat, runs) select $2, kind, owner, 'running', jsonb_set(input, '{costRow}', to_jsonb($3::text)), jsonb_set(progress, '{paid,spent}', '0.25'), now() - interval '4 minutes', 10 from durable_jobs where id = $1")
        .bind(copy)
        .bind(stuck)
        .bind(&hold)
        .execute(&db)
        .await
        .expect("stuck");
    assert_eq!(gtm_areas::durable::resume(&db).await.expect("resume"), 0);
    let (status, usd): (String, f64) =
        sqlx::query_as("select status, usd_cost::float8 from ledger where id::text = $1")
            .bind(&hold)
            .fetch_one(&db)
            .await
            .expect("hold");
    assert_eq!((status.as_str(), usd), ("settled", 0.25));
}
