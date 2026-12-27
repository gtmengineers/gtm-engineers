//! The website tag, server side (Node `pipeline/abm/tag.ts` and `tag-directory.ts`): one public key per company, the
//! beacon (`collect`), account link tokens (?a=), the install check and the 7-day counts.
//! Privacy as Node: the raw IP is never stored, only an HMAC of it with our secret, the company and the day; EU/UK
//! visitors count only with consent; no cookies; a visitor's company comes from the customer's own look-up switch.

use super::{Error, Result, say};
use crate::pr::Writer;
use crate::toolkit::js;
use regex::Regex;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

pub use super::tag_loader::{b64u, hmac_b64u, same};

/// What the tag and its pages need from outside, made once per process (`from_env`) or by tests.
#[derive(Clone)]
pub struct TagIo {
    pub db: PgPool,
    /// The data gateway: the install check's page read and the visitor-company look-up.
    pub providers: gtm_providers::Providers,
    /// The company's AI, for page drafts (Node `writeFor`).
    pub writer: Arc<dyn Writer>,
    /// ABM_TAG_SECRET, else derived from DATABASE_URL (Node `secret()`).
    pub secret: String,
    /// Our own address (APP_URL), no trailing slash.
    pub app_origin: String,
    pub credits: gtm_engine::ledger::Credits,
}

/// Node `secret()`: ABM_TAG_SECRET when it has 16+ characters, else sha256("abm-tag:" + (DATABASE_URL ?? "dev")).
pub fn secret_from(tag_secret: Option<&str>, database_url: Option<&str>) -> String {
    if let Some(s) = tag_secret.filter(|s| s.encode_utf16().count() >= 16) {
        return s.to_owned();
    }
    use sha2::Digest;
    hex::encode(sha2::Sha256::digest(
        format!("abm-tag:{}", database_url.unwrap_or("dev")).as_bytes(),
    ))
}

impl TagIo {
    pub fn from_env(db: PgPool) -> Self {
        let raw = |k: &str| std::env::var(k).ok();
        let get = |k: &str| raw(k).filter(|v| !v.is_empty());
        let providers = gtm_providers::Providers::new(
            gtm_providers::Mode::from_provider_mode(get("PROVIDER_MODE").as_deref()),
            get("TREG_BASE_URL").unwrap_or_else(|| "https://treg.to".into()),
            get("TREG_TOKEN"),
            Default::default(),
        )
        .expect("providers");
        Self {
            db,
            providers,
            writer: Arc::new(crate::pr::LiveWriter::from_env()),
            secret: secret_from(
                raw("ABM_TAG_SECRET").as_deref(),
                raw("DATABASE_URL").as_deref(),
            ),
            app_origin: raw("APP_URL")
                .unwrap_or_else(|| "http://localhost:3300".into())
                .trim_end_matches('/')
                .to_owned(),
            credits: super::credits(),
        }
    }
}

// ---- secrets ----------------------------------------------------------------------------------------------------------
/// The only form an IP is ever kept in: salted with our secret, the company and the day (UTC, YYYY-MM-DD). IPv6 by
/// its /64 (`ipNet`).
pub fn ip_hash(secret: &str, ip: &str, company: &str, day: &str) -> String {
    hmac_b64u(
        secret,
        &format!("{day}|{company}|{}", crate::abm_lp::base::ip_net(ip)),
        22,
    )
}
pub fn today() -> String {
    chrono::Utc::now().format("%Y-%m-%d").to_string()
}

// ---- the tag row ------------------------------------------------------------------------------------------------------
#[derive(Debug, Clone, PartialEq)]
pub struct TagRow {
    pub company: String,
    pub key: String,
    pub domains: Vec<String>,
    pub domains_raw: Value,
    pub consent: String,
    pub personalize: bool,
    pub installed_at: Option<String>,
    pub last_seen_at: Option<String>,
    pub last_seen_url: Option<String>,
    pub check: Value,
    pub identify: bool,
}
impl TagRow {
    pub fn to_json(&self) -> Value {
        json!({
            "companyId": self.company, "key": self.key, "domains": self.domains_raw, "consent": self.consent,
            "personalize": self.personalize, "installedAt": self.installed_at, "lastSeenAt": self.last_seen_at,
            "lastSeenUrl": self.last_seen_url, "check": self.check, "identify": self.identify,
        })
    }
}

