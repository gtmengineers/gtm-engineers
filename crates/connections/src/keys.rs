//! Whose Composio key a company uses: its own (pasted once in Settings → Connections, kept encrypted in
//! `client_secrets`), else the server's (`COMPOSIO_API_KEY`, a self-hoster's own). Node kept pasted keys in
//! `client_secrets` as plain text; this one is sealed (AES-256-GCM, the shared wire format).

use sqlx::PgPool;

pub const NAME: &str = "COMPOSIO_API_KEY";

/// The Composio key's sealing keys (sealed secrets v2: `CONNECTIONS_SECRET_KEY` or `SEAL_MASTER_KEY`; never derived from
/// the database address any more, which only opens values saved before).
fn material() -> gtm_auth::sealed::Keys {
    gtm_auth::sealed::Keys::from_env(gtm_auth::sealed::Purpose::Connections)
}

/// Where a `client_secrets` value is kept: what its seal is tied to.
pub fn ctx(company: &str, name: &str) -> String {
    format!("client_secrets|{}|{name}", company.to_ascii_lowercase())
}

/// Write back a value that opened the old way, only if the row still holds what was read.
async fn reseal(db: &PgPool, company: &str, name: &str, was: &str, now: &str) {
    let _ = sqlx::query(
        "update client_secrets set value = $4 where workspace_id::text = $1 and name = $2 and value = $3",
    )
    .bind(company)
    .bind(name)
    .bind(was)
    .bind(now)
    .execute(db)
    .await;
}

/// Save (or replace) a company's own key.
pub async fn save(db: &PgPool, company: &str, key: &str) -> Result<(), sqlx::Error> {
    let sealed = material()
        .seal(&ctx(company, NAME), key.trim().as_bytes())
        .map_err(|e| sqlx::Error::Protocol(e.to_string()))?;
    sqlx::query(
        "insert into client_secrets (workspace_id, name, value) values ($1::uuid, $2, $3)
         on conflict (workspace_id, name) do update set value = excluded.value",
    )
    .bind(company)
    .bind(NAME)
    .bind(sealed)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn remove(db: &PgPool, company: &str) -> Result<(), sqlx::Error> {
    sqlx::query("delete from client_secrets where workspace_id::text = $1 and name = $2")
        .bind(company)
        .bind(NAME)
        .execute(db)
        .await?;
    Ok(())
}

/// Which key, and whether it's the company's own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub value: String,
    pub own: bool,
}

pub async fn for_company(db: &PgPool, company: &str) -> Result<Option<Key>, sqlx::Error> {
    let sealed: Option<String> = sqlx::query_scalar(
        "select value from client_secrets where workspace_id::text = $1 and name = $2",
    )
    .bind(company)
    .bind(NAME)
    .fetch_optional(db)
    .await?;
    if let Some(s) = sealed {
        let keys = material();
        let here = ctx(company, NAME);
        if let Some(o) = keys.open(&here, &s)
            && let Ok(v) = String::from_utf8(o.plain)
        {
            if o.stale
                && let Ok(now) = keys.seal(&here, v.as_bytes())
            {
                reseal(db, company, NAME, &s, &now).await;
            }
            return Ok(Some(Key {
                value: v,
                own: true,
            }));
        }
    }
    // The chat-first app keeps it as Settings › Keys' `key:composio` (sealed with the ABM key, JSON; plain before that).
    if let Some(v) = secrets::get(db, company, "key:composio").await? {
        return Ok(Some(Key {
            value: v,
            own: true,
        }));
    }
    Ok(std::env::var(NAME)
        .ok()
        .filter(|v| !v.is_empty())
        .map(|value| Key { value, own: false }))
}

/// The signing secret of the company's own Composio webhook, if one was saved.
pub async fn webhook_secret(db: &PgPool, company: &str) -> Result<Option<String>, sqlx::Error> {
    let sealed: Option<String> =
        sqlx::query_scalar("select value from client_secrets where workspace_id::text = $1 and name = 'COMPOSIO_WEBHOOK_SECRET'")
            .bind(company)
            .fetch_optional(db)
            .await?;
    Ok(sealed.and_then(|s| material().open_text(&ctx(company, "COMPOSIO_WEBHOOK_SECRET"), &s)))
}

