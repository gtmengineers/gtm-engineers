//! ABM and PR (the app's `pipeline/engine/abm-pr-tools.ts`): the target account list (add, read with its signals and
//! buying committee, remove), personalised page versions, and PR's story ideas, journalists and pitches. Same server
//! code the screens call. A company with its own ABM changes its list only in ABM's own panels.

use super::{Out, T, bad, db, fe, max_len, min_len, opt_num, opt_str, req_str, req_strs};
use gtm_areas::abm::{accounts as acc, pages as pg, signals};
use gtm_areas::b::areas::own::for_tools as fv;
use gtm_areas::pr::{angles, journalists, pitches, util::rid};
use gtm_areas::toolkit::js::{self, truthy};
use serde_json::{Value, json};

pub const NAMES: &[&str] = &[
    "abm_accounts",
    "abm_add_accounts",
    "abm_account",
    "abm_remove_account",
    "pr_story_ideas",
    "pr_pitches",
    "abm_pages",
    "abm_page_draft",
    "pr_journalists",
    "pr_find_journalists",
    "pr_pitch_draft",
];
const IN_ABM_ADD: &str = "Nothing added: target accounts go in through ABM › Set up ABM (or Plan your accounts once it's set up), from the ICPs, a spreadsheet or HubSpot, where the person sees what each costs";
const IN_ABM_REMOVE: &str =
    "Nothing removed: a target account is changed on its own page in ABM, by the person";

