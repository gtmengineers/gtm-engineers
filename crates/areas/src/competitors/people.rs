//! People at a competitor whose LinkedIn posts are followed (Node `pipeline/competitors/people.ts`). Found at no cost
//! to the customer: their own site's pages first (free), then a people search for founders, the CEO and the head of
//! marketing (on us). A weekly check reads each switched-on person's recent posts, new ones become changes.

use super::diff::decode_uri_component;
use super::net::{Comp, DataCall, competitors_on, get_text, host_of, js_str, today, truthy};
use crate::site::read::slice16;
use fancy_regex::Regex as FRegex;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

pub const ACTION: &str = "competitors.people_posts";
const PAGES: [&str; 8] = [
    "",
    "about",
    "about-us",
    "team",
    "company",
    "leadership",
    "company/leadership",
    "our-team",
];

/// linkedin.com/in/jane-doe-1a2b3c → "Jane Doe".
pub fn name_from_slug(slug: &str) -> String {
    static HEX: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)[-_]+[0-9a-f]{5,}$").expect("regex"));
    static NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[-_]+[0-9]+$").expect("regex"));
    let s = decode_uri_component(slug).unwrap_or_else(|| slug.to_owned());
    let s = HEX.replace(&s, "");
    let s = NUM.replace(&s, "");
    s.split(['-', '_'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut u = w.encode_utf16();
            let first = u
                .next()
                .map(|c| String::from_utf16_lossy(&[c]).to_uppercase())
                .unwrap_or_default();
            first + &String::from_utf16_lossy(&u.collect::<Vec<_>>())
        })
        .collect::<Vec<_>>()
        .join(" ")
}
pub fn profile_url(u: &str) -> Option<String> {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?i)linkedin\.com/in/([^/?#"'\s]+)"#).expect("regex"));
    RE.captures(u).map(|m| {
        format!(
            "https://www.linkedin.com/in/{}",
            m[1].strip_suffix('/').unwrap_or(&m[1])
        )
    })
}

/// Profiles a page links to, with a name near each link when the page gives one.
pub fn profiles_in(html: &str) -> Vec<(String, String)> {
    static A: LazyLock<FRegex> = LazyLock::new(|| {
        FRegex::new(
            r#"(?i)<a[^>]+href=["']([^"']*linkedin\.com/in/[^"']+)["'][^>]*>([\s\S]{0,200}?)</a>"#,
        )
        .expect("regex")
    });
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").expect("regex"));
    static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("regex"));
    static NAME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[A-Z][a-z]+( [A-Z][a-z'-]+){1,3}$").expect("regex"));
    static BARE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)https?://(?:[a-z]{2,3}\.)?linkedin\.com/in/[A-Za-z0-9_%.\-]+")
            .expect("regex")
    });
    let mut out: Vec<(String, String)> = vec![];
    let slug = |u: &str| u.split("/in/").nth(1).unwrap_or("").to_owned();
    for m in A.captures_iter(html).flatten() {
        let Some(u) = profile_url(&m[1]) else {
            continue;
        };
        if out.iter().any(|x| x.0 == u) {
            continue;
        }
        let text = TAG.replace_all(&m[2], " ");
        let text = WS.replace_all(&text, " ").trim().to_owned();
        let name = if NAME.is_match(&text) {
            text
        } else {
            name_from_slug(&slug(&u))
        };
        out.push((u, name));
    }
    for m in BARE.find_iter(html) {
        if let Some(u) = profile_url(m.as_str())
            && !out.iter().any(|x| x.0 == u)
        {
            let n = name_from_slug(&slug(&u));
            out.push((u, n));
        }
    }
    out
}

