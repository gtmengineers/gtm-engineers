//! How often something repeats: what the AI or the schedule editor sends,
//! made into one saved shape, or words for the AI on what to put right. Nothing is ever changed or dropped quietly: a
//! repeat that isn't understood is an error, never a plan that runs once.
//!
//! Saved shapes: the editor's own (`daily`, `weekdays`, `weekly` + weekday, `biweekly` + weekday, `monthly` + monthDay,
//! `hourly`, `every15`, `every4h`, `every6h`), as they always were; anything else is
//! `{ frequency: "custom", unit: "day"|"week"|"month", every: N, weekdays?: [0-6], monthDays?: [1-31, or -1 the last],
//!    nth?: { n: 1-4, or -1 the last, weekday: 0-6 }, times: ["08:00", …], time: the first of them }`.
use super::schedules::{at_local, date_utc, local};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

/// What the AI is told when a repeat can't be read.
pub const HOW: &str = "Send it again in this shape and check it with the person if you're not sure: frequency daily, \
     weekdays, weekly or monthly; every: a number (every 3 days, every 6 weeks, every 3 months); weekdays: a list of \
     numbers, 0 Sunday to 6 Saturday ([1,3,5]); times: a list (\"08:00\"); monthDay: 1 to 31 or \"last\"; nth: 1 to 4 \
     or \"last\" with weekday, for the last Friday of the month. Nothing was planned or changed.";

const DAY_NAMES: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const SIMPLE: [&str; 9] = [
    "every15", "hourly", "every4h", "every6h", "daily", "weekdays", "weekly", "biweekly", "monthly",
];

fn cannot(what: &str) -> String {
    format!("can't read how often it runs: {what}. {HOW}")
}

/// "monday", "Mon", 1, "1" → 1 (0 = Sunday).
fn weekday_of(v: &Value) -> Option<i64> {
    if let Some(n) = v.as_i64() {
        return (0..=6).contains(&n).then_some(n);
    }
    let s = v.as_str()?.trim().to_lowercase();
    if let Ok(n) = s.parse::<i64>() {
        return (0..=6).contains(&n).then_some(n);
    }
    let s = s.trim_end_matches('s');
    DAY_NAMES
        .iter()
        .position(|d| {
            let d = d.to_lowercase();
            s == d || (s.len() >= 3 && d.starts_with(s)) || (s == "thur" && d == "thursday")
        })
        .map(|i| i as i64)
}

/// "8", "8am", "8:30 pm", "17:00", "9.30" → "HH:MM".
fn time_of(s: &str) -> Option<String> {
    static T: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^(\d{1,2})(?:[:.](\d{2}))?(?::\d{2})?\s*(am|pm|a\.m\.|p\.m\.)?$").expect("re")
    });
    let s = s.trim().to_lowercase();
    match s.as_str() {
        "noon" | "midday" => return Some("12:00".into()),
        "midnight" => return Some("00:00".into()),
        _ => {}
    }
    let c = T.captures(&s)?;
    let mut h: u32 = c[1].parse().ok()?;
    let m: u32 = c.get(2).map_or(Ok(0), |x| x.as_str().parse()).ok()?;
    match c.get(3).map(|x| &x.as_str()[..1]) {
        Some("a") if (1..=12).contains(&h) => h %= 12,
        Some("p") if (1..=12).contains(&h) => h = h % 12 + 12,
        Some(_) => return None,
        None => {}
    }
    (h < 24 && m < 60).then(|| format!("{h:02}:{m:02}"))
}

/// A list however it came: a list, one value, or words ("Mon, Wed and Fri").
fn parts(v: &Value) -> Vec<Value> {
    match v {
        Value::Array(a) => a.clone(),
        Value::String(s) => {
            static CUT: LazyLock<Regex> =
                LazyLock::new(|| Regex::new(r"(?i)\s*(?:,|&|\band\b|/)\s*").expect("re"));
            CUT.split(s.trim().trim_matches(['[', ']']))
                .map(|x| x.trim().trim_matches('"').to_owned())
                .filter(|x| !x.is_empty())
                .map(Value::String)
                .collect()
        }
        Value::Null => vec![],
        other => vec![other.clone()],
    }
}

/// What was said, before it's made into a saved shape.
#[derive(Debug, Default, Clone)]
struct Said {
    /// day · week · month, or a short interval ("hourly", "every4h", …) as the editor names it.
    unit: Option<&'static str>,
    short: Option<&'static str>,
    every: Option<i64>,
    weekdays: Vec<i64>,
    month_days: Vec<i64>,
    nth: Option<i64>,
    times: Vec<String>,
    /// How many times in the unit ("twice a week").
    per: Option<i64>,
}

fn number(w: &str) -> Option<i64> {
    let words = [
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
        "twelve",
    ];
    w.parse()
        .ok()
        .or_else(|| words.iter().position(|x| *x == w).map(|i| i as i64 + 1))
}

