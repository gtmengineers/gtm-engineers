//! Microsoft Clarity → warehouse, on the company's own sign-in. Clarity answers only so many questions a day (ten is
//! what it publishes) about at most three days each, so a run spends them on what matters most:
//! 1. today's visits, then the days since the last run: one row a visit, with its recording and where it got stuck;
//! 2. each finished day's numbers: visits, and per page visits, dead clicks and rage clicks;
//! 3. three more days of older visits, until a month is in.
//!
//! The visits come in a fixed form. The numbers are an answer to a question in words: the columns are named after the
//! question, and a misread date comes back as 0. A day's numbers are kept only when they agree that somebody came.
//! What people typed is never kept, nor what follows a page's address (it can hold names and emails).

use super::super::store::{Metric, dims, put_metrics, put_raw, start_over};
use super::super::{Connector, Meta, RunCtx, RunResult, SR, SyncError, Wh, cur_str, day, iso};
use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, Utc};
use futures::future::BoxFuture;
use gtm_connections::clarity::{self, Clarity, ReadErr};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

pub const A_DAY: i64 = 10;
const HISTORY: i64 = 30;
const SPAN: i64 = 3;

pub struct ClaritySource;

fn mapped(e: ReadErr) -> SyncError {
    match e {
        ReadErr::Later => SyncError::RateLimited(6 * 3_600_000),
        ReadErr::Ended => SyncError::NotConnected,
        ReadErr::Said(m) => SyncError::Failed(m),
    }
}
fn midnight(d: NaiveDate) -> DateTime<Utc> {
    d.and_time(chrono::NaiveTime::MIN).and_utc()
}

/// A page's address without what follows it, or None when it isn't one.
fn page(v: &Value) -> Option<String> {
    let s = v.as_str()?.trim();
    if s.starts_with('/') {
        return Some(s.split(['?', '#']).next().unwrap_or(s).to_owned());
    }
    let mut u = url::Url::parse(s).ok().filter(|u| u.has_host())?;
    u.set_query(None);
    u.set_fragment(None);
    let _ = u.set_username("");
    let _ = u.set_password(None);
    Some(u.into())
}
fn number(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().replace(',', "").parse().ok(),
        _ => None,
    }
    .filter(|n: &f64| n.is_finite())
}

