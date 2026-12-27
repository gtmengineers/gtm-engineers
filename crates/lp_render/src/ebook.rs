//! `lib/lp-ebook.ts`: ebooks with editions. An ebook is a block document; editions swap blocks and pull proof from
//! the library. `edition_for` picks a version's edition, `edition_blocks` fills them, `reader_html` draws the reader
//! page, `clean_ebook` / `apply_ebook_patch` take untrusted input. Ebooks are `serde_json::Value` objects.
use crate::lp::js;
use crate::proof::{WS, clean, industry_score, re, target_of, usable};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

pub const BASE_EDITION: &str = "base";
/// An asset section's id fields: the ebook it opens and a fixed edition.
pub const ASSET_PICKS: [&str; 2] = ["asset", "edition_id"];
pub const KINDS: [&str; 6] = ["cover", "intro", "chapter", "case", "stats", "checklist"];
pub fn ebook_block_label(k: &str) -> Option<&'static str> {
    Some(match k {
        "cover" => "Cover",
        "intro" => "Intro",
        "chapter" => "Chapter",
        "case" => "Case study chapter",
        "stats" => "Numbers",
        "checklist" => "Checklist",
        _ => return None,
    })
}
pub const BLOCK_FIELDS: [&str; 5] = ["title", "text", "items", "proofId", "proofIds"];
pub fn fields_of(kind: &str) -> &'static [&'static str] {
    match kind {
        "cover" | "intro" => &["title", "text"],
        "chapter" => &["title", "text", "items"],
        "case" => &["proofId", "title", "text"],
        "stats" => &["title", "proofIds"],
        "checklist" => &["title", "items"],
        _ => &[],
    }
}

fn eds(e: &Value) -> Vec<Value> {
    e["editions"].as_array().cloned().unwrap_or_default()
}
/// The edition a page version gets (an edition object, or Null = the base edition). `explicit`: a fixed edition id.
pub fn edition_for(ebook: &Value, version: Option<&Value>, explicit: Option<&str>) -> Value {
    if explicit == Some(BASE_EDITION) {
        return Value::Null;
    }
    let all = eds(ebook);
    if let Some(x) = explicit.filter(|x| !x.is_empty())
        && let Some(e) = all.iter().find(|e| e["id"] == x)
    {
        return e.clone();
    }
    let Some(v) = version.filter(|v| !v.is_null()) else {
        return Value::Null;
    };
    if let Some(own) = all.iter().find(|e| {
        e["versionIds"]
            .as_array()
            .is_some_and(|a| a.contains(&v["id"]))
    }) {
        return own.clone();
    }
    let t = target_of(
        Some(&v["audience"]),
        Some(&json!({ "industries": [v["name"]] })),
    );
    let want = js::strs(&t["industries"]);
    let (mut best, mut bs) = (Value::Null, 0.);
    for e in &all {
        let s = industry_score(&js::strs(&e["industries"]), &want);
        if s > bs {
            bs = s;
            best = e.clone();
        }
    }
    if bs >= 2. { best } else { Value::Null }
}
pub fn edition_name(e: &Value, ebook: Option<&Value>) -> String {
    if !e.is_null() && !e["name"].is_null() {
        return js::s(&e["name"]);
    }
    if ebook.is_some() {
        "Base edition".into()
    } else {
        String::new()
    }
}