/// A company's saved keys and settings the way the chat-first app keeps them (its `pipeline/client-secrets.ts`): table
/// `client_secrets`, the value sealed with the ABM key as JSON (`iv.tag.body`). Rows saved in plain text before sealing
/// are still read, and sealed again the first time they're read. A value that has the sealed shape but won't open
/// (wrong key) reads as missing and is never rewritten.
pub mod secrets {
    use sqlx::PgPool;

    fn key() -> gtm_auth::sealed::Keys {
        gtm_auth::sealed::Keys::from_env(gtm_auth::sealed::Purpose::Abm)
    }
    /// The sealed shape (v1 `iv.tag.body` or v2 `v2.kid.iv.tag.body`); anything else is a value saved in plain text.
    pub fn looks_sealed(s: &str) -> bool {
        gtm_auth::sealed::looks_sealed(s)
    }
    /// Seal a value for one company's named secret (JSON of the string, v2, tied to that row).
    pub fn seal(company: &str, name: &str, value: &str) -> Result<String, sqlx::Error> {
        key()
            .seal(
                &super::ctx(company, name),
                serde_json::Value::String(value.to_owned())
                    .to_string()
                    .as_bytes(),
            )
            .map_err(|e| sqlx::Error::Protocol(e.to_string()))
    }
    /// One stored value as given: (value, sealed the old way?). Plain text counts as old. None when it won't open.
    fn open(company: &str, name: &str, stored: &str) -> Option<(String, bool)> {
        if !looks_sealed(stored) {
            return Some((stored.to_owned(), true)).filter(|(s, _)| !s.is_empty());
        }
        let o = key().open(&super::ctx(company, name), stored)?;
        match serde_json::from_slice(&o.plain).ok()? {
            serde_json::Value::String(s) => Some((s, o.stale)),
            _ => None,
        }
    }
    /// One stored value of a company's named secret: opened when sealed, as is when plain (None when it won't open).
    pub fn read(company: &str, name: &str, stored: &str) -> Option<String> {
        open(company, name, stored).map(|(v, _)| v)
    }

    /// The saved secret as the customer gave it, or None. Server-side only: never send it to the browser. A value
    /// saved in plain text or sealed the old way is sealed again (v2) the first time it's read.
    pub async fn get(
        db: &PgPool,
        company: &str,
        name: &str,
    ) -> Result<Option<String>, sqlx::Error> {
        let stored: Option<String> = sqlx::query_scalar(
            "select value from client_secrets where workspace_id::text = $1 and name = $2",
        )
        .bind(company)
        .bind(name)
        .fetch_optional(db)
        .await?;
        let Some(stored) = stored.filter(|s| !s.is_empty()) else {
            return Ok(None);
        };
        let Some((value, old)) = open(company, name, &stored) else {
            return Ok(None);
        };
        if old && let Ok(sealed) = seal(company, name, &value) {
            super::reseal(db, company, name, &stored, &sealed).await;
        }
        Ok(Some(value))
    }
    /// Saves (sealed) or, with None, deletes.
    pub async fn put(
        db: &PgPool,
        company: &str,
        name: &str,
        value: Option<&str>,
    ) -> Result<(), sqlx::Error> {
        match value {
            None => {
                sqlx::query(
                    "delete from client_secrets where workspace_id::text = $1 and name = $2",
                )
                .bind(company)
                .bind(name)
                .execute(db)
                .await?;
            }
            Some(v) => {
                sqlx::query(
                    "insert into client_secrets (workspace_id, name, value) values ($1::uuid, $2, $3)
                     on conflict (workspace_id, name) do update set value = excluded.value",
                )
                .bind(company)
                .bind(name)
                .bind(seal(company, name, v)?)
                .execute(db)
                .await?;
            }
        }
        Ok(())
    }
}

/// Webhook tokens our incoming-event addresses carry (one per company and kind). Kept sealed like any secret, so
/// Settings can show the address again; events are matched on the token's SHA-256 (`lookup_hash`, migration 0084),
/// never on its text.
pub mod tokens {
    use sha2::{Digest, Sha256};
    use sqlx::PgPool;

