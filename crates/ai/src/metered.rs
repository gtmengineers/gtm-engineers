//! AI calls billed per token on an API key (the company's Anthropic / OpenAI-compatible key, or the server's), held
//! through the spending guard before they are sent and settled from the answer's usage. The customer's own Claude Code / Codex through the desktop's AI bridge (127.0.0.1) is their subscription:
//! not metered here.
use gtm_providers::spend::{self, Ask, Held};
use serde_json::Value;

/// Dollars per million (input, output) tokens by model family, rounded up to the family's dearest current model. An
/// unknown model is priced as the most expensive, so the hold is never smaller than what it may cost.
pub fn price_per_mtok(model: &str) -> (f64, f64) {
    let m = model.to_lowercase();
    if m.contains("haiku") {
        (1.0, 5.0)
    } else if m.contains("sonnet") {
        (3.0, 15.0)
    } else if m.contains("fable") {
        (10.0, 50.0)
    } else if [
        "opus-5", "opus-4-5", "opus-4-6", "opus-4-7", "opus-4-8", "opus-4.5", "opus-4.6",
        "opus-4.7", "opus-4.8",
    ]
    .iter()
    .any(|v| m.contains(v))
    {
        (5.0, 25.0)
    } else if m.contains("mini") || m.contains("nano") || m.contains("flash") {
        (0.6, 4.8)
    } else {
        // Older Opus and anything not known.
        (15.0, 75.0)
    }
}

/// Input tokens a message list can come to, at most: about 3 characters a token, a picture at 5,000.
pub fn input_tokens(v: &Value) -> f64 {
    match v {
        Value::String(s) if s.starts_with("data:image/") => 5_000.,
        Value::String(s) => s.chars().count() as f64 / 3. + 1.,
        Value::Array(a) => a.iter().map(input_tokens).sum(),
        Value::Object(o) => o.values().map(|x| input_tokens(x) + 2.).sum(),
        _ => 1.,
    }
}

/// Output tokens a metered call may have when it doesn't say (sent with it, so its hold is really its most).
pub const MAX_OUTPUT: u64 = 16_000;

/// The most a call may cost: its input and `max_tokens` of output.
pub fn ceiling_usd(model: &str, input_tokens: f64, max_tokens: u64) -> f64 {
    let (i, o) = price_per_mtok(model);
    // A cache write is billed at 1.25 times the input price.
    (input_tokens + 64.0) * 1.25 * i / 1e6 + max_tokens as f64 * o / 1e6
}

/// What a call cost from its usage: Anthropic (`input_tokens`, `output_tokens`, cache tokens) or OpenAI-style
/// (`prompt_tokens`, `completion_tokens`). None when the answer said nothing about usage.
pub fn usage_usd(model: &str, usage: &Value) -> Option<f64> {
    let n = |k: &str| usage.get(k).and_then(Value::as_f64);
    // OpenRouter says what it billed.
    if let Some(cost) = n("cost") {
        return Some(cost);
    }
    let input = n("input_tokens")
        .map(|x| {
            x + 1.25 * n("cache_creation_input_tokens").unwrap_or(0.)
                + 0.1 * n("cache_read_input_tokens").unwrap_or(0.)
        })
        .or_else(|| n("prompt_tokens"))?;
    let output = n("output_tokens")
        .or_else(|| n("completion_tokens"))
        .unwrap_or(0.);
    let (i, o) = price_per_mtok(model);
    Some(input * i / 1e6 + output * o / 1e6)
}

/// A base address that is this computer (the desktop's AI bridge, a test's stand-in) rather than a paid API.
pub fn is_local(base: &str) -> bool {
    reqwest::Url::parse(base)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .is_some_and(|h| {
            let h = h.trim_matches(|c| c == '[' || c == ']');
            h == "localhost" || h == "::1" || h.starts_with("127.")
        })
}

/// Hold a metered call's ceiling for `company` before it is sent. Refused (in words) when the job or plan it works
/// for can't spend it. `own_key`: the company's own key (billed by the provider, counted at its price).
pub async fn hold(
    company: &str,
    what: &str,
    ceiling: f64,
    own_key: bool,
    spend_as: Option<(String, String)>,
) -> Result<Option<Held>, String> {
    spend::hold(Ask {
        company: company.to_owned(),
        what: what.to_owned(),
        ceiling_usd: ceiling,
        own_key,
        spend_as: Some(spend_as.unwrap_or_else(|| ("writing".into(), spend::WRITING.into()))),
        parent: None,
        can_shrink: false,
    })
    .await
}

pub use gtm_providers::spend::{company, for_company, note_company};

/// Headers to this computer's AI bridge: the company and job an ask is for.
pub const COMPANY_HEADER: &str = "x-gtm-company";
pub const JOB_HEADER: &str = "x-gtm-job";
