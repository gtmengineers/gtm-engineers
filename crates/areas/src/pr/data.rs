//! Every outside read for PR, only through the data gateway (Node `pipeline/pr/data.ts`). Each call is tagged with the
//! company, has its own idempotency key per company + request + day, and a cost cap. Errors are plain words; the
//! screens never see a supplier.

use super::util::{iso_ms, jstr, or, parse_date, slice16, sv, txt};
use super::{BoxFut, Pr};
use regex::Regex;
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::LazyLock;

pub use super::util::{host_of, key_of};

pub const NEWS_MAX_USD: f64 = 0.01;
pub const PAGE_MAX_USD: f64 = 0.003;
pub const EMAIL_MAX_USD: f64 = 0.03;
pub const VERIFY_MAX_USD: f64 = 0.005;
pub const SPOTIFY_MAX_USD: f64 = 0.003;
pub const COMPANY_NEWS_MAX_USD: f64 = 0.02;

fn re(p: &str) -> Regex {
    Regex::new(p).expect("regex")
}

/// What a run has spent so far, in dollars.
#[derive(Debug, Default)]
pub struct Spend {
    pub usd: f64,
}

/// One gateway call: the body's `output` (or the body) on success, None on any failure. Adds the charge to spend.
#[allow(clippy::too_many_arguments)]
pub async fn call(
    pr: &Pr,
    company: &str,
    endpoint: &str,
    input: Value,
    key: &str,
    max_usd: f64,
    spend: &mut Spend,
    get: bool,
) -> Option<Value> {
    let ikey = slice16(&format!("pr:{company}:{key}:{}", pr.today()), 250);
    raw_call(pr, company, endpoint, input, &ikey, max_usd, spend, get)
        .await
        .map(|b| match b.get("output") {
            Some(o) if !o.is_null() => o.clone(),
            _ => b,
        })
        .filter(|b| !b.is_null())
}
/// The call itself: the body when it answered 2xx/3xx without a gateway error, else None.
#[allow(clippy::too_many_arguments)]
pub fn raw_call<'a>(
    pr: &'a Pr,
    company: &'a str,
    endpoint: &'a str,
    input: Value,
    ikey: &'a str,
    max_usd: f64,
    spend: &'a mut Spend,
    get: bool,
) -> BoxFut<'a, Option<Value>> {
    Box::pin(async move {
        let mut o = gtm_providers::CallOptions::new(company, ikey);
        o.max_cost_usd = Some(max_usd);
        if get {
            o.method = reqwest::Method::GET;
        }
        let mut attempts = gtm_providers::Attempts::default();
        let r = pr
            .providers
            .call(endpoint, &input, &o, &mut attempts, pr.now_ms())
            .await
            .ok()?;
        spend.usd += r.cost_usd;
        if r.status >= 400 || r.treg_error || r.pending {
            return None;
        }
        Some(r.body)
    })
}

// ---- dates ----------------------------------------------------------------------------------------------------------

/// "2 hours ago", "3 days ago", "Oct 30, 2026", ISO → ISO, or None.
pub fn date_of(v: &Value, now: i64) -> Option<String> {
    static REL: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)^(\d+)\s*(minute|min|hour|hr|day|week|month)s?\s+ago$"));
    static YEST: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^yesterday$"));
    let t = sv(v, 80);
    if t.is_empty() {
        return None;
    }
    if let Some(c) = REL.captures(&t) {
        let n: f64 = c[1].parse().ok()?;
        let u = c[2].to_lowercase();
        let ms = if u.starts_with("min") {
            60e3
        } else if u.starts_with('h') {
            36e5
        } else if u == "day" {
            864e5
        } else if u == "week" {
            6048e5
        } else {
            2592e6
        };
        return Some(iso_ms(now - (n * ms) as i64));
    }
    if YEST.is_match(&t) {
        return Some(iso_ms(now - 86_400_000));
    }
    let d = parse_date(&t)?;
    (d <= now + 86_400_000).then(|| iso_ms(d))
}

// ---- news -----------------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NewsRow {
    pub title: String,
    pub url: String,
    pub domain: String,
    pub author: String,
    pub outlet: String,
    pub published_at: Option<String>,
    pub snippet: String,
}

