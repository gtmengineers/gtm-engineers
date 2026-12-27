//! The company AI for background work (the app's `pipeline/providers/ai.ts` companyAi + `pipeline/ai/keys.ts`): the
//! key of the person the work is for (Settings › Your AI: Anthropic, OpenAI or OpenRouter), else a teammate's whose key
//! worked last. With none: our key only when AI_SHARED=yes and AI calls are on; the recorded answers while AI calls are
//! off (local, tests); otherwise "Connect your AI first". Keys are sealed in ai_keys and only leave in the request to
//! that provider.
use super::{Error, R};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use std::sync::LazyLock;
use std::time::Duration;

pub const NO_AI: &str = "Connect your AI first: add your Anthropic, OpenAI or OpenRouter key in Settings › Your AI, or ask from the Mac app with your Claude Code or Codex.";

/// What to ask.
#[derive(Debug, Clone, Default)]
pub struct Ask<'a> {
    pub system: Option<&'a str>,
    pub prompt: &'a str,
    pub max_tokens: Option<u32>,
    pub effort: Option<&'a str>,
    pub model: Option<&'a str>,
    /// While AI calls are off: which recorded answer, `{placeholders}` filled.
    pub fixture: Option<(&'a str, Vec<(&'a str, String)>)>,
}
#[derive(Debug, Clone)]
pub struct Answer {
    pub text: String,
    pub model: String,
    /// A recorded stand-in (AI calls off), not a model's.
    pub recorded: bool,
}

/// The app's `liveFor(kind)`: PROVIDERS_LIVE names it and PAID_CALLS_APPROVED=yes.
pub fn live_for(kind: &str) -> bool {
    std::env::var("PROVIDERS_LIVE")
        .unwrap_or_default()
        .split(',')
        .any(|x| x.trim() == kind)
        && std::env::var("PAID_CALLS_APPROVED").as_deref() == Ok("yes")
}

static FIXTURES: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("ai-writing.json")).unwrap_or(Value::Null));

/// AI calls off: the recorded answer for this step.
pub fn fixture(key: &str, fill: &[(&str, String)]) -> R<Answer> {
    let r = &FIXTURES[key];
    if r.is_null() {
        return Err(Error::Other(format!(
            "No recorded answer for {} (AI calls are off)",
            if key.is_empty() { "this ask" } else { key }
        )));
    }
    let mut text: String = r["content"]
        .as_array()
        .map(|c| {
            c.iter()
                .filter(|b| b["type"] == "text")
                .filter_map(|b| b["text"].as_str())
                .collect()
        })
        .unwrap_or_default();
    for (k, v) in fill {
        text = text.split(&format!("{{{k}}}")).collect::<Vec<_>>().join(v);
    }
    Ok(Answer {
        text,
        model: r["model"].as_str().unwrap_or("").to_owned(),
        recorded: true,
    })
}

/// A person's usable key.
pub struct Key {
    pub user_id: String,
    pub provider: String,
    pub key: String,
    pub model: String,
}

/// What a person's AI key seal is tied to (their row and the provider it's for).
pub fn key_ctx(user: &str, provider: &str) -> String {
    format!("ai_keys|{user}|{provider}")
}

async fn usable(db: &PgPool, user: &str) -> R<Option<Key>> {
    let r = sqlx::query(
        "select provider, key_sealed, model, last_error from ai_keys where user_id = $1",
    )
    .bind(user)
    .fetch_optional(db)
    .await?;
    let Some(r) = r else { return Ok(None) };
    if r.get::<Option<String>, _>("last_error").is_some() {
        return Ok(None);
    }
    let sealed: String = r.get("key_sealed");
    let provider: String = r.get("provider");
    let key = crate::abm_linkedin::util::abm_key_from_env();
    let here = key_ctx(user, &provider);
    let Some(o) = key.open(&here, &sealed) else {
        return Ok(None);
    };
    let Some(k) = serde_json::from_slice::<serde_json::Value>(&o.plain)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
    else {
        return Ok(None);
    };
    // Sealed the old way: written back as v2 (only if the row still holds what was read).
    if o.stale
        && let Ok(now) = crate::abm_linkedin::util::seal(&key, &here, &serde_json::json!(k))
    {
        let _ = sqlx::query(
            "update ai_keys set key_sealed = $3 where user_id = $1 and key_sealed = $2",
        )
        .bind(user)
        .bind(&sealed)
        .bind(now)
        .execute(db)
        .await;
    }
    Ok(Some(Key {
        user_id: user.to_owned(),
        provider: r.get("provider"),
        key: k,
        model: r.get("model"),
    }))
}

