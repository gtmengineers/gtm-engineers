//! Small JavaScript-semantics helpers for reading and writing the ABM document as `serde_json::Value`
//! (truthiness, `String(x)`, number printing, `new Date(..).getTime()`, `toISOString()`).

use chrono::{DateTime, NaiveDate, NaiveDateTime, TimeZone, Utc};
use serde_json::{Map, Value};

pub const DAY: f64 = 864e5;

/// JS truthiness (a missing key is `undefined`, so falsy).
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// `undefined` or `null` (what `??` skips).
pub fn nullish(v: &Value) -> bool {
    v.is_null()
}

/// JS number printing: integers without a decimal point.
pub fn num(f: f64) -> String {
    if f.is_nan() {
        "NaN".into()
    } else if f.is_infinite() {
        if f > 0.0 { "Infinity" } else { "-Infinity" }.into()
    } else if f == f.trunc() && f.abs() < 1e21 {
        format!("{}", f as i64)
    } else {
        format!("{f}")
    }
}

/// `String(v)` / template interpolation.
pub fn s(v: &Value) -> String {
    match v {
        Value::Null => "undefined".into(),
        Value::String(x) => x.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => num(n.as_f64().unwrap_or(f64::NAN)),
        Value::Array(a) => a
            .iter()
            .map(|x| if x.is_null() { String::new() } else { s(x) })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

/// A string field, or "" when it isn't a string.
pub fn st(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

pub fn f(v: &Value) -> Option<f64> {
    v.as_f64()
}

/// `new Date(v).getTime()`: NaN when missing or unreadable.
pub fn time(v: &Value) -> f64 {
    match v {
        Value::String(x) => parse_date(x),
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        _ => f64::NAN,
    }
}

/// `s ? new Date(s).getTime() : 0` (the interpreter's `ms`).
pub fn ms(v: &Value) -> f64 {
    if truthy(v) { time(v) } else { 0.0 }
}

pub fn parse_date(x: &str) -> f64 {
    let x = x.trim();
    if let Ok(d) = DateTime::parse_from_rfc3339(x) {
        return d.timestamp_millis() as f64;
    }
    if let Ok(d) = NaiveDate::parse_from_str(x, "%Y-%m-%d") {
        return d.and_hms_opt(0, 0, 0).map_or(f64::NAN, |t| {
            Utc.from_utc_datetime(&t).timestamp_millis() as f64
        });
    }
    for fmt in ["%Y-%m-%dT%H:%M:%S%.f", "%Y-%m-%dT%H:%M"] {
        if let Ok(t) = NaiveDateTime::parse_from_str(x, fmt) {
            return Utc.from_utc_datetime(&t).timestamp_millis() as f64;
        }
    }
    f64::NAN
}

/// `new Date(t).toISOString()`.
pub fn iso(t: f64) -> String {
    Utc.timestamp_millis_opt(t as i64)
        .single()
        .map(|d| d.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())
        .unwrap_or_default()
}

/// `Math.round` (half up).
pub fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// `Math.max(0, x)`: NaN stays NaN.
pub fn max0(x: f64) -> f64 {
    if x.is_nan() { x } else { x.max(0.0) }
}

/// The array at `v`, or empty.
pub fn arr(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// `o[k] ??= init` then a mutable reference to it (an object field).
pub fn ensure<'a>(o: &'a mut Value, k: &str, init: Value) -> &'a mut Value {
    if !o.is_object() {
        *o = Value::Object(Map::new());
    }
    let m = o.as_object_mut().expect("object");
    let e = m.entry(k.to_owned()).or_insert(Value::Null);
    if e.is_null() {
        *e = init;
    }
    e
}

/// `o[k] ??= []` and the array.
pub fn ensure_arr<'a>(o: &'a mut Value, k: &str) -> &'a mut Vec<Value> {
    let v = ensure(o, k, Value::Array(vec![]));
    if !v.is_array() {
        *v = Value::Array(vec![]);
    }
    v.as_array_mut().expect("array")
}

/// Build an object from pairs, leaving out `undefined` (null) values as JSON.stringify does for `undefined`.
pub fn obj(pairs: Vec<(&str, Value)>) -> Value {
    let mut m = Map::new();
    for (k, v) in pairs {
        if !v.is_null() {
            m.insert(k.to_owned(), v);
        }
    }
    Value::Object(m)
}

/// `JSON.stringify` with JS number printing (keys in their stored order).
pub fn stringify(v: &Value) -> String {
    let mut out = String::new();
    write(v, &mut out);
    out
}
fn write(v: &Value, out: &mut String) {
    match v {
        Value::Number(n) => out.push_str(&num(n.as_f64().unwrap_or(f64::NAN))),
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(x, out);
            }
            out.push(']');
        }
        Value::Object(m) => {
            out.push('{');
            for (i, (k, x)) in m.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String(k.clone()).to_string());
                out.push(':');
                write(x, out);
            }
            out.push('}');
        }
        other => out.push_str(&other.to_string()),
    }
}
