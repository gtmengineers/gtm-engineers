//! Find people and Find companies (Node `pipeline/outbound/search.ts` and `find-linked.ts`): filters or a plain
//! description, a count before anything runs, then import N rows into a table. Sources: our shared company index
//! (instant and free), then search through the data gateway in two passes, merged and deduped. Big imports fill in the
//! background (`find_import`). People at the companies of a table stay linked to it. Sources are never named.

use super::tbl::{call, cut, jnum, num, s, truthy};
use super::{Result, say};
use crate::toolkit::js;
use gtm_providers::Providers;
use serde_json::{Map, Value, json};
use sqlx::PgPool;

pub const MAX_IMPORT: f64 = 50_000.;
pub const SYNC_IMPORT: f64 = 1000.;

fn trim(x: &str) -> &str {
    js::trim(x)
}
fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}
/// `list(x)`: strings, trimmed, non-empty. Every one of them: the 21st title used to be dropped without a word.
fn list(x: &Value) -> Vec<String> {
    x.as_array()
        .map(|a| {
            a.iter()
                .map(|v| trim(&js::string(v)).to_string())
                .filter(|v| !v.is_empty())
                .collect()
        })
        .unwrap_or_default()
}
fn words(xs: &[String]) -> String {
    xs.join(" or ")
}
/// `${x}` in a template string.
fn t(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        v => js::string(v),
    }
}
fn money(n: f64) -> String {
    let body = if n >= 1e9 {
        format!("{}B", js::num_str(round(n / 1e8) / 10.))
    } else if n >= 1e6 {
        format!("{}M", js::num_str(round(n / 1e5) / 10.))
    } else if n >= 1e3 {
        format!("{}K", js::num_str(round(n / 1e3)))
    } else {
        js::num_str(n)
    };
    format!("${body}")
}
fn band(b: &str) -> (f64, f64) {
    let x = b.replace(',', "");
    let mut p = x.split(['-', '+']);
    let a = js::to_number(&json!(p.next().unwrap_or("")));
    let z = js::to_number(&json!(p.next().unwrap_or("")));
    (
        if a == 0. || a.is_nan() { 1. } else { a },
        if z == 0. || z.is_nan() {
            10_000_000.
        } else {
            z
        },
    )
}
fn more_words(f: &Value) -> Vec<String> {
    let tr = truthy;
    let rev = if tr(&f["revenue_min"]) || tr(&f["revenue_max"]) {
        format!(
            "with revenue {}{}{}",
            if tr(&f["revenue_min"]) {
                format!("over {}", money(num(&f["revenue_min"])))
            } else {
                String::new()
            },
            if tr(&f["revenue_min"]) && tr(&f["revenue_max"]) {
                " and "
            } else {
                ""
            },
            if tr(&f["revenue_max"]) {
                format!("under {}", money(num(&f["revenue_max"])))
            } else {
                String::new()
            }
        )
    } else {
        String::new()
    };
    let mut place = list(&f["cities"]);
    place.extend(list(&f["states"]));
    let founded = if tr(&f["founded_min"]) && tr(&f["founded_max"]) {
        format!(
            "founded between {} and {}",
            t(&f["founded_min"]),
            t(&f["founded_max"])
        )
    } else if tr(&f["founded_min"]) {
        format!("founded in or after {}", t(&f["founded_min"]))
    } else if tr(&f["founded_max"]) {
        format!("founded in or before {}", t(&f["founded_max"]))
    } else {
        String::new()
    };
    let rounds = if tr(&f["rounds_min"]) || tr(&f["rounds_max"]) {
        let r = if tr(&f["rounds_min"]) && tr(&f["rounds_max"]) {
            format!("{}-{}", t(&f["rounds_min"]), t(&f["rounds_max"]))
        } else if tr(&f["rounds_min"]) {
            format!("{} or more", t(&f["rounds_min"]))
        } else {
            format!("at most {}", t(&f["rounds_max"]))
        };
        format!("with {r} funding rounds")
    } else {
        String::new()
    };
    let raised = if tr(&f["raised_min"]) || tr(&f["raised_max"]) {
        let (lo, hi) = (&f["raised_min"], &f["raised_max"]);
        let b = if tr(lo) && tr(hi) {
            format!("between {} and {}", money(num(lo)), money(num(hi)))
        } else if tr(lo) {
            format!("over {}", money(num(lo)))
        } else {
            format!("under {}", money(num(hi)))
        };
        format!("that raised {b} in total")
    } else {
        String::new()
    };
    let l = |k: &str| list(&f[k]);
    let w = |pre: &str, k: &str, post: &str| {
        if l(k).is_empty() {
            String::new()
        } else {
            format!("{pre}{}{post}", words(&l(k)))
        }
    };
    vec![
        w("with ", "size_bands", " employees"),
        w("not ", "not_size_bands", " employees"),
        w("(", "company_types", ")"),
        rev,
        raised,
        founded,
        rounds,
        w("in postal code ", "postal_codes", ""),
        w("not in postal code ", "not_postal_codes", ""),
        if place.is_empty() {
            String::new()
        } else {
            format!("in {}", words(&place))
        },
        w("who used to work at ", "past_companies", ""),
        if tr(&f["started_within"]) {
            format!(
                "who started their current role in the last {} days",
                js::num_str(round(num(&f["started_within"])))
            )
        } else {
            String::new()
        },
        w("not ", "not_seniority", " level"),
        w("not in ", "not_departments", ""),
        w("not using ", "not_technologies", ""),
        w("not about ", "not_keywords", ""),
        w("not ", "not_titles", ""),
        w("not in ", "not_industries", ""),
        w("not in ", "not_locations", ""),
    ]
    .into_iter()
    .filter(|x| !x.is_empty())
    .collect()
}

/// The AI's ask that turns a plain description into this search's filters (the Find screens' box, and people searches
/// asked for in a chat). The lists are the values the filters take.
pub fn filters_prompt(
    companies: bool,
    words: &str,
    seniority: &str,
    departments: &str,
    sizes: &str,
    funding: &str,
) -> String {
    format!(
        "Turn this request for a B2B {} search into filters. Use only what it says; leave the rest out. Kinds of company (SaaS, fintech, agency, ecommerce) go in keywords; tools they use go in tech; job titles go in titles. seniority from: {seniority}. departments from: {departments}. sizes from: {sizes}. funding from: {funding}. reply: one short friendly line saying what you set.\n\nRequest: {words}",
        if companies { "company" } else { "people" },
    )
}

/// That ask's answer as the filters `describe` and the search read; None when it set none.
pub fn filters_from(a: &Value, companies: bool) -> Option<Value> {
    let mut f = json!({ "kind": if companies { "companies" } else { "people" } });
    let mut any = false;
    let mut keys = vec![
        ("industries", "industries"),
        ("countries", "locations"),
        ("states", "states"),
        ("cities", "cities"),
        ("sizes", "size_bands"),
        ("keywords", "keywords"),
        ("tech", "technologies"),
        ("funding", "funding"),
    ];
    if !companies {
        keys.extend([
            ("titles", "titles"),
            ("seniority", "seniority"),
            ("departments", "departments"),
        ]);
    }
    for (from, to) in keys {
        let v = list(&a[from]);
        if !v.is_empty() {
            f[to] = json!(v);
            any = true;
        }
    }
    for (from, to) in [("emp_min", "size_min"), ("emp_max", "size_max")] {
        let n = num(&a[from]);
        if n.is_finite() && n > 0. {
            f[to] = jnum(n);
            any = true;
        }
    }
    any.then_some(f)
}

