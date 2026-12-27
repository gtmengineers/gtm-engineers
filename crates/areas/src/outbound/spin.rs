//! Spintax and the balanced picker (Node `outbound/spin.ts`). Sets are written as {a|b|c} (nesting allowed) or one
//! version per line. `{{variables}}` are literal.

use serde_json::{Map, Value, json};
use std::sync::LazyLock;

pub const PARTS: [&str; 7] = [
    "subject", "greeting", "cta", "signoff", "ps", "optout", "followup",
];
pub fn part_label(p: &str) -> &'static str {
    match p {
        "subject" => "Subject",
        "greeting" => "Greeting",
        "cta" => "Ask",
        "signoff" => "Sign-off",
        "ps" => "PS",
        "optout" => "Opt-out line",
        _ => "Follow-up",
    }
}
/// Fewest versions per part.
pub fn min_versions(p: &str) -> usize {
    match p {
        "greeting" | "signoff" => 3,
        _ => 5,
    }
}

static VAR: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^\{\{\s*[A-Za-z_][A-Za-z0-9_]*\s*\}\}").expect("re"));
static VARS: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"\{\{[^}]*\}\}").expect("re"));
static SPANS_LINES: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"\{[^{}]*\n[^{}]*\}").expect("re"));
static SPACES: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new("[ \t]+").expect("re"));
static BEFORE_PUNCT: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(" ([,.?!;:])").expect("re"));

fn trim(s: &str) -> &str {
    crate::toolkit::js::trim(s)
}

/// Every version a set can produce, in order, at most `cap`.
pub fn versions(src: &str, cap: usize) -> Vec<String> {
    let text = trim(src);
    if text.is_empty() {
        return vec![];
    }
    if text.contains('\n') && !SPANS_LINES.is_match(&VARS.replace_all(text, "")) {
        let mut out: Vec<String> = vec![];
        for line in text.split('\n').map(trim).filter(|l| !l.is_empty()) {
            for v in versions(line, cap) {
                if out.len() < cap && !out.contains(&v) {
                    out.push(v);
                }
            }
        }
        return out;
    }
    let mut out: Vec<String> = vec![];
    for v in expand(text, cap) {
        let v = SPACES.replace_all(&v, " ");
        let v = BEFORE_PUNCT.replace_all(&v, "$1");
        let v = trim(&v).to_owned();
        if !out.contains(&v) {
            out.push(v);
        }
    }
    out.retain(|v| !v.is_empty());
    out.truncate(cap);
    out
}
pub fn versions_of(src: &str) -> Vec<String> {
    versions(src, 200)
}

enum Piece {
    Lit(String),
    Alts(Vec<String>),
}

fn expand(text: &str, cap: usize) -> Vec<String> {
    let mut acc = vec![String::new()];
    for p in parse(text) {
        let opts: Vec<String> = match p {
            Piece::Lit(s) => vec![s],
            Piece::Alts(a) => a.iter().flat_map(|alt| expand(alt, cap)).collect(),
        };
        let mut next = vec![];
        'outer: for a in &acc {
            for o in &opts {
                if next.len() >= cap {
                    continue 'outer;
                }
                next.push(format!("{a}{o}"));
            }
        }
        acc = next;
    }
    acc
}

fn var_at(c: &[char], i: usize) -> Option<usize> {
    if c.get(i) != Some(&'{') {
        return None;
    }
    let rest: String = c[i..].iter().take(200).collect();
    VAR.find(&rest).map(|m| rest[..m.end()].chars().count())
}

