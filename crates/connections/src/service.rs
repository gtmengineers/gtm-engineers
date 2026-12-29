//! Connect, statuses, disconnect, the backup check and webhook events (live app `composio.ts`). Composio's
//! `user_id` is our company id, so one teammate connecting HubSpot connects it for the whole company.

use crate::{
    AfterChange, ConnectError, Status,
    composio::{Client, enc},
    keys,
    tools::{self, Via},
};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};

pub struct Service<'a> {
    pub db: &'a PgPool,
    /// Composio's address (`COMPOSIO_BASE_URL`).
    pub base: String,
    /// Our app's own address, for the sign-in return and the webhook (`APP_URL`).
    pub app_url: String,
    pub after: &'a dyn AfterChange,
}

/// Composio's ready-made sign-in setting per (key, toolkit), found or made once. Bounded.
fn auth_cache() -> &'static Mutex<HashMap<(String, String), String>> {
    static C: OnceLock<Mutex<HashMap<(String, String), String>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(HashMap::new()))
}

impl Service<'_> {
    async fn client(&self, company: &str) -> Result<Client, ConnectError> {
        let key = keys::for_company(self.db, company)
            .await?
            .ok_or(ConnectError::NotConfigured)?;
        Ok(Client::new(&self.base, &key.value))
    }

    /// The sign-in setting for a tool: the server's white-label one, else Composio's managed one (found or made).
    pub async fn auth_config(
        &self,
        c: &Client,
        tool: &str,
    ) -> Result<Option<String>, ConnectError> {
        if let Some(own) = tools::auth_config_for(tool) {
            return Ok(Some(own));
        }
        let Some(slug) = tools::toolkit_for(tool) else {
            return Ok(None);
        };
        managed_auth_config(c, &slug).await
    }

    /// Start (or restart) connecting a tool: the sign-in link to send the person to.
    pub async fn connect(
        &self,
        company: &str,
        tool: &str,
        user: &str,
    ) -> Result<String, ConnectError> {
        let c = self.client(company).await?;
        if !matches!(tools::via(tool), Some(Via::Composio(_))) {
            return Err(ConnectError::NotComposio);
        }
        let auth = self
            .auth_config(&c, tool)
            .await?
            .ok_or(ConnectError::NoAuthConfig)?;
        let callback = format!(
            "{}/api/connections/callback?tool={}",
            self.app_url.trim_end_matches('/'),
            enc(tool)
        );
        let j = c.api("POST", "v3", "/connected_accounts/link", Some(&json!({ "auth_config_id": auth, "user_id": company, "callback_url": callback }))).await?;
        let url = j
            .get("redirect_url")
            .or_else(|| j.get("redirectUrl"))
            .and_then(Value::as_str)
            .unwrap_or("");
        if !url.starts_with("https://") {
            return Err(ConnectError::Refused("No sign-in link came back".into()));
        }
        sqlx::query(
            "insert into connections (company_id, tool_key, provider, account_id, status, connected_by, last_checked_at, last_error)
             values ($1::uuid, $2, 'composio', $3, 'initiated', $4, now(), null)
             on conflict (company_id, tool_key) do update set provider = 'composio', account_id = excluded.account_id, status = 'initiated',
               connected_by = excluded.connected_by, last_checked_at = now(), last_error = null",
        )
        .bind(company)
        .bind(tool)
        .bind(j.get("connected_account_id").and_then(Value::as_str))
        .bind(user)
        .execute(self.db)
        .await?;
        Ok(url.to_owned())
    }

    /// Pull a company's statuses from Composio. A working account wins over newer unfinished ones; accounts Composio
    /// no longer has count as revoked. All rows in one statement.
    pub async fn refresh(&self, company: &str) -> Result<Vec<String>, ConnectError> {
        let c = self.client(company).await?;
        let j = c
            .api(
                "GET",
                "v3",
                &format!("/connected_accounts?user_ids={}&limit=100", enc(company)),
                None,
            )
            .await?;
        let mut items: Vec<Value> = j
            .get("items")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let on = |x: &Value| {
            u8::from(
                Status::from_composio(x.get("status").and_then(Value::as_str).unwrap_or(""))
                    == Status::Active,
            )
        };
        let when = |x: &Value| {
            x.get("updated_at")
                .or_else(|| x.get("created_at"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned()
        };
        items.sort_by(|a, b| on(b).cmp(&on(a)).then_with(|| when(b).cmp(&when(a))));
        let (mut keys_, mut ids, mut sts, mut whys) = (vec![], vec![], vec![], vec![]);
        for it in &items {
            let slug = it
                .pointer("/toolkit/slug")
                .or_else(|| it.get("toolkit_slug"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let Some(key) = tools::key_for_toolkit(slug) else {
                continue;
            };
            if keys_.iter().any(|k: &String| k == key) {
                continue;
            }
            let st = Status::from_composio(it.get("status").and_then(Value::as_str).unwrap_or(""));
            let reason = it
                .get("status_reason")
                .and_then(Value::as_str)
                .unwrap_or("");
            let why = if st == Status::Active {
                None
            } else if reason.to_lowercase().contains("not complete") {
                Some("You didn't finish signing in · connect again".to_owned())
            } else if reason.is_empty() {
                None
            } else {
                Some(reason.chars().take(200).collect())
            };
            keys_.push(key.to_owned());
            ids.push(
                it.get("id")
                    .map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_owned))
                    .unwrap_or_default(),
            );
            sts.push(st.as_str().to_owned());
            whys.push(why);
        }
        // LinkedIn: the connector may say ACTIVE while LinkedIn refuses the sign-in; keep that verdict for the same
        // account until the hourly check says otherwise.
        let held = "excluded.status = 'active' and connections.tool_key = 'linkedin' and connections.account_id = excluded.account_id
                    and connections.account_info->'health'->>'ok' = 'false' and connections.account_info->'health'->>'for' = excluded.account_id";
        let mut tx = self.db.begin().await?;
        sqlx::query(&format!(
            "insert into connections (company_id, tool_key, provider, account_id, status, connected_at, last_checked_at, last_error)
             select $1::uuid, k, 'composio', a, s, case when s = 'active' then now() end, now(), w
               from unnest($2::text[], $3::text[], $4::text[], $5::text[]) as t(k, a, s, w)
             on conflict (company_id, tool_key) do update set provider = 'composio', account_id = excluded.account_id,
               status = case when {held} then 'expired' else excluded.status end,
               connected_at = case when excluded.status = 'active' then coalesce(connections.connected_at, now()) else connections.connected_at end,
               last_checked_at = now(), last_error = case when {held} then connections.last_error else excluded.last_error end
             where not (connections.provider = 'native' and connections.status = 'active')"
        ))
        .bind(company)
        .bind(&keys_)
        .bind(&ids)
        .bind(&sts)
        .bind(&whys)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "update connections set status = 'revoked', last_checked_at = now()
             where company_id::text = $1 and provider = 'composio' and status in ('active','initiated') and not (tool_key = any($2))",
        )
        .bind(company)
        .bind(&keys_)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        self.after.changed(company, &keys_).await;
        Ok(keys_)
    }

    /// Every tool's row for a company (refreshed from Composio first when asked; the last known state if that fails).
    pub async fn status(&self, company: &str, refresh: bool) -> Result<Vec<Value>, ConnectError> {
        if refresh {
            let _ = self.refresh(company).await;
        }
        let rows = sqlx::query(
            "select tool_key, provider, account_id, status, connected_by, connected_at, last_checked_at, last_error
             from connections where company_id::text = $1",
        )
        .bind(company)
        .fetch_all(self.db)
        .await?;
        let t = |r: &sqlx::postgres::PgRow, k: &str| {
            r.get::<Option<chrono::DateTime<chrono::Utc>>, _>(k)
                .map(|d| d.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
        };
        Ok(rows
            .iter()
            .map(|r| {
                json!({ "tool_key": r.get::<String, _>("tool_key"), "provider": r.get::<String, _>("provider"),
                        "account_id": r.get::<Option<String>, _>("account_id"), "status": r.get::<String, _>("status"),
                        "connected_by": r.get::<String, _>("connected_by"), "connected_at": t(r, "connected_at"),
                        "last_checked_at": t(r, "last_checked_at"), "last_error": r.get::<Option<String>, _>("last_error") })
            })
            .collect())
    }

    /// Remove the account at Composio and mark ours revoked (the row stays, so "Reconnect" knows what was there).
    pub async fn disconnect(&self, company: &str, tool: &str) -> Result<(), ConnectError> {
        let account: Option<Option<String>> = sqlx::query_scalar(
            "select account_id from connections where company_id::text = $1 and tool_key = $2",
        )
        .bind(company)
        .bind(tool)
        .fetch_optional(self.db)
        .await?;
        if let (Some(Some(id)), Ok(c)) = (account, self.client(company).await) {
            match c
                .api(
                    "DELETE",
                    "v3",
                    &format!("/connected_accounts/{}", enc(&id)),
                    None,
                )
                .await
            {
                Err(ConnectError::Refused(m)) if m.contains(" 404:") => {}
                other => {
                    other?;
                }
            }
        }
        sqlx::query("update connections set status = 'revoked', last_checked_at = now() where company_id::text = $1 and tool_key = $2")
            .bind(company)
            .bind(tool)
            .execute(self.db)
            .await?;
        self.after.changed(company, &[tool.to_owned()]).await;
        Ok(())
    }

    /// The backup check (`connections_refresh`): companies with a Composio connection, least recently checked first.
    pub async fn refresh_oldest(&self, limit: i64) -> Result<usize, ConnectError> {
        let ids: Vec<String> = sqlx::query_scalar(
            "select company_id from (select company_id::text, last_checked_at from connections where provider = 'composio'
               union all select company_id::text, last_checked_at from linkedin_people where status <> 'invited') x
             group by company_id order by min(coalesce(last_checked_at, 'epoch')) limit $1",
        )
        .bind(limit)
        .fetch_all(self.db)
        .await?;
        for id in &ids {
            if let Err(e) = self.refresh(id).await {
                eprintln!("connections refresh {id}: {e}");
            }
        }
        Ok(ids.len())
    }

    /// One verified webhook event: the account's row (a company tool, or a teammate's own LinkedIn) takes the new status.
    pub async fn handle_event(&self, evt: &Value) -> Result<bool, ConnectError> {
        let kind = evt.get("type").and_then(Value::as_str).unwrap_or("");
        if !kind.contains("connected_account") {
            return Ok(false);
        }
        let d = evt.get("data").cloned().unwrap_or(Value::Null);
        let id = ["id", "connected_account_id", "nanoid"]
            .iter()
            .find_map(|k| d.get(*k).and_then(Value::as_str))
            .unwrap_or("");
        if id.is_empty() {
            return Ok(false);
        }
        let st = if kind.ends_with(".expired") {
            Status::Expired
        } else {
            d.get("status")
                .and_then(Value::as_str)
                .map_or(Status::Failed, Status::from_composio)
        };
        let why = (st != Status::Active).then_some(kind);
        let set = "set status = $2, last_checked_at = now(), last_error = $3,
                   connected_at = case when $2 = 'active' then coalesce(connected_at, now()) else connected_at end
                   where account_id = $1 returning company_id::text";
        let companies: Vec<String> = sqlx::query_scalar(&format!("update connections {set}"))
            .bind(id)
            .bind(st.as_str())
            .bind(why)
            .fetch_all(self.db)
            .await?;
        for c in &companies {
            self.after.changed(c, &[]).await;
        }
        let people: Vec<String> = sqlx::query_scalar(&format!("update linkedin_people {set}"))
            .bind(id)
            .bind(st.as_str())
            .bind(why)
            .fetch_all(self.db)
            .await?;
        Ok(!companies.is_empty() || !people.is_empty())
    }
}

