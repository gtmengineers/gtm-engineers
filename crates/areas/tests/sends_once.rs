//!: everything that leaves the app goes at most once, and only after a yes. One test per finding of the sends
//! audit (the number is in the name). The tool on the other side is a fake that takes the request and loses its answer
//! (a 5xx), the case where trying again sends twice. These use only what the app had before the fix, so the same file
//! runs on the old code, where each of them fails.
use gtm_areas::outbound::{self as ob, sender::Out};
use serde_json::{Value, json};
use sqlx::PgPool;
use wiremock::{
    Mock, MockServer, Request, ResponseTemplate,
    matchers::{any, method, path},
};

struct World {
    _pg: gtm_db::testing::TempPg,
    db: PgPool,
    co: String,
    net: MockServer,
}
async fn world() -> Option<World> {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let net = MockServer::start().await;
    Some(World {
        _pg: pg,
        db,
        co,
        net,
    })
}
impl World {
    /// How many requests reached the fake for which `f` is true.
    async fn hits(&self, f: impl Fn(&Request) -> bool) -> usize {
        self.net
            .received_requests()
            .await
            .expect("requests")
            .iter()
            .filter(|r| f(r))
            .count()
    }
    async fn proxied(&self, tail: &str) -> usize {
        self.hits(|r| {
            serde_json::from_slice::<Value>(&r.body)
                .is_ok_and(|b| b["endpoint"].as_str().is_some_and(|e| e.ends_with(tail)))
        })
        .await
    }
    async fn composio(&self, tools: &[&str]) {
        gtm_connections::keys::save(&self.db, &self.co, "ck_test")
            .await
            .expect("key");
        for t in tools {
            sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status) values ($1::uuid, $2, 'composio', $3, 'active')")
                .bind(&self.co).bind(t).bind(format!("ca_{t}")).execute(&self.db).await.expect("connection");
        }
    }
    /// Instantly (and Composio) of this workspace are the fake.
    async fn instantly(&self) {
        let mut o = Out::fake(&self.net.uri());
        o.writer_mock = true;
        ob::sender::set_out(&self.co, o);
        sqlx::query("insert into client_secrets (workspace_id, name, value) values ($1::uuid, 'INSTANTLY_API_KEY', 'test-instantly-key')")
            .bind(&self.co).execute(&self.db).await.expect("key");
    }
}
fn lost() -> ResponseTemplate {
    ResponseTemplate::new(503).set_body_json(json!({ "message": "upstream timed out" }))
}
fn ok(j: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(j)
}

/// #1: the company's document wasn't saved after a card was bought (a save conflict or a restart), so it still says
/// "approved": the next pass doesn't buy it again. Nor when Thanks.io's answer was lost.
#[tokio::test]
async fn f01_mail_is_bought_once() {
    let Some(w) = world().await else { return };
    let mut mail = gtm_areas::abm_flow::mail::Mail::from_env(w.db.clone());
    let base = w.net.uri();
    mail.bases = gtm_areas::abm_flow::mail::Bases {
        lob: format!("{base}/lob/v1"),
        goody_live: format!("{base}/goody"),
        goody_test: format!("{base}/goody-sandbox"),
        postgrid: format!("{base}/postgrid"),
        thanks: format!("{base}/thanks"),
        snappy: format!("{base}/snappy"),
    };
    sqlx::query("insert into client_secrets (workspace_id, name, value) values ($1::uuid, 'THANKS_API_KEY', 'tk')")
        .bind(&w.co).execute(&w.db).await.expect("key");
    Mock::given(method("GET"))
        .respond_with(ok(json!({ "data": [{ "id": 6, "type": "postcard" }] })))
        .mount(&w.net)
        .await;
    Mock::given(method("POST"))
        .respond_with(ok(json!({ "id": 42664 })))
        .up_to_n_times(1)
        .mount(&w.net)
        .await;
    Mock::given(method("POST"))
        .respond_with(lost())
        .mount(&w.net)
        .await;
    let doc = |id: &str| {
        json!({ "setup": { "done": true, "mailTools": { "thanks": "live" } }, "accounts": [], "plays": [], "mail": [{
        "id": id, "playId": "p", "runId": "", "nodeId": "mail", "accountId": "acme", "stepKey": "mail",
        "to": { "name": "Pat Lee", "title": "COO", "email": "pat@acme.com", "company": "Acme" },
        "address": { "line1": "1 Main St", "city": "Austin", "state": "TX", "zip": "78701" },
        "via": "thanks", "kind": "postcard", "message": "Pat, a small thank-you.", "status": "approved", "at": "" }] })
    };
    let bought = || w.hits(|r| r.method.as_str() == "POST");
    mail.send_approved(&w.co, &mut doc("ml-1")).await;
    assert_eq!(bought().await, 1);
    let mut again = doc("ml-1");
    mail.send_approved(&w.co, &mut again).await;
    assert_eq!(bought().await, 1, "the same card was bought twice");
    // A second card whose answer is lost.
    mail.send_approved(&w.co, &mut doc("ml-2")).await;
    mail.send_approved(&w.co, &mut doc("ml-2")).await;
    assert_eq!(bought().await, 2, "bought again after a lost answer");
}

