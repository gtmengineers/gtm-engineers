//! When a schedule runs next, in the company's own time zone (Node: `nextAt` / `describe` in
//! `pipeline/schedules/engine.ts`). Times are milliseconds since 1970 (UTC), as Node's `Date`. Checked against Node
//! on 4,000 cases across 7 zones and the 2026–27 clock changes (`vectors/schedules.json`).

use jiff::{Timestamp, tz::TimeZone};
use serde::{Deserialize, Serialize};

pub const DEFAULT_TZ: &str = "America/New_York";
const DAY: i64 = 86_400_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Every {
    Night,
    #[serde(rename = "2xweek")]
    TwiceAWeek,
    Week,
    #[serde(rename = "2weeks")]
    TwoWeeks,
    Month,
    #[serde(rename = "3months")]
    ThreeMonths,
}

/// `weekday` 0 = Sunday … 6 = Saturday; `nth` 1 = the first `weekday` of the month.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cadence {
    pub every: Every,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weekday: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nth: Option<i64>,
    pub time: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tz: Option<String>,
}

/// The zone if it's a real one, else New York.
pub fn valid_tz(tz: Option<&str>) -> TimeZone {
    tz.and_then(|t| TimeZone::get(t).ok())
        .unwrap_or_else(|| TimeZone::get(DEFAULT_TZ).expect("tz database has New York"))
}

/// Minutes east of UTC at a moment (Node reads it from `Intl`, whole minutes).
fn offset_min(tz: &TimeZone, ms: i64) -> i64 {
    Timestamp::from_millisecond(ms)
        .map_or(0, |t| i64::from(tz.to_offset(t).seconds()).div_euclid(60))
}

/// Days since 1970-01-01 of a calendar date; month (0-based) and day may run over, as `Date.UTC` allows.
fn days_from_civil(y: i64, m0: i64, d: i64) -> i64 {
    let (y, m) = (y + m0.div_euclid(12), m0.rem_euclid(12) + 1);
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468 + (d - 1)
}

/// (year, month 0-based, day, weekday 0 = Sunday) of a UTC millisecond time.
fn civil(ms: i64) -> (i64, i64, i64, i64) {
    let z = ms.div_euclid(DAY) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m - 1, d, (ms.div_euclid(DAY) + 4).rem_euclid(7))
}

fn utc(y: i64, m0: i64, d: i64, hh: i64, mm: i64) -> i64 {
    days_from_civil(y, m0, d) * DAY + hh * 3_600_000 + mm * 60_000
}

fn local_parts(tz: &TimeZone, at: i64) -> (i64, i64, i64, i64) {
    civil(at + offset_min(tz, at) * 60_000)
}

/// The UTC moment of a local date + "HH:MM" (the offset is taken at the naive guess, as Node does).
fn at_local(tz: &TimeZone, y: i64, m0: i64, d: i64, time: &str) -> i64 {
    let mut parts = time
        .split(':')
        .map(|p| p.trim().parse::<i64>().unwrap_or(0));
    let (hh, mm) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    let guess = utc(y, m0, d, hh, mm);
    guess - offset_min(tz, guess) * 60_000
}

/// The next run strictly after `after`; `last` anchors "every 2 weeks" and "every 3 months".
pub fn next_at(c: &Cadence, after: i64, last: Option<i64>) -> i64 {
    let tz = valid_tz(c.tz.as_deref());
    let (y, m, d, _) = local_parts(&tz, after);
    if c.every == Every::Night {
        for i in 0..3 {
            let t = at_local(&tz, y, m, d + i, &c.time);
            if t > after {
                return t;
            }
        }
    }
    if matches!(c.every, Every::Week | Every::TwoWeeks | Every::TwiceAWeek) {
        let wd = c.weekday.unwrap_or(1);
        let wd2 = if c.every == Every::TwiceAWeek {
            (wd + 3) % 7
        } else {
            wd
        };
        for i in 0..22 {
            let t = at_local(&tz, y, m, d + i, &c.time);
            let at = local_parts(&tz, t).3;
            if (at != wd && at != wd2) || t <= after {
                continue;
            }
            if c.every == Every::TwoWeeks && last.is_some_and(|l| t - l < 13 * DAY) {
                continue;
            }
            return t;
        }
    }
    let (wd, nth) = (c.weekday.unwrap_or(1), c.nth.unwrap_or(1));
    let step3 = c.every == Every::ThreeMonths;
    for k in 0..15 {
        let first = utc(y, m + k, 1, 0, 0);
        let (fy, fm, _, fwd) = civil(first);
        let day = 1 + (wd - fwd + 7).rem_euclid(7) + (nth - 1) * 7;
        let t = at_local(&tz, fy, fm, day, &c.time);
        if t <= after {
            continue;
        }
        if step3 && last.is_some_and(|l| t - l < 80 * DAY) {
            continue;
        }
        return t;
    }
    after + 30 * DAY
}

const DAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];

/// "Every month · first Monday · 10:30 AM", for cards.
pub fn describe(c: &Cadence) -> String {
    let at = |i: i64| usize::try_from(i).ok();
    let day = at(c.weekday.unwrap_or(1))
        .and_then(|i| DAYS.get(i))
        .copied()
        .unwrap_or("undefined");
    let clock = gtm_core::dates::fmt_clock(&c.time);
    match c.every {
        Every::Night => format!("Every day · {clock}"),
        Every::TwiceAWeek => {
            let second =
                DAYS[usize::try_from((c.weekday.unwrap_or(1) + 3).rem_euclid(7)).unwrap_or(0)];
            format!(
                "Twice a week · {} and {} · {clock}",
                &day[..3.min(day.len())],
                &second[..3]
            )
        }
        Every::Week => format!("Every week · {day} · {clock}"),
        Every::TwoWeeks => format!("Every 2 weeks · {day} · {clock}"),
        Every::Month | Every::ThreeMonths => {
            let nth = at(c.nth.unwrap_or(1))
                .and_then(|i| ["", "first", "second", "third", "fourth"].get(i))
                .copied()
                .unwrap_or("undefined");
            let every = if c.every == Every::ThreeMonths {
                "Every 3 months"
            } else {
                "Every month"
            };
            format!("{every} · {nth} {day} · {clock}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(iso: &str) -> i64 {
        iso.parse::<Timestamp>().expect("iso time").as_millisecond()
    }

    #[test]
    fn same_as_node() {
        let raw = include_str!("../../vectors/schedules.json");
        let cases: Vec<serde_json::Value> = serde_json::from_str(raw).expect("vectors");
        let mut wrong = vec![];
        for v in &cases {
            let c: Cadence = serde_json::from_value(v["cadence"].clone()).expect("cadence");
            let last = v["last"].as_str().map(ms);
            let got = next_at(&c, ms(v["after"].as_str().expect("after")), last);
            if got != ms(v["next"].as_str().expect("next")) {
                wrong.push(format!(
                    "{v} → {}",
                    Timestamp::from_millisecond(got).expect("time")
                ));
            }
            assert_eq!(
                describe(&c),
                v["describe"].as_str().expect("describe"),
                "{v}"
            );
        }
        assert!(
            wrong.is_empty(),
            "{} of {} differ, first: {}",
            wrong.len(),
            cases.len(),
            wrong[0]
        );
    }
}
