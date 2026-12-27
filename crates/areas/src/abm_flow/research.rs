//! Research checks per target account (Node `abm-flow/research.ts`), on the plan's schedule or at once on "Run a check
//! now". Each run marks what changed and turns new facts into findings: a job post matching "Signs they need you" is a
//! hiring signal, anything else a research row. The angle is rewritten by the AI only when facts change. Research runs
//! outside the document save, so a clash with a person's save never pays for research twice.
use super::js::{arr, ensure_arr, iso, s, st, time, truthy};
use super::outside::Outside;
use super::store::{load, mutate};
use crate::abm_linkedin::R;
use chrono::{Datelike, Duration, Local, TimeZone, Timelike};
use regex::Regex;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::LazyLock;

const MAX_PER_RUN: usize = 5;
const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

/// The account's check schedule (Node `scheduleFor`).
pub fn schedule_for<'a>(doc: &'a Value, a: &'a Value) -> &'a Value {
    if !a["schedule"].is_null() {
        return &a["schedule"];
    }
    let c = &doc["plan"]["checks"];
    match st(&a["stage"]) {
        "sales" | "opportunity" | "won" => &c["hot"],
        "interested" => &c["interested"],
        _ => &c["cold"],
    }
}

/// The most recent scheduled time at or before `now` for this account (the worker's clock).
pub fn last_slot(doc: &Value, a: &Value, now: f64) -> f64 {
    let sch = schedule_for(doc, a);
    let tm = s(&sch["time"]);
    let mut hm = tm.split(':').map(|x| x.parse::<u32>().ok());
    let (hh, mm) = (
        hm.next().flatten().unwrap_or(7),
        hm.next().flatten().unwrap_or(0),
    );
    let Some(n) = Local.timestamp_millis_opt(now as i64).single() else {
        return now - 7.0 * 864e5;
    };
    let days: Vec<String> = if sch["days"].is_array() {
        arr(&sch["days"]).iter().map(s).collect()
    } else {
        vec!["Tue".into(), "Thu".into()]
    };
    for d in 0..8 {
        let day = n - Duration::days(d);
        let Some(t) = day
            .with_hour(hh.min(23))
            .and_then(|x| x.with_minute(mm.min(59)))
            .and_then(|x| x.with_second(0))
            .and_then(|x| x.with_nanosecond(0))
        else {
            continue;
        };
        if t > n {
            continue;
        }
        let name = DAYS[t.weekday().num_days_from_sunday() as usize];
        let kind = st(&sch["kind"]);
        if kind == "daily"
            || (kind == "weekly" && name == "Mon")
            || (kind == "days" && days.iter().any(|x| x == name))
        {
            return t.timestamp_millis() as f64;
        }
    }
    now - 7.0 * 864e5
}
pub fn is_due(doc: &Value, a: &Value, now: f64) -> bool {
    if truthy(&a["checkAsked"]) {
        return true;
    }
    let last = if truthy(&a["report"]["at"]) {
        &a["report"]["at"]
    } else {
        &a["checks"][0]["at"]
    };
    !truthy(last) || time(last) < last_slot(doc, a, now)
}

