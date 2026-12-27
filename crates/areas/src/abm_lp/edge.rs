//! Hosted pages served from Cloudflare (Node `pipeline/abm-lp/edge.ts`). With LP_EDGE=cloudflare every live page on an
//! active subdomain is written to file storage (R2 in production, the local uploads folder otherwise) as finished HTML:
//!   lp-sites/<host>/<slug>/default.html, v<hash>.html (one audience version), h<hash>.html (the base for a visitor held
//!   out of that version), routes.json (which file a request gets; read by the Worker), <sha256(token)>.html (one
//!   approved company's page, found by its link). An unchanged snapshot (same stamp) writes nothing. When the edge is
//!   off every function here does nothing, as in Node.

use super::base::{self, js_str, truthy};
use super::snapshot::{form_path, sitemap_rows, snapshot_ctx, snapshot_doc};
use super::{Lp, LpError, R};
use gtm_lp_render as L;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

pub fn edge_on(lp: &Lp) -> bool {
    lp.env.edge == "cloudflare"
}
fn sha_hex(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}
pub fn token_key(token: &str) -> String {
    sha_hex(token)[..40].to_owned()
}
pub fn version_file(id: &str) -> String {
    format!("v{}", &sha_hex(id)[..24])
}
pub fn held_file(id: &str) -> String {
    format!("h{}", &sha_hex(id)[..24])
}
static HOST: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^[a-z0-9-]+(\.[a-z0-9-]+)+$").expect("re"));
static SLUG: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^[a-z0-9-]{1,80}$").expect("re"));
static NAME: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"^[a-z0-9]{1,40}$|^default$").expect("re"));
fn ok_host(h: &str) -> bool {
    HOST.is_match(h)
}
fn ok_slug(s: &str) -> bool {
    SLUG.is_match(s)
}
fn bad() -> LpError {
    LpError::internal("Bad page key")
}
pub fn edge_key(host: &str, slug: &str, name: &str) -> R<String> {
    if !ok_host(host) || !ok_slug(slug) || !NAME.is_match(name) {
        return Err(bad());
    }
    Ok(format!("lp-sites/{host}/{slug}/{name}.html"))
}
pub fn routes_key(host: &str, slug: &str) -> R<String> {
    if !ok_host(host) || !ok_slug(slug) {
        return Err(bad());
    }
    Ok(format!("lp-sites/{host}/{slug}/routes.json"))
}
pub fn site_key(host: &str, name: &str) -> R<String> {
    if !ok_host(host) {
        return Err(bad());
    }
    Ok(format!("lp-sites/{host}/{name}"))
}

// ---- storage ---------------------------------------------------------------------------------------------------------------
async fn put(lp: &Lp, key: &str, text: &str, ty: &str) -> R<()> {
    lp.files
        .put(key, text.as_bytes(), ty)
        .await
        .map_err(|e| LpError::internal(format!("Page storage refused ({e:?})")))
}
async fn get(lp: &Lp, key: &str) -> Option<String> {
    lp.files
        .read(key)
        .await
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}
async fn del(lp: &Lp, key: &str) {
    let _ = lp.files.delete(key).await;
}
/// Tests only: what the edge storage holds now.
pub async fn read_edge(lp: &Lp, key: &str) -> Option<String> {
    get(lp, key).await
}

