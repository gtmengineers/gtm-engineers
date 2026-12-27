//! Node `pipeline/e2e-abm-flow.ts` (fits and research part) on a real Postgres with the outside faked as Node's
//! `useFake` did: accounts that fit are found from Who you sell to, judged, fits picked; not again until it changes; a
//! failed search says why and waits 30 minutes. Research checks: due accounts get a sourced report and an angle, not
//! again the same day, later checks mark what's new, "Run a check now" runs one at once, and with no AI the angle waits.

use chrono::TimeZone;
use gtm_areas::abm_flow::outside::Outside;
use gtm_areas::abm_flow::{fits, research, store};
use gtm_areas::write::BoxFut;
use serde_json::{Value, json};
use std::sync::Mutex;

struct Fake {
    icp: Mutex<Value>,
    rows: Mutex<Result<Vec<Value>, String>>,
    searches: Mutex<usize>,
    writer: Mutex<bool>,
}
impl Outside for Fake {
    fn icp<'a>(&'a self, _: &'a str) -> BoxFut<'a, Value> {
        Box::pin(async move { self.icp.lock().expect("lock").clone() })
    }
    fn search<'a>(
        &'a self,
        _: &'a str,
        _: &'a Value,
    ) -> BoxFut<'a, Result<(Vec<Value>, f64), String>> {
        Box::pin(async move {
            *self.searches.lock().expect("lock") += 1;
            self.rows.lock().expect("lock").clone().map(|r| (r, 0.0))
        })
    }
    fn facts<'a>(&'a self, _: &'a str, row: Value) -> BoxFut<'a, (Value, f64)> {
        Box::pin(async move { (row, 0.0) })
    }
    fn judge<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        c: Value,
    ) -> BoxFut<'a, Result<(f64, String, f64), String>> {
        Box::pin(async move {
            let big = c["employees"].as_f64().unwrap_or(0.0) >= 50.0;
            Ok(if big {
                (0.82, "Matches the brief".into(), 0.0)
            } else {
                (0.12, "Does not match the brief".into(), 0.0)
            })
        })
    }
    fn charge<'a>(&'a self, _: &'a str, _: f64, _: &'a str) -> BoxFut<'a, ()> {
        Box::pin(async {})
    }
    fn report<'a>(
        &'a self,
        _: &'a str,
        name: &'a str,
        domain: &'a str,
        now_ms: f64,
    ) -> BoxFut<'a, Result<(Value, f64), String>> {
        Box::pin(async move {
            let now = chrono::DateTime::from_timestamp_millis(now_ms as i64).expect("now");
            Ok(gtm_engine::research_report::mock_report(
                name,
                domain,
                &json!({ "length": "full" }),
                now,
            ))
        })
    }
    fn writer_ready<'a>(&'a self, _: &'a str) -> BoxFut<'a, bool> {
        Box::pin(async move { *self.writer.lock().expect("lock") })
    }
    fn write<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        c: Value,
    ) -> BoxFut<'a, Result<String, Option<String>>> {
        Box::pin(async move {
            Ok(gtm_ai::writer::mock_write(&c)["text"]
                .as_str()
                .unwrap_or("")
                .to_owned())
        })
    }
}

fn at(m: u32, d: u32, h: u32, min: u32) -> f64 {
    chrono::Local
        .with_ymd_and_hms(2026, m, d, h, min, 0)
        .single()
        .expect("time")
        .timestamp_millis() as f64
}
fn account(id: &str, name: &str, domain: &str, stage: &str) -> Value {
    json!({ "id": id, "name": name, "domain": domain, "stage": stage, "owner": "Dana O.", "people": [], "history": [], "signals": [],
        "findings": [], "sales": [], "checks": [], "latest": "", "next": { "who": "sales", "text": "Book the call" } })
}

