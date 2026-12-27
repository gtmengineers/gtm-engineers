//! Every page on the company's site, from its sitemaps (Node `pipeline/search/sitemap.ts` and `site-pages.ts`):
//! Search Console's list, robots.txt `Sitemap:` lines, then /sitemap.xml and /sitemap_index.xml; plus Bing's submitted
//! sitemaps. Index files followed 2 levels, 20 files and 2,000 pages at most, same site only, .gz unpacked, 10 s a
//! request. Free. Kept per company for 24 hours.

use super::Search;
use crate::site::style::CHROME_UA as UA;
/// The Search Console property check's own words (Node `gsc-report.ts` propertyCheck).
const SITE_CHECK_UA: &str = "Mozilla/5.0 (compatible; GTM Engineers site check)";
use crate::toolkit::js;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::sync::LazyLock;
use std::time::{Duration, Instant};

pub const MAX_URLS: usize = 2000;
pub const MAX_FILES: usize = 20;
const MAX_DEPTH: usize = 2;
const DAY_MS: i64 = 86_400_000;
static NOT_A_PAGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\.(jpe?g|png|gif|webp|svg|avif|ico|pdf|docx?|xlsx?|pptx?|zip|mp4|mov|mp3|css|js|json|xml|txt|rss)(\?|$)").expect("re")
});

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SitemapInfo {
    pub url: String,
    pub from: String,
    pub pages: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub submitted: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indexed: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_read: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SitePages {
    pub site: String,
    pub urls: Vec<String>,
    pub sitemaps: Vec<SitemapInfo>,
    pub at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_bing: Option<usize>,
}

// ---- urls ---------------------------------------------------------------------------------------------------------
/// The bare host: no scheme, no www., no path, lower case. "sc-domain:x.com" → "x.com".
pub fn bare_host(s: &str) -> String {
    let t = js::trim(s);
    let t = if t.len() >= 10 && t[..10].eq_ignore_ascii_case("sc-domain:") {
        &t[10..]
    } else {
        t
    };
    super::quality::host_of(t)
}
pub fn same_site(url: &str, site: &str) -> bool {
    let a = bare_host(url);
    !a.is_empty() && a == bare_host(site)
}
static TRAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/+$").expect("re"));
static HTML: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\.html?$").expect("re"));
static INDEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)/index$").expect("re"));
/// One key per page: host without www, path without the trailing slash, ".html" or "/index", query kept.
pub fn page_key(u: &str) -> String {
    match url::Url::parse(u) {
        Ok(x) => {
            let h = x.host_str().unwrap_or("").to_lowercase();
            let h = h.strip_prefix("www.").unwrap_or(&h);
            let p = TRAIL.replace(x.path(), "");
            let p = HTML.replace(&p, "");
            let p = INDEX.replace(&p, "");
            format!(
                "{h}{p}{}",
                x.query().map(|q| format!("?{q}")).unwrap_or_default()
            )
        }
        Err(_) => u.to_lowercase(),
    }
}
/// The site's own origin for reading its files.
pub fn origin(s: &Search, site: &str) -> String {
    if let Some(o) = &s.test_origin {
        return o.clone();
    }
    let t = js::trim(site);
    if super::quality::has_scheme(t)
        && let Ok(u) = url::Url::parse(t)
    {
        return u.origin().ascii_serialization();
    }
    format!("https://{}", bare_host(t))
}

// ---- parsing ------------------------------------------------------------------------------------------------------
static CDATA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^<!\[CDATA\[|\]\]>$").expect("re"));
fn decode(s: &str) -> String {
    let s = CDATA.replace_all(s, "");
    js::trim(
        &s.replace("&amp;", "&")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&apos;", "'"),
    )
    .to_owned()
}
static IS_INDEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)<sitemapindex[\s>]").expect("re"));
static IS_URLSET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<urlset[\s>]").expect("re"));
static INDEX_LOC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<sitemap\b[^>]*>.*?<loc>\s*(.*?)\s*</loc>").expect("re"));
static URL_LOC: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<url\b[^>]*>.*?<loc>\s*(.*?)\s*</loc>").expect("re"));
static HTTP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^https?://").expect("re"));
static HTTP_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^https?://\S+$").expect("re"));

