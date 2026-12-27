//! What Outbound's, LinkedIn's, Newsletter's and PR's background jobs get back from the outside while outward and paid
//! calls are off (the app's `pipeline/providers/outbound-data.ts`, `prospect-data.ts`, `sending.ts` and
//! `connections.ts`): answers made on the spot from the inputs, in the providers' shapes, the same every time for the
//! same inputs; and the requests Instantly and Composio would be sent, as the dry runs keep them (keys masked).
use crate::toolkit::js;
use serde_json::{Map, Value, json};

/// `$` per found email and per person found (the app's OB_PRICES).
pub const PRICE_EMAIL: f64 = 0.03;
/// `$` a row found by ICP search (the app's PROSPECT_PRICES).
pub const PRICE_PERSON: f64 = 0.01;
pub const PRICE_COMPANY: f64 = 0.005;

/// The app's djb2-style hash over code points (`(n * 33 + c.charCodeAt(0)) >>> 0`, from 5381).
pub fn djb(s: &str) -> u32 {
    let mut n: u64 = 5381;
    let mut buf = [0u16; 2];
    for c in s.chars() {
        let unit = c.encode_utf16(&mut buf)[0];
        n = (n * 33 + u64::from(unit)) & 0xffff_ffff;
    }
    n as u32
}
/// prospect-data's hash: `djb` mixed twice (`Math.imul`), so neighbouring inputs land far apart.
pub fn mix(s: &str) -> u32 {
    let n = djb(s);
    let n = (n ^ (n >> 16)).wrapping_mul(2_246_822_507);
    (n ^ (n >> 13)).wrapping_mul(3_266_489_909)
}

/// `s.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "").slice(0, 40)`.
pub fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
        } else if !out.ends_with('-') || out.is_empty() {
            out.push('-');
        }
    }
    let out = out.strip_prefix('-').unwrap_or(&out);
    let out = out.strip_suffix('-').unwrap_or(out);
    js::slice(out, 40)
}

/// A web address's host without `www.` ("" when it isn't one).
fn host(u: &str) -> String {
    url::Url::parse(u)
        .ok()
        .and_then(|x| x.host_str().map(str::to_owned))
        .map(|h| h.strip_prefix("www.").map_or(h.clone(), str::to_owned))
        .unwrap_or_default()
}
/// `typeof v === "string" ? v : v == null ? "" : String(v)`.
fn st(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js::string(v)
    }
}
/// `a ?? b` over JSON.
fn or<'a>(a: &'a Value, b: &'a Value) -> &'a Value {
    if a.is_null() { b } else { a }
}

// ---- Outbound: work emails and buying-group people (outbound-data.ts) ------------------------------------------------

/// A work-email search's answer: the email (None when nothing was found), verified | risky | none, and who found it.
#[derive(Debug, Clone, PartialEq)]
pub struct EmailFind {
    pub email: Option<String>,
    pub status: &'static str,
    pub provider: String,
}
/// What the email waterfall says for this person while data calls are off: most verified, some catch-all (risky),
/// some not found, by name.
pub fn find_email(name: &str, domain: &str) -> EmailFind {
    let k = djb(name) % 10;
    let first = name.split(' ').next().unwrap_or("").to_lowercase();
    let email = (k < 8).then(|| format!("{first}@{domain}"));
    let status = match &email {
        None => "none",
        Some(_) if k != 7 => "verified",
        Some(_) => "risky",
    };
    EmailFind {
        email,
        status,
        provider: if k < 4 { "blitzapi" } else { "trykitt" }.into(),
    }
}

