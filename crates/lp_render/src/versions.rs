//! `lib/lp-versions.ts`: audience versions of a landing page and which one a visitor sees (`resolve`), overrides,
//! the rule/stage → versions migration (`fold_rules`) and cleaning untrusted audiences. Pages, versions, visitors and
//! the resolve context are `serde_json::Value` objects shaped like the TS types.
//!
//! The TS `ResolveCtx.tokenToAccount` is a function; here `ctx.tokenToAccount` is an object `{ token: accountId }`.
use crate::lp::js;
use crate::proof::{WS, fill_proof, re, target_of};
use crate::tags::{fill_tags, migrate_text};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

pub const BASE_ID: &str = "base";
/// Version colors, in the order new versions take them: (name, hex). Base is always the gray.
pub const PALETTE: [(&str, &str); 10] = [
    ("Gray", "#8a8a99"),
    ("Amber", "#d97706"),
    ("Teal", "#0e7490"),
    ("Violet", "#7c3aed"),
    ("Pink", "#db2777"),
    ("Green", "#15803d"),
    ("Blue", "#2563eb"),
    ("Red", "#dc2626"),
    ("Brown", "#92400e"),
    ("Indigo", "#4f46e5"),
];
pub const BASE_COLOR: &str = "#8a8a99";
pub const COMPANY_COLOR: &str = "#7c3aed";
pub const DEFAULT_HOLDOUT: i64 = 20;
pub const COND_FIELDS: [&str; 9] = [
    "industry",
    "size",
    "title",
    "list",
    "tier",
    "stage",
    "utm_source",
    "utm_campaign",
    "country",
];

fn norm(v: &Value) -> String {
    js::trim(&js::s(v)).to_lowercase()
}
fn nstr(v: &str) -> String {
    js::trim(v).to_lowercase()
}
/// FNV-1a 32-bit over UTF-16 code units, as 0..99.
pub fn bucket(s: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for u in s.encode_utf16() {
        h ^= u32::from(u);
        h = h.wrapping_mul(0x0100_0193);
    }
    h % 100
}
pub fn in_holdout(cookie_id: &str, page_id: &str, pct: f64) -> bool {
    pct > 0. && f64::from(bucket(&format!("{cookie_id}:{page_id}"))) < pct
}
static WSR: LazyLock<Regex> = LazyLock::new(|| re(&format!("[{WS}]+")));
fn title_case(s: &str) -> String {
    let t = WSR.replace_all(js::trim(s), " ").into_owned();
    let mut out = String::new();
    let mut at_start = true;
    for c in t.chars() {
        if at_start && !js::is_ws(c) {
            out.extend(c.to_uppercase());
        } else {
            out.push(c);
        }
        at_start = js::is_ws(c);
    }
    out
}
fn stage_word(k: &str) -> Option<&'static str> {
    Some(match k {
        "target" => "Target",
        "aware" => "Aware",
        "interested" => "Interested",
        "sales" => "With sales",
        "opportunity" => "Opportunity",
        "won" => "Customer",
        _ => return None,
    })
}
fn country(s: &Value) -> String {
    let n = norm(s);
    let a = match n.as_str() {
        "us" | "usa" => "united states",
        "uk" | "gb" => "united kingdom",
        "in" => "india",
        "de" => "germany",
        "fr" => "france",
        "ca" => "canada",
        "au" => "australia",
        "sg" => "singapore",
        "nl" => "netherlands",
        "ie" => "ireland",
        _ => return n,
    };
    a.into()
}
fn list(v: &Value) -> Vec<String> {
    js::strs(v)
        .iter()
        .map(|x| js::trim(x).to_string())
        .filter(|x| !x.is_empty())
        .collect()
}
fn or_words(v: &[String]) -> String {
    if v.len() <= 2 {
        v.join(" or ")
    } else {
        format!("{} or {}", v[..v.len() - 1].join(", "), v[v.len() - 1])
    }
}

