//! The search results for a keyword, the top pages read, and the Research the editor scores against; page checks; the
//! SERP analyzer (Node `pipeline/search/serp.ts`). Paid data only through the gateway, with a ceiling per call and per
//! job; every function returns what was spent. Errors never name a supplier.

use super::quality::{
    self, GscQuery, Topic, TopicIn, brand_matcher, brand_names, host_of, usable_row,
};
use super::text::{
    self, ParsedPage, Research, SerpRow, count_in, jlen, quant, score_input_of, score_text,
};
use super::{Ctx, Fail, Search, jre, round6};
use crate::toolkit::js;
use futures::StreamExt;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex};

pub const SERP_MAX_USD: f64 = 0.005;
pub const PAGE_MAX_USD: f64 = 0.003;
pub const RESEARCH_MAX_USD: f64 = 0.06;
pub const CHECK_MAX_USD: f64 = 0.065;
/// Per site's linking-sites summary (lib/search-costs.ts).
pub const LINKS_MAX_USD: f64 = 0.004;
/// Each site's numbers are kept a month.
pub const LINKS_MONTH_MS: i64 = 30 * 86_400_000;
const CONCURRENCY: usize = 4;
const MIN_READABLE_WORDS: usize = 100;
const MIN_TOP: usize = 3;
pub const NO_SERP: &str =
    "We couldn't get the search results for this keyword. Try again in a few minutes.";

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Market {
    pub country: String,
    pub language: String,
}
impl Market {
    pub fn new(country: &str, language: &str) -> Self {
        Self {
            country: country.into(),
            language: language.into(),
        }
    }
}

// ---- calls ----------------------------------------------------------------------------------------------------------
/// Every paid call of one job: tagged with the company, one idempotency key per company+request+day, a ceiling per
/// call and per job (skip rather than overspend).
#[derive(Clone)]
pub struct Caller<'a> {
    pub s: &'a Search,
    pub ctx: &'a Ctx,
    spent: Arc<Mutex<f64>>,
    ceiling: f64,
}
impl<'a> Caller<'a> {
    pub fn new(s: &'a Search, ctx: &'a Ctx, ceiling: f64) -> Self {
        Self {
            s,
            ctx,
            spent: Arc::default(),
            ceiling,
        }
    }
    pub fn usd(&self) -> f64 {
        round6(*self.spent.lock().expect("spent"))
    }
    pub async fn call(&self, endpoint: &str, input: Value, key: &str, max: f64) -> Option<Value> {
        if *self.spent.lock().expect("spent") + max > self.ceiling + 1e-9 {
            return None;
        }
        let day = chrono::Utc::now().format("%Y-%m-%d");
        let k = js::slice(&format!("search:{}:{key}:{day}", self.ctx.company), 250);
        let r = self
            .s
            .call(self.ctx, endpoint, &input, false, &k, Some(max))
            .await
            .ok()?;
        *self.spent.lock().expect("spent") += r.cost_usd;
        ((200..300).contains(&r.status) && !r.treg_error && !r.pending).then_some(r.body)
    }
}

// ---- markets --------------------------------------------------------------------------------------------------------
/// (gl, hl, country name) for a market. A country or language we don't know is said, never swapped.
pub fn market_codes(m: &Market) -> Result<(String, String, String), String> {
    let p = crate::market::place(&m.country, &m.language)?;
    Ok((p.upper(), p.lang.to_owned(), p.name.to_owned()))
}

// ---- urls -----------------------------------------------------------------------------------------------------------
pub fn is_mine(url: &str, site: &str) -> bool {
    let (h, s) = (host_of(url), host_of(site));
    !s.is_empty() && (h == s || h.ends_with(&format!(".{s}")))
}
pub fn norm_url(u: &str) -> String {
    match url::Url::parse(u) {
        Ok(x) => {
            let h = x.host_str().unwrap_or("");
            let h = h.strip_prefix("www.").unwrap_or(h);
            let p = x.path().strip_suffix('/').unwrap_or(x.path());
            format!("{h}{p}").to_lowercase()
        }
        Err(_) => u.to_lowercase(),
    }
}
static GOOGLE_REDIRECT: LazyLock<regex::Regex> =
    LazyLock::new(|| jre(r"^https?://(www\.)?google\.[a-z.]+/(goto|url)\b", "i"));
static HTTP: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^https?://").expect("re"));
fn is_google_redirect(u: &str) -> bool {
    GOOGLE_REDIRECT.is_match(u)
}
fn resolve_google(u: &str) -> Option<String> {
    let x = url::Url::parse(u).ok()?;
    let q: HashMap<String, String> = x
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    let d = q.get("url").or_else(|| q.get("q"))?;
    HTTP.is_match(d).then(|| d.clone())
}
/// The fallback SERP gives Google redirect links; resolve them to the real address: the `url`/`q` parameter, else
/// the redirect header (Node `resolveGoogle`, through the safe fetch: only Google's own redirect links are opened, 4 s).
pub async fn resolve_google_live(u: &str) -> Option<String> {
    if let Some(d) = resolve_google(u) {
        return Some(d);
    }
    if !is_google_redirect(u) {
        return None;
    }
    let (_, loc) = gtm_providers::safe_fetch::peek_redirect(u, std::time::Duration::from_secs(4))
        .await
        .ok()?;
    loc.filter(|l| HTTP.is_match(l) && !is_google_redirect(l))
}
/// Google redirect links left after reading the fallback SERP (no address in the link itself), followed.
async fn resolve_left(mut r: SerpResult) -> SerpResult {
    for o in &mut r.organic {
        if is_google_redirect(&o.url)
            && let Some(u) = resolve_google_live(&o.url).await
        {
            o.url = u;
        }
    }
    r
}

