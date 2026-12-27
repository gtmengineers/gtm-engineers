//! Competitor research views (Node `pipeline/competitors/research.ts`): At a glance (one row per competitor), Ads
//! (every ad, longest running first), Messages (angles and offers per competitor, and the gaps), Search ads (the Google
//! keywords they pay for, and who bids on your name) and Landing pages, all from the warehouse. Plus `read_paid`: what
//! each competitor bids on in Google Ads, read into the warehouse at cost.

use super::market::{ANGLES, OFFERS, PROMPT_VERSION, as_object};
use super::net::{Comp, DataCall, host_of, js_str, truthy};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap};

const DAY: f64 = 86_400_000.0;

/// Node `domainsOf`: the competitors (the doc's on ones, else every watched one), without your own site, up to 10.
pub async fn domains_of(
    c: &Comp,
    company: &str,
) -> Result<(Vec<String>, String, String), sqlx::Error> {
    let mut doc = c.search_doc(company).await?.unwrap_or(json!({}));
    // Set-up's copy fills what Search's workspace doesn't have.
    if doc.is_object() {
        doc["context"] = crate::b::profile::context_or_a(&c.db, company, &doc["context"]).await;
        doc["competitors"] = Value::Array(
            crate::b::profile::competitors_or_a(&c.db, company, &doc["competitors"]).await,
        );
    }
    let from_doc: Vec<String> = doc["competitors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| truthy(&x["domain"]) && x["on"] != Value::Bool(false) && !truthy(&x["mine"]))
        .map(|x| host_of(&js_str(&x["domain"])))
        .collect();
    let from_watch: Vec<String> =
        sqlx::query_scalar("select domain from competitor_watch where company_id = $1")
            .bind(company)
            .fetch_all(&c.db)
            .await?;
    let site = host_of(&if doc["context"]["site"].is_null() {
        String::new()
    } else {
        js_str(&doc["context"]["site"])
    });
    let mut seen = vec![];
    for d in if from_doc.is_empty() {
        from_watch
    } else {
        from_doc
    } {
        if !seen.contains(&d) {
            seen.push(d);
        }
    }
    let domains: Vec<String> = seen
        .into_iter()
        .filter(|d| !d.is_empty() && d != &site)
        .take(10)
        .collect();
    let brand = if doc["context"]["company"].is_null() {
        site.split('.').next().unwrap_or("").to_owned()
    } else {
        js_str(&doc["context"]["company"])
    };
    Ok((domains, brand, site))
}

/// One warehouse ad, with its weeks and latest tags, times as JS ISO strings.
#[derive(Debug, Clone)]
pub struct AdRow {
    pub v: Value,
    pub first_ms: f64,
    pub last_ms: f64,
    pub started_ms: Option<f64>,
    pub running: bool,
}
impl AdRow {
    fn s(&self, k: &str) -> Option<&str> {
        self.v[k].as_str()
    }
    pub fn tags(&self) -> &Value {
        &self.v["tags"]
    }
    pub fn tag(&self, k: &str) -> Option<&str> {
        self.v["tags"][k].as_str().filter(|s| !s.is_empty())
    }
}

pub async fn ads(c: &Comp, domains: &[String]) -> Result<Vec<AdRow>, sqlx::Error> {
    if domains.is_empty() {
        return Ok(vec![]);
    }
    let iso = |col: &str| {
        format!("to_char({col} at time zone 'utc', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"')")
    };
    let rows: Vec<Value> = sqlx::query_scalar(&format!(
        "select to_jsonb(a) || jsonb_build_object('first_seen_at', {}, 'last_seen_at', {}, 'platform_started', {}, '_loaded_at', {},
            'weeks', (select count(*)::int from wh.fct_market_ad_week w where w.ad_key = a.ad_key),
            'tags', (select t.tags from wh.fct_market_ad_tag t where t.ad_key = a.ad_key and t.prompt_version = $2 order by t.tagged_at desc limit 1))
         from wh.dim_market_ad a where a.advertiser_domain = any($1::text[])",
        iso("a.first_seen_at"),
        iso("a.last_seen_at"),
        iso("a.platform_started::timestamp at time zone 'utc'"),
        iso("a._loaded_at")
    ))
    .bind(domains)
    .bind(PROMPT_VERSION)
    .fetch_all(&c.db)
    .await?;
    let ms = |v: &Value| {
        v.as_str()
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|t| t.timestamp_millis() as f64)
    };
    Ok(rows
        .into_iter()
        .map(|v| AdRow {
            first_ms: ms(&v["first_seen_at"]).unwrap_or(0.0),
            last_ms: ms(&v["last_seen_at"]).unwrap_or(0.0),
            started_ms: ms(&v["platform_started"]),
            running: v["running"].as_bool().unwrap_or(false),
            v,
        })
        .collect())
}

