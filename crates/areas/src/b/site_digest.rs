//! What a whole-site read makes of the pages it fetched, without the AI: which kind each page is, the order every page
//! listed is read in (the most useful first; the first [`NOW_PAGES`] during the first run, the rest in the background), the menu and footer lines every page repeats taken out, the tools the site
//! compares itself with (every one its comparison pages name, not the first page read), short plain lines of what was
//! found that never claim more than the pages show, and the digest the AI reads: every page, grouped by kind, within
//! one prompt budget.
use crate::site::read::{clean_line, slice16};
use crate::site::style::attr;
use regex::Regex;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

/// Pages read during the first run besides the home page.
pub const NOW_PAGES: usize = 1_000;
/// The most characters of site text the AI reads in one prompt.
pub const PROMPT_TEXT: usize = 90_000;
/// The most competitors kept from a read.
pub const MAX_RIVALS: usize = 40;

/// A page read: its path, kind, title, body and plain text (menus and repeated lines out).
#[derive(Clone, Debug)]
pub struct Page {
    pub path: String,
    pub kind: &'static str,
    pub title: String,
    pub html: String,
    pub text: String,
}

fn re(p: &str) -> Regex {
    Regex::new(p).expect("constant regex")
}

/// A short line cut at a word, with "…" when it was longer (never mid-word).
pub fn word_cut(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= max {
        return s.to_owned();
    }
    let head: String = s.chars().take(max.saturating_sub(1)).collect();
    // At the last space; one long word with none is the only thing ever cut inside.
    let cut = match head.rfind(char::is_whitespace) {
        Some(i) if i > 0 => &head[..i],
        _ => head.as_str(),
    };
    format!(
        "{}…",
        cut.trim_end_matches(|c: char| !c.is_alphanumeric() && c != ')' && c != '”')
    )
}

// ---- kinds and picking ---------------------------------------------------------------------------------------------

/// How each kind of page is recognised, checked in this order (a "vs" post is a comparison, not just a post).
static KIND_OF: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    [
        (
            "jobs",
            r"^/((about|about-us|company|team)/)?(careers?|jobs?|open-roles|open-positions|vacancies|join-us|join-our-team|we-are-hiring)(/.*)?$",
        ),
        (
            "compare",
            r"(^|/|-)(compare|comparison|vs|versus|alternatives?)(-|/|$)",
        ),
        ("pricing", r"^/(pricing|plans|prices)(/[\w-]+)?$"),
        (
            "about",
            r"^/(about|about-us|company|who-we-are|our-story|team|mission)(/[\w-]+)?$",
        ),
        (
            "customers",
            r"^/(customers?|case-stud(y|ies)|stories|customer-stories|success-stories|testimonials|clients)(/[\w-]+)*$",
        ),
        (
            "integrations",
            r"^/(integrations?|apps|marketplace|connectors?)(/[\w-]+)?$",
        ),
        (
            "solutions",
            r"^/(solutions?|use-cases?|industries|industry|teams|for|who-its-for)(/[\w-]+)*$|^/for-[\w-]+$",
        ),
        (
            "product",
            r"^/(product|products|platform|features?|how-it-works|tour|agents?|capabilities|modules?)(/[\w-]+)*$|^/why-[\w-]+$",
        ),
        ("blog", r"^/(blog|resources|insights|articles|news|journal)$"),
        (
            "post",
            r"^/(blog|insights|articles|news|journal|resources)/[\w-]+$",
        ),
    ]
    .into_iter()
    .map(|(k, r)| (k, re(r)))
    .collect()
});

/// What kind of page a path is (`other` when none fits).
pub fn kind_of(path: &str) -> &'static str {
    if path == "/" || path.is_empty() {
        return "home";
    }
    KIND_OF
        .iter()
        .find(|(_, r)| r.is_match(path))
        .map_or("other", |(k, _)| *k)
}

/// The order pages are read in: these kinds first, the first few of each (the rest follow with the other pages).
const PICK: [(&str, usize); 10] = [
    ("about", 4),
    ("pricing", 2),
    ("product", 15),
    ("solutions", 10),
    ("customers", 8),
    ("compare", 12),
    ("integrations", 2),
    ("blog", 1),
    ("post", 5),
    ("jobs", 5),
];

pub fn depth(p: &str) -> usize {
    p.split('/').filter(|x| !x.is_empty()).count()
}

