//! Live intent checks; failed sources contribute cost but no findings.
use crate::{
    OpResult, Result,
    live::{co, host, rows},
    text,
};
use chrono::{DateTime, Utc};
use gtm_providers::{Attempts, CallOptions, Providers};
use reqwest::Method;
use serde_json::{Value, json};
fn s(v: &Value) -> String {
    if v.is_null() { String::new() } else { text(v) }
}
fn cut(v: &Value, n: usize) -> String {
    s(v).chars().take(n).collect()
}
async fn call(
    p: &Providers,
    ep: &str,
    b: Value,
    method: Method,
    o: &CallOptions,
    tag: &str,
    now: DateTime<Utc>,
) -> Result<(Value, f64)> {
    let mut opts = CallOptions::new(
        &o.workspace_id,
        format!("{}:{tag}", o.idempotency_key)
            .chars()
            .take(250)
            .collect::<String>(),
    );
    opts.method = method;
    opts.max_cost_usd = o.max_cost_usd;
    let r = p
        .call(
            ep,
            &b,
            &opts,
            &mut Attempts::default(),
            now.timestamp_millis(),
        )
        .await
        .map_err(|e| crate::bad(e.to_string()))?;
    Ok((
        if (200..300).contains(&r.status) && !r.treg_error && !r.pending {
            r.body
        } else {
            Value::Null
        },
        r.cost_usd,
    ))
}
fn found_word(t: &str, words: &[Value]) -> Option<String> {
    words
        .iter()
        .map(s)
        .find(|w| !w.is_empty() && t.to_lowercase().contains(&w.to_lowercase()))
}
fn around(t: &str, w: &str, n: usize) -> String {
    let chars = t.chars().collect::<Vec<_>>();
    let pos = t
        .to_lowercase()
        .find(&w.to_lowercase())
        .map(|b| t[..b].chars().count());
    let Some(pos) = pos else {
        return chars.into_iter().take(n * 2).collect();
    };
    let start = pos.saturating_sub(n);
    let end = (pos + w.chars().count() + n).min(chars.len());
    format!(
        "{}{}…",
        if pos > n { "…" } else { "" },
        chars[start..end]
            .iter()
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    )
}
fn shape(found: Vec<Value>, noun: &str) -> Value {
    let summary = found
        .first()
        .map(|f| {
            format!(
                "{}{}",
                cut(&f["text"], 140),
                if found.len() > 1 {
                    format!(" (+{} more)", found.len() - 1)
                } else {
                    String::new()
                }
            )
        })
        .unwrap_or_else(|| format!("No {noun}"));
    json!({"fired":!found.is_empty(),"found":found.into_iter().take(8).collect::<Vec<_>>(),"summary":summary})
}
pub async fn operation(
    p: &Providers,
    id: &str,
    i: &Value,
    mut o: CallOptions,
    now: DateTime<Utc>,
) -> Result<OpResult> {
    o.strict = false;
    let dom = host(&i["domain"]);
    let words = rows(&i["words"]);
    let mut found = vec![];
    let mut cost = 0.;
    let (data, provider) = match id {
        "signal.ads" => {
            if dom.is_empty() {
                return Ok(OpResult::new("miss", None, 0., ""));
            }
            let (g, gc) = call(
                p,
                "adyntel.google.ads.transparency",
                json!({"company_domain":dom}),
                Method::POST,
                &o,
                "g",
                now,
            )
            .await?;
            let (l, lc) = call(
                p,
                "adyntel.linkedin.search.ads.company",
                json!({"company_domain":dom}),
                Method::POST,
                &o,
                "l",
                now,
            )
            .await?;
            cost = gc + lc;
            let g = g["total_ad_count"]
                .as_f64()
                .unwrap_or(rows(&g["ads"]).len() as f64);
            let l = l["total_ads"]
                .as_f64()
                .unwrap_or(rows(&l["ads"]).len() as f64);
            (
                json!({"google":g,"linkedin":l,"total":g+l,"fired":g+l>=i["min"].as_f64().unwrap_or(10.).max(1.),"summary":format!("{} ads running",g+l)}),
                "adyntel",
            )
        }
        "signal.traffic" => {
            if dom.is_empty() {
                return Ok(OpResult::new("miss", None, 0., ""));
            }
            let (b,c)=call(p,"spyfu.google.domain.overview",json!({"domain":dom,"countryCode":i["country"].as_str().filter(|s|!s.is_empty()).unwrap_or("US").to_uppercase().chars().take(2).collect::<String>(),"pastNMonths":3}),Method::GET,&o,"t",now).await?;
            cost = c;
            let mut a = rows(co(&b, &["/results", "/data"]));
            if a.len() < 2 {
                return Ok(OpResult::new("miss", None, cost, "spyfu"));
            }
            a.sort_by_key(|r| {
                r["searchYear"].as_i64().unwrap_or(0) * 12 + r["searchMonth"].as_i64().unwrap_or(0)
            });
            let first = a[0]["monthlyOrganicClicks"].as_f64().unwrap_or(0.);
            let last = a[a.len() - 1]["monthlyOrganicClicks"]
                .as_f64()
                .unwrap_or(0.);
            let pct = if first != 0. {
                ((last - first) / first * 100.).round()
            } else {
                0.
            };
            (
                json!({"first":first,"last":last,"change_pct":pct,"fired":pct.abs()>=i["change"].as_f64().unwrap_or(30.).max(5.),"summary":format!("{}{pct}% in 3 months",if pct>0.{"+"}else{""})}),
                "spyfu",
            )
        }
        "signal.sec" => {
            if dom.is_empty() {
                return Ok(OpResult::new("miss", None, 0., ""));
            }
            let (b, c) = call(
                p,
                "predictleads.companies.sec_filings",
                json!({"company_id_or_domain":dom,"form_types":"10-K,10-Q,8-K","limit":3}),
                Method::GET,
                &o,
                "sec",
                now,
            )
            .await?;
            cost = c;
            let a = rows(&b["data"]);
            if a.is_empty() {
                (
                    json!({"fired":false,"found":[],"summary":"Not US-listed (no SEC filings)"}),
                    "predictleads",
                )
            } else {
                for f in a {
                    let t = s(&f["attributes"]["document"]);
                    if let Some(w) = found_word(&t, &words) {
                        found.push(json!({"where":f["attributes"]["form_type"].as_str().unwrap_or("Filing"),"text":around(&t,&w,140),"url":f["attributes"]["source_url"],"date":f["attributes"]["filed_at"]}));
                    }
                }
                (shape(found, "filing mention"), "predictleads")
            }
        }
        "signal.complaints" => {
            let company = s(&i["company"]).trim().to_owned();
            if company.is_empty() || s(&i["competitor"]).trim().is_empty() {
                return Ok(OpResult::new("miss", None, 0., ""));
            }
            let (b, c) = call(
                p,
                "harvestapi.linkedin.post.search",
                json!({"search":i["competitor"],"scrapePostedLimit":"3months","sortBy":"date"}),
                Method::GET,
                &o,
                "posts",
                now,
            )
            .await?;
            cost = c;
            let first = company
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_lowercase();
            for p in rows(&b["elements"]) {
                let t = s(&p["content"]);
                if !s(&p["author"]["info"]).to_lowercase().contains(&first)
                    || (!words.is_empty() && found_word(&t, &words).is_none())
                {
                    continue;
                }
                found.push(json!({"where":"LinkedIn","text":format!("{} ({}): \"{}\"",p["author"]["name"].as_str().unwrap_or("Someone"),cut(&p["author"]["info"],60),t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(160).collect::<String>()),"url":p["linkedinUrl"],"date":cut(&p["postedAt"]["date"],10)}));
            }
            (shape(found, "post"), "harvestapi")
        }
        "signal.words" => {
            let name = s(&i["company"]).trim().to_owned();
            let name = if name.is_empty() { dom.clone() } else { name };
            if dom.is_empty() && name.is_empty() {
                return Ok(OpResult::new("miss", None, 0., ""));
            }
            for wh in ["jobs", "news", "web", "site"] {
                if !rows(&i["where"]).iter().any(|v| v == wh) {
                    continue;
                }
                let wh = wh.to_owned();
                let (ep, body, method) = match wh.as_str() {
                    "jobs" => (
                        "treg.companies.jobs.search",
                        if dom.is_empty() {
                            json!({"name":name,"limit":25})
                        } else {
                            json!({"domain":dom,"limit":25})
                        },
                        Method::POST,
                    ),
                    "news" if !dom.is_empty() => {
                        ("treg.companies.news", json!({"domain":dom}), Method::GET)
                    }
                    "web" => (
                        "treg.web.search",
                        json!({"query":format!("\"{name}\" {}",words.iter().map(|w|{let w=s(w);if w.contains(' '){format!("\"{w}\"")}else{w}}).collect::<Vec<_>>().join(" OR ")),"limit":8}),
                        Method::POST,
                    ),
                    "site" if !dom.is_empty() => (
                        "treg.web.extract",
                        json!({"url":format!("https://{dom}")}),
                        Method::POST,
                    ),
                    _ => continue,
                };
                let (b, c) = call(p, ep, body, method, &o, &wh, now).await?;
                cost += c;
                if wh == "site" {
                    let a = rows(co(&b, &["/output/pages", "/pages"]));
                    let pg = a.first().unwrap_or_else(|| b.get("output").unwrap_or(&b));
                    let t = s(co(pg, &["/markdown", "/text", "/content"]));
                    if let Some(w) = found_word(&t, &words) {
                        found.push(json!({"where":"site","text":format!("Their site: {}",around(&t,&w,80)),"url":format!("https://{dom}")}));
                    }
                    continue;
                }
                let a = rows(co(
                    &b,
                    match wh.as_str() {
                        "jobs" => &["/output/jobs", "/jobs"],
                        "news" => &["/items", "/news", "/output/news", "/data"],
                        _ => &["/output/results", "/results", "/organic"],
                    },
                ));
                for x in a {
                    let title = s(co(&x, &["/title", "/job_title"]));
                    let t = format!(
                        "{title} {}",
                        s(co(
                            &x,
                            match wh.as_str() {
                                "jobs" => &["/description", "/description_text"],
                                "news" => &["/summary", "/attributes/summary"],
                                _ => &["/snippet", "/description"],
                            }
                        ))
                    );
                    if let Some(w) = found_word(&t, &words) {
                        if wh == "web"
                            && !t
                                .to_lowercase()
                                .contains(name.to_lowercase().split(' ').next().unwrap_or(""))
                        {
                            continue;
                        }
                        let mut f = json!({"where":wh,"text":if wh=="jobs"{format!("Job post: {title} · {}",around(&t,&w,60))}else{around(&t,&w,80)},"url":co(&x,&["/url","/job_url","/link"])});
                        if wh != "web" {
                            f["date"] = json!(cut(
                                co(
                                    &x,
                                    &[
                                        "/date_posted",
                                        "/posted_at",
                                        "/date",
                                        "/published_at",
                                        "/attributes/found_at"
                                    ]
                                ),
                                10
                            ));
                        }
                        found.push(f);
                    }
                }
            }
            (shape(found, "mention"), "treg")
        }
        _ => return Ok(OpResult::error(format!("Unknown live signal {id}"))),
    };
    Ok(OpResult::new("hit", Some(data), cost, provider))
}
