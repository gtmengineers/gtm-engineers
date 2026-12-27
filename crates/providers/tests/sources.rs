//! The app's `pipeline/providers/sources.check.ts`, in Rust: Settings › Where data comes from picks a source per kind;
//! pages, web search, rankings and AI answers go to the picked source on the company's own key and come back in treg's
//! shape; a picked source without its key says so; treg stays the default; mock mode never calls out. Every source is a
//! local stub (nothing leaves the machine). One test: the secret lookup and the sources' addresses are process-wide.
use base64::Engine;
use gtm_providers::sources::{self, Bases};
use gtm_providers::*;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

const CO: &str = "co-sources-check";
type Secrets = Arc<Mutex<HashMap<String, String>>>;

fn ok(v: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(v)
}
fn dfs(cost: f64, result: Value) -> ResponseTemplate {
    ok(
        json!({ "status_code": 20000, "cost": cost, "tasks": [{ "status_code": 20000, "cost": cost, "result": [result] }] }),
    )
}
fn basic(s: &str) -> String {
    format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(s)
    )
}
async fn stub() -> MockServer {
    let s = MockServer::start().await;
    let post = |p: &str| Mock::given(method("POST")).and(path(p.to_owned()));
    post("/v2/scrape")
        .respond_with(ok(json!({ "success": true, "data": { "markdown": "# Hello\n\nA page", "metadata": { "title": "Hello", "description": "A page", "statusCode": 200 } } })))
        .mount(&s)
        .await;
    post("/v2/search")
        .respond_with(ok(json!({ "success": true, "data": { "web": [
            { "url": "https://a.com", "title": "A", "description": "first", "position": 1 },
            { "url": "https://b.com", "title": "B", "description": "second" }] } })))
        .mount(&s)
        .await;
    post("/accounts/0123456789abcdef0123456789abcdef/browser-run/markdown")
        .respond_with(ok(
            json!({ "success": true, "result": "# From Cloudflare" }),
        ))
        .mount(&s)
        .await;
    post("/tool_router/session")
        .respond_with(ok(json!({ "session_id": "sess_1" })))
        .mount(&s)
        .await;
    post("/tool_router/session/sess_1/execute")
        .respond_with(ok(
            json!({ "data": { "markdown": "# From Composio", "metadata": { "title": "C" } } }),
        ))
        .mount(&s)
        .await;
    post("/serp/google/organic/live/advanced")
        .respond_with(dfs(0.004, json!({ "items": [
            { "type": "ai_overview", "markdown": "**Fernway** helps [[1]](https://x) track renewals", "references": [{ "url": "https://fernway.com/a", "domain": "fernway.com" }] },
            { "type": "organic", "rank_group": 1, "url": "https://juro.com/x", "title": "Juro", "description": "d", "breadcrumb": "https://juro.com" },
            { "type": "organic", "rank_group": 2, "url": "https://fernway.com/r", "title": "Fernway", "description": "e", "breadcrumb": "https://fernway.com" },
            { "type": "people_also_ask", "items": [{ "title": "What is CLM?" }] }] })))
        .mount(&s)
        .await;
    post("/keywords_data/google_ads/search_volume/live")
        .respond_with(dfs(0.09, json!({ "keyword": "clm", "search_volume": 900 })))
        .mount(&s)
        .await;
    post("/ai_optimization/chat_gpt/llm_responses/live")
        .respond_with(ok(json!({ "status_code": 20000, "cost": 0.03, "tasks": [{ "status_code": 20000, "result": [{
            "fan_out_queries": ["best clm"], "items": [{ "sections": [{ "text": "Fernway and Juro.", "annotations": [{ "url": "https://g2.com/x", "title": "G2" }] }] }] }] }] })))
        .mount(&s)
        .await;
    post("/backlinks/summary/live")
        .respond_with(dfs(
            0.02,
            json!({ "referring_domains": 420, "backlinks": 9000, "rank": 310 }),
        ))
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/appendix/user_data"))
        .and(header("authorization", basic("me@x.com:goodpass").as_str()))
        .respond_with(ok(
            json!({ "status_code": 20000, "tasks": [{ "result": [{ "money": { "balance": 12.5 } }] }] }),
        ))
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/appendix/user_data"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({ "status_code": 40100 })))
        .mount(&s)
        .await;
    post("/c4/md")
        .respond_with(ok(
            json!({ "success": true, "markdown": "# From Crawl4AI" }),
        ))
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/c4/health"))
        .respond_with(ok(json!({ "status": "ok" })))
        .mount(&s)
        .await;
    s
}
async fn last(s: &MockServer) -> Request {
    s.received_requests()
        .await
        .expect("requests")
        .pop()
        .expect("a request")
}
fn body(r: &Request) -> Value {
    serde_json::from_slice(&r.body).expect("json body")
}
fn hdr(r: &Request, k: &str) -> String {
    r.headers
        .get(k)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_owned()
}

