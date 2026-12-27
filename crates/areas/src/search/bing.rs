//! Bing Webmaster Tools on the company's own pasted key (Node `pipeline/search/bing.ts`): its sites, sitemaps and
//! search numbers for Performance. Bing charges nothing. The key is never logged, returned or put in an error.

use super::Search;
use super::sitemap::bare_host;
use crate::toolkit::js;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;
use std::time::Duration;

pub const API: &str = "https://ssl.bing.com/webmaster/api.svc/json";
pub const SECRET: &str = "BING_WEBMASTER_API_KEY";
pub const TOOL: &str = "bing-webmaster";

#[derive(Debug, Clone, PartialEq)]
pub struct BingError {
    /// bad_key | rate | down | not_connected | no_site
    pub code: &'static str,
    pub message: String,
}
fn be(code: &'static str, m: &str) -> BingError {
    BingError {
        code,
        message: m.into(),
    }
}
const DOWN: &str = "Bing didn't answer · try again in a minute";

static BAD_KEY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)InvalidApiKey|NotAuthorized|Unauthori[sz]ed").expect("re"));
static NO_SITE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)NotFound|InvalidUrl|UserNotAuthorized|site").expect("re"));

/// One Bing call. Errors say what happened in plain words.
pub async fn call(
    s: &Search,
    key: &str,
    method: &str,
    params: &[(&str, &str)],
) -> Result<Value, BingError> {
    let mut q: Vec<(&str, &str)> = params.to_vec();
    q.push(("apikey", key));
    let r = s
        .http
        .get(format!("{}/{method}", s.bing_api))
        .query(&q)
        .header("accept", "application/json")
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|_| be("down", DOWN))?;
    let status = r.status().as_u16();
    let text = r.text().await.unwrap_or_default();
    let j: Value = if text.is_empty() {
        Value::Null
    } else {
        serde_json::from_str(&text).unwrap_or(Value::Null)
    };
    if status == 429 {
        return Err(be(
            "rate",
            "Bing asked us to slow down · trying again later",
        ));
    }
    if !(200..300).contains(&status) {
        let msg = super::s(&j["Message"]);
        if BAD_KEY.is_match(&msg) || j["ErrorCode"] == json!(3) || status == 401 || status == 403 {
            return Err(be(
                "bad_key",
                "That key didn't work · copy it again from Bing Webmaster Tools › Settings › API access",
            ));
        }
        if NO_SITE.is_match(&msg) {
            return Err(be("no_site", "Bing doesn't have that site under this key"));
        }
        return Err(be("down", DOWN));
    }
    Ok(match j.get("d") {
        Some(d) if !d.is_null() => d.clone(),
        _ => j,
    })
}

