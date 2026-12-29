//! A card answered late. An Approve card waits 30 days, so its yes may come the next morning or ten days on.
//! Before a late yes runs anything, what the card says is checked again: the price, the plan's state and limit, the
//! connection it needs, and whether what it acts on is still there and unchanged. When something differs, nothing
//! runs: the card is updated, says what changed, and waits for a new yes. A card nobody answered in 30 days can be
//! prepared again in one click, checked the same way. The once-only claim (`runs::claim_approval_in`) is untouched.
use super::chat_tools::{is_paid, price_of};
use super::{AErr, AR, Cx, bad, g, sv};
use gtm_areas::b::records;
use gtm_areas::toolkit::js;
use serde_json::{Map, Value, json};

pub const NAMES: &[&str] = &["chief.prepareAgain"];

/// A yes this long after the card was made (or last checked) is checked again first.
const LATE: &str = "interval '1 hour'";

pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    match name {
        "chief.prepareAgain" => prepare_again(cx, &sv(g(b, "callId"))).await,
        _ => Err(AErr::Other(format!("no action {name}"))),
    }
}

/// A card's words and what its yes runs, as they are now.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub title: String,
    pub line: String,
    pub action: Value,
}

/// What checking a card again came to.
#[derive(Debug, PartialEq)]
pub enum Now {
    Same,
    Changed {
        card: Card,
        why: String,
    },
    /// It can't run as things are. `gone`: for good (what it acts on isn't there); else the person can put it right.
    Not {
        why: String,
        gone: bool,
    },
}

fn gone(why: impl Into<String>) -> Now {
    Now::Not {
        why: why.into(),
        gone: true,
    }
}
fn fix(why: impl Into<String>) -> Now {
    Now::Not {
        why: why.into(),
        gone: false,
    }
}
fn cents(x: f64) -> String {
    format!("${x:.2}")
}

/// The approved emails waiting to go (id → what they say), kept on a send's card so a late yes can tell they changed.
pub async fn emails_ready(db: &gtm_db::PgPool, co: &str) -> Result<Map<String, Value>, String> {
    Ok(records::of_kind(db, co, "outbound.DRAFTS")
        .await
        .map_err(|_| "couldn't read the approved emails: try again in a minute".to_owned())?
        .into_iter()
        .filter(|r| r.doc["value"]["state"] == "approved")
        .map(|r| {
            let said = json!(super::goal::hash8(&r.doc["value"].to_string()));
            (r.key, said)
        })
        .collect())
}

/// "1 email was removed and 2 were changed".
fn emails_diff(was: &Map<String, Value>, now: &Map<String, Value>) -> Option<String> {
    let left = was.keys().filter(|k| !now.contains_key(*k)).count();
    let changed = was
        .iter()
        .filter(|(k, v)| now.get(*k).is_some_and(|n| n != *v))
        .count();
    let added = now.keys().filter(|k| !was.contains_key(*k)).count();
    let n = |c: usize, what: &str| match c {
        0 => None,
        1 => Some(format!("1 email was {what}")),
        c => Some(format!("{c} emails were {what}")),
    };
    let parts: Vec<String> = [
        n(left, "taken out"),
        n(changed, "changed"),
        n(added, "added"),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| format!("{} since this card", parts.join(", ")))
}

