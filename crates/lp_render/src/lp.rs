//! `lib/lp.ts`: pages, sections, parts and templates, filling parts for one company, the old-page migration and the
//! checks on a company's version. Pages, sections, parts and accounts are `serde_json::Value` objects shaped like the TS.
//!
//! Clock: `sid(now_ms)` is TS `sid()` with `Date.now()` passed in (the counter is process-wide like TS `n`);
//! `from_template(key, seed, now_ms)` uses `now_ms` for both the ids and the timestamps.
use crate::tags::{fill_tags, migrate_text, size_word};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering};

/// JavaScript semantics the TypeScript relies on (String(), trim, slice by UTF-16 units, truthiness, numbers).
pub mod js {
    use serde_json::{Map, Value};

    /// JS whitespace (`String.prototype.trim`, regex `\s`): WhiteSpace + LineTerminator.
    pub fn is_ws(c: char) -> bool {
        matches!(
            c,
            '\u{9}'..='\u{d}' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
        )
    }
    pub fn trim(s: &str) -> &str {
        s.trim_matches(is_ws)
    }
    /// A JS number as `String(n)` writes it.
    pub fn num(n: f64) -> String {
        if n.is_nan() {
            return "NaN".into();
        }
        if n.is_infinite() {
            return if n > 0. {
                "Infinity".into()
            } else {
                "-Infinity".into()
            };
        }
        if n == 0. {
            return "0".into();
        }
        if n.fract() == 0. && n.abs() < 1e21 {
            return format!("{n:.0}");
        }
        let a = n.abs();
        if (1e-7..1e21).contains(&a) {
            return format!("{n}");
        }
        let s = format!("{n:e}");
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        let e: i32 = e.parse().unwrap_or(0);
        format!("{m}e{}{}", if e >= 0 { "+" } else { "-" }, e.abs())
    }
    /// `String(v ?? "")`.
    pub fn s(v: &Value) -> String {
        match v {
            Value::Null => String::new(),
            Value::String(x) => x.clone(),
            Value::Bool(b) => b.to_string(),
            Value::Number(n) => num(n.as_f64().unwrap_or(0.)),
            Value::Array(a) => a
                .iter()
                .map(|x| if x.is_null() { String::new() } else { s(x) })
                .collect::<Vec<_>>()
                .join(","),
            Value::Object(_) => "[object Object]".into(),
        }
    }
    /// JS truthiness.
    pub fn truthy(v: &Value) -> bool {
        match v {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Number(n) => n.as_f64().is_some_and(|f| f != 0. && !f.is_nan()),
            Value::String(s) => !s.is_empty(),
            _ => true,
        }
    }
    /// `s.slice(0, n)` in UTF-16 code units.
    pub fn cut(s: &str, n: usize) -> String {
        slice(s, 0, n)
    }
    /// `s.slice(a, b)` in UTF-16 code units (non-negative bounds).
    pub fn slice(s: &str, a: usize, b: usize) -> String {
        if s.is_ascii() {
            let b = b.min(s.len());
            return if a >= b {
                String::new()
            } else {
                s[a..b].to_string()
            };
        }
        let u: Vec<u16> = s.encode_utf16().collect();
        let b = b.min(u.len());
        if a >= b {
            return String::new();
        }
        String::from_utf16_lossy(&u[a..b])
    }
    /// `s.length`.
    pub fn len(s: &str) -> usize {
        s.encode_utf16().count()
    }
    /// `Number(v)`.
    pub fn number(v: &Value) -> f64 {
        match v {
            Value::Null => 0.,
            Value::Bool(b) => f64::from(u8::from(*b)),
            Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
            Value::String(x) => str_number(x),
            Value::Array(a) => match a.len() {
                0 => 0.,
                1 => str_number(&s(&a[0])),
                _ => f64::NAN,
            },
            Value::Object(_) => f64::NAN,
        }
    }
    /// `Number(string)`.
    pub fn str_number(x: &str) -> f64 {
        let t = trim(x);
        if t.is_empty() {
            return 0.;
        }
        for (p, r) in [
            ("0x", 16),
            ("0X", 16),
            ("0o", 8),
            ("0O", 8),
            ("0b", 2),
            ("0B", 2),
        ] {
            if let Some(h) = t.strip_prefix(p) {
                return u64::from_str_radix(h, r).map_or(f64::NAN, |x| x as f64);
            }
        }
        match t {
            "Infinity" | "+Infinity" => f64::INFINITY,
            "-Infinity" => f64::NEG_INFINITY,
            _ if t
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'))
                && !t.contains("inf") =>
            {
                t.parse().unwrap_or(f64::NAN)
            }
            _ => f64::NAN,
        }
    }
    /// `n.toLocaleString("en-US")` (grouping, up to 3 decimals).
    pub fn locale(n: f64) -> String {
        if !n.is_finite() {
            return if n.is_nan() {
                "NaN".into()
            } else if n > 0. {
                "∞".into()
            } else {
                "-∞".into()
            };
        }
        let neg = n < 0.;
        let r = format!("{:.3}", n.abs());
        let (w, f) = r.split_once('.').unwrap_or((&r, ""));
        let mut w = w.to_string();
        let mut out = String::new();
        while w.len() > 3 {
            let tail = w.split_off(w.len() - 3);
            out = format!(",{tail}{out}");
        }
        out = format!("{w}{out}");
        let f = f.trim_end_matches('0');
        if !f.is_empty() {
            out.push('.');
            out.push_str(f);
        }
        if neg && out != "0" {
            format!("-{out}")
        } else {
            out
        }
    }
    /// `x.toFixed(d)`.
    pub fn to_fixed(x: f64, d: usize) -> String {
        let m = 10f64.powi(d as i32);
        let y = x.abs() * m;
        // Exact ties (representable halves) round up, as toFixed picks the larger n; others round the exact value.
        let v = if (y - y.trunc()) == 0.5 {
            (y.trunc() + 1.) / m
        } else {
            x.abs()
        };
        let out = format!("{v:.d$}");
        if x < 0. { format!("-{out}") } else { out }
    }
    /// `Math.round`.
    pub fn round(x: f64) -> f64 {
        (x + 0.5).floor()
    }
    pub fn obj() -> Map<String, Value> {
        Map::new()
    }