fn angle_prompt(company: &str, offer: Option<&str>) -> String {
    format!(
        "Write the angle for {company}: where our offer meets their situation, from the research report. Two short sentences: what to lead with, and why it fits.{}",
        offer
            .map(|o| format!(" Our offer: {o}"))
            .unwrap_or_default()
    )
}
static NON_ALPHA: LazyLock<Regex> = LazyLock::new(|| Regex::new("[^a-z]+").expect("re"));
static NORM: LazyLock<Regex> = LazyLock::new(|| Regex::new("[^a-z0-9]+").expect("re"));
static HIRING: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)hiring").expect("re"));
fn words(t: &str) -> Vec<String> {
    NON_ALPHA
        .split(&t.to_lowercase())
        .filter(|w| w.len() > 3)
        .map(str::to_owned)
        .collect()
}
/// A job post counts as a hiring signal when it shares a word with one of the plan's "Signs they need you".
fn matches_signs(signs: &Value, text: &str) -> bool {
    let low = text.to_lowercase();
    arr(signs).iter().map(s).any(|sg| {
        HIRING.is_match(&sg)
            && words(&HIRING.replace(&sg, ""))
                .iter()
                .any(|w| low.contains(w.strip_suffix('s').unwrap_or(w)))
    })
}
fn norm(t: &str) -> String {
    NORM.replace_all(&t.to_lowercase(), " ").trim().to_owned()
}
/// What a new report adds to the last one (Node `reportChanges`): new signals by their text, and sections that changed.
pub fn report_changes(prev: &Value, next: &Value) -> Vec<String> {
    if !prev.is_object() {
        return vec![];
    }
    let had: Vec<String> = arr(&prev["signals"])
        .iter()
        .map(|x| norm(&s(&x["text"])))
        .collect();
    let mut out: Vec<String> = arr(&next["signals"])
        .iter()
        .filter(|x| !had.contains(&norm(&s(&x["text"]))))
        .map(|x| s(&x["text"]))
        .collect();
    for (k, l) in [
        ("business", "The business"),
        ("motion", "The motion"),
        ("gaps", "The gaps"),
    ] {
        if norm(&s(&prev[k]["text"])) != norm(&s(&next[k]["text"])) {
            out.push(format!("{l} changed"));
        }
    }
    out
}
/// Where a link points, in a word (the app's `lib/report.ts sourceLabel`): "job post", "LinkedIn", or the site.
pub fn source_label(url: Option<&str>) -> String {
    static JOBS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("greenhouse|lever|workable|ashby|careers|jobs").expect("re"));
    let Some(url) = url.filter(|u| !u.is_empty()) else {
        return String::new();
    };
    let full = if url.starts_with("http") {
        url.to_owned()
    } else {
        format!("https://{url}")
    };
    let Ok(u) = reqwest::Url::parse(&full) else {
        return "source".into();
    };
    let host = u
        .host_str()
        .unwrap_or("")
        .trim_start_matches("www.")
        .to_owned();
    if host.ends_with("linkedin.com") {
        return if u.path().contains("/jobs") {
            "job post"
        } else {
            "LinkedIn"
        }
        .into();
    }
    if JOBS.is_match(&format!("{host}{}", u.path())) {
        return "job post".into();
    }
    let parts: Vec<&str> = host.split('.').collect();
    parts[parts.len().saturating_sub(2)..].join(".")
}

/// A signal's link as a full address (the app's `fullUrl`): None when it isn't one.
fn full_url(u: &str) -> Option<String> {
    static BARE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^[\w.-]+\.[a-z]{2,}(/|$)").expect("re"));
    if u.is_empty() {
        None
    } else if u.starts_with("http://") || u.starts_with("https://") {
        Some(u.to_owned())
    } else if BARE.is_match(u) {
        Some(format!("https://{u}"))
    } else {
        None
    }
}

/// When a signal happened (the app's `signalDate`): the report's date, else a date written in its text
/// ("September 1, 2025", "2026-02-03", "1 Sep 2025"), as ms. A bare ISO date is UTC midnight; a written one the
/// server's local midnight, as JavaScript's Date reads them.
pub fn signal_date(sg: &Value) -> Option<f64> {
    static ISO: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\b\d{4}-\d{2}-\d{2}\b").expect("re"));
    static MDY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"\b(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]*\.? (\d{1,2}),? (\d{4})\b",
        )
        .expect("re")
    });
    static DMY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\b(\d{1,2}) (Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]* (\d{4})\b")
            .expect("re")
    });
    const MON: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let local = |y: &str, m: &str, d: &str| -> Option<f64> {
        let m = MON.iter().position(|x| *x == m)? as u32 + 1;
        let date = chrono::NaiveDate::from_ymd_opt(y.parse().ok()?, m, d.parse().ok()?)?;
        Local
            .from_local_datetime(&date.and_hms_opt(0, 0, 0)?)
            .earliest()
            .map(|t| t.timestamp_millis() as f64)
    };
    if let Some(d) = sg["date"].as_str().filter(|d| !d.is_empty()) {
        let t = super::js::parse_date(d);
        return t.is_finite().then_some(t);
    }
    let text = s(&sg["text"]);
    if let Some(m) = ISO.find(&text) {
        let t = super::js::parse_date(m.as_str());
        return t.is_finite().then_some(t);
    }
    if let Some(c) = MDY.captures(&text) {
        return local(&c[3], &c[1], &c[2]);
    }
    if let Some(c) = DMY.captures(&text) {
        return local(&c[3], &c[2], &c[1]);
    }
    None
}
/// Only what happened in the last 90 days is new; an undated fact never is.
pub fn is_recent(sg: &Value, now: f64) -> bool {
    signal_date(sg).is_some_and(|t| t <= now + 864e5 && now - t <= 90.0 * 864e5)
}