/// A home page or a list of posts (blog index, category, tag, page 2): its structure isn't an article's.
pub fn is_hub_page(u: &str) -> bool {
    static LANG: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"^/[a-z]{2}(-[a-z]{2})?$").expect("re"));
    static INDEX: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"^/(blog|blogs|news|articles|resources|insights|learn|guides|posts|categories|topics|tags)$").expect("re")
    });
    static LIST: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"/(category|categories|tag|tags|topic|topics|collections|page)/[^/]+$")
            .expect("re")
    });
    let Ok(x) = url::Url::parse(u) else {
        return false;
    };
    let low = x.path().to_lowercase();
    let path = low.trim_end_matches('/');
    let path = if path.is_empty() { "/" } else { path };
    path == "/" || LANG.is_match(path) || INDEX.is_match(path) || LIST.is_match(path)
}

// ---- 1. the SERP ----------------------------------------------------------------------------------------------------
#[derive(Debug, Clone, PartialEq)]
pub struct Organic {
    pub pos: f64,
    pub url: String,
    pub title: String,
    pub snippet: String,
}
#[derive(Debug, Clone)]
pub struct SerpResult {
    pub organic: Vec<Organic>,
    pub paa: Vec<String>,
    pub ai_overview: text::AiOverview,
}
fn uniq(xs: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    xs.into_iter().filter(|x| seen.insert(x.clone())).collect()
}
static TAIL_WORD: LazyLock<regex::Regex> = LazyLock::new(|| jre(r"\s+\S*$", ""));
pub fn clip(s: &str, n: usize) -> String {
    let t = js::trim(s);
    if jlen(t) <= n {
        return t.into();
    }
    format!("{}…", TAIL_WORD.replace(&js::slice(t, n), ""))
}
fn str_of(v: &Value) -> String {
    super::s(v)
}
fn pos_or(v: &Value, d: f64) -> f64 {
    let n = js::to_number(v);
    if n.is_nan() || n == 0. { d } else { n }
}
pub fn from_cloro(body: &Value) -> Option<SerpResult> {
    let r = &body["result"];
    if !js::truthy(&body["success"]) || !js::truthy(r) {
        return None;
    }
    let organic: Vec<Organic> = r["organicResults"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, o)| Organic {
            pos: pos_or(&o["position"], (i + 1) as f64),
            url: str_of(&o["link"]),
            title: str_of(&o["title"]),
            snippet: str_of(&o["snippet"]),
        })
        .filter(|o| HTTP.is_match(&o.url) && !is_google_redirect(&o.url))
        .collect();
    if organic.is_empty() {
        return None;
    }
    let a = &r["aioverview"];
    let mut cited = vec![];
    for k in ["sources", "citationPills", "relatedLinks"] {
        for s in a[k].as_array().into_iter().flatten() {
            let d = if js::truthy(&s["domain"]) {
                js::string(&s["domain"])
            } else {
                host_of(&str_of(&s["url"]))
            };
            if !d.is_empty() && !d.contains("google.") {
                cited.push(d.strip_prefix("www.").unwrap_or(&d).to_owned());
            }
        }
    }
    let has_text = js::truthy(&a["text"]);
    Some(SerpResult {
        organic: organic.into_iter().take(10).collect(),
        paa: r["peopleAlsoAsk"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| js::trim(&str_of(&p["question"])).to_owned())
            .filter(|x| !x.is_empty())
            .collect(),
        ai_overview: text::AiOverview {
            present: has_text,
            text: if has_text {
                clip(&js::string(&a["text"]), 1500)
            } else {
                String::new()
            },
            cited: uniq(cited),
        },
    })
}
static CITE: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"\[\[\d+\]\]\([^)]*\)").expect("re"));
static LINK: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"\[([^\]]*)\]\([^)]*\)").expect("re"));
pub fn from_dfs(body: &Value) -> Option<SerpResult> {
    let items = body["tasks"][0]["result"][0]["items"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    if items.is_empty() {
        return None;
    }
    let mut organic: Vec<Organic> = vec![];
    for o in items.iter().filter(|i| i["type"] == "organic").take(10) {
        let mut url = str_of(&o["url"]);
        if is_google_redirect(&url) {
            url = resolve_google(&url).unwrap_or(url);
        }
        let n = organic.len() as f64 + 1.;
        organic.push(Organic {
            pos: pos_or(&o["rank_group"], n),
            url,
            title: str_of(&o["title"]),
            snippet: str_of(&o["description"]),
        });
    }
    if organic.is_empty() {
        return None;
    }
    let ao = items.iter().find(|i| i["type"] == "ai_overview");
    let paa = items
        .iter()
        .filter(|i| i["type"] == "people_also_ask")
        .flat_map(|i| i["items"].as_array().cloned().unwrap_or_default())
        .map(|x| js::trim(&str_of(&x["title"])).to_owned())
        .filter(|x| !x.is_empty())
        .collect();
    let text = match ao {
        Some(a) if js::truthy(&a["markdown"]) => {
            let t = js::string(&a["markdown"]);
            let t = CITE.replace_all(&t, "");
            LINK.replace_all(&t, "$1").replace("**", "")
        }
        _ => String::new(),
    };
    let cited = ao
        .map(|a| {
            a["references"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|x| {
                    let d = if js::truthy(&x["domain"]) {
                        js::string(&x["domain"])
                    } else {
                        host_of(&str_of(&x["url"]))
                    };
                    d.strip_prefix("www.").unwrap_or(&d).to_owned()
                })
                .filter(|d| !d.is_empty())
                .collect()
        })
        .unwrap_or_default();
    Some(SerpResult {
        organic,
        paa,
        ai_overview: text::AiOverview {
            present: ao.is_some(),
            text: clip(&text, 1500),
            cited: uniq(cited),
        },
    })
}
async fn serp_with(c: &Caller<'_>, keyword: &str, market: &Market) -> Option<SerpResult> {
    let (gl, hl, country) = market_codes(market).ok()?;
    let kw = js::trim(keyword).to_lowercase();
    let a = c
        .call(
            "cloro.google.serp.organic",
            json!({ "query": kw, "gl": gl, "hl": hl, "device": "desktop", "pages": 1, "include": { "aioverview": true } }),
            &format!("serp:{gl}:{hl}:{kw}"),
            SERP_MAX_USD,
        )
        .await;
    if let Some(r) = a.as_ref().and_then(from_cloro) {
        return Some(r);
    }
    let d = c
        .call(
            "dataforseo.x.serp-google-organic-live-advanced",
            json!([{ "keyword": kw, "location_name": country, "language_code": hl, "depth": 10, "device": "desktop", "load_async_ai_overview": true, "people_also_ask_click_depth": 1 }]),
            &format!("serp2:{gl}:{hl}:{kw}"),
            SERP_MAX_USD,
        )
        .await?;
    Some(resolve_left(from_dfs(&d)?).await)
}

/// The top 10 for a keyword in a market, People Also Ask and the AI Overview.
pub async fn get_serp(
    s: &Search,
    keyword: &str,
    market: &Market,
    ctx: &Ctx,
) -> Result<(SerpResult, f64), Fail> {
    market_codes(market).map_err(|e| Fail::data(&e, 0.))?;
    let c = Caller::new(s, ctx, SERP_MAX_USD * 2.);
    match serp_with(&c, keyword, market).await {
        Some(r) => Ok((r, c.usd())),
        None => Err(Fail::data(NO_SERP, c.usd())),
    }
}

// ---- 2. the research ------------------------------------------------------------------------------------------------
fn nonempty(v: &Value) -> Option<String> {
    v.as_str()
        .filter(|x| !js::trim(x).is_empty())
        .map(str::to_owned)
}
/// The reader's answer: the first page's text, plus a title and description when given.
pub fn page_of(body: &Value) -> Option<(String, Option<String>, Option<String>)> {
    let p = [&body["output"]["pages"][0], &body["pages"][0]]
        .into_iter()
        .find(|p| !p.is_null())?;
    let text = if let Value::String(s) = p {
        Some(s.clone())
    } else {
        ["markdown", "content", "text", "raw_content", "body"]
            .iter()
            .map(|k| &p[*k])
            .find(|v| !v.is_null())
            .and_then(|v| v.as_str().map(str::to_owned))
    }?;
    if text.is_empty() {
        return None;
    }
    let md = &p["metadata"];
    let title = nonempty(&p["title"])
        .or_else(|| nonempty(&md["title"]))
        .or_else(|| nonempty(&md["og:title"]));
    let desc = nonempty(&p["description"])
        .or_else(|| nonempty(&md["description"]))
        .or_else(|| nonempty(&md["og:description"]));
    Some((text, title, desc))
}
async fn read_page(c: &Caller<'_>, url: &str, fallback_title: &str) -> Option<ParsedPage> {
    if !HTTP.is_match(url) || is_google_redirect(url) {
        return None;
    }
    let body = c
        .call(
            "treg.web.extract",
            json!({ "url": url }),
            &format!("page:{url}"),
            PAGE_MAX_USD,
        )
        .await;
    let (t, title, desc) = page_of(body.as_ref()?)?;
    let parsed = text::parse_page(&t, fallback_title, title.as_deref(), desc.as_deref());
    (parsed.words >= MIN_READABLE_WORDS).then_some(parsed)
}

async fn read_one(c: &Caller<'_>, o: &Organic) -> (String, Option<ParsedPage>) {
    (o.url.clone(), read_page(c, &o.url, &o.title).await)
}

pub struct Built {
    pub research: Research,
    pub serp: SerpResult,
    pub pages: HashMap<String, ParsedPage>,
    /// The basis rows (readable, not excluded, not the company's own).
    pub pool: Vec<SerpRow>,
}
#[derive(Default, Clone)]
pub struct ResearchOpts {
    pub basis_top: Option<usize>,
    pub excluded: Vec<String>,
    pub drop: Vec<String>,
}
async fn research(
    c: &Caller<'_>,
    keyword: &str,
    market: &Market,
    site: &str,
    o: &ResearchOpts,
) -> Option<Built> {
    let kw = js::trim(keyword).to_lowercase();
    let serp = serp_with(c, &kw, market).await?;
    let excluded: HashSet<String> = o.excluded.iter().map(|x| norm_url(x)).collect();
    let futs: Vec<_> = serp.organic.iter().map(|o| read_one(c, o)).collect();
    let read: Vec<(String, Option<ParsedPage>)> = futures::stream::iter(futs)
        .buffer_unordered(CONCURRENCY)
        .collect()
        .await;
    let pages: HashMap<String, ParsedPage> = read
        .into_iter()
        .filter_map(|(u, p)| p.map(|p| (u, p)))
        .collect();
    let mut rows: Vec<SerpRow> = serp
        .organic
        .iter()
        .map(|o| {
            let p = pages.get(&o.url);
            let title = if !o.title.is_empty() {
                o.title.clone()
            } else {
                p.map(|p| p.title.clone())
                    .filter(|t| !t.is_empty())
                    .unwrap_or_else(|| host_of(&o.url))
            };
            let ex = excluded.contains(&norm_url(&o.url))
                || matches!(usable_row(&o.url, site), "social" | "directory")
                || is_hub_page(&o.url);
            SerpRow {
                pos: o.pos,
                url: o.url.clone(),
                title,
                authority: None,
                ref_domains: None,
                words: p.map_or(0, |p| p.words),
                headings: p.map_or(0, |p| p.sections),
                faq: p.is_some_and(|p| p.faq),
                updated: p.map(|p| p.updated.clone()).unwrap_or_default(),
                readable: p.is_some(),
                mine: is_mine(&o.url, site).then_some(true),
                excluded: ex.then_some(true),
                score: None,
            }
        })
        .collect();
    let top = o.basis_top.unwrap_or(5);
    let pool: Vec<SerpRow> = rows
        .iter()
        .filter(|x| x.readable && !x.is_excluded() && !x.is_mine())
        .take(top)
        .cloned()
        .collect();
    let basis_pages: Vec<&ParsedPage> = pool.iter().filter_map(|x| pages.get(&x.url)).collect();
    let words: Vec<f64> = pool.iter().map(|x| x.words as f64).collect();
    let lo = js::round(quant(&words, 0.2) / 100.) * 100.;
    let hi = js::round(quant(&words, 0.8) / 100.) * 100.;
    let heads: Vec<&[text::Heading]> = basis_pages.iter().map(|p| p.headings.as_slice()).collect();
    let bodies: Vec<String> = basis_pages.iter().map(|p| p.body.clone()).collect();
    let mut drop = o.drop.clone();
    drop.extend(brand_names("", site, &[]).words);
    drop.extend(
        rows.iter()
            .map(|x| host_of(&x.url).split('.').next().unwrap_or("").to_owned()),
    );
    let type_rows: Vec<text::TypeRow> = rows
        .iter()
        .map(|x| text::TypeRow {
            title: &x.title,
            url: &x.url,
            headings: x.headings,
        })
        .collect();
    let content_type = text::content_type_of(&kw, &type_rows).to_owned();
    let mut r = Research {
        serp: vec![],
        word_range: if pool.is_empty() {
            [0., 0.]
        } else {
            [lo.max(100.), (lo + 100.).max(hi)]
        },
        headings: text::heading_themes(&heads, &kw, 12),
        terms: text::terms_from(&bodies, &kw, 60, &drop),
        questions: text::questions_from(&serp.paa, &heads, 12),
        entities: text::entities_from(&bodies, 15, &[]),
        content_type,
        ai_overview: serp.ai_overview.clone(),
        ai_answers: vec![],
        meaning: None,
        vetted: None,
    };
    rescore(&mut rows, &pages, &r, &kw, top);
    let pool = rows
        .iter()
        .filter(|x| x.readable && !x.is_excluded() && !x.is_mine())
        .take(top)
        .cloned()
        .collect();
    r.serp = rows;
    Some(Built {
        research: r,
        serp,
        pages,
        pool,
    })
}
/// Each readable page's own Content Score against the research.
fn rescore(
    rows: &mut [SerpRow],
    pages: &HashMap<String, ParsedPage>,
    r: &Research,
    kw: &str,
    top: usize,
) {
    for row in rows.iter_mut() {
        if let Some(p) = pages.get(&row.url) {
            row.score = Some(score_text(&score_input_of(p), r, kw, top).total);
        }
    }
}

/// One AI check that drops terms a marketer wouldn't add (fails open).
pub async fn vet_terms(
    s: &Search,
    terms: &[String],
    company: &str,
    offerings: &[String],
    keyword: &str,
) -> quality::Vet {
    let rest = &terms[1.min(terms.len())..];
    if rest.len() < 3 {
        return quality::Vet {
            kept: terms.to_vec(),
            dropped: vec![],
            vetted: false,
        };
    }
    let prompt = quality::vet_prompt(rest, company, offerings, keyword);
    let reply = s
        .write(&prompt, Some(quality::VET_SYSTEM), quality::VET_TIMEOUT_MS)
        .await
        .ok();
    quality::vet_reply(terms, reply.as_deref())
}
async fn vet_research(
    s: &Search,
    b: &mut Built,
    kw: &str,
    top: usize,
    company: &str,
    offerings: &[String],
) {
    if b.research.vetted == Some(true) {
        return;
    }
    let terms: Vec<String> = b.research.terms.iter().map(|t| t.term.clone()).collect();
    let v = vet_terms(s, &terms, company, offerings, kw).await;
    if !v.vetted {
        return;
    }
    b.research.vetted = Some(true);
    if v.dropped.is_empty() {
        return;
    }
    let keep: HashSet<String> = v.kept.iter().map(|t| t.to_lowercase()).collect();
    b.research
        .terms
        .retain(|t| keep.contains(&t.term.to_lowercase()));
    let mut rows = std::mem::take(&mut b.research.serp);
    rescore(&mut rows, &b.pages, &b.research, kw, top);
    b.research.serp = rows;
}

#[derive(Default, Clone)]
pub struct BuildOpts {
    pub research: ResearchOpts,
    pub company: Option<String>,
    pub offerings: Vec<String>,
    pub vet: Option<bool>,
    pub vetted: bool,
    /// The company's own words: a keyword that means something else in the top results is flagged (free).
    pub about: Option<String>,
}
/// Research for one keyword: the top 10 read, targets from the chosen top pages, then one AI term check.
pub async fn build_research(
    s: &Search,
    keyword: &str,
    market: &Market,
    site: &str,
    ctx: &Ctx,
    o: &BuildOpts,
) -> Result<(Research, f64), Fail> {
    let c = Caller::new(s, ctx, RESEARCH_MAX_USD);
    let mut ro = o.research.clone();
    if let Some(co) = o.company.as_deref().filter(|c| !c.is_empty()) {
        ro.drop.extend(brand_names(co, site, &[]).words);
    }
    let mut c = c;
    let Some(mut b) = research(&c, keyword, market, site, &ro).await else {
        return Err(Fail::data(NO_SERP, c.usd()));
    };
    if let Some(about) = o.about.as_deref().filter(|a| !a.is_empty())
        && let Some(m) = super::meaning::detect_meaning(keyword, &b.serp.organic, about)
    {
        b.research.meaning = Some(m);
    }
    c.ceiling += LINKS_MAX_USD * 10.;
    with_links(
        &c,
        &mut b.research.serp,
        chrono::Utc::now().timestamp_millis(),
    )
    .await;
    if o.vetted {
        b.research.vetted = Some(true);
    } else if o.vet != Some(false) {
        let kw = js::trim(keyword).to_lowercase();
        vet_research(
            s,
            &mut b,
            &kw,
            o.research.basis_top.unwrap_or(10),
            o.company.as_deref().unwrap_or(""),
            &o.offerings,
        )
        .await;
    }
    Ok((b.research, c.usd()))
}

// ---- linking sites ----------------------------------------------------------------------------------------------------
fn num_of(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64().filter(|x| x.is_finite()),
        Value::String(t) if !js::trim(t).is_empty() => {
            let x = js::to_number(v);
            x.is_finite().then_some(x)
        }
        _ => None,
    }
}
/// Authority (0–100) and linking sites from a summary, whichever supplier answered (field names differ).
/// (authority, linking sites), either may be unknown.
pub type SiteLinks = (Option<f64>, Option<f64>);
pub fn parse_links(body: &Value) -> Option<SiteLinks> {
    let o = [&body["output"], &body["result"]["data"]]
        .into_iter()
        .find(|v| !v.is_null())
        .unwrap_or(body);
    let o = if o.is_null() { &Value::Null } else { o };
    let s = if o["summary"].is_object() {
        &o["summary"]
    } else {
        o
    };
    let ref_domains = num_of(&o["referring_domains"])
        .or_else(|| num_of(&s["referringDomains"]))
        .or_else(|| num_of(&s["referring_domains"]))
        .or_else(|| num_of(&s["root_domains_to_root_domain"]))
        .or_else(|| num_of(&s["refdomains"]));
    let authority = num_of(&s["domainRank"])
        .or_else(|| num_of(&s["sersptatDomainRank"]))
        .or_else(|| num_of(&s["serpstatDomainRank"]))
        .or_else(|| num_of(&s["domain_authority"]))
        .or_else(|| num_of(&s["domain_rank"]))
        .or_else(|| num_of(&s["rank"]))
        .or_else(|| num_of(&o["authority"]));
    if ref_domains.is_none() && authority.is_none() {
        return None;
    }
    Some((
        authority.map(|a| js::round(a).clamp(0., 100.)),
        ref_domains.map(js::round),
    ))
}
async fn links_cache(s: &Search, company: &str) -> Map<String, Value> {
    sqlx::query_scalar::<_, Value>(
        "select doc from company_state where company_id = $1 and key = 'search_links'",
    )
    .bind(company)
    .fetch_optional(&s.db)
    .await
    .ok()
    .flatten()
    .and_then(|v| v.as_object().cloned())
    .unwrap_or_default()
}
/// Fill authority and linking sites on the rows: cached sites free (a month), the rest one summary each (a miss
/// stays "–").
async fn with_links(c: &Caller<'_>, rows: &mut [SerpRow], now_ms: i64) {
    let mut cache = links_cache(c.s, &c.ctx.company).await;
    let mut domains: Vec<String> = vec![];
    for r in rows.iter() {
        let d = host_of(&r.url);
        if !d.is_empty() && !domains.contains(&d) {
            domains.push(d);
        }
    }
    let fresh = |v: &Value| {
        v["at"]
            .as_str()
            .and_then(|a| chrono::DateTime::parse_from_rfc3339(a).ok())
            .is_some_and(|t| now_ms - t.timestamp_millis() < LINKS_MONTH_MS)
    };
    let todo: Vec<String> = domains
        .into_iter()
        .filter(|d| !cache.get(d).is_some_and(fresh))
        .collect();
    let got: Vec<(String, Option<SiteLinks>)> =
        futures::stream::iter(todo.into_iter().map(|d| async move {
            let r = c
                .call(
                    "serpstat.web.backlinks.summary",
                    json!({ "method": "SerpstatBacklinksProcedure.getSummaryV2", "id": "1", "params": { "query": d } }),
                    &format!("links:{d}"),
                    LINKS_MAX_USD,
                )
                .await;
            let p = r.as_ref().and_then(parse_links);
            (d, p)
        }))
        .buffer_unordered(CONCURRENCY)
        .collect()
        .await;
    let at = chrono::DateTime::from_timestamp_millis(now_ms)
        .unwrap_or_default()
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let mut changed = false;
    for (d, p) in got {
        if let Some((a, r)) = p {
            cache.insert(
                d,
                super::norm(json!({ "authority": a, "refDomains": r, "at": at })),
            );
            changed = true;
        }
    }
    if changed {
        let _ = sqlx::query(
            "insert into company_state (company_id, key, doc, updated_by) values ($1, 'search_links', $2::jsonb, 'search')
             on conflict (company_id, key) do update set doc = excluded.doc, version = company_state.version + 1, updated_at = now()",
        )
        .bind(&c.ctx.company)
        .bind(Value::Object(cache.clone()))
        .execute(&c.s.db)
        .await;
    }
    for row in rows.iter_mut() {
        if let Some(l) = cache.get(&host_of(&row.url)) {
            row.authority = l["authority"].as_f64();
            row.ref_domains = l["refDomains"].as_f64();
        }
    }
}

