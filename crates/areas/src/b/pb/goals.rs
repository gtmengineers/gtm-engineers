//! Goal playbooks (the app's `lib/goals.ts`): a goal with a budget and a date (followers, ads, influencer prices,
//! revenue, meetings, or any other goal) → is it possible → a plan a person approves → a daily review with moves.
use super::{
    DAY_MS, cap_first, date_utc, days_between, fmt, iso_day, jmax, jmin, len16, make_ms, money,
    ms_of, n, num_at, obj, parse_float, parse_ms, parts, s, seeded, str_at, tru,
};
use crate::toolkit::js;
use chrono::{DateTime, Utc};
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

/// `num`: "2.5k", "40" → a whole number (first number in the text, k or m after it).
fn num(text: &str) -> f64 {
    let t = text.replace(',', "");
    let Some(c) = rx!(r"([\d.]+)\s*(k|m)?\b", "i").captures(&t) else {
        return 0.;
    };
    let v = parse_float(&c[1]);
    let u = c.get(2).map(|m| m.as_str().to_lowercase());
    js::round(match u.as_deref() {
        Some("k") => v * 1000.,
        Some("m") => v * 1e6,
        _ => v,
    })
}

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

/// "2027-06-30" → "Jun 30, 2027" ("Jun 30" in the year of `now`; the app reads the clock for that year).
pub fn short_date(iso: &str, now: DateTime<Utc>) -> String {
    let p: Vec<f64> = iso
        .split('-')
        .map(|x| js::to_number(&Value::String(x.to_owned())))
        .collect();
    let y = p.first().copied().unwrap_or(f64::NAN);
    let m = p.get(1).copied().unwrap_or(1.);
    let d = p.get(2).copied();
    let mon = MONTHS
        .get((m - 1.) as usize)
        .filter(|_| m >= 1.)
        .copied()
        .unwrap_or("");
    let day = d.map_or_else(|| "undefined".to_owned(), js::num_str);
    let this_year = parts(ms_of(now)).0;
    let year = if y == this_year {
        String::new()
    } else {
        format!(", {}", js::num_str(y))
    };
    format!("{}{day}{year}", cap_first(mon) + " ")
}

/// "by June 30" · "by 30 Jun 2027" · "in 90 days" · "in 3 months" · "this quarter" → a date; none → None.
fn date_in(text: &str, now: f64) -> Option<String> {
    let t = text.to_lowercase();
    if let Some(m) = rx!(
        r"\bby\s+(?:the\s+)?(?:(\d{1,2})\s+)?([a-z]{3,9})\.?(?:\s+(\d{1,2}))?(?:,?\s+(\d{4}))?",
        ""
    )
    .captures(&t)
    {
        let mon = js::slice(&m[2], 3);
        if let Some(mi) = MONTHS.iter().position(|x| *x == mon) {
            let day = m
                .get(1)
                .or(m.get(3))
                .map_or(28., |x| x.as_str().parse().unwrap_or(f64::NAN));
            let year_said = m
                .get(4)
                .map(|x| x.as_str().parse::<f64>().unwrap_or(f64::NAN));
            let mut y = year_said.unwrap_or_else(|| parts(now).0);
            let mut d = date_utc(y, mi as f64, day);
            if year_said.is_none() && d < now {
                y += 1.;
                let (_, mo, da, tt) = parts(d);
                d = make_ms(y, mo, da, tt);
            }
            return Some(iso_day(d));
        }
    }
    if let Some(r) = rx!(
        r"\b(?:in|over|for)\s+(?:the\s+next\s+)?(\d+|a|one|two|three|six)\s+(day|week|month)s?\b",
        ""
    )
    .captures(&t)
    {
        let k = match &r[1] {
            "a" | "one" => 1.,
            "two" => 2.,
            "three" => 3.,
            "six" => 6.,
            x => x.parse().unwrap_or(f64::NAN),
        };
        let (y, mo, da, tt) = parts(now);
        let d = if &r[2] == "month" {
            make_ms(y, mo + k, da, tt)
        } else {
            make_ms(y, mo, da + k * if &r[2] == "day" { 1. } else { 7. }, tt)
        };
        return Some(iso_day(d));
    }
    if let Some(q) = rx!(
        r"\b(this|next)\s+(quarter|year)\b|\bby\s+(?:the\s+)?end\s+of\s+(?:the\s+)?(quarter|year)\b",
        ""
    )
    .captures(&t)
    {
        let unit = q.get(2).or(q.get(3)).map_or("", |x| x.as_str());
        let next = q.get(1).is_some_and(|x| x.as_str() == "next");
        let (y, mo, _, _) = parts(now);
        if unit == "year" {
            return Some(format!(
                "{}-12-31",
                js::num_str(y + if next { 1. } else { 0. })
            ));
        }
        let q_end = (mo / 3.).floor() * 3. + 3. + if next { 3. } else { 0. };
        return Some(iso_day(date_utc(y, q_end, 0.)));
    }
    None
}

/// The goal in the customer's words, with its check when it can be checked; None for people playbooks.
pub fn read_goal(text: &str, now: DateTime<Utc>) -> Option<Value> {
    let mut g = read_goal_words(text, ms_of(now))?;
    if let Some(c) = check_goal(&g, now) {
        g["check"] = c;
    }
    Some(g)
}

/// "a million", "half a million", "two hundred thousand" → digits the reader takes.
fn spelled(text: &str) -> String {
    let t = text.to_lowercase();
    let t = rx!(r"\bhalf an? ", "").replace_all(&t, "0.5 ");
    let t = rx!(r"\b(an?|one)\s+(hundred|thousand|million|billion)\b", "")
        .replace_all(&t, |c: &regex::Captures| format!("1 {}", &c[2]));
    let small = [
        "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    ];
    let t = rx!(r"\b(two|three|four|five|six|seven|eight|nine|ten)\b", "").replace_all(
        &t,
        |c: &regex::Captures| {
            let i = small.iter().position(|x| *x == &c[0]).unwrap_or(0);
            (i + 2).to_string()
        },
    );
    rx!(r"(\d+(?:\.\d+)?)\s+hundred\s+thousand\b", "")
        .replace_all(&t, |c: &regex::Captures| {
            let v = js::to_number(&Value::String(c[1].to_owned()));
            format!("{} thousand", js::num_str(v * 100.))
        })
        .into_owned()
}
/// "$10M", "10 million", "2.5m", "$40k", "half a million" → a whole number (0 when there's none).
pub fn amount(text: &str) -> f64 {
    let t = spelled(text).replace(',', "");
    let Some(m) = rx!(r"([\d.]+)\s*(k|thousand|mm|m|million|bn|b|billion)?\b", "i").captures(&t)
    else {
        return 0.;
    };
    let u = m
        .get(2)
        .map_or(String::new(), |x| x.as_str().to_lowercase());
    let mult = match u.as_str() {
        "k" | "thousand" => 1e3,
        "m" | "mm" | "million" => 1e6,
        "b" | "bn" | "billion" => 1e9,
        _ => 1.,
    };
    js::round(parse_float(&m[1]) * mult)
}

/// The builder's labelled answers ("Budget: $50,000"); the last one said wins.
#[derive(Default)]
struct Fields {
    budget: Option<String>,
    by: Option<String>,
    start: Option<String>,
    deal_size: Option<String>,
    target: Option<String>,
    handles: Option<String>,
}
const LABELS: [(&str, &str); 6] = [
    ("budget", "Budget"),
    ("by", "Target date"),
    ("start", "Starting point"),
    ("dealSize", "Deal size"),
    ("target", "Target"),
    ("handles", "Accounts"),
];
fn label(k: &str) -> &'static str {
    LABELS.iter().find(|(x, _)| *x == k).map_or("", |(_, l)| *l)
}
fn fields(text: &str) -> (String, Fields) {
    let mut f = Fields::default();
    let mut rest: Vec<&str> = vec![];
    for (i, line) in text.split('\n').enumerate() {
        // A later line that changes a number in words ("make it 10", "move the date to August"). The app's lookahead
        // after "it" (`(?=\$?\d|by\s)`) is folded into the value's first characters here.
        if i > 0 && !line.contains(':')
            && let Some(c) = rx!(
                r"^\s*(?:please\s+)?(?:change|set|make|move|update)\s+(?:(?:the\s+)?(target|goal|number|date|deadline|budget)\s+(?:to\s+|is\s+)?(.+?)|it\s+(?:to\s+)?((?:\$?\d|by\s).*?))\s*\.?\s*$",
                "i"
            )
            .captures(line)
            {
                let v = c.get(2).or(c.get(3)).map_or("", |x| x.as_str()).to_owned();
                let k = c.get(1).map_or(String::new(), |x| x.as_str().to_lowercase());
                if k == "budget" || v.starts_with('$') {
                    f.budget = Some(v);
                    continue;
                }
                if k == "date" || k == "deadline" || rx!(r"^by\s", "i").is_match(&v) {
                    f.by = Some(rx!(r"^by\s+", "i").replace(&v, "").into_owned());
                    continue;
                }
                if v.chars().any(|c| c.is_ascii_digit()) {
                    f.target = Some(v);
                    continue;
                }
            }
        let Some(m) = rx!(
            r"^\s*(budget|target date|starting point|deal size|target|accounts)\s*:\s*(.+?)\s*\.?\s*$",
            "i"
        )
        .captures(line) else {
            rest.push(line);
            continue;
        };
        let said = m[1].to_lowercase();
        let v = Some(m[2].to_owned());
        match LABELS
            .iter()
            .find(|(_, l)| l.to_lowercase() == said)
            .map_or("", |(k, _)| *k)
        {
            "budget" => f.budget = v,
            "by" => f.by = v,
            "start" => f.start = v,
            "dealSize" => f.deal_size = v,
            "target" => f.target = v,
            _ => f.handles = v,
        }
    }
    (rest.join("\n"), f)
}

/// A "Target date:" answer → a date ("in 12 months", "June 30", "next year", "2027-06-30").
fn field_date(v: &str, now: f64) -> Option<String> {
    let t = js::trim(v);
    if rx!(r"^\d{4}-\d\d-\d\d$", "").is_match(t) {
        return Some(t.to_owned());
    }
    let phrase = if rx!(r"^(by|in|over|for|this|next|end)\b", "i").is_match(t) {
        v.to_owned()
    } else {
        format!("by {v}")
    };
    date_in(&phrase, now).or_else(|| date_in(v, now))
}

fn has_digit(s: &str) -> bool {
    s.chars().any(|c| c.is_ascii_digit())
}

fn read_goal_words(text: &str, now: f64) -> Option<Value> {
    let (rest, f) = fields(text);
    let mut g = read_goal_free(&rest, now)?;
    // An answer with no number in it leaves the question open, except "none" for a budget.
    let ok = |v: &Option<String>| v.as_deref().is_some_and(|x| has_digit(&spelled(x)));
    if let Some(b) = &f.budget {
        if rx!(r"^(none|no)\b", "i").is_match(b) {
            g["budget"] = json!(0);
        } else if ok(&f.budget) {
            g["budget"] = js::jnum(amount(b));
        }
    }
    if let Some(d) =
        f.by.as_deref()
            .filter(|x| !x.is_empty())
            .and_then(|x| field_date(x, now))
    {
        g["by"] = json!(d);
    }
    if ok(&f.start) || rx!(r"^(none|no|zero)\b", "i").is_match(f.start.as_deref().unwrap_or("x")) {
        g["start"] = js::jnum(amount(f.start.as_deref().unwrap_or("0")));
    }
    if let Some(d) = &f.deal_size
        && ok(&f.deal_size)
        && tru(amount(d))
    {
        g["dealSize"] = js::jnum(amount(d));
    }
    if g["kind"] == "followers" {
        let h = read_handles(&format!("{rest}\n{}", f.handles.as_deref().unwrap_or("")));
        if h.as_object().is_some_and(|m| !m.is_empty()) {
            g["handles"] = h;
        } else if f
            .handles
            .as_deref()
            .is_some_and(|x| rx!(r"^(none|skip|no)\b", "i").is_match(x))
        {
            g["handles"] = json!("none");
        }
    }
    if let Some(ft) = &f.target {
        let k = amount(ft);
        let target = num_at(&g, "target").unwrap_or(f64::NAN);
        if tru(k)
            && g["kind"] == "custom"
            && k != target
            && let Some(what) = str_at(&g, "what").filter(|w| !w.is_empty())
        {
            let w = replace_number(what, &js::num_str(target), &fmt(k));
            g["what"] = json!(w);
        }
        if tru(k) {
            g["target"] = js::jnum(k);
        }
        if g["kind"] == "revenue" && rx!(r"pipeline", "i").is_match(ft) {
            g["unit"] = json!("pipeline");
        }
    }
    Some(g)
}