/// "41 seconds and 2 minutes" → 2.7.
fn minutes(v: &Value) -> Option<f64> {
    static PART: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)(\d+(?:\.\d+)?)\s*(second|minute|hour)").expect("re"));
    let s = v.as_str()?;
    let mut any = false;
    let mut secs = 0.;
    for c in PART.captures_iter(s) {
        any = true;
        let each = match c[2].to_lowercase().as_str() {
            "second" => 1.,
            "minute" => 60.,
            _ => 3600.,
        };
        secs += c[1].parse::<f64>().unwrap_or(0.) * each;
    }
    any.then(|| (secs / 6.).round() / 10.)
}
fn moment(v: &Value) -> Option<DateTime<Utc>> {
    let s = v.as_str()?.trim();
    DateTime::parse_from_rfc3339(s)
        .map(|t| t.to_utc())
        .ok()
        .or_else(|| {
            NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S%.f")
                .or_else(|_| NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f"))
                .ok()
                .map(|t| t.and_utc())
        })
}

/// One visit as it's kept: its own id, and when, how long, the pages in order, and what went wrong on each.
fn visit(v: &Value) -> Option<(String, Value)> {
    let link = v["link"].as_str().filter(|l| l.starts_with("https://"))?;
    let id = link.split_once("/player/").map_or(link, |x| x.1);
    let at = moment(&v["timestamp"])?;
    let mut pages = vec![];
    for p in v["timeline"].as_array().into_iter().flatten() {
        let Some(url) = page(&p["url"]) else { continue };
        let (mut dead, mut rage, mut back, mut errors) = (0, 0, 0, 0);
        let mut stuck: Vec<String> = vec![];
        for e in p["timelineEvents"].as_array().into_iter().flatten() {
            let kind = e["eventtype"].as_str().unwrap_or("").to_lowercase();
            let what = if kind.contains("dead") {
                dead += 1;
                "dead click"
            } else if kind.contains("rage") {
                rage += 1;
                "rage click"
            } else if kind.contains("quick") {
                back += 1;
                continue;
            } else if kind.contains("error") {
                errors += 1;
                continue;
            } else {
                continue;
            };
            let on = e["text"].as_str().unwrap_or("").trim();
            if !on.is_empty() && stuck.len() < 20 {
                stuck.push(format!("{what} on “{}”", crate::toolkit::js::slice(on, 80)));
            }
        }
        pages.push(
            json!({ "page": url, "seconds": number(&p["duration"]).map(|ms| (ms / 1000.).round()),
            "dead": dead, "rage": rage, "back": back, "errors": errors, "stuck": stuck }),
        );
    }
    Some((
        id.to_owned(),
        json!({ "at": at.to_rfc3339(), "link": link, "minutes": minutes(&v["totalDuration"]), "active_minutes": minutes(&v["activeDuration"]),
            "pages": number(&v["pagesCount"]), "clicks": number(&v["sessionClickCount"]), "path": pages }),
    ))
}

/// The answer to "<something> per page": the page and its number in each row. None when it isn't that.
fn per_page(rows: &[Value], word: &str) -> Option<Vec<(String, f64)>> {
    let mut out: Vec<(String, f64)> = vec![];
    for r in rows {
        let r = r.as_object()?;
        let Some(p) = r.values().find_map(page) else {
            continue;
        };
        let nums: Vec<(&String, f64)> = r
            .iter()
            .filter_map(|(k, v)| number(v).map(|n| (k, n)))
            .collect();
        let n = nums
            .iter()
            .find(|(k, _)| k.to_lowercase().contains(word))
            .or_else(|| nums.first().filter(|_| nums.len() == 1))?
            .1;
        match out.iter_mut().find(|x| x.0 == p) {
            Some(x) => x.1 += n,
            None => out.push((p, n)),
        }
    }
    (!out.is_empty() || rows.is_empty()).then_some(out)
}
/// The answer to "how many visits": one number.
fn total(rows: &[Value]) -> Option<f64> {
    let r = rows.first()?.as_object()?;
    r.iter()
        .filter(|(k, _)| k.to_lowercase().contains("session"))
        .chain(r.iter())
        .find_map(|(_, v)| number(v))
}

struct Run<'a> {
    w: &'a Wh,
    co: &'a str,
    c: Clarity,
    left: i64,
    rows: i64,
}
impl Run<'_> {
    async fn visits(&mut self, from: DateTime<Utc>, to: DateTime<Utc>) -> SR<()> {
        self.left -= 1;
        let got = self.c.visits(from, to).await.map_err(mapped)?;
        let kept: Vec<(String, Value)> = got.iter().filter_map(visit).collect();
        if kept.is_empty() && !got.is_empty() {
            return Err(SyncError::Failed(
                "Microsoft Clarity changed how it sends visits · an app update is needed".into(),
            ));
        }
        self.rows += put_raw(&self.w.db, self.co, "clarity", "visit", &kept).await?;
        Ok(())
    }
    /// A finished day's numbers. False: Clarity didn't know, or its answer can't be right.
    async fn numbers(&mut self, d: NaiveDate) -> SR<bool> {
        let on = format!("on {}", d.format("%Y/%m/%d"));
        self.left -= 1;
        let all = self
            .c
            .numbers(&format!("Total sessions {on}"))
            .await
            .map_err(mapped)?;
        let Some(all) = all.as_deref().and_then(total) else {
            return Ok(false);
        };
        if all == 0. {
            let seen: bool = sqlx::query_scalar(
                "select exists (select 1 from wh.raw where company_id = $1::uuid and source = 'clarity' and object = 'visit'
                   and data->>'at' >= $2 and data->>'at' < $3)",
            )
            .bind(self.co)
            .bind(iso(d))
            .bind(iso(d + Duration::days(1)))
            .fetch_one(&self.w.db)
            .await?;
            if seen {
                return Ok(false);
            }
        }
        let day = iso(d);
        let mut out = vec![Metric::new(&day, "sessions", &Map::new(), all)];
        let mut complete = true;
        if all > 0. {
            for (ask, word, metric) in [
                ("Session count per page", "session", "sessions"),
                ("Dead click count per page", "dead", "dead_clicks"),
                ("Rage click count per page", "rage", "rage_clicks"),
            ] {
                self.left -= 1;
                let got = self
                    .c
                    .numbers(&format!("{ask} {on}"))
                    .await
                    .map_err(mapped)?;
                match got.as_deref().and_then(|r| per_page(r, word)) {
                    Some(rows) => out.extend(
                        rows.iter()
                            .map(|(p, n)| Metric::new(&day, metric, &dims(&[("page", p)]), *n)),
                    ),
                    None => complete = false,
                }
            }
        }
        self.rows += put_metrics(&self.w.db, self.co, "clarity", &out).await?;
        Ok(complete)
    }
}

