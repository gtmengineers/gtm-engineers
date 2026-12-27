//! Public registries as list sources for Plan a list (Node `outbound/registries.ts`): each is a page (or public JSON)
//! read like a directory page (`web.list`). Which registries a plan gets depends on who it's for. Pure. Registry names
//! are public and shown; the scraping service is never named.

use serde_json::{Value, json};

const STATES: [(&str, &str); 50] = [
    ("alabama", "AL"),
    ("alaska", "AK"),
    ("arizona", "AZ"),
    ("arkansas", "AR"),
    ("california", "CA"),
    ("colorado", "CO"),
    ("connecticut", "CT"),
    ("delaware", "DE"),
    ("florida", "FL"),
    ("georgia", "GA"),
    ("hawaii", "HI"),
    ("idaho", "ID"),
    ("illinois", "IL"),
    ("indiana", "IN"),
    ("iowa", "IA"),
    ("kansas", "KS"),
    ("kentucky", "KY"),
    ("louisiana", "LA"),
    ("maine", "ME"),
    ("maryland", "MD"),
    ("massachusetts", "MA"),
    ("michigan", "MI"),
    ("minnesota", "MN"),
    ("mississippi", "MS"),
    ("missouri", "MO"),
    ("montana", "MT"),
    ("nebraska", "NE"),
    ("nevada", "NV"),
    ("new hampshire", "NH"),
    ("new jersey", "NJ"),
    ("new mexico", "NM"),
    ("new york", "NY"),
    ("north carolina", "NC"),
    ("north dakota", "ND"),
    ("ohio", "OH"),
    ("oklahoma", "OK"),
    ("oregon", "OR"),
    ("pennsylvania", "PA"),
    ("rhode island", "RI"),
    ("south carolina", "SC"),
    ("south dakota", "SD"),
    ("tennessee", "TN"),
    ("texas", "TX"),
    ("utah", "UT"),
    ("vermont", "VT"),
    ("virginia", "VA"),
    ("washington", "WA"),
    ("west virginia", "WV"),
    ("wisconsin", "WI"),
    ("wyoming", "WY"),
];
const CITY_STATE: [(&str, &str); 19] = [
    ("austin", "TX"),
    ("dallas", "TX"),
    ("houston", "TX"),
    ("denver", "CO"),
    ("tampa", "FL"),
    ("miami", "FL"),
    ("phoenix", "AZ"),
    ("boston", "MA"),
    ("chicago", "IL"),
    ("seattle", "WA"),
    ("atlanta", "GA"),
    ("columbus", "OH"),
    ("portland", "OR"),
    ("raleigh", "NC"),
    ("san diego", "CA"),
    ("los angeles", "CA"),
    ("san francisco", "CA"),
    ("new york", "NY"),
    ("nashville", "TN"),
];

/// The first US state the plan's places (then locations) name, as a two-letter code.
pub fn state_of(locations: &[String], places: &[String]) -> Option<&'static str> {
    let re = regex::Regex::new(r",\s*([a-z]{2})\b").expect("re");
    for p in places.iter().chain(locations) {
        let t = p.to_lowercase();
        if let Some(c) = re.captures(&t).and_then(|c| c.get(1)) {
            let up = c.as_str().to_uppercase();
            if let Some((_, code)) = STATES.iter().find(|(_, s)| *s == up) {
                return Some(code);
            }
        }
        if let Some((_, c)) = STATES.iter().find(|(n, _)| t.contains(n)) {
            return Some(c);
        }
        if let Some((_, c)) = CITY_STATE.iter().find(|(n, _)| t.contains(n)) {
            return Some(c);
        }
    }
    None
}

pub(crate) fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().map(super::s).collect())
        .unwrap_or_default()
}

// SEC's industry codes for EDGAR's company lists.
const SIC: [(&str, &str); 7] = [
    (r"(?i)software|saas", "7372"),
    (r"(?i)health|medical|clinic", "8000"),
    (r"(?i)bank|financ|fintech|insur", "6199"),
    (r"(?i)real estate|property", "6500"),
    (r"(?i)manufactur|industrial", "3590"),
    (r"(?i)retail|ecommerce|consumer", "5900"),
    (
        r"(?i)professional services|consult|agenc|legal|account",
        "8742",
    ),
];

fn re(p: &str) -> regex::Regex {
    regex::Regex::new(p).expect("re")
}
fn joined(v: &Value, sep: &str) -> String {
    v.as_array()
        .map(|a| {
            a.iter()
                .map(|x| {
                    if x.is_null() {
                        String::new()
                    } else {
                        crate::toolkit::js::string(x)
                    }
                })
                .collect::<Vec<_>>()
                .join(sep)
        })
        .unwrap_or_default()
}

