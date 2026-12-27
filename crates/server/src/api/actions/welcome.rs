//! The first open of a new company (the app's `pipeline/actions/welcome.ts`): a free first look at the company's
//! homepage (its name, one-line description and logo, for the person to confirm), and saving the person's own name.
use super::{AR, Cx, bad, g, sv};
use gtm_areas::toolkit::js;
use regex::{Regex, RegexBuilder};
use serde_json::{Value, json};
use std::sync::LazyLock;
use std::time::Duration;

fn re(p: &str) -> Regex {
    RegexBuilder::new(p)
        .case_insensitive(true)
        .build()
        .expect("re")
}

/// HTML entities and runs of white space, as the app's `decode`.
fn decode(s: &str) -> String {
    static NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&#(\d+);").expect("re"));
    static APOS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&#0?39;|&apos;").expect("re"));
    static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("re"));
    let s = s.replace("&amp;", "&").replace("&quot;", "\"");
    let s = APOS
        .replace_all(&s, "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">");
    let s = NUM.replace_all(&s, |c: &regex::Captures| {
        c[1].parse::<u32>()
            .ok()
            .and_then(char::from_u32)
            .map(String::from)
            .unwrap_or_default()
    });
    js::trim(&WS.replace_all(&s, " ")).to_owned()
}

/// A <meta> tag's content by name or property, in either attribute order.
fn meta(html: &str, key: &str) -> String {
    let k = regex::escape(key);
    let a = re(&format!(
        r#"<meta[^>]+(?:name|property)=["']{k}["'][^>]*content=["']([^"']*)["']"#
    ));
    let b = re(&format!(
        r#"<meta[^>]+content=["']([^"']*)["'][^>]*(?:name|property)=["']{k}["']"#
    ));
    a.captures(html)
        .or_else(|| b.captures(html))
        .map(|c| decode(&c[1]))
        .unwrap_or_default()
}

fn cap_first(w: &str) -> String {
    let mut c = w.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// The company's name from a page title: "Acme | The CRM for plumbers" → "Acme" (the part that names the address);
/// else the name from the address, for the person to fix.
pub fn name_from_title(title: &str, domain: &str) -> String {
    static SEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+[|·–—:-]\s+").expect("re"));
    static NON: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-z0-9]").expect("re"));
    let root = domain
        .strip_prefix("www.")
        .unwrap_or(domain)
        .split('.')
        .next()
        .unwrap_or("")
        .to_lowercase();
    let want = NON.replace_all(&root, "").into_owned();
    let hit = SEP
        .split(title)
        .map(js::trim)
        .filter(|p| !p.is_empty())
        .find(|p| NON.replace_all(&p.to_lowercase(), "").contains(&want));
    if let Some(h) = hit
        && super::len16(h) <= 40
    {
        return h.to_owned();
    }
    root.split(['-', '_'])
        .map(cap_first)
        .collect::<Vec<_>>()
        .join(" ")
}

/// What the homepage says about the company, read without any paid service.
pub fn peek_html(html: &str, origin: &str, domain: &str) -> (String, String, String) {
    static TITLE: LazyLock<Regex> = LazyLock::new(|| re(r"<title[^>]*>([^<]*)</title>"));
    static ICON_A: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r#"<link[^>]+rel=["'][^"']*(?:apple-touch-icon|icon)[^"']*["'][^>]*href=["']([^"']+)["']"#,
        )
    });
    static ICON_B: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r#"<link[^>]+href=["']([^"']+)["'][^>]*rel=["'][^"']*(?:apple-touch-icon|icon)[^"']*["']"#,
        )
    });
    let title = decode(
        TITLE
            .captures(html)
            .map_or("", |c| c.get(1).map_or("", |m| m.as_str())),
    );
    let mut name = meta(html, "og:site_name");
    if name.is_empty() {
        name = meta(html, "application-name");
    }
    if name.is_empty() {
        name = name_from_title(&title, domain);
    }
    let mut pitch = meta(html, "description");
    if pitch.is_empty() {
        pitch = meta(html, "og:description");
    }
    let icon = ICON_A
        .captures(html)
        .or_else(|| ICON_B.captures(html))
        .map(|c| c[1].to_owned())
        .unwrap_or_default();
    let logo = url::Url::parse(origin)
        .and_then(|o| {
            o.join(if icon.is_empty() {
                "/favicon.ico"
            } else {
                &icon
            })
        })
        .ok()
        .filter(|u| u.scheme() == "https" || u.scheme() == "http")
        .map(|u| u.to_string())
        .unwrap_or_default();
    (js::slice(&name, 80), js::slice(&pitch, 300), logo)
}