/// The first `lit` not inside a longer number (the app's `(?<![\d.,])lit(?![\d.,])`), replaced.
fn replace_number(text: &str, lit: &str, with: &str) -> String {
    let near = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit() || c == '.' || c == ',');
    for (i, _) in text.char_indices() {
        if !text[i..].starts_with(lit) || lit.is_empty() {
            continue;
        }
        let before = text[..i].chars().next_back();
        let after = text[i + lit.len()..].chars().next();
        if !near(before) && !near(after) {
            return format!("{}{with}{}", &text[..i], &text[i + lit.len()..]);
        }
    }
    text.to_owned()
}

/// The last match of a regex in `t` (`[...t.matchAll(re)].at(-1)`).
fn last<'t>(re: &regex::Regex, t: &'t str) -> Option<regex::Captures<'t>> {
    re.captures_iter(t).last()
}

const AMT: &str = r"\$?\s?([\d][\d,.]*\s*(?:k|thousand|mm|m|million|bn|b|billion)?)";

fn read_goal_free(text: &str, now: f64) -> Option<Value> {
    let t = text.to_lowercase();
    // A change in words is added under the old words: the last amount said wins ("make it 80k").
    let budget = last(rx!(r"\$\s?([\d,.]+\s*k?)", ""), &t).map(|b| num(&b[1]));
    let budget = budget.filter(|b| tru(*b));
    let by = date_in(text, now);
    let mut nets: Vec<&str> = vec![];
    if rx!(r"\b(x|twitter)\b", "").is_match(&t) {
        nets.push("X");
    }
    if rx!(r"\blinkedin\b", "").is_match(&t) {
        nets.push("LinkedIn");
    }
    if rx!(r"\binstagram\b", "").is_match(&t) {
        nets.push("Instagram");
    }
    if rx!(r"\b(influencers?|creators?|kols?)\b", "").is_match(&t)
        && rx!(
            r"\b(price|pricing|rates?|cost|quote|repost|retweet|launch)",
            ""
        )
        .is_match(&t)
    {
        let people = last(
            rx!(r"([\d,.]+\s*k?)\s*(people|influencers|creators|names)", ""),
            &t,
        );
        let channels = if nets.is_empty() { vec!["X"] } else { nets };
        return Some(obj(vec![
            ("kind", s("influencers")),
            ("target", n(people.map_or(1000., |p| num(&p[1])))),
            ("unit", s("people asked for a price")),
            ("budget", budget.and_then(n)),
            ("by", by.and_then(s)),
            ("channels", Some(json!(channels))),
        ]));
    }
    if let Some(f) = last(rx!(r"([\d,.]+\s*[km]?)\s*(?:new\s+)?followers?", ""), &t) {
        let channels = if nets.is_empty() {
            vec!["X", "LinkedIn", "Instagram"]
        } else {
            nets
        };
        return Some(obj(vec![
            ("kind", s("followers")),
            ("target", n(num(&f[1]))),
            ("unit", s("followers")),
            ("budget", budget.and_then(n)),
            ("by", by.and_then(s)),
            ("channels", Some(json!(channels))),
        ]));
    }
    // Revenue and pipeline: the amount said with the revenue word is the target; with spend words, the budget.
    static REV1: LazyLock<regex::Regex> = LazyLock::new(|| {
        crate::search::jre(
            &format!(
                r"{AMT}\s*(?:in\s+|of\s+|new\s+|more\s+|annual\s+|a year in\s+)*(revenue|arr|mrr|bookings|sales|pipeline)\b"
            ),
            "",
        )
    });
    static REV2: LazyLock<regex::Regex> = LazyLock::new(|| {
        crate::search::jre(
            &format!(r"\b(revenue|arr|bookings|pipeline)\s+(?:of|to|at)\s+{AMT}"),
            "",
        )
    });
    static SPEND1: LazyLock<regex::Regex> = LazyLock::new(|| {
        crate::search::jre(
            &format!(
                r"(?:spend|budget(?:\s+of)?|invest|willing to put)\s+(?:up to\s+|about\s+)?{AMT}"
            ),
            "",
        )
    });
    static SPEND2: LazyLock<regex::Regex> = LazyLock::new(|| {
        crate::search::jre(
            &format!(r"{AMT}\s+(?:budget|to spend|for marketing|for ads|marketing budget)"),
            "",
        )
    });
    if let Some(rev) = last(&REV1, &t).or_else(|| last(&REV2, &t)) {
        let g1 = rev.get(1).map_or("", |x| x.as_str());
        let g2 = rev.get(2).map_or("", |x| x.as_str());
        let lettered = |x: &str| x.chars().any(|c| c.is_ascii_lowercase());
        let word = if !g2.is_empty() && lettered(g2) {
            g2
        } else {
            g1
        };
        let amt = amount(if lettered(g1) && !has_digit(g1) {
            g2
        } else {
            g1
        });
        if amt >= 1000. {
            let sp = last(&SPEND1, &t).or_else(|| last(&SPEND2, &t));
            let unit = if rx!(r"\bpipeline\b", "").is_match(word) {
                "pipeline"
            } else {
                "revenue"
            };
            return Some(obj(vec![
                ("kind", s("revenue")),
                ("target", n(amt)),
                ("unit", s(unit)),
                ("budget", sp.and_then(|x| n(amount(&x[1])))),
                ("by", by.and_then(s)),
                ("channels", Some(json!([]))),
            ]));
        }
    }
    if let Some(mt) = last(
        rx!(
            r"([\d,]+)\s+(?:new\s+|qualified\s+|sales\s+)?(?:meetings|demos booked|sales calls)\b",
            ""
        ),
        &t,
    ) {
        let sp = last(
            rx!(
                r"(?:spend|budget(?:\s+of)?|invest)\s+(?:up to\s+)?\$\s?([\d,.]+\s*k?)",
                ""
            ),
            &t,
        )
        .or_else(|| last(rx!(r"\$\s?([\d,.]+\s*k?)\s+(?:budget|to spend)", ""), &t));
        let b = match sp {
            Some(sp) => Some(num(&sp[1])),
            None => budget,
        };
        return Some(obj(vec![
            ("kind", s("meetings")),
            ("target", n(num(&mt[1]))),
            ("unit", s("meetings")),
            ("budget", b.and_then(n)),
            ("by", by.and_then(s)),
            ("channels", Some(json!([]))),
        ]));
    }
    if let Some(b) = budget
        && rx!(
            r"\b(ads?|google|meta|facebook|campaigns?|keywords?|remarketing|retargeting|ppc)\b",
            ""
        )
        .is_match(&t)
    {
        let conv = rx!(
            r"([\d,]+)\s*(conversions?|leads?|sign-?ups?|demos?|trials?|downloads?)",
            ""
        )
        .captures(&t);
        let mut ch: Vec<&str> = vec![];
        if rx!(r"\bgoogle\b|\bkeywords?\b|\bsearch\b", "").is_match(&t) {
            ch.push("Google");
        }
        if rx!(r"\b(meta|facebook|instagram)\b", "").is_match(&t) {
            ch.push("Meta");
        }
        if rx!(r"\blinkedin\b", "").is_match(&t) {
            ch.push("LinkedIn");
        }
        let d = by.unwrap_or_else(|| {
            let (y, mo, da, tt) = parts(now);
            iso_day(make_ms(y, mo, da + 30., tt))
        });
        let (target, unit) = match &conv {
            Some(c) => (
                num(&c[1]),
                format!("{}s", rx!(r"s$", "").replace(&c[2], "")),
            ),
            None => (jmax(10., js::round(b / 50.)), "conversions".to_owned()),
        };
        let channels = if ch.is_empty() {
            vec!["Google", "Meta"]
        } else {
            ch
        };
        return Some(obj(vec![
            ("kind", s("ads")),
            ("target", n(target)),
            ("unit", s(unit)),
            ("budget", n(b)),
            ("by", s(d)),
            ("channels", Some(json!(channels))),
        ]));
    }
    any_goal(text, by, budget)
}

const GOAL_WORDS: &str = r"^\s*(?:(?:our|my|the) goal(?: is)?(?: to)?:?|goal:|(?:we|i) (?:want|need|would like|'d like) to|help (?:us|me) to?|let's)?\s*(get|reach|hit|grow|launch|land|win|book|sign|be|become|appear|rank|double|triple|increase|reduce|cut|run|host|publish|expand|enter|break into|go|build|generate|drive|create|start|close|earn|achieve|secure|collect|gather|have|make)\b";

/// Any other goal: goal words, then what it counts ("20 podcast appearances") or a plain outcome ("launch in
/// Germany"). Step lists and people playbooks are not goals.
fn any_goal(text: &str, by: Option<String>, budget: Option<f64>) -> Option<Value> {
    let first = js::trim(text.split('\n').next().unwrap_or(""));
    let numbered = text
        .split('\n')
        .filter(|l| rx!(r"^\s*\d+[.)]\s", "").is_match(l))
        .count();
    if !rx!(GOAL_WORDS, "i").is_match(first)
        || rx!(
            r"linkedin\.com\/|\b(visit(ing|ors)? (our|my) (site|website)|changed jobs?|job changes?|engagers|likers|commenters)\b",
            "i"
        )
        .is_match(text)
        || numbered >= 3
    {
        return None;
    }
    let what = rx!(r"\s+", "").replace_all(first, " ");
    let what = js::slice(&rx!(r"[.!]+$", "").replace(&what, ""), 140);
    // The first count that isn't money or a year. The app's `(?<![$\d.,])` is checked by hand on each match.
    let re = rx!(
        r"(\d[\d,]*(?:\.\d+)?)\s*(k|m)?\b\s+((?:[a-z][a-z0-9'-]*\s*){1,4})",
        "i"
    );
    let (mut target, mut unit) = (1., "done".to_owned());
    let mut pos = 0;
    while let Some(m) = re.captures_at(first, pos) {
        let whole = m.get(0).map_or(0..0, |x| x.range());
        let before = first[..whole.start].chars().next_back();
        if before.is_some_and(|c| c == '$' || c.is_ascii_digit() || c == '.' || c == ',') {
            pos = whole.start
                + first[whole.start..]
                    .chars()
                    .next()
                    .map_or(1, char::len_utf8);
            continue;
        }
        pos = whole.end.max(whole.start + 1);
        let k = num(&format!("{}{}", &m[1], m.get(2).map_or("", |x| x.as_str())));
        if !tru(k) || ((1900. ..=2100.).contains(&k) && m.get(2).is_none()) {
            continue;
        }
        let mut kept: Vec<&str> = vec![];
        for w in js::trim(&m[3]).split(js::is_ws).filter(|w| !w.is_empty()) {
            let stop = rx!(
                r"^(by|in|on|at|for|before|within|per|a|an|the|this|next|from|to|and|or|with|each|every|of)$",
                "i"
            )
            .is_match(w);
            let month = MONTHS.contains(&js::slice(w, 3).to_lowercase().as_str());
            if stop || (month && !kept.is_empty()) {
                break;
            }
            kept.push(w);
        }
        if kept.is_empty()
            || rx!(r"^(days?|weeks?|months?|years?|quarters?|percent|%)$", "i").is_match(kept[0])
        {
            continue;
        }
        target = k;
        unit = kept.join(" ");
        break;
    }
    Some(obj(vec![
        ("kind", s("custom")),
        ("what", s(what)),
        ("target", n(target)),
        ("unit", s(unit)),
        ("budget", budget.and_then(n)),
        ("by", by.and_then(s)),
        ("channels", Some(json!([]))),
    ]))
}