/// The card as it would be made now.
pub async fn now(cx: &Cx<'_>, was: &Card) -> Result<Now, String> {
    let (db, co) = (cx.db(), cx.co());
    let b = &was.action["body"];
    let mut card = was.clone();
    let mut why: Vec<String> = vec![];
    // Its price now, and how its line says it.
    let mut price: Option<(f64, String)> = None;
    match was.action["name"].as_str().unwrap_or("") {
        "outbound.findLeads" => {
            let each = if b["mode"] == "companies" {
                gtm_areas::b::outbound_data::PRICE_COMPANY
            } else {
                gtm_areas::b::outbound_data::PRICE_PERSON
            };
            price = Some((
                b["limit"].as_f64().unwrap_or(25.0) * each,
                "Paid data: up to {}".into(),
            ));
        }
        "outbound.send" => {
            let ready = emails_ready(db, co).await?;
            if ready.is_empty() {
                return Ok(gone("No approved emails are left to send"));
            }
            if let Some(m) = super::outbound_jobs::send_blocked(db, co).await? {
                return Ok(fix(m));
            }
            let line = match ready.len() {
                1 => "Sends 1 email from your mailboxes".to_owned(),
                n => format!("Sends {n} emails from your mailboxes"),
            };
            match was.action["emails"].as_object() {
                Some(had) => why.extend(emails_diff(had, &ready)),
                // A card from before cards kept this: what it would send now, to look at once more.
                None => why.push("This card has waited a while: check what it sends now".into()),
            }
            if !why.is_empty() {
                card.line = line;
                card.action["emails"] = Value::Object(ready);
            }
        }
        "search.run" => {
            let (kind, each) = match b["job"].as_str().unwrap_or("") {
                "rankCheck" => ("tracked", super::chat_tools::RANK_CHECK_USD),
                "aiAnswers" => ("prompt", super::chat_tools::AI_ANSWERS_USD),
                _ => ("", super::chat_tools::KEYWORD_RESEARCH_USD),
            };
            if kind.is_empty() {
                price = Some((each, "Paid data: up to {}".into()));
            } else if let Some(batch) = b["batch"].as_array() {
                let there: Vec<String> = records::of_kind(db, co, kind)
                    .await
                    .map_err(|_| "couldn't read what to check: try again in a minute".to_owned())?
                    .into_iter()
                    .map(|r| r.key)
                    .collect();
                let what = if kind == "tracked" {
                    "keywords"
                } else {
                    "prompts"
                };
                let left: Vec<Value> = batch
                    .iter()
                    .filter(|k| there.contains(&js::string(k)))
                    .cloned()
                    .collect();
                if left.is_empty() && !batch.is_empty() {
                    return Ok(gone(format!(
                        "None of its {what} are on your list any more"
                    )));
                }
                let out = batch.len() - left.len();
                if out > 0 {
                    why.push(format!(
                        "{out} of its {} {what} were taken off",
                        batch.len()
                    ));
                }
                let n = left.len().max(1);
                price = Some((
                    n as f64 * each,
                    format!("Paid data: up to {{}} ({n} {what})"),
                ));
                card.action["body"]["batch"] = Value::Array(left);
            }
        }
        "search.write" => {
            let id = sv(&b["id"]);
            let page = super::articles::page(db, co, &id)
                .await
                .map_err(|_| "couldn't read your content plan: try again in a minute".to_owned())?;
            let Some(p) = page else {
                return Ok(gone("That page was taken off your content plan"));
            };
            // The stages the step itself takes, an update of a written page included.
            use gtm_areas::b::search_act::article;
            let (stage, step) = (article::stage(&p), sv(&b["step"]));
            let step = if step.is_empty() { "write" } else { &step };
            if !article::stages_for(step, b["again"] == json!(true))
                .is_some_and(|l| l.contains(&stage))
            {
                return Ok(gone(if stage == "Idea" {
                    format!("“{}” went back to an idea", article::title_of(&p))
                } else {
                    format!("“{}” is already written", article::title_of(&p))
                }));
            }
            price = Some((
                super::chat_tools::brief_price(db).await,
                "Paid data: about {}".into(),
            ));
        }
        n @ ("pr.findJournalists" | "pr.findIdeas") => {
            let key = if n == "pr.findIdeas" {
                "pr.angle_scan"
            } else {
                "pr.find_journalists"
            };
            price = Some((
                super::chat_tools::listed_price(db, key).await?,
                "Paid data: about {}".into(),
            ));
        }
        "chief.brandCheck" => {
            price = Some((
                super::chat_tools::BRAND_CHECK_USD,
                "Paid: about {} now, then weekly".into(),
            ));
        }
        "creatives.make" => {
            let Some((usd, line, pay)) = super::creatives_make::price_now(cx, b).await else {
                return Ok(fix(format!(
                    "There's no picture key any more: add one in {}",
                    super::creatives_make::KEY_PLACE
                )));
            };
            if sv(&b["pay"]) != pay {
                why.push(format!("It would be paid another way now ({line})"));
                card.line.clone_from(&line);
                card.action["body"]["pay"] = json!(pay);
            }
            price = Some((usd, line));
        }
        "frame.runSchedule" => {
            let r: Option<(String, String, String)> = sqlx::query_as(
                "select name, coalesce(price, ''), job from agent_schedules where company_id = $1::uuid and id = $2",
            )
            .bind(co)
            .bind(sv(&b["id"]))
            .fetch_optional(db)
            .await
            .map_err(|_| "couldn't read your schedules: try again in a minute".to_owned())?;
            let Some((_, line, job)) = r else {
                return Ok(gone("That schedule was removed"));
            };
            match super::chat_tools::schedule_cost(&line, &job) {
                Some(usd) => {
                    price = Some((
                        usd,
                        if line.is_empty() {
                            was.line.clone()
                        } else {
                            line
                        },
                    ));
                }
                // Its card says the cost isn't known, and a yes covers that.
                None if was.action["costUnknown"] == json!(true) => {}
                None => {
                    why.push("Its cost isn't known now".into());
                    card.line = "Cost not known: it may send or spend".into();
                    if let Some(a) = card.action.as_object_mut() {
                        a.remove("estUsd");
                        a.insert("costUnknown".into(), json!(true));
                    }
                }
            }
        }
        "chief.startPlan" => match super::goal::start_card(db, co, &sv(&b["id"])).await {
            Err(m) => return Ok(gone(m)),
            Ok(c) if c.action["body"]["version"] != b["version"] => {
                why.push("The plan was changed since this card".into());
                card = c;
            }
            Ok(_) => {}
        },
        _ => {}
    }
    if let Some((usd, line)) = price {
        let had = price_of(&was.action);
        if had.is_none_or(|h| (h - usd).abs() > 0.000_6) {
            why.push(match had {
                Some(h) => format!("It costs about {} now, not {}", cents(usd), cents(h)),
                None => format!("It costs about {}", cents(usd)),
            });
        }
        if !why.is_empty() {
            card.line = line.replace("{}", &cents(usd));
            let usd = json!((usd * 1000.0).round() / 1000.0);
            if card.action["body"].get("estUsd").is_some() {
                card.action["body"]["estUsd"] = usd.clone();
            }
            card.action["estUsd"] = usd;
            if let Some(a) = card.action.as_object_mut() {
                a.remove("costUnknown");
            }
            // The country is still our guess: said on the card a yes is given to.
            if card.action["guessedCountry"].is_string()
                && let Some(c) = gtm_areas::market::guess_of(db, co).await
            {
                card.line = format!("{} · {}", card.line, gtm_areas::market::guess_line(&c));
                card.action["guessedCountry"] = json!(c);
            }
        }
    } else if is_paid(&was.action)
        && price_of(&was.action).is_none()
        && was.action["costUnknown"] != json!(true)
    {
        return Ok(fix(
            "This card doesn't say what it costs: ask for it again to get a priced card",
        ));
    }
    Ok(if why.is_empty() {
        Now::Same
    } else {
        Now::Changed {
            card,
            why: why.join(". "),
        }
    })
}

