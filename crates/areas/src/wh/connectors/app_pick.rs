//! What to copy from a tool the app has never seen: its own list of actions says which ones only read, what each takes
//! and how it pages. The lists a marketing team asks about (contacts, deals, campaigns, orders, form answers…) come
//! first, and a list that sits inside another (a form's answers, a site's pages) is read for each of those.

use regex::Regex;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashSet};
use std::sync::LazyLock;

/// At most this many lists of one tool: every list is at least one call at each update.
pub const LISTS: usize = 8;

const WORDS: &[&str] = &[
    "contact",
    "lead",
    "deal",
    "opportunit",
    "compan",
    "organi",
    "account",
    "customer",
    "campaign",
    "subscriber",
    "audience",
    "list",
    "order",
    "invoice",
    "subscription",
    "charge",
    "payment",
    "product",
    "form",
    "response",
    "submission",
    "event",
    "meeting",
    "activit",
    "conversation",
    "ticket",
    "person",
    "people",
    "user",
    "email",
    "page",
    "post",
    "site",
    "item",
    "task",
    "issue",
    "project",
    "note",
    "segment",
    "flow",
    "report",
    "metric",
    "stat",
];
const WHOLE: &[&str] = &[
    "contact",
    "lead",
    "deal",
    "opportunity",
    "company",
    "organization",
    "account",
    "customer",
    "campaign",
    "subscriber",
    "audience",
    "list",
    "order",
    "invoice",
    "subscription",
    "charge",
    "payment",
    "product",
    "form",
    "response",
    "submission",
    "event",
    "meeting",
    "activity",
    "conversation",
    "ticket",
    "person",
    "people",
    "user",
    "email",
    "page",
    "post",
    "site",
    "item",
    "task",
    "issue",
    "project",
    "note",
    "segment",
    "flow",
    "report",
];
const VERBS: &[&str] = &[
    "LIST", "GET", "FETCH", "SEARCH", "FIND", "QUERY", "RETRIEVE",
];
const CHANGES: &[&str] = &[
    "CREATE", "UPDATE", "DELETE", "ADD", "SEND", "REMOVE", "SET", "UPSERT", "ARCHIVE", "BULK",
    "BATCH", "COUNT", "EXPORT", "RUN",
];
const SMALL: &[&str] = &[
    "ALL",
    "V1",
    "V2",
    "V3",
    "V4",
    "API",
    "THE",
    "A",
    "OF",
    "S",
    "BY",
    "ID",
    "IN",
    "FOR",
    "FROM",
    "PAGINATED",
    "MULTIPLE",
    "USER",
    "ACCOUNT",
];
/// Never copied: keys and settings, and lists that say nothing about the company's marketing.
static NEVER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"TOKEN|SECRET|API_?KEY|KEYPAIR|CREDENTIAL|PASSWORD|WEBHOOK|PERMISSION|SCOPE|CURRENC|COUNTR|TIMEZONE|LOCALE|LANGUAGE|SCHEMA|ROLE|FIELD|TEMPLATE|SETTING|CONFIG|ATTACHMENT|BLOCK|ICON|LABEL|FILTER|_TYPES?$|AUDIT|LOGO|DEPRECATED|DOMAIN|WARMUP|REACTION|EMOJI|FONT|ASSET|FILE|FOLDER|SCIM|SCRIPT|REMOTE|DELETED|ARCHIVED|TRASH|METADATA|CATEGOR|PREFERENCE|INVITE|REDIRECT|GATEWAY|TAX|SHIPPING|COUPON|TERMINAL|TEST|ENUM|PLAN_|EXPERIMENT|FEATURE_FLAG").expect("re")
});
static LATER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"BETA|DRAFT|IDENTIT|FORWARD|USAGE|BILLING|PLUGIN|SKIP|BOOKMARK|INSTALLATION|MACRO|TRIGGER|JOB|CATALOG|CHANGELOG|CRAWLER|ANNOTATION|THEME|MEMBERSHIP|RELATIONSHIP|SCHEDULED_MESSAGE|POPULAR|CONTROVERSIAL|_IDS$|BRAND_AGENT|AUTOMATION|VENDOR|RATE|WORKSPACE|TEAM|VIEW|STAGE|GROUP|TAG|MODMAIL|NOTIFICATION|COLLECT").expect("re")
});
static SAYS_LIST: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(lists?\b|retrieves? (a )?(paginated )?(list|all)|(get|fetch)(es)? (all|a list)|returns? (a list|all|every))").expect("re")
});
static PARENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(.+?)_?(id|gid|uuid|key)$").expect("re"));
static SINCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(updated|modified|changed|lastmodified|lastupdated)(at|on|time|date)?(since|after|from|gte|min)$|^since(updated|modified)$").expect("re")
});