/// The key's owner is in company $1: the older members list (as the app checks) or a company membership (our own
/// sign-in keeps people there).
const IN_COMPANY: &str = "(exists (select 1 from members m where m.user_id::text = k.user_id and m.workspace_id::text = $1)
   or exists (select 1 from memberships ms where ms.user_id::text = k.user_id and ms.scope = 'company' and ms.scope_id::text = $1))";

/// Whose key a job uses: the person who asked, else the member of this company whose key worked most recently.
pub async fn key_for(db: &PgPool, asked: &str, company: &str) -> R<Option<Key>> {
    if !asked.is_empty()
        && !asked.contains('@')
        && let Some(k) = usable(db, asked).await?
    {
        return Ok(Some(k));
    }
    if asked.contains('@') {
        let m: Option<String> = sqlx::query_scalar("select user_id::text from members where lower(email) = lower($1) and user_id is not null order by (workspace_id::text = $2) desc limit 1")
            .bind(asked)
            .bind(company)
            .fetch_optional(db)
            .await
            .unwrap_or(None);
        if let Some(m) = m
            && let Some(k) = usable(db, &m).await?
        {
            return Ok(Some(k));
        }
    }
    let any: Option<String> = sqlx::query_scalar(
        &format!("select k.user_id from ai_keys k where {IN_COMPANY} and k.last_error is null order by k.last_ok_at desc nulls last limit 1"),
    )
    .bind(company)
    .fetch_optional(db)
    .await
    .unwrap_or(None);
    match any {
        Some(u) => usable(db, &u).await,
        None => Ok(None),
    }
}

pub fn name_of(p: &str) -> &'static str {
    match p {
        "anthropic" => "Anthropic",
        "openai" => "OpenAI",
        _ => "OpenRouter",
    }
}

/// Tests point every provider at a stand-in (`<base>/<provider>/v1`); None is the real addresses.
static TEST_BASE: std::sync::RwLock<Option<String>> = std::sync::RwLock::new(None);
pub fn set_test_base(b: Option<&str>) {
    if let Ok(mut w) = TEST_BASE.write() {
        *w = b.map(str::to_owned);
    }
}
/// The provider's API address (ANTHROPIC_BASE_URL / OPENAI_BASE_URL / OPENROUTER_BASE_URL override it).
pub fn base(p: &str) -> String {
    if let Some(b) = TEST_BASE.read().ok().and_then(|r| r.clone()) {
        return format!("{b}/{p}/v1");
    }
    let env = |k: &str, d: &str| {
        std::env::var(k)
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| d.into())
    };
    match p {
        "anthropic" => env("ANTHROPIC_BASE_URL", "https://api.anthropic.com/v1"),
        "openai" => env("OPENAI_BASE_URL", "https://api.openai.com/v1"),
        _ => env("OPENROUTER_BASE_URL", "https://openrouter.ai/api/v1"),
    }
}

/// What a provider's refusal means (the app's keys.ts `fail`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyFail {
    /// The key was refused or its account can't pay: the key is marked, the work waits for the person, no retry.
    Refused(String),
    /// Busy, or the provider's own words.
    Said(String),
}
/// The app's exact words for an out-of-credit account.
pub fn out_of_credit(p: &str) -> String {
    format!(
        "Your {} account is out of credit · add credit there, then try again",
        name_of(p)
    )
}
pub fn key_fail(p: &str, status: u16, body: &str) -> KeyFail {
    static KEYISH: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(sk|or|key)-[A-Za-z0-9_-]{8,}").expect("re"));
    static BILLING: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"(?i)credit balance|insufficient|quota|billing").expect("re")
    });
    let said = match serde_json::from_str::<Value>(body) {
        Ok(j) => [&j["error"]["message"], &j["error"], &j["message"]]
            .into_iter()
            .find(|v| !v.is_null())
            .map(crate::toolkit::js::string)
            .unwrap_or_default(),
        Err(_) => crate::toolkit::js::slice(body, 200),
    };
    // Never echo anything that could hold the key back to the screen.
    let said = crate::toolkit::js::slice(&KEYISH.replace_all(&said, "…"), 200);
    let name = name_of(p);
    if status == 401 || status == 403 {
        return KeyFail::Refused(format!(
            "{name} didn't accept this key · check it and add it again"
        ));
    }
    if status == 402 || BILLING.is_match(&said) {
        return KeyFail::Refused(out_of_credit(p));
    }
    if status == 429 {
        return KeyFail::Said(format!(
            "{name} is busy or your key's rate limit is reached · try again in a minute"
        ));
    }
    KeyFail::Said(format!(
        "{name} said: {}",
        if said.is_empty() {
            format!("error {status}")
        } else {
            said
        }
    ))
}

