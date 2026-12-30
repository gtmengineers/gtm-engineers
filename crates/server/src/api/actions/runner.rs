//! The worker's `b_run` (the app's `pipeline/b/jobs.ts` runJob/runRow) and the jobs ported so far (the app's
//! `pipeline/b/chief-jobs.ts`, `pipeline/b/team-review.ts`). A job is claimed once, run as the person it is for (their
//! AI key, else a teammate's), paid from its schedule's or trigger's budget, and its result kept on the row. A failure
//! goes on Work with Try again. A kind whose runner isn't in Rust yet stays queued until it is (`requeue_waiting`).
use super::runs;
use super::{Cx, g, sv};
use crate::api::Api;
use gtm_areas::b::ai::{self, Ask};
use gtm_areas::b::jobs::paying_from;
use gtm_areas::b::records::{self, Rec};
use gtm_areas::b::{CompanySession, Role};
use gtm_areas::toolkit::js;
use gtm_auth::own::SessionUser;
use regex::RegexBuilder;
use serde_json::{Value, json};
use sqlx::Row;
use std::collections::{HashMap, HashSet};

/// The kinds Rust runs today.
pub const RUST_KINDS: &[&str] = &[
    "plan.advance",
    "plan.round",
    "plan.task",
    "chief.brief",
    "chief.weekly",
    "chief.ask",
    "chief.chatAnswer",
    "chief.teamReview",
    "slack.reply",
    "slack.decide",
    "slack.need",
    "slack.needDone",
    "slack.workDecide",
    "playbook.test",
    "playbook.run",
    "goal.plan",
    "goal.approvePlan",
    "goal.review",
    "goal.moveBudget",
    "goal.boost",
    "goal.addDrafts",
    "goal.findLaunches",
    "goal.readBoosters",
    "goal.rateBatch",
    "goal.sendEmails",
    "goal.pick",
    "abm.airCover",
    "abm.launchAirCover",
    "abm.draftRepEmail",
    "abm.findBuyingGroup",
    "ads.brandCheck",
    "creatives.make",
    // Outbound, LinkedIn, Newsletter and PR (outbound_jobs.rs)
    "outbound.enrich",
    "outbound.send",
    "outbound.pollReplies",
    "outbound.find",
    "linkedin.planWeek",
    "linkedin.writePost",
    "linkedin.publishDue",
    "newsletter.plan",
    "newsletter.send",
    "pr.findIdeas",
    "pr.findJournalists",
    "pr.findPodcasts",
    "pr.checkCoverage",
    "search.rankCheck",
    "search.aiAnswers",
    "search.keywordResearch",
    "search.gscSync",
    "search.brief",
    "search.draft",
    "search.publish",
    "search.readCompetitors",
    "triggers.match",
    "trigger.ask",
    "pages.check",
    "site.readRest",
];

/// Jobs that bring in data the suggestion watchers read.
const DATA_KINDS: &[&str] = &[
    "search.rankCheck",
    "search.gscSync",
    "outbound.pollReplies",
    "outbound.send",
    "outbound.enrich",
    "abm.findBuyingGroup",
    "linkedin.publishDue",
];

const NAMES: &[(&str, &str)] = &[
    ("chief", "Chief"),
    ("search", "Search"),
    ("abm", "ABM"),
    ("outbound", "Outbound"),
    ("linkedin", "LinkedIn"),
    ("newsletter", "Newsletter"),
    ("creatives", "Creatives"),
    ("pr", "PR"),
    ("ads", "Ads"),
];
fn name_of(agent: &str) -> String {
    NAMES
        .iter()
        .find(|(k, _)| *k == agent)
        .map_or_else(|| agent.to_owned(), |(_, v)| (*v).to_owned())
}

type E = String;
/// A failure in the app's words: a database error is its own message (as node-postgres gives it).
fn e<T: std::fmt::Display>(x: T) -> E {
    let m = x.to_string();
    m.strip_prefix("error returned from database: ")
        .map_or(m.clone(), str::to_owned)
}

/// What a runner sees.
pub struct JobCtx<'a> {
    pub api: &'a Api,
    pub id: String,
    pub company: String,
    pub input: Value,
    /// input.userId: whose AI the job's AI steps use.
    pub user: Option<String>,
}
impl JobCtx<'_> {
    fn db(&self) -> &gtm_db::PgPool {
        &self.api.db
    }
    /// Merge into the job's progress (`progress || $2`).
    pub async fn save(&self, p: &Value) -> Result<(), E> {
        // Only while this run still holds the job (a run that lost its lease writes nothing).
        let fence = gtm_areas::b::runs::current().and_then(|r| r.fence);
        sqlx::query("update jobs set progress = progress || $2::jsonb where id = $1::uuid and ($3::bigint is null or lease_fence = $3)")
            .bind(&self.id)
            .bind(gtm_areas::wh::store::stringify(p))
            .bind(fence)
            .execute(self.db())
            .await
            .map(|_| ())
            .map_err(e)
    }
    async fn ask(&self, o: Ask<'_>) -> Result<ai::Answer, E> {
        ai::ask(self.db(), &self.company, self.user.as_deref(), o)
            .await
            .map_err(|x| match x {
                gtm_areas::b::Error::Bad(m) | gtm_areas::b::Error::Other(m) => m,
                x => x.to_string(),
            })
    }
}

/// A finished run.
pub struct Done {
    pub note: String,
    pub cost_usd: f64,
    pub provider: Option<String>,
    pub progress: Value,
}
fn done(note: String, provider: &str) -> Done {
    Done {
        note,
        cost_usd: 0.0,
        provider: Some(provider.into()),
        progress: json!({}),
    }
}

