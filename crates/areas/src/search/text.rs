//! Pure text helpers for the search results (Node `pipeline/search/text.ts`, `lib/score.ts` basis). A read page
//! (markdown from the page reader) becomes headings, prose and counts; the top pages become the Research the editor
//! scores against (terms with ranges, heading themes, questions, entities, content type); any page's text gets a
//! Content Score the same way the editor scores a draft. No network, no costs.

use crate::toolkit::js;
use regex::Regex;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

fn re(p: &str) -> Regex {
    Regex::new(p).expect("valid regex")
}
fn fre(p: &str) -> fancy_regex::Regex {
    fancy_regex::Regex::new(p).expect("valid regex")
}
/// JavaScript `s.length` (UTF-16 code units).
pub fn jlen(s: &str) -> usize {
    s.encode_utf16().count()
}
/// JavaScript `\s` as a class body.
pub fn ws_class() -> String {
    format!("[{}]", js::WS)
}

// ---- types ----------------------------------------------------------------------------------------------------------
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Heading {
    pub level: usize,
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedPage {
    pub title: String,
    pub h1: Vec<String>,
    pub headings: Vec<Heading>,
    pub paragraphs: Vec<String>,
    pub body: String,
    pub words: usize,
    pub h2: usize,
    pub images: usize,
    pub missing_alt: usize,
    pub image_alts: Vec<String>,
    pub links: usize,
    pub bold: usize,
    pub faq: bool,
    pub updated: String,
    pub above_fold: usize,
    pub meta_length: usize,
    /// Sections in the main content: H2s with prose under them (H3s when the page has no such H2). Menus, link lists
    /// and empty headings don't count. What the structure targets are built from.
    pub sections: usize,
}

/// One top result (Node `SerpRow`). Field order is Node's, `score` last (it's added after).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SerpRow {
    pub pos: f64,
    pub url: String,
    pub title: String,
    /// Site strength and linking sites: None ("–" on screen) until `with_links` fetches them.
    pub authority: Option<f64>,
    pub ref_domains: Option<f64>,
    pub words: usize,
    pub headings: usize,
    pub faq: bool,
    pub updated: String,
    pub readable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mine: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub excluded: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
}
impl SerpRow {
    pub fn is_mine(&self) -> bool {
        self.mine == Some(true)
    }
    pub fn is_excluded(&self) -> bool {
        self.excluded == Some(true)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Term {
    pub term: String,
    pub min: f64,
    pub max: f64,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Theme {
    pub h: String,
    pub share: usize,
}
#[derive(Debug, Clone, Default, Serialize)]
pub struct AiOverview {
    pub present: bool,
    pub text: String,
    pub cited: Vec<String>,
}

/// What the editor scores against (Node `Research`).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Research {
    pub serp: Vec<SerpRow>,
    pub word_range: [f64; 2],
    pub headings: Vec<Theme>,
    pub terms: Vec<Term>,
    pub questions: Vec<String>,
    pub entities: Vec<String>,
    pub content_type: String,
    pub ai_overview: AiOverview,
    pub ai_answers: Vec<serde_json::Value>,
    /// "Which GTM do you mean?": the keyword means something else in the top results (meaning.ts).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meaning: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vetted: Option<bool>,
}

// ---- reading a page -------------------------------------------------------------------------------------------------
static JUNK_HEADING: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)^(heading|title|content|contents|table of contents|share( this)?( article| post)?|related|menu|navigation|search|lorem ipsum.*|.*\bcookies?\b.*|.*\bprivacy\b.*|subscribe.*|.*newsletter.*|sign up.*|get (a|your) (demo|free).*|types of data.*|how we use your data|know your rights|third parties.*|when and how we collect.*|footer|skip to.*)$",
    )
});
static FOOTER_HEADING: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)^(about the author|about the authors|related (posts|articles|resources|reading)|you (might|may) also like|more from|recent posts|read next|keep reading|popular posts)\b",
    )
});
const MONTHS: &str = "jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec";
const MON: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

static P_IMG: LazyLock<Regex> = LazyLock::new(|| re(r"!\[[^\]]*\]\([^)]*\)"));
static P_LINK: LazyLock<Regex> = LazyLock::new(|| re(r"\[([^\]]*)\]\([^)]*\)"));
static P_TAG: LazyLock<Regex> = LazyLock::new(|| re(r"<[^>]+>"));
static P_ESC: LazyLock<Regex> = LazyLock::new(|| re(r"\\([\\`*_{}\[\]()#+\-.!|])"));
static P_EMPH: LazyLock<Regex> = LazyLock::new(|| re(r"(\*\*|__|\*|_|`|~~)"));
static WS_RUN: LazyLock<Regex> = LazyLock::new(|| re(&format!("{}+", ws_class())));

/// Markdown inline → plain text: links keep their words, images go, emphasis and escapes go.
pub fn plain(s: &str) -> String {
    let s = P_IMG.replace_all(s, " ");
    let s = P_LINK.replace_all(&s, "$1");
    let s = P_TAG.replace_all(&s, " ");
    let s = P_ESC.replace_all(&s, "$1");
    let s = P_EMPH.replace_all(&s, "");
    let s = WS_RUN.replace_all(&s, " ");
    js::trim(&s).to_owned()
}

static WORD: LazyLock<Regex> = LazyLock::new(|| re(r"[A-Za-z0-9’'$%-]+"));
pub fn word_count(s: &str) -> usize {
    WORD.find_iter(s)
        .filter(|m| m.as_str().chars().any(|c| c.is_ascii_alphanumeric()))
        .count()
}

