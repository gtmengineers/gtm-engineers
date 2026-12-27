//! What a page is scored against (Node `pipeline/search/quality.ts`): the company's own name never becomes a target,
//! social posts and directories never set the targets, and one AI pass drops terms a marketer wouldn't add.

use super::text::jlen;
use crate::toolkit::js;
use regex::Regex;
use serde_json::Value;
use std::collections::HashSet;
use std::sync::LazyLock;

pub fn squash(x: &str) -> String {
    x.to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect()
}
/// `new URL(u).hostname` without www., lower case; "" when it isn't an address.
pub fn host_of(u: &str) -> String {
    let t = if has_scheme(u) {
        u.to_owned()
    } else {
        format!("https://{u}")
    };
    match url::Url::parse(&t) {
        Ok(x) => {
            let h = x.host_str().unwrap_or("").to_lowercase();
            h.strip_prefix("www.").map(str::to_owned).unwrap_or(h)
        }
        Err(_) => String::new(),
    }
}
/// `/^https?:\/\//i`.
pub fn has_scheme(u: &str) -> bool {
    let l = u.get(..8).unwrap_or(u).to_ascii_lowercase();
    l.starts_with("http://") || l.starts_with("https://")
}

static GENERIC_NAME: &[&str] = &[
    "labs",
    "lab",
    "inc",
    "llc",
    "ltd",
    "limited",
    "pvt",
    "private",
    "co",
    "company",
    "corp",
    "corporation",
    "group",
    "technologies",
    "technology",
    "tech",
    "solutions",
    "software",
    "systems",
    "services",
    "global",
    "digital",
    "ai",
    "io",
    "hq",
    "app",
    "the",
    "and",
    "consulting",
    "consultants",
    "partners",
    "studio",
    "studios",
    "agency",
    "works",
];

fn lev(a: &[char], b: &[char], max: usize) -> usize {
    if a.len().abs_diff(b.len()) > max {
        return max + 1;
    }
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i];
        let mut best = i;
        for j in 1..=b.len() {
            let v = (prev[j] + 1)
                .min(cur[j - 1] + 1)
                .min(prev[j - 1] + usize::from(a[i - 1] != b[j - 1]));
            cur.push(v);
            best = best.min(v);
        }
        if best > max {
            return max + 1;
        }
        prev = cur;
    }
    prev[b.len()]
}

pub struct Brand {
    pub full: Vec<String>,
    pub words: Vec<String>,
}
static NON_ALNUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^A-Za-z0-9]+").expect("re"));

/// The company's own names: full forms ("acmelabs") and the words that identify it ("acme").
pub fn brand_names(company: &str, site: &str, names: &[String]) -> Brand {
    let label = host_of(site).split('.').next().unwrap_or("").to_lowercase();
    let all: Vec<String> = std::iter::once(company.to_owned())
        .chain(names.iter().cloned())
        .filter(|x| !x.is_empty())
        .collect();
    let mut full: Vec<String> = vec![];
    for f in std::iter::once(label.clone()).chain(all.iter().map(|n| squash(n))) {
        if jlen(&f) >= 4 && !full.contains(&f) {
            full.push(f);
        }
    }
    let mut words: Vec<String> = vec![];
    let mut add = |w: String| {
        if !words.contains(&w) {
            words.push(w);
        }
    };
    for n in &all {
        for w in NON_ALNUM.split(n) {
            let k = w.to_lowercase();
            if jlen(&k) >= 3 && !GENERIC_NAME.contains(&k.as_str()) {
                add(k);
            }
        }
    }
    for g in GENERIC_NAME {
        if g.len() >= 2 && label.ends_with(g) && label.len() - g.len() >= 3 {
            add(label[..label.len() - g.len()].to_owned());
        }
    }
    if jlen(&label) >= 3 && all.is_empty() {
        add(label);
    }
    Brand { full, words }
}

static TOK_SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-z0-9]+").expect("re"));

