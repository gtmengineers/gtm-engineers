//! `lib/lp-designs.ts` + `lib/lp-samples.ts`: full-page designs for the New page gallery, and the sample words they use.
//!
//! The designs are data: `designs_data.json` is compiled from the TS by `vectors/gen-designs.mts`, which runs every
//! design through `fromDesign` (the design's own sections plus the page type's recipe sections, layouts picked) with
//! marker seeds. A field is a template string with the seed's slots (`⟦YOU⟧`, `⟦OFFER:lower⟧`, `⟦BUYER⟧`,
//! `⟦PROOFTITLE⟧`, `⟦PROOFBODY⟧`, `⟦customers⟧` = the first 8 customers, one per line), or
//! `{ t, if_empty: { FIELD: template } }` where the TS falls back when that seed field is empty. Re-run the generator
//! after changing the TS designs. `designs_samples.json` is `lp-samples.ts` (FIRMS, TOPICS, TIME_ROWS).
use crate::lp::{Seed, js, part_id, sid};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

static DATA: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("designs_data.json")).expect("designs_data.json")
});
static SAMPLES: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("designs_samples.json")).expect("designs_samples.json")
});

// ---- lp-samples ------------------------------------------------------------------------------------------------------------
/// FIRMS: made-up companies for logo strips, quotes and stories.
pub fn firms() -> Vec<String> {
    js::strs(&SAMPLES["firms"])
}
/// TOPICS: topic key → Topic (`{ key, shot, stats, quotes, benefits, problem, story, people, compare, learn, guide }`).
pub fn topics() -> &'static Value {
    &SAMPLES["topics"]
}
/// TIME_ROWS: a report picture's "where the time goes" bars, per topic.
pub fn time_rows() -> &'static Value {
    &SAMPLES["timeRows"]
}
/// The topic for a key (analytics when unknown).
pub fn topic_of(k: Option<&str>) -> &'static Value {
    k.and_then(|k| topics().get(k))
        .unwrap_or(&SAMPLES["topics"]["analytics"])
}
/// The hero's product picture words for a topic, with the fields each picture kind draws.
pub fn shot_for(t: &Value, mock: &str, title: Option<&str>) -> Value {
    let rows = |n: usize, src: &Value| {
        js::s(src)
            .split('\n')
            .take(n)
            .collect::<Vec<_>>()
            .join("\n")
    };
    let tt = title.map_or_else(|| js::s(&t["shot"]["title"]), String::from);
    let sh = &t["shot"];
    match mock {
        "dashboard" | "mobile" => {
            json!({ "mock": mock, "shot_title": tt, "kpis": sh["kpis"], "rows": rows(3, &sh["rows"]) })
        }
        "analytics" => json!({ "mock": mock, "shot_title": tt, "kpis": sh["kpis"] }),
        "pipeline" => json!({ "mock": mock, "shot_title": tt, "rows": rows(6, &sh["rows"]) }),
        "report" => {
            let tr = time_rows()
                .get(js::s(&t["key"]))
                .filter(|x| !x.is_null())
                .map_or_else(|| rows(3, &sh["rows"]), js::s);
            json!({ "mock": mock, "shot_title": tt, "kpis": sh["kpis"], "rows": tr })
        }
        "table" => json!({ "mock": mock, "shot_title": tt, "rows": rows(5, &sh["rows"]) }),
        "chat" => json!({ "mock": mock, "shot_title": tt, "rows": rows(3, &sh["rows"]) }),
        "map" => json!({ "mock": mock, "shot_title": tt, "kpis": sh["kpis"], "rows": sh["sites"] }),
        "calendar" => {
            json!({ "mock": mock, "shot_title": tt, "rows": js::s(&sh["cal"]).split('\n').map(|x| format!("{x} | | | ")).collect::<Vec<_>>().join("\n") })
        }
        _ => json!({ "mock": mock, "shot_title": tt }),
    }
}
/// Eight made-up logos for a topic (a different run of FIRMS per topic).
pub fn firms_for(t: &Value) -> Vec<String> {
    let i = topics()
        .as_object()
        .and_then(|m| m.keys().position(|k| t["key"] == k.as_str()))
        .map_or(usize::MAX, |i| i * 2);
    let f = firms();
    // JS: indexOf -1 → i = -2 → slice(-2) + slice(0, -2).
    let i = if i == usize::MAX {
        f.len() - 2
    } else {
        i.min(f.len())
    };
    f[i..]
        .iter()
        .chain(f[..i].iter())
        .take(8)
        .cloned()
        .collect()
}

