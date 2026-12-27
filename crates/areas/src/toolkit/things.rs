//! What a tool's result is made of (Node `pipeline/tools/things.ts`): the kind each tool returns, a kind's columns, where
//! results go, and made-up rows for each kind until live data is connected. The tables live in `data/toolkit/tables.json`
//! (written by `vectors/gen-toolkit.mts` from the Node source).
use super::js;
use regex::Regex;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::{collections::HashMap, sync::LazyLock};

#[derive(Deserialize)]
pub(crate) struct Pools {
    #[serde(rename = "FIRST")]
    first: Vec<String>,
    #[serde(rename = "LAST")]
    last: Vec<String>,
    #[serde(rename = "COMPANIES")]
    companies: Vec<Company>,
    #[serde(rename = "TITLES")]
    titles: Vec<String>,
    #[serde(rename = "SAID")]
    said: Vec<String>,
    #[serde(rename = "POSTS")]
    posts: Vec<String>,
    #[serde(rename = "KW")]
    kw: Vec<String>,
}
#[derive(Deserialize)]
pub(crate) struct Tables {
    pub jobs: Map<String, Value>,
    pub dropped: Vec<String>,
    pub kinds: HashMap<String, String>,
    pub columns: HashMap<String, Vec<(String, String)>>,
    pub home: HashMap<String, String>,
    pub noun: HashMap<String, (String, String)>,
    pub countries: Vec<(String, String)>,
    pools: Pools,
}
pub(crate) static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../data/toolkit/tables.json"))
        .expect("checked-in toolkit tables")
});

/// The kind each tool returns ("record" when it isn't listed).
pub fn kind_of(tool: &str) -> &'static str {
    TABLES.kinds.get(tool).map_or("record", String::as_str)
}
/// Where results of a kind go by default: table | swipe | keywords | here.
pub fn home_of(kind: &str) -> &'static str {
    TABLES.home.get(kind).map_or("here", String::as_str)
}
/// A kind's columns, in order, with the names people read.
pub fn columns(kind: &str) -> &'static [(String, String)] {
    TABLES.columns.get(kind).map_or(&[], Vec::as_slice)
}
/// The column keys of a kind (Node `columnsFor`).
pub fn columns_for(kind: &str) -> Vec<String> {
    columns(kind).iter().map(|(k, _)| k.clone()).collect()
}
/// Column key → the name people read (Node `columnNames`).
pub fn column_names(kind: &str) -> Map<String, Value> {
    columns(kind)
        .iter()
        .map(|(k, n)| (k.clone(), Value::String(n.clone())))
        .collect()
}
pub fn noun(kind: &str, n: usize) -> &'static str {
    TABLES
        .noun
        .get(kind)
        .map_or("results", |(one, many)| if n == 1 { one } else { many })
}

/// `seedOf`: `(a * 31 + code) >>> 0` over the text's characters (the first UTF-16 unit of each), from 7.
pub fn seed_of(s: &str) -> u64 {
    u64::from(s.chars().fold(7u32, |a, c| {
        let mut b = [0u16; 2];
        a.wrapping_mul(31)
            .wrapping_add(u32::from(c.encode_utf16(&mut b)[0]))
    }))
}
fn pick<T>(arr: &[T], i: u64) -> &T {
    &arr[(i % arr.len() as u64) as usize]
}
fn slug_name(n: &str) -> String {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new("[^a-z]+").expect("re"));
    RE.replace_all(&n.to_lowercase(), "-").into_owned()
}
/// `Date.UTC(2026, 10, 19) - ago days`, as YYYY-MM-DD.
fn day(ago: u64) -> String {
    let base = 1_795_046_400_000f64; // 2026-11-19T00:00:00Z
    js::iso(base - ago as f64 * 86_400_000.)
        .map(|s| s[..10].to_string())
        .unwrap_or_default()
}
type Company = (String, String, String, i64, String);
fn co(i: u64) -> &'static Company {
    pick(&TABLES.pools.companies, i)
}
fn company_of(domain: &str) -> Company {
    let d = domain.to_lowercase();
    TABLES
        .pools
        .companies
        .iter()
        .find(|c| c.1 == d)
        .cloned()
        .unwrap_or_else(|| {
            let first = domain
                .strip_prefix("www.")
                .unwrap_or(domain)
                .split('.')
                .next()
                .unwrap_or("")
                .to_string();
            (
                upper_first(&first),
                domain.into(),
                String::new(),
                0,
                String::new(),
            )
        })
}
/// `s.replace(/^./, c => c.toUpperCase())`.
pub(crate) fn upper_first(s: &str) -> String {
    let mut it = s.chars();
    match it.next() {
        Some(c) if !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}') => {
            c.to_uppercase().chain(it).collect()
        }
        _ => s.into(),
    }
}

