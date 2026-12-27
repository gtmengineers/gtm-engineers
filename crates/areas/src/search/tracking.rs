//! The weekly rank tracker and AI visibility checks (Node `pipeline/search/tracking.ts`). Customers never see who
//! answered or what it cost: errors say what failed in plain words.

use super::{Ctx, Search, jre, round6};
use crate::toolkit::js;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::LazyLock;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TMarket {
    pub country: String,
    pub language: Option<String>,
    pub location: Option<String>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Mk {
    pub gl: String,
    pub hl: String,
    pub loc: u32,
    pub location: Option<String>,
}
/// Google's codes for a market. A country or language we don't know is said, never swapped.
pub fn market_of(m: &TMarket) -> Result<Mk, String> {
    let p = crate::market::place(&m.country, m.language.as_deref().unwrap_or(""))?;
    Ok(Mk {
        gl: p.code.to_owned(),
        hl: p.lang.to_owned(),
        loc: p.loc,
        location: m.location.clone().filter(|l| !l.is_empty()),
    })
}

/// "www.Example.com/x" → "example.com".
pub fn host_of(u: &str) -> String {
    let full = if u.starts_with("http://") || u.starts_with("https://") {
        u.to_owned()
    } else {
        format!("https://{u}")
    };
    match url::Url::parse(&full) {
        Ok(x) => {
            let h = x.host_str().unwrap_or("");
            h.strip_prefix("www.").unwrap_or(h).to_lowercase()
        }
        Err(_) => String::new(),
    }
}
/// A result on the site or any subdomain counts as the site's.
pub fn on_site(url: &str, site: &str) -> bool {
    let (h, s) = (host_of(url), host_of(site));
    !h.is_empty() && !s.is_empty() && (h == s || h.ends_with(&format!(".{s}")))
}
fn key_for(ctx: &Ctx, run_key: Option<&str>, what: &str) -> String {
    let rk = run_key.map(str::to_owned).unwrap_or_else(|| {
        let mut b = [0u8; 6];
        getrandom::fill(&mut b).expect("the system random number source failed");
        hex::encode(b)
    });
    js::slice(&format!("{}:{rk}:{what}", ctx.company), 200)
}
/// Node's little string hash, in base 36.
pub fn h32(s: &str) -> String {
    let mut x: u32 = 0;
    for c in s.chars() {
        let mut b = [0u16; 2];
        let unit = c.encode_utf16(&mut b)[0];
        x = x.wrapping_mul(31).wrapping_add(unit as u32);
    }
    to36(x as u64)
}
fn to36(mut n: u64) -> String {
    if n == 0 {
        return "0".into();
    }
    let d = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = vec![];
    while n > 0 {
        out.push(d[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

struct Got {
    ok: bool,
    body: Value,
    cost: f64,
    why: Option<String>,
}
async fn call(
    s: &Search,
    ctx: &Ctx,
    run_key: Option<&str>,
    endpoint: &str,
    input: Value,
    what: &str,
    get: bool,
) -> Got {
    let key = key_for(
        ctx,
        run_key,
        &format!("{what}:{}", endpoint.split('.').next().unwrap_or("")),
    );
    match s.call(ctx, endpoint, &input, get, &key, None).await {
        Err(e) => Got {
            ok: false,
            body: Value::Null,
            cost: 0.,
            why: Some(js::slice(&e, 200)),
        },
        Ok(r) if r.treg_error => Got {
            ok: false,
            body: r.body,
            cost: r.cost_usd,
            why: Some(format!("refused {}", r.status)),
        },
        Ok(r) if r.pending || r.status >= 400 => Got {
            ok: false,
            body: r.body,
            cost: r.cost_usd,
            why: Some(format!("status {}", r.status)),
        },
        Ok(r) => Got {
            ok: true,
            body: r.body,
            cost: r.cost_usd,
            why: None,
        },
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CheckError {
    pub message: String,
    pub detail: Option<String>,
}

// ---- rank checks ----------------------------------------------------------------------------------------------------
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Feature {
    pub name: String,
    pub you: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Above {
    pub domain: String,
    pub url: String,
    #[serde(serialize_with = "js::ser_num")]
    pub pos: f64,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub pos: f64,
    pub url: String,
}
#[derive(Debug, Clone, PartialEq)]
struct Serp {
    ok: bool,
    rows: Vec<Row>,
    features: Vec<Feature>,
    cost: f64,
    depth: u32,
}
#[derive(Debug, Clone, PartialEq)]
pub struct RankResult {
    pub pos: Option<f64>,
    pub url: Option<String>,
    pub features: Vec<Feature>,
    pub cost_usd: f64,
    pub depth: u32,
    pub above: Vec<Above>,
}
fn feature_name(b: &str) -> Option<&'static str> {
    Some(match b {
        "ai_overview" => "AI Overview",
        "featured_snippet" => "Featured snippet",
        "people_also_ask" => "People also ask",
        "local_pack" => "Local pack",
        "videos" => "Videos",
        "images" => "Images",
        "top_stories" => "Top stories",
        "knowledge_graph" => "Knowledge panel",
        "shopping" => "Shopping",
        "discussions_and_forums" => "Discussions",
        _ => return None,
    })
}
fn str_of(v: &Value) -> String {
    super::s(v)
}
fn rows_from(list: &[Value], pos_key: &str, url_keys: &[&str]) -> Vec<Row> {
    list.iter()
        .map(|r| {
            let url = url_keys
                .iter()
                .map(|k| &r[*k])
                .find(|v| !v.is_null())
                .map(str_of)
                .unwrap_or_default();
            Row {
                pos: js::to_number(&r[pos_key]),
                url,
            }
        })
        .filter(|r| r.pos > 0. && !r.url.is_empty())
        .collect()
}
pub fn parse_crawl4ai(body: &Value, site: &str) -> (bool, Vec<Row>, Vec<Feature>) {
    let results = body["results"].as_array().cloned().unwrap_or_default();
    let rows = rows_from(&results, "position", &["url"]);
    let blocks: Vec<String> = body["blocks"]
        .as_array()
        .map(|a| a.iter().map(js::string).collect())
        .unwrap_or_default();
    let features = blocks
        .iter()
        .filter(|b| *b != "organic" && *b != "related_searches")
        .map(|b| {
            let name = feature_name(b).map(str::to_owned).unwrap_or_else(|| {
                let x = b.replace('_', " ");
                let mut c = x.chars();
                c.next()
                    .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                    .unwrap_or_default()
            });
            let you = match b.as_str() {
                "ai_overview" => body["ai_overview"]["sources"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|s| on_site(&str_of(&s["url"]), site)),
                "featured_snippet" => on_site(&str_of(&body["featured_snippet"]["url"]), site),
                _ => false,
            };
            Feature { name, you }
        })
        .collect();
    (
        !rows.is_empty() || body["empty_reason"] == "google_no_results",
        rows,
        features,
    )
}
pub fn parse_anyapi(body: &Value) -> (bool, Vec<Row>) {
    let results = [&body["output"]["data"]["results"], &body["data"]["results"]]
        .into_iter()
        .find(|v| !v.is_null())
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let rows = rows_from(&results, "position", &["link", "url"]);
    (!rows.is_empty(), rows)
}
pub fn parse_dataforseo(body: &Value) -> (bool, Vec<Row>, Vec<String>) {
    let res = &body["tasks"][0]["result"][0];
    let items: Vec<Value> = res["items"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|i| i["type"] == "organic")
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    let rows = rows_from(&items, "rank_group", &["url"]);
    let ok = body["tasks"][0]["status_code"] == json!(20000) && js::truthy(res);
    (
        ok,
        rows,
        res["item_types"]
            .as_array()
            .map(|a| a.iter().map(js::string).collect())
            .unwrap_or_default(),
    )
}

async fn via_crawl4ai(
    s: &Search,
    ctx: &Ctx,
    rk: Option<&str>,
    keyword: &str,
    mk: &Mk,
    num: u32,
    site: &str,
) -> Serp {
    let mut input = json!({ "q": keyword, "country": mk.gl, "language": mk.hl, "num": num });
    if let Some(l) = &mk.location {
        input["location"] = json!(l);
    }
    let g = call(
        s,
        ctx,
        rk,
        "crawl4ai.google.serp.organic",
        input,
        &format!("rank:{}:{}:{num}", mk.gl, h32(keyword)),
        true,
    )
    .await;
    if !g.ok {
        return Serp {
            ok: false,
            rows: vec![],
            features: vec![],
            cost: g.cost,
            depth: num,
        };
    }
    let (ok, rows, features) = parse_crawl4ai(&g.body, site);
    Serp {
        ok,
        rows,
        features,
        cost: g.cost,
        depth: num,
    }
}
async fn via_anyapi(
    s: &Search,
    ctx: &Ctx,
    rk: Option<&str>,
    keyword: &str,
    mk: &Mk,
    site: &str,
) -> Serp {
    let (mut rows, mut cost, mut ok): (Vec<Row>, f64, bool) = (vec![], 0., false);
    for page in [1u32, 2] {
        let mut input = json!({ "query": keyword, "gl": mk.gl, "hl": mk.hl, "page": page });
        if let Some(l) = &mk.location {
            input["location"] = json!(l);
        }
        let g = call(
            s,
            ctx,
            rk,
            "anyapi.google.serp.organic",
            input,
            &format!("rank:{}:{}:p{page}", mk.gl, h32(keyword)),
            false,
        )
        .await;
        cost += g.cost;
        if !g.ok {
            break;
        }
        let (pok, prows) = parse_anyapi(&g.body);
        if !pok {
            break;
        }
        ok = true;
        let base = if page == 1 {
            0.
        } else {
            (rows.len() as f64).max(10.)
        };
        for r in prows {
            rows.push(Row {
                pos: if r.pos > base { r.pos } else { base + r.pos },
                url: r.url,
            });
        }
        if rows.iter().any(|r| on_site(&r.url, site)) {
            break;
        }
    }
    Serp {
        ok,
        rows,
        features: vec![],
        cost,
        depth: 20,
    }
}
async fn via_dataforseo(
    s: &Search,
    ctx: &Ctx,
    rk: Option<&str>,
    keyword: &str,
    mk: &Mk,
    depth: u32,
) -> Serp {
    let input = json!([{ "keyword": keyword, "location_code": mk.loc, "language_code": mk.hl, "depth": depth }]);
    let g = call(
        s,
        ctx,
        rk,
        "dataforseo.google.serp.organic",
        input,
        &format!("rank:{}:{}:d{depth}", mk.gl, h32(keyword)),
        false,
    )
    .await;
    if !g.ok {
        return Serp {
            ok: false,
            rows: vec![],
            features: vec![],
            cost: g.cost,
            depth,
        };
    }
    let (ok, rows, types) = parse_dataforseo(&g.body);
    let features = types
        .iter()
        .filter(|t| *t != "organic")
        .filter_map(|t| feature_name(t))
        .map(|n| Feature {
            name: n.into(),
            you: false,
        })
        .collect();
    Serp {
        ok,
        rows,
        features,
        cost: g.cost,
        depth,
    }
}
fn best<'a>(rows: impl Iterator<Item = &'a Row>) -> Option<&'a Row> {
    let mut b: Option<&Row> = None;
    for r in rows {
        if b.is_none_or(|x| r.pos < x.pos) {
            b = Some(r);
        }
    }
    b
}
fn above_of(s: &Serp, rivals: &[String], pos: Option<f64>) -> Vec<Above> {
    let mut out: Vec<Above> = rivals
        .iter()
        .filter_map(|d| {
            best(
                s.rows
                    .iter()
                    .filter(|r| on_site(&r.url, d) && pos.is_none_or(|p| r.pos < p)),
            )
            .map(|h| Above {
                domain: host_of(d),
                url: h.url.clone(),
                pos: h.pos,
            })
        })
        .collect();
    out.sort_by(|a, b| {
        a.pos
            .partial_cmp(&b.pos)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}
/// Where the site ranks for a keyword (top 100), its URL, and the SERP features shown.
pub async fn rank_check(
    s: &Search,
    keyword: &str,
    site: &str,
    market: &TMarket,
    ctx: &Ctx,
    run_key: Option<&str>,
    rivals: &[String],
) -> Result<RankResult, CheckError> {
    let mk = market_of(market).map_err(|message| CheckError {
        message,
        detail: None,
    })?;
    let mut cost = 0.;
    let mut sp = via_crawl4ai(s, ctx, run_key, keyword, &mk, 20, site).await;
    cost += sp.cost;
    if !sp.ok {
        sp = via_anyapi(s, ctx, run_key, keyword, &mk, site).await;
        cost += sp.cost;
    }
    if !sp.ok {
        sp = via_dataforseo(s, ctx, run_key, keyword, &mk, 20).await;
        cost += sp.cost;
    }
    if !sp.ok {
        return Err(CheckError {
            message: "Couldn't check this keyword's position this week".into(),
            detail: Some(format!(
                "all SERP routes failed for \"{}\"",
                js::slice(keyword, 60)
            )),
        });
    }
    let features = sp.features.clone();
    if let Some(top) = best(sp.rows.iter().filter(|r| on_site(&r.url, site))) {
        return Ok(RankResult {
            pos: Some(top.pos),
            url: Some(top.url.clone()),
            features,
            cost_usd: round6(cost),
            depth: sp.depth,
            above: above_of(&sp, rivals, Some(top.pos)),
        });
    }
    let mut deep = via_crawl4ai(s, ctx, run_key, keyword, &mk, 100, site).await;
    cost += deep.cost;
    if !deep.ok {
        deep = via_dataforseo(s, ctx, run_key, keyword, &mk, 100).await;
        cost += deep.cost;
    }
    let hit = if deep.ok {
        best(deep.rows.iter().filter(|r| on_site(&r.url, site))).cloned()
    } else {
        None
    };
    let pos = hit.as_ref().map(|h| h.pos);
    Ok(RankResult {
        pos,
        url: hit.map(|h| h.url),
        features: if features.is_empty() {
            deep.features.clone()
        } else {
            features
        },
        cost_usd: round6(cost),
        depth: if deep.ok { 100 } else { sp.depth },
        above: above_of(if deep.ok { &deep } else { &sp }, rivals, pos),
    })
}

// ---- AI visibility --------------------------------------------------------------------------------------------------
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub name: String,
    pub domain: String,
    pub at: usize,
}
static TLD: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"(?i)\.[a-z.]+$").expect("re"));
/// Brands in the order the answer first names them (by name, or by domain). `brands` = (domain, name), in order.
/// Accents folded ("Café" → "Cafe").
pub fn fold_accents(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    s.nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .collect()
}
/// Text made safe to match brand names in: links and emails blanked out (same length, so positions
/// hold), accents folded.
pub fn matchable(text: &str) -> String {
    static LINK: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r#"(?i)\bhttps?://[^\s)\]>"']+"#).expect("re"));
    static MAIL: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"\b[\w.+-]+@[\w-]+(\.[\w-]+)+\b").expect("re"));
    let t = fold_accents(text);
    let blank = |c: &regex::Captures| " ".repeat(c[0].encode_utf16().count());
    let t = LINK.replace_all(&t, blank);
    MAIL.replace_all(&t, blank).into_owned()
}
pub fn brands_in_order(text0: &str, brands: &[(String, String)]) -> Vec<Found> {
    let mut found = vec![];
    let text = matchable(text0);
    let text = text.as_str();
    for (domain, name0) in brands {
        let name = &fold_accents(name0);
        let mut pats: Vec<String> = vec![];
        for p in [
            name.clone(),
            domain.clone(),
            TLD.replace(domain, "").into_owned(),
        ] {
            if !p.is_empty() && super::text::jlen(&p) >= 3 && !pats.contains(&p) {
                pats.push(p);
            }
        }
        let mut at: Option<usize> = None;
        for p in pats {
            let re = fancy_regex::Regex::new(&format!(
                r"(?i)(^|[^\p{{L}}\p{{N}}]){}(?![\p{{L}}\p{{N}}])",
                fancy_regex::escape(&p)
            ));
            if let Ok(re) = re
                && let Ok(Some(m)) = re.find(text)
                && at.is_none_or(|a| m.start() < a)
            {
                at = Some(m.start());
            }
        }
        if let Some(a) = at {
            found.push(Found {
                name: name0.clone(),
                domain: domain.clone(),
                at: a,
            });
        }
    }
    found.sort_by_key(|f| f.at);
    found
}
static GOTO: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"(?i)^https?://(www\.)?google\.[a-z.]+/goto\?").expect("re")
});
fn is_goto(u: &str) -> bool {
    GOTO.is_match(u)
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Source {
    pub domain: String,
    pub url: String,
}
fn first_str(v: &Value, keys: &[&str]) -> String {
    keys.iter()
        .map(|k| &v[*k])
        .find(|x| !x.is_null())
        .map(str_of)
        .unwrap_or_default()
}
fn sources_of(list: &[Value], by_label: &[(String, String)]) -> Vec<Source> {
    static UTM: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"[?&]utm_source=chatgpt\.com$").expect("re"));
    let mut out = vec![];
    let mut seen = HashSet::new();
    for s in list {
        let url = first_str(s, &["url", "link"]);
        let d = str_of(&s["domain"]);
        let mut domain = d.strip_prefix("www.").unwrap_or(&d).to_lowercase();
        if domain.is_empty() && !url.is_empty() && !is_goto(&url) {
            domain = host_of(&url);
        }
        if domain.is_empty() {
            let label = first_str(s, &["label", "title"]);
            domain = by_label
                .iter()
                .rev()
                .find(|(l, _)| *l == label)
                .map(|x| x.1.clone())
                .unwrap_or_default();
        }
        if domain.is_empty() {
            continue;
        }
        let clean = if is_goto(&url) {
            format!("https://{domain}")
        } else {
            UTM.replace(&url, "").into_owned()
        };
        if !seen.insert(clean.clone()) {
            continue;
        }
        out.push(Source { domain, url: clean });
    }
    out
}
pub fn parse_chatgpt(body: &Value) -> (String, Vec<Source>, Vec<String>) {
    let r = if body["result"].is_null() {
        body
    } else {
        &body["result"]
    };
    let mut named: Vec<String> = vec![];
    for e in r["entities"].as_array().into_iter().flatten() {
        let n = str_of(&e["name"]);
        if !n.is_empty() && !named.contains(&n) {
            named.push(n);
        }
    }
    let mut list = r["sources"].as_array().cloned().unwrap_or_default();
    list.extend(r["citationPills"].as_array().cloned().unwrap_or_default());
    (
        first_str(r, &["text", "markdown"]),
        sources_of(&list, &[]),
        named,
    )
}
pub struct Aio {
    pub text: String,
    pub sources: Vec<Source>,
    pub shown: bool,
    pub rank: (Option<f64>, Option<String>),
}
pub fn parse_ai_overview(body: &Value, site: &str) -> Aio {
    let r = if body["result"].is_null() {
        body
    } else {
        &body["result"]
    };
    let aio = &r["aioverview"];
    let by_label: Vec<(String, String)> = aio["relatedLinks"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|l| {
            let d = if l["domain"].is_null() {
                host_of(&str_of(&l["url"]))
            } else {
                str_of(&l["domain"])
            };
            (
                str_of(&l["label"]),
                d.strip_prefix("www.").unwrap_or(&d).to_owned(),
            )
        })
        .collect();
    static SEP: LazyLock<regex::Regex> = LazyLock::new(|| jre(r"\s|›", ""));
    let organic = r["organicResults"].as_array().cloned().unwrap_or_default();
    let mine = organic.iter().find(|o| {
        let link = str_of(&o["link"]);
        let u = if is_goto(&link) {
            SEP.split(&str_of(&o["displayedLink"]))
                .next()
                .unwrap_or("")
                .to_owned()
        } else {
            link
        };
        on_site(&u, site)
    });
    let shown = js::truthy(aio);
    let mut list = aio["sources"].as_array().cloned().unwrap_or_default();
    list.extend(aio["relatedLinks"].as_array().cloned().unwrap_or_default());
    Aio {
        text: first_str(aio, &["text", "markdown"]),
        shown,
        sources: if shown {
            sources_of(&list, &by_label)
        } else {
            vec![]
        },
        rank: match mine {
            Some(m) => {
                let link = str_of(&m["link"]);
                (
                    Some(js::to_number(&m["position"])),
                    (!is_goto(&link)).then_some(link),
                )
            }
            None => (None, None),
        },
    }
}
pub const ENGINES: [&str; 3] = ["ChatGPT", "Gemini", "AI Overview"];
#[derive(Debug, Clone)]
pub struct AiResult {
    pub text: String,
    pub brands: Vec<String>,
    pub you_at: Option<usize>,
    pub cited: bool,
    pub sources: Vec<Source>,
    pub named: Vec<String>,
    /// The web searches the AI ran to answer (when the engine reports them).
    pub searches: Vec<String>,
    pub cost_usd: f64,
    pub rank: Option<(Option<f64>, Option<String>)>,
}
pub const ALL_ENGINES: [&str; 5] = ["ChatGPT", "Gemini", "AI Overview", "Claude", "Perplexity"];
/// What one answer usually costs (shown before a probe; the real charge settles each call).
pub fn engine_usd(e: &str) -> f64 {
    match e {
        "ChatGPT" | "AI Overview" => 0.0028,
        "Gemini" => 0.0024,
        "Claude" => 0.05,
        "Perplexity" => 0.002,
        _ => 0.,
    }
}
static SEARCH_KEY: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"(?i)^(search_?queries|fan_?out_?queries|queries|query|search_query)$")
        .expect("re")
});
static LIST_KEY: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"(?i)^(search_?queries|fan_?out_?queries|queries)$").expect("re")
});
static ITEM_KEY: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^\d+$|^(text|value)$").expect("re"));
/// Every search query an engine reports it ran, wherever its response keeps them (walks the whole body).
pub fn searches_of(body: &Value) -> Vec<String> {
    fn walk(v: &Value, key: &str, depth: usize, out: &mut Vec<String>) {
        if depth > 8 || v.is_null() {
            return;
        }
        match v {
            Value::String(s) => {
                let t = crate::toolkit::js::trim(s);
                if SEARCH_KEY.is_match(key)
                    && t.encode_utf16().count() > 2
                    && s.encode_utf16().count() < 300
                    && !out.iter().any(|x| x == t)
                {
                    out.push(t.to_owned());
                }
            }
            Value::Array(a) => a.iter().for_each(|x| walk(x, key, depth + 1, out)),
            Value::Object(o) => {
                for (k, x) in o {
                    let next = if LIST_KEY.is_match(key) && ITEM_KEY.is_match(k) {
                        key
                    } else {
                        k
                    };
                    walk(x, next, depth + 1, out);
                }
            }
            _ => {}
        }
    }
    let mut out = vec![];
    walk(body, "", 0, &mut out);
    out.truncate(20);
    out
}
/// Every { url } an answer cites, wherever it sits.
fn urls_in(v: &Value, depth: usize, acc: &mut Vec<Value>) {
    if depth > 9 || v.is_null() {
        return;
    }
    match v {
        Value::Array(a) => a.iter().for_each(|x| urls_in(x, depth + 1, acc)),
        Value::Object(o) => {
            if let Some(u) = o.get("url").and_then(Value::as_str)
                && (u.starts_with("http://") || u.starts_with("https://"))
            {
                let mut x = json!({ "url": u });
                if let Some(t) = o.get("title").and_then(Value::as_str) {
                    x["title"] = json!(t);
                }
                acc.push(x);
            }
            for x in o.values() {
                if x.is_object() || x.is_array() {
                    urls_in(x, depth + 1, acc);
                }
            }
        }
        Value::String(s)
            if (s.starts_with("http://") || s.starts_with("https://"))
                && !s.chars().any(char::is_whitespace) =>
        {
            acc.push(json!({ "url": s }));
        }
        _ => {}
    }
}
/// Claude's answer (LLM responses): result[0].items[].sections[].text, annotations with urls.
pub fn parse_claude(body: &Value) -> (String, Vec<Source>) {
    let res = [&body["tasks"][0]["result"][0], &body["result"][0]]
        .into_iter()
        .find(|x| !x.is_null())
        .unwrap_or(body);
    let items = res["items"].as_array().cloned().unwrap_or_default();
    let texts: Vec<String> = items
        .iter()
        .flat_map(|it| match it["sections"].as_array() {
            Some(secs) => secs.iter().map(|s| str_of(&s["text"])).collect::<Vec<_>>(),
            None => vec![str_of(&it["text"])],
        })
        .filter(|t| !t.is_empty())
        .collect();
    let text = if texts.is_empty() {
        str_of(&res["text"])
    } else {
        texts.join("\n\n")
    };
    let mut acc = vec![];
    urls_in(
        if items.is_empty() { res } else { &res["items"] },
        0,
        &mut acc,
    );
    (text, sources_of(&acc, &[]))
}
/// Perplexity's own cited answer: output[].content[].text, url citations and search results.
pub fn parse_perplexity(body: &Value) -> (String, Vec<Source>) {
    let out = body["output"].as_array().cloned().unwrap_or_default();
    let texts: Vec<String> = out
        .iter()
        .flat_map(|o| o["content"].as_array().cloned().unwrap_or_default())
        .map(|c| str_of(&c["text"]))
        .filter(|t| !t.is_empty())
        .collect();
    let text = if texts.is_empty() {
        first_str(body, &["output_text", "text"])
    } else {
        texts.join("\n\n")
    };
    let mut acc = vec![];
    urls_in(
        &json!([out, body["citations"], body["search_results"]]),
        0,
        &mut acc,
    );
    (text, sources_of(&acc, &[]))
}
const CLAUDE_COUNTRIES: &str = "AR AT AU BE BR CA CH CL CN DE DK ES FI FR GB HK ID IN IT JP KR MX MY NL NO NZ PH PL PT RU SA SE TR TW US ZA";
/// Ask one engine one question once.
#[allow(clippy::too_many_arguments)]
pub async fn ai_check(
    s: &Search,
    question: &str,
    engine: &str,
    site: &str,
    brands: &[(String, String)],
    market: &TMarket,
    ctx: &Ctx,
    run_key: Option<&str>,
) -> Result<AiResult, CheckError> {
    let mk = market_of(market).map_err(|message| CheckError {
        message,
        detail: None,
    })?;
    let country = mk.gl.to_uppercase();
    let what = format!("ai:{engine}:{}:{}", mk.gl, h32(question));
    let (text, sources, named, cost, rank);
    let mut searches: Vec<String> = vec![];
    if engine == "Claude" || engine == "Perplexity" {
        let claude = engine == "Claude";
        let (ep, input) = if claude {
            let cc = if CLAUDE_COUNTRIES.split(' ').any(|c| c == country) {
                country.as_str()
            } else {
                "US"
            };
            (
                "dataforseo.x.ai-optimization-claude-llm-responses-live",
                json!([{ "user_prompt": js::slice(question, 500), "model_name": "claude-sonnet-5-5", "web_search": true, "force_web_search": true, "web_search_country_iso_code": cc, "max_output_tokens": 1200 }]),
            )
        } else {
            (
                "perplexity.web.answer.fast",
                json!({ "preset": "fast", "input": js::slice(question, 1000), "max_steps": 1, "max_output_tokens": 512 }),
            )
        };
        let g = call(s, ctx, run_key, ep, input, &what, false).await;
        let st = &g.body["tasks"][0]["status_code"];
        let failed = !g.ok
            || if claude {
                js::truthy(st) && *st != json!(20000)
            } else {
                g.body["status"] == "failed"
            };
        if failed {
            return Err(CheckError {
                message: format!("Couldn't get {engine}'s answer this time"),
                detail: g.why,
            });
        }
        let (t, src) = if claude {
            parse_claude(&g.body)
        } else {
            parse_perplexity(&g.body)
        };
        searches = searches_of(&g.body);
        if claude {
            static OPENER: LazyLock<regex::Regex> = LazyLock::new(|| {
                regex::Regex::new(r"(?i)^I['’]ll (search|look) [^\n]*\n+").expect("re")
            });
            text = OPENER.replace(&t, "").into_owned();
        } else {
            let asked = js::trim(question).to_lowercase();
            searches.retain(|x| js::trim(x).to_lowercase() != asked);
            text = t;
        }
        (sources, named, cost, rank) = (src, vec![], g.cost, None);
    } else if engine == "ChatGPT" || engine == "Gemini" {
        let ep = if engine == "ChatGPT" {
            "cloro.ai-search.chatgpt.scrape"
        } else {
            "cloro.ai-search.gemini.scrape"
        };
        let g = call(
            s,
            ctx,
            run_key,
            ep,
            json!({ "prompt": question, "country": country }),
            &what,
            false,
        )
        .await;
        if !g.ok || g.body["success"] == json!(false) {
            return Err(CheckError {
                message: format!("Couldn't get {engine}'s answer this time"),
                detail: g.why,
            });
        }
        (text, sources, named) = parse_chatgpt(&g.body);
        searches = searches_of(&g.body);
        cost = g.cost;
        rank = None;
    } else {
        let mut input = json!({ "query": question, "gl": country, "hl": mk.hl, "pages": 1, "include": { "aioverview": true } });
        if let Some(l) = &mk.location {
            input["location"] = json!(l);
        }
        let g = call(
            s,
            ctx,
            run_key,
            "cloro.google.serp.organic",
            input,
            &what,
            false,
        )
        .await;
        if !g.ok || g.body["success"] == json!(false) {
            return Err(CheckError {
                message: "Couldn't read Google's AI Overview this time".into(),
                detail: g.why,
            });
        }
        let p = parse_ai_overview(&g.body, site);
        (text, sources, named, cost, rank) = (p.text, p.sources, vec![], g.cost, Some(p.rank));
    }
    let order = brands_in_order(&text, brands);
    let me = host_of(site);
    let you = order.iter().position(|b| host_of(&b.domain) == me);
    let cited = sources
        .iter()
        .any(|x| on_site(&x.url, site) || x.domain == me || x.domain.ends_with(&format!(".{me}")));
    Ok(AiResult {
        text,
        brands: order.into_iter().map(|b| b.name).collect(),
        you_at: you.map(|i| i + 1),
        cited,
        sources,
        named,
        searches,
        cost_usd: round6(cost),
        rank,
    })
}