/// A repeat said in words. Every word has to mean something: what's left over is an error, so "every Monday except in
/// August" is never kept as every Monday.
fn read_words(text: &str) -> Result<Said, String> {
    let mut s = Said::default();
    let mut t = format!(" {} ", text.trim().to_lowercase().replace('’', "'"));
    static TIMES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?:at\s+)?(\d{1,2}(?::\d{2})?\s*(?:am|pm)\b|\d{1,2}:\d{2}\b|noon\b|midnight\b)|\bat\s+(\d{1,2})\b")
            .expect("re")
    });
    static NTH: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(first|1st|second|2nd|third|3rd|fourth|4th|last)\s+(sunday|monday|tuesday|wednesday|thursday|friday|saturday|sun|mon|tue|tues|wed|thu|thur|thurs|fri|sat)\b(?:\s+(?:of|in)\s+(?:the|each|every)\s+month)?").expect("re")
    });
    static LAST_DAY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(?:last\s+day|end)(?:\s+of\s+(?:the|each|every)\s+month)?\b").expect("re")
    });
    static ON_DAY: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\b(\d{1,2})(?:st|nd|rd|th)\b").expect("re"));
    static EVERY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\bevery\s+(\d+|other|second|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve)[\s-]+(day|week|month|quarter|year|hour|minute)s?\b").expect("re")
    });
    static PER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(once|twice|thrice|(?:\d+|two|three|four|five|six|seven)\s+times)\s+(?:a|per|each|every)\s+(day|week|month|quarter|year)\b").expect("re")
    });
    static WORD: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(every\s?15\s?(?:min(?:ute)?s?)?|hourly|every\s+hour|every4h|every6h|daily|every\s+morning|every\s+(?:single\s+)?day|each\s+day|(?:every\s+|on\s+)?weekdays?|working\s+days?|(?:every\s+)?weekends?|bi-?weekly|fortnightly|every\s+fortnight|weekly|every\s+week|each\s+week|monthly|every\s+month|each\s+month|quarterly|every\s+quarter|yearly|annually|every\s+year)\b").expect("re")
    });
    static DAY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"\b(sun|mon|tues|tue|wed|thurs|thur|thu|fri|sat)(?:day|nesday|urday|sday|rsday)?s?\b",
        )
        .expect("re")
    });
    let unit = |u: &'static str, n: i64, s: &mut Said| -> Result<(), String> {
        if s.unit.is_some_and(|x| x != u) || s.every.is_some_and(|x| x != n) {
            return Err(cannot(&format!(
                "“{}” says two different repeats",
                text.trim()
            )));
        }
        s.unit = Some(u);
        s.every = Some(n);
        Ok(())
    };
    let step = |w: &str, n: i64| match w {
        "day" => ("day", n),
        "week" => ("week", n),
        "quarter" => ("month", n * 3),
        "year" => ("month", n * 12),
        _ => ("month", n),
    };
    // "Every other Monday" (and "every second Monday", unless it's of the month) is every two weeks.
    static OTHER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\bevery\s+(?:other|second|2nd)\s+((?:sun|mon|tue|wed|thu|fri|sat)[a-z]*)\b")
            .expect("re")
    });
    if !t.contains("month") {
        for c in OTHER.captures_iter(&t) {
            unit("week", 2, &mut s)?;
            s.weekdays.extend(weekday_of(&json!(&c[1])));
        }
        t = OTHER.replace_all(&t, " ").into_owned();
    }
    for c in NTH.captures_iter(&t) {
        let n = match &c[1] {
            "first" | "1st" => 1,
            "second" | "2nd" => 2,
            "third" | "3rd" => 3,
            "fourth" | "4th" => 4,
            _ => -1,
        };
        if s.nth.is_some() {
            return Err(cannot("give one nth weekday of the month"));
        }
        s.nth = Some(n);
        s.weekdays
            .extend(weekday_of(&json!(c[2].trim_end_matches('s'))));
    }
    t = NTH.replace_all(&t, " ").into_owned();
    if LAST_DAY.is_match(&t) {
        s.month_days.push(-1);
        t = LAST_DAY.replace_all(&t, " ").into_owned();
    }
    for c in ON_DAY.captures_iter(&t) {
        s.month_days.push(c[1].parse().unwrap_or(0));
    }
    t = ON_DAY.replace_all(&t, " ").into_owned();
    for c in EVERY.captures_iter(&t) {
        let n = match &c[1] {
            "other" | "second" => 2,
            w => number(w).unwrap_or(0),
        };
        match &c[2] {
            "hour" => {
                s.short = Some(match n {
                    1 => "hourly",
                    4 => "every4h",
                    6 => "every6h",
                    _ => return Err(cannot("for every few hours, list the times it runs")),
                });
            }
            "minute" => {
                s.short = Some(match n {
                    15 => "every15",
                    60 => "hourly",
                    _ => return Err(cannot("the shortest repeat is every 15 minutes")),
                });
            }
            w => {
                let (u, n) = step(w, n);
                unit(u, n, &mut s)?;
            }
        }
    }
    t = EVERY.replace_all(&t, " ").into_owned();
    for c in PER.captures_iter(&t) {
        let n = match &c[1] {
            "once" => 1,
            "twice" => 2,
            "thrice" => 3,
            w => number(w.split_whitespace().next().unwrap_or("")).unwrap_or(0),
        };
        let (u, e) = step(&c[2], 1);
        unit(u, e, &mut s)?;
        s.per = Some(n);
    }
    t = PER.replace_all(&t, " ").into_owned();
    for c in TIMES.captures_iter(&t) {
        let w = c.get(1).or(c.get(2)).map_or("", |m| m.as_str());
        s.times
            .push(time_of(w).ok_or_else(|| cannot(&format!("“{w}” isn't a time")))?);
    }
    t = TIMES.replace_all(&t, " ").into_owned();
    for c in WORD.captures_iter(&t) {
        let w = c[1].split_whitespace().collect::<Vec<_>>().join(" ");
        match w.as_str() {
            w if w.starts_with("every15") || w.starts_with("every 15") => s.short = Some("every15"),
            "hourly" | "every hour" => s.short = Some("hourly"),
            "every4h" => s.short = Some("every4h"),
            "every6h" => s.short = Some("every6h"),
            w if w.contains("weekend") => {
                unit("week", 1, &mut s)?;
                s.weekdays.extend([6, 0]);
            }
            w if w.contains("weekday") || w.starts_with("working") => {
                unit("week", 1, &mut s)?;
                s.weekdays.extend(1..=5);
            }
            w if w.contains("fortnight") || w.starts_with("bi") => unit("week", 2, &mut s)?,
            w if w.contains("week") => unit("week", 1, &mut s)?,
            w if w.contains("month") => unit("month", 1, &mut s)?,
            w if w.contains("quarter") => unit("month", 3, &mut s)?,
            w if w.contains("year") || w == "annually" => unit("month", 12, &mut s)?,
            _ => unit("day", 1, &mut s)?,
        }
    }
    t = WORD.replace_all(&t, " ").into_owned();
    for c in DAY.captures_iter(&t) {
        s.weekdays.extend(weekday_of(&json!(&c[1])));
    }
    t = DAY.replace_all(&t, " ").into_owned();
    const SMALL: [&str; 18] = [
        "a", "an", "the", "on", "at", "in", "of", "and", "each", "every", "per", "morning",
        "month", "week", "day", "o'clock", "both", "repeat",
    ];
    let left: Vec<&str> = t
        .split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == ':'))
        .filter(|w| !w.is_empty() && !SMALL.contains(w))
        .collect();
    if !left.is_empty() {
        return Err(cannot(&format!(
            "“{}” in “{}”",
            left.join(" "),
            text.trim()
        )));
    }
    Ok(s)
}

