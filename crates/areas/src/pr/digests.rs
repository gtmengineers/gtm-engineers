//! Request digests → one row per journalist request (Node `pipeline/pr/digests.ts`). Pure code, no AI: a parser per
//! source over one labelled-block reader, and a generic fallback for layouts we haven't seen.

use super::util::{cap_first, len16, slice16, uniq};
use chrono::{Datelike, TimeZone};
use fancy_regex::Regex as Fancy;
use regex::Regex;
use serde::Serialize;
use std::{collections::HashMap, sync::LazyLock};

fn re(p: &str) -> Regex {
    Regex::new(p).expect("regex")
}

pub const SOURCE_NAMES: [&str; 3] = ["HARO", "Source of Sources", "Help a B2B Writer"];

/// Who may send digests. Mail from anyone else is stored but never parsed or acted on.
pub const SOURCES: [(&str, &[&str], &str); 3] = [
    (
        "HARO",
        &["helpareporter.com", "helpareporter.net", "featured.com"],
        "https://www.helpareporter.com/",
    ),
    (
        "Source of Sources",
        &["sourceofsources.com", "sosrcs.com"],
        "https://sourceofsources.com/",
    ),
    (
        "Help a B2B Writer",
        &["helpab2bwriter.com", "mentionmatch.com"],
        "https://mentionmatch.com/register",
    ),
];

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Parsed {
    pub topic: String,
    pub wants: String,
    pub criteria: Vec<String>,
    pub format: String,
    pub outlet: String,
    pub journalist: String,
    pub deadline: Option<String>,
    pub reply_to: String,
}

/// The bare address in "Name <a@b.c>" (lower case), or "".
pub fn address_of(from: &str) -> String {
    static ANGLE: LazyLock<Regex> = LazyLock::new(|| re(r"<([^<>\s]+@[^<>\s]+)>"));
    static BARE: LazyLock<Regex> = LazyLock::new(|| re(r#"[^\s<>"]+@[^\s<>"]+"#));
    static TAIL: LazyLock<Regex> = LazyLock::new(|| re(r"[>.,;]+$"));
    let a = ANGLE
        .captures(from)
        .map(|c| c[1].to_owned())
        .or_else(|| BARE.find(from).map(|m| m.as_str().to_owned()))
        .unwrap_or_default()
        .to_lowercase();
    TAIL.replace(&a, "").into_owned()
}

/// Which digest a sender is, by the domain of their address (subdomains count).
pub fn source_of(from: &str) -> Option<&'static str> {
    let a = address_of(from);
    let dom = a.split('@').nth(1).unwrap_or("");
    if dom.is_empty() {
        return None;
    }
    SOURCES
        .iter()
        .find(|(_, ds, _)| {
            ds.iter()
                .any(|d| dom == *d || dom.ends_with(&format!(".{d}")))
        })
        .map(|s| s.0)
}

// ---- the labelled-block reader --------------------------------------------------------------------------------------

fn label(l: &str) -> Option<&'static str> {
    Some(match l {
        "summary" | "topic" | "subject" | "headline" | "title" => "topic",
        "media outlet" | "outlet" | "publication" | "publisher" => "outlet",
        "name" | "reporter" | "writer" | "journalist" | "author" => "name",
        "email" | "respond to" | "reply to" | "contact" | "how to respond" => "reply",
        "deadline" | "due" | "due by" => "deadline",
        "query" | "details" | "request" | "description" | "questions" | "the ask" => "wants",
        "requirements" | "looking for" | "ideal source" | "who qualifies" | "criteria"
        | "sources must" => "criteria",
        "format" | "response format" => "format",
        "category" | "beat" => "skip",
        _ => return None,
    })
}

pub type Fields = HashMap<&'static str, String>;

