//! The page (fragment + CSS + fonts), the full HTML document, and a resolved page as a document (hosted pages,
//! previews) (Node `lib/lp-render/page.ts`).

use super::css::{font_href_of, lp_css};
use super::form::form_sec;
use super::helpers::{
    accent_of, brand_accent, contrast, encode_uri_component, esc, hex, https_url, initials, js_num,
    js_round, js_slice, js_str, js_trim, json_str, tpl, truthy,
};
use super::sections::{auto_nav_section, block, nav};
use super::types::Ctx;
use crate::beacon::beacon_script;
use crate::layouts::layout_of;
use crate::looks::{bg_of, look_of, mock_kind, serif_of};
use crate::seo::{faq_pairs, json_ld_for, seo_head, shows_on_google};
use crate::tags::{fill_tags, strip_hl};
use crate::themes::{brand_colors, theme_of};
use serde_json::{Map, Value, json};

/// What `render_lp` makes: the page fragment, its CSS and the Google Fonts URL.
pub struct Rendered {
    pub html: String,
    pub css: String,
    pub font_href: String,
}
fn year() -> i32 {
    use chrono::Datelike;
    chrono::Local::now().year()
}

/// The page: `{html, css, fontHref}` (`o` is RenderOpts).
pub fn render_lp(sections: &Value, brand: &Value, o: &Value) -> Value {
    let r = render_parts(sections, brand, o);
    json!({ "html": r.html, "css": r.css, "fontHref": r.font_href })
}
pub fn render_parts(sections: &Value, brand0: &Value, o: &Value) -> Rendered {
    let all: Vec<&Value> = sections
        .as_array()
        .map(|a| a.iter().collect())
        .unwrap_or_default();
    let show_hidden = truthy(&o["showHidden"]);
    let hero_t = all
        .iter()
        .find(|x| x["kind"] == "hero" && (!truthy(&x["hidden"]) || show_hidden));
    let th = theme_of(hero_t.and_then(|h| h["f"]["theme"].as_str()));
    let own = th.is_some() && !brand_colors(hero_t.and_then(|h| h["f"]["colors"].as_str()));
    let brand = match th {
        Some(t) => {
            let mut b = brand0.clone();
            if let Some(m) = b.as_object_mut() {
                m.insert("fonts".into(), json!({ "head": t.head, "body": t.body }));
            }
            b
        }
        None => brand0.clone(),
    };
    let version = if o["version"].is_object() {
        Some(&o["version"])
    } else {
        None
    };
    let accent = match th {
        Some(t) if own && !truthy(&o["version"]["accent"]) => {
            hex(Some(t.accent), &brand_accent(brand0))
        }
        _ => accent_of(brand0, version),
    };
    let c = Ctx {
        o,
        brand,
        accent: accent.clone(),
        sections: all
            .iter()
            .copied()
            .filter(|s| !truthy(&s["hidden"]) || show_hidden)
            .collect(),
    };
    let (mut out, mut head, mut foot): (Vec<String>, Vec<String>, Vec<String>) =
        (vec![], vec![], vec![]);
    if c.sections.first().is_none_or(|s| s["kind"] != "nav") {
        head.push(nav(&auto_nav_section(), &c, true));
    }
    let mut i = 0;
    while i < c.sections.len() {
        let s = c.sections[i];
        let nx = c.sections.get(i + 1);
        if s["kind"] == "takeaways"
            && let Some(nx) = nx.filter(|n| n["kind"] == "form")
        {
            out.push(form_sec(nx, &c, Some(s)));
            i += 2;
            continue;
        }
        let b = block(s, &c);
        if s["kind"] == "nav" && i == 0 {
            head.push(b);
        } else if s["kind"] == "footer" {
            foot.push(b);
        } else {
            out.push(b);
        }
        i += 1;
    }
    let bname = js_str(&c.brand["name"]);
    if !c
        .sections
        .iter()
        .any(|s| s["kind"] == "cta" || s["kind"] == "footer")
    {
        foot.push(format!(
            r#"<footer class="pfoot"><div class="in">© {} {}</div></footer>"#,
            year(),
            esc(&bname)
        ));
    }
    let vc = match &o["version"]["color"] {
        Value::Null => (if o["account"].is_null() {
            "#8a8a99"
        } else {
            "#7c3aed"
        })
        .to_string(),
        v => js_str(v),
    };
    let hero0 = c.sections.iter().find(|x| x["kind"] == "hero");
    let look = look_of(&hero0.map_or(String::new(), |h| js_str(&h["f"]["look"])));
    let mut polish: Vec<String> = vec![];
    if !look.is_empty() {
        polish.push(format!("look:{look}"));
    }
    for x in &c.sections {
        let b = bg_of(&js_str(&x["f"]["bg"]));
        if !b.is_empty() {
            polish.push(format!("bg:{b}"));
        }
    }
    for x in &c.sections {
        if x["kind"] == "hero" {
            let m = mock_kind(&js_str(&x["f"]["mock"]));
            if !m.is_empty() && m != "dashboard" {
                polish.push(format!("mock:{m}"));
            }
        }
    }
    if let Some(t) = th {
        polish.push(format!(
            "theme:{}{}",
            t.key,
            if own { "" } else { ":brand" }
        ));
    }
    let bm = match th {
        Some(t) if own => {
            if contrast("#ffffff", &accent) >= 3.0 {
                accent.clone()
            } else {
                t.band.to_string()
            }
        }
        _ => String::new(),
    };
    let hc = match th {
        Some(t) if t.hero == "solid" => {
            if own {
                t.hero_color.unwrap_or("").to_string()
            } else {
                accent.clone()
            }
        }
        _ => String::new(),
    };
    let dk = if th.is_some_and(|t| t.dark) {
        " lpdk"
    } else if !hc.is_empty() && contrast("#ffffff", &hc) > contrast("#12121a", &hc) {
        " lpdkt"
    } else {
        ""
    };
    let vid = match &o["version"]["id"] {
        Value::Null => "base".to_string(),
        v => js_str(v),
    };
    let html = format!(
        r#"<div class="lpw"><div class="lp{}{}{dk}{}" data-v="{}" style="--vc:{}{}">{}<main>{}</main>{}</div></div>"#,
        if look.is_empty() {
            String::new()
        } else {
            format!(" k-{look}")
        },
        th.map_or(String::new(), |t| format!(" t-{}", t.key)),
        if truthy(&o["showChanges"]) {
            " showchg"
        } else {
            ""
        },
        esc(&vid),
        hex(Some(&vc), "#7c3aed"),
        if bm.is_empty() {
            String::new()
        } else {
            format!(";--bm:{bm}")
        },
        head.join(""),
        out.join(""),
        foot.join("")
    );
    let mut keys: Vec<String> = c
        .sections
        .iter()
        .map(|s| format!("{}:{}", js_str(&s["kind"]), layout_of(s)))
        .collect();
    keys.extend(polish);
    let css = lp_css(&c.brand, Some(&accent), Some(&keys), None);
    let font_href = font_href_of(&c.brand, serif_of(look), th.is_some_and(|t| t.italic));
    Rendered {
        html,
        css,
        font_href,
    }
}

