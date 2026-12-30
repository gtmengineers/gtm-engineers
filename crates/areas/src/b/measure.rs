//! What a playbook is for, and its number. Each playbook has its own goal: demos booked for one, views for
//! another, website visits for a third. The goal is suggested (said by the person or worked out from their words) and
//! theirs to change; where it is counted is found in what they have connected, and asked only when it can't be found.
//! Calls count when they are booked; whether somebody turned up isn't measured.
use super::{Error, R};
use crate::toolkit::js;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use regex::Regex;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::LazyLock;

/// How far back a calendar is read each time (what was read before stays).
const BACK_DAYS: i64 = 90;
/// Fewer days than this say nothing against the time before.
const COMPARE_DAYS: i64 = 7;

pub struct Kind {
    pub key: &'static str,
    pub name: &'static str,
    /// In a goal's own words.
    said: &'static str,
    /// A Google Analytics conversion with a name like this counts it.
    event: &'static str,
}
pub const KINDS: &[Kind] = &[
    Kind {
        key: "demos",
        name: "Demos booked",
        said: r"\bdemos?\b|\bmeetings?\b|\bbooked calls?\b|\bcalls booked\b|\bbook(ing)? (more )?calls?\b|\bappointments?\b|\bdiscovery calls?\b",
        event: r"demo|book|meeting|calendly|cal_?com|schedule|appointment",
    },
    Kind {
        key: "signups",
        name: "Sign-ups",
        said: r"\bsign[- ]?ups?\b|\btrials?\b|\bregistrations?\b",
        event: r"sign_?up|register|registration|trial",
    },
    Kind {
        key: "deals",
        name: "New deals",
        said: r"\bpipeline\b|\bdeals?\b|\brevenue\b|\bopportunit(y|ies)\b|\bnew customers?\b",
        event: r"purchase|deal",
    },
    Kind {
        key: "leads",
        name: "Leads",
        said: r"\bleads?\b|\binquir(y|ies)\b|\benquir(y|ies)\b",
        event: r"lead|contact|form",
    },
    Kind {
        key: "subscribers",
        name: "New subscribers",
        said: r"\bsubscribers?\b|\bfollowers?\b",
        event: r"subscri|newsletter",
    },
    Kind {
        key: "replies",
        name: "Replies",
        said: r"\brepl(y|ies)\b",
        event: "",
    },
    Kind {
        key: "visits",
        name: "Website visits",
        said: r"\bvisitors?\b|\bvisits?\b|\btraffic\b",
        event: "",
    },
    Kind {
        key: "clicks",
        name: "Clicks from Google",
        said: r"\brank(ing|ings)?\b|\bclicks from google\b|\borganic\b|\bseo\b",
        event: "",
    },
    Kind {
        key: "responses",
        name: "Likes and comments",
        said: r"\bengagement\b|\blikes\b|\bcomments\b",
        event: "",
    },
    Kind {
        key: "views",
        name: "Post views",
        said: r"\bviews?\b|\breach\b|\bimpressions?\b|\bawareness\b|\bcontent (plan|engine|calendar)\b",
        event: "",
    },
];
pub fn kind(key: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.key == key)
}

/// The goal in the person's words, as one of the numbers above; None when the words don't say.
pub fn guess(words: &str) -> Option<&'static Kind> {
    static RE: LazyLock<Vec<Regex>> = LazyLock::new(|| {
        KINDS
            .iter()
            .map(|k| Regex::new(k.said).expect("re"))
            .collect()
    });
    let w = words.to_lowercase();
    KINDS
        .iter()
        .zip(RE.iter())
        .find(|(_, re)| re.is_match(&w))
        .map(|(k, _)| k)
}

/// A goal as it is kept: `{ kind, name, target?, source? }`. `kind` is one of ours or "other" with the person's own name
/// for it. Null when nothing usable was given.
pub fn norm(v: &Value, had: Option<&Value>) -> Result<Option<Value>, String> {
    let v = match v {
        Value::Null => return Ok(None),
        Value::String(s) => match serde_json::from_str::<Value>(s) {
            Ok(o @ Value::Object(_)) => o,
            _ => json!({ "name": s }),
        },
        o => o.clone(),
    };
    let text = |k: &str| js::slice(js::trim(v[k].as_str().unwrap_or("")), 60);
    let (key, name) = (text("kind").to_lowercase(), text("name"));
    let k = kind(&key).or_else(|| {
        (key.is_empty() || key != "other")
            .then(|| guess(&name).or_else(|| guess(&key)))
            .flatten()
    });
    let old = had.filter(|h| h.is_object());
    let mut out = match (k, old) {
        (Some(k), _) => {
            json!({ "kind": k.key, "name": if name.is_empty() { k.name } else { name.as_str() } })
        }
        (None, _) if !name.is_empty() => json!({ "kind": "other", "name": name }),
        (None, Some(h)) => json!({ "kind": h["kind"], "name": h["name"] }),
        (None, None) => return Ok(None),
    };
    // What was already picked stays while the goal is the same one.
    let same = old.is_some_and(|h| {
        h["kind"] == out["kind"] && (out["kind"] != "other" || h["name"] == out["name"])
    });
    for f in ["target", "source"] {
        if same && let Some(x) = old.and_then(|h| h.get(f)) {
            out[f] = x.clone();
        }
    }
    match &v["target"] {
        Value::Null => {}
        t => {
            let n = t
                .as_f64()
                .or_else(|| {
                    t.as_str()
                        .and_then(|s| s.trim().replace(',', "").parse().ok())
                })
                .filter(|n| n.is_finite() && *n >= 0.0)
                .ok_or("The target is a number")?;
            if n > 0.0 {
                out["target"] = json!(n);
            } else if let Some(o) = out.as_object_mut() {
                o.remove("target");
            }
        }
    }
    let source = js::slice(js::trim(v["source"].as_str().unwrap_or("")), 160);
    if !source.is_empty() {
        if !known_source(&source) {
            return Err(format!(
                "“{source}” isn't a place it can be counted. Use one of the places offered, or told (they give the number each week)"
            ));
        }
        out["source"] = json!(source);
    }
    Ok(Some(out))
}
fn known_source(s: &str) -> bool {
    let head = s.split('|').next().unwrap_or("");
    matches!(
        head,
        "calendly" | "cal-com" | "ga" | "gsc" | "crm" | "posts" | "replies" | "told"
    )
}