/// Composio's managed sign-in setting for a toolkit on this key (found, else made), cached per key and toolkit. Also
/// used by sign-ins that aren't company-wide tools (each account owner's own mailbox).
pub async fn managed_auth_config(c: &Client, slug: &str) -> Result<Option<String>, ConnectError> {
    let slug = slug.to_owned();
    let ck = (c.fingerprint(), slug.clone());

    if let Some(hit) = auth_cache().lock().ok().and_then(|m| m.get(&ck).cloned()) {
        return Ok(Some(hit));
    }
    let list = c
        .api(
            "GET",
            "v3.1",
            &format!(
                "/auth_configs?toolkit_slug={}&is_composio_managed=true&limit=50",
                enc(&slug)
            ),
            None,
        )
        .await?;
    let found = list
        .get("items")
        .and_then(Value::as_array)
        .and_then(|items| {
            items.iter().find(|x| {
                x.get("is_composio_managed").and_then(Value::as_bool) == Some(true)
                    && x.get("status")
                        .and_then(Value::as_str)
                        .unwrap_or("ENABLED")
                        .eq_ignore_ascii_case("ENABLED")
                    && x.pointer("/toolkit/slug")
                        .and_then(Value::as_str)
                        .unwrap_or(&slug)
                        .eq_ignore_ascii_case(&slug)
            })
        });
    let id = match found.and_then(|f| f.get("id")).and_then(Value::as_str) {
        Some(id) => Some(id.to_owned()),
        None => {
            let body = json!({ "toolkit": { "slug": slug }, "auth_config": { "type": "use_composio_managed_auth" } });
            let made = c.api("POST", "v3.1", "/auth_configs", Some(&body)).await?;
            made.pointer("/auth_config/id")
                .and_then(Value::as_str)
                .map(str::to_owned)
        }
    };
    if let (Some(id), Ok(mut m)) = (&id, auth_cache().lock()) {
        if m.len() > 1000 {
            m.clear();
        }
        m.insert(ck, id.clone());
    }
    Ok(id)
}
