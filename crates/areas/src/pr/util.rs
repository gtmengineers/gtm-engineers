//! Small JavaScript-alike helpers, so the PR code reads like Node's and answers the same.

use regex::Regex;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

pub use crate::site::read::slice16;

fn re(p: &str) -> Regex {
    Regex::new(p).expect("regex")
}
static WS: LazyLock<Regex> = LazyLock::new(|| re(r"\s+"));

/// `x.length` in UTF-16 units.
pub fn len16(s: &str) -> usize {
    s.chars().map(char::len_utf16).sum()
}

/// JS `String(v)` for a value that is there (null → "null").
pub fn jstr(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => num_str(n.as_f64().unwrap_or(0.)),
        Value::Array(a) => a
            .iter()
            .map(|x| if x.is_null() { String::new() } else { jstr(x) })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}
/// JS number → string (integers without ".0").
pub fn num_str(n: f64) -> String {
    if n.fract() == 0. && n.abs() < 1e21 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}
/// `String(v ?? "")`: null and missing are "".
pub fn txt(v: &Value) -> String {
    if v.is_null() { String::new() } else { jstr(v) }
}
/// Node's `s(v, n)`: text, whitespace collapsed, trimmed, cut to n.
pub fn sv(v: &Value, n: usize) -> String {
    slice16(WS.replace_all(&txt(v), " ").trim(), n)
}
/// The first value that isn't null (JS `a ?? b ?? c`).
pub fn or<'a>(vs: &[&'a Value]) -> &'a Value {
    static NULL: Value = Value::Null;
    vs.iter().copied().find(|v| !v.is_null()).unwrap_or(&NULL)
}
/// JS truthiness.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0. && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
/// JS `Number(v)` (NaN when it isn't one).
pub fn js_number(v: &Value) -> f64 {
    match v {
        Value::Null => 0.,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                0.
            } else if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
                i64::from_str_radix(h, 16).map_or(f64::NAN, |n| n as f64)
            } else if t == "Infinity" || t == "+Infinity" {
                f64::INFINITY
            } else if t == "-Infinity" {
                f64::NEG_INFINITY
            } else if t
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'))
            {
                t.parse().unwrap_or(f64::NAN)
            } else {
                f64::NAN
            }
        }
        Value::Array(a) if a.is_empty() => 0.,
        Value::Array(a) if a.len() == 1 => js_number(&Value::String(jstr(&a[0]))),
        _ => f64::NAN,
    }
}
/// JS `Math.round`.
pub fn js_round(n: f64) -> f64 {
    (n + 0.5).floor()
}
/// Words in a text (`(t.trim().match(/\S+/g) ?? []).length`).
pub fn words(t: &str) -> usize {
    t.split_whitespace().count()
}
/// The first character upper-cased (`s.charAt(0).toUpperCase() + s.slice(1)`).
pub fn cap_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

// ---- time -----------------------------------------------------------------------------------------------------------