/// A letter for a new version: the first letter of its name not yet used (B is the base).
pub fn letter_for(name: &str, taken: &[String]) -> String {
    let mut used: Vec<String> = vec!["B".into()];
    used.extend(taken.iter().map(|x| x.to_uppercase()));
    for c in format!("{}ACDEFGHIJKLMNOPQRSTUVWXYZ", name.to_uppercase()).chars() {
        if c.is_ascii_uppercase() && !used.contains(&c.to_string()) {
            return c.to_string();
        }
    }
    (taken.len() + 1).to_string()
}
/// The next palette color no version uses (wraps). `versions`: an array of `{ color }`.
pub fn color_for(versions: &Value) -> String {
    let vs = versions.as_array().cloned().unwrap_or_default();
    let used: Vec<String> = vs
        .iter()
        .map(|v| js::s(&v["color"]).to_lowercase())
        .collect();
    PALETTE[1..]
        .iter()
        .find(|p| !used.contains(&p.1.to_string()))
        .unwrap_or(&PALETTE[1 + vs.len() % (PALETTE.len() - 1)])
        .1
        .to_string()
}
pub fn is_audience(r: &Value) -> bool {
    r["rules"].is_array()
}

// ---- matching -------------------------------------------------------------------------------------------------------------
/// What the audience rules read (TS `Facts`): industry, size, title, lists, tier, stage, utmSource, utmCampaign, country.
fn cond_hit(c: &Value, f: &Value) -> bool {
    let vals: Vec<String> = list(&c["values"]).iter().map(|x| nstr(x)).collect();
    let has = |k: &str| vals.contains(&norm(&f[k]));
    match c["field"].as_str().unwrap_or("") {
        "industry" => {
            let i = norm(&f["industry"]);
            !i.is_empty()
                && vals
                    .iter()
                    .any(|v| !v.is_empty() && (i.contains(v.as_str()) || v.contains(i.as_str())))
        }
        "size" => {
            let size = js::number(&f["size"]);
            if !js::truthy(&f["size"]) {
                return false;
            }
            (c["min"].is_null() || size >= js::number(&c["min"]))
                && (c["max"].is_null() || size <= js::number(&c["max"]))
                && (!c["min"].is_null() || !c["max"].is_null())
        }
        "title" => {
            let t = norm(&f["title"]);
            !t.is_empty() && vals.iter().any(|v| !v.is_empty() && t.contains(v.as_str()))
        }
        "list" => js::strs(&f["lists"])
            .iter()
            .any(|l| vals.contains(&nstr(l))),
        "tier" => js::truthy(&f["tier"]) && has("tier"),
        "stage" => js::truthy(&f["stage"]) && has("stage"),
        "utm_source" => js::truthy(&f["utmSource"]) && has("utmSource"),
        "utm_campaign" => js::truthy(&f["utmCampaign"]) && has("utmCampaign"),
        "country" => {
            let c0 = country(&f["country"]);
            !c0.is_empty()
                && list(&c["values"])
                    .iter()
                    .any(|v| country(&Value::String(v.clone())) == c0)
        }
        _ => false,
    }
}
/// A rule in plain words: "Industry is Manufacturing", "Company size 200–5,000".
pub fn cond_words(c: &Value) -> String {
    let v = list(&c["values"]);
    match c["field"].as_str().unwrap_or("") {
        "industry" => format!("Industry is {}", or_words(&v)),
        "size" => {
            let (mn, mx) = (&c["min"], &c["max"]);
            if !mn.is_null() && !mx.is_null() {
                format!(
                    "Company size {}–{}",
                    js::locale(js::number(mn)),
                    js::locale(js::number(mx))
                )
            } else if !mn.is_null() {
                format!("Company size {}+", js::locale(js::number(mn)))
            } else {
                format!(
                    "Company size up to {}",
                    js::locale(if mx.is_null() { 0. } else { js::number(mx) })
                )
            }
        }
        "title" => format!("Job title contains {}", or_words(&v)),
        "list" => if v.len() > 1 {
            "On one of the chosen account lists"
        } else {
            "On the chosen account list"
        }
        .into(),
        "tier" => format!("Tier is {}", or_words(&v)),
        "stage" => format!(
            "Stage is {}",
            or_words(
                &v.iter()
                    .map(|x| stage_word(x).map_or(x.clone(), String::from))
                    .collect::<Vec<_>>()
            )
        ),
        "utm_source" => format!("Ad source is {}", or_words(&v)),
        "utm_campaign" => format!("Campaign is {}", or_words(&v)),
        "country" => format!("Country is {}", or_words(&v)),
        _ => String::new(),
    }
}
/// The audience in plain words ("Nobody yet" when empty).
pub fn audience_words(a: &Value) -> String {
    let parts: Vec<String> = a["rules"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| {
            if is_audience(r) {
                format!("({})", audience_words(r))
            } else {
                cond_words(r)
            }
        })
        .collect();
    let s = parts.join(if a["match"] == "all" { " and " } else { " or " });
    if s.is_empty() { "Nobody yet".into() } else { s }
}
fn hit_words(c: &Value, f: &Value) -> String {
    let v = list(&c["values"]);
    let v0 = v.first().cloned().unwrap_or_else(|| "undefined".into());
    let field = c["field"].as_str().unwrap_or("");
    if field == "industry" && js::truthy(&f["industry"]) {
        return format!("Industry is {}", js::trim(&js::s(&f["industry"])));
    }
    if field == "title" {
        let x = norm(&f["title"]);
        let p = v
            .iter()
            .find(|y| x.contains(nstr(y).as_str()) || nstr(y).contains(x.as_str()))
            .cloned()
            .unwrap_or(v0);
        return format!("Job title contains {p}");
    }
    let key = match field {
        "stage" => "stage",
        "tier" => "tier",
        "utm_source" => "utmSource",
        "utm_campaign" => "utmCampaign",
        "country" => "country",
        _ => return cond_words(c),
    };
    let want = norm(&f[key]);
    let pick = v
        .iter()
        .find(|y| nstr(y) == want)
        .cloned()
        .unwrap_or_else(|| {
            if field == "country" && !f["country"].is_null() {
                js::s(&f["country"])
            } else {
                v0
            }
        });
    let mut c2 = js::o(c);
    c2.insert("values".into(), json!([pick]));
    cond_words(&Value::Object(c2))
}
/// Does the audience match these facts? The plain words of what matched, or None. Empty audiences never match.
pub fn match_audience(a: &Value, f: &Value) -> Option<String> {
    let rules = a["rules"].as_array().cloned().unwrap_or_default();
    if rules.is_empty() {
        return None;
    }
    let hits: Vec<Option<String>> = rules
        .iter()
        .map(|r| {
            if is_audience(r) {
                match_audience(r, f)
            } else if cond_hit(r, f) {
                Some(hit_words(r, f))
            } else {
                None
            }
        })
        .map(|h| h.filter(|x| !x.is_empty()))
        .collect();
    if a["match"] == "any" {
        return hits.into_iter().flatten().next();
    }
    if hits.iter().all(Option::is_some) {
        Some(hits.into_iter().flatten().collect::<Vec<_>>().join(" and "))
    } else {
        None
    }
}

