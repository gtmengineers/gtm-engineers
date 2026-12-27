//! What's waiting for the person, across every agent, tidying up with undo, and asking for a yes (the app's
//! `pipeline/engine/review-tools.ts` and the presenter tools of `tools.ts`; status, list_plays and the ask-approval
//! tools run in gtm-tools). Presenter videos are video jobs: filmed on the company's own fal / Higgsfield key and
//! finished by its own Claude Code or Codex.

use super::{Out, T, db, fe, req_str};
use gtm_areas::toolkit::js::{self, truthy};
use serde_json::{Value, json};

pub const NAMES: &[&str] = &[
    "review_list",
    "trash_table",
    "restore_table",
    "pause_play",
    "presenters_list",
    "presenter_make",
    "presenter_video_make",
    "presenter_video_progress",
    "credits_balance",
];

fn arr(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn st(v: &Value) -> String {
    js::string(v)
}
fn plural(n: i64, one: &str, many: &str) -> String {
    format!("{n} {}", if n > 1 { many } else { one })
}
/// What the AI should know before it starts: who writes, what's connected, the rules.
async fn count(t: &T<'_>, sql: &str) -> i64 {
    sqlx::query_scalar::<_, i64>(sql)
        .bind(t.co)
        .fetch_one(t.db())
        .await
        .unwrap_or(0)
}

/// Everything waiting for the person (the app's `waiting`, from the same records the screens count).
async fn waiting(t: &T<'_>) -> Vec<Value> {
    let mut out = vec![];
    let item = |agent: &str, what: String, url: String| json!({ "agent": agent, "what": what, "url": url });
    let search = super::load_doc(t, "search")
        .await
        .ok()
        .flatten()
        .unwrap_or(Value::Null);
    let gtm = super::load_doc(t, "gtm")
        .await
        .ok()
        .flatten()
        .unwrap_or(Value::Null);
    for p in arr(&search["pages"])
        .iter()
        .filter(|p| p["state"] == "review")
    {
        let title = if p["outline"]["title"].is_null() {
            &p["keyword"]
        } else {
            &p["outline"]["title"]
        };
        out.push(item(
            "Search",
            format!("Draft to review: “{}”", st(title)),
            t.link(&format!("/content/{}", st(&p["id"]))),
        ));
    }
    for p in arr(&gtm["social"]["posts"])
        .iter()
        .filter(|p| p["state"] == "review")
    {
        out.push(item(
            "Social",
            format!("LinkedIn post to review: “{}”", st(&p["title"])),
            t.link("/social/posts"),
        ));
    }
    for i in arr(&gtm["newsletter"]["issues"])
        .iter()
        .filter(|i| i["state"] == "plan" || i["state"] == "review")
    {
        let subject = if truthy(&i["subject"]) {
            st(&i["subject"])
        } else {
            "untitled".into()
        };
        out.push(item(
            "Newsletter",
            format!("Issue #{} to review: “{subject}”", st(&i["no"])),
            t.link(&format!("/newsletter/i/{}", st(&i["id"]))),
        ));
    }
    if let Ok(s) = gtm_areas::outbound::views::summary(t.db(), t.co).await {
        for n in arr(&s["needs"]) {
            out.push(item("Outbound", st(&n["text"]), t.link(&st(&n["href"]))));
        }
    }
    let ideas = count(
        t,
        "select count(*)::int8 from ad_concepts where company_id::text = $1 and status = 'proposed'",
    )
    .await;
    if ideas > 0 {
        out.push(item(
            "Creatives",
            format!(
                "{} to approve or skip",
                plural(ideas, "ad idea", "ad ideas")
            ),
            t.link("/creatives/ads"),
        ));
    }
    let meta = count(
        t,
        "select count(*)::int8 from ad_writes where company_id::text = $1 and status = 'needs_approval'",
    )
    .await;
    if meta > 0 {
        out.push(item(
            "Ads",
            format!(
                "{} waiting for your yes",
                plural(meta, "Meta change", "Meta changes")
            ),
            t.link("/"),
        ));
    }
    let pitches = count(t, "select count(distinct m.pitch_id)::int8 from pr_pitch_msgs m where m.company_id = $1 and m.skipped is null and m.state = 'draft'").await;
    if pitches > 0 {
        out.push(item(
            "PR",
            format!(
                "{} with drafts to approve",
                plural(pitches, "pitch", "pitches")
            ),
            t.link("/pr/pitches"),
        ));
    }
    let abm = count(
        t,
        "select count(*)::int8 from abm_actions where company_id = $1 and status in ('review','open')",
    )
    .await;
    if abm > 0 {
        out.push(item(
            "ABM",
            format!("{} to review", plural(abm, "ABM step", "ABM steps")),
            t.link("/abm"),
        ));
    }
    let cards: Vec<(String, Option<Value>)> = sqlx::query_as(
        "select title, action from todo_cards where company_id = $1 and status = 'open' and kind = 'yes' order by created_at desc limit 20",
    )
    .bind(t.co)
    .fetch_all(t.db())
    .await
    .unwrap_or_default();
    for (title, action) in cards {
        let href = action
            .as_ref()
            .and_then(|a| a["args"]["href"].as_str())
            .unwrap_or("/")
            .to_owned();
        out.push(item(
            "Home",
            format!("Needs your yes: {title}"),
            t.link(&href),
        ));
    }
    out
}

async fn trash(t: &T<'_>, a: &Value) -> Out {
    let id = req_str(t, a, "table_id")?;
    let row: Option<(String, String)> = sqlx::query_as(
        "select id::text, name from tables where id::text = $1 and workspace_id::text = $2 and deleted_at is null",
    )
    .bind(id)
    .bind(t.co)
    .fetch_optional(t.db())
    .await
    .map_err(db)?;
    let Some((tid, name)) = row else {
        return Err(format!(
            "No table with id \"{id}\" · list_tables shows yours"
        ));
    };
    let running: Vec<String> = sqlx::query_scalar(
        "select id::text from runs where table_id::text = $1 and status = 'running'",
    )
    .bind(&tid)
    .fetch_all(t.db())
    .await
    .map_err(db)?;
    for r in running {
        gtm_engine::runs::cancel_run(t.db(), &r).await.map_err(fe)?;
    }
    sqlx::query("update tables set deleted_at = now() where id::text = $1")
        .bind(&tid)
        .execute(t.db())
        .await
        .map_err(db)?;
    Ok(
        json!({ "trashed": name, "undo": format!("restore_table with table_id {tid}"), "url": t.link("/outbound/trash") }),
    )
}

async fn restore(t: &T<'_>, a: &Value) -> Out {
    let id = req_str(t, a, "table_id")?;
    let r: Option<(String, String)> = sqlx::query_as(
        "update tables set deleted_at = null where id::text = $1 and workspace_id::text = $2 and deleted_at is not null returning id::text, name",
    )
    .bind(id)
    .bind(t.co)
    .fetch_optional(t.db())
    .await
    .map_err(db)?;
    let Some((tid, name)) = r else {
        return Err(format!("No table with id \"{id}\" in the Trash"));
    };
    Ok(json!({ "restored": name, "url": t.link(&format!("/outbound/t/{tid}")) }))
}

async fn pause(t: &T<'_>, a: &Value) -> Out {
    let id = req_str(t, a, "play_id")?;
    let p: Option<(String, String, String)> = sqlx::query_as(
        "select id::text, name, status from plays where id::text = $1 and workspace_id::text = $2",
    )
    .bind(id)
    .bind(t.co)
    .fetch_optional(t.db())
    .await
    .map_err(db)?;
    let Some((pid, name, status)) = p else {
        return Err(format!("No play with id \"{id}\" · list_plays shows yours"));
    };
    if status != "live" {
        return Ok(
            json!({ "name": name, "status": status, "note": "It isn't live, so there's nothing to pause" }),
        );
    }
    gtm_areas::plays::engine::set_status(t.db(), &pid, "paused")
        .await
        .map_err(fe)?;
    Ok(json!({ "paused": name, "url": t.link(&format!("/outbound/plays/{pid}")) }))
}

async fn presenters(t: &T<'_>) -> Out {
    let rows: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('id', id, 'name', name, 'persona', persona, 'still_key', still_key, 'source', source, 'consent', consent,
            'voice_id', voice_id, 'created_at', to_char(created_at at time zone 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"'))
         from presenters where company_id::text = $1 order by created_at desc",
    )
    .bind(t.co)
    .fetch_all(t.db())
    .await
    .map_err(db)?;
    Ok(Value::Array(rows))
}

async fn progress(t: &T<'_>, a: &Value) -> Out {
    let id = req_str(t, a, "id")?;
    let v = gtm_areas::video::Video::from_env(t.db().clone());
    let Some(j) = v.get(t.co, id).await.filter(|j| j["kind"] == "presenter") else {
        return Err("No such video".into());
    };
    let status = match j["stage"].as_str().unwrap_or("") {
        "review" => "draft",
        "approved" => "approved",
        "failed" => "failed",
        _ => "making",
    };
    Ok(
        json!({ "status": status, "step": j["step"], "pct": j["pct"], "error": j["error"], "pieces": [], "url": t.link("/agent/creatives?open=presenter") }),
    )
}

/// A presenter video: the script, any length, said by one of the company's presenters. A video job like the screen's.
async fn video_make(t: &T<'_>, a: &Value) -> Out {
    let script = req_str(t, a, "script")?;
    let presenter = req_str(t, a, "presenter_id")?;
    let v = gtm_areas::video::Video::from_env(t.db().clone());
    let r = v
        .create(
            t.co,
            &t.who(),
            &json!({ "kind": "presenter", "name": "Presenter video", "script": script, "presenter": presenter, "shape": "9:16", "captions": true }),
        )
        .await
        .map_err(|e| e.1)?;
    Ok(
        json!({ "id": r["id"], "status": "making", "url": t.link("/agent/creatives?open=presenter") }),
    )
}

pub async fn run(t: &T<'_>, a: &Value) -> Out {
    match t.name {
        "review_list" => {
            let items = waiting(t).await;
            Ok(json!({ "total": items.len(), "items": items, "home": t.link("/") }))
        }
        "trash_table" => trash(t, a).await,
        "restore_table" => restore(t, a).await,
        "pause_play" => pause(t, a).await,
        "presenters_list" => presenters(t).await,
        "presenter_make" => {
            let v = gtm_areas::video::Video::from_env(t.db().clone());
            let opt = |k: &str| a[k].as_str().unwrap_or("");
            v.make_presenter(
                t.co,
                &t.who(),
                req_str(t, a, "persona")?,
                opt("setting"),
                opt("name"),
            )
            .await
            .map_err(|e| e.1)
        }
        "presenter_video_make" => video_make(t, a).await,
        "presenter_video_progress" => progress(t, a).await,
        // Builders only; this app shows costs in dollars and keeps no credit wallet.
        "credits_balance" => {
            Err("Credits aren't used on this app: every cost is shown in dollars".into())
        }
        _ => Err(format!("Unknown tool {}", t.name)),
    }
}