const ONCE: [&str; 9] = [
    "",
    "none",
    "once",
    "one time",
    "one-time",
    "no",
    "never",
    "just once",
    "no repeat",
];

/// A repeat as the AI (or the editor) sent it, in its saved shape. `Ok(None)`: it runs once (nothing sent, "none",
/// "once", `{}`). `Err`: what isn't understood, in words for the AI.
pub fn norm(v: &Value) -> Result<Option<Value>, String> {
    let v = match v {
        Value::Null | Value::Bool(false) => return Ok(None),
        // Sent as JSON text, or just its words ("weekly", "every Monday and Thursday at 8").
        Value::String(t) => match serde_json::from_str::<Value>(t) {
            Ok(o @ Value::Object(_)) => return norm(&o),
            _ => json!({ "frequency": t }),
        },
        Value::Object(o) if o.is_empty() => return Ok(None),
        Value::Object(_) => v.clone(),
        _ => return Err(cannot("give an object")),
    };
    let said = |k: &str| !v[k].is_null() && v[k] != json!("") && v[k] != json!([]);
    let word = match &v["frequency"] {
        Value::Null => String::new(),
        Value::String(s) => s.trim().to_lowercase(),
        x => return Err(cannot(&format!("“{x}” isn't a frequency"))),
    };
    let more = [
        "every",
        "weekdays",
        "weekday",
        "monthDay",
        "month_day",
        "monthDays",
        "nth",
        "times",
        "unit",
    ]
    .iter()
    .any(|k| said(k));
    if ONCE.contains(&word.as_str()) && (!word.is_empty() || !more) {
        return if word.is_empty() && said("time") {
            Err(cannot("it has a time but not how often"))
        } else {
            Ok(None)
        };
    }
    let mut s = if word == "custom" || word.is_empty() {
        Said::default()
    } else {
        read_words(&word)?
    };
    // The fields, over the words.
    let days_in = if said("weekdays") {
        &v["weekdays"]
    } else {
        &v["weekday"]
    };
    // One day, or one time, sent beside words that name more ("Mon, Wed and Fri" with weekday 1): the words stand, and
    // a field that says something else is put to the AI.
    let clash = |k: &str| cannot(&format!("“{word}” and {k} {} say different things", v[k]));
    let words_days =
        !s.weekdays.is_empty() && !said("weekdays") && said("weekday") && word != "weekdays";
    if words_days && !weekday_of(&v["weekday"]).is_some_and(|d| s.weekdays.contains(&d)) {
        return Err(clash("weekday"));
    }
    let from_field = !words_days && !parts(days_in).is_empty();
    let plain_weekdays = word == "weekdays" || word == "weekday" || word == "every weekday";
    if from_field && !(plain_weekdays && !said("weekdays")) {
        let mut l = vec![];
        for x in parts(days_in) {
            l.push(weekday_of(&x).ok_or_else(|| {
                cannot(&format!(
                    "{x} isn't a day of the week (0 Sunday to 6 Saturday)"
                ))
            })?);
        }
        // Weekdays only matter to a weekly repeat or an nth weekday: a daily or monthly one keeps none by mistake.
        let monthly = s.unit == Some("month");
        let noise = !said("weekdays")
            && (s.unit == Some("day") || (monthly && !said("nth") && s.nth.is_none()));
        if s.short.is_none() && !noise {
            if s.unit == Some("day") && s.every.unwrap_or(1) == 1 && !said("every") {
                s.unit = Some("week");
            }
            s.weekdays = l;
        }
    }
    let md = ["monthDays", "monthDay", "month_day"]
        .iter()
        .find(|k| said(k))
        .map_or(&Value::Null, |k| &v[*k]);
    if !md.is_null()
        && !matches!(s.unit, Some("day" | "week"))
        && s.short.is_none()
        && s.nth.is_none()
    {
        let from_words = std::mem::take(&mut s.month_days);
        for x in parts(md) {
            let n = match x.as_str().map(|t| t.trim().to_lowercase()) {
                Some(t) if t.starts_with("last") || t == "end" => Some(-1),
                Some(t) => t
                    .trim_end_matches(|c: char| c.is_alphabetic())
                    .parse::<i64>()
                    .ok(),
                None => x.as_i64(),
            };
            s.month_days.push(n.unwrap_or(0));
        }
        if !from_words.is_empty() && !said("monthDays") {
            if s.month_days.iter().any(|d| !from_words.contains(d)) {
                return Err(clash(if said("monthDay") {
                    "monthDay"
                } else {
                    "month_day"
                }));
            }
            s.month_days = from_words;
        }
    }
    if said("nth") {
        // The day of the month sent beside it is only the example's.
        s.month_days = vec![];
        let x = if v["nth"].is_object() {
            &v["nth"]["n"]
        } else {
            &v["nth"]
        };
        let n = match x.as_str().map(|t| t.trim().to_lowercase()) {
            Some(t) if t == "last" => Some(-1),
            Some(t) if t == "first" => Some(1),
            Some(t) if t == "second" => Some(2),
            Some(t) if t == "third" => Some(3),
            Some(t) if t == "fourth" => Some(4),
            Some(t) => t.trim_end_matches(|c: char| c.is_alphabetic()).parse().ok(),
            None => x.as_i64(),
        };
        s.nth = Some(n.unwrap_or(0));
        if v["nth"].is_object() {
            s.weekdays = vec![
                weekday_of(&v["nth"]["weekday"]).ok_or_else(|| cannot("nth needs a weekday"))?,
            ];
        }
    }
    if let Some(u) = v["unit"].as_str() {
        s.unit = Some(match u.trim().to_lowercase().trim_end_matches('s') {
            "day" => "day",
            "week" => "week",
            "month" => "month",
            x => return Err(cannot(&format!("“{x}” isn't day, week or month"))),
        });
    }
    if said("every") {
        let n = v["every"]
            .as_i64()
            .or_else(|| v["every"].as_str().and_then(|x| number(x.trim())))
            .ok_or_else(|| cannot(&format!("every {} isn't a number", v["every"])))?;
        // "biweekly" with every 1 or 2 is still every two weeks; "quarterly" with 3 every three months.
        match s.every {
            Some(w) if w > 1 && n != 1 && n != w => return Err(clash("every")),
            Some(w) if w > 1 => {}
            _ => s.every = Some(n),
        }
    }
    if said("times") || said("time") {
        let mut l = vec![];
        for x in parts(if said("times") {
            &v["times"]
        } else {
            &v["time"]
        }) {
            let w = x.as_str().map_or_else(|| x.to_string(), str::to_owned);
            l.push(
                time_of(&w)
                    .ok_or_else(|| cannot(&format!("“{w}” isn't a time (24-hour, like 08:00)")))?,
            );
        }
        if s.times.is_empty() || said("times") {
            s.times = l;
        } else if l.iter().any(|t| !s.times.contains(t)) {
            return Err(clash("time"));
        }
    }
    build(s).map(Some)
}

