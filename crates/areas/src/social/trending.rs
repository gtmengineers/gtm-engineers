//! The trending feed behind Viral posts (Node `pipeline/social/trending.ts`). Per topic: LinkedIn posts from the last
//! week and X posts from the last 2 days with real engagement. One hold per topic, settled at what both searches
//! really cost (about $0.003); refunded when neither answers. Posts are kept 30 days.

use super::{Social, iso};
use crate::toolkit::js;
use crate::write::t;
use gtm_engine::ledger::{self, Reserve};
use serde_json::{Value, json};

pub const ACTION: &str = "social.viral_search";

/// `Number.isFinite(Number(v)) ? Number(v) : 0`
fn num(v: &Value) -> f64 {
    let n = js::to_number(v);
    if n.is_finite() { n } else { 0. }
}
fn opt_str(v: &Value) -> Value {
    if v.is_null() { Value::Null } else { v.clone() }
}

/// X answers as one shape.
pub fn from_x(b: &Value, topic: &str) -> Vec<Value> {
    let rows = if !b["output"]["posts"].is_null() {
        &b["output"]["posts"]
    } else {
        &b["posts"]
    };
    rows.as_array()
        .into_iter()
        .flatten()
        .filter(|p| js::truthy(p) && !js::truthy(&p["isReply"]) && js::truthy(&p["id"]))
        .map(|p| {
            let id = js::string(&p["id"]);
            let user = &p["authorUsername"];
            let media = p["media"].as_array();
            let picture = media
                .and_then(|m| m.first())
                .filter(|m| js::truthy(m))
                .map(|m| {
                    let u = if !m["url"].is_null() { &m["url"] } else { &m["mediaUrl"] };
                    let s = t(u);
                    if s.is_empty() { Value::Null } else { json!(s) }
                })
                .unwrap_or(Value::Null);
            let kind = match media {
                Some(m) if !m.is_empty() => {
                    if m.iter().any(|x| t(&x["type"]).contains("video")) { "video" } else { "image" }
                }
                _ => "text",
            };
            json!({
                "network": "x", "id": id, "topic": topic, "author": t(&p["authorName"]),
                "handle": if js::truthy(user) { json!(js::string(user)) } else { Value::Null }, "role": null,
                "followers": if p["authorFollowers"].is_null() { Value::Null } else { js::jnum(num(&p["authorFollowers"])) },
                "text": js::slice(&t(&p["text"]), 4000),
                "url": if js::truthy(user) { format!("https://x.com/{}/status/{id}", js::string(user)) } else { format!("https://x.com/i/status/{id}") },
                "picture": picture,
                "postedAt": if js::truthy(&p["createdUtc"]) { js::iso(num(&p["createdUtc"]) * 1000.).map_or(Value::Null, Value::from) } else { Value::Null },
                "likes": js::jnum(num(&p["likeCount"])), "comments": js::jnum(num(&p["replyCount"])),
                "shares": js::jnum(num(&p["retweetCount"]) + num(&p["quoteCount"])),
                "saves": if p["bookmarkCount"].is_null() { Value::Null } else { js::jnum(num(&p["bookmarkCount"])) },
                "kind": kind,
            })
        })
        .collect()
}

/// LinkedIn answers as one shape.
pub fn from_linkedin(b: &Value, topic: &str) -> Vec<Value> {
    let rows = if !b["elements"].is_null() {
        &b["elements"]
    } else {
        &b["output"]["elements"]
    };
    rows.as_array()
        .into_iter()
        .flatten()
        .filter(|p| js::truthy(&p["id"]) && js::truthy(&p["content"]))
        .map(|p| {
            let imgs = p["postImages"].as_array();
            let picture = imgs
                .and_then(|m| m.first())
                .filter(|m| js::truthy(m))
                .map(|m| {
                    let s = t(&m["url"]);
                    if s.is_empty() { Value::Null } else { json!(s) }
                })
                .unwrap_or(Value::Null);
            let kind = match imgs {
                Some(m) if m.len() > 1 => "carousel",
                Some(m) if !m.is_empty() => "image",
                _ => "text",
            };
            json!({
                "network": "linkedin", "id": js::string(&p["id"]), "topic": topic, "author": t(&p["author"]["name"]),
                "handle": opt_str(&p["author"]["publicIdentifier"]),
                "role": if js::truthy(&p["author"]["info"]) { json!(js::slice(&js::string(&p["author"]["info"]), 120)) } else { Value::Null },
                "followers": null, "text": js::slice(&js::string(&p["content"]), 4000),
                "url": opt_str(&p["linkedinUrl"]), "picture": picture, "postedAt": opt_str(&p["postedAt"]["date"]),
                "likes": js::jnum(num(&p["engagement"]["likes"])), "comments": js::jnum(num(&p["engagement"]["comments"])),
                "shares": js::jnum(num(&p["engagement"]["shares"])), "saves": null, "kind": kind,
            })
        })
        .collect()
}

/// The company's topics: Social › topics, else the voice's pillars (10 at most, each once).
pub async fn topics_of(s: &Social, company: &str) -> Vec<String> {
    let g: Value =
        sqlx::query_scalar("select doc from company_state where company_id = $1 and key = 'gtm'")
            .bind(company)
            .fetch_optional(&s.db)
            .await
            .ok()
            .flatten()
            .unwrap_or(Value::Null);
    let list = match g["social"]["topics"].as_array() {
        Some(a) if !a.is_empty() => a.clone(),
        _ => g["social"]["voice"]["pillars"]
            .as_array()
            .cloned()
            .unwrap_or_default(),
    };
    let mut out: Vec<String> = vec![];
    for x in &list {
        let v = js::trim(&t(x)).to_owned();
        if !v.is_empty() && !out.contains(&v) {
            out.push(v);
        }
    }
    out.truncate(10);
    out
}

