//! Byte formats from the frozen OSS reference. All randomness and clocks are supplied by callers.
//!
//! Security-value audit (paths relative to `.oss-ref/`):
//! - `pipeline/abm/util.ts:22-36`: SHA-256 key derivation, JSON AES-GCM seals,
//!   SHA-256 and short hashes. Used by LinkedIn (`abm/linkedin/connection.ts:50-53`),
//!   Google Ads (`connections/google-ads.ts:47-51`), provider secrets and own keys.
//! - `pipeline/imports/x-bookmarks.ts:28-45`: X JSON seals; state (24 bytes),
//!   verifier (48 bytes), S256 challenge; cookie is plain `state.verifier`.
//! - `pipeline/ads/keys.ts:15-29`, `pipeline/meta/publish.ts:19-34`: raw-string
//!   AES-GCM seals, key input `gen-keys:` / `meta-keys:` plus configured secret.
//! - `pipeline/connections/linkedin-people.ts:22,71-72`: 32-byte base64url invite,
//!   SHA-256 hex stored; separate 8-byte hex id.
//! - `pipeline/outbound/apikeys.ts:6,14-18`: `gtm_` + 24-byte base64url, first ten
//!   characters stored as prefix, full token SHA-256 hex stored in `api_keys.hash`.
//! - `pipeline/access.ts:22-23,123-133`: 24-byte base64url invites, SHA-256 hex.
//! - `lib/access.ts:57-64`: legacy 16-byte hex invite and SHA-256 hex.
//! - `pipeline/agent-access/oauth.ts:21-22,56,82-101,145-156`: `gtmc_` client ids
//!   (12 bytes), `gtmk_` codes / `gtmo_` access / `gtmr_` refresh (32 bytes),
//!   SHA-256 hex stored; S256 at line 91; MCP also accepts workspace API keys.
//! - `cli/gtme.ts:39-41`: PKCE verifier (32 bytes), state (16 bytes).
//! - `pipeline/outbound/shared.ts:14-15,71`: SHA-256 hex first 32 characters of
//!   `salt|workspace|broad-market|part`; empty salt defaults to `gtme-shared-v1`.
//! - `pipeline/abm/tag.ts:20-29,132,163-166`: tag secret fallback, daily IP HMAC,
//!   signed account token HMAC (first 16 base64url characters).
//! - `pipeline/abm-lp/site.ts:16-30`: base64url body + truncated HMAC page edit
//!   token, expires strictly after supplied milliseconds (two hours).
//! - `pipeline/abm-lp/proof.ts:194-195`: ebook/asset reader path HMAC.
//! - `pipeline/abm/providers/index.ts:45-51`: 24-byte webhook token, SHA-256 hex.
//! - `pipeline/outbound/table-io.ts:17`, `tabletools.ts:154`: plain `tk_` / `sh_`
//!   18-byte tokens; `outbound/sender/index.ts:54`, `abm-flow/mail.ts:93`: plain
//!   18-byte webhook tokens. These are stored raw, not hashed.
//! - `pipeline/files.ts:40-46`: AWS SigV4 query signatures via aws4fetch,
//!   hour-rounded UTC signing time and 7200 second expiry.
//! - `pipeline/abm-lp/edge.ts:27-30`, `cloudflare/pages/src/index.ts:24-26`:
//!   SHA-256 truncated edge token/file names.
//!
//! No separate operator-key generator/hash exists in this OSS snapshot (searched
//! operator/OPERATOR_KEY/builder/key references); operator tool access is a scope
//! concern, not an additional cryptographic format.
//!
//! Content hash functions below take the exact Node `JSON.stringify` text where
//! indicated: preserve property insertion order, JS number formatting and omission
//! of undefined fields. They deliberately do not substitute Rust serialization.
//! Incoming supplier webhook signatures remain with their feature ports.
//! `pipeline/migrate.ts:33` migration checksums use `hash_token` on exact SQL.
//! In-memory-only segment deduplication (`outbound/segments.ts:44`) is excluded.

