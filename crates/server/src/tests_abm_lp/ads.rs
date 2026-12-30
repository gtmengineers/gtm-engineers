//! Ads ↔ pages and 1:1 ads: masters (create, list, one, save), words written on the stand-in writer (waiting until the
//! AI is connected), edit + approve (drawn and made the account's 1:1 creative), approve all, the JPEG preview, the
//! picture in mock mode (a stand-in, no money held), the "Lands on" picker (campaign, link, default), the Ads → pages
//! board (add, update, make, remove) and Send to CRM without HubSpot.

use super::{start, start_with, two_accounts};
use axum::http::StatusCode;
use serde_json::{Value, json};

#[tokio::test]
async fn oneads_routes() {
    let Some(t) = start("oneads").await else {
        return;
    };
    t.seed_accounts(two_accounts()).await;

    let (st, v) = t.call("GET", "/api/abm/oneads", Value::Null).await;
    assert_eq!((st, v), (StatusCode::OK, json!({ "masters": [] })));
    let (st, v) = t.call("GET", "/api/abm/oneads/ad_nope", Value::Null).await;
    assert_eq!(
        (st, v),
        (StatusCode::NOT_FOUND, json!({ "error": "Ad not found" }))
    );

    // Create: the customer's offer in the words, {company} in the headline.
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/oneads",
            json!({ "name": "  Q1 <b>push</b> " }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let m = v["master"].clone();
    let id = m["id"].as_str().expect("id").to_owned();
    assert!(id.starts_with("ad_") && id.len() == 11, "{id}");
    assert_eq!(m["name"], "Q1 push");
    assert_eq!(m["sizes"], json!(["wide", "square"]));
    assert_eq!(m["pay"], "credits");
    assert_eq!(m["brief"]["layout"], "left");
    assert!(
        m["text"]["headline"]
            .as_str()
            .expect("h")
            .starts_with("{company}, ")
    );
    assert_eq!(
        m["slots"],
        json!({ "name": true, "industry": false, "problem": true, "logo": false, "problemInstruction": m["slots"]["problemInstruction"] })
    );
    let (_, v) = t.call("POST", "/api/abm/oneads", json!({})).await;
    assert_eq!(v["master"]["name"], "1:1 ad");

    // Save: unknown layout and sizes ignored, words cleaned.
    let (st, v) = t
        .call("PUT", &format!("/api/abm/oneads/{id}"), json!({ "brief": { "picture": "A calm\n office", "layout": "diagonal" }, "text": { "headline": "{company}, faster contracts" }, "sizes": ["square", "huge"], "pay": "nope" }))
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["master"]["brief"]["picture"], "A calm office");
    assert_eq!(v["master"]["brief"]["layout"], "left");
    assert_eq!(v["master"]["sizes"], json!(["square"]));
    assert_eq!(v["master"]["pay"], "credits");
    assert_eq!(
        v["master"]["text"]["headline"],
        "{company}, faster contracts"
    );
    assert_eq!(v["master"]["text"]["button"], "Learn more");

    // One: master, no versions yet, accounts with a fact count.
    let (st, v) = t
        .call("GET", &format!("/api/abm/oneads/{id}"), Value::Null)
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["versions"], json!([]));
    let accs = v["accounts"].as_array().expect("a");
    assert_eq!(accs.len(), 2);
    assert!(accs.iter().all(|a| a["facts"].is_number()), "{v}");

    // Write: no AI connected under the stand-in writer → waiting.
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/oneads/{id}/write"),
            json!({ "sample": true }),
        )
        .await;
    assert_eq!((st, v), (StatusCode::OK, json!({ "written": 2 })));
    let (_, v) = t
        .call("GET", &format!("/api/abm/oneads/{id}"), Value::Null)
        .await;
    for x in v["versions"].as_array().expect("v") {
        assert_eq!(
            (x["status"].clone(), x["error"].clone()),
            (json!("waiting"), json!("Waiting for your Claude")),
            "{x}"
        );
    }
    let (st, v) = t
        .call(
            "PUT",
            &format!("/api/abm/oneads/{id}/versions/acc_1"),
            json!({ "approve": true }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::CONFLICT,
            json!({ "error": "Waiting for your Claude" })
        )
    );

    // Connect the AI: waiting ones are written again; the headline filled from the account.
    sqlx::query("insert into outbound_settings (workspace_id, connections) values ($1::uuid, '{\"claude\": true}'::jsonb)")
        .bind(&t.co)
        .execute(&t.db)
        .await
        .expect("settings");
    let (st, v) = t
        .call("POST", &format!("/api/abm/oneads/{id}/write"), json!({}))
        .await;
    assert_eq!((st, v), (StatusCode::OK, json!({ "written": 2 })));
    let (_, v) = t
        .call("GET", &format!("/api/abm/oneads/{id}"), Value::Null)
        .await;
    let vs = v["versions"].as_array().expect("v");
    let a1 = vs
        .iter()
        .find(|x| x["accountId"] == "acc_1")
        .expect("acc_1");
    assert_eq!(a1["status"], "draft", "{a1}");
    assert_eq!(a1["values"]["headline"], "Acme Logistics, faster contracts");
    assert_eq!(a1["why"]["headline"], "Field");
    assert_eq!(a1["masterId"], json!(id));
    // Again by id: only that one.
    let (_, v) = t
        .call(
            "POST",
            &format!("/api/abm/oneads/{id}/write"),
            json!({ "accountIds": ["acc_2", "acc_9"] }),
        )
        .await;
    assert_eq!(v, json!({ "written": 1 }));
    let (_, v) = t.call("GET", "/api/abm/oneads", Value::Null).await;
    let listed = v["masters"]
        .as_array()
        .expect("m")
        .iter()
        .find(|x| x["id"] == json!(id))
        .cloned()
        .expect("listed");
    assert_eq!(listed["versions"], json!({ "draft": 2 }));

    // Edit + approve.
    let (st, v) = t
        .call(
            "PUT",
            &format!("/api/abm/oneads/{id}/versions/acc_9"),
            json!({ "approve": true }),
        )
        .await;
    assert_eq!(
        (st, v),
        (StatusCode::NOT_FOUND, json!({ "error": "Not written yet" }))
    );
    let (st, v) = t
        .call(
            "PUT",
            &format!("/api/abm/oneads/{id}/versions/acc_1"),
            json!({ "values": { "headline": "Hi <i>Acme</i>\tteam", "line": 5 } }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["version"]["values"]["headline"], "Hi Acme team");
    assert_eq!(v["version"]["why"]["headline"], "Edited by you");
    assert_ne!(v["version"]["why"]["line"], "Edited by you");
    let (st, v) = t
        .call(
            "PUT",
            &format!("/api/abm/oneads/{id}/versions/acc_1"),
            json!({ "approve": true }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["version"]["status"], "approved");
    let key = v["version"]["images"]["square"]
        .as_str()
        .expect("square key")
        .to_owned();
    assert!(
        key.ends_with(&format!("abm-{id}-acc_1-square.jpg")),
        "{key}"
    );
    let bytes = t.api.lp.files.read(&key).await.expect("drawn");
    let img = gtm_areas::ads::make::decode(&bytes).expect("jpeg");
    assert_eq!((img.width(), img.height()), (1080, 1080));
    // The account's 1:1 creative in the ABM document.
    let doc: Value = sqlx::query_scalar("select doc from abm_flow where company_id = $1")
        .bind(&t.co)
        .fetch_one(&t.db)
        .await
        .expect("flow");
    let cr = doc["creatives"].as_array().expect("creatives");
    assert_eq!(cr.len(), 1);
    assert_eq!(cr[0]["id"], json!(format!("ad-{id}-acc_1")));
    assert_eq!(cr[0]["name"], "Acme Logistics · 1:1");
    assert_eq!(cr[0]["headline"], "Hi Acme team");
    assert_eq!(cr[0]["status"], "approved");
    assert!(
        cr[0]["img"]
            .as_str()
            .expect("img")
            .starts_with("/api/ads/file?k=ads%2F")
    );
    // Editing an approved one puts it back to draft.
    let (_, v) = t
        .call(
            "PUT",
            &format!("/api/abm/oneads/{id}/versions/acc_1"),
            json!({ "values": { "button": "Book a call" } }),
        )
        .await;
    assert_eq!(v["version"]["status"], "draft");

    // Approve all: every draft with no flags.
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/oneads/{id}/approve-all"),
            json!({}),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let n = v["approved"].as_u64().expect("n");
    let (_, v) = t
        .call("GET", &format!("/api/abm/oneads/{id}"), Value::Null)
        .await;
    let approved = v["versions"]
        .as_array()
        .expect("v")
        .iter()
        .filter(|x| x["status"] == "approved")
        .count();
    assert_eq!(approved as u64, n);
    assert!(n >= 1);

    // Preview: a JPEG of the size asked; any failure is a plain 404.
    let (st, h, b) = t
        .raw(
            "GET",
            &format!("/api/abm/oneads/{id}/preview?size=square&account=acc_1"),
            &[],
            vec![],
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(h["content-type"], "image/jpeg");
    assert_eq!(h["cache-control"], "private, no-store");
    let img = gtm_areas::ads::make::decode(&b).expect("jpeg");
    assert_eq!((img.width(), img.height()), (1080, 1080));
    let (_, _, b) = t
        .raw("GET", &format!("/api/abm/oneads/{id}/preview"), &[], vec![])
        .await;
    let img = gtm_areas::ads::make::decode(&b).expect("jpeg");
    assert_eq!((img.width(), img.height()), (1200, 627));
    let (st, _, b) = t
        .raw("GET", "/api/abm/oneads/ad_nope/preview", &[], vec![])
        .await;
    assert_eq!(
        (st, String::from_utf8_lossy(&b).to_string()),
        (StatusCode::NOT_FOUND, "Not found".into())
    );

    // Picture: needs a description; an own key needs the key; in mock mode a stand-in, no money held.
    let (_, v) = t
        .call("POST", "/api/abm/oneads", json!({ "name": "Bare" }))
        .await;
    let bare = v["master"]["id"].as_str().expect("bare").to_owned();
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/oneads/{bare}/picture"),
            json!({}),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Describe the picture first" })
        )
    );
    t.call(
        "PUT",
        &format!("/api/abm/oneads/{bare}"),
        json!({ "brief": { "picture": "A harbour at dawn" }, "pay": "fal" }),
    )
    .await;
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/oneads/{bare}/picture"),
            json!({}),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Add your fal key in Settings › Media first" })
        )
    );
    let (st, v) = t
        .call("POST", &format!("/api/abm/oneads/{id}/picture"), json!({}))
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    // Already "ready" when the stand-in was quicker than the reply.
    let first = &v["master"]["pictures"]["square"]["state"];
    assert!(first == "making" || first == "ready", "{first}");
    let mut pic = Value::Null;
    for _ in 0..100 {
        let (_, v) = t
            .call("GET", &format!("/api/abm/oneads/{id}"), Value::Null)
            .await;
        pic = v["master"]["pictures"]["square"].clone();
        if pic["state"] != "making" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(pic["state"], "ready", "{pic}");
    let pk = pic["key"].as_str().expect("key");
    assert!(pk.ends_with(&format!("abm-{id}-square-0.jpg")), "{pk}");
    assert!(t.api.lp.files.read(pk).await.is_some());
    let held: i64 = sqlx::query_scalar("select count(*) from ledger")
        .fetch_one(&t.db)
        .await
        .expect("ledger");
    assert_eq!(held, 0);
}

