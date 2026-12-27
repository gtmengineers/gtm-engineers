//! The app's `pipeline/net/safe-fetch.ts`: fetch an address a person named, never anything private. Every hop
//! (redirects included) is checked: http(s) only, no login details, ports 80/443 (plus any the caller allows), no
//! internal names, and every address the name resolves to must be public; the connection is pinned to the checked
//! address, so a second DNS answer can't point it elsewhere. A failed lookup refuses (fails closed).
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

/// A refused address, in the words the person sees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blocked(pub String);
impl Blocked {
    fn default_msg() -> Self {
        Blocked("That address isn't reachable from here".into())
    }
}
impl std::fmt::Display for Blocked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// True for any address we must never connect to.
pub fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(a) => blocked4(a),
        IpAddr::V6(a) => blocked6(a),
    }
}
fn in4(a: Ipv4Addr, net: [u8; 4], bits: u32) -> bool {
    let m = if bits == 0 {
        0
    } else {
        u32::MAX << (32 - bits)
    };
    (u32::from(a) & m) == (u32::from(Ipv4Addr::from(net)) & m)
}
fn blocked4(a: Ipv4Addr) -> bool {
    const B: &[([u8; 4], u32)] = &[
        ([0, 0, 0, 0], 8),
        ([10, 0, 0, 0], 8),
        ([100, 64, 0, 0], 10),
        ([127, 0, 0, 0], 8),
        ([169, 254, 0, 0], 16),
        ([172, 16, 0, 0], 12),
        ([192, 0, 0, 0], 24),
        ([192, 0, 2, 0], 24),
        ([192, 88, 99, 0], 24),
        ([192, 168, 0, 0], 16),
        ([198, 18, 0, 0], 15),
        ([198, 51, 100, 0], 24),
        ([203, 0, 113, 0], 24),
        ([224, 0, 0, 0], 4),
        ([240, 0, 0, 0], 4),
    ];
    B.iter().any(|(n, b)| in4(a, *n, *b))
}
fn in6(a: Ipv6Addr, net: Ipv6Addr, bits: u32) -> bool {
    let m = if bits == 0 {
        0
    } else {
        u128::MAX << (128 - bits)
    };
    (u128::from(a) & m) == (u128::from(net) & m)
}
fn blocked6(a: Ipv6Addr) -> bool {
    const B: &[([u16; 8], u32)] = &[
        ([0, 0, 0, 0, 0, 0, 0, 0], 96), // unspecified, loopback ::1, IPv4-compatible
        ([0, 0, 0, 0, 0, 0xffff, 0, 0], 96), // IPv4-mapped
        ([0x64, 0xff9b, 0, 0, 0, 0, 0, 0], 96), // NAT64
        ([0x64, 0xff9b, 1, 0, 0, 0, 0, 0], 48), // NAT64 local
        ([0x100, 0, 0, 0, 0, 0, 0, 0], 64), // discard
        ([0x2001, 0, 0, 0, 0, 0, 0, 0], 32), // Teredo
        ([0x2001, 0xdb8, 0, 0, 0, 0, 0, 0], 32), // documentation
        ([0x2002, 0, 0, 0, 0, 0, 0, 0], 16), // 6to4
        ([0xfc00, 0, 0, 0, 0, 0, 0, 0], 7), // ULA, incl. Fly's fdaa::
        ([0xfe80, 0, 0, 0, 0, 0, 0, 0], 10), // link-local
        ([0xfec0, 0, 0, 0, 0, 0, 0, 0], 10), // site-local
        ([0xff00, 0, 0, 0, 0, 0, 0, 0], 8), // multicast
    ];
    B.iter().any(|(n, b)| {
        in6(
            a,
            Ipv6Addr::new(n[0], n[1], n[2], n[3], n[4], n[5], n[6], n[7]),
            *b,
        )
    })
}

/// A stand-in DNS: name → addresses.
pub type TestDns = std::sync::Arc<dyn Fn(&str) -> Vec<IpAddr> + Send + Sync>;
/// Where a checked address really connects.
pub type TestDial = std::sync::Arc<dyn Fn(SocketAddr) -> SocketAddr + Send + Sync>;
static TEST_DNS: std::sync::LazyLock<std::sync::RwLock<Option<TestDns>>> =
    std::sync::LazyLock::new(Default::default);
static TEST_DIAL: std::sync::LazyLock<std::sync::RwLock<Option<TestDial>>> =
    std::sync::LazyLock::new(Default::default);
/// Tests only: names resolve through `dns`, and a checked (public) address connects where `dial` says (to reach a
/// local test server behind a "public" address). None restores the real ones.
pub fn set_test_net(dns: Option<TestDns>, dial: Option<TestDial>) {
    if let Ok(mut d) = TEST_DNS.write() {
        *d = dns;
    }
    if let Ok(mut d) = TEST_DIAL.write() {
        *d = dial;
    }
}