/// Costs the company money, credits or units each time (or uses something up): never made by itself.
static PAID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bmetered\b|\bbilled (per|at|to|on|by|for|each)\b|\b(is|are|be|gets?|opened|each|every|calls?|requests?|results?) charged\b|\bcharged? (per|for each|to the account|\d)|\bcharges \d|\bcharges? (apply|applies|depends?|behaviou?r)|\bcosts?:? ?(about |around |up to )?\$?\d|\b\d+ (api )?(credits?|units?)\b|\bcredits? (per|each)\b|\b(spends?|uses?|deducts?|burns?) .{0,20}\b(credits?|units?|quota)\b|\bconsum(e|es|ed|ing)\b|\bcosts? (one|a|two|five|ten) (api )?(credit|unit)|\bpaid [^ ]{0,40} ?call|\bper[- ]call (price|cost|charge)|\bpay[- ]per|net-new|\b(company|companies|people|contacts?|organization|prospects?|b2b|lead) database").expect("re")
});
/// "This read does not consume credits": says so because its neighbours do.
static FREE_OF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(without|not|never|no)\b[^.;]{0,40}?\b(credits?|units?|charged?|quota)\b|\b0 credits\b|\bcosts?:? ?(free|0\b|nothing)|\$0(\.0+)? per").expect("re")
});
/// The price Composio itself publishes for an action ("$0.006 per 10 API units used"), when it's more than nothing.
static PRICE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\$\s?(\d[\d,]*(?:\.\d+)?|\.\d+)").expect("re"));
fn priced(said: &str) -> bool {
    PRICE
        .captures_iter(said)
        .any(|c| c[1].replace(',', "").parse::<f64>().is_ok_and(|n| n > 0.))
}
/// Tools that sell data by the lookup, whatever an action's own words say: nothing of theirs is read by itself.
const METERED: &[&str] = &[
    "accu_weather",
    "ahrefs",
    "akta",
    "alpha_vantage",
    "api_ninjas",
    "api_sports",
    "apify",
    "apiverve",
    "artificial_analysis",
    "aviato",
    "benzinga",
    "blitz_api",
    "brandfetch",
    "brightdata",
    "clearbit",
    "coingecko",
    "companyenrich",
    "contactout",
    "coresignal",
    "crustdata",
    "dataforb2b",
    "dataforseo",
    "diffbot",
    "dropcontact",
    "dropleads",
    "exa",
    "fiber",
    "findymail",
    "finnhub",
    "firecrawl",
    "fullenrich",
    "getleads",
    "google_maps",
    "icypeas",
    "leadmagic",
    "leadsforge",
    "listennotes",
    "lusha",
    "moz",
    "people_data_labs",
    "peopledatalabs",
    "perplexityai",
    "prospeo",
    "rocketreach",
    "scrapingbee",
    "semrush",
    "serpapi",
    "similarweb",
    "snov_io",
    "tavily",
    "tryfundable",
    "yousearch",
    "zenrows",
    "zoominfo",
    // These two hold the company's own contacts as well: those are read (OWN_TOO), their lookups never.
    "apollo",
    "hunter",
];
const OWN_TOO: &[&str] = &["apollo", "hunter"];
/// Sells data by the lookup: known to, or a quarter of what it does has a price.
fn sells(toolkit: &str, actions: &[Value]) -> bool {
    let t = toolkit.trim_end_matches("_mcp");
    if OWN_TOO.contains(&t) {
        return false;
    }
    let with = actions
        .iter()
        .filter(|a| priced(a["instant"]["price"]["description"].as_str().unwrap_or("")))
        .count();
    METERED.contains(&t) || with * 4 > actions.len()
}
/// Does it cost something each time? By the price published for it, or by its own words.
pub fn paid(t: &Value) -> bool {
    let about = t["description"].as_str().unwrap_or("");
    let price = t["instant"]["price"]["description"].as_str().unwrap_or("");
    let said = about.split_once("Instant pricing").map_or("", |x| x.1);
    priced(price) || priced(said) || PAID.is_match(&FREE_OF.replace_all(about, ""))
}
/// Searches that look only through the company's own records. Any other search or lookup may be through somebody
/// else's data, and paid: it's made when a person asks, and never by itself.
const OWN_SEARCH: &[&str] = &[
    "APOLLO_SEARCH_CONTACTS",
    "APOLLO_SEARCH_ACCOUNTS",
    "NOTION_SEARCH_NOTION_PAGE",
];
fn looks_up(toolkit: &str, slug: &str) -> bool {
    bare(toolkit, slug).split('_').any(|w| {
        matches!(
            w,
            "SEARCH"
                | "FIND"
                | "LOOKUP"
                | "QUERY"
                | "ENRICH"
                | "ENRICHMENT"
                | "MATCH"
                | "DISCOVER"
                | "SCRAPE"
                | "CRAWL"
                | "SIMILAR"
                | "SUGGEST"
                | "SUGGESTIONS"
                | "RESEARCH"
                | "GENERATE"
                | "ANALYZE"
                | "VERIFY"
        )
    }) && !OWN_SEARCH.contains(&slug)
}
/// May a read an agent made be made again by itself? Only one that surely costs nothing.
pub fn again(toolkit: &str, definition: &Value) -> bool {
    let slug = definition["slug"].as_str().unwrap_or("");
    !METERED.contains(&toolkit.trim_end_matches("_mcp"))
        && !paid(definition)
        && !looks_up(toolkit, slug)
        && only_reads(definition)
}