#[derive(Debug, Clone, PartialEq)]
pub struct RunOut {
    /// done | nothing | failed
    pub status: &'static str,
    pub note: String,
}

/// Read LinkedIn and X for each topic. One hold per topic, settled at what both searches really cost.
pub async fn run_trending(
    s: &Social,
    company: &str,
    user: Option<&str>,
    topics: Option<Vec<String>>,
    why: &str,
) -> Result<RunOut, String> {
    let mut topics = match topics.filter(|t| !t.is_empty()) {
        Some(t) => t,
        None => topics_of(s, company).await,
    };
    topics.truncate(10);
    if topics.is_empty() {
        return Ok(RunOut {
            status: "nothing",
            note: "Pick topics first".into(),
        });
    }
    let day = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let (mut done, mut n) = (0, 0);
    // Posts in the language the company writes to its buyers in.
    let lang = crate::b::write_in::get(&s.db, company)
        .await
        .map_err(|e| e.to_string())?
        .0;
    for topic in &topics {
        let hold = ledger::reserve(
            &s.db,
            Reserve {
                company,
                user: user.unwrap_or("schedule"),
                agent: "social",
                action_key: ACTION,
                units: 1.,
                reference: &format!("trend:{topic}:{day}"),
                credits: None,
                why,
            },
            s.credits,
        )
        .await
        .map_err(|e| e.to_string())?;
        let hold = hold.id.to_string();
        let key = format!("{company}:{topic}:{day}");
        let (li, x) = futures::join!(
            s.trends.search(company, "linkedin", topic, &lang, &key),
            s.trends.search(company, "x", topic, &lang, &key)
        );
        if !li.0 && !x.0 {
            let _ = ledger::refund(&s.db, &hold).await;
            continue;
        }
        ledger::settle(&s.db, &hold, li.2 + x.2, None, None, None, s.credits)
            .await
            .map_err(|e| e.to_string())?;
        for p in li.1.iter().chain(&x.1) {
            let int = |k: &str| p[k].as_f64().map(|f| f as i64);
            sqlx::query(
                "insert into social_trending (company_id, network, id, topic, author, handle, role, followers, text, url, picture, posted_at, likes, comments, shares, saves, kind, read_at)
                 values ($1::uuid,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12::timestamptz,$13,$14,$15,$16,$17, now())
                 on conflict (company_id, network, id) do update set likes = excluded.likes, comments = excluded.comments, shares = excluded.shares, saves = excluded.saves, followers = coalesce(excluded.followers, social_trending.followers), read_at = now()",
            )
            .bind(company)
            .bind(p["network"].as_str())
            .bind(p["id"].as_str())
            .bind(p["topic"].as_str())
            .bind(p["author"].as_str())
            .bind(p["handle"].as_str().map(str::to_owned).or_else(|| (!p["handle"].is_null()).then(|| js::string(&p["handle"]))))
            .bind(p["role"].as_str())
            .bind(int("followers").map(|f| f as i32))
            .bind(p["text"].as_str())
            .bind(p["url"].as_str())
            .bind(p["picture"].as_str())
            .bind(p["postedAt"].as_str())
            .bind(int("likes").unwrap_or(0) as i32)
            .bind(int("comments").unwrap_or(0) as i32)
            .bind(int("shares").unwrap_or(0) as i32)
            .bind(int("saves").map(|f| f as i32))
            .bind(p["kind"].as_str())
            .execute(&s.db)
            .await
            .map_err(|e| e.to_string())?;
            n += 1;
        }
        done += 1;
    }
    let _ = sqlx::query("delete from social_trending where company_id = $1::uuid and coalesce(posted_at, read_at) < now() - interval '30 days'")
        .bind(company)
        .execute(&s.db)
        .await;
    if done == 0 {
        return Ok(RunOut {
            status: "failed",
            note: "LinkedIn and X didn't answer".into(),
        });
    }
    Ok(RunOut {
        status: "done",
        note: format!(
            "{done} topic{} · {n} posts",
            if done == 1 { "" } else { "s" }
        ),
    })
}

/// The feed: newest reads first, each with how far it travelled.
pub async fn trending_feed(
    s: &Social,
    company: &str,
    network: Option<&str>,
) -> Result<Value, sqlx::Error> {
    let posts: Value = sqlx::query_scalar(&format!(
        "select coalesce(json_agg(json_build_object('network', network, 'id', id, 'topic', topic, 'author', author, 'handle', handle, 'role', role,
           'followers', followers, 'text', text, 'url', url, 'picture', picture, 'postedAt', {}, 'likes', likes, 'comments', comments,
           'shares', shares, 'saves', saves, 'kind', kind) order by posted_at desc nulls last), '[]'::json)
         from (select * from social_trending where company_id = $1::uuid and ($2::text is null or network = $2) order by posted_at desc nulls last limit 400) t",
        iso("posted_at")
    ))
    .bind(company)
    .bind(network)
    .fetch_one(&s.db)
    .await?;
    let last: Option<String> = sqlx::query_scalar(&format!(
        "select {} from social_trending where company_id = $1::uuid having count(*) > 0",
        iso("max(read_at)")
    ))
    .bind(company)
    .fetch_optional(&s.db)
    .await?
    .flatten();
    Ok(json!({ "readAt": last, "posts": posts }))
}