fn build(mut s: Said) -> Result<Value, String> {
    s.weekdays.sort_unstable();
    s.weekdays.dedup();
    s.times.sort();
    s.times.dedup();
    s.month_days.sort_unstable();
    s.month_days.dedup();
    let given_times = !s.times.is_empty();
    if !given_times {
        s.times.push("09:00".into());
    }
    let time = s.times[0].clone();
    if let Some(f) = s.short {
        return Ok(json!({ "frequency": f, "time": time }));
    }
    let every = s.every.unwrap_or(1);
    if !(1..=366).contains(&every) {
        return Err(cannot("every has to be 1 or more"));
    }
    if s.nth.is_some_and(|n| !(n == -1 || (1..=4).contains(&n))) {
        return Err(cannot("nth is 1 to 4, or last"));
    }
    if s.month_days
        .iter()
        .any(|d| !(*d == -1 || (1..=31).contains(d)))
    {
        return Err(cannot("a day of the month is 1 to 31, or last"));
    }
    let unit = match s.unit {
        Some(u) => u,
        None if s.nth.is_some() || !s.month_days.is_empty() => "month",
        None if !s.weekdays.is_empty() => "week",
        None => return Err(cannot("say how often")),
    };
    // An nth weekday or a day of the month is monthly; "every Monday" said with "every day" is two repeats.
    if unit != "month" && (s.nth.is_some() || !s.month_days.is_empty()) {
        return Err(cannot("a day of the month goes with a monthly repeat"));
    }
    if unit == "day" && !s.weekdays.is_empty() {
        return Err(cannot("named days go with a weekly repeat"));
    }
    if s.nth.is_some() && s.weekdays.len() != 1 {
        return Err(cannot("nth needs one weekday"));
    }
    if unit == "month" && s.nth.is_none() && !s.weekdays.is_empty() {
        return Err(cannot(
            "a weekday in a monthly repeat needs nth (first, second, last)",
        ));
    }
    if s.nth.is_some() && !s.month_days.is_empty() {
        return Err(cannot(
            "give a day of the month or an nth weekday, not both",
        ));
    }
    // "Twice a week" has to come with its days, "twice a day" with its times.
    if let Some(n) = s.per {
        let have = match unit {
            "day" => {
                if given_times {
                    s.times.len()
                } else {
                    1
                }
            }
            "week" => s.weekdays.len().max(1),
            _ => s.month_days.len().max(1),
        } as i64;
        if have != n {
            return Err(match unit {
                "day" => format!(
                    "say which {n} times of day (times: [\"09:00\", \"16:00\"]): pick sensible ones if the person left it to you, and say which. {HOW}"
                ),
                "week" => format!(
                    "say which {n} days (weekdays: [2, 4]): pick sensible ones if the person left it to you, and say which. {HOW}"
                ),
                _ => format!(
                    "say which {n} days of the month (monthDays: [1, 15]): pick sensible ones if the person left it to you, and say which. {HOW}"
                ),
            });
        }
    }
    let one_time = s.times.len() == 1;
    let five = s.weekdays == [1, 2, 3, 4, 5];
    let days = if s.weekdays.is_empty() {
        vec![1]
    } else {
        s.weekdays.clone()
    };
    let month_days = if s.month_days.is_empty() {
        vec![1]
    } else {
        s.month_days.clone()
    };
    // The editor's own shapes stay as they always were.
    if one_time {
        match unit {
            "day" if every == 1 => return Ok(json!({ "frequency": "daily", "time": time })),
            "week" if every == 1 && five => {
                return Ok(json!({ "frequency": "weekdays", "time": time }));
            }
            "week" if every <= 2 && days.len() == 1 => {
                return Ok(
                    json!({ "frequency": if every == 2 { "biweekly" } else { "weekly" },
                    "weekday": days[0], "time": time }),
                );
            }
            "month"
                if every == 1 && s.nth.is_none() && month_days.len() == 1 && month_days[0] > 0 =>
            {
                return Ok(
                    json!({ "frequency": "monthly", "monthDay": month_days[0], "time": time }),
                );
            }
            _ => {}
        }
    }
    let mut o = json!({ "frequency": "custom", "unit": unit, "every": every, "times": s.times, "time": time });
    match unit {
        "week" => o["weekdays"] = json!(days),
        "month" => match s.nth {
            Some(n) => o["nth"] = json!({ "n": n, "weekday": s.weekdays[0] }),
            None => o["monthDays"] = json!(month_days),
        },
        _ => {}
    }
    Ok(o)
}

