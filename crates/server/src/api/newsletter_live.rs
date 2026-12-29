//! `/api/newsletter`: the customer's own Mailchimp or Kit, through their connection (the app's
//! app/api/newsletter/route.ts + pipeline/newsletter/send.ts). Reads their lists and segments, puts an approved issue
//! in as a draft or a scheduled campaign, sends a test (Mailchimp), takes it off the schedule and reads the results.
//! Nothing here claims a send: every answer is what the tool said. Errors name only the customer's own tool.
//!   GET  ?what=audiences                → { tool, name, lists, segments } ({ tool: null } when neither is connected)
//!   GET  ?what=report&tool=&campaign=   → { report } (null until it has gone out)
//!   POST { action: push | test | unschedule, tool, … }

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::search::gsc::{ToolError, dig};
use gtm_auth::member::{Access, Member};
use gtm_db::effects::{self, Act, Fail, Key, Who};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::LazyLock};

type R<T> = Result<T, ToolError>;

fn tool_name(t: &str) -> &'static str {
    if t == "mailchimp" { "Mailchimp" } else { "Kit" }
}
fn tool_of(v: &Value) -> Option<&'static str> {
    match v.as_str() {
        Some("mailchimp") => Some("mailchimp"),
        Some("kit") => Some("kit"),
        _ => None,
    }
}
/// A field from the screen: control characters out, trimmed, at most `max` characters.
fn clean(v: &Value, max: usize) -> String {
    let s = match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    };
    let s: String = s
        .chars()
        .map(|c| {
            if (c < '\u{20}' && c != '\t' && c != '\n') || c == '\u{7f}' {
                ' '
            } else {
                c
            }
        })
        .collect();
    gtm_areas::toolkit::js::slice(s.trim(), max)
}
fn arr(v: Option<Value>) -> Vec<Value> {
    match v {
        Some(Value::Array(a)) => a,
        _ => vec![],
    }
}
fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Null => None,
        Value::String(s) if s.is_empty() => None,
        v => Some(gtm_areas::toolkit::js::to_number(v)).filter(|n| n.is_finite()),
    }
}
fn st(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.trim().to_owned(),
        v => v.to_string(),
    }
}
fn dig4(v: &Value, k: &str) -> Value {
    dig(v, k, 4).unwrap_or(Value::Null)
}

async fn member(api: &Api, h: &HeaderMap, need: Access) -> Result<Member, Response> {
    let m = api.member(h).await?;
    m.require("newsletter", need).map_err(|e| {
        (
            StatusCode::from_u16(e.status).unwrap_or(StatusCode::FORBIDDEN),
            Json(json!({ "error": e.message })),
        )
            .into_response()
    })?;
    Ok(m)
}

/// The newsletter tool this company has connected (Mailchimp first), or None.
pub(crate) async fn connected(api: &Api, company: &str) -> Option<&'static str> {
    let t: Option<String> = sqlx::query_scalar(
        "select tool_key from connections where company_id::text = $1 and tool_key in ('mailchimp', 'kit') and status = 'active' order by tool_key desc",
    )
    .bind(company)
    .fetch_optional(&api.db)
    .await
    .ok()
    .flatten();
    tool_of(&json!(t))
}

async fn run(api: &Api, company: &str, tool: &str, slug: &str, args: Value) -> R<Value> {
    api.search
        .run_tool(company, tool, slug, &args)
        .await
        .map_err(|e| own_words(tool, e))
}

/// What the tool itself said when it turned something down, in plain words. The detail stays as it was: it decides
/// whether the request was surely refused.
fn own_words(tool: &str, mut e: ToolError) -> ToolError {
    static SAID: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r#""(?:detail|errors)":\s*\[?\s*"((?:[^"\\]|\\.)*)"#).expect("re")
    });
    static STATUS: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"refused: (4\d\d):").expect("re"));
    let Some(d) = e.detail.as_deref() else {
        return e;
    };
    let Some(status) = STATUS.captures(d).map(|c| c[1].to_owned()) else {
        return e;
    };
    if (status == "400" || status == "422")
        && let Some(said) = SAID.captures(d)
        && !said[1].trim().is_empty()
    {
        let said = said[1].replace("\\\"", "\"");
        e.code = "refused";
        e.message = format!(
            "{} said: {}",
            tool_name(tool),
            gtm_areas::toolkit::js::slice(said.trim(), 160)
        );
    }
    e
}

fn fail(e: &ToolError) -> Response {
    if let Some(d) = &e.detail {
        eprintln!(
            "[newsletter] {} {}",
            e.code,
            gtm_areas::toolkit::js::slice(d, 200)
        );
    }
    let status = if e.code == "not_connected" {
        StatusCode::CONFLICT
    } else {
        StatusCode::BAD_GATEWAY
    };
    (
        status,
        Json(json!({ "error": super::public::public_message(&e.message, super::public::PLAIN_ERROR), "code": e.code })),
    )
        .into_response()
}

// ---- lists and segments ---------------------------------------------------------------------------------------------
pub(crate) async fn audiences(api: &Api, co: &str, tool: &'static str) -> R<Value> {
    if tool == "mailchimp" {
        let got = run(
            api,
            co,
            tool,
            "MAILCHIMP_GET_LISTS_INFO",
            json!({ "count": 100 }),
        )
        .await?;
        let lists: Vec<Value> = arr(dig(&got, "lists", 4))
            .iter()
            .map(|l| {
                let name = st(&l["name"]);
                json!({ "id": st(&l["id"]), "name": if name.is_empty() { "Your list".into() } else { name }, "count": num(&l["stats"]["member_count"]) })
            })
            .filter(|l| l["id"] != "")
            .collect();
        let mut segments: Vec<Value> = vec![];
        for l in lists.iter().take(5) {
            let id = st(&l["id"]);
            // The list alone still works when its segments can't be read.
            if let Ok(s) = run(
                api,
                co,
                tool,
                "MAILCHIMP_LIST_SEGMENTS",
                json!({ "list_id": id, "count": 100 }),
            )
            .await
            {
                segments.extend(
                    arr(dig(&s, "segments", 4))
                        .iter()
                        .map(|x| json!({ "id": st(&x["id"]), "name": st(&x["name"]), "count": num(&x["member_count"]), "listId": id }))
                        .filter(|x| x["id"] != "" && x["name"] != ""),
                );
            }
        }
        return Ok(
            json!({ "tool": tool, "name": tool_name(tool), "lists": lists, "segments": segments }),
        );
    }
    // Kit has one list (every subscriber) and segments; it doesn't give a count here.
    let got = run(api, co, tool, "KIT_LIST_SEGMENTS", json!({})).await?;
    let segments: Vec<Value> = arr(dig(&got, "segments", 4))
        .iter()
        .map(|x| json!({ "id": st(&x["id"]), "name": st(&x["name"]), "count": null }))
        .filter(|x| x["id"] != "" && x["name"] != "")
        .collect();
    Ok(
        json!({ "tool": tool, "name": tool_name(tool), "lists": [{ "id": "all", "name": "All subscribers", "count": null }], "segments": segments }),
    )
}