fn now_ms() -> f64 {
    chrono::Utc::now().timestamp_millis() as f64
}
/// JS `Math.round` (halves up).
fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}
/// Days an ad has run: from the platform's own start date when it gives one, else from when we first saw it.
pub fn ran_days(a: &AdRow) -> i64 {
    let end = if a.running { now_ms() } else { a.last_ms };
    (js_round((end - a.started_ms.unwrap_or(a.first_ms)) / DAY) as i64).max(1)
}
/// The most common value (first seen wins a tie, as JS's stable sort over a Map).
fn mode(xs: &[Option<&str>]) -> Value {
    let mut m: Vec<(&str, usize)> = vec![];
    for x in xs.iter().flatten() {
        match m.iter_mut().find(|(k, _)| k == x) {
            Some(e) => e.1 += 1,
            None => m.push((x, 1)),
        }
    }
    m.sort_by_key(|x| std::cmp::Reverse(x.1));
    m.first().map_or(Value::Null, |x| json!(x.0))
}

/// When an ad started, as far as we know: the platform's own start date, else when we first saw it, except ads
/// already running at the first read of that competitor on that platform (the baseline): we don't know when those
/// started, so they never count as "new this week". The app's `launchedAt`.
fn launched_at(all: &[AdRow]) -> impl Fn(&AdRow) -> Option<String> + '_ {
    let mut base: HashMap<String, f64> = HashMap::new();
    for a in all {
        let k = format!(
            "{}|{}",
            a.s("advertiser_domain").unwrap_or(""),
            a.s("platform").unwrap_or("")
        );
        let e = base.entry(k).or_insert(a.first_ms);
        if a.first_ms < *e {
            *e = a.first_ms;
        }
    }
    move |a: &AdRow| {
        if let Some(p) = a.s("platform_started") {
            return Some(p.to_owned());
        }
        let k = format!(
            "{}|{}",
            a.s("advertiser_domain").unwrap_or(""),
            a.s("platform").unwrap_or("")
        );
        let b = base.get(&k).copied().unwrap_or(a.first_ms);
        (a.first_ms - b > DAY / 2.0).then(|| a.s("first_seen_at").unwrap_or("").to_owned())
    }
}
/// An ad's name for a sentence: its headline, else its hook, else the start of its text; None when it has none (or
/// it's an unfilled template). The app's `nameOfAd`.
pub fn name_of_ad(v: &Value) -> Option<String> {
    static WS: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\s+").expect("re"));
    static TPL: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\{\{.*\}\}").expect("re"));
    let pick = [&v["headline"], &v["tags"]["hook"], &v["body"]]
        .into_iter()
        .find(|x| !x.is_null())
        .and_then(|x| x.as_str())
        .unwrap_or("");
    let t = WS.replace_all(pick, " ").trim().to_owned();
    (!t.is_empty() && !TPL.is_match(&t)).then_some(t)
}