/// A sitemap file → its kind ("index" | "urlset") and the addresses in it. Plain-text sitemaps work too.
pub fn parse_sitemap(t: &str) -> (&'static str, Vec<String>) {
    let locs = |r: &Regex| -> Vec<String> {
        r.captures_iter(t)
            .map(|m| decode(&m[1]))
            .filter(|x| HTTP.is_match(x))
            .collect()
    };
    if IS_INDEX.is_match(t) {
        return ("index", locs(&INDEX_LOC));
    }
    if IS_URLSET.is_match(t) {
        return ("urlset", locs(&URL_LOC));
    }
    if js::trim(t).starts_with('<') {
        return ("urlset", vec![]);
    }
    (
        "urlset",
        t.split('\n')
            .map(|l| js::trim(l.strip_suffix('\r').unwrap_or(l)).to_owned())
            .filter(|l| HTTP_LINE.is_match(l))
            .collect(),
    )
}
static ROBOTS_SM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?im)^\s*sitemap\s*:\s*(\S+)").expect("re"));
/// robots.txt → its `Sitemap:` addresses.
pub fn robots_sitemaps(text: &str) -> Vec<String> {
    ROBOTS_SM
        .captures_iter(text)
        .map(|m| m[1].to_owned())
        .filter(|x| HTTP.is_match(x))
        .collect()
}
/// Words in a page's address: "/blog/contract-review-checklist/" → ["contract", "review", "checklist"].
pub fn slug_words(u: &str) -> Vec<String> {
    let path = url::Url::parse(u)
        .map(|x| x.path().to_owned())
        .unwrap_or_else(|_| u.to_owned());
    let p = TRAIL.replace(&path, "");
    let last = p.rsplit('/').next().unwrap_or("");
    let last = percent_decode(last);
    static EXT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\.[a-z]+$").expect("re"));
    let last = EXT.replace(&last, "").to_lowercase();
    static SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-z0-9]+").expect("re"));
    SPLIT
        .split(&last)
        .filter(|x| !x.is_empty())
        .map(str::to_owned)
        .collect()
}
/// `decodeURIComponent`, keeping the text as is when it isn't valid.
pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = b
                .get(i + 1..i + 3)
                .and_then(|h| std::str::from_utf8(h).ok())
                .and_then(|h| u8::from_str_radix(h, 16).ok());
            match h {
                Some(v) => {
                    out.push(v);
                    i += 3;
                    continue;
                }
                None => return s.to_owned(),
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_owned())
}

