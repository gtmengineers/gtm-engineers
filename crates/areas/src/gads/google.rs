//! The Ads agent's Google Ads view (Node `pipeline/ads/google.ts` + `trend.ts`): campaigns, ad groups, keywords and
//! search terms with their numbers, read live from the accounts picked on Connections. Read-only. Columns follow
//! Google Ads' own campaigns table.

use super::Row;
use crate::toolkit::js::{self, jnum, round};
use gtm_connections::google_ads::{AdAccount, GadsError, GoogleAds, accounts_json, plain_google};
use serde_json::{Value, json};

/// Last 12 months of searches, oldest first, from (year, month, value) rows. Fewer than 6 months is no trend.
pub fn trend12(ms: &Value, get: impl Fn(&Value) -> (f64, f64, Value)) -> Option<Vec<f64>> {
    let ok = |v: &Value| match v {
        Value::Null => false,
        Value::String(s) if s.is_empty() => false,
        v => js::to_number(v).is_finite(),
    };
    let truthy = |x: f64| x != 0. && !x.is_nan();
    let mut rows: Vec<(f64, f64, Value)> = ms
        .as_array()
        .map(|a| a.iter().map(&get).collect())
        .unwrap_or_default();
    rows.retain(|(y, m, v)| truthy(*y) && truthy(*m) && ok(v));
    rows.sort_by(|a, b| {
        let d = a.0 - b.0;
        let d = if d != 0. { d } else { a.1 - b.1 };
        d.partial_cmp(&0.).unwrap_or(std::cmp::Ordering::Equal)
    });
    let start = rows.len().saturating_sub(12);
    let out: Vec<f64> = rows[start..].iter().map(|x| js::to_number(&x.2)).collect();
    (out.len() >= 6).then_some(out)
}

const MONTHS: [&str; 12] = [
    "JANUARY",
    "FEBRUARY",
    "MARCH",
    "APRIL",
    "MAY",
    "JUNE",
    "JULY",
    "AUGUST",
    "SEPTEMBER",
    "OCTOBER",
    "NOVEMBER",
    "DECEMBER",
];
/// Google's language ids for the languages we support.
pub fn lang_id(lang: &str) -> i64 {
    match lang {
        "de" => 1001,
        "fr" => 1002,
        "es" => 1003,
        "it" => 1004,
        "nl" => 1010,
        "pt" => 1014,
        "sv" => 1015,
        "ja" => 1005,
        "da" => 1009,
        "fi" => 1011,
        "ko" => 1012,
        "no" => 1013,
        "zh-CN" => 1017,
        "zh-TW" => 1018,
        "ar" => 1019,
        "bg" => 1020,
        "cs" => 1021,
        "el" => 1022,
        "hi" => 1023,
        "hu" => 1024,
        "id" => 1025,
        "is" => 1026,
        "he" => 1027,
        "lv" => 1028,
        "lt" => 1029,
        "pl" => 1030,
        "ru" => 1031,
        "ro" => 1032,
        "sk" => 1033,
        "sl" => 1034,
        "sr" => 1035,
        "uk" => 1036,
        "tr" => 1037,
        "ca" => 1038,
        "hr" => 1039,
        "vi" => 1040,
        "ur" => 1041,
        "tl" => 1042,
        "et" => 1043,
        "th" => 1044,
        "bn" => 1056,
        "fa" => 1064,
        "ms" => 1102,
        "ta" => 1130,
        "te" => 1131,
        _ => 1000,
    }
}

