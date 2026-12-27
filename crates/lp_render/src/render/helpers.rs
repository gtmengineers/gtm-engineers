//! Escaping, safe links and URLs, fonts, colors and contrast, initials (Node `lib/lp-render/helpers.ts`), plus the
//! small JavaScript semantics the port needs (`String(x ?? "")`, number printing, `trim`, `encodeURIComponent`).

use crate::tags::strip_hl;
use regex::Regex;
use serde_json::Value;
use std::sync::LazyLock;

// ---- JavaScript semantics -------------------------------------------------------------------------------------------
/// A number as JavaScript prints it.
pub fn js_num(n: f64) -> String {
    if n.is_nan() {
        return "NaN".into();
    }
    if n.is_infinite() {
        return if n > 0. {
            "Infinity".into()
        } else {
            "-Infinity".into()
        };
    }
    if n == 0. {
        return "0".into();
    }
    if n.fract() == 0. && n.abs() < 1e21 {
        return format!("{n:.0}");
    }
    let s = format!("{n}");
    s
}
/// `Math.round`.
pub fn js_round(n: f64) -> f64 {
    (n + 0.5).floor()
}
/// `String(v ?? "")`.
pub fn js_str(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Number(n) => js_num(n.as_f64().unwrap_or(f64::NAN)),
        Value::Bool(b) => b.to_string(),
        Value::Array(a) => a.iter().map(js_str).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}
/// JavaScript's whitespace (for `trim` and `\s`).
pub fn js_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}
/// `String.prototype.trim`.
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(js_space)
}
/// JavaScript truthiness of a value.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0. && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
/// `s.slice(a, b)` in UTF-16 units (cut at a character boundary).
pub fn js_slice(s: &str, start: usize, end: Option<usize>) -> String {
    let mut out = String::new();
    let mut i = 0;
    for c in s.chars() {
        let w = c.len_utf16();
        if i >= start && end.is_none_or(|e| i + w <= e) {
            out.push(c);
        }
        i += w;
        if end.is_some_and(|e| i >= e) {
            break;
        }
    }
    out
}
/// `s.length`.
pub fn js_len(s: &str) -> usize {
    s.encode_utf16().count()
}
/// `encodeURIComponent`.
pub fn encode_uri_component(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
/// `JSON.stringify(s)` of a string.
pub fn json_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}
/// Fill a template: `⟦name⟧` → its value.
pub fn tpl(t: &str, args: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(t.len() + 256);
    let mut rest = t;
    while let Some(i) = rest.find('⟦') {
        out.push_str(&rest[..i]);
        let after = &rest[i + '⟦'.len_utf8()..];
        let j = after.find('⟧').expect("template marker");
        let name = &after[..j];
        out.push_str(
            args.iter()
                .find(|(k, _)| *k == name)
                .map_or_else(|| panic!("template arg {name}"), |(_, v)| v),
        );
        rest = &after[j + '⟧'.len_utf8()..];
    }
    out.push_str(rest);
    out
}

