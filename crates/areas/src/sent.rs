//! What an uncertain external action's own record becomes once a person says what happened: "It went out"
//! marks the draft, item or post as sent; "It didn't go out" puts it back to where a person says yes again. Never a
//! send here: the next explicit yes does that, through its claim.
use gtm_db::effects::{self, Act, Fail, Key, Who};
use serde_json::{Value, json};
use sqlx::PgPool;

/// The standing rule for CRM writes the app makes on its own: off until an owner
/// switches it on.
pub const CRM_RULE: &str = "crm.write";
/// A change made through a tool the team added (an MCP server).
pub const TOOL_KIND: &str = "tool.call";

/// One action on a connected tool (a Slack message, a CRM write) that changes something there: claimed first, tried
/// once, its answer saved. A tool's own "no" is a refusal; a lost answer is unsure. It goes
/// exactly as passed.
#[allow(clippy::too_many_arguments)]
pub async fn on_tool(
    c: &gtm_connections::actions::Conn<'_>,
    slug: &str,
    args: &Value,
    kind: &str,
    target: &str,
    revision: &str,
    who: &Who,
    what: &str,
) -> Result<Act, sqlx::Error> {
    effects::act(
        c.db,
        &Key::new(c.company, kind, target, revision),
        who,
        what,
        args,
        |_| async move {
            let v = c.run(slug, args).await.map_err(Fail::from_text)?;
            let id = [&v["id"], &v["ts"], &v["message"]["ts"]]
                .into_iter()
                .find_map(|x| x.as_str().map(str::to_owned));
            Ok((id, v))
        },
    )
    .await
}

