//! The helpers every step and the clock share (lib/store/page-kit.ts, stops.ts, articles.ts; lib/keyword-title.ts,
//! search-kit.ts, article.ts, page-review.ts, markdown.ts slugFor, money.ts).
use super::{Cx, R, arr, list, num, obj, page_mut, set, st, truthy, unset};
use crate::toolkit::js;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

fn re(p: &str) -> Regex {
    Regex::new(p).expect("a fixed pattern")
}

// ---- page-kit.ts ------------------------------------------------------------------------------------------------------

/// `notify(s, text, href)`: a new line at the top of the bell.
pub fn notify(cx: &mut Cx, s: &mut Value, text: &str, href: &str) {
    let id = cx.uid();
    let at = cx.stamp();
    arr(s, "notifs").insert(
        0,
        json!({ "id": id, "at": at, "text": text, "href": href, "read": false }),
    );
}
/// `pageLog(p, text)`.
pub fn page_log(cx: &Cx, p: &mut Value, text: &str) {
    let at = cx.stamp();
    arr(p, "log").insert(0, json!({ "at": at, "text": text }));
}
/// `toast = { at: now(), href?, text }` (href left out when there is none).
pub fn toast(cx: &Cx, s: &mut Value, href: Option<&str>, text: &str) {
    let mut t = json!({ "at": cx.now });
    if let Some(h) = href {
        set(&mut t, "href", json!(h));
    }
    set(&mut t, "text", json!(text));
    set(s, "toast", t);
}
/// The current version's blocks (`current(p).blocks`); the app throws when there's no version.
pub fn current_blocks(p: &mut Value) -> R<&mut Vec<Value>> {
    match p["versions"].as_array_mut().and_then(|v| v.last_mut()) {
        Some(v) => Ok(arr(v, "blocks")),
        None => super::crash("Cannot read properties of undefined (reading 'blocks')"),
    }
}
pub fn current_blocks_ref(p: &Value) -> Option<&Vec<Value>> {
    list(&p["versions"])
        .last()
        .and_then(|v| v["blocks"].as_array())
}
pub fn open_count(p: &Value, level: &str) -> usize {
    list(&p["flags"])
        .iter()
        .filter(|f| f["level"] == level && f["state"] == "open")
        .count()
}
/// `newVersion(p, by, edit)`: a copy of the blocks with `changed` cleared, edited; kept only when a text changed.
pub fn new_version(cx: &Cx, p: &mut Value, by: &str, edit: impl FnOnce(&mut Vec<Value>)) -> R<()> {
    let before = current_blocks(p)?.clone();
    let mut blocks: Vec<Value> = before
        .iter()
        .map(|b| {
            let mut b = b.clone();
            set(&mut b, "changed", json!(false));
            b
        })
        .collect();
    edit(&mut blocks);
    let same = blocks.len() == before.len()
        && blocks
            .iter()
            .zip(before.iter())
            .all(|(a, b)| js::strict_eq(&a["text"], &b["text"]));
    if !same {
        let v = list(&p["versions"]).len() + 1;
        let at = cx.stamp();
        arr(p, "versions").push(json!({ "v": v, "at": at, "blocks": blocks, "by": by }));
    }
    Ok(())
}
/// `dueFor(s, i)`: dates follow the pace.
pub fn due_for(cx: &Cx, s: &Value, i: usize) -> R<String> {
    let cadence = num(&s["cadence"]);
    let today = cx.today();
    if cadence <= 4. {
        let weeks = js::round(i as f64 * (28. / cadence.max(1.)) / 7.);
        return cx.add_days(&cx.thursday(&today)?, (weeks * 7.) as i64);
    }
    if cadence == 21. {
        let mut d = today;
        let mut n = 0;
        loop {
            d = cx.add_days(&d, 1)?;
            let wd = cx.weekday(&d).unwrap_or(0);
            if wd != 0 && wd != 6 {
                if n == i {
                    return Ok(d);
                }
                n += 1;
            }
        }
    }
    cx.add_days(&today, 1 + js::round(i as f64 * (28. / cadence)) as i64)
}
const BUSY_NOT: &[&str] = &["queued", "proposed", "stopped", "published"];
/// `redate(s)`: queued pages get dates from today, after the pages in progress.
pub fn redate(cx: &Cx, s: &mut Value) -> R<()> {
    let mut q: Vec<usize> = list(&s["pages"])
        .iter()
        .enumerate()
        .filter(|(_, p)| p["state"] == "queued")
        .map(|(i, _)| i)
        .collect();
    q.sort_by(|a, b| {
        let (x, y) = (num(&s["pages"][*a]["order"]), num(&s["pages"][*b]["order"]));
        x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal)
    });
    for (i, pi) in q.into_iter().enumerate() {
        if truthy(&s["pages"][pi]["dueFixed"]) {
            continue;
        }
        let in_progress = list(&s["pages"])
            .iter()
            .filter(|x| !BUSY_NOT.contains(&st(&x["state"])))
            .count();
        let due = due_for(cx, s, in_progress + i)?;
        set(page_mut(s, pi), "due", json!(due));
    }
    Ok(())
}
/// `toPage(c, order, due, state)`.
pub fn to_page(cx: &Cx, c: &Value, order: f64, due: &str, state: &str) -> Value {
    let mut p = c.as_object().cloned().unwrap_or_default();
    for (k, v) in [
        ("state", json!(state)),
        ("order", js::jnum(order)),
        ("due", json!(due)),
        ("versions", json!([])),
        ("flags", json!([])),
        ("notes", json!([])),
        ("round", json!(0)),
        ("proofIds", json!([])),
        ("askProof", json!("no")),
        (
            "log",
            json!([{ "at": cx.stamp(), "text": if state == "proposed" { "Proposed" } else { "Approved at keyword review" } }]),
        ),
    ] {
        p.insert(k.into(), v);
    }
    Value::Object(p)
}
/// `settleAsk(s, p, what, by)`: the teammate's ask is done; the asker gets a note when someone else approved.
pub fn settle_ask(cx: &mut Cx, s: &mut Value, pi: usize, what: &str, by: Option<&str>) {
    let p = &s["pages"][pi];
    let Some(a) = p.get("ask").filter(|a| a.is_object()) else {
        return;
    };
    if a["what"] != what {
        return;
    }
    let asked_by = st(&a["by"]).to_lowercase();
    let (kw, id) = (st(&p["keyword"]).to_owned(), st(&p["id"]).to_owned());
    unset(page_mut(s, pi), "ask");
    if let Some(by) = by.filter(|b| !b.is_empty())
        && by.to_lowercase() != asked_by
    {
        notify(
            cx,
            s,
            &format!("{by} approved the {what} for “{kw}”"),
            &format!("/content/{id}"),
        );
    }
}
/// `pagePath(p, conn)`: where a page lives (or will) on the customer's site.
pub fn page_path(p: &Value, conn: &Value) -> String {
    if p["action"] == "improve" && truthy(&p["url"]) {
        return st(&p["url"]).to_owned();
    }
    static HOST: LazyLock<Regex> = LazyLock::new(|| re(r"^https?://[^/]+"));
    let live = HOST.replace(st(&p["publish"]["liveUrl"]), "").into_owned();
    if !live.is_empty() {
        return live;
    }
    let publ = &conn["publish"];
    let folder = if truthy(&publ["folder"]) {
        st(&publ["folder"]).to_owned()
    } else if publ["detected"]["kind"] == "github" {
        js::string(&publ["detected"]["folder"])
    } else {
        String::new()
    };
    let f = public_folder(&folder);
    let f = if f.is_empty() {
        public_folder(DEFAULT_ARTICLE_FOLDER)
    } else {
        f
    };
    let name = if truthy(&p["slug"]) {
        &p["slug"]
    } else {
        &p["keyword"]
    };
    format!("{f}{}/", slug_for(st(name)))
}
/// `repurposeOne(p, kind)` live: the customer's AI writes it, except the ad set (made from the page's own lines).
pub fn repurpose_one(cx: &Cx, p: &Value, kind: &str, site: Option<&str>, delay: i64) -> Value {
    if kind != "ads" {
        return json!({ "kind": kind, "readyAt": cx.now, "state": "draft", "text": "", "writing": true });
    }
    let blocks = current_blocks_ref(p).cloned().unwrap_or_default();
    let title = if p["outline"]["title"].is_string() {
        st(&p["outline"]["title"]).to_owned()
    } else {
        st(&p["keyword"]).to_owned()
    };
    static FAQ: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(?:faq|frequently)"));
    let heads: Vec<String> = blocks
        .iter()
        .filter(|b| b["kind"] == "h2" && !FAQ.is_match(st(&b["text"])))
        .map(|b| st(&b["text"]).to_owned())
        .take(5)
        .collect();
    let paras: Vec<String> = blocks
        .iter()
        .filter(|b| {
            let t = st(&b["text"]);
            b["kind"] == "p" && t.encode_utf16().count() > 40 && !t.starts_with("Related")
        })
        .map(|b| first_sentence(st(&b["text"])))
        .take(6)
        .collect();
    let _ = site;
    let pts: Vec<String> = if heads.is_empty() { paras } else { heads }
        .into_iter()
        .take(4)
        .collect();
    let lead = title
        .split([':', '|'])
        .next()
        .unwrap_or("")
        .trim()
        .to_owned();
    let text = std::iter::once(lead)
        .chain(pts.into_iter().take(3))
        .collect::<Vec<_>>()
        .join("\n");
    json!({ "kind": kind, "readyAt": cx.now + delay, "state": "draft", "text": text })
}
/// `text.split(/(?<=\.)\s/)[0]`.
fn first_sentence(t: &str) -> String {
    let mut prev = None;
    for (i, c) in t.char_indices() {
        if prev == Some('.') && js::is_ws(c) {
            return t[..i].to_owned();
        }
        prev = Some(c);
    }
    t.to_owned()
}
pub const REPURPOSE_START: &[&str] = &["li-post", "li-carousel", "video", "newsletter"];
pub fn repurpose_label(kind: &str) -> &'static str {
    match kind {
        "li-post" => "LinkedIn post",
        "li-carousel" => "LinkedIn carousel",
        "video" => "Short video",
        "newsletter" => "Newsletter section",
        "ads" => "Ad set",
        "x-thread" => "X thread",
        "ig-carousel" => "Instagram carousel",
        _ => "undefined",
    }
}
pub fn repurpose_drafts(cx: &Cx, p: &Value, site: Option<&str>) -> Value {
    Value::Array(
        REPURPOSE_START
            .iter()
            .enumerate()
            .map(|(i, k)| repurpose_one(cx, p, k, site, 1500 + i as i64 * 1200))
            .collect(),
    )
}