/// The card kept with an answer: its words, its action, how many times it was updated, and whether it's late.
struct Kept {
    card: Card,
    rev: i64,
    late: bool,
}

async fn kept(db: &gtm_db::PgPool, co: &str, id: &str, state: &str) -> Result<Option<Kept>, AErr> {
    let r: Option<(Value, Value, bool)> = sqlx::query_as(&format!(
        "select j.progress->'approve', coalesce(j.progress->'pending', 'null'::jsonb),
                coalesce((j.progress->'approve'->>'checkedAt')::timestamptz, a.created_at, now()) < now() - {LATE}
           from jobs j left join approvals a on a.id = j.id::text and a.company_id = j.company_id
          where j.company_id = $1::uuid and j.id::text = $2 and j.kind = 'chief.ask'
            and j.progress->'approve'->>'kind' = 'action' and j.progress->'approve'->>'state' = $3"
    ))
    .bind(co)
    .bind(id)
    .bind(state)
    .fetch_optional(db)
    .await?;
    Ok(r.map(|(a, action, late)| Kept {
        rev: a["rev"].as_i64().unwrap_or(0),
        card: Card {
            title: sv(&a["title"]),
            line: sv(&a["line"]),
            action,
        },
        late,
    }))
}

/// May this plan's card still run, as things are? None: yes (or no plan's). `gone`: the plan ended.
async fn plan_says(cx: &Cx<'_>, id: &str, est: f64) -> Result<Option<(String, bool)>, AErr> {
    let mut tx = cx.db().begin().await?;
    let r = super::goal::approval_allowed_in(&mut tx, cx.co(), id, est).await?;
    let Err(super::goal::Refused::Other(m)) = r else {
        return Ok(None);
    };
    let plans: Vec<String> = gtm_engine::work_graph::owners_in(&mut tx, id)
        .await?
        .into_iter()
        .map(|o| o.plan)
        .collect();
    let ended: bool = sqlx::query_scalar(
        "select count(*) < cardinality($1::text[]) or coalesce(bool_or(state in ('cancelled', 'done')), false)
           from (select distinct id, state from goal_plans where id::text = any($1)) p",
    )
    .bind(dedup(plans))
    .fetch_one(&mut *tx)
    .await?;
    Ok(Some((m, ended)))
}
fn dedup(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v.dedup();
    v
}

