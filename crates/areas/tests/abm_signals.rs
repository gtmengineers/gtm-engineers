//! Node `pipeline/abm-flow/signal-plays.check.ts` on a real Postgres with the outside faked: a reader runs only while
//! a play started by it is on; engaged (your and competitors' pages, people at your accounts with a buying role);
//! a new team from job posts (weekly per account); G2 on the customer's own key; an event list matched to accounts
//! (the play starts in the 30 days before); the engaged play emails the person behind the signal; the two checks
//! before writing (someone who left, a live reply thread, an open deal), each person checked once in 30 days.

use gtm_areas::abm_flow::signals::{self as S, Io};
use gtm_areas::abm_flow::{engine, graph, js, run, store};
use gtm_areas::write::BoxFut;
use serde_json::{Value, json};
use std::sync::Mutex;

#[derive(Default)]
struct Fake {
    holds: Mutex<Vec<String>>,
    checked: Mutex<usize>,
}
fn now() -> f64 {
    gtm_areas::abm_linkedin::util::now_ms() as f64
}
impl Io for Fake {
    fn posts<'a>(
        &'a self,
        _: &'a str,
        page: &'a str,
    ) -> BoxFut<'a, Result<(Vec<Value>, f64), String>> {
        Box::pin(async move {
            Ok((
                if page.contains("clauseworks") {
                    vec![
                        json!({ "id": "p1", "url": "https://linkedin.com/posts/p1", "text": "Renewals are where contracts go to die", "at": js::iso(now()) }),
                    ]
                } else {
                    vec![]
                },
                0.01,
            ))
        })
    }
    fn engagers<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
    ) -> BoxFut<'a, Result<(Vec<Value>, f64), String>> {
        Box::pin(async move {
            Ok((
                vec![
                    json!({ "name": "Maya Chen", "headline": "Head of Operations at Kestrel Dental", "profile_url": "https://www.linkedin.com/in/maya", "kind": "comment", "text": "We miss half our renewals" }),
                    json!({ "name": "Sam Ortiz", "headline": "Founder at Some Agency", "profile_url": "https://www.linkedin.com/in/sam", "kind": "reaction" }),
                ],
                0.01,
            ))
        })
    }
    fn jobs<'a>(
        &'a self,
        _: &'a str,
        domain: &'a str,
    ) -> BoxFut<'a, Result<(Vec<Value>, f64), String>> {
        Box::pin(async move {
            Ok((
                if domain == "orbitfreight.com" {
                    vec![
                        json!({ "title": "Operations Lead", "description": "Our first Operations hire: build the function from scratch.", "url": "https://jobs/1", "date": js::iso(now())[..10] }),
                        json!({ "title": "Driver", "description": "Drive trucks." }),
                    ]
                } else {
                    vec![]
                },
                0.02,
            ))
        })
    }
    fn judge<'a>(
        &'a self,
        _: &'a str,
        state: &'a str,
        qs: &'a Value,
    ) -> BoxFut<'a, Result<(Value, f64), String>> {
        Box::pin(async move {
            let mut a = serde_json::Map::new();
            for k in qs.as_object().expect("questions").keys() {
                let v = if k.starts_with("role") {
                    json!({ "choice": "champion" })
                } else if k.starts_with("new") {
                    json!({ "noul": if k == "new0" && state.contains("first Operations") { 0.9 } else { 0.1 } })
                } else if k.starts_with("to") {
                    json!({ "choice": "coo" })
                } else {
                    json!({ "noul": 0.1 })
                };
                a.insert(k.clone(), v);
            }
            Ok((Value::Object(a), 0.0001))
        })
    }
    fn g2<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: &'a str,
    ) -> BoxFut<'a, Result<Vec<Value>, String>> {
        Box::pin(async move {
            Ok(vec![
                json!({ "domain": "orbitfreight.com", "company": "Orbit Freight", "what": "Compared Contract Management software", "at": js::iso(now()) }),
                json!({ "domain": "nobody.com", "company": "Nobody", "what": "Viewed", "at": js::iso(now()) }),
            ])
        })
    }
    fn list<'a>(&'a self, _: &'a str, _: &'a str) -> BoxFut<'a, Result<(Vec<Value>, f64), String>> {
        Box::pin(async move {
            Ok((
                vec![
                    json!({ "company": "Kestrel Dental" }),
                    json!({ "company": "Unrelated Co" }),
                ],
                0.02,
            ))
        })
    }
    fn job_check<'a>(
        &'a self,
        _: &'a str,
        p: &'a Value,
    ) -> BoxFut<'a, Result<(bool, Option<String>, f64), String>> {
        Box::pin(async move {
            *self.checked.lock().expect("lock") += 1;
            let lee = p["name"] == "Lee Park";
            Ok((lee, lee.then(|| "VP Ops at Larkfield".to_owned()), 0.075))
        })
    }
    fn replying<'a>(&'a self, _: &'a str, email: &'a str) -> BoxFut<'a, bool> {
        Box::pin(async move { email == "talking@orbitfreight.com" })
    }
    fn hold<'a>(
        &'a self,
        _: &'a str,
        key: &'a str,
        _: &'a str,
    ) -> BoxFut<'a, Result<String, String>> {
        Box::pin(async move {
            let mut h = self.holds.lock().expect("lock");
            h.push(key.to_owned());
            Ok(format!("h{}", h.len()))
        })
    }
    fn settle<'a>(&'a self, _: &'a str, _: f64) -> BoxFut<'a, ()> {
        Box::pin(async {})
    }
    fn refund<'a>(&'a self, _: &'a str) -> BoxFut<'a, ()> {
        Box::pin(async {})
    }
    fn secret<'a>(&'a self, _: &'a str, _: &'a str) -> BoxFut<'a, Option<String>> {
        Box::pin(async { Some("g2-key".into()) })
    }
    fn pages<'a>(&'a self, _: &'a str) -> BoxFut<'a, Vec<Value>> {
        Box::pin(async {
            vec![
                json!({ "url": "https://www.linkedin.com/company/fernway", "whose": "you" }),
                json!({ "url": "https://www.linkedin.com/company/clauseworks", "whose": "clauseworks.com" }),
            ]
        })
    }
}