const SIZE: &[&str] = &[
    "limit",
    "pagesize",
    "perpage",
    "maxresults",
    "count",
    "first",
    "top",
    "size",
    "resultsperpage",
    "numperpage",
];
const NEXT: &[&str] = &[
    "cursor",
    "pagetoken",
    "nextpagetoken",
    "nextcursor",
    "startcursor",
    "after",
    "startingafter",
    "pagecursor",
    "nexttoken",
    "continuationtoken",
    "pageafter",
    "bookmark",
    "pageinfo",
];
fn plain(k: &str) -> String {
    k.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

/// One list to copy: the action, what it's given, and how to go on to the next page.
#[derive(Clone, Debug, PartialEq)]
pub struct Read {
    /// What its records are called: "deals".
    pub object: String,
    pub action: String,
    pub inputs: Map<String, Value>,
    /// (the input's name, `cursor` | `page` | `offset` | `id`: the last record's own id).
    pub next: Option<(String, String)>,
    pub size: usize,
    /// The input that asks only for what changed since a time.
    pub since: Option<String>,
    /// Asked for newest first.
    pub newest: bool,
    /// Read once for each record of another list: (that list, the input its id goes in, the id is a number).
    pub inside: Option<(String, String, bool)>,
}

impl Read {
    pub fn to_json(&self) -> Value {
        json!({ "object": self.object, "action": self.action, "inputs": self.inputs, "next": self.next, "size": self.size,
                "since": self.since, "newest": self.newest, "inside": self.inside })
    }
    pub fn from_json(v: &Value) -> Option<Self> {
        let s = |k: &str| v[k].as_str().map(str::to_owned);
        Some(Read {
            object: s("object")?,
            action: s("action")?,
            inputs: v["inputs"].as_object().cloned().unwrap_or_default(),
            next: serde_json::from_value(v["next"].clone()).ok().flatten(),
            size: v["size"].as_u64().unwrap_or(0) as usize,
            since: s("since"),
            newest: v["newest"] == json!(true),
            inside: serde_json::from_value(v["inside"].clone()).ok().flatten(),
        })
    }
}

/// The action's name without its tool's: PIPEDRIVE_LIST_DEALS → LIST_DEALS.
fn bare(toolkit: &str, slug: &str) -> String {
    let pre = format!("{}_", toolkit.to_uppercase());
    let mut s = slug.to_uppercase();
    while let Some(r) = s.strip_prefix(&pre) {
        s = r.to_owned();
    }
    s
}
/// "companies" → "company".
fn one(x: &str) -> String {
    if let Some(r) = x.strip_suffix("ies") {
        format!("{r}y")
    } else if x.ends_with('s') && !x.ends_with("ss") && !x.ends_with("us") {
        x[..x.len() - 1].to_owned()
    } else {
        x.to_owned()
    }
}
fn many(x: &str) -> String {
    if x == "people" || x.ends_with('s') {
        x.to_owned()
    } else if let Some(r) = x
        .strip_suffix('y')
        .filter(|r| !r.ends_with(['a', 'e', 'o']))
    {
        format!("{r}ies")
    } else {
        format!("{x}s")
    }
}
/// What an action's records are, one of them: LIST_DEALS → "deal".
fn noun(toolkit: &str, slug: &str) -> String {
    let b = bare(toolkit, slug);
    let own = toolkit.to_uppercase();
    let mut w: Vec<&str> = b
        .split('_')
        .filter(|x| !x.is_empty() && *x != own)
        .collect();
    if w.is_empty() {
        w = b.split('_').collect();
    }
    let last = w.last().copied().unwrap_or("");
    let kept: Vec<&str> = w
        .iter()
        .copied()
        .enumerate()
        .filter(|(i, x)| {
            // GET_LISTS keeps "lists"; LIST_ACCOUNTS keeps "accounts".
            !VERBS.contains(x) && !SMALL.contains(x)
                || (*i == w.len() - 1 && *x == last && !VERBS.contains(x))
        })
        .map(|(_, x)| x)
        .collect();
    let mut kept: Vec<String> = kept.iter().map(|x| x.to_lowercase()).collect();
    if let Some(l) = kept.last_mut() {
        *l = one(l);
    }
    kept.join("_")
}
/// The name records of any read are kept under ("deals").
pub fn object_of(toolkit: &str, slug: &str) -> String {
    let n = noun(toolkit, slug);
    if n.is_empty() {
        bare(toolkit, slug).to_lowercase()
    } else {
        many(&n)
    }
}

struct Seen<'a> {
    slug: &'a str,
    props: &'a Map<String, Value>,
    required: Vec<&'a str>,
    noun: String,
    score: i32,
}

fn only_reads(t: &Value) -> bool {
    let tag = |k: &str| {
        t["tags"]
            .as_array()
            .is_some_and(|a| a.iter().any(|x| x == k))
    };
    tag("readOnlyHint") && !tag("destructiveHint")
}

fn seen<'a>(toolkit: &str, t: &'a Value) -> Option<Seen<'a>> {
    static NONE: LazyLock<Map<String, Value>> = LazyLock::new(Map::new);
    let slug = t["slug"].as_str()?;
    let about = t["description"].as_str().unwrap_or("").trim();
    if !only_reads(t)
        || t["is_deprecated"] == json!(true)
        || paid(t)
        || looks_up(toolkit, slug)
        || about
            .get(..40)
            .unwrap_or(about)
            .to_lowercase()
            .contains("deprecated")
    {
        return None;
    }
    let b = bare(toolkit, slug);
    let w: Vec<&str> = b.split('_').collect();
    if !w.iter().any(|x| VERBS.contains(x))
        || w.iter().any(|x| CHANGES.contains(x))
        || NEVER.is_match(&b)
    {
        return None;
    }
    let props = t["input_parameters"]["properties"]
        .as_object()
        .unwrap_or(&NONE);
    let named = |x: &str| w.contains(&x);
    let paged = props.keys().any(|k| SIZE.contains(&plain(k).as_str()));
    if !(named("LIST") || named("ALL") || paged || SAYS_LIST.is_match(about)) {
        return None;
    }
    let noun = noun(toolkit, slug);
    if noun.is_empty() {
        return None;
    }
    // Required, and nothing to fall back on.
    let required = t["input_parameters"]["required"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|k| {
            props
                .get(*k)
                .is_none_or(|p| p.get("default").is_none_or(Value::is_null))
        })
        .collect();
    let mut score = match WORDS.iter().position(|x| noun.contains(x)) {
        Some(i) => 60 - i as i32,
        None => -40,
    };
    if named("LIST") || named("ALL") {
        score += 10;
    }
    if paged {
        score += 10;
    }
    if WHOLE.contains(&noun.as_str()) {
        score += 30;
    }
    if LATER.is_match(&b) {
        score -= 60;
    }
    score -= 4 * w.len() as i32;
    Some(Seen {
        slug,
        props,
        required,
        noun,
        score,
    })
}

