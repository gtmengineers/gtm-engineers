//! Node `pipeline/e2e-sender.ts`. A) the Instantly adapter against a fake Instantly that checks each request against
//! their API v2 (paths, methods, body fields, Bearer key, paging, 429 retry). B) on a real Postgres with demo data:
//! connect, push with never-twice and never-contact checks, events once (webhook + poll), opt-outs, webhook token.
//! The email-finding order half is covered by `obtables_vectors.rs::waterfall_prefs` and the engine's waterfall tests.

use gtm_areas::outbound::sender::{
    self as SND, CampaignSpec, Out, SenderLead, events as EV, instantly as I,
};
use gtm_areas::outbound::{send, settings as S};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate, matchers::any};

#[derive(Clone, Debug)]
struct Call {
    method: String,
    path: String,
    query: Vec<(String, String)>,
    body: Value,
    auth: Option<String>,
}
impl Call {
    fn q(&self, k: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(a, _)| a == k)
            .map(|(_, v)| v.as_str())
    }
}
struct Fake {
    calls: Arc<Mutex<Vec<Call>>>,
    refuse: bool,
    limit_once: Arc<Mutex<bool>>,
}
fn ok(j: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(j)
}
impl Respond for Fake {
    fn respond(&self, r: &Request) -> ResponseTemplate {
        let call = Call {
            method: r.method.to_string(),
            path: r.url.path().to_owned(),
            query: r
                .url
                .query_pairs()
                .map(|(a, b)| (a.into_owned(), b.into_owned()))
                .collect(),
            body: serde_json::from_slice(&r.body).unwrap_or(Value::Null),
            auth: r
                .headers
                .get("authorization")
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned),
        };
        self.calls.lock().expect("calls").push(call.clone());
        if self.refuse {
            return ResponseTemplate::new(401)
                .set_body_json(json!({ "message": "Invalid API key" }));
        }
        {
            let mut l = self.limit_once.lock().expect("limit");
            if *l {
                *l = false;
                return ResponseTemplate::new(429)
                    .insert_header("retry-after", "0")
                    .set_body_json(json!({ "message": "Too many requests" }));
            }
        }
        let p = call.path.strip_prefix("/instantly").unwrap_or(&call.path);
        match (call.method.as_str(), p) {
            ("GET", "/workspaces/current") => ok(json!({ "id": "ws1", "name": "Fernway" })),
            ("GET", "/accounts") => {
                if call.q("starting_after").is_none() {
                    let items: Vec<Value> = (0..100).map(|i| json!({ "email": format!("a{i}@getfernway.com"), "status": 1, "warmup_status": 1, "daily_limit": 15 })).collect();
                    ok(json!({ "items": items, "next_starting_after": "cursor-1" }))
                } else {
                    ok(
                        json!({ "items": [{ "email": "b1@tryfernway.com", "status": 2, "warmup_status": 0, "daily_limit": 10 }, { "email": "b2@tryfernway.com", "status": -1, "warmup_status": -1, "daily_limit": null }] }),
                    )
                }
            }
            ("GET", "/campaigns") => ok(
                json!({ "items": [{ "id": "camp-1", "name": "Q4 outbound", "status": 1 }, { "id": "camp-2", "name": "Hiring", "status": 2 }] }),
            ),
            ("POST", "/campaigns") => {
                ok(json!({ "id": "camp-new", "name": call.body["name"], "status": 0 }))
            }
            ("POST", "/leads/add") => {
                let leads = call.body["leads"].as_array().cloned().unwrap_or_default();
                let created: Vec<Value> = leads.iter().enumerate().skip(1).map(|(i, l)| json!({ "index": i, "id": format!("lead-{i}"), "email": l["email"] })).collect();
                ok(
                    json!({ "status": "success", "total_sent": leads.len(), "leads_uploaded": leads.len() - 1, "in_blocklist": 0, "skipped_count": 1, "invalid_email_count": 0, "duplicate_email_count": 0, "duplicated_leads": 0, "created_leads": created }),
                )
            }
            ("POST", x)
                if x.starts_with("/campaigns/")
                    && (x.ends_with("/activate") || x.ends_with("/pause")) =>
            {
                ok(json!({ "id": x.split('/').nth(2) }))
            }
            ("POST", "/block-lists-entries/bulk-create") => {
                ok(json!({ "created": call.body["bl_values"].as_array().map_or(0, Vec::len) }))
            }
            ("GET", "/webhooks") => ok(json!({ "items": [] })),
            ("POST", "/webhooks") => ok(json!({ "id": "hook-1" })),
            ("GET", "/webhook-events") => ok(
                json!({ "items": [{ "id": "we-1", "payload": { "event_type": "reply_received", "timestamp": "2026-11-06T10:00:00Z", "campaign_id": "camp-1", "lead_email": "Ana@Acme.com", "email_account": "maya@getfernway.com", "step": 1, "variant": 1 } }] }),
            ),
            _ => ResponseTemplate::new(404)
                .set_body_json(json!({ "message": format!("no fake for {} {p}", call.method) })),
        }
    }
}
async fn fake(refuse: bool, limit_once: bool) -> (MockServer, Arc<Mutex<Vec<Call>>>) {
    let server = MockServer::builder()
        .listener(std::net::TcpListener::bind("127.0.0.1:0").expect("listener"))
        .start()
        .await;
    let calls = Arc::new(Mutex::new(vec![]));
    Mock::given(any())
        .respond_with(Fake {
            calls: calls.clone(),
            refuse,
            limit_once: Arc::new(Mutex::new(limit_once)),
        })
        .mount(&server)
        .await;
    (server, calls)
}
fn last(c: &Arc<Mutex<Vec<Call>>>) -> Call {
    c.lock().expect("calls").last().cloned().expect("a call")
}
const KEY: &str = "key_abcdefghijklmnopqrstuvwxyz";