use aes_gcm::{Aes256Gcm, KeyInit, Nonce, aead::Aead};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// Lowercase SHA-256 hex of the exact UTF-8 bytes; no trimming or salt.
pub fn hash_token(value: &str) -> String {
    file_hash(value.as_bytes())
}

/// Hex encoding for legacy invites and opaque ids.
pub fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    bytes
        .iter()
        .flat_map(|b| {
            [
                char::from(DIGITS[(b >> 4) as usize]),
                char::from(DIGITS[(b & 15) as usize]),
            ]
        })
        .collect()
}

/// Format caller-supplied entropy exactly as Node's Buffer base64url encoding.
pub fn token(prefix: &str, entropy: &[u8]) -> String {
    format!("{prefix}{}", URL_SAFE_NO_PAD.encode(entropy))
}

/// Workspace token, displayed prefix, and database hash. The raw token is shown once.
pub fn workspace_key(entropy: &[u8; 24]) -> (String, String, String) {
    let raw = token("gtm_", entropy);
    let prefix = raw[..10].to_owned();
    let hash = hash_token(&raw);
    (raw, prefix, hash)
}

pub fn pkce_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

pub fn shared_who(salt: Option<&str>, workspace: &str, market: &str, part: &str) -> String {
    let salt = salt.filter(|s| !s.is_empty()).unwrap_or("gtme-shared-v1");
    hash_token(&format!("{salt}|{workspace}|{market}|{part}"))[..32].to_owned()
}

/// Node counts JS UTF-16 units for the minimum secret length.
pub fn tag_secret(configured: Option<&str>, database_url: Option<&str>) -> String {
    match configured.filter(|s| s.encode_utf16().count() >= 16) {
        Some(s) => s.to_owned(),
        None => hash_token(&format!("abm-tag:{}", database_url.unwrap_or("dev"))),
    }
}

fn signature(secret: &str, body: &str, length: usize) -> String {
    URL_SAFE_NO_PAD.encode(hmac_bytes(secret.as_bytes(), body))[..length].to_owned()
}

pub fn ip_hash(secret: &str, ip: &str, company: &str, day: &str) -> String {
    signature(secret, &format!("{day}|{company}|{ip}"), 22)
}

pub fn account_token(secret: &str, company: &str, id: &str) -> String {
    format!(
        "{id}.{}",
        signature(secret, &format!("tok|{company}|{id}"), 16)
    )
}

pub fn reader_path(secret: &str, publication: &str, edition: &str) -> String {
    format!(
        "/a/{publication}/{edition}?t={}",
        signature(secret, &format!("ebook|{publication}|{edition}"), 16)
    )
}

pub fn edit_token(secret: &str, company: &str, page: &str, now_ms: i64) -> String {
    let body = format!("{company}.{page}.{}", now_ms.div_euclid(1000) + 7200);
    format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(body.as_bytes()),
        signature(secret, &format!("lp-edit|{body}"), 22)
    )
}

pub fn read_edit_token(secret: &str, value: &str, now_ms: i64) -> Option<(String, String)> {
    let mut parts = value.split('.');
    let body = String::from_utf8(URL_SAFE_NO_PAD.decode(parts.next()?).ok()?).ok()?;
    let received = parts.next()?;
    let expected = signature(secret, &format!("lp-edit|{body}"), 22);
    if !bool::from(expected.as_bytes().ct_eq(received.as_bytes())) {
        return None;
    }
    let mut fields = body.split('.');
    let company = fields.next()?;
    let page = fields.next()?;
    let expiry: f64 = fields.next()?.trim().parse().ok()?;
    if company.is_empty() || page.is_empty() || expiry * 1000.0 <= now_ms as f64 || expiry.is_nan()
    {
        return None;
    }
    Some((company.to_owned(), page.to_owned()))
}

