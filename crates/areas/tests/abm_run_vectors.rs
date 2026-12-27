//! Golden vectors from Node (gen-abm-run.mts): runTick, goLive, graphShape, templates, customerPlayChange.
use gtm_areas::abm_flow::{graph, run};
use serde_json::{Value, json};

fn norm(v: &Value) -> Value {
    match v {
        Value::Number(n) => json!(n.as_f64()),
        Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
        Value::Object(m) => Value::Object(m.iter().map(|(k, x)| (k.clone(), norm(x))).collect()),
        x => x.clone(),
    }
}
fn diff(path: &str, a: &Value, b: &Value, out: &mut Vec<String>) {
    if out.len() > 12 {
        return;
    }
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for (k, v) in x {
                diff(
                    &format!("{path}.{k}"),
                    v,
                    y.get(k).unwrap_or(&Value::Null),
                    out,
                );
            }
            for k in y.keys().filter(|k| !x.contains_key(*k)) {
                out.push(format!("{path}.{k}: missing in rust, node={}", y[k]));
            }
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                diff(&format!("{path}[{i}]"), p, q, out);
            }
        }
        _ if a != b => out.push(format!("{path}: rust={} node={}", trim(a), trim(b))),
        _ => {}
    }
}
fn trim(v: &Value) -> String {
    let s = v.to_string();
    if s.len() > 300 {
        format!("{}…", &s[..300])
    } else {
        s
    }
}
fn ids_from(list: &Value) -> impl FnMut() -> String + use<> {
    let mut l: Vec<String> = list
        .as_array()
        .expect("vector")
        .iter()
        .map(|x| x.as_str().expect("vector").to_owned())
        .collect();
    l.reverse();
    move || l.pop().expect("ran out of recorded random values")
}
fn vectors() -> Value {
    serde_json::from_str(include_str!("../vectors/abm-run.json")).expect("vector")
}

#[test]
fn run_tick_and_go_live_match_node() {
    let v = vectors();
    let mut bad = vec![];
    for s in v["steps"].as_array().expect("vector") {
        let name = s["name"].as_str().expect("vector");
        let now = s["now"].as_f64().expect("vector") as i64;
        let mut doc = s["before"].clone();
        let mut ids = ids_from(&s["rand"]);
        let ret = if name.ends_with("goLive") {
            let plays = doc["plays"].as_array().expect("vector").clone();
            let first = plays
                .iter()
                .position(|p| !p["graph"].is_null())
                .expect("vector");
            for (i, p) in plays.iter().enumerate() {
                if !p["graph"].is_null() {
                    run::go_live(&mut doc, i, i != first + 3, now, &mut ids);
                }
            }
            Value::Null
        } else {
            json!(run::run_tick(&mut doc, now, &mut ids))
        };
        let mut out = vec![];
        diff("doc", &norm(&doc), &norm(&s["after"]), &mut out);
        if ret != s["ret"] {
            out.push(format!("ret rust={ret} node={}", s["ret"]));
        }
        if !out.is_empty() {
            bad.push(format!("{name}:\n  {}", out.join("\n  ")));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn templates_and_shapes_match_node() {
    let v = vectors();
    assert_eq!(norm(&json!(graph::play_templates())), norm(&v["templates"]));
    let mut bad = vec![];
    for t in v["fromTemplate"].as_array().expect("vector") {
        let tpl = graph::play_templates()
            .into_iter()
            .find(|x| x["key"] == t["key"])
            .expect("vector");
        let mut ids = ids_from(&t["rand"]);
        let g = graph::graph_from_template(&tpl, &mut ids);
        if norm(&g) != norm(&t["graph"]) {
            bad.push(format!("graph {}: {} vs {}", t["key"], g, t["graph"]));
        }
        if graph::graph_shape(&g) != t["shape"].as_str().expect("vector") {
            bad.push(format!(
                "shape {}:\n rust {}\n node {}",
                t["key"],
                graph::graph_shape(&g),
                t["shape"]
            ));
        }
    }
    for s in v["shapes"].as_array().expect("vector") {
        let got = graph::graph_shape(&s["graph"]);
        if got != s["shape"].as_str().expect("vector") {
            bad.push(format!("shape:\n rust {got}\n node {}", s["shape"]));
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn customer_play_change_matches_node() {
    let v = vectors();
    for c in v["changes"].as_array().expect("vector") {
        let before = (!c["before"].is_null()).then_some(&c["before"]);
        let got = graph::customer_play_change(before, &c["after"]);
        assert_eq!(
            got.map(Value::String).unwrap_or(Value::Null),
            c["why"],
            "{}",
            c["name"]
        );
    }
}
