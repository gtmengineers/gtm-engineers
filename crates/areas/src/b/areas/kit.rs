//! What every area builder uses: its fixtures, the toolkit that wraps an answer (version, stamp, paging), and
//! JavaScript's own rules for the expressions the builders are written in (a missing field is `undefined`, arithmetic
//! on it is NaN, a template writes "undefined", reading a field of nothing throws).
use crate::toolkit::js;
use serde_json::{Map, Value, json};

/// The app's `PAGE`.
pub const PAGE: f64 = 50.0;

/// A builder threw (the app's TypeError): the route answers 500.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crash(pub String);
/// Why a builder gave no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fail {
    /// It threw (the route answers 500).
    Crash(String),
    /// The item isn't the company's (404 with these words; the app throws here, see contracts/parity/areas).
    NotFound(String),
    /// What was asked can't be done, in plain words (400; the app throws here too).
    Bad(String),
}
impl From<Crash> for Fail {
    fn from(c: Crash) -> Self {
        Fail::Crash(c.0)
    }
}
/// A builder's answer.
pub type Out = Result<Value, Fail>;

/// What kind of handler is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Views,
    Things,
    Lists,
    Actions,
}

/// An area's fixtures: every export of its data module by name (a company's records laid over the emptied shapes).
#[derive(Debug, Clone, Default)]
pub struct Fx(pub Map<String, Value>);
impl Fx {
    /// `F.NAME` (Null when the company has none and the module had nothing: `undefined`).
    pub fn v(&self, k: &str) -> &Value {
        self.0.get(k).unwrap_or(&NULL)
    }
    /// `F.NAME` as a list (empty when it isn't one).
    pub fn a(&self, k: &str) -> &[Value] {
        a(self.v(k))
    }
}

/// How an answer is wrapped: the area's version and when it changed, and the clock.
#[derive(Debug, Clone)]
pub struct Tk {
    pub version: i64,
    pub updated_at: String,
    pub now_ms: f64,
}
impl Tk {
    /// `page(summary, rows)`.
    pub fn page(&self, summary: Value, rows: Vec<Value>) -> Value {
        self.page_next(summary, rows, Value::Null)
    }
    fn page_next(&self, summary: Value, rows: Vec<Value>, next: Value) -> Value {
        json!({ "version": self.version, "summary": summary, "rows": rows, "nextCursor": next, "updatedAt": self.updated_at })
    }
    /// `pageOf(summary, all, q)`: PAGE rows from `q.cursor` (`Number(cursor) || 0`), and the next cursor.
    pub fn page_of(&self, summary: Value, all: Vec<Value>, cursor: &Value) -> Value {
        let from = {
            let x = if cursor.is_null() {
                0.0
            } else {
                js::to_number(cursor)
            };
            if x.is_nan() { 0.0 } else { x }
        };
        let len = all.len();
        let (s, e) = (slice_at(from, len), slice_at(from + PAGE, len));
        let next = if from + PAGE < len as f64 {
            Value::String(js::num_str(from + PAGE))
        } else {
            Value::Null
        };
        let rows = if s < e {
            all.into_iter().skip(s).take(e - s).collect()
        } else {
            vec![]
        };
        self.page_next(summary, rows, next)
    }
}
/// Where `Array.prototype.slice` puts an index.
pub fn slice_at(x: f64, len: usize) -> usize {
    let l = len as f64;
    let i = if x.is_infinite() { x } else { x.trunc() };
    let r = if i < 0.0 { (l + i).max(0.0) } else { i.min(l) };
    r as usize
}
/// `xs.slice(from, to)` (negative counts from the end).
pub fn slice(xs: &[Value], from: f64, to: Option<f64>) -> Vec<Value> {
    let s = slice_at(from, xs.len());
    let e = to.map_or(xs.len(), |t| slice_at(t, xs.len()));
    if s < e { xs[s..e].to_vec() } else { vec![] }
}

pub static NULL: Value = Value::Null;