// ---- send times -----------------------------------------------------------------------------------------------------
/// Mailchimp schedules only on a quarter hour: round up. Too soon (or in the past) is refused with a reason.
fn send_time_for(tool: &str, iso: &str, now_ms: f64) -> R<String> {
    let t = gtm_areas::toolkit::js::parse_date(iso)
        .ok_or_else(|| ToolError::new("refused", "Pick a send time"))?;
    let q = 15.0 * 60_000.0;
    let at = if tool == "mailchimp" {
        (t / q).ceil() * q
    } else {
        t
    };
    if at < now_ms + 5.0 * 60_000.0 {
        return Err(ToolError::new(
            "refused",
            "That send time has passed · pick a later one",
        ));
    }
    #[allow(clippy::cast_possible_truncation)]
    let d = chrono::DateTime::from_timestamp_millis(at as i64)
        .ok_or_else(|| ToolError::new("refused", "Pick a send time"))?;
    Ok(d.format("%Y-%m-%dT%H:%M:%SZ").to_string())
}

/// What the screen sent for one issue.
struct Push {
    tool: &'static str,
    /// The issue in the app: what every claim is about, so any window or retry finds the same campaign.
    issue: String,
    /// One press of "Send a test".
    once: String,
    by: String,
    campaign_id: String,
    list_id: String,
    segment_id: String,
    subject: String,
    preview: String,
    title: String,
    from_name: String,
    reply_to: String,
    html: String,
    send_at: Option<String>,
}

fn id_value(s: &str) -> Value {
    s.parse::<f64>()
        .ok()
        .filter(|n| *n != 0.0 && n.is_finite())
        .map_or_else(|| json!(s), |n| json!(gtm_areas::toolkit::js::jnum(n)))
}

fn mc_settings(i: &Push) -> serde_json::Map<String, Value> {
    let mut m = serde_json::Map::new();
    m.insert(
        "recipients__list__id".into(),
        if i.list_id.is_empty() {
            Value::Null
        } else {
            json!(i.list_id)
        },
    );
    if !i.segment_id.is_empty() {
        m.insert(
            "recipients__segment__opts__saved__segment__id".into(),
            id_value(&i.segment_id),
        );
    }
    m.insert("settings__subject__line".into(), json!(i.subject));
    m.insert("settings__preview__text".into(), json!(i.preview));
    m.insert("settings__title".into(), json!(i.title));
    m.insert("settings__from__name".into(), json!(i.from_name));
    m.insert("settings__reply__to".into(), json!(i.reply_to));
    m
}

impl Push {
    /// What goes out and when: the revision a person approved.
    fn revision(&self, at: Option<&str>) -> String {
        Key::content_revision(&json!([
            self.tool,
            self.list_id,
            self.segment_id,
            self.subject,
            self.preview,
            self.title,
            self.from_name,
            self.reply_to,
            self.html,
            at
        ]))
    }
}
const CAMPAIGN: &str = "newsletter.campaign";
const PUSH: &str = "newsletter.push";
const TEST: &str = "newsletter.test";
const UNSCHEDULE: &str = "newsletter.unschedule";