static H_LINE: LazyLock<Regex> = LazyLock::new(|| re(r"^#{1,6}\s+(.*)$"));
static HEAD: LazyLock<Regex> =
    LazyLock::new(|| re(&format!(r"^(#{{1,6}}){ws}+(.*?){ws}*#*$", ws = ws_class())));
static IMG_MD: LazyLock<Regex> = LazyLock::new(|| re(r"!\[([^\]]*)\]\(([^)\s]+)[^)]*\)"));
static IMG_SKIP: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)\.svg(\?|$)|^data:|icon|logo|avatar|pixel|spacer"));
static NUM_PREFIX: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"^\d+[.)]{}*", ws_class())));
static LINK_HIT: LazyLock<fancy_regex::Regex> =
    LazyLock::new(|| fre(r"(?<!!)\[([^\]]*)\]\([^)]*\)"));
static BOLD: LazyLock<Regex> = LazyLock::new(|| re(r"\*\*[^*]+\*\*|__[^_]+__"));
static TABLE_SEP: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"^\|?[{}:|-]+\|?$", js::WS)));
static LIST: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"^({ws}*[-*+>]|{ws}*\d+[.)]){ws}+",
        ws = ws_class()
    ))
});
static FAQ: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\bfaqs?\b|frequently asked"));

pub fn parse_page(
    markdown: &str,
    fallback_title: &str,
    meta_title: Option<&str>,
    meta_desc: Option<&str>,
) -> ParsedPage {
    let text = markdown.replace('\r', "");
    let lines: Vec<&str> = text.split('\n').collect();
    let mut end = lines.len();
    let from = (lines.len() as f64 * 0.4).floor() as usize;
    for (i, l) in lines.iter().enumerate().skip(from) {
        if let Some(m) = H_LINE.captures(l)
            && FOOTER_HEADING.is_match(&plain(&m[1]))
        {
            end = i;
            break;
        }
    }
    let mut p = ParsedPage::default();
    let mut above_fold = 0;
    let mut sections_seen = 0;
    let mut sec = [0usize; 5];
    let (mut last_head, mut counted) = (0usize, true);
    let mut seen_heads: HashSet<String> = HashSet::new();
    let mut in_code = false;
    for raw in &lines[..end] {
        let line = js::trim(raw);
        if line.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code || line.is_empty() {
            continue;
        }
        for m in IMG_MD.captures_iter(line) {
            if IMG_SKIP.is_match(&m[2]) {
                continue;
            }
            p.images += 1;
            let alt = js::trim(&m[1]);
            if alt.is_empty() {
                p.missing_alt += 1;
            } else {
                p.image_alts.push(alt.to_owned());
            }
        }
        if let Some(hm) = HEAD.captures(line) {
            let level = hm[1].len();
            let t = plain(&hm[2]);
            let t = js::trim(&NUM_PREFIX.replace(&t, "")).to_owned();
            let n = jlen(&t);
            if t.is_empty() || !(3..=140).contains(&n) || JUNK_HEADING.is_match(&t) {
                continue;
            }
            if level == 1 {
                p.h1.push(t);
                continue;
            }
            if level > 4 {
                continue;
            }
            let key = t.to_lowercase();
            if seen_heads.contains(&key) {
                continue;
            }
            seen_heads.insert(key);
            p.headings.push(Heading { level, text: t });
            if level == 2 {
                sections_seen += 1;
            }
            last_head = level;
            counted = false;
            continue;
        }
        let hits: Vec<String> = LINK_HIT
            .captures_iter(line)
            .filter_map(Result::ok)
            .map(|c| c.get(1).map_or(String::new(), |m| m.as_str().to_owned()))
            .collect();
        p.links += hits.len();
        p.bold += BOLD.find_iter(line).count();
        let mut t = line.to_owned();
        if t.starts_with('|') {
            if TABLE_SEP.is_match(&t) {
                continue;
            }
            t = t
                .split('|')
                .map(js::trim)
                .filter(|c| !c.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
        }
        let t = plain(&LIST.replace(&t, ""));
        let wc = word_count(&t);
        if wc < 5 {
            continue;
        }
        let link_chars: usize = hits.iter().map(|h| jlen(h)).sum();
        if !hits.is_empty() && link_chars as f64 / jlen(&t).max(1) as f64 > 0.7 {
            continue;
        }
        p.paragraphs.push(t);
        if !counted && last_head > 0 {
            sec[last_head] += 1;
            counted = true;
        }
        if sections_seen < 2 {
            above_fold += wc;
        }
    }
    let mut body: Vec<String> = p.headings.iter().map(|h| h.text.clone()).collect();
    body.extend(p.paragraphs.iter().cloned());
    p.body = body.join("\n");
    let head = js::slice(&text_head(markdown), 3000);
    let t = plain(meta_title.unwrap_or(""));
    p.title = if !t.is_empty() {
        t
    } else if let Some(h) = p.h1.first() {
        h.clone()
    } else {
        fallback_title.to_owned()
    };
    p.words = p.paragraphs.iter().map(|x| word_count(x)).sum();
    p.h2 = p.headings.iter().filter(|h| h.level == 2).count();
    p.faq = p.headings.iter().any(|h| FAQ.is_match(&h.text))
        || p.headings.iter().filter(|h| h.text.ends_with('?')).count() >= 3;
    p.updated = date_in(&head);
    p.above_fold = above_fold;
    p.sections = if sec[2] > 0 { sec[2] } else { sec[3] };
    p.meta_length = jlen(&plain(meta_desc.unwrap_or("")));
    p
}
fn text_head(s: &str) -> String {
    s.to_owned()
}

static DATE_A: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"(?i)(?-u:\b)({MONTHS})[a-z]*\.?{ws}+\d{{1,2}}(?:st|nd|rd|th)?,?{ws}+(20\d\d)(?-u:\b)",
        ws = ws_class()
    ))
});
static DATE_B: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"(?i)(?-u:\b)\d{{1,2}}{ws}+({MONTHS})[a-z]*\.?,?{ws}+(20\d\d)(?-u:\b)",
        ws = ws_class()
    ))
});
static DATE_ISO: LazyLock<Regex> = LazyLock::new(|| re(r"(?-u:\b)(20\d\d)-(\d\d)-\d\d(?-u:\b)"));