#[tokio::test]
async fn instantly_adapter() {
    let (server, calls) = fake(false, false).await;
    let s = I::Instantly::new(KEY, &Out::fake(&server.uri()));
    assert_eq!(s.check().await.expect("check"), ("Fernway".into(), 102, 2));
    {
        let c = calls.lock().expect("calls");
        assert!(
            c.iter()
                .all(|c| c.auth.as_deref() == Some(&format!("Bearer {KEY}"))),
            "Bearer key on every call"
        );
        assert!(c.iter().any(|c| c.path.ends_with("/accounts") && c.q("starting_after") == Some("cursor-1")), "follows next_starting_after");
    }

    let boxes = s.mailboxes().await.expect("boxes");
    assert_eq!(
        boxes
            .iter()
            .find(|b| b.email == "b2@tryfernway.com")
            .expect("b2")
            .status,
        "Needs attention"
    );
    let camps: Vec<(Value, Value, Value)> = s
        .campaigns()
        .await
        .expect("camps")
        .into_iter()
        .map(|c| (c["name"].clone(), c["status"].clone(), c["active"].clone()))
        .collect();
    assert_eq!(
        camps,
        vec![
            (json!("Q4 outbound"), json!("Active"), json!(true)),
            (json!("Hiring"), json!("Paused"), json!(false))
        ]
    );

    // The campaign body: the talk's settings.
    let spec = CampaignSpec {
        name: "Fernway · Ops leads".into(),
        mailboxes: vec!["maya@getfernway.com".into()],
        timezone: "America/New_York".into(),
        ..Default::default()
    };
    let body = I::campaign_body(&spec);
    for (k, v) in [
        ("text_only", true),
        ("open_tracking", false),
        ("link_tracking", false),
        ("stop_on_reply", true),
        ("stop_for_company", true),
        ("stop_on_auto_reply", false),
        ("prioritize_new_leads", true),
        ("allow_risky_contacts", false),
        ("insert_unsubscribe_header", false),
    ] {
        assert_eq!(body[k], v, "{k}");
    }
    let sch = &body["campaign_schedule"]["schedules"][0];
    assert_eq!(sch["timing"], json!({ "from": "08:00", "to": "17:00" }));
    assert_eq!(
        sch["days"],
        json!({ "0": false, "1": true, "2": true, "3": true, "4": true, "5": true, "6": false })
    );
    assert_eq!(
        sch["timezone"], "America/Detroit",
        "New York maps to Instantly's Eastern zone"
    );
    let steps = body["sequences"][0]["steps"].as_array().expect("steps");
    assert_eq!(steps.len(), 2);
    assert_eq!(
        (&steps[0]["delay"], &steps[0]["delay_unit"]),
        (&json!(3), &json!("days"))
    );
    assert_eq!(steps[0]["variants"][0]["subject"], "{{subject}}");
    assert_eq!(steps[1]["variants"][0]["subject"], "", "follow-up threads");
    assert_eq!(steps[1]["variants"][0]["body"], "{{followup}}");
    assert_eq!(
        s.create_campaign(&spec).await.expect("create").0,
        "camp-new"
    );
    let c = last(&calls);
    assert_eq!(
        (c.method.as_str(), c.path.as_str()),
        ("POST", "/instantly/campaigns")
    );
    assert_eq!(I::instantly_timezone("Asia/Kolkata"), "Asia/Kolkata");

    // Leads: custom variables, never twice across the workspace, their skip counts read back.
    let leads = [
        SenderLead {
            email: "dup@acme.com".into(),
            first_name: Some("Dee".into()),
            ..Default::default()
        },
        SenderLead {
            email: "ana@acme.com".into(),
            first_name: Some("Ana".into()),
            company_name: Some("Acme".into()),
            personalization: Some("Saw the hiring post".into()),
            custom: vec![
                ("first_line".into(), "Saw the hiring post".into()),
                ("send_id".into(), "s1".into()),
            ],
            ..Default::default()
        },
    ];
    let r = s.add_leads("camp-1", &leads).await.expect("add");
    let push = last(&calls);
    assert_eq!(push.path, "/instantly/leads/add");
    assert_eq!(push.body["campaign_id"], "camp-1");
    assert_eq!(push.body["skip_if_in_workspace"], true);
    assert_eq!(push.body["verify_leads_on_import"], false);
    assert_eq!(
        push.body["leads"][1]["custom_variables"],
        json!({ "first_line": "Saw the hiring post", "send_id": "s1" })
    );
    assert_eq!(
        push.body["leads"][1]["personalization"],
        "Saw the hiring post"
    );
    assert_eq!((r.added, r.skipped), (1, [0, 1, 0, 0]));
    assert_eq!(
        r.ids.get("ana@acme.com").map(String::as_str),
        Some("lead-1")
    );

    s.post_empty("/campaigns/camp-1/activate")
        .await
        .expect("start");
    assert_eq!(last(&calls).path, "/instantly/campaigns/camp-1/activate");
    s.post_empty("/campaigns/camp-1/pause")
        .await
        .expect("pause");
    assert_eq!(last(&calls).path, "/instantly/campaigns/camp-1/pause");
    assert_eq!(
        s.block(&["Rival.com".into(), "rival.com".into(), "x@y.com".into()])
            .await
            .expect("block"),
        2
    );
    assert_eq!(
        last(&calls).body,
        json!({ "bl_values": ["rival.com", "x@y.com"] })
    );
    assert_eq!(
        s.ensure_webhook("https://app.example/api/outbound/hooks/sender/tok", "tok")
            .await
            .expect("hook"),
        "created"
    );
    assert_eq!(
        last(&calls).body,
        json!({ "name": "GTM Engineers", "target_hook_url": "https://app.example/api/outbound/hooks/sender/tok", "event_type": "all_events", "headers": { "x-gtm-secret": "tok" } })
    );

    let evs = s.recent_events("2026-11-04").await.expect("events");
    assert_eq!(last(&calls).q("from"), Some("2026-11-04"));
    assert_eq!(
        (
            evs[0].kind.as_str(),
            evs[0].email.as_deref(),
            evs[0].mailbox.as_deref()
        ),
        ("reply", Some("ana@acme.com"), Some("maya@getfernway.com"))
    );
    let direct = I::parse_event(
        &json!({ "event_type": "reply_received", "timestamp": "2026-11-06T10:00:00Z", "campaign_id": "camp-1", "lead_email": "Ana@Acme.com", "email_account": "maya@getfernway.com", "step": 1, "variant": 1 }),
    );
    assert_eq!(
        direct.external_id, evs[0].external_id,
        "webhook and poll give the same event id"
    );
    for (t, k) in [
        ("email_sent", "sent"),
        ("email_bounced", "bounce"),
        ("lead_unsubscribed", "opt_out"),
        ("lead_out_of_office", "auto_reply"),
        ("lead_interested", "interest"),
        ("email_opened", "other"),
    ] {
        assert_eq!(I::parse_event(&json!({ "event_type": t })).kind, k, "{t}");
    }

    // 429 slows down and retries; a refused key says how to make a new one.
    let (server, calls) = fake(false, true).await;
    let info = I::Instantly::new(KEY, &Out::fake(&server.uri()))
        .check()
        .await
        .expect("after 429");
    assert_eq!(info.0, "Fernway");
    {
        let c = calls.lock().expect("calls");
        assert_eq!(c[0].path, c[1].path, "retried after 429");
    }
    let (server, _) = fake(true, false).await;
    let e = I::Instantly::new("bad_key_abcdefghijklmnop", &Out::fake(&server.uri()))
        .check()
        .await
        .expect_err("refused");
    assert!(e.to_string().contains("didn't accept this API key"), "{e}");
}

