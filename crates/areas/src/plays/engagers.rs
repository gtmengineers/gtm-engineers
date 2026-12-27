//! Social engagers as a play source (Node `pipeline/plays/engagers.ts`). Watch LinkedIn profiles and company pages (or
//! X accounts); every day take the people who commented or reacted on their posts from the last 24–72 hours, net new
//! only (never the same person twice in a workspace), the comment kept over the reaction. The watched company's own
//! staff are dropped here; the play's steps then judge fit, find the email and write.
//! Daily caps per company: new people a day, data cost a day, watched accounts. The row count is cut so that even if
//! every person used their full email budget, the day stays under the cost cap.

use super::engine::Result;
use crate::outbound::{tbl, wf};
use chrono::{DateTime, Utc};
use regex::Regex;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub const ENGAGER_TEMPLATES: [&str; 2] = ["linkedin_engagers", "x_engagers"];

#[derive(Debug, Clone, PartialEq)]
pub struct Caps {
    pub enabled: bool,
    pub max_people_day: i64,
    pub max_usd_day: f64,
    pub max_accounts: i64,
}
/// Off until switched on; $2 and 50 people a day.
pub const DEFAULT_CAPS: Caps = Caps {
    enabled: false,
    max_people_day: 50,
    max_usd_day: 2.,
    max_accounts: 100,
};

pub async fn get_caps(db: &PgPool, ws: &str) -> Result<Caps> {
    let r: Option<(bool, i32, f64, i32)> = sqlx::query_as(
        "select enabled, max_people_day, max_usd_day::float8, max_accounts from engager_caps where workspace_id::text = $1",
    )
    .bind(ws)
    .fetch_optional(db)
    .await?;
    Ok(r.map_or(DEFAULT_CAPS, |(enabled, p, u, a)| Caps {
        enabled,
        max_people_day: p.into(),
        max_usd_day: u,
        max_accounts: a.into(),
    }))
}

