//! The site's fonts and light/dark logos (Node `pipeline/site/style.ts`), from a free fetch of the home page and up to
//! 16 stylesheets (10 s, 1.5 MB each). Fonts: the first brand family on h1/h2 (heading) and body (body); pages only
//! load Google Fonts, so other fonts map to their closest Google match (kept in `from`). Logos: dark <picture> sources,
//! dark:/light pairs, file names, footer.
//!
//! Patterns with lookaround use fancy-regex on short strings only (selectors, file names, family names); scans over
//! whole pages use the linear-time regex crate.

use super::read::normalize_site_url;
use fancy_regex::Regex as Fancy;
use regex::Regex;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::LazyLock;
use std::time::Duration;

/// The browser the app says it is when reading a site (Node `site/style.ts`, `search/readiness.ts`, `search/sitemap.ts`):
/// sites that turn bots away still answer it.
pub const CHROME_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";
const MAX_CSS: usize = 16;
const MAX_BYTES: usize = 1_500_000;

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct From {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SiteFonts {
    pub head: String,
    pub body: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<From>,
}
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct SiteLogos {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dark: Option<String>,
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SiteStyle {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fonts: Option<SiteFonts>,
    pub logos: SiteLogos,
}
pub struct Home {
    pub html: String,
    pub css: Vec<String>,
    pub url: String,
}

fn re(p: &str) -> Regex {
    Regex::new(p).expect("constant regex")
}
fn fx(p: &str) -> Fancy {
    Fancy::new(p).expect("constant regex")
}
fn fm(r: &Fancy, s: &str) -> bool {
    r.is_match(s).unwrap_or(false)
}

// ---- fetching ------------------------------------------------------------------------------------------------------
fn bare(h: &str) -> String {
    let h = h.to_lowercase();
    h.strip_prefix("www.").map_or(h.clone(), str::to_owned)
}
fn same_site(url: &str, domain: &str) -> bool {
    let Ok(u) = url::Url::parse(url) else {
        return false;
    };
    let (h, d) = (bare(u.host_str().unwrap_or("")), bare(domain));
    h == d || h.ends_with(&format!(".{d}"))
}
/// A stylesheet may sit on a CDN: any public https host, never an IP or an internal name.
fn public_https(url: &str) -> bool {
    let Ok(u) = url::Url::parse(url) else {
        return false;
    };
    u.scheme() == "https"
        && u.port().is_none()
        && normalize_site_url(u.host_str().unwrap_or("")).is_ok()
}
async fn get(
    client: &reqwest::Client,
    url: &str,
    domain: &str,
    accept: &str,
    any_host: bool,
) -> Option<String> {
    let ok = |u: &str| {
        if any_host {
            public_https(u)
        } else {
            same_site(u, domain)
        }
    };
    if !ok(url) {
        return None;
    }
    let r = client
        .get(url)
        .header("user-agent", CHROME_UA)
        .header("accept", accept)
        .send()
        .await
        .ok()?;
    if !r.status().is_success() || !ok(r.url().as_str()) {
        return None;
    }
    let t = r.text().await.ok()?;
    Some(if t.len() > MAX_BYTES {
        super::read::slice16(&t, MAX_BYTES)
    } else {
        t
    })
}
fn client() -> reqwest::Client {
    // Redirects are followed, but every hop must stay a public address (checked again on the final URL).
    let policy = reqwest::redirect::Policy::custom(|a| {
        let u = a.url();
        let public = matches!(u.scheme(), "http" | "https")
            && normalize_site_url(u.host_str().unwrap_or("")).is_ok();
        if a.previous().len() > 5 || !public {
            a.stop()
        } else {
            a.follow()
        }
    });
    gtm_providers::http_builder()
        .timeout(Duration::from_secs(10))
        .redirect(policy)
        .build()
        .unwrap_or_default()
}
/// The home page (same site, redirects followed) and up to 16 of its stylesheets, the site's own first. Never fails.
pub async fn fetch_home(origin: &str, domain: &str) -> Option<Home> {
    let c = client();
    let url = format!("{}/", origin.trim_end_matches('/'));
    let html = get(
        &c,
        &url,
        domain,
        "text/html,application/xhtml+xml;q=0.9,*/*;q=0.8",
        false,
    )
    .await?;
    let all = stylesheet_hrefs(&html, &url);
    let hrefs: Vec<String> = all
        .iter()
        .filter(|h| same_site(h, domain))
        .chain(all.iter().filter(|h| !same_site(h, domain)))
        .take(MAX_CSS)
        .cloned()
        .collect();
    let css = futures::future::join_all(
        hrefs
            .iter()
            .map(|h| get(&c, h, domain, "text/css,*/*;q=0.1", true)),
    )
    .await
    .into_iter()
    .flatten()
    .collect();
    Some(Home { html, css, url })
}
/// Read the home page's fonts and logos. None when the page can't be fetched.
pub async fn read_site_style(origin: &str, domain: &str) -> Option<SiteStyle> {
    let home = fetch_home(origin, domain).await?;
    let brand = bare(domain).split('.').next().unwrap_or("").to_owned();
    Some(SiteStyle {
        fonts: fonts_from_html(&home.html, &home.css, &brand),
        logos: logos_from_html(&home.html, &home.url),
    })
}

// ---- html helpers --------------------------------------------------------------------------------------------------
pub fn attr(tag: &str, name: &str) -> String {
    let r = Regex::new(&format!(
        r#"(?i)\s{}\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))"#,
        regex::escape(name)
    ))
    .expect("attr regex");
    r.captures(tag)
        .and_then(|c| (1..4).find_map(|i| c.get(i)).map(|m| m.as_str().to_owned()))
        .unwrap_or_default()
}
fn decode_ent(s: &str) -> String {
    static X2F: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)&#x2F;"));
    let s = s
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'");
    X2F.replace_all(&s, "/").into_owned()
}
pub fn abs(u: &str, base: &str) -> String {
    let t = u.trim();
    if t.is_empty() || t == "#" {
        return String::new();
    }
    let Ok(b) = url::Url::parse(base) else {
        return String::new();
    };
    match b.join(&decode_ent(t)) {
        Ok(x) if x.scheme() == "http" || x.scheme() == "https" => x.to_string(),
        _ => String::new(),
    }
}
pub fn stylesheet_hrefs(html: &str, base: &str) -> Vec<String> {
    static LINK: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<link\b[^>]*>"));
    static GF: LazyLock<Regex> = LazyLock::new(|| re(r"fonts\.googleapis\.com|fonts\.bunny"));
    let mut out: Vec<String> = vec![];
    for m in LINK.find_iter(html) {
        let t = m.as_str();
        let rel = attr(t, "rel").to_lowercase();
        let as_ = attr(t, "as").to_lowercase();
        if !(rel.split_whitespace().any(|r| r == "stylesheet")
            || (rel == "preload" && as_ == "style"))
        {
            continue;
        }
        let h = abs(&attr(t, "href"), base);
        if !h.is_empty() && !GF.is_match(&h) && !out.contains(&h) {
            out.push(h);
        }
    }
    out
}

// ---- fonts ---------------------------------------------------------------------------------------------------------
fn key(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect()
}
static BY_KEY: LazyLock<HashMap<String, String>> = LazyLock::new(|| {
    let v: Value =
        serde_json::from_str(include_str!("../../data/google-fonts.json")).expect("google fonts");
    let mut m = HashMap::new();
    for f in v["fonts"].as_array().into_iter().flatten() {
        if let Some(name) = f["f"].as_str() {
            m.entry(key(name)).or_insert_with(|| name.to_owned());
        }
    }
    m
});
static SYSTEM: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)^(system-ui|-apple-system|blinkmacsystemfont|segoe ui( variable)?( text| display)?|helvetica( neue)?|arial|sans-serif|serif|monospace|cursive|fantasy|ui-sans-serif|ui-serif|ui-monospace|ui-rounded|emoji|math|fangsong|inherit|initial|unset|revert|revert-layer|var|apple color emoji|segoe ui emoji|segoe ui symbol|noto color emoji|oxygen-sans|droid sans|liberation sans|tahoma|verdana|geneva|lucida grande|lucida sans( unicode)?|sf pro( text| display)?|sfmono-regular|menlo|monaco|consolas|courier( new)?|times( new roman)?|georgia|arial black|impact|trebuchet ms|garamond|palatino( linotype)?|book antiqua|new york|-webkit-[a-z-]+|none|default|auto|normal)$",
    )
});
static STACK_ONLY: LazyLock<Regex> = LazyLock::new(|| {
    re(r"(?i)^(roboto|ubuntu|oxygen|cantarell|fira sans|noto sans|open sans|droid sans)$")
});
static ICON: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)(font ?awesome|fontawesome|\bfa[srlbd]?\b|material (icons|symbols)|materialicons|icomoon|dashicons|glyphicons|ionicons|feather|eicons|elementor|themify|linearicons|simple-line-icons|bootstrap-icons|remixicon|tabler-icons|icofont|fontello|\bicons?\b|swiper-icons|slick|socicon|genericons|et-?modules|wpzoom|bx(icons)?|lucide|phosphor|la-(solid|regular|brands)|line awesome|star(rating)?|woocommerce)",
    )
});

