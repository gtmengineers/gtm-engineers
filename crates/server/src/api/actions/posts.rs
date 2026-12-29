//! The person's own posts and what works for them (`gtm_areas::b::posts`): the accounts to read, read now,
//! review now, numbers they gave, a lesson's yes or no, and the playbooks' order in the sidebar.
use super::{AR, Cx, arr, bad, g, sv};
use crate::api::Api;
use gtm_areas::b::{memory, playbook_list, posts as P};
use serde_json::{Value, json};

pub const NAMES: &[&str] = &[
    "chief.postAccountAdd",
    "chief.postAccountSet",
    "chief.postAccountRemove",
    "chief.postsRead",
    "chief.postsReview",
    "chief.postResults",
    "chief.lessonDecide",
    "chief.playbookOrder",
];

pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    let (db, co) = (cx.db(), cx.co());
    let id = sv(g(b, "id"));
    match name {
        "chief.postAccountAdd" => {
            let id = P::add_account(
                db,
                co,
                &sv(g(b, "platform")),
                &sv(g(b, "handle")),
                cx.user_id(),
            )
            .await?;
            read(cx.api, co).await;
            // Its first read says whether the name was right.
            let error: Option<String> =
                sqlx::query_scalar("select last_error from post_accounts where id::text = $1")
                    .bind(&id)
                    .fetch_optional(db)
                    .await?
                    .flatten();
            Ok(json!({ "ok": true, "id": id, "error": error }))
        }
        "chief.postAccountSet" => {
            P::set_account(db, co, &id, *g(b, "on") == json!(true)).await?;
            Ok(json!({ "ok": true }))
        }
        "chief.postAccountRemove" => {
            P::remove_account(db, co, &id).await?;
            Ok(json!({ "ok": true }))
        }
        "chief.postsRead" => {
            sqlx::query("update post_accounts set next_at = now() where company_id = $1::uuid and enabled and last_at < now() - interval '10 minutes'")
                .bind(co)
                .execute(db)
                .await?;
            Ok(json!({ "ok": true, "read": read(cx.api, co).await }))
        }
        "chief.postsReview" => {
            let ai = memory::company_ai(db.clone());
            let r = P::review(db, co, &*ai, chrono::Utc::now())
                .await
                .map_err(|e| {
                    eprintln!("[posts] review {co}: {e}");
                    bad("Couldn't look at the results just now. Try again in a minute")
                })?;
            if r.found > 0 {
                gtm_areas::b::suggest::queue_pass(db, co).await?;
            }
            Ok(json!({ "ok": true, "said": r.said, "found": r.found }))
        }
        "chief.postResults" => {
            let rows = arr(g(b, "posts")).cloned().unwrap_or_default();
            if rows.is_empty() {
                return Err(bad("Give the posts with their numbers"));
            }
            let (kept, out) = P::give(
                db,
                co,
                &sv(g(b, "platform")).trim().to_lowercase(),
                &rows,
                chrono::Utc::now(),
            )
            .await?;
            if kept == 0 {
                return Err(bad(
                    "None of those had a number and a link or a first line to tell the post by",
                ));
            }
            Ok(json!({ "ok": true, "saved": kept, "leftOut": out, "where": "/agent/posts" }))
        }
        "chief.lessonDecide" => {
            let rule = P::decide(
                db,
                co,
                &id,
                &sv(g(b, "state")),
                b["rule"].as_str(),
                cx.user_id(),
            )
            .await?;
            Ok(json!({ "ok": true, "rule": rule }))
        }
        "chief.playbookOrder" => {
            let ids: Vec<String> = arr(g(b, "ids"))
                .into_iter()
                .flatten()
                .map(sv)
                .take(200)
                .collect();
            playbook_list::reorder(db, co, &ids, cx.user_id()).await?;
            Ok(json!({ "ok": true }))
        }
        _ => Err(super::AErr::Other(format!("no action {name}"))),
    }
}

/// Read a company's due accounts now. How many were read.
async fn read(api: &Api, co: &str) -> usize {
    let mut n = 0;
    if let Some(p) = api.search.data.as_ref() {
        n += P::read_due(&api.db, p, &api.search, Some(co))
            .await
            .unwrap_or_else(|e| {
                eprintln!("[posts] read {co}: {e}");
                0
            });
    }
    n + crate::api::newsletter_live::keep_reports(api, Some(co)).await
}

/// Read a company's signed-in booking calendars now, unless they were read just before.
pub async fn calendars(api: &Api, co: &str, every: chrono::Duration) {
    let now = chrono::Utc::now();
    if let Err(e) =
        gtm_areas::b::measure::read_calendars(&api.db, &api.search, Some(co), every, now).await
    {
        eprintln!("[calendar] {co}: {e}");
    }
}

/// The worker's pass, every half hour.
pub async fn tick(api: &Api) {
    let hour = chrono::Duration::minutes(55);
    if let Err(e) =
        gtm_areas::b::measure::read_calendars(&api.db, &api.search, None, hour, chrono::Utc::now())
            .await
    {
        eprintln!("[calendar] {e}");
    }
    if let Some(p) = api.search.data.as_ref()
        && let Err(e) = P::read_due(&api.db, p, &api.search, None).await
    {
        eprintln!("[posts] read {e}");
    }
    crate::api::newsletter_live::keep_reports(api, None).await;
    let ai = memory::company_ai(api.db.clone());
    if let Err(e) = P::review_due(&api.db, &*ai, chrono::Utc::now(), 3).await {
        eprintln!("[posts] review {e}");
    }
}
