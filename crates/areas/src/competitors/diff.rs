//! Competitor snapshots (home hero, pricing plans, sitemap addresses) and what changed between two, in plain words
//! (Node `pipeline/competitors/diff.ts`). Pure: no network, no database. Never compares whole pages: dates, cookie
//! lines and small subhead rewordings are ignored so rotating banners and counters don't raise alerts.
//! JavaScript's ASCII `\b`, `\d` and `\W` are kept as ASCII here, and lengths count UTF-16 units as Node does.

use crate::site::read::slice16;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::LazyLock;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Home {
    pub headline: String,
    pub subhead: String,
    pub cta: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct PricePlan {
    pub name: String,
    pub price: String,
    pub features: Vec<String>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Pricing {
    pub plans: Vec<PricePlan>,
    pub prices: Vec<String>,
    pub text: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Found {
    pub kind: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub before: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub after: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub url: Option<String>,
}
fn found(kind: &str, text: String) -> Found {
    Found {
        kind: kind.into(),
        text,
        ..Default::default()
    }
}

fn re(s: &str) -> Regex {
    Regex::new(s).expect("regex")
}
pub fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}
/// JS `s.split(/\s+/).length` (an empty string is one part).
fn word_parts(s: &str) -> usize {
    s.split_whitespace().count().max(1)
}

// ---- Cleaning -------------------------------------------------------------------------------------------------------

const MONTHS: &str = "jan(?:uary)?|feb(?:ruary)?|mar(?:ch)?|apr(?:il)?|may|june?|july?|aug(?:ust)?|sep(?:t(?:ember)?)?|oct(?:ober)?|nov(?:ember)?|dec(?:ember)?";
static DATE_RES: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    vec![
        re(&format!(
            r"(?i)(?-u:\b)(?:{MONTHS})\.?\s+[0-9]{{1,2}}(?:st|nd|rd|th)?,?\s+[0-9]{{4}}(?-u:\b)"
        )),
        re(&format!(
            r"(?i)(?-u:\b)[0-9]{{1,2}}(?:st|nd|rd|th)?\s+(?:{MONTHS})\.?,?\s+[0-9]{{4}}(?-u:\b)"
        )),
        re(
            r"(?i)(?-u:\b)[0-9]{4}-[0-9]{2}-[0-9]{2}(?:[t ][0-9]{2}:[0-9]{2}(?::[0-9]{2})?)?z?(?-u:\b)",
        ),
        re(r"(?-u:\b)[0-9]{1,2}[/.][0-9]{1,2}[/.][0-9]{2,4}(?-u:\b)"),
        re(r"(?i)(?-u:\b)[0-9]+\s+(?:minutes?|hours?|days?|weeks?)\s+ago(?-u:\b)"),
        re(r"©\s*[0-9]{4}"),
    ]
});
static NOISE_LINE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)cookie|consent|we use cookies|accept all|privacy preferences|gdpr|skip to (?:main )?content|^\s*(?:menu|close|loading)\.{0,3}\s*$",
    )
});