fn cap_first(w: &str) -> String {
    let mut c = w.chars();
    match c.next() {
        Some(f) if f.is_ascii_lowercase() => f.to_ascii_uppercase().to_string() + c.as_str(),
        Some(f) => f.to_string() + c.as_str(),
        None => String::new(),
    }
}

/// A family name as written in CSS → a clean display name, or "" when it isn't a brand font.
pub fn clean_family(raw: &str) -> String {
    static QUOTES: LazyLock<Regex> = LazyLock::new(|| re(r#"^["']|["']$"#));
    static NEXT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^__(.+?)(_Fallback)?_[0-9a-f]{6}$"));
    static FALLBACK: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)fallback$|^(adjusted|size-adjusted) "));
    static KEBAB: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^[a-z0-9]+([-_][a-z0-9]+)+$"));
    static VF: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(.{3,}?)(vf|variable)$"));
    static CAMEL: LazyLock<Regex> = LazyLock::new(|| re(r"([a-z])([A-Z])"));
    static WEIGHTS: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?i)\b(web ?font|web|webfont|wf|variable|vf|var|regular|roman|book|medium|semi ?bold|demi ?bold|bold|extra ?bold|black|heavy|light|extra ?light|thin|hairline|italic|text|display|pro|std|lt|otf|ttf|woff2?)\b",
        )
    });
    static WS: LazyLock<Regex> = LazyLock::new(|| re(r"\s+"));
    let mut f = QUOTES
        .replace_all(raw.trim(), "")
        .replace('\\', "")
        .trim()
        .to_owned();
    if f.is_empty() || f.to_lowercase().starts_with("var(") {
        return String::new();
    }
    if let Some(c) = NEXT.captures(&f) {
        if c.get(2).is_some() {
            return String::new();
        }
        f = c[1].replace('_', " ");
    }
    if FALLBACK.is_match(&f) || SYSTEM.is_match(&f) || ICON.is_match(&f) {
        return String::new();
    }
    if KEBAB.is_match(&f) && !f.chars().any(char::is_whitespace) {
        f = f
            .split(['-', '_'])
            .map(cap_first)
            .collect::<Vec<_>>()
            .join(" ");
    }
    f = VF.replace(&f, "$1").into_owned();
    if !f.chars().any(char::is_whitespace) && CAMEL.is_match(&f) {
        f = CAMEL.replace_all(&f, "$1 $2").into_owned();
    }
    if let Some(g) = BY_KEY.get(&key(&f)) {
        return g.clone();
    }
    // Weights and web suffixes that name a cut, not the family (kept when the name starts with one).
    let mut out = String::new();
    let mut last = 0;
    for m in WEIGHTS.find_iter(&f) {
        out.push_str(&f[last..m.start()]);
        if m.start() == 0 {
            out.push_str(m.as_str());
        }
        last = m.end();
    }
    out.push_str(&f[last..]);
    let f = WS.replace_all(&out, " ").trim().to_owned();
    if f.is_empty() {
        return String::new();
    }
    let f = f.split(' ').map(cap_first).collect::<Vec<_>>().join(" ");
    if SYSTEM.is_match(&f) || ICON.is_match(&f) {
        String::new()
    } else {
        f
    }
}