    /// A JS number as a JSON value (whole numbers as integers, like `JSON.stringify`).
    pub fn n(x: f64) -> Value {
        if x.is_finite() && x.fract() == 0. && x.abs() < 9.0e15 {
            Value::from(x as i64)
        } else if x.is_finite() {
            Value::from(x)
        } else {
            Value::Null
        }
    }
    /// `new Date(ms).toISOString()`.
    pub fn iso(ms: i64) -> String {
        let days = ms.div_euclid(86_400_000);
        let rem = ms.rem_euclid(86_400_000);
        // civil from days (Howard Hinnant)
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = if m <= 2 { y + 1 } else { y };
        let (h, mi, s, milli) = (
            rem / 3_600_000,
            rem / 60_000 % 60,
            rem / 1000 % 60,
            rem % 1000,
        );
        format!("{y:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}.{milli:03}Z")
    }
    /// The UTC year of a time in ms.
    pub fn year(ms: i64) -> i64 {
        iso(ms)[..4].parse().unwrap_or(1970)
    }
    /// String items of an array value.
    pub fn strs(v: &Value) -> Vec<String> {
        v.as_array()
            .map(|a| a.iter().map(s).collect())
            .unwrap_or_default()
    }
    /// A value as an object (empty when it isn't one).
    pub fn o(v: &Value) -> Map<String, Value> {
        v.as_object().cloned().unwrap_or_default()
    }
    /// `[...new Set(a)]`.
    pub fn uniq(a: Vec<String>) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for x in a {
            if !out.contains(&x) {
                out.push(x);
            }
        }
        out
    }
    /// `x in obj` for a value.
    pub fn has(v: &Value, k: &str) -> bool {
        v.as_object().is_some_and(|m| m.contains_key(k))
    }
}

/// A value for an object literal (`obj!`).
pub trait ToVal {
    fn to_val(self) -> Value;
}
impl ToVal for &str {
    fn to_val(self) -> Value {
        Value::String(self.into())
    }
}
impl ToVal for String {
    fn to_val(self) -> Value {
        Value::String(self)
    }
}
impl ToVal for &String {
    fn to_val(self) -> Value {
        Value::String(self.clone())
    }
}
impl ToVal for Value {
    fn to_val(self) -> Value {
        self
    }
}
impl ToVal for Map<String, Value> {
    fn to_val(self) -> Value {
        Value::Object(self)
    }
}
pub fn val(v: impl ToVal) -> Value {
    v.to_val()
}
/// The entries of a spread (`...x`).
pub fn spread(v: impl ToVal) -> Map<String, Value> {
    match v.to_val() {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}
/// An ordered JSON object literal: `obj!{ "k" => v, ..spread, "k2" => v2 }` (JS object literal semantics: a later key
/// overwrites an earlier one in place).
macro_rules! obj {
    (@ $m:ident) => {};
    (@ $m:ident .. $e:expr $(, $($rest:tt)*)?) => { for (k, v) in $crate::lp::spread($e) { $m.insert(k, v); } $($crate::lp::obj!(@ $m $($rest)*);)? };
    (@ $m:ident $k:literal => $e:expr $(, $($rest:tt)*)?) => { $m.insert($k.to_string(), $crate::lp::val($e)); $($crate::lp::obj!(@ $m $($rest)*);)? };
    ($($t:tt)*) => {{ #[allow(unused_mut)] let mut m = serde_json::Map::new(); $crate::lp::obj!(@ m $($t)*); m }};
}
pub(crate) use obj;

static DATA: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("lp_data.json")).expect("lp_data.json"));
/// FIELDS: each section kind's editable fields, `kind → [{ key, label, long?, list?, link? }]`.
pub fn fields() -> &'static Value {
    &DATA["fields"]
}
/// KIND_LABEL: kind → its name in the editor.
pub fn kind_label() -> &'static Value {
    &DATA["kindLabel"]
}
pub fn mark_kind() -> &'static Value {
    &DATA["markKind"]
}
/// TEMPLATES without their builders: `[{ key, name, what, stages, cta, why, examples }]`.
pub fn templates() -> &'static Value {
    &DATA["templates"]
}
pub fn template_keys() -> Vec<&'static str> {
    TPLS.iter().map(|t| t.0).collect()
}

