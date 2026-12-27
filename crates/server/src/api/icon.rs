//! GET /api/icon?d=<domain>: a company site's icon for the screens' logos, fetched by this server through the safe
//! fetch (https only, no inside addresses, redirects checked) and kept on disk, so the screens never ask Google's
//! favicon service which companies are being looked at (security plan, decision 6). The site's /favicon.ico first,
//! else the icon its home page names. Pictures only (PNG, ICO, GIF, JPEG, WebP; never SVG, which could carry script),
//! at most 200 KB. A miss is kept too (3 days), so a list of companies doesn't fetch again on every look.

use axum::{
    extract::Query,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_areas::abm_lp::{read_capped, safe_fetch};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

const MAX: usize = 200_000;
const UA: &str = "Mozilla/5.0 (compatible; GTMEngineersIcon/1.0)";
const KEEP: Duration = Duration::from_secs(30 * 24 * 3600);
const KEEP_MISS: Duration = Duration::from_secs(3 * 24 * 3600);

/// acme.com (lowercase, no www.), or None when it isn't a plain domain.
fn clean(d: &str) -> Option<String> {
    let d = d.trim().to_lowercase();
    let d = d.strip_prefix("www.").unwrap_or(&d).to_owned();
    let labels: Vec<&str> = d.split('.').collect();
    let ok = d.len() <= 253
        && labels.len() >= 2
        && labels.iter().all(|l| {
            !l.is_empty()
                && l.len() <= 63
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
        && labels
            .last()
            .is_some_and(|t| t.len() >= 2 && t.bytes().all(|c| c.is_ascii_lowercase()));
    ok.then_some(d)
}

/// The picture's type from its first bytes; None for anything else (SVG, HTML, an error page).
fn kind(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("image/png")
    } else if b.starts_with(&[0, 0, 1, 0]) {
        Some("image/x-icon")
    } else if b.starts_with(b"GIF8") {
        Some("image/gif")
    } else if b.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

fn folder() -> PathBuf {
    std::env::var_os("UPLOADS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".uploads"))
        .join(".icons")
}

async fn picture(url: &str) -> Option<Vec<u8>> {
    let r = safe_fetch(url, true, UA, Some("image/*")).await.ok()?;
    if !r.status().is_success() {
        return None;
    }
    let b = read_capped(r, MAX + 1).await;
    (b.len() <= MAX && kind(&b).is_some()).then_some(b)
}

/// The icon links a home page names, the bigger kinds first (apple-touch-icon, then icon).
fn links(html: &str, base: &reqwest::Url) -> Vec<String> {
    // ASCII-only lowering keeps every byte where it was, so positions in `lower` are positions in `html`.
    let lower = html.to_ascii_lowercase();
    let mut out: Vec<(u8, String)> = vec![];
    let mut at = 0;
    while let Some(i) = lower[at..].find("<link") {
        let start = at + i;
        let end = lower[start..].find('>').map_or(lower.len(), |e| start + e);
        let tag = &html[start..end];
        let tag_l = &lower[start..end];
        at = end;
        let attr = |name: &str| -> Option<String> {
            let k = tag_l.find(&format!("{name}="))? + name.len() + 1;
            let rest = &tag[k..];
            let (q, rest) = match rest.chars().next()? {
                c @ ('"' | '\'') => (c, &rest[1..]),
                _ => (' ', rest),
            };
            Some(rest.split(q).next()?.trim().to_owned())
        };
        let Some(rel) = attr("rel").map(|r| r.to_lowercase()) else {
            continue;
        };
        let rank = if rel.contains("apple-touch-icon") {
            0
        } else if rel.split_whitespace().any(|w| w == "icon") {
            1
        } else {
            continue;
        };
        if let Some(href) = attr("href")
            && !href.to_lowercase().ends_with(".svg")
            && let Ok(u) = base.join(&href)
        {
            out.push((rank, u.to_string()));
        }
    }
    out.sort_by_key(|x| x.0);
    out.into_iter().map(|x| x.1).take(3).collect()
}

async fn look(d: &str) -> Option<Vec<u8>> {
    if let Some(b) = picture(&format!("https://{d}/favicon.ico")).await {
        return Some(b);
    }
    let base = reqwest::Url::parse(&format!("https://{d}/")).ok()?;
    let r = safe_fetch(base.as_str(), true, UA, Some("text/html"))
        .await
        .ok()?;
    if !r.status().is_success() {
        return None;
    }
    let html = String::from_utf8_lossy(&read_capped(r, 100_000).await).into_owned();
    for u in links(&html, &base) {
        if let Some(b) = picture(&u).await {
            return Some(b);
        }
    }
    None
}

fn answer(b: Vec<u8>) -> Response {
    let Some(k) = kind(&b) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    (
        [
            (header::CONTENT_TYPE, k),
            (header::CACHE_CONTROL, "private, max-age=86400"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CONTENT_SECURITY_POLICY, "default-src 'none'"),
        ],
        b,
    )
        .into_response()
}

pub async fn get(Query(q): Query<HashMap<String, String>>) -> Response {
    let Some(d) = q.get("d").and_then(|d| clean(d)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let file = folder().join(&d);
    if let Ok(m) = tokio::fs::metadata(&file).await {
        let age = m
            .modified()
            .ok()
            .and_then(|t| t.elapsed().ok())
            .unwrap_or(KEEP);
        if (m.len() == 0 && age < KEEP_MISS) || (m.len() > 0 && age < KEEP) {
            return match tokio::fs::read(&file).await {
                Ok(b) if !b.is_empty() => answer(b),
                _ => StatusCode::NOT_FOUND.into_response(),
            };
        }
    }
    let got = tokio::time::timeout(Duration::from_secs(15), look(&d))
        .await
        .ok()
        .flatten();
    let _ = tokio::fs::create_dir_all(folder()).await;
    let _ = tokio::fs::write(&file, got.as_deref().unwrap_or_default()).await;
    match got {
        Some(b) => answer(b),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domains_pictures_and_links() {
        assert_eq!(clean("WWW.Acme.com").as_deref(), Some("acme.com"));
        for bad in [
            "localhost",
            "127.0.0.1",
            "a..com",
            "../etc/passwd",
            "acme.com/x",
            "-a.com",
            "",
        ] {
            assert_eq!(clean(bad), None, "{bad}");
        }
        assert_eq!(kind(b"\x89PNG\r\n\x1a\nxxxx"), Some("image/png"));
        assert_eq!(kind(b"<svg onload=alert(1)>"), None);
        assert_eq!(kind(b"<!doctype html>"), None);
        let base = reqwest::Url::parse("https://acme.com/").expect("url");
        let l = links(
            r#"<link rel="icon" href="/fav.png"><link rel='mask-icon' href='/m.svg'><LINK REL="apple-touch-icon" HREF="https://cdn.acme.com/t.png"><link rel="icon" href="/x.svg">"#,
            &base,
        );
        assert_eq!(
            l,
            vec!["https://cdn.acme.com/t.png", "https://acme.com/fav.png"]
        );
    }
}
