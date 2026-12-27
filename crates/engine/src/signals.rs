//! Deterministic intent signals. Clock is supplied by the caller.
use crate::{OpResult, Result, text};
use chrono::{DateTime, Duration, Utc};
use serde_json::{Value, json};
pub fn seed(s: &str) -> u32 {
    s.encode_utf16()
        .fold(7u32, |a, c| a.wrapping_mul(31).wrapping_add(u32::from(c)))
}
fn host(v: &Value) -> String {
    text(v)
        .trim()
        .to_lowercase()
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.")
        .split('/')
        .next()
        .unwrap_or("")
        .to_owned()
}
fn shape(found: Vec<Value>, noun: &str) -> Value {
    let summary = found.first().map_or_else(
        || format!("No {noun}"),
        |v| {
            format!(
                "{}{}",
                text(&v["text"]).chars().take(140).collect::<String>(),
                if found.len() > 1 {
                    format!(" (+{} more)", found.len() - 1)
                } else {
                    String::new()
                }
            )
        },
    );
    json!({"fired":!found.is_empty(),"found":found.into_iter().take(8).collect::<Vec<_>>(),"summary":summary})
}
pub fn display(op: &str, d: &Value) -> String {
    if d.is_null() {
        return "No result".into();
    }
    let fired = d["fired"] == true;
    match op {
        "signal.ads" => format!(
            "{}{} Google · {} LinkedIn",
            if fired { "Yes · " } else { "" },
            text(&d["google"]),
            text(&d["linkedin"])
        ),
        "signal.traffic" => {
            let pct = d["change_pct"].as_i64().unwrap_or(0);
            format!(
                "{}{}{pct}% in 3 months",
                if fired {
                    if pct > 0 {
                        "Surging · "
                    } else {
                        "Crashing · "
                    }
                } else {
                    ""
                },
                if pct > 0 { "+" } else { "" }
            )
        }
        _ => {
            if fired {
                format!(
                    "Yes · {}",
                    text(&d["summary"]).chars().take(120).collect::<String>()
                )
            } else {
                d["summary"].as_str().unwrap_or("Nothing found").into()
            }
        }
    }
}
pub fn mock_signal(op: &str, i: &Value, now: DateTime<Utc>) -> Result<OpResult> {
    let dom = host(&i["domain"]);
    let company = text(&i["company"]);
    let name = if company.trim().is_empty() {
        dom.clone()
    } else {
        company.trim().into()
    };
    if (op != "signal.complaints" && dom.is_empty() && (op != "signal.words" || name.is_empty()))
        || (op == "signal.complaints"
            && (company.trim().is_empty() || text(&i["competitor"]).trim().is_empty()))
    {
        return Ok(OpResult::new("miss", None, 0., ""));
    }
    let s = seed(&dom);
    let date = |n: u32| {
        (now - Duration::days(i64::from(n)))
            .format("%Y-%m-%d")
            .to_string()
    };
    let (data, cost, provider) = match op {
        "signal.words" => {
            let words = i["words"].as_array().cloned().unwrap_or_default();
            let wheres = i["where"].as_array().cloned().unwrap_or_default();
            let s = seed(&format!(
                "{}{}",
                dom,
                words.iter().map(text).collect::<Vec<_>>().join(",")
            ));
            if !s.is_multiple_of(3) || (words.is_empty() || wheres.is_empty()) {
                (shape(vec![], "mention"), 0.004, "treg")
            } else {
                let w = text(&words[s as usize % words.len()]);
                let wh = text(&wheres[s as usize % wheres.len()]);
                let t = match wh.as_str() {
                    "jobs" => format!("Job post: Operations lead, experience with {w} required"),
                    "news" => format!("{name} announces {w} plans"),
                    "site" => format!("{name} website: \"{w}\""),
                    _ => format!("{name} · {w} (search result)"),
                };
                (
                    shape(
                        vec![
                            json!({"where":wh,"text":t,"url":format!("https://{}/",if dom.is_empty(){"example.com"}else{&dom}),"date":date(s%40)}),
                        ],
                        "mention",
                    ),
                    0.006,
                    "treg",
                )
            }
        }
        "signal.sec" => {
            let d = if s.is_multiple_of(4) {
                shape(
                    vec![
                        json!({"where":"10-K","text":format!("\"We plan to invest in {} over the next fiscal year…\"",text(&i["words"][0])),"date":"2026-07-29"}),
                    ],
                    "filing mention",
                )
            } else {
                json!({"fired":false,"found":[],"summary":if s%2==1{"Not US-listed"}else{"No filing mention"}})
            };
            (d, 0.04, "predictleads")
        }
        "signal.complaints" => {
            let competitor = text(&i["competitor"]);
            let s = seed(&format!("{}{competitor}", company.trim()));
            (
                shape(
                    if s.is_multiple_of(4) {
                        vec![
                            json!({"where":"LinkedIn","text":format!("Sam Rivera (Head of Ops at {}): \"Third outage with {competitor} this month. Looking at options.\"",company.trim()),"url":"https://www.linkedin.com/feed/","date":date(s%30)}),
                        ]
                    } else {
                        vec![]
                    },
                    "post",
                ),
                0.004,
                "harvestapi",
            )
        }
        "signal.ads" => {
            let g = if s.is_multiple_of(3) { 0 } else { s % 90 };
            let l = if s.is_multiple_of(5) { 0 } else { s % 40 };
            (
                json!({"google":g,"linkedin":l,"total":g+l,"fired":f64::from(g+l)>=i["min"].as_f64().unwrap_or(10.).max(1.),"summary":format!("{} ads running",g+l)}),
                0.022,
                "adyntel",
            )
        }
        "signal.traffic" => {
            let first = 1000 + i64::from(s % 500);
            let last = first + (i64::from(s % 7) - 3) * 180;
            let pct = (((last - first) as f64 / first as f64) * 100. + 0.5).floor() as i64;
            (
                json!({"first":first,"last":last,"change_pct":pct,"fired":(pct.abs()as f64)>=i["change"].as_f64().unwrap_or(30.).max(5.),"summary":format!("{}{pct}% in 3 months",if pct>0{"+"}else{""})}),
                0.003,
                "spyfu",
            )
        }
        _ => return Err(crate::bad(format!("Unknown operation: {op}"))),
    };
    Ok(OpResult::new("hit", Some(data), cost, provider))
}
