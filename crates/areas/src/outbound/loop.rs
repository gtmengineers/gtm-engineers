//! The running loop (Node `outbound/loop.ts`): segments on sends, paused plays and segments (held in Review), PCPL
//! (contacts per lead) by play and segment as cards, the one-click moves and their undo, reply mining (a reply that
//! names someone else adds them), and circle back (same list, new angle, six weeks on).

use super::diagnose::{Limits, limits_of};
use super::{Result, s, say};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};

/// A row's segment: `(name, ref)`; ref is `view:<id>` or `aud:<id>`.
pub type Seg = (String, String);

/// Which segment each row is in: a row carried over keeps its own; then the table's saved views in order (first match
/// wins); then the Audiences segment a play run came from.
pub async fn segments_for(
    db: &PgPool,
    table: &str,
    rows: &[String],
) -> Result<HashMap<String, Seg>> {
    let mut out: HashMap<String, Seg> = HashMap::new();
    if rows.is_empty() {
        return Ok(out);
    }
    let own: Vec<(String, Value)> = sqlx::query_as(
        "select id::text, data->'_segment' from rows where id::text = any($1) and data ? '_segment'",
    )
    .bind(rows)
    .fetch_all(db)
    .await?;
    for (id, sg) in own {
        if crate::toolkit::js::truthy(&sg["ref"]) {
            out.insert(id, (s(&sg["name"]), s(&sg["ref"])));
        }
    }
    let views: Vec<(String, String, Value)> = sqlx::query_as(
        "select id::text, name, spec from table_views where table_id::text = $1 order by created_at",
    )
    .bind(table)
    .fetch_all(db)
    .await?;
    for (vid, name, spec) in views {
        let filters = spec["filters"].as_array().cloned().unwrap_or_default();
        let left: Vec<uuid::Uuid> = rows
            .iter()
            .filter(|id| !out.contains_key(*id))
            .filter_map(|id| id.parse().ok())
            .collect();
        if filters.is_empty() || left.is_empty() {
            continue;
        }
        let q = gtm_engine::tables::ViewQuery {
            filters,
            ids: Some(left.clone()),
            ..Default::default()
        };
        if let Ok(v) =
            gtm_engine::tables::table_view(db, table, 0, left.len() as i64, Some(&q)).await
        {
            for r in v["rows"].as_array().into_iter().flatten() {
                let id = s(&r["id"]);
                out.entry(id)
                    .or_insert_with(|| (name.clone(), format!("view:{vid}")));
            }
        }
    }
    let aud: Option<(String, String)> = sqlx::query_as(
        "select s.id::text, s.name from tables t join play_runs r on r.id = t.play_run_id join plays p on p.id = r.play_id
           join segments s on s.id::text = coalesce(p.live_trigger, p.trigger)->>'segment_id' where t.id::text = $1",
    )
    .bind(table)
    .fetch_optional(db)
    .await?;
    if let Some((id, name)) = aud {
        for r in rows {
            out.entry(r.clone())
                .or_insert_with(|| (name.clone(), format!("aud:{id}")));
        }
    }
    Ok(out)
}

pub async fn paused_refs(db: &PgPool, ws: &str) -> Result<HashSet<String>> {
    Ok(
        sqlx::query_scalar("select ref from outbound_paused where workspace_id::text = $1")
            .bind(ws)
            .fetch_all(db)
            .await?
            .into_iter()
            .collect(),
    )
}

/// A paused play or segment: its name, why, and the card whose Undo resumes it.
#[derive(Debug, Clone)]
pub struct Hold {
    pub name: String,
    pub why: String,
    pub card_id: Option<String>,
}
pub struct Holds {
    pub plays: HashMap<String, Hold>,
    pub segs: HashMap<String, Hold>,
}

