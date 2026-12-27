//! Regional waterfalls (Node `pipeline/outbound/regions.ts`): in a region, providers are tried in the order that has
//! found the most there, measured from real runs across workspaces (provider performance only, never anyone's rows).
//! A provider with too few tries in a region keeps its place.

use serde_json::Value;
use sqlx::PgConnection;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const R: &[(&str, &[&str])] = &[
    ("na", &["us", "usa", "united states", "ca", "canada"]),
    (
        "eu",
        &[
            "gb",
            "uk",
            "united kingdom",
            "ie",
            "ireland",
            "de",
            "germany",
            "fr",
            "france",
            "es",
            "spain",
            "it",
            "italy",
            "nl",
            "netherlands",
            "be",
            "belgium",
            "lu",
            "ch",
            "switzerland",
            "at",
            "austria",
            "se",
            "sweden",
            "no",
            "norway",
            "dk",
            "denmark",
            "fi",
            "finland",
            "is",
            "pt",
            "portugal",
            "pl",
            "poland",
            "cz",
            "czechia",
            "sk",
            "hu",
            "hungary",
            "ro",
            "romania",
            "bg",
            "gr",
            "greece",
            "si",
            "slovenia",
            "hr",
            "croatia",
            "rs",
            "ee",
            "estonia",
            "lv",
            "latvia",
            "lt",
            "lithuania",
            "ua",
            "ukraine",
            "cy",
            "mt",
        ],
    ),
    (
        "latam",
        &[
            "mx",
            "mexico",
            "br",
            "brazil",
            "ar",
            "argentina",
            "cl",
            "chile",
            "co",
            "colombia",
            "pe",
            "peru",
            "uy",
            "uruguay",
            "ec",
            "ve",
            "bo",
            "py",
            "cr",
            "costa rica",
            "pa",
            "do",
            "gt",
            "sv",
            "hn",
            "ni",
            "pr",
        ],
    ),
    (
        "apac",
        &[
            "au",
            "australia",
            "nz",
            "new zealand",
            "in",
            "india",
            "sg",
            "singapore",
            "jp",
            "japan",
            "kr",
            "south korea",
            "cn",
            "china",
            "hk",
            "hong kong",
            "tw",
            "taiwan",
            "id",
            "indonesia",
            "my",
            "malaysia",
            "th",
            "thailand",
            "vn",
            "vietnam",
            "ph",
            "philippines",
            "pk",
            "pakistan",
            "bd",
            "bangladesh",
            "lk",
            "sri lanka",
        ],
    ),
    (
        "mea",
        &[
            "ae",
            "uae",
            "united arab emirates",
            "sa",
            "saudi arabia",
            "il",
            "israel",
            "tr",
            "turkey",
            "eg",
            "egypt",
            "za",
            "south africa",
            "ng",
            "nigeria",
            "ke",
            "kenya",
            "ma",
            "morocco",
            "qa",
            "qatar",
            "kw",
            "bh",
            "om",
            "jo",
            "lb",
            "gh",
            "ghana",
            "tn",
            "et",
        ],
    ),
];

fn by(c: &str) -> Option<&'static str> {
    R.iter()
        .find(|(_, list)| list.contains(&c))
        .map(|(r, _)| *r)
}

/// A country (code or name, or a location ending in one) → its region.
pub fn region_of(country: &Value) -> Option<&'static str> {
    let s = match country {
        Value::Null => return None,
        Value::String(s) => s.trim().to_lowercase(),
        other => other.to_string().trim().to_lowercase(),
    };
    if s.is_empty() {
        return None;
    }
    by(&s).or_else(|| by(s.rsplit(',').next().unwrap_or("").trim()))
}

/// The row's country: the first column that looks like one.
pub fn row_country(values: &serde_json::Map<String, Value>) -> Value {
    for k in [
        "country",
        "country_code",
        "location",
        "hq_country",
        "company_country",
    ] {
        if let Some(v) = values.get(k).filter(|v| crate::template::is_truthy(v)) {
            return v.clone();
        }
    }
    for v in values.values() {
        if v.is_object() && crate::template::is_truthy(&v["country"]) {
            return v["country"].clone();
        }
    }
    Value::Null
}

/// The column's region: fixed, or each row's country (`auto`).
pub fn column_region(cfg: &Value, values: &serde_json::Map<String, Value>) -> Option<String> {
    match cfg["region"].as_str() {
        None | Some("") => None,
        Some("auto") => region_of(&row_country(values)).map(str::to_owned),
        Some(r) => Some(r.to_owned()),
    }
}

