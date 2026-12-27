//! ABM landing pages and 1:1 ads (Node `pipeline/abm-lp/*` and `pipeline/abm-ads/ads.ts`). The pure page code
//! (rendering, versions, proof, ebooks, PDF, pictures) is in the `gtm-lp-render` crate; this module is the database,
//! storage, AI and serving side. Pages, versions, ebooks and the rest stay `serde_json::Value` documents with the
//! same JSON keys as Node, so the database rows and the API answers are unchanged.
//!
//! Small reads from other ABM modules (target accounts in the ABM document, the company's brain, the tag's link
//! tokens and secret, the outbound settings) are private queries in `base.rs`, copied one for one from Node.

pub mod ads;
pub mod ads_link;
pub mod base;
pub mod crm;
pub mod csp;
pub mod edge;
pub mod make;
pub mod oneads;
pub mod pages;
pub mod pictures;
pub mod proof;
pub mod recognize;
pub mod refresh;
pub mod results;
pub mod serve;
pub mod share;
pub mod site;
pub mod snapshot;
pub mod stats;
pub mod views;

use serde_json::{Value, json};
use std::sync::Arc;

/// Node `AbmError`: a status and words shown as is, with an optional code (`stale`, `connect_ai`, `busy`…).
#[derive(Debug, Clone, PartialEq)]
pub struct LpError {
    pub status: u16,
    pub message: String,
    pub code: String,
}
impl LpError {
    pub fn new(status: u16, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            code: String::new(),
        }
    }
    pub fn code(status: u16, message: impl Into<String>, code: &str) -> Self {
        Self {
            status,
            message: message.into(),
            code: code.into(),
        }
    }
    /// Anything that isn't a plain-words error (Node: not an `AbmError`): the route answers 503.
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(0, message)
    }
    pub fn is_internal(&self) -> bool {
        self.status == 0
    }
    /// The route's JSON body: `{ error, code? }`.
    pub fn body(&self) -> Value {
        if self.code.is_empty() {
            json!({ "error": self.message })
        } else {
            json!({ "error": self.message, "code": self.code })
        }
    }
}
impl std::fmt::Display for LpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.message.fmt(f)
    }
}
impl From<sqlx::Error> for LpError {
    fn from(e: sqlx::Error) -> Self {
        Self::internal(format!("Database error: {e}"))
    }
}
impl From<gtm_ai::Error> for LpError {
    fn from(e: gtm_ai::Error) -> Self {
        Self::internal(e.message)
    }
}
pub type R<T> = Result<T, LpError>;

/// Settings read from the environment once (Node reads `process.env` on each call; the values don't change).
#[derive(Clone, Debug, Default)]
pub struct LpEnv {
    /// `APP_URL` without its trailing slash (Node `APP_ORIGIN()`).
    pub app_origin: String,
    /// `ABM_TAG_SECRET` (≥ 16 chars), else derived from `DATABASE_URL` (Node `secret()`).
    pub tag_secret: String,
    /// `LP_CNAME_TARGET`.
    pub cname_target: Option<String>,
    /// `LP_EDGE_KEY`: the edge Worker's shared key for form posts.
    pub edge_key: String,
    /// `LP_EDGE` (`cloudflare` puts pages on the edge store).
    pub edge: String,
    /// Cloudflare for SaaS certificates.
    pub cf_token: Option<String>,
    pub cf_zone: Option<String>,
    /// Composio's address, for HubSpot (form fills, Send to CRM).
    pub composio_base: String,
    /// `PROVIDER_MODE=mock`.
    pub mock: bool,
    /// `WRITER=mock`: the stand-in writer (Node `writer() === "mock"`).
    pub writer_mock: bool,
    /// Tests only: publish template pages without clearing their sample words first (Node `useSampleCheck(false)`).
    pub no_sample_check: bool,
}
impl LpEnv {
    pub fn from_env() -> Self {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let tag_secret = match get("ABM_TAG_SECRET") {
            Some(s) if s.chars().count() >= 16 => s,
            _ => {
                use sha2::{Digest, Sha256};
                let db = std::env::var("DATABASE_URL").unwrap_or_else(|_| "dev".into());
                hex::encode(Sha256::digest(format!("abm-tag:{db}").as_bytes()))
            }
        };
        Self {
            app_origin: std::env::var("APP_URL")
                .unwrap_or_else(|_| "http://localhost:3300".into())
                .trim_end_matches('/')
                .to_owned(),
            tag_secret,
            cname_target: get("LP_CNAME_TARGET"),
            edge_key: get("LP_EDGE_KEY").unwrap_or_default(),
            edge: get("LP_EDGE").unwrap_or_default(),
            cf_token: get("CLOUDFLARE_API_TOKEN"),
            cf_zone: get("CLOUDFLARE_ZONE_ID"),
            composio_base: gtm_connections::composio::Client::base_from_env(),
            mock: get("PROVIDER_MODE").as_deref() == Some("mock") && !gtm_providers::app_live(),
            writer_mock: get("WRITER").as_deref() == Some("mock") && !gtm_providers::app_live(),
            no_sample_check: false,
        }
    }
}

