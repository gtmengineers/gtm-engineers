//! Proof library, ebooks (rev/stale, preview, PDF, published reader links), Make-version jobs on the stand-in
//! writer, and link pictures (upload, public read, bad type).

use super::{start, start_with, two_accounts};
use axum::http::StatusCode;
use gtm_areas::abm_lp::{BoxFut, FetchFn};
use serde_json::json;
use std::sync::Arc;

const STORY: &str = r#"<html><head><title>Harbor Freight cut contract review time | Fernway</title></head><body>
<h1>How Harbor Freight cut contract review time by 60%</h1>
<p>Harbor Freight runs a national logistics network and signs hundreds of carrier contracts every quarter with a small legal team.</p>
<p>With Fernway the team cut review time by 60% and closed carrier deals two weeks faster than the year before.</p>
<blockquote>Fernway gave our legal team their evenings back.</blockquote></body></html>"#;

#[tokio::test]
async fn proof_and_ebooks() {
    let fetch: FetchFn = Arc::new(|u: String| -> BoxFut<Option<String>> {
        Box::pin(async move { u.contains("harbor").then(|| STORY.to_owned()) })
    });
    let Some(t) = start_with("proof", move |lp| {
        lp.hooks = Arc::new(gtm_areas::abm_lp::Hooks {
            fetch: Some(fetch),
            ..Default::default()
        });
    })
    .await
    else {
        return;
    };

    // Proof CRUD; approving needs a source link.
    let (st, v) = t.call("POST", "/api/abm/proof", json!({ "kind": "stat", "title": "Faster review", "stats": [{ "value": "60%", "label": "faster review" }], "approved": true })).await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Add the source link to approve" })
        )
    );
    let (st, v) = t.call("POST", "/api/abm/proof", json!({ "kind": "stat", "title": "Faster review", "customer": "Harbor", "stats": [{ "value": "60%", "label": "faster review" }], "tags": { "industries": ["Logistics"] } })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let pid = v["item"]["id"].as_str().expect("id").to_owned();
    assert!(pid.starts_with("proof_"));
    assert_eq!(
        (v["item"]["approved"].clone(), v["item"]["from"].clone()),
        (json!(false), json!("manual"))
    );
    let (st, v) = t
        .call(
            "PATCH",
            &format!("/api/abm/proof/{pid}"),
            json!({ "approved": true }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Add the source link to approve" })
        )
    );
    let (st, v) = t
        .call(
            "PATCH",
            &format!("/api/abm/proof/{pid}"),
            json!({ "approved": true, "source": "https://fernway.com/harbor" }),
        )
        .await;
    assert_eq!(
        (st, v["item"]["approved"].clone()),
        (StatusCode::OK, json!(true)),
        "{v}"
    );
    let (st, v) = t
        .call("PATCH", "/api/abm/proof/proof_nope", json!({}))
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::NOT_FOUND,
            json!({ "error": "That proof isn't in the library" })
        )
    );

    // Import: a customer-story link (faked page), the same again is skipped, bad links, no site, unknown source.
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/proof",
            json!({ "import": "link", "url": "https://fernway.com/stories/harbor" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["items"].as_array().map(Vec::len), Some(1));
    assert_eq!(v["items"][0]["from"], "link");
    assert_eq!(v["items"][0]["approved"], false);
    assert_eq!(v["items"][0]["customer"], "Harbor Freight");
    assert_eq!(
        v["items"][0]["source"],
        "https://fernway.com/stories/harbor"
    );
    let (_, v) = t
        .call(
            "POST",
            "/api/abm/proof",
            json!({ "import": "link", "url": "https://fernway.com/stories/harbor" }),
        )
        .await;
    assert_eq!(v, json!({ "items": [], "skipped": 1 }));
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/proof",
            json!({ "import": "link", "url": "http://localhost/x" }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Paste the full link to a customer story" })
        )
    );
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/proof",
            json!({ "import": "link", "url": "https://other.com/x" }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            json!({ "error": "That link isn't a web page" })
        )
    );
    let (st, v) = t
        .call("POST", "/api/abm/proof", json!({ "import": "site" }))
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Add your website in Company › Brand first" })
        )
    );
    let (st, v) = t
        .call("POST", "/api/abm/proof", json!({ "import": "fax" }))
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Pick where to import from" })
        )
    );
    let (st, v) = t.call("GET", "/api/abm/proof", json!(null)).await;
    assert_eq!(
        (st, v["items"].as_array().map(Vec::len)),
        (StatusCode::OK, Some(2))
    );

    // Ebooks: create (shows up in the library as an asset), patch with rev, stale 409, editor model.
    let (st, v) = t.call("POST", "/api/abm/lp/ebooks", json!({ "title": "The contract playbook", "subtitle": "For ops teams", "blocks": [{ "kind": "cover", "title": "The contract playbook" }, { "kind": "chapter", "title": "Why reviews stall", "text": "Most reviews stall on redlines." }] })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let eid = v["ebook"]["id"].as_str().expect("eb").to_owned();
    let (_, v) = t.call("GET", "/api/abm/proof", json!(null)).await;
    assert!(
        v["items"]
            .as_array()
            .expect("items")
            .iter()
            .any(|p| p["kind"] == "asset" && p["assetId"] == json!(eid)),
        "{v}"
    );
    assert_eq!(v["ebooks"][0]["id"], json!(eid));
    let (st, v) = t
        .call("GET", &format!("/api/abm/lp/ebooks/{eid}"), json!(null))
        .await;
    assert_eq!((st, v["ebook"]["rev"].clone()), (StatusCode::OK, json!(1)));
    let (st, v) = t
        .call(
            "PATCH",
            &format!("/api/abm/lp/ebooks/{eid}"),
            json!({ "rev": 1, "title": "The contract review playbook" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (v["ebook"]["rev"].clone(), v["ebook"]["title"].clone()),
        (json!(2), json!("The contract review playbook"))
    );
    let (st, v) = t
        .call(
            "PATCH",
            &format!("/api/abm/lp/ebooks/{eid}"),
            json!({ "rev": 1, "title": "Old" }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::CONFLICT,
            json!({ "error": "Someone else changed this ebook", "code": "stale" })
        )
    );
    let (st, v) = t
        .call(
            "GET",
            &format!("/api/abm/lp/ebooks/{eid}?editor"),
            json!(null),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["ebook"]["id"], json!(eid));
    assert_eq!(
        (v["uses"].clone(), v["proof"].as_array().map(Vec::len)),
        (json!([]), Some(1))
    );

    // Preview HTML and PDF (signed in).
    let (st, h, b) = t
        .raw(
            "GET",
            &format!("/api/abm/lp/ebooks/{eid}/preview"),
            &[],
            vec![],
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        h["content-security-policy"],
        "script-src 'unsafe-inline'; frame-ancestors 'self'"
    );
    assert_eq!(h["cache-control"], "no-store");
    assert!(String::from_utf8_lossy(&b).contains("Why reviews stall"));
    let (st, h, b) = t
        .raw("GET", &format!("/api/abm/lp/ebooks/{eid}/pdf"), &[], vec![])
        .await;
    assert_eq!(st, StatusCode::OK);
    assert!(b.starts_with(b"%PDF"));
    assert_eq!(
        h["content-disposition"],
        "inline; filename=\"The contract review playbook.pdf\""
    );
    let (st, _, b) = t
        .raw("GET", "/api/abm/lp/ebooks/eb_nope/preview", &[], vec![])
        .await;
    assert_eq!((st, b), (StatusCode::NOT_FOUND, b"Not found".to_vec()));

    // The public reader: publish the editions, then a good and a bad signed link.
    let lp = &t.api.lp;
    let brand = gtm_areas::abm_lp::serve::brand_of(lp, &t.co).await;
    let lib = gtm_areas::abm_lp::proof::usable_proof(lp, &t.co)
        .await
        .expect("lib");
    let links = gtm_areas::abm_lp::proof::publish_ebooks(
        lp,
        &t.co,
        std::slice::from_ref(&eid),
        &brand,
        &lib,
    )
    .await
    .expect("publish");
    let read = links[&eid]["eds"]["base"]["read"]
        .as_str()
        .expect("read")
        .to_owned();
    assert!(read.starts_with("/a/a"), "{read}");
    let (st, h, b) = t.raw("GET", &read, &[], vec![]).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        (
            h["x-robots-tag"].to_str().ok(),
            h["cache-control"].to_str().ok()
        ),
        (Some("noindex"), Some("private, max-age=300"))
    );
    assert!(String::from_utf8_lossy(&b).contains("Why reviews stall"));
    let pdf = links[&eid]["eds"]["base"]["pdf"]
        .as_str()
        .expect("pdf")
        .to_owned();
    let (st, h, b) = t.raw("GET", &pdf, &[], vec![]).await;
    assert_eq!(st, StatusCode::OK);
    assert!(b.starts_with(b"%PDF"));
    assert_eq!(
        h["content-disposition"],
        "attachment; filename=\"The contract review playbook.pdf\""
    );
    let bad = format!("{}xx", &read[..read.len() - 2]);
    let (st, _, b) = t.raw("GET", &bad, &[], vec![]).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert!(String::from_utf8_lossy(&b).contains("This link isn’t valid."));
    let (st, _, _) = t.raw("GET", &read.replace("?t=", "?x="), &[], vec![]).await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // Delete: the ebook, its asset item and its reader go.
    let (st, v) = t
        .call("DELETE", &format!("/api/abm/lp/ebooks/{eid}"), json!(null))
        .await;
    assert_eq!((st, v), (StatusCode::OK, json!({ "ok": true })));
    let (st, _) = t
        .call("GET", &format!("/api/abm/lp/ebooks/{eid}"), json!(null))
        .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    // (Node keeps a reader in memory for up to LP_SNAPSHOT_TTL_MS after a delete; so does this.)
    let snaps: i64 = sqlx::query_scalar("select count(*) from abm_lp_ebook_snaps")
        .fetch_one(&t.db)
        .await
        .expect("snaps");
    assert_eq!(snaps, 0);
    let (st, v) = t
        .call("DELETE", &format!("/api/abm/proof/{pid}"), json!(null))
        .await;
    assert_eq!((st, v), (StatusCode::OK, json!({ "ok": true })));
    let (_, v) = t.call("GET", "/api/abm/proof", json!(null)).await;
    assert_eq!(v["items"].as_array().map(Vec::len), Some(1));
}

/// A page with a Logistics version, ready for a make job.
async fn page_with_version(t: &super::T) -> (String, String) {
    t.seed_accounts(two_accounts()).await;
    let key = gtm_lp_render::lp::template_keys()[0];
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/pages",
            json!({ "from": "template", "template": key }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let id = v["page"]["id"].as_str().expect("id").to_owned();
    let (st, v) = t
        .call("POST", &format!("/api/abm/lp/pages/{id}/audience"), json!({ "name": "Logistics", "audience": { "match": "any", "rules": [{ "field": "industry", "op": "is", "value": "Logistics" }] } }))
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    (id, v["version"]["id"].as_str().expect("vid").to_owned())
}

#[tokio::test]
async fn make_jobs() {
    let Some(t) = start("make").await else { return };
    let (id, vid) = page_with_version(&t).await;
    let base = format!("/api/abm/lp/pages/{id}/audience/{vid}");

    let (st, v) = t.call("POST", &format!("{base}/make"), json!({})).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let job = v["job"].clone();
    let jid = job["id"].as_str().expect("job").to_owned();
    assert!(jid.starts_with("job_"));
    assert_eq!(
        (
            job["status"].clone(),
            job["kind"].clone(),
            job["steps"].as_array().map(Vec::len)
        ),
        (json!("running"), json!("make"), Some(6))
    );
    // Held GET: returns once the rev moves; then poll to done.
    let mut rev = job["rev"].as_str().expect("rev").to_owned();
    let mut done = json!(null);
    for _ in 0..20 {
        let (st, v) = t
            .call(
                "GET",
                &format!("/api/abm/lp/jobs/{jid}?after={rev}"),
                json!(null),
            )
            .await;
        assert_eq!(st, StatusCode::OK, "{v}");
        if v["job"]["status"] != "running" {
            done = v["job"].clone();
            break;
        }
        rev = v["job"]["rev"].as_str().expect("rev").to_owned();
    }
    assert_eq!(done["status"], "done", "{done}");
    assert!(
        done["result"]["changed"]
            .as_array()
            .is_some_and(|a| !a.is_empty()),
        "{done}"
    );
    assert!(
        done["message"].as_str().expect("m").starts_with("Done: "),
        "{done}"
    );
    assert_eq!(done["canUndo"], true);
    assert!(
        done["steps"]
            .as_array()
            .expect("s")
            .iter()
            .all(|s| s["state"] == "done"),
        "{done}"
    );
    // The version is now a draft with overrides.
    let (_, v) = t
        .call("GET", &format!("/api/abm/lp/pages/{id}"), json!(null))
        .await;
    let ver = v["page"]["versions"]
        .as_array()
        .expect("vs")
        .iter()
        .find(|x| x["id"] == json!(vid))
        .cloned()
        .expect("v");
    assert!(
        ver["overrides"].as_object().is_some_and(|o| !o.is_empty()),
        "{ver}"
    );
    let (_, v) = t.call("GET", &format!("{base}/make"), json!(null)).await;
    assert_eq!(v["jobs"].as_array().map(Vec::len), Some(1));

    // A chat change: too short, then a real one.
    let (st, v) = t
        .call(
            "POST",
            &format!("{base}/change"),
            json!({ "instruction": "x" }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Say what to change" })
        )
    );
    let (st, v) = t
        .call(
            "POST",
            &format!("{base}/change"),
            json!({ "instruction": "Make the hero about freight brokers" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let cid = v["job"]["id"].as_str().expect("c").to_owned();
    let mut cj = v["job"].clone();
    for _ in 0..20 {
        if cj["status"] != "running" {
            break;
        }
        let (_, v) = t
            .call(
                "GET",
                &format!(
                    "/api/abm/lp/jobs/{cid}?after={}",
                    cj["rev"].as_str().expect("r")
                ),
                json!(null),
            )
            .await;
        cj = v["job"].clone();
    }
    assert_eq!(cj["status"], "done", "{cj}");
    // The make is no longer the latest: undo refused; undo the change instead.
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/jobs/{jid}"),
            json!({ "undo": true }),
        )
        .await;
    if cj["result"]["changed"]
        .as_array()
        .is_some_and(|a| !a.is_empty())
    {
        assert_eq!(
            (st, v),
            (
                StatusCode::CONFLICT,
                json!({ "error": "Undo the newer change first" })
            )
        );
        let (st, v) = t
            .call(
                "POST",
                &format!("/api/abm/lp/jobs/{cid}"),
                json!({ "undo": true }),
            )
            .await;
        assert_eq!(st, StatusCode::OK, "{v}");
        assert_eq!(v["job"]["message"], "Undone · back to how it was");
    }
    let (st, v) = t
        .call("POST", &format!("/api/abm/lp/jobs/{jid}"), json!({}))
        .await;
    assert_eq!((st, v["job"]["id"].clone()), (StatusCode::OK, json!(jid)));
    let (st, v) = t
        .call("GET", "/api/abm/lp/jobs/job_nope", json!(null))
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::NOT_FOUND,
            json!({ "error": "That job isn't here" })
        )
    );
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{id}/audience/v_nope/make"),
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
}

#[tokio::test]
async fn make_needs_a_writer() {
    let Some(t) = start_with("make-ai", |lp| {
        let mut env = (*lp.env).clone();
        env.writer_mock = false;
        lp.env = Arc::new(env);
    })
    .await
    else {
        return;
    };
    let (id, vid) = page_with_version(&t).await;
    let (st, v) = t
        .call(
            "POST",
            &format!("/api/abm/lp/pages/{id}/audience/{vid}/make"),
            json!({}),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::CONFLICT,
            json!({ "error": "Writing is off: connect your AI in Settings › Your AI to make versions", "code": "connect_ai" })
        )
    );
}

/// A 1×1 PNG.
fn png() -> Vec<u8> {
    const B64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    base64::Engine::decode(&base64::engine::general_purpose::STANDARD, B64).expect("png")
}
fn form(name: &str, file: Option<&str>, bytes: &[u8]) -> Vec<u8> {
    let mut b = format!("--XB\r\nContent-Disposition: form-data; name=\"{name}\"").into_bytes();
    if let Some(f) = file {
        b.extend(
            format!("; filename=\"{f}\"\r\nContent-Type: application/octet-stream").as_bytes(),
        );
    }
    b.extend(b"\r\n\r\n");
    b.extend(bytes);
    b.extend(b"\r\n--XB--\r\n");
    b
}

#[tokio::test]
async fn share_pictures() {
    let Some(t) = start("share").await else {
        return;
    };
    let key = gtm_lp_render::lp::template_keys()[0];
    let (_, v) = t
        .call(
            "POST",
            "/api/abm/lp/pages",
            json!({ "from": "template", "template": key }),
        )
        .await;
    let id = v["page"]["id"].as_str().expect("id").to_owned();
    let ct = [("content-type", "multipart/form-data; boundary=XB")];

    // The preview picture (drawn, PNG).
    let (st, h, b) = t
        .raw("GET", &format!("/api/abm/lp/pages/{id}/share"), &[], vec![])
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        (
            h["content-type"].to_str().ok(),
            h["cache-control"].to_str().ok()
        ),
        (Some("image/png"), Some("private, max-age=60"))
    );
    assert!(b.starts_with(b"\x89PNG"));
    let (st, v) = t
        .call("GET", "/api/abm/lp/pages/lp_nope/share", json!(null))
        .await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{v}");

    // Upload: from elsewhere, no file, a bad type, a good PNG.
    let (st, _, b) = t
        .raw(
            "POST",
            &format!("/api/abm/lp/pages/{id}/share"),
            &[ct[0], ("origin", "https://evil.example")],
            form("file", Some("a.png"), &png()),
        )
        .await;
    assert_eq!(
        (st, String::from_utf8_lossy(&b).to_string()),
        (
            StatusCode::FORBIDDEN,
            r#"{"error":"Not allowed from here"}"#.into()
        )
    );
    let (st, _, b) = t
        .raw(
            "POST",
            &format!("/api/abm/lp/pages/{id}/share"),
            &ct,
            form("other", None, b"x"),
        )
        .await;
    assert_eq!(
        (st, String::from_utf8_lossy(&b).to_string()),
        (
            StatusCode::BAD_REQUEST,
            r#"{"error":"Pick a picture"}"#.into()
        )
    );
    let (st, _, b) = t
        .raw(
            "POST",
            &format!("/api/abm/lp/pages/{id}/share"),
            &ct,
            form("file", Some("a.txt"), b"hello there"),
        )
        .await;
    assert_eq!(
        (st, String::from_utf8_lossy(&b).to_string()),
        (
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            r#"{"error":"Use a PNG, JPG or WebP"}"#.into()
        )
    );
    let (st, _, b) = t
        .raw(
            "POST",
            &format!("/api/abm/lp/pages/{id}/share"),
            &ct,
            form("file", Some("a.png"), &png()),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    let v: serde_json::Value = serde_json::from_slice(&b).expect("json");
    let key = v["key"].as_str().expect("key").to_owned();
    assert!(
        key.starts_with(&format!(
            "lp-share/{}/up-",
            t.co.replace(
                |c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_',
                ""
            )
        )) && key.ends_with(".png"),
        "{key}"
    );

    // Public read: the upload, a missing one, a bad name.
    let path = format!("/api/lp/share/{}", key.trim_start_matches("lp-share/"));
    let (st, h, b) = t.raw("GET", &path, &[], vec![]).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(b, png());
    assert_eq!(h["cache-control"], "public, max-age=31536000, immutable");
    assert_eq!(h["access-control-allow-origin"], "*");
    let (st, h, _) = t
        .raw(
            "GET",
            "/api/lp/share/abc/up-0000000000000000.png",
            &[],
            vec![],
        )
        .await;
    assert_eq!(
        (st, h["cache-control"].to_str().ok()),
        (StatusCode::NOT_FOUND, Some("public, max-age=60"))
    );
    let (st, _, b) = t
        .raw("GET", "/api/lp/share/abc/evil.png", &[], vec![])
        .await;
    assert_eq!((st, b), (StatusCode::NOT_FOUND, b"Not found".to_vec()));

    // On publish: the uploaded picture wins; without one the auto picture is drawn and stored once.
    let lp = &t.api.lp;
    let brand = json!({ "name": "Fernway" });
    let (_, pv) = t
        .call("GET", &format!("/api/abm/lp/pages/{id}"), json!(null))
        .await;
    let mut page = pv["page"].clone();
    page["seo"] = json!({ "image": key, "title": "Contracts, faster" });
    let s = gtm_areas::abm_lp::share::share_image(lp, &t.co, &page, &brand, "fernway.com")
        .await
        .expect("share");
    assert_eq!(
        s,
        json!({ "url": format!("http://localhost:3300{path}"), "width": 1200, "height": 630, "alt": "Contracts, faster" })
    );
    let s = gtm_areas::abm_lp::share::share_image(lp, &t.co, &pv["page"], &brand, "fernway.com")
        .await
        .expect("share");
    let auto = s["url"]
        .as_str()
        .expect("url")
        .replace("http://localhost:3300", "");
    assert!(auto.contains("/a-") && auto.ends_with(".png"), "{s}");
    let (st, _, b) = t.raw("GET", &auto, &[], vec![]).await;
    assert_eq!(st, StatusCode::OK);
    assert!(b.starts_with(b"\x89PNG"));
}
