//! Competitor ads (Node `pipeline/competitors/ads.ts`): LinkedIn, Google, Meta and TikTok ad libraries, per
//! competitor, each platform its own switch and schedule. One library call per competitor per platform per check, the
//! ads kept in `competitor_ads`; a check records new ads and ads no longer running as changes. A first look counts what
//! each platform shows. Finding a competitor's LinkedIn and Facebook pages (`find_social_links`) reads their own site
//! first (free). Never names a supplier on screen.

use super::net::{Comp, DataCall, Net, get_text, host_of, js_str, today, truthy};
use crate::site::read::slice16;
use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::LazyLock;

pub const PLATFORMS: [&str; 4] = ["linkedin", "google", "meta", "tiktok"];
pub fn label(p: &str) -> &'static str {
    match p {
        "linkedin" => "LinkedIn ads",
        "google" => "Google ads",
        "meta" => "Meta ads",
        _ => "TikTok ads",
    }
}
pub fn track_col(p: &str) -> &'static str {
    match p {
        "linkedin" => "track_li_ads",
        "google" => "track_g_ads",
        "meta" => "track_meta_ads",
        _ => "track_tiktok_ads",
    }
}
pub fn action(p: &str) -> String {
    format!("competitors.ads_{p}")
}
const CALL_MAX_USD: f64 = 0.012;
fn endpoint(p: &str) -> &'static str {
    match p {
        "linkedin" => "scrapecreators.x.v1-linkedin-ads-search",
        "google" => "scrapecreators.x.v1-google-company-ads",
        "meta" => "scrapecreators.x.v1-facebook-adlibrary-company-ads",
        _ => "adyntel.tiktok-ads.library.search.company",
    }
}
pub fn provider_of(p: &str) -> &'static str {
    endpoint(p).split('.').next().unwrap_or("")
}

/// JS `String(s ?? "").replace(/\s+/g, " ").trim().slice(0, n) || null`.
pub fn clip(v: &Value, n: usize) -> Option<String> {
    static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("regex"));
    let s = if v.is_null() {
        String::new()
    } else {
        js_str(v)
    };
    let s = slice16(WS.replace_all(&s, " ").trim(), n);
    (!s.is_empty()).then_some(s)
}
/// A raw value as Postgres text (Node's pg: strings as they are, numbers as text, objects as JSON); None for null.
pub fn text_of(v: &Value) -> Option<String> {
    match v {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        Value::Number(_) | Value::Bool(_) => Some(v.to_string()),
        _ => Some(v.to_string()),
    }
}
/// An empty string, for `a ?? ""` chains.
pub static EMPTY: Value = Value::String(String::new());
/// JS `a ?? b`.
pub fn or<'a>(a: &'a Value, b: &'a Value) -> &'a Value {
    if a.is_null() { b } else { a }
}
/// JS `Number(v)` (NaN when not a number).
pub fn js_number(v: &Value) -> f64 {
    match v {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) if s.trim().is_empty() => 0.0,
        Value::String(s) => s.trim().parse().unwrap_or(f64::NAN),
        _ => f64::NAN,
    }
}
/// A number as JSON the way JavaScript prints it (whole numbers without ".0").
pub fn num(n: f64) -> Value {
    if n.fract() == 0.0 && n.abs() < 9e15 {
        json!(n as i64)
    } else {
        json!(n)
    }
}
/// JS `encodeURIComponent`.
pub fn encode_uri_component(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ad {
    pub id: String,
    pub advertiser: Option<String>,
    pub headline: Option<String>,
    pub body: Option<String>,
    pub picture: Option<String>,
    pub url: Option<String>,
    pub format: Option<String>,
    pub started: Option<String>,
    pub landing: Option<String>,
    pub cta: Option<String>,
}
/// What one library look found: `who` is `{ name, id, url, picture }` (raw values, as Node keeps them) or null.
#[derive(Debug, Clone, Default)]
pub struct Look {
    pub ok: bool,
    pub ads: Vec<Ad>,
    pub total: Option<f64>,
    pub advertiser: Option<String>,
    pub who: Value,
    pub usd: f64,
}

/// Where to see a competitor's ads on each platform's own library.
pub fn library_link(p: &str, w: &Value, domain: &str) -> String {
    let name = w["name"].as_str().filter(|_| !w["name"].is_null());
    let id = (!w["id"].is_null())
        .then(|| js_str(&w["id"]))
        .filter(|s| !s.is_empty());
    let stem = domain.split('.').next().unwrap_or("");
    match p {
        "google" => match id {
            Some(id) => format!(
                "https://adstransparency.google.com/advertiser/{}",
                encode_uri_component(&id)
            ),
            None => format!(
                "https://adstransparency.google.com/?domain={}",
                encode_uri_component(domain)
            ),
        },
        "meta" => match id {
            Some(id) => format!(
                "https://www.facebook.com/ads/library/?active_status=active&ad_type=all&country=ALL&view_all_page_id={}",
                encode_uri_component(&id)
            ),
            None => format!(
                "https://www.facebook.com/ads/library/?active_status=active&ad_type=all&country=ALL&q={}",
                encode_uri_component(name.unwrap_or(domain))
            ),
        },
        "tiktok" => format!(
            "https://library.tiktok.com/ads?region=all&adv_name={}",
            encode_uri_component(name.unwrap_or(stem))
        ),
        _ => format!(
            "https://www.linkedin.com/ad-library/search?accountOwner={}",
            encode_uri_component(name.unwrap_or(stem))
        ),
    }
}

fn param(query: &str, key: &str) -> Option<String> {
    url::form_urlencoded::parse(query.trim_start_matches('?').as_bytes())
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.into_owned())
}