fn db_err(e: sqlx::Error) -> ToolError {
    eprintln!("[newsletter] {e}");
    ToolError::new("refused", "Couldn't save that · try again")
}
/// Did the tool turn it down, or may it have done it (its answer was lost)?
fn fail_of(e: &ToolError) -> Fail {
    e.detail.as_ref().map_or_else(
        || Fail::Refused(e.message.clone()),
        |d| Fail::from_text(d.clone()),
    )
}
fn unsure(tool: &str) -> ToolError {
    ToolError::new(
        "unsure",
        format!(
            "{} didn't answer clearly, so this may already be there. Check it first: Work has the card to say what happened.",
            tool_name(tool)
        ),
    )
}
/// One change in the tool, once per issue and revision: a retry or another window gets what it came to.
async fn once<Fut>(
    api: &Api,
    co: &str,
    i: &Push,
    kind: &str,
    rev: &str,
    what: &str,
    call: impl FnOnce() -> Fut,
) -> R<Value>
where
    Fut: Future<Output = Result<Value, (Fail, ToolError)>>,
{
    let mut said: Option<ToolError> = None;
    let keep = &mut said;
    let act = effects::act(
        &api.db,
        &Key::new(co, kind, &i.issue, rev),
        &Who::person(&i.by),
        what,
        &json!({ "tool": i.tool, "subject": i.subject, "title": i.title }),
        |_| async move {
            match call().await {
                Ok(v) => Ok((v["campaignId"].as_str().map(str::to_owned), v)),
                Err((f, e)) => {
                    *keep = Some(e);
                    Err(f)
                }
            }
        },
    )
    .await
    .map_err(db_err)?;
    match act {
        Act::Did(_, v) => Ok(v),
        Act::Already(s) => Ok(s.result),
        Act::Refused(w) => Err(said.unwrap_or_else(|| ToolError::new("refused", w))),
        a @ Act::Busy => Err(ToolError::new("busy", a.why())),
        Act::Uncertain(_) => Err(unsure(i.tool)),
    }
}
/// The campaign this issue already has in the tool, kept here: a browser that lost the answer doesn't make another.
async fn campaign_of(api: &Api, co: &str, i: &Push) -> R<String> {
    // Kit: its newest broadcast that wasn't taken off. Mailchimp: the one campaign made for it.
    let id: Option<String> = sqlx::query_scalar(
        "select x.result_id from external_actions x where x.company_id = $1::uuid and x.kind = $2 and x.target = $3 and x.state = 'done' and x.result_id is not null
            and ($2 <> 'newsletter.push' or not exists (select 1 from external_actions u where u.company_id = x.company_id and u.kind = 'newsletter.unschedule'
                   and u.target = x.target and u.state = 'done' and u.revision = x.result_id))
          order by x.claimed_at desc limit 1",
    )
    .bind(co)
    .bind(if i.tool == "mailchimp" { CAMPAIGN } else { PUSH })
    .bind(&i.issue)
    .fetch_optional(&api.db)
    .await
    .map_err(db_err)?
    .flatten();
    Ok(id.unwrap_or_else(|| i.campaign_id.clone()))
}
/// This push's revision: the words and time, counted from what the tool has now. Asked again for what is already there,
/// it is the same one; going back to earlier words, or putting it back after taking it off, is a new yes.
async fn push_rev(api: &Api, co: &str, i: &Push, at: Option<&str>) -> R<String> {
    let base = format!("{}:{}:", i.revision(at), times_off(api, co, i).await?);
    let last: Option<(String, String)> = sqlx::query_as(
        "select id::text, revision from external_actions where company_id = $1::uuid and kind = $2 and target = $3 and state = 'done' order by claimed_at desc limit 1",
    )
    .bind(co)
    .bind(PUSH)
    .bind(&i.issue)
    .fetch_optional(&api.db)
    .await
    .map_err(db_err)?;
    Ok(match last {
        Some((_, rev)) if rev.starts_with(&base) => rev,
        Some((id, _)) => format!("{base}{id}"),
        None => base,
    })
}
async fn times_off(api: &Api, co: &str, i: &Push) -> R<i64> {
    sqlx::query_scalar("select count(*) from external_actions where company_id = $1::uuid and kind = $2 and target = $3 and state = 'done'")
        .bind(co)
        .bind(UNSCHEDULE)
        .bind(&i.issue)
        .fetch_one(&api.db)
        .await
        .map_err(db_err)
}

/// Who a campaign goes to and where it stands, as Mailchimp has it now.
struct McNow {
    status: String,
    list: String,
    segment: String,
    /// Something more than one list and one saved segment: other targets, exclusions or hand-made conditions.
    more: bool,
}
impl McNow {
    fn of(c: &Value) -> McNow {
        let r = &c["recipients"];
        let some = |v: &Value| v.as_array().is_some_and(|a| !a.is_empty());
        let id = |v: &Value| Some(st(v)).filter(|x| !x.is_empty() && x != "0");
        let (opts, targets) = (&r["segment_opts"], &r["segments"]["targets"]);
        let saved = id(&opts["saved_segment_id"]);
        let target = id(&targets[0]["id"]);
        let segment = saved.clone().or_else(|| target.clone());
        McNow {
            status: st(&c["status"]),
            list: st(&r["list_id"]),
            more: some(&r["segments"]["excluded"])
                || targets.as_array().is_some_and(|a| a.len() > 1)
                || (some(targets) && target.is_none())
                || (saved.is_some() && target.is_some() && saved != target)
                || (saved.is_none()
                    && (id(&opts["prebuilt_segment_id"]).is_some() || some(&opts["conditions"]))),
            segment: segment.unwrap_or_default(),
        }
    }
    fn is_for(&self, i: &Push) -> bool {
        !self.more && self.list == i.list_id && self.segment == i.segment_id
    }
    /// Mailchimp keeps the segment an update leaves out, so these can't be reached by updating the campaign.
    fn needs_another(&self, i: &Push) -> bool {
        self.more || self.list != i.list_id || (i.segment_id.is_empty() && !self.segment.is_empty())
    }
}
async fn mc_now(api: &Api, co: &str, id: &str) -> R<McNow> {
    let got = run(
        api,
        co,
        "mailchimp",
        "MAILCHIMP_GET_CAMPAIGN_INFO",
        json!({ "campaign_id": id }),
    )
    .await?;
    Ok(McNow::of(&got))
}

const LEFT: &str =
    "The earlier campaign stays in Mailchimp as a draft, because it was for a different audience.";
/// An error after the earlier campaign was set aside says so too.
fn and_left(mut e: ToolError, left: bool) -> ToolError {
    if left {
        e.message = format!(
            "{} · The earlier campaign stays there as a draft",
            e.message.trim_end_matches('.')
        );
    }
    e
}
/// The issue's campaign in Mailchimp, ready to schedule or test.
struct Draft {
    id: String,
    /// It was there before this press.
    existed: bool,
    /// An earlier campaign, for another audience, was left behind as a draft.
    left: bool,
}

