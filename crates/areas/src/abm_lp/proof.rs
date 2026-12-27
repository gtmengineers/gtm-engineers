//! The proof library (`abm_proof`) and ebooks (`abm_lp_ebooks`) on the server (Node `pipeline/abm-lp/proof.ts`). Only
//! approved proof with a source link reaches a page. On publish each ebook edition is rendered once into
//! `abm_lp_ebook_snaps` (reader HTML + PDF); the reader `/a/<pub>/<edition>?t=<sig>` serves from memory.

use super::base::{self, js_str, new_id, truthy};
use super::pages::{is_integer, js_number, js_slice};
use super::{Lp, LpError, R, iso_now};
use base64::Engine;
use gtm_lp_render as L;
use hmac::{Hmac, Mac};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use sqlx::Row;

fn b64u(b: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

// ---- proof --------------------------------------------------------------------------------------------------------------
pub async fn list_proof(lp: &Lp, company: &str) -> R<Vec<Value>> {
    Ok(sqlx::query_scalar(
        "select doc from abm_proof where company_id = $1 order by updated_at desc, id",
    )
    .bind(company)
    .fetch_all(&lp.db)
    .await?)
}
/// Approved items with a source, by id (what pages and the Make-version job may use).
pub async fn usable_proof(lp: &Lp, company: &str) -> R<Value> {
    let rows: Vec<Value> =
        sqlx::query_scalar("select doc from abm_proof where company_id = $1 and approved")
            .bind(company)
            .fetch_all(&lp.db)
            .await?;
    Ok(Value::Object(
        rows.into_iter()
            .filter(L::proof::usable)
            .map(|p| (js_str(&p["id"]), p))
            .collect(),
    ))
}
async fn put(lp: &Lp, company: &str, p: Value) -> R<Value> {
    sqlx::query("insert into abm_proof (company_id, id, kind, approved, doc) values ($1, $2, $3, $4, $5::jsonb)
    on conflict (company_id, id) do update set kind = excluded.kind, approved = excluded.approved, doc = excluded.doc, updated_at = now()")
        .bind(company)
        .bind(js_str(&p["id"]))
        .bind(js_str(&p["kind"]))
        .bind(truthy(&p["approved"]))
        .bind(&p)
        .execute(&lp.db)
        .await?;
    Ok(p)
}
/// `{ ...a, ...b }` for two JSON objects.
fn spread(a: &Value, b: &Value) -> Value {
    let mut o = a.as_object().cloned().unwrap_or_default();
    for (k, v) in b.as_object().into_iter().flatten() {
        o.insert(k.clone(), v.clone());
    }
    Value::Object(o)
}
pub async fn create_proof(lp: &Lp, company: &str, b: &Value, from: &str) -> R<Value> {
    let n: i64 = sqlx::query_scalar("select count(*) from abm_proof where company_id = $1")
        .bind(company)
        .fetch_one(&lp.db)
        .await?;
    if n >= 500 {
        return Err(LpError::new(400, "The library holds up to 500 items"));
    }
    let c = L::proof::clean_proof(b, None);
    if truthy(&b["approved"])
        && let Some(p) = L::proof::approval_problem(&c)
    {
        return Err(LpError::new(400, p));
    }
    let now = iso_now();
    let p = spread(
        &c,
        &json!({ "id": new_id("proof"), "from": from, "createdAt": now, "updatedAt": now }),
    );
    put(lp, company, p).await
}
pub async fn get_proof(lp: &Lp, company: &str, id: &str) -> R<Value> {
    sqlx::query_scalar::<_, Value>("select doc from abm_proof where company_id = $1 and id = $2")
        .bind(company)
        .bind(id)
        .fetch_optional(&lp.db)
        .await?
        .ok_or_else(|| LpError::new(404, "That proof isn't in the library"))
}
/// Change an item. Approving needs a source link (400 with what's missing).
pub async fn update_proof(lp: &Lp, company: &str, id: &str, b: &Value) -> R<Value> {
    let cur = get_proof(lp, company, id).await?;
    let c = L::proof::clean_proof(b, Some(&cur));
    if b["approved"] == json!(true) && !truthy(&c["approved"]) {
        return Err(LpError::new(
            400,
            L::proof::approval_problem(&c).unwrap_or_else(|| "Can't approve this yet".into()),
        ));
    }
    let mut p = spread(&cur, &c);
    p["id"] = json!(id);
    p["from"] = cur["from"].clone();
    p["createdAt"] = cur["createdAt"].clone();
    p["updatedAt"] = json!(iso_now());
    let p = put(lp, company, p).await?;
    recompile_live(lp, company).await;
    Ok(p)
}
pub async fn delete_proof(lp: &Lp, company: &str, id: &str) -> R<Value> {
    sqlx::query("delete from abm_proof where company_id = $1 and id = $2")
        .bind(company)
        .bind(id)
        .execute(&lp.db)
        .await?;
    recompile_live(lp, company).await;
    Ok(json!({ "ok": true }))
}
/// Live pages show the library's current approved items: rebuild their snapshots (a durable job, refresh.rs).
async fn recompile_live(lp: &Lp, company: &str) {
    super::refresh::start_refresh(lp, json!({ "companyId": company, "what": "company" })).await;
}

// ---- import -------------------------------------------------------------------------------------------------------------
fn private_host(h: &str) -> bool {
    static RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)^(localhost|127\.|10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.|169\.254\.|0\.|\[?::1\]?|.*\.internal$|.*\.local$)").expect("re")
    });
    RE.is_match(h)
}
fn kind_of_fact(t: &str, ty: &str) -> &'static str {
    let starts_quote = t.starts_with('“') || t.starts_with('"');
    if ty == "quote" || starts_quote {
        "quote"
    } else if ty == "number"
        || (!L::proof::numbers_in(t).is_empty() && t.encode_utf16().count() < 120)
    {
        "stat"
    } else {
        "case"
    }
}
fn from_fact(text: &str, ty: &str, source: Option<&str>, from: &str, topics: &[String]) -> Value {
    static Q: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r#"[“"]([^”"]{10,})[”"]\s*(.*)$"#).expect("re")
    });
    let kind = kind_of_fact(text, ty);
    let quote = Q.captures(text);
    let q2 = quote
        .as_ref()
        .and_then(|c| c.get(2))
        .map(|m| m.as_str().to_owned())
        .filter(|s| !s.is_empty());
    let n = L::proof::numbers_in(text).into_iter().next();
    let mut o = Map::new();
    o.insert("kind".into(), json!(kind));
    o.insert(
        "title".into(),
        json!(if kind == "quote" {
            js_slice(q2.as_deref().unwrap_or("Customer quote"), 160)
        } else {
            js_slice(text, 160)
        }),
    );
    if kind == "quote" {
        o.insert(
            "quote".into(),
            json!(
                quote
                    .as_ref()
                    .and_then(|c| c.get(1))
                    .map_or(text, |m| m.as_str())
            ),
        );
        if let Some(p) = quote
            .as_ref()
            .and_then(|c| c.get(2))
            .map(|m| m.as_str().split(',').next().unwrap_or("").trim().to_owned())
        {
            o.insert("person".into(), json!(p));
        }
    }
    let stats = match (&n, kind) {
        (Some(n), "stat") => {
            let label = text
                .replacen(n.as_str(), "", 1)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            json!([{ "value": n, "label": js_slice(&label, 80) }])
        }
        _ => json!([]),
    };
    o.insert("stats".into(), stats);
    if kind == "case" {
        o.insert("story".into(), json!(text));
    }
    o.insert(
        "tags".into(),
        json!({ "industries": topics.iter().take(4).collect::<Vec<_>>() }),
    );
    if let Some(s) = source.filter(|s| s.starts_with("http://") || s.starts_with("https://")) {
        o.insert("source".into(), json!(s));
    }
    o.insert("approved".into(), json!(false));
    o.insert("_from".into(), json!(from));
    Value::Object(o)
}
fn key_of(x: &Value) -> String {
    let pick = if truthy(&x["quote"]) {
        &x["quote"]
    } else if truthy(&x["story"]) {
        &x["story"]
    } else {
        &x["title"]
    };
    js_slice(&js_str(pick), 80).to_lowercase()
}
/// Bring proof in: `site` (the site read Brand already did), `brain` (Brain's customer results), `link` (one
/// customer-story page, read in code). Everything comes in unapproved.
pub async fn import_proof(lp: &Lp, company: &str, from: &str, url: &Value) -> R<Value> {
    let have = list_proof(lp, company).await?;
    let mut seen: Vec<String> = have.iter().map(key_of).collect();
    let mut out: Vec<Value> = vec![];
    let mut skipped = 0;
    let mut add = async |x: Value, from: &str, out: &mut Vec<Value>, skipped: &mut i64| -> R<()> {
        let k = key_of(&x);
        if k.is_empty() || seen.contains(&k) {
            *skipped += 1;
            return Ok(());
        }
        seen.push(k);
        let mut x = x;
        x["approved"] = json!(false);
        out.push(create_proof(lp, company, &x, from).await?);
        Ok(())
    };
    match from {
        "link" => {
            let bad = || LpError::new(400, "Paste the full link to a customer story");
            let u = url::Url::parse(js_str(url).trim()).map_err(|_| bad())?;
            if !matches!(u.scheme(), "http" | "https") || private_host(u.host_str().unwrap_or("")) {
                return Err(bad());
            }
            let html = fetch_html(lp, u.as_str()).await?;
            let got = L::proof::case_from_html(&html, u.as_str());
            if !truthy(&got["title"]) {
                return Err(LpError::new(
                    422,
                    "Couldn't read a story on that page. Add it by hand instead.",
                ));
            }
            let title = js_str(&got["title"]);
            let brand = title
                .split([':', '|', '–', '—', '-'])
                .next()
                .unwrap_or("")
                .trim()
                .to_owned();
            static VERB: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
                regex::Regex::new(r"(?i)\b(cut|saved|grew|reduced|how|went)\b").expect("re")
            });
            static SPLIT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
                regex::Regex::new(r"(?i)\s+(?:cut|saved|grew|reduced|went)\b").expect("re")
            });
            static HOW: std::sync::LazyLock<regex::Regex> =
                std::sync::LazyLock::new(|| regex::Regex::new(r"(?i)^how\s+").expect("re"));
            let customer = if VERB.is_match(&brand) {
                let first = SPLIT.split(&brand).next().unwrap_or("").to_owned();
                HOW.replace(&first, "").into_owned()
            } else {
                brand
            };
            let x = spread(&got, &json!({ "customer": customer, "tags": {} }));
            add(x, "link", &mut out, &mut skipped).await?;
        }
        "brain" => {
            let brain = base::brain_of(&lp.db, company).await;
            for f in brain["proof"].as_array().cloned().unwrap_or_default() {
                let topics: Vec<String> = f["topics"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(js_str)
                    .collect();
                let src = js_str(&f["source"]);
                let x = from_fact(
                    &js_str(&f["fact"]),
                    &js_str(&f["type"]),
                    Some(&src).filter(|s| !s.is_empty()).map(|s| s.as_str()),
                    "brain",
                    &topics,
                );
                add(x, "brain", &mut out, &mut skipped).await?;
            }
        }
        "site" => {
            let brain = base::brain_of(&lp.db, company).await;
            static SCH: std::sync::LazyLock<regex::Regex> =
                std::sync::LazyLock::new(|| regex::Regex::new(r"^https?://").expect("re"));
            let site = js_str(&brain["site"]);
            let d = SCH.replace(&site, "");
            let d = d.strip_prefix("www.").unwrap_or(&d);
            let domain = d.split('/').next().unwrap_or("").to_owned();
            if domain.is_empty() {
                return Err(LpError::new(
                    400,
                    "Add your website in Company › Brand first",
                ));
            }
            // Node `site/store.ts` cacheGet(domain, "auto"): a read under 7 days old that found something to sell.
            let r: Option<Value> = sqlx::query_scalar("select result from site_reads where domain = $1 and market = $2 and read_at > now() - interval '7 days'")
                .bind(&domain)
                .bind("auto")
                .fetch_optional(&lp.db)
                .await
                .ok()
                .flatten();
            let r = r.filter(|h| {
                truthy(&h["pitch"]) || h["offerings"].as_array().is_some_and(|a| !a.is_empty())
            });
            let proof = r
                .as_ref()
                .and_then(|r| r["proof"].as_array().cloned())
                .unwrap_or_default();
            if proof.is_empty() {
                return Err(LpError::new(
                    404,
                    "We haven't found customer results on your site yet. Paste a customer-story link instead.",
                ));
            }
            for f in proof.iter().take(30) {
                let u = js_str(&f["url"]);
                let x = from_fact(&js_str(&f["text"]), "", Some(u.as_str()), "site", &[]);
                add(x, "site", &mut out, &mut skipped).await?;
            }
        }
        _ => return Err(LpError::new(400, "Pick where to import from")),
    }
    Ok(json!({ "items": out, "skipped": skipped }))
}
/// A customer-story page's HTML (Node `fetchHtml`: 422 with the status when it fails, 422 when it isn't a web page).
async fn fetch_html(lp: &Lp, url: &str) -> R<String> {
    if let Some(f) = &lp.hooks.fetch {
        return f(url.to_owned())
            .await
            .ok_or_else(|| LpError::new(422, "That link isn't a web page"));
    }
    let r = super::safe_fetch(url, false, L::bot_ua::BOT_USER_AGENT, Some("text/html"))
        .await
        .map_err(|e| match e {
            super::FetchErr::Blocked => {
                LpError::new(400, "Paste the full link to a customer story")
            }
            super::FetchErr::Failed => LpError::new(422, "Couldn't open that page"),
        })?;
    if !r.status().is_success() {
        return Err(LpError::new(
            422,
            format!("That page answered {}", r.status().as_u16()),
        ));
    }
    let ty = r
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    if !ty.contains("html") {
        return Err(LpError::new(422, "That link isn't a web page"));
    }
    let body = String::from_utf8_lossy(&super::read_capped(r, 1_000_000).await).into_owned();
    Ok(js_slice(&body, 1_000_000))
}

