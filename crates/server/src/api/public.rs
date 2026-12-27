//! What the chat-first app's routes share since the open-source copy: errors that never show a supplier, database or
//! network detail (the app's `publicMessage` / `publicError`, lib/server/guard.ts), and who is GTM Engineers staff
//! (the app's `staffRole`, lib/auth.ts: ADMIN_EMAILS, then the `staff` table).

use axum::{http::StatusCode, response::Response};

/// The plain line shown when an error's own words may not be.
pub const PLAIN_ERROR: &str = "Something went wrong · try again";

/// What an error may say to the customer: our own short lines pass; library, database, network and supplier words
/// become `fallback` (the detail is logged).
pub fn public_message(msg: &str, fallback: &str) -> String {
    let shown = super::actions::public_message(msg);
    if shown == super::actions::FAILED && msg != super::actions::FAILED {
        fallback.to_owned()
    } else {
        shown
    }
}

/// `{ error }` with `status`, the message filtered as `public_message` with the plain fallback.
pub fn public_error(status: StatusCode, msg: &str) -> Response {
    super::error(status, &public_message(msg, PLAIN_ERROR))
}

/// The person's staff role ("admin" or "operator"), or None for a customer: ADMIN_EMAILS first, then the `staff`
/// table. A database error counts as none, as in the app.
pub async fn staff_role(db: &gtm_db::PgPool, email: &str) -> Option<&'static str> {
    let e = email.to_lowercase();
    // No sign-in (the desktop's single user): the app's member is staff "admin" there.
    if e == gtm_auth::session::local_user().email {
        return Some("admin");
    }
    if crate::admin_emails().contains(&e) {
        return Some("admin");
    }
    let r: Option<(String,)> = sqlx::query_as("select role from staff where email = $1")
        .bind(&e)
        .fetch_optional(db)
        .await
        .ok()
        .flatten();
    r.map(|(role,)| if role == "admin" { "admin" } else { "operator" })
}

/// Whether the person is GTM Engineers staff (the app's `!!m.staff`).
pub async fn is_staff(db: &gtm_db::PgPool, email: &str) -> bool {
    staff_role(db, email).await.is_some()
}

/// The address the person is on (the app's `originOf` in pipeline/connections/composio.ts): the forwarded or own host,
/// else APP_URL. Sign-ins started here come back here, so a copy reached by another address still works.
pub fn origin_of(h: &axum::http::HeaderMap) -> String {
    let get = |k: &str| h.get(k).and_then(|v| v.to_str().ok()).map(str::to_owned);
    let Some(host) = get("x-forwarded-host").or_else(|| get("host")) else {
        return std::env::var("APP_URL")
            .or_else(|_| std::env::var("NEXT_PUBLIC_APP_URL"))
            .unwrap_or_else(|_| "http://localhost:3300".into())
            .trim_end_matches('/')
            .to_owned();
    };
    let proto = get("x-forwarded-proto").unwrap_or_else(|| "http".into());
    format!("{proto}://{host}")
}

/// Someone must be signed in (the app's `signInOn`): live, with sign-in on (Supabase or our own accounts). The
/// desktop's single-user mode has no sign-in.
pub fn sign_in_on(api: &super::Api) -> bool {
    let live = std::env::var("APP_MODE")
        .or_else(|_| std::env::var("NEXT_PUBLIC_APP_MODE"))
        .is_ok_and(|v| v == "live");
    live && !matches!(*api.auth, gtm_auth::member::Auth::Local { .. })
}

/// Whether this person builds plays (the app's `canBuildPlays`): an operator who reaches the company; with sign-in
/// on, GTM Engineers staff; without, the demo's Team view.
pub async fn can_build_plays(
    api: &super::Api,
    h: &axum::http::HeaderMap,
    m: &gtm_auth::member::Member,
) -> bool {
    super::outbound_ops::can_build_plays(api, h, m).await
}

/// One cookie's value from the request.
pub fn cookie(h: &axum::http::HeaderMap, name: &str) -> Option<String> {
    h.get_all("cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|p| {
            let (k, v) = p.trim().split_once('=')?;
            (k == name).then(|| v.to_owned())
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn errors_keep_our_words_only() {
        assert_eq!(
            public_message("Name the list", PLAIN_ERROR),
            "Name the list"
        );
        assert_eq!(
            public_message("relation \"x\" does not exist", "Couldn't save"),
            "Couldn't save"
        );
        assert_eq!(public_message("", PLAIN_ERROR), PLAIN_ERROR);
    }
}
