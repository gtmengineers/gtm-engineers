//! Settings › Where data comes from (the chat-first app's `app/api/b/data-sources/route.ts`).
//! GET: the source per kind and which keys are in (anyone on the company). POST (owners): `{kind, source}` picks a
//! source; `{cloudflareAccount}` saves the Cloudflare account id next to its token; `{dataforseo}` saves a DataForSEO
//! login after a free check of it; `{crawl4aiUrl, crawl4aiToken?}` saves the company's own Crawl4AI server after a
//! check of its /health. Keys never come back. Same answers, words and status codes as the app.
//!
//! Everything is kept as the app keeps it (client_secrets: `source:<kind>`, `key:<tool>`), and the data client reads
//! the same rows for every call (`gtm_providers::sources`).
use super::Api;
use crate::api::data::company_session;
use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::b::Role;
use gtm_areas::toolkit::js;
use gtm_connections::keys::secrets;
use gtm_providers::sources::{self, KINDS};
use serde_json::{Map, Value, json};

/// The app's `PLAIN_ERROR`: what a failure the person can't act on says.
const PLAIN_ERROR: &str = "Something went wrong · try again";
/// Names every JavaScript object has: `SUPPORTS[kind]` finds one of these, and calling `.includes` on it fails.
const INHERITED: [&str; 12] = [
    "__proto__",
    "__defineGetter__",
    "__defineSetter__",
    "__lookupGetter__",
    "__lookupSetter__",
    "constructor",
    "hasOwnProperty",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toLocaleString",
    "toString",
    "valueOf",
];

fn json_err(status: StatusCode, msg: &str) -> Response {
    (status, Json(json!({ "error": msg }))).into_response()
}
fn plain_error(e: sqlx::Error) -> Response {
    eprintln!("[data-sources] {e}");
    json_err(StatusCode::BAD_REQUEST, PLAIN_ERROR)
}

/// The company's source for each kind (treg unless another that covers it was saved).
async fn sources_of(api: &Api, company: &str) -> Result<Map<String, Value>, sqlx::Error> {
    let mut out = Map::new();
    for k in KINDS {
        let saved = secrets::get(&api.db, company, &format!("source:{k}")).await?;
        let ok = saved
            .as_deref()
            .filter(|v| sources::supports(k).is_some_and(|s| s.contains(v)));
        out.insert(k.into(), json!(ok.unwrap_or("treg")));
    }
    Ok(out)
}

/// What the screen shows: sources, what each covers, and which keys are in (never the keys).
async fn view(api: &Api, company: &str) -> Result<Map<String, Value>, sqlx::Error> {
    let has = async |n: &str| {
        secrets::get(&api.db, company, n)
            .await
            .ok()
            .flatten()
            .is_some()
    };
    let mut m = Map::new();
    m.insert(
        "sources".into(),
        Value::Object(sources_of(api, company).await?),
    );
    m.insert("supports".into(), sources::supports_json());
    m.insert(
        "keys".into(),
        json!({
            // The app's `key:treg`, or a key still in Rust's old row: the same key the calls use.
            "treg": gtm_connections::keys::data::get(&api.db, company).await.ok().flatten().is_some(),
            "firecrawl": has("key:firecrawl").await,
            "composio": has("key:composio").await,
            "cloudflare": has("key:cloudflare").await && has("key:cloudflare-account").await,
            "dataforseo": has("key:dataforseo").await,
            "crawl4ai": has("key:crawl4ai-url").await,
        }),
    );
    Ok(m)
}

/// The install's admin (the app's `installAdmin`): the owner of the install's first company, the person who set it up.
async fn install_admin(api: &Api, company: &str, role: Role) -> bool {
    if role != Role::Owner {
        return false;
    }
    let first: Option<String> = sqlx::query_scalar(
        "select id::text from workspaces order by created_at asc, id asc limit 1",
    )
    .fetch_optional(&api.db)
    .await
    .ok()
    .flatten();
    first.as_deref() == Some(company)
}

/// GET /api/b/data-sources
pub async fn get(State(api): State<Api>, h: HeaderMap) -> Response {
    let s = match company_session(&api, &h, Role::Viewer).await {
        Ok(s) => s,
        Err(r) => return r,
    };
    match view(&api, &s.company_id).await {
        Ok(v) => Json(Value::Object(v)).into_response(),
        Err(e) => {
            eprintln!("[data-sources] {e}");
            json_err(StatusCode::INTERNAL_SERVER_ERROR, PLAIN_ERROR)
        }
    }
}