type Row = (
    String,
    String,
    Option<Value>,
    String,
    bool,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<Value>,
    bool,
);
fn row_sql(filter: &str) -> String {
    format!(
        "select company_id, public_key, allowed_domains, consent_mode, personalize, {}, {}, last_seen_url, {}, check_url, check_result, identify_visitors
         from abm_tags where {filter}",
        super::iso("installed_at"),
        super::iso("last_seen_at"),
        super::iso("checked_at")
    )
}
fn to_tag(r: Row) -> TagRow {
    let domains_raw = r.2.unwrap_or_else(|| json!([]));
    TagRow {
        company: r.0,
        key: r.1,
        domains: domains_raw
            .as_array()
            .map(|a| a.iter().map(js::string).collect())
            .unwrap_or_default(),
        domains_raw,
        consent: r.3,
        personalize: r.4,
        installed_at: r.5,
        last_seen_at: r.6,
        last_seen_url: r.7,
        check: match r.8 {
            Some(at) => {
                json!({ "at": at, "url": r.9.unwrap_or_default(), "result": r.10.unwrap_or(Value::Null) })
            }
            None => Value::Null,
        },
        identify: r.11,
    }
}

/// Node tag.ts `normDomain`: the host of `https://<d>` (lower case, IDN as punycode), without "www.".
pub fn norm_domain(d: &str) -> String {
    let s = js::trim(d).to_lowercase();
    let full = if s.starts_with("http://") || s.starts_with("https://") {
        s
    } else {
        format!("https://{s}")
    };
    match url::Url::parse(&full) {
        Ok(u) => {
            let h = u.host_str().unwrap_or("");
            h.strip_prefix("www.").unwrap_or(h).to_owned()
        }
        Err(_) => String::new(),
    }
}
static OK_DOMAIN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z0-9-]+(\.[a-z0-9-]+)+$").expect("re"));
fn ok_domain(d: &str) -> bool {
    OK_DOMAIN.is_match(d) && d.len() <= 120
}

async fn company_site(db: &PgPool, company: &str) -> String {
    let doc: Option<Value> = sqlx::query_scalar(
        "select doc from company_state where company_id = $1 and key = 'search'",
    )
    .bind(company)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    let site = doc
        .map(|d| d["context"]["site"].clone())
        .unwrap_or(Value::Null);
    norm_domain(&if site.is_null() {
        String::new()
    } else {
        js::string(&site)
    })
}

/// The company's tag, made on first ask (key + their site as the allowed domain).
pub async fn get_tag(db: &PgPool, company: &str) -> Result<TagRow> {
    let q = row_sql("company_id = $1");
    if let Some(r) = sqlx::query_as::<_, Row>(&q)
        .bind(company)
        .fetch_optional(db)
        .await?
    {
        return Ok(to_tag(r));
    }
    let site = company_site(db, company).await;
    let mut b = [0u8; 12];
    getrandom::fill(&mut b).expect("random");
    let key = format!("gtme_{}", b64u(&b));
    let domains = if !site.is_empty() && ok_domain(&site) {
        json!([site])
    } else {
        json!([])
    };
    sqlx::query("insert into abm_tags (company_id, public_key, allowed_domains) values ($1, $2, $3) on conflict (company_id) do nothing")
        .bind(company)
        .bind(&key)
        .bind(&domains)
        .execute(db)
        .await?;
    Ok(to_tag(
        sqlx::query_as::<_, Row>(&q)
            .bind(company)
            .fetch_one(db)
            .await?,
    ))
}

/// Allowed domains, consent mode, personalization. `Err(Say(400, …))` carries Node's `{ error }` words.
pub async fn save_tag(
    db: &PgPool,
    company: &str,
    body: &Value,
) -> Result<std::result::Result<TagRow, String>> {
    get_tag(db, company).await?;
    let mut domains: Option<Value> = None;
    if let Some(d) = body.get("domains") {
        let Some(a) = d.as_array().filter(|a| a.len() <= 10) else {
            return Ok(Err("Up to 10 domains".into()));
        };
        let mut ds: Vec<String> = vec![];
        for x in a {
            let n = norm_domain(&js::string(x));
            if !ds.contains(&n) {
                ds.push(n);
            }
        }
        if let Some(bad) = ds.iter().find(|d| !ok_domain(d)) {
            return Ok(Err(format!(
                "{} isn't a domain",
                if bad.is_empty() { "That" } else { bad }
            )));
        }
        domains = Some(json!(ds));
    }
    let mut consent: Option<String> = None;
    if let Some(c) = body.get("consent") {
        match c.as_str() {
            Some(s @ ("eu_uk" | "everywhere")) => consent = Some(s.into()),
            _ => return Ok(Err("Pick a consent setting".into())),
        }
    }
    let personalize = body.get("personalize").map(js::truthy);
    sqlx::query(
        "update abm_tags set allowed_domains = coalesce($2, allowed_domains), consent_mode = coalesce($3, consent_mode),
           personalize = coalesce($4, personalize) where company_id = $1",
    )
    .bind(company)
    .bind(domains)
    .bind(consent)
    .bind(personalize)
    .execute(db)
    .await?;
    clear_tag_cache();
    Ok(Ok(get_tag(db, company).await?))
}

// Public endpoints look the key up on every page view: a short in-process cache (60 s, cleared past 5,000 keys).
type Cache = HashMap<String, (Instant, Option<TagRow>)>;
static TAG_CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static KEY_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^gtme_[A-Za-z0-9_-]{8,40}$").expect("re"));
fn cache() -> std::sync::MutexGuard<'static, Cache> {
    TAG_CACHE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