// ---- lp-designs -----------------------------------------------------------------------------------------------------------
/// DESIGN_TYPES: the gallery's page types, `[{ key, label }]`.
pub fn design_types() -> &'static Value {
    &DATA["types"]
}
pub fn design_type_label(k: &str) -> String {
    design_types()
        .as_array()
        .and_then(|a| a.iter().find(|t| t["key"] == k))
        .map_or(k.to_string(), |t| js::s(&t["label"]))
}
fn all() -> &'static [Value] {
    DATA["designs"].as_array().map_or(&[], Vec::as_slice)
}
pub fn design_keys() -> Vec<&'static str> {
    all().iter().filter_map(|d| d["key"].as_str()).collect()
}
/// A design's gallery card: `{ key, type, name, hint, topic }`.
fn card(d: &Value) -> Value {
    json!({ "key": d["key"], "type": d["type"], "name": d["name"], "hint": d["hint"], "topic": d["topic"] })
}
/// Every design (gallery cards), in order.
pub fn designs() -> Vec<Value> {
    all().iter().map(card).collect()
}
pub fn designs_for(kind: &str) -> Vec<Value> {
    all()
        .iter()
        .filter(|d| d["type"] == kind)
        .map(card)
        .collect()
}
/// The design's own palette (the gallery's swatch dots); "" when none.
pub fn design_theme(key: &str) -> String {
    all()
        .iter()
        .find(|d| d["key"] == key)
        .map_or(String::new(), |d| js::s(&d["theme"]))
}

