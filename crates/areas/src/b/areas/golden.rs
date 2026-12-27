//! The builders against the app's own answers (`golden/<area>.json`, written by `contracts/parity/areas/gen.mts`):
//! every view, item page, list and data tool, on a new company's fixtures and on the demo's, with the app's clock
//! fixed and its toolkit's version 7 and stamp "U". A case the app's builder threw on must fail here too, unless it is
//! one of the [`intended`] differences (the app's bugs, not copied).
use super::kit::{Fail, Fx, Kind, Tk};
use super::{BASES, SPECS};
use crate::wh::store::stringify;
use serde_json::Value;

fn golden(area: &str) -> &'static str {
    match area {
        "abm" => include_str!("golden/abm.json"),
        "outbound" => include_str!("golden/outbound.json"),
        "linkedin" => include_str!("golden/linkedin.json"),
        "newsletter" => include_str!("golden/newsletter.json"),
        "creatives" => include_str!("golden/creatives.json"),
        "pr" => include_str!("golden/pr.json"),
        _ => include_str!("golden/ads.json"),
    }
}

/// What Rust answers on purpose where the app crashed or read a built-in object name (contracts/parity/areas/check.mjs
/// lists the same cases).
#[derive(Debug, PartialEq)]
enum Intended {
    /// An item page for an item the company doesn't have, with nothing to fall back on: 404 "That … isn't in …".
    NotFound,
    /// The tool can't do what was asked: 400 in plain words.
    Bad,
    /// A built-in object name (toString…) is an unknown name: the answer is the one for this other name, the name
    /// itself echoed.
    Like(&'static str),
}
fn intended(kind: &str, id: &str, arg: &Value, side: &str, app: &Value) -> Option<Intended> {
    let crashed = app.get("crash").is_some();
    if arg.to_string().contains("toString") {
        return match id {
            "abm.work" | "linkedin.post" => Some(Intended::Like("nope")),
            "ads.report" => Some(Intended::Like("5")),
            _ => None,
        };
    }
    let things = [
        "abm.play",
        "abm.group",
        "outbound.campaign",
        "pr.journalist",
        "ads.campaign",
    ];
    if crashed && kind == "things" && side == "empty" && things.contains(&id) {
        return Some(Intended::NotFound);
    }
    // Fewer than three cities: the app crashes once there are leads to place (an empty company gets an empty table).
    let cities = arg["cities"].as_str().map_or(1, |x| x.split(',').count());
    if id == "outbound.tool.maps" && cities < 3 {
        return Some(Intended::Bad);
    }
    None
}

fn check(i: usize) -> Vec<String> {
    let spec = &SPECS[i];
    let g: Value = serde_json::from_str(golden(spec.area)).expect("golden");
    let tk = Tk {
        version: 7,
        updated_at: "U".into(),
        now_ms: g["now"].as_f64().expect("now"),
    };
    let empty = Fx(BASES[i].base.clone());
    let demo = Fx(g["demo"].as_object().cloned().expect("demo"));
    let mut bad = vec![];
    for c in g["cases"].as_array().expect("cases") {
        let kind = match c["kind"].as_str() {
            Some("views") => Kind::Views,
            Some("things") => Kind::Things,
            Some("lists") => Kind::Lists,
            _ => Kind::Actions,
        };
        let id = c["id"].as_str().expect("id");
        for (side, fx) in [("empty", &empty), ("demo", &demo)] {
            let want = &c[side];
            let got = (spec.build)(fx, &tk, kind, id, &c["arg"]);
            let ok = match (
                intended(c["kind"].as_str().unwrap_or(""), id, &c["arg"], side, want),
                &got,
            ) {
                (Some(Intended::NotFound), Some(Err(Fail::NotFound(_)))) => true,
                (Some(Intended::Bad), Some(Err(Fail::Bad(_)))) => true,
                (Some(Intended::Like(other)), Some(Ok(v))) => {
                    // The answer for the other name, from the app.
                    let arg = serde_json::from_str::<Value>(
                        &c["arg"].to_string().replace("toString", other),
                    )
                    .expect("arg");
                    let twin =
                        g["cases"].as_array().expect("cases").iter().find(|x| {
                            x["kind"] == c["kind"] && x["id"] == c["id"] && x["arg"] == arg
                        });
                    twin.is_some_and(|x| {
                        stringify(v).replace("toString", other) == stringify(&x[side])
                    })
                }
                (Some(_), _) => false,
                (None, Some(Err(Fail::Crash(_)))) => want.get("crash").is_some(),
                (None, Some(Ok(v))) => {
                    want.get("crash").is_none() && stringify(v) == stringify(want)
                }
                (None, _) => false,
            };
            if !ok {
                let got = match got {
                    Some(Ok(v)) => stringify(&v),
                    Some(Err(e)) => format!("{e:?}"),
                    None => "no handler".into(),
                };
                bad.push(format!(
                    "{} {id} {} [{side}]\n   app:  {}\n   rust: {}",
                    c["kind"],
                    c["arg"],
                    stringify(want).chars().take(1500).collect::<String>(),
                    got.chars().take(1500).collect::<String>()
                ));
            }
        }
    }
    bad
}

fn run(area: &str) {
    let i = SPECS.iter().position(|s| s.area == area).expect("area");
    let bad = check(i);
    assert!(
        bad.is_empty(),
        "{} of the {area} answers differ:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

#[test]
fn abm() {
    run("abm");
}
#[test]
fn outbound() {
    run("outbound");
}
#[test]
fn linkedin() {
    run("linkedin");
}
#[test]
fn newsletter() {
    run("newsletter");
}
#[test]
fn creatives() {
    run("creatives");
}
#[test]
fn pr() {
    run("pr");
}
#[test]
fn ads() {
    run("ads");
}
#[test]
fn every_id_is_tried() {
    for (i, spec) in SPECS.iter().enumerate() {
        let g: Value = serde_json::from_str(golden(spec.area)).expect("golden");
        let tried: Vec<&str> = g["cases"]
            .as_array()
            .expect("cases")
            .iter()
            .filter_map(|c| c["id"].as_str())
            .collect();
        for id in spec
            .views
            .iter()
            .chain(spec.things)
            .chain(spec.lists)
            .chain(spec.tools)
        {
            assert!(tried.contains(id), "{} {id} has no golden case", spec.area);
        }
        assert_eq!(
            tried
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            spec.views.len() + spec.things.len() + spec.lists.len() + spec.tools.len(),
            "{} serves ids the app doesn't (or misses some)",
            SPECS[i].area
        );
    }
}
