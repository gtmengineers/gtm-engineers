//! `lib/lp-publish-check.ts`: a page can't go live on our hosting while it still carries the sample proof every design
//! and new section starts with (made-up people and companies, quotes, logos, numbers, prices, dates) or a placeholder
//! ("[Customer 1]", "Your company", example.com links). The sample corpus is data: `publish_check.json` is built from
//! the TS designs and samples by `vectors/gen-publish-check.mts`, which also writes the vectors this is checked against.
use crate::lp::{js, kind_label, lines};
use regex::Regex;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::LazyLock;

/// Fields that are never words a visitor reads as a claim: links, looks, form fields, buttons, the legal line.
const SKIP: &[&str] = &[
    "link",
    "link2",
    "image",
    "illo",
    "video",
    "theme",
    "look",
    "colors",
    "mock",
    "bg",
    "fields",
    "button",
    "button2",
    "form_title",
    "legal",
    "legal_links",
    "rows",
    "shot_title",
    "edition",
    "length",
    "partner",
];
/// Fields that hold proof: any line left from a sample is flagged, number or not.
fn proof(kind: &str, key: &str) -> bool {
    let ks: &[&str] = match kind {
        "hero" => &["logos", "kpis", "stats"],
        "logos" => &["names", "quote", "who"],
        "case" => &[
            "title", "body", "metric", "quote", "who", "stats", "before", "after", "cases",
        ],
        "quote" => &["quote", "who", "items"],
        "numbers" => &["items"],
        "speakers" => &["items", "when"],
        "pricing" => &["plans"],
        _ => &[],
    };
    ks.contains(&key)
}

struct Corpus {
    exact: HashSet<String>,
    loose: Vec<Regex>,
    names: Option<Regex>,
    firms: Option<Regex>,
}
fn alt(xs: &Value) -> Option<Regex> {
    let xs: Vec<String> = xs
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .map(regex::escape)
        .collect();
    if xs.is_empty() {
        return None;
    }
    // JS `\b` is the ASCII word boundary.
    Regex::new(&format!(r"(?-u:\b)({})(?-u:\b)", xs.join("|"))).ok()
}
static CORPUS: LazyLock<Corpus> = LazyLock::new(|| {
    let d: Value =
        serde_json::from_str(include_str!("publish_check.json")).expect("publish_check.json");
    Corpus {
        exact: d["exact"]
            .as_object()
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default(),
        loose: d["loose"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|r| r.as_str().and_then(|r| Regex::new(r).ok()))
            .collect(),
        names: alt(&d["names"]),
        firms: alt(&d["firms"]),
    }
});
static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{\{[^}]*\}\}").expect("re"));
static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("re"));
static PLACEHOLDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[[A-Z][^\]]{1,60}\]").expect("re"));
static YOURS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b)(Your company|What you sell)(?-u:\b)").expect("re"));
static EXAMPLE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"/(@)?example(?-u:\b)").expect("re"));

fn norm(t: &str) -> String {
    let t = TAG.replace_all(t, "{}");
    js::trim(&WS.replace_all(&t, " ")).to_lowercase()
}

/// What a field still has from the samples, in a few words.
fn finds(c: &Corpus, kind: &str, key: &str, value: &str) -> Vec<String> {
    let mut out = vec![];
    if let Some(m) = PLACEHOLDER.find(value) {
        out.push(format!("placeholder {}", m.as_str()));
    }
    if YOURS.is_match(&TAG.replace_all(value, "")) {
        out.push("placeholder “Your company”".into());
    }
    if key == "social" && EXAMPLE.is_match(value) {
        out.push("sample social links".into());
        return out;
    }
    if SKIP.contains(&key) {
        return out;
    }
    let nm = c.names.as_ref().and_then(|r| r.captures(value));
    if let Some(m) = &nm {
        out.push(format!("sample person {}", &m[1]));
    }
    let fm = c.firms.as_ref().and_then(|r| r.captures(value));
    if let Some(m) = &fm {
        out.push(format!("sample company {}", &m[1]));
    }
    if nm.is_some() || fm.is_some() {
        return out;
    }
    let is_proof = proof(kind, key);
    for l in lines(&json!(value)) {
        let n = norm(&l);
        if !c.exact.contains(&n) && !c.loose.iter().any(|r| r.is_match(&n)) {
            continue;
        }
        out.push(
            if is_proof {
                if kind == "pricing" {
                    "sample prices"
                } else if kind == "speakers" && key == "when" {
                    "sample date"
                } else {
                    "sample proof"
                }
            } else {
                "made-up claim"
            }
            .into(),
        );
        out.push(if js::len(&l) > 48 {
            format!("“{}…”", js::cut(&l, 46))
        } else {
            format!("“{l}”")
        });
        break;
    }
    out
}

