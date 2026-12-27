//! Playbooks, goals and the influencer finder: the app's `lib/playbooks.ts`, `lib/goals.ts`, `lib/any-goal.ts` and
//! `lib/influencers.ts`, giving the same answers for the same words. Objects are `serde_json::Value` in the app's own
//! shapes (same keys, same order, optional keys left out). Time is always passed in.
//!
//! Regexes are the app's, compiled with [`crate::search::jre`] (`\b`, `\w`, `\d` ASCII and `\s` JavaScript's spaces,
//! as JavaScript reads them); lookarounds the `regex` crate lacks are done by hand where they're used.

/// A JavaScript regex compiled once (source, flags).
macro_rules! rx {
    ($src:expr, $flags:expr) => {{
        static RE: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| crate::search::jre($src, $flags));
        &*RE
    }};
}

pub mod any_goal;
pub mod goals;
pub mod influencers;
pub mod playbooks;

pub use any_goal::*;
pub use goals::*;
pub use influencers::*;
pub use playbooks::*;

use crate::toolkit::js;
use chrono::{DateTime, Utc};
use serde_json::{Map, Value};

const DAY_MS: f64 = 86_400_000.;

/// `n.toLocaleString("en-US")`.
pub fn fmt(n: f64) -> String {
    js::locale(n)
}

/// `$` and `n.toLocaleString("en-US", { maximumFractionDigits: 0 })` (halves away from zero).
pub fn money(n: f64) -> String {
    if !n.is_finite() {
        return format!("${}", js::locale(n));
    }
    let shown = format!("{}", n.abs());
    let (int, frac) = shown.split_once('.').unwrap_or((&shown, ""));
    let mut whole: f64 = int.parse().unwrap_or(0.);
    if frac.as_bytes().first().is_some_and(|d| *d >= b'5') {
        whole += 1.;
    }
    let body = js::locale(whole);
    if n.is_sign_negative() {
        format!("$-{body}")
    } else {
        format!("${body}")
    }
}

/// `Math.max(a, b)` (NaN wins, as in JavaScript).
pub(crate) fn jmax(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.max(b)
    }
}
/// `Math.min(a, b)` (NaN wins).
pub(crate) fn jmin(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else {
        a.min(b)
    }
}

/// `parseFloat(s)` for digits and dots: the longest number at the start, NaN when there's none.
pub(crate) fn parse_float(s: &str) -> f64 {
    let t = js::trim(s);
    let mut end = 0;
    let mut dot = false;
    let mut digits = false;
    for (i, c) in t.char_indices() {
        if c.is_ascii_digit() {
            digits = true;
            end = i + 1;
        } else if c == '.' && !dot {
            dot = true;
            end = i + 1;
        } else {
            break;
        }
    }
    if !digits {
        return f64::NAN;
    }
    t[..end].trim_end_matches('.').parse().unwrap_or(f64::NAN)
}

/// A number from a value (`undefined`/`null` read as None).
pub(crate) fn num_at(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64)
}
/// A string from a value.
pub(crate) fn str_at<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str)
}
/// JavaScript truthiness of a number.
pub(crate) fn tru(n: f64) -> bool {
    n != 0. && !n.is_nan()
}

/// The first line as JavaScript's `.` sees it (it stops at `\n`, `\r`, U+2028 and U+2029): its byte length.
pub(crate) fn first_line_end(s: &str) -> usize {
    s.find(['\n', '\r', '\u{2028}', '\u{2029}'])
        .unwrap_or(s.len())
}
/// `^(?=.*re)`: the regex matches starting on the first line.
pub(crate) fn on_first_line(re: &regex::Regex, s: &str) -> bool {
    re.find(s).is_some_and(|m| m.start() <= first_line_end(s))
}

/// An object from key/value pairs, leaving out the None ones (`...(x ? { k: x } : {})`).
pub(crate) fn obj(pairs: Vec<(&str, Option<Value>)>) -> Value {
    let mut m = Map::new();
    for (k, v) in pairs {
        if let Some(v) = v {
            m.insert(k.to_owned(), v);
        }
    }
    Value::Object(m)
}
/// `Some(Value::String)`.
pub(crate) fn s(x: impl Into<String>) -> Option<Value> {
    Some(Value::String(x.into()))
}
/// `Some(number as JSON)`.
pub(crate) fn n(x: f64) -> Option<Value> {
    Some(js::jnum(x))
}

