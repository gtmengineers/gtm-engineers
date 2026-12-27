//! What a person's yes covers: the search and the columns of the plan they approved, for the number of rows on its card.
//! Anything paid outside that is refused here with what to do next, so the agent asks again instead of spending.

use gtm_engine::ColumnRecord;
use serde_json::{Value, json};
use sqlx::PgPool;

/// Tools that charge by the call and have no plan card: not run from a table's panel.
const ONE_OFF: &[&str] = &[
    "tool_run",
    "test_play",
    "ad_research",
    "ad_make",
    "ad_edit",
    "ad_remix",
    "presenter_make",
    "presenter_video_make",
    "search_keyword_research",
    "search_brief",
    "pr_find_journalists",
    "search_track_keywords",
    "search_add_ai_prompts",
];

/// The plan last put to the person, when they said yes to it, and the tool calls that went through since.
struct Approved<'a> {
    plan: &'a Value,
    since: Vec<(&'a str, &'a Value, Value)>,
}

fn approved(history: &[(String, Value)]) -> Option<Approved<'_>> {
    let blocks: Vec<&Value> = history
        .iter()
        .flat_map(|(_, c)| c.as_array().into_iter().flatten())
        .collect();
    let at = blocks
        .iter()
        .rposition(|b| b["type"] == "tool_use" && b["name"] == "propose_plan")?;
    let result = |id: &Value| {
        blocks
            .iter()
            .find(|b| {
                b["type"] == "tool_result" && b["tool_use_id"] == *id && b["is_error"] != true
            })
            .and_then(|b| b["content"].as_str())
            .and_then(|c| serde_json::from_str::<Value>(c).ok())
    };
    if result(&blocks[at]["id"])?["approved"] != true {
        return None;
    }
    let since = blocks[at + 1..]
        .iter()
        .filter(|b| b["type"] == "tool_use")
        .filter_map(|b| Some((b["name"].as_str()?, &b["input"], result(&b["id"])?)))
        .collect();
    Some(Approved {
        plan: &blocks[at]["input"],
        since,
    })
}

/// The rows a plan's columns run on: what's in the table when it's shown plus what its search adds. Written on the plan,
/// so its price and its yes are for the same number.
pub fn plan_rows(plan: &Value, in_table: i64) -> i64 {
    let adds = if plan["search"].is_object() {
        plan["search"]["limit"]
            .as_f64()
            .unwrap_or(25.)
            .clamp(1., 100.) as i64
    } else {
        0
    };
    (in_table + adds).max(1)
}

fn words(v: &Value) -> Vec<String> {
    let mut w: Vec<String> = v
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    w.sort();
    w.dedup();
    w
}

fn same_search(plan: &Value, ask: &Value) -> bool {
    ["keywords", "countries", "hiring_roles"]
        .iter()
        .all(|k| words(&plan[k]) == words(&ask[k]))
        && ["employees_min", "employees_max"]
            .iter()
            .all(|k| plan[k].as_f64().unwrap_or(0.) == ask[k].as_f64().unwrap_or(0.))
        && ask["limit"].as_f64().unwrap_or(25.) <= plan["limit"].as_f64().unwrap_or(25.)
}

fn same_step(plan: &Value, live: &ColumnRecord) -> bool {
    plan["kind"] == json!(live.kind)
        && plan["config"] == live.config
        && plan["run_condition"].as_str().unwrap_or("")
            == live.run_condition.as_deref().unwrap_or("")
}

/// Does a column cost anything to run? One that can't be priced is taken as paid.
async fn paid(db: &PgPool, ws: &str, c: &ColumnRecord) -> bool {
    gtm_areas::outbound::columns::estimate(db, ws, &c.kind, &c.config, 1)
        .await
        .map_or(true, |e| e["up"].as_f64().unwrap_or(1.) > 0.)
}