/// Someone in this company has a working key (counts as "an AI is connected"; a key marked Stopped working doesn't).
pub async fn company_has_key(db: &PgPool, company: &str) -> bool {
    sqlx::query_scalar::<_, i32>(&format!(
        "select 1 from ai_keys k where {IN_COMPANY} and k.last_error is null limit 1"
    ))
    .bind(company)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .is_some()
}

/// The model that writes for `user` in `company` when each answer is billed per token on an API key (their own key, the
/// server's, or a key pasted in the desktop app). None: writing costs nothing extra (Claude Code or Codex signed in, no
/// AI, or it can't be told: the spending guard still holds and checks every paid answer). The order is [`ask`]'s.
pub async fn metered_writer(db: &PgPool, user: Option<&str>, company: &str) -> Option<String> {
    if let Ok(Some(k)) = key_for(db, user.unwrap_or(""), company).await {
        return Some(k.model);
    }
    if live_for("ai") && std::env::var("AI_SHARED").as_deref() == Ok("yes") {
        return Some(std::env::var("AI_MODEL").unwrap_or_else(|_| SHARED_MODEL.into()));
    }
    if std::env::var("GTM_DESKTOP").as_deref() != Ok("1") {
        return None;
    }
    let base = std::env::var("AI_BASE_URL")
        .ok()
        .filter(|b| !b.is_empty())?;
    if !gtm_ai::metered::is_local(&base) {
        return std::env::var("AI_MODEL").ok().filter(|m| !m.is_empty());
    }
    // The app's own AI bridge: Claude Code or Codex, or a pasted key.
    let r = gtm_providers::http()
        .get(format!("{}/models", base.trim_end_matches('/')))
        .bearer_auth(std::env::var("AI_API_KEY").unwrap_or_default())
        .timeout(Duration::from_secs(5))
        .send()
        .await
        .ok()?;
    let j: Value = r.json().await.ok()?;
    j["billed_model"].as_str().map(str::to_owned)
}

/// The most a key-path answer may write, in tokens (Anthropic's `max_tokens`; the held ceiling for the others).
const KEY_MAX_TOKENS: u64 = 16_000;