fn parse(s: &str) -> Vec<Piece> {
    let c: Vec<char> = s.chars().collect();
    let mut out = vec![];
    let mut lit = String::new();
    let mut i = 0;
    while i < c.len() {
        if let Some(n) = var_at(&c, i) {
            lit.extend(&c[i..i + n]);
            i += n;
            continue;
        }
        if c[i] == '{' {
            let (mut depth, mut j) = (0i32, i);
            let mut cur = String::new();
            let mut alts = vec![];
            while j < c.len() {
                if let Some(n) = var_at(&c, j) {
                    cur.extend(&c[j..j + n]);
                    j += n;
                    continue;
                }
                let ch = c[j];
                if ch == '{' {
                    depth += 1;
                    if depth == 1 {
                        j += 1;
                        continue;
                    }
                } else if ch == '}' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                } else if ch == '|' && depth == 1 {
                    alts.push(std::mem::take(&mut cur));
                    j += 1;
                    continue;
                }
                cur.push(ch);
                j += 1;
            }
            if depth != 0 {
                lit.extend(&c[i..]);
                break;
            }
            alts.push(cur);
            if !lit.is_empty() {
                out.push(Piece::Lit(std::mem::take(&mut lit)));
            }
            out.push(Piece::Alts(alts));
            i = j + 1;
            continue;
        }
        lit.push(c[i]);
        i += 1;
    }
    if !lit.is_empty() {
        out.push(Piece::Lit(lit));
    }
    out
}

/// True when the text still has spin in it ({a|b}).
pub fn has_spin(s: &str) -> bool {
    static R: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"\{[^{}]*\|[^{}]*\}").expect("re"));
    // `\{(?!\{)` is implied: `[^{}]*` can't start with `{`.
    R.is_match(&VARS.replace_all(s, ""))
}

/// FNV-1a over UTF-16 code units (Node `hash`).
pub fn hash(s: &str) -> u32 {
    let mut x: u32 = 2_166_136_261;
    for u in s.encode_utf16() {
        x ^= u32::from(u);
        x = x.wrapping_mul(16_777_619);
    }
    x
}

/// Least-used first; ties broken by a hash of the seed. Mutates `counts`.
pub fn pick_balanced(n: usize, counts: &mut Vec<i64>, seed: &str) -> i64 {
    if n == 0 {
        return -1;
    }
    while counts.len() < n {
        counts.push(0);
    }
    let min = *counts[..n].iter().min().expect("n > 0");
    let tied: Vec<usize> = (0..n).filter(|i| counts[*i] == min).collect();
    let i = tied[hash(seed) as usize % tied.len()];
    counts[i] += 1;
    i as i64
}

pub type Counts = Map<String, Value>;

/// Running counts per part for one variant, from picks already made.
pub fn count_picks(all: &[Value]) -> std::collections::BTreeMap<String, Vec<i64>> {
    let mut c: std::collections::BTreeMap<String, Vec<i64>> =
        PARTS.iter().map(|p| ((*p).to_owned(), vec![])).collect();
    for pk in all {
        for p in PARTS {
            if let Some(i) = pk[p].as_f64().filter(|i| *i >= 0.) {
                let i = i as usize;
                let v = c.get_mut(p).expect("part");
                while v.len() <= i {
                    v.push(0);
                }
                v[i] += 1;
            }
        }
    }
    c
}

/// One person's picks across every part of a variant, balanced (mutates counts).
pub fn pick_all(
    sets: &Value,
    counts: &mut std::collections::BTreeMap<String, Vec<i64>>,
    seed: &str,
) -> Value {
    let mut out = Map::new();
    for p in PARTS {
        let n = versions_of(sets[p].as_str().unwrap_or("")).len();
        if n > 0 {
            let c = counts.entry(p.into()).or_default();
            out.insert(p.into(), json!(pick_balanced(n, c, &format!("{seed}:{p}"))));
        }
    }
    Value::Object(out)
}

/// The chosen version of each part.
pub fn resolve(sets: &Value, picks: &Value) -> Map<String, Value> {
    PARTS
        .iter()
        .map(|p| {
            let v = match picks[*p].as_f64() {
                None => String::new(),
                Some(i) if i < 0. => String::new(),
                Some(i) => versions_of(sets[*p].as_str().unwrap_or(""))
                    .get(i as usize)
                    .cloned()
                    .unwrap_or_default(),
            };
            ((*p).to_owned(), Value::String(v))
        })
        .collect()
}

/// Balanced variant for the next person.
pub fn pick_variant(
    keys: &[String],
    used: &mut std::collections::HashMap<String, i64>,
    seed: &str,
) -> String {
    let mut counts: Vec<i64> = keys.iter().map(|k| *used.get(k).unwrap_or(&0)).collect();
    let i = pick_balanced(keys.len(), &mut counts, seed);
    let k = keys[i as usize].clone();
    *used.entry(k.clone()).or_insert(0) += 1;
    k
}