/// Every page listed (path, kind), most useful first: about, pricing, product, solutions and industries, customers,
/// comparisons, integrations, the blog and a few posts, then the site's other pages, top-level ones before deep ones (so
/// a long list of jobs or docs never crowds out the product when not all can be read at once). Nothing is left out.
pub fn pick_pages(links: &[String]) -> Vec<(String, &'static str)> {
    let mut seen: HashSet<&str> = HashSet::new();
    let uniq: Vec<&String> = links
        .iter()
        .filter(|p| p.as_str() != "/" && !p.is_empty() && seen.insert(p.as_str()))
        .collect();
    let mut out: Vec<(String, &'static str)> = vec![];
    let mut taken: HashSet<&str> = HashSet::new();
    for (kind, cap) in PICK {
        let mut hits: Vec<&String> = uniq
            .iter()
            .copied()
            .filter(|p| kind_of(p) == kind)
            .collect();
        // Index pages first; otherwise the order the site lists them in.
        hits.sort_by_key(|p| depth(p));
        for p in hits.into_iter().take(cap) {
            taken.insert(p.as_str());
            out.push((p.clone(), kind));
        }
    }
    let mut rest: Vec<&String> = uniq
        .iter()
        .copied()
        .filter(|p| !taken.contains(p.as_str()))
        .collect();
    // The other job pages come last of all.
    rest.sort_by_key(|p| (kind_of(p) == "jobs", depth(p)));
    out.extend(rest.into_iter().map(|p| (p.clone(), kind_of(p))));
    out
}

/// Words for a kind, as the digest groups pages.
pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        "home" => "Home page",
        "about" => "About",
        "pricing" => "Pricing",
        "product" => "Product",
        "solutions" => "Solutions and industries",
        "customers" => "Customers and case studies",
        "compare" => "Comparisons and alternatives",
        "integrations" => "Integrations",
        "blog" | "post" => "Blog",
        "jobs" => "Careers and open jobs",
        _ => "Other pages",
    }
}

// ---- repeated lines --------------------------------------------------------------------------------------------------

/// Takes out the lines most pages repeat (menus, footers, sign-up bars) so each page keeps only its own words. A page
/// left with nothing keeps its text.
pub fn strip_repeated(pages: &mut [Page]) {
    if pages.len() < 4 {
        return;
    }
    let mut count: HashMap<String, usize> = HashMap::new();
    for p in pages.iter() {
        let lines: HashSet<&str> = p.text.lines().collect();
        for l in lines {
            *count.entry(l.to_owned()).or_default() += 1;
        }
    }
    let min = (pages.len() * 2 / 5).max(3);
    let drop: HashSet<String> = count
        .into_iter()
        .filter(|(l, n)| *n >= min && l.chars().count() < 300)
        .map(|(l, _)| l)
        .collect();
    for p in pages.iter_mut() {
        let kept: Vec<&str> = p.text.lines().filter(|l| !drop.contains(*l)).collect();
        if !kept.is_empty() {
            p.text = kept.join("\n");
        }
    }
}

// ---- competitors --------------------------------------------------------------------------------------------------

static TAGS: LazyLock<Regex> = LazyLock::new(|| re(r"(?s)<[^>]*>"));
static CHROME: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        "script", "style", "noscript", "svg", "head", "nav", "header", "footer", "template",
    ]
    .iter()
    .map(|t| re(&format!(r"(?is)<{t}\b.*?</{t}>")))
    .collect()
});
/// A page's body without scripts, menus, header and footer.
fn body_only(html: &str) -> String {
    let mut t = html.to_owned();
    for r in CHROME.iter() {
        t = r.replace_all(&t, " ").into_owned();
    }
    t
}
/// The text pieces of a bit of markup, in order (each tag splits them).
fn pieces(html: &str) -> Vec<String> {
    TAGS.split(html)
        .map(|x| clean_line(&json!(x), 120))
        .filter(|x| !x.is_empty())
        .collect()
}

const GENERIC: &[&str] = &[
    "compare",
    "comparison",
    "learn more",
    "read more",
    "see more",
    "view all",
    "see all",
    "more",
    "alternatives",
    "alternative",
    "vs",
    "versus",
    "coming soon",
    "new",
    "soon",
    "home",
    "blog",
    "pricing",
    "about",
    "contact",
    "book a demo",
    "get started",
    "sign up",
    "log in",
    "overview",
    "features",
    "all",
];

