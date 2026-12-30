//! The loop's actions (`gtm_areas::b::changes`): searches blocked in Google Ads after a yes, and put back again.
use super::{AR, Cx, bad, sv};
use chrono::Utc;
use gtm_areas::b::{changes, schedules, suggest};
use gtm_areas::gads::block;
use gtm_db::effects::Who;
use serde_json::{Value, json};

pub const NAMES: &[&str] = &["ads.blockSearches", "ads.unblockSearches"];

/// How long after the block its number is looked at.
const DAYS: i64 = 14;

pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    let (db, co, g) = (cx.db(), cx.co(), &cx.api.gads.conn);
    match name {
        "ads.blockSearches" => {
            let (list, cannot) = block::searches(&b["searches"]);
            if list.is_empty() {
                return Err(bad("Say which searches to block"));
            }
            let token = sv(&b["token"]);
            if token.is_empty() {
                return Err(bad("Ask for the list again: this one can't be checked"));
            }
            let p = block::plan(db, g, co, &list, cannot).await.map_err(bad)?;
            let who = Who::approval(cx.user_id(), format!("ads.block:{token}"));
            let r = block::block(db, g, co, &who, &token, &p)
                .await
                .map_err(bad)?;
            let n = p.count();
            if r["again"] == true {
                return Ok(
                    json!({ "ok": true, "say": "Already done.", "campaigns": r["campaigns"] }),
                );
            }
            let what = format!(
                "Blocked {n} {} in Google Ads",
                if n == 1 { "search" } else { "searches" }
            );
            // Did it help: what a conversion costs in those campaigns, the two weeks before against the two after.
            let ids: Vec<String> = p
                .campaigns
                .iter()
                .map(|c| {
                    format!(
                        "'{}'",
                        c.id.chars()
                            .filter(char::is_ascii_digit)
                            .collect::<String>()
                    )
                })
                .collect();
            let sql = format!(
                "select sum(spend) / nullif(sum(conversions), 0) from wh_mart.fct_ad_daily where platform = 'google_ads' and campaign_id in ({}) and date_day >= {{from}} and date_day < {{to}}",
                ids.join(", ")
            );
            let tz = schedules::company_tz(db, co).await;
            let watched = changes::watch(
                db,
                co,
                &changes::New {
                    agent: "ads",
                    kind: "ads.block",
                    what: &what,
                    why: &list
                        .iter()
                        .map(|s| s.text.clone())
                        .collect::<Vec<_>>()
                        .join(", "),
                    name: "Cost per conversion",
                    sql: &sql,
                    better: "down",
                    unit: "money",
                    days: DAYS,
                    on: suggest::day_of(&tz, Utc::now()),
                    undo: Some(r["undo"].clone()),
                    chat: None,
                    user: cx.user_id(),
                },
            )
            .await;
            let mut say = format!("{what}.");
            if let Some(f) = r["failed"].as_str() {
                say = format!("Some searches are blocked; one ad account didn't take them: {f}");
            }
            match &watched {
                Ok(w) => say.push_str(&format!(
                    " I'll check on {} whether a conversion costs less. Ask me to undo it any time.",
                    sv(&w["lookAgain"])
                )),
                Err(e) => {
                    eprintln!("[changes] not watched: {e}");
                    say.push_str(" I couldn't set up the check on whether it helped. To undo it, open Negative keywords in Google Ads.");
                }
            }
            Ok(json!({ "ok": true, "say": say, "campaigns": r["campaigns"] }))
        }
        "ads.unblockSearches" => {
            let id = b["id"].as_str();
            let Some((id, what, undo)) = changes::undoable(db, co, "ads.block", id).await? else {
                return Err(bad("There's nothing to put back"));
            };
            let who = Who::approval(cx.user_id(), format!("ads.unblock:{id}"));
            let n = block::unblock(db, g, co, &who, &id, &undo)
                .await
                .map_err(bad)?;
            changes::undone(db, co, &id).await?;
            Ok(
                json!({ "ok": true, "say": format!("Put back ({what}): {n} taken off the blocked list.") }),
            )
        }
        _ => Err(bad("No such action")),
    }
}