/// A question in Work before the app changes something outside on its own: one card per `id`. Answered with "no" (or
/// already allowed), it isn't asked again for a week.
pub struct Ask<'a> {
    pub id: &'a str,
    pub agent: &'a str,
    pub title: &'a str,
    pub sub: &'a str,
    /// (label, action name, its body, what the card says after)
    pub yes: (&'a str, &'a str, Value, &'a str),
    pub other: (&'a str, &'a str, Value, &'a str),
}
pub async fn ask(db: &PgPool, company: &str, a: &Ask<'_>) -> Result<(), sqlx::Error> {
    let act = |x: &(&str, &str, Value, &str)| {
        if x.1.is_empty() {
            json!({ "kind": "done", "say": x.3 })
        } else {
            json!({ "kind": "action", "name": x.1, "body": x.2, "say": x.3 })
        }
    };
    sqlx::query(
        "insert into needs_attention (company_id, id, agent, grp, title, sub, primary_action, secondary_action, source, action, alt_action)
           values ($1::uuid, $2, $3, 'needs', $4, $5, $6, $7, $2, $8, $9)
         on conflict (company_id, id) do update set grp = 'needs', done_at = null, title = excluded.title, sub = excluded.sub,
           primary_action = excluded.primary_action, secondary_action = excluded.secondary_action,
           action = excluded.action, alt_action = excluded.alt_action
         where (needs_attention.grp <> 'done' or needs_attention.done_at < now() - interval '7 days')
           and (needs_attention.grp, needs_attention.title, needs_attention.sub, needs_attention.action) is distinct from ('needs', excluded.title, excluded.sub, excluded.action)",
    )
    .bind(company)
    .bind(a.id)
    .bind(a.agent)
    .bind(a.title)
    .bind(a.sub)
    .bind(json!({ "label": a.yes.0 }))
    .bind(json!({ "label": a.other.0 }))
    .bind(act(&a.yes))
    .bind(act(&a.other))
    .execute(db)
    .await?;
    Ok(())
}

/// May this exact CRM write go out: the standing rule is on, or a person said yes to this write?
pub async fn crm_allowed(db: &PgPool, company: &str, once: &str) -> Result<bool, sqlx::Error> {
    Ok(effects::rule_on(db, company, CRM_RULE).await?
        || effects::rule_on(db, company, &once_rule(once)).await?)
}
/// The one-time yes for one write (its content hash).
pub fn once_rule(once: &str) -> String {
    format!("{CRM_RULE}:once:{once}")
}

/// A person allowed one CRM write that waited for it (`run`): do it now, or let its worker pick it up.
pub async fn allowed(db: &PgPool, company: &str, run: &Value) -> Result<(), sqlx::Error> {
    let id = run["id"].as_str().unwrap_or("");
    match run["kind"].as_str() {
        Some("reply") => {
            if let Err(e) = crate::outbound::replies::to_crm(db, company, id).await {
                eprintln!("reply {id} to the CRM: {e}");
            }
        }
        Some("form") => crate::abm_lp::serve::form_crm_again(db, company, id).await?,
        Some("forms") => crate::abm_lp::serve::release_held(db, company, id).await?,
        Some("abm") => crate::abm_flow::sync::kick(db, company).await,
        _ => {}
    }
    Ok(())
}

pub async fn resolved(
    db: &PgPool,
    company: &str,
    kind: &str,
    target: &str,
    went_out: bool,
) -> Result<(), sqlx::Error> {
    match kind {
        crate::abm::plays::SEND_KIND => {
            sqlx::query(
                "update abm_actions set status = case when $3 then 'sent' else 'review' end, error = null,
                   sent_at = case when $3 then coalesce(sent_at, now()) end
                  where id = $1 and company_id = $2 and status in ('unknown', 'sending')",
            )
            .bind(target)
            .bind(company)
            .bind(went_out)
            .execute(db)
            .await?;
        }
        crate::outbound::goes::REPLY if went_out => {
            if let Err(e) = crate::outbound::replies::it_went(db, company, target).await {
                eprintln!("reply {target} after its check: {e}");
            }
        }
        TOOL_KIND => {
            sqlx::query("update added_tool_calls c set state = case when $4 then 'done' else 'failed' end, error = null from external_actions x
                          where x.company_id = $1::uuid and x.kind = $2 and x.target = $3 and c.id::text = x.revision and c.company_id = x.company_id and c.state = 'unknown'")
                .bind(company)
                .bind(kind)
                .bind(target)
                .bind(went_out)
                .execute(db)
                .await?;
        }
        crate::meta::publish::WRITE_KIND => {
            sqlx::query("update ad_writes set status = case when $3 then 'done' else 'failed' end, error = null, done_at = now() where id::text = $1 and company_id::text = $2 and status in ('unknown', 'running')")
                .bind(target)
                .bind(company)
                .bind(went_out)
                .execute(db)
                .await?;
        }
        crate::abm_lp::serve::FORM_KIND => {
            sqlx::query("update abm_lp_forms set hubspot = case when $3 then 'sent' else 'failed' end where id = $1 and company_id = $2 and hubspot = 'unknown'")
                .bind(target)
                .bind(company)
                .bind(went_out)
                .execute(db)
                .await?;
        }
        crate::outbound::bookings::REMINDER => {
            sqlx::query("update outbound_reminders set status = case when $2 then 'sent' else 'due' end where booking_id::text = split_part($1, ':', 1) and kind = split_part($1, ':', 2) and status = 'unknown'")
                .bind(target)
                .bind(went_out)
                .execute(db)
                .await?;
        }
        crate::abm_flow::mail::MAIL_KIND => {
            let r = crate::abm_flow::store::mutate(db, company, |doc| {
                for m in doc["mail"].as_array_mut().into_iter().flatten() {
                    if m["id"] == target && (m["status"] == "unknown" || m["status"] == "approved")
                    {
                        m["status"] = json!(if went_out { "sent" } else { "waiting" });
                        if let Some(o) = m.as_object_mut() {
                            o.shift_remove("note");
                        }
                    }
                }
            })
            .await;
            if let Err(e) = r {
                eprintln!("mail item {target} after its check: {}", e.message());
            }
        }
        _ => {}
    }
    Ok(())
}