/// What visitors see of a live page while it has unpublished edits (`page.published`).
pub const LIVE_KEYS: [&str; 10] = [
    "name",
    "slug",
    "sections",
    "parts",
    "seo",
    "versions",
    "holdout",
    "recognize",
    "oldSlugs",
    "updatedAt",
];
/// `liveCopy`: the page's visitor-facing keys, copied.
pub fn live_copy(p: &Value) -> Value {
    Value::Object(
        LIVE_KEYS
            .iter()
            .filter_map(|k| p.get(*k).map(|v| ((*k).to_string(), v.clone())))
            .collect(),
    )
}
/// `asLive`: the page as visitors see it: its published copy over the draft, without `published` and `rev`.
pub fn as_live(p: &Value) -> Value {
    let mut out = p.clone();
    let published = out.as_object_mut().and_then(|o| {
        o.shift_remove("rev");
        o.shift_remove("published")
    });
    if let (Some(Value::Object(pc)), Some(o)) = (published, out.as_object_mut()) {
        for (k, v) in pc {
            o.insert(k, v);
        }
    }
    out
}

pub fn part_id(section_id: &str, key: &str) -> String {
    format!("{section_id}.{key}")
}
pub fn lines(s: &Value) -> Vec<String> {
    js::s(s)
        .split('\n')
        .map(|x| js::trim(x).to_string())
        .filter(|x| !x.is_empty())
        .collect()
}
pub fn cells(s: &str) -> Vec<String> {
    s.split('|').map(|x| js::trim(x).to_string()).collect()
}

