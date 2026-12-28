//! The first run's server side. What the person says matters most is a normal chat message to their own AI (`chief.ask`);
//! `context` tells the AI where things stand in that first conversation. Nothing here writes words as the agent.
//!
//! Also `frame.addCompany`: a second company from the company menu, made, switched to, and set up with the same first
//! run.
use super::{AR, Cx, bad, g, sv};
use gtm_areas::b::{records, site_rest};
use gtm_areas::toolkit::js;
use serde_json::{Value, json};

pub const NAMES: &[&str] = &["frame.addCompany"];

pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    match name {
        "frame.addCompany" => add_company(cx, b).await,
        _ => Err(super::AErr::Other(format!("no action {name}"))),
    }
}

/// What the AI is told when the message is the person's answer to "What matters most this quarter?" and opens the chat;
/// empty for every other message.
pub async fn context(db: &gtm_db::PgPool, co: &str, ask: &str, said: &str) -> String {
    if !said.trim().is_empty() {
        return String::new();
    }
    let welcome: Value = records::of_kind(db, co, "setup.chief.welcome")
        .await
        .ok()
        .and_then(|r| r.first().and_then(|r| r.doc.get("value").cloned()))
        .unwrap_or(Value::Null);
    let goal = sv(&welcome["goal"]);
    if goal.trim().is_empty() || goal.trim() != ask.trim() {
        return String::new();
    }
    let connected: Vec<String> = sqlx::query_scalar(
        "select tool_key from connections where company_id::text = $1 and status = 'active' order by 1",
    )
    .bind(co)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    let reading: Option<(i64, i64)> = sqlx::query_as(
        "select coalesce((doc->'value'->>'done')::bigint, 0), coalesce((doc->'value'->>'total')::bigint, 0)
           from wh.records where company_id::text = $1 and kind = $2 and key = '=' and coalesce(doc->'value'->>'state', '') <> 'done'",
    )
    .bind(co)
    .bind(site_rest::KIND)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .filter(|(_, total)| *total > 0);
    words(
        &connected,
        &sv(&welcome["crm"]),
        gtm_areas::b::coworker::data_ready(co),
        reading,
    )
}

fn words(connected: &[String], crm: &str, data: bool, reading: Option<(i64, i64)>) -> String {
    let mut out = vec![
        "This is your first conversation. The person just set up the app: you read their website, they checked the \
         profile above, and you asked what matters most to them this quarter. Their message is the answer. They know \
         their own website, so think past it: respond to the goal itself, the way a sharp chief of staff who has done \
         this before would, and move it forward in this message."
            .to_owned(),
        if connected.is_empty() {
            "Nothing is connected yet.".to_owned()
        } else {
            format!("Connected: {}.", connected.join(", "))
        },
    ];
    if !matches!(crm, "" | "none" | "other") && !connected.iter().any(|c| c.starts_with(crm)) {
        out.push(format!("They use {crm} as their CRM; it isn't connected."));
    }
    if !data {
        out.push("There is no key for paid search and company data yet.".to_owned());
    }
    out.push(
        "Bring up a connection or a key only if this goal needs it now; most first steps don't."
            .to_owned(),
    );
    if let Some((done, total)) = reading {
        out.push(format!(
            "The rest of their site is still being read in the background ({done} of {total} more pages)."
        ));
    }
    out.join(" ")
}

/// `frame.addCompany { name? }` → `{ id }`: a new company of the person's, in the same group as the one they're in,
/// switched to at once. It opens with the Chief's first run (no website yet), like the first company did. One added
/// before and left halfway is opened again instead of making another.
async fn add_company(cx: &Cx<'_>, b: &Value) -> AR {
    let Some(user) = cx.user_id() else {
        return Err(bad("Sign in first"));
    };
    let name = js::slice(js::trim(&sv(g(b, "name"))), 80);
    let hv = |k: &str| cx.h.get(k).and_then(|v| v.to_str().ok()).unwrap_or("");
    if name.is_empty()
        && let Some(id) = gtm_auth::own::unfinished_companies(cx.db(), user)
            .await?
            .into_iter()
            .next()
    {
        gtm_auth::own::switch_company(cx.db(), hv("cookie"), hv("authorization"), &id).await?;
        return Ok(json!({ "ok": true, "id": id }));
    }
    let name = if name.is_empty() {
        gtm_auth::own::NEW_COMPANY.to_owned()
    } else {
        name
    };
    let mut tx = cx.db().begin().await?;
    let id: String = sqlx::query_scalar(
        "insert into workspaces (name, owner_email, agents, group_id)
         select $1, $2, $3, (select group_id from workspaces where id = $4::uuid) returning id::text",
    )
    .bind(&name)
    .bind(cx.s.user.email.to_lowercase())
    .bind(gtm_auth::own::AGENT_KEYS.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>())
    .bind(cx.co())
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(user)
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    gtm_auth::own::switch_company(cx.db(), hv("cookie"), hv("authorization"), &id).await?;
    Ok(json!({ "ok": true, "id": id }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_conversation_says_only_what_is_true() {
        let t = words(&[], "hubspot", false, Some((40, 180)));
        assert!(t.contains("Nothing is connected yet."), "{t}");
        assert!(t.contains("They use hubspot"), "{t}");
        assert!(t.contains("no key for paid search"), "{t}");
        assert!(t.contains("40 of 180"), "{t}");
        let t = words(
            &["hubspot".into(), "linkedin".into()],
            "hubspot",
            true,
            None,
        );
        assert!(t.contains("Connected: hubspot, linkedin."), "{t}");
        assert!(
            !t.contains("isn't connected")
                && !t.contains("no key")
                && !t.contains("still being read"),
            "{t}"
        );
        assert!(!words(&[], "none", true, None).contains("CRM"));
    }
}
