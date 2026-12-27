//! Display labels replacing `pipeline/engine/providers/names.ts:5-38`.
/// Outbound labels; internal gateway names are never displayed (names.ts:19-26).
pub fn provider_name(id: Option<&str>) -> Option<String> {
    let raw = id.filter(|s| !s.is_empty())?.trim();
    if let Some(name) = email_name(raw) {
        return Some(name.into());
    }
    let key = raw.split('.').next()?.to_lowercase();
    if ["treg", "composio", "jev", "openrouter", "routed"]
        .iter()
        .any(|s| key.contains(s))
    {
        return None;
    }
    Some(email_name(&key).map(str::to_owned).unwrap_or_else(|| {
        key.split(['-', '_'])
            .map(capitalize)
            .collect::<Vec<_>>()
            .join(" ")
    }))
}
fn email_name(key: &str) -> Option<&'static str> {
    match key {
        "blitzapi" => Some("Blitz"),
        "quickenrich" => Some("QuickEnrich"),
        "leadocean" => Some("LeadOcean"),
        "trykitt" => Some("Kitt"),
        "aiark" => Some("AI Ark"),
        "enrow" => Some("Enrow"),
        "tomba" => Some("Tomba"),
        "moltsets" => Some("Moltsets"),
        "dropleads" => Some("Dropleads"),
        "findymail" => Some("Findymail"),
        "limadata" => Some("LimaData"),
        "anymailfinder" => Some("Anymail Finder"),
        "prospeo" => Some("Prospeo"),
        "hunter" => Some("Hunter"),
        "leadsforge" => Some("Leadsforge"),
        "leadmagic" => Some("LeadMagic"),
        "dropcontact" => Some("Dropcontact"),
        "fiber-ai" => Some("Fiber AI"),
        "wiza" => Some("Wiza"),
        "aviato" => Some("Aviato"),
        "harvestapi" => Some("HarvestAPI"),
        "contactout" => Some("ContactOut"),
        "sixtyfour" => Some("Sixtyfour"),
        "orbisearch" => Some("OrbiSearch"),
        "datagma" => Some("Datagma"),
        "icypeas" => Some("Icypeas"),
        "millionverifier" => Some("MillionVerifier"),
        "bounceban" => Some("BounceBan"),
        "zerobounce" => Some("ZeroBounce"),
        "filtrat" => Some("Filtrat"),
        "scrubby" => Some("Scrubby"),
        "apollo" => Some("Apollo"),
        "site" => Some("Their site"),
        "site-email" => Some("Their site"),
        "name-pattern" => Some("Name pattern"),
        "generic-inbox" => Some("Generic inbox"),
        "mock-email-a" => Some("Blitz"),
        "mock-email-b" => Some("Kitt"),
        "mock-email" => Some("Blitz"),
        "mock-pattern" => Some("Tomba"),
        "mock-verify" => Some("MillionVerifier"),
        _ => None,
    }
}
pub(crate) fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
/// Search attempt labels replacing attempts.ts:50-55.
pub fn attempt_name(slug: &str) -> String {
    match slug {
        "serpstat" => "Serpstat".into(),
        "anyapi" => "AnyAPI".into(),
        "dataforseo" => "DataForSEO".into(),
        "seranking" => "SE Ranking".into(),
        "serpapi" => "SerpApi".into(),
        "spyfu" => "SpyFu".into(),
        "crawl4ai" => "Crawl4AI".into(),
        "litescrape" => "Litescrape".into(),
        "tikhub" => "TikHub".into(),
        "scrapecreators" => "ScrapeCreators".into(),
        "exa" => "Exa".into(),
        "serper" => "Serper".into(),
        "apify" => "Apify".into(),
        "hunter" => "Hunter".into(),
        "brave" => "Brave Search".into(),
        "tavily" => "Tavily".into(),
        "firecrawl" => "Firecrawl".into(),
        "openrouter" => "AI judge".into(),
        "fetchin" => "Fetchin".into(),
        _ => capitalize(slug),
    }
}
/// Default email step provider replacing names.ts:30.
pub fn default_provider(step: &str) -> Option<&'static str> {
    match step {
        "email.verify" => Some("millionverifier"),
        "email.pattern" => Some("tomba"),
        "email.guess" => Some("name-pattern"),
        _ => None,
    }
}
#[derive(Clone, Debug)]
pub struct ChainStep {
    pub provider: Option<String>,
    pub result: String,
    pub verify: bool,
}
/// History sentence replacing names.ts:35-38.
pub fn chain_text(chain: &[ChainStep]) -> String {
    if chain.is_empty() {
        return String::new();
    }
    format!(
        "Tried {}",
        chain
            .iter()
            .map(|c| format!(
                "{} ({})",
                c.provider.as_deref().unwrap_or(if c.verify {
                    "Verifier"
                } else {
                    "Email finders"
                }),
                c.result
            ))
            .collect::<Vec<_>>()
            .join(" → ")
    )
}