/// A piece of text that reads like a product's name: one to four words, starts with a capital or a digit, no
/// sentence, not a generic link word, not the company itself.
fn name_like(s: &str, root: &str) -> bool {
    let s = s.trim().trim_end_matches(['→', '›', '»']).trim();
    let n = s.chars().count();
    let words = s.split_whitespace().count();
    let low = s.to_lowercase();
    (2..=30).contains(&n)
        && (1..=4).contains(&words)
        && s.chars()
            .next()
            .is_some_and(|c| c.is_uppercase() || c.is_ascii_digit())
        && !s.ends_with(['.', ':', '?', '!', ','])
        && !s.contains(['?', '|', '$', '€', '£'])
        && !GENERIC.contains(&low.as_str())
        && (root.is_empty() || !squash(&low).contains(root))
}
/// Words a heading or a feature line starts with, never a company's name ("Your infrastructure, set up", "One owner per
/// channel", "Every draft checked", "A weekly review", "Yours to keep").
const NOT_A_NAME_START: &[&str] = &[
    "a", "an", "the", "your", "yours", "our", "ours", "my", "we", "you", "one", "every", "each",
    "all", "any", "no", "why", "how", "what", "when", "where", "who", "get", "see", "try", "start",
    "make", "built", "made", "more", "less", "this", "that", "these", "those", "it", "its", "free",
    "only", "just", "keep", "run", "find", "let",
];
/// Small words that can sit inside a name in lower case ("Bank of America", "Salt & Light").
const NAME_JOINERS: &[&str] = &[
    "of", "and", "&", "for", "by", "de", "la", "le", "von", "van", "the",
];

/// A text that could be a company or product name, not a heading or a sentence: [`name_like`]'s shape, no comma, not
/// opening with a word like "Your" or "Every", and every word after the first capitalised (or a digit, or a small
/// joining word). Used for every competitor a site read keeps, from the pages or from the AI.
pub fn looks_like_company(s: &str) -> bool {
    let s = s.trim();
    if s.contains([',', ';', '…', '"', '“', '”']) || s.ends_with(['.', ':', '?', '!']) {
        return false;
    }
    let words: Vec<&str> = s.split_whitespace().collect();
    let Some(first) = words.first() else {
        return false;
    };
    let low = first.to_lowercase();
    if NOT_A_NAME_START.contains(&low.trim_matches(|c: char| !c.is_alphanumeric())) {
        return false;
    }
    if !(1..=4).contains(&words.len()) || s.chars().count() > 40 {
        return false;
    }
    words.iter().skip(1).all(|w| {
        NAME_JOINERS.contains(&w.to_lowercase().as_str())
            || w.chars()
                .next()
                .is_some_and(|c| c.is_uppercase() || c.is_ascii_digit() || !c.is_alphabetic())
    })
}

/// A comparison address that weighs two ways of working, not two products ("/diy-vs-done-for-you",
/// "/subscriptions-vs-pay-per-call", "/in-house-vs-agency"): neither side is a competitor.
fn concept_slug(s: &str) -> bool {
    const WORDS: &[&str] = &[
        "for",
        "you",
        "your",
        "yourself",
        "per",
        "to",
        "the",
        "a",
        "of",
        "in",
        "with",
        "and",
        "or",
        "own",
        "done",
        "pay",
        "call",
        "it",
        "do",
        "diy",
        "manual",
        "house",
        "inhouse",
        "agency",
        "agencies",
        "freelancer",
        "freelancers",
        "spreadsheet",
        "spreadsheets",
        "excel",
        "subscription",
        "subscriptions",
        "outsourcing",
        "outsource",
        "hiring",
        "hire",
        "consultant",
        "consultants",
        "human",
        "humans",
        "people",
        "team",
        "tools",
        "software",
        "automation",
        "ai",
        "build",
        "buy",
        "free",
        "paid",
        "open",
        "source",
        "closed",
        "cloud",
        "self",
        "hosted",
        "monthly",
        "yearly",
        "annual",
        "seat",
        "seats",
        "usage",
    ];
    let parts: Vec<&str> = s.split(['-', '_']).filter(|w| !w.is_empty()).collect();
    !parts.is_empty() && parts.iter().all(|w| WORDS.contains(w))
}