// ---- ebooks -------------------------------------------------------------------------------------------------------------
pub async fn list_ebooks(lp: &Lp, company: &str) -> R<Vec<Value>> {
    Ok(sqlx::query_scalar(
        "select doc from abm_lp_ebooks where company_id = $1 order by updated_at desc",
    )
    .bind(company)
    .fetch_all(&lp.db)
    .await?)
}
/// One ebook with its `rev` (the row's version, for the editor's conflict check; never stored in the doc).
pub async fn get_ebook(lp: &Lp, company: &str, id: &str) -> R<Value> {
    let r = sqlx::query("select doc, version from abm_lp_ebooks where company_id = $1 and id = $2")
        .bind(company)
        .bind(id)
        .fetch_optional(&lp.db)
        .await?
        .ok_or_else(|| LpError::new(404, "That ebook isn't in the library"))?;
    let mut d: Value = r.get("doc");
    d["rev"] = json!(r.get::<i32, _>("version"));
    Ok(d)
}
pub async fn create_ebook(lp: &Lp, company: &str, b: &Value) -> R<Value> {
    let now = iso_now();
    let e = spread(
        &L::ebook::clean_ebook(b, None),
        &json!({ "id": new_id("eb"), "createdAt": now, "updatedAt": now }),
    );
    sqlx::query("insert into abm_lp_ebooks (company_id, id, doc) values ($1, $2, $3::jsonb)")
        .bind(company)
        .bind(js_str(&e["id"]))
        .bind(&e)
        .execute(&lp.db)
        .await?;
    create_proof(
        lp,
        company,
        &json!({ "kind": "asset", "title": e["title"], "assetId": e["id"], "tags": {} }),
        "manual",
    )
    .await?;
    Ok(e)
}
fn stale() -> LpError {
    LpError::code(409, "Someone else changed this ebook", "stale")
}
/// Change an ebook: whole, or only what changed (`base`, `eds`); a stale `rev` → 409 "stale".
pub async fn update_ebook(lp: &Lp, company: &str, id: &str, b: &Value) -> R<Value> {
    let cur = get_ebook(lp, company, id).await?;
    let want = is_integer(&b["rev"]).then(|| js_number(&b["rev"]) as i32);
    if want.is_some_and(|w| cur["rev"].as_i64() != Some(i64::from(w))) {
        return Err(stale());
    }
    let mut base_doc = cur.clone();
    if let Some(o) = base_doc.as_object_mut() {
        o.remove("rev");
    }
    let cleaned = if truthy(&b["base"]) || truthy(&b["eds"]) {
        let patched = L::ebook::apply_ebook_patch(&base_doc, b);
        L::ebook::clean_ebook(&patched, Some(&base_doc))
    } else {
        L::ebook::clean_ebook(b, Some(&base_doc))
    };
    let mut e = spread(&base_doc, &cleaned);
    e["id"] = json!(id);
    e["createdAt"] = cur["createdAt"].clone();
    e["updatedAt"] = json!(iso_now());
    let v: Option<i32> = sqlx::query_scalar("update abm_lp_ebooks set doc = $3::jsonb, version = version + 1, updated_at = now() where company_id = $1 and id = $2 and ($4::int is null or version = $4) returning version")
        .bind(company)
        .bind(id)
        .bind(&e)
        .bind(want)
        .fetch_optional(&lp.db)
        .await?;
    let v = v.ok_or_else(stale)?;
    let used =
        sqlx::query("select 1 from abm_lp_ebook_snaps where company_id = $1 and ebook_id = $2")
            .bind(company)
            .bind(id)
            .fetch_optional(&lp.db)
            .await?;
    if used.is_some() {
        recompile_live(lp, company).await;
    }
    e["rev"] = json!(v);
    Ok(e)
}
/// What the ebook editor loads once: the ebook, approved proof, the brand, and the page versions offering each edition.
pub async fn ebook_editor_model(lp: &Lp, company: &str, id: &str) -> R<Value> {
    let ebook = get_ebook(lp, company, id).await?;
    let lib = usable_proof(lp, company).await?;
    let brand = super::serve::brand_of(lp, company).await;
    let rows = sqlx::query("select doc, version from abm_lp_pages where company_id = $1 and doc->>'site' is null order by updated_at desc")
        .bind(company)
        .fetch_all(&lp.db)
        .await?;
    let mut uses = vec![];
    for r in rows {
        let mut d: Value = r.get("doc");
        d["rev"] = json!(r.get::<i32, _>("version"));
        let pg = L::lp::migrate_page(&d);
        let asset = pg["sections"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|x| x["kind"] == "asset" && x["f"]["asset"] == json!(id))
            .cloned();
        let mut vs = vec![
            json!({ "id": "base", "name": "Base", "letter": "B", "color": "#8a8a99", "audience": { "match": "all", "rules": [] } }),
        ];
        vs.extend(pg["versions"].as_array().cloned().unwrap_or_default());
        for v in vs {
            let Some(asset) = &asset else { continue };
            let base_v = v["id"] == "base";
            let ov = if base_v {
                json!({})
            } else {
                v["overrides"][js_str(&asset["id"]).as_str()]["fields"].clone()
            };
            let ov = if ov.is_object() { ov } else { json!({}) };
            let offered = if ov["asset"].is_null() {
                asset["f"]["asset"].clone()
            } else {
                ov["asset"].clone()
            };
            if offered != json!(id) {
                continue;
            }
            let fixed_v = if !ov["edition_id"].is_null() {
                ov["edition_id"].clone()
            } else if base_v {
                asset["f"]["edition_id"].clone()
            } else {
                json!("")
            };
            let fixed = js_str(&fixed_v);
            let ed = if base_v {
                if !fixed.is_empty() && fixed != L::ebook::BASE_EDITION {
                    ebook["editions"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .find(|e| e["id"] == json!(fixed))
                        .cloned()
                        .unwrap_or(Value::Null)
                } else {
                    Value::Null
                }
            } else {
                L::ebook::edition_for(
                    &ebook,
                    Some(&v),
                    Some(fixed.as_str()).filter(|f| !f.is_empty()),
                )
            };
            let auto = if base_v {
                Value::Null
            } else {
                L::ebook::edition_for(&ebook, Some(&v), None)
            };
            let ed_id = |x: &Value| {
                if x["id"].is_null() {
                    json!(L::ebook::BASE_EDITION)
                } else {
                    x["id"].clone()
                }
            };
            uses.push(json!({ "pageId": pg["id"], "pageName": pg["name"], "versionId": v["id"], "versionName": v["name"], "letter": v["letter"], "color": v["color"],
                "editionId": ed_id(&ed), "fixed": !fixed.is_empty(), "pin": fixed, "auto": ed_id(&auto), "assetSid": asset["id"], "rev": if pg["rev"].is_null() { json!(0) } else { pg["rev"].clone() } }));
        }
    }
    let proof: Vec<Value> = lib
        .as_object()
        .map(|o| o.values().cloned().collect())
        .unwrap_or_default();
    Ok(json!({ "ebook": ebook, "proof": proof, "brand": brand, "uses": uses }))
}
pub async fn delete_ebook(lp: &Lp, company: &str, id: &str) -> R<Value> {
    sqlx::query("delete from abm_lp_ebooks where company_id = $1 and id = $2")
        .bind(company)
        .bind(id)
        .execute(&lp.db)
        .await?;
    let gone: Vec<Value> = sqlx::query_scalar(
        "delete from abm_lp_ebook_snaps where company_id = $1 and ebook_id = $2 returning doc",
    )
    .bind(company)
    .bind(id)
    .fetch_all(&lp.db)
    .await?;
    let mut keys: Vec<String> = vec![];
    for d in &gone {
        for x in d["editions"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(_, x)| js_str(&x["pdf"]))
        {
            keys.push(x);
        }
        keys.extend(d["retired"].as_array().into_iter().flatten().map(js_str));
    }
    keys.sort();
    keys.dedup();
    for k in keys.into_iter().filter(|k| !k.is_empty()) {
        if let Err(e) = lp.files.delete(&k).await {
            eprintln!("lp ebook pdf delete {e:?}");
        }
    }
    sqlx::query(
        "delete from abm_proof where company_id = $1 and kind = 'asset' and doc->>'assetId' = $2",
    )
    .bind(company)
    .bind(id)
    .execute(&lp.db)
    .await?;
    Ok(json!({ "ok": true }))
}

// ---- the PDF ------------------------------------------------------------------------------------------------------------
/// The edition's PDF with the brand's fonts and logo (Node `ebookPdfFor`). Fonts and pictures are fetched only when
/// providers are live (never in mock mode or tests); without them the bundled Geist and no logo.
pub async fn pdf_for(lp: &Lp, e: &Value, edition: &str, brand: &Value, lib: &Value) -> Vec<u8> {
    let assets = if lp.env.mock && lp.hooks.bytes.is_none() {
        L::pdf::plain_assets()
    } else {
        let load_font = |family: String, w: u32| {
            let lp = lp.clone();
            async move {
                if lp.env.mock {
                    return None;
                }
                let css = super::fetch_text(&lp, &L::pdf::google_font_css_url(&family, w)).await?;
                let url = L::pdf::ttf_url_from_css(&css)?;
                super::fetch_bytes(&lp, &url, L::pdf::FONT_MAX_BYTES).await
            }
        };
        let load_image = |u: String| {
            let lp = lp.clone();
            async move {
                let ok = url::Url::parse(&u).ok().is_some_and(|x| {
                    L::pdf::fetch_allowed(&format!("{}:", x.scheme()), x.host_str().unwrap_or(""))
                });
                if !ok {
                    return None;
                }
                super::fetch_bytes(&lp, &u, L::pdf::IMAGE_MAX_BYTES).await
            }
        };
        L::pdf::pdf_assets(brand, load_font, load_image).await
    };
    L::pdf::ebook_pdf_for(e, Some(edition), brand, lib, &assets, None)
}
fn file_name(s: &str) -> String {
    let n: String = s
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ' ' | '.' | '-'))
        .collect();
    let n = js_slice(&n, 80);
    if n.is_empty() { "ebook".into() } else { n }
}

