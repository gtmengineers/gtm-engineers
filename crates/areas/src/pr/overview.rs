//! Overview (Node `pipeline/pr/overview.ts`): a checklist of the basics whose states come from real data, what's waiting
//! on a person, the last 30 days, and the week's best angles.

use super::angles::{last_scan, list_angles};
use super::pitches::waiting;
use super::settings::{get_settings, num, profile_for};
use super::util::{iso_ms, num_str};
use super::{Pr, R, one};
use serde_json::{Value, json};

/// The app's PRESS_DESK_ON (lib/pr-rules.ts): the press desk (its own email address) is hidden until its mail
/// service is on.
pub const PRESS_DESK_ON: bool = false;

fn st(done: bool, doing: bool) -> &'static str {
    if done {
        "done"
    } else if doing {
        "doing"
    } else {
        "todo"
    }
}

pub async fn overview(pr: &Pr, company: &str) -> R<Value> {
    let s = get_settings(pr, company).await?;
    let p = profile_for(pr, company).await?;
    let w = waiting(pr, company).await?;
    let angles = list_angles(pr, company, false).await?;
    let scanned = last_scan(pr, company).await;
    let since = iso_ms(pr.now_ms() - 30 * 86_400_000);
    let n = one(
        &pr.db,
        "select
          (select count(*) from pr_journalists where company_id = $1)::int as journalists,
          (select count(*) from pr_journalists where company_id = $1 and email_status in ('verified','catch_all'))::int as reachable,
          (select max(c) from (select count(*) as c from pr_list_members m join pr_lists l on l.id = m.list_id join pr_journalists j on j.id = m.journalist_id where l.company_id = $1 and j.email_status in ('verified','catch_all') group by l.id) z)::int as best_list,
          (select count(*) from pr_pitches where company_id = $1 and state = 'review')::int as in_review,
          (select count(*) from pr_pitch_msgs where company_id = $1 and sent_at is not null)::int as sent_all,
          (select count(*) from pr_pitch_msgs where company_id = $1 and sent_at >= $2::timestamptz)::int as sent_30,
          (select count(*) from pr_pitch_msgs where company_id = $1 and sent_at >= $2::timestamptz and replied_at is not null)::int as replied_30,
          (select count(*) from pr_pitch_msgs where company_id = $1 and (follow_state = 'sent' or replied_at is not null))::int as followed,
          (select count(*) from pr_coverage where company_id = $1)::int as coverage_all,
          (select count(*) from pr_coverage where company_id = $1 and coalesce(published_at, found_at) >= $2::timestamptz)::int as coverage_30,
          (select count(*) from pr_coverage where company_id = $1 and links_to_you)::int as links,
          (select count(*) from pr_coverage where company_id = $1 and shared_at is not null)::int as shared,
          (select count(*) from pr_inboxes where company_id = $1)::int as desk",
        &[company.into(), since.into()],
    )
    .await?
    .unwrap_or(json!({}));
    let k = |x: &str| n[x].as_i64().unwrap_or(0);
    let sp = &p.spokesperson;
    let (facts, offers, proof, topics) = (
        p.facts.len(),
        p.offerings.len(),
        p.proof.len(),
        p.topics.len(),
    );
    let detail_sp = if sp.name.is_empty() {
        "Who journalists talk to".to_owned()
    } else {
        format!(
            "{}{}{}",
            sp.name,
            if sp.bio.is_empty() {
                " · add a bio"
            } else {
                ""
            },
            if sp.email.is_empty() {
                " · add their email"
            } else {
                ""
            }
        )
    };
    let basics = json!([
        { "id": "spokesperson", "label": "Spokesperson and bio", "state": st(!sp.name.is_empty() && !sp.email.is_empty() && !sp.bio.is_empty(), !sp.name.is_empty() || !sp.email.is_empty()), "detail": detail_sp, "href": "/pr/settings" },
        { "id": "boilerplate", "label": "Boilerplate and fact sheet", "state": st(facts >= 3 && offers > 0, facts > 0 || offers > 0), "detail": format!("{facts} facts in Brain"), "href": "/company/brain" },
        { "id": "kit", "label": "Media kit", "state": st(proof > 0 && !sp.bio.is_empty() && facts >= 3, proof > 0 || !sp.bio.is_empty()),
          "detail": format!("{proof} customer result{} · {}", if proof == 1 { "" } else { "s" }, if sp.bio.is_empty() { "no bio" } else { "bio" }), "href": "/company/brain" },
        { "id": "angles", "label": "Angles from the news", "state": st(!angles.is_empty(), topics > 0),
          "detail": if !angles.is_empty() { format!("{} in the last 2 weeks", angles.len()) } else if topics > 0 { format!("{topics} topics") } else { "Add topics".into() }, "href": "/pr/angles" },
        { "id": "journalists", "label": "The right journalists", "state": st(k("best_list") >= 5, k("journalists") > 0),
          "detail": if k("journalists") > 0 { format!("{} of {} with a verified email", k("reachable"), k("journalists")) } else { "Search by topic".into() }, "href": "/pr/journalists" },
        { "id": "pitches", "label": "Short, personal pitches", "state": st(k("sent_all") > 0, k("in_review") > 0),
          "detail": if k("sent_all") > 0 { format!("{} sent", k("sent_all")) } else if k("in_review") > 0 { format!("{} in review", k("in_review")) } else { "Under 200 words, one per person".into() }, "href": "/pr/pitches" },
        { "id": "followup", "label": "One follow-up", "state": st(k("followed") > 0, k("sent_all") > 0), "detail": format!("After {} working days, no more", num_str(num(&s, "followUpDays"))), "href": "/pr/pitches" },
        { "id": "reuse", "label": "Coverage reused", "state": st(k("shared") > 0, k("coverage_all") > 0),
          "detail": if k("coverage_all") > 0 { format!("{} of {} shared", k("shared"), k("coverage_all")) } else { "Share each win".into() }, "href": "/pr/coverage" },
    ]);
    let mut setup = vec![
        json!({ "id": "sell", "label": "What you sell", "done": offers > 0, "href": "/company/brand", "why": "Story ideas and pitches name it" }),
        json!({ "id": "topics", "label": "Topics for the news", "done": topics > 0, "href": "/pr/settings", "why": "Today's news is read on these" }),
    ];
    // The press desk is hidden for now, as in the app (PRESS_DESK_ON = false: its mail service isn't on).
    if PRESS_DESK_ON {
        setup.push(json!({ "id": "desk", "label": "Your press desk", "done": k("desk") > 0, "href": "/pr/settings", "why": "Pitches go out from it; replies come back to it" }));
    }
    Ok(json!({
        "basics": basics, "waiting": w, "desk": k("desk") > 0, "topics": p.topics,
        "setup": setup,
        "scanned": !scanned.is_null(),
        "stats": { "coverage30": k("coverage_30"), "coverageAll": k("coverage_all"), "sent30": k("sent_30"), "replied30": k("replied_30"), "links": k("links") },
        "angles": angles.iter().filter(|a| a["lines"].as_object().is_some_and(|o| !o.is_empty())).take(3).cloned().collect::<Vec<_>>(),
    }))
}