/// POST /api/b/data-sources
pub async fn post(State(api): State<Api>, h: HeaderMap, body: Bytes) -> Response {
    let own_signin = matches!(*api.auth, gtm_auth::member::Auth::Own);
    let s = match company_session(
        &api,
        &h,
        if own_signin {
            Role::Owner
        } else {
            Role::Viewer
        },
    )
    .await
    {
        Ok(s) => s,
        Err(r) => return r,
    };
    // Other sign-ins: `company_session` stands everyone in as an owner, so the person's real role decides.
    let member_role = if own_signin {
        None
    } else {
        match api.member(&h).await {
            Ok(m) => Some(m.role),
            Err(r) => return r,
        }
    };
    let Some(role) = post_role(s.role, member_role) else {
        return json_err(StatusCode::FORBIDDEN, "Only an owner can do this");
    };
    let b: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
    // `null` reads as a body whose fields can't be read: the app's catch-all.
    if b.is_null() {
        return json_err(StatusCode::BAD_REQUEST, PLAIN_ERROR);
    }
    let co = s.company_id.as_str();
    let field = |k: &str| b.get(k).and_then(Value::as_str);

    // DataForSEO: API login and password, checked for free before saving.
    if let Some(raw) = field("dataforseo") {
        let k = js::trim(raw);
        let at = k.find(':').map(|i| k[..i].encode_utf16().count());
        let len = k.encode_utf16().count();
        if at.is_none_or(|at| at < 1 || len - at < 5) || k.chars().any(js::is_ws) {
            return json_err(
                StatusCode::BAD_REQUEST,
                "Add the API login and API password",
            );
        }
        let balance = match sources::dfs_account(k).await {
            Ok(b) => b,
            Err(e) => return json_err(StatusCode::BAD_REQUEST, &e),
        };
        if let Err(e) = secrets::put(&api.db, co, "key:dataforseo", Some(k)).await {
            return plain_error(e);
        }
        let said = match balance {
            Some(b) => format!("DataForSEO connected · ${} balance", js::to_fixed(b, 2)),
            None => "DataForSEO connected".to_owned(),
        };
        return said_view(&api, co, Some(said)).await;
    }

    // Crawl4AI: the address of the person's own server, checked before saving.
    if let Some(raw) = field("crawl4aiUrl") {
        let u = js::trim(raw).trim_end_matches('/').to_owned();
        let ok_url = reqwest::Url::parse(&u).is_ok_and(|x| ["http", "https"].contains(&x.scheme()));
        if !ok_url {
            return json_err(
                StatusCode::BAD_REQUEST,
                "Add your Crawl4AI server's address, like http://localhost:11235",
            );
        }
        // Only the install's admin may point it at this machine or a private network (localhost:11235).
        let private_ok = install_admin(&api, co, role).await;
        if let Err(e) = sources::crawl4ai_health(&u, private_ok).await {
            let e = if private_ok {
                e
            } else {
                format!("{e}. It must be a public address (port 80, 443 or 11235)")
            };
            return json_err(StatusCode::BAD_REQUEST, &e);
        }
        let token = field("crawl4aiToken")
            .map(js::trim)
            .filter(|t| !t.is_empty());
        for (name, value) in [
            ("key:crawl4ai-url", Some(u.as_str())),
            ("key:crawl4ai-private", private_ok.then_some("1")),
            ("key:crawl4ai", token),
        ] {
            if let Err(e) = secrets::put(&api.db, co, name, value).await {
                return plain_error(e);
            }
        }
        return said_view(&api, co, Some("Crawl4AI connected".into())).await;
    }

    if let Some(raw) = field("cloudflareAccount") {
        let a = js::trim(raw);
        if a.len() != 32 || !a.bytes().all(|c| c.is_ascii_hexdigit()) {
            return json_err(
                StatusCode::BAD_REQUEST,
                "The account ID is 32 letters and numbers (Cloudflare › your account › Overview)",
            );
        }
        if let Err(e) = secrets::put(&api.db, co, "key:cloudflare-account", Some(a)).await {
            return plain_error(e);
        }
    }

    // Pick a source for a kind (`b.kind && b.source`).
    let (kind, source) = (b.get("kind"), b.get("source"));
    if truthy(kind) && truthy(source) {
        let kind = kind.map(js_key).unwrap_or_default();
        if INHERITED.contains(&kind.as_str()) {
            return json_err(StatusCode::BAD_REQUEST, PLAIN_ERROR);
        }
        let src = source.and_then(Value::as_str);
        let Some(src) = src.filter(|x| sources::supports(&kind).is_some_and(|s| s.contains(x)))
        else {
            return json_err(StatusCode::BAD_REQUEST, sources::DOESNT_COVER);
        };
        let value = (src != "treg").then_some(src);
        if let Err(e) = secrets::put(&api.db, co, &format!("source:{kind}"), value).await {
            return plain_error(e);
        }
    }
    said_view(&api, co, None).await
}

/// Who may change where data comes from: with the app's own sign-in its role (already checked to be owner); with
/// another sign-in the member's own role, owners and admins only. None: refused.
fn post_role(session: Role, member: Option<gtm_auth::member::Role>) -> Option<Role> {
    use gtm_auth::member::Role as M;
    match member {
        None => Some(session),
        Some(M::Owner | M::Admin) => Some(Role::Owner),
        Some(M::Member) => None,
    }
}

async fn said_view(api: &Api, company: &str, said: Option<String>) -> Response {
    // "Is live data on" knows the picked source (and its key) at once.
    crate::api::data_source::refresh_sources(&api.db, company).await;
    match view(api, company).await {
        Ok(mut v) => {
            if let Some(s) = said {
                v.insert("said".into(), json!(s));
            }
            Json(Value::Object(v)).into_response()
        }
        Err(e) => plain_error(e),
    }
}

/// JavaScript truthiness.
fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}
/// A value used as a property name (`obj[v]`): its string form.
fn js_key(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(a) => a
            .iter()
            .map(|x| {
                if x.is_null() {
                    String::new()
                } else {
                    js_key(x)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_owners_and_admins_change_it_whatever_the_sign_in() {
        use gtm_auth::member::Role as M;
        assert_eq!(post_role(Role::Owner, None), Some(Role::Owner));
        assert_eq!(post_role(Role::Owner, Some(M::Admin)), Some(Role::Owner));
        assert_eq!(post_role(Role::Owner, Some(M::Owner)), Some(Role::Owner));
        // Another sign-in stands a member in as an owner: the member's own role refuses it (and with it the
        // install-admin rule for a private Crawl4AI address).
        assert_eq!(post_role(Role::Owner, Some(M::Member)), None);
    }
    #[test]
    fn values_as_property_names() {
        assert_eq!(js_key(&json!(["pages"])), "pages");
        assert_eq!(js_key(&json!(1)), "1");
        assert_eq!(js_key(&json!({})), "[object Object]");
        assert!(truthy(Some(&json!("x"))) && !truthy(Some(&json!(""))));
    }
}