// ---- templates -----------------------------------------------------------------------------------------------------------
/// What a template starts with (TS `Seed`), read from a JSON seed.
pub struct Seed {
    pub you: String,
    pub offer: String,
    pub buyer: String,
    pub proof_title: String,
    pub proof_body: String,
    pub proof_metric: String,
    pub customers: Vec<String>,
    pub competitor: String,
}
impl Seed {
    pub fn from(v: &Value) -> Seed {
        let s = |k: &str| js::s(&v[k]);
        Seed {
            you: s("you"),
            offer: s("offer"),
            buyer: s("buyer"),
            proof_title: s("proofTitle"),
            proof_body: s("proofBody"),
            proof_metric: s("proofMetric"),
            customers: js::strs(&v["customers"]),
            competitor: s("competitor"),
        }
    }
}
pub(crate) fn or<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.is_empty() { b } else { a }
}
/// A section `{ kind, f, layout? }` (TS `S`).
pub(crate) fn sec(kind: &str, f: Map<String, Value>, layout: Option<&str>) -> Value {
    let mut m = Map::new();
    m.insert("kind".into(), json!(kind));
    m.insert("f".into(), Value::Object(f));
    if let Some(l) = layout.filter(|l| !l.is_empty()) {
        m.insert("layout".into(), json!(l));
    }
    Value::Object(m)
}
fn logos(s: &Seed) -> String {
    let c: Vec<String> = if s.customers.is_empty() {
        [
            "[Customer 1]",
            "[Customer 2]",
            "[Customer 3]",
            "[Customer 4]",
        ]
        .map(String::from)
        .to_vec()
    } else {
        s.customers.clone()
    };
    c.into_iter().take(6).collect::<Vec<_>>().join("\n")
}
fn proof(s: &Seed, layout: Option<&str>) -> Value {
    sec(
        "case",
        obj! { "label" => "Customer story", "title" => or(&s.proof_title, "[Customer] cut [problem] by [result]"),
        "body" => or(&s.proof_body, "[Two lines: what they had before, what changed, how fast.]"), "metric" => or(&s.proof_metric, "[Result]") },
        layout,
    )
}
/// A part the customer's AI writes.
pub(crate) fn claude(instruction: &str, max: i64) -> Value {
    json!({ "how": "claude", "instruction": instruction, "max": max })
}
fn field(fallback: Option<&str>) -> Value {
    match fallback.filter(|f| !f.is_empty()) {
        Some(f) => json!({ "how": "field", "fallback": f }),
        None => json!({ "how": "field" }),
    }
}
type Built = (Vec<Value>, Map<String, Value>);
#[allow(clippy::type_complexity)]
static TPLS: [(&str, fn(&Seed) -> Built); 9] = [
    ("one", |s| {
        (
            vec![
                sec(
                    "hero",
                    obj! { "eyebrow" => format!("For {{{{company.name|your team}}}} × {}", s.you), "headline" => format!("{} for {{{{company.name|your team}}}}", s.offer),
                    "sub" => "What we’d do for {{company.name|your team}} in the first 90 days.", "button" => "Book time with us", "link" => "#book",
                    "note" => "Made for {{person.first_name|you}} and the {{company.name|your}} team", "partner" => "{{company.name|Your team}}" },
                    Some("cobrand"),
                ),
                sec(
                    "logos",
                    obj! { "title" => "Teams like {{company.name|yours}} already use it", "names" => logos(s) },
                    Some("grid"),
                ),
                sec(
                    "benefits",
                    obj! { "title" => "What we’d do for {{company.name|you}}", "items" => "Find every contract | One list, with owners and dates\nNever miss a renewal | Reminders before every notice date\nSee what you spend | Contract value by team and vendor" },
                    None,
                ),
                proof(s, Some("stats")),
                sec(
                    "steps",
                    obj! { "title" => "How we’d work together", "items" => "Week 1 | We load your contracts\nWeek 2 | Your team sees every renewal\nWeek 4 | First renewal handled on time" },
                    Some("timeline"),
                ),
                sec(
                    "calendar",
                    obj! { "title" => "Talk it through", "who" => "Your account lead", "link" => "", "button" => "Book a time" },
                    None,
                ),
            ],
            obj! { "s0.eyebrow" => field(Some(&format!("From {}", s.you))), "s0.headline" => claude("Name the company and the problem research found, tied to what we sell. Under 12 words.", 80),
            "s0.sub" => claude("One sentence on what changes for them in 90 days, from their research. No numbers we can’t source.", 160), "s3.title" => json!({ "how": "rule", "rules": [] }) },
        )
    }),
    ("demo", |s| {
        (
            vec![
                sec(
                    "hero",
                    obj! { "eyebrow" => "", "headline" => format!("{}, without the busywork", s.offer), "sub" => "A 20-minute demo for {{company.name|your team}}.", "button" => "Book a demo", "link" => "#form", "note" => "We reply within one business day.",
                    "points" => "Where every contract sits, in one list\nHow reminders reach the right owner\nWhat it takes to get started", "form_title" => "Book your demo", "fields" => "Work email\nCompany\nTeam size" },
                    Some("form"),
                ),
                sec(
                    "logos",
                    obj! { "title" => "Trusted by", "names" => logos(s) },
                    None,
                ),
                sec(
                    "quote",
                    obj! { "quote" => "[A short quote from a customer about the result.]", "who" => "[Name, title, company]" },
                    None,
                ),
            ],
            obj! { "s0.headline" => claude("An outcome headline that names the company and what they’d get. Under 10 words.", 70), "s0.sub" => field(Some(&format!("A 20-minute demo for {}.", or(&s.buyer, "your team")))) },
        )
    }),
    ("report", |s| {
        (
            vec![
                sec(
                    "hero",
                    obj! { "eyebrow" => "For {{company.industry}} teams", "headline" => "The [year] [topic] report", "sub" => "What [number] teams told us about [topic], and what the best ones do differently.", "button" => "Get the report", "link" => "#form", "note" => "", "meta" => "[Year] · [pages] pages" },
                    Some("ebook"),
                ),
                sec(
                    "takeaways",
                    obj! { "title" => "What’s inside", "items" => "[Takeaway 1]\n[Takeaway 2]\n[Takeaway 3]\n[Takeaway 4]" },
                    None,
                ),
                sec(
                    "form",
                    obj! { "title" => "Get your copy", "fields" => "Work email\nCompany", "button" => "Send me the report", "note" => "" },
                    None,
                ),
                sec(
                    "logos",
                    obj! { "title" => "Read by teams at", "names" => logos(s) },
                    None,
                ),
            ],
            obj! { "s0.headline" => json!({ "how": "rule", "rules": [], "fallback": "" }), "s0.eyebrow" => field(Some("Free report")) },
        )
    }),
    ("webinar", |s| {
        (
            vec![
                sec(
                    "hero",
                    obj! { "eyebrow" => "Seats held for {{company.name}}", "headline" => "[Session title]", "sub" => "[Date] · [Time] · 45 minutes", "button" => "Save my seat", "link" => "#form", "note" => "" },
                    Some("video"),
                ),
                sec(
                    "speakers",
                    obj! { "title" => "Speakers", "when" => "[Date and time]", "items" => "[Name] | [Role, company]\n[Name] | [Role, company]" },
                    None,
                ),
                sec(
                    "takeaways",
                    obj! { "title" => "You’ll learn", "items" => "[Point 1]\n[Point 2]\n[Point 3]" },
                    None,
                ),
                sec(
                    "form",
                    obj! { "title" => "Save your seat", "fields" => "Work email", "button" => "Save my seat", "note" => "" },
                    Some("band"),
                ),
                sec(
                    "logos",
                    obj! { "title" => "Who came last time", "names" => logos(s) },
                    None,
                ),
            ],
            obj! { "s0.eyebrow" => field(Some("Live session")) },
        )
    }),
    ("switch", |s| {
        let comp = or(&s.competitor, "[Competitor]");
        (
            vec![
                sec(
                    "hero",
                    obj! { "eyebrow" => "", "headline" => format!("{comp} holding you back?"), "sub" => format!("Teams switch to {} for [reason 1] and [reason 2].", s.you), "button" => "Book a demo", "link" => "#form", "note" => "", "logos" => logos(s) },
                    Some("logos"),
                ),
                sec(
                    "compare",
                    obj! { "title" => format!("{} vs {comp}", s.you), "them" => comp, "rows" => "[Thing] | ✓ | –\n[Thing] | ✓ | ✓\n[Thing] | ✓ | –" },
                    Some("highlight"),
                ),
                sec(
                    "quote",
                    obj! { "quote" => "[A quote from someone who switched.]", "who" => "[Name, title, company]" },
                    Some("split"),
                ),
                sec(
                    "steps",
                    obj! { "title" => "Switching takes 3 steps", "items" => "Export | [What they do]\nImport | [What we do]\nGo live | [How long]" },
                    Some("line"),
                ),
                sec(
                    "cta",
                    obj! { "title" => "See it with your contracts", "button" => "Book a demo", "link" => "#form", "sub" => "", "button2" => "", "link2" => "" },
                    Some("card"),
                ),
            ],
            Map::new(),
        )
    }),
    ("roi", |s| {
        (
            vec![
                sec(
                    "hero",
                    obj! { "eyebrow" => "", "headline" => "What {{company.name|your team}} could save", "sub" => "Based on [your inputs]. Change them to see your own number.", "button" => "Get the full business case", "link" => "#form", "note" => "" },
                    None,
                ),
                sec(
                    "numbers",
                    obj! { "title" => "Your estimate", "items" => "[Hours] | hours a month back\n[Amount] | renewals not missed\n[Weeks] | to get started" },
                    Some("band"),
                ),
                proof(s, None),
                sec(
                    "form",
                    obj! { "title" => "Get the full business case", "fields" => "Work email", "button" => "Send it to me", "note" => "" },
                    Some("band"),
                ),
            ],
            obj! { "s0.headline" => field(None) },
        )
    }),
    ("story", |s| {
        (
            vec![
                sec(
                    "hero",
                    obj! { "eyebrow" => "Customer story", "headline" => or(&s.proof_title, "How [customer] got [result]"), "sub" => "[One line of context: who they are, what they needed.]", "button" => "See it for your team", "link" => "#book", "note" => "", "illo" => "office" },
                    Some("picture"),
                ),
                sec(
                    "numbers",
                    obj! { "title" => "", "items" => format!("{} | [what it means]\n[Number] | [what it means]\n[Number] | [what it means]", or(&s.proof_metric, "[Number]")) },
                    Some("band"),
                ),
                sec(
                    "problem",
                    obj! { "title" => "The challenge", "body" => or(&s.proof_body, "[What wasn’t working, in their words.]") },
                    Some("split"),
                ),
                sec(
                    "quote",
                    obj! { "quote" => "[Their quote]", "who" => "[Name, title]" },
                    Some("split"),
                ),
                sec(
                    "cta",
                    obj! { "title" => "See what it would do for {{company.name|you}}", "button" => "Book a time", "link" => "#book" },
                    Some("card"),
                ),
            ],
            obj! { "s4.title" => field(None) },
        )
    }),
    ("qualify", |s| {
        (
            vec![
                sec(
                    "hero",
                    obj! { "eyebrow" => "", "headline" => "[The problem], sorted", "sub" => "Two quick questions, then pick a time.", "button" => "Start", "link" => "#form", "note" => "" },
                    None,
                ),
                sec(
                    "form",
                    obj! { "title" => "What do you want to fix first?", "fields" => "What do you want to fix? (Missed renewals / Finding contracts / Spend)\nHow soon? (This month / This quarter / Later)\nWork email", "button" => "Pick a time", "note" => "" },
                    Some("band"),
                ),
                sec(
                    "logos",
                    obj! { "title" => "Teams that did it", "names" => logos(s) },
                    Some("grid"),
                ),
            ],
            Map::new(),
        )
    }),
    ("try", |s| {
        (
            vec![
                sec(
                    "hero",
                    obj! { "eyebrow" => "", "headline" => format!("See {} in 2 minutes", s.you), "sub" => "Click through the real product. No form.", "button" => "Start the tour", "link" => "#tour", "note" => "No card needed" },
                    Some("center"),
                ),
                sec(
                    "tour",
                    obj! { "title" => "", "link" => "", "button" => "Open the tour" },
                    None,
                ),
                sec(
                    "cta",
                    obj! { "title" => "Ready to try it with your own data?", "button" => "Start free", "link" => "" },
                    Some("split"),
                ),
            ],
            Map::new(),
        )
    }),
];