/// `v?.[k]`: a field (Null when missing or `v` isn't an object).
pub fn g<'a>(v: &'a Value, k: &str) -> &'a Value {
    match v {
        Value::Object(m) => m.get(k).unwrap_or(&NULL),
        _ => &NULL,
    }
}
/// `v.k` where `v` may be undefined: throws as JavaScript does.
pub fn p<'a>(v: &'a Value, k: &str) -> Result<&'a Value, Crash> {
    if v.is_null() {
        Err(Crash(format!(
            "Cannot read properties of undefined (reading '{k}')"
        )))
    } else {
        Ok(g(v, k))
    }
}
/// A list (empty when it isn't one).
pub fn a(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
/// `xs[i]` (Null past the end).
pub fn at(xs: &[Value], i: usize) -> &Value {
    xs.get(i).unwrap_or(&NULL)
}
/// `xs.at(-k)`.
pub fn from_end(xs: &[Value], k: usize) -> &Value {
    if k <= xs.len() {
        &xs[xs.len() - k]
    } else {
        &NULL
    }
}
/// A number in arithmetic (`undefined` is NaN).
pub fn n(v: &Value) -> f64 {
    if v.is_null() {
        f64::NAN
    } else {
        js::to_number(v)
    }
}
/// A number as JSON writes it.
pub fn jn(x: f64) -> Value {
    js::jnum(x)
}
/// `${v}` in a template.
pub fn t(v: &Value) -> String {
    js::tpl(v)
}
/// `v === "text"`.
pub fn is(v: &Value, s: &str) -> bool {
    v.as_str() == Some(s)
}
pub fn truthy(v: &Value) -> bool {
    js::truthy(v)
}
/// `a ?? b`.
pub fn or<'a>(v: &'a Value, b: &'a Value) -> &'a Value {
    if v.is_null() { b } else { v }
}
/// `xs.filter(f).length`.
pub fn count(xs: &[Value], f: impl Fn(&Value) -> bool) -> usize {
    xs.iter().filter(|x| f(x)).count()
}
/// `xs.reduce((s, x) => s + f(x), 0)`.
pub fn sum(xs: &[Value], f: impl Fn(&Value) -> f64) -> f64 {
    xs.iter().fold(0.0, |s, x| s + f(x))
}
/// `{ ...v, k: x, … }` (a value that isn't an object spreads to nothing).
pub fn with(v: &Value, pairs: Vec<(&str, Value)>) -> Value {
    let mut m = match v {
        Value::Object(m) => m.clone(),
        _ => Map::new(),
    };
    for (k, x) in pairs {
        m.insert(k.to_owned(), x);
    }
    Value::Object(m)
}
/// `{ ...v }` with `k` left out when it's `undefined` (Null here), as JSON leaves it out.
pub fn put(m: &mut Map<String, Value>, k: &str, x: Value) {
    m.insert(k.to_owned(), x);
}
/// An object from pairs, leaving out the `undefined` (None) ones.
pub fn obj(pairs: Vec<(&str, Option<Value>)>) -> Value {
    let mut m = Map::new();
    for (k, x) in pairs {
        if let Some(x) = x {
            m.insert(k.to_owned(), x);
        }
    }
    Value::Object(m)
}
/// Some(v) unless it's `undefined` (Null).
pub fn def(v: &Value) -> Option<Value> {
    (!v.is_null()).then(|| v.clone())
}
/// `xs.find(f)`.
pub fn find(xs: &[Value], f: impl Fn(&Value) -> bool) -> &Value {
    xs.iter().find(|x| f(x)).unwrap_or(&NULL)
}
/// `xs.findIndex(f)` (-1 when none).
pub fn find_index(xs: &[Value], f: impl Fn(&Value) -> bool) -> i64 {
    xs.iter().position(f).map_or(-1, |i| i as i64)
}
/// `xs.includes(v)` (strict equality).
pub fn includes(xs: &[Value], v: &Value) -> bool {
    xs.iter().any(|x| js::strict_eq(x, v))
}
/// `new Set(xs).size` for plain values (strings, numbers).
pub fn distinct(xs: impl IntoIterator<Item = Value>) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    for x in xs {
        let seen = out.iter().any(|y| match (y, &x) {
            (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
            (Value::Array(_) | Value::Object(_), _) => false,
            _ => *y == x,
        });
        if !seen || matches!(x, Value::Array(_) | Value::Object(_)) {
            out.push(x);
        }
    }
    out
}
/// `s.split(sep)` (on a string; anything else throws).
pub fn split(v: &Value, sep: &str) -> Result<Vec<String>, Crash> {
    match v {
        Value::String(s) => Ok(s.split(sep).map(str::to_owned).collect()),
        Value::Null => Err(Crash(
            "Cannot read properties of undefined (reading 'split')".into(),
        )),
        _ => Err(Crash("split is not a function".into())),
    }
}
/// `s.split(sep)[0]` as a value (a string always has a first part).
pub fn first_part(v: &Value, sep: &str) -> Result<Value, Crash> {
    Ok(Value::String(split(v, sep)?.swap_remove(0)))
}
/// A string's method on a value that may not be one (`toLowerCase`, `trim`…).
pub fn text<'a>(v: &'a Value, method: &str) -> Result<&'a str, Crash> {
    match v {
        Value::String(s) => Ok(s),
        Value::Null => Err(Crash(format!(
            "Cannot read properties of undefined (reading '{method}')"
        ))),
        _ => Err(Crash(format!("v.{method} is not a function"))),
    }
}
/// `n.toLocaleString("en-US")` on a value (a string stays itself; undefined throws).
pub fn locale(v: &Value) -> Result<String, Crash> {
    match v {
        Value::Number(x) => Ok(js::locale(x.as_f64().unwrap_or(f64::NAN))),
        Value::String(s) => Ok(s.clone()),
        Value::Bool(b) => Ok(b.to_string()),
        Value::Null => Err(Crash(
            "Cannot read properties of undefined (reading 'toLocaleString')".into(),
        )),
        _ => Ok(js::string(v)),
    }
}
/// `x.toFixed(d)` on a number value (anything else throws).
pub fn fixed(v: &Value, d: usize) -> Result<String, Crash> {
    match v {
        Value::Number(x) => Ok(to_fixed(x.as_f64().unwrap_or(f64::NAN), d)),
        Value::Null => Err(Crash(
            "Cannot read properties of undefined (reading 'toFixed')".into(),
        )),
        _ => Err(Crash("toFixed is not a function".into())),
    }
}
/// `x.toFixed(d)` (NaN writes "NaN").
pub fn to_fixed(x: f64, d: usize) -> String {
    if x.is_nan() {
        "NaN".into()
    } else if x.is_infinite() {
        if x > 0.0 { "Infinity" } else { "-Infinity" }.into()
    } else {
        js::to_fixed(x, d)
    }
}
/// `$` and two decimals.
pub fn usd2(x: f64) -> String {
    format!("${}", to_fixed(x, 2))
}