/// Everything the landing-page code needs: the database, file storage, the company's AI, paid data, settings.
#[derive(Clone)]
pub struct Lp {
    pub db: sqlx::PgPool,
    pub files: gtm_files::Store,
    /// The app's writer (`AI_API_KEY` + `AI_MODEL`); `None` when it isn't set up.
    pub ai: Option<Arc<gtm_ai::Client>>,
    /// Paid data (page structure from a link, visitor company look-ups); `None` in mock mode.
    pub providers: Option<Arc<gtm_providers::Providers>>,
    pub env: Arc<LpEnv>,
    /// In-process state shared by every clone: snapshot cache, view buffer, job wake-ups (see `serve`).
    pub mem: Arc<serve::Memory>,
    /// Outside calls tests replace (the site fetch, DNS, the edge store, pictures).
    pub hooks: Arc<Hooks>,
}

pub type BoxFut<T> = std::pin::Pin<Box<dyn std::future::Future<Output = T> + Send>>;
/// GET a URL as text: None when it couldn't be opened, Some("") when it answered with an error status.
pub type FetchFn = Arc<dyn Fn(String) -> BoxFut<Option<String>> + Send + Sync>;
/// A host's CNAME records; Err when there are none.
pub type CnameFn = Arc<dyn Fn(String) -> BoxFut<Result<Vec<String>, ()>> + Send + Sync>;
/// GET a URL as bytes (logos, pictures): None on any failure.
pub type BytesFn = Arc<dyn Fn(String) -> BoxFut<Option<Vec<u8>>> + Send + Sync>;
#[derive(Default)]
pub struct Hooks {
    pub fetch: Option<FetchFn>,
    pub cname: Option<CnameFn>,
    pub bytes: Option<BytesFn>,
}