/// Markdown to plain words: no images, links keep their text, no emphasis marks, one space.
pub fn plain(s: &str) -> String {
    static IMG: LazyLock<Regex> = LazyLock::new(|| re(r"!\[[^\]]*\]\([^)]*\)"));
    static LINK: LazyLock<Regex> = LazyLock::new(|| re(r"\[([^\]]*)\]\([^)]*\)"));
    static TAG: LazyLock<Regex> = LazyLock::new(|| re(r"<[^>]+>"));
    static MARKS: LazyLock<Regex> = LazyLock::new(|| re(r"[*_`#>|]+"));
    static ESC: LazyLock<Regex> = LazyLock::new(|| re(r"\\([\\`*_{}\[\]()#+\-.!])"));
    static WS: LazyLock<Regex> = LazyLock::new(|| re(r"\s+"));
    let t = IMG.replace_all(s, " ");
    let t = LINK.replace_all(&t, "$1");
    let t = TAG.replace_all(&t, " ");
    let t = MARKS.replace_all(&t, " ");
    let t = ESC.replace_all(&t, "$1");
    let t = t
        .replace("&nbsp;", " ")
        .replace("&#160;", " ")
        .replace("&amp;", "&");
    WS.replace_all(&t, " ").trim().to_owned()
}
/// For comparing: plain, no dates, lower case, no punctuation at the ends.
pub fn norm(s: &str) -> String {
    static QUOTES: LazyLock<Regex> = LazyLock::new(|| re("[“”\"'’‘]"));
    static WS: LazyLock<Regex> = LazyLock::new(|| re(r"\s+"));
    static ENDS: LazyLock<Regex> = LazyLock::new(|| re(r"^[^A-Za-z0-9_]+|[^A-Za-z0-9_]+$"));
    let mut t = plain(s);
    for r in DATE_RES.iter() {
        t = r.replace_all(&t, " ").into_owned();
    }
    let t = t.to_lowercase();
    let t = QUOTES.replace_all(&t, "");
    let t = WS.replace_all(&t, " ");
    ENDS.replace_all(&t, "").trim().to_owned()
}
fn words(s: &str) -> HashSet<String> {
    norm(s)
        .split_whitespace()
        .filter(|w| len16(w) > 1)
        .map(str::to_owned)
        .collect()
}
/// Overlap of two texts' words (1 = same words).
pub fn similar(a: &str, b: &str) -> f64 {
    let (a, b) = (words(a), words(b));
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    let k = a.iter().filter(|w| b.contains(*w)).count();
    k as f64 / ((a.len() + b.len() - k).max(1)) as f64
}
fn lines(md: &str) -> Vec<String> {
    md.split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l).trim().to_owned())
        .filter(|l| !l.is_empty() && !NOISE_LINE.is_match(l))
        .collect()
}
fn link_only(l: &str) -> bool {
    static R: LazyLock<Regex> =
        LazyLock::new(|| re(r"^(?:[-*+]\s*)?(?:\[[^\]]*\]\([^)]*\)\s*[|·•,]?\s*)+$"));
    R.is_match(l)
}
fn is_heading(l: &str) -> bool {
    static R: LazyLock<Regex> = LazyLock::new(|| re(r"^#{1,6}\s+\S"));
    R.is_match(l)
}
static CTA_RE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)(?-u:\b)(demo|start|try|get|book|sign ?up|signup|contact|talk|request|join|free|buy|schedule|see|download|install|subscribe)(?-u:\b)",
    )
});
fn clip(s: &str, n: usize) -> String {
    if len16(s) > n {
        format!("{}…", slice16(s, n - 1).trim_end())
    } else {
        s.to_owned()
    }
}

// ---- Home page: the hero ------------------------------------------------------------------------------------------

pub fn parse_home(md: &str) -> Home {
    static H1: LazyLock<Regex> = LazyLock::new(|| re(r"^#\s+\S"));
    static LINK: LazyLock<Regex> = LazyLock::new(|| re(r"\[([^\]]{2,40})\]\([^)]*\)"));
    let ls = lines(md);
    let at = ls
        .iter()
        .position(|l| H1.is_match(l))
        .or_else(|| ls.iter().position(|l| is_heading(l)))
        .or_else(|| {
            ls.iter()
                .position(|l| !link_only(l) && word_parts(&plain(l)) >= 3)
        });
    let Some(at) = at else { return Home::default() };
    let headline = clip(&plain(&ls[at]), 200);
    let (mut subhead, mut cta) = (String::new(), String::new());
    for l in ls.iter().skip(at + 1).take(13) {
        if subhead.is_empty() && !is_heading(l) && !link_only(l) {
            let p = plain(l);
            if word_parts(&p) >= 5 {
                subhead = clip(&p, 220);
            }
        }
        if cta.is_empty() {
            for m in LINK.captures_iter(l) {
                let t = plain(&m[1]);
                if !t.is_empty() && CTA_RE.is_match(&t) {
                    cta = t;
                    break;
                }
            }
        }
        if !subhead.is_empty() && !cta.is_empty() {
            break;
        }
    }
    Home {
        headline,
        subhead,
        cta,
    }
}

pub fn diff_home(a: Option<&Home>, b: &Home) -> Vec<Found> {
    let Some(a) = a else { return vec![] };
    if b.headline.is_empty() {
        return vec![];
    }
    let mut out = vec![];
    if !a.headline.is_empty() && norm(&a.headline) != norm(&b.headline) {
        out.push(Found {
            before: Some(a.headline.clone()),
            after: Some(b.headline.clone()),
            ..found("home", "Homepage headline changed".into())
        });
    }
    if !a.subhead.is_empty() && !b.subhead.is_empty() && similar(&a.subhead, &b.subhead) < 0.7 {
        out.push(Found {
            before: Some(a.subhead.clone()),
            after: Some(b.subhead.clone()),
            ..found("home", "Homepage subhead changed".into())
        });
    }
    if !a.cta.is_empty() && !b.cta.is_empty() && norm(&a.cta) != norm(&b.cta) {
        out.push(Found {
            before: Some(a.cta.clone()),
            after: Some(b.cta.clone()),
            ..found(
                "home",
                format!("Homepage button changed: “{}” → “{}”", a.cta, b.cta),
            )
        });
    }
    out
}