/// Plays paused (by a PCPL card or by hand) and paused segments. Their drafts wait in one held group in Review.
pub async fn paused_holds(db: &PgPool, ws: &str) -> Result<Holds> {
    let cards: Vec<(String, String, Value)> = sqlx::query_as(
        "select id::text, why, undo from outbound_cards where workspace_id::text = $1 and rule = 'pcpl_pause' and status = 'done' and undo is not null order by created_at desc",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    let mut plays = HashMap::new();
    let ps: Vec<(String, String)> = sqlx::query_as(
        "select id::text, name from plays where workspace_id::text = $1 and status = 'paused'",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    for (id, name) in ps {
        let c = cards
            .iter()
            .find(|c| c.2["kind"] == "resume_play" && s(&c.2["play_id"]) == id);
        plays.insert(
            id,
            Hold {
                name,
                why: c.map_or_else(|| "Paused".into(), |c| c.1.clone()),
                card_id: c.map(|c| c.0.clone()),
            },
        );
    }
    let mut segs = HashMap::new();
    let ss: Vec<(String, Option<String>, Option<String>)> =
        sqlx::query_as("select ref, name, why from outbound_paused where workspace_id::text = $1")
            .bind(ws)
            .fetch_all(db)
            .await?;
    for (r, name, why) in ss {
        let c = cards
            .iter()
            .find(|c| c.2["kind"] == "resume_segment" && s(&c.2["ref"]) == r);
        segs.insert(
            r,
            Hold {
                name: name.unwrap_or_else(|| "This segment".into()),
                why: why
                    .or_else(|| c.map(|c| c.1.clone()))
                    .unwrap_or_else(|| "Paused".into()),
                card_id: c.map(|c| c.0.clone()),
            },
        );
    }
    Ok(Holds { plays, segs })
}

/// "Resume the play" / "Resume the segment" from Review: the same as the pause card's Undo.
pub async fn resume_held(db: &PgPool, ws: &str, kind: &str, key: &str) -> Result<Value> {
    let h = paused_holds(db, ws).await?;
    let hold = if kind == "play" {
        h.plays.get(key)
    } else {
        h.segs.get(key)
    };
    let Some(hold) = hold else {
        return Ok(json!({ "ok": true }));
    };
    match &hold.card_id {
        Some(card) => {
            super::rules::act_on_card(db, ws, card, "undo").await?;
        }
        None => {
            let a = if kind == "play" {
                json!({ "kind": "resume_play", "play_id": key })
            } else {
                json!({ "kind": "resume_segment", "ref": key })
            };
            do_action(db, ws, &a).await?;
        }
    }
    Ok(json!({ "ok": true }))
}

pub async fn loop_settings(db: &PgPool, ws: &str) -> (Limits, bool) {
    let st = super::settings::get_settings(db, ws)
        .await
        .unwrap_or_default();
    (
        limits_of(&st["setup"]["diag_limits"]),
        st["setup"]["pcpl_auto_pause"] != false,
    )
}

fn fmt_n(x: f64) -> String {
    crate::toolkit::js::locale(x)
}
/// "Dec 19" (Node `toLocaleDateString("en-US", {day: "numeric", month: "short"})`).
fn day_label(d: chrono::DateTime<chrono::Utc>) -> String {
    d.format("%b %-d").to_string()
}

/// The one knob that scales a play: more people a run for a search, else a faster schedule. None when there's none.
pub fn scale_of(p: &Value) -> Option<Value> {
    use crate::toolkit::js;
    let src = &p["live_spec"]["source"];
    let trig = &p["live_trigger"];
    if src["type"] == "search" {
        let from = if src["limit"].is_null() {
            25.
        } else {
            js::to_number(&src["limit"])
        };
        if from < 5000. {
            let to = (from * 2.).min(5000.);
            return Some(
                json!({ "field": "limit", "from": js::jnum(from), "to": js::jnum(to), "label": format!("Scale it: {} a run (now {})", fmt_n(to), fmt_n(from)) }),
            );
        }
    }
    let every = trig["every"].as_str().unwrap_or("");
    if trig.is_object()
        && ["schedule", "segment"].contains(&trig["type"].as_str().unwrap_or(""))
        && !every.is_empty()
        && every != "daily"
    {
        let to = if every == "monthly" {
            "weekly"
        } else {
            "daily"
        };
        return Some(
            json!({ "field": "every", "from": every, "to": to, "label": format!("Scale it: run {to} (now {every})") }),
        );
    }
    None
}

/// The play's own campaign: one that no other play or table has sent to. Paused with the play, resumed on undo.
async fn own_campaign(db: &PgPool, ws: &str, play: &Value) -> Result<Option<String>> {
    let seq = play["live_spec"]["destinations"]
        .as_array()
        .and_then(|d| d.iter().find(|d| d["type"] == "sequencer"));
    let Some(cid) = seq
        .map(|d| &d["config"]["campaign_id"])
        .filter(|c| crate::toolkit::js::truthy(c))
    else {
        return Ok(None);
    };
    let cid = s(cid);
    let other: bool = sqlx::query_scalar(
        "select exists(select 1 from sends s join tables t on t.id = s.table_id left join play_runs r on r.id = t.play_run_id
          where t.workspace_id::text = $1 and s.campaign_id = $2 and r.play_id is distinct from $3::uuid)",
    )
    .bind(ws)
    .bind(&cid)
    .bind(s(&play["id"]))
    .fetch_one(db)
    .await?;
    Ok((!other).then_some(cid))
}

fn broken_why(x: &super::metrics::Numbers, l: &Limits) -> String {
    match x.per_lead {
        Some(p) if p != 0. => format!(
            "1 lead per {} people over {} sent (over {} is broken)",
            fmt_n(p),
            fmt_n(x.contacts),
            fmt_n(l.get("pcpl_broken"))
        ),
        _ => format!(
            "No lead from {} people sent (over {} per lead is broken)",
            fmt_n(x.contacts),
            fmt_n(l.get("pcpl_broken"))
        ),
    }
}

/// PCPL by play and by segment → cards. Automatic pauses happen only for a new card.
pub async fn pcpl_rules(db: &PgPool, ws: &str, ev: &[Value], fired: &mut Vec<Value>) -> Result<()> {
    use super::metrics::{Numbers, numbers_by};
    use super::rules::fire;
    let (l, auto_pause) = loop_settings(db, ws).await;
    let exists = |rule: &'static str, key: String| async move {
        sqlx::query_scalar::<_, bool>("select exists(select 1 from outbound_cards where workspace_id::text = $1 and rule = $2 and key = $3)")
            .bind(ws)
            .bind(rule)
            .bind(key)
            .fetch_one(db)
            .await
    };
    let good = |x: &Numbers| {
        x.positive >= 3.
            && x.contacts >= l.get("min_contacts")
            && x.per_lead.is_some_and(|p| p < l.get("pcpl_good"))
    };
    let broken = |x: &Numbers| {
        x.contacts >= l.get("pcpl_judge") && x.per_lead.is_none_or(|p| p > l.get("pcpl_broken"))
    };
    let judge = l.get("pcpl_judge");
    for (pid, x) in numbers_by(db, ws, "play", ev).await? {
        if pid == "other" {
            continue;
        }
        let p: Option<Value> = sqlx::query_scalar(
            "select jsonb_build_object('id', id, 'name', name, 'status', status, 'live_spec', live_spec, 'live_trigger', live_trigger) from plays where id::text = $1 and workspace_id::text = $2",
        )
        .bind(&pid)
        .bind(ws)
        .fetch_optional(db)
        .await?;
        let Some(p) = p else { continue };
        let name = s(&p["name"]);
        if broken(&x) {
            let key = format!("play:{pid}:{}", (x.contacts / judge).floor());
            if p["status"] != "live" || exists("pcpl_pause", key.clone()).await? {
                continue;
            }
            let camp = own_campaign(db, ws, &p).await?;
            if auto_pause {
                let (undo, _) = Box::pin(do_action(
                    db,
                    ws,
                    &json!({ "kind": "pause_play", "play_id": pid, "campaign_id": camp }),
                ))
                .await?;
                fire(db, ws, fired, json!({ "rule": "pcpl_pause", "key": key, "title": format!("{name}: paused"), "why": broken_why(&x, &l), "next": "Rework the offer or the list, then resume", "auto": true, "undo": undo })).await?;
            } else {
                fire(db, ws, fired, json!({ "rule": "pcpl_pause", "key": key, "title": format!("{name}: broken"), "why": broken_why(&x, &l), "next": "Pause this play", "action": { "kind": "pause_play", "play_id": pid, "campaign_id": camp } })).await?;
            }
        } else if good(&x) {
            let sc = scale_of(&p);
            fire(db, ws, fired, json!({ "rule": "pcpl_scale", "key": format!("play:{pid}"), "title": format!("{name}: 1 lead per {}", fmt_n(x.per_lead.unwrap_or(0.))),
                "why": format!("{} leads from {} people (under {}: scale it)", fmt_n(x.positive), fmt_n(x.contacts), fmt_n(l.get("pcpl_good"))),
                "next": sc.as_ref().map_or_else(|| json!("Open the play"), |s| s["label"].clone()),
                "action": if sc.is_some() { json!({ "kind": "scale_play", "play_id": pid }) } else { json!({ "kind": "open", "href": format!("/outbound/plays/{pid}") }) } })).await?;
        }
    }
    let paused = paused_refs(db, ws).await?;
    for (r, x) in numbers_by(db, ws, "segment", ev).await? {
        let name = x.label.clone();
        if broken(&x) {
            let key = format!("seg:{r}:{}", (x.contacts / judge).floor());
            if paused.contains(&r) || exists("pcpl_pause", key.clone()).await? {
                continue;
            }
            let a = json!({ "kind": "pause_segment", "ref": r, "name": name, "why": broken_why(&x, &l) });
            if auto_pause {
                let (undo, _) = Box::pin(do_action(db, ws, &a)).await?;
                fire(db, ws, fired, json!({ "rule": "pcpl_pause", "key": key, "title": format!("{name}: sending paused"), "why": broken_why(&x, &l), "next": "Its rows are held back at send", "auto": true, "undo": undo })).await?;
            } else {
                fire(db, ws, fired, json!({ "rule": "pcpl_pause", "key": key, "title": format!("{name}: broken"), "why": broken_why(&x, &l), "next": "Pause this segment", "action": a })).await?;
            }
        } else if good(&x) {
            let more = super::more::can_find_more(db, ws, &r).await;
            let action = if more {
                json!({ "kind": "find_more", "ref": r, "name": name })
            } else {
                json!({ "kind": "open", "href": segment_href(db, &r).await? })
            };
            fire(db, ws, fired, json!({ "rule": "pcpl_scale", "key": format!("seg:{r}"), "title": format!("{name}: 1 lead per {}", fmt_n(x.per_lead.unwrap_or(0.))),
                "why": format!("{} leads from {} people (under {}: scale it)", fmt_n(x.positive), fmt_n(x.contacts), fmt_n(l.get("pcpl_good"))),
                "next": if more { "Find 200 more like these" } else { "Send the rest of this segment" }, "action": action })).await?;
        }
    }
    Ok(())
}