struct First {
    family: String,
    generic: Option<String>,
}
/// "Graphik Web, 'Helvetica Neue', sans-serif" → the first brand family, plus the generic at the end.
fn first_family(value: &str, vars: &[(String, String)], depth: u8) -> Option<First> {
    static IMP: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)!important"));
    static VAR: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)var\(\s*(--[\w-]+)\s*(?:,\s*([^()]*(?:\([^()]*\)[^()]*)*))?\)"));
    static HAS_VAR: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)var\("));
    static GENERIC: LazyLock<Regex> =
        LazyLock::new(|| re(r"^(serif|sans-serif|monospace|cursive|ui-serif|ui-monospace)$"));
    let mut v = IMP.replace_all(value, "").trim().to_owned();
    if depth < 4 && HAS_VAR.is_match(&v) {
        v = VAR
            .replace_all(&v, |c: &regex::Captures<'_>| {
                let n = c[1].to_lowercase();
                vars.iter()
                    .find(|(k, _)| *k == n)
                    .map(|x| x.1.clone())
                    .or_else(|| c.get(2).map(|m| m.as_str().to_owned()))
                    .unwrap_or_default()
            })
            .into_owned();
    }
    if depth < 4 && HAS_VAR.is_match(&v) {
        return first_family(&v, vars, depth + 1);
    }
    let parts: Vec<&str> = v
        .split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    let generic = parts
        .iter()
        .map(|p| p.replace(['"', '\''], "").to_lowercase())
        .find(|p| GENERIC.is_match(p));
    for (i, p) in parts.iter().enumerate() {
        let f = clean_family(p);
        if !f.is_empty() && (i == 0 || !STACK_ONLY.is_match(&f)) {
            return Some(First { family: f, generic });
        }
    }
    None
}
/// The family list inside a `font:` shorthand ("700 2rem/1.2 'X', sans-serif" → "'X', sans-serif").
fn shorthand_family(v: &str) -> String {
    static SH: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?i)(?:^|\s)(?:[\d.]+(?:px|rem|em|%|pt|vw|vh)|xx?-small|x?-?small|medium|x?x?-?large|larger|smaller|calc\([^)]*\)|clamp\([^)]*\)|var\([^)]*\))(?:\s*/\s*[^\s,]+)?\s+(.+)$",
        )
    });
    SH.captures(v).map(|c| c[1].to_owned()).unwrap_or_default()
}

