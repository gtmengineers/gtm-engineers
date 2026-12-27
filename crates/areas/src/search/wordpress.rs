//! Publishing an approved page to the customer's own WordPress as a draft post (the app's
//! `pipeline/search/wordpress.ts`). They sign in with a WordPress application password, kept sealed (AES-256-GCM) per
//! company in `company_state` key `search_wordpress` (never one /api/state serves). Only the site, the username and the
//! password's last four characters reach the browser. We create a draft and never publish it.
//! REST API: GET /wp-json/wp/v2/users/me?context=edit checks the sign-in; POST /wp-json/wp/v2/posts makes the draft.

use super::{Search, gsc::ToolError};
use crate::toolkit::js;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};

/// The WordPress sealing keys (sealed secrets v2 from GEN_KEYS_SECRET, X_TOKEN_KEY or SEAL_MASTER_KEY; the old
/// `dev-only` key only opens values saved before). Not ready in a live app with none of them set.
fn keys() -> gtm_auth::sealed::Keys {
    gtm_auth::sealed::Keys::from_env(gtm_auth::sealed::Purpose::Wp)
}
/// What a company's WordPress password seal is tied to.
fn ctx(company: &str) -> String {
    format!("company_state|{company}|search_wordpress")
}
fn seal(company: &str, v: &str) -> Result<String, ToolError> {
    keys()
        .seal(&ctx(company), v.as_bytes())
        .map_err(|e| match e {
            gtm_auth::sealed::SealError::NotSetUp => ToolError::new(
                "not_configured",
                "WordPress sign-ins can't be saved yet. Try again later",
            ),
            gtm_auth::sealed::SealError::Failed => ToolError::new("refused", "Couldn't save that"),
        })
}
fn unseal(company: &str, s: &str) -> Result<String, ToolError> {
    keys()
        .open_text(&ctx(company), s)
        .ok_or_else(|| ToolError::new("refused", "Connect WordPress again"))
}

async fn saved(s: &Search, company: &str) -> Option<Value> {
    sqlx::query_scalar::<_, Value>(
        "select doc from company_state where company_id = $1 and key = 'search_wordpress'",
    )
    .bind(company)
    .fetch_optional(&s.db)
    .await
    .ok()
    .flatten()
}
async fn put(s: &Search, company: &str, v: Option<&Value>) -> Result<(), sqlx::Error> {
    match v {
        None => {
            sqlx::query(
                "delete from company_state where company_id = $1 and key = 'search_wordpress'",
            )
            .bind(company)
            .execute(&s.db)
            .await?;
        }
        Some(v) => {
            sqlx::query("insert into company_state (company_id, key, doc, updated_by) values ($1, 'search_wordpress', $2::jsonb, 'search') on conflict (company_id, key) do update set doc = excluded.doc, version = company_state.version + 1, updated_at = now()")
                .bind(company)
                .bind(v.to_string())
                .execute(&s.db)
                .await?;
        }
    }
    Ok(())
}

