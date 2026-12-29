//! The company's own Search Console, through its connection (Node `pipeline/search/gsc.ts`): its properties, Search
//! Analytics queries, Performance, the content audit's page list. Errors name only the company's own tool; the raw
//! reason goes in `detail` for logs.

use super::{Search, round6};
use crate::toolkit::js;
use chrono::{Duration, NaiveDate, Utc};
use gtm_connections::actions::Conn;
use regex::Regex;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq)]
pub struct ToolError {
    /// not_connected | refused | no_access | not_configured
    pub code: &'static str,
    pub message: String,
    pub detail: Option<String>,
}
impl ToolError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            detail: None,
        }
    }
    /// The route status Node gives this error (publish and detect routes).
    pub fn status(&self) -> u16 {
        match self.code {
            "not_connected" | "not_configured" => 409,
            "no_access" => 403,
            _ => 502,
        }
    }
}

pub fn tool_name(key: &str) -> &str {
    match key {
        "search-console" => "Search Console",
        "github" => "GitHub",
        "webflow" => "Webflow",
        "wordpress" => "WordPress",
        "mailchimp" => "Mailchimp",
        "instagram-business" => "Instagram",
        "analytics" => "Google Analytics",
        "calendly" => "Calendly",
        "cal-com" => "Cal.com",
        "kit" => "Kit",
        other => other,
    }
}

static NO_ACCESS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(401|403)\b|permission|unauthori[sz]ed|forbidden|insufficient|resource not accessible").expect("re")
});
static EXPIRED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)expired|revoked|reauth|invalid_grant|bad credentials").expect("re")
});
static NOT_FOUND: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b404\b|not found").expect("re"));
static SAID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\): (.+)$").expect("re"));

impl Search {
    /// Run one action on a company's connected tool (Node `runTool`).
    pub async fn run_tool(
        &self,
        company: &str,
        tool: &str,
        slug: &str,
        args: &Value,
    ) -> Result<Value, ToolError> {
        let name = tool_name(tool);
        // The connection first, then the company's own key (the chat-first app: each company brings its key, so a
        // tool that isn't connected says so before anything else).
        let active: Option<bool> = sqlx::query_scalar(
            "select status = 'active' from connections where company_id::text = $1 and tool_key = $2",
        )
        .bind(company)
        .bind(tool)
        .fetch_optional(&self.db)
        .await
        .ok()
        .flatten();
        if active != Some(true) {
            return Err(ToolError::new(
                "not_connected",
                format!("Connect {name} first"),
            ));
        }
        let configured = gtm_connections::keys::for_company(&self.db, company)
            .await
            .ok()
            .flatten()
            .is_some();
        if !configured {
            return Err(ToolError::new(
                "not_configured",
                "Connections aren't set up yet",
            ));
        }
        let c = Conn {
            db: &self.db,
            base: &self.composio_base,
            company,
            tool,
        };
        match c.run(slug, args).await {
            Ok(Value::String(s)) => Ok(serde_json::from_str(&s).unwrap_or(Value::String(s))),
            Ok(v) => Ok(v),
            Err(e) => {
                let detail: String = e.chars().take(500).collect();
                eprintln!("tool refused {tool} {slug} {detail}");
                let gh = tool == "github";
                let mut err = if EXPIRED.is_match(&detail) {
                    ToolError::new("not_connected", format!("Reconnect {name}"))
                } else if NO_ACCESS.is_match(&detail) {
                    ToolError::new(
                        "no_access",
                        if gh {
                            "GitHub said no. Reconnect GitHub and allow write access to this repository".into()
                        } else {
                            format!("{name} said no. Reconnect it, or check you have access")
                        },
                    )
                } else if NOT_FOUND.is_match(&detail) {
                    ToolError::new(
                        "refused",
                        if gh {
                            "GitHub couldn't find that repository or branch. Check them in publish settings, and that GitHub is connected with access to this repository".into()
                        } else {
                            format!("{name} couldn't find that. Check it in settings")
                        },
                    )
                } else {
                    // Their own tool's words (GitHub, Webflow) are safe to show; never who connects it.
                    let said = SAID.captures(&detail).map(|c| {
                        Regex::new("(?i)composio")
                            .expect("re")
                            .replace_all(&c[1], "")
                            .trim()
                            .to_owned()
                    });
                    ToolError::new(
                        "refused",
                        match said
                            .filter(|x| !x.is_empty() && !x.chars().all(|c| c.is_ascii_digit()))
                        {
                            Some(x) => {
                                format!("{name} refused: {}", crate::toolkit::js::slice(&x, 160))
                            }
                            None => format!("{name} didn't answer. Try again in a minute"),
                        },
                    )
                };
                err.detail = Some(detail);
                Err(err)
            }
        }
    }
}