fn is_number(p: &Value) -> bool {
    matches!(p["type"].as_str(), Some("integer" | "number"))
}

fn read(s: &Seen<'_>) -> Read {
    let mut inputs = Map::new();
    let (mut next, mut since, mut size) = (None, None, 0);
    for (k, p) in s.props {
        let n = plain(k);
        if n == "sinceid" {
            // Everything after an id, in the order of ids.
            next = Some((k.clone(), "id".to_owned()));
        } else if next
            .as_ref()
            .is_some_and(|x: &(String, String)| x.1 == "id")
            && (NEXT.contains(&n.as_str()) || matches!(n.as_str(), "page" | "offset"))
        {
        } else if SIZE.contains(&n.as_str())
            && size == 0
            && (is_number(p) || p.get("type").is_none())
        {
            size = p["maximum"].as_f64().map_or(100., |m| m.min(100.)).max(1.) as usize;
            inputs.insert(k.clone(), json!(size));
        } else if NEXT.contains(&n.as_str()) {
            next = Some((k.clone(), "cursor".to_owned()));
        } else if matches!(n.as_str(), "page" | "pagenumber" | "pageno") && next.is_none() {
            // A few tools call their cursor "page": a word, not a number.
            next = Some((
                k.clone(),
                if is_number(p) { "page" } else { "cursor" }.to_owned(),
            ));
        } else if matches!(
            n.as_str(),
            "offset" | "skip" | "startat" | "start" | "startindex"
        ) && next.is_none()
            && (is_number(p) || n == "offset")
        {
            // A few call their cursor "offset": a word again.
            next = Some((
                k.clone(),
                if is_number(p) { "offset" } else { "cursor" }.to_owned(),
            ));
        } else if SINCE.is_match(&n) && p["type"].as_str() == Some("string") {
            since = Some(k.clone());
        }
    }
    // Newest first, where both the field and the direction are its own choices.
    let pick = |names: &[&str], want: &[&str]| -> Option<(String, Value)> {
        s.props.iter().find_map(|(k, p)| {
            if !names.contains(&plain(k).as_str()) {
                return None;
            }
            let all = p["enum"].as_array()?;
            want.iter().find_map(|w| {
                all.iter()
                    .find(|v| v.as_str().is_some_and(|v| plain(v).starts_with(w)))
                    .map(|v| (k.clone(), v.clone()))
            })
        })
    };
    let by = pick(
        &["sortby", "orderby", "sort", "sortfield", "sortkey"],
        &["updat", "modif", "lastmodif", "creat", "addtime", "date"],
    );
    let dir = pick(
        &[
            "sortdirection",
            "sortorder",
            "order",
            "direction",
            "orderdirection",
            "sortdir",
        ],
        &["desc"],
    );
    let newest = by.is_some() && dir.is_some();
    if let (Some(b), Some(d)) = (by, dir) {
        inputs.insert(b.0, b.1);
        inputs.insert(d.0, d.1);
    }
    Read {
        object: many(&s.noun),
        action: s.slug.to_owned(),
        inputs,
        next,
        size,
        since,
        newest,
        inside: None,
    }
}

/// The lists to copy from a tool, the most useful first.
pub fn pick(toolkit: &str, actions: &[Value]) -> Vec<Read> {
    if sells(toolkit, actions) {
        return vec![];
    }
    let mut all: Vec<Seen<'_>> = actions.iter().filter_map(|t| seen(toolkit, t)).collect();
    all.sort_by(|a, b| b.score.cmp(&a.score).then(a.slug.cmp(b.slug)));
    // A list that needs nothing, one per kind of record.
    let mut top: BTreeMap<String, &Seen<'_>> = BTreeMap::new();
    for s in all.iter().filter(|s| s.required.is_empty()) {
        top.entry(s.noun.clone()).or_insert(s);
    }
    // One inside another of them: it needs that one's id and nothing else.
    let mut kids: Vec<(i32, Read)> = vec![];
    let mut had: HashSet<&str> = HashSet::new();
    for s in all.iter().filter(|s| s.required.len() == 1) {
        if top.contains_key(&s.noun) || had.contains(s.noun.as_str()) {
            continue;
        }
        let key = s.required[0];
        let Some(m) = PARENT.captures(key) else {
            continue;
        };
        let want = snake(&m[1]);
        let parent = top.keys().find(|k| **k == want).or_else(|| {
            let end = format!("_{want}");
            top.keys().find(|k| k.ends_with(&end))
        });
        if let Some(p) = parent.filter(|p| **p != s.noun) {
            had.insert(&s.noun);
            let mut r = read(s);
            r.inside = Some((
                many(p),
                key.to_owned(),
                s.props.get(key).is_some_and(is_number),
            ));
            kids.push((s.score - 15, r));
        }
    }
    let mut out: Vec<(i32, Read)> = top
        .values()
        .filter(|s| s.score > 0)
        .map(|s| (s.score, read(s)))
        .collect();
    out.extend(kids.into_iter().filter(|k| k.0 > 15));
    out.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.object.cmp(&b.1.object)));
    out.truncate(LISTS);
    // What a kept list sits in comes along, or it could never be read.
    let missing: Vec<String> = out
        .iter()
        .filter_map(|(_, r)| r.inside.as_ref().map(|i| i.0.clone()))
        .filter(|p| !out.iter().any(|(_, r)| r.object == *p))
        .collect();
    for p in missing {
        if !out.iter().any(|(_, r)| r.object == p)
            && let Some(s) = top.values().find(|s| many(&s.noun) == p)
        {
            out.push((s.score, read(s)));
        }
    }
    let mut out: Vec<Read> = out.into_iter().map(|x| x.1).collect();
    out.sort_by_key(|r| r.inside.is_some());
    out
}
/// "formId" → "form", "site_id" → "site" (the id part is already off).
fn snake(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        if c.is_ascii_uppercase() && !o.is_empty() && !o.ends_with('_') {
            o.push('_');
        }
        o.push(c.to_ascii_lowercase());
    }
    o.trim_end_matches('_').to_owned()
}

