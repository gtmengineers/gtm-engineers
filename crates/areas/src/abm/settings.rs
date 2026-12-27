//! ABM settings, one row per company (Node `pipeline/abm/settings.ts`): owners, tier 1 cap, weights, threshold,
//! guardrails, plays switched on, competitors, the Slack channel and the high-intent paths. Kept as JSON in Node's
//! shape and key order, so the screens read the same thing.
use super::{Result, norm_domain};
use crate::toolkit::js;
use serde_json::{Map, Value, json};
use sqlx::PgPool;

pub const HIGH_INTENT: [&str; 6] = [
    "/pricing",
    "/demo",
    "/contact",
    "/case-studies",
    "/compare",
    "/security",
];
/// The weekly cap a company may set: any whole number in this range.
pub const WEEKLY_CAP: (f64, f64) = (1., 50.);
/// Days before a play may run again for the same account: any whole number in this range.
pub const REENTRY: (f64, f64) = (1., 365.);
/// The most target accounts; the 20–50 aim is a warning on screen, not a block. (LinkedIn's own 200 companies a
/// campaign is `abm_linkedin::campaigns::MAX_COMPANIES`.)
pub const LIST_HARD_MAX: usize = 2000;

pub fn defaults() -> Value {
    json!({
        "owners": [], "tier1Max": 30, "listMin": 20, "listMax": 50, "weeklyCap": 3, "reentryDays": 30, "threshold": 40,
        "weights": { "highIntent": 20, "visit": 4, "multi": 15, "form": 30, "ad": 8, "adSeen": 2, "adClick": 12, "email": 25, "hiring": 10, "funding": 12, "news": 3, "job": 25 },
        "guard": { "customers": true, "openDeals": true, "competitors": true }, "competitors": [],
        "plays": { "pricing": true, "champion": true, "multi": true, "ads": true }, "slackChannel": "", "highIntentPaths": HIGH_INTENT,
    })
}

/// The settings as the screens read them: Node's `{ ...DEFAULTS, ...doc, weights: {…}, guard: {…}, plays: {…} }`.
pub fn merged(doc: &Value) -> Value {
    let mut out = defaults().as_object().cloned().unwrap_or_default();
    let d = doc.as_object().cloned().unwrap_or_default();
    for (k, v) in &d {
        out.insert(k.clone(), v.clone());
    }
    for k in ["weights", "guard", "plays"] {
        let mut m: Map<String, Value> = defaults()[k].as_object().cloned().unwrap_or_default();
        if let Some(o) = d.get(k).and_then(Value::as_object) {
            for (kk, vv) in o {
                m.insert(kk.clone(), vv.clone());
            }
        }
        out.insert(k.into(), Value::Object(m));
    }
    Value::Object(out)
}

pub async fn get(db: &PgPool, company: &str) -> Result<Value> {
    let doc: Option<Value> =
        sqlx::query_scalar("select doc from abm_settings where company_id = $1")
            .bind(company)
            .fetch_optional(db)
            .await?;
    Ok(merged(&doc.unwrap_or(json!({}))))
}

/// A number setting (weights fall back to 0 when missing).
pub fn n(st: &Value, k: &str) -> f64 {
    st[k].as_f64().unwrap_or(0.)
}
pub fn weight(st: &Value, k: &str) -> f64 {
    st["weights"][k].as_f64().unwrap_or(0.)
}
pub fn strings(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().map(js::string).collect()
}

fn is_email(s: &str) -> bool {
    let Some((a, b)) = s.split_once('@') else {
        return false;
    };
    let bad = |c: char| c.is_whitespace() || c == '@' || c == '<' || c == '>';
    if a.is_empty() || a.chars().any(bad) || b.chars().any(bad) {
        return false;
    }
    // [^\s@<>]+\.[a-z]{2,}$ with backtracking: some dot leaves a non-empty head and a letters-only tail of 2+.
    b.char_indices().any(|(i, c)| {
        c == '.'
            && i > 0
            && b[i + 1..].len() >= 2
            && b[i + 1..].chars().all(|x| x.is_ascii_alphabetic())
    })
}
pub fn email_ok(s: &str) -> bool {
    is_email(s)
}

fn int(v: &Value, lo: f64, hi: f64) -> Value {
    let x = (js::to_number(v) + 0.5).floor();
    js::jnum(x.clamp(lo, hi))
}
fn str_of(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js::string(v)
    }
}
fn dedupe(v: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    v.into_iter().filter(|x| seen.insert(x.clone())).collect()
}