/// "https://blog.acme.com/" from whatever was typed ("acme.com/blog", "http://…"). Only https, never a private
/// address.
pub fn site_url(input: &str) -> Option<String> {
    let mut t = js::trim(input).to_owned();
    if t.is_empty() {
        return None;
    }
    let lower = t.to_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        t = format!("https://{t}");
    }
    let u = url::Url::parse(&t).ok()?;
    if u.scheme() != "https" || !u.username().is_empty() || u.password().is_some() {
        return None;
    }
    let h = u.host_str()?.to_lowercase();
    let private = regex::Regex::new(r"^(localhost|127\.|10\.|192\.168\.|169\.254\.|0\.)")
        .expect("re")
        .is_match(&h)
        || regex::Regex::new(r"^172\.(1[6-9]|2\d|3[01])\.")
            .expect("re")
            .is_match(&h);
    if !h.contains('.')
        || private
        || h.ends_with(".local")
        || h.ends_with(".internal")
        || h.starts_with('[')
    {
        return None;
    }
    let host = match u.port() {
        Some(p) => format!("{h}:{p}"),
        None => h,
    };
    let path = regex::Regex::new(r"/wp-(admin|json).*$")
        .expect("re")
        .replace(u.path(), "");
    Some(format!("https://{host}{}/", path.trim_end_matches('/')))
}
fn auth(user: &str, pass: &str) -> String {
    let p: String = pass.split_whitespace().collect();
    format!("Basic {}", STANDARD.encode(format!("{user}:{p}")))
}
async fn wp(
    site: &str,
    path: &str,
    user: &str,
    pass: &str,
    body: Option<&Value>,
) -> Result<(u16, Value), ToolError> {
    let c = gtm_providers::http_builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|_| {
            ToolError::new(
                "refused",
                "Couldn't reach your WordPress site. Check the address",
            )
        })?;
    let url = format!("{site}wp-json/wp/v2/{path}");
    let mut r = if body.is_some() {
        c.post(&url)
    } else {
        c.get(&url)
    }
    .header("authorization", auth(user, pass))
    .header("accept", "application/json");
    if let Some(b) = body {
        r = r.json(b);
    }
    let writes = body.is_some();
    let res = r.send().await.map_err(|e| {
        ToolError::new(
            if writes && !e.is_connect() {
                "unsure"
            } else {
                "refused"
            },
            "Couldn't reach your WordPress site. Check the address",
        )
    })?;
    let status = res.status().as_u16();
    if res.status().is_redirection() {
        return Err(ToolError::new(
            "refused",
            "Couldn't reach your WordPress site. Check the address",
        ));
    }
    let json = res.json::<Value>().await.unwrap_or(Value::Null);
    Ok((status, json))
}
fn why(status: u16, json: &Value) -> String {
    match status {
        401 | 403 => "WordPress didn't accept that username and application password".into(),
        404 => "That site doesn't answer like WordPress. Check the address (and that its REST API is on)".into(),
        _ => {
            let m = json["message"]
                .as_str()
                .filter(|m| !m.is_empty())
                .map(|m| format!(": {}", js::slice(m, 120)))
                .unwrap_or_default();
            format!("WordPress said no ({status}{m})")
        }
    }
}

/// What the browser may see: `{ site, user, last4, at }`, or null.
pub async fn status(s: &Search, company: &str) -> Value {
    match saved(s, company).await {
        Some(v) if v.is_object() => {
            json!({ "site": v["site"], "user": v["user"], "last4": v["last4"], "at": v["at"] })
        }
        _ => Value::Null,
    }
}

/// Check the sign-in (it must be able to write posts), then keep it sealed.
pub async fn connect(
    s: &Search,
    company: &str,
    site: &str,
    user: &str,
    password: &str,
) -> Result<Value, ToolError> {
    let site = site_url(site);
    let user = js::slice(js::trim(user), 100);
    let pass: String = password.split_whitespace().collect();
    let Some(site) = site else {
        return Err(ToolError::new(
            "refused",
            "Type your WordPress site's address, like https://yoursite.com",
        ));
    };
    if user.is_empty() || pass.encode_utf16().count() < 16 {
        return Err(ToolError::new(
            "refused",
            "Type your WordPress username and an application password (24 letters)",
        ));
    }
    let (st, me) = wp(&site, "users/me?context=edit", &user, &pass, None).await?;
    if st != 200 {
        return Err(ToolError::new("refused", why(st, &me)));
    }
    if let Some(caps) = me["capabilities"].as_object()
        && !caps.is_empty()
        && !js::truthy(&caps.get("edit_posts").cloned().unwrap_or(Value::Null))
    {
        return Err(ToolError::new(
            "refused",
            "That WordPress user can't write posts. Use an Author, Editor or Administrator",
        ));
    }
    let at = js::iso(chrono::Utc::now().timestamp_millis() as f64).unwrap_or_default();
    let last4: String = {
        let c: Vec<char> = pass.chars().collect();
        c[c.len().saturating_sub(4)..].iter().collect()
    };
    let v = json!({ "site": site, "user": user, "sealed": seal(company, &pass)?, "last4": last4, "at": at });
    put(s, company, Some(&v))
        .await
        .map_err(|e| ToolError::new("refused", e.to_string()))?;
    Ok(json!({ "site": site, "user": user, "last4": last4, "at": at }))
}
pub async fn disconnect(s: &Search, company: &str) -> Result<(), sqlx::Error> {
    put(s, company, None).await
}