// ---- dates (milliseconds since 1970, UTC, as JavaScript's Date) -------------------------------------------------

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}
/// JavaScript's MakeDay + MakeDate: year, month from 0 (may overflow), day of month (may overflow), time of day.
pub(crate) fn make_ms(y: f64, m: f64, d: f64, t: f64) -> f64 {
    if !(y.is_finite() && m.is_finite() && d.is_finite()) {
        return f64::NAN;
    }
    let (y, m, d) = (y.trunc() as i64, m.trunc() as i64, d.trunc() as i64);
    let ym = y + m.div_euclid(12);
    let mn = m.rem_euclid(12);
    let days = days_from_civil(ym, mn + 1, 1) + d - 1;
    days as f64 * DAY_MS + t
}
/// `Date.UTC(y, m, d)` (years 0–99 are 1900–1999).
pub(crate) fn date_utc(y: f64, m: f64, d: f64) -> f64 {
    let y = if (0. ..=99.).contains(&y.trunc()) {
        1900. + y.trunc()
    } else {
        y
    };
    make_ms(y, m, d, 0.)
}
/// Year, month (from 0), day and time of day of a time.
pub(crate) fn parts(ms: f64) -> (f64, f64, f64, f64) {
    let day = (ms / DAY_MS).floor();
    let t = ms - day * DAY_MS;
    let (y, m, d) = civil_from_days(day as i64);
    (y as f64, (m - 1) as f64, d as f64, t)
}
/// `d.toISOString().slice(0, 10)` (an invalid time reads as an empty string; JavaScript throws).
pub(crate) fn iso_day(ms: f64) -> String {
    js::iso(ms).map(|x| js::slice(&x, 10)).unwrap_or_default()
}
/// `Date.parse(s)`, NaN when unreadable.
pub(crate) fn parse_ms(s: &str) -> f64 {
    js::parse_date(s).unwrap_or(f64::NAN)
}
/// `Math.round((Date.parse(b) - Date.parse(a)) / 86400000)`.
pub(crate) fn days_between(a: &str, b: &str) -> f64 {
    js::round((parse_ms(b) - parse_ms(a)) / DAY_MS)
}
/// A chrono time as JavaScript milliseconds.
pub(crate) fn ms_of(now: DateTime<Utc>) -> f64 {
    now.timestamp_millis() as f64
}

/// A deterministic 0..1 from a string (the app's `seeded`: FNV-1a, then a murmur-style mix per draw).
pub(crate) fn seeded(key: &str) -> impl FnMut() -> f64 + use<> {
    let mut h: u32 = 2_166_136_261;
    let mut buf = [0u16; 2];
    for c in key.chars() {
        let unit = u32::from(c.encode_utf16(&mut buf)[0]);
        h = (h ^ unit).wrapping_mul(16_777_619);
    }
    move || {
        h = (h ^ (h >> 15)).wrapping_mul(2_246_822_507);
        h = (h ^ (h >> 13)).wrapping_mul(3_266_489_909);
        h ^= h >> 16;
        f64::from(h) / 4_294_967_296.
    }
}