struct Got {
    id: String,
    report: Option<Value>,
    angle: Value,
    changes: Vec<String>,
}

/// What a saved check added (for the log line).
#[derive(Default)]
struct Tally {
    ok: usize,
    failed: usize,
    found: usize,
}

/// One account's check into the document: its report, checks, findings and signals (or its failure).
fn apply(d: &mut Value, g: &Got, now: f64, tally: &mut Tally) {
    let at = iso(now);
    let t = now as i64;
    let signs = d["setup"]["signs"].clone();
    let Some(a) = d["accounts"]
        .as_array_mut()
        .and_then(|x| x.iter_mut().find(|a| st(&a["id"]) == g.id))
    else {
        return;
    };
    if let Some(m) = a.as_object_mut() {
        m.remove("checkAsked");
    }
    let Some(report) = &g.report else {
        tally.failed += 1;
        return;
    };
    let first = !a["report"].is_object();
    let mut reports = vec![json!({ "at": at, "summary": report["summary"], "changes": g.changes })];
    reports.extend(arr(&a["reports"]).iter().cloned());
    reports.truncate(12);
    a["reports"] = json!(reports);
    let mut r = report.clone();
    r["at"] = json!(at);
    if !g.angle.is_null() {
        r["angle"] = g.angle.clone();
    }
    r["changes"] = json!(g.changes);
    a["report"] = r;
    let n_found = if first {
        arr(&report["signals"]).len()
    } else {
        g.changes.len()
    };
    let checks = ensure_arr(a, "checks");
    checks.insert(
        0,
        json!({ "id": format!("rc-{t}-{}", g.id), "at": at, "found": n_found }),
    );
    checks.truncate(30);
    // New facts: on the first report every signal is new; later only what changed.
    // Only what happened in the last 90 days is new; an undated fact never is.
    let new_signals: Vec<&Value> = arr(&report["signals"])
        .iter()
        .filter(|x| (first || g.changes.contains(&s(&x["text"]))) && is_recent(x, now))
        .collect();
    let name = s(&a["name"]);
    for (j, sg) in new_signals.iter().enumerate() {
        let text = s(&sg["text"]);
        let url = full_url(st(&sg["source"]));
        // A hiring signal is a job post: its link is a job page, whatever the model said.
        let job = source_label(url.as_deref()) == "job post";
        let mut finding = json!({ "id": format!("rf-{t}-{}-{j}", g.id), "at": at, "source": if job { "jobs" } else { "news" }, "title": text,
            "detail": source_label(url.as_deref()), "why": "" });
        if let Some(u) = &url {
            finding["url"] = json!(u);
        }
        ensure_arr(a, "findings").insert(0, finding);
        let hiring = job && matches_signs(&signs, &text);
        let mut sig = json!({ "id": format!("rs-{t}-{}-{j}", g.id), "at": at, "kind": if hiring { "hiring" } else { "found" },
            "what": text, "source": if job { "jobs" } else { "news" }, "who": format!("{name} · company"), "role": "none" });
        if let Some(u) = &url {
            sig["url"] = json!(u);
        }
        if let Some(e) = signal_date(sg) {
            sig["eventAt"] = json!(iso(e));
        }
        ensure_arr(a, "signals").push(sig);
        tally.found += 1;
    }
    for c in g.changes.iter().filter(|x| x.ends_with(" changed")) {
        ensure_arr(a, "findings").insert(
            0,
            json!({ "id": format!("rf-{t}-{}-{c}", g.id), "at": at, "source": "web", "title": c, "detail": "Research report", "why": "" }),
        );
    }
    tally.ok += 1;
}

