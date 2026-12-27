//! Node `pipeline/e2e-abm-flow.ts` (HubSpot + Slack part) on a real Postgres, with HubSpot and Slack faked behind a
//! fake Composio: owners become the reps, each account gets its owner, an open deal moves it to Opportunity, HubSpot
//! companies are suggestions before setup is done, the ABM card properties created once and both companies written,
//! the hand-off sent to the owner once even when a person saves mid-run (their save kept), nothing re-sent or
//! rewritten on the next run, a sales activity after the hand-off counts as accepted, the weekday rep email once a day
//! after the set time, and nothing called when no tool is connected.

use chrono::TimeZone;
use gtm_areas::abm_flow::{js, store, sync};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

struct Fake {
    activity: Arc<Mutex<Option<String>>>,
    slow_send: Arc<Mutex<bool>>,
}
fn param(b: &Value, name: &str) -> String {
    b["parameters"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["name"] == name)
        .and_then(|p| p["value"].as_str())
        .unwrap_or("")
        .to_owned()
}
impl Respond for Fake {
    fn respond(&self, req: &Request) -> ResponseTemplate {
        let b: Value = serde_json::from_slice(&req.body).expect("json");
        let ep = b["endpoint"].as_str().unwrap_or("");
        let m = b["method"].as_str().unwrap_or("");
        let ok = |data: Value| {
            ResponseTemplate::new(200).set_body_json(json!({ "status": 200, "data": data }))
        };
        if ep.ends_with("/crm/v3/owners") {
            return ok(
                json!({ "results": [{ "id": "1", "email": "dana@x.com", "firstName": "Dana", "lastName": "Olsen" }, { "id": "2", "email": "ivy@x.com", "firstName": "Ivy", "lastName": "King" }] }),
            );
        }
        if ep.ends_with("/crm/v3/objects/companies/search") {
            let mut beta = json!({ "domain": "www.beta.com", "hubspot_owner_id": "1" });
            if let Some(a) = self.activity.lock().expect("lock").clone() {
                beta["hs_last_sales_activity_timestamp"] = json!(a);
            }
            return ok(
                json!({ "results": [{ "id": "c1", "properties": { "domain": "acme.com", "hubspot_owner_id": "2" } }, { "id": "c2", "properties": beta }] }),
            );
        }
        if ep.ends_with("/crm/v3/objects/deals") {
            return ok(json!({ "results": [
                { "id": "d1", "properties": { "amount": "50000", "hs_is_closed": "false", "createdate": "2026-11-01T10:00:00Z" }, "associations": { "companies": { "results": [{ "id": "c1", "type": "deal_to_company" }] } } },
                { "id": "d9", "properties": { "amount": "9", "hs_is_closed": "false" }, "associations": { "companies": { "results": [{ "id": "c99", "type": "deal_to_company" }] } } },
            ] }));
        }
        if ep.ends_with("/crm/v3/objects/companies") && m == "GET" {
            return ok(
                json!({ "results": [{ "id": "c7", "properties": { "name": "Gamma Ltd", "domain": "gamma.io", "numberofemployees": "120", "industry": "COMPUTER_SOFTWARE" } }] }),
            );
        }
        if ep.ends_with("/batch/create") || ep.ends_with("/batch/update") {
            return ok(json!({}));
        }
        if ep.ends_with("/users.lookupByEmail") {
            return ok(if param(&b, "email") == "dana@x.com" {
                json!({ "ok": true, "user": { "id": "U_DANA" } })
            } else {
                json!({ "ok": false, "error": "users_not_found" })
            });
        }
        if ep.ends_with("/chat.postMessage") {
            let r = ok(json!({ "ok": true }));
            return if *self.slow_send.lock().expect("lock") {
                r.set_delay(Duration::from_millis(700))
            } else {
                r
            };
        }
        ResponseTemplate::new(200).set_body_json(
            json!({ "status": 404, "data": { "message": format!("unexpected {m} {ep}") } }),
        )
    }
}