/// Before a yes: Some(what changed) when nothing may run on it (the card now shows that, and waits for a new yes); None
/// when the yes counts. `seen`: the update of the card the person was looking at (another window may have updated it).
pub(crate) async fn before_yes(cx: &Cx<'_>, id: &str, seen: i64) -> Result<Option<String>, AErr> {
    let (db, co) = (cx.db(), cx.co());
    let Some(k) = kept(db, co, id, "asked").await? else {
        return Ok(None); // decided, or not here: the claim says which
    };
    // Not theirs to approve: said by the yes itself, and the card stays as it is.
    if super::need(&sv(&k.card.action["name"])).is_some_and(|n| cx.s.role < n) {
        return Ok(None);
    }
    if seen != k.rev {
        return Ok(Some(cx.tr(
            "This card was updated: look at it once more, then approve",
            &[],
        )));
    }
    if !k.late {
        return Ok(None);
    }
    let est = |a: &Value| price_of(a).unwrap_or(0.0);
    let mut out = now(cx, &k.card).await.map_err(bad)?;
    let price = match &out {
        Now::Changed { card, .. } => est(&card.action),
        _ => est(&k.card.action),
    };
    if !matches!(out, Now::Not { gone: true, .. })
        && let Some((m, ended)) = plan_says(cx, id, price).await?
    {
        out = Now::Not {
            why: m,
            gone: ended,
        };
    }
    match out {
        Now::Same => Ok(None),
        Now::Changed { card, why } => {
            update(db, co, id, k.rev, Some(&card), &why).await?;
            Ok(Some(why))
        }
        Now::Not { why, gone: false } => {
            update(db, co, id, k.rev, None, &why).await?;
            Ok(Some(why))
        }
        Now::Not { why, gone: true } => {
            end(db, co, id, &why).await?;
            Ok(Some(why))
        }
    }
}