// ---- reading an answer ------------------------------------------------------------------------------------------------

/// The records in an answer: the longest list of objects in it, however deep the tool put it. One lone object is one
/// record.
pub fn records(data: &Value) -> Vec<Value> {
    fn find<'a>(v: &'a Value, deep: usize, best: &mut Option<(usize, &'a Vec<Value>)>) {
        if deep > 5 {
            return;
        }
        match v {
            Value::Array(a) => {
                let n = a.iter().filter(|x| x.is_object()).count();
                // The nearest list wins a tie: a record's own lists are deeper.
                if n > 0 && n * 2 > a.len() && best.is_none_or(|b| deep < b.0) {
                    *best = Some((deep, a));
                }
            }
            Value::Object(m) => m.values().for_each(|x| find(x, deep + 1, best)),
            _ => {}
        }
    }
    let mut best = None;
    find(data, 0, &mut best);
    match best {
        Some((_, a)) => a.iter().filter(|x| x.is_object()).cloned().collect(),
        // An empty list is no records, not one.
        None if has_empty_list(data) => vec![],
        None => {
            let mut v = data;
            while let Some(m) = v.as_object().filter(|m| m.len() == 1) {
                match m.values().next() {
                    Some(x) if x.is_object() => v = x,
                    _ => break,
                }
            }
            v.as_object()
                .filter(|m| !m.is_empty())
                .map(|_| vec![v.clone()])
                .unwrap_or_default()
        }
    }
}
fn has_empty_list(v: &Value) -> bool {
    match v {
        Value::Array(a) => a.is_empty(),
        Value::Object(m) => m.values().any(has_empty_list),
        _ => false,
    }
}

/// Where the next page starts, when the answer says so.
pub fn next_token(data: &Value) -> Option<Value> {
    const KEYS: &[&str] = &[
        "nextcursor",
        "nextpagetoken",
        "nextpagecursor",
        "nexttoken",
        "endcursor",
        "nextstartcursor",
        "nextstartingafter",
        "aftercursor",
        "startingafter",
        "after",
        "nextpage",
        "continuationtoken",
        "cursor",
        "offset",
        "next",
    ];
    fn walk(v: &Value, deep: usize, out: &mut Vec<(usize, Value)>) {
        let Value::Object(m) = v else { return };
        for (k, x) in m {
            let k = plain(k);
            match x {
                Value::String(s) if !s.is_empty() && !s.starts_with("http") => {
                    if let Some(i) = KEYS.iter().position(|q| *q == k) {
                        out.push((i, x.clone()));
                    }
                }
                Value::Object(_) if deep < 5 => walk(x, deep + 1, out),
                _ => {}
            }
        }
    }
    let mut out = vec![];
    walk(data, 0, &mut out);
    // "There is no more" beats a cursor that is still given.
    if says_no_more(data, 0) {
        return None;
    }
    out.into_iter().min_by_key(|x| x.0).map(|x| x.1)
}
/// "There is more", in so many words.
pub fn says_more(v: &Value, deep: usize) -> bool {
    let Value::Object(m) = v else { return false };
    m.iter().any(|(k, x)| {
        (matches!(plain(k).as_str(), "hasmore" | "hasnextpage" | "hasnext") && *x == json!(true))
            || (deep < 5 && x.is_object() && says_more(x, deep + 1))
    })
}
pub fn says_no_more(v: &Value, deep: usize) -> bool {
    let Value::Object(m) = v else { return false };
    m.iter().any(|(k, x)| {
        (matches!(plain(k).as_str(), "hasmore" | "hasnextpage" | "hasnext") && *x == json!(false))
            || (deep < 5 && x.is_object() && says_no_more(x, deep + 1))
    })
}

static SECRET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)token|secret|password|passwd|api_?key|private_?key|credential|authorization|cookie|^auth$").expect("re")
});
const TEXT: usize = 4_000;
const WHOLE_RECORD: usize = 32_000;