/// One provider-native news row → ours. Rows without a title or link are dropped.
pub fn news_row(r: &Value, now: i64) -> Option<NewsRow> {
    static TAIL: LazyLock<Regex> = LazyLock::new(|| re(r"\s+[-|]\s+[^-|]{2,40}$"));
    static HTTP: LazyLock<Regex> = LazyLock::new(|| re(r"^https?://"));
    static BY: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^by\s+"));
    static WWW: LazyLock<Regex> = LazyLock::new(|| re(r"^www\."));
    let url = sv(or(&[&r["url"], &r["link"], &r["id"]]), 600);
    let title = TAIL
        .replace(&sv(or(&[&r["title"], &r["headline"]]), 300), "")
        .into_owned();
    if !HTTP.is_match(&url) || title.is_empty() {
        return None;
    }
    let domain = host_of(&url);
    let empty = json!("");
    let a = if r["author"].is_array() {
        r["author"][0].clone()
    } else {
        or(&[
            &r["author"],
            &r["authors"][0]["name"],
            &r["authors"][0],
            &r["byline"],
            &empty,
        ])
        .clone()
    };
    let author = BY.replace(&sv(&a, 120), "").into_owned();
    let dom = json!(domain);
    let outlet = WWW
        .replace(
            &sv(
                or(&[
                    &r["publisher"],
                    &r["source"]["name"],
                    &r["source"],
                    &r["site_name"],
                    &r["meta_url"]["hostname"],
                    &dom,
                ]),
                120,
            ),
            "",
        )
        .into_owned();
    Some(NewsRow {
        title,
        url,
        author: if plausible_name(&author) {
            author
        } else {
            String::new()
        },
        outlet,
        published_at: date_of(
            or(&[
                &r["publishedDate"],
                &r["published_at"],
                &r["publishedAt"],
                &r["date"],
                &r["page_age"],
                &r["age"],
            ]),
            now,
        ),
        snippet: sv(
            or(&[
                &r["snippet"],
                &r["description"],
                &r["text"],
                &r["content"],
                &r["summary"],
            ]),
            400,
        ),
        domain,
    })
}

pub async fn search_news(
    pr: &Pr,
    company: &str,
    q: &str,
    spend: &mut Spend,
    limit: i64,
) -> Option<Vec<NewsRow>> {
    let out = call(
        pr,
        company,
        "treg.web.search.news",
        json!({ "q": q, "limit": limit }),
        // A longer read is its own call, never the short one's saved answer.
        &(if limit > 15 {
            format!("news:{}:{limit}", key_of(q))
        } else {
            format!("news:{}", key_of(q))
        }),
        NEWS_MAX_USD,
        spend,
        false,
    )
    .await?;
    let rows = if out["results"].is_array() {
        out["results"].as_array().cloned().unwrap_or_default()
    } else {
        out.as_array().cloned().unwrap_or_default()
    };
    let now = pr.now_ms();
    let mut seen = std::collections::HashSet::new();
    Some(
        rows.iter()
            .filter_map(|r| news_row(r, now))
            .filter(|r| seen.insert(r.url.clone()))
            .collect(),
    )
}

pub async fn company_news(pr: &Pr, company: &str, domain: &str, spend: &mut Spend) -> Vec<NewsRow> {
    let out = call(
        pr,
        company,
        "treg.companies.news",
        json!({ "domain": domain, "limit": 10 }),
        &format!("cnews:{domain}"),
        COMPANY_NEWS_MAX_USD,
        spend,
        false,
    )
    .await
    .unwrap_or(Value::Null);
    let now = pr.now_ms();
    or(&[&out["articles"], &out["output"]["articles"]])
        .as_array()
        .map(|a| a.iter().filter_map(|r| news_row(r, now)).collect())
        .unwrap_or_default()
}

// ---- pages and bylines ----------------------------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Page {
    pub text: String,
    pub author: String,
    pub title: String,
    pub links: Vec<String>,
}

