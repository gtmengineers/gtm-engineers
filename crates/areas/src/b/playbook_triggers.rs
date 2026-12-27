//! The little of the app's triggers (`pipeline/b/playbook-jobs.ts` triggerRows/whenOf, `pipeline/b/triggers.ts`
//! hookUrl) a playbook needs to show its "When something happens": the trigger rows, the trigger as the screens show
//! it and the webhook address. Kept exactly like the app's so the triggers port can take these over when they're joined.
use super::R;
use crate::toolkit::js;
use chrono::{DateTime, Utc};
use serde_json::{Map, Value, json};
use sha2::Digest;
use sqlx::{PgPool, Row};

/// One trigger with its page's last look and its last run (the app's `TriggerRow`).
#[derive(Debug, Clone)]
pub struct TriggerRow {
    pub id: String,
    pub name: String,
    /// The playbook it runs (`then_do->>'id'`).
    pub pid: Option<String>,
    pub then_do: Value,
    pub event: String,
    pub filters: Value,
    pub checked_at: Option<DateTime<Utc>>,
    pub changed_at: Option<DateTime<Utc>>,
    pub error: Option<String>,
    pub daily_cap: i32,
    pub budget_id: Option<String>,
    pub enabled: bool,
    pub last: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// A company's triggers (all, or the ones that run these playbooks), oldest first.
pub async fn trigger_rows(
    db: &PgPool,
    company: &str,
    playbooks: Option<&[String]>,
) -> R<Vec<TriggerRow>> {
    let sql = format!(
        "select t.id, t.name, t.then_do, t.then_do->>'id' as pid, t.event, t.filters, t.daily_cap, t.budget_id, t.enabled, t.created_at,
                (select note from trigger_runs r where r.company_id = t.company_id and r.trigger_id = t.id order by at desc limit 1) as last,
                w.checked_at, w.changed_at, w.error
           from agent_triggers t left join page_watches w on w.company_id = t.company_id and w.trigger_id = t.id
          where t.company_id = $1::uuid {} order by t.created_at",
        if playbooks.is_some() {
            "and t.then_do->>'kind' = 'playbook' and t.then_do->>'id' = any($2)"
        } else {
            ""
        }
    );
    let mut q = sqlx::query(&sql).bind(company);
    if let Some(p) = playbooks {
        q = q.bind(p.to_vec());
    }
    let rows = q.fetch_all(db).await?;
    Ok(rows
        .iter()
        .map(|r| TriggerRow {
            id: r.get("id"),
            name: r.get("name"),
            pid: r.get("pid"),
            then_do: r.get("then_do"),
            event: r.get("event"),
            filters: r.get("filters"),
            checked_at: r.get("checked_at"),
            changed_at: r.get("changed_at"),
            error: r.get("error"),
            daily_cap: r.get("daily_cap"),
            budget_id: r.get("budget_id"),
            enabled: r.get("enabled"),
            last: r.get("last"),
            created_at: r.get("created_at"),
        })
        .collect())
}

/// A trigger as the screens show it: the event, its filters, the address (webhooks, replies) or page, limits, last.
pub fn when_of(t: &TriggerRow, hook: Option<&str>) -> Value {
    let f = if t.filters.is_null() {
        json!({})
    } else {
        t.filters.clone()
    };
    let mut m = Map::new();
    m.insert("event".into(), json!(t.event));
    let len_truthy = |v: &Value| match v {
        Value::Array(a) => !a.is_empty(),
        Value::String(s) => !s.is_empty(),
        _ => false,
    };
    if len_truthy(&f["stages"]) {
        m.insert("stages".into(), f["stages"].clone());
    }
    if js::truthy(&f["minAmount"]) {
        m.insert("minAmount".into(), f["minAmount"].clone());
    }
    if let Some(h) = hook.filter(|h| !h.is_empty()) {
        m.insert("url".into(), json!(h));
    } else if t.event == "page.changed" && js::truthy(&f["url"]) {
        m.insert("url".into(), f["url"].clone());
    }
    if t.event == "page.changed" {
        if js::truthy(&f["paid"]) {
            m.insert("paid".into(), json!(true));
        }
        let mut page = Map::new();
        if let Some(c) = t.checked_at {
            page.insert("checkedAt".into(), json!(super::iso(c)));
        }
        if let Some(c) = t.changed_at {
            page.insert("changedAt".into(), json!(super::iso(c)));
        }
        if let Some(e) = t.error.as_ref().filter(|e| !e.is_empty()) {
            page.insert("error".into(), json!(e));
        }
        m.insert("page".into(), Value::Object(page));
    }
    if js::truthy(&f["contains"]) {
        m.insert("contains".into(), f["contains"].clone());
        if js::truthy(&f["field"]) {
            m.insert("field".into(), f["field"].clone());
        }
    }
    if len_truthy(&f["intents"]) {
        m.insert("intents".into(), f["intents"].clone());
    }
    m.insert("dailyCap".into(), json!(t.daily_cap));
    m.insert("budgetId".into(), json!(t.budget_id));
    m.insert("enabled".into(), json!(t.enabled));
    if let Some(l) = t.last.as_ref().filter(|l| !l.is_empty()) {
        m.insert("last".into(), json!(l));
    }
    Value::Object(m)
}

/// `publicUrl()`: PUBLIC_URL when it's a plain origin, else this install's own address (APP_URL).
pub fn public_url() -> String {
    let p = std::env::var("PUBLIC_URL").unwrap_or_default();
    let p = js::trim(&p).trim_end_matches('/').to_owned();
    let plain = (p.starts_with("http://") || p.starts_with("https://"))
        && p.split_once("://").is_some_and(|(_, h)| {
            !h.is_empty() && !h.contains('/') && !h.chars().any(char::is_whitespace)
        });
    if plain {
        return p;
    }
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let u = env("APP_URL")
        .or_else(|| env("NEXT_PUBLIC_APP_URL"))
        .unwrap_or_else(|| {
            format!(
                "http://localhost:{}",
                env("PORT").unwrap_or_else(|| "3000".into())
            )
        });
    u.strip_suffix('/').map_or(u.clone(), str::to_owned)
}

/// The webhook address of a trigger (`fresh` makes a new one); one is made the first time it's asked for.
pub async fn hook_url(db: &PgPool, company: &str, id: &str, fresh: bool) -> R<String> {
    use crate::abm_linkedin::util;
    let row: Option<Option<String>> = sqlx::query_scalar(
        "select hook_sealed from agent_triggers where company_id = $1::uuid and id = $2",
    )
    .bind(company)
    .bind(id)
    .fetch_optional(db)
    .await?;
    let Some(sealed) = row else {
        return Err(super::Error::Other("That trigger is gone".into()));
    };
    let key = util::abm_key_from_env();
    let mut token = if fresh {
        None
    } else {
        util::unseal(
            &key,
            &super::triggers::hook_ctx(company, id),
            sealed.as_deref(),
        )
        .and_then(|v| v.as_str().map(str::to_owned))
    };
    if token.is_none() {
        use base64::Engine;
        let t = format!(
            "th_{}",
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(util::rand_bytes::<24>())
        );
        let hash = hex::encode(sha2::Sha256::digest(t.as_bytes()));
        let sealed = util::seal(&key, &super::triggers::hook_ctx(company, id), &json!(t))
            .map_err(|e| super::Error::Other(e.to_string()))?;
        sqlx::query("update agent_triggers set hook_hash = $3, hook_sealed = $4, updated_at = now() where company_id = $1::uuid and id = $2")
            .bind(company)
            .bind(id)
            .bind(hash)
            .bind(sealed)
            .execute(db)
            .await?;
        token = Some(t);
    }
    Ok(format!(
        "{}/api/hooks/{}",
        public_url(),
        token.unwrap_or_default()
    ))
}