/// A pasted link → what to search by (`{ name?, id?, url?, domain? }`, keys in Node's order). None when the link isn't
/// a LinkedIn company page / Ad Library search, a Google Ads Transparency page, or a Facebook Page / Ad Library page.
pub fn source_from_link(p: &str, link: &str) -> Option<Value> {
    let t = link.trim();
    let raw = if t.starts_with("http://") || t.starts_with("https://") {
        t.to_owned()
    } else {
        format!("https://{t}")
    };
    let u = url::Url::parse(&raw).ok()?;
    let h0 = u.host_str()?.to_lowercase();
    let h = h0.strip_prefix("www.").unwrap_or(&h0).to_owned();
    let ends = |d: &str| h == d || h.ends_with(&format!(".{d}"));
    let path = u.path().to_owned();
    if p == "linkedin" || p == "linkedin_page" {
        if !ends("linkedin.com") {
            return None;
        }
        static CO: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^/(company|showcase)/([^/?#]+)").expect("regex"));
        if let Some(m) = CO.captures(&path) {
            let slug = super::diff::decode_uri_component(&m[2])?;
            return Some(
                if !slug.is_empty() && slug.bytes().all(|b| b.is_ascii_digit()) {
                    json!({ "id": slug, "url": format!("https://www.linkedin.com/company/{slug}") })
                } else {
                    static SEP: LazyLock<Regex> =
                        LazyLock::new(|| Regex::new(r"[-_]+").expect("regex"));
                    json!({ "url": format!("https://www.linkedin.com/{}/{slug}", &m[1]), "name": SEP.replace_all(&slug, " ") })
                },
            );
        }
        if p == "linkedin" && path.starts_with("/ad-library") {
            let q = u.query().unwrap_or("");
            let id = param(q, "companyIds")
                .unwrap_or_default()
                .split(',')
                .next()
                .unwrap_or("")
                .trim()
                .to_owned();
            if !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) {
                return Some(
                    json!({ "id": id, "url": format!("https://www.linkedin.com/company/{id}") }),
                );
            }
            if let Some(a) = param(q, "accountOwner")
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty())
            {
                return Some(
                    json!({ "name": a, "url": format!("https://www.linkedin.com/ad-library/search?accountOwner={}", encode_uri_component(&a)) }),
                );
            }
        }
        return None;
    }
    if p == "google" {
        if !ends("adstransparency.google.com") {
            return None;
        }
        let search = u.query().map(|q| format!("?{q}")).unwrap_or_default();
        let hash = u.fragment().map(|f| format!("#{f}")).unwrap_or_default();
        static ADV: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"/advertiser/(AR[0-9A-Za-z]+)").expect("regex"));
        if let Some(m) = ADV.captures(&format!("{path}{search}{hash}")) {
            return Some(
                json!({ "id": &m[1], "url": format!("https://adstransparency.google.com/advertiser/{}", &m[1]) }),
            );
        }
        static HASHQ: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#[^?]*\??").expect("regex"));
        let qs = if !search.is_empty() {
            search
        } else {
            HASHQ.replace(&hash, "").into_owned()
        };
        let dom = host_of(&param(&qs, "domain").unwrap_or_default());
        if !dom.is_empty() {
            return Some(
                json!({ "domain": dom, "name": dom, "url": format!("https://adstransparency.google.com/?domain={}", encode_uri_component(&dom)) }),
            );
        }
        return None;
    }
    if !(ends("facebook.com") || ends("fb.com")) {
        return None;
    }
    let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let q = u.query().unwrap_or("");
    let id = param(q, "view_all_page_id").or_else(|| {
        (parts.first() == Some(&"profile.php"))
            .then(|| param(q, "id"))
            .flatten()
    });
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if let Some(id) = id.filter(|i| digits(i)) {
        return Some(
            json!({ "id": id, "url": format!("https://www.facebook.com/ads/library/?view_all_page_id={id}") }),
        );
    }
    if matches!(parts.first(), Some(&"people") | Some(&"pages"))
        && let Some(id) = parts.get(2).filter(|s| digits(s))
    {
        static SEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[-_]+").expect("regex"));
        let name =
            super::diff::decode_uri_component(parts.get(1).unwrap_or(&"")).unwrap_or_default();
        let name = SEP.replace_all(&name, " ").into_owned();
        return Some(
            json!({ "id": id, "name": if name.is_empty() { Value::Null } else { json!(name) }, "url": format!("https://www.facebook.com/ads/library/?view_all_page_id={id}") }),
        );
    }
    if parts.first() == Some(&"ads")
        && let Some(qn) = param(q, "q")
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
    {
        return Some(
            json!({ "name": qn, "url": format!("https://www.facebook.com/ads/library/?q={}", encode_uri_component(&qn)) }),
        );
    }
    let slug = *parts.first()?;
    if [
        "ads",
        "pages",
        "people",
        "profile.php",
        "groups",
        "watch",
        "events",
    ]
    .contains(&slug)
    {
        return None;
    }
    Some(json!({ "name": slug, "url": format!("https://www.facebook.com/{slug}") }))
}

