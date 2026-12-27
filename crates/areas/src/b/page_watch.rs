//! Page watch (the app's `pipeline/b/page-watch.ts`): a page trigger's page is checked every 6
//! hours, and a change in its text starts what the trigger does. A free fetch first (the safe fetch: outside addresses
//! only); the paid page reader only when the customer switched it on for that page. The first look is the baseline;
//! after that, lines added or removed (noise such as "3 minutes ago" and the copyright line left out) make one
//! 'page.changed' event. The comparison is on the page's text, never its code.
use super::jobs::{Opts, enqueue};
use super::triggers::{at, event_line};
use super::{Error, R};
use crate::toolkit::js;
use crate::wh::store::stringify;
use chrono::{DateTime, Utc};
use regex::Regex;
use serde_json::{Map, Value, json};
use sqlx::{PgPool, Row};
use std::sync::LazyLock;
use std::time::Duration;

pub const EVERY_HOURS: i64 = 6;
pub const PAID_MAX_USD: f64 = 0.01;
const UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0 Safari/537.36";
const MAX_BODY: usize = 100_000;
/// Less readable text than this: the page needs a browser.
const MIN_TEXT: usize = 200;

/// A page's HTML through the safe fetch (None: blocked, failed, not a 2xx, or not HTML/text).
async fn fetch_html(url: &str) -> Option<String> {
    let headers = [
        ("user-agent", UA),
        ("accept", "text/html,application/xhtml+xml;q=0.9,*/*;q=0.8"),
    ];
    let r = crate::site::safe_fetch::get(url, &headers, Duration::from_secs(15), 4_000_000)
        .await
        .ok()?;
    let ct = r
        .content_type
        .unwrap_or_else(|| "text/html".into())
        .to_lowercase();
    if !(200..300).contains(&r.status) || !(ct.contains("html") || ct.contains("text")) {
        return None;
    }
    Some(r.body)
}
/// The page from the checks' own server, when one is set (`safe_fetch::get` asks first).
pub(crate) async fn for_checks(
    url: &str,
    headers: &[(&str, &str)],
) -> Option<Option<crate::site::safe_fetch::Page>> {
    let addr = test_dial()?;
    Some(dial_for_checks(url, headers, addr).await)
}
/// Local checks only (debug builds): `PAGE_WATCH_TEST_DIAL=127.0.0.1:<port>` sends every page fetch to a test server
/// there, as the app's checks do with `setSafeFetchLookup` / `setSafeFetchDialer`. Never in a release build.
fn test_dial() -> Option<std::net::SocketAddr> {
    if !cfg!(debug_assertions) {
        return None;
    }
    std::env::var("PAGE_WATCH_TEST_DIAL").ok()?.parse().ok()
}
async fn dial_for_checks(
    url: &str,
    headers: &[(&str, &str)],
    addr: std::net::SocketAddr,
) -> Option<crate::site::safe_fetch::Page> {
    let u = url::Url::parse(url).ok()?;
    let host = u.host_str()?.to_owned();
    let mut target = u.clone();
    target.set_scheme("http").ok()?;
    target.set_host(Some(&addr.ip().to_string())).ok()?;
    target.set_port(Some(addr.port())).ok()?;
    let c = gtm_providers::http_builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .build()
        .ok()?;
    let mut rq = c.get(target).header("host", host);
    for (k, v) in headers {
        rq = rq.header(*k, *v);
    }
    let r = rq.send().await.ok()?;
    let status = r.status().as_u16();
    let content_type = r
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    Some(crate::site::safe_fetch::Page {
        status,
        url: url.to_owned(),
        body: r.text().await.ok()?,
        content_type,
    })
}
/// The paid page reader. With live data off (mock data, or no data key) it reads nothing and costs nothing, as the
/// app's does then; the live reader comes with the data calls' port.
async fn extract(_company: &str, _url: &str) -> (Option<String>, f64) {
    (None, 0.)
}

/// A web address someone typed → https URL, or None. Never an IP or a name without a dot.
pub fn page_url(s: &str) -> Option<String> {
    let t = js::trim(s);
    if t.is_empty() {
        return None;
    }
    let lower = t.to_lowercase();
    let raw = if lower.starts_with("http://") || lower.starts_with("https://") {
        t.to_owned()
    } else {
        format!("https://{t}")
    };
    let mut u = url::Url::parse(&raw).ok()?;
    let host = u.host_str().unwrap_or("").to_owned();
    if !matches!(u.scheme(), "http" | "https")
        || !u.username().is_empty()
        || u.password().is_some()
        || !host.contains('.')
        || host.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        || host.contains(':')
    {
        return None;
    }
    u.set_fragment(None);
    Some(u.to_string())
}

