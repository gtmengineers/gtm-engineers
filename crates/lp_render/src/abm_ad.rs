//! `lib/abm-ad.ts`: 1:1 ads (a master design per stage or offer, a finished ad per company): sizes, layouts,
//! `{company}` / `{industry}` filling and the checks on one company's words.
use crate::lp::js;
use crate::proof::re;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

/// AD_OUT: size key → `{ label, w, h, gen }`.
pub fn ad_out() -> &'static Value {
    static V: LazyLock<Value> = LazyLock::new(|| {
        json!({
            "wide": { "label": "1200 × 627 · feed", "w": 1200, "h": 627, "gen": "li-1.91" },
            "square": { "label": "1080 × 1080 · square", "w": 1080, "h": 1080, "gen": "li-1x1" },
        })
    });
    &V
}
pub fn layout_label(k: &str) -> Option<&'static str> {
    Some(match k {
        "left" => "Picture right, words left",
        "over" => "Words over the picture",
        "number" => "Big number",
        "quote" => "Quote card",
        _ => return None,
    })
}
pub const HEADLINE_MAX: usize = 70;
pub const LINE_MAX: usize = 90;
pub const BUTTON_MAX: usize = 20;

static SLOT: LazyLock<Regex> = LazyLock::new(|| re(r"\{(company|industry)\}"));
/// `{company}` and `{industry}` filled from `{ name, industry? }`; None when one it needs is missing.
pub fn fill(t: &str, a: &Value) -> Option<String> {
    let mut miss = false;
    let out = SLOT
        .replace_all(t, |c: &regex::Captures| {
            let v = if &c[1] == "company" {
                &a["name"]
            } else {
                &a["industry"]
            };
            if !js::truthy(v) {
                miss = true;
            }
            if v.is_null() { String::new() } else { js::s(v) }
        })
        .into_owned();
    if miss { None } else { Some(out) }
}
static BLANK: LazyLock<Regex> = LazyLock::new(|| re(r"\[[^\]]*\]|\{[a-z]+\}"));
static NUMS: LazyLock<Regex> = LazyLock::new(|| re(r"[0-9][0-9,.]*%?"));
/// Checks on one company's words `{ headline, line, button }`.
pub fn check_ad(v: &Value, facts: &str, competitors: &[String]) -> Vec<String> {
    let (h, l) = (js::s(&v["headline"]), js::s(&v["line"]));
    let mut out = Vec::new();
    if js::len(&h) > HEADLINE_MAX {
        out.push(format!(
            "Headline too long ({}/{HEADLINE_MAX})",
            js::len(&h)
        ));
    }
    if js::len(&l) > LINE_MAX {
        out.push(format!("Line too long ({}/{LINE_MAX})", js::len(&l)));
    }
    let both = format!("{h} {l}");
    if BLANK.is_match(&both) {
        out.push("A blank is left".into());
    }
    for n in NUMS.find_iter(&l) {
        let n = n.as_str();
        if !facts.contains(n.strip_suffix('%').unwrap_or(n)) {
            out.push(format!("A number with no source ({n})"));
            break;
        }
    }
    let low = both.to_lowercase();
    if competitors
        .iter()
        .any(|c| !c.is_empty() && low.contains(c.to_lowercase().split('.').next().unwrap_or("")))
    {
        out.push("Names a competitor".into());
    }
    out
}
