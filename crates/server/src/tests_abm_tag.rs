//! ABM's website tag and personalized pages (api/abm_tag.rs) on a real database: the tag made from the company's
//! site, settings with Node's messages, the loader script, link tokens, a version drafted by a faked company AI (and
//! parked when the AI isn't set up), approval waiting for the tag, the beacon (CORS, bots, consent, rate key, the
//! hashed IP, the visit signal), swaps served for the link, the paid install check on a mocked data gateway, marks
//! from the click-to-mark editor on a site page, misses, and who saw a version.
use axum::body::Body;
use axum::http::{Request, StatusCode};
use gtm_areas::abm::{tag, tag_loader};
use gtm_areas::pr::{BoxFut, Writer};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

struct FakeWriter {
    reply: Mutex<Result<String, gtm_ai::Error>>,
    log: Mutex<Vec<(String, String)>>,
}
impl Writer for FakeWriter {
    fn write<'a>(
        &'a self,
        _user: &'a str,
        _company: &'a str,
        prompt: &'a str,
        system: &'a str,
        _timeout_ms: u64,
    ) -> BoxFut<'a, Result<String, gtm_ai::Error>> {
        self.log
            .lock()
            .expect("log")
            .push((prompt.to_owned(), system.to_owned()));
        let r = self.reply.lock().expect("reply").clone();
        Box::pin(async move { r })
    }
}

type Res = (StatusCode, Vec<(String, String)>, String);
fn hdr(r: &Res, k: &str) -> Option<String> {
    r.1.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone())
}
fn js(r: &Res) -> Value {
    serde_json::from_str(&r.2).unwrap_or_default()
}