// ---- fetching -----------------------------------------------------------------------------------------------------
pub struct Got {
    pub status: u16,
    pub url: String,
    pub text: String,
    pub bytes: usize,
    pub ms: u64,
    pub ttfb: u64,
    pub hops: usize,
    pub headers: Option<reqwest::header::HeaderMap>,
}
impl Got {
    pub fn none(url: &str, hops: usize) -> Self {
        Got {
            status: 0,
            url: url.into(),
            text: String::new(),
            bytes: 0,
            ms: 0,
            ttfb: 0,
            hops,
            headers: None,
        }
    }
    pub fn ok(&self) -> bool {
        (200..300).contains(&self.status)
    }
    pub fn header(&self, k: &str) -> Option<String> {
        self.headers
            .as_ref()?
            .get(k)?
            .to_str()
            .ok()
            .map(str::to_owned)
    }
}
pub struct GetOpts<'a> {
    pub ua: &'a str,
    pub accept: &'a str,
    pub body: bool,
    pub max_bytes: usize,
    pub max_hops: usize,
}
impl Default for GetOpts<'_> {
    fn default() -> Self {
        GetOpts {
            ua: UA,
            accept: "text/html,application/xhtml+xml,text/plain;q=0.9,*/*;q=0.8",
            body: true,
            max_bytes: 3_000_000,
            max_hops: 5,
        }
    }
}
/// GET a public file on the site with redirects followed by hand, staying on the site. Never fails.
pub async fn get(s: &Search, url: &str, site: &str, o: &GetOpts<'_>) -> Got {
    let mut cur = url.to_owned();
    for hops in 0..=o.max_hops {
        if !same_site(&cur, site) || !s.public_ok(&cur) {
            return Got::none(&cur, hops);
        }
        let t0 = Instant::now();
        let r = s
            .http
            .get(&cur)
            .header("user-agent", o.ua)
            .header("accept", o.accept)
            .header("cache-control", "no-store")
            .timeout(Duration::from_secs(10))
            .send()
            .await;
        let Ok(r) = r else {
            return Got::none(&cur, hops);
        };
        let ttfb = t0.elapsed().as_millis() as u64;
        let status = r.status().as_u16();
        let loc = r
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        if (300..400).contains(&status)
            && let Some(loc) = loc
        {
            match url::Url::parse(&cur).and_then(|b| b.join(&loc)) {
                Ok(n) => {
                    cur = n.to_string();
                    continue;
                }
                Err(_) => return Got::none(&cur, hops),
            }
        }
        let headers = r.headers().clone();
        let (mut text, mut bytes) = (String::new(), 0);
        if o.body
            && let Ok(b) = r.bytes().await
        {
            bytes = b.len();
            let raw: Vec<u8> = if b.len() > 2 && b[0] == 0x1f && b[1] == 0x8b {
                let mut d = flate2::read::GzDecoder::new(&b[..]);
                let mut v = vec![];
                if d.read_to_end(&mut v).is_ok() {
                    v
                } else {
                    b.to_vec()
                }
            } else {
                b.to_vec()
            };
            text = String::from_utf8_lossy(&raw[..raw.len().min(o.max_bytes)]).into_owned();
        }
        return Got {
            status,
            url: cur,
            text,
            bytes,
            ms: t0.elapsed().as_millis() as u64,
            ttfb,
            hops,
            headers: Some(headers),
        };
    }
    Got::none(&cur, o.max_hops + 1)
}
/// The address a page ends up at after redirects (any host), or None when it can't be read.
pub async fn follow(s: &Search, start: &str, timeout_s: u64) -> Option<String> {
    let mut cur = start.to_owned();
    for _ in 0..10 {
        if !s.public_ok(&cur) {
            return None;
        }
        let r = s
            .http
            .get(&cur)
            .header("user-agent", SITE_CHECK_UA)
            .timeout(Duration::from_secs(timeout_s))
            .send()
            .await
            .ok()?;
        let st = r.status().as_u16();
        match r.headers().get("location").and_then(|v| v.to_str().ok()) {
            Some(loc) if (300..400).contains(&st) => {
                cur = url::Url::parse(&cur).ok()?.join(loc).ok()?.to_string()
            }
            _ => return Some(cur),
        }
    }
    Some(cur)
}
fn sitemap_opts() -> GetOpts<'static> {
    GetOpts {
        accept: "application/xml,text/xml,text/plain,*/*;q=0.8",
        max_bytes: usize::MAX,
        max_hops: 10,
        ..Default::default()
    }
}

