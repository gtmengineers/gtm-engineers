//! Screenshots of the pages competitors' ads send people to (Node `pipeline/competitors/landing.ts`), for "before and
//! after" on Competitor research › Landing pages. One screenshot through the data provider, the picture stored once per
//! fingerprint (`market-landing/<sha>.<ext>`), one `wh.fct_landing_snapshot` row per look. A page looked at in the
//! last 6 days isn't looked at again for anyone.

use super::net::{Comp, DataCall, js_str};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::HashSet;

pub struct Shot {
    pub bytes: Vec<u8>,
    pub kind: &'static str,
    pub usd: f64,
    pub call_id: Option<String>,
}

/// One screenshot (Node `shotIo.shoot`); None when the provider or the picture link fails.
pub async fn shoot(c: &Comp, company: &str, url: &str) -> Option<Shot> {
    let key: String = format!("lshot:{url}:{}", super::net::today())
        .chars()
        .take(250)
        .collect();
    let r = c
        .net()
        .data(
            DataCall::post(
                "anyapi.web.screenshot",
                json!({ "url": url }),
                company,
                key,
                0.02,
            )
            .timeout(90_000),
        )
        .await
        .ok()?;
    let items = r.body["output"]["data"]["items"]
        .as_array()
        .or(r.body["data"]["items"].as_array())
        .cloned()
        .unwrap_or_default();
    let i0 = items.first().cloned().unwrap_or(Value::Null);
    let img = js_str(super::ads::or(
        &i0["image"],
        super::ads::or(&i0["screenshot"], &json!("")),
    ));
    if r.status >= 300 || r.treg_error || !img.starts_with("https://") {
        return None;
    }
    let got = c.net().fetch(&img, "*/*", 30_000).await?;
    if !got.ok() || got.body.len() < 200 || got.body.len() > 12_000_000 {
        return None;
    }
    let (_, kind) = gtm_files::sniff_image(&got.body)?;
    Some(Shot {
        bytes: got.body,
        kind,
        usd: r.cost_usd,
        call_id: r.call_id,
    })
}

/// Looks at one page now and stores what it shows: (ok, changed, usd).
pub async fn shoot_page(
    c: &Comp,
    company: &str,
    url: &str,
    domain: &str,
) -> Result<(bool, bool, f64), String> {
    let Some(got) = shoot(c, company, url).await else {
        return Ok((false, false, 0.0));
    };
    let e = |e: sqlx::Error| e.to_string();
    let sha = hex::encode(Sha256::digest(&got.bytes));
    let ext = match got.kind {
        "image/jpeg" => "jpg",
        "image/webp" => "webp",
        _ => "png",
    };
    let key = format!("market-landing/{sha}.{ext}");
    let seen: bool = sqlx::query_scalar(
        "select exists (select 1 from wh.fct_landing_snapshot where image_sha256 = $1)",
    )
    .bind(&sha)
    .fetch_one(&c.db)
    .await
    .map_err(e)?;
    if !seen {
        c.files
            .put(&key, &got.bytes, got.kind)
            .await
            .map_err(|e| format!("{e:?}"))?;
    }
    let last: Option<String> = sqlx::query_scalar("select image_sha256 from wh.fct_landing_snapshot where url = $1 order by taken_at desc limit 1").bind(url).fetch_optional(&c.db).await.map_err(e)?;
    sqlx::query("insert into wh.fct_landing_snapshot (url, domain, image_sha256, storage_key, _call_id) values ($1, $2, $3, $4, $5) on conflict do nothing")
        .bind(url)
        .bind(domain)
        .bind(&sha)
        .bind(&key)
        .bind(&got.call_id)
        .execute(&c.db)
        .await
        .map_err(e)?;
    Ok((true, last.is_some_and(|l| l != sha), got.usd))
}

#[derive(Debug, Clone, Default)]
pub struct ShootOpts {
    pub urls: Option<Vec<String>>,
    pub limit: usize,
    pub only_new: bool,
    pub per_domain: Option<usize>,
    pub why: String,
}

