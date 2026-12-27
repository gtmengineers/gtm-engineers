//! Serving hosted pages (Node `pipeline/abm-lp/serve.ts`): the brand, the HTML for one request (previews), where a
//! request lands, the customer's subdomain or site path, and form fills. Live views go through `snapshot`.

use super::base::{self, js_str, truthy};
use super::pages;
use super::{Lp, LpError, R, iso};
use gtm_db::effects::{self, Act, Fail, Key, Who};
use gtm_lp_render as L;
use serde_json::{Map, Value, json};
use sqlx::Row;
use std::collections::HashMap;
use std::sync::Mutex;

/// In-process state, shared by every clone of `Lp` (Node keeps the same in module globals).
#[derive(Default)]
pub struct Memory {
    /// Compiled snapshots by page id (snapshot.rs), and `host|slug` → page id.
    pub snapshots: Mutex<HashMap<String, (i64, Option<Value>)>>,
    pub hosts: Mutex<HashMap<String, (i64, Option<String>)>>,
    /// Buffered view events (views.rs).
    pub views: Mutex<Vec<Value>>,
    /// Published ebook editions (proof.rs), by `asset|edition`.
    pub editions: Mutex<HashMap<String, (i64, Option<Value>)>>,
    /// Link-preview pictures (share.rs): drawn keys, and bytes read.
    pub shares: Mutex<HashMap<String, Vec<u8>>>,
    /// `/lp-site/<host>/_lp/ping`: (at ms, ok) per host.
    pub pings: Mutex<HashMap<String, (i64, bool)>>,
    /// Make/change jobs (make.rs): a wake-up per job id.
    pub jobs: tokio::sync::Notify,
    /// Anything else a module keeps per process, by name.
    pub other: Mutex<HashMap<String, Value>>,
}

// ---- brand -------------------------------------------------------------------------------------------------------------
/// The brand pages draw with (Node `brandOf`).
pub async fn brand_of(lp: &Lp, company: &str) -> Value {
    let g = base::gtm_doc(&lp.db, company).await;
    let b = &g["creatives"]["brand"];
    let name = if truthy(&b["logoText"]) {
        b["logoText"].clone()
    } else {
        let brain = base::brain_of(&lp.db, company).await;
        if truthy(&brain["company"]) {
            brain["company"].clone()
        } else {
            let ws: Option<String> =
                sqlx::query_scalar("select name from workspaces where id::text = $1")
                    .bind(company)
                    .fetch_optional(&lp.db)
                    .await
                    .ok()
                    .flatten();
            json!(ws.filter(|n| !n.is_empty()).unwrap_or_default())
        }
    };
    let origin = lp.origin();
    let public = |f: &Value, u: &Value| -> Option<String> {
        match (
            f.as_str().filter(|s| !s.is_empty()),
            u.as_str().filter(|s| !s.is_empty()),
        ) {
            (Some(f), _) => Some(format!("{origin}/api/brand/logo/public?k={}", enc(f))),
            (None, Some(u)) => Some(u.to_owned()),
            _ => None,
        }
    };
    let logo = public(&b["logoFile"], &b["logoUrl"]);
    let dark = public(&b["logoDarkFile"], &b["logoDarkUrl"]);
    let mut o = Map::new();
    o.insert("name".into(), name);
    if let Some(l) = &logo {
        o.insert("logoUrl".into(), json!(l));
    }
    if let Some(d) = dark.filter(|d| Some(d) != logo.as_ref()) {
        o.insert("logoDarkUrl".into(), json!(d));
    }
    o.insert(
        "colors".into(),
        if b["colors"].is_array() {
            b["colors"].clone()
        } else {
            json!([])
        },
    );
    o.insert(
        "fonts".into(),
        if truthy(&b["fonts"]["head"]) {
            b["fonts"].clone()
        } else {
            json!({ "head": "Inter", "body": "Inter" })
        },
    );
    Value::Object(o)
}
/// JS `encodeURIComponent`.
pub fn enc(s: &str) -> String {
    const KEEP: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'!')
        .remove(b'~')
        .remove(b'*')
        .remove(b'\'')
        .remove(b'(')
        .remove(b')');
    percent_encoding::utf8_percent_encode(s, KEEP).to_string()
}
async fn tag_src(lp: &Lp, company: &str) -> Option<String> {
    let t = base::get_tag(&lp.db, company).await.ok()?;
    Some(format!(
        "{}/api/abm/tag/js?k={}",
        lp.origin(),
        enc(&js_str(&t["key"]))
    ))
}