// ---- Pricing page: plans, prices, features -------------------------------------------------------------------------

static PRICE_RE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?:US\s?)?[$€£₹¥]\s?[0-9][0-9,]*(?:\.[0-9]{1,2})?(?:\s?[kK](?-u:\b))?|(?-u:\b)[0-9][0-9,]*(?:\.[0-9]{1,2})?\s?(?:USD|EUR|GBP|INR)(?-u:\b)",
    )
});
static WORD_PRICE: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?i)^(?:free|custom|contact (?:us|sales)|let'?s talk|talk to (?:us|sales)|get a quote)$")
});
fn plan_name(s: &str) -> String {
    static R: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\s*(?:plan|tier)$"));
    R.replace(&plain(s), "").trim().to_owned()
}
fn price_of(l: &str) -> Option<String> {
    PRICE_RE
        .find(&plain(l))
        .map(|m| m.as_str().split_whitespace().collect())
}
fn is_name(l: &str) -> String {
    static BOLD: LazyLock<Regex> = LazyLock::new(|| re(r"^\*\*[^*]{2,40}\*\*$"));
    let t = if is_heading(l) || BOLD.is_match(l) {
        plain(l)
    } else {
        String::new()
    };
    if !t.is_empty() && word_parts(&t) <= 4 && !PRICE_RE.is_match(&t) {
        t
    } else {
        String::new()
    }
}

pub fn parse_pricing(md: &str) -> Pricing {
    static FEAT: LazyLock<Regex> = LazyLock::new(|| re(r"^(?:[-*+•✓✔]|[0-9]+\.)\s+(.+)"));
    let ls = lines(md);
    let mut plans: Vec<PricePlan> = vec![];
    for i in 0..ls.len() {
        let name = is_name(&ls[i]);
        if name.is_empty() {
            continue;
        }
        let mut price: Option<String> = None;
        let mut j = i + 1;
        while j < ls.len().min(i + 9) {
            if !is_name(&ls[j]).is_empty() {
                break;
            }
            price = price_of(&ls[j]).or_else(|| {
                let p = plain(&ls[j]);
                WORD_PRICE.is_match(&p).then_some(p)
            });
            if price.is_some() {
                break;
            }
            j += 1;
        }
        let Some(price) = price else { continue };
        let mut features = vec![];
        let mut k = j + 1;
        while k < ls.len() && features.len() < 30 {
            if !is_name(&ls[k]).is_empty() {
                break;
            }
            if let Some(m) = FEAT.captures(&ls[k]) {
                let f = plain(&m[1]);
                if !f.is_empty() && len16(&f) <= 160 {
                    features.push(f);
                }
            }
            k += 1;
        }
        let nm = plan_name(&name);
        if !plans
            .iter()
            .any(|p| p.name.to_lowercase() == nm.to_lowercase())
        {
            plans.push(PricePlan {
                name: nm,
                price,
                features,
            });
        }
    }
    let mut prices: Vec<String> = vec![];
    for p in ls.iter().filter_map(|l| price_of(l)) {
        if !prices.contains(&p) {
            prices.push(p);
        }
    }
    prices.truncate(20);
    plans.truncate(12);
    Pricing {
        plans,
        prices,
        text: slice16(&norm(&ls.join(" ")), 8000),
    }
}