/// A people search at their domain for one title (on us): (name, title, url).
async fn search(
    c: &Comp,
    company: &str,
    domain: &str,
    title: &str,
) -> Vec<(String, Value, Option<String>)> {
    let call = DataCall::post(
        "treg.people.search",
        json!({ "company_domain": domain, "title": title, "limit": 3 }),
        company,
        format!("cpeople:{domain}:{title}:{}", today()),
        0.05,
    );
    let Ok(r) = c.net().data(call).await else {
        return vec![];
    };
    let rows = r.body["people"]
        .as_array()
        .or(r.body["data"].as_array())
        .or(r.body["output"]["people"].as_array())
        .cloned()
        .unwrap_or_default();
    rows.iter()
        .map(|p| {
            let name = if p["name"].is_null() {
                [&p["first_name"], &p["last_name"]]
                    .iter()
                    .filter(|x| truthy(x))
                    .map(|x| js_str(x))
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                js_str(&p["name"])
            };
            let li = super::ads::or(
                &p["linkedin_url"],
                super::ads::or(
                    &p["employee_linkedin"],
                    super::ads::or(&p["linkedin"], &super::ads::EMPTY),
                ),
            );
            (
                name.trim().to_owned(),
                if p["title"].is_null() {
                    Value::Null
                } else {
                    p["title"].clone()
                },
                profile_url(&js_str(li)),
            )
        })
        .filter(|p| !p.0.is_empty())
        .collect()
}

/// Find people for a competitor: their own pages first (free), then founders, CEO and marketing lead by search.
pub async fn find_people(c: &Comp, company: &str, domain: &str) -> Result<Vec<Value>, sqlx::Error> {
    let d = host_of(domain);
    let mut found: Vec<Value> = vec![];
    let has = |f: &[Value], u: &str| f.iter().any(|p| p["url"] == u);
    let urls: Vec<String> = PAGES.iter().map(|p| format!("https://{d}/{p}")).collect();
    let pages = futures::future::join_all(
        urls.iter()
            .map(|u| get_text(c.net(), u, "text/html", 2_000_000, 8_000)),
    )
    .await;
    for html in pages.into_iter().flatten() {
        for (url, name) in profiles_in(&html) {
            if !has(&found, &url) {
                found.push(json!({ "url": url, "name": name, "title": null, "on": false, "source": "site" }));
            }
        }
    }
    for title in ["Founder", "CEO", "Head of Marketing"] {
        if found.len() >= 8 {
            break;
        }
        for (name, t, url) in search(c, company, &d, title).await {
            if let Some(url) = url
                && !has(&found, &url)
            {
                found.push(json!({ "url": url, "name": name, "title": t, "on": false, "source": "search" }));
            }
        }
    }
    let before: Option<Option<Value>> = sqlx::query_scalar(
        "select people from competitor_watch where company_id = $1 and domain = $2",
    )
    .bind(company)
    .bind(&d)
    .fetch_optional(&c.db)
    .await?;
    let before: Vec<Value> = before
        .flatten()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    let mut merged = before.clone();
    for p in found {
        if !before.iter().any(|b| b["url"] == p["url"]) {
            merged.push(p);
        }
    }
    sqlx::query(
        "insert into competitor_watch (company_id, domain) values ($1, $2) on conflict do nothing",
    )
    .bind(company)
    .bind(&d)
    .execute(&c.db)
    .await?;
    sqlx::query("update competitor_watch set people = $3 where company_id = $1 and domain = $2")
        .bind(company)
        .bind(&d)
        .bind(json!(merged))
        .execute(&c.db)
        .await?;
    Ok(merged)
}

/// People switched on across competitors with people tracking on (and the competitor not paused): (domain, person).
pub async fn tracked_people(c: &Comp, company: &str) -> Result<Vec<(String, Value)>, sqlx::Error> {
    let doc = c.search_doc(company).await?.unwrap_or(Value::Null);
    let on = competitors_on(&doc);
    let rows: Vec<(String, Option<Value>)> = sqlx::query_as(
        "select domain, people from competitor_watch where company_id = $1 and track_people",
    )
    .bind(company)
    .fetch_all(&c.db)
    .await?;
    Ok(rows
        .into_iter()
        .filter(|r| on.contains(&r.0))
        .flat_map(|(d, p)| {
            p.and_then(|p| p.as_array().cloned())
                .unwrap_or_default()
                .into_iter()
                .filter(|x| truthy(&x["on"]))
                .map(move |x| (d.clone(), x))
        })
        .collect())
}