/// True for a search for the company itself: "acme labs", "acmelabs", "acmx labs", "acme labs reviews", "acme".
pub fn brand_matcher(company: &str, site: &str, names: &[String]) -> impl Fn(&str) -> bool + use<> {
    let Brand { full, words } = brand_names(company, site, names);
    let full_c: Vec<Vec<char>> = full.iter().map(|f| f.chars().collect()).collect();
    move |q: &str| {
        let lower = js::trim(q).to_lowercase();
        if lower.is_empty() {
            return false;
        }
        let flat = squash(&lower);
        if full
            .iter()
            .any(|f| jlen(f) >= 5 && flat.contains(f.as_str()))
        {
            return true;
        }
        let toks: Vec<&str> = TOK_SPLIT.split(&lower).filter(|t| !t.is_empty()).collect();
        for i in 0..toks.len() {
            for n in 1..=3 {
                if i + n > toks.len() {
                    break;
                }
                let w: Vec<char> = toks[i..i + n].concat().chars().collect();
                if w.len() >= 4
                    && full_c.iter().any(|f| {
                        let m = if f.len() >= 8 { 2 } else { 1 };
                        lev(&w, f, m) <= m
                    })
                {
                    return true;
                }
            }
            let t: Vec<char> = toks[i].chars().collect();
            if words.iter().any(|d| {
                let dc: Vec<char> = d.chars().collect();
                t == dc || (dc.len() >= 6 && lev(&t, &dc, 1) <= 1)
            }) {
                return true;
            }
        }
        false
    }
}

static SOCIAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(^|\.)(linkedin\.com|x\.com|twitter\.com|facebook\.com|fb\.com|instagram\.com|youtube\.com|youtu\.be|tiktok\.com|pinterest\.[a-z.]+|threads\.net)$").expect("re")
});
static DIRECTORY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(^|\.)(crunchbase\.com|glassdoor\.[a-z.]+|zoominfo\.com|indeed\.com|ambitionbox\.com|rocketreach\.co|apollo\.io|signalhire\.com|dnb\.com|owler\.com|pitchbook\.com|tracxn\.com|cbinsights\.com|justdial\.com|yellowpages\.[a-z.]+|bbb\.org|tofler\.in|zaubacorp\.com|opencorporates\.com|f6s\.com|wellfound\.com|angel\.co|craft\.co|leadiq\.com|lusha\.com|contactout\.com)$").expect("re")
});
/// Why a ranking page doesn't count as a top page to learn from, or "" when it does.
pub fn usable_row(url: &str, site: &str) -> &'static str {
    let h = host_of(url);
    let s = host_of(site);
    if !s.is_empty() && (h == s || h.ends_with(&format!(".{s}"))) {
        return "yours";
    }
    if SOCIAL.is_match(&h) {
        return "social";
    }
    if DIRECTORY.is_match(&h) {
        return "directory";
    }
    ""
}

#[derive(Debug, Clone)]
pub struct GscQuery {
    pub query: String,
    pub clicks: f64,
    pub impressions: f64,
}
#[derive(Debug, Clone, PartialEq)]
pub enum Topic {
    Found { keyword: String, from: &'static str },
    None { why: &'static str },
}
pub const WHY_HOME: &str = "Home pages are scored on what you sell, not your name";
pub const WHY_PAGE: &str =
    "Only searches for your name reach this page, and its title doesn't say what it's about";

fn words_of(s: &str) -> Vec<String> {
    TOK_SPLIT
        .split(&s.to_lowercase())
        .filter(|w| jlen(w) > 2)
        .map(|w| w.strip_suffix('s').unwrap_or(w).to_owned())
        .collect()
}
static OFFER_CLEAN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-z0-9&+\- ]+").expect("re"));
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("re"));
fn clean_offering(s: &str) -> String {
    let s = s.to_lowercase();
    let s = OFFER_CLEAN.replace_all(&s, " ");
    js::trim(&SPACES.replace_all(&s, " ")).to_owned()
}
fn word_n(s: &str) -> usize {
    SPACES.split(s).count()
}

