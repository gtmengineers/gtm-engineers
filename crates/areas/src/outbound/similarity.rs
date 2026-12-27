//! The similarity check (Node `outbound/similarity.ts`): each email against the rest of its campaign by 3-word overlap;
//! any sentence in more than 20% of a day's emails is flagged.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub const PAIR_LIMIT: f64 = 0.6;
pub const SENTENCE_SHARE: f64 = 0.2;

static VARS: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"\{\{[^}]*\}\}").expect("re"));
static OTHER: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"[^a-z0-9'\s]").expect("re"));

fn words(t: &str) -> Vec<String> {
    let t = t.to_lowercase();
    let t = VARS.replace_all(&t, " ");
    let t = OTHER.replace_all(&t, " ");
    t.split(crate::toolkit::js::is_ws)
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

pub fn trigrams(t: &str) -> HashSet<String> {
    let w = words(t);
    (0..w.len().saturating_sub(2))
        .map(|i| format!("{} {} {}", w[i], w[i + 1], w[i + 2]))
        .collect()
}

pub fn overlap_sets(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.;
    }
    let both = a.iter().filter(|x| b.contains(*x)).count() as f64;
    both / (a.len() as f64 + b.len() as f64 - both)
}
/// Share of 3-word phrases two texts have in common, 0–1.
pub fn overlap(a: &str, b: &str) -> f64 {
    overlap_sets(&trigrams(a), &trigrams(b))
}

/// Node `split(/(?<=[.?!])\s+|\n+/)`, each piece as its words, kept when 4+ words.
fn sentences(t: &str) -> Vec<String> {
    let c: Vec<char> = t.chars().collect();
    let mut parts = vec![];
    let (mut start, mut i) = (0, 0);
    while i < c.len() {
        let after_punct = i > 0 && matches!(c[i - 1], '.' | '?' | '!');
        if after_punct && crate::toolkit::js::is_ws(c[i]) {
            let mut j = i;
            while j < c.len() && crate::toolkit::js::is_ws(c[j]) {
                j += 1;
            }
            parts.push(c[start..i].iter().collect::<String>());
            start = j;
            i = j;
            continue;
        }
        if c[i] == '\n' {
            let mut j = i;
            while j < c.len() && c[j] == '\n' {
                j += 1;
            }
            parts.push(c[start..i].iter().collect::<String>());
            start = j;
            i = j;
            continue;
        }
        i += 1;
    }
    parts.push(c[start..].iter().collect());
    parts
        .iter()
        .map(|s| words(s).join(" "))
        .filter(|s| s.split(' ').count() >= 4)
        .collect()
}

/// Sentences of 4+ words used in more than 20% of the emails (and in at least 3).
pub fn repeated_sentences(texts: &[String]) -> Vec<(String, usize, f64)> {
    let n = texts.len();
    if n < 3 {
        return vec![];
    }
    let mut order: Vec<String> = vec![];
    let mut count: HashMap<String, usize> = HashMap::new();
    for t in texts {
        let mut seen = HashSet::new();
        for s in sentences(t) {
            if seen.insert(s.clone()) {
                if !count.contains_key(&s) {
                    order.push(s.clone());
                }
                *count.entry(s).or_insert(0) += 1;
            }
        }
    }
    let mut out: Vec<(String, usize, f64)> = order
        .into_iter()
        .filter_map(|s| {
            let c = count[&s];
            (c >= 3 && c as f64 / n as f64 > SENTENCE_SHARE).then(|| (s, c, c as f64 / n as f64))
        })
        .collect();
    out.sort_by_key(|a| std::cmp::Reverse(a.1));
    out
}

/// Does this text contain a flagged sentence?
pub fn uses_sentence(text: &str, flagged: &HashSet<String>) -> bool {
    sentences(text).iter().any(|s| flagged.contains(s))
}
