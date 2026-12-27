//! Managed live operations. Transport and credentials are supplied by the caller.
use crate::{OpResult, Result, data::CallOptions, registry::Operation, text};
use chrono::{DateTime, Utc};
use gtm_providers::{Attempts, Providers};
use reqwest::Method;
use serde_json::{Value, json};

pub(crate) fn co<'a>(v: &'a Value, paths: &[&str]) -> &'a Value {
    paths
        .iter()
        .find_map(|p| v.pointer(p).filter(|v| !v.is_null()))
        .unwrap_or(&Value::Null)
}
pub(crate) fn rows(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}
fn st(v: &Value) -> String {
    if v.is_null() { String::new() } else { text(v) }
}
fn cut(v: &Value, n: usize) -> String {
    st(v).chars().take(n).collect()
}
pub(crate) fn host(v: &Value) -> String {
    let s = st(v).trim().to_lowercase();
    let s = if s.starts_with("http") {
        s
    } else {
        format!("https://{s}")
    };
    reqwest::Url::parse(&s)
        .ok()
        .and_then(|u| {
            u.host_str()
                .map(|h| h.trim_start_matches("www.").to_owned())
        })
        .unwrap_or_default()
}
/// "1,234" → 1234; "10K" → 10000; "over-10K" → 10001 (Node `num`).
fn num(v: &Value) -> Value {
    if v.is_number() {
        return v.clone();
    }
    let t = st(v).replace(',', "");
    let Some(m) = regex::Regex::new(r"(\d+(?:\.\d+)?)\s*([KkMm])?")
        .expect("constant regex")
        .captures(&t)
    else {
        return Value::Null;
    };
    let mut n: f64 = m[1].parse().unwrap_or(0.);
    match m.get(2).map(|x| x.as_str().to_lowercase()) {
        Some(k) if k == "k" => n *= 1000.,
        Some(k) if k == "m" => n *= 1e6,
        _ => {}
    }
    if regex::Regex::new(r"(?i)^\s*over")
        .expect("constant regex")
        .is_match(&t)
    {
        n += 1.;
    }
    if n.fract() == 0. {
        json!(n as u64)
    } else {
        json!(n)
    }
}
/// "San Francisco United States" / "Austin, TX, US" → the country, when it's plainly there (Node `countryOf`).
pub fn country_of(location: &str) -> Option<String> {
    let t = location.trim();
    if t.is_empty() {
        return None;
    }
    if regex::Regex::new(r"(?i)\b(united states|usa|u\.s\.a?\.?)(\W|$)|,\s*US$|\bUS$")
        .expect("constant regex")
        .is_match(t)
    {
        return Some("United States".into());
    }
    if regex::Regex::new(r"(?i)\b(united kingdom|uk|england|scotland)\b")
        .expect("constant regex")
        .is_match(t)
    {
        return Some("United Kingdom".into());
    }
    let last = regex::Regex::new(r",\s*|\s{2,}")
        .expect("constant regex")
        .split(t)
        .last()
        .unwrap_or("")
        .trim();
    (regex::Regex::new(r"^[A-Z][a-z]+( [A-Z][a-z]+)*$")
        .expect("constant regex")
        .is_match(last)
        && last.len() > 3)
        .then(|| last.to_owned())
}
/// "United States" / "us" / "Nigeria" → "US" / "NG": every ISO country and its common other names. None when it isn't
/// one: a search asks, it never goes on without the place (`place_iso`).
pub fn iso_of(c: &str) -> Option<String> {
    gtm_core::countries::resolve(c).map(str::to_owned)
}
/// The countries a search is limited to: none when no place was asked for, an error in plain words when the place given
/// can't be read, so nothing is searched (or paid for) without it.
pub fn place_isos(place: &str) -> std::result::Result<Vec<String>, String> {
    let t = place.trim();
    gtm_core::countries::codes(t)
        .or_else(|| {
            country_of(t)
                .and_then(|c| gtm_core::countries::resolve(&c))
                .map(|c| vec![c])
        })
        .map(|c| c.into_iter().map(str::to_owned).collect())
        .ok_or_else(|| {
            format!("Which country is “{t}”? I couldn't match it, so I didn't search. Use a country's name, like Germany or Nigeria.")
        })
}
/// The same for a search that takes one country: a region ("EU") asks which one.
pub fn place_iso(place: &str) -> std::result::Result<Option<String>, String> {
    let mut c = place_isos(place)?;
    if c.len() > 1 {
        return Err(format!(
            "“{}” is several countries, and this search takes one at a time, so I didn't search. Which country?",
            place.trim()
        ));
    }
    Ok(c.pop())
}
/// Job titles from a list or one comma-separated line; None when none were given (Node `rolesOf`).
pub fn roles_of(v: &Value) -> Option<Vec<String>> {
    let a: Vec<String> = match v {
        Value::Array(a) => a.iter().map(st).collect(),
        v => regex::Regex::new(r",|;| or ")
            .expect("constant regex")
            .split(&st(v))
            .map(str::to_owned)
            .collect(),
    };
    let a: Vec<String> = a
        .into_iter()
        .map(|x| x.trim().to_owned())
        .filter(|x| !x.is_empty())
        .take(10)
        .collect();
    (!a.is_empty()).then_some(a)
}
/// Link shorteners and job sites aren't a company's own domain (Node `companyDomain`).
fn company_domain(v: &Value) -> String {
    let d = host(v);
    let not = regex::Regex::new(r"^(bit\.ly|lnkd\.in|linktr\.ee|goo\.gl|t\.co|tinyurl\.com|ow\.ly|linkedin\.com|indeed\.com|glassdoor\.com|ziprecruiter\.com|greenhouse\.io|lever\.co|ashbyhq\.com|workable\.com|icims\.com|myworkdayjobs\.com)$").expect("constant regex");
    if d.is_empty() || not.is_match(&d) {
        String::new()
    } else {
        d
    }
}
/// "Rea &amp; Associates" → "Rea & Associates" (job boards send names HTML-escaped).
fn unent(t: &str) -> String {
    t.replace("&amp;", "&")
        .replace("&#039;", "'")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}