/// A few seconds in, if the tab is still open: ask who the visitor's company is and swap that account's version in.
/// `r`: `{url, after}`.
pub fn recognize_script(r: &Value) -> String {
    let after = r["after"].as_f64().unwrap_or(f64::NAN);
    let ms = js_round(after).clamp(2.0, 30.0) * 1000.0;
    let ms = if after.is_nan() {
        "NaN".to_string()
    } else {
        js_num(ms)
    };
    let url = if r["url"].is_string() {
        json_str(&js_str(&r["url"]))
    } else {
        "undefined".into()
    };
    tpl(X_51, &[("0", &url), ("ms", &ms)])
}

/// The full HTML document (`o` is DocOpts).
pub fn render_document(sections: &Value, brand: &Value, o: &Value) -> String {
    let r = render_parts(sections, brand, o);
    let mut beacon = if o["beacon"].is_object() {
        beacon_script(&o["beacon"])
    } else {
        String::new()
    };
    if o["recognize"].is_object() {
        beacon.push_str(&recognize_script(&o["recognize"]));
    }
    let head = match &o["head"] {
        Value::String(h) => h.clone(),
        _ => format!(
            "{}{}",
            if truthy(&o["noindex"]) {
                r#"<meta name="robots" content="noindex,nofollow">"#
            } else {
                ""
            },
            if truthy(&o["canonical"]) {
                format!(
                    r#"<link rel="canonical" href="{}">"#,
                    esc(&js_str(&o["canonical"]))
                )
            } else {
                String::new()
            }
        ),
    };
    let logo = https_url(&js_str(&brand["logoUrl"]));
    let icon = if logo.is_empty() {
        let bn = js_str(&brand["name"]);
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect width="32" height="32" rx="8" fill="{}"/><text x="16" y="22" font-family="Arial" font-size="18" font-weight="700" fill="#fff" text-anchor="middle">{}</text></svg>"##,
            brand_accent(brand),
            js_slice(&initials(if bn.is_empty() { "•" } else { &bn }), 0, Some(1))
        );
        format!("data:image/svg+xml,{}", encode_uri_component(&svg))
    } else {
        logo
    };
    tpl(
        X_58,
        &[
            ("0", &esc(&strip_hl(&js_str(&o["title"])))),
            ("1", &esc(&strip_hl(&js_str(&o["description"])))),
            ("2", &head),
            ("3", &esc(&icon)),
            ("4", &esc(&r.font_href)),
            ("5", &esc(&r.font_href)),
            ("6", &esc(&r.font_href)),
            ("r.css", &r.css),
            (
                "7",
                &if truthy(&o["previewBar"]) {
                    format!(
                        r#"<div class="pvbar">{}</div>"#,
                        esc(&js_str(&o["previewBar"]))
                    )
                } else {
                    String::new()
                },
            ),
            ("r.html", &r.html),
            (
                "8",
                &if truthy(&o["tagSrc"]) {
                    format!(
                        r#"<script async src="{}"></script>"#,
                        esc(&js_str(&o["tagSrc"]))
                    )
                } else {
                    String::new()
                },
            ),
            ("beacon", &beacon),
        ],
    )
}

