//! Competitors' LinkedIn pages (Node `pipeline/social/linkedin-research.ts`): for the company and each tracked
//! competitor, find its LinkedIn page from its domain, read its last ~10 posts and keep a monthly snapshot (followers,
//! cadence, engagement, formats, best posts). Cost logged at real cost ("social.competitor_research").
//!
//! Not ported: `writeReads` (LinkedIn's read and the CMO review written on the AI after a run): Ask reads aren't on
//! Rust yet, so it does nothing here.

use super::net::{
    Comp, DataCall, competitors_on, host_of, iso, js_str, period, prev_period, today,
};
use super::search_research::{
    coalesce, credits_of, end_progress, hid, js_round, live_companies, n, start_progress, step_done,
};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

#[derive(Debug, Clone, Default)]
pub struct LiOpts {
    pub why: String,
    pub user_id: Option<String>,
    pub force: bool,
    pub only_new: bool,
    pub domains: Option<Vec<String>>,
}

/// Node `clip`: the first `n` characters (never half a character).
pub fn clip(t: &str, n: usize) -> String {
    t.chars().take(n).collect()
}

/// Node `num` here: a finite number, else the first number in its text (commas dropped); None when there is none.
fn num(v: &Value) -> Option<f64> {
    if let Value::Number(x) = v
        && let Some(f) = x.as_f64().filter(|f| f.is_finite())
    {
        return Some(f);
    }
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\d+(\.\d+)?").expect("valid pattern"));
    let s = match v {
        Value::Null => String::new(),
        v => js_str(v),
    }
    .replace(',', "");
    RE.find(&s).and_then(|m| m.as_str().parse().ok())
}

struct Got {
    ok: bool,
    body: Value,
    usd: f64,
}
async fn call(c: &Comp, company: &str, endpoint: &str, body: Value, key: &str, max: f64) -> Got {
    match c
        .net()
        .data(DataCall::post(
            endpoint,
            body,
            company,
            format!("li:{}", hid(key)),
            max,
        ))
        .await
    {
        Ok(r) => Got {
            ok: (200..300).contains(&r.status) && !r.treg_error && !r.pending,
            body: r.body,
            usd: r.cost_usd,
        },
        Err(_) => Got {
            ok: false,
            body: Value::Null,
            usd: 0.,
        },
    }
}

static COMPANY_PAGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"linkedin\.com/company/").expect("valid pattern"));

/// Node `pageFor`: the LinkedIn company page for a domain (own page entered, the pasted one, the last known, else
/// the company lookup) and what finding it cost.
pub async fn page_for(
    c: &Comp,
    company: &str,
    domain: &str,
    mine: bool,
) -> Result<(Option<String>, f64), sqlx::Error> {
    let strip = |u: &str| u.strip_suffix('/').unwrap_or(u).to_owned();
    if mine {
        let own: Option<Option<String>> = sqlx::query_scalar(
            "select doc->'context'->>'linkedinPage' from company_state where company_id = $1 and key = 'search'",
        )
        .bind(company)
        .fetch_optional(&c.db)
        .await?;
        if let Some(u) = own.flatten().filter(|u| COMPANY_PAGE.is_match(u)) {
            return Ok((Some(strip(&u)), 0.));
        }
    }
    // The page the person pasted in What to track wins over the lookup.
    let set: Option<Option<String>> = sqlx::query_scalar(
        "select sources->'linkedin'->>'url' from competitor_watch where company_id = $1 and domain = $2",
    )
    .bind(company)
    .bind(domain)
    .fetch_optional(&c.db)
    .await
    .unwrap_or(None);
    if let Some(u) = set.flatten().filter(|u| COMPANY_PAGE.is_match(u)) {
        return Ok((Some(strip(&u)), 0.));
    }
    let known: Option<String> = sqlx::query_scalar(
        "select page_url from linkedin_snapshots where company_id = $1 and domain = $2 and page_url is not null order by period desc limit 1",
    )
    .bind(company)
    .bind(domain)
    .fetch_optional(&c.db)
    .await?;
    if let Some(u) = known.filter(|u| !u.is_empty()) {
        return Ok((Some(u), 0.));
    }
    let r = call(
        c,
        company,
        "treg.companies.search",
        json!({ "domain": domain, "limit": 1 }),
        &format!("co:{domain}"),
        0.02,
    )
    .await;
    let s = if r.body.is_null() {
        "{}".to_owned()
    } else {
        serde_json::to_string(&r.body).unwrap_or_default()
    };
    static RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"https?://(?:[a-z]+\.)?linkedin\.com/company/[A-Za-z0-9_%.-]+")
            .expect("valid pattern")
    });
    Ok((RE.find(&s).map(|m| strip(m.as_str())), r.usd))
}