/// New content › "I already have it" › a link: the customer's own article read once, as the reader's text plus its
/// title and description. (text, title, description, cost).
pub async fn read_article(
    s: &Search,
    url: &str,
    ctx: &Ctx,
) -> Result<(String, Option<String>, Option<String>, f64), Fail> {
    static LINK: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"^https?://[^\s/]+\.[^\s]+").expect("re"));
    let u = js::trim(url);
    if !LINK.is_match(u) {
        return Err(Fail::data(
            "That doesn't look like a link. Paste the full address, starting with https://",
            0.,
        ));
    }
    let c = Caller::new(s, ctx, PAGE_MAX_USD);
    let r = c
        .call(
            "treg.web.extract",
            json!({ "url": u }),
            &format!("article:{u}"),
            PAGE_MAX_USD,
        )
        .await;
    let p = r.as_ref().and_then(page_of);
    match p {
        Some((t, title, desc))
            if js::trim(&t)
                .split(js::is_ws)
                .filter(|w| !w.is_empty())
                .count()
                >= 20 =>
        {
            Ok((js::slice(&t, 200_000), title, desc, c.usd()))
        }
        _ => Err(Fail::data(
            "We couldn't read the article at that link. Check it opens without a sign-in, or paste the text instead.",
            c.usd(),
        )),
    }
}