pub fn clear_tag_cache() {
    cache().clear();
}
pub async fn tag_by_key(db: &PgPool, key: &str) -> Result<Option<TagRow>> {
    if !KEY_RE.is_match(key) {
        return Ok(None);
    }
    if let Some((at, row)) = cache().get(key)
        && at.elapsed() < Duration::from_secs(60)
    {
        return Ok(row.clone());
    }
    let row = sqlx::query_as::<_, Row>(&row_sql("public_key = $1"))
        .bind(key)
        .fetch_optional(db)
        .await?
        .map(to_tag);
    let mut c = cache();
    if c.len() > 5000 {
        c.clear();
    }
    c.insert(key.to_owned(), (Instant::now(), row.clone()));
    Ok(row)
}

/// Does this Origin belong to the company's allowed domains (or a subdomain of one)?
pub fn origin_allowed(domains: &[String], origin: Option<&str>) -> bool {
    let Some(o) = origin else { return false };
    let Ok(u) = url::Url::parse(o) else {
        return false;
    };
    if !matches!(u.scheme(), "http" | "https") {
        return false;
    }
    let h = u.host_str().unwrap_or("").to_lowercase();
    domains
        .iter()
        .any(|d| h == *d || h == format!("www.{d}") || h.ends_with(&format!(".{d}")))
}
/// Node `corsFor(origin, methods)`, in its header order.
pub fn cors_for(origin: &str, methods: &str) -> Vec<(&'static str, String)> {
    vec![
        ("Access-Control-Allow-Origin", origin.to_owned()),
        ("Access-Control-Allow-Methods", methods.to_owned()),
        ("Access-Control-Allow-Headers", "content-type".into()),
        ("Access-Control-Max-Age", "600".into()),
        ("Vary", "Origin".into()),
    ]
}

// ---- account link tokens (?a=) ----------------------------------------------------------------------------------------
pub fn sign(secret: &str, id: &str, company: &str) -> String {
    hmac_b64u(secret, &format!("tok|{company}|{id}"), 16)
}
static TOKEN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([A-Za-z0-9_-]{6,40})\.([A-Za-z0-9_-]{6,40})$").expect("re"));
/// The token's id when its signature is right for this company.
pub fn signed_token_id(secret: &str, company: &str, token: &str) -> Option<String> {
    let c = TOKEN_RE.captures(token)?;
    same(&sign(secret, &c[1], company), &c[2]).then(|| c[1].to_owned())
}
fn new_token_id() -> String {
    let mut b = [0u8; 9];
    getrandom::fill(&mut b).expect("random");
    b64u(&b)
}
/// The account's link token (the same one until revoked).
pub async fn token_for(io: &TagIo, company: &str, account: &str) -> Result<String> {
    let cur: Option<String> = sqlx::query_scalar("select id from abm_account_tokens where company_id = $1 and account_id = $2 and revoked_at is null order by created_at desc limit 1")
        .bind(company).bind(account).fetch_optional(&io.db).await?;
    let id = match cur {
        Some(id) => id,
        None => {
            let id = new_token_id();
            sqlx::query(
                "insert into abm_account_tokens (id, company_id, account_id) values ($1, $2, $3)",
            )
            .bind(&id)
            .bind(company)
            .bind(account)
            .execute(&io.db)
            .await?;
            id
        }
    };
    Ok(format!("{id}.{}", sign(&io.secret, &id, company)))
}
/// Link tokens for many accounts in two queries.
pub async fn tokens_for(
    io: &TagIo,
    company: &str,
    accounts: &[String],
) -> Result<Map<String, Value>> {
    let mut ids: Vec<String> = vec![];
    for a in accounts {
        if !ids.contains(a) {
            ids.push(a.clone());
        }
    }
    let mut out = Map::new();
    if ids.is_empty() {
        return Ok(out);
    }
    let rows: Vec<(String, String)> = sqlx::query_as("select distinct on (account_id) id, account_id from abm_account_tokens where company_id = $1 and account_id = any($2::text[]) and revoked_at is null order by account_id, created_at desc")
        .bind(company).bind(&ids).fetch_all(&io.db).await?;
    for (id, a) in rows {
        out.insert(a, json!(format!("{id}.{}", sign(&io.secret, &id, company))));
    }
    let missing: Vec<String> = ids.into_iter().filter(|a| !out.contains_key(a)).collect();
    if !missing.is_empty() {
        let fresh: Vec<String> = missing.iter().map(|_| new_token_id()).collect();
        sqlx::query("insert into abm_account_tokens (id, company_id, account_id) select t.id, $1, t.acc from unnest($2::text[], $3::text[]) as t(id, acc)")
            .bind(company).bind(&fresh).bind(&missing).execute(&io.db).await?;
        for (id, a) in fresh.iter().zip(missing) {
            out.insert(a, json!(format!("{id}.{}", sign(&io.secret, id, company))));
        }
    }
    Ok(out)
}
/// Stop an account's links working. The links route then rebuilds the served landing-page snapshots
/// (`abm_lp::snapshot::recompile_company`, Node's revokeTokens did both).
pub async fn revoke_tokens(db: &PgPool, company: &str, account: &str) -> Result<usize> {
    let r = sqlx::query("update abm_account_tokens set revoked_at = now() where company_id = $1 and account_id = $2 and revoked_at is null")
        .bind(company).bind(account).execute(db).await?;
    Ok(r.rows_affected() as usize)
}
/// The account behind a token, or None (bad shape, wrong company, forged or revoked).
pub async fn resolve_token(io: &TagIo, company: &str, token: &str) -> Result<Option<String>> {
    let Some(id) = signed_token_id(&io.secret, company, token) else {
        return Ok(None);
    };
    Ok(sqlx::query_scalar("select account_id from abm_account_tokens where id = $1 and company_id = $2 and revoked_at is null")
        .bind(id).bind(company).fetch_optional(&io.db).await?)
}

