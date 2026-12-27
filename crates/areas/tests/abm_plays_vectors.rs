//! Golden vectors from Node (gen-abm-plays.mts): 1:1 program plans, the play model, draft and asset checks, the
//! customer result picked, visitor-ID webhook bodies and a payload Node sealed. Compared as JSON text, so key order
//! counts too.
use gtm_areas::abm::{assets, play_model as pm, plays, program_plan as plan, providers};
use gtm_areas::toolkit::js;
use serde_json::{Value, json};

fn norm(v: &Value) -> Value {
    match v {
        Value::Number(n) => json!(n.as_f64()),
        Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
        Value::Object(m) => Value::Object(m.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
        x => x.clone(),
    }
}
fn strip(v: &Value) -> Value {
    match v {
        Value::Array(a) => Value::Array(a.iter().map(strip).collect()),
        Value::Object(m) => Value::Object(
            m.iter()
                .filter(|(k, _)| *k != "id")
                .map(|(k, x)| (k.clone(), strip(x)))
                .collect(),
        ),
        x => x.clone(),
    }
}
fn same(what: &str, got: &Value, want: &Value, fails: &mut Vec<String>) {
    let (g, w) = (norm(got).to_string(), norm(want).to_string());
    if g != w && fails.len() < 15 {
        fails.push(format!("{what}\n  got:  {}\n  want: {}", cut(&g), cut(&w)));
    }
}
fn cut(s: &str) -> String {
    s.chars().take(600).collect()
}
fn s(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js::string(v)
    }
}
fn people(v: &Value) -> Vec<plan::PlanPerson> {
    v.as_array()
        .into_iter()
        .flatten()
        .map(|p| plan::PlanPerson {
            id: s(&p["id"]),
            name: s(&p["name"]),
            role: p["role"].as_str().map(str::to_owned),
            replied: p["replied"] == true,
            dnc: p["dnc"] == true,
            left: p["left"] == true,
        })
        .collect()
}
fn strs(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().map(js::string).collect()
}

