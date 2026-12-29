//! The website read routes (`/api/site/*`) against real Postgres, every outside call faked: a full read (pages, brand,
//! what they sell, competitors judged and topped up by web search), the cached read, the limits, the weekly re-read
//! and its changes, the style read, the worker tick.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use gtm_areas::competitors::net::{BoxFut, DataCall, DataResponse, Fetched, Net};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

struct Fake {
    connected: AtomicBool,
    /// Bumped to make every page read differently (the weekly re-read sees changes).
    version: AtomicUsize,
    calls: Mutex<Vec<(String, String)>>,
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
        self.connected.load(Ordering::SeqCst)
    }
    fn data(&self, c: DataCall) -> BoxFut<'_, Result<DataResponse, String>> {
        Box::pin(async move {
            self.calls
                .lock()
                .expect("lock")
                .push((c.endpoint.clone(), c.key.clone()));
            let v = self.version.load(Ordering::SeqCst);
            Ok(match c.endpoint.as_str() {
                "treg.web.map" => ok(
                    json!({ "output": { "results": ["https://fernway.com/pricing", { "url": "https://www.fernway.com/customers/" }, "https://fernway.com/blog/post", "https://other.com/x", "https://fernway.com/privacy"] } }),
                ),
                "treg.web.extract" => {
                    let url = c.body["url"].as_str().unwrap_or("");
                    let path = url.split_once("fernway.com").map_or("", |x| x.1);
                    let text = if path == "/pricing" {
                        format!("Plans from $49 a month. Version {v}.")
                    } else {
                        format!(
                            "# Page {path}\nClose your books faster. Version {}.",
                            if path == "/" { v } else { 0 }
                        )
                    };
                    ok(
                        json!({ "output": { "pages": [{ "markdown": text, "metadata": { "language": "en" } }] } }),
                    )
                }
                "treg.web.extract.structured" => {
                    if c.body["url"].as_str().unwrap_or("").contains("customers") {
                        ok(
                            json!({ "output": { "data": [{ "proof": ["Acme closed 3 days faster", ""] }] } }),
                        )
                    } else if c.key.contains("reread") {
                        ok(
                            json!({ "output": { "data": { "proof": ["New: Beta Co cut close time 40%"] } } }),
                        )
                    } else {
                        ok(
                            json!({ "output": { "data": [{ "company": "Fernway", "pitch": "Close software for finance teams", "offerings": [{ "name": "Close Manager | AP Automation", "line": "x" }], "buyers": "Controllers at mid-size companies", "proof": ["Used by 400 teams"], "tone": "Plain and calm" }] } }),
                        )
                    }
                }
                "branddev.brand.retrieve-simplified" => {
                    assert!(
                        c.get && c.query.get("domain").map(String::as_str) == Some("fernway.com"),
                        "brand lookup is a GET"
                    );
                    ok(
                        json!({ "brand": { "title": "Fernway Inc", "logos": [{ "type": "logo", "mode": "dark", "url": "https://cdn.fernway.com/d.png" }, { "type": "logo", "url": "https://cdn.fernway.com/l.png" }], "colors": ["#112233", { "hex": "#ABCDEF" }, "bad"] } }),
                    )
                }
                "serpstat.google.domain.competitors" => ok(
                    json!({ "result": { "data": [{ "domain": "rival.com", "common": 12 }, { "domain": "www.linkedin.com", "common": 5 }, { "domain": "closeco.io", "common": 3 }, { "domain": "third.com", "common": 1 }] } }),
                ),
                "openrouter.ai-judge.decide" => ok(
                    json!({ "answers": { "c0": { "noul": 0.9 }, "c1": { "noul": 0.2 }, "c2": { "noul": 0.7 } } }),
                ),
                "exa.web.answer" => ok(
                    json!({ "answer": "Here: {\"competitors\":[{\"domain\":\"https://www.Fourth.com/x\",\"sells\":\"Close tools\"},{\"domain\":\"fernway.com\"},{\"domain\":\"rival.com\"}]}" }),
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

fn style_fake(_o: String, d: String) -> BoxFut<'static, Option<gtm_areas::site::style::SiteStyle>> {
    Box::pin(async move {
        (d == "fernway.com").then(|| gtm_areas::site::style::SiteStyle {
            fonts: Some(gtm_areas::site::style::SiteFonts {
                head: "Inter".into(),
                body: "Lora".into(),
                from: None,
            }),
            logos: gtm_areas::site::style::SiteLogos {
                light: Some("https://cdn.fernway.com/style.png".into()),
                dark: None,
            },
        })
    })
}

#[tokio::test]
async fn site_routes() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    gtm_areas::site::reader::set_style_reader(Some(style_fake));
    let fake = Arc::new(Fake {
        connected: AtomicBool::new(false),
        version: AtomicUsize::new(1),
        calls: Mutex::new(vec![]),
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
            .header("x-forwarded-for", "9.9.9.9, 10.0.0.1")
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

    // ---- read: refusals ----
    let r = call("POST", "/api/site/read", json!({ "url": "fernway.com" })).await;
    assert_eq!(
        r,
        (
            StatusCode::SERVICE_UNAVAILABLE,
            json!({ "error": "Reading websites isn't connected yet." })
        )
    );
    let refunded: i64 = sqlx::query_scalar("select count(*) from ledger where action_key = 'workspace.site_read' and status = 'refunded'").fetch_one(&db).await.expect("q");
    assert_eq!(refunded, 1, "a failed start gives the hold back");
    fake.connected.store(true, Ordering::SeqCst);
    let r = call("POST", "/api/site/read", json!({ "url": "localhost:3000" })).await;
    assert_eq!(
        r,
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "That isn't a public website" })
        )
    );
    let r = call("POST", "/api/site/read", Value::Null).await;
    assert_eq!(
        r,
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Enter your website, like yourcompany.com" })
        )
    );
    assert_eq!(
        call("GET", "/api/site/read?id=sr_nope", Value::Null).await,
        (StatusCode::NOT_FOUND, json!({ "error": "Not found" }))
    );
    assert_eq!(
        call("GET", "/api/site/read?id=sr_abcdefgh", Value::Null).await,
        (StatusCode::NOT_FOUND, json!({ "error": "Not found" }))
    );

    // ---- read: the whole thing ----
    let (st, v) = call(
        "POST",
        "/api/site/read",
        json!({ "url": "https://Fernway.com/pricing", "market": "Atlantis" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (v["domain"].clone(), v["cached"].clone()),
        (json!("fernway.com"), json!(false))
    );
    let id = v["id"].as_str().expect("id").to_owned();
    assert!(id.starts_with("sr_") && id.len() >= 9, "{id}");
    let mut job = Value::Null;
    for _ in 0..250 {
        let (_, j) = call("GET", &format!("/api/site/read?id={id}"), Value::Null).await;
        job = j;
        if job["status"] != "running" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(job["status"], "done", "{job}");
    assert!(job.get("error").is_none());
    assert_eq!(
        job["steps"],
        json!([
            { "key": "pages", "label": "Reading your pages", "state": "done", "count": 3, "of": 3 },
            { "key": "brand", "label": "Brand", "state": "done" },
            { "key": "sell", "label": "What you sell", "state": "done" },
            { "key": "competitors", "label": "Competitors", "state": "done" }
        ])
    );
    let r = &job["result"];
    assert_eq!(
        r["pages"],
        json!([{ "url": "https://fernway.com/", "title": "Page /" }, { "url": "https://fernway.com/pricing", "title": "Pricing" }, { "url": "https://fernway.com/customers", "title": "Page /customers" }])
    );
    assert_eq!(r["market"]["country"], "United States");
    assert_eq!(
        r["company"], "Fernway Inc",
        "the brand lookup's name wins over the page's"
    );
    assert_eq!(r["logoUrl"], "https://cdn.fernway.com/l.png");
    assert_eq!(r["logoDarkUrl"], "https://cdn.fernway.com/d.png");
    assert_eq!(r["colors"], json!(["#112233", "#ABCDEF"]));
    assert_eq!(r["fonts"], json!({ "head": "Inter", "body": "Lora" }));
    assert_eq!(r["pitch"], "Close software for finance teams");
    assert_eq!(
        r["offerings"],
        json!([{ "name": "Close Manager", "line": "", "url": "https://fernway.com/" }, { "name": "AP Automation", "line": "", "url": "https://fernway.com/" }])
    );
    assert_eq!(
        r["proof"],
        json!([{ "text": "Used by 400 teams", "url": "https://fernway.com/" }, { "text": "Acme closed 3 days faster", "url": "https://fernway.com/customers" }])
    );
    assert_eq!(
        r["competitors"],
        json!([
            { "domain": "rival.com", "why": "Ranks for the same searches · 12 shared keywords" },
            { "domain": "third.com", "why": "Ranks for the same searches · 1 shared keywords" },
            { "domain": "fourth.com", "why": "Close tools · found by web search" }
        ])
    );
    let day = gtm_areas::competitors::net::today();
    assert!(
        fake.calls
            .lock()
            .expect("lock")
            .iter()
            .any(|(e, k)| e == "treg.web.map" && *k == format!("site:fernway.com:map:{day}"))
    );
    let cached: i64 = sqlx::query_scalar(
        "select count(*) from site_reads where domain = 'fernway.com' and market = 'auto'",
    )
    .fetch_one(&db)
    .await
    .expect("q");
    assert_eq!(cached, 1);
    let pages: i64 = sqlx::query_scalar("select count(*) from site_pages where workspace_id = $1")
        .bind(&co)
        .fetch_one(&db)
        .await
        .expect("q");
    assert_eq!(pages, 3);
    // The hold is settled at once and carries the real cost when the read finishes.
    let mut cost = 0f64;
    for _ in 0..100 {
        cost = sqlx::query_scalar("select coalesce(usd_cost, 0)::float8 from ledger where action_key = 'workspace.site_read' and status = 'settled'").fetch_optional(&db).await.expect("q").unwrap_or(0.);
        if cost > 0. {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!((cost - 0.01).abs() < 1e-9, "{cost}");

    // ---- read: cached (free), then a competitors-only re-run for a new market ----
    let (st, v) = call("POST", "/api/site/read", json!({ "url": "fernway.com" })).await;
    assert_eq!((st, v["cached"].clone()), (StatusCode::OK, json!(true)));
    let (_, j) = call(
        "GET",
        &format!("/api/site/read?id={}", v["id"].as_str().expect("str")),
        Value::Null,
    )
    .await;
    assert_eq!(j["status"], "done");
    assert_eq!(
        j["steps"][0],
        json!({ "key": "pages", "label": "Reading your pages", "state": "done", "count": 3 })
    );
    let (st, v) = call(
        "POST",
        "/api/site/read",
        json!({ "url": "fernway.com", "only": "competitors", "market": "United Kingdom" }),
    )
    .await;
    assert_eq!((st, v["cached"].clone()), (StatusCode::OK, json!(false)));
    let mut j = Value::Null;
    for _ in 0..250 {
        j = call(
            "GET",
            &format!("/api/site/read?id={}", v["id"].as_str().expect("str")),
            Value::Null,
        )
        .await
        .1;
        if j["status"] != "running" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(j["result"]["market"]["country"], "United Kingdom");
    assert_eq!(j["result"]["market"]["signals"], json!(["you chose it"]));
    assert_eq!(j["result"]["competitors"].as_array().map(Vec::len), Some(3));
    assert!(fake.calls.lock().expect("lock").iter().any(|(e, k)| e
        == "serpstat.google.domain.competitors"
        && k.contains(":competitors:g_uk:")));

    // ---- read: limits (3 fresh reads per workspace an hour) ----
    sqlx::query("insert into rate_limits (key, window_start, count) values ($1, date_trunc('hour', now()), 3) on conflict (key, window_start) do update set count = 3").bind(format!("ws:{co}")).execute(&db).await.expect("limit");
    let r = call("POST", "/api/site/read", json!({ "url": "rival.com" })).await;
    assert_eq!(
        r,
        (
            StatusCode::TOO_MANY_REQUESTS,
            json!({ "error": "You've read a few sites in the last hour. Try again later, or fill these in yourself." })
        )
    );

    // ---- re-read ----
    assert_eq!(
        call("POST", "/api/site/reread", json!({})).await,
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Missing workspace" })
        )
    );
    assert_eq!(
        call(
            "POST",
            "/api/site/reread",
            json!({ "workspace": co, "domain": "fernway.com" })
        )
        .await,
        (StatusCode::OK, json!({ "change": null })),
        "nothing changed"
    );
    fake.version.store(2, Ordering::SeqCst);
    let (st, v) = call(
        "POST",
        "/api/site/reread",
        json!({ "workspace": co, "domain": "fernway.com" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let ch = &v["change"];
    // Pages come back in the order they were read (as Node's pool), so compare them sorted.
    let mut changed: Vec<String> = ch["pages"]
        .as_array()
        .expect("pages")
        .iter()
        .filter_map(|x| x.as_str().map(str::to_owned))
        .collect();
    changed.sort();
    assert_eq!(
        changed,
        ["https://fernway.com/", "https://fernway.com/pricing"],
        "{v}"
    );
    let mut facts: Vec<String> = ch["facts"]
        .as_array()
        .expect("facts")
        .iter()
        .map(|f| {
            format!(
                "{}|{}",
                f["text"].as_str().unwrap_or(""),
                f["url"].as_str().unwrap_or("")
            )
        })
        .collect();
    facts.sort();
    assert_eq!(
        facts,
        [
            "New: Beta Co cut close time 40%|https://fernway.com/",
            "New: Beta Co cut close time 40%|https://fernway.com/pricing"
        ]
    );
    assert!(
        ch["id"].as_str().expect("str").starts_with("sc_")
            && ch["id"].as_str().expect("str").len() == 19
    );
    sqlx::query("insert into rate_limits (key, window_start, count) values ($1, date_trunc('hour', now()), 4) on conflict (key, window_start) do update set count = 4").bind(format!("rr:{co}")).execute(&db).await.expect("limit");
    assert_eq!(
        call("POST", "/api/site/reread", json!({ "workspace": co })).await,
        (
            StatusCode::TOO_MANY_REQUESTS,
            json!({ "error": "Re-read a few times already this hour. Try again later." })
        )
    );

    // ---- changes ----
    assert_eq!(
        call("GET", "/api/site/changes", Value::Null).await,
        (StatusCode::OK, json!({ "changes": [] }))
    );
    let (_, v) = call(
        "GET",
        &format!("/api/site/changes?workspace={co}"),
        Value::Null,
    )
    .await;
    assert_eq!(v["changes"].as_array().map(Vec::len), Some(1));
    assert_eq!(v["changes"][0]["id"], ch["id"]);
    assert_eq!(v["changes"][0]["at"], ch["at"]);
    assert_eq!(
        call("POST", "/api/site/changes", json!({ "workspace": co })).await,
        (StatusCode::BAD_REQUEST, json!({ "error": "Bad request" }))
    );
    assert_eq!(
        call(
            "POST",
            "/api/site/changes",
            json!({ "workspace": "bad ws", "ids": [] })
        )
        .await
        .0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        call(
            "POST",
            "/api/site/changes",
            json!({ "workspace": co, "ids": [ch["id"], 5] })
        )
        .await,
        (StatusCode::OK, json!({ "ok": true }))
    );
    assert_eq!(
        call(
            "GET",
            &format!("/api/site/changes?workspace={co}"),
            Value::Null
        )
        .await
        .1,
        json!({ "changes": [] })
    );

    // ---- style ----
    assert_eq!(
        call("GET", "/api/site/style?domain=127.0.0.1", Value::Null).await,
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Use your website's name, not an IP address" })
        )
    );
    // Not live (the demo's site isn't real): nothing is read.
    assert_eq!(
        call("GET", "/api/site/style?domain=www.fernway.com", Value::Null).await,
        (StatusCode::OK, json!({ "style": null }))
    );
    assert_eq!(
        call("GET", "/api/site/style?domain=unknown.com", Value::Null).await,
        (StatusCode::OK, json!({ "style": null }))
    );
    sqlx::query("update rate_limits set count = 10 where key = 'style:fernway.com'")
        .execute(&db)
        .await
        .expect("limit");
    // Not live: answered before the hourly limit is counted.
    assert_eq!(
        call("GET", "/api/site/style?domain=fernway.com", Value::Null).await,
        (StatusCode::OK, json!({ "style": null }))
    );

    // ---- the weekly tick: sites read over 7 days ago ----
    assert_eq!(
        gtm_areas::site::reader::tick_site_reread(&comp).await,
        Ok(0)
    );
    sqlx::query("update site_pages set read_at = now() - interval '8 days'")
        .execute(&db)
        .await
        .expect("age");
    fake.version.store(3, Ordering::SeqCst);
    assert_eq!(
        gtm_areas::site::reader::tick_site_reread(&comp).await,
        Ok(1)
    );
    let n: i64 = sqlx::query_scalar("select count(*) from site_changes where workspace_id = $1")
        .bind(&co)
        .fetch_one(&db)
        .await
        .expect("q");
    assert_eq!(n, 2, "the tick recorded the new change");
    gtm_areas::site::reader::set_style_reader(None);
}