/// Save what the screen sent, cleaned. Err(words) for a bad value.
pub async fn save(
    db: &PgPool,
    company: &str,
    patch: &Value,
) -> Result<std::result::Result<Value, String>> {
    let mut next = get(db, company).await?;
    if let Some(list) = patch["owners"].as_array() {
        let list = dedupe(
            list.iter()
                .map(|x| js::trim(&str_of(x)).to_lowercase())
                .filter(|s| !s.is_empty())
                .collect(),
        );
        if let Some(bad) = list.iter().find(|e| !is_email(e)) {
            return Ok(Err(format!("{bad} doesn't look like an email")));
        }
        next["owners"] = json!(list.into_iter().take(30).collect::<Vec<_>>());
    }
    if patch.get("weeklyCap").is_some() {
        let x = js::to_number(&patch["weeklyCap"]);
        if x.fract() != 0. || !(WEEKLY_CAP.0..=WEEKLY_CAP.1).contains(&x) {
            return Ok(Err("Pick a whole number from 1 to 50 a week".into()));
        }
        next["weeklyCap"] = js::jnum(x);
    }
    if patch.get("reentryDays").is_some() {
        let x = js::to_number(&patch["reentryDays"]);
        if x.fract() != 0. || !(REENTRY.0..=REENTRY.1).contains(&x) {
            return Ok(Err("Pick a whole number of days from 1 to 365".into()));
        }
        next["reentryDays"] = js::jnum(x);
    }
    let finite = |k: &str| patch.get(k).is_some() && js::to_number(&patch[k]).is_finite();
    if finite("threshold") {
        next["threshold"] = int(&patch["threshold"], 10., 90.);
    }
    if finite("tier1Max") {
        next["tier1Max"] = int(&patch["tier1Max"], 5., 30.);
    }
    let d = defaults();
    if let Some(w) = patch["weights"].as_object() {
        for k in d["weights"].as_object().into_iter().flatten().map(|x| x.0) {
            if let Some(v) = w.get(k)
                && js::to_number(v).is_finite()
            {
                next["weights"][k] = int(v, 0., 60.);
            }
        }
    }
    for group in ["guard", "plays"] {
        if let Some(g) = patch[group].as_object() {
            for k in d[group].as_object().into_iter().flatten().map(|x| x.0) {
                if let Some(Value::Bool(b)) = g.get(k) {
                    next[group][k] = json!(b);
                }
            }
        }
    }
    if let Some(c) = patch["competitors"].as_array() {
        let list = dedupe(
            c.iter()
                .map(norm_domain)
                .filter(|s| !s.is_empty())
                .collect(),
        );
        next["competitors"] = json!(list.into_iter().take(50).collect::<Vec<_>>());
    }
    if let Some(s) = patch["slackChannel"].as_str() {
        let c: String = js::trim(s)
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '#' | '-'))
            .take(80)
            .collect();
        next["slackChannel"] = json!(c);
    }
    if let Some(p) = patch["highIntentPaths"].as_array() {
        let list = dedupe(
            p.iter()
                .map(|x| {
                    let s = js::trim(&str_of(x)).to_lowercase();
                    format!("/{}", s.trim_start_matches('/'))
                })
                .filter(|p| p.encode_utf16().count() > 1)
                .collect(),
        );
        next["highIntentPaths"] = json!(list.into_iter().take(20).collect::<Vec<_>>());
    }
    sqlx::query(
        "insert into abm_settings (company_id, doc, updated_at) values ($1, $2, now())
         on conflict (company_id) do update set doc = excluded.doc, updated_at = now()",
    )
    .bind(company)
    .bind(&next)
    .execute(db)
    .await?;
    Ok(Ok(next))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn merges_and_checks() {
        let m = merged(&json!({"threshold": 50, "weights": {"visit": 9}, "extra": 1}));
        assert_eq!(m["threshold"], 50);
        assert_eq!(m["weights"]["visit"], 9);
        assert_eq!(m["weights"]["form"], 30);
        assert_eq!(
            m.as_object().expect("obj").keys().next_back().expect("key"),
            "extra"
        );
        assert!(is_email("a@b.co"));
        assert!(is_email("a@b.c.io"));
        assert!(!is_email("a@b.c1"));
        assert!(!is_email("a b@c.io"));
        assert_eq!(int(&json!("12.5"), 0., 60.), json!(13));
        assert_eq!(int(&json!(null), 10., 90.), json!(10));
    }
}