// ---- compile -----------------------------------------------------------------------------------------------------------------
static SENT_BLOCK: LazyLock<fancy_regex::Regex> = LazyLock::new(|| {
    fancy_regex::Regex::new(r#"<div class="form"><b>(?:(?!</div>)[\s\S])*?</b><div class="ok">Thanks, it’s yours\.</div>[\s\S]*?</a>(?:<a class="cta2"[^>]*>Download PDF</a>)?</div>"#).expect("re")
});
/// A page whose form hands out an ebook carries the after-form block in a `<template>` the Worker swaps in on ?sent.
pub fn with_sent(html: &str, sent_html: Option<&str>) -> String {
    let block = sent_html
        .and_then(|s| SENT_BLOCK.find(s).ok().flatten())
        .map(|m| m.as_str().to_owned());
    match block {
        Some(b) if html.contains("<!--lp-form-->") => html.replacen(
            "</body>",
            &format!("<template id=\"lp-sent\">{b}</template></body>"),
            1,
        ),
        _ => html.to_owned(),
    }
}
fn doc(lp: &Lp, s: &Value, r: &Value, action: &str, token: Option<&str>) -> String {
    let sent = if s["assets"].is_null() {
        None
    } else {
        Some(snapshot_doc(lp, s, r, action, true, token, false))
    };
    with_sent(
        &snapshot_doc(lp, s, r, action, false, token, false),
        sent.as_deref(),
    )
}
/// Every file for one live page, from its snapshot: (name → html, routes). `tokens`: approved company pages' link
/// tokens by account id.
pub fn compile_edge(
    lp: &Lp,
    s: &Value,
    tokens: &Map<String, Value>,
) -> (Map<String, Value>, Value) {
    let ctx = snapshot_ctx(s);
    let action = form_path(s);
    let mut files = Map::new();
    let mut bare = s["page"].clone();
    bare["versions"] = json!([]);
    let base = L::versions::resolve(&bare, &json!({}), &ctx);
    files.insert("default".into(), json!(doc(lp, s, &base, &action, None)));
    let mut ready: Vec<Value> = s["page"]["versions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| v["status"] == "ready")
        .cloned()
        .collect();
    ready.sort_by(|a, b| {
        super::pages::js_number(&a["priority"])
            .partial_cmp(&super::pages::js_number(&b["priority"]))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let holdout = if s["page"]["holdout"].is_null() {
        json!(20)
    } else {
        s["page"]["holdout"].clone()
    };
    let mut routes = json!({ "v": 1, "pageId": s["pageId"], "stamp": s["stamp"], "holdout": holdout, "versions": [] });
    if truthy(&s["prefix"]) {
        routes["prefix"] = s["prefix"].clone();
    }
    for v in &ready {
        let id = js_str(&v["id"]);
        let r = L::versions::resolve(&s["page"], &json!({ "version": id }), &ctx);
        files.insert(version_file(&id), json!(doc(lp, s, &r, &action, None)));
        let mut held = base.clone();
        held["holdout"] = json!(true);
        held["wouldBe"] = json!(id);
        files.insert(held_file(&id), json!(doc(lp, s, &held, &action, None)));
        if let Some(a) = routes["versions"].as_array_mut() {
            a.push(json!({ "id": id, "file": version_file(&id), "held": held_file(&id), "audience": v["audience"] }));
        }
    }
    for (account, token) in tokens {
        if s["companyPages"][account.as_str()].is_null() {
            continue;
        }
        let t = js_str(token);
        let r = L::versions::resolve(&s["page"], &json!({ "accountId": account }), &ctx);
        files.insert(token_key(&t), json!(doc(lp, s, &r, &action, Some(&t))));
    }
    (files, routes)
}
/// The forwarding maps for a page's earlier addresses.
pub fn moved_maps(s: &Value) -> Vec<(String, Value)> {
    let slug = js_str(&s["slug"]);
    s["page"]["oldSlugs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(js_str)
        .filter(|o| ok_slug(o) && *o != slug)
        .map(|o| (o, json!({ "v": 1, "moved": form_path(s) })))
        .collect()
}
/// Write the host's sitemap.xml + robots.txt from its published pages.
pub async fn write_site_files(lp: &Lp, host: &str) -> R<bool> {
    if !edge_on(lp) || !ok_host(host) {
        return Ok(false);
    }
    let Some(r) = sitemap_rows(lp, host).await? else {
        return Ok(false);
    };
    let entries: Vec<Value> = r["rows"].as_array().into_iter().flatten().map(|x| json!({ "url": L::seo::page_url(&r["site"], &js_str(&x["slug"])), "lastmod": x["at"] })).collect();
    put(
        lp,
        &site_key(host, "sitemap.xml")?,
        &L::seo::sitemap_xml(&json!(entries)),
        "application/xml; charset=utf-8",
    )
    .await?;
    put(
        lp,
        &site_key(host, "robots.txt")?,
        &L::seo::robots_txt(&r["site"]),
        "text/plain; charset=utf-8",
    )
    .await?;
    Ok(true)
}

// ---- publishing ----------------------------------------------------------------------------------------------------------------
fn done_key(k: &str) -> String {
    format!("edgeDone|{k}")
}
async fn host_of(lp: &Lp, company: &str) -> R<Option<String>> {
    Ok(sqlx::query_scalar(
        "select host from abm_lp_domains where company_id = $1 and status = 'active'",
    )
    .bind(company)
    .fetch_optional(&lp.db)
    .await?)
}
async fn prev_routes(lp: &Lp, host: &str, slug: &str) -> Value {
    match routes_key(host, slug) {
        Ok(k) => get(lp, &k)
            .await
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or(Value::Null),
        Err(_) => Value::Null,
    }
}
fn route_files(prev: &Value) -> Vec<String> {
    prev["versions"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|v| [js_str(&v["file"]), js_str(&v["held"])])
        .collect()
}
async fn known_files(lp: &Lp, company: &str, host: &str, slug: &str, page_id: &str) -> Vec<String> {
    let prev = prev_routes(lp, host, slug).await;
    let vs = super::pages::list_versions(lp, company, page_id)
        .await
        .unwrap_or_default();
    let ids: Vec<String> = vs.iter().map(|v| js_str(&v["accountId"])).collect();
    let toks = base::tokens_for(&lp.db, &lp.env.tag_secret, company, &ids)
        .await
        .unwrap_or_default();
    let mut out = vec!["default".to_owned()];
    out.extend(route_files(&prev));
    out.extend(toks.values().map(|t| token_key(&js_str(t))));
    out
}
async fn drop_files(
    lp: &Lp,
    company: &str,
    host: &str,
    slug: &str,
    page_id: &str,
    moved_to: Option<String>,
) -> R<()> {
    let _only = only_writer(lp, page_id).await?;
    for f in known_files(lp, company, host, slug, page_id).await {
        if let Ok(k) = edge_key(host, slug, &f) {
            del(lp, &k).await;
        }
    }
    match moved_to {
        Some(to) => {
            put(
                lp,
                &routes_key(host, slug)?,
                &json!({ "v": 1, "moved": to }).to_string(),
                "application/json",
            )
            .await?
        }
        None => {
            if let Ok(k) = routes_key(host, slug) {
                del(lp, &k).await;
            }
        }
    }
    lp.mem
        .other
        .lock()
        .expect("other")
        .remove(&done_key(&format!("{host}/{slug}")));
    Ok(())
}
/// Write a published snapshot's files (nothing when the edge is off, there's no active subdomain, or the stamp is
/// already written). Returns how many files were written.
pub async fn sync_snapshot(lp: &Lp, company: &str, s: &Value) -> R<usize> {
    if !edge_on(lp) || !truthy(&s["host"]) || truthy(&s["page"]["site"]) {
        return Ok(0);
    }
    let host = js_str(&s["host"]);
    let k = format!("{host}/{}", js_str(&s["slug"]));
    if lp.mem.other.lock().expect("other").get(&done_key(&k)) == Some(&s["stamp"]) {
        return Ok(0);
    }
    write_snapshot(lp, company, s, &host).await
}
/// One writer at a time for a page's public files, across windows and servers. Held until the guard is dropped.
async fn only_writer(
    lp: &Lp,
    page_id: &str,
) -> R<(
    tokio::sync::OwnedMutexGuard<()>,
    sqlx::Transaction<'static, sqlx::Postgres>,
)> {
    // First in this process, so writers waiting here hold no database connection.
    static HERE: LazyLock<
        std::sync::Mutex<std::collections::HashMap<String, std::sync::Arc<tokio::sync::Mutex<()>>>>,
    > = LazyLock::new(Default::default);
    let m = {
        let mut h = HERE.lock().expect("edge writers");
        h.retain(|_, m| std::sync::Arc::strong_count(m) > 1);
        h.entry(page_id.to_owned()).or_default().clone()
    };
    let here = m.lock_owned().await;
    let mut tx = lp.db.begin().await?;
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1, 67))")
        .bind(format!("lp-edge:{page_id}"))
        .execute(&mut *tx)
        .await?;
    Ok((here, tx))
}
/// Is this still what the page shows? A newer publish changes the stored snapshot and an unpublish removes it, both
/// before they touch the files, so an older upload stops here instead of bringing the page back.
async fn still_current(lp: &Lp, s: &Value) -> R<bool> {
    Ok(sqlx::query_scalar::<_, i32>(
        "select 1 from abm_lp_snapshots where page_id = $1 and stamp = $2 and slug = $3 and host is not distinct from $4",
    )
    .bind(js_str(&s["pageId"]))
    .bind(js_str(&s["stamp"]))
    .bind(js_str(&s["slug"]))
    .bind(s["host"].as_str())
    .fetch_optional(&lp.db)
    .await?
    .is_some())
}
async fn write_snapshot(lp: &Lp, company: &str, s: &Value, host: &str) -> R<usize> {
    let slug = js_str(&s["slug"]);
    let page_id = js_str(&s["pageId"]);
    let _only = only_writer(lp, &page_id).await?;
    if !still_current(lp, s).await? {
        return Ok(0);
    }
    let vs = super::pages::list_versions(lp, company, &page_id).await?;
    let ids: Vec<String> = vs.iter().map(|v| js_str(&v["accountId"])).collect();
    let all = base::tokens_for(&lp.db, &lp.env.tag_secret, company, &ids).await?;
    let mut tokens = Map::new();
    let mut stale = vec![];
    for v in &vs {
        let a = js_str(&v["accountId"]);
        let t = js_str(&all[a.as_str()]);
        if v["status"] == "approved" {
            tokens.insert(a, json!(t));
        } else {
            stale.push(token_key(&t));
        }
    }
    let prev = prev_routes(lp, host, &slug).await;
    let (files, routes) = compile_edge(lp, s, &tokens);
    let mut n = 0;
    let origin = lp.origin();
    let mut wrote: Vec<String> = vec![];
    for (name, html) in &files {
        if !still_current(lp, s).await? {
            return superseded(lp, &page_id, &wrote).await;
        }
        wrote.push(edge_key(host, &slug, name)?);
        put(
            lp,
            &edge_key(host, &slug, name)?,
            &L::looks::absolute_photos(&js_str(html), origin),
            "text/html; charset=utf-8",
        )
        .await?;
        n += 1;
    }
    if !still_current(lp, s).await? {
        return superseded(lp, &page_id, &wrote).await;
    }
    put(
        lp,
        &routes_key(host, &slug)?,
        &routes.to_string(),
        "application/json",
    )
    .await?;
    for f in stale.into_iter().chain(route_files(&prev)) {
        if !files.contains_key(&f)
            && let Ok(k) = edge_key(host, &slug, &f)
        {
            del(lp, &k).await;
        }
    }
    let moves = moved_maps(s);
    if !moves.is_empty() {
        let olds: Vec<String> = moves.iter().map(|(o, _)| o.clone()).collect();
        let held: Vec<String> = sqlx::query_scalar("select slug from abm_lp_snapshots where company_id = $1 and page_id <> $2 and slug = any($3)")
            .bind(company)
            .bind(&page_id)
            .bind(&olds)
            .fetch_all(&lp.db)
            .await?;
        for (o, m) in moves {
            if !held.contains(&o) {
                put(
                    lp,
                    &routes_key(host, &o)?,
                    &m.to_string(),
                    "application/json",
                )
                .await?;
            }
        }
    }
    if let Err(e) = write_site_files(lp, host).await {
        eprintln!("lp edge sitemap {}", e.message);
    }
    lp.mem
        .other
        .lock()
        .expect("other")
        .insert(done_key(&format!("{host}/{slug}")), s["stamp"].clone());
    Ok(n)
}
/// An upload that was overtaken: a newer publish writes its own files; after an unpublish nothing stays behind.
async fn superseded(lp: &Lp, page_id: &str, wrote: &[String]) -> R<usize> {
    let live: Option<i32> = sqlx::query_scalar("select 1 from abm_lp_snapshots where page_id = $1")
        .bind(page_id)
        .fetch_optional(&lp.db)
        .await?;
    if live.is_none() {
        for k in wrote {
            del(lp, k).await;
        }
    }
    Ok(0)
}
/// Write (or remove) one page's files on the edge. Does nothing unless LP_EDGE=cloudflare. Returns files written.
pub async fn sync_page_count(lp: &Lp, company: &str, page: &Value, prev: Option<&str>) -> R<usize> {
    if !edge_on(lp) || truthy(&page["site"]) {
        return Ok(0);
    }
    let Some(host) = host_of(lp, company).await? else {
        return Ok(0);
    };
    let site = super::serve::site_of(&super::serve::domain_of(lp, company).await?);
    let slug = js_str(&page["slug"]);
    let id = js_str(&page["id"]);
    // What the page shows changes first: an older upload still under way sees it and stops before its files are removed.
    let snap = if page["status"] == "live" {
        super::snapshot::publish(lp, company, &id).await?
    } else {
        super::snapshot::drop_snapshot(lp, company, &id).await?;
        None
    };
    if let Some(p) = prev.filter(|p| *p != slug && ok_slug(p)) {
        let keep = page["status"] == "live"
            && page["oldSlugs"]
                .as_array()
                .is_some_and(|a| a.iter().any(|x| x == p));
        let to = keep.then(|| format!("{}/{slug}", js_str(&site["prefix"])));
        drop_files(lp, company, &host, p, &id, to).await?;
    }
    if page["status"] != "live" {
        drop_files(lp, company, &host, &slug, &id, None).await?;
        let _ = write_site_files(lp, &host).await;
        return Ok(0);
    }
    match snap {
        Some(s) => sync_snapshot(lp, company, &s).await,
        None => Ok(0),
    }
}
pub async fn sync_page(lp: &Lp, company: &str, page: &Value, prev: Option<&str>) -> R<()> {
    sync_page_count(lp, company, page, prev).await.map(|_| ())
}
/// Every live page of a company (a subdomain just went active, or the brand changed).
pub async fn sync_company(lp: &Lp, company: &str, pages: &[Value]) -> R<()> {
    for p in pages {
        if let Err(e) = Box::pin(sync_page(lp, company, p, None)).await {
            eprintln!("lp edge {}", e.message);
        }
    }
    Ok(())
}