pub fn diff_pricing(a: Option<&Pricing>, b: &Pricing) -> Vec<Found> {
    let Some(a) = a else { return vec![] };
    let mut out = vec![];
    let get = |ps: &[PricePlan], k: &str| ps.iter().find(|p| p.name.to_lowercase() == k).cloned();
    let shared: Vec<String> = b
        .plans
        .iter()
        .map(|p| p.name.to_lowercase())
        .filter(|k| get(&a.plans, k).is_some())
        .collect();
    if !a.plans.is_empty() && !b.plans.is_empty() && !shared.is_empty() {
        for k in &shared {
            let (Some(x), Some(y)) = (get(&a.plans, k), get(&b.plans, k)) else {
                continue;
            };
            if norm(&x.price) != norm(&y.price) {
                out.push(Found {
                    before: Some(x.price.clone()),
                    after: Some(y.price.clone()),
                    ..found(
                        "pricing",
                        format!("Pricing: {} went from {} to {}", y.name, x.price, y.price),
                    )
                });
            }
            let fa: HashSet<String> = x.features.iter().map(|f| norm(f)).collect();
            let fb: HashSet<String> = y.features.iter().map(|f| norm(f)).collect();
            let added: Vec<&String> = y
                .features
                .iter()
                .filter(|f| !fa.contains(&norm(f)))
                .collect();
            let gone: Vec<&String> = x
                .features
                .iter()
                .filter(|f| !fb.contains(&norm(f)))
                .collect();
            if (!added.is_empty() || !gone.is_empty())
                && !x.features.is_empty()
                && !y.features.is_empty()
                && added.len() + gone.len() <= 6.max(x.features.len())
            {
                let mut bits = vec![];
                if !added.is_empty() {
                    bits.push(format!(
                        "{} feature{} added",
                        added.len(),
                        if added.len() == 1 { "" } else { "s" }
                    ));
                }
                if !gone.is_empty() {
                    bits.push(format!("{} removed", gone.len()));
                }
                let join = |v: &[&String]| {
                    let s = v.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" · ");
                    (!s.is_empty()).then_some(s)
                };
                out.push(Found {
                    before: join(&gone),
                    after: join(&added),
                    ..found(
                        "pricing",
                        format!("Pricing: {} {}", y.name, bits.join(", ")),
                    )
                });
            }
        }
        for p in &b.plans {
            if get(&a.plans, &p.name.to_lowercase()).is_none() {
                out.push(Found {
                    after: Some(p.price.clone()),
                    ..found(
                        "pricing",
                        format!("Pricing: new plan {} ({})", p.name, p.price),
                    )
                });
            }
        }
        for p in &a.plans {
            if get(&b.plans, &p.name.to_lowercase()).is_none() {
                out.push(Found {
                    before: Some(p.price.clone()),
                    ..found("pricing", format!("Pricing: {} plan removed", p.name))
                });
            }
        }
        return out;
    }
    let sorted = |v: &[String]| {
        let mut v: Vec<&String> = v.iter().collect();
        v.sort_by(|x, y| x.encode_utf16().cmp(y.encode_utf16()));
        v.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
    };
    let (pa, pb) = (sorted(&a.prices), sorted(&b.prices));
    if !pa.is_empty() && !pb.is_empty() && pa != pb {
        return vec![Found {
            before: Some(pa),
            after: Some(pb),
            ..found("pricing", "Pricing: prices on the page changed".into())
        }];
    }
    if !a.text.is_empty() && !b.text.is_empty() && similar(&a.text, &b.text) < 0.75 {
        return vec![found("pricing", "Pricing page reworded".into())];
    }
    vec![]
}

// ---- Sitemap: new and removed pages ---------------------------------------------------------------------------------

/// JS `decodeURIComponent`; None where it would throw.
pub fn decode_uri_component(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// "https://www.x.com/Blog/a/?utm=1#top" → "x.com/blog/a"; None for addresses we don't watch.
pub fn norm_url(u: &str) -> Option<String> {
    static SKIP: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?i)/(?:tag|tags|category|categories|author|authors|page|feed|wp-content|wp-json|cdn-cgi|search)(?:/|$)|\.(?:xml|jpe?g|png|gif|webp|svg|pdf|zip|mp4)$",
        )
    });
    static NUM_END: LazyLock<Regex> = LazyLock::new(|| re(r"/[0-9]+$"));
    let x = url::Url::parse(u.trim()).ok()?;
    if !matches!(x.scheme(), "http" | "https") {
        return None;
    }
    let decoded = decode_uri_component(x.path())?;
    let path = decoded.trim_end_matches('/').to_lowercase();
    let path = if path.is_empty() {
        "/".to_owned()
    } else {
        path
    };
    if SKIP.is_match(&path) || (NUM_END.is_match(&path) && path.contains("/page/")) {
        return None;
    }
    let host = x.host_str()?.to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    Some(format!("{host}{}", if path == "/" { "" } else { &path }))
}
/// Addresses in a sitemap (or the child sitemaps in an index): (urls, children).
pub fn parse_sitemap(xml: &str) -> (Vec<String>, Vec<String>) {
    static LOC: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)<loc>\s*(?:<!\[CDATA\[)?\s*([^<\]]+?)\s*(?:\]\]>)?\s*</loc>"));
    static INDEX: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<sitemapindex"));
    let locs: Vec<String> = LOC
        .captures_iter(xml)
        .map(|m| m[1].replace("&amp;", "&").trim().to_owned())
        .collect();
    if INDEX.is_match(xml) {
        (vec![], locs)
    } else {
        (locs, vec![])
    }
}
fn path_of(k: &str) -> String {
    match k.find('/') {
        Some(i) if i > 0 => k[i..].to_owned(),
        _ if k.starts_with('/') => k.to_owned(),
        _ => "/".to_owned(),
    }
}