fn squash(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect()
}
fn title_case(slug: &str) -> String {
    slug.split(['-', '_'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The competitor a comparison address is about (`/alternatives/clay`, `/vs/apollo`, `/clay-alternatives`,
/// `/acme-vs-clay`), never the company itself; None for a hub page.
pub fn rival_slug(path: &str, root: &str) -> Option<String> {
    static IN_DIR: LazyLock<Regex> =
        LazyLock::new(|| re(r"/(alternatives?|vs|versus|compare|comparisons?)/([\w-]+)$"));
    static ALT: LazyLock<Regex> = LazyLock::new(|| re(r"/([\w-]+?)-alternatives?$"));
    static VS: LazyLock<Regex> = LazyLock::new(|| re(r"/([\w-]+?)-vs-([\w-]+)$"));
    let p = path.to_lowercase();
    let ours = |s: &str| !root.is_empty() && s.contains(root);
    let mut s = if let Some(c) = IN_DIR.captures(&p) {
        c[2].to_owned()
    } else if let Some(c) = VS.captures(&p) {
        if ours(&c[1]) || concept_slug(&c[1]) {
            c[2].to_owned()
        } else {
            c[1].to_owned()
        }
    } else {
        ALT.captures(&p)?[1].to_owned()
    };
    for suf in ["-alternatives", "-alternative"] {
        if let Some(x) = s.strip_suffix(suf) {
            s = x.to_owned();
        }
    }
    if let Some(x) = s.strip_prefix("vs-") {
        s = x.to_owned();
    }
    if let Some((a, b)) = s.split_once("-vs-") {
        s = if ours(a) { b.to_owned() } else { a.to_owned() };
    }
    (!s.is_empty() && !ours(&s) && !concept_slug(&s)).then_some(s)
}

/// A comparison hub that lists the tools ("/alternatives", "/compare", "/vs"), not one comparison page.
fn compare_hub(path: &str) -> bool {
    let last = path.trim_end_matches('/').rsplit('/').next().unwrap_or("");
    matches!(
        last,
        "alternatives" | "alternative" | "compare" | "comparison" | "comparisons" | "vs" | "versus"
    )
}

/// Every tool the site compares itself with, from all its comparison pages: the names a hub lists (each list item's
/// name; menus and lists other pages repeat left out) and every comparison page linked anywhere. In the hub's order,
/// then the linked pages'; at most [`MAX_RIVALS`].
pub fn named_rivals(pages: &[Page], domain: &str) -> Vec<String> {
    static LI: LazyLock<Regex> = LazyLock::new(|| re(r"(?is)<li\b[^>]*>(.*?)</li>"));
    static A: LazyLock<Regex> =
        LazyLock::new(|| re(r#"(?is)<a\b[^>]*?\shref\s*=\s*["']([^"'#]+)["'][^>]*>(.*?)</a>"#));
    let root = domain.split('.').next().unwrap_or("").to_lowercase();
    let first_name = |inner: &str| {
        pieces(inner)
            .into_iter()
            .find(|x| name_like(x, &root) && looks_like_company(x))
    };
    // List-item names on pages that aren't comparisons: menus and lists that say nothing about competitors.
    let common: HashSet<String> = pages
        .iter()
        .filter(|p| p.kind != "compare")
        .flat_map(|p| {
            LI.captures_iter(&p.html)
                .filter_map(|c| first_name(&c[1]).map(|n| squash(&n)))
                .collect::<Vec<_>>()
        })
        .collect();
    let mut out: Vec<String> = vec![];
    let mut seen: HashSet<String> = HashSet::new();
    let mut add = |n: String, out: &mut Vec<String>| {
        let k = squash(&n);
        if !k.is_empty() && k != root && seen.insert(k) {
            out.push(n);
        }
    };
    // List items only on a hub that names tools without linking to a page for each. A page about one competitor lists
    // features and headings ("In Clay", "Sequences"), and one weighing two ways of working lists its own.
    for p in pages
        .iter()
        .filter(|p| p.kind == "compare" && compare_hub(&p.path))
    {
        let body = body_only(&p.html);
        let links = A.captures_iter(&body).any(|c| {
            let path = c[1].split(['?', '#']).next().unwrap_or("");
            rival_slug(path.trim_end_matches('/'), &root).is_some()
        });
        if links {
            continue;
        }
        for c in LI.captures_iter(&body) {
            if let Some(n) = first_name(&c[1])
                && !common.contains(&squash(&n))
            {
                add(n, &mut out);
            }
        }
    }
    for p in pages {
        for c in A.captures_iter(&p.html) {
            let href = c[1].trim();
            let path = url::Url::parse(href)
                .map(|u| u.path().to_owned())
                .unwrap_or_else(|_| href.to_owned());
            let Some(slug) = rival_slug(path.trim_end_matches('/'), &root) else {
                continue;
            };
            let n = first_name(&c[2])
                .filter(|n| squash(n).contains(&squash(&slug)))
                .unwrap_or_else(|| title_case(&slug));
            if looks_like_company(&n) {
                add(n, &mut out);
            }
        }
    }
    out.truncate(MAX_RIVALS);
    out
}

// ---- findings ------------------------------------------------------------------------------------------------------

/// Tools and platforms a site shows as integrations or "works with", never as customers.
const TOOLS: &[&str] = &[
    "claude",
    "chatgpt",
    "openai",
    "anthropic",
    "gemini",
    "perplexity",
    "copilot",
    "hubspot",
    "salesforce",
    "slack",
    "gmail",
    "google",
    "outlook",
    "microsoft",
    "zoom",
    "linkedin",
    "zapier",
    "notion",
    "zoho",
    "pipedrive",
    "apollo",
    "clay",
    "intercom",
    "stripe",
    "shopify",
    "wordpress",
    "webflow",
    "github",
    "jira",
    "asana",
    "airtable",
    "segment",
    "snowflake",
    "bigquery",
    "mailchimp",
    "instantly",
    "smartlead",
    "lemlist",
    "outreach",
    "salesloft",
    "gong",
    "calendly",
    "figma",
    "canva",
    "dropbox",
    "excel",
    "facebook",
    "instagram",
    "twitter",
    "youtube",
    "tiktok",
    "aws",
    "azure",
    "postgres",
    "mysql",
];
/// Logos inside a section with a heading like these are customers…
static CUSTOMER_HEAD: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)\b(trusted by|customers|clients|used by|loved by|teams (at|like)|companies (like|that)|who uses|join(ed)? .{0,40}(teams|companies|customers)|case stud)",
    )
});
/// …unless the heading is about tools, partners, press or investors.
static TOOL_HEAD: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)integrat|works? (with|on|in)|connects?|plugs? in|\btools?\b|your stack|partners?|powered by|built (on|with)|runs on|as seen|featured|press|in the news|backed by|investors?|awards?|certif|compliance|data (sources|providers)",
    )
});
static HEADING: LazyLock<Regex> = LazyLock::new(|| re(r"(?is)<h[1-6]\b[^>]*>(.*?)</h[1-6]>"));
static IMG: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<img\b[^>]*>"));

