//! Free hiring signals (Node `pipeline/abm/job-boards.ts`): many companies post jobs on a public board
//! (Greenhouse, Lever, Ashby, Workable) whose feed anyone can read. We find the board from the company's own site
//! (home, /careers, /jobs) and read its open roles, at no cost. Which board a domain uses is kept for 30 days (none
//! found: 14 days). The weekly ABM refresh asks here first and pays for a jobs search only when no board is found.
use crate::toolkit::js;
use regex::Regex;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, LazyLock, RwLock};

/// One open role.
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    pub title: String,
    pub url: Value,
    pub posted_at: Option<String>,
    /// As the board gives it; None when it has none.
    pub location: Option<Value>,
}
impl Job {
    pub fn to_json(&self) -> Value {
        let mut v = json!({ "title": self.title, "url": self.url, "postedAt": self.posted_at });
        if let Some(l) = &self.location {
            v["location"] = l.clone();
        }
        v
    }
}

static LINKS: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    [
        (
            "greenhouse",
            r"(?i)(?:boards|job-boards)(?:\.eu)?\.greenhouse\.io/(?:embed/job_board\?for=)?([a-z0-9_-]{2,60})",
        ),
        (
            "greenhouse",
            r"(?i)boards-api\.greenhouse\.io/v1/boards/([a-z0-9_-]{2,60})",
        ),
        ("lever", r"(?i)jobs\.(?:eu\.)?lever\.co/([a-z0-9_.-]{2,60})"),
        ("ashby", r"(?i)jobs\.ashbyhq\.com/([a-z0-9_.%-]{2,60})"),
        ("workable", r"(?i)apply\.workable\.com/([a-z0-9_-]{2,60})"),
    ]
    .into_iter()
    .map(|(b, r)| (b, Regex::new(r).expect("re")))
    .collect()
});
static NOT_SLUG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(embed|api|v\d|jobs?)$").expect("re"));

/// `BOARD_NAME`.
pub fn board_name(b: &str) -> &'static str {
    match b {
        "greenhouse" => "Greenhouse",
        "lever" => "Lever",
        "ashby" => "Ashby",
        _ => "Workable",
    }
}

/// The board a page links to, if any (`boardIn`).
pub fn board_in(html: &str) -> Option<(&'static str, String)> {
    for (board, re) in LINKS.iter() {
        if let Some(m) = re.captures(html).and_then(|c| c.get(1))
            && !NOT_SLUG.is_match(m.as_str())
        {
            let slug = percent_encoding::percent_decode_str(m.as_str())
                .decode_utf8()
                .map(|s| s.into_owned())
                .unwrap_or_else(|_| m.as_str().to_owned());
            return Some((board, slug.strip_suffix('/').unwrap_or(&slug).to_owned()));
        }
    }
    None
}

/// What a read gives: (ok, text).
pub type Fetch =
    Arc<dyn Fn(String) -> Pin<Box<dyn Future<Output = (bool, String)> + Send>> + Send + Sync>;
static FAKE: LazyLock<RwLock<Option<Fetch>>> = LazyLock::new(Default::default);
/// Tests: a fake web. None puts the real one back.
pub fn set_board_fetch(f: Option<Fetch>) {
    if let Ok(mut w) = FAKE.write() {
        *w = f;
    }
}
fn fake() -> Option<Fetch> {
    FAKE.read().ok().and_then(|f| f.clone())
}

async fn read(url: &str) -> (bool, String) {
    if let Some(f) = fake() {
        return f(url.to_owned()).await;
    }
    if !url.starts_with("https://") {
        return (false, String::new());
    }
    let headers = [
        (
            "user-agent",
            "Mozilla/5.0 (compatible; GTMEngineersBot/1.0)".to_owned(),
        ),
        ("accept", "text/html,application/json".to_owned()),
    ];
    match gtm_providers::safe_fetch::send(
        reqwest::Method::GET,
        url,
        &headers,
        None,
        &[],
        std::time::Duration::from_secs(8),
        20_000_000,
    )
    .await
    {
        Ok(r) if (200..300).contains(&r.status) && r.url.starts_with("https://") => {
            (true, String::from_utf8_lossy(&r.body).into_owned())
        }
        _ => (false, String::new()),
    }
}