/// ABM AES key material: ABM_SECRET_KEY uses JS truthiness, fallback credentials
/// use nullish semantics (an explicitly empty credential stays empty).
pub fn abm_key_material(
    explicit: Option<&str>,
    service_role: Option<&str>,
    database_url: Option<&str>,
) -> [u8; 32] {
    let input = explicit
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            format!(
                "abm-secrets:{}",
                service_role.or(database_url).unwrap_or("dev")
            )
        });
    Sha256::digest(input.as_bytes()).into()
}

/// X tokens fall back to the literal JS string `undefined` if the client secret is absent.
pub fn x_key_material(explicit: Option<&str>, client_secret: Option<&str>) -> [u8; 32] {
    let input = explicit
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("x-tokens:{}", client_secret.unwrap_or("undefined")));
    Sha256::digest(input.as_bytes()).into()
}

pub fn provider_key_material(
    meta: bool,
    gen_secret: Option<&str>,
    x_secret: Option<&str>,
) -> Result<[u8; 32], &'static str> {
    let secret = gen_secret
        .filter(|s| !s.is_empty())
        .or(x_secret.filter(|s| !s.is_empty()))
        .ok_or("Key storage isn't set up yet")?;
    let prefix = if meta { "meta-keys" } else { "gen-keys" };
    Ok(Sha256::digest(format!("{prefix}:{secret}").as_bytes()).into())
}

/// Verify shape and company signature without consulting the revocation table.
pub fn signed_token_id<'a>(secret: &str, company: &str, value: &'a str) -> Option<&'a str> {
    let (id, sig) = value.split_once('.')?;
    let valid = |s: &str| {
        (6..=40).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    };
    if !valid(id) || !valid(sig) {
        return None;
    }
    let expected = signature(secret, &format!("tok|{company}|{id}"), 16);
    bool::from(expected.as_bytes().ct_eq(sig.as_bytes())).then_some(id)
}

/// `pipeline/abm/util.ts:23-27`, `imports/x-bookmarks.ts:29-33`,
/// `ads/keys.ts:21-25`, `meta/publish.ts:24-28`: shared AES-256-GCM wire format.
/// Pass JSON.stringify UTF-8 for ABM/X, raw UTF-8 for ads/Meta. Never reuse an IV.
pub fn seal(key: &[u8; 32], iv: &[u8; 12], plaintext: &[u8]) -> Result<String, aes_gcm::Error> {
    let cipher = Aes256Gcm::new(key.into());
    let encrypted = cipher.encrypt(Nonce::from_slice(iv), plaintext)?;
    let (body, tag) = encrypted.split_at(encrypted.len() - 16);
    Ok(format!(
        "{}.{}.{}",
        URL_SAFE_NO_PAD.encode(iv),
        URL_SAFE_NO_PAD.encode(tag),
        URL_SAFE_NO_PAD.encode(body)
    ))
}

/// `pipeline/abm/util.ts:29-34`, `imports/x-bookmarks.ts:35-39`,
/// `ads/keys.ts:27-31`, `meta/publish.ts:30-34`: authenticate before returning bytes.
/// JSON parsing and feature-specific null/error handling belong to the caller.
pub fn open(key: &[u8; 32], value: &str) -> Option<Vec<u8>> {
    let mut parts = value.split('.');
    let decode = |s: &str| {
        base64::engine::general_purpose::GeneralPurpose::new(
            &base64::alphabet::URL_SAFE,
            base64::engine::general_purpose::GeneralPurposeConfig::new()
                .with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent),
        )
        .decode(s)
        .ok()
    };
    let iv = decode(parts.next()?)?;
    let tag = decode(parts.next()?)?;
    let mut body = decode(parts.next()?)?;
    if iv.len() != 12 || tag.len() != 16 {
        return None;
    }
    body.extend(tag);
    Aes256Gcm::new(key.into())
        .decrypt(Nonce::from_slice(&iv), body.as_slice())
        .ok()
}

