//! Daily competitor change checks (Node `pipeline/competitors/watch.ts`): for each listed competitor with alerts on,
//! read the home and pricing pages (paid page reader) and the sitemap (free fetch), compare with the last look and keep
//! what changed. One hold per competitor per check, settled at real cost, refunded when nothing could be read.

use super::diff::{
    Found, Home, Pricing, diff_home, diff_pages, diff_pricing, norm_url, parse_home, parse_pricing,
    parse_sitemap, pricing_from, pricing_link,
};
use super::net::{Comp, DataCall, competitors_on, get_text, host_of, robots_allows, today};
use crate::site::read::slice16;
use regex::Regex;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::LazyLock;

pub const ACTION: &str = "competitors.watch_daily";
pub const SCHEDULE_KEY: &str = "competitors.watch_daily";
const PAGE_MAX_USD: f64 = 0.006;
const MAX_URLS: usize = 5000;
const MAX_CHILD_SITEMAPS: usize = 10;
const RECHECK_HOURS: i64 = 20;

/// A page as markdown through the page reader, and what it cost.
pub async fn extract(c: &Comp, company: &str, url: &str) -> (Option<String>, f64) {
    let call = DataCall::post(
        "treg.web.extract",
        json!({ "url": url }),
        company,
        format!("watch:{url}:{}", today()),
        PAGE_MAX_USD,
    );
    let Ok(r) = c.net().data(call).await else {
        return (None, 0.0);
    };
    let p = if r.body["output"]["pages"][0].is_null() {
        &r.body["pages"][0]
    } else {
        &r.body["output"]["pages"][0]
    };
    let text = if p.is_string() {
        p.as_str()
    } else {
        ["markdown", "content", "text", "raw_content"]
            .iter()
            .map(|k| &p[*k])
            .find(|v| !v.is_null())
            .and_then(Value::as_str)
    };
    let ok = (200..300).contains(&r.status) && !r.treg_error;
    (
        text.filter(|t| ok && !t.trim().is_empty())
            .map(str::to_owned),
        r.cost_usd,
    )
}

/// Does this address answer 200 at a real page (a free probe for /pricing)?
async fn exists(c: &Comp, url: &str) -> bool {
    if !robots_allows(c.net(), url).await {
        return false;
    }
    match c.net().fetch(url, "*/*", 10_000).await {
        Some(r) => {
            r.ok()
                && url::Url::parse(&r.url).is_ok_and(|u| !u.path().trim_end_matches('/').is_empty())
        }
        None => false,
    }
}

/// The site's addresses from robots.txt's sitemaps (else /sitemap.xml), following an index a level or two.
pub async fn sitemap_urls(c: &Comp, domain: &str) -> Option<Vec<String>> {
    static SM: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?im)^\s*sitemap:\s*(\S+)").expect("regex"));
    static SET: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)<(?:urlset|sitemapindex)").expect("regex"));
    let origin = format!("https://{domain}");
    let fetch = |u: String| async move {
        get_text(
            c.net(),
            &u,
            "text/html,application/xml,text/xml,*/*",
            8_000_000,
            15_000,
        )
        .await
    };
    let robots = fetch(format!("{origin}/robots.txt"))
        .await
        .unwrap_or_default();
    let listed: Vec<String> = SM.captures_iter(&robots).map(|m| m[1].to_owned()).collect();
    let mut queue: Vec<String> = if listed.is_empty() {
        vec![
            format!("{origin}/sitemap.xml"),
            format!("{origin}/sitemap_index.xml"),
            format!("{origin}/wp-sitemap.xml"),
        ]
    } else {
        listed.iter().take(5).cloned().collect()
    };
    let mut seen = std::collections::HashSet::new();
    let mut out = BTreeSet::new();
    let (mut read, mut any) = (0, false);
    while !queue.is_empty() && read < MAX_CHILD_SITEMAPS + 3 && out.len() < MAX_URLS {
        let u = queue.remove(0);
        if !seen.insert(u.clone()) {
            continue;
        }
        let xml = fetch(u).await;
        read += 1;
        let Some(xml) = xml.filter(|x| SET.is_match(x)) else {
            continue;
        };
        any = true;
        let (urls, children) = parse_sitemap(&xml);
        queue.extend(children.into_iter().take(MAX_CHILD_SITEMAPS));
        for l in urls {
            if let Some(k) = norm_url(&l)
                && host_of(&format!("https://{k}")) == domain
            {
                out.insert(k);
            }
            if out.len() >= MAX_URLS {
                break;
            }
        }
        if listed.is_empty() && !out.is_empty() {
            break;
        }
    }
    // JS sorts by UTF-16 code units; a BTreeSet sorts by bytes, the same for these ASCII-normalised addresses.
    any.then(|| out.into_iter().collect())
}