/// JS `encodeURIComponent`.
fn enc(s: &str) -> String {
    crate::abm_lp::serve::enc(s)
}

/// Finds the board from the site's own pages.
pub async fn find_board(domain: &str) -> Option<(&'static str, String)> {
    for path in [
        "/careers",
        "/jobs",
        "/company/careers",
        "/about/careers",
        "/",
    ] {
        let (ok, text) = read(&format!("https://{domain}{path}")).await;
        if ok && let Some(hit) = board_in(&text) {
            return Some(hit);
        }
    }
    guess_board(domain).await
}

const COMMON: &[&str] = &[
    "acme", "apple", "bolt", "box", "core", "data", "flow", "home", "labs", "link", "loop", "mint",
    "next", "nova", "open", "path", "pilot", "plus", "ready", "scale", "shift", "spark", "stack",
    "start", "team", "true", "wave", "work", "zero",
];

/// Many careers pages draw their jobs in the browser: then try the company's own name on each board (still free).
/// Greenhouse tells us the board's company name, which must match; Ashby and Lever don't, so the name must be the
/// domain's own (4+ letters, not a common word) and the board open.
async fn guess_board(domain: &str) -> Option<(&'static str, String)> {
    let d = domain.to_lowercase();
    let label = d
        .strip_prefix("www.")
        .unwrap_or(&d)
        .split('.')
        .next()
        .unwrap_or("")
        .to_owned();
    let n = label.encode_utf16().count();
    if n < 3 {
        return None;
    }
    let tries = [label.clone(), format!("{label}hq")];
    for slug in &tries {
        let (ok, text) = read(&format!(
            "https://boards-api.greenhouse.io/v1/boards/{slug}"
        ))
        .await;
        if ok && let Ok(j) = serde_json::from_str::<Value>(&text) {
            let name: String = js::string(&j["name"])
                .to_lowercase()
                .chars()
                .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                .collect();
            let name = if j["name"].is_null() {
                String::new()
            } else {
                name
            };
            if name.contains(&label) || label.contains(&name) {
                return Some(("greenhouse", slug.clone()));
            }
        }
    }
    if n < 4 || COMMON.contains(&label.as_str()) {
        return None;
    }
    for slug in &tries {
        for board in ["ashby", "lever"] {
            if read_board(board, slug).await.is_some_and(|j| !j.is_empty()) {
                return Some((board, slug.clone()));
            }
        }
    }
    None
}

/// The feed address for a board.
pub fn feed_url(board: &str, slug: &str) -> String {
    let s = enc(slug);
    match board {
        "greenhouse" => format!("https://boards-api.greenhouse.io/v1/boards/{s}/jobs"),
        "lever" => format!("https://api.lever.co/v0/postings/{s}?mode=json"),
        "ashby" => format!("https://api.ashbyhq.com/posting-api/job-board/{s}"),
        _ => format!("https://apply.workable.com/api/v1/widget/accounts/{s}"),
    }
}

fn iso_of(v: &Value) -> Option<String> {
    let n = match v {
        Value::Number(n) => n.as_f64()?,
        Value::Null => return None,
        other => js::parse_date(&js::string(other))?,
    };
    (n.is_finite() && n > 0.).then(|| js::iso(n)).flatten()
}
fn or_null(v: &Value) -> Value {
    v.clone()
}
fn present(v: &Value) -> Option<Value> {
    (!v.is_null()).then(|| v.clone())
}
fn title_of(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js::string(v)
    }
}