/// A place a goal can be counted. `sure`: nothing to ask, it is this one.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    pub key: String,
    pub name: String,
    pub sure: bool,
}
fn place(key: impl Into<String>, name: impl Into<String>, sure: bool) -> Place {
    Place {
        key: key.into(),
        name: name.into(),
        sure,
    }
}
const CALENDARS: &[(&str, &str)] = &[("calendly", "Calendly"), ("cal-com", "Cal.com")];

async fn connected(db: &PgPool, co: &str) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar(
        "select case tool_key when 'analytics' then 'google_analytics' when 'search-console' then 'search_console' when 'zoho-crm' then 'zoho_crm' else tool_key end
           from connections where company_id = $1::uuid and status = 'active'
         union select source from wh.sources where company_id = $1::uuid and enabled",
    )
    .bind(co)
    .fetch_all(db)
    .await
}

/// Where this goal can be counted in what is connected now, the certain one first.
pub async fn places(db: &PgPool, co: &str, m: &Value) -> Result<Vec<Place>, sqlx::Error> {
    let k = m["kind"].as_str().unwrap_or("other");
    let on = connected(db, co).await?;
    let has = |t: &str| on.iter().any(|x| x == t);
    let mut out = vec![];
    if k == "demos" {
        for (key, name) in CALENDARS.iter().filter(|(k, _)| has(k)) {
            let events: Vec<String> = sqlx::query_scalar(
                "select event from calendar_bookings where company_id = $1::uuid and source = $2 and event <> '' group by event order by count(*) desc limit 6",
            )
            .bind(co)
            .bind(key)
            .fetch_all(db)
            .await?;
            if events.len() < 2 {
                out.push(place(*key, *name, true));
                continue;
            }
            // Several kinds of call on one calendar: the one that is plainly a sales call, else theirs to pick.
            static SALES: LazyLock<Regex> = LazyLock::new(|| {
                Regex::new(r"(?i)demo|sales|discovery|intro|consult|done[- ]for[- ]you")
                    .expect("re")
            });
            let sales = events.iter().filter(|e| SALES.is_match(e)).count();
            for e in &events {
                out.push(place(
                    format!("{key}|{e}"),
                    format!("{name} · {e}"),
                    sales == 1 && SALES.is_match(e),
                ));
            }
            out.push(place(*key, format!("{name} · every call"), false));
        }
    }
    if has("google_analytics") {
        if k == "visits" {
            out.push(place("ga", "Google Analytics", true));
        } else if !matches!(k, "views" | "responses" | "clicks" | "replies") {
            let events: Vec<String> = sqlx::query_scalar(
                "select dims->>'event' from wh.metrics_daily where company_id = $1::uuid and source = 'google_analytics' and metric = 'key_events'
                    and dims ? 'event' and day > current_date - 90 group by 1 order by sum(value) desc limit 12",
            )
            .bind(co)
            .fetch_all(db)
            .await?;
            let re = kind(k)
                .filter(|k| !k.event.is_empty())
                .and_then(|k| Regex::new(&format!("(?i){}", k.event)).ok());
            let fits = |e: &str| re.as_ref().is_some_and(|r| r.is_match(e));
            let one = events.iter().filter(|e| fits(e)).count() == 1;
            for e in &events {
                out.push(place(
                    format!("ga|{e}"),
                    format!("Google Analytics · {e}"),
                    one && fits(e),
                ));
            }
        }
    }
    if k == "clicks" && has("search_console") {
        out.push(place("gsc", "Search Console", true));
    }
    if matches!(k, "demos" | "leads" | "deals") {
        for (src, name) in [
            ("hubspot", "HubSpot"),
            ("zoho_crm", "Zoho CRM"),
            ("salesforce", "Salesforce"),
        ] {
            if has(src) {
                // A new deal may or may not be a demo: asked, unless new deals are the goal.
                out.push(place(
                    format!("crm|{src}"),
                    format!("{name} · new deals"),
                    k == "deals",
                ));
            }
        }
    }
    if matches!(k, "views" | "responses" | "subscribers") {
        let keys: &[&str] = match k {
            "views" => &["views", "reach"],
            "subscribers" => &["subscribers"],
            _ => &["likes", "comments", "reposts"],
        };
        let any: bool = sqlx::query_scalar(
            "select exists (select 1 from own_posts where company_id = $1::uuid and numbers ?| $2)",
        )
        .bind(co)
        .bind(keys)
        .fetch_one(db)
        .await?;
        if any {
            out.push(place("posts", "Your posts", true));
        }
    }
    if k == "replies" {
        out.push(place("replies", "Your inbox here", true));
    }
    out.sort_by_key(|p| !p.sure);
    Ok(out)
}