/// b_run: claim the row (a lease for this launch), run its kind within its cap (an hour for a chat answer, 4 hours for
/// other work), and record the result, only while the lease is still this run's. Stop ends it at once (a chat answer
/// keeps what it had written). A failure is kept on the row in plain words; one that is worth another try (a network
/// drop, a crash) on work that is safe to repeat is queued again once, 30–60 s later.
pub async fn run_job(api: &Api, id: &str) -> Result<(), E> {
    let db = &api.db;
    let kind: Option<String> =
        sqlx::query_scalar("select kind from jobs where id::text = $1 and state = 'queued'")
            .bind(id)
            .fetch_optional(db)
            .await
            .map_err(e)?;
    let Some(kind) = kind else { return Ok(()) };
    if !RUST_KINDS.contains(&kind.as_str()) {
        // Not ported yet: it waits, queued, for the release that brings its runner.
        return Ok(());
    }
    let Some(claim) = runs::claim(db, id).await.map_err(e)? else {
        return Ok(());
    };
    let fence = claim.fence;
    let row = claim.row;
    let company: String = row.get("company_id");
    let input: Value = row.get("input");
    let attempts: i32 = row.get("attempts");
    let schedule: Option<String> = row.get("schedule_id");
    // A schedule that names its budget pays for this run from it; a run a trigger started pays from the trigger's.
    let sched = match &schedule {
        Some(s) => sqlx::query(
            "select budget_id, name from agent_schedules where company_id = $1::uuid and id = $2",
        )
        .bind(&company)
        .bind(s)
        .fetch_optional(db)
        .await
        .map_err(e)?,
        None => None,
    };
    let (budget, by) = match (&sched, &input["payFrom"]) {
        (None, p) if js::truthy(p) => (
            Some(js::string(p)),
            format!(
                "The trigger “{}”",
                js::string(&input["startedBy"])
                    .split(':')
                    .next()
                    .unwrap_or("")
            ),
        ),
        (s, _) => (
            s.as_ref()
                .and_then(|r| r.get::<Option<String>, _>("budget_id")),
            format!(
                "The schedule “{}”",
                s.as_ref()
                    .map(|r| r.get::<String, _>("name"))
                    .unwrap_or_default()
            ),
        ),
    };
    let user = match &input["userId"] {
        v if js::truthy(v) => Some(js::string(v)),
        _ => None,
    };
    let ctx = JobCtx {
        api,
        id: id.to_owned(),
        company: company.clone(),
        input,
        user,
    };
    // A send or a spend isn't cut in the middle by a quit.
    let _out = runs::SENDS.contains(&kind.as_str()).then(gtm_jobs::hold);
    let chat = kind == "chief.ask";
    let cap = if chat {
        gtm_areas::b::runs::CHAT_CAP
    } else {
        gtm_areas::b::runs::WORK_CAP
    };
    let events = gtm_areas::b::runs::Events::open(db, id).await;
    events.emit("status", json!({ "state": "started" }));
    let run = gtm_areas::b::runs::Run {
        id: id.to_owned(),
        started: std::time::Instant::now(),
        cap,
        chat,
        events: events.clone(),
        fence: Some(fence),
    };
    let (_reg, stop) = runs::register(id);
    // Boxed twice: the work is a large future (every job kind), kept off the stack (a Slack answer overflowed it).
    let work = Box::pin(gtm_areas::b::runs::within(
        run,
        tokio::time::timeout(
            cap,
            paying_from(budget.as_deref(), &by, Box::pin(run_kind(&ctx, &kind))),
        ),
    ));
    let out: Result<Done, E> = tokio::select! {
        r = work => match r {
            Ok(r) => r,
            Err(_) => Err(format!("Took longer than {}, so it was stopped", if chat { "an hour" } else { "4 hours" })),
        },
        w = runs::watch(db, id, fence, stop) => match w {
            runs::Watch::Lost => {
                // Another launch has it now (this one slept past its lease): nothing written from here.
                eprintln!("[runs] {kind} {id} lost its lease; its result was dropped");
                events.close().await;
                return Ok(());
            }
            runs::Watch::Stopped => Err(STOPPED.into()),
        },
    };
    // The end, fenced: only while this run still holds the job.
    let wrote;
    match out {
        Ok(mut d) => {
            // The answer came, but a budget stopped something it wanted to pay for: the chat offers the ways on.
            if chat
                && gtm_engine::budgets::stopped(id)
                && let Some(p) = d.progress.as_object_mut()
            {
                p.insert("budgetStop".into(), json!(true));
            }
            // Something was forgotten while this answer was being written: it finishes, and is kept without it (note
            // 069). One commit with the answer, under the lock every forget takes.
            let mut end = db.begin().await.map_err(e)?;
            if chat && let Some(t) = d.progress["text"].as_str() {
                if let Some(kept) = left_out(&mut end, &company, id, t).await? {
                    d.progress["text"] = json!(kept);
                }
            } else if kind == "chief.chatAnswer" {
                left_out_of_team_chat(&mut end, &ctx).await?;
            }
            let r = sqlx::query("update jobs set state = 'done', done_at = now(), note = $2, cost_usd = $3, provider = $4, progress = progress || $5::jsonb, lease_expires_at = null where id::text = $1 and lease_owner = $6 and lease_fence = $7 and state = 'running'")
                .bind(id)
                .bind(&d.note)
                .bind(d.cost_usd)
                .bind(&d.provider)
                .bind(gtm_areas::wh::store::stringify(&d.progress))
                .bind(runs::owner())
                .bind(fence)
                .execute(&mut *end)
                .await
                .map_err(e)?;
            end.commit().await.map_err(e)?;
            wrote = r.rows_affected() > 0;
            events.emit("done", json!({}));
            if wrote
                && let Err(x) = super::work::planned_since(db, &company, &kind, &ctx.input).await
            {
                eprintln!("[work] stopped card {company}: {x}");
            }
            // A job that brought in new data: the agents look at it soon (proactive suggestions, free).
            if wrote
                && DATA_KINDS.contains(&kind.as_str())
                && let Err(x) = gtm_areas::b::suggest::queue_pass(db, &company).await
            {
                eprintln!("[suggest] queue {company}: {x}");
            }
        }
        Err(m) if m == STOPPED => {
            // Stopped: a chat answer keeps what it had written and its session (Continue); other work just stops.
            let partial = gtm_areas::b::runs::text_so_far(db, id).await;
            let session = gtm_areas::b::runs::session_of(db, id).await;
            let mut end = db.begin().await.map_err(e)?;
            let partial = match left_out(&mut end, &company, id, &partial).await? {
                Some(kept) => kept,
                None => partial,
            };
            let (state, text) = if chat {
                (
                    "done",
                    if partial.trim().is_empty() {
                        "Stopped.".to_owned()
                    } else {
                        format!("{}\n\n(Stopped)", partial.trim_end())
                    },
                )
            } else {
                ("failed", "Stopped by you.".to_owned())
            };
            let mut p = json!({ "stopped": true, "text": text });
            if let Some(s) = session {
                p["session"] = s;
            }
            let r = sqlx::query("update jobs set state = $2, done_at = now(), note = 'Stopped', error = case when $2 = 'failed' then $3 end, progress = progress || $4::jsonb, lease_expires_at = null where id::text = $1 and lease_owner = $5 and lease_fence = $6 and state = 'running'")
                .bind(id)
                .bind(state)
                .bind(&text)
                .bind(gtm_areas::wh::store::stringify(&p))
                .bind(runs::owner())
                .bind(fence)
                .execute(&mut *end)
                .await
                .map_err(e)?;
            end.commit().await.map_err(e)?;
            wrote = r.rows_affected() > 0;
            events.emit("stopped", json!({}));
        }
        Err(m) => {
            let msg = js::slice(&m, 300);
            let fail = runs::kind_of(&msg);
            events.emit("failed", json!({ "message": msg, "kind": fail.name() }));
            // Worth one more try, and safe to repeat: queued again in 30–60 s (a chat answer retries inside its run).
            let again = fail == gtm_areas::b::runs::Failure::Transient
                && !chat
                && !runs::SENDS.contains(&kind.as_str())
                && attempts < runs::MAX_TRIES;
            if again {
                let wait = runs::jitter();
                events.emit("retry", json!({ "in_s": wait.as_secs(), "why": msg }));
                events.close().await;
                runs::requeue(db, id, Some(fence), wait, &msg)
                    .await
                    .map_err(e)?;
                return Ok(());
            }
            let r = sqlx::query(
                "update jobs set state = 'failed', done_at = now(), error = $2, lease_expires_at = null,
                        progress = progress || jsonb_build_object('failKind', $5::text)
                  where id::text = $1 and lease_owner = $3 and lease_fence = $4 and state = 'running'",
            )
            .bind(id)
            .bind(&msg)
            .bind(runs::owner())
            .bind(fence)
            .bind(fail.name())
            .execute(db)
            .await
            .map_err(e)?;
            wrote = r.rows_affected() > 0;
            // A failed run needs a person: on Work with Try again (one item per kind, replaced by the next failure).
            if wrote && !chat {
                let card = runs::failed_card(
                    id,
                    &kind,
                    &ctx.input,
                    &msg,
                    fail == gtm_areas::b::runs::Failure::Account,
                );
                super::work::put_need_db(db, &company, &card)
                    .await
                    .map_err(e)?;
            }
        }
    }
    events.close().await;
    if !wrote {
        eprintln!("[runs] {kind} {id} lost its lease before its end was written; dropped");
        return Ok(());
    }
    // Started from a chat: the result goes back into that chat.
    super::chat_tools::post_back(db, id).await;
    // An answer that ended with a paid card inside a plan whose "spend without asking" switch is on: approved now if it
    // fits (a card kept while the answer ran was already tried when it was proposed).
    if chat {
        super::auto_spend::try_card(api, &company, id).await;
        // Its approved work ended while the answer was still being written, whose text went over the result: said again.
        let worked: Option<String> = sqlx::query_scalar(
            "select progress->'approve'->>'jobId' from jobs where id::text = $1",
        )
        .bind(id)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()
        .flatten();
        if let Some(j) = worked {
            super::chat_tools::post_back(db, &j).await;
        }
    }
    // A plan's step (or work it started) finished: the plan hears it and its next step is queued.
    super::goal::finished(db, id).await;
    sqlx::query("update agent_schedules set last_status = j.state, last_at = coalesce(j.done_at, now()) from jobs j where j.id::text = $1 and agent_schedules.last_job = j.id")
        .bind(id)
        .execute(db)
        .await
        .map_err(e)?;
    if schedule.is_some() {
        runs::after_schedule_run(db, id).await;
    }
    Ok(())
}

/// `memory::left_out_in` for a job's end.
async fn left_out(
    c: &mut sqlx::PgConnection,
    co: &str,
    id: &str,
    text: &str,
) -> Result<Option<String>, E> {
    gtm_areas::b::memory::left_out_in(c, co, id, text)
        .await
        .map_err(|x| x.to_string())
}

/// The same for a team chat's answer, already in its chat.
async fn left_out_of_team_chat(c: &mut sqlx::PgConnection, ctx: &JobCtx<'_>) -> Result<(), E> {
    let (chat, msg) = (sv(g(&ctx.input, "chatId")), sv(g(&ctx.input, "msgId")));
    let text: Option<String> = sqlx::query_scalar::<_, Option<String>>(
        "select text from chat_messages where company_id = $1::uuid and chat_id = $2 and id = $3",
    )
    .bind(&ctx.company)
    .bind(&chat)
    .bind(&msg)
    .fetch_optional(&mut *c)
    .await
    .map_err(e)?
    .flatten();
    if let Some(kept) = left_out(c, &ctx.company, &ctx.id, &text.unwrap_or_default()).await? {
        sqlx::query("update chat_messages set text = $4 where company_id = $1::uuid and chat_id = $2 and id = $3")
            .bind(&ctx.company)
            .bind(&chat)
            .bind(&msg)
            .bind(&kept)
            .execute(&mut *c)
            .await
            .map_err(e)?;
    }
    Ok(())
}

/// The marker a Stop ends a run with.
const STOPPED: &str = "\u{1}stopped";

async fn run_kind(ctx: &JobCtx<'_>, kind: &str) -> Result<Done, E> {
    // Paid work a plan's yes started: its price checked against the plan's limit once more as it starts, so a limit lowered or used up since the yes, or a plan paused or cancelled, stops it before it spends.
    super::goal::limit_at_run(ctx.db(), &ctx.id).await?;
    // Started by the plan's "spend without asking" switch: still on, and still within its amount.
    super::auto_spend::at_run(ctx.db(), &ctx.id).await?;
    match kind {
        "chief.brief" => brief(ctx).await,
        "chief.weekly" => weekly(ctx).await,
        "chief.ask" => Box::pin(ask(ctx)).await,
        "chief.chatAnswer" => chat_answer(ctx).await,
        "chief.teamReview" => team_review_job(ctx).await,
        k if super::goal::KINDS.contains(&k) => super::goal::run_job(ctx, k).await,
        "triggers.match" => super::triggers::match_job(ctx).await,
        "trigger.ask" => super::triggers::ask_job(ctx).await,
        "pages.check" => super::triggers::pages_job(ctx).await,
        "site.readRest" => {
            let fetch = gtm_areas::b::site_first::live_fetch();
            gtm_areas::b::site_rest::run(ctx.db(), &ctx.company, &fetch)
                .await
                .map(|note| done(note, "site"))
                .map_err(|x| x.to_string())
        }
        "playbook.test" => super::playbook_jobs::playbook_test(ctx).await,
        "playbook.run" => super::playbook_jobs::playbook_run(ctx).await,
        "goal.plan" => super::playbook_jobs::goal_plan(ctx).await,
        "goal.approvePlan" => super::playbook_jobs::goal_approve_plan(ctx).await,
        "goal.review" => super::playbook_jobs::goal_review(ctx).await,
        "goal.moveBudget" => super::playbook_jobs::goal_move_budget(ctx).await,
        "goal.boost" => super::playbook_jobs::goal_boost(ctx).await,
        "goal.addDrafts" => super::playbook_jobs::goal_add_drafts(ctx).await,
        "goal.findLaunches" => super::playbook_jobs::goal_find_launches(ctx).await,
        "goal.readBoosters" => super::playbook_jobs::goal_read_boosters(ctx).await,
        "goal.rateBatch" => super::playbook_jobs::goal_rate_batch(ctx).await,
        "goal.sendEmails" => super::playbook_jobs::goal_send_emails(ctx).await,
        "goal.pick" => super::playbook_jobs::goal_pick(ctx).await,
        "creatives.make" => super::creatives_make::make_job(ctx).await,
        k if k.starts_with("search.") => super::search_jobs::run(ctx, k).await,
        k if super::slack_jobs::runs(k) => Box::pin(super::slack_jobs::run(ctx, k)).await,
        k if super::outbound_jobs::runs(k) => super::outbound_jobs::run(ctx, k).await,
        _ => match super::abm_jobs::run(ctx, kind).await {
            Some(r) => r,
            None => Err(format!("No job called {kind}")),
        },
    }
}

/// Today in New York: (YYYY-MM-DD, "Dec 21").
fn ny_today() -> (String, String) {
    let (y, m, d, _) =
        gtm_areas::b::schedules::local("America/New_York", chrono::Utc::now().timestamp_millis());
    (
        format!("{y}-{:02}-{d:02}", m + 1),
        format!("{} {d}", MONTHS[m as usize % 12]),
    )
}
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

// ---- chief.brief -------------------------------------------------------------------------------------------------