/// A logo image that isn't the company's own, a known tool's, or an icon.
fn other_logo(tag: &str, root: &str) -> Option<String> {
    let alt = attr(tag, "alt").to_lowercase();
    let src = attr(tag, "src").to_lowercase();
    let file = src.rsplit('/').next().unwrap_or("").to_owned();
    let all = format!("{alt} {file}");
    if (!root.is_empty() && all.contains(root))
        || [
            "icon", "avatar", "arrow", "favicon", "face", "photo", "headshot",
        ]
        .iter()
        .any(|w| all.contains(w))
    {
        return None;
    }
    if all
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|w| TOOLS.contains(&w))
    {
        return None;
    }
    let key = if src.is_empty() { alt } else { src };
    (!key.is_empty()).then_some(key)
}

/// Customer logos: only images under a heading that says customers (and not tools or partners), or under a customers
/// page's first heading; integration and tool logos never count.
pub fn customer_logos(pages: &[Page], domain: &str) -> usize {
    let root = domain.split('.').next().unwrap_or("").to_lowercase();
    let mut logos: HashSet<String> = HashSet::new();
    for p in pages
        .iter()
        .filter(|p| p.kind == "home" || p.kind == "customers")
    {
        let body = body_only(&p.html);
        let heads: Vec<(usize, usize, String)> = HEADING
            .captures_iter(&body)
            .map(|c| {
                let m = c.get(0).expect("match");
                (
                    m.start(),
                    m.end(),
                    clean_line(&json!(TAGS.replace_all(&c[1], " ")), 160),
                )
            })
            .collect();
        for (i, (_, end, head)) in heads.iter().enumerate() {
            let customerish = (CUSTOMER_HEAD.is_match(head) || (p.kind == "customers" && i == 0))
                && !TOOL_HEAD.is_match(head);
            if !customerish {
                continue;
            }
            let stop = heads.get(i + 1).map_or(body.len(), |h| h.0);
            for m in IMG.find_iter(&body[*end..stop]) {
                if let Some(k) = other_logo(m.as_str(), &root) {
                    logos.insert(k);
                }
            }
        }
    }
    logos.len()
}