#[tokio::test]
async fn fits_and_research_checks() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let co = "co_e2e";
    let mut doc = store::empty_flow("Ana R.");
    doc["setup"]["step"] = json!(3);
    doc["accounts"] = json!([
        account("acme", "Acme", "acme.com", "opportunity"),
        account("beta", "Beta", "beta.com", "sales")
    ]);
    store::save(&db, co, &doc, 0).await.expect("save");

    // Accounts that fit: only when asked (saving the ICP never searches on its own); found, judged, nothing picked;
    // Badco is on the never list.
    let f = Fake {
        icp: Mutex::new(Value::Null),
        rows: Mutex::new(Ok(vec![])),
        searches: Mutex::new(0),
        writer: Mutex::new(false),
    };
    *f.icp.lock().expect("lock") = json!({ "industries": ["Marketing agencies"], "employees_min": 50, "employees_max": 200, "never": ["Badco"] });
    *f.rows.lock().expect("lock") = Ok(vec![
        json!({ "company": "Alpha", "domain": "alpha.com", "employees": 120, "industry": "marketing" }),
        json!({ "company": "Gamma", "domain": "gamma.io", "employees": 8, "industry": "retail" }),
        json!({ "company": "Badco", "domain": "badco.com", "employees": 90 }),
    ]);
    let now = gtm_areas::abm_linkedin::util::now_ms() as f64;
    assert_eq!(
        fits::find_fits(&db, &f, co, now).await.expect("not asked"),
        0
    );
    assert_eq!(
        *f.searches.lock().expect("lock"),
        0,
        "no search until asked"
    );
    let ask = |db: sqlx::PgPool| async move {
        store::mutate(&db, co, |d| d["sync"] = json!({ "log": d["sync"]["log"].clone(), "fitsFor": d["sync"]["fitsFor"].clone(), "fitsAsked": { "at": "now", "icps": [] } }))
            .await
            .expect("ask");
    };
    ask(db.clone()).await;
    assert_eq!(fits::find_fits(&db, &f, co, now).await.expect("fits"), 2);
    let (d, _) = store::load(&db, co).await.expect("load");
    let got: Vec<(Value, Value, Value)> = d["finds"]
        .as_array()
        .expect("finds")
        .iter()
        .map(|x| (x["domain"].clone(), x["tab"].clone(), x["fit"].clone()))
        .collect();
    assert_eq!(
        got,
        vec![
            (json!("alpha.com"), json!("fit"), json!(0.82)),
            (json!("gamma.io"), json!("fit"), json!(0.12))
        ]
    );
    assert_eq!(
        d["setup"]["picked"],
        json!([]),
        "nothing is picked for the person"
    );
    assert_eq!(d["finds"][0]["icps"], json!(["icp"]));
    assert_eq!(d["finds"][0]["industry"], "Marketing");
    assert_eq!(d["finds"][0]["why"], "Matches the brief");
    assert!(d["sync"]["fitsFor"].is_string() && d["sync"]["fitsErr"].is_null());
    assert!(d["sync"]["fitsAsked"].is_null(), "the ask is answered");
    assert_eq!(
        d["sync"]["log"][0]["text"],
        "Accounts that fit: 2 found, 1 fit"
    );
    assert_eq!(fits::find_fits(&db, &f, co, now).await.expect("again"), 0);
    assert_eq!(
        *f.searches.lock().expect("lock"),
        1,
        "not again until asked again"
    );
    ask(db.clone()).await;
    fits::find_fits(&db, &f, co, now)
        .await
        .expect("asked again");
    assert_eq!(*f.searches.lock().expect("lock"), 2);
    let (d, _) = store::load(&db, co).await.expect("load");
    assert_eq!(
        d["finds"].as_array().map(Vec::len),
        Some(2),
        "no duplicates"
    );
    *f.rows.lock().expect("lock") = Err("Live data isn't connected yet.".into());
    ask(db.clone()).await;
    assert_eq!(fits::find_fits(&db, &f, co, now).await.expect("fails"), 0);
    let (d, _) = store::load(&db, co).await.expect("load");
    assert_eq!(d["sync"]["fitsErr"], "Live data isn't connected yet.");
    assert_eq!(
        d["sync"]["log"][0]["text"],
        "Accounts that fit: couldn't search (Live data isn't connected yet.)"
    );
    assert!(
        d["sync"]["fitsAsked"].is_null(),
        "a failure ends the ask too"
    );
    assert_eq!(*f.searches.lock().expect("lock"), 3);

    // Research: setup done, the plan's signs name hiring.
    let (mut d, v) = store::load(&db, co).await.expect("load");
    d["setup"]["done"] = json!(true);
    d["setup"]["signs"] = json!(["Hiring ops or contracts roles"]);
    store::save(&db, co, &d, v).await.expect("save");
    *f.writer.lock().expect("lock") = true;
    let t1 = at(11, 10, 9, 0); // Monday
    assert_eq!(
        research::run_research(&db, &f, co, t1)
            .await
            .expect("research"),
        2
    );
    let (x, _) = store::load(&db, co).await.expect("load");
    let acme = &x["accounts"][0];
    let sigs = acme["report"]["signals"].as_array().expect("signals");
    assert!(
        acme["report"]["business"]["source"].is_string()
            && sigs.len() >= 2
            && sigs.iter().all(|s| s["source"].is_string()),
        "every fact has a source"
    );
    let angle = acme["report"]["angle"]["text"].as_str().expect("angle");
    assert!(angle.starts_with("Lead with this"), "{angle}");
    assert_eq!(acme["reports"].as_array().map(Vec::len), Some(1));
    assert_eq!(acme["findings"].as_array().map(Vec::len), Some(sigs.len()));
    let a_sigs = acme["signals"].as_array().expect("account signals");
    assert_eq!(a_sigs.len(), sigs.len());
    assert!(
        a_sigs
            .iter()
            .all(|s| s["kind"] == "found" || s["kind"] == "hiring")
    );
    for (s, r) in a_sigs.iter().zip(sigs) {
        let hiring = r["hiring"] == true
            && ["contract", "role"].iter().any(|w| {
                r["text"]
                    .as_str()
                    .is_some_and(|t| t.to_lowercase().contains(w))
            });
        assert_eq!(s["kind"] == "hiring", hiring, "{s} {r}");
    }
    assert!(x["sync"]["log"].as_array().expect("log").iter().any(|l| {
        l["tool"] == "research"
            && l["text"]
                .as_str()
                .is_some_and(|t| t.starts_with("Research: 2 accounts checked"))
    }));
    assert_eq!(
        research::run_research(&db, &f, co, at(11, 10, 12, 0))
            .await
            .expect("same day"),
        0,
        "not due again the same day"
    );
    let t2 = at(11, 16, 11, 0); // Sunday
    assert_eq!(
        research::run_research(&db, &f, co, t2)
            .await
            .expect("later"),
        2
    );
    let (x, _) = store::load(&db, co).await.expect("load");
    let acme = &x["accounts"][0];
    assert_eq!(acme["reports"].as_array().map(Vec::len), Some(2));
    let changes: Vec<&str> = acme["report"]["changes"]
        .as_array()
        .expect("changes")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert_eq!(acme["checks"][0]["found"], json!(changes.len()));
    assert!(
        !changes.is_empty(),
        "the stand-in adds a signal every 3 days"
    );
    assert!(
        changes.iter().all(|c| acme["findings"]
            .as_array()
            .expect("f")
            .iter()
            .any(|f| f["title"] == *c)),
        "what changed shows in What's new"
    );

    // Run a check now: only that account, at once, and the ask is cleared.
    let (mut c3, v) = store::load(&db, co).await.expect("load");
    c3["accounts"][0]["checkAsked"] = json!("2026-11-16T06:00:00.000Z");
    store::save(&db, co, &c3, v).await.expect("save");
    assert_eq!(
        research::run_research(&db, &f, co, at(11, 16, 11, 30))
            .await
            .expect("now"),
        1
    );
    let (x, _) = store::load(&db, co).await.expect("load");
    assert!(x["accounts"][0]["checkAsked"].is_null());

    // No AI set up: the angle waits, the report still lands.
    *f.writer.lock().expect("lock") = false;
    let (mut c4, v) = store::load(&db, co).await.expect("load");
    c4["accounts"][1]
        .as_object_mut()
        .expect("beta")
        .remove("report");
    c4["accounts"][1]["checkAsked"] = json!("2026-11-16T06:00:00.000Z");
    store::save(&db, co, &c4, v).await.expect("save");
    research::run_research(&db, &f, co, at(11, 16, 11, 40))
        .await
        .expect("no ai");
    let (x, _) = store::load(&db, co).await.expect("load");
    let beta = &x["accounts"][1];
    assert!(beta["report"].is_object());
    assert_eq!(beta["report"]["angle"]["waiting"], true);
    assert!(beta["report"]["angle"]["text"].is_null());
}

