//! Recognising a visitor's company on a hosted page, a few seconds in (Node `pipeline/abm-lp/recognize.ts`): for
//! LinkedIn ad pages, a visitor without their account's link who stays a few seconds is looked up by their network
//! once a day (hashed); when the company has its own approved version, the answer is that account's link token.

use super::base::{self, js_str};
use super::{Lp, R};
use serde_json::{Value, json};

/// Seconds on the page before the look-up (2–30), 0 = off.
pub fn recognize_after(page: &Value) -> i64 {
    let a = super::pages::js_number(&page["recognize"]["after"]);
    if a > 0.0 {
        super::pages::js_round(a).clamp(2.0, 30.0) as i64
    } else {
        0
    }
}
/// Node `overLimit` (site/store.ts): a counter per key and window in `rate_limits`.
pub async fn over_limit(lp: &Lp, key: &str, window_ms: i64, max: i64) -> bool {
    count_in(lp, key, window_ms).await > max
}
/// Counts one more for the key in its window; how many that makes (0 when it couldn't be counted).
pub async fn count_in(lp: &Lp, key: &str, window_ms: i64) -> i64 {
    let now = chrono::Utc::now().timestamp_millis();
    let start = chrono::DateTime::from_timestamp_millis(now.div_euclid(window_ms) * window_ms)
        .unwrap_or_default();
    let n: i32 = sqlx::query_scalar("insert into rate_limits (key, window_start, count) values ($1, $2, 1)
             on conflict (key, window_start) do update set count = rate_limits.count + 1 returning count")
        .bind(key)
        .bind(start)
        .fetch_one(&lp.db)
        .await
        .unwrap_or(0);
    i64::from(n)
}
fn ok_id(s: &str) -> bool {
    (1..=40).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}
/// `{ a?: token, why }` (Node `recognize`). `trusted_ip` = the visitor's address from the trusted proxy header
/// (lib/client-ip.ts).
pub async fn recognize(lp: &Lp, page_id: &str, trusted_ip: &str) -> R<Value> {
    let why = |w: &str| Ok(json!({ "why": w }));
    if !ok_id(page_id) {
        return why("bad page");
    }
    let Some(s) = super::snapshot::snapshot_by_id(lp, page_id)
        .await
        .ok()
        .flatten()
    else {
        return why("no page");
    };
    if recognize_after(&s["page"]) == 0 {
        return why("off");
    }
    if s["companyPages"].as_object().is_none_or(|o| o.is_empty()) {
        return why("no company versions");
    }
    let ip = base::client_ip(trusted_ip);
    if ip.is_empty() {
        return why("no address");
    }
    let co = js_str(&s["companyId"]);
    let day = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let hash = base::ip_hash(&lp.env.tag_secret, &ip, &co, &day);
    if over_limit(lp, &format!("lp-who:{page_id}:{hash}"), 60_000, 3).await
        || over_limit(lp, &format!("lp-who:{page_id}"), 60_000, 600).await
    {
        return why("rate limited");
    }
    let Some(domain) = super::site::identify_visitor(lp, &ip, &co).await else {
        return why("not sure");
    };
    let acc = s["accounts"]
        .as_object()
        .into_iter()
        .flatten()
        .find(|(_, a)| {
            let d = js_str(&a["domain"]).to_lowercase();
            d.strip_prefix("www.").unwrap_or(&d) == domain
        });
    let Some((acc, _)) = acc else {
        return why("not an account");
    };
    if s["companyPages"][acc.as_str()].is_null() {
        return why("not an account");
    }
    let t = base::tokens_for(&lp.db, &lp.env.tag_secret, &co, std::slice::from_ref(acc)).await?;
    Ok(json!({ "a": t[acc.as_str()], "why": "matched" }))
}