fn target_of(g: &Value) -> f64 {
    num_at(g, "target").unwrap_or(f64::NAN)
}
fn kind_of(g: &Value) -> &str {
    str_at(g, "kind").unwrap_or("")
}
fn unit_of(g: &Value) -> String {
    js::tpl(&g["unit"])
}
fn channels_of(g: &Value) -> Vec<String> {
    g["channels"]
        .as_array()
        .map(|a| a.iter().map(js::tpl).collect())
        .unwrap_or_default()
}
/// `g.by` when it's said (a non-empty string).
fn by_of(g: &Value) -> Option<&str> {
    str_at(g, "by").filter(|b| !b.is_empty())
}

/// The goal's name: "Grow to 50k followers by Jun 30", "Reach $10M in revenue".
pub fn goal_name(g: &Value, now: DateTime<Utc>) -> String {
    let target = target_of(g);
    let by = |g: &Value| by_of(g).map_or(String::new(), |b| format!(" by {}", short_date(b, now)));
    match kind_of(g) {
        "followers" => {
            let t = if target >= 1000. {
                format!(
                    "{}k",
                    js::num_str(js::to_number(&json!(js::to_fixed(target / 1000., 1))))
                )
            } else {
                js::num_str(target)
            };
            format!("Grow to {t} followers{}", by(g))
        }
        "ads" => format!(
            "Get more from {} in {} ads",
            money(num_at(g, "budget").unwrap_or(0.)),
            channels_of(g).join(" + ")
        ),
        "revenue" => format!("Reach {} in {}{}", short_dollars(target), unit_of(g), by(g)),
        "meetings" => format!("Book {} meetings{}", fmt(target), by(g)),
        "custom" => {
            let what = str_at(g, "what").unwrap_or("Your goal");
            let w = rx!(
                r"^(?:(?:our|my|the) goal(?: is)?(?: to)?:?|goal:|(?:we|i) (?:want|need|would like|'d like) to|help (?:us|me) to?|let's)\s*",
                "i"
            )
            .replace(what, "");
            let k = cap_first(&w);
            if len16(&k) > 60 {
                format!("{}…", rx!(r"\s+\S*$", "").replace(&js::slice(&k, 58), ""))
            } else {
                k
            }
        }
        _ => "Find influencers for a launch".to_owned(),
    }
}
/// A goal's number as people say it: money for revenue, a count otherwise.
pub fn goal_num(g: &Value, k: f64) -> String {
    if kind_of(g) == "revenue" {
        money(k)
    } else {
        fmt(k)
    }
}
/// `short$`: "$10M", "$2.5k", "$40k", "$900".
pub fn short_dollars(k: f64) -> String {
    let one = |x: f64, p: usize| js::num_str(js::to_number(&json!(js::to_fixed(x, p))));
    if k >= 1e9 {
        format!("${}B", one(k / 1e9, 1))
    } else if k >= 1e6 {
        format!("${}M", one(k / 1e6, 1))
    } else if k >= 1e3 {
        format!("${}k", one(k / 1e3, if k < 1e4 { 1 } else { 0 }))
    } else {
        money(k)
    }
}
/// The goal in one line: "50,000 followers · from 4,000 · by Jun 30 · $2,000 budget · X · LinkedIn".
pub fn goal_line(g: &Value, now: DateTime<Utc>) -> String {
    let kind = kind_of(g);
    let target = target_of(g);
    let mut parts: Vec<String> = vec![];
    if !(kind == "custom" && unit_of(g) == "done") {
        parts.push(if kind == "revenue" {
            format!("{} {}", short_dollars(target), unit_of(g))
        } else {
            format!("{} {}", fmt(target), unit_of(g))
        });
    }
    if let Some(st) = num_at(g, "start").filter(|x| tru(*x)) {
        parts.push(format!(
            "from {}",
            if kind == "revenue" {
                short_dollars(st)
            } else {
                fmt(st)
            }
        ));
    }
    if let Some(b) = by_of(g) {
        parts.push(format!("by {}", short_date(b, now)));
    }
    if let Some(b) = num_at(g, "budget").filter(|x| tru(*x)) {
        parts.push(if kind == "ads" {
            format!("{} to spend", money(b))
        } else {
            format!("{} budget", money(b))
        });
    }
    let ch = channels_of(g).join(" · ");
    if !ch.is_empty() {
        parts.push(ch);
    }
    parts.join(" · ")
}

/// The steps a goal of each kind runs: `{ revenue, meetings, custom, followers, ads, influencers }`, each a list of
/// `{ id, agent, label, often, cost?, can, note? }`.
pub static GOAL_STEPS: LazyLock<Value> = LazyLock::new(|| {
    let rev = json!([
        { "id": "g.rev.math", "agent": "chief", "label": "Work back from the goal: deals, meetings and accounts needed", "often": "Once, then monthly", "can": "yes", "note": "From your deal size and the usual B2B rates; your CRM's own rates once connected" },
        { "id": "g.rev.accounts", "agent": "outbound", "label": "Find the accounts and people that fit your ICPs", "often": "Weekly", "cost": "$0.40 a person found", "can": "yes", "note": "Accounts showing buying signals first" },
        { "id": "g.rev.outbound", "agent": "outbound", "label": "Outbound to them: emails and LinkedIn to-dos", "often": "Daily", "can": "yes", "note": "Each email waits for your yes until you turn on sending" },
        { "id": "g.rev.abm", "agent": "abm", "label": "ABM on the top accounts: ads and 1:1 pages", "often": "Weekly", "can": "partly", "note": "LinkedIn ads stay drafts until your ad account is connected" },
        { "id": "g.rev.content", "agent": "search", "label": "Pages that rank for what your buyers search", "often": "Weekly", "can": "yes", "note": "Each draft waits for your yes" },
        { "id": "g.review.revenue", "agent": "chief", "label": "Daily review: meetings and pipeline against the goal", "often": "Daily 09:00", "can": "yes", "note": "Test numbers until your CRM is connected" },
    ]);
    let meetings: Vec<Value> = rev
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|x| x["id"] != "g.rev.content")
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    json!({
        "revenue": rev,
        "meetings": meetings,
        "custom": [{ "id": "g.review.custom", "agent": "chief", "label": "Daily check against the goal", "often": "Daily 09:00", "can": "yes", "note": "You log the number, or it's read from a connected account; what to change goes on Work" }],
        "followers": [
            { "id": "g.research.content", "agent": "linkedin", "label": "Research what works for accounts like yours", "often": "Weekly", "cost": "about $4 a week", "can": "yes", "note": "Top posts in your topics on each network, who your buyers follow, which formats win" },
            { "id": "g.plan.content", "agent": "chief", "label": "The plan: topics, formats, posting days, weekly targets", "often": "Once, then weekly", "can": "yes", "note": "You approve it before anything is made" },
            { "id": "g.make.posts", "agent": "creatives", "label": "Make the posts and videos", "often": "Each week", "can": "yes", "note": "Each draft waits for your yes" },
            { "id": "g.todo.comments", "agent": "linkedin", "label": "Comment on 10 posts a day: a to-do with drafts", "often": "Daily", "can": "yes", "note": "X and LinkedIn let no tool comment for you: you post them" },
            { "id": "g.ads.grow", "agent": "ads", "label": "Follower ads with your budget", "often": "From week 2", "can": "partly", "note": "Drafts only until your ad accounts are connected" },
            { "id": "g.review.followers", "agent": "chief", "label": "Daily review against the goal", "often": "Daily 09:00", "can": "yes", "note": "Your follower count each day (you log it, or it's read from the accounts you named) against the goal: behind or ahead, and what to change, on Work" },
        ],
        "ads": [
            { "id": "g.research.keywords", "agent": "search", "label": "Find the Google keywords to bid on", "often": "Once, then weekly", "cost": "about $2", "can": "yes", "note": "From your keyword plan and competitors' ads" },
            { "id": "g.make.meta", "agent": "creatives", "label": "Make the Meta ads", "often": "Once, then as they tire", "can": "yes", "note": "3 to start; each waits for your yes" },
            { "id": "g.make.remarketing", "agent": "creatives", "label": "Make the remarketing video for site visitors", "often": "Once", "can": "yes", "note": "People who visited in the last 30 days" },
            { "id": "g.ads.split", "agent": "ads", "label": "Split the budget and set it up", "often": "Once", "can": "partly", "note": "Drafts only until Google Ads and Meta are connected" },
            { "id": "g.check.tags", "agent": "ads", "label": "Check the conversion tags fire", "often": "Daily", "can": "partly", "note": "Needs the tags on your site; read from the warehouse" },
            { "id": "g.review.ads", "agent": "ads", "label": "Daily review: budget up or down, with why", "often": "Daily 09:00", "can": "yes", "note": "Real spend and conversions from your ad accounts; no moves in the first 5 days or under 10 conversions" },
        ],
        "influencers": [
            { "id": "g.src.launches", "agent": "pr", "label": "Launches like yours", "often": "Once", "can": "yes", "note": "We pick them from the launch-video directory, or you pick the ones you like" },
            { "id": "g.src.boosters", "agent": "pr", "label": "Who quoted and reposted each launch", "often": "Once", "cost": "about $2 a launch", "can": "yes", "note": "Quote posts need your X account connected" },
            { "id": "g.find.profiles", "agent": "pr", "label": "Each person's followers, bio and site", "often": "Once", "cost": "$0.0002 a person", "can": "yes" },
            { "id": "g.todo.rateAsk", "agent": "pr", "label": "Ask each for their price: a to-do with the message", "often": "Daily, in batches", "can": "yes", "note": "X lets no tool send mass DMs: you send each one" },
            { "id": "g.sheet.prices", "agent": "pr", "label": "Their prices in one sheet", "often": "As they reply", "can": "yes", "note": "Each ask has a 30-second price form; a price sent in a reply, you type in" },
            { "id": "g.pick.budget", "agent": "chief", "label": "Pick who to pay within your budget", "often": "When prices are in", "can": "yes", "note": "Cost per 1,000 followers, audience fit, launches they boosted" },
        ],
    })
});
/// One kind's goal steps.
pub fn goal_steps(kind: &str) -> &'static [Value] {
    GOAL_STEPS[kind].as_array().map_or(&[], Vec::as_slice)
}
/// Every goal step, in the app's `Object.values(GOAL_STEPS).flat()` order.
pub fn all_goal_steps() -> Vec<&'static Value> {
    GOAL_STEPS
        .as_object()
        .into_iter()
        .flat_map(Map::values)
        .filter_map(Value::as_array)
        .flatten()
        .collect()
}
/// The goal step with this id.
pub fn goal_step_of(id: &str) -> Option<&'static Value> {
    all_goal_steps()
        .into_iter()
        .find(|s| s["id"].as_str() == Some(id))
}

/// What making the plan usually costs, said before it runs (`PLAN_COST[kind]`).
pub fn plan_cost(kind: &str) -> &'static str {
    match kind {
        "followers" => "about $4",
        "ads" => "about $2",
        "influencers" => "about $40 (20 launches)",
        "revenue" | "meetings" => "about $3",
        "custom" => "free",
        _ => "",
    }
}

