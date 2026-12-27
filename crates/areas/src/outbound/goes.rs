//! What leaves for the customer's sending tool: a campaign made, people added to one, a campaign switched
//! on or off, a LinkedIn lead. Each is claimed first (`gtm_db::effects`), tried once, and its answer saved, so a retry,
//! a second window or a crash gets the saved result; a lost answer is looked up in the tool, else a person checks.
use super::sender::{CampaignSpec, PushResult, Sender, SenderLead};
use super::{Error, Result, s, say};
use crate::plays::destinations::{self as D, PushOut, Sequencer};
use chrono::{DateTime, Utc};
use futures::StreamExt;
use gtm_db::effects::{self, Act, Claim, Fail, Key, Who};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};

pub const CAMPAIGN: &str = "instantly.campaign";
pub const PUSH: &str = "outbound.push";
pub const SWITCH: &str = "instantly.switch";
pub const REPLY: &str = "instantly.reply";
pub const LEAD: &str = "outbound.lead";

/// How a tool client words "it may have gone through": a dropped connection, a timeout, a 5xx.
pub const NO_ANSWER: &str = "No clear answer from";
pub fn no_answer(tool: &str, why: &str) -> String {
    if why.is_empty() {
        format!("{NO_ANSWER} {tool}")
    } else {
        format!("{NO_ANSWER} {tool}: {why}")
    }
}
pub fn text_fail(why: String) -> Fail {
    if why.starts_with(NO_ANSWER) {
        Fail::Uncertain(why)
    } else {
        Fail::Refused(why)
    }
}
pub fn fail_of(e: &Error) -> Fail {
    text_fail(e.to_string())
}
/// The words for an action that isn't out.
pub fn not_out<T>(a: &Act) -> Result<T> {
    say(a.why())
}