/// Each library's answer as one shape: (ads, total, advertiser, who).
pub fn parse(p: &str, b: &Value) -> (Vec<Ad>, Option<f64>, Option<String>, Value) {
    let arr = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let total_or = |v: &Value, n: usize| {
        let x = js_number(v);
        Some(if x.is_nan() || x == 0.0 { n as f64 } else { x })
    };
    let keep = |ads: Vec<Ad>| {
        ads.into_iter()
            .filter(|a| !a.id.is_empty())
            .collect::<Vec<_>>()
    };
    let id_of = |v: &Value| {
        if v.is_null() {
            String::new()
        } else {
            js_str(v)
        }
    };
    match p {
        "tiktok" => {
            let adv = &b["advertiser_data"];
            let ads: Vec<Ad> = arr(&b["brand_ads"])
                .iter()
                .map(|a| Ad {
                    id: id_of(or(or(&a["aweme_id"], &a["ad_id"]), &a["url"])),
                    advertiser: clip(&adv["nickname"], 120),
                    body: clip(&a["desc"], 600),
                    picture: text_of(or(&a["cover"], &a["thumbnail"])),
                    url: text_of(&a["url"]),
                    format: Some("video".into()),
                    ..Default::default()
                })
                .collect();
            let n = ads.len();
            let who = if adv.is_null() {
                Value::Null
            } else {
                json!({ "name": clip(&adv["nickname"], 120), "id": or(&b["handle"], &Value::Null), "url": if truthy(&b["handle"]) { json!(format!("https://www.tiktok.com/@{}", js_str(&b["handle"]))) } else { Value::Null }, "picture": null })
            };
            (keep(ads), Some(n as f64), clip(&adv["nickname"], 120), who)
        }
        "linkedin" => {
            let raw = arr(&b["ads"]);
            let ads: Vec<Ad> = raw
                .iter()
                .map(|a| Ad {
                    id: id_of(or(&a["id"], &a["url"])),
                    advertiser: clip(or(&a["advertiser"], &a["poster"]), 120),
                    headline: clip(&a["headline"], 200),
                    body: clip(&a["description"], 600),
                    picture: text_of(or(&a["image"], &a["carouselImages"][0])),
                    url: text_of(&a["url"]),
                    format: clip(&a["adType"], 60),
                    landing: text_of(or(
                        or(&a["clickUrl"], &a["destinationUrl"]),
                        &a["landingPageUrl"],
                    )),
                    cta: clip(or(&a["ctaText"], &a["cta"]), 40),
                    ..Default::default()
                })
                .collect();
            let a0 = raw.first().cloned().unwrap_or(Value::Null);
            let first = ads.first().map(|a| a.advertiser.clone());
            let who = match &first {
                Some(name) => {
                    json!({ "name": name, "id": or(&a0["advertiserId"], &a0["companyId"]), "url": or(&a0["advertiserUrl"], &a0["advertiserLink"]), "picture": or(&a0["advertiserLogo"], &a0["logo"]) })
                }
                None => Value::Null,
            };
            let total = total_or(&b["totalAds"], ads.len());
            (keep(ads), total, first.flatten(), who)
        }
        "google" => {
            let raw = arr(&b["ads"]);
            let ads: Vec<Ad> = raw
                .iter()
                .map(|a| Ad {
                    id: id_of(or(&a["creativeId"], &a["adUrl"])),
                    advertiser: clip(&a["advertiserName"], 120),
                    picture: text_of(&a["imageUrl"]),
                    url: text_of(&a["adUrl"]),
                    format: clip(&a["format"], 40),
                    started: text_of(&a["firstShown"]),
                    ..Default::default()
                })
                .collect();
            let who = match raw.first() {
                Some(a0) => {
                    json!({ "name": clip(&a0["advertiserName"], 120), "id": or(&a0["advertiserId"], &Value::Null), "url": if truthy(&a0["advertiserId"]) { json!(format!("https://adstransparency.google.com/advertiser/{}", js_str(&a0["advertiserId"]))) } else { Value::Null }, "picture": null })
                }
                None => Value::Null,
            };
            let total = total_or(&b["number_of_ads_estimate"], ads.len());
            let adv = ads.first().and_then(|a| a.advertiser.clone());
            (keep(ads), total, adv, who)
        }
        _ => {
            let raw = arr(&b["results"]);
            let ads: Vec<Ad> = raw
                .iter()
                .filter(|a| a["is_active"] != Value::Bool(false))
                .map(|a| {
                    let s = &a["snapshot"];
                    let c0 = &s["cards"][0];
                    Ad {
                        id: id_of(or(&a["ad_archive_id"], &a["collation_id"])),
                        advertiser: clip(or(&a["page_name"], &s["page_name"]), 120),
                        headline: clip(or(&s["title"], &c0["title"]), 200),
                        body: clip(or(&s["body"]["text"], &c0["body"]), 600),
                        picture: text_of(or(
                            &c0["resized_image_url"],
                            &s["images"][0]["resized_image_url"],
                        )),
                        url: text_of(&a["url"]),
                        format: clip(&s["display_format"], 40),
                        started: text_of(&a["start_date_string"]),
                        landing: text_of(or(&s["link_url"], &c0["link_url"])),
                        cta: clip(or(&s["cta_text"], &c0["cta_text"]), 40),
                    }
                })
                .collect();
            let who = match raw.first() {
                Some(r0) => {
                    json!({ "name": clip(or(&r0["page_name"], &r0["snapshot"]["page_name"]), 120), "id": or(&r0["page_id"], &r0["snapshot"]["page_id"]), "url": or(&r0["snapshot"]["page_profile_uri"], &Value::Null), "picture": or(&r0["snapshot"]["page_profile_picture_url"], &Value::Null) })
                }
                None => Value::Null,
            };
            let total = total_or(&b["searchResultsCount"], ads.len());
            let adv = ads.first().and_then(|a| a.advertiser.clone());
            (keep(ads), total, adv, who)
        }
    }
}