pub fn diff_pages(before: Option<&[String]>, after: &[String]) -> Vec<Found> {
    let Some(before) = before.filter(|b| !b.is_empty()) else {
        return vec![];
    };
    if after.is_empty() {
        return vec![];
    }
    let a: HashSet<&String> = before.iter().collect();
    let b: HashSet<&String> = after.iter().collect();
    let added: Vec<&String> = after.iter().filter(|u| !a.contains(u)).collect();
    let gone: Vec<&String> = before.iter().filter(|u| !b.contains(u)).collect();
    let list = |xs: &[&String]| {
        let mut s = xs
            .iter()
            .take(30)
            .map(|u| path_of(u))
            .collect::<Vec<_>>()
            .join("\n");
        if xs.len() > 30 {
            s.push_str(&format!("\n… and {} more", xs.len() - 30));
        }
        s
    };
    let mut out = vec![];
    if added.len() <= 10 {
        for u in &added {
            out.push(Found {
                url: Some(format!("https://{u}")),
                ..found("page", format!("New page: {}", path_of(u)))
            });
        }
    } else {
        out.push(Found {
            after: Some(list(&added)),
            ..found("page", format!("{} new pages", added.len()))
        });
    }
    if !gone.is_empty() && (gone.len() as f64) <= before.len() as f64 / 2.0 {
        if gone.len() <= 5 {
            for u in &gone {
                out.push(Found {
                    url: Some(format!("https://{u}")),
                    ..found("removed", format!("Page removed: {}", path_of(u)))
                });
            }
        } else {
            out.push(Found {
                before: Some(list(&gone)),
                ..found("removed", format!("{} pages removed", gone.len()))
            });
        }
    }
    out
}

/// A pricing page among the site's addresses: /pricing, /plans, /price (the shortest).
pub fn pricing_from(urls: &[String]) -> Option<String> {
    static R: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)/(?:pricing|plans|prices?|plans-and-pricing|pricing-plans)$"));
    let mut hits: Vec<&String> = urls
        .iter()
        .filter(|u| R.is_match(u.trim_end_matches('/')))
        .collect();
    hits.sort_by_key(|u| len16(u));
    hits.first().map(|s| (*s).clone())
}
/// A pricing link in the home page's markdown.
pub fn pricing_link(md: &str, origin: &str) -> Option<String> {
    static LINK: LazyLock<Regex> = LazyLock::new(|| re(r"\[([^\]]{2,40})\]\(([^)\s]+)"));
    static TEXT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)pric|plans"));
    static HREF: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)/(?:pricing|plans)(?-u:\b)"));
    let base = url::Url::parse(origin).ok()?;
    let bare = |h: &str| h.strip_prefix("www.").unwrap_or(h).to_owned();
    for m in LINK.captures_iter(md) {
        if !TEXT.is_match(&m[1]) && !HREF.is_match(&m[2]) {
            continue;
        }
        if let Ok(u) = base.join(&m[2])
            && bare(u.host_str().unwrap_or("")) == bare(base.host_str().unwrap_or(""))
        {
            return Some(u.to_string());
        }
    }
    None
}
/// A new page worth writing about: the words of its address ("/blog/vapt-for-saas" → "vapt for saas"); None otherwise.
pub fn idea_of(path: &str) -> Option<String> {
    static SECTION: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"/(?:blog|resources?|guides?|learn|articles?|insights|posts?|library|academy|glossary|compare|vs|alternatives?|solutions|use-cases)/",
        )
    });
    static EXT: LazyLock<Regex> = LazyLock::new(|| re(r"\.(?:html?|php|aspx?)$"));
    static SPLIT: LazyLock<Regex> = LazyLock::new(|| re(r"[-_]+"));
    static NUM: LazyLock<Regex> = LazyLock::new(|| re(r"^[0-9]+$"));
    static HASH: LazyLock<Regex> = LazyLock::new(|| re(r"^[a-f0-9]{8,}$"));
    let p = path.to_lowercase();
    let slug = p
        .split('/')
        .rfind(|s| !s.is_empty())
        .unwrap_or("")
        .to_owned();
    if !SECTION.is_match(&format!("{p}/")) && slug.split('-').count() < 3 {
        return None;
    }
    let slug = EXT.replace(&slug, "");
    let w: Vec<&str> = SPLIT
        .split(&slug)
        .filter(|x| !x.is_empty() && !NUM.is_match(x) && !HASH.is_match(x))
        .collect();
    (w.len() >= 2).then(|| w.into_iter().take(8).collect::<Vec<_>>().join(" "))
}