// ---- 3. page check --------------------------------------------------------------------------------------------------
fn kw_content(k: &str) -> Vec<String> {
    k.to_lowercase()
        .split(js::is_ws)
        .filter(|w| jlen(w) > 2 && !text::STOP.contains(w))
        .map(str::to_owned)
        .collect()
}
fn partial_in(body: &str, keyword: &str, exact: usize) -> usize {
    let ws = kw_content(keyword);
    let n: usize = ws.iter().map(|w| count_in(body, w)).sum();
    n.saturating_sub(exact * ws.len())
}
fn range(xs: &[f64], a: f64, b: f64, floor: f64) -> [f64; 2] {
    let lo = floor.max(js::round(quant(xs, a)));
    [lo, lo.max(js::round(quant(xs, b)))]
}

static YEAR: LazyLock<regex::Regex> =
    LazyLock::new(|| jre(r"\(?\b(in |for )?(19|20)\d\d\b\)?", ""));
static QUOTES: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new("[“”\"'’|]").expect("re"));
static ODD: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"[^a-z0-9&+\- ]+").expect("re"));
static SPACES: LazyLock<regex::Regex> = LazyLock::new(|| jre(r"\s+", ""));
static TITLE_SEP: LazyLock<regex::Regex> = LazyLock::new(|| jre(r"\s+[|\-–—:·•]\s+", ""));
/// What a page is about when no search is known for it: the H1 or the title's most telling part (brand dropped), else
/// the words in its address. Lower case, at most 8 words.
pub fn topic_of(title: &str, h1: &[String], url: &str, site: &str) -> String {
    let brand = host_of(site).split('.').next().unwrap_or("").to_owned();
    let squash = quality::squash;
    let clean = |x: &str| {
        let x = x.to_lowercase();
        let x = YEAR.replace_all(&x, " ");
        let x = QUOTES.replace_all(&x, " ");
        let x = ODD.replace_all(&x, " ");
        js::trim(&SPACES.replace_all(&x, " ")).to_owned()
    };
    let parts: Vec<String> = h1
        .iter()
        .take(1)
        .map(String::as_str)
        .chain(TITLE_SEP.split(title))
        .map(clean)
        .filter(|x| {
            !x.is_empty()
                && (brand.is_empty() || squash(x) != brand)
                && !(!brand.is_empty()
                    && squash(x).starts_with(&brand)
                    && x.split(' ').count() <= 2)
        })
        .collect();
    let fits = parts
        .iter()
        .find(|x| (2..=8).contains(&x.split(' ').count()))
        .or_else(|| parts.iter().find(|x| x.split(' ').count() > 8));
    if let Some(f) = fits {
        return f.split(' ').take(8).collect::<Vec<_>>().join(" ");
    }
    let path = url::Url::parse(url)
        .map(|u| u.path().to_owned())
        .unwrap_or_else(|_| url.to_owned());
    let path = path.trim_end_matches('/');
    let last = super::sitemap::percent_decode(path.rsplit('/').next().unwrap_or(""));
    static EXT: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(?i)\.[a-z]+$").expect("re"));
    static DASH: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"[-_]+").expect("re"));
    js::trim(
        &DASH
            .replace_all(&EXT.replace(&last, ""), " ")
            .to_lowercase(),
    )
    .to_owned()
}