/// Changes only what's given, within bounds.
pub async fn set_caps(
    db: &PgPool,
    ws: &str,
    enabled: Option<bool>,
    max_people_day: Option<f64>,
    max_usd_day: Option<f64>,
    max_accounts: Option<f64>,
    by: &str,
) -> Result<Caps> {
    let cur = get_caps(db, ws).await?;
    let n = Caps {
        enabled: enabled.unwrap_or(cur.enabled),
        max_people_day: crate::toolkit::js::round(
            max_people_day.unwrap_or(cur.max_people_day as f64),
        )
        .clamp(0., 100_000.) as i64,
        max_usd_day: max_usd_day.unwrap_or(cur.max_usd_day).clamp(0., 10_000.),
        max_accounts: crate::toolkit::js::round(max_accounts.unwrap_or(cur.max_accounts as f64))
            .clamp(1., 2000.) as i64,
    };
    sqlx::query("insert into engager_caps (workspace_id, enabled, max_people_day, max_usd_day, max_accounts, updated_by) values ($1::uuid,$2,$3,$4,$5,$6)
           on conflict (workspace_id) do update set enabled = excluded.enabled, max_people_day = excluded.max_people_day, max_usd_day = excluded.max_usd_day, max_accounts = excluded.max_accounts, updated_by = excluded.updated_by, updated_at = now()")
        .bind(ws)
        .bind(n.enabled)
        .bind(i32::try_from(n.max_people_day).unwrap_or(0))
        .bind(n.max_usd_day)
        .bind(i32::try_from(n.max_accounts).unwrap_or(1))
        .bind(by)
        .execute(db)
        .await?;
    Ok(n)
}

fn day_start(now: DateTime<Utc>) -> DateTime<Utc> {
    now.date_naive()
        .and_hms_opt(0, 0, 0)
        .map_or(now, |d| d.and_utc())
}

/// Today (UTC): new people taken and our data cost for engager plays (reading posts + every step on their rows).
pub async fn usage_today(db: &PgPool, ws: &str) -> Result<(i64, f64)> {
    let since = day_start(Utc::now());
    let people: i64 = sqlx::query_scalar(
        "select count(*) from engager_seen where workspace_id::text = $1 and first_seen >= $2",
    )
    .bind(ws)
    .bind(since)
    .fetch_one(db)
    .await?;
    let templates: Vec<String> = ENGAGER_TEMPLATES.iter().map(|s| (*s).to_owned()).collect();
    let usd: f64 = sqlx::query_scalar(
        "select coalesce(sum(pc.cost_usd), 0)::float8 from provider_calls pc
          where pc.workspace_id::text = $1 and pc.created_at >= $2 and (
            pc.column_key like 'engagers:%'
            or pc.row_id in (select r.id from rows r join tables t on t.id = r.table_id join play_runs pr on pr.id = t.play_run_id join plays p on p.id = pr.play_id
                             where p.workspace_id::text = $1 and p.template = any($3) and not pr.test and pr.created_at >= $2))",
    )
    .bind(ws)
    .bind(since)
    .bind(&templates)
    .fetch_one(db)
    .await?;
    Ok((people, usd))
}

/// The most one new person can cost us in a day's run: the fit judgment plus the full email budget.
async fn worst_per_person(db: &PgPool, ws: &str) -> Result<f64> {
    let p = wf::email_prefs(db, ws, "outbound")
        .await
        .map_err(|e| super::engine::Error::Say(e.to_string()))?;
    Ok(gtm_engine::credits::JUDGE_USD + p["cap_usd"].as_f64().unwrap_or(0.06))
}

pub struct Pull {
    pub rows: Vec<Value>,
    pub note: String,
    pub stats: Value,
}

/// `{ kind, handle }` of a watched account link.
pub fn account_of(platform: &str, raw: &str) -> (&'static str, String) {
    static X: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^https?://(www\.)?(x|twitter)\.com/").expect("re"));
    static LI: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)linkedin\.com/(company|school|in)/([^/?#]+)").expect("re")
    });
    let t = raw.trim().trim_end_matches('/');
    if platform == "x" {
        let h = X.replace(t, "");
        let h = h.strip_prefix('@').unwrap_or(&h);
        return (
            "person",
            h.split(['/', '?']).next().unwrap_or("").to_owned(),
        );
    }
    if let Some(m) = LI.captures(t) {
        let kind = if m[1].eq_ignore_ascii_case("in") {
            "person"
        } else {
            "company"
        };
        let handle = urlencoding_decode(&m[2]);
        return (kind, handle);
    }
    ("person", t.strip_prefix('@').unwrap_or(t).to_owned())
}
fn urlencoding_decode(s: &str) -> String {
    url::form_urlencoded::parse(format!("a={}", s.replace('+', "%2B")).as_bytes())
        .next()
        .map_or_else(|| s.to_owned(), |(_, v)| v.into_owned())
}

