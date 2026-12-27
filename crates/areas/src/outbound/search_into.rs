//! Find companies into a table (the app's `searchIntoTable`, pipeline/engine/runs.ts, 2 Dec list-quality fixes): with
//! hiring roles the list starts from live job posts for those roles (each row shows the post and its date), else one
//! company search; one row per company; size, industry and country filled from company details (cached a month);
//! companies plainly outside the brief's size or countries left out; our company index and Accounts filled as rows
//! come in. Used by the search_companies tool and plays whose source is a search.
use gtm_engine::data::{CallOptions, call_operation};
use gtm_engine::registry::get_operation;
use gtm_engine::{Error, Result};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

fn st(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => crate::toolkit::js::string(other),
    }
}
fn empty(v: &Value) -> bool {
    v.is_null() || v.as_str() == Some("")
}

/// "posted Dec 5" (UTC), or the text as given when it isn't a date.
fn posted(d: &str) -> String {
    let t = chrono::DateTime::parse_from_rfc3339(d)
        .map(|t| t.with_timezone(&chrono::Utc))
        .ok()
        .or_else(|| {
            chrono::NaiveDate::parse_from_str(d.get(..10).unwrap_or(d), "%Y-%m-%d")
                .ok()
                .filter(|_| d.len() == 10)
                .map(|x| x.and_hms_opt(0, 0, 0).expect("midnight").and_utc())
        });
    match t {
        Some(t) => format!("posted {}", t.format("%b %-d")),
        None => d.to_owned(),
    }
}

/// Is a company's country one the brief asks for?
fn in_country(want: &[String], c: &str) -> bool {
    if want.is_empty() || c.is_empty() {
        return true;
    }
    let cl = c.to_lowercase();
    let there = gtm_core::countries::codes(c);
    want.iter().any(|w| {
        gtm_core::countries::codes(w).is_some_and(|w| {
            w.is_empty()
                || there
                    .as_ref()
                    .is_some_and(|t| t.iter().any(|t| w.contains(t)))
        }) || cl.contains(w.as_str())
            || (w == "us" && cl.contains("united states"))
            || ((w.contains("united states") || w.contains("usa"))
                && ["us", "usa", "united states"].contains(&cl.as_str()))
    })
}

/// Does a company's size fit the brief's range? A band ("51-200") overlaps it; a single number is compared as is.
/// Size still unknown: kept only when the brief doesn't ask for a size.
fn size_ok(i: &Value, min: f64, max: f64) -> bool {
    let band = regex::Regex::new(r"(\d+)\s*(?:-|to)\s*(\d+)").expect("re");
    let range = st(&i["employee_range"]).replace(',', "");
    let e = match &i["employees"] {
        Value::Null => None,
        v => Some(crate::toolkit::js::to_number(v)).filter(|x| !x.is_nan()),
    };
    let (lo, hi) = match band.captures(&range) {
        Some(c) => (c[1].parse::<f64>().ok(), c[2].parse::<f64>().ok()),
        None => (e, e),
    };
    match (lo, hi) {
        (Some(lo), Some(hi)) => (min == 0. || hi >= min) && (max == 0. || lo <= max),
        _ => min == 0. && max == 0.,
    }
}

fn num(v: &Value) -> f64 {
    let n = crate::toolkit::js::to_number(v);
    if n.is_nan() { 0. } else { n }
}

/// A search gives 100 companies at a time.
const PAGE: i64 = 100;
/// How many of those a list may read, at most: twice the companies asked for, since some turn out not to fit. The price
/// shown (`plays::price`) counts the same pages, so a list never costs more than was agreed.
pub(crate) fn pages(limit: i64) -> i64 {
    if limit <= PAGE {
        return 1;
    }
    (limit * 2 + PAGE - 1) / PAGE
}
/// The countries a job post search is made in, one search each (the search takes one country at a time): every country
/// asked for, a region ("EU") as its countries, `None` for anywhere. A place that can't be read asks before anything
/// is searched or paid for.
pub fn hiring_countries(countries: &[String]) -> std::result::Result<Vec<Option<String>>, String> {
    let mut out: Vec<Option<String>> = vec![];
    for c in countries.iter().filter(|c| !c.trim().is_empty()) {
        let isos = gtm_engine::live::place_isos(c)?;
        if isos.is_empty() {
            return Ok(vec![None]);
        }
        for i in isos.into_iter().map(Some) {
            if !out.contains(&i) {
                out.push(i);
            }
        }
    }
    if out.is_empty() {
        out.push(None);
    }
    Ok(out)
}
/// How many paid job post searches these roles and countries take (what a plan's price counts).
pub fn hiring_searches(roles: usize, countries: &Value) -> usize {
    let cs: Vec<String> = countries.as_array().into_iter().flatten().map(st).collect();
    roles * hiring_countries(&cs).map_or(1, |c| c.len())
}