// ---- the directory (tag-directory.ts) -----------------------------------------------------------------------------------
#[derive(Debug, Clone, PartialEq)]
pub struct AccountInfo {
    pub id: String,
    pub name: String,
    pub domain: String,
    pub tier: i64,
    pub industry: String,
}
const DIR_SELECT: &str = "select a.id, a.name, a.domain, a.tier::bigint, a.excluded, coalesce(e.attrs->>'industry', '') as industry
  from abm_accounts a left join entities e on e.id::text = a.entity_id";
type DirRow = (
    String,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<String>,
    String,
);
fn to_info(r: DirRow) -> AccountInfo {
    let domain = r.2.unwrap_or_default();
    AccountInfo {
        id: r.0,
        name: r
            .1
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| domain.clone()),
        domain,
        tier: r.3.unwrap_or(0),
        industry: r.5,
    }
}
pub async fn account(db: &PgPool, company: &str, id: &str) -> Result<Option<AccountInfo>> {
    let r: Option<DirRow> = sqlx::query_as(&format!(
        "{DIR_SELECT} where a.company_id = $1 and a.id = $2"
    ))
    .bind(company)
    .bind(id)
    .fetch_optional(db)
    .await?;
    Ok(r.filter(|r| r.4.as_deref().is_none_or(str::is_empty))
        .map(to_info))
}
/// Target accounts (not excluded).
pub async fn targets(db: &PgPool, company: &str) -> Result<Vec<AccountInfo>> {
    let r: Vec<DirRow> = sqlx::query_as(&format!(
        "{DIR_SELECT} where a.company_id = $1 and a.excluded is null order by a.tier, a.name limit {}",
        super::settings::LIST_HARD_MAX
    ))
    .bind(company)
    .fetch_all(db)
    .await?;
    Ok(r.into_iter().map(to_info).collect())
}
/// The company's own customers: Outbound's company records marked customer, then ABM accounts excluded as one.
/// Returns (name, domain, industry).
pub async fn customers(db: &PgPool, company: &str) -> Vec<(String, String, String)> {
    let ents: Vec<(String, Value)> = sqlx::query_as(
        "select key, attrs from entities where workspace_id::text = $1 and kind = 'company'
         and lower(coalesce(attrs->>'customer', '')) in ('yes', 'true', '1', 'y') order by key limit 200",
    )
    .bind(company)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    let accs: Vec<DirRow> = sqlx::query_as(&format!(
        "{DIR_SELECT} where a.company_id = $1 and a.excluded = 'customer' order by a.name limit 200"
    ))
    .bind(company)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    let mut out: Vec<(String, String, String)> = vec![];
    let mut put = |k: String, v: (String, String, String), replace: bool| {
        if let Some(i) = out.iter().position(|x| x.1 == k) {
            if replace {
                out[i] = v;
            }
        } else {
            out.push(v);
        }
    };
    for (key, a) in ents {
        let name = [&a["name"], &a["company"]]
            .into_iter()
            .find(|v| !v.is_null())
            .map_or_else(|| key.clone(), js::string);
        let ind = if a["industry"].is_null() {
            String::new()
        } else {
            js::string(&a["industry"])
        };
        put(key.clone(), (name, key, ind), true);
    }
    for r in accs {
        let i = to_info(r);
        put(i.domain.clone(), (i.name, i.domain, i.industry), false);
    }
    out
}