struct Parsed {
    rules: Vec<(String, String)>,
    vars: Vec<(String, String)>,
    faces: Vec<String>,
}
/// Innermost CSS rules with a font family (media queries included), and every custom property.
fn parse_css(css: &str) -> Parsed {
    static COMMENT: LazyLock<Regex> = LazyLock::new(|| re(r"/\*[\s\S]*?\*/"));
    static RULE: LazyLock<Regex> = LazyLock::new(|| re(r"([^{}]*)\{([^{}]*)\}"));
    static LANG: LazyLock<Fancy> =
        LazyLock::new(|| fx(r#"(?i)\[lang[~|^$*]?=\s*["']?(?!en)[a-z]|:lang\((?!en)"#));
    static FACE_FAM: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)font-family\s*:\s*([^;]+)"));
    static DECL: LazyLock<Regex> = LazyLock::new(|| re(r"(--[\w-]+)\s*:\s*([^;]+)"));
    static ROOTISH: LazyLock<Regex> = LazyLock::new(|| re(r":root|html|body"));
    static FAM: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)(?:^|[;\s])font-family\s*:\s*([^;]+)"));
    static FONT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)(?:^|[;\s])font\s*:\s*([^;]+)"));
    let text = COMMENT.replace_all(css, "");
    let mut p = Parsed {
        rules: vec![],
        vars: vec![],
        faces: vec![],
    };
    for m in RULE.captures_iter(&text) {
        let sel = m[1].trim().to_owned();
        let body = &m[2];
        if fm(&LANG, &sel) {
            continue;
        }
        if sel.to_lowercase().starts_with("@font-face") {
            if let Some(f) = FACE_FAM
                .captures(body)
                .map(|c| clean_family(c[1].split(',').next().unwrap_or("")))
                .filter(|f| !f.is_empty())
                && !p.faces.contains(&f)
            {
                p.faces.push(f);
            }
            continue;
        }
        for d in DECL.captures_iter(body) {
            let k = d[1].to_lowercase();
            let v = d[2].trim().to_owned();
            match p.vars.iter_mut().find(|x| x.0 == k) {
                Some(x) => {
                    if ROOTISH.is_match(&sel) {
                        x.1 = v;
                    }
                }
                None => p.vars.push((k, v)),
            }
        }
        let fam = FAM
            .captures(body)
            .map(|c| c[1].to_owned())
            .unwrap_or_else(|| {
                shorthand_family(
                    &FONT
                        .captures(body)
                        .map(|c| c[1].to_owned())
                        .unwrap_or_default(),
                )
            });
        if !fam.is_empty() && !sel.is_empty() && !sel.starts_with('@') {
            p.rules.push((sel, fam));
        }
    }
    p
}

/// Google Fonts families named in <link> tags or @import lines.
pub fn google_families(text: &str) -> Vec<String> {
    static GF: LazyLock<Regex> =
        LazyLock::new(|| re(r#"(?i)fonts\.googleapis\.com/css2?\?([^"'\s)>]+)"#));
    let mut out: Vec<String> = vec![];
    for m in GF.captures_iter(text) {
        let q = decode_ent(&m[1]);
        for p in q.split('&') {
            let mut kv = p.splitn(3, '=');
            let (k, v) = (kv.next().unwrap_or(""), kv.next().unwrap_or(""));
            if k != "family" || v.is_empty() {
                continue;
            }
            let dec = urlencoding_decode(&v.replace('+', " "));
            for fam in dec.split('|') {
                let n = fam.split(':').next().unwrap_or("").trim().to_owned();
                if !n.is_empty() && !out.contains(&n) {
                    out.push(n);
                }
            }
        }
    }
    out
}
fn urlencoding_decode(s: &str) -> String {
    url::form_urlencoded::parse(format!("x={}", s.replace('+', "%2B")).as_bytes())
        .next()
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default()
}

static HEAD_SEL: LazyLock<Fancy> = LazyLock::new(|| {
    fx(
        r"(?i)(^|[\s>+~(])h[12](?![\w-])|\.[\w-]*(h1|h2|heading|headline|display|hero-?title)(?![a-z])",
    )
});
static MINOR_HEAD_SEL: LazyLock<Fancy> =
    LazyLock::new(|| fx(r"(?i)(^|[\s>+~(])h[3-6](?![\w-])|\.(heading|title)(?![\w-])"));
static BODY_SEL: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)^(html|body|:root|p|html body|body p)$"));
static HEAD_VAR: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)^--(font-?(family-?)?(heading|headings|display|title|head|headline)s?|(heading|display|title|headline)s?-?font(-?family)?)$",
    )
});
static BODY_VAR: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)^--(font-?(family-?)?(body|base|sans|text|primary|main|default|copy|paragraph)|(body|base|text|primary|main)-?font(-?family)?)$",
    )
});

/// A preloaded font file's name → its family ("InterVariable.woff2?v=4" → "Inter"); "" for hashed names.
pub fn font_file_family(href: &str) -> String {
    static EXT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\.(woff2?|ttf|otf|eot)$"));
    static HASHED: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^[0-9a-f]{8,}|[0-9a-f]{12,}"));
    static SHORT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^[\w]{1,3}-|^s\.|\.p$"));
    static CUT: LazyLock<Regex> = LazyLock::new(|| {
        re(r"(?i)[-_.](latin|ext|cyrillic|greek|subset|normal|italic|\d{3}|wght|opsz|v\d+).*$")
    });
    static VAR: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)(Variable|VF|Var)$"));
    static WEIGHT: LazyLock<Regex> = LazyLock::new(|| {
        re(r"(?i)[-_](Regular|Medium|Bold|SemiBold|Book|Light|Black|Roman|Text)$")
    });
    let path = href.split(['?', '#']).next().unwrap_or("");
    let last = path.rsplit('/').next().unwrap_or("");
    let name = url::form_urlencoded::parse(format!("x={}", last.replace('+', "%2B")).as_bytes())
        .next()
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default();
    let name = EXT.replace(&name, "").into_owned();
    if name.is_empty() || HASHED.is_match(&name) || SHORT.is_match(&name) {
        return String::new();
    }
    let base = CUT.replace(&name, "");
    let base = VAR.replace(&base, "");
    let base = WEIGHT.replace(&base, "");
    clean_family(&base)
}