/// `[tT][iI]…`: a tag name in any case (ASCII only, as JavaScript's `i` flag without `u`).
fn any_case(word: &str) -> String {
    word.chars()
        .map(|c| {
            if c.is_ascii_alphabetic() {
                format!("[{}{}]", c.to_ascii_lowercase(), c.to_ascii_uppercase())
            } else {
                regex::escape(&c.to_string())
            }
        })
        .collect()
}
fn re(p: &str) -> Regex {
    Regex::new(p).expect("pattern")
}

static ENTITY: LazyLock<Regex> =
    LazyLock::new(|| re(r"&(#[0-9]+|#[xX][0-9a-fA-F]+|[A-Za-z0-9_]+);"));
const ENT: &[(&str, &str)] = &[
    ("amp", "&"),
    ("lt", "<"),
    ("gt", ">"),
    ("quot", "\""),
    ("apos", "'"),
    ("nbsp", " "),
    ("#39", "'"),
    ("mdash", "—"),
    ("ndash", "–"),
    ("hellip", "…"),
    ("rsquo", "’"),
    ("lsquo", "‘"),
    ("rdquo", "”"),
    ("ldquo", "“"),
];
/// HTML entities → text (the named few, and numbered ones).
fn ent(t: &str) -> String {
    ENTITY
        .replace_all(t, |c: &regex::Captures| {
            let m = &c[0];
            let e = &c[1];
            let el = e.to_lowercase();
            if let Some((_, v)) = ENT.iter().find(|(k, _)| *k == el) {
                return (*v).to_owned();
            }
            let Some(num) = e.strip_prefix('#') else {
                return m.to_owned();
            };
            let n = match num.strip_prefix(['x', 'X']) {
                Some(h) => u128::from_str_radix(h, 16).ok(),
                None => num.parse::<u128>().ok(),
            };
            match n {
                // A lone surrogate is written as U+FFFD once the text is saved.
                Some(n) if n <= 0x10_FFFF => {
                    char::from_u32(n as u32).unwrap_or('\u{FFFD}').to_string()
                }
                _ => m.to_owned(),
            }
        })
        .into_owned()
}

static TITLE: LazyLock<Regex> = LazyLock::new(|| {
    let t = any_case("title");
    re(&format!(r"<{t}[^>]*>([\s\S]*?)</{t}>"))
});
static HEAD: LazyLock<Regex> = LazyLock::new(|| {
    let t = any_case("head");
    re(&format!(r"<{t}[\s\S]*?</{t}>"))
});
static HIDDEN: LazyLock<Regex> = LazyLock::new(|| {
    // `<(script|…)[\s\S]*?<\/\1>`: the same tries in the same order, spelled out (no back-references here).
    let alts: Vec<String> = ["script", "style", "noscript", "svg", "template", "iframe"]
        .iter()
        .map(|t| {
            let t = any_case(t);
            format!(r"<{t}[\s\S]*?</{t}>")
        })
        .collect();
    re(&alts.join("|"))
});
static COMMENT: LazyLock<Regex> = LazyLock::new(|| re(r"<!--[\s\S]*?-->"));
static BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    let tags = "p|div|section|article|header|footer|nav|main|aside|li|ul|ol|tr|table|h[1-6]|br|hr|dd|dt|dl|figure|figcaption|blockquote|button|label|form|option";
    let names: Vec<String> = tags
        .split('|')
        .map(|t| {
            if t == "h[1-6]" {
                "[hH][1-6]".to_owned()
            } else {
                any_case(t)
            }
        })
        .collect();
    // `\b[^>]*>` with JavaScript's ASCII word boundary: the tag name ends, then anything up to `>`.
    re(&format!(
        r"</?(?:{})(?:>|[^A-Za-z0-9_>][^>]*>)",
        names.join("|")
    ))
});
static TAG: LazyLock<Regex> = LazyLock::new(|| re(r"<[^>]+>"));
static SPACES: LazyLock<Regex> = LazyLock::new(|| re(&format!("[{}]+", js::WS)));

