//! "Who do you sell to?" → one or more ICPs, in plain code (Node `lib/icp-split.ts`; no AI: the customer's AI may not be
//! connected during setup). "Legal ops at mid-market companies, procurement heads at big enterprises in the US and UK,
//! and founders of small startups" → three ICPs. Titles are kept as typed; size, countries and industries only when
//! said. Used when the server seeds ICPs from onboarding (`icps::ensure_icps`).

use crate::toolkit::js;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

fn fre(src: &str) -> fancy_regex::Regex {
    fancy_regex::Regex::new(src).unwrap_or_else(|e| panic!("bad regex {src}: {e}"))
}
fn rre(src: &str) -> regex::Regex {
    regex::Regex::new(src).unwrap_or_else(|e| panic!("bad regex {src}: {e}"))
}
fn test(r: &fancy_regex::Regex, t: &str) -> bool {
    r.is_match(t).unwrap_or(false)
}
/// JS `s.split(re)` for a regex without capture groups.
fn split_on<'a>(r: &fancy_regex::Regex, t: &'a str) -> Vec<&'a str> {
    let mut out = vec![];
    let mut last = 0;
    for m in r.find_iter(t).flatten() {
        if m.end() == m.start() {
            continue;
        }
        out.push(&t[last..m.start()]);
        last = m.end();
    }
    out.push(&t[last..]);
    out
}

const COMPANYISH: &str = r"(?:small|mid|medium|large|big|enterprise|startups?|companies|company|firms?|businesses|b2b|b2c|saas|\d|the\s+(?:us|uk|usa))";
static QUAL: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
    fre(&format!(
        r"(?i)\s+(?:at|in|from|for|within|of(?=\s+{COMPANYISH}))\s+"
    ))
});
static TITLE_WORD: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
    fre(
        r"(?i)\b(heads?|vps?|vice president|directors?|managers?|chiefs?|founders?|co-founders?|ceos?|cfos?|ctos?|cmos?|coos?|cros?|cios?|cisos?|cpos?|owners?|leads?|leaders?|presidents?|partners?|officers?|counsel|ops|operations|buyers?|engineers?|recruiters?|marketers?|admins?|administrators?|principals?|gms?|teams?|executives?|analysts?|specialists?|coordinators?|attorneys?|lawyers?|controllers?|procurement|purchasing|legal|finance|hr|it|sales|marketing|security|revops|people|engineering|product|support|compliance|risk|ops|growth|it)\b",
    )
});