async fn calls(cx: &MockServer) -> Vec<Value> {
    cx.received_requests()
        .await
        .expect("requests")
        .into_iter()
        .map(|r| serde_json::from_slice::<Value>(&r.body).expect("json"))
        .collect()
}
fn is(c: &Value, tail: &str) -> bool {
    c["endpoint"].as_str().is_some_and(|e| e.ends_with(tail))
}
fn account(id: &str, name: &str, domain: &str, stage: &str, owner: &str) -> Value {
    json!({ "id": id, "name": name, "domain": domain, "stage": stage, "owner": owner, "priority": "1:many", "people": [], "history": [], "signals": [],
        "findings": [], "sales": [], "checks": [], "latest": "", "next": { "who": "marketing", "text": "Show them proof" } })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn hubspot_and_slack_through_connections() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let co = co.as_str();
    let cx = MockServer::start().await;
    let activity = Arc::new(Mutex::new(None));
    let slow = Arc::new(Mutex::new(false));
    Mock::given(wiremock::matchers::path("/api/v3/tools/execute/proxy"))
        .respond_with(Fake {
            activity: activity.clone(),
            slow_send: slow.clone(),
        })
        .mount(&cx)
        .await;
    gtm_connections::keys::save(&db, co, "ck_test")
        .await
        .expect("key");
    for (tool, acc) in [("hubspot", "ca_hub"), ("slack", "ca_slack")] {
        sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status) values ($1::uuid, $2, 'composio', $3, 'active')")
            .bind(co).bind(tool).bind(acc).execute(&db).await.expect("conn");
    }

    // Two accounts: Acme (Interested, no owner yet) and Beta (handed off to Dana an hour ago, not sent yet).
    let now = || gtm_areas::abm_linkedin::util::now_ms() as f64;
    let handed_at = js::iso(now() - 3_600_000.0);
    let mut doc = store::empty_flow("Ana R.");
    doc["plan"]["salesLead"] = json!("Sam K.");
    let mut beta = account("beta", "Beta", "beta.com", "sales", "Dana O.");
    beta["handoff"] = json!({ "at": handed_at, "to": "Dana O." });
    beta["history"] =
        json!([{ "to": "sales", "at": handed_at, "why": "Asked for a demo", "by": "Rules" }]);
    beta["next"] = json!({ "who": "sales", "text": "Book the first call" });
    doc["accounts"] = json!([account("acme", "Acme", "acme.com", "interested", "–"), beta]);
    doc["digest"] = json!({ "on": false, "zero": false, "time": "08:30" });
    assert_eq!(store::save(&db, co, &doc, 0).await.ok(), Some(1));
    assert!(
        store::save(&db, co, &doc, 0).await.is_err(),
        "an older version is refused"
    );

    let li = gtm_areas::abm_linkedin::Li::from_env(db.clone());
    let mail = gtm_areas::abm_flow::mail::Mail::from_env(db.clone());
    let files = gtm_files::Store::from_env();
    let base = cx.uri();
    let w = sync::Sync {
        li: &li,
        mail: &mail,
        store: &files,
        composio: &base,
        outside: &gtm_areas::abm_flow::outside::Live::from_env(db.clone()),
        signals: &gtm_areas::abm_flow::signals::LiveIo::from_env(db.clone()),
        blocks: &gtm_areas::abm_flow::blocks::LiveBlocks::from_env(db.clone()),
    };

    // A person switched on "Update HubSpot without asking" (without it; see sends_once.rs).
    gtm_db::effects::set_rule(&db, co, gtm_areas::sent::CRM_RULE, true, None)
        .await
        .expect("the standing yes");

    // A person saves while the hand-off is going out: the run retries and still sends once, keeping their save.
    *slow.lock().expect("lock") = true;
    let person = async {
        for _ in 0..100 {
            if calls(&cx).await.iter().any(|c| is(c, "/chat.postMessage")) {
                let (mut d, v) = store::load(&db, co).await.expect("load");
                d["plan"]["goal"]["opps"] = json!(7);
                store::save(&db, co, &d, v).await.expect("person saves");
                return true;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        false
    };
    let (r, saved) = tokio::join!(w.sync_company(co), person);
    r.expect("sync");
    assert!(saved, "the person saved mid-run");
    *slow.lock().expect("lock") = false;
    let (d, _) = store::load(&db, co).await.expect("load");
    assert_eq!(d["plan"]["reps"], json!(["Dana O.", "Ivy K."]));
    let acme = &d["accounts"][0];
    assert_eq!(acme["owner"], "Ivy K.");
    assert_eq!(acme["stage"], "opportunity");
    let last = acme["history"]
        .as_array()
        .and_then(|h| h.last())
        .expect("moved");
    assert_eq!(last["by"], "HubSpot");
    assert_eq!(last["why"], "Deal opened in HubSpot · $50k");
    assert_eq!(acme["deal"]["amount"], json!(50000.0));
    assert_eq!(d["plan"]["goal"]["opps"], 7, "the person's save is kept");
    assert!(
        d["team"]
            .as_array()
            .expect("team")
            .iter()
            .any(|m| m["email"] == "ivy@x.com" && m["role"] == "Rep")
    );
    let g = d["finds"]
        .as_array()
        .expect("finds")
        .iter()
        .find(|f| f["domain"] == "gamma.io")
        .expect("HubSpot companies are suggestions before setup is done");
    assert_eq!(
        (&g["tab"], &g["employees"], &g["industry"], &g["name"]),
        (
            &json!("hubspot"),
            &json!(120.0),
            &json!("Computer software"),
            &json!("Gamma Ltd")
        )
    );

    // The ABM card: properties created once, both companies written.
    let c = calls(&cx).await;
    assert_eq!(
        c.iter()
            .filter(|c| is(c, "/properties/companies/batch/create"))
            .count(),
        1
    );
    let created = c.iter().find(|c| is(c, "/batch/create")).expect("props");
    assert_eq!(created["body"]["inputs"][0]["name"], "abm_stage");
    assert_eq!(
        created["body"]["inputs"][0]["groupName"],
        "companyinformation"
    );
    assert_eq!(
        created["body"]["inputs"][0]["options"][4]["label"],
        "Opportunity"
    );
    let up: Vec<&Value> = c
        .iter()
        .filter(|c| is(c, "/companies/batch/update"))
        .collect();
    assert_eq!(up.len(), 1, "written once though the run was retried");
    let mut ids: Vec<&str> = up[0]["body"]["inputs"]
        .as_array()
        .expect("inputs")
        .iter()
        .filter_map(|x| x["id"].as_str())
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, ["c1", "c2"]);
    let acme_card = &up[0]["body"]["inputs"]
        .as_array()
        .expect("inputs")
        .iter()
        .find(|x| x["id"] == "c1")
        .expect("c1")["properties"];
    assert_eq!(
        acme_card,
        &json!({ "abm_stage": "opportunity", "abm_priority": "1_many", "abm_why": "Deal opened in HubSpot · $50k", "abm_next": "Marketing: Show them proof" })
    );

    // The hand-off went to Dana in Slack once, with the brief.
    let sends: Vec<&Value> = c.iter().filter(|c| is(c, "/chat.postMessage")).collect();
    assert_eq!(sends.len(), 1, "sent {} times", sends.len());
    assert_eq!(sends[0]["body"]["channel"], "U_DANA");
    let text = sends[0]["body"]["markdown_text"].as_str().expect("text");
    assert!(text.starts_with("*Beta* is ready for sales · Sales working\n*Why now:* Asked for a demo\n*Buying group:* No buying group yet\n*Next:* Book the first call"), "{text}");
    let beta = &d["accounts"][1];
    assert!(beta["handoff"]["sent"].is_string());
    let log = d["sync"]["log"].as_array().expect("log");
    assert!(
        log.iter().any(|x| x["ok"] == true
            && x["tool"] == "slack"
            && x["text"] == "Slack: Beta handed off to Dana O."),
        "{log:?}"
    );
    assert!(
        log.iter().any(|x| x["tool"] == "hubspot"
            && x["text"] == "HubSpot read: 2 owners · 2 of 2 accounts found · 1 deals · 1 moved"),
        "{log:?}"
    );
    assert!(
        log.iter()
            .any(|x| x["text"] == "HubSpot: 1 company added to Setup › Find accounts")
    );

    // The next run: nothing re-sent, unchanged companies not rewritten.
    let before = calls(&cx).await.len();
    w.sync_company_with(
        co,
        sync::Opts {
            hubspot: true,
            now_ms: None,
        },
    )
    .await
    .expect("sync 2");
    let c = calls(&cx).await.split_off(before);
    assert!(!c.is_empty(), "HubSpot was read again");
    assert_eq!(
        c.iter()
            .filter(|c| is(c, "/chat.postMessage")
                || is(c, "/batch/create")
                || is(c, "/batch/update"))
            .count(),
        0
    );

    // A sales activity after the hand-off counts as accepted.
    let act = js::iso(now());
    *activity.lock().expect("lock") = Some(act.clone());
    w.sync_company_with(
        co,
        sync::Opts {
            hubspot: true,
            now_ms: None,
        },
    )
    .await
    .expect("sync 3");
    let (d, v) = store::load(&db, co).await.expect("load");
    assert_eq!(d["accounts"][1]["handoff"]["accepted"], json!(act));
    assert_eq!(
        d["accounts"][1]["sales"][0]["text"],
        "Sales activity in HubSpot · Dana O."
    );

    // The daily rep email: once a day, weekdays after the set time.
    let mut d = d;
    d["digest"] = json!({ "on": true, "zero": true, "time": "08:30" });
    store::save(&db, co, &d, v).await.expect("save");
    let at = |day: u32, h: u32| {
        chrono::Local
            .with_ymd_and_hms(2026, 11, day, h, 0, 0)
            .single()
            .expect("time")
            .timestamp_millis() as f64
    };
    let before = calls(&cx).await.len();
    for t in [at(4, 8), at(4, 9), at(4, 11)] {
        w.sync_company_with(
            co,
            sync::Opts {
                hubspot: false,
                now_ms: Some(t),
            },
        )
        .await
        .expect("digest run");
    }
    let c = calls(&cx).await.split_off(before);
    let to_dana: Vec<&Value> = c
        .iter()
        .filter(|c| is(c, "/chat.postMessage") && c["body"]["channel"] == "U_DANA")
        .collect();
    assert_eq!(to_dana.len(), 1, "{c:?}");
    assert_eq!(
        to_dana[0]["body"]["markdown_text"],
        "Good morning, Dana. Nothing is hot today."
    );
    let (d, _) = store::load(&db, co).await.expect("load");
    assert!(
        d["sync"]["log"]
            .as_array()
            .expect("log")
            .iter()
            .any(|x| x["ok"] == false
                && x["text"] == "Slack: no daily email for Ivy K.: not found in Slack by email")
    );
    let before = calls(&cx).await.len();
    w.sync_company_with(
        co,
        sync::Opts {
            hubspot: false,
            now_ms: Some(at(7, 9)),
        },
    )
    .await
    .expect("saturday");
    assert_eq!(calls(&cx).await.len(), before, "nothing on a Saturday");

    // No tool connected → nothing called.
    sqlx::query("update connections set status = 'error' where company_id = $1::uuid")
        .bind(co)
        .execute(&db)
        .await
        .expect("off");
    let before = calls(&cx).await.len();
    w.sync_company_with(
        co,
        sync::Opts {
            hubspot: true,
            now_ms: None,
        },
    )
    .await
    .expect("sync off");
    assert_eq!(calls(&cx).await.len(), before);
}