/// The base of Instantly's API (INSTANTLY_BASE_URL, else theirs), without a trailing slash.
pub fn instantly_base() -> String {
    let b = std::env::var("INSTANTLY_BASE_URL")
        .unwrap_or_else(|_| "https://api.instantly.ai/api/v2".into());
    b.strip_suffix('/').map_or(b.clone(), str::to_owned)
}
const MASK: &str = "•••";
/// A request as a dry run keeps it (the app's `describe`): method, url, headers with keys masked, body.
fn req(method: &str, url: String, headers: Value, body: Option<Value>) -> Value {
    let mut m = Map::new();
    m.insert("method".into(), json!(method));
    m.insert("url".into(), json!(url));
    m.insert("headers".into(), headers);
    if let Some(b) = body {
        m.insert("body".into(), b);
    }
    Value::Object(m)
}
fn instantly_headers() -> Value {
    json!({ "authorization": MASK, "content-type": "application/json" })
}
/// Instantly: make the campaign (dry run).
pub fn instantly_create(body: Value) -> Value {
    req(
        "POST",
        format!("{}/campaigns", instantly_base()),
        instantly_headers(),
        Some(body),
    )
}
/// Instantly: add the leads to the campaign (dry run). Each lead's `custom` becomes `custom_variables` when it has keys.
pub fn instantly_add_leads(campaign: &str, leads: Vec<Value>) -> Value {
    req(
        "POST",
        format!("{}/leads/add", instantly_base()),
        instantly_headers(),
        Some(
            json!({ "campaign_id": campaign, "skip_if_in_workspace": true, "verify_leads_on_import": false, "leads": leads }),
        ),
    )
}
/// Instantly: start the campaign (dry run).
pub fn instantly_activate(campaign: &str) -> Value {
    req(
        "POST",
        format!(
            "{}/campaigns/{}/activate",
            instantly_base(),
            crate::abm_linkedin::util::encode_uri_component(campaign)
        ),
        instantly_headers(),
        Some(json!({})),
    )
}

/// A reply in the company's Instantly inbox.
#[derive(Debug, Clone)]
pub struct Inbound {
    pub id: String,
    pub from: String,
    pub text: String,
}
/// New replies while sending is off: one recorded reply per lead given (alternating a meeting ask and a price ask),
/// and the request a live poll would send.
pub fn poll_replies(leads: &[(String, String)]) -> (Vec<Inbound>, Value) {
    let emails = leads
        .iter()
        .enumerate()
        .map(|(i, (email, _))| Inbound {
            id: format!("fx-{}", djb(email)),
            from: email.clone(),
            text: if i % 2 == 1 {
                "Can you send pricing for a team of 5?"
            } else {
                "Sounds useful. Do you have time Tuesday?"
            }
            .into(),
        })
        .collect();
    let r = req(
        "GET",
        format!("{}/emails?email_type=received&limit=100", instantly_base()),
        json!({ "authorization": MASK }),
        None,
    );
    (emails, r)
}
/// A reply's kind as Outbound's inbox sorts it: More info, Interested or Not now.
pub fn reply_intent(text: &str) -> &'static str {
    let t = text.to_lowercase();
    if ["pric", "cost", "how much"].iter().any(|w| t.contains(w)) {
        "More info"
    } else if ["time", "call", "tuesday", "thursday", "meet"]
        .iter()
        .any(|w| t.contains(w))
    {
        "Interested"
    } else {
        "Not now"
    }
}

// ---- Composio (the company's own connections), dry runs ---------------------------------------------------------------

/// Composio's tool slugs the media jobs use.
pub const LINKEDIN_POST: &str = "LINKEDIN_CREATE_LINKED_IN_POST";
pub const MAILCHIMP_CREATE: &str = "MAILCHIMP_ADD_CAMPAIGN";
pub const MAILCHIMP_SEND: &str = "MAILCHIMP_SEND_CAMPAIGN";
/// What running a Composio tool would send (connections off: nothing goes out).
pub fn composio_execute(tool: &str, company: &str, args: Value) -> Value {
    let b = std::env::var("COMPOSIO_BASE_URL")
        .unwrap_or_else(|_| "https://backend.composio.dev".into());
    let b = b.strip_suffix('/').map_or(b.clone(), str::to_owned);
    req(
        "POST",
        format!(
            "{b}/api/v3/tools/execute/{}",
            crate::abm_linkedin::util::encode_uri_component(tool)
        ),
        json!({ "x-api-key": MASK, "content-type": "application/json" }),
        Some(json!({ "user_id": company, "arguments": args })),
    )
}

// ---- Next steps: people and companies by ICP, news, podcasts (prospect-data.ts) ------------------------------------

