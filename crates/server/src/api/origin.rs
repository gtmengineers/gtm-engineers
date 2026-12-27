//! Who may call the app's own write APIs (Node `app/api/swipe/_shared.ts` + `appOrigin` in
//! `app/api/access/_shared.ts`): requests carry the person's session cookie, so this origin check stops any other site
//! from posting with it.

use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::Response;

/// The request's own origin (`new URL(req.url).origin`).
pub(crate) fn own_origin(headers: &HeaderMap) -> String {
    let h = |k: &str| {
        headers
            .get(k)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.split(',').next().unwrap_or("").trim().to_owned())
    };
    let proto = h("x-forwarded-proto")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "http".into());
    let host = h("x-forwarded-host")
        .filter(|s| !s.is_empty())
        .or_else(|| h("host"))
        .unwrap_or_default();
    format!("{proto}://{host}")
}

/// A plain GET (an `<img>`, a page) sends no Origin; anything else must come from the app.
pub fn allowed_origin(method: &Method, headers: &HeaderMap) -> bool {
    let o = headers
        .get("origin")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if o.is_empty() {
        return method == Method::GET;
    }
    let own = own_origin(headers);
    let app = std::env::var("APP_URL").unwrap_or_else(|_| own.clone());
    let app = app.strip_suffix('/').unwrap_or(&app);
    if o == app || o == own {
        return true;
    }
    extension_origin(o)
}

/// Our Chrome extension (the store build, plus EXTENSION_IDS); any unpacked build while developing.
pub fn extension_origin(o: &str) -> bool {
    let Some(id) = o
        .strip_prefix("chrome-extension://")
        .filter(|id| id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b)))
    else {
        return false;
    };
    let extra = std::env::var("EXTENSION_IDS").unwrap_or_default();
    let live = std::env::var("APP_MODE")
        .or_else(|_| std::env::var("NEXT_PUBLIC_APP_MODE"))
        .is_ok_and(|v| v == "live");
    id == EXTENSION_ID || extra.split(',').map(str::trim).any(|x| x == id) || !live
}

/// The store build of our Chrome extension.
const EXTENSION_ID: &str = "fcnjpaahobgchmalfaebhiknabjeecng";

pub fn refuse() -> Response {
    super::error(StatusCode::FORBIDDEN, "Not allowed from here")
}
