//! Node `pipeline/e2e-abm-plays-live.ts` on a real Postgres, every outside call faked, through the flow worker's
//! whole run: Find people (cost held per role, settled), Research, the Brief written by the AI and waiting for a yes,
//! nothing again on a second run, Tell the rep queued once approved; a Page started for the account then its own
//! link; Emails written per person, waiting for a campaign, then pushed once into the picked Smartlead campaign.

use gtm_areas::abm_flow::blocks::{Blocks, Pushed};
use gtm_areas::abm_flow::outside::Outside;
use gtm_areas::abm_flow::signals::{Io, JobCheck};
use gtm_areas::abm_flow::{engine, run, store, sync};
use gtm_areas::write::BoxFut;
use serde_json::{Value, json};
use std::sync::Mutex;

#[derive(Default)]
struct Fake {
    held: Mutex<Vec<String>>,
    settled: Mutex<Vec<f64>>,
    searched: Mutex<Vec<String>>,
    reports: Mutex<usize>,
    pushed: Mutex<Vec<(String, String, Vec<Value>)>>,
    started: Mutex<Vec<String>>,
    approved: Mutex<bool>,
    pages: Mutex<Vec<Value>>,
}
type Fut<'a, T> = BoxFut<'a, T>;
impl Blocks for Fake {
    fn search<'a>(
        &'a self,
        _: &'a str,
        domain: &'a str,
        title: &'a str,
        _: &'a str,
        _: Option<&'a str>,
    ) -> Fut<'a, Result<(Vec<Value>, f64), String>> {
        Box::pin(async move {
            self.searched
                .lock()
                .expect("lock")
                .push(format!("{domain}:{title}"));
            let first = title.split(' ').next().unwrap_or("");
            Ok((
                vec![
                    json!({ "name": format!("Pat {first}"), "title": title, "linkedin_url": "https://linkedin.com/in/x" }),
                ],
                0.004,
            ))
        })
    }
    fn hold<'a>(&'a self, _: &'a str, r: &'a str) -> Fut<'a, Result<String, String>> {
        Box::pin(async move {
            let mut h = self.held.lock().expect("lock");
            h.push(r.to_owned());
            Ok(format!("h{}", h.len()))
        })
    }
    fn settle<'a>(&'a self, _: &'a str, usd: f64) -> Fut<'a, ()> {
        Box::pin(async move { self.settled.lock().expect("lock").push(usd) })
    }
    fn refund<'a>(&'a self, _: &'a str) -> Fut<'a, ()> {
        Box::pin(async {})
    }
    fn writer_ready<'a>(&'a self, _: &'a str) -> Fut<'a, bool> {
        Box::pin(async { true })
    }
    fn write<'a>(
        &'a self,
        _: &'a str,
        prompt: &'a str,
        _: Value,
    ) -> Fut<'a, Result<String, String>> {
        Box::pin(async move {
            Ok(if prompt.starts_with("Write a short brief") {
                "Why now: hiring a contracts manager.\nWho: Pat Head.\nOpen with: renewals.\nDon't: pricing.".into()
            } else {
                "post".into()
            })
        })
    }
    fn write_email<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: Value,
    ) -> Fut<'a, Result<(String, String), String>> {
        Box::pin(async {
            Ok((
                "Nova and renewals".into(),
                "Ana, saw the contracts manager post. Worth a look?".into(),
            ))
        })
    }
    fn push<'a>(
        &'a self,
        _: &'a str,
        app: &'a str,
        campaign: &'a str,
        leads: Vec<Value>,
    ) -> Fut<'a, Result<Pushed, String>> {
        Box::pin(async move {
            let n = leads.len();
            self.pushed
                .lock()
                .expect("lock")
                .push((app.to_owned(), campaign.to_owned(), leads));
            Ok(Some((n, vec![])))
        })
    }
    fn pages<'a>(&'a self, _: &'a str) -> Fut<'a, Vec<Value>> {
        Box::pin(async move { self.pages.lock().expect("lock").clone() })
    }
    fn start_page<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        account: &'a str,
    ) -> Fut<'a, Result<(), String>> {
        Box::pin(async move {
            self.started.lock().expect("lock").push(account.to_owned());
            Ok(())
        })
    }
    fn versions<'a>(&'a self, _: &'a str, _: &'a str) -> Fut<'a, Vec<Value>> {
        Box::pin(async move {
            let ok = *self.approved.lock().expect("lock");
            vec![json!({ "accountId": "glow", "status": if ok { "approved" } else { "draft" } })]
        })
    }
    fn link<'a>(&'a self, _: &'a str, _: &'a str, account: &'a str) -> Fut<'a, Option<String>> {
        Box::pin(async move { Some(format!("https://go.fernway.io/renewals?a={account}")) })
    }
}
impl Outside for Fake {
    fn icp<'a>(&'a self, _: &'a str) -> Fut<'a, Value> {
        Box::pin(async { Value::Null })
    }
    fn search<'a>(
        &'a self,
        _: &'a str,
        _: &'a Value,
    ) -> Fut<'a, Result<(Vec<Value>, f64), String>> {
        Box::pin(async { Ok((vec![], 0.0)) })
    }
    fn facts<'a>(&'a self, _: &'a str, row: Value) -> Fut<'a, (Value, f64)> {
        Box::pin(async move { (row, 0.0) })
    }
    fn judge<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: Value,
    ) -> Fut<'a, Result<(f64, String, f64), String>> {
        Box::pin(async { Err("not used".into()) })
    }
    fn charge<'a>(&'a self, _: &'a str, _: f64, _: &'a str) -> Fut<'a, ()> {
        Box::pin(async {})
    }
    fn report<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: &'a str,
        _: f64,
    ) -> Fut<'a, Result<(Value, f64), String>> {
        Box::pin(async move {
            *self.reports.lock().expect("lock") += 1;
            Ok((
                json!({ "length": "full", "summary": "Acme is hiring", "business": { "text": "" }, "motion": { "text": "" }, "signals": [{ "text": "Hiring a contracts manager", "hiring": true }], "gaps": { "text": "" } }),
                0.02,
            ))
        })
    }
    fn writer_ready<'a>(&'a self, _: &'a str) -> Fut<'a, bool> {
        Box::pin(async { false })
    }
    fn write<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: Value,
    ) -> Fut<'a, Result<String, Option<String>>> {
        Box::pin(async { Err(None) })
    }
}
impl Io for Fake {
    fn posts<'a>(&'a self, _: &'a str, _: &'a str) -> Fut<'a, Result<(Vec<Value>, f64), String>> {
        Box::pin(async { Ok((vec![], 0.0)) })
    }
    fn engagers<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
    ) -> Fut<'a, Result<(Vec<Value>, f64), String>> {
        Box::pin(async { Ok((vec![], 0.0)) })
    }
    fn jobs<'a>(&'a self, _: &'a str, _: &'a str) -> Fut<'a, Result<(Vec<Value>, f64), String>> {
        Box::pin(async { Ok((vec![], 0.0)) })
    }
    fn judge<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: &'a Value,
    ) -> Fut<'a, Result<(Value, f64), String>> {
        Box::pin(async { Ok((json!({}), 0.0)) })
    }
    fn g2<'a>(&'a self, _: &'a str, _: &'a str, _: &'a str) -> Fut<'a, Result<Vec<Value>, String>> {
        Box::pin(async { Ok(vec![]) })
    }
    fn list<'a>(&'a self, _: &'a str, _: &'a str) -> Fut<'a, Result<(Vec<Value>, f64), String>> {
        Box::pin(async { Ok((vec![], 0.0)) })
    }
    fn job_check<'a>(&'a self, _: &'a str, _: &'a Value) -> Fut<'a, Result<JobCheck, String>> {
        Box::pin(async { Ok((false, None, 0.0)) })
    }
    fn replying<'a>(&'a self, _: &'a str, _: &'a str) -> Fut<'a, bool> {
        Box::pin(async { false })
    }
    fn hold<'a>(&'a self, _: &'a str, _: &'a str, _: &'a str) -> Fut<'a, Result<String, String>> {
        Box::pin(async { Ok("h".into()) })
    }
    fn settle<'a>(&'a self, _: &'a str, _: f64) -> Fut<'a, ()> {
        Box::pin(async {})
    }
    fn refund<'a>(&'a self, _: &'a str) -> Fut<'a, ()> {
        Box::pin(async {})
    }
    fn secret<'a>(&'a self, _: &'a str, _: &'a str) -> Fut<'a, Option<String>> {
        Box::pin(async { None })
    }
    fn pages<'a>(&'a self, _: &'a str) -> Fut<'a, Vec<Value>> {
        Box::pin(async { vec![] })
    }
}

