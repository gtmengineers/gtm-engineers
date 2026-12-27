//! Newsletter's views (the app's `lib/views/newsletter.ts`): the next issue, sent issues, subscribers and results.
use super::kit::*;
use serde_json::{Value, json};

pub const VIEWS: &[&str] = &[
    "newsletter.home",
    "newsletter.profile",
    "newsletter.issue",
    "newsletter.issues",
    "newsletter.subscribers",
    "newsletter.results",
];
pub const LISTS: &[&str] = &["newsletter.libraryIssues"];

/// A sent issue's click rate as a number ("4.1%" → 4.1).
fn rate(s: &Value) -> Result<f64, Crash> {
    Ok(crate::toolkit::js::to_number(&Value::String(
        text(g(s, "rate"), "replace")?.replacen('%', "", 1),
    )))
}
/// The latest month's subscribers (`MONTHS.at(-k)?.[1] ?? 0`).
fn month(f: &Fx, k: usize) -> f64 {
    let m = g_at(from_end(f.a("MONTHS"), k), 1);
    if m.is_null() { 0.0 } else { n(m) }
}
fn g_at(v: &Value, i: usize) -> &Value {
    v.as_array().map_or(&NULL, |a| at(a, i))
}
fn months(f: &Fx) -> Value {
    Value::Array(
        f.a("MONTHS")
            .iter()
            .map(|m| json!([g_at(m, 0), g_at(m, 1)]))
            .collect(),
    )
}
/// The next issue: its number, lead item and day.
fn next(f: &Fx) -> Result<Value, Crash> {
    let lead = find(f.a("PLAN_ITEMS"), |i| truthy(g(i, "lead")));
    let t = or(g(lead, "t"), &Value::String(String::new())).clone();
    let d = first_part(g(f.v("NL"), "next"), ",")?;
    Ok(json!({ "n": 8, "t": t, "d": d }))
}

pub fn build(f: &Fx, tk: &Tk, kind: Kind, id: &str, _arg: &Value) -> Option<Out> {
    let nl = f.v("NL");
    let sent = f.a("SENT");
    let out = match (kind, id) {
        (Kind::Views, "newsletter.home") => Ok(media_home(tk, f.a("WORK"))),
        (Kind::Views, "newsletter.profile") => Ok(media_profile(tk, f, "newsletter")),
        (Kind::Views, "newsletter.issue") => (|| {
            let items = f.a("PLAN_ITEMS");
            let lead = find(items, |i| truthy(g(i, "lead")));
            Ok(tk.page(
                json!({
                    "nl": with(nl, vec![]), "next": next(f)?,
                    "subjects": f.a("SUBJECTS").iter().map(|s| with(s, vec![])).collect::<Vec<_>>(),
                    "previewText": f.v("PREVIEW_TEXT"),
                    "itemsIn": count(items, |i| truthy(g(i, "on"))), "itemsTotal": items.len(),
                    "lead": if lead.is_null() { Value::Null } else { g(lead, "t").clone() },
                }),
                items.to_vec(),
            ))
        })(),
        (Kind::Views, "newsletter.issues") => (|| {
            let mut total = 0.0;
            for s in sent {
                total += rate(s)?;
            }
            Ok(tk.page(
                json!({
                    "sent": sent.len(), "total": sent.len() + 1,
                    "avgRate": to_fixed(total / (sent.len().max(1) as f64), 1),
                    "next": next(f)?,
                }),
                sent.to_vec(),
            ))
        })(),
        (Kind::Views, "newsletter.subscribers") => {
            let rows: Vec<Value> = f
                .a("SEGMENTS")
                .iter()
                .map(|s| json!({ "seg": g_at(s, 0), "n": g_at(s, 1), "rule": g_at(s, 2) }))
                .collect();
            Ok(tk.page(
                json!({
                    "total": jn(sum(&rows, |r| n(&r["n"]))), "added": jn(month(f, 1) - month(f, 2)),
                    "segments": rows.len(), "tool": g(nl, "tool"), "months": months(f),
                }),
                rows,
            ))
        }
        (Kind::Views, "newsletter.results") => (|| {
            // A new company has sent nothing yet: an empty issue's numbers, zeros.
            let blank = json!({ "n": 0, "t": "", "d": "", "to": 0, "clicks": 0, "rate": "0%" });
            let last = if sent.is_empty() { &blank } else { &sent[0] };
            let prev = sent.get(1).unwrap_or(&blank);
            let (now, before) = (month(f, 1), month(f, 2));
            Ok(tk.page(
                json!({
                    "subscribers": jn(now),
                    "subscribersChange": jn(if before != 0.0 && !before.is_nan() { crate::toolkit::js::round(((now - before) / before) * 1000.0) / 10.0 } else { 0.0 }),
                    "months": months(f),
                    "last": last, "prev": prev,
                    "clicksChange": jn(n(g(last, "clicks")) - n(g(prev, "clicks"))),
                    "rateChange": jn(crate::toolkit::js::round((rate(last)? - rate(prev)?) * 10.0) / 10.0),
                    "links": f.a("LINKS").iter().map(|l| with(l, vec![])).collect::<Vec<_>>(),
                    "tool": g(nl, "tool"),
                }),
                sent.to_vec(),
            ))
        })(),
        (Kind::Lists, "newsletter.libraryIssues") => {
            let name = if truthy(g(nl, "name")) {
                t(g(nl, "name"))
            } else {
                "Newsletter".into()
            };
            let mut list: Vec<Value> = vec![];
            if !sent.is_empty() {
                list.push(json!({ "n": 8, "t": "Your clause library is lying to you", "d": "Plan waits for you", "to": "—", "clicks": "—", "rate": "—" }));
            }
            list.extend(sent.iter().map(|s| {
                json!({ "n": g(s, "n"), "t": g(s, "t"), "d": g(s, "d"), "to": g(s, "to"), "clicks": g(s, "clicks"), "rate": g(s, "rate") })
            }));
            Ok(table_page(
                tk,
                &format!("{name} issues"),
                ["issue", "issues"],
                vec![
                    col("n", "#", "number", 60, true),
                    col("t", "Subject", "text", 320, false),
                    col("d", "Sent", "text", 100, false),
                    col("to", "Sent to", "number", 100, true),
                    col("clicks", "Clicks", "number", 90, true),
                    col("rate", "Click rate", "number", 100, true),
                ],
                &list,
            ))
        }
        _ => return None,
    };
    Some(out)
}