static SID_N: AtomicU64 = AtomicU64::new(0);
fn b36(mut n: u64) -> String {
    if n == 0 {
        return "0".into();
    }
    let mut v = Vec::new();
    while n > 0 {
        v.push(char::from_digit((n % 36) as u32, 36).unwrap_or('0'));
        n /= 36;
    }
    v.iter().rev().collect()
}
/// A new section id: `s<now base36><counter base36>` (TS `sid()`).
pub fn sid(now_ms: i64) -> String {
    format!(
        "s{}{}",
        b36(now_ms.max(0) as u64),
        b36(SID_N.fetch_add(1, Ordering::SeqCst))
    )
}
/// Vectors: start the id counter again, as a fresh Node process does.
pub fn reset_sid() {
    SID_N.store(0, Ordering::SeqCst);
}
/// Parts keyed by section position (`s0.headline` or `0.headline`) re-keyed onto the real section ids.
pub(crate) fn rekey(
    parts: &Map<String, Value>,
    sections: &[Value],
    prefix: bool,
) -> Map<String, Value> {
    let mut out = Map::new();
    for (k, r) in parts {
        let mut it = k.split('.');
        let (pos, f) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
        let pos = if prefix {
            pos.get(1..).unwrap_or("")
        } else {
            pos
        };
        let n = js::str_number(pos);
        if n.is_finite()
            && n >= 0.
            && n.fract() == 0.
            && let Some(sec) = sections.get(n as usize)
            && !f.is_empty()
        {
            out.insert(part_id(&js::s(&sec["id"]), f), r.clone());
        }
    }
    out
}
/// A new page from a template (no `id` / `slug` yet).
pub fn from_template(key: &str, seed: &Value, now_ms: i64) -> Value {
    let i = TPLS.iter().position(|t| t.0 == key).unwrap_or(1);
    let s = Seed::from(seed);
    let (secs, parts) = (TPLS[i].1)(&s);
    let meta = &templates()[i];
    let sections: Vec<Value> = secs
        .iter()
        .map(|x| {
            let mut m = js::o(x);
            m.insert("id".into(), json!(sid(now_ms)));
            Value::Object(m)
        })
        .collect();
    let parts = rekey(&parts, &sections, true);
    let iso = js::iso(now_ms);
    let first = &secs[0]["f"];
    let head = if first["headline"].is_null() {
        js::s(&meta["name"])
    } else {
        js::s(&first["headline"])
    };
    json!({ "name": meta["name"], "template": meta["key"], "status": "draft", "sections": sections, "parts": parts,
        "seo": { "title": format!("{head} · {}", s.you), "description": if first["sub"].is_null() { json!("") } else { first["sub"].clone() } },
        "source": { "kind": "template" }, "createdAt": iso, "updatedAt": iso })
}