/// Node `describe`: the filters as one description, for sources that take free text.
pub fn describe(f: &Value) -> String {
    let d = trim(&s(&f["describe"])).to_string();
    if !d.is_empty() {
        return d;
    }
    let has = |k: &str| f.get(k).is_some();
    let size = if has("size_min") || has("size_max") {
        let lo = if f["size_min"].is_null() {
            "1".into()
        } else {
            t(&f["size_min"])
        };
        let hi_v = if f["size_max"].is_null() {
            json!(100000)
        } else {
            f["size_max"].clone()
        };
        let hi = if num(&hi_v) >= 100000. {
            "any number of".into()
        } else {
            t(&f["size_max"])
        };
        format!("{lo}-{hi} employee")
    } else {
        String::new()
    };
    let l = |k: &str| list(&f[k]);
    let companies = [size.clone(), words(&l("industries")), "companies".into()]
        .into_iter()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let parts: Vec<String> = if f["kind"] == "people" {
        let titles = l("titles");
        // "Head of" and "Legal" are already said by the title "Head of Legal": said once.
        let unsaid = |k: &str| -> Vec<String> {
            l(k).into_iter()
                .filter(|x| {
                    let x = x.to_lowercase();
                    titles.is_empty() || !titles.iter().all(|t| t.to_lowercase().contains(&x))
                })
                .collect()
        };
        let (seniority, departments) = (unsaid("seniority"), unsaid("departments"));
        vec![
            if seniority.is_empty() {
                String::new()
            } else {
                words(&seniority)
            },
            if titles.is_empty() {
                "people".into()
            } else if f["title_match"] == "exact" {
                words(
                    &titles
                        .iter()
                        .map(|x| format!("\"{x}\""))
                        .collect::<Vec<_>>(),
                )
            } else {
                words(&titles)
            },
            if departments.is_empty() {
                String::new()
            } else {
                format!("in {}", words(&departments))
            },
            format!("at {companies}"),
            if l("technologies").is_empty() {
                String::new()
            } else {
                format!("using {}", words(&l("technologies")))
            },
            if l("funding").is_empty() {
                String::new()
            } else {
                format!("({})", words(&l("funding")))
            },
            if l("locations").is_empty() {
                String::new()
            } else {
                format!("in {}", words(&l("locations")))
            },
            if l("keywords").is_empty() {
                String::new()
            } else {
                format!("about {}", words(&l("keywords")))
            },
        ]
    } else {
        vec![
            companies,
            if l("technologies").is_empty() {
                String::new()
            } else {
                format!("using {}", words(&l("technologies")))
            },
            if l("funding").is_empty() {
                String::new()
            } else {
                format!("({})", words(&l("funding")))
            },
            if truthy(&f["founded_after"]) {
                format!("founded after {}", t(&f["founded_after"]))
            } else {
                String::new()
            },
            if l("locations").is_empty() {
                String::new()
            } else {
                format!("in {}", words(&l("locations")))
            },
            if l("keywords").is_empty() {
                String::new()
            } else {
                format!("about {}", words(&l("keywords")))
            },
        ]
    };
    let ex = l("exclude");
    let mut all: Vec<String> = parts;
    all.extend(more_words(f));
    all.push(if ex.is_empty() {
        String::new()
    } else {
        format!("excluding {}", words(&ex))
    });
    let joined = all
        .into_iter()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let ws = regex::Regex::new(r"\s+").expect("re");
    trim(&ws.replace_all(&joined, " ")).to_string()
}

/// `host(v)`.
pub fn host_of(v: &Value) -> String {
    let x = trim(&s(v)).to_lowercase();
    let x = x
        .strip_prefix("https://")
        .or_else(|| x.strip_prefix("http://"))
        .unwrap_or(&x)
        .to_string();
    let x = x.strip_prefix("www.").unwrap_or(&x).to_string();
    x.split('/').next().unwrap_or("").to_string()
}
fn low(v: &Value) -> String {
    s(v).to_lowercase()
}
fn strip_li(x: &str) -> String {
    let x = x
        .strip_prefix("https://")
        .or_else(|| x.strip_prefix("http://"))
        .unwrap_or(x);
    let x = x.strip_prefix("www.").unwrap_or(x);
    x.strip_suffix('/').unwrap_or(x).to_string()
}
fn num_of(v: &Value) -> Option<f64> {
    let raw = s(v);
    let digits: String = raw
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let n = js::to_number(&json!(digits));
    if !trim(&raw).is_empty() && n.is_finite() {
        Some(n)
    } else {
        None
    }
}
fn first<'a>(r: &'a Value, keys: &[&str]) -> &'a Value {
    keys.iter()
        .map(|k| &r[*k])
        .find(|v| !v.is_null())
        .unwrap_or(&Value::Null)
}

/// Node `excluded` (exported as `leftOut`): a row matches a "Leave out" word, or falls outside a filter the row speaks to.
pub fn left_out(f: &Value, r: &Value) -> bool {
    let hit = |xs: &Value, v: String| {
        let tv = v.to_lowercase();
        !tv.is_empty()
            && xs
                .as_array()
                .into_iter()
                .flatten()
                .any(|x| tv.contains(&s(x).to_lowercase()))
    };
    let place = [&r["location"], &r["country"], &r["city"]]
        .iter()
        .filter(|x| truthy(x))
        .map(|x| t(x))
        .collect::<Vec<_>>()
        .join(" ");
    if hit(&f["not_titles"], s(&r["title"]))
        || hit(&f["not_industries"], s(&r["industry"]))
        || hit(&f["not_locations"], place)
    {
        return true;
    }
    let titles = list(&f["titles"]);
    if f["title_match"] == "exact"
        && !titles.is_empty()
        && truthy(&r["title"])
        && !titles
            .iter()
            .any(|x| x.to_lowercase() == trim(&low(&r["title"])))
    {
        return true;
    }
    let nospace = |x: &str| x.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    let pc = nospace(&low(first(r, &["postal_code", "zip", "postcode"])));
    let pcs = list(&f["postal_codes"]);
    if !pc.is_empty() && !pcs.is_empty() && !pcs.iter().any(|x| nospace(&x.to_lowercase()) == pc) {
        return true;
    }
    if !pc.is_empty()
        && list(&f["not_postal_codes"])
            .iter()
            .any(|x| nospace(&x.to_lowercase()) == pc)
    {
        return true;
    }
    if let Some(emp) = num_of(&r["employees"]) {
        let bands = list(&f["size_bands"]);
        if !bands.is_empty()
            && !bands
                .iter()
                .map(|b| band(b))
                .any(|(lo, hi)| emp >= lo && emp <= hi)
        {
            return true;
        }
        if list(&f["not_size_bands"])
            .iter()
            .map(|b| band(b))
            .any(|(lo, hi)| emp >= lo && emp <= hi)
        {
            return true;
        }
    }
    let bound = |k: &str| f.get(k).map(js::to_number);
    let out = |v: Option<f64>, lo: Option<f64>, hi: Option<f64>| {
        v.is_some_and(|v| lo.is_some_and(|lo| v < lo) || hi.is_some_and(|hi| v > hi))
    };
    if out(
        num_of(first(r, &["founded", "founded_year"])),
        bound("founded_min"),
        bound("founded_max"),
    ) || out(
        num_of(first(r, &["total_funding", "funding_total"])),
        bound("raised_min"),
        bound("raised_max"),
    ) || out(
        num_of(&r["funding_rounds"]),
        bound("rounds_min"),
        bound("rounds_max"),
    ) {
        return true;
    }
    let began = js::parse_date(&s(first(r, &["started_at", "start_date", "job_started"])))
        .unwrap_or(f64::NAN);
    if truthy(&f["started_within"]) && began != 0. && !began.is_nan() {
        let now = chrono::Utc::now().timestamp_millis() as f64;
        if now - began > num(&f["started_within"]) * 86_400_000. {
            return true;
        }
    }
    if f["exclude_list"].as_array().is_some_and(|a| !a.is_empty()) {
        let set: Vec<String> = f["exclude_list"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|x| {
                let tx = trim(&js::string(x)).to_lowercase();
                if tx.contains('@') {
                    tx
                } else if tx.contains("linkedin.com") {
                    strip_li(&tx)
                } else {
                    host_of(&json!(tx))
                }
            })
            .filter(|x| !x.is_empty())
            .collect();
        let li = strip_li(&low(first(r, &["linkedin", "linkedin_url"])));
        if (truthy(&r["domain"]) && set.contains(&host_of(&r["domain"])))
            || (!li.is_empty() && set.contains(&li))
            || (truthy(&r["email"]) && set.contains(&low(&r["email"])))
        {
            return true;
        }
    }
    let ex: Vec<String> = list(&f["exclude"])
        .iter()
        .map(|x| x.to_lowercase())
        .collect();
    if ex.is_empty() {
        return false;
    }
    let hay = ["company", "name", "domain", "title", "industry"]
        .iter()
        .map(|k| low(&r[*k]))
        .collect::<Vec<_>>()
        .join(" | ");
    ex.iter().any(|x| hay.contains(x.as_str()))
}

