//! ABM plays, programs, assets, visitor-ID products, tables and signal plays (api/abm_plays.rs) on a real database.
//! The company's AI is a fake; Snitcher and G2 are wiremock fakes on 127.0.0.1; the data gateway and LinkedIn are off.
use axum::body::Body;
use axum::http::{Request, StatusCode};
use gtm_areas::pr::{BoxFut, Writer};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

struct FakeWriter {
    out: Mutex<Result<String, gtm_ai::Error>>,
}
impl Writer for FakeWriter {
    fn write<'a>(
        &'a self,
        _user: &'a str,
        _company: &'a str,
        _prompt: &'a str,
        _system: &'a str,
        _timeout_ms: u64,
    ) -> BoxFut<'a, Result<String, gtm_ai::Error>> {
        let r = self.out.lock().expect("lock").clone();
        Box::pin(async move { r })
    }
}

#[tokio::test]
async fn abm_plays_routes() {
    if std::env::var("TREG_TOKEN").is_ok_and(|t| !t.is_empty()) {
        eprintln!("skipped: TREG_TOKEN is set and this test must never make a paid call");
        return;
    }
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    sqlx::query("insert into workspaces (name) values ('Fernway')")
        .execute(&db)
        .await
        .expect("workspace");
    let ws: String = sqlx::query_scalar("select id::text from workspaces limit 1")
        .fetch_one(&db)
        .await
        .expect("ws");
    let fake = MockServer::start().await;
    let writer = Arc::new(FakeWriter {
        out: Mutex::new(Ok("Subject: Pricing for Acme\n\nHi Dana,\n\nSaw your team looking at contracts. Helix cut review time in half.\n\nWorth a chat?".into())),
    });
    let mut api = crate::api::Api::from_env(db.clone());
    api.abm.writer = writer.clone();
    api.abm.providers = None;
    api.abm.li = None;
    api.abm.snitcher = format!("{}/snitcher", fake.uri());
    api.abm.g2 = format!("{}/g2", fake.uri());
    api.abm.leadfeeder = format!("{}/leadfeeder", fake.uri());
    api.abm.composio = format!("{}/composio", fake.uri());
    api.abm.app_url = "http://app.test".into();
    let ctx = api.abm.clone();
    let app = crate::api::routes(api, true);
    let call = |method: &str, uri: &str, body: Value| {
        let app = app.clone();
        let req = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .body(if body.is_null() {
                Body::empty()
            } else if let Some(raw) = body.as_str() {
                Body::from(raw.to_owned())
            } else {
                Body::from(body.to_string())
            })
            .expect("request");
        async move {
            let res = app.oneshot(req).await.expect("response");
            let status = res.status();
            let bytes = axum::body::to_bytes(res.into_body(), 1 << 24)
                .await
                .expect("body");
            (
                status,
                serde_json::from_slice::<Value>(&bytes).unwrap_or_default(),
            )
        }
    };
    let exec = |sql: &'static str| {
        let (db, ws) = (db.clone(), ws.clone());
        async move {
            sqlx::query(sql).bind(ws).execute(&db).await.expect(sql);
        }
    };
    // The Brain: one real customer result (a case study on logistics) and a competitor.
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'search', $2)")
        .bind(&ws)
        .bind(json!({ "context": { "company": "Fernway", "site": "fernway.com", "offerings": ["Contract review"], "productFacts": ["Reviews contracts in 2 minutes"] },
            "proof": [{ "id": "pf1", "fact": "Helix cut review time in half", "type": "case study", "topics": ["Logistics"] }, { "id": "pf2", "fact": "Great tool", "type": "quote" }],
            "competitors": [{ "domain": "ironclad.com" }] }))
        .execute(&db)
        .await
        .expect("brain");
    exec("insert into abm_accounts (id, company_id, domain, name, tier, owner_email) values ('ac_acme', $1, 'acme.com', 'Acme', 1, 'owner@fernway.com')").await;
    exec("insert into abm_accounts (id, company_id, domain, name, tier) values ('ac_glob', $1, 'globex.com', 'Globex', 2)").await;
    exec("insert into abm_people (id, company_id, account_id, name, title, email, role) values ('pp_dana', $1, 'ac_acme', 'Dana Lee', 'VP Legal', 'dana@acme.com', 'Champion')").await;
    exec("insert into abm_people (id, company_id, account_id, name, title, email, role) values ('pp_sam', $1, 'ac_acme', 'Sam Roe', 'CFO', 'sam@acme.com', 'Economic buyer')").await;

    // ---- plays: a pricing visit on a tier 1 account → an alert and a draft; the AI writes it; send needs a mailbox.
    gtm_areas::abm::signals::add_signal(
        &db,
        &ws,
        gtm_areas::abm::signals::NewSignal {
            account: Some("ac_acme"),
            domain: Some("acme.com"),
            person: None,
            kind: "visit_high",
            at: None,
            source: "tag",
            detail: json!({ "path": "/pricing" }),
            dedupe_key: "v1".into(),
        },
        true,
    )
    .await
    .expect("signal");
    gtm_areas::abm::plays::evaluate(&ctx, &ws)
        .await
        .expect("evaluate");
    let (st, v) = call("GET", "/api/abm/plays", Value::Null).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let draft = v["actions"]
        .as_array()
        .expect("actions")
        .iter()
        .find(|a| a["kind"] == "email")
        .cloned()
        .expect("a draft");
    assert_eq!(draft["status"], "writing");
    assert!(
        v["actions"]
            .as_array()
            .expect("actions")
            .iter()
            .any(|a| a["kind"] == "alert"),
        "{v}"
    );
    let aid = draft["id"].as_str().expect("id").to_owned();
    gtm_areas::abm::plays::run_draft(&ctx, &aid)
        .await
        .expect("draft");
    let (_, v) = call("GET", "/api/abm/plays", Value::Null).await;
    let d = v["actions"]
        .as_array()
        .expect("actions")
        .iter()
        .find(|a| a["id"] == aid.as_str())
        .cloned()
        .expect("draft");
    assert_eq!(d["status"], "review", "{d}");
    assert_eq!(d["subject"], "Pricing for Acme");
    let (st, v) = call(
        "POST",
        &format!("/api/abm/actions/{aid}"),
        json!({ "do": "send", "to": "not an email" }),
    )
    .await;
    assert_eq!(
        (st, v["error"].as_str()),
        (
            StatusCode::BAD_REQUEST,
            Some("That email doesn't look right")
        )
    );
    let (st, v) = call(
        "POST",
        &format!("/api/abm/actions/{aid}"),
        json!({ "do": "send" }),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT, "{v}");
    assert_eq!(
        v["error"],
        "Connect owner@fernway.com's Outlook or Gmail first"
    );
    assert_eq!(v["code"], "no_mailbox");
    let (st, v) = call(
        "POST",
        &format!("/api/abm/actions/{aid}"),
        json!({ "do": "nope" }),
    )
    .await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Bad request"))
    );
    let (st, _) = call(
        "POST",
        &format!("/api/abm/actions/{aid}"),
        json!({ "do": "replied" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, v) = call(
        "POST",
        &format!("/api/abm/actions/{aid}"),
        json!({ "do": "send" }),
    )
    .await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::CONFLICT, Some("Stopped · they replied"))
    );
    let (st, v) = call("POST", "/api/abm/actions/ax_none", json!({ "do": "skip" })).await;
    assert_eq!(st, StatusCode::CONFLICT, "{v}");
    assert_eq!(v["error"], "Nothing to skip");
    let (st, v) = call("POST", "/api/abm/actions/ax_none", json!({ "do": "retry" })).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::CONFLICT, Some("Nothing to retry"))
    );
    let (st, _) = call("POST", "/api/abm/actions/x", Value::String("{".into())).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    // Dana replied: she's out of reach; reset her for the program below.
    exec("update abm_people set replied_at = null where company_id = $1").await;

    // ---- programs
    let (st, v) = call("POST", "/api/abm/programs", json!({})).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Pick an account"))
    );
    let (st, v) = call(
        "POST",
        "/api/abm/programs",
        json!({ "accountId": "ac_glob", "template": "tier1" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let pg_id = v["programs"][0]["id"].as_str().expect("program").to_owned();
    let prog = &v["programs"][0];
    assert_eq!(prog["state"], "draft");
    assert!(
        prog["touches"].as_array().is_some_and(|t| !t.is_empty()),
        "{prog}"
    );
    assert!(prog["check"].is_object() && prog["exitProposal"].is_object());
    let (st, v) = call("GET", "/api/abm/programs?account=ac_glob", Value::Null).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["programs"][0]["id"], pg_id.as_str());
    assert!(
        v["programs"][0]["counts"]["planned"].as_i64().unwrap_or(0) > 0,
        "{v}"
    );
    let touch = prog["touches"][0]["id"].as_str().expect("touch").to_owned();
    let tp = format!("/api/abm/programs/{pg_id}/touches/{touch}");
    let (st, v) = call("PATCH", &tp, json!({ "due": "not a date" })).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Pick a date"))
    );
    let (st, v) = call("PATCH", &tp, json!({ "channel": "fax" })).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Pick a channel"))
    );
    let (st, v) = call("PATCH", &tp, json!({ "personId": "pp_nobody" })).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::NOT_FOUND, Some("Person not found"))
    );
    let (st, v) = call(
        "PATCH",
        &tp,
        json!({ "title": "  Call the CFO  ", "owner": "Rep@Fernway.com" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let t0 = v["touches"]
        .as_array()
        .expect("t")
        .iter()
        .find(|t| t["id"] == touch.as_str())
        .cloned()
        .expect("t");
    assert_eq!(
        (
            t0["title"].as_str(),
            t0["owner"].as_str(),
            t0["edited"].as_bool()
        ),
        (Some("Call the CFO"), Some("rep@fernway.com"), Some(true))
    );
    let (st, v) = call("PATCH", &tp, json!({ "skip": true })).await;
    assert_eq!(st, StatusCode::OK);
    let t0 = v["touches"]
        .as_array()
        .expect("t")
        .iter()
        .find(|t| t["id"] == touch.as_str())
        .cloned()
        .expect("t");
    assert_eq!(
        (t0["status"].as_str(), t0["note"].as_str()),
        (Some("skipped"), Some("Skipped by you"))
    );
    let (st, v) = call("PATCH", &tp, json!({ "skip": true })).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::CONFLICT, Some("This touch already ran"))
    );
    let (st, v) = call(
        "POST",
        &format!("/api/abm/programs/{pg_id}/touches"),
        json!({ "channel": "call", "title": "Intro call" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert!(
        v["touches"]
            .as_array()
            .expect("t")
            .iter()
            .any(|t| t["title"] == "Intro call" && t["brief"] == "Added by you")
    );
    let pp = format!("/api/abm/programs/{pg_id}");
    let (st, v) = call("POST", &pp, json!({ "do": "pause" })).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::CONFLICT, Some("Nothing to change"))
    );
    let (st, v) = call("POST", &pp, json!({ "do": "approve" })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["state"], "approved");
    // Due touches ran: no one at Globex yet, so the person touches are blocked with what to do.
    let ts = v["touches"].as_array().expect("t");
    let call_t = ts
        .iter()
        .find(|t| t["title"] == "Intro call")
        .expect("call");
    assert_eq!(
        (call_t["status"].as_str(), call_t["note"].as_str()),
        (
            Some("blocked"),
            Some("No one in the  role yet · find a person")
        )
    );
    assert!(
        ts.iter()
            .any(|t| t["note"] == "No one in the champion role yet · find a person"),
        "{v}"
    );
    let keys: Vec<&str> = ts[0]
        .as_object()
        .expect("o")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        keys,
        [
            "id",
            "week",
            "day",
            "channel",
            "role",
            "personId",
            "personName",
            "owner",
            "title",
            "brief",
            "due",
            "status",
            "actionId",
            "note",
            "edited"
        ]
    );
    let (st, v) = call("POST", &pp, json!({ "do": "approve" })).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::CONFLICT, Some("This plan is already approved"))
    );
    let (st, v) = call("POST", &pp, json!({ "do": "pause" })).await;
    assert_eq!((st, v["state"].as_str()), (StatusCode::OK, Some("paused")));
    let (st, v) = call("POST", &pp, json!({ "do": "resume" })).await;
    assert_eq!(
        (st, v["state"].as_str()),
        (StatusCode::OK, Some("approved"))
    );
    let (st, v) = call("POST", &pp, json!({ "do": "check-done" })).await;
    assert_eq!((st, v["checkDone"].as_bool()), (StatusCode::OK, Some(true)));
    let (st, v) = call("POST", &pp, json!({ "do": "end", "outcome": "maybe" })).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Pick how it ends"))
    );
    let (st, v) = call("POST", &pp, json!({ "do": "end", "outcome": "tier2" })).await;
    assert_eq!((st, v["outcome"].as_str()), (StatusCode::OK, Some("tier2")));
    let (st, v) = call("POST", &pp, json!({ "do": "end", "outcome": "stop" })).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::CONFLICT, Some("Already ended"))
    );
    let (st, v) = call("POST", &format!("{pp}/touches"), json!({})).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::CONFLICT, Some("This program has ended"))
    );
    let (st, v) = call("POST", &pp, json!({ "do": "x" })).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Bad request"))
    );
    let (st, v) = call("GET", "/api/abm/programs/pg_none", Value::Null).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::NOT_FOUND, Some("Not found"))
    );
    // A program on Acme: Dana and Sam have emails, so the first email touch becomes a draft for Review.
    let (st, v) = call(
        "POST",
        "/api/abm/programs",
        json!({ "accountIds": ["ac_acme"] }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let p2 = v["programs"][0]["id"].as_str().expect("p2").to_owned();
    let (st, v) = call(
        "POST",
        &format!("/api/abm/programs/{p2}"),
        json!({ "do": "approve" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let ts = v["touches"].as_array().expect("t");
    let first = ts
        .iter()
        .find(|t| t["title"] == "Email Dana")
        .expect("email touch");
    assert_eq!(
        (first["status"].as_str(), first["note"].as_str()),
        (Some("planned"), Some("Waits for the earlier draft to them"))
    );
    // The earlier draft to Dana is skipped in Review; the next tick drafts the program's email.
    let (st, _) = call(
        "POST",
        &format!("/api/abm/actions/{aid}"),
        json!({ "do": "skip" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        gtm_areas::abm::programs::tick_all(&ctx)
            .await
            .expect("tick"),
        1
    );
    let (_, v) = call("GET", &format!("/api/abm/programs/{p2}"), Value::Null).await;
    let ts = v["touches"].as_array().expect("t");
    let first = ts
        .iter()
        .find(|t| t["title"] == "Email Dana")
        .expect("email touch");
    assert_eq!(first["status"], "drafted", "{v}");
    let ax = first["actionId"].as_str().expect("action");
    let body: String = sqlx::query_scalar("select body from abm_actions where id = $1")
        .bind(ax)
        .fetch_one(&db)
        .await
        .expect("action");
    assert!(
        body.starts_with("angle:{\"angle\":\"")
            && body.ends_with("(email, part of a 1:1 program)\"}"),
        "{body}"
    );
    let page = ts.iter().find(|t| t["channel"] == "page").expect("page");
    assert_eq!(
        (page["status"].as_str(), page["note"].as_str()),
        (
            Some("done"),
            Some("Drafting “Acme” by the AI · approve it in Pages")
        )
    );

    // ---- assets
    let (st, v) = call("GET", "/api/abm/assets", Value::Null).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Pick an account"))
    );
    let (st, v) = call(
        "POST",
        "/api/abm/assets",
        json!({ "accountId": "ac_acme", "kind": "deck" }),
    )
    .await;
    assert_eq!(
        (st, v["error"].as_str()),
        (
            StatusCode::BAD_REQUEST,
            Some("Pick a one-pager or a business case")
        )
    );
    let (st, v) = call(
        "POST",
        "/api/abm/assets",
        json!({ "accountId": "ac_none", "kind": "onepager" }),
    )
    .await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::NOT_FOUND, Some("That account isn't in ABM"))
    );
    *writer.out.lock().expect("lock") = Ok(json!({ "title": "Acme and Fernway", "sections": [
        { "heading": "Why Acme, why now", "text": "Your <b>legal</b> team    is growing.", "bullets": [] },
        { "heading": "What changes", "text": "", "bullets": ["Faster reviews", "Fewer misses"] }] }).to_string());
    let (st, v) = call(
        "POST",
        "/api/abm/assets",
        json!({ "accountId": "ac_acme", "kind": "onepager" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (v["drafting"].as_str(), v["proofId"].as_str()),
        (Some("writing"), Some("pf1"))
    );
    let asset = v["id"].as_str().expect("asset").to_owned();
    let mut got = Value::Null;
    for _ in 0..100 {
        let (_, v) = call("GET", "/api/abm/assets?account=ac_acme", Value::Null).await;
        got = v["assets"][0].clone();
        if got["drafting"].is_null() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(got["drafting"].is_null(), "{got}");
    assert_eq!(got["title"], "Acme and Fernway");
    let blocks = got["blocks"].as_array().expect("blocks");
    assert_eq!(blocks[2]["text"], "Your legal team is growing.");
    assert_eq!(blocks.last().expect("b")["source"], "Brain");
    assert_eq!(
        blocks.last().expect("b")["text"],
        "Helix cut review time in half"
    );
    let (st, again) = call(
        "POST",
        "/api/abm/assets",
        json!({ "accountId": "ac_acme", "kind": "onepager" }),
    )
    .await;
    assert_eq!(
        (st, again["id"].as_str()),
        (StatusCode::OK, Some(asset.as_str()))
    );
    let ap = format!("/api/abm/assets/{asset}");
    let h1 = blocks[0]["id"].as_str().expect("h1").to_owned();
    let (st, v) = call("POST", &ap, json!({ "action": "edit", "blocks": [{ "id": h1, "text": "Beat Ironclad with 99 tools" }] })).await;
    assert_eq!(
        (st, v["title"].as_str()),
        (StatusCode::OK, Some("Beat Ironclad with 99 tools"))
    );
    let flags: Vec<String> = v["flags"]
        .as_array()
        .expect("f")
        .iter()
        .map(|f| f["text"].as_str().unwrap_or("").to_owned())
        .collect();
    assert!(
        flags.contains(&"Names ironclad.com · needs your yes".to_owned()),
        "{flags:?}"
    );
    assert!(
        flags.contains(&"99 isn't in your Brain · check it".to_owned()),
        "{flags:?}"
    );
    let (st, v) = call("POST", &ap, json!({ "action": "approve" })).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (
            StatusCode::BAD_REQUEST,
            Some("Names ironclad.com · needs your yes")
        )
    );
    let (st, _) = call(
        "POST",
        &ap,
        json!({ "action": "edit", "competitorOk": true }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (st, v) = call("POST", &ap, json!({ "action": "approve" })).await;
    assert_eq!(
        (st, v["status"].as_str(), v["approvedBy"].is_string()),
        (StatusCode::OK, Some("approved"), true),
        "{v}"
    );
    *writer.out.lock().expect("lock") = Err(gtm_ai::Error {
        message: "signed out".into(),
        not_connected: true,
    });
    let (st, v) = call("POST", &ap, json!({ "action": "redraft" })).await;
    assert_eq!(
        (
            st,
            v["drafting"].as_str(),
            v["flags"].as_array().map(Vec::len)
        ),
        (StatusCode::OK, Some("writing"), Some(0))
    );
    for _ in 0..100 {
        let (_, v) = call("GET", "/api/abm/assets?account=ac_acme", Value::Null).await;
        got = v["assets"][0].clone();
        if got["drafting"] != "writing" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(got["drafting"], "waiting_ai");
    assert_eq!(
        got["draftError"],
        "Waiting for your Claude or ChatGPT · reconnect it to carry on"
    );
    let (st, v) = call("POST", &ap, json!({ "action": "approve" })).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::CONFLICT, Some("Wait for the draft first"))
    );
    let (st, v) = call("POST", &ap, json!({ "action": "x" })).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Bad request"))
    );
    let (st, v) = call("DELETE", &ap, Value::Null).await;
    assert_eq!((st, v["ok"].as_bool()), (StatusCode::OK, Some(true)));

    // ---- visitor-ID products
    let (st, v) = call("GET", "/api/abm/providers", Value::Null).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["providers"].as_array().map(Vec::len), Some(6));
    assert_eq!(v["providers"][5]["verified"], true, "the owner is staff");
    assert!(v["notInList"].is_array());
    let (st, v) = call("POST", "/api/abm/providers", json!({ "provider": "nope" })).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Pick a product"))
    );
    let (st, v) = call(
        "POST",
        "/api/abm/providers",
        json!({ "provider": "snitcher" }),
    )
    .await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::UNPROCESSABLE_ENTITY, Some("Add the API token"))
    );
    // Snitcher: the token's first workspace, then its organisations and sessions.
    Mock::given(method("GET"))
        .and(path("/snitcher/workspaces"))
        .and(header("authorization", "Bearer bad"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&fake)
        .await;
    let (st, v) = call(
        "POST",
        "/api/abm/providers",
        json!({ "provider": "snitcher", "apiKey": "bad" }),
    )
    .await;
    assert_eq!(
        (st, v["error"].as_str()),
        (
            StatusCode::BAD_REQUEST,
            Some("Snitcher refused the key · check it and connect again")
        )
    );
    Mock::given(method("GET"))
        .and(path("/snitcher/workspaces"))
        .and(header("authorization", "Bearer good"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({ "data": [{ "uuid": "ws-1" }] })),
        )
        .mount(&fake)
        .await;
    Mock::given(method("GET"))
        .and(path("/snitcher/workspaces/ws-1/organisations"))
        .and(header("authorization", "Bearer good"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({ "data": [{ "uuid": "o1", "name": "Acme", "domain": "acme.com" }] }),
        ))
        .mount(&fake)
        .await;
    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    Mock::given(method("GET"))
        .and(path("/snitcher/workspaces/ws-1/sessions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({ "data": [{ "uuid": "s1", "organisation_uuid": "o1", "started_at": now, "events": [
            { "event_type": "pageview", "url": "https://fernway.com/pricing", "triggered_at": now },
            { "event_type": "click", "url": "https://fernway.com/x", "triggered_at": now }] }], "last_page": 1 }),
        ))
        .mount(&fake)
        .await;
    let (st, v) = call(
        "POST",
        "/api/abm/providers",
        json!({ "provider": "snitcher", "apiKey": " good " }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let sn = &v["providers"][1];
    assert_eq!(sn["key"], "snitcher");
    assert_eq!(sn["connected"].as_bool(), Some(true));
    assert!(sn["config"].get("apiKey").is_none(), "keys never come back");
    let (st, v) = call("POST", "/api/abm/providers", json!({ "sync": true })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (
            v["result"]["companies"].as_i64(),
            v["result"]["signals"].as_i64()
        ),
        (Some(1), Some(1)),
        "{v}"
    );
    let (st, v) = call(
        "POST",
        "/api/abm/providers",
        json!({ "provider": "generic" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let hook = v["providers"][5]["hookUrl"]
        .as_str()
        .expect("hook url")
        .to_owned();
    assert!(hook.starts_with("http://app.test/api/abm/providers/hook/"));
    assert_eq!(
        v["providers"][1]["connected"], false,
        "one product at a time"
    );
    let token = hook.rsplit('/').next().expect("token").to_owned();
    let (st, v) = call("POST", &format!("/api/abm/providers/hook/{token}"), json!([{ "domain": "globex.com", "url": "https://fernway.com/demo" }, { "name": "no domain" }])).await;
    assert_eq!(
        (st, v),
        (StatusCode::OK, json!({ "ok": true, "companies": 1 }))
    );
    let (st, v) = call("POST", "/api/abm/providers/hook/short", json!({})).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::UNAUTHORIZED, Some("Unknown link"))
    );
    let (st, v) = call(
        "POST",
        &format!("/api/abm/providers/hook/{token}"),
        Value::String("{".into()),
    )
    .await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Bad request"))
    );
    let (st, v) = call(
        "POST",
        "/api/abm/providers",
        json!({ "provider": "generic", "disconnect": true }),
    )
    .await;
    assert_eq!(
        (st, v["providers"][4]["connected"].as_bool()),
        (StatusCode::OK, Some(false))
    );
    let (st, _) = call(
        "POST",
        &format!("/api/abm/providers/hook/{token}"),
        json!({ "domain": "acme.com" }),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    // ---- the ABM table
    let recs = json!([{ "id": "ac_acme", "name": "Acme", "icp": ["Legal ops"], "domain": "acme.com", "priority": "Tier 1", "hot": "Pricing" }, { "id": "ac_glob", "name": "Globex", "domain": "globex.com" }]);
    let (st, v) = call(
        "POST",
        "/api/abm/table",
        json!({ "kind": "accounts", "records": recs }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (v["added"].as_i64(), v["removed"].as_i64()),
        (Some(2), Some(0)),
        "{v}"
    );
    let table_id = v["table_id"].as_str().expect("table").to_owned();
    let thread = v["thread_id"].as_str().expect("thread").to_owned();
    let names: Vec<String> =
        sqlx::query_scalar("select name from columns where table_id::text = $1 order by position")
            .bind(&table_id)
            .fetch_all(&db)
            .await
            .expect("cols");
    // The ICPs each account was found for: a multi-select right after the name.
    assert_eq!(
        names[..5],
        ["Company", "ICP", "Stage", "Tier", "Hot"],
        "{names:?}"
    );
    let icp_type: Option<String> = sqlx::query_scalar(
        "select config->>'type' from columns where table_id::text = $1 and key = 'icp'",
    )
    .bind(&table_id)
    .fetch_one(&db)
    .await
    .expect("icp col");
    assert_eq!(icp_type.as_deref(), Some("multiselect"));
    let (st, v) = call(
        "POST",
        "/api/abm/table",
        json!({ "records": [{ "id": "ac_acme", "name": "Acme Inc", "domain": "acme.com" }] }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (
            v["table_id"].as_str(),
            v["added"].as_i64(),
            v["removed"].as_i64(),
            v["thread_id"].as_str()
        ),
        (
            Some(table_id.as_str()),
            Some(0),
            Some(1),
            Some(thread.as_str())
        ),
        "{v}"
    );
    assert!(v["refreshed"].as_i64().unwrap_or(0) >= 1, "{v}");
    let row: String = sqlx::query_scalar("select id::text from rows where table_id::text = $1")
        .bind(&table_id)
        .fetch_one(&db)
        .await
        .expect("row");
    gtm_areas::abm::table::write_back(&db, &table_id, &row, &json!({ "key": "funding", "name": "Funding", "kind": "enrichment", "config": { "op": "signal.funding" } }), "Series B", &json!({ "amount": 20, "tried": ["x"] }))
        .await
        .expect("write back");
    let f: Value =
        sqlx::query_scalar("select fields->'funding' from abm_accounts where id = 'ac_acme'")
            .fetch_one(&db)
            .await
            .expect("fields");
    assert_eq!(
        (
            f["display"].as_str(),
            f["amount"].as_i64(),
            f.get("tried").is_none()
        ),
        (Some("Series B"), Some(20), true),
        "{f}"
    );
    let k: i64 = sqlx::query_scalar(
        "select count(*) from abm_signals where kind = 'funding' and source = 'table'",
    )
    .fetch_one(&db)
    .await
    .expect("sig");
    assert_eq!(k, 1);
    assert_eq!(gtm_areas::abm::table::agent_of(&db, &table_id).await, "abm");

    // ---- signal plays
    let (st, v) = call("GET", "/api/abm/signals", Value::Null).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (v["g2"].as_bool(), v["events"].clone()),
        (Some(false), json!([]))
    );
    let (st, v) = call("POST", "/api/abm/signals", json!({})).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Nothing to do"))
    );
    let (st, v) = call(
        "POST",
        "/api/abm/signals",
        json!({ "event": { "date": "2026-12-01" } }),
    )
    .await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Name the event"))
    );
    let (st, v) = call(
        "POST",
        "/api/abm/signals",
        json!({ "event": { "name": "SaaStr", "date": "Dec 1" } }),
    )
    .await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Pick the event's date"))
    );
    let (st, v) = call(
        "POST",
        "/api/abm/signals",
        json!({ "event": { "name": "SaaStr", "date": "2026-12-01", "url": "nope" } }),
    )
    .await;
    assert_eq!(
        (st, v["error"].as_str()),
        (
            StatusCode::BAD_REQUEST,
            Some("Paste the exhibitor or speaker page's link")
        )
    );
    let (st, v) = call(
        "POST",
        "/api/abm/signals",
        json!({ "event": { "name": "SaaStr", "date": "2026-12-01" } }),
    )
    .await;
    assert_eq!(
        (st, v["error"].as_str()),
        (
            StatusCode::BAD_REQUEST,
            Some("Paste the exhibitor page's link, or the company names")
        )
    );
    gtm_areas::abm_flow::store::save(&db, &ws, &gtm_areas::abm_flow::store::empty_flow(""), 0)
        .await
        .expect("flow");
    let (st, v) = call(
        "POST",
        "/api/abm/signals",
        json!({ "event": { "name": "SaaStr", "date": "2026-12-01", "pasted": "Acme\nGlobex" } }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let ev = v["events"][0].clone();
    assert_eq!(
        (
            ev["name"].as_str(),
            ev["note"].as_str(),
            ev["matched"].clone()
        ),
        (Some("SaaStr"), Some("Reading the list…"), json!([]))
    );
    let eid = ev["id"].as_str().expect("event id").to_owned();
    assert!(eid.starts_with("ev-") && eid.len() == 11);
    let (st, v) = call("POST", "/api/abm/signals", json!({ "remove_event": eid })).await;
    assert_eq!((st, v["events"].clone()), (StatusCode::OK, json!([])));
    Mock::given(method("GET"))
        .and(path("/g2/api/v1/buyer-intent"))
        .and(header("authorization", "Token token=badkey"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&fake)
        .await;
    Mock::given(method("GET"))
        .and(path("/g2/api/v1/buyer-intent"))
        .and(header("authorization", "Token token=goodkey"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": [] })))
        .mount(&fake)
        .await;
    let (st, v) = call("POST", "/api/abm/signals", json!({ "g2_key": "badkey" })).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("G2 didn't accept your key"))
    );
    let (st, v) = call("POST", "/api/abm/signals", json!({ "g2_key": "  " })).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("Paste your G2 API key"))
    );
    let (st, v) = call("POST", "/api/abm/signals", json!({ "g2_key": " goodkey " })).await;
    assert_eq!((st, v["g2"].as_bool()), (StatusCode::OK, Some(true)), "{v}");
    let (st, v) = call("POST", "/api/abm/signals", json!({ "g2_disconnect": true })).await;
    assert_eq!((st, v["g2"].as_bool()), (StatusCode::OK, Some(false)));

    // ---- the worker's whole-company tasks run clean with nothing to do.
    assert!(
        gtm_areas::abm::programs::recompute_all(&db)
            .await
            .expect("score")
            >= 1
    );
    assert_eq!(
        gtm_areas::abm::providers::sync_all(&ctx)
            .await
            .expect("sync"),
        0
    );
    let r = gtm_areas::abm::enrich::refresh_company(&ctx, &ws, None, true)
        .await
        .expect("refresh");
    assert_eq!(
        (r["accounts"].as_i64(), r["signals"].as_i64()),
        (Some(2), Some(0)),
        "{r}"
    );
}