/// Which step each part of the plan comes from: drop the step, drop that part.
fn part_step(key: &str) -> Option<&'static str> {
    Some(match key {
        "topics" | "cadence" | "target" => "g.plan.content",
        "make" => "g.make.posts",
        "comments" => "g.todo.comments",
        "ads" => "g.ads.grow",
        "split" => "g.ads.split",
        "keywords" => "g.research.keywords",
        "creatives" => "g.make.meta",
        "remarketing" => "g.make.remarketing",
        "rules" => "g.review.ads",
        "launches" => "g.src.launches",
        "people" => "g.src.boosters",
        "message" | "batches" => "g.todo.rateAsk",
        "pick" => "g.pick.budget",
        "funnel" => "g.rev.math",
        "accounts" => "g.rev.accounts",
        "outreach" => "g.rev.outbound",
        "abm" => "g.rev.abm",
        "content" => "g.rev.content",
        "weekly" => "g.review.revenue",
        _ => return None,
    })
}
fn research_step(kind: &str) -> &'static [&'static str] {
    match kind {
        "followers" => &[
            "g.research.content",
            "g.research.content",
            "g.research.content",
        ],
        "ads" => &["g.research.keywords", "g.make.meta", "g.check.tags"],
        "influencers" => &["g.src.launches", "g.src.boosters", "g.sheet.prices"],
        "revenue" | "meetings" => &["g.rev.accounts", "g.rev.outbound", "g.rev.math"],
        _ => &[],
    }
}

/// People-playbook steps and plays that can be added to a goal (`EXTRA_STEPS`): `{ id, label, agent, line? }`.
pub static EXTRA_STEPS: LazyLock<Vec<Value>> = LazyLock::new(|| {
    let mut v: Vec<Value> = super::playbooks::CATALOGUE
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| json!({ "id": c["id"], "label": c["label"], "agent": c["agent"] }))
        .collect();
    v.extend(super::any_goal::PLAYS.iter().map(
        |p| json!({ "id": p["id"], "label": p["name"], "agent": p["agent"], "line": p["line"] }),
    ));
    v
});