/// The first date near the top of a page ("November 13, 2025", "13 Nov 2025", "2025-11-13") as "Nov 2025".
pub fn date_in(s: &str) -> String {
    let a = DATE_A.captures(s).or_else(|| DATE_B.captures(s));
    if let Some(a) = a {
        let m = a[1].chars().take(3).collect::<String>().to_lowercase();
        let i = MONTHS.split('|').position(|x| x == m).unwrap_or(0);
        return format!("{} {}", MON[i], &a[2]);
    }
    if let Some(b) = DATE_ISO.captures(s) {
        let n: usize = b[2].parse().unwrap_or(0);
        if (1..=12).contains(&n) {
            return format!("{} {}", MON[n - 1], &b[1]);
        }
    }
    String::new()
}

// ---- counting -------------------------------------------------------------------------------------------------------
static COUNT_CACHE: LazyLock<Mutex<HashMap<String, Regex>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
/// A term and its plural, case-insensitive, whole words (lib/score.ts countIn).
pub fn count_in(hay: &str, needle: &str) -> usize {
    let r = {
        let mut c = COUNT_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if c.len() > 4000 {
            c.clear();
        }
        c.entry(needle.to_owned())
            .or_insert_with(|| {
                Regex::new(&format!(
                    r"(?i)(?-u:\b){}(s|es)?(?-u:\b)",
                    regex::escape(needle)
                ))
                .unwrap_or_else(|_| re("$^"))
            })
            .clone()
    };
    r.find_iter(hay).count()
}

pub static STOP: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    "a about above after again against all also am an and any are aren't as at be because been before being below between both but by can can't cannot could couldn't did didn't do does doesn't doing don't down during each even ever every few for from further get gets getting got had hadn't has hasn't have haven't having he he'd he'll he's her here here's hers herself him himself his how how's however i i'd i'll i'm i've if in into is isn't it it's its itself just let's like make makes many may me might more most much must mustn't my myself need needs no nor not now of off on once one only or other ought our ours ourselves out over own per really same she she'd she'll she's should shouldn't so some such than that that's the their theirs them themselves then there there's these they they'd they'll they're they've this those though through to too under until up upon us use used using very via was wasn't we we'd we'll we're we've well were weren't what what's when when's where where's whether which while who who's whom why why's will with within without won't would wouldn't yet you you'd you'll you're you've your yours yourself yourselves also etc e.g i.e vs new way ways thing things lot lots able like just still back yes want first second third two three four five six seven eight nine ten read min share click learn see find get help www http https com sale user users work works working ensure ensures ensuring".split(' ').collect()
});

static FOLD_OK: LazyLock<Regex> = LazyLock::new(|| re(r"[^s]s$"));
static FOLD_NO: LazyLock<Regex> = LazyLock::new(|| re(r"(ss|us|is|ous)$"));
pub fn fold(w: &str) -> String {
    if jlen(w) > 3 && FOLD_OK.is_match(w) && !FOLD_NO.is_match(w) {
        w[..w.len() - 1].to_owned()
    } else {
        w.to_owned()
    }
}
static CHUNK_SPLIT: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r#"[\n.!?;:()"“”·|]+|,{ws}|{ws}[-–—]{ws}"#,
        ws = ws_class()
    ))
});
fn chunks(text: &str) -> Vec<String> {
    CHUNK_SPLIT
        .split(text)
        .map(|c| js::trim(c).to_owned())
        .filter(|c| !c.is_empty())
        .collect()
}
static TOKEN: LazyLock<Regex> = LazyLock::new(|| re(r"[A-Za-z0-9][A-Za-z0-9'’&-]*"));
static POSS: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)['’]s$"));
static DASH_END: LazyLock<Regex> = LazyLock::new(|| re(r"-+$"));
fn tokens(chunk: &str) -> Vec<String> {
    TOKEN
        .find_iter(chunk)
        .map(|m| {
            DASH_END
                .replace(&POSS.replace(m.as_str(), ""), "")
                .into_owned()
        })
        .collect()
}

struct Gram {
    key: String,
    n: usize,
    forms: Vec<(String, usize)>,
    per_page: Vec<f64>,
    caps: usize,
    seen: usize,
}
fn starts_upper(t: &str) -> bool {
    t.chars().next().is_some_and(|c| c.is_ascii_uppercase())
}
fn all_digits(w: &str) -> bool {
    !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit())
}
/// 1–3-word phrases per page, plural-folded, in first-seen order.
fn grams(pages: &[String]) -> Vec<Gram> {
    let mut all: Vec<Gram> = vec![];
    let mut idx: HashMap<String, usize> = HashMap::new();
    for (pi, text) in pages.iter().enumerate() {
        for ch in chunks(text) {
            let raw = tokens(&ch);
            let low: Vec<String> = raw.iter().map(|t| t.to_lowercase()).collect();
            for i in 0..low.len() {
                for n in 1..=3 {
                    if i + n > low.len() {
                        break;
                    }
                    let ws = &low[i..i + n];
                    if STOP.contains(ws[0].as_str())
                        || STOP.contains(ws[n - 1].as_str())
                        || ws.iter().any(|w| jlen(w) < 2 || all_digits(w))
                    {
                        continue;
                    }
                    if n == 1 && jlen(&ws[0]) < 3 {
                        continue;
                    }
                    let mut parts: Vec<String> = ws[..n - 1].to_vec();
                    parts.push(fold(&ws[n - 1]));
                    let key = parts.join(" ");
                    let gi = *idx.entry(key.clone()).or_insert_with(|| {
                        all.push(Gram {
                            key: key.clone(),
                            n,
                            forms: vec![],
                            per_page: vec![0.; pages.len()],
                            caps: 0,
                            seen: 0,
                        });
                        all.len() - 1
                    });
                    let g = &mut all[gi];
                    g.per_page[pi] += 1.;
                    let form = ws.join(" ");
                    match g.forms.iter_mut().find(|f| f.0 == form) {
                        Some(f) => f.1 += 1,
                        None => g.forms.push((form, 1)),
                    }
                    if i > 0 {
                        g.seen += 1;
                        if raw[i..i + n].iter().all(|t| starts_upper(t)) {
                            g.caps += 1;
                        }
                    }
                }
            }
        }
    }
    all
}