fn account(id: &str, name: &str, domain: &str) -> Value {
    json!({ "id": id, "name": name, "domain": domain, "stage": "aware", "owner": "Dana O.", "people": [], "signals": [], "findings": [], "history": [],
        "sales": [], "checks": [], "notes": [], "latest": "", "next": { "who": "marketing", "text": "Show them proof" } })
}
fn node(id: &str, tpl: &str) -> Value {
    json!({ "id": id, "kind": "do", "x": 0, "y": 0, "tpl": tpl })
}
/// A document with one account in Aware and one play on with this graph, live.
fn flow(acc: Value, nodes: Vec<Value>) -> Value {
    let mut d = store::empty_flow("Ana R.");
    d["accounts"] = json!([acc]);
    d["setup"]["done"] = json!(true);
    d["rules"] = engine::default_rules();
    d["asks"] = json!([]);
    d["tells"] = json!([]);
    d["mail"] = json!([]);
    d["team"] = json!([{ "id": "m1", "name": "Dana O.", "title": "AE", "role": "Rep", "email": "dana@x.com" }]);
    let mut all = vec![
        json!({ "id": "start", "kind": "start", "x": 0, "y": 0, "start": { "stage": true, "picked": [], "only": "all", "leaveDays": 45 } }),
    ];
    all.extend(nodes);
    let edges: Vec<Value> = all
        .windows(2)
        .enumerate()
        .map(|(i, w)| json!({ "id": format!("e{i}"), "from": w[0]["id"], "to": w[1]["id"] }))
        .collect();
    d["plays"] = json!([{ "id": "play-aware", "name": "Show them proof", "stage": "aware", "stops": "", "on": true, "steps": [], "cells": {}, "version": 4, "flow": [],
        "graph": { "nodes": all, "edges": edges } }]);
    let mut ids = run::random_ids();
    run::go_live(
        &mut d,
        0,
        true,
        gtm_areas::abm_linkedin::util::now_ms(),
        &mut ids,
    );
    d
}

