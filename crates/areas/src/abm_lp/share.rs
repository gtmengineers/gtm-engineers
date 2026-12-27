//! Link previews for hosted pages (Node `pipeline/abm-lp/share.ts`): an uploaded picture wins (`seo.image`), else a
//! 1200×630 card is drawn on publish and stored once per content hash. A page view never draws it and never reads the
//! database. Drawing is `gtm_lp_render::draw::draw_share` (Node used next/og; the Rust card follows its layout).

use super::base::{js_str, truthy};
use super::{Lp, LpError, R};
use gtm_lp_render as L;
use gtm_lp_render::render::helpers as H;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

pub use gtm_lp_render::draw::{SHARE_H, SHARE_W};
/// Bump to redraw every auto picture once (a new look).
const LOOK: u32 = 2;

fn co(id: &str) -> String {
    let s: String = id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    if s.is_empty() { "x".into() } else { s }
}
fn clean(v: &Value) -> String {
    let t = L::tags::strip_hl(&L::tags::fill_tags(&js_str(v), None, false).text);
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The base page's top words and the brand: what the auto picture says (Node `shareInput`).
pub fn share_input(page: &Value, brand: &Value, where_: &str) -> Value {
    let hero = page["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|s| s["kind"] == "hero" && !truthy(&s["hidden"]));
    let f = |k: &str| hero.map_or(Value::Null, |h| h["f"][k].clone());
    let mut headline = clean(&f("headline"));
    if headline.is_empty() {
        headline = clean(&page["seo"]["title"]);
    }
    if headline.is_empty() {
        headline = js_str(&brand["name"]);
    }
    if headline.is_empty() {
        headline = "Welcome".into();
    }
    let mut o = Map::new();
    o.insert("headline".into(), json!(headline));
    o.insert("accent".into(), json!(clean(&f("accent"))));
    o.insert(
        "eyebrow".into(),
        json!(super::pages::js_slice(&clean(&f("eyebrow")), 60)),
    );
    o.insert("brand".into(), json!(js_str(&brand["name"])));
    o.insert("color".into(), json!(H::brand_accent(brand)));
    if !brand["logoUrl"].is_null() {
        o.insert("logoUrl".into(), brand["logoUrl"].clone());
    }
    if truthy(&brand["logoDarkUrl"]) {
        o.insert("logoDarkUrl".into(), brand["logoDarkUrl"].clone());
    }
    o.insert("where".into(), json!(where_));
    let theme = f("theme");
    let Some(th) = L::themes::theme_of(theme.as_str()) else {
        return Value::Object(o);
    };
    let colors = f("colors");
    let own = !L::themes::brand_colors(colors.as_str());
    let solid = th.hero == "solid";
    let bg = if solid && own {
        th.hero_color.unwrap_or(th.bg)
    } else {
        th.bg
    };
    let ink = if solid && own {
        th.hero_ink.unwrap_or("#12121a")
    } else if th.mode() == "dark" {
        "#ffffff"
    } else {
        th.ink.unwrap_or("#12121a")
    };
    if own {
        o.insert(
            "color".into(),
            json!(if solid {
                th.hero_ac.unwrap_or(th.accent)
            } else {
                th.accent
            }),
        );
    }
    o.insert("bg".into(), json!(bg));
    o.insert("ink".into(), json!(ink));
    Value::Object(o)
}
fn hash_of(i: &Value) -> String {
    let s = serde_json::to_string(&json!([LOOK, i])).unwrap_or_default();
    hex::encode(Sha256::digest(s.as_bytes()))[..20].to_owned()
}
/// The stored key of a page's auto picture.
pub fn auto_key(company: &str, i: &Value) -> String {
    format!("lp-share/{}/a-{}.png", co(company), hash_of(i))
}
/// Public link for a stored picture key.
pub fn share_url(lp: &Lp, key: &str) -> String {
    format!(
        "{}/api/lp/share/{}",
        lp.origin(),
        key.strip_prefix("lp-share/").unwrap_or(key)
    )
}
/// An uploaded picture's key must be this company's.
pub fn own_upload(company: &str, key: &Value) -> bool {
    super::pages::own_upload(company, key)
}

/// The 1200×630 PNG for a share input (the logo fetched only when it's an https link and not in mock mode).
pub async fn draw_share(lp: &Lp, i: &Value) -> Vec<u8> {
    let logo = match L::draw::share_logo_url(i) {
        Some(url) => super::fetch_bytes(lp, &url, 1_000_000).await,
        None => None,
    };
    L::draw::draw_share(i, logo.as_deref())
}

/// The link-preview picture for a page being published (Node `ensureShare`): the uploaded one, else the auto one,
/// drawn and stored once per content. A failure leaves the page without a picture (Null) rather than failing.
pub async fn share_image(
    lp: &Lp,
    company: &str,
    page: &Value,
    brand: &Value,
    where_: &str,
) -> R<Value> {
    let mut alt = clean(&page["seo"]["title"]);
    if alt.is_empty() {
        alt = js_str(&brand["name"]);
    }
    let img = &page["seo"]["image"];
    if truthy(img) && own_upload(company, img) {
        return Ok(
            json!({ "url": share_url(lp, &js_str(img)), "width": SHARE_W, "height": SHARE_H, "alt": alt }),
        );
    }
    let input = share_input(page, brand, where_);
    let key = auto_key(company, &input);
    let mark = format!("share:{key}");
    let made = lp
        .mem
        .other
        .lock()
        .map(|m| m.contains_key(&mark))
        .unwrap_or(false);
    if !made {
        let png = draw_share(lp, &input).await;
        if let Err(e) = lp.files.put(&key, &png, "image/png").await {
            eprintln!("lp share {e:?}");
            return Ok(Value::Null);
        }
        if let Ok(mut m) = lp.mem.other.lock() {
            m.insert(mark, json!(true));
        }
    }
    Ok(json!({ "url": share_url(lp, &key), "width": SHARE_W, "height": SHARE_H, "alt": alt }))
}

/// Store an uploaded picture (PNG, JPG or WebP) → its key; anything else is a 415 "Use a PNG, JPG or WebP".
pub async fn upload_share(lp: &Lp, company: &str, bytes: &[u8]) -> R<String> {
    let (ext, ty) =
        gtm_files::sniff_image(bytes).ok_or_else(|| LpError::new(415, "Use a PNG, JPG or WebP"))?;
    let id = hex::encode(super::base::random_bytes(8));
    let key = format!("lp-share/{}/up-{id}.{ext}", co(company));
    lp.files
        .put(&key, bytes, ty)
        .await
        .map_err(|e| LpError::internal(format!("{e:?}")))?;
    Ok(key)
}

/// A stored picture for the public route, kept in memory (up to 24 MB) once read.
pub async fn read_share(lp: &Lp, key: &str) -> Option<Vec<u8>> {
    if !gtm_files::safe_key(key) || !key.starts_with("lp-share/") {
        return None;
    }
    if let Some(b) = lp.mem.shares.lock().ok().and_then(|m| m.get(key).cloned()) {
        return Some(b);
    }
    let b = lp.files.read(key).await?;
    if let Ok(mut m) = lp.mem.shares.lock() {
        let total: usize = m.values().map(Vec::len).sum();
        if total + b.len() > 24_000_000 {
            m.clear();
        }
        m.insert(key.to_owned(), b.clone());
    }
    Some(b)
}