/// `Label: value` lines (a value may run on over the next lines, until the next label). Labels match without case.
pub fn fields_of(block: &str, query_is_topic: bool) -> Fields {
    static LINE: LazyLock<Regex> =
        LazyLock::new(|| re(r"^\s*(?:\d+\)\s*)?([A-Za-z][A-Za-z ]{1,24}?)\s*:\s*(.*)$"));
    static TOP: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^\s*back to top"));
    static RULE: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*[-=*_]{3,}\s*$"));
    static MANY: LazyLock<Regex> = LazyLock::new(|| re(r"\n{3,}"));
    let mut out: Fields = HashMap::new();
    let mut cur: Option<&'static str> = None;
    for raw in block.split('\n') {
        let line = raw.trim_end();
        let m = LINE.captures(line);
        let f = m.as_ref().and_then(|c| {
            let l = c[1].trim().to_lowercase();
            if query_is_topic && l == "query" {
                Some("topic")
            } else {
                label(&l)
            }
        });
        if let (Some(f), Some(c)) = (f, &m) {
            cur = Some(f);
            let v = c[2].trim().to_owned();
            match out.get_mut(f) {
                Some(have) if !have.is_empty() => {
                    have.push('\n');
                    have.push_str(&v);
                }
                _ => {
                    out.insert(f, v);
                }
            }
            continue;
        }
        if TOP.is_match(line) || RULE.is_match(line) {
            cur = None;
            continue;
        }
        if let Some(c) = cur.filter(|c| *c != "skip") {
            let have = out.entry(c).or_default();
            have.push('\n');
            have.push_str(line.trim());
        }
    }
    for v in out.values_mut() {
        *v = MANY.replace_all(v, "\n\n").trim().to_owned();
    }
    out
}

pub fn clip(s: &str, n: usize) -> String {
    static TAIL: LazyLock<Regex> = LazyLock::new(|| re(r"\s+\S*$"));
    if len16(s) > n {
        format!("{}…", TAIL.replace(&slice16(s, n - 1), ""))
    } else {
        s.to_owned()
    }
}
pub fn one_line(s: &str) -> String {
    static WS: LazyLock<Regex> = LazyLock::new(|| re(r"\s+"));
    WS.replace_all(s, " ").trim().to_owned()
}

fn tidy(x: &str) -> String {
    static BULLET: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*(?:[-*•·]|\d+[.)])\s*"));
    static MUST: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(?:you\s+)?must\s+be\s+(?:an?\s+)?"));
    static END: LazyLock<Regex> = LazyLock::new(|| re(r"[.;]+$"));
    let a = BULLET.replace(x, "");
    let b = MUST.replace(&a, "");
    one_line(&END.replace(&b, ""))
}
/// JS `s.split(re)` for a pattern that never matches empty.
fn split_fancy(s: &str, r: &Fancy) -> Vec<String> {
    let mut out = vec![];
    let mut last = 0;
    for m in r.find_iter(s).flatten() {
        out.push(s[last..m.start()].to_owned());
        last = m.end();
    }
    out.push(s[last..].to_owned());
    out
}

/// Who qualifies, as short phrases: the requirements list, or else the "looking for / must / only" sentences of the ask.
pub fn criteria_of(req: Option<&str>, wants: &str) -> Vec<String> {
    static SPLIT1: LazyLock<Fancy> =
        LazyLock::new(|| Fancy::new(r"\n|;|(?<=\.)\s+(?=[A-Z])").expect("re"));
    static SPLIT2: LazyLock<Fancy> = LazyLock::new(|| Fancy::new(r"(?<=[.!?])\s+|\n").expect("re"));
    static ASK: LazyLock<Regex> = LazyLock::new(|| {
        re(r"(?i)\b(looking for|seeking|must|only|ideally|preferably|should be|qualif)")
    });
    let mut items: Vec<String> = vec![];
    if let Some(r) = req.filter(|r| !r.is_empty()) {
        items = split_fancy(r, &SPLIT1)
            .iter()
            .map(|x| tidy(x))
            .filter(|x| len16(x) > 2)
            .collect();
    }
    if items.is_empty() {
        items = split_fancy(wants, &SPLIT2)
            .iter()
            .filter(|s| ASK.is_match(s))
            .map(|x| tidy(x))
            .filter(|x| !x.is_empty())
            .collect();
    }
    uniq(items.iter().map(|x| cap_first(&clip(x, 140))).collect())
        .into_iter()
        .take(5)
        .collect()
}