fn hmac_bytes(key: &[u8], data: &str) -> Vec<u8> {
    let Ok(mut mac) = <Hmac<Sha256> as Mac>::new_from_slice(key) else {
        unreachable!("HMAC accepts every key length")
    };
    mac.update(data.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

fn uri_component(value: &str, rfc3986: bool) -> String {
    let mut out = String::new();
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) || (!rfc3986 && b"!'()*".contains(&b))
        {
            out.push(char::from(b));
        } else {
            const DIGITS: &[u8] = b"0123456789ABCDEF";
            out.push('%');
            out.push(char::from(DIGITS[(b >> 4) as usize]));
            out.push(char::from(DIGITS[(b & 15) as usize]));
        }
    }
    out
}

/// `pipeline/files.ts:14,40-46`: offline R2 GET presign, hour-rounded UTC,
/// region `auto`, service `s3`, 7200-second expiry. Credentials are caller supplied.
pub fn asset_signed_url(
    account: &str,
    bucket: &str,
    object: &str,
    access_key: &str,
    secret: &str,
    now_ms: i64,
) -> Option<String> {
    let time = chrono::DateTime::from_timestamp_millis(now_ms.div_euclid(3_600_000) * 3_600_000)?;
    let datetime = time.format("%Y%m%dT%H%M%SZ").to_string();
    let date = &datetime[..8];
    let scope = format!("{date}/auto/s3/aws4_request");
    let host = format!("{account}.r2.cloudflarestorage.com");
    let path = format!(
        "/{bucket}/{}",
        object
            .split('/')
            .map(|p| uri_component(p, false))
            .collect::<Vec<_>>()
            .join("/")
    );
    let mut url = url::Url::parse(&format!("https://{host}{path}")).ok()?;
    let query = [
        ("X-Amz-Expires", "7200".to_owned()),
        ("X-Amz-Date", datetime.clone()),
        ("X-Amz-Algorithm", "AWS4-HMAC-SHA256".to_owned()),
        ("X-Amz-Credential", format!("{access_key}/{scope}")),
        ("X-Amz-SignedHeaders", "host".to_owned()),
    ];
    let mut canonical_query = query
        .iter()
        .map(|(k, v)| format!("{}={}", uri_component(k, true), uri_component(v, true)))
        .collect::<Vec<_>>();
    canonical_query.sort();
    // aws4fetch decodes the S3 path, then encodes it once using RFC3986.
    let decoded = percent_decode_path(url.path())?;
    let canonical_path = uri_component(&decoded, true).replace("%2F", "/");
    let request = format!(
        "GET\n{canonical_path}\n{}\nhost:{host}\n\nhost\nUNSIGNED-PAYLOAD",
        canonical_query.join("&")
    );
    let to_sign = format!(
        "AWS4-HMAC-SHA256\n{datetime}\n{scope}\n{}",
        hash_token(&request)
    );
    let mut key = hmac_bytes(format!("AWS4{secret}").as_bytes(), date);
    for part in ["auto", "s3", "aws4_request"] {
        key = hmac_bytes(&key, part);
    }
    let sig = hex(&hmac_bytes(&key, &to_sign));
    url.query_pairs_mut()
        .extend_pairs(query)
        .append_pair("X-Amz-Signature", &sig);
    Some(url.into())
}

fn percent_decode_path(path: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut chars = path.bytes();
    while let Some(b) = chars.next() {
        if b == b'%' {
            let a = char::from(chars.next()?).to_digit(16)?;
            let b = char::from(chars.next()?).to_digit(16)?;
            bytes.push((a * 16 + b) as u8);
        } else {
            bytes.push(if b == b'+' { b' ' } else { b });
        }
    }
    String::from_utf8(bytes).ok()
}