pub async fn glance(c: &Comp, company: &str) -> Result<Value, sqlx::Error> {
    let (domains, _, _) = domains_of(c, company).await?;
    let all = ads(c, &domains).await?;
    let started = launched_at(&all);
    let now = now_ms();
    let weeks: Vec<String> = (0..12)
        .map(|i| {
            use chrono::Datelike;
            let d =
                chrono::DateTime::from_timestamp_millis((now - (11 - i) as f64 * 7.0 * DAY) as i64)
                    .unwrap_or_default();
            let back = i64::from(d.weekday().num_days_from_monday());
            (d - chrono::Duration::days(back))
                .format("%Y-%m-%d")
                .to_string()
        })
        .collect();
    let mut rows = vec![];
    for d in &domains {
        let mine: Vec<&AdRow> = all
            .iter()
            .filter(|a| a.s("advertiser_domain") == Some(d.as_str()))
            .collect();
        let run: Vec<&AdRow> = mine.iter().copied().filter(|a| a.running).collect();
        let mut per = Map::new();
        for p in ["meta", "google", "linkedin", "tiktok"] {
            per.insert(
                p.into(),
                json!(run.iter().filter(|a| a.s("platform") == Some(p)).count()),
            );
        }
        // The longest-running ad that has a name (a nameless one can't be pointed at).
        let mut named: Vec<&AdRow> = run
            .iter()
            .copied()
            .filter(|a| name_of_ad(&a.v).is_some())
            .collect();
        named.sort_by_key(|a| std::cmp::Reverse(ran_days(a)));
        let longest = named.first().map(|l| {
            json!({ "days": ran_days(l), "headline": name_of_ad(&l.v), "platform": l.v["platform"], "key": l.v["ad_key"] })
        });
        let launches: Vec<usize> = weeks
            .iter()
            .enumerate()
            .map(|(i, w)| {
                mine.iter()
                    .filter(|a| {
                        let Some(s) = started(a) else {
                            return false;
                        };
                        let f = &s[..10.min(s.len())];
                        f >= w.as_str() && (i == 11 || f < weeks[i + 1].as_str())
                    })
                    .count()
            })
            .collect();
        let fresh = mine
            .iter()
            .filter(|a| {
                started(a)
                    .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                    .is_some_and(|t| now - (t.timestamp_millis() as f64) < 7.0 * DAY)
            })
            .count();
        let stopped = mine
            .iter()
            .filter(|a| !a.running && now - a.last_ms < 7.0 * DAY)
            .count();
        rows.push(json!({ "domain": d, "per": per, "running": run.len(), "fresh": fresh, "stopped": stopped, "longest": longest,
            "angle": mode(&run.iter().map(|a| a.v["tags"]["angle"].as_str()).collect::<Vec<_>>()), "offer": mode(&run.iter().map(|a| a.v["tags"]["offer"].as_str()).collect::<Vec<_>>()), "launches": launches }));
    }
    let total: i64 = rows
        .iter()
        .map(|r| r["running"].as_i64().unwrap_or(0))
        .sum();
    let mut moves: Vec<Value> = vec![];
    let mut by_fresh: Vec<&Value> = rows.iter().collect();
    by_fresh.sort_by_key(|r| std::cmp::Reverse(r["fresh"].as_i64().unwrap_or(0)));
    for r in by_fresh {
        let f = r["fresh"].as_i64().unwrap_or(0);
        if f >= 3 {
            moves.push(json!({ "text": format!("{} started {f} new ads this week", js_str(&r["domain"])), "domain": r["domain"] }));
        }
    }
    let mut long: Vec<&Value> = rows
        .iter()
        .filter(|x| {
            x["longest"]["headline"]
                .as_str()
                .is_some_and(|h| !h.is_empty())
                && x["longest"]["days"].as_i64().unwrap_or(0) >= 60
        })
        .collect();
    long.sort_by_key(|r| std::cmp::Reverse(r["longest"]["days"].as_i64().unwrap_or(0)));
    for r in long {
        let h = r["longest"]["headline"]
            .as_str()
            .map(|h| crate::site::read::slice16(h, 60))
            .unwrap_or_default();
        moves.push(json!({ "text": format!("{}'s ad \"{h}\" has run {} days · long runs usually mean it works", js_str(&r["domain"]), r["longest"]["days"]), "domain": r["domain"], "key": r["longest"]["key"] }));
    }
    for r in rows
        .iter()
        .filter(|x| x["stopped"].as_i64().unwrap_or(0) >= 3)
    {
        moves.push(json!({ "text": format!("{} stopped {} ads this week", js_str(&r["domain"]), r["stopped"]), "domain": r["domain"] }));
    }
    moves.truncate(3);
    let share: Vec<Value> = rows
        .iter()
        .map(|r| {
            let n = r["running"].as_i64().unwrap_or(0);
            json!({ "domain": r["domain"], "n": n, "pct": if total > 0 { js_round(n as f64 / total as f64 * 100.0) as i64 } else { 0 } })
        })
        .collect();
    let read = all.iter().filter(|a| !a.tags().is_null()).count();
    Ok(
        json!({ "rows": rows, "weeks": weeks, "share": share, "moves": moves, "read": read, "total": all.len() }),
    )
}

#[derive(Debug, Default, Clone)]
pub struct AdFilter {
    pub platform: Option<String>,
    pub domain: Option<String>,
    pub running: Option<bool>,
    pub angle: Option<String>,
    pub offer: Option<String>,
    pub newest: bool,
}