pub fn format_of(fmt: Option<&str>, text: &str) -> &'static str {
    static INTERVIEW: LazyLock<Regex> =
        LazyLock::new(|| re(r"\b(interview|phone|call|zoom|on camera|podcast|video chat)\b"));
    static DATA: LazyLock<Regex> = LazyLock::new(|| {
        re(r"\b(data|statistics?|stats|survey|numbers|percent|benchmarks?|study|figures)\b")
    });
    let t = format!("{} {text}", fmt.unwrap_or("")).to_lowercase();
    if INTERVIEW.is_match(&t) {
        "interview"
    } else if DATA.is_match(&t) {
        "data"
    } else {
        "quote"
    }
}

// ---- deadlines ------------------------------------------------------------------------------------------------------

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];
/// US daylight time: second Sunday of March to first Sunday of November (months from 0).
fn us_dst(y: i32, m: u32, d: u32) -> bool {
    let nth = |month: u32, n: u32| {
        let first = chrono::NaiveDate::from_ymd_opt(y, month + 1, 1)
            .map_or(0, |x| x.weekday().num_days_from_sunday());
        1 + ((7 - first) % 7) + 7 * (n - 1)
    };
    let (start, end) = (nth(2, 2), nth(10, 1));
    (m > 2 && m < 10) || (m == 2 && d >= start) || (m == 10 && d < end)
}
fn offset_hours(tz: &str, y: i32, m: u32, d: u32) -> i64 {
    match tz {
        "EST" => -5,
        "EDT" => -4,
        "CST" => -6,
        "CDT" => -5,
        "MST" => -7,
        "MDT" => -6,
        "PST" => -8,
        "PDT" => -7,
        "GMT" | "UTC" => 0,
        "BST" => 1,
        "CET" => 1,
        "CEST" => 2,
        z => {
            let base = match z {
                "ET" => -5,
                "CT" => -6,
                "MT" => -7,
                _ => -8,
            };
            base + i64::from(us_dst(y, m, d))
        }
    }
}
/// `Date.UTC(y, mo, d, hh, mm)` (a day past the month's end rolls over, as JavaScript's).
fn utc(y: i32, mo: u32, d: u32, hh: u32, mm: u32) -> Option<i64> {
    let first = chrono::NaiveDate::from_ymd_opt(y, mo + 1, 1)?;
    let day = first.checked_add_days(chrono::Days::new(u64::from(d) - 1))?;
    Some(day.and_hms_opt(hh, mm, 0)?.and_utc().timestamp_millis())
}