/// One library look (Node `io.library`). `by` is `{ name?, id?, domain? }`.
pub async fn library(
    net: &dyn Net,
    company: &str,
    p: &str,
    domain: &str,
    by: &Value,
    key: &str,
) -> Look {
    let stem = domain
        .strip_prefix("www.")
        .unwrap_or(domain)
        .split('.')
        .next()
        .unwrap_or("")
        .to_owned();
    let name = if truthy(&by["name"]) {
        js_str(&by["name"])
    } else {
        stem
    };
    let id = truthy(&by["id"]).then(|| js_str(&by["id"]));
    let mut q = BTreeMap::new();
    match p {
        "google" => match &id {
            Some(id) => _ = q.insert("advertiser_id".to_owned(), id.clone()),
            None => {
                _ = q.insert(
                    "domain".to_owned(),
                    if truthy(&by["domain"]) {
                        js_str(&by["domain"])
                    } else {
                        domain.to_owned()
                    },
                )
            }
        },
        "linkedin" => match &id {
            Some(id) => _ = q.insert("companyId".to_owned(), id.clone()),
            None => _ = q.insert("company".to_owned(), name),
        },
        _ => {
            match &id {
                Some(id) => q.insert("pageId".to_owned(), id.clone()),
                None => q.insert("companyName".to_owned(), name),
            };
            q.insert("status".into(), "ACTIVE".into());
            q.insert("trim".into(), "true".into());
        }
    }
    let call = if p == "tiktok" {
        DataCall::post(
            endpoint(p),
            json!({ "company_domain": domain }),
            company,
            format!("cads:{key}"),
            0.02,
        )
        .timeout(90_000)
    } else {
        DataCall::get(endpoint(p), q, company, format!("cads:{key}"), CALL_MAX_USD)
    };
    match net.data(call).await {
        Ok(r) => {
            if p == "tiktok" && r.status == 204 {
                return Look {
                    ok: true,
                    total: Some(0.0),
                    usd: r.cost_usd,
                    ..Default::default()
                };
            }
            let ok = (200..300).contains(&r.status)
                && !r.treg_error
                && r.body["success"] != Value::Bool(false);
            if !ok {
                return Look {
                    ok,
                    usd: r.cost_usd,
                    ..Default::default()
                };
            }
            let (ads, total, advertiser, who) = parse(p, &r.body);
            Look {
                ok,
                ads,
                total,
                advertiser,
                who,
                usd: r.cost_usd,
            }
        }
        Err(_) => Look::default(),
    }
}