fn per_of(f: &Value) -> usize {
    if f["kind"] == "people" && num(&f["per_company"]) > 0. {
        round(num(&f["per_company"])).min(100.) as usize
    } else {
        0
    }
}
/// Node `perCompany`: the limit per company on a page of matches.
pub fn per_company(f: &Value, page: &[Value], n: usize) -> Value {
    let per = per_of(f);
    if per == 0 {
        return json!({ "rows": page.iter().take(n).collect::<Vec<_>>(), "cut": 0, "cut_companies": 0 });
    }
    let mut at: std::collections::HashMap<String, usize> = Default::default();
    let mut hit: Vec<String> = vec![];
    let mut kept = vec![];
    let mut cut = 0;
    for r in page {
        let h = host_of(&r["domain"]);
        let co = if h.is_empty() {
            trim(&s(&r["company"])).to_lowercase()
        } else {
            h
        };
        if !co.is_empty() {
            let k = at.get(&co).copied().unwrap_or(0);
            if k >= per {
                cut += 1;
                if !hit.contains(&co) {
                    hit.push(co);
                }
                continue;
            }
            at.insert(co, k + 1);
        }
        kept.push(r.clone());
    }
    json!({ "rows": kept.into_iter().take(n).collect::<Vec<_>>(), "cut": cut, "cut_companies": hit.len() })
}

// ---- Our company index -------------------------------------------------------------------------------------------------------
pub async fn index_companies(db: &PgPool, items: &[Value]) -> Result<()> {
    for c in items {
        let d = host_of(&c["domain"]);
        if !d.contains('.') {
            continue;
        }
        let digits: String = s(&c["employees"])
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        let emp: Option<i64> = digits.parse().ok().filter(|n| *n != 0);
        let opt = |v: &Value| if truthy(v) { Some(s(v)) } else { None };
        let name = if c["company"].is_null() {
            s(&c["name"])
        } else {
            s(&c["company"])
        };
        sqlx::query("insert into company_index (domain, name, industry, employees, country, linkedin_url) values ($1,$2,$3,$4,$5,$6) on conflict (domain) do update set name = coalesce(nullif(excluded.name, ''), company_index.name), industry = coalesce(excluded.industry, company_index.industry), employees = coalesce(excluded.employees, company_index.employees), country = coalesce(excluded.country, company_index.country), linkedin_url = coalesce(excluded.linkedin_url, company_index.linkedin_url), seen = company_index.seen + 1, updated_at = now()")
            .bind(&d).bind(name).bind(opt(&c["industry"])).bind(emp.map(|e| e as i32)).bind(opt(&c["country"])).bind(opt(&c["linkedin_url"])).execute(db).await?;
    }
    Ok(())
}
struct Where {
    sql: String,
    args: Vec<Value>,
    usable: bool,
}
fn index_where(f: &Value) -> Where {
    let mut args: Vec<Value> = vec![];
    let mut w: Vec<String> = vec!["true".into()];
    let mut a = |v: Value| {
        args.push(v);
        format!("${}", args.len())
    };
    let inds = list(&f["industries"]);
    if !inds.is_empty() {
        w.push(format!(
            "({})",
            inds.iter()
                .map(|i| format!("industry ilike {}", a(json!(format!("%{i}%")))))
                .collect::<Vec<_>>()
                .join(" or ")
        ));
    }
    if f.get("size_min").is_some() {
        w.push(format!("employees >= {}", a(jnum(num(&f["size_min"])))));
    }
    if f.get("size_max").is_some() && num(&f["size_max"]) < 100000. {
        w.push(format!("employees <= {}", a(jnum(num(&f["size_max"])))));
    }
    let bands: Vec<(f64, f64)> = list(&f["size_bands"]).iter().map(|b| band(b)).collect();
    if !bands.is_empty() {
        w.push(format!(
            "({})",
            bands
                .iter()
                .map(|(lo, hi)| format!("employees between {} and {}", a(jnum(*lo)), a(jnum(*hi))))
                .collect::<Vec<_>>()
                .join(" or ")
        ));
    }
    let locs = list(&f["locations"]);
    if !locs.is_empty() {
        w.push(format!(
            "({})",
            locs.iter()
                .map(|l| format!(
                    "country ilike {}",
                    a(json!(if l.chars().count() == 2 {
                        l.clone()
                    } else {
                        format!("%{l}%")
                    }))
                ))
                .collect::<Vec<_>>()
                .join(" or ")
        ));
    }
    let kws = list(&f["keywords"]);
    if !kws.is_empty() {
        w.push(format!(
            "({})",
            kws.iter()
                .map(|k| {
                    let p = a(json!(format!("%{k}%")));
                    let q2 = a(json!(format!("%{k}%")));
                    format!("(name ilike {p} or industry ilike {q2})")
                })
                .collect::<Vec<_>>()
                .join(" or ")
        ));
    }
    let mut no_bands = f.clone();
    no_bands["size_bands"] = json!([]);
    let strict = trim(&s(&f["describe"])).is_empty()
        && list(&f["technologies"]).is_empty()
        && list(&f["funding"]).is_empty()
        && !truthy(&f["founded_after"])
        && more_words(&no_bands).is_empty();
    let n = w.len();
    Where {
        sql: w.join(" and "),
        args,
        usable: strict && n > 1,
    }
}
async fn index_rows(db: &PgPool, w: &Where, select: &str, tail: &str) -> Result<Vec<Value>> {
    let sql = format!("select {select} from company_index where {} {tail}", w.sql);
    // Every argument goes in as text or a number; Postgres casts it for the comparison.
    let mut q = sqlx::query_scalar::<_, Value>(&sql);
    for a in &w.args {
        q = match a {
            Value::Number(n) => q.bind(n.as_f64().unwrap_or(0.)),
            v => q.bind(s(v)),
        };
    }
    Ok(q.fetch_all(db).await?)
}

fn op_for(f: &Value) -> &'static str {
    if f["kind"] == "people" {
        "people.find"
    } else {
        "companies.find"
    }
}
fn is_linked(f: &Value) -> bool {
    f["kind"] == "people" && (truthy(&f["at_table"]) || list(&f["domains"]).len() > 1)
}