/// Options for one request's HTML (Node `htmlFor` / `resolvedHtml`).
#[derive(Default, Clone)]
pub struct HtmlOpts {
    pub token: Option<String>,
    pub account_id: Option<String>,
    pub preview: bool,
    pub sent: bool,
    pub form_action: String,
    /// Visitor facts for "Preview as" (`industry`, `size`, `title`, `country`, `utm`…).
    pub visitor: Value,
    pub version: Option<String>,
    pub highlight: bool,
}
pub async fn html_for(lp: &Lp, company: &str, page: &Value, o: &HtmlOpts) -> R<Option<String>> {
    Ok(resolved_html(lp, company, page, o).await?.map(|x| x.0))
}
/// The HTML and how the version was picked, or None (not live and not a preview).
pub async fn resolved_html(
    lp: &Lp,
    company: &str,
    page: &Value,
    o: &HtmlOpts,
) -> R<Option<(String, Value)>> {
    if !o.preview && page["status"] != "live" {
        return Ok(None);
    }
    let account_id = match (&o.account_id, &o.token) {
        (Some(a), _) => Some(a.clone()),
        (None, Some(t)) => base::resolve_token(&lp.db, &lp.env.tag_secret, company, t).await?,
        _ => None,
    };
    let page_id = js_str(&page["id"]);
    let accs = pages::accounts_of(lp, company).await?;
    let cps = if account_id.is_some() {
        pages::list_versions(lp, company, &page_id).await?
    } else {
        vec![]
    };
    let brand = brand_of(lp, company).await;
    let tag = if o.preview {
        None
    } else {
        tag_src(lp, company).await
    };
    let mut company_pages = Map::new();
    for v in cps
        .into_iter()
        .filter(|v| v["accountId"].as_str() == account_id.as_deref())
    {
        company_pages.insert(js_str(&v["accountId"]), v);
    }
    let proof = super::proof::usable_proof(lp, company)
        .await
        .unwrap_or(json!({}));
    let books = super::proof::list_ebooks(lp, company)
        .await
        .unwrap_or_default();
    let ebooks: Map<String, Value> = books.into_iter().map(|e| (js_str(&e["id"]), e)).collect();
    let mut visitor = if o.visitor.is_object() {
        o.visitor.clone()
    } else {
        json!({})
    };
    if let Some(a) = &account_id {
        visitor["accountId"] = json!(a);
    }
    let version = o
        .version
        .clone()
        .map(Value::from)
        .unwrap_or_else(|| visitor["version"].clone());
    if !version.is_null() {
        visitor["version"] = version;
    }
    let mut ctx = json!({ "accounts": accs.iter().map(pages::to_audience).collect::<Vec<_>>(), "companyPages": company_pages, "fill": false, "proof": proof, "ebooks": ebooks });
    if o.preview {
        ctx["preview"] = json!(true);
    }
    let r = L::versions::resolve(page, &visitor, &ctx);
    let what = match r["kind"].as_str() {
        Some("company") => js_str(&r["why"]),
        Some("audience") => format!(
            "{} version · {}",
            js_str(&r["version"]["name"]),
            js_str(&r["why"])
        ),
        _ => "the version everyone else sees".into(),
    };
    let mut hidden = json!({ "p": page_id, "v": r["versionId"] });
    if let Some(t) = &o.token {
        hidden["a"] = json!(t);
    }
    let mut form = json!({ "action": o.form_action, "hidden": hidden });
    if o.sent {
        form["sent"] = json!(true);
    }
    let mut opts = json!({ "form": form });
    if let Some(t) = tag {
        opts["tagSrc"] = json!(t);
    }
    if o.highlight {
        opts["highlight"] = json!(true);
    }
    if o.preview {
        opts["previewBar"] = json!(format!(
            "Preview · {} · {what}",
            if page["status"] == "live" {
                "live"
            } else {
                "not live yet"
            }
        ));
    }
    let html = L::render::page_document(page, &r, &brand, &opts);
    Ok(Some((html, r)))
}

// ---- where a request lands ---------------------------------------------------------------------------------------------
pub async fn company_by_host(lp: &Lp, host: &str) -> R<Option<String>> {
    Ok(sqlx::query_scalar(
        "select company_id from abm_lp_domains where host = $1 and status = 'active'",
    )
    .bind(host.to_lowercase())
    .fetch_optional(&lp.db)
    .await?)
}
pub async fn page_by_slug(lp: &Lp, company: &str, slug: &str) -> R<Option<Value>> {
    let id: Option<String> =
        // The address visitors know: the published copy's while the page has unpublished edits.
        sqlx::query_scalar(
            "select id from abm_lp_pages where company_id = $1 and coalesce(doc->'published'->>'slug', slug) = $2",
        )
        .bind(company)
        .bind(slug)
        .fetch_optional(&lp.db)
        .await?;
    match id {
        Some(id) => Ok(Some(gtm_lp_render::lp::as_live(
            &pages::get_page(lp, company, &id).await?,
        ))),
        None => Ok(None),
    }
}
pub async fn page_by_id(lp: &Lp, id: &str) -> R<Option<(String, Value)>> {
    let c: Option<String> = sqlx::query_scalar("select company_id from abm_lp_pages where id = $1")
        .bind(id)
        .fetch_optional(&lp.db)
        .await?;
    match c {
        Some(c) => {
            let p = pages::get_page(lp, &c, id).await?;
            Ok(Some((c, p)))
        }
        None => Ok(None),
    }
}