// ---- the beacon ---------------------------------------------------------------------------------------------------------
const EU_UK: [&str; 32] = [
    "AT", "BE", "BG", "HR", "CY", "CZ", "DK", "EE", "FI", "FR", "DE", "GR", "HU", "IE", "IT", "LV",
    "LT", "LU", "MT", "NL", "PL", "PT", "RO", "SK", "SI", "ES", "SE", "IS", "LI", "NO", "GB", "UK",
];
/// "eu" when the visitor is (probably) in the EEA or UK, "other" when known elsewhere, "" when we can't tell.
/// `h` reads a request header (None when absent).
pub fn region_of(h: impl Fn(&str) -> Option<String>) -> &'static str {
    let c = h("cf-ipcountry")
        .or_else(|| h("x-vercel-ip-country"))
        .or_else(|| h("x-country-code"))
        .unwrap_or_default();
    let c = js::trim(&c).to_uppercase();
    if c.len() == 2 && c.bytes().all(|b| b.is_ascii_uppercase()) && c != "XX" {
        return if EU_UK.contains(&c.as_str()) {
            "eu"
        } else {
            "other"
        };
    }
    // Fly's edge region that took the request, when no country header is present (a visitor reaching a European edge
    // is almost always in Europe).
    let fr = js::trim(&h("fly-region").unwrap_or_default()).to_lowercase();
    if !fr.is_empty() {
        return if FLY_EU.contains(&fr.as_str()) {
            "eu"
        } else {
            "other"
        };
    }
    ""
}
const FLY_EU: [&str; 8] = ["ams", "arn", "cdg", "fra", "lhr", "mad", "otp", "waw"];
/// The visitor's address as the trusted proxy header gives it (the app's lib/client-ip.ts, worked out by the server);
/// "unknown" reads as none.
pub fn client_ip(trusted: &str) -> String {
    if trusted == "unknown" {
        String::new()
    } else {
        trusted.to_owned()
    }
}
static BOT_UA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)bot|crawl|spider|slurp|headless|lighthouse|pagespeed|preview|facebookexternalhit|phantom|puppeteer|playwright|selenium|curl|wget|python-requests|httpclient|go-http|okhttp|java/|axios|node-fetch|scrapy").expect("re")
});
pub fn is_bot_ua(ua: Option<&str>) -> bool {
    match ua {
        None => true,
        Some(u) => u.is_empty() || u.encode_utf16().count() < 20 || BOT_UA.is_match(u),
    }
}

/// A parsed beacon in Node's key order (missing optional keys left out).
pub type Beacon = Map<String, Value>;
static SESSION_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z0-9]{4,16}$").expect("re"));
/// Parse and bound a beacon body. None for anything our loader wouldn't send (j, s and a width).
pub fn parse_beacon(raw: &str) -> Option<Beacon> {
    if raw.is_empty() || raw.encode_utf16().count() > 4000 {
        return None;
    }
    let b: Value = serde_json::from_str(raw).ok()?;
    let o = b.as_object()?;
    let k = o.get("k")?.as_str()?;
    if o.get("j").and_then(Value::as_f64) != Some(1.) {
        return None;
    }
    let s = o.get("s")?.as_str()?;
    if !SESSION_RE.is_match(s) {
        return None;
    }
    let x = js::to_number(o.get("x").unwrap_or(&Value::Null));
    if x.is_nan() || x <= 0. {
        return None;
    }
    let str_of = |key: &str, n: usize| o.get(key).and_then(Value::as_str).map(|v| js::slice(v, n));
    let p = match o.get("p").and_then(Value::as_str) {
        Some(p) if p.starts_with('/') => js::slice(p, 300),
        _ => "/".into(),
    };
    let mut utm = Map::new();
    if let Some(m) = o.get("m").and_then(Value::as_object) {
        for key in ["source", "medium", "campaign", "term", "content"] {
            if let Some(v) = m.get(key).and_then(Value::as_str) {
                utm.insert(key.into(), json!(js::slice(v, 100)));
            }
        }
    }
    let mut out = Map::new();
    out.insert("k".into(), json!(k));
    out.insert("j".into(), json!(1));
    out.insert("p".into(), json!(p));
    out.insert("u".into(), json!(str_of("u", 500).unwrap_or_default()));
    out.insert("r".into(), json!(str_of("r", 120).unwrap_or_default()));
    if let Some(a) = str_of("a", 90) {
        out.insert("a".into(), json!(a));
    }
    out.insert("s".into(), json!(s));
    let c = match o.get("c").and_then(Value::as_f64) {
        Some(1.) => json!(1),
        Some(0.) => json!(0),
        _ => Value::Null,
    };
    out.insert("c".into(), c);
    out.insert("x".into(), js::jnum(x));
    if let Some(v) = str_of("v", 40) {
        out.insert("v".into(), json!(v));
    }
    out.insert("m".into(), Value::Object(utm));
    out.insert("t".into(), json!(str_of("t", 200).unwrap_or_default()));
    Some(out)
}

