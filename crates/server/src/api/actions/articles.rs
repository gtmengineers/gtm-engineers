//! Articles asked for in chat (`search.write`): the brief, the draft, the review and the publishing, all on the
//! editor's own page (`gtm_areas::b::search_act::article`). The chat used to keep its articles as plan items of their
//! own, which the editor never opened and whose Work card did nothing.
//!
//!   search.write (write) → search.brief → search.draft → Work: Approve or Open → the page's Publish
//!
//! Every write goes through `search_act::with_state`, the one writer of the workspace, so a person editing any page
//! while this runs loses nothing.
use super::runner::{Done, JobCtx};
use super::search_act::with_state;
use super::search_jobs::{Reads, reads};
use super::{AErr, AR, Cx, bad, g, sv};
use crate::api::Api;
use gtm_areas::b::ai::{self, Ask};
use gtm_areas::b::jobs::{Opts, enqueue};
use gtm_areas::b::search as sd;
use gtm_areas::b::search_act::{self as engine, article};
use gtm_areas::toolkit::js;
use serde_json::{Value, json};

type E = String;
fn say(x: AErr) -> E {
    match x {
        AErr::Bad(m) | AErr::Other(m) => m,
        AErr::Session(_) => "Sign in again".into(),
    }
}

/// Change the workspace; what `f` came to comes back. An `Err` from `f` changes nothing.
pub(crate) async fn edit<R: Send>(
    api: &Api,
    company: &str,
    f: impl FnOnce(&mut engine::Cx, &mut Value) -> Result<R, String> + Send,
) -> Result<R, AErr> {
    let mut out: Option<Result<R, String>> = None;
    let kept = with_state(api, company, None, false, |e, s| match f(e, s) {
        Ok(r) => {
            out = Some(Ok(r));
            Ok(Value::Null)
        }
        Err(m) => {
            out = Some(Err(m.clone()));
            Err(engine::Crash(m))
        }
    })
    .await;
    match (out, kept) {
        (Some(Err(m)), _) => Err(bad(m)),
        (_, Err(x)) => Err(x),
        (Some(Ok(r)), Ok(_)) => Ok(r),
        (None, Ok(_)) => Err(AErr::Other("nothing ran".into())),
    }
}
fn at(s: &Value, id: &str) -> Option<usize> {
    s["pages"]
        .as_array()?
        .iter()
        .position(|p| p["id"].as_str() == Some(id) && p["state"] != "stopped")
}
const GONE: &str = "No such page in the plan";

