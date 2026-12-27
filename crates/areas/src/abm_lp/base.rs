//! Private copies of the small reads landing pages make from other ABM modules (Node `pipeline/abm/tag.ts` tokens and
//! secret, `abm/pages.ts` brainOf, `abm-flow/store.ts` load/mutate, `abm/tag-directory.ts` customers,
//! `outbound/settings.ts`, `abm-flow/tools.ts` execFor, `abm/util.ts`). SQL is copied one for one. To be deduped
//! with the ABM core port.

use super::{LpError, R};
use base64::Engine;
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use sqlx::{PgPool, Row};

pub fn b64u(b: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}
pub fn random_bytes(n: usize) -> Vec<u8> {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).expect("random");
    b
}
/// Node `abm-lp/pages.ts` `newId`: `<p>_<8 random bytes, base64url>`.
pub fn new_id(p: &str) -> String {
    format!("{p}_{}", b64u(&random_bytes(8)))
}
/// Node `abm/util.ts` `newId`: `<p>_<9 random bytes, hex>`.
pub fn new_hex_id(p: &str) -> String {
    format!("{p}_{}", hex::encode(random_bytes(9)))
}

fn hmac_b64u(secret: &str, msg: &str) -> String {
    let mut m = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("hmac");
    m.update(msg.as_bytes());
    b64u(&m.finalize().into_bytes())
}
/// Constant-time equal (Node `timingSafeEqual` after a length check).
pub fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

// ---- tokens (abm/tag.ts) --------------------------------------------------------------------------------------------
fn sign(secret: &str, id: &str, company: &str) -> String {
    hmac_b64u(secret, &format!("tok|{company}|{id}"))[..16].to_owned()
}
/// The IP hash: salted with our secret, the company and the day (`YYYY-MM-DD`). IPv6 by its /64.
pub fn ip_hash(secret: &str, ip: &str, company: &str, day: &str) -> String {
    hmac_b64u(secret, &format!("{day}|{company}|{}", ip_net(ip)))[..22].to_owned()
}