// ---- links per company ---------------------------------------------------------------------------------------------------
/// The customer's subdomain or site path, and its state (Node `domainOf`).
pub async fn domain_of(lp: &Lp, company: &str) -> R<Value> {
    let r = sqlx::query("select host, path, status, cert, error, checked_at from abm_lp_domains where company_id = $1")
        .bind(company)
        .fetch_optional(&lp.db)
        .await?;
    let Some(r) = r else { return Ok(Value::Null) };
    let host: String = r.get("host");
    let path: Option<String> = r.get("path");
    let checked: Option<chrono::DateTime<chrono::Utc>> = r.get("checked_at");
    let mut o = json!({ "host": host, "path": path.clone().unwrap_or_default(), "status": r.get::<Option<String>, _>("status"), "cert": r.get::<Option<String>, _>("cert"),
        "error": r.get::<Option<String>, _>("error"), "checkedAt": checked.map(iso), "target": target(lp) });
    if path.as_deref().is_some_and(|p| !p.is_empty()) {
        o["proxy"] = json!(L::seo::proxy_base(&target(lp), &host));
    }
    Ok(o)
}
/// The customer's site when it's active (Null = pages live on our address).
pub fn site_of(d: &Value) -> Value {
    if d["status"] == "active" {
        json!({ "host": d["host"], "prefix": if d["path"].is_null() { json!("") } else { d["path"].clone() } })
    } else {
        Value::Null
    }
}
/// The page's address: their subdomain or their site's path when connected, else ours.
pub async fn base_url(lp: &Lp, company: &str, page: &Value) -> R<String> {
    if truthy(&page["site"]) {
        return Ok(js_str(&page["site"]["url"]));
    }
    let s = site_of(&domain_of(lp, company).await?);
    Ok(if s.is_null() {
        format!("{}/lp/{}", lp.origin(), js_str(&page["id"]))
    } else {
        L::seo::page_url(&s, &js_str(&page["slug"]))
    })
}

