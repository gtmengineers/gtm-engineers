//! Small shared pieces (Node `pipeline/abm/util.ts` and `linkedin/api.ts` helpers): the clock, ids, JS-style numbers
//! and strings, Rest.li encoding, sealing with the ABM key, and the error every ABM route turns into words.

use serde_json::Value;
use sha2::{Digest, Sha256};

pub const DAY: i64 = 86_400_000;

/// What went wrong, the way the ABM routes answer it (Node `AbmError` / `LinkedInError` / anything else).
#[derive(Debug, Clone)]
pub enum Fail {
    /// Our own refusal: its status and plain words (and a code the screen reads).
    Abm {
        status: u16,
        message: String,
        code: String,
    },
    /// LinkedIn's refusal, in its words. `reconnect`: the token is gone (401).
    LinkedIn {
        status: u16,
        message: String,
        code: String,
        reconnect: bool,
    },
    /// Anything else (a database error, a broken answer): logged, never shown.
    Other(String),
}
pub type R<T> = std::result::Result<T, Fail>;

impl Fail {
    pub fn abm(status: u16, message: impl Into<String>) -> Self {
        Fail::Abm {
            status,
            message: message.into(),
            code: String::new(),
        }
    }
    pub fn code(status: u16, message: impl Into<String>, code: &str) -> Self {
        Fail::Abm {
            status,
            message: message.into(),
            code: code.into(),
        }
    }
    pub fn li(status: u16, message: impl Into<String>) -> Self {
        Fail::LinkedIn {
            status,
            message: message.into(),
            code: String::new(),
            reconnect: false,
        }
    }
    pub fn message(&self) -> String {
        match self {
            Fail::Abm { message, .. } | Fail::LinkedIn { message, .. } => message.clone(),
            Fail::Other(m) => m.clone(),
        }
    }
    pub fn is_abm(&self) -> bool {
        matches!(self, Fail::Abm { .. })
    }
    pub fn is_li(&self) -> bool {
        matches!(self, Fail::LinkedIn { .. })
    }
    pub fn abm_code(&self) -> &str {
        match self {
            Fail::Abm { code, .. } => code,
            _ => "",
        }
    }
    pub fn status(&self) -> u16 {
        match self {
            Fail::Abm { status, .. } | Fail::LinkedIn { status, .. } => *status,
            Fail::Other(_) => 500,
        }
    }
}
impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message())
    }
}
impl From<sqlx::Error> for Fail {
    fn from(e: sqlx::Error) -> Self {
        Fail::Other(format!("Database error: {e}"))
    }
}

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
/// JS `new Date(ms).toISOString()`.
pub fn iso(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .unwrap_or_default()
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}
pub fn now_iso() -> String {
    iso(now_ms())
}
/// JS `Date.parse` for the ISO strings we store (and plain dates). None when it isn't one.
pub fn parse_ms(s: &str) -> Option<i64> {
    let s = s.trim();
    if let Ok(d) = chrono::DateTime::parse_from_rfc3339(s) {
        return Some(d.timestamp_millis());
    }
    if let Ok(d) = chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f") {
        return Some(d.and_utc().timestamp_millis());
    }
    if let Ok(d) = chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return d
            .and_hms_opt(0, 0, 0)
            .map(|x| x.and_utc().timestamp_millis());
    }
    None
}
/// A SQL expression giving a timestamptz column as JS's ISO string.
pub fn iso_sql(col: &str) -> String {
    format!("to_char({col} at time zone 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"')")
}

/// `${p}_${18 hex}` (Node `newId`).
pub fn new_id(prefix: &str) -> String {
    format!("{prefix}_{}", hex::encode(rand_bytes::<9>()))
}
pub fn rand_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    // Tokens and seals are never made from zeros: no random source stops here, loudly.
    if let Err(e) = getrandom::fill(&mut b) {
        panic!("no random numbers on this computer: {e}");
    }
    b
}
pub fn sha_hex(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}

