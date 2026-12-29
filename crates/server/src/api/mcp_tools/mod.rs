//! The tools the customer's own AI gets that need the server's parts (the app's `pipeline/engine/company-tools.ts`,
//! `search-tools.ts`, `gtm-tools.ts`, `abm-pr-tools.ts`, `review-tools.ts` and the newer entries of `tools.ts`):
//! the company, Search, LinkedIn and the newsletter, ABM and PR, what's waiting for the person, and asking for a yes.
//! Same records the screens use; drafts wait for the person's review, nothing is published, sent or approved here.
//! Names, descriptions and input schemas come from `contracts/tools.json` (made from the app by
//! `contracts/gen-tools.mts`); this is only how each one runs.

mod abm_pr;
pub(crate) mod company;
pub(crate) mod gtm;
mod review;
mod search;
pub mod text;

use super::Api;
use gtm_tools::{Ctx, Host, HostRun};
use serde_json::{Value, json};

/// The server's tools, for one caller.
pub struct Tools {
    pub api: Api,
}

impl Host for Tools {
    fn run<'a>(&'a self, name: &'a str, args: &'a Value, ctx: &'a Ctx<'a>) -> HostRun<'a> {
        Box::pin(async move {
            let t = T {
                api: &self.api,
                co: &ctx.workspace_id,
                who: ctx.who.as_deref(),
                name,
            };
            let out = match name {
                n if company::NAMES.contains(&n) => company::run(&t, args).await,
                n if search::NAMES.contains(&n) => search::run(&t, args).await,
                n if gtm::NAMES.contains(&n) => gtm::run(&t, args).await,
                n if abm_pr::NAMES.contains(&n) => abm_pr::run(&t, args).await,
                n if review::NAMES.contains(&n) => review::run(&t, args).await,
                _ => return None,
            };
            Some(out.map_err(|e| plain(name, &e)))
        })
    }
}

/// One call: the server, the company, who is asking ("Ann (Claude Code)"), and the tool.
pub(crate) struct T<'a> {
    pub api: &'a Api,
    pub co: &'a str,
    pub who: Option<&'a str>,
    pub name: &'a str,
}
impl T<'_> {
    pub fn db(&self) -> &gtm_db::PgPool {
        &self.api.db
    }
    /// `ctx.who ?? "Your AI"`.
    pub fn who(&self) -> String {
        self.who.unwrap_or("Your AI").to_owned()
    }
    /// A link into the app (the app's `appLink`), so the AI can say "open this to review".
    pub fn link(&self, path: &str) -> String {
        format!("{}{path}", self.api.app_url.trim_end_matches('/'))
    }
}

pub(crate) type Out = Result<Value, String>;

/// Plain words for an AI, never raw database text (the app's `runTool` catch).
fn plain(name: &str, e: &str) -> String {
    if e.contains("invalid input syntax for type uuid") || e.contains("Expected a row, got none") {
        return format!(
            "{name}: one of the ids isn't one of yours · list the things first (list_tables, describe_play, ad_ideas, creatives_list) and use an id from there"
        );
    }
    if e.starts_with("Database")
        || e.contains("error returned from database")
        || e.contains("pool timed out")
    {
        eprintln!("mcp tool {name}: {e}");
        return "Something went wrong · try again".into();
    }
    e.to_owned()
}