/// Names that are never on the public internet (the app's BLOCKED_NAME).
fn blocked_name(host: &str) -> bool {
    const NAMES: &[&str] = &[
        "localhost",
        "internal",
        "local",
        "localdomain",
        "intranet",
        "lan",
        "home",
        "corp",
        "arpa",
    ];
    NAMES
        .iter()
        .any(|n| host == *n || host.strip_suffix(n).is_some_and(|rest| rest.ends_with('.')))
}

/// Check one URL: scheme, port (80/443 or one of `allow_ports`), name, and every address it resolves to. The URL,
/// its host, and the address to pin the connection to.
pub async fn vet(
    raw: &str,
    allow_ports: &[u16],
) -> Result<(reqwest::Url, String, SocketAddr), Blocked> {
    let u = reqwest::Url::parse(raw).map_err(|_| Blocked("That isn't a link".into()))?;
    if u.scheme() != "https" && u.scheme() != "http" {
        return Err(Blocked("Use an http or https address".into()));
    }
    if !u.username().is_empty() || u.password().is_some() {
        return Err(Blocked("Leave out any login details".into()));
    }
    if let Some(p) = u.port()
        && p != 80
        && p != 443
        && !allow_ports.contains(&p)
    {
        return Err(Blocked("Use the site's normal address".into()));
    }
    let port = u.port_or_known_default().unwrap_or(443);
    let host = u
        .host_str()
        .unwrap_or("")
        .to_lowercase()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_owned();
    if host.is_empty() || blocked_name(&host) {
        return Err(Blocked::default_msg());
    }
    // The request goes to exactly the name that was checked and pinned: a trailing dot ("x.example.") would
    // otherwise miss the pin and be looked up again, unchecked (DNS rebinding).
    let mut u = u;
    if host.parse::<IpAddr>().is_err() && u.host_str() != Some(host.as_str()) {
        u.set_host(Some(&host))
            .map_err(|_| Blocked("That isn't a link".into()))?;
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        if is_blocked_ip(ip) {
            return Err(Blocked::default_msg());
        }
        return Ok((u, host, SocketAddr::new(ip, port)));
    }
    let test_dns = TEST_DNS.read().ok().and_then(|f| f.clone());
    let addrs: Vec<SocketAddr> = match test_dns {
        Some(f) => f(&host)
            .into_iter()
            .map(|ip| SocketAddr::new(ip, port))
            .collect(),
        None => tokio::net::lookup_host((host.as_str(), port))
            .await
            .map_err(|_| Blocked("Couldn't find that address".into()))?
            .collect(),
    };
    let Some(first) = addrs.first().copied() else {
        return Err(Blocked("Couldn't find that address".into()));
    };
    if addrs.iter().any(|a| is_blocked_ip(a.ip())) {
        return Err(Blocked::default_msg());
    }
    let dial = TEST_DIAL.read().ok().and_then(|f| f.clone());
    Ok((u, host, dial.map_or(first, |f| f(first))))
}

/// One answer from [`send`]: status, the address it ended at, and the body (cut at `max_bytes`).
pub struct Fetched {
    pub status: u16,
    pub url: String,
    pub body: Vec<u8>,
}

/// A request to an outside address, every hop vetted and pinned (the app's `safeFetch`). Redirects are followed by
/// hand (5 at most); a 303, or a 301/302 after a POST, turns into a GET without the body; a hop to another origin
/// drops the authorization header. Err: refused, or the request failed.
pub async fn send(
    method: reqwest::Method,
    raw: &str,
    headers: &[(&str, String)],
    body: Option<Vec<u8>>,
    allow_ports: &[u16],
    timeout: Duration,
    max_bytes: usize,
) -> Result<Fetched, Blocked> {
    let work = async {
        let mut at = raw.to_owned();
        let mut method = method;
        let mut body = body;
        let mut auth = true;
        for _ in 0..=5 {
            let (u, host, pin) = vet(&at, allow_ports).await?;
            let c = crate::http_builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .resolve(&host, pin)
                .build()
                .map_err(|_| Blocked("Couldn't open the site".into()))?;
            let mut rq = c.request(method.clone(), u.clone());
            for (k, v) in headers {
                if !auth && k.eq_ignore_ascii_case("authorization") {
                    continue;
                }
                if body.is_none() && k.eq_ignore_ascii_case("content-type") {
                    continue;
                }
                rq = rq.header(*k, v.as_str());
            }
            if let Some(b) = &body {
                rq = rq.body(b.clone());
            }
            let mut r = rq
                .send()
                .await
                .map_err(|_| Blocked("Couldn't open the site".into()))?;
            let status = r.status().as_u16();
            if (300..400).contains(&status)
                && let Some(loc) = r.headers().get("location").and_then(|v| v.to_str().ok())
            {
                let next = u
                    .join(loc)
                    .map_err(|_| Blocked("That isn't a link".into()))?;
                if next.origin() != u.origin() {
                    auth = false;
                }
                if status == 303 || ((status == 301 || status == 302) && method == "POST") {
                    if method != "HEAD" {
                        method = reqwest::Method::GET;
                    }
                    body = None;
                }
                at = next.to_string();
                continue;
            }
            let mut buf: Vec<u8> = Vec::new();
            while let Some(chunk) = r
                .chunk()
                .await
                .map_err(|_| Blocked("Couldn't open the site".into()))?
            {
                buf.extend_from_slice(&chunk);
                if buf.len() >= max_bytes {
                    buf.truncate(max_bytes);
                    break;
                }
            }
            return Ok(Fetched {
                status,
                url: u.to_string(),
                body: buf,
            });
        }
        Err(Blocked("Too many redirects".into()))
    };
    tokio::time::timeout(timeout, work)
        .await
        .unwrap_or_else(|_| Err(Blocked("The site took too long".into())))
}