fn merge(a: &Value, b: &Value) -> Map<String, Value> {
    let mut m = js::o(a);
    if let Some(o) = b.as_object() {
        for (k, v) in o {
            m.insert(k.clone(), v.clone());
        }
    }
    m
}
fn set_opt(m: &mut Map<String, Value>, k: &str, v: Value) {
    if v.is_null() {
        if m.contains_key(k) {
            m.insert(k.into(), Value::Null);
            m.shift_remove(k);
        }
    } else {
        m.insert(k.into(), v);
    }
}
/// The edition's blocks with proof filled (only usable proof).
pub fn edition_blocks(ebook: &Value, edition_id: Option<&str>, lib: &Value) -> Value {
    let ed = edition_id
        .filter(|x| !x.is_empty() && *x != BASE_EDITION)
        .and_then(|id| eds(ebook).into_iter().find(|e| e["id"] == id));
    let all = crate::proof::lib_items(lib);
    let ok = |id: &Value| -> Option<Value> {
        let id = id.as_str().filter(|x| !x.is_empty())?;
        all.iter()
            .rev()
            .find(|p| p["id"] == id)
            .filter(|p| usable(p))
            .cloned()
    };
    let blocks = ebook["blocks"].as_array().cloned().unwrap_or_default();
    Value::Array(
        blocks
            .iter()
            .map(|b0| {
                let over = ed
                    .as_ref()
                    .map_or(Value::Null, |e| e["blocks"][js::s(&b0["id"])].clone());
                let mut b = merge(b0, &over);
                let kind = js::s(&b["kind"].clone());
                if kind == "case" {
                    let Some(p) = ok(&b.get("proofId").cloned().unwrap_or(Value::Null)) else {
                        b.shift_remove("proofId");
                        return Value::Object(b);
                    };
                    let or = |a: &Value, d: Value| if js::truthy(a) { a.clone() } else { d };
                    let title = or(b.get("title").unwrap_or(&Value::Null), p["title"].clone());
                    set_opt(&mut b, "title", title);
                    let text = or(
                        b.get("text").unwrap_or(&Value::Null),
                        or(&p["story"], json!("")),
                    );
                    b.insert("text".into(), text);
                    b.insert(
                        "stats".into(),
                        Value::Array(
                            p["stats"]
                                .as_array()
                                .map(|a| a.iter().take(4).cloned().collect())
                                .unwrap_or_default(),
                        ),
                    );
                    set_opt(&mut b, "quote", p["quote"].clone());
                    let role_co = [js::s(&p["role"]), js::s(&p["customer"])]
                        .into_iter()
                        .filter(|x| !x.is_empty())
                        .collect::<Vec<_>>()
                        .join(", ");
                    let who = [js::s(&p["person"]), role_co]
                        .into_iter()
                        .filter(|x| !x.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · ");
                    b.insert("who".into(), json!(who));
                    set_opt(&mut b, "customer", p["customer"].clone());
                    set_opt(&mut b, "source", p["source"].clone());
                    return Value::Object(b);
                }
                let ids = b.get("proofIds").cloned().unwrap_or(Value::Null);
                let pid = b.get("proofId").cloned().unwrap_or(Value::Null);
                if kind == "stats"
                    && (ids.as_array().is_some_and(|a| !a.is_empty()) || js::truthy(&pid))
                {
                    let mut list: Vec<Value> = ids.as_array().cloned().unwrap_or_default();
                    if js::truthy(&pid) {
                        list.push(pid);
                    }
                    let st: Vec<Value> = list
                        .iter()
                        .filter_map(ok)
                        .flat_map(|p| p["stats"].as_array().cloned().unwrap_or_default())
                        .filter(|s| js::truthy(&s["value"]))
                        .take(4)
                        .collect();
                    b.insert("stats".into(), Value::Array(st));
                }
                Value::Object(b)
            })
            .collect(),
    )
}

// ---- the reader page ------------------------------------------------------------------------------------------------------------
pub(crate) fn esc(s: &Value) -> String {
    esc_str(&js::s(s))
}
pub(crate) fn esc_str(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            _ => o.push(c),
        }
    }
    o
}
static HEX: LazyLock<Regex> = LazyLock::new(|| re("(?i)^#[0-9a-f]{6}$"));
static FE: LazyLock<Regex> = LazyLock::new(|| re("(?i)^#(f|e)"));
static FONT: LazyLock<Regex> = LazyLock::new(|| re("^[A-Za-z0-9 ]{2,40}$"));
static LOGO: LazyLock<Regex> = LazyLock::new(|| re(&format!(r#"^https://[^{WS}"'<>]+$"#)));
fn hex(c: &Value, d: &str) -> String {
    let s = js::s(c);
    if HEX.is_match(&s) {
        s.to_lowercase()
    } else {
        d.into()
    }
}
fn font_ok(f: &Value) -> String {
    let s = js::s(f);
    if FONT.is_match(&s) { s } else { "Inter".into() }
}
fn brand_accent(b: &Value) -> String {
    let c = b["colors"]
        .as_array()
        .and_then(|a| {
            a.iter().find(|c| {
                c.as_str()
                    .is_some_and(|s| HEX.is_match(s) && !FE.is_match(s))
            })
        })
        .cloned()
        .unwrap_or(Value::Null);
    hex(&c, "#3b45e0")
}
fn rgb(c: &str) -> [f64; 3] {
    [1, 3, 5].map(|i| {
        c.get(i..i + 2)
            .and_then(|x| i64::from_str_radix(x, 16).ok())
            .map_or(f64::NAN, |x| x as f64)
    })
}
fn hx(x: f64) -> String {
    let v = js::round(x);
    if v.is_nan() {
        "NaN".into()
    } else {
        format!("{:02x}", v as i64)
    }
}
fn shade(c: &str, k: f64) -> String {
    format!("#{}", rgb(c).iter().map(|x| hx(x * k)).collect::<String>())
}
fn tint(c: &str, k: f64) -> String {
    format!(
        "#{}",
        rgb(c)
            .iter()
            .map(|x| hx(x * k + 255. * (1. - k)))
            .collect::<String>()
    )
}
fn para(t: &Value) -> String {
    js::s(t)
        .split('\n')
        .map(js::trim)
        .filter(|x| !x.is_empty())
        .map(|x| format!("<p>{}</p>", esc_str(x)))
        .collect()
}
fn stats_html(st: &Value) -> String {
    st.as_array()
        .into_iter()
        .flatten()
        .map(|s| {
            format!(
                "<div><b>{}</b><span>{}</span></div>",
                esc(&s["value"]),
                esc(&s["label"])
            )
        })
        .collect()
}
/// The reader page for one edition. `o` = `{ pdfUrl?, noindex?, noPdf? }`; `year` = the footer's year (TS
/// `new Date().getFullYear()`).
pub fn reader_html(
    ebook: &Value,
    edition_id: Option<&str>,
    brand: &Value,
    lib: &Value,
    o: &Value,
    year: i64,
) -> String {
    let ed = edition_id
        .filter(|x| !x.is_empty() && *x != BASE_EDITION)
        .and_then(|id| eds(ebook).into_iter().find(|e| e["id"] == id))
        .unwrap_or(Value::Null);
    let ac = hex(&ed["color"], &brand_accent(brand));
    let head = font_ok(&brand["fonts"]["head"]);
    let body = font_ok(&brand["fonts"]["body"]);
    let ed_id = ed["id"].as_str().map(String::from);
    let blocks = edition_blocks(ebook, ed_id.as_deref(), lib);
    let blocks = blocks.as_array().cloned().unwrap_or_default();
    let cover = blocks
        .iter()
        .find(|b| b["kind"] == "cover")
        .cloned()
        .unwrap_or(Value::Null);
    let title = if js::truthy(&cover["title"]) {
        js::s(&cover["title"])
    } else {
        js::s(&ebook["title"])
    };
    let sub = if js::truthy(&cover["text"]) {
        js::s(&cover["text"])
    } else if js::truthy(&ebook["subtitle"]) {
        js::s(&ebook["subtitle"])
    } else {
        String::new()
    };
    let mut ch = 0;
    let html: String = blocks
        .iter()
        .filter(|b| b["kind"] != "cover")
        .map(|b| {
            let items = |cls: &str| {
                let it: String = b["items"].as_array().into_iter().flatten().map(|x| format!("<li>{}</li>", esc(x))).collect();
                format!("<ul{cls}>{it}</ul>")
            };
            match b["kind"].as_str().unwrap_or("") {
                "intro" => format!(
                    r#"<section class="intro"><h2>{}</h2>{}</section>"#,
                    esc_str(&if js::truthy(&b["title"]) { js::s(&b["title"]) } else { "Introduction".into() }),
                    para(&b["text"])
                ),
                "chapter" => {
                    ch += 1;
                    format!(
                        r#"<section class="chap"><span class="n">Chapter {ch}</span><h2>{}</h2>{}{}</section>"#,
                        esc(&b["title"]),
                        para(&b["text"]),
                        if b["items"].as_array().is_some_and(|a| !a.is_empty()) { items("") } else { String::new() }
                    )
                }
                "checklist" => format!(
                    r#"<section class="chap"><h2>{}</h2>{}</section>"#,
                    esc_str(&if js::truthy(&b["title"]) { js::s(&b["title"]) } else { "Checklist".into() }),
                    items(r#" class="ck""#)
                ),
                "case" => {
                    if !js::truthy(&b["title"]) {
                        return String::new();
                    }
                    format!(
                        r#"<section class="case"><span class="n">Customer story{}</span><h2>{}</h2>{}{}{}</section>"#,
                        if js::truthy(&b["customer"]) { format!(" · {}", esc(&b["customer"])) } else { String::new() },
                        esc(&b["title"]),
                        para(&b["text"]),
                        if b["stats"].as_array().is_some_and(|a| !a.is_empty()) { format!(r#"<div class="stats">{}</div>"#, stats_html(&b["stats"])) } else { String::new() },
                        if js::truthy(&b["quote"]) {
                            format!(
                                "<blockquote>“{}”{}</blockquote>",
                                esc(&b["quote"]),
                                if js::truthy(&b["who"]) { format!("<cite>{}</cite>", esc(&b["who"])) } else { String::new() }
                            )
                        } else {
                            String::new()
                        }
                    )
                }
                "stats" => {
                    if !b["stats"].as_array().is_some_and(|a| !a.is_empty()) {
                        return String::new();
                    }
                    format!(
                        r#"<section class="nums">{}<div class="stats">{}</div></section>"#,
                        if js::truthy(&b["title"]) { format!("<h2>{}</h2>", esc(&b["title"])) } else { String::new() },
                        stats_html(&b["stats"])
                    )
                }
                _ => String::new(),
            }
        })
        .collect();
    let mut fam = vec![head.clone()];
    if body != head {
        fam.push(body.clone());
    }
    let fams = fam
        .iter()
        .map(|f| format!("family={}:wght@400;600;800", f.replace(' ', "%20")))
        .collect::<Vec<_>>()
        .join("&");
    let ed_name = if ed.is_null() {
        String::new()
    } else {
        format!(" · {}", esc(&ed["name"]))
    };
    let bname = js::s(&brand["name"]);
    let robots = if o["noindex"] != false {
        r#"<meta name="robots" content="noindex">"#
    } else {
        ""
    };
    let pdf = if js::truthy(&o["noPdf"]) {
        String::new()
    } else if js::truthy(&o["pdfUrl"]) {
        format!(r#"<a href="{}">Download PDF</a>"#, esc(&o["pdfUrl"]))
    } else {
        r#"<a href="javascript:print()">Save as PDF</a>"#.into()
    };
    let logo_dark = js::s(&brand["logoDarkUrl"]);
    let logo = if LOGO.is_match(&logo_dark) {
        format!(
            r#"<img class="clogo" src="{}" alt="{}" referrerpolicy="no-referrer">"#,
            esc_str(&logo_dark),
            esc_str(&bname)
        )
    } else {
        String::new()
    };
    let ed_label = if !ed.is_null() && !ed["name"].is_null() {
        js::s(&ed["name"])
    } else if !bname.is_empty() {
        format!("{bname} playbook")
    } else {
        "Playbook".into()
    };
    let (sh, t14, t06) = (shade(&ac, 0.55), tint(&ac, 0.14), tint(&ac, 0.06));
    let e_title = esc_str(&title);
    format!(
        r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{e_title}{ed_name}</title>{robots}
<link rel="preconnect" href="https://fonts.googleapis.com"><link rel="stylesheet" href="https://fonts.googleapis.com/css2?{fams}&display=swap">
<style>
*{{box-sizing:border-box}}body{{margin:0;background:#f4f4f7;color:#16161f;font:16px/1.65 '{body}',Inter,system-ui,sans-serif;-webkit-font-smoothing:antialiased}}
.bar{{position:sticky;top:0;z-index:5;display:flex;gap:12px;align-items:center;padding:10px 20px;background:#fff;border-bottom:1px solid #e8e8ef;font-size:14px}}
.bar b{{font-weight:800;white-space:nowrap}}.bar .ttl{{min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}}.bar .sp{{flex:1}}.bar a{{background:{ac};color:#fff;text-decoration:none;font-weight:700;border-radius:9px;padding:8px 14px;white-space:nowrap;flex:none}}
.doc{{max-width:760px;margin:24px auto 60px;background:#fff;border-radius:14px;box-shadow:0 1px 2px rgb(0 0 0/.05),0 10px 30px rgb(20 20 40/.06);overflow:hidden}}
.cover{{background:linear-gradient(160deg,{sh},{ac});color:#fff;padding:64px 56px 56px;min-height:420px;display:flex;flex-direction:column;justify-content:space-between;position:relative;overflow:hidden}}
.cover:after{{content:"";position:absolute;right:-90px;bottom:-90px;width:300px;height:300px;border-radius:50%;background:rgb(255 255 255/.1)}}
.cover .clogo{{display:block;height:30px;width:auto;max-width:200px;object-fit:contain;object-position:left;margin-bottom:22px}}.cover .ed{{font-size:12px;font-weight:800;letter-spacing:.1em;text-transform:uppercase;opacity:.9}}.cover h1{{font:800 44px/1.08 '{head}',Inter,sans-serif;letter-spacing:-.03em;margin:18px 0 12px;max-width:16ch}}
.cover p{{margin:0;font-size:18px;color:#fff;opacity:.92;max-width:34ch}}.cover .meta{{font-size:13px;opacity:.8}}.cover .by{{font-weight:800;font-size:15px}}
section{{padding:36px 56px;border-top:1px solid #f0f0f5}}h2{{font:800 26px/1.2 '{head}',Inter,sans-serif;letter-spacing:-.02em;margin:4px 0 12px}}
.n{{font-size:12px;font-weight:800;letter-spacing:.08em;text-transform:uppercase;color:{ac}}}p{{margin:0 0 12px;color:#33334a}}ul{{padding-left:20px;color:#33334a}}li{{margin:4px 0}}
.ck{{list-style:none;padding:0}}.ck li:before{{content:"✓";display:inline-grid;place-items:center;width:20px;height:20px;border-radius:10px;background:{t14};color:{ac};font-weight:800;font-size:12px;margin-right:10px}}
.case{{background:{t06}}}.stats{{display:grid;grid-template-columns:repeat(auto-fit,minmax(150px,1fr));gap:10px;margin:16px 0}}
.stats div{{background:#fff;border:1px solid #ececf3;border-radius:12px;padding:14px}}.stats div:last-child{{background:{ac};color:#fff;border-color:{ac}}}.stats b{{display:block;font:800 26px/1.1 '{head}',Inter,sans-serif;letter-spacing:-.02em}}.stats span{{font-size:13px;opacity:.85}}
blockquote{{margin:16px 0 0;background:#fff;border-left:4px solid {ac};border-radius:10px;padding:16px 18px;font-size:17px}}cite{{display:block;margin-top:8px;font-style:normal;font-size:13px;color:#6a6a7a}}
.foot{{padding:22px 56px;color:#9a9aaa;font-size:12px;border-top:1px solid #f0f0f5}}
@media (max-width:640px){{.cover{{padding:40px 24px;min-height:340px}}.cover h1{{font-size:32px}}section{{padding:26px 22px}}.foot{{padding:18px 22px}}.doc{{margin:0;border-radius:0}}}}
@media print{{body{{background:#fff}}.bar{{display:none}}.doc{{margin:0;box-shadow:none;border-radius:0;max-width:none}}.cover{{min-height:96vh;-webkit-print-color-adjust:exact;print-color-adjust:exact}}section{{break-inside:avoid}}.case,.stats div{{-webkit-print-color-adjust:exact;print-color-adjust:exact}}}}
</style></head><body><div class="bar">{bar_name}<span class="ttl">{e_title}{ed_name}</span><span class="sp"></span>{pdf}</div>
<article class="doc"><header class="cover"><div>{logo}<span class="ed">{ed_label}</span></div><div><h1>{e_title}</h1>{sub_html}</div><div>{by}{meta}</div></header>
{html}<div class="foot">© {year}{foot_name}</div></article></body></html>"#,
        bar_name = if bname.is_empty() {
            String::new()
        } else {
            format!("<b>{}</b>", esc_str(&bname))
        },
        ed_label = esc_str(&ed_label),
        sub_html = if sub.is_empty() {
            String::new()
        } else {
            format!("<p>{}</p>", esc_str(&sub))
        },
        by = if bname.is_empty() {
            String::new()
        } else {
            format!(r#"<div class="by">{}</div>"#, esc_str(&bname))
        },
        meta = if js::truthy(&ebook["meta"]) {
            format!(r#"<div class="meta">{}</div>"#, esc(&ebook["meta"]))
        } else {
            String::new()
        },
        foot_name = if bname.is_empty() {
            String::new()
        } else {
            format!(" {}", esc_str(&bname))
        },
    )
}

/// A new edition (the editor's "+ Add edition"): `o` = `{ id, name, industries, from?, color }`.
pub fn new_edition(e: &Value, o: &Value) -> Value {
    let from = o["from"]
        .as_str()
        .filter(|f| !f.is_empty() && *f != BASE_EDITION);
    let src = from.and_then(|f| eds(e).into_iter().find(|x| x["id"] == f));
    let name = js::trim(&js::s(&o["name"])).to_string();
    let name = if name.to_lowercase().ends_with("edition") {
        name
    } else {
        format!("{name} edition")
    };
    json!({ "id": o["id"], "name": name, "industries": js::strs(&o["industries"]).iter().map(|x| js::trim(x).to_string()).filter(|x| !x.is_empty()).collect::<Vec<_>>(),
        "versionIds": [], "color": o["color"], "blocks": src.map_or(json!({}), |s| s["blocks"].clone()) })
}

// ---- untrusted input → an ebook ----------------------------------------------------------------------------------------------
static ID_OK: LazyLock<Regex> = LazyLock::new(|| re("^[A-Za-z0-9_-]{2,40}$"));
static TAGS: LazyLock<Regex> = LazyLock::new(|| re("<[^>]*>"));
fn id_ok(s: &Value) -> String {
    let x = js::s(s);
    if ID_OK.is_match(&x) { x } else { String::new() }
}
fn items(v: &Value) -> Vec<String> {
    let raw: Vec<Value> = match v {
        Value::Array(a) => a.clone(),
        _ => js::s(v)
            .split('\n')
            .map(|x| Value::String(x.into()))
            .collect(),
    };
    raw.iter()
        .map(|x| clean(x, 300))
        .filter(|x| !x.is_empty())
        .take(20)
        .collect()
}
fn clean_block_part(b: &Value) -> Map<String, Value> {
    let mut o = Map::new();
    if !b.is_object() {
        return o;
    }
    if js::has(b, "title") {
        o.insert("title".into(), json!(clean(&b["title"], 160)));
    }
    if js::has(b, "text") {
        o.insert(
            "text".into(),
            json!(js::cut(&TAGS.replace_all(&js::s(&b["text"]), ""), 6000)),
        );
    }
    if js::has(b, "items") {
        o.insert("items".into(), json!(items(&b["items"])));
    }
    if js::has(b, "proofId") {
        let p = id_ok(&b["proofId"]);
        if !p.is_empty() {
            o.insert("proofId".into(), json!(p));
        }
    }
    if js::has(b, "proofIds") {
        let a: Vec<String> = b["proofIds"]
            .as_array()
            .into_iter()
            .flatten()
            .map(id_ok)
            .filter(|x| !x.is_empty())
            .take(8)
            .collect();
        o.insert("proofIds".into(), json!(a));
    }
    o
}
/// `Math.random().toString(36).slice(2, 6)`: four base-36 characters.
pub fn rand4() -> String {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    let mut x = h.finish();
    (0..4)
        .map(|_| {
            let d = (x % 36) as u32;
            x /= 36;
            char::from_digit(d, 36).unwrap_or('0')
        })
        .collect()
}
/// An ebook from untrusted input (create or whole save): `{ title, subtitle?, meta?, blocks, editions }`.
pub fn clean_ebook(b: &Value, cur: Option<&Value>) -> Value {
    clean_ebook_with(b, cur, &mut rand4)
}
/// [`clean_ebook`] with the random id part injected (vectors).
pub fn clean_ebook_with(b: &Value, cur: Option<&Value>, rand: &mut dyn FnMut() -> String) -> Value {
    let cur = cur.cloned().unwrap_or(Value::Null);
    let bo = b.is_object();
    let blocks: Vec<Value> = if let Some(a) = b["blocks"].as_array() {
        a.iter()
            .take(40)
            .enumerate()
            .map(|(i, x)| {
                let mut m = Map::new();
                let id = id_ok(&x["id"]);
                m.insert(
                    "id".into(),
                    json!(if id.is_empty() {
                        format!("b{}_{}", i + 1, rand())
                    } else {
                        id
                    }),
                );
                let k = x["kind"]
                    .as_str()
                    .filter(|k| KINDS.contains(k))
                    .unwrap_or("chapter");
                m.insert("kind".into(), json!(k));
                for (k, v) in clean_block_part(x) {
                    m.insert(k, v);
                }
                Value::Object(m)
            })
            .collect()
    } else if let Some(c) = cur["blocks"].as_array() {
        c.clone()
    } else {
        let t = clean(&b["title"], 160);
        vec![
            json!({ "id": "b_cover", "kind": "cover", "title": if t.is_empty() { "Untitled".into() } else { t }, "text": "" }),
        ]
    };
    let ids: Vec<String> = blocks.iter().map(|x| js::s(&x["id"])).collect();
    let editions: Value = if let Some(a) = b["editions"].as_array() {
        Value::Array(
            a.iter()
                .take(20)
                .enumerate()
                .map(|(i, e)| {
                    let mut m = Map::new();
                    let ok = !id_ok(&e["id"]).is_empty() && e["id"] != BASE_EDITION;
                    m.insert(
                        "id".into(),
                        if ok {
                            e["id"].clone()
                        } else {
                            json!(format!("ed_{}_{}", i + 1, rand()))
                        },
                    );
                    let n = clean(&e["name"], 60);
                    m.insert(
                        "name".into(),
                        json!(if n.is_empty() {
                            "New edition".into()
                        } else {
                            n
                        }),
                    );
                    m.insert(
                        "industries".into(),
                        json!(
                            items(&e["industries"])
                                .iter()
                                .map(|x| js::cut(x, 60))
                                .take(12)
                                .collect::<Vec<_>>()
                        ),
                    );
                    let vids: Vec<String> = e["versionIds"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(id_ok)
                        .filter(|x| !x.is_empty())
                        .take(20)
                        .collect();
                    m.insert("versionIds".into(), json!(vids));
                    let color = js::s(&e["color"]);
                    let color = if e["color"].is_null() {
                        "undefined".into()
                    } else {
                        color
                    };
                    if HEX.is_match(&color) {
                        m.insert("color".into(), json!(color.to_lowercase()));
                    }
                    let mut bl = Map::new();
                    if let Some(o) = e["blocks"].as_object() {
                        for (k, v) in o {
                            if ids.contains(k) {
                                bl.insert(k.clone(), Value::Object(clean_block_part(v)));
                            }
                        }
                    } else if let Some(arr) = e["blocks"].as_array() {
                        for (k, v) in arr.iter().enumerate() {
                            let k = k.to_string();
                            if ids.contains(&k) {
                                bl.insert(k, Value::Object(clean_block_part(v)));
                            }
                        }
                    }
                    m.insert("blocks".into(), Value::Object(bl));
                    Value::Object(m)
                })
                .collect(),
        )
    } else if cur["editions"].is_null() {
        json!([])
    } else {
        cur["editions"].clone()
    };
    let mut o = Map::new();
    let title = if bo && js::has(b, "title") {
        let t = clean(&b["title"], 160);
        if !t.is_empty() {
            json!(t)
        } else if js::truthy(&cur["title"]) {
            cur["title"].clone()
        } else {
            json!("Untitled")
        }
    } else if cur["title"].is_null() {
        json!("Untitled")
    } else {
        cur["title"].clone()
    };
    o.insert("title".into(), title);
    for (k, n) in [("subtitle", 240), ("meta", 80)] {
        let v = if bo && js::has(b, k) {
            let t = clean(&b[k], n);
            if t.is_empty() { Value::Null } else { json!(t) }
        } else {
            cur[k].clone()
        };
        if !v.is_null() {
            o.insert(k.into(), v);
        }
    }
    o.insert("blocks".into(), Value::Array(blocks));
    o.insert("editions".into(), editions);
    Value::Object(o)
}

fn has_val(v: &Value) -> bool {
    !(v.is_null() || v.as_array().is_some_and(|a| a.is_empty()) || *v == "")
}
/// The fields an edition changes on a block (empty = it follows Base).
pub fn changed_fields(ebook: &Value, edition_id: &str, block_id: &str) -> Vec<String> {
    eds(ebook)
        .iter()
        .find(|e| e["id"] == edition_id)
        .and_then(|e| e["blocks"][block_id].as_object().cloned())
        .map(|o| {
            o.iter()
                .filter(|(_, v)| has_val(v))
                .map(|(k, _)| k.clone())
                .collect()
        })
        .unwrap_or_default()
}
/// The block as an edition shows it (its override over the base; proof not filled).
pub fn block_for(ebook: &Value, edition_id: &str, block_id: &str) -> Value {
    let Some(b) = ebook["blocks"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["id"] == block_id))
    else {
        return Value::Null;
    };
    let o = if edition_id == BASE_EDITION {
        Value::Null
    } else {
        eds(ebook)
            .iter()
            .find(|e| e["id"] == edition_id)
            .map_or(Value::Null, |e| e["blocks"][block_id].clone())
    };
    let mut m = js::o(b);
    if let Some(o) = o.as_object() {
        for (k, v) in o {
            if has_val(v) {
                m.insert(k.clone(), v.clone());
            }
        }
    }
    Value::Object(m)
}
fn pick_fields(f: &Value) -> Map<String, Value> {
    let mut m = Map::new();
    if let Some(o) = f.as_object() {
        for k in BLOCK_FIELDS {
            if let Some(v) = o.get(k) {
                m.insert(k.into(), v.clone());
            }
        }
    }
    m
}
/// Apply an editor patch (`{ rev?, title?, subtitle?, meta?, blocks?, base?, eds? }`) to the current ebook (pure).
pub fn apply_ebook_patch(cur: &Value, p: &Value) -> Value {
    let mut blocks: Vec<Value> = match p["blocks"].as_array() {
        Some(a) => a.clone(),
        None => cur["blocks"].as_array().cloned().unwrap_or_default(),
    };
    if let Some(base) = p["base"].as_object() {
        blocks = blocks
            .into_iter()
            .map(|b| {
                let f = base.get(&js::s(&b["id"])).filter(|f| js::truthy(f));
                match f {
                    Some(f) => {
                        let mut m = js::o(&b);
                        for (k, v) in pick_fields(f) {
                            m.insert(k, v);
                        }
                        Value::Object(m)
                    }
                    None => b,
                }
            })
            .collect();
    }
    let mut editions: Vec<Value> = eds(cur);
    if let Some(es) = p["eds"].as_object() {
        for (id, ep) in es {
            if id == BASE_EDITION {
                continue;
            }
            if ep.is_null() {
                editions.retain(|e| e["id"] != id.as_str());
                continue;
            }
            let idx = match editions.iter().position(|x| x["id"] == id.as_str()) {
                Some(i) => i,
                None => {
                    if !js::truthy(&ep["name"]) {
                        continue;
                    }
                    editions.push(json!({ "id": id, "name": ep["name"], "industries": [], "versionIds": [], "blocks": {} }));
                    editions.len() - 1
                }
            };
            let e = &mut editions[idx];
            for k in ["name", "industries", "versionIds"] {
                if let Some(v) = ep.get(k) {
                    e[k] = v.clone();
                }
            }
            if let Some(c) = ep.get("color") {
                if js::truthy(c) {
                    e["color"] = c.clone();
                } else if let Some(m) = e.as_object_mut() {
                    m.shift_remove("color");
                }
            }
            if let Some(bl) = ep["blocks"].as_object() {
                for (bid, f) in bl {
                    let o: Map<String, Value> = if f.is_null() {
                        Map::new()
                    } else {
                        pick_fields(f)
                            .into_iter()
                            .filter(|(_, v)| has_val(v))
                            .collect()
                    };
                    if !e["blocks"].is_object() {
                        e["blocks"] = json!({});
                    }
                    if let Some(m) = e["blocks"].as_object_mut() {
                        if o.is_empty() {
                            m.shift_remove(bid);
                        } else {
                            m.insert(bid.clone(), Value::Object(o));
                        }
                    }
                }
            }
        }
    }
    let mut out = js::o(cur);
    for k in ["title", "subtitle", "meta"] {
        let v = if p[k].is_null() {
            cur[k].clone()
        } else {
            p[k].clone()
        };
        if !v.is_null() || out.contains_key(k) {
            out.insert(k.into(), v);
        }
    }
    out.insert("blocks".into(), Value::Array(blocks));
    out.insert("editions".into(), Value::Array(editions));
    Value::Object(out)
}
