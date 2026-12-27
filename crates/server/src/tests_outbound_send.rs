//! Outbound's sending, inbox, meetings, keys and webhooks (api/outbound_send.rs) plus the campaign plan and card actions
//! on api/outbound.rs, over HTTP on a real database. Instantly, the own-key tools and the company's AI are wiremock
//! fakes set for this workspace only (`sender::set_out`), never the process-wide mock switch.
use axum::body::Body;
use axum::http::{Request, StatusCode};
use gtm_areas::outbound::{self as ob, sender::Out};
use serde_json::{Value, json};
use tower::ServiceExt;
use wiremock::matchers::{method, path, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn no_leak(what: &str, x: &Value) {
    let text = x.to_string().to_lowercase();
    for w in ["treg", "apollo", "credit", "supplier", "nango", "jev"] {
        assert!(!text.contains(w), "{what} leaks {w:?}: {x}");
    }
}

async fn fake_tools(server: &MockServer) {
    let page = |items: Value| ResponseTemplate::new(200).set_body_json(json!({ "items": items }));
    Mock::given(method("GET"))
        .and(path("/instantly/workspaces/current"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "name": "Fernway" })))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/instantly/accounts"))
        .respond_with(page(json!([
            { "email": "ana@fernway.io", "status": 1, "warmup_status": 1, "daily_limit": 15 },
            { "email": "bo@fernwayhq.com", "status": 2, "warmup_status": 0, "daily_limit": 10 },
        ])))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/instantly/campaigns"))
        .respond_with(page(
            json!([{ "id": "c1", "name": "Q1 finance", "status": 1 }]),
        ))
        .mount(server)
        .await;
    Mock::given(method("POST"))
        .and(path("/instantly/campaigns"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({ "id": "c-new", "name": "New one" })),
        )
        .mount(server)
        .await;
    Mock::given(method("POST"))
        .and(path_regex(
            r"^/instantly/(campaigns|accounts)/[^/]+/(activate|pause|resume)$",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/heyreach/auth/CheckApiKey"))
        .respond_with(ResponseTemplate::new(200))
        .mount(server)
        .await;
    Mock::given(method("POST"))
        .and(path("/heyreach/campaign/GetAll"))
        .respond_with(page(
            json!([{ "id": 77, "name": "Founders", "status": "IN_PROGRESS" }]),
        ))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/lemlist/team"))
        .respond_with(ResponseTemplate::new(401))
        .mount(server)
        .await;
    // The company's AI (OpenAI-compatible): one answer that serves the plan and the personal part.
    let answer = json!({ "thesis": "Faster close for finance teams.", "text": "Saw the new controller role.", "variants": [
        { "subject": "{quick idea|a thought}", "greeting": "{Hi|Hey|Hello} {{first_name}},", "cta": "{Worth a look?|Open to it?}", "signoff": "{Best|Thanks|Cheers}, {{sendingAccountFirstName}}", "ps": "", "optout": "{Reply pass.|Say no thanks.}", "followup": "{{first_name}}, {one more|bumping this}." },
    ] });
    Mock::given(method("POST"))
        .and(path("/ai/chat/completions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({ "choices": [{ "message": { "content": answer.to_string() } }], "usage": {} }),
        ))
        .mount(server)
        .await;
}

#[tokio::test]
async fn outbound_send_routes() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let ws: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("workspace");
    let server = MockServer::start().await;
    fake_tools(&server).await;
    ob::sender::set_out(&ws, Out::fake(&server.uri()));
    let app = crate::api::routes(crate::api::Api::from_env(db.clone()), true);
    let call = |m: &str, uri: &str, body: Value, secret: Option<&str>| {
        let app = app.clone();
        let mut req = Request::builder()
            .method(m)
            .uri(uri)
            .header("content-type", "application/json");
        if let Some(s) = secret {
            req = req.header("x-gtm-secret", s);
        }
        let req = req
            .body(if body.is_null() {
                Body::empty()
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
    let get = |uri: &'static str| call("GET", uri, Value::Null, None);
    let post = |uri: &'static str, b: Value| call("POST", uri, b, None);
    let err = |m: &str| json!({ "error": m });

    // Not connected yet.
    assert_eq!(
        get("/api/outbound/sender").await,
        (
            StatusCode::OK,
            json!({ "instantly": { "connected": false } })
        )
    );
    let (s, v) = get("/api/outbound/sending").await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        (
            v["connected"].clone(),
            v["mailboxes"].clone(),
            v["ramps"].clone(),
            v["health"].clone()
        ),
        (json!(false), json!([]), json!([]), json!([]))
    );
    assert_eq!(
        v["plan"]["mailboxes"],
        json!({ "google": 14, "microsoft": 0, "reserve": 0, "total": 14 })
    );
    assert_eq!(v["error"], Value::Null);

    // Connect Instantly on the customer's key.
    assert_eq!(
        post("/api/outbound/sender", json!({ "api_key": "short" })).await,
        (
            StatusCode::BAD_REQUEST,
            err(
                "That doesn't look like an Instantly API key. Copy it again from Instantly › Settings › Integrations › API."
            )
        )
    );
    let (s, v) = post("/api/outbound/sender", json!({ "api_key": "k".repeat(40) })).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["ok"], true);
    assert_eq!(v["workspace"], "Fernway");
    assert_eq!(
        (v["mailboxes"].clone(), v["campaigns"].clone()),
        (json!(2), json!(1))
    );
    let (_, v) = get("/api/outbound/sender").await;
    assert_eq!(v["instantly"]["connected"], true);
    assert_eq!(v["instantly"]["key"], true);
    assert_eq!(
        v["instantly"]["mailboxes"][0],
        json!({ "email": "ana@fernway.io", "status": "Active", "warmup": "On", "dailyLimit": 15 })
    );
    no_leak("sender", &v);

    // Sending: planner, ramp, domain checks (no live DNS in tests), mailbox pause.
    let (_, v) = post(
        "/api/outbound/sending",
        json!({ "action": "plan", "input": { "perDay": 1000, "mix": "mixed", "reserve": true } }),
    )
    .await;
    assert_eq!(v["mailboxes"]["total"], 402);
    assert_eq!(
        post(
            "/api/outbound/sending",
            json!({ "action": "save_ramp", "ramp": { "target": 40 } })
        )
        .await,
        (
            StatusCode::BAD_REQUEST,
            err(
                "More than 30 cold emails a day from one mailbox often lands in spam. To send up to 40 anyway, confirm it"
            )
        )
    );
    let (s, r) = post("/api/outbound/sending", json!({ "action": "save_ramp", "ramp": { "name": "Main", "mailboxes": ["ana@fernway.io"], "start_date": "2026-01-01" } })).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(
        (
            r["target"].clone(),
            r["warmup_days"].clone(),
            r["start_date"].clone()
        ),
        (json!(15), json!(15), json!("2026-01-01"))
    );
    let (_, v) = get("/api/outbound/sending").await;
    assert_eq!(v["ramps"][0]["today"], 15);
    assert_eq!(v["mailboxes"].as_array().map(Vec::len), Some(2));
    let (_, v) = post(
        "/api/outbound/sending",
        json!({ "action": "check_domains" }),
    )
    .await;
    assert_eq!(v["health"].as_array().map(Vec::len), Some(2));
    assert_eq!(
        v["health"][0]["checks"]["mx"],
        json!({ "ok": false, "detail": "Not checked" })
    );
    assert_eq!(
        post(
            "/api/outbound/sending",
            json!({ "action": "pause_mailbox", "email": "ana@fernway.io" })
        )
        .await,
        (StatusCode::OK, json!({ "ok": true }))
    );
    assert_eq!(
        post("/api/outbound/sending", json!({ "action": "nope" })).await,
        (StatusCode::BAD_REQUEST, err("Unknown action"))
    );

    // The sending tool's webhook: unknown token, wrong secret, not JSON, then an event.
    let (_, b) = get("/api/outbound/bookings").await;
    let hook = b["hook"].as_str().expect("hook").to_owned();
    assert!(hook.contains("/api/outbound/hooks/booking/"), "{hook}");
    let token = hook.rsplit('/').next().expect("token").to_owned();
    let sender_hook = format!("/api/outbound/hooks/sender/{token}");
    assert_eq!(
        call(
            "POST",
            "/api/outbound/hooks/sender/nope-not-a-token",
            json!({}),
            None
        )
        .await,
        (StatusCode::NOT_FOUND, err("Unknown webhook"))
    );
    assert_eq!(
        call("POST", &sender_hook, json!({}), Some("wrong")).await,
        (StatusCode::UNAUTHORIZED, err("Bad secret"))
    );
    assert_eq!(
        call("POST", &sender_hook, json!("text"), Some(&token)).await,
        (StatusCode::BAD_REQUEST, err("Send the event as JSON"))
    );
    let ev = json!([
        { "event_type": "email_sent", "timestamp": "2026-12-18T10:00:00Z", "campaign_id": "c1", "lead_email": "Cy@Acme.com", "email_account": "ana@fernway.io" },
        { "event_type": "lead_unsubscribed", "timestamp": "2026-12-18T11:00:00Z", "campaign_id": "c1", "lead_email": "dee@acme.com" },
    ]);
    assert_eq!(
        call("POST", &sender_hook, ev.clone(), Some(&token)).await,
        (StatusCode::OK, json!({ "received": 2, "added": 2 }))
    );
    assert_eq!(
        call("POST", &sender_hook, ev, None).await,
        (StatusCode::OK, json!({ "received": 2, "added": 0 })),
        "same events once"
    );

    // Meetings: the booking webhook, by hand, cancel, show.
    let booking_hook = format!("/api/outbound/hooks/booking/{token}");
    assert_eq!(
        call("POST", &booking_hook, json!({ "x": 1 }), None).await,
        (
            StatusCode::BAD_REQUEST,
            err("Not a Calendly or Cal.com booking")
        )
    );
    let cal = json!({ "event": "invitee.created", "payload": { "email": "Ana@Acme.com", "name": "Ana Diaz", "uri": "u1", "scheduled_event": { "start_time": "2099-01-05T15:00:00Z" } } });
    assert_eq!(
        call("POST", &booking_hook, cal, None).await,
        (StatusCode::OK, json!({ "ok": true, "status": "booked" }))
    );
    assert_eq!(
        post(
            "/api/outbound/bookings",
            json!({ "action": "add", "email": "nope" })
        )
        .await,
        (
            StatusCode::BAD_REQUEST,
            err("A booking needs an email and a start time")
        )
    );
    let (_, b) = get("/api/outbound/bookings").await;
    assert_eq!(b["bookings"].as_array().map(Vec::len), Some(1));
    assert_eq!(
        b["bookings"][0]["reminders"].as_array().map(Vec::len),
        Some(5)
    );
    assert_eq!(
        b["show_rate"],
        json!({ "rate": null, "showed": 0, "no_show": 0 })
    );
    let id = b["bookings"][0]["id"].as_str().expect("id").to_owned();
    assert_eq!(
        post(
            "/api/outbound/bookings",
            json!({ "action": "show", "id": id, "showed": true })
        )
        .await,
        (StatusCode::OK, json!({ "ok": true }))
    );
    let (_, b) = get("/api/outbound/bookings").await;
    assert_eq!(
        b["show_rate"],
        json!({ "rate": 1, "showed": 1, "no_show": 0 })
    );
    let cancel =
        json!({ "event": "invitee.canceled", "payload": { "email": "ana@acme.com", "uri": "u1" } });
    assert_eq!(
        call("POST", &booking_hook, cancel, None).await,
        (StatusCode::OK, json!({ "ok": true, "status": "cancelled" }))
    );

    // Inbox: empty, unknown action.
    let (s, v) = get("/api/outbound/inbox").await;
    assert_eq!(s, StatusCode::OK, "{v}");
    no_leak("inbox", &v);
    assert_eq!(
        post("/api/outbound/inbox", json!({ "action": "x" })).await,
        (StatusCode::BAD_REQUEST, err("Unknown action"))
    );

    // API keys: shown once, stored hashed, revoked.
    assert_eq!(
        post(
            "/api/outbound/apikeys",
            json!({ "action": "create", "name": "  " })
        )
        .await,
        (StatusCode::BAD_REQUEST, err("Name the key"))
    );
    let (_, k) = post(
        "/api/outbound/apikeys",
        json!({ "action": "create", "name": "Zapier", "role": "edit", "days": 30 }),
    )
    .await;
    let tok = k["token"].as_str().expect("token");
    assert!(tok.starts_with("gtm_") && tok.len() == 36, "{tok}");
    let (_, l) = get("/api/outbound/apikeys").await;
    assert_eq!(
        (l["keys"][0]["prefix"].clone(), l["keys"][0]["role"].clone()),
        (json!(&tok[..10]), json!("edit"))
    );
    assert!(!l.to_string().contains(tok));
    assert_eq!(
        post(
            "/api/outbound/apikeys",
            json!({ "action": "revoke", "id": k["id"] })
        )
        .await,
        (StatusCode::OK, json!({ "ok": true }))
    );

    // Own keys: checked with the tool's free call; refused keys say so.
    let (_, o) = get("/api/outbound/ownkeys").await;
    assert_eq!(o["apps"].as_array().map(Vec::len), Some(6));
    assert_eq!(
        post(
            "/api/outbound/ownkeys",
            json!({ "action": "save", "app": "x", "key": "abcdefghij" })
        )
        .await,
        (StatusCode::BAD_REQUEST, err("Pick a tool"))
    );
    assert_eq!(
        post(
            "/api/outbound/ownkeys",
            json!({ "action": "save", "app": "heyreach", "key": "abc" })
        )
        .await,
        (StatusCode::BAD_REQUEST, err("Paste the whole key"))
    );
    assert_eq!(
        post(
            "/api/outbound/ownkeys",
            json!({ "action": "save", "app": "lemlist", "key": "lemlist-key-123" })
        )
        .await,
        (
            StatusCode::BAD_REQUEST,
            err("lemlist refused the key: check it in your lemlist settings")
        )
    );
    assert_eq!(
        post(
            "/api/outbound/ownkeys",
            json!({ "action": "save", "app": "heyreach", "key": "heyreach-key-123" })
        )
        .await,
        (StatusCode::OK, json!({ "ok": true, "label": null }))
    );
    let (_, o) = get("/api/outbound/ownkeys").await;
    assert_eq!(o["apps"][0]["connected"]["last4"], "-123");
    assert!(!o.to_string().contains("heyreach-key"));
    assert_eq!(
        get("/api/outbound/ownkeys?options=heyreach_campaigns").await,
        (
            StatusCode::OK,
            json!({ "options": [["77", "Founders · in_progress"]] })
        )
    );
    assert_eq!(
        get("/api/outbound/ownkeys?options=lemlist_campaigns").await,
        (
            StatusCode::BAD_REQUEST,
            err("Connect lemlist first: Outbound › Settings › Connections")
        )
    );

    // Review: campaigns in Instantly, and the campaign plan on the company's AI.
    let table: String = sqlx::query_scalar("insert into tables (workspace_id, name, entity_type) values ($1::uuid, 'Finance leaders', 'person') returning id::text")
        .bind(&ws)
        .fetch_one(&db)
        .await
        .expect("table");
    let (s, v) = call(
        "GET",
        &format!("/api/outbound/send?table_id={table}"),
        Value::Null,
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["apps"][0]["campaigns"][0]["id"], "c1");
    assert_eq!(
        v["apps"][1],
        json!({ "app": "heyreach", "name": "HeyReach", "kind": "linkedin", "campaigns": [{ "id": "77", "name": "Founders · in_progress" }] })
    );
    assert_eq!(
        call(
            "GET",
            "/api/outbound/send?table_id=00000000-0000-0000-0000-000000000000",
            Value::Null,
            None
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        post(
            "/api/outbound/review",
            json!({ "action": "new_campaign", "app": "smartlead", "name": "x" })
        )
        .await,
        (
            StatusCode::BAD_REQUEST,
            err("Make the campaign in Smartlead")
        )
    );
    assert_eq!(
        post(
            "/api/outbound/review",
            json!({ "action": "new_campaign", "app": "instantly", "name": " Q2 " })
        )
        .await,
        (StatusCode::OK, json!({ "id": "c-new", "name": "Q2" }))
    );
    assert_eq!(
        post(
            "/api/outbound/review",
            json!({ "action": "start", "app": "instantly", "campaign_id": "c-new" })
        )
        .await,
        (StatusCode::OK, json!({ "started": true }))
    );
    assert_eq!(
        post(
            "/api/outbound/review",
            json!({ "action": "plan_make", "table_id": table })
        )
        .await,
        (StatusCode::BAD_REQUEST, err("Set up your offer first"))
    );
    ob::offer::save_offer(&db, &ws, &json!({ "type": "asset", "promise": "We cut month-end close by 3 days.", "asset_url": "https://fernway.io/deck" })).await.expect("offer");
    let (s, p) = post(
        "/api/outbound/review",
        json!({ "action": "plan_make", "table_id": table }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{p}");
    assert_eq!(p["status"], "writing");
    let plan = p["id"].as_str().expect("plan").to_owned();
    // No AI on the server: the plan waits, as Node's WriterNotConnected.
    ob::campaign::build_plan(&db, &plan).await.expect("build");
    let (st, e): (String, Option<String>) =
        sqlx::query_as("select status, error from campaign_plans where id::text = $1")
            .bind(&plan)
            .fetch_one(&db)
            .await
            .expect("plan");
    assert_eq!(
        (st.as_str(), e.as_deref()),
        (
            "on_hold",
            Some("Waiting for your Claude or ChatGPT · reconnect it to carry on")
        )
    );
    // The company's AI (faked): thesis and sets come from it.
    let mut o = Out::fake(&server.uri());
    o.ai = gtm_ai::Config {
        key: "test".into(),
        base_url: format!("{}/ai", server.uri()),
        model: "m".into(),
        fast_model: "m".into(),
        mock: false,
        writer_mock: false,
    };
    ob::sender::set_out(&ws, o);
    ob::campaign::build_plan(&db, &plan).await.expect("build");
    let (_, v) = call(
        "GET",
        &format!("/api/outbound/review?plan_id={plan}"),
        Value::Null,
        None,
    )
    .await;
    let st: String = sqlx::query_scalar("select status from campaign_plans where id::text = $1")
        .bind(&plan)
        .fetch_one(&db)
        .await
        .expect("plan");
    assert_eq!(st, "draft", "{v}");
    let (s, saved) = post("/api/outbound/review", json!({ "action": "plan_save", "plan_id": plan, "thesis": "  Close faster. ", "variants": [{ "key": "B", "status": "stopped" }] })).await;
    assert_eq!(s, StatusCode::OK, "{saved}");
    assert_eq!(saved["thesis"], "Close faster.");
    assert_eq!(saved["variants"].as_array().map(Vec::len), Some(2));
    no_leak("plan", &saved);
    assert_eq!(
        post(
            "/api/outbound/review",
            json!({ "action": "plan_approve", "plan_id": "00000000-0000-0000-0000-000000000000" })
        )
        .await,
        (StatusCode::BAD_REQUEST, err("Plan not found"))
    );
    assert_eq!(
        post(
            "/api/outbound/review",
            json!({ "action": "plan_changes", "plan_id": plan, "note": "shorter" })
        )
        .await,
        (StatusCode::OK, json!({ "ok": true }))
    );

    // Cards: the rules run; a mailbox card pauses it in Instantly with undo.
    assert_eq!(
        post("/api/outbound/cards", json!({ "action": "check" })).await,
        (StatusCode::OK, json!({ "fired": 0 }))
    );
    let card: String = sqlx::query_scalar("insert into outbound_cards (workspace_id, rule, key, title, why, action) values ($1::uuid, 'mailbox', 'k', 't', 'w', $2) returning id::text")
        .bind(&ws)
        .bind(json!({ "kind": "pause_mailbox", "mailbox": "ana@fernway.io" }))
        .fetch_one(&db)
        .await
        .expect("card");
    assert_eq!(
        post("/api/outbound/cards", json!({ "action": "do", "id": card })).await,
        (StatusCode::OK, json!({ "ok": true, "undo": true }))
    );
    assert_eq!(
        post(
            "/api/outbound/cards",
            json!({ "action": "undo", "id": card })
        )
        .await,
        (StatusCode::OK, json!({ "ok": true, "undo": true }))
    );

    // Inbox: a reply set to "wrong person" gets a draft and the person it names (the stand-in writer's patterns).
    let mut o = Out::fake(&server.uri());
    o.writer_mock = true;
    ob::sender::set_out(&ws, o);
    let reply: String = sqlx::query_scalar(
        "insert into outbound_replies (workspace_id, app, external_id, email, name, company, subject, body) values ($1::uuid, 'instantly', 'e1', 'bob@acme.com', 'Bob Smith', 'Acme', 'Re: quick idea', $2) returning id::text",
    )
    .bind(&ws)
    .bind("I'm not the right person. Please contact Sarah Lee at sarah.lee@acme.com, our Head of Finance.")
    .fetch_one(&db)
    .await
    .expect("reply");
    let (s, v) = post(
        "/api/outbound/inbox",
        json!({ "action": "intent", "id": reply, "intent": "wrong_person" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (status, name, email, contact): (String, Option<String>, Option<String>, String) = sqlx::query_as(
        "select status, name, email, id::text from outbound_reply_contacts where reply_id::text = $1",
    )
    .bind(&reply)
    .fetch_one(&db)
    .await
    .expect("contact");
    assert_eq!(
        (status.as_str(), name.as_deref(), email.as_deref()),
        ("added", Some("Sarah Lee"), Some("sarah.lee@acme.com"))
    );
    let (_, v) = get("/api/outbound/inbox").await;
    assert_eq!(v["replies"][0]["intent"], "wrong_person", "{v}");
    assert!(
        v["replies"][0]["draft"]
            .as_str()
            .is_some_and(|d| !d.is_empty()),
        "{v}"
    );
    assert_eq!(
        post(
            "/api/outbound/inbox",
            json!({ "action": "remove_contact", "contact_id": contact })
        )
        .await,
        (StatusCode::OK, json!({ "ok": true }))
    );
    assert_eq!(
        post(
            "/api/outbound/inbox",
            json!({ "action": "send", "id": reply, "text": "" })
        )
        .await,
        (StatusCode::BAD_REQUEST, err("Write the reply first"))
    );

    // A play's webhook.
    assert_eq!(
        post("/api/outbound/hooks/nope", json!({})).await,
        (StatusCode::NOT_FOUND, err("Unknown webhook"))
    );
    let tok: String = sqlx::query_scalar("insert into plays (workspace_id, name) values ($1::uuid, 'Inbound') returning webhook_token")
        .bind(&ws)
        .fetch_one(&db)
        .await
        .expect("play");
    assert_eq!(
        call(
            "POST",
            &format!("/api/outbound/hooks/{tok}"),
            json!({ "email": "x@y.z" }),
            None
        )
        .await,
        (StatusCode::CONFLICT, err("This play isn't live"))
    );
    sqlx::query("update plays set status = 'live' where webhook_token = $1")
        .bind(&tok)
        .execute(&db)
        .await
        .expect("live");
    assert_eq!(
        call(
            "POST",
            &format!("/api/outbound/hooks/{tok}"),
            json!([]),
            None
        )
        .await,
        (
            StatusCode::BAD_REQUEST,
            err("Send a JSON record or a list of records")
        )
    );

    // The AI panel on a play: with sign-in off nobody builds plays, so words become a play request.
    let thread: String = sqlx::query_scalar("insert into agent_threads (workspace_id, play_id) select $1::uuid, id from plays where webhook_token = $2 returning id::text")
        .bind(&ws)
        .bind(&tok)
        .fetch_one(&db)
        .await
        .expect("thread");
    let (s, v) = call(
        "POST",
        &format!("/api/outbound/agent/{thread}"),
        json!({ "text": "Add a CFO filter please" }),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert!(
        v.to_string().contains("Sent to your GTM Engineers team."),
        "{v}"
    );
    let n: i64 = sqlx::query_scalar(
        "select count(*) from play_requests where workspace_id::text = $1 and play_id is not null",
    )
    .bind(&ws)
    .fetch_one(&db)
    .await
    .expect("n");
    assert_eq!(n, 1);
    assert_eq!(
        call(
            "POST",
            &format!("/api/outbound/agent/{thread}"),
            json!({ "text": "short" }),
            None
        )
        .await,
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            err("Say what the play should do")
        )
    );

    // The worker's daily jobs run clean on this data.
    ob::rules::rules_tick(&db, chrono::Utc::now())
        .await
        .expect("rules");
    ob::ramp::ramp_tick(&db, None, chrono::Utc::now())
        .await
        .expect("ramp");
    ob::bookings::reminders_tick(&db, chrono::Utc::now())
        .await
        .expect("reminders");
    ob::health::health_tick(&db).await.expect("health");

    // Disconnect.
    assert_eq!(
        post("/api/outbound/sender", json!({ "action": "disconnect" })).await,
        (StatusCode::OK, json!({ "ok": true }))
    );
    assert_eq!(
        get("/api/outbound/sender").await.1,
        json!({ "instantly": { "connected": false } })
    );
}
