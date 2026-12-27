//! Creatives' views (the app's `lib/views/creatives.ts`): the ad maker, the ad library, approved creatives, swipes,
//! the video editor's starting points, and the ad library and resize tools.
use super::kit::*;
use serde_json::{Map, Value, json};

pub const VIEWS: &[&str] = &[
    "creatives.home",
    "creatives.profile",
    "creatives.maker",
    "creatives.library",
    "creatives.approved",
    "creatives.swipes",
    "creatives.video",
];
pub const LISTS: &[&str] = &["creatives.approvedList"];
pub const TOOLS: &[&str] = &["creatives.tool.adlib", "creatives.tool.resize"];

/// An ad that ran this many times or more is "proven".
const PROVEN: f64 = 10.0;
const LOOKS: [&str; 5] = [
    "Data / chart",
    "Photo of people",
    "Text only",
    "Illustration",
    "Product UI",
];
/// The video editor's "start from a look" choices.
fn looks_video() -> Vec<Value> {
    vec![
        json!({ "t": "Like a reel I love", "s": "Paste a link · $0.0015 to read it", "img": "/video/fx/kinetic-type-swap.jpg" }),
        json!({ "t": "Like my last video", "s": "Renewals in 42 seconds", "img": "/video/fx/word-pop-line.jpg" }),
        json!({ "t": "Let Claude decide", "s": "From your clip and brand", "img": "/video/fx/k-masthead.jpg" }),
        json!({ "t": "Saved look: Fernway bold", "s": "Navy boxes, word pop", "img": "/video/fx/headline-slam.jpg" }),
    ]
}
fn proven(a: &Value) -> bool {
    n(g(a, "runsAs")) >= PROVEN
}
/// `new Set(xs.flatMap(x => x[k].split(sep)…)).size`.
fn parts(xs: &[Value], k: &str, sep: &str, first_only: bool) -> Result<usize, Crash> {
    let mut all = vec![];
    for x in xs {
        let ps = split(g(x, k), sep)?;
        if first_only {
            all.push(Value::String(ps.into_iter().next().unwrap_or_default()));
        } else {
            all.extend(ps.into_iter().map(Value::String));
        }
    }
    Ok(distinct(all).len())
}