pub struct TopicIn<'a> {
    pub given: &'a str,
    pub queries: &'a [GscQuery],
    pub page_topic: &'a str,
    pub offerings: &'a [String],
    pub is_brand: &'a dyn Fn(&str) -> bool,
    pub home: bool,
}
/// The search a page is scored against. Never the company's own name.
pub fn pick_topic(i: &TopicIn) -> Topic {
    let given = js::trim(i.given).to_lowercase();
    let ok = |q: &str| !q.is_empty() && word_n(q) <= 8 && !(i.is_brand)(q);
    let mut qs: Vec<&GscQuery> = i
        .queries
        .iter()
        .filter(|q| ok(&js::trim(&q.query).to_lowercase()))
        .collect();
    qs.sort_by(|a, b| {
        b.clicks
            .partial_cmp(&a.clicks)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(
                b.impressions
                    .partial_cmp(&a.impressions)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
    });
    let queries: Vec<String> = qs
        .iter()
        .map(|q| js::trim(&q.query).to_lowercase())
        .collect();
    let offerings: Vec<String> = i
        .offerings
        .iter()
        .map(|o| clean_offering(o))
        .filter(|o| !o.is_empty() && o.split(' ').count() <= 6 && !(i.is_brand)(o))
        .collect();
    if i.home {
        let sells: HashSet<String> = offerings.iter().flat_map(|o| words_of(o)).collect();
        let fits = std::iter::once(given.clone())
            .chain(queries.iter().cloned())
            .filter(|q| !q.is_empty())
            .find(|q| ok(q) && words_of(q).iter().any(|w| sells.contains(w)));
        if let Some(f) = fits {
            return Topic::Found {
                keyword: f,
                from: "search",
            };
        }
        if let Some(o) = offerings.first() {
            return Topic::Found {
                keyword: o.clone(),
                from: "offering",
            };
        }
    }
    if ok(&given) {
        return Topic::Found {
            keyword: given,
            from: "search",
        };
    }
    if let Some(q) = queries.first() {
        return Topic::Found {
            keyword: q.clone(),
            from: "search",
        };
    }
    let t = js::trim(i.page_topic).to_lowercase();
    if !t.is_empty() && !(i.is_brand)(&t) {
        return Topic::Found {
            keyword: t,
            from: "page",
        };
    }
    Topic::None {
        why: if i.home { WHY_HOME } else { WHY_PAGE },
    }
}

/// "Scored against “vapt services” · top 5 pages".
pub fn basis_line(keyword: &str, from: &str, n: usize) -> String {
    let what = match from {
        "offering" => " (what you sell)",
        "page" => " (from the page title)",
        _ => "",
    };
    format!("Scored against “{keyword}”{what} · top {n} pages")
}

pub const VET_TIMEOUT_MS: u64 = 90_000;
pub const VET_SYSTEM: &str = "You are a careful B2B content marketer. Reply with JSON only.";
pub fn vet_prompt(rest: &[String], company: &str, offerings: &[String], keyword: &str) -> String {
    [
        format!(
            "Company: {}. Sells: {}. Page topic: “{keyword}”.",
            if company.is_empty() { "this company" } else { company },
            if offerings.is_empty() { "not given".to_owned() } else { offerings.join(", ") }
        ),
        "These terms come from the pages Google ranks for that topic. Which would a marketer for this company NOT add to the page?".into(),
        "Drop: names of other companies, products or people; dates; filler; anything off-topic or about a different business. Keep words buyers of this topic use.".into(),
        format!("Terms: {}", serde_json::to_string(rest).unwrap_or_default()),
        r#"Reply with one JSON object only: {"drop": ["term", ...]}"#.into(),
    ]
    .join("\n")
}
pub struct Vet {
    pub kept: Vec<String>,
    pub dropped: Vec<String>,
    pub vetted: bool,
}
/// Read the AI's reply to the term check. Any bad reply keeps every term.
pub fn vet_reply(terms: &[String], reply: Option<&str>) -> Vet {
    let keep_all = || Vet {
        kept: terms.to_vec(),
        dropped: vec![],
        vetted: false,
    };
    let rest = &terms[1.min(terms.len())..];
    let Some(reply) = reply else {
        return keep_all();
    };
    let t = Regex::new(r"(?i)```(?:json)?")
        .expect("re")
        .replace_all(reply, "")
        .into_owned();
    let (Some(a), Some(b)) = (t.find('{'), t.rfind('}')) else {
        return keep_all();
    };
    if b < a {
        return keep_all();
    }
    let Ok(v) = serde_json::from_str::<Value>(&t[a..=b]) else {
        return keep_all();
    };
    let drop: Vec<String> = match v.get("drop") {
        None | Some(Value::Null) => vec![],
        Some(Value::Array(a)) if a.iter().all(Value::is_string) => a
            .iter()
            .map(|x| js::trim(&x.as_str().unwrap_or("").to_lowercase()).to_owned())
            .collect(),
        _ => return keep_all(),
    };
    if !v.is_object() {
        return keep_all();
    }
    let drop: HashSet<String> = drop.into_iter().collect();
    let dropped: Vec<String> = rest
        .iter()
        .filter(|x| drop.contains(&x.to_lowercase()))
        .cloned()
        .collect();
    if dropped.len() as f64 > 0.8 * rest.len() as f64 {
        return keep_all();
    }
    let mut kept = vec![terms[0].clone()];
    kept.extend(
        rest.iter()
            .filter(|x| !drop.contains(&x.to_lowercase()))
            .cloned(),
    );
    Vet {
        kept,
        dropped,
        vetted: true,
    }
}