// ---- helpers --------------------------------------------------------------------------------------------------------
pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            c => o.push(c),
        }
    }
    o
}
/// `esc` of any value (`String(s ?? "")`).
pub fn escv(v: &Value) -> String {
    esc(&js_str(v))
}
static LINK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)^(https?://[^\s"'<>]+|mailto:[^\s"'<>@]+@[^\s"'<>]+|tel:\+?[0-9().;=-]+|#[A-Za-z0-9_-]*|/[^\s"'<>]*)$"#).expect("re")
});
static HTTPS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)^https://[^\s"'<>]+$"#).expect("re"));
/// A safe link, else `d`.
pub fn link(s: &str, d: &str) -> String {
    let v = strip_hl(s);
    let v = js_trim(&v);
    if LINK.is_match(v) {
        v.to_string()
    } else {
        d.to_string()
    }
}
pub fn https_url(s: &str) -> String {
    let v = strip_hl(s);
    let v = js_trim(&v);
    if HTTPS.is_match(v) || crate::looks::OWN_PIC.is_match(v) {
        v.to_string()
    } else {
        String::new()
    }
}
static HEX6: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^#[0-9a-f]{6}$").expect("re"));
pub fn hex(c: Option<&str>, d: &str) -> String {
    match c {
        Some(c) if HEX6.is_match(c) => c.to_lowercase(),
        _ => d.to_string(),
    }
}
static FONT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Za-z0-9 ]{2,40}$").expect("re"));
pub fn font_ok(f: Option<&str>) -> String {
    match f {
        Some(f) if FONT.is_match(f) => f.to_string(),
        _ => "Inter".into(),
    }
}
pub fn lines(s: &str) -> Vec<String> {
    s.split('\n')
        .map(js_trim)
        .filter(|x| !x.is_empty())
        .map(str::to_string)
        .collect()
}
pub fn cells(s: &str) -> Vec<String> {
    s.split('|').map(|x| js_trim(x).to_string()).collect()
}
/// `parseInt(h, 16)` of a 2-character slice: NaN when it doesn't start with a hex digit.
fn parse_hex(h: &str) -> f64 {
    let d: String = h.chars().take_while(char::is_ascii_hexdigit).collect();
    if d.is_empty() {
        f64::NAN
    } else {
        i64::from_str_radix(&d, 16).map_or(f64::NAN, |x| x as f64)
    }
}
fn rgb(c: &str) -> [f64; 3] {
    [1, 3, 5].map(|i| parse_hex(&js_slice(c, i, Some(i + 2))))
}
/// `c` mixed toward `to` (default white) keeping `k` of `c`.
pub fn tint(c: &str, k: f64, to: Option<&str>) -> String {
    let a = rgb(c);
    let b = rgb(to.unwrap_or("#ffffff"));
    let mut s = String::from("#");
    for i in 0..3 {
        let x = js_round(a[i] * k + b[i] * (1. - k));
        if x.is_nan() {
            s.push_str("NaN");
        } else {
            s.push_str(&format!("{:02x}", x as i64));
        }
    }
    s
}
fn lum(c: &str) -> f64 {
    let v = rgb(c).map(|x| {
        let v = x / 255.;
        if v <= 0.03928 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2]
}
/// WCAG contrast.
pub fn contrast(a: &str, b: &str) -> f64 {
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}
/// The accent lightened until it reads on the dark looks (≥5.2:1 on #0a0a0f).
pub fn readable_on_dark(c: &str) -> String {
    let (mut k, mut x) = (0., c.to_string());
    while contrast(&x, "#0a0a0f") < 5.2 && k < 0.95 {
        k += 0.05;
        x = tint(c, 1. - k, Some("#ffffff"));
    }
    x
}
/// The accent as text on white: darkened until it reads (≥5.2:1).
pub fn readable_on_white(c: &str) -> String {
    let (mut k, mut x) = (1., c.to_string());
    while contrast(&x, "#ffffff") < 5.2 && k > 0.2 {
        k -= 0.05;
        x = tint(c, k, Some("#000000"));
    }
    x
}
/// Text on an accent background: white when it reads at AA, else near-black.
pub fn on_color(c: &str) -> String {
    if contrast("#ffffff", c) >= 4.5 {
        "#ffffff".into()
    } else {
        "#12121a".into()
    }
}
static EF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^#(f|e)").expect("re"));
/// The brand's accent: its first color that isn't near-white.
pub fn brand_accent(brand: &Value) -> String {
    let c = brand["colors"].as_array().and_then(|cs| {
        cs.iter()
            .map(js_str)
            .find(|c| HEX6.is_match(c) && !EF.is_match(c))
    });
    hex(c.as_deref(), "#3b45e0")
}
/// The accent a page uses: the version's, else the brand's.
pub fn accent_of(brand: &Value, version: Option<&Value>) -> String {
    hex(
        version.and_then(|v| v["accent"].as_str()),
        &brand_accent(brand),
    )
}
static NOT_LN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{N} ]").expect("re"));
pub fn initials(n: &str) -> String {
    let s = NOT_LN.replace_all(&strip_hl(n), "").into_owned();
    let firsts: String = s
        .split(' ')
        .filter(|x| !x.is_empty())
        .filter_map(|x| x.chars().next())
        .collect();
    let out = js_slice(&firsts, 0, Some(2)).to_uppercase();
    if out.is_empty() { "•".into() } else { out }
}
/// A stable dark color for a company mark.
pub fn ink_of(name: &str) -> &'static str {
    let mut h: u64 = 0;
    for c in name.chars() {
        let mut b = [0u16; 2];
        let unit = c.encode_utf16(&mut b)[0];
        h = (h * 31 + u64::from(unit)) % 4_294_967_296;
    }
    [
        "#1e3a8a", "#004c8f", "#0b3d91", "#97144d", "#111111", "#14532d", "#7c2d12", "#3730a3",
    ][(h % 8) as usize]
}
static PAREN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\(.*\)").expect("re"));
static NON_AN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-z0-9]+").expect("re"));
static EDGE_US: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^_|_$").expect("re"));
pub fn field_name(label: &str) -> String {
    let a = PAREN.replace(label, "");
    let b = js_trim(&a).to_lowercase();
    let c = NON_AN.replace_all(&b, "_");
    let d = EDGE_US.replace_all(&c, "");
    let e = js_slice(&d, 0, Some(40));
    if e.is_empty() { "field".into() } else { e }
}
