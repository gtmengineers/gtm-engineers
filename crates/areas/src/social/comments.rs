//! Posts to comment on today (Node `pipeline/social/comments.ts`). The AI reads the newest LinkedIn posts on the
//! company's topics (already read for Viral posts, so no data cost) and drafts a comment for each pick. We never post
//! comments: the screen copies the draft and opens the post.

use super::{Social, iso};
use crate::toolkit::js;
use crate::write::format::{Source, WriteIn, number_of, write_format};
use serde_json::{Map, Value, json};
use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};

static RUNNING: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);
const H: f64 = 36e5;

fn hours_ago(at: &Value, now: f64) -> f64 {
    match at.as_str().and_then(js::parse_date) {
        Some(t) => ((now - t) / H).max(0.),
        None => 999.,
    }
}
fn key(a: &str) -> String {
    js::trim(a).to_lowercase()
}
fn eng(r: &Value) -> f64 {
    let n = |k: &str| r[k].as_f64().unwrap_or(0.);
    n("likes") + 3. * n("comments") + 2. * n("shares")
}

/// The posts your AI may pick from: one post per author (their best), the last 48 hours first (newest first), older
/// ones by engagement to fill the gaps; 40 at most.
pub fn choose(rows: &[Value], max: usize, now: f64) -> Vec<Value> {
    let mut best: Vec<(String, Value)> = vec![];
    for r in rows {
        let k = {
            let k = key(r["author"].as_str().unwrap_or(""));
            if k.is_empty() {
                js::string(&r["id"])
            } else {
                k
            }
        };
        let fresh = hours_ago(&r["posted_at"], now) <= 48.;
        match best.iter_mut().find(|(x, _)| *x == k) {
            None => best.push((k, r.clone())),
            Some((_, b)) => {
                let b_fresh = hours_ago(&b["posted_at"], now) <= 48.;
                if (fresh && !b_fresh) || (fresh == b_fresh && eng(r) > eng(b)) {
                    *b = r.clone();
                }
            }
        }
    }
    let all: Vec<Value> = best.into_iter().map(|(_, r)| r).collect();
    let mut fresh: Vec<Value> = all
        .iter()
        .filter(|r| hours_ago(&r["posted_at"], now) <= 48.)
        .cloned()
        .collect();
    fresh.sort_by(|a, b| {
        hours_ago(&a["posted_at"], now)
            .partial_cmp(&hours_ago(&b["posted_at"], now))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut older: Vec<Value> = all
        .into_iter()
        .filter(|r| hours_ago(&r["posted_at"], now) > 48.)
        .collect();
    older.sort_by(|a, b| {
        eng(b)
            .partial_cmp(&eng(a))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    fresh.into_iter().chain(older).take(max).collect()
}

/// The picks' posts (numbered) and the text the AI reads.
pub async fn comment_source(
    s: &Social,
    company: &str,
) -> Result<(Vec<Value>, String), sqlx::Error> {
    let rows: Value = sqlx::query_scalar(&format!(
        "select coalesce(json_agg(x), '[]'::json) from (select json_build_object('id', t.id, 'author', t.author, 'role', t.role, 'text', t.text, 'url', t.url,
           'posted_at', {}, 'likes', t.likes, 'comments', t.comments, 'shares', t.shares, 'topic', t.topic,
           'rested', (select {} from social_comment_seen c where c.company_id = t.company_id and c.action = 'commented'
              and lower(trim(c.author)) = lower(trim(t.author)) and c.at > now() - interval '7 days')) x
         from social_trending t
         where t.company_id = $1::uuid and t.network = 'linkedin' and coalesce(t.posted_at, t.read_at) > now() - interval '7 days'
           and not exists (select 1 from social_comment_seen s where s.company_id = t.company_id and s.post_id = t.id
                             and (s.action in ('commented', 'skipped') or s.shown_at < now() - interval '20 hours'))
         order by t.posted_at desc nulls last limit 400) q",
        iso("t.posted_at"),
        iso("max(c.at)")
    ))
    .bind(company)
    .fetch_one(&s.db)
    .await?;
    let now = chrono::Utc::now().timestamp_millis() as f64;
    let rows = choose(rows.as_array().map_or(&[], Vec::as_slice), 40, now);
    let rest_days = |r: &Value| js::round(hours_ago(&r["rested"], now) / 24.).max(1.);
    let posts = rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let mut p = json!({ "n": i + 1, "id": r["id"], "author": r["author"], "role": r["role"], "url": r["url"],
                "text": js::slice(r["text"].as_str().unwrap_or(""), 600), "postedAt": r["posted_at"], "likes": r["likes"],
                "comments": r["comments"], "topic": r["topic"] });
            if !r["rested"].is_null() {
                p["rested"] = js::jnum(rest_days(r));
            }
            p
        })
        .collect();
    let text = rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let author = r["author"].as_str().unwrap_or("");
            let h = (!r["posted_at"].is_null()).then(|| js::round(hours_ago(&r["posted_at"], now)));
            let rest = if r["rested"].is_null() {
                String::new()
            } else {
                format!(
                    "\n(You commented on {author} {} days ago: pick only if they ask for a tool, say they're switching or name the problem the company solves.)",
                    js::num_str(rest_days(r))
                )
            };
            format!(
                "[{}] {author}{}{} · {} reactions, {} comments · topic: {}{rest}\n{}",
                i + 1,
                r["role"].as_str().filter(|s| !s.is_empty()).map(|s| format!(" ({s})")).unwrap_or_default(),
                h.map(|h| format!(" · {}h ago", js::num_str(h))).unwrap_or_default(),
                js::string(&r["likes"]),
                js::string(&r["comments"]),
                r["topic"].as_str().unwrap_or(""),
                js::slice(r["text"].as_str().unwrap_or(""), 700)
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    Ok((posts, text))
}

/// Record what the person did with a pick (or that it was shown). Commented and skipped posts never come back.
pub async fn mark_seen(
    s: &Social,
    company: &str,
    post: &str,
    action: &str,
) -> Result<bool, sqlx::Error> {
    let author: Option<String> =
        sqlx::query_scalar("select author from social_trending where company_id = $1::uuid and network = 'linkedin' and id = $2")
            .bind(company)
            .bind(post)
            .fetch_optional(&s.db)
            .await?;
    let Some(author) = author else {
        return Ok(false);
    };
    sqlx::query(
        "insert into social_comment_seen (company_id, post_id, author, action) values ($1::uuid, $2, $3, $4)
         on conflict (company_id, post_id) do update set action = case when $4 = 'shown' then social_comment_seen.action else $4 end,
           at = case when $4 = 'shown' then social_comment_seen.at else now() end",
    )
    .bind(company)
    .bind(post)
    .bind(author)
    .bind(action)
    .execute(&s.db)
    .await?;
    Ok(true)
}

/// What the person already did with today's picks, by post id.
pub async fn seen_actions(
    s: &Social,
    company: &str,
    ids: &[String],
) -> Result<Map<String, Value>, sqlx::Error> {
    if ids.is_empty() {
        return Ok(Map::new());
    }
    let r: Vec<(String, String)> = sqlx::query_as(
        "select post_id, action from social_comment_seen where company_id = $1::uuid and post_id = any($2) and action in ('commented', 'skipped')",
    )
    .bind(company)
    .bind(ids)
    .fetch_all(&s.db)
    .await?;
    Ok(r.into_iter().map(|(k, v)| (k, json!(v))).collect())
}

/// The AI's picks we keep: real post numbers only, each post once and one per author, best first, 10 at most.
pub fn keep_picks(raw: &Value, posts: &[Value]) -> Vec<Value> {
    let (mut seen_post, mut seen_author, mut out) = (vec![], HashSet::new(), vec![]);
    for p in raw.as_array().into_iter().flatten() {
        let n = number_of(p, "post");
        let Some(post) = posts.iter().find(|x| x["n"].as_f64() == Some(n)) else {
            continue;
        };
        let a = key(post["author"].as_str().unwrap_or(""));
        if seen_post.contains(&n.to_bits()) || seen_author.contains(&a) {
            continue;
        }
        seen_post.push(n.to_bits());
        seen_author.insert(a);
        out.push(p.clone());
        if out.len() == 10 {
            break;
        }
    }
    out
}

/// Start picking. False when fewer than 3 posts can be read, or a pick is already running.
pub async fn make_picks(s: &Social, company: &str, user: &str) -> Result<bool, sqlx::Error> {
    if RUNNING.lock().expect("running").contains(company) {
        return Ok(false);
    }
    let (posts, text) = comment_source(s, company).await?;
    if posts.len() < 3 {
        return Ok(false);
    }
    if !RUNNING.lock().expect("running").insert(company.to_owned()) {
        return Ok(false);
    }
    let started = sqlx::query(
        "insert into social_comment_picks (company_id, state, posts, error, made_at) values ($1::uuid, 'writing', $2, null, now())
         on conflict (company_id) do update set state = 'writing', error = null",
    )
    .bind(company)
    .bind(json!(posts))
    .execute(&s.db)
    .await;
    if let Err(e) = started {
        RUNNING.lock().expect("running").remove(company);
        return Err(e);
    }
    let (s, company, user) = (s.clone(), company.to_owned(), user.to_owned());
    tokio::spawn(gtm_engine::spend::carry(async move {
        let i = WriteIn {
            company: company.clone(),
            user: Some(user),
            format: "comment-picks".into(),
            source: Source::text(
                "text",
                Some(format!(
                    "Recent LinkedIn posts on the company's topics ({})",
                    posts.len()
                )),
                text,
            ),
            ..Default::default()
        };
        match write_format(s.ai.as_ref(), &s.db, &i).await {
            Ok(r) => {
                let picks = keep_picks(&r.out["picks"], &posts);
                let why = js::slice(&crate::write::t(&r.out["droppedWhy"]), 200);
                let saved = sqlx::query("update social_comment_picks set state = 'ready', picks = $2, posts = $3, made_at = now() where company_id = $1::uuid")
                    .bind(&company)
                    .bind(json!({ "picks": picks, "dropped": posts.len() - picks.len(), "droppedWhy": why, "unmet": r.failed }))
                    .bind(json!(posts))
                    .execute(&s.db)
                    .await;
                if saved.is_ok() {
                    for p in &picks {
                        let n = number_of(p, "post");
                        if let Some(id) = posts
                            .iter()
                            .find(|y| y["n"].as_f64() == Some(n))
                            .and_then(|x| x["id"].as_str())
                        {
                            let _ = mark_seen(&s, &company, id, "shown").await;
                        }
                    }
                }
            }
            Err(e) => {
                let _ = sqlx::query("update social_comment_picks set state = 'failed', error = $2 where company_id = $1::uuid")
                    .bind(&company)
                    .bind(if e.is_empty() { "Couldn't pick them".to_owned() } else { e })
                    .execute(&s.db)
                    .await;
            }
        }
        RUNNING.lock().expect("running").remove(&company);
    }));
    Ok(true)
}

/// Today's picks, with what the person already did. None before the first pick.
pub async fn comment_picks(s: &Social, company: &str) -> Result<Value, sqlx::Error> {
    // Looked at before the row: picking saves its row, then ends, so one that ends in between never looks stopped.
    let going = RUNNING.lock().expect("running").contains(company);
    let r: Option<Value> = sqlx::query_scalar(&format!(
        "select json_build_object('state', state, 'picks', picks, 'posts', posts, 'error', error, 'made_at', {}) from social_comment_picks where company_id = $1::uuid",
        iso("made_at")
    ))
    .bind(company)
    .fetch_optional(&s.db)
    .await?;
    let Some(r) = r else { return Ok(Value::Null) };
    let stale = r["state"] == "writing" && !going;
    let posts = if r["posts"].is_null() {
        json!([])
    } else {
        r["posts"].clone()
    };
    let ids: Vec<String> = posts
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| p["id"].as_str().map(str::to_owned))
        .collect();
    let done = seen_actions(s, company, &ids).await.unwrap_or_default();
    let picks = if r["picks"]["picks"].is_null() {
        json!([])
    } else {
        r["picks"]["picks"].clone()
    };
    let n_picks = picks.as_array().map_or(0, Vec::len);
    let dropped = if r["state"] == "ready" {
        posts.as_array().map_or(0, Vec::len).saturating_sub(n_picks)
    } else {
        0
    };
    let or = |v: &Value, d: Value| if v.is_null() { d } else { v.clone() };
    Ok(json!({
        "done": done, "state": if stale { json!("failed") } else { r["state"].clone() }, "picks": picks, "dropped": dropped,
        "droppedWhy": or(&r["picks"]["droppedWhy"], json!("")), "unmet": or(&r["picks"]["unmet"], json!([])), "posts": posts,
        "error": if stale { json!("Stopped before it finished. Try again.") } else { r["error"].clone() }, "madeAt": r["made_at"],
    }))
}