/// Linear-interpolated quantile (Node `quant`).
pub fn quant(arr: &[f64], f: f64) -> f64 {
    let mut s = arr.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    if s.is_empty() {
        return 0.;
    }
    let x = (s.len() - 1) as f64 * f;
    let lo = x.floor() as usize;
    let hi = x.ceil() as usize;
    s[lo] + (s[hi] - s[lo]) * (x - lo as f64)
}
fn is_proper(g: &Gram) -> bool {
    g.seen >= 2 && g.caps as f64 / g.seen as f64 >= 0.8
}

// ---- what can be a term ---------------------------------------------------------------------------------------------
static PRONOUN: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    "i me my mine we us our ours you your yours he him his she her hers they them their theirs its"
        .split(' ')
        .collect()
});
static FILLER: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    ("truly really officially finally proudly proud excited happy thrilled glad delighted honored honoured memorable amazing awesome incredible wonderful ".to_owned()
        + "hello thank thanks congratulations congrats wow brought bring brings bringing come comes came coming went today yesterday tomorrow together everyone "
        + "someone anyone everything something anything somebody nobody shared sharing stories story journey")
        .leak()
        .split(' ')
        .collect()
});
static GENERIC: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    ("day days week weeks month months year years time times source sources voice voices people person thing stuff kind sort part lot ".to_owned()
        + "next team teams world life place home page pages site website company companies business businesses brand brands news update updates "
        + "post posts comment comments follow followers share repost view views profile connect message join member members contact details data "
        + "free trial call email hour hours minute minutes good great best better big small little high low long short full right left top bottom "
        + "start started end ended say said says tell told know known think thought feel felt keep kept take took give gave look looking put found "
        + "launched joined made talk talks event reserved policy rights copyright terms conditions cookie")
        .leak()
        .split(' ')
        .collect()
});
static PLATFORMS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    "google linkedin facebook twitter youtube instagram tiktok whatsapp pinterest reddit quora medium crunchbase glassdoor zoominfo"
        .split(' ')
        .collect()
});
static DATE_WORD: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"^(jan(uary)?|feb(ruary)?|mar(ch)?|apr(il)?|jun(e)?|jul(y)?|aug(ust)?|sep(t|tember)?|oct(ober)?|nov(ember)?|dec(ember)?|monday|tuesday|wednesday|thursday|friday|saturday|sunday|\d+(st|nd|rd|th)|(19|20)\d\d)$",
    )
});
static BOILER: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?-u:\b)(privacy|cookies?|copyright|rights reserved|all rights|terms (of|and) (use|service|conditions)|subscribe|unsubscribe|newsletter|sign (up|in)|log ?in|signup|contact us|read more|learn more|click here|follow us|get started|book a (call|demo)|request a demo|skip to|powered by)(?-u:\b)",
    )
});
static JOIN3: LazyLock<Regex> = LazyLock::new(|| re(r"^(and|of|for|to|in|&)$"));
fn strip_s(w: &str) -> &str {
    w.strip_suffix('s').unwrap_or(w)
}

/// Why a phrase can't be a term, or "" when it can. `drop` = names that must not appear.
pub fn not_a_term(key: &str, drop: &HashSet<String>) -> &'static str {
    let low = key.to_lowercase();
    let ws: Vec<&str> = low.split(' ').collect();
    if BOILER.is_match(key) {
        return "boilerplate";
    }
    if ws.iter().any(|w| PRONOUN.contains(w)) {
        return "first person";
    }
    if ws.iter().any(|w| DATE_WORD.is_match(w)) {
        return "date";
    }
    if ws.iter().any(|w| PLATFORMS.contains(strip_s(w))) {
        return "platform";
    }
    if ws
        .iter()
        .any(|w| drop.contains(*w) || drop.contains(strip_s(w)))
    {
        return "name";
    }
    if FILLER.contains(ws[0]) || FILLER.contains(ws[ws.len() - 1]) {
        return "filler";
    }
    if ws.len() == 3 && STOP.contains(ws[1]) && !JOIN3.is_match(ws[1]) {
        return "fragment";
    }
    let generic = |w: &str| GENERIC.contains(w) || GENERIC.contains(fold(w).as_str());
    if ws.len() == 1 && generic(ws[0]) {
        return "too general";
    }
    if ws
        .iter()
        .all(|w| STOP.contains(w) || FILLER.contains(w) || generic(w))
    {
        return "too general";
    }
    ""
}