pub async fn ad_list(c: &Comp, company: &str, f: &AdFilter) -> Result<Value, sqlx::Error> {
    let (domains, _, _) = domains_of(c, company).await?;
    let pick: Vec<String> = match &f.domain {
        Some(d) => domains.iter().filter(|x| *x == d).cloned().collect(),
        None => domains.clone(),
    };
    let mut list = ads(c, &pick).await?;
    // Blank ads and unfilled templates ({{product.name}}) aren't worth a card.
    static TPL: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\{\{[^}]*\}\}").expect("re"));
    let truthy = |v: &Value| v.as_str().is_some_and(|s| !s.is_empty());
    list.retain(|a| {
        (truthy(&a.v["headline"]) || truthy(&a.v["body"]) || truthy(&a.v["picture_url"]))
            && !TPL.is_match(&format!(
                "{} {}",
                a.s("headline").unwrap_or(""),
                a.s("body").unwrap_or("")
            ))
    });
    if let Some(p) = &f.platform {
        list.retain(|a| a.s("platform") == Some(p.as_str()));
    }
    if let Some(r) = f.running {
        list.retain(|a| a.running == r);
    }
    if let Some(x) = &f.angle {
        list.retain(|a| a.v["tags"]["angle"].as_str() == Some(x.as_str()));
    }
    if let Some(x) = &f.offer {
        list.retain(|a| a.v["tags"]["offer"].as_str() == Some(x.as_str()));
    }
    if f.newest {
        list.sort_by(|a, b| b.first_ms.total_cmp(&a.first_ms));
    } else {
        list.sort_by_key(|a| std::cmp::Reverse(ran_days(a)));
    }
    let out: Vec<Value> = list
        .iter()
        .take(300)
        .map(|a| {
            let v = &a.v;
            let format = match a.tag("format") {
                Some(t) => json!(t),
                None => v["format"].clone(),
            };
            json!({ "key": v["ad_key"], "platform": v["platform"], "domain": v["advertiser_domain"], "name": v["advertiser_name"], "format": format, "headline": v["headline"], "body": v["body"], "cta": v["cta"],
                "landing": v["landing_url"], "library": v["library_url"], "picture": v["picture_url"], "days": ran_days(a), "weeks": v["weeks"], "running": a.running, "firstSeen": v["first_seen_at"], "started": v["platform_started"], "tags": a.tags() })
        })
        .collect();
    Ok(
        json!({ "ads": out, "domains": domains, "angles": as_object(&ANGLES), "offers": as_object(&OFFERS) }),
    )
}

pub async fn messages(c: &Comp, company: &str) -> Result<Value, sqlx::Error> {
    let (domains, _, _) = domains_of(c, company).await?;
    let all: Vec<AdRow> = ads(c, &domains)
        .await?
        .into_iter()
        .filter(|a| a.running && !a.tags().is_null())
        .collect();
    let of = |d: &str| {
        all.iter()
            .filter(|a| a.s("advertiser_domain") == Some(d))
            .collect::<Vec<_>>()
            .into_iter()
    };
    let count = |key: &str, keys: &[(&str, &str)]| -> Vec<Value> {
        domains
            .iter()
            .map(|d| {
                let by: Map<String, Value> = keys
                    .iter()
                    .map(|(k, _)| {
                        (
                            (*k).to_owned(),
                            json!(
                                of(d)
                                    .filter(|a| a.v["tags"][key].as_str() == Some(k))
                                    .count()
                            ),
                        )
                    })
                    .collect();
                json!({ "domain": d, "n": of(d).count(), "by": by })
            })
            .collect()
    };
    let used: Vec<&str> = all.iter().filter_map(|a| a.tag("angle")).collect();
    let audiences: Vec<Value> = domains
        .iter()
        .map(|d| {
            let mut l: Vec<&str> = vec![];
            for x in of(d).filter_map(|a| a.tag("audience")) {
                if !l.contains(&x) {
                    l.push(x);
                }
            }
            l.truncate(6);
            json!({ "domain": d, "list": l })
        })
        .collect();
    let hooks: Vec<Value> = domains
        .iter()
        .map(|d| {
            let mut l: Vec<&AdRow> = of(d).filter(|a| a.tag("hook").is_some()).collect();
            l.sort_by_key(|a| std::cmp::Reverse(ran_days(a)));
            json!({ "domain": d, "list": l.iter().take(4).map(|a| json!({ "hook": a.v["tags"]["hook"], "days": ran_days(a), "key": a.v["ad_key"] })).collect::<Vec<_>>() })
        })
        .collect();
    let gaps: Vec<&str> = ANGLES
        .iter()
        .map(|x| x.0)
        .filter(|k| !used.contains(k) && !["hiring", "brand"].contains(k))
        .collect();
    Ok(
        json!({ "angles": count("angle", &ANGLES), "offers": count("offer", &OFFERS), "labels": { "angles": as_object(&ANGLES), "offers": as_object(&OFFERS) }, "gaps": gaps, "audiences": audiences, "hooks": hooks, "read": all.len() }),
    )
}