fn obj(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}
fn name_of(p: &Map<String, Value>) -> String {
    p.get("full_name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// One made-up person from a shared pool of 60, so the same people show up across runs.
pub fn mock_person(i: u64) -> Map<String, Value> {
    let k = i % 60;
    let p = &TABLES.pools;
    let name = format!("{} {}", pick(&p.first, k), pick(&p.last, k / 3 + k));
    let c = co(k * 7 + 3);
    let li = format!(
        "https://www.linkedin.com/in/{}-{}",
        slug_name(&name),
        (k * 37 + 101) % 900 + 100
    );
    obj(
        json!({ "full_name": name, "title": pick(&p.titles, k * 5 + 1), "company": c.0, "domain": c.1, "linkedin": li, "location": c.4 }),
    )
}
/// The input that names the run (the search words, the link), not the country or the row limit.
pub fn first_text(input: &Value) -> String {
    input
        .as_object()
        .and_then(|o| {
            o.iter().find(|(k, v)| {
                !["country", "limit"].contains(&k.as_str())
                    && v.as_str().is_some_and(|s| !js::trim(s).is_empty())
            })
        })
        .and_then(|(_, v)| v.as_str())
        .map(|s| js::trim(s).to_string())
        .unwrap_or_default()
}

/// Made-up results for a tool, in its kind's columns. Deterministic for the same input; 3–40 rows by kind.
pub fn mock_rows(tool: &str, input: &Value) -> Vec<Map<String, Value>> {
    static IN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"linkedin\.com/in/").expect("re"));
    static BEFORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r".*/in/").expect("re"));
    static AFTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/.*$").expect("re"));
    let kind = kind_of(tool);
    let q = first_text(input);
    let s = seed_of(&format!("{tool}|{q}"));
    let asked = js::to_number(input.get("limit").unwrap_or(&Value::Null));
    let cap = match kind {
        "engager" => 40.,
        "post" => 10.,
        _ => 25.,
    };
    let n = (if asked.is_nan() || asked == 0. {
        25.
    } else {
        asked
    })
    .min(cap)
    .max(1.);
    let who = (!q.is_empty() && IN.is_match(&q)).then(|| {
        let tail = BEFORE.replace(&q, "");
        let tail = AFTER.replace(&tail, "");
        tail.split('-')
            .filter(|w| w.is_empty() || !w.bytes().all(|b| b.is_ascii_digit()))
            .map(upper_first)
            .collect::<Vec<_>>()
            .join(" ")
    });
    let mut rows = vec![];
    let mut i: u64 = 0;
    while (i as f64) < n {
        let r = s + i * 13;
        let (row, stop) = mock_row(tool, kind, input, &q, who.as_deref(), s, r, i);
        rows.push(row);
        if stop {
            break;
        }
        i += 1;
    }
    rows
}

