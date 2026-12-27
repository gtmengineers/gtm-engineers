//! LinkedIn and the newsletter (the app's `pipeline/engine/gtm-tools.ts`): read the voice, the week's slots and what's
//! planned; save posts and issues the AI wrote as drafts for the person's review. Same record the screens use
//! (company_state "gtm"). Posting, scheduling and sending stay with the person.

use super::{Out, T, db, list_mut, load_doc, max_len, min_len, opt_str, req_str, text};
use chrono::{Datelike, Duration, TimeZone, Utc};
use gtm_areas::toolkit::js::{self, truthy};
use serde_json::{Value, json};

pub const NAMES: &[&str] = &[
    "social_get",
    "social_post_save",
    "newsletter_get",
    "newsletter_issue_save",
];

fn arr(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn st(v: &Value) -> String {
    js::string(v)
}

/// `toLocaleString("en-US", { day, month: "short", hour, minute: "2-digit", timeZone: "America/New_York" })`:
/// "Dec 22, 2:05 PM".
fn stamp() -> String {
    let tz = gtm_areas::schedules::timing::valid_tz(Some("America/New_York"));
    let now = Utc::now();
    let off = jiff::Timestamp::from_millisecond(now.timestamp_millis())
        .map_or(0, |t| i64::from(tz.to_offset(t).seconds()));
    let t = now + Duration::seconds(off);
    let h = t.format("%I").to_string();
    format!(
        "{} {}, {}:{} {}",
        t.format("%b"),
        t.day(),
        h.trim_start_matches('0'),
        t.format("%M"),
        t.format("%p")
    )
}

async fn voice(t: &T<'_>) -> Result<(Value, Value), String> {
    let r: Option<(Option<String>, Option<String>)> = sqlx::query_as(
        "select doc->'context'->>'voice', doc->'context'->>'company' from company_state where company_id::text = $1 and key = 'search'",
    )
    .bind(t.co)
    .fetch_optional(t.db())
    .await
    .map_err(db)?;
    let (v, c) = r.unwrap_or_default();
    Ok((
        v.map_or(Value::Null, Value::from),
        c.map_or(Value::Null, Value::from),
    ))
}

/// Change the agents' document (version bump, so an open browser takes the newer copy).
async fn edit<R>(
    t: &T<'_>,
    change: impl FnOnce(&mut Value) -> Result<R, String>,
) -> Result<R, String> {
    super::edit_doc(t, "gtm", Some(json!({})), |g| {
        if !g.is_object() {
            *g = json!({});
        }
        for (k, list) in [("social", "posts"), ("newsletter", "issues")] {
            let mut o = json!({ list: [] });
            if let Some(m) = g[k].as_object() {
                for (a, b) in m {
                    o[a] = b.clone();
                }
            }
            if o[list].is_null() {
                o[list] = json!([]);
            }
            g[k] = o;
        }
        change(g)
    })
    .await
}

/// The next free posting time for an account: its weekly slots, else weekdays at 9:00 New York time (as the app
/// counts it: the day in the local zone, then 9:00 + 5 hours UTC).
pub(crate) fn next_slot(g: &Value, account: &str) -> String {
    let taken: Vec<String> = arr(&g["social"]["posts"])
        .iter()
        .filter(|p| p["state"] != "skipped" && p["state"] != "posted")
        .map(|p| st(&p["slot"]))
        .collect();
    let mut slots: Vec<(u32, String)> = arr(&g["social"]["slots"])
        .iter()
        .filter(|s| s["account"] == json!(account))
        .map(|s| (s["day"].as_u64().unwrap_or(9) as u32, st(&s["time"])))
        .collect();
    if slots.is_empty() {
        slots = (1..=5).map(|d| (d, "09:00".to_owned())).collect();
    }
    let now = chrono::Local::now();
    for add in 1..60 {
        let d = now + Duration::days(add);
        for (day, time) in &slots {
            if d.weekday().num_days_from_sunday() != *day {
                continue;
            }
            let mut hm = time.split(':').map(|x| x.parse::<i64>().unwrap_or(0));
            let (h, m) = (hm.next().unwrap_or(0), hm.next().unwrap_or(0));
            // The day it is here, the same day the weekday check used (from India after 5:30 am the UTC
            // date was the day before, so "Monday" posts landed on Sunday).
            let date = d.date_naive();
            let Some(base) = date.and_hms_opt(0, 0, 0) else {
                continue;
            };
            let at = Utc.from_utc_datetime(&base) + Duration::hours(h + 5) + Duration::minutes(m);
            let at = at.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
            if !taken.contains(&at) {
                return at;
            }
        }
    }
    (Utc::now() + Duration::days(1))
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}

fn post_view(t: &T, p: &Value) -> Value {
    let text: String = st(&p["text"])
        .encode_utf16()
        .take(280)
        .collect::<Vec<_>>()
        .pipe(|u| String::from_utf16_lossy(&u));
    json!({ "post_id": p["id"], "title": p["title"], "account": p["account"], "state": p["state"],
        "slot": if p["slot"].is_null() { Value::Null } else { p["slot"].clone() }, "text": text, "url": t.link("/social/posts") })
}
fn issue_view(t: &T, i: &Value) -> Value {
    json!({ "issue_id": i["id"], "no": i["no"], "subject": i["subject"], "state": i["state"],
        "send_at": if truthy(&i["sendAt"]) { i["sendAt"].clone() } else { Value::Null }, "url": t.link(&format!("/newsletter/i/{}", st(&i["id"]))) })
}

trait Pipe: Sized {
    fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R {
        f(self)
    }
}
impl<T> Pipe for T {}

async fn social_get(t: &T<'_>) -> Out {
    let g = load_doc(t, "gtm").await?.unwrap_or_else(|| json!({}));
    let s = &g["social"];
    let (company_voice, _) = voice(t).await?;
    let mut accounts = vec![json!("page"), json!("profile")];
    accounts.extend(
        arr(&s["people"])
            .iter()
            .filter(|p| p["id"] != "profile")
            .map(|p| p["id"].clone()),
    );
    let posts: Vec<Value> = arr(&s["posts"])
        .iter()
        .filter(|p| p["state"] != "skipped")
        .collect::<Vec<_>>()
        .pipe(|v| {
            let skip = v.len().saturating_sub(30);
            v.into_iter().skip(skip).map(|p| post_view(t, p)).collect()
        });
    Ok(json!({
        "company_voice": company_voice, "voice": if s["voice"].is_null() { Value::Null } else { s["voice"].clone() }, "accounts": accounts,
        "slots": if s["slots"].is_null() { json!([]) } else { s["slots"].clone() },
        "connected": { "page": truthy(&s["accounts"]["page"]["connected"]), "profile": truthy(&s["accounts"]["profile"]["connected"]) },
        "posts": posts, "url": t.link("/social"),
    }))
}

async fn post_save(t: &T<'_>, a: &Value) -> Out {
    let text = req_str(t, a, "text")?.to_owned();
    min_len(t, "text", &text, 40)?;
    max_len(t, "text", &text, 3000)?;
    let title = opt_str(t, a, "title")?.map(str::to_owned);
    let account = opt_str(t, a, "account")?.map(str::to_owned);
    let slot = opt_str(t, a, "slot")?.map(str::to_owned);
    let first = opt_str(t, a, "first_comment")?.map(str::to_owned);
    let id = opt_str(t, a, "post_id")?.map(str::to_owned);
    let by = t.who.unwrap_or("your AI").to_owned();
    let p = edit(t, |g| {
        let found = id.as_ref().and_then(|id| arr(&g["social"]["posts"]).iter().position(|x| x["id"] == json!(id)));
        if let (Some(id), None) = (&id, found) {
            return Err(format!("No post with id \"{id}\" · social_get lists them"));
        }
        if let Some(i) = found {
            let s = &g["social"]["posts"][i]["state"];
            if s == "scheduled" || s == "posted" {
                return Err("That post is already scheduled or posted · save a new one instead".into());
            }
        }
        let account = account.clone().or_else(|| found.map(|i| st(&g["social"]["posts"][i]["account"]))).unwrap_or_else(|| "page".into());
        let i = match found {
            Some(i) => i,
            None => {
                let first_line: String = text.split('\n').next().unwrap_or("").encode_utf16().take(60).collect::<Vec<_>>().pipe(|u| String::from_utf16_lossy(&u));
                let p = json!({ "id": super::uid(), "title": title.clone().unwrap_or(first_line), "angle": "ai", "from": "Your AI", "pillar": "Your AI",
                    "kind": "text", "account": account, "text": "", "state": "review", "slot": slot.clone().unwrap_or_else(|| next_slot(g, &account)),
                    "flags": [], "log": [] });
                let posts = list_mut(&mut g["social"], "posts");
                posts.push(p);
                posts.len() - 1
            }
        };
        let p = &mut g["social"]["posts"][i];
        p["text"] = json!(text);
        p["state"] = json!("review");
        // Moved to someone else: who it was going out as no longer holds.
        if p["account"] != json!(account)
            && let Some(o) = p.as_object_mut()
        {
            o.shift_remove("postAs");
        }
        p["account"] = json!(account);
        if let Some(x) = &title {
            p["title"] = json!(x);
        }
        if let Some(x) = &slot {
            p["slot"] = json!(x);
        }
        if let Some(x) = &first {
            p["firstComment"] = json!(x);
        }
        list_mut(p, "log").insert(0, json!({ "at": stamp(), "text": format!("Written by {by} · waiting for your review") }));
        Ok(p.clone())
    })
    .await?;
    Ok(super::merge(
        post_view(t, &p),
        json!({ "waiting_on_person": true, "next": "Tell the person it's in Social for review" }),
    ))
}

async fn newsletter_get(t: &T<'_>) -> Out {
    let g = load_doc(t, "gtm").await?.unwrap_or_else(|| json!({}));
    let n = &g["newsletter"];
    let nn = |v: &Value| if v.is_null() { Value::Null } else { v.clone() };
    let issues: Vec<Value> = arr(&n["issues"]).iter().collect::<Vec<_>>().pipe(|v| {
        let skip = v.len().saturating_sub(12);
        v.into_iter().skip(skip).map(|i| issue_view(t, i)).collect()
    });
    let from = if truthy(&n["fromName"]) {
        json!(format!("{} <{}>", st(&n["fromName"]), st(&n["fromEmail"])))
    } else {
        Value::Null
    };
    Ok(
        json!({ "tool": nn(&n["tool"]["name"]), "audience": nn(&n["tool"]["audience"]), "cadence": nn(&n["cadence"]), "from": from,
        "sections": nn(&n["sections"]), "issues": issues, "company_voice": voice(t).await?.0, "url": t.link("/newsletter") }),
    )
}

async fn issue_save(t: &T<'_>, a: &Value) -> Out {
    let subject = req_str(t, a, "subject")?.to_owned();
    max_len(t, "subject", &subject, 120)?;
    let preview = req_str(t, a, "preview")?.to_owned();
    max_len(t, "preview", &preview, 160)?;
    let md = req_str(t, a, "markdown")?.to_owned();
    min_len(t, "markdown", &md, 200)?;
    let id = opt_str(t, a, "issue_id")?.map(str::to_owned);
    let by = t.who.unwrap_or("your AI").to_owned();
    let i = edit(t, |g| {
        let found = id.as_ref().and_then(|id| arr(&g["newsletter"]["issues"]).iter().position(|x| x["id"] == json!(id)));
        if let (Some(id), None) = (&id, found) {
            return Err(format!("No issue with id \"{id}\" · newsletter_get lists them"));
        }
        if let Some(i) = found {
            let s = &g["newsletter"]["issues"][i]["state"];
            if s == "scheduled" || s == "sent" {
                return Err("That issue is already scheduled or sent · save a new one instead".into());
            }
        }
        let i = match found {
            Some(i) => i,
            None => {
                let no = arr(&g["newsletter"]["issues"]).iter().filter_map(|x| x["no"].as_f64()).fold(0.0, f64::max) + 1.0;
                let n = &g["newsletter"];
                let count = if n["tool"]["count"].is_null() { json!(0) } else { n["tool"]["count"].clone() };
                let s = |v: &Value| if v.is_null() { json!("") } else { v.clone() };
                let issue = json!({ "id": super::uid(), "no": no as i64, "subject": "", "preview": "", "subjectOptions": [], "to": { "segment": "Everyone", "count": count },
                    "from": { "name": s(&n["fromName"]), "email": s(&n["fromEmail"]) }, "sendAt": "", "state": "review",
                    "plan": { "lead": "", "items": [], "cta": "" }, "blocks": [], "flags": [], "log": [] });
                let list = list_mut(&mut g["newsletter"], "issues");
                list.push(issue);
                list.len() - 1
            }
        };
        let i = &mut g["newsletter"]["issues"][i];
        let mut mk = super::uid;
        i["subject"] = json!(subject);
        i["preview"] = json!(preview);
        i["blocks"] = json!(text::issue_blocks(&md, &mut mk));
        i["state"] = json!("review");
        list_mut(i, "log").insert(0, json!({ "at": stamp(), "text": format!("Written by {by} · waiting for your review") }));
        Ok(i.clone())
    })
    .await?;
    Ok(super::merge(
        issue_view(t, &i),
        json!({ "blocks": arr(&i["blocks"]).len(), "waiting_on_person": true, "next": "Tell the person it's in Newsletter for review" }),
    ))
}

pub async fn run(t: &T<'_>, a: &Value) -> Out {
    match t.name {
        "social_get" => social_get(t).await,
        "social_post_save" => post_save(t, a).await,
        "newsletter_get" => newsletter_get(t).await,
        "newsletter_issue_save" => issue_save(t, a).await,
        _ => Err(format!("Unknown tool {}", t.name)),
    }
}