#[derive(Default, Clone)]
pub struct CheckOpts {
    pub company: Option<String>,
    pub offerings: Vec<String>,
    pub queries: Vec<GscQuery>,
    pub vet: Option<bool>,
}
/// One page on the customer's site against the top results for its target search.
pub async fn check_page(
    s: &Search,
    url: &str,
    keyword: &str,
    market: &Market,
    site: &str,
    ctx: &Ctx,
    o: &CheckOpts,
) -> Result<(Value, f64), Fail> {
    let c = Caller::new(s, ctx, CHECK_MAX_USD);
    let abs = if quality::has_scheme(url) {
        url.to_owned()
    } else if url.starts_with('/') {
        format!("https://{}{url}", host_of(site))
    } else {
        format!("https://{url}")
    };
    let Some(p) = read_page(&c, &abs, "").await else {
        return Err(Fail::data(
            "We couldn't read that page. Check the address, or that it isn't behind a login.",
            c.usd(),
        ));
    };
    let path = url::Url::parse(&abs)
        .map(|u| u.path().trim_end_matches('/').to_owned())
        .unwrap_or_default();
    let path = if path.is_empty() {
        "/".to_owned()
    } else {
        path
    };
    let company = o.company.clone().unwrap_or_default();
    let is_brand = brand_matcher(&company, site, &[]);
    let page_topic = topic_of(&p.title, &p.h1, &abs, site);
    let topic = quality::pick_topic(&TopicIn {
        given: keyword,
        queries: &o.queries,
        page_topic: &page_topic,
        offerings: &o.offerings,
        is_brand: &is_brand,
        home: path == "/",
    });
    let (kw, from) = match topic {
        Topic::Found { keyword, from } => (keyword, from),
        Topic::None { why } => {
            return Err(Fail::NotScored {
                message: why.to_string(),
                cost: c.usd(),
            });
        }
    };
    let ro = ResearchOpts {
        basis_top: Some(5),
        excluded: vec![],
        drop: brand_names(&company, site, &[]).words,
    };
    let Some(mut b) = research(&c, &kw, market, site, &ro).await else {
        return Err(Fail::data(NO_SERP, c.usd()));
    };
    if b.pool.len() < MIN_TOP {
        let n = b.pool.len();
        return Err(Fail::NotScored {
            message: format!(
                "Not scored: only {n} comparable {} rank for “{kw}” (social posts, directories and your own site left out)",
                if n == 1 { "page" } else { "pages" }
            ),
            cost: c.usd(),
        });
    }
    if o.vet != Some(false) {
        vet_research(s, &mut b, &kw, 5, &company, &o.offerings).await;
        // Node's pool rows are the research rows themselves, so they carry the scores measured after the check.
        let scores: HashMap<String, Option<f64>> = b
            .research
            .serp
            .iter()
            .map(|r| (r.url.clone(), r.score))
            .collect();
        for x in b.pool.iter_mut() {
            x.score = scores.get(&x.url).copied().flatten();
        }
    }
    let r = &b.research;
    let sc = score_text(&score_input_of(&p), r, &kw, 5);
    let pool_scores: Vec<f64> = b.pool.iter().map(|x| x.score.unwrap_or(0.)).collect();
    let pool_pages: Vec<&ParsedPage> = b.pool.iter().filter_map(|x| b.pages.get(&x.url)).collect();
    let exact_body = count_in(&p.body, &kw);
    let exacts: Vec<usize> = pool_pages.iter().map(|q| count_in(&q.body, &kw)).collect();
    let ranked = r.serp.iter().find(|x| x.is_mine());
    let f = |xs: Vec<usize>| xs.into_iter().map(|x| x as f64).collect::<Vec<_>>();
    let mut check = json!({
        "url": url, "keyword": kw, "basis": quality::basis_line(&kw, from, b.pool.len()),
        "score": sc.total, "topAvg": js::round(pool_scores.iter().sum::<f64>() / (pool_scores.len().max(1) as f64)),
        "words": { "body": p.words, "headings": p.headings.len(), "paragraphs": p.paragraphs.len(), "bold": p.bold }, "wordRange": r.word_range,
        "terms": sc.terms.iter().take(25).map(|t| json!({ "term": t.term, "used": t.count, "min": t.min, "max": t.max, "action": if (t.count as f64) < t.min { "add" } else if (t.count as f64) > t.max { "remove" } else { "keep" } })).collect::<Vec<_>>(),
        "exact": { "title": count_in(&p.title, &kw), "h1": p.h1.iter().map(|h| count_in(h, &kw)).sum::<usize>(), "body": exact_body, "range": range(&f(exacts.clone()), 0.25, 0.75, 1.) },
        "partial": { "body": partial_in(&p.body, &kw, exact_body), "range": range(&f(pool_pages.iter().enumerate().map(|(i, q)| partial_in(&q.body, &kw, exacts[i])).collect()), 0.25, 0.75, 0.) },
        "structure": {
            "h1": p.h1.len(), "h2": p.h2, "h2Range": range(&f(pool_pages.iter().map(|q| q.h2).collect()), 0.2, 0.8, 1.),
            "images": p.images, "imageRange": range(&f(pool_pages.iter().map(|q| q.images).collect()), 0.2, 0.8, 0.), "missingAlt": p.missing_alt,
        },
        "titleLength": jlen(&p.title), "metaLength": p.meta_length,
        "linkIdeas": [], "ttfb": 0, "load": 0,
    });
    if let Some(rk) = ranked
        && norm_url(&rk.url) != norm_url(&abs)
    {
        check["wrongPage"] = json!(rk.url);
    }
    Ok((super::norm(check), c.usd()))
}

