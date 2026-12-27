//! This install's addresses (the app's lib/app-url.ts). `app_url`: the app's own (APP_URL), for its pages, cookies and
//! sign-ins. `public_url`: the one the outside world uses (PUBLIC_URL on the desktop app, through its tunnel), for the
//! website tag, landing pages, webhooks and links other people click; APP_URL when unset.

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

/// APP_URL (or NEXT_PUBLIC_APP_URL), else this computer.
pub fn app_url() -> String {
    env("APP_URL")
        .or_else(|| env("NEXT_PUBLIC_APP_URL"))
        .unwrap_or_else(|| {
            format!(
                "http://localhost:{}",
                env("PORT").unwrap_or_else(|| "3000".into())
            )
        })
        .trim_end_matches('/')
        .to_owned()
}

/// PUBLIC_URL when it is a plain origin, else `app_url()`.
pub fn public_url() -> String {
    let p = std::env::var("PUBLIC_URL").unwrap_or_default();
    let p = p.trim().trim_end_matches('/');
    let ok = ["http://", "https://"].iter().any(|s| {
        p.len() > s.len()
            && p[..s.len()].eq_ignore_ascii_case(s)
            && !p[s.len()..].contains(['/', ' ', '\t', '\n'])
    });
    if ok { p.to_owned() } else { app_url() }
}

/// Whether PUBLIC_URL is set (the app's `process.env.PUBLIC_URL` truthy).
pub fn public_url_set() -> bool {
    env("PUBLIC_URL").is_some()
}

/// The host name of an address ("" when it isn't one).
pub fn host_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_owned))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hosts() {
        assert_eq!(host_of("http://127.0.0.1:3660"), "127.0.0.1");
        assert_eq!(host_of("nope"), "");
    }
}