/// One GET that doesn't follow redirects (the address vetted and pinned): its status and `location` header. For
/// reading where a redirect link points without opening the page it points to. Err: refused, failed or too slow.
pub async fn peek_redirect(raw: &str, timeout: Duration) -> Result<(u16, Option<String>), Blocked> {
    let work = async {
        let (u, host, pin) = vet(raw, &[]).await?;
        let c = crate::http_builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .resolve(&host, pin)
            .build()
            .map_err(|_| Blocked("Couldn't open the site".into()))?;
        let r = c
            .get(u)
            .send()
            .await
            .map_err(|_| Blocked("Couldn't open the site".into()))?;
        let loc = r
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        Ok((r.status().as_u16(), loc))
    };
    tokio::time::timeout(timeout, work)
        .await
        .unwrap_or_else(|_| Err(Blocked("The site took too long".into())))
}

/// The checks [`vet`] makes that need no DNS: scheme, login details, port, internal names, and a literal address.
/// For a client built by [`public_client`], whose resolver checks every address a name resolves to.
pub fn precheck(raw: &str, allow_ports: &[u16]) -> Result<(), Blocked> {
    let u = reqwest::Url::parse(raw).map_err(|_| Blocked("That isn't a link".into()))?;
    if u.scheme() != "https" && u.scheme() != "http" {
        return Err(Blocked("Use an http or https address".into()));
    }
    if !u.username().is_empty() || u.password().is_some() {
        return Err(Blocked("Leave out any login details".into()));
    }
    if let Some(p) = u.port()
        && p != 80
        && p != 443
        && !allow_ports.contains(&p)
    {
        return Err(Blocked("Use the site's normal address".into()));
    }
    let host = u
        .host_str()
        .unwrap_or("")
        .to_lowercase()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.')
        .to_owned();
    if host.is_empty() || blocked_name(&host) {
        return Err(Blocked::default_msg());
    }
    if let Ok(ip) = host.parse::<IpAddr>()
        && is_blocked_ip(ip)
    {
        return Err(Blocked::default_msg());
    }
    Ok(())
}