async fn brief(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = ctx.db();
    let (day, _) = ny_today();
    let needs = sqlx::query("select agent, title, urgent from needs_attention where company_id = $1::uuid and grp = 'needs' order by (urgent is null), created_at desc")
        .bind(&ctx.company)
        .fetch_all(db)
        .await
        .map_err(e)?;
    let ran = sqlx::query("select kind, note from jobs where company_id = $1::uuid and state = 'done' and done_at > now() - interval '24 hours' and note is not null order by done_at desc limit 5")
        .bind(&ctx.company)
        .fetch_all(db)
        .await
        .map_err(e)?;
    let quiet = needs.is_empty();
    let mut items: Vec<Value> = needs
        .iter()
        .take(5)
        .map(|n| json!({ "agent": n.get::<String, _>("agent"), "line": n.get::<String, _>("title"), "open": "work" }))
        .collect();
    items.extend(ran.iter().take(3).map(|r| {
        let k: String = r.get("kind");
        json!({ "agent": k.split('.').next().unwrap_or(""), "line": r.get::<String, _>("note") })
    }));
    let (text, source) = if quiet {
        let tail = if ran.is_empty() {
            String::new()
        } else {
            format!(
                " {} {} finished overnight.",
                ran.len(),
                if ran.len() == 1 { "run" } else { "runs" }
            )
        };
        (
            format!("Morning, {{first}}. Nothing needs you today.{tail}"),
            "template",
        )
    } else {
        let lines = needs
            .iter()
            .take(5)
            .map(|n| {
                format!(
                    "{}: {}",
                    name_of(&n.get::<String, _>("agent")),
                    n.get::<String, _>("title")
                )
            })
            .collect::<Vec<_>>()
            .join("; ");
        let notes = ran
            .iter()
            .map(|x| x.get::<String, _>("note"))
            .collect::<Vec<_>>()
            .join("; ");
        let prompt = format!(
            "Needs: {lines}\nFinished overnight: {}",
            if notes.is_empty() { "nothing" } else { &notes }
        );
        let r = ctx
            .ask(Ask {
                system: Some("You are a marketing team's chief of staff. Write a two-sentence morning briefing: what needs the reader first, then what moved. Plain words."),
                prompt: &prompt,
                effort: Some("medium"),
                max_tokens: Some(400),
                fixture: Some((
                    "brief_day",
                    vec![
                        ("n", needs.len().to_string()),
                        ("things", if needs.len() == 1 { "thing needs" } else { "things need" }.into()),
                        ("first_item", needs[0].get::<String, _>("title")),
                        ("ran", ran.len().to_string()),
                    ],
                )),
                ..Default::default()
            })
            .await?;
        (r.text, "ai")
    };
    sqlx::query(
        "insert into wh_mart.daily_brief (company_id, day, quiet, text, items, source) values ($1::uuid, $2::date, $3, $4, $5::jsonb, $6)
           on conflict (company_id, day) do update set quiet = excluded.quiet, text = excluded.text, items = excluded.items, source = excluded.source, created_at = now()",
    )
    .bind(&ctx.company)
    .bind(&day)
    .bind(quiet)
    .bind(&text)
    .bind(gtm_areas::wh::store::stringify(&Value::Array(items)))
    .bind(source)
    .execute(db)
    .await
    .map_err(e)?;
    // Slack: the company's post channel gets it, except on a quiet day.
    if !quiet {
        let _ = crate::slack::share(
            db,
            &ctx.company,
            &format!("brief:{day}"),
            "chief",
            &format!("*Morning brief*\n{text}"),
            None,
        )
        .await;
    }
    Ok(done(
        if quiet {
            "Briefing: a quiet day".into()
        } else {
            format!(
                "Briefing: {} {} you",
                needs.len(),
                if needs.len() == 1 {
                    "thing needs"
                } else {
                    "things need"
                }
            )
        },
        if source == "template" {
            "Template"
        } else {
            "Recorded answers"
        },
    ))
}

// ---- chief.chatAnswer ----------------------------------------------------------------------------------------------

pub(crate) async fn person(
    db: &gtm_db::PgPool,
    user: &Value,
    company: &str,
) -> Result<Option<(SessionUser, Role)>, E> {
    if user.is_null() {
        return Ok(None);
    }
    let u = sqlx::query("select id::text as id, email, name from users where id = $1::uuid")
        .bind(js::string(user))
        .fetch_optional(db)
        .await
        .map_err(e)?;
    let Some(u) = u else { return Ok(None) };
    let su = SessionUser {
        id: u.get("id"),
        email: u.get("email"),
        name: u.get::<Option<String>, _>("name").unwrap_or_default(),
    };
    let role = gtm_auth::own::role_on(db, &su.id, company)
        .await
        .map_err(e)?;
    Ok(role.map(|r| (su, r)))
}

/// What an answer knows, with the list of the company's tables.
async fn with_data(db: &gtm_db::PgPool, co: &str, background: String) -> String {
    let list = super::data_list::block(db, co).await;
    if list.is_empty() {
        background
    } else {
        format!("{background}\n\n{list}")
    }
}

async fn chat_answer(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = ctx.db();
    let i = &ctx.input;
    let (chat, msg, agent, ask) = (
        sv(g(i, "chatId")),
        sv(g(i, "msgId")),
        sv(g(i, "agent")),
        sv(g(i, "ask")),
    );
    let text = match person(db, g(i, "userId"), &ctx.company).await? {
        Some((su, role)) => {
            // Team chats too: the words go to the AI with this agent's tools (no word routing).
            match tool_turn(ctx, &agent, &ask, Some(&msg), Some(&chat)).await {
                // A tool the team added: a read answered, a change asks first.
                Some((super::added_tools::Turn::Answer(t), _)) => t,
                Some((
                    super::added_tools::Turn::Asked {
                        call_id,
                        title,
                        line,
                        text,
                    },
                    _,
                )) => {
                    let event = json!({
                        "k": "approve", "title": title, "line": line,
                        "open": format!("/agent/{}", if agent == "chief" { "" } else { &agent }),
                        "action": { "name": "tools.runCall", "body": { "callId": call_id } }, "need": "editor",
                    });
                    sqlx::query("update chat_messages set text = $4, event = $5::jsonb, thinking = false where company_id = $1::uuid and chat_id = $2 and id = $3")
                            .bind(&ctx.company)
                            .bind(&chat)
                            .bind(&msg)
                            .bind(&text)
                            .bind(gtm_areas::wh::store::stringify(&event))
                            .execute(db)
                            .await
                            .map_err(e)?;
                    return Ok(done(
                        format!("{} asked to use a tool in a chat", name_of(&agent)),
                        "Agent",
                    ));
                }
                None => {
                    // The agent's turn: it looks things up and starts work; anything that sends or spends gets
                    // an Approve card in the chat.
                    let user = sv(g(i, "userId"));
                    // A team chat's answer is read by the whole team: only what the whole team can see goes in (no
                    // personal notes, no recall or index of the asker's private chats).
                    let background = gtm_areas::b::memory::team_background(
                        db,
                        &ctx.company,
                        &user,
                        &agent,
                        &ask,
                    )
                    .await
                    .map_err(|x| {
                        eprintln!("chat: {x}");
                        gtm_areas::b::memory::NOTES_UNREAD.to_owned()
                    })?;
                    let background = with_data(db, &ctx.company, background).await;
                    let write_in = gtm_areas::b::write_in::chat_line_for(db, &ctx.company).await;
                    // The team chat so far goes with the question.
                    let said =
                        gtm_areas::b::memory::team_conversation(db, &ctx.company, &chat, &msg)
                            .await
                            .unwrap_or_default();
                    let s = CompanySession {
                        user: su,
                        company_id: ctx.company.clone(),
                        role,
                        session_id: None,
                    };
                    let h = super::chat_tools::local_headers();
                    let cx = Cx {
                        api: ctx.api,
                        s: &s,
                        h: &h,
                    };
                    let name = name_of(&agent);
                    let at = super::chat_tools::At {
                        api: ctx.api,
                        company: &ctx.company,
                        user: &user,
                        agent: &agent,
                        agent_name: &name,
                        ask: &ask,
                        said: &said,
                        background: &background,
                        write_in: &write_in,
                        ask_job: None,
                        team: true,
                    };
                    let name_ref = &name;
                    let decide = |system: String, prompt: String| async move {
                        #[cfg(test)]
                        if let Some(r) =
                            super::chat_tools::script::next(&ctx.company, &system, &prompt)
                        {
                            return Ok(r);
                        }
                        ctx.ask(Ask {
                            system: Some(&system),
                            prompt: &prompt,
                            effort: Some("medium"),
                            max_tokens: Some(900),
                            fixture: Some(("chat_answer", vec![("agent", name_ref.clone())])),
                            ..Default::default()
                        })
                        .await
                        .map(|a| a.text)
                    };
                    match super::chat_tools::turn(&at, &cx, decide).await? {
                        super::chat_tools::Out::Answer(t) => t,
                        super::chat_tools::Out::Asked {
                            title,
                            line,
                            text,
                            action,
                        } => {
                            let can = role >= Role::Editor;
                            let event = json!({
                                "k": "approve", "title": title,
                                "line": if can { line } else { format!("{line} · Needs an editor to approve.") },
                                "open": format!("/agent/{}", if agent == "chief" { "" } else { &agent }),
                                "action": action, "need": "editor",
                            });
                            sqlx::query("update chat_messages set text = $4, event = $5::jsonb, thinking = false where company_id = $1::uuid and chat_id = $2 and id = $3")
                                    .bind(&ctx.company)
                                    .bind(&chat)
                                    .bind(&msg)
                                    .bind(&text)
                                    .bind(gtm_areas::wh::store::stringify(&event))
                                    .execute(db)
                                    .await
                                    .map_err(e)?;
                            return Ok(done(
                                format!("{} proposed an action in a chat", name_of(&agent)),
                                "Agent",
                            ));
                        }
                    }
                }
            }
        }
        None => "I can't act for that person in this company.".into(),
    };
    sqlx::query("update chat_messages set text = $4, thinking = false where company_id = $1::uuid and chat_id = $2 and id = $3")
        .bind(&ctx.company)
        .bind(&chat)
        .bind(&msg)
        .bind(&text)
        .execute(db)
        .await
        .map_err(e)?;
    Ok(done(
        format!("{} answered in a chat", name_of(&agent)),
        "Recorded answers",
    ))
}