#[test]
fn schedules_and_changes() {
    let doc = store::empty_flow("Ana R.");
    let cold = json!({ "stage": "target" });
    // Weekly on Monday 7:00: on Wednesday the last slot is Monday's.
    let wed = at(11, 11, 9, 0);
    assert_eq!(research::last_slot(&doc, &cold, wed), at(11, 9, 7, 0));
    // Interested: Tue + Thu at 10:00; Tuesday 9:00 → last Thursday's.
    let warm = json!({ "stage": "interested" });
    assert_eq!(
        research::last_slot(&doc, &warm, at(11, 10, 9, 0)),
        at(11, 5, 10, 0)
    );
    assert_eq!(
        research::last_slot(&doc, &warm, at(11, 10, 10, 0)),
        at(11, 10, 10, 0)
    );
    let prev = json!({ "signals": [{ "text": "Raised a Series A" }], "business": { "text": "Billing" }, "motion": { "text": "SDRs" }, "gaps": { "text": "None" } });
    let next = json!({ "signals": [{ "text": "raised a series-A" }, { "text": "Opened an office" }], "business": { "text": "Billing!" }, "motion": { "text": "AEs" }, "gaps": { "text": "None" } });
    assert_eq!(
        research::report_changes(&prev, &next),
        ["Opened an office", "The motion changed"]
    );
    assert!(research::report_changes(&Value::Null, &next).is_empty());
}