/// The sitemaps Search Console knows for this property, with Google's counts. Empty when not connected.
async fn console_sitemaps(s: &Search, company: &str, property: &str) -> Vec<SitemapInfo> {
    let Ok(data) = s
        .run_tool(
            company,
            "search-console",
            "GOOGLE_SEARCH_CONSOLE_LIST_SITEMAPS",
            &json!({ "site_url": property }),
        )
        .await
    else {
        return vec![];
    };
    let list =
        super::gsc::dig(&data, "sitemap", 4).or_else(|| super::gsc::dig(&data, "sitemaps", 4));
    let Some(Value::Array(list)) = list else {
        return vec![];
    };
    list.iter()
        .map(|x| {
            let contents = x["contents"].as_array().cloned().unwrap_or_default();
            let sum = |k: &str| {
                (!contents.is_empty()).then(|| {
                    contents
                        .iter()
                        .map(|c| {
                            let n = js::to_number(&c[k]);
                            if n.is_nan() { 0. } else { n }
                        })
                        .sum::<f64>()
                })
            };
            SitemapInfo {
                url: super::s(&x["path"]),
                from: "search-console".into(),
                pages: 0,
                submitted: sum("submitted"),
                indexed: sum("indexed"),
                last_read: js::truthy(&x["lastDownloaded"])
                    .then(|| js::string(&x["lastDownloaded"])),
                error: None,
            }
        })
        .filter(|m| HTTP.is_match(&m.url))
        .collect()
}

struct Walker<'a> {
    s: &'a Search,
    site: &'a str,
    urls: Vec<String>,
    keys: HashMap<String, usize>,
    read: HashSet<String>,
    files: usize,
}
impl Walker<'_> {
    /// Pages added from one file (and its children), and why it couldn't be read.
    fn walk<'b>(
        &'b mut self,
        url: String,
        depth: usize,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = (usize, Option<String>)> + Send + 'b>>
    {
        Box::pin(async move {
            if self.read.contains(&url) || self.files >= MAX_FILES || self.urls.len() >= MAX_URLS {
                return (0, None);
            }
            self.read.insert(url.clone());
            self.files += 1;
            let g = get(self.s, &url, self.site, &sitemap_opts()).await;
            if !g.ok() || !same_site(&g.url, self.site) {
                let why = if g.status != 0 {
                    format!("Couldn't read it ({})", g.status)
                } else {
                    "Couldn't read it".into()
                };
                return (0, Some(why));
            }
            let (kind, locs) = parse_sitemap(&g.text);
            if kind == "index" {
                if depth >= MAX_DEPTH {
                    return (0, None);
                }
                let mut n = 0;
                for child in locs {
                    if self.files >= MAX_FILES || self.urls.len() >= MAX_URLS {
                        break;
                    }
                    n += self.walk(child, depth + 1).await.0;
                }
                return (n, None);
            }
            let mut n = 0;
            for u in locs {
                if self.urls.len() >= MAX_URLS {
                    break;
                }
                if !same_site(&u, self.site) || NOT_A_PAGE.is_match(&u) {
                    continue;
                }
                let k = page_key(&u);
                if !self.keys.contains_key(&k) {
                    self.keys.insert(k, self.urls.len());
                    self.urls.push(u);
                    n += 1;
                }
            }
            (n, None)
        })
    }
}

/// Read the site's sitemaps now (no cache). `property` = the Search Console property, when connected.
pub async fn read_site_pages(
    s: &Search,
    company: &str,
    site: &str,
    property: Option<&str>,
) -> SitePages {
    let home = origin(s, site);
    let mut maps = match property {
        Some(p) => console_sitemaps(s, company, p).await,
        None => vec![],
    };
    let mut known: HashSet<String> = maps.iter().map(|m| m.url.clone()).collect();
    let robots = get(s, &format!("{home}/robots.txt"), site, &sitemap_opts()).await;
    if robots.ok() && same_site(&robots.url, site) {
        for u in robots_sitemaps(&robots.text) {
            if known.insert(u.clone()) {
                maps.push(SitemapInfo {
                    url: u,
                    from: "robots".into(),
                    pages: 0,
                    submitted: None,
                    indexed: None,
                    last_read: None,
                    error: None,
                });
            }
        }
    }
    let guesses = if maps.is_empty() {
        vec![
            format!("{home}/sitemap.xml"),
            format!("{home}/sitemap_index.xml"),
        ]
    } else {
        vec![]
    };
    let mut w = Walker {
        s,
        site,
        urls: vec![],
        keys: HashMap::new(),
        read: HashSet::new(),
        files: 0,
    };
    for m in maps.iter_mut() {
        let (n, e) = w.walk(m.url.clone(), 0).await;
        m.pages = n;
        m.error = e;
    }
    for u in guesses {
        let (n, _) = w.walk(u.clone(), 0).await;
        if n > 0 {
            maps.push(SitemapInfo {
                url: u,
                from: "guess".into(),
                pages: n,
                submitted: None,
                indexed: None,
                last_read: None,
                error: None,
            });
        }
    }
    SitePages {
        site: bare_host(site),
        urls: w.urls,
        sitemaps: maps,
        at: now_iso(),
        from_bing: None,
    }
}
pub fn now_iso() -> String {
    chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}