/// Insertion-ordered weights (JS Map order decides ties).
#[derive(Default)]
struct Tally(Vec<(String, f64)>);
impl Tally {
    fn add(&mut self, f: &str, w: f64) {
        match self.0.iter_mut().find(|x| x.0 == f) {
            Some(x) => x.1 += w,
            None => self.0.push((f.to_owned(), w)),
        }
    }
    fn top(&self) -> Option<String> {
        let mut best: Option<&(String, f64)> = None;
        for x in &self.0 {
            if best.is_none_or(|b| x.1 > b.1) {
                best = Some(x);
            }
        }
        best.map(|b| b.0.clone())
    }
}

/// The site's heading and body fonts from its HTML and stylesheets (already fetched). None when nothing usable.
pub fn fonts_from_html(html: &str, sheets: &[String], brand: &str) -> Option<SiteFonts> {
    static STYLE: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<style\b[^>]*>([\s\S]*?)</style>"));
    static BODY_T: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<body\b[^>]*>"));
    static HTML_T: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<html\b[^>]*>"));
    static H1_T: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<h1\b[^>]*>"));
    static H2_T: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<h2\b[^>]*>"));
    static H12: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^h[12]$"));
    static BH: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(body|html)$"));
    static CLS: LazyLock<Regex> = LazyLock::new(|| re(r"^\.((?:\\.|[\w-])+)$"));
    static FAM: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)font-family\s*:\s*([^;]+)"));
    static LINK: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<link\b[^>]*>"));
    static AS_FONT: LazyLock<Regex> = LazyLock::new(|| re(r#"(?i)\bas\s*=\s*["']?font"#));
    let inline: Vec<String> = STYLE.captures_iter(html).map(|c| c[1].to_owned()).collect();
    let all: Vec<String> = inline.into_iter().chain(sheets.iter().cloned()).collect();
    let parsed: Vec<Parsed> = all.iter().map(|c| parse_css(c)).collect();
    let mut vars: Vec<(String, String)> = vec![];
    for p in &parsed {
        for (k, v) in &p.vars {
            if !vars.iter().any(|x| &x.0 == k) {
                vars.push((k.clone(), v.clone()));
            }
        }
    }
    let rules: Vec<&(String, String)> = parsed.iter().flat_map(|p| p.rules.iter()).collect();
    let mut faces: Vec<String> = vec![];
    for f in parsed.iter().flat_map(|p| p.faces.iter()) {
        if !faces.contains(f) {
            faces.push(f.clone());
        }
    }
    let google = google_families(&format!("{html}\n{}", all.join("\n")));
    let (mut head, mut body, mut seen) = (Tally::default(), Tally::default(), Tally::default());
    let mut generic: Vec<(String, String)> = vec![];
    let mut add = |t: &mut Tally, value: &str, w: f64| {
        if let Some(f) = first_family(value, &vars, 0) {
            t.add(&f.family, w);
            if let Some(g) = f.generic
                && !generic.iter().any(|x| x.0 == f.family)
            {
                generic.push((f.family, g));
            }
        }
    };
    let tag_classes = |r: &Regex| -> Vec<String> {
        r.find(html)
            .map(|t| {
                attr(t.as_str(), "class")
                    .split_whitespace()
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    };
    let body_cls: Vec<String> = tag_classes(&BODY_T)
        .into_iter()
        .chain(tag_classes(&HTML_T))
        .collect();
    let head_cls: Vec<String> = tag_classes(&H1_T)
        .into_iter()
        .chain(tag_classes(&H2_T))
        .collect();
    for (sel, family) in &rules {
        for s0 in sel.split(',') {
            let s = s0.trim();
            if s.is_empty() {
                continue;
            }
            add(&mut seen, family, 1.);
            if fm(&HEAD_SEL, s) {
                add(&mut head, family, if H12.is_match(s) { 4. } else { 2. });
            } else if fm(&MINOR_HEAD_SEL, s) {
                add(&mut head, family, 0.5);
            }
            if BODY_SEL.is_match(s) {
                add(&mut body, family, if BH.is_match(s) { 4. } else { 2. });
            }
            if let Some(cls) = CLS.captures(s).map(|c| c[1].replace('\\', "")) {
                if body_cls.contains(&cls) {
                    add(&mut body, family, 5.);
                }
                if head_cls.contains(&cls) {
                    add(&mut head, family, 5.);
                }
            }
        }
    }
    for (r, is_body) in [(&*BODY_T, true), (&*H1_T, false)] {
        let st = r
            .find(html)
            .map(|t| attr(t.as_str(), "style"))
            .unwrap_or_default();
        if let Some(fam) = FAM.captures(&st).map(|c| decode_ent(&c[1])) {
            add(if is_body { &mut body } else { &mut head }, &fam, 5.);
        }
    }
    for (k, v) in vars.clone() {
        if HEAD_VAR.is_match(&k) {
            add(&mut head, &v, 1.5);
        } else if BODY_VAR.is_match(&k) {
            add(&mut body, &v, 1.);
        }
    }
    let loaded = |f: &str| {
        faces.iter().any(|x| x == f) || google.iter().any(|g| g.to_lowercase() == f.to_lowercase())
    };
    for t in [&mut head, &mut body] {
        for x in t.0.iter_mut() {
            if loaded(&x.0) {
                x.1 *= 1.5;
            }
        }
    }
    let preloaded: Vec<String> = LINK
        .find_iter(html)
        .map(|m| m.as_str())
        .filter(|t| AS_FONT.is_match(t))
        .map(|t| font_file_family(&attr(t, "href")))
        .filter(|f| !f.is_empty())
        .collect();
    let mut b = body.top();
    let mut h = head.top();
    if b.is_none() {
        b = seen
            .top()
            .or_else(|| google.first().cloned())
            .or_else(|| preloaded.first().cloned())
            .or_else(|| faces.first().cloned());
    }
    if h.is_none() {
        h.clone_from(&b);
    }
    if b.is_none() {
        b.clone_from(&h);
    }
    let (h, b) = (h?, b?);
    let gen_of = |f: &str| generic.iter().find(|x| x.0 == f).map(|x| x.1.clone());
    let (hh, bb) = (
        to_google(&h, gen_of(&h).as_deref(), brand),
        to_google(&b, gen_of(&b).as_deref(), brand),
    );
    let from = From {
        head: hh.1,
        body: bb.1,
    };
    let has = from.head.is_some() || from.body.is_some();
    Some(SiteFonts {
        head: hh.0,
        body: bb.0,
        from: has.then_some(from),
    })
}

// ---- Google Fonts match --------------------------------------------------------------------------------------------
static CLOSEST: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    [
        (r"^(helvetica|neue haas|haas grot|nhaas|aktiv grotesk|suisse|sohne|söhne|soehne|untitled sans|basis grotesque|founders grotesk|graphik|neue montreal|pp neue montreal|abc diatype|diatype|gt america|universal sans|sf|san francisco|apple)", "Inter"),
        (r"^(circular|lineto circular|cerebri|euclid circular|gt walsheim|walsheim|tt commons|tt norms|matter|gilmer)", "DM Sans"),
        (r"^(proxima|gotham|montserrat|metropolis|brandon)", "Montserrat"),
        (r"^(avenir|nunito|museo sans|mark( pro)?|ff mark|futura pt|brown)", "Nunito Sans"),
        (r"^(futura|century gothic|twentieth|jost|kumbh)", "Jost"),
        (r"^(gilroy|tt hoves|axiforma|sharp sans|hk grotesk|satoshi|general sans|cabinet grotesk|clash grotesk|switzer)", "Plus Jakarta Sans"),
        (r"^(aeonik|manrope|object sans|ginto|everett|sequel|apercu|maison neue|national|calibre|post grotesk|favorit|rework|haffer|geomanist|figtree|rethink)", "Manrope"),
        (r"^(din|ff din|d-din|bahnschrift|eurostile|barlow)", "Barlow"),
        (r"^(segoe|frutiger|myriad|source sans|open sans|lucida)", "Open Sans"),
        (r"^(gt sectra|tiempos|canela|signifier|freight|lyon|domaine|ogg|recoleta|editorial new|pp editorial|reckless|gt super|chronicle|mercury|miller|publico|kepler)", "Playfair Display"),
        (r"^(georgia|times|charter|minion|caslon|garamond|sabon|baskerville|tiempos text|source serif)", "Source Serif 4"),
        (r"^(sf mono|menlo|monaco|consolas|courier|gt america mono|berkeley mono|jetbrains|fira code|ibm plex mono|söhne mono|sohne mono|apercu mono|geist mono)", "JetBrains Mono"),
        (r"^(geist)", "Geist"),
    ]
    .into_iter()
    .map(|(p, f)| (re(p), f))
    .collect()
});

/// A family on Google Fonts as is, else its closest Google Font and the original ("Closest match to …").
pub fn to_google(family: &str, generic: Option<&str>, brand: &str) -> (String, Option<String>) {
    static PREFIX: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)^(pp|twk|abc|gt|tt|ff|hk|ivy|nb)\s+"));
    static SUFFIX: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\s+(var|vf|v\d)$"));
    static CUT_WORD: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(sans|display|text|variable)$"));
    static SERIFISH: LazyLock<Regex> = LazyLock::new(|| re(r"serif|sectra|tiempos"));
    static MONO: LazyLock<Regex> = LazyLock::new(|| re(r"mono|code"));
    if let Some(e) = BY_KEY.get(&key(family)) {
        return (e.clone(), None);
    }
    let words: Vec<&str> = family.split_whitespace().collect();
    if words.len() > 1 {
        let rest = key(&words[1..].join(" "));
        if !brand.is_empty()
            && key(words[0]) == key(brand)
            && let Some(g) = BY_KEY.get(&rest)
        {
            return (g.clone(), None);
        }
        if CUT_WORD.is_match(words[words.len() - 1])
            && let Some(g) = BY_KEY.get(&key(&words[..words.len() - 1].join(" ")))
        {
            return (g.clone(), None);
        }
    }
    let stripped = SUFFIX.replace(&PREFIX.replace(family, ""), "").into_owned();
    if let Some(e) = BY_KEY.get(&key(&stripped)) {
        return (e.clone(), None);
    }
    let low = family.to_lowercase();
    let hit = CLOSEST.iter().find(|(r, _)| r.is_match(&low)).map(|x| x.1);
    let fallback = if generic == Some("serif")
        || generic == Some("ui-serif")
        || (SERIFISH.is_match(&low) && !low.contains("sans"))
    {
        "Source Serif 4"
    } else if generic == Some("monospace") || generic == Some("ui-monospace") || MONO.is_match(&low)
    {
        "JetBrains Mono"
    } else {
        "Inter"
    };
    let pick = hit
        .filter(|h| BY_KEY.contains_key(&key(h)))
        .unwrap_or(fallback);
    (pick.to_owned(), Some(family.to_owned()))
}