/// What to search by: the pasted link first, then what the first look matched (Google and Meta by id), else the brand.
fn by_of(domain: &str, found: &Value, sources: &Value, p: &str) -> Value {
    let set = &sources[p];
    if truthy(&set["id"]) || truthy(&set["name"]) || truthy(&set["domain"]) {
        return json!({ "id": or(&set["id"], &Value::Null), "name": or(&set["name"], &Value::Null), "domain": or(&set["domain"], &Value::Null) });
    }
    let f = &found[p];
    let stem = domain
        .strip_prefix("www.")
        .unwrap_or(domain)
        .split('.')
        .next()
        .unwrap_or("");
    json!({ "id": if p == "linkedin" { Value::Null } else { or(&f["id"], &Value::Null).clone() }, "name": if f["name"].is_null() { json!(stem) } else { f["name"].clone() } })
}

/// Competitors with this platform switched on (and on the list, not paused): (domain, ads_found, sources).
pub async fn tracked(
    c: &Comp,
    company: &str,
    p: &str,
) -> Result<Vec<(String, Value, Value)>, sqlx::Error> {
    let doc = c.search_doc(company).await?.unwrap_or(Value::Null);
    let on = super::net::competitors_on(&doc);
    let rows: Vec<(String, Option<Value>, Option<Value>)> = sqlx::query_as(&format!(
        "select domain, ads_found, sources from competitor_watch where company_id = $1 and {} order by domain",
        track_col(p)
    ))
    .bind(company)
    .fetch_all(&c.db)
    .await?;
    Ok(rows
        .into_iter()
        .filter(|r| on.contains(&r.0))
        .map(|r| (r.0, r.1.unwrap_or(json!({})), r.2.unwrap_or(json!({}))))
        .collect())
}