/// An error from any area, as words.
pub(crate) fn fe(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub(crate) fn db(e: sqlx::Error) -> String {
    format!("Database: {e}")
}

// ---- input: what zod checked in the app (`<tool>: <path> <problem>`) -------------------------------------------------

pub(crate) fn bad(t: &T, k: &str, why: &str) -> String {
    format!("{}: {k} {why}", t.name)
}
pub(crate) fn req_str<'v>(t: &T, a: &'v Value, k: &str) -> Result<&'v str, String> {
    match a.get(k) {
        Some(Value::String(s)) => Ok(s),
        None | Some(Value::Null) => Err(bad(t, k, "Required")),
        _ => Err(bad(t, k, "Expected string")),
    }
}
pub(crate) fn opt_str<'v>(t: &T, a: &'v Value, k: &str) -> Result<Option<&'v str>, String> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s)),
        _ => Err(bad(t, k, "Expected string")),
    }
}
pub(crate) fn opt_num(t: &T, a: &Value, k: &str) -> Result<Option<f64>, String> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => Ok(n.as_f64()),
        _ => Err(bad(t, k, "Expected number")),
    }
}
pub(crate) fn opt_bool(t: &T, a: &Value, k: &str) -> Result<Option<bool>, String> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        _ => Err(bad(t, k, "Expected boolean")),
    }
}
/// A list of strings, `min..=max` long; None when left out.
pub(crate) fn opt_strs(
    t: &T,
    a: &Value,
    k: &str,
    min: usize,
    max: usize,
) -> Result<Option<Vec<String>>, String> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(v)) => {
            if v.len() < min {
                return Err(bad(
                    t,
                    k,
                    &format!("Array must contain at least {min} element(s)"),
                ));
            }
            if v.len() > max {
                return Err(bad(
                    t,
                    k,
                    &format!("Array must contain at most {max} element(s)"),
                ));
            }
            v.iter()
                .map(|x| {
                    x.as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| bad(t, k, "Expected string"))
                })
                .collect::<Result<Vec<_>, _>>()
                .map(Some)
        }
        _ => Err(bad(t, k, "Expected array")),
    }
}
pub(crate) fn req_strs(
    t: &T,
    a: &Value,
    k: &str,
    min: usize,
    max: usize,
) -> Result<Vec<String>, String> {
    opt_strs(t, a, k, min, max)?.ok_or_else(|| bad(t, k, "Required"))
}
/// A string at most `max` long (`z.string().max(n)`), counted in UTF-16 as JavaScript does.
pub(crate) fn max_len(t: &T, k: &str, s: &str, max: usize) -> Result<(), String> {
    if s.encode_utf16().count() > max {
        return Err(bad(
            t,
            k,
            &format!("String must contain at most {max} character(s)"),
        ));
    }
    Ok(())
}
pub(crate) fn min_len(t: &T, k: &str, s: &str, min: usize) -> Result<(), String> {
    if s.encode_utf16().count() < min {
        return Err(bad(
            t,
            k,
            &format!("String must contain at least {min} character(s)"),
        ));
    }
    Ok(())
}

// ---- the company's saved workspaces (company_state) -------------------------------------------------------------------

/// The saved document for a key ("search", "gtm"), or None.
pub(crate) async fn load_doc(t: &T<'_>, key: &str) -> Result<Option<Value>, String> {
    sqlx::query_scalar("select doc from company_state where company_id = $1 and key = $2")
        .bind(t.co)
        .bind(key)
        .fetch_optional(t.db())
        .await
        .map_err(db)
}

/// Change a saved document in one transaction (version bump, so an open browser takes the newer copy). `start` is
/// the document when there's none yet; `None` means it must exist (the change sees `None` and may refuse).
pub(crate) async fn edit_doc<R>(
    t: &T<'_>,
    key: &str,
    start: Option<Value>,
    change: impl FnOnce(&mut Value) -> Result<R, String>,
) -> Result<R, String> {
    let mut tx = t.db().begin().await.map_err(db)?;
    let cur: Option<Value> = sqlx::query_scalar(
        "select doc from company_state where company_id = $1 and key = $2 for update",
    )
    .bind(t.co)
    .bind(key)
    .fetch_optional(&mut *tx)
    .await
    .map_err(db)?;
    let had = cur.is_some();
    let mut doc = match cur.or(start) {
        Some(d) => d,
        None => Value::Null,
    };
    let out = change(&mut doc)?;
    if had {
        sqlx::query("update company_state set doc = $3, version = version + 1, updated_at = now(), updated_by = $4 where company_id = $1 and key = $2")
            .bind(t.co)
            .bind(key)
            .bind(&doc)
            .bind(t.who())
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    } else {
        sqlx::query("insert into company_state (company_id, key, doc, version, updated_by) values ($1, $2, $3, 1, $4)")
            .bind(t.co)
            .bind(key)
            .bind(&doc)
            .bind(t.who())
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    tx.commit().await.map_err(db)?;
    Ok(out)
}

/// `Math.random().toString(36).slice(2, 10)` (lib/uid.ts).
pub(crate) fn uid() -> String {
    let mut b = [0u8; 8];
    getrandom::fill(&mut b).expect("the system random number source failed");
    let mut x = u64::from_le_bytes(b);
    (0..8)
        .map(|_| {
            let c = char::from_digit((x % 36) as u32, 36).unwrap_or('0');
            x /= 36;
            c
        })
        .collect()
}

pub(crate) fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// `{ ...a, ...b }` for two objects.
pub(crate) fn merge(mut a: Value, b: Value) -> Value {
    if let (Some(x), Value::Object(y)) = (a.as_object_mut(), b) {
        x.extend(y);
    }
    a
}

/// The list at `v[k]`, made an array when it isn't one.
pub(crate) fn list_mut<'v>(v: &'v mut Value, k: &str) -> &'v mut Vec<Value> {
    if !v[k].is_array() {
        v[k] = json!([]);
    }
    v[k].as_array_mut().expect("array")
}