/// A page's HTML → its title and its visible text, one line per block.
pub fn html_text(html: &str) -> (String, String) {
    let title = TITLE
        .captures(html)
        .and_then(|c| c.get(1))
        .map_or("", |m| m.as_str());
    let title = ent(title);
    let title = js::trim(&SPACES.replace_all(&title, " ")).to_owned();
    let body = HEAD.replace(html, " ");
    let body = HIDDEN.replace_all(&body, " ");
    let body = COMMENT.replace_all(&body, " ");
    let body = BLOCK.replace_all(&body, "\n");
    let body = TAG.replace_all(&body, " ");
    (js::slice(&title, 200), lines(&ent(&body)).join("\n"))
}

/// Clean lines: trimmed, no blanks, no repeats, markdown marks off.
pub fn lines(t: &str) -> Vec<String> {
    static SPLIT: LazyLock<Regex> = LazyLock::new(|| re(r"\n+"));
    static INNER: LazyLock<Regex> = LazyLock::new(|| re("[ \t\u{a0}]+"));
    static EDGES: LazyLock<Regex> =
        LazyLock::new(|| re(&format!(r"^[#>*\-{ws}|]+|[{ws}|]+$", ws = js::WS)));
    static MARKS: LazyLock<Regex> = LazyLock::new(|| re(r"\*\*|__|`"));
    let mut seen: Vec<String> = vec![];
    for l in SPLIT.split(t) {
        let l = INNER.replace_all(l, " ");
        let l = EDGES.replace_all(&l, "");
        let l = MARKS.replace_all(&l, "");
        let l = js::trim(&l).to_owned();
        if l.encode_utf16().count() >= 2 && !seen.contains(&l) {
            seen.push(l);
        }
    }
    seen
}

/// Changes that aren't changes: times, counters, copyright years.
static NOISE: LazyLock<Regex> = LazyLock::new(|| {
    let ws = js::WS;
    let dot = r"[^\n\r\u{2028}\u{2029}]";
    re(&format!(
        r"(?i)(?-u:\b)[0-9]+[{ws}]*(s|sec|secs|seconds?|m|mins?|minutes?|h|hrs?|hours?|d|days?)[{ws}]+ago(?-u:\b)|^(©|copyright)|(?-u:\b)copyright(?-u:\b)|^(updated|last updated|posted)(?-u:\b){dot}{{0,40}}$|^[0-9]{{1,2}}:[0-9]{{2}}([{ws}]?[ap]m)?$"
    ))
});
/// What changed between two looks, as lines added and removed (noise left out).
pub fn diff_text(before: &str, after: &str) -> (Vec<String>, Vec<String>) {
    let (a, b) = (lines(before), lines(after));
    (
        b.iter()
            .filter(|l| !a.contains(l) && !NOISE.is_match(l))
            .cloned()
            .collect(),
        a.iter()
            .filter(|l| !b.contains(l) && !NOISE.is_match(l))
            .cloned()
            .collect(),
    )
}

/// A page trigger's last look.
#[derive(Debug, Clone)]
pub struct Watch {
    pub url: String,
    pub reader: Option<String>,
    pub title: Option<String>,
    pub body: Option<String>,
    pub checked_at: Option<DateTime<Utc>>,
    pub changed_at: Option<DateTime<Utc>>,
    pub error: Option<String>,
}
pub async fn watch_of(db: &PgPool, company: &str, trigger: &str) -> R<Option<Watch>> {
    let r = sqlx::query("select url, reader, title, body, checked_at, changed_at, error from page_watches where company_id = $1::uuid and trigger_id = $2")
        .bind(company)
        .bind(trigger)
        .fetch_optional(db)
        .await?;
    Ok(r.map(|r| Watch {
        url: r.get("url"),
        reader: r.get("reader"),
        title: r.get("title"),
        body: r.get("body"),
        checked_at: r.get("checked_at"),
        changed_at: r.get("changed_at"),
        error: r.get("error"),
    }))
}

/// One look's result: first | same | changed | failed, its line, what it cost.
#[derive(Debug, Clone)]
pub struct CheckOut {
    pub state: &'static str,
    pub line: String,
    pub usd: f64,
}