/// One writing turn on the person's key (the person picked the model), for `company`. Billed per token by
/// the provider: its ceiling is held through the spending guard before it is sent (refused when the job or plan it works
/// for can't spend it) and settled from the answer's usage.
pub async fn write_with_key(
    db: &PgPool,
    company: &str,
    k: &Key,
    prompt: &str,
    system: Option<&str>,
) -> R<String> {
    let c = gtm_providers::http();
    let name = name_of(&k.provider);
    let ceiling = gtm_ai::metered::ceiling_usd(
        &k.model,
        gtm_ai::metered::input_tokens(&json!([prompt, system])),
        KEY_MAX_TOKENS,
    );
    let held = gtm_ai::metered::hold(
        company,
        &format!("{}:{}", k.provider, k.model),
        ceiling,
        true,
        None,
    )
    .await
    .map_err(Error::Bad)?;
    let rq = if k.provider == "anthropic" {
        let mut body = json!({ "model": k.model, "max_tokens": KEY_MAX_TOKENS, "messages": [{ "role": "user", "content": [{ "type": "text", "text": prompt }] }] });
        if let Some(s) = system {
            body["system"] = json!(s);
        }
        c.post(format!("{}/messages", base("anthropic")))
            .header("x-api-key", &k.key)
            .header("anthropic-version", "2023-06-01")
            .json(&body)
    } else {
        let mut msgs = Vec::new();
        if let Some(s) = system {
            msgs.push(json!({ "role": "system", "content": s }));
        }
        msgs.push(json!({ "role": "user", "content": prompt }));
        c.post(format!("{}/chat/completions", base(&k.provider)))
            .bearer_auth(&k.key)
            .json(&json!({ "model": k.model, "messages": msgs }))
    };
    let r = match rq.timeout(Duration::from_secs(300)).send().await {
        Ok(r) => r,
        Err(e) if e.is_timeout() => {
            // It may have been answered and billed: the hold stays.
            return Err(Error::Other(format!("{name} took too long to answer")));
        }
        Err(_) => {
            if let Some(h) = held {
                h.release().await;
            }
            return Err(Error::Other(format!("Couldn't reach {name} · try again")));
        }
    };
    let status = r.status().as_u16();
    let body = r.text().await.unwrap_or_default();
    if !(200..300).contains(&status) {
        // Refused: not billed.
        if let Some(h) = held {
            h.release().await;
        }
        return Err(match key_fail(&k.provider, status, &body) {
            KeyFail::Refused(reason) => {
                let _ = sqlx::query("update ai_keys set last_error = $2 where user_id = $1")
                    .bind(&k.user_id)
                    .bind(&reason)
                    .execute(db)
                    .await;
                Error::Bad(reason)
            }
            KeyFail::Said(m) => Error::Other(m),
        });
    }
    let j: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    if let Some(h) = held {
        // What it cost, from its usage; no usage given: counted at its ceiling.
        match gtm_ai::metered::usage_usd(j["model"].as_str().unwrap_or(&k.model), &j["usage"]) {
            Some(usd) => h.settle(usd, Some(name)).await,
            None => h.settle(ceiling, Some(name)).await,
        }
    }
    let text: String = if k.provider == "anthropic" {
        j["content"]
            .as_array()
            .map(|c| {
                c.iter()
                    .filter(|b| b["type"] == "text")
                    .filter_map(|b| b["text"].as_str())
                    .collect()
            })
            .unwrap_or_default()
    } else {
        j["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or("")
            .to_owned()
    };
    if text.trim().is_empty() {
        let declined =
            j["stop_reason"] == "refusal" || j["choices"][0]["finish_reason"] == "content_filter";
        return Err(Error::Other(format!(
            "{name} returned an empty answer{}",
            if declined { " (it declined)" } else { "" }
        )));
    }
    let _ = sqlx::query("update ai_keys set last_ok_at = now() where user_id = $1")
        .bind(&k.user_id)
        .execute(db)
        .await;
    Ok(text)
}

/// Our own key (AI_SHARED=yes and AI calls on): the Messages API with server-side fallbacks.
/// The server's own key's model when `AI_MODEL` names none.
const SHARED_MODEL: &str = "claude-opus-5-5";
async fn shared_ask(company: &str, o: &Ask<'_>) -> R<Answer> {
    let model = o
        .model
        .map(str::to_owned)
        .or_else(|| std::env::var("AI_MODEL").ok())
        .unwrap_or_else(|| SHARED_MODEL.into());
    let max_tokens = o.max_tokens.unwrap_or(16000);
    // Our key, billed per token: held for the company before it is sent, settled from usage.
    let ceiling = gtm_ai::metered::ceiling_usd(
        &model,
        gtm_ai::metered::input_tokens(&json!([o.prompt, o.system])),
        u64::from(max_tokens),
    );
    let held = gtm_ai::metered::hold(company, &format!("anthropic:{model}"), ceiling, false, None)
        .await
        .map_err(Error::Bad)?;
    let mut body = json!({
        "model": model, "max_tokens": max_tokens,
        "messages": [{ "role": "user", "content": o.prompt }],
        "output_config": { "effort": o.effort.unwrap_or("medium") }, "fallbacks": "default",
    });
    if let Some(s) = o.system {
        body["system"] = json!(s);
    }
    let r = gtm_providers::http()
        .post(format!("{}/messages", base("anthropic")))
        .header(
            "x-api-key",
            std::env::var("ANTHROPIC_API_KEY").unwrap_or_default(),
        )
        .header("anthropic-version", "2023-06-01")
        .header("anthropic-beta", "server-side-fallback-2026-07-01")
        .json(&body)
        .timeout(Duration::from_secs(300))
        .send()
        .await;
    let r = match r {
        Ok(r) => r,
        Err(e) => {
            if e.is_connect()
                && let Some(h) = held
            {
                h.release().await;
            }
            return Err(Error::Other(e.to_string()));
        }
    };
    let j: Value = r.json().await.map_err(|e| Error::Other(e.to_string()))?;
    if let Some(m) = j["error"]["message"].as_str() {
        if let Some(h) = held {
            h.release().await;
        }
        return Err(Error::Other(m.to_owned()));
    }
    if let Some(h) = held {
        match gtm_ai::metered::usage_usd(&model, &j["usage"]) {
            Some(usd) => h.settle(usd, Some("Anthropic")).await,
            None => h.settle(ceiling, Some("Anthropic")).await,
        }
    }
    let text = j["content"]
        .as_array()
        .map(|c| {
            c.iter()
                .filter(|b| b["type"] == "text")
                .filter_map(|b| b["text"].as_str())
                .collect()
        })
        .unwrap_or_default();
    Ok(Answer {
        text,
        model: j["model"].as_str().unwrap_or(&model).to_owned(),
        recorded: false,
    })
}

/// The company AI, for work done for `user` (or "system") in `company`.
pub async fn ask(db: &PgPool, company: &str, user: Option<&str>, o: Ask<'_>) -> R<Answer> {
    // The prompt goes as it is: what the AI knows (memory, history, summaries) was cleaned of what the person asked to
    // forget where it was read (`memory::background`, `conversation`); what a person typed and the company's records
    // are never cut.
    if let Some(k) = key_for(db, user.unwrap_or(""), company).await? {
        let text = write_with_key(db, company, &k, o.prompt, o.system).await?;
        return Ok(Answer {
            text,
            model: k.model,
            recorded: false,
        });
    }
    if live_for("ai") && std::env::var("AI_SHARED").as_deref() == Ok("yes") {
        return shared_ask(company, &o).await;
    }
    // The Mac app: the customer's own Claude Code / Codex through the desktop's AI bridge (AI_BASE_URL + AI_API_KEY,
    // set by the app when it starts this server). Before 23 Dec this path answered with recorded text instead.
    if std::env::var("GTM_DESKTOP").as_deref() == Ok("1") {
        let ai = crate::write::ServerAi::from_env();
        if ai.client.config.configured() {
            // One clock for the whole run: what is left of its cap, not a clock of its own. The
            // bridge watches for silence (180 s) and stops a stuck CLI itself.
            let left = super::runs::current().map_or(super::runs::WORK_CAP, |r| r.left());
            let opts = gtm_ai::ChatOptions {
                company: Some(company.to_owned()),
                timeout_ms: Some(
                    u64::try_from(left.as_millis())
                        .unwrap_or(u64::MAX)
                        .max(1_000),
                ),
                ..Default::default()
            };
            let fast = o.effort == Some("low");
            return match ai.client.complete(o.prompt, o.system, fast, &opts).await {
                Ok(text) => Ok(Answer {
                    text,
                    model: "your AI".into(),
                    recorded: false,
                }),
                Err(e) => Err(Error::Bad(e.message)),
            };
        }
    }
    // The recorded answers never answer in a live app: there, no AI says so (nothing made up is written).
    if !live_for("ai") && !crate::outbound::wf::app_live() {
        let (key, fill) = o.fixture.clone().unwrap_or(("", Vec::new()));
        return fixture(key, &fill);
    }
    Err(Error::Bad(NO_AI.into()))
}

/// Table AI cells on the company's own key (the app's askCompanyAi → keyFor("system", company) → writeWithKey). No key:
/// the cell falls back to the connected writer. A refused or out-of-credit key is marked by `write_with_key` (via
/// `key_fail`) and the cell waits with the provider's words.
pub fn cell_writer() -> gtm_engine::executor::Writer {
    use gtm_engine::executor::Written as W;
    std::sync::Arc::new(|db: PgPool, company: String, prompt: String| {
        Box::pin(async move {
            let k = match key_for(&db, "system", &company).await {
                Ok(Some(k)) => k,
                Ok(None) => return W::NoKey,
                Err(e) => return W::Failed(e.to_string()),
            };
            match write_with_key(&db, &company, &k, &prompt, None).await {
                Ok(t) => W::Text(t),
                Err(Error::Bad(why)) => W::Refused(why),
                Err(e) => W::Failed(e.to_string()),
            }
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recorded_answers_fill_in() {
        let a = fixture("chat_answer", &[("agent", "Search".into())]).expect("fixture");
        assert!(a.text.starts_with("Search here: "));
        assert!(a.recorded);
        assert!(fixture("nope", &[]).is_err());
    }
}