/// Node `count`.
pub async fn count(
    db: &PgPool,
    data: Option<&Providers>,
    ws: &str,
    f: &Value,
    quick: bool,
) -> Result<Value> {
    if is_linked(f) {
        return count_at(db, data, ws, f, quick).await;
    }
    let mut out: Vec<(String, f64)> = vec![];
    let mut preview: Vec<Value> = vec![];
    if f["kind"] == "companies" {
        let w = index_where(f);
        if w.usable {
            let n = index_rows(db, &w, "to_jsonb(count(*))", "")
                .await?
                .first()
                .map_or(0., num);
            out.push(("Our company index".into(), n));
            preview = index_rows(db, &w, "jsonb_build_object('company', name, 'domain', domain, 'industry', industry, 'employees', employees, 'country', country)", "order by seen desc, updated_at desc limit 25")
                .await?
                .into_iter()
                .filter(|r| !left_out(f, r))
                .collect();
        }
    }
    if !quick {
        let mut input = json!({ "q": describe(f), "count_only": true, "limit": 1 });
        if f["kind"] == "people"
            && let Some(d) = list(&f["domains"]).first()
        {
            input["domain"] = json!(d);
        }
        let r = call(db, data, ws, op_for(f), &input, "_count").await?;
        let n = if r.kind == "hit" {
            num(r.data.as_ref().map_or(&Value::Null, |d| &d["count"]))
        } else {
            0.
        };
        out.push(("Search".into(), if n.is_nan() { 0. } else { n }));
    }
    let about = out.iter().map(|o| o.1).fold(0., f64::max);
    Ok(
        json!({ "about": jnum(about), "by": out.iter().map(|(s, n)| json!({ "source": s, "n": jnum(*n) })).collect::<Vec<_>>(), "description": describe(f), "preview": preview, "quick": quick }),
    )
}

fn key_of(f: &Value, r: &Value) -> String {
    if f["kind"] == "people" {
        let k = if r["linkedin"].is_null() {
            format!("{}|{}", t(&r["full_name"]), t(&r["domain"]))
        } else {
            t(&r["linkedin"])
        };
        k.to_lowercase()
    } else {
        host_of(&r["domain"])
    }
}
struct Taker<'a> {
    f: &'a Value,
    want: usize,
    per: usize,
    seen: std::collections::HashSet<String>,
    at_co: std::collections::HashMap<String, usize>,
    rows: Vec<Value>,
}
impl Taker<'_> {
    fn take(&mut self, items: &[Value], from: &str, held: usize) -> usize {
        let mut fresh = 0;
        for r in items {
            let k = key_of(self.f, r);
            if k.is_empty()
                || self.seen.contains(&k)
                || self.rows.len() + held >= self.want
                || left_out(self.f, r)
            {
                continue;
            }
            if self.per > 0 {
                let h = host_of(&r["domain"]);
                let co = if h.is_empty() {
                    s(&r["company"]).to_lowercase()
                } else {
                    h
                };
                let n = self.at_co.get(&co).copied().unwrap_or(0);
                if !co.is_empty() && n >= self.per {
                    continue;
                }
                self.at_co.insert(co, n + 1);
            }
            self.seen.insert(k);
            let mut x = r.clone();
            x["found_in"] = json!(from);
            self.rows.push(x);
            fresh += 1;
        }
        fresh
    }
}

/// Into the table you're in, or a new one. An untitled table takes the search's name.
async fn table_for(
    db: &PgPool,
    ws: &str,
    f: &Value,
    name: Option<&str>,
    into: Option<&str>,
) -> Result<String> {
    let typed = trim(name.unwrap_or("")).to_string();
    let title = if typed.is_empty() {
        format!(
            "{} · {}",
            if f["kind"] == "people" {
                "People"
            } else {
                "Companies"
            },
            cut(&describe(f), 60)
        )
    } else {
        typed
    };
    let Some(into) = into.filter(|i| !i.is_empty()) else {
        return Ok(gtm_engine::tables::create_table(
            db,
            ws,
            &title,
            if f["kind"] == "people" {
                "person"
            } else {
                "company"
            },
        )
        .await?
        .to_string());
    };
    let t: Option<(String, String)> = sqlx::query_as(
        "select id::text, name from tables where id::text = $1 and workspace_id::text = $2",
    )
    .bind(into)
    .bind(ws)
    .fetch_optional(db)
    .await?;
    let Some((id, n)) = t else {
        return say("Unknown table");
    };
    if n == "Untitled table" {
        sqlx::query("update tables set name = $2 where id::text = $1")
            .bind(&id)
            .bind(&title)
            .execute(db)
            .await?;
    }
    Ok(id)
}
async fn merge_brief(db: &PgPool, table: &str, v: Value) -> Result<()> {
    sqlx::query("update tables set brief = coalesce(brief, '{}'::jsonb) || $2 where id::text = $1")
        .bind(table)
        .bind(v)
        .execute(db)
        .await?;
    Ok(())
}
fn search_input(f: &Value, sl: &Value, limit: f64) -> Value {
    let mut input = json!({ "q": describe(sl), "limit": jnum(limit) });
    if f["kind"] == "people"
        && let Some(d) = list(&f["domains"]).first()
    {
        input["domain"] = json!(d);
    }
    input
}