/// The angle for a report: written by the AI, `{waiting}` when the AI isn't connected, else `keep`.
async fn write_angle(
    out: &dyn Outside,
    company: &str,
    name: &str,
    offer: Option<&str>,
    report: &Value,
    keep: Value,
    now: f64,
) -> Value {
    let waiting = json!({ "waiting": true, "at": iso(now) });
    if !out.writer_ready(company).await {
        return waiting;
    }
    let mut report = report.clone();
    if let Some(m) = report.as_object_mut() {
        for k in ["angle", "at", "changes"] {
            m.remove(k);
        }
    }
    let ctx = json!({ "company": name, "report": report, "offer": offer.unwrap_or_default() });
    match out.write(company, &angle_prompt(name, offer), ctx).await {
        Ok(t) => {
            let t = t.trim().to_owned();
            if !t.is_empty() && !gtm_ai::writer::unfilled(&t) {
                json!({ "text": t, "at": iso(now) })
            } else {
                keep
            }
        }
        Err(None) => waiting,
        Err(Some(e)) => {
            eprintln!("abm research angle {company} {e}");
            keep
        }
    }
}

/// The written angle onto the saved report it was written for (left alone if a newer report replaced it).
async fn set_angle(db: &PgPool, company: &str, id: &str, report_at: &Value, angle: Value) -> R<()> {
    mutate(db, company, |d| {
        if let Some(a) = d["accounts"]
            .as_array_mut()
            .and_then(|x| x.iter_mut().find(|a| st(&a["id"]) == id))
            && a["report"]["at"] == *report_at
        {
            if angle.is_null() {
                if let Some(m) = a["report"].as_object_mut() {
                    m.remove("angle");
                }
            } else {
                a["report"]["angle"] = angle.clone();
            }
        }
    })
    .await?;
    Ok(())
}

/// An angle a restart interrupted: the report is saved with `angle: {pending, keep}`; written now from that saved
/// report, never by buying the report again.
async fn resume_angles(
    db: &PgPool,
    out: &dyn Outside,
    company: &str,
    doc: &Value,
    now: f64,
) -> R<()> {
    let pending: Vec<&Value> = arr(&doc["accounts"])
        .iter()
        .filter(|a| a["report"]["angle"]["pending"] == json!(true))
        .take(MAX_PER_RUN)
        .collect();
    for a in pending {
        let offer = out.account_offer(company, doc, a).await;
        let keep = a["report"]["angle"]["keep"].clone();
        let angle = write_angle(
            out,
            company,
            &s(&a["name"]),
            offer.as_deref(),
            &a["report"],
            keep,
            now,
        )
        .await;
        set_angle(db, company, st(&a["id"]), &a["report"]["at"], angle).await?;
    }
    Ok(())
}