/// Keep what a look found; the new ads and how many stopped since the last look (none on the first look).
async fn store(
    c: &Comp,
    company: &str,
    domain: &str,
    p: &str,
    ads: &[Ad],
) -> Result<(Vec<Ad>, usize), sqlx::Error> {
    let had: Vec<String> = sqlx::query_scalar("select ad_id from competitor_ads where company_id = $1 and domain = $2 and platform = $3 and running")
        .bind(company)
        .bind(domain)
        .bind(p)
        .fetch_all(&c.db)
        .await?;
    let first: bool = !sqlx::query_scalar::<_, bool>("select exists (select 1 from competitor_ads where company_id = $1 and domain = $2 and platform = $3)")
        .bind(company)
        .bind(domain)
        .bind(p)
        .fetch_one(&c.db)
        .await?;
    for a in ads {
        sqlx::query("insert into competitor_ads (company_id, domain, platform, ad_id, advertiser, headline, body, picture, url, format, started) values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)
            on conflict (company_id, domain, platform, ad_id) do update set last_seen = now(), running = true, headline = coalesce(excluded.headline, competitor_ads.headline), picture = coalesce(excluded.picture, competitor_ads.picture)")
            .bind(company).bind(domain).bind(p).bind(&a.id).bind(&a.advertiser).bind(&a.headline).bind(&a.body).bind(&a.picture).bind(&a.url).bind(&a.format).bind(&a.started)
            .execute(&c.db)
            .await?;
    }
    let gone: Vec<&String> = had
        .iter()
        .filter(|id| !ads.iter().any(|a| &a.id == *id))
        .collect();
    if !gone.is_empty() {
        sqlx::query("update competitor_ads set running = false where company_id = $1 and domain = $2 and platform = $3 and ad_id = any($4::text[])")
            .bind(company)
            .bind(domain)
            .bind(p)
            .bind(gone.iter().map(|s| s.as_str()).collect::<Vec<_>>())
            .execute(&c.db)
            .await?;
    }
    if let Err(e) = super::market::record_market(c, domain, p, ads, provider_of(p)).await {
        eprintln!("market ads {e}");
    }
    if first {
        return Ok((vec![], 0));
    }
    let fresh = ads
        .iter()
        .filter(|a| !had.contains(&a.id))
        .cloned()
        .collect();
    Ok((fresh, gone.len()))
}

/// What a look found, kept per platform: how many ads, and who answered (name, id, link, picture).
fn found_of(look: &Look, before: &Value) -> Value {
    let w = if look.who.is_null() {
        json!({ "name": look.advertiser, "id": null, "url": null, "picture": null })
    } else {
        look.who.clone()
    };
    let pick = |k: &str| {
        if w[k].is_null() {
            or(&before[k], &Value::Null).clone()
        } else {
            w[k].clone()
        }
    };
    json!({ "n": num(look.total.unwrap_or(look.ads.len() as f64)), "name": pick("name"), "id": pick("id"), "url": pick("url"), "picture": pick("picture"), "at": super::net::iso(chrono::Utc::now()) })
}

/// One platform for one competitor: look, keep, record what changed. (status, fresh)
async fn check_one(
    c: &Comp,
    company: &str,
    domain: &str,
    p: &str,
    found: &Value,
    sources: &Value,
    user: &str,
) -> Result<(bool, usize), String> {
    let hold = c
        .reserve(
            company,
            user,
            "competitors",
            &action(p),
            1.0,
            &format!("{p}:{domain}"),
            "scheduled",
        )
        .await
        .map_err(|e| e.to_string())?;
    let key = format!("{company}:{p}:{domain}:{}", today());
    let look = library(
        c.net(),
        company,
        p,
        domain,
        &by_of(domain, found, sources, p),
        &key,
    )
    .await;
    if !look.ok {
        c.refund(&hold).await;
        return Ok((false, 0));
    }
    c.settle(&hold, look.usd, None, None)
        .await
        .map_err(|e| e.to_string())?;
    let (fresh, stopped) = store(c, company, domain, p, &look.ads)
        .await
        .map_err(|e| e.to_string())?;
    let plat = label(p).replace(" ads", "");
    let s = |n: usize| if n == 1 { "" } else { "s" };
    if !fresh.is_empty() {
        let heads: Vec<&str> = fresh
            .iter()
            .filter_map(|a| a.headline.as_deref())
            .filter(|h| !h.is_empty())
            .take(3)
            .collect();
        sqlx::query("insert into competitor_changes (company_id, domain, kind, text, after, url) values ($1, $2, 'ads', $3, $4, $5)")
            .bind(company)
            .bind(domain)
            .bind(format!("{} new {plat} ad{}", fresh.len(), s(fresh.len())))
            .bind((!heads.is_empty()).then(|| heads.join(" · ")))
            .bind(fresh[0].url.clone())
            .execute(&c.db)
            .await
            .map_err(|e| e.to_string())?;
    }
    if stopped > 0 {
        sqlx::query("insert into competitor_changes (company_id, domain, kind, text) values ($1, $2, 'ads_stopped', $3)")
            .bind(company)
            .bind(domain)
            .bind(format!("Stopped {stopped} {plat} ad{}", s(stopped)))
            .execute(&c.db)
            .await
            .map_err(|e| e.to_string())?;
    }
    sqlx::query("update competitor_watch set ads_found = coalesce(ads_found, '{}'::jsonb) || jsonb_build_object($3::text, $4::jsonb) where company_id = $1 and domain = $2")
        .bind(company)
        .bind(domain)
        .bind(p)
        .bind(found_of(&look, &found[p]))
        .execute(&c.db)
        .await
        .map_err(|e| e.to_string())?;
    Ok((true, fresh.len()))
}

/// The schedule's run for one platform: every competitor with it switched on. `shots`: real runs take landing-page
/// screenshots of new pages after (Node skips them when a check passes its own Io).
pub async fn run_ads(
    c: &Comp,
    company: &str,
    p: &str,
    user: Option<&str>,
    shots: bool,
) -> Result<Value, String> {
    let list = tracked(c, company, p).await.map_err(|e| e.to_string())?;
    if list.is_empty() {
        return Ok(
            json!({ "status": "nothing", "note": format!("No competitors with {} on", label(p)) }),
        );
    }
    let user = user.unwrap_or("schedule");
    let (mut done, mut fresh) = (0, 0);
    for (d, found, sources) in &list {
        let (ok, n) = check_one(c, company, d, p, found, sources, user).await?;
        if ok {
            done += 1;
            fresh += n;
        }
    }
    let domains: Vec<String> = list.iter().map(|x| x.0.clone()).collect();
    if let Err(e) = super::market::read_new(c, company, &domains, Some(user), 40).await {
        eprintln!("ad read {e}");
    }
    if shots && (p == "meta" || p == "linkedin") {
        let o = super::landing::ShootOpts {
            only_new: true,
            per_domain: Some(3),
            limit: 15,
            why: "schedule".into(),
            urls: None,
        };
        if let Err(e) = super::landing::shoot_due(c, company, user, &o).await {
            eprintln!("landing shots {e}");
        }
    }
    if done == 0 {
        return Ok(json!({ "status": "failed", "note": "The ad library didn't answer" }));
    }
    let s = |n: usize| if n == 1 { "" } else { "s" };
    Ok(
        json!({ "status": "done", "note": format!("{done} competitor{} · {}", s(done), if fresh > 0 { format!("{fresh} new ad{}", s(fresh)) } else { "no new ads".into() }) }),
    )
}

/// The first look: how many ads each platform shows for a competitor. `free` = no hold (finding accounts costs the
/// customer nothing); `by` = what to search by per platform when nothing was pasted. Returns the per-platform found.
pub async fn look_for_ads(
    c: &Comp,
    company: &str,
    domain: &str,
    user: &str,
    only: Option<&[&str]>,
    free: bool,
    by: &Map<String, Value>,
) -> Result<Value, String> {
    let d = host_of(domain);
    if d.is_empty() {
        return Err("Pick a competitor".into());
    }
    let db = |e: sqlx::Error| e.to_string();
    sqlx::query(
        "insert into competitor_watch (company_id, domain) values ($1, $2) on conflict do nothing",
    )
    .bind(company)
    .bind(&d)
    .execute(&c.db)
    .await
    .map_err(db)?;
    let row: Option<(Option<Value>, Option<Value>)> = sqlx::query_as(
        "select ads_found, sources from competitor_watch where company_id = $1 and domain = $2",
    )
    .bind(company)
    .bind(&d)
    .fetch_optional(&c.db)
    .await
    .map_err(db)?;
    let (found, sources) = row
        .map(|r| (r.0.unwrap_or(Value::Null), r.1.unwrap_or(Value::Null)))
        .unwrap_or_default();
    let mut out = Map::new();
    for p in PLATFORMS {
        out.insert(p.into(), or(&found[p], &Value::Null).clone());
    }
    let stem = d
        .strip_prefix("www.")
        .unwrap_or(&d)
        .split('.')
        .next()
        .unwrap_or("")
        .to_owned();
    for p in only.map(<[&str]>::to_vec).unwrap_or(PLATFORMS.to_vec()) {
        let hold = if free {
            None
        } else {
            Some(
                c.reserve(
                    company,
                    user,
                    "competitors",
                    &action(p),
                    1.0,
                    &format!("look:{p}:{d}"),
                    "asked",
                )
                .await
                .map_err(|e| e.to_string())?,
            )
        };
        let set = &sources[p];
        let by_p = if truthy(&set["id"]) || truthy(&set["name"]) || truthy(&set["domain"]) {
            json!({ "id": or(&set["id"], &Value::Null), "name": or(&set["name"], &Value::Null), "domain": or(&set["domain"], &Value::Null) })
        } else {
            by.get(p)
                .cloned()
                .unwrap_or_else(|| json!({ "name": stem }))
        };
        let key = format!(
            "{company}:look:{p}:{d}:{}:{}",
            serde_json::to_string(&by_p).unwrap_or_default(),
            today()
        );
        let look = library(c.net(), company, p, &d, &by_p, &key).await;
        if !look.ok {
            if let Some(h) = &hold {
                c.refund(h).await;
            }
            out.insert(p.into(), Value::Null);
            continue;
        }
        if let Some(h) = &hold {
            c.settle(h, look.usd, None, None)
                .await
                .map_err(|e| e.to_string())?;
        }
        store(c, company, &d, p, &look.ads).await.map_err(db)?;
        out.insert(p.into(), found_of(&look, &Value::Null));
    }
    let out = Value::Object(out);
    sqlx::query("update competitor_watch set ads_found = coalesce(ads_found, '{}'::jsonb) || $3::jsonb, ads_looked_at = now() where company_id = $1 and domain = $2")
        .bind(company)
        .bind(&d)
        .bind(&out)
        .execute(&c.db)
        .await
        .map_err(db)?;
    Ok(out)
}

/// The LinkedIn company page, Facebook Page and site name a page's HTML points to: (linkedin, facebook, name).
pub fn links_in(html: &str) -> (Option<String>, Option<String>, Option<String>) {
    static LI: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)https?://(?:[a-z]{2,3}\.)?linkedin\.com/company/([A-Za-z0-9_%.\-]+)")
            .expect("regex")
    });
    static FB: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)https?://(?:www\.|m\.)?(?:facebook|fb)\.com/([A-Za-z0-9_.\-]+)/?["'?#]"#)
            .expect("regex")
    });
    static FB_SKIP: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(sharer|share|dialog|plugins|tr|events|groups|watch|login|home\.php|profile\.php|policies|privacy|help|pages)$").expect("regex")
    });
    static NAME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"(?i)<meta[^>]+property=["']og:site_name["'][^>]+content=["']([^"']{2,60})["']"#,
        )
        .expect("regex")
    });
    let li = LI.captures(html).map(|m| {
        format!(
            "https://www.linkedin.com/company/{}",
            m[1].trim_end_matches('/')
        )
    });
    let fb = FB
        .captures_iter(html)
        .map(|m| m[1].to_owned())
        .find(|x| !FB_SKIP.is_match(x))
        .map(|x| format!("https://www.facebook.com/{x}"));
    let name = NAME.captures(html).map(|m| m[1].trim().to_owned());
    (li, fb, name)
}