/// Make a campaign once per `target` (what it's for). Made before and still in the tool: that one. A lost answer: the
/// tool is asked whether a new campaign with this name is there. `plan` is kept with it, so an interrupted send can be
/// finished as it was made ([`unfinished`]).
pub async fn make_campaign(
    db: &PgPool,
    ws: &str,
    snd: &Sender,
    target: &str,
    who: &Who,
    spec: &CampaignSpec,
    plan: Option<&Value>,
) -> Result<(String, String)> {
    let there = snd.campaigns().await?;
    let named = |list: &[Value]| -> Vec<String> {
        list.iter()
            .filter(|c| c["name"] == spec.name.as_str())
            .map(|c| s(&c["id"]))
            .collect()
    };
    let mut input = json!({ "name": spec.name, "before": named(&there) });
    if let Some(p) = plan {
        input["plan"] = p.clone();
    }
    for rev in 1..=100 {
        let key = Key::new(ws, CAMPAIGN, target, rev.to_string());
        let what = format!("Campaign “{}” in Instantly", spec.name);
        let a = effects::act(db, &key, who, &what, &input, |_| async move {
            let (id, name) = snd.create_campaign(spec).await.map_err(|e| fail_of(&e))?;
            if id.is_empty() {
                return Err(Fail::Uncertain(no_answer("Instantly", "no campaign id")));
            }
            Ok((Some(id.clone()), json!({ "id": id, "name": name })))
        })
        .await?;
        match &a {
            Act::Did(_, v) => return Ok((s(&v["id"]), s(&v["name"]))),
            Act::Already(x) => {
                let id = x.result_id.clone().unwrap_or_default();
                if there.iter().any(|c| s(&c["id"]) == id) {
                    return Ok((id, s(&x.result["name"])));
                }
                // Deleted in the tool since: this yes makes a new one.
            }
            Act::Uncertain(_) => {
                if let Some(x) = effects::open_for(db, ws, CAMPAIGN, target).await?
                    && let Ok(now) = snd.campaigns().await
                {
                    let before: Vec<String> = x.input["before"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(s)
                        .collect();
                    let new: Vec<Value> = now
                        .into_iter()
                        .filter(|c| c["name"] == x.input["name"] && !before.contains(&s(&c["id"])))
                        .collect();
                    if let [c] = new.as_slice() {
                        let id = s(&c["id"]);
                        let v = json!({ "id": id, "name": c["name"] });
                        effects::settle_found(db, ws, &x.id, Some(&id), &v).await?;
                        return Ok((id, s(&c["name"])));
                    }
                }
                return not_out(&a);
            }
            _ => return not_out(&a),
        }
    }
    say("Too many campaigns with this name: pick another name")
}

/// A second window may have added some of these people a moment ago. (Weeks later is a new round, picked on purpose: the
/// list already leaves out whoever may not hear from us again.)
async fn none_sent(
    db: &PgPool,
    ws: &str,
    campaign: &str,
    emails: &[String],
) -> std::result::Result<(), Fail> {
    let n: i64 = sqlx::query_scalar(
        "select count(*) from sends where workspace_id::text = $1 and campaign_id = $2 and lower(email) = any($3) and created_at > now() - interval '10 minutes'",
    )
    .bind(ws)
    .bind(campaign)
    .bind(emails)
    .fetch_one(db)
    .await
    .map_err(|e| Fail::Refused(e.to_string()))?;
    if n > 0 {
        return Err(Fail::Refused(format!(
            "{n} of them just went out from another window. Open the list again"
        )));
    }
    Ok(())
}

/// Add people to a campaign once per `target` and exact list.
#[allow(clippy::too_many_arguments)]
pub async fn push(
    db: &PgPool,
    d: &Sequencer,
    campaign: &str,
    leads: &[Value],
    target: &str,
    who: &Who,
    what: &str,
) -> Result<PushOut> {
    let input = json!({ "campaign": campaign, "leads": leads });
    let key = Key::new(&d.workspace, PUSH, target, Key::content_revision(&input));
    let emails: Vec<String> = leads
        .iter()
        .map(|l| s(&l["email"]).to_lowercase())
        .collect();
    let a = effects::act(db, &key, who, what, &input, |_| async move {
        none_sent(db, &d.workspace, campaign, &emails).await?;
        let r = D::push_leads(db, d, campaign, leads)
            .await
            .map_err(text_fail)?;
        Ok((
            None,
            json!({ "added": r.added, "skipped": r.skipped, "ids": r.ids }),
        ))
    })
    .await?;
    let Some((_, v)) = a.out() else {
        return not_out(&a);
    };
    Ok(PushOut {
        added: v["added"].as_u64().unwrap_or(0) as usize,
        skipped: serde_json::from_value(v["skipped"].clone()).unwrap_or(None),
        ids: serde_json::from_value(v["ids"].clone()).unwrap_or(None),
    })
}

/// A send that stopped part way (the app quit, a stage failed) and has some of these `drafts`: its target and what it
/// was sending (`make_campaign`'s `plan`). The next Send finishes it, on the same campaign.
pub async fn unfinished(
    db: &PgPool,
    ws: &str,
    drafts: &[Value],
) -> Result<Option<(String, Value)>> {
    Ok(sqlx::query_as(
        "select target, input->'plan' from external_actions
          where company_id = $1::uuid and kind = $2 and starts_with(target, 'drafts:') and state <> 'failed'
            and input ? 'plan' and not (input ? 'finished')
            and exists (select 1 from jsonb_array_elements(input->'plan'->'drafts') d where $3::jsonb @> jsonb_build_array(d->'id'))
          order by claimed_at limit 1",
    )
    .bind(ws)
    .bind(CAMPAIGN)
    .bind(json!(drafts))
    .fetch_optional(db)
    .await?)
}
/// The send of `target` is over: nothing to finish any more.
pub async fn finished(db: &PgPool, ws: &str, target: &str) -> Result<()> {
    sqlx::query(
        "update external_actions set input = input || '{\"finished\": true}' where company_id = $1::uuid and kind = $2 and target = $3 and input ? 'plan'",
    )
    .bind(ws)
    .bind(CAMPAIGN)
    .bind(target)
    .execute(db)
    .await?;
    Ok(())
}

/// Add people to `target`'s campaign, carrying on from earlier tries: people the tool already took for it are never
/// sent again; a try whose answer was lost is settled by asking the tool who is there; only the rest go now (the tool
/// itself also skips anyone already in the workspace). The answer counts all of it.
#[allow(clippy::too_many_arguments)]
pub async fn add_rest(
    db: &PgPool,
    ws: &str,
    snd: &Sender,
    campaign: &str,
    leads: &[SenderLead],
    target: &str,
    who: &Who,
    what: &str,
) -> Result<PushResult> {
    let emails_of = |input: &Value| -> Vec<String> {
        input["leads"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|l| s(&l["email"]).to_lowercase())
            .collect()
    };
    if let Some(x) = effects::open_for(db, ws, PUSH, target).await?
        && x.state == "uncertain"
        && x.input["campaign"] == campaign
    {
        let asked = emails_of(&x.input);
        let look = futures::stream::iter(asked.clone())
            .map(|em| async move { (snd.find_lead(&em).await, em) })
            .buffer_unordered(4)
            .collect::<Vec<_>>()
            .await;
        let mut ids: HashMap<String, String> = HashMap::new();
        for (l, em) in look {
            // The tool can't say: the action's card asks a person.
            let Ok(l) = l else {
                return say(x.error.unwrap_or_else(|| no_answer("Instantly", "")));
            };
            if let Some(l) = l.filter(|l| l.campaign.as_deref() == Some(campaign)) {
                ids.insert(em, l.id);
            }
        }
        if ids.is_empty() {
            effects::settle_not_found(db, ws, &x.id).await?;
        } else {
            let missing: Vec<&String> = asked.iter().filter(|e| !ids.contains_key(*e)).collect();
            let v = json!({ "added": ids.len(), "skipped": [0, 0, 0, 0], "ids": ids, "missing": missing });
            effects::settle_found(db, ws, &x.id, None, &v).await?;
        }
    }
    let before: Vec<(Value, Value)> = sqlx::query_as(
        "select input, coalesce(result, 'null'::jsonb) from external_actions
          where company_id = $1::uuid and kind = $2 and target = $3 and state = 'done' and input->>'campaign' = $4 order by claimed_at",
    )
    .bind(ws)
    .bind(PUSH)
    .bind(target)
    .bind(campaign)
    .fetch_all(db)
    .await?;
    let mut all = PushResult::default();
    let mut asked: HashSet<String> = HashSet::new();
    let mut add = |r: PushResult| {
        all.added += r.added;
        for (a, b) in all.skipped.iter_mut().zip(r.skipped) {
            *a += b;
        }
        all.ids.extend(r.ids);
    };
    for (input, v) in &before {
        let missing: Vec<String> = serde_json::from_value(v["missing"].clone()).unwrap_or_default();
        asked.extend(
            emails_of(input)
                .into_iter()
                .filter(|e| !missing.contains(e)),
        );
        let mut r = push_result(v);
        if r.added == 0 && v.is_null() {
            // A person said it went out: everyone in it counts as taken.
            for e in emails_of(input) {
                r.ids.insert(e, String::new());
            }
            r.added = r.ids.len();
        }
        add(r);
    }
    let rest: Vec<SenderLead> = leads
        .iter()
        .filter(|l| !asked.contains(&l.email.to_lowercase()))
        .cloned()
        .collect();
    if !rest.is_empty() {
        let r = add_leads(db, ws, snd, campaign, &rest, target, who, what).await?;
        // Without names, an answer that added any counts them all.
        let mut r = r;
        if r.ids.is_empty() && r.added > 0 {
            for l in &rest {
                r.ids.insert(l.email.to_lowercase(), String::new());
            }
        }
        add(r);
    }
    Ok(all)
}
fn push_result(v: &Value) -> PushResult {
    PushResult {
        added: v["added"].as_u64().unwrap_or(0) as usize,
        skipped: serde_json::from_value(v["skipped"].clone()).unwrap_or_default(),
        ids: serde_json::from_value(v["ids"].clone()).unwrap_or_default(),
    }
}

/// `push` for a caller that holds the tool itself.
#[allow(clippy::too_many_arguments)]
pub async fn add_leads(
    db: &PgPool,
    ws: &str,
    snd: &Sender,
    campaign: &str,
    leads: &[SenderLead],
    target: &str,
    who: &Who,
    what: &str,
) -> Result<PushResult> {
    let list: Vec<Value> = leads
        .iter()
        .map(|l| json!({ "email": l.email, "custom": l.custom }))
        .collect();
    let input = json!({ "campaign": campaign, "leads": list });
    let key = Key::new(ws, PUSH, target, Key::content_revision(&input));
    let emails: Vec<String> = leads.iter().map(|l| l.email.to_lowercase()).collect();
    let a = effects::act(db, &key, who, what, &input, |_| async move {
        none_sent(db, ws, campaign, &emails).await?;
        let r = snd
            .add_leads(campaign, leads)
            .await
            .map_err(|e| fail_of(&e))?;
        Ok((
            None,
            json!({ "added": r.added, "skipped": r.skipped, "ids": r.ids }),
        ))
    })
    .await?;
    let Some((_, v)) = a.out() else {
        return not_out(&a);
    };
    Ok(push_result(v))
}

/// Switch a campaign on or off. Setting the same state again does no harm, so an unsure end never blocks the next
/// click: the tool is asked what state it is in. `rev` names this one switch (a person's click is always a new one).
#[allow(clippy::too_many_arguments)]
pub async fn switch(
    db: &PgPool,
    ws: &str,
    snd: &Sender,
    campaign: &str,
    on: bool,
    rev: Option<&str>,
    who: &Who,
    why: &str,
) -> Result<()> {
    let word = if on { "on" } else { "off" };
    let rev = match rev {
        Some(r) => format!("{word}:{r}"),
        None => format!("{word}:{}", uuid::Uuid::new_v4()),
    };
    let key = Key::new(ws, SWITCH, campaign, rev);
    let what = if on {
        "Start a campaign in Instantly"
    } else {
        "Pause a campaign in Instantly"
    };
    let input = json!({ "on": on, "why": why });
    let t = match effects::claim(db, &key, who, what, &input).await? {
        Claim::Go(t) => t,
        Claim::Done(_) => return Ok(()),
        c => return say(c.said()),
    };
    let r = if on {
        snd.start(campaign).await
    } else {
        snd.pause(campaign).await
    };
    let r = match r {
        Ok(()) => Ok((None, json!({ "on": on }))),
        Err(e) => match fail_of(&e) {
            Fail::Uncertain(w) => match snd.campaigns().await.ok().and_then(|cs| {
                cs.iter()
                    .find(|c| s(&c["id"]) == campaign)
                    .and_then(|c| c["active"].as_bool())
            }) {
                Some(is) if is == on => Ok((None, json!({ "on": on }))),
                Some(_) => Err(Fail::Refused(w)),
                None => Err(Fail::Uncertain(w)),
            },
            f => Err(f),
        },
    };
    let a = effects::finish(db, &t, r).await?;
    if a.out().is_some() {
        Ok(())
    } else {
        not_out(&a)
    }
}

/// When this campaign was last switched from here (paused, or resumed by a person): numbers from before it are old.
pub async fn last_switch(db: &PgPool, ws: &str, campaign: &str) -> Result<Option<DateTime<Utc>>> {
    Ok(sqlx::query_scalar(
        "select max(at) from (
           select done_at as at from external_actions where company_id = $1::uuid and kind = $2 and target = $3 and state = 'done'
           union all
           select coalesce(resolved_at, created_at) from outbound_cards where workspace_id = $1::uuid and (auto or status = 'undone')
              and rule in ('bounce_stop', 'bounce', 'drop') and split_part(key, ':', 1) = $3) x",
    )
    .bind(ws)
    .bind(SWITCH)
    .bind(campaign)
    .fetch_one(db)
    .await?)
}