/// Node `findLinkedInPage`: a competitor's LinkedIn company page before it's tracked. Free for Add competitor;
/// otherwise one LinkedIn read, settled at the real cost (refunded when nothing was found for free).
pub async fn find_linkedin_page(
    c: &Comp,
    company: &str,
    domain: &str,
    user: &str,
    free: bool,
) -> Option<String> {
    if free {
        return page_for(c, company, domain, false)
            .await
            .ok()
            .and_then(|r| r.0);
    }
    let hold = c
        .reserve(
            company,
            user,
            "social",
            "social.competitor_research",
            1.,
            &format!("page:{domain}"),
            "asked",
        )
        .await
        .ok()?;
    let (url, usd) = page_for(c, company, domain, false)
        .await
        .unwrap_or((None, 0.));
    if usd > 0. || url.is_some() {
        let _ = c.settle(&hold, usd, None, None).await;
    } else {
        c.refund(&hold).await;
    }
    url
}

fn format_of(p: &Value) -> &'static str {
    if super::net::truthy(&p["postVideo"]) {
        return "video";
    }
    let ca = serde_json::to_string(coalesce(&[&p["contentAttributes"], &json!({})]))
        .unwrap_or_default()
        .to_lowercase();
    if ca.contains("document") || ca.contains("carousel") || ca.contains("pdf") {
        return "document";
    }
    if ca.contains("poll") {
        return "poll";
    }
    if p["postImages"].as_array().is_some_and(|a| !a.is_empty()) {
        return "image";
    }
    "text"
}

/// JavaScript `Number(v)`.
fn js_number(v: &Value) -> f64 {
    match v {
        Value::Number(x) => x.as_f64().unwrap_or(f64::NAN),
        Value::String(s) if s.trim().is_empty() => 0.,
        Value::String(s) => s.trim().parse().unwrap_or(f64::NAN),
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Null => 0.,
        _ => f64::NAN,
    }
}

/// The posts and metrics from one page's items (Node `readPage` after the call). Err as Node's `toISOString` on a bad
/// post time ("Invalid time value").
pub fn page_metrics(items: &[Value]) -> Result<(Vec<Value>, Value), String> {
    let mut posts = vec![];
    let mut times = vec![];
    let mut eng = vec![];
    let mut formats = Map::new();
    for p in items {
        let text = clip(
            &match &p["text"] {
                Value::Null => String::new(),
                v => js_str(v),
            },
            600,
        );
        let url = match coalesce(&[&p["shareUrl"], &p["url"]]) {
            Value::Null => String::new(),
            v => js_str(v),
        };
        let at = if super::net::truthy(&p["createdUtc"]) {
            let ms = (js_number(&p["createdUtc"]) * 1000.).trunc();
            let t = ms
                .is_finite()
                .then(|| chrono::DateTime::from_timestamp_millis(ms as i64))
                .flatten()
                .ok_or("Invalid time value")?;
            times.push(t.timestamp_millis());
            iso(t)
        } else {
            String::new()
        };
        let format = format_of(p);
        let likes = num(&p["engagement"]["likes"]).unwrap_or(0.);
        let comments = num(&p["engagement"]["comments"]).unwrap_or(0.);
        let shares = num(&p["engagement"]["shares"]).unwrap_or(0.);
        eng.push(likes + comments + shares);
        let k = formats.get(format).and_then(Value::as_i64).unwrap_or(0);
        formats.insert(format.into(), json!(k + 1));
        posts.push(json!({ "text": text, "url": url, "at": at, "format": format, "likes": n(likes), "comments": n(comments), "shares": n(shares) }));
    }
    let followers = items.first().and_then(|i| num(&i["author"]["followers"]));
    times.retain(|t| *t > 0);
    times.sort();
    let days = (times.len() > 1).then(|| (times[times.len() - 1] - times[0]) as f64 / 864e5);
    let avg = (!eng.is_empty())
        .then(|| js_round(eng.iter().fold(0., |a, b| a + b) / eng.len() as f64 * 10.) / 10.);
    let per_week = days
        .filter(|d| *d > 0.)
        .map(|d| js_round((posts.len() as f64 - 1.) / d * 7. * 10.) / 10.);
    let eng_per_1k = match (avg, followers) {
        (Some(a), Some(f)) if f != 0. => Some(js_round(a / f * 1000. * 100.) / 100.),
        _ => None,
    };
    let o = |v: Option<f64>| v.map_or(Value::Null, n);
    let metrics = json!({ "followers": o(followers), "posts": posts.len(), "perWeek": o(per_week), "avgEng": o(avg), "engPer1k": o(eng_per_1k), "formats": formats });
    Ok((posts, metrics))
}

