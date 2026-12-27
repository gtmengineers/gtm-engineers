//! Outbound's, LinkedIn's, Newsletter's and PR's buttons (the app's `pipeline/actions/outbound.ts`, `media.ts` and the
//! group's part of `next-steps.ts`): each queues its job (`outbound_jobs.rs`) or writes the company's records at once
//! (approvals, a saved list, a saved plan, a post's text, a dismissed story idea). Sending, posting and finding run in
//! the jobs, where outward and paid calls stay behind the switches.
use super::work::put_need;
use super::{AErr, AR, Cx, bad, g, spread, sv};
#[cfg(test)]
use gtm_areas::b::frame_company::DEMO_COMPANY_ID;
use gtm_areas::b::jobs::{Opts, enqueue};
use gtm_areas::b::outbound_data::slug;
use gtm_areas::b::records::{self, Rec};
use gtm_areas::toolkit::js;
use serde_json::{Map, Value, json};

/// Every action here (all need an editor).
pub const NAMES: &[&str] = &[
    "outbound.enrich",
    "outbound.approveDrafts",
    "outbound.send",
    "outbound.pollReplies",
    "outbound.saveCampaignPlan",
    "outbound.approveCampaignPlan",
    "outbound.findLeads",
    "outbound.saveFound",
    "linkedin.planWeek",
    "linkedin.writePost",
    "linkedin.approvePost",
    "linkedin.savePost",
    "linkedin.publishDue",
    "newsletter.plan",
    "newsletter.send",
    "pr.findIdeas",
    "pr.findJournalists",
    "pr.findPodcasts",
    "pr.dismissIdea",
    "pr.restoreIdea",
    "pr.checkCoverage",
];

/// A real company's Newsletter and PR live in their own stores (the app's `pipeline/b/own-store.ts`): these demo-style
/// jobs refuse for any company but the demo one, saying which panel does the job.
pub fn refuse_real(company: &str, where_: &str) -> Result<(), String> {
    // The demo stores are made up: the demo company's alone, and never in a live app.
    if gtm_areas::b::frame_company::stand_in_ok(company, gtm_areas::outbound::wf::app_live()) {
        Ok(())
    } else {
        Err(format!(
            "Do this in {where_}: it uses your own data and asks first"
        ))
    }
}
fn refuse(cx: &Cx<'_>, where_: &str) -> Result<(), AErr> {
    refuse_real(cx.co(), where_).map_err(AErr::Bad)
}

/// The longest brief a person can give a post, a week's plan or an issue.
const BRIEF_MAX: usize = 10_000;
/// What the person asked for, whole: one that's too long is said, never cut.
fn brief_of(b: &Value) -> Result<Option<String>, AErr> {
    let t = js::trim(&sv(g(b, "about"))).to_owned();
    let n = t.chars().count();
    if n > BRIEF_MAX {
        return Err(bad(format!(
            "Keep the brief under 10,000 characters: it has {n}. Nothing was written"
        )));
    }
    Ok((!t.is_empty()).then_some(t))
}
/// How many, when said: a whole number from 1 to `most`; another is said, never swapped.
fn count_of(b: &Value, k: &str, most: i64) -> Result<Option<i64>, AErr> {
    let v = g(b, k);
    if v.is_null() {
        return Ok(None);
    }
    let n = js::to_number(v);
    if n.is_nan() || n.fract() != 0.0 || n < 1.0 || n > most as f64 {
        return Err(bad(format!("Say how many: a number from 1 to {most}")));
    }
    Ok(Some(n as i64))
}
fn date_of(b: &Value, k: &str) -> Result<Option<String>, AErr> {
    super::chat_tools::day_of(b, k)
        .map(|d| d.map(|d| d.to_string()))
        .map_err(AErr::Bad)
}

/// Queue a job for the person who clicked: `{ jobId }`.
async fn job(cx: &Cx<'_>, kind: &str, input: Value) -> AR {
    let (id, _) = enqueue(
        cx.db(),
        cx.co(),
        kind,
        &input,
        Opts {
            user_id: cx.user_id(),
            ..Default::default()
        },
    )
    .await?;
    Ok(json!({ "jobId": id }))
}