const BUCKETS: [(f64, f64, &str); 8] = [
    (1., 10., "1-10"),
    (11., 50., "11-50"),
    (51., 200., "51-200"),
    (201., 500., "201-500"),
    (501., 1000., "501-1K"),
    (1001., 5000., "1K-5K"),
    (5001., 10000., "5K-10K"),
    (10001., f64::INFINITY, "over-10K"),
];
/// The size buckets a min/max range touches (Node `sizeBuckets`).
pub fn size_buckets(min: Option<f64>, max: Option<f64>) -> Vec<&'static str> {
    let (lo, hi) = (min.filter(|n| *n > 0.), max.filter(|n| *n > 0.));
    if lo.is_none() && hi.is_none() {
        return vec![];
    }
    let (lo, hi) = (lo.unwrap_or(1.), hi.unwrap_or(f64::INFINITY));
    BUCKETS
        .iter()
        .filter(|(a, b, _)| *b >= lo && *a <= hi)
        .map(|x| x.2)
        .collect()
}
/// One company row from any search source: name, domain, size, industry, country, plus what the source said about it
/// (description, location, LinkedIn) so columns can read {{_source.description}} (Node `companyRow`, 2 Dec).
pub fn company(c: &Value) -> Value {
    let domain = host(co(
        c,
        &[
            "/domain",
            "/primary_domain",
            "/website",
            "/website_url",
            "/url",
        ],
    ));
    let loc = co(c, &["/location", "/headquarters", "/hq"]);
    let location = if loc.is_object() {
        [
            co(loc, &["/city/name", "/city"]),
            co(loc, &["/state/name", "/state"]),
            co(loc, &["/country/name", "/name"]),
        ]
        .iter()
        .filter_map(|x| x.as_str().filter(|s| !s.is_empty()))
        .collect::<Vec<_>>()
        .join(", ")
    } else {
        st(loc)
    };
    let country = co(c, &["/country", "/country_code"]).clone();
    let country = if !country.is_null() {
        country
    } else if loc.is_object() {
        co(loc, &["/country/name", "/name"]).clone()
    } else {
        Value::Null
    };
    let country = if country.is_null() {
        country_of(&location).map_or(Value::Null, Value::from)
    } else {
        country
    };
    let mut row = json!({"company":co(c,&["/name","/organization","/company_name","/title"]).as_str().unwrap_or(&domain),"domain":domain,"employees":num(co(c,&["/employees","/employee_count","/employees_count","/headcount","/estimated_num_employees","/size","/company_size"])),"industry":st(co(c,&["/industry","/industries/0"])),"country":country});
    if let Some(r) = c["employees"].as_str().filter(|r| {
        regex::Regex::new(r"(?i)\d+\s*(-|to)\s*\d|over|\+")
            .expect("constant regex")
            .is_match(r)
    }) {
        let r = r.replace('K', ",000");
        row["employee_range"] = json!(
            r.strip_prefix("over-")
                .map_or(r.clone(), |x| format!("over {x}"))
        );
    }
    if let Some(d) = c["description"].as_str().filter(|d| !d.is_empty()) {
        row["description"] = json!(d.chars().take(600).collect::<String>());
    }
    if !location.is_empty() {
        row["location"] = json!(location);
    }
    if let Some(l) = c["linkedin_url"].as_str().filter(|l| !l.is_empty()) {
        row["linkedin_url"] = json!(l);
    }
    row
}
/// Companies that fit an ICP (Node `icpSearch`, 2 Dec, the owner chose it: the free routed search ignored size and
/// country, so lists were junk). One search that takes country, size buckets and a plain description of what they do.
async fn icp_search(
    p: &Providers,
    i: &Value,
    mut o: gtm_providers::CallOptions,
    key: &str,
    now: DateTime<Utc>,
) -> Result<OpResult> {
    let words = {
        let d = st(&i["describe"]).trim().to_owned();
        if d.is_empty() {
            rows(&i["industries"])
                .iter()
                .chain(rows(&i["keywords"]).iter())
                .map(st)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        } else {
            d
        }
    };
    let mut countries: Vec<String> = vec![];
    for c in rows(&i["countries"]) {
        match place_isos(&st(&c)) {
            Ok(cs) => {
                for c in cs {
                    if !countries.contains(&c) {
                        countries.push(c);
                    }
                }
            }
            Err(ask) => return Ok(OpResult::error(ask)),
        }
    }
    let (lo, hi) = (i["employees_min"].as_f64(), i["employees_max"].as_f64());
    let size = size_buckets(lo, hi);
    let count_only = i["count_only"] == true;
    let page_size = if count_only {
        1
    } else {
        i["limit"].as_f64().unwrap_or(25.).round().clamp(1., 100.) as u64
    };
    let page = i["offset"].as_u64().unwrap_or(0) / page_size + 1;
    let mut filters = json!({ "pageSize": page_size, "page": page });
    if !countries.is_empty() {
        filters["countries"] = json!(countries);
    }
    if !size.is_empty() {
        filters["employees"] = json!(size);
    }
    o.strict = false;
    if count_only {
        let mut po =
            gtm_providers::CallOptions::new(o.workspace_id.clone(), format!("{key}:preview"));
        po.max_cost_usd = Some(0.001);
        let mut b = filters.clone();
        b["pageSize"] = json!(1);
        let pv = call(
            p,
            "companyenrich.companies.search.preview",
            &b,
            &po,
            now,
            |b| {
                let t = co(b, &["/output/totalItems", "/totalItems"]);
                t.as_f64().map(|n| json!({ "count": n as u64 }))
            },
        )
        .await?;
        if pv.kind == "hit" {
            return Ok(OpResult { cost_usd: 0., ..pv });
        }
    }
    let mut body = filters;
    if !words.is_empty() {
        body["semanticQuery"] = json!(words.chars().take(500).collect::<String>());
        body["semanticWeight"] = json!(0.4);
    }
    if o.max_cost_usd.is_none() {
        o.max_cost_usd = Some(page_size as f64 * 0.12 + 0.01);
    }
    let (lo, hi) = (
        lo.filter(|n| *n > 0.).unwrap_or(0.),
        hi.filter(|n| *n > 0.).unwrap_or(f64::INFINITY),
    );
    let fits = |c: &Value| {
        let r = st(&c["employee_range"]).replace(',', "");
        let range = regex::Regex::new(r"(\d+)\s*(?:-|to)\s*(\d+)").expect("constant regex");
        let over = regex::Regex::new(r"(?i)over\s*(\d+)").expect("constant regex");
        let (a, z) = if let Some(m) = range.captures(&r) {
            (m[1].parse().ok(), m[2].parse().unwrap_or(f64::INFINITY))
        } else if let Some(m) = over.captures(&r) {
            (m[1].parse().ok(), f64::INFINITY)
        } else if let Some(n) = c["employees"].as_f64() {
            (Some(n), n)
        } else {
            (None, 0.)
        };
        if (lo > 0. || hi < f64::INFINITY) && a.is_some_and(|a: f64| z < lo || a > hi) {
            return false;
        }
        if !countries.is_empty()
            && !st(&c["country"]).is_empty()
            && !iso_of(&st(&c["country"])).is_some_and(|x| countries.contains(&x))
        {
            return false;
        }
        true
    };
    call(p, "companyenrich.companies.search", &body, &o, now, |b| {
        let out = b.get("output").filter(|v| !v.is_null()).unwrap_or(b);
        let a: Vec<Value> = rows(co(out, &["/items", "/companies"]))
            .iter()
            .map(company)
            .filter(|c| !st(&c["domain"]).is_empty() && fits(c))
            .collect();
        if count_only {
            return Some(json!({ "count": out["totalItems"].as_u64().unwrap_or(a.len() as u64) }));
        }
        (!a.is_empty()).then(|| json!(a))
    })
    .await
}
/// Companies with an open job post for a role, newest first, one row a company (Node `companies.hiring`).
async fn jobs_hiring(
    p: &Providers,
    i: &Value,
    mut o: gtm_providers::CallOptions,
    now: DateTime<Utc>,
) -> Result<OpResult> {
    let iso = match place_iso(&st(&i["country"])) {
        Ok(iso) => iso,
        Err(ask) => return Ok(OpResult::error(ask)),
    };
    let limit = i["limit"].as_u64().unwrap_or(25);
    let mut b = json!({ "title": i["role"], "posted_within_days": i["days"].as_u64().unwrap_or(30), "limit": (limit * 2).min(100) });
    if let Some(iso) = iso {
        b["country"] = json!(iso);
    }
    o.strict = false;
    if o.max_cost_usd.is_none() {
        o.max_cost_usd = Some(0.5);
    }
    let role = st(&i["role"]);
    call(p, "treg.companies.jobs.search", &b, &o, now, move |b| {
        let mut by: Vec<(String, Value)> = vec![];
        for j in rows(co(b, &["/output/jobs", "/jobs"])) {
            let name = unent(st(co(&j, &["/company_name", "/company/name", "/employer"])).trim());
            if name.is_empty() {
                continue;
            }
            let domain = company_domain(co(&j, &["/company_link", "/company_domain", "/company/domain", "/company_website"]));
            let k = if domain.is_empty() { name.to_lowercase() } else { domain.clone() };
            let title = co(&j, &["/job_title", "/title"]);
            let row = json!({ "company": name, "domain": domain, "hiring_for": unent(&if title.is_null() { role.clone() } else { st(title) }),
                "posted": Some(cut(co(&j, &["/date_posted", "/posted_at"]), 10)).filter(|s| !s.is_empty()),
                "job_url": co(&j, &["/application_link", "/url"]), "job_location": co(&j, &["/location_raw", "/location"]) });
            match by.iter_mut().find(|(x, _)| *x == k) {
                Some((_, had)) => {
                    if st(&row["posted"]) > st(&had["posted"]) {
                        *had = row;
                    }
                }
                None => by.push((k, row)),
            }
        }
        let mut a: Vec<Value> = by.into_iter().map(|x| x.1).collect();
        a.sort_by_key(|r| std::cmp::Reverse(st(&r["posted"])));
        a.truncate(limit as usize);
        (!a.is_empty()).then(|| json!(a))
    })
    .await
}
/// The decision maker (Node `bestPerson`, 2 Dec: it searched only the first title, took the first person anywhere, and
/// gave "VP Sales Italy" for a US list). Titles in the order given, one search each with the country until someone fits; up to 5
/// people a search, and the one at this company whose title and location fit best is kept.
async fn best_person(
    p: &Providers,
    i: &Value,
    mut o: gtm_providers::CallOptions,
    key: &str,
    now: DateTime<Utc>,
) -> Result<OpResult> {
    let titles = roles_of(&i["titles"]).unwrap_or_default();
    let country = st(&i["country"]).trim().to_owned();
    let isos = match place_isos(&country) {
        Ok(isos) => isos,
        Err(ask) => return Ok(OpResult::error(ask)),
    };
    // The search itself takes one country; a region ("EU") is matched on each person's location.
    let iso = isos.first().filter(|_| isos.len() == 1).cloned();
    let names: Vec<String> = isos
        .iter()
        .map(|c| gtm_core::countries::full_name(c).to_lowercase())
        .collect();
    let want = host(&i["domain"]);
    let stem: String = want
        .split('.')
        .next()
        .unwrap_or("")
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    let here = |x: &Value| {
        let d = host(co(
            x,
            &[
                "/company_domain",
                "/organization_domain",
                "/company/domain",
                "/current_company_domain",
                "/domain",
            ],
        ));
        if !d.is_empty() {
            return d == want
                || d.ends_with(&format!(".{want}"))
                || want.ends_with(&format!(".{d}"));
        }
        let c: String = st(co(
            x,
            &[
                "/company",
                "/company_name",
                "/organization",
                "/current_company",
            ],
        ))
        .to_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
        c.is_empty() || c.contains(&stem) || stem.contains(&c)
    };
    let score = |x: &Value| {
        let t = st(co(x, &["/title", "/job_title"])).to_lowercase();
        let loc = st(co(x, &["/location", "/country", "/location_country"]));
        let ti = titles.iter().position(|w| t.contains(&w.to_lowercase()));
        let title_score = ti.map_or(0, |n| 10 - n as i32);
        let here_score = if loc.is_empty() || isos.is_empty() {
            0
        } else {
            let there = place_iso(&loc).ok().flatten();
            let low = loc.to_lowercase();
            if there.is_some_and(|t| isos.contains(&t)) || names.iter().any(|n| low.contains(n)) {
                5
            } else {
                -5
            }
        };
        title_score + here_score
    };
    let asks: Vec<Option<String>> = if titles.is_empty() {
        vec![None]
    } else {
        titles.iter().cloned().map(Some).collect()
    };
    let mut cost = 0.;
    let mut last: Option<OpResult> = None;
    for title in asks {
        let mut b = json!({ "company_domain": want, "limit": 5 });
        if let Some(t) = &title {
            b["title"] = json!(t);
        }
        if let Some(c) = &iso {
            b["country"] = json!(c);
        }
        o.idempotency_key = format!("{key}:{}", title.as_deref().unwrap_or(""));
        let r = call(p, "treg.people.search", &b, &o, now, |b| {
            let mut a: Vec<Value> = rows(co(b, &["/output/people", "/people", "/results", "/data"]))
                .into_iter()
                .filter(|x| !name(x).is_empty() && here(x))
                .collect();
            a.sort_by_key(|x| std::cmp::Reverse(score(x)));
            let x = a.first()?;
            Some(json!({ "name": name(x), "first_name": first(x), "title": co(x, &["/title", "/job_title"]), "linkedin": x["linkedin_url"], "location": x["location"] }))
        })
        .await?;
        cost += r.cost_usd;
        if r.kind == "hit" || r.kind == "error" {
            return Ok(OpResult {
                cost_usd: cost,
                ..r
            });
        }
        last = Some(r);
    }
    Ok(last.map_or_else(
        || OpResult::new("miss", None, 0., ""),
        |r| OpResult {
            cost_usd: cost,
            ..r
        },
    ))
}
fn name(p: &Value) -> String {
    p["name"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| {
            [st(&p["first_name"]), st(&p["last_name"])]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .trim()
        .into()
}
fn first(p: &Value) -> Value {
    p.get("first_name")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or_else(|| json!(name(p).split(' ').next().unwrap_or("")))
}
pub fn verdict(word: &Value, valid: &Value) -> String {
    let w = regex::Regex::new(r"[\s-]+")
        .expect("constant regex")
        .replace_all(&st(word).to_lowercase(), "_")
        .into_owned();
    match w.as_str() {
        "ok" | "valid" | "deliverable" | "safe" => "valid".into(),
        "catch_all" | "accept_all" | "acceptall" | "catchall" | "risky_catch_all" => {
            "catch_all".into()
        }
        "invalid" | "undeliverable" | "bounce" | "bounced" => "invalid".into(),
        "" => if valid == true {
            "valid"
        } else if valid == false {
            "invalid"
        } else {
            "unknown"
        }
        .into(),
        _ => w,
    }
}
pub(crate) async fn call(
    p: &Providers,
    endpoint: &str,
    body: &Value,
    o: &gtm_providers::CallOptions,
    now: DateTime<Utc>,
    pick: impl FnOnce(&Value) -> Option<Value>,
) -> Result<OpResult> {
    match p
        .call(
            endpoint,
            body,
            o,
            &mut Attempts::default(),
            now.timestamp_millis(),
        )
        .await
    {
        Ok(r) => Ok(serde_json::from_value(r.into_result(pick))?),
        Err(e) => Ok(OpResult::error(e.to_string())),
    }
}
fn find_body(i: &Value) -> Value {
    let mut b = json!({"full_name":i["full_name"]});
    if crate::template::is_truthy(&i["domain"]) {
        b["domain"] = i["domain"].clone();
    }
    if regex::Regex::new(r"(?i)^https?://([a-z]+\.)?linkedin\.com/in/")
        .expect("constant regex")
        .is_match(&st(&i["linkedin_url"]))
    {
        b["linkedin_url"] = i["linkedin_url"].clone();
    }
    b
}
pub async fn operation(
    p: &Providers,
    op: &Operation,
    i: &Value,
    ctx: &CallOptions,
    key: &str,
    now: DateTime<Utc>,
) -> Result<OpResult> {
    let mut o = gtm_providers::CallOptions::new(ctx.workspace_id.to_string(), key);
    o.max_cost_usd = ctx.max_cost_usd;
    o.strict = true;
    let id = op.id.as_str();
    if id == "wf.find" || id == "wf.check" {
        return waterfall(p, id, i, o, now).await;
    }
    match id {
        "company.search" => return icp_search(p, i, o, key, now).await,
        "companies.hiring" => return jobs_hiring(p, i, o, now).await,
        "decision_maker" => return best_person(p, i, o, key, now).await,
        _ => {}
    }
    if id == "people.at_company" {
        let titles = rows(&i["titles"]);
        let asks = if titles.is_empty() {
            vec![Value::Null]
        } else {
            titles
        };
        let limit = i["limit"].as_u64().unwrap_or(3) as usize;
        let mut people = vec![];
        let mut seen = std::collections::HashSet::new();
        let mut cost = 0.;
        // More than ten people: never past the price shown for that many.
        let most = (limit > 10 && o.max_cost_usd.is_none()).then(|| op.usd_for(i));
        for title in asks {
            if let Some(most) = most {
                if most - cost <= 0. {
                    break;
                }
                o.max_cost_usd = Some(most - cost);
            }
            let mut b = json!({"company_domain":i["domain"],"limit":limit});
            if !title.is_null() {
                b["title"] = title.clone();
            }
            o.idempotency_key = format!("{key}:{}", st(&title));
            let r = call(p, "treg.people.search", &b, &o, now, |b| {
                Some(b["people"].clone())
            })
            .await?;
            cost += r.cost_usd;
            if r.kind == "hit" {
                for x in rows(r.data.as_ref().unwrap_or(&Value::Null)) {
                    let n = name(&x);
                    let k = x["linkedin_url"].as_str().unwrap_or(&n).to_lowercase();
                    if n.is_empty() || !seen.insert(k) {
                        continue;
                    }
                    people.push(json!({"name":n,"first_name":first(&x),"title":x["title"],"linkedin_url":x["linkedin_url"],"location":x["location"]}));
                }
            }
            if people.len() >= limit {
                break;
            }
        }
        people.truncate(limit);
        let mut result = OpResult::new(
            if people.is_empty() { "miss" } else { "hit" },
            if people.is_empty() {
                None
            } else {
                Some(json!(people))
            },
            cost,
            "",
        );
        result.provider = None;
        return Ok(result);
    }
    let (endpoint, body) = match id {
        "email.find" => ("treg.people.email.find", find_body(i)),
        "email.find.via" | "email.verify.via" => {
            o.strict = false;
            o.prefer = vec![st(&i["provider"])];
            o.waterfall = false;
            (
                if id == "email.find.via" {
                    "treg.people.email.find"
                } else {
                    "treg.people.email.verify"
                },
                if id == "email.find.via" {
                    find_body(i)
                } else {
                    json!({"email":i["email"]})
                },
            )
        }
        "email.verify" => {
            o.method = Method::GET;
            (
                "millionverifier.people.email.verify",
                json!({"email":i["email"]}),
            )
        }
        "email.pattern" => {
            o.method = Method::GET;
            ("tomba.companies.emails.list", json!({"domain":i["domain"]}))
        }
        "companies.find" | "people.find" => {
            o.strict = false;
            if let Some(ex) = i["exclude"].as_str().filter(|s| !s.is_empty()) {
                o.exclude = vec![ex.into()];
            }
            let mut b = json!({"q":i["q"],"limit":if i["count_only"]==true{1}else if id=="companies.find"{(i["offset"].as_u64().unwrap_or(0)+i["limit"].as_u64().unwrap_or(25)).min(100)}else{i["limit"].as_u64().unwrap_or(25)}});
            if id == "people.find" && crate::template::is_truthy(&i["domain"]) {
                b["company_domain"] = i["domain"].clone();
            }
            (
                if id == "companies.find" {
                    "treg.companies.search"
                } else {
                    "treg.people.search"
                },
                b,
            )
        }
        "web.search" => {
            o.strict = false;
            (
                "treg.google.serp.organic",
                json!({"q":i["q"],"limit":i["limit"].as_u64().unwrap_or(10),"country":i["country"].as_str().unwrap_or("us")}),
            )
        }
        "maps.search" => {
            o.strict = false;
            (
                "treg.google.serp.maps",
                json!({"q":i["q"],"country":i["country"].as_str().unwrap_or("us")}),
            )
        }
        "company.details" => (
            "treg.companies.enrich",
            if i["domain"].is_string() {
                json!({"domain":host(&i["domain"])})
            } else {
                json!({"name":i["name"]})
            },
        ),
        "hiring.signals" => (
            "theirstack.jobs.search",
            json!({"company_domain_or":[i["domain"]],"job_title_or":roles_of(if i["roles"].is_null() { &i["keywords"] } else { &i["roles"] }).map_or(json!(["growth","performance marketing","paid social"]), Value::from),"posted_at_max_age_days":45,"limit":1}),
        ),
        "signal.funding" => {
            o.method = Method::GET;
            (
                "aviato.companies.funding_rounds",
                json!({"domain":i["domain"]}),
            )
        }
        "signal.news" => {
            o.method = Method::GET;
            ("treg.companies.news", json!({"domain":i["domain"]}))
        }
        "signal.job_change" => (
            "leadmagic.x.job-change-detector",
            json!({"profile_url":i["linkedin"],"company":i["company"]}),
        ),
        "tech.stack" => {
            o.method = Method::GET;
            (
                "predictleads.companies.technology_detections",
                json!({"domain":i["domain"]}),
            )
        }
        "person.profile" => (
            "treg.linkedin.user.profile",
            json!({"linkedin_url":i["linkedin_url"]}),
        ),
        "companies.similar" => ("treg.companies.similar", json!({"domain":i["domain"]})),
        "company.headcount" => {
            o.method = Method::GET;
            (
                "companyenrich.companies.workforce",
                json!({"domain":host(&i["domain"])}),
            )
        }
        "domain.traffic" => {
            o.method = Method::GET;
            (
                "spyfu.google.domain.overview",
                json!({"domain":host(&i["domain"]),"countryCode":i["country"].as_str().filter(|s|!s.is_empty()).unwrap_or("US").to_uppercase().chars().take(2).collect::<String>(),"pastNMonths":1}),
            )
        }
        "web.scrape" => ("treg.web.extract", json!({"url":page_url(&i["url"])})),
        "domain.emails" => {
            o.method = Method::GET;
            let mut b = json!({"domain":host(&i["domain"]),"limit":10});
            if crate::template::is_truthy(&i["department"]) {
                b["department"] = i["department"].clone();
            }
            ("tomba.companies.emails.list", b)
        }
        "company.jobs" => {
            if !crate::template::is_truthy(&i["domain"])
                && !crate::template::is_truthy(&i["company"])
            {
                return Ok(OpResult::new("miss", None, 0., ""));
            }
            let mut b = json!({"limit":25});
            if crate::template::is_truthy(&i["domain"]) {
                b["domain"] = json!(host(&i["domain"]));
            } else {
                b["name"] = i["company"].clone();
            }
            ("treg.companies.jobs.search", b)
        }
        "crm.list" => {
            return Ok(OpResult::error(format!(
                "{} isn't connected",
                if i["app"] == "hubspot" {
                    "HubSpot"
                } else {
                    "Salesforce"
                }
            )));
        }
        _ => return extra(p, op, i, ctx, key, now, o).await,
    };
    if o.strict {
        apply_route(&mut o, ctx, endpoint);
    }
    let mut r = call(p, endpoint, &body, &o, now, |b| pick(id, i, b)).await?;
    if id.ends_with(".via") && r.provider.is_none() {
        r.provider = Some(st(&i["provider"]));
    }
    Ok(r)
}
fn page_url(v: &Value) -> String {
    let s = st(v);
    if s.to_lowercase().starts_with("http://") || s.to_lowercase().starts_with("https://") {
        s
    } else {
        format!("https://{s}")
    }
}
fn pick(id: &str, i: &Value, b: &Value) -> Option<Value> {
    let d=match id {
        "email.find"|"email.find.via"=>{if !crate::template::is_truthy(&b["email"]){return None}json!({"email":b["email"]})},
        "email.verify.via"=>{if !crate::template::is_truthy(&b["status"]) && b.get("valid").is_none(){return None}json!({"email":i["email"],"status":verdict(&b["status"],&b["valid"]),"score":b["score"]})},
        "email.verify"=>{if b.is_null(){return None}json!({"email":b["email"],"status":verdict(co(b,&["/result","/status"]),&Value::Null),"role":crate::template::is_truthy(&b["role"]),"free":crate::template::is_truthy(&b["free"])})},
        "company.search"|"companies.find"=>{let a=rows(co(b,&["/output/companies","/companies","/results","/data"])).iter().map(company).filter(|c| !st(&c["domain"]).is_empty()).skip(i["offset"].as_u64().unwrap_or(0) as usize).collect::<Vec<_>>();if id=="company.search"{json!(a)}else{let count=b.get("count").filter(|v| !v.is_null()).map(|v| if v.is_number() {v.clone()} else {serde_json::from_str::<Value>(&st(v)).ok().filter(Value::is_number).unwrap_or(Value::Null)}).unwrap_or(json!(a.len()));if i["count_only"]==true{json!({"count":count})}else if a.is_empty(){return None}else{json!({"rows":a,"count":count})}}},
        "people.find"=>{let a=rows(&b["people"]).iter().filter(|p|!name(p).is_empty()).map(|p|json!({"full_name":name(p),"first_name":first(p),"title":p["title"],"linkedin":p["linkedin_url"],"company":co(p,&["/company","/company_name","/organization"]),"domain":host(co(p,&["/company_domain","/domain","/website"])),"location":p["location"]})).collect::<Vec<_>>();let count=b.get("count").filter(|v| !v.is_null()).map(|v| if v.is_number() {v.clone()} else {serde_json::from_str::<Value>(&st(v)).ok().filter(Value::is_number).unwrap_or(Value::Null)}).unwrap_or(json!(a.len()));if i["count_only"]==true{json!({"count":count})}else if a.is_empty(){return None}else{json!({"rows":a,"count":count})}},
        "web.search"=>json!(rows(co(b,&["/results","/organic"])).iter().map(|x|json!({"title":st(&x["title"]),"url":st(co(x,&["/link","/url"])),"snippet":st(co(x,&["/snippet","/description"]))})).filter(|x|st(&x["url"]).starts_with("http://")||st(&x["url"]).starts_with("https://")).collect::<Vec<_>>()),
        "maps.search"=>json!(rows(&b["places"]).iter().take(i["limit"].as_u64().unwrap_or(50) as usize).map(|p|json!({"company":st(co(p,&["/title","/name"])),"domain":host(co(p,&["/website","/domain","/url"])),"phone":co(p,&["/phone","/phoneNumber"]),"address":co(p,&["/address","/formatted_address"]),"rating":co(p,&["/rating","/totalScore"]),"reviews":co(p,&["/reviews","/reviewsCount","/user_ratings_total"]),"category":co(p,&["/category","/type","/types/0"])})).filter(|p|!st(&p["company"]).is_empty()).collect::<Vec<_>>()),
        "company.details"=>{let o=b.get("output").filter(|v| !v.is_null()).unwrap_or(b);if !crate::template::is_truthy(&o["name"]){return None}let emp=st(&o["employees"]);let lo=emp.split(|c:char|!c.is_ascii_digit()).find(|x|!x.is_empty()).and_then(|x|x.parse::<f64>().ok());let loc=o["location"].as_str().map(str::to_owned);let d=host(co(o,&["/domain","/website"]));json!({"company":st(&o["name"]),"domain":if d.is_empty(){if i["domain"].is_string(){host(&i["domain"])}else{String::new()}}else{d},"description":o["description"].as_str().map(|s|s.chars().take(600).collect::<String>()),"industry":o["industry"],"employees":lo,"employee_range":if emp.is_empty(){Value::Null}else{json!(emp)},"country":loc.as_deref().and_then(country_of),"location":loc,"linkedin_url":o["linkedin_url"]})},
        "hiring.signals"=>{let a=rows(co(b,&["/data","/jobs"]));let j=a.first()?;json!({"title":co(j,&["/job_title","/title"]),"posted":cut(co(j,&["/date_posted","/posted_at"]),10),"source":j["url"].as_str().unwrap_or("job post")})},
        "signal.funding"=>{let a=rows(co(b,&["/items","/rounds","/data"]));let r=a.first()?;json!({"round":co(r,&["/round_type","/name"]).as_str().unwrap_or("Round"),"amount":co(r,&["/amount_raised","/money_raised"]),"date":cut(co(r,&["/announced_on","/date"]),10)})},
        "signal.news"=>{let a=rows(co(b,&["/items","/news","/data"]));let n=a.first()?;json!({"title":co(n,&["/title","/attributes/summary"]).as_str().unwrap_or("News"),"date":cut(co(n,&["/date","/published_at","/attributes/found_at"]),10),"url":co(n,&["/url","/attributes/url"])})},
        "signal.job_change"=>{if b.is_null(){return None}json!({"changed":crate::template::is_truthy(co(b,&["/job_changed","/changed"])),"new_company":co(b,&["/current_company","/company_name"]),"new_domain":b["current_company_domain"],"title":b["current_title"]})},
        "tech.stack"=>json!(rows(&b["data"]).iter().map(|t|co(t,&["/attributes/name","/name"]).clone()).filter(crate::template::is_truthy).collect::<Vec<_>>()),
        "person.profile"=>{let b=b.get("output").unwrap_or(b);if !crate::template::is_truthy(&b["full_name"]){return None}json!({"full_name":b["full_name"],"headline":st(&b["headline"]),"location":st(&b["location"]),"about":cut(&b["about"],600),"followers":b["followers"],"connections":b["connections"]})},
        "companies.similar"=>{let a=rows(co(b,&["/output/companies","/companies"])).iter().map(company).filter(|c|!st(&c["domain"]).is_empty()||!st(&c["company"]).is_empty()).collect::<Vec<_>>();if a.is_empty(){return None}json!({"count":a.len(),"names":a.iter().take(15).map(|r|st(&r["company"])).collect::<Vec<_>>().join(", "),"domains":a.iter().take(15).map(|r|st(&r["domain"])).filter(|s|!s.is_empty()).collect::<Vec<_>>().join(", "),"companies":a.into_iter().take(50).collect::<Vec<_>>()})},
        _=>return pick_more(id,i,b),
    };
    Some(d)
}
fn pick_more(id: &str, i: &Value, b: &Value) -> Option<Value> {
    Some(match id {
        "company.headcount" => {
            let n = num(&b["observed_employee_count"]);
            let n = n.as_f64().filter(|n| *n != 0.)?;
            let mut hist = rows(&b["history"]);
            hist.sort_by_key(|r| std::cmp::Reverse(st(&r["date"])));
            let ago = |m: usize| {
                hist.get(m)
                    .map(|r| num(&r["observed_employee_count"]))
                    .and_then(|n| n.as_f64())
                    .filter(|n| *n != 0.)
                    .map(|old| ((n - old) / old * 1000.).round() / 10.)
            };
            let dep = &b["department_headcount"];
            json!({"employees":n,"range":b["employee_count_range"].as_str().unwrap_or(""),"growth_6m":ago(6),"growth_12m":ago(12),"sales":num(&dep["sales"]),"engineering":num(&dep["engineering_technical"]),"marketing":num(&dep["marketing"]),"as_of":hist.first().map(|r|cut(&r["date"],10)).unwrap_or_default()})
        }
        "domain.traffic" => {
            let a = rows(co(b, &["/results", "/data"]));
            let r = a
                .first()
                .or_else(|| b.as_array().and_then(|a| a.first()))
                .unwrap_or(b);
            if !r.is_object() {
                return None;
            }
            let n = |v: &Value| num(v).as_f64().unwrap_or(0.);
            let c = n(&r["monthlyOrganicClicks"]);
            let k = n(co(r, &["/totalOrganicResults", "/organicKeywords"]));
            let paid = n(&r["monthlyPaidClicks"]);
            if c == 0. && k == 0. && paid == 0. {
                return None;
            }
            json!({"organic_clicks":c,"paid_clicks":paid,"keywords":k,"ad_budget":n(&r["monthlyBudget"]),"month":if crate::template::is_truthy(&r["searchYear"]){format!("{}-{:02}",st(&r["searchYear"]),r["searchMonth"].as_u64().unwrap_or(1))}else{String::new()}})
        }
        "web.scrape" => {
            let a = rows(co(b, &["/output/pages", "/pages"]));
            let pg = a.first().unwrap_or_else(|| b.get("output").unwrap_or(b));
            let t = st(co(pg, &["/markdown", "/text", "/content"]))
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(8000)
                .collect::<String>();
            if t.is_empty() && !crate::template::is_truthy(&pg["title"]) {
                return None;
            }
            json!({"title":st(co(pg,&["/title","/metadata/title"])),"text":t,"url":page_url(&i["url"])})
        }
        "domain.emails" => {
            let list=rows(co(b,&["/data/emails","/emails"])).iter().filter(|e|crate::template::is_truthy(&e["email"])).map(|e|{let n=[st(&e["first_name"]),st(&e["last_name"])].into_iter().filter(|s|!s.is_empty()).collect::<Vec<_>>().join(" ");json!({"email":e["email"],"name":if n.is_empty(){st(&e["full_name"])}else{n},"title":st(co(e,&["/position","/title"]))})}).collect::<Vec<_>>();
            if list.is_empty() {
                return None;
            }
            json!({"count":list.len(),"pattern":st(co(b,&["/data/organization/pattern","/organization/pattern"])),"emails":list.iter().map(|e|st(&e["email"])).collect::<Vec<_>>().join(", "),"people":list})
        }
        "company.jobs" => {
            let jobs=rows(co(b,&["/output/jobs","/jobs","/data"])).iter().map(|j|json!({"title":st(co(j,&["/title","/job_title"])),"posted":cut(co(j,&["/date_posted","/posted_at","/posted"]),10),"location":st(&j["location"]),"url":st(co(j,&["/url","/job_url"]))})).filter(|j|!st(&j["title"]).is_empty()).collect::<Vec<_>>();
            let j = jobs.first()?;
            json!({"count":jobs.len(),"titles":jobs.iter().take(10).map(|j|st(&j["title"])).collect::<Vec<_>>().join(", "),"latest":j["title"],"posted":j["posted"],"url":j["url"],"jobs":jobs.iter().take(20).collect::<Vec<_>>()})
        }
        "email.pattern" => {
            let known = rows(co(b, &["/data/emails", "/emails", "/data"]));
            let parts = crate::mail::parts(&st(&i["full_name"]), false);
            if parts.len() < 2 {
                return None;
            }
            let shapes = |f: &str, l: &str| {
                vec![
                    format!("{f}.{l}"),
                    format!("{f}{l}"),
                    format!("{}{l}", f.chars().next().unwrap_or(' ')),
                    format!("{}.{l}", f.chars().next().unwrap_or(' ')),
                    f.to_owned(),
                    format!("{f}{}", l.chars().next().unwrap_or(' ')),
                ]
            };
            let mut votes = [0; 6];
            let mut order = vec![];
            for k in known {
                let f = st(&k["first_name"]).to_lowercase();
                let l = st(&k["last_name"]).to_lowercase();
                let email = st(co(&k, &["/email", "/value"])).to_lowercase();
                if f.is_empty()
                    || l.is_empty()
                    || !email.ends_with(&format!("@{}", st(&i["domain"])))
                {
                    continue;
                }
                for (j, s) in shapes(&f, &l).iter().enumerate() {
                    if email.split('@').next() == Some(s) {
                        if votes[j] == 0 {
                            order.push(j)
                        }
                        votes[j] += 1;
                    }
                }
            }
            let best = order
                .into_iter()
                .reduce(|best, j| if votes[j] > votes[best] { j } else { best })?;
            json!({"email":format!("{}@{}",shapes(&parts[0],&parts[parts.len()-1])[best],st(&i["domain"])),"pattern":true})
        }
        _ => return None,
    })
}
async fn waterfall(
    p: &Providers,
    id: &str,
    i: &Value,
    mut o: gtm_providers::CallOptions,
    now: DateTime<Utc>,
) -> Result<OpResult> {
    o.strict = false;
    let provider = st(&i["provider"]);
    let t = st(&i["type"]);
    if id == "wf.check" {
        if !["tomba", "trestleiq"].contains(&provider.as_str()) {
            return Ok(OpResult::error(format!("Unknown provider {provider}")));
        }
        o.method = Method::GET;
        o.max_cost_usd = None;
        let mut r=call(p,&format!("{provider}.people.phone.verify"),&json!({"phone":i["phone"]}),&o,now,|b|{let d=b.get("data").unwrap_or(b);let valid=co(d,&["/valid","/is_valid"]);if valid.is_null(){return None}let line=st(&d["line_type"]);let lower=line.to_lowercase();Some(json!({"valid":crate::template::is_truthy(valid),"line_type":if lower.contains("mobile"){json!("mobile")}else if lower.contains("land")||lower.contains("fixed_line"){json!("landline")}else if line.is_empty(){Value::Null}else{json!(line)}}))}).await?;
        r.provider = Some(provider);
        return Ok(r);
    }
    if !crate::waterfall::TYPES[&t]["providers"]
        .as_array()
        .is_some_and(|a| a.iter().any(|x| x["key"] == provider))
    {
        return Ok(OpResult::error(format!("Unknown provider {provider}")));
    }
    let parts = st(&i["full_name"]);
    let parts = parts.split_whitespace().collect::<Vec<_>>();
    let (endpoint, body) = match (t.as_str(), provider.as_str()) {
        ("linkedin", "icypeas-url") => (
            "icypeas.people.profile.url",
            json!({"firstname":parts.first().copied().unwrap_or(""),"lastname":parts.iter().skip(1).copied().collect::<Vec<_>>().join(" "),"companyOrDomain":if crate::template::is_truthy(&i["company"]){&i["company"]}else{&i["domain"]}}),
        ),
        ("domain", pr) => {
            o.method = Method::GET;
            match pr {
                "hunter" => (
                    "hunter.x.domain-finder",
                    json!({"company":i["company"],"limit":1}),
                ),
                "companyenrich" => (
                    "companyenrich.companies.autocomplete",
                    json!({"query":i["company"]}),
                ),
                _ => (
                    "tomba.companies.search.suggestions",
                    json!({"query":i["company"]}),
                ),
            }
        }
        _ => {
            o.prefer = vec![provider.clone()];
            o.waterfall = false;
            let ids = crate::waterfall::have(i);
            let mut b = json!({});
            for k in ["email", "domain"] {
                if ids.contains(&k) {
                    b[k] = i[k].clone();
                }
            }
            if ids.contains(&"linkedin_url") && t != "company" {
                b["linkedin_url"] = i["linkedin_url"].clone();
            }
            if t == "company" && ids.contains(&"company_linkedin") {
                b["linkedin_url"] = co(i, &["/company_linkedin", "/linkedin_url"]).clone();
            }
            if !st(&i["full_name"]).trim().is_empty() {
                b["full_name"] = i["full_name"].clone();
            }
            if t == "company" && ids.contains(&"company") {
                b["name"] = i["company"].clone();
            }
            (
                match t.as_str() {
                    "phone" => "treg.people.phone.find",
                    "personal_email" => "treg.people.email.find.personal",
                    "linkedin" => "treg.people.identity.resolve",
                    _ => "treg.companies.enrich",
                },
                b,
            )
        }
    };
    let mut r = call(p, endpoint, &body, &o, now, |b| {
        if endpoint == "icypeas.people.profile.url" {
            return (b["status"] == "FOUND" && crate::template::is_truthy(&b["result"]))
                .then(|| json!({"linkedin_url":b["result"]}));
        }
        if t == "domain" {
            let a = if b.is_array() {
                rows(b)
            } else {
                rows(co(b, &["/data", "/items"]))
            };
            let d = a.first()?;
            let n = if provider == "hunter" {
                &d["company_name"]
            } else {
                &d["name"]
            };
            let norm = |v: &Value| {
                let s = st(v).to_lowercase();
                let s =
                    regex::Regex::new(r"\b(inc|llc|ltd|limited|gmbh|co|corp|corporation|the)\b")
                        .expect("constant regex")
                        .replace_all(&s, "")
                        .into_owned();
                s.chars()
                    .filter(char::is_ascii_alphanumeric)
                    .collect::<String>()
            };
            let x = norm(n);
            let y = norm(&i["company"]);
            return (!x.is_empty()
                && !y.is_empty()
                && (x.contains(&y) || y.contains(&x))
                && crate::template::is_truthy(&d["domain"]))
            .then(|| json!({"domain":d["domain"],"name":n}));
        }
        let (field, extras) = match t.as_str() {
            "phone" => ("phone", vec!["line_type", "country_code"]),
            "personal_email" => ("email", vec!["verified"]),
            "linkedin" => ("linkedin_url", vec!["full_name"]),
            _ => (
                "name",
                vec![
                    "domain",
                    "industry",
                    "employees",
                    "founded",
                    "location",
                    "linkedin_url",
                    "description",
                ],
            ),
        };
        if !crate::template::is_truthy(&b[field]) {
            return None;
        }
        let mut d = json!({});
        d[field] = b[field].clone();
        for k in extras {
            d[k] = b[k].clone();
        }
        Some(d)
    })
    .await?;
    if r.provider.is_none() {
        r.provider = Some(provider)
    }
    Ok(r)
}
async fn extra(
    p: &Providers,
    op: &Operation,
    i: &Value,
    ctx: &CallOptions,
    key: &str,
    now: DateTime<Utc>,
    mut o: gtm_providers::CallOptions,
) -> Result<OpResult> {
    let id = op.id.as_str();
    if let Some(endpoint) = id.strip_prefix("lookup:") {
        o.method = op
            .method
            .as_deref()
            .or_else(|| {
                crate::lookups::LOOKUPS
                    .iter()
                    .find(|l| l["endpoint"] == endpoint)
                    .and_then(|l| l["method"].as_str())
            })
            .unwrap_or("POST")
            .parse::<Method>()
            .map_err(|e| crate::bad(e.to_string()))?;
        apply_route(&mut o, ctx, endpoint);
        return call(p, endpoint, i, &o, now, |b| Some(b.clone())).await;
    }
    if id.starts_with("signal.") {
        return super::live_signals::operation(p, id, i, o, now).await;
    }
    if id == "web.people" {
        return site_people(p, i, o, now).await;
    }
    if id == "email.guess" {
        return crate::mail::operation(i).await;
    }
    let (endpoint, body) = match id {
        "social.posts" | "social.latest" => {
            let (company, handle) = account(i);
            if i["platform"] == "x" {
                ("treg.x.user.posts", json!({"username":handle}))
            } else if company {
                o.method = Method::GET;
                (
                    "harvestapi.linkedin.company.posts",
                    json!({"companyUniversalName":handle,"scrapePostedLimit":"week"}),
                )
            } else {
                (
                    "treg.linkedin.user.posts",
                    json!({"linkedin_url":format!("https://www.linkedin.com/in/{handle}/"),"limit":10}),
                )
            }
        }
        "social.engagers" => {
            if i["platform"] == "x" {
                ("treg.x.post.comments", json!({"tweet_id":i["post"]}))
            } else {
                o.method = Method::GET;
                (
                    "fetchinio.linkedin.post.engagement",
                    json!({"postUrlOrUrn":i["post"],"commentCount":100,"reactionCount":100}),
                )
            }
        }
        "instagram.search" => {
            let mut q = ["q", "place"]
                .iter()
                .filter_map(|k| i[*k].as_str().filter(|s| !s.is_empty()))
                .collect::<Vec<_>>()
                .join(" ");
            if crate::template::is_truthy(&i["language"]) {
                q += &format!(" {}", st(&i["language"]));
            }
            ("treg.instagram.search.users", json!({"q":q}))
        }
        "meta_ads.search" => {
            if let Some(page) = i["page"].as_str().filter(|s| !s.is_empty()) {
                let v = page.trim();
                let field = if v.to_lowercase().starts_with("http://")
                    || v.to_lowercase().starts_with("https://")
                {
                    "facebook_url"
                } else if v.chars().all(|c| c.is_ascii_digit()) {
                    "page_id"
                } else if regex::Regex::new(r"(?i)^[a-z0-9-]+(\.[a-z0-9-]+)+$")
                    .expect("constant regex")
                    .is_match(v)
                {
                    "company_domain"
                } else {
                    "company_name"
                };
                let mut b = json!({});
                b[field] = json!(v);
                ("treg.meta-ads.library.advertiser", b)
            } else {
                o.method = Method::GET;
                let mut b = json!({"query":i["q"].as_str().unwrap_or(""),"status":i["status"].as_str().unwrap_or("ACTIVE"),"trim":true});
                for (src, dst) in [
                    ("country", "country"),
                    ("start", "start_date"),
                    ("end", "end_date"),
                    ("sort", "sort_by"),
                ] {
                    if crate::template::is_truthy(&i[src]) {
                        b[dst] = i[src].clone();
                    }
                }
                ("scrapecreators.x.v1-facebook-adlibrary-search-ads", b)
            }
        }
        "web.list" => {
            o.strict = false;
            let props = [
                "name",
                "website",
                "city",
                "region",
                "country",
                "phone",
                "category",
                "profile_url",
            ]
            .into_iter()
            .map(|k| (k.to_owned(), json!({"type":"string"})))
            .collect::<serde_json::Map<_, _>>();
            let schema = json!({"type":"object","properties":{"items":{"type":"array","items":{"type":"object","properties":props,"required":["name"]}},"total":{"type":"integer"},"next_page_url":{"type":"string"}},"required":["items"]});
            (
                "treg.web.extract.structured",
                json!({"url":i["url"],"schema":schema,"instruction":format!("List every business, practice or organization listed on this page (members, listings, exhibitors), with its website when shown. {} Give the link to the next page of results if there is one, and the total number of results if the page states it.",st(&i["hint"]))}),
            )
        }
        _ => return Ok(OpResult::error(format!("Unknown live operation {}", op.id))),
    };
    if o.strict {
        apply_route(&mut o, ctx, endpoint);
    }
    let mut r = call(p, endpoint, &body, &o, now, |b| pick_extra(id, i, b)).await?;
    if id == "social.latest" && r.kind == "hit" {
        let a = rows(r.data.as_ref().unwrap_or(&Value::Null));
        if let Some(first) = a.first() {
            r.data = Some(
                json!({"latest":first["text"],"posted":cut(&first["at"],10),"url":first["url"],"posts":a.len(),"recent":a.iter().take(5).map(|p|cut(&p["text"],160)).collect::<Vec<_>>().join(" | ")}),
            );
        }
    }
    let _ = (ctx, key);
    Ok(r)
}
fn account(i: &Value) -> (bool, String) {
    let t = st(&i["account"]).trim().trim_end_matches('/').to_owned();
    if i["platform"] == "x" {
        let re =
            regex::Regex::new(r"(?i)^https?://(www\.)?(x|twitter)\.com/").expect("constant regex");
        return (
            false,
            re.replace(&t, "")
                .trim_start_matches('@')
                .split(['/', '?'])
                .next()
                .unwrap_or("")
                .into(),
        );
    }
    let re = regex::Regex::new(r"(?i)linkedin\.com/(company|school|in)/([^/?#]+)")
        .expect("constant regex");
    if let Some(m) = re.captures(&t) {
        return (m[1].to_lowercase() != "in", decode_handle(&m[2]));
    }
    (false, t.trim_start_matches('@').into())
}
fn decode_handle(s: &str) -> String {
    let mut decoded = Vec::new();
    let mut chars = s.as_bytes().iter().copied();
    while let Some(b) = chars.next() {
        if b == b'%' {
            let pair = chars.next().zip(chars.next());
            if let Some((a, b)) =
                pair.and_then(|(a, b)| (a as char).to_digit(16).zip((b as char).to_digit(16)))
            {
                decoded.push((a * 16 + b) as u8);
            } else {
                return s.into();
            }
        } else {
            decoded.push(b);
        }
    }
    String::from_utf8(decoded).unwrap_or_else(|_| s.into())
}
fn post(i: &Value, p: &Value) -> Value {
    let x = i["platform"] == "x";
    let id = st(co(
        p,
        if x {
            &["/id_str", "/rest_id", "/tweet_id", "/id"]
        } else {
            &[
                "/linkedinUrl",
                "/url",
                "/postUrl",
                "/shareUrl",
                "/urn",
                "/activity_urn",
                "/id",
            ]
        },
    ));
    let at = co(
        p,
        &[
            "/postedAt/date",
            "/posted_at",
            "/postedAt",
            "/created_at",
            "/createdAt",
            "/date",
        ],
    );
    let date = if let Some(n) = at.as_f64() {
        chrono::DateTime::from_timestamp_millis((if n < 1e12 { n * 1000. } else { n }) as i64)
    } else {
        chrono::DateTime::parse_from_rfc3339(&st(at))
            .ok()
            .map(|d| d.with_timezone(&Utc))
    };
    json!({"id":id,"url":if x{format!("https://x.com/i/status/{id}")}else{co(p,&["/linkedinUrl","/url","/postUrl"]).as_str().unwrap_or(&id).into()},"text":cut(co(p,&["/content","/text","/full_text","/commentary"]),400),"at":date.map(|d|d.to_rfc3339_opts(chrono::SecondsFormat::Millis,true))})
}
fn engager(x: bool, a: &Value, kind: &str) -> Value {
    let handle = co(
        a,
        &[
            "/publicId",
            "/publicIdentifier",
            "/screen_name",
            "/username",
            "/user/screen_name",
        ],
    );
    let profile = if x {
        if handle.is_null() {
            String::new()
        } else {
            format!("https://x.com/{}", st(handle))
        }
    } else {
        co(a, &["/profileUrl", "/linkedinUrl"])
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| {
                if handle.is_null() {
                    String::new()
                } else {
                    format!("https://www.linkedin.com/in/{}/", st(handle))
                }
            })
    };
    json!({"name":co(a,&["/name","/user/name"]).as_str().map(str::to_owned).unwrap_or_else(||[st(&a["firstName"]),st(&a["lastName"])].into_iter().filter(|s|!s.is_empty()).collect::<Vec<_>>().join(" ")),"profile_url":profile.split('?').next().unwrap_or(""),"headline":st(co(a,&["/headline","/description","/user/description","/info"])),"website":co(a,&["/url","/user/url"]),"kind":kind,"text":if crate::template::is_truthy(&a["text"]){json!(cut(&a["text"],300))}else{Value::Null}})
}
fn pick_extra(id: &str, i: &Value, b: &Value) -> Option<Value> {
    Some(match id {
        "social.posts" | "social.latest" => json!(
            rows(co(
                b,
                &["/output/posts", "/elements", "/posts", "/data", "/items"]
            ))
            .iter()
            .map(|p| post(i, p))
            .filter(|p| !st(&p["id"]).is_empty())
            .collect::<Vec<_>>()
        ),
        "social.engagers" => {
            let mut a = vec![];
            if i["platform"] == "x" {
                a = rows(co(b, &["/output/comments", "/comments", "/data"]))
                    .iter()
                    .map(|c| engager(true, c, "reply"))
                    .collect()
            } else {
                for c in rows(&b["comments"]) {
                    for c in std::iter::once(c.clone()).chain(rows(&c["replies"])) {
                        let mut author = c["author"].clone();
                        if author.is_object() {
                            author["text"] = c["text"].clone();
                        }
                        a.push(engager(false, &author, "comment"));
                    }
                }
                for r in rows(&b["reactions"]) {
                    a.push(engager(false, &r["actor"], "reaction"));
                }
            }
            json!(
                a.into_iter()
                    .filter(|a| !st(&a["profile_url"]).is_empty())
                    .collect::<Vec<_>>()
            )
        }
        "instagram.search" => {
            let re = regex::Regex::new(r"(?i)[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,}")
                .expect("constant regex");
            json!(rows(co(b,&["/output/users","/users"])).iter().map(|u|{let h=st(co(u,&["/username","/handle","/user_name"]));let bio=st(co(u,&["/biography","/bio","/passage"]));let email=co(u,&["/public_email","/business_email"]).as_str().map(str::to_owned).or_else(||re.find(&bio).map(|m|m.as_str().to_lowercase()));json!({"name":co(u,&["/full_name","/name"]).as_str().unwrap_or(&h),"handle":h,"profile_url":co(u,&["/profile_url","/url"]).as_str().map(str::to_owned).unwrap_or_else(||if h.is_empty(){String::new()}else{format!("https://www.instagram.com/{h}/")}),"bio":bio,"followers":co(u,&["/follower_count","/followers"]),"email":email.unwrap_or_default(),"category":st(co(u,&["/category","/business_category_name"]))})}).filter(|u|!st(&u["profile_url"]).is_empty()).collect::<Vec<_>>())
        }
        "meta_ads.search" => {
            let mut a=rows(co(b,if crate::template::is_truthy(&i["page"]){&["/output/ads","/ads","/results","/searchResults"]}else{&["/searchResults","/results","/ads"]})).iter().map(|a|json!({"advertiser":st(co(a,&["/page_name","/snapshot/page_name","/advertiser"])).trim(),"page_url":a.pointer("/snapshot/page_profile_uri").cloned().unwrap_or_else(||if crate::template::is_truthy(&a["page_id"]){json!(format!("https://www.facebook.com/{}",st(&a["page_id"])))}else{json!("")}),"ad_text":cut(co(a,&["/snapshot/body/text","/body"]),300),"landing":st(co(a,&["/snapshot/link_url","/link_url"])),"started":st(co(a,&["/start_date_string","/start_date"])),"active":a["is_active"],"ad_url":if crate::template::is_truthy(&a["ad_archive_id"]){format!("https://www.facebook.com/ads/library/?id={}",st(&a["ad_archive_id"]))}else{String::new()}})).filter(|a|!st(&a["advertiser"]).is_empty()).collect::<Vec<_>>();
            if i["per"] == "ad" {
                a.truncate(i["limit"].as_u64().unwrap_or(100) as usize);
            } else {
                let mut grouped: Vec<Value> = vec![];
                for mut row in a {
                    if let Some(e) = grouped
                        .iter_mut()
                        .find(|e| e["advertiser"] == row["advertiser"])
                    {
                        e["ads"] = json!(e["ads"].as_u64().unwrap_or(0) + 1);
                    } else {
                        if let Some(obj) = row.as_object_mut() {
                            obj.remove("ad_url");
                            obj.remove("active");
                        }
                        row["ads"] = json!(1);
                        grouped.push(row)
                    }
                }
                a = grouped;
            }
            json!(a)
        }
        "web.list" => {
            let mut d = b.get("data").unwrap_or(b);
            if let Some(a) = d
                .as_array()
                .filter(|a| a.len() == 1 && a[0]["items"].is_array())
            {
                d = &a[0];
            }
            let a = rows(if d["items"].is_array() {
                &d["items"]
            } else {
                d
            });
            let items=a.iter().map(|x|{let mut r=json!({"company":st(co(x,&["/name","/company"])).trim(),"domain":host(co(x,&["/website","/url"]))});for k in ["city","region","country","phone","category","profile_url"]{let v=if k=="region"{co(x,&["/region","/state"])}else{&x[k]};r[k]=if crate::template::is_truthy(v){v.clone()}else{Value::Null};}r}).filter(|r|!st(&r["company"]).is_empty()).collect::<Vec<_>>();
            if items.is_empty() {
                return None;
            }
            let next = st(&d["next_page_url"]).trim().to_owned();
            let index = items.len() >= 5
                && items
                    .iter()
                    .filter(|x| {
                        st(&x["domain"]).is_empty() && crate::template::is_truthy(&x["profile_url"])
                    })
                    .count() as f64
                    / items.len() as f64
                    >= 0.8;
            let mut out = json!({"items":items,"total":num(&d["total"]),"next":if (next.starts_with("http://")||next.starts_with("https://"))&&next!=st(&i["url"]){json!(next)}else{Value::Null},"index":index});
            if index {
                out["categories"] = json!(
                    items
                        .iter()
                        .take(40)
                        .map(|x| json!({"name":x["company"],"url":x["profile_url"]}))
                        .collect::<Vec<_>>()
                );
            }
            out
        }
        _ => return None,
    })
}
async fn site_people(
    p: &Providers,
    i: &Value,
    mut o: gtm_providers::CallOptions,
    now: DateTime<Utc>,
) -> Result<OpResult> {
    o.strict = false;
    let dom = host(&i["domain"]);
    let url = format!("https://{dom}/");
    let key = o.idempotency_key.clone();
    let schema = json!({"type":"object","properties":{"people":{"type":"array","items":{"type":"object","properties":{"name":{"type":"string"},"title":{"type":"string"},"email":{"type":"string"}},"required":["name"]}},"generic_email":{"type":"string"},"team_page_url":{"type":"string"}},"required":["people"]});
    let instruction = "List the real people this business names on this page (owners, founders, partners, doctors, managers, staff), with their job title and email when shown. Give a general inbox shown on the page (info@, hello@, office@) as generic_email, and the link to the page about the team or the people if this page isn't it. Never invent anyone.";
    let unwrap = |b: &Value| {
        let d = if b.get("_treg").is_some() && b.get("output").is_some() {
            &b["output"]
        } else {
            b
        };
        let d = d.get("data").unwrap_or(d);
        if let Some(a) = d.as_array().filter(|a| a.len() == 1) {
            a[0].clone()
        } else {
            d.clone()
        }
    };
    let mut d = json!({});
    let mut cost = 0.;
    let mut next = url.clone();
    for pass in 0..2 {
        o.idempotency_key = format!("{key}:{next}");
        let r = p
            .call(
                "treg.web.extract.structured",
                &json!({"url":next,"schema":schema,"instruction":instruction}),
                &o,
                &mut Attempts::default(),
                now.timestamp_millis(),
            )
            .await
            .map_err(|e| crate::bad(e.to_string()))?;
        cost += r.cost_usd;
        if r.status < 400 && (pass == 1 || !r.treg_error) {
            let old = d["generic_email"].clone();
            d = unwrap(&r.body);
            if pass == 1 && d["generic_email"].is_null() && d.is_object() {
                d["generic_email"] = old;
            }
        }
        next = st(&d["team_page_url"]);
        if !rows(&d["people"]).is_empty()
            || !(next.starts_with("http://") || next.starts_with("https://"))
        {
            break;
        }
    }
    let ok = |v: &Value| {
        let s = st(v).to_lowercase();
        if v.is_string() && s.ends_with(&format!("@{dom}")) {
            json!(s)
        } else {
            Value::Null
        }
    };
    let people=rows(&d["people"]).iter().map(|p|json!({"name":st(&p["name"]).trim(),"title":st(&p["title"]).trim(),"email":ok(&p["email"])})).filter(|p|st(&p["name"]).split_whitespace().count()>=2).take(8).collect::<Vec<_>>();
    if people.is_empty() {
        return Ok(OpResult::new("miss", None, cost, "site"));
    }
    let want = rows(&i["titles"]);
    let re =
        regex::Regex::new("(?i)owner|founder|principal|partner|director|ceo|president|managing")
            .expect("constant regex");
    let best = people
        .iter()
        .find(|p| {
            want.iter().any(|w| {
                st(&p["title"])
                    .to_lowercase()
                    .contains(&st(w).to_lowercase())
            })
        })
        .or_else(|| people.iter().find(|p| re.is_match(&st(&p["title"]))))
        .unwrap_or(&people[0]);
    Ok(OpResult::new(
        "hit",
        Some(
            json!({"name":best["name"],"first_name":st(&best["name"]).split_whitespace().next().unwrap_or(""),"title":best["title"].as_str().filter(|s|!s.is_empty()).unwrap_or("Team"),"email":best["email"],"generic_email":ok(&d["generic_email"]),"people":people,"source_url":url}),
        ),
        cost,
        "site",
    ))
}

fn apply_route(o: &mut gtm_providers::CallOptions, ctx: &CallOptions, endpoint: &str) {
    static CHOICES: std::sync::LazyLock<Value> = std::sync::LazyLock::new(|| {
        serde_json::from_str(include_str!("route_choices.json")).expect("checked-in choices")
    });
    let Some(job) = endpoint.strip_prefix("treg.") else {
        return;
    };
    let Some(pref) = ctx.managed_routes.get(job) else {
        return;
    };
    o.waterfall = pref.fallback;
    if let Some(provider) = &pref.provider
        && CHOICES[job]
            .as_array()
            .is_some_and(|a| a.len() > 1 && a.iter().any(|p| p == provider))
    {
        o.prefer = vec![provider.clone()];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn find_body_keeps_only_linkedin_person_links() {
        assert_eq!(
            find_body(
                &json!({"full_name":"Jane Doe","domain":"acme.example","linkedin_url":"https://example.com/in/jane"})
            ),
            json!({"full_name":"Jane Doe","domain":"acme.example"})
        );
        assert_eq!(
            find_body(
                &json!({"full_name":"Jane Doe","linkedin_url":"https://uk.linkedin.com/in/jane/"})
            ),
            json!({"full_name":"Jane Doe","linkedin_url":"https://uk.linkedin.com/in/jane/"})
        );
    }
    #[test]
    fn pattern_uses_known_names_and_normalizes_target() {
        let b = json!({"data":{"emails":[{"email":"john.smith@acme.example","first_name":"John","last_name":"Smith"}]}});
        assert_eq!(
            pick_more(
                "email.pattern",
                &json!({"full_name":"Jáné Dœ Doe","domain":"acme.example"}),
                &b
            ),
            Some(json!({"email":"jane.doe@acme.example","pattern":true}))
        );
        assert!(
            pick_more(
                "email.pattern",
                &json!({"full_name":"Jane Doe","domain":"other.example"}),
                &b
            )
            .is_none()
        );
    }
    #[test]
    fn workspace_preferences_only_route_known_choices() {
        use crate::data::ManagedRoute;
        let mut ctx = CallOptions::new(uuid::Uuid::nil());
        ctx.managed_routes.insert(
            "people.email.find".into(),
            ManagedRoute {
                provider: Some("hunter".into()),
                fallback: false,
            },
        );
        let mut o = gtm_providers::CallOptions::new("workspace", "key");
        apply_route(&mut o, &ctx, "treg.people.email.find");
        assert_eq!(o.prefer, vec!["hunter"]);
        assert!(!o.waterfall);
        ctx.managed_routes.insert(
            "people.email.find".into(),
            ManagedRoute {
                provider: Some("unknown".into()),
                fallback: false,
            },
        );
        let mut o = gtm_providers::CallOptions::new("workspace", "key");
        apply_route(&mut o, &ctx, "treg.people.email.find");
        assert!(o.prefer.is_empty());
        assert!(!o.waterfall);
    }
}
