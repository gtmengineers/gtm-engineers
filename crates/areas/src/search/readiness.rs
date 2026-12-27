//! AI readiness (Node `lib/readiness.ts` + `pipeline/search/readiness.ts`): read the site's public files the way an AI
//! crawler would and grade them. Free: plain fetches, no paid data. Kept per company for a day (company_state, key
//! "readiness"); "Check again" reads afresh. Fix drafts: robots.txt lines and JSON-LD from facts, llms.txt by the AI.

use super::sitemap::{self, GetOpts, Got, bare_host, same_site};
use super::{Fail, Search, jre};
use crate::toolkit::js;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::HashSet;
use std::sync::LazyLock;

pub struct Bot {
    pub token: &'static str,
    pub owner: &'static str,
    pub kind: &'static str,
    pub what: &'static str,
}
pub const BOTS: &[Bot] = &[
    Bot {
        token: "OAI-SearchBot",
        owner: "OpenAI",
        kind: "search",
        what: "ChatGPT search results",
    },
    Bot {
        token: "ChatGPT-User",
        owner: "OpenAI",
        kind: "user",
        what: "Pages ChatGPT opens when someone asks",
    },
    Bot {
        token: "Claude-SearchBot",
        owner: "Anthropic",
        kind: "search",
        what: "Claude's search results",
    },
    Bot {
        token: "Claude-User",
        owner: "Anthropic",
        kind: "user",
        what: "Pages Claude opens when someone asks",
    },
    Bot {
        token: "PerplexityBot",
        owner: "Perplexity",
        kind: "search",
        what: "Perplexity answers",
    },
    Bot {
        token: "Perplexity-User",
        owner: "Perplexity",
        kind: "user",
        what: "Pages Perplexity opens when someone asks",
    },
    Bot {
        token: "Googlebot",
        owner: "Google",
        kind: "search",
        what: "Google Search and AI Overviews",
    },
    Bot {
        token: "Bingbot",
        owner: "Microsoft",
        kind: "search",
        what: "Bing and Copilot answers",
    },
    Bot {
        token: "Applebot",
        owner: "Apple",
        kind: "search",
        what: "Siri and Spotlight",
    },
    Bot {
        token: "GPTBot",
        owner: "OpenAI",
        kind: "training",
        what: "Training OpenAI's models",
    },
    Bot {
        token: "ClaudeBot",
        owner: "Anthropic",
        kind: "training",
        what: "Training Claude",
    },
    Bot {
        token: "Google-Extended",
        owner: "Google",
        kind: "training",
        what: "Gemini training and grounding (not Search ranking)",
    },
    Bot {
        token: "Applebot-Extended",
        owner: "Apple",
        kind: "training",
        what: "Training Apple's models",
    },
    Bot {
        token: "CCBot",
        owner: "Common Crawl",
        kind: "training",
        what: "Common Crawl, used to train many models",
    },
    Bot {
        token: "Bytespider",
        owner: "ByteDance",
        kind: "training",
        what: "Training ByteDance's models",
    },
    Bot {
        token: "meta-externalagent",
        owner: "Meta",
        kind: "training",
        what: "Training Meta AI",
    },
];
/// The user agents the bots send, for the firewall check.
pub const BOT_UA: &[(&str, &str)] = &[
    (
        "OAI-SearchBot",
        "Mozilla/5.0 AppleWebKit/537.36 (KHTML, like Gecko); compatible; OAI-SearchBot/1.0; +https://openai.com/searchbot",
    ),
    (
        "Claude-SearchBot",
        "Mozilla/5.0 AppleWebKit/537.36 (KHTML, like Gecko; compatible; Claude-SearchBot/1.0; +https://www.anthropic.com)",
    ),
    (
        "PerplexityBot",
        "Mozilla/5.0 AppleWebKit/537.36 (KHTML, like Gecko; compatible; PerplexityBot/1.0; +https://perplexity.ai/perplexitybot)",
    ),
];

// ---- robots.txt (RFC 9309) ------------------------------------------------------------------------------------------
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub allow: bool,
    pub path: String,
}
#[derive(Debug, Clone, PartialEq)]
pub struct RGroup {
    pub agents: Vec<String>,
    pub rules: Vec<Rule>,
}
static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"#.*$").expect("re"));
static FIELD: LazyLock<Regex> = LazyLock::new(|| jre(r"^([A-Za-z-]+)\s*:\s*(.*)$", "s"));
pub fn parse_robots(text: &str) -> Vec<RGroup> {
    let mut groups: Vec<RGroup> = vec![];
    let mut last_was_agent = false;
    for raw in text.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        let line = js::trim(&COMMENT.replace(raw, "")).to_owned();
        if line.is_empty() {
            continue;
        }
        let Some(m) = FIELD.captures(&line) else {
            continue;
        };
        let key = m[1].to_lowercase();
        let val = js::trim(&m[2]).to_owned();
        if key == "user-agent" {
            if groups.is_empty() || !last_was_agent {
                groups.push(RGroup {
                    agents: vec![],
                    rules: vec![],
                });
            }
            groups
                .last_mut()
                .expect("group")
                .agents
                .push(val.to_lowercase());
            last_was_agent = true;
            continue;
        }
        last_was_agent = false;
        let Some(cur) = groups.last_mut() else {
            continue;
        };
        if key == "allow" || key == "disallow" {
            if key == "disallow" && val.is_empty() {
                continue;
            }
            cur.rules.push(Rule {
                allow: key == "allow",
                path: val,
            });
        }
    }
    groups
}
fn to_re(p: &str) -> Option<Regex> {
    let end = p.ends_with('$');
    let p = if end { &p[..p.len() - 1] } else { p };
    let body = p
        .split('*')
        .map(regex::escape)
        .collect::<Vec<_>>()
        .join(".*");
    Regex::new(&format!("^{body}{}", if end { "$" } else { "" })).ok()
}
/// Is `path` allowed for `bot`? The most specific group, then the longest matching rule; Allow wins a tie.
pub fn allowed(groups: &[RGroup], bot: &str, path: &str) -> bool {
    let b = bot.to_lowercase();
    let mut mine: Vec<&RGroup> = groups.iter().filter(|g| g.agents.contains(&b)).collect();
    if mine.is_empty() {
        mine = groups
            .iter()
            .filter(|g| g.agents.iter().any(|a| a == "*"))
            .collect();
    }
    let mut best: Option<&Rule> = None;
    for r in mine.iter().flat_map(|g| g.rules.iter()) {
        let Some(re) = to_re(&r.path) else { continue };
        if !re.is_match(path) {
            continue;
        }
        let len = super::text::jlen(&r.path.replace('*', ""));
        let bl = best.map_or(-1, |b| super::text::jlen(&b.path.replace('*', "")) as i64);
        if len as i64 > bl || (len as i64 == bl && r.allow && !best.is_some_and(|b| b.allow)) {
            best = Some(r);
        }
    }
    best.is_none_or(|b| b.allow)
}
static SM_LINE: LazyLock<Regex> = LazyLock::new(|| jre(r"^\s*sitemap\s*:\s*(\S+)", "im"));
pub fn robots_sitemap_lines(text: &str) -> Vec<String> {
    SM_LINE
        .captures_iter(text)
        .map(|m| m[1].to_owned())
        .collect()
}