/// A resolver that refuses a name when any address it resolves to is private (the app's safeFetch rule). The
/// connection uses exactly the addresses checked here, so a second DNS answer can't swap in an internal one.
pub struct PublicResolver;
impl reqwest::dns::Resolve for PublicResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        Box::pin(async move {
            let host = name.as_str().trim_end_matches('.').to_lowercase();
            let err = |m: &str| -> Box<dyn std::error::Error + Send + Sync> { m.to_owned().into() };
            if blocked_name(&host) {
                return Err(err("That address isn't reachable from here"));
            }
            let test_dns = TEST_DNS.read().ok().and_then(|f| f.clone());
            let addrs: Vec<SocketAddr> = match test_dns {
                Some(f) => f(&host)
                    .into_iter()
                    .map(|ip| SocketAddr::new(ip, 0))
                    .collect(),
                None => tokio::net::lookup_host((host.as_str(), 0))
                    .await
                    .map_err(|_| err("Couldn't find that address"))?
                    .collect(),
            };
            if addrs.is_empty() {
                return Err(err("Couldn't find that address"));
            }
            if addrs.iter().any(|a| is_blocked_ip(a.ip())) {
                return Err(err("That address isn't reachable from here"));
            }
            let dial = TEST_DIAL.read().ok().and_then(|f| f.clone());
            let addrs: Vec<SocketAddr> = match dial {
                Some(f) => addrs.into_iter().map(|a| f(a)).collect(),
                None => addrs,
            };
            Ok(Box::new(addrs.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

/// The resolver behind [`public_client`], for a client that needs other settings (a user agent).
pub fn public_resolver() -> std::sync::Arc<PublicResolver> {
    std::sync::Arc::new(PublicResolver)
}

/// A client for outside addresses: no proxy, no automatic redirects (follow them by hand, calling [`precheck`] on
/// every hop), and a resolver that refuses private addresses.
pub fn public_client(timeout: Duration) -> reqwest::Client {
    crate::http_builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .dns_resolver(std::sync::Arc::new(PublicResolver))
        .timeout(timeout)
        .build()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn precheck_refuses_without_dns() {
        for u in [
            "http://localhost/",
            "http://db.internal/x",
            "ftp://example.com/",
            "http://u:p@example.com/",
            "http://example.com:8080/",
            "http://127.0.0.1/",
            "http://[::1]/",
            "http://169.254.169.254/latest",
            "not a link",
        ] {
            assert!(precheck(u, &[]).is_err(), "{u}");
        }
        assert!(precheck("https://example.com/a?b", &[]).is_ok());
        assert!(precheck("http://example.com:8080/", &[8080]).is_ok());
    }
    #[tokio::test]
    async fn public_client_refuses_private_names() {
        let c = public_client(Duration::from_secs(2));
        assert!(c.get("http://printer.local/").send().await.is_err());
    }
    #[test]
    fn blocks_private_addresses() {
        for a in [
            "127.0.0.1",
            "10.1.2.3",
            "192.168.1.1",
            "169.254.169.254",
            "::1",
            "fdaa::1",
            "::ffff:127.0.0.1",
            "0.0.0.0",
            "64:ff9b::1",
        ] {
            assert!(is_blocked_ip(a.parse().expect("ip")), "{a}");
        }
        for a in ["8.8.8.8", "1.1.1.1", "2606:4700::1111"] {
            assert!(!is_blocked_ip(a.parse().expect("ip")), "{a}");
        }
    }
    #[tokio::test]
    async fn vets_names_schemes_and_ports() {
        assert!(vet("http://localhost/", &[]).await.is_err());
        assert!(vet("http://db.internal/", &[]).await.is_err());
        assert!(vet("http://c4.local:11235/", &[11235]).await.is_err());
        assert!(vet("ftp://example.com/", &[]).await.is_err());
        assert!(vet("http://u:p@example.com/", &[]).await.is_err());
        assert_eq!(
            vet("http://8.8.8.8:8080/", &[]).await.err(),
            Some(Blocked("Use the site's normal address".into()))
        );
        assert!(vet("http://8.8.8.8:11235/", &[11235]).await.is_ok());
        assert!(vet("http://127.0.0.1:11235/", &[11235]).await.is_err());
        assert!(!blocked_name("mylocal"));
        assert!(blocked_name("x.home"));
    }
    #[tokio::test]
    async fn a_trailing_dot_is_fetched_only_through_the_pinned_address() {
        use std::sync::Arc;
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/x"))
            .respond_with(ResponseTemplate::new(200).set_body_string("pinned"))
            .mount(&server)
            .await;
        let local = *server.address();
        let public: IpAddr = "8.8.8.8".parse().expect("ip");
        set_test_net(
            Some(Arc::new(move |name: &str| match name {
                "rebind.test" => vec![public],
                "inside.test" => vec!["127.0.0.1".parse().expect("ip")],
                _ => vec![],
            })),
            Some(Arc::new(
                move |a: SocketAddr| {
                    if a.ip() == public { local } else { a }
                },
            )),
        );
        let port = local.port();
        let raw = format!("http://rebind.test.:{port}/x");
        let (u, host, pin) = vet(&raw, &[port]).await.expect("vetted");
        assert_eq!(
            (u.host_str(), host.as_str()),
            (Some("rebind.test"), "rebind.test")
        );
        assert_eq!(pin, local);
        // "rebind.test" has no real DNS: the request can only have gone to the pinned address.
        let f = send(
            reqwest::Method::GET,
            &raw,
            &[],
            None,
            &[port],
            Duration::from_secs(5),
            1000,
        )
        .await
        .expect("fetched");
        assert_eq!((f.status, f.body.as_slice()), (200, b"pinned".as_slice()));
        let seen = server.received_requests().await.expect("requests");
        assert_eq!(
            seen[0].headers.get("host").and_then(|v| v.to_str().ok()),
            Some(format!("rebind.test:{port}").as_str())
        );
        assert_eq!(
            vet("http://inside.test./", &[]).await.err(),
            Some(Blocked::default_msg())
        );
        assert!(vet("http://localhost./", &[]).await.is_err());
        set_test_net(None, None);
    }
}