/// Node `importRows`.
pub async fn import_rows(
    db: &PgPool,
    data: Option<&Providers>,
    ws: &str,
    f: &Value,
    limit: f64,
    name: Option<&str>,
    into: Option<&str>,
) -> Result<Value> {
    if is_linked(f) {
        return import_at(db, data, ws, f, limit, name, into).await;
    }
    let want = round(limit).clamp(1., MAX_IMPORT);
    let want = if want.is_nan() { 1. } else { want };
    if want > SYNC_IMPORT {
        let table = table_for(db, ws, f, name, into).await?;
        merge_brief(db, &table, json!({ "search": f, "import": { "want": jnum(want), "got": 0, "status": "running", "started": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true) } })).await?;
        gtm_jobs::route::enqueue_many(
            db,
            vec![
                gtm_jobs::NewJob::new(
                    "find_import",
                    json!({ "ws": ws, "table_id": table, "want": jnum(want) }),
                )
                .key(format!("find_import:{table}"))
                .max_attempts(1),
            ],
        )
        .await?;
        return Ok(json!({ "table_id": table, "added": 0, "importing": jnum(want), "from": [] }));
    }
    let want = want as usize;
    let mut tk = Taker {
        f,
        want,
        per: per_of(f),
        seen: Default::default(),
        at_co: Default::default(),
        rows: vec![],
    };
    if f["kind"] == "companies" {
        let w = index_where(f);
        if w.usable {
            let found = index_rows(db, &w, "jsonb_build_object('company', name, 'domain', domain, 'industry', industry, 'employees', employees, 'country', country)", &format!("order by seen desc, updated_at desc limit {want}")).await?;
            tk.take(&found, "Our index", 0);
        }
    }
    let mut slices: Vec<Value> = vec![f.clone()];
    if want > 200 && trim(&s(&f["describe"])).is_empty() {
        let bands_all: [(f64, f64); 7] = [
            (1., 10.),
            (11., 50.),
            (51., 200.),
            (201., 500.),
            (501., 1000.),
            (1001., 5000.),
            (5001., 100000.),
        ];
        let lo = if f["size_min"].is_null() {
            1.
        } else {
            num(&f["size_min"])
        };
        let hi = if f["size_max"].is_null() {
            100000.
        } else {
            num(&f["size_max"])
        };
        let bands: Vec<(f64, f64)> = bands_all
            .iter()
            .filter(|(a, b)| *b >= lo && *a <= hi)
            .map(|(a, b)| (a.max(lo), b.min(hi)))
            .collect();
        let locs = list(&f["locations"]);
        let places: Vec<Vec<String>> = if locs.len() > 1 {
            locs.iter().map(|l| vec![l.clone()]).collect()
        } else {
            vec![locs]
        };
        let ii = list(&f["industries"]);
        let inds: Vec<Vec<String>> = if ii.len() > 1 {
            ii.iter().map(|i| vec![i.clone()]).collect()
        } else {
            vec![ii]
        };
        for (a, b) in &bands {
            for l in &places {
                for i in &inds {
                    let mut sl = f.clone();
                    sl["size_min"] = jnum(*a);
                    sl["size_max"] = jnum(*b);
                    sl["locations"] = json!(l);
                    sl["industries"] = json!(i);
                    slices.push(sl);
                }
            }
        }
    }
    for sl in &slices {
        if tk.rows.len() >= want {
            break;
        }
        let mut served: Option<String> = None;
        for pass in 0..2 {
            if tk.rows.len() >= want {
                break;
            }
            let mut input = search_input(f, sl, ((want - tk.rows.len() + 10) as f64).min(100.));
            if pass == 1
                && let Some(sv) = &served
            {
                input["exclude"] = json!(sv);
            }
            let r = call(db, data, ws, op_for(f), &input, &format!("_find:{pass}")).await?;
            if let Some(p) = r.provider.clone() {
                served = Some(p);
            }
            if r.kind == "hit" {
                let rows = r
                    .data
                    .as_ref()
                    .and_then(|d| d["rows"].as_array().cloned())
                    .unwrap_or_default();
                tk.take(&rows, "Search", 0);
            }
        }
    }
    if f["kind"] == "companies" {
        index_companies(db, &tk.rows).await?;
    }
    let table = table_for(db, ws, f, name, into).await?;
    merge_brief(db, &table, json!({ "search": f })).await?;
    if !tk.rows.is_empty() {
        gtm_engine::tables::add_rows(db, &table, &tk.rows, "search").await?;
    }
    let mut from: Vec<String> = vec![];
    for r in &tk.rows {
        let x = s(&r["found_in"]);
        if !from.contains(&x) {
            from.push(x);
        }
    }
    Ok(json!({ "table_id": table, "added": tk.rows.len(), "from": from }))
}

// ---- Big imports ----------------------------------------------------------------
const SPLIT_COUNTRIES: &[&str] = &[
    "United States",
    "United Kingdom",
    "Canada",
    "Germany",
    "France",
    "Netherlands",
    "Spain",
    "Italy",
    "Ireland",
    "Sweden",
    "Denmark",
    "Norway",
    "Finland",
    "Switzerland",
    "Austria",
    "Belgium",
    "Poland",
    "Portugal",
    "Israel",
    "United Arab Emirates",
    "India",
    "Singapore",
    "Australia",
    "New Zealand",
    "Japan",
    "Brazil",
    "Mexico",
    "South Africa",
];
const SPLIT_INDUSTRIES: &[&str] = &[
    "Software",
    "Information Technology",
    "Professional and Business Services",
    "Marketing & Advertising",
    "Finance and Banking",
    "Health and Pharmaceuticals",
    "Manufacturing",
    "Retail",
    "Education",
    "Real Estate",
    "Construction",
    "Transportation and Logistics",
    "Legal services",
    "Insurance",
    "Telecommunications",
    "Media and Publishing",
    "Hospitality",
    "Energy and Utilities",
    "Automotive",
    "Non-profit",
    "Government",
    "Agriculture",
    "Wholesale",
    "Creative Arts and Entertainment",
];
const SPLIT_SENIORITY: &[&str] = &[
    "Founder", "C-level", "VP", "Head of", "Director", "Manager", "Senior", "Entry",
];
/// One search gives 100 at most: a bigger one goes through these narrower ones too (the search itself first).
pub fn slices_of(f: &Value) -> Vec<Value> {
    let mut out = vec![f.clone()];
    if !trim(&s(&f["describe"])).is_empty() {
        return out;
    }
    let bands_all: [(f64, f64); 7] = [
        (1., 10.),
        (11., 50.),
        (51., 200.),
        (201., 500.),
        (501., 1000.),
        (1001., 5000.),
        (5001., 100000.),
    ];
    let lo = if f["size_min"].is_null() {
        1.
    } else {
        num(&f["size_min"])
    };
    let hi = if f["size_max"].is_null() {
        100000.
    } else {
        num(&f["size_max"])
    };
    let bands: Vec<(f64, f64)> = bands_all
        .iter()
        .filter(|(a, b)| *b >= lo && *a <= hi)
        .map(|(a, b)| (a.max(lo), b.min(hi)))
        .collect();
    let each = |picked: Vec<String>, all: &[&str]| -> Vec<Vec<String>> {
        if picked.len() > 1 {
            picked.into_iter().map(|x| vec![x]).collect()
        } else if !picked.is_empty() {
            vec![picked]
        } else {
            all.iter().map(|x| vec![x.to_string()]).collect()
        }
    };
    let places = each(list(&f["locations"]), SPLIT_COUNTRIES);
    let inds = each(list(&f["industries"]), SPLIT_INDUSTRIES);
    let levels: Vec<Vec<String>> = if f["kind"] == "people" {
        each(list(&f["seniority"]), SPLIT_SENIORITY)
    } else {
        vec![vec![]]
    };
    for i in &inds {
        for l in &places {
            for (a, b) in &bands {
                for lv in &levels {
                    let mut sl = f.clone();
                    sl["size_min"] = jnum(*a);
                    sl["size_max"] = jnum(*b);
                    sl["locations"] = json!(l);
                    sl["industries"] = json!(i);
                    if f["kind"] == "people" {
                        sl["seniority"] = json!(lv);
                    }
                    out.push(sl);
                }
            }
        }
    }
    out
}
fn stops(msg: &str) -> bool {
    regex::Regex::new("(?i)credits|wallet|limit reached|paused")
        .expect("re")
        .is_match(msg)
}
async fn flush_rows(
    db: &PgPool,
    table: &str,
    f: &Value,
    rows: Vec<Value>,
    got: usize,
    want: usize,
) -> Result<usize> {
    if rows.is_empty() {
        return Ok(0);
    }
    let out: Vec<Value> = rows.into_iter().take(want.saturating_sub(got)).collect();
    if f["kind"] == "companies" {
        index_companies(db, &out).await?;
    }
    let n = gtm_engine::tables::add_rows(db, table, &out, "search").await?;
    sqlx::query("update tables set brief = jsonb_set(coalesce(brief, '{}'::jsonb), '{import}', coalesce(brief->'import', '{}'::jsonb) || $2::jsonb) where id::text = $1")
        .bind(table)
        .bind(json!({ "got": got + n }))
        .execute(db)
        .await?;
    Ok(n)
}
/// The `find_import` task: a big import, saved every 500 rows with progress on the table (`brief.import`).
pub async fn big_import(
    db: &PgPool,
    data: Option<&Providers>,
    ws: &str,
    table: &str,
    want: usize,
) -> Result<()> {
    let brief: Option<Option<Value>> = sqlx::query_scalar(
        "select brief from tables where id::text = $1 and workspace_id::text = $2",
    )
    .bind(table)
    .bind(ws)
    .fetch_optional(db)
    .await?;
    let Some(brief) = brief.flatten() else {
        return Ok(());
    };
    let f = brief["search"].clone();
    if f.is_null() {
        return Ok(());
    }
    let progress = |x: Value| async move {
        sqlx::query("update tables set brief = jsonb_set(coalesce(brief, '{}'::jsonb), '{import}', coalesce(brief->'import', '{}'::jsonb) || $2::jsonb) where id::text = $1").bind(table).bind(x).execute(db).await
    };
    let mut tk = Taker {
        f: &f,
        want,
        per: per_of(&f),
        seen: Default::default(),
        at_co: Default::default(),
        rows: vec![],
    };
    let mut got = 0usize;
    let mut asked = 0usize;
    let mut dry = 0usize;
    let run = async {
        if f["kind"] == "companies" {
            let w = index_where(&f);
            if w.usable {
                let found = index_rows(db, &w, "jsonb_build_object('company', name, 'domain', domain, 'industry', industry, 'employees', employees, 'country', country)", &format!("order by seen desc, updated_at desc limit {want}")).await?;
                tk.take(&found, "Our index", got);
            }
        }
        got += flush_rows(db, table, &f, std::mem::take(&mut tk.rows), got, want).await?;
        let slices = slices_of(&f);
        let mut it = slices.iter();
        while got + tk.rows.len() < want && dry < 60 {
            let batch: Vec<&Value> = it.by_ref().take(4).collect();
            if batch.is_empty() {
                break;
            }
            let mut fresh = 0;
            for sl in &batch {
                asked += 1;
                let r = call(
                    db,
                    data,
                    ws,
                    op_for(&f),
                    &json!({ "q": describe(sl), "limit": 100 }),
                    "_find:big",
                )
                .await?;
                if r.kind == "error" && stops(r.message.as_deref().unwrap_or("")) {
                    return say(r.message.unwrap_or_default());
                }
                if r.kind == "hit" {
                    let rows = r
                        .data
                        .as_ref()
                        .and_then(|d| d["rows"].as_array().cloned())
                        .unwrap_or_default();
                    fresh += tk.take(&rows, "Search", got);
                }
            }
            dry = if fresh > 0 { 0 } else { dry + batch.len() };
            if tk.rows.len() >= 500 {
                got += flush_rows(db, table, &f, std::mem::take(&mut tk.rows), got, want).await?;
            }
            let st: Option<Option<String>> = sqlx::query_scalar(
                "select brief->'import'->>'status' from tables where id::text = $1",
            )
            .bind(table)
            .fetch_optional(db)
            .await?;
            if st.flatten().as_deref() == Some("stopped") {
                break;
            }
        }
        got += flush_rows(db, table, &f, std::mem::take(&mut tk.rows), got, want).await?;
        Ok::<(), super::Error>(())
    };
    match run.await {
        Ok(()) => {
            progress(json!({ "status": "done", "got": got, "asked": asked, "finished": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true) })).await?;
        }
        Err(e) => {
            progress(json!({ "status": "error", "got": got, "error": cut(&e.to_string(), 200) }))
                .await?;
        }
    }
    Ok(())
}