// ---- filling the parts for one company ------------------------------------------------------------------------------------
/// Tag values for one account: research tags over the basics, only the ones with words.
pub fn tag_values(a: &Value, you: &str) -> Value {
    let emp = if a["employees"].is_null() {
        None
    } else {
        Some(js::number(&a["employees"]))
    };
    let mut m = obj! { "company.name" => a["name"].clone(), "company.website" => a["domain"].clone(), "company.industry" => a["industry"].clone(),
    "company.size" => size_word(emp), "you.name" => you };
    for (k, v) in a["tags"].as_object().into_iter().flatten() {
        m.insert(k.clone(), v.clone());
    }
    Value::Object(m.into_iter().filter(|(_, v)| js::truthy(v)).collect())
}
/// Tagged words filled for one account; None when a tag with no fallback has no value.
pub fn fill_field(text: &str, a: &Value, you: &str) -> Option<String> {
    let r = fill_tags(&migrate_text(text), Some(&tag_values(a, you)), false);
    if r.missing.is_empty() {
        Some(r.text)
    } else {
        None
    }
}
/// Values for every non-AI part (tags, rules, stage), with why: `(values, why)`.
pub fn computed(page: &Value, a: &Value, you: &str) -> (Value, Value) {
    let (mut values, mut why) = (Map::new(), Map::new());
    let vals = tag_values(a, you);
    let fill = |t: &str| fill_tags(&migrate_text(t), Some(&vals), false);
    for (id, r) in page["parts"].as_object().into_iter().flatten() {
        if r["how"] == "field" {
            let f = fill(&if r["text"].is_null() {
                original(page, id)
            } else {
                js::s(&r["text"])
            });
            if f.missing.is_empty() {
                why.insert(
                    id.clone(),
                    json!(if f.fallbacks.is_empty() {
                        "Tags".to_string()
                    } else {
                        format!("Tags · fallback for {}", f.fallbacks.join(", "))
                    }),
                );
                values.insert(id.clone(), json!(f.text));
            } else if js::truthy(&r["fallback"]) {
                values.insert(id.clone(), json!(fill(&js::s(&r["fallback"])).text));
                why.insert(
                    id.clone(),
                    json!(format!("Fallback: no {}", f.missing.join(", "))),
                );
            } else {
                values.insert(id.clone(), json!(f.text));
                why.insert(
                    id.clone(),
                    json!(format!("Missing: {}", f.missing.join(", "))),
                );
            }
        }
        if r["how"] == "rule" {
            let ind = js::s(&a["industry"]).to_lowercase();
            if let Some(hit) = r["rules"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|x| js::truthy(&x["if"]) && ind.contains(&js::s(&x["if"]).to_lowercase()))
            {
                values.insert(id.clone(), json!(fill(&js::s(&hit["then"])).text));
                why.insert(
                    id.clone(),
                    json!(format!("Rule: industry is {}", js::s(&hit["if"]))),
                );
            }
        }
        if r["how"] == "stage" && js::truthy(&a["stage"]) {
            let st = js::s(&a["stage"]);
            let t = &r["byStage"][st.as_str()];
            if js::truthy(t) {
                values.insert(id.clone(), json!(fill(&js::s(t)).text));
                why.insert(id.clone(), json!(format!("Rule: stage {st}")));
            }
        }
    }
    (Value::Object(values), Value::Object(why))
}
fn mig(v: &Value) -> Value {
    match v {
        Value::String(s) => json!(migrate_text(s)),
        _ => v.clone(),
    }
}
/// An old page read the new way: "[Company]" / "{company}" become tags, a part's own tagged text moves into the
/// field, and rule / stage parts fold into versions.
pub fn migrate_page(page: &Value) -> Value {
    let mut p = page.clone();
    if let Some(secs) = p.get_mut("sections").and_then(Value::as_array_mut) {
        for s in secs {
            if let Some(f) = s.get_mut("f").and_then(Value::as_object_mut) {
                for (_, v) in f.iter_mut() {
                    *v = json!(migrate_text(&js::s(v)));
                }
            }
        }
    }
    if p["seo"].is_object() {
        let (t, d) = (
            migrate_text(&js::s(&p["seo"]["title"])),
            migrate_text(&js::s(&p["seo"]["description"])),
        );
        p["seo"]["title"] = json!(t);
        p["seo"]["description"] = json!(d);
    }
    let ids: Vec<String> = p["parts"]
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    for id in ids {
        let r = p["parts"][&id].clone();
        if r["how"] == "field" && js::truthy(&r["text"]) {
            let mut it = id.split('.');
            let (sec, key) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
            if let Some(i) = p["sections"]
                .as_array()
                .and_then(|a| a.iter().position(|x| x["id"] == sec))
                && !key.is_empty()
            {
                p["sections"][i]["f"][key] = json!(migrate_text(&js::s(&r["text"])));
                if let Some(m) = p["parts"][&id].as_object_mut() {
                    m.shift_remove("text");
                }
            }
        }
        let r = &mut p["parts"][&id];
        if js::truthy(&r["fallback"]) {
            r["fallback"] = mig(&r["fallback"]);
        }
        if let Some(rules) = r.get_mut("rules").and_then(Value::as_array_mut) {
            for x in rules {
                if x.get("then").is_some() {
                    x["then"] = mig(&x["then"]);
                }
            }
        }
        if let Some(bs) = r.get_mut("byStage").and_then(Value::as_object_mut) {
            for (_, v) in bs.iter_mut() {
                *v = json!(migrate_text(&js::s(v)));
            }
        }
    }
    crate::versions::fold_rules(p)
}
/// The words a part has before any change: a section field, or what a marked part said when it was marked.
pub fn original(page: &Value, id: &str) -> String {
    let mut it = id.split('.');
    let (sec, key) = (it.next().unwrap_or(""), it.next());
    if let Some(m) = page["site"]["marks"]
        .as_array()
        .and_then(|a| a.iter().find(|m| m["id"] == sec))
        && !m["fp"].is_null()
    {
        return js::s(&m["fp"]);
    }
    page["sections"]
        .as_array()
        .and_then(|a| a.iter().find(|s| s["id"] == sec))
        .map(|s| key.map_or(Value::Null, |k| s["f"][k].clone()))
        .filter(|v| !v.is_null())
        .map_or(String::new(), |v| js::s(&v))
}
/// The text a part shows: the company's value, else the page's own.
pub fn shown(page: &Value, values: &Value, section_id: &str, key: &str) -> String {
    let v = &values[part_id(section_id, key).as_str()];
    if !v.is_null() && *v != "" {
        return js::s(v);
    }
    page["sections"]
        .as_array()
        .and_then(|a| a.iter().find(|s| s["id"] == section_id))
        .map(|s| &s["f"][key])
        .filter(|v| !v.is_null())
        .map_or(String::new(), js::s)
}
static BLANK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[[^\]]*\]|\{[a-z]+\}|\{\{").expect("re"));
static NUMS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9][0-9,.]*%?").expect("re"));
static CORP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b)(Inc|Ltd|LLC)(?-u:\b)").expect("re"));
/// Checks on a company's version: name spelled right, no unsourced numbers, length, no blanks, no competitor.
pub fn check_version(
    page: &Value,
    a: &Value,
    values: &Value,
    competitors: &[String],
) -> Vec<String> {
    let mut out = Vec::new();
    let facts = format!(
        "{} {}",
        a["facts"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|f| js::s(&f["text"]))
            .collect::<Vec<_>>()
            .join(" "),
        js::s(&a["angle"])
    );
    let name = js::s(&a["name"]);
    for (id, v) in values.as_object().into_iter().flatten() {
        let r = &page["parts"][id.as_str()];
        if r.is_null() {
            continue;
        }
        let v = js::s(v);
        let label = part_label(page, id);
        if js::truthy(&r["max"]) && js::len(&v) as f64 > js::number(&r["max"]) {
            out.push(format!(
                "{label}: too long ({}/{})",
                js::len(&v),
                js::s(&r["max"])
            ));
        }
        if BLANK.is_match(&v) {
            out.push(format!("{label}: a blank is left"));
        }
        if r["how"] == "claude" {
            for n in NUMS.find_iter(&v) {
                let n = n.as_str();
                if !facts.contains(n.strip_suffix('%').unwrap_or(n)) {
                    out.push(format!("{label}: a number with no source ({n})"));
                    break;
                }
            }
            let low = v.to_lowercase();
            if competitors.iter().any(|c| {
                !c.is_empty() && low.contains(c.to_lowercase().split('.').next().unwrap_or(""))
            }) {
                out.push(format!("{label}: names a competitor"));
            }
            if !CORP.is_match(&v)
                && !name.is_empty()
                && low.contains(&js::cut(&name.to_lowercase(), 4))
                && !v.contains(&name)
            {
                out.push(format!("{label}: company name spelled differently"));
            }
        }
    }
    out
}
pub fn part_label(page: &Value, id: &str) -> String {
    let mut it = id.split('.');
    let (sec, key) = (it.next().unwrap_or(""), it.next());
    if let Some(m) = page["site"]["marks"]
        .as_array()
        .and_then(|a| a.iter().find(|m| m["id"] == sec))
    {
        return js::s(&m["label"]);
    }
    match page["sections"]
        .as_array()
        .and_then(|a| a.iter().find(|s| s["id"] == sec))
    {
        Some(s) => {
            let kind = js::s(&s["kind"]);
            let kl = kind_label().get(&kind).map_or("undefined".into(), js::s);
            let fl = fields()[kind.as_str()]
                .as_array()
                .and_then(|a| a.iter().find(|f| key.is_some_and(|k| f["key"] == k)))
                .map_or(key.unwrap_or("undefined").to_string(), |f| {
                    js::s(&f["label"])
                });
            format!("{kl} · {fl}")
        }
        None => id.to_string(),
    }
}
static SLUG_RUN: LazyLock<Regex> = LazyLock::new(|| Regex::new("[^a-z0-9]+").expect("re"));
pub fn slugify(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let n: String = s.to_lowercase().nfkd().collect();
    let x = SLUG_RUN.replace_all(&n, "-");
    let x = js::cut(x.trim_matches('-'), 60);
    if x.is_empty() { "page".into() } else { x }
}