/// GET a page as text (Node `safeFetch(url, …, { httpsOnly: true, maxBytes: 100_000 })`): https only on 443, the host
/// resolved and every address checked (no loopback, private, link-local, CGNAT, ULA, mapped, metadata), the socket
/// pinned to the checked addresses, redirects followed by hand with the same check, the body cut at 100 KB. None when
/// the address is refused or unreachable; "" on a non-2xx answer.
pub async fn fetch_text(lp: &Lp, url: &str) -> Option<String> {
    if let Some(f) = &lp.hooks.fetch {
        return f(url.to_owned()).await;
    }
    let r = safe_fetch(url, true, "Mozilla/5.0 (compatible; PageCheck/1.0)", None)
        .await
        .ok()?;
    if !r.status().is_success() {
        return Some(String::new());
    }
    Some(String::from_utf8_lossy(&read_capped(r, 100_000).await).into_owned())
}
/// Why a safe fetch didn't answer.
#[derive(Debug, PartialEq, Eq)]
pub enum FetchErr {
    /// The address is inside (or not http/https on 80/443): never fetched.
    Blocked,
    /// No answer.
    Failed,
}
/// Node `safeFetch`: http(s) on 80/443 (https only when asked), the hostname resolved and every address checked, the
/// socket pinned to those addresses (no DNS rebinding), redirects followed by hand (5 at most) with the same checks.
pub async fn safe_fetch(
    url: &str,
    https_only: bool,
    ua: &str,
    accept: Option<&str>,
) -> Result<reqwest::Response, FetchErr> {
    let mut url = reqwest::Url::parse(url).map_err(|_| FetchErr::Blocked)?;
    for _ in 0..6 {
        let r = safe_get(&url, https_only, ua, accept).await?;
        if r.status().is_redirection()
            && let Some(to) = r
                .headers()
                .get(reqwest::header::LOCATION)
                .and_then(|v| v.to_str().ok())
        {
            url = url.join(to).map_err(|_| FetchErr::Failed)?;
            continue;
        }
        return Ok(r);
    }
    Err(FetchErr::Failed)
}
/// An address no outside fetch may reach.
pub fn blocked_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v) => {
            let o = v.octets();
            v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_unspecified()
                || v.is_broadcast()
                || v.is_multicast()
                || v.is_documentation()
                || o[0] == 0
                || o[0] >= 240
                || (o[0] == 100 && (64..=127).contains(&o[1]))
                || (o[0] == 192 && o[1] == 0 && o[2] == 0)
                || (o[0] == 192 && o[1] == 88 && o[2] == 99)
                || (o[0] == 198 && (18..=19).contains(&o[1]))
        }
        std::net::IpAddr::V6(v) => {
            let g = v.segments();
            v.to_ipv4_mapped().is_some_and(|v| blocked_ip(v.into()))
                || v.is_loopback()
                || v.is_unspecified()
                || v.is_unique_local()
                || v.is_unicast_link_local()
                || v.is_multicast()
                || g[..6] == [0; 6]
                || (g[0] == 0x64 && g[1] == 0xff9b)
                || (g[0] == 0x100 && g[1..4] == [0; 3])
                || (g[0] == 0x2001 && (g[1] == 0 || g[1] == 0xdb8))
                || g[0] == 0x2002
                || (g[0] & 0xffc0) == 0xfec0
        }
    }
}
async fn safe_get(
    url: &reqwest::Url,
    https_only: bool,
    ua: &str,
    accept: Option<&str>,
) -> Result<reqwest::Response, FetchErr> {
    let ok_scheme = url.scheme() == "https" || (!https_only && url.scheme() == "http");
    if !ok_scheme || url.port().is_some_and(|p| p != 443 && p != 80) {
        return Err(FetchErr::Blocked);
    }
    let host = url
        .host_str()
        .unwrap_or_default()
        .trim_matches(['[', ']'])
        .trim_end_matches('.')
        .to_lowercase();
    if host.is_empty()
        || host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".internal")
        || host == "metadata.google.internal"
    {
        return Err(FetchErr::Blocked);
    }
    let port = url.port_or_known_default().unwrap_or(443);
    let addrs: Vec<std::net::SocketAddr> = tokio::time::timeout(
        std::time::Duration::from_secs(8),
        tokio::net::lookup_host((host.as_str(), port)),
    )
    .await
    .map_err(|_| FetchErr::Blocked)?
    .map_err(|_| FetchErr::Blocked)?
    .collect();
    if addrs.is_empty() || addrs.iter().any(|a| blocked_ip(a.ip())) {
        return Err(FetchErr::Blocked);
    }
    let c = gtm_providers::http_builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(8))
        .user_agent(ua)
        .resolve_to_addrs(&host, &addrs)
        .build()
        .map_err(|_| FetchErr::Failed)?;
    let mut req = c.get(url.clone());
    if let Some(a) = accept {
        req = req.header("accept", a);
    }
    req.send().await.map_err(|_| FetchErr::Failed)
}
/// The body, cut at `max` bytes.
pub async fn read_capped(mut r: reqwest::Response, max: usize) -> Vec<u8> {
    let mut buf: Vec<u8> = vec![];
    while let Ok(Some(chunk)) = r.chunk().await {
        buf.extend_from_slice(&chunk);
        if buf.len() >= max {
            buf.truncate(max);
            break;
        }
    }
    buf
}
#[cfg(test)]
mod fetch_tests {
    #[tokio::test]
    async fn refuses_inside_addresses() {
        for ip in [
            "127.0.0.1",
            "10.1.2.3",
            "169.254.169.254",
            "100.64.0.1",
            "::1",
            "fdaa::1",
            "::ffff:10.0.0.1",
            "0.0.0.0",
        ] {
            assert!(super::blocked_ip(ip.parse().expect("ip")), "{ip}");
        }
        for ip in ["8.8.8.8", "2606:4700::1111"] {
            assert!(!super::blocked_ip(ip.parse().expect("ip")), "{ip}");
        }
        for u in [
            "http://example.com/",
            "https://localhost/",
            "https://127.0.0.1/",
            "https://[::1]/",
            "https://a.internal/",
            "https://example.com:8443/",
        ] {
            assert_eq!(
                super::safe_fetch(u, true, "t", None).await.err(),
                Some(super::FetchErr::Blocked),
                "{u}"
            );
        }
    }
}
/// GET bytes (a logo, a picture), at most `max` bytes; None on any failure. Never called in mock mode.
pub async fn fetch_bytes(lp: &Lp, url: &str, max: usize) -> Option<Vec<u8>> {
    if let Some(f) = &lp.hooks.bytes {
        return f(url.to_owned()).await;
    }
    if lp.env.mock || !url.starts_with("https://") {
        return None;
    }
    let r = safe_fetch(url, true, gtm_lp_render::bot_ua::BOT_USER_AGENT, None)
        .await
        .ok()?;
    if !r.status().is_success() {
        return None;
    }
    let b = read_capped(r, max).await;
    (!b.is_empty() && b.len() < max).then_some(b)
}
/// A host's CNAME records, asked of the system's DNS server over UDP (Node `dns.resolveCname`).
#[allow(clippy::result_unit_err)]
pub async fn resolve_cname(lp: &Lp, host: &str) -> Result<Vec<String>, ()> {
    if let Some(f) = &lp.hooks.cname {
        return f(host.to_owned()).await;
    }
    dns::cname(host).await
}
mod dns {
    /// The first `nameserver` in /etc/resolv.conf.
    fn server() -> String {
        std::fs::read_to_string("/etc/resolv.conf")
            .ok()
            .and_then(|s| {
                s.lines()
                    .filter_map(|l| l.trim().strip_prefix("nameserver"))
                    .map(|x| x.trim().to_owned())
                    .find(|x| x.parse::<std::net::IpAddr>().is_ok())
            })
            .unwrap_or_else(|| "127.0.0.1".into())
    }
    fn name(buf: &[u8], mut i: usize, out: &mut Vec<String>, depth: u8) -> Option<usize> {
        loop {
            let n = *buf.get(i)? as usize;
            if n == 0 {
                return Some(i + 1);
            }
            if n & 0xc0 == 0xc0 {
                let p = ((n & 0x3f) << 8) | *buf.get(i + 1)? as usize;
                if depth > 8 {
                    return None;
                }
                name(buf, p, out, depth + 1)?;
                return Some(i + 2);
            }
            out.push(String::from_utf8_lossy(buf.get(i + 1..i + 1 + n)?).into_owned());
            i += 1 + n;
        }
    }
    pub async fn cname(host: &str) -> Result<Vec<String>, ()> {
        let mut q = vec![0x12, 0x34, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        for l in host.trim_end_matches('.').split('.') {
            if l.is_empty() || l.len() > 63 {
                return Err(());
            }
            q.push(l.len() as u8);
            q.extend_from_slice(l.as_bytes());
        }
        q.extend_from_slice(&[0, 0, 5, 0, 1]);
        let sock = tokio::net::UdpSocket::bind("0.0.0.0:0")
            .await
            .map_err(|_| ())?;
        sock.connect(format!("{}:53", server()))
            .await
            .map_err(|_| ())?;
        sock.send(&q).await.map_err(|_| ())?;
        let mut buf = vec![0u8; 1500];
        let n = tokio::time::timeout(std::time::Duration::from_secs(5), sock.recv(&mut buf))
            .await
            .map_err(|_| ())?
            .map_err(|_| ())?;
        let buf = &buf[..n];
        if buf.len() < 12 || buf[3] & 0x0f != 0 {
            return Err(());
        }
        let an = u16::from_be_bytes([buf[6], buf[7]]) as usize;
        let mut skip = vec![];
        let mut i = name(buf, 12, &mut skip, 0).ok_or(())? + 4;
        let mut out = vec![];
        for _ in 0..an {
            let mut nm = vec![];
            i = name(buf, i, &mut nm, 0).ok_or(())?;
            let t = u16::from_be_bytes([*buf.get(i).ok_or(())?, *buf.get(i + 1).ok_or(())?]);
            let len = u16::from_be_bytes([*buf.get(i + 8).ok_or(())?, *buf.get(i + 9).ok_or(())?])
                as usize;
            let data = i + 10;
            if t == 5 {
                let mut c = vec![];
                name(buf, data, &mut c, 0).ok_or(())?;
                out.push(c.join("."));
            }
            i = data + len;
        }
        if out.is_empty() { Err(()) } else { Ok(out) }
    }
}
impl Lp {
    pub fn from_env(db: sqlx::PgPool) -> Self {
        let env = LpEnv::from_env();
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let providers = if env.mock {
            None
        } else {
            gtm_providers::Providers::new(
                gtm_providers::Mode::Live,
                get("TREG_BASE_URL").unwrap_or_else(|| "https://treg.to".into()),
                get("TREG_TOKEN"),
                Default::default(),
            )
            .ok()
            .map(Arc::new)
        };
        let ai = gtm_ai::Client::new(gtm_ai::Config::from_lookup(|k: &str| std::env::var(k).ok()))
            .ok()
            .map(Arc::new);
        Self {
            db,
            files: gtm_files::Store::from_env(),
            ai,
            providers,
            env: Arc::new(env),
            mem: Arc::new(serve::Memory::default()),
            hooks: Arc::new(Hooks::default()),
        }
    }
    pub fn origin(&self) -> &str {
        &self.env.app_origin
    }