/// One competitor: read, compare, keep the changes, settle the cost. `{ domain, status, found, usd, note }`.
pub async fn check_one(
    c: &Comp,
    company: &str,
    domain: &str,
    user: Option<&str>,
    force: bool,
) -> Result<Value, String> {
    let e = |e: sqlx::Error| e.to_string();
    type Row = (
        Option<String>,
        Option<Value>,
        Option<Value>,
        Option<Vec<String>>,
        Option<chrono::DateTime<chrono::Utc>>,
    );
    let row: Option<Row> = sqlx::query_as("select pricing_url, home, pricing, urls, checked_at from competitor_watch where company_id = $1 and domain = $2")
        .bind(company)
        .bind(domain)
        .fetch_optional(&c.db)
        .await
        .map_err(e)?;
    let res = |status: &str, found: &[Found], usd: f64, note: &str| json!({ "domain": domain, "status": status, "found": found, "usd": super::ads::num(usd), "note": note });
    let Some((pricing_url0, home0, pricing0, urls0, checked)) = row else {
        return Ok(res("nothing", &[], 0.0, "Not watched"));
    };
    if !force
        && checked.is_some_and(|t| chrono::Utc::now() - t < chrono::Duration::hours(RECHECK_HOURS))
    {
        return Ok(res("nothing", &[], 0.0, "Checked today already"));
    }
    let hold = c
        .reserve(
            company,
            user.filter(|u| !u.is_empty()).unwrap_or("system"),
            "competitors",
            ACTION,
            1.0,
            &format!("{domain}:{}", today()),
            "scheduled",
        )
        .await
        .map_err(|e| e.to_string())?;
    let origin = format!("https://{domain}");
    let urls = sitemap_urls(c, domain).await;
    let (home_text, home_usd) = extract(c, company, &format!("{origin}/")).await;
    let mut pricing_url = pricing_url0;
    if pricing_url.is_none() {
        pricing_url = urls
            .as_deref()
            .and_then(pricing_from)
            .map(|u| format!("https://{u}"))
            .or_else(|| home_text.as_deref().and_then(|t| pricing_link(t, &origin)));
        if pricing_url.is_none() {
            for p in ["/pricing", "/plans"] {
                if exists(c, &format!("{origin}{p}")).await {
                    pricing_url = Some(format!("{origin}{p}"));
                    break;
                }
            }
        }
    }
    let (pr_text, pr_usd) = match &pricing_url {
        Some(u) => extract(c, company, u).await,
        None => (None, 0.0),
    };
    let usd = ((home_usd + pr_usd) * 1e6).round() / 1e6;
    let mut found: Vec<Found> = vec![];
    let h = home_text.as_deref().map(parse_home);
    let p = pr_text.as_deref().map(parse_pricing);
    let old_home: Option<Home> = home0.and_then(|v| serde_json::from_value(v).ok());
    let old_pricing: Option<Pricing> = pricing0.and_then(|v| serde_json::from_value(v).ok());
    let h_ok = h.as_ref().is_some_and(|h| !h.headline.is_empty());
    let p_ok = p
        .as_ref()
        .is_some_and(|p| !p.plans.is_empty() || !p.prices.is_empty());
    if h_ok && let Some(h) = &h {
        found.extend(diff_home(old_home.as_ref(), h));
    }
    if p_ok && let Some(p) = &p {
        found.extend(diff_pricing(old_pricing.as_ref(), p));
    }
    if let Some(u) = &urls {
        found.extend(diff_pages(urls0.as_deref(), u));
    }
    for f in &found {
        sqlx::query("insert into competitor_changes (company_id, domain, kind, text, before, after, url) values ($1,$2,$3,$4,$5,$6,$7)")
            .bind(company)
            .bind(domain)
            .bind(&f.kind)
            .bind(slice16(&f.text, 300))
            .bind(f.before.as_deref().map(|x| slice16(x, 4000)))
            .bind(f.after.as_deref().map(|x| slice16(x, 4000)))
            .bind(&f.url)
            .execute(&c.db)
            .await
            .map_err(e)?;
    }
    let read_any = h_ok || p.is_some();
    let n = found.len();
    let note = if !read_any && urls.is_none() {
        "Couldn't read their site".to_owned()
    } else if n > 0 {
        format!("{n} change{}", if n == 1 { "" } else { "s" })
    } else if checked.is_some() {
        "No changes".into()
    } else {
        "First look saved".into()
    };
    sqlx::query(
        "update competitor_watch set pricing_url = $3, home = coalesce($4::jsonb, home), pricing = coalesce($5::jsonb, pricing), urls = coalesce($6::text[], urls),
           checked_at = now(), last_status = $7, last_note = $8, updated_at = now() where company_id = $1 and domain = $2",
    )
    .bind(company)
    .bind(domain)
    .bind(&pricing_url)
    .bind(if h_ok { serde_json::to_value(&h).ok() } else { None })
    .bind(if p_ok { serde_json::to_value(&p).ok() } else { None })
    .bind(urls.as_ref().filter(|u| !u.is_empty()))
    .bind(if read_any { "done" } else { "failed" })
    .bind(&note)
    .execute(&c.db)
    .await
    .map_err(e)?;
    if !read_any {
        c.refund(&hold).await;
        return Ok(res(
            if urls.is_some() { "done" } else { "failed" },
            &found,
            usd,
            &note,
        ));
    }
    c.settle(
        &hold,
        usd,
        if usd > 0.0 { None } else { Some(0.0) },
        Some(&format!("{domain}: {note}")),
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(res("done", &found, usd, &note))
}

/// The competitors to check: on the list (Search's competitors) and switched on here.
pub async fn watched(c: &Comp, company: &str) -> Result<Vec<String>, sqlx::Error> {
    let doc = c.search_doc(company).await?.unwrap_or(Value::Null);
    let on = competitors_on(&doc);
    let rows: Vec<String> = sqlx::query_scalar(
        "select domain from competitor_watch where company_id = $1 and alerts order by domain",
    )
    .bind(company)
    .fetch_all(&c.db)
    .await?;
    Ok(rows.into_iter().filter(|d| on.contains(d)).collect())
}

/// One message to the company's Slack channel (ABM's chosen channel), when connected; none chosen → the bell only.
pub async fn slack(c: &Comp, company: &str, text: &str) -> bool {
    let acct: Option<Option<String>> = sqlx::query_scalar("select account_id from connections where company_id::text = $1 and tool_key = 'slack' and status = 'active'")
        .bind(company)
        .fetch_optional(&c.db)
        .await
        .ok()
        .flatten();
    if acct.is_none() {
        return false;
    }
    let ch: Option<String> = sqlx::query_scalar(
        "select doc->>'slackChannel' from abm_settings where company_id::text = $1",
    )
    .bind(company)
    .fetch_optional(&c.db)
    .await
    .ok()
    .flatten()
    .flatten();
    let Some(ch) = ch.filter(|c| !c.is_empty()) else {
        return false;
    };
    let base = gtm_connections::composio::Client::base_from_env();
    post(&c.db, &base, company, &ch, text).await
}
/// The post itself, once a day per message.
pub async fn post(db: &sqlx::PgPool, base: &str, company: &str, ch: &str, text: &str) -> bool {
    let conn = gtm_connections::actions::Conn {
        db,
        base,
        company,
        tool: "slack",
    };
    // The same changes on the same day are one message, however often the check runs again.
    let rev = gtm_db::effects::Key::content_revision(&json!([
        text,
        chrono::Utc::now().format("%F").to_string()
    ]));
    match crate::sent::on_tool(
        &conn,
        "SLACK_SEND_MESSAGE",
        &json!({ "channel": ch, "markdown_text": text }),
        "competitors.slack",
        ch,
        &rev,
        &gtm_db::effects::Who::rule("slack.alerts"),
        &format!("Slack message in {ch}"),
    )
    .await
    {
        Ok(a) if a.out().is_some() => true,
        Ok(a) => {
            eprintln!("competitor alert slack {company} {}", a.why());
            false
        }
        Err(e) => {
            eprintln!("competitor alert slack {company} {e}");
            false
        }
    }
}

/// The schedule's run: every switched-on competitor, then one Slack message with what changed.
pub async fn run_watch(
    c: &Comp,
    company: &str,
    user: Option<&str>,
    force: bool,
    domains: Option<&[String]>,
) -> Result<Value, String> {
    let list: Vec<String> = watched(c, company)
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|d| domains.is_none_or(|l| l.contains(d)))
        .collect();
    if list.is_empty() {
        return Ok(
            json!({ "status": "nothing", "note": "No competitors with Daily alerts on", "results": [] }),
        );
    }
    let mut results = vec![];
    for d in &list {
        let r = check_one(c, company, d, user, force).await.unwrap_or_else(
            |e| json!({ "domain": d, "status": "failed", "found": [], "usd": 0, "note": e }),
        );
        results.push(r);
    }
    let changes: Vec<(String, &Value)> = results
        .iter()
        .flat_map(|r| {
            r["found"]
                .as_array()
                .into_iter()
                .flatten()
                .map(move |f| (super::net::js_str(&r["domain"]), f))
        })
        .collect();
    if !changes.is_empty() {
        let mut lines = vec![format!("*Competitor changes* · {}", changes.len())];
        for (d, f) in changes.iter().take(15) {
            let s = |k: &str| f[k].as_str().unwrap_or("");
            let extra = if !s("before").is_empty() && !s("after").is_empty() && s("kind") == "home"
            {
                format!(
                    " (“{}” → “{}”)",
                    slice16(s("before"), 80),
                    slice16(s("after"), 80)
                )
            } else {
                String::new()
            };
            lines.push(format!("• {d}: {}{extra}", s("text")));
        }
        if changes.len() > 15 {
            lines.push(format!("… and {} more", changes.len() - 15));
        }
        lines.push(format!("See them: {}/watch", c.app_url));
        slack(c, company, &lines.join("\n")).await;
    }
    let ran: Vec<&Value> = results
        .iter()
        .filter(|r| r["status"] != "nothing")
        .collect();
    if ran.is_empty() {
        let note = results
            .first()
            .map_or(json!("Nothing to check"), |r| r["note"].clone());
        return Ok(json!({ "status": "nothing", "note": note, "results": results }));
    }
    let done = ran.iter().filter(|r| r["status"] == "done").count();
    if done == 0 {
        return Ok(
            json!({ "status": "failed", "note": "Couldn't read their sites", "results": results }),
        );
    }
    let n = changes.len();
    let note = format!(
        "{done} competitor{} checked · {}",
        if done == 1 { "" } else { "s" },
        if n > 0 {
            format!("{n} change{}", if n == 1 { "" } else { "s" })
        } else {
            "no changes".into()
        }
    );
    Ok(json!({ "status": "done", "note": note, "results": results }))
}