/// `Array.isArray(v) ? v.map(String) : null`.
fn strings(v: &Value) -> Option<Vec<String>> {
    v.as_array().map(|a| a.iter().map(js::string).collect())
}
/// `{ ...value, k: v }`, as a `{ value }` doc.
fn with(value: &Value, k: &str, v: Value) -> Value {
    let mut m = Map::new();
    spread(&mut m, value);
    m.insert(k.into(), v);
    json!({ "value": m })
}
/// The most people or companies one search takes (what a big import takes too).
pub const FIND_MAX: f64 = gtm_areas::outbound::search::MAX_IMPORT;
/// How many people or companies to find: the number asked for (25 when none was said). One this can't do is said,
/// never swapped for another.
pub fn limit_of(v: &Value) -> Result<f64, String> {
    let n = if v.is_null() {
        25.0
    } else {
        js::to_number(v).round()
    };
    if n.is_nan() || n < 1.0 {
        return Err("Say how many to find: a number from 1".into());
    }
    if n > FIND_MAX {
        return Err("One search finds up to 50,000: ask for fewer, or split it".into());
    }
    Ok(n)
}

/// Now in the company's time zone, `toLocaleString("en-US", { month: "short", day: "numeric", … })`: "Dec 21" and, with `time`,
/// "Dec 21, 3:05 PM".
async fn local_now(cx: &Cx<'_>, time: bool) -> String {
    use chrono::{Datelike, Timelike};
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let ms = chrono::Utc::now().timestamp_millis();
    let off = gtm_areas::b::schedules::offset_min(
        &gtm_areas::schedules::cards::tz_of(cx.db(), cx.co()).await,
        ms,
    );
    let t = chrono::DateTime::from_timestamp_millis(ms + off * 60_000).unwrap_or_default();
    let day = format!("{} {}", MONTHS[t.month0() as usize], t.day());
    if !time {
        return day;
    }
    let h = t.hour() % 12;
    format!(
        "{day}, {}:{:02} {}",
        if h == 0 { 12 } else { h },
        t.minute(),
        if t.hour() < 12 { "AM" } else { "PM" }
    )
}

pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    let (db, co) = (cx.db(), cx.co());
    match name {
        "outbound.enrich" => {
            let input = match strings(g(b, "ids")) {
                Some(ids) => json!({ "ids": ids }),
                None => json!({}),
            };
            job(cx, "outbound.enrich", input).await
        }
        // Review 2: a person approves; nothing is sent until outbound.send.
        "outbound.approveDrafts" => {
            let want = strings(g(b, "ids"));
            let rows = records::of_kind(db, co, "outbound.DRAFTS").await?;
            let pick: Vec<Rec> = rows
                .iter()
                .filter(|r| {
                    let v = &r.doc["value"];
                    match &want {
                        Some(w) => v["id"].as_str().is_some_and(|id| w.iter().any(|x| x == id)),
                        None => v["state"].as_str() == Some("ready"),
                    }
                })
                .map(|r| Rec {
                    key: r.key.clone(),
                    doc: with(&r.doc["value"], "state", json!("approved")),
                    sort: r.sort,
                })
                .collect();
            records::put(db, co, "outbound", "outbound.DRAFTS", &pick, false).await?;
            Ok(json!({ "approved": pick.len() }))
        }
        "outbound.send" => {
            let c = g(b, "campaign");
            let campaign = if c.is_null() {
                "Legal ops Q1".to_owned()
            } else {
                js::string(c)
            };
            job(cx, "outbound.send", json!({ "campaign": campaign })).await
        }
        "outbound.pollReplies" => job(cx, "outbound.pollReplies", json!({})).await,
        // The campaign editor: a saved plan is a new version (newest first).
        "outbound.saveCampaignPlan" => {
            let Some(steps) = g(b, "steps").as_array() else {
                return Err(bad("Nothing to save"));
            };
            let was = records::get(db, co, "outbound.CAMPAIGN_PLAN_SAVED", "=")
                .await?
                .map(|d| d["value"].clone())
                .filter(|v| !v.is_null());
            // Nothing saved yet: v1 is the first save.
            let (base_name, versions) = match &was {
                Some(w) => {
                    let Some(vs) = w["versions"].as_array() else {
                        return Err(AErr::Other(
                            "Cannot read properties of undefined (reading 'length')".into(),
                        ));
                    };
                    (w["name"].clone(), vs.clone())
                }
                None => {
                    let n = js::slice(js::trim(&sv(g(b, "name"))), 80);
                    (
                        json!(if n.is_empty() {
                            "Campaign plan".into()
                        } else {
                            n
                        }),
                        vec![],
                    )
                }
            };
            let label = format!("v{}", versions.len() + 1);
            let by = cx.who().split(' ').next().unwrap_or("").to_owned();
            let mut all = vec![
                json!({ "id": label, "label": label, "when": local_now(cx, true).await, "by": by }),
            ];
            all.extend(versions);
            let mut v = Map::new();
            if !base_name.is_null() {
                v.insert("name".into(), base_name);
            }
            v.insert("steps".into(), Value::Array(steps.clone()));
            v.insert("versions".into(), Value::Array(all));
            let rec = Rec {
                key: "=".into(),
                doc: json!({ "value": v }),
                sort: 0,
            };
            records::put(
                db,
                co,
                "outbound",
                "outbound.CAMPAIGN_PLAN_SAVED",
                &[rec],
                false,
            )
            .await?;
            Ok(json!({ "ok": true, "version": label }))
        }
        "outbound.approveCampaignPlan" => {
            let name = records::get(db, co, "outbound.CAMPAIGN_PLAN_SAVED", "=")
                .await?
                .map(|d| d["value"]["name"].clone())
                .filter(|v| !v.is_null())
                .map_or_else(|| "Campaign plan".to_owned(), |v| js::string(&v));
            put_need(cx, &json!({
                "id": "campaign-plan:approved", "agent": "outbound", "grp": "done", "title": format!("Campaign plan approved: {name}"),
                "sub": format!("By {} · your AI writes 5 samples first", cx.who()), "source": "plan",
            }))
            .await?;
            Ok(json!({ "ok": true }))
        }
        "outbound.findLeads" => {
            let mut input = Map::new();
            if js::truthy(g(b, "icp")) {
                input.insert("icp".into(), json!(js::string(g(b, "icp"))));
            }
            input.insert(
                "mode".into(),
                json!(if g(b, "mode").as_str() == Some("companies") {
                    "companies"
                } else {
                    "people"
                }),
            );
            input.insert(
                "limit".into(),
                js::jnum(limit_of(g(b, "limit")).map_err(AErr::Bad)?),
            );
            // The filters the person approved on the card: exactly what is searched.
            for k in ["filters", "name"] {
                if js::truthy(g(b, k)) {
                    input.insert(k.into(), g(b, k).clone());
                }
            }
            job(cx, "outbound.find", Value::Object(input)).await
        }
        "outbound.saveFound" => save_found(cx, b).await,
        // The voice the LinkedIn screens keep, short fields only.
        "linkedin.planWeek" => {
            let v = g(b, "voice");
            let mut input = if js::truthy(v) && (v.is_object() || v.is_array()) {
                let t = |x: &Value| js::slice(&sv(x), 400);
                let pillars: Vec<Value> = g(v, "pillars")
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .take(8)
                            .map(|x| json!(js::slice(&js::string(x), 60)))
                            .collect()
                    })
                    .unwrap_or_default();
                json!({ "voice": { "about": t(g(v, "about")), "audience": t(g(v, "audience")), "tone": t(g(v, "tone")), "pillars": pillars } })
            } else {
                json!({})
            };
            if let Some(t) = brief_of(b)? {
                input["about"] = json!(t);
            }
            if let Some(n) = count_of(b, "count", 100)? {
                input["count"] = json!(n);
            }
            for k in ["from", "to"] {
                if let Some(d) = date_of(b, k)? {
                    input[k] = json!(d);
                }
            }
            job(cx, "linkedin.planWeek", input).await
        }
        "linkedin.writePost" => {
            let mut input = Map::new();
            if js::truthy(g(b, "id")) {
                input.insert("id".into(), json!(js::string(g(b, "id"))));
            }
            if let Some(t) = brief_of(b)? {
                input.insert("about".into(), json!(t));
            }
            // The chat it was asked in: the writer reads it (when it is this person's).
            if js::truthy(g(b, "fromChat")) {
                input.insert("fromChat".into(), json!(sv(g(b, "fromChat"))));
            }
            job(cx, "linkedin.writePost", Value::Object(input)).await
        }
        "linkedin.approvePost" => {
            let rows = records::of_kind(db, co, "linkedin.WEEK").await?;
            let id = sv(g(b, "id"));
            let Some(r) = rows
                .iter()
                .find(|x| js::strict_eq(&x.doc["value"]["id"], &json!(id)))
            else {
                return Err(bad("No such post"));
            };
            let status = r.doc["value"]["status"].as_str();
            if status == Some("Scheduled") {
                return Ok(json!({ "ok": true, "status": "Scheduled" }));
            }
            if status != Some("To approve") {
                return Err(bad("It isn't waiting for a yes"));
            }
            let rec = Rec {
                key: r.key.clone(),
                doc: with(&r.doc["value"], "status", json!("Scheduled")),
                sort: r.sort,
            };
            records::put(db, co, "linkedin", "linkedin.WEEK", &[rec], false).await?;
            Ok(json!({ "ok": true, "status": "Scheduled" }))
        }
        "linkedin.savePost" => {
            let id = sv(g(b, "id"));
            let text = js::slice(&sv(g(b, "text")), 3000);
            if id.is_empty() {
                return Err(bad("Which post?"));
            }
            let was = records::get(db, co, "linkedin.POST_TEXT", "=")
                .await?
                .map(|d| d["value"].clone())
                .unwrap_or(Value::Null);
            let mut m = Map::new();
            spread(&mut m, &was);
            m.insert(id, json!(text));
            let rec = Rec {
                key: "=".into(),
                doc: json!({ "value": m }),
                sort: 0,
            };
            records::put(db, co, "linkedin", "linkedin.POST_TEXT", &[rec], false).await?;
            Ok(json!({ "ok": true }))
        }
        "linkedin.publishDue" => job(cx, "linkedin.publishDue", json!({})).await,
        // A draft is not a send: any company can start one (only sending waits for a yes).
        "newsletter.plan" => {
            let mut input = json!({});
            if let Some(t) = brief_of(b)? {
                input["about"] = json!(t);
            }
            if let Some(n) = count_of(b, "items", 50)? {
                input["items"] = json!(n);
            }
            if let Some(d) = date_of(b, "date")? {
                input["date"] = json!(d);
            }
            let said = |k: &str| js::trim(&js::string(&b[k])).to_owned();
            if js::truthy(&b["time"]) {
                let t = said("time");
                let hm = chrono::NaiveTime::parse_from_str(&t, "%H:%M").map_err(|_| {
                    bad(format!("“{t}” isn't a time: give time as HH:MM, 24 hours"))
                })?;
                input["time"] = json!(hm.format("%H:%M").to_string());
            }
            if js::truthy(&b["issue"]) {
                input["issue"] = json!(said("issue"));
            }
            job(cx, "newsletter.plan", input).await
        }
        "newsletter.send" => {
            refuse(
                cx,
                "Newsletter › Issues (an issue goes into your own Mailchimp or Kit from its page)",
            )?;
            job(cx, "newsletter.send", json!({})).await
        }
        // A real company: the same live news scan / byline search as its PR panels (paid: the chat asks first).
        "pr.findIdeas" => job(cx, "pr.findIdeas", json!({})).await,
        "pr.findJournalists" => {
            let topic = js::slice(js::trim(&sv(g(b, "topic"))), 80);
            job(cx, "pr.findJournalists", json!({ "topic": topic })).await
        }
        "pr.findPodcasts" => {
            refuse(cx, "PR › Podcasts")?;
            job(cx, "pr.findPodcasts", json!({})).await
        }
        "pr.dismissIdea" => {
            let id = sv(g(b, "id"));
            let mut list = dismissed(cx).await?;
            if !list.contains(&id) {
                list.push(id.clone());
            }
            records::put(db, co, "pr", "pr.DISMISSED", &[one(&list)], false).await?;
            Ok(json!({ "dismissed": id }))
        }
        "pr.restoreIdea" => {
            let id = sv(g(b, "id"));
            let list: Vec<String> = dismissed(cx)
                .await?
                .into_iter()
                .filter(|x| *x != id)
                .collect();
            records::put(db, co, "pr", "pr.DISMISSED", &[one(&list)], false).await?;
            Ok(json!({ "restored": id }))
        }
        "pr.checkCoverage" => {
            refuse(cx, "PR › Coverage")?;
            job(cx, "pr.checkCoverage", json!({})).await?;
            Ok(json!({ "checking": true, "readyIn": "about a minute" }))
        }
        _ => Err(AErr::Other(format!("{name} isn't an Outbound action"))),
    }
}