/// The company's articles as the plan board has them (removed ones left out).
pub(crate) async fn pages(db: &gtm_db::PgPool, company: &str) -> Result<Vec<Value>, AErr> {
    let s = sd::with_articles(db, company).await?;
    Ok(s["pages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["state"] != "stopped")
        .cloned()
        .collect())
}
pub(crate) async fn page(
    db: &gtm_db::PgPool,
    company: &str,
    id: &str,
) -> Result<Option<Value>, AErr> {
    Ok(pages(db, company)
        .await?
        .into_iter()
        .find(|p| p["id"].as_str() == Some(id)))
}

// ---- the step (`search.write`) ------------------------------------------------------------------------------------

/// A page's next step: plan it (review 1), write it (brief, then the draft), approve the draft (review 2), publish.
pub(crate) async fn write(cx: &Cx<'_>, b: &Value) -> AR {
    let (db, co) = (cx.db(), cx.co());
    let id = sv(g(b, "id"));
    let step = sv(g(b, "step"));
    // Written already, and the person asked for it again: a new version for review, the ones it has kept.
    let again = g(b, "again") == &json!(true);
    let need = article::stages_for(&step, again).ok_or_else(|| bad("No such step"))?;
    let ok = |p: &Value| -> Result<(), String> {
        if need.contains(&article::stage(p)) {
            return Ok(());
        }
        Err(match step.as_str() {
            "write" if article::stage(p) == "Idea" => "Plan it first",
            "write" => "It's already written: ask for an update of it",
            "approve" => "There's no draft to approve yet",
            "publish" => "Approve the draft first",
            _ => "It's already planned",
        }
        .into())
    };
    match step.as_str() {
        "plan" => {
            edit(cx.api, co, |_, s| {
                let i = at(s, &id).ok_or(GONE)?;
                ok(&s["pages"][i])?;
                s["pages"][i]["state"] = json!("queued");
                Ok(())
            })
            .await?;
            Ok(json!({ "ok": true, "stage": "Planned" }))
        }
        "approve" => {
            let who = cx.who();
            let p = edit(cx.api, co, |e, s| {
                let i = at(s, &id).ok_or(GONE)?;
                ok(&s["pages"][i])?;
                article::approve(e, s, i, &who)
                    .map_err(|why| format!("{why}. Open it to put that right, then approve"))?;
                Ok(s["pages"][i].clone())
            })
            .await?;
            super::work::put_need_db(db, co, &publish_card(&p)).await?;
            Ok(json!({ "ok": true, "stage": "Approved", "open": format!("page:{id}") }))
        }
        // The page sends itself to the site (its text is put together where it's open), so this brings the person there.
        "publish" => {
            let p = page(db, co, &id).await?.ok_or_else(|| bad(GONE))?;
            ok(&p).map_err(bad)?;
            super::work::put_need_db(db, co, &publish_card(&p)).await?;
            Ok(
                json!({ "ok": true, "stage": "Approved", "open": format!("page:{id}"), "link": link(&id),
                "note": "Approved. Open it and press Publish: it goes out from its page" }),
            )
        }
        _ => {
            let about = js::trim(&sv(g(b, "about"))).to_owned();
            // The job that has it already (asked twice, two windows): that one, never a second paid run.
            let had = edit(cx.api, co, |e, s| {
                let i = at(s, &id).ok_or(GONE)?;
                ok(&s["pages"][i])?;
                let p = &s["pages"][i];
                if article::under_way(p) && p["byJob"].is_null() {
                    return Ok(None);
                }
                let job = sv(&p["byJob"]["id"]);
                article::take(e, s, i, "", again, &about);
                Ok(Some(job))
            })
            .await?;
            let Some(had) = had else {
                return Ok(
                    json!({ "ok": true, "stage": "Writing", "note": "It's being written now: nothing new was started or charged" }),
                );
            };
            let kind: Option<String> = sqlx::query_scalar(
                "select kind from jobs where company_id = $1::uuid and id::text = $2 and state in ('queued', 'running')",
            )
            .bind(co)
            .bind(&had)
            .fetch_optional(db)
            .await?;
            let kind = kind.unwrap_or_else(|| "search.brief".into());
            let queued = enqueue(
                db,
                co,
                &kind,
                &json!({ "id": id }),
                Opts {
                    user_id: cx.user_id(),
                    ..Default::default()
                },
            )
            .await;
            let jid = match queued {
                Ok((jid, _)) => jid,
                Err(x) => {
                    let _ = edit(cx.api, co, |e, s| {
                        if let Some(i) = at(s, &id)
                            && s["pages"][i]["byJob"]["id"] == ""
                        {
                            article::release(
                                e,
                                s,
                                i,
                                "It couldn't be started. Try again in a minute",
                            );
                        }
                        Ok(())
                    })
                    .await;
                    return Err(x.into());
                }
            };
            hand_to(cx.api, co, &id, "", &jid).await?;
            Ok(json!({ "ok": true, "stage": "Brief", "jobId": jid }))
        }
    }
}

/// The page is `to`'s now, when it was still `from`'s (a job that already started took it itself).
async fn hand_to(api: &Api, co: &str, id: &str, from: &str, to: &str) -> Result<(), AErr> {
    edit(api, co, |e, s| {
        if let Some(i) = at(s, id)
            && s["pages"][i]["byJob"]["id"].as_str() == Some(from)
        {
            article::take(e, s, i, to, false, "");
        }
        Ok(())
    })
    .await
}

// ---- its Work cards -----------------------------------------------------------------------------------------------

fn link(id: &str) -> String {
    format!("/agent/search?open=page:{id}")
}
/// "Review the draft: …": Approve here, or Open it. One that has something to fix first only opens.
fn review_card(p: &Value) -> Value {
    let id = js::string(&p["id"]);
    let words = p["versions"]
        .as_array()
        .and_then(|v| v.last())
        .and_then(|v| v["blocks"].as_array())
        .map_or(0, |b| article::words_of(b));
    let open = format!("page:{id}");
    let mut c = json!({ "id": format!("review:{id}"), "agent": "search", "grp": "needs",
        "title": format!("Review the draft: {}", article::title_of(p)), "source": format!("plan:{id}") });
    if let Some(why) = article::blocked(p) {
        c["sub"] = json!(format!("{words} words · {why}"));
        c["primary"] = json!({ "label": "Open", "open": open });
    } else {
        c["sub"] = json!(format!("{words} words · ready for you"));
        c["primary"] = json!({ "label": "Approve" });
        c["action"] = approve_action(&id);
        c["secondary"] = json!({ "label": "Open", "open": open });
    }
    c
}
/// What a review card's Approve runs (cards made before 27 Dec don't carry it: `work::decide_work` asks here).
pub(crate) fn approve_action(id: &str) -> Value {
    json!({ "kind": "action", "name": "search.write", "body": { "id": id, "step": "approve" }, "say": "Approved: publish it next" })
}
fn publish_card(p: &Value) -> Value {
    let id = js::string(&p["id"]);
    json!({ "id": format!("publish:{id}"), "agent": "search", "grp": "needs", "title": format!("Publish: {}", article::title_of(p)),
        "sub": "Approved · choose where it goes", "primary": { "label": "Publish", "open": format!("page:{id}") }, "source": format!("plan:{id}") })
}

/// What the cards say, per page: they're looked at again only when this changed.
pub(crate) fn card_facts(s: &Value) -> Vec<Value> {
    s["pages"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            let why = (p["state"] == "review")
                .then(|| article::blocked(p))
                .flatten();
            json!([p["id"], p["state"], why, article::title_of(p)])
        })
        .collect()
}
/// The open cards follow their pages: approved, sent back, edited or removed in the editor, the card says so or goes.
pub(crate) async fn sync_cards(
    db: &gtm_db::PgPool,
    company: &str,
    s: &Value,
) -> Result<(), sqlx::Error> {
    let open: Vec<String> = sqlx::query_scalar(
        "select id from needs_attention where company_id = $1::uuid and agent = 'search' and (id like 'review:%' or id like 'publish:%') and grp <> 'done'",
    )
    .bind(company)
    .fetch_all(db)
    .await?;
    for card in open {
        let Some((what, id)) = card.split_once(':') else {
            continue;
        };
        let p = s["pages"]
            .as_array()
            .and_then(|l| l.iter().find(|p| p["id"].as_str() == Some(id)));
        let stage = p.map_or("Removed", article::stage);
        let said = match (what, stage, p) {
            ("review", "Your turn", Some(p)) => {
                super::work::put_need_db(db, company, &review_card(p)).await?;
                continue;
            }
            ("publish", "Approved", Some(p)) if p["state"] == "approved" => continue,
            (_, "Approved", Some(p)) if p["state"] == "pr" => "Pull request opened",
            (_, "Approved", _) => "Approved",
            (_, "Published", _) => "Published",
            (_, "Your turn", _) => "Back in review",
            (_, "Removed", _) => "Removed",
            _ => "Being written again",
        };
        super::work::resolve_need(db, company, &card, said).await?;
    }
    Ok(())
}

