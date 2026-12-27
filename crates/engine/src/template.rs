//! Template references preserve JSON types when the entire string is one reference.
use crate::{Result, RowValues, bad, text};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;
static REF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\{\{\s*([A-Za-z0-9_]+(?:\.[A-Za-z0-9_]+)*)\s*\}\}").expect("constant regex")
});
static CODE_REF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"\brow\s*(?:\.\s*([A-Za-z_][A-Za-z0-9_]*)|\[\s*["']([A-Za-z_][A-Za-z0-9_]*)["']\s*\])"#,
    )
    .expect("constant regex")
});
pub fn refs_in(v: &Value) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::String(s) => {
                for m in REF.captures_iter(s) {
                    let k = m[1].split('.').next().unwrap_or("").to_owned();
                    if !out.contains(&k) {
                        out.push(k);
                    }
                }
            }
            Value::Array(a) => {
                for v in a {
                    walk(v, out)
                }
            }
            Value::Object(o) => {
                for v in o.values() {
                    walk(v, out)
                }
            }
            _ => (),
        }
    }
    let mut out = vec![];
    walk(v, &mut out);
    out
}
pub fn code_refs(code: &str) -> Vec<String> {
    let mut out = vec![];
    for m in CODE_REF.captures_iter(code) {
        let k = m
            .get(1)
            .or_else(|| m.get(2))
            .map_or("", |m| m.as_str())
            .to_owned();
        if !out.contains(&k) {
            out.push(k)
        }
    }
    out
}
pub fn step_refs(kind: &str, config: &Value, condition: Option<&str>) -> Vec<String> {
    let mut out = refs_in(config);
    for k in refs_in(&json!(condition.unwrap_or("")))
        .into_iter()
        .chain(if kind == "code" {
            code_refs(config["code"].as_str().unwrap_or(""))
        } else {
            vec![]
        })
    {
        if !out.contains(&k) {
            out.push(k)
        }
    }
    out.retain(|k| !["_source", "__value", "secret", "row_id"].contains(&k.as_str()));
    out
}
pub fn lookup<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(value, |v, k| match v {
        Value::Array(a) => k.parse::<usize>().ok().and_then(|i| a.get(i)),
        _ => v.get(k),
    })
}
pub fn render(v: &Value, row: &RowValues) -> Value {
    render_opt(v, row).unwrap_or(Value::Null)
}
/// `None` is JavaScript's `undefined`: a `{{ref}}` to something the row doesn't have. Inside an object the key is
/// left out (as Node's input check sees it), so an optional input stays optional instead of arriving as null.
fn render_opt(v: &Value, row: &RowValues) -> Option<Value> {
    Some(match v {
        Value::String(s) => {
            let obj = Value::Object(row.clone());
            if let Some(m) = REF.captures(s)
                && m.get(0).is_some_and(|m| m.as_str() == s)
            {
                return lookup(&obj, &m[1]).cloned();
            }
            json!(
                REF.replace_all(s, |m: &regex::Captures<'_>| {
                    lookup(&obj, &m[1])
                        .map(|v| {
                            if v.is_object() || v.is_array() {
                                v.to_string()
                            } else {
                                text(v)
                            }
                        })
                        .unwrap_or_default()
                })
                .into_owned()
            )
        }
        Value::Array(a) => Value::Array(a.iter().map(|v| render(v, row)).collect()),
        Value::Object(o) => Value::Object(
            o.iter()
                .filter_map(|(k, v)| render_opt(v, row).map(|v| (k.clone(), v)))
                .collect(),
        ),
        _ => v.clone(),
    })
}
pub fn is_truthy(v: &Value) -> bool {
    !v.is_null() && v != false && v != 0 && v != 0.0 && v != ""
}
/// Small bounded expression evaluator. Unsupported JavaScript fails explicitly; see CHANGES.md.
pub fn eval_formula(expr: &str, row: &RowValues) -> Result<Value> {
    if expr.len() > 65536 {
        return Err(bad("Expression too large"));
    }
    eval(expr.trim(), row, 0)
}
fn split_op<'a>(s: &'a str, op: &str) -> Option<(&'a str, &'a str)> {
    let mut depth = 0i32;
    let mut quote = None;
    let mut escape = false;
    for (i, c) in s.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        if c == '\\' && quote.is_some() {
            escape = true;
            continue;
        }
        if let Some(q) = quote {
            if c == q {
                quote = None
            }
            continue;
        }
        if c == '\'' || c == '"' {
            quote = Some(c);
            continue;
        }
        if matches!(c, '(' | '[' | '{') {
            depth += 1
        }
        if matches!(c, ')' | ']' | '}') {
            depth -= 1
        }
        if depth == 0 && s[i..].starts_with(op) {
            return Some((&s[..i], &s[i + op.len()..]));
        }
    }
    None
}
fn eval(s: &str, row: &RowValues, depth: usize) -> Result<Value> {
    if depth > 64 {
        return Err(bad("Expression nesting limit exceeded"));
    }
    let s = s.trim();
    let next = |s| eval(s, row, depth + 1);
    for op in [
        "||", "&&", "!==", "===", "!=", "==", ">=", "<=", ">", "<", " + ", " - ", " * ", " / ",
    ] {
        if let Some((a, b)) = split_op(s, op) {
            let a = next(a)?;
            if op == "||" {
                return if is_truthy(&a) { Ok(a) } else { next(b) };
            }
            if op == "&&" {
                return if !is_truthy(&a) { Ok(a) } else { next(b) };
            }
            let b = next(b)?;
            return Ok(match op {
                "===" | "==" => json!(a == b),
                "!==" | "!=" => json!(a != b),
                ">=" => json!(number(&a) >= number(&b)),
                "<=" => json!(number(&a) <= number(&b)),
                ">" => json!(number(&a) > number(&b)),
                "<" => json!(number(&a) < number(&b)),
                " + " if a.is_string() || b.is_string() => {
                    json!(format!("{}{}", text(&a), text(&b)))
                }
                " + " => json!(number(&a) + number(&b)),
                " - " => json!(number(&a) - number(&b)),
                " * " => json!(number(&a) * number(&b)),
                _ => json!(number(&a) / number(&b)),
            });
        }
    }
    if let Some(s) = s.strip_prefix('!') {
        return Ok(json!(!is_truthy(&next(s)?)));
    }
    if s.starts_with('(') && s.ends_with(')') {
        return next(&s[1..s.len() - 1]);
    }
    if s.starts_with("{{") && s.ends_with("}}") {
        return Ok(render(&json!(s), row));
    }
    if s.starts_with('"') || s == "true" || s == "false" || s == "null" || s.parse::<f64>().is_ok()
    {
        return serde_json::from_str(s).map_err(Into::into);
    }
    if s.starts_with('\'') && s.ends_with('\'') {
        return Ok(json!(s[1..s.len() - 1].replace("\\'", "'")));
    }
    if s == "undefined" {
        return Ok(Value::Null);
    }
    if s == "row" {
        return Ok(Value::Object(row.clone()));
    }
    if let Some(p) = s.strip_prefix("row.") {
        return Ok(lookup(&Value::Object(row.clone()), p)
            .cloned()
            .unwrap_or(Value::Null));
    }
    if let Some(i) = s.find('(')
        && s.ends_with(')')
    {
        let f = s[..i].trim();
        let inside = &s[i + 1..s.len() - 1];
        let mut rest = inside;
        let mut args = vec![];
        while let Some((a, b)) = split_op(rest, ",") {
            args.push(next(a)?);
            rest = b
        }
        if !rest.trim().is_empty() {
            args.push(next(rest)?)
        }
        let v = args.first().cloned().unwrap_or(Value::Null);
        let t = text(&v);
        return Ok(match f {
            "lower" => json!(t.to_lowercase()),
            "upper" => json!(t.to_uppercase()),
            "trim" => json!(t.trim()),
            "firstName" => json!(t.split_whitespace().next().unwrap_or("")),
            "domain" => json!(
                t.trim_start_matches("https://")
                    .trim_start_matches("http://")
                    .trim_start_matches("www.")
                    .split('/')
                    .next()
                    .unwrap_or("")
                    .to_lowercase()
            ),
            "num" | "Number" => json!(number(&v)),
            "String" => json!(text(&v)),
            "wordCount" => json!(t.split_whitespace().count()),
            "coalesce" => args
                .into_iter()
                .find(|v| !v.is_null() && v != "")
                .unwrap_or(Value::Null),
            "between" => json!(
                number(&v) >= args.get(1).map_or(0., number)
                    && number(&v) <= args.get(2).map_or(0., number)
            ),
            "isFreeMail" => json!(
                Regex::new(r"(?i)@(gmail|yahoo|hotmail|outlook|icloud|proton)\.")
                    .expect("constant regex")
                    .is_match(&t)
            ),
            "includesAny" => json!(args.get(1).and_then(Value::as_array).is_some_and(|a| {
                a.iter()
                    .any(|v| t.to_lowercase().contains(&text(v).to_lowercase()))
            })),
            _ => return Err(bad(format!("Unsupported formula function {f}"))),
        });
    }
    Err(bad(format!("Unsupported formula expression: {s}")))
}
fn number(v: &Value) -> f64 {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        .unwrap_or(0.)
}
pub fn truthy(expr: Option<&str>, row: &RowValues) -> bool {
    expr.filter(|s| !s.is_empty())
        .is_none_or(|s| eval_formula(s, row).is_ok_and(|v| is_truthy(&v)))
}
pub fn eval_code(code: &str, row: &RowValues) -> Result<Value> {
    let s = code
        .trim()
        .strip_prefix("return ")
        .ok_or_else(|| bad("Unsupported code body"))?
        .trim_end_matches(';')
        .trim();
    eval_formula(s, row)
}
pub fn readable(expr: Option<&str>) -> String {
    let s = expr.unwrap_or("");
    let has = Regex::new(r"!!\{\{\s*(\w+)(?:\.(\w+))?\s*\}\}").expect("constant regex");
    let s = has.replace_all(s, |c: &regex::Captures<'_>| {
        format!(
            "has {}{}",
            &c[1],
            c.get(2)
                .filter(|m| !["label", "verdict", "name", "email"].contains(&m.as_str()))
                .map_or(String::new(), |m| format!(" {}", m.as_str()))
        )
    });
    let s = REF.replace_all(&s, |c: &regex::Captures<'_>| {
        c[1].split('.').next().unwrap_or("").to_owned()
    });
    s.replace("!==", " is not ")
        .replace("===", " is ")
        .replace("&&", " and ")
        .replace("||", " or ")
        .replace('\'', "")
        .replace('_', " ")
        .replace(['(', ')'], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