/// A board's feed read into roles (the parsing half of `readBoard`); None when it isn't JSON.
pub fn parse_board(board: &str, text: &str) -> Option<Vec<Job>> {
    let j: Value = serde_json::from_str(text).ok()?;
    let list = if board == "lever" {
        j.as_array().cloned().unwrap_or_default()
    } else {
        j["jobs"].as_array().cloned().unwrap_or_default()
    };
    Some(
        list.iter()
            .take(200)
            .map(|x| match board {
                "greenhouse" => Job {
                    title: title_of(&x["title"]),
                    url: or_null(&x["absolute_url"]),
                    posted_at: iso_of(if x["first_published"].is_null() {
                        &x["updated_at"]
                    } else {
                        &x["first_published"]
                    }),
                    location: present(&x["location"]["name"]),
                },
                "lever" => Job {
                    title: title_of(&x["text"]),
                    url: or_null(&x["hostedUrl"]),
                    posted_at: iso_of(&x["createdAt"]),
                    location: present(&x["categories"]["location"]),
                },
                "ashby" => Job {
                    title: title_of(&x["title"]),
                    url: or_null(&x["jobUrl"]),
                    posted_at: iso_of(&x["publishedAt"]),
                    location: present(&x["location"]),
                },
                _ => Job {
                    title: title_of(&x["title"]),
                    url: if x["url"].is_null() {
                        or_null(&x["shortlink"])
                    } else {
                        x["url"].clone()
                    },
                    posted_at: iso_of(if x["published_on"].is_null() {
                        &x["created_at"]
                    } else {
                        &x["published_on"]
                    }),
                    location: present(&x["city"]),
                },
            })
            .map(|mut x| {
                x.title = js::trim(&x.title).to_owned();
                x
            })
            .filter(|x| !x.title.is_empty())
            .collect(),
    )
}

/// Open roles from a board's public feed.
pub async fn read_board(board: &str, slug: &str) -> Option<Vec<Job>> {
    let (ok, text) = read(&feed_url(board, slug)).await;
    if !ok {
        return None;
    }
    parse_board(board, &text)
}

/// A domain's open roles from its public board, or None when it has none we can read (then a paid search may run).
pub async fn free_jobs(db: &PgPool, domain: &str) -> Option<(&'static str, Vec<Job>)> {
    // Tests never read the real web.
    if std::env::var("PROVIDER_MODE").as_deref() == Ok("mock")
        && !gtm_providers::app_live()
        && fake().is_none()
    {
        return None;
    }
    let row: Option<(Option<String>, Option<String>, bool)> = sqlx::query_as(
        "select board, slug, checked_at > now() - (case when board is null then interval '14 days' else interval '30 days' end) from job_boards where domain = $1",
    )
    .bind(domain)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    let fresh = row.as_ref().is_some_and(|r| r.2);
    let hit: Option<(&'static str, String)> = if fresh {
        let (b, s, _) = row.expect("row");
        match (b, s) {
            (Some(b), Some(s)) => LINKS
                .iter()
                .map(|(n, _)| *n)
                .find(|n| *n == b)
                .map(|n| (n, s)),
            _ => None,
        }
    } else {
        find_board(domain).await
    };
    if !fresh {
        let _ = sqlx::query("insert into job_boards (domain, board, slug, checked_at) values ($1, $2, $3, now()) on conflict (domain) do update set board = excluded.board, slug = excluded.slug, checked_at = now()")
            .bind(domain)
            .bind(hit.as_ref().map(|h| h.0))
            .bind(hit.as_ref().map(|h| h.1.clone()))
            .execute(db)
            .await;
    }
    let (board, slug) = hit?;
    match read_board(board, &slug).await {
        Some(jobs) => Some((board, jobs)),
        None => {
            if fresh {
                let _ = sqlx::query("update job_boards set checked_at = now() - interval '31 days' where domain = $1")
                    .bind(domain)
                    .execute(db)
                    .await;
            }
            None
        }
    }
}