/// The plan from the research. `company`: what the company sells; `test`: recorded research. `steps`: the step ids
/// the playbook has, in order (parts whose step was removed are left out; added steps become parts).
pub fn make_plan(
    g: &Value,
    _company: &str,
    offer: &str,
    buyers: &str,
    now: DateTime<Utc>,
    test: bool,
    steps: Option<&[String]>,
) -> Value {
    let mut plan = base_plan(g, offer, buyers, now, test);
    let Some(steps) = steps else {
        return plan;
    };
    let kind = kind_of(g);
    let has = |x: &str| steps.iter().any(|s| s == x);
    let rs = research_step(kind);
    let research: Vec<Value> = plan["research"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .filter(|(i, _)| rs.get(*i).is_some_and(|x| has(x)))
        .map(|(_, r)| r.clone())
        .collect();
    let mut items: Vec<Value> = plan["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|it| part_step(it["key"].as_str().unwrap_or("")).is_none_or(&has))
        .cloned()
        .collect();
    let own: Vec<&str> = goal_steps(kind)
        .iter()
        .filter_map(|x| x["id"].as_str())
        .collect();
    let mut k = 0;
    for id in steps.iter().filter(|x| !own.contains(&x.as_str())) {
        let st = goal_step_of(id).or_else(|| EXTRA_STEPS.iter().find(|x| x["id"] == id.as_str()));
        let Some(st) = st else {
            continue;
        };
        let label = if kind == "custom" {
            k += 1;
            format!("Step {k}")
        } else {
            "Also".to_owned()
        };
        let line_extra = match st.get("line") {
            Some(l) if js::truthy(l) => {
                let l = js::string(l);
                format!(": {}", super::low_first(&l))
            }
            _ => String::new(),
        };
        let agent = st["agent"].as_str().unwrap_or("");
        let agent = if [
            "chief",
            "linkedin",
            "creatives",
            "ads",
            "search",
            "pr",
            "outbound",
            "abm",
            "newsletter",
        ]
        .contains(&agent)
        {
            agent
        } else {
            "chief"
        };
        items.push(json!({
            "key": format!("also-{id}"),
            "label": label,
            "line": format!("{}{line_extra}", js::tpl(&st["label"])),
            "agent": agent,
        }));
    }
    let mut split: Option<Vec<Value>> = plan["split"].as_array().cloned();
    if let Some(sp) = &split {
        let daily = |x: &Value| x["daily"].as_f64().unwrap_or(f64::NAN);
        let total = sp.iter().fold(0., |a, x| a + daily(x));
        let kept: Vec<&Value> = sp
            .iter()
            .filter(|x| {
                let c = x["campaign"].as_str().unwrap_or("");
                (c != "Meta · new audience" || has("g.make.meta"))
                    && (c != "Meta · remarketing video" || has("g.make.remarketing"))
                    && (!c.starts_with("Google") || has("g.research.keywords"))
            })
            .collect();
        let sum = kept.iter().fold(0., |a, x| a + daily(x));
        let new: Vec<Value> = kept
            .iter()
            .map(|x| {
                let mut y = (*x).clone();
                let d = js::round(daily(x) / if tru(sum) { sum } else { 1. } * total * 100.) / 100.;
                y["daily"] = js::jnum(d);
                y
            })
            .collect();
        if let Some(si) = items.iter_mut().find(|x| x["key"] == "split") {
            let words: Vec<String> = new
                .iter()
                .map(|x| format!("{} {}/day", js::tpl(&x["campaign"]), money(daily(x))))
                .collect();
            let line = js::tpl(&si["line"]);
            let with = format!(": {}, 20% held back", words.join(", "));
            si["line"] = json!(
                rx!(r": .*?, 20% held back", "")
                    .replace(&line, regex::NoExpand(&with))
                    .into_owned()
            );
        }
        split = Some(new);
    }
    plan["research"] = json!(research);
    plan["items"] = json!(items);
    if let Some(sp) = split {
        plan["split"] = json!(sp);
    }
    plan
}

/// `{ state: "ready", at, test?, cost, split?, research, items }`.
fn plan_of(
    at: &str,
    test: bool,
    cost: &str,
    split: Option<Value>,
    research: Value,
    items: Vec<Value>,
) -> Value {
    obj(vec![
        ("state", s("ready")),
        ("at", s(at)),
        ("test", test.then_some(json!(true))),
        ("cost", s(cost)),
        ("split", split),
        ("research", Some(research)),
        ("items", Some(json!(items))),
    ])
}
fn item(key: &str, label: &str, line: String, agent: &str) -> Value {
    json!({ "key": key, "label": label, "line": line, "agent": agent })
}

fn base_plan(g: &Value, offer: &str, buyers: &str, now: DateTime<Utc>, test: bool) -> Value {
    let now_ms = ms_of(now);
    let at = js::iso(now_ms).unwrap_or_default();
    let kind = kind_of(g);
    let target = target_of(g);
    let start = num_at(g, "start");
    let budget = num_at(g, "budget");
    let by = by_of(g);
    let by_words = |pre: &str| by.map_or(String::new(), |b| format!("{pre}{}", short_date(b, now)));
    let days = match by {
        Some(b) => jmax(7., days_between(&iso_day(now_ms), b)),
        None => 90.,
    };
    let channels = channels_of(g);
    if kind == "custom" {
        let weeks = jmax(1., js::round(days / 7.));
        let left = jmax(0., target - start.unwrap_or(0.));
        let unit = unit_of(g);
        let pace = if unit == "done" {
            format!(
                "{} weeks{}: the plays run each week, checked daily",
                js::num_str(weeks),
                by_words(" to ")
            )
        } else {
            format!(
                "{} ({} today → {}{})",
                pace_words(left, weeks, &unit, None),
                fmt(start.unwrap_or(0.)),
                fmt(target),
                by_words(" by ")
            )
        };
        let mut items = vec![item("pace", "Pace", pace, "chief")];
        if let Some(b) = budget.filter(|b| tru(*b)) {
            items.push(item(
                "budget",
                "Budget",
                format!(
                    "{}: paid steps show their cost and wait for your yes",
                    money(b)
                ),
                "chief",
            ));
        }
        return plan_of(&at, test, plan_cost("custom"), None, json!([]), items);
    }
    if kind == "followers" {
        let weeks = jmax(1., js::round(days / 7.));
        let start = start.unwrap_or_else(|| js::round(target * 0.18));
        let per_week = jmax(1., (jmax(0., target - start) / weeks).ceil());
        let per: Vec<String> = channels
            .iter()
            .map(|c| {
                format!(
                    "{c} {}",
                    match c.as_str() {
                        "X" => "1 a day",
                        "LinkedIn" => "4 a week",
                        _ => "3 reels a week",
                    }
                )
            })
            .collect();
        let has = |c: &str| channels.iter().any(|x| x == c);
        let make = format!(
            "{}{}{}",
            if has("X") {
                "7 posts and 2 videos for X, "
            } else {
                ""
            },
            if has("LinkedIn") {
                "4 LinkedIn posts, "
            } else {
                ""
            },
            if has("Instagram") { "3 reels" } else { "" }
        );
        let make = rx!(r", $", "").replace(&make, "").into_owned();
        let mut items = vec![
            item(
                "topics",
                "Topics",
                format!("{offer}: the real work, behind the scenes, results with numbers"),
                "chief",
            ),
            item("cadence", "Posting", per.join(" · "), "chief"),
            item(
                "target",
                "Weekly target",
                format!(
                    "{} new followers a week ({} today → {}{})",
                    fmt(per_week),
                    fmt(start),
                    fmt(target),
                    by_words(" by ")
                ),
                "chief",
            ),
            item("make", "Made each week", make, "creatives"),
            item(
                "comments",
                "Engagement",
                "10 comments a day on posts your buyers read, drafted for you to post".to_owned(),
                "linkedin",
            ),
        ];
        if let Some(b) = budget.filter(|b| tru(*b)) {
            items.push(item(
                "ads",
                "Ads",
                format!(
                    "{} on follower ads from week 2, on the posts that already do best",
                    money(b)
                ),
                "ads",
            ));
        }
        let research = json!([
            { "title": "Short videos win", "line": format!("Screen-recorded how-tos got about 3× the replies of text posts in {offer} topics (top 50 posts, last 30 days).") },
            { "title": "Your buyers follow practitioners", "line": format!("{buyers} follow people who show the work, not brands: post from the founder's account first.") },
            { "title": "Instagram is reels", "line": "B2B founders growing on Instagram post 3 reels a week; carousels repost to LinkedIn." },
        ]);
        return plan_of(&at, test, plan_cost("followers"), None, research, items);
    }
    if kind == "ads" {
        let budget = budget.unwrap_or(1000.);
        let daily = budget * 0.8 / days;
        let google = channels.iter().any(|c| c == "Google");
        let meta = channels.iter().any(|c| c == "Meta");
        let r2 = |x: f64| js::round(x * 100.) / 100.;
        let mut split: Vec<(&str, f64)> = vec![];
        if google {
            split.push((
                "Google · high-intent keywords",
                r2(daily * if meta { 0.6 } else { 1. }),
            ));
        }
        if meta {
            split.push((
                "Meta · new audience",
                r2(daily * if google { 0.25 } else { 0.65 }),
            ));
            split.push((
                "Meta · remarketing video",
                r2(daily * if google { 0.15 } else { 0.35 }),
            ));
        }
        let words: Vec<String> = split
            .iter()
            .map(|(c, d)| format!("{c} {}/day", money(*d)))
            .collect();
        let mut items = vec![item(
            "split",
            "Budget",
            format!(
                "{} over {} days: {}, 20% held back for what works",
                money(budget),
                js::num_str(days),
                words.join(", ")
            ),
            "ads",
        )];
        if google {
            items.push(item(
                "keywords",
                "Google keywords",
                format!("5 exact-match keywords on {offer}, competitors' names only with your yes"),
                "search",
            ));
        }
        if meta {
            items.push(item(
                "creatives",
                "Meta ads",
                "3 ads: a 15-second product video, a customer number, a before/after".to_owned(),
                "creatives",
            ));
            items.push(item(
                "remarketing",
                "Remarketing",
                "One 20-second video for people who visited in the last 30 days".to_owned(),
                "creatives",
            ));
        }
        items.push(item(
            "rules",
            "Daily review",
            "Budget moves only after 5 days and 10 conversions; never more than 30% a day; you approve each"
                .to_owned(),
            "ads",
        ));
        let split: Vec<Value> = split
            .iter()
            .map(|(c, d)| json!({ "campaign": c, "daily": js::jnum(*d) }))
            .collect();
        let research = json!([
            { "title": "Keywords", "line": format!("{offer} software, {offer} tool, alternatives to the two biggest competitors: about $6 a click, 2,400 searches a month together.") },
            { "title": "Competitors' Meta ads", "line": "Their longest-running ads are short product videos with one number on screen." },
            { "title": "Conversion tags", "line": "Google Ads and Meta tags weren't seen on the site yet: the setup checks them first." },
        ]);
        return plan_of(
            &at,
            test,
            plan_cost("ads"),
            Some(json!(split)),
            research,
            items,
        );
    }
    if kind == "revenue" || kind == "meetings" {
        let f = funnel(g, now_ms);
        let accounts = (f.meetings / 0.03 / 4.).ceil();
        let per_week = (f.meetings / jmax(1., f.weeks)).ceil();
        let b = budget.unwrap_or(0.);
        let mut items = vec![
            item("funnel", "The math", f.lines.join(" → "), "chief"),
            item(
                "weekly",
                "Weekly target",
                format!(
                    "{} meetings a week for {} weeks",
                    fmt(per_week),
                    js::num_str(f.weeks)
                ),
                "chief",
            ),
            item(
                "accounts",
                "Accounts",
                format!(
                    "{} accounts with 4 people each, signal accounts first",
                    fmt(accounts)
                ),
                "outbound",
            ),
            item(
                "outreach",
                "Outbound",
                "3 emails and 2 LinkedIn to-dos per person over 3 weeks; each email waits for your yes"
                    .to_owned(),
                "outbound",
            ),
            item(
                "abm",
                "ABM",
                format!(
                    "The top 50 accounts: LinkedIn ads and a 1:1 page each{}",
                    if tru(b) {
                        format!(" ({} of the budget)", money(js::round(b * 0.4)))
                    } else {
                        String::new()
                    }
                ),
                "abm",
            ),
        ];
        if kind == "revenue" {
            items.push(item(
                "content",
                "Search",
                format!(
                    "2 pages a month on what {} search before they buy {offer}",
                    buyers.to_lowercase()
                ),
                "search",
            ));
        }
        if tru(b) {
            items.push(item(
                "split",
                "Budget",
                format!(
                    "{}: data and outbound {}, ABM {}, content {}, {} held back for what works",
                    money(b),
                    money(js::round(b * 0.3)),
                    money(js::round(b * 0.4)),
                    money(js::round(b * 0.15)),
                    money(js::round(b * 0.15))
                ),
                "chief",
            ));
        }
        let research = json!([
            { "title": "Who buys", "line": format!("{buyers}: about 1,800 companies fit your ICPs in the US; about 240 showed buying signals in the last 90 days.") },
            { "title": "What books meetings", "line": "Outbound to accounts with a signal books about 1.5% of people reached; ABM on the top 50 accounts lifts that 2–3×." },
            { "title": "Your numbers", "line": f.lines.join(" · ") },
        ]);
        return plan_of(&at, test, plan_cost(kind), None, research, items);
    }
    let launches = 20;
    let research = json!([
        { "title": "Launches like yours", "line": format!("{launches} launches from the launch-video directory in {offer} and dev tools, last 6 months, over 100k views. Change the list before anything is read.") },
        { "title": "Who boosted them", "line": "About 1,100 people quoted or reposted them; about 700 have over 5,000 followers." },
        { "title": "What they charge", "line": "Typical asks seen in replies: $100–$500 a post; quote posts cost less than threads." },
    ]);
    let pick = match budget.filter(|b| tru(*b)) {
        Some(b) => format!("When prices are in: the best set within {}", money(b)),
        None => "When prices are in: the best set within your budget".to_owned(),
    };
    let items = vec![
        item(
            "launches",
            "Launches",
            format!("{launches} launches like yours (or pick your own)"),
            "pr",
        ),
        item(
            "people",
            "People",
            format!(
                "Everyone who quoted or reposted them, with followers and bio; {} asked for a price",
                fmt(target)
            ),
            "pr",
        ),
        item(
            "message",
            "The ask",
            "A short note per person: what you launch, when, and a link to share their price"
                .to_owned(),
            "pr",
        ),
        item(
            "batches",
            "Sending",
            "You send 50 a day from a to-do (X lets no tool send mass DMs)".to_owned(),
            "pr",
        ),
        item("pick", "Pick", pick, "chief"),
    ];
    plan_of(&at, test, plan_cost("influencers"), None, research, items)
}

/// Recorded daily numbers until the customer's accounts are connected: `[{ day, value }]` from `start` to `today`.
pub fn test_progress(g: &Value, pb_id: &str, start: &str, today: &str) -> Value {
    let kind = kind_of(g);
    let target = target_of(g);
    let g_start = num_at(g, "start");
    let mut r = seeded(&format!("{pb_id}:{kind}"));
    let count = jmax(1., jmin(60., days_between(start, today) + 1.));
    let mut out: Vec<Value> = vec![];
    let mut v = match kind {
        "followers" => g_start.unwrap_or_else(|| js::round(target * 0.18)),
        "revenue" | "custom" => g_start.unwrap_or(0.),
        _ => 0.,
    };
    let start_ms = parse_ms(start);
    let mut i = 0.;
    while i < count {
        let day = iso_day(start_ms + i * DAY_MS);
        if i > 0. && kind == "custom" {
            let span = match by_of(g) {
                Some(b) => days_between(start, b),
                None => 90.,
            };
            let per = (target - g_start.unwrap_or(0.)) / jmax(7., span);
            v += if r() < 0.4 {
                0.
            } else {
                js::round(per * (0.6 + r() * 1.6) * 10.) / 10.
            };
            out.push(json!({ "day": day, "value": js::jnum(jmin(target, v.floor())) }));
            i += 1.;
            continue;
        }
        if i > 0. && (kind == "revenue" || kind == "meetings") {
            let f = funnel(g, start_ms);
            v += if kind == "meetings" {
                js::round((f.meetings / jmax(7., f.weeks * 7.)) * (0.5 + r()))
            } else if r() < 0.12 {
                num_at(g, "dealSize").unwrap_or(25000.)
            } else {
                0.
            };
            out.push(json!({ "day": day, "value": js::jnum(v) }));
            i += 1.;
            continue;
        }
        if i > 0. {
            v += match kind {
                "followers" => js::round((target * 0.82) / 120. * (0.55 + r() * 0.5)),
                "ads" => js::round(r() * 2.2),
                _ => js::round(18. + r() * 30.),
            };
        }
        let cap = if kind == "followers" { target } else { 1e9 };
        out.push(json!({ "day": day, "value": js::jnum(jmin(v, cap)) }));
        i += 1.;
    }
    json!(out)
}

/// The goal is met: the latest number reaches the target ("done" goals: marked done).
pub fn goal_reached(g: &Value) -> bool {
    let latest = g["progress"]
        .as_array()
        .and_then(|p| p.last())
        .and_then(|x| x["value"].as_f64())
        .unwrap_or(0.);
    let need = if unit_of(g) == "done" {
        1.
    } else {
        let t = target_of(g);
        if tru(t) { t } else { f64::INFINITY }
    };
    latest >= need
}

/// A move on Work: `{ key, title, why, kind, action? }` in the app's key order (`key, kind, title, why, action?`).
fn mv(key: String, kind: &str, title: String, why: String, action: Option<Value>) -> Value {
    obj(vec![
        ("key", s(key)),
        ("kind", s(kind)),
        ("title", s(title)),
        ("why", s(why)),
        ("action", action),
    ])
}
fn action(job: &str, input: Value, label: String) -> Option<Value> {
    Some(json!({ "job": job, "input": input, "label": label }))
}

/// The daily review: progress against the goal → `{ day, line, moves }`, each move with its reason. `seen`: what the
/// review sees beyond the progress (`{ prices?, ads?: { spent, campaigns: [{ campaign, platform, spend, conversions,
/// days }] } }`).
pub fn review_goal(g: &Value, pb_id: &str, today: &str, seen: Option<&Value>) -> Value {
    let empty = vec![];
    let p = g["progress"].as_array().unwrap_or(&empty);
    let val = |x: Option<&Value>| x.and_then(|x| x["value"].as_f64());
    let at_back = |k: usize| {
        if p.len() >= k {
            p.get(p.len() - k)
        } else {
            None
        }
    };
    let now = val(p.last()).unwrap_or(0.);
    let days = p.len() as f64;
    let kind = kind_of(g);
    let target = target_of(g);
    let unit = unit_of(g);
    let by = str_at(g, "by").unwrap_or(today);
    let left = jmax(1., days_between(today, by));
    let budget = num_at(g, "budget");
    let mut moves: Vec<Value> = vec![];
    let review =
        |line: String, moves: Vec<Value>| json!({ "day": today, "line": line, "moves": moves });
    if kind == "followers" {
        let week_ago = val(at_back(8)).or(val(p.first())).unwrap_or(now);
        let week = now - week_ago;
        let need = ((target - now) / left * 7.).ceil();
        let line = format!(
            "{} of {} · +{} this week · {} a week needed",
            fmt(now),
            fmt(target),
            fmt(week),
            fmt(need)
        );
        let ch0 = channels_of(g)
            .first()
            .cloned()
            .unwrap_or_else(|| "undefined".to_owned());
        if week < need {
            moves.push(mv(
                format!("behind-{today}"),
                "behind",
                format!("Behind by {} this week: 2 more short videos on {ch0}", fmt(need - week)),
                format!(
                    "Videos brought most new followers this week; text posts brought few. {} days left.",
                    js::num_str(left)
                ),
                action(
                    "goal.addDrafts",
                    json!({ "id": pb_id, "what": format!("2 short videos for {ch0}") }),
                    "Make 2 more videos".to_owned(),
                ),
            ));
        } else {
            moves.push(mv(
                format!("ahead-{today}"),
                "ahead",
                format!("Ahead by {} this week", fmt(week - need)),
                "Keep the posting days; nothing to change.".to_owned(),
                None,
            ));
        }
        if let Some(b) = budget.filter(|b| tru(*b))
            && days >= 7.
        {
            let amt = js::round(b / 10.);
            moves.push(mv(
                    format!("ads-{}", js::num_str((days / 7.).floor())),
                    "budget",
                    format!("Put ${} behind this week's best post", js::num_str(amt)),
                    "It got 3× the follows of the week's average; ads on proven posts cost less per follower."
                        .to_owned(),
                    action(
                        "goal.boost",
                        json!({ "id": pb_id, "amount": js::jnum(amt) }),
                        format!("Boost it for ${}", js::num_str(amt)),
                    ),
                ));
        }
        return review(line, moves);
    }
    if kind == "ads" {
        let split: Vec<Value> = g["plan"]["split"].as_array().cloned().unwrap_or_default();
        let real = seen.map(|x| &x["ads"]).filter(|x| x.is_object());
        let spent = match real {
            Some(r) => js::round(r["spent"].as_f64().unwrap_or(f64::NAN)),
            None => js::round(
                split
                    .iter()
                    .fold(0., |a, x| a + x["daily"].as_f64().unwrap_or(f64::NAN))
                    * days,
            ),
        };
        let line = format!(
            "{} {unit} · {} spent of {} · {}",
            fmt(now),
            money(spent),
            money(budget.unwrap_or(0.)),
            if tru(now) {
                format!("{} each", money(js::round(spent / now)))
            } else {
                "none yet".to_owned()
            }
        );
        if days < 5. || now < 10. {
            moves.push(mv(
                format!("learning-{today}"),
                "learning",
                "Still learning: no budget moves yet".to_owned(),
                format!(
                    "Moves start after 5 days and 10 {unit} (day {}, {} so far), so one good day doesn't move money.",
                    js::num_str(days),
                    js::num_str(now)
                ),
                None,
            ));
            return review(line, moves);
        }
        let campaigns: Vec<Value> = real
            .and_then(|r| r["campaigns"].as_array().cloned())
            .unwrap_or_default();
        if let (Some(_), Some(b)) = (real, budget.filter(|b| tru(*b)))
            && spent >= b
        {
            moves.push(mv(
                    format!("spent-{today}"),
                    "budget",
                    format!("The {} is spent", money(b)),
                    format!(
                        "{} spent so far across {} campaigns: pause them or add budget in the ad accounts.",
                        money(spent),
                        campaigns.len()
                    ),
                    None,
                ));
        }
        let mut r = seeded(&format!("{pb_id}:cpa:{}", js::num_str((days / 3.).floor())));
        // (campaign, daily, cost per conversion)
        let mut cpa: Vec<(String, f64, f64)> = if real.is_some() {
            campaigns
                .iter()
                .filter(|c| {
                    c["spend"].as_f64().unwrap_or(f64::NAN) >= 20.
                        && c["days"].as_f64().unwrap_or(f64::NAN) >= 3.
                })
                .map(|c| {
                    let spend = c["spend"].as_f64().unwrap_or(f64::NAN);
                    let d = c["days"].as_f64().unwrap_or(f64::NAN);
                    let conv = c["conversions"].as_f64().unwrap_or(0.);
                    (
                        js::tpl(&c["campaign"]),
                        js::round((spend / jmax(1., d)) * 100.) / 100.,
                        if tru(conv) {
                            js::round((spend / conv) * 100.) / 100.
                        } else {
                            f64::INFINITY
                        },
                    )
                })
                .collect()
        } else {
            split
                .iter()
                .map(|x| {
                    (
                        js::tpl(&x["campaign"]),
                        x["daily"].as_f64().unwrap_or(f64::NAN),
                        js::round((18. + r() * 60.) * 100.) / 100.,
                    )
                })
                .collect()
        };
        cpa.sort_by(|a, b| {
            (a.2 - b.2)
                .partial_cmp(&0.)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        match (cpa.first(), cpa.last()) {
            (Some(best), Some(worst)) if best.0 != worst.0 && worst.2 > best.2 * 1.5 => {
                let amt = jmax(1., js::round(jmin(worst.1 * 0.3, worst.1 - 1.)));
                let one = rx!(r"s$", "").replace(&unit, "").into_owned();
                let there = if worst.2.is_finite() {
                    format!("{} per {one} there", money(worst.2))
                } else {
                    format!(
                        "{}+ spent there with no {unit} yet",
                        money(js::round(worst.1 * 3.))
                    )
                };
                moves.push(mv(
                    format!("move-{today}"),
                    "budget",
                    format!("Move {}/day from {} to {}", money(amt), worst.0, best.0),
                    format!("{there} vs {}; never more than 30% a day.", money(best.2)),
                    action(
                        "goal.moveBudget",
                        json!({ "id": pb_id, "from": worst.0, "to": best.0, "amount": js::jnum(amt) }),
                        format!("Move {}/day", money(amt)),
                    ),
                ));
            }
            _ => moves.push(mv(
                format!("steady-{today}"),
                "note",
                "Keep the split".to_owned(),
                "Costs per conversion are close; nothing to move today.".to_owned(),
                None,
            )),
        }
        return review(line, moves);
    }
    if kind == "custom" {
        let next = g["plan"]["items"].as_array().and_then(|a| {
            a.iter()
                .find(|x| x["key"].as_str().is_some_and(|k| k.starts_with("also-")))
        });
        let next_name = next.map(|x| {
            js::tpl(&x["line"])
                .split(':')
                .next()
                .unwrap_or("")
                .to_owned()
        });
        if unit == "done" {
            let line = if now >= 1. {
                if left > 0. {
                    format!("Done with {} days to spare", js::num_str(left))
                } else {
                    "Done".to_owned()
                }
            } else {
                format!("Not done yet · {} days left", js::num_str(left))
            };
            let title = if now >= 1. {
                "Goal reached".to_owned()
            } else if let Some(nm) = &next_name {
                format!("This week: {nm}")
            } else {
                "Log where it stands".to_owned()
            };
            let why = if now >= 1. {
                "Well done. What's next is at the top of the playbook."
            } else {
                "The plays run each week; mark it done when it is."
            };
            return review(
                line,
                vec![mv(
                    format!("week-{}", js::num_str((days / 7.).floor())),
                    "note",
                    title,
                    why.to_owned(),
                    None,
                )],
            );
        }
        let week_ago = val(at_back(8))
            .or(num_at(g, "start"))
            .or(val(p.first()))
            .unwrap_or(now);
        let week = now - week_ago;
        let need = jmax(0., ((target - now) / left * 7.).ceil());
        let line = format!(
            "{} of {} {unit} · +{} this week · {} a week needed",
            fmt(now),
            fmt(target),
            fmt(week),
            fmt(need)
        );
        if now >= target {
            moves.push(mv(
                format!("done-{today}"),
                "ahead",
                "Goal reached".to_owned(),
                "Well done. What's next is at the top of the playbook.".to_owned(),
                None,
            ));
        } else if week < need && days >= 7. {
            let title = format!(
                "Behind by {} this week{}",
                fmt(need - week),
                next_name.as_ref().map_or(String::new(), |nm| format!(
                    ": run {} again",
                    nm.to_lowercase()
                ))
            );
            moves.push(mv(
                format!("behind-{today}"),
                "behind",
                title,
                format!("{} days left at {} a week.", js::num_str(left), fmt(need)),
                next_name.as_ref().and_then(|nm| {
                    action(
                        "goal.addDrafts",
                        json!({ "id": pb_id, "what": nm }),
                        "Run it again".to_owned(),
                    )
                }),
            ));
        } else if days >= 7. {
            moves.push(mv(
                format!("ahead-{today}"),
                "ahead",
                format!("On pace: +{} this week", fmt(week)),
                "Keep the plays as they are; nothing to change.".to_owned(),
                None,
            ));
        } else {
            moves.push(mv(
                format!("learning-{today}"),
                "learning",
                "First week: no changes yet".to_owned(),
                "Moves start after a week of numbers.".to_owned(),
                None,
            ));
        }
        return review(line, moves);
    }
    if kind == "revenue" || kind == "meetings" {
        let first_day = p.first().and_then(|x| x["day"].as_str()).unwrap_or(today);
        let f = funnel(g, parse_ms(first_day));
        let need = (f.meetings / jmax(1., f.weeks)).ceil();
        let mut r = seeded(&format!("{pb_id}:meet:{}", p.len()));
        let week = js::round(need * (0.55 + r() * 0.7));
        let line = format!(
            "{} of {}{} · {} meetings this week · {} a week needed",
            goal_num(g, now),
            goal_num(g, target),
            if kind == "revenue" {
                format!(" {unit}")
            } else {
                String::new()
            },
            fmt(week),
            fmt(need)
        );
        if week < need {
            moves.push(mv(
                format!("behind-{today}"),
                "behind",
                format!(
                    "Behind by {} meetings this week: add 100 signal accounts to outbound",
                    fmt(need - week)
                ),
                format!(
                    "Signal accounts book about 2× the meetings of the rest. {} days left.",
                    js::num_str(left)
                ),
                action(
                    "goal.addDrafts",
                    json!({ "id": pb_id, "what": "100 signal accounts in outbound" }),
                    "Add 100 accounts".to_owned(),
                ),
            ));
        } else {
            moves.push(mv(
                format!("ahead-{today}"),
                "ahead",
                format!("Ahead by {} meetings this week", fmt(week - need)),
                "Keep the outreach as it is; nothing to change.".to_owned(),
                None,
            ));
        }
        return review(line, moves);
    }
    let prices = seen
        .and_then(|x| x["prices"].as_f64())
        .unwrap_or_else(|| js::round(now * 0.31));
    let line = format!(
        "{} of {} asked · {} quoted a price",
        fmt(now),
        fmt(target),
        fmt(prices)
    );
    moves.push(mv(
        format!("batch-{today}"),
        "note",
        "Send today's DMs on X".to_owned(),
        "A few more each day while your X account warms up, then 30–50 a day; replies come in over 2–3 days."
            .to_owned(),
        action(
            "goal.rateBatch",
            json!({ "id": pb_id }),
            "Ready today's DMs".to_owned(),
        ),
    ));
    if prices >= 30. {
        moves.push(mv(
            format!("pick-{}", js::num_str((now / 200.).floor())),
            "pick",
            match budget.filter(|b| tru(*b)) {
                Some(b) => format!("Pick who to pay within {}", money(b)),
                None => "Pick who to pay".to_owned(),
            },
            format!(
                "{} prices are in: enough to compare cost per 1,000 followers.",
                fmt(prices)
            ),
            action(
                "goal.pick",
                json!({ "id": pb_id }),
                "Show the picks".to_owned(),
            ),
        ));
    }
    review(line, moves)
}

/// Starting points for goals (`GOAL_EXAMPLES`): `[{ name, text }]`.
pub static GOAL_EXAMPLES: LazyLock<Value> = LazyLock::new(|| {
    json!([
        { "name": "Reach $10M in revenue", "text": "Get to $10M in revenue." },
        { "name": "Grow to 50k followers", "text": "Reach 50k followers across X, LinkedIn and Instagram by June 30. Find the right topics, make the right videos, comment and engage where our buyers are. $2,000 for ads if it helps." },
        { "name": "Get more from $1,000 in ads", "text": "Spend $1,000 on ads in 30 days: the right Google keywords, the right Meta creatives and a remarketing video. Check every day what's working and move the budget." },
        { "name": "Get booked on 20 podcasts", "text": "Get on 20 podcasts by June." },
        { "name": "Find influencers for a launch", "text": "Find influencers who quoted and reposted launches like ours on X, ask 1,000 of them for their price, and pick who to pay within $5,000." },
    ])
});

// ── Is it possible ─────────────────────────────────────────────────────────────────────────────────────────────────
const WIN: f64 = 0.2;
const MEET_TO_OPP: f64 = 0.5;
const PER_MEETING: f64 = 400.;
const CYCLE_DAYS: f64 = 90.;
const REP_WEEK: f64 = 8.;
const PER_FOLLOWER: f64 = 2.5;
const PER_CONVERSION: f64 = 55.;
const PER_POST: f64 = 250.;
const PRICE_REPLY: f64 = 0.31;

fn nice(k: f64) -> f64 {
    let e = jmax(0., jmax(1., k).log10().floor() - 1.);
    let p = 10f64.powi(e as i32);
    (k / p).ceil() * p
}
fn days_to(now: f64, by: Option<&str>, dflt: f64) -> f64 {
    match by {
        Some(b) => jmax(1., days_between(&iso_day(now), b)),
        None => dflt,
    }
}
fn plus_days(now: f64, k: f64) -> String {
    let (y, mo, d, t) = parts(now);
    iso_day(make_ms(y, mo, d + k.ceil(), t))
}

struct Funnel {
    deal: f64,
    need: f64,
    meetings: f64,
    cost: f64,
    window: f64,
    weeks: f64,
    lines: Vec<String>,
    pipeline: bool,
}
/// Revenue or meetings → deals, opportunities, meetings, money, weeks.
fn funnel(g: &Value, now: f64) -> Funnel {
    let kind = kind_of(g);
    let target = target_of(g);
    let deal = num_at(g, "dealSize").filter(|d| tru(*d)).unwrap_or(25000.);
    let need = if kind == "revenue" {
        jmax(0., target - num_at(g, "start").unwrap_or(0.))
    } else {
        0.
    };
    let pipeline = kind == "revenue" && unit_of(g) == "pipeline";
    let meet = kind == "meetings";
    let deals = if meet {
        0.
    } else {
        (need / deal / if pipeline { 1. / WIN } else { 1. }).ceil()
    };
    let opps = if meet {
        0.
    } else if pipeline {
        (need / deal).ceil()
    } else {
        (deals / WIN).ceil()
    };
    let meetings = if meet {
        target
    } else {
        (opps / MEET_TO_OPP).ceil()
    };
    let days = days_to(now, by_of(g), 365.);
    let window = if kind == "revenue" && !pipeline {
        days - CYCLE_DAYS
    } else {
        days
    };
    let weeks = jmax(1., js::round(window / 7.));
    let about = format!("about {}", money(nice(meetings * PER_MEETING)));
    let lines = if meet {
        vec![format!("{} meetings", fmt(meetings)), about]
    } else if pipeline {
        vec![
            format!("{} pipeline", money(need)),
            format!("{} opportunities at {}", fmt(opps), short_dollars(deal)),
            format!("{} meetings", fmt(meetings)),
            about,
        ]
    } else {
        vec![
            format!("{} new revenue", money(need)),
            format!("{} deals at {}", fmt(deals), short_dollars(deal)),
            format!("{} opportunities", fmt(opps)),
            format!("{} meetings", fmt(meetings)),
            about,
        ]
    };
    Funnel {
        deal,
        need,
        meetings,
        cost: meetings * PER_MEETING,
        window,
        weeks,
        lines,
        pipeline,
    }
}

/// The questions a goal still needs before it can be checked and planned: only what wasn't said, at most 4. Each
/// `{ key, ask, field, placeholder, picks: [{ label, value }] }`.
pub fn goal_questions(text: &str, now: DateTime<Utc>) -> Value {
    let now_ms = ms_of(now);
    let Some(g) = read_goal_words(text, now_ms) else {
        return json!([]);
    };
    let (rest, f) = fields(text);
    let said_by =
        f.by.as_deref()
            .filter(|x| !x.is_empty())
            .and_then(|x| field_date(x, now_ms))
            .is_some()
            || date_in(&rest, now_ms).is_some();
    let kind = kind_of(&g);
    let target = target_of(&g);
    let start = num_at(&g, "start");
    let has_budget = g.get("budget").is_some();
    let q_of = |key: &str, ask: String, placeholder: &str, picks: Vec<Value>| json!({ "key": key, "ask": ask, "field": label(key), "placeholder": placeholder, "picks": picks });
    let pick = |l: &str, v: &str| json!({ "label": l, "value": v });
    let by_q = |ask: &str| {
        q_of(
            "by",
            ask.to_owned(),
            "by June 30, or in 9 months",
            vec![
                pick("In 3 months", "in 3 months"),
                pick("In 6 months", "in 6 months"),
                pick("In 12 months", "in 12 months"),
            ],
        )
    };
    let dol = |k: f64| json!({ "label": short_dollars(nice(k)), "value": money(nice(k)) });
    let mut q: Vec<Value> = vec![];
    match kind {
        "revenue" => {
            if start.is_none() {
                let ask = if unit_of(&g) == "pipeline" {
                    "How much pipeline is open today?"
                } else {
                    "What's your revenue today (yearly)?"
                };
                q.push(q_of(
                    "start",
                    ask.to_owned(),
                    "$2M",
                    vec![
                        pick("None yet", "$0"),
                        dol(target * 0.1),
                        dol(target * 0.3),
                        dol(target * 0.5),
                    ],
                ));
            }
            if !num_at(&g, "dealSize").is_some_and(tru) {
                q.push(q_of(
                    "dealSize",
                    "What's a usual deal worth (first year)?".to_owned(),
                    "$30,000",
                    vec![dol(5000.), dol(25000.), dol(100_000.)],
                ));
            }
            if !said_by {
                q.push(by_q("By when?"));
            }
            if !has_budget {
                let k = jmax(1., target - start.unwrap_or(0.));
                q.push(q_of(
                    "budget",
                    "What budget are you willing to spend on getting there?".to_owned(),
                    "$150,000",
                    vec![dol(k * 0.01), dol(k * 0.03), dol(k * 0.08)],
                ));
            }
        }
        "meetings" => {
            if !said_by {
                q.push(by_q("By when?"));
            }
            if !has_budget {
                q.push(q_of(
                    "budget",
                    "What budget are you willing to spend?".to_owned(),
                    "$20,000",
                    vec![dol(target * 150.), dol(target * 400.), dol(target * 800.)],
                ));
            }
        }
        "followers" => {
            if g.get("handles").is_none() {
                let ch = channels_of(&g);
                let list = if ch.len() > 1 {
                    format!(
                        "{} and {}",
                        ch[..ch.len() - 1].join(", "),
                        ch.last().map_or("", String::as_str)
                    )
                } else {
                    ch.first()
                        .cloned()
                        .unwrap_or_else(|| "undefined".to_owned())
                };
                q.push(q_of(
                    "handles",
                    format!(
                        "Which accounts should I count each day? Your {list} handles or links."
                    ),
                    "@fernway on X, linkedin.com/company/fernway, @fernway on Instagram",
                    vec![pick("Skip: I'll log the numbers", "none")],
                ));
            }
            if start.is_none() {
                q.push(q_of(
                    "start",
                    "How many followers do you have today, all together?".to_owned(),
                    "4,000",
                    vec![
                        pick("Under 1k", "500"),
                        pick("5k", "5000"),
                        pick("15k", "15000"),
                    ],
                ));
            }
            if !said_by {
                q.push(by_q("By when?"));
            }
            if !has_budget {
                q.push(q_of(
                    "budget",
                    "Any budget for ads to speed it up?".to_owned(),
                    "$2,000",
                    vec![pick("No ads", "none"), dol(1000.), dol(5000.)],
                ));
            }
        }
        "ads" => {
            if !rx!(
                r"conversions?|leads?|sign-?ups?|demos?|trials?|downloads?",
                "i"
            )
            .is_match(&rest)
                && f.target.is_none()
            {
                let b = num_at(&g, "budget").unwrap_or(1000.);
                let picks: Vec<Value> = [0.5, 1., 1.5]
                    .iter()
                    .map(|x| {
                        let k = js::num_str(jmax(1., js::round((b / PER_CONVERSION) * x)));
                        pick(&k, &k)
                    })
                    .collect();
                q.push(q_of(
                    "target",
                    "How many leads or sign-ups do you want from it?".to_owned(),
                    "25",
                    picks,
                ));
            }
            if !said_by {
                q.push(by_q("Over how long?"));
            }
        }
        "custom" => {
            if unit_of(&g) != "done" && start.is_none() {
                q.push(q_of(
                    "start",
                    format!(
                        "Where are you today: any {} so far? Pick \"None yet\" or type the number.",
                        unit_of(&g)
                    ),
                    "3",
                    vec![pick("None yet", "0")],
                ));
            }
            if !said_by {
                q.push(by_q("By when?"));
            }
            if !has_budget {
                q.push(q_of(
                    "budget",
                    "Do you have a budget for it? Most of these plays cost cents; paid ads or sponsors cost more. Type an amount, or:".to_owned(),
                    "$1,000",
                    vec![pick("No budget", "none")],
                ));
            }
        }
        _ => {
            if !has_budget {
                q.push(q_of(
                    "budget",
                    "How much can you pay influencers in all?".to_owned(),
                    "$5,000",
                    vec![dol(2000.), dol(5000.), dol(10000.)],
                ));
            }
            if !said_by {
                let mut b = by_q("When do you launch?");
                b["picks"] = json!([
                    pick("In 2 weeks", "in 2 weeks"),
                    pick("In a month", "in 1 month"),
                    pick("In 2 months", "in 2 months"),
                ]);
                q.push(b);
            }
        }
    }
    q.truncate(4);
    json!(q)
}

fn check(
    verdict: &str,
    line: String,
    math: Vec<String>,
    options: Vec<Value>,
    assumptions: String,
) -> Value {
    json!({ "verdict": verdict, "line": line, "math": math, "options": options, "assumptions": assumptions })
}
fn opt(label: String, say: String) -> Value {
    json!({ "label": label, "say": say })
}
fn verdict(r: f64) -> &'static str {
    if r >= 1. {
        "possible"
    } else if r >= 0.5 {
        "stretch"
    } else {
        "no"
    }
}

/// Is it possible with this budget and date, from the usual B2B numbers; if not, the options. None until the
/// questions are answered (and always for "custom" goals: see [`cover_check`]).
pub fn check_goal(g: &Value, now: DateTime<Utc>) -> Option<Value> {
    let now_ms = ms_of(now);
    let kind = kind_of(g);
    let target = target_of(g);
    let budget = num_at(g, "budget");
    let start = num_at(g, "start");
    let by = by_of(g);
    let unit = unit_of(g);
    match kind {
        "custom" => None,
        "revenue" | "meetings" => {
            let b = budget?;
            let by = by?;
            if kind == "revenue" && (start.is_none() || !num_at(g, "dealSize").is_some_and(tru)) {
                return None;
            }
            let f = funnel(g, now_ms);
            let assumptions = format!(
                "Usual B2B numbers: {}% of opportunities win, half of first meetings become opportunities, about {} a meeting, deals take about {} days",
                js::num_str(js::round(WIN * 100.)),
                money(PER_MEETING),
                js::num_str(CYCLE_DAYS)
            );
            if f.need == 0. && kind == "revenue" {
                return Some(check(
                    "possible",
                    "You're there already: aim higher?".to_owned(),
                    vec![],
                    vec![],
                    assumptions,
                ));
            }
            if f.window < 14. {
                let later = plus_days(now_ms, CYCLE_DAYS + jmax(60., (f.meetings / 20.) * 7.));
                let mut options = vec![opt(
                    format!("By {} instead", short_date(&later, now)),
                    format!("{}: {later}", label("by")),
                )];
                if !f.pipeline {
                    options.push(opt(
                        format!(
                            "{} in pipeline by {}",
                            short_dollars(f.need),
                            short_date(by, now)
                        ),
                        format!("{}: {} pipeline", label("target"), money(target)),
                    ));
                }
                let line = format!(
                    "Tight on time: deals usually take about {} days to close, which leaves {} days before {} to book the meetings.",
                    js::num_str(CYCLE_DAYS),
                    js::num_str(jmax(0., f.window)),
                    short_date(by, now)
                );
                return Some(
                    json!({ "verdict": "no", "line": line, "math": f.lines, "assumptions": assumptions, "options": options }),
                );
            }
            let pace = (f.meetings / f.weeks).ceil();
            let reps = (pace / REP_WEEK).ceil();
            let v = verdict(b / jmax(1., f.cost));
            let reach = if kind == "meetings" {
                (b / PER_MEETING).floor()
            } else {
                ((b / PER_MEETING) * MEET_TO_OPP * if f.pipeline { 1. } else { WIN }).floor()
                    * f.deal
            };
            let mut math = f.lines.clone();
            math.push(format!(
                "{} meetings a week for {} weeks{}",
                fmt(pace),
                js::num_str(f.weeks),
                if reps > 1. {
                    format!(": about {} sales reps' calendars", fmt(reps))
                } else {
                    String::new()
                }
            ));
            let cost = short_dollars(nice(f.cost));
            let line = match v {
                "possible" => format!(
                    "Doable: it usually takes about {cost} and you have {}.",
                    short_dollars(b)
                ),
                "stretch" => format!(
                    "Within reach, but tight: it usually takes about {cost} and you have {}.",
                    short_dollars(b)
                ),
                _ => format!(
                    "A big jump for {}: getting there usually takes about {cost}.",
                    short_dollars(b)
                ),
            };
            let mut options = vec![];
            if v != "possible" {
                options.push(opt(
                    format!("Spend {cost}"),
                    format!("{}: {}", label("budget"), money(nice(f.cost))),
                ));
                if reach >= 1. {
                    if kind == "meetings" {
                        options.push(opt(
                            format!("Aim for {} meetings", fmt(reach)),
                            format!("{}: {}", label("target"), js::num_str(reach)),
                        ));
                    } else if reach >= f.need * 0.05 {
                        let st = start.unwrap_or(0.);
                        let pl = if f.pipeline { " pipeline" } else { "" };
                        options.push(opt(
                            format!("Aim for {}{pl} first", short_dollars(st + reach)),
                            format!("{}: {}{pl}", label("target"), money(st + reach)),
                        ));
                    }
                }
                if kind == "revenue" {
                    options.push(opt(
                        format!("Go after bigger deals ({})", short_dollars(f.deal * 3.)),
                        format!("{}: {}", label("dealSize"), money(f.deal * 3.)),
                    ));
                }
            }
            Some(check(v, line, math, options, assumptions))
        }
        "followers" => {
            let start = start?;
            let by = by?;
            let weeks = jmax(1., days_to(now_ms, Some(by), 365.) / 7.);
            let need = jmax(0., target - start);
            let nets = channels_of(g).len() as f64;
            let organic = jmax(1., nets) * jmax(100., start * 0.015);
            let paid = budget.unwrap_or(0.) / PER_FOLLOWER;
            let reach = js::round(organic * weeks + paid);
            let v = if need == 0. {
                "possible"
            } else {
                verdict(reach / need)
            };
            let later = plus_days(now_ms, jmax(0., need - paid) / organic * 7.);
            let assumptions = format!(
                "Usual B2B numbers: about {} new followers a week per network posting daily, about {} a follower from ads",
                fmt(js::round(organic / jmax(1., nets))),
                money(PER_FOLLOWER)
            );
            let line = if v == "possible" {
                format!(
                    "Doable: about {} new followers by then; you need {}.",
                    fmt(reach),
                    fmt(need)
                )
            } else {
                format!(
                    "{}: posting and ads usually bring about {} new followers by {}; the goal needs {}.",
                    if v == "stretch" {
                        "Within reach, but tight"
                    } else {
                        "A big jump"
                    },
                    fmt(reach),
                    short_date(by, now),
                    fmt(need)
                )
            };
            let math = vec![
                format!("{} a week from posting", fmt(js::round(organic))),
                format!(
                    "{} from {} of ads",
                    fmt(js::round(paid)),
                    money(budget.unwrap_or(0.))
                ),
                format!("{} weeks", fmt(js::round(weeks))),
            ];
            let options = if v == "possible" {
                vec![]
            } else {
                let add =
                    nice((need - organic * weeks - paid) * PER_FOLLOWER + budget.unwrap_or(0.));
                vec![
                    opt(
                        format!("Add {} for ads", short_dollars(add)),
                        format!("{}: {}", label("budget"), money(add)),
                    ),
                    opt(
                        format!("By {} instead", short_date(&later, now)),
                        format!("{}: {later}", label("by")),
                    ),
                    opt(
                        format!("Aim for {}", fmt(nice(start + reach))),
                        format!("{}: {}", label("target"), js::num_str(nice(start + reach))),
                    ),
                ]
            };
            Some(
                json!({ "verdict": v, "assumptions": assumptions, "line": line, "math": math, "options": options }),
            )
        }
        "ads" => {
            let b = budget.unwrap_or(0.);
            let exp = (b / PER_CONVERSION).floor();
            let v = verdict(exp / jmax(1., target));
            let line = if v == "possible" {
                format!("Doable: about {} {unit} from {}.", fmt(exp), money(b))
            } else {
                format!(
                    "{}: {} usually brings about {} {unit}; you want {}.",
                    if v == "stretch" {
                        "Within reach, but tight"
                    } else {
                        "A big jump"
                    },
                    money(b),
                    fmt(exp),
                    fmt(target)
                )
            };
            let options = if v == "possible" {
                vec![]
            } else {
                vec![
                    opt(
                        format!("Spend {}", short_dollars(nice(target * PER_CONVERSION))),
                        format!(
                            "{}: {}",
                            label("budget"),
                            money(nice(target * PER_CONVERSION))
                        ),
                    ),
                    opt(
                        format!("Aim for {}", fmt(exp)),
                        format!("{}: {}", label("target"), js::num_str(exp)),
                    ),
                ]
            };
            Some(json!({
                "verdict": v,
                "assumptions": format!("Usual B2B numbers: about {} a lead or sign-up on Google and Meta", money(PER_CONVERSION)),
                "math": [format!("{} ÷ about {} each = about {}", money(b), money(PER_CONVERSION), fmt(exp))],
                "line": line,
                "options": options,
            }))
        }
        _ => {
            let b = budget?;
            let posts = (b / PER_POST).floor();
            let prices = js::round(target * PRICE_REPLY);
            let v = if posts >= 4. {
                "possible"
            } else if posts >= 1. {
                "stretch"
            } else {
                "no"
            };
            let line = if v == "possible" {
                format!("Doable: about {} paid posts from {}.", fmt(posts), money(b))
            } else {
                format!(
                    "{}: about {} paid posts from {}.",
                    if v == "stretch" {
                        "Within reach, but tight"
                    } else {
                        "A small budget"
                    },
                    fmt(posts),
                    money(b)
                )
            };
            let options = if v == "possible" {
                vec![]
            } else {
                vec![opt(
                    "Spend $2,500".to_owned(),
                    format!("{}: $2,500", label("budget")),
                )]
            };
            Some(json!({
                "verdict": v,
                "assumptions": format!("Usual numbers: about {} a post, about {}% reply with a price", money(PER_POST), js::num_str(js::round(PRICE_REPLY * 100.))),
                "math": [
                    format!("{} asked → about {} prices", fmt(target), fmt(prices)),
                    format!("{} ÷ about {} = about {} posts", money(b), money(PER_POST), fmt(posts)),
                ],
                "line": line,
                "options": options,
            }))
        }
    }
}

/// "a", "b" and "c".
fn list(xs: &[String]) -> String {
    match xs.split_last() {
        Some((last, head)) if !head.is_empty() => format!("{} and {last}", head.join(", ")),
        _ => xs.join(""),
    }
}

/// Any goal: can the agents do it, from the plays picked for it. `steps`: `[{ name, can, agent?, why? }]`.
pub fn cover_check(g: &Value, steps: &[Value], now: DateTime<Utc>) -> Value {
    let can = |x: &Value, c: &str| x["can"].as_str() == Some(c);
    let yes: Vec<&Value> = steps.iter().filter(|x| can(x, "yes")).collect();
    let partly: Vec<&Value> = steps.iter().filter(|x| can(x, "partly")).collect();
    let no: Vec<&Value> = steps.iter().filter(|x| can(x, "no")).collect();
    let mut ids: Vec<String> = vec![];
    for x in yes.iter().chain(partly.iter()) {
        let a = js::tpl(&x["agent"]);
        if js::truthy(&x["agent"]) && !ids.contains(&a) {
            ids.push(a);
        }
    }
    let agents: Vec<String> = ids
        .into_iter()
        .map(|a| super::agent_name(&a).map_or(a, str::to_owned))
        .collect();
    let target = target_of(g);
    let weeks = jmax(1., js::round(days_to(ms_of(now), by_of(g), 90.) / 7.));
    let left = jmax(0., target - num_at(g, "start").unwrap_or(0.));
    let per_week = left / weeks;
    let say = |k: f64| -> String {
        const WORDS: [&str; 11] = [
            "", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
        ];
        if k >= 0. && k.fract() == 0. && k <= 10. {
            WORDS[k as usize].to_owned()
        } else {
            fmt(k)
        }
    };
    let until = by_of(g).map_or_else(
        || "over the next 3 months".to_owned(),
        |b| format!("until {}", short_date(b, now)),
    );
    let unit = unit_of(g);
    let pace = if unit == "done" || !tru(left) {
        String::new()
    } else {
        format!(
            " That's about {} {until}, {} pace.",
            pace_words(left, weeks, &unit, Some(&say)),
            if per_week >= 0.6 {
                "a steady"
            } else {
                "an easy"
            }
        )
    };
    let name = |x: &Value| super::low_first(&js::tpl(&x["name"]));
    let names = |xs: &[&Value]| list(&xs.iter().take(3).map(|x| name(x)).collect::<Vec<_>>());
    let assumptions =
        "From the plays the agents run today; the weekly check shows if the pace holds";
    if yes.is_empty() && partly.is_empty() {
        return check(
            "no",
            format!(
                "I can't run this one yet: none of our plays covers {}.",
                no.first().map_or("it".to_owned(), |x| name(x))
            ),
            vec![],
            vec![],
            assumptions.to_owned(),
        );
    }
    if no.is_empty() && partly.is_empty() {
        return check(
            "possible",
            format!(
                "Good news: we can run all of this. {} would {}.{pace}",
                list(&agents),
                names(&yes)
            ),
            vec![],
            vec![],
            assumptions.to_owned(),
        );
    }
    let mut gaps: Vec<String> = no.iter().map(|x| js::tpl(&x["name"])).collect();
    for x in &partly {
        let why = if js::truthy(&x["why"]) {
            js::string(&x["why"])
        } else {
            "partly".to_owned()
        };
        let tail = why.split(" · ").last().unwrap_or("");
        gaps.push(format!(
            "{} ({})",
            js::tpl(&x["name"]),
            super::low_first(tail)
        ));
    }
    let both: Vec<&Value> = yes.iter().chain(partly.iter()).copied().collect();
    check(
        if no.len() > yes.len() {
            "no"
        } else {
            "stretch"
        },
        format!(
            "We can run most of this: {} would {}. What we can't do yet: {}.{pace}",
            list(&agents),
            names(&both),
            super::low_first(&list(&gaps))
        ),
        vec![],
        vec![],
        assumptions.to_owned(),
    )
}

/// The unit without its plural "s" (the app's `unit.replace(/(?<=[^s])s$/, "")`, its lookbehind done by hand).
fn singular(unit: &str) -> String {
    let mut cs = unit.chars().rev();
    match (cs.next(), cs.next()) {
        (Some('s'), Some(p)) if p != 's' => unit[..unit.len() - 1].to_owned(),
        _ => unit.to_owned(),
    }
}

/// "1 podcast", "3 podcasts": a count with its unit, singular for one.
pub fn per(k: f64, unit: &str) -> String {
    format!(
        "{} {}",
        fmt(k),
        if k == 1. {
            singular(unit)
        } else {
            unit.to_owned()
        }
    )
}

/// "@fernway on X", "x.com/fernway", "instagram.com/fernway", "linkedin.com/company/fernway" → `{ X?, Instagram?,
/// LinkedIn? }` (in that key order, as the app fills it).
pub fn read_handles(text: &str) -> Value {
    let cap = |re: &regex::Regex| {
        re.captures(text)
            .and_then(|c| c.get(1))
            .map(|m| m.as_str().to_owned())
    };
    let x = cap(rx!(r"(?:x|twitter)\.com\/(\w{1,15})\b", "i"))
        .or_else(|| cap(rx!(r"@(\w{1,15})\s+(?:on|for)\s+(?:x|twitter)\b", "i")));
    let ig = cap(rx!(r"instagram\.com\/([\w.]{1,30})", "i")).or_else(|| {
        cap(rx!(
            r"@([\w.]{1,30})\s+(?:on|for)\s+(?:instagram|ig|insta)\b",
            "i"
        ))
    });
    let li = cap(rx!(r"linkedin\.com\/company\/([\w-]{1,80})", "i"));
    let mut h = Map::new();
    if let Some(x) = x.filter(|x| !rx!(r"^(home|i|intent|search)$", "i").is_match(x)) {
        h.insert("X".into(), json!(x));
    }
    if let Some(ig) = ig.filter(|x| !rx!(r"^(p|reel|explore)$", "i").is_match(x)) {
        h.insert(
            "Instagram".into(),
            json!(ig.strip_suffix('.').unwrap_or(&ig)),
        );
    }
    if let Some(li) = li {
        h.insert("LinkedIn".into(), json!(li));
    }
    Value::Object(h)
}

/// The pace in words, the same in the check and the plan: "1 podcast a week", "1 podcast every 2 weeks". `say`
/// writes a count (default: `fmt`).
pub fn pace_words(
    left: f64,
    weeks: f64,
    unit: &str,
    say: Option<&dyn Fn(f64) -> String>,
) -> String {
    let say = |k: f64| say.map_or_else(|| fmt(k), |f| f(k));
    let per_week = left / jmax(1., weeks);
    let one = singular(unit);
    if per_week >= 0.6 {
        let k = jmax(1., js::round(per_week));
        return format!(
            "{} {} a week",
            say(k),
            if k == 1. { one.as_str() } else { unit }
        );
    }
    format!(
        "{} {one} every {} weeks",
        say(1.),
        say(jmax(2., js::round(1. / per_week)))
    )
}