// ---- 4. SERP analyzer -----------------------------------------------------------------------------------------------
static SCHEME_WWW: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^https?://(www\.)?").expect("re"));
/// Everything the SERP analyzer shows for one search, measured from the real top 10.
pub async fn serp_overview(
    s: &Search,
    keyword: &str,
    market: &Market,
    ctx: &Ctx,
    site: &str,
) -> Result<(Value, f64), Fail> {
    let c = Caller::new(s, ctx, RESEARCH_MAX_USD);
    let kw = js::trim(keyword).to_lowercase();
    let ro = ResearchOpts {
        basis_top: Some(10),
        ..Default::default()
    };
    let Some(b) = research(&c, &kw, market, site, &ro).await else {
        return Err(Fail::data(NO_SERP, c.usd()));
    };
    let kw_words = kw_content(&kw);
    let mut rows: Vec<Value> = vec![];
    let mut top: Vec<Value> = vec![];
    let mut mine = Value::Null;
    for x in &b.research.serp {
        let p = b.pages.get(&x.url);
        let exact = p.map_or(0, |p| count_in(&p.body, &kw));
        let mut m: Map<String, Value> = match super::to_json(x) {
            Value::Object(m) => m,
            _ => Map::new(),
        };
        let score = x.score.unwrap_or(0.);
        for (k, v) in [
            ("hid", json!(0)),
            ("images", json!(p.map_or(0, |p| p.images))),
            ("titleLength", json!(jlen(&x.title))),
            ("load", json!(0)),
            ("h2", json!(p.map_or(0, |p| p.h2))),
            ("exact", json!(exact)),
            (
                "partial",
                json!(p.map_or(0, |p| partial_in(&p.body, &kw, exact))),
            ),
            (
                "density",
                json!(match p {
                    Some(p) if p.words > 0 =>
                        js::round((exact as f64 / p.words as f64) * 1000.) / 10.,
                    _ => 0.,
                }),
            ),
            ("aboveFold", json!(p.map_or(0, |p| p.above_fold))),
            ("links", json!(p.map_or(0, |p| p.links))),
            (
                "altKw",
                json!(p.map_or(0, |p| {
                    p.image_alts
                        .iter()
                        .filter(|a| {
                            kw_words
                                .iter()
                                .any(|w| a.to_lowercase().contains(w.as_str()))
                        })
                        .count()
                })),
            ),
            ("score", json!(score)),
        ] {
            m.insert(k.into(), v);
        }
        if x.is_mine() && mine.is_null() {
            mine = json!(x.pos);
        }
        top.push(json!({
            "pos": x.pos, "domain": host_of(&x.url), "url": SCHEME_WWW.replace(&x.url, "").into_owned(), "title": x.title, "mine": x.is_mine(),
            "readable": x.readable, "strength": x.authority, "refDomains": x.ref_domains, "traffic": 0, "keywords": 0,
            "words": if x.readable { x.words } else { 0 }, "score": score,
        }));
        rows.push(Value::Object(m));
    }
    let v = json!({ "keyword": kw, "research": super::to_json(&b.research), "rows": rows, "top": top, "mine": mine });
    Ok((super::norm(v), c.usd()))
}