// ---- publishing editions (once per change) ------------------------------------------------------------------------------
fn sig(lp: &Lp, pub_id: &str, ed: &str) -> String {
    let mut m = Hmac::<Sha256>::new_from_slice(lp.env.tag_secret.as_bytes()).expect("hmac");
    m.update(format!("ebook|{pub_id}|{ed}").as_bytes());
    b64u(&m.finalize().into_bytes())[..16].to_owned()
}
/// The reader's path for an edition (the page that hands it out puts its own address in front).
pub fn reader_path(lp: &Lp, pub_id: &str, ed: &str) -> String {
    format!("/a/{pub_id}/{ed}?t={}", sig(lp, pub_id, ed))
}
fn stamp_of(s: &str) -> String {
    js_slice(&b64u(&Sha256::digest(s.as_bytes())), 12)
}
fn safe(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect()
}
/// Compile the given ebooks' editions (reader HTML + PDF), reusing what hasn't changed (Node `publishEbooks`).
/// Returns `{ <ebook id>: { pub, title, eds: { <edition>: { name, read, pdf? } } } }`.
pub async fn publish_ebooks(
    lp: &Lp,
    company: &str,
    ids: &[String],
    brand: &Value,
    lib: &Value,
) -> R<Value> {
    let mut out = Map::new();
    if ids.is_empty() {
        return Ok(Value::Object(out));
    }
    let books: Vec<Value> =
        sqlx::query_scalar("select doc from abm_lp_ebooks where company_id = $1 and id = any($2)")
            .bind(company)
            .bind(ids)
            .fetch_all(&lp.db)
            .await?;
    let snaps = sqlx::query("select pub, ebook_id, doc from abm_lp_ebook_snaps where company_id = $1 and ebook_id = any($2)")
        .bind(company)
        .bind(ids)
        .fetch_all(&lp.db)
        .await?;
    for e in books {
        let eid = js_str(&e["id"]);
        let prev: Option<Value> = snaps
            .iter()
            .find(|s| s.get::<String, _>("ebook_id") == eid)
            .map(|s| s.get("doc"));
        let pub_id = prev.as_ref().map(|p| js_str(&p["pub"])).unwrap_or_else(|| {
            format!(
                "a{}",
                b64u(&base::random_bytes(9))
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { 'x' })
                    .collect::<String>()
            )
        });
        let mut editions = Map::new();
        let mut eds = Map::new();
        let mut all = vec![json!({ "id": L::ebook::BASE_EDITION, "name": "Base edition" })];
        all.extend(e["editions"].as_array().cloned().unwrap_or_default());
        for ed in all {
            let ed_id = js_str(&ed["id"]);
            let blocks = L::ebook::edition_blocks(&e, Some(&ed_id), lib);
            let mut stamp_in = json!({ "blocks": blocks, "t": e["title"], "s": e["subtitle"], "m": e["meta"], "n": ed["name"], "c": ed["color"], "b": brand, "pdf": L::pdf::PDF_LOOK });
            // JSON.stringify leaves out undefined values.
            if let Some(o) = stamp_in.as_object_mut() {
                for k in ["t", "s", "m", "n", "c"] {
                    if o.get(k).is_some_and(Value::is_null)
                        && !e.as_object().is_some_and(|x| x.contains_key(k))
                    {
                        o.remove(k);
                    }
                }
                if ed["color"].is_null() {
                    o.remove("c");
                }
            }
            let stamp = stamp_of(&serde_json::to_string(&stamp_in).unwrap_or_default());
            let base_path = reader_path(lp, &pub_id, &ed_id);
            let prev_ed = prev
                .as_ref()
                .map(|p| p["editions"][ed_id.as_str()].clone())
                .unwrap_or(Value::Null);
            let mut pdf = if prev_ed["stamp"] == json!(stamp) && truthy(&prev_ed["pdf"]) {
                Some(js_str(&prev_ed["pdf"]))
            } else {
                None
            };
            if pdf.is_none() && lp.files.ready() {
                let key = format!(
                    "lp-ebooks/{}/{}_{}_{}.pdf",
                    safe(company),
                    safe(&eid),
                    safe(&ed_id),
                    safe(&stamp)
                );
                let bytes = pdf_for(lp, &e, &ed_id, brand, lib).await;
                match lp.files.put(&key, &bytes, "application/pdf").await {
                    Ok(()) => pdf = Some(key),
                    Err(err) => eprintln!("lp ebook pdf {err:?}"),
                }
            }
            let pdf_url = pdf.as_ref().map(|_| format!("{base_path}&pdf=1"));
            let html = L::ebook::reader_html(
                &e,
                Some(&ed_id),
                brand,
                lib,
                &pdf_url
                    .as_ref()
                    .map_or_else(|| json!({}), |u| json!({ "pdfUrl": u })),
                i64::from(L::pdf::this_year()),
            );
            let mut x = json!({ "name": ed["name"], "stamp": stamp });
            if let Some(p) = &pdf {
                x["pdf"] = json!(p);
            }
            x["html"] = json!(html);
            editions.insert(ed_id.clone(), x);
            let mut l = json!({ "name": ed["name"], "read": base_path });
            if let Some(u) = &pdf_url {
                l["pdf"] = json!(u);
            }
            eds.insert(ed_id, l);
        }
        let all_stamps: Vec<String> = editions.values().map(|x| js_str(&x["stamp"])).collect();
        let mut snap = json!({ "pub": pub_id, "companyId": company, "ebookId": eid, "title": e["title"], "editions": editions, "stamp": stamp_of(&all_stamps.join(".")) });
        let keep: Vec<String> = editions
            .values()
            .filter(|x| truthy(&x["pdf"]))
            .map(|x| js_str(&x["pdf"]))
            .collect();
        let mut replaced: Vec<String> = prev
            .as_ref()
            .and_then(|p| p["editions"].as_object().cloned())
            .unwrap_or_default()
            .values()
            .map(|x| js_str(&x["pdf"]))
            .filter(|k| !k.is_empty() && !keep.contains(k))
            .collect();
        replaced.dedup();
        let prev_retired: Vec<String> = prev
            .as_ref()
            .map(|p| {
                p["retired"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(js_str)
                    .collect()
            })
            .unwrap_or_default();
        if !replaced.is_empty() {
            let mut u: Vec<String> = vec![];
            for r in replaced {
                if !u.contains(&r) {
                    u.push(r);
                }
            }
            snap["retired"] = json!(u);
        } else if !prev_retired.is_empty() {
            snap["retired"] = json!(
                prev_retired
                    .iter()
                    .filter(|k| !keep.contains(k))
                    .collect::<Vec<_>>()
            );
        }
        let changed = prev
            .as_ref()
            .is_none_or(|p| p["stamp"] != snap["stamp"] || p["pub"] != json!(pub_id));
        if changed {
            let now_retired: Vec<String> = snap["retired"]
                .as_array()
                .into_iter()
                .flatten()
                .map(js_str)
                .collect();
            for k in prev_retired
                .iter()
                .filter(|k| !keep.contains(k) && !now_retired.contains(k))
            {
                if let Err(err) = lp.files.delete(k).await {
                    eprintln!("lp ebook pdf delete {err:?}");
                }
            }
            sqlx::query("insert into abm_lp_ebook_snaps (pub, company_id, ebook_id, stamp, doc) values ($1, $2, $3, $4, $5::jsonb)
        on conflict (company_id, ebook_id) do update set stamp = excluded.stamp, doc = excluded.doc, updated_at = now()")
                .bind(&pub_id)
                .bind(company)
                .bind(&eid)
                .bind(js_str(&snap["stamp"]))
                .bind(&snap)
                .execute(&lp.db)
                .await?;
            if let Ok(mut m) = lp.mem.editions.lock() {
                m.remove(&pub_id);
            }
        }
        out.insert(
            eid,
            json!({ "pub": pub_id, "title": e["title"], "eds": eds }),
        );
    }
    Ok(Value::Object(out))
}

// ---- the reader (public) ------------------------------------------------------------------------------------------------
fn ttl_ms() -> i64 {
    std::env::var("LP_SNAPSHOT_TTL_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60_000)
}
async fn snap_of(lp: &Lp, pub_id: &str) -> R<Option<Value>> {
    let now = chrono::Utc::now().timestamp_millis();
    let hit = lp
        .mem
        .editions
        .lock()
        .ok()
        .and_then(|m| m.get(pub_id).cloned());
    if let Some((at, Some(s))) = &hit {
        if now - at < ttl_ms() {
            return Ok(Some(s.clone()));
        }
        let st: Option<String> =
            sqlx::query_scalar("select stamp from abm_lp_ebook_snaps where pub = $1")
                .bind(pub_id)
                .fetch_optional(&lp.db)
                .await?;
        if st.as_deref() == s["stamp"].as_str() {
            if let Ok(mut m) = lp.mem.editions.lock() {
                m.insert(pub_id.to_owned(), (now, Some(s.clone())));
            }
            return Ok(Some(s.clone()));
        }
    }
    let r: Option<Value> = sqlx::query_scalar("select doc from abm_lp_ebook_snaps where pub = $1")
        .bind(pub_id)
        .fetch_optional(&lp.db)
        .await?;
    if let Ok(mut m) = lp.mem.editions.lock() {
        match &r {
            None => {
                m.remove(pub_id);
            }
            Some(d) => {
                if m.len() > 300 {
                    m.clear();
                }
                m.insert(pub_id.to_owned(), (now, Some(d.clone())));
            }
        }
    }
    Ok(r)
}
fn id_ok(s: &str, min: usize) -> bool {
    (min..=40).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}
/// One reader request (Node `serveEbook`): (status, headers, body) — the edition's HTML, or its PDF (a signed
/// link redirect, or the bytes from the local folder). Anything wrong is the same 404 page.
pub async fn serve_ebook(
    lp: &Lp,
    pub_id: &str,
    ed: &str,
    t: Option<&str>,
    pdf: bool,
) -> R<(u16, Vec<(String, String)>, Vec<u8>)> {
    let nf = || {
        (
            404,
            vec![("content-type".to_owned(), "text/html; charset=utf-8".to_owned())],
            "<!doctype html><title>Not found</title><p style=\"font:16px system-ui;padding:40px\">This link isn’t valid.</p>".as_bytes().to_vec(),
        )
    };
    let good = id_ok(pub_id, 4)
        && id_ok(ed, 2)
        && t.is_some_and(|t| {
            !t.is_empty() && base::same(t.as_bytes(), sig(lp, pub_id, ed).as_bytes())
        });
    if !good {
        return Ok(nf());
    }
    let Some(s) = snap_of(lp, pub_id).await? else {
        return Ok(nf());
    };
    let e = &s["editions"][ed];
    if !e.is_object() {
        return Ok(nf());
    }
    let h = |k: &str, v: String| (k.to_owned(), v);
    if pdf {
        let key = js_str(&e["pdf"]);
        if key.is_empty() {
            return Ok(nf());
        }
        if let Some(url) = lp.files.signed_url(&key) {
            return Ok((
                302,
                vec![
                    h("location", url),
                    h("cache-control", "private, max-age=300".into()),
                ],
                vec![],
            ));
        }
        let Some(bytes) = lp.files.read_local(&key).await else {
            return Ok(nf());
        };
        let title = js_str(&s["title"]);
        let name = file_name(&if ed == L::ebook::BASE_EDITION {
            title
        } else {
            format!("{title} - {}", js_str(&e["name"]))
        });
        return Ok((
            200,
            vec![
                h("content-type", "application/pdf".into()),
                h(
                    "content-disposition",
                    format!("attachment; filename=\"{name}.pdf\""),
                ),
                h("cache-control", "private, max-age=3600".into()),
            ],
            bytes,
        ));
    }
    Ok((
        200,
        vec![
            h("content-type", "text/html; charset=utf-8".into()),
            h("cache-control", "private, max-age=300".into()),
            h("etag", format!("\"{}\"", js_str(&e["stamp"]))),
            h("x-robots-tag", "noindex".into()),
            h("x-content-type-options", "nosniff".into()),
            h("referrer-policy", "strict-origin-when-cross-origin".into()),
        ],
        js_str(&e["html"]).into_bytes(),
    ))
}

/// A signed-in preview of an edition: rendered fresh, no PDF.
pub async fn preview_ebook(lp: &Lp, company: &str, id: &str, ed: &str) -> R<String> {
    let e = get_ebook(lp, company, id).await?;
    let lib = usable_proof(lp, company).await?;
    let brand = super::serve::brand_of(lp, company).await;
    let ed = if ed.is_empty() {
        L::ebook::BASE_EDITION
    } else {
        ed
    };
    Ok(L::ebook::reader_html(
        &e,
        Some(ed),
        &brand,
        &lib,
        &json!({}),
        i64::from(L::pdf::this_year()),
    ))
}
/// A signed-in PDF of an edition (the editor's "Download PDF"): built fresh, never stored. (bytes, file name)
pub async fn preview_ebook_pdf(lp: &Lp, company: &str, id: &str, ed: &str) -> R<(Vec<u8>, String)> {
    let e = get_ebook(lp, company, id).await?;
    let lib = usable_proof(lp, company).await?;
    let brand = super::serve::brand_of(lp, company).await;
    let edition = if !ed.is_empty() && ed != L::ebook::BASE_EDITION {
        e["editions"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|x| x["id"] == json!(ed))
            .cloned()
    } else {
        None
    };
    let ed_id = edition
        .as_ref()
        .map_or_else(|| L::ebook::BASE_EDITION.to_owned(), |x| js_str(&x["id"]));
    let bytes = pdf_for(lp, &e, &ed_id, &brand, &lib).await;
    let title = js_str(&e["title"]);
    let name = file_name(&match &edition {
        Some(x) => format!("{title} - {}", js_str(&x["name"])),
        None => title,
    });
    Ok((bytes, name))
}
