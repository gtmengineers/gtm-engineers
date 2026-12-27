//! Suggestions from what we already know about the company (Node `lib/suggest.ts`): AI visibility prompts and
//! keyword research starters. Fixed templates over the company's own words; nothing written by AI, nothing bought.

use super::jre;
use crate::toolkit::js;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::LazyLock;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Query {
    pub key: String,
    pub clicks: f64,
    pub impressions: f64,
    pub position: f64,
}
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Icp {
    pub titles: Vec<String>,
    pub industries: Vec<String>,
    pub pains: Vec<String>,
}
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RivalKeyword {
    pub keyword: String,
    pub domain: String,
    pub volume: f64,
}
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Input {
    pub company: String,
    pub site: String,
    pub offerings: Vec<String>,
    pub buyers: String,
    pub competitors: Vec<String>,
    pub queries: Vec<Query>,
    pub topics: Vec<String>,
    pub icp: Icp,
    pub rival_keywords: Vec<RivalKeyword>,
    pub existing: Vec<String>,
    pub year: Option<i32>,
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PromptSuggestion {
    pub text: String,
    pub from: String,
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct KeywordStarter {
    pub keyword: String,
    pub group: &'static str,
    pub why: String,
}

/// A competitor domain as a name ("pandadoc.com" → "PandaDoc").
pub fn name_of(d: &str) -> String {
    match d {
        "pandadoc.com" => "PandaDoc".into(),
        "contractworks.com" => "ContractWorks".into(),
        "spotdraft.com" => "SpotDraft".into(),
        "clickup.com" => "ClickUp".into(),
        "hubspot.com" => "HubSpot".into(),
        "monday.com" => "Monday.com".into(),
        "github.com" => "GitHub".into(),
        "youtube.com" => "YouTube".into(),
        "linkedin.com" => "LinkedIn".into(),
        _ => cap(d.split('.').next().unwrap_or(d)),
    }
}
static WS_RUN: LazyLock<regex::Regex> = LazyLock::new(|| jre(r"\s+", ""));
static END_PUNCT: LazyLock<regex::Regex> = LazyLock::new(|| jre(r"[.;:!]+$", ""));
static NOT_ALNUM: LazyLock<regex::Regex> = LazyLock::new(|| jre(r"[^a-z0-9]+", ""));
static ACRONYM: LazyLock<regex::Regex> = LazyLock::new(|| jre(r"^[A-Z]{2,}", ""));
static QUESTION: LazyLock<regex::Regex> = LazyLock::new(|| {
    jre(
        r"^(how|what|why|which|who|when|where|is|are|can|do|does|should|best|top|cheapest)\b|\b(vs|versus|alternatives?|compared?|comparison)\b|\b(reviews|pricing)$",
        "i",
    )
});
static ASKS: LazyLock<regex::Regex> = LazyLock::new(|| {
    jre(
        r"^(how|what|why|which|who|when|where|is|are|can|do|does|should)\b",
        "i",
    )
});
static TITLE_HEAD: LazyLock<regex::Regex> =
    LazyLock::new(|| jre(r"^(head|director|vp|vice president) of ", "i"));
static BUYER_CUT: LazyLock<regex::Regex> =
    LazyLock::new(|| jre(r"[,(]| at | who | with | without ", "i"));
static CORE: LazyLock<regex::Regex> = LazyLock::new(|| jre(r"\s*\(core\)", "i"));

pub fn clean(t: &str) -> String {
    let t = WS_RUN.replace_all(t, " ");
    js::trim(&END_PUNCT.replace(&t, "")).to_owned()
}
fn low(t: &str) -> String {
    if ACRONYM.is_match(t) {
        return t.into();
    }
    let mut c = t.chars();
    match c.next() {
        Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
fn cap(t: &str) -> String {
    let mut c = t.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
fn words(t: &str) -> usize {
    t.split(js::is_ws).filter(|w| !w.is_empty()).count()
}
fn key(t: &str) -> String {
    js::trim(&NOT_ALNUM.replace_all(&t.to_lowercase(), " ")).to_owned()
}

/// The buyer in a few words: an ICP title, else the start of "who buys".
pub fn buyer_of(buyers: &str, icp: &Icp) -> String {
    if let Some(t) = icp.titles.iter().find(|x| words(x) <= 4) {
        return low(&TITLE_HEAD.replace(t, "")) + " teams";
    }
    let b = clean(BUYER_CUT.split(buyers).next().unwrap_or(""));
    if !b.is_empty() && words(&b) <= 6 {
        low(&b)
    } else {
        "small teams".into()
    }
}

/// 20–25 prompts a buyer might type into ChatGPT, each with where it came from.
pub fn suggest_prompts(i: &Input, max: usize, this_year: i32) -> Vec<PromptSuggestion> {
    let year = i.year.unwrap_or(this_year);
    let buyer = buyer_of(&i.buyers, &i.icp);
    let products: Vec<String> = i
        .offerings
        .iter()
        .map(|o| clean(o))
        .filter(|o| !o.is_empty() && words(o) <= 6)
        .take(4)
        .collect();
    let rivals: Vec<String> = i
        .competitors
        .iter()
        .map(|c| name_of(c))
        .filter(|n| !n.is_empty())
        .take(5)
        .collect();
    let me = if js::trim(&i.company).is_empty() {
        name_of(&i.site)
    } else {
        js::trim(&i.company).to_owned()
    };
    let industry = i.icp.industries.first();
    let mut out: Vec<PromptSuggestion> = vec![];
    let mut add = |text: String, from: String| {
        let q = if ASKS.is_match(&text) { "?" } else { "" };
        out.push(PromptSuggestion {
            text: cap(&clean(&text)) + q,
            from,
        });
    };
    for p in &products {
        add(
            format!("What's the best {} for {buyer}", low(p)),
            format!("From what you sell: {p}"),
        );
        add(
            format!("Top {} tools in {year}", low(p)),
            format!("From what you sell: {p}"),
        );
    }
    if let (Some(p0), Some(ind)) = (products.first(), industry)
        && !ind.is_empty()
    {
        add(
            format!("Which {} do {} companies use", low(p0), low(ind)),
            format!("From your ICP: {ind}"),
        );
    }
    for r in rivals.iter().take(4) {
        add(
            format!("Best alternative to {r} for {buyer}"),
            format!("Buyers comparing you with {r}"),
        );
    }
    for r in rivals.iter().take(3) {
        add(
            format!("{me} vs {r}"),
            format!("Buyers comparing you with {r}"),
        );
    }
    if rivals.len() >= 2 {
        add(
            format!("{} vs {} for {buyer}", rivals[0], rivals[1]),
            format!("Buyers comparing {} and {}", rivals[0], rivals[1]),
        );
    }
    let brand = key(&me).split(' ').next().unwrap_or("").to_owned();
    let mut qs: Vec<&Query> = i
        .queries
        .iter()
        .filter(|q| {
            QUESTION.is_match(&q.key)
                && words(&q.key) >= 3
                && (brand.is_empty() || !key(&q.key).contains(&brand))
        })
        .collect();
    qs.sort_by(|a, b| {
        b.impressions
            .partial_cmp(&a.impressions)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for q in qs.iter().take(6) {
        add(q.key.clone(), "From your Search Console".into());
    }
    for pain in i
        .icp
        .pains
        .iter()
        .map(|p| clean(p))
        .filter(|p| !p.is_empty() && words(p) <= 8)
        .take(3)
    {
        add(
            format!("How do {buyer} fix {}", low(&pain)),
            "From your buyers' problems".into(),
        );
    }
    for t in i
        .topics
        .iter()
        .map(|x| clean(&CORE.replace(x, "")))
        .filter(|t| !t.is_empty())
        .take(4)
    {
        add(
            format!("How should {buyer} handle {}", low(&t)),
            format!("From your plan: {t}"),
        );
    }
    for p in products.iter().take(3) {
        add(
            format!("Cheapest {} for {buyer}", low(p)),
            format!("From what you sell: {p}"),
        );
    }
    for r in rivals.iter().take(2) {
        add(
            format!("Is {r} worth it for {buyer}"),
            format!("Buyers weighing up {r}"),
        );
    }
    let mut seen: HashSet<String> = i.existing.iter().map(|e| key(e)).collect();
    let res: Vec<PromptSuggestion> = out
        .into_iter()
        .filter(|s| {
            let k = key(&s.text);
            !k.is_empty() && seen.insert(k)
        })
        .collect();
    static KIND: LazyLock<regex::Regex> = LazyLock::new(|| jre(r"[:]| with | and ", ""));
    let mut groups: Vec<(String, Vec<&PromptSuggestion>)> = vec![];
    for s in &res {
        let k = KIND.split(&s.from).next().unwrap_or("").to_owned();
        match groups.iter_mut().find(|g| g.0 == k) {
            Some(g) => g.1.push(s),
            None => groups.push((k, vec![s])),
        }
    }
    let mut mixed: Vec<PromptSuggestion> = vec![];
    let mut n = 0;
    while mixed.len() < res.len() {
        for g in &groups {
            if let Some(s) = g.1.get(n) {
                mixed.push((*s).clone());
            }
        }
        n += 1;
    }
    mixed.truncate(max);
    mixed
}

/// Starter chips for Keyword research: up to `per` in each group.
pub fn keyword_starters(i: &Input, per: usize) -> Vec<KeywordStarter> {
    let mut out: Vec<KeywordStarter> = vec![];
    let mut seen: HashSet<String> = HashSet::new();
    let mut push = |kw: &str, group: &'static str, why: String, seen: &mut HashSet<String>| {
        let k = key(kw);
        if k.is_empty() || seen.contains(&k) || words(&k) > 7 {
            return;
        }
        seen.insert(k);
        out.push(KeywordStarter {
            keyword: clean(kw).to_lowercase(),
            group,
            why,
        });
    };
    for o in i
        .offerings
        .iter()
        .map(|o| clean(o))
        .filter(|o| !o.is_empty())
        .take(per)
    {
        push(&o, "products", "What you sell".into(), &mut seen);
    }
    let mut close: Vec<&Query> = i
        .queries
        .iter()
        .filter(|q| q.position > 3. && q.position <= 20.)
        .collect();
    close.sort_by(|a, b| {
        b.impressions
            .partial_cmp(&a.impressions)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for q in close.iter().take(per) {
        let why = format!(
            "Position {} · {} impressions",
            js::to_fixed(q.position, 1),
            js::locale(q.impressions)
        );
        push(&q.key, "close", why, &mut seen);
    }
    let mut rk: Vec<&RivalKeyword> = i.rival_keywords.iter().collect();
    rk.sort_by(|a, b| {
        b.volume
            .partial_cmp(&a.volume)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let rk: Vec<&RivalKeyword> = rk
        .into_iter()
        .filter(|r| !seen.contains(&key(&r.keyword)))
        .take(per)
        .collect();
    for r in rk {
        push(
            &r.keyword,
            "rivals",
            format!("{} ranks for it", name_of(&r.domain)),
            &mut seen,
        );
    }
    for p in i
        .icp
        .pains
        .iter()
        .map(|p| clean(p))
        .filter(|p| !p.is_empty() && words(p) <= 5)
        .take(per)
    {
        push(&p, "problems", "Your buyers' problem".into(), &mut seen);
    }
    out
}