/// A page's links (`https?://…`), at most 400.
pub fn links_in(text: &str) -> Vec<String> {
    static LINK: LazyLock<Regex> = LazyLock::new(|| re(r#"https?://[^\s)"'<>\]]+"#));
    LINK.find_iter(text)
        .map(|m| m.as_str().to_owned())
        .take(400)
        .collect()
}

/// The page out of the reader's answer (`pages[0]`, else `page`). None when nothing readable came back.
pub fn page_of(out: &Value) -> Option<Page> {
    let p = match &out["pages"][0] {
        Value::Null => &out["page"],
        p => p,
    };
    if p.is_null() {
        return None;
    }
    let text = slice16(
        &txt(or(&[
            &p["markdown"],
            &p["text"],
            &p["content"],
            &p["raw_content"],
            &p["rawContent"],
            &p["html"],
        ])),
        200_000,
    );
    if text.trim().is_empty() {
        return None;
    }
    let meta = or(&[&p["metadata"], &p["meta"]]);
    let a = sv(
        or(&[
            &meta["author"],
            &p["author"],
            &meta["article:author"],
            &meta["og:article:author"],
        ]),
        120,
    );
    Some(Page {
        links: links_in(&text),
        author: if plausible_name(&a) {
            a
        } else {
            byline_of(&text)
        },
        title: sv(or(&[&p["title"], &meta["title"]]), 300),
        text,
    })
}

/// A page read through the gateway (never fetched by us).
pub async fn read_page(pr: &Pr, company: &str, url: &str, spend: &mut Spend) -> Option<Page> {
    let out = call(
        pr,
        company,
        "treg.web.extract",
        json!({ "url": url }),
        &format!("page:{}", key_of(url)),
        PAGE_MAX_USD,
        spend,
        false,
    )
    .await?;
    page_of(&out)
}

/// Looks like a person's name: 2–4 capitalized words, no digits, not a desk ("Staff", "Editorial Team").
pub fn plausible_name(n: &str) -> bool {
    static BAD: LazyLock<Regex> = LazyLock::new(|| re(r"[0-9]|@|https?:"));
    static DESK: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?i)\b(staff|team|editor(s|ial)?|desk|newsroom|contributors?|press|wire|reuters|associated|admin|guest)\b",
        )
    });
    static WORD: LazyLock<Regex> = LazyLock::new(|| re(r"^[A-Z][\p{L}'’.-]*$"));
    static PART: LazyLock<Regex> = LazyLock::new(|| re(r"^(de|van|von|da|di|del|la|le)$"));
    let t = n.trim();
    if t.is_empty() || BAD.is_match(t) || super::util::len16(t) > 60 || DESK.is_match(t) {
        return false;
    }
    let w: Vec<&str> = t.split_whitespace().collect();
    (2..=4).contains(&w.len()) && w.iter().all(|x| WORD.is_match(x) || PART.is_match(x))
}

/// "By Dana Whitfield" (or "Written by …", "Author: …") near the top of an article's text; else JSON-LD's author.
pub fn byline_of(text: &str) -> String {
    static P1: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?:^|\n|\|)\s*(?:[Ww]ritten\s+)?[Bb]y[ \t]+\[?([A-Z][\p{L}'’.-]+(?:[ \t]+(?:[A-Z][\p{L}'’.-]+|de|van|von|da|di|del|la|le)){1,3})\]?",
        )
    });
    static P2: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"[Aa]uthor[ \t]*:[ \t]*\[?([A-Z][\p{L}'’.-]+(?:[ \t]+(?:[A-Z][\p{L}'’.-]+|de|van|von|da|di|del|la|le)){1,3})",
        )
    });
    static LD: LazyLock<Regex> =
        LazyLock::new(|| re(r#""author"\s*:\s*(?:\[\s*)?\{[^}]*"name"\s*:\s*"([^"]+)""#));
    let head = slice16(text, 6000);
    for p in [&*P1, &*P2] {
        if let Some(c) = p.captures(&head)
            && plausible_name(&c[1])
        {
            return c[1].to_owned();
        }
    }
    LD.captures(text)
        .map(|c| c[1].to_owned())
        .filter(|n| plausible_name(n))
        .unwrap_or_default()
}

// ---- email ----------------------------------------------------------------------------------------------------------

/// A verification answer → "verified" | "catch_all" | None (invalid, unknown or no answer: not pitchable).
pub fn verdict_of(v: &Value) -> Option<&'static str> {
    static CATCH: LazyLock<Regex> = LazyLock::new(|| re(r"accept|catch"));
    let st = txt(&v["status"]).to_lowercase();
    if v["valid"] == true || st == "valid" || st == "deliverable" {
        Some("verified")
    } else if CATCH.is_match(&st) {
        Some("catch_all")
    } else {
        None
    }
}

