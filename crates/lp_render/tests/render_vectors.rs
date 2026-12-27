//! Golden vectors from Node (vectors/gen-render.mts → vectors/render.json): the landing-page renderer, tags, layouts,
//! looks, themes, beacon and SEO helpers must give byte-equal strings.
#![allow(clippy::unwrap_used)]

use gtm_lp_render as lp;
use lp::looks::MockData;
use serde_json::{Value, json};

fn s(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn opt_s(v: &Value) -> Option<&str> {
    v.as_str()
}
fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().map(|x| s(x).to_string()).collect())
        .unwrap_or_default()
}
fn rows(v: &Value) -> Vec<Vec<String>> {
    v.as_array()
        .map(|a| a.iter().map(strs).collect())
        .unwrap_or_default()
}

fn run(kind: &str, a: &[Value]) -> Option<Value> {
    use lp::render::helpers as h;
    Some(match kind {
        "render_lp" => lp::render::render_lp(&a[0], &a[1], &a[2]),
        "render_document" => json!(lp::render::render_document(&a[0], &a[1], &a[2])),
        "page_document" => json!(lp::render::page_document(&a[0], &a[1], &a[2], &a[3])),
        "lp_css_all" => json!(lp::render::lp_css(&a[0], opt_s(&a[1]), None, opt_s(&a[2]))),
        "lp_css" => json!(lp::render::lp_css(
            &a[0],
            opt_s(&a[1]),
            Some(&strs(&a[2])),
            None
        )),
        "font_href_of" => json!(lp::render::font_href_of(
            &a[0],
            s(&a[1]),
            a[2].as_bool().unwrap()
        )),
        "theme_css" => json!(lp::themes::theme_css(
            lp::themes::theme_of(opt_s(&a[0])).unwrap(),
            s(&a[1]),
            a[2].as_bool().unwrap()
        )),
        "theme_phone_css" => json!(lp::themes::theme_phone_css(
            lp::themes::theme_of(opt_s(&a[0])).unwrap()
        )),
        "look_css" => {
            let keys = if a[0].is_null() {
                None
            } else {
                Some(strs(&a[0]))
            };
            json!(lp::looks::look_css(
                keys.as_deref(),
                s(&a[1]),
                s(&a[2]),
                &h::readable_on_dark(s(&a[1]))
            ))
        }
        "mock_css" => {
            let keys = if a[0].is_null() {
                None
            } else {
                Some(strs(&a[0]))
            };
            json!(lp::looks::mock_css(keys.as_deref(), s(&a[1])))
        }
        "mock_html" => {
            let d = &a[1];
            let md = MockData {
                title: s(&d["title"]).into(),
                brand: s(&d["brand"]).into(),
                host: s(&d["host"]).into(),
                kpis: rows(&d["kpis"]),
                rows: rows(&d["rows"]),
                account: opt_s(&d["account"]).map(String::from),
            };
            json!(lp::looks::mock_html(s(&a[0]), &md, a[2].as_bool().unwrap()))
        }
        "icon_for" => json!(lp::looks::icon_for(
            s(&a[0]),
            a[1].as_u64().unwrap() as usize
        )),
        "absolute_photos" => json!(lp::render::absolute_photos(s(&a[0]), s(&a[1]))),
        "portrait_of" => json!(lp::looks::portrait_of(s(&a[0]))),
        "pic" => json!(lp::looks::pic(s(&a[0]))),
        "contrast" => json!(lp::render::contrast(s(&a[0]), s(&a[1]))),
        "readable_on_white" => json!(lp::render::readable_on_white(s(&a[0]))),
        "readable_on_dark" => json!(lp::render::readable_on_dark(s(&a[0]))),
        "on_color" => json!(lp::render::on_color(s(&a[0]))),
        "tint" => json!(lp::render::tint(
            s(&a[0]),
            a[1].as_f64().unwrap(),
            opt_s(&a[2])
        )),
        "brand_accent" => json!(lp::render::brand_accent(&a[0])),
        "accent_of" => json!(lp::render::accent_of(&a[0], Some(&a[1]))),
        "esc" => json!(lp::render::esc(s(&a[0]))),
        "initials" => json!(h::initials(s(&a[0]))),
        "ink_of" => json!(h::ink_of(s(&a[0]))),
        "parse_tags" => json!(
            lp::tags::parse_tags(s(&a[0]))
                .iter()
                .map(|x| x.to_json())
                .collect::<Vec<_>>()
        ),
        "fill_tags" => lp::tags::fill_tags(
            s(&a[0]),
            if a[1].is_null() { None } else { Some(&a[1]) },
            a[2].as_bool().unwrap(),
        )
        .to_json(),
        "migrate_text" => json!(lp::tags::migrate_text(s(&a[0]))),
        "account_tags" => lp::tags::account_tags(&a[0]),
        "you_tags" => lp::tags::you_tags(s(&a[0]), opt_s(&a[1]), &a[2], &a[3]),
        "tag_gaps" => lp::tags::tag_gaps(&a[0], &a[1]),
        "parse_site_address" => lp::seo::parse_site_address(s(&a[0])).unwrap_or(Value::Null),
        "page_url" => json!(lp::seo::page_url(&a[0], s(&a[1]))),
        "robots_txt" => json!(lp::seo::robots_txt(&a[0])),
        "org_url" => json!(lp::seo::org_url(&a[0])),
        "proxy_snippet" => json!(lp::seo::proxy_snippet(s(&a[0]), &a[1], s(&a[2]))),
        "sitemap_xml" => json!(lp::seo::sitemap_xml(&a[0])),
        "shows_on_google" => json!(lp::seo::shows_on_google(&a[0])),
        "json_ld_for" => lp::seo::json_ld_for(&a[0]),
        "check_json_ld" => json!(lp::seo::check_json_ld(&a[0])),
        "seo_head" => json!(lp::seo::seo_head(&a[0])),
        "faq_pairs" => lp::seo::faq_pairs(&a[0]),
        "beacon_script" => json!(lp::beacon::beacon_script(&a[0])),
        "recognize_script" => json!(lp::render::recognize_script(&a[0])),
        _ => return None,
    })
}