// ---- the subdomain ------------------------------------------------------------------------------------------------------
/// Where a subdomain's CNAME must point (Node `TARGET()`): LP_CNAME_TARGET, else the public address's host.
pub fn target(lp: &Lp) -> String {
    lp.env
        .cname_target
        .clone()
        .unwrap_or_else(|| crate::b::urls::host_of(&crate::b::urls::public_url()))
}
/// What `/_lp/ping` answers for a host.
pub fn ping_text(host: &str) -> String {
    format!("lp-ok {host}")
}
fn sub_ok(host: &str) -> bool {
    let p: Vec<&str> = host.split('.').collect();
    p.len() >= 3
        && p.iter().all(|x| {
            !x.is_empty()
                && x.bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
}
/// Set the subdomain (or a site path) and check it (Node `setDomain`).
pub async fn set_domain(
    lp: &Lp,
    company: &str,
    host_in: &str,
    path_in: Option<&str>,
    path_mode: bool,
) -> R<Value> {
    static SCHEME: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"(?i)^https?://").expect("re"));
    let raw = SCHEME
        .replace(host_in.trim(), "")
        .trim_end_matches('/')
        .to_owned();
    let path_part = path_in
        .map(|p| format!("/{}", p.trim_start_matches('/')))
        .unwrap_or_default();
    let at = L::seo::parse_site_address(&format!("{raw}{path_part}"));
    let wants_path =
        path_mode || !path_in.unwrap_or("").replace('/', "").trim().is_empty() || raw.contains('/');
    let prefix = at
        .as_ref()
        .map(|a| js_str(&a["prefix"]))
        .unwrap_or_default();
    if wants_path && prefix.is_empty() {
        return Err(LpError::new(
            400,
            "Use your site and a path, like yoursite.com/resources",
        ));
    }
    let host = if wants_path {
        at.as_ref().map(|a| js_str(&a["host"])).unwrap_or_default()
    } else {
        base::tag_norm_domain(host_in)
    };
    let path = if wants_path { prefix } else { String::new() };
    if !wants_path && !sub_ok(&host) {
        return Err(LpError::new(400, "Use a subdomain, like go.yoursite.com"));
    }
    // Not this install's own addresses (the app's and the public one).
    let (app, public) = (
        crate::b::urls::host_of(&crate::b::urls::app_url()),
        crate::b::urls::host_of(&crate::b::urls::public_url()),
    );
    if host == target(lp) || host == app || host == public {
        return Err(LpError::new(400, "Use your own site’s address"));
    }
    let taken: Option<String> =
        sqlx::query_scalar("select company_id from abm_lp_domains where host = $1")
            .bind(&host)
            .fetch_optional(&lp.db)
            .await?;
    if taken.is_some_and(|t| t != company) {
        return Err(LpError::new(
            409,
            "That address is used by another workspace",
        ));
    }
    sqlx::query("insert into abm_lp_domains (company_id, host, path, status, cert) values ($1, $2, $3, 'waiting', 'none')
    on conflict (company_id) do update set host = excluded.host, path = excluded.path, status = 'waiting', cert = 'none', error = null, checked_at = null")
        .bind(company)
        .bind(&host)
        .bind(&path)
        .execute(&lp.db)
        .await?;
    check_domain(lp, company).await
}
async fn check_path(lp: &Lp, host: &str, path: &str) -> (bool, Option<String>) {
    let url = format!("https://{host}{path}/_lp/ping");
    let got = super::fetch_text(lp, &url).await;
    if got.as_deref().map(str::trim) == Some(ping_text(host).as_str()) {
        return (true, None);
    }
    (
        false,
        Some(match got {
            Some(_) => format!(
                "{host}{path} doesn’t reach us yet. Add the rule below on your site, then check again."
            ),
            None => format!("We couldn’t open {host}{path}. Check the address, then check again."),
        }),
    )
}
/// Is the record in place? When it is: active, the certificate asked for, the tag allowed there (Node `checkDomain`).
pub async fn check_domain(lp: &Lp, company: &str) -> R<Value> {
    let d = domain_of(lp, company).await?;
    if d.is_null() {
        return Err(LpError::new(404, "Add your subdomain first"));
    }
    let host = js_str(&d["host"]);
    let path = js_str(&d["path"]);
    let mut cert = js_str(&d["cert"]);
    let (ok, error) = if !path.is_empty() {
        let (ok, e) = check_path(lp, &host, &path).await;
        if ok {
            cert = "issued".into();
        }
        (ok, e)
    } else {
        let t = target(lp);
        let (ok, e) = match super::resolve_cname(lp, &host).await {
            Ok(cs) => {
                let ok = cs
                    .iter()
                    .any(|c| c.trim_end_matches('.').to_lowercase() == t);
                (
                    ok,
                    (!ok).then(|| format!("The record points somewhere else. Point it to {t}.")),
                )
            }
            Err(()) => (
                false,
                Some(format!(
                    "No record found yet. Add a CNAME for {host} pointing to {t}. It can take up to an hour to show."
                )),
            ),
        };
        if ok {
            cert = cert_now(lp, &host, &cert).await;
        }
        (ok, e)
    };
    sqlx::query("update abm_lp_domains set status = $2, cert = $3, error = $4, checked_at = now() where company_id = $1")
        .bind(company)
        .bind(if ok { "active" } else { "waiting" })
        .bind(&cert)
        .bind(&error)
        .execute(&lp.db)
        .await?;
    if ok && d["status"] != "active" {
        super::refresh::start_refresh(lp, json!({ "companyId": company, "what": "domain" })).await;
    }
    if ok {
        let t = base::get_tag(&lp.db, company).await?;
        let ds: Vec<String> = t["domains"]
            .as_array()
            .into_iter()
            .flatten()
            .map(js_str)
            .collect();
        if !ds
            .iter()
            .any(|x| host == *x || host.ends_with(&format!(".{x}")))
        {
            let mut n = ds.clone();
            n.push(host.clone());
            n.truncate(10);
            base::save_tag_domains(&lp.db, company, &n).await?;
        }
    }
    domain_of(lp, company).await
}
async fn cf_api(lp: &Lp, path: &str, method: &str, body: Option<Value>) -> Option<Value> {
    let (Some(token), Some(zone)) = (&lp.env.cf_token, &lp.env.cf_zone) else {
        return None;
    };
    let c = gtm_providers::http();
    let url = format!("https://api.cloudflare.com/client/v4/zones/{zone}{path}");
    let mut req = match method {
        "POST" => c.post(&url),
        "DELETE" => c.delete(&url),
        _ => c.get(&url),
    }
    .bearer_auth(token)
    .header("content-type", "application/json");
    if let Some(b) = body {
        req = req.body(b.to_string());
    }
    req.send().await.ok()?.json().await.ok()
}
async fn request_cert(lp: &Lp, host: &str) -> String {
    if lp.env.cf_token.is_none() || lp.env.cf_zone.is_none() {
        return "manual".into();
    }
    let found = cf_api(
        lp,
        &format!("/custom_hostnames?hostname={}", enc(host)),
        "GET",
        None,
    )
    .await;
    let cur = found
        .as_ref()
        .map(|f| f["result"][0].clone())
        .filter(|c| !c.is_null());
    let made = if cur.is_some() {
        None
    } else {
        cf_api(lp, "/custom_hostnames", "POST", Some(json!({ "hostname": host, "ssl": { "method": "http", "type": "dv", "settings": { "min_tls_version": "1.2" } } }))).await
    };
    let j = cur
        .or_else(|| made.as_ref().map(|m| m["result"].clone()))
        .unwrap_or(Value::Null);
    if !truthy(&j["id"]) {
        eprintln!("lp cert {host} no id");
    }
    if j["ssl"]["status"] == "active" {
        "issued".into()
    } else if truthy(&j["id"]) {
        "pending".into()
    } else {
        "manual".into()
    }
}
async fn cert_now(lp: &Lp, host: &str, cur: &str) -> String {
    let cf = lp.env.cf_token.is_some() && lp.env.cf_zone.is_some();
    if cur == "pending" || cur == "none" || (cur == "manual" && cf) {
        request_cert(lp, host).await
    } else {
        cur.to_owned()
    }
}
pub async fn remove_domain(lp: &Lp, company: &str) -> R<()> {
    let d = domain_of(lp, company).await?;
    if !d.is_null() && js_str(&d["path"]).is_empty() {
        let host = js_str(&d["host"]);
        if let Some(j) = cf_api(
            lp,
            &format!("/custom_hostnames?hostname={}", enc(&host)),
            "GET",
            None,
        )
        .await
            && let Some(id) = j["result"][0]["id"].as_str()
        {
            let _ = cf_api(lp, &format!("/custom_hostnames/{id}"), "DELETE", None).await;
        }
    }
    sqlx::query("delete from abm_lp_domains where company_id = $1")
        .bind(company)
        .execute(&lp.db)
        .await?;
    Ok(())
}

// ---- form fills ----------------------------------------------------------------------------------------------------------
/// How many fills go straight on (to the CRM): per network and page (10 minutes), per network across the company's
/// pages (an hour), and per page from everyone (a minute). Past these a fill is still saved, and waits for a person to
/// check it: six colleagues behind one office address are six leads. (window ms, most)
pub const FORM_LIMITS: [(i64, i64); 3] = [(600_000, 5), (3_600_000, 30), (60_000, 60)];
/// Past these it's a flood: not saved, and the visitor is told to try again. Per network and page, and per page.
pub const FORM_FLOOD: [i64; 2] = [300, 1500];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fill {
    Fine,
    Check,
    Flood,
}
/// How busy the form is with this fill (counted either way). With no address only the per-page counts apply.
pub async fn form_load(lp: &Lp, company: &str, page_id: &str, ip: &str) -> Fill {
    use super::recognize::count_in;
    let [(w1, m1), (w2, m2), (w3, m3)] = FORM_LIMITS;
    let mut check = false;
    let mut flood = false;
    if !ip.is_empty() {
        let day = chrono::Utc::now().format("%Y-%m-%d").to_string();
        let net = base::ip_hash(&lp.env.tag_secret, ip, company, &day);
        let here = count_in(lp, &format!("lp-form:{page_id}:{net}"), w1).await;
        let all = count_in(lp, &format!("lp-form-net:{company}:{net}"), w2).await;
        check = here > m1 || all > m2;
        flood = here > FORM_FLOOD[0];
    }
    let page = count_in(lp, &format!("lp-form:{page_id}"), w3).await;
    if flood || page > FORM_FLOOD[1] {
        Fill::Flood
    } else if check || page > m3 {
        Fill::Check
    } else {
        Fill::Fine
    }
}

/// A visitor's form: kept, counted, sent to HubSpot as a contact (Node `submitForm`). `form` is the posted fields;
/// `ip` the visitor's address for the rate limits (empty when the caller can't tell). An error means nothing was saved:
/// the visitor must not see "sent".
pub async fn submit_form(
    lp: &Lp,
    company: &str,
    page: &Value,
    form: &[(String, String)],
    ip: &str,
) -> R<Value> {
    let get = |k: &str| form.iter().find(|(x, _)| x == k).map(|(_, v)| v.as_str());
    if get("website").is_some_and(|w| !w.is_empty()) {
        return Ok(json!({ "ok": true, "spam": true }));
    }
    let load = form_load(lp, company, &js_str(&page["id"]), ip).await;
    if load == Fill::Flood {
        return Err(LpError::new(
            429,
            "Too many forms are coming in right now. Try again in a few minutes.",
        ));
    }
    let check = load == Fill::Check;
    let mut data: Vec<(String, String)> = vec![];
    for (k, v) in form {
        let ok = !["p", "a", "v", "h", "w", "website"].contains(&k.as_str())
            && (1..=40).contains(&k.len())
            && k.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_');
        if ok {
            let v = v.clone();
            if let Some(x) = data.iter_mut().find(|x| x.0 == *k) {
                x.1 = v;
            } else {
                data.push((k.clone(), v));
            }
        }
    }
    let email = data
        .iter()
        .find(|(k, _)| k.contains("email"))
        .map(|x| x.1.clone())
        .unwrap_or_default();
    static EM: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"^[^\s@]+@[^\s@]+\.[^\s@]+$").expect("re"));
    if data.iter().any(|(k, _)| k.contains("email")) && !EM.is_match(&email) {
        return Err(LpError::new(400, "Enter a work email"));
    }
    let account = match get("a").filter(|a| !a.is_empty()) {
        Some(t) => base::resolve_token(&lp.db, &lp.env.tag_secret, company, t).await?,
        None => None,
    };
    let id = base::new_id("lf");
    let data_v = Value::Object(data.iter().map(|(k, v)| (k.clone(), json!(v))).collect());
    let page_id = js_str(&page["id"]);
    sqlx::query("insert into abm_lp_forms (id, company_id, page_id, account_id, data, hubspot) values ($1, $2, $3, $4, $5::jsonb, $6)")
        .bind(&id)
        .bind(company)
        .bind(&page_id)
        .bind(&account)
        .bind(&data_v)
        .bind(if check { "held" } else { "queued" })
        .execute(&lp.db)
        .await?;
    let v = get("v").unwrap_or("");
    let v_ok = (1..=60).contains(&v.len())
        && v.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b':' || c == b'-');
    let held = get("h") == Some("1");
    let mut ev = json!({ "companyId": company, "pageId": page_id, "versionId": if v_ok { v } else { "base" }, "holdout": held, "kind": "form" });
    if let Some(a) = &account {
        ev["accountId"] = json!(a);
    }
    if held
        && let Some(w) = get("w").filter(|w| {
            page["versions"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|x| x["id"] == json!(w))
        })
    {
        ev["wouldBe"] = json!(w);
    }
    super::views::record_view(lp, ev, None);
    if check {
        if let Err(e) = ask_held(lp, company, page).await {
            eprintln!("lp form held card {e}");
        }
        return Ok(json!({ "ok": true, "id": id, "held": true }));
    }
    // A durable job: a restart before it reaches their CRM doesn't lose the lead; the worker sends it on. Only ids and
    // the page name are saved with the job; the fill itself is read back from abm_lp_forms.
    if let Err(e) = crate::durable::start(
        &lp.db,
        "lp_form_crm",
        company,
        json!({ "formId": id, "pageName": js_str(&page["name"]) }),
        json!({}),
        None,
        form_crm_runner(lp.clone()),
    )
    .await
    {
        eprintln!("lp form crm start {e}");
    }
    Ok(json!({ "ok": true, "id": id }))
}
/// One card in Work for a page's fills that wait to be checked (held: saved, not sent on).
async fn ask_held(lp: &Lp, company: &str, page: &Value) -> Result<(), sqlx::Error> {
    let page_id = js_str(&page["id"]);
    let like = format!("form.held:{page_id}:%");
    let open: bool = sqlx::query_scalar(
        "select exists(select 1 from needs_attention where company_id::text = $1 and id like $2 and grp <> 'done')",
    )
    .bind(company)
    .bind(&like)
    .fetch_one(&lp.db)
    .await?;
    if open {
        return Ok(());
    }
    crate::sent::ask(
        &lp.db,
        company,
        &crate::sent::Ask {
            id: &format!(
                "form.held:{page_id}:{}",
                chrono::Utc::now().timestamp_millis()
            ),
            agent: "abm",
            title: &format!("Check the form fills on “{}”", js_str(&page["name"])),
            sub: "Many came in at once. They're saved, and wait for you before they go to your CRM",
            yes: (
                "They're real",
                "effects.allowCrm",
                json!({ "writes": [], "run": { "kind": "forms", "id": page_id } }),
                "Carrying on with them",
            ),
            other: (
                "Leave them out",
                "",
                Value::Null,
                "Saved, not sent to your CRM",
            ),
        },
    )
    .await
}
/// A person said a page's waiting fills are real: each goes on as usual.
pub async fn release_held(db: &sqlx::PgPool, company: &str, page: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "with f as (update abm_lp_forms set hubspot = 'queued' where company_id = $1 and page_id = $2 and hubspot = 'held' returning id, page_id)
         insert into durable_jobs (id, kind, owner, input, progress, beat)
           select gen_random_uuid()::text, 'lp_form_crm', $1, jsonb_build_object('formId', f.id, 'pageName', coalesce(p.doc->>'name', '')), '{}', now() - interval '1 hour'
             from f left join abm_lp_pages p on p.id = f.page_id",
    )
    .bind(company)
    .bind(page)
    .execute(db)
    .await?;
    Ok(())
}
/// Sends a fill to the company's CRM. Safe to run again: only a fill still queued is sent.
pub fn form_crm_runner(lp: Lp) -> crate::durable::Runner {
    crate::durable::runner(move |c: crate::durable::Ctx| {
        let lp = lp.clone();
        async move {
            let id = c.input["formId"].as_str().unwrap_or("").to_owned();
            let r: Option<(Value, String)> = sqlx::query_as(
                "select data, hubspot from abm_lp_forms where id = $1 and company_id = $2",
            )
            .bind(&id)
            .bind(&c.owner)
            .fetch_optional(&lp.db)
            .await
            .map_err(|e| format!("\u{0}{e}"))?;
            let Some((data, state)) = r else {
                return Ok(None);
            };
            if state != "queued" {
                return Ok(None);
            }
            let name = c.input["pageName"].as_str().unwrap_or("");
            if let Err(e) = send_to_hubspot(&lp, &c.owner, &id, &data, name).await {
                eprintln!("lp form hubspot {e}");
            }
            Ok(None)
        }
    })
}
async fn send_to_hubspot(lp: &Lp, company: &str, id: &str, data: &Value, page_name: &str) -> R<()> {
    let email = data
        .as_object()
        .into_iter()
        .flatten()
        .find(|(k, _)| k.contains("email"))
        .map(|(_, v)| js_str(v))
        .filter(|e| !e.is_empty());
    let set = |s: &'static str| async move {
        sqlx::query("update abm_lp_forms set hubspot = $2 where id = $1")
            .bind(id)
            .bind(s)
            .execute(&lp.db)
            .await
    };
    let Some(email) = email else {
        set("off").await?;
        return Ok(());
    };
    let pick = |k: &str| {
        if data[k].is_null() {
            None
        } else {
            Some(js_str(&data[k]))
        }
    };
    let args = json!({ "properties": { "email": email, "company": pick("company").unwrap_or_default(), "jobtitle": pick("job_title").or_else(|| pick("title")).unwrap_or_default(), "hs_lead_status": "NEW", "message": format!("From the page “{page_name}”") } });
    // Adding people to the CRM on the app's own needs a yes: the standing rule, or this one.
    let hash = Key::content_revision(&args);
    let on: bool = sqlx::query_scalar(
        "select exists(select 1 from connections where company_id::text = $1 and tool_key = 'hubspot' and status = 'active')",
    )
    .bind(company)
    .fetch_one(&lp.db)
    .await?;
    if !on {
        set("off").await?;
        return Ok(());
    }
    if !crate::sent::crm_allowed(&lp.db, company, &hash).await? {
        set("asked").await?;
        crate::sent::ask(
            &lp.db,
            company,
            &crate::sent::Ask {
                id: &format!("crm.write:form:{id}"),
                agent: "abm",
                title: &format!("Add {email} to HubSpot?"),
                sub: &format!("They filled the form on “{page_name}”"),
                yes: (
                    "Add to HubSpot",
                    "effects.allowCrm",
                    json!({ "writes": [hash], "run": { "kind": "form", "id": id } }),
                    "Adding to HubSpot",
                ),
                other: (
                    "Always add",
                    "effects.setRule",
                    json!({ "rule": crate::sent::CRM_RULE, "on": true, "run": { "kind": "form", "id": id } }),
                    "New ones are added from now on",
                ),
            },
        )
        .await?;
        return Ok(());
    }
    let a = effects::act(
        &lp.db,
        &Key::new(company, FORM_KIND, id, &hash),
        &Who::approval(None, crate::sent::CRM_RULE),
        &format!("{email} to HubSpot"),
        &args,
        |_| async {
            match base::exec(
                &lp.db,
                &lp.env.composio_base,
                company,
                "HUBSPOT_CREATE_CONTACT",
                "hubspot",
                &args,
            )
            .await
            {
                Ok(v) => Ok((v["id"].as_str().map(str::to_owned), v)),
                Err(base::ToolError::NotConnected(w)) => Err(Fail::Refused(format!("off:{w}"))),
                Err(base::ToolError::Failed(w)) => Err(Fail::from_text(w)),
            }
        },
    )
    .await?;
    match a {
        Act::Did(..) | Act::Already(_) => set("sent").await?,
        Act::Refused(w) if w.starts_with("off:") => set("off").await?,
        Act::Refused(_) => set("failed").await?,
        Act::Uncertain(_) => set("unknown").await?,
        Act::Busy => return Ok(()),
    };
    Ok(())
}
pub const FORM_KIND: &str = "hubspot.form";