/// The tools the team added for this agent, offered on a chat ask. None: no tool fits, or no AI here
/// (the chat answers as before).
async fn tool_turn(
    ctx: &JobCtx<'_>,
    agent: &str,
    ask: &str,
    ask_id: Option<&str>,
    chat_id: Option<&str>,
) -> Option<(super::added_tools::Turn, String)> {
    let name = name_of(agent);
    // Which model answered (shown under the answer as for any ask).
    let by = std::sync::Mutex::new(String::new());
    let user = ctx
        .user
        .as_deref()
        .filter(|u| u.len() == 36 && u.chars().all(|c| c.is_ascii_hexdigit() || c == '-'));
    let at = super::added_tools::TurnAt {
        db: ctx.db(),
        company: &ctx.company,
        agent,
        agent_name: &name,
        ask,
        user,
        ask_id,
        chat_id,
    };
    let by_ref = &by;
    let decide = |system: String, prompt: String| async move {
        ctx.ask(Ask {
            system: Some(&system),
            prompt: &prompt,
            effort: Some("low"),
            max_tokens: Some(1200),
            ..Default::default()
        })
        .await
        .map(|a| {
            if !a.recorded
                && let Ok(mut b) = by_ref.lock()
            {
                *b = model_name(&a.model);
            }
            a.text
        })
    };
    match super::added_tools::chat_turn(&at, decide).await {
        Ok(t) => t.map(|t| (t, by.lock().map(|b| b.clone()).unwrap_or_default())),
        Err(m) => {
            eprintln!("[added tools] {agent}: {m}");
            None
        }
    }
}

// ---- chief.ask -----------------------------------------------------------------------------------------------------

/// The kind of job an ask is (the model menu's rule): deep, everyday or quick.
pub fn ask_kind(text: &str) -> &'static str {
    let t = text.trim();
    let deep = RegexBuilder::new(r"\b(write|draft|rewrite|plan|playbook|strategy|research|analy[sz]e|compare|campaign|outline|brief|report|sequence|landing page|blog|post|proposal|audit)\b")
        .case_insensitive(true)
        .build()
        .is_ok_and(|r| r.is_match(t));
    if super::len16(t) > 500 || deep {
        return "deep";
    }
    let quick = RegexBuilder::new(r"^(how many|what('s| is) (the )?(status|count|total)|status|list|show( me)?|is |are |did |when |who |which )")
        .case_insensitive(true)
        .build()
        .is_ok_and(|r| r.is_match(t));
    if super::len16(t) < 90 && quick {
        "quick"
    } else {
        "everyday"
    }
}
fn auto_model(kind: &str) -> &'static str {
    match kind {
        "deep" => "claude-opus-5-5",
        "everyday" => "claude-sonnet-5-5",
        _ => "claude-haiku-5-5",
    }
}
fn model_name(m: &str) -> String {
    match m {
        "claude-opus-5-5" => "Claude Opus 5.5".into(),
        "claude-sonnet-5-5" => "Claude Sonnet 5.5".into(),
        "claude-haiku-5-5" => "Claude Haiku 5.5".into(),
        x => x.into(),
    }
}

/// Said when stored words can't be checked against what the person asked to forget (nothing goes to the AI).
pub const FORGET_UNREAD: &str = "It couldn't be checked against what you asked to forget, so it didn't run. Try again in a minute.";

/// Where a question about forgotten words is kept: one per sentence asked about, with the answer whose card asks.
const FORGET_ASK: &str = "chief.FORGET_ASK";