/// `Math.round(Number(v ?? 0) / 10_000) / 100`.
pub fn micros(v: &Value) -> f64 {
    round(js::to_number(v) / 10_000.) / 100.
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Nums {
    pub impressions: f64,
    pub clicks: f64,
    pub cost: f64,
    pub conversions: f64,
    pub value: f64,
}
impl Nums {
    fn of(m: &Value) -> Self {
        Nums {
            impressions: js::to_number(&m["impressions"]),
            clicks: js::to_number(&m["clicks"]),
            cost: micros(&m["costMicros"]),
            conversions: round(js::to_number(&m["conversions"]) * 100.) / 100.,
            value: round(js::to_number(&m["conversionsValue"]) * 100.) / 100.,
        }
    }
    fn add(self, n: Nums) -> Self {
        Nums {
            impressions: self.impressions + n.impressions,
            clicks: self.clicks + n.clicks,
            cost: self.cost + n.cost,
            conversions: self.conversions + n.conversions,
            value: self.value + n.value,
        }
    }
    fn put(&self, o: &mut Value) {
        o["impressions"] = jnum(self.impressions);
        o["clicks"] = jnum(self.clicks);
        o["cost"] = jnum(self.cost);
        o["conversions"] = jnum(self.conversions);
        o["value"] = jnum(self.value);
    }
    pub fn json(&self) -> Value {
        let mut o = json!({});
        self.put(&mut o);
        o
    }
}

/// `segments.date …` for the range: Google's names for 7 and 30 days, else the 90 days to yesterday.
pub fn date_where(range: u32, now_ms: i64) -> String {
    match range {
        7 => "segments.date DURING LAST_7_DAYS".into(),
        30 => "segments.date DURING LAST_30_DAYS".into(),
        _ => {
            let to = now_ms - 86_400_000;
            let from = to - 89 * 86_400_000;
            let d = |ms: i64| js::iso(ms as f64).unwrap_or_default()[..10].to_owned();
            format!("segments.date BETWEEN '{}' AND '{}'", d(from), d(to))
        }
    }
}
fn status_word(v: &Value) -> Option<&'static str> {
    match v.as_str()? {
        "ENABLED" => Some("Enabled"),
        "PAUSED" => Some("Paused"),
        "REMOVED" => Some("Removed"),
        _ => None,
    }
}
fn type_word(v: &Value) -> Option<&'static str> {
    match v.as_str()? {
        "SEARCH" => Some("Search"),
        "PERFORMANCE_MAX" => Some("Performance Max"),
        "DISPLAY" => Some("Display"),
        "VIDEO" => Some("Video"),
        "DEMAND_GEN" => Some("Demand Gen"),
        "SHOPPING" => Some("Shopping"),
        "MULTI_CHANNEL" => Some("App"),
        _ => None,
    }
}
fn match_word(v: &Value) -> Option<&'static str> {
    match v.as_str()? {
        "EXACT" => Some("Exact"),
        "PHRASE" => Some("Phrase"),
        "BROAD" => Some("Broad"),
        _ => None,
    }
}
/// `String(v ?? "")`.
fn s(v: &Value) -> String {
    super::sv(v)
}

async fn read(g: &GoogleAds, company: &str, a: &AdAccount, q: &str) -> Result<Vec<Value>, String> {
    g.search(company, &a.id, q, Some(&a.via))
        .await
        .map_err(|e| {
            if e.google {
                plain_google(&e)
            } else {
                e.message
            }
        })
}

/// Every campaign in the picked accounts with its numbers for the range (campaigns with no traffic too).
pub async fn overview(g: &GoogleAds, company: &str, range: u32) -> Value {
    let now = chrono::Utc::now().timestamp_millis();
    overview_where(g, company, &date_where(range, now)).await
}
/// `overview` between any two days, both counted.
pub async fn overview_between(
    g: &GoogleAds,
    company: &str,
    from: chrono::NaiveDate,
    to: chrono::NaiveDate,
) -> Value {
    let days = format!("segments.date BETWEEN '{from}' AND '{to}'");
    overview_where(g, company, &days).await
}
async fn overview_where(g: &GoogleAds, company: &str, days: &str) -> Value {
    let st = g.status(company, false).await;
    let picked = g.picked_accounts(company).await;
    let state = st["state"].as_str().unwrap_or_default().to_owned();
    if state != "ready" {
        return json!({ "state": state, "error": st["error"], "accounts": accounts_json(&picked), "campaigns": [], "total": Nums::default().json(), "currency": "" });
    }
    let mut out: Vec<(Value, Nums, String)> = vec![];
    let mut error = Value::Null;
    for a in &picked {
        let r: Result<(), String> = async {
            let meta = read(g, company, a, "SELECT campaign.id, campaign.name, campaign.status, campaign.advertising_channel_type, campaign.bidding_strategy_type, campaign_budget.amount_micros FROM campaign WHERE campaign.status != 'REMOVED'").await?;
            let stats = read(g, company, a, &format!("SELECT campaign.id, metrics.impressions, metrics.clicks, metrics.cost_micros, metrics.conversions, metrics.conversions_value FROM campaign WHERE {days} AND campaign.status != 'REMOVED'")).await?;
            let mut by: Vec<(String, Nums)> = vec![];
            for r in &stats {
                let id = tpl(&r["campaign"]["id"]);
                let n = Nums::of(&r["metrics"]);
                match by.iter_mut().find(|(k, _)| *k == id) {
                    Some((_, p)) => *p = p.add(n),
                    None => by.push((id, n)),
                }
            }
            for r in &meta {
                let c = &r["campaign"];
                let id = tpl(&c["id"]);
                let n = by.iter().find(|(k, _)| *k == id).map_or_else(Nums::default, |x| x.1);
                let name = if c["name"].is_null() { id.clone() } else { js::string(&c["name"]) };
                let ty = type_word(&c["advertisingChannelType"]).map_or_else(|| s(&c["advertisingChannelType"]).to_lowercase(), str::to_owned);
                let budget = match &r["campaignBudget"]["amountMicros"] {
                    Value::Null => Value::Null,
                    v => jnum(micros(v)),
                };
                let mut o = json!({ "id": id, "account": a.id, "accountName": a.name, "name": name,
                    "status": status_word(&c["status"]).map_or_else(|| s(&c["status"]), str::to_owned), "type": ty, "budget": budget,
                    "bidding": s(&c["biddingStrategyType"]).to_lowercase().replace('_', " ") });
                n.put(&mut o);
                out.push((o, n, name));
            }
            Ok(())
        }
        .await;
        if let Err(e) = r {
            error = Value::from(e);
        }
    }
    out.sort_by(|x, y| {
        let d = y.1.cost - x.1.cost;
        let d = if d != 0. {
            d
        } else {
            y.1.impressions - x.1.impressions
        };
        if d != 0. {
            d.partial_cmp(&0.).unwrap_or(std::cmp::Ordering::Equal)
        } else {
            gtm_connections::google_ads::locale_cmp(&x.2, &y.2)
        }
    });
    let total = out.iter().fold(Nums::default(), |s, c| s.add(c.1));
    let currency = picked
        .first()
        .map_or_else(|| "USD".to_owned(), |a| a.currency.clone());
    json!({ "state": state, "error": error, "accounts": accounts_json(&picked), "campaigns": out.into_iter().map(|x| x.0).collect::<Vec<_>>(), "total": total.json(), "currency": currency })
}