/// One made-up row; `true` = the last one (a kind with few rows, or an engager list that ends here).
#[expect(clippy::too_many_arguments, reason = "the loop's state, as in Node")]
fn mock_row(
    tool: &str,
    kind: &str,
    input: &Value,
    q: &str,
    who: Option<&str>,
    s: u64,
    r: u64,
    i: u64,
) -> (Map<String, Value>, bool) {
    static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^https?:").expect("re"));
    static WWW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^https?://(www\.)?").expect("re"));
    let p = &TABLES.pools;
    let c = co(r);
    let row = match kind {
        "person" => {
            let mut pp = mock_person(r);
            if tool == "people-search"
                && let Some(d) = input.get("company_domain").filter(|v| js::truthy(v))
            {
                let d = js::string(d);
                pp.insert("company".into(), json!(company_of(&d).0));
                pp.insert("domain".into(), json!(d));
            }
            pp
        }
        "engager" => {
            let pp = mock_person(seed_of(q) + i * 7);
            let name = name_of(&pp);
            let commented = seed_of(&format!("{name}{q}")).is_multiple_of(4);
            let row = obj(
                json!({ "full_name": name, "title": pp["title"], "company": pp["company"], "linkedin": pp["linkedin"],
                "how": if commented { "Commented" } else { pick(&["Liked", "Liked", "Celebrated", "Found it insightful"], r) },
                "said": if commented { pick(&p.said, r).as_str() } else { "" }, "post_url": q }),
            );
            return (row, i >= 12 + s % 28);
        }
        "company" => obj(
            json!({ "company": c.0, "domain": c.1, "industry": c.2, "employees": c.3, "country": "United States",
            "linkedin": format!("https://www.linkedin.com/company/{}", slug_name(&c.0)) }),
        ),
        "post" => {
            let author = who.map(str::to_owned).unwrap_or_else(|| {
                if tool == "linkedin-company-posts" {
                    c.0.clone()
                } else {
                    name_of(&mock_person(r))
                }
            });
            let seed9: String = format!("{s:0>9}").chars().take(9).collect();
            obj(json!({ "text": pick(&p.posts, r), "author": author,
                "author_title": if who.is_some() { "VP Finance at Northwind Freight" } else { pick(&p.titles, r).as_str() },
                "author_linkedin": if who.is_some() { json!(q) } else { mock_person(r)["linkedin"].clone() },
                "posted": day(2 + i * 4), "reactions": 40 + r % 600, "comments": 3 + r % 70,
                "url": format!("https://www.linkedin.com/feed/update/urn:li:activity:7{seed9}{i:0>4}") }))
        }
        "ad" => obj(json!({ "advertiser": c.0, "domain": c.1,
            "headline": pick(&["Close your books in 3 days", "Stop chasing approvals", "Your finance team, without the overtime", "See every invoice in one place"], r),
            "text": pick(&p.posts, r),
            "platform": if tool.starts_with("linkedin") { "LinkedIn" } else if tool.starts_with("google") { "Google" } else { "Facebook, Instagram" },
            "started": day(5 + r % 80), "landing_page": format!("https://{}/demo", c.1), "url": format!("https://ads.example/{}/{}", c.1, i + 1) })),
        "video" => obj(
            json!({ "title": pick(&p.posts, r), "creator": format!("@{}", slug_name(&name_of(&mock_person(r))).replace('-', "")),
            "views": 2000 + r % 90000, "likes": 80 + r % 4000, "posted": day(1 + i * 2), "url": format!("https://videos.example/{s}-{}", i + 1) }),
        ),
        "page" => obj(
            json!({ "title": pick(&["The month-end close checklist (2026)", "How to speed up your close", "Close management software compared", "Reconciliation, explained"], r),
            "url": format!("https://{}/blog/{}", c.1, slug_name(pick(&p.kw, r))), "domain": c.1, "authority": 20 + r % 60, "position": i + 1 }),
        ),
        "keyword" => {
            let k = if i == 0 && !q.is_empty() && !URL.is_match(q) {
                q.to_lowercase()
            } else {
                pick(&p.kw, r).clone()
            };
            let cpc: f64 = js::to_fixed(1.2 + (r % 90) as f64 / 10., 2)
                .parse()
                .unwrap_or(0.);
            let volume = [90, 140, 320, 480, 880, 1300, 2400][(r % 7) as usize];
            obj(
                json!({ "keyword": k, "volume": volume, "kd": 8 + r % 60, "cpc": js::jnum(cpc),
                "intent": pick(&["Commercial", "Informational", "Commercial", "Transactional"], r) }),
            )
        }
        "job" => obj(
            json!({ "title": pick(&["Senior Accountant", "Controller", "FP&A Manager", "Accounts Payable Specialist", "Head of Finance Operations"], r),
            "company": c.0, "domain": c.1, "location": c.4, "posted": day(1 + r % 20), "url": format!("https://jobs.example/{}/{}", c.1, i + 1) }),
        ),
        "article" => {
            let dom = ["domain", "company_domain"]
                .iter()
                .find_map(|k| input.get(*k).filter(|v| !v.is_null()))
                .map(js::string)
                .unwrap_or_default();
            let dom = WWW.replace(&dom, "").into_owned();
            let a = if dom.is_empty() {
                c.clone()
            } else {
                company_of(&dom)
            };
            let titles = [
                format!("{} raises Series B to expand in the Midwest", a.0),
                format!("{} names new CFO", a.0),
                format!("{} opens second warehouse", a.0),
                format!("{} moves finance to the cloud", a.0),
            ];
            obj(
                json!({ "title": pick(&titles, r), "publisher": pick(&["Business Journal", "Industry Dive", "TechCrunch", "Reuters"], r),
                "author": name_of(&mock_person(r + 5)), "published": day(1 + r % 30), "mentions": a.0,
                "url": format!("https://news.example/{}-{}", slug_name(&a.0), i + 1) }),
            )
        }
        "event" => obj(
            json!({ "company": c.0, "domain": c.1, "what": pick(&["Series A", "Series B", "Acquired Harbor Data", "Seed round"], r),
            "amount": pick(&["$12M", "$30M", "$4.5M", "Undisclosed"], r), "date": day(10 + r % 120),
            "with": pick(&["Accel, Ridge Ventures", "General Catalyst", "Bessemer", "Founders Fund"], r) }),
        ),
        "place" => {
            let rating: f64 = js::to_fixed(3.6 + (r % 14) as f64 / 10., 1)
                .parse()
                .unwrap_or(0.);
            let ph: String = (100 + r % 900).to_string().chars().take(3).collect();
            obj(
                json!({ "company": c.0, "category": c.2, "phone": format!("(312) 555-0{ph}"), "domain": c.1, "rating": js::jnum(rating),
                "reviews": 12 + r % 400, "address": c.4 }),
            )
        }
        "episode" => obj(
            json!({ "title": pick(&["How finance teams close faster", "The CFO's first 90 days", "Automating AP without breaking it"], r),
            "show": pick(&["The Finance Room", "CFO Thought Leader", "Ops Unfiltered"], r), "host": name_of(&mock_person(r + 9)),
            "published": day(3 + i * 7), "url": format!("https://podcasts.example/{s}-{}", i + 1) }),
        ),
        "paper" => obj(
            json!({ "title": pick(&["Continuous accounting and close speed", "Automation in accounts payable: a field study"], r),
            "authors": format!("{}, {}", name_of(&mock_person(r)), name_of(&mock_person(r + 1))),
            "venue": pick(&["Journal of Accounting Research", "arXiv"], r), "year": 2023 + r % 3, "url": format!("https://papers.example/{s}-{}", i + 1) }),
        ),
        "review" => obj(
            json!({ "title": pick(&["Good team, slow tools", "Great culture", "Finance is stretched thin"], r), "rating": 2 + r % 4,
            "pros": "People, flexibility", "cons": pick(&["Manual month-end", "Too many spreadsheets", "Approvals take forever"], r), "date": day(5 + r % 200) }),
        ),
        "product" => obj(
            json!({ "name": pick(&["CloseDesk", "LedgerLoop", "PayFlow"], r), "company": c.0, "about": "Finance software for mid-size teams",
            "url": format!("https://{}", c.1) }),
        ),
        "tech" => obj(
            json!({ "technology": pick(&["NetSuite", "QuickBooks", "Bill.com", "Salesforce", "HubSpot", "Expensify", "Ramp"], r),
            "category": pick(&["Accounting", "AP", "CRM", "Spend"], r), "company": if q.is_empty() { c.0.as_str() } else { q }, "since": day(60 + r % 700) }),
        ),
        "trend" => obj(
            json!({ "name": pick(&["#monthendclose", "#cfo", "#fintech", "#automation", "#accounting"], r), "volume": 1000 + r % 50000,
            "change": format!("+{}%", 5 + r % 80) }),
        ),
        "answer" => {
            let row = obj(
                json!({ "question": if q.is_empty() { "best month end close software" } else { q },
                "answer": "Teams most often name three tools for this, citing ease of setup and NetSuite support.",
                "cited": format!("{}, {}, {}", co(r).1, co(r + 1).1, co(r + 2).1), "you_cited": if r.is_multiple_of(3) { "Yes" } else { "No" } }),
            );
            return (row, true);
        }
        "number" => {
            let row = obj(
                json!({ "label": pick(&["Monthly searches", "Headcount", "Referring domains", "Mentions in AI answers"], r + i), "value": 100 + r % 9000,
                "change": format!("{}{}%", if r % 2 == 1 { "+" } else { "−" }, r % 30) }),
            );
            return (row, i >= 3);
        }
        _ => {
            let row = obj(
                json!({ "label": pick(&["Status", "Pattern", "Found"], r + i), "value": pick(&["Valid", "first.last@domain.com", "Yes"], r + i) }),
            );
            return (row, i >= 2);
        }
    };
    (row, false)
}

