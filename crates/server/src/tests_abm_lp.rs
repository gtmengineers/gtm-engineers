//! Route tests for ABM landing pages and 1:1 ads (real Postgres via `TempPg`; sign-in off = the local owner;
//! `WRITER=mock`-style writer and mock providers; every outside call faked). One file per part.

mod ads;
mod pages;
mod proof;
mod public;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{Value, json};
use tower::ServiceExt;

/// A test app: a fresh database with one company (Fernway), the routes, and the landing-page context.
pub struct T {
    pub _pg: gtm_db::testing::TempPg,
    pub db: gtm_db::PgPool,
    pub co: String,
    pub api: crate::api::Api,
    pub app: axum::Router,
}

/// A started test app, or None when Postgres binaries aren't there (the test then prints "skipped").
pub async fn start(name: &str) -> Option<T> {
    start_with(name, |_| {}).await
}
/// As `start`, with a chance to change the context (hooks, writer, files) before the routes are built.
pub async fn start_with(name: &str, f: impl FnOnce(&mut gtm_areas::abm_lp::Lp)) -> Option<T> {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let mut api = crate::api::Api::from_env(db.clone());
    let base = std::env::var("UPLOADS_DIR")
        .map_or_else(|_| std::env::temp_dir(), std::path::PathBuf::from);
    let dir = base.join(format!("abmlp-{name}-{}", std::process::id()));
    let files = gtm_files::Store {
        r2: None,
        local: dir,
        production: false,
    };
    let mut lp = gtm_areas::abm_lp::Lp::from_env(db.clone());
    lp.files = files;
    lp.ai = None;
    lp.providers = None;
    let mut env = (*lp.env).clone();
    env.mock = true;
    env.writer_mock = true;
    // Template pages publish as they are here; the publish check has its own test (pages.rs).
    env.no_sample_check = true;
    env.app_origin = "http://localhost:3300".into();
    env.tag_secret = "test-secret-0123456789".into();
    lp.env = std::sync::Arc::new(env);
    f(&mut lp);
    api.lp = lp;
    let app = crate::api::routes(api.clone(), true);
    Some(T {
        _pg: pg,
        db,
        co,
        api,
        app,
    })
}

impl T {
    /// JSON in, (status, JSON or `{"text": body}`) out.
    pub async fn call(&self, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
        let (st, _, b) = self
            .raw(
                method,
                uri,
                &[("content-type", "application/json")],
                if body.is_null() {
                    vec![]
                } else {
                    body.to_string().into_bytes()
                },
            )
            .await;
        let v = serde_json::from_slice(&b)
            .unwrap_or_else(|_| json!({ "text": String::from_utf8_lossy(&b) }));
        (st, v)
    }
    /// Any request: status, headers, body bytes.
    pub async fn raw(
        &self,
        method: &str,
        uri: &str,
        headers: &[(&str, &str)],
        body: Vec<u8>,
    ) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
        let mut req = Request::builder().method(method).uri(uri);
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let res = self
            .app
            .clone()
            .oneshot(req.body(Body::from(body)).expect("req"))
            .await
            .expect("res");
        let st = res.status();
        let h = res.headers().clone();
        let b = axum::body::to_bytes(res.into_body(), 50_000_000)
            .await
            .expect("body")
            .to_vec();
        (st, h, b)
    }
    /// The ABM document with target accounts (what `accountsOf` reads).
    pub async fn seed_accounts(&self, accounts: Value) {
        sqlx::query("insert into abm_flow (company_id, doc, version) values ($1, $2, 1) on conflict (company_id) do update set doc = excluded.doc")
            .bind(&self.co)
            .bind(json!({ "accounts": accounts }))
            .execute(&self.db)
            .await
            .expect("flow");
    }
}

/// Two target accounts with research, used across the tests.
pub fn two_accounts() -> Value {
    json!([
        { "id": "acc_1", "name": "Acme Logistics", "domain": "acme.com", "industry": "Logistics", "employees": 240, "stage": "aware",
          "report": { "business": { "text": "Acme runs freight brokerage across 40 states", "source": "acme.com" }, "motion": { "text": "Sales-led" }, "gaps": { "text": "Manual contract review slows deals" }, "signals": [{ "text": "Hiring 3 contract managers" }], "angle": { "text": "Faster contract review" } },
          "people": [{ "name": "Dana Reyes", "title": "VP Operations", "role": "Champion", "email": "dana@acme.com" }] },
        { "id": "acc_2", "name": "Birch Health", "domain": "birch.health", "industry": "Healthcare", "employees": 80, "stage": "target" }
    ])
}