#[tokio::test]
async fn push_events_and_opt_outs() {
    gtm_areas::outbound::force_mock();
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let ws = gtm_engine::tables::create_workspace(&db, "Fernway")
        .await
        .expect("ws")
        .to_string();
    let c = SND::connect_sender(&db, &ws, "instantly", "any-key-in-mock", "owner@test")
        .await
        .expect("connect");
    assert_eq!(c["mailboxes"], 12);
    assert!(
        S::is_connected(&db, &ws, "instantly")
            .await
            .expect("connected")
    );

    // A hand-built table with three ready people: one new, one emailed before, one on never-contact.
    use gtm_engine::tables::{self as T, ColumnSpec};
    let t = T::create_table(&db, &ws, "Ops leads", "company")
        .await
        .expect("table")
        .to_string();
    let col = |key: &str, name: &str, kind: &str, config: Value| ColumnSpec {
        key: key.into(),
        name: name.into(),
        kind: kind.into(),
        config,
        run_condition: None,
    };
    let person = T::add_column(&db, &t, &col("contact", "Contact", "input", json!({})))
        .await
        .expect("contact")
        .id;
    let email = T::add_column(
        &db,
        &t,
        &col(
            "email",
            "Work email",
            "waterfall",
            json!({ "steps": [{ "op": "email.find", "input": {} }] }),
        ),
    )
    .await
    .expect("email")
    .id;
    let line = T::add_column(
        &db,
        &t,
        &col("line", "First line", "ai", json!({ "prompt": "x" })),
    )
    .await
    .expect("line")
    .id;
    T::add_rows(
        &db,
        &t,
        &[
            json!({ "company": "Acme", "domain": "acme.com" }),
            json!({ "company": "Beta", "domain": "beta.com" }),
            json!({ "company": "Rival", "domain": "rival.com" }),
        ],
        "manual",
    )
    .await
    .expect("rows");
    let rows: Vec<String> =
        sqlx::query_scalar("select id::text from rows where table_id::text = $1 order by position")
            .bind(&t)
            .fetch_all(&db)
            .await
            .expect("ids");
    let put = |row: String, col: uuid::Uuid, value: Value| {
        let (db, t) = (db.clone(), t.clone());
        async move {
            sqlx::query("insert into cells (row_id, column_id, table_id, status, value) values ($1::uuid, $2, $4::uuid, 'done', $3) on conflict (row_id, column_id) do update set value = excluded.value, status = 'done'")
                .bind(row).bind(col).bind(value).bind(t).execute(&db).await.expect("cell");
        }
    };
    let people = [
        ("Ana Ruiz", "ana@acme.com"),
        ("Ben Ode", "ben@beta.com"),
        ("Rae Lin", "rae@rival.com"),
    ];
    for (i, r) in rows.iter().enumerate() {
        let (name, em) = people[i];
        put(
            r.clone(),
            person,
            json!({ "display": name, "data": { "name": name, "title": "Head of Operations" } }),
        )
        .await;
        put(r.clone(), email, json!({ "display": em, "data": { "email": em, "verified": "valid", "tried": ["email.find:hit"], "chain": [{ "provider": "Kitt", "result": "found" }, { "provider": "MillionVerifier", "result": "valid", "verify": true }] } })).await;
        put(r.clone(), line, json!({ "display": format!("Saw {}'s team is hiring", name.split(' ').next().unwrap_or("")), "data": { "text": "x" } })).await;
    }
    let ready = send::review_rows(&db, &t).await.expect("review");
    assert_eq!(ready.len(), 3);
    assert_eq!(
        ready[0]["email_chain"],
        "Tried Kitt (found) → MillionVerifier (valid)"
    );

    // Ben was emailed before from another table; Rival is on never-contact.
    let old = T::create_table(&db, &ws, "Earlier", "company")
        .await
        .expect("old")
        .to_string();
    T::add_rows(
        &db,
        &old,
        &[json!({ "company": "Beta", "domain": "beta.com" })],
        "manual",
    )
    .await
    .expect("old row");
    sqlx::query("insert into sends (table_id, row_id, app, campaign_id, campaign_name, email) select $1::uuid, id, 'instantly', 'c1a7e2d0-0000-4000-8000-000000000001', 'Q4 outbound', 'ben@beta.com' from rows where table_id::text = $1")
        .bind(&old).execute(&db).await.expect("earlier send");
    S::add_do_not_contact(&db, &ws, &[json!("rival.com")])
        .await
        .expect("dnc");
    let picked: Vec<Value> = ready
        .iter()
        .map(|r| json!({ "row_id": r["row_id"], "first_line": r["first_line"] }))
        .collect();
    let campaign =
        json!({ "id": "c1a7e2d0-0000-4000-8000-000000000002", "name": "Hiring signals" });
    let res = send::send_rows(&db, &ws, &t, "instantly", &campaign, &picked)
        .await
        .expect("send");
    assert_eq!(res["sent"], 1, "{res}");
    assert_eq!(
        res["skipped"],
        json!({ "already_emailed": 1, "never_contact": 1, "no_longer_valid": 0, "in_tool": 0 })
    );
    assert_eq!(
        res["campaign_active"], false,
        "Hiring signals is paused in the demo, so Review offers Start"
    );
    let (em, lead, sw): (String, Option<String>, Option<String>) = sqlx::query_as(
        "select email, external_lead_id, workspace_id::text from sends where table_id::text = $1",
    )
    .bind(&t)
    .fetch_one(&db)
    .await
    .expect("sent row");
    assert_eq!(
        (em.as_str(), lead.as_deref(), sw.as_deref()),
        ("ana@acme.com", Some("lead-ana@acme.com"), Some(ws.as_str()))
    );
    let again = send::send_rows(
        &db,
        &ws,
        &t,
        "instantly",
        &json!({ "id": "x", "name": "x" }),
        &picked,
    )
    .await
    .expect_err("second push");
    assert!(
        again.to_string().contains("Nothing new to send")
            || again.to_string().contains("Nothing to send"),
        "{again}"
    );

    // Events: a reply by webhook, the same reply again by the poll, an opt-out.
    let s = SND::sender_for(&db, &ws, "instantly")
        .await
        .expect("sender")
        .expect("connected");
    let reply = json!({ "event_type": "reply_received", "timestamp": "2026-11-06T10:00:00Z", "campaign_id": "c1a7e2d0-0000-4000-8000-000000000002", "lead_email": "ana@acme.com", "email_account": "maya@getfernway.com", "step": 1 });
    assert_eq!(
        EV::record_events(&db, &ws, "instantly", &[s.parse_event(&reply)])
            .await
            .expect("events"),
        1
    );
    assert_eq!(
        EV::record_events(&db, &ws, "instantly", &[s.parse_event(&reply)])
            .await
            .expect("again"),
        0,
        "the same event twice counts once"
    );
    let (kind, send_id, mailbox): (String, Option<String>, Option<String>) = sqlx::query_as(
        "select kind, send_id::text, mailbox from outbound_events where workspace_id::text = $1",
    )
    .bind(&ws)
    .fetch_one(&db)
    .await
    .expect("event");
    assert_eq!(kind, "reply");
    assert!(send_id.is_some(), "the reply maps back to our send");
    assert_eq!(mailbox.as_deref(), Some("maya@getfernway.com"));
    EV::record_events(&db, &ws, "instantly", &[s.parse_event(&json!({ "event_type": "lead_unsubscribed", "timestamp": "2026-11-06T11:00:00Z", "lead_email": "ana@acme.com" }))])
        .await
        .expect("opt-out");
    assert!(
        S::excluded_domains(&db, &ws)
            .await
            .expect("excluded")
            .contains("ana@acme.com"),
        "an opt-out goes onto never-contact"
    );

    // The webhook URL: unknown tokens find no workspace; ours does.
    let tok = SND::webhook_token(&db, &ws).await.expect("token");
    assert_eq!(
        SND::workspace_for_token(&db, &tok)
            .await
            .expect("ours")
            .as_deref(),
        Some(ws.as_str())
    );
    assert_eq!(
        SND::workspace_for_token(&db, "nope-nope-nope-nope")
            .await
            .expect("theirs"),
        None
    );

    SND::disconnect_sender(&db, &ws, "instantly")
        .await
        .expect("disconnect");
    assert!(
        !S::is_connected(&db, &ws, "instantly")
            .await
            .expect("connected")
    );
}