/// The first value under `key` anywhere in the first few levels (a reply may wrap the tool's body).
pub fn dig(obj: &Value, key: &str, depth: i32) -> Option<Value> {
    if depth < 0 {
        return None;
    }
    let o: Vec<&Value> = match obj {
        Value::Object(m) => {
            if let Some(v) = m.get(key) {
                return Some(v.clone());
            }
            m.values().collect()
        }
        Value::Array(a) => {
            if let Ok(i) = key.parse::<usize>()
                && let Some(v) = a.get(i)
            {
                return Some(v.clone());
            }
            a.iter().collect()
        }
        _ => return None,
    };
    for v in o {
        let parsed = match v {
            Value::String(s) if matches!(js::trim(s).chars().next(), Some('[' | '{')) => {
                serde_json::from_str(s).unwrap_or(Value::Null)
            }
            other => other.clone(),
        };
        if let Some(hit) = dig(&parsed, key, depth - 1) {
            return Some(hit);
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Site {
    pub site_url: String,
    pub permission: String,
    pub kind: &'static str,
}

fn txt(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        other => js::string(other),
    }
}

/// The properties the connected Google account can see (unverified ones left out).
pub async fn sites(s: &Search, company: &str) -> Result<Vec<Site>, ToolError> {
    let data = s
        .run_tool(
            company,
            "search-console",
            "GOOGLE_SEARCH_CONSOLE_LIST_SITES",
            &json!({}),
        )
        .await?;
    Ok(sites_of(&data))
}
pub fn sites_of(data: &Value) -> Vec<Site> {
    let list = dig(data, "siteEntry", 4)
        .or_else(|| dig(data, "sites", 4))
        .unwrap_or_else(|| {
            if data.is_array() {
                data.clone()
            } else {
                json!([])
            }
        });
    list.as_array()
        .into_iter()
        .flatten()
        .map(|x| {
            let url = if x["siteUrl"].is_null() {
                txt(&x["site_url"])
            } else {
                txt(&x["siteUrl"])
            };
            let perm = if x["permissionLevel"].is_null() {
                txt(&x["permission_level"])
            } else {
                txt(&x["permissionLevel"])
            };
            (url, perm)
        })
        .filter(|(u, p)| !u.is_empty() && p != "siteUnverifiedUser")
        .map(|(u, p)| Site {
            kind: if u.starts_with("sc-domain:") {
                "domain"
            } else {
                "url-prefix"
            },
            site_url: u,
            permission: p,
        })
        .collect()
}

fn bare_host(s: &str) -> String {
    let s = s.strip_prefix("sc-domain:").unwrap_or(s);
    let s = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
        .unwrap_or(s);
    let s = s.split('/').next().unwrap_or("");
    let s = s.strip_prefix("www.").unwrap_or(s);
    s.to_lowercase()
}

/// The property that matches the company's domain: the one picked on Connections, else the Domain property, then
/// https://www., https://, http:// URL-prefix ones.
pub fn pick_site(list: &[Site], domain: &str, chosen: Option<&str>) -> Option<Site> {
    if let Some(c) = chosen.filter(|c| !c.is_empty())
        && let Some(s) = list.iter().find(|s| s.site_url == c)
    {
        return Some(s.clone());
    }
    let want = bare_host(domain);
    let rank = |s: &Site| {
        if s.kind == "domain" {
            0
        } else if s.site_url.starts_with("https://www.") {
            1
        } else if s.site_url.starts_with("https://") {
            2
        } else {
            3
        }
    };
    let mut same: Vec<&Site> = list
        .iter()
        .filter(|s| bare_host(&s.site_url) == want)
        .collect();
    same.sort_by_key(|s| rank(s));
    same.first().map(|s| (*s).clone())
}

/// The property picked on Connections (connections.prefs.site), if any.
pub async fn chosen_site(s: &Search, company: &str) -> Option<String> {
    sqlx::query_scalar::<_, Option<String>>(
        "select prefs->>'site' from connections where company_id::text = $1 and tool_key = 'search-console'",
    )
    .bind(company)
    .fetch_optional(&s.db)
    .await
    .ok()
    .flatten()
    .flatten()
}

/// The matching property for a domain, or None (any error counts as not connected).
pub async fn property_for(
    s: &Search,
    company: &str,
    domain: &str,
) -> Result<Option<Site>, ToolError> {
    let list = sites(s, company).await?;
    Ok(pick_site(
        &list,
        domain,
        chosen_site(s, company).await.as_deref(),
    ))
}

// ---- search analytics ---------------------------------------------------------------------------------------------
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub keys: Vec<String>,
    pub clicks: f64,
    pub impressions: f64,
    pub ctr: f64,
    pub position: f64,
}
pub struct Filter {
    pub dimension: &'static str,
    pub expression: String,
}

pub fn iso(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}
/// Search Console's final data lags 2–3 days; every window ends 3 days back.
pub fn last_day(now: chrono::DateTime<Utc>) -> NaiveDate {
    now.date_naive() - Duration::days(3)
}
fn num(v: &Value) -> f64 {
    match v {
        Value::Null => 0.,
        other => js::to_number(other),
    }
}

/// One Search Analytics query, paged up to `max` rows.
#[allow(clippy::too_many_arguments)]
pub async fn query(
    s: &Search,
    company: &str,
    site: &str,
    start: NaiveDate,
    end: NaiveDate,
    dims: &[&str],
    max: usize,
    filters: &[Filter],
    fresh: bool,
) -> Result<Vec<Row>, ToolError> {
    let page = max.min(5000);
    let mut out = vec![];
    let mut start_row = 0;
    while start_row < max {
        let mut a = json!({
            "site_url": site, "start_date": iso(start), "end_date": iso(end), "dimensions": dims,
            "row_limit": page, "start_row": start_row, "search_type": "web",
        });
        if fresh {
            a["data_state"] = json!("all");
        }
        if !filters.is_empty() {
            a["dimension_filter_groups"] = json!([{ "groupType": "and", "filters": filters.iter().map(|f| json!({ "dimension": f.dimension, "operator": "equals", "expression": f.expression })).collect::<Vec<_>>() }]);
        }
        let data = s
            .run_tool(
                company,
                "search-console",
                "GOOGLE_SEARCH_CONSOLE_SEARCH_ANALYTICS_QUERY",
                &a,
            )
            .await?;
        let rows = dig(&data, "rows", 4).unwrap_or(json!([]));
        let rows = rows.as_array().cloned().unwrap_or_default();
        for r in &rows {
            out.push(Row {
                keys: r["keys"]
                    .as_array()
                    .map(|k| k.iter().map(js::string).collect())
                    .unwrap_or_default(),
                clicks: num(&r["clicks"]),
                impressions: num(&r["impressions"]),
                ctr: num(&r["ctr"]),
                position: num(&r["position"]),
            });
        }
        if rows.len() < page {
            break;
        }
        start_row += page;
    }
    Ok(out)
}

pub struct Total {
    pub clicks: f64,
    pub impressions: f64,
    pub ctr: f64,
    pub position: f64,
}
/// Sum rows; position is impression-weighted.
pub fn total(rows: &[&Row]) -> Total {
    let clicks: f64 = rows.iter().map(|r| r.clicks).sum();
    let impressions: f64 = rows.iter().map(|r| r.impressions).sum();
    let pos = if impressions != 0. {
        rows.iter().map(|r| r.position * r.impressions).sum::<f64>() / impressions
    } else {
        0.
    };
    Total {
        clicks,
        impressions,
        ctr: if impressions != 0. {
            js::round((clicks / impressions) * 1000.) / 10.
        } else {
            0.
        },
        position: js::round(pos * 10.) / 10.,
    }
}
/// Rows grouped by one key, in first-seen order.
pub fn by_key(rows: &[Row], i: usize) -> Vec<(String, Vec<&Row>)> {
    let mut out: Vec<(String, Vec<&Row>)> = vec![];
    let mut idx: HashMap<String, usize> = HashMap::new();
    for r in rows {
        let k = r.keys.get(i).cloned().unwrap_or_default();
        match idx.get(&k) {
            Some(&j) => out[j].1.push(r),
            None => {
                idx.insert(k.clone(), out.len());
                out.push((k, vec![r]));
            }
        }
    }
    out
}
/// A page's path and query string (`new URL(u).pathname + search`), else the address as given.
pub fn path_of(url: &str) -> String {
    match url::Url::parse(url) {
        Ok(u) => {
            let p = if u.path().is_empty() { "/" } else { u.path() };
            format!(
                "{p}{}",
                u.query().map(|q| format!("?{q}")).unwrap_or_default()
            )
        }
        Err(_) => url.into(),
    }
}

/// What Performance shows without a range (Node `performance`): 16 weeks, queries, pages moving.
pub async fn performance(
    s: &Search,
    company: &str,
    site: &str,
    now: chrono::DateTime<Utc>,
) -> Result<Value, ToolError> {
    let weeks: i64 = 16;
    let end = last_day(now);
    let start = end - Duration::days(weeks * 7 - 1);
    let d = |n: i64| end + Duration::days(n);
    let (daily, qp, q_prev28, q7, q_prev7, p_now, p_prev) = futures::try_join!(
        query(
            s,
            company,
            site,
            start,
            end,
            &["date"],
            (weeks * 7 + 7) as usize,
            &[],
            false
        ),
        query(
            s,
            company,
            site,
            d(-27),
            end,
            &["query", "page"],
            10000,
            &[],
            false
        ),
        query(
            s,
            company,
            site,
            d(-55),
            d(-28),
            &["query"],
            5000,
            &[],
            false
        ),
        query(s, company, site, d(-6), end, &["query"], 5000, &[], false),
        query(
            s,
            company,
            site,
            d(-13),
            d(-7),
            &["query"],
            5000,
            &[],
            false
        ),
        query(s, company, site, d(-27), end, &["page"], 5000, &[], false),
        query(
            s,
            company,
            site,
            d(-55),
            d(-28),
            &["page"],
            5000,
            &[],
            false
        ),
    )?;
    let days: HashMap<String, Vec<&Row>> = by_key(&daily, 0).into_iter().collect();
    let week_rows: Vec<Value> = (0..weeks)
        .map(|i| {
            let ws = start + Duration::days(i * 7);
            let mut rows: Vec<&Row> = vec![];
            for k in 0..7 {
                if let Some(r) = days.get(&iso(ws + Duration::days(k))) {
                    rows.extend(r.iter().copied());
                }
            }
            let t = total(&rows);
            json!({ "label": ws.format("%b %-d").to_string(), "clicks": t.clicks, "impressions": t.impressions, "ctr": t.ctr, "position": t.position })
        })
        .collect();
    let mut queries: Vec<(String, Total, String)> = by_key(&qp, 0)
        .into_iter()
        .map(|(q, rows)| {
            let t = total(&rows);
            let mut sorted = rows.clone();
            sorted.sort_by(|a, b| {
                b.clicks
                    .partial_cmp(&a.clicks)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(
                        b.impressions
                            .partial_cmp(&a.impressions)
                            .unwrap_or(std::cmp::Ordering::Equal),
                    )
            });
            let url = path_of(sorted[0].keys.get(1).map_or("", String::as_str));
            (q, t, url)
        })
        .collect();
    queries.sort_by(|a, b| {
        b.1.clicks
            .partial_cmp(&a.1.clicks)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(
                b.1.impressions
                    .partial_cmp(&a.1.impressions)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
    });
    let pos_in = |rows: &[Row]| -> HashMap<String, f64> {
        by_key(rows, 0)
            .into_iter()
            .map(|(k, r)| (k, total(&r).position))
            .collect()
    };
    let (prev28, now7, prev7) = (pos_in(&q_prev28), pos_in(&q7), pos_in(&q_prev7));
    let delta = |was: Option<&f64>, now: Option<f64>| match (was, now) {
        (Some(w), Some(n)) if *w != 0. && n != 0. => js::round((w - n) * 10.) / 10.,
        _ => 0.,
    };
    let tracked: Vec<Value> = queries
        .iter()
        .take(500)
        .map(|(q, t, url)| {
            json!({
                "keyword": q, "url": url, "volume": 0, "pos": if t.position != 0. { json!(js::round(t.position)) } else { Value::Null },
                "w1": delta(prev7.get(q), now7.get(q).copied()), "w4": delta(prev28.get(q), Some(t.position)),
                "best": null, "features": [], "live": true,
            })
        })
        .collect();
    let ranked: Vec<f64> = tracked.iter().filter_map(|t| t["pos"].as_f64()).collect();
    let band = |lo: f64, hi: f64| ranked.iter().filter(|p| **p > lo && **p <= hi).count();
    let bands = json!([
        { "label": "Top 3", "n": ranked.iter().filter(|p| **p <= 3.).count() },
        { "label": "4–10", "n": band(3., 10.) },
        { "label": "11–20", "n": band(10., 20.) },
        { "label": "21–100", "n": ranked.iter().filter(|p| **p > 20.).count() },
    ]);
    let before: HashMap<&str, &Row> = p_prev.iter().map(|r| (r.keys[0].as_str(), r)).collect();
    let mut pages: Vec<(String, f64, f64, Option<f64>, f64)> = p_now
        .iter()
        .map(|r| {
            let was = before.get(r.keys[0].as_str());
            let pos = (r.position != 0.).then(|| js::round(r.position * 10.) / 10.);
            let pos_change = match (pos, was) {
                (Some(p), Some(w)) if w.position != 0. => js::round((p - w.position) * 10.) / 10.,
                _ => 0.,
            };
            (
                path_of(&r.keys[0]),
                r.clicks,
                r.clicks - was.map_or(0., |w| w.clicks),
                pos,
                pos_change,
            )
        })
        .collect();
    for r in &p_prev {
        if !p_now.iter().any(|x| x.keys[0] == r.keys[0]) {
            pages.push((path_of(&r.keys[0]), 0., -r.clicks, None, 0.));
        }
    }
    let pv = |p: &(String, f64, f64, Option<f64>, f64)| json!({ "url": p.0, "clicks": p.1, "change": p.2, "pos": p.3, "posChange": p.4 });
    let mut growing: Vec<_> = pages.iter().filter(|p| p.2 > 0.).collect();
    growing.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    let mut declining: Vec<_> = pages.iter().filter(|p| p.2 < 0.).collect();
    declining.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
    Ok(super::norm(json!({
        "month": p_now.iter().map(|r| r.clicks).sum::<f64>(),
        "weeks": week_rows, "tracked": tracked, "bands": bands,
        "pages": pages.iter().map(pv).collect::<Vec<_>>(),
        "queries": queries.iter().map(|(q, t, url)| json!({ "query": q, "clicks": t.clicks, "impressions": t.impressions, "ctr": t.ctr, "position": t.position, "url": url })).collect::<Vec<_>>(),
        "growing": growing.iter().take(5).map(|p| pv(p)).collect::<Vec<_>>(),
        "declining": declining.iter().take(5).map(|p| pv(p)).collect::<Vec<_>>(),
    })))
}

// ---- content audit ------------------------------------------------------------------------------------------------
#[derive(Debug, Clone)]
pub struct AuditPage {
    pub url: String,
    pub path: String,
    pub clicks: f64,
    pub impressions: f64,
    pub ctr: f64,
    pub position: Option<f64>,
    pub top_query: Option<String>,
    pub top_query_clicks: f64,
    pub top_query_impressions: f64,
    pub queries: Option<Vec<super::quality::GscQuery>>,
}

/// Every page with impressions in the last 28 days, with its top query and searches.
pub async fn pages_for_audit(
    s: &Search,
    company: &str,
    site: &str,
    now: chrono::DateTime<Utc>,
) -> Result<Vec<AuditPage>, ToolError> {
    let end = last_day(now);
    let start = end - Duration::days(27);
    let (pages, pq) = futures::try_join!(
        query(s, company, site, start, end, &["page"], 5000, &[], false),
        query(
            s,
            company,
            site,
            start,
            end,
            &["page", "query"],
            25000,
            &[],
            false
        ),
    )?;
    let mut tops: HashMap<&str, &Row> = HashMap::new();
    for r in &pq {
        let k = r.keys[0].as_str();
        let better = match tops.get(k) {
            None => true,
            Some(c) => {
                r.clicks > c.clicks || (r.clicks == c.clicks && r.impressions > c.impressions)
            }
        };
        if better {
            tops.insert(k, r);
        }
    }
    let mut by_page: HashMap<&str, Vec<&Row>> = HashMap::new();
    for r in &pq {
        by_page.entry(r.keys[0].as_str()).or_default().push(r);
    }
    let mut out: Vec<AuditPage> = pages
        .iter()
        .map(|r| {
            let top = tops.get(r.keys[0].as_str());
            let mut qs = by_page.get(r.keys[0].as_str()).cloned().unwrap_or_default();
            qs.sort_by(|a, b| {
                b.clicks
                    .partial_cmp(&a.clicks)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(
                        b.impressions
                            .partial_cmp(&a.impressions)
                            .unwrap_or(std::cmp::Ordering::Equal),
                    )
            });
            AuditPage {
                url: r.keys[0].clone(),
                path: path_of(&r.keys[0]),
                clicks: r.clicks,
                impressions: r.impressions,
                ctr: js::round(r.ctr * 1000.) / 10.,
                position: (r.position != 0.).then(|| js::round(r.position * 10.) / 10.),
                top_query: top.and_then(|t| t.keys.get(1).cloned()),
                top_query_clicks: top.map_or(0., |t| t.clicks),
                top_query_impressions: top.map_or(0., |t| t.impressions),
                queries: Some(
                    qs.iter()
                        .take(20)
                        .map(|x| super::quality::GscQuery {
                            query: x.keys.get(1).cloned().unwrap_or_default(),
                            clicks: x.clicks,
                            impressions: x.impressions,
                        })
                        .filter(|x| !x.query.is_empty())
                        .collect(),
                ),
            }
        })
        .collect();
    out.sort_by(|a, b| {
        b.impressions
            .partial_cmp(&a.impressions)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let _ = round6;
    Ok(out)
}
