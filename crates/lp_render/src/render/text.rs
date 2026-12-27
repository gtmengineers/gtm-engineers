//! A field's words with tags handled for the mode, escaping into marks or chips, and the section wrapper every block uses
//! (Node `lib/lp-render/text.ts`).

use super::helpers::{cells, esc, js_str, js_trim, lines, truthy};
use super::types::Ctx;
use crate::layouts::{default_layout, layout_of};
use crate::looks::bg_of;
use crate::tags::{HL_AI, HL_END, HL_FB, HL_TAG, strip_hl, tag, tag_re};
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

static SP2: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s{2,}").expect("re"));
static SP_PUNCT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+([,.!?:;])").expect("re"));

fn fill(t: &str, hl: bool, mode: &str, tags: &Value) -> (String, usize) {
    let mut missing = 0usize;
    let text = tag_re()
        .replace_all(t, |c: &regex::Captures| {
            let key = &c[1];
            let v = tags
                .get(key)
                .and_then(Value::as_str)
                .map(js_trim)
                .unwrap_or("");
            let f = c.get(2).map_or("", |m| js_trim(m.as_str()));
            if mode == "chips" {
                let x = if !v.is_empty() {
                    v.to_string()
                } else if !f.is_empty() {
                    f.to_string()
                } else {
                    tag(key).map_or(key.to_string(), |d| d.label.to_string())
                };
                return format!("{HL_TAG}{x}{HL_END}");
            }
            if !v.is_empty() {
                return if hl {
                    format!("{HL_TAG}{v}{HL_END}")
                } else {
                    v.to_string()
                };
            }
            if !f.is_empty() {
                return if hl {
                    format!("{HL_FB}{f}{HL_END}")
                } else {
                    f.to_string()
                };
            }
            missing += 1;
            String::new()
        })
        .into_owned();
    if missing > 0 {
        let a = SP2.replace_all(&text, " ");
        let b = SP_PUNCT.replace_all(&a, "$1");
        (js_trim(&b).to_string(), missing)
    } else {
        (text, 0)
    }
}

/// A field's words with tags handled for the mode. Returns marker-bearing text; `e` escapes and turns markers into tags.
pub fn words_of(s: &Value, k: &str, c: &Ctx) -> String {
    let raw = js_str(&s["f"][k]);
    let o = c.o;
    let mode = c.mode();
    let id = format!("{}.{k}", js_str(&s["id"]));
    let rule = &o["parts"][&id];
    let hl = mode == "highlight";
    let (text, missing) = fill(&raw, hl, mode, &o["tags"]);
    let t = if missing > 0 && truthy(&rule["fallback"]) {
        fill(&js_str(&rule["fallback"]), hl, mode, &o["tags"]).0
    } else {
        text
    };
    if hl
        && !t.is_empty()
        && o["ai"]
            .as_array()
            .is_some_and(|a| a.iter().any(|x| x.as_str() == Some(&id)))
    {
        return format!("{HL_AI}{}{HL_END}", strip_hl(&t));
    }
    t
}
/// Escape, then markers → <mark>/<span class="tok">.
pub fn e(s: &str, c: &Ctx) -> String {
    let x = esc(s);
    match c.mode() {
        "fill" => strip_hl(&x),
        "chips" => x
            .replace([HL_TAG, HL_FB, HL_AI], r#"<span class="tok">"#)
            .replace(HL_END, "</span>"),
        _ => x
            .replace(HL_TAG, r#"<mark class="pz">"#)
            .replace(
                HL_FB,
                r#"<mark class="pz fb" title="Fallback: this account has no value">"#,
            )
            .replace(
                HL_AI,
                r#"<mark class="pz ai" title="Written by your AI when published">"#,
            )
            .replace(HL_END, "</mark>"),
    }
}

fn kind_name(kind: &str) -> &str {
    match kind {
        "nav" => "Top bar",
        "hero" => "Hero",
        "logos" => "Customer logos",
        "asset" => "Ebook + form",
        "case" => "Case study",
        "cta" => "Closing button",
        "form" => "Form",
        "quote" => "Testimonials",
        "video" => "Video",
        "footer" => "Footer",
        "pricing" => "Pricing",
        k => k,
    }
}
/// The section wrapper; `tag` None = header/footer/section by kind.
pub fn wrap(s: &Value, c: &Ctx, cls: &str, inner: &str, extra: &str, tag: Option<&str>) -> String {
    let kind = js_str(&s["kind"]);
    let id = js_str(&s["id"]);
    let tag = tag.unwrap_or(match kind.as_str() {
        "nav" => "header",
        "footer" => "footer",
        _ => "section",
    });
    let chg = c.o["changed"]
        .as_array()
        .is_some_and(|a| a.iter().any(|x| x.as_str() == Some(&id)));
    let name = kind_name(&kind);
    let l = if truthy(&s["layout"]) {
        layout_of(s)
    } else {
        ""
    };
    let lc = if !l.is_empty() && l != default_layout(&kind) {
        format!(" L-{l}")
    } else {
        String::new()
    };
    let mut extra = extra.to_string();
    if !l.is_empty() {
        extra.push_str(&format!(r#" data-layout="{}""#, esc(l)));
    }
    let mut cls = cls.to_string();
    let bg = bg_of(&js_str(&s["f"]["bg"]));
    if !bg.is_empty() {
        cls.push_str(&format!(" bg-{bg}"));
    }
    format!(
        r#"<{tag} class="{cls}{lc}{}{}" data-sid="{}" data-kind="{kind}" data-name="{}"{}{extra}>{inner}</{tag}>"#,
        if chg { " chg" } else { "" },
        if truthy(&s["hidden"]) {
            " isHidden"
        } else {
            ""
        },
        esc(&id),
        esc(name),
        if chg { r#" data-changed="1""# } else { "" }
    )
}
/// A field's words in a tag (`""` when empty).
pub fn t(s: &Value, k: &str, c: &Ctx, tag: &str, cls: &str) -> String {
    let w = words_of(s, k, c);
    if w.is_empty() {
        return String::new();
    }
    format!(
        "<{tag}{}{}>{}</{tag}>",
        if cls.is_empty() {
            String::new()
        } else {
            format!(r#" class="{cls}""#)
        },
        if c.editable() {
            format!(r#" data-k="{}.{k}""#, esc(&js_str(&s["id"])))
        } else {
            String::new()
        },
        e(&w, c)
    )
}
/// `T(s, k, c)` with the defaults (a span).
pub fn ts(s: &Value, k: &str, c: &Ctx) -> String {
    t(s, k, c, "span", "")
}
pub fn w(s: &Value, k: &str, c: &Ctx) -> String {
    words_of(s, k, c)
}
pub fn items(s: &Value, k: &str, c: &Ctx) -> Vec<Vec<String>> {
    lines(&w(s, k, c)).iter().map(|l| cells(l)).collect()
}
pub fn sid_(s: &Value) -> String {
    format!(r#" id="{}""#, esc(&js_str(&s["id"])))
}