async fn cached(s: &Search, company: &str) -> Option<SitePages> {
    let v: Value = sqlx::query_scalar("select result from search_sitemaps where company_id = $1")
        .bind(company)
        .fetch_optional(&s.db)
        .await
        .ok()
        .flatten()?;
    serde_json::from_value(v).ok()
}

/// The site's pages, cached 24 hours per company (a new site or `force` reads again). Never fails.
pub async fn site_pages(
    s: &Search,
    company: &str,
    site: &str,
    property: Option<&str>,
    force: bool,
) -> SitePages {
    let now = chrono::Utc::now().timestamp_millis();
    if !force
        && let Some(hit) = cached(s, company).await
        && hit.site == bare_host(site)
        && chrono::DateTime::parse_from_rfc3339(&hit.at)
            .is_ok_and(|t| now - t.timestamp_millis() < DAY_MS)
    {
        return hit;
    }
    let fresh = read_site_pages(s, company, site, property).await;
    if fresh.urls.is_empty()
        && let Some(prev) = cached(s, company).await
        && !prev.urls.is_empty()
        && prev.site == fresh.site
    {
        return prev;
    }
    let _ = sqlx::query(
        "insert into search_sitemaps (company_id, site, result, fetched_at) values ($1, $2, $3::jsonb, now())
         on conflict (company_id) do update set site = excluded.site, result = excluded.result, fetched_at = now()",
    )
    .bind(company)
    .bind(&fresh.site)
    .bind(super::to_json(&fresh).to_string())
    .execute(&s.db)
    .await;
    fresh
}

/// `site_pages` + the sitemaps submitted to Bing (the ones not already read). Never fails.
pub async fn site_pages_plus(
    s: &Search,
    company: &str,
    site: &str,
    property: Option<&str>,
    force: bool,
) -> SitePages {
    let mut base = site_pages(s, company, site, property, force).await;
    let norm = |u: &str| {
        let u = match u.strip_prefix("http:") {
            Some(rest) => format!("https:{rest}"),
            None => u.to_owned(),
        };
        u.replacen("://www.", "://", 1)
    };
    let known: HashSet<String> = base.sitemaps.iter().map(|m| norm(&m.url)).collect();
    let extra: Vec<super::bing::Feed> = super::bing::bing_feeds(s, company, site)
        .await
        .into_iter()
        .filter(|f| same_site(&f.url, site) && !known.contains(&norm(&f.url)))
        .collect();
    let mut w = Walker {
        s,
        site,
        urls: vec![],
        keys: HashMap::new(),
        read: HashSet::new(),
        files: 0,
    };
    for u in &base.urls {
        let k = page_key(u);
        if !w.keys.contains_key(&k) {
            w.keys.insert(k, w.urls.len());
            w.urls.push(u.clone());
        }
    }
    let mut added = 0;
    for f in extra {
        let (n, _) = w.walk(f.url.clone(), 0).await;
        added += n;
        base.sitemaps.push(SitemapInfo {
            url: f.url,
            from: "bing".into(),
            pages: n,
            submitted: (f.urls != 0.).then_some(f.urls),
            indexed: None,
            last_read: f.last_read,
            error: None,
        });
    }
    base.urls = w.urls;
    base.from_bing = Some(added);
    base
}
