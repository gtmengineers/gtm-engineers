//! The app's `pipeline/net/safe-fetch.ts`: fetch a public web page a person named, never anything private. Every hop
//! (redirects included) is checked: http(s) only, no login details, ports 80/443, no internal names, and every address
//! the name resolves to must be public; the connection is pinned to the checked address, so a second DNS answer can't
//! point it elsewhere. The body is cut at a size limit.
use std::time::Duration;

/// The address rules live with the data client (`gtm_providers::safe_fetch`), which also checks a company's own
/// Crawl4AI server with them.
pub use gtm_providers::safe_fetch::{Blocked, is_blocked_ip};

/// Check one URL: scheme, port (80/443), name, and every address it resolves to. The URL, its host, and the address
/// to pin.
pub async fn vet(raw: &str) -> Result<(url::Url, String, std::net::SocketAddr), Blocked> {
    gtm_providers::safe_fetch::vet(raw, &[]).await
}

/// A fetched page: its status, the address it ended at, and its body (cut at `max_bytes`).
pub struct Page {
    pub status: u16,
    pub url: String,
    pub body: String,
    /// Its content-type header, when it sent one.
    pub content_type: Option<String>,
}

/// GET a public page, following up to 5 redirects (each checked). Err: blocked, or the fetch failed.
pub async fn get(
    raw: &str,
    headers: &[(&str, &str)],
    timeout: Duration,
    max_bytes: usize,
) -> Result<Page, Blocked> {
    // Debug builds only, and only when the checks name their server: a saved page instead of the internet.
    if let Some(p) = crate::b::page_watch::for_checks(raw, headers).await {
        return p.ok_or(Blocked("Couldn't open the site".into()));
    }
    let (p, buf) = get_bytes(raw, headers, timeout, max_bytes).await?;
    Ok(Page {
        body: String::from_utf8_lossy(&buf).into_owned(),
        ..p
    })
}

/// As `get`, for a file (a picture, a PDF): the page (its body empty) and the bytes, cut at `max_bytes`.
pub async fn get_bytes(
    raw: &str,
    headers: &[(&str, &str)],
    timeout: Duration,
    max_bytes: usize,
) -> Result<(Page, Vec<u8>), Blocked> {
    let work = async {
        let mut at = raw.to_owned();
        for _ in 0..=5 {
            let (u, host, pin) = vet(&at).await?;
            // Compressed, as a browser asks: a 4 MB sitemap came in 35 s plain and 1 s compressed, and slow pages timed out.
            // The size limit below counts the bytes after they are opened up.
            let c = gtm_providers::http_builder()
                .gzip(true)
                .brotli(true)
                .redirect(reqwest::redirect::Policy::none())
                .resolve(&host, pin)
                .build()
                .map_err(|_| Blocked("Couldn't open the site".into()))?;
            let mut rq = c.get(u.clone());
            for (k, v) in headers {
                rq = rq.header(*k, *v);
            }
            let mut r = rq
                .send()
                .await
                .map_err(|_| Blocked("Couldn't open the site".into()))?;
            let status = r.status().as_u16();
            let content_type = r
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned);
            if (300..400).contains(&status)
                && let Some(loc) = r.headers().get("location").and_then(|v| v.to_str().ok())
            {
                at = u
                    .join(loc)
                    .map_err(|_| Blocked("That isn't a link".into()))?
                    .to_string();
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
            return Ok((
                Page {
                    status,
                    url: u.to_string(),
                    body: String::new(),
                    content_type,
                },
                buf,
            ));
        }
        Err(Blocked("Too many redirects".into()))
    };
    tokio::time::timeout(timeout, work)
        .await
        .unwrap_or_else(|_| Err(Blocked("The site took too long".into())))
}

#[cfg(test)]
mod tests {
    use super::*;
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
        ] {
            assert!(is_blocked_ip(a.parse().expect("ip")), "{a}");
        }
        for a in ["8.8.8.8", "1.1.1.1", "2606:4700::1111"] {
            assert!(!is_blocked_ip(a.parse().expect("ip")), "{a}");
        }
    }
    #[tokio::test]
    async fn vets_names_and_schemes() {
        assert!(vet("http://localhost/").await.is_err());
        assert!(vet("http://db.internal/").await.is_err());
        assert!(vet("ftp://example.com/").await.is_err());
        assert!(vet("http://u:p@example.com/").await.is_err());
        assert!(vet("http://example.com:8080/").await.is_err());
        assert!(vet("http://127.0.0.1/").await.is_err());
    }
}