static ACRONYM: LazyLock<Regex> = LazyLock::new(|| re(r"^[A-Z0-9&-]+$"));
fn name_words(pages: &[String]) -> HashSet<String> {
    let mut seen: HashMap<String, (usize, usize)> = HashMap::new();
    for text in pages {
        for ch in chunks(text) {
            for (i, t) in tokens(&ch).iter().enumerate() {
                if i == 0 || jlen(t) < 3 || ACRONYM.is_match(t) {
                    continue;
                }
                let c = seen.entry(t.to_lowercase()).or_insert((0, 0));
                c.0 += 1;
                if starts_upper(t) {
                    c.1 += 1;
                }
            }
        }
    }
    seen.into_iter()
        .filter(|(_, (n, caps))| *n >= 2 && *caps as f64 / *n as f64 >= 0.8)
        .map(|(k, _)| k)
        .collect()
}

fn ws_split(s: &str) -> Vec<String> {
    WS_RUN.split(s).map(str::to_owned).collect()
}

/// Term ranges from the basis pages (Node `termsFrom`).
pub fn terms_from(bodies: &[String], keyword: &str, limit: usize, drop: &[String]) -> Vec<Term> {
    let n_pages = bodies.len();
    if n_pages == 0 {
        return vec![Term {
            term: keyword.to_owned(),
            min: 1.,
            max: 3.,
        }];
    }
    let kw_counts: Vec<f64> = bodies.iter().map(|b| count_in(b, keyword) as f64).collect();
    let kw_min = js::round(quant(&kw_counts, 0.25)).max(1.);
    let mut out = vec![Term {
        term: keyword.to_owned(),
        min: kw_min,
        max: (kw_min + 1.).max(js::round(quant(&kw_counts, 0.75))),
    }];
    let kw_low = keyword.to_lowercase();
    let kw_parts = ws_split(&kw_low);
    let kw_words: HashSet<String> = kw_parts.iter().flat_map(|w| [w.clone(), fold(w)]).collect();
    let kw_key = kw_parts
        .iter()
        .enumerate()
        .map(|(i, w)| {
            if i == kw_parts.len() - 1 {
                fold(w)
            } else {
                w.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let names = name_words(bodies);
    let drop: HashSet<String> = drop
        .iter()
        .map(|d| d.to_lowercase())
        .chain(names)
        .filter(|w| jlen(w) >= 3 && !kw_words.contains(w))
        .collect();
    let need = if n_pages >= 3 {
        3usize.max((0.4 * n_pages as f64).ceil() as usize)
    } else {
        n_pages
    };
    struct Cand<'a> {
        g: &'a Gram,
        total: f64,
        score: f64,
    }
    let gs = grams(bodies);
    let cands: Vec<Cand> = gs
        .iter()
        .filter(|g| {
            g.key != kw_key
                && !is_proper(g)
                && g.per_page.iter().filter(|c| **c > 0.).count() >= need
                && not_a_term(&g.key, &drop).is_empty()
        })
        .map(|g| {
            let df = g.per_page.iter().filter(|c| **c > 0.).count() as f64;
            let total: f64 = g.per_page.iter().sum();
            let w = match g.n {
                1 => 1.,
                2 => 1.6,
                _ => 2.,
            };
            Cand {
                g,
                total,
                score: (df / n_pages as f64) * (1. + total).log2() * w,
            }
        })
        .filter(|c| c.total >= 2f64.max(need as f64))
        .collect();
    let longer: Vec<&Cand> = cands.iter().filter(|c| c.g.n > 1).collect();
    let mut kept: Vec<&Cand> = cands
        .iter()
        .filter(|c| {
            !longer.iter().any(|l| {
                l.g.n > c.g.n
                    && format!(" {} ", l.g.key).contains(&format!(" {} ", c.g.key))
                    && l.total >= 0.8 * c.total
            })
        })
        .collect();
    kept.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    for c in kept.iter().take(limit.saturating_sub(1)) {
        let mut forms = c.g.forms.clone();
        forms.sort_by_key(|f| std::cmp::Reverse(f.1));
        let last = |f: &str| f.rsplit(' ').next().unwrap_or("").to_owned();
        let term = forms
            .iter()
            .find(|f| fold(&last(&f.0)) == last(&f.0))
            .unwrap_or(&forms[0])
            .0
            .clone();
        let min = js::round(quant(&c.g.per_page, 0.25)).max(1.);
        out.push(Term {
            term,
            min,
            max: (min + 1.).max(js::round(quant(&c.g.per_page, 0.75))),
        });
    }
    out
}

/// Names that come up across the top pages (Node `entitiesFrom`).
pub fn entities_from(bodies: &[String], limit: usize, skip: &[String]) -> Vec<String> {
    let n_pages = bodies.len();
    let need = 2.min(n_pages);
    let skip: HashSet<String> = skip.iter().map(|s| s.to_lowercase()).collect();
    let gs = grams(bodies);
    struct Cand<'a> {
        g: &'a Gram,
        df: usize,
        total: f64,
        best: String,
    }
    let cands: Vec<Cand> = gs
        .iter()
        .filter(|g| {
            is_proper(g)
                && g.per_page.iter().filter(|c| **c > 0.).count() >= need
                && !skip.contains(&g.key)
        })
        .map(|g| Cand {
            g,
            df: g.per_page.iter().filter(|c| **c > 0.).count(),
            total: g.per_page.iter().sum(),
            best: g.forms[0].0.clone(),
        })
        .collect();
    let mut kept: Vec<&Cand> = cands
        .iter()
        .filter(|c| {
            !cands.iter().any(|l| {
                l.g.n > c.g.n
                    && format!(" {} ", l.g.key).contains(&format!(" {} ", c.g.key))
                    && l.total >= 0.8 * c.total
            })
        })
        .collect();
    kept.sort_by(|a, b| {
        b.df.cmp(&a.df).then(
            b.total
                .partial_cmp(&a.total)
                .unwrap_or(std::cmp::Ordering::Equal),
        )
    });
    let joined = bodies.join("\n");
    let mut out: Vec<String> = vec![];
    for c in kept.iter().take(limit) {
        let found = Regex::new(&format!(r"(?i)(?-u:\b){}(?-u:\b)", regex::escape(&c.best)))
            .ok()
            .and_then(|r| r.find(&joined).map(|m| m.as_str().to_owned()))
            .unwrap_or_else(|| c.best.clone());
        out.push(found);
    }
    let mut res = vec![];
    for (i, e) in out.iter().enumerate() {
        if out.iter().position(|x| x == e) == Some(i) && e != "I" {
            res.push(e.clone());
        }
    }
    res
}

// ---- headings, questions, content type ------------------------------------------------------------------------------
static THEMES: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    [
        (r"(?i)\bfaqs?\b|frequently asked", "FAQ"),
        (
            r"(?i)key takeaways?|tl;?dr|in short|at a glance",
            "Key takeaways",
        ),
        (
            r"(?i)^what (is|are)\b|definition|\bexplained\b|\bmeaning\b",
            "@what",
        ),
        (
            r"(?i)how (does|do) .*\bwork|how .* works?\b|how it works",
            "How it works",
        ),
        (
            r"(?i)\bbenefits?\b|advantages?|why .*(matters?|important|need)",
            "Why it matters",
        ),
        (
            r"(?i)features?|what to look for|capabilit",
            "Key features to look for",
        ),
        (
            r"(?i)how to (choose|pick|select)|choosing|choose the right|selecting",
            "How to choose",
        ),
        (r"(?i)\bpric(e|es|ing)\b|\bcosts?\b", "Pricing"),
        (r"(?i)\bvs\.?\b|versus|compar|alternatives?", "Comparison"),
        (
            r"(?i)^(the )?(best|top)\b|\btools?\b|options\b",
            "Best tools",
        ),
        (
            r"(?i)\bsteps?\b|how to (set|get|create|build|start|make|write)|step-by-step",
            "Step by step",
        ),
        (r"(?i)mistakes?|pitfalls?|avoid", "Common mistakes"),
        (
            r"(?i)examples?|templates?|samples?",
            "Examples and templates",
        ),
        (r"(?i)challenges?|struggle|problems?", "Common challenges"),
        (
            r"(?i)\bai\b|artificial intelligence|automat",
            "AI and automation",
        ),
        (r"(?i)best practices|tips", "Best practices"),
        (
            r"(?i)conclusion|final thoughts?|wrapping up|bottom line|summary|the smarter way",
            "Conclusion",
        ),
    ]
    .into_iter()
    .map(|(p, h)| (re(&p.replace(r"\b", r"(?-u:\b)")), h))
    .collect()
});
static CONTENT_WORD: LazyLock<Regex> = LazyLock::new(|| re(r"[a-z0-9][a-z0-9'-]*"));
pub fn content_words(s: &str) -> Vec<String> {
    let low = s.to_lowercase();
    CONTENT_WORD
        .find_iter(&low)
        .map(|m| m.as_str())
        .filter(|w| !STOP.contains(w) && jlen(w) > 2)
        .map(fold)
        .collect()
}
pub fn jaccard(a: &[String], b: &[String]) -> f64 {
    let sa: HashSet<&String> = a.iter().collect();
    let sb: HashSet<&String> = b.iter().collect();
    let i = sa.iter().filter(|x| sb.contains(*x)).count();
    let u = sa.union(&sb).count();
    i as f64 / u.max(1) as f64
}

