//! `schedule_run`: one company schedule run now (Node: `runOne` and each schedule's `run` in
//! `pipeline/schedules/engine.ts`). The tick (`tick.rs`) queues one per due schedule with `scheduled: true`; Run now
//! (`cards.rs`) queues one without. Each run is the area's own work (competitor research, rank and AI answer checks,
//! site re-read, competitor watch, ads, people, trending posts, added schedules); afterwards the row gets its outcome
//! and next time. One at a time per company and schedule (advisory lock, as Node).

use super::tick::{addable, cadence_of, clean, js_string, registry, truthy};
use super::timing::next_at;
use crate::competitors::{Comp, linkedin, search_research};
use crate::search::Search;
use crate::social::Social;
use base64::Engine as _;
use gtm_db::effects::{Act, Who};
use serde_json::{Value, json};
use sqlx::Row;

/// What a run works with.
#[derive(Clone)]
pub struct Ctx {
    pub comp: Comp,
    pub search: Search,
    pub social: Social,
    /// Node `emailReady()`: RESEND_API_KEY is set (a saved email server is checked at the run).
    pub email_ready: bool,
}

/// done | nothing | failed, and the line shown on the schedule's card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    pub status: &'static str,
    pub note: String,
}
fn ran(status: &'static str, note: impl Into<String>) -> Ran {
    Ran {
        status,
        note: note.into(),
    }
}
/// A run's `{status, note}` (the areas answer in Node's shape).
fn of(v: &Value) -> Ran {
    let status = match v["status"].as_str() {
        Some("done") => "done",
        Some("failed") => "failed",
        _ => "nothing",
    };
    ran(status, v["note"].as_str().unwrap_or(""))
}
fn notes(a: &Value, b: Option<&Value>) -> String {
    [Some(a), b]
        .into_iter()
        .flatten()
        .filter_map(|v| v["note"].as_str().filter(|n| !n.is_empty()))
        .collect::<Vec<_>>()
        .join(" · ")
}
fn done(v: Option<&Value>) -> bool {
    v.is_some_and(|v| v["status"] == "done")
}
fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// The job: `{companyId, key, userId?, scheduled?}`.
pub async fn run_job(cx: &Ctx, payload: &Value) -> Result<(), String> {
    let company = payload["companyId"].as_str().unwrap_or("");
    let key = payload["key"].as_str().unwrap_or("");
    if company.is_empty() || key.is_empty() {
        return Ok(());
    }
    let user = payload["userId"].as_str().filter(|u| !u.is_empty());
    let now = payload["scheduled"] != json!(true);
    run_one(cx, company, key, user, now)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Node `runOne`. `now`: Run now (keeps the next time already set, no retry); otherwise a scheduled run.
pub async fn run_one(
    cx: &Ctx,
    company: &str,
    key: &str,
    user: Option<&str>,
    now: bool,
) -> Result<Ran, sqlx::Error> {
    let db = &cx.comp.db;
    let row = sqlx::query(
        "select type, params, cadence, attempts, (extract(epoch from next_at) * 1000)::bigint as next_ms, cap_usd::float8 as cap_usd
           from schedules where company_id = $1 and key = $2",
    )
    .bind(company)
    .bind(key)
    .fetch_optional(db)
    .await?;
    let kind: Option<String> = row.as_ref().and_then(|r| r.get("type"));
    let params: Value = row
        .as_ref()
        .and_then(|r| r.get::<Option<Value>, _>("params"))
        .unwrap_or(Value::Null);
    // Only timed schedules run (the rule `search.triggered` runs from the rank check).
    let dflt = match &kind {
        Some(t) => addable(t).map(|(d, _)| d),
        None => registry()
            .into_iter()
            .find(|d| d.key == key)
            .map(|d| d.dflt),
    };
    let Some(dflt) = dflt else {
        return Ok(ran("nothing", ""));
    };
    let tz: Option<String> = sqlx::query_scalar("select tz from workspaces where id::text = $1")
        .bind(company)
        .fetch_optional(db)
        .await?
        .flatten();
    let tz = tz
        .filter(|t| jiff::tz::TimeZone::get(t).is_ok())
        .unwrap_or_else(|| super::timing::DEFAULT_TZ.to_owned());

    let lock = format!("schedule:{company}:{key}");
    // Released on every exit, a timeout's cancel or an early `?` included.
    let Some(mut held) = gtm_db::lock::SessionLock::try_take(db, lock).await? else {
        return Ok(ran("nothing", "Already running"));
    };
    let cap: Option<f64> = row.as_ref().and_then(|r| r.get("cap_usd"));
    let over = match cap {
        Some(c) => over_cap(db, company, key, c).await?,
        None => None,
    };
    let out = match over {
        Some(r) => Ok(r),
        None => run_def(cx, company, key, kind.as_deref(), &params, user).await,
    };
    let out = match out {
        Ok(r) => r,
        Err(e) => {
            eprintln!("schedule run {key} {company}: {e}");
            ran("failed", "That didn't work this time")
        }
    };
    let attempts: i32 = row
        .as_ref()
        .and_then(|r| r.get::<Option<i32>, _>("attempts"))
        .unwrap_or(0);
    let saved: Option<Value> = row.as_ref().and_then(|r| r.get("cadence"));
    let next_ms: Option<i64> = row.as_ref().and_then(|r| r.get("next_ms"));
    let cad = cadence_of(&dflt, saved.as_ref(), &tz);
    let t = jiff::Timestamp::now().as_millisecond();
    // Failed: one retry an hour later (scheduled runs only), then the next regular time.
    let retry = out.status == "failed" && !now && attempts < 1;
    let next = if retry {
        t + 3_600_000
    } else if now {
        next_ms.unwrap_or_else(|| next_at(&cad, t, Some(t)))
    } else {
        next_at(&cad, t, Some(t))
    };
    let at = jiff::Timestamp::from_millisecond(next)
        .map(|x| x.to_string())
        .unwrap_or_default();
    let saved = sqlx::query(
        "update schedules set last_at = now(), last_status = $3, last_note = $4, attempts = $5, next_at = $6::timestamptz,
                updated_at = now() where company_id = $1 and key = $2",
    )
    .bind(company)
    .bind(key)
    .bind(out.status)
    .bind(out.note.chars().take(300).collect::<String>())
    .bind(if retry { attempts + 1 } else { 0 })
    .bind(at)
    .execute(held.conn())
    .await;
    held.release().await;
    saved?;
    Ok(out)
}

/// A paid weekly check with a monthly cap (turned on from a card; with a
/// cap): this month's charges for it plus one more run over the cap → it waits for next month.
pub async fn over_cap(
    db: &sqlx::PgPool,
    company: &str,
    key: &str,
    cap: f64,
) -> Result<Option<Ran>, sqlx::Error> {
    let Some(action) = super::cards::action_key_of(key) else {
        return Ok(None);
    };
    let spent: f64 = sqlx::query_scalar(&format!(
        "select coalesce(sum(case when status = 'settled' then coalesce(usd_cost, 0) else credits * 0.01 end), 0)::float8 from ledger
          where company_id::text = $1 and action_key = $2 and why = 'weekly' and {}",
        gtm_engine::budgets::THIS_MONTH_SQL
    ))
    .bind(company)
    .bind(action)
    .fetch_one(db)
    .await?;
    let next = super::cards::run_usd(db, company, key).await;
    Ok((spent + next > cap + 1e-9).then(|| {
        ran(
            "nothing",
            format!("Waiting for next month: this month's cap of ${cap:.2} is reached"),
        )
    }))
}

/// Node: `write reads` after a LinkedIn read runs in the background (`void writeReads(...)`).
fn reads_after(c: &Comp, company: &str, user: Option<&str>) {
    let (c, company, user) = (c.clone(), company.to_owned(), user.map(str::to_owned));
    tokio::spawn(gtm_engine::spend::carry(async move {
        linkedin::write_reads(&c, &company, user.as_deref()).await
    }));
}

fn research(
    why: &str,
    user: Option<&str>,
    force: bool,
    only_new: bool,
) -> search_research::ResearchOpts {
    search_research::ResearchOpts {
        why: why.into(),
        user_id: user.map(str::to_owned),
        domains: None,
        markets: None,
        force,
        only_new,
    }
}
fn li(why: &str, user: Option<&str>, force: bool, only_new: bool) -> linkedin::LiOpts {
    linkedin::LiOpts {
        why: why.into(),
        user_id: user.map(str::to_owned),
        force,
        only_new,
        domains: None,
    }
}

/// Each schedule's own run. An error is a failed run (Node: a throw inside `d.run`).
async fn run_def(
    cx: &Ctx,
    company: &str,
    key: &str,
    kind: Option<&str>,
    p: &Value,
    user: Option<&str>,
) -> Result<Ran, String> {
    let c = &cx.comp;
    if let Some(kind) = kind {
        return run_added(cx, company, key, kind, p, user).await;
    }
    Ok(match key {
        "search.competitor_refresh" => {
            let a = search_research::run_competitor_research(
                c,
                company,
                research("monthly", user, true, false),
            )
            .await?;
            let b = linkedin::run_linkedin_research(c, company, li("monthly", user, true, false))
                .await
                .ok();
            reads_after(c, company, user);
            let status = if done(Some(&a)) || done(b.as_ref()) {
                "done"
            } else if a["status"] == "failed" {
                "failed"
            } else {
                "nothing"
            };
            ran(status, notes(&a, b.as_ref()))
        }
        "search.new_fill" => {
            let a = search_research::run_competitor_research(
                c,
                company,
                research("setup", user, false, true),
            )
            .await?;
            let b = linkedin::run_linkedin_research(c, company, li("setup", user, false, true))
                .await
                .ok();
            let any = done(Some(&a)) || done(b.as_ref());
            if any {
                reads_after(c, company, user);
            }
            let n = notes(&a, b.as_ref());
            ran(
                if any { "done" } else { "nothing" },
                if n.is_empty() {
                    "Nothing new".into()
                } else {
                    n
                },
            )
        }
        "search.page_check" => {
            let (n, changed) =
                crate::search::page_check::check_published(&cx.search, company).await;
            if n == 0 {
                ran("nothing", "Nothing published yet")
            } else {
                ran(
                    "done",
                    format!(
                        "{} checked{}",
                        plural(n, "page"),
                        if changed > 0 {
                            format!(" · {changed} changed")
                        } else {
                            " · all as published".into()
                        }
                    ),
                )
            }
        }
        "search.rank_check" | "search.ai_check" => {
            let ranks = key == "search.rank_check";
            let r = crate::search::weekly::run_weekly(
                &cx.search,
                if ranks { "ranks" } else { "ai" },
                Some(company),
                user,
                None,
            )
            .await
            .map_err(|e| e.to_string())?;
            match r.first() {
                None => ran("nothing", "Nothing to check"),
                Some(r) => ran(
                    match r.status {
                        "done" => "done",
                        "failed" => "failed",
                        _ => "nothing",
                    },
                    if let Some(why) = &r.error {
                        why.clone()
                    } else {
                        let did = if ranks {
                            format!("{} checked", plural(r.written, "keyword"))
                        } else {
                            format!("{} answers read", r.written)
                        };
                        if r.waiting > 0 {
                            format!(
                                "{did} · {} more wait for your yes in Schedules",
                                plural(r.waiting, if ranks { "keyword" } else { "question" })
                            )
                        } else {
                            did
                        }
                    },
                ),
            }
        }
        "workspace.site_reread" => {
            let doc = cx.search.doc(company).await.map_err(|e| e.to_string())?;
            let site = &doc["context"]["site"];
            if !truthy(site) {
                return Ok(ran("nothing", ""));
            }
            let s = js_string(site);
            let s = s
                .strip_prefix("https://")
                .or_else(|| s.strip_prefix("http://"))
                .unwrap_or(&s);
            let s = s.strip_prefix("www.").unwrap_or(s);
            let host = s.split('/').next().unwrap_or("");
            let ch = crate::site::reader::reread_changed_pages(c, company, host).await;
            ran(
                "done",
                if ch.is_some() {
                    "Changes found on your site"
                } else {
                    "No changes"
                },
            )
        }
        "competitors.watch_daily" => {
            of(&crate::competitors::watch::run_watch(c, company, user, false, None).await?)
        }
        "competitors.people_posts" => {
            of(&crate::competitors::people::run_people(c, company, user).await?)
        }
        "social.trending" => {
            let r =
                crate::social::trending::run_trending(&cx.social, company, user, None, "scheduled")
                    .await?;
            // Comment today picks from the fresh posts with the AI (no data cost); it skips itself under 3 posts.
            if r.status == "done"
                && let Some(u) = user
            {
                let _ = crate::social::comments::make_picks(&cx.social, company, u).await;
            }
            ran(r.status, r.note)
        }
        k => match k.strip_prefix("competitors.ads_") {
            Some(p) => of(&crate::competitors::ads::run_ads(c, company, p, user, true).await?),
            None => ran("nothing", ""),
        },
    })
}

/// Schedules a company added itself (Node: `ADDABLE`).
async fn run_added(
    cx: &Ctx,
    company: &str,
    key: &str,
    kind: &str,
    p: &Value,
    user: Option<&str>,
) -> Result<Ran, String> {
    let c = &cx.comp;
    let s = &cx.search;
    Ok(match kind {
        "search.watch_competitor" => {
            let domain = js_string(&p["domain"]);
            let mut o = research("scheduled", user, true, false);
            o.domains = Some(vec![domain.clone()]);
            o.markets = Some(vec![js_string(&p["market"])]);
            let a = search_research::run_competitor_research(c, company, o).await?;
            let mut l = li("scheduled", user, true, false);
            l.domains = Some(vec![domain]);
            let b = linkedin::run_linkedin_research(c, company, l).await.ok();
            ran(
                if done(Some(&a)) || done(b.as_ref()) {
                    "done"
                } else {
                    "failed"
                },
                notes(&a, b.as_ref()),
            )
        }
        "search.rank_market" => {
            let Some(mut plan) = crate::search::weekly::plan_for(s, company)
                .await
                .map_err(|e| e.to_string())?
            else {
                return Ok(ran("nothing", ""));
            };
            let market = js_string(&p["market"]);
            plan.market = crate::search::tracking::TMarket {
                country: market.clone(),
                // The country's own main language: people there search in it.
                language: None,
                location: None,
            };
            let mk = crate::search::tracking::market_of(&plan.market)?;
            plan.ask = None;
            plan.market_key = format!("{}-{}", mk.gl, mk.hl);
            let kws = clean(&p["keywords"], 100);
            if !kws.is_empty() {
                plan.keywords = kws;
            }
            let week = crate::search::weekly::week_of(chrono::Utc::now());
            let r = crate::search::weekly::run_ranks(s, &plan, user, &week)
                .await
                .map_err(|e| e.to_string())?;
            ran(
                if r.status == "busy" {
                    "nothing"
                } else {
                    r.status
                },
                format!("{} checked in {market}", plural(r.written, "keyword")),
            )
        }
        "search.ai_questions" => {
            let Some(mut plan) = crate::search::weekly::plan_for(s, company)
                .await
                .map_err(|e| e.to_string())?
            else {
                return Ok(ran("nothing", ""));
            };
            plan.prompts = clean(&p["questions"], 25)
                .into_iter()
                .map(|text| {
                    let id =
                        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(text.as_bytes());
                    (format!("q_{}", &id[..id.len().min(16)]), text)
                })
                .collect();
            let week = crate::search::weekly::week_of(chrono::Utc::now());
            let r = crate::search::weekly::run_ai(s, &plan, user, &week)
                .await
                .map_err(|e| e.to_string())?;
            ran(
                if r.status == "busy" {
                    "nothing"
                } else {
                    r.status
                },
                format!("{} answers read", r.written),
            )
        }
        "social.linkedin_read" => {
            let r = linkedin::run_linkedin_research(c, company, li("scheduled", user, true, false))
                .await?;
            if done(Some(&r)) {
                reads_after(c, company, user);
            }
            ran(
                if done(Some(&r)) { "done" } else { "failed" },
                r["note"].as_str().unwrap_or(""),
            )
        }
        "workspace.cmo_email" => cmo_email(cx, company, key, p, user).await?,
        _ => ran("nothing", ""),
    })
}

/// The month's CMO review, written on the server's AI and emailed to the chosen people.
async fn cmo_email(
    cx: &Ctx,
    company: &str,
    key: &str,
    p: &Value,
    user: Option<&str>,
) -> Result<Ran, String> {
    let ask = crate::ask::Ask {
        comp: cx.comp.clone(),
        writer: crate::ask::Writer::Server(Box::new(cx.search.clone())),
    };
    let read = ask
        .write_read(crate::ask::Agent::Cmo, company, user.unwrap_or("system"))
        .await
        .map_err(|e| e.message())?;
    // Never email a review written before there was anything to review (an old one is kept when there isn't).
    if read["numbers"]["ready"] != json!(true) {
        return Ok(ran(
            "nothing",
            "Nothing has gone out yet · no review to send",
        ));
    }
    let ai = &read["ai"];
    if ai.is_null() {
        return Ok(ran(
            "failed",
            "The review couldn't be written (is your AI connected in Settings › Your AI?)",
        ));
    }
    let doc = cx.search.doc(company).await.map_err(|e| e.to_string())?;
    let name = match &doc["context"]["company"] {
        Value::Null => "Your company".to_owned(),
        v => js_string(v),
    };
    let text = cmo_text(&name, ai);
    let to = clean(&p["recipients"], 20);
    if !(cx.email_ready || crate::b::mail::email_ready(&cx.search.db).await) {
        return Ok(ran("failed", "Email isn't set up yet"));
    }
    // One email per run: the run before this one is its revision, so a run repeated after the app stopped finds the
    // email sent. The review is written anew each time, so its words can't tell two tries apart.
    let before: Option<chrono::DateTime<chrono::Utc>> =
        sqlx::query_scalar("select last_at from schedules where company_id = $1 and key = $2")
            .bind(company)
            .bind(key)
            .fetch_optional(&cx.search.db)
            .await
            .map_err(|e| e.to_string())?
            .flatten();
    let once = crate::b::mail::Once {
        company,
        kind: "email.cmo",
        target: key,
        rev: &before.map_or_else(|| "first".to_owned(), |t| t.to_rfc3339()),
        who: Who::rule(&format!("schedule:{key}")),
    };
    let sent = crate::b::mail::send_once(
        &cx.search.db,
        &once,
        &to,
        &format!("{name}: this month's marketing review"),
        &text,
    )
    .await
    .map_err(|e| e.to_string())?;
    Ok(match &sent {
        a if a.out().is_some() => ran("done", format!("Sent to {}", to.len())),
        // Not "failed": that would write and try it again in an hour. Work asks a person to look.
        Act::Uncertain(_) => ran("nothing", sent.why()),
        _ => ran("failed", "Couldn't send"),
    })
}

fn cmo_text(name: &str, ai: &Value) -> String {
    let arr = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let s = |v: &Value| js_string(v);
    let mut lines = vec![
        format!("{name} · this month"),
        String::new(),
        "Where to put effort:".into(),
    ];
    for (i, e) in arr(&ai["effort"]).iter().enumerate() {
        lines.push(format!("{}. {} — {}", i + 1, s(&e["title"]), s(&e["why"])));
    }
    lines.push(String::new());
    lines.push(format!("One bet, every channel: {}", s(&ai["bet"]["name"])));
    for l in arr(&ai["bet"]["lanes"]) {
        lines.push(format!("- {}: {}", s(&l["agent"]), s(&l["move"])));
    }
    lines.push(String::new());
    for a in arr(&ai["byAgent"]) {
        lines.push(format!(
            "{}: working: {} · not working: {} · next: {}",
            s(&a["agent"]),
            s(&a["working"]),
            s(&a["notWorking"]),
            s(&a["next"])
        ));
    }
    lines.push(if truthy(&ai["notNow"]) {
        format!("\nNot now: {}", s(&ai["notNow"]))
    } else {
        String::new()
    });
    lines.push(String::new());
    let app = std::env::var("APP_URL").unwrap_or_else(|_| "http://localhost:3300".into());
    lines.push(format!("Open Ask CMO: {}/cmo", app.trim_end_matches('/')));
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cmo_text_matches_node() {
        let ai = json!({
            "effort": [{"title": "Pricing page", "why": "most visits"}],
            "bet": {"name": "Compliance", "lanes": [{"agent": "Search", "move": "write the guide"}]},
            "byAgent": [{"agent": "Social", "working": "posts", "notWorking": "ads", "next": "carousels"}],
            "notNow": "TikTok"
        });
        let t = cmo_text("Acme", &ai);
        assert!(t.starts_with("Acme · this month\n\nWhere to put effort:\n1. Pricing page — most visits\n\nOne bet, every channel: Compliance\n- Search: write the guide\n\nSocial: working: posts · not working: ads · next: carousels\n\nNot now: TikTok\n\nOpen Ask CMO: "));
        assert!(t.ends_with("/cmo"));
    }

    #[test]
    fn outcomes_read_like_node() {
        assert_eq!(
            of(&json!({"status": "done", "note": "3 new"})),
            ran("done", "3 new")
        );
        assert_eq!(of(&json!({"status": "busy"})), ran("nothing", ""));
        assert_eq!(
            notes(&json!({"note": "a"}), Some(&json!({"note": ""}))),
            "a"
        );
        assert_eq!(
            notes(&json!({"note": "a"}), Some(&json!({"note": "b"}))),
            "a · b"
        );
        assert_eq!(plural(1, "keyword"), "1 keyword");
        assert_eq!(plural(2, "keyword"), "2 keywords");
    }
}