/// Repeats folded into one row per person: how many times, which posts, and the first thing they said.
pub fn fold_engagers(rows: &[Map<String, Value>]) -> Vec<Map<String, Value>> {
    let mut by: Vec<(String, Map<String, Value>)> = vec![];
    for r in rows {
        let who = r
            .get("linkedin")
            .filter(|v| js::truthy(v))
            .or(r.get("full_name"))
            .unwrap_or(&Value::Null);
        let k = js::tpl(who).to_lowercase();
        if let Some((_, had)) = by.iter_mut().find(|(x, _)| *x == k) {
            let n = had.get("engagements").and_then(Value::as_i64).unwrap_or(0) + 1;
            had.insert("engagements".into(), json!(n));
            if !had.get("said").is_some_and(js::truthy) && r.get("said").is_some_and(js::truthy) {
                had.insert("said".into(), r["said"].clone());
            }
            if r.get("how").and_then(Value::as_str) == Some("Commented")
                && had.get("how").and_then(Value::as_str) != Some("Commented")
            {
                had.insert("how".into(), json!("Commented"));
            }
        } else {
            let mut m = r.clone();
            m.insert("engagements".into(), json!(1));
            by.push((k, m));
        }
    }
    let mut out: Vec<_> = by.into_iter().map(|(_, m)| m).collect();
    out.sort_by_key(|m| {
        std::cmp::Reverse(m.get("engagements").and_then(Value::as_i64).unwrap_or(0))
    });
    out
}