pub async fn search_ads(c: &Comp, company: &str) -> Result<Value, sqlx::Error> {
    let (domains, brand, _) = domains_of(c, company).await?;
    let rows: Vec<Value> = if domains.is_empty() {
        vec![]
    } else {
        sqlx::query_scalar(
            "select json_build_object('domain', domain, 'keyword', keyword, 'cpc', cpc, 'cost', cost, 'month', month, 'volume', volume) from (
             select f.domain, coalesce(d.keyword_text, f.keyword_norm) as keyword, f.est_cpc_usd::float as cpc, f.est_monthly_cost_usd::float as cost, f.month::text as month,
               (select m.volume from wh.fct_keyword_month m where m.keyword_norm = f.keyword_norm and m.location_code = f.location_code order by m.month desc, (m.source = 'google_ads_planner') desc limit 1) as volume
             from wh.fct_advertiser_keyword_month f left join wh.dim_keyword d on d.keyword_norm = f.keyword_norm and d.location_code = f.location_code and d.language_code = f.language_code
             where f.domain = any($1::text[]) and f.kind = 'paid' and f.month = (select max(month) from wh.fct_advertiser_keyword_month x where x.domain = f.domain and x.kind = 'paid')
             order by f.est_monthly_cost_usd desc nulls last) t",
        )
        .bind(&domains)
        .fetch_all(&c.db)
        .await?
    };
    let b = brand.to_lowercase().trim().to_owned();
    let kw = |r: &Value| r["keyword"].as_str().unwrap_or("").to_owned();
    let on_brand: Vec<&Value> = if b.encode_utf16().count() >= 3 {
        rows.iter()
            .filter(|r| kw(r).to_lowercase().contains(&b))
            .collect()
    } else {
        vec![]
    };
    let mut shared: Vec<(String, Vec<String>)> = vec![];
    for r in &rows {
        let d = js_str(&r["domain"]);
        match shared.iter_mut().find(|(k, _)| *k == kw(r)) {
            Some((_, s)) => {
                if !s.contains(&d) {
                    s.push(d);
                }
            }
            None => shared.push((kw(r), vec![d])),
        }
    }
    let mut read: Vec<String> = vec![];
    for r in &rows {
        let d = js_str(&r["domain"]);
        if !read.contains(&d) {
            read.push(d);
        }
    }
    let contested: Vec<Value> = shared
        .into_iter()
        .filter(|(_, s)| s.len() >= 2)
        .take(50)
        .map(|(k, s)| json!({ "keyword": k, "domains": s }))
        .collect();
    Ok(
        json!({ "domains": domains, "read": read, "rows": rows.iter().take(600).collect::<Vec<_>>(), "onBrand": on_brand, "contested": contested }),
    )
}