/// True when a change says anything about when it runs.
pub fn names_when(change: &Value) -> bool {
    [
        "frequency",
        "every",
        "unit",
        "weekday",
        "weekdays",
        "monthDay",
        "monthDays",
        "month_day",
        "nth",
        "time",
        "times",
    ]
    .iter()
    .any(|k| !change[*k].is_null())
}

/// A saved repeat with the changes asked for ("make it Mondays and Thursdays", "at 10 instead"): what isn't named stays.
pub fn merge(cur: &Value, change: &Value) -> Value {
    let has = |k: &str| !change[k].is_null();
    let mut o: Map<String, Value> = Map::new();
    let days = ["weekday", "weekdays"];
    let month = ["monthDay", "monthDays", "month_day", "nth"];
    let times = ["time", "times"];
    let keep = |o: &mut Map<String, Value>, ks: &[&str]| {
        for k in ks {
            if !cur[*k].is_null() {
                o.insert((*k).into(), cur[*k].clone());
            }
        }
    };
    if !times.iter().any(|k| has(k)) {
        // Words carry their own time ("weekly at 10").
        let in_words = change["frequency"]
            .as_str()
            .and_then(|w| read_words(w).ok())
            .is_some_and(|s| !s.times.is_empty());
        if !in_words {
            keep(
                &mut o,
                if cur["times"].is_array() {
                    &["times"]
                } else {
                    &["time"]
                },
            );
        }
    }
    let new_days = days.iter().any(|k| has(k));
    let new_month = month.iter().any(|k| has(k));
    if has("frequency") {
        let f = change["frequency"]
            .as_str()
            .unwrap_or("")
            .trim()
            .to_lowercase();
        // The same day of the week kept when only how often changes (weekly → every two weeks).
        if !new_days && ["weekly", "biweekly"].contains(&f.as_str()) {
            keep(&mut o, &days);
        }
        if !new_month && f == "monthly" {
            keep(&mut o, &month);
        }
    } else if new_days
        && !has("nth")
        && cur["unit"] != json!("month")
        && cur["frequency"] != json!("monthly")
    {
        let every = match cur["frequency"].as_str() {
            Some("biweekly") => json!(2),
            Some("custom") if cur["unit"] == json!("week") => cur["every"].clone(),
            _ => json!(1),
        };
        o.insert("frequency".into(), json!("weekly"));
        o.insert("every".into(), every);
    } else {
        keep(&mut o, &["frequency", "unit", "every"]);
        if !new_days && !(new_month && cur["nth"].is_null()) {
            keep(&mut o, &days);
        }
        if !new_month {
            keep(&mut o, &month);
        } else if cur["unit"] != json!("month") {
            // A day of the month given to a weekly or daily one makes it monthly.
            o.insert("frequency".into(), json!("monthly"));
            for k in ["unit", "every"].iter().chain(&days) {
                o.remove(*k);
            }
        }
        if has("every") && cur["frequency"] == json!("biweekly") {
            o.insert("frequency".into(), json!("weekly"));
        }
    }
    for k in ["frequency", "unit", "every"]
        .iter()
        .chain(&days)
        .chain(&month)
        .chain(&times)
    {
        if has(k) {
            o.insert((*k).into(), change[*k].clone());
        }
    }
    Value::Object(o)
}

/// About how many runs a repeat makes in a month.
pub fn runs_a_month(repeat: Option<&Value>) -> f64 {
    let Some(r) = repeat else { return 1.0 };
    match r["frequency"].as_str() {
        Some("every15") => 2920.0,
        Some("hourly") => 730.0,
        Some("every4h") => 182.5,
        Some("every6h") => 121.7,
        Some("daily") => 30.0,
        Some("weekdays") => 21.7,
        Some("weekly") => 4.3,
        Some("biweekly") => 2.17,
        Some("custom") => {
            let n = |k: &str| r[k].as_array().map_or(1, |a| a.len().max(1)) as f64;
            let every = r["every"].as_f64().unwrap_or(1.0).max(1.0);
            n("times") / every
                * match r["unit"].as_str() {
                    Some("day") => 30.0,
                    Some("week") => 4.345 * n("weekdays"),
                    _ => n("monthDays"),
                }
        }
        _ => 1.0,
    }
}

fn list(l: &[String]) -> String {
    match l {
        [] => String::new(),
        [a] => a.clone(),
        [head @ .., last] => format!("{} and {last}", head.join(", ")),
    }
}
/// 1 → "1st", 22 → "22nd".
pub fn ordinal(d: i64) -> String {
    let th = match (d % 10, d % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{d}{th}")
}
fn nums(v: &Value) -> Vec<i64> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_i64)
        .collect()
}
fn times_of(v: &Value) -> Vec<String> {
    let l: Vec<String> = v["times"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(str::to_owned))
        .collect();
    if l.is_empty() {
        vec![v["time"].as_str().unwrap_or("09:00").to_owned()]
    } else {
        l
    }
}

