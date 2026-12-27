//! Background work (Node `pipeline/pr/jobs.ts` + `inbox.ts`'s pr_scan / pr_draft): run on the worker, or in this
//! process when `QUEUE_MODE=inline`. Daily: angles and follow-ups + queued pitches; weekly: coverage and guest links.

use super::util::txt;
use super::{Pr, R, SYSTEM_USER, rows};
use serde_json::Value;

/// Every PR task the worker runs.
pub const TASKS: [&str; 12] = [
    "pr_scan",
    "pr_draft",
    "pr_rescan",
    "pr_angles",
    "pr_followups",
    "pr_coverage",
    "pr_pitch_draft",
    "pr_pod_draft",
    "pr_guest_ideas",
    "pr_guest_draft",
    "pr_guest_links",
    "pr_ask_draft",
];

/// Run one task with its payload (`id`, `userId`, `companyId`; the user defaults to "system").
/// Boxed, so work that queues more work (inline) can name itself.
pub fn run_task<'a>(
    pr: &'a Pr,
    task: &'a str,
    p: &'a Value,
) -> super::BoxFut<'a, Result<(), String>> {
    Box::pin(run(pr, task, p))
}
async fn run(pr: &Pr, task: &str, p: &Value) -> Result<(), String> {
    let s = |k: &str| p[k].as_str().unwrap_or("").to_owned();
    let user = Some(s("userId"))
        .filter(|u| !u.is_empty())
        .unwrap_or_else(|| SYSTEM_USER.into());
    let (id, company) = (s("id"), s("companyId"));
    let r: R<()> = async {
        match task {
            "pr_scan" => {
                super::inbox::scan_message(pr, &id).await?;
            }
            "pr_draft" => super::answers::run_draft(pr, &id, &user).await?,
            "pr_rescan" => {
                super::inbox::rescan(pr, 50).await?;
            }
            "pr_angles" if !company.is_empty() => {
                super::angles::scan(pr, &company, &user, p["all"] == true).await?;
            }
            "pr_angles" => {
                super::angles::scan_all(pr).await?;
            }
            "pr_pitch_draft" => super::pitches::run_pitch_draft(pr, &id, &user).await?,
            "pr_pod_draft" => super::podcasts::run_sheet_draft(pr, &id, &user).await?,
            "pr_ask_draft" => super::listings::run_ask_draft(pr, &company, &user).await?,
            "pr_coverage" if !company.is_empty() => {
                super::coverage::scan_coverage(pr, &company, &user).await?;
            }
            "pr_coverage" => {
                super::coverage::scan_all(pr).await?;
            }
            "pr_followups" => {
                super::pitches::daily_sweep(pr).await?;
            }
            "pr_guest_ideas" => super::guest_posts::run_ideas(pr, &id, &user).await?,
            "pr_guest_draft" => super::guest_posts::run_draft(pr, &id, &user).await?,
            "pr_guest_links" => {
                super::guest_posts::weekly_links(pr).await?;
            }
            _ => return Err(super::PrError::internal(format!("unknown task {task}"))),
        }
        Ok(())
    }
    .await;
    r.map_err(|e| e.message)
}

/// Companies PR runs for on a schedule: those with PR settings that name topics, or a press desk.
pub async fn pr_companies(pr: &Pr) -> R<Vec<String>> {
    Ok(rows(
        &pr.db,
        "select company_id as id from pr_settings where jsonb_array_length(coalesce(doc->'topics','[]'::jsonb)) > 0
         union select company_id from pr_inboxes",
        &[],
    )
    .await?
    .iter()
    .map(|r| txt(&r["id"]))
    .collect())
}