/// A deadline as an ISO time. No zone: US Eastern. No time: end of that day. No year: the digest's year, or next year
/// if that date had already passed by more than a week.
pub fn parse_deadline(s: &str, received_ms: i64) -> Option<String> {
    static ISO: LazyLock<Regex> = LazyLock::new(|| re(r"\b(20\d\d)-(\d{1,2})-(\d{1,2})\b"));
    static MD: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?i)\b(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\.?\s+(\d{1,2})(?:st|nd|rd|th)?\b(?:\s+(20\d\d))?",
        )
    });
    static DM: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?i)\b(\d{1,2})(?:st|nd|rd|th)?\s+(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\b(?:\s+(20\d\d))?",
        )
    });
    static TM1: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)\b(\d{1,2})(?::(\d{2}))?\s*(am|pm|a\.m\.|p\.m\.)"));
    static TM2: LazyLock<Regex> = LazyLock::new(|| re(r"\b(\d{1,2}):(\d{2})\b"));
    static TZ: LazyLock<Regex> = LazyLock::new(|| {
        re(r"\b(EST|EDT|ET|CST|CDT|CT|MST|MDT|MT|PST|PDT|PT|GMT|UTC|BST|CET|CEST)\b")
    });
    let t = format!(" {} ", s.replace(',', " "));
    let (y, mo, d): (Option<i32>, i64, i64);
    let month = |m: &str| {
        let m = m.to_lowercase();
        MONTHS
            .iter()
            .position(|x| m.starts_with(x))
            .map_or(-1, |i| i as i64)
    };
    if let Some(c) = ISO.captures(&t) {
        y = c[1].parse().ok();
        mo = c[2].parse::<i64>().ok()? - 1;
        d = c[3].parse().ok()?;
    } else if let Some(c) = MD.captures(&t) {
        mo = month(&c[1]);
        d = c[2].parse().ok()?;
        y = c.get(3).and_then(|x| x.as_str().parse().ok());
    } else {
        let c = DM.captures(&t)?;
        mo = month(&c[2]);
        d = c[1].parse().ok()?;
        y = c.get(3).and_then(|x| x.as_str().parse().ok());
    }
    if !(0..=11).contains(&mo) || !(1..=31).contains(&d) {
        return None;
    }
    let (mo, d) = (mo as u32, d as u32);
    let (mut hh, mut mm) = (23u32, 59u32);
    let tm = TM1.captures(&t).or_else(|| TM2.captures(&t));
    if let Some(c) = tm {
        hh = c[1].parse().ok()?;
        mm = c.get(2).map_or(Ok(0), |x| x.as_str().parse()).ok()?;
        let ap = c.get(3).map_or(String::new(), |x| {
            x.as_str().to_lowercase().replace('.', "")
        });
        if ap == "pm" && hh < 12 {
            hh += 12;
        }
        if ap == "am" && hh == 12 {
            hh = 0;
        }
        if hh > 23 || mm > 59 {
            return None;
        }
    }
    let tz = TZ.captures(&t).map_or("ET".to_owned(), |c| c[1].to_owned());
    let make =
        |yr: i32| utc(yr, mo, d, hh, mm).map(|ms| ms - offset_hours(&tz, yr, mo, d) * 3_600_000);
    let at = if let Some(yr) = y {
        make(yr)?
    } else {
        let yr = chrono::Utc
            .timestamp_millis_opt(received_ms)
            .single()?
            .year();
        let a = make(yr)?;
        if a < received_ms - 7 * 86_400_000 {
            make(yr + 1)?
        } else {
            a
        }
    };
    Some(super::util::iso_ms(at))
}

// ---- one request out of one block -----------------------------------------------------------------------------------