/// Mailchimp: the campaign as a draft with the issue's content (made once, updated after). A changed audience that an
/// update can't reach gets a campaign of its own. A test keeps whoever the campaign goes to.
async fn mc_draft(api: &Api, co: &str, i: &Push, test: bool) -> R<Draft> {
    if i.list_id.is_empty() {
        return Err(ToolError::new(
            "refused",
            "Pick the Mailchimp list it goes to",
        ));
    }
    let old = campaign_of(api, co, i).await?;
    let d = if old.is_empty() {
        let what = format!("Make the Mailchimp campaign for “{}”", i.subject);
        Draft {
            id: mc_make(api, co, i, "1", &what).await?,
            existed: false,
            left: false,
        }
    } else {
        let now = if test {
            None
        } else {
            Some(mc_now(api, co, &old).await?)
        };
        if let Some(now) = now.as_ref().filter(|n| n.needs_another(i)) {
            set_aside(api, co, i, &old, now).await?;
            let rev = Key::content_revision(&json!([i.list_id, i.segment_id, old]));
            let what = format!(
                "Make a new Mailchimp campaign for “{}”, for its new audience",
                i.subject
            );
            Draft {
                id: mc_make(api, co, i, &rev, &what)
                    .await
                    .map_err(|e| and_left(e, true))?,
                existed: false,
                left: true,
            }
        } else {
            let mut a = mc_settings(i);
            if now.is_none_or(|n| n.is_for(i)) {
                a.retain(|k, _| !k.starts_with("recipients__"));
            }
            a.insert("campaign_id".into(), json!(old));
            run(
                api,
                co,
                "mailchimp",
                "MAILCHIMP_UPDATE_CAMPAIGN_SETTINGS",
                Value::Object(a),
            )
            .await?;
            Draft {
                id: old,
                existed: true,
                left: false,
            }
        }
    };
    run(
        api,
        co,
        "mailchimp",
        "MAILCHIMP_SET_CAMPAIGN_CONTENT",
        json!({ "campaign_id": d.id, "html": i.html }),
    )
    .await
    .map_err(|e| and_left(e, d.left))?;
    Ok(d)
}
/// One campaign, made once per revision.
async fn mc_make(api: &Api, co: &str, i: &Push, rev: &str, what: &str) -> R<String> {
    let mut a = mc_settings(i);
    a.insert("type".into(), json!("regular"));
    let made = once(api, co, i, CAMPAIGN, rev, what, || async {
        let made = run(
            api,
            co,
            "mailchimp",
            "MAILCHIMP_ADD_CAMPAIGN",
            Value::Object(a),
        )
        .await
        .map_err(|e| (fail_of(&e), e))?;
        let id = st(&dig4(&made, "id"));
        if id.is_empty() {
            let e = ToolError::new("refused", "Mailchimp didn't say it made the campaign");
            return Err((Fail::Uncertain(e.message.clone()), e));
        }
        Ok(json!({ "campaignId": id }))
    })
    .await?;
    let id = st(&made["campaignId"]);
    if id.is_empty() {
        // A person said the campaign is there, so it can only be finished there.
        return Err(ToolError::new(
            "refused",
            "This issue's campaign is already in Mailchimp · finish it there",
        ));
    }
    Ok(id)
}
/// Before an issue gets another campaign, the earlier one must surely be off the schedule: two never go out.
async fn set_aside(api: &Api, co: &str, i: &Push, old: &str, now: &McNow) -> R<()> {
    if let Some(open) = effects::open_for(&api.db, co, PUSH, &i.issue)
        .await
        .map_err(db_err)?
    {
        return Err(if open.state == "claimed" {
            ToolError::new("busy", Act::Busy.why())
        } else {
            unsure(i.tool)
        });
    }
    match now.status.as_str() {
        "save" => Ok(()),
        "schedule" => {
            // Mailchimp says it is scheduled now, so this always asks, whatever was taken off before.
            let rev = format!(
                "{old}:{}:{}",
                last_push(api, co, i).await?,
                times_off(api, co, i).await?
            );
            off_schedule(api, co, i, old, &rev).await.map_err(|e| {
                if e.code == "busy" || e.code == "unsure" {
                    return e;
                }
                if fail_of(&e).is_uncertain() {
                    return ToolError::new(
                        "unsure",
                        "Mailchimp didn't confirm the earlier campaign is off the schedule, so it may still go to the old audience. Nothing new was made. Check it in Mailchimp, then try again",
                    );
                }
                ToolError::new(
                    "refused",
                    format!(
                        "The earlier campaign is still scheduled for the old audience ({}). Nothing new was made. Take it off in Mailchimp, then try again",
                        gtm_areas::toolkit::js::slice(&e.message, 80)
                    ),
                )
            })
        }
        "sending" | "sent" => Err(ToolError::new(
            "refused",
            "This issue already went out from Mailchimp, so its audience can't change",
        )),
        _ => Err(ToolError::new(
            "refused",
            "Mailchimp doesn't show this issue's earlier campaign as a draft. Nothing new was made. Check it in Mailchimp first",
        )),
    }
}
/// A campaign that was there before goes out only to the audience the person approved.
async fn right_audience(api: &Api, co: &str, i: &Push, id: &str) -> R<()> {
    let now = mc_now(api, co, id).await.map_err(|e| {
        ToolError::new(
            "refused",
            format!(
                "Not scheduled: couldn't check who the campaign goes to ({})",
                gtm_areas::toolkit::js::slice(&e.message, 120)
            ),
        )
    })?;
    if now.is_for(i) {
        return Ok(());
    }
    Err(ToolError::new(
        "refused",
        if now.status == "schedule" {
            "This is scheduled in Mailchimp for a different list or segment than the one you approved. Take it off the schedule there first"
        } else {
            "Not scheduled: in Mailchimp this campaign goes to a different list or segment than the one you approved. Check it there first"
        },
    ))
}