/// A person said yes to adding a fill that waited: its worker picks it up within a minute.
pub async fn form_crm_again(
    db: &sqlx::PgPool,
    company: &str,
    form: &str,
) -> Result<(), sqlx::Error> {
    let name: Option<Option<String>> = sqlx::query_scalar(
        "update abm_lp_forms f set hubspot = 'queued' where f.id = $1 and f.company_id = $2 and f.hubspot in ('asked', 'unknown', 'failed')
           returning (select p.doc->>'name' from abm_lp_pages p where p.id = f.page_id)",
    )
    .bind(form)
    .bind(company)
    .fetch_optional(db)
    .await?;
    let Some(name) = name else { return Ok(()) };
    sqlx::query("insert into durable_jobs (id, kind, owner, input, progress, beat) values ($1, 'lp_form_crm', $2, $3, '{}', now() - interval '1 hour')")
        .bind(uuid::Uuid::new_v4().to_string())
        .bind(company)
        .bind(json!({ "formId": form, "pageName": name.unwrap_or_default() }))
        .execute(db)
        .await?;
    Ok(())
}
/// How many fills a page has.
pub async fn forms_count(lp: &Lp, company: &str, page_id: &str) -> R<i64> {
    Ok(sqlx::query_scalar(
        "select count(*) from abm_lp_forms where company_id = $1 and page_id = $2",
    )
    .bind(company)
    .bind(page_id)
    .fetch_one(&lp.db)
    .await?)
}