fn acct(id: &str, name: &str, domain: &str) -> Value {
    json!({ "id": id, "name": name, "domain": domain, "stage": "target", "owner": "Dana O.", "people": [], "signals": [], "findings": [], "history": [],
        "sales": [], "checks": [], "latest": "", "next": { "who": "marketing", "text": "Warm them up" } })
}
async fn set_on(db: &sqlx::PgPool, co: &str, on: bool) {
    let (mut d, v) = store::load(db, co).await.expect("load");
    for p in d["plays"].as_array_mut().expect("plays") {
        p["on"] = json!(on);
    }
    store::save(db, co, &d, v).await.expect("save");
}

#[tokio::test]
async fn signal_plays_readers_and_checks() {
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
    sqlx::query("insert into competitor_watch (company_id, domain, sources) values ($1, 'clauseworks.com', $2)")
        .bind(co)
        .bind(json!({ "linkedin": { "url": "https://www.linkedin.com/company/clauseworks", "name": "Clauseworks" } }))
        .execute(&db)
        .await
        .expect("competitor");

    // The four ready-made plays, each started by its own trigger.
    let keys = ["engaged_post", "new_team", "g2_intent", "before_event"];
    let templates = graph::play_templates();
    let mut ids = run::random_ids();
    let mut doc = store::empty_flow("Ana R.");
    doc["accounts"] = json!([
        acct("kestrel", "Kestrel Dental", "kestreldental.com"),
        acct("orbit", "Orbit Freight", "orbitfreight.com")
    ]);
    doc["setup"]["done"] = json!(true);
    doc["rules"] = engine::default_rules();
    doc["asks"] = json!([]);
    doc["plays"] = json!(
        keys.iter()
            .map(|k| {
                let t = templates.iter().find(|t| t["key"] == *k).unwrap_or_else(|| panic!("{k}"));
                json!({ "id": format!("play-{k}"), "name": t["name"], "stage": t["stage"], "stops": "", "on": true, "steps": [], "cells": {}, "version": 1, "flow": [],
                    "graph": graph::graph_from_template(t, &mut ids) })
            })
            .collect::<Vec<_>>()
    );
    store::save(&db, co, &doc, 0).await.expect("save");

    let io = Fake::default();
    // Off plays read nothing.
    set_on(&db, co, false).await;
    S::collect(&db, &io, co, now()).await.expect("collect");
    assert!(
        io.holds.lock().expect("lock").is_empty(),
        "no play on: nothing read, nothing spent"
    );
    set_on(&db, co, true).await;

    // Engaged: the competitor's post, the person at a target account (role by Jev), the agency founder left out.
    assert_eq!(
        S::read_engaged(&db, &io, co, now()).await.expect("engaged"),
        1
    );
    let (d, _) = store::load(&db, co).await.expect("load");
    let k = &d["accounts"][0];
    let maya = k["people"]
        .as_array()
        .expect("people")
        .iter()
        .find(|p| p["name"] == "Maya Chen")
        .expect("maya")
        .clone();
    assert_eq!(
        (&maya["role"], &maya["source"]),
        (&json!("Champion"), &json!("LinkedIn engagement"))
    );
    assert_eq!(maya["linkedin"], "https://www.linkedin.com/in/maya");
    let eg = k["signals"]
        .as_array()
        .expect("s")
        .iter()
        .find(|s| s["tag"] == "engaged_post")
        .expect("signal");
    assert_eq!(eg["personId"], maya["id"]);
    assert_eq!(
        eg["what"],
        "Maya Chen commented on clauseworks.com's LinkedIn post: “Renewals are where contracts go to die” · said “We miss half our renewals”"
    );
    assert_eq!(k["findings"][0]["detail"], "linkedin.com");
    assert_eq!(
        d["signalRuns"]["engaged"]["note"],
        "2 pages read · 1 new at your accounts"
    );
    assert_eq!(
        S::read_engaged(&db, &io, co, now()).await.expect("again"),
        0,
        "the same comment never counts twice"
    );

    // Building a new team: Jev flags the first-hire post, not the driver.
    assert_eq!(S::read_jobs(&db, &io, co, now()).await.expect("jobs"), 1);
    let (d, _) = store::load(&db, co).await.expect("load");
    let o = &d["accounts"][1];
    let nt = o["signals"]
        .as_array()
        .expect("s")
        .iter()
        .find(|s| s["tag"] == "new_team")
        .expect("new team");
    assert_eq!(
        nt["what"],
        "Hiring: Operations Lead · a new team · reports to the COO"
    );
    assert_eq!(nt["id"], "nt-orbit-operations-lead");
    assert!(o["jobsRead"].is_string());
    assert_eq!(
        S::read_jobs(&db, &io, co, now()).await.expect("again"),
        0,
        "read again only after 7 days"
    );

    // G2 on the customer's own key: only accounts in the list.
    assert_eq!(S::read_g2(&db, &io, co, now()).await.expect("g2"), 1);
    let (d, _) = store::load(&db, co).await.expect("load");
    let g = d["accounts"][1]["signals"]
        .as_array()
        .expect("s")
        .iter()
        .find(|s| s["tag"] == "g2")
        .expect("g2")
        .clone();
    assert_eq!(g["what"], "G2: Compared Contract Management software");
    assert_eq!(
        d["signalRuns"]["g2"]["note"],
        "2 companies researching · 1 at your accounts"
    );

    // Before the event: a list read, matched, a signal with the date; the trigger fires within 30 days.
    let soon = js::iso(now() + 10.0 * 864e5)[..10].to_owned();
    let (mut e1, v) = store::load(&db, co).await.expect("load");
    e1["events"] = json!([{ "id": "ev1", "name": "Legal Ops Summit", "date": soon, "url": "https://summit.example/exhibitors", "matched": [], "loadAsked": js::iso(now()) }]);
    store::save(&db, co, &e1, v).await.expect("save");
    assert_eq!(
        S::read_events(&db, &io, co, now()).await.expect("events"),
        1
    );
    let (d, _) = store::load(&db, co).await.expect("load");
    assert_eq!(d["events"][0]["matched"], json!(["kestrel"]));
    assert_eq!(d["events"][0]["note"], "2 on the list · 1 of your accounts");
    assert!(d["events"][0]["loadAsked"].is_null());
    let kev = d["accounts"][0].clone();
    let es = kev["signals"]
        .as_array()
        .expect("s")
        .iter()
        .find(|s| s["tag"] == "event")
        .expect("event")
        .clone();
    assert_eq!(es["eventAt"], json!(soon));
    assert!(
        es["what"]
            .as_str()
            .is_some_and(|w| w.starts_with("On the list for Legal Ops Summit ("))
    );
    let rules = engine::default_rules();
    assert_eq!(graph::trigger("event", &rules, &kev, now()), Some(true));
    let mut later = kev.clone();
    for s in later["signals"].as_array_mut().expect("s") {
        if s["tag"] == "event" {
            s["eventAt"] = json!(js::iso(now() + 60.0 * 864e5));
        }
    }
    assert_eq!(
        graph::trigger("event", &rules, &later, now()),
        Some(false),
        "an event two months out waits"
    );
    assert_eq!(
        *io.holds.lock().expect("lock"),
        [
            "abm.engaged_read",
            "abm.engaged_read",
            "abm.job_posts_read",
            "abm.event_list"
        ]
    );

    // The engaged play's email goes to the person behind the signal, citing the post.
    let (mut d, _) = store::load(&db, co).await.expect("load");
    let mp = d["accounts"][0]["people"]
        .as_array_mut()
        .expect("p")
        .iter_mut()
        .find(|p| p["name"] == "Maya Chen")
        .expect("maya");
    mp["email"] = json!("maya@kestreldental.com");
    d["accounts"][0]["people"].as_array_mut().expect("p").push(json!({ "id": "lee", "name": "Lee Park", "title": "COO", "role": "Economic buyer", "source": "Search", "email": "lee@kestreldental.com", "engagement": "none" }));
    d["accounts"][1]["people"].as_array_mut().expect("p").push(json!({ "id": "tal", "name": "Tal Reyes", "title": "COO", "role": "Economic buyer", "source": "Search", "email": "talking@orbitfreight.com", "engagement": "none" }));
    let pi = d["plays"]
        .as_array()
        .expect("plays")
        .iter()
        .position(|p| p["id"] == "play-engaged_post")
        .expect("play");
    run::go_live(&mut d, pi, true, now() as i64, &mut ids);
    run::run_tick(&mut d, now() as i64, &mut ids);
    let asks: Vec<&Value> = d["asks"]
        .as_array()
        .expect("asks")
        .iter()
        .filter(|x| x["playId"] == "play-engaged_post")
        .collect();
    let ask = asks.first().expect("an ask");
    assert_eq!(ask["to"]["name"], "Maya Chen");
    assert!(
        ask["uses"]
            .as_array()
            .expect("uses")
            .iter()
            .any(|u| u.as_str().is_some_and(|u| u.contains("Renewals are where")))
    );
    assert!(
        !asks.iter().any(|x| x["to"]["name"] == "Lee Park"),
        "only the person who engaged"
    );

    // The two checks before writing.
    let t = js::iso(now());
    d["asks"] = json!([
        { "id": "a1", "playId": "x", "nodeId": "n", "accountId": "kestrel", "stepKey": "k", "kind": "email", "status": "writing", "at": t, "to": { "personId": maya["id"], "name": "Maya Chen", "email": "maya@kestreldental.com" } },
        { "id": "a2", "playId": "x", "nodeId": "n", "accountId": "kestrel", "stepKey": "k", "kind": "email", "status": "writing", "at": t, "to": { "personId": "lee", "name": "Lee Park", "email": "lee@kestreldental.com" } },
        { "id": "a3", "playId": "x", "nodeId": "n", "accountId": "orbit", "stepKey": "k", "kind": "email", "status": "writing", "at": t, "to": { "personId": "tal", "name": "Tal Reyes", "email": "talking@orbitfreight.com" } },
    ]);
    d["plays"].as_array_mut().expect("plays").push(json!({ "id": "x", "name": "x", "stage": "target", "stops": "", "on": false, "steps": [], "cells": {}, "version": 1, "flow": [] }));
    let (_, v) = store::load(&db, co).await.expect("load");
    store::save(&db, co, &d, v).await.expect("save");
    assert_eq!(S::check_asks(&db, &io, co, now()).await.expect("checks"), 2);
    let (d, _) = store::load(&db, co).await.expect("load");
    let by = |id: &str| {
        d["asks"]
            .as_array()
            .expect("asks")
            .iter()
            .find(|x| x["id"] == id)
            .expect("ask")
            .clone()
    };
    assert_eq!(by("a1")["status"], "writing");
    assert!(by("a1")["checked"].is_string());
    assert_eq!(
        (by("a2")["status"].clone(), by("a2")["note"].clone()),
        (
            json!("skipped"),
            json!("Left Kestrel Dental · now VP Ops at Larkfield")
        )
    );
    assert_eq!(by("a3")["status"], "skipped");
    assert_eq!(
        by("a3")["note"],
        "Already talking: they're in a live reply thread (see Replies)"
    );
    let lee = d["accounts"][0]["people"]
        .as_array()
        .expect("p")
        .iter()
        .find(|p| p["id"] == "lee")
        .expect("lee")
        .clone();
    assert_eq!(lee["left"], "VP Ops at Larkfield");
    let xp = d["plays"]
        .as_array()
        .expect("plays")
        .iter()
        .find(|p| p["id"] == "x")
        .expect("x")
        .clone();
    assert_eq!(
        xp["cells"]["kestrel"]["k"],
        json!({ "state": "off", "v": "Not sent", "s": "Left Kestrel Dental · now VP Ops at Larkfield" })
    );
    let before = *io.checked.lock().expect("lock");
    S::check_asks(&db, &io, co, now()).await.expect("again");
    assert_eq!(
        *io.checked.lock().expect("lock"),
        before,
        "checked once: not again"
    );
    let mut deal = d["accounts"][0].clone();
    deal["deal"] = json!({ "amount": 1, "opened": t });
    assert_eq!(
        S::already_talking(&io, co, &deal, "maya@kestreldental.com")
            .await
            .as_deref(),
        Some("Already talking: Kestrel Dental has an open deal")
    );
}

#[test]
fn headlines_names_and_g2_rows() {
    assert_eq!(
        S::split_headline("Head of Ops at Kestrel Dental · Speaker"),
        ("Head of Ops".into(), "Kestrel Dental".into())
    );
    assert_eq!(
        S::split_headline("CTO @ Orbit | Advisor"),
        ("CTO".into(), "Orbit".into())
    );
    assert_eq!(
        S::split_headline("Founder"),
        ("Founder".into(), String::new())
    );
    assert_eq!(S::norm("The Kestrel Dental Group, Inc."), "kestrel dental");
    let rows = S::g2_rows(
        &json!({ "data": [{ "attributes": { "company_domain": "https://www.orbitfreight.com/", "company_name": "Orbit", "activity_type": "Compared", "category_name": "CLM", "product_name": "Fernway", "occurred_at": "2026-12-01" } }, { "attributes": {} }] }),
        0.0,
    );
    assert_eq!(
        rows,
        vec![
            json!({ "domain": "orbitfreight.com", "company": "Orbit", "what": "Compared CLM on G2 (Fernway)", "at": "2026-12-01" })
        ]
    );
}