async fn push_issue(api: &Api, co: &str, i: &Push) -> R<Value> {
    if i.subject.trim().is_empty() {
        return Err(ToolError::new("refused", "Add a subject line first"));
    }
    if i.html.trim().is_empty() {
        return Err(ToolError::new("refused", "The issue is empty"));
    }
    let now = chrono::Utc::now().timestamp_millis() as f64;
    let at = match &i.send_at {
        Some(s) => Some(send_time_for(i.tool, s, now)?),
        None => None,
    };
    if i.tool == "mailchimp" {
        let Draft { id, existed, left } = mc_draft(api, co, i, false).await?;
        let Some(at) = at else {
            let mut v = json!({ "campaignId": id, "state": "draft", "sendAt": null });
            if left {
                v["note"] = json!(format!("Saved as a new draft in Mailchimp. {LEFT}"));
            }
            return Ok(v);
        };
        if existed {
            right_audience(api, co, i, &id).await?;
        }
        let rev = push_rev(api, co, i, Some(&at)).await?;
        let what = format!("Schedule “{}” in Mailchimp", i.subject);
        let r = once(api, co, i, PUSH, &rev, &what, || async {
            run(
                api,
                co,
                "mailchimp",
                "MAILCHIMP_SCHEDULE_CAMPAIGN",
                json!({ "campaign_id": id, "schedule_time": at }),
            )
            .await
            .map_err(|e| (fail_of(&e), e))?;
            Ok(json!({ "campaignId": id, "state": "scheduled", "sendAt": at }))
        })
        .await;
        return match r {
            Ok(v) => {
                let mut v = there(v, &id, Some(&at));
                if left {
                    v["note"] = json!(LEFT);
                }
                Ok(v)
            }
            Err(e) if e.code == "unsure" || e.code == "busy" => Err(and_left(e, left)),
            // Scheduling needs a paid Mailchimp plan: the draft is there, say so plainly.
            // It answers 403 both for a plan without scheduling and for a user who isn't allowed to send.
            Err(e) => {
                let no = e
                    .detail
                    .as_deref()
                    .is_some_and(|d| d.contains("refused: 403:"));
                let why = if no {
                    "scheduling needs a paid Mailchimp plan and a Mailchimp user who can send"
                } else {
                    &e.message
                };
                Ok(json!({ "campaignId": id, "state": "draft", "sendAt": null,
                    "note": format!("Saved as a draft in Mailchimp; it couldn't be scheduled ({why}). Send it from Mailchimp.{}", if left { format!(" {LEFT}") } else { String::new() }) }))
            }
        };
    }
    // Kit: a broadcast with a send time (or none: a draft). A changed issue changes that same broadcast in one step, so
    // Kit always has exactly one copy of it.
    let old = campaign_of(api, co, i).await?;
    let rev = push_rev(api, co, i, at.as_deref()).await?;
    let mut a = json!({ "subject": i.subject, "content": i.html, "preview_text": i.preview, "description": i.title, "public": false, "send_at": at });
    if !i.segment_id.is_empty() {
        a["subscriber_filter"] =
            json!([{ "all": [{ "type": "segment", "ids": [id_value(&i.segment_id)] }] }]);
    }
    let what = format!("Put “{}” in Kit", i.subject);
    let v = once(api, co, i, PUSH, &rev, &what, || async {
        // Deleted in Kit since: there is no copy there, so this makes one.
        if !old.is_empty()
            && kit_change(api, co, &old, &a)
                .await
                // One copy whatever happened, so trying again is harmless.
                .map_err(|e| (Fail::Refused(e.message.clone()), e))?
        {
            return Ok(json!({ "campaignId": old, "state": if at.is_some() { "scheduled" } else { "draft" }, "sendAt": at }));
        }
        let made = run(api, co, "kit", "KIT_CREATE_BROADCAST", a)
            .await
            .map_err(|e| (fail_of(&e), e))?;
        let id = st(&dig4(&made, "id"));
        if id.is_empty() {
            let e = ToolError::new("refused", "Kit didn't say it made the broadcast");
            return Err((Fail::Uncertain(e.message.clone()), e));
        }
        Ok(json!({ "campaignId": id, "state": if at.is_some() { "scheduled" } else { "draft" }, "sendAt": at }))
    })
    .await?;
    Ok(there(v, "", at.as_deref()))
}
/// Change the issue's broadcast in Kit. False: it isn't there any more. An error says what Kit has now.
async fn kit_change(api: &Api, co: &str, id: &str, want: &Value) -> R<bool> {
    let mut a = want.clone();
    a["id"] = id_value(id);
    if a["subscriber_filter"].is_null() {
        // Left out, Kit would keep the earlier segment; none is everyone.
        a["subscriber_filter"] = json!([]);
    }
    let read = || run(api, co, "kit", "KIT_GET_BROADCAST", json!({ "id": id }));
    let e = match run(api, co, "kit", "KIT_UPDATE_BROADCAST", a).await {
        Ok(v) => {
            let now = if v["broadcast"].is_object() {
                Ok(v)
            } else {
                read().await
            };
            return match now {
                Ok(v) if kit_is(&v, want, false) => Ok(true),
                Ok(v) => Err(ToolError::new(
                    "refused",
                    format!(
                        "Kit saved this issue differently from what you approved{}. Check it in Kit, then approve again",
                        kit_when(&v)
                    ),
                )),
                Err(_) => Err(ToolError::new("refused", KIT_UNREAD)),
            };
        }
        Err(e) => e,
    };
    if gone(&e) {
        return Ok(false);
    }
    // Refused, or no clear answer: look at what is there before saying anything.
    let sure = !fail_of(&e).is_uncertain();
    match read().await {
        Ok(v) if !sure && kit_is(&v, want, true) => Ok(true),
        Ok(v) => Err(ToolError::new(
            "refused",
            if sure {
                format!(
                    "{}. The earlier version is still in Kit{}",
                    gtm_areas::toolkit::js::slice(e.message.trim_end_matches('.'), 120),
                    kit_when(&v)
                )
            } else {
                format!(
                    "Kit didn't confirm the change. It has one copy of this issue{}, which may still be the earlier version. Approve again to finish",
                    kit_when(&v)
                )
            },
        )),
        Err(_) if sure => Err(ToolError::new(
            "refused",
            format!(
                "{}. The earlier version is still in Kit",
                gtm_areas::toolkit::js::slice(e.message.trim_end_matches('.'), 120)
            ),
        )),
        Err(_) => Err(ToolError::new("refused", KIT_UNREAD)),
    }
}
const KIT_UNREAD: &str = "Kit didn't confirm the change. It has one copy of this issue: the earlier version or this one. Check it in Kit, or approve again to finish";
/// ", scheduled for Jan 4, 14:00 UTC", or ", as a draft".
fn kit_when(v: &Value) -> String {
    match gtm_areas::toolkit::js::parse_date(&st(&dig4(v, "send_at"))) {
        #[allow(clippy::cast_possible_truncation)]
        Some(t) => chrono::DateTime::from_timestamp_millis(t as i64)
            .map(|d| format!(", scheduled for {}", d.format("%b %-d, %H:%M UTC")))
            .unwrap_or_default(),
        None => ", as a draft".into(),
    }
}
/// Is the broadcast Kit shows the one approved? After a yes from Kit: its subject, time and audience, as far as Kit says
/// (it may tidy the HTML). `all`, when Kit's answer was lost: every part has to be there and match.
fn kit_is(v: &Value, want: &Value, all: bool) -> bool {
    let b = if v["broadcast"].is_object() {
        &v["broadcast"]
    } else {
        v
    };
    let time = |x: &Value| gtm_areas::toolkit::js::parse_date(&st(x));
    let same = |k: &str| (!all && b[k].is_null()) || st(&b[k]).trim() == st(&want[k]).trim();
    // Every tag or segment named in a filter.
    let groups = |f: &Value| -> Vec<String> {
        let mut ids: Vec<String> = f
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|g| ["all", "any", "none"].map(|k| g[k].clone()))
            .flat_map(|g| g.as_array().cloned().unwrap_or_default())
            .flat_map(|c| c["ids"].as_array().cloned().unwrap_or_default())
            .map(|i| st(&i))
            .collect();
        ids.sort();
        ids
    };
    same("subject")
        && (!all
            || ["content", "preview_text", "description"]
                .into_iter()
                .all(same))
        && match (time(&b["send_at"]), time(&want["send_at"])) {
            (Some(x), Some(y)) => (x - y).abs() < 60_000.0,
            (x, y) => x.is_none() && y.is_none(),
        }
        && ((!all && b["subscriber_filter"].is_null())
            || groups(&b["subscriber_filter"]) == groups(&want["subscriber_filter"]))
}
/// It isn't in the tool any more: taking it off again came to the same.
fn gone(e: &ToolError) -> bool {
    e.detail
        .as_deref()
        .is_some_and(|d| d.contains("404") || d.to_lowercase().contains("not found"))
}
/// The answer for the screen; when a person said it went out, no answer of the tool's was kept.
fn there(v: Value, id: &str, at: Option<&str>) -> Value {
    if v["state"].is_string() {
        return v;
    }
    json!({ "campaignId": id, "state": if at.is_some() { "scheduled" } else { "draft" }, "sendAt": at })
}