// ---- overrides --------------------------------------------------------------------------------------------------------------
/// Base sections with a version's overrides applied: `{ sections, changed, hidden }`. `v` Null = no version; `lib`: the
/// resolve context (`proof`, `ebooks`) or Null.
pub fn apply_overrides(sections: &Value, v: &Value, keep_hidden: bool, lib: &Value) -> Value {
    let (mut changed, mut hidden, mut out): (Vec<String>, Vec<String>, Vec<Value>) =
        (vec![], vec![], vec![]);
    let has_v = !v.is_null();
    let proof = &lib["proof"];
    let extra = js::truthy(&v["name"]).then(|| json!({ "industries": [v["name"]] }));
    let target =
        (!proof.is_null() && has_v).then(|| target_of(Some(&v["audience"]), extra.as_ref()));
    for s0 in sections.as_array().into_iter().flatten() {
        let mut s = s0.clone();
        let asset = js::s(&s0["f"]["asset"]);
        let eb = if !lib["ebooks"].is_null() && s0["kind"] == "asset" && !asset.is_empty() {
            lib["ebooks"].get(&asset).filter(|e| !e.is_null())
        } else {
            None
        };
        if let Some(eb) = eb {
            let sid = js::s(&s0["id"]);
            let ex = v["overrides"][&sid]["fields"]["edition_id"]
                .as_str()
                .map(String::from)
                .or_else(|| s0["f"]["edition_id"].as_str().map(String::from));
            let ver = if js::truthy(&v["id"]) { Some(v) } else { None };
            let ed = crate::ebook::edition_for(eb, ver, ex.as_deref());
            let mut f = js::o(&s0["f"]);
            f.insert(
                "edition_id".into(),
                if ed.is_null() {
                    json!(crate::ebook::BASE_EDITION)
                } else {
                    ed["id"].clone()
                },
            );
            if !ed.is_null() && !js::truthy(&s0["f"]["edition"]) {
                f.insert("edition".into(), ed["name"].clone());
            }
            s["f"] = Value::Object(f);
        }
        let sid = js::s(&s["id"]);
        let o = &v["overrides"][&sid];
        if o.is_null() {
            out.push(s);
            continue;
        }
        let mut f = js::o(&s["f"]);
        let mut diff = false;
        let pf = target
            .as_ref()
            .and_then(|t| fill_proof(&js::s(&s["kind"]), Some(&o["proof"]), Some(proof), t));
        if let Some(pf) = &pf {
            for (k, val) in pf["fields"].as_object().into_iter().flatten() {
                if !js::has(&o["fields"], k) && f.get(k) != Some(val) {
                    f.insert(k.clone(), val.clone());
                    diff = true;
                }
            }
        }
        for (k, val) in o["fields"].as_object().into_iter().flatten() {
            if val.is_string() && f.get(k) != Some(val) {
                f.insert(k.clone(), val.clone());
                diff = true;
            }
        }
        for (ik, fk) in [("url", "image"), ("illo", "illo")] {
            let x = &o["image"][ik];
            if js::truthy(x) && f.get(fk) != Some(x) {
                f.insert(fk.into(), x.clone());
                diff = true;
            }
        }
        if o["proof"].as_array().is_some_and(|a| !a.is_empty()) {
            diff = true;
        }
        if js::truthy(&o["hidden"]) {
            hidden.push(sid);
            if keep_hidden {
                let mut m = js::o(&s);
                m.insert("f".into(), Value::Object(f));
                m.insert("hidden".into(), json!(true));
                out.push(Value::Object(m));
            }
            continue;
        }
        if o["hidden"] == false && js::truthy(&s["hidden"]) {
            let mut m = js::o(&s);
            m.shift_remove("hidden");
            m.insert("f".into(), Value::Object(f));
            changed.push(sid);
            out.push(Value::Object(m));
            continue;
        }
        if diff {
            changed.push(sid);
            let mut m = js::o(&s);
            m.insert("f".into(), Value::Object(f));
            out.push(Value::Object(m));
        } else {
            out.push(s);
        }
    }
    json!({ "sections": out, "changed": changed, "hidden": hidden })
}
/// Deep-merge a PATCH of overrides: `null` removes a section's override or one field; empty overrides are dropped.
pub fn merge_overrides(cur: &Value, patch: &Value) -> Value {
    let mut out = js::o(cur);
    for (sid, p) in patch.as_object().into_iter().flatten() {
        if p.is_null() {
            out.shift_remove(sid);
            continue;
        }
        let mut o = out.get(sid).map(js::o).unwrap_or_default();
        if js::truthy(&p["fields"]) {
            let mut fl = js::o(o.get("fields").unwrap_or(&Value::Null));
            for (k, v) in p["fields"].as_object().into_iter().flatten() {
                if v.is_null() {
                    fl.shift_remove(k);
                } else {
                    fl.insert(k.clone(), json!(js::s(v)));
                }
            }
            if fl.is_empty() {
                o.shift_remove("fields");
            } else {
                o.insert("fields".into(), Value::Object(fl));
            }
        }
        if js::has(p, "hidden") {
            if p["hidden"].is_boolean() {
                o.insert("hidden".into(), p["hidden"].clone());
            } else {
                o.shift_remove("hidden");
            }
        }
        if js::has(p, "proof") {
            match p["proof"].as_array().filter(|a| !a.is_empty()) {
                Some(a) => {
                    o.insert(
                        "proof".into(),
                        Value::Array(a.iter().take(20).cloned().collect()),
                    );
                }
                None => {
                    o.shift_remove("proof");
                }
            }
        }
        if js::has(p, "image") {
            let im = &p["image"];
            if js::truthy(im) && (js::truthy(&im["url"]) || js::truthy(&im["illo"])) {
                let mut m = Map::new();
                if js::truthy(&im["url"]) {
                    m.insert("url".into(), im["url"].clone());
                }
                if js::truthy(&im["illo"]) {
                    m.insert("illo".into(), im["illo"].clone());
                }
                o.insert("image".into(), Value::Object(m));
            } else {
                o.shift_remove("image");
            }
        }
        if o.is_empty() {
            out.shift_remove(sid);
        } else {
            out.insert(sid.clone(), Value::Object(o));
        }
    }
    Value::Object(out)
}

