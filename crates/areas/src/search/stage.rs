//! Where a searcher is: ready to buy, comparing options, or learning (Node `lib/search-stage.ts`).

use super::jre;
use std::sync::LazyLock;

static UNDOT: LazyLock<regex::Regex> = LazyLock::new(|| jre(r"\b(?:[a-z]\.){2,}[a-z]?\.?", ""));
/// Dotted acronyms as one word ("n.o.c" → "noc").
pub fn undot(k: &str) -> String {
    UNDOT
        .replace_all(k, |m: &regex::Captures| m[0].replace('.', ""))
        .into_owned()
}
static SERVICES: LazyLock<regex::Regex> = LazyLock::new(|| {
    jre(
        r"\bservices?\b|\bmanaged\b|consult|agency|outsourc|as a service|\bassessments?\b|penetration testing|\baudit",
        "i",
    )
});
/// "services" or "software", from the company's own pitch and offerings.
pub fn seller_kind(pitch: &str, offerings: &[String]) -> &'static str {
    if SERVICES.is_match(&format!("{pitch} {}", offerings.join(" "))) {
        "services"
    } else {
        "software"
    }
}
pub static LEARN: LazyLock<regex::Regex> = LazyLock::new(|| {
    jre(
        r"^(what|why|how|when|who|which|is|are|does|do)\b|\bmeaning\b|\bmeans\b|\bdefin|\bstands? for\b|\bexplained\b|\bexamples?\b|\btutorial\b|\bwiki\b|\bguide\b",
        "",
    )
});
static COMPARE: LazyLock<regex::Regex> = LazyLock::new(|| {
    jre(
        r"\b(best|top|vs|versus|alternatives?|compare|comparison|reviews?|rated|ranking)\b",
        "",
    )
});
static BUY_SERVICES: LazyLock<regex::Regex> = LazyLock::new(|| {
    jre(
        r"\b(services?|providers?|compan(y|ies)|firms?|agenc(y|ies)|consult\w*|outsourc\w*|as a service|managed|pricing|prices?|costs?|quotes?|hire|vendors?|near me|solutions?|partners?)\b",
        "",
    )
});
static BUY_SOFTWARE: LazyLock<regex::Regex> = LazyLock::new(|| {
    jre(
        r"\b(software|tools?|platforms?|apps?|solutions?|pricing|prices?|costs?|vendors?|systems?|demo|free trial)\b",
        "",
    )
});
/// "buy" | "compare" | "learn" from the words and the keyword data's own intents.
pub fn stage_of(keyword: &str, intents: &[String], kind: &str) -> &'static str {
    let k = undot(keyword);
    if LEARN.is_match(&k) {
        return "learn";
    }
    if COMPARE.is_match(&k) {
        return "compare";
    }
    let buy = if kind == "services" {
        &*BUY_SERVICES
    } else {
        &*BUY_SOFTWARE
    };
    if buy.is_match(&k) || intents.iter().any(|i| i.contains("transactional")) {
        return "buy";
    }
    if intents.iter().any(|i| i.contains("commercial")) {
        return "compare";
    }
    "learn"
}
pub fn stage_rank(s: &str) -> i32 {
    match s {
        "buy" => 3,
        "compare" => 2,
        "learn" => 1,
        _ => 0,
    }
}