/// The first UTF-16 unit upper-cased plus the rest (`w.charAt(0).toUpperCase() + w.slice(1)`).
pub(crate) fn cap_first(w: &str) -> String {
    let mut it = w.chars();
    match it.next() {
        Some(c) => c.to_uppercase().chain(it).collect(),
        None => String::new(),
    }
}
/// The first character lower-cased plus the rest.
pub(crate) fn low_first(w: &str) -> String {
    let mut it = w.chars();
    match it.next() {
        Some(c) => c.to_lowercase().chain(it).collect(),
        None => String::new(),
    }
}
/// Length in UTF-16 units (`s.length`).
pub(crate) fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The fixed clock the golden cases were made with.
    fn now() -> DateTime<Utc> {
        "2026-12-21T15:00:00Z"
            .parse()
            .expect("the golden cases' clock reads")
    }
    fn st(v: &Value) -> &str {
        v.as_str().unwrap_or("")
    }
    fn f(v: &Value) -> f64 {
        v.as_f64().unwrap_or(f64::NAN)
    }
    fn arr(v: &Value) -> Vec<Value> {
        v.as_array().cloned().unwrap_or_default()
    }
    fn strs(v: &Value) -> Vec<String> {
        v.as_array()
            .map(|a| a.iter().map(js::tpl).collect())
            .unwrap_or_default()
    }
    fn some(v: &Value) -> Option<&Value> {
        (!v.is_null()).then_some(v)
    }
    fn opt_s(o: Option<String>) -> Value {
        o.map_or(Value::Null, Value::String)
    }

    /// One golden case through the Rust function, as JSON.
    fn run(fun: &str, a: &[Value]) -> Value {
        let t = now();
        let at = |i: usize| a.get(i).unwrap_or(&Value::Null);
        match fun {
            "readPlaybook" => read_playbook(st(at(0)), some(at(1)), t, some(at(2))),
            "readGoal" => read_goal(st(at(0)), t).unwrap_or(Value::Null),
            "goalQuestions" => goal_questions(st(at(0)), t),
            "checkGoal" => check_goal(at(0), t).unwrap_or(Value::Null),
            "goalName" => json!(goal_name(at(0), t)),
            "goalLine" => json!(goal_line(at(0), t)),
            "makePlan" => {
                let o = at(1);
                let steps = some(&o["steps"]).map(strs);
                make_plan(
                    at(0),
                    st(&o["company"]),
                    st(&o["offer"]),
                    st(&o["buyers"]),
                    t,
                    o["test"] == true,
                    steps.as_deref(),
                )
            }
            "coverCheck" => cover_check(at(0), &arr(at(1)), t),
            "testProgress" => test_progress(at(0), st(at(1)), st(at(2)), st(at(3))),
            "reviewGoal" => review_goal(at(0), st(at(1)), st(at(2)), some(at(3))),
            "goalReached" => json!(goal_reached(at(0))),
            "editSteps" => {
                let o = at(1);
                let add = some(&o["add"]).map(strs);
                match edit_steps(
                    at(0),
                    &strs(&o["keys"]),
                    add.as_deref(),
                    o["words"].as_str(),
                    o["plays"] == true,
                ) {
                    Ok(v) => v,
                    Err(e) => json!({ "error": e }),
                }
            }
            "readCommand" => read_command(st(at(0)), f(at(1)) as usize),
            "pickPlays" => pick_plays(st(at(0))),
            "checkPicked" => check_picked(st(at(0)), some(at(1))),
            "lastJson" => last_json(st(at(0))).unwrap_or(Value::Null),
            "pickPrompt" => json!(pick_prompt()),
            "whenLine" => opt_s(when_line(at(0))),
            "linesOf" => json!(lines_of(st(at(0)))),
            "counts" => counts(at(0)),
            "linkIn" => opt_s(link_in(st(at(0)))),
            "nameFromLink" => json!(name_from_link(st(at(0)))),
            "stepOf" => step_of(st(at(0))).unwrap_or(Value::Null),
            "allSteps" => json!(all_steps()),
            "customSteps" => json!(custom_steps(at(0), at(1))),
            "shortDate" => json!(short_date(st(at(0)), t)),
            "short$" => json!(short_dollars(f(at(0)))),
            "per" => json!(per(f(at(0)), st(at(1)))),
            "paceWords" => json!(pace_words(f(at(0)), f(at(1)), st(at(2)), None)),
            "readHandles" => read_handles(st(at(0))),
            "amount" => js::jnum(amount(st(at(0)))),
            "goalStepOf" => goal_step_of(st(at(0))).cloned().unwrap_or(Value::Null),
            "launchLinks" => json!(launch_links(st(at(0)))),
            "readPrice" => read_price(st(at(0))).unwrap_or(Value::Null),
            "dollars" => dollars(st(at(0))).map_or(Value::Null, js::jnum),
            "sampleLaunches" => json!(sample_launches(st(at(0)), f(at(1)) as usize)),
            "samplePeople" => json!(sample_people(&arr(at(0)), st(at(1)))),
            "sampleReplies" => json!(sample_replies(&arr(at(0)), st(at(1)))),
            "pickWithin" => pick_within(&arr(at(0)), f(at(1))),
            "finderGroup" => finder_group(&arr(at(0)), at(1).as_str()),
            "finderSummary" => finder_summary(&arr(at(0)), &arr(at(1)), f(at(2))),
            "readyToday" => ready_today(&arr(at(0)), st(at(1)), some(at(2))),
            "todayOf" => today_of(&arr(at(0)), at(1), st(at(2))),
            "dmCap" => js::jnum(dm_cap(f(at(0)), some(at(1)))),
            "dmDays" => json!(dm_days(&arr(at(0)), st(at(1)))),
            "withEmailAnswers" => with_email_answers(&arr(at(0)), &arr(at(1))),
            "askMessage" => json!(ask_message(at(0), at(1))),
            "emailAsk" => email_ask(at(0), at(1)),
            "perK" => js::jnum(per_k(at(0))),
            other => panic!("no Rust function for {other}"),
        }
    }

    /// Every case recorded from the app (golden.json, written by the golden script against the app's own files)
    /// gives the same JSON here.
    #[test]
    fn golden_cases_match_the_app() {
        let g: Value =
            serde_json::from_str(include_str!("golden.json")).expect("golden.json reads");
        let cases = g["cases"].as_array().expect("golden.json has cases");
        let mut bad = vec![];
        for c in cases {
            let fun = st(&c["fn"]);
            let got = run(fun, c["args"].as_array().map_or(&[][..], Vec::as_slice));
            if got != c["out"] {
                bad.push(format!(
                    "{fun}({})\n  app:  {}\n  rust: {}",
                    js::slice(&c["args"].to_string(), 300),
                    c["out"],
                    got
                ));
            }
        }
        assert!(
            bad.is_empty(),
            "{} of {} cases differ; first ones:\n{}",
            bad.len(),
            cases.len(),
            bad.iter().take(8).cloned().collect::<Vec<_>>().join("\n")
        );
    }

    #[test]
    fn money_rounds_like_intl() {
        assert_eq!(money(2.5), "$3");
        assert_eq!(money(1234.49), "$1,234");
        assert_eq!(money(-0.4), "$-0");
    }
}