/// Find a work email for a name at a domain, then verify it. None when none was found or it's invalid.
pub async fn find_email(
    pr: &Pr,
    company: &str,
    full_name: &str,
    domain: &str,
    spend: &mut Spend,
) -> Option<(String, &'static str)> {
    static OK: LazyLock<Regex> = LazyLock::new(|| re(r"^[^\s@]+@[^\s@]+\.[a-z]{2,}$"));
    if full_name.is_empty() || domain.is_empty() {
        return None;
    }
    let f = call(
        pr,
        company,
        "treg.people.email.find",
        json!({ "full_name": full_name, "domain": domain }),
        &format!("email:{}", key_of(&format!("{full_name}@{domain}"))),
        EMAIL_MAX_USD,
        spend,
        false,
    )
    .await
    .unwrap_or(Value::Null);
    let email = txt(&f["email"]).trim().to_lowercase();
    if !OK.is_match(&email) {
        return None;
    }
    let v = call(
        pr,
        company,
        "treg.people.email.verify",
        json!({ "email": email }),
        &format!("verify:{}", key_of(&email)),
        VERIFY_MAX_USD,
        spend,
        false,
    )
    .await
    .unwrap_or(Value::Null);
    verdict_of(&v).map(|s| (email, s))
}

// ---- podcasts -------------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Show {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub about: String,
    pub url: String,
}
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Episode {
    pub title: String,
    pub date: Option<String>,
    pub url: String,
}

/// Every object in a JSON tree, depth first (the podcast responses aren't documented: read shape-agnostic).
fn walk<'a>(x: &'a Value, depth: usize, out: &mut Vec<&'a Value>) {
    if depth > 8 {
        return;
    }
    match x {
        Value::Object(o) => {
            out.push(x);
            for v in o.values() {
                walk(v, depth + 1, out);
            }
        }
        Value::Array(a) => {
            for v in a {
                walk(v, depth + 1, out);
            }
        }
        _ => {}
    }
}
fn show_id_of(o: &Value) -> String {
    static ID: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?:spotify:show:|/show/)([A-Za-z0-9]{10,30})"));
    let empty = json!("");
    let u = jstr(or(&[
        &o["uri"],
        &o["url"],
        &o["external_urls"]["spotify"],
        &o["href"],
        &o["id"],
        &empty,
    ]));
    if let Some(c) = ID.captures(&u) {
        return c[1].to_owned();
    }
    if o["type"] == "show" || o["__typename"] == "Podcast" {
        txt(&o["id"])
    } else {
        String::new()
    }
}

pub fn shows_of(body: &Value) -> Vec<Show> {
    static TAG: LazyLock<Regex> = LazyLock::new(|| re(r"<[^>]+>"));
    let mut all = vec![];
    walk(body, 0, &mut all);
    let mut out: Vec<Show> = vec![];
    for o in all {
        let id = show_id_of(o);
        let name = sv(or(&[&o["name"], &o["title"]]), 200);
        if id.is_empty() || name.is_empty() || out.iter().any(|s| s.id == id) {
            continue;
        }
        out.push(Show {
            publisher: sv(
                or(&[
                    &o["publisher"]["name"],
                    &o["publisher"],
                    &o["author"],
                    &o["owner"]["name"],
                ]),
                120,
            ),
            about: TAG
                .replace_all(
                    &sv(
                        or(&[&o["description"], &o["htmlDescription"], &o["summary"]]),
                        600,
                    ),
                    "",
                )
                .into_owned(),
            url: format!("https://open.spotify.com/show/{id}"),
            id,
            name,
        });
    }
    out
}