/// A table column: `{ id, label, kind, width, num }`.
pub fn col(id: &str, label: &str, kind: &str, width: i64, num: bool) -> Value {
    json!({ "id": id, "label": label, "kind": kind, "width": width, "num": num })
}
/// Table rows from plain objects: `{ id: "r<n>", cells: each value as String(v) }`.
pub fn rows_of(list: &[Value]) -> Vec<Value> {
    list.iter()
        .enumerate()
        .map(|(i, x)| {
            let cells: Map<String, Value> = match x {
                Value::Object(m) => m
                    .iter()
                    .map(|(k, v)| (k.clone(), Value::String(t(v))))
                    .collect(),
                _ => Map::new(),
            };
            json!({ "id": format!("r{}", i + 1), "cells": cells })
        })
        .collect()
}
/// A table's summary: `{ name, noun, total, columns }`.
pub fn table_summary(name: &str, noun: [&str; 2], total: Value, columns: Vec<Value>) -> Value {
    json!({ "name": name, "noun": noun, "total": total, "columns": columns })
}
/// The media agents' `tablePage` (all rows in one page).
pub fn table_page(
    tk: &Tk,
    name: &str,
    noun: [&str; 2],
    columns: Vec<Value>,
    list: &[Value],
) -> Value {
    table_page_of(tk, name, noun, columns, list, list.len())
}
/// The media agents' `tablePage` with its own total.
pub fn table_page_of(
    tk: &Tk,
    name: &str,
    noun: [&str; 2],
    columns: Vec<Value>,
    list: &[Value],
    total: usize,
) -> Value {
    tk.page(
        table_summary(name, noun, jn(total as f64), columns),
        rows_of(list),
    )
}

/// What JSON.stringify writes for numbers: whole numbers without ".0", NaN and infinities as null (in place).
pub fn normalize(v: &mut Value) {
    match v {
        Value::Number(x) => {
            if x.as_i64().is_none() && x.as_u64().is_none() {
                *v = jn(x.as_f64().unwrap_or(f64::NAN));
            }
        }
        Value::Array(xs) => xs.iter_mut().for_each(normalize),
        Value::Object(m) => m.values_mut().for_each(normalize),
        _ => {}
    }
}

/// The media agents' shared views (`lib/views/media.ts`): `<agent>.home` from the Work rows.
pub fn media_home(tk: &Tk, work: &[Value]) -> Value {
    let k = |grp: &str| jn(count(work, |w| is(g(w, "group"), grp)) as f64);
    tk.page(
        json!({ "needs": k("needs"), "running": k("running"), "waiting": k("waiting"), "scheduled": k("scheduled"), "done": k("done"), "total": work.len() }),
        work.to_vec(),
    )
}
/// `<agent>.profile` from the media profiles (a missing one is left out of the summary).
pub fn media_profile(tk: &Tk, f: &Fx, key: &str) -> Value {
    tk.page(
        obj(vec![("profile", def(g(f.v("MEDIA_PROFILES"), key)))]),
        vec![],
    )
}
