//! Golden cases recorded from the app's own engine (golden.json, written by golden.ts against lib/store with a fixed
//! clock, seed and time zone): each step's answer, the jobs it asked for and the state after it.
use super::*;

/// The state a golden case ends with: its starting workspace with the recorded changes put back.
fn expected(before: &Value, diff: &Value) -> Value {
    let mut s = before.clone();
    for (k, v) in diff.as_object().into_iter().flatten() {
        if k == "pages" && v.get("ids").is_some() {
            let pages: Vec<Value> = list(&v["ids"])
                .iter()
                .map(|id| {
                    list(&v["changed"])
                        .iter()
                        .chain(list(&before["pages"]).iter())
                        .find(|p| &p["id"] == id)
                        .cloned()
                        .unwrap_or(Value::Null)
                })
                .collect();
            set(&mut s, k, Value::Array(pages));
        } else {
            set(&mut s, k, v.clone());
        }
    }
    s
}
/// Equal as saved JSON: key order doesn't count, and a key that's gone equals one set to null.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => x.keys().chain(y.keys()).all(|k| {
            same(
                x.get(k).unwrap_or(&Value::Null),
                y.get(k).unwrap_or(&Value::Null),
            )
        }),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b))
        }
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        _ => a == b,
    }
}
/// Where two values first differ (for the failure message).
fn first_diff(a: &Value, b: &Value, at: &str) -> String {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for k in x.keys().chain(y.keys()) {
                let (p, q) = (
                    x.get(k).unwrap_or(&Value::Null),
                    y.get(k).unwrap_or(&Value::Null),
                );
                if !same(p, q) {
                    return first_diff(p, q, &format!("{at}.{k}"));
                }
            }
            String::new()
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                if !same(p, q) {
                    return first_diff(p, q, &format!("{at}[{i}]"));
                }
            }
            String::new()
        }
        _ => format!(
            "{at}: app {} · rust {}",
            js::slice(&b.to_string(), 400),
            js::slice(&a.to_string(), 400)
        ),
    }
}
fn starts_json(cx: &mut Cx) -> Value {
    Value::Array(
        cx.starts
            .drain(..)
            .map(|x| json!({ "k": x.k, "kind": x.kind, "ref": x.r, "input": x.input }))
            .collect(),
    )
}

#[test]
fn golden_cases_match_the_app() {
    let g: Value = serde_json::from_str(include_str!("golden.json")).expect("golden.json reads");
    let now = g["now"].as_i64().expect("now");
    let mut bad: Vec<String> = vec![];
    for c in list(&g["cases"]) {
        let name = st(&c["name"]);
        let doc = spread(&g["bases"][st(&c["base"])], &c["patch"]);
        let mut s = with_initial(&doc);
        let mut results = vec![];
        let mut starts = vec![];
        let mut failed: Option<String> = None;
        for (i, step) in list(&c["steps"]).iter().enumerate() {
            let mut cx = Cx::new(now, new_york, Some(&format!("abcd123{i}")));
            match act(&mut cx, &mut s, st(&step[0]), list(&step[1])) {
                // Nothing to answer: the server's `{ result }` leaves it out. The one async step the cases run
                // (askTeammate) also answers nothing once its promise settles.
                Ok(Value::Null) => results.push(json!(if st(&step[0]) == "askTeammate" {
                    "(promise)"
                } else {
                    "(undefined)"
                })),
                Ok(r) => results.push(r),
                Err(e) => {
                    failed = Some(e.0);
                    break;
                }
            }
            starts.push(starts_json(&mut cx));
        }
        if failed.is_none() {
            for (i, res) in list(&c["tick"]).iter().enumerate() {
                let mut cx = Cx::new(now + i as i64 * 1000, new_york, Some(&format!("tick{i}")));
                cx.ai = Some(c["ai"] == true);
                if let Err(e) = tick(&mut cx, &mut s, list(res)) {
                    failed = Some(e.0);
                    break;
                }
                starts.push(starts_json(&mut cx));
            }
        }
        match (&failed, c["error"].is_null()) {
            (Some(e), true) => bad.push(format!("{name}: rust crashed ({e}), the app didn't")),
            (None, false) => bad.push(format!(
                "{name}: the app crashed ({}), rust didn't",
                st(&c["error"])
            )),
            (Some(_), false) => {}
            (None, true) => {
                if !same(&Value::Array(results.clone()), &c["results"]) {
                    bad.push(format!(
                        "{name}: results {}",
                        first_diff(&Value::Array(results), &c["results"], "")
                    ));
                }
                if !same(&Value::Array(starts.clone()), &c["starts"]) {
                    bad.push(format!(
                        "{name}: jobs asked {}",
                        first_diff(&Value::Array(starts), &c["starts"], "")
                    ));
                }
                let want = expected(&with_initial(&doc), &c["state"]);
                if !same(&s, &want) {
                    bad.push(format!("{name}: state {}", first_diff(&s, &want, "")));
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {} cases differ:\n{}",
        bad.len(),
        list(&g["cases"]).len(),
        bad.join("\n")
    );
}

/// The zone the golden cases were made in (TZ=America/New_York): EST, EDT from the second Sunday of March to the
/// first Sunday of November (2 am local).
fn new_york(ms: i64) -> i32 {
    use chrono::{Datelike, NaiveDate, Weekday};
    let year = Utc
        .timestamp_millis_opt(ms)
        .single()
        .unwrap_or_default()
        .year();
    let sunday = |m: u32, nth: u8| -> i64 {
        let d = NaiveDate::from_weekday_of_month_opt(year, m, Weekday::Sun, nth).expect("a Sunday");
        d.and_hms_opt(2, 0, 0)
            .expect("2 am")
            .and_utc()
            .timestamp_millis()
    };
    let (start, end) = (sunday(3, 2) + 5 * 3_600_000, sunday(11, 1) + 4 * 3_600_000);
    if ms >= start && ms < end {
        -4 * 3600
    } else {
        -5 * 3600
    }
}

#[test]
fn stamps_and_dates_read_as_the_app_writes_them() {
    let cx = Cx::new(1_797_865_200_000, new_york, Some("ab12"));
    assert_eq!(cx.stamp(), "Dec 21, 10:00 AM");
    // New York counts from the evening before (a UTC midnight is 7 pm there): the app's Thursday is a Friday in UTC.
    assert_eq!(cx.thursday("2026-12-21").expect("a date"), "2026-12-25");
    assert_eq!(cx.add_days("2026-12-25", 84).expect("a date"), "2027-03-18");
    assert!(cx.add_days("", 1).is_err());
    let utc = Cx::new(1_797_865_200_000, |_| 0, None);
    assert_eq!(utc.thursday("2026-12-21").expect("a date"), "2026-12-24");
    assert_eq!(utc.stamp(), "Dec 21, 3:00 PM");
}
