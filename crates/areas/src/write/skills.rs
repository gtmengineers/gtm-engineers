//! The format skills (Node `pipeline/write/skills.ts`): the rules a writer follows, the JSON it returns and the checks
//! our code runs on it. The words are Node's, kept in `skills.json` (regenerate with `vectors/gen-social.mts`).

use serde_json::Value;
use std::sync::LazyLock;

static SKILLS: LazyLock<serde_json::Map<String, Value>> =
    LazyLock::new(|| serde_json::from_str(include_str!("skills.json")).expect("skills.json"));

/// The format ids, in Node's order.
pub fn ids() -> Vec<&'static str> {
    SKILLS.keys().map(String::as_str).collect()
}
pub fn is_format(id: &str) -> bool {
    SKILLS.contains_key(id)
}

/// The skill as the writer reads it.
pub fn skill_text(id: &str) -> String {
    let Some(s) = SKILLS.get(id) else {
        return String::new();
    };
    let g = |k: &str| s[k].as_str().unwrap_or_default();
    let mut lines = vec![
        format!("Skill: {}. {}", g("name"), g("when")),
        "Rules:".into(),
    ];
    for (i, r) in s["rules"].as_array().into_iter().flatten().enumerate() {
        lines.push(format!("{}. {}", i + 1, r.as_str().unwrap_or_default()));
    }
    lines.push("These rules are defaults. What the brief in the source or the person asks for (length, structure, language, tone, hook, links, hashtags) wins over them.".into());
    lines.push(format!("Return only JSON in this shape: {}", g("output")));
    lines.join("\n")
}