/// A test send to a few addresses (Mailchimp only): the campaign is made or updated first, so the test is the real issue.
async fn send_test(api: &Api, co: &str, i: &Push, emails: &[String]) -> R<Value> {
    if i.tool != "mailchimp" {
        return Err(ToolError::new("refused", "Send a test from Kit itself"));
    }
    static EM: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"^[^\s@]+@[^\s@]+\.[^\s@]+$").expect("re"));
    let to: Vec<String> = emails
        .iter()
        .map(|e| e.trim().to_owned())
        .filter(|e| EM.is_match(e))
        .take(5)
        .collect();
    if to.is_empty() {
        return Err(ToolError::new(
            "refused",
            "Add an email address for the test",
        ));
    }
    let id = mc_draft(api, co, i, true).await?.id;
    let rev = if i.once.is_empty() {
        Key::content_revision(&json!([i.revision(None), to]))
    } else {
        i.once.clone()
    };
    let what = format!("Send a test of “{}” to {}", i.subject, to.join(", "));
    once(api, co, i, TEST, &rev, &what, || async {
        run(
            api,
            co,
            "mailchimp",
            "MAILCHIMP_SEND_TEST_EMAIL",
            json!({ "campaign_id": id, "test_emails": to, "send_type": "html" }),
        )
        .await
        .map_err(|e| (fail_of(&e), e))?;
        Ok(json!({}))
    })
    .await?;
    Ok(json!({ "campaignId": id, "to": to }))
}

/// What the tool says about a sent issue; null while it hasn't gone out.
async fn report(api: &Api, co: &str, tool: &str, campaign: &str) -> R<Value> {
    if tool == "mailchimp" {
        let r = match run(
            api,
            co,
            tool,
            "MAILCHIMP_GET_CAMPAIGN_REPORT",
            json!({ "campaign_id": campaign }),
        )
        .await
        {
            Ok(r) => r,
            Err(e) => {
                let said = e
                    .detail
                    .clone()
                    .unwrap_or_else(|| e.message.clone())
                    .to_lowercase();
                if said.contains("404") || said.contains("not found") {
                    return Ok(Value::Null);
                }
                return Err(e);
            }
        };
        let sent = num(&dig4(&r, "emails_sent")).unwrap_or(0.0);
        if sent == 0.0 {
            return Ok(Value::Null);
        }
        let b = dig4(&r, "bounces");
        let bounced = num(&b["hard_bounces"]).unwrap_or(0.0)
            + num(&b["soft_bounces"]).unwrap_or(0.0)
            + num(&b["syntax_errors"]).unwrap_or(0.0);
        let mut links: Vec<Value> = vec![];
        if let Ok(d) = run(
            api,
            co,
            tool,
            "MAILCHIMP_LIST_CAMPAIGN_DETAILS",
            json!({ "campaign_id": campaign, "count": 100 }),
        )
        .await
        {
            links = arr(dig(&d, "urls_clicked", 4))
                .iter()
                .map(|u| json!({ "url": st(&u["url"]), "clicks": gtm_areas::toolkit::js::jnum(num(&u["total_clicks"]).unwrap_or(0.0)) }))
                .filter(|u| u["url"] != "")
                .collect();
        }
        let j = gtm_areas::toolkit::js::jnum;
        return Ok(
            json!({ "sent": j(sent), "delivered": j((sent - bounced).max(0.0)),
            "opens": j(num(&dig4(&r, "opens")["unique_opens"]).unwrap_or(0.0)),
            "clicks": j(num(&dig4(&r, "clicks")["unique_subscriber_clicks"]).unwrap_or(0.0)),
            "unsubs": j(num(&dig4(&r, "unsubscribed")).unwrap_or(0.0)), "links": links }),
        );
    }
    let got = run(
        api,
        co,
        tool,
        "KIT_GET_BROADCAST_STATS",
        json!({ "id": campaign }),
    )
    .await?;
    let s = dig4(&got, "stats");
    let sent = num(&s["recipients"]).unwrap_or(0.0);
    let status = st(&s["status"]).to_lowercase();
    if sent == 0.0
        || (!status.is_empty() && !status.contains("complete") && !status.contains("sent"))
    {
        return Ok(Value::Null);
    }
    // Kit's rates are percentages: 0.5 is half a percent.
    let rate = |v: &Value| num(v).unwrap_or(0.0) / 100.0;
    let j = gtm_areas::toolkit::js::jnum;
    let clicks = gtm_areas::toolkit::js::round(sent * rate(&s["click_rate"]));
    let clicks = if clicks == 0.0 {
        num(&s["total_clicks"]).unwrap_or(0.0)
    } else {
        clicks
    };
    Ok(
        json!({ "sent": j(sent), "delivered": j(sent), "opens": j(gtm_areas::toolkit::js::round(sent * rate(&s["open_rate"]))),
        "clicks": j(clicks), "unsubs": j(num(&s["unsubscribes"]).unwrap_or(0.0)), "links": [] }),
    )
}