/// frame.peekSite (any role: it reads a public page and saves nothing).
pub async fn peek_site(b: &Value) -> AR {
    let v = gtm_areas::site::read::normalize_site_url(&sv(g(b, "url"))).map_err(bad)?;
    let r = gtm_areas::site::safe_fetch::get(
        &v.origin,
        &[
            ("user-agent", "Mozilla/5.0 (compatible; GTMEngineers/1.0)"),
            ("accept", "text/html"),
        ],
        Duration::from_secs(8),
        1_500_000,
    )
    .await;
    Ok(match r {
        Ok(p) if (200..300).contains(&p.status) => {
            let at = if p.url.is_empty() {
                v.origin.clone()
            } else {
                p.url.clone()
            };
            let (name, pitch, logo) = peek_html(&p.body, &at, &v.domain);
            json!({ "ok": true, "domain": v.domain, "site": v.origin, "name": name, "pitch": pitch, "logo": logo })
        }
        Ok(p) => {
            json!({ "ok": false, "domain": v.domain, "site": v.origin, "name": name_from_title("", &v.domain), "error": format!("The site answered {}", p.status) })
        }
        Err(_) => {
            json!({ "ok": false, "domain": v.domain, "site": v.origin, "name": name_from_title("", &v.domain), "error": "Couldn't open the site from here" })
        }
    })
}

/// frame.saveMe: the person's own name (Settings › Account; the Chief of staff greets with it).
pub async fn save_me(cx: &Cx<'_>, b: &Value) -> AR {
    static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("re"));
    // Their language only (Settings › Account › Language): a code, or "" for the Mac's / browser's.
    if !g(b, "lang").is_null() && g(b, "name").is_null() {
        let code = sv(g(b, "lang"));
        let lang = (!code.is_empty())
            .then(|| gtm_core::i18n::lang_from(Some(&code)))
            .filter(|l| *l != "xx" && (*l != "en" || code == "en"));
        if !code.is_empty() && lang.is_none() {
            return Err(bad(cx.tr("Pick a language from the list", &[])));
        }
        if let Some(u) = cx.user_id() {
            sqlx::query("update users set lang = $2 where id = $1::uuid")
                .bind(u)
                .bind(lang)
                .execute(cx.db())
                .await?;
        }
        return Ok(json!({ "ok": true, "lang": lang }));
    }
    let name = js::slice(js::trim(&WS.replace_all(&sv(g(b, "name")), " ")), 80);
    if name.is_empty() {
        return Err(bad("Type your name"));
    }
    if let Some(u) = cx.user_id() {
        sqlx::query("update users set name = $2 where id = $1::uuid")
            .bind(u)
            .bind(&name)
            .execute(cx.db())
            .await?;
    }
    Ok(json!({ "ok": true, "name": name }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_a_homepage_like_the_app() {
        let html = r#"<html><head><title>Acme | The CRM for plumbers</title>
            <meta name="description" content="CRM &amp; billing for   plumbers">
            <link rel="icon" href="/i.png"></head></html>"#;
        let (n, p, l) = peek_html(html, "https://acme.com", "acme.com");
        assert_eq!(n, "Acme");
        assert_eq!(p, "CRM & billing for plumbers");
        assert_eq!(l, "https://acme.com/i.png");
        assert_eq!(name_from_title("Welcome", "my-site.io"), "My Site");
    }
}