pub fn build(f: &Fx, tk: &Tk, kind: Kind, id: &str, arg: &Value) -> Option<Out> {
    let lib = f.a("LIB");
    let approved = f.a("APPROVED");
    let out = match (kind, id) {
        (Kind::Views, "creatives.home") => Ok(media_home(tk, f.a("WORK"))),
        (Kind::Views, "creatives.profile") => Ok(media_profile(tk, f, "creatives")),
        (Kind::Views, "creatives.maker") => {
            let chart = find(lib, |a| is(g(a, "look"), "Data / chart"));
            let chart = if chart.is_null() { at(lib, 0) } else { chart };
            let proven_ads: Vec<Value> =
                lib.iter().filter(|a| proven(a)).take(6).cloned().collect();
            Ok(tk.page(
                obj(vec![
                    ("ideas", def(f.v("IDEAS"))),
                    ("pics", def(f.v("PICS"))),
                    ("sizes", def(f.v("SIZES"))),
                    ("chartStart", def(chart)),
                    ("proven", Some(Value::Array(proven_ads))),
                    ("approved", Some(json!(approved.len()))),
                    (
                        "approvedSizes",
                        Some(json!(
                            distinct(approved.iter().map(|a| g(a, "ratio").clone())).len()
                        )),
                    ),
                    ("picPrice", Some(json!("$0.01"))),
                ]),
                vec![],
            ))
        }
        (Kind::Views, "creatives.library") => {
            let params = arg;
            let s = |k: &str| {
                let v = g(params, k);
                if v.is_null() { "All".to_owned() } else { t(v) }
            };
            let (group, stage, want_proven) = (s("group"), s("stage"), truthy(g(params, "proven")));
            let list: Vec<Value> = lib
                .iter()
                .filter(|a| {
                    (group == "All" || is(g(a, "group"), &group))
                        && (stage == "All" || is(g(a, "stage"), &stage))
                        && (!want_proven || proven(a))
                })
                .cloned()
                .collect();
            let stages = f.v("LIB_STAGES");
            Ok(tk.page(
                json!({
                    "total": f.v("LIB_TOTAL"), "companies": f.v("LIB_COMPANIES"), "groups": f.v("LIB_GROUPS"), "stages": stages,
                    "consideration": or(g(stages, "Consideration"), &json!(0)),
                    "shown": lib.len(), "proven": count(lib, proven),
                }),
                list,
            ))
        }
        (Kind::Views, "creatives.approved") => (|| {
            let pictures = count(approved, |a| is(g(a, "kind"), "Picture"));
            let latest = approved
                .first()
                .map_or(Value::Null, |a| g(a, "when").clone());
            Ok(tk.page(
                json!({
                    "total": approved.len(), "pictures": pictures, "videos": approved.len() - pictures,
                    "places": parts(approved, "where", " · ", false)?,
                    "latest": if latest.is_null() { json!("") } else { latest },
                }),
                approved.to_vec(),
            ))
        })(),
        (Kind::Views, "creatives.swipes") => (|| {
            let swipes = f.a("SWIPES");
            let mut examples = Map::new();
            for l in LOOKS {
                examples.insert(
                    l.into(),
                    Value::Array(
                        lib.iter()
                            .filter(|a| is(g(a, "look"), l))
                            .take(2)
                            .cloned()
                            .collect(),
                    ),
                );
            }
            Ok(tk.page(
                obj(vec![
                    ("total", Some(json!(swipes.len()))),
                    (
                        "boards",
                        Some(json!(
                            distinct(swipes.iter().map(|s| g(s, "board").clone())).len()
                        )),
                    ),
                    ("sources", Some(json!(parts(swipes, "from", " · ", true)?))),
                    ("examples", Some(Value::Object(examples))),
                    ("fallback", def(at(lib, 0))),
                ]),
                swipes.to_vec(),
            ))
        })(),
        (Kind::Views, "creatives.video") => {
            let looks = if !f.a("CLIPS").is_empty() || !approved.is_empty() {
                looks_video()
            } else {
                looks_video()
                    .into_iter()
                    .filter(|l| {
                        let x = t(&l["t"]);
                        !(x.starts_with("Saved look") || x.starts_with("Like my last video"))
                    })
                    .collect()
            };
            Ok(tk.page(
                obj(vec![
                    ("shots", def(f.v("SHOTS"))),
                    ("moments", def(f.v("MOMENTS"))),
                    ("clips", def(f.v("CLIPS"))),
                    ("presenters", def(f.v("PRESENTERS"))),
                    ("looks", Some(Value::Array(looks))),
                    ("credit", def(f.v("FX_CREDIT"))),
                ]),
                vec![],
            ))
        }
        (Kind::Lists, "creatives.approvedList") => (|| {
            let mut list = vec![];
            for a in approved {
                list.push(json!({ "name": p(g(a, "ad"), "headline")?, "kind": g(a, "kind"), "size": g(a, "ratio"), "where": g(a, "where"), "when": g(a, "when") }));
            }
            Ok(table_page(
                tk,
                "Approved creatives",
                ["creative", "creatives"],
                vec![
                    col("name", "Creative", "text", 280, false),
                    col("kind", "Kind", "pick", 100, false),
                    col("size", "Size", "text", 90, false),
                    col("where", "Where it runs", "text", 180, false),
                    col("when", "Approved", "text", 100, false),
                ],
                &list,
            ))
        })(),
        (Kind::Actions, "creatives.tool.adlib") => {
            (|| {
                let ads = [
                    (
                        "1Password",
                        "Govern AI agents with intent-based access",
                        "Consideration",
                        24,
                    ),
                    ("Okta", "Deploy secure AI agents fast", "Awareness", 18),
                    ("Vanta", "SOC 2 in weeks, not months", "Conversion", 31),
                    (
                        "Drata",
                        "Continuous compliance, explained",
                        "Consideration",
                        12,
                    ),
                ];
                let list: Vec<Value> = ads.iter().map(|(c, h, s, r)| json!({ "company": c, "headline": h, "stage": s, "runs": r })).collect();
                Ok(table_page(
                    tk,
                    &format!("Ads · {}", t(p(arg, "q")?)),
                    ["ad", "ads"],
                    vec![
                        col("company", "Company", "text", 150, false),
                        col("headline", "Headline", "text", 340, false),
                        col("stage", "Stage", "pick", 130, false),
                        col("runs", "Ran as", "number", 90, true),
                    ],
                    &list,
                ))
            })()
        }
        (Kind::Actions, "creatives.tool.resize") => (|| {
            let sizes = [
                ("1:1", "LinkedIn · Meta feed"),
                ("4:5", "LinkedIn · Meta feed"),
                ("1.91:1", "LinkedIn · Google display"),
                ("9:16", "Meta stories"),
            ];
            let list: Vec<Value> = sizes
                .iter()
                .map(|(s, w)| json!({ "size": s, "where": w, "state": "Made" }))
                .collect();
            Ok(table_page(
                tk,
                &format!("Sizes · {}", t(p(arg, "pic")?)),
                ["size", "sizes"],
                vec![
                    col("size", "Size", "text", 120, false),
                    col("where", "Where", "text", 200, false),
                    col("state", "State", "pick", 120, false),
                ],
                &list,
            ))
        })(),
        _ => return None,
    };
    Some(out)
}