/// Tools that would count it, not connected yet: Connections id and name.
fn offers(k: &str, on: &[String]) -> Vec<(&'static str, String)> {
    let has = |t: &str| on.iter().any(|x| x == t);
    let mut out: Vec<(&'static str, String)> = vec![];
    if k == "demos" {
        for (id, name) in CALENDARS.iter().filter(|(id, _)| !has(id)) {
            out.push((id, format!("Connect {name}")));
        }
    }
    let ga = !has("google_analytics");
    if ga && k == "visits" {
        out.push(("analytics", "Connect Google Analytics".into()));
    } else if ga
        && matches!(
            k,
            "demos" | "signups" | "leads" | "subscribers" | "deals" | "other"
        )
    {
        out.push(("analytics", "It's a conversion in Google Analytics".into()));
    }
    if matches!(k, "demos" | "leads" | "deals")
        && !["hubspot", "zoho_crm", "salesforce"].iter().any(|c| has(c))
    {
        out.push(("hubspot", "Connect HubSpot".into()));
    }
    if k == "clicks" && !has("search_console") {
        out.push(("gsc", "Connect Search Console".into()));
    }
    out
}

fn source_name(source: &str) -> String {
    let (head, rest) = source.split_once('|').unwrap_or((source, ""));
    let base = match head {
        "calendly" => "Calendly",
        "cal-com" => "Cal.com",
        "ga" => "Google Analytics",
        "gsc" => "Search Console",
        "crm" if rest == "zoho_crm" => return "Zoho CRM · new deals".into(),
        "crm" if rest == "salesforce" => return "Salesforce · new deals".into(),
        "crm" => return "HubSpot · new deals".into(),
        "posts" => "Your posts",
        "replies" => "Your inbox here",
        _ => "The number you give",
    };
    if rest.is_empty() {
        base.into()
    } else {
        format!("{base} · {rest}")
    }
}
/// Is a picked source still there to count from.
fn usable(source: &str, on: &[String]) -> bool {
    let (head, rest) = source.split_once('|').unwrap_or((source, ""));
    let need = match head {
        "ga" => "google_analytics",
        "gsc" => "search_console",
        "crm" => rest,
        "calendly" | "cal-com" => head,
        _ => return true,
    };
    on.iter().any(|x| x == need)
}

/// How many in [from, to), and None when the place has nothing for some of that time (never a zero that isn't one).
async fn count(
    db: &PgPool,
    co: &str,
    plan: &str,
    m: &Value,
    source: &str,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> Result<Option<f64>, sqlx::Error> {
    let (head, rest) = source.split_once('|').unwrap_or((source, ""));
    let days = (from.date_naive(), to.date_naive());
    let daily = |src: &'static str, metric: &'static str| async move {
        let first: Option<NaiveDate> = sqlx::query_scalar(
            "select min(day) from wh.metrics_daily where company_id = $1::uuid and source = $2 and (($3 = '' and dims_key = '') or ($3 <> '' and dims ? 'event'))",
        )
        .bind(co)
        .bind(src)
        .bind(rest)
        .fetch_one(db)
        .await?;
        if first.is_none_or(|f| f > days.0 + Duration::days(3)) {
            return Ok(None);
        }
        sqlx::query_scalar::<_, Option<f64>>(
            "select coalesce(sum(value), 0)::float8 from wh.metrics_daily where company_id = $1::uuid and source = $2 and metric = $3
                and (($4 = '' and dims_key = '') or ($4 <> '' and dims->>'event' = $4)) and day >= $5 and day < $6",
        )
        .bind(co)
        .bind(src)
        .bind(metric)
        .bind(rest)
        .bind(days.0)
        .bind(days.1)
        .fetch_one(db)
        .await
    };
    match head {
        "ga" if rest.is_empty() => daily("google_analytics", "sessions").await,
        "ga" => daily("google_analytics", "key_events").await,
        "gsc" => daily("search_console", "clicks").await,
        "calendly" | "cal-com" => {
            let since: Option<DateTime<Utc>> = sqlx::query_scalar(
                "select covers_from from calendar_reads where company_id = $1::uuid and source = $2",
            )
            .bind(co)
            .bind(head)
            .fetch_optional(db)
            .await?
            .flatten();
            if since.is_none_or(|s| s > from + Duration::days(1)) {
                return Ok(None);
            }
            sqlx::query_scalar(
                "select count(*)::float8 from calendar_bookings where company_id = $1::uuid and source = $2 and not cancelled
                    and ($3 = '' or event = $3) and booked_at >= $4 and booked_at < $5",
            )
            .bind(co)
            .bind(head)
            .bind(rest)
            .bind(from)
            .bind(to)
            .fetch_one(db)
            .await
        }
        "crm" => {
            sqlx::query_scalar(
                "select count(*)::float8 from wh.deals where company_id = $1::uuid and source = $2 and created_at >= $3 and created_at < $4",
            )
            .bind(co)
            .bind(rest)
            .bind(from)
            .bind(to)
            .fetch_one(db)
            .await
        }
        "replies" => {
            sqlx::query_scalar(
                "select count(*)::float8 from outbound_replies where workspace_id = $1::uuid and created_at >= $2 and created_at < $3",
            )
            .bind(co)
            .bind(from)
            .bind(to)
            .fetch_one(db)
            .await
        }
        "posts" => {
            // Posts that went out in that time, with what they came to since. Views, or reach where only that is said.
            let sum = match m["kind"].as_str() {
                Some("views") => "coalesce((numbers->>'views')::float8, (numbers->>'reach')::float8)",
                Some("subscribers") => "(numbers->>'subscribers')::float8",
                _ => {
                    "coalesce((numbers->>'likes')::float8, 0) + coalesce((numbers->>'comments')::float8, 0) + coalesce((numbers->>'reposts')::float8, 0)"
                }
            };
            sqlx::query_scalar(&format!(
                "select sum({sum}) from own_posts where company_id = $1::uuid and posted_at >= $2 and posted_at < $3"
            ))
            .bind(co)
            .bind(from)
            .bind(to)
            .fetch_one(db)
            .await
        }
        _ => {
            sqlx::query_scalar(
                "select sum(value) from goal_numbers where plan_id = $1::uuid and day >= $2 and day <= $3",
            )
            .bind(plan)
            .bind(days.0)
            .bind(days.1)
            .fetch_one(db)
            .await
        }
    }
}

/// A plan's goal as the card shows it: what it is for, where it is counted, the number since the plan started against
/// the same time before, and the one question when something is missing (`ask`). `had`: null, no goal was said.
pub async fn state(
    db: &PgPool,
    co: &str,
    plan: &str,
    m: Option<&Value>,
    started: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> Result<Value, sqlx::Error> {
    let Some(m) = m.filter(|m| m["kind"].is_string()) else {
        let kinds: Vec<Value> = [
            "demos",
            "leads",
            "visits",
            "views",
            "subscribers",
            "replies",
        ]
        .iter()
        .filter_map(|k| kind(k))
        .map(|k| json!({ "key": k.key, "name": k.name }))
        .collect();
        return Ok(
            json!({ "ask": { "say": "What should this bring you?", "why": "goal", "kinds": kinds } }),
        );
    };
    let name = m["name"].as_str().unwrap_or("").to_owned();
    let k = m["kind"].as_str().unwrap_or("other");
    let mut out = json!({ "kind": k, "name": name });
    if let Some(t) = m.get("target") {
        out["target"] = t.clone();
    }
    let on = connected(db, co).await?;
    let all = places(db, co, m).await?;
    let picked = m["source"].as_str().map(str::to_owned);
    let source = picked
        .clone()
        .filter(|s| usable(s, &on))
        .or_else(|| all.iter().find(|p| p.sure).map(|p| p.key.clone()));
    // Every place it could be counted: the answers to the question, or what changing it offers.
    let mut choices: Vec<Value> = all
        .iter()
        .take(6)
        .map(|p| json!({ "source": p.key, "name": p.name }))
        .collect();
    for (id, label) in offers(k, &on).into_iter().take(4) {
        choices.push(json!({ "connect": id, "name": label }));
    }
    if matches!(k, "views" | "responses") {
        let instagram: bool = sqlx::query_scalar(
            "select exists (select 1 from goal_plans where id = $1::uuid and concat(title, goal, steps::text) ilike '%instagram%')",
        )
        .bind(plan)
        .fetch_one(db)
        .await?;
        if instagram && !on.iter().any(|x| x == "instagram-business") {
            choices.push(json!({ "connect": "instagram-business", "name": "Connect Instagram" }));
        }
        // LinkedIn and X show a post's views to its author only: what everyone can see is the next best.
        if k == "views" {
            choices
                .push(json!({ "kind": "responses", "name": "Count likes and comments instead" }));
        } else if all.is_empty() {
            choices
                .push(json!({ "open": "/agent/posts", "name": "Add the account you post from" }));
        }
    }
    choices.push(json!({ "source": "told", "name": "I'll tell you the number" }));
    let Some(source) = source else {
        let low = lower_first(&name);
        let say = match &picked {
            Some(p) => format!(
                "{} isn't signed in, so I can't count {low} yet.",
                source_name(p).split(" · ").next().unwrap_or("That tool")
            ),
            None if !all.is_empty() => {
                format!("I take it the goal here is {low}. Which of these counts them?")
            }
            None => format!(
                "I take it the goal here is {low}, but I can't find where that's counted. Where do you see that number today?"
            ),
        };
        out["ask"] = json!({ "say": say, "why": if picked.is_some() { "out" } else if all.is_empty() { "nowhere" } else { "which" } });
        if let Some(p) = &picked {
            out["ask"]["tool"] = json!(source_name(p).split(" · ").next());
        }
        out["choices"] = json!(choices);
        return Ok(out);
    };
    out["choices"] = json!(choices);
    out["source"] = json!(source);
    out["sourceName"] = json!(source_name(&source));
    if source == "told" {
        out["told"] = json!(true);
        let last: Option<NaiveDate> =
            sqlx::query_scalar("select max(day) from goal_numbers where plan_id = $1::uuid")
                .bind(plan)
                .fetch_one(db)
                .await?;
        // Theirs to give once a week.
        out["due"] = json!(started.is_some_and(|s| {
            let since = last.unwrap_or(s.date_naive());
            (now.date_naive() - since).num_days() >= 7
        }));
    }
    let head = source.split('|').next().unwrap_or("");
    if matches!(head, "calendly" | "cal-com") {
        let e: Option<String> = sqlx::query_scalar(
            "select last_error from calendar_reads where company_id = $1::uuid and source = $2",
        )
        .bind(co)
        .bind(head)
        .fetch_optional(db)
        .await?
        .flatten();
        if let Some(e) = e {
            out["trouble"] = json!(e);
        }
    }
    match started {
        None => {
            if let Some(n) = count(db, co, plan, m, &source, now - Duration::days(30), now).await? {
                out["lately"] = json!(n);
            }
        }
        Some(s) => {
            let from = s;
            let days = (now - from).num_days();
            out["days"] = json!(days);
            // The day it started counts whole, in the places that count by day.
            let n = count(db, co, plan, m, &source, from, now + Duration::days(1)).await?;
            out["now"] = json!(n);
            // Only the latest posts are known: no "before" from the few that reach back that far.
            let known: bool = head != "posts"
                || sqlx::query_scalar(
                    "select exists (select 1 from own_posts where company_id = $1::uuid and posted_at <= $2)",
                )
                .bind(co)
                .bind(from - (now - from) + Duration::days(3))
                .fetch_one(db)
                .await?;
            if days >= COMPARE_DAYS && source != "told" && known {
                let b = count(db, co, plan, m, &source, from - (now - from), from).await?;
                out["before"] = json!(b);
            }
        }
    }
    Ok(out)
}
fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match (c.next(), c.clone().next()) {
        // "CRM deals", "NPS": an abbreviation stays.
        (Some(a), Some(b)) if a.is_uppercase() && b.is_uppercase() => s.to_owned(),
        (Some(a), _) => a.to_lowercase().chain(c).collect(),
        _ => String::new(),
    }
}
fn n(x: f64) -> String {
    js::num_str((x * 10.0).round() / 10.0)
}

/// Its name and number, for the sidebar; None until there is a number.
pub fn short(g: &Value) -> Option<Value> {
    let now = g["now"].as_f64()?;
    Some(json!({ "name": g["name"], "n": now }))
}

/// The goal first in the Chief's check-in: the number, against the time before, or the one question.
pub fn check_line(g: &Value) -> String {
    let name = g["name"].as_str().unwrap_or("");
    if let Some(a) = g["ask"]["say"].as_str() {
        return format!(" {a}");
    }
    if g["due"] == true {
        return format!(
            " What's the number for {} over the last 7 days? Tell me and I'll keep the count.",
            lower_first(name)
        );
    }
    let Some(now) = g["now"].as_f64() else {
        return String::new();
    };
    let mut s = format!(" {name} since it started: {}", n(now));
    if let Some(t) = g["target"].as_f64() {
        s.push_str(&format!(" of {}", n(t)));
    }
    if let Some(b) = g["before"].as_f64() {
        s.push_str(&format!(" (the same time before: {})", n(b)));
    }
    s.push('.');
    s
}

/// The total so far, as typed on the card: corrects what was given before.
pub async fn tell_total(db: &PgPool, co: &str, plan: &str, total: f64, who: Option<&str>) -> R<()> {
    if !total.is_finite() || total < 0.0 {
        return Err(Error::Other("Give it as a number".into()));
    }
    let mut tx = db.begin().await?;
    sqlx::query("select 1 from goal_plans where id = $1::uuid for update")
        .bind(plan)
        .execute(&mut *tx)
        .await?;
    // The rise is today's; a lower total than the earlier days came to starts the count again from it.
    let earlier: f64 = sqlx::query_scalar(
        "select coalesce(sum(n.value), 0) from goal_numbers n join goal_plans p on p.id = n.plan_id
          where n.plan_id = $1::uuid and n.day < (now() at time zone 'utc')::date and n.day >= (coalesce(p.approved_at, 'epoch') at time zone 'utc')::date",
    )
    .bind(plan)
    .fetch_one(&mut *tx)
    .await?;
    if total < earlier {
        sqlx::query("delete from goal_numbers where plan_id = $1::uuid")
            .bind(plan)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query(
        "insert into goal_numbers (plan_id, company_id, day, value, given_by) values ($1::uuid, $2::uuid, (now() at time zone 'utc')::date, $3, $4::uuid)
         on conflict (plan_id, day) do update set value = excluded.value, given_by = excluded.given_by, created_at = now()",
    )
    .bind(plan)
    .bind(co)
    .bind(if total < earlier { total } else { total - earlier })
    .bind(who)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Add a number the person gave ("4 this week"), for the days up to `day` (today when they didn't say).
pub async fn tell(
    db: &PgPool,
    co: &str,
    plan: &str,
    value: f64,
    day: Option<&str>,
    who: Option<&str>,
) -> R<()> {
    if !value.is_finite() || value < 0.0 {
        return Err(Error::Other("Give it as a number".into()));
    }
    let day = match day.map(str::trim).filter(|d| !d.is_empty()) {
        None => Utc::now().date_naive(),
        Some(d) => NaiveDate::parse_from_str(d, "%Y-%m-%d")
            .map_err(|_| Error::Other("The day is written like 2026-12-29".into()))?
            .min(Utc::now().date_naive()),
    };
    // What came in before it started isn't its doing, even when it is approved later the same day.
    let draft: bool = sqlx::query_scalar(
        "select exists (select 1 from goal_plans where id = $1::uuid and approved_at is null)",
    )
    .bind(plan)
    .fetch_one(db)
    .await?;
    let day = if draft {
        day.min(Utc::now().date_naive() - Duration::days(1))
    } else {
        day
    };
    sqlx::query(
        "insert into goal_numbers (plan_id, company_id, day, value, given_by) values ($1::uuid, $2::uuid, $3, $4, $5::uuid)
         on conflict (plan_id, day) do update set value = goal_numbers.value + excluded.value, given_by = excluded.given_by, created_at = now()",
    )
    .bind(plan)
    .bind(co)
    .bind(day)
    .bind(value)
    .bind(who)
    .execute(db)
    .await?;
    Ok(())
}

// ---- booking calendars -----------------------------------------------------------------------------------------------

/// One booking as a calendar gives it, under the names Calendly and Cal.com share. Of the person who booked, only the
/// email is kept: it's what ties a call to a company and its deal.
#[derive(Debug, Default, Clone, PartialEq)]
struct Booking {
    id: String,
    event: String,
    booked_at: DateTime<Utc>,
    start: Option<DateTime<Utc>>,
    end: Option<DateTime<Utc>>,
    status: String,
    cancelled: bool,
    why: Option<String>,
    guest: Guest,
}
#[derive(Debug, Default, Clone, PartialEq)]
struct Guest {
    email: Option<String>,
    /// None: the calendar doesn't say.
    no_show: Option<bool>,
    rescheduled: Option<bool>,
    utm: [Option<String>; 3],
}
fn time(v: &Value) -> Option<DateTime<Utc>> {
    Some(
        DateTime::parse_from_rfc3339(v.as_str()?.trim())
            .ok()?
            .with_timezone(&Utc),
    )
}
fn words(v: &Value, max: usize) -> Option<String> {
    let s = js::trim(v.as_str()?);
    (!s.is_empty()).then(|| js::slice(s, max))
}
fn email(v: &Value) -> Option<String> {
    words(v, 254)
        .map(|e| e.to_lowercase())
        .filter(|e| e.contains('@'))
}
fn booking(source: &str, b: &Value) -> Option<Booking> {
    let calendly = source == "calendly";
    let (id, event, at, start, end) = if calendly {
        (
            &b["uri"],
            &b["name"],
            &b["created_at"],
            &b["start_time"],
            &b["end_time"],
        )
    } else {
        (
            &b["uid"],
            &b["eventType"]["slug"],
            &b["createdAt"],
            &b["start"],
            &b["end"],
        )
    };
    let said = b["status"].as_str().unwrap_or("").to_lowercase();
    let cancelled = matches!(said.as_str(), "canceled" | "cancelled" | "rejected");
    let who = &b["attendees"][0];
    let guest = if calendly {
        Guest::default()
    } else {
        Guest {
            email: email(&who["email"]),
            no_show: who["absent"].as_bool(),
            rescheduled: Some(words(&b["rescheduledToUid"], 200).is_some()),
            utm: [None, None, None],
        }
    };
    Some(Booking {
        id: words(id, 500)?,
        event: words(event, 80).unwrap_or_default(),
        booked_at: time(at)?,
        start: time(start),
        end: time(end),
        // One word for the same thing: Calendly says active, Cal.com accepted.
        status: match said.as_str() {
            "active" | "accepted" => "booked".into(),
            "cancelled" => "canceled".into(),
            _ => said,
        },
        cancelled,
        why: words(
            if calendly {
                &b["cancellation"]["reason"]
            } else {
                &b["cancellationReason"]
            },
            300,
        ),
        guest,
    })
}
/// Who booked a Calendly call, from its own list of guests.
fn invitee(j: &Value) -> Option<Guest> {
    let g = j["collection"].as_array()?.first()?;
    let utm = |k: &str| words(&g["tracking"][k], 200);
    Some(Guest {
        email: email(&g["email"]),
        no_show: Some(!g["no_show"].is_null()),
        rescheduled: g["rescheduled"].as_bool(),
        utm: [utm("utm_source"), utm("utm_medium"), utm("utm_campaign")],
    })
}

/// Guests read in one go; the rest follow the next time, newest calls first.
const GUESTS: i64 = 40;
/// Calendly names the guest in a request of its own: once when the call is booked, once more after it was held (did they
/// come). What can't be read is tried again next time, and never stops the bookings being counted.
async fn guests(
    db: &PgPool,
    search: &crate::search::Search,
    co: &str,
    now: DateTime<Utc>,
) -> R<()> {
    let due: Vec<String> = sqlx::query_scalar(
        "select external_id from calendar_bookings where company_id = $1::uuid and source = 'calendly'
            and (invitee_read_at is null or (end_time < $2 - interval '1 hour' and invitee_read_at < end_time + interval '1 hour'))
          order by booked_at desc limit $3",
    )
    .bind(co)
    .bind(now)
    .bind(GUESTS)
    .fetch_all(db)
    .await?;
    for id in due {
        let j = match search
            .run_tool(
                co,
                "calendly",
                "CALENDLY_LIST_EVENT_INVITEES",
                &json!({ "event": id }),
            )
            .await
        {
            Ok(j) => j,
            Err(e) => {
                eprintln!("[calendar] calendly guests {co}: {}", e.message);
                return Ok(());
            }
        };
        let g = invitee(&j).unwrap_or_default();
        let [source, medium, campaign] = &g.utm;
        sqlx::query(
            "update calendar_bookings set invitee_email = coalesce($3, invitee_email), no_show = $4, rescheduled = $5, utm_source = $6, utm_medium = $7,
                    utm_campaign = $8, invitee_read_at = $9 where company_id = $1::uuid and source = 'calendly' and external_id = $2",
        )
        .bind(co)
        .bind(&id)
        .bind(&g.email)
        .bind(g.no_show)
        .bind(g.rescheduled)
        .bind(source)
        .bind(medium)
        .bind(campaign)
        .bind(now)
        .execute(db)
        .await?;
    }
    Ok(())
}

/// Read the signed-in calendars whose turn it is (`every`: not again before that; for every company at once, each
/// one's own choice on the Data page, once a day when it made none). The last 90 days each time, so a call
/// cancelled later stops counting.
pub async fn read_calendars(
    db: &PgPool,
    search: &crate::search::Search,
    company: Option<&str>,
    every: Duration,
    now: DateTime<Utc>,
) -> R<usize> {
    let due: Vec<(String, String)> = sqlx::query_as(
        "insert into calendar_reads (company_id, source, last_at)
         select c.company_id, c.tool_key, $3::timestamptz from connections c where c.tool_key in ('calendly', 'cal-com') and c.status = 'active' and ($1::text is null or c.company_id::text = $1)
         on conflict (company_id, source) do update set last_at = excluded.last_at
           where calendar_reads.last_at <= case when $1::text is null then $3::timestamptz - make_interval(mins => coalesce(calendar_reads.every_minutes, 1440) - 5) else $2::timestamptz end
         returning company_id::text, source",
    )
    .bind(company)
    .bind(now - every)
    .bind(now)
    .fetch_all(db)
    .await?;
    for (co, source) in &due {
        let from = now - Duration::days(BACK_DAYS);
        let via = crate::wh::store::sign_in_of(db, co, source).await;
        let got = calendar(search, co, source, from).await;
        let error = match &got {
            Ok(rows) => {
                // One transaction: a booking is one row under its own id, and what the calendar no longer has (deleted
                // there, or another account signed in now) stops counting.
                let mut tx = db.begin().await?;
                let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
                // Signed in anew and none of what was read before is there: another account, so its older bookings go too.
                let other: bool = sqlx::query_scalar(
                    "select coalesce(count(*) > 0 and not bool_or(external_id = any($4)), false)
                        and exists (select 1 from calendar_reads where company_id = $1::uuid and source = $2 and via is not null and via <> $5)
                       from calendar_bookings where company_id = $1::uuid and source = $2 and booked_at >= $3",
                )
                .bind(co)
                .bind(source)
                .bind(from)
                .bind(&ids)
                .bind(&via)
                .fetch_one(&mut *tx)
                .await?;
                for r in rows {
                    sqlx::query(
                        "insert into calendar_bookings (company_id, source, external_id, event, booked_at, cancelled, start_time, end_time, status, cancel_reason, invitee_email, no_show, rescheduled)
                         values ($1::uuid, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
                         on conflict (company_id, source, external_id) do update set event = excluded.event, booked_at = excluded.booked_at, cancelled = excluded.cancelled,
                           start_time = excluded.start_time, end_time = excluded.end_time, status = excluded.status, cancel_reason = excluded.cancel_reason,
                           invitee_email = coalesce(excluded.invitee_email, calendar_bookings.invitee_email), no_show = coalesce(excluded.no_show, calendar_bookings.no_show),
                           rescheduled = coalesce(excluded.rescheduled, calendar_bookings.rescheduled)",
                    )
                    .bind(co)
                    .bind(source)
                    .bind(&r.id)
                    .bind(&r.event)
                    .bind(r.booked_at)
                    .bind(r.cancelled)
                    .bind(r.start)
                    .bind(r.end)
                    .bind(&r.status)
                    .bind(&r.why)
                    .bind(&r.guest.email)
                    .bind(r.guest.no_show)
                    .bind(r.guest.rescheduled)
                    .execute(&mut *tx)
                    .await?;
                }
                sqlx::query(
                    "delete from calendar_bookings where company_id = $1::uuid and source = $2 and ($5 or booked_at >= $3) and not (external_id = any($4))",
                )
                .bind(co)
                .bind(source)
                .bind(from)
                .bind(&ids)
                .bind(other)
                .execute(&mut *tx)
                .await?;
                sqlx::query("update calendar_reads set via = coalesce($3, via), covers_from = case when $4 then null else covers_from end where company_id = $1::uuid and source = $2")
                    .bind(co)
                    .bind(source)
                    .bind(&via)
                    .bind(other)
                    .execute(&mut *tx)
                    .await?;
                tx.commit().await?;
                if source == "calendly" {
                    guests(db, search, co, now).await?;
                }
                None
            }
            Err(e) => {
                eprintln!("[calendar] {source} {co}: {e}");
                let name = source_name(source);
                Some(
                    if e.contains("403") || e.contains("401") || e.to_lowercase().contains("scope")
                    {
                        format!(
                            "{name} is signed in, but it didn't let me read the bookings. Connect it again and allow bookings, or count them somewhere else."
                        )
                    } else {
                        format!("{name} couldn't be read just now. It is tried again every hour")
                    },
                )
            }
        };
        sqlx::query(
            "update calendar_reads set last_error = $3, covers_from = case when $3::text is null then least(coalesce(covers_from, $4), $4) else covers_from end
              where company_id = $1::uuid and source = $2",
        )
        .bind(co)
        .bind(source)
        .bind(error)
        .bind(from)
        .execute(db)
        .await?;
    }
    Ok(due.len())
}
async fn calendar(
    search: &crate::search::Search,
    co: &str,
    source: &str,
    from: DateTime<Utc>,
) -> Result<Vec<Booking>, String> {
    let calendly = source == "calendly";
    let slug = if calendly {
        "CALENDLY_LIST_SCHEDULED_EVENTS"
    } else {
        "CAL_FETCH_ALL_BOOKINGS"
    };
    let since = from.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let mut out = vec![];
    let mut page = Value::Null;
    // 100 a page: ten thousand calls in 90 days is no sales calendar.
    for _ in 0..100 {
        let j = search
            .run_tool(co, source, slug, &json!({ "since": since, "page": page }))
            .await
            .map_err(|e| e.message)?;
        let rows = j[if calendly { "collection" } else { "data" }]
            .as_array()
            .ok_or("the answer had no bookings in it")?;
        out.extend(rows.iter().filter_map(|b| booking(source, b)));
        page = j["pagination"][if calendly {
            "next_page_token"
        } else {
            "nextCursor"
        }]
        .clone();
        if page.as_str().is_none_or(str::is_empty) {
            return Ok(out);
        }
    }
    Err("more bookings than can be read".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_booking_says_when_how_it_went_and_who() {
        let b = booking("cal-com", &json!({ "uid": "u1", "eventType": { "slug": "demo" }, "createdAt": "2026-12-20T10:00:00Z", "start": "2026-12-22T15:00:00Z",
            "end": "2026-12-22T15:30:00Z", "status": "accepted", "attendees": [{ "email": "Ann@Acme.com", "name": "Ann", "absent": true }] })).expect("booking");
        assert_eq!((b.status.as_str(), b.cancelled), ("booked", false));
        assert_eq!(b.guest.email.as_deref(), Some("ann@acme.com"));
        assert_eq!(b.guest.no_show, Some(true));
        assert!(b.start.is_some() && b.end > b.start);
        let b = booking("calendly", &json!({ "uri": "https://api.calendly.com/scheduled_events/E1", "name": "Demo", "created_at": "2026-12-20T10:00:00Z",
            "status": "canceled", "cancellation": { "reason": "Sick" } })).expect("booking");
        assert_eq!(
            (b.status.as_str(), b.cancelled, b.why.as_deref()),
            ("canceled", true, Some("Sick"))
        );
        assert_eq!(b.guest, Guest::default(), "asked for on its own");
        let g = invitee(&json!({ "collection": [{ "email": "bo@acme.com", "no_show": null, "rescheduled": false, "tracking": { "utm_source": "linkedin" } }] })).expect("guest");
        assert_eq!(
            (g.email.as_deref(), g.no_show, g.utm[0].as_deref()),
            (Some("bo@acme.com"), Some(false), Some("linkedin"))
        );
        assert!(booking("calendly", &json!({ "uri": "x" })).is_none());
    }
    #[test]
    fn goals_read_from_the_persons_words() {
        let g = |w: &str| guess(w).map(|k| k.key);
        assert_eq!(
            g("Get me 10 meetings with fintech marketing leaders"),
            Some("demos")
        );
        assert_eq!(g("Book more demos from LinkedIn"), Some("demos"));
        assert_eq!(g("Bring more visitors to our site"), Some("visits"));
        assert_eq!(g("The highest number of views on our posts"), Some("views"));
        // "leaders" isn't leads, "review" isn't views.
        assert_eq!(g("Write to marketing leaders"), None);
        assert_eq!(g("Review our pages"), None);
    }

    #[test]
    fn a_goal_is_kept_and_changed() {
        let m = norm(&json!({ "kind": "demos", "target": "10" }), None)
            .expect("a goal")
            .expect("said");
        assert_eq!(
            m,
            json!({ "kind": "demos", "name": "Demos booked", "target": 10.0 })
        );
        // Only the place: the goal stays. A new goal drops the old place and target.
        let m = norm(&json!({ "source": "ga|demo_booked" }), Some(&m))
            .expect("a goal")
            .expect("said");
        assert_eq!(
            (&m["kind"], &m["source"], &m["target"]),
            (&json!("demos"), &json!("ga|demo_booked"), &json!(10.0))
        );
        let v = norm(&json!({ "kind": "views" }), Some(&m))
            .expect("a goal")
            .expect("said");
        assert_eq!(v, json!({ "kind": "views", "name": "Post views" }));
        assert_eq!(
            norm(&json!({ "name": "Partners signed" }), None)
                .expect("a goal")
                .expect("said")["kind"],
            "other"
        );
        assert!(norm(&json!({ "kind": "demos", "source": "a spreadsheet" }), None).is_err());
        assert_eq!(norm(&json!({}), None), Ok(None));
    }

    #[test]
    fn the_check_in_leads_with_the_goal() {
        let l = check_line(
            &json!({ "name": "Demos booked", "now": 6.0, "before": 4.0, "target": 10.0 }),
        );
        assert_eq!(
            l,
            " Demos booked since it started: 6 of 10 (the same time before: 4)."
        );
        assert!(
            check_line(&json!({ "name": "Demos booked", "told": true, "due": true }))
                .contains("the number for demos booked")
        );
    }
}