const FIRST: [&str; 12] = [
    "Avery", "Jordan", "Riley", "Morgan", "Casey", "Quinn", "Taylor", "Reese", "Drew", "Jamie",
    "Rowan", "Skyler",
];
const LAST: [&str; 12] = [
    "Nguyen", "Patel", "Brooks", "Kim", "Garcia", "Owens", "Shah", "Lopez", "Reid", "Hale",
    "Ortiz", "Wells",
];
const WORDS: [&str; 12] = [
    "North", "Summit", "Harbor", "Cedar", "Bright", "Atlas", "Clear", "Pine", "Granite", "River",
    "Beacon", "Maple",
];
const WORDS2: [&str; 12] = [
    "Point", "Field", "Ridge", "Stone", "Bay", "Gate", "Lake", "Peak", "Grove", "Mill", "Crest",
    "Ford",
];
const ENDS: [&str; 6] = ["Group", "Partners", "Labs", "Works", "Co", "Systems"];
const CITIES: [&str; 8] = [
    "Austin, TX",
    "Denver, CO",
    "Columbus, OH",
    "Raleigh, NC",
    "Phoenix, AZ",
    "Portland, OR",
    "Nashville, TN",
    "Madison, WI",
];
const OUTLETS: [&str; 4] = [
    "Industry Dive",
    "Trade Weekly",
    "Business Journal",
    "Tech Report",
];

/// A made-up company (name, domain); `i` past a seed gives a different one for each of the first 144.
fn company(k: u32, i: usize) -> (String, String) {
    let j = (k % 144) as usize + i;
    let n = format!(
        "{}{} {}",
        WORDS[j % 12],
        WORDS2[(j / 12) % 12].to_lowercase(),
        ENDS[((k >> 4) % 6) as usize]
    );
    let d = format!(
        "{}.example",
        n.to_lowercase()
            .chars()
            .filter(|c| !js::is_ws(*c))
            .collect::<String>()
    );
    (n, d)
}

/// A person found for an ICP.
#[derive(Debug, Clone, PartialEq)]
pub struct FoundPerson {
    pub name: String,
    pub title: String,
    pub company: String,
    pub domain: String,
    pub city: String,
    pub linkedin: String,
}
/// A company found for an ICP.
#[derive(Debug, Clone, PartialEq)]
pub struct FoundCompany {
    pub name: String,
    pub domain: String,
    pub employees: f64,
    pub city: String,
}

/// People search's answer for an ICP while data calls are off (`icp` is the saved ICP: name, titles…), read as the
/// app reads the provider's rows.
pub fn people_by_icp(icp: &Value, limit: usize) -> Vec<FoundPerson> {
    let name = js::tpl(&icp["name"]);
    let titles_src = match &icp["titles"] {
        Value::Null => "Head of Operations".to_owned(),
        v => js::string(v),
    };
    let re = regex::Regex::new(r"\s*[·,]\s*").expect("re");
    let titles: Vec<String> = re
        .split(&titles_src)
        .filter(|t| !t.is_empty())
        .map(str::to_owned)
        .collect();
    (0..limit)
        .map(|i| {
            let k = mix(&format!("{name}{i}"));
            let (cn, cd) = company(k >> 2, 0);
            let first_part = cd.split('.').next().unwrap_or("").to_owned();
            FoundPerson {
                name: format!(
                    "{} {}",
                    FIRST[(k % 12) as usize],
                    LAST[((k >> 5) % 12) as usize]
                ),
                title: if titles.is_empty() {
                    String::new()
                } else {
                    titles[i % titles.len()].clone()
                },
                company: cn,
                domain: cd,
                city: CITIES[((k >> 7) % 8) as usize].into(),
                linkedin: format!("https://www.linkedin.com/in/{first_part}-{}", k % 997),
            }
        })
        .filter(|p| !p.name.is_empty())
        .collect()
}
/// Company search's answer for an ICP while data calls are off.
pub fn companies_by_icp(icp: &Value, limit: usize) -> Vec<FoundCompany> {
    let name = js::tpl(&icp["name"]);
    let base = mix(&format!("{name}:companies"));
    (0..limit)
        .map(|i| {
            let k = mix(&format!("{name}:c{i}"));
            let (cn, cd) = company(base, i);
            FoundCompany {
                name: cn,
                domain: cd,
                employees: f64::from(20 + (k % 480)),
                city: CITIES[((k >> 3) % 8) as usize].into(),
            }
        })
        .filter(|c| !c.name.is_empty())
        .collect()
}