pub fn norm_url(u: &str) -> String {
    let t = u.trim();
    let t = t.split('?').next().unwrap_or("");
    let t = t.trim_end_matches('/');
    let t = t
        .strip_prefix("http:")
        .map_or_else(|| t.to_owned(), |r| format!("https:{r}"));
    t.replacen("://linkedin.com", "://www.linkedin.com", 1)
        .to_lowercase()
}
/// "acme-contracts" → "Acme Contracts".
pub fn display_name(handle: &str) -> String {
    static SEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[-_]+").expect("re"));
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b\w").expect("re"));
    let s = SEP.replace_all(handle, " ");
    WORD.replace_all(&s, |c: &regex::Captures| c[0].to_uppercase())
        .into_owned()
}
/// "Head of Sales at Acme" when watching acme → their own staff.
pub fn works_at(headline: &str, handle: &str) -> bool {
    static SEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[-_]+").expect("re"));
    static TAIL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)\b(inc|hq|official|app|io|co)\b").expect("re"));
    let name = SEP.replace_all(handle, " ");
    let name = TAIL.replace_all(&name, "").trim().to_lowercase();
    if name.chars().count() < 3 {
        return false;
    }
    Regex::new(&format!(r"(\bat\b|@|\|)\s*{}\b", regex::escape(&name)))
        .is_ok_and(|r| r.is_match(&headline.to_lowercase()))
}
/// "Head of Operations at Kestrel Dental" → title and company.
pub fn split_headline(h: &str) -> (Option<String>, Option<String>) {
    static SEP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*[|·•]\s*").expect("re"));
    static AT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^(.*?)\s+(?:at|@)\s+(.+)$").expect("re"));
    let first = SEP.split(h).next().unwrap_or("");
    match AT.captures(first) {
        Some(m) => (Some(m[1].trim().to_owned()), Some(m[2].trim().to_owned())),
        None => ((!first.is_empty()).then(|| first.to_owned()), None),
    }
}
fn host(u: &str) -> String {
    url::Url::parse(u)
        .ok()
        .and_then(|u| {
            u.host_str()
                .map(|h| h.strip_prefix("www.").unwrap_or(h).to_owned())
        })
        .unwrap_or_default()
}
static PERSONAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(linktr\.ee|bit\.ly|medium\.com|substack\.com|github\.com|youtube\.com|instagram\.com|t\.co|beacons\.ai|calendly\.com)$").expect("re")
});

fn s(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        o => crate::toolkit::js::string(o),
    }
}

pub fn to_row(platform: &str, x: &Value) -> Value {
    let headline = s(&x["headline"]);
    let (title, company) = split_headline(&headline);
    let site = if platform == "x" {
        host(&s(&x["website"]))
    } else {
        String::new()
    };
    let kind = s(&x["kind"]);
    let did = match kind.as_str() {
        "comment" => "Commented on",
        "reply" => "Replied to",
        _ => "Reacted to",
    };
    let name = s(&x["account_name"]);
    let poss = if name.to_lowercase().ends_with('s') {
        "'"
    } else {
        "'s"
    };
    let text: String = s(&x["post"]["text"]).chars().take(90).collect();
    let mut o = serde_json::Map::new();
    o.insert("full_name".into(), x["name"].clone());
    o.insert("headline".into(), x["headline"].clone());
    o.insert("title".into(), json!(title));
    o.insert("company".into(), json!(company));
    o.insert(
        if platform == "linkedin" {
            "linkedin"
        } else {
            "x_profile"
        }
        .into(),
        x["profile_url"].clone(),
    );
    if !site.is_empty() && !PERSONAL.is_match(&site) {
        o.insert("domain".into(), json!(site));
    }
    o.insert(
        "engaged".into(),
        json!(format!("{did} {name}{poss} post: “{text}”")),
    );
    o.insert("engaged_kind".into(), json!(kind));
    o.insert(
        "engaged_text".into(),
        if x["text"].is_null() {
            Value::Null
        } else {
            x["text"].clone()
        },
    );
    o.insert(
        "post_url".into(),
        if x["post"]["url"].is_null() {
            Value::Null
        } else {
            x["post"]["url"].clone()
        },
    );
    o.insert("watched".into(), x["account"].clone());
    Value::Object(o)
}