/// A number the way JSON.stringify writes it (10 not 10.0; NaN and Infinity as null).
pub fn num(n: f64) -> Value {
    if !n.is_finite() {
        return Value::Null;
    }
    if n.fract() == 0.0 && n.abs() < 9.007_199_254_740_992e15 {
        return Value::from(n as i64);
    }
    serde_json::Number::from_f64(n).map_or(Value::Null, Value::Number)
}
/// JS `String(n)` for a number.
pub fn num_str(n: f64) -> String {
    match num(n) {
        Value::Null if n.is_nan() => "NaN".into(),
        Value::Null => if n > 0.0 { "Infinity" } else { "-Infinity" }.into(),
        v => v.to_string(),
    }
}
/// JS `String(v)` for a JSON value (undefined/null → "null" unless the caller handles it).
pub fn js_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => num_str(n.as_f64().unwrap_or(f64::NAN)),
        Value::Object(_) => "[object Object]".into(),
        Value::Array(a) => a
            .iter()
            .map(|x| {
                if x.is_null() {
                    String::new()
                } else {
                    js_str(x)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
    }
}
/// JS `String(v ?? "")`.
pub fn s_or(v: &Value, d: &str) -> String {
    if v.is_null() { d.into() } else { js_str(v) }
}
/// JS `Number(v)` (NaN when it isn't one).
pub fn js_num(v: &Value) -> f64 {
    match v {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                0.0
            } else {
                t.parse::<f64>().unwrap_or(f64::NAN)
            }
        }
        Value::Array(a) if a.is_empty() => 0.0,
        Value::Array(a) if a.len() == 1 => js_num(&a[0]),
        _ => f64::NAN,
    }
}
/// JS `Number(v)` where `undefined` is NaN (a missing key).
pub fn js_num_opt(v: Option<&Value>) -> f64 {
    v.map_or(f64::NAN, js_num)
}
/// JS truthiness.
pub fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}
/// The first `n` UTF-16 units (JS `slice(0, n)`), close enough for text: by chars.
pub fn cut(s: &str, n: usize) -> String {
    let mut units = 0;
    let mut out = String::new();
    for c in s.chars() {
        units += c.len_utf16();
        if units > n {
            break;
        }
        out.push(c);
    }
    out
}

/// JS `encodeURIComponent`.
pub fn encode_uri_component(s: &str) -> String {
    pct(s, b"-_.!~*'()")
}
/// LinkedIn's Rest.li encoding of one value: `encodeURIComponent` plus `( ) ' ! *` (Node `api.ts` enc).
pub fn enc(s: &str) -> String {
    pct(s, b"-_.~")
}
fn pct(s: &str, keep: &[u8]) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || keep.contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
/// Rest.li 2.0 query encoding: objects `(k:v,k2:v2)`, arrays `List(a,b)`, values percent-encoded.
pub fn rli(v: &Value) -> String {
    match v {
        Value::Array(a) => format!("List({})", a.iter().map(rli).collect::<Vec<_>>().join(",")),
        Value::Object(o) => format!(
            "({})",
            o.iter()
                .map(|(k, x)| format!("{}:{}", enc(k), rli(x)))
                .collect::<Vec<_>>()
                .join(",")
        ),
        x => enc(&js_str(x)),
    }
}
pub fn urn_list(urns: &[String]) -> String {
    format!(
        "List({})",
        urns.iter().map(|u| enc(u)).collect::<Vec<_>>().join(",")
    )
}
/// Numeric id from a URN or an id: "urn:li:sponsoredCampaign:123" → "123".
pub fn id_of(urn: &str) -> String {
    urn.rsplit(':').next().unwrap_or("").to_owned()
}

/// The ABM sealing keys (sealed secrets v2: HKDF from `ABM_SECRET_KEY` or `SEAL_MASTER_KEY`; the old derivation from
/// the service key or database address only opens values saved before).
pub fn abm_key_from_env() -> gtm_auth::sealed::Keys {
    gtm_auth::sealed::Keys::from_env(gtm_auth::sealed::Purpose::Abm)
}
/// Seal JSON for one place (`ctx`, e.g. `abm_linkedin|<company>`): v2, `v2.kid.iv.tag.body`.
pub fn seal(key: &gtm_auth::sealed::Keys, ctx: &str, v: &Value) -> R<String> {
    key.seal(ctx, v.to_string().as_bytes())
        .map_err(|e| Fail::Other(e.to_string()))
}
/// Node `unseal`: None when missing, broken, not ours or sealed for another place. Old (v1) values still open.
pub fn unseal(key: &gtm_auth::sealed::Keys, ctx: &str, s: Option<&str>) -> Option<Value> {
    let s = s.filter(|x| !x.is_empty())?;
    serde_json::from_slice(&key.open(ctx, s)?.plain).ok()
}
/// Node `normDomain`: "https://www.Acme.com/x" → "acme.com"; "" when it isn't one.
pub fn norm_domain(s: &str) -> String {
    let mut d = s.trim().to_lowercase();
    if let Some(i) = d.find("://")
        && d[..i].bytes().all(|b| b.is_ascii_lowercase())
        && i > 0
    {
        d = d[i + 3..].to_owned();
    }
    if let Some(x) = d.strip_prefix("www.") {
        d = x.to_owned();
    }
    if let Some(i) = d.find(['/', '?', '#', ':']) {
        d.truncate(i);
    }
    let ok = d.rsplit_once('.').is_some_and(|(head, tld)| {
        !head.is_empty()
            && head
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
            && tld.len() >= 2
            && tld.bytes().all(|b| b.is_ascii_lowercase())
    });
    if ok { d } else { String::new() }
}