/// Node `landingPages`: each page their ads send people to (no tracking codes), most running ads first.
pub async fn landing_pages(c: &Comp, company: &str) -> Result<Value, sqlx::Error> {
    let (domains, _, _) = domains_of(c, company).await?;
    let all: Vec<AdRow> = ads(c, &domains)
        .await?
        .into_iter()
        .filter(|a| a.s("landing_url").is_some_and(|s| !s.is_empty()))
        .collect();
    struct E {
        url: String,
        domain: Value,
        ads: i64,
        running: i64,
        platforms: Vec<String>,
        offers: Vec<String>,
        first: String,
    }
    let mut by: Vec<E> = vec![];
    for a in &all {
        let Ok(mut x) = url::Url::parse(a.s("landing_url").unwrap_or("")) else {
            continue;
        };
        x.set_query(None);
        x.set_fragment(None);
        let u = x.to_string();
        let first = a.s("first_seen_at").unwrap_or("").to_owned();
        let i = match by.iter().position(|e| e.url == u) {
            Some(i) => i,
            None => {
                by.push(E {
                    url: u,
                    domain: a.v["advertiser_domain"].clone(),
                    ads: 0,
                    running: 0,
                    platforms: vec![],
                    offers: vec![],
                    first: first.clone(),
                });
                by.len() - 1
            }
        };
        let e = &mut by[i];
        e.ads += 1;
        if a.running {
            e.running += 1;
        }
        let p = js_str(&a.v["platform"]);
        if !e.platforms.contains(&p) {
            e.platforms.push(p);
        }
        if let Some(o) = a.tag("offer")
            && !e.offers.iter().any(|x| x == o)
        {
            e.offers.push(o.to_owned());
        }
        if first < e.first {
            e.first = first;
        }
    }
    by.sort_by(|a, b| b.running.cmp(&a.running).then(b.ads.cmp(&a.ads)));
    let pages: Vec<Value> = by
        .into_iter()
        .map(|e| json!({ "url": e.url, "domain": e.domain, "ads": e.ads, "running": e.running, "platforms": e.platforms, "offers": e.offers, "first": e.first }))
        .collect();
    Ok(json!({ "domains": domains, "pages": pages, "withLanding": all.len() }))
}

// ---- Search ads: what each competitor bids on ----------------------------------------------------------------------

/// Node `PLACES` (ads/keyword-plan.ts): country → (location code, SpyFu country code).
pub fn place(country: &str) -> Option<(i32, &'static str)> {
    Some(match country {
        "United States" => (2840, "US"),
        "United Kingdom" => (2826, "UK"),
        "Canada" => (2124, "CA"),
        "Australia" => (2036, "AU"),
        "India" => (2356, "IN"),
        "Germany" => (2276, "DE"),
        "Ireland" => (2372, "IE"),
        "Singapore" => (2702, "SG"),
        "Netherlands" => (2528, "NL"),
        "France" => (2250, "FR"),
        _ => return None,
    })
}
/// The language's code; "und" (not known) rather than English for one we can't name.
fn lang_code(l: &str) -> &'static str {
    crate::b::write_in::lang_of_name(l)
        .and_then(|c| c.split('-').next())
        .unwrap_or("und")
}
/// Node keyword-plan `norm`: NFKC (here: as typed), lower case, only letters, digits and `&+'.-`, single spaces.
pub fn kw_norm(s: &str) -> String {
    let t: String = s
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || "&+'.- ".contains(c) {
                c
            } else {
                ' '
            }
        })
        .collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn opt_num(v: &Value) -> Option<f64> {
    match v {
        Value::Null => None,
        Value::String(s) if s.is_empty() => None,
        _ => {
            let n = super::ads::js_number(v);
            n.is_finite().then_some(n)
        }
    }
}