// ---- stops.ts -------------------------------------------------------------------------------------------------------

/// `stopNext(error)`: what to do next, from the error's own words.
pub fn stop_next(e: &str) -> &'static str {
    static MONEY: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)wallet|credit|not enough|add money|402|balance|spend limit"));
    static AI: LazyLock<Regex> = LazyLock::new(|| {
        re(r"(?i)your ai|claude|chatgpt|api key|signed out|hasn't answered|didn't answer")
    });
    static AI2: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)connect|sign|reconnect|key"));
    static GSC: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)search console"));
    static CONNECT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)connect"));
    if MONEY.is_match(e) {
        "money"
    } else if AI.is_match(e) && AI2.is_match(e) {
        "ai"
    } else if GSC.is_match(e) && CONNECT.is_match(e) {
        "gsc"
    } else {
        "retry"
    }
}
/// `addStop(s, kind, ref, text)`: one open line per job, the last 20 kept.
pub fn add_stop(cx: &mut Cx, s: &mut Value, kind: &str, r: &str, text: &str) {
    let id = cx.uid();
    let stop = json!({ "id": id, "at": cx.now, "kind": kind, "ref": r, "text": text, "next": stop_next(text) });
    let mut stops: Vec<Value> = list(&s["stops"])
        .iter()
        .filter(|x| !(x["kind"] == kind && x["ref"] == r))
        .cloned()
        .collect();
    stops.push(stop);
    let n = stops.len();
    set(
        s,
        "stops",
        Value::Array(stops.split_off(n.saturating_sub(20))),
    );
}
/// `clearStops(s, kind, ref)`: the job runs again, its stop leaves Work.
pub fn clear_stops(s: &mut Value, kind: impl Fn(&str) -> bool, r: Option<&str>) {
    let hit = |x: &Value| kind(st(&x["kind"])) && r.is_none_or(|r| x["ref"] == r);
    if !list(&s["stops"])
        .iter()
        .any(|x| hit(x) && !truthy(&x["done"]))
    {
        return;
    }
    let stops: Vec<Value> = list(&s["stops"])
        .iter()
        .map(|x| {
            if hit(x) {
                super::spread(x, &json!({ "done": true }))
            } else {
                x.clone()
            }
        })
        .collect();
    set(s, "stops", Value::Array(stops));
}