/// The full HTML for what resolve() picked: version accent and edition, the company's co-brand, tags filled. Company
/// pages, tag-filled pages and previews are noindex. `page`: `{id, sections, parts, seo:{title, description, google?}}`;
/// `r`: lp-versions Resolved; `o`: `{form, tagSrc?, previewBar?, beacon?, highlight?, ai?, canonical?, web?, recognize?}`.
pub fn page_document(page: &Value, r: &Value, brand: &Value, o: &Value) -> String {
    let sections = &r["sections"];
    let hero = sections
        .as_array()
        .and_then(|a| a.iter().find(|s| s["kind"] == "hero"));
    let tags = if r["tags"].is_object() {
        Some(&r["tags"])
    } else {
        None
    };
    let company = r["kind"] == "company";
    let personal = company || truthy(&r["tags"]);
    let fill_t = |t: &str| fill_tags(t, tags, false).text;
    let seo_title = fill_t(&js_str(&page["seo"]["title"]));
    let title = match hero {
        Some(h) if personal => {
            let parts: Vec<String> = [&h["f"]["headline"], &h["f"]["accent"]]
                .iter()
                .filter(|x| truthy(x))
                .map(|x| fill_t(&js_str(x)))
                .collect();
            let t = js_trim(&parts.join(" ")).to_string();
            if t.is_empty() { seo_title } else { t }
        }
        _ => seo_title,
    };
    let acc = if company && truthy(&r["account"]) {
        let a = &r["account"];
        let mut m = Map::new();
        m.insert("name".into(), a["name"].clone());
        if !a["domain"].is_null() {
            m.insert("domain".into(), a["domain"].clone());
        }
        let logo = &a["tags"]["company.logo"];
        if !logo.is_null() {
            m.insert("logo".into(), logo.clone());
        }
        Value::Object(m)
    } else {
        Value::Null
    };
    let description = fill_t(&js_str(&page["seo"]["description"]));
    let preview = truthy(&o["previewBar"]);
    let w = &o["web"];
    let mut doc = Map::new();
    doc.insert("title".into(), json!(title));
    doc.insert("description".into(), json!(description));
    doc.insert("noindex".into(), json!(personal || preview));
    for k in ["tagSrc", "previewBar", "beacon", "canonical"] {
        if !o[k].is_null() {
            doc.insert(k.into(), o[k].clone());
        }
    }
    if w.is_object() {
        let site = &w["site"];
        let image = &w["image"];
        let json_ld = if preview {
            Value::Null
        } else {
            let filled: Vec<Value> = sections
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|s| {
                            if s["kind"] == "faq" {
                                let mut s2 = s.clone();
                                s2["f"]["items"] = json!(fill_t(&js_str(&s["f"]["items"])));
                                s2
                            } else {
                                s.clone()
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            let mut j = Map::new();
            j.insert("url".into(), w["url"].clone());
            j.insert("title".into(), json!(title));
            j.insert("description".into(), json!(description));
            j.insert("brand".into(), brand.clone());
            j.insert("site".into(), site.clone());
            if !image["url"].is_null() {
                j.insert("image".into(), image["url"].clone());
            }
            if !w["updatedAt"].is_null() {
                j.insert("updatedAt".into(), w["updatedAt"].clone());
            }
            j.insert("faq".into(), faq_pairs(&Value::Array(filled)));
            json_ld_for(&Value::Object(j))
        };
        let index = shows_on_google(
            &json!({ "google": page["seo"]["google"], "onSite": truthy(site), "personal": personal, "preview": preview }),
        );
        let mut h = Map::new();
        h.insert("index".into(), json!(index));
        h.insert("canonical".into(), w["url"].clone());
        h.insert("title".into(), json!(title));
        h.insert("description".into(), json!(description));
        h.insert("siteName".into(), brand["name"].clone());
        if !personal {
            h.insert("url".into(), w["url"].clone());
        }
        h.insert("image".into(), image.clone());
        h.insert("jsonLd".into(), json_ld);
        doc.insert("head".into(), json!(seo_head(&Value::Object(h))));
    }
    if !(company || preview) && !o["recognize"].is_null() {
        doc.insert("recognize".into(), o["recognize"].clone());
    }
    doc.insert("tags".into(), r["tags"].clone());
    doc.insert(
        "tagMode".into(),
        json!(if truthy(&o["highlight"]) {
            "highlight"
        } else {
            "fill"
        }),
    );
    doc.insert("ai".into(), o["ai"].clone());
    doc.insert("parts".into(), page["parts"].clone());
    doc.insert("version".into(), r["version"].clone());
    doc.insert("account".into(), acc);
    doc.insert("form".into(), o["form"].clone());
    render_document(sections, brand, &Value::Object(doc))
}

pub(crate) const X_51: &str = r#"<script>(function(){var U=⟦0⟧;setTimeout(function(){if(document.hidden||/[?&]a=/.test(location.search))return;fetch(U,{credentials:"omit"}).then(function(x){return x.ok?x.json():null}).then(function(j){if(!j||!j.a)return;var q=new URLSearchParams(location.search);q.set("a",j.a);var h=location.pathname+"?"+q.toString()+location.hash;return fetch(h,{credentials:"same-origin"}).then(function(x){return x.ok?x.text():""}).then(function(t){var n=new DOMParser().parseFromString(t,"text/html").querySelector(".lpw"),c=document.querySelector(".lpw");if(!n||!c)return;c.style.transition="opacity .25s";c.style.opacity="0";setTimeout(function(){n.style.opacity="0";n.style.transition="opacity .25s";c.replaceWith(n);requestAnimationFrame(function(){n.style.opacity="1"});try{history.replaceState(null,"",h)}catch(e){}},260)})}).catch(function(){})},⟦ms⟧)})();</script>"#;

pub(crate) const X_58: &str = r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>⟦0⟧</title><meta name="description" content="⟦1⟧">
⟦2⟧<meta name="referrer" content="strict-origin-when-cross-origin">
<link rel="icon" href="⟦3⟧">
<link rel="preconnect" href="https://fonts.googleapis.com"><link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link rel="preload" as="style" href="⟦4⟧"><link rel="stylesheet" href="⟦5⟧" media="print" onload="this.media='all'"><noscript><link rel="stylesheet" href="⟦6⟧"></noscript>
<style>*{box-sizing:border-box}body{margin:0;background:#fff}.pvbar{position:sticky;top:0;background:#111827;color:#fff;font:13px system-ui;padding:8px 16px;z-index:99}
⟦r.css⟧</style></head><body>⟦7⟧
⟦r.html⟧
⟦8⟧⟦beacon⟧
</body></html>"#;