/// `new Date(ms).toISOString()`.
pub fn iso_ms(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .unwrap_or_default()
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// `Date.parse(s)` for the shapes that reach us (ISO and Postgres times, RFC 2822, "Oct 30, 2026", "30 Oct 2026 10:00").
/// Times without a zone are read as UTC (the servers run in UTC). None where JavaScript says NaN.
pub fn parse_date(s: &str) -> Option<i64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    static YEAR: LazyLock<Regex> = LazyLock::new(|| re(r"^[+-]?\d{4,6}$"));
    static YM: LazyLock<Regex> = LazyLock::new(|| re(r"^(\d{4})-(\d{2})$"));
    static ISO: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"^(\d{4})-(\d{1,2})-(\d{1,2})(?:[T ](\d{1,2}):(\d{2})(?::(\d{2})(?:[.,](\d+))?)?\s*(Z|z|UTC|GMT|[+-]\d{2}(?::?\d{2})?)?)?$",
        )
    });
    if YEAR.is_match(t) {
        let y: i32 = t.parse().ok()?;
        return chrono::NaiveDate::from_ymd_opt(y, 1, 1).map(midnight);
    }
    if let Some(c) = YM.captures(t) {
        return chrono::NaiveDate::from_ymd_opt(c[1].parse().ok()?, c[2].parse().ok()?, 1)
            .map(midnight);
    }
    if let Some(c) = ISO.captures(t) {
        let date = chrono::NaiveDate::from_ymd_opt(
            c[1].parse().ok()?,
            c[2].parse().ok()?,
            c[3].parse().ok()?,
        )?;
        let Some(h) = c.get(4) else {
            return Some(midnight(date));
        };
        let (h, m): (u32, u32) = (h.as_str().parse().ok()?, c[5].parse().ok()?);
        let sec: u32 = c.get(6).map_or(Ok(0), |x| x.as_str().parse()).ok()?;
        let frac = c.get(7).map_or(0, |x| {
            let d = format!("{:0<3}", &x.as_str()[..x.as_str().len().min(3)]);
            d.parse::<i64>().unwrap_or(0)
        });
        let (h, extra) = if h == 24 && m == 0 && sec == 0 {
            (0, 86_400_000)
        } else {
            (h, 0)
        };
        let base = date.and_hms_opt(h, m, sec)?.and_utc().timestamp_millis() + frac + extra;
        let off = match c.get(8).map(|x| x.as_str()) {
            None | Some("Z" | "z" | "UTC" | "GMT") => 0,
            Some(z) => offset_minutes(z)?,
        };
        return Some(base - off * 60_000);
    }
    if let Ok(d) = chrono::DateTime::parse_from_rfc2822(t) {
        return Some(d.timestamp_millis());
    }
    loose(t)
}
fn midnight(d: chrono::NaiveDate) -> i64 {
    d.and_hms_opt(0, 0, 0)
        .unwrap_or_default()
        .and_utc()
        .timestamp_millis()
}
fn offset_minutes(z: &str) -> Option<i64> {
    let sign = if z.starts_with('-') { -1 } else { 1 };
    let digits: String = z.chars().filter(char::is_ascii_digit).collect();
    let (h, m) = match digits.len() {
        2 => (digits.parse::<i64>().ok()?, 0),
        4 => (
            digits[..2].parse::<i64>().ok()?,
            digits[2..].parse::<i64>().ok()?,
        ),
        _ => return None,
    };
    Some(sign * (h * 60 + m))
}
/// V8's forgiving reader for "Oct 30, 2026", "Friday, 30 October 2026 10:00 GMT", "Nov 4" (year 2001, as V8).
fn loose(t: &str) -> Option<i64> {
    static TOK: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)(\d{1,2}):(\d{2})(?::(\d{2}))?|[a-z]+|[+-]\d{4}|\d+"));
    let (mut y, mut mo, mut d, mut hh, mut mm, mut ss) = (None, None, None, 0u32, 0u32, 0u32);
    let mut off = 0i64;
    let mut pm = None;
    for c in TOK.captures_iter(t) {
        let w = c.get(0)?.as_str();
        let lw = w.to_lowercase();
        if let Some(h) = c.get(1) {
            hh = h.as_str().parse().ok()?;
            mm = c[2].parse().ok()?;
            ss = c.get(3).map_or(Ok(0), |x| x.as_str().parse()).ok()?;
        } else if lw.chars().all(|ch| ch.is_ascii_alphabetic()) {
            if let Some(i) = MONTHS.iter().position(|m| lw.starts_with(m)) {
                mo = Some(i as u32);
            } else if lw == "am" || lw == "pm" {
                pm = Some(lw == "pm");
            } else if !(matches!(lw.as_str(), "gmt" | "utc" | "z" | "ut")
                || ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]
                    .iter()
                    .any(|x| lw.starts_with(x))
                || matches!(lw.as_str(), "at" | "of" | "the" | "st" | "nd" | "rd" | "th"))
            {
                return None;
            }
        } else if w.starts_with(['+', '-']) && w.len() == 5 {
            off = offset_minutes(w)?;
        } else {
            let n: i64 = w.parse().ok()?;
            if w.len() >= 3 || n > 31 {
                y = Some(n as i32);
            } else if d.is_none() {
                d = Some(n as u32);
            } else {
                y = Some(if n < 50 { 2000 + n } else { 1900 + n } as i32);
            }
        }
    }
    let (mo, d) = (mo?, d?);
    if let Some(p) = pm {
        if p && hh < 12 {
            hh += 12;
        } else if !p && hh == 12 {
            hh = 0;
        }
    }
    let date = chrono::NaiveDate::from_ymd_opt(y.unwrap_or(2001), mo + 1, d)?;
    Some(date.and_hms_opt(hh, mm, ss)?.and_utc().timestamp_millis() - off * 60_000)
}

