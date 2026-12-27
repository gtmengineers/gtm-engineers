//! What the AI's Markdown becomes on the screens, and the live Content Score of a draft: the app's
//! `markdownToBlocks` (search-tools.ts), `issueBlocks` (gtm-tools.ts) and `liveScore` (lib/score.ts, the parts the
//! tools answer with). Checked against the app's own functions on fixed inputs (`crates/server/vectors/mcp-text.json`, made by
//! `crates/server/vectors/gen-mcp-text.mts`).

use gtm_areas::toolkit::js;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

fn re(p: &str) -> Regex {
    Regex::new(p).expect("pattern")
}
static PARAS: LazyLock<Regex> = LazyLock::new(|| re(r"\n{2,}"));

pub use gtm_areas::search::markdown::markdown_to_blocks;

/// Markdown → the newsletter editor's blocks: ## headings, paragraphs, [Button text](https://…) alone on a line,
/// --- dividers.
pub fn issue_blocks(md: &str, id: &mut dyn FnMut() -> String) -> Vec<Value> {
    static BTN: LazyLock<Regex> = LazyLock::new(|| re(r"^\[([^\]]+)\]\((https?://[^)]+)\)$"));
    static RULE: LazyLock<Regex> = LazyLock::new(|| re(r"^-{3,}$"));
    static HEAD: LazyLock<Regex> = LazyLock::new(|| re(r"^#{1,6}\s"));
    static HASHES: LazyLock<Regex> = LazyLock::new(|| re(r"^#+\s*"));
    let mut out = vec![];
    let md = md.replace('\r', "");
    for chunk in PARAS.split(&md) {
        let t = chunk.trim();
        if t.is_empty() {
            continue;
        }
        if RULE.is_match(t) {
            out.push(json!({ "id": id(), "kind": "divider", "text": "" }));
        } else if let Some(b) = BTN.captures(t) {
            out.push(json!({ "id": id(), "kind": "button", "text": &b[1], "href": &b[2] }));
        } else if HEAD.is_match(t) {
            let mut lines = t.split('\n');
            let h = lines.next().unwrap_or("");
            let rest = lines.collect::<Vec<_>>().join("\n");
            out.push(json!({ "id": id(), "kind": "heading", "text": HASHES.replace(h, "") }));
            if !rest.trim().is_empty() {
                out.push(json!({ "id": id(), "kind": "text", "text": rest.trim() }));
            }
        } else {
            out.push(json!({ "id": id(), "kind": "text", "text": t }));
        }
    }
    out
}

fn arr(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}
fn st(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}
/// `x.score` hash of lib/score.ts: `(x * 31 + c) >>> 0` over the string's code points.
fn hash(s: &str) -> u32 {
    let mut x: u32 = 0;
    for c in s.chars() {
        let mut b = [0u16; 2];
        let unit = c.encode_utf16(&mut b)[0];
        x = x.wrapping_mul(31).wrapping_add(u32::from(unit));
    }
    x
}

/// Targets from the chosen top pages (top 3, 5 or 10, minus any excluded): (words range, sections range).
fn basis(r: &Value, top: usize) -> ([f64; 2], [f64; 2]) {
    let pool: Vec<&Value> = arr(&r["serp"])
        .iter()
        .filter(|x| {
            js::truthy(&x["readable"]) && !js::truthy(&x["excluded"]) && !js::truthy(&x["mine"])
        })
        .take(top)
        .collect();
    let sorted = |k: &str| {
        let mut v: Vec<f64> = pool.iter().map(|x| num(&x[k])).collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        v
    };
    let (words, heads) = (sorted("words"), sorted("headings"));
    let q = |a: &[f64], f: f64| -> f64 {
        if a.is_empty() {
            return 0.0;
        }
        let i = js::round((a.len() - 1) as f64 * f).max(0.0) as usize;
        a[i.min(a.len() - 1)]
    };
    let mut lo = js::round(q(&words, 0.2) / 100.0) * 100.0;
    let mut hi = js::round(q(&words, 0.8) / 100.0) * 100.0;
    let mid = (lo + hi) / 2.0;
    if mid != 0.0 && hi - lo < f64::max(100.0, mid * 0.15) {
        lo = f64::max(50.0, js::round(mid * 0.85 / 50.0) * 50.0);
        hi = js::round(mid * 1.15 / 50.0) * 50.0;
    }
    ([lo, hi], [q(&heads, 0.2), q(&heads, 0.8)])
}

