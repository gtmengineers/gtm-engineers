//! Work's buttons (the app's `pipeline/actions/work.ts`): a card's primary or secondary button runs what the card was
//! made with (needs_attention.action / alt_action) as the person who clicked, then the card moves to Done with what
//! happened. Cards made before this (no action) just move to Done.
use super::{AR, Cx, bad, g, sv};
use gtm_areas::b::jobs::{Opts, enqueue_in};
use gtm_areas::b::records;
use gtm_areas::toolkit::js;
use serde_json::{Map, Value, json};
use sqlx::Row;

/// Put a needs-attention card (the app's putNeed): a new one that needs a person goes to Slack too.
pub async fn put_need(cx: &Cx<'_>, n: &Value) -> Result<(), sqlx::Error> {
    put_need_db(cx.db(), cx.co(), n).await
}
/// `put_need` for work with no click behind it (a job).
pub async fn put_need_db(db: &gtm_db::PgPool, company: &str, n: &Value) -> Result<(), sqlx::Error> {
    let jtext = |k: &str| {
        let v = g(n, k);
        (!v.is_null()).then(|| gtm_areas::wh::store::stringify(v))
    };
    let stext = |k: &str| g(n, k).as_str().map(str::to_owned);
    // Fenced inside a chat tool call; nothing outside one.
    let mut tx = db.begin().await?;
    gtm_areas::b::runs::owned_in(&mut tx).await?;
    let fresh: bool = sqlx::query_scalar(
        "insert into needs_attention (company_id, id, agent, grp, urgent, title, sub, primary_action, secondary_action, who, source, done_at, action, alt_action)
           values ($1::uuid, $2, $3, $4, $5, $6, $7, $8::jsonb, $9::jsonb, $10, $11, case when $4 = 'done' then now() end, $12::jsonb, $13::jsonb)
           on conflict (company_id, id) do update set agent = excluded.agent, grp = excluded.grp, urgent = excluded.urgent, title = excluded.title, sub = excluded.sub,
             primary_action = excluded.primary_action, secondary_action = excluded.secondary_action, who = excluded.who, source = excluded.source, done_at = excluded.done_at,
             action = coalesce(excluded.action, needs_attention.action), alt_action = coalesce(excluded.alt_action, needs_attention.alt_action)
           returning (xmax = 0 or needs_attention.grp = 'done') as fresh",
    )
    .bind(company)
    .bind(stext("id"))
    .bind(stext("agent"))
    .bind(stext("grp"))
    .bind(stext("urgent"))
    .bind(stext("title"))
    .bind(stext("sub"))
    .bind(jtext("primary"))
    .bind(jtext("secondary"))
    .bind(stext("who"))
    .bind(stext("source"))
    .bind(jtext("action"))
    .bind(jtext("alt"))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    // A new item that needs a person: to Slack too (their DM, else the post channel), when Slack is connected.
    if fresh && stext("grp").as_deref() == Some("needs") {
        crate::slack::to_slack(db, company, "slack.need", &stext("id").unwrap_or_default()).await;
    }
    Ok(())
}

/// It's handled: it moves to Done (kept a week), with what happened.
pub async fn resolve_need(
    db: &gtm_db::PgPool,
    company: &str,
    id: &str,
    sub: &str,
) -> Result<(), sqlx::Error> {
    let mut c = db.acquire().await?;
    let closed = resolve_in(&mut c, company, id, sub).await?;
    drop(c);
    if closed {
        crate::slack::to_slack(db, company, "slack.needDone", id).await;
    }
    Ok(())
}
/// A LinkedIn plan that stopped, then worked when asked for again: its "stopped" card is done too. Only the same ask
/// (what about, which days), and never a goal plan's step, whose own card runs that step again.
pub async fn planned_since(
    db: &gtm_db::PgPool,
    co: &str,
    kind: &str,
    input: &Value,
) -> Result<(), sqlx::Error> {
    if kind != "linkedin.planWeek" {
        return Ok(());
    }
    let id = format!("failed:{kind}");
    let mut c = db.acquire().await?;
    let action: Option<Value> = sqlx::query_scalar(
        "select action from needs_attention where company_id = $1::uuid and id = $2 and grp <> 'done'",
    )
    .bind(co)
    .bind(&id)
    .fetch_optional(&mut *c)
    .await?
    .flatten();
    let Some(a) = action else { return Ok(()) };
    let ask = |v: &Value| ["about", "from", "to"].map(|k| sv(&v[k]).trim().to_lowercase());
    if ask(&a["input"]) != ask(input) {
        return Ok(());
    }
    let owned = gtm_engine::work_graph::owners_in(&mut c, &sv(&a["failedJob"])).await;
    if !owned.is_ok_and(|o| o.is_empty()) {
        return Ok(());
    }
    let closed = resolve_in(&mut c, co, &id, "Planned since").await?;
    drop(c);
    if closed {
        crate::slack::to_slack(db, co, "slack.needDone", &id).await;
    }
    Ok(())
}