/// What one cell holds when a tool runs as a column on a row: a short line and its data (None = nothing found).
pub fn cell_of(tool: &str, input: &Value, rows: &[Map<String, Value>]) -> Option<Value> {
    static IN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r".*/in/").expect("re"));
    static NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"-[0-9]+/?$").expect("re"));
    static WWW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^https?://(www\.)?").expect("re"));
    static LEADER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("VP|CFO|COO|Head|Director|CEO").expect("re"));
    let field = |k: &str| input.get(k).filter(|v| !v.is_null());
    let li = field("linkedin_url").map(js::string).unwrap_or_default();
    let slug = NUM.replace(&IN.replace(&li, ""), "").into_owned();
    let mut parts = slug.split('-');
    let first = parts.next().unwrap_or("");
    let last = parts.next();
    let dom = ["domain", "company_domain", "key", "company_id_or_domain"]
        .iter()
        .find_map(|k| field(k))
        .map(js::string)
        .unwrap_or_default();
    let dom = WWW.replace(&dom, "").into_owned();
    let companies = &TABLES.pools.companies;
    let seed = seed_of(&slug);
    let p_dom = &companies[(seed % companies.len() as u64) as usize].1;
    let col = |r: &Map<String, Value>, k: &str| r.get(k).cloned().unwrap_or(Value::Null);
    let joined = |vals: Vec<Value>| {
        vals.iter()
            .map(|v| {
                if v.is_null() {
                    String::new()
                } else {
                    js::string(v)
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let firsts = |n: usize, k: &str| rows.iter().take(n).map(|r| col(r, k)).collect::<Vec<_>>();
    let uniq = |k: &str| {
        let mut seen: Vec<Value> = vec![];
        for v in firsts(4, k) {
            if !seen
                .iter()
                .any(|x| js::strict_eq(x, &v) || (x.is_null() && v.is_null()))
            {
                seen.push(v);
            }
        }
        joined(seen)
    };
    let cell = |display: String, data: Value| Some(json!({ "display": display, "data": data }));
    let r0 = rows.first();
    match tool {
        "people-email-find" => {
            if first.is_empty() {
                return None;
            }
            let email = format!("{first}.{}@{p_dom}", last.unwrap_or("")).replacen(".@", "@", 1);
            if seed.is_multiple_of(5) { None } else { cell(email.clone(), json!({ "email": email, "status": "valid" })) }
        }
        "people-phone-find" => (!seed.is_multiple_of(3))
            .then(|| json!({ "display": js::slice(&format!("(415) 555-0{}", 100 + seed % 899), 14), "data": { "phone": format!("+1415555{}", 1000 + seed % 8999) } })),
        "people-enrich" => {
            let mut p = mock_person(seed);
            let title = js::string(&p["title"]);
            let display = format!("{title} · {}", js::string(&p["company"]));
            p.insert("seniority".into(), json!(if LEADER.is_match(&title) { "Leader" } else { "Manager" }));
            let link = if li.is_empty() { p["linkedin"].clone() } else { json!(li) };
            p.insert("linkedin".into(), link);
            cell(display, Value::Object(p))
        }
        "linkedin-user-posts" => {
            let text = r0.map(|r| col(r, "text")).filter(|v| !v.is_null()).map(|v| js::string(&v)).unwrap_or_default();
            cell(format!("{} posts · latest: “{}…”", rows.len(), js::slice(&text, 60)), json!({ "posts": rows }))
        }
        "companies-jobs" => (!rows.is_empty()).then(|| json!({ "display": format!("{} open · {}", rows.len(), joined(firsts(2, "title"))), "data": { "jobs": rows } })),
        "companies-funding" => r0.and_then(|r| cell(format!("{} · {} · {}", js::tpl(&col(r, "what")), js::tpl(&col(r, "amount")), js::tpl(&col(r, "date"))), Value::Object(r.clone()))),
        "companies-tech-stack" | "companies-buying-intents" => cell(uniq("technology"), json!({ "tools": rows })),
        "companies-news" => r0.and_then(|r| cell(format!("{} · {}", js::tpl(&col(r, "title")), js::tpl(&col(r, "published"))), json!({ "latest": r, "articles": rows }))),
        "companies-products" => (!rows.is_empty()).then(|| json!({ "display": joined(firsts(3, "name")), "data": { "products": rows } })),
        "companies-acquisitions" => r0.and_then(|r| cell(format!("{} · {}", js::tpl(&col(r, "what")), js::tpl(&col(r, "date"))), Value::Object(r.clone()))),
        "companies-website-evolution" => r0.and_then(|r| cell(format!("New page: {}", js::tpl(&col(r, "title"))), json!({ "pages": rows }))),
        "companies-founders" => (!rows.is_empty()).then(|| {
            let names = firsts(3, "full_name").iter().map(js::tpl).collect::<Vec<_>>().join(", ");
            json!({ "display": names, "data": { "founders": rows } })
        }),
        "companies-headcount-trend" => {
            let sd = seed_of(&dom);
            let n = sd % 40 + 5;
            cell(format!("{} +{n}% in 6 months", ["Finance", "Sales", "Operations", "Engineering"][(sd % 4) as usize]), json!({ "change": n }))
        }
        "companies-linkedin-find" => {
            let url = format!("https://www.linkedin.com/company/{}", dom.split('.').next().unwrap_or(""));
            cell(url.clone(), json!({ "linkedin": url }))
        }
        "people-personality-analyze" => cell(
            pick(&["Direct: lead with the number, keep it to 3 lines", "Warm: open with something they posted", "Careful: give proof and a source"],
                seed_of(if slug.is_empty() { &dom } else { &slug }))
            .to_string(),
            json!({}),
        ),
        "companies-enrich" => match companies.iter().find(|x| x.1 == dom) {
            Some(c) => cell(format!("{} · {} people · {}", c.2, c.3, c.4), json!({ "industry": c.2, "employees": c.3, "location": c.4 })),
            None => cell(format!("{dom} · details found"), json!({ "domain": dom })),
        },
        "web-backlinks-summary" => {
            let key = if dom.is_empty() { js::tpl(field("target").unwrap_or(&Value::Null)) } else { dom.clone() };
            let n = 200 + seed_of(&key) % 5000;
            cell(format!("{} backlinks from {} sites", js::locale(n as f64), js::locale(js::round(n as f64 / 4.))), json!({ "backlinks": n }))
        }
        _ => (!rows.is_empty()).then(|| json!({ "display": format!("{} {}", rows.len(), noun(kind_of(tool), rows.len())), "data": { "rows": rows } })),
    }
}