/// A record as it's kept: never a key or a password, long text cut.
pub fn clean(v: &Value) -> Value {
    match v {
        Value::Object(m) => Value::Object(
            m.iter()
                .filter(|(k, x)| {
                    !(SECRET.is_match(k) && (x.is_string() || x.is_object())) && !x.is_null()
                })
                .map(|(k, x)| (k.clone(), clean(x)))
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().take(200).map(clean).collect()),
        Value::String(s) if s.len() > TEXT => json!(gtm_connections::mcp::cut(s, TEXT)),
        x => x.clone(),
    }
}
fn fits(mut v: Value) -> Value {
    while v.to_string().len() > WHOLE_RECORD {
        let Some(m) = v.as_object_mut() else { break };
        let Some(big) = m
            .iter()
            .max_by_key(|(_, x)| x.to_string().len())
            .map(|x| x.0.clone())
        else {
            break;
        };
        m.remove(&big);
    }
    v
}

fn text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        Value::Number(n) => Some(n.to_string()),
        // Notion-like ids and names: {"record_id": "…"}.
        Value::Object(m) if m.len() <= 4 => ["record_id", "id", "value", "name"]
            .iter()
            .find_map(|k| m.get(*k).and_then(|x| x.as_str()).map(str::to_owned)),
        _ => None,
    }
}
fn at(m: &Map<String, Value>, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| {
        m.iter()
            .find(|(n, _)| plain(n) == *k)
            .and_then(|(_, v)| time(v))
    })
}
/// A time however the tool writes it: ISO, a plain day, or seconds or milliseconds since 1970.
pub fn time(v: &Value) -> Option<String> {
    use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
    let secs = |n: f64| {
        let ms = if n > 1e11 { n } else { n * 1000. };
        (ms > 9e11)
            .then(|| DateTime::<Utc>::from_timestamp_millis(ms as i64))
            .flatten()
    };
    let t = match v {
        Value::Number(n) => secs(n.as_f64()?),
        Value::String(s) => {
            let s = s.trim();
            DateTime::parse_from_rfc3339(s)
                .or_else(|_| DateTime::parse_from_rfc2822(s))
                .map(|t| t.with_timezone(&Utc))
                .ok()
                .or_else(|| {
                    ["%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S%.f"]
                        .iter()
                        .find_map(|f| NaiveDateTime::parse_from_str(s, f).ok())
                        .map(|t| t.and_utc())
                })
                .or_else(|| {
                    DateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f%z")
                        .ok()
                        .map(|t| t.with_timezone(&Utc))
                })
                .or_else(|| {
                    NaiveDate::parse_from_str(s, "%Y-%m-%d")
                        .ok()
                        .and_then(|d| d.and_hms_opt(0, 0, 0))
                        .map(|t| t.and_utc())
                })
                .or_else(|| s.parse::<f64>().ok().and_then(secs))
        }
        _ => None,
    }?;
    Some(t.to_rfc3339_opts(chrono::SecondsFormat::Secs, true))
}