async fn segment_href(db: &PgPool, r: &str) -> Result<String> {
    if let Some(v) = r.strip_prefix("view:") {
        let t: Option<String> =
            sqlx::query_scalar("select table_id::text from table_views where id::text = $1")
                .bind(v)
                .fetch_optional(db)
                .await?;
        if let Some(t) = t {
            return Ok(format!("/outbound/t/{t}"));
        }
    }
    Ok("/outbound/people".into())
}

/// One move and its undo (and, for find-more, what it found). Shared by the rules (automatic) and the cards.
pub async fn do_action(db: &PgPool, ws: &str, a: &Value) -> Result<(Value, Value)> {
    let none = Value::Null;
    match a["kind"].as_str().unwrap_or("") {
        k @ ("pause_play" | "resume_play") => {
            let on = k == "resume_play";
            crate::plays::engine::set_status(
                db,
                &s(&a["play_id"]),
                if on { "live" } else { "paused" },
            )
            .await?;
            if crate::toolkit::js::truthy(&a["campaign_id"])
                && let Ok(Some(snd)) = super::sender::sender_for(db, ws, "instantly").await
            {
                let cid = s(&a["campaign_id"]);
                let _ = super::goes::switch(
                    db,
                    ws,
                    &snd,
                    &cid,
                    on,
                    None,
                    &gtm_db::effects::Who::approval(None, k),
                    k,
                )
                .await;
            }
            Ok((
                json!({ "kind": if on { "pause_play" } else { "resume_play" }, "play_id": a["play_id"], "campaign_id": a.get("campaign_id").cloned().unwrap_or(Value::Null) }),
                none,
            ))
        }
        "pause_segment" => {
            sqlx::query("insert into outbound_paused (workspace_id, ref, name, why) values ($1::uuid,$2,$3,$4) on conflict (workspace_id, ref) do nothing")
                .bind(ws)
                .bind(s(&a["ref"]))
                .bind(a["name"].as_str())
                .bind(a["why"].as_str())
                .execute(db)
                .await?;
            Ok((
                json!({ "kind": "resume_segment", "ref": a["ref"], "name": a["name"] }),
                none,
            ))
        }
        "resume_segment" => {
            sqlx::query("delete from outbound_paused where workspace_id::text = $1 and ref = $2")
                .bind(ws)
                .bind(s(&a["ref"]))
                .execute(db)
                .await?;
            Ok((
                json!({ "kind": "pause_segment", "ref": a["ref"], "name": a["name"] }),
                none,
            ))
        }
        k @ ("scale_play" | "unscale_play") => {
            let p: Option<Value> = sqlx::query_scalar(
                "select to_jsonb(p) from plays p where id::text = $1 and workspace_id::text = $2",
            )
            .bind(s(&a["play_id"]))
            .bind(ws)
            .fetch_optional(db)
            .await?;
            let Some(p) = p else {
                return Err(super::Error::Db(sqlx::Error::RowNotFound));
            };
            let sc = if k == "scale_play" {
                scale_of(&p)
            } else {
                Some(json!({ "field": a["field"], "to": a["from"], "from": null }))
            };
            let Some(sc) = sc else {
                return say("Nothing to scale on this play");
            };
            let was = if sc["field"] == "limit" {
                let l = &p["live_spec"]["source"]["limit"];
                if l.is_null() { json!(25) } else { l.clone() }
            } else {
                p["live_trigger"]["every"].clone()
            };
            if sc["field"] == "limit" {
                let set = |spec: &Value| {
                    let mut spec = spec.clone();
                    if spec["source"]["type"] == "search" {
                        spec["source"]["limit"] = sc["to"].clone();
                    }
                    spec
                };
                let same = p["spec"]["source"] == p["live_spec"]["source"];
                sqlx::query("update plays set live_spec = $2, spec = $3, updated_at = now() where id::text = $1")
                    .bind(s(&p["id"]))
                    .bind(set(&p["live_spec"]))
                    .bind(if same { set(&p["spec"]) } else { p["spec"].clone() })
                    .execute(db)
                    .await?;
            } else {
                let same = p["trigger"]["every"] == p["live_trigger"]["every"];
                let with = |t: &Value| {
                    let mut t = if t.is_object() { t.clone() } else { json!({}) };
                    t["every"] = sc["to"].clone();
                    t
                };
                sqlx::query("update plays set live_trigger = $2, trigger = $3, updated_at = now() where id::text = $1")
                    .bind(s(&p["id"]))
                    .bind(with(&p["live_trigger"]))
                    .bind(if same { with(&p["trigger"]) } else { p["trigger"].clone() })
                    .execute(db)
                    .await?;
            }
            Ok((
                if k == "scale_play" {
                    json!({ "kind": "unscale_play", "play_id": p["id"], "field": sc["field"], "from": was })
                } else {
                    Value::Null
                },
                none,
            ))
        }
        "circle_back" => {
            let r = circle_back(db, ws, &s(&a["table_id"])).await?;
            Ok((
                json!({ "kind": "drop_circle_back", "table_id": r["table_id"] }),
                none,
            ))
        }
        "drop_circle_back" => {
            let t = s(&a["table_id"]);
            let sent: bool =
                sqlx::query_scalar("select exists(select 1 from sends where table_id::text = $1)")
                    .bind(&t)
                    .fetch_one(db)
                    .await?;
            if sent {
                return say("Some of it was sent already");
            }
            let run: Option<Option<String>> = sqlx::query_scalar("select play_run_id::text from tables where id::text = $1 and workspace_id::text = $2")
                .bind(&t)
                .bind(ws)
                .fetch_optional(db)
                .await?;
            sqlx::query("delete from tables where id::text = $1 and workspace_id::text = $2")
                .bind(&t)
                .bind(ws)
                .execute(db)
                .await?;
            if let Some(Some(run)) = run {
                sqlx::query("delete from play_runs where id::text = $1")
                    .bind(run)
                    .execute(db)
                    .await?;
            }
            Ok((none.clone(), none))
        }
        "find_more" => {
            let r = super::more::find_more(
                db,
                super::tbl::providers().as_ref(),
                ws,
                &s(&a["ref"]),
                None,
            )
            .await?;
            let undo = if crate::toolkit::js::truthy(&r["added"]) {
                json!({ "kind": "drop_more", "id": r["id"] })
            } else {
                Value::Null
            };
            Ok((undo, r))
        }
        "drop_more" => {
            super::more::undo_more(db, ws, &s(&a["id"])).await?;
            Ok((none.clone(), none))
        }
        "remove_reply_contact" => {
            remove_reply_contact(db, ws, &s(&a["id"])).await?;
            Ok((none.clone(), none))
        }
        "open" => Ok((none.clone(), none)),
        _ => say("That action isn't available"),
    }
}

