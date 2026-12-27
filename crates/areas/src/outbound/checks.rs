//! Copy checks before Review, enforced in code (Node `outbound/checks.ts`). A failed check goes back to the writer once
//! with the reason, then to Review with a red tag. "block" problems stop the push until edited.

use super::spin::{PARTS, min_versions, versions_of};
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

/// The sender's own first name, filled by the sending tool per mailbox.
pub const SENDER_VAR: &str = "{{sendingAccountFirstName}}";

const SPAM: &[&str] = &[
    "free money",
    "act now",
    "limited time",
    "risk-free",
    "risk free",
    "no obligation",
    "100%",
    "winner",
    "urgent",
    "click here",
    "buy now",
    "order now",
    "cash",
    "earn money",
    "make money",
    "double your",
    "amazing",
    "incredible deal",
    "best price",
    "lowest price",
    "special promotion",
    "exclusive deal",
    "congratulations",
    "dear friend",
    "once in a lifetime",
    "unsubscribe",
    "viagra",
    "crypto",
    "bitcoin",
    "lose weight",
    "while supplies last",
    "apply now",
    "call now",
    "miracle",
    "this isn't spam",
    "not spam",
    "$$$",
];
fn spam_in(t: &str) -> Vec<&'static str> {
    let t = t.to_lowercase();
    SPAM.iter().copied().filter(|w| t.contains(w)).collect()
}

static VARS: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"\{\{[^}]*\}\}").expect("re"));

pub fn word_count(t: &str) -> usize {
    let t = VARS.replace_all(t, "x");
    crate::toolkit::js::trim(&t)
        .split(crate::toolkit::js::is_ws)
        .filter(|w| !w.is_empty())
        .count()
}
fn has_emoji(t: &str) -> bool {
    static R: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"\p{Extended_Pictographic}").expect("re"));
    R.is_match(t)
}
pub fn unfilled(t: &str) -> bool {
    static R: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
        fancy_regex::Regex::new(r"\{\{(?!sendingAccountFirstName\}\})[^}]*\}\}|\[[^\]]*\]|\{[^{}]*\|[^{}]*\}|\{[^{}]*\}").expect("re")
    });
    R.is_match(&t.replacen(SENDER_VAR, "", 1)).unwrap_or(false)
}

fn problem(check: &str, level: &str, text: String) -> Value {
    json!({ "check": check, "level": level, "text": text })
}

/// The email as sent: greeting, the personal part, the ask, sign-off, PS, opt-out line.
pub fn assemble(p: &Map<String, Value>) -> Value {
    let g = |k: &str| super::s(p.get(k).unwrap_or(&Value::Null));
    let ps = g("ps");
    let ps = if ps.is_empty() {
        String::new()
    } else {
        format!(
            "PS {}",
            regex::Regex::new(r"(?i)^p\.?s\.?\s*")
                .expect("re")
                .replace(&ps, "")
        )
    };
    let body = [
        g("greeting"),
        g("middle"),
        g("cta"),
        g("signoff"),
        ps,
        g("optout"),
    ]
    .iter()
    .map(|x| crate::toolkit::js::trim(x).to_owned())
    .filter(|x| !x.is_empty())
    .collect::<Vec<_>>()
    .join("\n\n");
    json!({ "subject": crate::toolkit::js::trim(&g("subject")), "body": body, "followup": crate::toolkit::js::trim(&g("followup")) })
}

/// Words that count toward length: everything but the sign-off and the opt-out line.
pub fn body_words(p: &Map<String, Value>) -> usize {
    let g = |k: &str| super::s(p.get(k).unwrap_or(&Value::Null));
    word_count(&[g("greeting"), g("middle"), g("cta"), g("ps")].join(" "))
}

pub struct Email<'a> {
    pub subject: &'a str,
    pub body: &'a str,
    pub followup: &'a str,
    pub words: usize,
    pub optout: &'a str,
}