/// `liveScore(p, blocks, [])` for a draft the AI saved: the total, its words and sections, the word target and each
/// term's state. None without research (no brief yet).
pub fn live_score(p: &Value, blocks: &[Value]) -> Option<Value> {
    static WORD: LazyLock<Regex> = LazyLock::new(|| re(r"[A-Za-z0-9’'$%-]+"));
    static TABLE: LazyLock<Regex> = LazyLock::new(|| re(r"[|-]"));
    static QA: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^Q:|^A:"));
    let r = &p["research"];
    if !js::truthy(r) {
        return None;
    }
    let (bw, bh) = basis(r, 5);
    let kind = |b: &Value| st(&b["kind"]).to_owned();
    let body = blocks
        .iter()
        .filter(|b| kind(b) != "h1")
        .map(|b| {
            if kind(b) == "table" {
                TABLE.replace_all(st(&b["text"]), " ").into_owned()
            } else {
                QA.replace_all(st(&b["text"]), "").into_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let words = WORD.find_iter(&body).count() as f64;
    let count = |k: &[&str]| {
        blocks
            .iter()
            .filter(|b| k.contains(&kind(b).as_str()))
            .count() as f64
    };
    let (headings, paragraphs, images) = (
        count(&["h2"]),
        count(&["p", "list"]),
        count(&["image", "video"]),
    );
    let target = match (bw[0] + bw[1]) / 2.0 {
        x if x == 0.0 || x.is_nan() => 2000.0,
        x => x,
    };
    let scale = (words / target).clamp(0.15, 1.0);
    let terms: Vec<Value> = arr(&r["terms"])
        .iter()
        .map(|t| {
            let term = st(&t["term"]);
            let min = f64::max(1.0, js::round(num(&t["min"]) * scale));
            let max = f64::max(min + 1.0, js::round(num(&t["max"]) * scale));
            let c = Regex::new(&format!(r"(?i)\b{}(s|es)?\b", regex::escape(term)))
                .map_or(0, |x| x.find_iter(&body).count()) as f64;
            let state = if c == 0.0 {
                "missing"
            } else if c < min {
                "low"
            } else if c > max {
                "high"
            } else {
                "ok"
            };
            json!({ "term": term, "count": c as i64, "min": min as i64, "max": max as i64, "state": state })
        })
        .collect();
    let kw = st(&p["keyword"]).to_lowercase();
    let kw_words: Vec<String> = kw
        .split(' ')
        .filter(|w| len16(w) > 3)
        .map(|w| w.strip_suffix('s').unwrap_or(w).to_owned())
        .collect();
    let title = blocks
        .iter()
        .find(|b| kind(b) == "h1")
        .map(|b| st(&b["text"]).to_lowercase())
        .unwrap_or_default();
    let in_title = kw_words.iter().all(|w| title.contains(w.as_str()));
    let in_headings = blocks
        .iter()
        .filter(|b| {
            kind(b) == "h2" && {
                let t = st(&b["text"]).to_lowercase();
                kw_words.iter().any(|w| t.contains(w.as_str()))
            }
        })
        .count();
    let hr = [f64::max(3.0, bh[0]), 0.0];
    let hr = [hr[0], f64::max(f64::max(hr[0] + 2.0, 5.0), bh[1])];
    let para = [
        f64::max(3.0, js::round(target / 220.0)),
        f64::max(5.0, js::round(target / 110.0)),
    ];
    let img = [2.0, 3.0 + f64::from(hash(&kw_raw(p)) % 3)];
    let in_range = |v: f64, [lo, hi]: [f64; 2]| {
        if v >= lo && v <= hi {
            1.0
        } else if v < lo {
            v / lo
        } else {
            hi / v
        }
    };
    let term_score = terms
        .iter()
        .map(|t| match st(&t["state"]) {
            "ok" => 1.0,
            "low" | "high" => 0.5,
            _ => 0.0,
        })
        .sum::<f64>()
        / f64::max(1.0, terms.len() as f64);
    let structure = (in_range(headings, hr)
        + f64::min(1.0, images / img[0])
        + if paragraphs >= 3.0 {
            1.0
        } else {
            paragraphs / 3.0
        })
        / 3.0;
    let meta = len16(st(&p["outline"]["meta"]));
    let on_page = (f64::from(u8::from(in_title))
        + f64::from(u8::from(in_headings > 0))
        + f64::from(u8::from((120..=160).contains(&meta))))
        / 3.0;
    let seo = js::round(100.0 * (0.55 * term_score + 0.25 * structure + 0.2 * on_page));
    let main_missing = terms.first().is_some_and(|t| t["state"] == "missing");
    let total = f64::min(if main_missing { 69.0 } else { 100.0 }, seo);
    Some(json!({
        "total": total as i64, "seo": seo as i64, "ai": null, "words": words as i64, "headings": headings as i64,
        "paragraphs": paragraphs as i64, "images": images as i64,
        "ranges": { "words": [bw[0] as i64, bw[1] as i64], "headings": [hr[0] as i64, hr[1] as i64], "paragraphs": [para[0] as i64, para[1] as i64], "images": [img[0] as i64, img[1] as i64] },
        "terms": terms, "keywordInTitle": in_title, "keywordInHeadings": in_headings,
    }))
}

/// `hash(p.keyword)` reads the keyword as saved (not lowercased).
fn kw_raw(p: &Value) -> String {
    st(&p["keyword"]).to_owned()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    fn no_ids(v: Vec<Value>) -> Vec<Value> {
        v.into_iter()
            .map(|mut b| {
                if let Some(o) = b.as_object_mut() {
                    o.remove("id");
                }
                b
            })
            .collect()
    }

    #[test]
    fn same_as_the_app() {
        let v: Value =
            serde_json::from_str(include_str!("../../../vectors/mcp-text.json")).expect("vectors");
        let mut id = || "x".to_owned();
        for c in v["markdown"].as_array().expect("md") {
            let got = no_ids(super::markdown_to_blocks(
                c["md"].as_str().expect("md"),
                "T",
                &mut id,
            ));
            assert_eq!(json!(got), c["blocks"], "markdown {}", c["md"]);
        }
        for c in v["issues"].as_array().expect("issues") {
            let got = no_ids(super::issue_blocks(c["md"].as_str().expect("md"), &mut id));
            assert_eq!(json!(got), c["blocks"], "issue {}", c["md"]);
        }
        for c in v["scores"].as_array().expect("scores") {
            let blocks = super::markdown_to_blocks(
                c["markdown"].as_str().expect("m"),
                c["title"].as_str().expect("t"),
                &mut id,
            );
            let got = super::live_score(&c["page"], &blocks);
            let got = got.map_or(Value::Null, |mut s| {
                s.as_object_mut().map(|o| o.remove("ai"));
                s
            });
            assert_eq!(got, c["score"], "score for {}", c["page"]["keyword"]);
        }
    }
}