/// The card as it is now, waiting for a new yes: its row and the answer's card in one commit, only while it still
/// waits and is the one that was checked.
async fn update(
    db: &gtm_db::PgPool,
    co: &str,
    id: &str,
    rev: i64,
    card: Option<&Card>,
    why: &str,
) -> Result<(), AErr> {
    let mut tx = db.begin().await?;
    let mut a = json!({ "changed": why });
    if let Some(c) = card {
        a["title"] = json!(c.title);
        a["line"] = json!(c.line);
        a["rev"] = json!(rev + 1);
        a["checkedAt"] = json!(chrono::Utc::now().to_rfc3339());
        sqlx::query("update approvals set title = $3, action = $4::jsonb where id = $1 and company_id = $2::uuid and state = 'pending'")
            .bind(id)
            .bind(co)
            .bind(&c.title)
            .bind(gtm_areas::wh::store::stringify(&c.action))
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query(
        "update jobs set progress = jsonb_set(progress, '{approve}', (progress->'approve') || $3::jsonb)
                || case when $4::jsonb is null then '{}'::jsonb else jsonb_build_object('pending', $4::jsonb) end
          where company_id = $1::uuid and id::text = $2 and kind = 'chief.ask' and progress->'approve'->>'state' = 'asked'
            and coalesce((progress->'approve'->>'rev')::bigint, 0) = $5",
    )
    .bind(co)
    .bind(id)
    .bind(gtm_areas::wh::store::stringify(&a))
    .bind(card.map(|c| gtm_areas::wh::store::stringify(&c.action)))
    .bind(rev)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// What it was for isn't there any more: the card ends, saying why, and nothing ran. A running plan's step stops there
/// (it can be tried again); any other card is no longer current.
async fn end(db: &gtm_db::PgPool, co: &str, id: &str, why: &str) -> Result<(), AErr> {
    let mut tx = db.begin().await?;
    let plans = gtm_engine::work_graph::owners_in(&mut tx, id).await?;
    let won = sqlx::query("update approvals set state = 'superseded', answered_at = now() where id = $1 and company_id = $2::uuid and state = 'pending'")
        .bind(id)
        .bind(co)
        .execute(&mut *tx)
        .await?;
    if won.rows_affected() == 0 {
        return Ok(()); // answered meanwhile
    }
    sqlx::query(
        "update jobs set progress = jsonb_set(progress, '{approve}', (progress->'approve') || $3::jsonb)
                || jsonb_build_object('text', coalesce(progress->>'text', '') || $4::text)
          where company_id = $1::uuid and id::text = $2 and kind = 'chief.ask' and progress->'approve'->>'state' = 'asked'",
    )
    .bind(co)
    .bind(id)
    .bind(gtm_areas::wh::store::stringify(
        &json!({ "changed": why, "state": if plans.is_empty() { "superseded" } else { "failed" } }),
    ))
    .bind(format!("\n\n{}, so this didn't run.", why.trim_end_matches('.')))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    super::goal::finished(db, id).await;
    Ok(())
}

/// A card nobody answered in time, back for a yes: checked against how things are now, with 30 more days.
async fn prepare_again(cx: &Cx<'_>, id: &str) -> AR {
    let (db, co) = (cx.db(), cx.co());
    let Some(k) = kept(db, co, id, "expired").await? else {
        return tool_again(cx, id).await;
    };
    let (card, why) = match now(cx, &k.card).await.map_err(bad)? {
        Now::Same => (k.card, None),
        Now::Changed { card, why } => (card, Some(why)),
        Now::Not { why, .. } => return Err(bad(why)),
    };
    let mut tx = db.begin().await?;
    may_again(cx, &mut tx, id, price_of(&card.action).unwrap_or(0.0)).await?;
    let back = sqlx::query(
        "update approvals set state = 'pending', answered_at = null, answered_by = null, title = $3, action = $4::jsonb,
                expires_at = now() + $5 * interval '1 second'
          where id = $1 and company_id = $2::uuid and state = 'expired'
            and not exists (select 1 from side_effects where key = 'approval:' || $1)",
    )
    .bind(id)
    .bind(co)
    .bind(&card.title)
    .bind(gtm_areas::wh::store::stringify(&card.action))
    .bind(super::runs::APPROVAL_WAIT.as_secs_f64())
    .execute(&mut *tx)
    .await?;
    let shown = asked_again(&mut tx, co, id, Some(&card), why.as_deref(), k.rev).await?;
    if back.rows_affected() == 0 || !shown {
        return Err(bad(cx.tr("Already decided", &[])));
    }
    tx.commit().await?;
    Ok(json!({ "ok": true }))
}

/// A plan's card can come back only while that run of the plan still goes and has limit left.
async fn may_again(
    cx: &Cx<'_>,
    tx: &mut sqlx::PgConnection,
    ask: &str,
    est: f64,
) -> Result<(), AErr> {
    match super::goal::approval_allowed_in(tx, cx.co(), ask, est).await? {
        Ok(()) => Ok(()),
        Err(super::goal::Refused::Superseded) => Err(bad(cx.tr(
            "The plan has moved on since this card: ask for it again in the chat",
            &[],
        ))),
        Err(super::goal::Refused::Other(m)) => Err(bad(m)),
    }
}

/// The answer's card waits again. False: it wasn't expired any more.
async fn asked_again(
    tx: &mut sqlx::PgConnection,
    co: &str,
    ask: &str,
    card: Option<&Card>,
    why: Option<&str>,
    rev: i64,
) -> Result<bool, AErr> {
    let mut a = json!({ "state": "asked", "rev": rev + 1, "changed": why, "checkedAt": chrono::Utc::now().to_rfc3339() });
    if let Some(c) = card {
        a["title"] = json!(c.title);
        a["line"] = json!(c.line);
    }
    let r = sqlx::query(
        "update jobs set progress = jsonb_set(progress, '{approve}', jsonb_strip_nulls((progress->'approve') || $3::jsonb))
                || jsonb_build_object('text', coalesce(progress->>'text', '') || $4::text)
                || case when $5::jsonb is null then '{}'::jsonb else jsonb_build_object('pending', $5::jsonb) end
          where company_id = $1::uuid and id::text = $2 and kind = 'chief.ask' and progress->'approve'->>'state' = 'expired'",
    )
    .bind(co)
    .bind(ask)
    .bind(gtm_areas::wh::store::stringify(&a))
    .bind("\n\nPrepared again: it waits for your yes.")
    .bind(card.map(|c| gtm_areas::wh::store::stringify(&c.action)))
    .execute(&mut *tx)
    .await?;
    Ok(r.rows_affected() == 1)
}

/// The same for an added tool's card (in an agent's chat or a team chat): the tool must still be there and on.
async fn tool_again(cx: &Cx<'_>, id: &str) -> AR {
    let (db, co) = (cx.db(), cx.co());
    let gone = || bad(cx.tr("Nothing to prepare again there", &[]));
    let r: Option<(Option<String>, Option<String>)> = sqlx::query_as(
        "select ask_id, chat_id from added_tool_calls where company_id = $1::uuid and id::text = $2 and state = 'expired'",
    )
    .bind(co)
    .bind(id)
    .fetch_optional(db)
    .await?;
    let (Some(ask), chat) = r.ok_or_else(gone)? else {
        return Err(gone());
    };
    if let Some(m) = tool_off(cx, id).await? {
        return Err(bad(m));
    }
    let mut tx = db.begin().await?;
    if chat.is_none() {
        may_again(cx, &mut tx, &ask, 0.0).await?;
    }
    let back = sqlx::query(
        "update added_tool_calls set state = 'asked', error = null, done_at = null, expires_at = now() + $3 * interval '1 second'
          where company_id = $1::uuid and id::text = $2 and state = 'expired'",
    )
    .bind(co)
    .bind(id)
    .bind(super::runs::APPROVAL_WAIT.as_secs_f64())
    .execute(&mut *tx)
    .await?;
    let shown = if let Some(chat) = &chat {
        sqlx::query("update chat_messages set event = event - 'done' - 'claimed' where company_id = $1::uuid and chat_id = $2 and id = $3 and event->>'done' = 'expired'")
            .bind(co)
            .bind(chat)
            .bind(&ask)
            .execute(&mut *tx)
            .await?
            .rows_affected()
            == 1
    } else {
        asked_again(&mut tx, co, &ask, None, None, 0).await?
    };
    if back.rows_affected() == 0 || !shown {
        return Err(bad(cx.tr("Already decided", &[])));
    }
    tx.commit().await?;
    Ok(json!({ "ok": true }))
}

/// Why an added tool's call can't run now (the tool removed, switched off for the agent, or without that action).
pub(crate) async fn tool_off(cx: &Cx<'_>, call: &str) -> Result<Option<String>, AErr> {
    let r: Option<(Option<String>, String, String, String)> = sqlx::query_as(
        "select tool_id::text, server_name, tool, agent from added_tool_calls where company_id = $1::uuid and id::text = $2",
    )
    .bind(cx.co())
    .bind(call)
    .fetch_optional(cx.db())
    .await?;
    let Some((tool_id, server, tool, agent)) = r else {
        return Ok(None);
    };
    let added = match tool_id {
        Some(t) => gtm_connections::mcp_store::get(cx.db(), cx.co(), &t).await?,
        None => None,
    };
    let args = [("server", server.as_str()), ("tool", tool.as_str())];
    Ok(match added {
        None => Some(cx.tr("{server} was removed from your tools", &args)),
        Some(a) if !a.agents.contains(&agent) => {
            Some(cx.tr("{server} is switched off for this agent", &args))
        }
        // A signed-in tool's actions are looked up as they run.
        Some(a)
            if a.transport != "app"
                && !a.tools.is_empty()
                && !a.tools.iter().any(|t| t["name"] == json!(tool)) =>
        {
            Some(cx.tr("{server} no longer has “{tool}”", &args))
        }
        Some(_) => None,
    })
}

/// A late yes to an added tool's call: Some(why) when it can't run now; the card says so and keeps waiting.
pub(crate) async fn tool_before_yes(cx: &Cx<'_>, call: &str) -> Result<Option<String>, AErr> {
    let ask: Option<(Option<String>, Option<String>)> = sqlx::query_as(&format!(
        "select ask_id, chat_id from added_tool_calls where company_id = $1::uuid and id::text = $2 and state = 'asked'
            and expires_at > now() and created_at < now() - {LATE}"
    ))
    .bind(cx.co())
    .bind(call)
    .fetch_optional(cx.db())
    .await?;
    let Some((ask, chat)) = ask else {
        return Ok(None);
    };
    let own = ask.filter(|_| chat.is_none());
    let mut why = tool_off(cx, call).await?;
    if why.is_none()
        && let Some(id) = &own
    {
        why = plan_says(cx, id, 0.0).await?.map(|(m, _)| m);
    }
    if let (Some(w), Some(id)) = (&why, &own) {
        sqlx::query(
            "update jobs set progress = jsonb_set(progress, '{approve,changed}', to_jsonb($3::text))
              where company_id = $1::uuid and id::text = $2 and kind = 'chief.ask' and progress->'approve'->>'state' = 'asked'",
        )
        .bind(cx.co())
        .bind(id)
        .bind(w)
        .execute(cx.db())
        .await?;
    }
    Ok(why)
}

/// A late yes on a team chat's card (`chat.rs` approve_in_chat): Some(why) when it isn't what it said any more; its
/// card is updated in place and waits for a new yes.
pub(crate) async fn team_before_yes(
    cx: &Cx<'_>,
    chat: &str,
    msg: &str,
    ev: &Value,
) -> Result<Option<String>, AErr> {
    let late: Option<bool> = sqlx::query_scalar(&format!(
        "select coalesce((event->>'checkedAt')::timestamptz, created_at) < now() - {LATE} from chat_messages where company_id = $1::uuid and chat_id = $2 and id = $3"
    ))
    .bind(cx.co())
    .bind(chat)
    .bind(msg)
    .fetch_optional(cx.db())
    .await?;
    if late != Some(true) || !ev["action"].is_object() {
        return Ok(None);
    }
    if ev["action"]["name"] == "tools.runCall" {
        return tool_before_yes(cx, &sv(&ev["action"]["body"]["callId"])).await;
    }
    let was = Card {
        title: sv(&ev["title"]),
        line: sv(&ev["line"]),
        action: ev["action"].clone(),
    };
    let (patch, why) = match now(cx, &was).await.map_err(bad)? {
        Now::Same => return Ok(None),
        Now::Changed { card, why } => (
            json!({ "title": card.title, "line": format!("{} · {why}", card.line), "action": card.action,
                    "checkedAt": chrono::Utc::now().to_rfc3339() }),
            why,
        ),
        Now::Not { why, gone: true } => (json!({ "done": format!("Not run: {why}") }), why),
        Now::Not { why, .. } => return Ok(Some(why)),
    };
    sqlx::query(
        "update chat_messages set event = event || $4::jsonb where company_id = $1::uuid and chat_id = $2 and id = $3
            and coalesce(event->>'done', '') = '' and coalesce(event->>'claimed', '') = ''",
    )
    .bind(cx.co())
    .bind(chat)
    .bind(msg)
    .bind(gtm_areas::wh::store::stringify(&patch))
    .execute(cx.db())
    .await?;
    Ok(Some(why))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_send_card_says_which_emails_changed() {
        let m = |v: Value| v.as_object().cloned().unwrap_or_default();
        let was = m(json!({ "a": "1", "b": "1", "c": "1" }));
        assert_eq!(emails_diff(&was, &was), None);
        assert_eq!(
            emails_diff(&was, &m(json!({ "b": "2", "c": "1", "d": "1" }))).as_deref(),
            Some("1 email was taken out, 1 email was changed, 1 email was added since this card")
        );
    }
}