/// The card moved to Done in the caller's transaction. True: it was open (Slack strikes its message through after the
/// commit).
async fn resolve_in(
    c: &mut sqlx::PgConnection,
    co: &str,
    id: &str,
    sub: &str,
) -> Result<bool, sqlx::Error> {
    let r = sqlx::query("update needs_attention set grp = 'done', done_at = now(), urgent = null, primary_action = null, secondary_action = null, sub = coalesce($3, sub) where company_id = $1::uuid and id = $2 and grp <> 'done'")
        .bind(co)
        .bind(id)
        .bind(sub)
        .execute(&mut *c)
        .await?;
    Ok(r.rows_affected() > 0)
}

pub async fn decide_work(cx: &Cx<'_>, b: &Value) -> AR {
    let id = sv(g(b, "id"));
    let primary = g(b, "choice").as_str() != Some("secondary");
    // One decision at a time: two windows, or Work and Slack, can't both run a card's action.
    // Held on a connection of its own, never one of the shared pool's: what the card runs asks that pool for more.
    let own = gtm_db::beside(cx.db(), 1);
    let mut one = own.begin().await?;
    let mine: bool =
        sqlx::query_scalar("select pg_try_advisory_xact_lock(hashtextextended($1, 67))")
            .bind(format!("work:{}:{id}", cx.co()))
            .fetch_one(&mut *one)
            .await?;
    if !mine {
        return Ok(json!({ "ok": true, "said": "Already done" }));
    }
    let row = sqlx::query("select title, grp, action, alt_action, source, primary_action, secondary_action from needs_attention where company_id = $1::uuid and id = $2")
        .bind(cx.co())
        .bind(&id)
        .fetch_optional(&mut *one)
        .await?
        .ok_or_else(|| bad("That card is gone"))?;
    if row.get::<String, _>("grp") == "done" {
        return Ok(json!({ "ok": true, "said": "Already done" }));
    }
    let a: Option<Value> = row.get(if primary { "action" } else { "alt_action" });
    let mut a = a.unwrap_or(Value::Null);
    // An article's card made before its buttons did anything: they do now.
    let page = id.strip_prefix("review:").filter(|_| a.is_null());
    if let Some(p) = page.filter(|_| primary) {
        a = super::articles::approve_action(p);
    }
    // Open opens the page: the card stays until the article is decided.
    let shown: Option<Value> = row.get(if primary {
        "primary_action"
    } else {
        "secondary_action"
    });
    let article = !primary || id.starts_with("review:") || id.starts_with("publish:");
    let opens = shown
        .and_then(|x| x["open"].as_str().map(str::to_owned))
        .filter(|_| article)
        .or_else(|| page.filter(|_| !primary).map(|p| format!("page:{p}")));
    if let Some(open) = opens {
        return Ok(json!({ "ok": true, "said": "Opened", "open": open }));
    }
    let who = cx.who();
    // `said` can be missing (a card whose action has no words): the answer leaves it out, the card says "undefined".
    let mut said: Option<String> = Some(if primary { "Done" } else { "Not now" }.into());
    let mut job_id: Option<String> = None;
    let say = |v: &Value| {
        v.as_str()
            .map(str::to_owned)
            .or_else(|| (!v.is_null()).then(|| js::string(v)))
    };
    match g(&a, "kind").as_str() {
        Some("job") => {
            // The run that failed: its card names it (`failedJob`; older cards only by
            // their source, `job:<id>`). A plan's work is run again AS that plan's work: the steps that own it in the
            // work graph are claimed under their plans' locks (a failed step opens again), and the new run replaces the
            // failed one in the graph, so it settles the step and the plan moves on. Anything else just runs again.
            // An older card's source counts only when that job failed and is the one the button runs: a card made BY a
            // job that finished (its next move) also names it, and isn't a retry of it.
            let named = g(&a, "failedJob").as_str().map(str::to_owned);
            let source = row
                .get::<Option<String>, _>("source")
                .and_then(|s| s.strip_prefix("job:").map(str::to_owned));
            let failed: Option<String> = sqlx::query_scalar(
                "select id::text from jobs where company_id = $1::uuid
                    and (id::text = $2 or $2 is null and id::text = $3 and state = 'failed' and kind = $4)",
            )
            .bind(cx.co())
            .bind(&named)
            .bind(&source)
            .bind(sv(g(&a, "job")))
            .fetch_optional(&mut *one)
            .await?;
            // In the decision's own transaction: the job is queued and the card is Done in one commit.
            let tx = &mut *one;
            // Run again already (a second click, a second window): that run, not another. The lock makes the second
            // click wait for the first.
            let again: Option<String> = match &failed {
                Some(f) => {
                    sqlx::query("select 1 from jobs where id = $1::uuid for no key update")
                        .bind(f)
                        .execute(&mut *tx)
                        .await?;
                    super::goal::replacements_in(&mut *tx, f)
                        .await?
                        .into_iter()
                        .find(|r| r.counts)
                        .map(|r| r.id)
                }
                None => None,
            };
            let j = match again {
                Some(j) => j,
                None => {
                    let steps = match &failed {
                        Some(f) => super::goal::claim_replacement_in(
                            &mut *tx,
                            cx.co(),
                            f,
                            super::goal::Replace::TryAgain,
                        )
                        .await
                        .map_err(bad)?,
                        None => vec![],
                    };
                    // The person's own yes, in the failed run's plan: its step and limit, never the switch's.
                    let mut input = g(&a, "input").clone();
                    if let Some(f) = &failed {
                        if !input.is_object() {
                            input = json!({});
                        }
                        input["retryOf"] = json!(f);
                    }
                    let (j, _) = enqueue_in(
                        &mut *tx,
                        cx.co(),
                        &sv(g(&a, "job")),
                        &input,
                        Opts {
                            why: Some("asked"),
                            user_id: Some(&cx.s.user.id),
                            many: true,
                            ..Default::default()
                        },
                    )
                    .await?;
                    if let Some(f) = &failed {
                        super::goal::replaced_in(&mut *tx, &steps, f, &j).await?;
                    }
                    j
                }
            };
            job_id = Some(j);
            said = Some(say(g(&a, "say")).unwrap_or_else(|| "Started".into()));
        }
        Some("done") => said = say(g(&a, "say")),
        // Each thing on it has its own answer: closing the card would leave them all held.
        Some(gtm_areas::restored::CARD) => {
            return Err(bad(
                "Open Work and say for each one whether it went out or to send it now",
            ));
        }
        Some("action") => {
            let name = sv(g(&a, "name"));
            let out = super::run_as_click(cx, &name, g(&a, "body"), "work").await?;
            job_id = g(&out, "jobId").as_str().map(str::to_owned);
            said = say(g(&a, "say"));
        }
        Some("approveDraft") => {
            let did = sv(g(&a, "id"));
            let cur = records::get(cx.db(), cx.co(), "outbound.DRAFTS", &did).await?;
            let mut m = Map::new();
            super::spread(&mut m, cur.as_ref().map_or(&Value::Null, |c| g(c, "value")));
            m.insert("state".into(), json!("approved"));
            records::patch(
                cx.db(),
                cx.co(),
                "outbound.DRAFTS",
                &did,
                &json!({ "value": m }),
            )
            .await?;
            said = Some("Approved: it goes out with the next send".into());
        }
        Some("notNow") => {
            // The rep said not now: the marketer decides keep or pause.
            let account = js::tpl(g(&a, "account"));
            let acct = records::get(cx.db(), cx.co(), "abm.ACCOUNTS", &account)
                .await?
                .and_then(|d| d.get("value").and_then(|v| v.get("name")).cloned())
                .map_or_else(|| account.clone(), |v| js::tpl(&v));
            let rep = js::tpl(g(&a, "rep"));
            put_need(cx, &json!({
                "id": format!("notnow:{account}"), "agent": "abm", "grp": "needs", "title": format!("{rep} said not now on {acct}"),
                "sub": format!("About: {} · keep working the account or pause it?", js::tpl(g(&a, "what"))),
                "primary": { "label": "Keep" }, "secondary": { "label": "Pause the account" },
                "source": format!("card:{id}"), "action": { "kind": "done", "say": "Kept" }, "alt": { "kind": "pause", "account": g(&a, "account") }
            })).await?;
            said = Some(format!("Not now · {rep}'s call went to marketing"));
        }
        Some("pause") => {
            let account = js::tpl(g(&a, "account"));
            if let Some(v) = records::get(cx.db(), cx.co(), "abm.ACCOUNTS", &account)
                .await?
                .and_then(|d| d.get("value").cloned())
                && js::truthy(&v)
            {
                let mut m = Map::new();
                super::spread(&mut m, &v);
                m.insert("flag".into(), json!("Paused"));
                records::patch(
                    cx.db(),
                    cx.co(),
                    "abm.ACCOUNTS",
                    &account,
                    &json!({ "value": m }),
                )
                .await?;
            }
            // A company's own ABM runs from its flow document: pause it there, so its plays really stop.
            let at = gtm_areas::b::now_iso();
            let _ = gtm_areas::abm_flow::store::mutate(cx.db(), cx.co(), |d| {
                if let Some(acc) = d.get_mut("accounts").and_then(Value::as_array_mut)
                    && let Some(x) = acc
                        .iter_mut()
                        .find(|x| g(x, "id").as_str() == Some(account.as_str()))
                    && let Some(m) = x.as_object_mut()
                {
                    m.insert(
                        "paused".into(),
                        json!({ "at": at, "by": who, "why": "Rep said not now" }),
                    );
                }
            })
            .await;
            said = Some("Account paused".into());
        }
        _ => {}
    }
    let text = said.clone().unwrap_or_else(|| "undefined".into());
    let closed = resolve_in(&mut one, cx.co(), &id, &format!("{text} · {who}")).await?;
    one.commit().await?;
    // Posted to Slack: the message there is struck through too.
    if closed {
        crate::slack::to_slack(cx.db(), cx.co(), "slack.needDone", &id).await;
    }
    let mut out = Map::new();
    out.insert("ok".into(), json!(true));
    if let Some(s) = said {
        out.insert("said".into(), json!(s));
    }
    if let Some(j) = job_id.filter(|j| !j.is_empty()) {
        out.insert("jobId".into(), json!(j));
    }
    Ok(Value::Object(out))
}
