//! Page looks, photos and product pictures (Node `lib/lp-looks.ts`). Photos: free-license photos served from our own
//! origin (`/lp-photos/`); product pictures ("mock" on the hero): nine kinds drawn in HTML/CSS/SVG; page looks ("look"
//! on the hero) and section backgrounds ("bg").

use crate::render::helpers::{js_num, js_slice, js_trim, tint, tpl};
use regex::Regex;
use std::sync::LazyLock;
use unicode_normalization::UnicodeNormalization;

// ---- photos ------------------------------------------------------------------------------------------------------------
pub const PHOTO_BASE: &str = "/lp-photos/";
const PEOPLE: &[&str] = &[
    "sarah-chen",
    "marcus-reed",
    "rachel-foster",
    "dan-brooks",
    "lena-ortiz",
    "jordan-kim",
    "mark-delaney",
    "rachel-kim",
    "emily-carter",
    "michael-grant",
    "david-morales",
    "jennifer-walsh",
    "lauren-price",
    "chris-taylor",
];
/// Scene photos: key → alt text.
pub const SCENES: &[(&str, &str)] = &[
    ("team-laptops", "A product team working together at laptops"),
    ("team-table", "Colleagues reviewing work around a table"),
    ("office-loft", "A bright open-plan office"),
    ("factory-floor", "A busy, well-lit manufacturing floor"),
    ("warehouse", "Warehouse aisles with a forklift"),
    ("lobby", "A corporate office lobby"),
    ("stage", "A speaker presenting on stage"),
    ("whiteboard", "Two colleagues planning at a whiteboard"),
    ("desk-work", "A professional working at a standing desk"),
    ("team-huddle", "Three colleagues looking at one laptop"),
];
static NOT_SLUG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-z\s-]").expect("re"));
static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("re"));
fn person_slug(name: &str) -> String {
    let n: String = name.to_lowercase().nfkd().collect();
    let a = NOT_SLUG.replace_all(&n, "");
    WS.replace_all(js_trim(&a), "-").into_owned()
}
static HTTPS_PIC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)^https://[^\s"'<>]+$"#).expect("re"));
static OUR_PHOTO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^/lp-photos/[a-z0-9-]+\.webp$").expect("re"));
/// A company's own uploaded picture ("Your pictures"), served by the app at this path (the app's `OWN_PIC`).
pub static OWN_PIC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^/api/lp/share/[a-zA-Z0-9_-]{1,64}/up-[a-z0-9]{8,40}\.(png|jpg|webp)$")
        .expect("re")
});
/// A picture field's value we may show: an https link, one of our own photos, or an upload.
pub fn pic(v: &str) -> String {
    let x = js_trim(v);
    if HTTPS_PIC.is_match(x) || OUR_PHOTO.is_match(x) || OWN_PIC.is_match(x) {
        x.to_string()
    } else {
        String::new()
    }
}
static WHO_SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[·|,]").expect("re"));
/// The portrait for a sample person ("Sarah Chen · VP Operations, Northwind"), else "".
pub fn portrait_of(who: &str) -> String {
    let s = person_slug(WHO_SPLIT.split(who).next().unwrap_or(""));
    if PEOPLE.contains(&s.as_str()) {
        format!("{PHOTO_BASE}p-{s}.webp")
    } else {
        String::new()
    }
}
fn att(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
}
/// `photoImg` options.
#[derive(Debug, Clone, Default)]
pub struct PhotoOpts<'a> {
    pub alt: Option<&'a str>,
    pub w: u32,
    pub h: u32,
    pub cls: &'a str,
    pub sizes: Option<&'a str>,
    pub first: bool,
}
static SCENE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^/lp-photos/s-([a-z0-9-]+)\.webp$").expect("re"));
static FACE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^/lp-photos/p-([a-z0-9-]+)\.webp$").expect("re"));
/// An <img> for a photo, sized and lazy by default; our own photos get a srcset. `first`: the hero's picture.
pub fn photo_img(src: &str, o: &PhotoOpts) -> String {
    let mut srcset = String::new();
    let scene = SCENE_RE.captures(src);
    let face = FACE_RE.captures(src);
    if let Some(s) = &scene {
        srcset = format!("{PHOTO_BASE}s-{}-640.webp 640w, {src} 1200w", &s[1]);
    }
    if let Some(f) = &face {
        srcset = format!("{src} 320w, {PHOTO_BASE}p-{}-600.webp 600w", &f[1]);
    }
    let alt = match o.alt {
        Some(a) => a.to_string(),
        None => scene.as_ref().map_or(String::new(), |s| {
            SCENES
                .iter()
                .find(|(k, _)| *k == &s[1])
                .map_or(String::new(), |(_, v)| v.to_string())
        }),
    };
    let sizes = o.sizes.map_or_else(|| format!("{}px", o.w), str::to_string);
    format!(
        r#"<img{} src="{}"{} alt="{}" width="{}" height="{}"{} decoding="async"{}>"#,
        if o.cls.is_empty() {
            String::new()
        } else {
            format!(r#" class="{}""#, o.cls)
        },
        att(src),
        if srcset.is_empty() {
            String::new()
        } else {
            format!(r#" srcset="{srcset}" sizes="{}""#, att(&sizes))
        },
        att(&alt),
        o.w,
        o.h,
        if o.first {
            r#" fetchpriority="high""#
        } else {
            r#" loading="lazy""#
        },
        if src.starts_with("https:") {
            r#" referrerpolicy="no-referrer""#
        } else {
            ""
        }
    )
}
static PHOTOS_REL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(["\s,])/(lp-photos|api/lp/share)/"#).expect("re"));
/// Published files on a customer's own address: our photos and their uploads load from the app's origin.
pub fn absolute_photos(html: &str, origin: &str) -> String {
    let o = origin.strip_suffix('/').unwrap_or(origin);
    PHOTOS_REL
        .replace_all(html, |c: &regex::Captures| {
            format!("{}{o}/{}/", &c[1], &c[2])
        })
        .into_owned()
}

// ---- icons -------------------------------------------------------------------------------------------------------------
static IC: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    [
        (r"deadline|remind|alert|notif|never miss|on time", r#"<path d="M12 22a2 2 0 002-2h-4a2 2 0 002 2zM18 16V11a6 6 0 10-12 0v5l-2 2h16z"/>"#),
        (r"spend|cost|sav|price|revenue|money|\$|budget|roi", r#"<path d="M12 2v20M17 6.5C17 4.6 14.8 3.5 12 3.5S7 4.7 7 6.8c0 4.7 10 2.6 10 7.4 0 2.1-2.2 3.3-5 3.3s-5.2-1.2-5.2-3.2"/>"#),
        (r"audit|secur|trust|complian|safe|soc 2|risk", r#"<path d="M12 2l8 3v6c0 5-3.4 9.3-8 11-4.6-1.7-8-6-8-11V5z"/><path d="M8.5 12l2.5 2.5 4.5-5"/>"#),
        (r"one place|everything|single|list|central|all in", r#"<path d="M12 2l10 5-10 5L2 7z"/><path d="M2 12l10 5 10-5M2 17l10 5 10-5"/>"#),
        (r"team|people|owner|collab|invite|share", r#"<circle cx="9" cy="8" r="3.5"/><path d="M2.5 20a6.5 6.5 0 0113 0M16 4.5a3.5 3.5 0 010 7M18 20a6.5 6.5 0 00-2.5-5.1"/>"#),
        (r"connect|integrat|sync|tools|import|stack", r#"<path d="M9 7V3M15 7V3M6 7h12v4a6 6 0 01-12 0zM12 17v4"/>"#),
        (r"report|insight|analy|dashboard|see |track|measure", r#"<path d="M3 3v18h18"/><path d="M7 15l4-4 3 3 5-6"/>"#),
        (r"fast|speed|minute|quick|instant|automat", r#"<path d="M13 2L4 14h7l-1 8 9-12h-7z"/>"#),
        (r"search|find|review", r#"<circle cx="11" cy="11" r="7"/><path d="M20 20l-3.5-3.5"/>"#),
        (r"calendar|schedul|book|week|date", r#"<rect x="3" y="5" width="18" height="16" rx="2"/><path d="M3 10h18M8 3v4M16 3v4"/>"#),
        (r"support|help|chat|question|talk", r#"<path d="M21 12a8 8 0 01-11.8 7L3 21l2-5.6A8 8 0 1121 12z"/>"#),
        (r"global|world|site|location|plant|map", r#"<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 010 18M12 3a14 14 0 000 18"/>"#),
    ]
    .into_iter()
    .map(|(r, p)| (Regex::new(&format!("(?i){r}")).expect("re"), p))
    .collect()
});
pub fn icon_for(title: &str, i: usize) -> String {
    let fb = [3, 6, 7, 2, 4, 5];
    let p = IC
        .iter()
        .find(|(re, _)| re.is_match(title))
        .map_or_else(|| IC[fb[i % fb.len()]].1, |(_, p)| p);
    format!(
        r#"<svg viewBox="0 0 24 24" width="22" height="22" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">{p}</svg>"#
    )
}

// ---- product pictures --------------------------------------------------------------------------------------------------
pub const MOCKS: [&str; 9] = [
    "dashboard",
    "analytics",
    "pipeline",
    "mobile",
    "report",
    "calendar",
    "map",
    "chat",
    "table",
];
pub fn mock_kind(v: &str) -> &'static str {
    let k = js_trim(v).to_lowercase();
    MOCKS.iter().find(|m| **m == k).copied().unwrap_or("")
}
/// Escaped words a picture is drawn from: the hero's shot title, numbers ([value, label]) and rows ([title, detail,
/// flag, tone]).
#[derive(Debug, Clone, Default)]
pub struct MockData {
    pub title: String,
    pub brand: String,
    pub host: String,
    pub kpis: Vec<Vec<String>>,
    pub rows: Vec<Vec<String>>,
    pub account: Option<String>,
}
static TONE_T: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(ok|warn|risk|info)$").expect("re"));
static TONE_RISK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)risk|missing|late|overdue").expect("re"));
static TONE_OK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)done|ok|signed|saved|paid|live|approved|sent").expect("re"));
fn tone(fl: &str, t: Option<&str>) -> String {
    match t {
        Some(t) if TONE_T.is_match(t) => t.to_string(),
        _ if TONE_RISK.is_match(fl) => "risk".into(),
        _ if TONE_OK.is_match(fl) => "ok".into(),
        _ => "warn".into(),
    }
}
const AV: [&str; 6] = [
    "#6366f1", "#0ea5e9", "#f59e0b", "#10b981", "#ec4899", "#8b5cf6",
];
fn bar(host: &str) -> String {
    format!(
        r#"<div class="mxbar"><span class="mxd"><i></i><i></i><i></i></span><span class="mxu">{host}</span></div>"#
    )
}
static TAGS_HTML: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").expect("re"));
fn first(s: &str) -> String {
    let a = TAGS_HTML.replace_all(s, "");
    let f = js_slice(js_trim(&a), 0, Some(1));
    if f.is_empty() {
        "•".into()
    } else {
        f.to_uppercase()
    }
}
/// `r[i]` ("undefined" when missing, as a template prints it) and `r[i] ?? ""`.
fn at(r: &[String], i: usize) -> &str {
    r.get(i).map_or("undefined", String::as_str)
}
fn at0(r: &[String], i: usize) -> &str {
    r.get(i).map_or("", String::as_str)
}
fn sv(a: &[&str]) -> Vec<String> {
    a.iter().map(|x| x.to_string()).collect()
}
fn rows_or(d: &MockData, n: usize) -> Vec<Vec<String>> {
    let mut base = if d.rows.is_empty() {
        vec![
            sv(&["Q4 planning review", "Due Dec 4", "Review", "warn"]),
            sv(&["Vendor onboarding", "Approved Monday", "Done", "ok"]),
            sv(&["Budget sign-off", "Waiting on 2 people", "Risk", "risk"]),
        ]
    } else {
        d.rows.clone()
    };
    base.extend([
        sv(&["Team offsite plan", "Owner set · Dec 18", "On track", "ok"]),
        sv(&["Security review", "Due Jan 9", "Review", "warn"]),
        sv(&["Launch checklist", "Shared with the team", "Sent", "ok"]),
    ]);
    base.truncate(n);
    base
}
fn kpis_or(d: &MockData) -> Vec<Vec<String>> {
    if d.kpis.is_empty() {
        vec![
            sv(&["$1.2M", "Saved this year"]),
            sv(&["37", "Due this month"]),
            sv(&["98%", "On time"]),
        ]
    } else {
        d.kpis.clone()
    }
}
fn kv(k: &[Vec<String>], i: usize, j: usize, d: &str) -> String {
    k.get(i)
        .and_then(|r| r.get(j))
        .map_or(d.to_string(), String::clone)
}
fn tone_of(r: &[String]) -> String {
    tone(at0(r, 2), r.get(3).map(String::as_str))
}

fn analytics(d: &MockData) -> String {
    let k = kpis_or(d);
    let bars = [34., 42., 38., 51., 47., 58., 55., 66., 61., 72., 69., 84.];
    let line = bars
        .iter()
        .enumerate()
        .map(|(i, b)| {
            format!(
                "{},{}",
                js_num(i as f64 * 36. + 14.),
                js_num(100. - b * 0.9)
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    let lines: String = [25, 55, 85]
        .iter()
        .map(|y| format!(r#"<line x1="0" x2="420" y1="{y}" y2="{y}"/>"#))
        .collect();
    let rects: String = bars
        .iter()
        .enumerate()
        .map(|(i, b)| {
            format!(
                r#"<rect x="{}" y="{}" width="20" height="{}" rx="4"{}/>"#,
                i * 36 + 4,
                js_num(108. - b),
                js_num(*b),
                if i == 11 { r#" class="on""# } else { "" }
            )
        })
        .collect();
    let months: String = ["Jan", "Mar", "May", "Jul", "Sep", "Nov"]
        .iter()
        .map(|m| format!("<span>{m}</span>"))
        .collect();
    let ants: String = k
        .iter()
        .skip(1)
        .take(2)
        .enumerate()
        .map(|(i, r)| format!(r#"<div class="ant"><span>{}</span><b>{}</b><svg viewBox="0 0 80 22"><polyline points="{}"/></svg></div>"#, at(r, 1), at(r, 0), if i > 0 { "0,16 13,14 26,15 40,9 53,11 66,6 80,4" } else { "0,18 13,12 26,14 40,8 53,10 66,5 80,6" }))
        .collect();
    tpl(
        X_86,
        &[
            ("0", &bar(&d.host)),
            ("d.title", &d.title),
            ("1", &kv(&k, 0, 0, "undefined")),
            ("2", &kv(&k, 0, 1, "undefined")),
            ("3", &lines),
            ("4", &rects),
            ("line", &line),
            ("5", &months),
            ("6", &kv(&k, 1, 0, "37")),
            ("7", &ants),
        ],
    )
}
fn pipeline(d: &MockData) -> String {
    let rs = rows_or(d, 6);
    let cols: [(&str, Vec<&Vec<String>>); 3] = [
        (
            "To review",
            rs.iter().filter(|r| tone_of(r) == "warn").collect(),
        ),
        (
            "At risk",
            rs.iter().filter(|r| tone_of(r) == "risk").collect(),
        ),
        ("Done", rs.iter().filter(|r| tone_of(r) == "ok").collect()),
    ];
    let amt = [
        "$84,000", "$126,500", "$42,000", "$18,900", "$61,250", "$9,800",
    ];
    let mut n = 0usize;
    let avs: String = AV
        .iter()
        .take(4)
        .enumerate()
        .map(|(i, c)| format!(r#"<i style="background:{c}">{}</i>"#, &"JMSA"[i..i + 1]))
        .collect();
    let mut plc = String::new();
    for (ci, (h, cards)) in cols.iter().enumerate() {
        let list: Vec<&Vec<String>> = if cards.is_empty() {
            vec![&rs[ci]]
        } else {
            cards.clone()
        };
        let mut cs = String::new();
        for r in list.into_iter().take(3) {
            let a = amt[n % amt.len()];
            n += 1;
            cs.push_str(&format!(
                r#"<div class="plcard"><b>{}</b><span>{}</span><div class="plf"><strong>{a}</strong><span class="flag f-{}">{}</span><i style="background:{}">{}</i></div></div>"#,
                at(r, 0),
                at0(r, 1),
                tone_of(r),
                at0(r, 2),
                AV[n % AV.len()],
                first(at0(r, 0))
            ));
        }
        plc.push_str(&format!(r#"<div class="plk"><div class="plkh"><i class="t{ci}"></i>{h}<em>{}</em></div>{cs}</div>"#, if cards.is_empty() { 1 } else { cards.len() }));
    }
    format!(
        "{}<div class=\"mxb pl\"><div class=\"plh\"><b>{}</b><span class=\"mxchips\"><i class=\"on\">All owners</i><i>This quarter</i></span><span class=\"avs2\">{avs}</span></div>\n<div class=\"plc\">{plc}</div></div>",
        bar(&d.host),
        d.title
    )
}
fn mobile(d: &MockData) -> String {
    let k = kpis_or(d);
    let rs = rows_or(d, 4);
    let q: String = k
        .iter()
        .skip(1)
        .take(2)
        .map(|r| format!("<div><b>{}</b><span>{}</span></div>", at(r, 0), at(r, 1)))
        .collect();
    let rows: String = rs
        .iter()
        .enumerate()
        .map(|(i, r)| format!(r#"<div class="mbr"><i style="background:{}">{}</i><span><b>{}</b><em>{}</em></span><span class="flag f-{}">{}</span></div>"#, AV[i], first(at0(r, 0)), at(r, 0), at0(r, 1), tone_of(r), at0(r, 2)))
        .collect();
    let tabs: String = ["Home", "Tasks", "Reports", "Me"]
        .iter()
        .enumerate()
        .map(|(i, t)| {
            format!(
                "<span{}><i></i>{t}</span>",
                if i == 0 { r#" class="on""# } else { "" }
            )
        })
        .collect();
    let f = first(&d.brand);
    tpl(
        X_102,
        &[
            ("0", &f),
            ("1", at(&rs[0], 0)),
            ("2", at0(&rs[0], 1)),
            ("d.title", &d.title),
            ("3", &f),
            ("4", &kv(&k, 0, 1, "undefined")),
            ("5", &kv(&k, 0, 0, "undefined")),
            ("6", &q),
            ("7", &rows),
            ("8", &tabs),
            ("9", &kv(&k, 2, 0, "98%")),
            ("10", &kv(&k, 2, 1, "On time")),
        ],
    )
}
fn report(d: &MockData) -> String {
    let k = kpis_or(d);
    let rs = rows_or(d, 3);
    let w = [92, 74, 58, 41];
    let kp: String = k
        .iter()
        .map(|r| format!("<div><b>{}</b><span>{}</span></div>", at(r, 0), at(r, 1)))
        .collect();
    let bars: String = rs.iter().enumerate().map(|(i, r)| format!(r#"<div class="rpbar"><span>{}</span><span class="rpt"><i style="width:{}%"></i></span><em>{}%</em></div>"#, at(r, 0), w[i], w[i])).collect();
    let forwho = d
        .account
        .as_ref()
        .filter(|a| !a.is_empty())
        .map_or("for your team".to_string(), |a| format!("for {a}"));
    tpl(
        X_113,
        &[
            ("0", &first(&d.brand)),
            ("d.title", &d.title),
            ("1", &forwho),
            ("2", &kp),
            ("3", &bars),
            ("4", at(&rs[0], 0)),
            ("5", at0(&rs[0], 1)),
        ],
    )
}
fn calendar(d: &MockData) -> String {
    let rs = rows_or(d, 6);
    let days = ["Mon 1", "Tue 2", "Wed 3", "Thu 4", "Fri 5"];
    let ev: [(f64, f64, f64); 6] = [
        (0., 1., 2.),
        (1., 3., 1.5),
        (2., 0.5, 1.),
        (3., 2., 2.),
        (4., 1., 1.),
        (2., 3.5, 1.5),
    ];
    let heads: String = ["M", "T", "W", "T", "F", "S", "S"]
        .iter()
        .map(|x| format!("<em>{x}</em>"))
        .collect();
    let cells: String = (0..35)
        .map(|i| {
            let day = if i < 31 { Some(i + 1) } else { None };
            let cls = match day {
                Some(4) => r#" class="on""#,
                Some(1 | 2 | 3 | 5) => r#" class="has""#,
                _ => "",
            };
            format!(
                "<span{cls}>{}</span>",
                day.map_or(String::new(), |d| d.to_string())
            )
        })
        .collect();
    let times: String = ["9 am", "10", "11", "12 pm", "1", "2"]
        .iter()
        .map(|t| format!("<span>{t}</span>"))
        .collect();
    let starts = ["9:30", "10:00", "11:30", "1:00", "2:15", "12:30"];
    let cols: String = days
        .iter()
        .enumerate()
        .map(|(di, dy)| {
            let evs: String = ev
                .iter()
                .enumerate()
                .map(|(ei, (x, y, h))| {
                    if *x as usize == di {
                        format!(r#"<div class="clev c{}" style="top:{}%;height:{}%"><b>{}</b><span>{}</span></div>"#, ei % 3, js_num((y / 6.) * 100.), js_num((h / 6.) * 100.), at(&rs[ei], 0), starts[ei])
                    } else {
                        String::new()
                    }
                })
                .collect();
            format!(r#"<div class="clday"><p{}>{dy}</p><div class="clcol">{evs}</div></div>"#, if di == 3 { r#" class="on""# } else { "" })
        })
        .collect();
    tpl(
        X_122,
        &[
            ("0", &bar(&d.host)),
            ("1", &heads),
            ("2", &cells),
            ("d.title", &d.title),
            ("3", &times),
            ("4", &cols),
        ],
    )
}
fn map(d: &MockData) -> String {
    let rs = rows_or(d, 4);
    let pins = [(118, 92), (236, 64), (318, 132), (176, 168)];
    let h: String = [50, 95, 140, 185]
        .iter()
        .map(|y| format!(r#"<path d="M20 {y}h380"/>"#))
        .collect();
    let v: String = [70, 150, 230, 310]
        .iter()
        .map(|x| format!(r#"<path d="M{x} 20v190"/>"#))
        .collect();
    let p: String = pins.iter().enumerate().map(|(i, (x, y))| format!(r#"<g class="mppin{}"><circle cx="{x}" cy="{y}" r="14"/><circle cx="{x}" cy="{y}" r="6"/></g>"#, if i == 1 { " on" } else { "" })).collect();
    let k = kpis_or(d);
    let list: String = rs
        .iter()
        .enumerate()
        .map(|(i, r)| format!(r#"<div class="mpsr"><i style="background:{}">{}</i><span><b>{}</b><em>{}</em></span><span class="flag f-{}">{}</span></div>"#, AV[i], i + 1, at(r, 0), at0(r, 1), tone_of(r), at0(r, 2)))
        .collect();
    tpl(
        X_128,
        &[
            ("0", &bar(&d.host)),
            ("1", &h),
            ("2", &v),
            ("3", &p),
            ("4", &kv(&k, 2, 0, "98%")),
            ("5", &kv(&k, 2, 1, "On time")),
            ("d.title", &d.title),
            ("6", &list),
        ],
    )
}
fn chat(d: &MockData) -> String {
    let rs = rows_or(d, 3);
    let th: String = [
        "This week",
        "Needs a look",
        "Shared with me",
        "Weekly report",
    ]
    .iter()
    .enumerate()
    .map(|(i, t)| {
        format!(
            "<span{}>{t}</span>",
            if i == 0 { r#" class="on""# } else { "" }
        )
    })
    .collect();
    let low = d.title.to_lowercase();
    let tb: String = rs
        .iter()
        .map(|r| {
            format!(
                r#"<div><b>{}</b><em>{}</em><span class="flag f-{}">{}</span></div>"#,
                at(r, 0),
                at0(r, 1),
                tone_of(r),
                at0(r, 2)
            )
        })
        .collect();
    tpl(
        X_134,
        &[
            ("0", &bar(&d.host)),
            ("1", &th),
            (
                "2",
                if low.contains("pipeline") {
                    "deals"
                } else {
                    "items"
                },
            ),
            ("3", &first(&d.brand)),
            ("4", &tb),
            ("5", &low),
        ],
    )
}
fn table(d: &MockData) -> String {
    let rs = rows_or(d, 5);
    let val = ["$84,000", "$126,500", "$42,000", "$18,900", "$61,250"];
    let pr = [72, 100, 35, 88, 54];
    let own = ["Alex P.", "Priya N.", "Lena O.", "Jordan K.", "Dan B."];
    let rows: String = rs
        .iter()
        .enumerate()
        .map(|(i, r)| {
            format!(
                r#"<div class="tbr"><span><b>{}</b></span><span class="tbo"><i style="background:{}">{}</i>{}</span><span>{}</span><span><span class="flag f-{}">{}</span></span><span class="tbp"><i style="width:{}%"></i></span></div>"#,
                at(r, 0),
                AV[i],
                &own[i][..1],
                own[i],
                val[i],
                tone_of(r),
                at0(r, 2),
                pr[i]
            )
        })
        .collect();
    tpl(
        X_141,
        &[("0", &bar(&d.host)), ("d.title", &d.title), ("1", &rows)],
    )
}
/// A product picture of this kind (not "dashboard", which the renderer draws itself).
pub fn mock_html(k: &str, d: &MockData, dark: bool) -> String {
    let inner = match k {
        "pipeline" => pipeline(d),
        "mobile" => mobile(d),
        "report" => report(d),
        "calendar" => calendar(d),
        "map" => map(d),
        "chat" => chat(d),
        "table" => table(d),
        _ => analytics(d),
    };
    let framed = k != "mobile" && k != "report";
    format!(
        r#"<div class="mx mk-{k}{}{}" aria-hidden="true">{inner}</div>"#,
        if framed { " mxf" } else { "" },
        if dark { " dk" } else { "" }
    )
}
/// CSS for the product pictures a page uses (`None` = every one, for the editor).
pub fn mock_css(kinds: Option<&[String]>, head: &str) -> String {
    let mut want: Vec<String> = vec![];
    match kinds {
        None => want.extend(MOCKS.iter().map(|x| x.to_string())),
        Some(ks) => {
            for k in ks {
                if !want.contains(k) {
                    want.push(k.clone());
                }
            }
        }
    }
    if !want.iter().any(|k| k != "dashboard") {
        return String::new();
    }
    let h = format!("'{head}',Inter,sans-serif");
    let c = |k: &str| -> String {
        match k {
            "analytics" => tpl(X_163, &[("H", &h)]),
            "pipeline" => X_168.to_string(),
            "mobile" => tpl(X_171, &[("H", &h)]),
            "report" => tpl(X_179, &[("H", &h)]),
            "calendar" => X_184.to_string(),
            "map" => tpl(X_188, &[("H", &h)]),
            "chat" => X_191.to_string(),
            "table" => X_195.to_string(),
            _ => String::new(),
        }
    };
    let body = want.iter().map(|k| c(k)).collect::<Vec<_>>().join("\n");
    format!(
        "{X_156}\n{body}\n@container lp (min-width:721px) and (max-width:1000px){{.lp .mbn{{left:0}}.lp .mbn2{{right:0}}}}\n@container lp (max-width:720px){{{X_199}}}"
    )
}

// ---- page looks and section backgrounds --------------------------------------------------------------------------------
pub const LOOKS: [&str; 6] = ["classic", "warm", "slate", "soft", "paper", "dark"];
pub fn look_of(v: &str) -> &'static str {
    let k = js_trim(v).to_lowercase();
    LOOKS
        .iter()
        .find(|l| **l == k && k != "classic")
        .copied()
        .unwrap_or("")
}
pub const BGS: [&str; 4] = ["white", "soft", "tint", "dark"];
pub fn bg_of(v: &str) -> &'static str {
    let k = js_trim(v).to_lowercase();
    BGS.iter()
        .find(|l| **l == k && k != "white")
        .copied()
        .unwrap_or("")
}
/// The serif a look pairs with the brand's own fonts (loaded with them), or "".
pub fn serif_of(look: &str) -> &'static str {
    match look {
        "warm" | "dark" => "Instrument Serif",
        "paper" => "Fraunces",
        _ => "",
    }
}
/// CSS for the looks and backgrounds a page uses ("look:warm", "bg:dark"…, or `None` = all). `acd` = the accent
/// readable on dark.
pub fn look_css(keys: Option<&[String]>, accent: &str, _head: &str, acd: &str) -> String {
    let has = |k: &str| keys.is_none_or(|ks| ks.iter().any(|x| x == k));
    let t = |k: f64, to: Option<&str>| tint(accent, k, to);
    let is = "'Instrument Serif',Georgia,serif";
    let fr = "'Fraunces',Georgia,serif";
    let mut out: Vec<String> = vec![];
    let dark_rules = |p: &str, bg: &str| {
        tpl(
            X_220,
            &[
                ("P", p),
                ("bg", bg),
                ("acd", acd),
                ("0", &t(0.4, Some("#0a0a0f"))),
            ],
        )
    };
    if has("look:dark") || has("bg:dark") {
        if has("look:dark") {
            out.push(dark_rules(".lp.k-dark", "#0a0a0f"));
            out.push(tpl(
                X_235,
                &[
                    ("0", &t(0.45, Some("#0a0a0f"))),
                    ("1", &t(0.3, Some("#0a0a0f"))),
                    ("IS", is),
                ],
            ));
        }
        if has("bg:dark") {
            out.push(dark_rules(".lp .bg-dark", "#0e0f17"));
        }
    }
    if has("bg:soft") {
        out.push(".lp .bg-soft{background:#f6f7f9}.lp.k-warm .bg-soft{background:#f5eee3}.lp.k-dark .bg-soft{background:#111219}".into());
    }
    if has("bg:tint") {
        out.push(format!(".lp .bg-tint{{background:{}}}.lp .bg-tint .card,.lp .bg-tint .bt,.lp .bg-tint .qc,.lp .bg-tint .ib,.lp .bg-tint .vc{{border-color:transparent;box-shadow:0 1px 2px rgb(20 20 40/.05)}}", t(0.07, None)));
    }
    if has("look:warm") {
        out.push(tpl(X_243, &[("0", &t(0.14, None)), ("IS", is)]));
    }
    if has("look:slate") {
        out.push(X_247.to_string());
    }
    if has("look:soft") {
        out.push(tpl(
            X_251,
            &[
                ("0", &t(0.05, None)),
                ("1", &t(0.16, None)),
                ("2", &t(0.035, None)),
                ("3", &t(0.1, None)),
                ("4", &t(0.22, Some("#0b0b1a"))),
            ],
        ));
    }
    if has("look:paper") {
        out.push(tpl(X_254, &[("FR", fr)]));
    }
    if !out.is_empty() {
        out.push(X_259.to_string());
    }
    let tail = if out.is_empty() {
        ""
    } else {
        "\n@container lp (max-width:720px){.lp.k-paper .hd h2{font-size:28px}}"
    };
    format!("{}{tail}", out.join("\n"))
}

pub(crate) const X_86: &str = r#"⟦0⟧<div class="mxb an"><div class="anm"><div class="anh"><span>⟦d.title⟧</span><span class="mxchips"><i class="on">12 mo</i><i>90 d</i><i>30 d</i></span></div>
<div class="anv"><b>⟦1⟧</b><em>▲ 18.4%</em><span>⟦2⟧</span></div>
<svg class="anc" viewBox="0 0 420 110" preserveAspectRatio="none">⟦3⟧⟦4⟧<polyline points="⟦line⟧"/></svg>
<div class="anx">⟦5⟧</div></div>
<div class="ans"><div class="andn"><span style="background:conic-gradient(var(--ac) 0 46%,#7dd3fc 46% 74%,#fbbf24 74% 100%)"><b>⟦6⟧</b></span><p><i style="background:var(--ac)"></i>Direct<em>46%</em></p><p><i style="background:#7dd3fc"></i>Partners<em>28%</em></p><p><i style="background:#fbbf24"></i>Events<em>26%</em></p></div>
⟦7⟧</div></div>"#;

pub(crate) const X_102: &str = r#"<div class="mbw"><div class="mbn"><span class="mbi">⟦0⟧</span><span><b>New update</b>⟦1⟧ · ⟦2⟧</span></div>
<div class="mbp"><div class="mbs"><div class="mbst"><span>9:41</span><span class="mbsi"><i></i><i></i><i></i></span></div>
<div class="mbhd"><span><em>Good morning</em><b>⟦d.title⟧</b></span><span class="mbi">⟦3⟧</span></div>
<div class="mbk"><span>⟦4⟧</span><b>⟦5⟧</b><svg viewBox="0 0 200 40" preserveAspectRatio="none"><polyline points="0,32 25,28 50,30 75,20 100,24 125,14 150,16 175,8 200,6"/></svg></div>
<div class="mbq">⟦6⟧</div>
<div class="mbl"><p class="mblh">Today</p>⟦7⟧</div>
<div class="mbtab">⟦8⟧</div></div></div>
<div class="mbn mbn2"><b>⟦9⟧</b><span>⟦10⟧</span></div></div>"#;

pub(crate) const X_113: &str = r#"<div class="rpw"><div class="rpb rpb2"></div><div class="rpb"></div><div class="rpp"><div class="rph"><span class="mbi">⟦0⟧</span><span><b>⟦d.title⟧</b><em>Prepared ⟦1⟧ · Dec 2026</em></span><span class="rpg">Confidential</span></div>
<div class="rpsec"><p class="rpl">Summary</p><i style="width:96%"></i><i style="width:88%"></i><i style="width:70%"></i></div>
<div class="rpkp">⟦2⟧</div>
<div class="rpsec"><p class="rpl">Where the time goes</p>⟦3⟧</div>
<div class="rpcall"><b>Key finding</b><span>⟦4⟧: ⟦5⟧</span></div><div class="rpsec"><i style="width:92%"></i><i style="width:60%"></i></div></div></div>"#;

pub(crate) const X_122: &str = r#"⟦0⟧<div class="mxb cl"><div class="clm"><div class="clmh"><b>December</b><span>2026</span></div><div class="clg">⟦1⟧⟦2⟧</div>
<div class="cllg"><p><i style="background:var(--ac)"></i>Meetings</p><p><i style="background:#f59e0b"></i>Deadlines</p><p><i style="background:#10b981"></i>Done</p></div></div>
<div class="clw"><div class="clwh"><b>⟦d.title⟧</b><span class="mxchips"><i>Day</i><i class="on">Week</i><i>Month</i></span></div><div class="clgrid"><div class="cltm">⟦3⟧</div>⟦4⟧</div></div></div>"#;

pub(crate) const X_128: &str = r#"⟦0⟧<div class="mxb mp"><div class="mpm"><svg viewBox="0 0 420 230" preserveAspectRatio="xMidYMid slice"><rect width="420" height="230" class="mpsea"/><path class="mpl" d="M30 60l60-30 70 10 40-20 80 18 70-8 50 40-10 60-40 30 10 40-60 20-90-10-50 20-70-20-40-40 10-50z"/><g class="mpr">⟦1⟧⟦2⟧</g><path class="mprt" d="M118 92C160 70 200 60 236 64S300 100 318 132M118 92C130 130 150 160 176 168"/>⟦3⟧</svg>
<div class="mpchip"><b>⟦4⟧</b><span>⟦5⟧</span></div></div>
<div class="mps"><b>⟦d.title⟧</b>⟦6⟧</div></div>"#;

pub(crate) const X_134: &str = r#"⟦0⟧<div class="mxb ch"><div class="chs"><p class="chsh">Threads</p>⟦1⟧</div>
<div class="chm"><div class="chq">Which ⟦2⟧ need a look this week?</div>
<div class="cha"><span class="mbi">⟦3⟧</span><div><p>Three need you before Friday. One is at risk.</p><div class="chtb">⟦4⟧</div><div class="chsg"><i>Assign owners</i><i>Send a nudge</i><i>Export</i></div></div></div>
<div class="chin"><span>Ask anything about your ⟦5⟧…</span><i>↑</i></div></div></div>"#;

pub(crate) const X_141: &str = r#"⟦0⟧<div class="mxb tb"><div class="tbh"><b>⟦d.title⟧</b><span class="tbsr">Search…</span><span class="mxchips"><i class="on">Owner</i><i>Status</i><i>Due date</i></span><span class="tbbt">+ New</span></div>
<div class="tbt"><div class="tbr tbhd"><span>Name</span><span>Owner</span><span>Value</span><span>Status</span><span>Progress</span></div>⟦1⟧</div></div>"#;

pub(crate) const X_156: &str = r#".lp .mx{--mb:#fff;--mf:#12121a;--ms:#6e6e82;--ml:#ececf2;--mt:#f6f6fa;color:var(--mf);font-size:12px;text-align:left;line-height:1.35}.lp .mx.dk{--mb:#13141f;--mf:#ececf3;--ms:#9a9bb2;--ml:#272838;--mt:#1a1b28}
.lp .mxf{background:var(--mb);border-radius:16px;overflow:hidden;box-shadow:0 50px 100px -20px rgb(20 20 50/.28),0 0 0 1px rgb(0 0 0/.06)}.lp .mx.dk.mxf{box-shadow:0 0 0 1px rgb(255 255 255/.1),0 50px 100px -10px rgb(0 0 0/.6)}
.lp .mxbar{display:flex;align-items:center;gap:12px;padding:10px 14px;background:var(--mt);border-bottom:1px solid var(--ml)}.lp .mxd i{width:9px;height:9px;border-radius:50%;display:inline-block;margin-right:5px;background:#ff6159}.lp .mxd i:nth-child(2){background:#ffbd2e}.lp .mxd i:nth-child(3){background:#28c941}
.lp .mxu{flex:1;max-width:260px;margin:0 auto;background:var(--mb);border-radius:7px;padding:3px 10px;color:var(--ms);font-size:11px;text-align:center;box-shadow:inset 0 0 0 1px var(--ml)}
.lp .mxb{padding:16px;min-width:0}.lp .mx b{font-weight:700}.lp .mx em{font-style:normal}.lp .mxchips{display:flex;gap:4px}.lp .mxchips i{font-style:normal;font-size:10px;padding:3px 8px;border-radius:999px;background:var(--mt);color:var(--ms);white-space:nowrap}.lp .mxchips i.on{background:var(--acs);color:var(--act)}.lp .mx.dk .mxchips i.on{background:rgb(255 255 255/.1);color:#fff}
.lp .mx .flag{font-size:10px;padding:2px 7px}.lp .mbi{width:26px;height:26px;border-radius:8px;background:var(--ac);color:var(--on);display:inline-grid;place-items:center;font-weight:800;font-size:12px;flex:none}"#;

pub(crate) const X_163: &str = r#".lp .an{display:grid;grid-template-columns:minmax(0,1.7fr) minmax(0,1fr);gap:14px}.lp .anm,.lp .ans>div{border:1px solid var(--ml);border-radius:12px;padding:12px}.lp .anh{display:flex;justify-content:space-between;align-items:center;color:var(--ms);font-weight:600}
.lp .anv{display:flex;align-items:baseline;gap:8px;margin:8px 0 4px;flex-wrap:wrap}.lp .anv b{font-family:⟦H⟧;font-size:28px;letter-spacing:-.03em}.lp .anv em{color:#13795b;background:#e7f5ee;border-radius:999px;padding:1px 7px;font-size:11px;font-weight:700}.lp .anv span{color:var(--ms);font-size:11px;width:100%}
.lp .anc{width:100%;height:118px;display:block}.lp .anc line{stroke:var(--ml)}.lp .anc rect{fill:var(--ac);opacity:.22}.lp .anc rect.on{opacity:1}.lp .anc polyline{fill:none;stroke:var(--ac);stroke-width:2.5;vector-effect:non-scaling-stroke}.lp .anx{display:flex;justify-content:space-between;color:var(--ms);font-size:10px;padding-top:4px}
.lp .ans{display:grid;gap:10px;align-content:start}.lp .andn{display:grid;grid-template-columns:76px 1fr;gap:4px 10px;align-items:center}.lp .andn>span{grid-row:span 3;width:76px;height:76px;border-radius:50%;display:grid;place-items:center;position:relative}.lp .andn>span:after{content:"";position:absolute;inset:13px;border-radius:50%;background:var(--mb)}.lp .andn>span b{position:relative;z-index:1;font-size:15px}
.lp .andn p{margin:0;display:flex;align-items:center;gap:6px;color:var(--ms);font-size:11px}.lp .andn p i{width:8px;height:8px;border-radius:2px}.lp .andn p em{margin-left:auto;color:var(--mf);font-weight:700}.lp .ant{display:grid;grid-template-columns:1fr 80px;align-items:end}.lp .ant span{color:var(--ms);font-size:11px;grid-column:1/-1}.lp .ant b{font-family:⟦H⟧;font-size:19px}.lp .ant svg{width:80px;height:22px}.lp .ant polyline{fill:none;stroke:var(--ac);stroke-width:2}"#;

pub(crate) const X_168: &str = r#".lp .plh{display:flex;align-items:center;gap:10px;margin-bottom:12px}.lp .plh b{font-size:15px;margin-right:auto}.lp .avs2{display:flex}.lp .avs2 i,.lp .plf i,.lp .mpsr>i,.lp .tbo i{width:22px;height:22px;border-radius:50%;color:#fff;font-style:normal;font-size:10px;font-weight:700;display:grid;place-items:center;flex:none}.lp .avs2 i{margin-left:-6px;box-shadow:0 0 0 2px var(--mb)}
.lp .plc{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:10px}.lp .plk{background:var(--mt);border-radius:12px;padding:8px;display:grid;gap:8px;align-content:start}.lp .plkh{display:flex;align-items:center;gap:6px;font-weight:700;font-size:11px;color:var(--ms);padding:2px 4px}.lp .plkh i{width:8px;height:8px;border-radius:50%;background:#f59e0b}.lp .plkh i.t1{background:#ef4444}.lp .plkh i.t2{background:#10b981}.lp .plkh em{margin-left:auto;background:var(--mb);border-radius:999px;padding:0 7px}
.lp .plcard{background:var(--mb);border-radius:10px;padding:10px;display:grid;gap:4px;box-shadow:0 1px 2px rgb(0 0 0/.06),0 0 0 1px var(--ml)}.lp .plcard>b{font-size:12px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .plcard>span{color:var(--ms);font-size:11px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .plf{display:flex;align-items:center;gap:6px;margin-top:4px}.lp .plf strong{font-size:12px;margin-right:auto}"#;

pub(crate) const X_171: &str = r#".lp .mbw{position:relative;display:flex;justify-content:center;padding:10px 0 20px}.lp .mbp{width:270px;border-radius:44px;background:#0b0b10;padding:10px;box-shadow:0 50px 90px -20px rgb(20 20 50/.45),0 0 0 1px rgb(0 0 0/.2)}.lp .mbs{background:var(--mt);border-radius:35px;overflow:hidden;padding:12px 14px 0;display:grid;gap:10px}
.lp .mbst{display:flex;justify-content:space-between;font-size:11px;font-weight:700;padding:0 6px}.lp .mbsi{display:flex;gap:3px;align-items:flex-end}.lp .mbsi i{width:3px;background:var(--mf);border-radius:1px}.lp .mbsi i:nth-child(1){height:5px}.lp .mbsi i:nth-child(2){height:7px}.lp .mbsi i:nth-child(3){height:9px}
.lp .mbhd{display:flex;justify-content:space-between;align-items:center}.lp .mbhd span{display:grid}.lp .mbhd em{color:var(--ms);font-size:11px}.lp .mbhd b{font-size:16px;font-family:⟦H⟧;letter-spacing:-.02em}
.lp .mbk{border-radius:18px;padding:14px;background:linear-gradient(140deg,var(--ac),var(--ac2));color:var(--on);display:grid;gap:2px}.lp .mbk span{font-size:11px;opacity:.85}.lp .mbk b{font-family:⟦H⟧;font-size:28px;letter-spacing:-.03em}.lp .mbk svg{width:100%;height:34px}.lp .mbk polyline{fill:none;stroke:currentColor;stroke-width:2.2;opacity:.9}
.lp .mbq{display:grid;grid-template-columns:1fr 1fr;gap:8px}.lp .mbq div{background:var(--mb);border-radius:14px;padding:10px;display:grid}.lp .mbq b{font-size:17px;font-family:⟦H⟧}.lp .mbq span{font-size:10px;color:var(--ms)}
.lp .mbl{background:var(--mb);border-radius:16px;padding:8px 10px;display:grid;gap:2px}.lp .mblh{margin:2px 0 4px;font-weight:700;font-size:11px;color:var(--ms)}.lp .mbr{display:grid;grid-template-columns:24px minmax(0,1fr) auto;gap:8px;align-items:center;padding:6px 0;border-top:1px solid var(--ml)}.lp .mbr:nth-child(2){border-top:0}.lp .mbr>i{width:24px;height:24px;border-radius:8px;color:#fff;font-style:normal;font-weight:700;font-size:10px;display:grid;place-items:center}.lp .mbr>span:not(.flag){display:grid;min-width:0}.lp .mbr b{font-size:11px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .mbr em{font-size:10px;color:var(--ms);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.lp .mbtab{display:flex;justify-content:space-around;background:var(--mb);margin:0 -14px;padding:8px 0 14px;border-top:1px solid var(--ml)}.lp .mbtab span{display:grid;justify-items:center;gap:3px;font-size:9px;color:var(--ms)}.lp .mbtab i{width:16px;height:16px;border-radius:5px;background:var(--ml)}.lp .mbtab .on{color:var(--act)}.lp .mx.dk .mbtab .on{color:#fff}.lp .mbtab .on i{background:var(--ac)}
.lp .mbn{position:absolute;left:calc(50% - 330px);top:22%;width:250px;background:#fff;color:#12121a;border-radius:16px;padding:12px;display:flex;gap:10px;align-items:center;box-shadow:0 24px 50px rgb(20 20 50/.2),0 0 0 1px rgb(0 0 0/.04);font-size:12px}.lp .mbn>span:last-child{display:grid;color:#55556a}.lp .mbn>span b{color:#12121a}.lp .mbn2{left:auto;right:calc(50% - 300px);top:auto;bottom:18%;width:auto;display:grid;gap:0}.lp .mbn2 b{font-family:⟦H⟧;font-size:24px;color:var(--act)}"#;

pub(crate) const X_179: &str = r#".lp .rpw{position:relative;padding:18px 26px 26px}.lp .rpb{position:absolute;inset:26px 40px 10px 40px;background:#fff;border-radius:6px;box-shadow:0 10px 30px rgb(20 20 50/.12);transform:rotate(3deg)}.lp .rpb2{transform:rotate(-4deg);inset:30px 30px 14px 50px;background:#f4f4f8}
.lp .rpp{position:relative;background:#fff;color:#12121a;border-radius:6px;padding:26px 28px;display:grid;gap:16px;box-shadow:0 40px 80px -20px rgb(20 20 50/.35),0 0 0 1px rgb(0 0 0/.05)}.lp .rph{display:flex;gap:10px;align-items:center;border-bottom:2px solid #12121a;padding-bottom:12px}.lp .rph>span:nth-child(2){display:grid}.lp .rph b{font-family:⟦H⟧;font-size:17px;letter-spacing:-.02em}.lp .rph em{color:#6e6e82;font-size:11px}.lp .rpg{margin-left:auto;font-size:9px;font-weight:800;letter-spacing:.1em;text-transform:uppercase;color:var(--act);border:1px solid currentColor;border-radius:4px;padding:2px 6px}
.lp .rpsec{display:grid;gap:7px}.lp .rpsec>i{height:7px;border-radius:4px;background:#e9e9f0;display:block}.lp .rpl{margin:0;font-size:10px;font-weight:800;letter-spacing:.08em;text-transform:uppercase;color:#6e6e82}.lp .rpkp{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:10px}.lp .rpkp div{border-left:3px solid var(--ac);padding:2px 0 2px 10px;display:grid}.lp .rpkp b{font-family:⟦H⟧;font-size:22px;letter-spacing:-.02em}.lp .rpkp span{font-size:10px;color:#6e6e82}
.lp .rpbar{display:grid;grid-template-columns:minmax(0,130px) 1fr 34px;gap:10px;align-items:center;font-size:11px}.lp .rpbar>span:first-child{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .rpt{height:10px;background:#f1f1f6;border-radius:5px;overflow:hidden}.lp .rpt i{display:block;height:100%;background:var(--ac);border-radius:5px}.lp .rpbar em{color:#6e6e82;text-align:right}
.lp .rpcall{background:var(--acs);border-radius:8px;padding:10px 12px;display:grid;gap:2px;font-size:12px}.lp .rpcall b{color:var(--act);font-size:10px;letter-spacing:.08em;text-transform:uppercase}"#;

pub(crate) const X_184: &str = r#".lp .cl{display:grid;grid-template-columns:170px minmax(0,1fr);gap:14px}.lp .clm{display:grid;gap:10px;align-content:start}.lp .clmh{display:flex;justify-content:space-between;font-size:13px}.lp .clmh span{color:var(--ms)}.lp .clg{display:grid;grid-template-columns:repeat(7,1fr);gap:2px;text-align:center;font-size:10px}.lp .clg em{color:var(--ms);font-weight:700}.lp .clg span{padding:4px 0;border-radius:6px}.lp .clg span.has{box-shadow:inset 0 -2px 0 var(--ac)}.lp .clg span.on{background:var(--ac);color:var(--on);font-weight:700}
.lp .cllg p{margin:4px 0;display:flex;gap:6px;align-items:center;font-size:11px;color:var(--ms)}.lp .cllg i{width:8px;height:8px;border-radius:3px}.lp .clw{border-left:1px solid var(--ml);padding-left:14px;min-width:0}.lp .clwh{display:flex;justify-content:space-between;align-items:center;margin-bottom:8px}.lp .clwh b{font-size:14px}
.lp .clgrid{display:grid;grid-template-columns:34px repeat(5,minmax(0,1fr));gap:6px}.lp .cltm{display:grid;grid-template-rows:20px repeat(6,1fr);font-size:9px;color:var(--ms)}.lp .cltm span:first-child{grid-row:2}.lp .clday p{margin:0 0 6px;height:14px;font-size:10px;font-weight:700;color:var(--ms);text-align:center}.lp .clday p.on{color:var(--act)}.lp .clcol{position:relative;height:200px;background:repeating-linear-gradient(var(--mb) 0 32px,var(--ml) 32px 33px);border-radius:6px}
.lp .clev{position:absolute;left:2px;right:2px;border-radius:7px;padding:5px 6px;display:grid;align-content:start;gap:1px;overflow:hidden;font-size:10px;background:var(--acs);box-shadow:inset 3px 0 0 var(--ac);color:var(--act)}.lp .clev b{font-size:10px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;color:var(--mf)}.lp .clev.c1{background:#fff4d6;box-shadow:inset 3px 0 0 #f59e0b;color:#9a6400}.lp .clev.c2{background:#e7f5ee;box-shadow:inset 3px 0 0 #10b981;color:#13795b}.lp .mx.dk .clev b{color:#12121a}"#;

pub(crate) const X_188: &str = r#".lp .mp{display:grid;grid-template-columns:minmax(0,1.5fr) minmax(0,1fr);gap:14px}.lp .mpm{position:relative;border-radius:12px;overflow:hidden;min-height:230px}.lp .mpm svg{position:absolute;inset:0;width:100%;height:100%}.lp .mpsea{fill:var(--mt)}.lp .mpl{fill:var(--acs);stroke:var(--ac);stroke-opacity:.35}.lp .mx.dk .mpl{fill:rgb(255 255 255/.07);stroke:rgb(255 255 255/.2)}.lp .mx.dk .mppin circle:last-child{stroke:#13141f}.lp .mpr path{stroke:var(--ml);stroke-width:1}.lp .mprt{fill:none;stroke:var(--ac);stroke-width:2.5;stroke-dasharray:6 5}
.lp .mppin circle:first-child{fill:var(--ac);opacity:.18}.lp .mppin circle:last-child{fill:var(--ac);stroke:#fff;stroke-width:2.5}.lp .mppin.on circle:first-child{opacity:.32}.lp .mpchip{position:absolute;left:12px;bottom:12px;background:var(--mb);border-radius:10px;padding:8px 12px;display:grid;box-shadow:0 10px 24px rgb(0 0 0/.12)}.lp .mpchip b{font-family:⟦H⟧;font-size:20px;color:var(--act)}.lp .mx.dk .mpchip b{color:#fff}.lp .mpchip span{font-size:10px;color:var(--ms)}
.lp .mps{display:grid;gap:6px;align-content:start}.lp .mps>b{font-size:14px;margin-bottom:4px}.lp .mpsr{display:grid;grid-template-columns:22px minmax(0,1fr) auto;gap:8px;align-items:center;border:1px solid var(--ml);border-radius:10px;padding:8px}.lp .mpsr>span:not(.flag){display:grid;min-width:0}.lp .mpsr b{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .mpsr em{color:var(--ms);font-size:10px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}"#;

pub(crate) const X_191: &str = r#".lp .ch{display:grid;grid-template-columns:150px minmax(0,1fr);gap:0;padding:0}.lp .chs{border-right:1px solid var(--ml);padding:14px 10px;display:grid;gap:4px;align-content:start;background:var(--mt)}.lp .chsh{margin:0 0 6px 6px;font-weight:700;color:var(--ms);font-size:11px}.lp .chs span{padding:7px 8px;border-radius:8px;color:var(--ms);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .chs span.on{background:var(--mb);color:var(--mf);font-weight:600;box-shadow:0 0 0 1px var(--ml)}
.lp .chm{padding:16px;display:grid;gap:14px;align-content:start;min-width:0}.lp .chq{justify-self:end;max-width:75%;background:var(--ac);color:var(--on);border-radius:16px 16px 4px 16px;padding:10px 14px;font-size:13px}.lp .cha{display:grid;grid-template-columns:26px minmax(0,1fr);gap:10px}.lp .cha p{margin:0 0 8px;font-size:13px}
.lp .chtb{border:1px solid var(--ml);border-radius:10px;overflow:hidden}.lp .chtb div{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1fr) auto;gap:8px;align-items:center;padding:7px 10px;border-top:1px solid var(--ml)}.lp .chtb div:first-child{border-top:0}.lp .chtb b,.lp .chtb em{white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .chtb em{color:var(--ms);font-size:11px}
.lp .chsg{display:flex;gap:6px;flex-wrap:wrap;margin-top:8px}.lp .chsg i{font-style:normal;font-size:11px;border:1px solid var(--ml);border-radius:999px;padding:4px 10px;color:var(--act)}.lp .mx.dk .chsg i{color:#fff}.lp .chin{display:flex;align-items:center;gap:8px;border:1px solid var(--ml);border-radius:12px;padding:8px 8px 8px 12px;color:var(--ms)}.lp .chin span{flex:1;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .chin i{font-style:normal;width:26px;height:26px;border-radius:8px;background:var(--ac);color:var(--on);display:grid;place-items:center;font-weight:800}"#;

pub(crate) const X_195: &str = r#".lp .tbh{display:flex;align-items:center;gap:10px;margin-bottom:12px}.lp .tbh>b{font-size:15px}.lp .tbsr{flex:1;max-width:200px;border:1px solid var(--ml);border-radius:8px;padding:5px 10px;color:var(--ms)}.lp .tbbt{margin-left:auto;background:var(--ac);color:var(--on);border-radius:8px;padding:5px 10px;font-weight:700;white-space:nowrap}
.lp .tbt{border:1px solid var(--ml);border-radius:12px;overflow:hidden}.lp .tbr{display:grid;grid-template-columns:minmax(0,1.6fr) minmax(0,1fr) minmax(0,.8fr) minmax(0,.8fr) minmax(0,.9fr);gap:10px;align-items:center;padding:9px 12px;border-top:1px solid var(--ml)}.lp .tbr>span{min-width:0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.lp .tbhd{border-top:0;background:var(--mt);color:var(--ms);font-size:10px;font-weight:700;text-transform:uppercase;letter-spacing:.06em}
.lp .tbo{display:flex!important;gap:6px;align-items:center}.lp .tbp{height:6px;background:var(--mt);border-radius:3px;overflow:hidden}.lp .tbp i{display:block;height:100%;background:var(--ac);border-radius:3px}"#;

pub(crate) const X_199: &str = r#".lp .an,.lp .mp,.lp .cl,.lp .ch{grid-template-columns:minmax(0,1fr)}.lp .ans{grid-template-columns:1fr 1fr}.lp .andn{grid-column:1/-1}.lp .clm,.lp .chs,.lp .mps{display:none}.lp .clw{border:0;padding:0}.lp .plc{grid-template-columns:repeat(2,minmax(0,1fr))}.lp .plk:nth-child(3){display:none}.lp .mbn{display:none}.lp .mbp{width:240px}
.lp .tbr{grid-template-columns:minmax(0,1.4fr) minmax(0,.9fr) minmax(0,.8fr)}.lp .tbr>span:nth-child(2),.lp .tbr>span:nth-child(5){display:none}.lp .tbh .mxchips,.lp .tbsr{display:none}.lp .rpw{padding:10px 8px 16px}.lp .rpb{display:none}.lp .rpp{padding:18px}.lp .rpbar{grid-template-columns:minmax(0,90px) 1fr 30px}.lp .mxchips i:nth-child(n+3){display:none}.lp .plh .mxchips{display:none}"#;

pub(crate) const X_220: &str = r#"⟦P⟧{background:⟦bg⟧;color:#ececf3;--acd:⟦acd⟧}
⟦P⟧ h1,⟦P⟧ h2,⟦P⟧ h3,⟦P⟧ .brand,⟦P⟧ summary,⟦P⟧ .qc figcaption b,⟦P⟧ .stepc b,⟦P⟧ .fbt{color:#fff}
⟦P⟧ .secSub,⟦P⟧ .heroSub,⟦P⟧ .card p,⟦P⟧ .bt p,⟦P⟧ .ib p,⟦P⟧ .vc p,⟦P⟧ .sline p,⟦P⟧ .tl p,⟦P⟧ .mc p,⟦P⟧ details p,⟦P⟧ .fgrid p,⟦P⟧ .muted,⟦P⟧ .qc figcaption,⟦P⟧ .prep,⟦P⟧ .casep .body,⟦P⟧ .two .body,⟦P⟧ .spk span,⟦P⟧ .arow p,⟦P⟧ .ck2 .tk li,⟦P⟧ .pc .pp span,⟦P⟧ .pnote{color:#a6a8bb}
⟦P⟧ .card,⟦P⟧ .bt,⟦P⟧ .qc,⟦P⟧ .mc,⟦P⟧ .pc,⟦P⟧ .vs .old,⟦P⟧ .lgrid .wm,⟦P⟧ .hwall .wm,⟦P⟧ .ib,⟦P⟧ .vc,⟦P⟧ .spk,⟦P⟧ .casep,⟦P⟧ .stepc,⟦P⟧ .qcard,⟦P⟧ .hstats{background:rgb(255 255 255/.045);border-color:rgb(255 255 255/.1);color:#ececf3;box-shadow:none}
⟦P⟧ .vs .new,⟦P⟧ .pc.hot{background:rgb(255 255 255/.07)}⟦P⟧ .hlt .us{background:rgb(255 255 255/.05)}⟦P⟧ .qc blockquote,⟦P⟧ .qcard p{color:#e6e7f0}
⟦P⟧ .lbl,⟦P⟧ .eyebrow,⟦P⟧ h1 .hl,⟦P⟧ h2 em,⟦P⟧ .card .num,⟦P⟧ .big,⟦P⟧ td.us,⟦P⟧ .hlt td.us,⟦P⟧ .srow b,⟦P⟧ .three b,⟦P⟧ .ib .ibi,⟦P⟧ .vc .ibi{color:var(--acd)}
⟦P⟧ .card .num,⟦P⟧ .ib .ibi,⟦P⟧ .vc .ibi{background:rgb(255 255 255/.07)}⟦P⟧ .tk li{color:#d8d9e4}⟦P⟧ .tk li:before,⟦P⟧ .ibl li:before{background:rgb(255 255 255/.09);color:var(--acd)}
⟦P⟧ details,⟦P⟧ td,⟦P⟧ th,⟦P⟧ .ngrid>div{border-color:rgb(255 255 255/.1)}⟦P⟧ th{color:#a6a8bb}⟦P⟧ .wm,⟦P⟧ .mq .wm,⟦P⟧ .logos .t{color:#a3a5b8}⟦P⟧ .logos{border-color:rgb(255 255 255/.08)}
⟦P⟧ .cta2{background:transparent;border-color:rgb(255 255 255/.28);color:#fff}⟦P⟧ .soft{background:rgb(255 255 255/.02)}
⟦P⟧ .formsec:not(.L-band) .form,⟦P⟧ .cf .form,⟦P⟧ .assetp .form{background:rgb(255 255 255/.05)}⟦P⟧ .formsec:not(.L-band) .form label,⟦P⟧ .cf .form label,⟦P⟧ .assetp .form label,⟦P⟧ .formsec:not(.L-band) .form .nt{color:#b9bacb}⟦P⟧ .formsec:not(.L-band) .form input,⟦P⟧ .formsec:not(.L-band) .form select,⟦P⟧ .cf .form input,⟦P⟧ .assetp .form input{background:#16171f;border-color:#30313f;color:#fff}
⟦P⟧ .mck{background:#171823;box-shadow:0 0 0 1px rgb(255 255 255/.08);color:#ececf3}⟦P⟧ .mck .mkh span,⟦P⟧ .mck .mkt,⟦P⟧ .mva span,⟦P⟧ .mck .mkv{color:#a6a8bb}⟦P⟧ .ring>span:after{background:#171823}⟦P⟧ .mvt i{background:#2b2c3a}
⟦P⟧ .sline .dot{box-shadow:0 0 0 8px ⟦bg⟧,0 0 0 9px rgb(255 255 255/.15)}⟦P⟧ .tl li:before{background:⟦bg⟧}⟦P⟧ .assetp{border-color:rgb(255 255 255/.12)}
⟦P⟧ .ibl li{color:#c4c5d6}⟦P⟧ .vs .new .vh,⟦P⟧ .cqn>b,⟦P⟧ .ngrid b,⟦P⟧ .hstats b{color:var(--acd)}⟦P⟧ .vs .old .vh{color:#a6a8bb}⟦P⟧ .mvb{background:#20212d;color:#a6a8bb}⟦P⟧ .mvb b{color:#fff}⟦P⟧ .mvt,⟦P⟧ .mkr{border-color:rgb(255 255 255/.08)}⟦P⟧ .mva i{box-shadow:0 0 0 3px #171823}⟦P⟧.formsec.L-band,⟦P⟧ .formsec.L-band{background:radial-gradient(60% 80% at 50% 0%,⟦0⟧,#0a0a0f)}
⟦P⟧ .hlt th.us span{color:var(--on)}⟦P⟧ .qsplit .by span,⟦P⟧ .qline{color:#a6a8bb}"#;

pub(crate) const X_235: &str = r#".lp.k-dark .nav,.lp.k-dark .fsimple{background:#0a0a0f;border-color:rgb(255 255 255/.08);color:#a6a8bb}.lp.k-dark .navcta{background:#fff;color:#0a0a0f!important}.lp.k-dark .fsimple a,.lp.k-dark .fsimple .flegal,.lp.k-dark .fsimple .flegal span{color:#b4b6c8;border-color:rgb(255 255 255/.1)}.lp.k-dark .pills{background:rgb(255 255 255/.06)}.lp.k-dark .pills a{color:#b9bacb}.lp.k-dark .pills a:first-child{background:rgb(255 255 255/.1);color:#fff}
.lp.k-dark .heroBg{background:radial-gradient(70% 60% at 75% 0%,⟦0⟧66,transparent 70%),radial-gradient(50% 50% at 0% 100%,⟦1⟧55,transparent 70%),#0a0a0f}
.lp.k-dark h1 .hl,.lp.k-dark h2 em{font-family:⟦IS⟧;font-style:italic;font-weight:400;letter-spacing:-.01em}.lp.k-dark .hd h2,.lp.k-dark h1{letter-spacing:-.035em}.lp.k-dark .foot{background:linear-gradient(120deg,var(--ac2),var(--ac))}
.lp.k-dark .nband,.lp.k-dark .csplit,.lp.k-dark .ftr:not(.fsimple){background:#111219}.lp.k-dark .hctr .eyebrow{background:rgb(255 255 255/.06);border-color:rgb(255 255 255/.14)}.lp.k-dark .pchip,.lp.k-dark .fc{color:#12121a}"#;

pub(crate) const X_243: &str = r#".lp.k-warm{background:#fcfaf6;color:#1f1a16}.lp.k-warm .nav,.lp.k-warm .fsimple{background:#fcfaf6;border-color:#ede5d8}.lp.k-warm .soft{background:#f6f0e6}.lp.k-warm .logos{border-color:#ede5d8}
.lp.k-warm .heroBg{background:radial-gradient(60% 70% at 90% 10%,⟦0⟧,transparent 70%),linear-gradient(180deg,#f7f0e4,#fcfaf6)}.lp.k-warm h1 .hl,.lp.k-warm h2 em,.lp.k-warm .qsplit blockquote,.lp.k-warm .qbig blockquote{font-family:⟦IS⟧;font-style:italic;font-weight:400;letter-spacing:-.01em}.lp.k-warm h1 .hl{font-size:1.08em}
.lp.k-warm .heroSub,.lp.k-warm .secSub,.lp.k-warm .card p,.lp.k-warm .bt p,.lp.k-warm .ib p,.lp.k-warm .vc p,.lp.k-warm details p{color:#5b5048}.lp.k-warm .card,.lp.k-warm .bt,.lp.k-warm .qc,.lp.k-warm .mc,.lp.k-warm .pc,.lp.k-warm .ib,.lp.k-warm .vc,.lp.k-warm .spk{background:#fffdf9;border-color:#ece3d4}
.lp.k-warm details,.lp.k-warm td,.lp.k-warm th{border-color:#ece3d4}.lp.k-warm .nband,.lp.k-warm .csplit,.lp.k-warm .ftr:not(.fsimple){background:#1d1814}.lp.k-warm .cta1,.lp.k-warm .cta2,.lp.k-warm .navcta{border-radius:999px}.lp.k-warm .navcta{background:#1d1814}.lp.k-warm .cta2{background:transparent;border-color:#d8ccb9}.lp.k-warm .hctr .eyebrow{border-color:#e6dccb}"#;

pub(crate) const X_247: &str = r#".lp.k-slate{color:#0f172a}.lp.k-slate .soft{background:#f1f4f8}.lp.k-slate .heroBg{background:linear-gradient(180deg,rgb(255 255 255/0),#fff 92%),linear-gradient(#e7ecf2 1px,transparent 1px) 0 0/44px 44px,linear-gradient(90deg,#e7ecf2 1px,transparent 1px) 0 0/44px 44px,#f8fafc}
.lp.k-slate .card,.lp.k-slate .bt,.lp.k-slate .qc,.lp.k-slate .mc,.lp.k-slate .pc,.lp.k-slate .ib,.lp.k-slate .vc,.lp.k-slate .spk,.lp.k-slate .hform,.lp.k-slate .fcard,.lp.k-slate .mck,.lp.k-slate .ccard,.lp.k-slate .casep,.lp.k-slate .qcard{border-radius:8px}.lp.k-slate .cta1,.lp.k-slate .cta2,.lp.k-slate .navcta{border-radius:6px}
.lp.k-slate .heroSub,.lp.k-slate .secSub,.lp.k-slate .card p,.lp.k-slate .bt p,.lp.k-slate .ib p,.lp.k-slate .vc p{color:#475569}.lp.k-slate .card,.lp.k-slate .bt,.lp.k-slate .qc,.lp.k-slate .ib,.lp.k-slate .vc,.lp.k-slate .mc,.lp.k-slate .pc{border-color:#e2e8f0}
.lp.k-slate .nband,.lp.k-slate .csplit,.lp.k-slate .ftr:not(.fsimple),.lp.k-slate .navcta{background:#0f172a}.lp.k-slate .lbl,.lp.k-slate .eyebrow{letter-spacing:.14em}.lp.k-slate .hctr .eyebrow{border-radius:6px}.lp.k-slate .hd h2,.lp.k-slate h1{letter-spacing:-.04em}"#;

pub(crate) const X_251: &str = r#".lp.k-soft .soft{background:⟦0⟧}.lp.k-soft .heroBg{background:radial-gradient(40% 50% at 15% 20%,⟦1⟧,transparent 70%),radial-gradient(40% 50% at 85% 10%,#fde7f3,transparent 70%),radial-gradient(50% 40% at 60% 90%,#e0f2fe,transparent 70%),#fff}
.lp.k-soft .card,.lp.k-soft .bt,.lp.k-soft .qc,.lp.k-soft .mc,.lp.k-soft .pc,.lp.k-soft .ib,.lp.k-soft .vc,.lp.k-soft .spk,.lp.k-soft .ccard{border-radius:26px}.lp.k-soft .cta1,.lp.k-soft .cta2,.lp.k-soft .navcta{border-radius:999px}.lp.k-soft .ib,.lp.k-soft .vc,.lp.k-soft .bt,.lp.k-soft .qc{background:⟦2⟧;border-color:⟦3⟧}
.lp.k-soft .nband,.lp.k-soft .csplit,.lp.k-soft .ftr:not(.fsimple){background:⟦4⟧}.lp.k-soft .navcta{background:var(--ac);color:var(--on)!important}"#;

pub(crate) const X_254: &str = r#".lp.k-paper{color:#111}.lp.k-paper h1,.lp.k-paper h2,.lp.k-paper .qsplit blockquote,.lp.k-paper .qbig blockquote,.lp.k-paper .cq blockquote{font-family:⟦FR⟧;font-weight:600;letter-spacing:-.025em}.lp.k-paper h1 .hl{font-style:italic;font-weight:500}
.lp.k-paper .heroBg{background:#f5f3ee}.lp.k-paper .soft{background:#f5f3ee}.lp.k-paper .card,.lp.k-paper .bt,.lp.k-paper .qc,.lp.k-paper .mc,.lp.k-paper .pc,.lp.k-paper .ib,.lp.k-paper .vc,.lp.k-paper .spk,.lp.k-paper .mck{border-radius:4px;box-shadow:none;border-color:#dedad0}.lp.k-paper .cta1,.lp.k-paper .cta2,.lp.k-paper .navcta{border-radius:4px}
.lp.k-paper .lbl,.lp.k-paper .eyebrow{display:flex;align-items:center;gap:10px}.lp.k-paper .lbl:after,.lp.k-paper .eyebrow:after{content:"";height:1px;width:40px;background:currentColor;opacity:.5}.lp.k-paper .hctr .eyebrow:after,.lp.k-paper .hd.ctr .lbl:after{display:none}
.lp.k-paper .nband,.lp.k-paper .csplit,.lp.k-paper .ftr:not(.fsimple),.lp.k-paper .navcta{background:#111}.lp.k-paper .heroSub,.lp.k-paper .secSub{color:#4a4a4a}.lp.k-paper .hd h2{font-size:44px}"#;

pub(crate) const X_259: &str = r#".lp[class*=" k-"] .ccard .secSub,.lp[class*=" k-"] .nacc .ngrid span{color:var(--on)}.lp[class*=" k-"] .csplit .secSub,.lp[class*=" k-"] .prdk .secSub,.lp[class*=" k-"] .prdk .pnote{color:#a9aac0}.lp[class*=" k-"] .hdark .heroSub{color:#b8b9cc}.lp[class*=" k-"] .hbook .heroSub{color:#c3c4d6}.lp:not(.k-dark)[class*=" k-"] .prdk .pc:not(.hot){background:#161726;border-color:#262738;color:#e8e8f0}"#;