// ---- HTML -----------------------------------------------------------------------------------------------------------
static NUM_ENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&#(\d+);").expect("re"));
fn ent(s: &str) -> String {
    let s = s
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'");
    NUM_ENT
        .replace_all(&s, |c: &regex::Captures| {
            let n: u64 = c[1].parse().unwrap_or(0);
            let unit = (n % 65536) as u32;
            char::from_u32(unit)
                .map(String::from)
                .unwrap_or_else(|| "\u{fffd}".into())
        })
        .into_owned()
}
static COMMENTS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<!--.*?-->").expect("re"));
static HIDDEN: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        "script", "style", "noscript", "template", "svg", "iframe", "head",
    ]
    .iter()
    .map(|t| jre(&format!(r"<{t}\b[\s\S]*?</{t}>"), "i"))
    .collect()
});
static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").expect("re"));
static WS: LazyLock<Regex> = LazyLock::new(|| jre(r"\s+", ""));
/// The words a reader sees without running JavaScript.
pub fn visible_text(html: &str) -> String {
    let mut body = COMMENTS.replace_all(html, " ").into_owned();
    // JS: one alternation with a back-reference; the earliest opening tag of any kind wins. Same result per kind
    // unless kinds nest, which pages don't do for these tags.
    loop {
        let first = HIDDEN
            .iter()
            .filter_map(|re| re.find(&body).map(|m| (m.start(), m.end())))
            .min_by_key(|x| x.0);
        match first {
            Some((a, b)) => body.replace_range(a..b, " "),
            None => break,
        }
    }
    let t = ent(&TAG.replace_all(&body, " "));
    js::trim(&WS.replace_all(&t, " ")).to_owned()
}
static WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\p{L}\p{N}][\p{L}\p{N}'’-]*").expect("re"));
pub fn word_count(t: &str) -> usize {
    WORD.find_iter(t).count()
}
fn attr(tag: &str, name: &str) -> Option<String> {
    let re = jre(
        &format!(r#"\b{name}\s*=\s*("([^"]*)"|'([^']*)'|([^\s>]+))"#),
        "i",
    );
    let c = re.captures(tag)?;
    (2..=4).find_map(|i| c.get(i).map(|m| m.as_str().to_owned()))
}
static META: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<meta\b[^>]*>").expect("re"));
pub fn meta(html: &str, key: &str) -> Option<String> {
    for t in META.find_iter(html) {
        let t = t.as_str();
        let k = attr(t, "name")
            .or_else(|| attr(t, "property"))
            .unwrap_or_default()
            .to_lowercase();
        if k == key.to_lowercase() {
            let v = js::trim(&ent(&attr(t, "content").unwrap_or_default())).to_owned();
            return (!v.is_empty()).then_some(v);
        }
    }
    None
}
static TITLE: LazyLock<Regex> = LazyLock::new(|| jre(r"<title\b[^>]*>([\s\S]*?)</title>", "i"));
pub fn title_of(html: &str) -> Option<String> {
    TITLE
        .captures(html)
        .map(|m| js::trim(&WS.replace_all(&ent(&m[1]), " ")).to_owned())
}
static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<link\b[^>]*>").expect("re"));
static CANON: LazyLock<Regex> = LazyLock::new(|| jre(r#"\brel\s*=\s*["']?canonical"#, "i"));
pub fn canonical_of(html: &str) -> Option<String> {
    LINK.find_iter(html)
        .find(|m| CANON.is_match(m.as_str()))
        .and_then(|m| attr(m.as_str(), "href"))
}
static LANG: LazyLock<Regex> =
    LazyLock::new(|| jre(r#"<html\b[^>]*\blang\s*=\s*["']?([\w-]+)"#, "i"));
pub fn lang_of(html: &str) -> Option<String> {
    LANG.captures(html).map(|m| m[1].to_owned())
}
static LD: LazyLock<Regex> = LazyLock::new(|| {
    jre(
        r#"<script\b[^>]*type\s*=\s*["']?application/ld\+json["']?[^>]*>([\s\S]*?)</script>"#,
        "i",
    )
});
static CDATA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^<!\[CDATA\[|\]\]>$").expect("re"));
/// Every schema.org type in the page's JSON-LD (inside @graph too), blocks that don't parse, and sameAs links.
pub fn json_ld_types(html: &str) -> (Vec<String>, usize, Vec<String>) {
    fn push(xs: &mut Vec<String>, x: String) {
        if !xs.contains(&x) {
            xs.push(x);
        }
    }
    fn walk(v: &Value, depth: usize, types: &mut Vec<String>, same: &mut Vec<String>) {
        if depth > 6 {
            return;
        }
        match v {
            Value::Array(a) => a.iter().for_each(|x| walk(x, depth + 1, types, same)),
            Value::Object(o) => {
                match o.get("@type") {
                    Some(Value::Array(a)) => a.iter().for_each(|x| push(types, js::string(x))),
                    Some(t) if js::truthy(t) => push(types, js::string(t)),
                    _ => {}
                }
                match o.get("sameAs") {
                    Some(Value::Array(a)) => a
                        .iter()
                        .filter_map(Value::as_str)
                        .for_each(|x| push(same, x.into())),
                    Some(Value::String(x)) if !x.is_empty() => push(same, x.clone()),
                    _ => {}
                }
                for (k, x) in o {
                    if k != "@type" && (x.is_object() || x.is_array() || x.is_null()) {
                        walk(x, depth + 1, types, same);
                    }
                }
            }
            _ => {}
        }
    }
    let (mut types, mut same, mut broken) = (vec![], vec![], 0);
    for m in LD.captures_iter(html) {
        let t = CDATA.replace_all(js::trim(&m[1]), "").into_owned();
        match serde_json::from_str::<Value>(&t) {
            Ok(v) => walk(&v, 0, &mut types, &mut same),
            Err(_) => broken += 1,
        }
    }
    (types, broken, same)
}
static PROFILE: LazyLock<Regex> = LazyLock::new(|| {
    jre(
        r#"href\s*=\s*["'](https?://(?:www\.)?(?:linkedin\.com/company|x\.com|twitter\.com|youtube\.com|github\.com|crunchbase\.com/organization|facebook\.com|instagram\.com|g2\.com/products)/[^"'#?\s]+)["']"#,
        "i",
    )
});
/// Profile links on the page, for Organization.sameAs.
pub fn profile_links(html: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for m in PROFILE.captures_iter(html) {
        let u = m[1].trim_end_matches('/').to_owned();
        if !out.contains(&u) {
            out.push(u);
        }
    }
    out.truncate(8);
    out
}

// ---- llms.txt -------------------------------------------------------------------------------------------------------
#[derive(Debug, Clone, PartialEq)]
pub struct LlmsGrade {
    pub ok: bool,
    pub h1: Option<String>,
    pub summary: bool,
    pub sections: usize,
    pub links: usize,
    pub off_site: usize,
    pub problems: Vec<String>,
}
static HTMLISH: LazyLock<Regex> = LazyLock::new(|| jre(r"^\s*<(!doctype|html)", "i"));
static H1L: LazyLock<Regex> = LazyLock::new(|| jre(r"^#\s+\S", ""));
static H1P: LazyLock<Regex> = LazyLock::new(|| jre(r"^#\s+", ""));
static QUOTE: LazyLock<Regex> = LazyLock::new(|| jre(r"^>\s*\S", ""));
static H2L: LazyLock<Regex> = LazyLock::new(|| jre(r"^##\s+\S", ""));
static MDLINK: LazyLock<Regex> =
    LazyLock::new(|| jre(r"\[[^\]]+\]\((https?://[^)\s]+|/[^)\s]*)\)", ""));
pub fn grade_llms(text: &str, host: &str) -> LlmsGrade {
    let t = text.strip_prefix('\u{feff}').unwrap_or(text);
    if HTMLISH.is_match(t) {
        return LlmsGrade {
            ok: false,
            h1: None,
            summary: false,
            sections: 0,
            links: 0,
            off_site: 0,
            problems: vec!["It's a web page, not a text file".into()],
        };
    }
    let mut problems = vec![];
    let lines: Vec<&str> = t
        .split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect();
    let first = lines.iter().find(|l| !js::trim(l).is_empty());
    let h1 = first
        .filter(|f| H1L.is_match(f))
        .map(|f| js::trim(&H1P.replace(f, "")).to_owned());
    if h1.is_none() {
        problems.push("Doesn't start with a # title".into());
    }
    let summary = lines.iter().any(|l| QUOTE.is_match(l));
    if !summary {
        problems.push("No > summary line".into());
    }
    let sections = lines.iter().filter(|l| H2L.is_match(l)).count();
    let links: Vec<String> = MDLINK.captures_iter(t).map(|m| m[1].to_owned()).collect();
    let bare = |u: &str| {
        url::Url::parse(u)
            .ok()
            .and_then(|x| {
                x.host_str()
                    .map(|h| h.strip_prefix("www.").unwrap_or(h).to_owned())
            })
            .unwrap_or_else(|| host.to_owned())
    };
    let me = host.strip_prefix("www.").unwrap_or(host);
    let off_site = links
        .iter()
        .filter(|u| (u.starts_with("http:") || u.starts_with("https:")) && bare(u) != me)
        .count();
    if sections == 0 {
        problems.push("No ## sections of links".into());
    }
    if links.is_empty() {
        problems.push("No links to your pages".into());
    }
    LlmsGrade {
        ok: h1.is_some() && !links.is_empty(),
        h1,
        summary,
        sections,
        links: links.len(),
        off_site,
        problems,
    }
}

// ---- the raw read and the result ------------------------------------------------------------------------------------
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PageRead {
    pub url: String,
    pub status: f64,
    pub words: f64,
    pub title: Option<String>,
    pub description: Option<String>,
    pub types: Vec<String>,
    pub canonical: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ms: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttfb: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kb: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub noindex: Option<bool>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HostRead {
    pub from: String,
    pub to: Option<String>,
    pub status: f64,
    pub hops: f64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileRead {
    pub status: f64,
    pub text: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FullRead {
    pub status: f64,
    pub bytes: f64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SitemapRead {
    pub pages: f64,
    pub files: f64,
    pub in_robots: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_bing: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub list: Option<Vec<String>>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct HomeHtml {
    pub og_title: Option<String>,
    pub og_image: Option<String>,
    pub og_description: Option<String>,
    pub twitter_card: Option<String>,
    pub lang: Option<String>,
    pub same_as: Vec<String>,
    pub profiles: Vec<String>,
    #[serde(
        default,
        deserialize_with = "some_or_null",
        skip_serializing_if = "Option::is_none"
    )]
    pub x_robots: Option<Option<String>>,
}
/// A key that is there (even as null) is `Some`, so it goes back out as it came in.
fn some_or_null<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(d).map(Some)
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wall {
    pub bot: String,
    pub status: f64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Raw {
    pub site: String,
    pub home: Option<String>,
    pub hosts: Vec<HostRead>,
    pub robots: Option<FileRead>,
    pub llms: Option<FileRead>,
    pub llms_full: Option<FullRead>,
    pub sitemap: SitemapRead,
    pub pages: Vec<PageRead>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home_html: Option<HomeHtml>,
    pub firewall: Vec<Wall>,
}

const WHY_BOTS: &str = "AI search tools only quote pages their crawler may read. Blocking OAI-SearchBot, Claude-SearchBot or PerplexityBot keeps you out of ChatGPT, Claude and Perplexity answers.";
const WHY_TRAINING: &str = "Training crawlers don't decide whether AI search quotes you today. Blocking them is a policy choice; it doesn't hurt search.";
const WHY_FIREWALL: &str = "Some CDNs and firewalls (Cloudflare's 'Block AI bots' for one) turn AI crawlers away before robots.txt is read. We asked for your home page as a few AI bots.";
const WHY_RENDER: &str = "AI crawlers mostly read the raw HTML and don't run JavaScript. A page that fills in only after scripts run looks empty to them.";
const NOPAGE: &str = "Couldn't read your pages";
const WHY_ORG: &str = "Organization markup tells AI tools and Google your name, logo, website and profiles, so answers describe the right company.";
const WHY_PRODUCT: &str =
    "Product or Service markup says what you sell in a form machines read without guessing.";
const WHY_FAQ: &str = "Question-and-answer markup and Article markup help AI tools lift exact answers, authors and dates.";
const WHY_SITEMAP: &str = "A sitemap lists every page so crawlers (and our content audit) find the ones no link points to.";
const WHY_LLMS: &str = "llms.txt is a short Markdown map of your best pages for AI agents (llmstxt.org). Google says it doesn't use it; some agents and IDE tools do. Cheap to add.";
const WHY_CANONICAL: &str = "www and non-www should be one site: one redirects to the other with a permanent redirect, so links and rankings aren't split.";
const WHY_HTTPS: &str = "Plain http should redirect to https.";
const WHY_META: &str = "Title, description and Open Graph tags are what AI tools and link previews show for your pages.";
const WHY_SPEED: &str = "Crawlers give up on slow or very heavy pages. One load of your home page from our server: time to the first byte, then to the whole HTML.";
const WHY_NOINDEX: &str = "A noindex tag tells every search engine, and the AI tools built on them, to leave the page out.";

/// Milliseconds as seconds people can read: 0.04 s, 0.35 s, 1.2 s.
pub fn secs(ms: f64) -> String {
    let s = ms.max(0.) / 1000.;
    let v = if s >= 1. {
        js::to_fixed(s, 1)
    } else if s >= 0.01 {
        js::to_fixed(s, 2)
    } else {
        "under 0.01".into()
    };
    format!("{v} s")
}
fn plural(n: usize, w: &str) -> String {
    format!(
        "{n} {}",
        if n == 1 {
            w.to_owned()
        } else {
            format!("{w}s")
        }
    )
}
fn path_of(u: &str) -> String {
    url::Url::parse(u)
        .map(|x| {
            if x.path().is_empty() {
                "/".to_owned()
            } else {
                x.path().to_owned()
            }
        })
        .unwrap_or_else(|_| "/".into())
}
fn host_with_port(u: &url::Url) -> String {
    format!(
        "{}{}",
        u.host_str().unwrap_or(""),
        u.port().map(|p| format!(":{p}")).unwrap_or_default()
    )
}
fn item(
    id: &str,
    group: &str,
    label: &str,
    status: &str,
    detail: String,
    why: &str,
    fix: Option<&str>,
) -> Value {
    let mut v = json!({ "id": id, "group": group, "label": label, "status": status, "detail": detail, "why": why });
    if let Some(f) = fix {
        v["fix"] = json!(f);
    }
    v
}

/// Grade what was read. Pure: the same input always gives the same checklist.
pub fn grade(raw: &Raw, at: &str) -> Value {
    let mut items: Vec<Value> = vec![];
    let groups = match &raw.robots {
        Some(r) if r.status == 200. => parse_robots(&r.text),
        _ => vec![],
    };
    let mut key_paths: Vec<String> = vec!["/".into()];
    for p in &raw.pages {
        let x = path_of(&p.url);
        if !key_paths.contains(&x) {
            key_paths.push(x);
        }
    }
    let blocked_on = |b: &Bot| {
        key_paths
            .iter()
            .filter(|p| !allowed(&groups, b.token, p))
            .count()
    };

    // AI crawlers
    let search: Vec<&Bot> = BOTS.iter().filter(|b| b.kind != "training").collect();
    let blocked: Vec<&&Bot> = search.iter().filter(|b| blocked_on(b) > 0).collect();
    let robots200 = raw.robots.as_ref().is_some_and(|r| r.status == 200.);
    // Nothing loaded (no page, or robots.txt neither read nor clearly missing): we can't say the bots get in.
    let read: Vec<&PageRead> = raw.pages.iter().filter(|p| p.status == 200.).collect();
    let robots_known = raw
        .robots
        .as_ref()
        .is_some_and(|r| r.status == 200. || r.status == 404. || r.status == 410.);
    let bots_unknown = blocked.is_empty() && (read.is_empty() || !robots_known);
    items.push(item(
        "bots-search",
        "AI crawlers",
        "ChatGPT, Perplexity and Google's AI can read your site",
        if !blocked.is_empty() {
            "fix"
        } else if bots_unknown {
            "unknown"
        } else {
            "pass"
        },
        if bots_unknown {
            if read.is_empty() {
                "Couldn't read your site".into()
            } else {
                "Couldn't load robots.txt".into()
            }
        } else if !blocked.is_empty() {
            format!(
                "Blocked: {}",
                blocked
                    .iter()
                    .map(|b| b.token)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        } else if robots200 {
            format!("{} search and assistant bots allowed", search.len())
        } else {
            "No robots.txt file, so every bot is allowed".into()
        },
        WHY_BOTS,
        (!blocked.is_empty()).then_some("robots"),
    ));
    let t_blocked: Vec<&Bot> = BOTS
        .iter()
        .filter(|b| b.kind == "training" && blocked_on(b) > 0)
        .collect();
    items.push(item(
        "bots-training",
        "AI crawlers",
        "AI training · your choice",
        "info",
        if t_blocked.is_empty() {
            "All allowed · your choice".into()
        } else {
            format!(
                "Blocked: {} · your choice",
                t_blocked
                    .iter()
                    .map(|b| b.token)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        },
        WHY_TRAINING,
        None,
    ));
    let walls: Vec<&Wall> = raw
        .firewall
        .iter()
        .filter(|f| [401., 403., 429., 503.].contains(&f.status))
        .collect();
    if !raw.firewall.is_empty() {
        items.push(item(
            "firewall",
            "AI crawlers",
            "Your site lets AI assistants in",
            if walls.is_empty() { "pass" } else { "warn" },
            if walls.is_empty() {
                format!(
                    "Home page loads for {}",
                    raw.firewall
                        .iter()
                        .map(|f| f.bot.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            } else {
                format!(
                    "Turned away as {} · check your CDN's AI bot setting",
                    walls
                        .iter()
                        .map(|w| format!("{} ({})", w.bot, js::num_str(w.status)))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            },
            WHY_FIREWALL,
            None,
        ));
    }

    // Readable without JavaScript
    let thin: Vec<&&PageRead> = read.iter().filter(|p| p.words < 150.).collect();
    items.push(item(
        "render",
        "Readable without JavaScript",
        "Pages show their text without JavaScript",
        if read.is_empty() {
            "unknown"
        } else if !thin.is_empty() {
            if thin.len() == read.len() {
                "fix"
            } else {
                "warn"
            }
        } else {
            "pass"
        },
        if read.is_empty() {
            "Couldn't read your pages".into()
        } else if !thin.is_empty() {
            format!(
                "{} look{} empty without scripts",
                thin.iter()
                    .map(|p| format!("{} ({} words)", path_of(&p.url), js::num_str(p.words)))
                    .take(3)
                    .collect::<Vec<_>>()
                    .join(", "),
                if thin.len() == 1 { "s" } else { "" }
            )
        } else {
            format!(
                "{} checked · {} words each on average",
                plural(read.len(), "page"),
                js::num_str(js::round(
                    read.iter().map(|p| p.words).sum::<f64>() / read.len() as f64
                ))
            )
        },
        WHY_RENDER,
        None,
    ));
    let noindex: Vec<&&PageRead> = read.iter().filter(|p| p.noindex == Some(true)).collect();
    let x_robots = raw
        .home_html
        .as_ref()
        .and_then(|h| h.x_robots.clone().flatten())
        .filter(|x| !x.is_empty());
    if !noindex.is_empty() || x_robots.is_some() {
        items.push(item(
            "noindex",
            "Readable without JavaScript",
            "Pages aren't hidden from search",
            if noindex.is_empty() { "pass" } else { "fix" },
            if noindex.is_empty() {
                "No noindex".into()
            } else {
                format!(
                    "noindex on {}",
                    noindex
                        .iter()
                        .map(|p| path_of(&p.url))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            },
            WHY_NOINDEX,
            None,
        ));
    }

    // Structured data
    let mut types: Vec<String> = vec![];
    for t in raw.pages.iter().flat_map(|p| p.types.iter()) {
        if !types.contains(t) {
            types.push(t.clone());
        }
    }
    let has = |xs: &[&str]| xs.iter().any(|x| types.iter().any(|t| t == x));
    let org = has(&[
        "Organization",
        "Corporation",
        "OnlineBusiness",
        "LocalBusiness",
        "ProfessionalService",
        "NGO",
        "EducationalOrganization",
    ]);
    items.push(item(
        "jsonld-org",
        "Structured data",
        "Your company details, for AI and Google",
        if org {
            "pass"
        } else if read.is_empty() {
            "unknown"
        } else {
            "fix"
        },
        if org {
            "Found".into()
        } else if read.is_empty() {
            NOPAGE.into()
        } else {
            "Missing on the pages we checked".into()
        },
        WHY_ORG,
        (!org && !read.is_empty()).then_some("jsonld"),
    ));
    let pk = [
        "Product",
        "Service",
        "SoftwareApplication",
        "WebApplication",
        "Offer",
    ];
    let prod = has(&pk);
    items.push(item(
        "jsonld-product",
        "Structured data",
        "What you sell, in a form AI reads",
        if prod {
            "pass"
        } else if read.is_empty() {
            "unknown"
        } else {
            "fix"
        },
        if prod {
            types
                .iter()
                .filter(|t| pk.contains(&t.as_str()))
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        } else if read.is_empty() {
            NOPAGE.into()
        } else {
            "Missing".into()
        },
        WHY_PRODUCT,
        (!prod && !read.is_empty()).then_some("jsonld"),
    ));
    let fk = [
        "FAQPage",
        "Article",
        "BlogPosting",
        "NewsArticle",
        "HowTo",
        "QAPage",
    ];
    let faq = has(&fk);
    items.push(item(
        "jsonld-content",
        "Structured data",
        "Answers AI can quote",
        if faq {
            "pass"
        } else if read.is_empty() {
            "unknown"
        } else {
            "warn"
        },
        if faq {
            types
                .iter()
                .filter(|t| fk.contains(&t.as_str()))
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        } else if read.is_empty() {
            NOPAGE.into()
        } else {
            "None on the pages we checked".into()
        },
        WHY_FAQ,
        None,
    ));

    // Sitemap and llms.txt
    let sm = &raw.sitemap;
    let sm_pages = sm.pages as usize;
    items.push(item(
        "sitemap",
        "Sitemap and llms.txt",
        "Sitemap",
        if sm_pages > 0 {
            if sm.in_robots { "pass" } else { "warn" }
        } else {
            "fix"
        },
        if sm_pages > 0 {
            format!(
                "{}{}{}",
                plural(sm_pages, "page"),
                sm.from_bing
                    .filter(|b| *b != 0.)
                    .map(|b| format!(" · {} more from Bing", js::num_str(b)))
                    .unwrap_or_default(),
                if sm.in_robots {
                    ""
                } else {
                    " · not listed in robots.txt"
                }
            )
        } else {
            "None found".into()
        },
        WHY_SITEMAP,
        (sm_pages > 0 && !sm.in_robots).then_some("robots"),
    ));
    let lg = raw
        .llms
        .as_ref()
        .filter(|l| l.status == 200.)
        .map(|l| grade_llms(&l.text, &raw.site));
    let lg_ok = lg.as_ref().is_some_and(|g| g.ok && g.summary);
    items.push(item(
        "llms",
        "Sitemap and llms.txt",
        "A guide for AI (llms.txt)",
        if lg.is_none() {
            "fix"
        } else if lg_ok {
            "pass"
        } else {
            "warn"
        },
        match &lg {
            None => "Missing".into(),
            Some(g) if lg_ok => format!(
                "{} in {}{}",
                plural(g.links, "link"),
                plural(g.sections, "section"),
                if raw.llms_full.as_ref().is_some_and(|f| f.status == 200.) {
                    " · llms-full.txt too"
                } else {
                    ""
                }
            ),
            Some(g) => g.problems.join(" · "),
        },
        WHY_LLMS,
        (!lg_ok).then_some("llms"),
    ));

    // Basics
    let ok_finals: Vec<&String> = raw
        .hosts
        .iter()
        .filter(|h| h.from.starts_with("https://"))
        .filter_map(|h| h.to.as_ref())
        .filter(|t| !t.is_empty())
        .collect();
    let hosts_set: HashSet<String> = ok_finals
        .iter()
        .map(|u| {
            url::Url::parse(u)
                .map(|x| host_with_port(&x))
                .unwrap_or_else(|_| (*u).clone())
        })
        .collect();
    let one_host = !ok_finals.is_empty() && hosts_set.len() == 1;
    let split = ok_finals.len() == 2 && !one_host;
    static SCHEME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^https?://").expect("re"));
    let pretty = |u: &str| {
        let x = SCHEME.replace(u, "").into_owned();
        x.strip_suffix('/').map(str::to_owned).unwrap_or(x)
    };
    let www_hop = raw.hosts.iter().find(|h| {
        h.from.starts_with("https://")
            && h.to.as_ref().is_some_and(|t| !t.is_empty())
            && h.hops > 0.
    });
    items.push(item(
        "canonical-host",
        "Basics",
        "One address: www or not",
        if split || ok_finals.is_empty() {
            "fix"
        } else {
            "pass"
        },
        if split {
            format!(
                "{} and {} both load without a redirect",
                pretty(raw.hosts.first().map_or("", |h| h.from.as_str())),
                pretty(raw.hosts.get(1).map_or("", |h| h.from.as_str()))
            )
        } else if ok_finals.is_empty() {
            "Your site didn't load".into()
        } else if let Some(h) = www_hop {
            format!(
                "{} → {}",
                pretty(&h.from),
                pretty(h.to.as_deref().unwrap_or(""))
            )
        } else {
            format!("Lives at {}", pretty(raw.home.as_deref().unwrap_or("")))
        },
        WHY_CANONICAL,
        None,
    ));
    let home_canon = raw
        .pages
        .first()
        .and_then(|p| p.canonical.clone())
        .filter(|c| !c.is_empty());
    let canon_host = home_canon.and_then(|c| {
        let base = raw.home.as_deref().and_then(|h| url::Url::parse(h).ok());
        let u = match base {
            Some(b) => b.join(&c).ok(),
            None => url::Url::parse(&c).ok(),
        };
        u.map(|u| host_with_port(&u))
    });
    let home_host = raw
        .home
        .as_deref()
        .and_then(|h| url::Url::parse(h).ok())
        .map(|u| host_with_port(&u));
    let missing_canon: Vec<&&PageRead> = read
        .iter()
        .filter(|p| p.canonical.as_deref().is_none_or(str::is_empty))
        .collect();
    let mismatch = matches!((&canon_host, &home_host), (Some(a), Some(b)) if !a.is_empty() && !b.is_empty() && a != b);
    items.push(item(
        "canonical-tag",
        "Basics",
        "Canonical tags match",
        if mismatch {
            "fix"
        } else if read.is_empty() {
            "unknown"
        } else if !missing_canon.is_empty() {
            "warn"
        } else {
            "pass"
        },
        if mismatch {
            format!(
                "Home page says {}, but the site lives at {}",
                canon_host.unwrap_or_default(),
                home_host.unwrap_or_default()
            )
        } else if read.is_empty() {
            NOPAGE.into()
        } else if !missing_canon.is_empty() {
            format!(
                "No canonical on {}",
                missing_canon
                    .iter()
                    .map(|p| path_of(&p.url))
                    .take(3)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        } else {
            "Every page we checked has one".into()
        },
        WHY_CANONICAL,
        None,
    ));
    if let Some(http) = raw.hosts.iter().find(|h| h.from.starts_with("http://")) {
        let ok = http
            .to
            .as_deref()
            .is_some_and(|t| t.starts_with("https://"));
        items.push(item(
            "https",
            "Basics",
            "http goes to https",
            if ok { "pass" } else { "fix" },
            if ok {
                "Redirects".into()
            } else {
                "Plain http doesn't redirect".into()
            },
            WHY_HTTPS,
            None,
        ));
    }
    let h = raw.home_html.as_ref();
    let home = raw.pages.first();
    let empty = |o: Option<&String>| o.is_none_or(|x| x.is_empty());
    let mut missing: Vec<&str> = vec![];
    if empty(home.and_then(|p| p.title.as_ref())) {
        missing.push("title");
    }
    if empty(home.and_then(|p| p.description.as_ref())) {
        missing.push("meta description");
    }
    if empty(h.and_then(|h| h.og_title.as_ref())) {
        missing.push("og:title");
    }
    if empty(h.and_then(|h| h.og_image.as_ref())) {
        missing.push("og:image");
    }
    if empty(h.and_then(|h| h.lang.as_ref())) {
        missing.push("lang");
    }
    let no_desc = read
        .iter()
        .filter(|p| p.description.as_deref().is_none_or(str::is_empty))
        .count();
    items.push(item(
        "meta",
        "Basics",
        "Titles, descriptions and previews",
        if read.is_empty() {
            "unknown"
        } else if !missing.is_empty() {
            "fix"
        } else if no_desc > 0 {
            "warn"
        } else {
            "pass"
        },
        if read.is_empty() {
            NOPAGE.into()
        } else if !missing.is_empty() {
            format!("Home page missing: {}", missing.join(", "))
        } else if no_desc > 0 {
            format!("{} without a meta description", plural(no_desc, "page"))
        } else {
            "Title, description, Open Graph and language set".into()
        },
        WHY_META,
        None,
    ));
    if let Some(home) = home.filter(|p| p.ms.is_some()) {
        let slow = home.ttfb.unwrap_or(0.) > 800.
            || home.ms.unwrap_or(0.) > 2500.
            || home.kb.unwrap_or(0.) > 1500.;
        let mut parts = vec![];
        if let Some(t) = home.ttfb {
            parts.push(format!("First byte {}", secs(t)));
        }
        parts.push(format!("HTML in {}", secs(home.ms.unwrap_or(0.))));
        parts.push(format!("{} KB", js::num_str(home.kb.unwrap_or(0.))));
        items.push(item(
            "speed",
            "Basics",
            "Home page loads fast",
            if slow { "warn" } else { "pass" },
            parts.join(" · "),
            WHY_SPEED,
            None,
        ));
    }
    let scored: Vec<&Value> = items
        .iter()
        .filter(|i| i["status"] != "info" && i["status"] != "unknown")
        .collect();
    let pass = scored.iter().filter(|i| i["status"] == "pass").count();
    let total = scored.len();
    let bots: Vec<Value> = BOTS
        .iter()
        .map(|b| json!({ "token": b.token, "owner": b.owner, "kind": b.kind, "what": b.what, "allowed": blocked_on(b) == 0 }))
        .collect();
    super::norm(
        json!({ "site": raw.site, "at": at, "items": items, "pass": pass, "total": total, "bots": bots, "raw": super::to_json(raw) }),
    )
}

// ---- drafts ---------------------------------------------------------------------------------------------------------
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Brand {
    pub company: String,
    pub site: String,
    pub pitch: Option<String>,
    pub offerings: Vec<String>,
    pub logo: Option<String>,
    pub same_as: Vec<String>,
}
fn raw_of(r: &Value) -> Option<Raw> {
    serde_json::from_value(r["raw"].clone()).ok()
}
/// Lines to paste at the top of robots.txt: allow the search bots that are blocked, and list the sitemap.
pub fn robots_draft(raw: &Raw, sitemap_url: Option<&str>) -> String {
    let groups = match &raw.robots {
        Some(r) if r.status == 200. => parse_robots(&r.text),
        _ => vec![],
    };
    let mut paths: Vec<String> = vec!["/".into()];
    for p in &raw.pages {
        let x = path_of(&p.url);
        if !paths.contains(&x) {
            paths.push(x);
        }
    }
    let blocked: Vec<&Bot> = BOTS
        .iter()
        .filter(|b| b.kind != "training" && paths.iter().any(|p| !allowed(&groups, b.token, p)))
        .collect();
    let mut lines: Vec<String> = vec![];
    if !blocked.is_empty() {
        lines.push("# Let AI search and assistants read the site".into());
        for b in &blocked {
            let mut after = groups.clone();
            after.push(RGroup {
                agents: vec![b.token.to_lowercase()],
                rules: vec![Rule {
                    allow: true,
                    path: "/".into(),
                }],
            });
            lines.push(format!("User-agent: {}", b.token));
            lines.push("Allow: /".into());
            for p in paths
                .iter()
                .filter(|p| *p != "/" && !allowed(&after, b.token, p))
            {
                lines.push(format!("Allow: {p}"));
            }
            lines.push(String::new());
        }
        if blocked.iter().any(|b| {
            groups
                .iter()
                .any(|g| g.agents.contains(&b.token.to_lowercase()))
        }) {
            lines.push(
                "# Where a bot already has its own group above, delete its Disallow lines there"
                    .into(),
            );
            lines.push(String::new());
        }
    }
    let sm = sitemap_url.map(str::to_owned).or_else(|| {
        raw.home
            .as_deref()
            .and_then(|h| url::Url::parse(h).ok())
            .map(|u| format!("{}/sitemap.xml", u.origin().ascii_serialization()))
    });
    if let Some(sm) = sm
        && robots_sitemap_lines(raw.robots.as_ref().map_or("", |r| r.text.as_str())).is_empty()
    {
        lines.push(format!("Sitemap: {sm}"));
    }
    let out = js::trim(&lines.join("\n")).to_owned();
    if out.is_empty() {
        "# Nothing to add: every AI search bot is allowed and your sitemap is listed".into()
    } else {
        out
    }
}
/// JSON-LD for the home page: Organization + WebSite, and a Service per offering when Product/Service is missing.
pub fn json_ld_draft(raw: &Raw, b: &Brand) -> String {
    let origin = raw
        .home
        .as_deref()
        .and_then(|h| url::Url::parse(h).ok())
        .map(|u| u.origin().ascii_serialization())
        .unwrap_or_else(|| format!("https://{}", b.site));
    let types: HashSet<&String> = raw.pages.iter().flat_map(|p| p.types.iter()).collect();
    let mut same: Vec<String> = vec![];
    for x in b
        .same_as
        .iter()
        .chain(raw.home_html.iter().flat_map(|h| h.same_as.iter()))
        .chain(raw.home_html.iter().flat_map(|h| h.profiles.iter()))
    {
        if !same.contains(x) {
            same.push(x.clone());
        }
    }
    same.truncate(8);
    let mut org = Map::new();
    org.insert("@type".into(), json!("Organization"));
    org.insert("@id".into(), json!(format!("{origin}/#organization")));
    org.insert("name".into(), json!(b.company));
    org.insert("url".into(), json!(format!("{origin}/")));
    if let Some(logo) = b
        .logo
        .clone()
        .or_else(|| raw.home_html.as_ref().and_then(|h| h.og_image.clone()))
        .filter(|l| !l.is_empty())
    {
        org.insert("logo".into(), json!(logo));
    }
    if let Some(p) = b.pitch.as_ref().filter(|p| !p.is_empty()) {
        org.insert("description".into(), json!(p));
    }
    if !same.is_empty() {
        org.insert("sameAs".into(), json!(same));
    }
    let mut graph = vec![
        Value::Object(org),
        json!({ "@type": "WebSite", "@id": format!("{origin}/#website"), "url": format!("{origin}/"), "name": b.company, "publisher": { "@id": format!("{origin}/#organization") } }),
    ];
    if ![
        "Product",
        "Service",
        "SoftwareApplication",
        "WebApplication",
    ]
    .iter()
    .any(|t| types.contains(&t.to_string()))
    {
        for o in b.offerings.iter().take(5) {
            graph.push(json!({ "@type": "Service", "name": o, "provider": { "@id": format!("{origin}/#organization") }, "url": format!("{origin}/") }));
        }
    }
    let doc = json!({ "@context": "https://schema.org", "@graph": graph });
    format!(
        "<script type=\"application/ld+json\">\n{}\n</script>",
        serde_json::to_string_pretty(&doc).unwrap_or_default()
    )
}
fn cap_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
static DASHES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[-_]+").expect("re"));
/// A starting llms.txt from the sitemap: the customer's AI fills in the summary and one line per link.
pub fn llms_skeleton(b: &Brand, pages: &[(String, Option<String>)]) -> String {
    let name = |u: &str, t: Option<&String>| {
        if let Some(t) = t.map(|t| js::trim(t)).filter(|t| !t.is_empty()) {
            return t.to_owned();
        }
        let p = path_of(u);
        let last = p
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_owned();
        let last = if last.is_empty() {
            "Home".to_owned()
        } else {
            last
        };
        cap_first(&DASHES.replace_all(&sitemap::percent_decode(&last), " "))
    };
    let mut by: Vec<(String, Vec<(String, String)>)> = vec![];
    for (u, t) in pages.iter().take(60) {
        let p = path_of(u);
        let seg: Vec<&str> = p.split('/').filter(|x| !x.is_empty()).collect();
        let sec = if seg.len() <= 1 {
            "Pages".to_owned()
        } else {
            cap_first(&DASHES.replace_all(seg[0], " "))
        };
        let entry = (u.clone(), name(u, t.as_ref()));
        match by.iter_mut().find(|x| x.0 == sec) {
            Some(x) => x.1.push(entry),
            None => by.push((sec, vec![entry])),
        }
    }
    let pitch = b
        .pitch
        .clone()
        .unwrap_or_else(|| format!("What {} does, in one or two sentences.", b.company));
    let mut out = vec![
        format!("# {}", b.company),
        String::new(),
        format!("> {pitch}"),
        String::new(),
    ];
    for (sec, list) in by {
        out.push(format!("## {sec}"));
        out.push(String::new());
        for (u, t) in list.iter().take(20) {
            out.push(format!("- [{t}]({u})"));
        }
        out.push(String::new());
    }
    format!("{}\n", js::trim(&out.join("\n")))
}
pub fn llms_prompt(b: &Brand, skeleton: &str) -> String {
    let mut l = vec![
        format!("Write the llms.txt file for {} ({}), following llmstxt.org exactly:", b.company, b.site),
        "- First line: # and the company name. Then one > line: what the company does and for whom, plain and specific.".into(),
        "- Then ## sections. Each is a list of links: - [Name](url): one short line on what that page answers.".into(),
        "- Keep the best 15 to 40 pages: product, pricing, use cases, comparisons, docs, key guides. Put the rest under ## Optional.".into(),
        "- Use only the addresses below. Don't invent pages, numbers, customers or claims. No marketing fluff.".into(),
    ];
    if !b.offerings.is_empty() {
        l.push(format!("- What they sell: {}.", b.offerings.join("; ")));
    }
    l.push("Reply with the file only, no code fences, nothing before or after.".into());
    l.push("Pages from the sitemap (a starting draft):".into());
    l.push(skeleton.into());
    // Node filters out empty lines (filter(Boolean)), so the blank line before the pages goes too.
    l.join("\n")
}
static FENCE: LazyLock<Regex> =
    LazyLock::new(|| jre(r"```(?:markdown|md|text)?\s*\n([\s\S]*?)```", ""));
static H1M: LazyLock<Regex> = LazyLock::new(|| jre(r"^#\s+\S", "m"));
/// Strip a reply to the file: code fences and chat around it dropped.
pub fn clean_llms(reply: &str) -> String {
    let mut t = js::trim(reply).to_owned();
    if let Some(m) = FENCE.captures(&t) {
        t = js::trim(&m[1]).to_owned();
    }
    if let Some(m) = H1M.find(&t)
        && m.start() > 0
    {
        t = t[m.start()..].to_owned();
    }
    format!("{}\n", js::trim(&t))
}

// ---- reading the site -----------------------------------------------------------------------------------------------
static KEY_PAGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^/(pricing|plans|product|products|platform|features|solutions|services|about|about-us|use-cases|customers)(/|$)").expect("re")
});
static ARTICLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)/(blog|guides?|resources|articles|learn|insights|news)/[^/]+").expect("re")
});
static HREF: LazyLock<Regex> = LazyLock::new(|| jre(r#"href\s*=\s*["']([^"'#]+)["']"#, "i"));
static NOT_PAGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\.(xml|pdf|jpg|png)$").expect("re"));
/// Home, then up to 4 pages AI tools are most asked about: pricing/product/about, then one article.
pub fn key_pages(home: &str, urls: &[String], home_html: &str) -> Vec<String> {
    let pool: Vec<String> = if !urls.is_empty() {
        urls.to_vec()
    } else {
        let base = url::Url::parse(home).ok();
        HREF.captures_iter(home_html)
            .filter_map(|m| {
                base.as_ref()
                    .and_then(|b| b.join(&m[1]).ok())
                    .map(|u| u.to_string())
            })
            .filter(|u| same_site(u, home))
            .collect()
    };
    let path = |u: &str| {
        url::Url::parse(u)
            .map(|x| x.path().to_owned())
            .unwrap_or_default()
    };
    let mut out: Vec<String> = vec![];
    for u in &pool {
        if KEY_PAGE.is_match(&path(u)) && out.len() < 3 && !out.iter().any(|x| path(x) == path(u)) {
            out.push(u.clone());
        }
    }
    if let Some(a) = pool.iter().find(|u| ARTICLE.is_match(&path(u))) {
        out.push(a.clone());
    }
    for u in &pool {
        if out.len() >= 4 {
            break;
        }
        let p = path(u);
        if p != "/" && !p.is_empty() && !out.contains(u) && !NOT_PAGE.is_match(u) {
            out.push(u.clone());
        }
    }
    let hp = path(home);
    let mut all = vec![home.to_owned()];
    all.extend(out.into_iter().filter(|u| path(u) != hp));
    all.truncate(5);
    all
}
static NOINDEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)noindex").expect("re"));
fn read_page(g: &Got) -> PageRead {
    let html = &g.text;
    let robots = format!(
        "{} {}",
        meta(html, "robots").unwrap_or_default(),
        g.header("x-robots-tag").unwrap_or_default()
    );
    PageRead {
        url: g.url.clone(),
        status: g.status as f64,
        words: word_count(&visible_text(html)) as f64,
        title: title_of(html),
        description: meta(html, "description"),
        types: json_ld_types(html).0,
        canonical: canonical_of(html),
        ms: Some(g.ms as f64),
        ttfb: Some(g.ttfb as f64),
        kb: Some(js::round(g.bytes as f64 / 1024.)),
        noindex: NOINDEX.is_match(&robots).then_some(true),
    }
}
fn opts<'a>(ua: &'a str, accept: &'a str, body: bool) -> GetOpts<'a> {
    GetOpts {
        ua,
        accept,
        body,
        max_bytes: 3_000_000,
        max_hops: 5,
    }
}
/// Read everything now (no cache). `property` = the Search Console property, for the sitemap list.
pub async fn read_site(s: &Search, company: &str, domain: &str, property: Option<&str>) -> Raw {
    let host = bare_host(domain);
    let html_accept = GetOpts::default().accept;
    let ua = crate::site::style::CHROME_UA;
    let tries = [
        format!("https://{host}/"),
        format!("https://www.{host}/"),
        format!("http://{host}/"),
    ];
    let o = opts(ua, html_accept, false);
    let (a, b, c) = futures::join!(
        sitemap::get(s, &tries[0], &host, &o),
        sitemap::get(s, &tries[1], &host, &o),
        sitemap::get(s, &tries[2], &host, &o)
    );
    let hosts: Vec<HostRead> = [a, b, c]
        .iter()
        .zip(tries.iter())
        .map(|(g, from)| HostRead {
            from: from.clone(),
            to: g.ok().then(|| g.url.clone()),
            status: g.status as f64,
            hops: g.hops as f64,
        })
        .collect();
    let home0 = hosts
        .iter()
        .find(|h| h.to.is_some() && h.from.starts_with("https://"))
        .or_else(|| hosts.iter().find(|h| h.to.is_some()))
        .and_then(|h| h.to.clone());
    let origin = home0
        .as_deref()
        .and_then(|h| url::Url::parse(h).ok())
        .map(|u| u.origin().ascii_serialization())
        .unwrap_or_else(|| format!("https://{host}"));
    let full = opts(ua, html_accept, true);
    let robots_o = opts(ua, "text/plain,*/*", true);
    let llms_o = opts(ua, "text/plain,text/markdown,*/*", true);
    let llms_full_o = opts(ua, "text/plain,text/markdown,*/*", false);
    let sm_site = if home0.is_some() {
        origin.clone()
    } else {
        host.clone()
    };
    let (robots_u, llms_u, full_u) = (
        format!("{origin}/robots.txt"),
        format!("{origin}/llms.txt"),
        format!("{origin}/llms-full.txt"),
    );
    let home_fut = async {
        match &home0 {
            Some(h) => sitemap::get(s, h, &host, &full).await,
            None => Got::none(&origin, 0),
        }
    };
    let (home_g, robots_g, llms_g, full_g, sm) = futures::join!(
        home_fut,
        sitemap::get(s, &robots_u, &host, &robots_o),
        sitemap::get(s, &llms_u, &host, &llms_o),
        sitemap::get(s, &full_u, &host, &llms_full_o),
        sitemap::site_pages_plus(s, company, &sm_site, property, false),
    );
    let html = home_g.text.clone();
    let home_url = if home_g.url.is_empty() {
        origin.clone()
    } else {
        home_g.url.clone()
    };
    let others: Vec<String> = key_pages(&home_url, &sm.urls, &html)
        .into_iter()
        .skip(1)
        .collect();
    let other_g =
        futures::future::join_all(others.iter().map(|u| sitemap::get(s, u, &host, &full))).await;
    let mut firewall = vec![];
    if let Some(h) = &home0 {
        let host_r = host.as_str();
        let futs = BOT_UA.iter().map(|(bot, ua)| async move {
            let o = opts(ua, html_accept, false);
            Wall {
                bot: (*bot).into(),
                status: sitemap::get(s, h, host_r, &o).await.status as f64,
            }
        });
        firewall = futures::future::join_all(futs).await;
    }
    let robots_ok = robots_g.status == 200 && !HTMLISH.is_match(&robots_g.text);
    let pages: Vec<PageRead> = std::iter::once(&home_g)
        .chain(other_g.iter())
        .filter(|g| g.status != 0)
        .map(read_page)
        .collect();
    Raw {
        site: host.clone(),
        home: home0.clone(),
        hosts,
        robots: (robots_g.status != 0).then(|| FileRead {
            status: if robots_ok {
                200.
            } else if robots_g.status == 200 {
                404.
            } else {
                robots_g.status as f64
            },
            text: if robots_ok {
                js::slice(&robots_g.text, 200_000)
            } else {
                String::new()
            },
        }),
        llms: (llms_g.status != 0).then(|| FileRead {
            status: llms_g.status as f64,
            text: if llms_g.status == 200 {
                js::slice(&llms_g.text, 200_000)
            } else {
                String::new()
            },
        }),
        llms_full: (full_g.status != 0).then_some(FullRead {
            status: full_g.status as f64,
            bytes: full_g.bytes as f64,
        }),
        sitemap: SitemapRead {
            pages: sm.urls.len() as f64,
            files: sm.sitemaps.len() as f64,
            in_robots: robots_ok && !robots_sitemap_lines(&robots_g.text).is_empty(),
            from_bing: sm.from_bing.filter(|b| *b > 0).map(|b| b as f64),
            list: Some(sm.urls.iter().take(200).cloned().collect()),
        },
        pages,
        home_html: (!html.is_empty()).then(|| HomeHtml {
            og_title: meta(&html, "og:title"),
            og_image: meta(&html, "og:image"),
            og_description: meta(&html, "og:description"),
            twitter_card: meta(&html, "twitter:card"),
            lang: lang_of(&html),
            same_as: json_ld_types(&html).2,
            profiles: profile_links(&html),
            x_robots: Some(home_g.header("x-robots-tag")),
        }),
        firewall,
    }
}

const DAY_MS: i64 = 86_400_000;
async fn cached(s: &Search, company: &str) -> Option<Value> {
    sqlx::query_scalar("select doc from company_state where company_id = $1 and key = 'readiness'")
        .bind(company)
        .fetch_optional(&s.db)
        .await
        .ok()
        .flatten()
}
pub async fn save(s: &Search, company: &str, v: &Value) {
    let _ = sqlx::query(
        "insert into company_state (company_id, key, doc, updated_by) values ($1, 'readiness', $2, 'readiness')
         on conflict (company_id, key) do update set doc = excluded.doc, version = company_state.version + 1, updated_at = now()",
    )
    .bind(company)
    .bind(v)
    .execute(&s.db)
    .await;
}
/// The checklist for a company's site: a day's cache unless `force`. `cached_only` never reads the site.
pub async fn readiness(
    s: &Search,
    company: &str,
    domain: &str,
    force: bool,
    cached_only: bool,
    property: Option<&str>,
) -> Option<Value> {
    let now = chrono::Utc::now();
    if let Some(hit) = cached(s, company).await
        && hit["site"].as_str() == Some(bare_host(domain).as_str())
    {
        let fresh = hit["at"]
            .as_str()
            .and_then(|a| chrono::DateTime::parse_from_rfc3339(a).ok())
            .is_some_and(|t| now.timestamp_millis() - t.timestamp_millis() < DAY_MS);
        if cached_only || (!force && fresh) {
            return Some(hit);
        }
    }
    if cached_only {
        return None;
    }
    let raw = read_site(s, company, domain, property).await;
    let mut r = grade(&raw, &sitemap::now_iso());
    let pages: Vec<Value> = raw
        .sitemap
        .list
        .clone()
        .unwrap_or_default()
        .into_iter()
        .map(|u| {
            let t = raw
                .pages
                .iter()
                .find(|x| x.url == u)
                .and_then(|x| x.title.clone());
            json!({ "url": u, "title": t })
        })
        .collect();
    r["pages"] = json!(pages);
    save(s, company, &r).await;
    Some(r)
}

async fn brand_of(s: &Search, company: &str, site: &str) -> Brand {
    let doc = s.doc(company).await.unwrap_or(Value::Null);
    let c = &doc["context"];
    Brand {
        company: if js::truthy(&c["company"]) {
            js::string(&c["company"])
        } else {
            site.to_owned()
        },
        site: site.to_owned(),
        pitch: js::truthy(&c["pitch"]).then(|| js::string(&c["pitch"])),
        offerings: c["offerings"]
            .as_array()
            .map(|a| a.iter().map(js::string).filter(|x| !x.is_empty()).collect())
            .unwrap_or_default(),
        logo: None,
        same_as: vec![],
    }
}
fn where_for(kind: &str) -> &'static str {
    match kind {
        "robots" => "Add these lines to the top of robots.txt at your site's root",
        "jsonld" => {
            "Paste into the <head> of your home page (most site builders have a 'custom code' box)"
        }
        _ => "Save as llms.txt at your site's root, next to robots.txt",
    }
}
/// A copyable fix. robots.txt and JSON-LD come from facts; llms.txt is written by the company's AI.
pub async fn draft(s: &Search, company: &str, domain: &str, kind: &str) -> Result<Value, Fail> {
    let r = readiness(s, company, domain, false, false, None)
        .await
        .ok_or_else(|| Fail::Other("Check the site first".into()))?;
    let raw = raw_of(&r).ok_or_else(|| Fail::Other("Check the site first".into()))?;
    let site = r["site"].as_str().unwrap_or("").to_owned();
    let b = brand_of(s, company, &site).await;
    if kind == "robots" {
        return Ok(
            json!({ "kind": kind, "text": robots_draft(&raw, None), "by": "facts", "where": where_for(kind) }),
        );
    }
    if kind == "jsonld" {
        let mut v = json!({ "kind": kind, "text": json_ld_draft(&raw, &b), "by": "facts", "where": where_for(kind) });
        if b.pitch.is_none() {
            v["note"] = json!("Add a one-line description of what you do");
        }
        return Ok(v);
    }
    let pages: Vec<(String, Option<String>)> = match r["pages"].as_array().filter(|a| !a.is_empty())
    {
        Some(a) => a
            .iter()
            .map(|p| (super::s(&p["url"]), p["title"].as_str().map(str::to_owned)))
            .collect(),
        None => raw
            .pages
            .iter()
            .map(|p| (p.url.clone(), p.title.clone()))
            .collect(),
    };
    let skeleton = llms_skeleton(&b, &pages);
    match s.write(&llms_prompt(&b, &skeleton), None, 180_000).await {
        Ok(reply) => {
            let text = clean_llms(&reply);
            if H1L.is_match(&text) {
                return Ok(
                    json!({ "kind": kind, "text": text, "by": "your-ai", "where": where_for(kind) }),
                );
            }
            Ok(
                json!({ "kind": kind, "text": skeleton, "by": "template", "where": where_for(kind), "note": "Your AI didn't finish · here's the page list to start from" }),
            )
        }
        Err(e) => {
            let note = if matches!(e, Fail::WriterOff(_)) {
                "Connect your AI to write the summary and one line per page"
            } else {
                "Your AI didn't finish · here's the page list to start from"
            };
            Ok(
                json!({ "kind": kind, "text": skeleton, "by": "template", "where": where_for(kind), "note": note }),
            )
        }
    }
}