/// Node `readPage`: one page's recent posts and the numbers from them: (ok, usd, posts, metrics).
async fn read_page(
    c: &Comp,
    company: &str,
    url: &str,
    day: &str,
) -> Result<(bool, f64, Vec<Value>, Value), String> {
    let r = call(
        c,
        company,
        "anyapi.linkedin.company_posts",
        json!({ "url": url }),
        &format!("posts:{url}:{day}"),
        0.03,
    )
    .await;
    let empty = json!([]);
    let items = coalesce(&[
        &r.body["output"]["data"]["items"],
        &r.body["data"]["items"],
        &empty,
    ]);
    let Some(items) = items.as_array().filter(|_| r.ok) else {
        return Ok((false, r.usd, vec![], Value::Null));
    };
    let (posts, metrics) = page_metrics(items)?;
    Ok((true, r.usd, posts, metrics))
}

fn result(status: &str, pages: usize, credits: f64, usd: f64, note: &str) -> Value {
    json!({ "status": status, "pages": pages, "credits": n(credits), "usd": n(usd), "note": note })
}

/// Node `runLinkedInResearch`: `{ status, pages, credits, usd, note }`. Without `force`, only sites not read this month
/// (onlyNew: or last).
pub async fn run_linkedin_research(c: &Comp, company: &str, o: LiOpts) -> Result<Value, String> {
    let e = |e: sqlx::Error| e.to_string();
    let doc = c
        .search_doc(company)
        .await
        .map_err(e)?
        .unwrap_or(Value::Null);
    let site = host_of(&match &doc["context"]["site"] {
        Value::Null => String::new(),
        v => js_str(v),
    });
    if site.is_empty() {
        return Ok(result("nothing", 0, 0., 0., ""));
    }
    // LinkedIn page switched off in What to track: left out.
    let off: Vec<String> = sqlx::query_scalar(
        "select domain from competitor_watch where company_id = $1 and not track_linkedin",
    )
    .bind(company)
    .fetch_all(&c.db)
    .await
    .unwrap_or_default();
    let rivals: Vec<String> = competitors_on(&doc)
        .into_iter()
        .filter(|d| !d.is_empty() && *d != site && !off.contains(d))
        .collect();
    let mut want: Vec<String> = match o.domains.as_ref().filter(|d| !d.is_empty()) {
        Some(d) => d.iter().map(|x| host_of(x)).collect(),
        None => std::iter::once(site.clone()).chain(rivals).collect(),
    };
    let per = period();
    if !o.force {
        let periods = if o.only_new {
            vec![per.clone(), prev_period(&per)]
        } else {
            vec![per.clone()]
        };
        let have: Vec<String> = sqlx::query_scalar("select domain from linkedin_snapshots where company_id = $1 and period = any($2::text[])")
            .bind(company)
            .bind(&periods)
            .fetch_all(&c.db)
            .await
            .map_err(e)?;
        want.retain(|d| !have.contains(d));
    }
    if want.is_empty() {
        return Ok(result("nothing", 0, 0., 0., ""));
    }
    let user = o
        .user_id
        .clone()
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| "system".into());
    let hold = c
        .reserve(
            company,
            &user,
            "social",
            "social.competitor_research",
            want.len() as f64,
            &format!("linkedin:{per}:{}", o.why),
            &o.why,
        )
        .await
        .map_err(|e| e.to_string())?;
    let labels: Vec<String> = want.iter().map(|d| format!("{d} · LinkedIn")).collect();
    start_progress(&c.db, company, "linkedin", &labels).await;
    let (mut usd, done, found, posts) = match read_all(c, company, &o, &want, &site, &per).await {
        Ok(x) => x,
        Err(err) => {
            c.refund(&hold).await;
            end_progress(&c.db, company, "linkedin", "failed").await;
            return Err(err);
        }
    };
    usd = (usd * 1e6).round() / 1e6;
    // Found nothing (no pages, or every call failed): nothing is charged.
    if found == 0 {
        c.refund(&hold).await;
        end_progress(&c.db, company, "linkedin", "failed").await;
        return Ok(result("failed", 0, 0., usd, ""));
    }
    end_progress(&c.db, company, "linkedin", "done").await;
    let note = format!(
        "{found} of {done} LinkedIn page{} found · {posts} posts read",
        if done == 1 { "" } else { "s" }
    );
    c.settle(&hold, usd, (usd <= 0.).then_some(0.), Some(&note))
        .await
        .map_err(|e| e.to_string())?;
    let credits = credits_of(&c.db, &hold).await;
    Ok(result("done", done, credits, usd, &note))
}

