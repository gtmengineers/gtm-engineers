//! Drawn pictures: hero illustrations, wordmarks, product shots, small feature mocks, faces, icons and the ebook cover;
//! plus the logo and number lists blocks borrow from the page (Node `lib/lp-render/pictures.ts`).

use super::helpers::{esc, https_url, initials, js_num, js_slice, js_str, js_trim, lines, tpl};
use super::text::{e, items, w};
use super::types::Ctx;
use crate::looks::{MockData, PhotoOpts, mock_html, mock_kind, photo_img, pic, portrait_of};
use crate::tags::strip_hl;
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

/// `r[i] ?? ""`.
pub(crate) fn g(r: &[String], i: usize) -> &str {
    r.get(i).map_or("", String::as_str)
}
/// A hero illustration by key ("factory", "bank", "office") in two colors.
pub fn illo(key: &str, a: &str, b: &str) -> Option<String> {
    match key {
        "factory" => Some(tpl(X_11, &[("a", a), ("b", b)])),
        "bank" => Some(tpl(X_12, &[("a", a), ("b", b)])),
        "office" => {
            let w: String = (0..6)
                .flat_map(|r| {
                    (0..3).map(move |c| {
                        format!(
                            r#"<rect x="{}" y="{}" width="20" height="22"/>"#,
                            268 + c * 38,
                            62 + r * 40
                        )
                    })
                })
                .collect();
            let f: String = (0..4)
                .map(|r| {
                    format!(
                        r#"<rect x="140" y="{}" width="70" height="20"/>"#,
                        110 + r * 48
                    )
                })
                .collect();
            Some(tpl(X_13, &[("a", a), ("b", b), ("0", &w), ("1", &f)]))
        }
        _ => None,
    }
}
static WHO_SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[·,|]").expect("re"));
pub fn avatar_of(who: &str) -> String {
    initials(WHO_SPLIT.split(who).next().unwrap_or(who))
}
const GLYPHS: [&str; 8] = [
    r#"<circle cx="12" cy="12" r="8" fill="none" stroke="currentColor" stroke-width="3.2"/>"#,
    r#"<path d="M12 3l9 17H3z"/>"#,
    r#"<rect x="3" y="3" width="7" height="18" rx="2"/><rect x="14" y="8" width="7" height="13" rx="2"/>"#,
    r#"<path d="M12 2l10 10-10 10L2 12z"/>"#,
    r#"<path d="M12 2v20M2 12h20M5 5l14 14M19 5L5 19" stroke="currentColor" stroke-width="3" stroke-linecap="round"/>"#,
    r#"<path d="M3 21a9 9 0 0118 0z"/><circle cx="12" cy="6" r="4"/>"#,
    r##"<rect x="2" y="2" width="20" height="20" rx="6"/><circle cx="12" cy="12" r="4.5" fill="#fff"/>"##,
    r#"<path d="M4 20L12 4l8 16h-5l-3-6-3 6z"/>"#,
];
/// `ch.charCodeAt(0)` of a code point: its first UTF-16 unit.
pub(crate) fn first_unit(ch: char) -> u32 {
    let mut b = [0u16; 2];
    ch.encode_utf16(&mut b)[0] as u32
}
/// A made-up wordmark for a name with no logo: a glyph and a type style picked from the name.
pub fn wordmark(n: &str, c: &Ctx) -> String {
    let t = strip_hl(n);
    let mut h: u32 = 0;
    for ch in t.chars() {
        h = h.wrapping_mul(33).wrapping_add(first_unit(ch));
    }
    let st = [
        "font-weight:800;letter-spacing:-.03em",
        "font-weight:700;letter-spacing:.03em;text-transform:uppercase;font-size:.8em",
        "font-weight:700;letter-spacing:-.02em",
        "font-weight:600;letter-spacing:-.01em",
    ][(h % 4) as usize];
    format!(
        r#"<svg class="gl" viewBox="0 0 24 24" width="22" height="22" aria-hidden="true" fill="currentColor">{}</svg><span style="{st}">{}</span>"#,
        GLYPHS[((h >> 3) % 8) as usize],
        e(n, c)
    )
}
pub fn wmark(n: &str, c: &Ctx, cls: &str) -> String {
    let u = https_url(n);
    if u.is_empty() {
        format!(r#"<span class="{cls} wm2">{}</span>"#, wordmark(n, c))
    } else {
        format!(
            r#"<span class="{cls}"><img src="{}" alt="" width="112" height="28" referrerpolicy="no-referrer"></span>"#,
            esc(&u)
        )
    }
}
pub const STARS: &str = r#"<span class="stars" aria-label="5 out of 5">★★★★★</span>"#;
static NOT_AZ09: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-z0-9]+").expect("re"));
fn brand_name(c: &Ctx) -> String {
    js_str(&c.brand["name"])
}
fn host_word(c: &Ctx) -> String {
    let n = brand_name(c);
    let n = if n.is_empty() {
        "yourapp".to_string()
    } else {
        n
    };
    esc(&NOT_AZ09.replace_all(&n.to_lowercase(), ""))
}
/// The product, drawn: the hero's own shot fields (title, numbers, rows) in one of the picture kinds.
pub fn app_shot(s: &Value, c: &Ctx, dark: bool) -> String {
    let k = mock_kind(&w(s, "mock", c));
    if k.is_empty() || k == "dashboard" {
        return dash_shot(s, c, dark);
    }
    let a = &c.o["account"];
    let has_a = a.is_object();
    let st = w(s, "shot_title", c);
    let title = if !st.is_empty() {
        st
    } else if has_a {
        format!("{} · overview", js_str(&a["name"]))
    } else {
        "Overview".into()
    };
    let hw = host_word(c);
    let d = MockData {
        title: e(&title, c),
        brand: esc(&brand_name(c)),
        host: format!("app.{}.com", if hw.is_empty() { "yourapp" } else { &hw }),
        kpis: items(s, "kpis", c)
            .iter()
            .take(3)
            .map(|r| vec![e(g(r, 0), c), e(g(r, 1), c)])
            .collect(),
        rows: items(s, "rows", c)
            .iter()
            .take(6)
            .map(|r| {
                vec![
                    e(g(r, 0), c),
                    e(g(r, 1), c),
                    e(g(r, 2), c),
                    strip_hl(g(r, 3)),
                ]
            })
            .collect(),
        account: if has_a {
            Some(esc(&js_str(&a["name"])))
        } else {
            None
        },
    };
    mock_html(k, &d, dark)
}
/// A person's face for a quote: their own photo, else the sample portrait for a sample name, else "".
pub fn face(who: &str, own: &str, size: u32, cls: &str, alt: &str) -> String {
    let p = pic(own);
    let src = if p.is_empty() {
        portrait_of(&strip_hl(who))
    } else {
        p
    };
    if src.is_empty() {
        return String::new();
    }
    let sizes = format!("{size}px");
    photo_img(
        &src,
        &PhotoOpts {
            alt: Some(alt),
            w: size,
            h: size,
            cls,
            sizes: Some(&sizes),
            first: false,
        },
    )
}
pub fn sub_list(pts: &str, c: &Ctx) -> String {
    let ps: Vec<&str> = pts
        .split(';')
        .map(js_trim)
        .filter(|x| !x.is_empty())
        .collect();
    if ps.is_empty() {
        String::new()
    } else {
        format!(
            r#"<ul class="ibl">{}</ul>"#,
            ps.iter()
                .map(|x| format!("<li>{}</li>", e(x, c)))
                .collect::<String>()
        )
    }
}
/// Small pictures for feature cards past the first three: toggles, people and a trend.
pub fn mini(i: usize, title: &str, c: &Ctx) -> String {
    let v = i % 6;
    if v < 3 {
        return mock(v, title, c);
    }
    let t = e(title, c);
    if v == 3 {
        let rows: String = [
            ("Alert owners before due dates", true),
            ("Weekly digest to the team", true),
            ("Flag items at risk", true),
            ("Auto-assign new items", false),
        ]
        .iter()
        .map(|(l, on)| {
            format!(
                r#"<p class="mvt"><span class="mkt">{l}</span><i{}></i></p>"#,
                if *on { r#" class="on""# } else { "" }
            )
        })
        .collect();
        return format!(
            r#"<div class="mck"><div class="mkh"><b>{t}</b><span>Settings</span></div>{rows}</div>"#
        );
    }
    if v == 4 {
        let av: String = ["#6366f1", "#0ea5e9", "#f59e0b", "#10b981", "#ec4899"]
            .iter()
            .enumerate()
            .map(|(j, col)| format!(r#"<i style="background:{col}">{}</i>"#, &"SMLJD"[j..j + 1]))
            .collect();
        return format!(
            r#"<div class="mck"><div class="mkh"><b>{t}</b><span>Team</span></div><div class="mva">{av}<span>+12</span></div><p class="mvb"><b>Sarah</b> assigned <b>Q4 plan</b> to <b>Marcus</b> · 2m</p></div>"#
        );
    }
    tpl(X_53, &[("t", &t)])
}
static TONE_T: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(ok|warn|risk|info)$").expect("re"));
static TONE_RISK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)risk|missing|late|overdue").expect("re"));
static TONE_OK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)done|ok|signed|saved|paid|live|approved").expect("re"));
fn dash_shot(s: &Value, c: &Ctx, dark: bool) -> String {
    let kp: Vec<Vec<String>> = items(s, "kpis", c).into_iter().take(3).collect();
    let rw: Vec<Vec<String>> = items(s, "rows", c).into_iter().take(4).collect();
    let a = &c.o["account"];
    let st = w(s, "shot_title", c);
    let title = if !st.is_empty() {
        st
    } else if a.is_object() {
        format!("{} · overview", js_str(&a["name"]))
    } else {
        "Overview".into()
    };
    let tone = |fl: &str, t: &str| -> String {
        if TONE_T.is_match(t) {
            t.into()
        } else if TONE_RISK.is_match(fl) {
            "risk".into()
        } else if TONE_OK.is_match(fl) {
            "ok".into()
        } else {
            "warn".into()
        }
    };
    let delta = ["+12%", "+4", "+2.1%"];
    let nav = ["Overview", "Pipeline", "Accounts", "Reports", "Settings"];
    let line = [64, 58, 70, 52, 60, 38, 44, 26, 30, 18];
    let pts = line
        .iter()
        .enumerate()
        .map(|(i, y)| {
            format!(
                "{},{y}",
                js_num((i as f64 * 400.) / (line.len() - 1) as f64)
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    let bn = brand_name(c);
    let navs: String = nav
        .iter()
        .enumerate()
        .map(|(i, x)| {
            format!(
                r#"<span class="an{}"><i></i>{x}</span>"#,
                if i == 0 { " on" } else { "" }
            )
        })
        .collect();
    let avs: String = ["#f59e0b", "#10b981", "#6366f1"]
        .iter()
        .enumerate()
        .map(|(i, col)| format!(r#"<i style="background:{col}">{}</i>"#, &"JMS"[i..i + 1]))
        .collect();
    let kps = if kp.is_empty() {
        String::new()
    } else {
        format!(
            r#"<div class="akpi">{}</div>"#,
            kp.iter()
                .enumerate()
                .map(|(i, r)| format!(
                    "<div><span>{}</span><b>{}</b><em>{}</em></div>",
                    e(g(r, 1), c),
                    e(g(r, 0), c),
                    delta[i]
                ))
                .collect::<String>()
        )
    };
    let sid = esc(&js_str(&s["id"]));
    let lines_: String = [20, 40, 60]
        .iter()
        .map(|y| format!(r#"<line x1="0" x2="400" y1="{y}" y2="{y}"/>"#))
        .collect();
    let months: String = ["Jan", "Feb", "Mar", "Apr", "May", "Jun"]
        .iter()
        .map(|m| format!("<span>{m}</span>"))
        .collect();
    let rows = if rw.is_empty() {
        String::new()
    } else {
        let cols = ["#6366f1", "#0ea5e9", "#f59e0b", "#10b981"];
        format!(
            r#"<div class="arows">{}</div>"#,
            rw.iter()
                .enumerate()
                .map(|(i, r)| {
                    let (t, d, fl) = (g(r, 0), g(r, 1), g(r, 2));
                    format!(
                        r#"<div class="ar"><i style="background:{}">{}</i><span><b>{}</b>{}</span>{}</div>"#,
                        cols[i % 4],
                        esc(&js_slice(&initials(&strip_hl(t)), 0, Some(1))),
                        e(t, c),
                        if d.is_empty() { String::new() } else { format!("<em>{}</em>", e(d, c)) },
                        if fl.is_empty() { String::new() } else { format!(r#"<span class="flag f-{}">{}</span>"#, tone(fl, g(r, 3)), e(fl, c)) }
                    )
                })
                .collect::<String>()
        )
    };
    tpl(
        X_63,
        &[
            ("0", if dark { " dk" } else { "" }),
            ("1", &host_word(c)),
            (
                "2",
                &esc(&js_slice(
                    &initials(if bn.is_empty() { "•" } else { &bn }),
                    0,
                    Some(1),
                )),
            ),
            ("3", &navs),
            ("4", &e(&title, c)),
            ("5", &avs),
            ("6", &kps),
            ("7", &sid),
            ("8", &lines_),
            ("9", &sid),
            ("10", &months),
            ("11", &rows),
            ("pts", &pts),
        ],
    )
}
/// Logo names for a block: its own list, else the page's logo strip; never the visiting company's own.
pub fn logo_names(s: &Value, key: &str, c: &Ctx) -> Vec<String> {
    let own = c.o["account"]["name"].as_str().map(str::to_lowercase);
    let mut names = lines(&w(s, key, c));
    if names.is_empty()
        && let Some(l) = c.sections.iter().find(|x| x["kind"] == "logos")
    {
        names = lines(&w(l, "names", c));
    }
    names
        .into_iter()
        .filter(|n| {
            own.as_ref()
                .is_none_or(|o| o.is_empty() || strip_hl(n).to_lowercase() != *o)
        })
        .collect()
}
/// Numbers for a block: its own list, else the page's numbers or case-study numbers.
pub fn stat_rows(s: &Value, key: &str, c: &Ctx) -> Vec<Vec<String>> {
    let mut r = items(s, key, c);
    if r.is_empty()
        && let Some(n) = c.sections.iter().find(|x| x["kind"] == "numbers")
    {
        r = items(n, "items", c);
    }
    if r.is_empty()
        && let Some(k) = c.sections.iter().find(|x| x["kind"] == "case")
    {
        r = items(k, "stats", c);
    }
    r.truncate(4);
    r
}
static YES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(✓|✔|yes|y|true|included)$").expect("re"));
static NO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(–|-|—|✗|✕|×|x|no|none|n/a)$").expect("re"));
pub fn yes(v: &str) -> bool {
    YES.is_match(js_trim(&strip_hl(v)))
}
pub fn no(v: &str) -> bool {
    NO.is_match(js_trim(&strip_hl(v)))
}
pub const ICK: &str = r#"<svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><path d="M3.5 8.5l3 3 6-7" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;
pub const IX: &str = r#"<svg viewBox="0 0 16 16" width="12" height="12" aria-hidden="true"><path d="M4 4l8 8M12 4l-8 8" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/></svg>"#;
pub const PLAY: &str = r#"<svg viewBox="0 0 24 24" width="26" height="26" aria-hidden="true"><path d="M8 5.5v13l11-6.5z" fill="currentColor"/></svg>"#;
pub fn cell(v: &str, c: &Ctx) -> String {
    if yes(v) {
        format!(r#"<span class="yn y">{ICK}</span>"#)
    } else if no(v) {
        format!(r#"<span class="yn n">{IX}</span>"#)
    } else {
        e(v, c)
    }
}
/// A small product-style picture for a point with no image of its own: bars, a checked list or a ring, in the accent.
pub fn mock(i: usize, title: &str, c: &Ctx) -> String {
    let t = e(title, c);
    if i.is_multiple_of(3) {
        let bars: String = [38, 56, 44, 70, 62, 88]
            .iter()
            .enumerate()
            .map(|(j, h)| {
                format!(
                    r#"<i style="height:{h}%"{}></i>"#,
                    if j == 5 { r#" class="on""# } else { "" }
                )
            })
            .collect();
        return format!(
            r#"<div class="mck"><div class="mkh"><b>{t}</b><span>This quarter</span></div><div class="bars">{bars}</div></div>"#
        );
    }
    if i % 3 == 1 {
        let rows: String = [("Q4 planning review", "Dec 4", "Owner set"), ("Vendor onboarding", "Dec 9", "Done"), ("Security review", "Dec 12", "Shared"), ("Budget sign-off", "Dec 18", "Needs a look")]
            .iter()
            .enumerate()
            .map(|(j, (a, d, st))| format!(r#"<div class="mkr"><span class="yn {}">{}</span><span class="mkt"><b>{a}</b> · {d}</span><span class="mks{}">{st}</span></div>"#, if j < 3 { "y" } else { "w" }, if j < 3 { ICK } else { "!" }, if j < 3 { "" } else { " w" }))
            .collect();
        return format!(
            r#"<div class="mck"><div class="mkh"><b>{t}</b><span>Today</span></div>{rows}</div>"#
        );
    }
    let ring: String = [("On track", "74%"), ("Needs a look", "18%"), ("At risk", "8%")]
        .iter()
        .enumerate()
        .map(|(j, (l, v))| format!(r#"<p><i style="background:{}"></i><span class="mkt">{l}</span><b class="mkv">{v}</b></p>"#, ["var(--ac)", "#f5b84a", "#ef6b61"][j]))
        .collect();
    format!(
        r#"<div class="mck"><div class="mkh"><b>{t}</b><span>Live</span></div><div class="ring"><span style="background:conic-gradient(var(--ac) 0 74%,var(--acs) 74% 100%)"><b>74%</b></span><div>{ring}</div></div></div>"#
    )
}
#[allow(non_snake_case)]
pub fn BOOK(ed: &str, title: &str, meta: &str, brand_name: &str) -> String {
    format!(
        r#"<div class="book"><div class="bk"><span class="ed">{ed}</span><b>{title}</b><span class="meta">{meta}</span><span class="bn">{brand_name}</span><span class="mk"></span><span class="mk2"></span></div></div>"#
    )
}

pub(crate) const X_11: &str = r##"<svg class="illo" viewBox="0 0 600 320" preserveAspectRatio="xMaxYMax meet" aria-hidden="true"><g fill="⟦a⟧"><rect x="40" y="170" width="120" height="150"/><path d="M160 320V190l60-35v35l60-35v35l60-35v165Z"/><rect x="360" y="120" width="34" height="200"/><rect x="410" y="90" width="28" height="230"/><rect x="455" y="180" width="140" height="140"/></g><g fill="⟦b⟧"><circle cx="377" cy="95" r="16"/><circle cx="392" cy="70" r="12"/><circle cx="424" cy="62" r="13"/><circle cx="436" cy="40" r="9"/></g><g fill="#fff" opacity=".7"><rect x="60" y="200" width="22" height="22"/><rect x="100" y="200" width="22" height="22"/><rect x="475" y="205" width="24" height="18"/><rect x="515" y="205" width="24" height="18"/><rect x="555" y="205" width="24" height="18"/></g></svg>"##;

pub(crate) const X_12: &str = r#"<svg class="illo" viewBox="0 0 600 320" preserveAspectRatio="xMaxYMax meet" aria-hidden="true"><g fill="⟦a⟧"><path d="M300 60 470 130H130Z"/><rect x="140" y="140" width="320" height="16"/><rect x="160" y="160" width="26" height="120"/><rect x="220" y="160" width="26" height="120"/><rect x="280" y="160" width="26" height="120"/><rect x="340" y="160" width="26" height="120"/><rect x="400" y="160" width="26" height="120"/><rect x="130" y="280" width="340" height="20"/><rect x="500" y="110" width="80" height="210"/></g><g fill="⟦b⟧"><rect x="512" y="125" width="16" height="16"/><rect x="540" y="125" width="16" height="16"/><rect x="512" y="155" width="16" height="16"/><rect x="540" y="155" width="16" height="16"/></g></svg>"#;

pub(crate) const X_13: &str = r#"<svg class="illo" viewBox="0 0 600 320" preserveAspectRatio="xMaxYMax meet" aria-hidden="true"><g fill="⟦a⟧"><rect x="120" y="90" width="110" height="230"/><rect x="250" y="40" width="130" height="280"/><rect x="400" y="130" width="90" height="190"/><rect x="505" y="170" width="80" height="150"/></g><g fill="⟦b⟧">⟦0⟧⟦1⟧</g></svg>"#;

pub(crate) const X_53: &str = r#"<div class="mck"><div class="mkh"><b>⟦t⟧</b><span>Last 90 days</span></div><div class="mvs"><b>9.4 hrs</b><em>▲ 31%</em></div><svg class="mvl" viewBox="0 0 200 50" preserveAspectRatio="none"><polyline points="0,44 25,40 50,42 75,30 100,33 125,22 150,24 175,12 200,8"/></svg></div>"#;

pub(crate) const X_63: &str = r#"<div class="app⟦0⟧" aria-hidden="true"><div class="abar"><span class="dot3"><i></i><i></i><i></i></span><span class="url">app.⟦1⟧.com</span></div>
<div class="abody"><div class="aside"><span class="am">⟦2⟧</span>⟦3⟧</div>
<div class="amain"><div class="ahd"><b>⟦4⟧</b><span class="avs">⟦5⟧</span></div>
⟦6⟧
<div class="achart"><svg viewBox="0 0 400 80" preserveAspectRatio="none"><defs><linearGradient id="ag⟦7⟧" x1="0" x2="0" y1="0" y2="1"><stop offset="0" stop-color="var(--ac)" stop-opacity=".35"/><stop offset="1" stop-color="var(--ac)" stop-opacity="0"/></linearGradient></defs><g stroke="currentColor" stroke-opacity=".08">⟦8⟧</g><polygon points="0,80 ⟦pts⟧ 400,80" fill="url(#ag⟦9⟧)"/><polyline points="⟦pts⟧" fill="none" stroke="var(--ac)" stroke-width="2.5" vector-effect="non-scaling-stroke"/></svg><div class="ax">⟦10⟧</div></div>
⟦11⟧
</div></div></div>"#;