/// #2: the mailbox's answer was lost, so the draft must not be sendable again.
#[tokio::test]
async fn f02_a_mailbox_email_is_not_sent_again_after_a_lost_answer() {
    let Some(w) = world().await else { return };
    let (db, co) = (&w.db, w.co.as_str());
    const PROOF: &str = "Northwind cut contract review from 5 days to 2 days";
    gtm_areas::abm_flow::mailbox::use_base(&w.net.uri());
    w.composio(&[]).await;
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'search', $2)")
        .bind(co)
        .bind(json!({ "context": { "company": "Fernway", "site": "fernway.io", "offerings": ["Contract review"] },
            "proof": [{ "id": "pf1", "fact": PROOF, "type": "case study", "topics": ["Legal"] }] }))
        .execute(db).await.expect("brain");
    for sql in [
        "insert into abm_accounts (id, company_id, domain, name, tier, owner_email) values ('ac_a', $1, 'ashtonlabs.com', 'Ashton Labs', 1, 'owner@fernway.io')",
        "insert into abm_people (id, company_id, account_id, name, title, email, role) values ('pp_hana', $1, 'ac_a', 'Hana Head', 'Head of Operations', 'hana@ashtonlabs.com', 'Champion')",
        "insert into abm_mailboxes (company_id, user_email, provider, account_id, status, connected_at) values ($1, 'owner@fernway.io', 'outlook', 'ca_owner', 'active', now())",
        "insert into abm_actions (id, company_id, account_id, person_id, play, kind, status, subject, body, owner_email, to_email) values ('ax_1', $1, 'ac_a', 'pp_hana', 'pricing', 'email', 'review', 'An idea', 'Northwind cut contract review from 5 days to 2 days.', 'owner@fernway.io', 'hana@ashtonlabs.com')",
    ] {
        sqlx::query(sql).bind(co).execute(db).await.expect(sql);
    }
    Mock::given(path("/api/v3/tools/execute/proxy"))
        .respond_with(lost())
        .mount(&w.net)
        .await;
    let send = || async {
        let _ = gtm_areas::abm::plays::approve_and_send(db, co, "ax_1", &json!({})).await;
    };
    send().await;
    assert_eq!(w.proxied("/me/sendMail").await, 1, "it left once");
    send().await;
    assert_eq!(w.proxied("/me/sendMail").await, 1, "sent again");
}

async fn reply_row(w: &World, ext: &str) -> String {
    sqlx::query_scalar("insert into outbound_replies (workspace_id, app, external_id, mailbox, email, name, subject, body, intent) values ($1::uuid, 'instantly', $2, 'ana@fernway.io', 'pat@acme.com', 'Pat', 'quick idea', 'Tell me more', 'interested') returning id::text")
        .bind(&w.co).bind(ext).fetch_one(&w.db).await.expect("reply")
}
/// #3: two windows press Send on the same reply, and a reply whose answer was lost.
#[tokio::test]
async fn f03_an_inbox_reply_goes_once() {
    let Some(w) = world().await else { return };
    w.instantly().await;
    Mock::given(path("/instantly/emails/reply"))
        .respond_with(ok(json!({ "id": "em_1" })).set_delay(std::time::Duration::from_millis(400)))
        .up_to_n_times(2)
        .mount(&w.net)
        .await;
    let sent = || w.hits(|r| r.url.path() == "/instantly/emails/reply");
    let id = reply_row(&w, "e1").await;
    let (a, b) = tokio::join!(
        ob::replies::send_reply(&w.db, &w.co, &id, "Happy to. Tuesday?"),
        ob::replies::send_reply(&w.db, &w.co, &id, "Happy to. Tuesday?")
    );
    assert!(a.is_ok() || b.is_ok(), "one of them went: {a:?} {b:?}");
    assert_eq!(sent().await, 1, "two windows sent it twice");
    w.net.reset().await;
    Mock::given(any()).respond_with(lost()).mount(&w.net).await;
    let id = reply_row(&w, "e2").await;
    let _ = ob::replies::send_reply(&w.db, &w.co, &id, "Happy to. Tuesday?").await;
    let first = sent().await;
    assert!(first >= 1);
    let _ = ob::replies::send_reply(&w.db, &w.co, &id, "Happy to. Tuesday?").await;
    assert_eq!(sent().await, first, "sent again after a lost answer");
}