/// Which pages are due a look: the ones their running ads send people to (or the ones named), not looked at in 6
/// days, most ads first; `only_new` = never looked at.
pub async fn due_pages(c: &Comp, company: &str, o: &ShootOpts) -> Result<Vec<Value>, sqlx::Error> {
    let lp = super::research::landing_pages(c, company).await?;
    let pages = lp["pages"].as_array().cloned().unwrap_or_default();
    let recent: HashSet<String> = sqlx::query_scalar::<_, String>("select distinct url from wh.fct_landing_snapshot where taken_at > now() - interval '6 days'").fetch_all(&c.db).await?.into_iter().collect();
    let urls: Vec<String> = pages.iter().map(|p| js_str(&p["url"])).collect();
    let ever: HashSet<String> = sqlx::query_scalar::<_, String>(
        "select distinct url from wh.fct_landing_snapshot where url = any($1::text[])",
    )
    .bind(&urls)
    .fetch_all(&c.db)
    .await?
    .into_iter()
    .collect();
    let mut per: Vec<(String, usize)> = vec![];
    Ok(pages
        .into_iter()
        .filter(|p| {
            let u = js_str(&p["url"]);
            (match &o.urls {
                Some(l) => l.contains(&u),
                None => p["running"].as_i64().unwrap_or(0) > 0,
            }) && !recent.contains(&u)
                && (!o.only_new || !ever.contains(&u))
        })
        .filter(|p| {
            let d = js_str(&p["domain"]);
            let i = match per.iter().position(|x| x.0 == d) {
                Some(i) => i,
                None => {
                    per.push((d, 0));
                    per.len() - 1
                }
            };
            if o.per_domain.is_some_and(|m| m > 0 && per[i].1 >= m) {
                return false;
            }
            per[i].1 += 1;
            true
        })
        .collect())
}

/// "Take screenshots": the due pages (or the ones named), at cost, one hold settled at what the looks cost.
pub async fn shoot_due(
    c: &Comp,
    company: &str,
    user: &str,
    o: &ShootOpts,
) -> Result<Value, String> {
    let mut pages = due_pages(c, company, o).await.map_err(|e| e.to_string())?;
    pages.truncate(if o.limit == 0 { 30 } else { o.limit });
    if pages.is_empty() {
        return Ok(json!({ "looked": 0, "changed": 0, "failed": 0 }));
    }
    let why = if o.why.is_empty() { "asked" } else { &o.why };
    let hold = c
        .reserve(
            company,
            user,
            "competitors",
            "competitors.landing_shot",
            pages.len() as f64,
            &format!("lshot:{}", chrono::Utc::now().timestamp_millis()),
            why,
        )
        .await
        .map_err(|e| e.to_string())?;
    let (mut usd, mut changed, mut failed) = (0.0, 0, 0);
    let run = async {
        for p in &pages {
            let (ok, ch, u) =
                shoot_page(c, company, &js_str(&p["url"]), &js_str(&p["domain"])).await?;
            usd += u;
            if !ok {
                failed += 1;
            }
            if ch {
                changed += 1;
            }
        }
        Ok::<(), String>(())
    };
    if let Err(e) = run.await {
        c.refund(&hold).await;
        return Err(e);
    }
    c.settle(&hold, usd, None, None)
        .await
        .map_err(|e| e.to_string())?;
    Ok(json!({ "looked": pages.len() - failed, "changed": changed, "failed": failed }))
}

/// Before and after: the latest look and the last different picture before it, and when it changed.
pub fn before_after(looks: &[Value]) -> Value {
    let Some(now) = looks.first() else {
        return Value::Null;
    };
    let i = looks.iter().position(|l| l["sha"] != now["sha"]);
    let before = i.map(|i| &looks[i]);
    json!({ "now": now, "before": before, "changedAt": i.map(|i| looks[i - 1]["at"].clone()), "looks": looks.len() })
}

/// The Landing pages tab: each page with its before and after, and how many are due a look.
pub async fn landing_view(c: &Comp, company: &str) -> Result<Value, sqlx::Error> {
    let mut lp = super::research::landing_pages(c, company).await?;
    let urls: Vec<String> = lp["pages"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| js_str(&p["url"]))
        .collect();
    let rows: Vec<(String, String, String, String)> = if urls.is_empty() {
        vec![]
    } else {
        sqlx::query_as(
            "select url, to_char(taken_at at time zone 'utc', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"'), storage_key, image_sha256 from wh.fct_landing_snapshot where url = any($1::text[]) order by taken_at desc",
        )
        .bind(&urls)
        .fetch_all(&c.db)
        .await?
    };
    let due = due_pages(c, company, &ShootOpts::default()).await?.len();
    let mut out = serde_json::Map::new();
    out.insert("domains".into(), lp["domains"].take());
    let pages: Vec<Value> = lp["pages"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|mut p| {
            let u = js_str(&p["url"]);
            let looks: Vec<Value> = rows
                .iter()
                .filter(|r| r.0 == u)
                .take(12)
                .map(|r| json!({ "at": r.1, "key": r.2, "sha": r.3 }))
                .collect();
            p["shots"] = before_after(&looks);
            p
        })
        .collect();
    out.insert("pages".into(), json!(pages));
    out.insert("withLanding".into(), lp["withLanding"].take());
    out.insert("due".into(), json!(due));
    Ok(Value::Object(out))
}