async fn read_all(
    c: &Comp,
    company: &str,
    o: &LiOpts,
    want: &[String],
    site: &str,
    per: &str,
) -> Result<(f64, usize, usize, usize), String> {
    let e = |e: sqlx::Error| e.to_string();
    let (mut usd, mut done, mut found, mut posts) = (0., 0usize, 0usize, 0usize);
    let day = today();
    for (i, domain) in want.iter().enumerate() {
        let (url, pu) = page_for(c, company, domain, domain == site)
            .await
            .map_err(e)?;
        usd += pu;
        let mut metrics = json!({ "followers": null, "posts": 0, "perWeek": null, "avgEng": null, "engPer1k": null, "formats": {} });
        let mut list: Vec<Value> = vec![];
        let mut cost = pu;
        if let Some(u) = &url {
            let (ok, ru, p, m) = read_page(c, company, u, &day).await?;
            usd += ru;
            cost += ru;
            if ok {
                metrics = m;
                list = p;
                found += 1;
                posts += list.len();
            }
        }
        sqlx::query(
            "insert into linkedin_snapshots (company_id, domain, period, mine, page_url, metrics, posts, cost_usd, why, at) values ($1,$2,$3,$4,$5,$6::jsonb,$7::jsonb,$8,$9,now())
               on conflict (company_id, domain, period) do update set mine = excluded.mine, page_url = excluded.page_url, metrics = excluded.metrics, posts = excluded.posts,
                 cost_usd = linkedin_snapshots.cost_usd + excluded.cost_usd, why = excluded.why, at = now()",
        )
        .bind(company)
        .bind(domain)
        .bind(per)
        .bind(domain == site)
        .bind(&url)
        .bind(&metrics)
        .bind(Value::Array(list))
        .bind(cost)
        .bind(&o.why)
        .execute(&c.db)
        .await
        .map_err(e)?;
        done += 1;
        step_done(&c.db, company, "linkedin", i).await;
    }
    Ok((usd, done, found, posts))
}

/// Node `liSnapshots`: this month's LinkedIn snapshots (or the latest month), plus last month's for change.
pub async fn li_snapshots(c: &Comp, company: &str) -> Result<Value, sqlx::Error> {
    let latest: Option<String> =
        sqlx::query_scalar("select max(period) from linkedin_snapshots where company_id = $1")
            .bind(company)
            .fetch_one(&c.db)
            .await?;
    let Some(latest) = latest else {
        return Ok(json!({ "period": null, "rows": [], "prev": [] }));
    };
    let all: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(t) from (select domain, mine, page_url, metrics, posts, period, to_char(at, 'YYYY-MM-DD') as at
           from linkedin_snapshots where company_id = $1 and period in ($2, $3)) t",
    )
    .bind(company)
    .bind(&latest)
    .bind(prev_period(&latest))
    .fetch_all(&c.db)
    .await?;
    let (rows, prev): (Vec<Value>, Vec<Value>) =
        all.into_iter().partition(|x| x["period"] == json!(latest));
    Ok(json!({ "period": latest, "rows": rows, "prev": prev }))
}

/// Node `tickLinkedInResearch(kind)`: alongside the competitor research ticks.
pub async fn tick_linkedin_research(c: &Comp, kind: &str) -> Result<Vec<Value>, String> {
    use chrono::Datelike;
    tick_linkedin_research_on(c, kind, chrono::Utc::now().day()).await
}
/// The tick with today's day of the month given (tests).
pub async fn tick_linkedin_research_on(
    c: &Comp,
    kind: &str,
    day_of_month: u32,
) -> Result<Vec<Value>, String> {
    if kind == "monthly" && day_of_month > 7 {
        return Ok(vec![]);
    }
    let mut out = vec![];
    for id in live_companies(&c.db).await.map_err(|e| e.to_string())? {
        // Only companies whose own data is connected (one company's key never runs another's research).
        if !c.net().data_connected(&id) {
            continue;
        }
        let o = LiOpts {
            why: if kind == "monthly" {
                "monthly"
            } else {
                "setup"
            }
            .into(),
            only_new: kind == "fill",
            ..Default::default()
        };
        match run_linkedin_research(c, &id, o).await {
            Ok(r) => {
                if r["status"] == "done" || kind == "monthly" {
                    write_reads(c, &id, None).await;
                }
                out.push(r);
            }
            Err(e) => eprintln!("linkedin research {id}: {e}"),
        }
    }
    Ok(out)
}

/// Node `writeReads`: LinkedIn's read and the CMO review, on the company's AI (`crate::ask`).
pub async fn write_reads(c: &Comp, company: &str, user: Option<&str>) {
    crate::ask::write_reads(c, company, user).await
}