/// Today's net-new engagers for a play as input rows. A test reads but doesn't mark anyone as taken.
pub async fn pull_engagers(
    db: &PgPool,
    ws: &str,
    play: &str,
    src: &Value,
    test: bool,
    now: DateTime<Utc>,
) -> Result<Pull> {
    let caps = get_caps(db, ws).await?;
    let mut stats = json!({ "accounts": 0, "posts": 0, "engagers": 0, "net_new": 0, "dropped_staff": 0, "capped": 0 });
    let bump = |st: &mut Value, k: &str| st[k] = json!(st[k].as_i64().unwrap_or(0) + 1);
    if !caps.enabled {
        return Ok(Pull {
            rows: vec![],
            note: "Engager plays are switched off for this company".into(),
            stats,
        });
    }
    let (used_people, used_usd) = if test {
        (0, 0.)
    } else {
        usage_today(db, ws).await?
    };
    let per_person = worst_per_person(db, ws).await?;
    if !test && used_usd >= caps.max_usd_day {
        return Ok(Pull {
            rows: vec![],
            note: format!("Today's cap reached: ${:.2} of data", caps.max_usd_day),
            stats,
        });
    }
    if !test && used_people >= caps.max_people_day {
        return Ok(Pull {
            rows: vec![],
            note: format!("Today's cap reached: {} new people", caps.max_people_day),
            stats,
        });
    }
    let platform = if src["platform"] == "x" {
        "x"
    } else {
        "linkedin"
    };
    let min_h = src["min_hours"].as_f64().unwrap_or(0.);
    let max_h = src["max_hours"].as_f64().unwrap_or(72.);
    let kinds: HashSet<String> = match src["kinds"].as_array().filter(|k| !k.is_empty()) {
        Some(k) => k.iter().map(s).collect(),
        None => ["comment", "reaction", "reply"]
            .iter()
            .map(|x| (*x).to_owned())
            .collect(),
    };
    let mut accounts: Vec<String> = vec![];
    for a in src["accounts"].as_array().map_or(&[][..], Vec::as_slice) {
        let a = s(a).trim().to_owned();
        if !a.is_empty() && !accounts.contains(&a) {
            accounts.push(a);
        }
    }
    accounts.truncate(if test {
        3
    } else {
        usize::try_from(caps.max_accounts).unwrap_or(1)
    });
    let data = tbl::providers();
    let call = |op: &'static str, input: Value, k: &'static str| {
        let data = data.clone();
        let key = format!("engagers:{play}:{k}");
        async move { tbl::call(db, data.as_ref(), ws, op, &input, &key).await }
    };
    // Kept in the order first found; a later comment replaces an earlier reaction in place.
    let mut found: Vec<(String, Value)> = vec![];
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut spent = 0.;
    for account in &accounts {
        if !test && used_usd + spent >= caps.max_usd_day {
            break;
        }
        bump(&mut stats, "accounts");
        let (_, handle) = account_of(platform, account);
        let pr = call(
            "social.posts",
            json!({ "platform": platform, "account": account }),
            "posts",
        )
        .await
        .map_err(|e| super::engine::Error::Say(e.to_string()))?;
        spent += pr.cost_usd;
        if pr.kind != "hit" {
            continue;
        }
        let posts = pr.data.unwrap_or(Value::Null);
        let recent: Vec<Value> = posts
            .as_array()
            .map_or(&[][..], Vec::as_slice)
            .iter()
            .filter(|p| {
                let when = &p["at"];
                if !crate::toolkit::js::truthy(when) {
                    return true;
                }
                let ms = match when {
                    Value::Number(n) => n.as_f64(),
                    other => DateTime::parse_from_rfc3339(&s(other))
                        .ok()
                        .map(|d| d.timestamp_millis() as f64),
                };
                ms.is_some_and(|ms| {
                    let age = (now.timestamp_millis() as f64 - ms) / 3_600_000.;
                    age >= min_h && age <= max_h
                })
            })
            .take(src["posts_per_account"].as_u64().map_or(3, |n| n as usize))
            .cloned()
            .collect();
        let read: HashSet<String> = if test {
            HashSet::new()
        } else {
            let ids: Vec<String> = recent.iter().map(|p| s(&p["id"])).collect();
            sqlx::query_scalar::<_, String>(
                "select post_id from engager_posts where play_id::text = $1 and post_id = any($2)",
            )
            .bind(play)
            .bind(&ids)
            .fetch_all(db)
            .await?
            .into_iter()
            .collect()
        };
        for post in recent.iter().filter(|p| !read.contains(&s(&p["id"]))) {
            if !test && used_usd + spent >= caps.max_usd_day {
                break;
            }
            let er = call(
                "social.engagers",
                json!({ "platform": platform, "post": s(&post["id"]) }),
                "engagers",
            )
            .await
            .map_err(|e| super::engine::Error::Say(e.to_string()))?;
            spent += er.cost_usd;
            bump(&mut stats, "posts");
            if !test {
                sqlx::query("insert into engager_posts (play_id, post_id, account) values ($1::uuid,$2,$3) on conflict do nothing")
                    .bind(play)
                    .bind(s(&post["id"]))
                    .bind(account)
                    .execute(db)
                    .await?;
            }
            if er.kind != "hit" {
                continue;
            }
            for e in er
                .data
                .as_ref()
                .and_then(Value::as_array)
                .map_or(&[][..], Vec::as_slice)
            {
                let ek = s(&e["kind"]);
                if !kinds.contains(&ek) {
                    continue;
                }
                bump(&mut stats, "engagers");
                // The watched company's own people aren't leads.
                if works_at(&s(&e["headline"]), &handle) {
                    bump(&mut stats, "dropped_staff");
                    continue;
                }
                let key = norm_url(&s(&e["profile_url"]));
                let mut row = e.clone();
                row["profile_url"] = json!(key);
                row["account"] = json!(account);
                row["account_name"] = json!(display_name(&handle));
                row["post"] = post.clone();
                match at.get(&key) {
                    // A comment wins over a reaction.
                    Some(&n) => {
                        if found[n].1["kind"] == "reaction" && ek != "reaction" {
                            found[n].1 = row;
                        }
                    }
                    None => {
                        at.insert(key.clone(), found.len());
                        found.push((key, row));
                    }
                }
            }
        }
    }
    // Net new: never anyone this workspace has already taken from any engager play.
    let urls: Vec<String> = found.iter().map(|(k, _)| k.clone()).collect();
    let seen: HashSet<String> = sqlx::query_scalar::<_, String>("select profile_url from engager_seen where workspace_id::text = $1 and profile_url = any($2)")
        .bind(ws)
        .bind(&urls)
        .fetch_all(db)
        .await?
        .into_iter()
        .collect();
    let mut fresh: Vec<Value> = found
        .into_iter()
        .filter(|(k, _)| !seen.contains(k))
        .map(|x| x.1)
        .collect();
    fresh.sort_by_key(|x| x["kind"] == "reaction");
    stats["net_new"] = json!(fresh.len());
    // Caps: people left today, and money left after reading, at the worst cost per person.
    let left_people = if test {
        10
    } else {
        (caps.max_people_day - used_people).max(0) as usize
    };
    let by_money = if test {
        usize::MAX
    } else {
        ((caps.max_usd_day - used_usd - spent).max(0.) / per_person).floor() as usize
    };
    let take = fresh.len().min(left_people).min(by_money);
    stats["capped"] = json!(fresh.len() - take);
    fresh.truncate(take);
    if !test && !fresh.is_empty() {
        let picked: Vec<String> = fresh.iter().map(|x| s(&x["profile_url"])).collect();
        sqlx::query("insert into engager_seen (workspace_id, profile_url, play_id, platform) select $1::uuid, u, $2::uuid, $3 from unnest($4::text[]) u on conflict do nothing")
            .bind(ws)
            .bind(play)
            .bind(platform)
            .bind(&picked)
            .execute(db)
            .await?;
    }
    let rows: Vec<Value> = fresh.iter().map(|x| to_row(platform, x)).collect();
    let capped = stats["capped"].as_u64().unwrap_or(0);
    let note = if capped > 0 {
        format!("{take} new people taken; {capped} more wait for tomorrow (daily cap)")
    } else {
        format!("{take} new people from {} posts", stats["posts"])
    };
    Ok(Pull { rows, note, stats })
}