/// Our draft with this slug, after its answer was lost (not one of `known`, made before).
pub async fn find_draft(
    s: &Search,
    company: &str,
    slug: &str,
    known: &[String],
) -> Result<Option<Value>, ToolError> {
    let Some(v) = saved(s, company).await.filter(Value::is_object) else {
        return Err(ToolError::new("not_connected", "Connect WordPress first"));
    };
    let site = v["site"].as_str().unwrap_or("").to_owned();
    let pass = unseal(company, v["sealed"].as_str().unwrap_or(""))?;
    let q = url::form_urlencoded::byte_serialize(slug.as_bytes()).collect::<String>();
    let (st, r) = wp(
        &site,
        &format!(
            "posts?slug={q}&status=draft,publish,pending,future,private&context=edit&per_page=20"
        ),
        v["user"].as_str().unwrap_or(""),
        &pass,
        None,
    )
    .await?;
    let (200, Some(list)) = (st, r.as_array()) else {
        return Err(ToolError::new("unsure", "WordPress didn't list its drafts"));
    };
    Ok(list
        .iter()
        .find(|p| !known.contains(&js::string(&p["id"])))
        .map(|p| {
            let id = js::string(&p["id"]);
            json!({ "kind": "wordpress", "postId": p["id"], "editUrl": format!("{site}wp-admin/post.php?post={id}&action=edit"),
                    "link": p["link"].as_str().unwrap_or(""), "slug": slug })
        }))
}

/// The page as a WordPress draft post. Never published by us.
pub async fn create_draft(
    s: &Search,
    company: &str,
    title: &str,
    html: &str,
    slug: &str,
    excerpt: &str,
) -> Result<Value, ToolError> {
    let Some(v) = saved(s, company).await.filter(Value::is_object) else {
        return Err(ToolError::new(
            "not_connected",
            "Connect WordPress first, in Search › Settings › Publishing",
        ));
    };
    let site = v["site"].as_str().unwrap_or("").to_owned();
    let pass = unseal(company, v["sealed"].as_str().unwrap_or(""))?;
    let body = json!({ "title": title, "content": html, "slug": slug, "excerpt": excerpt, "status": "draft" });
    let (st, r) = wp(
        &site,
        "posts",
        v["user"].as_str().unwrap_or(""),
        &pass,
        Some(&body),
    )
    .await?;
    if st != 201 && st != 200 {
        let mut e = ToolError::new(
            if st == 401 || st == 403 {
                "no_access"
            } else if st >= 500 || st == 408 {
                "unsure"
            } else {
                "refused"
            },
            why(st, &r),
        );
        e.detail = Some(js::slice(&r.to_string(), 300));
        return Err(e);
    }
    let id = js::to_number(&r["id"]);
    if !id.is_finite() || id <= 0. {
        return Err(ToolError::new(
            "unsure",
            "WordPress didn't confirm the draft",
        ));
    }
    let got_slug = r["slug"].as_str().filter(|x| !x.is_empty()).unwrap_or(slug);
    Ok(json!({
        "kind": "wordpress", "postId": js::jnum(id), "editUrl": format!("{site}wp-admin/post.php?post={id}&action=edit"),
        "link": match &r["link"] { Value::Null => String::new(), l => js::string(l) }, "slug": got_slug,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn site_addresses() {
        assert_eq!(
            site_url("acme.com/blog").as_deref(),
            Some("https://acme.com/blog/")
        );
        assert_eq!(
            site_url("https://Blog.Acme.com/wp-admin/x").as_deref(),
            Some("https://blog.acme.com/")
        );
        assert_eq!(site_url("http://acme.com"), None);
        assert_eq!(site_url("localhost:8080"), None);
        assert_eq!(site_url("10.0.0.1"), None);
        assert_eq!(site_url(""), None);
    }
}