type Stat = HashMap<String, (u32, u32)>;
static CACHE: Mutex<Option<(Instant, HashMap<String, Stat>)>> = Mutex::new(None);

/// Found rate per provider per region (and kind of waterfall), from the last 90 days of cells; kept an hour.
async fn stats(db: &mut PgConnection) -> Result<HashMap<String, Stat>, sqlx::Error> {
    if let Some((at, by)) = CACHE.lock().expect("region cache").as_ref()
        && at.elapsed() < Duration::from_secs(3600)
    {
        return Ok(by.clone());
    }
    let rows: Vec<(String, String, Value)> = sqlx::query_as(
        "select coalesce(col.config->>'wtype', 'email'), lower(coalesce(cc.value->>'display', '')), c.value->'data'->'chain'
           from cells c join columns col on col.id = c.column_id
           left join columns ccol on ccol.table_id = c.table_id and ccol.key in ('country', 'country_code', 'location')
           left join cells cc on cc.row_id = c.row_id and cc.column_id = ccol.id and cc.status = 'done'
          where col.kind = 'waterfall' and c.status in ('done', 'no_result') and c.updated_at > now() - interval '90 days'
            and c.value->'data'->'chain' is not null
          limit 50000",
    )
    .fetch_all(db)
    .await?;
    let mut out: HashMap<String, Stat> = HashMap::new();
    for (kind, country, chain) in rows {
        let Some(reg) = region_of(&Value::String(country)) else {
            continue;
        };
        let Some(chain) = chain.as_array() else {
            continue;
        };
        let st = out.entry(format!("{kind}:{reg}")).or_default();
        for s in chain {
            let Some(p) = s["provider"].as_str().filter(|p| !p.is_empty()) else {
                continue;
            };
            if crate::template::is_truthy(&s["verify"]) {
                continue;
            }
            let e = st.entry(p.to_owned()).or_default();
            e.0 += 1;
            if s["result"] == "found" {
                e.1 += 1;
            }
        }
    }
    *CACHE.lock().expect("region cache") = Some((Instant::now(), out.clone()));
    Ok(out)
}

/// Sort providers for a region by what has found most there; ones with under 5 tries keep their place behind the
/// measured ones' slots. `name` gives the provider's name as recorded in chains.
pub async fn regional<T: Clone>(
    db: &mut PgConnection,
    list: Vec<T>,
    name: impl Fn(&T) -> String,
    kind: &str,
    region: Option<&str>,
) -> Result<Vec<T>, sqlx::Error> {
    let Some(region) = region else {
        return Ok(list);
    };
    if list.len() < 2 {
        return Ok(list);
    }
    let all = stats(db).await?;
    let Some(st) = all.get(&format!("{kind}:{region}")) else {
        return Ok(list);
    };
    Ok(order(list, &name, st))
}

fn order<T: Clone>(list: Vec<T>, name: &impl Fn(&T) -> String, st: &Stat) -> Vec<T> {
    let rate = |x: &T| {
        st.get(&name(x))
            .filter(|e| e.0 >= 5)
            .map(|e| f64::from(e.1) / f64::from(e.0))
    };
    let mut measured: Vec<T> = list.iter().filter(|x| rate(x).is_some()).cloned().collect();
    // Stable, highest rate first (JavaScript's sort is stable too).
    measured.sort_by(|a, b| rate(b).unwrap_or(0.).total_cmp(&rate(a).unwrap_or(0.)));
    let mut m = measured.into_iter();
    list.into_iter()
        .map(|x| {
            if rate(&x).is_some() {
                m.next().unwrap_or(x)
            } else {
                x
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn regions_from_countries() {
        assert_eq!(region_of(&json!("US")), Some("na"));
        assert_eq!(region_of(&json!("Berlin, Germany")), Some("eu"));
        assert_eq!(region_of(&json!("Atlantis")), None);
        assert_eq!(region_of(&json!("")), None);
        let row = json!({"name": "x", "hq": {"country": "India"}});
        assert_eq!(
            region_of(&row_country(row.as_object().expect("obj"))),
            Some("apac")
        );
    }

    #[test]
    fn measured_providers_take_the_measured_slots() {
        let st: Stat = [
            ("B".to_owned(), (10, 9)),
            ("C".to_owned(), (10, 2)),
            ("D".to_owned(), (3, 3)),
        ]
        .into_iter()
        .collect();
        let out = order(vec!["A", "C", "D", "B"], &|x: &&str| (*x).to_owned(), &st);
        // A and D (unmeasured: D has under 5 tries) keep their places; B and C swap into the measured slots.
        assert_eq!(out, vec!["A", "B", "D", "C"]);
    }
}