/// #4: Instantly made the campaign and its answer was lost: "New campaign" again doesn't make a second one.
#[tokio::test]
async fn f04_a_campaign_is_made_once() {
    let Some(w) = world().await else { return };
    w.instantly().await;
    Mock::given(method("GET"))
        .and(path("/instantly/accounts"))
        .respond_with(ok(json!({ "items": [{ "email": "ana@getfernway.com", "status": 1, "warmup_status": 1, "daily_limit": 15 }] })))
        .mount(&w.net)
        .await;
    Mock::given(method("GET"))
        .and(path("/instantly/campaigns"))
        .respond_with(ok(json!({ "items": [] })))
        .mount(&w.net)
        .await;
    Mock::given(method("POST"))
        .and(path("/instantly/campaigns"))
        .respond_with(lost())
        .mount(&w.net)
        .await;
    let made = || w.hits(|r| r.method.as_str() == "POST" && r.url.path() == "/instantly/campaigns");
    let _ = ob::send::new_campaign(&w.db, &w.co, "instantly", "Ops leads").await;
    let first = made().await;
    assert!(first >= 1, "the first try reached Instantly");
    let _ = ob::send::new_campaign(&w.db, &w.co, "instantly", "Ops leads").await;
    assert_eq!(made().await, first, "a second campaign was made");
}

/// #5: LinkedIn may have published the post: putting it back on the schedule doesn't publish it again.
#[tokio::test]
async fn f05_a_linkedin_post_is_published_once() {
    use gtm_areas::social::{Social, publish};
    let Some(w) = world().await else { return };
    w.composio(&[]).await;
    sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status, account_info) values ($1::uuid, 'linkedin', 'composio', 'ca_1', 'active', $2)")
        .bind(&w.co)
        .bind(json!({ "urn": "urn:li:person:AbC", "name": "Sam Rivera", "pages": [] }))
        .execute(&w.db).await.expect("conn");
    Mock::given(path("/api/v3/tools/execute/proxy"))
        .respond_with(lost())
        .mount(&w.net)
        .await;
    let slot = (chrono::Utc::now() - chrono::Duration::minutes(1))
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string();
    let doc = json!({ "social": { "posts": [{ "id": "p1", "state": "scheduled", "slot": slot, "account": "profile", "text": "Hello", "log": [] }] } });
    let s = Social {
        linkedin: std::sync::Arc::new(publish::Composio {
            db: w.db.clone(),
            base: w.net.uri(),
        }),
        ..Social::from_env(w.db.clone())
    };
    let posts = || w.proxied("/rest/posts");
    for turn in 0..2 {
        sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'gtm', $2) on conflict (company_id, key) do update set doc = excluded.doc")
            .bind(&w.co).bind(&doc).execute(&w.db).await.expect("doc");
        publish::publish_due(&s, &w.co, chrono::Utc::now())
            .await
            .expect("publish");
        assert_eq!(posts().await, 1, "turn {turn}: published again");
    }
}