/// A custom repeat in words: "Mon, Wed and Fri 08:00", "Every 3 days 09:00", "Last Friday of the month 09:00".
pub fn custom_line(v: &Value) -> String {
    let every = v["every"].as_i64().unwrap_or(1);
    let time = list(&times_of(v));
    let name = |d: i64| DAY_NAMES[d.clamp(0, 6) as usize];
    let when = match v["unit"].as_str() {
        Some("day") if every == 1 => "Daily".to_owned(),
        Some("day") => format!("Every {every} days"),
        Some("week") => {
            let mut d = nums(&v["weekdays"]);
            // Monday first, as people say them.
            d.sort_by_key(|x| (x + 6) % 7);
            let days = if d == [1, 2, 3, 4, 5] {
                "weekdays".to_owned()
            } else if d.len() == 1 {
                name(d[0]).to_owned()
            } else {
                list(
                    &d.iter()
                        .map(|x| name(*x)[..3].to_owned())
                        .collect::<Vec<_>>(),
                )
            };
            match (every, days.as_str()) {
                (1, "weekdays") => "Weekdays".to_owned(),
                (1, _) if d.len() == 1 => format!("{days}s"),
                (1, _) => days,
                _ => format!("Every {every} weeks on {days}"),
            }
        }
        _ => {
            let day = match v["nth"]["n"].as_i64() {
                Some(n) => {
                    let w = name(v["nth"]["weekday"].as_i64().unwrap_or(1));
                    if n < 0 {
                        format!("last {w}")
                    } else {
                        format!("{} {w}", ordinal(n))
                    }
                }
                None => {
                    let mut d = nums(&v["monthDays"]);
                    d.sort_by_key(|x| if *x < 0 { 99 } else { *x });
                    list(
                        &d.iter()
                            .map(|x| {
                                if *x < 0 {
                                    "last day".into()
                                } else {
                                    ordinal(*x)
                                }
                            })
                            .collect::<Vec<_>>(),
                    )
                }
            };
            if every == 1 {
                let mut c = day.chars();
                let day = c
                    .next()
                    .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                    .unwrap_or_default();
                format!("{day} of the month")
            } else {
                format!("Every {every} months on the {day}")
            }
        }
    };
    format!("{when} {time}")
}

/// The days (0 when there is none) a monthly repeat falls on in month `m` (0-11, overflowing) of `y`; a day the month
/// doesn't have (29, 30, 31) is its last day.
pub fn days_in_month(y: i64, m: i64, days: &[i64]) -> Vec<i64> {
    let last = (date_utc(y, m + 1, 1, 0, 0) - date_utc(y, m, 1, 0, 0)) / 86_400_000;
    let mut out: Vec<i64> = days
        .iter()
        .map(|d| if *d < 0 { last } else { (*d).clamp(1, last) })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}
fn nth_day(y: i64, m: i64, n: i64, weekday: i64) -> i64 {
    // 1 January 1970 was a Thursday (4).
    let first = (date_utc(y, m, 1, 0, 0).div_euclid(86_400_000) + 4).rem_euclid(7);
    let d = 1 + (weekday - first).rem_euclid(7);
    if n > 0 {
        return d + (n - 1) * 7;
    }
    let last = days_in_month(y, m, &[-1])[0];
    d + (last - d) / 7 * 7
}

/// A custom repeat's next run strictly after `after`. With an anchor (the run that was due) every N days, weeks or
/// months keeps its count from there, back as well as forward; without one, the soonest day that fits.
pub fn next_custom(v: &Value, anchor: Option<i64>, after: i64, tz: &str) -> Option<i64> {
    let every = v["every"].as_i64().unwrap_or(1).max(1);
    let every = if anchor.is_some() { every } else { 1 };
    let (y, m, d, wd) = local(tz, anchor.unwrap_or(after));
    let (ay, am, _, _) = local(tz, after);
    let times = times_of(v);
    let unit = v["unit"].as_str().unwrap_or("month");
    // The step `after` falls in, counted from the anchor; one before it to three after covers every case.
    let gone = (after - anchor.unwrap_or(after)).div_euclid(86_400_000);
    let k0 = match unit {
        "day" => gone.div_euclid(every),
        "week" => gone.div_euclid(7 * every),
        _ => ((ay * 12 + am) - (y * 12 + m)).div_euclid(every),
    };
    let monday = d - (wd + 6) % 7;
    let mut best: Option<i64> = None;
    for k in k0 - 1..=k0 + 3 {
        let (mm, days): (i64, Vec<i64>) = match unit {
            "day" => (m, vec![d + k * every]),
            "week" => (
                m,
                nums(&v["weekdays"])
                    .iter()
                    .map(|w| monday + (w + 6) % 7 + k * every * 7)
                    .collect(),
            ),
            _ => {
                let mm = m + k * every;
                let days = match v["nth"]["n"].as_i64() {
                    Some(n) => vec![nth_day(y, mm, n, v["nth"]["weekday"].as_i64().unwrap_or(1))],
                    None => days_in_month(y, mm, &nums(&v["monthDays"])),
                };
                (mm, days)
            }
        };
        for day in days {
            for t in &times {
                let at = at_local(tz, y, mm, day, t);
                if at > after && best.is_none_or(|b| at < b) {
                    best = Some(at);
                }
            }
        }
    }
    best
}

/// This repeat counts from the run before (every N of something), so an edit keeps its days.
pub fn counts(v: &Value) -> bool {
    v["frequency"] == json!("biweekly")
        || (v["frequency"] == json!("custom") && v["every"].as_i64().unwrap_or(1) > 1)
}
/// An edit from `a` to `b` keeps which weeks (days, months) it runs in.
pub fn same_count(a: &Value, b: &Value) -> bool {
    if !counts(a) || !counts(b) || a["frequency"] != b["frequency"] {
        return false;
    }
    if a["frequency"] == json!("biweekly") {
        return a["weekday"].as_i64() == b["weekday"].as_i64();
    }
    a["unit"] == b["unit"] && a["every"] == b["every"]
}