// ---- reply mining ----------------------------------------------------------------------------------------------------
const W: &str = "[A-Za-z0-9_]";
static EMAIL_G: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"[A-Za-z0-9_.+-]+@[A-Za-z0-9_-]+(?:\.[A-Za-z0-9_-]+)+").expect("re")
});
const NAME: &str = "([A-Z][a-z'’-]+(?:\\s+[A-Z][a-z'’-]+){0,2})";
static TITLE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"(?i)\b((?:head|vp|vice president|director|manager|lead) of [a-z&/ ]{2,30}?|chief [a-z]+ officer|ceo|cto|coo|cfo|cmo|cro|founder|co-founder|owner|(?:[a-z]+ ){0,2}manager|(?:[a-z]+ )?director)\b").expect("re")
});
fn re(p: &str) -> regex::Regex {
    regex::Regex::new(p).expect("re")
}
fn caps(s: &str) -> String {
    re(r"[\s._-]+")
        .split(s)
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Does this reply name someone else to talk to? Wrong person and left the company always count; an out-of-office only
/// when it points somewhere ("please contact …", an email in the text).
pub fn may_name(intent: &str, text: &str) -> bool {
    if intent == "wrong_person" || intent == "left" {
        return true;
    }
    if intent != "ooo" {
        return false;
    }
    EMAIL_G.is_match(text)
        || re(r"(?i)\b(contact|reach out to|email|get in touch with|speak to|talk to|in my absence)\b").is_match(text)
}

/// Stand-in for the AI (WRITER=mock): the contact a reply names, from plain patterns. `{name, email, title}` or None.
pub fn rule_contact(text: &str, from_email: &str) -> Option<Value> {
    let _ = W;
    let body = match text.find("\n>") {
        Some(i) => &text[..i],
        None => text,
    };
    let body = re(r"(?i)On .{5,80} wrote:[\s\S]*$")
        .replace(body, "")
        .into_owned();
    let from = from_email.to_lowercase();
    let emails: Vec<String> = EMAIL_G
        .find_iter(&body)
        .map(|m| {
            let e = m.as_str().to_lowercase();
            e.strip_suffix('.').map(str::to_owned).unwrap_or(e)
        })
        .filter(|e| *e != from)
        .collect();
    let email = emails.first().cloned();
    let lead = re(&format!(
        r"\b(?:contact|reach out to|talk to|speak (?:to|with)|email|try|loop in|cc|replaced by|successor is|handed (?:this |it )?over to|took over from me is|get in touch with|ask)\s+(?:my colleague\s+|our\s+[A-Za-z ]{{2,30}}?,?\s+)?{NAME}"
    ));
    let mut name: Option<String> = lead.captures(&body).map(|c| c[1].to_owned());
    if name.is_none()
        && let Some(e) = &email
    {
        let m2 = re(&format!(
            r"(?i){NAME}\s*[,(<]?\s*(?:at\s+)?{}",
            regex::escape(e)
        ));
        if let Some(c) = m2.captures(&body)
            && c[1].starts_with(|ch: char| ch.is_ascii_uppercase())
        {
            name = Some(c[1].to_owned());
        }
    }
    if name.is_none()
        && re(r"\b[A-Z][a-z]+ (handles|runs|looks after|owns|is in charge of)\b").is_match(&body)
    {
        name = re(r"\b([A-Z][a-z]+(?:\s[A-Z][a-z]+)?) (?:handles|runs|looks after|owns|is in charge of)\b")
            .captures(&body)
            .map(|c| c[1].to_owned());
    }
    if name.as_deref().is_some_and(|n| {
        re(r"^(I|We|Our|The|Please|Thanks|Hi|Hello|Dear|Best|Regards|Monday|Tuesday|Wednesday|Thursday|Friday)\b").is_match(n)
    }) {
        name = None;
    }
    if name.is_none()
        && let Some(e) = &email
    {
        let local = e.split('@').next().unwrap_or("");
        let dotted = re("[._-]").is_match(local);
        let ok = if dotted {
            !re(r"^(info|sales|hello|team|support|admin|office|contact)\b").is_match(local)
        } else {
            re("^[a-z]{3,}$").is_match(local)
                && !re("^(info|sales|hello|team|support|admin|office|contact|careers|jobs)$")
                    .is_match(local)
        };
        if ok {
            name = Some(caps(local));
        }
    }
    let title = TITLE
        .captures(&body)
        .map(|c| gtm_core::job_title::job_title(&c[1]));
    if name.is_none() && email.is_none() {
        return None;
    }
    Some(json!({ "name": name, "email": email, "title": title }))
}

/// The AI pulls the new contact out of the reply; WRITER=mock or no AI: the plain patterns.
pub async fn extract_contact(ws: &str, text: &str, from_email: &str) -> Result<Option<Value>> {
    let o = super::sender::Out::for_ws(ws);
    if o.writer_mock {
        return Ok(rule_contact(text, from_email));
    }
    let schema = json!({ "type": "object", "properties": { "found": { "type": "boolean" }, "name": { "type": "string" }, "email": { "type": "string" }, "title": { "type": "string" } }, "required": ["found"] });
    let ctx = json!({ "reply": crate::toolkit::js::slice(text, 2000), "sender": from_email });
    match super::replies::write_field(&o, "This is a reply to our cold email. If it names another person we should contact instead (wrong person, they left the company, an out-of-office naming a colleague), extract that person. Use only what the reply says; never guess an email. found = false when no one is named.", Some(&schema), &ctx).await {
        Ok((out, _)) => {
            if !crate::toolkit::js::truthy(&out["found"]) {
                return Ok(None);
            }
            let email = EMAIL_G.find(&s(&out["email"]).to_lowercase()).map(|m| m.as_str().to_owned());
            let name = Some(super::st(&out["name"])).filter(|x| !x.is_empty());
            if name.is_none() && email.is_none() {
                return Ok(None);
            }
            let title = Some(super::st(&out["title"])).filter(|x| !x.is_empty());
            Ok(Some(json!({ "name": name, "email": email.filter(|e| *e != from_email.to_lowercase()), "title": title })))
        }
        Err(super::Error::NotConnected(_)) => Ok(rule_contact(text, from_email)),
        Err(e) => Err(e),
    }
}

/// A first line for someone a colleague pointed us to (the AI; on hold until it's connected).
async fn referral_line(db: &PgPool, ws: &str, ctx: &Value) -> Result<Option<String>> {
    let o = super::sender::Out::for_ws(ws);
    if o.writer_mock && !super::settings::writer_connected(db, ws).await? {
        return Ok(None);
    }
    let k = crate::write::knowledge::knowledge_for(db, ws, "outbound").await;
    let prompt = crate::write::knowledge::with_knowledge(
        "Write the first line of an email to someone their colleague pointed us to (they said this person is the right one to talk to). One sentence, plain words, no dashes, nothing invented.",
        &k,
    );
    match super::replies::write_field(&o, &prompt, None, ctx).await {
        Ok((out, _)) => {
            let t = s(&out["text"]).replace(['—', '–'], ",");
            let t = crate::toolkit::js::trim(&t).to_owned();
            Ok((!t.is_empty()).then_some(t))
        }
        Err(super::Error::NotConnected(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

/// After a reply is read: if it names a new contact, add them and propose them for the same play. Once per reply.
pub async fn mine_reply(db: &PgPool, ws: &str, r: &Value, intent: &str) -> Result<Option<Value>> {
    if !may_name(intent, &s(&r["body"])) {
        return Ok(None);
    }
    let rid = s(&r["id"]);
    let done: bool = sqlx::query_scalar(
        "select exists(select 1 from outbound_reply_contacts where reply_id::text = $1)",
    )
    .bind(&rid)
    .fetch_one(db)
    .await?;
    if done {
        return Ok(None);
    }
    let save = |x: Value| {
        let rid = rid.clone();
        async move {
            let o = |k: &str| x[k].as_str().map(str::to_owned);
            Ok::<Option<Value>, super::Error>(sqlx::query_scalar(
                "insert into outbound_reply_contacts (workspace_id, reply_id, status, name, email, title, company, why, play_id, table_id, row_id, entity_id) values ($1::uuid,$2::uuid,$3,$4,$5,$6,$7,$8,$9::uuid,$10::uuid,$11::uuid,$12::uuid)
                 on conflict (reply_id) do nothing returning to_jsonb(outbound_reply_contacts.*)",
            )
            .bind(ws)
            .bind(rid)
            .bind(o("status"))
            .bind(o("name"))
            .bind(o("email"))
            .bind(o("title"))
            .bind(o("company"))
            .bind(o("why"))
            .bind(o("play_id"))
            .bind(o("table_id"))
            .bind(o("row_id"))
            .bind(o("entity_id"))
            .fetch_optional(db)
            .await?)
        }
    };
    let who = if r["name"].is_null() {
        s(&r["email"])
    } else {
        s(&r["name"])
    };
    let reason = match intent {
        "wrong_person" => "said they're not the right person",
        "left" => "left the company",
        _ => "is away and named a colleague",
    };
    let Some(c) = extract_contact(ws, &s(&r["body"]), &s(&r["email"])).await? else {
        return save(json!({ "status": "none", "company": r["company"], "why": format!("{who} {reason}; no one named") })).await;
    };
    let email = c["email"].as_str().map(str::to_lowercase);
    let cname = c["name"].as_str().map(str::to_owned);
    let named = cname.clone().or_else(|| email.clone()).unwrap_or_default();
    if let Some(e) = &email {
        let blocked = super::settings::excluded_domains(db, ws).await?;
        let seen: bool = sqlx::query_scalar(
            "select exists(select 1 from sends where workspace_id::text = $1 and lower(email) = $2 union all select 1 from outbound_reply_contacts where workspace_id::text = $1 and lower(email) = $2 and status in ('proposed','added'))",
        )
        .bind(ws)
        .bind(e)
        .fetch_one(db)
        .await?;
        let dom = e.split('@').nth(1).unwrap_or("");
        if seen || blocked.contains(e) || blocked.contains(dom) {
            return save(json!({ "status": "known", "name": cname, "email": e, "title": c["title"], "company": r["company"], "why": format!("{who} named {named}, already known or never-contact") })).await;
        }
        let d = super::onemessage::drafts_for(db, ws, std::slice::from_ref(e), None).await?;
        if let Some(d) = d.get(e) {
            return save(json!({ "status": "in_review", "name": cname, "email": e, "title": c["title"], "company": r["company"], "why": format!("{who} named {named}, already drafted in Review"), "play_id": d["play_id"], "table_id": d["table_id"] })).await;
        }
        if super::onemessage::threads_for(db, ws, std::slice::from_ref(e), None)
            .await?
            .contains_key(e)
        {
            return save(json!({ "status": "in_thread", "name": cname, "email": e, "title": c["title"], "company": r["company"], "why": format!("{who} named {named}, already in a reply thread") })).await;
        }
    }
    let by_send = crate::toolkit::js::truthy(&r["send_id"]);
    let src: Option<Value> = sqlx::query_scalar(&format!(
        "select jsonb_build_object('table_id', s.table_id, 'row_id', s.row_id, 'data', rw.data, 'play_id', r2.play_id) from sends s join rows rw on rw.id = s.row_id join tables t on t.id = s.table_id left join play_runs r2 on r2.id = t.play_run_id
          where t.workspace_id::text = $1 and {} order by s.created_at desc limit 1",
        if by_send { "s.id::text = $2" } else { "lower(s.email) = $2" }
    ))
    .bind(ws)
    .bind(if by_send { s(&r["send_id"]) } else { s(&r["email"]).to_lowercase() })
    .fetch_optional(db)
    .await?;
    let domain = match &email {
        Some(e) => json!(e.split('@').nth(1).unwrap_or("")),
        None => src
            .as_ref()
            .map(|x| x["data"]["domain"].clone())
            .unwrap_or(Value::Null),
    };
    let company = if r["company"].is_null() {
        src.as_ref()
            .map(|x| x["data"]["company"].clone())
            .unwrap_or(Value::Null)
    } else {
        r["company"].clone()
    };
    let why = format!("{who} {reason} and named {named}");
    let mut f = serde_json::Map::new();
    for (k, v) in [
        ("full_name", json!(cname)),
        ("email", json!(email)),
        ("title", c["title"].clone()),
        ("company", company.clone()),
        ("domain", domain.clone()),
        ("source", json!("From a reply")),
        ("referred_by", r["email"].clone()),
    ] {
        f.insert(k.into(), v);
    }
    let key = email.clone().unwrap_or_else(|| {
        format!(
            "{}|{}",
            cname
                .clone()
                .unwrap_or_else(|| "undefined".into())
                .to_lowercase(),
            s(&domain)
        )
    });
    let (ent, _) =
        crate::plays::audiences::upsert_record(db, ws, "person", &key, cname.as_deref(), &f)
            .await?;
    let play_id = src
        .as_ref()
        .map(|x| x["play_id"].clone())
        .unwrap_or(Value::Null);
    let (Some(src), Some(e)) = (src, email.clone()) else {
        return save(json!({ "status": "added", "name": cname, "email": email, "title": c["title"], "company": company,
            "why": if email.is_some() { why } else { format!("{why}; no email given") }, "entity_id": ent, "play_id": play_id })).await;
    };
    let referrer = if r["name"].is_null() {
        s(&r["email"])
    } else {
        s(&r["name"])
    };
    let row = add_reply_row(db, ws, &src, &json!({ "name": cname, "email": e, "title": c["title"], "company": company, "domain": domain, "referrer": referrer, "reply": s(&r["body"]), "reply_id": rid })).await?;
    save(json!({ "status": "proposed", "name": cname, "email": e, "title": c["title"], "company": company, "why": why, "play_id": src["play_id"], "table_id": src["table_id"], "row_id": row, "entity_id": ent })).await
}

/// The new person as a row of the original table: their email and name filled from the reply (nothing paid runs), and a
/// first line from the AI, so they show in Review under the same play.
async fn add_reply_row(db: &PgPool, ws: &str, src: &Value, p: &Value) -> Result<String> {
    use crate::toolkit::js;
    let table = s(&src["table_id"]);
    let row_src = s(&src["row_id"]);
    let cols = gtm_engine::tables::get_columns(db, &table).await?;
    let seg = segments_for(db, &table, std::slice::from_ref(&row_src))
        .await?
        .remove(&row_src);
    let person: Option<String> = sqlx::query_scalar(
        "select c.column_id::text from cells c where c.row_id::text = $1 and c.value->'data' ? 'name' and c.value->'data' ? 'title' limit 1",
    )
    .bind(&row_src)
    .fetch_optional(db)
    .await?;
    let email_cols: Vec<String> = cols
        .iter()
        .filter(|c| {
            c.kind == "waterfall"
                && c.config["steps"]
                    .as_array()
                    .is_some_and(|st| st.iter().any(|x| x["op"] == "email.find"))
        })
        .map(|c| c.id.to_string())
        .collect();
    let line = cols
        .iter()
        .find(|c| c.kind == "ai" && c.key == "first_line")
        .or_else(|| cols.iter().find(|c| c.kind == "ai"));
    let pname = s(&p["name"]);
    let first = pname
        .split(' ')
        .next()
        .filter(|x| !x.is_empty())
        .unwrap_or("there")
        .to_owned();
    let text = match line {
        Some(_) => {
            referral_line(db, ws, &json!({ "first_name": first, "contact": pname, "title": s(&p["title"]), "company": s(&p["company"]), "referred_by": p["referrer"], "their_reply": js::slice(&s(&p["reply"]), 800) })).await?
        }
        None => None,
    };
    let input: Vec<(&str, Value)> = vec![
        ("company", p["company"].clone()),
        ("domain", p["domain"].clone()),
        ("full_name", p["name"].clone()),
        ("name", p["name"].clone()),
        ("title", p["title"].clone()),
        ("email", p["email"].clone()),
        ("work_email", p["email"].clone()),
        ("source", json!("From a reply")),
    ];
    let mut data = src["data"].as_object().cloned().unwrap_or_default();
    for (k, v) in &input {
        if js::truthy(v) {
            data.insert((*k).into(), v.clone());
        }
    }
    if let Some((n, r)) = &seg {
        data.insert("_segment".into(), json!({ "name": n, "ref": r }));
    }
    data.insert("from_reply".into(), p["reply_id"].clone());
    let mut tx = db.begin().await?;
    let row: String = sqlx::query_scalar("insert into rows (table_id, source, data) values ($1::uuid, 'reply', $2) returning id::text")
        .bind(&table)
        .bind(Value::Object(data))
        .fetch_one(&mut *tx)
        .await?;
    let who = if p["name"].is_null() {
        p["email"].clone()
    } else {
        p["name"].clone()
    };
    for col in &cols {
        let cid = col.id.to_string();
        let val: Option<(&str, Option<Value>, Option<&str>)> = if col.kind == "input"
            && input.iter().any(|(k, v)| *k == col.key && js::truthy(v))
        {
            let v = input
                .iter()
                .find(|(k, _)| *k == col.key)
                .map(|x| x.1.clone())
                .unwrap_or_default();
            Some((
                "done",
                Some(json!({ "display": js::string(&v), "data": v })),
                None,
            ))
        } else if person.as_deref() == Some(cid.as_str()) {
            Some((
                "done",
                Some(
                    json!({ "display": who, "data": { "name": who, "title": if p["title"].is_null() { json!("") } else { p["title"].clone() }, "email": p["email"], "from_reply": true } }),
                ),
                None,
            ))
        } else if email_cols.contains(&cid) {
            Some((
                "done",
                Some(
                    json!({ "display": p["email"], "data": { "email": p["email"], "verified": null, "chain": [], "from_reply": true } }),
                ),
                None,
            ))
        } else if line.is_some_and(|l| l.id == col.id) {
            match &text {
                Some(t) => Some((
                    "done",
                    Some(json!({ "display": t, "data": { "text": t, "from_reply": true } })),
                    None,
                )),
                None => Some((
                    "on_hold",
                    None,
                    Some("Waiting for your Claude or ChatGPT · reconnect it to carry on"),
                )),
            }
        } else {
            None
        };
        if let Some((status, value, error)) = val {
            sqlx::query("insert into cells (row_id, column_id, table_id, status, value, column_version, payer, error) values ($1::uuid,$2,$3::uuid,$4,$5,$6,'included',$7)")
                .bind(&row)
                .bind(col.id)
                .bind(&table)
                .bind(status)
                .bind(value)
                .bind(col.version)
                .bind(error)
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    Ok(row)
}

/// Undo for a mined contact: their row goes (unless already sent); the person record stays as a record of the reply.
pub async fn remove_reply_contact(db: &PgPool, ws: &str, id: &str) -> Result<Value> {
    let row: Option<String> = sqlx::query_scalar::<_, Option<String>>(
        "select row_id::text from outbound_reply_contacts where id::text = $1 and workspace_id::text = $2",
    )
    .bind(id)
    .bind(ws)
    .fetch_one(db)
    .await?;
    if let Some(row) = row {
        let sent: bool =
            sqlx::query_scalar("select exists(select 1 from sends where row_id::text = $1)")
                .bind(&row)
                .fetch_one(db)
                .await?;
        if sent {
            return say("Already sent");
        }
        sqlx::query("delete from rows where id::text = $1")
            .bind(&row)
            .execute(db)
            .await?;
    }
    sqlx::query(
        "update outbound_reply_contacts set status = 'removed', row_id = null where id::text = $1",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(json!({ "ok": true }))
}

// ---- circle back -----------------------------------------------------------------------------------------------------
pub struct CirclePeople {
    pub keep: Vec<(String, String, chrono::DateTime<chrono::Utc>)>,
    pub left: Value,
    pub sent: usize,
}

/// Who a circle back goes to: the people a table emailed, minus anyone who replied (an out-of-office isn't a reply),
/// bounced, opted out or is on the never-contact list.
pub async fn circle_back_people(db: &PgPool, ws: &str, table: &str) -> Result<CirclePeople> {
    let sent: Vec<(String, String, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "select distinct on (lower(email)) row_id::text, lower(email), created_at from sends where table_id::text = $1 and email is not null order by lower(email), created_at",
    )
    .bind(table)
    .fetch_all(db)
    .await?;
    let emails: Vec<String> = sent.iter().map(|x| x.1.clone()).collect();
    let set = |q: &'static str| {
        let emails = emails.clone();
        async move {
            Ok::<HashSet<String>, sqlx::Error>(
                sqlx::query_scalar::<_, Option<String>>(q)
                    .bind(ws)
                    .bind(emails)
                    .fetch_all(db)
                    .await?
                    .into_iter()
                    .flatten()
                    .collect(),
            )
        }
    };
    let mut replied = set("select lower(email) from outbound_replies where workspace_id::text = $1 and lower(email) = any($2) and coalesce(intent, '') <> 'ooo'").await?;
    replied.extend(set("select distinct lower(email) from outbound_events where workspace_id::text = $1 and kind in ('reply','interest') and lower(email) = any($2)").await?);
    let bounced = set("select distinct lower(email) from outbound_events where workspace_id::text = $1 and kind = 'bounce' and lower(email) = any($2)").await?;
    let opt = set("select distinct lower(email) from outbound_events where workspace_id::text = $1 and kind = 'opt_out' and lower(email) = any($2)").await?;
    let blocked = super::settings::excluded_domains(db, ws).await?;
    let (mut r, mut b, mut o) = (0, 0, 0);
    let n = sent.len();
    let keep = sent
        .into_iter()
        .filter(|x| {
            let e = &x.1;
            if replied.contains(e) {
                r += 1;
                return false;
            }
            if bounced.contains(e) {
                b += 1;
                return false;
            }
            if opt.contains(e)
                || blocked.contains(e)
                || blocked.contains(e.split('@').nth(1).unwrap_or(""))
            {
                o += 1;
                return false;
            }
            true
        })
        .collect();
    Ok(CirclePeople {
        keep,
        left: json!({ "replied": r, "bounced": b, "opted_out": o }),
        sent: n,
    })
}

fn base_name(play_name: Option<&str>, name: &str) -> String {
    match play_name {
        Some(p) => p.to_owned(),
        None => re(r" · \d+ \w+( · test)?$").replace(name, "").into_owned(),
    }
}

/// Lists sent circle_days ago (and up to 4 weeks after) that haven't been circled back: one card each.
pub async fn circle_back_rules(
    db: &PgPool,
    ws: &str,
    fired: &mut Vec<Value>,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<()> {
    let (l, _) = loop_settings(db, ws).await;
    let cd = l.get("circle_days");
    let from = now - chrono::Duration::milliseconds(((cd + 28.) * 86_400_000.) as i64);
    let to = now - chrono::Duration::milliseconds((cd * 86_400_000.) as i64);
    let due: Vec<(String, chrono::DateTime<chrono::Utc>, String, Option<String>)> = sqlx::query_as(
        "select s.table_id::text, max(s.created_at), t.name, p.name from sends s join tables t on t.id = s.table_id
           left join play_runs r on r.id = t.play_run_id left join plays p on p.id = r.play_id
          where t.workspace_id::text = $1 and not (coalesce(t.brief, '{}'::jsonb) ? 'circle_back') group by s.table_id, t.name, p.name having max(s.created_at) between $2 and $3",
    )
    .bind(ws)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await?;
    for (tid, last, name, play) in due {
        let c = circle_back_people(db, ws, &tid).await?;
        if c.keep.len() < 10 {
            continue;
        }
        let out = ["replied", "bounced", "opted_out"]
            .iter()
            .map(|k| c.left[*k].as_f64().unwrap_or(0.))
            .sum::<f64>();
        let weeks =
            crate::toolkit::js::round((now - last).num_milliseconds() as f64 / (7. * 86_400_000.));
        let extra = if out > 0. {
            format!(" · {} left out (replied, bounced or opted out)", fmt_n(out))
        } else {
            String::new()
        };
        super::rules::fire(db, ws, fired, json!({ "rule": "circle_back", "key": tid, "title": format!("{}: circle back", base_name(play.as_deref(), &name)),
            "why": format!("{} people emailed {}, {} weeks ago{extra}", fmt_n(c.keep.len() as f64), day_label(last), crate::toolkit::js::num_str(weeks)),
            "next": "Same list, new angle", "action": { "kind": "circle_back", "table_id": tid } })).await?;
    }
    Ok(())
}

/// "Same list, new angle": a new run on the same rows minus the left-out, their found values copied (nothing paid runs
/// again) and a new first line from the AI. It waits in Review.
pub async fn circle_back(db: &PgPool, ws: &str, table: &str) -> Result<Value> {
    let t: Value = sqlx::query_scalar(
        "select to_jsonb(t) || jsonb_build_object('play_id', r.play_id, 'version', r.version, 'play_name', p.name) from tables t left join play_runs r on r.id = t.play_run_id left join plays p on p.id = r.play_id where t.id::text = $1 and t.workspace_id::text = $2",
    )
    .bind(table)
    .bind(ws)
    .fetch_one(db)
    .await?;
    if crate::toolkit::js::truthy(&t["brief"]["circle_back"]) {
        return say("This list was already a circle back");
    }
    let made: bool = sqlx::query_scalar("select exists(select 1 from tables where workspace_id::text = $1 and brief->'circle_back'->>'from' = $2)")
        .bind(ws)
        .bind(table)
        .fetch_one(db)
        .await?;
    if made {
        return say("Already circled back");
    }
    let c = circle_back_people(db, ws, table).await?;
    if c.keep.is_empty() {
        return say("No one left to circle back to");
    }
    let now = chrono::Utc::now();
    let stamp = day_label(now);
    let ids: Vec<String> = c.keep.iter().map(|k| k.0.clone()).collect();
    let segs = segments_for(db, table, &ids).await?;
    let cols = gtm_engine::tables::get_columns(db, table).await?;
    let line = cols
        .iter()
        .find(|x| x.kind == "ai" && x.key == "first_line")
        .or_else(|| cols.iter().find(|x| x.kind == "ai"))
        .cloned();
    let weeks = 6f64.max(crate::toolkit::js::round(
        (now - c.keep[0].2).num_milliseconds() as f64 / (7. * 86_400_000.),
    ));
    let angle = format!(
        "\n\nThis is a second email to the same person, {} weeks after the first, which opened with: \"{{{{previous_line}}}}\". They didn't reply. Take a new angle; don't repeat it or mention the first email.",
        crate::toolkit::js::num_str(weeks)
    );
    let tname = s(&t["name"]);
    let base = base_name(t["play_name"].as_str(), &tname);
    let mut brief = t["brief"].as_object().cloned().unwrap_or_default();
    brief.insert("circle_back".into(), json!({ "from": table, "at": now.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(), "left": c.left }));
    let mut tx = db.begin().await?;
    let nt: String = sqlx::query_scalar("insert into tables (workspace_id, name, entity_type, brief) values ($1::uuid,$2,$3,$4) returning id::text")
        .bind(ws)
        .bind(format!("{base} · new angle · {stamp}"))
        .bind(t["entity_type"].as_str())
        .bind(Value::Object(brief))
        .fetch_one(&mut *tx)
        .await?;
    if crate::toolkit::js::truthy(&t["play_id"]) {
        let run: String = sqlx::query_scalar("insert into play_runs (play_id, version, test, trigger, table_id, status, records_in, finished_at, summary) values ($1::uuid,$2,false,'circle_back',$3::uuid,'done',$4,now(),$5) returning id::text")
            .bind(s(&t["play_id"]))
            .bind(t["version"].as_i64().unwrap_or(0) as i32)
            .bind(&nt)
            .bind(c.keep.len() as i32)
            .bind(json!({ "note": format!("Same list, new angle: {} people from {tname}", c.keep.len()) }))
            .fetch_one(&mut *tx)
            .await?;
        sqlx::query("update tables set play_run_id = $2::uuid where id::text = $1")
            .bind(&nt)
            .bind(run)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("insert into columns (table_id, key, name, kind, config, run_condition, depends_on, position, version) select $1::uuid, key, name, kind, config, run_condition, depends_on, position, version from columns where table_id::text = $2")
        .bind(&nt)
        .bind(table)
        .execute(&mut *tx)
        .await?;
    let pos: i32 = sqlx::query_scalar(
        "select (coalesce(max(position), 0) + 1)::int from columns where table_id::text = $1",
    )
    .bind(&nt)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("insert into columns (table_id, key, name, kind, config, position) values ($1::uuid, 'previous_line', 'Last first line', 'input', '{}', $2) on conflict do nothing")
        .bind(&nt)
        .bind(pos)
        .execute(&mut *tx)
        .await?;
    if let Some(l) = &line {
        let mut cfg = l.config.as_object().cloned().unwrap_or_default();
        let prompt = if l.config["prompt"].is_null() {
            "Write the first line.".to_owned()
        } else {
            s(&l.config["prompt"])
        };
        cfg.insert("prompt".into(), json!(prompt + &angle));
        let mut ctx = l.config["context"].as_object().cloned().unwrap_or_default();
        ctx.insert("previous_line".into(), json!("{{previous_line}}"));
        ctx.insert("circle_back".into(), json!(true));
        cfg.insert("context".into(), Value::Object(ctx));
        sqlx::query("update columns set config = $3, depends_on = array_append(depends_on, 'previous_line') where table_id::text = $1 and key = $2")
            .bind(&nt)
            .bind(&l.key)
            .bind(Value::Object(cfg))
            .execute(&mut *tx)
            .await?;
    } else {
        sqlx::query("insert into columns (table_id, key, name, kind, config, run_condition, depends_on, position) values ($1::uuid, 'first_line', 'First line', 'ai', $2, null, '{previous_line}', $3)")
            .bind(&nt)
            .bind(json!({ "prompt": format!("Write the first line of a cold email to {{{{company}}}}.{angle}"), "context": { "company": "{{company}}", "previous_line": "{{previous_line}}", "circle_back": true }, "copy_check": true }))
            .bind(pos + 1)
            .execute(&mut *tx)
            .await?;
    }
    let new_cols: Vec<(uuid::Uuid, String, i32)> =
        sqlx::query_as("select id, key, version from columns where table_id::text = $1")
            .bind(&nt)
            .fetch_all(&mut *tx)
            .await?;
    let by_key: HashMap<String, (uuid::Uuid, i32)> =
        new_cols.into_iter().map(|(i, k, v)| (k, (i, v))).collect();
    let old_key: HashMap<uuid::Uuid, String> = cols.iter().map(|x| (x.id, x.key.clone())).collect();
    let prev_col = by_key["previous_line"];
    for (row_id, _, _) in &c.keep {
        let data: Option<Value> = sqlx::query_scalar("select data from rows where id::text = $1")
            .bind(row_id)
            .fetch_optional(&mut *tx)
            .await?
            .flatten();
        let prev: String = sqlx::query_scalar::<_, Option<String>>(
            "select first_line from sends where row_id::text = $1 order by created_at limit 1",
        )
        .bind(row_id)
        .fetch_optional(&mut *tx)
        .await?
        .flatten()
        .unwrap_or_default();
        let mut d = data
            .and_then(|d| d.as_object().cloned())
            .unwrap_or_default();
        if let Some((n, r)) = segs.get(row_id) {
            d.insert("_segment".into(), json!({ "name": n, "ref": r }));
        }
        d.insert("previous_line".into(), json!(prev));
        let row: String = sqlx::query_scalar("insert into rows (table_id, source, data) values ($1::uuid, 'circle_back', $2) returning id::text")
            .bind(&nt)
            .bind(Value::Object(d))
            .fetch_one(&mut *tx)
            .await?;
        let cells: Vec<(uuid::Uuid, Option<Value>, Option<i32>)> = sqlx::query_as("select column_id, value, column_version from cells where row_id::text = $1 and status = 'done'")
            .bind(row_id)
            .fetch_all(&mut *tx)
            .await?;
        for (cid, value, ver) in cells {
            let Some(key) = old_key.get(&cid) else {
                continue;
            };
            if line.as_ref().is_some_and(|l| &l.key == key) {
                continue;
            }
            let Some((to, tv)) = by_key.get(key) else {
                continue;
            };
            sqlx::query("insert into cells (row_id, column_id, table_id, status, value, column_version, payer) values ($1::uuid,$2,$3::uuid,'done',$4,$5,'included')")
                .bind(&row)
                .bind(to)
                .bind(&nt)
                .bind(value)
                .bind(ver.unwrap_or(*tv))
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query("insert into cells (row_id, column_id, table_id, status, value, column_version, payer) values ($1::uuid,$2,$3::uuid,'done',$4,$5,'included')")
            .bind(&row)
            .bind(prev_col.0)
            .bind(&nt)
            .bind(json!({ "display": prev, "data": prev }))
            .bind(prev_col.1)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    let lkey = line.as_ref().map(|l| l.key.clone());
    if let Some(l) = gtm_engine::tables::get_columns(db, &nt)
        .await?
        .into_iter()
        .find(|x| x.kind == "ai" && (Some(&x.key) == lkey.as_ref() || x.key == "first_line"))
    {
        gtm_engine::runs::create_run(db, &nt, &[l.key], "circle_back", None, false).await?;
    }
    Ok(json!({ "table_id": nt, "rows": c.keep.len(), "left": c.left }))
}

/// Contacts found in replies (8 weeks) and how many still wait in Review.
pub async fn reply_contact_counts(db: &PgPool, ws: &str) -> Result<Value> {
    let (proposed, added, found): (i32, i32, i32) = sqlx::query_as(
        "select count(*) filter (where status = 'proposed')::int, count(*) filter (where status = 'added')::int, count(*) filter (where status in ('proposed','added'))::int
           from outbound_reply_contacts where workspace_id::text = $1 and created_at > now() - interval '56 days'",
    )
    .bind(ws)
    .fetch_one(db)
    .await?;
    let waiting: i32 = sqlx::query_scalar(
        "select count(*)::int from outbound_reply_contacts x where x.workspace_id::text = $1 and x.status = 'proposed' and x.row_id is not null
           and not exists (select 1 from sends s where s.row_id = x.row_id) and not exists (select 1 from skips k where k.row_id = x.row_id)",
    )
    .bind(ws)
    .fetch_one(db)
    .await?;
    Ok(json!({ "found": found, "proposed": proposed, "added": added, "waiting": waiting }))
}