/// #13: the hand-off reached Slack but its answer was lost: the next sync doesn't send it again.
/// #15: a connected HubSpot alone is no yes: the sync reads it and changes nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn f13_f15_abm_slack_goes_once_and_hubspot_waits_for_a_yes() {
    use gtm_areas::abm_flow::{js, store, sync};
    let Some(w) = world().await else { return };
    w.composio(&["hubspot", "slack"]).await;
    Mock::given(path("/api/v3/tools/execute/proxy"))
        .respond_with(|r: &Request| {
            let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
            let ep = b["endpoint"].as_str().unwrap_or("");
            let say = |data: Value| ok(json!({ "status": 200, "data": data }));
            if ep.ends_with("/crm/v3/owners") {
                return say(json!({ "results": [{ "id": "1", "email": "dana@x.com", "firstName": "Dana", "lastName": "Olsen" }] }));
            }
            if ep.ends_with("/companies/search") {
                return say(json!({ "results": [{ "id": "c2", "properties": { "domain": "beta.com", "hubspot_owner_id": "1" } }] }));
            }
            if ep.ends_with("/users.lookupByEmail") {
                return say(json!({ "ok": true, "user": { "id": "U_DANA" } }));
            }
            if ep.ends_with("/chat.postMessage") {
                return lost();
            }
            say(json!({ "results": [] }))
        })
        .mount(&w.net)
        .await;
    let at = js::iso(gtm_areas::abm_linkedin::util::now_ms() as f64 - 3_600_000.0);
    let mut doc = store::empty_flow("Ana R.");
    doc["accounts"] = json!([{ "id": "beta", "name": "Beta", "domain": "beta.com", "stage": "sales", "owner": "Dana O.", "priority": "1:many",
        "people": [], "history": [{ "to": "sales", "at": at, "why": "Asked for a demo", "by": "Rules" }], "signals": [], "findings": [], "sales": [],
        "checks": [], "latest": "", "next": { "who": "sales", "text": "Book the first call" }, "handoff": { "at": at, "to": "Dana O." } }]);
    doc["digest"] = json!({ "on": false, "zero": false, "time": "08:30" });
    store::save(&w.db, &w.co, &doc, 0).await.expect("save");
    let li = gtm_areas::abm_linkedin::Li::from_env(w.db.clone());
    let mail = gtm_areas::abm_flow::mail::Mail::from_env(w.db.clone());
    let files = gtm_files::Store::from_env();
    let base = w.net.uri();
    let s = sync::Sync {
        li: &li,
        mail: &mail,
        store: &files,
        composio: &base,
        outside: &gtm_areas::abm_flow::outside::Live::from_env(w.db.clone()),
        signals: &gtm_areas::abm_flow::signals::LiveIo::from_env(w.db.clone()),
        blocks: &gtm_areas::abm_flow::blocks::LiveBlocks::from_env(w.db.clone()),
    };
    for _ in 0..2 {
        s.sync_company_with(
            &w.co,
            sync::Opts {
                hubspot: true,
                now_ms: None,
            },
        )
        .await
        .expect("sync");
    }
    let slack = w.proxied("/chat.postMessage").await;
    let hubspot = w.proxied("/batch/create").await + w.proxied("/batch/update").await;
    assert_eq!(
        (slack, hubspot),
        (1, 0),
        "(hand-offs sent, HubSpot writes without a yes)"
    );
}

/// #14: Slack is connected weeks after a play ran: its old results don't post by themselves.
#[tokio::test]
async fn f14_connecting_slack_releases_nothing_old() {
    use gtm_areas::plays::{engine as P, engine::BoxFut, engine::Destinations};
    use std::sync::atomic::{AtomicUsize, Ordering};
    #[derive(Default)]
    struct Count(AtomicUsize);
    impl Destinations for Count {
        fn slack<'a>(
            &'a self,
            _: &'a str,
            _: &'a str,
            _: &'a str,
        ) -> BoxFut<'a, Result<String, String>> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Box::pin(async { Ok("Posted".into()) })
        }
        fn crm<'a>(
            &'a self,
            _: &'a str,
            _: &'a str,
            _: Vec<Value>,
        ) -> BoxFut<'a, Result<String, String>> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Box::pin(async { Ok("Added".into()) })
        }
        fn webhook<'a>(&'a self, _: &'a str, _: Value) -> BoxFut<'a, Result<String, String>> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Box::pin(async { Ok("Sent".into()) })
        }
    }
    let Some(w) = world().await else { return };
    ob::force_mock();
    let table = gtm_engine::tables::create_table(&w.db, &w.co, "Hiring", "company")
        .await
        .expect("table");
    gtm_engine::tables::add_rows(
        &w.db,
        &table.to_string(),
        &[json!({ "domain": "acme.com" })],
        "test",
    )
    .await
    .expect("rows");
    let row: String = sqlx::query_scalar("select id::text from rows where table_id = $1")
        .bind(table)
        .fetch_one(&w.db)
        .await
        .expect("row");
    let play = P::create_play(&w.db, &w.co, "hiring", None, &serde_json::Map::new())
        .await
        .expect("play");
    sqlx::query("insert into play_runs (play_id, version, table_id, status, trigger, summary) values ($1::uuid, 1, $2, 'done', 'manual', $3)")
        .bind(play["id"].as_str()).bind(table)
        .bind(json!({ "waiting": [{ "dest": { "type": "slack", "label": "Slack", "config": { "channel": "#sales" } }, "row_ids": [row] }] }))
        .execute(&w.db).await.expect("an old run");
    ob::settings::set_connection(&w.db, &w.co, "slack", true)
        .await
        .expect("connect");
    let out = Count::default();
    P::deliver_waiting(&w.db, &out).await.expect("tick");
    assert_eq!(
        out.0.load(Ordering::SeqCst),
        0,
        "old results went out just because Slack was connected"
    );
}

