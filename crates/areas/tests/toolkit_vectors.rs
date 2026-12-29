//! The toolkit's pure parts give Node's outputs for every golden vector (`vectors/toolkit.json`, written by
//! `vectors/gen-toolkit.mts` from Node's `pipeline/tools/*`).
use gtm_areas::toolkit::{self as T, js, providers, shapes, things};
use gtm_engine::ledger::Credits;
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// Numbers compared as JavaScript holds them (1 and 1.0 are the same number).
fn norm(v: &Value) -> Value {
    match v {
        Value::Number(n) => js::jnum(n.as_f64().unwrap_or(f64::NAN)),
        Value::Array(a) => Value::Array(a.iter().map(norm).collect()),
        Value::Object(m) => Value::Object(m.iter().map(|(k, v)| (k.clone(), norm(v))).collect()),
        _ => v.clone(),
    }
}
fn res(r: Result<Value, T::ToolError>) -> Value {
    match r {
        Ok(v) => json!({ "out": v }),
        Err(e) => json!({ "error": { "status": e.status, "message": e.message } }),
    }
}
fn rows(v: &Value) -> Vec<Map<String, Value>> {
    v.as_array()
        .map(|a| a.iter().filter_map(|x| x.as_object().cloned()).collect())
        .unwrap_or_default()
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn opt<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v[k].as_str()
}

/// Tools added since these answers were recorded.
const ADDED: &[&str] = &["threads-user-posts", "instagram-user-posts"];

fn run(op: &str, a: &Value) -> Value {
    let cents = Credits::default();
    let out = |v: Value| json!({ "out": v });
    match op {
        "find" => out(json!(
            T::find(opt(a, "agent"), opt(a, "query"))
                .iter()
                .filter(|t| !ADDED.contains(&t.id.as_str()))
                .map(|t| t.id.clone())
                .collect::<Vec<_>>()
        )),
        "listFor" => {
            let prefs: HashMap<String, providers::Pref> =
                serde_json::from_value(a["prefs"].clone()).expect("prefs");
            let mut tools = T::find(opt(a, "agent"), opt(a, "query"));
            tools.sort_by_key(|t| T::job(&t.id).get("later").is_some_and(js::truthy));
            out(json!(
                tools
                    .iter()
                    .filter(|t| !ADDED.contains(&t.id.as_str()))
                    .map(|t| T::public_tool(
                        t,
                        cents,
                        providers::job_of(&t.endpoint).and_then(|j| prefs.get(j))
                    ))
                    .collect::<Vec<_>>()
            ))
        }
        "publicTool" => out(T::public_tool(
            T::get(s(a, "id")).expect("tool"),
            cents,
            None,
        )),
        "request" => {
            res(T::request(T::get(s(a, "id")).expect("tool"), &a["input"]).map(|r| json!(r)))
        }
        "mockRows" => out(json!(things::mock_rows(s(a, "id"), &a["input"]))),
        "readOwn" => out(json!(shapes::read_own(s(a, "id"), &a["body"], &a["input"]))),
        "readStandard" => out(json!(shapes::read_standard(&a["body"]))),
        "rowsOf" => {
            let r = T::rows_of(T::get(s(a, "id")).expect("tool"), &a["raw"]);
            out(json!({ "rows": r, "columns": T::columns_of(&r) }))
        }
        "sample" => out(json!(shapes::sample(s(a, "id")))),
        "runSample" => {
            let t = T::get(s(a, "id")).expect("tool");
            res(T::request(t, &a["input"]).map(|_| {
                let mut v = T::sample_run(t, &a["input"]).to_json();
                if let Some(m) = v.as_object_mut() {
                    m.remove("ms");
                }
                v
            }))
        }
        "cellOf" => out(json!(things::cell_of(
            s(a, "id"),
            &a["input"],
            &rows(&a["rows"])
        ))),
        "foldEngagers" => out(json!(things::fold_engagers(&rows(&a["rows"])))),
        "inputKey" => out(json!(T::input_key(&a["input"]))),
        "fromFlat" => {
            let names = things::column_names(s(a, "kind"));
            out(json!(
                things::mock_rows(s(a, "tool"), &json!({ "q": "a b" }))
                    .iter()
                    .map(|r| shapes::from_flat(r, &names))
                    .collect::<Vec<_>>()
            ))
        }
        "choicesNow" => out(json!(T::choices_now(s(a, "endpoint")))),
        "routeFor" => {
            let pref: Option<providers::Pref> = serde_json::from_value(a["pref"].clone()).ok();
            let pref = pref.or_else(|| {
                a["pref"].as_object().map(|p| providers::Pref {
                    provider: p.get("provider").and_then(Value::as_str).map(str::to_owned),
                    fallback: p.get("fallback").and_then(Value::as_bool).unwrap_or(true),
                    set_by: String::new(),
                })
            });
            let ch = T::choices_now("treg.companies.search");
            out(json!(T::route_for(opt(a, "pick"), pref.as_ref(), &ch)))
        }
        "costFor" => {
            let ch = T::choices_now(s(a, "endpoint"));
            out(json!(T::cost_for(opt(a, "pick"), &ch)))
        }
        _ => panic!("unknown op {op}"),
    }
}

#[test]
fn node_vectors() {
    let all: Map<String, Value> =
        serde_json::from_str(include_str!("../vectors/toolkit.json")).expect("vectors");
    let mut total = 0;
    let mut failed = vec![];
    for (op, cases) in &all {
        for (i, c) in cases.as_array().expect("cases").iter().enumerate() {
            total += 1;
            let want =
                norm(&json!({ "out": c.get("out").cloned(), "error": c.get("error").cloned() }));
            let got = run(op, &c["args"]);
            let got = norm(
                &json!({ "out": got.get("out").cloned(), "error": got.get("error").cloned() }),
            );
            if got != want {
                failed.push(format!(
                    "{op}[{i}] args={}\n  {}",
                    trunc(&c["args"]),
                    diff("", &want, &got).unwrap_or_default()
                ));
            }
        }
    }
    for f in failed.iter().take(15) {
        eprintln!("{f}\n");
    }
    assert!(
        failed.is_empty(),
        "{} of {total} vectors differ",
        failed.len()
    );
    eprintln!("{total} vectors match");
}
fn trunc(v: &Value) -> String {
    let s = v.to_string();
    if s.len() > 1500 {
        format!(
            "{}…",
            &s[..s
                .char_indices()
                .take_while(|(i, _)| *i < 1500)
                .last()
                .map_or(0, |(i, _)| i)]
        )
    } else {
        s
    }
}
/// The first place two values differ.
fn diff(at: &str, a: &Value, b: &Value) -> Option<String> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for k in x.keys().chain(y.keys()) {
                if let Some(d) = diff(
                    &format!("{at}.{k}"),
                    x.get(k).unwrap_or(&Value::Null),
                    y.get(k).unwrap_or(&Value::Null),
                ) {
                    return Some(d);
                }
            }
            None
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => x
            .iter()
            .zip(y)
            .enumerate()
            .find_map(|(i, (p, q))| diff(&format!("{at}[{i}]"), p, q)),
        _ if a == b => None,
        _ => Some(format!("at {at}: want {} got {}", trunc(a), trunc(b))),
    }
}