fn sum(rows: &[Value], key: impl Fn(&Value) -> String) -> Vec<(Value, Nums)> {
    let mut m: Vec<(String, Value, Nums)> = vec![];
    for r in rows {
        let k = key(r);
        let n = Nums::of(&r["metrics"]);
        match m.iter_mut().find(|x| x.0 == k) {
            Some(p) => {
                p.2 = p.2.add(n);
                p.1 = r.clone();
            }
            None => m.push((k, r.clone(), n)),
        }
    }
    m.into_iter().map(|x| (x.1, x.2)).collect()
}
fn by_cost(v: &mut [(Value, Nums)]) {
    v.sort_by(|x, y| {
        (y.1.cost - x.1.cost)
            .partial_cmp(&0.)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
}
/// `${v}` where a missing value reads "undefined".
fn tpl(v: &Value) -> String {
    js::tpl(v)
}

/// One campaign: its ad groups, keywords and the searches that triggered its ads, for the range.
pub async fn campaign(
    g: &GoogleAds,
    company: &str,
    account: &str,
    campaign: &str,
    range: u32,
) -> Result<Value, String> {
    let picked = g.picked_accounts(company).await;
    let Some(a) = picked.iter().find(|x| x.id == account) else {
        return Err("That ad account isn't one you picked on Connections".into());
    };
    let cid: String = campaign.chars().filter(char::is_ascii_digit).collect();
    let dw = date_where(range, chrono::Utc::now().timestamp_millis());
    let groups = read(g, company, a, &format!("SELECT ad_group.id, ad_group.name, ad_group.status, metrics.impressions, metrics.clicks, metrics.cost_micros, metrics.conversions, metrics.conversions_value FROM ad_group WHERE campaign.id = {cid} AND ad_group.status != 'REMOVED' AND {dw}")).await?;
    let kws = read(g, company, a, &format!("SELECT ad_group.id, ad_group_criterion.criterion_id, ad_group_criterion.keyword.text, ad_group_criterion.keyword.match_type, ad_group_criterion.status, ad_group_criterion.quality_info.quality_score, metrics.impressions, metrics.clicks, metrics.cost_micros, metrics.conversions, metrics.conversions_value FROM keyword_view WHERE campaign.id = {cid} AND ad_group_criterion.status != 'REMOVED' AND {dw}")).await?;
    let terms = read(g, company, a, &format!("SELECT search_term_view.search_term, search_term_view.status, ad_group.name, metrics.impressions, metrics.clicks, metrics.cost_micros, metrics.conversions, metrics.conversions_value FROM search_term_view WHERE campaign.id = {cid} AND {dw} ORDER BY metrics.cost_micros DESC LIMIT 200")).await.unwrap_or_default();
    let mut ag = sum(&groups, |r| tpl(&r["adGroup"]["id"]));
    by_cost(&mut ag);
    let ad_groups: Vec<Value> = ag
        .into_iter()
        .map(|(r, n)| {
            let mut o = json!({ "id": tpl(&r["adGroup"]["id"]), "name": s(&r["adGroup"]["name"]), "status": status_word(&r["adGroup"]["status"]).unwrap_or("") });
            n.put(&mut o);
            o
        })
        .collect();
    let mut kw = sum(&kws, |r| {
        format!(
            "{}:{}",
            tpl(&r["adGroup"]["id"]),
            tpl(&r["adGroupCriterion"]["criterionId"])
        )
    });
    by_cost(&mut kw);
    let keywords: Vec<Value> = kw
        .into_iter()
        .map(|(r, n)| {
            let c = &r["adGroupCriterion"];
            let qs = match &c["qualityInfo"]["qualityScore"] {
                Value::Null => Value::Null,
                v => jnum(js::to_number(v)),
            };
            let mut o = json!({ "id": tpl(&c["criterionId"]), "adGroup": tpl(&r["adGroup"]["id"]), "text": s(&c["keyword"]["text"]),
                "match": match_word(&c["keyword"]["matchType"]).unwrap_or(""), "status": status_word(&c["status"]).unwrap_or(""), "qs": qs });
            n.put(&mut o);
            o
        })
        .collect();
    let mut st = sum(&terms, |r| {
        format!(
            "{}:{}",
            tpl(&r["adGroup"]["name"]),
            tpl(&r["searchTermView"]["searchTerm"])
        )
    });
    by_cost(&mut st);
    let search_terms: Vec<Value> = st
        .into_iter()
        .map(|(r, n)| {
            let mut o = json!({ "term": s(&r["searchTermView"]["searchTerm"]), "adGroup": s(&r["adGroup"]["name"]), "status": s(&r["searchTermView"]["status"]).to_lowercase() });
            n.put(&mut o);
            o
        })
        .collect();
    let currency = if a.currency.is_empty() {
        "USD".to_owned()
    } else {
        a.currency.clone()
    };
    Ok(
        json!({ "adGroups": ad_groups, "keywords": keywords, "searchTerms": search_terms, "currency": currency }),
    )
}

/// Keyword ideas from the customer's own Google Ads account (free). None when no ad account is picked.
pub async fn planner_ideas(
    g: &GoogleAds,
    company: &str,
    site: Option<&str>,
    keywords: &[String],
    geo: i64,
    lang: &str,
    page_size: u32,
) -> Result<Option<Vec<Row>>, GadsError> {
    let picked = g.picked_accounts(company).await;
    let Some(a) = picked.iter().find(|x| !x.manager) else {
        return Ok(None);
    };
    let mut body = json!({ "geoTargetConstants": [format!("geoTargetConstants/{geo}")], "language": format!("languageConstants/{}", lang_id(lang)),
        "keywordPlanNetwork": "GOOGLE_SEARCH", "includeAdultKeywords": false, "pageSize": page_size });
    let kw: Vec<&String> = keywords.iter().take(20).collect();
    match site.filter(|s| !s.is_empty()) {
        Some(s) if !keywords.is_empty() => {
            body["keywordAndUrlSeed"] = json!({ "url": s, "keywords": kw })
        }
        Some(s) => body["siteSeed"] = json!({ "site": s }),
        None => body["keywordSeed"] = json!({ "keywords": kw }),
    }
    let login = (a.via != a.id).then_some(a.via.as_str());
    let r = g
        .gads(
            company,
            reqwest::Method::POST,
            &format!("/customers/{}:generateKeywordIdeas", a.id),
            Some(&body),
            login,
        )
        .await
        .map_err(|e| {
            // The Keyword Planner needs Basic access: a refusal that isn't a sign-out says so (planner_level).
            static LEVEL: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
                regex::Regex::new(r"(?i)ACTION_NOT_PERMITTED|NOT_APPROVED|ACCESS_LEVEL|PERMISSION")
                    .expect("re")
            });
            if !e.reconnect && (e.status == 403 || LEVEL.is_match(&e.code)) {
                GadsError::new(403, e.message.clone(), "planner_level", false)
            } else {
                e
            }
        })?;
    let opt = |v: &Value, f: &dyn Fn(&Value) -> f64| if v.is_null() { None } else { Some(f(v)) };
    Ok(Some(
        r["results"]
            .as_array()
            .map(|a| a.as_slice())
            .unwrap_or_default()
            .iter()
            .map(|x| {
                let m = &x["keywordIdeaMetrics"];
                Row {
                    text: s(&x["text"]),
                    volume: opt(&m["avgMonthlySearches"], &js::to_number),
                    low: opt(&m["lowTopOfPageBidMicros"], &micros),
                    high: opt(&m["highTopOfPageBidMicros"], &micros),
                    competition: js::truthy(&m["competition"])
                        .then(|| js::string(&m["competition"]).to_lowercase()),
                    cost: None,
                    trend: trend12(&m["monthlySearchVolumes"], |m| {
                        let month = s(&m["month"]);
                        let idx = MONTHS
                            .iter()
                            .position(|x| *x == month)
                            .map_or(0., |i| i as f64 + 1.);
                        (js::to_number(&m["year"]), idx, m["monthlySearches"].clone())
                    }),
                }
            })
            .filter(|x| !x.text.is_empty())
            .collect(),
    ))
}
