//! Request policy replacing `.oss-ref/proxy.ts:13-92`; no I/O or session refresh.

#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny401,
    RedirectSignin(String),
    Rewrite(String),
}

/// Explicit environment snapshot replacing `.oss-ref/proxy.ts:24-29,41`.
/// `app_host` is APP_URL's parsed, lowercase hostname (None for an invalid URL).
pub struct Policy<'a> {
    pub app_host: Option<&'a str>,
    pub own_hosts: &'a str,
    pub live: bool,
}

/// Replaces `.oss-ref/proxy.ts:78`: only a truthy verified claims subject is a session.
/// Call after getClaims/refresh, never with an unverified cookie or JWT payload.
/// Transient verification errors require the caller's 503 path (proxy.ts:73-84).
pub fn has_session(verified_subject: Option<&str>) -> bool {
    verified_subject.is_some_and(|subject| !subject.is_empty())
}

impl Policy<'_> {
    /// Pure decision replacing `.oss-ref/proxy.ts:43-92`. `path` includes the query;
    /// pathname must already have URL parsing/normalization applied, as with NextRequest.
    /// Returned locations are origin-relative; rewrites also require x-lp-host in a future adapter.
    pub fn decide(&self, _method: &str, host: &str, path: &str, has_session: bool) -> Decision {
        let raw = host.to_lowercase();
        let host = if raw.starts_with('[') {
            ""
        } else {
            raw.split(':').next().unwrap_or("")
        };
        let pathname = path.split('?').next().unwrap_or(path);
        let ipv4 = host.split('.').count() == 4
            && host
                .split('.')
                .all(|s| !s.is_empty() && s.len() <= 3 && s.bytes().all(|b| b.is_ascii_digit()));
        let internal = host.is_empty() || ipv4 || !host.contains('.');
        let own = self.app_host.is_none_or(|app| app == host)
            || host == "localhost"
            || host == "127.0.0.1"
            || host.ends_with(".internal")
            || self
                .own_hosts
                .split(',')
                .any(|s| s.trim().to_lowercase() == host);
        if !internal && pathname != "/api/health" && !own {
            return Decision::Rewrite(format!(
                "/lp-host{}",
                if pathname == "/" { &path[1..] } else { path }
            ));
        }
        if !self.live || has_session || public(pathname) {
            return Decision::Allow;
        }
        if pathname.starts_with("/api/") {
            return Decision::Deny401;
        }
        Decision::RedirectSignin(if matches!(pathname, "/" | "/home") {
            "/signin".into()
        } else {
            format!(
                "/signin{}?next={}",
                if pathname.ends_with('/') { "/" } else { "" },
                encode(path)
            )
        })
    }
}

fn word(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}
fn boundary(path: &str, prefix: &str) -> bool {
    path == prefix
        || path
            .strip_prefix(prefix)
            .is_some_and(|s| s.starts_with('/'))
}

/// Public route grammar replacing `.oss-ref/proxy.ts:13-39` (ASCII JS regex classes).
fn public(p: &str) -> bool {
    const EXACT: &[&str] = &[
        "/api/health",
        "/api/access/link",
        "/api/access/password",
        "/api/access/otp",
        "/api/access/join",
        "/api/imports/x/callback",
        "/api/connections/nango/webhook",
        "/api/brand/logo/public",
        "/api/pr/inbox/webhook",
        "/api/abm/linkedin/callback",
        "/api/abm/tag/js",
        "/api/abm/collect",
        "/api/abm/p",
        "/api/abm/p/miss",
        "/api/abm/tag/editor",
        "/api/abm/tag/marks",
        "/api/lp/beacon",
        "/api/lp/who",
        "/api/abm/lp/form",
        "/api/mcp",
        "/api/oauth/register",
        "/api/oauth/token",
    ];
    if EXACT.contains(&p)
        || [
            "/signin",
            "/signout",
            "/join",
            "/lp-host",
            "/.well-known/oauth-protected-resource",
            "/.well-known/oauth-authorization-server",
        ]
        .iter()
        .any(|s| boundary(p, s))
        || [
            "/share/t/",
            "/api/share/t/",
            "/auth/",
            "/api/outbound/hooks/",
            "/api/v1/",
            "/api/abm/hooks/mail/",
            "/lp-site/",
            "/api/oauth/meta/",
        ]
        .iter()
        .any(|s| p.starts_with(s))
    {
        return true;
    }
    if let Some(s) = p.strip_prefix("/api/abm/providers/hook/") {
        return !s.is_empty() && !s.contains('/');
    }
    for prefix in ["/connect/linkedin/", "/api/connect/linkedin/"] {
        if let Some(s) = p.strip_prefix(prefix) {
            let s = if prefix.starts_with("/api/") {
                s.strip_suffix("/done").unwrap_or(s)
            } else {
                s
            };
            return s.len() <= 80 && word(s);
        }
    }
    if let Some(s) = p.strip_prefix("/lp/") {
        return word(s);
    }
    if let Some(s) = p.strip_prefix("/guides/") {
        return !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    }
    for prefix in ["/a/", "/api/lp/share/"] {
        if let Some(s) = p.strip_prefix(prefix) {
            let Some((a, b)) = s.split_once('/') else {
                return false;
            };
            return word(a)
                && if prefix == "/a/" {
                    word(b)
                } else {
                    !b.is_empty()
                        && b.bytes()
                            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
                };
        }
    }
    false
}