#[tokio::test]
async fn play_blocks_do_real_work() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let f = Fake::default();
    let li = gtm_areas::abm_linkedin::Li::from_env(db.clone());
    let mail = gtm_areas::abm_flow::mail::Mail::from_env(db.clone());
    let files = gtm_files::Store::from_env();
    let w = sync::Sync {
        li: &li,
        mail: &mail,
        store: &files,
        composio: "http://127.0.0.1:9",
        outside: &f,
        signals: &f,
        blocks: &f,
    };

    // One account in Aware with no buying group: find people, research, a brief, tell the rep.
    let co = "co_plays_live";
    // A report from this morning: the scheduled check isn't due, so only the play's research step asks for one.
    let mut acme = account("acme", "Acme", "acme.com");
    acme["report"] = json!({ "at": gtm_areas::abm_flow::js::iso(gtm_areas::abm_linkedin::util::now_ms() as f64), "summary": "Older", "signals": [],
        "business": { "text": "" }, "motion": { "text": "" }, "gaps": { "text": "" } });
    let d = flow(
        acme,
        vec![
            node("people", "people"),
            node("research", "research"),
            node("brief", "brief"),
            node("tell", "tell"),
        ],
    );
    store::save(&db, co, &d, 0).await.expect("save");
    w.sync_company(co).await.expect("run");
    let (d, _) = store::load(&db, co).await.expect("load");
    let a = &d["accounts"][0];
    assert_eq!(
        d["plays"][0]["runs"][0]["status"], "yes",
        "waits for the brief's yes: {}",
        d["plays"][0]["runs"][0]
    );
    let people = a["people"].as_array().expect("people");
    assert!(people.len() >= 3, "people added: {}", people.len());
    assert!(
        people
            .iter()
            .all(|p| p["role"].is_string() && p["source"] == "Search")
    );
    assert_eq!(f.held.lock().expect("lock").len(), 3);
    assert_eq!(*f.settled.lock().expect("lock"), [0.004, 0.004, 0.004]);
    assert!(
        f.searched
            .lock()
            .expect("lock")
            .iter()
            .all(|s| s.starts_with("acme.com:"))
    );
    assert!(a["peopleAsked"].is_null());
    assert!(a["findings"].as_array().expect("f").iter().any(|f| {
        f["title"]
            .as_str()
            .is_some_and(|t| t.starts_with("Found Pat"))
    }));
    assert_eq!(*f.reports.lock().expect("lock"), 1);
    assert_eq!(a["report"]["summary"], "Acme is hiring");
    assert!(a["checkAsked"].is_null());
    let k = &d["asks"][0];
    assert_eq!(k["status"], "waiting");
    assert!(k["text"].as_str().is_some_and(|t| t.starts_with("Why now")));
    assert_eq!(d["plays"][0]["cells"]["acme"]["brief"]["state"], "wait");

    // A second run doesn't search, research or write again.
    w.sync_company(co).await.expect("run 2");
    assert_eq!(f.held.lock().expect("lock").len(), 3);
    assert_eq!(*f.reports.lock().expect("lock"), 1);

    // Approve the brief → the run moves on and Tell the rep queues a message for Slack.
    let (mut d, v) = store::load(&db, co).await.expect("load");
    d["asks"][0]["status"] = json!("approved");
    store::save(&db, co, &d, v).await.expect("save");
    w.sync_company(co).await.expect("run 3");
    let (d, _) = store::load(&db, co).await.expect("load");
    assert_eq!(d["plays"][0]["runs"][0]["status"], "done");
    assert_eq!(
        d["tells"]
            .as_array()
            .expect("tells")
            .iter()
            .filter(|t| t["sent"].is_null())
            .count(),
        1,
        "the play's tell waits for Slack"
    );

    // Page: no page yet → it waits and says so; a live page → the account's version started, then its own link.
    let co2 = "co_plays_page";
    let d = flow(
        account("glow", "Glow", "glow.io"),
        vec![node("page", "page")],
    );
    store::save(&db, co2, &d, 0).await.expect("save");
    w.sync_company(co2).await.expect("run");
    let (d, _) = store::load(&db, co2).await.expect("load");
    let k = d["asks"]
        .as_array()
        .expect("asks")
        .iter()
        .find(|x| x["kind"] == "page")
        .expect("page ask")
        .clone();
    assert_eq!(k["status"], "writing");
    assert!(
        k["note"]
            .as_str()
            .is_some_and(|n| n.starts_with("Make a page"))
    );
    *f.pages.lock().expect("lock") =
        vec![json!({ "id": "lp1", "status": "live", "name": "Renewals" })];
    w.sync_company(co2).await.expect("run");
    let (d, _) = store::load(&db, co2).await.expect("load");
    assert_eq!(*f.started.lock().expect("lock"), ["glow"]);
    let k = d["asks"]
        .as_array()
        .expect("asks")
        .iter()
        .find(|x| x["kind"] == "page")
        .expect("page ask")
        .clone();
    assert_eq!(
        (&k["status"], &k["note"]),
        (&json!("waiting"), &json!("Approve it in Pages › Renewals"))
    );
    assert_eq!(
        d["plays"][0]["cells"]["glow"][k["stepKey"].as_str().expect("step")]["v"],
        "Waiting for you"
    );
    *f.approved.lock().expect("lock") = true;
    w.sync_company(co2).await.expect("run");
    w.sync_company(co2).await.expect("run");
    let (d, _) = store::load(&db, co2).await.expect("load");
    let r = &d["plays"][0]["runs"][0];
    assert_eq!(r["status"], "done", "{r}");
    assert!(
        r["steps"]
            .as_array()
            .expect("steps")
            .iter()
            .any(|x| x["out"]
                .as_str()
                .is_some_and(|o| o.contains("go.fernway.io"))),
        "{r}"
    );

    // Email: one per person; no campaign → it waits and says so; then pushed once into the picked campaign.
    let co3 = "co_plays_email";
    let mut acc = account("nova", "Nova", "nova.com");
    acc["people"] = json!([{ "id": "p1", "name": "Ana Champ", "title": "Head of Ops", "role": "Champion", "source": "x", "email": "ana@nova.com", "engagement": "none" }]);
    let mut em = node("em", "email");
    em["email"] = json!({ "roles": ["Champion"], "angle": "" });
    let d = flow(acc, vec![em]);
    store::save(&db, co3, &d, 0).await.expect("save");
    w.sync_company(co3).await.expect("run");
    let (mut d, v) = store::load(&db, co3).await.expect("load");
    let i = d["asks"]
        .as_array()
        .expect("asks")
        .iter()
        .position(|x| x["kind"] == "email")
        .expect("email ask");
    assert_eq!(
        (&d["asks"][i]["status"], &d["asks"][i]["subject"]),
        (&json!("waiting"), &json!("Nova and renewals"))
    );
    assert!(
        d["asks"][i]["checked"].is_string(),
        "both checks ran before writing"
    );
    d["asks"][i]["status"] = json!("approved");
    store::save(&db, co3, &d, v).await.expect("save");
    w.sync_company(co3).await.expect("run");
    let (mut d, v) = store::load(&db, co3).await.expect("load");
    assert!(f.pushed.lock().expect("lock").is_empty());
    assert!(
        d["asks"][i]["note"]
            .as_str()
            .is_some_and(|n| n.contains("pick the campaign"))
    );
    d["setup"]["emailCampaign"] = json!({ "id": "camp1", "name": "ABM 1:1", "app": "smartlead" });
    store::save(&db, co3, &d, v).await.expect("save");
    w.sync_company(co3).await.expect("run");
    let (d, _) = store::load(&db, co3).await.expect("load");
    assert!(d["asks"][i]["sentAt"].is_string());
    assert!(d["asks"][i]["note"].is_null());
    {
        let p = f.pushed.lock().expect("lock");
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].0.as_str(), p[0].1.as_str()), ("smartlead", "camp1"));
        assert_eq!(
            (&p[0].2[0]["email"], &p[0].2[0]["custom"]["subject"]),
            (&json!("ana@nova.com"), &json!("Nova and renewals"))
        );
        assert_eq!(p[0].2[0]["first_name"], "Ana");
        assert_eq!(p[0].2[0]["last_name"], "Champ");
    }
    assert_eq!(
        d["accounts"][0]["notes"][0]["text"],
        "Email to Ana Champ added to “ABM 1:1” in Smartlead"
    );
    assert_eq!(d["plays"][0]["runs"][0]["status"], "done");
    w.sync_company(co3).await.expect("run");
    assert_eq!(f.pushed.lock().expect("lock").len(), 1, "sent once");

    // The company's older account plays move onto the canvas once: the live one runs on, the paused one comes paused,
    // and its history comes over as past runs.
    let co4 = "co_plays_move";
    let mut d = store::empty_flow("Ana R.");
    d["setup"]["done"] = json!(true);
    d["rules"] = engine::default_rules();
    d["plays"] = json!([]);
    d["accounts"] = json!([account("acme", "Acme", "acme.com")]);
    store::save(&db, co4, &d, 0).await.expect("save");
    sqlx::query("insert into abm_play_defs (id, company_id, name, template, legacy, status, draft, version) values ('ap1', $1, 'Tier 1 visits pricing', 'tier1_pricing', 'pricing', 'live', '{}'::jsonb, 1), ('ap2', $1, 'Old paused one', 'gone_quiet', null, 'paused', '{}'::jsonb, 1)")
        .bind(co4).execute(&db).await.expect("defs");
    sqlx::query("insert into abm_accounts (id, company_id, domain, name) values ('oa1', $1, 'www.acme.com', 'ACME Inc')").bind(co4).execute(&db).await.expect("acc");
    sqlx::query("insert into abm_enrolments (id, company_id, play_id, version, batch, account_id, status, started_at, updated_at) values ('en1', $1, 'ap1', 1, 'b1', 'oa1', 'waiting', now() - interval '2 days', now() - interval '1 day')")
        .bind(co4).execute(&db).await.expect("en");
    sqlx::query("insert into abm_runs (id, company_id, play, account_id, outcome, reason, enrolment_id, at) values ('r1', $1, 'ap1', 'oa1', 'drafted', '', 'en1', now() - interval '2 days')")
        .bind(co4).execute(&db).await.expect("run");
    let made =
        gtm_areas::abm_flow::older::move_legacy(&db, co4, gtm_areas::abm_linkedin::util::now_ms())
            .await
            .expect("move");
    assert_eq!(made, 2, "the live one and the paused one too");
    let (d, _) = store::load(&db, co4).await.expect("load");
    let plays = d["plays"].as_array().expect("plays");
    let moved = plays.iter().find(|x| x["id"] == "play-ap1").expect("moved");
    assert!(
        moved["on"] == true && moved["version"] == 1 && moved["liveAt"].is_string(),
        "{moved}"
    );
    assert!(d["legacyMoved"].is_string());
    assert!(
        plays
            .iter()
            .any(|x| x["id"] == "play-ap2" && x["on"] == false),
        "a paused older play comes over paused"
    );
    let past = &moved["past"][0];
    assert_eq!(
        (&past["accountId"], &past["status"], &past["before"]),
        (&json!("acme"), &json!("stopped"), &json!(true)),
        "{past}"
    );
    assert_eq!(past["note"], "Before the move · ended when the play moved");
    assert_eq!(past["steps"][0]["label"], "Email drafted");
    let st: String = sqlx::query_scalar("select status from abm_play_defs where id = 'ap1'")
        .fetch_one(&db)
        .await
        .expect("st");
    assert_eq!(st, "paused");
    let en: String = sqlx::query_scalar("select status from abm_enrolments where id = 'en1'")
        .fetch_one(&db)
        .await
        .expect("en");
    assert_eq!(en, "stopped");
    assert_eq!(
        gtm_areas::abm_flow::older::move_legacy(&db, co4, gtm_areas::abm_linkedin::util::now_ms())
            .await
            .expect("move"),
        0,
        "only once"
    );
}
