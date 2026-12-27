//! A play's price before a test run or Run now, for the customer (the chat-first app's `pipeline/plays/price.ts`):
//! dollars at cost, in cents, the most it can cost. The per-step estimate the canvas shows, plus what the source
//! costs. None = no honest price.

use crate::outbound::Result;
use crate::toolkit::js;
use serde_json::{Value, json};
use sqlx::PgPool;

fn op_usd(id: &str) -> f64 {
    gtm_engine::registry::get_operation(id).map_or(0., |o| o.usd)
}
/// `toCredits`: cents, to a hundredth.
fn to_credits(usd: f64) -> f64 {
    (usd / crate::outbound::tbl::credit_usd() * 100.).round() / 100.
}

async fn steps_up(db: &PgPool, ws: &str, columns: &[Value], rows: i64) -> f64 {
    let mut up = 0.;
    for c in columns {
        // A step with no price is free.
        if let Ok(e) = crate::outbound::columns::estimate(
            db,
            ws,
            c["kind"].as_str().unwrap_or(""),
            &c["config"],
            rows,
        )
        .await
        {
            up += e["up"].as_f64().unwrap_or(0.);
        }
    }
    up
}

pub async fn play_price(db: &PgPool, ws: &str, play: &Value, test: bool) -> Result<Value> {
    let spec = if test {
        &play["spec"]
    } else {
        &play["live_spec"]
    };
    let trig = if test {
        &play["trigger"]
    } else {
        &play["live_trigger"]
    };
    let Some(columns) = spec["columns"].as_array().filter(|c| !c.is_empty()) else {
        return Ok(Value::Null);
    };
    let source = if spec["source"].is_null() {
        json!({ "type": "input" })
    } else {
        spec["source"].clone()
    };
    let n = |v: &Value, d: f64| {
        if v.is_null() { d } else { js::to_number(v) }
    };
    match source["type"].as_str().unwrap_or("") {
        "search" => {
            let rows = if test { 10. } else { n(&source["limit"], 25.) };
            let roles = source["search"]["hiring_roles"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter(|r| !js::trim(&js::string(r)).is_empty())
                        .take(4)
                        .count()
                })
                .unwrap_or(0);
            let search = if roles > 0 {
                crate::outbound::search_into::hiring_searches(roles, &source["search"]["countries"])
                    as f64
                    * op_usd("companies.hiring")
            } else {
                crate::outbound::search_into::pages(rows as i64) as f64 * op_usd("company.search")
            };
            let look_ups = rows * 4. * op_usd("company.details");
            let up = to_credits(search + look_ups) + steps_up(db, ws, columns, rows as i64).await;
            Ok(json!({ "rows": js::jnum(rows), "up": js::jnum(up.ceil()) }))
        }
        "engagers" => {
            let caps = super::engagers::get_caps(db, ws).await?;
            if !caps.enabled {
                return Ok(
                    json!({ "rows": 0, "up": 0, "note": "Engager plays are off for this company" }),
                );
            }
            let mut seen = std::collections::HashSet::new();
            let accounts = source["accounts"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|a| js::trim(&js::string(a)).to_owned())
                .filter(|a| !a.is_empty() && seen.insert(a.clone()))
                .take(if test {
                    3
                } else {
                    caps.max_accounts.max(0) as usize
                })
                .count() as f64;
            let read = accounts
                * (op_usd("social.posts")
                    + n(&source["posts_per_account"], 3.) * op_usd("social.engagers"));
            let (people, usd) = if test {
                (0, 0.)
            } else {
                super::engagers::usage_today(db, ws).await?
            };
            let rows = if test {
                10
            } else {
                (caps.max_people_day - people).max(0)
            };
            let up = to_credits(read) + steps_up(db, ws, columns, rows).await;
            let up = if test {
                up
            } else {
                up.min(to_credits((caps.max_usd_day - usd).max(0.)))
            };
            Ok(json!({ "rows": rows, "up": js::jnum(up.ceil()) }))
        }
        "input" if trig["type"] != "segment" => Ok(
            json!({ "rows": 0, "up": 0, "per_row": js::jnum(steps_up(db, ws, columns, 1).await), "needs_file": true }),
        ),
        "input" if js::truthy(&trig["segment_id"]) => {
            let seg: Option<(String, String, Value)> = sqlx::query_as(
                "select workspace_id::text, kind, filters from segments where id::text = $1",
            )
            .bind(js::string(&trig["segment_id"]))
            .fetch_optional(db)
            .await?;
            let Some((sws, kind, filters)) = seg.filter(|s| s.0 == ws) else {
                return Ok(Value::Null);
            };
            let filters = filters.as_array().cloned().unwrap_or_default();
            let total = super::audiences::list_records(db, &sws, &kind, &filters, 1)
                .await?
                .total;
            let rows = if test { total.min(10) } else { total.min(5000) };
            if rows == 0 {
                return Ok(json!({ "rows": 0, "up": 0 }));
            }
            Ok(
                json!({ "rows": rows, "up": js::jnum(steps_up(db, ws, columns, rows).await.ceil()) }),
            )
        }
        _ => Ok(Value::Null),
    }
}
