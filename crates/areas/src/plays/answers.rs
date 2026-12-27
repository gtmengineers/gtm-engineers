//! Set-up answers as a person or an AI gives them, and who a play is for (the chat-first app's additions to
//! `pipeline/plays/engine.ts` setInputs: normalizeAnswers and the play's ICP). The engine's `set_inputs`
//! does the saving; this goes in front of it.

use super::engine::{icp_inputs, set_inputs};
use crate::outbound::icp_pick::{NO_ICP, icp_by_id};
use crate::outbound::{Error, Result};
use serde_json::{Map, Value, json};
use sqlx::PgPool;

const LIST_FIELDS: [&str; 4] = ["countries", "personas", "roles", "exclusions"];

fn num(s: &str) -> Value {
    crate::toolkit::js::jnum(s.replace(',', "").parse::<f64>().unwrap_or(f64::NAN))
}

/// An option's own text ("51 to 200", "US and Canada") or a comma list becomes the fields the steps read.
pub fn normalize_answers(patch: Map<String, Value>) -> Map<String, Value> {
    let mut out = patch;
    if let Some(Value::String(e)) = out.get("employees").cloned() {
        let range = regex::Regex::new(r"(\d[\d,]*)\s*(?:to|-|–)\s*(\d[\d,]*)").expect("re");
        let plus = regex::Regex::new(r"(\d[\d,]*)\s*\+").expect("re");
        if let Some(m) = range.captures(&e) {
            out.insert("employees_min".into(), num(&m[1]));
            out.insert("employees_max".into(), num(&m[2]));
        } else if let Some(m) = plus.captures(&e) {
            out.insert("employees_min".into(), num(&m[1]));
            out.insert("employees_max".into(), json!(100_000));
        } else if regex::Regex::new(r"(?i)not sure|suggest")
            .expect("re")
            .is_match(&e)
        {
            out.insert("employees_min".into(), json!(11));
            out.insert("employees_max".into(), json!(200));
        }
        out.shift_remove("employees");
    }
    let digits = regex::Regex::new(r"^\d[\d,]*$").expect("re");
    for k in ["employees_min", "employees_max"] {
        if let Some(Value::String(v)) = out.get(k).cloned() {
            let v = crate::toolkit::js::trim(&v);
            if digits.is_match(v) {
                out.insert(k.into(), num(v));
            }
        }
    }
    for k in LIST_FIELDS {
        let Some(Value::String(v)) = out.get(k).cloned() else {
            continue;
        };
        let v = crate::toolkit::js::trim(&v).to_owned();
        let country = match v.to_lowercase().as_str() {
            "us and canada" if k == "countries" => Some(json!(["United States", "Canada"])),
            "uk and eu" if k == "countries" => Some(json!(["United Kingdom", "European Union"])),
            "anywhere" | "keep it global" if k == "countries" => Some(json!([])),
            _ => None,
        };
        let list = country.unwrap_or_else(|| {
            json!(
                regex::Regex::new(r"\s*,\s*")
                    .expect("re")
                    .split(&v)
                    .filter(|x| !x.is_empty())
                    .collect::<Vec<_>>()
            )
        });
        out.insert(k.into(), list);
    }
    out
}

/// Saves answers (normalized), and a new ICP for the play: its titles, size, country and industry replace the old
/// ICP's (answers given now still win). Who it's for travels with the steps (spec.icp_id).
pub async fn set_answers(
    db: &PgPool,
    id: &str,
    patch: Map<String, Value>,
) -> Result<(Value, bool, Option<String>)> {
    let mut patch = normalize_answers(patch);
    let play = super::engine::get_play(db, id).await?;
    let ws = play["workspace_id"].as_str().unwrap_or("").to_owned();
    let icp_id = patch
        .get("icp_id")
        .filter(|v| crate::toolkit::js::truthy(v))
        .cloned();
    if let Some(icp_id) = icp_id
        && (icp_id != play["inputs"]["icp_id"] || patch.contains_key("_refresh"))
    {
        let want = crate::toolkit::js::string(&icp_id);
        let icp = if want == NO_ICP {
            None
        } else {
            icp_by_id(db, &ws, &want).await?
        };
        if want != NO_ICP && icp.is_none() {
            return Err(Error::Say("Unknown ICP".into()));
        }
        if let Some(icp) = icp {
            let mut merged = icp_inputs(&icp["fields"]);
            merged.extend(std::mem::take(&mut patch));
            patch = merged;
        }
        patch.shift_remove("_refresh");
        patch.insert(
            "icp_at".into(),
            json!(
                chrono::Utc::now()
                    .format("%Y-%m-%dT%H:%M:%S%.3fZ")
                    .to_string()
            ),
        );
    }
    let (mut out, ready, summary) = set_inputs(db, id, patch).await?;
    if crate::toolkit::js::truthy(&out["inputs"]["icp_id"]) {
        sqlx::query("update plays set spec = coalesce(spec, '{}'::jsonb) || jsonb_build_object('icp_id', inputs->'icp_id') where id::text = $1")
            .bind(id)
            .execute(db)
            .await?;
        out = super::engine::get_play(db, id).await?;
    }
    Ok((out, ready, summary))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn m(v: Value) -> Map<String, Value> {
        v.as_object().cloned().expect("object")
    }
    #[test]
    fn answers_become_fields() {
        let out = normalize_answers(m(
            json!({ "employees": "51 to 200", "countries": "US and Canada", "personas": "COO, Head of Ops" }),
        ));
        assert_eq!(
            Value::Object(out),
            json!({ "countries": ["United States", "Canada"], "personas": ["COO", "Head of Ops"], "employees_min": 51, "employees_max": 200 })
        );
        let out = normalize_answers(m(json!({ "employees": "1,000+" })));
        assert_eq!(out["employees_min"], json!(1000));
        assert_eq!(out["employees_max"], json!(100_000));
    }
}