#[test]
fn abm_plays_match_node() {
    let d: Value =
        serde_json::from_str(include_str!("../vectors/abm-plays.json")).expect("vectors");
    let mut fails = vec![];

    for c in d["plans"].as_array().expect("plans") {
        let a = &c["account"];
        let acc = plan::PlanAccount {
            name: s(&a["name"]),
            industry: s(&a["industry"]),
            employees: a["employees"].as_f64(),
            signals: strs(&a["signals"]),
        };
        let p = plan::build_plan(
            c["template"].as_str().expect("t"),
            &acc,
            &people(&c["people"]),
            &s(&c["owner"]),
            &s(&c["offer"]),
        );
        same(
            &format!(
                "plan {} {} {}",
                c["template"],
                a["name"],
                c["people"].as_array().map_or(0, Vec::len)
            ),
            &p.to_json(),
            &c["plan"],
            &mut fails,
        );
    }
    let start = js::parse_date("2026-11-02T10:00:00.000Z").expect("start") as i64;
    for c in d["weeks"].as_array().expect("weeks") {
        let now = c["now"].as_f64().expect("now") as i64;
        same(
            "week",
            &json!(plan::program_week(start, now)),
            &c["week"],
            &mut fails,
        );
        let chips: Vec<String> = ["draft", "approved", "paused", "ended"]
            .iter()
            .map(|st| plan::program_chip(st, start, 8, now))
            .collect();
        same("chips", &json!(chips), &c["chips"], &mut fails);
    }
    for c in d["touchDates"].as_array().expect("dates") {
        let ms = plan::touch_date_ms(
            start,
            c["week"].as_i64().expect("w"),
            c["day"].as_i64().expect("d"),
        );
        same(
            "touch date",
            &json!(js::iso(ms as f64)),
            &c["at"],
            &mut fails,
        );
    }
    for c in d["coverage"].as_array().expect("coverage") {
        let got = plan::coverage_check(&people(&c["people"]), &strs(&c["engaged"]));
        same(
            &format!("coverage {}", c["engaged"]),
            &got,
            &c["check"],
            &mut fails,
        );
    }
    for c in d["exits"].as_array().expect("exits") {
        let got = plan::propose_exit(c["hasDeal"] == true, c["replied"] == true, &s(&c["stage"]));
        same(&format!("exit {c}"), &got, &c["exit"], &mut fails);
    }

    // ---- the play model
    let tpls = pm::templates();
    same(
        "templates",
        &strip(&json!(tpls)),
        &d["templates"],
        &mut fails,
    );
    for (t, c) in tpls.iter().zip(d["texts"].as_array().expect("texts")) {
        let sp = &t["spec"];
        let got = json!({ "key": t["key"], "trigger": pm::trigger_text(&sp["trigger"]), "filter": pm::filter_text(&sp["accounts"]),
            "people": pm::people_text(&sp["people"]), "stop": pm::stop_text(&sp["stop"]),
            "steps": sp["steps"].as_array().expect("steps").iter().map(pm::step_text).collect::<Vec<_>>() });
        same(&format!("texts {}", t["key"]), &got, c, &mut fails);
    }
    for c in d["validate"].as_array().expect("validate") {
        let got = match pm::validate_spec(&c["input"]) {
            Ok(v) => json!({ "ok": strip(&v) }),
            Err(e) => json!({ "err": e }),
        };
        let mut want = c.clone();
        want.as_object_mut().expect("o").remove("input");
        same(
            &format!("validate {}", cut(&c["input"].to_string())),
            &got,
            &want,
            &mut fails,
        );
    }
    for c in d["assist"].as_array().expect("assist") {
        let got = match pm::assist_edit(&c["spec"], &s(&c["text"])) {
            Some((sp, said)) => json!({ "spec": strip(&sp), "said": said }),
            None => Value::Null,
        };
        same(
            &format!("assist {}", c["text"]),
            &got,
            &c["out"],
            &mut fails,
        );
    }
    for c in d["matches"].as_array().expect("matches") {
        let a = &c["a"];
        let got = pm::account_matches(
            &c["f"],
            a["tier"].as_i64(),
            &s(&a["stage"]),
            a["segment"].as_str(),
            a["owner"].as_str(),
        );
        same(&format!("matches {c}"), &json!(got), &c["r"], &mut fails);
    }
    for c in d["fires"].as_array().expect("fires") {
        let sg = &c["s"];
        let got = pm::signal_fires(
            &c["t"],
            &s(&sg["kind"]),
            &sg["detail"],
            sg["people7d"].as_f64(),
        );
        same(
            &format!("fires {} {}", c["t"], sg["kind"]),
            &json!(got),
            &c["r"],
            &mut fails,
        );
    }

    // ---- drafts, assets, the customer result
    for c in d["drafts"].as_array().expect("drafts") {
        let b = &c["brain"];
        let brain = plays::Brain {
            company: s(&b["company"]),
            site: s(&b["site"]),
            offerings: strs(&b["offerings"]),
            facts: strs(&b["facts"]),
            proof: b["proof"]
                .as_array()
                .expect("p")
                .iter()
                .map(|p| s(&p["fact"]))
                .collect(),
        };
        let got = plays::check_draft(&s(&c["subject"]), &s(&c["body"]), c["to"].as_str(), &brain);
        same(
            &format!("draft {}", c["subject"]),
            &json!(got),
            &c["flags"],
            &mut fails,
        );
    }
    for c in d["subjects"].as_array().expect("subjects") {
        let (sub, body) = plays::split_subject(&s(&c["raw"]));
        same(
            &format!("subject {}", c["raw"]),
            &json!({ "subject": sub, "body": body }),
            &json!({ "subject": c["subject"], "body": c["body"] }),
            &mut fails,
        );
    }
    for c in d["compose"].as_array().expect("compose") {
        let got = plays::compose(&s(&c["body"]), &s(&c["owner"]), &s(&c["first"]));
        same("compose", &json!(got), &c["out"], &mut fails);
    }
    let brain_of = |b: &Value| assets::Brain {
        company: s(&b["company"]),
        site: s(&b["site"]),
        offerings: strs(&b["offerings"]),
        buyers: s(&b["buyers"]),
        facts: strs(&b["facts"]),
        voice: s(&b["voice"]),
        competitors: strs(&b["competitors"]),
        proof: b["proof"]
            .as_array()
            .expect("proof")
            .iter()
            .map(|p| assets::Proof {
                id: s(&p["id"]),
                fact: s(&p["fact"]),
                kind: s(&p["type"]),
                topics: strs(&p["topics"]),
                source: s(&p["source"]),
            })
            .collect(),
    };
    for c in d["assets"].as_array().expect("assets") {
        let a = &c["asset"];
        let got = assets::check_asset(
            &a["blocks"],
            a["proofId"].as_str(),
            a["competitorOk"] == true,
            &brain_of(&c["brain"]),
        );
        same(
            &format!("asset {}", a["blocks"][1]["text"]),
            &json!(got),
            &c["flags"],
            &mut fails,
        );
    }
    for c in d["proof"].as_array().expect("proof") {
        let b = brain_of(&json!({ "proof": c["proof"] }));
        let got = assets::pick_proof(&b.proof, &s(&c["industry"])).map(|p| p.id.clone());
        same(
            &format!("proof {}", c["industry"]),
            &json!(got),
            &c["pick"],
            &mut fails,
        );
    }

    // ---- webhooks and a Node-sealed payload
    for c in d["parse"].as_array().expect("parse") {
        let got: Vec<Value> =
            providers::parse(&s(&c["provider"]), &c["body"], "2099-01-01T00:00:00.000Z")
                .iter()
                .map(providers::Identified::to_json)
                .collect();
        same(
            &format!("parse {}", c["provider"]),
            &json!(got),
            &c["found"],
            &mut fails,
        );
    }
    // Node's v1 seals still open (sealed secrets v2 keeps the old key for reading).
    let key = gtm_auth::sealed::Keys::fixed(
        gtm_auth::sealed::Purpose::Abm,
        gtm_auth::compat::abm_key_material(Some("vector-key"), None, None),
    );
    for c in d["sealed"].as_array().expect("sealed") {
        let got = gtm_areas::abm_linkedin::util::unseal(
            &key,
            "abm_providers|vector",
            c["sealed"].as_str(),
        );
        same("sealed", &json!(got), &c["value"], &mut fails);
    }
    assert!(
        fails.is_empty(),
        "{} differences:\n{}",
        fails.len(),
        fails.join("\n")
    );
}
