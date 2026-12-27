//! Every kind's non-default layouts (lib/lp-layouts.ts), plus footers and pricing (Node `lib/lp-render/layouts.ts`).

use super::form::form_inner;
use super::helpers::{
    esc, https_url, initials, ink_of, js_slice, js_str, js_trim, lines, link, tint, tpl,
};
use super::marks::{brand_mark, logo_imgs};
use super::pictures::{
    BOOK, ICK, IX, PLAY, STARS, app_shot, avatar_of, cell, face, g, illo, logo_names, mini, mock,
    no, stat_rows, sub_list, wmark, yes,
};
use super::sections::edition;
use super::text::{e, items, sid_, t, w, wrap};
use super::types::Ctx;
use crate::looks::{PhotoOpts, icon_for, photo_img, pic};
use crate::tags::strip_hl;
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

pub struct HeroBits {
    pub co: String,
    pub h1: String,
    pub ctas: String,
    pub shot: String,
    pub illo_key: String,
    pub kpis: Vec<Vec<String>>,
}
fn opt(b: bool, s: impl FnOnce() -> String) -> String {
    if b { s() } else { String::new() }
}
fn img_or(img: &str, own: impl FnOnce() -> String, ext: impl FnOnce() -> String) -> String {
    if img.starts_with('/') { own() } else { ext() }
}
static R_RISK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)risk|missing|late").expect("re"));
static R_WARN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)review|warn|due").expect("re"));