/// The numbers of the issues sent from here in the last 30 days, kept once a day per company: with the
/// person's other posts, for the weekly look at what works, and in `wh.metrics_daily`, which the "opens dropped" and
/// "unsubscribes spiked" watchers read. How many companies were read.
pub async fn keep_reports(api: &Api, only: Option<&str>) -> usize {
    let go = async {
        sqlx::query(
            "insert into post_accounts (company_id, platform, handle, via)
             select company_id, 'newsletter', case tool_key when 'kit' then 'Kit' else 'Mailchimp' end, 'connected' from connections
              where tool_key in ('mailchimp', 'kit') and status = 'active' on conflict do nothing",
        )
        .execute(&api.db)
        .await?;
        sqlx::query_as::<_, (String, String)>(
            "update post_accounts a set next_at = now() + interval '1 day', last_at = now()
              where a.id in (select id from post_accounts where platform = 'newsletter' and enabled and next_at <= now()
                               and ($1::text is null or company_id::text = $1) order by next_at limit 20 for update skip locked)
              returning a.id::text, a.company_id::text",
        )
        .bind(only)
        .fetch_all(&api.db)
        .await
    };
    let due: Vec<(String, String)> = match go.await {
        Ok(d) => d,
        Err(e) => {
            eprintln!("[newsletter] reports {e}");
            return 0;
        }
    };
    let n = due.len();
    for (id, co) in due {
        let error = keep_company(api, &co, &id).await.err();
        let _ = sqlx::query("update post_accounts set last_error = $2 where id::text = $1")
            .bind(&id)
            .bind(error)
            .execute(&api.db)
            .await;
    }
    n
}
async fn keep_company(api: &Api, co: &str, account: &str) -> Result<(), String> {
    use gtm_areas::b::posts::{Post, numbers, save};
    use gtm_areas::wh::store::{Metric, dims, put_metrics};
    let Some(tool) = connected(api, co).await else {
        return Err("Your newsletter tool is signed out: connect it again".into());
    };
    let said = |e: sqlx::Error| {
        eprintln!("[newsletter] reports {co}: {e}");
        "Couldn't save the numbers. Tried again tomorrow".to_owned()
    };
    // Each campaign once, by its newest word: what it says and when it was to go out.
    let rows: Vec<(String, Value, Option<Value>, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "select distinct on (result_id) result_id, coalesce(input, '{}'), result, coalesce(done_at, claimed_at) from external_actions
          where company_id = $1::uuid and kind in ($2, $3) and state = 'done' and result_id is not null and input->>'tool' = $4
            and claimed_at > now() - interval '60 days' order by result_id, claimed_at desc",
    )
    .bind(co)
    .bind(CAMPAIGN)
    .bind(PUSH)
    .bind(tool)
    .fetch_all(&api.db)
    .await
    .map_err(said)?;
    let now = chrono::Utc::now();
    let mut failed = None;
    for (campaign, input, result, done) in rows {
        let at = result
            .as_ref()
            .and_then(|r| r["sendAt"].as_str())
            .and_then(gtm_areas::toolkit::js::parse_date)
            .and_then(|t| chrono::DateTime::from_timestamp_millis(t as i64))
            .unwrap_or(done);
        // Not out yet, or its numbers have long settled.
        if at > now || now - at > chrono::Duration::days(30) {
            continue;
        }
        let r = match report(api, co, tool, &campaign).await {
            Ok(Value::Null) => continue,
            Ok(r) => r,
            Err(e) => {
                failed = Some(e.message);
                continue;
            }
        };
        let post = Post {
            key: Some(format!("{tool}:{campaign}")),
            url: String::new(),
            body: format!("{}\n{}", st(&input["subject"]), st(&input["title"])),
            at: Some(at),
            numbers: numbers([
                ("sent", &r["sent"]),
                ("opens", &r["opens"]),
                ("clicks", &r["clicks"]),
                ("unsubs", &r["unsubs"]),
            ]),
        };
        save(
            &api.db,
            co,
            "newsletter",
            Some(account),
            "connected",
            &[post],
            now,
        )
        .await
        .map_err(said)?;
        let day = at.format("%Y-%m-%d").to_string();
        let subject = st(&input["subject"]);
        let issue = if subject.is_empty() {
            campaign.clone()
        } else {
            subject
        };
        let metrics: Vec<Metric> = [
            ("sends", "sent"),
            ("opens", "opens"),
            ("clicks", "clicks"),
            ("unsubscribes", "unsubs"),
        ]
        .iter()
        .map(|(m, k)| {
            Metric::new(
                &day,
                m,
                &dims(&[("issue", &issue)]),
                num(&r[*k]).unwrap_or(0.0),
            )
        })
        .collect();
        put_metrics(&api.db, co, "newsletter", &metrics)
            .await
            .map_err(said)?;
    }
    failed.map_or(Ok(()), Err)
}