impl Connector for ClaritySource {
    fn meta(&self) -> Meta {
        super::meta("clarity")
    }
    fn run<'a>(&'a self, w: &'a Wh, ctx: RunCtx) -> BoxFuture<'a, SR<RunResult>> {
        Box::pin(async move {
            let co = ctx.company.as_str();
            let mut cur = ctx.cursor.clone();
            let project = clarity::chosen(&w.db, co)
                .await
                .ok_or(SyncError::NotConnected)?;
            if cur_str(&cur, "project").is_some_and(|was| was != project.id) {
                start_over(&w.db, co, "clarity").await?;
                // Clarity counts per project: another one has its own questions.
                cur.clear();
            }
            let today = ctx.now.date_naive();
            let spent = if cur_str(&cur, "spent_on") == Some(iso(today).as_str()) {
                cur.get("spent").and_then(Value::as_i64).unwrap_or(0)
            } else {
                0
            };
            if spent >= A_DAY {
                let tomorrow = midnight(today + Duration::days(1)) - ctx.now;
                return Err(SyncError::RateLimited(tomorrow.num_milliseconds() + 60_000));
            }
            let mut r = Run {
                w,
                co,
                c: Clarity {
                    db: w.db.clone(),
                    company: co.into(),
                },
                left: A_DAY - spent,
                rows: 0,
            };
            let yesterday = today - Duration::days(1);
            r.visits(midnight(today), ctx.now).await?;
            // The days since the last run, three at a time.
            let mut to = cur_str(&cur, "visits_to")
                .and_then(day)
                .unwrap_or(yesterday - Duration::days(1))
                .max(yesterday - Duration::days(HISTORY));
            while to < yesterday && r.left > 0 {
                let end = (to + Duration::days(SPAN)).min(yesterday);
                r.visits(
                    midnight(to + Duration::days(1)),
                    midnight(end + Duration::days(1)),
                )
                .await?;
                to = end;
            }
            // Finished days' numbers, a few days back at most.
            let mut numbers_to = cur_str(&cur, "numbers_to")
                .and_then(day)
                .unwrap_or(yesterday - Duration::days(1))
                .max(yesterday - Duration::days(SPAN));
            while numbers_to < yesterday && r.left >= 4 {
                if !r.numbers(numbers_to + Duration::days(1)).await? {
                    break;
                }
                numbers_to += Duration::days(1);
            }
            // A little more history each time.
            let mut back = cur_str(&cur, "visits_from")
                .and_then(day)
                .unwrap_or(yesterday);
            let oldest = today - Duration::days(HISTORY);
            while back > oldest && r.left > 2 {
                let from = (back - Duration::days(SPAN)).max(oldest);
                r.visits(midnight(from), midnight(back)).await?;
                back = from;
            }
            Ok(RunResult {
                rows: r.rows,
                cursor: json!({ "project": project.id, "visits_to": iso(to), "visits_from": iso(back), "numbers_to": iso(numbers_to),
                    "spent_on": iso(today), "spent": A_DAY - r.left }),
                more: false,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_visit_keeps_where_it_got_stuck_and_nothing_personal() {
        let v = json!({ "timestamp": "2026-12-29 10:20:00", "link": "https://clarity.microsoft.com/player/p2/u1/s1", "totalDuration": "12 seconds and 4 minutes",
            "pagesCount": 1, "sessionClickCount": 3, "timeline": [{ "url": "https://toolco.example/pricing?email=ann@x.example#top", "duration": 41000,
              "timelineEvents": [{ "eventtype": "Dead click", "text": "Compare plans" }, { "eventtype": "Entered Text", "text": "ann@x.example" }] }] });
        let (id, d) = visit(&v).expect("a visit");
        assert_eq!(id, "p2/u1/s1");
        assert_eq!(
            (d["minutes"].as_f64(), &d["pages"]),
            (Some(4.2), &json!(1.0))
        );
        assert_eq!(d["path"][0]["page"], "https://toolco.example/pricing");
        assert_eq!(
            d["path"][0]["stuck"],
            json!(["dead click on “Compare plans”"])
        );
        assert!(!d.to_string().contains("ann@"), "{d}");
        assert!(visit(&json!({ "timestamp": "2026-12-29 10:20:00" })).is_none());
    }
    #[test]
    fn numbers_are_found_whatever_the_columns_are_called() {
        let rows = [
            json!({ "PageUrl": "https://t.example/a?x=1", "TotalDeadClicks": "1,204", "Rank": 1 }),
            json!({ "PageUrl": "https://t.example/a", "TotalDeadClicks": "2", "Rank": 2 }),
        ];
        assert_eq!(
            per_page(&rows, "dead"),
            Some(vec![("https://t.example/a".into(), 1206.)])
        );
        assert_eq!(per_page(&[json!({ "Note": "none" })], "dead"), None);
        assert_eq!(per_page(&[], "dead"), Some(vec![]));
        assert_eq!(
            total(&[json!({ "UniqueUsers": "3", "TotalSessions": "5" })]),
            Some(5.)
        );
        assert_eq!(total(&[]), None);
    }
}