/// Run the checks that are due for one company. Returns how many accounts were checked.
///
/// Each account's paid report is charged and saved to the document before anything else runs (its angle, the next
/// account), so a restart never buys a finished report again. An angle still to write is saved as
/// `{pending}` and written afterwards, or after a restart from the saved report.
pub async fn run_research(db: &PgPool, out: &dyn Outside, company: &str, now: f64) -> R<usize> {
    let (doc, version) = load(db, company).await?;
    if version == 0 || !truthy(&doc["setup"]["done"]) {
        return Ok(0);
    }
    resume_angles(db, out, company, &doc, now).await?;
    let mut due: Vec<&Value> = arr(&doc["accounts"])
        .iter()
        .filter(|a| is_due(&doc, a, now))
        .collect();
    due.sort_by_key(|a| !truthy(&a["checkAsked"]));
    due.truncate(MAX_PER_RUN);
    if due.is_empty() {
        return Ok(0);
    }
    let mut tally = Tally::default();
    let mut err = String::new();
    let mut checked = 0;
    for a in due {
        let (name, domain) = (s(&a["name"]), s(&a["domain"]));
        // The offer for this account: its ICPs' first offer, else the company's first offering.
        let offer = out.account_offer(company, &doc, a).await;
        let g = match out.report(company, &name, &domain, now).await {
            Err(e) => {
                if err.is_empty() {
                    err = e.chars().take(120).collect();
                }
                Got {
                    id: s(&a["id"]),
                    report: None,
                    angle: Value::Null,
                    changes: vec![],
                }
            }
            Ok((report, usd)) => {
                out.charge(company, usd, "research").await;
                let changes = report_changes(&a["report"], &report);
                // The angle: kept when nothing changed, rewritten by the AI when the facts did.
                let prev = a["report"]["angle"].clone();
                let rewrite =
                    !truthy(&prev["text"]) || !changes.is_empty() || !a["report"].is_object();
                Got {
                    id: s(&a["id"]),
                    report: Some(report),
                    angle: if rewrite {
                        json!({ "pending": true, "keep": prev, "at": iso(now) })
                    } else {
                        prev
                    },
                    changes,
                }
            }
        };
        // Saved now: the report is paid for.
        let mut t = Tally::default();
        mutate(db, company, |d| {
            t = Tally::default();
            apply(d, &g, now, &mut t);
        })
        .await?;
        tally.ok += t.ok;
        tally.failed += t.failed;
        tally.found += t.found;
        let Some(report) = &g.report else { continue };
        checked += 1;
        if g.angle["pending"] == json!(true) {
            let keep = g.angle["keep"].clone();
            let angle = write_angle(out, company, &name, offer.as_deref(), report, keep, now).await;
            set_angle(db, company, &g.id, &json!(iso(now)), angle).await?;
        }
    }
    let Tally { ok, failed, found } = tally;
    if ok > 0 || failed > 0 {
        let at = iso(now);
        mutate(db, company, |d| {
            if !d["sync"].is_object() {
                d["sync"] = json!({ "log": [] });
            }
            let text = format!(
                "Research: {ok} {} checked{}{}",
                if ok == 1 { "account" } else { "accounts" },
                if found > 0 {
                    format!(
                        ", {found} new {}",
                        if found == 1 { "fact" } else { "facts" }
                    )
                } else {
                    String::new()
                },
                if failed > 0 {
                    format!(", {failed} couldn't be checked ({err})")
                } else {
                    String::new()
                }
            );
            let l = ensure_arr(&mut d["sync"], "log");
            l.insert(
                0,
                json!({ "at": at, "tool": "research", "ok": failed == 0, "text": text }),
            );
            l.truncate(30);
        })
        .await?;
    }
    Ok(checked)
}

#[cfg(test)]
mod signal_tests {
    use super::*;
    #[test]
    fn job_posts_and_recent_facts() {
        assert_eq!(
            source_label(Some("https://www.linkedin.com/jobs/view/12")),
            "job post"
        );
        assert_eq!(source_label(Some("linkedin.com/company/acme")), "LinkedIn");
        assert_eq!(
            source_label(Some("https://boards.greenhouse.io/acme/1")),
            "job post"
        );
        assert_eq!(source_label(Some("https://news.acme.co.uk/x")), "co.uk");
        assert_eq!(source_label(None), "");
        assert_eq!(
            full_url("acme.com/news").as_deref(),
            Some("https://acme.com/news")
        );
        assert_eq!(full_url("not a link"), None);
        let now = parse_date_ms("2026-12-20");
        assert!(is_recent(
            &json!({ "text": "Raised", "date": "2026-11-01" }),
            now
        ));
        assert!(!is_recent(
            &json!({ "text": "Raised", "date": "2026-01-01" }),
            now
        ));
        assert!(
            !is_recent(&json!({ "text": "Raised a Series A" }), now),
            "undated is never new"
        );
        assert!(is_recent(
            &json!({ "text": "Opened an office on 2026-12-01" }),
            now
        ));
        assert!(is_recent(
            &json!({ "text": "Opened an office (December 1, 2026)" }),
            now
        ));
        assert!(is_recent(
            &json!({ "text": "Opened an office 1 Dec 2026" }),
            now
        ));
    }
    fn parse_date_ms(d: &str) -> f64 {
        super::super::js::parse_date(d)
    }
}