pub fn episodes_of(body: &Value, now: i64) -> Vec<Episode> {
    static IS: LazyLock<Regex> = LazyLock::new(|| re(r"spotify:episode:|/episode/"));
    static ID: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?:spotify:episode:|/episode/)([A-Za-z0-9]+)"));
    let mut all = vec![];
    walk(body, 0, &mut all);
    let mut out: Vec<Episode> = vec![];
    for o in all {
        let uri = txt(or(&[&o["uri"], &o["external_urls"]["spotify"]]));
        let is_ep = IS.is_match(&uri) || o["type"] == "episode" || o["__typename"] == "Episode";
        let title = sv(or(&[&o["name"], &o["title"]]), 300);
        if !is_ep || title.is_empty() || out.iter().any(|e| e.title == title) {
            continue;
        }
        let rd = &o["releaseDate"];
        let date = date_of(
            or(&[
                &o["release_date"],
                &rd["isoString"],
                &rd["date"],
                rd,
                &o["published_at"],
            ]),
            now,
        );
        out.push(Episode {
            title,
            date,
            url: ID
                .captures(&uri)
                .map(|c| format!("https://open.spotify.com/episode/{}", &c[1]))
                .unwrap_or_default(),
        });
    }
    out.sort_by_key(|e| std::cmp::Reverse(e.date.clone().unwrap_or_default()));
    out
}

pub async fn search_shows(pr: &Pr, company: &str, q: &str, spend: &mut Spend) -> Option<Vec<Show>> {
    let out = call(
        pr,
        company,
        "scrapecreators.x.v1-spotify-search",
        json!({ "query": q }),
        &format!("pods:{}", key_of(q)),
        SPOTIFY_MAX_USD,
        spend,
        true,
    )
    .await?;
    Some(shows_of(&out))
}
pub async fn show_episodes(pr: &Pr, company: &str, id: &str, spend: &mut Spend) -> Vec<Episode> {
    match call(
        pr,
        company,
        "scrapecreators.x.v1-spotify-podcast-episodes",
        json!({ "id": id }),
        &format!("eps:{id}"),
        SPOTIFY_MAX_USD,
        spend,
        true,
    )
    .await
    {
        Some(out) => episodes_of(&out, pr.now_ms()),
        None => vec![],
    }
}

// ---- review profiles ------------------------------------------------------------------------------------------------

/// Review count and rating from a G2 / Capterra profile page's text ("1,234 reviews", "4.6 out of 5").
pub fn reviews_of(text: &str) -> (Option<i64>, Option<f64>) {
    static C1: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)(\d[\d,]*)\s+(?:verified\s+)?(?:user\s+)?reviews?\b"));
    static C2: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)reviews?\s*\(\s*(\d[\d,]*)\s*\)"));
    static RT: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)(\d(?:\.\d)?)\s*(?:out of 5|/\s*5\b|stars?)"));
    let t = text.replace('\u{a0}', " ");
    let c = C1.captures(&t).or_else(|| C2.captures(&t));
    let count = c.and_then(|c| c[1].replace(',', "").parse::<i64>().ok());
    let rating = RT
        .captures(&t)
        .and_then(|r| r[1].parse::<f64>().ok())
        .filter(|r| (0. ..=5.).contains(r));
    (count, rating)
}

// ---- the search results for a keyword (Search's SERP read, organic only) --------------------------------------------

pub const SERP_MAX_USD: f64 = 0.005;

/// `{ gl, hl, countryName }` for a market. A country or language we don't know is said, never swapped.
pub fn market_codes(country: &str, language: &str) -> Result<(String, String, String), String> {
    let p = crate::market::place(country, language)?;
    Ok((p.upper(), p.lang.to_owned(), p.name.to_owned()))
}

/// One organic result.
#[derive(Debug, Clone)]
pub struct Organic {
    pub pos: i64,
    pub url: String,
    pub title: String,
}