/// Every check on one email. `cta_kind` is the judged kind of the chosen ask; `unnamed` are clients without OK to name.
pub fn check_email(e: &Email, cta: &str, cta_kind: Option<&str>, unnamed: &[String]) -> Vec<Value> {
    let mut out = vec![];
    if e.words > 75 {
        out.push(problem(
            "length",
            "flag",
            format!("{} words, over 75", e.words),
        ));
    } else if e.words > 45 {
        out.push(problem(
            "length",
            "flag",
            format!("{} words, over 45", e.words),
        ));
    } else if e.words < 25 {
        out.push(problem(
            "length",
            "flag",
            format!("{} words, under 25", e.words),
        ));
    }
    out.extend(subject_problems(e.subject));
    for (part, t) in [("email", e.body), ("follow-up", e.followup)] {
        if t.contains(['—', '–']) {
            out.push(problem(
                "punctuation",
                "flag",
                format!("Dash in the {part}"),
            ));
        }
        if unfilled(t) {
            out.push(problem(
                "placeholders",
                "block",
                format!("Unfilled placeholder in the {part}"),
            ));
        }
        let spam = spam_in(t);
        if !spam.is_empty() {
            out.push(problem(
                "spam",
                "flag",
                format!("Spam words in the {part}: {}", spam.join(", ")),
            ));
        }
    }
    if let Some(k) = cta_kind.filter(|k| !k.is_empty() && *k != cta) {
        out.push(problem(
            "cta",
            "flag",
            format!("The ask reads {k}; this variant's is {cta}"),
        ));
    }
    let opt = crate::toolkit::js::trim(e.optout);
    if opt.is_empty() || !e.body.contains(opt) {
        out.push(problem("optout", "block", "No opt-out line".into()));
    }
    let fw = word_count(e.followup);
    if fw == 0 {
        out.push(problem("followup", "block", "No follow-up".into()));
    } else if fw >= 40 {
        out.push(problem(
            "followup",
            "flag",
            format!("Follow-up {fw} words, 40 or more"),
        ));
    }
    let all = format!("{} {} {}", e.subject, e.body, e.followup);
    let named: Vec<&str> = unnamed
        .iter()
        .filter(|n| !n.is_empty())
        .filter(|n| {
            regex::Regex::new(&format!(r"(?i)\b{}\b", regex::escape(n)))
                .is_ok_and(|r| r.is_match(&all))
        })
        .map(String::as_str)
        .collect();
    if !named.is_empty() {
        out.push(problem(
            "names",
            "block",
            format!("Names {} without OK to name", named.join(", ")),
        ));
    }
    out
}

pub fn subject_problems(s: &str) -> Vec<Value> {
    let mut out = vec![];
    let n = word_count(s);
    if !(1..=3).contains(&n) {
        out.push(problem(
            "subject",
            "flag",
            format!("Subject {n} words, keep to 1–3"),
        ));
    }
    static FREE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(?i)\b(free|guarantee[ds]?)\b").expect("re"));
    if s.chars().any(|c| c.is_ascii_digit()) || has_emoji(s) || FREE.is_match(s) {
        out.push(problem(
            "subject",
            "flag",
            "Subject has a number, emoji, \"free\" or \"guarantee\"".into(),
        ));
    }
    out
}