/// GET /api/newsletter
pub async fn get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match member(&api, &headers, Access::View).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let co = m.company_id.as_str();
    if q.get("what").map(String::as_str) == Some("report") {
        let tool = tool_of(&json!(q.get("tool")));
        let campaign = clean(&json!(q.get("campaign")), 80);
        let Some(tool) = tool.filter(|_| !campaign.is_empty()) else {
            return error(StatusCode::BAD_REQUEST, "Bad request");
        };
        return match report(&api, co, tool, &campaign).await {
            Ok(r) => Json(json!({ "report": r })).into_response(),
            Err(e) => fail(&e),
        };
    }
    let Some(tool) = connected(&api, co).await else {
        return Json(json!({ "tool": null })).into_response();
    };
    match audiences(&api, co, tool).await {
        Ok(v) => Json(v).into_response(),
        Err(e) => fail(&e),
    }
}

/// POST /api/newsletter
pub async fn post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    if !super::origin::allowed_origin(&axum::http::Method::POST, &headers) {
        return error(StatusCode::FORBIDDEN, "Not allowed from here");
    }
    let m = match member(&api, &headers, Access::Edit).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
    let tool = tool_of(&b["tool"]);
    let Some(tool) = tool.filter(|_| b.is_object()) else {
        return error(StatusCode::BAD_REQUEST, "Bad request");
    };
    let co = m.company_id.as_str();
    // The tool must be the one this company has connected now.
    if connected(&api, co).await != Some(tool) {
        return (
            StatusCode::CONFLICT,
            Json(json!({ "error": format!("Connect {} first", tool_name(tool)), "code": "not_connected" })),
        )
            .into_response();
    }
    if b["action"] == "unschedule" {
        let i = push_of(tool, &b, &m);
        return match take_off(&api, co, &i).await {
            Ok(false) => error(StatusCode::BAD_REQUEST, "Bad request"),
            Ok(true) => Json(json!({ "ok": true })).into_response(),
            Err(e) => fail(&e),
        };
    }
    let i = push_of(tool, &b, &m);
    let r = match b["action"].as_str() {
        Some("test") => {
            let emails: Vec<String> = b["emails"]
                .as_array()
                .map(|a| a.iter().map(|x| clean(x, 200)).collect())
                .unwrap_or_default();
            send_test(&api, co, &i, &emails).await
        }
        Some("push") => push_issue(&api, co, &i).await,
        _ => return error(StatusCode::BAD_REQUEST, "Bad request"),
    };
    match r {
        Ok(v) => Json(v).into_response(),
        Err(e) => fail(&e),
    }
}

/// Take an issue off the schedule. Harmless to repeat, so a lost answer can simply be tried again; what counts is that
/// it is recorded once it worked. False: there is nothing to take off.
async fn take_off(api: &Api, co: &str, i: &Push) -> R<bool> {
    let id = campaign_of(api, co, i).await?;
    if id.is_empty() {
        return Ok(false);
    }
    // Kit's broadcast is gone after this; Mailchimp's campaign can be scheduled and taken off again.
    let rev = if i.tool == "mailchimp" {
        format!("{id}:{}", last_push(api, co, i).await?)
    } else {
        id.clone()
    };
    off_schedule(api, co, i, &id, &rev).await?;
    Ok(true)
}
async fn off_schedule(api: &Api, co: &str, i: &Push, id: &str, rev: &str) -> R<()> {
    let what = format!("Take the issue off the schedule in {}", tool_name(i.tool));
    once(api, co, i, UNSCHEDULE, rev, &what, || async {
        let r = if i.tool == "mailchimp" {
            run(
                api,
                co,
                i.tool,
                "MAILCHIMP_UNSCHEDULE_CAMPAIGN",
                json!({ "campaign_id": id }),
            )
            .await
        } else {
            run(api, co, i.tool, "KIT_DELETE_BROADCAST", json!({ "id": id })).await
        };
        match r {
            Err(e) if !(i.tool == "kit" && gone(&e)) => Err((Fail::Refused(e.message.clone()), e)),
            _ => Ok(json!({ "ok": true })),
        }
    })
    .await?;
    Ok(())
}
async fn last_push(api: &Api, co: &str, i: &Push) -> R<String> {
    Ok(effects::latest(&api.db, co, PUSH, &i.issue)
        .await
        .map_err(db_err)?
        .map(|s| s.id)
        .unwrap_or_default())
}

fn push_of(tool: &'static str, b: &Value, m: &Member) -> Push {
    let mut i = Push {
        tool,
        issue: clean(&b["issueId"], 80),
        once: clean(&b["once"], 80),
        by: m.user.id.clone(),
        campaign_id: clean(&b["campaignId"], 80),
        list_id: clean(&b["listId"], 80),
        segment_id: clean(&b["segmentId"], 80),
        subject: clean(&b["subject"], 150),
        preview: clean(&b["preview"], 200),
        title: clean(&b["title"], 100),
        from_name: clean(&b["fromName"], 100),
        reply_to: clean(&b["replyTo"], 200),
        html: gtm_areas::toolkit::js::slice(&st_raw(&b["html"]), 400_000),
        send_at: gtm_areas::toolkit::js::truthy(&b["sendAt"]).then(|| clean(&b["sendAt"], 40)),
    };
    // A screen from before issues were named: the issue's own title stands in.
    if i.issue.is_empty() {
        i.issue = format!("{}:{}", i.tool, i.title);
    }
    i
}

fn st_raw(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        v => v.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn send_times_round_and_refuse() {
        let now = 1_766_000_000_000.0;
        let later = chrono::DateTime::from_timestamp_millis(1_766_000_000_000 + 3_600_000 + 60_000)
            .expect("time")
            .to_rfc3339();
        let at = send_time_for("mailchimp", &later, now).expect("ok");
        assert!(
            at.ends_with(":15:00Z")
                || at.ends_with(":00:00Z")
                || at.ends_with(":30:00Z")
                || at.ends_with(":45:00Z")
        );
        assert!(send_time_for("kit", "2000-01-01T00:00:00Z", now).is_err());
        assert!(send_time_for("kit", "nope", now).is_err());
    }
}