/// The story ideas set aside (`pr.DISMISSED`), each once, in order.
async fn dismissed(cx: &Cx<'_>) -> Result<Vec<String>, AErr> {
    let v = records::get(cx.db(), cx.co(), "pr.DISMISSED", "=")
        .await?
        .map(|d| d["value"].clone())
        .unwrap_or(Value::Null);
    let mut out: Vec<String> = vec![];
    for x in v.as_array().into_iter().flatten() {
        let s = js::string(x);
        if !out.contains(&s) {
            out.push(s);
        }
    }
    Ok(out)
}
fn one(list: &[String]) -> Rec {
    Rec {
        key: "=".into(),
        doc: json!({ "value": list }),
        sort: 0,
    }
}

/// Save what outbound.find found as a new list: its people as leads, the list on Lists.
async fn save_found(cx: &Cx<'_>, b: &Value) -> AR {
    let (db, co) = (cx.db(), cx.co());
    let name = js::slice(js::trim(&sv(g(b, "name"))), 80);
    if name.is_empty() {
        return Err(bad("Name the list"));
    }
    let found: Vec<Value> = records::of_kind(db, co, "outbound.FOUND")
        .await?
        .into_iter()
        .map(|r| r.doc["value"].clone())
        .collect();
    if found.is_empty() {
        return Err(bad("Find leads first"));
    }
    let stamp = radix36(chrono::Utc::now().timestamp_millis());
    let tail: String = stamp.chars().skip(stamp.len().saturating_sub(4)).collect();
    let id = format!("{}-{tail}", slug(&name));
    let have = records::of_kind(db, co, "outbound.LEADS").await?.len();
    let leads: Vec<Rec> = found
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let key = format!("{id}-{}", js::tpl(&l["id"]));
            let mut m = Map::new();
            spread(&mut m, l);
            m.insert("id".into(), json!(key));
            m.insert("segment".into(), json!(name));
            Rec {
                key,
                doc: json!({ "value": m }),
                sort: (have + i) as i32,
            }
        })
        .collect();
    records::put(db, co, "outbound", "outbound.LEADS", &leads, false).await?;
    let lists = records::of_kind(db, co, "outbound.LISTS").await?.len();
    let mut v = Map::new();
    for (k, x) in [
        ("id", json!(id)),
        ("name", json!(name)),
        ("rows", json!(found.len())),
        ("cols", json!(6)),
        ("lastRun", json!(local_now(cx, false).await)),
        ("spent", json!("$0.00")),
        ("icp", found[0]["segment"].clone()),
        ("owner", json!(cx.who())),
    ] {
        if !x.is_null() {
            v.insert(k.into(), x);
        }
    }
    let rec = Rec {
        key: id.clone(),
        doc: json!({ "value": v }),
        sort: lists as i32,
    };
    records::put(db, co, "outbound", "outbound.LISTS", &[rec], false).await?;
    Ok(json!({ "ok": true, "listId": id, "rows": found.len() }))
}

/// `n.toString(36)`.
fn radix36(mut n: i64) -> String {
    const D: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    if n == 0 {
        return "0".into();
    }
    let mut out = vec![];
    while n > 0 {
        out.push(D[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_the_number_asked_for() {
        assert_eq!(limit_of(&Value::Null), Ok(25.0));
        assert_eq!(limit_of(&json!(2)), Ok(2.0));
        assert_eq!(limit_of(&json!("500")), Ok(500.0));
        assert!(limit_of(&json!("x")).is_err());
        assert!(limit_of(&json!(0)).is_err());
        assert!(limit_of(&json!(50_001)).is_err(), "said, never cut");
    }
    #[test]
    fn base36() {
        // node: (1766300000000).toString(36)
        assert_eq!(radix36(1_766_300_000_000), "mjfdeygw");
        assert_eq!(radix36(35), "z");
    }
    #[test]
    fn only_the_demo_company_runs_the_demo_stores() {
        assert!(refuse_real(DEMO_COMPANY_ID, "PR › Coverage").is_ok());
        assert_eq!(
            refuse_real("x", "PR › Coverage").err().as_deref(),
            Some("Do this in PR › Coverage: it uses your own data and asks first")
        );
    }
}