#[tokio::test]
async fn sources_answer_in_tregs_shape_on_the_companys_key() {
    // Before the sources are stubbed: a Crawl4AI address that isn't the install admin's is checked like any outside
    // address, and a private one is refused before any connection.
    let e = sources::crawl4ai_health("http://127.0.0.1:11235", false)
        .await
        .expect_err("private");
    assert_eq!(e, "Couldn't reach your Crawl4AI server: check its address");
    let a = sources::via_crawl4ai("http://localhost:11235", None, "https://x.com", false).await;
    assert_eq!(
        (a.status, a.body),
        (
            502,
            json!({ "error": "Couldn't reach your Crawl4AI server: check its address" })
        )
    );

    let s = stub().await;
    sources::set_source_bases(Some(Bases {
        firecrawl: s.uri(),
        cloudflare: s.uri(),
        composio: s.uri(),
        dataforseo: s.uri(),
    }));
    let saved: Secrets = Arc::default();
    let look = saved.clone();
    sources::set_secret_lookup(Some(Arc::new(move |co: String, name: String| {
        let v = look
            .lock()
            .expect("lock")
            .get(&format!("{co}|{name}"))
            .cloned();
        Box::pin(async move { v })
    })));
    let set = |name: &str, v: &str| {
        saved
            .lock()
            .expect("lock")
            .insert(format!("{CO}|{name}"), v.into());
    };
    let pick = |kind: &str, src: &str| set(&format!("source:{kind}"), src);
    let via = |endpoint: &'static str, input: Value| async move {
        sources::via_own_source(CO, endpoint, &input).await
    };

    // treg by default; other kinds always treg.
    assert_eq!(
        via("treg.web.extract", json!({ "url": "https://x.com" }))
            .await
            .expect("ok"),
        None
    );
    assert_eq!(
        via("dataforseo.google.keywords.volume", json!({}))
            .await
            .expect("ok"),
        None
    );
    assert_eq!(
        via("treg.companies.search", json!({})).await.expect("ok"),
        None
    );

    // Picked without a key: says add the key.
    pick("pages", "firecrawl");
    assert_eq!(
        via("treg.web.extract", json!({ "url": "https://x.com" }))
            .await
            .expect_err("no key")
            .to_string(),
        "Add your Firecrawl key first: Settings › Where data comes from."
    );
    set("key:firecrawl", "fc-test-key-123");
    let r = via("treg.web.extract", json!({ "url": "https://x.com" }))
        .await
        .expect("ok")
        .expect("answered");
    assert_eq!(
        r.body,
        json!({ "output": { "pages": [{ "url": "https://x.com", "markdown": "# Hello\n\nA page", "title": "Hello", "description": "A page",
            "metadata": { "title": "Hello", "description": "A page", "statusCode": 200 } }], "count": 1 } })
    );
    let q = last(&s).await;
    assert_eq!(hdr(&q, "authorization"), "Bearer fc-test-key-123");
    assert_eq!(body(&q)["formats"], json!(["markdown"]));

    // Firecrawl search as Google results (position, link, snippet).
    pick("search", "firecrawl");
    let r = via(
        "treg.google.serp.organic",
        json!({ "q": "contract software", "limit": 5, "country": "us" }),
    )
    .await
    .expect("ok")
    .expect("answered");
    let rows: Vec<(Value, Value)> = r.body["result"]["organicResults"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|x| (x["position"].clone(), x["link"].clone()))
        .collect();
    assert_eq!(
        rows,
        vec![
            (json!(1), json!("https://a.com")),
            (json!(2), json!("https://b.com"))
        ]
    );
    assert_eq!(
        r.body["output"]["results"],
        r.body["result"]["organicResults"]
    );
    let q = body(&last(&s).await);
    assert_eq!(
        (q["country"].clone(), q["limit"].clone()),
        (json!("US"), json!(5))
    );

    // Cloudflare Browser Run: needs both the token and the account.
    pick("pages", "cloudflare");
    assert!(
        via("treg.web.extract", json!({ "url": "https://x.com" }))
            .await
            .expect_err("no key")
            .to_string()
            .contains("Cloudflare key")
    );
    set("key:cloudflare", "cf-token-123456");
    set("key:cloudflare-account", "0123456789abcdef0123456789abcdef");
    let r = via("treg.web.extract", json!({ "url": "https://x.com" }))
        .await
        .expect("ok")
        .expect("answered");
    assert_eq!(
        r.body["output"]["pages"][0]["markdown"],
        "# From Cloudflare"
    );
    assert!(
        last(&s)
            .await
            .url
            .path()
            .ends_with("/accounts/0123456789abcdef0123456789abcdef/browser-run/markdown")
    );

    // Composio Instant: a session, then FIRECRAWL_SCRAPE on Composio's account.
    pick("pages", "composio");
    set("key:composio", "ck-test-123456");
    let r = via("treg.web.extract", json!({ "url": "https://x.com" }))
        .await
        .expect("ok")
        .expect("answered");
    let q = last(&s).await;
    assert_eq!(
        (body(&q)["tool_slug"].clone(), body(&q)["account"].clone()),
        (json!("FIRECRAWL_SCRAPE"), json!("instant_account"))
    );
    assert_eq!(hdr(&q, "x-api-key"), "ck-test-123456");
    assert_eq!(r.body["output"]["pages"][0]["markdown"], "# From Composio");
    assert_eq!(r.body["output"]["pages"][0]["title"], "C");

    // Back to treg.
    pick("pages", "treg");
    assert_eq!(
        via("treg.web.extract", json!({ "url": "https://x.com" }))
            .await
            .expect("ok"),
        None
    );
    // A saved source that doesn't cover the kind reads as treg.
    pick("seo", "firecrawl");
    assert_eq!(sources::source_for(CO, "seo").await, "treg");

    // DataForSEO on the company's own login.
    assert_eq!(
        via(
            "cloro.google.serp.organic",
            json!({ "query": "clm", "gl": "us" })
        )
        .await
        .expect("ok"),
        None,
        "rankings stay on treg until DataForSEO is picked"
    );
    pick("seo", "dataforseo");
    assert_eq!(
        via("cloro.google.serp.organic", json!({ "query": "clm" }))
            .await
            .expect_err("no key")
            .to_string(),
        "Add your DataForSEO key first: Settings › Where data comes from."
    );
    set("key:dataforseo", "me@x.com:goodpass");
    let r = via(
        "cloro.google.serp.organic",
        json!({ "query": "clm", "gl": "gb", "hl": "en", "include": { "aioverview": true } }),
    )
    .await
    .expect("ok")
    .expect("answered");
    let res = &r.body["result"];
    assert_eq!(
        res["organicResults"]
            .as_array()
            .expect("rows")
            .iter()
            .map(|x| (x["position"].clone(), x["link"].clone()))
            .collect::<Vec<_>>(),
        vec![
            (json!(1), json!("https://juro.com/x")),
            (json!(2), json!("https://fernway.com/r"))
        ]
    );
    assert_eq!(res["aioverview"]["text"], "Fernway helps  track renewals");
    assert_eq!(res["aioverview"]["sources"][0]["domain"], "fernway.com");
    assert_eq!(
        res["peopleAlsoAsk"],
        json!([{ "question": "What is CLM?" }])
    );
    let q = last(&s).await;
    assert_eq!(body(&q)[0]["location_code"], 2826);
    assert_eq!(hdr(&q, "authorization"), basic("me@x.com:goodpass"));
    assert_eq!((r.cost_usd, r.served_by.as_str()), (0.004, "dataforseo"));

    // DataForSEO's own endpoints pass straight through.
    let r = via(
        "dataforseo.google.keywords.volume",
        json!([{ "keywords": ["clm"], "location_code": 2840 }]),
    )
    .await
    .expect("ok")
    .expect("answered");
    assert_eq!(r.body["tasks"][0]["result"][0]["search_volume"], 900);
    assert_eq!(
        body(&last(&s).await),
        json!([{ "keywords": ["clm"], "location_code": 2840 }])
    );

    // Backlinks summary in the competitor reader's shape.
    let r = via(
        "treg.web.backlinks.summary",
        json!({ "target": "juro.com" }),
    )
    .await
    .expect("ok")
    .expect("answered");
    assert_eq!(
        r.body,
        json!({ "output": { "referring_domains": 420, "backlinks": 9000, "summary": { "referring_domains": 420, "domain_rank": 310 } } })
    );

    // AI answers are their own choice.
    assert_eq!(
        via("cloro.ai-search.chatgpt.scrape", json!({ "prompt": "q" }))
            .await
            .expect("ok"),
        None
    );
    pick("ai", "dataforseo");
    let r = via(
        "cloro.ai-search.chatgpt.scrape",
        json!({ "prompt": "best clm?", "country": "US" }),
    )
    .await
    .expect("ok")
    .expect("answered");
    assert_eq!(
        r.body,
        json!({ "success": true, "result": { "text": "Fernway and Juro.", "markdown": "Fernway and Juro.",
            "sources": [{ "url": "https://g2.com/x", "title": "G2", "domain": "g2.com" }], "searchQueries": ["best clm"] } })
    );
    assert_eq!(
        body(&last(&s).await)[0]["web_search_country_iso_code"],
        "US"
    );

    // Search on DataForSEO: Google results as treg's Google search gives them.
    pick("search", "dataforseo");
    let r = via(
        "treg.google.serp.organic",
        json!({ "q": "clm", "limit": 3 }),
    )
    .await
    .expect("ok")
    .expect("answered");
    assert_eq!(r.body["results"][0]["url"], "https://juro.com/x");
    assert_eq!(body(&last(&s).await)[0]["depth"], 3);

    // The DataForSEO login checked for free.
    assert_eq!(
        sources::dfs_account("me@x.com:goodpass").await,
        Ok(Some(12.5))
    );
    assert!(
        sources::dfs_account("me@x.com:wrong")
            .await
            .expect_err("refused")
            .contains("didn't accept")
    );

    // Crawl4AI on the company's own server.
    pick("pages", "crawl4ai");
    assert!(
        via("treg.web.extract", json!({ "url": "https://x.com" }))
            .await
            .expect_err("no key")
            .to_string()
            .contains("Crawl4AI key")
    );
    set("key:crawl4ai-url", &format!("{}/c4", s.uri()));
    let r = via("treg.web.extract", json!({ "url": "https://x.com" }))
        .await
        .expect("ok")
        .expect("answered");
    assert_eq!(r.body["output"]["pages"][0]["markdown"], "# From Crawl4AI");
    assert_eq!(body(&last(&s).await)["f"], "fit");
    assert_eq!(
        sources::crawl4ai_health(&format!("{}/c4/", s.uri()), false).await,
        Ok(())
    );

    // Through the transport: the picked source answers before any treg key is asked for, and goes on the run's
    // charge as its own provider.
    let live = Providers::new(Mode::Live, s.uri(), None, HttpPolicy::default()).expect("client");
    let mut a = Attempts::default();
    let r = live
        .call(
            "treg.web.extract",
            &json!({ "url": "https://x.com" }),
            &CallOptions::new(CO, "k1"),
            &mut a,
            0,
        )
        .await
        .expect("answered");
    assert_eq!(r.body["output"]["pages"][0]["markdown"], "# From Crawl4AI");
    assert_eq!(r.served_by.as_deref(), Some("crawl4ai"));
    assert_eq!(a.all()[0].outcome, Outcome::Answered);
    // Kinds a source doesn't cover still need the company's data key.
    let err = live
        .call(
            "treg.companies.search",
            &json!({}),
            &CallOptions::new(CO, "k2"),
            &mut a,
            0,
        )
        .await
        .expect_err("no key");
    assert_eq!(err.to_string(), NEED_DATA_KEY);
    // The company's own key from its secrets, read at the call.
    set("key:treg", "tk_own_123");
    Mock::given(method("POST"))
        .and(path("/call/treg.companies.search"))
        .and(header("X-Treg-Token", "tk_own_123"))
        .and(header("X-Treg-Meta", format!("customer={CO}").as_str()))
        .respond_with(ok(json!({ "output": { "companies": [] } })))
        .mount(&s)
        .await;
    let r = live
        .call(
            "treg.companies.search",
            &json!({}),
            &CallOptions::new(CO, "k3"),
            &mut a,
            0,
        )
        .await
        .expect("own key");
    assert_eq!(r.status, 200);
    // Another company never gets this one's key or sources.
    let err = live
        .call(
            "treg.web.extract",
            &json!({ "url": "https://x.com" }),
            &CallOptions::new("co-other", "k4"),
            &mut a,
            0,
        )
        .await
        .expect_err("no key");
    assert_eq!(err.to_string(), NEED_DATA_KEY);

    // Mock mode never calls out, whatever the company picked.
    let n = s.received_requests().await.expect("requests").len();
    let mock = Providers::new(Mode::Mock, s.uri(), None, HttpPolicy::default())
        .expect("client")
        .with_mock(
            "treg.web.extract",
            Response {
                status: 200,
                body: json!({ "output": { "pages": [], "count": 0 } }),
                cost_usd: 0.,
                call_id: None,
                treg_error: false,
                pending: false,
                served_by: None,
                metered: false,
            },
        );
    let r = mock
        .call(
            "treg.web.extract",
            &json!({ "url": "https://x.com" }),
            &CallOptions::new(CO, "k5"),
            &mut a,
            0,
        )
        .await
        .expect("mock");
    assert_eq!(r.body["output"]["count"], 0);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(s.received_requests().await.expect("requests").len(), n);
}