/// The request as `collect` reads it.
pub struct BeaconReq<'a> {
    pub origin: Option<&'a str>,
    pub body: &'a str,
    pub user_agent: Option<&'a str>,
    pub region: &'static str,
    pub ip: String,
}
/// Status, why (for logs and tests) and the headers to answer with.
pub struct Outcome {
    pub status: u16,
    pub why: &'static str,
    pub headers: Vec<(&'static str, String)>,
}

/// The standing yes to one more helping of this month's visitor recognition.
pub fn more_visitors_rule(month: &str, n: i64) -> String {
    format!("visitors.more:{month}:{n}")
}

/// What visitor recognition may still spend this month: its budget, and the same again for every time a person said to
/// go on. When it's used up, one Work card says so and asks: it never just stops without a word.
pub async fn visitor_room(db: &sqlx::PgPool, company: &str) -> Result<f64> {
    use gtm_engine::spend::{VISITOR_ACTION, VISITOR_MONTHLY_USD as STEP};
    let (month, more): (String, i64) = sqlx::query_as(
        "select to_char(now() at time zone 'America/New_York', 'YYYY-MM'), (select count(*) from external_action_rules where company_id = $1::uuid
            and on_since is not null and rule like 'visitors.more:' || to_char(now() at time zone 'America/New_York', 'YYYY-MM') || ':%')",
    )
    .bind(company)
    .fetch_one(db)
    .await?;
    let cap = STEP * (more + 1) as f64;
    let room = gtm_engine::spend::monthly_room(db, company, VISITOR_ACTION, cap)
        .await
        .unwrap_or(0.);
    if room < 0.02 {
        crate::sent::ask(
            db,
            company,
            &crate::sent::Ask {
                id: &more_visitors_rule(&month, more + 1),
                agent: "abm",
                title: "Keep recognising companies on your site?",
                sub: &format!(
                    "This month's ${cap:.0} is used, so new visitors aren't recognised until next month"
                ),
                yes: (
                    &format!("Allow ${STEP:.0} more"),
                    "effects.moreVisitors",
                    json!({ "month": month, "n": more + 1 }),
                    "Recognising new visitors again",
                ),
                other: ("Stop until next month", "", Value::Null, "Starts again next month"),
            },
        )
        .await?;
    }
    Ok(room)
}

/// Which company a visitor's network belongs to: asked once a month per visitor; only the company is kept.
async fn visitor_company(
    io: &TagIo,
    company: &str,
    ip: &str,
    hash: &str,
) -> Result<Option<(String, String)>> {
    let c: Option<(Option<String>, Option<String>)> = sqlx::query_as("select domain, name from abm_visitor_companies where company_id = $1 and ip_hash = $2 and looked_at > now() - interval '30 days'")
        .bind(company).bind(hash).fetch_optional(&io.db).await?;
    if let Some((d, n)) = c {
        return Ok(d
            .filter(|d| !d.is_empty())
            .map(|d| (d, n.unwrap_or_default())));
    }
    let mut o =
        gtm_providers::CallOptions::new(company, js::slice(&format!("ipco:{company}:{hash}"), 250));
    o.max_cost_usd = Some(0.02);
    // Visitors trigger these lookups, so they have their own monthly budget, recorded and held like any paid
    // request: once it is used up, Work asks before going on.
    o.spend_as = Some(("abm".into(), gtm_engine::spend::VISITOR_ACTION.into()));
    if visitor_room(&io.db, company).await.unwrap_or(0.) < 0.02 {
        return Ok(None);
    }
    let mut attempts = gtm_providers::Attempts::default();
    let r = io
        .providers
        .call(
            "moltsets.companies.identify.ip",
            &json!({ "ip_address": ip }),
            &o,
            &mut attempts,
            chrono::Utc::now().timestamp_millis(),
        )
        .await
        .ok();
    let co = r
        .as_ref()
        .map(|r| r.body["results"]["companies"][0].clone())
        .unwrap_or(Value::Null);
    let first = |a: &Value, b: &Value| {
        let v = if a.is_null() { b } else { a };
        if v.is_null() {
            String::new()
        } else {
            js::string(v)
        }
    };
    let d = clean_host(&first(&co["domain"], &co["website"]).to_lowercase());
    let hit = (!d.is_empty()).then(|| (d, first(&co["name"], &co["company_name"])));
    sqlx::query("insert into abm_visitor_companies (company_id, ip_hash, domain, name, looked_at) values ($1,$2,$3,$4, now()) on conflict (company_id, ip_hash) do update set domain = excluded.domain, name = excluded.name, looked_at = now()")
        .bind(company).bind(hash).bind(hit.as_ref().map(|h| &h.0)).bind(hit.as_ref().map(|h| &h.1)).execute(&io.db).await?;
    Ok(hit)
}
/// `.replace(/^https?:\/\//, "").replace(/^www\./, "").replace(/\/.*$/, "")`.
pub fn clean_host(s: &str) -> String {
    let s = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
        .unwrap_or(s);
    let s = s.strip_prefix("www.").unwrap_or(s);
    // `.` doesn't cross a line break and `$` is the end: the first slash on the last line.
    let last = s
        .rfind(['\n', '\r', '\u{2028}', '\u{2029}'])
        .map_or(0, |j| j + s[j..].chars().next().map_or(1, char::len_utf8));
    match s[last..].find('/') {
        Some(k) => s[..last + k].to_owned(),
        None => s.to_owned(),
    }
}

