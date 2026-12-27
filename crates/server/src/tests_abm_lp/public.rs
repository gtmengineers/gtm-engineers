//! The public page routes: /lp/<id> (base, company link, 304, form → 303 + row), the beacon (204, batched, bots
//! dropped), who, the edge form key, the subdomain (fake CNAME) and /lp-host (page, sitemap, robots, 301 for an old
//! slug, form), a site path (fake ping fetch) and /lp-site (ping, sitemap, page), and the signed-in preview, resolve,
//! results and mark answers.

use super::{start_with, two_accounts};
use axum::http::StatusCode;
use gtm_areas::abm_lp::{Hooks, base, serve, snapshot, views};
use serde_json::{Value, json};
use std::sync::Arc;

const UA: (&str, &str) = ("user-agent", "Mozilla/5.0 (Macintosh) Safari/605");

async fn wait_for(t: &super::T, sql: &str, bind: &str, want: i64) -> bool {
    for _ in 0..80 {
        let n: i64 = sqlx::query_scalar(sql)
            .bind(bind)
            .fetch_one(&t.db)
            .await
            .expect("n");
        if n == want {
            return true;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    false
}
fn hdr(h: &axum::http::HeaderMap, k: &str) -> String {
    h.get(k)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_owned()
}
fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

#[tokio::test]
async fn public_routes() {
    let Some(t) = start_with("public", |lp| {
        let target = serve::target(lp);
        let mut env = (*lp.env).clone();
        env.edge_key = "edge-key-123".into();
        lp.env = Arc::new(env);
        lp.hooks = Arc::new(Hooks {
            cname: Some(Arc::new(move |host: String| {
                let target = target.clone();
                Box::pin(async move {
                    if host == "go.fernway.com" {
                        Ok(vec![format!("{target}.")])
                    } else {
                        Err(())
                    }
                })
            })),
            fetch: Some(Arc::new(|url: String| {
                Box::pin(async move {
                    let host = url::Url::parse(&url).ok()?.host_str()?.to_owned();
                    url.ends_with("/_lp/ping")
                        .then(|| format!("lp-ok {host}\n"))
                })
            })),
            bytes: None,
        });
    })
    .await
    else {
        return;
    };
    t.seed_accounts(two_accounts()).await;
    let lp = &t.api.lp;

    // A page with company versions for both accounts, acc_1 approved, published.
    // "report" has a form section.
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/pages",
            json!({ "from": "template", "template": "report" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let id = v["page"]["id"].as_str().expect("id").to_owned();
    let slug = v["page"]["slug"].as_str().expect("slug").to_owned();
    sqlx::query("insert into outbound_settings (workspace_id, connections) values ($1::uuid, '{\"claude\": true}')").bind(&t.co).execute(&t.db).await.expect("settings");
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{id}/write"),
            json!({ "sample": true }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert!(
        wait_for(
            &t,
            "select count(*) from abm_lp_versions where page_id = $1 and status <> 'writing'",
            &id,
            2
        )
        .await,
        "versions written"
    );
    let (st, v) = t
        .call(
            "PUT",
            &format!("/api/abm/lp/pages/{id}/versions/acc_1"),
            json!({ "approve": true }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");

    // Not live yet: 404 page.
    let (st, h, b) = t.raw("GET", &format!("/lp/{id}"), &[], vec![]).await;
    assert_eq!(
        (st, hdr(&h, "cache-control")),
        (StatusCode::NOT_FOUND, "public, max-age=60".into())
    );
    assert!(text(&b).contains("This page isn’t here."));
    let (st, _, _) = t.raw("GET", "/lp/bad%20id!", &[], vec![]).await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{id}/publish"),
            json!({ "live": true }),
        )
        .await;
    assert_eq!(
        (st, v["page"]["status"].clone()),
        (StatusCode::OK, json!("live")),
        "{v}"
    );

    // The base page: public cache, ETag, our address never on Google; a second ask with the ETag is a 304.
    let (st, h, b) = t.raw("GET", &format!("/lp/{id}"), &[UA], vec![]).await;
    assert_eq!(st, StatusCode::OK, "{}", text(&b));
    assert_eq!(hdr(&h, "content-type"), "text/html; charset=utf-8");
    assert_eq!(hdr(&h, "x-content-type-options"), "nosniff");
    assert_eq!(
        hdr(&h, "referrer-policy"),
        "strict-origin-when-cross-origin"
    );
    let etag = hdr(&h, "etag");
    assert!(etag.starts_with('"') && etag.contains(".base."), "{etag}");
    let html = text(&b);
    assert!(
        html.starts_with("<!doctype html>") || html.starts_with("<!DOCTYPE html>"),
        "{}",
        &html[..80.min(html.len())]
    );
    assert!(html.contains("/api/lp/beacon"), "beacon in page");
    let (st, _, b) = t
        .raw(
            "GET",
            &format!("/lp/{id}"),
            &[UA, ("if-none-match", &etag)],
            vec![],
        )
        .await;
    assert_eq!((st, b.len()), (StatusCode::NOT_MODIFIED, 0));
    let s = snapshot::snapshot_by_id(lp, &id)
        .await
        .expect("snap")
        .expect("live");
    assert_eq!(s["pageId"], json!(id));
    assert!(s["companyPages"]["acc_1"].is_object() && s["companyPages"]["acc_2"].is_null());

    // A company link shows that company's approved version: private, never indexed.
    let toks = base::tokens_for(
        &t.db,
        &lp.env.tag_secret,
        &t.co,
        &["acc_1".into(), "acc_2".into()],
    )
    .await
    .expect("toks");
    let tok1 = toks["acc_1"].as_str().expect("t1").to_owned();
    let (st, h, b) = t
        .raw("GET", &format!("/lp/{id}?a={tok1}"), &[UA], vec![])
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        (hdr(&h, "cache-control"), hdr(&h, "x-robots-tag")),
        ("private, no-store".into(), "noindex".into())
    );
    assert!(
        hdr(&h, "etag").contains(".company:acc_1."),
        "{}",
        hdr(&h, "etag")
    );
    assert!(text(&b).contains(&tok1), "the form carries the link");
    // acc_2 isn't approved: its link sees the base, private (a link was used).
    let (_, h, _) = t
        .raw(
            "GET",
            &format!("/lp/{id}?a={}", toks["acc_2"].as_str().expect("t2")),
            &[UA],
            vec![],
        )
        .await;
    assert!(hdr(&h, "etag").contains(".base."), "{}", hdr(&h, "etag"));
    // A forged link: the base, publicly cacheable.
    let (_, h, _) = t
        .raw(
            "GET",
            &format!("/lp/{id}?a=abcdefgh.ijklmnopqrstuvwx"),
            &[UA],
            vec![],
        )
        .await;
    assert_eq!(
        hdr(&h, "cache-control"),
        "public, max-age=60, s-maxage=300, stale-while-revalidate=600"
    );

    // The form: 303 back to the page with sent=1 (and the link), a row kept.
    let body = format!("email=dana%40acme.com&name=Dana&a={tok1}&p={id}&v=company%3Aacc_1");
    let (st, h, _) = t
        .raw(
            "POST",
            &format!("/lp/{id}"),
            &[
                ("content-type", "application/x-www-form-urlencoded"),
                ("host", "localhost:3300"),
            ],
            body.into_bytes(),
        )
        .await;
    assert_eq!(st, StatusCode::SEE_OTHER);
    assert_eq!(
        hdr(&h, "location"),
        format!(
            "http://localhost:3300/lp/{id}?sent=1&a={}#form",
            serve::enc(&tok1)
        )
    );
    let n: i64 = sqlx::query_scalar(
        "select count(*) from abm_lp_forms where page_id = $1 and account_id = 'acc_1'",
    )
    .bind(&id)
    .fetch_one(&t.db)
    .await
    .expect("n");
    assert_eq!(n, 1);
    let (st, h, _) = t
        .raw("GET", &format!("/lp/{id}?sent=1"), &[UA], vec![])
        .await;
    assert_eq!(
        (st, hdr(&h, "cache-control")),
        (StatusCode::OK, "private, no-store".into())
    );
    assert!(hdr(&h, "etag").ends_with(".s\""));
    let (st, _, _) = t.raw("POST", "/lp/lp_nope", &[], b"email=x".to_vec()).await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // The beacon: always 204 with CORS; bots and unknown versions dropped; views written in a batch.
    views::flush_views(lp).await;
    let before: i64 = sqlx::query_scalar(
        "select count(*) from abm_lp_views where page_id = $1 and kind = 'view'",
    )
    .bind(&id)
    .fetch_one(&t.db)
    .await
    .expect("n");
    let (st, h, b) = t.raw("OPTIONS", "/api/lp/beacon", &[], vec![]).await;
    assert_eq!(
        (
            st,
            hdr(&h, "access-control-allow-origin"),
            hdr(&h, "access-control-allow-methods"),
            b.len()
        ),
        (
            StatusCode::NO_CONTENT,
            "*".into(),
            "POST, OPTIONS".into(),
            0
        )
    );
    let post = |b: Value, ua: (&'static str, &'static str)| {
        let t = &t;
        async move {
            t.raw(
                "POST",
                "/api/lp/beacon",
                &[ua, ("content-type", "text/plain")],
                b.to_string().into_bytes(),
            )
            .await
            .0
        }
    };
    assert_eq!(
        post(json!({ "p": id, "v": "base", "id": "visitor-1" }), UA).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        post(
            json!({ "p": id, "v": "company:acc_1", "id": "visitor-2" }),
            UA
        )
        .await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        post(
            json!({ "p": id, "v": "base" }),
            ("user-agent", "Googlebot/2.1")
        )
        .await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        post(json!({ "p": id, "v": "v_nope" }), UA).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        post(json!({ "p": id, "v": "company:acc_2" }), UA).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        post(json!({ "p": "lp_nope", "v": "base" }), UA).await,
        StatusCode::NO_CONTENT
    );
    let first = s["page"]["sections"][0]["id"].clone();
    assert_eq!(
        post(
            json!({ "p": id, "v": "base", "k": "d", "s": [first, "nope"], "b": 1 }),
            UA
        )
        .await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        post(json!({ "p": id, "v": "base", "k": "d", "s": [] }), UA).await,
        StatusCode::NO_CONTENT
    );
    let (st, _, _) = t
        .raw("POST", "/api/lp/beacon", &[UA], b"{not json".to_vec())
        .await;
    assert_eq!(st, StatusCode::NO_CONTENT);
    let wrote = views::flush_views(lp).await;
    assert_eq!(wrote, 3, "two views + one depth event");
    let after: i64 = sqlx::query_scalar(
        "select count(*) from abm_lp_views where page_id = $1 and kind = 'view'",
    )
    .bind(&id)
    .fetch_one(&t.db)
    .await
    .expect("n");
    assert_eq!(after - before, 2);
    let (acc, vis): (Option<String>, Option<String>) = sqlx::query_as(
        "select account_id, visitor from abm_lp_views where page_id = $1 and visitor = 'visitor-2'",
    )
    .bind(&id)
    .fetch_one(&t.db)
    .await
    .expect("row");
    assert_eq!(
        (acc.as_deref(), vis.as_deref()),
        (Some("acc_1"), Some("visitor-2"))
    );
    let (reach, seen, booked): (Option<String>, Option<Vec<String>>, Option<bool>) =
        sqlx::query_as(
            "select reach, seen, booked from abm_lp_views where page_id = $1 and kind = 'depth'",
        )
        .bind(&id)
        .fetch_one(&t.db)
        .await
        .expect("depth");
    assert_eq!(
        (reach, seen, booked),
        (
            first.as_str().map(String::from),
            Some(vec![first.as_str().unwrap_or("").to_owned()]),
            Some(true)
        )
    );

    // who: {} for bots and for pages without recognition.
    let (st, h, b) = t
        .raw(
            "GET",
            &format!("/api/lp/who?p={id}"),
            &[UA, ("x-forwarded-for", "8.8.8.8")],
            vec![],
        )
        .await;
    assert_eq!(
        (st, hdr(&h, "cache-control"), text(&b)),
        (StatusCode::OK, "private, no-store".into(), "{}".into())
    );
    let (st, _, b) = t
        .raw(
            "GET",
            "/api/lp/who?p=x",
            &[("user-agent", "curl/8")],
            vec![],
        )
        .await;
    assert_eq!((st, text(&b)), (StatusCode::OK, "{}".into()));
    let (st, h, _) = t.raw("OPTIONS", "/api/lp/who", &[], vec![]).await;
    assert_eq!(
        (st, hdr(&h, "access-control-allow-methods")),
        (StatusCode::NO_CONTENT, "GET, OPTIONS".into())
    );

    // The edge form: key checked, then host + slug must be a live page on an active subdomain.
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/form?host=go.fernway.com&slug=x",
            json!(null),
        )
        .await;
    assert_eq!(
        (st, v),
        (StatusCode::UNAUTHORIZED, json!({ "error": "Not allowed" }))
    );
    let ek = ("x-lp-edge-key", "edge-key-123");
    let (st, _, b) = t
        .raw(
            "POST",
            &format!("/api/abm/lp/form?host=go.fernway.com&slug={slug}"),
            &[ek],
            b"email=a%40b.com".to_vec(),
        )
        .await;
    assert_eq!(
        (st, text(&b)),
        (StatusCode::NOT_FOUND, r#"{"error":"Not found"}"#.into())
    );

    // The subdomain: set (the fake CNAME points at us) → active; live pages recompile with the host.
    let (st, v) = t.call("GET", "/api/abm/lp/domain", json!(null)).await;
    assert_eq!((st, v["domain"].clone()), (StatusCode::OK, Value::Null));
    let target = v["target"].clone();
    assert_eq!(target, json!(serve::target(lp)));
    let (st, v) = t
        .call("POST", "/api/abm/lp/domain", json!({ "host": "nope" }))
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Use a subdomain, like go.yoursite.com" })
        )
    );
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/domain",
            json!({ "host": "go.other.com" }),
        )
        .await;
    assert_eq!(
        (st, v["domain"]["status"].clone()),
        (StatusCode::OK, json!("waiting")),
        "{v}"
    );
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/domain",
            json!({ "host": "https://go.fernway.com/" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (
            v["domain"]["host"].clone(),
            v["domain"]["status"].clone(),
            v["target"].clone()
        ),
        (json!("go.fernway.com"), json!("active"), target.clone())
    );
    assert!(
        wait_for(
            &t,
            "select count(*) from abm_lp_snapshots where page_id = $1 and host = 'go.fernway.com'",
            &id,
            1
        )
        .await,
        "recompiled with the host"
    );
    let (st, v) = t
        .call("POST", "/api/abm/lp/domain", json!({ "check": true }))
        .await;
    assert_eq!(
        (st, v["domain"]["status"].clone()),
        (StatusCode::OK, json!("active"))
    );

    // /lp-host: the page by its Host (x-lp-host is no longer trusted), sitemap and robots, unknown slugs 404.
    let host = ("host", "go.fernway.com");
    let (st, h, b) = t
        .raw("GET", &format!("/lp-host/{slug}"), &[UA, host], vec![])
        .await;
    assert_eq!(st, StatusCode::OK, "{}", text(&b));
    assert!(hdr(&h, "etag").contains(".base."));
    assert!(
        text(&b).contains(&format!("https://go.fernway.com/{slug}")),
        "canonical on their address"
    );
    let (st, _, _) = t
        .raw(
            "GET",
            &format!("/lp-host/{slug}"),
            &[UA, ("host", "go.fernway.com:443")],
            vec![],
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let (st, h, b) = t.raw("GET", "/lp-host/sitemap.xml", &[host], vec![]).await;
    assert_eq!(
        (st, hdr(&h, "content-type"), hdr(&h, "cache-control")),
        (
            StatusCode::OK,
            "application/xml; charset=utf-8".into(),
            "public, max-age=300".into()
        )
    );
    assert!(
        text(&b).contains(&format!("https://go.fernway.com/{slug}")),
        "{}",
        text(&b)
    );
    let (st, h, b) = t.raw("GET", "/lp-host/robots.txt", &[host], vec![]).await;
    assert_eq!(
        (st, hdr(&h, "content-type")),
        (StatusCode::OK, "text/plain; charset=utf-8".into())
    );
    assert!(
        text(&b).contains("Sitemap: https://go.fernway.com/sitemap.xml"),
        "{}",
        text(&b)
    );
    let (st, _, _) = t
        .raw(
            "GET",
            "/lp-host/sitemap.xml",
            &[("host", "go.unknown.com")],
            vec![],
        )
        .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _, _) = t.raw("GET", "/lp-host/no-such-page", &[host], vec![]).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _, _) = t.raw("GET", "/lp-host", &[host], vec![]).await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // The edge form now finds the page.
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/form?host=go.fernway.com&slug={slug}"),
            json!(null),
        )
        .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED, "{v}");
    let (st, _, b) = t
        .raw(
            "POST",
            &format!("/api/abm/lp/form?host=GO.fernway.com&slug={slug}"),
            &[ek],
            b"email=b%40birch.health".to_vec(),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{}", text(&b));
    assert_eq!(serde_json::from_slice::<Value>(&b).expect("j")["ok"], true);

    // A form on the subdomain: 303 to the page's own (relative) address.
    let (st, h, _) = t
        .raw(
            "POST",
            &format!("/lp-host/{slug}"),
            &[host],
            b"email=c%40acme.com".to_vec(),
        )
        .await;
    assert_eq!(
        (st, hdr(&h, "location")),
        (StatusCode::SEE_OTHER, format!("/{slug}?sent=1#form"))
    );

    // Renamed after publish: the old address answers 301 with the same query.
    let (st, v) = t
        .call(
            "PATCH",
            &format!("/api/abm/lp/pages/{id}"),
            json!({ "slug": "contract-review" }),
        )
        .await;
    assert_eq!(
        (st, v["page"]["oldSlugs"].clone()),
        (StatusCode::OK, json!([slug.clone()])),
        "{v}"
    );
    // A live page's edits wait for "Publish changes": visitors keep the published copy until then.
    assert_eq!(v["page"]["published"]["slug"], json!(slug.clone()));
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{id}/publish"),
            json!({ "live": true }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert!(
        wait_for(
            &t,
            "select count(*) from abm_lp_snapshots where page_id = $1 and slug = 'contract-review'",
            &id,
            1
        )
        .await,
        "recompiled"
    );
    snapshot::clear_snapshot_cache(lp);
    let (st, h, _) = t
        .raw(
            "GET",
            &format!("/lp-host/{slug}?utm_source=li"),
            &[host],
            vec![],
        )
        .await;
    assert_eq!(
        (st, hdr(&h, "location"), hdr(&h, "cache-control")),
        (
            StatusCode::MOVED_PERMANENTLY,
            "/contract-review?utm_source=li".into(),
            "public, max-age=3600".into()
        )
    );
    let (st, _, _) = t
        .raw("GET", "/lp-host/contract-review", &[host], vec![])
        .await;
    assert_eq!(st, StatusCode::OK);

    // A path on their site: the fake ping answers, the domain goes active; /lp-site serves only path sites.
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/domain",
            json!({ "host": "fernway.com", "path": "/resources" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (
            v["domain"]["host"].clone(),
            v["domain"]["path"].clone(),
            v["domain"]["status"].clone()
        ),
        (json!("fernway.com"), json!("/resources"), json!("active"))
    );
    assert!(wait_for(&t, "select count(*) from abm_lp_snapshots where page_id = $1 and host = 'fernway.com' and doc->>'prefix' = '/resources'", &id, 1).await, "recompiled for the path");
    let (st, h, b) = t
        .raw("GET", "/lp-site/fernway.com/_lp/ping", &[], vec![])
        .await;
    assert_eq!(
        (st, hdr(&h, "content-type"), text(&b)),
        (
            StatusCode::OK,
            "text/plain; charset=utf-8".into(),
            "lp-ok fernway.com".into()
        )
    );
    let (st, _, _) = t
        .raw("GET", "/lp-site/go.fernway.com/_lp/ping", &[], vec![])
        .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _, _) = t
        .raw("GET", "/lp-site/bad_host/_lp/ping", &[], vec![])
        .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _, b) = t
        .raw("GET", "/lp-site/fernway.com/sitemap.xml", &[], vec![])
        .await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        text(&b).contains("https://fernway.com/resources/contract-review"),
        "{}",
        text(&b)
    );
    let (st, h, b) = t
        .raw("GET", "/lp-site/fernway.com/contract-review", &[UA], vec![])
        .await;
    assert_eq!(st, StatusCode::OK, "{}", text(&b));
    assert!(hdr(&h, "etag").contains(".base."));
    assert!(
        text(&b).contains("action=\"/resources/contract-review\""),
        "the form posts to their address"
    );
    let (st, h, _) = t
        .raw(
            "POST",
            "/lp-site/fernway.com/contract-review",
            &[],
            format!("email=d%40acme.com&a={tok1}").into_bytes(),
        )
        .await;
    assert_eq!(
        (st, hdr(&h, "location")),
        (
            StatusCode::SEE_OTHER,
            format!(
                "/resources/contract-review?sent=1&a={}#form",
                serve::enc(&tok1)
            )
        )
    );
    let (st, _, _) = t.raw("GET", "/lp-site/fernway.com/nope", &[], vec![]).await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // Signed in: preview (no scripts, never indexed), resolve, results, mark.
    let (st, h, b) = t
        .raw(
            "GET",
            &format!("/api/abm/lp/pages/{id}/preview?account=acc_1"),
            &[],
            vec![],
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        (
            hdr(&h, "x-robots-tag"),
            hdr(&h, "cache-control"),
            hdr(&h, "content-security-policy")
        ),
        (
            "noindex".into(),
            "no-store".into(),
            "script-src 'none'; frame-ancestors 'self'".into()
        )
    );
    assert!(text(&b).contains("Preview"));
    let (st, h, b) = t
        .raw("GET", "/api/abm/lp/pages/lp_nope/preview", &[], vec![])
        .await;
    assert_eq!(
        (st, hdr(&h, "content-type"), text(&b)),
        (
            StatusCode::NOT_FOUND,
            "text/plain;charset=UTF-8".into(),
            "Not found".into()
        )
    );
    let (st, v) = t
        .call(
            "GET",
            &format!("/api/abm/lp/pages/{id}/resolve?account=acc_1"),
            json!(null),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (v["kind"].clone(), v["versionId"].clone()),
        (json!("company"), json!("company:acc_1"))
    );
    assert!(v["html"].as_str().is_some_and(|h| h.contains("<html")));
    let (st, v) = t
        .call(
            "GET",
            &format!("/api/abm/lp/pages/{id}/resolve?industry=Logistics&size=abc"),
            json!(null),
        )
        .await;
    assert_eq!(
        (st, v["kind"].clone(), v["versionId"].clone()),
        (StatusCode::OK, json!("base"), json!("base"))
    );
    let (st, v) = t
        .call("GET", "/api/abm/lp/pages/lp_nope/resolve", json!(null))
        .await;
    assert_eq!(
        (st, v),
        (StatusCode::NOT_FOUND, json!({ "error": "Page not found" }))
    );
    let (st, v) = t
        .call(
            "GET",
            &format!("/api/abm/lp/pages/{id}/results?range=7"),
            json!(null),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (v["page"]["id"].clone(), v["page"]["status"].clone()),
        (json!(id), json!("live"))
    );
    assert!(v["brand"].is_object() && v["results"].is_object());
    assert_eq!(v["results"]["range"], 7);
    assert_eq!(v["results"]["meetings"]["crm"], false);
    let rows = v["results"]["companyRows"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let acme = rows
        .iter()
        .find(|r| r["id"] == "acc_1")
        .cloned()
        .unwrap_or(Value::Null);
    assert!(acme.is_object(), "acc_1 engaged: {v}");
    let (st, v) = t
        .call("POST", &format!("/api/abm/lp/pages/{id}/mark"), json!({}))
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Only pages on your own site are marked this way" })
        )
    );
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/pages",
            json!({ "from": "site", "url": "https://www.fernway.com/pricing?x=1" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let site_id = v["page"]["id"].as_str().expect("site").to_owned();
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{site_id}/mark"),
            json!({}),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let u = url::Url::parse(v["url"].as_str().expect("url")).expect("u");
    assert_eq!(
        (u.host_str(), u.path()),
        (Some("www.fernway.com"), "/pricing")
    );
    let tok = u
        .query_pairs()
        .find(|(k, _)| k == "gtme_edit")
        .map(|(_, v)| v.into_owned())
        .expect("token");
    assert_eq!(
        gtm_areas::abm_lp::site::read_edit_token(lp, &tok, chrono::Utc::now().timestamp_millis()),
        Some((t.co.clone(), site_id.clone()))
    );
    assert_eq!(
        gtm_areas::abm_lp::site::read_edit_token(
            lp,
            &tok,
            chrono::Utc::now().timestamp_millis() + 7_300_000
        ),
        None
    );

    // Removing the subdomain; unpublishing drops the snapshot (the page 404s).
    let (st, v) = t
        .call("POST", "/api/abm/lp/domain", json!({ "remove": true }))
        .await;
    assert_eq!((st, v["domain"].clone()), (StatusCode::OK, Value::Null));
    let (st, _) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{id}/publish"),
            json!({}),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert!(
        wait_for(
            &t,
            "select count(*) from abm_lp_snapshots where page_id = $1",
            &id,
            0
        )
        .await,
        "dropped"
    );
    snapshot::clear_snapshot_cache(lp);
    let (st, _, _) = t.raw("GET", &format!("/lp/{id}"), &[UA], vec![]).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

/// Every real form is kept: past the usual pace it's saved and waits for a check; in a flood, or when it can't be saved,
/// the visitor is told so and never sees the thank-you. Long messages arrive whole.
#[tokio::test]
async fn forms_are_never_lost() {
    let Some(t) = start_with("forms", |_| {}).await else {
        return;
    };
    let lp = &t.api.lp;
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/pages",
            json!({ "from": "template", "template": "report" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let id = v["page"]["id"].as_str().expect("id").to_owned();
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{id}/publish"),
            json!({ "live": true }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let page = snapshot::snapshot_by_id(lp, &id)
        .await
        .expect("snap")
        .expect("live")["page"]
        .clone();
    let states = || async {
        let held: i64 = sqlx::query_scalar(
            "select count(*) from abm_lp_forms where page_id = $1 and hubspot = 'held'",
        )
        .bind(&id)
        .fetch_one(&t.db)
        .await
        .expect("held");
        let all: i64 = sqlx::query_scalar("select count(*) from abm_lp_forms where page_id = $1")
            .bind(&id)
            .fetch_one(&t.db)
            .await
            .expect("all");
        (all, held)
    };

    // Seven colleagues from one office: seven leads, the last two waiting for a check, one card about them.
    for i in 0..7 {
        let f = [("email".to_owned(), format!("p{i}@acme.com"))];
        serve::submit_form(lp, &t.co, &page, &f, "203.0.113.9")
            .await
            .expect("saved");
    }
    assert_eq!(states().await, (7, 2));
    let card: Vec<(String, Value)> = sqlx::query_as(
        "select title, action from needs_attention where company_id = $1::uuid and id like 'form.held:%'",
    )
    .bind(&t.co)
    .fetch_all(&t.db)
    .await
    .expect("card");
    assert_eq!(card.len(), 1, "{card:?}");
    assert!(card[0].0.starts_with("Check the form fills"), "{card:?}");
    // "They're real": they go on like the others.
    gtm_areas::sent::allowed(&t.db, &t.co, &card[0].1["body"]["run"])
        .await
        .expect("release");
    assert_eq!(states().await, (7, 0));

    let post = |body: String| {
        let (t, id) = (&t, &id);
        async move {
            t.raw(
                "POST",
                &format!("/lp/{id}"),
                &[("content-type", "application/x-www-form-urlencoded")],
                body.into_bytes(),
            )
            .await
        }
    };
    // A long message is kept whole; one that's too long is refused in words.
    let long = "word ".repeat(2000);
    let (st, _, _) = post(format!(
        "email=long%40acme.com&message={}",
        long.replace(' ', "+")
    ))
    .await;
    assert_eq!(st, StatusCode::SEE_OTHER);
    let kept: String = sqlx::query_scalar(
        "select data->>'message' from abm_lp_forms where data->>'email' = 'long@acme.com'",
    )
    .fetch_one(&t.db)
    .await
    .expect("kept");
    assert_eq!(kept, long);
    let (st, h, b) = post(format!(
        "email=a%40acme.com&message={}",
        "x".repeat(210_000)
    ))
    .await;
    assert_eq!(st, StatusCode::PAYLOAD_TOO_LARGE);
    assert!(hdr(&h, "location").is_empty() && text(&b).contains("too long"));
    // A bad address isn't "sent" either.
    let (st, _, b) = post("email=nope".into()).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert!(text(&b).contains("Enter a work email"));

    // A flood: not saved, and said so.
    let before = states().await.0;
    sqlx::query("update rate_limits set count = 100000 where key = $1")
        .bind(format!("lp-form:{id}"))
        .execute(&t.db)
        .await
        .expect("flood");
    let now = chrono::Utc::now().timestamp_millis();
    for k in [now, now + 60_000] {
        sqlx::query("insert into rate_limits (key, window_start, count) values ($1, to_timestamp($2::bigint), 100000) on conflict (key, window_start) do update set count = 100000")
            .bind(format!("lp-form:{id}"))
            .bind(k / 60_000 * 60)
            .execute(&t.db)
            .await
            .expect("flood");
    }
    let (st, h, b) = post("email=flood%40acme.com".into()).await;
    assert_eq!(st, StatusCode::TOO_MANY_REQUESTS);
    assert!(hdr(&h, "location").is_empty() && text(&b).contains("wasn’t sent"));
    assert_eq!(states().await.0, before);

    // The save itself fails: the same, never "sent".
    sqlx::query("delete from rate_limits")
        .execute(&t.db)
        .await
        .expect("calm");
    sqlx::query("alter table abm_lp_forms rename to abm_lp_forms_away")
        .execute(&t.db)
        .await
        .expect("away");
    let (st, h, b) = post("email=lost%40acme.com".into()).await;
    assert_eq!(st, StatusCode::SERVICE_UNAVAILABLE);
    assert!(hdr(&h, "location").is_empty() && text(&b).contains("Try again"));
}