fn is_google_redirect(u: &str) -> bool {
    static G: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)^https?://(www\.)?google\.[a-z.]+/(goto|url)\b"));
    G.is_match(u)
}
fn from_cloro(body: &Value) -> Option<Vec<Organic>> {
    let r = &body["result"];
    if !super::util::truthy(&body["success"]) || r.is_null() {
        return None;
    }
    let organic: Vec<Organic> = r["organicResults"]
        .as_array()
        .map(|a| {
            a.iter()
                .enumerate()
                .map(|(i, o)| Organic {
                    pos: {
                        let p = super::util::js_number(&o["position"]);
                        if p.is_nan() || p == 0. {
                            i as i64 + 1
                        } else {
                            p as i64
                        }
                    },
                    url: txt(&o["link"]),
                    title: txt(&o["title"]),
                })
                .filter(|o| {
                    (o.url.starts_with("http://") || o.url.starts_with("https://"))
                        && !is_google_redirect(&o.url)
                })
                .collect()
        })
        .unwrap_or_default();
    (!organic.is_empty()).then(|| organic.into_iter().take(10).collect())
}
fn from_dfs(body: &Value) -> Option<Vec<Organic>> {
    let items = body["tasks"][0]["result"][0]["items"].as_array()?;
    let mut organic: Vec<Organic> = vec![];
    for o in items.iter().filter(|i| i["type"] == "organic").take(10) {
        let mut url = txt(&o["url"]);
        if is_google_redirect(&url)
            && let Ok(u) = url::Url::parse(&url)
        {
            let q: std::collections::HashMap<_, _> = u.query_pairs().into_owned().collect();
            if let Some(d) = q
                .get("url")
                .or_else(|| q.get("q"))
                .filter(|d| d.starts_with("http://") || d.starts_with("https://"))
            {
                url = d.clone();
            }
        }
        let p = super::util::js_number(&o["rank_group"]);
        organic.push(Organic {
            pos: if p.is_nan() || p == 0. {
                organic.len() as i64 + 1
            } else {
                p as i64
            },
            url,
            title: txt(&o["title"]),
        });
    }
    (!organic.is_empty()).then_some(organic)
}

/// The top 10 for a keyword in a market (cheap route first, then the fallback), with what it cost. Err carries the
/// cost already spent, as Search's `SearchDataError`.
pub async fn serp(
    pr: &Pr,
    company: &str,
    keyword: &str,
    country: &str,
    language: &str,
) -> Result<(Vec<Organic>, f64), f64> {
    let (gl, hl, name) = market_codes(country, language).map_err(|_| 0.)?;
    let kw = keyword.trim().to_lowercase();
    let ceiling = SERP_MAX_USD * 2.;
    let day = iso_ms(pr.now_ms())[..10].to_owned();
    let mut spend = Spend::default();
    let key = |k: String| slice16(&format!("search:{company}:{k}:{day}"), 250);
    if spend.usd + SERP_MAX_USD <= ceiling + 1e-9
        && let Some(b) = raw_call(
            pr,
            company,
            "cloro.google.serp.organic",
            json!({ "query": kw, "gl": gl, "hl": hl, "device": "desktop", "pages": 1, "include": { "aioverview": true } }),
            &key(format!("serp:{gl}:{hl}:{kw}")),
            SERP_MAX_USD,
            &mut spend,
            false,
        )
        .await
        && let Some(o) = from_cloro(&b)
    {
        return Ok((o, round6(spend.usd)));
    }
    if spend.usd + SERP_MAX_USD <= ceiling + 1e-9
        && let Some(b) = raw_call(
            pr,
            company,
            "dataforseo.x.serp-google-organic-live-advanced",
            json!([{ "keyword": kw, "location_name": name, "language_code": hl, "depth": 10, "device": "desktop", "load_async_ai_overview": true, "people_also_ask_click_depth": 1 }]),
            &key(format!("serp2:{gl}:{hl}:{kw}")),
            SERP_MAX_USD,
            &mut spend,
            false,
        )
        .await
        && let Some(o) = from_dfs(&b)
    {
        return Ok((o, round6(spend.usd)));
    }
    Err(round6(spend.usd))
}
fn round6(n: f64) -> f64 {
    (n * 1e6).round() / 1e6
}
