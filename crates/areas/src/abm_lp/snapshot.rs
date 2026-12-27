//! Served pages from a compiled snapshot (Node `pipeline/abm-lp/snapshot.ts`). Publishing (or any change to a live
//! page) compiles the page once into abm_lp_snapshots plus an in-process cache, so a live view does zero database reads
//! in the common case: account links are checked by signature, rendered HTML is cached per (stamp, version, holdout,
//! account), views are batched (views.rs). After LP_SNAPSHOT_TTL_MS (default 60 s) one `select stamp` notices a
//! publish from another machine. HTTP: the base page is `public` + ETag; a version page `private, max-age=0,
//! must-revalidate` + ETag; a company page `private, no-store` + noindex.
//!
//! Answers are plain data (`Out`: status, headers, body) that the server turns into responses.

use super::base::{self, b64u, js_str, truthy};
use super::serve::{self, enc};
use super::{Lp, R, iso_now};
use gtm_lp_render as L;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use sqlx::Row;

/// A response the server sends as is.
#[derive(Debug, Clone)]
pub struct Out {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}
impl Out {
    pub fn header(&self, k: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(k))
            .map(|(_, v)| v.as_str())
    }
}
fn h(k: &str, v: &str) -> (String, String) {
    (k.to_owned(), v.to_owned())
}

