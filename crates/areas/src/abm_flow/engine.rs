//! The parts of the ABM stage engine (`lib/abm-engine.ts`) the play interpreter uses: the default rules, which
//! signals count, buying roles engaged and "hot this week".

use super::js::{DAY, arr, max0, round, st, time, truthy};
use serde_json::{Value, json};
use std::collections::HashSet;

/// `DEFAULT_RULES`.
pub fn default_rules() -> Value {
    json!({
        "version": 3, "points": { "demo": 40, "pricing": 20, "strong": 12, "content": 15, "ad": 8, "seen": 0, "hiring": 10, "found": 0, "other": 3 },
        "role": 1.5, "noRole": 1, "anonymous": 0.5,
        "fullDays": 7, "halfDays": 30, "goneDays": 90, "weeklyCap": 40, "matchMin": 0.7,
        "awareScore": 1, "interestedScore": 25, "interestedPeople": 2, "salesScore": 50, "salesPricing": 2, "salesRoles": 2,
        "backScore": 15, "backDays": 21, "stuckDays": 30
    })
}

fn n(r: &Value, k: &str) -> f64 {
    r[k].as_f64().unwrap_or(f64::NAN)
}
fn age(at: &Value, now: f64) -> f64 {
    max0((now - time(at)) / DAY)
}
/// Who counts how much: a known buying role, no role, or an anonymous visitor.
fn who(r: &Value, s: &Value) -> f64 {
    match s["role"].as_str() {
        Some("anonymous") => n(r, "anonymous"),
        Some("none") | None => n(r, "noRole"),
        Some("") => n(r, "noRole"),
        _ => n(r, "role"),
    }
}
/// `counted`: not ignored, and matched surely enough (or confirmed).
pub fn counted(r: &Value, s: &Value) -> bool {
    !truthy(&s["ignored"])
        && (s["match"].is_null()
            || s["match"].as_f64().unwrap_or(f64::NAN) >= n(r, "matchMin")
            || truthy(&s["confirmed"]))
}
/// Distinct buying roles behind counted signals in the last 30 days.
pub fn roles_engaged(r: &Value, a: &Value, now: f64) -> usize {
    arr(&a["signals"])
        .iter()
        .filter(|s| counted(r, s) && age(&s["at"], now) <= 30.0)
        .filter(|s| truthy(&s["role"]) && !matches!(st(&s["role"]), "none" | "anonymous"))
        .map(|s| st(&s["role"]).to_owned())
        .collect::<HashSet<_>>()
        .len()
}

pub struct Heat {
    pub now: f64,
    pub usual: f64,
    pub hot: bool,
    pub times: f64,
    pub people: usize,
}
/// Hot this week: at least 30 points and at least twice the usual week.
pub fn heat(r: &Value, a: &Value, now_ms: f64) -> Heat {
    let pts = |s: &Value| {
        if counted(r, s) {
            r["points"][st(&s["kind"])].as_f64().unwrap_or(0.0) * who(r, s)
        } else {
            0.0
        }
    };
    let sig = arr(&a["signals"]);
    let now = round(
        sig.iter()
            .filter(|s| age(&s["at"], now_ms) <= 7.0)
            .map(pts)
            .sum::<f64>(),
    );
    let usual = round(
        sig.iter()
            .filter(|s| {
                let g = age(&s["at"], now_ms);
                g > 7.0 && g <= 35.0
            })
            .map(pts)
            .sum::<f64>()
            / 4.0,
    );
    let people = sig
        .iter()
        .filter(|s| age(&s["at"], now_ms) <= 7.0 && counted(r, s))
        .map(|s| {
            if s["personId"].is_null() {
                s["who"].to_string()
            } else {
                s["personId"].to_string()
            }
        })
        .collect::<HashSet<_>>()
        .len();
    let times = if usual != 0.0 {
        round(now / usual)
    } else if now != 0.0 {
        99.0
    } else {
        0.0
    };
    Heat {
        now,
        usual,
        hot: now >= 30.0 && now >= 2.0 * usual.max(5.0),
        times,
        people,
    }
}