/// Leave out everyone already in one of your tables (its domain, LinkedIn or email columns).
pub async fn list_from_table(db: &PgPool, ws: &str, table: &str) -> Result<Vec<String>> {
    let ok: Option<i32> =
        sqlx::query_scalar("select 1 from tables where id::text = $1 and workspace_id::text = $2")
            .bind(table)
            .bind(ws)
            .fetch_optional(db)
            .await?;
    if ok.is_none() {
        return say("Unknown table");
    }
    let rows: Vec<Option<String>> = sqlx::query_scalar("select distinct lower(trim(c.value->>'display')) from cells c join columns col on col.id = c.column_id where c.table_id::text = $1 and c.status = 'done' and (col.key ~ '(domain|website|linkedin|email)') limit 50000")
        .bind(table).fetch_all(db).await?;
    Ok(rows
        .into_iter()
        .flatten()
        .filter(|v| v.contains('.') || v.contains('@'))
        .collect())
}

/// A look at the first few matches before importing.
pub async fn preview_rows(
    db: &PgPool,
    data: Option<&Providers>,
    ws: &str,
    f: &Value,
    n: usize,
) -> Result<Value> {
    if is_linked(f) {
        return preview_at(db, data, ws, f, n).await;
    }
    let input = search_input(f, f, (n as f64).clamp(1., 25.));
    let r = call(db, data, ws, op_for(f), &input, "_preview").await?;
    if r.kind == "error" {
        return say(r.message.unwrap_or_else(|| "The search failed".into()));
    }
    let rows: Vec<Value> = if r.kind == "hit" {
        r.data
            .as_ref()
            .and_then(|d| d["rows"].as_array().cloned())
            .unwrap_or_default()
    } else {
        vec![]
    };
    let rows: Vec<Value> = rows.into_iter().filter(|x| !left_out(f, x)).collect();
    Ok(per_company(f, &rows, n))
}

// ---- Find people at the companies of a table (find-linked.ts) -------------------------------------------------------------
struct Co {
    row_id: String,
    domain: String,
    company: String,
}
const SOURCE_COL: &str = "Company (source row)";

/// A table's companies (rows with a domain), in the table's order. Also the table (`{ id, name, entity_type, brief }`).
async fn companies_of(
    db: &PgPool,
    ws: &str,
    table: &str,
    row_ids: Option<&[String]>,
) -> Result<(Value, Vec<Co>)> {
    let t: Option<Value> = sqlx::query_scalar("select jsonb_build_object('id', id, 'name', name, 'entity_type', entity_type, 'brief', brief) from tables where id::text = $1 and workspace_id::text = $2").bind(table).bind(ws).fetch_optional(db).await?;
    let Some(t) = t else {
        return say("Unknown table");
    };
    let pick = |keys: &[&str]| {
        let arr = keys.join(",");
        format!(
            "(select c.value->>'display' from cells c join columns col on col.id = c.column_id where c.row_id = r.id and c.status = 'done' and col.key = any('{{{arr}}}'::text[]) and coalesce(c.value->>'display', '') <> '' order by array_position('{{{arr}}}'::text[], col.key) limit 1)"
        )
    };
    let sql = format!(
        "select r.id::text, coalesce({}, r.data->>'domain'), coalesce({}, r.data->>'company', r.data->>'name') from rows r where r.table_id::text = $1 and r.archived_at is null and ($2::text[] is null or r.id::text = any($2)) order by r.position",
        pick(&["domain", "company_domain", "website"]),
        pick(&["company", "company_name", "name", "account"])
    );
    let rows: Vec<(String, Option<String>, Option<String>)> = sqlx::query_as(&sql)
        .bind(table)
        .bind(row_ids)
        .fetch_all(db)
        .await?;
    let mut seen: Vec<String> = vec![];
    let mut out = vec![];
    for (id, d, c) in rows {
        let domain = host_of(&json!(d));
        if !domain.contains('.') || seen.contains(&domain) {
            continue;
        }
        seen.push(domain.clone());
        out.push(Co {
            row_id: id,
            domain,
            company: trim(c.as_deref().unwrap_or("")).to_string(),
        });
    }
    Ok((t, out))
}
async fn companies_for(db: &PgPool, ws: &str, f: &Value) -> Result<(Value, Vec<Co>)> {
    if truthy(&f["at_table"]) {
        return companies_of(db, ws, &js::string(&f["at_table"]), None).await;
    }
    let mut ds: Vec<String> = vec![];
    let mut seen = std::collections::HashSet::new();
    for d in f["domains"].as_array().into_iter().flatten() {
        let h = host_of(d);
        if h.contains('.') && seen.insert(h.clone()) {
            ds.push(h);
        }
    }
    Ok((
        Value::Null,
        ds.into_iter()
            .map(|d| Co {
                row_id: String::new(),
                domain: d,
                company: String::new(),
            })
            .collect(),
    ))
}