/// One person's recent posts: (ok, posts [(url, text, date)], usd).
async fn posts(
    c: &Comp,
    company: &str,
    url: &str,
    key: &str,
) -> (bool, Vec<(String, String)>, f64) {
    let call = DataCall::post(
        "treg.linkedin.user.posts",
        json!({ "linkedin_url": url }),
        company,
        format!("cposts:{key}"),
        0.02,
    );
    let Ok(r) = c.net().data(call).await else {
        return (false, vec![], 0.0);
    };
    let ok = (200..300).contains(&r.status) && !r.treg_error;
    let list = r.body["posts"]
        .as_array()
        .or(r.body["data"]["posts"].as_array())
        .or(r.body["output"]["posts"].as_array())
        .cloned()
        .unwrap_or_default();
    static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("regex"));
    let or = super::ads::or;
    let posts = list
        .iter()
        .map(|x| {
            let u = or(
                &x["shareUrl"],
                or(&x["url"], or(&x["postUrl"], &super::ads::EMPTY)),
            );
            let t = or(&x["content"], or(&x["text"], &super::ads::EMPTY));
            (
                js_str(u),
                slice16(WS.replace_all(&js_str(t), " ").trim(), 300),
            )
        })
        .filter(|x| !x.0.is_empty())
        .collect();
    (ok, posts, r.cost_usd)
}

/// The weekly check: each switched-on person's recent posts; new ones become changes. The first read is a baseline.
pub async fn run_people(c: &Comp, company: &str, user: Option<&str>) -> Result<Value, String> {
    let e = |e: sqlx::Error| e.to_string();
    let list = tracked_people(c, company).await.map_err(e)?;
    if list.is_empty() {
        return Ok(json!({ "status": "nothing", "note": "No people switched on" }));
    }
    let (mut done, mut fresh) = (0, 0);
    for (domain, person) in &list {
        let url = js_str(&person["url"]);
        let hold = c
            .reserve(
                company,
                user.unwrap_or("schedule"),
                "competitors",
                ACTION,
                1.0,
                &format!("people:{url}"),
                "scheduled",
            )
            .await
            .map_err(|e| e.to_string())?;
        let (ok, got, usd) = posts(c, company, &url, &format!("{company}:{url}:{}", today())).await;
        if !ok {
            c.refund(&hold).await;
            continue;
        }
        c.settle(&hold, usd, None, None)
            .await
            .map_err(|e| e.to_string())?;
        let seen: Vec<String> = person["seen"]
            .as_array()
            .into_iter()
            .flatten()
            .map(js_str)
            .collect();
        let first = person["seen"].is_null();
        let news: Vec<&(String, String)> = if first {
            vec![]
        } else {
            got.iter().filter(|p| !seen.contains(&p.0)).collect()
        };
        let name = js_str(&person["name"]);
        let who = if truthy(&person["title"]) {
            format!("{name} ({})", js_str(&person["title"]))
        } else {
            name
        };
        for p in &news {
            let t = slice16(&p.1, 280);
            sqlx::query("insert into competitor_changes (company_id, domain, kind, text, after, url) values ($1, $2, 'post', $3, $4, $5)")
                .bind(company)
                .bind(domain)
                .bind(format!("{who} posted on LinkedIn"))
                .bind((!t.is_empty()).then_some(t))
                .bind(&p.0)
                .execute(&c.db)
                .await
                .map_err(e)?;
        }
        fresh += news.len();
        done += 1;
        let mut all: Vec<String> = vec![];
        for u in got.iter().map(|p| p.0.clone()).chain(seen) {
            if !all.contains(&u) {
                all.push(u);
            }
        }
        all.truncate(got.len().max(40));
        sqlx::query("update competitor_watch set people = (select jsonb_agg(case when e->>'url' = $3 then e || jsonb_build_object('seen', $4::jsonb) else e end) from jsonb_array_elements(people) e) where company_id = $1 and domain = $2")
            .bind(company)
            .bind(domain)
            .bind(&url)
            .bind(json!(all))
            .execute(&c.db)
            .await
            .map_err(e)?;
    }
    if done == 0 {
        return Ok(json!({ "status": "failed", "note": "LinkedIn didn't answer" }));
    }
    let s = |n: usize| if n == 1 { "" } else { "s" };
    Ok(
        json!({ "status": "done", "note": format!("{done} {} · {}", if done == 1 { "person" } else { "people" }, if fresh > 0 { format!("{fresh} new post{}", s(fresh)) } else { "no new posts".into() }) }),
    )
}