/// Turn a competitor's website-change checks on or off; returns whether the schedule is on. The schedule is never
/// switched on from here (that's Schedules, where its cost shows).
pub async fn set_alerts(c: &Comp, company: &str, domain: &str, on: bool) -> Result<bool, String> {
    let d = host_of(domain);
    if d.is_empty() {
        return Err("Pick a competitor".into());
    }
    let e = |e: sqlx::Error| e.to_string();
    sqlx::query("insert into competitor_watch (company_id, domain, alerts) values ($1, $2, $3) on conflict (company_id, domain) do update set alerts = $3, updated_at = now()")
        .bind(company)
        .bind(&d)
        .bind(on)
        .execute(&c.db)
        .await
        .map_err(e)?;
    if !on {
        let en: Option<bool> =
            sqlx::query_scalar("select enabled from schedules where company_id = $1 and key = $2")
                .bind(company)
                .bind(SCHEDULE_KEY)
                .fetch_optional(&c.db)
                .await
                .map_err(e)?;
        return Ok(en.unwrap_or(false));
    }
    let tz = super::sched::ensure_all(&c.db, company).await.map_err(e)?;
    let card = super::sched::card(&c.db, company, SCHEDULE_KEY, &tz)
        .await
        .map_err(e)?;
    Ok(card.is_some_and(|x| x["enabled"] == true))
}

/// Credits for one competitor, one check (the real cost seen lately, else the price list's guess), at least 1.
pub async fn per_check_credits(c: &Comp) -> Result<f64, String> {
    let (_, cr) = super::sched::estimate_for(&c.db, c.credits, ACTION, 1.0).await?;
    Ok(cr.max(1.0))
}