/// One record to keep: its own id when it has one, else `None`; and what's kept of it.
pub fn kept(object: &str, r: &Value) -> (Option<String>, Value) {
    let empty = Map::new();
    let m = r.as_object().unwrap_or(&empty);
    // Some tools put everything a level down: {"id": …, "attributes": {…}}.
    let inner = ["attributes", "properties", "fields", "data", "node"]
        .iter()
        .find_map(|k| m.get(*k).and_then(Value::as_object));
    let one = one(object);
    let last = one.rsplit('_').next().unwrap_or("").to_owned();
    let id = ["id", "gid", "uuid", "uid", "urn", "key"]
        .iter()
        .map(|k| (*k).to_owned())
        .chain([
            format!("{}id", plain(&one)),
            format!("{last}id"),
            "email".into(),
            "slug".into(),
        ])
        .find_map(|k| {
            m.iter()
                .find(|(n, _)| plain(n) == k)
                .and_then(|(_, v)| text(v))
        });
    let name = |m: &Map<String, Value>| {
        [
            "name",
            "title",
            "fullname",
            "displayname",
            "subject",
            "label",
            "email",
            "dealname",
        ]
        .iter()
        .find_map(|k| {
            m.iter()
                .find(|(n, _)| plain(n) == *k)
                .and_then(|(_, v)| text(v))
        })
        .or_else(|| {
            let p = |k: &str| {
                m.iter()
                    .find(|(n, _)| plain(n) == k)
                    .and_then(|(_, v)| text(v))
            };
            p("firstname").map(|f| {
                [Some(f), p("lastname")]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(" ")
            })
        })
    };
    const MADE: &[&str] = &[
        "createdat",
        "created",
        "createdtime",
        "addtime",
        "datecreated",
        "createdon",
        "creationdate",
        "submittedat",
        "createtime",
        "timestamp",
        "date",
        "sentat",
        "starttime",
    ];
    const CHANGED: &[&str] = &[
        "updatedat",
        "updated",
        "lasteditedtime",
        "updatetime",
        "modifiedat",
        "lastmodified",
        "dateupdated",
        "modified",
        "lastupdated",
        "changedat",
    ];
    let find = |keys: &[&str]| at(m, keys).or_else(|| inner.and_then(|i| at(i, keys)));
    let url = ["url", "permalink", "link", "htmlurl", "weburl", "publicurl"]
        .iter()
        .find_map(|k| {
            m.iter()
                .find(|(n, _)| plain(n) == *k)
                .and_then(|(_, v)| v.as_str())
                .filter(|u| u.starts_with("http"))
                .map(str::to_owned)
        });
    let v = json!({
        "name": name(m).or_else(|| inner.and_then(name)).map(|n| gtm_connections::mcp::cut(&n, 300)),
        "url": url, "made": find(MADE), "changed": find(CHANGED), "record": fits(clean(r)),
    });
    (id, v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn act(slug: &str, about: &str, props: Value, required: &[&str]) -> Value {
        json!({ "slug": slug, "description": about, "tags": ["readOnlyHint"], "input_parameters": { "properties": props, "required": required } })
    }

    #[test]
    fn the_lists_a_marketer_asks_about_come_first() {
        let all = [
            act(
                "PIPEDRIVE_LIST_DEALS",
                "List non-archived deals",
                json!({ "limit": { "type": "integer", "maximum": 500 }, "cursor": { "type": "string" }, "updated_since": { "type": "string" },
                "sort_by": { "type": "string", "enum": ["id", "update_time", "add_time"] }, "sort_direction": { "type": "string", "enum": ["asc", "desc"] } }),
                &[],
            ),
            act(
                "PIPEDRIVE_GET_ALL_CURRENCIES",
                "Returns all currencies",
                json!({}),
                &[],
            ),
            act("PIPEDRIVE_LIST_WEBHOOKS", "List webhooks", json!({}), &[]),
            act(
                "PIPEDRIVE_LIST_PERSONS",
                "List persons",
                json!({ "start": { "type": "integer" }, "limit": { "type": "integer" } }),
                &[],
            ),
            act(
                "PIPEDRIVE_GET_A_DEAL",
                "Get one deal",
                json!({ "id": { "type": "integer" } }),
                &["id"],
            ),
            json!({ "slug": "PIPEDRIVE_LIST_LEADS", "description": "List leads", "tags": [], "input_parameters": {} }),
        ];
        let got = pick("pipedrive", &all);
        let names: Vec<&str> = got.iter().map(|r| r.object.as_str()).collect();
        assert_eq!(
            names,
            ["deals", "persons"],
            "keys, settings and actions not marked as reading are left out"
        );
        let d = &got[0];
        assert_eq!(
            (d.size, d.next.clone(), d.since.as_deref(), d.newest),
            (
                100,
                Some(("cursor".into(), "cursor".into())),
                Some("updated_since"),
                true
            )
        );
        assert_eq!(
            json!(d.inputs),
            json!({ "limit": 100, "sort_by": "update_time", "sort_direction": "desc" })
        );
        assert_eq!(Read::from_json(&d.to_json()).as_ref(), Some(d));
    }

    #[test]
    fn a_list_inside_another_is_read_for_each() {
        let all = [
            act(
                "TYPEFORM_LIST_FORMS",
                "List forms",
                json!({ "page": { "type": "integer" }, "page_size": { "type": "integer", "maximum": 200 } }),
                &[],
            ),
            act(
                "TYPEFORM_LIST_RESPONSES",
                "Lists a form's answers",
                json!({ "form_id": { "type": "string" }, "page_size": { "type": "integer" } }),
                &["form_id"],
            ),
            act(
                "TYPEFORM_LIST_ITEMS_FOR_TWO",
                "List",
                json!({ "a_id": {}, "b_id": {} }),
                &["a_id", "b_id"],
            ),
        ];
        let got = pick("typeform", &all);
        assert_eq!(
            got.iter().map(|r| r.object.as_str()).collect::<Vec<_>>(),
            ["forms", "responses"]
        );
        assert_eq!(
            got[1].inside,
            Some(("forms".into(), "form_id".into(), false))
        );
        assert_eq!(got[0].next, Some(("page".into(), "page".into())));
    }

    #[test]
    fn what_costs_money_is_never_copied_by_itself() {
        let paid_ones = [
            act(
                "APOLLO_ORGANIZATION_SEARCH",
                "Search Apollo's organization database using filters. Calls are charged and may be unavailable on free plans.",
                json!({ "per_page": { "type": "integer" } }),
                &[],
            ),
            act(
                "APOLLO_PEOPLE_SEARCH",
                "Searches Apollo's database for net-new prospects",
                json!({ "per_page": { "type": "integer" } }),
                &[],
            ),
            act(
                "LEMLIST_SEARCH_COMPANIES_DATABASE",
                "Tool to search the companies database",
                json!({ "size": { "type": "integer" } }),
                &[],
            ),
        ];
        assert!(pick("apollo", &paid_ones).is_empty());
        let price = |p: &str| json!({ "slug": "ACME_LIST_ROWS", "description": "Lists rows", "tags": ["readOnlyHint"], "instant": { "supported": true, "price": { "description": p } } });
        assert!(
            !again("acme", &price("$0.006 per 10 API units used"))
                && !again("acme", &price("From $1,200 per year"))
                && again("acme", &price("$0 per request"))
        );
        for (slug, about) in [
            ("BLITZ_LIST_COMPANY_EMPLOYEES", "Returns one metered page"),
            ("X_LIST_ROWS", "Costs 12 credits per request"),
            ("X_LIST_ROWS", "Cost: 1 record per result"),
            ("X_LIST_ROWS", "Each returned company is charged"),
            ("X_LIST_ROWS", "Results are billed per returned row"),
            (
                "X_LIST_TASKS",
                "Despite using GET, this consumes available work",
            ),
            // Nothing said about the price: a search is still never made by itself.
            ("LEADS_SEARCH_LEADS", "Search leads"),
            ("LEADS_FIND_COMPANIES", "Find companies"),
        ] {
            assert!(
                !again("x", &act(slug, about, json!({}), &[])),
                "{slug}: {about}"
            );
            assert!(
                pick(
                    "x",
                    &[act(
                        slug,
                        about,
                        json!({ "limit": { "type": "integer" } }),
                        &[]
                    )]
                )
                .is_empty(),
                "{slug}: {about}"
            );
        }
        for about in [
            "Free (0 credits)",
            "This operation does not spend credits",
            "Lists credit notes",
            "Lists charges, newest first",
            "Requires a paid plan",
        ] {
            assert!(
                again("x", &act("X_LIST_ROWS", about, json!({}), &[])),
                "{about}"
            );
        }
        assert!(
            !again("apollo", &paid_ones[1])
                && !again("lemlist", &paid_ones[2])
                && !again(
                    "semrush",
                    &act("SEMRUSH_DOMAIN", "A domain", json!({}), &[])
                )
        );
        assert!(again(
            "acme",
            &act(
                "ACME_LIST_USAGE",
                "Reads the balance. This read does not consume credits.",
                json!({}),
                &[]
            )
        ));
        assert!(again(
            "stripe",
            &act("STRIPE_LIST_CHARGES", "Lists charges", json!({}), &[])
        ));
    }

    /// Every action Composio publishes a price for, and suppliers that charge without one (30 Dec 2026, its public docs).
    #[test]
    fn no_priced_action_in_the_whole_catalogue_is_made_by_itself() {
        let all: BTreeMap<String, Vec<Value>> =
            serde_json::from_str(include_str!("app_prices.json")).expect("prices");
        let (mut n, mut missed) = (0, vec![]);
        for (toolkit, actions) in &all {
            for a in actions {
                n += 1;
                let full = json!({ "slug": a["slug"], "description": a["about"], "tags": ["readOnlyHint"], "instant": { "price": { "description": a["price"] } },
                    "input_parameters": { "properties": { "limit": { "type": "integer" } } } });
                if again(toolkit, &full) || !pick(toolkit, &[full]).is_empty() {
                    missed.push(format!("{} | {} | {}", a["slug"], a["price"], a["about"]));
                }
            }
        }
        assert!(
            missed.is_empty(),
            "{} of {n}:\n{}",
            missed.len(),
            missed.join("\n")
        );
        assert!(n > 500, "{n}");
    }

    #[test]
    fn every_way_of_paging_goes_on() {
        let s = |v: Value| {
            pick("shop", &[act("SHOP_LIST_ORDERS", "List", v, &[])])[0]
                .next
                .clone()
        };
        let is = |a: &str, b: &str| Some((a.to_owned(), b.to_owned()));
        assert_eq!(
            s(
                json!({ "limit": { "type": "integer" }, "page_info": { "type": "string" }, "since_id": { "type": "string" } })
            ),
            is("since_id", "id")
        );
        assert_eq!(
            s(json!({ "offset": { "type": "string" } })),
            is("offset", "cursor")
        );
        assert_eq!(
            s(json!({ "start": { "type": "integer" } })),
            is("start", "offset")
        );
        assert_eq!(
            pick(
                "shop",
                &[act("SHOP_LIST_SHOP_ORDERS", "List", json!({}), &[])]
            )[0]
            .object,
            "orders",
            "a tool's own name isn't repeated"
        );
    }

    #[test]
    fn records_are_found_wherever_they_are() {
        for v in [
            json!({ "data": { "items": [{ "id": 1 }, { "id": 2 }] } }),
            json!({ "response_data": { "results": [{ "id": 1, "tags": [{ "a": 1 }, { "a": 2 }, { "a": 3 }] }, { "id": 2 }] } }),
            json!([{ "id": 1 }, { "id": 2 }]),
        ] {
            assert_eq!(records(&v).len(), 2, "{v}");
        }
        assert!(records(&json!({ "data": [], "total": 0 })).is_empty());
        assert_eq!(
            records(&json!({ "data": { "domain_rating": 61, "backlinks": 900 } })),
            [json!({ "domain_rating": 61, "backlinks": 900 })]
        );
        assert_eq!(
            next_token(&json!({ "data": [], "additional_data": { "next_cursor": "abc" } })),
            Some(json!("abc"))
        );
        assert_eq!(
            next_token(&json!({ "next_cursor": "abc", "has_more": false })),
            None
        );
        assert_eq!(
            next_token(&json!({ "paging": { "next": "https://x.y/z" } })),
            None
        );
    }

    #[test]
    fn a_kept_record_has_its_name_and_dates_and_no_keys() {
        let (id, v) = kept(
            "deals",
            &json!({ "id": 7, "title": "Acme renewal", "add_time": "2026-12-01 10:00:00", "update_time": "2026-12-05T10:00:00Z",
            "api_token": "x", "owner": { "name": "Ann", "access_token": "y" }, "note": "z".repeat(9000), "empty": null }),
        );
        assert_eq!(
            (id.as_deref(), &v["name"], &v["made"], &v["changed"]),
            (
                Some("7"),
                &json!("Acme renewal"),
                &json!("2026-12-01T10:00:00Z"),
                &json!("2026-12-05T10:00:00Z")
            )
        );
        let s = v.to_string();
        assert!(
            !s.contains("token") && !s.contains("empty") && s.len() < 5000,
            "{}",
            s.len()
        );
        let (id, v) = kept(
            "campaigns",
            &json!({ "id": "c1", "attributes": { "name": "Launch", "created_at": 1_764_547_200 } }),
        );
        assert_eq!(
            (id.as_deref(), &v["name"], &v["made"]),
            (Some("c1"), &json!("Launch"), &json!("2025-12-01T00:00:00Z"))
        );
        assert_eq!(kept("rows", &json!({ "visits": 3 })).0, None);
    }
}