// ---- the in-memory cache -------------------------------------------------------------------------------------------------
fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
fn ttl() -> i64 {
    std::env::var("LP_SNAPSHOT_TTL_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60_000)
}
const NEG_TTL: i64 = 60_000;
/// Bounded caches kept in `lp.mem.other` under a prefix; past `max` entries the prefix starts over (Node: an LRU).
fn cache_get(lp: &Lp, prefix: &str, k: &str) -> Option<Value> {
    lp.mem
        .other
        .lock()
        .expect("other")
        .get(&format!("{prefix}|{k}"))
        .cloned()
}
fn cache_set(lp: &Lp, prefix: &str, k: &str, v: Value, max: usize) {
    let mut o = lp.mem.other.lock().expect("other");
    let count_key = format!("#{prefix}");
    let n = o.get(&count_key).and_then(Value::as_u64).unwrap_or(0) as usize;
    if n >= max {
        let p = format!("{prefix}|");
        o.retain(|key, _| !key.starts_with(&p));
        o.insert(count_key.clone(), json!(0));
    }
    let key = format!("{prefix}|{k}");
    if o.insert(key, v).is_none() {
        let n = o.get(&count_key).and_then(Value::as_u64).unwrap_or(0) + 1;
        o.insert(count_key, json!(n));
    }
}
/// Tests only.
pub fn clear_snapshot_cache(lp: &Lp) {
    lp.mem.snapshots.lock().expect("snaps").clear();
    lp.mem.hosts.lock().expect("hosts").clear();
    lp.mem.other.lock().expect("other").retain(|k, _| {
        !(k.starts_with("html")
            || k.starts_with("tok")
            || k.starts_with("#html")
            || k.starts_with("#tok")
            || k.starts_with("sitemap|"))
    });
}
fn snap_get(lp: &Lp, page_id: &str) -> Option<(i64, Value)> {
    lp.mem
        .snapshots
        .lock()
        .expect("snaps")
        .get(page_id)
        .and_then(|(c, v)| v.clone().map(|v| (*c, v)))
}
fn snap_del(lp: &Lp, page_id: &str) {
    lp.mem.snapshots.lock().expect("snaps").remove(page_id);
}
fn touch(lp: &Lp, page_id: &str) {
    if let Some(e) = lp.mem.snapshots.lock().expect("snaps").get_mut(page_id) {
        e.0 = now_ms();
    }
}

// ---- compile -------------------------------------------------------------------------------------------------------------
fn str_set(v: &mut Vec<String>, s: String) {
    if !v.contains(&s) {
        v.push(s);
    }
}
/// The page's snapshot, or None when it isn't live (or is a page on the customer's own site).
pub async fn compile_snapshot(lp: &Lp, company: &str, page_id: &str) -> R<Option<Value>> {
    // What visitors see: the published copy while the page has unpublished edits.
    let Ok(page) = super::pages::get_page(lp, company, page_id)
        .await
        .map(|p| gtm_lp_render::lp::as_live(&p))
    else {
        return Ok(None);
    };
    if page["status"] != "live" || truthy(&page["site"]) {
        return Ok(None);
    }
    let brand = serve::brand_of(lp, company).await;
    let accs = super::pages::accounts_of(lp, company).await?;
    let versions = super::pages::list_versions(lp, company, page_id).await?;
    let tag = base::get_tag(&lp.db, company).await.ok();
    let dom = serve::domain_of(lp, company).await?;
    let toks = sqlx::query("select id, account_id from abm_account_tokens where company_id = $1 and revoked_at is null")
        .bind(company)
        .fetch_all(&lp.db)
        .await?;
    let mut company_pages = Map::new();
    for v in versions.into_iter().filter(|v| v["status"] == "approved") {
        let mut v = v;
        v["why"] = json!({});
        v["flags"] = json!([]);
        company_pages.insert(js_str(&v["accountId"]), v);
    }
    let sections = page["sections"].as_array().cloned().unwrap_or_default();
    let pvers = page["versions"].as_array().cloned().unwrap_or_default();
    let wants_proof = pvers.iter().any(|v| {
        v["overrides"]
            .as_object()
            .into_iter()
            .flatten()
            .any(|(_, o)| o["proof"].as_array().is_some_and(|a| !a.is_empty()))
    });
    let mut book_ids: Vec<String> = vec![];
    for s in &sections {
        if s["kind"] == "asset" && truthy(&s["f"]["asset"]) {
            str_set(&mut book_ids, js_str(&s["f"]["asset"]));
        }
    }
    for v in &pvers {
        for (sid, o) in v["overrides"].as_object().into_iter().flatten() {
            let kind = sections
                .iter()
                .find(|x| x["id"] == json!(sid))
                .map(|x| x["kind"].clone());
            if kind == Some(json!("asset")) && truthy(&o["fields"]["asset"]) {
                str_set(&mut book_ids, js_str(&o["fields"]["asset"]));
            }
        }
    }
    let lib = if wants_proof || !book_ids.is_empty() {
        super::proof::usable_proof(lp, company).await?
    } else {
        json!({})
    };
    let mut ebooks = Map::new();
    if !book_ids.is_empty() {
        for e in super::proof::list_ebooks(lp, company).await? {
            if book_ids.contains(&js_str(&e["id"])) {
                ebooks.insert(js_str(&e["id"]), e);
            }
        }
    }
    let assets = if ebooks.is_empty() {
        json!({})
    } else {
        super::proof::publish_ebooks(
            lp,
            company,
            &ebooks.keys().cloned().collect::<Vec<_>>(),
            &brand,
            &lib,
        )
        .await?
    };
    let mut accounts = Map::new();
    for a in &accs {
        let mut x = super::pages::to_audience(a);
        let id = js_str(&a["id"]);
        if !company_pages.contains_key(&id)
            && let Some(o) = x.as_object_mut()
        {
            o.remove("tags");
        }
        accounts.insert(id, x);
    }
    let site = serve::site_of(&dom);
    let where_ = if site.is_null() {
        js_str(&brand["name"])
    } else {
        format!("{}{}", js_str(&site["host"]), js_str(&site["prefix"]))
    };
    let share = super::share::share_image(lp, company, &page, &brand, &where_)
        .await
        .unwrap_or(Value::Null);
    let mut tokens = Map::new();
    for t in &toks {
        let acc: String = t.get("account_id");
        if accounts.contains_key(&acc) {
            tokens.insert(t.get::<String, _>("id"), json!(acc));
        }
    }
    let app = lp.origin();
    let mut body = Map::new();
    body.insert("v".into(), json!(1));
    body.insert("companyId".into(), json!(company));
    body.insert("pageId".into(), json!(page_id));
    body.insert("slug".into(), page["slug"].clone());
    body.insert(
        "host".into(),
        if site.is_null() {
            Value::Null
        } else {
            site["host"].clone()
        },
    );
    if !site.is_null() && truthy(&site["prefix"]) {
        body.insert("prefix".into(), site["prefix"].clone());
    }
    body.insert("share".into(), share);
    body.insert("page".into(), page);
    body.insert("brand".into(), brand);
    body.insert("accounts".into(), Value::Object(accounts));
    body.insert("companyPages".into(), Value::Object(company_pages));
    body.insert("tokens".into(), Value::Object(tokens));
    if let Some(t) = tag.as_ref().filter(|t| truthy(&t["key"])) {
        body.insert(
            "tagSrc".into(),
            json!(format!(
                "{app}/api/abm/tag/js?k={}",
                enc(&js_str(&t["key"]))
            )),
        );
    }
    body.insert("beaconUrl".into(), json!(format!("{app}/api/lp/beacon")));
    if wants_proof {
        body.insert("proof".into(), lib);
    }
    if !ebooks.is_empty() {
        body.insert("ebooks".into(), Value::Object(ebooks));
        body.insert("assets".into(), assets);
    }
    let stamp = b64u(&Sha256::digest(
        serde_json::to_string(&body).unwrap_or_default().as_bytes(),
    ))[..16]
        .to_owned();
    body.insert("stamp".into(), json!(stamp));
    body.insert("compiledAt".into(), json!(iso_now()));
    Ok(Some(Value::Object(body)))
}
/// A number taken before a compile reads anything (or before an unpublish): later changes always get a higher one.
async fn next_seq(lp: &Lp) -> R<i64> {
    let n: String = sqlx::query_scalar("select nextval('abm_lp_snapshot_seq')::text as n")
        .fetch_one(&lp.db)
        .await?;
    Ok(n.parse().unwrap_or(0))
}
const CLAIM: &str = "insert into abm_lp_snapshot_order (page_id, seq) values ($1, $2) on conflict (page_id) do update set seq = excluded.seq, updated_at = now() where abm_lp_snapshot_order.seq < excluded.seq returning 1";

/// Compile and store a live page's snapshot (or remove it when the page isn't live). Writes land in the order the
/// compiles started (abm_lp_snapshot_order). Returns what is stored now.
pub async fn publish(lp: &Lp, company: &str, page_id: &str) -> R<Option<Value>> {
    let seq = next_seq(lp).await?;
    let Some(s) = compile_snapshot(lp, company, page_id).await? else {
        drop_seq(lp, company, page_id, seq).await?;
        return Ok(None);
    };
    let wrote = sqlx::query(&format!(
        "with claim as ({CLAIM})
    insert into abm_lp_snapshots (page_id, company_id, host, slug, stamp, doc) select $1, $3, $4, $5, $6, $7::jsonb where exists (select 1 from claim)
    on conflict (page_id) do update set host = excluded.host, slug = excluded.slug, stamp = excluded.stamp, doc = excluded.doc, updated_at = now() returning 1"
    ))
    .bind(page_id)
    .bind(seq)
    .bind(company)
    .bind(s["host"].as_str())
    .bind(js_str(&s["slug"]))
    .bind(js_str(&s["stamp"]))
    .bind(&s)
    .fetch_all(&lp.db)
    .await?;
    if wrote.is_empty() {
        let now: Option<Value> =
            sqlx::query_scalar("select doc from abm_lp_snapshots where page_id = $1")
                .bind(page_id)
                .fetch_optional(&lp.db)
                .await?;
        match &now {
            Some(n) => remember(lp, n, None),
            None => snap_del(lp, page_id),
        }
        return Ok(now);
    }
    remember(lp, &s, Some(seq));
    drop_sitemap(lp, s["host"].as_str());
    if lp.env.edge == "cloudflare" {
        let (lp2, co, s2) = (lp.clone(), company.to_owned(), s.clone());
        tokio::spawn(async move {
            if let Err(e) = super::edge::sync_snapshot(&lp2, &co, &s2).await {
                eprintln!("lp edge {}", e.message);
            }
        });
    }
    Ok(Some(s))
}
/// Compile and store a live page's snapshot (stub signature kept; see `publish`).
pub async fn publish_snapshot(lp: &Lp, company: &str, page_id: &str) -> R<()> {
    publish(lp, company, page_id).await.map(|_| ())
}
async fn drop_seq(lp: &Lp, company: &str, page_id: &str, n: i64) -> R<()> {
    let gone: Vec<Option<String>> = sqlx::query_scalar(&format!(
        "with claim as ({CLAIM})
    delete from abm_lp_snapshots where company_id = $3 and page_id = $1 and exists (select 1 from claim) returning host"
    ))
    .bind(page_id)
    .bind(n)
    .bind(company)
    .fetch_all(&lp.db)
    .await?;
    for g in &gone {
        drop_sitemap(lp, g.as_deref());
    }
    snap_del(lp, page_id);
    lp.mem
        .hosts
        .lock()
        .expect("hosts")
        .retain(|_, (_, p)| p.as_deref() != Some(page_id));
    Ok(())
}
pub async fn drop_snapshot(lp: &Lp, company: &str, page_id: &str) -> R<()> {
    let n = next_seq(lp).await?;
    drop_seq(lp, company, page_id, n).await
}
/// Every live page of a company, then every published ebook edition. Returns how many pages.
pub async fn recompile_count(lp: &Lp, company: &str) -> R<usize> {
    let rows: Vec<String> =
        sqlx::query_scalar("select page_id from abm_lp_snapshots where company_id = $1")
            .bind(company)
            .fetch_all(&lp.db)
            .await?;
    for p in &rows {
        if let Err(e) = publish(lp, company, p).await {
            eprintln!("lp snapshot {}", e.message);
        }
    }
    if let Err(e) = republish_ebooks(lp, company).await {
        eprintln!("lp ebooks {}", e.message);
    }
    Ok(rows.len())
}
pub async fn recompile_company(lp: &Lp, company: &str) -> R<()> {
    recompile_count(lp, company).await.map(|_| ())
}
/// Rebuild the company's published ebook editions against the current brand and proof library.
pub async fn republish_ebooks(lp: &Lp, company: &str) -> R<usize> {
    let ids: Vec<String> =
        sqlx::query_scalar("select ebook_id from abm_lp_ebook_snaps where company_id = $1")
            .bind(company)
            .fetch_all(&lp.db)
            .await?;
    if ids.is_empty() {
        return Ok(0);
    }
    let brand = serve::brand_of(lp, company).await;
    let lib = super::proof::usable_proof(lp, company).await?;
    super::proof::publish_ebooks(lp, company, &ids, &brand, &lib).await?;
    Ok(ids.len())
}
fn remember(lp: &Lp, s: &Value, seq: Option<i64>) {
    let pid = js_str(&s["pageId"]);
    {
        let mut m = lp.mem.snapshots.lock().expect("snaps");
        let cur_seq = m
            .get(&pid)
            .and_then(|(_, v)| v.as_ref())
            .and_then(|v| v["#seq"].as_i64());
        if let (Some(q), Some(c)) = (seq, cur_seq)
            && c > q
        {
            return;
        }
        let mut v = json!({ "s": s });
        if let Some(q) = seq {
            v["#seq"] = json!(q);
        }
        m.insert(pid.clone(), (now_ms(), Some(v)));
        if m.len() > 500
            && let Some(k) = m
                .iter()
                .min_by_key(|(_, (c, _))| *c)
                .map(|(k, _)| k.clone())
        {
            m.remove(&k);
        }
    }
    if let Some(host) = s["host"].as_str() {
        let mut r = lp.mem.hosts.lock().expect("hosts");
        r.insert(
            format!("{host}/{}", js_str(&s["slug"])),
            (now_ms(), Some(pid.clone())),
        );
        for o in s["page"]["oldSlugs"].as_array().into_iter().flatten() {
            let k = format!("{host}/{}", js_str(o));
            let mine = r
                .get(&k)
                .is_none_or(|(_, p)| p.is_none() || p.as_deref() == Some(pid.as_str()));
            if mine {
                r.insert(k, (now_ms(), Some(pid.clone())));
            }
        }
        if r.len() > 2000 {
            r.clear();
        }
    }
}
/// Where a snapshot's page lives: `{host, prefix}` on the customer's site, else Null.
pub fn site_of_snap(s: &Value) -> Value {
    if truthy(&s["host"]) {
        json!({ "host": s["host"], "prefix": if s["prefix"].is_string() { s["prefix"].clone() } else { json!("") } })
    } else {
        Value::Null
    }
}
pub fn snap_url(lp: &Lp, s: &Value) -> String {
    let site = site_of_snap(s);
    if site.is_null() {
        format!("{}/lp/{}", lp.origin(), js_str(&s["pageId"]))
    } else {
        L::seo::page_url(&site, &js_str(&s["slug"]))
    }
}
/// The form's address (and the base of 303/301 answers) on the address being served.
pub fn form_path(s: &Value) -> String {
    format!("{}/{}", js_str(&s["prefix"]), js_str(&s["slug"]))
}

// ---- find ----------------------------------------------------------------------------------------------------------------
/// The snapshot by page id: memory, else one read. A live page published before snapshots existed is compiled once.
pub async fn snapshot_by_id(lp: &Lp, page_id: &str) -> R<Option<Value>> {
    if let Some((checked, v)) = snap_get(lp, page_id) {
        if now_ms() - checked < ttl() {
            return Ok(Some(v["s"].clone()));
        }
        let st: Option<String> =
            sqlx::query_scalar("select stamp from abm_lp_snapshots where page_id = $1")
                .bind(page_id)
                .fetch_optional(&lp.db)
                .await?;
        if st.as_deref() == v["s"]["stamp"].as_str() && st.is_some() {
            touch(lp, page_id);
            return Ok(Some(v["s"].clone()));
        }
        snap_del(lp, page_id);
        if st.is_none() {
            return Ok(None);
        }
    }
    let r: Option<Value> =
        sqlx::query_scalar("select doc from abm_lp_snapshots where page_id = $1")
            .bind(page_id)
            .fetch_optional(&lp.db)
            .await?;
    if let Some(doc) = r {
        remember(lp, &doc, None);
        return Ok(Some(doc));
    }
    let live: Option<String> =
        sqlx::query_scalar("select company_id from abm_lp_pages where id = $1 and status = 'live'")
            .bind(page_id)
            .fetch_optional(&lp.db)
            .await?;
    match live {
        Some(co) => Box::pin(publish(lp, &co, page_id)).await,
        None => Ok(None),
    }
}
/// The snapshot for go.theirsite.com/<slug> (or theirsite.com/<path>/<slug>). An earlier address of a page finds that
/// page: the caller answers 301 when the snapshot's slug isn't the one asked for (`moved_to`).
pub async fn snapshot_by_host(lp: &Lp, host: &str, slug: &str) -> R<Option<Value>> {
    let key = format!("{host}/{slug}");
    let hit = lp.mem.hosts.lock().expect("hosts").get(&key).cloned();
    if let Some((at, pid)) = hit
        && (pid.is_some() || now_ms() - at < NEG_TTL)
    {
        return match pid {
            Some(p) => snapshot_by_id(lp, &p).await,
            None => Ok(None),
        };
    }
    let row: Option<String> = sqlx::query_scalar(
        "select s.page_id from abm_lp_snapshots s join abm_lp_domains d on d.company_id = s.company_id and d.status = 'active'
    where d.host = $1 and (s.slug = $2 or coalesce(s.doc->'page'->'oldSlugs', '[]'::jsonb) ? $2) order by (s.slug = $2) desc, s.updated_at desc limit 1",
    )
    .bind(host)
    .bind(slug)
    .fetch_optional(&lp.db)
    .await?;
    let mut page_id = row;
    if page_id.is_none() {
        let p = sqlx::query("select p.id, p.company_id from abm_lp_pages p join abm_lp_domains d on d.company_id = p.company_id and d.status = 'active' where d.host = $1 and p.slug = $2 and p.status = 'live'")
            .bind(host)
            .bind(slug)
            .fetch_optional(&lp.db)
            .await?;
        if let Some(p) = p {
            let (id, co): (String, String) = (p.get("id"), p.get("company_id"));
            page_id = publish(lp, &co, &id).await?.map(|s| js_str(&s["pageId"]));
        }
    }
    lp.mem
        .hosts
        .lock()
        .expect("hosts")
        .insert(key, (now_ms(), page_id.clone()));
    match page_id {
        Some(p) => snapshot_by_id(lp, &p).await,
        None => Ok(None),
    }
}

// ---- serve ---------------------------------------------------------------------------------------------------------------
/// A request for an earlier address of a page: where it lives now (path + the same query), else None.
pub fn moved_to(s: &Value, slug: &str, search: &str) -> Option<String> {
    let old = s["page"]["oldSlugs"]
        .as_array()
        .is_some_and(|a| a.iter().any(|x| x == slug));
    (js_str(&s["slug"]) != slug && old).then(|| format!("{}{search}", form_path(s)))
}
pub fn moved(to: &str) -> Out {
    Out {
        status: 301,
        headers: vec![
            h("location", to),
            h("cache-control", "public, max-age=3600"),
        ],
        body: vec![],
    }
}

// ---- sitemap.xml / robots.txt per host -------------------------------------------------------------------------------------
fn drop_sitemap(lp: &Lp, host: Option<&str>) {
    if let Some(host) = host {
        lp.mem
            .other
            .lock()
            .expect("other")
            .remove(&format!("sitemap|{host}"));
    }
}
/// The host's pages that show on Google, with their last edit: `{ site, rows: [{slug, at}] }`.
pub async fn sitemap_rows(lp: &Lp, host: &str) -> R<Option<Value>> {
    let d = sqlx::query(
        "select company_id, path from abm_lp_domains where host = $1 and status = 'active'",
    )
    .bind(host)
    .fetch_optional(&lp.db)
    .await?;
    let Some(d) = d else { return Ok(None) };
    let (co, path): (String, Option<String>) = (d.get("company_id"), d.get("path"));
    let rows = sqlx::query("select slug, doc->'page'->'seo'->>'google' g, doc->'page'->>'updatedAt' upd from abm_lp_snapshots where company_id = $1 and host = $2 order by slug")
        .bind(&co)
        .bind(host)
        .fetch_all(&lp.db)
        .await?;
    let rows: Vec<Value> = rows
        .iter()
        .filter(|r| r.get::<Option<String>, _>("g").as_deref() != Some("false"))
        .map(|r| json!({ "slug": r.get::<String, _>("slug"), "at": r.get::<Option<String>, _>("upd").unwrap_or_default() }))
        .collect();
    Ok(Some(
        json!({ "site": { "host": host, "prefix": path.unwrap_or_default() }, "rows": rows }),
    ))
}
/// `{ site, sitemap, robots }` for a host (cached 5 minutes).
pub async fn site_files(lp: &Lp, host: &str) -> R<Option<Value>> {
    let key = format!("sitemap|{host}");
    let hit = lp.mem.other.lock().expect("other").get(&key).cloned();
    if let Some(hit) = hit.filter(|h| now_ms() - h["at"].as_i64().unwrap_or(0) < 5 * 60_000) {
        return Ok(Some(
            json!({ "site": hit["site"], "sitemap": hit["xml"], "robots": L::seo::robots_txt(&hit["site"]) }),
        ));
    }
    let Some(r) = sitemap_rows(lp, host).await? else {
        return Ok(None);
    };
    let entries: Vec<Value> = r["rows"].as_array().into_iter().flatten().map(|x| json!({ "url": L::seo::page_url(&r["site"], &js_str(&x["slug"])), "lastmod": x["at"] })).collect();
    let xml = L::seo::sitemap_xml(&json!(entries));
    lp.mem.other.lock().expect("other").insert(
        key,
        json!({ "at": now_ms(), "site": r["site"], "xml": xml }),
    );
    Ok(Some(
        json!({ "site": r["site"], "sitemap": xml, "robots": L::seo::robots_txt(&r["site"]) }),
    ))
}
pub fn text_response(body: &str, ty: &str) -> Out {
    Out {
        status: 200,
        headers: vec![
            h("content-type", &format!("{ty}; charset=utf-8")),
            h("cache-control", "public, max-age=300"),
            h("x-content-type-options", "nosniff"),
        ],
        body: body.as_bytes().to_vec(),
    }
}

/// What a request says about the visitor (Node `LiveReq`).
#[derive(Debug, Clone, Default)]
pub struct LiveReq {
    pub token: Option<String>,
    pub version: Option<String>,
    pub utm_source: Option<String>,
    pub utm_campaign: Option<String>,
    pub cookie_id: Option<String>,
    pub country: Option<String>,
    pub sent: bool,
    pub form_action: String,
    pub if_none_match: Option<String>,
    /// Served on our own address (/lp/<id>): never on Google there.
    pub ours: bool,
}
/// Node `liveReqOf`: `query` = the raw query string, plus the cookie, cf-ipcountry and if-none-match headers.
pub fn live_req_of(
    query: Option<&str>,
    cookie: Option<&str>,
    country: Option<&str>,
    if_none_match: Option<&str>,
    form_action: &str,
) -> LiveReq {
    let pairs: Vec<(String, String)> = url::form_urlencoded::parse(query.unwrap_or("").as_bytes())
        .into_owned()
        .collect();
    let get = |k: &str| pairs.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    static CK: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?:^|;\s*)lpvid=([\w-]{6,40})").expect("re")
    });
    let cookie_id = cookie.and_then(|c| CK.captures(c)).map(|c| c[1].to_owned());
    let c = country.unwrap_or("").trim();
    let country = (c.len() == 2 && c.bytes().all(|b| b.is_ascii_uppercase()) && c != "XX")
        .then(|| c.to_owned());
    LiveReq {
        token: get("a"),
        version: get("v"),
        utm_source: get("utm_source"),
        utm_campaign: get("utm_campaign"),
        cookie_id,
        country,
        sent: pairs.iter().any(|(k, _)| k == "sent"),
        form_action: form_action.to_owned(),
        if_none_match: if_none_match.map(str::to_owned),
        ours: false,
    }
}
async fn account_of(lp: &Lp, s: &Value, token: Option<&str>) -> Option<String> {
    let co = js_str(&s["companyId"]);
    let token = token?;
    let id = base::signed_token_id(&lp.env.tag_secret, &co, token)?;
    if let Some(a) = s["tokens"][id.as_str()].as_str() {
        return Some(a.to_owned());
    }
    let k = format!("{co}:{id}");
    if let Some(c) = cache_get(lp, "tok", &k) {
        return c.as_str().map(str::to_owned);
    }
    let acc = base::resolve_token(&lp.db, &lp.env.tag_secret, &co, token)
        .await
        .ok()
        .flatten()
        .filter(|a| !s["accounts"][a.as_str()].is_null());
    cache_set(
        lp,
        "tok",
        &k,
        acc.clone().map_or(Value::Null, Value::from),
        5000,
    );
    acc
}
fn uses_country(s: &Value) -> bool {
    let a: Vec<Value> = s["page"]["versions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|v| v["status"] == "ready")
        .map(|v| v["audience"].clone())
        .collect();
    serde_json::to_string(&a)
        .unwrap_or_default()
        .contains("\"country\"")
}
pub fn new_visitor_id() -> String {
    b64u(&base::random_bytes(9))
}
/// How a snapshot resolves (the server and the edge compile both use it).
pub fn snapshot_ctx(s: &Value) -> Value {
    let mut c =
        json!({ "accounts": s["accounts"], "companyPages": s["companyPages"], "fill": false });
    if !s["proof"].is_null() {
        c["proof"] = s["proof"].clone();
    }
    if !s["ebooks"].is_null() {
        c["ebooks"] = s["ebooks"].clone();
    }
    c
}
/// An edition link on the page's own address (Node `editionLink`).
pub fn edition_link(lp: &Lp, s: &Value, link: &str) -> String {
    if link.starts_with("http://") || link.starts_with("https://") {
        return link.to_owned();
    }
    let base = if truthy(&s["host"]) {
        format!("https://{}{}", js_str(&s["host"]), js_str(&s["prefix"]))
    } else {
        lp.origin().to_owned()
    };
    format!("{base}{link}")
}
/// After a form on an ebook block: that block hands out the visitor's edition (reader page + PDF).
fn delivered(lp: &Lp, s: &Value, res: &Value) -> Value {
    if s["assets"].is_null() {
        return res.clone();
    }
    let mut out = res.clone();
    if let Some(secs) = out["sections"].as_array_mut() {
        for x in secs {
            if x["kind"] != "asset" || !truthy(&x["f"]["asset"]) {
                continue;
            }
            let a = &s["assets"][js_str(&x["f"]["asset"]).as_str()];
            if a.is_null() {
                continue;
            }
            let eid = if truthy(&x["f"]["edition_id"]) {
                js_str(&x["f"]["edition_id"])
            } else {
                L::ebook::BASE_EDITION.to_owned()
            };
            let ed = if a["eds"][eid.as_str()].is_null() {
                &a["eds"][L::ebook::BASE_EDITION]
            } else {
                &a["eds"][eid.as_str()]
            };
            if ed.is_null() {
                continue;
            }
            x["f"]["_read"] = json!(edition_link(lp, s, &js_str(&ed["read"])));
            if truthy(&ed["pdf"]) {
                x["f"]["_pdf"] = json!(edition_link(lp, s, &js_str(&ed["pdf"])));
            }
            x["f"]["_ed"] = json!(if ed["name"] == "Base edition" {
                let t = js_str(&x["f"]["title"]);
                let first = t.split(':').next().unwrap_or("");
                let stripped = if first
                    .get(..3)
                    .is_some_and(|t| t.eq_ignore_ascii_case("the"))
                    && first[3..].starts_with(char::is_whitespace)
                {
                    first[3..].trim_start().to_owned()
                } else {
                    first.to_owned()
                };
                if stripped.is_empty() {
                    js_str(&a["title"])
                } else {
                    stripped
                }
            } else {
                js_str(&ed["name"]).to_lowercase()
            });
        }
    }
    out
}
/// The served HTML for a resolved view: form fields and the view beacon carry the version, holdout and would-be version.
pub fn snapshot_doc(
    lp: &Lp,
    s: &Value,
    res0: &Value,
    form_action: &str,
    sent: bool,
    token: Option<&str>,
    ours: bool,
) -> String {
    let res = if sent {
        delivered(lp, s, res0)
    } else {
        res0.clone()
    };
    let site = if ours { Value::Null } else { site_of_snap(s) };
    let web = json!({ "url": snap_url(lp, s), "site": site, "image": if s["share"].is_null() { Value::Null } else { s["share"].clone() }, "updatedAt": s["page"]["updatedAt"] });
    let mut hidden = json!({ "p": s["pageId"], "v": res["versionId"] });
    if truthy(&res["holdout"]) {
        hidden["h"] = json!("1");
        if truthy(&res["wouldBe"]) {
            hidden["w"] = res["wouldBe"].clone();
        }
    }
    if let Some(t) = token {
        hidden["a"] = json!(t);
    }
    let mut form = json!({ "action": form_action });
    if sent {
        form["sent"] = json!(true);
    }
    form["hidden"] = hidden;
    let mut beacon = json!({ "url": s["beaconUrl"], "pageId": s["pageId"], "versionId": res["versionId"], "holdout": res["holdout"] });
    if !res["wouldBe"].is_null() {
        beacon["wouldBe"] = res["wouldBe"].clone();
    }
    if res["kind"] == "company" && !res["accountId"].is_null() {
        beacon["account"] = res["accountId"].clone();
    }
    let mut opts = json!({ "web": web, "form": form });
    if !s["tagSrc"].is_null() {
        opts["tagSrc"] = s["tagSrc"].clone();
    }
    opts["beacon"] = beacon;
    let after = super::pages::js_number(&s["page"]["recognize"]["after"]);
    if after > 0.0
        && s["companyPages"].as_object().is_some_and(|o| !o.is_empty())
        && token.is_none()
    {
        opts["recognize"] = json!({ "url": format!("{}/api/lp/who?p={}", lp.origin(), enc(&js_str(&s["pageId"]))), "after": s["page"]["recognize"]["after"] });
    }
    L::render::page_document(&s["page"], &res, &s["brand"], &opts)
}

/// One view of a live page from its snapshot: (out, resolved). No database in the common case.
pub async fn serve_snapshot(lp: &Lp, s: &Value, r: &LiveReq) -> (Out, Value) {
    let account_id = account_of(lp, s, r.token.as_deref()).await;
    let holdout = if s["page"]["holdout"].is_null() {
        20.0
    } else {
        super::pages::js_number(&s["page"]["holdout"])
    };
    let needs_cookie = account_id.is_none() && holdout > 0.0;
    static OK: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"^[\w-]{6,40}$").expect("re"));
    let mut cookie_id = r.cookie_id.clone().filter(|c| OK.is_match(c));
    let mut set_cookie: Option<String> = None;
    let mut v = json!({});
    if let Some(a) = &account_id {
        v["accountId"] = json!(a);
    }
    if let Some(x) = &r.version {
        v["version"] = json!(x);
    }
    let mut utm = json!({});
    if let Some(x) = &r.utm_source {
        utm["source"] = json!(x);
    }
    if let Some(x) = &r.utm_campaign {
        utm["campaign"] = json!(x);
    }
    v["utm"] = utm;
    if let Some(x) = &r.country {
        v["country"] = json!(x);
    }
    if let Some(x) = &cookie_id {
        v["cookieId"] = json!(x);
    }
    let ctx = snapshot_ctx(s);
    let mut res = L::versions::resolve(&s["page"], &v, &ctx);
    if res["kind"] == "audience" && needs_cookie && cookie_id.is_none() {
        let id = new_visitor_id();
        set_cookie = Some(format!(
            "lpvid={id}; Path=/; Max-Age=31536000; SameSite=Lax; Secure"
        ));
        v["cookieId"] = json!(id);
        cookie_id = Some(id);
        res = L::versions::resolve(&s["page"], &v, &ctx);
    }
    let _ = cookie_id;
    let company = res["kind"] == "company";
    let held = truthy(&res["holdout"]);
    let etag = format!(
        "\"{}.{}.{}{}\"",
        js_str(&s["stamp"]),
        js_str(&res["versionId"]),
        if held { 1 } else { 0 },
        if r.sent { ".s" } else { "" }
    );
    let mut headers = vec![
        h("content-type", "text/html; charset=utf-8"),
        h("x-content-type-options", "nosniff"),
        h("referrer-policy", "strict-origin-when-cross-origin"),
        h("etag", &etag),
    ];
    let token_ok = r.token.as_deref().is_some_and(|t| !t.is_empty()) && account_id.is_some();
    let kind = js_str(&res["kind"]);
    if company || r.sent || token_ok {
        headers.push(h("cache-control", "private, no-store"));
        if company {
            headers.push(h("x-robots-tag", "noindex"));
        }
    } else if (kind == "base" && !held && !uses_country(s))
        || (kind == "audience" && !needs_cookie && !uses_country(s))
    {
        headers.push(h(
            "cache-control",
            "public, max-age=60, s-maxage=300, stale-while-revalidate=600",
        ));
    } else {
        headers.push(h("cache-control", "private, max-age=0, must-revalidate"));
    }
    if let Some(c) = &set_cookie {
        headers.push(h("set-cookie", c));
    }
    if !company
        && !r.sent
        && r.if_none_match
            .as_deref()
            .is_some_and(|m| m.split(',').any(|x| x.trim() == etag))
    {
        return (
            Out {
                status: 304,
                headers,
                body: vec![],
            },
            res,
        );
    }
    let tok = if token_ok { r.token.clone() } else { None };
    let key = format!(
        "{}|{}|{}|{}|{}|{}|{}|{}",
        js_str(&s["pageId"]),
        js_str(&s["stamp"]),
        js_str(&res["versionId"]),
        if held {
            js_str(&res["wouldBe"])
        } else {
            String::new()
        },
        if r.sent { 1 } else { 0 },
        tok.clone().unwrap_or_default(),
        r.form_action,
        if r.ours { 1 } else { 0 }
    );
    let html = match cache_get(lp, "html", &key).and_then(|v| v.as_str().map(str::to_owned)) {
        Some(x) => x,
        None => {
            let x = snapshot_doc(lp, s, &res, &r.form_action, r.sent, tok.as_deref(), r.ours);
            cache_set(lp, "html", &key, json!(x), 400);
            x
        }
    };
    (
        Out {
            status: 200,
            headers,
            body: html.into_bytes(),
        },
        res,
    )
}

pub const NOT_FOUND_HTML: &str = "<!doctype html><title>Not found</title><p style=\"font:16px system-ui;padding:40px\">This page isn’t here.</p>";
pub fn not_found() -> Out {
    Out {
        status: 404,
        headers: vec![
            h("content-type", "text/html; charset=utf-8"),
            h("cache-control", "public, max-age=60"),
        ],
        body: NOT_FOUND_HTML.as_bytes().to_vec(),
    }
}
/// Node `respond`: the snapshot's answer to one request (404 page when there's no snapshot).
pub async fn respond(lp: &Lp, s: Option<&Value>, mut r: LiveReq, ours: bool) -> Out {
    let Some(s) = s else { return not_found() };
    r.ours = ours;
    let (mut out, _) = serve_snapshot(lp, s, &r).await;
    if out.status != 304 && truthy(&s["prefix"]) && !out.body.is_empty() {
        out.body = L::looks::absolute_photos(&String::from_utf8_lossy(&out.body), lp.origin())
            .into_bytes();
    }
    out
}
