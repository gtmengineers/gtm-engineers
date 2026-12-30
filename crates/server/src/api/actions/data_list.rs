//! The tables that hold something for a company, said in every chat's prompt, so a question about its numbers is asked
//! at once instead of spending a step on the list. Counted at most every ten minutes, or when a tool was updated since.
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

const KEEP: Duration = Duration::from_secs(600);
/// A chat never waits longer than this for the list: it goes without, and the next one has it.
const WAIT: Duration = Duration::from_secs(2);
/// Past this many characters the columns are left out.
const LONG: usize = 9000;
/// Past this many characters the example queries are left to `company_data`.
const EXAMPLES: usize = 5000;

struct Kept {
    at: Instant,
    /// When its tools were last updated.
    updated: String,
    text: String,
}
static KEPT: LazyLock<Mutex<HashMap<String, Kept>>> = LazyLock::new(Mutex::default);

/// The list for the prompt, or empty when nothing is stored yet.
pub async fn block(db: &gtm_db::PgPool, co: &str) -> String {
    let updated: String = sqlx::query_scalar(
        "select count(*) || ' ' || coalesce(max(last_sync_at)::text, '') from wh.sources where company_id::text = $1",
    )
    .bind(co)
    .fetch_one(db)
    .await
    .unwrap_or_default();
    let had = KEPT.lock().ok().and_then(|k| {
        k.get(co).map(|k| {
            (
                k.text.clone(),
                k.at.elapsed() < KEEP && k.updated == updated,
            )
        })
    });
    if let Some((text, true)) = had {
        return text;
    }
    // Its own task: a slow count still ends, for the next question.
    let (d, c) = (db.clone(), co.to_owned());
    let count = tokio::spawn(async move {
        let v = gtm_areas::wh::ask::tables(&d, &c)
            .await
            .inspect_err(|e| eprintln!("[data list] {c}: {e}"))
            .ok()?;
        let tz = gtm_areas::b::schedules::company_tz(&d, &c).await;
        let text = said(&v, &tz);
        if let Ok(mut k) = KEPT.lock() {
            let text = text.clone();
            k.insert(
                c,
                Kept {
                    at: Instant::now(),
                    updated,
                    text,
                },
            );
        }
        Some(text)
    });
    match tokio::time::timeout(WAIT, count).await {
        Ok(Ok(Some(text))) => text,
        _ => had.map(|h| h.0).unwrap_or_default(),
    }
}

/// The list in words, from what `company_data` gives.
fn said(v: &Value, tz: &str) -> String {
    let list = v["tableList"].as_array().map_or(&[][..], Vec::as_slice);
    if list.is_empty() {
        return String::new();
    }
    let lines = |columns: bool| -> String {
        list.iter()
            .map(|t| {
                let s = |k: &str| t[k].as_str().unwrap_or("");
                // "1204, 2026-01-02 to 2026-12-29": the days only.
                let days = s("rows")
                    .split_once(", ")
                    .map_or(String::new(), |d| format!(" ({})", d.1));
                let mut line = format!("- {}{days}: {}", s("table"), s("what"));
                if columns {
                    let names: Vec<&str> = s("columns")
                        .split(", ")
                        .filter_map(|c| c.split(' ').next())
                        .collect();
                    line = format!("{line}. Columns: {}", names.join(", "));
                }
                line
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mut tables = lines(true);
    if tables.chars().count() > LONG {
        tables = format!("{}\n(company_data has their columns.)", lines(false));
    }
    // What the other tools hold, by kind, with the names each kind goes by.
    let kinds: Vec<String> = v["tool_records"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|k| {
            let more = if k["is_partial"] == true {
                ", the tool has more"
            } else {
                ""
            };
            format!(
                "  - tool_name '{}', record_type '{}' ({}{more}): {}",
                k["tool_name"].as_str().unwrap_or(""),
                k["record_type"].as_str().unwrap_or(""),
                k["n"],
                k["fields"].as_str().unwrap_or("")
            )
        })
        .collect();
    for l in v["stillComing"].as_array().into_iter().flatten() {
        tables.push_str(&format!("\n- {}", l["say"].as_str().unwrap_or("")));
    }
    if !kinds.is_empty() {
        let mut all = kinds.join("\n");
        if all.chars().count() > LONG {
            all = kinds
                .iter()
                .map(|k| k.split("): ").next().unwrap_or("").to_owned() + ")")
                .collect::<Vec<_>>()
                .join("\n");
        }
        tables.push_str(&format!(
            "\nIn wh_mart.fct_tool_record, fields holds:\n{all}"
        ));
    }
    // How the tables go together and questions that work, for what is held. Long lists leave the examples to company_data.
    let g = &v["guide"];
    let mut guide = String::new();
    let joins: Vec<&str> = g["joins"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if !joins.is_empty() {
        guide.push_str(&format!(
            "\nHow they go together:\n- {}",
            joins.join("\n- ")
        ));
    }
    let examples: Vec<String> = g["examples"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| {
            format!(
                "- {} {}",
                e["question"].as_str().unwrap_or(""),
                e["sql"].as_str().unwrap_or("")
            )
        })
        .collect();
    if !examples.is_empty() {
        let all = examples.join("\n");
        if all.chars().count() <= EXAMPLES {
            guide.push_str(&format!(
                "\nQueries that work, to start from (change the days and names to fit):\n{all}"
            ));
        } else {
            guide.push_str("\n(company_data has example queries.)");
        }
    }
    if let Some(c) = g["counting"].as_str() {
        guide.push_str(&format!("\nHow this company counts: {c}"));
    }
    format!(
        "The company's own numbers, ready for ask_data (no need to look the tables up first). These hold something now, with the days they cover; company_data says which others are empty:\n{tables}{guide}\nHow to ask: {} The company's timezone is {tz}.",
        gtm_areas::wh::ask::RULES
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn short_and_whole() {
        let t = |n: usize| {
            let l: Vec<Value> = (0..n)
                .map(|i| json!({ "table": format!("wh_mart.t{i}"), "what": "one thing", "rows": "12, 2026-01-02 to 2026-12-29", "columns": "date_day date, spend numeric, name" }))
                .collect();
            said(&json!({ "tableList": l }), "America/New_York")
        };
        assert_eq!(t(0), "");
        let k = said(
            &json!({ "tableList": [{ "table": "wh_mart.fct_tool_record", "what": "x", "rows": "3", "columns": "fields" }],
            "tool_records": [{ "tool_name": "Pipedrive", "record_type": "deals", "n": 3, "is_partial": true, "fields": "id, status, value" }] }),
            "America/New_York",
        );
        assert!(k.contains("tool_name 'Pipedrive', record_type 'deals' (3, the tool has more): id, status, value"), "{k}");
        assert!(t(1).contains(
            "- wh_mart.t0 (2026-01-02 to 2026-12-29): one thing. Columns: date_day, spend, name\n"
        ));
        let many = t(200);
        assert!(!many.contains("Columns:") && many.contains("company_data has their columns"));
    }
}