// ---- migration: rule / stage parts → versions ----------------------------------------------------------------------------
static NON_AN: LazyLock<Regex> = LazyLock::new(|| re("[^a-z0-9]+"));
/// Folds "Rule by industry" and "By funnel stage" parts into audience versions and marks the page model 2.
pub fn fold_rules(page: Value) -> Value {
    let mut p = page;
    let mut versions: Vec<Value> = p["versions"].as_array().cloned().unwrap_or_default();
    let at = if p["updatedAt"].is_null() {
        json!("1970-01-01T00:00:00.000Z")
    } else {
        p["updatedAt"].clone()
    };
    let sections = p["sections"].as_array().cloned().unwrap_or_default();
    let has_sec = |id: &str| sections.iter().any(|s| s["id"] == id);
    let get = |versions: &mut Vec<Value>, kind: &str, value: &str| -> usize {
        let slug = NON_AN.replace_all(&nstr(value), "-").into_owned();
        let slug = slug.strip_prefix('-').unwrap_or(&slug);
        let slug = slug.strip_suffix('-').unwrap_or(slug);
        let slug = js::cut(slug, 30);
        let id = format!(
            "v_{}_{}",
            if kind == "rule" { "ind" } else { "stg" },
            if slug.is_empty() { "x".into() } else { slug }
        );
        if let Some(i) = versions.iter().position(|x| x["id"] == id.as_str()) {
            return i;
        }
        let name = if kind == "rule" {
            title_case(value)
        } else {
            format!("Stage: {}", stage_word(value).unwrap_or(value))
        };
        let letters: Vec<String> = versions.iter().map(|x| js::s(&x["letter"])).collect();
        let v = json!({ "id": id, "name": name, "letter": letter_for(&name, &letters), "color": color_for(&Value::Array(versions.clone())),
            "audience": { "match": "all", "rules": [{ "field": if kind == "rule" { "industry" } else { "stage" }, "values": [value] }] },
            "priority": 0, "overrides": {}, "status": "ready", "createdAt": at, "updatedAt": at, "migratedFrom": kind });
        versions.push(v);
        versions.len() - 1
    };
    let set = |v: &mut Value, id: &str, text: &str| {
        let mut it = id.split('.');
        let (sid, key) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
        if sid.is_empty() || key.is_empty() || !has_sec(sid) {
            return;
        }
        if !v["overrides"][sid].is_object() {
            v["overrides"][sid] = json!({});
        }
        if !v["overrides"][sid]["fields"].is_object() {
            v["overrides"][sid]["fields"] = json!({});
        }
        v["overrides"][sid]["fields"][key] = json!(migrate_text(text));
    };
    let parts = js::o(&p["parts"]);
    let rule_parts: Vec<(String, Value)> = parts
        .iter()
        .filter(|(id, r)| {
            (r["how"] == "rule" || r["how"] == "stage")
                && has_sec(id.split('.').next().unwrap_or(""))
        })
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    for (id, r) in rule_parts.iter().filter(|(_, r)| r["how"] == "rule") {
        for x in r["rules"].as_array().into_iter().flatten() {
            let (i, t) = (js::trim(&js::s(&x["if"])).to_string(), js::s(&x["then"]));
            if x["if"].is_string()
                && !i.is_empty()
                && x["then"].is_string()
                && !js::trim(&t).is_empty()
            {
                let k = get(&mut versions, "rule", &i);
                set(&mut versions[k], id, &t);
            }
        }
    }
    for (id, r) in rule_parts.iter().filter(|(_, r)| r["how"] == "stage") {
        for (st, t) in r["byStage"].as_object().into_iter().flatten() {
            if t.is_string() && !js::trim(&js::s(t)).is_empty() {
                let k = get(&mut versions, "stage", st);
                set(&mut versions[k], id, &js::s(t));
            }
        }
    }
    if let Some(pm) = p.get_mut("parts").and_then(Value::as_object_mut) {
        for (id, _) in &rule_parts {
            pm.shift_remove(id);
        }
    }
    let ordered: Vec<Value> = if rule_parts.is_empty() {
        versions
    } else {
        let mut idx: Vec<usize> = (0..versions.len()).collect();
        let rank = |v: &Value| i32::from(v["migratedFrom"] == "stage");
        idx.sort_by(|a, b| rank(&versions[*a]).cmp(&rank(&versions[*b])).then(a.cmp(b)));
        idx.into_iter().map(|i| versions[i].clone()).collect()
    };
    let vs: Vec<Value> = ordered
        .into_iter()
        .enumerate()
        .map(|(i, mut v)| {
            if js::number(&v["priority"]) != (i + 1) as f64 || !v["priority"].is_number() {
                v["priority"] = json!(i + 1);
            }
            v
        })
        .collect();
    if !p.is_object() {
        p = json!({});
    }
    p["versions"] = Value::Array(vs);
    p["model"] = json!(2);
    p
}

