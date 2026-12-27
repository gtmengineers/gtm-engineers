//! Ads › Protect my brand name (Node `pipeline/ads/brand.ts`). Who bids on your name, two ways: competitors' paid
//! Google keywords with your name in them (competitor research, already read), and a Google search for your name,
//! weekly once you ask for the first one. Then a brand keyword plan built by the keyword planner. Nothing here spends
//! on ads.

use crate::competitors::Comp;
use crate::competitors::net::DataCall;
use crate::competitors::research::{domains_of, search_ads};
use crate::gads::Gads;
use crate::search::tracking::host_of;
use crate::toolkit::js;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const KEY: &str = "ads_brand";
/// The cheapest source first, a backup when it fails or finds no ads block.
struct Source {
    endpoint: &'static str,
    name: &'static str,
    serpapi: bool,
    max: f64,
}
const SOURCES: [Source; 2] = [
    Source {
        endpoint: "litescrape.google.serp.ads",
        name: "Litescrape",
        serpapi: false,
        max: 0.005,
    },
    Source {
        endpoint: "serpapi.x.google-ads",
        name: "SerpApi",
        serpapi: true,
        max: 0.03,
    },
];
fn query(s: &Source, brand: &str, at: &crate::market::Place) -> BTreeMap<String, String> {
    let mut q = BTreeMap::new();
    if s.serpapi {
        q.insert("engine".into(), "google_ads".into());
    }
    q.insert("q".into(), brand.into());
    q.insert("location".into(), at.name.into());
    if s.serpapi {
        q.insert("gl".into(), at.code.into());
    }
    q.insert("hl".into(), at.lang.into());
    if !s.serpapi {
        q.insert("device".into(), "desktop".into());
    }
    q
}

async fn doc(c: &Comp, company: &str) -> Result<Value, String> {
    let d: Option<Value> =
        sqlx::query_scalar("select doc from company_state where company_id = $1 and key = $2")
            .bind(company)
            .bind(KEY)
            .fetch_optional(&c.db)
            .await
            .map_err(|e| e.to_string())?;
    Ok(d.unwrap_or_else(|| json!({})))
}
async fn put(c: &Comp, company: &str, d: &Value) -> Result<(), String> {
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, $2, $3::jsonb) on conflict (company_id, key) do update set doc = excluded.doc, updated_at = now()")
        .bind(company)
        .bind(KEY)
        .bind(d)
        .execute(&c.db)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// The ads on a Google results page, from either source's shape (ads, top_ads, bottom_ads).
pub fn ads_of(body: &Value, own: &str) -> Vec<Value> {
    let mut seen: Vec<Value> = vec![];
    for k in ["ads", "top_ads", "bottom_ads"] {
        for a in body[k].as_array().into_iter().flatten() {
            let first = |v: &Value| (!v.is_null()).then(|| js::string(v));
            let link = first(&a["link"])
                .or_else(|| first(&a["tracking_link"]))
                .or_else(|| first(&a["displayed_link"]))
                .unwrap_or_default();
            let shown = first(&a["displayed_link"])
                .or_else(|| first(&a["source"]))
                .unwrap_or_else(|| link.clone());
            let head = shown
                .split(|c: char| c.is_whitespace() || c == '›')
                .next()
                .unwrap_or("");
            let mut domain = host_of(head);
            if domain.is_empty() {
                domain = host_of(&link);
            }
            if domain.is_empty() || domain == own || seen.iter().any(|s| s["domain"] == domain) {
                continue;
            }
            let title = if a["title"].is_null() {
                String::new()
            } else {
                js::string(&a["title"])
            };
            seen.push(json!({ "domain": domain, "title": title, "link": link }));
        }
    }
    seen
}