fn arr(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn nn(v: &Value) -> Value {
    if v.is_null() { Value::Null } else { v.clone() }
}
fn now() -> f64 {
    super::now_ms() as f64
}
fn ms(v: &Value) -> f64 {
    v.as_str()
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map_or(f64::NAN, |t| t.timestamp_millis() as f64)
}

fn account_view(t: &T, a: &Value) -> Value {
    json!({ "account_id": a["id"], "name": a["name"], "domain": a["domain"], "tier": a["tier"], "stage": a["stage"], "days_in_stage": a["daysInStage"],
        "score": a["score"], "change_7d": a["delta"], "last_signal_at": a["lastSignalAt"], "top_signal": nn(&a["top"]), "people": a["people"],
        "url": t.link(&format!("/abm/accounts/{}", js::string(&a["id"]))) })
}

/// A company's own ABM: its live signals, newest first.
fn live_signals(a: &Value) -> Vec<&Value> {
    let mut v: Vec<&Value> = arr(&a["signals"])
        .iter()
        .filter(|s| !truthy(&s["ignored"]))
        .collect();
    v.sort_by(|p, q| {
        ms(&q["at"])
            .partial_cmp(&ms(&p["at"]))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    v
}
fn flow_account_view(t: &T, d: &Value, a: &Value) -> Value {
    let x = fv::account(d, a, now());
    let top = live_signals(a).into_iter().next();
    json!({ "account_id": a["id"], "name": a["name"], "domain": a["domain"], "tier": x["tier"], "stage": fv::stage(&a["stage"]),
        "days_in_stage": fv::days_in_stage(a, now()), "score": x["score"], "change_7d": x["week"],
        "last_signal_at": top.map_or(Value::Null, |s| nn(&s["at"])), "top_signal": top.map_or(Value::Null, |s| nn(&s["what"])),
        "people": arr(&a["people"]).len(), "url": t.link("/abm") })
}

async fn own_abm(t: &T<'_>) -> Result<bool, String> {
    gtm_areas::b::frame_company::own_abm(t.db(), t.co)
        .await
        .map_err(fe)
}
/// The company's ABM document, or None before it's set up.
async fn abm_doc(t: &T<'_>) -> Result<Option<Value>, String> {
    let (d, v) = gtm_areas::abm_flow::store::load(t.db(), t.co)
        .await
        .map_err(fe)?;
    Ok((v != 0).then_some(d))
}

fn tier_arg(t: &T, a: &Value) -> Result<Option<i64>, String> {
    match opt_num(t, a, "tier")? {
        None => Ok(None),
        Some(n) if n.fract() != 0.0 => Err(bad(t, "tier", "Expected integer, received float")),
        Some(n) if !(1.0..=3.0).contains(&n) => Err(bad(
            t,
            "tier",
            if n < 1.0 {
                "Number must be greater than or equal to 1"
            } else {
                "Number must be less than or equal to 3"
            },
        )),
        Some(n) => Ok(Some(n as i64)),
    }
}

async fn accounts(t: &T<'_>, a: &Value) -> Out {
    let tier = tier_arg(t, a)?;
    if own_abm(t).await? {
        let d = abm_doc(t).await?;
        let xs: Vec<Value> = d
            .as_ref()
            .map(|d| {
                arr(&d["accounts"])
                    .iter()
                    .map(|x| flow_account_view(t, d, x))
                    .filter(|x| tier.is_none_or(|n| x["tier"] == json!(n)))
                    .collect()
            })
            .unwrap_or_default();
        let mut out = json!({ "accounts": xs, "url": t.link("/abm") });
        if !d.as_ref().is_some_and(|d| truthy(&d["setup"]["done"])) {
            out["note"] = json!("ABM isn't set up yet: the person sets it up in ABM");
        }
        return Ok(out);
    }
    let xs: Vec<Value> = acc::list(t.db(), t.co)
        .await
        .map_err(fe)?
        .iter()
        .filter(|x| tier.is_none_or(|n| x["tier"] == json!(n)))
        .map(|x| account_view(t, x))
        .collect();
    Ok(json!({ "accounts": xs, "url": t.link("/abm/accounts") }))
}

async fn add_accounts(t: &T<'_>, a: &Value) -> Out {
    let domains = req_strs(t, a, "domains", 1, 50)?;
    let tier = tier_arg(t, a)?.unwrap_or(3);
    if own_abm(t).await? {
        return Err(IN_ABM_ADD.into());
    }
    let picks: Vec<Value> = domains
        .iter()
        .map(|d| json!({ "domain": d, "tier": tier }))
        .collect();
    let r = acc::pick(t.db(), t.co, &t.who(), &picks)
        .await
        .map_err(fe)?;
    Ok(
        json!({ "added": r["added"], "accounts": arr(&r["accounts"]).iter().map(|x| account_view(t, x)).collect::<Vec<_>>(), "url": t.link("/abm/accounts") }),
    )
}

async fn account(t: &T<'_>, a: &Value) -> Out {
    let id = req_str(t, a, "account_id")?;
    let missing = || format!("No account with id \"{id}\" · abm_accounts lists them");
    if own_abm(t).await? {
        let d = abm_doc(t).await?;
        let found = d.as_ref().and_then(|d| {
            arr(&d["accounts"])
                .iter()
                .find(|x| x["id"] == json!(id))
                .map(|x| (d, x))
        });
        let Some((d, x)) = found else {
            return Err(missing());
        };
        let sigs: Vec<Value> = live_signals(x)
            .into_iter()
            .take(30)
            .map(|s| json!({ "kind": fv::signal_kind(s), "at": s["at"], "source": s["source"], "detail": s["what"] }))
            .collect();
        let committee: Vec<Value> = arr(&x["people"])
            .iter()
            .take(20)
            .map(|p| {
                let y = fv::person(x, p);
                json!({ "name": y["name"], "title": y["title"], "role": y["role"] })
            })
            .collect();
        return Ok(super::merge(
            flow_account_view(t, d, x),
            json!({ "signals": sigs, "committee": committee }),
        ));
    }
    let all = acc::list(t.db(), t.co).await.map_err(fe)?;
    let Some(x) = all.iter().find(|x| x["id"] == json!(id)) else {
        return Err(missing());
    };
    let xid = js::string(&x["id"]);
    let sigs: Vec<Value> = signals::timeline(t.db(), t.co, &xid, 30)
        .await
        .map_err(fe)?
        .iter()
        .map(|s| json!({ "kind": s["kind"], "at": s["at"], "source": s["source"], "detail": s["detail"] }))
        .collect();
    let people = acc::committee_of(t.db(), t.co, &xid)
        .await
        .unwrap_or_default();
    let committee: Vec<Value> = people
        .iter()
        .take(20)
        .map(|p| json!({ "name": p["name"], "title": p["title"], "role": p["role"] }))
        .collect();
    Ok(super::merge(
        account_view(t, x),
        json!({ "signals": sigs, "committee": committee }),
    ))
}

async fn pages(t: &T<'_>) -> Out {
    let r = pg::list_versions(t.db(), t.co).await.map_err(fe)?;
    let versions: Vec<Value> = arr(&r["versions"])
        .iter()
        .map(|v| json!({ "version_id": v["id"], "for": format!("{}: {}", js::string(&v["scope"]), js::string(&v["label"])), "page": v["path"],
            "status": v["status"], "headline": nn(&v["swaps"]["h1"]), "flags": v["flags"], "views": v["views"] }))
        .collect();
    Ok(
        json!({ "versions": versions, "tier1_accounts": r["choices"]["accounts"], "industries": r["choices"]["industries"],
        "tag_seen": r["tagSeen"], "url": t.link("/abm/pages") }),
    )
}

async fn page_draft(t: &T<'_>, a: &Value) -> Out {
    let scope = req_str(t, a, "scope")?;
    if !["account", "industry", "tier"].contains(&scope) {
        return Err(bad(
            t,
            "scope",
            &format!(
                "Invalid enum value. Expected 'account' | 'industry' | 'tier', received '{scope}'"
            ),
        ));
    }
    let value = req_str(t, a, "value")?;
    let page = opt_str(t, a, "page")?.unwrap_or("*");
    let (h, l, b) = (
        req_str(t, a, "headline")?,
        req_str(t, a, "line")?,
        req_str(t, a, "button")?,
    );
    max_len(t, "headline", h, 90)?;
    max_len(t, "line", l, 200)?;
    max_len(t, "button", b, 40)?;
    let link = opt_str(t, a, "button_link")?;
    let v = pg::create_version(
        t.db(),
        t.co,
        &json!({ "scope": scope, "value": value, "path": page }),
    )
    .await
    .map_err(fe)?;
    let vid = js::string(&v["id"]);
    // The AI wrote the copy: no in-app draft runs for it.
    sqlx::query(
        "update abm_page_versions set draft_state = null, draft_error = null where id::text = $1",
    )
    .bind(&vid)
    .execute(t.db())
    .await
    .map_err(db)?;
    let mut patch = json!({ "h1": h, "sub": l, "ctaText": b });
    if let Some(x) = link {
        patch["ctaHref"] = json!(x);
    }
    let out = pg::edit_version(t.db(), t.co, &vid, &patch)
        .await
        .map_err(fe)?;
    Ok(
        json!({ "version_id": out["id"], "for": out["label"], "page": out["path"], "status": out["status"], "flags": out["flags"],
        "waiting_on_person": true, "url": t.link("/abm/pages"), "next": "Tell the person it's in ABM › Pages to approve" }),
    )
}

async fn find_journalists(t: &T<'_>, a: &Value) -> Out {
    let topic = req_str(t, a, "topic")?;
    let (status, js) =
        journalists::search_journalists(&t.api.pr, t.co, t.who.unwrap_or("ai"), topic)
            .await
            .map_err(fe)?;
    let found: Vec<Value> = js
        .iter()
        .take(30)
        .map(|j| json!({ "journalist_id": j["id"], "name": j["name"], "outlet": j["outlet"], "beat": j["beat"],
            "recent": arr(&j["articles"]).iter().take(2).map(|x| x["title"].clone()).collect::<Vec<_>>() }))
        .collect();
    Ok(json!({ "status": status, "found": found, "url": t.link("/pr/journalists") }))
}

async fn pitch_draft(t: &T<'_>, a: &Value) -> Out {
    let ids = req_strs(t, a, "journalist_ids", 1, 50)?;
    let title = req_str(t, a, "title")?;
    max_len(t, "title", title, 120)?;
    let subject = req_str(t, a, "subject")?;
    max_len(t, "subject", subject, 200)?;
    let body = req_str(t, a, "body")?;
    min_len(t, "body", body, 80)?;
    max_len(t, "body", body, 3000)?;
    let story = opt_str(t, a, "story_idea_id")?;
    let mut opening = std::collections::HashMap::new();
    match &a["openings"] {
        Value::Null => {}
        Value::Array(v) => {
            for (i, o) in v.iter().enumerate() {
                let (Some(j), Some(text)) = (o["journalist_id"].as_str(), o["opening"].as_str())
                else {
                    return Err(bad(t, &format!("openings.{i}"), "Required"));
                };
                max_len(t, &format!("openings.{i}.opening"), text, 600)?;
                opening.insert(j.to_owned(), text.to_owned());
            }
        }
        _ => return Err(bad(t, "openings", "Expected array")),
    }
    let js: Vec<(String, Option<String>, Option<String>, bool)> = sqlx::query_as(
        "select id, email, name, coalesce(dont_pitch, false) from pr_journalists where company_id = $1 and id = any($2)",
    )
    .bind(t.co)
    .bind(&ids)
    .fetch_all(t.db())
    .await
    .map_err(db)?;
    if js.is_empty() {
        return Err("None of those journalists are in the company's list · pr_journalists or pr_find_journalists".into());
    }
    let angle: Option<String> = match story {
        Some(s) => sqlx::query_scalar("select id from pr_angles where id = $1 and company_id = $2")
            .bind(s)
            .bind(t.co)
            .fetch_optional(t.db())
            .await
            .map_err(db)?,
        None => None,
    };
    let now_ms = super::now_ms();
    let id = rid("pp", now_ms);
    let strip = |s: &str| s.replace(['—', '–'], ",").trim().to_owned();
    let mut blocked = 0;
    let mut whys = vec![];
    for (_, email, _, dont) in &js {
        let why = journalists::blocked_why(&t.api.pr, t.co, email.as_deref(), *dont)
            .await
            .map_err(fe)?;
        if why.is_some() {
            blocked += 1;
        }
        whys.push(why);
    }
    let mut tx = t.db().begin().await.map_err(db)?;
    sqlx::query("insert into pr_pitches (id, company_id, kind, angle_id, title, angle_kind, subject, body, exclusive, state, created_by) values ($1,$2,'journalists',$3,$4,'react',$5,$6,'none','review',$7)")
        .bind(&id)
        .bind(t.co)
        .bind(&angle)
        .bind(title)
        .bind(strip(subject))
        .bind(strip(body))
        .bind(t.who())
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    for ((jid, email, name, _), why) in js.iter().zip(&whys) {
        sqlx::query("insert into pr_pitch_msgs (id, pitch_id, company_id, journalist_id, to_email, to_name, skipped, opening) values ($1,$2,$3,$4,$5,$6,$7,$8)")
            .bind(rid("pm", now_ms))
            .bind(&id)
            .bind(t.co)
            .bind(jid)
            .bind(email)
            .bind(name)
            .bind(why)
            .bind(strip(opening.get(jid).map_or("", String::as_str)))
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    tx.commit().await.map_err(db)?;
    Ok(
        json!({ "pitch_id": id, "to": js.len() - blocked, "left_out": blocked, "state": "review", "waiting_on_person": true,
        "url": t.link(&format!("/pr/pitches/{id}")), "next": "Tell the person it's in PR › Pitches to approve and send" }),
    )
}

pub async fn run(t: &T<'_>, a: &Value) -> Out {
    let pr = &t.api.pr;
    match t.name {
        "abm_accounts" => accounts(t, a).await,
        "abm_add_accounts" => add_accounts(t, a).await,
        "abm_account" => account(t, a).await,
        "abm_remove_account" => {
            let id = req_str(t, a, "account_id")?;
            if own_abm(t).await? {
                return Err(IN_ABM_REMOVE.into());
            }
            acc::remove(t.db(), t.co, id).await.map_err(fe)?;
            Ok(json!({ "removed": id, "url": t.link("/abm/accounts") }))
        }
        "pr_story_ideas" => {
            let ideas = angles::list_angles(pr, t.co, false).await.map_err(fe)?;
            Ok(
                json!({ "ideas": ideas.into_iter().take(30).collect::<Vec<_>>(), "url": t.link("/pr/story-ideas") }),
            )
        }
        "pr_pitches" => Ok(
            json!({ "pitches": pitches::list_pitches(pr, t.co, "").await.map_err(fe)?, "url": t.link("/pr/pitches") }),
        ),
        "abm_pages" => pages(t).await,
        "abm_page_draft" => page_draft(t, a).await,
        "pr_journalists" => {
            let q = opt_str(t, a, "search")?.unwrap_or("");
            let js = journalists::list_journalists(pr, t.co, None, q)
                .await
                .map_err(fe)?;
            let rows: Vec<Value> = js
                .iter()
                .take(50)
                .map(|j| json!({ "journalist_id": j["id"], "name": j["name"], "outlet": j["outlet"], "beat": j["beat"], "email": j["emailStatus"],
                    "recent": arr(&j["articles"]).iter().take(3).map(|x| x["title"].clone()).collect::<Vec<_>>(),
                    "last_pitched": j["lastPitched"], "blocked": j["blocked"] }))
                .collect();
            Ok(json!({ "journalists": rows, "url": t.link("/pr/journalists") }))
        }
        "pr_find_journalists" => find_journalists(t, a).await,
        "pr_pitch_draft" => pitch_draft(t, a).await,
        _ => Err(format!("Unknown tool {}", t.name)),
    }
}