    /// Node `writeOrExtract` on the app's writer: the stand-in under `WRITER=mock`, else the configured AI;
    /// no AI set up → a `WriterNotConnected` error (`not_connected`).
    pub async fn write(
        &self,
        prompt: &str,
        schema: &Value,
        ctx: &Value,
    ) -> Result<Value, gtm_ai::Error> {
        if self.env.writer_mock {
            return Ok(gtm_ai::writer::mock_write(ctx));
        }
        let ai = self.ai.as_ref().filter(|a| a.config.configured());
        let Some(ai) = ai else {
            return Err(not_connected());
        };
        ai.write_or_extract(prompt, Some(schema), ctx).await
    }
    /// Is writing possible without an error from the writer? (Node: `writer() !== "mock" || writerConnected()`.)
    pub async fn writer_ready(&self, company: &str) -> bool {
        !self.env.writer_mock || base::writer_connected(&self.db, company).await
    }
}

/// Node `WriterNotConnected` (`AiNotConfigured`).
pub fn not_connected() -> gtm_ai::Error {
    let mut e = gtm_ai::Error::new(gtm_ai::NOT_CONFIGURED);
    e.not_connected = true;
    e
}

/// Now as Node's `new Date().toISOString()`.
pub fn iso_now() -> String {
    chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}
/// A timestamp column as Node's `new Date(x).toISOString()`.
pub fn iso(t: chrono::DateTime<chrono::Utc>) -> String {
    t.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string()
}