#[tokio::test]
async fn landing_and_board_routes() {
    // An https app address: LinkedIn campaigns only take https:// landing links (as in Node).
    let Some(t) = start_with("adsboard", |lp| {
        let mut env = (*lp.env).clone();
        env.app_origin = "https://app.example.com".into();
        lp.env = std::sync::Arc::new(env);
    })
    .await
    else {
        return;
    };
    let mut accs = two_accounts();
    accs[0]["crm"] = json!({ "id": "9001" });
    t.seed_accounts(accs).await;

    // A live page with a Logistics version.
    let key = gtm_lp_render::lp::template_keys()[0];
    let (_, v) = t
        .call(
            "POST",
            "/api/abm/lp/pages",
            json!({ "from": "template", "template": key }),
        )
        .await;
    let pid = v["page"]["id"].as_str().expect("id").to_owned();
    let (st, v) = t
        .call("POST", &format!("/api/abm/lp/pages/{pid}/audience"), json!({ "name": "Logistics", "status": "ready", "audience": { "match": "any", "rules": [{ "field": "industry", "values": ["Logistics"] }] } }))
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{pid}/publish"),
            json!({ "live": true }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");

    // The picker: every page with its versions.
    let (st, v) = t.call("GET", "/api/abm/lp/landing", Value::Null).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let p0 = v["pages"][0].clone();
    assert_eq!(
        (p0["id"].clone(), p0["status"].clone()),
        (json!(pid), json!("live"))
    );
    assert_eq!(
        p0["url"],
        json!(format!("https://app.example.com/lp/{pid}"))
    );
    let vid = p0["versions"][0]["id"].as_str().expect("vid").to_owned();
    assert_eq!(p0["versions"][0]["industries"], json!(["Logistics"]));
    // One page's model for the preview, and whether a company has its own page.
    let (st, v) = t
        .call(
            "GET",
            &format!("/api/abm/lp/landing?page={pid}&account=acc_1"),
            Value::Null,
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["company"], Value::Null);
    assert_eq!(v["page"]["id"], json!(pid));
    assert!(v["page"]["versions"].is_array() && v["brand"].is_object());
    let (st, v) = t
        .call("GET", "/api/abm/lp/landing?page=lp_nope", Value::Null)
        .await;
    assert_eq!(
        (st, v),
        (StatusCode::NOT_FOUND, json!({ "error": "Page not found" }))
    );

    // POST: links and defaults.
    let (st, v) = t.call("POST", "/api/abm/lp/landing", json!({})).await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Pick the campaign" })
        )
    );
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/landing",
            json!({ "link": { "target": { "url": "http://x.com" }, "name": "A", "id": "c1" } }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Use an https:// page" })
        )
    );
    let (_, v) = t.call("POST", "/api/abm/lp/landing", json!({ "link": { "target": { "url": " https://x.com/a " }, "name": "A", "id": "c1" } })).await;
    assert_eq!(v, json!({ "url": "https://x.com/a" }));
    let (_, v) = t
        .call(
            "POST",
            "/api/abm/lp/landing",
            json!({ "link": { "target": null, "name": "A", "id": "c1" } }),
        )
        .await;
    assert_eq!(v, json!({ "url": "" }));
    let (st, v) = t.call("POST", "/api/abm/lp/landing", json!({ "link": { "target": { "pageId": pid, "versionId": "company" }, "name": "A", "id": "c1" } })).await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Their company page is for 1:1 campaigns" })
        )
    );
    let (st, v) = t.call("POST", "/api/abm/lp/landing", json!({ "link": { "target": { "pageId": pid, "versionId": "v_gone" }, "name": "A", "id": "c1" } })).await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "That version isn't on this page" })
        )
    );
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/landing",
            json!({ "link": { "target": { "pageId": "lp_x" }, "name": "A", "id": "c1" } }),
        )
        .await;
    assert_eq!(
        (st, v),
        (StatusCode::NOT_FOUND, json!({ "error": "Page not found" }))
    );
    let (_, v) = t.call("POST", "/api/abm/lp/landing", json!({ "link": { "target": { "pageId": pid, "versionId": "company" }, "name": "A", "id": "c1", "accountId": "acc_1" } })).await;
    let url = v["url"].as_str().expect("url");
    assert!(
        url.starts_with(&format!("https://app.example.com/lp/{pid}?a="))
            && url.contains("utm_source=linkedin"),
        "{url}"
    );
    // Default: the version for the campaign's industry.
    let (_, v) = t
        .call(
            "POST",
            "/api/abm/lp/landing",
            json!({ "default": { "name": "Freight push", "id": "c2", "industry": "logistics" } }),
        )
        .await;
    let url = v["url"].as_str().expect("url");
    assert!(url.contains(&format!("v={vid}")), "{url}");

    // A LinkedIn campaign gets this page; a live one can't change.
    for (cid, status) in [("li_1", "draft"), ("li_2", "active")] {
        sqlx::query("insert into abm_li_campaigns (id, company_id, name, status, kind) values ($1, $2, $3, $4, 'tier')")
            .bind(cid)
            .bind(&t.co)
            .bind(format!("Campaign {cid}"))
            .bind(status)
            .execute(&t.db)
            .await
            .expect("campaign");
    }
    let (st, v) = t.call("POST", "/api/abm/lp/landing", json!({ "campaign": { "kind": "linkedin", "id": "li_1" }, "target": { "pageId": pid, "versionId": "base" } })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        v["landing"],
        json!({ "kind": "page", "pageId": pid, "versionId": "base" })
    );
    let saved: String =
        sqlx::query_scalar("select landing_url from abm_li_campaigns where id = 'li_1'")
            .fetch_one(&t.db)
            .await
            .expect("url");
    assert_eq!(saved, v["url"].as_str().expect("u"));
    let (st, v) = t.call("POST", "/api/abm/lp/landing", json!({ "campaign": { "kind": "linkedin", "id": "li_2" }, "target": { "pageId": pid } })).await;
    assert_eq!(st, StatusCode::CONFLICT);
    assert_eq!(
        v,
        json!({ "error": "Running on LinkedIn · its link can't change. Make a new campaign to use this page", "code": "live_ad" })
    );
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/landing",
            json!({ "campaign": { "kind": "abm", "id": "nope" }, "target": null }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::NOT_FOUND,
            json!({ "error": "Campaign not found" })
        )
    );

    // The board: the campaign landing here, plus hand-added ads.
    let (st, v) = t
        .call("GET", &format!("/api/abm/lp/pages/{pid}/ads"), Value::Null)
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let ads = v["ads"].as_array().expect("ads");
    assert_eq!(ads.len(), 1, "{v}");
    assert_eq!(
        (
            ads[0]["id"].clone(),
            ads[0]["versionId"].clone(),
            ads[0]["live"].clone()
        ),
        (json!("linkedin:li_1"), json!("base"), json!(false))
    );
    assert_eq!(v["campaigns"].as_array().map(Vec::len), Some(1));
    assert_eq!(v["campaigns"][0]["id"], "linkedin:li_2");
    assert!(v["rates"].is_object() && v["page"]["id"] == json!(pid));

    let ch = |b: Value| {
        let t = &t;
        let pid = pid.clone();
        async move {
            t.call("POST", &format!("/api/abm/lp/pages/{pid}/ads"), b)
                .await
        }
    };
    assert_eq!(
        ch(json!({ "action": "add", "name": "  " })).await,
        (StatusCode::BAD_REQUEST, json!({ "error": "Name the ad" }))
    );
    assert_eq!(
        ch(json!({ "action": "add", "kind": "creative" })).await,
        (StatusCode::BAD_REQUEST, json!({ "error": "Pick the ad" }))
    );
    assert_eq!(
        ch(json!({ "action": "zap" })).await,
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Unknown change" })
        )
    );
    assert_eq!(
        ch(json!({ "action": "update", "id": "ad_none" })).await,
        (StatusCode::NOT_FOUND, json!({ "error": "Ad not found" }))
    );
    assert_eq!(
        ch(json!({ "action": "remove", "id": "linkedin:li_1" })).await,
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Change where it lands in the campaign" })
        )
    );
    assert_eq!(
        ch(json!({ "action": "update", "id": "linkedin:li_1", "versionId": "v_gone" })).await,
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "That version isn't on this page" })
        )
    );
    assert_eq!(
        ch(json!({ "action": "make", "id": "linkedin:li_2" })).await,
        (
            StatusCode::CONFLICT,
            json!({ "error": "Running on LinkedIn · its link can't change. Make a new campaign to use this page", "code": "live_ad" })
        )
    );
    // Move the campaign to the Logistics version.
    let (st, v) = ch(json!({ "action": "update", "id": "linkedin:li_1", "versionId": vid })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["ads"][0]["versionId"], json!(vid));

    // A hand-added link ad.
    let (st, v) = ch(json!({ "action": "add", "name": "Spring promo", "platform": "google", "clicks": "12", "impressions": -3, "image": "javascript:x", "versionId": "nope" })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let ad = v["ads"]
        .as_array()
        .expect("ads")
        .iter()
        .find(|a| a["kind"] == "link")
        .cloned()
        .expect("link ad");
    let aid = ad["id"].as_str().expect("id").to_owned();
    assert!(aid.starts_with("ad_"));
    assert_eq!(
        (
            ad["platform"].clone(),
            ad["versionId"].clone(),
            ad["clicks"].clone()
        ),
        (json!("google"), json!("base"), json!(12))
    );
    assert!(
        ad.get("impressions").is_none() && ad.get("image").is_none(),
        "{ad}"
    );
    assert_eq!(
        ad["content"],
        json!(aid.chars().skip(3).take(12).collect::<String>())
    );
    assert!(
        ad["link"]
            .as_str()
            .expect("link")
            .contains("utm_source=google"),
        "{ad}"
    );
    assert_eq!(ad["live"], false);
    // Update, make a version for it, remove.
    let (_, v) =
        ch(json!({ "action": "update", "id": aid, "name": "Spring sale", "clicks": "" })).await;
    let ad = v["ads"]
        .as_array()
        .expect("ads")
        .iter()
        .find(|a| a["id"] == json!(aid))
        .cloned()
        .expect("ad");
    assert_eq!(ad["name"], "Spring sale");
    assert!(ad.get("clicks").is_none());
    let (st, v) = ch(json!({ "action": "make", "id": aid })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let made = v["made"].as_str().expect("made").to_owned();
    let ad = v["ads"]
        .as_array()
        .expect("ads")
        .iter()
        .find(|a| a["id"] == json!(aid))
        .cloned()
        .expect("ad");
    assert_eq!(ad["versionId"], json!(made));
    let (_, v) = ch(json!({ "action": "remove", "id": aid })).await;
    assert!(
        v["ads"]
            .as_array()
            .expect("ads")
            .iter()
            .all(|a| a["id"] != json!(aid))
    );
    let stored: Value = sqlx::query_scalar("select doc->'ads' from abm_lp_pages where id = $1")
        .bind(&pid)
        .fetch_one(&t.db)
        .await
        .expect("ads");
    assert_eq!(stored, json!([]));

    // Send to CRM: nothing picked; nobody matched to HubSpot; HubSpot not connected.
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{pid}/crm"),
            json!({ "accountIds": "acc_1" }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Pick the companies first" })
        )
    );
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{pid}/crm"),
            json!({ "accountIds": ["acc_2", "acc_2"] }),
        )
        .await;
    assert_eq!(
        (st, v),
        (StatusCode::OK, json!({ "sent": 0, "skipped": 1 }))
    );
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{pid}/crm"),
            json!({ "accountIds": ["acc_1", "acc_2"] }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::CONFLICT,
            json!({ "error": "Connect HubSpot first (Connections), then send the links" })
        )
    );
}