pub async fn search_into_table(
    db: &PgPool,
    table: &str,
    filters: &Value,
    limit: Option<u64>,
) -> Result<Value> {
    let tid = Uuid::parse_str(table).map_err(|_| Error::Message("No such table".into()))?;
    let ws: Uuid = sqlx::query_scalar("select workspace_id from tables where id = $1")
        .bind(tid)
        .fetch_one(db)
        .await?;
    let now = chrono::Utc::now();
    let limit = limit.unwrap_or(25) as i64;
    let countries: Vec<String> = filters["countries"]
        .as_array()
        .into_iter()
        .flatten()
        .map(st)
        .collect();
    let roles: Vec<String> = filters["hiring_roles"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| st(r).trim().to_owned())
        .filter(|r| !r.is_empty())
        .take(4)
        .collect();
    let opts = |key: &str| {
        let mut o = CallOptions::new(ws);
        o.column_key = Some(key.into());
        o
    };
    let mut items: Vec<Value> = vec![];
    let mut short = false;
    // Searches that failed while others worked: said with the result.
    let mut not_searched: Vec<String> = vec![];
    if !roles.is_empty() {
        let op = get_operation("companies.hiring")?;
        let places = hiring_countries(&countries).map_err(Error::Message)?;
        // Posts are paid for one by one: the countries share the number asked for.
        let most = op.most("limit").unwrap_or(200.) as u64;
        let each = ((limit * 2) as u64)
            .div_ceil(places.len() as u64)
            .clamp(1, most);
        // One search failing doesn't throw away the others (a timeout re-ran, and re-paid, the whole search).
        let mut why = String::new();
        for role in &roles {
            let mut found: Vec<std::vec::IntoIter<Value>> = vec![];
            for place in &places {
                // No country: left out (the app's `undefined`), never null.
                let mut input = json!({ "role": role, "days": 30, "limit": each });
                if let Some(c) = place {
                    input["country"] = json!(c);
                }
                let r = call_operation(db, &op, &input, &opts("_search"), now).await?;
                if r.kind == "error" {
                    why = r.message.clone().unwrap_or_default();
                    let at = place.as_deref().map_or(String::new(), |c| {
                        format!(" in {}", gtm_core::countries::full_name(c))
                    });
                    not_searched.push(format!("{role}{at}: {why}"));
                    continue;
                }
                if let Some(Value::Array(a)) = r.result.data.filter(|_| r.result.kind == "hit") {
                    found.push(a.into_iter());
                }
            }
            // A company from each country in turn, so the first country doesn't fill the list.
            loop {
                let round: Vec<Value> = found.iter_mut().filter_map(Iterator::next).collect();
                if round.is_empty() {
                    break;
                }
                items.extend(round);
            }
        }
        if not_searched.len() == roles.len() * places.len() {
            return Err(Error::Message(if why.is_empty() {
                "The job post search failed".into()
            } else {
                why
            }));
        }
    } else {
        let mut input = filters.clone();
        if let Some(o) = input.as_object_mut() {
            o.remove("hiring_roles");
        }
        // Up to 100 is one page. More is read page by page until enough plainly fit.
        let most = pages(limit);
        input["limit"] = json!(PAGE.min(limit * 2));
        let (min, max) = (
            num(&filters["employees_min"]),
            num(&filters["employees_max"]),
        );
        let want: Vec<String> = countries.iter().map(|c| c.to_lowercase()).collect();
        let mut got = std::collections::HashSet::new();
        let (mut enough, mut dry) = (0, 0);
        for page in 0..most {
            if page > 0 {
                input["offset"] = json!(page * PAGE);
            }
            let r = call_operation(
                db,
                &get_operation("company.search")?,
                &input,
                &opts("_search"),
                now,
            )
            .await;
            let r = match r {
                Ok(r) if r.kind != "error" => r,
                // What earlier pages found (and cost) is kept; only a search that found nobody fails.
                _ if !items.is_empty() => {
                    short = true;
                    break;
                }
                Ok(r) => {
                    return Err(Error::Message(
                        r.message.clone().unwrap_or_else(|| "Search failed".into()),
                    ));
                }
                Err(e) => return Err(e),
            };
            let rows = r
                .data
                .as_ref()
                .filter(|_| r.kind == "hit")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let before = got.len();
            for i in rows {
                if got.insert(format!("{}|{}", st(&i["domain"]), st(&i["company"]))) {
                    enough += i64::from(
                        !empty(&i["domain"])
                            && size_ok(&i, min, max)
                            && (want.is_empty()
                                || (!empty(&i["country"])
                                    && in_country(&want, &st(&i["country"])))),
                    );
                    items.push(i);
                }
            }
            // Two pages with nobody new: there are no more.
            dry = if got.len() > before { 0 } else { dry + 1 };
            if enough >= limit || dry > 1 {
                break;
            }
        }
    }
    // One row per company: by domain, else by name.
    let mut seen: Vec<String> = vec![];
    items.retain(|i| {
        let k = if empty(&i["domain"]) {
            st(&i["company"]).to_lowercase()
        } else {
            st(&i["domain"])
        };
        if k.is_empty() || seen.contains(&k) {
            return false;
        }
        seen.push(k);
        true
    });
    // Fill what the search didn't say (cached a month per company): every candidate up to 4× the rows wanted.
    let details = get_operation("company.details")?;
    let mut looked_up = 0;
    let need: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(_, i)| {
            empty(&i["domain"])
                || i["employees"].is_null()
                || empty(&i["country"])
                || empty(&i["industry"])
        })
        .map(|(k, _)| k)
        .take((limit * 4) as usize)
        .collect();
    use futures::StreamExt;
    let asks: Vec<(usize, Value)> = need
        .into_iter()
        .map(|k| {
            let i = &items[k];
            let input = if empty(&i["domain"]) {
                json!({ "name": i["company"] })
            } else {
                json!({ "domain": i["domain"] })
            };
            (k, input)
        })
        .collect();
    // A few at a time: a list of hundreds took many minutes one by one.
    let (details, o) = (&details, &opts("_details"));
    let told: Vec<(usize, Option<Value>)> = futures::stream::iter(asks)
        .map(|(k, input)| async move {
            let r = call_operation(db, details, &input, o, now).await;
            let d = r
                .ok()
                .and_then(|r| r.data.clone().filter(|_| r.kind == "hit"));
            (k, d)
        })
        .buffered(6)
        .collect()
        .await;
    for (k, d) in told {
        let Some(d) = d else { continue };
        looked_up += 1;
        let i = &mut items[k];
        for f in [
            "domain",
            "employees",
            "employee_range",
            "country",
            "industry",
            "description",
            "location",
            "linkedin_url",
        ] {
            if empty(&i[f]) && !empty(&d[f]) {
                i[f] = d[f].clone();
            }
        }
    }
    // Plainly outside the brief: left out.
    let (min, max) = (
        num(&filters["employees_min"]),
        num(&filters["employees_max"]),
    );
    let want: Vec<String> = countries.iter().map(|c| c.to_lowercase()).collect();
    let mut outside = 0;
    let fitting: Vec<&Value> = items
        .iter()
        .filter(|i| {
            let ok = !empty(&i["domain"])
                && size_ok(i, min, max)
                && (want.is_empty()
                    || (!empty(&i["country"]) && in_country(&want, &st(&i["country"]))));
            if !ok && !empty(&i["domain"]) {
                outside += 1;
            }
            ok
        })
        .collect();
    let existing: Vec<String> = sqlx::query_scalar(
        "select c.value->>'display' from cells c join columns col on col.id = c.column_id where col.table_id = $1 and col.key = 'domain' and c.value->>'display' is not null",
    )
    .bind(tid)
    .fetch_all(db)
    .await?;
    let has = |i: &Value| existing.contains(&st(&i["domain"]));
    let fresh: Vec<&&Value> = fitting
        .iter()
        .filter(|i| !has(i))
        .take(limit as usize)
        .collect();
    let rows: Vec<Value> = fresh
        .iter()
        .map(|i| {
            let mut row = json!({ "company": i["company"], "domain": i["domain"],
                "employees": if i["employee_range"].is_null() { i["employees"].clone() } else { i["employee_range"].clone() },
                "country": i["country"], "industry": if empty(&i["industry"]) { Value::Null } else { i["industry"].clone() }, "_source": i });
            if !roles.is_empty() {
                let post = if empty(&i["hiring_for"]) {
                    Value::Null
                } else if empty(&i["posted"]) {
                    json!(st(&i["hiring_for"]))
                } else {
                    json!(format!("{} · {}", st(&i["hiring_for"]), posted(&st(&i["posted"]))))
                };
                row["hiring_post"] = post;
                row["job_post"] = i["job_url"].clone();
            }
            row
        })
        .collect();
    gtm_engine::tables::add_rows(db, table, &rows, "search").await?;
    let _ = super::search::index_companies(db, &items).await; // our company index
    // Accounts fill as a list's rows come in (play tables write their own).
    let tb: Option<(Option<String>, Option<Uuid>)> =
        sqlx::query_as("select name, play_run_id from tables where id = $1")
            .bind(tid)
            .fetch_optional(db)
            .await?;
    if !rows.is_empty()
        && let Some((name, None)) = tb
    {
        let _ = crate::plays::audiences::write_back(
            db,
            &ws.to_string(),
            table,
            name.as_deref().unwrap_or("A list"),
        )
        .await;
    }
    let already = fitting.iter().filter(|i| has(i)).count();
    let mut out = json!({ "found": items.len(), "added": rows.len(), "duplicates": already, "outside_brief": outside, "looked_up": looked_up, "stopped": short,
               "source": if roles.is_empty() { "company search" } else { "job posts" } });
    if !not_searched.is_empty() {
        out["not_searched"] = json!(not_searched);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pages_cover_the_number_asked_for() {
        assert_eq!(
            [40, 50, 51, 100, 101, 250, 1000].map(pages),
            [1, 1, 1, 1, 3, 5, 20]
        );
    }
    #[test]
    fn a_hiring_search_covers_every_country() {
        let c =
            |v: &[&str]| hiring_countries(&v.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>());
        let s = |v: &str| Some(v.to_owned());
        assert_eq!(
            c(&["United States", "Germany", "US"]),
            Ok(vec![s("US"), s("DE")])
        );
        assert_eq!(c(&["EU"]).map(|c| c.len()), Ok(27));
        assert_eq!(c(&[]), Ok(vec![None]));
        assert_eq!(c(&["Worldwide"]), Ok(vec![None]));
        assert!(c(&["Germany", "Narnia"]).is_err_and(|m| m.contains("Narnia")));
        // What the plan's price counts.
        assert_eq!(hiring_searches(2, &json!(["US", "UK", "Germany"])), 6);
        assert_eq!(hiring_searches(2, &Value::Null), 2);
    }
    #[test]
    fn brief_fit() {
        assert!(size_ok(&json!({ "employee_range": "51-200" }), 100., 500.));
        assert!(!size_ok(
            &json!({ "employee_range": "1,001-5,000" }),
            50.,
            200.
        ));
        assert!(size_ok(&json!({ "employees": 120 }), 50., 200.));
        assert!(!size_ok(&json!({}), 50., 200.));
        assert!(size_ok(&json!({}), 0., 0.));
        assert!(in_country(&["us".into()], "United States"));
        assert!(in_country(&["united states".into()], "US"));
        assert!(!in_country(&["germany".into()], "France"));
        assert!(in_country(&["european union".into()], "France"));
        assert!(!in_country(&["european union".into()], "Brazil"));
        assert!(in_country(&["global".into()], "Brazil"));
        assert_eq!(posted("2026-12-05"), "posted Dec 5");
        assert_eq!(posted("last week"), "last week");
    }
}