/// Node `registriesFor(b, offer)`: the registries that fit this plan, most specific first (at most 3). Each is
/// `{ key, name, url, why, hint }`.
pub fn registries_for(b: &Value, offer: &str) -> Vec<Value> {
    use crate::toolkit::js;
    let text = format!(
        "{} {} {} {} {offer}",
        js::tpl(&b["who"]),
        js::tpl(&b["niche"]),
        joined(&b["industries"], " "),
        joined(&b["words"], " ")
    )
    .to_lowercase();
    let niche = super::s(&b["niche"]);
    let first = if js::truthy(&b["niche"]) {
        niche
    } else {
        b["industries"]
            .get(0)
            .filter(|v| js::truthy(v))
            .map(super::s)
            .unwrap_or_default()
    };
    let squashed = re(r"\s+").replace_all(&first, " ").into_owned();
    let kw_plain = js::slice(js::trim(&squashed), 60);
    let kw = crate::abm_linkedin::util::encode_uri_component(&kw_plain);
    let st = state_of(&strings(&b["locations"]), &strings(&b["places"]));
    let mut out: Vec<Value> = vec![];
    let push =
        |out: &mut Vec<Value>, key: &str, name: String, why: &str, url: String, hint: &str| {
            out.push(json!({ "key": key, "name": name, "why": why, "url": url, "hint": hint }));
        };
    if re("dental|dentist|orthodont|clinic|medical|physician|practice|therap|chiropract|pharmac|optometr|veterinar|health").is_match(&text) {
        let term = re("orthodont|dentist|dental|chiropract|optometr|pharmac|physical therap|veterinar|physician|clinic")
            .find(&text)
            .map_or("clinic", |m| m.as_str());
        let in_st = st.map(|s| format!(" in {s}")).unwrap_or_default();
        let st_q = st.map(|s| format!("&state={s}")).unwrap_or_default();
        push(
            &mut out,
            "nppes",
            format!("NPPES: {term} practices{in_st}"),
            "Every US healthcare practice registers here: the full list, not just the ones on directories",
            format!(
                "https://npiregistry.cms.hhs.gov/api/?version=2.1&enumeration_type=NPI-2&taxonomy_description={}{st_q}&limit=200",
                crate::abm_linkedin::util::encode_uri_component(term)
            ),
            "Each result is a practice: take its organization name, city, state and phone.",
        );
    }
    if re("government|federal|public sector|contractor|defen[cs]e|gsa|agency contract")
        .is_match(&text)
    {
        push(
            &mut out,
            "sam",
            format!("SAM.gov: registered contractors · {kw_plain}"),
            "Companies registered to sell to the US government",
            format!("https://sam.gov/search/?index=ei&page=1&pageSize=100&sort=-relevance&q={kw}"),
            "Each result is a registered entity: take its legal name, city and state.",
        );
        push(
            &mut out,
            "usaspending",
            format!("USAspending: award recipients · {kw_plain}"),
            "Companies that won federal contracts: they have budget and buy services",
            format!("https://www.usaspending.gov/keyword_search/{kw}"),
            "Take each recipient company's name and location.",
        );
    }
    if re("startup|research|r&d|deep tech|biotech|hardware|robot|aerospace|climate|ai |machine learning").is_match(&text) {
        push(
            &mut out,
            "sbir",
            format!("SBIR awards · {kw_plain}"),
            "Startups that won US research grants: funded, technical, small teams",
            format!("https://www.sbir.gov/awards?keywords={kw}"),
            "Each award is to a company (firm): take the firm's name, city, state and website. Skip agencies and departments.",
        );
    }
    let sic = SIC
        .iter()
        .find(|(p, _)| re(p).is_match(&text))
        .map(|(_, c)| *c);
    let big = b["size_min"].as_f64().unwrap_or(0.) >= 500.
        || re("public compan|enterprise|listed").is_match(&text);
    if let Some(sic) = sic
        && big
    {
        let in_st = st.map(|s| format!(" in {s}")).unwrap_or_default();
        let st_q = st.map(|s| format!("&State={s}")).unwrap_or_default();
        push(
            &mut out,
            "edgar",
            format!("SEC EDGAR: public companies (SIC {sic}){in_st}"),
            "Public companies in this industry, from their filings",
            format!(
                "https://www.sec.gov/cgi-bin/browse-edgar?action=getcompany&SIC={sic}{st_q}&type=10-K&owner=include&count=100"
            ),
            "Each row is a company that files with the SEC: take its name and state.",
        );
    }
    out.truncate(3);
    out
}

/// Node `notACompany(key, name)`: rows a registry page gives that aren't companies (SBIR's filters list agencies and
/// departments).
pub fn not_a_company(key: Option<&str>, name: &str) -> bool {
    key == Some("sbir")
        && re(r"(?i)^(department|national|office of|agency|u\.?s\.? )|department of|institute of|administration$")
            .is_match(crate::toolkit::js::trim(name))
}