/// Reads what each competitor pays to bid on in Google Ads (paid data, at cost) into the warehouse. `{ usd, domains }`.
pub async fn read_paid(
    c: &Comp,
    company: &str,
    user: &str,
    country: Option<&str>,
) -> Result<Value, String> {
    let e = |e: sqlx::Error| e.to_string();
    let (domains, _, _) = domains_of(c, company).await.map_err(e)?;
    let doc = c.search_doc(company).await.map_err(e)?.unwrap_or(json!({}));
    let ctx = &doc["context"];
    let asked = country.map(str::trim).filter(|x| !x.is_empty());
    let ctry = match asked {
        Some(x) => crate::market::place(x, "")?.name.to_owned(),
        None => super::search_research::competitor_market(&doc)?,
    };
    // The source covers these countries only; another one is said, not swapped for the US.
    let (location, spyfu) = place(&ctry).ok_or_else(|| {
        format!("What competitors bid on isn't available for {ctry} yet. It covers the US, UK, Canada, Australia, India, Germany, Ireland, Singapore, the Netherlands and France: pick one in Set up Search › Competitors are read in.")
    })?;
    let lang = lang_code(ctx["language"].as_str().unwrap_or("English"));
    let hold = c
        .reserve(
            company,
            user,
            "competitors",
            "competitors.paid_keywords",
            domains.len().max(1) as f64,
            &format!("paid:{}", chrono::Utc::now().timestamp_millis()),
            "asked",
        )
        .await
        .map_err(|e| e.to_string())?;
    let month = format!("{}-01", chrono::Utc::now().format("%Y-%m"));
    let mut usd = 0.0;
    let run = async {
        for d in &domains {
            let mut q = BTreeMap::new();
            q.insert("query".to_owned(), d.clone());
            q.insert("pageSize".to_owned(), "150".to_owned());
            q.insert("countryCode".to_owned(), spyfu.to_owned());
            let key = format!("kwplan:bids:{d}:{location}:{}", super::net::today());
            let x = c
                .net()
                .data(DataCall::get(
                    "spyfu.google.domain.paid_keywords",
                    q,
                    company,
                    key,
                    0.5,
                ))
                .await?;
            usd += x.cost_usd;
            let call_id = x.call_id.clone();
            let ok = x.status < 300 && !x.treg_error;
            let list = if ok {
                x.body["results"]
                    .as_array()
                    .or(x.body["rows"].as_array())
                    .or(x.body["data"].as_array())
                    .cloned()
                    .unwrap_or_default()
            } else {
                vec![]
            };
            for k in &list {
                let text = js_str(if k["keyword"].is_null() {
                    if k["term"].is_null() {
                        &Value::Null
                    } else {
                        &k["term"]
                    }
                } else {
                    &k["keyword"]
                });
                let text = if k["keyword"].is_null() && k["term"].is_null() {
                    String::new()
                } else {
                    text
                };
                let kn = kw_norm(&text);
                if kn.is_empty() {
                    continue;
                }
                let volume = opt_num(super::ads::or(&k["searchVolume"], &k["liveSearchVolume"]));
                let low = opt_num(super::ads::or(
                    &k["phraseCostPerClick"],
                    &k["broadCostPerClick"],
                ));
                let high = opt_num(super::ads::or(
                    &k["exactCostPerClick"],
                    &k["broadCostPerClick"],
                ));
                let cost = opt_num(super::ads::or(
                    &k["exactMonthlyCost"],
                    &k["broadMonthlyCost"],
                ));
                sqlx::query("insert into wh.dim_keyword (keyword_norm, location_code, language_code, keyword_text) values ($1,$2,$3,$4) on conflict do nothing")
                    .bind(&kn).bind(location).bind(lang).bind(&text).execute(&c.db).await.map_err(|e| e.to_string())?;
                if let Some(v) = volume {
                    sqlx::query("insert into wh.fct_keyword_month (keyword_norm, location_code, language_code, month, source, volume, cpc_low_usd, cpc_high_usd, _call_id) values ($1,$2,$3,$4::date,'competitor_ads',$5,$6,$7,$8) on conflict (keyword_norm, location_code, language_code, month, source) do update set volume = excluded.volume, _loaded_at = now()")
                        .bind(&kn).bind(location).bind(lang).bind(&month).bind(v.round() as i32).bind(low).bind(high).bind(&call_id).execute(&c.db).await.map_err(|e| e.to_string())?;
                }
                sqlx::query("insert into wh.fct_advertiser_keyword_month (domain, keyword_norm, location_code, language_code, month, kind, source, est_cpc_usd, est_monthly_cost_usd, _call_id) values ($1,$2,$3,$4,$5::date,'paid','competitor_ads',$6,$7,$8)
                         on conflict (domain, keyword_norm, location_code, language_code, month, kind, source) do update set est_cpc_usd = excluded.est_cpc_usd, est_monthly_cost_usd = excluded.est_monthly_cost_usd, _loaded_at = now()")
                    .bind(d).bind(&kn).bind(location).bind(lang).bind(&month).bind(high.or(low)).bind(cost).bind(&call_id).execute(&c.db).await.map_err(|e| e.to_string())?;
            }
        }
        Ok::<(), String>(())
    };
    match run.await {
        Ok(()) => {
            c.settle(&hold, usd, None, None)
                .await
                .map_err(|e| e.to_string())?;
            Ok(json!({ "usd": super::ads::num(usd), "domains": domains.len() }))
        }
        Err(err) => {
            c.refund(&hold).await;
            Err(err)
        }
    }
}

/// For tests and other modules: a lookup of the ad rows by key.
pub fn by_key(rows: &[AdRow]) -> HashMap<String, &AdRow> {
    rows.iter().map(|a| (js_str(&a.v["ad_key"]), a)).collect()
}