/// Everything /api/abm/collect does. 204 for "taken" and for drops the browser shouldn't learn from.
pub async fn collect(io: &TagIo, req: BeaconReq<'_>) -> Result<Outcome> {
    let out = |status: u16, why: &'static str, headers: Vec<(&'static str, String)>| {
        Ok(Outcome {
            status,
            why,
            headers,
        })
    };
    let raw = js::slice(req.body, 4001);
    let Some(b) = parse_beacon(&raw) else {
        return out(400, "bad beacon", vec![]);
    };
    let key = b["k"].as_str().unwrap_or("");
    let Some(tag) = tag_by_key(&io.db, key).await? else {
        return out(404, "unknown key", vec![]);
    };
    if !origin_allowed(&tag.domains, req.origin) {
        return out(403, "origin not allowed", vec![]);
    }
    let h = cors_for(req.origin.unwrap_or(""), "POST, OPTIONS");
    if is_bot_ua(req.user_agent) {
        return out(204, "bot", h);
    }
    if b["c"] == json!(0) {
        return out(204, "consent refused", h);
    }
    let region = req.region;
    if (region == "eu" || tag.consent == "everywhere") && b["c"] != json!(1) {
        return out(204, "no consent", h);
    }
    let ip = req.ip.clone();
    let hash = ip_hash(
        &io.secret,
        if ip.is_empty() { "none" } else { &ip },
        &tag.company,
        &today(),
    );
    let db = &io.db;
    if crate::site::store::over_limit(db, &format!("abm-tag:{}:{hash}", tag.key), 60_000, 60).await
        || crate::site::store::over_limit(db, &format!("abm-tag:{}", tag.key), 60_000, 3000).await
    {
        return out(429, "rate limited", h);
    }
    let co = tag.company.as_str();
    let account_id = match b.get("a").and_then(Value::as_str) {
        Some(a) if !a.is_empty() => resolve_token(io, co, a).await?,
        _ => None,
    };
    let acc = match &account_id {
        Some(a) => account(db, co, a).await.ok().flatten(),
        None => None,
    };
    let now = chrono::Utc::now();
    let vis = if tag.identify && account_id.is_none() && !ip.is_empty() {
        visitor_company(io, co, &ip, &hash).await.ok().flatten()
    } else {
        None
    };
    let version = b.get("v").and_then(Value::as_str).filter(|v| !v.is_empty());
    sqlx::query("insert into abm_tag_events (company_id, at, path, account_id, version_id, ip_hash, session, region, utm, referrer, visitor_domain, visitor_name)
      values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)")
        .bind(co).bind(now).bind(b["p"].as_str()).bind(&account_id).bind(b.get("v").and_then(Value::as_str))
        .bind(&hash).bind(b["s"].as_str()).bind(region).bind(&b["m"]).bind(b["r"].as_str().unwrap_or(""))
        .bind(vis.as_ref().map(|v| &v.0)).bind(vis.as_ref().map(|v| &v.1))
        .execute(db).await?;
    let url = b["u"].as_str().unwrap_or("");
    let url = url.split('?').next().unwrap_or("");
    sqlx::query("update abm_tags set installed_at = coalesce(installed_at, $2), last_seen_at = $2, last_seen_url = $3 where company_id = $1")
        .bind(co).bind(now).bind(url).execute(db).await?;
    if tag.installed_at.is_none() {
        // The tag is on: versions approved while waiting for it go live now.
        sqlx::query("update abm_page_versions set status = 'live', updated_at = now() where company_id = $1 and status = 'approved'")
            .bind(co).execute(db).await?;
        cache().remove(&tag.key);
    }
    if let Some(v) = version {
        sqlx::query(
            "update abm_page_versions set views = views + 1 where id = $1 and company_id = $2",
        )
        .bind(v)
        .bind(co)
        .execute(db)
        .await?;
    }
    let mut r = [0u8; 2];
    getrandom::fill(&mut r).expect("random");
    if u16::from_le_bytes(r) < 131 {
        let _ = sqlx::query(
            "delete from abm_tag_events where company_id = $1 and at < now() - interval '90 days'",
        )
        .bind(co)
        .execute(db)
        .await;
    }
    let visit = super::signals::Visit {
        domain: acc.as_ref().map(|a| a.domain.as_str()),
        account: account_id.as_deref(),
        url,
        path: b["p"].as_str().unwrap_or("/"),
        at: Some(now),
        source: "tag",
        session: Some(&hash),
        name: "",
        provider: None,
    };
    if let Err(e) = super::signals::record_visit(db, co, visit).await {
        eprintln!("abm visit sink {e}");
    }
    out(204, "ok", h)
}

