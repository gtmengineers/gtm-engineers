use jiff::{Timestamp, tz::TimeZone};
pub const LOCALE: &str = "en-US";
/// An explicit zone keeps output independent of the host; pass UTC for OSS `{utc:true}`.
pub fn format_ms(ms: i64, zone: &str, kind: &str) -> String {
    let Ok(t) = Timestamp::from_millisecond(ms) else {
        return "Invalid Date".into();
    };
    let Ok(z) = TimeZone::get(zone) else {
        return "Invalid Date".into();
    };
    let d = t.to_zoned_datetime(z);
    let day = d.strftime("%b %-d").to_string();
    let weekday = d.strftime("%a").to_string();
    let time = d.strftime("%-I:%M %p").to_string();
    match kind {
        "fmtDay" => day,
        "fmtDate" => format!(
            "{day}, {}",
            if d.year() <= 0 {
                1 - i32::from(d.year())
            } else {
                i32::from(d.year())
            }
        ),
        "fmtWeekday" => format!("{weekday}, {day}"),
        "fmtTime" => time,
        "fmtDayTime" => format!("{day}, {time}"),
        "fmtWeekdayTime" => format!("{weekday}, {day}, {time}"),
        _ => "Invalid Date".into(),
    }
}
fn parse_timestamp(input: &str, local_zone: &str) -> Option<Timestamp> {
    input
        .parse::<Timestamp>()
        .ok()
        .or_else(|| {
            input
                .get(..10)
                .filter(|_| input.len() == 10)?
                .parse::<jiff::civil::Date>()
                .ok()
                .and_then(|d| TimeZone::UTC.to_timestamp(d.at(0, 0, 0, 0)).ok())
        })
        .or_else(|| {
            input
                .parse::<jiff::civil::DateTime>()
                .ok()
                .and_then(|d| TimeZone::get(local_zone).ok()?.to_zoned_datetime(d).ok())
                .map(|d| d.timestamp())
        })
}
pub fn format_str(input: &str, zone: &str, kind: &str) -> String {
    parse_timestamp(input, zone).map_or_else(
        || "Invalid Date".into(),
        |t| format_ms(t.as_millisecond(), zone, kind),
    )
}
pub fn fmt_clock(t: &str) -> String {
    let trimmed = t.trim_matches(crate::js::whitespace);
    let Some((h, m)) = trimmed.split_once(':') else {
        return t.into();
    };
    if !(1..=2).contains(&h.len())
        || m.len() != 2
        || !h.bytes().chain(m.bytes()).all(|b| b.is_ascii_digit())
    {
        return t.into();
    }
    let Ok(h) = h.parse::<u32>() else {
        return t.into();
    };
    if h > 23 {
        return t.into();
    }
    format!(
        "{}:{m} {}",
        if h % 12 == 0 { 12 } else { h % 12 },
        if h < 12 { "AM" } else { "PM" }
    )
}
pub fn fmt_hour(h: f64) -> String {
    let n = h % 12.0;
    format!(
        "{} {}",
        if n == 0.0 { 12.0 } else { n },
        if h < 12.0 { "AM" } else { "PM" }
    )
}

/// Rust equivalent of the string/number/Date input union. Date objects supply epoch milliseconds.
#[derive(Clone, Copy, Debug)]
pub enum DateInput<'a> {
    Text(&'a str),
    Milliseconds(i64),
}
#[derive(Clone, Copy, Debug)]
/// Inject the local zone used by the OSS process (for example America/New_York).
pub struct DateOptions<'a> {
    pub utc: bool,
    pub year: bool,
    pub zone: &'a str,
}
impl<'a> DateOptions<'a> {
    /// Supply the application's local zone explicitly; clock/host state is never consulted.
    pub fn new(zone: &'a str) -> Self {
        Self {
            utc: false,
            year: false,
            zone,
        }
    }
}
fn render(input: DateInput<'_>, options: DateOptions<'_>, kind: &str) -> String {
    let zone = if options.utc { "UTC" } else { options.zone };
    match input {
        DateInput::Text(s) => parse_timestamp(s, options.zone).map_or_else(
            || "Invalid Date".into(),
            |t| format_ms(t.as_millisecond(), zone, kind),
        ),
        DateInput::Milliseconds(ms) => format_ms(ms, zone, kind),
    }
}
pub fn fmt_day(input: DateInput<'_>, options: DateOptions<'_>) -> String {
    render(
        input,
        options,
        if options.year { "fmtDate" } else { "fmtDay" },
    )
}
pub fn fmt_date(input: DateInput<'_>, options: DateOptions<'_>) -> String {
    render(input, options, "fmtDate")
}
pub fn fmt_weekday(input: DateInput<'_>, options: DateOptions<'_>) -> String {
    render(input, options, "fmtWeekday")
}
pub fn fmt_time(input: DateInput<'_>, options: DateOptions<'_>) -> String {
    render(input, options, "fmtTime")
}
pub fn fmt_day_time(input: DateInput<'_>, options: DateOptions<'_>) -> String {
    render(input, options, "fmtDayTime")
}
pub fn fmt_weekday_time(input: DateInput<'_>, options: DateOptions<'_>) -> String {
    render(input, options, "fmtWeekdayTime")
}

/// JS TimeClip truncates fractional milliseconds and rejects non-finite/out-of-range values.
pub fn format_number(ms: f64, zone: &str, kind: &str) -> String {
    if !ms.is_finite() || ms.abs() > 8_640_000_000_000_000.0 {
        return "Invalid Date".into();
    }
    format_ms(ms.trunc() as i64, zone, kind)
}
