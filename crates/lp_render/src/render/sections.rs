//! Each section kind's default drawing (top bar, hero, case study, ebook, and the simple kinds); a non-default layout
//! goes to ./layouts (Node `lib/lp-render/sections.ts`).

use super::form::{form_inner, form_sec};
use super::helpers::{esc, https_url, initials, js_slice, js_str, js_trim, lines, link, tint, tpl};
use super::layouts::{HeroBits, hero_layout, layout_block};
use super::marks::{brand_mark, company_mark, logo_imgs};
use super::pictures::{app_shot, avatar_of, g, illo, wordmark};
use super::text::{e, items, t, ts, w, wrap};
use super::types::Ctx;
use crate::layouts::{default_layout, layout_of};
use crate::looks::{PhotoOpts, mock_kind, photo_img, pic};
use crate::tags::strip_hl;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

fn nav_word(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "video" => "Video",
        "pricing" => "Pricing",
        "hero" => "Overview",
        "benefits" => "Why us",
        "steps" => "How it works",
        "case" => "Customer story",
        "numbers" => "Results",
        "asset" => "Playbook",
        "takeaways" => "What’s inside",
        "speakers" => "Speakers",
        "compare" => "Compare",
        "faq" => "Questions",
        "form" => "Get started",
        "calendar" => "Book a time",
        _ => return None,
    })
}
static COLON_DOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[:·]").expect("re"));
static THE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^The\s+").expect("re"));