static MS_DATE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"/Date\((-?\d+)([+-]\d{4})?\)/").expect("re"));
static ISO_DAY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\d{4}-\d{2}-\d{2})").expect("re"));
/// "/Date(1316156400000-0700)/" → "2011-09-16" (the day in the offset Bing gives).
pub fn bing_day(v: &Value) -> Option<String> {
    let t = super::s(v);
    if let Some(m) = MS_DATE.captures(&t) {
        let ms: f64 = m[1].parse().ok()?;
        let off = m.get(2).map_or(0., |o| {
            let o = o.as_str();
            let sign = if o.starts_with('-') { -1. } else { 1. };
            sign * (o[1..3].parse::<f64>().unwrap_or(0.) * 60.
                + o[3..].parse::<f64>().unwrap_or(0.))
                * 60_000.
        });
        return js::iso(ms + off).map(|x| x[..10].to_owned());
    }
    ISO_DAY.captures(&t).map(|m| m[1].to_owned())
}
fn num(v: &Value) -> f64 {
    let n = js::to_number(v);
    if n.is_finite() { n } else { 0. }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BingSite {
    pub url: String,
    pub verified: bool,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Feed {
    pub url: String,
    pub kind: String,
    pub status: String,
    pub urls: f64,
    pub last_read: Option<String>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Day {
    pub date: String,
    pub clicks: f64,
    pub impressions: f64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Stat {
    pub key: String,
    pub date: String,
    pub clicks: f64,
    pub impressions: f64,
    pub position: Option<f64>,
}
static HTTP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^https?://").expect("re"));
fn list(d: &Value) -> Vec<Value> {
    d.as_array().cloned().unwrap_or_default()
}
pub async fn user_sites(s: &Search, key: &str) -> Result<Vec<BingSite>, BingError> {
    let d = call(s, key, "GetUserSites", &[]).await?;
    Ok(list(&d)
        .iter()
        .map(|x| BingSite {
            url: super::s(&x["Url"]),
            verified: js::truthy(&x["IsVerified"]),
        })
        .filter(|x| HTTP.is_match(&x.url))
        .collect())
}
pub async fn feeds(s: &Search, key: &str, site: &str) -> Result<Vec<Feed>, BingError> {
    let d = call(s, key, "GetFeeds", &[("siteUrl", site)]).await?;
    Ok(list(&d)
        .iter()
        .map(|f| Feed {
            url: super::s(&f["Url"]),
            kind: super::s(&f["Type"]),
            status: super::s(&f["Status"]),
            urls: num(&f["UrlCount"]),
            last_read: bing_day(&f["LastCrawled"]),
        })
        .filter(|f| HTTP.is_match(&f.url))
        .collect())
}
pub fn days_of(d: &Value) -> Vec<Day> {
    let mut out: Vec<Day> = list(d)
        .iter()
        .map(|x| Day {
            date: bing_day(&x["Date"]).unwrap_or_default(),
            clicks: num(&x["Clicks"]),
            impressions: num(&x["Impressions"]),
        })
        .filter(|x| !x.date.is_empty())
        .collect();
    out.sort_by(|a, b| a.date.cmp(&b.date));
    out
}
pub fn stats(d: &Value) -> Vec<Stat> {
    list(d)
        .iter()
        .map(|x| {
            let p = num(&x["AvgImpressionPosition"]);
            Stat {
                key: super::s(&x["Query"]),
                date: bing_day(&x["Date"]).unwrap_or_default(),
                clicks: num(&x["Clicks"]),
                impressions: num(&x["Impressions"]),
                position: (p > 0.).then_some(p),
            }
        })
        .filter(|x| !x.key.is_empty() && !x.date.is_empty())
        .collect()
}

/// The Bing site for this website: the one picked on Connections, else a verified one on the same host.
pub fn pick_bing_site(list: &[BingSite], domain: &str, chosen: Option<&str>) -> Option<BingSite> {
    if let Some(c) = chosen
        && let Some(x) = list.iter().find(|x| x.url == c)
    {
        return Some(x.clone());
    }
    let host = bare_host(domain);
    let www = {
        let l = domain.to_lowercase();
        l.starts_with("www.") || l.starts_with("http://www.") || l.starts_with("https://www.")
    };
    let score = |x: &BingSite| {
        (if x.verified { 4 } else { 0 })
            + (if x.url.to_lowercase().starts_with("https:") {
                2
            } else {
                0
            })
            + i32::from(
                url::Url::parse(&x.url)
                    .is_ok_and(|u| u.host_str().unwrap_or("").starts_with("www."))
                    == www,
            )
    };
    let mut mine: Vec<&BingSite> = list.iter().filter(|x| bare_host(&x.url) == host).collect();
    mine.sort_by_key(|x| -score(x));
    mine.first().map(|x| (*x).clone())
}

fn add_days(iso: &str, n: i64) -> String {
    super::gsc_report::add_days(iso, n)
}
fn ctr(c: f64, i: f64) -> f64 {
    if i != 0. {
        js::round((c / i) * 1000.) / 10.
    } else {
        0.
    }
}
fn fold(rows: &[&Stat]) -> Vec<Value> {
    let mut m: Vec<(String, f64, f64, f64, f64)> = vec![];
    for r in rows {
        let i = match m.iter().position(|x| x.0 == r.key) {
            Some(i) => i,
            None => {
                m.push((r.key.clone(), 0., 0., 0., 0.));
                m.len() - 1
            }
        };
        let x = &mut m[i];
        x.1 += r.clicks;
        x.2 += r.impressions;
        if let Some(p) = r.position {
            x.3 += p * r.impressions.max(1.);
            x.4 += r.impressions.max(1.);
        }
    }
    m.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal))
    });
    m.iter()
        .map(|(k, c, i, pw, pi)| json!({ "key": k, "clicks": c, "impressions": i, "ctr": ctr(*c, *i), "position": if *pi != 0. { js::round(pw / pi * 10.) / 10. } else { 0. } }))
        .collect()
}
/// `days` long, ending on Bing's latest day; totals against the same length before.
pub fn report_from(
    site: &str,
    traffic: &[Day],
    queries: &[Stat],
    pages: &[Stat],
    days: i64,
    today: &str,
) -> Value {
    let end = traffic
        .last()
        .map(|d| d.date.clone())
        .unwrap_or_else(|| add_days(today, -1));
    let start = add_days(&end, -(days - 1));
    let b_start = add_days(&start, -days);
    let in_r = |d: &str, a: &str, b: &str| d >= a && d <= b;
    let sum = |l: Vec<&Day>| {
        l.iter()
            .fold((0., 0.), |t, d| (t.0 + d.clicks, t.1 + d.impressions))
    };
    let now = sum(traffic
        .iter()
        .filter(|d| in_r(&d.date, &start, &end))
        .collect());
    let before_end = add_days(&start, -1);
    let was = sum(traffic
        .iter()
        .filter(|d| in_r(&d.date, &b_start, &before_end))
        .collect());
    let q_lo = add_days(&start, -6);
    let q_now: Vec<&Stat> = queries
        .iter()
        .filter(|r| in_r(&r.date, &q_lo, &end))
        .collect();
    let (qb_lo, qb_hi) = (add_days(&b_start, -6), add_days(&start, -7));
    let q_was: Vec<&Stat> = queries
        .iter()
        .filter(|r| in_r(&r.date, &qb_lo, &qb_hi))
        .collect();
    let pos = |rows: &[&Stat]| {
        let (mut w, mut n) = (0., 0.);
        for r in rows {
            if let Some(p) = r.position {
                w += p * r.impressions.max(1.);
                n += r.impressions.max(1.);
            }
        }
        if n != 0. {
            js::round(w / n * 10.) / 10.
        } else {
            0.
        }
    };
    let p_now: Vec<&Stat> = pages
        .iter()
        .filter(|r| in_r(&r.date, &q_lo, &end))
        .collect();
    super::norm(json!({
        "site": site, "start": start, "end": end,
        "totals": { "clicks": now.0, "impressions": now.1, "ctr": ctr(now.0, now.1), "position": pos(&q_now) },
        "before": { "clicks": was.0, "impressions": was.1, "ctr": ctr(was.0, was.1), "position": pos(&q_was) },
        "days": traffic.iter().filter(|d| in_r(&d.date, &start, &end)).map(|d| json!({ "date": d.date, "clicks": d.clicks, "impressions": d.impressions, "ctr": ctr(d.clicks, d.impressions) })).collect::<Vec<_>>(),
        "queries": fold(&q_now), "pages": fold(&p_now), "weeklyNote": true,
    }))
}