static COUNTRY: LazyLock<Vec<(fancy_regex::Regex, &'static str)>> =
    LazyLock::new(|| {
        [
        (
            r"(?i)\b(?:the\s+)?(?:u\.?s\.?a?\.?|united states|america|north america)(?![a-z])",
            "United States",
        ),
        (
            r"(?i)\b(?:the\s+)?(?:u\.?k\.?|united kingdom|britain|great britain|england)(?![a-z])",
            "United Kingdom",
        ),
        (r"(?i)\bcanada\b", "Canada"),
        (r"(?i)\bgermany\b", "Germany"),
        (r"(?i)\bfrance\b", "France"),
        (r"(?i)\bnetherlands\b", "Netherlands"),
        (r"(?i)\bspain\b", "Spain"),
        (r"(?i)\bitaly\b", "Italy"),
        (r"(?i)\bireland\b", "Ireland"),
        (r"(?i)\bsweden\b", "Sweden"),
        (r"(?i)\baustralia\b", "Australia"),
        (r"(?i)\bnew zealand\b", "New Zealand"),
        (r"(?i)\bsingapore\b", "Singapore"),
        (r"(?i)\bindia\b", "India"),
        (r"(?i)\bjapan\b", "Japan"),
        (r"(?i)\bisrael\b", "Israel"),
        (r"(?i)\bswitzerland\b", "Switzerland"),
        (r"(?i)\bmexico\b", "Mexico"),
        (r"(?i)\bbrazil\b", "Brazil"),
        (r"(?i)\b(?:uae|united arab emirates)\b", "United Arab Emirates"),
    ]
    .into_iter()
    .map(|(r, c)| (fre(r), c))
    .collect()
    });
static INDUSTRY: LazyLock<Vec<(fancy_regex::Regex, &'static str)>> = LazyLock::new(|| {
    [
        (r"(?i)\b(?:software|saas)\b", "Software"),
        (r"(?i)\b(?:it|tech|technology)\b", "Information Technology"),
        (r"(?i)\b(?:law firms?|legal)\b", "Legal services"),
        (
            r"(?i)\b(?:banks?|banking|fintech|finance|financial)\b",
            "Finance and Banking",
        ),
        (r"(?i)\binsurance|insurers?\b", "Insurance"),
        (
            r"(?i)\b(?:healthcare|health|hospitals?|clinics?|pharma\w*|biotech)\b",
            "Health and Pharmaceuticals",
        ),
        (r"(?i)\bmanufactur\w*", "Manufacturing"),
        (
            r"(?i)\b(?:retail|retailers|ecommerce|e-commerce|dtc)\b",
            "Retail",
        ),
        (
            r"(?i)\b(?:agenc(?:y|ies)|marketing)\b",
            "Marketing & Advertising",
        ),
        (
            r"(?i)\b(?:logistics|transport\w*|shipping|freight)\b",
            "Transportation and Logistics",
        ),
        (r"(?i)\b(?:real estate|property)\b", "Real Estate"),
        (r"(?i)\bconstruction\b", "Construction"),
        (
            r"(?i)\b(?:schools?|universit(?:y|ies)|education|edtech)\b",
            "Education",
        ),
        (r"(?i)\bnon-?profits?\b", "Non-profit"),
        (r"(?i)\b(?:government|public sector)\b", "Government"),
        (
            r"(?i)\b(?:hotels?|hospitality|restaurants?)\b",
            "Hospitality",
        ),
        (
            r"(?i)\b(?:energy|utilit(?:y|ies))\b",
            "Energy and Utilities",
        ),
        (
            r"(?i)\b(?:consult\w*|accounting|professional services)\b",
            "Professional and Business Services",
        ),
        (r"(?i)\bmedia|publish\w*\b", "Media and Publishing"),
        (r"(?i)\btelecom\w*", "Telecommunications"),
    ]
    .into_iter()
    .map(|(r, c)| (fre(r), c))
    .collect()
});

/// `charAt(0).toUpperCase() + slice(1)`.
fn cap(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => format!("{}{}", f.to_uppercase(), c.as_str()),
        None => String::new(),
    }
}
fn clean(s: &str) -> String {
    static WS: LazyLock<regex::Regex> = LazyLock::new(|| rre(r"\s+"));
    static EDGES: LazyLock<regex::Regex> = LazyLock::new(|| rre(r"^[\s,.;:–-]+|[\s,.;:–-]+$"));
    static JOIN: LazyLock<regex::Regex> = LazyLock::new(|| rre(r"(?i)^(?:and|or|also|plus)\s+"));
    let t = WS.replace_all(s, " ");
    let t = EDGES.replace_all(&t, "");
    let t = JOIN.replace(&t, "");
    js::trim(&t).to_owned()
}
fn has_qual(s: &str) -> bool {
    test(&QUAL, &format!(" {s} "))
}
fn strip_lead_in(s: &str) -> String {
    static LEAD_IN: LazyLock<regex::Regex> = LazyLock::new(|| {
        rre(
            r"(?i)^(?:(?:we|i)\s+(?:\w+ly\s+)?(?:sell|market|go|cater)\s+(?:\w+ly\s+)?(?:to|after)\s+|(?:our|my)\s+(?:main\s+|ideal\s+|target\s+)?(?:buyers?|customers?|clients?|icps?|audience|market)\s+(?:are|is|include)\s+(?:mostly\s+|mainly\s+)?|(?:mostly|mainly|primarily|usually)\s+)",
        )
    });
    let mut t = js::trim(s).to_owned();
    loop {
        let next = js::trim(&LEAD_IN.replace(&t, "")).to_owned();
        if next == t {
            return t;
        }
        t = next;
    }
}
fn no_thousands(t: &str) -> String {
    static C: LazyLock<regex::Regex> = LazyLock::new(|| rre(r"(\d),(\d{3})"));
    // JS replace with /g doesn't re-scan overlapping matches; regex's replace_all behaves the same.
    C.replace_all(t, "$1$2").into_owned()
}
fn num(s: &str) -> f64 {
    s.parse::<f64>().unwrap_or(f64::NAN)
}