/// Kept words that say something the person asked to forget: None runs them as written (nothing in them does, or the
/// person said yes to them before). Otherwise the answer is the question, with an Approve card, once: while it waits
/// and after a no, a later run says so and doesn't ask again.
async fn ask_about_forgotten(ctx: &JobCtx<'_>, ask: &str) -> Result<Option<Done>, E> {
    let db = ctx.db();
    let said = gtm_areas::b::memory::restated(db, &ctx.company, ask)
        .await
        .map_err(|_| FORGET_UNREAD.to_owned())?;
    if said.is_empty() {
        return Ok(None);
    }
    let quote = js::slice(&said.join(" "), 300);
    let key = {
        use sha2::{Digest, Sha256};
        Sha256::digest(said.join("\n").to_lowercase().as_bytes())
            .iter()
            .take(12)
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    let before = records::get(db, &ctx.company, FORGET_ASK, &key)
        .await
        .map_err(e)?;
    let state: Option<String> = match before.as_ref().and_then(|d| d["value"]["job"].as_str()) {
        Some(job) => sqlx::query_scalar(
            "select case when state = 'pending' and expires_at <= now() then 'expired' else state end from approvals where id = $1 and company_id = $2::uuid",
        )
        .bind(job)
        .bind(&ctx.company)
        .fetch_optional(db)
        .await
        .map_err(e)?,
        None => None,
    };
    let told = |text: String| Done {
        note: js::slice(&text, 200),
        cost_usd: 0.0,
        provider: None,
        progress: json!({ "text": text }),
    };
    match state.as_deref() {
        Some("approved") => return Ok(None),
        Some("pending") => {
            return Ok(Some(told(format!(
                "Not run yet: I asked you about “{quote}” and I'm waiting for your answer."
            ))));
        }
        Some("denied") => {
            return Ok(Some(told(format!(
                "Not run: it says “{quote}”, which you asked me to forget, and you said not to run it. Change its words to run it again."
            ))));
        }
        _ => {}
    }
    let title = "Run it as you wrote it";
    let action = json!({ "name": "chief.runAsWritten", "body": { "job": ctx.id } });
    runs::put_approval(
        db,
        &ctx.id,
        &ctx.company,
        Some(&ctx.id),
        title,
        Some(&action),
        true,
    )
    .await
    .map_err(|x| format!("The Approve card couldn't be saved: {}", e(x)))?;
    records::put(
        db,
        &ctx.company,
        "chief",
        FORGET_ASK,
        &[Rec {
            key,
            doc: json!({ "value": { "job": ctx.id } }),
            sort: 0,
        }],
        false,
    )
    .await
    .map_err(e)?;
    Ok(Some(Done {
        note: "Asked about something you asked me to forget".into(),
        cost_usd: 0.0,
        provider: None,
        progress: json!({
            "text": format!("This says something you asked me to forget: “{quote}”. Should I run it as you wrote it?"),
            "approve": { "callId": ctx.id, "title": title, "line": quote, "state": "asked", "kind": "action" },
            "pending": action,
        }),
    }))
}

/// The yes to `ask_about_forgotten`: the same words, run as written, in the same chat.
pub(super) async fn run_as_written(cx: &Cx<'_>, b: &Value) -> super::AR {
    let row: Option<(Value, Option<String>)> = sqlx::query_as(
        "select input, coalesce(chat_id, input->>'chatId') from jobs
          where company_id = $1::uuid and id::text = $2 and kind = 'chief.ask' and progress->'pending'->>'name' = 'chief.runAsWritten'
            and progress->'approve'->>'state' in ('running', 'done')",
    )
    .bind(cx.co())
    .bind(sv(g(b, "job")))
    .fetch_optional(cx.db())
    .await?;
    let Some((mut input, chat)) = row else {
        return Err(super::bad("Nothing to run there"));
    };
    let key = format!("written:{}", sv(g(b, "job")));
    input["asWritten"] = json!(true);
    input["clientKey"] = json!(key);
    input["memGen"] = json!(gtm_areas::b::memory::generation(cx.db(), cx.co()).await?);
    let user = sv(g(&input, "userId"));
    let mut tx = cx.db().begin().await?;
    let seq = match chat.as_deref().filter(|c| !c.is_empty()) {
        Some(chat) => {
            let a = gtm_areas::b::chat_store::append_in(
                &mut tx,
                cx.co(),
                chat,
                "user",
                "Run it as I wrote it",
                None,
                Some(&key),
                None,
            )
            .await?;
            Some((chat.to_owned(), a.seq))
        }
        None => None,
    };
    let (id, _) = gtm_areas::b::jobs::enqueue_in(
        &mut tx,
        cx.co(),
        "chief.ask",
        &input,
        gtm_areas::b::jobs::Opts {
            user_id: Some(&user).filter(|u| !u.is_empty()).map(|u| u.as_str()),
            many: true,
            ..Default::default()
        },
    )
    .await?;
    if let Some((chat, seq)) = seq {
        gtm_areas::b::chat_store::attach_job_in(&mut tx, cx.co(), &chat, seq, &id).await?;
    }
    tx.commit().await?;
    Ok(json!({ "ok": true, "jobId": id }))
}

async fn ask(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = ctx.db();
    let i = &ctx.input;
    let (agent, ask) = (sv(g(i, "agent")), sv(g(i, "ask")));
    // Words the person wrote earlier (a plan's step, a scheduled task or ask, a hand-off) run as they wrote them. When
    // they say something the person asked to forget since, the person is asked once.
    let scheduled = g(i, "clientKey")
        .as_str()
        .is_some_and(|k| k.starts_with("schedule:"));
    if (g(i, "stored") == &json!(true) || scheduled)
        && g(i, "asWritten") != &json!(true)
        && let Some(d) = ask_about_forgotten(ctx, &ask).await?
    {
        return Ok(d);
    }
    let kind = ask_kind(&ask);
    let model = match g(i, "model") {
        Value::Null => auto_model(kind).to_owned(),
        v => js::string(v),
    };
    let text;
    let mut by = String::new();
    let mut approve: Option<Value> = None;
    let mut pending: Option<Value> = None;
    let session = person(db, g(i, "userId"), &ctx.company)
        .await?
        .map(|(user, role)| CompanySession {
            user,
            company_id: ctx.company.clone(),
            role,
            session_id: None,
        });
    let h = super::chat_tools::local_headers();
    // Every typed ask goes to the AI with this agent's tools.
    // On the person's own Claude Code or Codex the team's added tools are in the same conversation (chat_mcp.rs).
    let on_cli = super::chat_mcp::desktop_cli(ctx).await;
    let tool = if on_cli {
        None
    } else {
        tool_turn(ctx, &agent, &ask, Some(&ctx.id), None).await
    };
    if let Some((turn, model)) = tool {
        // A tool the team added: a read answered, a change asks first (the chat shows Approve).
        by = model;
        match turn {
            super::added_tools::Turn::Answer(t) => text = t,
            super::added_tools::Turn::Asked {
                call_id,
                title,
                line,
                text: t,
            } => {
                text = t;
                approve = Some(
                    json!({ "callId": call_id, "title": title, "line": line, "state": "asked" }),
                );
            }
        }
    } else {
        let user = sv(g(i, "userId"));
        let chat = sv(g(i, "chatId"));
        // The company, notes, recall, drafts in Work, lately and open cards; then the whole chat (memory.rs).
        let background =
            gtm_areas::b::memory::background(ctx.db(), &ctx.company, &user, &agent, &chat)
                .await
                .map_err(|x| {
                    eprintln!("chat: {x}");
                    gtm_areas::b::memory::NOTES_UNREAD.to_owned()
                })?;
        // Every chat the person had lately, one line each (not the last few).
        let background = gtm_areas::b::chat_index::with_index(
            background,
            &gtm_areas::b::chat_index::block(ctx.db(), &ctx.company, &user, &chat).await,
        );
        let write_in = gtm_areas::b::write_in::chat_line_for(ctx.db(), &ctx.company).await;
        let said = if chat.is_empty() {
            String::new()
        } else {
            gtm_areas::b::memory::conversation(ctx.db(), &ctx.company, &chat, Some(&ctx.id), &ask)
                .await
                .map_err(|x| x.to_string())?
        };
        // The tables that hold the company's numbers, so asking them takes no step to find them.
        let background = with_data(db, &ctx.company, background).await;
        // The first conversation (the answer to "What matters most this quarter?"): where things stand.
        let first = super::first_run::context(ctx.db(), &ctx.company, &ask, &said).await;
        let background = if first.is_empty() {
            background
        } else {
            format!("{background}\n\n{first}")
        };
        // The last answer's Approve card, declined or approved since (item 11).
        let since = super::chat_tools::since_last(ctx.db(), &ctx.company, &chat, &ctx.id).await;
        let said = if since.is_empty() {
            said
        } else {
            format!("{said}\n\n{since}")
        };
        match &session {
            // The agent's turn: it looks things up and starts work, asking first before anything that sends or spends.
            Some(s) => {
                let cx = Cx {
                    api: ctx.api,
                    s,
                    h: &h,
                };
                let name = name_of(&agent);
                let at = super::chat_tools::At {
                    api: ctx.api,
                    company: &ctx.company,
                    user: &user,
                    agent: &agent,
                    agent_name: &name,
                    ask: &ask,
                    said: &said,
                    background: &background,
                    write_in: &write_in,
                    ask_job: Some(&ctx.id),
                    team: false,
                };
                // On the desktop: one run of the person's own Claude Code / Codex with our tools (chat_mcp.rs).
                let mut cli_text: Option<String> = None;
                if on_cli {
                    match Box::pin(super::chat_mcp::cli_turn(ctx, &at, &chat, kind)).await {
                        super::chat_mcp::CliOut::Done {
                            text: t,
                            by: b,
                            asked,
                        } => {
                            by = b;
                            match asked {
                                // The card and its approval were kept when the tool proposed it (chat_mcp::propose):
                                // written again here they could undo a yes given while the answer was still going.
                                Some(super::chat_tools::Out::Asked { text: card, .. }) => {
                                    cli_text = Some(if t.is_empty() { card } else { t });
                                }
                                _ => cli_text = Some(t),
                            }
                        }
                        super::chat_mcp::CliOut::Failed { message } => return Err(message),
                        super::chat_mcp::CliOut::Fallback => {}
                    }
                }
                let seen = std::sync::Mutex::new(String::new());
                let (seen_ref, model_ref, name_ref) = (&seen, &model, &name);
                let decide = |system: String, prompt: String| async move {
                    #[cfg(test)]
                    if let Some(r) = super::chat_tools::script::next(&ctx.company, &system, &prompt)
                    {
                        return Ok(r);
                    }
                    let r = ctx
                        .ask(Ask {
                            system: Some(&system),
                            prompt: &prompt,
                            model: Some(model_ref),
                            effort: Some(if kind == "deep" { "medium" } else { "low" }),
                            max_tokens: Some(if kind == "deep" { 2000 } else { 900 }),
                            fixture: Some(("chat_answer", vec![("agent", name_ref.clone())])),
                        })
                        .await?;
                    if !r.recorded
                        && let Ok(mut b) = seen_ref.lock()
                    {
                        *b = model_name(&r.model);
                    }
                    Ok(r.text)
                };
                if let Some(t) = cli_text {
                    text = t;
                } else {
                    match super::chat_tools::turn(&at, &cx, decide).await? {
                        super::chat_tools::Out::Answer(t) => text = t,
                        super::chat_tools::Out::Asked {
                            title,
                            line,
                            text: t,
                            action,
                        } => {
                            text = t;
                            approve = Some(
                                json!({ "callId": ctx.id, "title": title, "line": line, "state": "asked", "kind": "action" }),
                            );
                            pending = Some(action);
                        }
                    }
                    by = seen.lock().map(|b| b.clone()).unwrap_or_default();
                }
            }
            None => {
                let system = format!(
                    "You are the {} agent of a B2B marketing team. Use what you already know about the company and what was said earlier in the conversation; never ask again for something already given.\n{}\n{}\n\n{}\n\n{write_in}\n{background}",
                    name_of(&agent),
                    super::chat_tools::STYLE,
                    super::chat_tools::TALK,
                    super::chat_tools::about_app(),
                );
                let prompt = if said.is_empty() {
                    ask.clone()
                } else {
                    format!("{said}\n\nThe person now says: {ask}")
                };
                let r = ctx
                    .ask(Ask {
                        system: Some(&system),
                        prompt: &prompt,
                        model: Some(&model),
                        effort: Some(if kind == "deep" { "medium" } else { "low" }),
                        max_tokens: Some(if kind == "deep" { 2000 } else { 600 }),
                        fixture: Some(("chat_answer", vec![("agent", name_of(&agent))])),
                    })
                    .await?;
                text = r.text;
                if !r.recorded {
                    by = model_name(&r.model);
                }
            }
        }
    }
    // Its Approve card was declined while the answer was still being written: the answer says so (it is written over
    // the job's text below, which already had the line).
    let card: Value =
        sqlx::query_scalar("select progress->'approve' from jobs where id::text = $1")
            .bind(&ctx.id)
            .fetch_optional(db)
            .await
            .ok()
            .flatten()
            .flatten()
            .unwrap_or(Value::Null);
    let text = if card["state"] == json!("declined") && !text.contains("Declined: nothing ran") {
        format!("{text}\n\nDeclined: nothing ran and nothing was charged.")
    } else if let (Some(x), Some("done")) = (card["auto"].as_f64(), card["state"].as_str()) {
        // Approved by the plan's "spend without asking" switch meanwhile: the answer says so too.
        format!(
            "{text}\n\n{}: {}.",
            super::auto_spend::approved_line(x),
            card["title"].as_str().unwrap_or("")
        )
    } else {
        text
    };
    let mut progress = json!({ "text": text });
    if !by.is_empty() {
        progress["by"] = json!(by);
    }
    if let Some(a) = approve {
        progress["approve"] = a;
    }
    if let Some(p) = pending {
        // The Approve card is a row too, answered once and expiring (a day in a chat).
        let title = progress["approve"]["title"]
            .as_str()
            .unwrap_or("")
            .to_owned();
        // Not kept: no card (an error, never a card that can't be answered).
        runs::put_approval(
            db,
            &ctx.id,
            &ctx.company,
            Some(&ctx.id),
            &title,
            Some(&p),
            true,
        )
        .await
        .map_err(|x| format!("The Approve card couldn't be saved: {}", e(x)))?;
        progress["pending"] = p;
    }
    Ok(Done {
        note: format!("Answered: {}", js::slice(&ask, 60)),
        cost_usd: 0.0,
        // Only a recorded answer says so; an AI's answer (or the agent's own action) never claims to be one.
        provider: Some(
            if by.is_empty() && !gtm_areas::outbound::wf::app_live() {
                "Recorded answers"
            } else {
                "Your AI"
            }
            .into(),
        ),
        progress,
    })
}

// ---- chief.weekly --------------------------------------------------------------------------------------------------

/// The Monday (New York) of the week before now: (YYYY-MM-DD, "Dec 14").
pub fn last_week(now_ms: i64) -> (String, String) {
    let (y, m, d, dow_sun) = gtm_areas::b::schedules::local("America/New_York", now_ms);
    let dow = (dow_sun + 6) % 7;
    let date = chrono::NaiveDate::from_ymd_opt(y as i32, (m + 1) as u32, d as u32)
        .unwrap_or_default()
        - chrono::Duration::days(dow + 7);
    (date.format("%Y-%m-%d").to_string(), label_of(date))
}
fn label_of(d: chrono::NaiveDate) -> String {
    use chrono::Datelike;
    format!("{} {}", MONTHS[d.month0() as usize], d.day())
}
fn money(n: f64) -> String {
    format!("${}", js::to_fixed(n, 2))
}

struct AgentWeek {
    agent: String,
    now: i64,
    before: i64,
    usd: f64,
    what: Vec<(String, i64)>,
}

async fn weekly(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let db = ctx.db();
    let w0 = ctx
        .input
        .get("week")
        .and_then(Value::as_str)
        .filter(|w| regex::Regex::new(r"^\d{4}-\d{2}-\d{2}$").is_ok_and(|r| r.is_match(w)));
    let (week, label) = match w0.and_then(|w| {
        chrono::NaiveDate::parse_from_str(w, "%Y-%m-%d")
            .ok()
            .map(|d| (w, d))
    }) {
        Some((w, d)) => (w.to_owned(), label_of(d)),
        None => last_week(chrono::Utc::now().timestamp_millis()),
    };
    const OWN: [&str; 5] = [
        "chief.brief",
        "chief.weekly",
        "chief.teamReview",
        "chief.ask",
        "chief.chatAnswer",
    ];
    let rows = sqlx::query(
        "select l.agent, coalesce(p.label, l.action_key) as label, count(*)::int as n, coalesce(sum(l.usd_cost), 0)::float as usd,
                l.at >= ($2::date at time zone 'America/New_York') as this_week
           from ledger l left join price_list p on p.action_key = l.action_key
          where l.company_id = $1::uuid and l.status = 'settled' and l.at >= (($2::date - 7) at time zone 'America/New_York') and l.at < (($2::date + 7) at time zone 'America/New_York')
          group by 1, 2, 5
         union all
         select split_part(j.kind, '.', 1), coalesce(s.name, '~' || j.kind), count(*)::int, coalesce(sum(j.cost_usd), 0)::float, j.done_at >= ($2::date at time zone 'America/New_York')
           from jobs j left join agent_schedules s on s.company_id = j.company_id and s.id = j.schedule_id
          where j.company_id = $1::uuid and j.state = 'done' and not (j.kind = any($3::text[]))
            and (j.why <> 'schedule' or j.cost_usd > 0) and j.done_at >= (($2::date - 7) at time zone 'America/New_York') and j.done_at < (($2::date + 7) at time zone 'America/New_York')
          group by 1, 2, 5",
    )
    .bind(&ctx.company)
    .bind(&week)
    .bind(OWN.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>())
    .fetch_all(db)
    .await
    .map_err(e)?;
    let team = |a: &str| -> String {
        match a {
            "social" => "linkedin",
            "competitors" => "search",
            "swipe" => "creatives",
            "workspace" | "brain" => "chief",
            x => x,
        }
        .to_owned()
    };
    let mut by: Vec<AgentWeek> = Vec::new();
    for r in &rows {
        let mut label: String = r.get("label");
        if let Some(k) = label.strip_prefix('~') {
            label = gtm_areas::b::schedules::what(k)
                .map_or_else(|| gtm_areas::b::schedules::plain_kind(k), str::to_owned);
        }
        let agent = team(&r.get::<String, _>("agent"));
        if agent == "chief" {
            continue;
        }
        let pos = match by.iter().position(|a| a.agent == agent) {
            Some(p) => p,
            None => {
                by.push(AgentWeek {
                    agent: agent.clone(),
                    now: 0,
                    before: 0,
                    usd: 0.0,
                    what: Vec::new(),
                });
                by.len() - 1
            }
        };
        let a = &mut by[pos];
        let n = i64::from(r.get::<i32, _>("n"));
        if r.get::<Option<bool>, _>("this_week").unwrap_or(false) {
            a.now += n;
            a.usd += r.get::<f64, _>("usd");
            match a.what.iter_mut().find(|(k, _)| *k == label) {
                Some(w) => w.1 += n,
                None => a.what.push((label, n)),
            }
        } else {
            a.before += n;
        }
    }
    let mut agents: Vec<AgentWeek> = by
        .into_iter()
        .filter(|a| a.now != 0 || a.before != 0)
        .collect();
    agents.sort_by_key(|a| std::cmp::Reverse(a.now));
    let numbers: Vec<Value> = agents
        .iter()
        .map(|a| {
            let mut w = a.what.clone();
            w.sort_by_key(|x| std::cmp::Reverse(x.1));
            let what: Vec<String> = w.iter().take(3).map(|(k, n)| if *n > 1 { format!("{k} ×{n}") } else { k.clone() }).collect();
            json!({ "agent": a.agent, "label": "Done", "now": a.now, "before": a.before, "spent": js::jnum(js::round(a.usd * 100.0) / 100.0), "what": what })
        })
        .collect();
    let needs = sqlx::query("select agent, title from needs_attention where company_id = $1::uuid and grp = 'needs' order by (urgent is null), created_at desc limit 3")
        .bind(&ctx.company)
        .fetch_all(db)
        .await
        .map_err(e)?;
    let needs: Vec<(String, String)> = needs
        .iter()
        .map(|n| (n.get("agent"), n.get("title")))
        .collect();
    let moves: Vec<Value> = needs
        .iter()
        .map(|(a, t)| json!({ "agent": a, "line": t }))
        .collect();
    let done_n: i64 = agents.iter().map(|a| a.now).sum();
    let spent: f64 = agents.iter().map(|a| a.usd).sum();
    let headline = if done_n != 0 {
        format!(
            "Week of {label}: {done_n} {} done, {} spent",
            if done_n == 1 { "thing" } else { "things" },
            money(spent)
        )
    } else {
        format!("Week of {label}: a quiet week")
    };
    let (text, source, provider) = if done_n == 0 {
        let t = if needs.is_empty() {
            "Nothing ran last week and nothing waits for you. Pick one job to start this week."
                .to_owned()
        } else {
            format!(
                "Nothing ran last week. {} for you, starting with “{}”.",
                if needs.len() == 1 {
                    "One thing waits".to_owned()
                } else {
                    format!("{} things wait", needs.len())
                },
                needs[0].1
            )
        };
        (t, "template", "Template".to_owned())
    } else {
        let lines = numbers
            .iter()
            .map(|n| {
                format!(
                    "{}: {} done (week before {}), {} spent; {}",
                    name_of(&sv(&n["agent"])),
                    n["now"],
                    n["before"],
                    money(n["spent"].as_f64().unwrap_or(0.0)),
                    n["what"]
                        .as_array()
                        .map(|w| w.iter().map(js::string).collect::<Vec<_>>().join(", "))
                        .unwrap_or_default()
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        let waiting = needs
            .iter()
            .map(|(a, t)| format!("{}: {t}", name_of(a)))
            .collect::<Vec<_>>()
            .join("; ");
        let prompt = format!(
            "Last week (from {label}):\n{lines}\nWaiting for the reader: {}",
            if waiting.is_empty() {
                "nothing"
            } else {
                &waiting
            }
        );
        let before: i64 = agents.iter().map(|a| a.before).sum();
        let first_move = needs.first().map_or_else(
            || "pick the next job in Work".to_owned(),
            |(_, t)| t.strip_suffix('.').unwrap_or(t).to_owned(),
        );
        let r = ctx
            .ask(Ask {
                system: Some("You are a B2B marketing team's chief of staff. Write the Monday review in three or four plain sentences: what moved last week, what didn't, and the first thing to do this week. Use only the facts given; no numbers that aren't there."),
                prompt: &prompt,
                effort: Some("medium"),
                max_tokens: Some(500),
                fixture: Some((
                    "weekly_review",
                    vec![
                        ("tone", if done_n >= (if before == 0 { 1 } else { before }) { "busier" } else { "quieter" }.into()),
                        ("done", done_n.to_string()),
                        ("agents", numbers.iter().map(|n| name_of(&sv(&n["agent"]))).collect::<Vec<_>>().join(", ")),
                        ("spent", money(spent)),
                        ("top", name_of(&sv(&numbers[0]["agent"]))),
                        ("first_move", first_move),
                    ],
                )),
                ..Default::default()
            })
            .await?;
        let p = if r.recorded {
            "Recorded answers"
        } else {
            "Your AI"
        };
        (r.text, "ai", p.to_owned())
    };
    sqlx::query(
        "insert into wh_mart.weekly_review (company_id, week, headline, text, numbers, moves, source) values ($1::uuid, $2::date, $3, $4, $5::jsonb, $6::jsonb, $7)
           on conflict (company_id, week) do update set headline = excluded.headline, text = excluded.text, numbers = excluded.numbers, moves = excluded.moves, source = excluded.source, created_at = now()",
    )
    .bind(&ctx.company)
    .bind(&week)
    .bind(&headline)
    .bind(&text)
    .bind(gtm_areas::wh::store::stringify(&Value::Array(numbers)))
    .bind(gtm_areas::wh::store::stringify(&Value::Array(moves)))
    .bind(source)
    .execute(db)
    .await
    .map_err(e)?;
    if done_n != 0 {
        let _ = crate::slack::share(
            db,
            &ctx.company,
            &format!("weekly:{week}"),
            "chief",
            &format!("*{headline}*\n{text}"),
            Some("/agent?open=review"),
        )
        .await;
    }
    Ok(done(
        format!(
            "Weekly review: {}",
            if done_n != 0 {
                format!("{done_n} things done")
            } else {
                "a quiet week".into()
            }
        ),
        &provider,
    ))
}

// ---- chief.teamReview (the app's pipeline/b/team-review.ts) ----------------------------------------------------------

/// Points for one signal: a pricing visit 10, time on site by minutes, else by strength.
pub fn points_of(s: &Value) -> i64 {
    let ty = js::string(&s["type"]);
    let text = js::string(&s["text"]);
    let ci = |p: &str| {
        RegexBuilder::new(p)
            .case_insensitive(true)
            .build()
            .expect("pattern")
    };
    if ci("time on site").is_match(&ty) {
        let m: i64 = regex::Regex::new(r"(\d+)\s*min")
            .ok()
            .and_then(|r| r.captures(&text).and_then(|c| c[1].parse().ok()))
            .unwrap_or(0);
        return if m >= 10 {
            10
        } else if m >= 3 {
            5
        } else {
            2
        };
    }
    if ci("visit").is_match(&ty) && ci("pricing").is_match(&text) {
        return 10;
    }
    match s["strength"].as_str() {
        Some("Strong") => 12,
        Some("Medium") => 6,
        _ => 2,
    }
}
/// The ABM stage rules: Aware 15, Interested 40 + 2 engaged, Sales ready 70 + 2 engaged. Deals and wins come from the
/// CRM or a person, never from points.
pub fn stage_for(score: f64, engaged: f64, now: &str) -> String {
    if now == "Opportunity" || now == "Won" {
        return now.into();
    }
    if score >= 70.0 && engaged >= 2.0 {
        "Sales ready"
    } else if score >= 40.0 && engaged >= 2.0 {
        "Interested"
    } else if score >= 15.0 {
        "Aware"
    } else {
        "Target"
    }
    .into()
}

const ORDER: [&str; 5] = [
    "Champion",
    "Economic buyer",
    "Technical evaluator",
    "User",
    "Procurement",
];
fn order_of(role: &Value) -> i64 {
    ORDER
        .iter()
        .position(|r| role.as_str() == Some(r))
        .map_or(-1, |p| p as i64)
}
fn their(name: &str) -> String {
    if name.to_lowercase().ends_with('s') {
        format!("{name}'")
    } else {
        format!("{name}'s")
    }
}
fn is_n(v: &Value, n: f64) -> bool {
    v.as_f64() == Some(n)
}

/// The moves for one account: Marketing first (buying group, air cover by tier), then the rep's to-dos.
pub fn moves_for(a: &Value, people: &[Value], newest: Option<&Value>) -> Vec<Value> {
    let flag = a["flag"].as_str().unwrap_or("");
    if flag == "Paused" || flag == "Customer" {
        return vec![];
    }
    let mut out = Vec::new();
    let (t, st, rep) = (&a["tier"], js::string(&a["stage"]), js::string(&a["owner"]));
    let (id, name) = (js::string(&a["id"]), js::string(&a["name"]));
    let fact = match newest {
        Some(n) => format!("{} ({})", js::tpl(&n["text"]), js::tpl(&n["date"])),
        None => format!("score {}", js::tpl(&a["score"])),
    };
    let head = format!("Tier {} · {st} · {fact}", js::tpl(t));
    let roles: HashSet<String> = people.iter().map(|p| js::string(&p["role"])).collect();
    let skip = json!({ "label": "Skip" });
    let skipped = json!({ "kind": "done", "say": "Skipped" });
    if is_n(t, 1.0) && roles.len() < 3 && st != "Opportunity" && st != "Won" {
        out.push(json!({ "id": format!("tr:{id}:find"), "agent": "abm", "account": id, "title": format!("Find {} buying group", their(&name)),
            "why": format!("{head} · {} of 5 roles known", roles.len()), "primary": { "label": "Find people", "price": "$0.40 a person" },
            "action": { "kind": "job", "job": "abm.findBuyingGroup", "input": { "accounts": [id] } }, "secondary": skip, "alt": skipped }));
    }
    let air = |out: &mut Vec<Value>, phase: &str, title: String| {
        out.push(json!({ "id": format!("tr:{id}:air-{phase}"), "agent": "ads", "account": id, "title": title, "why": head,
            "primary": { "label": "Draft the ads" }, "action": { "kind": "job", "job": "abm.airCover", "input": { "accounts": [id], "phase": phase } },
            "secondary": skip, "alt": skipped }));
    };
    if is_n(t, 1.0) && (st == "Target" || st == "Aware") {
        air(
            &mut out,
            "awareness",
            format!("Start awareness ads for {} buying group", their(&name)),
        );
    }
    if is_n(t, 1.0) && (st == "Interested" || st == "Sales ready") {
        air(
            &mut out,
            "engagement",
            format!("Move {name} to engagement ads"),
        );
    }
    if is_n(t, 2.0) && (st == "Aware" || st == "Interested") {
        air(
            &mut out,
            "cluster",
            format!("Add {name} to the tier 2 {} ads", js::tpl(&a["icp"])),
        );
    }
    if flag == "Open deal" {
        return out;
    }
    let connect = RegexBuilder::new("connect")
        .case_insensitive(true)
        .build()
        .expect("pattern");
    let mut cands: Vec<&Value> = people
        .iter()
        .filter(|p| !connect.is_match(&js::tpl(&p["touch"])))
        .collect();
    cands.sort_by_key(|p| order_of(&p["role"]));
    let first = |p: &Value| {
        js::string(&p["name"])
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_owned()
    };
    let not_now =
        |what: String| json!({ "kind": "notNow", "account": id, "rep": rep, "what": what });
    if let Some(best) = cands.first()
        && ((is_n(t, 1.0) && st == "Interested") || st == "Sales ready")
    {
        let bn = js::string(&best["name"]);
        out.push(json!({ "id": format!("tr:{id}:connect:{}", js::string(&best["id"])), "agent": "outbound", "account": id, "who": rep,
            "title": format!("{rep}: connect with {bn} ({name}) on LinkedIn"), "why": format!("{} · {head}", js::tpl(&best["title"])),
            "primary": { "label": "Done" }, "action": { "kind": "done", "say": format!("Connect request sent to {}", first(best)) },
            "secondary": { "label": "Not now" }, "alt": not_now(format!("connect with {bn}")) }));
    }
    let verified = |p: &&Value| p["email"] == "verified";
    let to = people
        .iter()
        .find(|p| verified(p) && p["role"] == "Economic buyer")
        .or_else(|| people.iter().find(verified));
    if st == "Sales ready"
        && let Some(to) = to
    {
        let tn = js::string(&to["name"]);
        out.push(json!({ "id": format!("tr:{id}:email:{}", js::string(&to["id"])), "agent": "outbound", "account": id, "who": rep,
            "title": format!("{rep}: email {tn} at {name}"), "why": format!("{} · {head}", js::tpl(&to["title"])),
            "primary": { "label": "Write the email" }, "action": { "kind": "job", "job": "abm.draftRepEmail", "input": { "account": id, "person": js::string(&to["id"]) } },
            "secondary": { "label": "Not now" }, "alt": not_now(format!("email {tn}")) }));
    }
    out
}

const DEMO_COMPANY_ID: &str = "00000000-0000-4000-8000-00000000fe00";

/// Whether a company's ABM is its own abm_flow document (every company but the demo, and any older one that has no
/// ABM accounts in the warehouse).
async fn own_abm(db: &gtm_db::PgPool, company: &str) -> Result<bool, E> {
    if company == DEMO_COMPANY_ID {
        return Ok(false);
    }
    let has: Option<i32> = sqlx::query_scalar("select 1 from abm_flow where company_id::text = $1")
        .bind(company)
        .fetch_optional(db)
        .await
        .map_err(e)?;
    if has.is_some() {
        return Ok(true);
    }
    let accounts: Option<i32> = sqlx::query_scalar(
        "select 1 from wh.records where company_id = $1::uuid and kind = 'abm.ACCOUNTS' limit 1",
    )
    .bind(company)
    .fetch_optional(db)
    .await
    .map_err(e)?;
    Ok(accounts.is_none())
}

pub struct Review {
    pub changed: usize,
    pub moves: usize,
    pub ai: bool,
    pub queries: i64,
    pub note: String,
}

async fn vals(db: &gtm_db::PgPool, company: &str, kind: &str) -> Result<Vec<Rec>, E> {
    records::of_kind(db, company, kind).await.map_err(e)
}

/// The team review: anything new since the last one → points, stages, the hand-off rule's moves, the company AI's
/// reasons, cards on Work.
pub async fn team_review(ctx: &JobCtx<'_>) -> Result<Review, E> {
    let db = ctx.db();
    let co = &ctx.company;
    if own_abm(db, co).await? {
        return Ok(Review {
            changed: 0,
            moves: 0,
            ai: false,
            queries: 0,
            note: "ABM reviews its own accounts".into(),
        });
    }
    let mut queries: i64 = 0;
    queries += 1;
    let since: chrono::DateTime<chrono::Utc> = sqlx::query_scalar(
        "select at from team_reviews where company_id = $1::uuid order by at desc limit 1",
    )
    .bind(co)
    .fetch_optional(db)
    .await
    .map_err(e)?
    .unwrap_or_default();
    queries += 1;
    let fresh = sqlx::query("select kind, key from wh.records where company_id = $1::uuid and updated_at > $2 and kind in ('abm.SIGNALS', 'abm.ACCOUNTS', 'abm.PEOPLE', 'frame.ICPS', 'abm.ICPS') limit 2000")
        .bind(co)
        .bind(since)
        .fetch_all(db)
        .await
        .map_err(e)?;
    let fresh: Vec<(String, String)> = fresh
        .iter()
        .map(|r| (r.get("kind"), r.get("key")))
        .collect();
    if fresh.is_empty() {
        queries += 1;
        sqlx::query("insert into team_reviews (company_id, at, since, changed, moves, ai, queries, note) values ($1::uuid, clock_timestamp(), $2, 0, 0, false, $3, 'Nothing new')")
            .bind(co)
            .bind(since)
            .bind(i32::try_from(queries).unwrap_or(0))
            .execute(db)
            .await
            .map_err(e)?;
        return Ok(Review {
            changed: 0,
            moves: 0,
            ai: false,
            queries,
            note: "Nothing new since the last review".into(),
        });
    }
    let accounts = vals(db, co, "abm.ACCOUNTS").await?;
    let people = vals(db, co, "abm.PEOPLE").await?;
    let signals = vals(db, co, "abm.SIGNALS").await?;
    let icps: Vec<Value> = sqlx::query_scalar("select doc->'value' v from wh.records where company_id = $1::uuid and kind in ('frame.ICPS', 'abm.ICPS') and doc->'value' ? 'tier'")
        .bind(co)
        .fetch_all(db)
        .await
        .map_err(e)?;
    let scored_rows = vals(db, co, "abm.SCORED").await?;
    queries += 5;
    let scored_of: HashMap<String, Vec<String>> = scored_rows
        .iter()
        .map(|r| {
            (
                r.key.clone(),
                r.doc["keys"]
                    .as_array()
                    .map(|k| k.iter().map(js::string).collect())
                    .unwrap_or_default(),
            )
        })
        .collect();
    let new_signals: HashSet<&str> = fresh
        .iter()
        .filter(|f| f.0 == "abm.SIGNALS")
        .map(|f| f.1.as_str())
        .collect();
    let icps_changed = fresh
        .iter()
        .any(|f| f.0 == "frame.ICPS" || f.0 == "abm.ICPS");
    let mut touched: HashSet<String> = fresh
        .iter()
        .filter(|f| f.0 == "abm.ACCOUNTS")
        .map(|f| f.1.clone())
        .collect();
    for s in &signals {
        if new_signals.contains(s.key.as_str()) {
            touched.insert(js::string(&s.doc["value"]["account"]));
        }
    }
    let mut tier_of: HashMap<String, Value> = HashMap::new();
    for i in &icps {
        if js::truthy(&i["tier"]) {
            tier_of.insert(js::string(&i["name"]).to_lowercase(), i["tier"].clone());
        }
    }
    let (_, today) = ny_today();
    let now_ms = chrono::Utc::now().timestamp_millis();
    let mut reviewed: Vec<Value> = Vec::new();
    let mut changes: Vec<Value> = Vec::new();
    let mut updated: Vec<Rec> = Vec::new();
    let mut scored_out: Vec<Rec> = Vec::new();
    let mut digest: Vec<String> = Vec::new();
    let mut moves: Vec<Value> = Vec::new();
    for rec in &accounts {
        let a0 = &rec.doc["value"];
        let aid = js::string(&a0["id"]);
        let tier = tier_of.get(&js::string(&a0["icp"]).to_lowercase());
        let retier = tier.is_some_and(|t| !js::strict_eq(t, &a0["tier"]));
        if !touched.contains(&aid) && !(icps_changed && retier) {
            continue;
        }
        let mine: Vec<&Value> = signals
            .iter()
            .filter(|s| js::string(&s.doc["value"]["account"]) == aid)
            .map(|s| &s.doc["value"])
            .collect();
        let mine_keys: Vec<&str> = signals
            .iter()
            .filter(|s| js::string(&s.doc["value"]["account"]) == aid)
            .map(|s| s.key.as_str())
            .collect();
        let mut counted: Vec<String> = Vec::new();
        for k in scored_of.get(&aid).cloned().unwrap_or_default() {
            if !counted.contains(&k) {
                counted.push(k);
            }
        }
        let adding: Vec<usize> = (0..mine.len())
            .filter(|&i| {
                new_signals.contains(mine_keys[i]) && !counted.iter().any(|c| c == mine_keys[i])
            })
            .collect();
        let s0 = js::to_number(&a0["score"]);
        let score = (s0
            + adding
                .iter()
                .map(|&i| points_of(mine[i]) as f64)
                .sum::<f64>())
        .min(100.0);
        let stage0 = js::string(&a0["stage"]);
        let stage = stage_for(score, js::to_number(&a0["engaged"]), &stage0);
        let mut a = a0.as_object().cloned().unwrap_or_default();
        a.insert("score".into(), js::jnum(score));
        a.insert("stage".into(), json!(stage));
        if let Some(t) = tier {
            a.insert("tier".into(), t.clone());
        }
        a.insert("signals".into(), json!(mine.len()));
        let a = Value::Object(a);
        if !adding.is_empty() {
            let mut keys = counted.clone();
            keys.extend(adding.iter().map(|&i| mine_keys[i].to_owned()));
            let from = keys.len().saturating_sub(200);
            let sort = i32::try_from(scored_out.len()).unwrap_or(0);
            scored_out.push(Rec {
                key: aid.clone(),
                sort,
                doc: json!({ "keys": keys[from..] }),
            });
        }
        let why_now = adding
            .iter()
            .take(2)
            .map(|&i| js::tpl(&mine[i]["text"]))
            .collect::<Vec<_>>()
            .join("; ");
        if stage != stage0 {
            changes.push(json!({ "id": format!("tr-{aid}-{now_ms}"), "account": aid, "from": stage0, "to": stage, "when": today, "by": "Automatic",
                "why": format!("score {}{}", js::num_str(score), if why_now.is_empty() { String::new() } else { format!("; {why_now}") }) }));
        }
        if score != s0 || stage != stage0 || retier || !adding.is_empty() {
            updated.push(Rec {
                key: rec.key.clone(),
                sort: rec.sort,
                doc: json!({ "value": a }),
            });
        }
        reviewed.push(a.clone());
        let pp: Vec<Value> = people
            .iter()
            .filter(|p| js::string(&p.doc["value"]["account"]) == aid)
            .map(|p| p.doc["value"].clone())
            .collect();
        digest.push(format!(
            "{} · tier {}{} · {stage0}{} · score {} → {} · {} people known · new: {}",
            js::tpl(&a["name"]),
            js::tpl(&a["tier"]),
            if retier {
                format!(
                    " (was {}, ICP {})",
                    js::tpl(&a0["tier"]),
                    js::tpl(&a["icp"])
                )
            } else {
                String::new()
            },
            if stage != stage0 {
                format!(" → {stage}")
            } else {
                String::new()
            },
            js::num_str(s0),
            js::num_str(score),
            pp.len(),
            if why_now.is_empty() { "none" } else { &why_now }
        ));
        let newest = (0..mine.len())
            .rev()
            .find(|&i| new_signals.contains(mine_keys[i]))
            .map(|i| mine[i])
            .or_else(|| mine.last().copied());
        moves.extend(moves_for(&a, &pp, newest));
    }
    let tier3: Vec<&Value> = reviewed
        .iter()
        .filter(|a| {
            is_n(&a["tier"], 3.0)
                && a["stage"] != "Opportunity"
                && a["stage"] != "Won"
                && !js::truthy(&a["flag"])
        })
        .collect();
    if !tier3.is_empty() {
        let mut ids: Vec<String> = tier3.iter().map(|a| js::string(&a["id"])).collect();
        let accounts_in = ids.clone();
        ids.sort();
        let names = tier3
            .iter()
            .take(4)
            .map(|a| js::tpl(&a["name"]))
            .collect::<Vec<_>>()
            .join(", ");
        let more = if tier3.len() > 4 {
            format!(" +{}", tier3.len() - 4)
        } else {
            String::new()
        };
        moves.push(json!({ "id": format!("tr:t3:{}", js::slice(&ids.join(","), 200)), "agent": "ads", "account": "",
            "title": format!("Add {} tier 3 {} to retargeting", tier3.len(), if tier3.len() == 1 { "account" } else { "accounts" }),
            "why": format!("{names}{more}"), "primary": { "label": "Add them" },
            "action": { "kind": "job", "job": "abm.airCover", "input": { "accounts": accounts_in, "phase": "retarget" } },
            "secondary": { "label": "Skip" }, "alt": { "kind": "done", "say": "Skipped" } }));
    }
    // Never repeat a card from the last 30 days.
    if !moves.is_empty() {
        queries += 1;
        let ids: Vec<String> = moves.iter().map(|m| js::string(&m["id"])).collect();
        let seen: Vec<String> = sqlx::query_scalar("select id from needs_attention where company_id = $1::uuid and id = any($2) and created_at > now() - interval '30 days'")
            .bind(co)
            .bind(&ids)
            .fetch_all(db)
            .await
            .map_err(e)?;
        moves.retain(|m| !seen.contains(&js::string(&m["id"])));
    }
    // The company's AI reads the digest and the moves: why each matters, which to drop.
    let mut ai_used = false;
    if !moves.is_empty() {
        let prompt = format!(
            "What changed:\n{}\n\nProposed moves:\n{}",
            digest.join("\n"),
            moves
                .iter()
                .map(|m| format!(
                    "{} | {} | {}",
                    js::string(&m["id"]),
                    js::string(&m["title"]),
                    js::string(&m["why"])
                ))
                .collect::<Vec<_>>()
                .join("\n")
        );
        let said = ctx
            .ask(Ask {
                system: Some("You are the team lead of a B2B marketing and sales team. Read what changed on the target accounts and the moves our rules propose. For each move say in one short line why it matters now, using only the facts given. Drop a move only if the facts say it would be wasted. Answer JSON: {\"moves\":[{\"id\":\"…\",\"keep\":true,\"why\":\"…\"}]}"),
                prompt: &prompt,
                effort: Some("medium"),
                max_tokens: Some(1500),
                fixture: Some(("team_review", vec![])),
                ..Default::default()
            })
            .await
            .ok()
            .and_then(|r| {
                let (s, t) = (r.text.find('{')?, r.text.rfind('}')?);
                serde_json::from_str::<Value>(r.text.get(s..=t)?).ok()
            });
        if let Some(said) = said {
            let by: HashMap<String, &Value> = said["moves"]
                .as_array()
                .map(|l| l.iter().map(|m| (js::string(&m["id"]), m)).collect())
                .unwrap_or_default();
            moves.retain(|m| {
                by.get(&js::string(&m["id"]))
                    .is_none_or(|x| x["keep"] != Value::Bool(false))
            });
            for m in &mut moves {
                if let Some(w) = by
                    .get(&js::string(&m["id"]))
                    .and_then(|x| x["why"].as_str())
                    .map(str::trim)
                    .filter(|w| !w.is_empty())
                {
                    m["why"] = json!(js::slice(w, 240));
                }
            }
            ai_used = true;
        }
    }
    // Write: accounts, changes, cards, the log.
    if !updated.is_empty() {
        records::put(db, co, "abm", "abm.ACCOUNTS", &updated, false)
            .await
            .map_err(e)?;
        queries += 1;
    }
    if !scored_out.is_empty() {
        records::put(db, co, "abm", "abm.SCORED", &scored_out, false)
            .await
            .map_err(e)?;
        queries += 1;
    }
    if !changes.is_empty() {
        let n: i64 = sqlx::query_scalar(
            "select count(*) from wh.records where company_id = $1::uuid and kind = 'abm.CHANGES'",
        )
        .bind(co)
        .fetch_one(db)
        .await
        .map_err(e)?;
        let recs: Vec<Rec> = changes
            .iter()
            .enumerate()
            .map(|(i, ch)| Rec {
                key: js::string(&ch["id"]),
                sort: -i32::try_from(n + i as i64 + 1).unwrap_or(0),
                doc: json!({ "value": ch }),
            })
            .collect();
        records::put(db, co, "abm", "abm.CHANGES", &recs, false)
            .await
            .map_err(e)?;
        queries += 2;
    }
    let mut tx = db.begin().await.map_err(e)?;
    if !moves.is_empty() {
        let rows: Vec<Value> = moves
            .iter()
            .map(|m| json!({ "id": m["id"], "agent": m["agent"], "title": m["title"], "why": m["why"], "pri": m["primary"],
                "sec": m.get("secondary").cloned().unwrap_or(Value::Null), "who": m.get("who").cloned().unwrap_or(Value::Null),
                "action": m["action"], "alt": m.get("alt").cloned().unwrap_or(Value::Null) }))
            .collect();
        sqlx::query(
            "insert into needs_attention (company_id, id, agent, grp, title, sub, primary_action, secondary_action, who, source, action, alt_action)
               select $1::uuid, x.id, x.agent, 'needs', x.title, x.why, x.pri, x.sec, x.who, 'team-review', x.action, x.alt
               from jsonb_to_recordset($2::jsonb) as x(id text, agent text, title text, why text, pri jsonb, sec jsonb, who text, action jsonb, alt jsonb)
               on conflict (company_id, id) do nothing",
        )
        .bind(co)
        .bind(gtm_areas::wh::store::stringify(&Value::Array(rows)))
        .execute(&mut *tx)
        .await
        .map_err(e)?;
        queries += 1;
    }
    sqlx::query("insert into team_reviews (company_id, at, since, changed, moves, ai, queries, note) values ($1::uuid, clock_timestamp(), $2, $3, $4, $5, $6, $7)")
        .bind(co)
        .bind(since)
        .bind(i32::try_from(touched.len()).unwrap_or(0))
        .bind(i32::try_from(moves.len()).unwrap_or(0))
        .bind(ai_used)
        .bind(i32::try_from(queries + 1).unwrap_or(0))
        .bind(format!("{} accounts · {} stage moves · {} cards", touched.len(), changes.len(), moves.len()))
        .execute(&mut *tx)
        .await
        .map_err(e)?;
    queries += 1;
    tx.commit().await.map_err(e)?;
    Ok(Review {
        changed: touched.len(),
        moves: moves.len(),
        ai: ai_used,
        queries,
        note: format!(
            "{} accounts changed · {} moved stage · {} cards",
            touched.len(),
            changes.len(),
            moves.len()
        ),
    })
}

async fn team_review_job(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let r = team_review(ctx).await?;
    Ok(Done {
        note: format!("Team review: {}", r.note),
        cost_usd: 0.0,
        provider: Some(if r.ai { "Your AI" } else { "Rules" }.into()),
        progress: json!({ "queries": r.queries, "moves": r.moves }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ask_kinds_match_the_app() {
        assert_eq!(ask_kind("write a blog post about x"), "deep");
        assert_eq!(ask_kind("how many keywords do I track?"), "quick");
        assert_eq!(
            ask_kind("why did traffic drop last month on the pricing page"),
            "everyday"
        );
    }
    #[test]
    fn points_and_stages() {
        assert_eq!(
            points_of(&json!({ "type": "Time on site", "text": "12 min on docs" })),
            10
        );
        assert_eq!(
            points_of(&json!({ "type": "Visit", "text": "Pricing page" })),
            10
        );
        assert_eq!(
            points_of(&json!({ "type": "Intent", "text": "x", "strength": "Medium" })),
            6
        );
        assert_eq!(stage_for(72.0, 2.0, "Aware"), "Sales ready");
        assert_eq!(stage_for(72.0, 1.0, "Aware"), "Aware");
        assert_eq!(stage_for(5.0, 0.0, "Won"), "Won");
    }
    #[test]
    fn last_week_is_the_monday_before() {
        // Mon 21 Dec 2026, 15:00 UTC (10:00 in New York): the week before starts Mon 14 Dec.
        let ms = chrono::DateTime::parse_from_rfc3339("2026-12-21T15:00:00Z")
            .expect("date")
            .timestamp_millis();
        assert_eq!(last_week(ms), ("2026-12-14".into(), "Dec 14".into()));
    }
}