/// Heading themes across the basis pages: share = how many of them have a section on it.
pub fn heading_themes(pages: &[&[Heading]], keyword: &str, limit: usize) -> Vec<Theme> {
    struct T {
        h: String,
        words: Vec<String>,
        pages: HashSet<usize>,
        fixed: bool,
    }
    let mut themes: Vec<T> = vec![];
    for (pi, hs) in pages.iter().enumerate() {
        for Heading { level, text } in hs.iter() {
            if *level > 3 {
                continue;
            }
            if let Some((_, h)) = THEMES.iter().find(|(r, _)| r.is_match(text)) {
                let h = if *h == "@what" {
                    format!("What is {keyword}?")
                } else {
                    (*h).to_owned()
                };
                match themes.iter_mut().find(|x| x.h == h) {
                    Some(t) => {
                        t.pages.insert(pi);
                    }
                    None => themes.push(T {
                        h,
                        words: vec![],
                        pages: HashSet::from([pi]),
                        fixed: true,
                    }),
                }
                continue;
            }
            let words = content_words(text);
            if words.is_empty() {
                continue;
            }
            match themes
                .iter_mut()
                .find(|x| !x.fixed && jaccard(&x.words, &words) >= 0.5)
            {
                Some(t) => {
                    t.pages.insert(pi);
                }
                None => themes.push(T {
                    h: text.clone(),
                    words,
                    pages: HashSet::from([pi]),
                    fixed: false,
                }),
            }
        }
    }
    let need = if pages.len() >= 3 { 2 } else { 1 };
    let mut keep: Vec<&T> = themes.iter().filter(|t| t.pages.len() >= need).collect();
    keep.sort_by_key(|k| std::cmp::Reverse(k.pages.len()));
    keep.iter()
        .take(limit)
        .map(|t| Theme {
            h: t.h.clone(),
            share: t.pages.len(),
        })
        .collect()
}