/// Articles the chat kept the old way, moved into the workspace for good (every minute; nothing to do after the first).
/// The screens already show them as pages before this ran.
pub async fn adopt(api: &Api) -> Result<usize, String> {
    let rows: Vec<String> = sqlx::query_scalar(
        "select distinct company_id::text from wh.records where kind = 'plan' and not (doc ? 'moved')",
    )
    .fetch_all(&api.db)
    .await
    .map_err(|e| e.to_string())?;
    let mut n = 0;
    for co in rows {
        let keys: Vec<String> = sqlx::query_scalar(
            "select key from wh.records where company_id = $1::uuid and kind = 'plan' and not (doc ? 'moved')",
        )
        .bind(&co)
        .fetch_all(&api.db)
        .await
        .map_err(|e| e.to_string())?;
        // `with_state` brings them in; their cards get working buttons.
        let doc = edit(api, &co, |_, s| Ok(s.clone())).await.map_err(say)?;
        sync_cards(&api.db, &co, &doc)
            .await
            .map_err(|e| e.to_string())?;
        sqlx::query("update wh.records set doc = doc || '{\"moved\": true}'::jsonb where company_id = $1::uuid and kind = 'plan' and key = any($2)")
            .bind(&co)
            .bind(&keys)
            .execute(&api.db)
            .await
            .map_err(|e| e.to_string())?;
        n += keys.len();
    }
    Ok(n)
}