/// The network an address stands for: IPv4 as is; IPv6 by its /64 (one household or one server gets a whole /64, so
/// each of its addresses counts as the same visitor for caching and rate limits).
pub fn ip_net(ip: &str) -> String {
    let mut s = ip.trim().to_lowercase();
    s = s.trim_start_matches('[').to_owned();
    if s.ends_with(']') {
        s.pop();
    }
    if let Some(i) = s.find('%') {
        s.truncate(i);
    }
    let v4 = |x: &str| {
        let p: Vec<&str> = x.split('.').collect();
        p.len() == 4
            && p.iter()
                .all(|g| (1..=3).contains(&g.len()) && g.bytes().all(|b| b.is_ascii_digit()))
    };
    if let Some(rest) = s.strip_prefix("::ffff:")
        && v4(rest)
    {
        return rest.to_owned();
    }
    if !s.contains(':') {
        return s;
    }
    // An embedded IPv4 tail sits below the /64 anyway.
    if let Some(i) = s.rfind(':')
        && v4(&s[i + 1..])
        && s[i + 1..].contains('.')
    {
        s = format!("{}:0:0", &s[..i]);
    }
    let (head, tail) = match s.split_once("::") {
        Some((h, t)) => (h.to_owned(), Some(t.to_owned())),
        None => (s.clone(), None),
    };
    let h: Vec<String> = if head.is_empty() {
        vec![]
    } else {
        head.split(':').map(str::to_owned).collect()
    };
    let t: Vec<String> = match &tail {
        Some(t) if !t.is_empty() => t.split(':').map(str::to_owned).collect(),
        _ => vec![],
    };
    let groups: Vec<String> = if tail.is_some() {
        let fill = 8usize.saturating_sub(h.len() + t.len());
        h.iter()
            .cloned()
            .chain(std::iter::repeat_n("0".to_owned(), fill))
            .chain(t.iter().cloned())
            .collect()
    } else {
        h
    };
    let hex = |g: &String| (1..=4).contains(&g.len()) && g.bytes().all(|b| b.is_ascii_hexdigit());
    if groups.len() != 8 || !groups.iter().all(hex) {
        return s;
    }
    let short: Vec<String> = groups[..4]
        .iter()
        .map(|g| {
            let x = g.trim_start_matches('0');
            if x.is_empty() {
                "0".to_owned()
            } else {
                x.to_owned()
            }
        })
        .collect();
    format!("{}::/64", short.join(":"))
}
fn token_parts(token: &str) -> Option<(&str, &str)> {
    let (id, sig) = token.split_once('.')?;
    let ok = |s: &str| {
        (6..=40).contains(&s.len())
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    };
    (ok(id) && ok(sig)).then_some((id, sig))
}
/// The token's id when its signature is right for this company (Node `signedTokenId`).
pub fn signed_token_id(secret: &str, company: &str, token: &str) -> Option<String> {
    let (id, sig) = token_parts(token)?;
    same(sign(secret, id, company).as_bytes(), sig.as_bytes()).then(|| id.to_owned())
}
/// The account behind a link token, or None (Node `resolveToken`).
pub async fn resolve_token(
    db: &PgPool,
    secret: &str,
    company: &str,
    token: &str,
) -> R<Option<String>> {
    let Some(id) = signed_token_id(secret, company, token) else {
        return Ok(None);
    };
    Ok(sqlx::query_scalar("select account_id from abm_account_tokens where id = $1 and company_id = $2 and revoked_at is null")
        .bind(id)
        .bind(company)
        .fetch_optional(db)
        .await?)
}
/// Link tokens for many accounts in two queries (Node `tokensFor`).
pub async fn tokens_for(
    db: &PgPool,
    secret: &str,
    company: &str,
    accounts: &[String],
) -> R<serde_json::Map<String, Value>> {
    let mut ids: Vec<String> = vec![];
    for a in accounts {
        if !ids.contains(a) {
            ids.push(a.clone());
        }
    }
    let mut out = serde_json::Map::new();
    if ids.is_empty() {
        return Ok(out);
    }
    let rows = sqlx::query("select distinct on (account_id) id, account_id from abm_account_tokens where company_id = $1 and account_id = any($2::text[]) and revoked_at is null order by account_id, created_at desc")
        .bind(company)
        .bind(&ids)
        .fetch_all(db)
        .await?;
    for r in rows {
        let id: String = r.get("id");
        let acc: String = r.get("account_id");
        out.insert(acc, json!(format!("{id}.{}", sign(secret, &id, company))));
    }
    let missing: Vec<&String> = ids.iter().filter(|a| !out.contains_key(*a)).collect();
    if !missing.is_empty() {
        let fresh: Vec<(String, String)> = missing
            .iter()
            .map(|a| (b64u(&random_bytes(9)), (*a).clone()))
            .collect();
        sqlx::query("insert into abm_account_tokens (id, company_id, account_id) select t.id, $1, t.acc from unnest($2::text[], $3::text[]) as t(id, acc)")
            .bind(company)
            .bind(fresh.iter().map(|f| f.0.clone()).collect::<Vec<_>>())
            .bind(fresh.iter().map(|f| f.1.clone()).collect::<Vec<_>>())
            .execute(db)
            .await?;
        // Node's object lists existing tokens first, then the fresh ones.
        for (id, a) in fresh {
            out.insert(a, json!(format!("{id}.{}", sign(secret, &id, company))));
        }
    }
    Ok(out)
}