pub fn hero_layout(l: &str, s: &Value, c: &Ctx, b: &HeroBits) -> String {
    let id = sid_(s);
    let a = &c.o["account"];
    let has_a = a.is_object();
    let eb = t(s, "eyebrow", c, "div", "eyebrow");
    let sub = t(s, "sub", c, "p", "heroSub");
    let note = t(s, "note", c, "div", "prep");
    let words = format!("{}{eb}{}{sub}{}{note}", b.co, b.h1, b.ctas);
    let hh = |cls: &str, inner: &str, bg: Option<&str>| {
        wrap(
            s,
            c,
            &format!("hero {cls}"),
            &format!("{}{inner}", bg.unwrap_or(r#"<div class="heroBg"></div>"#)),
            &id,
            None,
        )
    };
    let bname = js_str(&c.brand["name"]);
    match l {
        "center" => {
            let k3 = b.kpis.get(2);
            let rws = items(s, "rows", c);
            let r1 = rws.get(1);
            let img = pic(&w(s, "image", c));
            let shot = if img.is_empty() {
                app_shot(s, c, false)
            } else {
                img_or(
                    &img,
                    || {
                        photo_img(
                            &img,
                            &PhotoOpts {
                                alt: None,
                                w: 1200,
                                h: 800,
                                cls: "himg",
                                sizes: Some("(max-width: 1180px) 100vw, 1100px"),
                                first: true,
                            },
                        )
                    },
                    || {
                        format!(
                            r#"<img class="himg" src="{}" alt="" width="1200" height="750" referrerpolicy="no-referrer">"#,
                            esc(&img)
                        )
                    },
                )
            };
            let f1 = match k3 {
                Some(k) if img.is_empty() => format!(
                    r#"<div class="fc f1"><b>{}</b><span>{}</span></div>"#,
                    e(g(k, 0), c),
                    e(g(k, 1), c)
                ),
                _ => String::new(),
            };
            let f2 = match r1 {
                Some(r) if img.is_empty() => {
                    let fl = strip_hl(g(r, 2));
                    let tn = r.get(3).map(String::as_str);
                    let cls = if R_RISK.is_match(&fl) || tn == Some("risk") {
                        "risk"
                    } else if R_WARN.is_match(&fl) || tn == Some("warn") {
                        "warn"
                    } else {
                        "ok"
                    };
                    format!(
                        r#"<div class="fc f2"><span class="yn y">{ICK}</span><span><b>{}</b><em class="t-{cls}">{}</em></span></div>"#,
                        e(g(r, 0), c),
                        e(g(r, 2), c)
                    )
                }
                _ => String::new(),
            };
            hh(
                "hctr",
                &format!(
                    r#"<div class="in"><div class="hw">{words}</div><div class="hshot">{shot}{f1}{f2}</div></div>"#
                ),
                None,
            )
        }
        "form" => {
            let pts = lines(&w(s, "points", c));
            let ul = opt(!pts.is_empty(), || {
                format!(
                    r#"<ul class="tk">{}</ul>"#,
                    pts.iter()
                        .map(|x| format!("<li>{}</li>", e(x, c)))
                        .collect::<String>()
                )
            });
            hh(
                "",
                &format!(
                    r#"<div class="in"><div>{}{eb}{}{sub}{ul}{note}</div><div class="hform">{}</div></div>"#,
                    b.co,
                    b.h1,
                    form_inner(s, c, "form_title", "fields", "button", "_")
                ),
                None,
            )
        }
        "logos" => {
            let names: Vec<String> = logo_names(s, "logos", c).into_iter().take(8).collect();
            let wall = opt(!names.is_empty(), || {
                format!(
                    r#"<div class="hwall">{}</div>"#,
                    names.iter().map(|n| wmark(n, c, "wm")).collect::<String>()
                )
            });
            hh(
                "hctr",
                &format!(r#"<div class="in"><div class="hw">{words}</div>{wall}</div>"#),
                None,
            )
        }
        "dark" => {
            let img = pic(&w(s, "image", c));
            let shot = if img.is_empty() {
                app_shot(s, c, true)
            } else {
                img_or(
                    &img,
                    || {
                        photo_img(
                            &img,
                            &PhotoOpts {
                                alt: None,
                                w: 1200,
                                h: 800,
                                cls: "himg",
                                sizes: Some("(max-width: 720px) 100vw, 560px"),
                                first: true,
                            },
                        )
                    },
                    || {
                        format!(
                            r#"<img class="himg" src="{}" alt="" width="1200" height="750" referrerpolicy="no-referrer">"#,
                            esc(&img)
                        )
                    },
                )
            };
            hh(
                "hdark",
                &format!(
                    r#"<div class="in"><div>{words}</div><div class="glowbox">{shot}</div></div>"#
                ),
                Some(
                    r#"<div class="heroBg"><i class="g1"></i><i class="g2"></i><i class="grid"></i></div>"#,
                ),
            )
        }
        "picture" => {
            let img = pic(&w(s, "image", c));
            let (ca, cb) = (tint(&c.accent, 0.34, None), tint(&c.accent, 0.18, None));
            let art = illo(&b.illo_key, &ca, &cb)
                .or_else(|| illo("office", &ca, &cb))
                .unwrap_or_default();
            let chip = |k: Option<&Vec<String>>, cls: &str| {
                k.map_or(String::new(), |k| {
                    format!(
                        r#"<div class="pchip {cls}"><b>{}</b><span>{}</span></div>"#,
                        e(g(k, 0), c),
                        e(g(k, 1), c)
                    )
                })
            };
            let pic_h = if img.is_empty() {
                format!(r#"<div class="art">{art}</div>"#)
            } else {
                img_or(
                    &img,
                    || {
                        photo_img(
                            &img,
                            &PhotoOpts {
                                alt: None,
                                w: 1200,
                                h: 800,
                                cls: "",
                                sizes: Some("(max-width: 720px) 100vw, 560px"),
                                first: true,
                            },
                        )
                    },
                    || {
                        format!(
                            r#"<img src="{}" alt="" referrerpolicy="no-referrer">"#,
                            esc(&img)
                        )
                    },
                )
            };
            hh(
                "",
                &format!(
                    r#"<div class="in"><div>{words}</div><div class="hpic">{pic_h}{}{}</div></div>"#,
                    chip(b.kpis.first(), "c1"),
                    chip(b.kpis.get(1), "c2")
                ),
                None,
            )
        }
        "video" => {
            let img = pic(&w(s, "image", c));
            let href = link(&w(s, "video", c), "#");
            let inner = if !img.is_empty() {
                img_or(
                    &img,
                    || {
                        photo_img(
                            &img,
                            &PhotoOpts {
                                alt: Some("Play the video"),
                                w: 1200,
                                h: 800,
                                cls: "",
                                sizes: Some("(max-width: 1100px) 100vw, 980px"),
                                first: true,
                            },
                        )
                    },
                    || {
                        format!(
                            r#"<img src="{}" alt="" referrerpolicy="no-referrer">"#,
                            esc(&img)
                        )
                    },
                )
            } else if !b.kpis.is_empty()
                || !w(s, "rows", c).is_empty()
                || !w(s, "shot_title", c).is_empty()
            {
                format!(r#"<div class="vpost">{}</div>"#, app_shot(s, c, false))
            } else {
                let words2: Vec<String> = [w(s, "headline", c), w(s, "accent", c)]
                    .into_iter()
                    .filter(|x| !x.is_empty())
                    .collect();
                format!(
                    r#"<div class="vgen"><span class="vb">{}</span><span class="vt">{}</span></div>"#,
                    brand_mark(c),
                    e(&words2.join(" "), c)
                )
            };
            hh(
                "hctr",
                &format!(
                    r#"<div class="in"><div class="hw">{words}</div><a class="vframe" href="{}"{}>{inner}<span class="vshade"></span><span class="play">{PLAY}</span></a></div>"#,
                    esc(&href),
                    if href.starts_with("http") {
                        r#" target="_blank" rel="noopener""#
                    } else {
                        ""
                    }
                ),
                None,
            )
        }
        "cobrand" => {
            let pn = if has_a {
                esc(&js_str(&a["name"]))
            } else {
                e(&w(s, "partner", c), c)
            };
            let pname = if has_a {
                js_str(&a["name"])
            } else {
                strip_hl(&w(s, "partner", c))
            };
            let pq = if pname.is_empty() {
                "?".to_string()
            } else {
                pname.clone()
            };
            let mine = if https_url(&js_str(&c.brand["logoUrl"])).is_empty() {
                format!(
                    r#"<i style="background:var(--bm)">{}</i>"#,
                    esc(&js_slice(&initials(&bname), 0, Some(1)))
                )
            } else {
                logo_imgs(&c.brand, "")
            };
            let alogo = https_url(&js_str(&a["logo"]));
            let theirs = if has_a && !alogo.is_empty() {
                format!(
                    r#"<img src="{}" alt="" referrerpolicy="no-referrer">"#,
                    esc(&alogo)
                )
            } else {
                format!(
                    r#"<i style="background:{}">{}</i>"#,
                    ink_of(&pq),
                    esc(&initials(&pq))
                )
            };
            let dk = if c.editable() && !has_a {
                format!(r#" data-k="{}.partner""#, esc(&js_str(&s["id"])))
            } else {
                String::new()
            };
            let shot = opt(!b.kpis.is_empty() || !w(s, "rows", c).is_empty(), || {
                format!(r#"<div class="hshot">{}</div>"#, app_shot(s, c, false))
            });
            hh(
                "hctr hco",
                &format!(
                    r#"<div class="in"><div class="hw"><div class="lock"><span class="lt">{mine}<span>{}</span></span><span class="x">×</span><span class="lt">{theirs}<span{dk}>{pn}</span></span></div>{eb}{}{sub}{}{note}</div>{shot}</div>"#,
                    esc(&bname),
                    b.h1,
                    b.ctas
                ),
                Some(&format!(
                    r#"<div class="heroBg"><i class="g1"></i><i class="g2" style="background:{}"></i></div>"#,
                    ink_of(&pq)
                )),
            )
        }
        "stats" => {
            let st = stat_rows(s, "stats", c);
            let row = opt(!st.is_empty(), || {
                format!(
                    r#"<div class="hstats">{}</div>"#,
                    st.iter()
                        .map(|r| format!(
                            "<div><b>{}</b><span>{}</span></div>",
                            e(g(r, 0), c),
                            e(g(r, 1), c)
                        ))
                        .collect::<String>()
                )
            });
            hh(
                "hctr",
                &format!(r#"<div class="in"><div class="hw">{words}</div>{row}</div>"#),
                None,
            )
        }
        "ebook" => {
            let head: Vec<String> = [w(s, "headline", c), w(s, "accent", c)]
                .into_iter()
                .filter(|x| !x.is_empty())
                .collect();
            let head = head.join(" ");
            let ved = js_str(&c.o["version"]["edition"]);
            let ed = if !ved.is_empty() {
                ved
            } else {
                let eb0 = w(s, "eyebrow", c);
                if eb0.is_empty() {
                    "Free report".into()
                } else {
                    eb0
                }
            };
            let h0 = head.split(':').next().unwrap_or("");
            hh(
                "hbook",
                &format!(
                    r#"<div class="in"><div>{words}</div>{}</div>"#,
                    BOOK(
                        &e(&ed, c),
                        &e(if h0.is_empty() { &head } else { h0 }, c),
                        &e(&w(s, "meta", c), c),
                        &esc(&bname)
                    )
                ),
                Some(r#"<div class="heroBg"><i class="g1"></i></div>"#),
            )
        }
        _ => String::new(),
    }
}

static SOCIAL: LazyLock<Vec<(Regex, &'static str, &'static str)>> = LazyLock::new(|| {
    vec![
        (
            Regex::new(r"(?i)linkedin\.").expect("re"),
            "LinkedIn",
            r#"<path d="M4.98 3.5a2.5 2.5 0 11-.02 5 2.5 2.5 0 01.02-5zM3 9h4v12H3zM9 9h3.8v1.7h.05c.53-1 1.83-2.05 3.77-2.05C20.6 8.65 21 11.3 21 14.7V21h-4v-5.6c0-1.34-.03-3.06-1.86-3.06-1.87 0-2.15 1.46-2.15 2.96V21H9z"/>"#,
        ),
        (
            Regex::new(r"(?i)(twitter|x)\.com").expect("re"),
            "X",
            r#"<path d="M17.5 3h3.1l-6.8 7.8L22 21h-6.3l-4.9-6.4L5.2 21H2.1l7.3-8.3L1.8 3h6.4l4.4 5.9zm-1.1 16.2h1.7L7.7 4.7H5.9z"/>"#,
        ),
        (
            Regex::new(r"(?i)youtube\.").expect("re"),
            "YouTube",
            r#"<path d="M23 7.5a3 3 0 00-2.1-2.1C19 5 12 5 12 5s-7 0-8.9.4A3 3 0 001 7.5 31 31 0 00.6 12a31 31 0 00.4 4.5 3 3 0 002.1 2.1C5 19 12 19 12 19s7 0 8.9-.4a3 3 0 002.1-2.1 31 31 0 00.4-4.5 31 31 0 00-.4-4.5zM9.8 15.2V8.8L15.5 12z"/>"#,
        ),
        (Regex::new(r"(?i)github\.").expect("re"), "GitHub", X_66),
    ]
});
static FSOC_TAIL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?s)<span class="fsoc">.*?</span></div>$"#).expect("re"));
fn year() -> i32 {
    use chrono::Datelike;
    chrono::Local::now().year()
}
fn footer_block(l: &str, s: &Value, c: &Ctx) -> String {
    let mut groups: Vec<(String, Vec<(String, String)>)> = vec![];
    for r in items(s, "links", c) {
        let (gname, lab, h) = (g(&r, 0), g(&r, 1), g(&r, 2));
        if gname.is_empty() || lab.is_empty() {
            continue;
        }
        let entry = (lab.to_string(), link(h, "#"));
        match groups.iter_mut().find(|(n, _)| n == gname) {
            Some((_, v)) => v.push(entry),
            None => groups.push((gname.to_string(), vec![entry])),
        }
    }
    let soc: String = lines(&w(s, "social", c))
        .iter()
        .map(|u| https_url(u))
        .filter(|u| !u.is_empty())
        .map(|u| match SOCIAL.iter().find(|(re, _, _)| re.is_match(&u)) {
            Some((_, name, path)) => format!(r#"<a href="{}" aria-label="{name}" rel="noopener"><svg viewBox="0 0 24 24" width="18" height="18" fill="currentColor" aria-hidden="true">{path}</svg></a>"#, esc(&u)),
            None => String::new(),
        })
        .collect();
    let legal_links: String = items(s, "legal_links", c)
        .iter()
        .filter(|r| !g(r, 0).is_empty())
        .map(|r| {
            format!(
                r#"<a href="{}">{}</a>"#,
                esc(&link(g(r, 1), "#")),
                e(g(r, 0), c)
            )
        })
        .collect();
    let lw = w(s, "legal", c);
    let legal_text = if lw.is_empty() {
        format!("© {} {}", year(), js_str(&c.brand["name"]))
    } else {
        lw
    };
    let legal = format!(
        r#"<div class="flegal"><span>{}</span>{}{}</div>"#,
        e(&legal_text, c),
        opt(!legal_links.is_empty(), || format!(
            r#"<nav aria-label="Legal">{legal_links}</nav>"#
        )),
        opt(!soc.is_empty(), || format!(
            r#"<span class="fsoc">{soc}</span>"#
        ))
    );
    let cols: String = groups
        .iter()
        .map(|(gname, ls)| {
            format!(
                r#"<nav aria-label="{}"><p class="fh">{}</p>{}</nav>"#,
                esc(&strip_hl(gname)),
                e(gname, c),
                ls.iter()
                    .map(|(l, h)| format!(r#"<a href="{}">{}</a>"#, esc(h), e(l, c)))
                    .collect::<String>()
            )
        })
        .collect();
    let fsoc = opt(!soc.is_empty(), || {
        format!(r#"<span class="fsoc">{soc}</span>"#)
    });
    if l == "simple" {
        let fl: String = groups
            .iter()
            .flat_map(|(_, v)| v.iter())
            .take(6)
            .map(|(l, h)| format!(r#"<a href="{}">{}</a>"#, esc(h), e(l, c)))
            .collect();
        return wrap(
            s,
            c,
            "ftr fsimple",
            &format!(
                r#"<div class="in"><div class="frow">{}<nav class="fl" aria-label="Footer">{fl}</nav>{fsoc}</div>{}</div>"#,
                brand_mark(c),
                FSOC_TAIL.replace(&legal, "</div>")
            ),
            "",
            None,
        );
    }
    let fbrand = format!(
        r#"<div class="fbrand">{}{}</div>"#,
        brand_mark(c),
        t(s, "tagline", c, "p", "ftag")
    );
    if l == "cta" {
        let b = w(s, "button", c);
        return wrap(
            s,
            c,
            "ftr fcta",
            &format!(
                r#"<div class="in"><div class="fbig"><p class="fbt">{}</p>{}</div><div class="fcols">{fbrand}{cols}</div>{legal}</div>"#,
                e(&w(s, "title", c), c),
                opt(!b.is_empty(), || format!(
                    r#"<a class="cta1" href="{}">{}</a>"#,
                    esc(&link(&w(s, "link", c), "#form")),
                    e(&b, c)
                ))
            ),
            "",
            None,
        );
    }
    wrap(
        s,
        c,
        "ftr",
        &format!(r#"<div class="in"><div class="fcols">{fbrand}{cols}</div>{legal}</div>"#),
        "",
        None,
    )
}
static HOT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)featured|popular|best|yes").expect("re"));
fn pricing_block(l: &str, s: &Value, c: &Ctx) -> String {
    let plans: Vec<Vec<String>> = items(s, "plans", c).into_iter().take(4).collect();
    let card = |r: &Vec<String>| {
        let hot = HOT.is_match(&strip_hl(g(r, 5)));
        let per = g(r, 2);
        let btn = g(r, 4);
        format!(
            r##"<div class="pc{}">{}<h3>{}</h3><p class="pp"><b>{}</b>{}</p><a class="{}" href="#form">{}</a><ul class="tk">{}</ul></div>"##,
            if hot { " hot" } else { "" },
            if hot {
                r#"<span class="pop">Most popular</span>"#
            } else {
                ""
            },
            e(g(r, 0), c),
            e(g(r, 1), c),
            opt(!per.is_empty(), || format!("<span>{}</span>", e(per, c))),
            if hot { "cta1" } else { "cta2" },
            e(if btn.is_empty() { "Get started" } else { btn }, c),
            g(r, 3)
                .split(';')
                .map(js_trim)
                .filter(|x| !x.is_empty())
                .map(|x| format!("<li>{}</li>", e(x, c)))
                .collect::<String>()
        )
    };
    wrap(
        s,
        c,
        &format!("sec prc{}", if l == "dark" { " prdk" } else { "" }),
        &format!(
            r#"<div class="in"><div class="hd ctr">{}{}</div><div class="pcs n{}">{}</div>{}</div>"#,
            t(s, "title", c, "h2", ""),
            t(s, "sub", c, "p", "secSub"),
            plans.len(),
            plans.iter().map(card).collect::<String>(),
            t(s, "note", c, "p", "pnote")
        ),
        &sid_(s),
        None,
    )
}
fn who_parts(who: &str) -> (String, Vec<String>) {
    let p: Vec<String> = strip_hl(who)
        .split('·')
        .map(|x| js_trim(x).to_string())
        .collect();
    (p[0].clone(), p[1..].to_vec())
}
fn photo_or_img(u: &str, w_: u32, h: u32, sizes: &str) -> String {
    img_or(
        u,
        || {
            photo_img(
                u,
                &PhotoOpts {
                    alt: None,
                    w: w_,
                    h,
                    cls: "",
                    sizes: Some(sizes),
                    first: false,
                },
            )
        },
        || {
            format!(
                r#"<img src="{}" alt="" referrerpolicy="no-referrer">"#,
                esc(u)
            )
        },
    )
}

pub fn layout_block(l: &str, s: &Value, c: &Ctx) -> String {
    let h2 = || t(s, "title", c, "h2", "");
    let id = sid_(s);
    let lbl = t(s, "label", c, "div", "lbl");
    let kind = js_str(&s["kind"]);
    if kind == "footer" {
        return footer_block(l, s, c);
    }
    if kind == "pricing" {
        return pricing_block(l, s, c);
    }
    let sec = |cls: &str, inner: String, extra: &str| wrap(s, c, cls, &inner, extra, None);
    let li_items = |ls: &[String]| {
        ls.iter()
            .map(|x| format!("<li>{}</li>", e(x, c)))
            .collect::<String>()
    };
    match kind.as_str() {
        "logos" => {
            let names = logo_names(s, "names", c);
            let tt = t(s, "title", c, "div", "t");
            match l {
                "grid" => {
                    let n = if names.len() > 6 {
                        names.len().div_ceil(2)
                    } else {
                        names.len().max(1)
                    };
                    sec(
                        "logos",
                        format!(
                            r#"<div class="in">{tt}<div class="lgrid" style="--n:{n}">{}</div></div>"#,
                            names.iter().map(|n| wmark(n, c, "wm")).collect::<String>()
                        ),
                        "",
                    )
                }
                "marquee" => {
                    let fill: Vec<(&String, bool)> = if names.is_empty() {
                        vec![]
                    } else {
                        (0..names.len().max(10))
                            .map(|i| (&names[i % names.len()], i >= names.len()))
                            .collect()
                    };
                    let half = fill.len().div_ceil(2);
                    let rows: String = [&fill[..half], &fill[half..]]
                        .iter()
                        .map(|r| {
                            format!(
                                r#"<div class="mqr">{}</div>"#,
                                r.iter()
                                    .map(|(n, dup)| if *dup {
                                        wmark(n, c, "wm").replacen(
                                            r#"class="wm wm2""#,
                                            r#"class="wm wm2 dup" aria-hidden="true""#,
                                            1,
                                        )
                                    } else {
                                        wmark(n, c, "wm")
                                    })
                                    .collect::<String>()
                            )
                        })
                        .collect();
                    sec(
                        "logos",
                        format!(r#"<div class="in">{tt}<div class="mq">{rows}</div></div>"#),
                        "",
                    )
                }
                "quote" => {
                    let (q, who) = (w(s, "quote", c), w(s, "who", c));
                    let whoh = opt(!who.is_empty(), || {
                        let f = face(&who, &w(s, "image", c), 44, "av", "");
                        format!(
                            r#"<div class="who">{}{}</div>"#,
                            if f.is_empty() {
                                format!(r#"<span class="av">{}</span>"#, esc(&avatar_of(&who)))
                            } else {
                                f
                            },
                            e(&who, c)
                        )
                    });
                    sec(
                        "logos",
                        format!(
                            r#"<div class="in"><div class="lq"><div>{}{whoh}</div><div>{tt}<div class="lgrid g3">{}</div></div></div></div>"#,
                            opt(!q.is_empty(), || format!(
                                "<blockquote>“{}”</blockquote>",
                                e(&q, c)
                            )),
                            names
                                .iter()
                                .take(6)
                                .map(|n| wmark(n, c, "wm"))
                                .collect::<String>()
                        ),
                        "",
                    )
                }
                _ => String::new(),
            }
        }
        "case" => {
            let mut stats: Vec<Vec<String>> = items(s, "stats", c).into_iter().take(4).collect();
            if stats.is_empty() && !w(s, "metric", c).is_empty() {
                stats = vec![vec![w(s, "metric", c), String::new()]];
            }
            let (q, who) = (w(s, "quote", c), w(s, "who", c));
            let (nm, role) = who_parts(&who);
            let who_h = opt(!who.is_empty(), || {
                let f = face(&who, &w(s, "image", c), 44, "av", "");
                format!(
                    r#"<div class="who">{}<span><b>{}</b>{}</span></div>"#,
                    if f.is_empty() {
                        format!(r#"<span class="av">{}</span>"#, esc(&avatar_of(&who)))
                    } else {
                        f
                    },
                    esc(&nm),
                    opt(!role.is_empty(), || format!(
                        "<br>{}",
                        esc(&role.join(" · "))
                    ))
                )
            });
            let pair = |r: &Vec<String>| {
                format!(
                    "<div><b>{}</b><span>{}</span></div>",
                    e(g(r, 0), c),
                    e(g(r, 1), c)
                )
            };
            let stat_row = |cls: &str| {
                opt(!stats.is_empty(), || {
                    format!(
                        r#"<div class="{cls}">{}</div>"#,
                        stats.iter().map(pair).collect::<String>()
                    )
                })
            };
            match l {
                "stats" => sec(
                    "sec case2",
                    format!(
                        r#"<div class="in"><div class="hd">{lbl}{}</div>{}<div class="two">{}{}</div></div>"#,
                        h2(),
                        stat_row("srow"),
                        t(s, "body", c, "p", "body"),
                        opt(!q.is_empty(), || format!(
                            r#"<div class="qcard"><p>“{}”</p>{who_h}</div>"#,
                            e(&q, c)
                        ))
                    ),
                    &id,
                ),
                "quote" => {
                    let qq = if q.is_empty() {
                        w(s, "title", c)
                    } else {
                        q.clone()
                    };
                    let big = stats.first().map_or(String::new(), |bg| {
                        format!(
                            r#"<div class="cqn"><b>{}</b><span>{}</span>{}</div>"#,
                            e(g(bg, 0), c),
                            e(g(bg, 1), c),
                            stats
                                .iter()
                                .skip(1)
                                .take(2)
                                .map(|r| format!(
                                    "<p><b>{}</b> {}</p>",
                                    e(g(r, 0), c),
                                    e(g(r, 1), c)
                                ))
                                .collect::<String>()
                        )
                    });
                    sec(
                        "sec case2",
                        format!(
                            r#"<div class="in"><div class="cq"><div>{lbl}<blockquote>“{}”</blockquote>{who_h}</div>{big}</div></div>"#,
                            e(&qq, c)
                        ),
                        &id,
                    )
                }
                "beforeafter" => {
                    let side = |k: &str| {
                        let ls = lines(&w(s, k, c));
                        if ls.len() > 1 {
                            format!("<ul>{}</ul>", li_items(&ls))
                        } else {
                            format!("<p>{}</p>", e(ls.first().map_or("", String::as_str), c))
                        }
                    };
                    sec(
                        "sec case2",
                        format!(
                            r#"<div class="in"><div class="hd">{lbl}{}</div><div class="ba"><div class="bef"><span class="tag">{IX}The challenge</span>{}</div><div class="aft"><span class="tag">{ICK}The result</span>{}{}</div></div>{}</div>"#,
                            h2(),
                            side("before"),
                            side("after"),
                            opt(!stats.is_empty(), || format!(
                                r#"<div class="chips">{}</div>"#,
                                stats.iter().take(3).map(pair).collect::<String>()
                            )),
                            opt(!q.is_empty(), || format!(
                                r#"<div class="qline">“{}”{}</div>"#,
                                e(&q, c),
                                opt(!who.is_empty(), || format!(
                                    " <span>— {}</span>",
                                    e(&who, c)
                                ))
                            ))
                        ),
                        &id,
                    )
                }
                "three" => {
                    let cs: Vec<Vec<String>> = items(s, "cases", c).into_iter().take(3).collect();
                    let cards: String = cs
                        .iter()
                        .map(|r| {
                            let (co, n, line, im) = (g(r, 0), g(r, 1), g(r, 2), g(r, 3));
                            let p = pic(im);
                            let co0 = strip_hl(co);
                            format!(
                                r#"<div class="mc{}">{}<div class="co"><i class="cmk" style="background:{}">{}</i>{}</div><b>{}</b><p>{}</p></div>"#,
                                if p.is_empty() { "" } else { " mcph" },
                                opt(!p.is_empty(), || format!(r#"<div class="mcp">{}</div>"#, photo_img(&p, &PhotoOpts { alt: None, w: 640, h: 400, cls: "", sizes: Some("(max-width: 720px) 100vw, 360px"), first: false }))),
                                ink_of(&co0),
                                esc(&initials(&co0)),
                                e(co, c),
                                e(n, c),
                                e(line, c)
                            )
                        })
                        .collect();
                    sec(
                        "sec case2",
                        format!(
                            r#"<div class="in"><div class="hd ctr">{lbl}{}</div><div class="three">{cards}</div></div>"#,
                            h2()
                        ),
                        &id,
                    )
                }
                _ => String::new(),
            }
        }
        "benefits" => {
            let its = items(s, "items", c);
            let sub = t(s, "sub", c, "p", "secSub");
            let dp = |d: &str| opt(!d.is_empty(), || format!("<p>{}</p>", e(d, c)));
            match l {
                "rows" => {
                    let rows: String = its
                        .iter()
                        .enumerate()
                        .map(|(i, r)| {
                            let (tt, d, im, pts) = (g(r, 0), g(r, 1), g(r, 2), g(r, 3));
                            let u = pic(im);
                            format!(
                                r#"<div class="arow"><div><span class="num">{:02}</span><h3>{}</h3>{}{}</div><div class="apic{}">{}</div></div>"#,
                                i + 1,
                                e(tt, c),
                                dp(d),
                                sub_list(pts, c),
                                if u.starts_with('/') { " aph" } else { "" },
                                if u.is_empty() { mock(i, tt, c) } else { photo_or_img(&u, 1200, 800, "(max-width: 720px) 100vw, 540px") }
                            )
                        })
                        .collect();
                    sec(
                        "sec",
                        format!(
                            r#"<div class="in"><div class="hd ctr">{}{sub}</div><div class="alt">{rows}</div></div>"#,
                            h2()
                        ),
                        &id,
                    )
                }
                "bento" => {
                    let cards: String = its
                        .iter()
                        .take(5)
                        .enumerate()
                        .map(|(i, r)| {
                            let (tt, d, pts) = (g(r, 0), g(r, 1), g(r, 3));
                            let pic_h = match i {
                                0 => mock(0, tt, c),
                                1 => mock(2, tt, c),
                                2 => mini(5, tt, c),
                                3 => mini(3, tt, c),
                                _ => mini(4, tt, c),
                            };
                            format!(
                                r#"<div class="bt{}">{}<h3>{}</h3>{}{}{pic_h}</div>"#,
                                if i == 0 { " bbig" } else { "" },
                                opt(i > 0, || format!(
                                    r#"<span class="ibi">{}</span>"#,
                                    icon_for(&strip_hl(tt), i)
                                )),
                                e(tt, c),
                                dp(d),
                                if i == 0 {
                                    sub_list(pts, c)
                                } else {
                                    String::new()
                                }
                            )
                        })
                        .collect();
                    sec(
                        "sec",
                        format!(
                            r#"<div class="in"><div class="hd">{}{sub}</div><div class="bento n{}">{cards}</div></div>"#,
                            h2(),
                            its.len().min(5)
                        ),
                        &id,
                    )
                }
                "icons" => {
                    let cards: String = its
                        .iter()
                        .take(6)
                        .enumerate()
                        .map(|(i, r)| format!(r#"<div class="ib"><span class="ibi">{}</span><h3>{}</h3>{}{}</div>"#, icon_for(&strip_hl(g(r, 0)), i), e(g(r, 0), c), dp(g(r, 1)), sub_list(g(r, 3), c)))
                        .collect();
                    sec(
                        "sec",
                        format!(
                            r#"<div class="in"><div class="hd ctr">{}{sub}</div><div class="ibg n{}">{cards}</div></div>"#,
                            h2(),
                            its.len().min(6)
                        ),
                        &id,
                    )
                }
                "visual" => {
                    let cards: String = its
                        .iter()
                        .take(6)
                        .enumerate()
                        .map(|(i, r)| {
                            let (tt, d, im, pts) = (g(r, 0), g(r, 1), g(r, 2), g(r, 3));
                            let u = pic(im);
                            format!(
                                r#"<div class="vc"><div class="vz{}">{}</div><div class="vct"><span class="ibi">{}</span><h3>{}</h3>{}{}</div></div>"#,
                                if u.is_empty() { "" } else { " vzp" },
                                if u.is_empty() { mini(i, tt, c) } else { photo_or_img(&u, 640, 427, "(max-width: 720px) 100vw, 360px") },
                                icon_for(&strip_hl(tt), i),
                                e(tt, c),
                                dp(d),
                                sub_list(pts, c)
                            )
                        })
                        .collect();
                    sec(
                        "sec",
                        format!(
                            r#"<div class="in"><div class="hd ctr">{}{sub}</div><div class="vcg n{}">{cards}</div></div>"#,
                            h2(),
                            its.len().min(6)
                        ),
                        &id,
                    )
                }
                "checklist" => {
                    let lis: String = its
                        .iter()
                        .map(|r| {
                            format!(
                                "<li><span><b>{}</b>{}</span></li>",
                                e(g(r, 0), c),
                                opt(!g(r, 1).is_empty(), || format!("<br>{}", e(g(r, 1), c)))
                            )
                        })
                        .collect();
                    sec(
                        "sec",
                        format!(
                            r#"<div class="in"><div class="ck2"><div>{}{sub}</div><ul class="tk tkb">{lis}</ul></div></div>"#,
                            h2()
                        ),
                        &id,
                    )
                }
                _ => String::new(),
            }
        }
        "steps" => {
            let its = items(s, "items", c);
            let dp = |d: &str| opt(!d.is_empty(), || format!("<p>{}</p>", e(d, c)));
            match l {
                "line" => sec(
                    "sec",
                    format!(r#"<div class="in"><div class="hd ctr">{}</div><div class="sline">{}</div></div>"#, h2(), its.iter().enumerate().map(|(i, r)| format!(r#"<div><span class="dot">{}</span><h3>{}</h3>{}</div>"#, i + 1, e(g(r, 0), c), dp(g(r, 1)))).collect::<String>()),
                    &id,
                ),
                "timeline" => sec("sec", format!(r#"<div class="in"><div class="tl2"><div>{}</div><ol class="tl">{}</ol></div></div>"#, h2(), its.iter().map(|r| format!("<li><b>{}</b>{}</li>", e(g(r, 0), c), dp(g(r, 1)))).collect::<String>()), &id),
                "panel" => sec(
                    "sec",
                    format!(
                        r#"<div class="in"><div class="spanel">{}<div class="cards">{}</div></div></div>"#,
                        h2(),
                        its.iter().enumerate().map(|(i, r)| format!(r#"<div class="card"><span class="num">{}</span><h3>{}</h3>{}</div>"#, i + 1, e(g(r, 0), c), dp(g(r, 1)))).collect::<String>()
                    ),
                    &id,
                ),
                _ => String::new(),
            }
        }
        "quote" => {
            let mut qs: Vec<Vec<String>> = items(s, "items", c)
                .into_iter()
                .filter(|r| !g(r, 0).is_empty())
                .collect();
            if qs.is_empty() && !w(s, "quote", c).is_empty() {
                qs = vec![vec![w(s, "quote", c), w(s, "who", c)]];
            }
            let card = |r: &Vec<String>| {
                let (q, who, im) = (g(r, 0), g(r, 1), g(r, 2));
                let (nm, role) = who_parts(who);
                format!(
                    r#"<figure class="qc">{STARS}<blockquote>“{}”</blockquote>{}</figure>"#,
                    e(q, c),
                    opt(!who.is_empty(), || {
                        let f = face(who, im, 40, "av", "");
                        format!(
                            "<figcaption>{}<span><b>{}</b>{}</span></figcaption>",
                            if f.is_empty() {
                                format!(
                                    r#"<span class="av" style="background:{}">{}</span>"#,
                                    ink_of(&nm),
                                    esc(&avatar_of(who))
                                )
                            } else {
                                f
                            },
                            esc(&nm),
                            opt(!role.is_empty(), || format!(
                                "<br>{}",
                                esc(&role.join(" · "))
                            ))
                        )
                    })
                )
            };
            let hd = opt(!w(s, "title", c).is_empty(), || {
                format!(r#"<div class="hd ctr">{}</div>"#, h2())
            });
            match l {
                "cards" => sec(
                    "sec",
                    format!(
                        r#"<div class="in">{hd}<div class="qcards">{}</div></div>"#,
                        qs.iter().take(3).map(card).collect::<String>()
                    ),
                    &id,
                ),
                "wall" => sec(
                    "sec soft",
                    format!(
                        r#"<div class="in">{hd}<div class="qwall">{}</div></div>"#,
                        qs.iter().take(9).map(card).collect::<String>()
                    ),
                    &id,
                ),
                "split" => {
                    let who = w(s, "who", c);
                    let img = pic(&w(s, "image", c));
                    let (nm, role) = who_parts(&who);
                    let por = if !img.is_empty() && !img.starts_with('/') {
                        format!(
                            r#"<img src="{}" alt="" referrerpolicy="no-referrer">"#,
                            esc(&img)
                        )
                    } else {
                        face(&who, &img, 300, "", &nm)
                    };
                    sec(
                        "sec",
                        format!(
                            r#"<div class="in"><div class="qsplit{}">{}<div><span class="qm">“</span><blockquote>{}</blockquote>{}</div></div></div>"#,
                            if por.is_empty() { " nof" } else { "" },
                            opt(!por.is_empty(), || format!(
                                r#"<div class="por">{por}</div>"#
                            )),
                            e(&w(s, "quote", c), c),
                            opt(!who.is_empty(), || format!(
                                r#"<div class="by"><b>{}</b>{}</div>"#,
                                esc(&nm),
                                opt(!role.is_empty(), || format!(
                                    "<span>{}</span>",
                                    esc(&role.join(" · "))
                                ))
                            ))
                        ),
                        &id,
                    )
                }
                _ => String::new(),
            }
        }
        "numbers" => {
            let its: Vec<Vec<String>> = items(s, "items", c).into_iter().take(4).collect();
            let grid = format!(
                r#"<div class="ngrid n{}">{}</div>"#,
                its.len(),
                its.iter()
                    .map(|r| format!(
                        "<div><b>{}</b><span>{}</span></div>",
                        e(g(r, 0), c),
                        e(g(r, 1), c)
                    ))
                    .collect::<String>()
            );
            let hd = opt(!w(s, "title", c).is_empty(), || {
                format!(r#"<div class="hd ctr">{}</div>"#, h2())
            });
            match l {
                "band" => sec(
                    "sec nband",
                    format!(r#"<div class="in">{hd}{grid}</div>"#),
                    &id,
                ),
                "accent" => sec(
                    "sec nacc",
                    format!(r#"<div class="in">{hd}{grid}</div>"#),
                    &id,
                ),
                "split" => sec(
                    "sec",
                    format!(
                        r#"<div class="in"><div class="nsplit"><div>{}</div>{grid}</div></div>"#,
                        h2()
                    ),
                    &id,
                ),
                _ => String::new(),
            }
        }
        "asset" => {
            let ed = edition(s, c);
            let title = w(s, "title", c);
            let cover = |cls: &str| {
                format!(
                    r#"<div class="cover{cls}"><span class="ed">{}</span><b>{}</b><span class="meta">{}</span><span class="mk"></span></div>"#,
                    e(&ed, c),
                    e(title.split(':').next().unwrap_or(&title), c),
                    e(&w(s, "meta", c), c)
                )
            };
            let list = format!(
                r#"<ul class="tk">{}</ul>"#,
                li_items(&lines(&w(s, "items", c)))
            );
            let at = t(s, "title", c, "h2", "at");
            match l {
                "cover" => sec(
                    "asset",
                    format!(
                        r#"<div class="in"><div class="acov">{}<div>{at}{list}{}</div></div></div>"#,
                        cover(" tall"),
                        form_inner(s, c, "form_title", "fields", "button", "note")
                    ),
                    &id,
                ),
                "card" => sec(
                    "asset",
                    format!(
                        r#"<div class="in"><div class="acard"><div class="al">{}<div>{at}{list}</div></div><div class="fcard">{}</div></div></div>"#,
                        cover(""),
                        form_inner(s, c, "form_title", "fields", "button", "note")
                    ),
                    &id,
                ),
                "inline" => sec(
                    "asset",
                    format!(
                        r#"<div class="in"><div class="ainl">{}<div class="at">{at}{}</div>{}</div></div>"#,
                        cover(" mini"),
                        t(s, "meta", c, "div", "muted"),
                        form_inner(s, c, "_", "fields", "button", "note")
                    ),
                    &id,
                ),
                _ => String::new(),
            }
        }
        "faq" => {
            let its = items(s, "items", c);
            let tt = w(s, "title", c);
            let th = format!(
                "<h2{}>{}</h2>",
                if c.editable() {
                    format!(r#" data-k="{}.title""#, esc(&js_str(&s["id"])))
                } else {
                    String::new()
                },
                e(if tt.is_empty() { "Questions" } else { &tt }, c)
            );
            let acc: String = its
                .iter()
                .map(|r| {
                    format!(
                        "<details><summary>{}</summary><p>{}</p></details>",
                        e(g(r, 0), c),
                        e(g(r, 1), c)
                    )
                })
                .collect();
            match l {
                "side" => sec(
                    "sec",
                    format!(
                        r#"<div class="in"><div class="fside"><div>{th}</div><div>{acc}</div></div></div>"#
                    ),
                    &id,
                ),
                "grid" => sec(
                    "sec",
                    format!(
                        r#"<div class="in"><div class="hd ctr">{th}</div><div class="fgrid">{}</div></div>"#,
                        its.iter()
                            .map(|r| format!(
                                "<div><h3>{}</h3><p>{}</p></div>",
                                e(g(r, 0), c),
                                e(g(r, 1), c)
                            ))
                            .collect::<String>()
                    ),
                    &id,
                ),
                _ => String::new(),
            }
        }
        "compare" => {
            let rows = items(s, "rows", c);
            let bn = js_str(&c.brand["name"]);
            let us = esc(if bn.is_empty() { "Us" } else { &bn });
            let tw = w(s, "them", c);
            let them = e(if tw.is_empty() { "The old way" } else { &tw }, c);
            match l {
                "columns" => {
                    let li = |thing: &str, v: &str, mine: bool| {
                        format!(
                            r#"<li><span class="yn {}">{}</span><span>{}{}</span></li>"#,
                            if mine { "y" } else { "n" },
                            if mine { ICK } else { IX },
                            e(thing, c),
                            opt(!v.is_empty() && !yes(v) && !no(v), || format!(
                                ": <b>{}</b>",
                                e(v, c)
                            ))
                        )
                    };
                    sec(
                        "sec",
                        format!(
                            r#"<div class="in"><div class="hd ctr">{}</div><div class="vs"><div class="old"><div class="vh">{them}</div><ul>{}</ul></div><div class="new"><div class="vh">{us}</div><ul>{}</ul></div></div></div>"#,
                            h2(),
                            rows.iter()
                                .map(|r| li(g(r, 0), g(r, 2), false))
                                .collect::<String>(),
                            rows.iter()
                                .map(|r| li(g(r, 0), g(r, 1), true))
                                .collect::<String>()
                        ),
                        &id,
                    )
                }
                "highlight" => {
                    let body: String = rows
                        .iter()
                        .map(|r| {
                            format!(
                                r#"<tr><td>{}</td><td class="us">{}</td><td>{}</td></tr>"#,
                                e(g(r, 0), c),
                                cell(g(r, 1), c),
                                cell(g(r, 2), c)
                            )
                        })
                        .collect();
                    sec(
                        "sec",
                        tpl(
                            X_188,
                            &[("0", &h2()), ("us", &us), ("them", &them), ("1", &body)],
                        ),
                        &id,
                    )
                }
                _ => String::new(),
            }
        }
        "cta" => {
            let (b1, b2) = (w(s, "button", c), w(s, "button2", c));
            let btns = format!(
                r#"<div class="ctas">{}{}</div>"#,
                opt(!b1.is_empty(), || format!(
                    r#"<a class="cta1" href="{}">{}</a>"#,
                    esc(&link(&w(s, "link", c), "#form")),
                    e(&b1, c)
                )),
                opt(!b2.is_empty(), || format!(
                    r#"<a class="cta2" href="{}">{}</a>"#,
                    esc(&link(&w(s, "link2", c), "#")),
                    e(&b2, c)
                ))
            );
            let sub = t(s, "sub", c, "p", "secSub");
            match l {
                "card" => sec(
                    "sec",
                    format!(
                        r#"<div class="in"><div class="ccard">{}{sub}{btns}<i class="r1"></i><i class="r2"></i></div></div>"#,
                        h2()
                    ),
                    "",
                ),
                "split" => sec(
                    "sec",
                    format!(
                        r#"<div class="in"><div class="csplit"><div>{}{sub}</div>{btns}</div></div>"#,
                        h2()
                    ),
                    "",
                ),
                "form" => sec(
                    "sec cform",
                    format!(
                        r#"<div class="in"><div class="cf"><div>{}{sub}</div>{}</div></div>"#,
                        h2(),
                        form_inner(s, c, "_", "fields", "button", "note")
                    ),
                    "",
                ),
                _ => String::new(),
            }
        }
        "problem" => match l {
            "split" => sec(
                "sec",
                format!(
                    r#"<div class="in"><div class="psplit">{}{}</div></div>"#,
                    h2(),
                    t(s, "body", c, "p", "heroSub")
                ),
                "",
            ),
            "callout" => sec(
                "sec",
                format!(
                    r#"<div class="in" style="max-width:920px"><div class="pcall"><span class="pi">!</span><div>{}{}</div></div></div>"#,
                    h2(),
                    t(s, "body", c, "p", "heroSub")
                ),
                "",
            ),
            _ => String::new(),
        },
        "speakers" => {
            if l != "photos" {
                return String::new();
            }
            let sp: Vec<Vec<String>> = items(s, "items", c)
                .into_iter()
                .filter(|r| !g(r, 0).is_empty())
                .collect();
            let cards: String = sp
                .iter()
                .take(4)
                .map(|r| {
                    let (n, role, im) = (g(r, 0), g(r, 1), g(r, 2));
                    let ph = face(n, im, 240, "spi", &strip_hl(n));
                    format!(
                        r#"<div class="spk">{}<h3>{}</h3>{}</div>"#,
                        if ph.is_empty() {
                            format!(r#"<span class="spi spm">{}</span>"#, esc(&initials(n)))
                        } else {
                            ph
                        },
                        e(n, c),
                        opt(!role.is_empty(), || format!("<span>{}</span>", e(role, c)))
                    )
                })
                .collect();
            sec(
                "sec",
                format!(
                    r#"<div class="in"><div class="hd ctr">{}{}</div><div class="spg n{}">{cards}</div></div>"#,
                    t(s, "when", c, "div", "lbl"),
                    h2(),
                    sp.len().min(4)
                ),
                &id,
            )
        }
        "video" => {
            let img = pic(&w(s, "image", c));
            let href = link(&w(s, "link", c), "#");
            let len = w(s, "length", c);
            let inner = if img.is_empty() {
                format!(
                    r#"<div class="vgen"><span class="vb">{}</span><span class="vt">{}</span></div>"#,
                    brand_mark(c),
                    e(&strip_hl(&w(s, "title", c)), c)
                )
            } else {
                img_or(
                    &img,
                    || {
                        photo_img(
                            &img,
                            &PhotoOpts {
                                alt: Some("Play the video"),
                                w: 1200,
                                h: 800,
                                cls: "",
                                sizes: Some("(max-width: 1100px) 100vw, 980px"),
                                first: false,
                            },
                        )
                    },
                    || {
                        format!(
                            r#"<img src="{}" alt="" referrerpolicy="no-referrer">"#,
                            esc(&img)
                        )
                    },
                )
            };
            let frame = format!(
                r#"<a class="vframe" href="{}"{}>{inner}<span class="vshade"></span><span class="play">{PLAY}</span>{}</a>"#,
                esc(&href),
                if href.starts_with("http") {
                    r#" target="_blank" rel="noopener""#
                } else {
                    ""
                },
                opt(!len.is_empty(), || format!(
                    r#"<span class="vlen">{}</span>"#,
                    e(&len, c)
                ))
            );
            if l == "split" {
                let b = w(s, "button", c);
                return sec(
                    "sec",
                    format!(
                        r#"<div class="in"><div class="vsplit"><div>{}{}{}</div>{frame}</div></div>"#,
                        h2(),
                        t(s, "sub", c, "p", "heroSub"),
                        opt(!b.is_empty(), || format!(
                            r#"<a class="cta1" href="{}">{}</a>"#,
                            esc(&href),
                            e(&b, c)
                        ))
                    ),
                    &id,
                );
            }
            sec(
                "sec",
                format!(
                    r#"<div class="in"><div class="hd ctr">{}{}</div><div class="vwide">{frame}</div></div>"#,
                    h2(),
                    t(s, "sub", c, "p", "secSub")
                ),
                &id,
            )
        }
        _ => String::new(),
    }
}

pub(crate) const X_66: &str = r#"<path d="M12 .5a11.5 11.5 0 00-3.6 22.4c.6.1.8-.3.8-.6v-2c-3.2.7-3.9-1.5-3.9-1.5-.5-1.3-1.3-1.7-1.3-1.7-1-.7.1-.7.1-.7 1.2.1 1.8 1.2 1.8 1.2 1 1.8 2.8 1.3 3.5 1 .1-.8.4-1.3.7-1.6-2.6-.3-5.3-1.3-5.3-5.7 0-1.3.5-2.3 1.2-3.1-.1-.3-.5-1.5.1-3.2 0 0 1-.3 3.2 1.2a11 11 0 015.8 0C17.3 4 18.3 4.3 18.3 4.3c.6 1.7.2 2.9.1 3.2.8.8 1.2 1.8 1.2 3.1 0 4.4-2.7 5.4-5.3 5.7.4.4.8 1.1.8 2.2v3.3c0 .3.2.7.8.6A11.5 11.5 0 0012 .5z"/>"#;

pub(crate) const X_188: &str = r#"<div class="in"><div class="hd ctr">⟦0⟧</div><div class="hlt"><table><thead><tr><th><span style="position:absolute;width:1px;height:1px;overflow:hidden;clip:rect(0 0 0 0)">Feature</span></th><th class="us"><span>⟦us⟧</span></th><th>⟦them⟧</th></tr></thead><tbody>⟦1⟧</tbody></table></div></div>"#;
