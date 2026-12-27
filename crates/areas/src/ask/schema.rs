//! A small stand-in for the zod schemas the Ask engine checks the AI's replies with: types, lengths (in UTF-16
//! units, as JavaScript counts), item counts and defaults for missing fields. Unknown fields are dropped (zod strips).
use serde_json::{Map, Value, json};

pub enum Sch {
    /// A string `min..=max` long; `def` fills a missing field.
    Str {
        min: usize,
        max: usize,
        def: Option<&'static str>,
    },
    /// An array of `item`, `min..=max` items; `def` fills a missing field with `[]`.
    Arr {
        item: Box<Sch>,
        min: usize,
        max: usize,
        def: bool,
    },
    Obj(Vec<(&'static str, Sch)>),
    /// `z.record(z.string(), z.unknown()).default({})`.
    Rec,
}

pub fn s(min: usize, max: usize) -> Sch {
    Sch::Str {
        min,
        max,
        def: None,
    }
}
pub fn s_or(max: usize, def: &'static str) -> Sch {
    Sch::Str {
        min: 0,
        max,
        def: Some(def),
    }
}
pub fn arr(item: Sch, min: usize, max: usize) -> Sch {
    Sch::Arr {
        item: Box::new(item),
        min,
        max,
        def: false,
    }
}
pub fn arr_or(item: Sch, max: usize) -> Sch {
    Sch::Arr {
        item: Box::new(item),
        min: 0,
        max,
        def: true,
    }
}
pub fn obj(fields: Vec<(&'static str, Sch)>) -> Sch {
    Sch::Obj(fields)
}

fn kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn walk(v: Option<&Value>, sch: &Sch, path: &str, issues: &mut Vec<String>) -> Value {
    let at = |p: &str| {
        if p.is_empty() {
            String::new()
        } else {
            p.to_owned()
        }
    };
    match (sch, v) {
        (Sch::Str { def: Some(d), .. }, None) => json!(d),
        (Sch::Arr { def: true, .. }, None) => json!([]),
        (Sch::Rec, None) => json!({}),
        (Sch::Str { min, max, .. }, Some(Value::String(t))) => {
            let n = t.encode_utf16().count();
            if n < *min {
                issues.push(format!(
                    "{}: Too small: expected string to have >={min} characters",
                    at(path)
                ));
            } else if n > *max {
                issues.push(format!(
                    "{}: Too big: expected string to have <={max} characters",
                    at(path)
                ));
            }
            Value::String(t.clone())
        }
        (Sch::Arr { item, min, max, .. }, Some(Value::Array(a))) => {
            if a.len() < *min {
                issues.push(format!(
                    "{}: Too small: expected array to have >={min} items",
                    at(path)
                ));
            } else if a.len() > *max {
                issues.push(format!(
                    "{}: Too big: expected array to have <={max} items",
                    at(path)
                ));
            }
            Value::Array(
                a.iter()
                    .enumerate()
                    .map(|(i, x)| {
                        let p = if path.is_empty() {
                            i.to_string()
                        } else {
                            format!("{path}.{i}")
                        };
                        walk(Some(x), item, &p, issues)
                    })
                    .collect(),
            )
        }
        (Sch::Obj(fields), Some(Value::Object(o))) => {
            let mut out = Map::new();
            for (k, f) in fields {
                let p = if path.is_empty() {
                    (*k).to_owned()
                } else {
                    format!("{path}.{k}")
                };
                out.insert((*k).to_owned(), walk(o.get(*k), f, &p, issues));
            }
            Value::Object(out)
        }
        (Sch::Rec, Some(Value::Object(o))) => Value::Object(o.clone()),
        (sch, v) => {
            let want = match sch {
                Sch::Str { .. } => "string",
                Sch::Arr { .. } => "array",
                Sch::Obj(_) | Sch::Rec => "object",
            };
            issues.push(format!(
                "{}: Invalid input: expected {want}, received {}",
                at(path),
                v.map_or("undefined", kind)
            ));
            Value::Null
        }
    }
}

/// zod's `safeParse`: the cleaned value, or the first few problems ("path: message; …").
pub fn parse(v: &Value, sch: &Sch) -> Result<Value, String> {
    let mut issues = vec![];
    let out = walk(Some(v), sch, "", &mut issues);
    if issues.is_empty() {
        Ok(out)
    } else {
        Err(issues.into_iter().take(6).collect::<Vec<_>>().join("; "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_bounds_and_stripping() {
        let sch = obj(vec![
            ("a", s(1, 3)),
            ("b", s_or(5, "x")),
            ("c", arr_or(obj(vec![("k", s(1, 9))]), 2)),
            ("r", Sch::Rec),
        ]);
        assert_eq!(
            parse(&json!({"a":"ab","extra":1}), &sch),
            Ok(json!({"a":"ab","b":"x","c":[],"r":{}}))
        );
        let e = parse(&json!({"a":"","c":[{"k":1},{},{}]}), &sch).expect_err("invalid");
        assert!(e.starts_with("a: Too small"), "{e}");
        assert!(e.contains("c: Too big"), "{e}");
        assert!(e.contains("c.0.k: Invalid input: expected string, received number"));
        assert!(
            parse(&json!({"a":"ab","b":null}), &sch).is_err(),
            "null isn't missing"
        );
    }
}