static QWORD: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)^(what|how|why|when|where|which|who|can|is|are|do|does|should|will|could|would)(?-u:\b)",
    )
});
/// People Also Ask first, then question headings from the top pages (deduped), up to `limit`.
pub fn questions_from(paa: &[String], pages: &[&[Heading]], limit: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut keys: Vec<Vec<String>> = vec![];
    let mut add = |q: &str| {
        let t = WS_RUN.replace_all(js::trim(q), " ").into_owned();
        let n = jlen(&t);
        if !(8..=160).contains(&n) {
            return;
        }
        let w = content_words(&t);
        if keys.iter().any(|k| jaccard(k, &w) >= 0.7) {
            return;
        }
        keys.push(w);
        out.push(if t.ends_with('?') { t } else { format!("{t}?") });
    };
    for q in paa {
        add(q);
    }
    let mut counts: Vec<(String, String, usize)> = vec![];
    for p in pages {
        for h in p.iter() {
            if h.text.ends_with('?') || QWORD.is_match(&h.text) {
                let k = h.text.to_lowercase();
                match counts.iter_mut().find(|c| c.0 == k) {
                    Some(c) => c.2 += 1,
                    None => counts.push((k, h.text.clone(), 1)),
                }
            }
        }
    }
    counts.sort_by_key(|c| std::cmp::Reverse(c.2));
    for c in &counts {
        add(&c.1);
    }
    out.truncate(limit);
    out
}

pub struct TypeRow<'a> {
    pub title: &'a str,
    pub url: &'a str,
    pub headings: usize,
}
static CT_K_CMP: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?-u:\b)vs\.?(?-u:\b)|versus|alternatives?(?-u:\b)|compare"));
static CT_T_CMP: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?-u:\b)vs\.?(?-u:\b)|versus|alternatives?|compar"));
static CT_K_LIST: LazyLock<Regex> = LazyLock::new(|| re(r"^(best|top)(?-u:\b)"));
static CT_T_LIST: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"(?-u:\b)(best|top)(?-u:\b)|^\d+{ws}|{ws}\d+{ws}(best|top|tools|ways|tips)",
        ws = ws_class()
    ))
});
static CT_K_HOW: LazyLock<Regex> = LazyLock::new(|| re(r"^how (to|do|can)(?-u:\b)"));
static CT_T_HOW: LazyLock<Regex> =
    LazyLock::new(|| re(r"^how to(?-u:\b)|step[- ]by[- ]step|(?-u:\b)steps(?-u:\b)"));
static CT_BLOG: LazyLock<Regex> =
    LazyLock::new(|| re(r"blog|learn|guide|resources|articles|news|insights|academy"));

/// What kind of page wins this search, from the top titles, URLs and structure.
pub fn content_type_of(keyword: &str, rows: &[TypeRow]) -> &'static str {
    let titles: Vec<String> = rows.iter().map(|r| r.title.to_lowercase()).collect();
    let n = titles.len().max(1) as f64;
    let share = |r: &Regex| titles.iter().filter(|t| r.is_match(t)).count() as f64 / n;
    let k = keyword.to_lowercase();
    if CT_K_CMP.is_match(&k) || share(&CT_T_CMP) >= 0.3 {
        return "Comparison";
    }
    if CT_K_LIST.is_match(&k) || share(&CT_T_LIST) >= 0.4 {
        return "Listicle";
    }
    if CT_K_HOW.is_match(&k) || share(&CT_T_HOW) >= 0.3 {
        return "How-to guide";
    }
    let landing = rows
        .iter()
        .filter(|r| {
            let Ok(u) = url::Url::parse(r.url) else {
                return false;
            };
            let p = u.path();
            let p = p.strip_suffix('/').unwrap_or(p);
            !CT_BLOG.is_match(p)
                && p.split('/').filter(|x| !x.is_empty()).count() <= 2
                && r.headings < 8
        })
        .count() as f64
        / n;
    if landing > 0.5 {
        return "Landing page";
    }
    "Guide"
}

// ---- the Content Score for any page ---------------------------------------------------------------------------------
pub struct ScoreInput<'a> {
    pub title: &'a str,
    pub headings: Vec<&'a str>,
    pub paragraphs: &'a [String],
    pub body: &'a str,
    pub images: Option<usize>,
    pub meta_length: Option<usize>,
}
#[derive(Debug, Clone, Serialize)]
pub struct TermScore {
    pub term: String,
    pub count: usize,
    pub min: f64,
    pub max: f64,
    pub state: &'static str,
}
#[derive(Debug, Clone, Serialize)]
pub struct TextScore {
    pub total: f64,
    pub seo: f64,
    pub ai: f64,
    pub terms: Vec<TermScore>,
}