/// Checks on a variant's sets, shown before the plan is approved. Returns problems per part.
pub fn check_sets(sets: &Value, unnamed: &[String], ps: bool) -> Map<String, Value> {
    sets_found(sets, unnamed, ps, false)
}
/// The ones that stop a plan: broken braces, an unknown variable, a client without OK to name, or nothing at all where
/// every email needs it (subject, opt-out line, follow-up). The rest is advice a person can approve past.
pub fn must_fix(sets: &Value, unnamed: &[String], ps: bool) -> Map<String, Value> {
    sets_found(sets, unnamed, ps, true)
}
fn sets_found(sets: &Value, unnamed: &[String], ps: bool, only_hard: bool) -> Map<String, Value> {
    static UNBAL: LazyLock<fancy_regex::Regex> =
        LazyLock::new(|| fancy_regex::Regex::new(r"\{(?!\{)[^{}]*$|^[^{}]*\}(?!\})").expect("re"));
    static UNKNOWN: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
        fancy_regex::Regex::new(r"\{\{(?!first_name|company|sendingAccountFirstName)[^}]*\}\}")
            .expect("re")
    });
    let mut out: Map<String, Value> = Map::new();
    let mut found = |hard: bool, p: &str, t: String| {
        if only_hard && !hard {
            return;
        }
        out.entry(p)
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .expect("arr")
            .push(Value::String(t));
    };
    for p in PARTS {
        let raw = sets[p].as_str().unwrap_or("");
        let vs = versions_of(raw);
        if p == "ps" && !ps && vs.is_empty() {
            continue;
        }
        if UNBAL.is_match(&VARS.replace_all(raw, "")).unwrap_or(false) {
            found(true, p, "Unbalanced { }".into());
        }
        let need = min_versions(p);
        if vs.len() < need {
            found(
                vs.is_empty() && ["subject", "optout", "followup"].contains(&p),
                p,
                format!(
                    "{} version{}, needs {need}+",
                    vs.len(),
                    if vs.len() == 1 { "" } else { "s" }
                ),
            );
        }
        for v in &vs {
            if p == "subject" {
                for x in subject_problems(v) {
                    let t = super::s(&x["text"]);
                    found(
                        false,
                        p,
                        format!("“{v}”: {}", t.strip_prefix("Subject ").unwrap_or(&t)),
                    );
                }
            }
            if v.contains(['—', '–']) {
                found(false, p, format!("“{v}”: has a dash"));
            }
            if UNKNOWN.is_match(v).unwrap_or(false) {
                found(true, p, format!("“{v}”: unknown variable"));
            }
            let spam = spam_in(v);
            if !spam.is_empty() {
                found(false, p, format!("“{v}”: spam words ({})", spam.join(", ")));
            }
            let lv = v.to_lowercase();
            let named: Vec<&str> = unnamed
                .iter()
                .filter(|n| !n.is_empty() && lv.contains(&n.to_lowercase()))
                .map(String::as_str)
                .collect();
            if !named.is_empty() {
                found(
                    true,
                    p,
                    format!("“{v}”: names {} without OK to name", named.join(", ")),
                );
            }
            if p == "followup" && word_count(v) >= 40 {
                found(
                    false,
                    p,
                    format!("“{}…”: 40+ words", crate::toolkit::js::slice(v, 40)),
                );
            }
        }
    }
    out
}

pub fn set_problem_count(x: &Map<String, Value>) -> usize {
    x.values().map(|a| a.as_array().map_or(0, Vec::len)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn style_never_stops_a_plan() {
        let five = |x: &str| [x; 5].join("\n");
        let sets = json!({
            "subject": "4 ways to save your team cash", "greeting": "Hi {{first_name}}", "cta": "Worth a look — today?",
            "signoff": "{{sendingAccountFirstName}}", "ps": "", "optout": five("Say pass"), "followup": five("crypto"),
        });
        assert!(set_problem_count(&check_sets(&sets, &[], false)) > 3);
        assert_eq!(must_fix(&sets, &[], false), Map::new());
        let stops = |k: &str, v: &str| {
            let mut s = sets.clone();
            s[k] = json!(v);
            must_fix(&s, &["Acme".to_owned()], false)
                .keys()
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(stops("cta", "Worth {a look|a call?"), ["cta"]);
        assert_eq!(stops("greeting", "Hi {{nickname}}"), ["greeting"]);
        assert_eq!(stops("followup", "Acme did it"), ["followup"]);
        assert_eq!(stops("optout", ""), ["optout"]);
    }
}
