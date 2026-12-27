//! The Connections readers give Node's answers (vectors/connections.json from vectors/gen-connections.mts).
use gtm_areas::connections::{linkedin as L, who as W};
use gtm_areas::write::BoxFut;
use serde_json::{Value, json};

fn v() -> Value {
    serde_json::from_str(include_str!("../vectors/connections.json")).expect("vectors")
}

#[test]
fn linkedin_me_and_pages() {
    for c in v()["me"].as_array().expect("me") {
        assert_eq!(L::parse_me(&c["in"]), c["out"], "{}", c["in"]);
    }
    for c in v()["orgs"].as_array().expect("orgs") {
        assert_eq!(
            L::parse_org(&c["in"]).unwrap_or(Value::Null),
            c["out"],
            "{}",
            c["in"]
        );
    }
}

/// Fixed answers per action; "THROW" (or missing) = the call fails.
struct Fixed {
    run: Value,
    ask: Value,
}
impl W::Door for Fixed {
    fn run<'a>(&'a self, slug: &'a str, _args: Value) -> BoxFut<'a, Result<Value, String>> {
        let v = self.run.get(slug).cloned();
        Box::pin(async move {
            match v {
                None => Err("no".into()),
                Some(Value::String(s)) if s == "THROW" => Err("no".into()),
                Some(x) => Ok(x),
            }
        })
    }
    fn ask<'a>(&'a self, _endpoint: &'a str) -> BoxFut<'a, Result<Value, String>> {
        let v = self.ask.clone();
        Box::pin(async move {
            match v {
                Value::String(s) if s == "THROW" => Err("no".into()),
                x => Ok(x),
            }
        })
    }
}

#[tokio::test]
async fn who_readers() {
    for c in v()["readers"].as_array().expect("readers") {
        let door = Fixed {
            run: c["run"].clone(),
            ask: c["ask"].clone(),
        };
        let got = match W::read(c["tool"].as_str().expect("tool"), &door).await {
            Ok(None) => json!({ "ok": true, "out": null }),
            Ok(Some(l)) => {
                let mut o = serde_json::Map::new();
                o.insert("label".into(), json!(l.label));
                if let Some(h) = l.hover {
                    o.insert("hover".into(), json!(h));
                }
                json!({ "ok": true, "out": o })
            }
            Err(_) => json!({ "ok": false }),
        };
        // Node writes `hover: undefined`, which JSON leaves out: compare without it.
        assert_eq!(got, c["got"], "{} {}", c["tool"], c["run"]);
    }
    for c in v()["publicWho"].as_array().expect("who") {
        assert_eq!(
            W::public_who(&c["in"]).unwrap_or(Value::Null),
            c["out"],
            "{}",
            c["in"]
        );
    }
}