/// `pipeline/wh/store.ts:13`: exact JSON.stringify bytes, stored in wh.raw.hash.
pub fn warehouse_hash(json: &str) -> String {
    hex(&sha1::Sha1::digest(json.as_bytes()))
}
/// `pipeline/wh/store.ts:11-12`: JSON of sorted top-level dims, omitting null,
/// undefined and empty strings (nested values untouched); empty object maps to empty key.
pub fn dimensions_key(stable_json: &str) -> String {
    if stable_json == "{}" {
        String::new()
    } else {
        warehouse_hash(stable_json)[..20].to_owned()
    }
}
/// `pipeline/engine/cache.ts:4-12`: recursively sort object keys, retain arrays,
/// trim/lowercase strings, then JSON.stringify before calling this byte boundary.
pub fn provider_cache_key(operation: &str, stable_json: &str) -> String {
    hash_token(&format!("{operation}|{stable_json}"))
}
/// `pipeline/abm/linkedin/campaigns.ts:69`, `abm-flow/linkedin.ts:36`:
/// exact JSON.stringify targeting/creative object; also abm/util.ts:37 shortHash.
pub fn short_hash(text: &str) -> String {
    hash_token(text)[..16].to_owned()
}
/// `pipeline/abm-lp/snapshot.ts:81`: JSON.stringify snapshot body.
pub fn snapshot_stamp(json: &str) -> String {
    pkce_challenge(json)[..16].to_owned()
}
/// `pipeline/abm-lp/proof.ts:223,236`: JSON.stringify edition payload, or edition
/// stamps joined by `.` in Object.values order, respectively.
pub fn ebook_stamp(text: &str) -> String {
    pkce_challenge(text)[..12].to_owned()
}
/// `pipeline/abm-lp/share.ts:16,64`: exact JSON.stringify([LOOK, input]), LOOK=2.
pub fn share_hash(versioned_json: &str) -> String {
    hash_token(versioned_json)[..20].to_owned()
}
/// `pipeline/abm-lp/make.ts:34`: JSON.stringify([status, steps, message]).
pub fn job_revision(json: &str) -> String {
    URL_SAFE_NO_PAD.encode(sha1::Sha1::digest(json.as_bytes()))[..10].to_owned()
}
/// `pipeline/abm-lp/edge.ts:27`, `cloudflare/pages/src/index.ts:24-26`.
pub fn edge_token_key(text: &str) -> String {
    hash_token(text)[..40].to_owned()
}
/// `pipeline/abm-lp/edge.ts:29-30`: use prefix `v` for version, `h` for held file.
pub fn edge_file(prefix: char, id: &str) -> String {
    format!("{prefix}{}", &hash_token(id)[..24])
}
/// `pipeline/site/read.ts:20`: persisted page-content hash.
pub fn page_hash(text: &str) -> String {
    hash_token(text)[..32].to_owned()
}
/// `pipeline/competitors/landing.ts:42`, `competitors/market.ts:82`: image bytes.
pub fn file_hash(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}
/// `pipeline/search/keywords.ts:34`: keyword/topic ids and request idempotency.
pub fn keyword_id(text: &str) -> String {
    hash_token(text)[..10].to_owned()
}
/// `pipeline/search/competitor-research.ts:29`, `social/linkedin-research.ts:17`.
pub fn research_id(text: &str) -> String {
    hash_token(text)[..12].to_owned()
}
/// `pipeline/outbound/listplan.ts:50`: persisted plan source id.
pub fn plan_source_id(text: &str) -> String {
    warehouse_hash(text)[..10].to_owned()
}
/// `pipeline/outbound/liststeps.ts:20`: persisted signal/filter id.
pub fn plan_step_id(text: &str) -> String {
    warehouse_hash(text)[..8].to_owned()
}
/// `pipeline/outbound/sender/instantly.ts:70-72`: event_type, timestamp,
/// campaign_id, lead_email ?? email, email_id, step; String(x ?? "") joined by `|`.
pub fn sender_event_key(joined_fields: &str) -> String {
    warehouse_hash(joined_fields)[..24].to_owned()
}
/// `pipeline/meta/capi.ts:9`, `pr/journalists.ts:15`: JS trim + lowercase before SHA-256.
pub fn normalized_contact_hash(text: &str) -> String {
    let whitespace = |c: char| matches!(c, '\u{0009}'..='\u{000d}' | '\u{0020}' | '\u{00a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}');
    hash_token(&text.trim_matches(whitespace).to_lowercase())
}