/// Everything still left from the samples, one row per section (hidden sections and draft versions skipped):
/// `[{ sid, section, what }]`. The demo page (`sample`) and a page on the customer's own site have none.
pub fn publish_check(page: &Value) -> Vec<Value> {
    if js::truthy(&page["sample"]) || js::truthy(&page["site"]) {
        return vec![];
    }
    let c = &*CORPUS;
    let mut out = vec![];
    let empty = vec![];
    let sections = page["sections"].as_array().unwrap_or(&empty);
    let mut push = |s: &Value, f: &Value, place: &str| {
        let kind = js::s(&s["kind"]);
        let mut what: Vec<String> = vec![];
        for (k, v) in f.as_object().into_iter().flatten() {
            if let Some(v) = v.as_str() {
                for w in finds(c, &kind, k, v) {
                    if !what.contains(&w) {
                        what.push(w);
                    }
                }
            }
        }
        if !what.is_empty() {
            let label = kind_label().get(&kind).map_or("undefined".into(), js::s);
            what.truncate(3);
            out.push(json!({ "sid": s["id"], "section": format!("{label}{place}"), "what": what.join(" · ") }));
        }
    };
    for s in sections {
        if !js::truthy(&s["hidden"]) {
            push(s, &s["f"], "");
        }
    }
    for v in page["versions"].as_array().into_iter().flatten() {
        if v["status"] == "draft" {
            continue;
        }
        for (sid, o) in v["overrides"].as_object().into_iter().flatten() {
            let Some(s) = sections.iter().find(|x| x["id"].as_str() == Some(sid)) else {
                continue;
            };
            if o["fields"].is_null()
                || !o["fields"].is_object() && !js::truthy(&o["fields"])
                || (js::truthy(&s["hidden"]) && o["hidden"] != json!(false))
                || js::truthy(&o["hidden"])
            {
                continue;
            }
            let f: serde_json::Map<String, Value> = o["fields"]
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(_, x)| x.is_string())
                .map(|(k, x)| (k.clone(), x.clone()))
                .collect();
            push(s, &Value::Object(f), &format!(" · {}", js::s(&v["name"])));
        }
    }
    out
}

/// A link that works on a page as it is saved: http(s), mailto:, tel:, #section, /path or a logo tag. Tags inside an
/// address ("https://acme.com/{{company.name|you}}") count as words.
pub fn link_works(link: &str) -> bool {
    static LOGO: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\{\{(company\.logo|you\.customer_logo)(\|[^{}]*)?\}\}$").expect("re")
    });
    const MARK: &str = "\u{1}";
    let v = js::trim(link);
    LOGO.is_match(v) || crate::render::helpers::link(&TAG.replace_all(v, "x"), MARK) != MARK
}
/// Links a visitor could click or see that don't work, one row per field, as `publish_check` lists sample words. The
/// words typed are kept in the draft; the page doesn't go live with them (it would show a dead "#" link).
pub fn link_problems(page: &Value) -> Vec<Value> {
    if js::truthy(&page["sample"]) {
        return vec![];
    }
    let mut out = vec![];
    let empty = vec![];
    let sections = page["sections"].as_array().unwrap_or(&empty);
    let mut push = |s: &Value, f: &Value, place: &str| {
        let kind = js::s(&s["kind"]);
        for fl in crate::lp::fields()[kind.as_str()]
            .as_array()
            .unwrap_or(&empty)
        {
            let v = f[js::s(&fl["key"]).as_str()].as_str().unwrap_or("");
            if !js::truthy(&fl["link"]) || js::trim(v).is_empty() || link_works(v) {
                continue;
            }
            let label = kind_label().get(&kind).map_or(String::new(), js::s);
            let short = if js::len(v) > 48 {
                format!("{}…", js::cut(v, 46))
            } else {
                v.into()
            };
            out.push(json!({ "sid": s["id"], "section": format!("{label}{place}"), "what": format!("{} “{short}”", js::s(&fl["label"])), "link": true }));
        }
    };
    for s in sections.iter().filter(|s| !js::truthy(&s["hidden"])) {
        push(s, &s["f"], "");
    }
    for v in page["versions"].as_array().into_iter().flatten() {
        if v["status"] == "draft" {
            continue;
        }
        for (sid, o) in v["overrides"].as_object().into_iter().flatten() {
            if let Some(s) = sections.iter().find(|x| x["id"].as_str() == Some(sid))
                && !js::truthy(&o["hidden"])
                && (!js::truthy(&s["hidden"]) || o["hidden"] == json!(false))
            {
                push(s, &o["fields"], &format!(" · {}", js::s(&v["name"])));
            }
        }
    }
    out
}
/// "This link won't work: Top of the page, Button link “acme demo”. Use …".
pub fn link_line(ps: &[Value]) -> String {
    let which: Vec<String> = ps
        .iter()
        .map(|p| format!("{}, {}", js::s(&p["section"]), js::s(&p["what"])))
        .collect();
    format!(
        "{}: {}. Use a web address (https://…), a #section, an email address or tel: and a number.",
        if ps.len() == 1 {
            "This link won’t work"
        } else {
            "These links won’t work"
        },
        which.join("; ")
    )
}

/// "2 sections have sample words left: Top of the page, Pricing".
pub fn problem_line(ps: &[Value]) -> String {
    let names: Vec<String> = ps.iter().take(3).map(|p| js::s(&p["section"])).collect();
    format!(
        "{} {} sample words left: {}{}",
        ps.len(),
        if ps.len() == 1 {
            "section has"
        } else {
            "sections have"
        },
        names.join(", "),
        if ps.len() > 3 { "…" } else { "" }
    )
}
