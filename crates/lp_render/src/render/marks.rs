//! The brand logo and mark, the visiting company's mark, and the CSS that shows the dark-background logo where the page
//! is dark (Node `lib/lp-render/marks.ts`).

use super::helpers::{esc, https_url, initials, ink_of, js_slice, js_str, js_trim};
use super::types::Ctx;
use crate::tags::strip_hl;
use serde_json::Value;
use std::sync::LazyLock;

const NEUTRAL_MARK: &str = r#"<svg viewBox="0 0 24 24" width="15" height="15" fill="currentColor" aria-hidden="true"><rect x="3" y="3" width="8" height="8" rx="2"/><rect x="13" y="3" width="8" height="8" rx="2" opacity=".6"/><rect x="3" y="13" width="8" height="8" rx="2" opacity=".6"/><rect x="13" y="13" width="8" height="8" rx="2"/></svg>"#;
/// The brand logo as <img>: with a dark-background version, both (.lgl on light, .lgd on dark).
pub fn logo_imgs(brand: &Value, alt: &str) -> String {
    let l = https_url(&js_str(&brand["logoUrl"]));
    if l.is_empty() {
        return String::new();
    }
    let d = https_url(&js_str(&brand["logoDarkUrl"]));
    let img = |u: &str, cls: &str| {
        format!(
            r#"<img{} src="{}" alt="{}" referrerpolicy="no-referrer">"#,
            if cls.is_empty() {
                String::new()
            } else {
                format!(r#" class="{cls}""#)
            },
            esc(u),
            esc(alt)
        )
    };
    if !d.is_empty() && d != l {
        format!("{}{}", img(&l, "lgl"), img(&d, "lgd"))
    } else {
        img(&l, "")
    }
}
const DARK_BG: [&str; 11] = [
    ".lp .ftr:not(.fsimple)",
    ".lp .vgen",
    ".lp .hdark",
    ".lp .hbook",
    ".lp .bg-dark",
    ".lp .nav:has(+ main>.hero.hdark:first-child)",
    ".lp .nav:has(+ main>.hero.hbook:first-child)",
    ".lp.k-dark",
    ".lp.lpdk",
    ".lp.lpdkt .nav",
    ".lp.lpdkt .hero:not(.hdark):not(.hbook)",
];
pub static LOGO_CSS: LazyLock<String> = LazyLock::new(|| {
    let a = DARK_BG
        .iter()
        .map(|x| format!("{x} .lgl"))
        .collect::<Vec<_>>()
        .join(",");
    let b = DARK_BG
        .iter()
        .map(|x| format!("{x} .lgd"))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        ".lp .lgd{{display:none!important}}{a}{{display:none!important}}{b}{{display:inline-block!important}}"
    )
});
pub fn brand_mark(c: &Ctx) -> String {
    let logo = https_url(&js_str(&c.brand["logoUrl"]));
    let name = js_str(&c.brand["name"]);
    if logo.is_empty() && js_trim(&strip_hl(&name)).is_empty() {
        return format!(
            r#"<span class="brand" aria-label="Home"><span class="bmark">{NEUTRAL_MARK}</span></span>"#
        );
    }
    if !logo.is_empty() {
        format!(
            r#"<span class="brand">{}</span>"#,
            logo_imgs(&c.brand, &name)
        )
    } else {
        let n = if name.is_empty() {
            "•".to_string()
        } else {
            name.clone()
        };
        format!(
            r#"<span class="brand"><span class="bmark">{}</span>{}</span>"#,
            esc(&js_slice(&initials(&n), 0, Some(1))),
            esc(&name)
        )
    }
}
pub fn company_mark(c: &Ctx, small: bool) -> String {
    let a = &c.o["account"];
    let logo = https_url(&js_str(&a["logo"]));
    let name = js_str(&a["name"]);
    if !logo.is_empty() && !small {
        format!(
            r#"<img src="{}" alt="" referrerpolicy="no-referrer">"#,
            esc(&logo)
        )
    } else {
        format!(
            r#"<i class="cmk" style="background:{}">{}</i>"#,
            ink_of(&name),
            esc(&initials(&name))
        )
    }
}