// ---- resolution -------------------------------------------------------------------------------------------------------------
fn account_map(a: &Value) -> Map<String, Value> {
    match a {
        Value::Array(x) => {
            let mut m = Map::new();
            for v in x {
                m.insert(js::s(&v["id"]), v.clone());
            }
            m
        }
        Value::Object(m) => m.clone(),
        _ => Map::new(),
    }
}
/// A landing-page account (TS `LpAccount`) as the audience rules read it.
pub fn to_audience_account(a: &Value) -> Value {
    let mut m = Map::new();
    for k in ["id", "name", "domain", "industry", "employees", "stage"] {
        if !a[k].is_null() {
            m.insert(k.into(), a[k].clone());
        }
    }
    if !a["tags"]["company.country"].is_null() {
        m.insert("country".into(), a["tags"]["company.country"].clone());
    }
    if !a["tags"].is_null() {
        m.insert("tags".into(), a["tags"].clone());
    }
    Value::Object(m)
}
/// One field's words with tags filled; a tag with neither value nor fallback swaps in the part's own fallback.
pub fn fill_part(rule: &Value, text: &str, tags: Option<&Value>) -> String {
    let f = fill_tags(text, tags, false);
    let fb = &rule["fallback"];
    if !f.missing.is_empty() && js::truthy(fb) {
        fill_tags(&js::s(fb), tags, false).text
    } else {
        f.text
    }
}
/// Which version a visitor sees, why, and the page they get (TS `Resolved`).
pub fn resolve(page: &Value, visitor: &Value, ctx: &Value) -> Value {
    let accounts = account_map(&ctx["accounts"]);
    let account_id: Option<String> = if !visitor["accountId"].is_null() {
        Some(js::s(&visitor["accountId"]))
    } else if js::truthy(&visitor["token"]) && !ctx["tokenToAccount"].is_null() {
        ctx["tokenToAccount"]
            .get(js::s(&visitor["token"]))
            .filter(|x| !x.is_null())
            .map(js::s)
    } else {
        None
    };
    // JS truthiness: an empty id names no account.
    let aid = account_id.as_deref().filter(|x| !x.is_empty());
    let account = aid.and_then(|id| accounts.get(id)).cloned();
    let a = account.clone().unwrap_or(Value::Null);
    let pick = |x: &Value, y: &Value| if x.is_null() { y.clone() } else { x.clone() };
    let facts = json!({
        "industry": pick(&a["industry"], &visitor["industry"]), "size": pick(&a["employees"], &visitor["size"]), "title": visitor["title"],
        "lists": a["lists"], "tier": a["tier"], "stage": a["stage"], "utmSource": visitor["utm"]["source"], "utmCampaign": visitor["utm"]["campaign"],
        "country": pick(&a["country"], &visitor["country"]),
    });
    let preview = js::truthy(&ctx["preview"]);
    let mut live: Vec<Value> = page["versions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| v["status"] == "ready" || preview)
        .cloned()
        .collect();
    live.sort_by(|a, b| {
        js::number(&a["priority"])
            .partial_cmp(&js::number(&b["priority"]))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let (mut mtch, mut match_why): (Option<Value>, String) = (None, String::new());
    let forced = if js::truthy(&visitor["version"]) {
        live.iter().find(|v| v["id"] == visitor["version"])
    } else {
        None
    };
    if let Some(f) = forced {
        match_why = format!("Link to the {} version", js::s(&f["name"]));
        mtch = Some(f.clone());
    } else {
        for v in &live {
            if let Some(w) = match_audience(&v["audience"], &facts) {
                mtch = Some(v.clone());
                match_why = w;
                break;
            }
        }
    }
    let cp = aid
        .map(|id| ctx["companyPages"][id].clone())
        .filter(|x| !x.is_null());
    let company = cp.filter(|cp| {
        cp["status"] == "approved"
            || (preview && cp["values"].as_object().is_some_and(|m| !m.is_empty()))
    });
    let pct = if page["holdout"].is_null() {
        DEFAULT_HOLDOUT as f64
    } else {
        js::number(&page["holdout"])
    };
    let held_out = mtch.is_some()
        && company.is_none()
        && aid.is_none()
        && !preview
        && js::truthy(&visitor["cookieId"])
        && in_holdout(
            &js::s(&visitor["cookieId"]),
            &if page["id"].is_null() {
                "undefined".into()
            } else {
                js::s(&page["id"])
            },
            pct,
        );
    let shown = if held_out { None } else { mtch.clone() };
    let layered = apply_overrides(
        &page["sections"],
        shown.as_ref().unwrap_or(&Value::Null),
        js::truthy(&ctx["keepHidden"]),
        ctx,
    );
    let mut sections: Vec<Value> = layered["sections"].as_array().cloned().unwrap_or_default();
    let mut changed: Vec<String> = js::strs(&layered["changed"]);
    if let Some(c) = &company {
        let edited = js::strs(&c["edited"]);
        let keep: Vec<(String, Value)> = c["values"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(id, v)| {
                **v != "" && (page["parts"][id.as_str()]["how"] == "claude" || edited.contains(id))
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if !keep.is_empty() {
            sections = sections
                .into_iter()
                .map(|s| {
                    let sid = js::s(&s["id"]);
                    let pre = format!("{sid}.");
                    let mine: Vec<&(String, Value)> =
                        keep.iter().filter(|(id, _)| id.starts_with(&pre)).collect();
                    if mine.is_empty() {
                        return s;
                    }
                    if !changed.contains(&sid) {
                        changed.push(sid.clone());
                    }
                    let mut f = js::o(&s["f"]);
                    for (id, v) in mine {
                        f.insert(id[pre.len()..].to_string(), v.clone());
                    }
                    let mut m = js::o(&s);
                    m.insert("f".into(), Value::Object(f));
                    Value::Object(m)
                })
                .collect();
        }
    }
    let tags: Option<Value> =
        if account.is_some() && (company.is_some() || (preview && aid.is_some())) {
            Some(if a["tags"].is_null() {
                json!({})
            } else {
                a["tags"].clone()
            })
        } else {
            None
        };
    if ctx["fill"] != false {
        sections = sections
            .into_iter()
            .map(|s| {
                let sid = js::s(&s["id"]);
                let f: Map<String, Value> = js::o(&s["f"])
                    .into_iter()
                    .map(|(k, t)| {
                        (
                            k.clone(),
                            json!(fill_part(
                                &page["parts"][format!("{sid}.{k}")],
                                &js::s(&t),
                                tags.as_ref()
                            )),
                        )
                    })
                    .collect();
                let mut m = js::o(&s);
                m.insert("f".into(), Value::Object(f));
                Value::Object(m)
            })
            .collect();
    }
    let why = if company.is_some() {
        let n = if a["name"].is_null() {
            account_id.clone().unwrap_or_default()
        } else {
            js::s(&a["name"])
        };
        format!(
            "Company page for {n}{}",
            shown.as_ref().map_or(String::new(), |s| format!(
                " · on the {} version ({match_why})",
                js::s(&s["name"])
            ))
        )
    } else if held_out {
        format!(
            "Kept on the base page to measure ({}% holdout) · would see {} ({match_why})",
            js::num(pct),
            js::s(&mtch.as_ref().map_or(Value::Null, |m| m["name"].clone()))
        )
    } else if shown.is_some() {
        match_why.clone()
    } else if aid.is_some() && account.is_none() {
        "Unknown company link · base page".into()
    } else {
        "Matches no version · base page".into()
    };
    let mut o = Map::new();
    o.insert(
        "versionId".into(),
        json!(if company.is_some() {
            format!("company:{}", account_id.clone().unwrap_or_default())
        } else {
            shown.as_ref().map_or(BASE_ID.into(), |s| js::s(&s["id"]))
        }),
    );
    o.insert(
        "kind".into(),
        json!(if company.is_some() {
            "company"
        } else if shown.is_some() {
            "audience"
        } else {
            "base"
        }),
    );
    o.insert("why".into(), json!(why));
    o.insert("holdout".into(), json!(held_out));
    if held_out {
        o.insert(
            "wouldBe".into(),
            mtch.as_ref().map_or(Value::Null, |m| m["id"].clone()),
        );
    }
    if let Some(id) = &account_id {
        o.insert("accountId".into(), json!(id));
    }
    if let Some(a) = &account {
        o.insert("account".into(), a.clone());
    }
    o.insert("version".into(), shown.clone().unwrap_or(Value::Null));
    o.insert(
        "audienceId".into(),
        shown.as_ref().map_or(json!(BASE_ID), |s| s["id"].clone()),
    );
    o.insert("sections".into(), Value::Array(sections));
    o.insert("changed".into(), json!(changed));
    o.insert("hidden".into(), layered["hidden"].clone());
    o.insert("tags".into(), tags.unwrap_or(Value::Null));
    Value::Object(o)
}

// ---- version edits ----------------------------------------------------------------------------------------------------------
static TAGRE: LazyLock<Regex> = LazyLock::new(|| re("<[^>]*>"));
fn clean(s: &Value, n: usize) -> String {
    let s = js::s(s);
    let x = TAGRE.replace_all(&s, "");
    js::cut(js::trim(&WSR.replace_all(&x, " ")), n)
}
/// An audience from untrusted input: known fields only, at most 3 levels, 20 rules each.
pub fn clean_audience(a: &Value) -> Value {
    clean_audience_at(a, 0)
}
fn clean_audience_at(a: &Value, depth: u32) -> Value {
    let mut rules: Vec<Value> = Vec::new();
    for r in a["rules"].as_array().into_iter().flatten().take(20) {
        if r["rules"].is_array() {
            if depth < 2 {
                let sub = clean_audience_at(r, depth + 1);
                if sub["rules"].as_array().is_some_and(|x| !x.is_empty()) {
                    rules.push(sub);
                }
            }
            continue;
        }
        let field = r["field"].as_str().unwrap_or("");
        if !COND_FIELDS.contains(&field) {
            continue;
        }
        if field == "size" {
            let (mn, mx) = (js::number(&r["min"]), js::number(&r["max"]));
            let mut c = Map::new();
            c.insert("field".into(), json!("size"));
            if mn.is_finite() && mn > 0. {
                c.insert("min".into(), js::n(mn));
            }
            if mx.is_finite() && mx > 0. {
                c.insert("max".into(), js::n(mx));
            }
            if c.len() > 1 {
                rules.push(Value::Object(c));
            }
            continue;
        }
        let vals: Vec<Value> = match &r["values"] {
            Value::Array(x) => x.clone(),
            v => vec![v.clone()],
        };
        let values: Vec<String> = vals
            .iter()
            .map(|x| clean(x, 80))
            .filter(|x| !x.is_empty())
            .take(30)
            .collect();
        if !values.is_empty() {
            rules.push(json!({ "field": field, "values": values }));
        }
    }
    json!({ "match": if a["match"] == "any" { "any" } else { "all" }, "rules": rules })
}