/// What the brand panel shows (Node `brandView`).
pub async fn brand_view(c: &Comp, g: &Gads, company: &str) -> Result<Value, String> {
    let (_, brand, site) = domains_of(c, company).await.map_err(|e| e.to_string())?;
    let research = search_ads(c, company).await.ok();
    let d = doc(c, company).await?;
    let sched: Option<(Option<chrono::DateTime<chrono::Utc>>, bool)> = sqlx::query_as(
        "select next_at, enabled from agent_schedules where company_id = $1::uuid and id = 'ads.brandCheck'",
    )
    .bind(company)
    .fetch_optional(&c.db)
    .await
    .map_err(|e| e.to_string())?;
    let mut by: Vec<(String, Vec<Value>)> = vec![];
    for r in research
        .as_ref()
        .and_then(|r| r["onBrand"].as_array())
        .into_iter()
        .flatten()
    {
        let dom = js::string(&r["domain"]);
        let kw = json!({ "keyword": r["keyword"], "cpc": r["cpc"], "cost": r["cost"] });
        match by.iter_mut().find(|(k, _)| *k == dom) {
            Some((_, v)) => v.push(kw),
            None => by.push((dom, vec![kw])),
        }
    }
    // Stable sort, as Array.prototype.sort is.
    by.sort_by_key(|(_, k)| std::cmp::Reverse(k.len()));
    let checks: Vec<Value> = d["checks"].as_array().cloned().unwrap_or_default();
    // Your own Google Ads: a campaign with your name or "brand" in its name counts as the brand campaign (read-only).
    let o = crate::gads::google::overview(&g.conn, company, 30).await;
    let b = brand.to_lowercase();
    let brand_campaigns: Vec<String> = o["campaigns"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| {
            let n = js::string(&x["name"]).to_lowercase();
            n.contains("brand") || (b.encode_utf16().count() >= 3 && n.contains(&b))
        })
        .map(|x| format!("{} · {}", js::string(&x["name"]), js::string(&x["status"])))
        .collect();
    let gads = json!({ "state": o["state"], "brandCampaigns": brand_campaigns });
    Ok(json!({
        "brand": brand, "site": site,
        "competitors": research.as_ref().map_or(json!([]), |r| r["domains"].clone()),
        "paidRead": research.as_ref().is_some_and(|r| r["read"].as_array().is_some_and(|a| !a.is_empty())),
        "bidders": by.into_iter().map(|(d, k)| json!({ "domain": d, "keywords": k })).collect::<Vec<_>>(),
        "last": checks.first().cloned().unwrap_or(Value::Null),
        "history": checks.iter().skip(1).take(5).map(|c| json!({ "at": c["at"], "n": c["ads"].as_array().map_or(0, Vec::len) })).collect::<Vec<_>>(),
        "weekly": match sched { Some((at, true)) => at.map_or(Value::Null, |t| json!(js::iso(t.timestamp_millis() as f64))), _ => Value::Null },
        "gads": gads,
    }))
}

/// One Google search for the company's name: whose ads show. Paid at cost; the first one switches the weekly check on.
pub async fn check_now(c: &Comp, company: &str, user: &str) -> Result<Value, String> {
    let (_, brand, site) = domains_of(c, company).await.map_err(|e| e.to_string())?;
    if brand.is_empty() {
        return Err("Add your company name in Company first".into());
    }
    let at = crate::market::company(&c.db, company).await?;
    let mut tried: Vec<Value> = vec![];
    let (mut ads, mut usd) = (vec![], 0.);
    let day =
        js::iso(chrono::Utc::now().timestamp_millis() as f64).unwrap_or_default()[..10].to_owned();
    // Held before any paid search: the check's price is reserved (refused when its plan
    // can't spend it), and each search below holds its own ceiling through the spending guard as this hold's part.
    let reference = format!("brand:{day}");
    let hold = gtm_engine::ledger::reserve(
        &c.db,
        gtm_engine::ledger::Reserve {
            company,
            user,
            agent: "ads",
            action_key: "ads.brand_check",
            units: 1.,
            reference: &reference,
            credits: None,
            why: "asked",
        },
        c.credits,
    )
    .await
    .map_err(|e| e.to_string())?;
    for s in &SOURCES {
        let call = DataCall::get(
            s.endpoint,
            query(s, &brand, &at),
            company,
            format!("brand:{}:{brand}:{}:{}:{day}", s.endpoint, at.code, at.lang),
            s.max,
        )
        .timeout(95_000);
        match c.net.data(call).await {
            Ok(r) => {
                let cost = r.cost_usd;
                usd += cost;
                let ok = (200..300).contains(&r.status) && !r.treg_error;
                let block = ok
                    && (r.body["ads"].is_array()
                        || r.body["top_ads"].is_array()
                        || r.body["organic_results"].is_array());
                let mut t = json!({ "source": s.name, "ok": block, "usd": js::jnum(cost) });
                if !block {
                    t["note"] = json!(if ok {
                        "No results page came back"
                    } else {
                        "Didn't answer"
                    });
                }
                tried.push(t);
                if block {
                    ads = ads_of(&r.body, &host_of(&site));
                    break;
                }
            }
            Err(e) => tried.push(
                json!({ "source": s.name, "ok": false, "usd": 0, "note": js::slice(&e, 80) }),
            ),
        }
    }
    if !tried.iter().any(|t| t["ok"] == true) {
        // Only the check's own hold goes back: a search that was charged stays counted.
        let _ = gtm_engine::ledger::refund(&c.db, &hold.id.to_string()).await;
        return Err("Google's results didn't come back from any source. Nothing was charged for the failed tries.".into());
    }
    let who = if ads.is_empty() {
        "no ads".to_owned()
    } else {
        ads.iter()
            .map(|a| js::string(&a["domain"]))
            .collect::<Vec<_>>()
            .join(", ")
    };
    gtm_engine::ledger::settle(
        &c.db,
        &hold.id.to_string(),
        usd,
        None,
        Some(&format!("Who bids on “{brand}”: {who}")),
        None,
        c.credits,
    )
    .await
    .map_err(|e| e.to_string())?;
    let now = chrono::Utc::now().timestamp_millis();
    let check = json!({ "at": js::iso(now as f64), "query": brand, "country": at.name, "ads": ads, "tried": tried, "usd": js::jnum(usd) });
    let mut d = doc(c, company).await?;
    let mut list = vec![check.clone()];
    list.extend(d["checks"].as_array().cloned().unwrap_or_default());
    list.truncate(12);
    d["checks"] = Value::Array(list);
    put(c, company, &d).await?;
    weekly_from_here(&c.db, company, now)
        .await
        .map_err(|e| e.to_string())?;
    Ok(check)
}

