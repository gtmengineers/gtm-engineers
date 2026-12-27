//! A keyword that can mean two things (Node `pipeline/search/meaning.ts`): "how gtm works" is about Google Tag Manager
//! in Google's top 10, but for a go-to-market company it means go-to-market. Free and on our side: the short forms in
//! the keyword, how the top results spell them out, and how the company's own words do. When the results mostly mean
//! one thing the company never says, and the company's words spell it another way, the brief asks "Which GTM do you
//! mean?" before anything is written.
use super::jre;
use super::serp::Organic;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

const STOP: &[&str] = &[
    "a", "an", "the", "and", "or", "for", "to", "of", "in", "on", "at", "by", "vs", "how", "what",
    "why", "who", "is", "are", "do", "does", "can", "best", "top", "free", "new", "use", "with",
    "my", "your", "our", "it", "its", "be", "get", "make", "work", "works", "tool", "tools",
    "guide", "list", "ideas", "tips", "near", "me", "you", "we", "app", "apps",
];
const SMALL: &[&str] = &["to", "of", "and", "for", "&", "the", "a", "in", "on"];
fn small(w: &str) -> bool {
    SMALL.contains(&w.to_lowercase().as_str())
}

/// Tokens in the keyword that could be a short form: 2–5 letters, not an everyday word.
pub fn short_forms(keyword: &str) -> Vec<String> {
    static SHORT: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"^[a-z][a-z0-9]{1,4}$").expect("re"));
    let low = keyword.to_lowercase();
    let mut out: Vec<String> = vec![];
    for t in low.split(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit()) {
        if SHORT.is_match(t) && !STOP.contains(&t) && !out.iter().any(|x| x == t) {
            out.push(t.to_owned());
        }
    }
    out
}

/// One spelled-out form: its key (lower case words) and how it's shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub key: String,
    pub label: String,
}
struct Word {
    w: String,
    at: usize,
    hyphen_next: bool,
}
fn u16_len(s: &str) -> usize {
    s.encode_utf16().count()
}
fn u16_slice(t: &[u16], a: usize, b: usize) -> String {
    let b = b.min(t.len());
    let a = a.min(b);
    String::from_utf16_lossy(&t[a..b])
}

/// Spelled-out forms of `term` in a text: runs of words whose first letters spell it ("go-to-market", "Google Tag
/// Manager"). Counted only when written as a name (Title Case), joined by hyphens, or next to the short form itself,
/// so ordinary prose ("good time management") doesn't count.
pub fn expansions(term: &str, text: &str) -> Vec<Found> {
    static PART: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"[A-Za-z][A-Za-z']*|[-–]|[^A-Za-z\-–]+").expect("re"));
    static SPACE: LazyLock<regex::Regex> = LazyLock::new(|| jre(r"^\s+$", ""));
    let letters: Vec<char> = term
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase())
        .collect();
    let n = letters.len();
    if n < 2 {
        return vec![];
    }
    let near = jre(&format!(r"\b{term}\b"), "i");
    let parts: Vec<&str> = PART.find_iter(text).map(|m| m.as_str()).collect();
    let mut words: Vec<Word> = vec![];
    let mut pos = 0;
    for (i, p) in parts.iter().enumerate() {
        if p.starts_with(|c: char| c.is_ascii_alphabetic()) {
            let next = parts.get(i + 1).copied();
            words.push(Word {
                w: (*p).to_owned(),
                at: pos,
                hyphen_next: next == Some("-") || next == Some("–"),
            });
        } else if *p != "-" && *p != "–" && !SPACE.is_match(p) && !words.is_empty() {
            words.push(Word {
                w: String::new(),
                at: pos,
                hyphen_next: false,
            });
        }
        pos += u16_len(p);
    }
    let t16: Vec<u16> = text.encode_utf16().collect();
    let mut out = vec![];
    let mut seen = HashSet::new();
    let mut i = 0;
    while i + n <= words.len() {
        let run = &words[i..i + n];
        i += 1;
        if run.iter().any(|x| x.w.is_empty()) {
            continue;
        }
        let first = |x: &Word| x.w.chars().next().map(|c| c.to_ascii_lowercase());
        if !run.iter().zip(&letters).all(|(x, l)| first(x) == Some(*l)) {
            continue;
        }
        if small(&run[0].w) || small(&run[n - 1].w) {
            continue;
        }
        if run
            .iter()
            .all(|x| x.w.to_lowercase() == term.to_lowercase())
        {
            continue;
        }
        let hyphened = run[..n - 1].iter().all(|x| x.hyphen_next);
        let named = run
            .iter()
            .all(|x| small(&x.w) || x.w.starts_with(|c: char| c.is_ascii_uppercase()));
        let last = &run[n - 1];
        let around = u16_slice(
            &t16,
            run[0].at.saturating_sub(40),
            last.at + u16_len(&last.w) + 40,
        );
        if !hyphened && !named && !near.is_match(&around) {
            continue;
        }
        let label = if hyphened {
            run.iter()
                .map(|x| x.w.to_lowercase())
                .collect::<Vec<_>>()
                .join("-")
        } else {
            run.iter()
                .map(|x| x.w.as_str())
                .collect::<Vec<_>>()
                .join(" ")
        };
        let key = run
            .iter()
            .map(|x| x.w.as_str())
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        if seen.insert(key.clone()) {
            out.push(Found { key, label });
        }
    }
    out
}

/// The question to ask (`{ term, top, options }`), or None when the keyword means what the company means (or nothing
/// is clear enough to ask).
pub fn detect_meaning(keyword: &str, hits: &[Organic], about: &str) -> Option<Value> {
    if about.trim().is_empty() || hits.len() < 3 {
        return None;
    }
    let all = format!(
        "{} {about}",
        hits.iter()
            .map(|h| format!("{} {}", h.title, h.snippet))
            .collect::<Vec<_>>()
            .join(" ")
    );
    for term in short_forms(keyword) {
        if !jre(&format!(r"\b{}\b", term.to_uppercase()), "").is_match(&all) {
            continue;
        }
        // How the top results spell it out, by how many results use each (first seen first on a tie).
        let mut order: Vec<String> = vec![];
        let mut count: HashMap<String, (String, usize)> = HashMap::new();
        for h in hits.iter().take(10) {
            for f in expansions(&term, &format!("{}. {}", h.title, h.snippet)) {
                let c = count.entry(f.key.clone()).or_insert_with(|| {
                    order.push(f.key.clone());
                    (f.label.clone(), 0)
                });
                c.1 += 1;
            }
        }
        let mut ranked: Vec<&String> = order.iter().collect();
        ranked.sort_by(|a, b| count[*b].1.cmp(&count[*a].1));
        let Some(top) = ranked.first().map(|k| (*k).clone()) else {
            continue;
        };
        let (top_label, top_n) = count[&top].clone();
        let share = top_n as f64 / hits.len().min(10) as f64;
        if top_n < 3 && share < 0.3 {
            continue;
        }
        let ours = expansions(&term, about);
        if ours.iter().any(|f| f.key == top) {
            continue;
        }
        let fit: Vec<&Found> = ours.iter().filter(|f| f.key != top).collect();
        if fit.is_empty() {
            continue;
        }
        let mut options: Vec<Value> = fit
            .iter()
            .take(2)
            .map(|f| json!({ "label": f.label, "fits": true, "results": count.get(&f.key).map_or(0, |c| c.1) }))
            .collect();
        options.push(json!({ "label": top_label, "fits": false, "results": top_n }));
        return Some(json!({ "term": term.to_uppercase(), "top": top_label, "options": options }));
    }
    None
}