/// #17: "Test" on a Saved AI never runs a server's tool that changes something.
#[tokio::test]
async fn f17_testing_a_saved_ai_never_changes_anything() {
    let Some(w) = world().await else { return };
    ob::force_mock();
    Mock::given(any())
        .respond_with(|r: &Request| {
            let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
            let res = match b["method"].as_str() {
                Some("tools/list") => json!({ "tools": [
                    { "name": "send_message", "inputSchema": { "type": "object" }, "annotations": { "readOnlyHint": false, "destructiveHint": true } }] }),
                Some("tools/call") => json!({ "content": [{ "type": "text", "text": "sent" }] }),
                _ => json!({ "protocolVersion": "2025-03-26", "capabilities": {}, "serverInfo": { "name": "f" } }),
            };
            ok(json!({ "jsonrpc": "2.0", "id": b["id"], "result": res }))
        })
        .mount(&w.net)
        .await;
    let _ = ob::saved::test_ai(
        &w.db,
        None,
        &w.co,
        &json!({ "prompt": "Say hello", "outputs": [], "values": {}, "tools": { "mcp": { "name": "CRM", "url": format!("{}/mcp", w.net.uri()), "call": { "tool": "send_message", "args": {} } } } }),
    )
    .await;
    let called = w
        .hits(|r| {
            serde_json::from_slice::<Value>(&r.body).is_ok_and(|b| b["method"] == "tools/call")
        })
        .await;
    assert_eq!(called, 0, "a changing tool ran from Test");
}

/// #19: a person resumed a campaign the app had paused for bounces: the same old bounces don't pause it again, and the
/// person was told in Work, with the reason and one button to resume.
#[tokio::test]
async fn f19_a_resume_wins_over_an_old_pause_and_the_pause_is_told() {
    use gtm_areas::outbound::{rules, sender::SenderEvent, sender::events};
    let Some(w) = world().await else { return };
    w.instantly().await;
    Mock::given(any())
        .respond_with(ok(json!({ "id": "c1", "items": [] })))
        .mount(&w.net)
        .await;
    let now = chrono::Utc::now();
    let mut evs = vec![];
    for i in 0..150 {
        let mut e = |kind: &str| {
            evs.push(SenderEvent {
                external_id: Some(format!("{kind}{i}")),
                kind: kind.into(),
                campaign_id: Some("c1".into()),
                email: Some(format!("p{i}@acme{i}.com")),
                mailbox: Some("ana@getfernway.com".into()),
                step: Some(1.),
                variant: None,
                at: (now - chrono::Duration::hours(5))
                    .to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
                payload: json!({}),
            });
        };
        e("sent");
        if i % 5 == 0 {
            e("bounce");
        }
    }
    events::record_events(&w.db, &w.co, "instantly", &evs)
        .await
        .expect("events");
    let pauses = || w.hits(|r| r.url.path().ends_with("/campaigns/c1/pause"));
    rules::evaluate(&w.db, &w.co, now).await.expect("rules");
    let first = pauses().await;
    assert!(first >= 1, "paused to protect the domain");
    let told: Option<(String, String)> = sqlx::query_as("select title, sub from needs_attention where company_id = $1::uuid and grp = 'needs' and urgent is not null")
        .bind(&w.co).fetch_optional(&w.db).await.expect("card");
    let card: String =
        sqlx::query_scalar("select id::text from outbound_cards where rule = 'bounce_stop'")
            .fetch_one(&w.db)
            .await
            .expect("card");
    rules::act_on_card(&w.db, &w.co, &card, "undo")
        .await
        .expect("resume");
    rules::evaluate(&w.db, &w.co, now + chrono::Duration::minutes(5))
        .await
        .expect("rules again");
    assert_eq!(
        pauses().await,
        first,
        "an old pause won over the person's resume"
    );
    let (title, sub) = told.expect("nobody was told about the pause");
    assert!(
        title.contains("paused") && sub.contains("bounced"),
        "{title} / {sub}"
    );
}