pub struct Basis {
    pub words: [f64; 2],
    pub headings: [f64; 2],
}
/// lib/score.ts `headingTarget`: the headings range a draft aims for, from the top pages' sections.
pub fn heading_target(h: [f64; 2]) -> [f64; 2] {
    let lo = h[0].max(3.);
    [lo, (lo + 2.).max(5.).max(h[1])]
}
/// lib/score.ts `basis`: the readable, kept, not-mine top `top` rows.
pub fn basis(r: &Research, top: usize) -> Basis {
    let pool: Vec<&SerpRow> = r
        .serp
        .iter()
        .filter(|x| x.readable && !x.is_excluded() && !x.is_mine())
        .take(top)
        .collect();
    let mut words: Vec<f64> = pool.iter().map(|x| x.words as f64).collect();
    let mut heads: Vec<f64> = pool.iter().map(|x| x.headings as f64).collect();
    words.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    heads.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let q = |arr: &[f64], f: f64| -> f64 {
        if arr.is_empty() {
            return 0.;
        }
        let i = js::round((arr.len() - 1) as f64 * f).max(0.) as usize;
        arr[i.min(arr.len() - 1)]
    };
    let (mut lo, mut hi) = (
        js::round(q(&words, 0.2) / 100.) * 100.,
        js::round(q(&words, 0.8) / 100.) * 100.,
    );
    // A few similar top pages give a range with equal ends ("600–600"): widen it to the middle ±15%, in fifties.
    let mid = (lo + hi) / 2.;
    if mid != 0. && hi - lo < 100f64.max(mid * 0.15) {
        lo = 50f64.max(js::round(mid * 0.85 / 50.) * 50.);
        hi = js::round(mid * 1.15 / 50.) * 50.;
    }
    Basis {
        words: [lo, hi],
        headings: [q(&heads, 0.2), q(&heads, 0.8)],
    }
}

pub fn score_text(page: &ScoreInput, r: &Research, keyword: &str, top: usize) -> TextScore {
    let b = basis(r, top);
    let words = word_count(&page.paragraphs.join(" ")) as f64;
    let mid = (b.words[0] + b.words[1]) / 2.;
    let target = if mid == 0. || mid.is_nan() {
        2000.
    } else {
        mid
    };
    let scale = (words / target).clamp(0.15, 1.);
    let terms: Vec<TermScore> = r
        .terms
        .iter()
        .map(|t| {
            let min = js::round(t.min * scale).max(1.);
            let max = (min + 1.).max(js::round(t.max * scale));
            let count = count_in(page.body, &t.term);
            let c = count as f64;
            TermScore {
                term: t.term.clone(),
                count,
                min,
                max,
                state: if count == 0 {
                    "missing"
                } else if c < min {
                    "low"
                } else if c > max {
                    "high"
                } else {
                    "ok"
                },
            }
        })
        .collect();
    let kw_low = keyword.to_lowercase();
    let kw_words: Vec<String> = ws_split(&kw_low)
        .into_iter()
        .filter(|w| jlen(w) > 3)
        .collect();
    let first_p = page
        .paragraphs
        .first()
        .map(|p| p.to_lowercase())
        .unwrap_or_default();
    let upfront = kw_words
        .iter()
        .filter(|w| first_p.contains(strip_s(w)))
        .count()
        >= 2.min(kw_words.len());
    let title = page.title.to_lowercase();
    let in_title = kw_words.iter().all(|w| title.contains(strip_s(w)));
    let in_headings = page
        .headings
        .iter()
        .filter(|h| {
            let h = h.to_lowercase();
            kw_words.iter().any(|w| h.contains(strip_s(w)))
        })
        .count();
    let hr = heading_target(b.headings);
    let in_range = |v: f64, [lo, hi]: [f64; 2]| {
        if v >= lo && v <= hi {
            1.
        } else if v < lo {
            v / lo
        } else {
            hi / v
        }
    };
    let term_score = terms
        .iter()
        .map(|t| match t.state {
            "ok" => 1.,
            "low" | "high" => 0.5,
            _ => 0.,
        })
        .sum::<f64>()
        / terms.len().max(1) as f64;
    let mut parts = vec![in_range(page.headings.len() as f64, hr)];
    if let Some(i) = page.images {
        parts.push((i as f64 / 2.).min(1.));
    }
    let np = page.paragraphs.len();
    parts.push(if np >= 3 { 1. } else { np as f64 / 3. });
    let structure = parts.iter().sum::<f64>() / parts.len() as f64;
    let mut on = vec![
        if in_title { 1. } else { 0. },
        if in_headings > 0 { 1. } else { 0. },
    ];
    if let Some(m) = page.meta_length.filter(|m| *m > 0) {
        on.push(if (120..=160).contains(&m) { 1. } else { 0. });
    }
    let on_page = on.iter().sum::<f64>() / on.len() as f64;
    let seo = js::round(100. * (0.55 * term_score + 0.25 * structure + 0.2 * on_page));
    let lower = page.body.to_lowercase();
    let qs: Vec<&String> = r.questions.iter().take(8).collect();
    let answered = qs
        .iter()
        .filter(|q| {
            let w = content_words(q);
            !w.is_empty()
                && w.iter().filter(|x| lower.contains(x.as_str())).count() as f64 / w.len() as f64
                    >= 0.6
        })
        .count();
    let q_share = if qs.is_empty() {
        1.
    } else {
        answered as f64 / qs.len() as f64
    };
    let ai = js::round(100. * (0.7 * q_share + 0.3 * if upfront { 1. } else { 0. }));
    let main_missing = terms.first().is_some_and(|t| t.state == "missing");
    let total = (if main_missing { 69f64 } else { 100f64 }).min(js::round(0.6 * seo + 0.4 * ai));
    TextScore {
        total,
        seo,
        ai,
        terms,
    }
}

pub fn score_input_of(p: &ParsedPage) -> ScoreInput<'_> {
    ScoreInput {
        title: &p.title,
        headings: p
            .headings
            .iter()
            .filter(|h| h.level == 2)
            .map(|h| h.text.as_str())
            .collect(),
        paragraphs: &p.paragraphs,
        body: &p.body,
        images: (p.images > 0).then_some(p.images),
        meta_length: (p.meta_length > 0).then_some(p.meta_length),
    }
}