/// A database time (or any date text) as `new Date(x).toISOString()`, null when empty.
pub fn iso_of(v: &Value) -> Value {
    match v {
        Value::String(s) if !s.is_empty() => {
            parse_date(s).map_or(Value::Null, |ms| iso_ms(ms).into())
        }
        Value::Number(n) => n.as_f64().map_or(Value::Null, |f| iso_ms(f as i64).into()),
        _ => Value::Null,
    }
}
/// Milliseconds of a database time, if any.
pub fn ms_of(v: &Value) -> Option<i64> {
    v.as_str().and_then(parse_date)
}
/// A `date` column (or a Date) as "YYYY-MM-DD".
pub fn day_of(v: &Value) -> String {
    slice16(&txt(v), 10)
}

// ---- ids, hashes, urls ----------------------------------------------------------------------------------------------

fn rand36(n: usize) -> String {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).expect("the system random number source failed");
    b.iter()
        .map(|x| char::from_digit(u32::from(*x) % 36, 36).unwrap_or('0'))
        .collect()
}
fn base36(mut n: u64) -> String {
    if n == 0 {
        return "0".into();
    }
    let mut out = vec![];
    while n > 0 {
        out.push(char::from_digit((n % 36) as u32, 36).unwrap_or('0'));
        n /= 36;
    }
    out.iter().rev().collect()
}
/// A person-made row id: `an_k3j9x0a1lq2z` (Node `rid`).
pub fn rid(prefix: &str, now_ms: i64) -> String {
    let t = base36(now_ms.max(0) as u64);
    format!("{prefix}_{}{}", rand36(8), &t[t.len().saturating_sub(4)..])
}
/// `${p}_${randomBytes(10).toString("hex")}`.
pub fn hex_id(prefix: &str, bytes: usize) -> String {
    let mut b = vec![0u8; bytes];
    getrandom::fill(&mut b).expect("the system random number source failed");
    format!("{prefix}_{}", hex::encode(b))
}
/// Node's `keyOf`: a short base-36 hash of the lower-cased text.
pub fn key_of(x: &str) -> String {
    let mut h: u32 = 0;
    for c in x.to_lowercase().chars() {
        let mut buf = [0u16; 2];
        let unit = c.encode_utf16(&mut buf)[0];
        h = h.wrapping_mul(31).wrapping_add(u32::from(unit));
    }
    base36(u64::from(h))
}
/// sha256 hex of the trimmed, lower-cased text.
pub fn sha(e: &str) -> String {
    hex::encode(Sha256::digest(e.trim().to_lowercase().as_bytes()))
}
/// The host of a link or bare domain, lower case, without "www." ("" when it isn't one).
pub fn host_of(u: &str) -> String {
    static SCHEME: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^https?://"));
    let full = if SCHEME.is_match(u) {
        u.to_owned()
    } else {
        format!("https://{u}")
    };
    url::Url::parse(full.trim())
        .ok()
        .and_then(|x| x.host_str().map(str::to_lowercase))
        .map(|h| h.strip_prefix("www.").map(str::to_owned).unwrap_or(h))
        .unwrap_or_default()
}
/// JS `encodeURIComponent`.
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
/// JS `decodeURIComponent` (None where JavaScript throws).
pub fn decode_uri_component(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Strip a code fence and parse the first JSON object in a reply (Node `jsonOf`).
pub fn json_of(raw: &str) -> Option<Value> {
    static FENCE: LazyLock<Regex> = LazyLock::new(|| re(r"^```[a-z]*\n?|```\s*$"));
    let t = FENCE.replace_all(raw, "");
    let t = t.trim();
    let (a, b) = (t.find('{')?, t.rfind('}')?);
    if b <= a {
        return None;
    }
    serde_json::from_str(&t[a..=b]).ok()
}
/// `raw.replace(/^```[a-z]*\n?|```\s*$/g, "")` (the fence off a reply).
pub fn unfence(raw: &str) -> String {
    static FENCE: LazyLock<Regex> = LazyLock::new(|| re(r"^```[a-z]*\n?|```\s*$"));
    FENCE.replace_all(raw, "").into_owned()
}
/// Long dashes as commas (`.replace(/[—–]/g, ",")`).
pub fn no_dashes(s: &str) -> String {
    s.replace(['—', '–'], ",")
}
/// Unique, keeping the first of each.
pub fn uniq(v: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    v.into_iter().filter(|x| seen.insert(x.clone())).collect()
}
