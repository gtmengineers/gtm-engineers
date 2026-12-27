//! Talking points from the trending feed (Node `pipeline/social/talking.ts`). Per topic, the AI reads the latest posts
//! that went furthest (up to 30 from X, 20 from LinkedIn) with the talking-points skill and says what to post about
//! next. No data cost: the posts are already read.

use super::{Social, iso};
use crate::toolkit::js;
use crate::write::format::{Source, WriteIn, write_format};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};

static RUNNING: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);
fn running(key: &str) -> bool {
    RUNNING.lock().expect("running").contains(key)
}

fn eng(p: &Value) -> f64 {
    ["likes", "comments", "shares", "saves"]
        .iter()
        .map(|k| p[*k].as_f64().unwrap_or(0.))
        .sum()
}
fn score(p: &Value) -> f64 {
    match p["followers"].as_f64().filter(|f| *f != 0.) {
        Some(f) => eng(p) / f.max(500.) * 1000.,
        None => eng(p) / 5.,
    }
}
fn ms(at: &Value) -> Option<f64> {
    at.as_str().and_then(js::parse_date)
}

pub struct PointsSource {
    pub posts: Vec<Value>,
    pub text: String,
    pub x: usize,
    pub linkedin: usize,
}

/// The posts the AI reads for one topic, numbered, furthest-travelled first.
pub async fn points_source(
    s: &Social,
    company: &str,
    topic: &str,
) -> Result<PointsSource, sqlx::Error> {
    let rows: Value = sqlx::query_scalar(&format!(
        "select coalesce(json_agg(json_build_object('network', network, 'id', id, 'author', author, 'followers', followers, 'text', text,
           'url', url, 'posted_at', {}, 'likes', likes, 'comments', comments, 'shares', shares, 'saves', saves)), '[]'::json)
         from social_trending where company_id = $1::uuid and lower(topic) = lower($2) and coalesce(posted_at, read_at) > now() - interval '8 days'",
        iso("posted_at")
    ))
    .bind(company)
    .bind(topic)
    .fetch_one(&s.db)
    .await?;
    let rows = rows.as_array().cloned().unwrap_or_default();
    let now = chrono::Utc::now().timestamp_millis() as f64;
    let top = |net: &str, k: usize, days: f64| {
        let mut r: Vec<&Value> = rows
            .iter()
            .filter(|r| {
                r["network"] == net && ms(&r["posted_at"]).is_none_or(|t| t > now - days * 864e5)
            })
            .collect();
        r.sort_by(|a, b| {
            score(b)
                .partial_cmp(&score(a))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        r.truncate(k);
        r
    };
    let picked: Vec<&Value> = top("x", 30, 3.)
        .into_iter()
        .chain(top("linkedin", 20, 8.))
        .collect();
    let posts = picked
        .iter()
        .enumerate()
        .map(|(i, r)| json!({ "n": i + 1, "network": r["network"], "author": r["author"], "url": r["url"], "text": js::slice(r["text"].as_str().unwrap_or(""), 160) }))
        .collect();
    let text = picked
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let h = ms(&r["posted_at"]).map(|t| js::round((now - t) / 36e5).max(0.));
            let n = |k: &str| js::num_str(r[k].as_f64().unwrap_or(0.));
            format!(
                "[{}] {} · {}{}{} · {} likes, {} replies, {} shares{}\n{}",
                i + 1,
                if r["network"] == "x" { "X" } else { "LinkedIn" },
                r["author"].as_str().unwrap_or(""),
                r["followers"]
                    .as_f64()
                    .filter(|f| *f != 0.)
                    .map(|f| format!(" ({} followers)", js::num_str(f)))
                    .unwrap_or_default(),
                h.map(|h| format!(" · {}h ago", js::num_str(h)))
                    .unwrap_or_default(),
                n("likes"),
                n("comments"),
                n("shares"),
                r["saves"]
                    .as_f64()
                    .filter(|f| *f != 0.)
                    .map(|f| format!(", {} saves", js::num_str(f)))
                    .unwrap_or_default(),
                js::slice(r["text"].as_str().unwrap_or(""), 700)
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    let x = picked.iter().filter(|r| r["network"] == "x").count();
    Ok(PointsSource {
        linkedin: picked.len() - x,
        x,
        posts,
        text,
    })
}

/// Is their AI on it right now (here, or carried on by the worker after a restart)?
async fn busy(s: &Social, company: &str, topic: &str) -> bool {
    running(&format!("{company}:{}", topic.to_lowercase()))
        || crate::durable::busy(
            &s.db,
            "talking_points",
            company,
            "lower(input->>'topic') = lower($3)",
            topic,
        )
        .await
}

/// Start the talking points for one topic. False when there's nothing to read or it's already running. The writing
/// is a durable job (kind `talking_points`), so a restart while their AI writes doesn't lose it.
pub async fn make_points(
    s: &Social,
    company: &str,
    user: &str,
    topic: &str,
) -> Result<bool, sqlx::Error> {
    let key = format!("{company}:{}", topic.to_lowercase());
    if busy(s, company, topic).await {
        return Ok(false);
    }
    let src = points_source(s, company, topic).await?;
    if src.posts.len() < 3 {
        return Ok(false);
    }
    // Held only until the durable row exists (two clicks at once start one job).
    if !RUNNING.lock().expect("running").insert(key.clone()) {
        return Ok(false);
    }
    let r = async {
        sqlx::query(
            "insert into social_talking_points (company_id, topic, state, posts, error, made_at) values ($1::uuid, $2, 'writing', $3, null, now())
             on conflict (company_id, topic) do update set state = 'writing', error = null",
        )
        .bind(company)
        .bind(topic)
        .bind(json!(src.posts))
        .execute(&s.db)
        .await?;
        let input = json!({
            "companyId": company, "userId": user, "topic": topic,
            "title": format!("Trending posts on \"{topic}\": {} from X (last 2 days), {} from LinkedIn (last week)", src.x, src.linkedin),
            "text": src.text, "posts": src.posts,
        });
        crate::durable::start(&s.db, "talking_points", company, input, json!({}), None, points_runner(s.clone())).await
    }
    .await;
    RUNNING.lock().expect("running").remove(&key);
    r.map(|_| true)
}

/// Writes one topic's points (the worker registers it; a job started here runs the same).
pub fn points_runner(s: Social) -> crate::durable::Runner {
    crate::durable::runner(move |c: crate::durable::Ctx| {
        let s = s.clone();
        async move {
            write_points(&s, &c.owner, &c.input).await;
            Ok(None)
        }
    })
}

async fn write_points(s: &Social, company: &str, i: &Value) {
    let topic = i["topic"].as_str().unwrap_or("");
    let w = WriteIn {
        company: company.to_owned(),
        user: i["userId"].as_str().map(str::to_owned),
        format: "talking-points".into(),
        source: Source::text(
            "text",
            i["title"].as_str().map(str::to_owned),
            i["text"].as_str().unwrap_or("").to_owned(),
        ),
        ..Default::default()
    };
    match write_format(s.ai.as_ref(), &s.db, &w).await {
        Ok(r) => {
            let pts: Vec<Value> = r.out["points"]
                .as_array()
                .map(|a| a.iter().take(8).cloned().collect())
                .unwrap_or_default();
            let skip: Vec<Value> = r.out["skip"]
                .as_array()
                .map(|a| a.iter().take(3).cloned().collect())
                .unwrap_or_default();
            let _ = sqlx::query("update social_talking_points set state = 'ready', points = $3, posts = $4, made_at = now() where company_id = $1::uuid and topic = $2")
                .bind(company)
                .bind(topic)
                .bind(json!({ "points": pts, "skip": skip, "unmet": r.failed }))
                .bind(&i["posts"])
                .execute(&s.db)
                .await;
        }
        Err(e) => {
            let _ = sqlx::query("update social_talking_points set state = 'failed', error = $3 where company_id = $1::uuid and topic = $2")
                .bind(company)
                .bind(topic)
                .bind(if e.is_empty() { "Couldn't write them".to_owned() } else { e })
                .execute(&s.db)
                .await;
        }
    }
}

/// The points per topic. A row still "writing" with nothing running stopped (a restart): shown as failed.
pub async fn talking_points(s: &Social, company: &str) -> Result<Vec<Value>, sqlx::Error> {
    let mut rows = points_rows(s, company).await?;
    let mut idle = vec![];
    for r in rows.as_array().into_iter().flatten() {
        let topic = r["topic"].as_str().unwrap_or("");
        if r["state"] == "writing" && !busy(s, company, topic).await {
            idle.push(topic.to_owned());
        }
    }
    // Work saves its row, then ends: read again after seeing nothing run, or one that ended in between looks stopped.
    if !idle.is_empty() {
        rows = points_rows(s, company).await?;
    }
    let mut out = vec![];
    for r in rows.as_array().into_iter().flatten() {
        let topic = r["topic"].as_str().unwrap_or("");
        let stale = r["state"] == "writing" && idle.iter().any(|t| t == topic);
        out.push({
            let or_empty = |v: &Value| if v.is_null() { json!([]) } else { v.clone() };
            json!({
                "topic": topic, "state": if stale { json!("failed") } else { r["state"].clone() },
                "points": or_empty(&r["points"]["points"]), "skip": or_empty(&r["points"]["skip"]), "unmet": or_empty(&r["points"]["unmet"]),
                "posts": or_empty(&r["posts"]),
                "error": if stale { json!("Stopped before it finished. Try again.") } else { r["error"].clone() },
                "madeAt": r["made_at"],
            })
        });
    }
    Ok(out)
}
async fn points_rows(s: &Social, company: &str) -> Result<Value, sqlx::Error> {
    sqlx::query_scalar(&format!(
        "select coalesce(json_agg(json_build_object('topic', topic, 'state', state, 'points', points, 'posts', posts, 'error', error, 'made_at', {})), '[]'::json)
         from social_talking_points where company_id = $1::uuid",
        iso("made_at")
    ))
    .bind(company)
    .fetch_one(&s.db)
    .await
}
