//! Pages: create from a template / brief / design / link / site, the page model, save with rev (409 stale), slug,
//! audience versions, company versions written on the stand-in writer, approve, publish, previews, the wrapper's
//! 400/413 answers.

use super::{start, two_accounts};
use axum::http::StatusCode;
use serde_json::json;

#[tokio::test]
async fn pages_routes() {
    let Some(t) = start("pages").await else {
        return;
    };
    t.seed_accounts(two_accounts()).await;

    // The wrapper: bad JSON, too large, unknown template.
    let (st, _, b) = t
        .raw(
            "POST",
            "/api/abm/lp/pages",
            &[("content-type", "application/json")],
            b"{nope".to_vec(),
        )
        .await;
    assert_eq!(
        (st, String::from_utf8_lossy(&b).to_string()),
        (StatusCode::BAD_REQUEST, r#"{"error":"Bad request"}"#.into())
    );
    let big = format!("{{\"x\":\"{}\"}}", "a".repeat(100_001));
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/pages",
            serde_json::from_str(&big).expect("j"),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::PAYLOAD_TOO_LARGE,
            json!({ "error": "Too large" })
        )
    );
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/pages",
            json!({ "from": "template", "template": "nope" }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Pick a template" })
        )
    );
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/pages",
            json!({ "from": "brief", "brief": "short" }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Say what the page is for, in a sentence or two" })
        )
    );
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/pages",
            json!({ "from": "link", "url": "http://x.com" }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Paste a full link that starts with https://" })
        )
    );

    // From a template.
    let key = gtm_lp_render::lp::template_keys()[0];
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/pages",
            json!({ "from": "template", "template": key }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let page = v["page"].clone();
    let id = page["id"].as_str().expect("id").to_owned();
    assert!(id.starts_with("lp_"));
    assert_eq!(page["status"], "draft");
    assert!(page["sections"].as_array().is_some_and(|s| !s.is_empty()));

    // A second page with the same name gets "-2".
    let (_, v2) = t
        .call(
            "POST",
            "/api/abm/lp/pages",
            json!({ "from": "template", "template": key }),
        )
        .await;
    assert_eq!(
        v2["page"]["slug"],
        format!("{}-2", page["slug"].as_str().expect("s"))
    );
    let id2 = v2["page"]["id"].as_str().expect("id2").to_owned();

    // From a link (mock providers: a fixed structure), a site, a brief (stand-in writer), a design.
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/pages",
            json!({ "from": "link", "url": "https://www.example.com/x" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["page"]["name"], "Like example.com");
    assert_eq!(v["page"]["sections"].as_array().map(Vec::len), Some(6));
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/pages",
            json!({ "from": "site", "url": "https://www.fernway.com/" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["page"]["name"], "fernway.com home page");
    assert_eq!(
        v["page"]["site"],
        json!({ "url": "https://www.fernway.com/", "path": "/", "marks": [] })
    );
    let (st, v) = t.call("POST", "/api/abm/lp/pages", json!({ "from": "brief", "brief": "A page for logistics teams about contract review", "write": false })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let brief_id = v["page"]["id"].as_str().expect("b").to_owned();
    // No AI connected in Outbound settings under WRITER=mock: the brief waits.
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{brief_id}/brief"),
            json!({}),
        )
        .await;
    assert_eq!(st, StatusCode::CONFLICT, "{v}");
    assert_eq!(v["code"], "connect_ai");
    let design = gtm_lp_render::designs::design_keys()[0];
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/pages",
            json!({ "from": "design", "design": design, "name": "Mine" }),
        )
        .await;
    assert_eq!(
        (st, v["page"]["name"].clone()),
        (StatusCode::OK, json!("Mine"))
    );
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/pages",
            json!({ "from": "design", "design": "nope" }),
        )
        .await;
    assert_eq!(
        (st, v),
        (StatusCode::BAD_REQUEST, json!({ "error": "Pick a design" }))
    );

    // The list.
    let (st, v) = t.call("GET", "/api/abm/lp/pages", json!(null)).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["pages"].as_array().map(Vec::len), Some(6));
    assert!(v["brand"]["name"].is_string());
    assert!(v["views"].is_object());

    // One page's model: accounts with fact counts and links.
    let (st, v) = t
        .call("GET", &format!("/api/abm/lp/pages/{id}"), json!(null))
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["accounts"][0]["facts"], 4);
    assert!(v["accounts"][0].get("emails").is_none());
    assert_eq!(v["accounts"][0]["tags"]["company.name"], "Acme Logistics");
    let link = v["links"]["acc_1"].as_str().expect("link");
    assert!(
        link.starts_with(&format!("http://localhost:3300/lp/{id}?a=")),
        "{link}"
    );
    assert_eq!(v["forms"], 0);
    let rev = v["page"]["rev"].clone();
    let (st, _) = t
        .call("GET", "/api/abm/lp/pages/lp_missing", json!(null))
        .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // Save: name, slug taken by the other page, SEO; a stale rev is 409.
    let (st, v) = t.call("PATCH", &format!("/api/abm/lp/pages/{id}"), json!({ "rev": rev, "name": "  Contract <b>review</b> ", "seo": { "title": "T", "description": "<i>D</i>" }, "holdout": 70 })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["page"]["name"], "Contract <b>review</b>");
    assert_eq!(
        v["page"]["seo"],
        json!({ "title": "T", "description": "D" })
    );
    assert_eq!(v["page"]["holdout"], 50);
    let (st, v) = t
        .call(
            "PUT",
            &format!("/api/abm/lp/pages/{id}"),
            json!({ "rev": rev, "name": "x" }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::CONFLICT,
            json!({ "error": "Someone else changed this page", "code": "stale" })
        )
    );
    let other = v2["page"]["slug"].as_str().expect("s").to_owned();
    let (st, v) = t
        .call(
            "GET",
            &format!("/api/abm/lp/pages/{id}/slug?s={other}"),
            json!(null),
        )
        .await;
    assert_eq!(
        (st, v),
        (StatusCode::OK, json!({ "slug": other, "taken": true }))
    );
    let (_, v) = t
        .call(
            "GET",
            &format!("/api/abm/lp/pages/{id}/slug?s=Brand%20New!"),
            json!(null),
        )
        .await;
    assert_eq!(v, json!({ "slug": "brand-new", "taken": false }));
    let (st, v) = t
        .call(
            "PATCH",
            &format!("/api/abm/lp/pages/{id}"),
            json!({ "seo": { "image": "lp-share/other/up-abc.png" } }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Upload the picture again" })
        )
    );

    // Audience versions: add, reorder, change, delete.
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{id}/audience"),
            json!({ "name": "" }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Name the version" })
        )
    );
    let (st, v) = t.call("POST", &format!("/api/abm/lp/pages/{id}/audience"), json!({ "name": "Logistics", "audience": { "match": "any", "rules": [{ "field": "industry", "op": "is", "value": "Logistics" }] } })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let vid = v["version"]["id"].as_str().expect("vid").to_owned();
    assert_eq!(v["version"]["priority"], 1);
    assert_eq!(v["version"]["status"], "draft");
    let (_, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{id}/audience"),
            json!({ "name": "Health", "priority": 1, "color": "#ABCDEF" }),
        )
        .await;
    let vid2 = v["version"]["id"].as_str().expect("vid2").to_owned();
    assert_eq!(v["version"]["color"], "#abcdef");
    assert_eq!(v["page"]["versions"][0]["id"], vid2);
    let (_, v) = t
        .call(
            "PUT",
            &format!("/api/abm/lp/pages/{id}/audience"),
            json!({ "order": [vid] }),
        )
        .await;
    assert_eq!(v["page"]["versions"][0]["id"], vid);
    let (st, v) = t
        .call(
            "PATCH",
            &format!("/api/abm/lp/pages/{id}/audience/{vid}"),
            json!({ "status": "ready", "name": "Freight" }),
        )
        .await;
    assert_eq!(
        (
            st,
            v["version"]["name"].clone(),
            v["version"]["status"].clone()
        ),
        (StatusCode::OK, json!("Freight"), json!("ready"))
    );
    let (st, v) = t
        .call(
            "PATCH",
            &format!("/api/abm/lp/pages/{id}/audience/v_nope"),
            json!({}),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::NOT_FOUND,
            json!({ "error": "Version not found" })
        )
    );
    let (st, v) = t
        .call(
            "DELETE",
            &format!("/api/abm/lp/pages/{id}/audience/{vid2}"),
            json!(null),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["page"]["versions"].as_array().map(Vec::len), Some(1));

    // Company versions: write (stand-in writer, in the background), edit, approve, approve-all. The AI is connected.
    sqlx::query("insert into outbound_settings (workspace_id, connections) values ($1::uuid, '{\"claude\": true}')").bind(&t.co).execute(&t.db).await.expect("settings");
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{id}/write"),
            json!({ "sample": true }),
        )
        .await;
    assert_eq!((st, v), (StatusCode::OK, json!({ "started": 2 })));
    let mut done = false;
    for _ in 0..50 {
        let n: i64 = sqlx::query_scalar(
            "select count(*) from abm_lp_versions where page_id = $1 and status <> 'writing'",
        )
        .bind(&id)
        .fetch_one(&t.db)
        .await
        .expect("n");
        if n == 2 {
            done = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(done, "versions written");
    let (st, v) = t
        .call(
            "PUT",
            &format!("/api/abm/lp/pages/{id}/versions/acc_9"),
            json!({ "approve": true }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::NOT_FOUND,
            json!({ "error": "No version for that company yet" })
        )
    );
    let (st, v) = t
        .call(
            "PUT",
            &format!("/api/abm/lp/pages/{id}/versions/acc_1"),
            json!({ "approve": true }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["version"]["status"], "approved");
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{id}/approve-all"),
            json!({ "accountIds": ["acc_2"] }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");

    // Publish and unpublish.
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{id}/publish"),
            json!({ "live": true }),
        )
        .await;
    assert_eq!(
        (st, v["page"]["status"].clone()),
        (StatusCode::OK, json!("live"))
    );
    assert!(v["page"]["publishedAt"].is_string());
    let (_, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{id}/publish"),
            json!({}),
        )
        .await;
    assert_eq!(v["page"]["status"], "draft");

    // Gallery previews.
    let (st, h, b) = t
        .raw(
            "GET",
            &format!("/api/abm/lp/templates/{key}/preview"),
            &[],
            vec![],
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(h["x-robots-tag"], "noindex");
    assert!(String::from_utf8_lossy(&b).contains("<html"));
    let (st, _, b) = t
        .raw("GET", "/api/abm/lp/templates/nope/preview", &[], vec![])
        .await;
    assert_eq!(
        (st, String::from_utf8_lossy(&b).to_string()),
        (StatusCode::NOT_FOUND, "Not found".into())
    );
    let (st, h, _) = t
        .raw(
            "GET",
            &format!("/api/abm/lp/designs/{design}/preview?top=1&brand=1"),
            &[],
            vec![],
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        h["content-security-policy"],
        "script-src 'none'; frame-ancestors 'self'"
    );

    // Delete.
    let (st, v) = t
        .call("DELETE", &format!("/api/abm/lp/pages/{id2}"), json!(null))
        .await;
    assert_eq!((st, v), (StatusCode::OK, json!({ "ok": true })));
    let (st, _) = t
        .call("GET", &format!("/api/abm/lp/pages/{id2}"), json!(null))
        .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

/// The publish check: a template's sample words block Publish, Approve all and approving one; once the page is the
/// customer's own words it publishes. A live page's edits wait for "Publish changes": visitors keep the published copy.
#[tokio::test]
async fn publish_check_and_published_copy() {
    let Some(t) = super::start_with("publishcheck", |lp| {
        let mut env = (*lp.env).clone();
        env.no_sample_check = false;
        lp.env = std::sync::Arc::new(env);
    })
    .await
    else {
        return;
    };
    t.seed_accounts(two_accounts()).await;
    let key = gtm_lp_render::lp::template_keys()[0];
    let (_, v) = t
        .call(
            "POST",
            "/api/abm/lp/pages",
            json!({ "from": "template", "template": key }),
        )
        .await;
    let id = v["page"]["id"].as_str().expect("id").to_owned();
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{id}/publish"),
            json!({ "live": true }),
        )
        .await;
    assert_eq!(st, StatusCode::CONFLICT, "{v}");
    assert_eq!(v["code"], "sample");
    assert!(
        v["error"]
            .as_str()
            .is_some_and(|e| e.starts_with("Replace the sample words before publishing: "))
    );
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{id}/approve-all"),
            json!({}),
        )
        .await;
    assert_eq!(
        (st, v["code"].clone()),
        (StatusCode::CONFLICT, json!("sample"))
    );

    // The customer's own words publish.
    let (_, v) = t
        .call("GET", &format!("/api/abm/lp/pages/{id}"), json!(null))
        .await;
    let rev = v["page"]["rev"].clone();
    let own = json!([{ "id": "h1", "kind": "hero", "f": { "headline": "Every contract", "accent": "in one place", "sub": "Fernway keeps renewals on time." } }]);
    let (st, v) = t
        .call(
            "PATCH",
            &format!("/api/abm/lp/pages/{id}"),
            json!({ "rev": rev, "sections": own, "parts": {} }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{id}/publish"),
            json!({ "live": true }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert!(v["page"]["published"].is_null());
    let slug = v["page"]["slug"].as_str().expect("slug").to_owned();

    // An edit to the live page stays a draft; visitors keep the published words until it is published again.
    let (_, v) = t
        .call("GET", &format!("/api/abm/lp/pages/{id}"), json!(null))
        .await;
    let mut edited = own.clone();
    edited[0]["f"]["headline"] = json!("Renewals on time");
    let (st, v) = t
        .call(
            "PATCH",
            &format!("/api/abm/lp/pages/{id}"),
            json!({ "rev": v["page"]["rev"], "sections": edited }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        v["page"]["published"]["sections"][0]["f"]["headline"],
        "Every contract"
    );
    assert_eq!(
        v["page"]["sections"][0]["f"]["headline"],
        "Renewals on time"
    );
    let seen = gtm_areas::abm_lp::serve::page_by_slug(&t.api.lp, &t.co, &slug)
        .await
        .expect("serve")
        .expect("page");
    assert_eq!(seen["sections"][0]["f"]["headline"], "Every contract");
    assert!(seen["published"].is_null());
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{id}/publish"),
            json!({ "live": true }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert!(v["page"]["published"].is_null());
    let seen = gtm_areas::abm_lp::serve::page_by_slug(&t.api.lp, &t.co, &slug)
        .await
        .expect("serve")
        .expect("page");
    assert_eq!(seen["sections"][0]["f"]["headline"], "Renewals on time");
}