// ---- the tag row (abm/tag.ts getTag, read side) -----------------------------------------------------------------------
fn to_tag(r: &sqlx::postgres::PgRow) -> Value {
    let ts = |k: &str| {
        r.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>(k)
            .ok()
            .flatten()
            .map(super::iso)
    };
    let checked = ts("checked_at");
    json!({
        "companyId": r.get::<String, _>("company_id"),
        "key": r.get::<String, _>("public_key"),
        "domains": r.try_get::<Option<Value>, _>("allowed_domains").ok().flatten().unwrap_or(json!([])),
        "consent": r.try_get::<Option<String>, _>("consent_mode").ok().flatten(),
        "personalize": r.try_get::<Option<bool>, _>("personalize").ok().flatten().unwrap_or(false),
        "installedAt": ts("installed_at"),
        "lastSeenAt": ts("last_seen_at"),
        "lastSeenUrl": r.try_get::<Option<String>, _>("last_seen_url").ok().flatten(),
        "check": checked.map(|at| json!({ "at": at, "url": r.try_get::<Option<String>, _>("check_url").ok().flatten().unwrap_or_default(), "result": r.try_get::<Option<Value>, _>("check_result").ok().flatten() })),
        "identify": r.try_get::<Option<bool>, _>("identify_visitors").ok().flatten().unwrap_or(false),
    })
}
/// Node `tag.ts` `normDomain`: the URL's host name without `www.`.
pub fn tag_norm_domain(d: &str) -> String {
    let s = d.trim().to_lowercase();
    let full = if s.starts_with("http://") || s.starts_with("https://") {
        s
    } else {
        format!("https://{s}")
    };
    url::Url::parse(&full)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .map(|h| h.strip_prefix("www.").map(str::to_owned).unwrap_or(h))
        .unwrap_or_default()
}
fn ok_domain(d: &str) -> bool {
    d.len() <= 120
        && d.split('.').count() >= 2
        && d.split('.').all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
}
/// The company's tag, made on first ask (key + their site as the allowed domain).
pub async fn get_tag(db: &PgPool, company: &str) -> R<Value> {
    if let Some(r) = sqlx::query("select * from abm_tags where company_id = $1")
        .bind(company)
        .fetch_optional(db)
        .await?
    {
        return Ok(to_tag(&r));
    }
    let doc: Option<Value> = sqlx::query_scalar(
        "select doc from company_state where company_id = $1 and key = 'search'",
    )
    .bind(company)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    let site = tag_norm_domain(
        doc.as_ref()
            .and_then(|d| d.pointer("/context/site"))
            .and_then(Value::as_str)
            .unwrap_or(""),
    );
    let key = format!("gtme_{}", b64u(&random_bytes(12)));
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
    let r = sqlx::query("select * from abm_tags where company_id = $1")
        .bind(company)
        .fetch_one(db)
        .await?;
    Ok(to_tag(&r))
}
/// Node `saveTag` with `{ domains }` only (a connected subdomain is allowed on the tag).
pub async fn save_tag_domains(db: &PgPool, company: &str, domains: &[String]) -> R<()> {
    get_tag(db, company).await?;
    let mut ds: Vec<String> = vec![];
    for d in domains {
        let n = tag_norm_domain(d);
        if !ds.contains(&n) {
            ds.push(n);
        }
    }
    if ds.len() > 10 || ds.iter().any(|d| !ok_domain(d)) {
        return Ok(());
    }
    sqlx::query("update abm_tags set allowed_domains = $2 where company_id = $1")
        .bind(company)
        .bind(json!(ds))
        .execute(db)
        .await?;
    Ok(())
}
/// The tag row by its public key (Node `tagByKey`, without its minute cache).
pub async fn tag_by_key(db: &PgPool, key: &str) -> R<Option<Value>> {
    let ok = key.strip_prefix("gtme_").is_some_and(|k| {
        (8..=40).contains(&k.len())
            && k.bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    });
    if !ok {
        return Ok(None);
    }
    Ok(sqlx::query("select * from abm_tags where public_key = $1")
        .bind(key)
        .fetch_optional(db)
        .await?
        .map(|r| to_tag(&r)))
}
/// Does this Origin belong to the company's allowed domains (or a subdomain of one)?
pub fn origin_allowed(tag: &Value, origin: Option<&str>) -> bool {
    let Some(o) = origin else { return false };
    let Ok(u) = url::Url::parse(o) else {
        return false;
    };
    if u.scheme() != "http" && u.scheme() != "https" {
        return false;
    }
    let h = u.host_str().unwrap_or("").to_lowercase();
    tag["domains"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .any(|d| h == d || h == format!("www.{d}") || h.ends_with(&format!(".{d}")))
}
/// The visitor's address (Node `clientIp`): the trusted proxy header's (lib/client-ip.ts, worked out by the server);
/// "unknown" reads as none.
pub fn client_ip(trusted: &str) -> String {
    crate::abm::tag::client_ip(trusted)
}

// ---- the company (abm/pages.ts brainOf) -------------------------------------------------------------------------------
async fn state_doc(db: &PgPool, company: &str, key: &str) -> Value {
    sqlx::query_scalar::<_, Value>(
        "select doc from company_state where company_id = $1 and key = $2",
    )
    .bind(company)
    .bind(key)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .unwrap_or(Value::Null)
}
pub async fn search_doc(db: &PgPool, company: &str) -> Value {
    state_doc(db, company, "search").await
}
pub async fn gtm_doc(db: &PgPool, company: &str) -> Value {
    state_doc(db, company, "gtm").await
}
/// JS `String(x ?? "")`.
pub fn js_str(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => js_num(n.as_f64().unwrap_or(0.)),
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
        Value::Object(_) => "[object Object]".into(),
    }
}
/// JS number to string for the common cases.
pub fn js_num(f: f64) -> String {
    if f.is_nan() {
        "NaN".into()
    } else if f.fract() == 0.0 && f.abs() < 1e21 {
        format!("{}", f as i64)
    } else {
        format!("{f}")
    }
}
/// A JS number as JSON (integers without a ".0").
pub fn jnum(f: f64) -> Value {
    if f.is_finite() && f.fract() == 0.0 && f.abs() < 9e15 {
        json!(f as i64)
    } else {
        json!(f)
    }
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
/// The company's brain (Node `brainOf`).
pub async fn brain_of(db: &PgPool, company: &str) -> Value {
    let doc = search_doc(db, company).await;
    let c = &doc["context"];
    let src: Vec<(String, String)> = doc["proofSources"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| (js_str(&s["id"]), js_str(&s["label"])))
        .collect();
    let take = |v: &Value, n: usize| {
        Value::Array(
            v.as_array()
                .map(|a| a.iter().take(n).cloned().collect())
                .unwrap_or_default(),
        )
    };
    let or_str = |v: &Value| {
        if truthy(v) || v.is_string() {
            v.clone()
        } else {
            json!("")
        }
    };
    let proof: Vec<Value> = doc["proof"]
        .as_array()
        .into_iter()
        .flatten()
        .take(50)
        .map(|p| {
            let sid = js_str(&p["sourceId"]);
            json!({ "id": js_str(&p["id"]), "fact": js_str(&p["fact"]), "type": js_str(&p["type"]),
                "topics": p["topics"].as_array().into_iter().flatten().map(js_str).collect::<Vec<_>>(),
                "source": src.iter().find(|(id, _)| *id == sid).map(|x| x.1.clone()).unwrap_or_default() })
        })
        .filter(|p| p["fact"].as_str().is_some_and(|s| !s.is_empty()))
        .collect();
    let competitors: Vec<Value> = doc["competitors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| x["on"] != json!(false) && !truthy(&x["mine"]))
        .map(|x| js_str(&x["domain"]))
        .filter(|s| !s.is_empty())
        .map(Value::from)
        .collect();
    json!({
        "company": if c["company"].is_null() { json!("") } else { or_str(&c["company"]) },
        "site": if c["site"].is_null() { json!("") } else { c["site"].clone() },
        "offerings": take(&c["offerings"], 10),
        "buyers": if c["buyers"].is_null() { json!("") } else { c["buyers"].clone() },
        "facts": take(&c["productFacts"], 15),
        "voice": if c["voice"].is_null() { json!("") } else { c["voice"].clone() },
        "proof": proof,
        "competitors": competitors,
    })
}

// ---- the ABM document (abm-flow/store.ts) -----------------------------------------------------------------------------
/// The company's ABM document and its version (0 = none stored: Node's `emptyFlow()`, whose accounts are `[]`).
pub async fn flow_load(db: &PgPool, company: &str) -> R<(Value, i32)> {
    let r = sqlx::query("select doc, version from abm_flow where company_id = $1")
        .bind(company)
        .fetch_optional(db)
        .await?;
    Ok(match r {
        Some(r) => (r.get("doc"), r.get("version")),
        None => (json!({ "accounts": [] }), 0),
    })
}
/// Load, change, save; retried when someone saved in between (Node `mutate`). None when no document is stored.
pub async fn flow_mutate<T>(
    db: &PgPool,
    company: &str,
    mut f: impl FnMut(&mut Value) -> T,
) -> R<Option<T>> {
    for _ in 0..4 {
        let (mut doc, version) = flow_load(db, company).await?;
        if version == 0 {
            return Ok(None);
        }
        let out = f(&mut doc);
        let n = sqlx::query("update abm_flow set doc = $2, version = version + 1, updated_at = now() where company_id = $1 and version = $3")
            .bind(company)
            .bind(&doc)
            .bind(version)
            .execute(db)
            .await?
            .rows_affected();
        if n > 0 {
            return Ok(Some(out));
        }
    }
    Err(LpError::internal("Changed somewhere else"))
}

// ---- the company's customers (abm/tag-directory.ts) -------------------------------------------------------------------
const SELECT: &str = "select a.id, a.name, a.domain, a.tier, a.excluded, coalesce(e.attrs->>'industry', '') as industry
  from abm_accounts a left join entities e on e.id::text = a.entity_id";
pub async fn customers(db: &PgPool, company: &str) -> Vec<Value> {
    let ents = sqlx::query("select key, attrs from entities where workspace_id::text = $1 and kind = 'company'
      and lower(coalesce(attrs->>'customer', '')) in ('yes', 'true', '1', 'y') order by key limit 200")
        .bind(company)
        .fetch_all(db)
        .await
        .unwrap_or_default();
    let accs = sqlx::query(&format!(
        "{SELECT} where a.company_id = $1 and a.excluded = 'customer' order by a.name limit 200"
    ))
    .bind(company)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    let mut out: Vec<(String, Value)> = vec![];
    for r in ents {
        let key: String = r.try_get("key").unwrap_or_default();
        let a: Value = r
            .try_get::<Option<Value>, _>("attrs")
            .ok()
            .flatten()
            .unwrap_or(json!({}));
        let name = if !a["name"].is_null() {
            js_str(&a["name"])
        } else if !a["company"].is_null() {
            js_str(&a["company"])
        } else {
            key.clone()
        };
        let v = json!({ "name": name, "domain": key, "industry": js_str(&a["industry"]) });
        if let Some(x) = out.iter_mut().find(|x| x.0 == key) {
            x.1 = v;
        } else {
            out.push((key, v));
        }
    }
    for r in accs {
        let domain: String = r.try_get("domain").unwrap_or_default();
        if out.iter().any(|x| x.0 == domain) {
            continue;
        }
        let name: Option<String> = r.try_get("name").ok().flatten();
        let industry: Option<String> = r.try_get("industry").ok().flatten();
        out.push((domain.clone(), json!({ "name": name.filter(|n| !n.is_empty()).unwrap_or(domain.clone()), "domain": domain, "industry": industry.unwrap_or_default() })));
    }
    out.into_iter().map(|x| x.1).collect()
}

// ---- outbound settings ------------------------------------------------------------------------------------------------
/// Claude or ChatGPT connected in Outbound settings, or a working own key (Node `writerConnected`).
pub async fn writer_connected(db: &PgPool, company: &str) -> bool {
    let c: Option<Option<Value>> = sqlx::query_scalar(
        "select connections from outbound_settings where workspace_id::text = $1",
    )
    .bind(company)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    let c = c.flatten().unwrap_or(Value::Null);
    // Or someone in the company added their own API key that still works.
    c["claude"] == json!(true)
        || c["chatgpt"] == json!(true)
        || crate::b::ai::company_has_key(db, company).await
}

// ---- the company's own tools (abm-flow/tools.ts execFor) --------------------------------------------------------------
/// Why a tool call didn't happen: not connected (Node `NotConnected`), or it failed.
#[derive(Debug)]
pub enum ToolError {
    NotConnected(String),
    Failed(String),
}
/// Run a named action on the company's connected tool (Composio's proxy).
pub async fn exec(
    db: &PgPool,
    composio_base: &str,
    company: &str,
    slug: &str,
    tool: &str,
    args: &Value,
) -> Result<Value, ToolError> {
    let r = sqlx::query(
        "select account_id, status from connections where company_id::text = $1 and tool_key = $2",
    )
    .bind(company)
    .bind(tool)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    let active = r.is_some_and(|r| {
        r.try_get::<String, _>("status")
            .is_ok_and(|s| s == "active")
    });
    if !active {
        return Err(ToolError::NotConnected(format!("{tool} isn't connected")));
    }
    gtm_connections::actions::Conn {
        db,
        base: composio_base,
        company,
        tool,
    }
    .run(slug, args)
    .await
    .map_err(ToolError::Failed)
}

/// Node `abm/util.ts` `normDomain`: a lower-case bare domain, or "".
pub fn norm_domain(s: &str) -> String {
    let mut d = s.trim().to_lowercase();
    if let Some(i) = d.find("://")
        && i > 0
        && d[..i].bytes().all(|c| c.is_ascii_lowercase())
    {
        d = d[i + 3..].to_owned();
    }
    if let Some(x) = d.strip_prefix("www.") {
        d = x.to_owned();
    }
    if let Some(i) = d.find(['/', '?', '#', ':']) {
        d.truncate(i);
    }
    let ok = match d.rsplit_once('.') {
        Some((head, tld)) => {
            !head.is_empty()
                && head
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'.' || c == b'-')
                && tld.len() >= 2
                && tld.bytes().all(|c| c.is_ascii_lowercase())
        }
        None => false,
    };
    if ok { d } else { String::new() }
}

#[cfg(test)]
mod ip_net_tests {
    use super::ip_net;
    #[test]
    fn ipv6_by_its_64() {
        assert_eq!(ip_net("1.2.3.4"), "1.2.3.4");
        assert_eq!(ip_net("::ffff:1.2.3.4"), "1.2.3.4");
        assert_eq!(ip_net("2001:0db8:0000:0042::1"), "2001:db8:0:42::/64");
        assert_eq!(ip_net("[2001:db8::1%eth0]"), "2001:db8:0:0::/64");
        assert_eq!(ip_net("64:ff9b::1.2.3.4"), "64:ff9b:0:0::/64");
        assert_eq!(ip_net("not-an-ip:x"), "not-an-ip:x");
    }
}