/// encodeURIComponent's UTF-8 escaping, replacing `.oss-ref/proxy.ts:91`.
fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(char::from(b));
        } else {
            use std::fmt::Write;
            write!(out, "%{b:02X}").expect("writing to String");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn node_golden() {
        for line in include_str!("../vectors/golden.tsv").lines() {
            let c: Vec<_> = line.split('\t').collect();
            let policy = Policy {
                app_host: (!c[0].is_empty()).then_some(c[0]),
                own_hosts: c[1],
                live: c[2] == "true",
            };
            let decision = policy.decide(
                c[3],
                c[4],
                c[5],
                has_session((c[6] == "session=valid").then_some("user")),
            );
            let expected = match c[7] {
                "Allow" => Decision::Allow,
                "Deny401" => Decision::Deny401,
                "Rewrite" => Decision::Rewrite(c[8].into()),
                "RedirectSignin" => Decision::RedirectSignin(c[8].into()),
                _ => panic!("invalid vector"),
            };
            assert_eq!(decision, expected, "{line}");
        }
        assert!(!has_session(None));
        assert!(!has_session(Some("")));
    }
}

/// What the desktop's public address (a tunnel from the person's computer) may reach (stage 7.3f). The desktop app has
/// no sign-in, so the public port answers only what people outside need: the website tag, landing pages and their
/// forms, and webhooks. Every one of those carries its own key or token, or is read-only and meant to be public.
/// The app itself (screens and APIs) stays on this computer.
#[derive(Debug, PartialEq, Eq)]
pub enum Outside {
    /// Answer it.
    Pass,
    /// A sign-in coming back (the person's own browser, on this computer): send it to the same path on the local address.
    Back,
    /// Not on the public address.
    No,
}

pub fn outside(path: &str) -> Outside {
    // Anything a router might read two ways (dot segments, encoded slashes or dots, doubled slashes) is refused.
    let lower = path.to_ascii_lowercase();
    if !path.starts_with('/')
        || path.contains("//")
        || path.contains("/./")
        || path.contains("/../")
        || path.ends_with("/..")
        || lower.contains("%2e")
        || lower.contains("%2f")
        || lower.contains("%5c")
        || path.contains('\\')
    {
        return Outside::No;
    }
    const PASS: &[&str] = &[
        "/api/health",
        // The website tag and what it calls.
        "/api/abm/tag/js",
        "/api/abm/collect",
        "/api/abm/p",
        "/api/abm/p/miss",
        "/api/abm/tag/editor",
        "/api/abm/tag/marks",
        "/api/lp/who",
        "/api/lp/beacon",
        // Landing pages.
        "/api/abm/lp/form",
        "/api/brand/logo/public",
        "/lp-host",
        // Webhooks.
        "/api/connections/nango/webhook",
        "/api/connections/webhook",
        "/api/pr/inbox/webhook",
    ];
    const PASS_UNDER: &[&str] = &[
        "/a/",
        "/lp/",
        "/lp-site/",
        "/lp-host/",
        "/api/lp/share/",
        "/api/outbound/hooks/",
        "/api/abm/hooks/mail/",
        "/api/abm/providers/hook/",
        "/api/price/",
    ];
    const BACK: &[&str] = &[
        "/auth/callback",
        "/api/abm/linkedin/callback",
        "/api/imports/x/callback",
        "/api/connections/callback",
        "/api/connections/google-ads/callback",
    ];
    if PASS.contains(&path)
        || PASS_UNDER
            .iter()
            .any(|p| path.starts_with(p) && path.len() > p.len())
    {
        Outside::Pass
    } else if BACK.contains(&path) {
        Outside::Back
    } else {
        Outside::No
    }
}

#[cfg(test)]
mod outside_tests {
    use super::*;

    #[test]
    fn only_what_outsiders_need() {
        for p in [
            "/api/abm/tag/js",
            "/api/abm/collect",
            "/lp/abc123",
            "/lp-site/go.acme.com/pricing",
            "/lp-host",
            "/a/logo/2",
            "/api/outbound/hooks/tok",
            "/api/abm/providers/hook/tok",
            "/api/health",
        ] {
            assert_eq!(outside(p), Outside::Pass, "{p}");
        }
        for p in [
            "/auth/callback",
            "/api/connections/google-ads/callback",
            "/api/abm/linkedin/callback",
        ] {
            assert_eq!(outside(p), Outside::Back, "{p}");
        }
        for p in [
            "/",
            "/outbound",
            "/signin",
            "/api/outbound/tables",
            "/api/mcp",
            "/api/v1/tables",
            "/api/oauth/token",
            "/share/t/sh_x",
            "/assets/index.js",
            "/lp/",
            "/a/",
            "/api/outbound/hooks/",
            "/lp/../api/outbound/tables",
            "/lp/x/%2e%2e/api/me",
            "/lp//x",
            "/api/health/",
            "/API/health",
            "/api/lp/share",
        ] {
            assert_eq!(outside(p), Outside::No, "{p}");
        }
    }
}
