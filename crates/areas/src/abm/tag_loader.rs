//! The website tag's scripts (Node `pipeline/abm/tag-loader.ts` and `pipeline/abm-lp/editor-js.ts`), byte for byte:
//! the loader served at /api/abm/tag/js?k=<key> with its config inlined, and the click-to-mark editor it loads on
//! ?gtme_edit=<signed token>. The script bodies are Node's own strings (extracted once into `tag_loader.js` and
//! `tag_editor.js`); newlines come out and the config goes in exactly as Node's `String.replace` puts it.
//! Also the editor's signed 2-hour token (Node `editToken` / `readEditToken` in `abm-lp/site.ts`).

use base64::Engine;
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::Sha256;

const LOADER_SRC: &str = include_str!("tag_loader.js");
const EDITOR_SRC: &str = include_str!("tag_editor.js");

/// The loader with nothing to do (unknown or switched-off key): defines gtme() so the site's calls don't throw.
pub const LOADER_NOOP: &str =
    "/* GTM Engineers ABM tag: unknown key */\nwindow.gtme=window.gtme||function(){};\n";

/// JavaScript's `s.replace("pattern", replacement)` with a string pattern: the first match only, and `$$`, `$&`,
/// `` $` `` and `$'` in the replacement mean what they mean there.
pub fn js_replace_first(s: &str, pat: &str, rep: &str) -> String {
    let Some(i) = s.find(pat) else {
        return s.to_owned();
    };
    let (before, after) = (&s[..i], &s[i + pat.len()..]);
    let mut out = String::with_capacity(s.len() + rep.len());
    out.push_str(before);
    let mut it = rep.chars().peekable();
    while let Some(c) = it.next() {
        if c != '$' {
            out.push(c);
            continue;
        }
        match it.peek() {
            Some('$') => {
                out.push('$');
                it.next();
            }
            Some('&') => {
                out.push_str(pat);
                it.next();
            }
            Some('`') => {
                out.push_str(before);
                it.next();
            }
            Some('\'') => {
                out.push_str(after);
                it.next();
            }
            _ => out.push('$'),
        }
    }
    out.push_str(after);
    out
}

fn inline(src: &str, cfg: &Value) -> String {
    js_replace_first(
        &src.replace('\n', ""),
        "__CFG__",
        &serde_json::to_string(cfg).unwrap_or_default(),
    )
}

/// The loader for one tag (`cfg` = `{ k, o, p, w, t, m? }` in Node's key order).
pub fn loader_for(cfg: &Value) -> String {
    format!("/* GTM Engineers ABM tag */\n{}\n", inline(LOADER_SRC, cfg))
}

/// The editor for one signed edit token (`cfg` = `{ o, t }`), ASCII only (`\uXXXX` per UTF-16 unit).
pub fn editor_for(cfg: &Value) -> String {
    let js = inline(EDITOR_SRC, cfg);
    let mut out = String::with_capacity(js.len());
    for c in js.chars() {
        if c.is_ascii() {
            out.push(c);
        } else {
            let mut b = [0u16; 2];
            for u in c.encode_utf16(&mut b) {
                out.push_str(&format!("\\u{u:04x}"));
            }
        }
    }
    format!("/* GTM Engineers: mark parts */\n{out}\n")
}

/// What the editor route answers for an expired or forged token.
pub const EDITOR_EXPIRED: &str =
    "/* GTM Engineers: this editing link has expired. Open it again from Pages. */";

pub fn b64u(b: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}
pub fn hmac_b64u(secret: &str, msg: &str, n: usize) -> String {
    let mut m = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("hmac key");
    m.update(msg.as_bytes());
    let s = b64u(&m.finalize().into_bytes());
    s[..n.min(s.len())].to_owned()
}
/// Constant-time string compare (Node `timingSafeEqual` after a length check).
pub fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

fn edit_sig(secret: &str, body: &str) -> String {
    hmac_b64u(secret, &format!("lp-edit|{body}"), 22)
}
/// A 2-hour token that lets the editor on the customer's page add marks to one page.
pub fn edit_token(secret: &str, company: &str, page: &str, now_ms: i64) -> String {
    let body = format!("{company}.{page}.{}", now_ms.div_euclid(1000) + 7200);
    format!("{}.{}", b64u(body.as_bytes()), edit_sig(secret, &body))
}
/// Node `Buffer.from(s, "base64url")`: lenient (stops at the first character that isn't base64).
fn b64u_lenient(s: &str) -> Vec<u8> {
    let clean: String = s
        .chars()
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            c => c,
        })
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let cut = if clean.len() % 4 == 1 {
        &clean[..clean.len() - 1]
    } else {
        &clean[..]
    };
    base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(cut)
        .unwrap_or_default()
}
/// The (company, page) a live edit token is for, or None (forged, malformed or expired).
pub fn read_edit_token(secret: &str, t: &str, now_ms: i64) -> Option<(String, String)> {
    let mut parts = t.split('.');
    let (b, s) = (parts.next()?, parts.next()?);
    if b.is_empty() || s.is_empty() {
        return None;
    }
    let body = String::from_utf8_lossy(&b64u_lenient(b)).into_owned();
    if !same(&edit_sig(secret, &body), s) {
        return None;
    }
    let mut f = body.split('.');
    let (co, page, exp) = (f.next()?, f.next().unwrap_or(""), f.next().unwrap_or(""));
    let exp = crate::toolkit::js::to_number(&Value::String(exp.to_owned()));
    (!co.is_empty() && !page.is_empty() && exp * 1000. > now_ms as f64)
        .then(|| (co.to_owned(), page.to_owned()))
}
