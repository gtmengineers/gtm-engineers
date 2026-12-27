//! Google Ads and LinkedIn Ads sign-in in the desktop app (on the company's own developer app). Google's and
//! LinkedIn's consent pages open in the person's browser, never in the app window, so the trip back lands in that
//! browser: it has neither the app's session nor the sealed state cookie the window was given. On the desktop only:
//! - the address sign-ins come back to is `http://localhost:<port>` (the app's own port; Google and LinkedIn accept
//!   http for localhost), which is also what Settings › Connections shows to paste into the app;
//! - the sealed state (state + company + person + where it comes back, 10 minutes, sealed with this computer's keys)
//!   travels as the OAuth `state` itself, so the browser needs no cookie; the person in it must still belong to the
//!   company (Viewer for Google, as its start; Editor for LinkedIn);
//! - the browser gets a plain "go back to the app" page, not the app (it can't make changes there anyway).
//!
//! A server (not the desktop) keeps the cookie, as before.

use super::Api;
use axum::{
    http::header,
    response::{IntoResponse, Response},
};
use gtm_auth::member::Auth;
use gtm_auth::own::{self, Role};

/// The Mac/Windows app runs the server with GTM_DESKTOP=1 (and DESKTOP_LOCAL=1).
pub(crate) fn on() -> bool {
    let set = |k: &str| std::env::var(k).is_ok_and(|v| !v.is_empty());
    set("GTM_DESKTOP") || set("DESKTOP_LOCAL")
}

/// Where a sign-in comes back to: on the desktop, the app's loopback address as `localhost` (same port).
pub(crate) fn origin(request_origin: &str, desktop: bool) -> String {
    if !desktop {
        return request_origin.to_owned();
    }
    match url::Url::parse(request_origin) {
        Ok(mut u)
            if u.scheme() == "http"
                && matches!(u.host_str(), Some("127.0.0.1" | "[::1]" | "localhost")) =>
        {
            let _ = u.set_host(Some("localhost"));
            u.as_str().trim_end_matches('/').to_owned()
        }
        _ => request_origin.to_owned(),
    }
}

/// The consent URL with its `state` replaced by the sealed state (the desktop's way back, see the module note).
pub(crate) fn with_sealed_state(consent: &str, sealed: &str) -> String {
    let Ok(mut u) = url::Url::parse(consent) else {
        return consent.to_owned();
    };
    let pairs: Vec<(String, String)> = u
        .query_pairs()
        .map(|(k, v)| {
            let v = if k == "state" {
                sealed.to_owned()
            } else {
                v.into_owned()
            };
            (k.into_owned(), v)
        })
        .collect();
    u.query_pairs_mut().clear().extend_pairs(pairs);
    u.to_string()
}

/// Whether this person may finish a sign-in for this company from a browser without the app's session.
/// `user_id` (Google) or `email` (LinkedIn) come from the sealed state.
pub(crate) async fn may_finish(
    api: &Api,
    company: &str,
    user_id: Option<&str>,
    email: Option<&str>,
    need: Role,
) -> bool {
    match &*api.auth {
        Auth::Own => {
            let id = match (user_id.filter(|s| !s.is_empty()), email) {
                (Some(id), _) => Some(id.to_owned()),
                (None, Some(e)) if !e.is_empty() => sqlx::query_scalar::<_, String>(
                    "select id::text from users where email = lower($1)",
                )
                .bind(e)
                .fetch_optional(&api.db)
                .await
                .ok()
                .flatten(),
                _ => None,
            };
            let Some(id) = id else { return false };
            matches!(own::role_on(&api.db, &id, company).await, Ok(Some(r)) if r >= need)
        }
        // The desktop's single-user mode: everyone is the owner of the one company.
        Auth::Local { .. } => api.auth.member(&api.db, "", Some(company)).await.is_ok(),
        // Hosted sign-in never comes back without its cookie.
        Auth::Supabase(_) => false,
    }
}

/// The page the browser shows after a desktop sign-in. `result`: what the web view would have been told
/// (connected, pick, denied, expired, signin, failed…), kept on the page for checks.
pub(crate) fn done_page(result: &str, tool: &str) -> Response {
    let ok = result == "connected" || result == "pick";
    let result: String = result
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(20)
        .collect();
    let line = if ok {
        format!("{tool} is connected. Go back to GTM Engineers.")
    } else {
        format!("{tool} didn't connect. Go back to GTM Engineers and try again.")
    };
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        format!(
            "<!doctype html><meta charset=\"utf-8\"><title>GTM Engineers</title><body data-result=\"{result}\" style=\"font:16px -apple-system,system-ui,sans-serif;display:flex;height:90vh;align-items:center;justify-content:center;color:#26262b\">{line}</body>"
        ),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_comes_back_to_localhost_on_the_same_port() {
        assert_eq!(
            origin("http://127.0.0.1:3471", true),
            "http://localhost:3471"
        );
        assert_eq!(
            origin("http://localhost:3471", true),
            "http://localhost:3471"
        );
        // A server, or the tunnel's public address, stays as it is.
        assert_eq!(
            origin("http://127.0.0.1:3471", false),
            "http://127.0.0.1:3471"
        );
        assert_eq!(
            origin("https://team.example.com", true),
            "https://team.example.com"
        );
    }

    #[test]
    fn sealed_state_replaces_only_the_state() {
        let u = with_sealed_state(
            "https://accounts.google.com/o/oauth2/v2/auth?response_type=code&client_id=cid&redirect_uri=http%3A%2F%2Flocalhost%3A3471%2Fcb&state=abc&scope=a+b",
            "v2.k.sealed/+=x",
        );
        let p: std::collections::HashMap<String, String> = url::Url::parse(&u)
            .expect("url")
            .query_pairs()
            .into_owned()
            .collect();
        assert_eq!(p["state"], "v2.k.sealed/+=x");
        assert_eq!(p["client_id"], "cid");
        assert_eq!(p["redirect_uri"], "http://localhost:3471/cb");
        assert_eq!(p["scope"], "a b");
    }

    #[test]
    fn done_page_names_the_tool_only() {
        let r = done_page("connected", "Google Ads");
        assert_eq!(
            r.headers()[header::CONTENT_TYPE],
            "text/html; charset=utf-8"
        );
    }
}