// ---- logos ---------------------------------------------------------------------------------------------------------
static FOR_DARK: LazyLock<Fancy> = LazyLock::new(|| {
    fx(
        r"(?i)(white|wht|inverse|invert(ed)?|reverse(d)?|negative|knock-?out|on-?dark|for-?dark|dark-?bg|dark-?mode|darkmode|logo[-_.]?light|light[-_.]?logo|[-_]light(?=[-_.]|$)|[-_]lt(?=[-_.]|$)|[-_]neg(?=[-_.]|$)|[-_]w(?=\.))",
    )
});
static LOGOISH: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)logo|brand|wordmark|logotype"));

#[derive(Clone)]
struct Img {
    src: String,
    cls: String,
    alt: String,
    picture_dark: Option<String>,
    home: bool,
}
fn first_src(srcset: &str) -> String {
    srcset
        .split(',')
        .next()
        .unwrap_or("")
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_owned()
}
/// Pictures inside links to the home page (the usual logo link).
fn home_srcs(chunk: &str, base: &str) -> Vec<String> {
    static A: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<a\b([^>]*)>([\s\S]*?)</a>"));
    static IMG: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<img\b[^>]*>"));
    static QH: LazyLock<Regex> = LazyLock::new(|| re(r"[?#].*$"));
    static LOCALE: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)^https?://[^/]+/[a-z]{2}(-[a-z]{2})?/?$"));
    let Ok(b) = url::Url::parse(base) else {
        return vec![];
    };
    let origin = b.origin().ascii_serialization();
    let mut out = vec![];
    for m in A.captures_iter(chunk) {
        let href = abs(&attr(&format!("<a{}>", &m[1]), "href"), base);
        let href = QH.replace(&href, "").into_owned();
        if href != format!("{origin}/") && href != origin && !LOCALE.is_match(&href) {
            continue;
        }
        for im in IMG.find_iter(&m[2]) {
            let t = im.as_str();
            let s = attr(t, "src");
            let u = abs(
                if s.is_empty() {
                    first_src(&attr(t, "srcset"))
                } else {
                    s
                }
                .as_str(),
                base,
            );
            if !u.is_empty() && !out.contains(&u) {
                out.push(u);
            }
        }
    }
    out
}
fn imgs_in(chunk: &str, base: &str) -> Vec<Img> {
    static PICTURE: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<picture\b[\s\S]*?</picture>"));
    static SOURCE: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<source\b[^>]*>"));
    static DARK_MEDIA: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)prefers-color-scheme\s*:\s*dark"));
    static IMG: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<img\b[^>]*>"));
    static DATA: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^data:"));
    let home = home_srcs(chunk, base);
    let mut out = vec![];
    for m in PICTURE.find_iter(chunk) {
        let p = m.as_str();
        let dk = SOURCE
            .find_iter(p)
            .map(|s| s.as_str())
            .find(|s| DARK_MEDIA.is_match(&attr(s, "media")));
        let Some(im) = IMG.find(p).map(|x| x.as_str()) else {
            continue;
        };
        let s = attr(im, "src");
        let src = abs(
            if s.is_empty() {
                first_src(&attr(im, "srcset"))
            } else {
                s
            }
            .as_str(),
            base,
        );
        let dsrc = dk
            .map(|d| abs(&first_src(&attr(d, "srcset")), base))
            .unwrap_or_default();
        if !src.is_empty() {
            out.push(Img {
                home: home.contains(&src),
                src,
                cls: attr(im, "class"),
                alt: attr(im, "alt"),
                picture_dark: (!dsrc.is_empty()).then_some(dsrc),
            });
        }
    }
    let rest = PICTURE.replace_all(chunk, "");
    for m in IMG.find_iter(&rest) {
        let t = m.as_str();
        let raw = attr(t, "src");
        let lazy = Some(attr(t, "data-src"))
            .filter(|x| !x.is_empty())
            .unwrap_or_else(|| attr(t, "data-lazy-src"));
        let pick = if !raw.is_empty() && !DATA.is_match(&raw) {
            raw
        } else if !lazy.is_empty() {
            lazy
        } else {
            first_src(&attr(t, "srcset"))
        };
        let src = abs(&pick, base);
        if !src.is_empty() {
            out.push(Img {
                home: home.contains(&src),
                src,
                cls: format!("{} {}", attr(t, "class"), attr(t, "id")),
                alt: attr(t, "alt"),
                picture_dark: None,
            });
        }
    }
    out.iter()
        .filter(|i| i.home)
        .chain(out.iter().filter(|i| !i.home))
        .cloned()
        .collect()
}
fn file_of(u: &str) -> String {
    match url::Url::parse(u) {
        Ok(x) => {
            let last = x.path().rsplit('/').next().unwrap_or("").to_owned();
            url::form_urlencoded::parse(format!("x={}", last.replace('+', "%2B")).as_bytes())
                .next()
                .map(|(_, v)| v.into_owned())
                .unwrap_or(last)
        }
        Err(_) => u.to_owned(),
    }
}
fn is_logo(i: &Img) -> bool {
    i.home
        || LOGOISH.is_match(&file_of(&i.src))
        || LOGOISH.is_match(&i.cls)
        || i.alt.to_lowercase().contains("logo")
}
fn same_file(a: &str, b: &str) -> bool {
    file_of(a) == file_of(b) || a == b
}
/// `<header …</header>` and `<nav …</nav>` blocks in page order (JS: /<(header|nav)\b[\s\S]*?<\/\1>/gi).
fn header_blocks(body: &str) -> Vec<String> {
    let low = body.to_ascii_lowercase();
    let mut out = vec![];
    let mut i = 0;
    while i < low.len() {
        let next = ["<header", "<nav"]
            .iter()
            .filter_map(|t| low[i..].find(t).map(|p| (i + p, *t)))
            .min_by_key(|x| x.0);
        let Some((at, tag)) = next else { break };
        let after = at + tag.len();
        let boundary = low[after..]
            .chars()
            .next()
            .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'));
        if !boundary {
            i = after;
            continue;
        }
        let close = format!("</{}>", &tag[1..]);
        match low[after..].find(&close) {
            Some(p) => {
                let end = after + p + close.len();
                out.push(body[at..end].to_owned());
                i = end;
            }
            None => i = after,
        }
    }
    out
}