// ---- install check ------------------------------------------------------------------------------------------------------
pub const CHECK_MAX_USD: f64 = 0.01;

/// One page read through the data gateway's web extract: (text, usd). Errors propagate (Node's fetcher throws).
async fn fetch_page(io: &TagIo, company: &str, url: &str, key: &str) -> Result<(String, f64)> {
    let mut o = gtm_providers::CallOptions::new(
        company,
        js::slice(
            &format!(
                "abm-tag-check:{company}:{key}:{}",
                chrono::Utc::now().timestamp_millis()
            ),
            250,
        ),
    );
    o.max_cost_usd = Some(CHECK_MAX_USD / 2.);
    let mut attempts = gtm_providers::Attempts::default();
    let r = io
        .providers
        .call(
            "treg.web.extract",
            &json!({ "url": url }),
            &o,
            &mut attempts,
            chrono::Utc::now().timestamp_millis(),
        )
        .await
        .map_err(|e| Error::Other(e.0))?;
    if !(200..300).contains(&r.status) || r.treg_error || r.pending {
        return Ok((String::new(), r.cost_usd));
    }
    Ok((
        (if r.body.is_null() {
            "\"\"".to_owned()
        } else {
            serde_json::to_string(&r.body).unwrap_or_default()
        }),
        r.cost_usd,
    ))
}

static GTM_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"GTM-[A-Z0-9]{4,10}").expect("re"));

/// Look for the loader (or a GTM container carrying the key) on the customer's page; costs one credit hold.
pub async fn check_install(io: &TagIo, company: &str, user: &str, url_in: &str) -> Result<Value> {
    let tag = get_tag(&io.db, company).await?;
    let lower = url_in.to_lowercase();
    let url = if lower.starts_with("http://") || lower.starts_with("https://") {
        js::trim(url_in).to_owned()
    } else {
        format!("https://{}", js::trim(url_in))
    };
    let host = match url::Url::parse(&url) {
        Ok(u) => u.host_str().unwrap_or("").to_lowercase(),
        Err(_) => return say(400, "That address doesn't look right"),
    };
    if !tag
        .domains
        .iter()
        .any(|d| host == *d || host.ends_with(&format!(".{d}")))
    {
        return say(400, "Add this domain to your allowed domains first");
    }
    let hold = gtm_engine::ledger::reserve(
        &io.db,
        gtm_engine::ledger::Reserve {
            company,
            user,
            agent: "abm",
            action_key: "abm.tag_check",
            units: 1.,
            reference: &js::slice(&url, 200),
            credits: Some(1.),
            why: "",
        },
        io.credits,
    )
    .await?;
    let mut usd = 0.;
    let mut container: Option<String> = None;
    let res: Result<&str> = async {
        let (text, u) = fetch_page(io, company, &url, "page").await?;
        usd += u;
        if text.is_empty() {
            return Ok("couldnt_read");
        }
        if text.contains(&tag.key) || text.contains("api/abm/tag/js") {
            return Ok("loader");
        }
        let Some(gtm) = GTM_RE.find(&text).map(|m| m.as_str().to_owned()) else {
            return Ok("not_found");
        };
        container = Some(gtm.clone());
        let (c, u) = fetch_page(
            io,
            company,
            &format!("https://www.googletagmanager.com/gtm.js?id={gtm}"),
            &gtm,
        )
        .await?;
        usd += u;
        Ok(if c.contains(&tag.key) {
            "gtm_with_key"
        } else {
            "gtm"
        })
    }
    .await;
    gtm_engine::ledger::settle(
        &io.db,
        &hold.id.to_string(),
        usd,
        None,
        None,
        None,
        io.credits,
    )
    .await?;
    let result = res?;
    sqlx::query("update abm_tags set check_url = $2, check_result = $3, checked_at = now() where company_id = $1")
        .bind(company).bind(&url).bind(json!(result)).execute(&io.db).await?;
    let t = get_tag(&io.db, company).await?;
    let mut out = json!({ "result": result });
    if let Some(c) = container {
        out["container"] = json!(c);
    }
    out["lastSeenAt"] = json!(t.last_seen_at);
    out["tag"] = t.to_json();
    Ok(out)
}

/// Recent tag activity: page views in 7 days, from target accounts, unique visitors (hashed).
pub async fn tag_stats(db: &PgPool, company: &str) -> Result<Value> {
    let (v, a, u): (i32, i32, i32) = sqlx::query_as(
        "select count(*)::int, count(account_id)::int, count(distinct ip_hash)::int
      from abm_tag_events where company_id = $1 and at > now() - interval '7 days'",
    )
    .bind(company)
    .fetch_one(db)
    .await?;
    Ok(json!({ "views7d": v, "accountViews7d": a, "visitors7d": u }))
}