/// A news article found for a topic.
#[derive(Debug, Clone, PartialEq)]
pub struct Article {
    pub title: String,
    pub outlet: String,
    pub author: String,
    pub date: String,
}
/// News search's answer for a topic while data calls are off: five articles.
pub fn news(topic: &str) -> Vec<Article> {
    const LEADS: [&str; 5] = [
        "What's next for",
        "Why buyers rethink",
        "The state of",
        "Small teams and",
        "A field guide to",
    ];
    (0..5)
        .map(|i| {
            let k = mix(&format!("{topic}{i}"));
            let url = format!("https://news.example/{k}");
            let source = Value::String(OUTLETS[(k % 4) as usize].into());
            Article {
                title: format!("{} {topic}", LEADS[i]),
                outlet: st(or(&source, &json!(host(&url)))),
                author: format!(
                    "{} {}",
                    FIRST[((k >> 2) % 12) as usize],
                    LAST[((k >> 6) % 12) as usize]
                ),
                date: js::slice(&format!("2026-12-0{}", (i % 7) + 1), 10),
            }
        })
        .filter(|a| !a.title.is_empty())
        .collect()
}

/// A podcast show found for a topic.
#[derive(Debug, Clone, PartialEq)]
pub struct Show {
    pub show: String,
    pub host: String,
    pub episode: String,
}
/// Podcast search's answer for a topic while data calls are off: four shows. None where the app's own code throws
/// (an empty topic: it upper-cases a first letter that isn't there).
pub fn podcasts(topic: &str) -> Option<Vec<Show>> {
    const PRE: [&str; 4] = ["The", "Inside", "Practical", "Modern"];
    let first = topic.split(' ').next().unwrap_or("");
    let mut ch = first.chars();
    let cap = ch.next()?.to_uppercase().collect::<String>() + ch.as_str();
    Some(
        (0..4)
            .map(|i| {
                let k = mix(&format!("pod:{topic}{i}"));
                Show {
                    show: format!("{} {cap} Show", PRE[i]),
                    host: format!(
                        "{} {}",
                        FIRST[(k % 12) as usize],
                        LAST[((k >> 4) % 12) as usize]
                    ),
                    episode: format!("Episode {}: {topic} in practice", 40 + (k % 90)),
                }
            })
            .filter(|s| !s.episode.is_empty())
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hashes_are_the_apps() {
        // node: [..."Jane Doe"].reduce((n, c) => (n * 33 + c.charCodeAt(0)) >>> 0, 5381)
        assert_eq!(djb("Jane Doe"), 4_183_405_659);
        assert_eq!(djb("😀x"), 7_686_810);
        assert_eq!(djb(""), 5381);
        // node: prospect-data's h("Legal ops0")
        assert_eq!(mix("Legal ops0"), 1_155_113_780);
        assert_eq!(mix("😀x"), 897_212_802);
    }
    #[test]
    fn slugs_like_the_app() {
        assert_eq!(slug("  Legal Ops: Q1 list! "), "legal-ops-q1-list");
        assert_eq!(slug("--a--"), "a");
        assert_eq!(slug("Ünïcode"), "n-code");
        assert_eq!(slug("!!!"), "");
    }
    #[test]
    fn replies_sort_by_their_words() {
        assert_eq!(reply_intent("Can you send pricing?"), "More info");
        assert_eq!(reply_intent("Do you have time Tuesday?"), "Interested");
        assert_eq!(reply_intent("No thanks"), "Not now");
    }
    #[test]
    fn podcasts_need_a_topic() {
        assert!(podcasts("").is_none());
        let s = podcasts("contract review").expect("shows");
        assert_eq!(s[0].show, "The Contract Show");
    }
}