/// The brand check every week from here: Mondays 09:00 in the company's time zone (changeable or pausable in the
/// schedule editor). One already there is left as it is.
pub async fn weekly_from_here(
    db: &gtm_db::PgPool,
    company: &str,
    now_ms: i64,
) -> Result<(), sqlx::Error> {
    let tz = crate::schedules::cards::tz_of(db, company).await;
    let next = crate::b::schedules::next_run(
        &json!({ "frequency": "weekly", "weekday": 1, "time": "09:00", "on": true }),
        now_ms,
        &tz,
    )
    .and_then(chrono::DateTime::from_timestamp_millis);
    sqlx::query("insert into agent_schedules (company_id, id, agent, name, job, frequency, weekday, time, enabled, price, next_at, tz)
           values ($1::uuid, 'ads.brandCheck', 'ads', 'Who bids on your name', 'ads.brandCheck', 'weekly', 1, '09:00', true, 'Under $0.01 a check', $2, $3)
           on conflict (company_id, id) do nothing")
        .bind(company)
        .bind(next)
        .bind(&tz)
        .execute(db)
        .await?;
    Ok(())
}

/// The brand keyword plan: your name and the searches around it, plus "<name> vs <bidder>" for each competitor seen.
pub async fn brand_plan(c: &Comp, g: &Gads, company: &str, user: &str) -> Result<String, String> {
    let v = brand_view(c, g, company).await?;
    let brand = js::string(&v["brand"]);
    if brand.is_empty() {
        return Err("Add your company name in Company first".into());
    }
    let b = brand.to_lowercase();
    let mut rivals: Vec<String> = vec![];
    let seen = v["bidders"]
        .as_array()
        .into_iter()
        .flatten()
        .chain(v["last"]["ads"].as_array().into_iter().flatten());
    for x in seen {
        let d = js::string(&x["domain"]);
        if !rivals.contains(&d) {
            rivals.push(d);
        }
    }
    let mut seeds = vec![
        b.clone(),
        format!("{b} reviews"),
        format!("{b} pricing"),
        format!("{b} demo"),
        format!("{b} alternatives"),
    ];
    seeds.extend(
        rivals
            .iter()
            .take(4)
            .map(|d| format!("{b} vs {}", d.split('.').next().unwrap_or(""))),
    );
    seeds.truncate(10);
    g.start_plan_over(company, user, Some(vec![]), None, Some(seeds))
        .await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_search_is_in_the_companys_country_and_language() {
        let at = crate::market::place("Germany", "German").expect("de");
        for s in &SOURCES {
            let q = query(s, "Larkfield", &at);
            assert_eq!(q["location"], "Germany", "{}", s.name);
            assert_eq!(q["hl"], "de", "{}", s.name);
            assert_eq!(q.get("gl").map(String::as_str), s.serpapi.then_some("de"));
        }
    }
}