/// Short lines from the pages themselves. Each says only what the pages show: customer logos from a customers
/// section, pricing from the pricing page, case studies, comparisons (with how many tools they name), integrations,
/// the posts read.
pub fn findings(pages: &[Page], domain: &str) -> Vec<String> {
    static PRICE: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?i)([$€£])\s?(\d[\d,]*(?:\.\d+)?)\s*(?:/|per|an?|each)?\s*(mo\b|month|monthly|yr\b|year|annually|user|seat|member)",
        )
    });
    let links = |p: &Page| {
        super::site_first::links_in(&p.html, &format!("https://{domain}{}", p.path), domain)
    };
    let mut out = vec![];
    let logos = customer_logos(pages, domain);
    if logos >= 4 {
        out.push(format!("Found {logos} customer logos"));
    }
    if let Some(p) = pages.iter().find(|p| p.kind == "pricing") {
        let low = PRICE
            .captures_iter(&p.text)
            .filter_map(|c| {
                let n: f64 = c[2].replace(',', "").parse().ok()?;
                (n > 0.).then(|| (n, format!("{}{}", &c[1], &c[2])))
            })
            .min_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        out.push(match low {
            Some((_, s)) => format!("Found your pricing, from {s}"),
            None => "Found your pricing page".into(),
        });
    }
    let mut stories: HashSet<String> = HashSet::new();
    for p in pages.iter().filter(|p| p.kind == "customers") {
        if depth(&p.path) == 2 {
            stories.insert(p.path.clone());
        } else {
            stories.extend(
                links(p)
                    .into_iter()
                    .filter(|l| depth(l) == 2 && kind_of(l) == "customers"),
            );
        }
    }
    if stories.len() >= 2 {
        out.push(format!("Found {} customer stories", stories.len()));
    }
    let compare = pages.iter().filter(|p| p.kind == "compare").count();
    if compare > 0 {
        out.push(if compare == 1 {
            "Found a comparison page".into()
        } else {
            format!("Found {compare} comparison pages")
        });
    }
    if let Some(p) = pages.iter().find(|p| p.kind == "integrations") {
        let pre = format!("{}/", p.path);
        let n = links(p).iter().filter(|l| l.starts_with(&pre)).count();
        if n >= 3 {
            out.push(format!("Found {n} integrations"));
        }
    }
    let posts: Vec<String> = pages
        .iter()
        .filter(|p| p.kind == "post" && !p.title.is_empty())
        .map(|p| word_cut(&p.title, 60))
        .collect();
    if !posts.is_empty() {
        let shown: Vec<String> = posts.iter().take(3).map(|t| format!("“{t}”")).collect();
        // The blog page itself counts under Blog too, so the line names it: "Blog 2" is the blog and 1 post.
        let index = pages.iter().any(|p| p.kind == "blog");
        out.push(format!(
            "Read {}{} blog post{}: {}",
            if index { "your blog and " } else { "" },
            posts.len(),
            if posts.len() == 1 { "" } else { "s" },
            shown.join(", ")
        ));
    }
    out
}

// ---- the digest the AI reads ----------------------------------------------------------------------------------------

/// The groups the digest is built in, with each one's share of the prompt (unused room passes to the next group).
const GROUPS: [(&[&str], usize); 11] = [
    (&["home"], 14_000),
    (&["about"], 5_000),
    (&["product"], 20_000),
    (&["solutions"], 10_000),
    (&["pricing"], 6_000),
    (&["customers"], 8_000),
    (&["compare"], 10_000),
    (&["integrations"], 3_000),
    (&["blog", "post"], 6_000),
    (&["jobs"], 5_000),
    (&["other"], 8_000),
];

/// Cut text to about `n` characters at a line end (a word when one line is longer).
fn cut_lines(t: &str, n: usize) -> String {
    if t.chars().count() <= n {
        return t.to_owned();
    }
    let head = slice16(t, n);
    match head.rfind('\n') {
        Some(i) if i > n / 2 => format!("{}\n…", &head[..i]),
        _ => word_cut(&head, n),
    }
}