// ---- keyword-title.ts, search-kit.ts ---------------------------------------------------------------------------------

fn special(w: &str) -> Option<&'static str> {
    Some(match w {
        "ironclad" => "Ironclad",
        "juro" => "Juro",
        "pandadoc" => "PandaDoc",
        "contractworks" => "ContractWorks",
        "spotdraft" => "SpotDraft",
        "docusign" => "DocuSign",
        "salesforce" => "Salesforce",
        "notion" => "Notion",
        "slack" => "Slack",
        "vs" => "vs",
        "saas" => "SaaS",
        "clickup" => "ClickUp",
        "hubspot" => "HubSpot",
        "cert-in" => "CERT-In",
        "vciso" => "vCISO",
        "ptaas" => "PTaaS",
        "iaas" => "IaaS",
        "paas" => "PaaS",
        "ios" => "iOS",
        "e-commerce" => "e-commerce",
        _ => return None,
    })
}
const ACRONYMS: &[&str] = &[
    "ai", "llm", "llms", "dpdp", "dpdpa", "iso", "soc", "mdr", "edr", "xdr", "siem", "soar",
    "vapt", "owasp", "uae", "us", "usa", "uk", "eu", "seo", "aeo", "geo", "crm", "erp", "api",
    "apis", "b2b", "b2c", "pci", "dss", "gdpr", "hipaa", "nist", "ceh", "oscp", "oswe", "cspm",
    "cnapp", "grc", "dfir", "noc", "mssp", "msp", "ciso", "cto", "cfo", "ceo", "cmo", "iot", "ot",
    "kyc", "aml", "rbi", "sebi", "sla", "roi", "kpi", "cpc", "ppc", "ctr", "abm", "gtm", "sso",
    "mfa", "iam", "pam", "dlp", "ddos", "vpn", "ztna", "sase", "nbfc", "hr", "it", "ui", "ux",
    "faq", "pdf", "clm",
];
/// `keywordTitle(k)`: sentence case, acronyms and brands as written.
pub fn keyword_title(k: &str) -> String {
    static WS: LazyLock<Regex> = LazyLock::new(|| re(r"\s+"));
    static NOVOWEL: LazyLock<Regex> = LazyLock::new(|| re(r"^[bcdfghjklmnpqrstvwxz]{2,5}$"));
    let t = js::trim(k);
    let word = |w: &str| -> String {
        let low = w.to_lowercase();
        if let Some(x) = special(&low) {
            return x.into();
        }
        if ACRONYMS.contains(&low.as_str()) || NOVOWEL.is_match(&low) {
            return low.to_uppercase();
        }
        w.into()
    };
    let mut out = String::new();
    let mut last = 0;
    for m in WS.find_iter(t) {
        out.push_str(&word(&t[last..m.start()]));
        out.push_str(m.as_str());
        last = m.end();
    }
    out.push_str(&word(&t[last..]));
    upper_first(&out)
}
/// `t.charAt(0).toUpperCase() + t.slice(1)` (one UTF-16 unit, as JS).
pub fn upper_first(t: &str) -> String {
    let mut c = t.chars();
    match c.next() {
        Some(f) if (f as u32) < 0x10000 => format!("{}{}", f.to_uppercase(), c.as_str()),
        Some(f) => format!("{f}{}", c.as_str()),
        None => String::new(),
    }
}
/// `keywordKey(k)`: one key per search (plurals folded).
pub fn keyword_key(k: &str) -> String {
    static NON: LazyLock<Regex> = LazyLock::new(|| re(r"[^a-z0-9 ]+"));
    static ES: LazyLock<Regex> = LazyLock::new(|| re(r"(?:ches|shes|xes|sses)$"));
    let low = k.to_lowercase();
    let low = NON.replace_all(&low, " ");
    low.split(js::is_ws)
        .filter(|w| !w.is_empty())
        .map(|w| {
            let n = w.chars().count();
            if n > 4 && ES.is_match(w) {
                w[..w.len() - 2].to_owned()
            } else if n > 3 && w.ends_with('s') && !w[..w.len() - 1].ends_with('s') {
                w[..w.len() - 1].to_owned()
            } else {
                w.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
/// `pageKind(keyword, action, url)`.
pub fn page_kind(keyword: &str, action: &str, url: Option<&str>) -> &'static str {
    static SOFT: LazyLock<Regex> = LazyLock::new(|| re(r"software|tool|platform"));
    static NOTSOFT: LazyLock<Regex> = LazyLock::new(|| re(r" vs |alternative|what is"));
    static CMP: LazyLock<Regex> = LazyLock::new(|| re(r" vs |alternative"));
    static GUIDE: LazyLock<Regex> =
        LazyLock::new(|| re(r"^how |workflow|process|store|best practices"));
    if action == "improve" && url.is_some_and(|u| u.starts_with("/features")) {
        return "feature";
    }
    if keyword.contains("renewal") {
        return "renewal";
    }
    if (action == "improve" && url == Some("/"))
        || (SOFT.is_match(keyword) && !NOTSOFT.is_match(keyword))
    {
        return "product";
    }
    if CMP.is_match(keyword) {
        return "comparison";
    }
    if GUIDE.is_match(keyword) {
        return "guide";
    }
    "explainer"
}
/// `scoreOwnKeyword(keyword)` live: nothing made up, volume and difficulty 0 until research measures them.
pub fn score_own_keyword(cx: &mut Cx, keyword: &str) -> Value {
    let k = js::trim(keyword).to_lowercase();
    static CMP: LazyLock<Regex> = LazyLock::new(|| re(r"vs|alternative"));
    let ct = if CMP.is_match(&k) {
        "Comparison"
    } else if k.contains("how") {
        "How-to guide"
    } else {
        "Explainer"
    };
    let id = cx.uid();
    json!({ "id": id, "keyword": k, "related": [], "volume": 0, "tp": 0, "kd": 0, "bp": 1, "bpWhy": "You added this", "contentType": ct,
        "level": 3, "action": "new", "aiOverview": false, "why": "You added this.", "section": "new", "ticked": true, "mine": true, "ranks": {}, "gap": "missing" })
}

// ---- article.ts, markdown.ts slugFor --------------------------------------------------------------------------------

pub const DEFAULT_ARTICLE_FOLDER: &str = "content/guides";
/// `slugFor(s)`.
pub fn slug_for(s: &str) -> String {
    crate::search::publish::slug_for(s)
}
/// `pathOf(url)`: the public path of a link or path.
pub fn path_of(url: &str) -> String {
    let u = js::trim(url);
    if u.is_empty() {
        return String::new();
    }
    static ABS: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^https?://"));
    let full = if ABS.is_match(u) {
        u.to_owned()
    } else {
        format!(
            "https://x.invalid{}{u}",
            if u.starts_with('/') { "" } else { "/" }
        )
    };
    match url::Url::parse(&full) {
        Ok(x) => x.path().to_owned(),
        Err(_) => String::new(),
    }
}
/// `publicFolder(folder)`.
pub fn public_folder(folder: &str) -> String {
    static EDGES: LazyLock<Regex> = LazyLock::new(|| re(r"^/+|/+$"));
    static ROOT: LazyLock<Regex> =
        LazyLock::new(|| re(r"(?i)^(?:src/)?(?:content|public|pages|app)/"));
    static POSTS: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^_posts$"));
    let f = EDGES.replace_all(folder, "");
    let f = ROOT.replace(&f, "");
    let f = POSTS.replace(&f, "blog");
    if f.is_empty() {
        String::new()
    } else {
        format!("/{f}/")
    }
}
/// `isArticlePath(url, folder)`.
pub fn is_article_path(url: &str, folder: &str) -> bool {
    static DIR: LazyLock<Regex> = LazyLock::new(|| {
        re(
            r"(?i)^/(?:[a-z0-9-]+/)?(?:blog|blogs|guides?|articles?|insights|news|posts|learn|knowledge|knowledge-base|resources/(?:blog|articles|guides))/[^/?#]+",
        )
    });
    let p = path_of(url);
    if p.is_empty() || p == "/" {
        return false;
    }
    let f = public_folder(folder);
    if !f.is_empty() && p.to_lowercase().starts_with(&f.to_lowercase()) && p.len() > f.len() {
        return true;
    }
    DIR.is_match(&p)
}
/// A leftover in a draft: (blockId, kind, text).
pub struct Leftover {
    pub kind: &'static str,
    pub text: String,
}
const FILLER: &[&str] = &[
    "new heading",
    "new paragraph",
    "new paragraph.",
    "1. first step\n2. second step",
    "lorem ipsum",
];
/// `leftovers(blocks)`: blanks, filler and a too-short draft.
pub fn leftovers(blocks: &[Value]) -> Vec<Leftover> {
    static ANSWER: LazyLock<Regex> = LazyLock::new(|| re(r"^Answer: .+"));
    static LOREM: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^lorem ipsum"));
    let mut out = vec![];
    let mut hints = 0;
    for b in blocks {
        if b["kind"] == "image" {
            continue;
        }
        let t = js::trim(st(&b["text"]));
        if let Some(m) = crate::search::article::blank_in(t) {
            out.push(Leftover {
                kind: "blank",
                text: m.into(),
            });
            continue;
        }
        if ANSWER.is_match(t) {
            hints += 1;
            continue;
        }
        if FILLER.contains(&t.to_lowercase().as_str()) || LOREM.is_match(t) {
            out.push(Leftover {
                kind: "filler",
                text: t.split('\n').next().unwrap_or("").into(),
            });
        } else if t.is_empty() && b["kind"] != "h1" {
            let what = match st(&b["kind"]) {
                "h2" => "heading",
                "list" => "list",
                _ => "paragraph",
            };
            out.push(Leftover {
                kind: "empty",
                text: what.into(),
            });
        }
    }
    if hints > 0 {
        out.push(Leftover {
            kind: "empty",
            text: if hints == 1 {
                "section to write".into()
            } else {
                format!("{hints} sections to write")
            },
        });
    }
    let words: usize = blocks
        .iter()
        .filter(|b| !["h1", "h2", "image"].contains(&st(&b["kind"])))
        .map(|b| {
            st(&b["text"])
                .split(js::is_ws)
                .filter(|w| !w.is_empty())
                .count()
        })
        .sum();
    if words == 0 && !blocks.is_empty() {
        out.insert(
            0,
            Leftover {
                kind: "empty",
                text: crate::search::article::NO_TEXT.into(),
            },
        );
    }
    out
}
/// `leftoverLine(l)`.
pub fn leftover_line(l: &Leftover) -> String {
    static SECTIONS: LazyLock<Regex> = LazyLock::new(|| re(r"sections? to write$"));
    match l.kind {
        "blank" => format!("A blank to fill in: {}", l.text),
        "filler" => format!("Leftover text: “{}”", l.text),
        _ if l.text == crate::search::article::NO_TEXT => {
            "The draft has no text yet. Write it first".into()
        }
        _ if SECTIONS.is_match(&l.text) => format!(
            "{} still to write: the grey hints show what each answers",
            if l.text.starts_with(|c: char| c.is_ascii_digit()) {
                l.text.as_str()
            } else {
                "1 section"
            }
        ),
        _ => format!("An empty {}: type in it or delete it", l.text),
    }
}

// ---- page-review.ts ---------------------------------------------------------------------------------------------------

pub fn outline_check_on(s: &Value) -> bool {
    s["checks"]["outline"] != false
}
pub fn needs_meaning(p: &Value) -> bool {
    truthy(&p["research"]["meaning"]) && !truthy(&p["meaning"])
}
/// `searchFor(keyword, term, label)`.
pub fn search_for(keyword: &str, term: &str, label: &str) -> String {
    let t: String = term.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    match Regex::new(&format!(r"(?i)\b{t}\b")) {
        Ok(r) if r.is_match(keyword) => r.replace(keyword, regex::NoExpand(label)).into_owned(),
        _ => format!("{keyword} {label}"),
    }
}
/// `writerNotes(p)`: the page's instructions with the meaning line.
pub fn writer_notes(p: &Value) -> Option<String> {
    let m = &p["meaning"];
    let line = if truthy(m) {
        let not: Vec<String> = list(&m["not"]).iter().map(js::string).collect();
        format!(
            "\"{}\" here means {}{}.",
            st(&m["term"]),
            st(&m["label"]),
            if !not.is_empty() {
                format!(
                    ", not {}. Leave out anything about {}",
                    not.join(" or "),
                    not.join(" or ")
                )
            } else {
                String::new()
            }
        )
    } else {
        String::new()
    };
    let parts: Vec<String> = [js::tpl(&p["instructions"]), line]
        .into_iter()
        .zip([truthy(&p["instructions"]), true])
        .filter(|(x, keep)| *keep && !x.is_empty())
        .map(|(x, _)| x)
        .collect();
    let j = parts.join("\n");
    (!j.is_empty()).then_some(j)
}

// ---- articles.ts ------------------------------------------------------------------------------------------------------

/// `folderOf(s)`.
pub fn folder_of(s: &Value) -> String {
    let p = &s["connections"]["publish"];
    if truthy(&p["folder"]) {
        return js::string(&p["folder"]);
    }
    if p["detected"]["kind"] == "github" && truthy(&p["detected"]["folder"]) {
        return js::string(&p["detected"]["folder"]);
    }
    String::new()
}
const UPGRADE_SKIP: &[&str] = &["published", "pr", "stopped"];
/// `needsUpgrade(s)`.
pub fn needs_upgrade(s: &Value) -> bool {
    let folder = folder_of(s);
    list(&s["candidates"])
        .iter()
        .any(|c| c["action"] == "improve")
        || list(&s["pages"]).iter().any(|p| {
            p["action"] == "improve"
                && truthy(&p["url"])
                && !truthy(&p["replaceOk"])
                && !truthy(&p["rewriteOk"])
                && !UPGRADE_SKIP.contains(&st(&p["state"]))
                && !is_article_path(st(&p["url"]), &folder)
        })
}
/// `upgradeArticles(s)`: old "replace your service page" work becomes new articles that link to it.
pub fn upgrade_articles(cx: &mut Cx, s: &mut Value) -> bool {
    static OLD: LazyLock<Regex> = LazyLock::new(|| re(r"^Improve [^:]+: already on your site\. ?"));
    let mut changed = false;
    for c in arr(s, "candidates").iter_mut() {
        if c["action"] != "improve" {
            continue;
        }
        set(c, "action", json!("new"));
        if truthy(&c["url"]) && c["url"] != "/" {
            let u = c["url"].clone();
            set(c, "linksTo", u);
        }
        unset(c, "url");
        let base = if c["why"].is_null() {
            String::new()
        } else {
            js::string(&c["why"])
        };
        let why = OLD.replace(&base, "").into_owned();
        let tail = if truthy(&c["linksTo"]) {
            format!(" Links to your {} page.", js::string(&c["linksTo"]))
        } else {
            String::new()
        };
        set(c, "why", json!(format!("{why}{tail}")));
        changed = true;
    }
    let folder = folder_of(s);
    let mut moved: Vec<String> = vec![];
    let n = list(&s["pages"]).len();
    for i in 0..n {
        let p = &s["pages"][i];
        if p["action"] != "improve"
            || !truthy(&p["url"])
            || truthy(&p["replaceOk"])
            || truthy(&p["rewriteOk"])
        {
            continue;
        }
        if UPGRADE_SKIP.contains(&st(&p["state"])) || is_article_path(st(&p["url"]), &folder) {
            continue;
        }
        let was = js::string(&p["url"]);
        let p = page_mut(s, i);
        set(p, "action", json!("new"));
        set(p, "linksTo", json!(was));
        unset(p, "url");
        if truthy(&p["publish"]) && !truthy(&p["publish"]["prUrl"]) && p["state"] == "approved" {
            unset(p, "publish");
            set(p, "checkAttempts", json!(0));
        }
        page_log(
            cx,
            p,
            &format!("Now a new article: it links to your {was} page instead of replacing it"),
        );
        moved.push(if p["outline"]["title"].is_string() {
            st(&p["outline"]["title"]).to_owned()
        } else {
            js::string(&p["keyword"])
        });
        changed = true;
    }
    if !moved.is_empty() {
        let text = if moved.len() == 1 {
            format!(
                "“{}” is now a new article. Your existing page stays as it is.",
                moved[0]
            )
        } else {
            format!(
                "{} articles are now new articles. Your existing pages stay as they are.",
                moved.len()
            )
        };
        notify(cx, s, &text, "/content");
    }
    changed
}
/// `placeLinksTo(p)`: a new article on a topic the site already has a page for links to that page.
pub fn place_links_to(cx: &mut Cx, p: &mut Value) -> R<()> {
    if !truthy(&p["linksTo"]) || !truthy(&p["outline"]) || list(&p["versions"]).is_empty() {
        return Ok(());
    }
    let to = js::string(&p["linksTo"]);
    let blocks = current_blocks(p)?.clone();
    let text = blocks
        .iter()
        .filter(|b| !st(&b["text"]).starts_with("Related: "))
        .map(|b| js::string(&b["text"]))
        .collect::<Vec<_>>()
        .join("\n")
        .to_lowercase();
    let li = list(&p["outline"]["linksOut"])
        .iter()
        .position(|x| path_of(st(&x["url"])) == to || x["url"] == to.as_str());
    if let Some(i) = li {
        let l = &p["outline"]["linksOut"][i];
        if truthy(&l["anchor"]) && text.contains(&js::string(&l["anchor"]).to_lowercase()) {
            set(&mut obj(p)["outline"]["linksOut"][i], "placed", json!(true));
            return Ok(());
        }
    }
    let words = to.split('/').rfind(|x| !x.is_empty()).unwrap_or("");
    static SEP: LazyLock<Regex> = LazyLock::new(|| re(r"[-_]+"));
    let words = js::trim(&SEP.replace_all(words, " ")).to_owned();
    let had = li.map(|i| js::trim(st(&p["outline"]["linksOut"][i]["anchor"])).to_owned());
    let anchor = match had.filter(|x| !x.is_empty()) {
        Some(a) => a,
        None if !words.is_empty() => words,
        None => js::string(&p["keyword"]),
    };
    let li = match li {
        Some(i) => {
            set(
                &mut obj(p)["outline"]["linksOut"][i],
                "anchor",
                json!(anchor),
            );
            i
        }
        None => {
            let lo = arr(&mut obj(p)["outline"], "linksOut");
            lo.push(json!({ "url": to, "anchor": anchor }));
            lo.len() - 1
        }
    };
    static FAQ: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(?:faq|frequently asked)"));
    let faq = blocks
        .iter()
        .position(|b| b["kind"] == "h2" && FAQ.is_match(st(&b["text"])));
    let related = blocks
        .iter()
        .position(|b| st(&b["text"]).starts_with("Related: "));
    let at = faq.or(related).unwrap_or(blocks.len());
    let id = cx.uid();
    current_blocks(p)?.insert(
        at,
        json!({ "id": id, "kind": "p", "text": format!("To see how we can help with this, read about our {anchor}.") }),
    );
    set(
        &mut obj(p)["outline"]["linksOut"][li],
        "placed",
        json!(true),
    );
    Ok(())
}

// ---- money.ts, search-costs.ts spent --------------------------------------------------------------------------------

/// `money(usd)`: $1,234.50 · $0.42 · $0.017 · $0.
pub fn money(n: f64) -> String {
    if !n.is_finite() || n == 0. {
        return "$0".into();
    }
    let a = n.abs();
    let sign = if n < 0. { "−" } else { "" };
    let s = if a >= 1. {
        let cents = a % 1. != 0.;
        let r = if cents { js::round(a * 100.) / 100. } else { a };
        let whole = js::locale(r.trunc());
        if cents {
            let f = js::to_fixed(r, 2);
            format!("{whole}.{}", f.rsplit('.').next().unwrap_or("00"))
        } else {
            whole
        }
    } else if a >= 0.1 {
        js::to_fixed(a, 2)
    } else {
        let d = (1. - a.log10().floor()).clamp(2., 6.) as usize;
        let s = js::to_fixed(a, d);
        static ZEROS: LazyLock<Regex> = LazyLock::new(|| re(r"(\.\d*?[1-9])0+$"));
        let s = ZEROS.replace(&s, "$1").into_owned();
        if s.parse::<f64>().unwrap_or(0.) == 0. {
            "0.000001".into()
        } else {
            s
        }
    };
    format!("{sign}${s}")
}
/// `spent(usd)`: " · cost $0.42", or nothing when no cost came back.
pub fn spent(v: &Value) -> String {
    if v.is_null() {
        return String::new();
    }
    let n = js::to_number(v);
    if !n.is_finite() {
        return String::new();
    }
    format!(" · cost {}", money(n))
}