// ---- a page as HTML in the editor's call shape (Node `abm-lp/render.ts` renderPage) -----------------------------------------
/// `o`: `{ values, tagSrc?, formAction, hidden?, sent?, preview?, tags?, highlight?, ai? }` as Node's RenderOpts.
pub fn render_page(page: &Value, brand: &Value, o: &Value) -> String {
    let vals = o["values"].as_object().cloned().unwrap_or_default();
    let sections: Vec<Value> = page["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| {
            let pre = format!("{}.", js_str(&s["id"]));
            let mine: Vec<(&String, &Value)> = vals
                .iter()
                .filter(|(id, v)| **v != json!("") && id.starts_with(&pre))
                .collect();
            if mine.is_empty() {
                return s.clone();
            }
            let mut s = s.clone();
            for (id, v) in mine {
                s["f"][&id[pre.len()..]] = v.clone();
            }
            s
        })
        .collect();
    let personal = !vals.is_empty();
    let tags = o.get("tags").filter(|t| !t.is_null());
    let hero = sections.iter().find(|x| x["kind"] == "hero");
    let fill = |s: &Value| L::tags::fill_tags(&js_str(s), tags, false).text;
    let seo_t = fill(&page["seo"]["title"]);
    let title = match hero {
        Some(h) if personal || tags.is_some() => {
            let words: Vec<String> = [&h["f"]["headline"], &h["f"]["accent"]]
                .into_iter()
                .filter(|x| truthy(x))
                .map(js_str)
                .collect();
            let t = fill(&json!(words.join(" ")));
            if t.is_empty() { seo_t } else { t }
        }
        _ => seo_t,
    };
    let mut form = json!({ "action": o["formAction"] });
    if let Some(h) = o.get("hidden").filter(|h| !h.is_null()) {
        form["hidden"] = h.clone();
    }
    if let Some(x) = o.get("sent").filter(|h| !h.is_null()) {
        form["sent"] = x.clone();
    }
    let mut opts = json!({ "title": title, "description": fill(&page["seo"]["description"]), "noindex": personal || truthy(&o["preview"]) });
    for (k, from) in [
        ("tagSrc", "tagSrc"),
        ("previewBar", "preview"),
        ("tags", "tags"),
    ] {
        if let Some(v) = o.get(from).filter(|v| !v.is_null() || k == "tags") {
            opts[k] = v.clone();
        }
    }
    opts["tagMode"] = json!(if truthy(&o["highlight"]) {
        "highlight"
    } else {
        "fill"
    });
    if let Some(a) = o.get("ai").filter(|v| !v.is_null()) {
        opts["ai"] = a.clone();
    }
    opts["parts"] = page["parts"].clone();
    opts["form"] = form;
    L::render::render_document(&json!(sections), brand, &opts)
}
