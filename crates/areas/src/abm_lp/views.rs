//! Views and form fills per version, never written per request (Node `pipeline/abm-lp/views.ts`): events are buffered
//! in memory (`lp.mem.views`) and written in one multi-row insert every `LP_VIEWS_FLUSH_MS` (default 30 s) or every
//! 200 events, whichever comes first. Bots are dropped. A crash loses at most one batch of view counts.

use super::Lp;
use super::base::js_str;
use serde_json::{Value, json};
use std::sync::LazyLock;

pub const BATCH: usize = 200;
static BOT: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"(?i)bot|crawl|spider|slurp|bingpreview|facebookexternalhit|embedly|quora link|whatsapp|slackbot|telegrambot|discordbot|headless|lighthouse|pagespeed|curl/|wget|python-|go-http|axios|node-fetch|okhttp|java/|monitor|uptime|preview").expect("re")
});
/// Node `isBot`: no user agent, or one that names a robot.
pub fn is_bot(ua: Option<&str>) -> bool {
    ua.is_none_or(|u| u.is_empty() || BOT.is_match(u))
}
fn flush_ms() -> u64 {
    std::env::var("LP_VIEWS_FLUSH_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(30_000)
}
const TIMER: &str = "viewsTimer";

/// Count one view, fill or depth event (Node `ViewEvent` JSON: companyId, pageId, versionId, holdout, wouldBe?,
/// accountId?, visitor?, kind, at?, reach?, seen?, booked?). Cheap: a push. False when `ua` is given and is a bot.
pub fn record_view(lp: &Lp, mut e: Value, ua: Option<&str>) -> bool {
    if ua.is_some() && is_bot(ua) {
        return false;
    }
    if e["at"].is_null() {
        e["at"] = json!(super::iso_now());
    }
    let n = {
        let mut b = lp.mem.views.lock().expect("views");
        b.push(e);
        b.len()
    };
    let Ok(rt) = tokio::runtime::Handle::try_current() else {
        return true;
    };
    if n >= BATCH {
        let lp = lp.clone();
        rt.spawn(async move {
            flush_views(&lp).await;
        });
    } else {
        let start = {
            let mut o = lp.mem.other.lock().expect("other");
            if o.contains_key(TIMER) {
                false
            } else {
                o.insert(TIMER.into(), json!(true));
                true
            }
        };
        if start {
            let lp = lp.clone();
            rt.spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(flush_ms())).await;
                lp.mem.other.lock().expect("other").remove(TIMER);
                flush_views(&lp).await;
            });
        }
    }
    true
}
/// Events waiting to be written.
pub fn pending(lp: &Lp) -> usize {
    lp.mem.views.lock().expect("views").len()
}

/// Write everything buffered, 200 rows per insert. Returns how many rows were written.
pub async fn flush_views(lp: &Lp) -> usize {
    let mut n = 0;
    loop {
        let batch: Vec<Value> = {
            let mut b = lp.mem.views.lock().expect("views");
            let k = b.len().min(BATCH);
            b.drain(..k).collect()
        };
        if batch.is_empty() {
            break;
        }
        let rows: Vec<String> = (0..batch.len())
            .map(|i| {
                format!(
                    "({})",
                    (1..=12)
                        .map(|k| format!("${}", i * 12 + k))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            })
            .collect();
        let sql = format!(
            "insert into abm_lp_views (company_id, page_id, version_id, would_be, holdout, account_id, visitor, kind, at, reach, seen, booked) values {}",
            rows.join(", ")
        );
        let mut q = sqlx::query(&sql);
        let opt = |v: &Value| if v.is_null() { None } else { Some(js_str(v)) };
        for e in &batch {
            let at = e["at"]
                .as_str()
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .map(|d| d.with_timezone(&chrono::Utc))
                .unwrap_or_else(chrono::Utc::now);
            let seen: Option<Vec<String>> = e["seen"]
                .as_array()
                .filter(|a| !a.is_empty())
                .map(|a| a.iter().map(js_str).collect());
            q = q
                .bind(js_str(&e["companyId"]))
                .bind(js_str(&e["pageId"]))
                .bind(js_str(&e["versionId"]))
                .bind(opt(&e["wouldBe"]))
                .bind(e["holdout"] == json!(true))
                .bind(opt(&e["accountId"]))
                .bind(opt(&e["visitor"]))
                .bind(js_str(&e["kind"]))
                .bind(at)
                .bind(opt(&e["reach"]))
                .bind(seen)
                .bind(e["booked"].as_bool());
        }
        match q.execute(&lp.db).await {
            Ok(_) => n += batch.len(),
            Err(err) => {
                eprintln!("lp views {err}");
                let mut b = lp.mem.views.lock().expect("views");
                if b.len() < 5 * BATCH {
                    let rest: Vec<Value> = b.drain(..).collect();
                    b.extend(batch);
                    b.extend(rest);
                }
                break;
            }
        }
    }
    n
}