/// Pages whose job ended without giving them back (stopped by the person, the app quit): what they were before.
pub(crate) async fn give_back(api: &Api, company: &str, s: &Value) -> Result<(), AErr> {
    let now = chrono::Utc::now().timestamp_millis();
    let ids: Vec<String> = s["pages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| !p["byJob"].is_null())
        // Just asked for: its job is being queued.
        .filter(|p| {
            p["byJob"]["id"] != "" || now - p["byJob"]["at"].as_i64().unwrap_or(0) > 120_000
        })
        .map(|p| js::string(&p["byJob"]["id"]))
        .collect();
    if ids.is_empty() {
        return Ok(());
    }
    let live: Vec<String> = sqlx::query_scalar(
        "select id::text from jobs where company_id = $1::uuid and id::text = any($2) and state in ('queued', 'running')",
    )
    .bind(company)
    .bind(&ids)
    .fetch_all(&api.db)
    .await?;
    let dead: Vec<String> = ids.into_iter().filter(|i| !live.contains(i)).collect();
    if dead.is_empty() {
        return Ok(());
    }
    edit(api, company, |e, s| {
        let n = s["pages"].as_array().map_or(0, Vec::len);
        for i in 0..n {
            let b = &s["pages"][i]["byJob"];
            if !b.is_null() && dead.contains(&js::string(&b["id"])) {
                article::release(
                    e,
                    s,
                    i,
                    "It stopped before the draft was done. Start it again",
                );
            }
        }
        Ok(())
    })
    .await
}

// ---- the jobs -----------------------------------------------------------------------------------------------------

/// The page this job writes, taken by it, with the workspace it's in.
async fn claim(ctx: &JobCtx<'_>, state: &str) -> Result<(Value, Value), E> {
    let id = js::string(&ctx.input["id"]);
    edit(ctx.api, &ctx.company, |e, s| {
        let i = at(s, &id).ok_or(GONE)?;
        let written = s["pages"][i]["versions"]
            .as_array()
            .is_some_and(|v| !v.is_empty());
        article::take(e, s, i, &ctx.id, written, "");
        s["pages"][i]["state"] = json!(state);
        Ok((s["pages"][i].clone(), s.clone()))
    })
    .await
    .map_err(say)
}
/// The job stopped: the page goes back to what it was, and says why.
async fn failed(ctx: &JobCtx<'_>, why: &str) {
    let id = js::string(&ctx.input["id"]);
    let _ = edit(ctx.api, &ctx.company, |e, s| {
        if let Some(i) = at(s, &id)
            && s["pages"][i]["byJob"]["id"].as_str() == Some(&ctx.id)
        {
            article::release(e, s, i, why);
        }
        Ok(())
    })
    .await;
}
async fn ask(ctx: &JobCtx<'_>, o: Ask<'_>) -> Result<ai::Answer, E> {
    // The company's "Write in" language (and its formality) on every Search draft.
    let sys =
        gtm_areas::b::write_in::with_line(&ctx.api.db, &ctx.company, o.system.unwrap_or("")).await;
    let o = Ask {
        system: Some(sys.as_str()),
        ..o
    };
    ai::ask(&ctx.api.db, &ctx.company, ctx.user.as_deref(), o)
        .await
        .map_err(|x| match x {
            gtm_areas::b::Error::Bad(m) | gtm_areas::b::Error::Other(m) => m,
            x => x.to_string(),
        })
}
/// What the person said they want in the page, for its brief and its draft.
fn wanted(p: &Value) -> String {
    [&p["byJob"]["about"], &p["instructions"]]
        .into_iter()
        .filter_map(Value::as_str)
        .find(|a| !a.is_empty())
        .map(|a| format!("\n\nWhat the person asked for: {a}"))
        .unwrap_or_default()
}
fn who(recorded: bool) -> Option<String> {
    Some(
        if recorded {
            "Recorded answers"
        } else {
            "Your AI"
        }
        .into(),
    )
}

pub(crate) async fn brief(ctx: &JobCtx<'_>) -> Result<Done, E> {
    // "Try again" on an old stop, when the page got written since and nobody asked for an update: never paid again.
    let id = js::string(&ctx.input["id"]);
    if let Some(p) = page(&ctx.api.db, &ctx.company, &id).await.map_err(say)?
        && p["byJob"].is_null()
        && p["askedFor"].is_null()
        && ["Your turn", "Approved", "Published"].contains(&article::stage(&p))
    {
        let title = article::title_of(&p);
        return Ok(Done {
            note: format!("“{title}” is already written: nothing was charged"),
            cost_usd: 0.,
            provider: None,
            progress: json!({ "chatLine": format!("“{title}” is already written. [Open it]({})", link(&id)) }),
        });
    }
    let (p, s) = claim(ctx, "researching").await?;
    match brief_of(ctx, p, s).await {
        Ok(d) => Ok(d),
        Err(m) => {
            failed(ctx, &m).await;
            Err(m)
        }
    }
}

/// The top 10 read as the editor reads them (what the draft is scored against), kept on the page as soon as it's paid.
async fn research(ctx: &JobCtx<'_>, p: &Value, s: &Value) -> Result<(Value, f64), E> {
    // This ask already read them (tried again after the brief failed).
    let now = chrono::Utc::now().timestamp_millis();
    if p["researchFor"]
        .as_i64()
        .is_some_and(|t| now - t < 86_400_000)
        && p["research"].is_object()
    {
        return Ok((p["research"].clone(), 0.));
    }
    let data = gtm_areas::outbound::providers_from_env();
    let live = gtm_areas::outbound::wf::app_live();
    let (got, usd) = match reads(&ctx.api.db, data.as_ref(), &ctx.company, live).await? {
        Reads::Recorded => {
            let (items, _) =
                sd::serp(js::string(&p["keyword"]).as_str()).map_err(|x| x.to_string())?;
            (
                json!({ "research": article::recorded_research(p, &items) }),
                0.,
            )
        }
        Reads::Live(_) => {
            let mut search = ctx.api.search.clone();
            search.data = data.clone();
            let user = ctx.user.clone().unwrap_or_default();
            let who = gtm_areas::search::Ctx::new(&ctx.company, &user);
            gtm_areas::search::jobs::run_here(
                &search,
                &who,
                "research",
                &js::string(&p["id"]),
                &article::research_input(s, p),
            )
            .await?
        }
    };
    let id = js::string(&p["id"]);
    let r = edit(ctx.api, &ctx.company, |e, s| {
        let i = at(s, &id).ok_or("The page was removed, so it wasn't written")?;
        article::add_research(e, s, i, &got, usd);
        Ok(s["pages"][i]["research"].clone())
    })
    .await
    .map_err(say)?;
    Ok((r, usd))
}

async fn brief_of(ctx: &JobCtx<'_>, mut p: Value, s: Value) -> Result<Done, E> {
    let id = js::string(&p["id"]);
    let (title, kw) = (article::title_of(&p), js::string(&p["keyword"]));
    let (r, usd) = research(ctx, &p, &s).await?;
    p["research"] = r;
    let top: Vec<String> = p["research"]["serp"]
        .as_array()
        .into_iter()
        .flatten()
        .take(5)
        .map(|x| {
            format!(
                "{}. {} — {}",
                js::tpl(&x["pos"]),
                gtm_areas::search::quality::host_of(&js::string(&x["url"])),
                js::tpl(&x["title"])
            )
        })
        .collect();
    let site = gtm_areas::b::site_pages::for_writing(&ctx.api.db, &ctx.company).await;
    let prompt = format!(
        "Write a brief for \"{title}\" (keyword: {kw}). Top results: {}{}{site}{}",
        top.join("; "),
        article::material(&s, &p),
        wanted(&p)
    );
    let b = ask(
        ctx,
        Ask {
            system: Some("You write SEO briefs for B2B marketers."),
            prompt: &prompt,
            fixture: Some(("brief", vec![("kw", kw), ("title", title.clone())])),
            ..Default::default()
        },
    )
    .await?;
    edit(ctx.api, &ctx.company, |_, s| {
        let i = at(s, &id).ok_or("The page was removed, so it wasn't written")?;
        s["pages"][i]["briefText"] = json!(b.text);
        s["pages"][i]["state"] = json!("writing");
        Ok(())
    })
    .await
    .map_err(say)?;
    // The chat that asked hears the draft's end too (`post_back`), not only the brief's.
    let mut input = json!({ "id": id });
    if let Some(a) = [&ctx.input["askJob"], &ctx.input["tellAsk"]]
        .into_iter()
        .find(|v| v.is_string())
    {
        input["tellAsk"] = a.clone();
    }
    let (draft, _) = enqueue(
        &ctx.api.db,
        &ctx.company,
        "search.draft",
        // Queued inside this brief's run, so the work graph keeps the draft as the brief's child,
        // also when the same draft is already going: whoever waits on this brief waits on that draft.
        &input,
        Opts {
            why: Some("event"),
            ..Default::default()
        },
    )
    .await
    .map_err(|x| x.to_string())?;
    hand_to(ctx.api, &ctx.company, &id, &ctx.id, &draft)
        .await
        .map_err(say)?;
    Ok(Done {
        note: format!("Brief for “{title}”"),
        cost_usd: usd,
        provider: who(b.recorded),
        progress: json!({ "chatLine": format!("The brief for “{title}” is ready. The draft is being written; it comes back here for your review.") }),
    })
}

pub(crate) async fn draft(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let (p, s) = claim(ctx, "writing").await?;
    match draft_of(ctx, p, s).await {
        Ok(d) => Ok(d),
        Err(m) => {
            failed(ctx, &m).await;
            Err(m)
        }
    }
}

async fn draft_of(ctx: &JobCtx<'_>, p: Value, s: Value) -> Result<Done, E> {
    let id = js::string(&p["id"]);
    let (title, kw) = (article::title_of(&p), js::string(&p["keyword"]));
    let brief = p["briefText"].as_str().unwrap_or("");
    let own = gtm_areas::b::site_pages::for_writing(&ctx.api.db, &ctx.company).await;
    let rest = format!(
        "{brief}{}{own}{}\n\nThe text goes to readers as it is: no notes to the editor and no gaps to fill in. A point you have no source for is left out.\n\nStart with the title as \"# …\". End with one line \"Meta description: …\" of 120 to 155 characters.",
        article::material(&s, &p),
        wanted(&p)
    );
    // Asked to update a written page: from the text it has, which stays as its earlier version.
    let was = p["versions"]
        .as_array()
        .and_then(|v| v.last())
        .and_then(|v| v["blocks"].as_array())
        .map(|b| gtm_areas::search::markdown::blocks_to_markdown(b))
        .filter(|t| !t.trim().is_empty());
    let prompt = match was {
        Some(was) => format!(
            "Update the article below from this brief: keep what still holds, change what the brief asks for.\n\n{rest}\n\nThe article now:\n\n{was}"
        ),
        None => format!("Write the article from this brief:\n\n{rest}"),
    };
    let d = ask(
        ctx,
        Ask {
            system: Some("You write clear, useful B2B articles from a brief."),
            prompt: &prompt,
            max_tokens: Some(16000),
            fixture: Some(("draft", vec![("kw", kw), ("title", title)])),
            ..Default::default()
        },
    )
    .await?;
    // Review 2: the draft waits for a person.
    let site = gtm_areas::b::site_pages::all_text(&ctx.api.db, &ctx.company).await;
    let (r, p) = edit(ctx.api, &ctx.company, |e, s| {
        let r = article::add_draft(e, s, &id, &d.text, &site)
            .map_err(|c| c.0)?
            .ok_or(GONE)?;
        let p = s["pages"]
            .as_array()
            .and_then(|l| l.iter().find(|p| p["id"].as_str() == Some(&id)))
            .cloned()
            .unwrap_or_default();
        Ok((r, p))
    })
    .await
    .map_err(say)?;
    let (title, n) = (js::string(&r["title"]), js::tpl(&r["words"]));
    let done = |note: String, line: String| Done {
        note,
        cost_usd: 0.,
        provider: who(d.recorded),
        progress: json!({ "chatLine": line }),
    };
    if r["removed"] == json!(true) {
        let note = format!("Draft of “{title}”: you removed the page, so it's kept there");
        return Ok(done(note.clone(), note));
    }
    super::work::put_need_db(&ctx.api.db, &ctx.company, &review_card(&p))
        .await
        .map_err(|x| x.to_string())?;
    let score = r["score"]
        .as_i64()
        .map(|x| format!(", Content Score {x}"))
        .unwrap_or_default();
    let cut: String = r["cut"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| format!("\n- {}", js::string(x)))
        .collect();
    let cut = if cut.is_empty() {
        cut
    } else {
        format!(
            "\n\nI took this out because I have no source for it. Tell me if it's right and I'll put it back:{cut}"
        )
    };
    Ok(done(
        format!("Draft of “{title}” · {n} words · waiting for your review"),
        format!(
            "Done: “{title}” is written ({n} words{score}) and waiting for your review.{cut}\n\n[Open the draft]({})",
            link(&id)
        ),
    ))
}

/// A publish queued before 27 Dec (it only ever wrote down what it would push): the page is approved, and its Work card
/// opens it where it can be published for real.
pub(crate) async fn publish(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let id = js::string(&ctx.input["id"]);
    let p = page(&ctx.api.db, &ctx.company, &id)
        .await
        .map_err(say)?
        .ok_or(GONE)?;
    if article::stage(&p) != "Approved" {
        return Err("Approve the draft first".into());
    }
    super::work::put_need_db(&ctx.api.db, &ctx.company, &publish_card(&p))
        .await
        .map_err(|x| x.to_string())?;
    Ok(Done {
        note: format!(
            "“{}” is approved: open it to publish",
            article::title_of(&p)
        ),
        cost_usd: 0.,
        provider: None,
        progress: json!({ "chatLine": format!("“{}” is approved. [Open it to publish]({})", article::title_of(&p), link(&id)) }),
    })
}