static EMAIL: LazyLock<Regex> =
    LazyLock::new(|| re(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}"));

fn from_fields(f: &Fields, received_ms: i64) -> Option<Parsed> {
    static PAREN: LazyLock<Regex> = LazyLock::new(|| re(r"\s*\([^)]*\)\s*$"));
    static ANON: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^anonymous$"));
    let g = |k: &str| f.get(k).map(String::as_str);
    let wants = clip(&one_line(g("wants").unwrap_or("")), 900);
    let reply = g("reply")
        .and_then(|r| EMAIL.find(r))
        .map(|m| m.as_str().to_lowercase())
        .unwrap_or_default();
    let t = one_line(&PAREN.replace(g("topic").unwrap_or(""), ""));
    let topic = clip(
        if t.is_empty() {
            clip(&one_line(&wants), 120)
        } else {
            t
        }
        .as_str(),
        200,
    );
    if reply.is_empty() || (wants.is_empty() && topic.is_empty()) {
        return None;
    }
    let outlet = clip(&one_line(g("outlet").unwrap_or("")), 120);
    let mut journalist = one_line(g("name").unwrap_or(""));
    if !outlet.is_empty() && journalist.to_lowercase().ends_with(&outlet.to_lowercase()) {
        let keep = len16(&journalist).saturating_sub(len16(&outlet));
        journalist = slice16(&journalist, keep).trim().to_owned();
    }
    if ANON.is_match(&journalist) {
        journalist = String::new();
    }
    let crit = g("criteria");
    Some(Parsed {
        criteria: criteria_of(crit, &wants),
        format: format_of(g("format"), &format!("{wants} {}", crit.unwrap_or(""))).into(),
        wants: if wants.is_empty() {
            topic.clone()
        } else {
            wants
        },
        topic,
        outlet: if outlet.is_empty() {
            "Not named".into()
        } else {
            outlet
        },
        journalist: clip(&journalist, 120),
        deadline: g("deadline")
            .filter(|d| !d.is_empty())
            .and_then(|d| parse_deadline(d, received_ms)),
        reply_to: reply,
    })
}

/// Split on rule lines (---, ***, ===).
fn by_rules(text: &str) -> Vec<&str> {
    static RULES: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^\s*[-=*_]{3,}\s*$"));
    RULES.split(text).collect()
}
fn generic(text: &str, rec: i64) -> Vec<Parsed> {
    by_rules(text)
        .iter()
        .filter_map(|b| from_fields(&fields_of(b, false), rec))
        .collect()
}
/// HARO: each query starts "N) Summary:" (the INDEX repeats those lines without fields, so they drop out).
fn haro(text: &str, rec: i64) -> Vec<Parsed> {
    static AT: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*\d+\)\s*Summary:"));
    let mut cuts = vec![0];
    for (i, _) in text.match_indices('\n') {
        let p = i + 1;
        if p < text.len() && AT.is_match(&text[p..]) {
            cuts.push(p);
        }
    }
    cuts.push(text.len());
    cuts.windows(2)
        .filter_map(|w| from_fields(&fields_of(&text[w[0]..w[1]], false), rec))
        .collect()
}
fn b2b(text: &str, rec: i64) -> Vec<Parsed> {
    static QS: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?im)^\s*Questions:\s*\n([\s\S]*?)(?:\n\s*\n|$)"));
    let mut f = fields_of(text, false);
    if let Some(qs) = QS.captures(text).map(|c| c[1].to_owned()) {
        let head = slice16(qs.trim(), 20);
        let w = f.get("wants").cloned().unwrap_or_default();
        if !w.contains(&head) {
            f.insert(
                "wants",
                if w.is_empty() {
                    qs
                } else {
                    format!("{w}\n{qs}")
                },
            );
        }
    }
    match from_fields(&f, rec) {
        Some(one) => vec![one],
        None => generic(text, rec),
    }
}

/// Every request in one digest. The source's own parser first; if it finds nothing, the generic reader.
pub fn parse_digest(source: Option<&str>, text: &str, received_ms: i64) -> Vec<Parsed> {
    let clean = text
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\u{a0}', " ");
    let mut out = match source {
        Some("HARO") => haro(&clean, received_ms),
        Some("Source of Sources") => by_rules(&clean)
            .iter()
            .filter_map(|b| from_fields(&fields_of(b, true), received_ms))
            .collect(),
        Some("Help a B2B Writer") => b2b(&clean, received_ms),
        _ => vec![],
    };
    if out.is_empty() {
        out = generic(&clean, received_ms);
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|r| seen.insert(format!("{}|{}", r.reply_to, r.topic)));
    out
}

/// Plain text from an HTML body (for mail that arrives without a text part).
pub fn html_to_text(html: &str) -> String {
    static SCRIPT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<script[\s\S]*?</script>"));
    static STYLE: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<style[\s\S]*?</style>"));
    static BR: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)<br\s*/?>"));
    static BLOCK: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)</(p|div|li|tr|h\d)>"));
    static TAG: LazyLock<Regex> = LazyLock::new(|| re(r"<[^>]+>"));
    let a = SCRIPT.replace_all(html, "");
    let a = STYLE.replace_all(&a, "");
    let a = BR.replace_all(&a, "\n");
    let a = BLOCK.replace_all(&a, "\n");
    TAG.replace_all(&a, "")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&quot;", "\"")
}

/// Links in a non-request email from a known source (a sign-up confirmation, say): https only, at most three.
pub fn links_of(text: &str) -> Vec<String> {
    static LINK: LazyLock<Regex> = LazyLock::new(|| re(r#"https://[^\s<>"')\]]+"#));
    uniq(
        LINK.find_iter(text)
            .map(|m| m.as_str().to_owned())
            .collect(),
    )
    .into_iter()
    .take(3)
    .collect()
}