pub async fn bing_key(s: &Search, company: &str) -> Option<String> {
    gtm_connections::keys::secrets::get(&s.db, company, SECRET)
        .await
        .ok()
        .flatten()
}
async fn chosen_bing_site(s: &Search, company: &str) -> Option<String> {
    sqlx::query_scalar::<_, Option<String>>(
        "select prefs->>'site' from connections where company_id::text = $1 and tool_key = $2",
    )
    .bind(company)
    .bind(TOOL)
    .fetch_optional(&s.db)
    .await
    .ok()
    .flatten()
    .flatten()
}
async fn mark_expired(s: &Search, company: &str) {
    let _ = sqlx::query("update connections set status = 'expired', last_checked_at = now(), last_error = 'Bing refused the key' where company_id::text = $1 and tool_key = $2")
        .bind(company)
        .bind(TOOL)
        .execute(&s.db)
        .await;
}

/// The key and the matching site for a company, or a plain error.
pub async fn bing_for(
    s: &Search,
    company: &str,
    domain: &str,
) -> Result<(String, String), BingError> {
    let key = bing_key(s, company)
        .await
        .ok_or_else(|| be("not_connected", "Connect Bing Webmaster Tools first"))?;
    let sites = match user_sites(s, &key).await {
        Ok(x) => x,
        Err(e) => {
            if e.code == "bad_key" {
                mark_expired(s, company).await;
            }
            return Err(e);
        }
    };
    let chosen = chosen_bing_site(s, company).await;
    let site = pick_bing_site(&sites, domain, chosen.as_deref()).ok_or_else(|| {
        let h = bare_host(domain);
        BingError {
            code: "no_site",
            message: format!(
                "Your Bing Webmaster Tools doesn't include {} · add it there, or pick a site on Connections",
                if h.is_empty() { "your website".into() } else { h }
            ),
        }
    })?;
    Ok((key, site.url))
}

/// Performance: Bing's numbers for `days`. Three calls.
pub async fn bing_report(
    s: &Search,
    company: &str,
    domain: &str,
    days: i64,
) -> Result<Value, BingError> {
    let (key, site) = bing_for(s, company, domain).await?;
    let q = [("siteUrl", site.as_str())];
    let (t, qs, p) = futures::join!(
        call(s, &key, "GetRankAndTrafficStats", &q),
        call(s, &key, "GetQueryStats", &q),
        call(s, &key, "GetPageStats", &q),
    );
    let q = qs;
    let (t, q) = (days_of(&t?), stats(&q?));
    let p = p.map(|p| stats(&p)).unwrap_or_default();
    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
    Ok(report_from(&site, &t, &q, &p, days, &today))
}

/// The sitemaps Bing knows for this website (empty when not connected). Never fails.
pub async fn bing_feeds(s: &Search, company: &str, domain: &str) -> Vec<Feed> {
    match bing_for(s, company, domain).await {
        Ok((key, site)) => feeds(s, &key, &site).await.unwrap_or_default(),
        Err(_) => vec![],
    }
}