#[tokio::test]
async fn abm_tag_routes() {
    if std::env::var("TREG_TOKEN").is_ok_and(|t| !t.is_empty()) {
        eprintln!("skipped: TREG_TOKEN is set and this test must never make a paid call");
        return;
    }
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::query("insert into workspaces (name) values ('Fernway')")
        .execute(&db)
        .await
        .expect("workspace");
    let co: String = sqlx::query_scalar("select id::text from workspaces limit 1")
        .fetch_one(&db)
        .await
        .expect("ws");
    // The company's Search document: site, facts, proof and a competitor.
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'search', $2)")
        .bind(&co)
        .bind(json!({
            "context": { "company": "Fernway", "site": "https://www.fernway.com/", "productFacts": ["Cuts review time by 40%"], "buyers": "Legal ops" },
            "proofSources": [{ "id": "s1", "label": "acme-story.pdf" }],
            "proof": [{ "id": "p1", "fact": "Acme Logistics cut contract review 40%", "type": "case study", "topics": ["Logistics"], "sourceId": "s1" }],
            "competitors": [{ "domain": "contractly.com" }],
        }))
        .execute(&db)
        .await
        .expect("state");
    for (id, domain, name, tier, ind) in [
        ("acc_1", "acme.com", "Acme", 1, "Logistics"),
        ("acc_2", "globex.com", "Globex", 2, ""),
    ] {
        sqlx::query(
            "insert into abm_accounts (id, company_id, domain, name, tier) values ($1,$2,$3,$4,$5)",
        )
        .bind(id)
        .bind(&co)
        .bind(domain)
        .bind(name)
        .bind(tier)
        .execute(&db)
        .await
        .expect("acc");
        if !ind.is_empty() {
            let eid: String = sqlx::query_scalar("insert into entities (workspace_id, kind, key, attrs) values ($1::uuid, 'company', $2, $3) returning id::text")
                .bind(&co).bind(domain).bind(json!({ "industry": ind })).fetch_one(&db).await.expect("entity");
            sqlx::query("update abm_accounts set entity_id = $2 where id = $1")
                .bind(id)
                .bind(eid)
                .execute(&db)
                .await
                .expect("link");
        }
    }

    let mut api = crate::api::Api::from_env(db.clone());
    let writer = Arc::new(FakeWriter {
        reply: Mutex::new(Ok(r#"Sure: {"h1": "Contract review <b>for</b> Acme   Logistics", "sub": "Cut review time by 40% across every desk.", "cta": ""}"#.into())),
        log: Mutex::new(vec![]),
    });
    api.abm_tag.writer = writer.clone();
    api.abm_tag.app_origin = "https://app.test".into();
    api.abm_tag.providers = gtm_providers::Providers::new(gtm_providers::Mode::Mock, "http://127.0.0.1:9", None, Default::default())
        .expect("providers")
        .with_mock("treg.web.extract", gtm_providers::Response { status: 200, body: json!({ "text": "<script src=\"https://app.test/api/abm/tag/js?k=x\"></script>" }), cost_usd: 0.002, call_id: None, treg_error: false, pending: false, served_by: None, metered: false});
    let secret = api.abm_tag.secret.clone();
    let app = crate::api::routes(api, true);
    let call = |method: &str, uri: &str, body: Option<String>, headers: Vec<(&str, &str)>| {
        let app = app.clone();
        let mut req = Request::builder().method(method).uri(uri);
        for (k, v) in headers {
            req = req.header(k, v);
        }
        let req = req
            .body(body.map_or_else(Body::empty, Body::from))
            .expect("request");
        async move {
            let res = app.oneshot(req).await.expect("response");
            let status = res.status();
            let hs = res
                .headers()
                .iter()
                .map(|(k, v)| (k.as_str().to_owned(), v.to_str().unwrap_or("").to_owned()))
                .collect();
            let bytes = axum::body::to_bytes(res.into_body(), 1 << 24)
                .await
                .expect("body");
            (status, hs, String::from_utf8_lossy(&bytes).into_owned()) as Res
        }
    };
    let jcall = |method: &'static str, uri: String, body: Value| {
        call(
            method,
            &uri,
            (!body.is_null()).then(|| body.to_string()),
            vec![("content-type", "application/json")],
        )
    };

    // ---- the tag ----
    let r = jcall("GET", "/api/abm/tag".into(), Value::Null).await;
    assert_eq!(r.0, StatusCode::OK, "{}", r.2);
    let v = js(&r);
    let key = v["tag"]["key"].as_str().expect("key").to_owned();
    assert!(key.starts_with("gtme_") && key.len() == 21, "{key}");
    assert_eq!(v["tag"]["domains"], json!(["fernway.com"]));
    assert_eq!(v["tag"]["consent"], "eu_uk");
    assert_eq!(
        v["stats"],
        json!({ "views7d": 0, "accountViews7d": 0, "visitors7d": 0 })
    );
    assert_eq!(
        v["loaderUrl"],
        format!("https://app.test/api/abm/tag/js?k={key}")
    );
    assert!(
        v["snippet"]
            .as_str()
            .expect("s")
            .contains(&format!("src=\"https://app.test/api/abm/tag/js?k={key}\""))
    );
    let keys: Vec<&String> = v["tag"].as_object().expect("o").keys().collect();
    assert_eq!(
        keys,
        [
            "companyId",
            "key",
            "domains",
            "consent",
            "personalize",
            "installedAt",
            "lastSeenAt",
            "lastSeenUrl",
            "check",
            "identify"
        ]
    );
    for (body, want) in [
        (json!({ "domains": ["a b"] }), "That isn't a domain"),
        (json!({ "domains": "fernway.com" }), "Up to 10 domains"),
        (json!({ "consent": "never" }), "Pick a consent setting"),
    ] {
        let r = jcall("POST", "/api/abm/tag".into(), body).await;
        assert_eq!(
            (r.0, js(&r)["error"].clone()),
            (StatusCode::BAD_REQUEST, json!(want))
        );
    }
    let r = call("POST", "/api/abm/tag", Some("{".into()), vec![]).await;
    assert_eq!(
        (r.0, js(&r)),
        (StatusCode::BAD_REQUEST, json!({ "error": "Bad request" }))
    );
    let r = jcall("POST", "/api/abm/tag".into(), json!({ "domains": ["https://www.Fernway.com/x", "fernway.com", "shop.fernway.io"], "personalize": 1 })).await;
    assert_eq!(
        js(&r)["tag"]["domains"],
        json!(["fernway.com", "shop.fernway.io"])
    );

    // ---- the loader ----
    let r = call("GET", &format!("/api/abm/tag/js?k={key}"), None, vec![]).await;
    assert_eq!(
        hdr(&r, "cache-control").as_deref(),
        Some("public, max-age=300")
    );
    assert_eq!(hdr(&r, "access-control-allow-origin").as_deref(), Some("*"));
    assert_eq!(
        r.2,
        tag_loader::loader_for(
            &json!({ "k": key, "o": "https://app.test", "p": false, "w": false, "t": 400 })
        )
    );
    let r = call("GET", "/api/abm/tag/js?k=nope", None, vec![]).await;
    assert_eq!(r.2, tag_loader::LOADER_NOOP);

    // ---- link tokens ----
    let r = jcall(
        "POST",
        "/api/abm/tag/links".into(),
        json!({ "accountId": "missing" }),
    )
    .await;
    assert_eq!(
        (r.0, js(&r)["error"].clone()),
        (
            StatusCode::NOT_FOUND,
            json!("That account isn't in your list")
        )
    );
    let r = jcall(
        "POST",
        "/api/abm/tag/links".into(),
        json!({ "accountId": "acc_1", "url": "fernway.com/pricing?b=1 2&a=old" }),
    )
    .await;
    let t1 = js(&r)["token"].as_str().expect("token").to_owned();
    assert_eq!(
        js(&r)["link"],
        format!("https://fernway.com/pricing?b=1+2&a={t1}")
    );
    assert_eq!(
        tag::signed_token_id(&secret, &co, &t1).map(|i| i.len()),
        Some(12)
    );
    let r = jcall(
        "POST",
        "/api/abm/tag/links".into(),
        json!({ "accountId": "acc_1" }),
    )
    .await;
    assert_eq!(
        js(&r),
        json!({ "token": t1, "link": "" }),
        "the same token until revoked"
    );

    // ---- a version, drafted by the company's AI ----
    for (body, code, want) in [
        (
            json!({ "scope": "tier", "value": "5" }),
            400,
            "Pick tier 1, 2 or 3",
        ),
        (
            json!({ "scope": "account", "value": "acc_2" }),
            400,
            "Per-account pages are for tier 1 accounts",
        ),
        (
            json!({ "scope": "x" }),
            400,
            "Pick tier, industry or account",
        ),
        (
            json!({ "scope": "tier", "value": "1", "path": "pricing" }),
            400,
            "Use a path like /pricing, or * for every page",
        ),
    ] {
        let r = jcall("POST", "/api/abm/pages".into(), body).await;
        assert_eq!((r.0.as_u16(), js(&r)["error"].clone()), (code, json!(want)));
    }
    let r = jcall(
        "POST",
        "/api/abm/pages".into(),
        json!({ "scope": "account", "value": "acc_1", "path": "*" }),
    )
    .await;
    assert_eq!(r.0, StatusCode::OK, "{}", r.2);
    let v = js(&r);
    let vid = v["id"].as_str().expect("id").to_owned();
    assert_eq!(v["drafting"], "writing");
    assert_eq!(v["label"], "Acme");
    assert_eq!(
        v["swaps"]["case"],
        json!({ "title": "acme-story", "quote": "Acme Logistics cut contract review 40%" })
    );
    let r = jcall(
        "POST",
        "/api/abm/pages".into(),
        json!({ "scope": "account", "value": "acc_1" }),
    )
    .await;
    assert_eq!(
        (r.0.as_u16(), js(&r)["error"].clone()),
        (
            409,
            json!("There's already a version for this audience and page")
        )
    );
    let list = async || js(&jcall("GET", "/api/abm/pages".into(), Value::Null).await);
    let mut l = list().await;
    for _ in 0..100 {
        if l["versions"][0]["drafting"].is_null() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        l = list().await;
    }
    let ver = &l["versions"][0];
    assert_eq!(ver["swaps"]["h1"], "Contract review for Acme Logistics");
    assert_eq!(
        ver["swaps"]["cta"],
        json!({ "text": "Book a demo", "href": "" })
    );
    assert_eq!(ver["flags"], json!([]), "40% is in the Brain");
    assert_eq!(
        l["choices"]["accounts"],
        json!([{ "id": "acc_1", "name": "Acme", "industry": "Logistics" }])
    );
    assert_eq!(l["choices"]["industries"], json!(["Logistics"]));
    assert_eq!(l["site"], "fernway.com");
    assert_eq!(l["tagSeen"], false);
    {
        let log = writer.log.lock().expect("log");
        assert!(
            log[0]
                .1
                .contains("for people from Acme (acme.com, Logistics)."),
            "{}",
            log[0].1
        );
        assert!(log[0].0.starts_with("<company name=\"Fernway\" site=\"https://www.fernway.com/\">\nBuyers: Legal ops\nFacts:\n- Cuts review time by 40%\n</company>"), "{}", log[0].0);
    }
    // An edit naming a competitor needs a yes; approve waits for the tag.
    let r = jcall("POST", format!("/api/abm/pages/{vid}"), json!({ "action": "edit", "h1": "Better than Contractly", "ctaHref": "//evil", "caseLink": "/story" })).await;
    let v = js(&r);
    assert_eq!(
        v["flags"],
        json!([{ "level": "red", "text": "Names contractly.com · needs your yes" }])
    );
    assert_eq!(
        v["swaps"]["cta"],
        json!({ "text": "Book a demo", "href": "" })
    );
    assert_eq!(v["swaps"]["case"]["link"], "/story");
    let r = jcall(
        "POST",
        format!("/api/abm/pages/{vid}"),
        json!({ "action": "approve" }),
    )
    .await;
    assert_eq!(
        (r.0.as_u16(), js(&r)["error"].clone()),
        (400, json!("Names contractly.com · needs your yes"))
    );
    jcall(
        "POST",
        format!("/api/abm/pages/{vid}"),
        json!({ "action": "edit", "h1": "Contract review for Acme" }),
    )
    .await;
    let r = jcall(
        "POST",
        format!("/api/abm/pages/{vid}"),
        json!({ "action": "approve" }),
    )
    .await;
    assert_eq!(js(&r)["status"], "approved");
    assert!(js(&r)["approvedBy"].is_string());
    let r = jcall(
        "POST",
        format!("/api/abm/pages/{vid}"),
        json!({ "action": "nope" }),
    )
    .await;
    assert_eq!(
        (r.0.as_u16(), js(&r)["error"].clone()),
        (400, json!("Unknown action"))
    );

    // ---- the beacon ----
    let ua = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 Chrome/120 Safari/537.36";
    let beacon = |a: &str, v: &str| {
        json!({ "k": key, "j": 1, "p": "/pricing", "u": "https://fernway.com/pricing?a=x", "r": "google.com", "a": a, "s": "abcd1234", "x": 1280, "v": v, "m": { "source": "li" } }).to_string()
    };
    let r = call(
        "POST",
        "/api/abm/collect",
        Some(beacon(&t1, &vid)),
        vec![("origin", "https://evil.com"), ("user-agent", ua)],
    )
    .await;
    assert_eq!(r.0.as_u16(), 403);
    let r = call(
        "POST",
        "/api/abm/collect",
        Some(beacon(&t1, &vid)),
        vec![
            ("origin", "https://fernway.com"),
            ("user-agent", "curl/8.4.0 something long enough"),
        ],
    )
    .await;
    assert_eq!(
        (r.0.as_u16(), hdr(&r, "access-control-allow-origin")),
        (204, Some("https://fernway.com".into()))
    );
    let r = call(
        "POST",
        "/api/abm/collect",
        Some(beacon(&t1, &vid)),
        vec![
            ("origin", "https://fernway.com"),
            ("user-agent", ua),
            ("cf-ipcountry", "DE"),
        ],
    )
    .await;
    assert_eq!(r.0.as_u16(), 204, "EU without consent: dropped");
    let n: i64 = sqlx::query_scalar("select count(*) from abm_tag_events")
        .fetch_one(&db)
        .await
        .expect("n");
    assert_eq!(n, 0);
    let r = call(
        "POST",
        "/api/abm/collect",
        Some("x".repeat(10)),
        vec![
            ("origin", "https://fernway.com"),
            ("content-length", "5000"),
        ],
    )
    .await;
    assert_eq!(r.0.as_u16(), 413);
    let r = call(
        "POST",
        "/api/abm/collect",
        Some("{}".into()),
        vec![("origin", "https://fernway.com")],
    )
    .await;
    assert_eq!(r.0.as_u16(), 400);
    let r = call(
        "POST",
        "/api/abm/collect",
        Some(beacon(&t1, &vid)),
        vec![
            ("origin", "https://www.fernway.com"),
            ("user-agent", ua),
            // Only the address the nearest proxy added (the last) counts; a visitor can put anything before it.
            ("x-forwarded-for", "198.51.100.7, 203.0.113.9"),
            ("cf-ipcountry", "US"),
        ],
    )
    .await;
    assert_eq!(r.0.as_u16(), 204);
    assert_eq!(hdr(&r, "access-control-max-age").as_deref(), Some("600"));
    let (hash, acc, region, utm): (String, Option<String>, String, Value) =
        sqlx::query_as("select ip_hash, account_id, region, utm from abm_tag_events")
            .fetch_one(&db)
            .await
            .expect("event");
    assert_eq!(
        hash,
        tag::ip_hash(&secret, "203.0.113.9", &co, &tag::today())
    );
    assert_eq!(
        (acc.as_deref(), region.as_str(), utm),
        (Some("acc_1"), "other", json!({ "source": "li" }))
    );
    let (status, views): (String, i32) =
        sqlx::query_as("select status, views from abm_page_versions where id = $1")
            .bind(&vid)
            .fetch_one(&db)
            .await
            .expect("v");
    assert_eq!(
        (status.as_str(), views),
        ("live", 1),
        "approved goes live on the first beacon"
    );
    let sig: i64 = sqlx::query_scalar("select count(*) from abm_signals where account_id = 'acc_1' and kind in ('visit','visit_high')").fetch_one(&db).await.expect("sig");
    assert_eq!(sig, 1, "the visit reached ABM's signals");
    let r = call(
        "OPTIONS",
        &format!("/api/abm/collect?k={key}"),
        None,
        vec![("origin", "https://fernway.com")],
    )
    .await;
    assert_eq!(
        (r.0.as_u16(), hdr(&r, "access-control-allow-methods")),
        (204, Some("POST, OPTIONS".into()))
    );

    // ---- swaps ----
    let r = call(
        "GET",
        &format!("/api/abm/p?k={key}&a={t1}&path=/pricing"),
        None,
        vec![("origin", "https://fernway.com")],
    )
    .await;
    assert_eq!(r.0, StatusCode::OK, "{}", r.2);
    assert_eq!(
        js(&r),
        json!({ "v": vid, "swaps": { "h1": "Contract review for Acme", "sub": "Cut review time by 40% across every desk.", "case": { "title": "acme-story", "quote": "Acme Logistics cut contract review 40%", "link": "/story" }, "cta": { "text": "Book a demo" } }, "marks": [] })
    );
    assert_eq!(
        hdr(&r, "cache-control").as_deref(),
        Some("public, max-age=180")
    );
    let r = call(
        "GET",
        &format!("/api/abm/p?k={key}&path=/"),
        None,
        vec![("origin", "https://fernway.com")],
    )
    .await;
    assert_eq!(
        (js(&r), hdr(&r, "cache-control")),
        (
            json!({ "swaps": null, "marks": [] }),
            Some("private, max-age=120".into())
        )
    );
    let r = call(
        "GET",
        &format!("/api/abm/p?k={key}&a={t1}"),
        None,
        vec![("origin", "https://evil.com")],
    )
    .await;
    assert_eq!(
        (r.0.as_u16(), js(&r)),
        (403, json!({ "error": "Not allowed" }))
    );
    let r = call(
        "GET",
        "/api/abm/tag/js?k=".to_owned().as_str(),
        None,
        vec![],
    )
    .await;
    assert_eq!(r.2, tag_loader::LOADER_NOOP);
    tag::clear_tag_cache();
    let r = call("GET", &format!("/api/abm/tag/js?k={key}"), None, vec![]).await;
    assert!(
        r.2.contains(r#""p":true"#),
        "a live version turns personalization on: {}",
        &r.2[..80]
    );
    // Revoked links stop at once.
    let r = jcall(
        "POST",
        "/api/abm/tag/links".into(),
        json!({ "accountId": "acc_1", "revoke": true }),
    )
    .await;
    assert_eq!(js(&r), json!({ "revoked": 1 }));
    let r = call(
        "GET",
        &format!("/api/abm/p?k={key}&a={t1}&path=/pricing"),
        None,
        vec![("origin", "https://fernway.com")],
    )
    .await;
    assert_eq!(js(&r)["swaps"], Value::Null);

    // ---- who saw it, pause, the AI not set up, delete ----
    let r = jcall("GET", format!("/api/abm/pages/{vid}"), Value::Null).await;
    let v = js(&r);
    assert_eq!(
        (
            v["views"].clone(),
            v["sessions"].clone(),
            v["accounts"].clone()
        ),
        (json!(1), json!(1), json!(1))
    );
    assert_eq!(
        jcall("GET", "/api/abm/pages/nope".into(), Value::Null)
            .await
            .0
            .as_u16(),
        404
    );
    let r = jcall(
        "POST",
        format!("/api/abm/pages/{vid}"),
        json!({ "action": "pause" }),
    )
    .await;
    assert_eq!(js(&r)["status"], "paused");
    let r = jcall(
        "POST",
        format!("/api/abm/pages/{vid}"),
        json!({ "action": "pause" }),
    )
    .await;
    assert_eq!(
        (r.0.as_u16(), js(&r)["error"].clone()),
        (409, json!("Only live pages can be paused"))
    );
    *writer.reply.lock().expect("r") = Err(gtm_ai::Error {
        message: "not set".into(),
        not_connected: true,
    });
    let r = jcall(
        "POST",
        format!("/api/abm/pages/{vid}"),
        json!({ "action": "redraft" }),
    )
    .await;
    assert_eq!(js(&r)["drafting"], "writing");
    let mut d = Value::Null;
    for _ in 0..100 {
        d = list().await["versions"][0].clone();
        if d["drafting"] != "writing" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(
        (d["drafting"].clone(), d["draftError"].clone()),
        (
            json!("waiting_ai"),
            json!("Waiting for your Claude or ChatGPT · reconnect it to carry on")
        )
    );
    let r = jcall("DELETE", format!("/api/abm/pages/{vid}"), Value::Null).await;
    assert_eq!(r.0.as_u16(), 204);

    // ---- the install check (paid, mocked gateway) ----
    let r = jcall(
        "POST",
        "/api/abm/tag/check".into(),
        json!({ "url": "evil.com" }),
    )
    .await;
    assert_eq!(
        (r.0.as_u16(), js(&r)["error"].clone()),
        (400, json!("Add this domain to your allowed domains first"))
    );
    let r = jcall(
        "POST",
        "/api/abm/tag/check".into(),
        json!({ "url": "fernway.com/" }),
    )
    .await;
    assert_eq!(r.0, StatusCode::OK, "{}", r.2);
    let v = js(&r);
    assert_eq!(v["result"], "loader");
    assert_eq!(v["tag"]["check"]["url"], "https://fernway.com/");
    let (credits, usd): (f64, f64) = sqlx::query_as(
        "select credits::float8, usd_cost::float8 from ledger where action_key = 'abm.tag_check'",
    )
    .fetch_one(&db)
    .await
    .expect("ledger");
    assert!(
        credits > 0. && (usd - 0.002).abs() < 1e-9,
        "{credits} {usd}"
    );

    // ---- marks on a page on their own site ----
    sqlx::query("insert into abm_lp_pages (id, company_id, slug, status, doc) values ('lp_site', $1, 'pricing', 'live', $2)")
        .bind(&co)
        .bind(json!({ "id": "lp_site", "name": "Pricing", "template": "site", "sections": [], "parts": {}, "site": { "url": "https://fernway.com/pricing", "path": "/pricing/", "marks": [] } }))
        .execute(&db).await.expect("lp");
    let et = tag_loader::edit_token(
        &secret,
        &co,
        "lp_site",
        chrono::Utc::now().timestamp_millis(),
    );
    let r = call("GET", &format!("/api/abm/tag/editor?t={et}"), None, vec![]).await;
    assert!(r.2.starts_with("/* GTM Engineers: mark parts */\n") && r.2.is_ascii());
    let r = call("GET", "/api/abm/tag/editor?t=x.y", None, vec![]).await;
    assert_eq!(r.2, tag_loader::EDITOR_EXPIRED);
    let o = vec![("origin", "https://fernway.com")];
    let r = call(
        "POST",
        &format!("/api/abm/tag/marks?t={et}"),
        Some(
            json!({ "sel": "#hero h1", "fp": "  Contract   review, done ", "kind": "text" })
                .to_string(),
        ),
        o.clone(),
    )
    .await;
    assert_eq!(r.0, StatusCode::OK, "{}", r.2);
    let m = js(&r)["marks"][0].clone();
    assert_eq!(
        (m["label"].clone(), m["fp"].clone(), m["kind"].clone()),
        (
            json!("Contract review, done"),
            json!("Contract review, done"),
            json!("text")
        )
    );
    assert_eq!(
        hdr(&r, "access-control-allow-methods").as_deref(),
        Some("GET, POST, DELETE, OPTIONS")
    );
    let mid = m["id"].as_str().expect("mid").to_owned();
    assert!(mid.starts_with('m') && mid.len() == 12, "{mid}");
    let parts: Value =
        sqlx::query_scalar("select doc->'parts' from abm_lp_pages where id = 'lp_site'")
            .fetch_one(&db)
            .await
            .expect("parts");
    assert_eq!(
        parts[format!("{mid}.v")],
        json!({ "how": "claude", "instruction": "Rewrite “Contract review, done” for this company, from its research. Keep it about as long.", "max": 40 })
    );
    let r = call(
        "POST",
        &format!("/api/abm/tag/marks?t={et}"),
        Some(json!({ "sel": "a{}" }).to_string()),
        o.clone(),
    )
    .await;
    assert_eq!(
        (r.0.as_u16(), js(&r)["error"].clone()),
        (400, json!("Couldn’t point to that part"))
    );
    let r = call(
        "POST",
        &format!("/api/abm/tag/marks?t={et}"),
        Some("{".into()),
        o.clone(),
    )
    .await;
    assert_eq!(
        (r.0.as_u16(), js(&r)["error"].clone()),
        (400, json!("Bad request"))
    );
    let r = call(
        "POST",
        "/api/abm/tag/marks?t=bad.token",
        Some("{}".into()),
        o.clone(),
    )
    .await;
    assert_eq!(
        (r.0.as_u16(), js(&r)["error"].clone()),
        (
            401,
            json!("This editing link has expired. Open it again from GTM Engineers.")
        )
    );
    let r = call(
        "POST",
        &format!("/api/abm/tag/marks?t={et}"),
        Some("{}".into()),
        vec![("origin", "https://evil.com")],
    )
    .await;
    assert_eq!(
        (r.0.as_u16(), js(&r)["error"].clone()),
        (403, json!("This site isn’t allowed on your website tag"))
    );
    call(
        "POST",
        &format!("/api/abm/tag/marks?t={et}"),
        Some(json!({ "sel": "#logo", "kind": "image" }).to_string()),
        o.clone(),
    )
    .await;
    let r = call(
        "GET",
        &format!("/api/abm/tag/marks?t={et}"),
        None,
        o.clone(),
    )
    .await;
    assert_eq!(
        (
            js(&r)["name"].clone(),
            js(&r)["marks"].as_array().map(Vec::len)
        ),
        (json!("Pricing"), Some(2))
    );
    let logo = js(&r)["marks"][1]["id"].as_str().expect("logo").to_owned();
    let r = call(
        "DELETE",
        &format!("/api/abm/tag/marks?t={et}&id={logo}"),
        None,
        o.clone(),
    )
    .await;
    assert_eq!(js(&r)["marks"].as_array().map(Vec::len), Some(1));
    // An approved value for Acme rides along with the swaps; braces left fall back.
    sqlx::query("insert into abm_lp_versions (page_id, company_id, account_id, status, doc) values ('lp_site', $1, 'acc_1', 'approved', $2)")
        .bind(&co).bind(json!({ "pageId": "lp_site", "accountId": "acc_1", "values": { format!("{mid}.v"): "Review for {{company.name|your team}}" } }))
        .execute(&db).await.expect("lpv");
    let t2 = js(&jcall(
        "POST",
        "/api/abm/tag/links".into(),
        json!({ "accountId": "acc_1" }),
    )
    .await)["token"]
        .as_str()
        .expect("t")
        .to_owned();
    assert_ne!(t2, t1);
    let r = call(
        "GET",
        &format!("/api/abm/p?k={key}&a={t2}&path=/pricing"),
        None,
        o.clone(),
    )
    .await;
    assert_eq!(
        js(&r),
        json!({ "swaps": null, "marks": [{ "i": mid, "s": "#hero h1", "f": "Contract review, done", "k": "text", "v": "Review for your team" }], "pg": "lp_site" })
    );
    assert_eq!(
        hdr(&r, "cache-control").as_deref(),
        Some("private, max-age=120")
    );
    tag::clear_tag_cache();
    let r = call("GET", &format!("/api/abm/tag/js?k={key}"), None, vec![]).await;
    assert!(
        r.2.contains(r##""m":[{"p":"/pricing/","s":["#hero h1"]}]"##),
        "{}",
        r.2.len()
    );
    let r = call(
        "POST",
        "/api/abm/p/miss",
        Some(json!({ "k": key, "pg": "lp_site", "ids": [mid] }).to_string()),
        o.clone(),
    )
    .await;
    assert_eq!(
        (r.0.as_u16(), hdr(&r, "access-control-allow-origin")),
        (204, Some("https://fernway.com".into()))
    );
    let miss: Value = sqlx::query_scalar(
        "select doc->'site'->'marks'->0->'missAt' from abm_lp_pages where id = 'lp_site'",
    )
    .fetch_one(&db)
    .await
    .expect("miss");
    assert!(miss.is_string());

    // ---- the template ----
    let r = call("GET", "/api/abm/tag/template", None, vec![]).await;
    assert_eq!(
        hdr(&r, "content-disposition").as_deref(),
        Some("attachment; filename=\"gtm-engineers-abm.tpl\"")
    );
    assert!(r.2.contains("___INFO___") || r.2.len() > 1000);
}