/// Look at a page trigger's page now: keep the baseline, or write one 'page.changed' event.
pub async fn check_page(db: &PgPool, company: &str, trigger: &str) -> R<CheckOut> {
    let t = sqlx::query("select name, filters, created_by, enabled from agent_triggers where company_id = $1::uuid and id = $2 and event = 'page.changed'")
        .bind(company)
        .bind(trigger)
        .fetch_optional(db)
        .await?
        .ok_or_else(|| Error::Other("That page trigger is gone".into()))?;
    let filters: Value = t.get("filters");
    let enabled: bool = t.get("enabled");
    let paid = js::truthy(at(&filters, "paid"));
    let url = page_url(&match at(&filters, "url") {
        Value::Null => String::new(),
        v => js::string(v),
    })
    .ok_or_else(|| Error::Other("Add the page's address first".into()))?;
    let mut prev = watch_of(db, company, trigger).await?;
    if prev.as_ref().is_some_and(|p| p.url != url) {
        sqlx::query("delete from page_watches where company_id = $1::uuid and trigger_id = $2")
            .bind(company)
            .bind(trigger)
            .execute(db)
            .await?;
        prev = None;
    }

    // Free first; the paid reader only when it's switched on for this page and the free read came back thin.
    let (mut title, mut text, mut reader, mut usd) = (String::new(), String::new(), "free", 0.);
    let html = fetch_html(&url).await;
    if let Some(h) = &html {
        (title, text) = html_text(h);
    }
    let thin = |t: &str| t.encode_utf16().count() < MIN_TEXT;
    if thin(&text) && paid {
        let (got, cost) = extract(company, &url).await;
        usd = cost;
        if let Some(g) = got.filter(|g| !g.trim().is_empty()) {
            text = lines(&g).join("\n");
            reader = "paid";
            if title.is_empty() {
                title = js::slice(text.split('\n').next().unwrap_or(""), 200);
            }
        }
    }
    let host = url::Url::parse(&url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_default();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_owned();
    if thin(&text) {
        let error = if html.is_none() {
            "Couldn't open the page (it may block robots, or be down)."
        } else {
            "The page needs a browser to show its text."
        };
        let say = format!(
            "{error}{}",
            if paid {
                ""
            } else {
                " Switch on the paid reader for it (under $0.01 a check)."
            }
        );
        sqlx::query("insert into page_watches (company_id, trigger_id, url, checked_at, error) values ($1::uuid,$2,$3,now(),$4)
             on conflict (company_id, trigger_id) do update set url = $3, checked_at = now(), error = $4")
            .bind(company)
            .bind(trigger)
            .bind(&url)
            .bind(&say)
            .execute(db)
            .await?;
        return Ok(CheckOut {
            state: "failed",
            line: say,
            usd,
        });
    }
    let body = js::slice(&text, MAX_BODY);
    // No baseline yet, or the text came from the other reader: this look is the baseline.
    let Some(prev) = prev.filter(|p| {
        p.body.as_deref().is_some_and(|b| !b.is_empty()) && p.reader.as_deref() == Some(reader)
    }) else {
        sqlx::query("insert into page_watches (company_id, trigger_id, url, reader, title, body, checked_at, error) values ($1::uuid,$2,$3,$4,$5,$6,now(),null)
             on conflict (company_id, trigger_id) do update set url = $3, reader = $4, title = $5, body = $6, checked_at = now(), error = null")
            .bind(company)
            .bind(trigger)
            .bind(&url)
            .bind(reader)
            .bind(&title)
            .bind(&body)
            .execute(db)
            .await?;
        return Ok(CheckOut {
            state: "first",
            line: format!("First look at {host} saved: a change from now on starts it."),
            usd,
        });
    };
    let (added, removed) = diff_text(prev.body.as_deref().unwrap_or(""), &body);
    // `title || prev.title`
    let title_or_prev = if title.is_empty() {
        prev.title.clone()
    } else {
        Some(title.clone())
    };
    if added.is_empty() && removed.is_empty() {
        sqlx::query("update page_watches set checked_at = now(), error = null, title = $3 where company_id = $1::uuid and trigger_id = $2")
            .bind(company)
            .bind(trigger)
            .bind(&title_or_prev)
            .execute(db)
            .await?;
        return Ok(CheckOut {
            state: "same",
            line: format!("No change on {host}."),
            usd,
        });
    }
    sqlx::query("update page_watches set reader = $3, title = $4, body = $5, checked_at = now(), changed_at = now(), error = null where company_id = $1::uuid and trigger_id = $2")
        .bind(company)
        .bind(trigger)
        .bind(reader)
        .bind(&title_or_prev)
        .bind(&body)
        .execute(db)
        .await?;
    let cut =
        |v: &[String]| -> Vec<String> { v.iter().take(20).map(|l| js::slice(l, 300)).collect() };
    let shown = title_or_prev
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| host.clone());
    let mut data = Map::new();
    data.insert("trigger".into(), json!(trigger));
    data.insert("url".into(), json!(url));
    data.insert("title".into(), json!(shown));
    data.insert("added".into(), json!(cut(&added)));
    data.insert("removed".into(), json!(cut(&removed)));
    data.insert(
        "counts".into(),
        json!({ "added": added.len(), "removed": removed.len() }),
    );
    data.insert("subject".into(), json!({ "domain": host }));
    let data = Value::Object(data);
    sqlx::query("insert into trigger_events (company_id, kind, source, ref, data) values ($1::uuid, 'page.changed', 'page', $2, $3::jsonb)")
        .bind(company)
        .bind(format!("{trigger}:{}", chrono::Utc::now().timestamp_millis()))
        .bind(stringify(&data))
        .execute(db)
        .await?;
    if enabled {
        sqlx::query("select pipeline.queue_trigger_match($1::uuid)")
            .bind(company)
            .execute(db)
            .await?;
    }
    Ok(CheckOut {
        state: "changed",
        line: event_line("page.changed", "page", &data, &Map::new()),
        usd,
    })
}

/// The clock (hourly at :25): every switched-on page trigger not looked at for 6 hours gets a check. Returns how many.
pub async fn page_watch_tick(db: &PgPool) -> R<usize> {
    let due = sqlx::query(
        "select t.company_id::text as company_id, t.id, t.name, t.budget_id from agent_triggers t left join page_watches w on w.company_id = t.company_id and w.trigger_id = t.id
      where t.event = 'page.changed' and t.enabled and coalesce(t.filters->>'url', '') <> '' and (w.checked_at is null or w.checked_at < now() - make_interval(mins => $1))
        and not exists (select 1 from jobs j where j.company_id = t.company_id and j.kind = 'pages.check' and j.state in ('queued', 'running') and j.input->>'triggerId' = t.id)
      limit 500",
    )
    .bind((EVERY_HOURS * 60 - 15) as i32)
    .fetch_all(db)
    .await?;
    for t in &due {
        let (company, id, name, budget): (String, String, String, Option<String>) = (
            t.get("company_id"),
            t.get("id"),
            t.get("name"),
            t.get("budget_id"),
        );
        enqueue(
            db,
            &company,
            "pages.check",
            &json!({ "triggerId": id, "payFrom": budget, "startedBy": format!("{name}: page check") }),
            Opts {
                why: Some("schedule"),
                many: true,
                ..Default::default()
            },
        )
        .await?;
    }
    Ok(due.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_a_page() {
        let html = "<html><HEAD><title> Acme &amp; Co </title></head><body><nav>Home</nav><SCRIPT>x()</script>\
            <p>We sell <b>contracts</b>&nbsp;now</p><!-- hidden --><li>- Pricing: $5</li><pre>keep</pre><li>Pricing: $5</li>\
            <div>&#x41;&#66;C &bogus;</div></body></html>";
        let (title, text) = html_text(html);
        assert_eq!(title, "Acme & Co");
        assert_eq!(
            text,
            "Home\nWe sell contracts now\nPricing: $5\nkeep\nABC &bogus;"
        );
    }
    #[test]
    fn noise_is_left_out() {
        let (added, removed) = diff_text(
            "Price $5\nUpdated 3 minutes ago\n© 2025 Acme",
            "Price $6\n5 mins ago\n© 2026 Acme\n10:30 pm",
        );
        assert_eq!(added, vec!["Price $6"]);
        assert_eq!(removed, vec!["Price $5"]);
    }
    #[test]
    fn addresses() {
        assert_eq!(
            page_url(" Acme.com/pricing#top ").as_deref(),
            Some("https://acme.com/pricing")
        );
        assert_eq!(page_url("http://u:p@acme.com/"), None);
        assert_eq!(page_url("10.0.0.1"), None);
        assert_eq!(page_url("intranet"), None);
    }
}