/// The competitor's own homepage, read free: (linkedin, facebook, name).
pub async fn home_links(
    net: &dyn Net,
    domain: &str,
) -> (Option<String>, Option<String>, Option<String>) {
    let d = host_of(domain);
    for url in [format!("https://{d}/"), format!("https://www.{d}/")] {
        if let Some(t) = get_text(net, &url, "text/html", 3_000_000, 12_000).await {
            return links_in(&t);
        }
    }
    (None, None, None)
}

/// Node `findSocialLinks`: `{ linkedin, facebook, name, how: { linkedin?, facebook? } }`. In order, stopping once both
/// are known: their homepage, their about and contact pages (free), the homepage as a browser shows it, then a web
/// search kept only when the page's handle is the site's own name.
pub async fn find_social_links(c: &Comp, domain: &str, company: &str) -> Value {
    let net = c.net();
    let d = host_of(domain);
    let stem = d
        .strip_prefix("www.")
        .unwrap_or(&d)
        .split('.')
        .next()
        .unwrap_or("")
        .to_lowercase();
    let (mut li, mut fb, mut name): (Option<String>, Option<String>, Option<String>) =
        (None, None, None);
    let mut how = Map::new();
    let mut take = |x: (Option<String>, Option<String>, Option<String>),
                    w: &str,
                    li: &mut Option<String>,
                    fb: &mut Option<String>,
                    name: &mut Option<String>| {
        if li.is_none() && x.0.is_some() {
            *li = x.0;
            how.insert("linkedin".into(), json!(w));
        }
        if fb.is_none() && x.1.is_some() {
            *fb = x.1;
            how.insert("facebook".into(), json!(w));
        }
        if name.is_none() && x.2.is_some() {
            *name = x.2;
        }
    };
    take(
        home_links(net, &d).await,
        "their homepage",
        &mut li,
        &mut fb,
        &mut name,
    );
    for p in ["/about", "/about-us", "/company", "/contact", "/contact-us"] {
        if li.is_some() && fb.is_some() {
            break;
        }
        if let Some(t) = get_text(
            net,
            &format!("https://{d}{p}"),
            "text/html",
            3_000_000,
            10_000,
        )
        .await
        {
            take(
                links_in(&t),
                &format!("their {} page", p[1..].replacen('-', " ", 1)),
                &mut li,
                &mut fb,
                &mut name,
            );
        }
    }
    let call = |endpoint: &'static str, body: Value| {
        let key = format!(
            "social:{endpoint}:{d}:{}",
            serde_json::to_string(&body)
                .unwrap_or_default()
                .encode_utf16()
                .count()
        );
        async move {
            match net
                .data(DataCall::post(endpoint, body, company, key, 0.01))
                .await
            {
                Ok(r) if (200..300).contains(&r.status) && !r.treg_error => Some(r.body),
                _ => None,
            }
        }
    };
    if (li.is_none() || fb.is_none())
        && let Some(b) = call(
            "tinyfish.web.fetch",
            json!({ "urls": [format!("https://{d}/")], "links": true }),
        )
        .await
    {
        let s = serde_json::to_string(&b)
            .unwrap_or_default()
            .replace("\\/", "/")
            + "\"";
        take(
            links_in(&s),
            "their homepage, as a browser shows it",
            &mut li,
            &mut fb,
            &mut name,
        );
    }
    let flat = |s: &str| {
        s.to_lowercase()
            .chars()
            .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            .collect::<String>()
    };
    let handle = |u: &str| {
        flat(
            u.split('?')
                .next()
                .unwrap_or("")
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or(""),
        )
    };
    for (key, site) in [
        ("linkedin", "linkedin.com/company"),
        ("facebook", "facebook.com"),
    ] {
        if (key == "linkedin" && li.is_some()) || (key == "facebook" && fb.is_some()) {
            continue;
        }
        let q = format!(
            "site:{site} \"{}\"",
            name.clone().unwrap_or_else(|| stem.clone())
        );
        let Some(b) = call("treg.web.search", json!({ "q": q, "limit": 5 })).await else {
            continue;
        };
        let n = flat(name.as_deref().unwrap_or(""));
        let own = |u: &str| {
            let h = handle(u);
            h == flat(&stem) || (n.len() >= 4 && h == n)
        };
        let hit = b["output"]["results"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|x| js_str(or(&x["url"], or(&x["link"], &json!("")))))
            .filter_map(|u| {
                let l = links_in(&format!("\"{u}\""));
                if key == "linkedin" { l.0 } else { l.1 }
            })
            .find(|u| own(u));
        if let Some(hit) = hit {
            if key == "linkedin" {
                li = Some(hit);
            } else {
                fb = Some(hit);
            }
            how.insert(key.into(), json!("a web search, matched to their name"));
        }
    }
    json!({ "linkedin": li, "facebook": fb, "name": name, "how": how })
}

/// The latest ads kept for a competitor, newest first, up to `limit` per platform (for its panel's examples).
pub async fn latest_ads(
    c: &Comp,
    company: &str,
    domain: &str,
    limit: i64,
) -> Result<Vec<Value>, sqlx::Error> {
    sqlx::query_scalar(
        "select json_build_object('platform', platform, 'headline', headline, 'body', body, 'picture', picture, 'url', url, 'running', running,
            'first_seen', to_char(first_seen at time zone 'utc', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"'), 'advertiser', advertiser)
         from (select *, row_number() over (partition by platform order by running desc, first_seen desc) as k from competitor_ads where company_id = $1 and domain = $2) x
         where k <= $3 order by platform, k",
    )
    .bind(company)
    .bind(host_of(domain))
    .bind(limit)
    .fetch_all(&c.db)
    .await
}