/// What the People page needs to know about the table it was opened from.
pub async fn table_info(db: &PgPool, ws: &str, table: &str) -> Result<Value> {
    let (t, companies) = companies_of(db, ws, table, None).await?;
    let keys: Vec<String> = super::tbl::cols(db, table)
        .await?
        .into_iter()
        .map(|c| c.key)
        .collect();
    let people =
        t["entity_type"] == "person" || keys.iter().any(|k| k == "full_name" || k == "first_name");
    Ok(
        json!({ "id": t["id"], "name": t["name"], "companies": companies.len(), "linked": !people && !companies.is_empty() }),
    )
}

fn base(f: &Value) -> Value {
    let mut b = f.clone();
    if let Some(o) = b.as_object_mut() {
        o.remove("at_table");
    }
    b["domains"] = json!([]);
    b
}
fn who(f: &Value) -> String {
    let d = describe(&base(f));
    let d = trim(d.strip_suffix(" at companies").unwrap_or(&d)).to_string();
    if d == "people" {
        "People".into()
    } else {
        super::tbl::upper_first(&d)
    }
}
async fn find_at(
    db: &PgPool,
    data: Option<&Providers>,
    ws: &str,
    f: &Value,
    domain: &str,
    limit: f64,
    key: &str,
) -> Result<gtm_engine::OpResult> {
    call(
        db,
        data,
        ws,
        "people.find",
        &json!({ "q": describe(&base(f)), "domain": domain, "limit": jnum(limit.clamp(1., 100.)) }),
        key,
    )
    .await
}

pub async fn count_at(
    db: &PgPool,
    data: Option<&Providers>,
    ws: &str,
    f: &Value,
    quick: bool,
) -> Result<Value> {
    let (t, companies) = companies_for(db, ws, f).await?;
    if companies.is_empty() {
        return say(if t.is_null() {
            "Add a company domain".into()
        } else {
            format!("No companies with a domain in “{}”", s(&t["name"]))
        });
    }
    let sample = &companies[..companies.len().min(if quick { 1 } else { 25 })];
    let mut n = 0.;
    for c in sample {
        let r = call(
            db,
            data,
            ws,
            "people.find",
            &json!({ "q": describe(&base(f)), "domain": c.domain, "count_only": true, "limit": 1 }),
            "_count",
        )
        .await?;
        if r.kind == "hit" {
            let x = num(r.data.as_ref().map_or(&Value::Null, |d| &d["count"]));
            n += if x.is_nan() { 0. } else { x };
        }
    }
    let about = if !quick && sample.len() < companies.len() {
        round(n * companies.len() as f64 / sample.len() as f64)
    } else {
        n
    };
    let description = if t.is_null() {
        let first: Vec<String> = companies.iter().take(3).map(|c| c.domain.clone()).collect();
        format!(
            "{} at {}{}",
            who(f),
            first.join(", "),
            if companies.len() > 3 {
                format!(" and {} more", companies.len() - 3)
            } else {
                String::new()
            }
        )
    } else {
        format!("{} at the companies in “{}”", who(f), s(&t["name"]))
    };
    Ok(
        json!({ "about": jnum(about), "by": [{ "source": "Search", "n": jnum(about) }], "description": description, "preview": [], "quick": quick, "companies": companies.len() }),
    )
}

pub async fn preview_at(
    db: &PgPool,
    data: Option<&Providers>,
    ws: &str,
    f: &Value,
    n: usize,
) -> Result<Value> {
    let (_, companies) = companies_for(db, ws, f).await?;
    let mut page: Vec<Value> = vec![];
    for c in companies.iter().take(10) {
        if page.len() >= n * 2 {
            break;
        }
        let r = find_at(db, data, ws, f, &c.domain, n as f64, "_preview").await?;
        if r.kind == "error" {
            return say(r.message.unwrap_or_else(|| "The search failed".into()));
        }
        if r.kind == "hit" {
            for x in r
                .data
                .as_ref()
                .and_then(|d| d["rows"].as_array().cloned())
                .unwrap_or_default()
            {
                if left_out(f, &x) {
                    continue;
                }
                let mut x = x;
                if !c.company.is_empty() {
                    x["company"] = json!(c.company);
                }
                x["domain"] = json!(c.domain);
                page.push(x);
            }
        }
    }
    Ok(per_company(f, &page, n))
}

#[allow(clippy::too_many_arguments)]
async fn fill(
    db: &PgPool,
    data: Option<&Providers>,
    ws: &str,
    f: &Value,
    parent: Option<&str>,
    child: &str,
    companies: &[Co],
    want: usize,
) -> Result<usize> {
    let per = if num(&f["per_company"]) > 0. {
        round(num(&f["per_company"])).min(100.) as usize
    } else {
        0
    };
    let have: Vec<Option<String>> =
        sqlx::query_scalar("select lower(data->>'linkedin') from rows where table_id::text = $1")
            .bind(child)
            .fetch_all(db)
            .await?;
    let mut seen: std::collections::HashSet<String> = have
        .into_iter()
        .flatten()
        .filter(|x| !x.is_empty())
        .collect();
    let mut counts: Vec<(String, usize)> = vec![];
    let mut added = 0;
    for c in companies {
        if added >= want {
            break;
        }
        let cap = if per > 0 { per } else { 100 };
        let r = find_at(
            db,
            data,
            ws,
            f,
            &c.domain,
            cap.min(want - added) as f64,
            "_find:linked",
        )
        .await?;
        let people: Vec<Value> = if r.kind == "hit" {
            r.data
                .as_ref()
                .and_then(|d| d["rows"].as_array().cloned())
                .unwrap_or_default()
        } else {
            vec![]
        };
        let people: Vec<Value> = people
            .into_iter()
            .filter(|x| !left_out(f, x))
            .take(cap)
            .collect();
        let mut fresh = vec![];
        for p in people {
            let k = if p["linkedin"].is_null() {
                format!("{}|{}", t(&p["full_name"]), c.domain)
            } else {
                t(&p["linkedin"])
            }
            .to_lowercase();
            if seen.contains(&k) {
                continue;
            }
            seen.insert(k);
            fresh.push(p);
        }
        fresh.truncate(want - added);
        if !fresh.is_empty() {
            let rows: Vec<Value> = fresh
                .iter()
                .map(|p| {
                    let company = if !c.company.is_empty() { c.company.clone() } else if truthy(&p["company"]) { s(&p["company"]) } else { c.domain.clone() };
                    let or = |a: &Value, b: &Value| if !a.is_null() { a.clone() } else if !b.is_null() { b.clone() } else { json!("") };
                    let mut o = json!({ "full_name": or(&p["full_name"], &p["name"]), "title": or(&p["title"], &Value::Null), "company": company, "domain": c.domain, "linkedin": or(&p["linkedin"], &p["linkedin_url"]) });
                    if truthy(&p["location"]) {
                        o["location"] = p["location"].clone();
                    }
                    if let Some(pid) = parent {
                        o[SOURCE_COL] = json!(company);
                        let mut src = p.clone();
                        src["company"] = json!(company);
                        src["domain"] = json!(c.domain);
                        src["parent_table"] = json!(pid);
                        src["parent_row"] = json!(c.row_id);
                        o["_source"] = src;
                    }
                    o
                })
                .collect();
            gtm_engine::tables::add_rows(db, child, &rows, "find_people").await?;
        }
        match counts.iter_mut().find(|x| x.0 == c.row_id) {
            Some(x) => x.1 += fresh.len(),
            None => counts.push((c.row_id.clone(), fresh.len())),
        }
        added += fresh.len();
    }
    if let Some(pid) = parent {
        let with: Vec<&Co> = companies
            .iter()
            .filter(|c| counts.iter().any(|x| x.0 == c.row_id))
            .collect();
        write_counts(db, pid, child, &with, !counts.is_empty()).await?;
    }
    Ok(added)
}