/// The site's logo for light backgrounds and, when it has one, for dark backgrounds.
pub fn logos_from_html(html: &str, base: &str) -> SiteLogos {
    static SCRIPT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<script\b[\s\S]*?</script>"));
    static NOSCRIPT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<noscript\b[\s\S]*?</noscript>"));
    static NS_TAG: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)</?noscript[^>]*>"));
    static FOOTER: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)<footer\b([^>]*)>([\s\S]*?)</footer>"));
    static FOOT_DARK: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?i)(dark|black|inverse|bg-(gray|slate|zinc|neutral|stone)-(8|9)\d\d|bg-black|navy|night|midnight)",
        )
    });
    static DARK_CLS: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?i)(^|\s)(dark:(block|inline|flex|inline-block)|only-dark|dark-only|show-dark|logo--dark-mode|is-dark)(\s|$)",
        )
    });
    static HIDDEN: LazyLock<Regex> = LazyLock::new(|| re(r"\bhidden\b"));
    static LIGHT_CLS: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)(^|\s)(dark:hidden|only-light|light-only|show-light)(\s|$)"));
    static WORD_DARK: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)\b(white|inverse|reverse|light)\b"));
    let body = SCRIPT.replace_all(html, "");
    let body = NOSCRIPT
        .replace_all(&body, |c: &regex::Captures<'_>| {
            NS_TAG.replace_all(&c[0], "").into_owned()
        })
        .into_owned();
    let blocks = header_blocks(&body);
    let header = if blocks.is_empty() {
        super::read::slice16(&body, body.encode_utf16().count() / 4)
    } else {
        blocks.join("\n")
    };
    let foot_m = FOOTER.captures(&body);
    let foot_dark = foot_m
        .as_ref()
        .is_some_and(|f| FOOT_DARK.is_match(&attr(&format!("<x{}>", &f[1]), "class")));
    let head: Vec<Img> = imgs_in(&header, base).into_iter().filter(is_logo).collect();
    let foot: Vec<Img> = foot_m
        .as_ref()
        .map(|f| imgs_in(&f[0], base).into_iter().filter(is_logo).collect())
        .unwrap_or_default();
    let mut out = SiteLogos::default();
    if let Some(p) = head.iter().find(|i| i.picture_dark.is_some()) {
        return SiteLogos {
            light: Some(p.src.clone()),
            dark: p.picture_dark.clone(),
        };
    }
    let dark_cls = |i: &Img| {
        DARK_CLS.is_match(&i.cls)
            || (HIDDEN.is_match(&i.cls)
                && i.cls.contains("dark:")
                && !i.cls.contains("dark:hidden"))
    };
    let light_cls = |i: &Img| LIGHT_CLS.is_match(&i.cls);
    let for_dark =
        |i: &Img| dark_cls(i) || fm(&FOR_DARK, &file_of(&i.src)) || WORD_DARK.is_match(&i.cls);
    // Node: forLight(i) = lightCls(i) || !forDark(i) (its file-name test is always or'd with true).
    let for_light = |i: &Img| light_cls(i) || !for_dark(i);
    out.light = head
        .iter()
        .find(|i| light_cls(i))
        .or_else(|| head.iter().find(|i| for_light(i) && !for_dark(i)))
        .map(|i| i.src.clone());
    out.dark = head
        .iter()
        .find(|i| dark_cls(i))
        .or_else(|| head.iter().find(|i| for_dark(i)))
        .or_else(|| {
            foot.iter()
                .find(|i| for_dark(i) && out.light.as_ref().is_none_or(|l| !same_file(&i.src, l)))
        })
        .or_else(|| {
            if foot_dark {
                foot.iter()
                    .find(|i| out.light.as_ref().is_none_or(|l| !same_file(&i.src, l)))
            } else {
                None
            }
        })
        .map(|i| i.src.clone());
    if out.light.is_none() {
        out.light = foot.iter().find(|i| !for_dark(i)).map(|i| i.src.clone());
    }
    if let (Some(d), Some(l)) = (&out.dark, &out.light)
        && same_file(d, l)
    {
        out.dark = None;
    }
    out
}