static SLOT: LazyLock<Regex> = LazyLock::new(|| Regex::new("⟦([A-Za-z]+)(:lower)?⟧").expect("re"));
fn seed_field<'a>(s: &'a Seed, f: &str) -> &'a str {
    match f {
        "YOU" => &s.you,
        "OFFER" => &s.offer,
        "BUYER" => &s.buyer,
        "PROOFTITLE" => &s.proof_title,
        "PROOFBODY" => &s.proof_body,
        _ => "",
    }
}
fn is_empty(s: &Seed, f: &str) -> bool {
    if f == "customers" {
        s.customers.is_empty()
    } else {
        seed_field(s, f).is_empty()
    }
}
fn fill(t: &str, s: &Seed) -> String {
    SLOT.replace_all(t, |c: &regex::Captures| {
        if &c[1] == "customers" {
            return s
                .customers
                .iter()
                .take(8)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n");
        }
        let v = seed_field(s, &c[1]);
        if c.get(2).is_some() {
            v.to_lowercase()
        } else {
            v.to_string()
        }
    })
    .into_owned()
}
fn field(v: &Value, s: &Seed) -> String {
    match v {
        Value::Object(o) => {
            let alt = o
                .get("if_empty")
                .and_then(Value::as_object)
                .and_then(|m| m.iter().find(|(f, _)| is_empty(s, f)).map(|(_, t)| t));
            fill(&js::s(alt.unwrap_or(&o["t"])), s)
        }
        _ => fill(&js::s(v), s),
    }
}
fn fill_value(v: &Value, s: &Seed) -> Value {
    match v {
        Value::String(x) => json!(fill(x, s)),
        Value::Array(a) => Value::Array(a.iter().map(|x| fill_value(x, s)).collect()),
        Value::Object(o) => Value::Object(
            o.iter()
                .map(|(k, x)| (k.clone(), fill_value(x, s)))
                .collect(),
        ),
        _ => v.clone(),
    }
}
static TAG_FB: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{\{[^}]*\|([^}]*)\}\}").expect("re"));
/// A new page from a design (TS `fromDesign(key, seed, now, { brandColors })`): real section ids, the design's parts
/// re-keyed onto them. Unknown keys take the first design.
pub fn from_design(key: &str, seed: &Value, now_ms: i64, brand_colors: bool) -> Value {
    let d = all()
        .iter()
        .find(|d| d["key"] == key)
        .or_else(|| all().first())
        .cloned()
        .unwrap_or(Value::Null);
    let s = Seed::from(seed);
    let mut sections: Vec<Value> = d["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| {
            let f: Map<String, Value> = x["f"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(k, v)| (k.clone(), field(v, &s)))
                .filter(|(_, v)| !v.is_empty())
                .map(|(k, v)| (k, json!(v)))
                .collect();
            let mut m = Map::new();
            m.insert("kind".into(), x["kind"].clone());
            m.insert("f".into(), Value::Object(f));
            if !x["layout"].is_null() {
                m.insert("layout".into(), x["layout"].clone());
            }
            m.insert("id".into(), json!(sid(now_ms)));
            Value::Object(m)
        })
        .collect();
    let hi = sections.iter().position(|x| x["kind"] == "hero");
    if let Some(h) = hi
        && brand_colors
        && js::truthy(&sections[h]["f"]["theme"])
    {
        sections[h]["f"]["colors"] = json!("brand");
    }
    let mut parts = Map::new();
    for (k, r) in d["parts"].as_object().into_iter().flatten() {
        let mut it = k.split('.');
        let (pos, f) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
        if let Some(sec) = pos.parse::<usize>().ok().and_then(|p| sections.get(p))
            && !f.is_empty()
        {
            parts.insert(part_id(&js::s(&sec["id"]), f), fill_value(r, &s));
        }
    }
    // Every design personalises: with no parts of its own, the customer's Claude writes the hero's headline and sub
    // for each company, so a company page is never a copy of the base page.
    if parts.is_empty() {
        parts = company_parts(&sections);
    }
    let hero = hi.map_or(Value::Null, |h| sections[h].clone());
    let head: Vec<String> = [&hero["f"]["headline"], &hero["f"]["accent"]]
        .into_iter()
        .filter(|v| js::truthy(v))
        .map(js::s)
        .collect();
    let title = TAG_FB
        .replace_all(&format!("{} · {}", head.join(" "), s.you), "$1")
        .replace(['“', '”'], "");
    let description = if hero["f"]["sub"].is_null() {
        String::new()
    } else {
        TAG_FB
            .replace_all(&js::s(&hero["f"]["sub"]), "$1")
            .into_owned()
    };
    let iso = js::iso(now_ms);
    json!({ "name": d["name"], "template": d["type"], "design": d["key"], "status": "draft", "sections": sections, "parts": parts,
        "seo": { "title": title, "description": description }, "source": { "kind": "template" }, "createdAt": iso, "updatedAt": iso })
}

/// The parts the customer's Claude writes per company when a page has none: the hero's headline and the line under it.
pub fn company_parts(sections: &[Value]) -> Map<String, Value> {
    let mut out = Map::new();
    let Some(h) = sections.iter().find(|x| x["kind"] == "hero") else {
        return out;
    };
    let id = js::s(&h["id"]);
    let accent = if js::truthy(&h["f"]["accent"]) {
        format!(
            " It runs on into the colored words “{}”, so it must read on into them.",
            js::s(&h["f"]["accent"])
        )
    } else {
        String::new()
    };
    if h["f"].get("headline").is_some() {
        out.insert(
            part_id(&id, "headline"),
            crate::lp::claude(
                &format!(
                    "Rewrite the headline for this company: name them or the problem research found, tied to what we sell.{accent} Under 10 words."
                ),
                80,
            ),
        );
    }
    if h["f"].get("sub").is_some() {
        out.insert(
            part_id(&id, "sub"),
            crate::lp::claude(
                "One sentence on what changes for this company, from their research. No numbers we can’t source.",
                160,
            ),
        );
    }
    out
}
