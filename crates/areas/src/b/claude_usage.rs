//! The person's own Claude account said something about its usage (item 6): "Third-party apps now draw from
//! your extra usage", out of credits, or its plan limit. The chat shows a plain card under that answer: it's their own
//! Claude account, what that means, a link to their Claude usage page and how to carry on.
//!
//! Read from three places: the desktop bridge's `notice` event (kept on the job as `progress.usage`), the answer's own
//! words (Claude Code sometimes says it as the answer), and a failed answer's message (the bridge's "Your Claude plan
//! limit is reached").
use serde_json::Value;

/// Claude Code's extra-usage and credit wordings. Specific on purpose: an answer that only talks about "usage" never
/// shows the card.
const EXTRA: &[&str] = &[
    "draw from your extra usage",
    "draws from your extra usage",
    "drawing from your extra usage",
    "using your extra usage",
    "out of extra usage",
    "extra usage limit",
    "extra usage is off",
    "extra usage is not enabled",
    "turn on extra usage",
    "credit balance is too low",
    "out of usage credits",
];

/// Claude's plan-limit wordings (the bridge's own and Claude Code's).
const LIMIT: &[&str] = &[
    "your claude plan limit is reached",
    "claude ai usage limit reached",
    "you've hit your limit",
    "5-hour limit reached",
    "weekly limit reached",
];

/// Which card a text calls for: `extra_usage` (extra usage or credits) or `limit` (the plan's limit).
pub fn notice(text: &str) -> Option<&'static str> {
    let s = text.to_lowercase().replace('’', "'");
    if EXTRA.iter().any(|w| s.contains(w)) {
        return Some("extra_usage");
    }
    if LIMIT.iter().any(|w| s.contains(w)) {
        return Some("limit");
    }
    None
}

/// The card for one answer: the bridge's notice first, else what the answer or its failure said.
pub fn of_answer(progress: &Value, text: &str) -> Option<&'static str> {
    match progress["usage"].as_str() {
        Some("extra_usage") => Some("extra_usage"),
        Some("limit") => Some("limit"),
        _ => notice(text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn claude_usage_messages_are_read() {
        assert_eq!(
            notice("Third-party apps now draw from your extra usage. Learn more"),
            Some("extra_usage")
        );
        assert_eq!(notice("Credit balance is too low"), Some("extra_usage"));
        assert_eq!(
            notice("Your Claude plan limit is reached; it resets at 3pm"),
            Some("limit")
        );
        assert_eq!(
            notice("Claude AI usage limit reached|1767225600"),
            Some("limit")
        );
        assert_eq!(notice("You’ve hit your limit · resets 3pm"), Some("limit"));
        // An ordinary answer about usage numbers never shows it.
        assert_eq!(notice("Your page's usage of keywords is up 12%."), None);
        assert_eq!(notice("Your ChatGPT plan limit for Codex is reached"), None);
        // The bridge's notice wins (said on stderr, not in the answer).
        assert_eq!(
            of_answer(&json!({ "usage": "extra_usage" }), "Here is your plan."),
            Some("extra_usage")
        );
        assert_eq!(of_answer(&json!({}), "Here is your plan."), None);
    }
}