/// `Err` with what to do when this call would spend outside the person's yes. `history` includes the calls already done
/// in this answer.
pub async fn check(
    db: &PgPool,
    ws: &str,
    history: &[(String, Value)],
    name: &str,
    input: &Value,
) -> Result<(), String> {
    if ONE_OFF.contains(&name) {
        return Err("Nothing ran: this costs money and isn't part of a table's plan. Tell the person to ask for it in the main chat, where they see its price first.".into());
    }
    if !["search_companies", "run_columns"].contains(&name) {
        return Ok(());
    }
    let ok = approved(history);
    if name == "search_companies" {
        let Some(a) = ok else {
            return Err("Nothing ran: the person hasn't approved a search. Call propose_plan with this search first.".into());
        };
        if !a.plan["search"].is_object() || !same_search(&a.plan["search"], input) {
            return Err(format!(
                "Nothing ran: this isn't the search the person approved. Use exactly {}, or call propose_plan with the new search.",
                a.plan["search"]
            ));
        }
        if a.since.iter().any(|(n, ..)| *n == name) {
            return Err("Nothing ran: the approved search has already been done. Call propose_plan to search again.".into());
        }
        return Ok(());
    }
    let table = input["table_id"].as_str().unwrap_or("");
    let cols = gtm_engine::tables::get_columns(db, table)
        .await
        .map_err(|e| e.to_string())?;
    let keys: Vec<&str> = input["column_keys"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mut costly = vec![];
    for c in cols.iter().filter(|c| keys.contains(&c.key.as_str())) {
        if paid(db, ws, c).await {
            costly.push(c);
        }
    }
    if costly.is_empty() {
        return Ok(());
    }
    let names = |cs: &[&ColumnRecord]| {
        cs.iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let Some(a) = ok else {
        return Err(format!(
            "Nothing ran: the person hasn't approved {}. Call propose_plan with these columns first.",
            names(&costly)
        ));
    };
    let planned = |c: &ColumnRecord| {
        a.plan["columns"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|p| p["key"] == json!(c.key))
    };
    let off: Vec<&ColumnRecord> = costly
        .iter()
        .copied()
        .filter(|c| !planned(c).is_some_and(|p| same_step(p, c)))
        .collect();
    if !off.is_empty() {
        return Err(format!(
            "Nothing ran: {} isn't what the person approved (a new or changed column). Call propose_plan with it as it is now.",
            names(&off)
        ));
    }
    let picked: Option<Vec<String>> = input["row_ids"]
        .as_array()
        .map(|r| {
            r.iter()
                .filter_map(|x| x.as_str().map(str::to_owned))
                .collect()
        })
        .filter(|r: &Vec<String>| !r.is_empty());
    let ids: Vec<uuid::Uuid> = costly.iter().map(|c| c.id).collect();
    let rows: i64 = sqlx::query_scalar("select count(*) from rows r where r.table_id::text = $1 and ($2::text[] is null or r.id::text = any($2)) and (not $3 or (select count(*) from cells c where c.row_id = r.id and c.column_id = any($4) and c.status = 'done') < cardinality($4))")
        .bind(table)
        .bind(&picked)
        .bind(input["only_missing"] == true)
        .bind(&ids)
        .fetch_one(db)
        .await
        .map_err(|e| e.to_string())?;
    let most = a.plan["rows"]
        .as_i64()
        .unwrap_or_else(|| plan_rows(a.plan, 0));
    for c in &costly {
        // Rows this column has already run on under the same yes.
        let done: i64 = a
            .since
            .iter()
            .filter(|(n, i, _)| {
                *n == name
                    && i["column_keys"]
                        .as_array()
                        .is_some_and(|k| k.contains(&json!(c.key)))
            })
            .map(|(_, i, out)| {
                let k = i["column_keys"].as_array().map_or(1, Vec::len).max(1) as i64;
                (out["cells"].as_i64().unwrap_or(0) + k - 1) / k
            })
            .sum();
        if done + rows > most {
            return Err(format!(
                "Nothing ran: {} on {rows} more rows is over the {most} the person approved. Pass fewer row_ids, or call propose_plan again.",
                c.name
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_yes_is_for_one_search() {
        let plan = json!({ "keywords": ["Skincare"], "countries": ["United States"], "employees_min": 11, "employees_max": 200, "limit": 25 });
        let mut ask = plan.clone();
        ask["table_id"] = json!("t");
        ask["keywords"] = json!(["skincare "]);
        assert!(same_search(&plan, &ask));
        for (k, v) in [
            ("limit", json!(100)),
            ("countries", json!([])),
            ("employees_max", json!(null)),
            ("hiring_roles", json!(["CMO"])),
        ] {
            let mut other = ask.clone();
            other[k] = v;
            assert!(!same_search(&plan, &other), "{k}");
        }
    }
    #[test]
    fn only_the_last_plan_said_yes_to_counts() {
        let turn = |id: &str, yes: bool| {
            vec![
                (
                    "assistant".to_owned(),
                    json!([{ "type": "tool_use", "id": id, "name": "propose_plan", "input": { "n": id } }]),
                ),
                (
                    "user".to_owned(),
                    json!([{ "type": "tool_result", "tool_use_id": id, "content": json!({ "approved": yes }).to_string() }]),
                ),
            ]
        };
        let mut h = turn("a", true);
        assert_eq!(approved(&h).expect("yes").plan["n"], "a");
        h.extend(turn("b", false));
        assert!(approved(&h).is_none());
        assert!(approved(&[]).is_none());
    }
}
