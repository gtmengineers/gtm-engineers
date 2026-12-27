//! Two small pieces the Outbound routes call from elsewhere in Node, kept here so other areas' files stay untouched:
//! `createPlayThread` (Node `agent/agent.ts`) and `pickTemplate` (Node `plays/templates.ts`).

use super::{Result, s};
use crate::plays::{engine, templates};
use serde_json::{Value, json};
use sqlx::PgPool;

async fn append(db: &PgPool, thread: &str, role: &str, content: &Value) -> Result<()> {
    sqlx::query("insert into agent_messages (thread_id, role, content) values ($1::uuid, $2, $3)")
        .bind(thread)
        .bind(role)
        .bind(content)
        .execute(db)
        .await?;
    Ok(())
}

/// The play's Assistant thread: the opening (if any), then its first question, or "Set up …" when none is left.
pub async fn create_play_thread(
    db: &PgPool,
    ws: &str,
    play_id: &str,
    opening: Option<&str>,
) -> Result<String> {
    let play = engine::get_play(db, play_id).await?;
    let id: String = sqlx::query_scalar("insert into agent_threads (workspace_id, play_id) values ($1::uuid, $2::uuid) returning id::text")
        .bind(ws)
        .bind(play_id)
        .fetch_one(db)
        .await?;
    if let Some(o) = opening {
        append(db, &id, "user", &json!([{ "type": "text", "text": o }])).await?;
    }
    let t = templates::get(&s(&play["template"]))
        .ok_or_else(|| super::Error::Say("No such play".into()))?;
    let mut d = t.description.chars();
    let desc = d
        .next()
        .map(|c| c.to_lowercase().collect::<String>())
        .unwrap_or_default()
        + d.as_str();
    let what = format!("“{}”: {desc}", t.name);
    let Some(first) = engine::next_question(&play) else {
        let text = format!(
            "{} {what} It uses your ICP from setup. Ask me to change any step.",
            if opening.is_some() {
                "I set that up as"
            } else {
                "Set up"
            }
        );
        append(
            db,
            &id,
            "assistant",
            &json!([{ "type": "text", "text": text }]),
        )
        .await?;
        return Ok(id);
    };
    let intro = format!(
        "{} {what} I already know your ICP; a couple of questions about this play.",
        if opening.is_some() {
            "I'll set that up as"
        } else {
            "Let's set up"
        }
    );
    let tool = format!(
        "toolu_play_{}",
        crate::toolkit::js::slice(&id.replace('-', ""), 16)
    );
    let mut input = first.clone();
    input["multi"] = json!(crate::toolkit::js::truthy(&first["multi"]));
    append(db, &id, "assistant", &json!([{ "type": "text", "text": intro }, { "type": "tool_use", "id": tool, "name": "ask_user", "input": input }])).await?;
    sqlx::query(
        "update agent_threads set pending = $2, status = 'waiting_user' where id::text = $1",
    )
    .bind(&id)
    .bind(json!({ "tool_use_id": tool, "name": "ask_user", "input": input, "partial": [] }))
    .execute(db)
    .await?;
    Ok(id)
}

/// Home's composer: the template a description most likely means.
pub fn pick_template(text: &str) -> &'static str {
    let t = text.to_lowercase();
    let has = |p: &str| regex::Regex::new(p).expect("re").is_match(&t);
    if has("hiring|job post|open role") {
        "hiring"
    } else if has("fund|raised|news") {
        "funding_news"
    } else if has("job change|changed jobs|champion|moved") {
        if has("crm|hygiene|update") {
            "crm_jobs"
        } else {
            "champions"
        }
    } else if has("inbound|form|demo request|lead comes in") {
        "inbound"
    } else if has("meeting|pre-call|precall|call prep") {
        "precall"
    } else if has("lookalike|like our|similar to") {
        "lookalikes"
    } else if has("score|tier|prioriti") {
        "scoring"
    } else if has("website|domain list|csv|upload") {
        "websites"
    } else if has("personali[sz]") {
        "personalised"
    } else {
        "tam"
    }
}