/// The editor's value is one this app can keep (what `norm` would save), or why not.
pub fn check(v: &Value) -> Result<Value, String> {
    let f = v["frequency"].as_str().unwrap_or("");
    if f != "custom" && !SIMPLE.contains(&f) {
        return Err("That timing isn't valid".into());
    }
    norm(v)?.ok_or_else(|| "That timing isn't valid".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::b::schedules::{next_run, on_cycle, when_line};
    // 2026-12-21T14:00:00Z is a Monday, 09:00 in New York.
    const AT: i64 = 1_797_861_600_000;
    const NY: &str = "America/New_York";
    fn line(v: &Value) -> String {
        norm(v)
            .unwrap_or_else(|e| panic!("{v}: {e}"))
            .map_or("once".into(), |r| when_line(&r))
    }
    /// The first `n` runs after AT, as "Mon 21 Dec 09:00" in New York.
    fn runs(v: Value, n: usize) -> Vec<String> {
        let v = norm(&v).expect("read").expect("repeats");
        let mut at = next_run(&v, AT, NY).expect("first");
        let mut out = vec![];
        for _ in 0..n {
            let t = jiff::tz::TimeZone::get(NY)
                .expect("ny")
                .to_datetime(jiff::Timestamp::from_millisecond(at).expect("ts"));
            out.push(t.strftime("%a %-d %b %H:%M").to_string());
            at = on_cycle(&v, at, at, NY).expect("next");
        }
        out
    }

    #[test]
    fn words_and_fields_are_read_the_same() {
        for (v, want) in [
            (json!("every Monday"), "Mondays 09:00"),
            (
                json!({ "frequency": "Monday, Wednesday and Friday", "weekday": 1, "time": "08:00" }),
                "Mon, Wed and Fri 08:00",
            ),
            (
                json!({ "frequency": "weekly", "weekday": 2, "monthDay": 1, "time": "09:00" }),
                "Tuesdays 09:00",
            ),
            (
                json!({ "frequency": "daily", "weekday": 1, "monthDay": 1, "time": "09:00" }),
                "Daily 09:00",
            ),
            (
                json!({ "frequency": "monthly", "weekday": 1, "monthDay": 15 }),
                "15th of the month 09:00",
            ),
            (
                json!({ "frequency": "quarterly", "every": 1 }),
                "Every 3 months on the 1st 09:00",
            ),
            (
                json!("every second Tuesday of the month"),
                "2nd Tuesday of the month 09:00",
            ),
            (
                json!("Monday, Wednesday and Friday at 8"),
                "Mon, Wed and Fri 08:00",
            ),
            (
                json!({ "frequency": "weekly", "weekdays": [1, 3, 5], "time": "08:00" }),
                "Mon, Wed and Fri 08:00",
            ),
            (
                json!({ "frequency": "weekly", "weekday": "Mon, Wed and Fri", "time": "8:00" }),
                "Mon, Wed and Fri 08:00",
            ),
            (
                json!({ "frequency": "twice a week", "weekdays": ["Tuesday", "Thursday"] }),
                "Tue and Thu 09:00",
            ),
            (json!("every 3 days"), "Every 3 days 09:00"),
            (
                json!({ "frequency": "daily", "every": 3, "time": "10:30" }),
                "Every 3 days 10:30",
            ),
            (json!("every 6 weeks"), "Every 6 weeks on Monday 09:00"),
            (
                json!({ "frequency": "weekly", "every": 6, "weekday": 4 }),
                "Every 6 weeks on Thursday 09:00",
            ),
            (json!("quarterly"), "Every 3 months on the 1st 09:00"),
            (
                json!("last Friday of the month"),
                "Last Friday of the month 09:00",
            ),
            (
                json!({ "frequency": "monthly", "nth": "last", "weekday": 5, "time": "17:00" }),
                "Last Friday of the month 17:00",
            ),
            (
                json!("last day of the month at 5pm"),
                "Last day of the month 17:00",
            ),
            (
                json!({ "frequency": "monthly", "monthDay": "last" }),
                "Last day of the month 09:00",
            ),
            (
                json!({ "frequency": "twice a day", "times": ["09:00", "16:00"] }),
                "Daily 09:00 and 16:00",
            ),
            (json!("every day at 9am and 4pm"), "Daily 09:00 and 16:00"),
            (
                json!("the 1st and 15th of every month"),
                "1st and 15th of the month 09:00",
            ),
            (json!("weekdays at 7:30"), "Weekdays 07:30"),
            (
                json!({ "frequency": "monthly", "monthDay": 31 }),
                "31st of the month 09:00",
            ),
            (json!("fortnightly"), "Every 2 weeks on Monday 09:00"),
            (
                json!("every other Thursday"),
                "Every 2 weeks on Thursday 09:00",
            ),
            (json!("weekends"), "Sat and Sun 09:00"),
            // Old saved shapes, unchanged.
            (
                json!({ "frequency": "weekly", "weekday": 2, "time": "10:30" }),
                "Tuesdays 10:30",
            ),
            (
                json!({ "frequency": "monthly", "monthDay": 1, "time": "09:00" }),
                "1st of the month 09:00",
            ),
            (
                json!({ "frequency": "daily", "time": "09:00" }),
                "Daily 09:00",
            ),
            (json!("none"), "once"),
            (json!({}), "once"),
            (json!(null), "once"),
        ] {
            assert_eq!(line(&v), want, "{v}");
            // Its saved shape reads back as itself.
            if let Some(r) = norm(&v).expect("read") {
                assert_eq!(norm(&r).expect("again").as_ref(), Some(&r), "{v}");
            }
        }
    }

    #[test]
    fn what_is_not_understood_goes_back() {
        for v in [
            json!("whenever Mercury is in retrograde"),
            json!("every Monday except in August"),
            json!("twice a week"),
            json!("twice a day"),
            json!("sometimes"),
            json!({ "frequency": "weekly", "weekday": "Funday" }),
            json!({ "frequency": "weekly", "weekday": 9 }),
            json!({ "frequency": "daily", "time": "25:00" }),
            json!({ "frequency": "daily", "time": "early" }),
            json!({ "frequency": "monthly", "monthDay": 40 }),
            json!({ "frequency": "monthly", "nth": 7, "weekday": 1 }),
            json!({ "frequency": "every 7 minutes" }),
            json!({ "time": "09:00" }),
            json!({ "frequency": "daily", "every": "lots" }),
            json!(["weekly"]),
            json!({ "frequency": "every Monday and Thursday", "weekday": 3 }),
            json!({ "frequency": "daily", "every": 3, "weekdays": [1] }),
            json!({ "frequency": "monthly", "weekdays": [1, 3] }),
        ] {
            let e = norm(&v).expect_err(&v.to_string());
            assert!(e.contains("weekdays: a list"), "says how: {e}");
        }
    }

    #[test]
    fn next_runs() {
        assert_eq!(
            runs(json!("Monday, Wednesday and Friday at 8"), 4),
            [
                "Wed 23 Dec 08:00",
                "Fri 25 Dec 08:00",
                "Mon 28 Dec 08:00",
                "Wed 30 Dec 08:00"
            ]
        );
        assert_eq!(
            runs(json!("every day at 9am and 4pm"), 3),
            ["Mon 21 Dec 16:00", "Tue 22 Dec 09:00", "Tue 22 Dec 16:00"]
        );
        assert_eq!(
            runs(json!("every 3 days at 10:00"), 3),
            ["Mon 21 Dec 10:00", "Thu 24 Dec 10:00", "Sun 27 Dec 10:00"]
        );
        assert_eq!(
            runs(
                json!({ "frequency": "weekly", "every": 6, "weekdays": [2, 4] }),
                4
            ),
            [
                "Tue 22 Dec 09:00",
                "Thu 24 Dec 09:00",
                "Tue 2 Feb 09:00",
                "Thu 4 Feb 09:00"
            ]
        );
        assert_eq!(
            runs(json!("quarterly"), 3),
            ["Fri 1 Jan 09:00", "Thu 1 Apr 09:00", "Thu 1 Jul 09:00"]
        );
        assert_eq!(
            runs(json!("last Friday of the month"), 3),
            ["Fri 25 Dec 09:00", "Fri 29 Jan 09:00", "Fri 26 Feb 09:00"]
        );
        assert_eq!(
            runs(json!("second Tuesday of the month"), 2),
            ["Tue 12 Jan 09:00", "Tue 9 Feb 09:00"]
        );
        // The 31st: the last day of a shorter month, and back to the 31st after it.
        assert_eq!(
            runs(json!({ "frequency": "monthly", "monthDay": 31 }), 4),
            [
                "Thu 31 Dec 09:00",
                "Sun 31 Jan 09:00",
                "Sun 28 Feb 09:00",
                "Wed 31 Mar 09:00"
            ]
        );
        assert_eq!(
            runs(json!("last day of the month"), 3),
            ["Thu 31 Dec 09:00", "Sun 31 Jan 09:00", "Sun 28 Feb 09:00"]
        );
    }

    #[test]
    fn skip_and_undo_keep_the_count() {
        let v = norm(&json!({ "frequency": "weekly", "every": 6, "weekday": 2 }))
            .expect("read")
            .expect("repeats");
        let first = next_run(&v, AT, NY).expect("first");
        let skipped = on_cycle(&v, first, first + 60_000, NY).expect("skip");
        assert_eq!((skipped - first).div_euclid(86_400_000), 42);
        assert_eq!(on_cycle(&v, skipped, AT, NY), Some(first), "undo");
        // Woken long after: still on its own weeks.
        let late = on_cycle(&v, first, first + 50 * 86_400_000, NY).expect("late");
        assert_eq!((late - first + 3_600_000).div_euclid(86_400_000) % 42, 0);
        assert!(same_count(
            &v,
            &norm(&json!({ "frequency": "weekly", "every": 6, "weekday": 4 }))
                .expect("read")
                .expect("r")
        ));
    }

    #[test]
    fn a_change_keeps_what_was_not_named() {
        let mwf = norm(&json!("Monday, Wednesday and Friday at 8"))
            .expect("read")
            .expect("r");
        let change = |cur: &Value, c: Value| line(&merge(cur, &c));
        assert_eq!(
            change(&mwf, json!({ "time": "10:00" })),
            "Mon, Wed and Fri 10:00"
        );
        assert_eq!(
            change(&mwf, json!({ "weekdays": [2, 4] })),
            "Tue and Thu 08:00"
        );
        assert_eq!(change(&mwf, json!({ "frequency": "daily" })), "Daily 08:00");
        assert_eq!(
            change(&mwf, json!({ "frequency": "monthly", "monthDay": 30 })),
            "30th of the month 08:00"
        );
        let weekly = json!({ "frequency": "weekly", "weekday": 4, "time": "10:00" });
        assert_eq!(
            change(&weekly, json!({ "frequency": "biweekly" })),
            "Every 2 weeks on Thursday 10:00"
        );
        assert_eq!(
            change(&weekly, json!({ "monthDay": 15 })),
            "15th of the month 10:00"
        );
        assert_eq!(
            change(
                &json!({ "frequency": "biweekly", "weekday": 4, "time": "10:00" }),
                json!({ "every": 3 })
            ),
            "Every 3 weeks on Thursday 10:00"
        );
        assert_eq!(
            change(&weekly, json!({ "every": 3 })),
            "Every 3 weeks on Thursday 10:00"
        );
        assert_eq!(
            change(&weekly, json!({ "times": ["09:00", "15:00"] })),
            "Thursdays 09:00 and 15:00"
        );
        assert_eq!(
            change(
                &json!({ "frequency": "monthly", "monthDay": 1, "time": "09:00" }),
                json!({ "nth": "last", "weekday": 5 })
            ),
            "Last Friday of the month 09:00"
        );
    }

    #[test]
    fn runs_a_month_counts_every_one() {
        let n = |v: Value| runs_a_month(norm(&v).expect("read").as_ref());
        assert!((n(json!("Monday, Wednesday and Friday at 8")) - 13.035).abs() < 0.01);
        assert!((n(json!("every day at 9am and 4pm")) - 60.0).abs() < 0.01);
        assert!((n(json!("every 3 days")) - 10.0).abs() < 0.01);
        assert!((n(json!("quarterly")) - 1.0 / 3.0).abs() < 0.01);
        assert!((n(json!("the 1st and 15th of every month")) - 2.0).abs() < 0.01);
        assert!((n(json!("weekly")) - 4.3).abs() < 0.01);
    }
}