    /// What events are matched on: lowercase SHA-256 hex.
    pub fn lookup_hash(token: &str) -> String {
        Sha256::digest(token.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
    /// The company's token, opened (None when there's none yet).
    pub async fn get(
        db: &PgPool,
        company: &str,
        name: &str,
    ) -> Result<Option<String>, sqlx::Error> {
        super::secrets::get(db, company, name).await
    }
    /// Save (or replace) the company's token: sealed, with its hash for matching.
    pub async fn put(
        db: &PgPool,
        company: &str,
        name: &str,
        token: &str,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            "insert into client_secrets (workspace_id, name, value, lookup_hash) values ($1::uuid, $2, $3, $4)
             on conflict (workspace_id, name) do update set value = excluded.value, lookup_hash = excluded.lookup_hash",
        )
        .bind(company)
        .bind(name)
        .bind(super::secrets::seal(company, name, token)?)
        .bind(lookup_hash(token))
        .execute(db)
        .await?;
        Ok(())
    }
    /// Which company an incoming token belongs to.
    pub async fn company_for(
        db: &PgPool,
        name: &str,
        token: &str,
    ) -> Result<Option<String>, sqlx::Error> {
        sqlx::query_scalar(
            "select workspace_id::text from client_secrets where name = $1 and lookup_hash = $2 limit 1",
        )
        .bind(name)
        .bind(lookup_hash(token))
        .fetch_optional(db)
        .await
    }
}

/// The company's own data key (Settings › Where data comes from): the app's `key:treg`, kept as the app keeps it
/// ([`secrets`]), so a key saved on either side is read by both. Keys saved before this (Rust's own `TREG_TOKEN` row,
/// sealed with the connections key) are still read; a save or removal clears them.
pub mod data {
    use super::material;
    use sqlx::PgPool;
    use std::collections::BTreeMap;

    /// Where the key is kept (the app's name).
    pub const NAME: &str = "key:treg";
    /// Where Rust kept it before.
    pub const OLD_NAME: &str = "TREG_TOKEN";

    pub async fn save(db: &PgPool, company: &str, key: &str) -> Result<(), sqlx::Error> {
        super::secrets::put(db, company, NAME, Some(key.trim())).await?;
        super::secrets::put(db, company, OLD_NAME, None).await
    }

    pub async fn remove(db: &PgPool, company: &str) -> Result<(), sqlx::Error> {
        super::secrets::put(db, company, NAME, None).await?;
        super::secrets::put(db, company, OLD_NAME, None).await
    }

    /// A key sealed the way Rust kept it before under [`OLD_NAME`] (tests of installs that still have such a row).
    pub fn seal_old(key: &str) -> Result<String, sqlx::Error> {
        material()
            .seal_v1(key.as_bytes())
            .map_err(|e| sqlx::Error::Protocol(e.to_string()))
    }
    fn open_old(company: &str, s: &str) -> Option<String> {
        material().open_text(&super::ctx(company, OLD_NAME), s)
    }

    /// One company's key, or None.
    pub async fn get(db: &PgPool, company: &str) -> Result<Option<String>, sqlx::Error> {
        if let Some(k) = super::secrets::get(db, company, NAME).await? {
            return Ok(Some(k));
        }
        let old: Option<String> = sqlx::query_scalar(
            "select value from client_secrets where workspace_id::text = $1 and name = $2",
        )
        .bind(company)
        .bind(OLD_NAME)
        .fetch_optional(db)
        .await?;
        Ok(old.as_deref().and_then(|s| open_old(company, s)))
    }

    /// Every company's saved key (company id → key), for the data client.
    pub async fn all(db: &PgPool) -> Result<BTreeMap<String, String>, sqlx::Error> {
        let rows: Vec<(String, String, String)> = sqlx::query_as(
            "select workspace_id::text, name, value from client_secrets where name = any($1) order by name = $2",
        )
        .bind([NAME, OLD_NAME])
        .bind(NAME)
        .fetch_all(db)
        .await?;
        let mut out = BTreeMap::new();
        // Old rows first, so the app's `key:treg` wins when both are there.
        for (c, name, v) in rows {
            let k = if name == OLD_NAME {
                open_old(&c, &v)
            } else {
                super::secrets::read(&c, &name, &v)
            };
            if let Some(k) = k.filter(|k| !k.is_empty()) {
                out.insert(c, k);
            }
        }
        Ok(out)
    }
}