/// Size from words or numbers: "small startups" 11–50, "mid-market" 201–1,000, "enterprises" 1,001+, "50–200 person".
fn size_of(t: &str) -> Option<(f64, f64)> {
    static RANGE: LazyLock<regex::Regex> = LazyLock::new(|| {
        rre(
            r"(?i)(\d+)\s*(k)?\s*(?:-|–|to)\s*(\d+)\s*(k)?\s*(?:\+\s*)?(?:people|person|employees?|staff|seats?)?",
        )
    });
    static PLUS: LazyLock<regex::Regex> =
        LazyLock::new(|| rre(r"(?i)(\d+)\s*(k)?\s*\+\s*(?:people|person|employees?|staff)?"));
    static OVER: LazyLock<regex::Regex> = LazyLock::new(|| {
        rre(r"(?i)(?:over|more than)\s+(\d+)\s*(k)?\s*(?:people|employees|staff)")
    });
    static WORDS: LazyLock<Vec<(regex::Regex, (f64, f64))>> = LazyLock::new(|| {
        vec![
            (
                rre(r"(?i)\b(?:enterprises?|large|big|fortune\s*\d+|global 2000)\b"),
                (1001., 1_000_000.),
            ),
            (
                rre(r"(?i)\bmid[\s-]?(?:market|size[d]?|sized)\b|\bmidsize\b|\bmedium\b"),
                (201., 1000.),
            ),
            (
                rre(r"(?i)\b(?:small|startups?|smbs?|smes?|early[\s-]stage|seed)\b"),
                (11., 50.),
            ),
        ]
    });
    let k = |m: Option<regex::Match>| if m.is_some() { 1000. } else { 1. };
    let nt = no_thousands(t);
    if let Some(c) = RANGE.captures(&nt) {
        let a = num(&c[1]) * k(c.get(2));
        let b = num(&c[3]) * k(c.get(4));
        if a > 0. && b >= a {
            return Some((a, b));
        }
    }
    if let Some(c) = PLUS.captures(&nt).or_else(|| OVER.captures(t)) {
        return Some((num(&c[1]) * k(c.get(2)), 1_000_000.));
    }
    WORDS
        .iter()
        .filter_map(|(r, v)| r.find(t).map(|m| (m.start(), *v)))
        .min_by_key(|(i, _)| *i)
        .map(|(_, v)| v)
}

#[derive(Clone, Copy, PartialEq)]
enum How {
    Strong,
    Comma,
    And,
}
/// Pieces in order, with how each was joined to the one before.
fn pieces(text: &str) -> Vec<(String, How)> {
    static STRONG: LazyLock<regex::Regex> = LazyLock::new(|| rre(r"\s*(?:;|\n)\s*"));
    static COMMA: LazyLock<regex::Regex> = LazyLock::new(|| rre(r"\s*,\s*"));
    static AND: LazyLock<regex::Regex> =
        LazyLock::new(|| rre(r"(?i)\s+(?:and|&|plus|as well as)\s+"));
    let mut out = vec![];
    for part in STRONG.split(text) {
        for (j, c) in COMMA.split(part).enumerate() {
            for (k, a) in AND.split(c).enumerate() {
                let how = if k > 0 {
                    How::And
                } else if j > 0 {
                    How::Comma
                } else {
                    How::Strong
                };
                out.push((a.to_owned(), how));
            }
        }
    }
    out.retain(|(t, _)| !clean(t).is_empty());
    out
}

