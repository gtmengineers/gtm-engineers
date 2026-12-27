//! The sending planner (Node `outbound/planner.ts`): "200 emails a day" becomes mailboxes, domains, cost and one ready
//! date. It only plans; buying stays in the sending tool. Path A prices are Instantly's list as of Nov 2026; Path B
//! is an estimate.

use crate::toolkit::js;
use chrono::{Duration, NaiveDate, Utc};
use serde_json::{Value, json};

pub const PER_GOOGLE: f64 = 15.;
pub const PER_MICROSOFT: f64 = 3.;
pub const GOOGLE_PER_DOMAIN: f64 = 3.;
pub const MS_PER_DOMAIN: f64 = 50.;

/// `planSending(input)`: input `{perDay, mix, reserve, prewarmed, start?}` as the screen sends it.
pub fn plan_sending(i: &Value, today: NaiveDate) -> Value {
    let raw = js::to_number(&i["perDay"]);
    let per_day = if raw.is_nan() {
        f64::NAN
    } else {
        js::round(raw).clamp(10., 20000.)
    };
    let ms_share = if i["mix"] == "mixed" { 0.5 } else { 0. };
    let reserve_on = js::truthy(&i["reserve"]);
    let prewarmed = js::truthy(&i["prewarmed"]);
    let google = ((per_day * (1. - ms_share)) / PER_GOOGLE).ceil();
    let microsoft = ((per_day * ms_share) / PER_MICROSOFT).ceil();
    let reserve = if reserve_on { google + microsoft } else { 0. };
    let g_domains = ((google + if reserve_on { google } else { 0. }) / GOOGLE_PER_DOMAIN).ceil();
    let m_domains = if microsoft != 0. && !microsoft.is_nan() {
        ((microsoft + if reserve_on { microsoft } else { 0. }) / MS_PER_DOMAIN).ceil()
    } else {
        0.
    };
    let boxes = google + microsoft + reserve;
    let a_monthly = (google + if reserve_on { google } else { 0. })
        * if prewarmed { 10. } else { 5. }
        + m_domains * 20.;
    let a_yearly = g_domains * 15.;
    let b_monthly = js::round((google + microsoft + reserve) * 3.5);
    let b_yearly = (g_domains + m_domains) * 11.;
    let start = i["start"]
        .as_str()
        .filter(|s| !s.is_empty())
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .unwrap_or(today);
    let warm: i64 = if prewarmed { 1 } else { 15 };
    let iso = |d: NaiveDate| d.format("%Y-%m-%d").to_string();
    let mut ramp = vec![];
    let mut ready: Option<NaiveDate> = None;
    for d in 0..warm + 14 {
        let k = d - warm;
        let g = if k < 0 {
            0.
        } else {
            PER_GOOGLE.min(5. + k as f64)
        };
        let m = if k < 0 {
            0.
        } else {
            PER_MICROSOFT.min(1. + k as f64)
        };
        let total = google * g + microsoft * m;
        let day = start + Duration::days(d);
        ramp.push(json!({ "day": iso(day), "perDay": js::jnum(total) }));
        if ready.is_none() && total >= per_day {
            ready = Some(day);
        }
    }
    let n = js::jnum;
    json!({
        "mailboxes": { "google": n(google), "microsoft": n(microsoft), "reserve": n(reserve), "total": n(boxes) },
        "domains": { "google": n(g_domains), "microsoft": n(m_domains), "total": n(g_domains + m_domains) },
        "perMailbox": { "google": n(PER_GOOGLE), "microsoft": n(PER_MICROSOFT) },
        "cost": [
            { "path": "A", "label": if prewarmed { "Pre-warmed from Instantly" } else { "New from Instantly" }, "monthly": n(a_monthly), "yearly": n(a_yearly), "note": "Instantly's list prices; plus its sending plan (Hypergrowth $107 a month for 25,000 contacts and webhooks)" },
            { "path": "B", "label": "Separate domain and mailbox providers", "monthly": n(b_monthly), "yearly": n(b_yearly), "note": "Cheapest; three accounts; 15 days of warm-up" },
        ],
        "ready": iso(ready.unwrap_or(start + Duration::days(warm + 11))),
        "ramp": ramp,
    })
}

/// Today in UTC (Node `new Date()` as an ISO day).
pub fn today() -> NaiveDate {
    Utc::now().date_naive()
}