pub fn kind(s: &Value) -> String {
    js_str(&s["kind"])
}
fn sid(s: &Value) -> String {
    format!(r#" id="{}""#, esc(&js_str(&s["id"])))
}

pub fn nav(s: &Value, c: &Ctx, auto: bool) -> String {
    let own: Vec<Vec<String>> = items(s, "links", c)
        .into_iter()
        .filter(|r| !g(r, 0).is_empty())
        .collect();
    let links: Vec<(String, String)> = if !own.is_empty() {
        own.iter()
            .map(|r| (g(r, 0).to_string(), link(g(r, 1), "#")))
            .collect()
    } else {
        c.sections
            .iter()
            .filter(|x| nav_word(&kind(x)).is_some() && x["kind"] != "form")
            .take(4)
            .map(|x| {
                let k = kind(x);
                let label = if k == "asset" {
                    let t0 = strip_hl(&w(x, "title", c));
                    let first = COLON_DOT.split(&t0).next().unwrap_or("").to_string();
                    let first = THE.replace(&first, "").into_owned();
                    let last = first.split(' ').next_back().unwrap_or("").to_string();
                    if last.is_empty() {
                        "Playbook".to_string()
                    } else {
                        last
                    }
                } else {
                    nav_word(&k).unwrap_or("").to_string()
                };
                (label, format!("#{}", js_str(&x["id"])))
            })
            .collect()
    };
    let first_btn = c.sections.iter().find(|x| x["kind"] == "hero");
    let btn = if auto {
        first_btn.map_or(String::new(), |f| w(f, "button", c))
    } else {
        w(s, "button", c)
    };
    let href = if auto {
        link(
            &first_btn.map_or(String::new(), |f| js_str(&f["f"]["link"])),
            "#form",
        )
    } else {
        link(&w(s, "link", c), "#form")
    };
    let l = if auto { "pills" } else { layout_of(s) };
    let anchors = || {
        links
            .iter()
            .map(|(l, h)| format!(r#"<a href="{}">{}</a>"#, esc(h), e(l, c)))
            .collect::<String>()
    };
    let ln = if l == "simple" || links.len() < 2 {
        String::new()
    } else if l == "links" {
        format!(r#"<nav class="nlinks">{}</nav>"#, anchors())
    } else {
        format!(r#"<nav class="pills">{}</nav>"#, anchors())
    };
    let ntc = if l == "notice" && !w(s, "notice", c).is_empty() {
        format!(
            r#"<div class="ntc">{}<a href="{}">{} →</a></div>"#,
            ts(s, "notice", c),
            esc(&href),
            if btn.is_empty() {
                "Learn more".to_string()
            } else {
                e(&btn, c)
            }
        )
    } else {
        String::new()
    };
    let cta = if btn.is_empty() {
        String::new()
    } else {
        format!(
            r#"<a class="navcta" href="{}">{}</a>"#,
            esc(&href),
            e(&if auto { strip_hl(&btn) } else { btn.clone() }, c)
        )
    };
    let inner = format!(r#"{ntc}<div class="in">{}{ln}{cta}</div>"#, brand_mark(c));
    if auto {
        format!(r#"<header class="nav" data-kind="nav">{inner}</header>"#)
    } else {
        wrap(s, c, "nav", &inner, "", None)
    }
}
static WS_END: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s$").expect("re"));
static TONE_T: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(ok|warn|risk|info)$").expect("re"));
static TONE_RISK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)risk|missing|penalty").expect("re"));
static TONE_OK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)clean|saved|audit|ok|done|approved").expect("re"));

fn hero(s: &Value, c: &Ctx) -> String {
    let a = &c.o["account"];
    let has_a = a.is_object();
    let accent = c.accent.as_str();
    let illo_key = js_trim(&strip_hl(&w(s, "illo", c))).to_lowercase();
    let il = illo(
        &illo_key,
        &tint(accent, 0.28, None),
        &tint(accent, 0.16, None),
    )
    .unwrap_or_default();
    let bname = js_str(&c.brand["name"]);
    let co = if has_a {
        let mine = if https_url(&js_str(&c.brand["logoUrl"])).is_empty() {
            format!(
                r#"<i style="background:var(--bm)">{}</i>"#,
                esc(&js_slice(&initials(&bname), 0, Some(1)))
            )
        } else {
            logo_imgs(&c.brand, "")
        };
        format!(
            r#"<div class="cobrand"><span class="colog">{mine}{}</span><span class="x">×</span><span class="colog">{}{}</span></div>"#,
            esc(&bname),
            company_mark(c, false),
            esc(&js_str(&a["name"]))
        )
    } else {
        String::new()
    };
    let hl = w(s, "accent", c);
    let headline = w(s, "headline", c);
    let id = esc(&js_str(&s["id"]));
    let ed = c.editable();
    let h1 = format!(
        "<h1{}>{}{}</h1>",
        if ed {
            format!(r#" data-k="{id}.headline""#)
        } else {
            String::new()
        },
        e(&headline, c),
        if hl.is_empty() {
            String::new()
        } else {
            format!(
                r#"{}<span class="hl"{}>{}</span>"#,
                if WS_END.is_match(&headline) || headline.is_empty() {
                    ""
                } else {
                    " "
                },
                if ed {
                    format!(r#" data-k="{id}.accent""#)
                } else {
                    String::new()
                },
                e(&hl, c)
            )
        }
    );
    let (b1, b2) = (w(s, "button", c), w(s, "button2", c));
    let ctas = if b1.is_empty() && b2.is_empty() {
        String::new()
    } else {
        format!(
            r#"<div class="ctas">{}{}</div>"#,
            if b1.is_empty() {
                String::new()
            } else {
                format!(
                    r#"<a class="cta1" href="{}">{}</a>"#,
                    esc(&link(&w(s, "link", c), "#form")),
                    e(&b1, c)
                )
            },
            if b2.is_empty() {
                String::new()
            } else {
                format!(
                    r#"<a class="cta2" href="{}">{}</a>"#,
                    esc(&link(&w(s, "link2", c), "#")),
                    e(&b2, c)
                )
            }
        )
    };
    let img = pic(&w(s, "image", c));
    let kpis: Vec<Vec<String>> = items(s, "kpis", c).into_iter().take(3).collect();
    let rows: Vec<Vec<String>> = items(s, "rows", c).into_iter().take(4).collect();
    let ics = [
        accent.to_string(),
        tint(accent, 0.75, Some("#000000")),
        tint(accent, 0.6, Some("#0f172a")),
    ];
    let right = if !img.is_empty() {
        if img.starts_with('/') {
            photo_img(
                &img,
                &PhotoOpts {
                    alt: None,
                    w: 1200,
                    h: 800,
                    cls: "himg",
                    sizes: Some("(max-width: 720px) 100vw, 520px"),
                    first: true,
                },
            )
        } else {
            format!(
                r#"<img class="himg" src="{}" alt="" referrerpolicy="no-referrer">"#,
                esc(&img)
            )
        }
    } else if !mock_kind(&w(s, "mock", c)).is_empty() {
        app_shot(s, c, false)
    } else if !kpis.is_empty() || !rows.is_empty() || !w(s, "shot_title", c).is_empty() {
        let kp = if kpis.is_empty() {
            String::new()
        } else {
            format!(
                r#"<div class="kpis">{}</div>"#,
                kpis.iter()
                    .map(|r| format!(
                        r#"<div class="kpi"><b>{}</b><span>{}</span></div>"#,
                        e(g(r, 0), c),
                        e(g(r, 1), c)
                    ))
                    .collect::<String>()
            )
        };
        let rw: String = rows
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let (t0, d, fl, tone) = (g(r, 0), g(r, 1), g(r, 2), g(r, 3));
                let cls = if TONE_T.is_match(tone) {
                    tone.to_string()
                } else if TONE_RISK.is_match(fl) {
                    "risk".into()
                } else if TONE_OK.is_match(fl) {
                    "ok".into()
                } else {
                    "warn".into()
                };
                format!(
                    r#"<div class="rw"><span class="ic" style="background:{}">{}</span><div><div>{}</div>{}</div>{}</div>"#,
                    ics[i % 3],
                    esc(&js_slice(&initials(&strip_hl(t0)), 0, Some(1))),
                    e(t0, c),
                    if d.is_empty() { String::new() } else { format!(r#"<div class="s">{}</div>"#, e(d, c)) },
                    if fl.is_empty() { String::new() } else { format!(r#"<span class="flag f-{cls}">{}</span>"#, e(fl, c)) }
                )
            })
            .collect();
        format!(
            r#"<div class="pshot" data-name="Product shot"><div class="top"><span class="dot3"><i></i><i></i><i></i></span><span class="ttl">{}{}</span></div>{kp}<div class="rows">{rw}</div></div>"#,
            if has_a {
                company_mark(c, true)
            } else {
                String::new()
            },
            ts(s, "shot_title", c)
        )
    } else {
        let sk: String = [80, 65, 72].iter().map(|wd| format!(r#"<div class="rw"><span class="ic" style="background:{}"></span><span class="sk" style="width:{wd}%"></span><span class="sk" style="width:44px"></span></div>"#, tint(accent, 0.5, None))).collect();
        tpl(X_47, &[("0", &sk)])
    };
    let l = layout_of(s);
    if l == "split" {
        return wrap(
            s,
            c,
            "hero",
            &format!(
                r#"<div class="heroBg">{il}</div><div class="in"><div>{co}{}{h1}{}{ctas}{}</div>{right}</div>"#,
                t(s, "eyebrow", c, "div", "eyebrow"),
                t(s, "sub", c, "p", "heroSub"),
                t(s, "note", c, "div", "prep")
            ),
            &format!(r#" id="{id}""#),
            None,
        );
    }
    hero_layout(
        l,
        s,
        c,
        &HeroBits {
            co,
            h1,
            ctas,
            shot: right,
            illo_key,
            kpis,
        },
    )
}

fn case_study(s: &Value, c: &Ctx) -> String {
    let mut stats: Vec<Vec<String>> = items(s, "stats", c).into_iter().take(4).collect();
    if stats.is_empty() && !w(s, "metric", c).is_empty() {
        stats = vec![vec![w(s, "metric", c), w(s, "label", c)]];
    }
    let q = w(s, "quote", c);
    let who = w(s, "who", c);
    let parts: Vec<String> = strip_hl(&who)
        .split('·')
        .map(|x| js_trim(x).to_string())
        .collect();
    let (nm, role) = (parts[0].clone(), &parts[1..]);
    let quote = if q.is_empty() {
        String::new()
    } else {
        format!(
            r#"<div class="quote"><span class="av">{}</span><div><p>“{}”</p>{}</div></div>"#,
            esc(&avatar_of(&who)),
            e(&q, c),
            if who.is_empty() {
                String::new()
            } else {
                format!(
                    "<small><b>{}</b>{}</small>",
                    esc(&nm),
                    if role.is_empty() {
                        String::new()
                    } else {
                        format!(" · {}", esc(&role.join(" · ")))
                    }
                )
            }
        )
    };
    let right = if stats.is_empty() {
        "<div></div>".to_string()
    } else {
        let n = stats.len();
        format!(
            r#"<div class="steps4">{}</div>"#,
            stats
                .iter()
                .enumerate()
                .map(|(i, r)| format!(r#"<div class="stepc{}"><span class="n">{:02}</span><b>{}</b><span>{}</span></div>"#, if i == n - 1 { " win" } else { "" }, i + 1, e(g(r, 0), c), e(g(r, 1), c)))
                .collect::<String>()
        )
    };
    wrap(
        s,
        c,
        "case",
        &format!(
            r#"<div class="in"><div class="casep"><div>{}{}{}{quote}</div>{right}</div></div>"#,
            t(s, "label", c, "div", "lbl"),
            t(s, "title", c, "h2", ""),
            t(s, "body", c, "p", "body")
        ),
        &sid(s),
        None,
    )
}
/// The edition name for an ebook: the field, else the version's, else "<brand> playbook".
pub(crate) fn edition(s: &Value, c: &Ctx) -> String {
    let ed = w(s, "edition", c);
    if !ed.is_empty() {
        return ed;
    }
    let v = js_str(&c.o["version"]["edition"]);
    if !v.is_empty() {
        return v;
    }
    format!("{} playbook", js_str(&c.brand["name"]))
}
fn asset(s: &Value, c: &Ctx) -> String {
    let ed = edition(s, c);
    let title = w(s, "title", c);
    wrap(
        s,
        c,
        "asset",
        &format!(
            "<div class=\"in\"><div class=\"assetp\"><div class=\"cover\"><span class=\"ed\">{}</span><b>{}</b><span class=\"meta\">{}</span><span class=\"mk\"></span></div>\n<div>{}<ul>{}</ul></div>{}</div></div>",
            e(&ed, c),
            e(title.split(':').next().unwrap_or(&title), c),
            e(&w(s, "meta", c), c),
            t(s, "title", c, "h2", "at"),
            lines(&w(s, "items", c))
                .iter()
                .map(|x| format!("<li>{}</li>", e(x, c)))
                .collect::<String>(),
            form_inner(s, c, "form_title", "fields", "button", "note")
        ),
        &sid(s),
        None,
    )
}

pub fn block(s: &Value, c: &Ctx) -> String {
    let h2 = |k: &str| t(s, k, c, "h2", "");
    let l = layout_of(s);
    let k = kind(s);
    if l != default_layout(&k) || k == "video" || k == "footer" || k == "pricing" {
        let x = layout_block(l, s, c);
        if !x.is_empty() {
            return x;
        }
    }
    let id = sid(s);
    match k.as_str() {
        "nav" => nav(s, c, false),
        "hero" => hero(s, c),
        "logos" => {
            let own = c.o["account"]["name"].as_str().map(str::to_lowercase).filter(|x| !x.is_empty());
            let names: String = lines(&w(s, "names", c))
                .iter()
                .filter(|n| own.as_ref().is_none_or(|o| strip_hl(n).to_lowercase() != *o))
                .map(|n| {
                    let u = https_url(n);
                    if u.is_empty() { format!(r#"<span class="wm">{}</span>"#, wordmark(n, c)) } else { format!(r#"<span class="wm"><img src="{}" alt="" referrerpolicy="no-referrer"></span>"#, esc(&u)) }
                })
                .collect();
            wrap(s, c, "logos", &format!(r#"<div class="in">{}<div class="row">{names}</div></div>"#, t(s, "title", c, "div", "t")), "", None)
        }
        "case" => case_study(s, c),
        "asset" => asset(s, c),
        "problem" => wrap(s, c, "sec", &format!(r#"<div class="in" style="max-width:860px">{}{}</div>"#, h2("title"), t(s, "body", c, "p", "heroSub")), "", None),
        "benefits" | "steps" => wrap(
            s,
            c,
            "sec",
            &format!(
                r#"<div class="in">{}{}<div class="cards">{}</div></div>"#,
                h2("title"),
                t(s, "sub", c, "p", "secSub"),
                items(s, "items", c)
                    .iter()
                    .enumerate()
                    .map(|(i, r)| format!(
                        r#"<div class="card"><span class="num">{}</span><h3>{}</h3>{}</div>"#,
                        if k == "steps" { (i + 1).to_string() } else { "✓".into() },
                        e(g(r, 0), c),
                        if g(r, 1).is_empty() { String::new() } else { format!("<p>{}</p>", e(g(r, 1), c)) }
                    ))
                    .collect::<String>()
            ),
            &id,
            None,
        ),
        "numbers" => wrap(
            s,
            c,
            "sec soft",
            &format!(r#"<div class="in">{}<div class="cards">{}</div></div>"#, h2("title"), items(s, "items", c).iter().map(|r| format!(r#"<div class="card"><div class="big">{}</div><p>{}</p></div>"#, e(g(r, 0), c), e(g(r, 1), c))).collect::<String>()),
            &id,
            None,
        ),
        "quote" => {
            let who = w(s, "who", c);
            wrap(
                s,
                c,
                "sec",
                &format!(
                    r#"<div class="in"><div class="qbig"><blockquote>“{}”</blockquote>{}</div></div>"#,
                    e(&w(s, "quote", c), c),
                    if who.is_empty() { String::new() } else { format!(r#"<div class="who"><span class="av">{}</span>{}</div>"#, esc(&avatar_of(&who)), e(&who, c)) }
                ),
                "",
                None,
            )
        }
        "compare" => {
            let bn = js_str(&c.brand["name"]);
            wrap(
                s,
                c,
                "sec",
                &format!(
                    r#"<div class="in">{}<table><thead><tr><th></th><th>{}</th><th>{}</th></tr></thead><tbody>{}</tbody></table></div>"#,
                    h2("title"),
                    esc(if bn.is_empty() { "Us" } else { &bn }),
                    e(&w(s, "them", c), c),
                    items(s, "rows", c).iter().map(|r| format!(r#"<tr><td>{}</td><td class="us">{}</td><td>{}</td></tr>"#, e(g(r, 0), c), e(g(r, 1), c), e(g(r, 2), c))).collect::<String>()
                ),
                &id,
                None,
            )
        }
        "speakers" => wrap(
            s,
            c,
            "sec",
            &format!(
                r#"<div class="in">{}{}<div class="cards" style="margin-top:16px">{}</div></div>"#,
                h2("title"),
                t(s, "when", c, "div", "lbl"),
                items(s, "items", c)
                    .iter()
                    .map(|r| format!(r#"<div class="card" style="grid-template-columns:44px 1fr;align-items:center"><span class="av">{}</span><div><h3>{}</h3><p>{}</p></div></div>"#, esc(&initials(g(r, 0))), e(g(r, 0), c), e(g(r, 1), c)))
                    .collect::<String>()
            ),
            &id,
            None,
        ),
        "takeaways" => wrap(
            s,
            c,
            "sec",
            &format!(r#"<div class="in" style="max-width:860px">{}<ul class="tk">{}</ul></div>"#, h2("title"), lines(&w(s, "items", c)).iter().map(|x| format!("<li>{}</li>", e(x, c))).collect::<String>()),
            &id,
            None,
        ),
        "form" => form_sec(s, c, None),
        "calendar" => {
            let who = w(s, "who", c);
            let lk = w(s, "link", c);
            let b = w(s, "button", c);
            wrap(
                s,
                c,
                "sec soft",
                &format!(
                    r#"<div class="in" style="text-align:center">{}{}{}</div>"#,
                    h2("title"),
                    if who.is_empty() { String::new() } else { format!(r#"<p class="muted">You’ll meet {}.</p>"#, e(&who, c)) },
                    if lk.is_empty() {
                        r#"<div class="note2">[Add your booking link]</div>"#.to_string()
                    } else {
                        format!(r#"<a class="cta1" href="{}" rel="noopener">{}</a>"#, esc(&link(&lk, "#")), e(if b.is_empty() { "Book a time" } else { &b }, c))
                    }
                ),
                r#" id="book""#,
                None,
            )
        }
        "tour" => {
            let lk = w(s, "link", c);
            let b = w(s, "button", c);
            wrap(
                s,
                c,
                "sec soft",
                &format!(
                    r#"<div class="in" style="text-align:center">{}{}</div>"#,
                    h2("title"),
                    if lk.is_empty() {
                        r#"<div class="note2">[Add your product tour link]</div>"#.to_string()
                    } else {
                        format!(r#"<a class="cta1" href="{}" rel="noopener">{}</a>"#, esc(&link(&lk, "#")), e(if b.is_empty() { "Open the tour" } else { &b }, c))
                    }
                ),
                r#" id="tour""#,
                None,
            )
        }
        "cta" => {
            let b = w(s, "button", c);
            wrap(
                s,
                c,
                "foot",
                &format!(r#"<div class="in">{}{}</div>"#, h2("title"), if b.is_empty() { String::new() } else { format!(r#"<a class="cta1" href="{}">{}</a>"#, esc(&link(&w(s, "link", c), "#form")), e(&b, c)) }),
                "",
                None,
            )
        }
        "faq" => {
            let tt = w(s, "title", c);
            wrap(
                s,
                c,
                "sec",
                &format!(
                    r#"<div class="in" style="max-width:860px"><h2{}>{}</h2>{}</div>"#,
                    if c.editable() { format!(r#" data-k="{}.title""#, esc(&js_str(&s["id"]))) } else { String::new() },
                    e(if tt.is_empty() { "Questions" } else { &tt }, c),
                    items(s, "items", c).iter().map(|r| format!("<details><summary>{}</summary><p>{}</p></details>", e(g(r, 0), c), e(g(r, 1), c))).collect::<String>()
                ),
                &id,
                None,
            )
        }
        _ => String::new(),
    }
}
/// The auto top bar's stand-in section.
pub(crate) fn auto_nav_section() -> Value {
    json!({ "id": "_nav", "kind": "nav", "f": {} })
}

pub(crate) const X_47: &str = r#"<div class="pshot" aria-hidden="true"><div class="top"><span class="dot3"><i></i><i></i><i></i></span><span class="sk" style="width:40%"></span></div><div class="kpis"><div class="kpi"><span class="sk" style="width:60%;height:16px"></span></div><div class="kpi"><span class="sk" style="width:50%;height:16px"></span></div><div class="kpi"><span class="sk" style="width:55%;height:16px"></span></div></div><div class="rows">⟦0⟧</div></div>"#;