/// Every page read, grouped by kind, each group within its share of [`PROMPT_TEXT`]: what the AI sums up, so its
/// answer comes from the whole site. Starts with the site map (how many pages, of which kinds) and the tools the
/// comparison pages name.
pub fn digest(pages: &[Page], found: usize, rivals: &[String]) -> String {
    let mut by_kind: Vec<String> = vec![];
    for (kinds, _) in GROUPS {
        let n = pages.iter().filter(|p| kinds.contains(&p.kind)).count();
        if n > 0 {
            by_kind.push(format!("{} {n}", kind_label(kinds[0]).to_lowercase()));
        }
    }
    let mut out = format!(
        "Site map: {found} pages found, {} read ({}).\n",
        pages.len(),
        by_kind.join(", ")
    );
    if !rivals.is_empty() {
        out.push_str(&format!(
            "Names found on the comparison pages ({}; some are headings or topics, not companies): {}.\n",
            rivals.len(),
            rivals.join(", ")
        ));
    }
    out.push('\n');
    let mut carry = 0usize;
    for (kinds, budget) in GROUPS {
        let group: Vec<&Page> = pages.iter().filter(|p| kinds.contains(&p.kind)).collect();
        if group.is_empty() {
            carry += budget;
            continue;
        }
        let mut room = budget + carry;
        out.push_str(&format!(
            "##### {} ({})\n",
            kind_label(kinds[0]),
            group.len()
        ));
        for (i, p) in group.iter().enumerate() {
            let share = room / (group.len() - i);
            let head = if p.title.is_empty() {
                format!("=== {} ({}) ===\n", p.path, p.kind)
            } else {
                format!(
                    "=== {} ({}) · {} ===\n",
                    p.path,
                    p.kind,
                    word_cut(&p.title, 100)
                )
            };
            let body = if share > head.len() + 200 && !p.text.is_empty() {
                cut_lines(&p.text, share - head.len())
            } else {
                String::new()
            };
            let chunk = format!("{head}{body}\n\n");
            room = room.saturating_sub(chunk.len());
            out.push_str(&chunk);
        }
        carry = room;
    }
    slice16(&out, PROMPT_TEXT + 4_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cuts_at_words() {
        let t = "Why single-database tools miss most work emails";
        assert_eq!(word_cut(t, 37), "Why single-database tools miss most…");
        assert_eq!(word_cut("Short one", 36), "Short one");
        for n in 10..t.len() {
            let c = word_cut(t, n);
            let kept = c.trim_end_matches('…');
            assert!(
                t.starts_with(kept)
                    && (kept.len() == t.len()
                        || t[kept.len()..].starts_with(|c: char| !c.is_alphanumeric())),
                "{n}: {c}"
            );
        }
    }

    #[test]
    fn rival_from_addresses() {
        assert_eq!(
            rival_slug("/alternatives/clay", "acme"),
            Some("clay".into())
        );
        assert_eq!(rival_slug("/vs/apollo", "acme"), Some("apollo".into()));
        assert_eq!(
            rival_slug("/acme-vs-zoominfo", "acme"),
            Some("zoominfo".into())
        );
        assert_eq!(
            rival_slug("/compare/acme-vs-lusha", "acme"),
            Some("lusha".into())
        );
        assert_eq!(
            rival_slug("/clay-alternatives", "acme"),
            Some("clay".into())
        );
        assert_eq!(rival_slug("/alternatives", "acme"), None);
        // Two ways of working, not two products (gtmengineers.si).
        assert_eq!(rival_slug("/diy-vs-done-for-you", "gtmengineers"), None);
        assert_eq!(
            rival_slug("/subscriptions-vs-pay-per-call", "gtmengineers"),
            None
        );
        assert_eq!(
            rival_slug("/spreadsheets-vs-clay", "acme"),
            Some("clay".into())
        );
    }

    #[test]
    fn headings_are_not_companies() {
        for junk in [
            "Your infrastructure, set up",
            "One owner per channel",
            "Every draft checked",
            "A weekly review",
            "Yours to keep",
            "Why teams switch",
            "Built for marketers",
        ] {
            assert!(!looks_like_company(junk), "{junk}");
        }
        for name in [
            "Clay",
            "Apollo.io",
            "Surfer SEO",
            "Search Atlas",
            "Bank of America",
            "6sense",
            "HubSpot",
        ] {
            assert!(looks_like_company(name), "{name}");
        }
    }

    #[test]
    fn a_ways_of_working_page_names_no_competitors() {
        let page = |path: &str, html: &str| Page {
            path: path.into(),
            kind: kind_of(path),
            title: String::new(),
            html: html.into(),
            text: String::new(),
        };
        let pages = vec![
            page(
                "/",
                r#"<a href="/alternatives/clay">Clay</a><a href="/diy-vs-done-for-you">DIY or done for you</a><a href="/subscriptions-vs-pay-per-call">x</a>"#,
            ),
            page(
                "/diy-vs-done-for-you",
                "<main><ul><li>Your infrastructure, set up</li><li>One owner per channel</li><li>Every draft checked</li><li>A weekly review</li><li>Yours to keep</li></ul></main>",
            ),
            page(
                "/alternatives",
                "<main><ul><li><a href='/alternatives/clay'>Clay</a></li><li><a href='/alternatives/apollo'>Apollo</a></li><li>Every draft checked</li></ul></main>",
            ),
        ];
        assert_eq!(
            named_rivals(&pages, "gtmengineers.si"),
            vec!["Clay", "Apollo"]
        );
    }

    /// A page about one competitor: its lists are features and headings, never more competitors.
    #[test]
    fn a_page_about_one_competitor_names_only_that_one() {
        let page = |path: &str, html: &str| Page {
            path: path.into(),
            kind: kind_of(path),
            title: String::new(),
            html: html.into(),
            text: String::new(),
        };
        let pages = vec![
            page("/", r#"<a href="/alternatives/clay">Clay</a>"#),
            page(
                "/alternatives/clay",
                "<main><ul><li>In Clay</li><li>Sequences</li><li>Meetings</li></ul><a href='/alternatives/apollo'>Apollo</a></main>",
            ),
        ];
        assert_eq!(named_rivals(&pages, "acme.com"), vec!["Clay", "Apollo"]);
    }

    #[test]
    fn customer_logos_only_from_a_customers_section() {
        let img = |n: &str| format!(r#"<img src="/l/{n}.png" alt="{n} logo">"#);
        let html = format!(
            "<h2>Works with your tools</h2>{}{}{}{}<h2>Trusted by 400 teams</h2>{}{}{}{}{}<h2>Pricing</h2>{}",
            img("hubspot"),
            img("slack"),
            img("acmecorp-partner"),
            img("zapier"),
            img("northwind"),
            img("globex"),
            img("initech"),
            img("salesforce"),
            img("umbrella"),
            img("hooli"),
        );
        let p = Page {
            path: "/".into(),
            kind: "home",
            title: String::new(),
            html,
            text: String::new(),
        };
        // Northwind, Globex, Initech, Umbrella: Salesforce is a tool, Hooli is under Pricing, the first strip is tools.
        assert_eq!(customer_logos(std::slice::from_ref(&p), "acme.com"), 4);
        let f = findings(&[p], "acme.com");
        assert_eq!(f, vec!["Found 4 customer logos".to_owned()]);
        let none = Page {
            path: "/".into(),
            kind: "home",
            title: String::new(),
            html: format!("{}{}{}{}", img("a"), img("b"), img("c"), img("d")),
            text: String::new(),
        };
        assert_eq!(
            customer_logos(&[none], "acme.com"),
            0,
            "no customers heading: not claimed"
        );
    }

    #[test]
    fn kinds() {
        assert_eq!(kind_of("/product/signals"), "product");
        assert_eq!(kind_of("/for/founders"), "solutions");
        assert_eq!(kind_of("/alternatives/clay"), "compare");
        assert_eq!(kind_of("/blog/clay-vs-apollo"), "compare");
        assert_eq!(kind_of("/blog/hello"), "post");
        for p in [
            "/careers",
            "/jobs/backend-engineer",
            "/company/careers/sales/42",
            "/about/jobs",
        ] {
            assert_eq!(kind_of(p), "jobs", "{p}");
        }
        assert_eq!(kind_of("/blog/jobs-to-be-done"), "post");
        // A few job pages are picked early, the long list only after every other page.
        let mut many: Vec<String> = (0..300).map(|i| format!("/jobs/{i}")).collect();
        many.extend(["/docs/a/b/c", "/pricing"].map(str::to_owned));
        let picked = pick_pages(&many);
        assert_eq!((picked.len(), picked[0].0.as_str()), (302, "/pricing"));
        assert_eq!(picked[6].0, "/docs/a/b/c");
        assert_eq!(kind_of("/security"), "other");
    }
}