/// The company table's "People search" column for this people table (made once), and each company's count in it.
async fn write_counts(
    db: &PgPool,
    parent: &str,
    child: &str,
    companies: &[&Co],
    any: bool,
) -> Result<()> {
    let cols = super::tbl::cols(db, parent).await?;
    let col = match cols
        .iter()
        .find(|c| truthy(&c.config["people_search"]) && c.config["spawn"]["table_id"] == child)
    {
        Some(c) => c.clone(),
        None => {
            let n = cols
                .iter()
                .filter(|c| truthy(&c.config["people_search"]))
                .count();
            gtm_engine::tables::add_column(
                db,
                parent,
                &gtm_engine::tables::ColumnSpec {
                    key: if n > 0 {
                        format!("people_search_{}", n + 1)
                    } else {
                        "people_search".into()
                    },
                    name: if n > 0 {
                        format!("People search {}", n + 1)
                    } else {
                        "People search".into()
                    },
                    kind: "input".into(),
                    config: json!({ "people_search": true, "spawn": { "table_id": child } }),
                    run_condition: None,
                },
            )
            .await?
        }
    };
    for c in companies {
        let total: i64 = if any {
            sqlx::query_scalar(
                "select count(*) from rows where table_id::text = $1 and data->>'parent_row' = $2",
            )
            .bind(child)
            .bind(&c.row_id)
            .fetch_one(db)
            .await?
        } else {
            0
        };
        let display = if total > 0 {
            format!("{total} {} ↗", if total == 1 { "person" } else { "people" })
        } else {
            "No people found".into()
        };
        sqlx::query("insert into cells (row_id, column_id, table_id, status, value, column_version, payer) values ($1::uuid,$2,$3,'done',$4,$5,'included') on conflict (row_id, column_id) do update set status = 'done', value = excluded.value, updated_at = now()")
            .bind(&c.row_id).bind(col.id).bind(col.table_id).bind(json!({ "display": display, "data": { "count": total, "table_id": child } })).bind(col.version).execute(db).await?;
    }
    Ok(())
}

pub async fn import_at(
    db: &PgPool,
    data: Option<&Providers>,
    ws: &str,
    f: &Value,
    limit: f64,
    name: Option<&str>,
    into: Option<&str>,
) -> Result<Value> {
    let want = round(limit).clamp(1., MAX_IMPORT);
    let want = if want.is_nan() { 1 } else { want as usize };
    if !truthy(&f["at_table"]) {
        let (_, companies) = companies_for(db, ws, f).await?;
        let id = match into.filter(|i| !i.is_empty()) {
            Some(i) => {
                let ok: Option<i32> = sqlx::query_scalar(
                    "select 1 from tables where id::text = $1 and workspace_id::text = $2",
                )
                .bind(i)
                .bind(ws)
                .fetch_optional(db)
                .await?;
                if ok.is_none() {
                    return say("Unknown table");
                }
                i.to_string()
            }
            None => {
                let typed = trim(name.unwrap_or("")).to_string();
                let title = if typed.is_empty() {
                    format!("People · {}", cut(&describe(f), 60))
                } else {
                    typed
                };
                gtm_engine::tables::create_table(db, ws, &title, "person")
                    .await?
                    .to_string()
            }
        };
        merge_brief(db, &id, json!({ "search": f })).await?;
        let added = fill(db, data, ws, f, None, &id, &companies, want).await?;
        return Ok(json!({ "table_id": id, "added": added, "from": ["Search"] }));
    }
    let (t, companies) = companies_of(db, ws, &js::string(&f["at_table"]), None).await?;
    if companies.is_empty() {
        return say(format!("No companies with a domain in “{}”", s(&t["name"])));
    }
    let typed = trim(name.unwrap_or("")).to_string();
    let title = if typed.is_empty() {
        format!("{} · People", s(&t["name"]))
    } else {
        typed
    };
    let child = gtm_engine::tables::create_table(db, ws, &title, "person")
        .await?
        .to_string();
    let keep = base(f);
    let tid = s(&t["id"]);
    merge_brief(db, &child, json!({ "parent_table": tid, "search": f })).await?;
    let mut links = t["brief"]["people_search"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    links.push(json!({ "table_id": child, "filters": keep }));
    merge_brief(db, &tid, json!({ "people_search": links })).await?;
    let added = fill(db, data, ws, f, Some(&tid), &child, &companies, want).await?;
    if added == 0 {
        let all: Vec<&Co> = companies.iter().collect();
        write_counts(db, &tid, &child, &all, false).await?;
    }
    Ok(
        json!({ "table_id": child, "added": added, "from": ["Search"], "parent": { "id": tid, "name": t["name"] } }),
    )
}

/// Companies added to a linked company table while its Auto-run is on: their people join each linked people table.
pub async fn people_for_new_rows(
    db: &PgPool,
    data: Option<&Providers>,
    parent: &str,
    row_ids: &[String],
) -> Result<()> {
    let t: Option<(String, Option<Value>)> =
        sqlx::query_as("select workspace_id::text, brief from tables where id::text = $1")
            .bind(parent)
            .fetch_optional(db)
            .await?;
    let Some((ws, Some(brief))) = t else {
        return Ok(());
    };
    let Some(links) = brief["people_search"]
        .as_array()
        .filter(|_| truthy(&brief["auto_run"]) && !row_ids.is_empty())
    else {
        return Ok(());
    };
    let (_, companies) = companies_of(db, &ws, parent, Some(row_ids)).await?;
    if companies.is_empty() {
        return Ok(());
    }
    for link in links {
        let child = s(&link["table_id"]);
        let ok: Option<i32> = sqlx::query_scalar("select 1 from tables where id::text = $1")
            .bind(&child)
            .fetch_optional(db)
            .await?;
        if ok.is_none() {
            continue;
        }
        let mut f = if link["filters"].is_object() {
            link["filters"].clone()
        } else {
            json!({})
        };
        f["kind"] = json!("people");
        let have = super::tbl::row_count(db, &child).await?;
        let room = MAX_IMPORT as i64 - have;
        if room > 0 {
            fill(
                db,
                data,
                &ws,
                &f,
                Some(parent),
                &child,
                &companies,
                room as usize,
            )
            .await?;
        }
    }
    Ok(())
}
#[allow(dead_code)]
fn _m(_: Map<String, Value>) {}

#[cfg(test)]
mod said_once {
    use super::describe;
    use serde_json::json;

    #[test]
    fn a_title_already_says_its_level_and_team() {
        let mut f = json!({ "kind": "people", "titles": ["Head of Legal"], "seniority": ["Head of"], "departments": ["Legal"], "locations": ["US"] });
        let d = describe(&f);
        assert_eq!(d.matches("Legal").count(), 1, "{d}");
        assert_eq!(d.matches("Head of").count(), 1, "{d}");
        // One the titles don't say stays.
        f["departments"] = json!(["Finance"]);
        assert!(describe(&f).contains("in Finance"));
    }
}
