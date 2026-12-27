//! Work that buys data asks for its money first: a refused
//! hold stops it before any paid request, never "carry on without one".
use axum::body::Body;
use axum::http::{Request, StatusCode};
use gtm_areas::competitors::net::{BoxFut, DataCall, DataResponse, Fetched, Net};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

/// A data service that notes what it was asked.
#[derive(Default)]
pub(crate) struct Fake(Mutex<Vec<String>>);
impl Fake {
    pub fn asked(&self) -> Vec<String> {
        self.0.lock().expect("asked").clone()
    }
}
impl Net for Fake {
    fn fetch<'a>(&'a self, _: &'a str, _: &'a str, _: u64) -> BoxFut<'a, Option<Fetched>> {
        Box::pin(async { None })
    }
    fn data_connected(&self, _: &str) -> bool {
        true
    }
    fn data(&self, c: DataCall) -> BoxFut<'_, Result<DataResponse, String>> {
        Box::pin(async move {
            self.0.lock().expect("asked").push(c.endpoint.clone());
            Ok(DataResponse {
                status: 200,
                body: json!({ "ads": [], "output": { "results": [], "pages": [] } }),
                cost_usd: 0.001,
                call_id: None,
                treg_error: false,
                pending: false,
                served_by: None,
                metered: false,
            })
        })
    }
    fn write<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: &'a str,
        _: Option<&'a str>,
        _: u64,
    ) -> BoxFut<'a, Result<String, gtm_ai::Error>> {
        Box::pin(async { Err(gtm_ai::Error::new("no")) })
    }
    fn see<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: &'a str,
        _: Vec<Vec<u8>>,
    ) -> BoxFut<'a, Result<(String, String), String>> {
        Box::pin(async { Err("no".into()) })
    }
}

pub(crate) struct World {
    _pg: gtm_db::testing::TempPg,
    pub db: gtm_db::PgPool,
    pub co: String,
    pub api: crate::api::Api,
    pub fake: Arc<Fake>,
}
pub(crate) async fn world() -> Option<World> {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("workspace");
    gtm_engine::ledger::ensure_prices(&db)
        .await
        .expect("prices");
    let fake = Arc::new(Fake::default());
    let mut api = crate::api::Api::from_env(db.clone());
    api.comp.net = fake.clone();
    Some(World {
        _pg: pg,
        db,
        co,
        api,
        fake,
    })
}
impl World {
    /// Every hold is refused from now on (a plan that can't spend, a database that can't answer).
    async fn refuse_holds(&self) {
        sqlx::raw_sql("create function no_hold() returns trigger language plpgsql as $$ begin raise exception 'no hold'; end $$; create trigger no_hold before insert on ledger for each row execute function no_hold()")
            .execute(&self.db)
            .await
            .expect("trigger");
    }
    pub async fn post(&self, uri: &str, body: Value) -> (StatusCode, Value) {
        let res = crate::api::routes(self.api.clone(), true)
            .oneshot(
                Request::post(uri)
                    .header("content-type", "application/json")
                    .header("x-forwarded-for", "9.9.9.9")
                    .header("origin", "http://localhost")
                    .body(Body::from(body.to_string()))
                    .expect("request"),
            )
            .await
            .expect("response");
        let st = res.status();
        let b = axum::body::to_bytes(res.into_body(), 1 << 20)
            .await
            .expect("body");
        (st, serde_json::from_slice(&b).unwrap_or(Value::Null))
    }
    /// A job of a paused plan.
    async fn paused_job(&self) -> String {
        let plan: String = sqlx::query_scalar("insert into goal_plans (company_id, goal, title, state, limit_usd, round) values ($1::uuid, 'g', 'Autumn push', 'paused', 50, 1) returning id::text")
            .bind(&self.co)
            .fetch_one(&self.db)
            .await
            .expect("plan");
        sqlx::query_scalar("insert into jobs (company_id, kind, state, plan_id, plan_round, plan_step, plan_attempt) values ($1::uuid, 'test.job', 'running', $2::uuid, 1, 0, 0) returning id::text")
            .bind(&self.co)
            .bind(&plan)
            .fetch_one(&self.db)
            .await
            .expect("job")
    }
}

/// Area 7: a website read whose hold is refused buys nothing.
#[tokio::test]
async fn area7_a_site_read_without_its_hold_does_not_start() {
    let Some(w) = world().await else { return };
    w.refuse_holds().await;
    let (st, v) = w
        .post("/api/site/read", json!({ "url": "fernway.com" }))
        .await;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert_eq!(w.fake.asked(), Vec::<String>::new());
    assert!(!st.is_success(), "{st} {v}");
}

/// Area 7: the weekly re-read is held too: for a paused plan it buys nothing.
#[tokio::test]
async fn area7_a_reread_asks_first() {
    let Some(w) = world().await else { return };
    let job = w.paused_job().await;
    gtm_engine::ledger::for_job(
        &job,
        gtm_areas::site::reader::reread_changed_pages(&w.api.comp, &w.co, "fernway.com"),
    )
    .await;
    assert_eq!(w.fake.asked(), Vec::<String>::new());
}

/// Area 8: an infographic whose hold is refused isn't made.
#[tokio::test]
async fn area8_an_infographic_without_its_hold_does_not_start() {
    let Some(w) = world().await else { return };
    w.refuse_holds().await;
    let (st, v) = w
        .post(
            "/api/infographics/make",
            json!({ "look": { "id": "pop" }, "source": { "kind": "idea", "text": "Renewals" }, "who": { "name": "Ana" }, "brand": { "name": "Fernway", "colors": ["#1F3A5F"] } }),
        )
        .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{v}");
    assert!(v["job"].is_null(), "{v}");
}

/// The brand check asks before its searches, not after.
#[tokio::test]
async fn review12_1_a_brand_check_asks_first() {
    let Some(w) = world().await else { return };
    sqlx::query("insert into company_state (company_id, key, doc, version, updated_by) values ($1, 'search', $2::jsonb, 1, 't')")
        .bind(&w.co)
        .bind(json!({ "context": { "site": "fernway.com", "company": "Fernway" } }))
        .execute(&w.db)
        .await
        .expect("profile");
    let job = w.paused_job().await;
    let r = gtm_engine::ledger::for_job(
        &job,
        gtm_areas::ads::brand_watch::check_now(&w.api.comp, &w.co, "u1"),
    )
    .await;
    assert!(r.is_err(), "{r:?}");
    assert_eq!(w.fake.asked(), Vec::<String>::new());
}