/// Where two strings first differ, with a little context.
fn diff(a: &str, b: &str) -> String {
    let i = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
    let i = (0..=i)
        .rev()
        .find(|&k| a.is_char_boundary(k) && b.is_char_boundary(k))
        .unwrap_or(0);
    let lo = (0..=i.saturating_sub(80))
        .rev()
        .find(|&k| a.is_char_boundary(k) && b.is_char_boundary(k))
        .unwrap_or(0);
    let end = |x: &str| {
        (i + 120..=x.len())
            .find(|&k| x.is_char_boundary(k))
            .unwrap_or(x.len())
            .min(x.len())
    };
    format!(
        "at byte {i} (len {} vs {}):\n  node: {:?}\n  rust: {:?}",
        a.len(),
        b.len(),
        &a[lo..end(a)],
        &b[lo..end(b)]
    )
}

#[test]
fn render_vectors() {
    let raw = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/vectors/render.json"))
        .unwrap();
    let v: Value = serde_json::from_str(&raw).unwrap();
    let year = v["year"].as_i64().unwrap();
    let now = {
        use chrono::Datelike;
        chrono::Local::now().year() as i64
    };
    let cases = v["cases"].as_array().unwrap();
    let mut bad: Vec<String> = vec![];
    let mut skipped = 0;
    for (i, c) in cases.iter().enumerate() {
        let kind = s(&c["kind"]);
        let args = c["args"].as_array().unwrap();
        let Some(got) = run(kind, args) else {
            bad.push(format!("#{i} {kind}: no runner"));
            continue;
        };
        let want = &c["out"];
        if year != now && (kind.starts_with("render") || kind == "page_document") {
            skipped += 1;
            continue;
        }
        let same = match (want, &got) {
            (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
            _ => want == &got,
        };
        if !same {
            let detail = match (want, &got) {
                (Value::String(a), Value::String(b)) => diff(a, b),
                (Value::Object(a), Value::Object(b)) if a.contains_key("html") => {
                    ["html", "css", "fontHref"]
                        .iter()
                        .filter(|k| a[**k] != b[**k])
                        .map(|k| format!("{k} {}", diff(s(&a[*k]), s(&b[*k]))))
                        .collect::<Vec<_>>()
                        .join("\n")
                }
                _ => format!("\n  node: {want}\n  rust: {got}"),
            };
            bad.push(format!(
                "#{i} {kind} {}: {detail}",
                serde_json::to_string(&args.iter().take(1).collect::<Vec<_>>())
                    .unwrap_or_default()
                    .chars()
                    .take(100)
                    .collect::<String>()
            ));
        }
    }
    for b in bad.iter().take(12) {
        eprintln!("{b}\n");
    }
    assert!(
        bad.is_empty(),
        "{} of {} cases differ ({skipped} skipped for the year)",
        bad.len(),
        cases.len()
    );
}