/// Split a "Who do you sell to?" answer into ICP drafts `{ name, titles, employees_min?, employees_max?, countries?,
/// industries? }`. `country`: the main market, used when an ICP names none.
pub fn split_icps(text: &str, country: &str) -> Vec<Value> {
    static WS: LazyLock<regex::Regex> = LazyLock::new(|| rre(r"\s+"));
    static SIZE_ONLY: LazyLock<regex::Regex> = LazyLock::new(|| {
        rre(
            r"(?i)^(?:with\s+)?(?:\d[\d.,]*\s*k?\s*(?:-|–|to)\s*\d[\d.,]*\s*k?\+?|\d[\d.,]*\s*k?\+?|over \d[\d.,]*\s*k?|under \d[\d.,]*\s*k?)\s*(?:people|employees|staff|heads|person)?(?:\s+(?:companies|teams|orgs|organi[sz]ations))?(?:,?\s+(?:in|across)\s+.+)?$",
        )
    });
    static TITLE_SPLIT: LazyLock<regex::Regex> =
        LazyLock::new(|| rre(r"(?i)\s*(?:,|;|/|&|\band\b|\bor\b)\s*"));
    static GLOBAL: LazyLock<regex::Regex> = LazyLock::new(|| rre(r"(?i)^(global|worldwide|any)"));
    let src = no_thousands(js::trim(&WS.replace_all(text, " ")));
    let src = js::trim(&src).to_owned();
    if src.is_empty() {
        return vec![];
    }
    let mut groups: Vec<String> = vec![];
    for (t, how) in pieces(&src) {
        let p = clean(&strip_lead_in(&clean(&t)));
        if p.is_empty() {
            continue;
        }
        let size_only = SIZE_ONLY.is_match(&p);
        let is_new = match groups.last() {
            None => true,
            Some(prev) => {
                (how == How::Strong && has_qual(prev))
                    || (!size_only
                        && has_qual(prev)
                        && test(&TITLE_WORD, split_on(&QUAL, &p)[0])
                        && !COUNTRY
                            .iter()
                            .any(|(re, _)| test(re, &p) && clean(&re.replace(&p, "")).is_empty()))
            }
        };
        if is_new {
            groups.push(p);
        } else if let Some(last) = groups.last_mut() {
            *last = format!(
                "{last}{}{p}",
                if how == How::Comma { ", " } else { " and " }
            );
        }
    }
    let main = if !country.is_empty() && !GLOBAL.is_match(country) {
        js::trim(country).to_owned()
    } else {
        String::new()
    };
    let mut out = vec![];
    for g in groups {
        let parts = split_on(&QUAL, &g);
        let who = clean(parts[0]);
        let rest = parts[1..].join(" ");
        let mut titles: Vec<String> = vec![];
        for x in TITLE_SPLIT.split(&who).map(clean) {
            if x.is_empty() || x.encode_utf16().count() > 60 {
                continue;
            }
            let x = cap(&x);
            if !titles.contains(&x) {
                titles.push(x);
            }
        }
        titles.truncate(12);
        let mut countries: Vec<&str> = vec![];
        for (re, c) in COUNTRY.iter() {
            if test(re, &rest) && !countries.contains(c) {
                countries.push(c);
            }
        }
        let mut industries: Vec<&str> = vec![];
        for (re, c) in INDUSTRY.iter() {
            if test(re, &rest) && !industries.contains(c) {
                industries.push(c);
            }
        }
        let mut d = Map::new();
        d.insert("name".into(), json!(js::slice(&cap(&g), 80)));
        d.insert("titles".into(), json!(titles));
        let size = size_of(&rest);
        if let Some((a, b)) = size {
            d.insert("employees_min".into(), json!(a as i64));
            d.insert("employees_max".into(), json!(b as i64));
        }
        if !countries.is_empty() {
            d.insert("countries".into(), json!(countries));
        } else if !main.is_empty() {
            d.insert("countries".into(), json!([main]));
        }
        if !industries.is_empty() {
            d.insert("industries".into(), json!(industries));
        }
        if !titles.is_empty() || d.contains_key("countries") || size.is_some() {
            out.push(Value::Object(d));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_buyers() {
        let v = split_icps(
            "Legal ops at mid-market companies, procurement heads at big enterprises in the US and UK, and founders of small startups",
            "",
        );
        assert_eq!(v.len(), 3, "{v:?}");
        assert_eq!(v[0]["titles"], json!(["Legal ops"]));
        assert_eq!(v[0]["employees_min"], 201);
        assert_eq!(
            v[1]["countries"],
            json!(["United States", "United Kingdom"])
        );
        assert_eq!(v[2]["employees_max"], 50);
    }
}
