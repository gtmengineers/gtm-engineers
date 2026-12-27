//! Personalized pages (Node `pipeline/abm-lp/pages.ts`): what we know about the customer and their accounts, pages,
//! audience versions, and a version per company written on the company's AI.

use super::base::{self, js_str, new_id, truthy};
use super::{Lp, LpError, R, iso_now};
use gtm_lp_render as L;
use serde_json::{Map, Value, json};
use sqlx::Row;

// ---- JS helpers --------------------------------------------------------------------------------------------------------
/// JS `s.slice(0, n)` (UTF-16 units).
pub fn js_slice(s: &str, n: usize) -> String {
    let mut used = 0;
    let mut out = String::new();
    for c in s.chars() {
        used += c.len_utf16();
        if used > n {
            break;
        }
        out.push(c);
    }
    out
}
/// JS `Number(x)`.
pub fn js_number(v: &Value) -> f64 {
    match v {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => {
            let t = s.trim();
            if t.is_empty() {
                0.0
            } else if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
                i64::from_str_radix(h, 16).map_or(f64::NAN, |x| x as f64)
            } else if t == "Infinity" || t == "+Infinity" {
                f64::INFINITY
            } else if t == "-Infinity" {
                f64::NEG_INFINITY
            } else if t
                .bytes()
                .all(|c| c.is_ascii_digit() || matches!(c, b'.' | b'-' | b'+' | b'e' | b'E'))
            {
                t.parse().unwrap_or(f64::NAN)
            } else {
                f64::NAN
            }
        }
        Value::Array(a) => match a.len() {
            0 => 0.0,
            1 => js_number(&Value::String(js_str(&a[0]))),
            _ => f64::NAN,
        },
        Value::Object(_) => f64::NAN,
    }
}
/// JS `Number.isInteger(x)` on a JSON value.
pub fn is_integer(v: &Value) -> bool {
    v.as_f64()
        .is_some_and(|f| f.is_finite() && f.fract() == 0.0)
}
/// JS `Math.round`.
pub fn js_round(f: f64) -> f64 {
    (f + 0.5).floor()
}
fn strip_tags(s: &str) -> String {
    static RE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"<[^>]*>").expect("re"));
    RE.replace_all(s, "").into_owned()
}
/// Node `clean`: no tags, spaces squeezed, trimmed, cut to n.
pub fn clean(v: &Value, n: usize) -> String {
    static SP: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"[ \t]+").expect("re"));
    let s = strip_tags(&js_str(v));
    js_slice(SP.replace_all(&s, " ").trim(), n)
}
/// A link as saved: http(s), mailto:, tel:, #anchor, /path, or a logo tag, however long. A bare "acme.com/demo" or an
/// email address gets its https:// or mailto:. Anything else is kept as typed: the editor and Publish say it won't work
/// (`publish_check::link_problems`), and a page never shows it as a link (the renderer's `link`).
pub fn ok_link(v: &Value) -> String {
    static A: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(
            r"(?i)^(https?://\S+|mailto:[^\s@]+@\S+|tel:\+?[\d().\-]+(;\S*)?|#[\w-]*|/\S*)$",
        )
        .expect("re")
    });
    static B: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"^\{\{(company\.logo|you\.customer_logo)(\|[^{}]*)?\}\}$").expect("re")
    });
    static BARE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)^([a-z0-9-]+\.)+[a-z]{2,}([/?#]\S*)?$").expect("re")
    });
    static MAIL: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)^[^\s@:/]+@([a-z0-9-]+\.)+[a-z]{2,}$").expect("re")
    });
    let s = js_str(v);
    let s = s.trim();
    // "tel: +1 (212) 555-0100": spaces go, as a phone link has none.
    let tel = s
        .get(..4)
        .filter(|p| p.eq_ignore_ascii_case("tel:"))
        .map(|_| s.split_whitespace().collect::<String>());
    let s = tel.as_deref().unwrap_or(s);
    if A.is_match(s) || B.is_match(s) {
        s.to_owned()
    } else if BARE.is_match(s) {
        format!("https://{s}")
    } else if MAIL.is_match(s) {
        format!("mailto:{s}")
    } else {
        s.to_owned()
    }
}
fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
/// `obj[k] = v` when v is Some (JS: an undefined value is left out of the JSON).
fn put(o: &mut Map<String, Value>, k: &str, v: Option<&Value>) {
    if let Some(v) = v {
        o.insert(k.into(), v.clone());
    }
}
/// A key's value when the key is there (JS: not undefined).
fn has<'a>(o: &'a Value, k: &str) -> Option<&'a Value> {
    o.as_object().and_then(|m| m.get(k))
}

// ---- what we know: the customer and their target accounts --------------------------------------------------------------
/// The customer: name, offer, buyer, a proof line, competitors (Node `seedOf`).
pub async fn seed_of(lp: &Lp, company: &str) -> Value {
    // The plan's ICPs read as one: their titles, and the first offer that's set.
    let plan_icps = async {
        match crate::abm_flow::store::load(&lp.db, company).await {
            Ok((doc, _)) => crate::abm_flow::icps::plan_icps(&lp.db, company, &doc).await,
            Err(_) => vec![],
        }
    };
    let (b, rows) = tokio::join!(base::brain_of(&lp.db, company), plan_icps);
    let icp = crate::abm_flow::icps::merged(&rows);
    let proofs = b["proof"].as_array().cloned().unwrap_or_default();
    let proof = proofs
        .iter()
        .find(|p| p["type"] == "case study")
        .or(proofs.first());
    let or = |a: &Value, b: Value| if truthy(a) { a.clone() } else { b };
    let titles: Vec<String> = icp["titles"]
        .as_array()
        .into_iter()
        .flatten()
        .take(2)
        .map(js_str)
        .collect();
    let buyer = if !titles.join(" and ").is_empty() {
        json!(titles.join(" and "))
    } else {
        or(&b["buyers"], json!(""))
    };
    let mut out = json!({
        "you": or(&b["company"], json!("Your company")),
        "offer": or(&icp["offer"], or(&b["offerings"][0], json!("[What you sell]"))),
        "buyer": buyer,
    });
    if let Some(p) = proof {
        let fact = js_str(&p["fact"]);
        out["proofTitle"] = json!(js_slice(&fact, 90));
        let src = js_str(&p["source"]);
        out["proofBody"] = json!(if src.is_empty() {
            fact
        } else {
            format!("{fact} ({src})")
        });
    }
    out["customers"] = json!([]);
    out["competitors"] = b["competitors"].clone();
    out["proofs"] = json!(proofs);
    out
}
fn report_text(a: &Value, k: &str) -> Option<Value> {
    has(a, "report")
        .and_then(|r| has(r, k))
        .and_then(|x| has(x, "text"))
        .cloned()
}
/// The target accounts, each with its tag values (Node `accountsOf`).
pub async fn accounts_of(lp: &Lp, company: &str) -> R<Vec<Value>> {
    let ((doc, _), seed, customers) = tokio::join!(
        async {
            base::flow_load(&lp.db, company)
                .await
                .unwrap_or((json!({ "accounts": [] }), 0))
        },
        seed_of(lp, company),
        base::customers(&lp.db, company)
    );
    let you = js_str(&seed["you"]);
    let customers = json!(customers);
    let mut out = vec![];
    for a in doc["accounts"].as_array().into_iter().flatten() {
        let mut b = Map::new();
        put(&mut b, "id", has(a, "id"));
        put(&mut b, "name", has(a, "name"));
        put(&mut b, "domain", has(a, "domain"));
        if truthy(&a["crm"]["id"]) {
            b.insert("crmId".into(), a["crm"]["id"].clone());
        }
        if truthy(&a["crm"]["zohoId"]) {
            b.insert("zohoId".into(), a["crm"]["zohoId"].clone());
        }
        put(&mut b, "industry", has(a, "industry"));
        put(&mut b, "employees", has(a, "employees"));
        put(&mut b, "stage", has(a, "stage"));
        put(&mut b, "angle", report_text(a, "angle").as_ref());
        let facts: Vec<Value> = if truthy(&a["report"]) {
            let r = &a["report"];
            let mut fs = vec![
                r["business"].clone(),
                r["motion"].clone(),
                r["gaps"].clone(),
            ];
            fs.extend(r["signals"].as_array().cloned().unwrap_or_default());
            fs.into_iter()
                .filter(|f| truthy(&f["text"]) && f["text"] != "Not found")
                .collect()
        } else {
            vec![]
        };
        b.insert("facts".into(), json!(facts));
        let base_v = Value::Object(b.clone());
        let emails: Vec<String> = a["people"]
            .as_array()
            .into_iter()
            .flatten()
            .chain(a["others"].as_array().into_iter().flatten())
            .map(|p| js_str(&p["email"]).trim().to_lowercase())
            .filter(|e| e.contains('@'))
            .collect();
        if !emails.is_empty() {
            b.insert("emails".into(), json!(emails));
        }
        let mut tags = L::tags::account_tags(a);
        let industry = a["industry"].as_str();
        if let (Some(t), Value::Object(y)) = (
            tags.as_object_mut(),
            L::tags::you_tags(&you, industry, &seed["proofs"], &customers),
        ) {
            for (k, v) in y {
                t.insert(k, v);
            }
        }
        let mut with = base_v;
        with["tags"] = tags;
        b.insert("tags".into(), L::lp::tag_values(&with, &you));
        out.push(Value::Object(b));
    }
    Ok(out)
}
/// What audience rules read about each account (Node `toAudience`).
pub fn to_audience(a: &Value) -> Value {
    let mut o = Map::new();
    for k in ["id", "name", "domain", "industry", "employees", "stage"] {
        put(&mut o, k, has(a, k));
    }
    if truthy(&a["tier"]) {
        o.insert("tier".into(), a["tier"].clone());
    }
    if a["lists"].as_array().is_some_and(|l| !l.is_empty()) {
        o.insert("lists".into(), a["lists"].clone());
    }
    if truthy(&a["tags"]["company.country"]) {
        o.insert("country".into(), a["tags"]["company.country"].clone());
    }
    put(&mut o, "tags", has(a, "tags"));
    Value::Object(o)
}

// ---- pages -------------------------------------------------------------------------------------------------------------
pub async fn list_pages(lp: &Lp, company: &str) -> R<Vec<Value>> {
    let rows = sqlx::query(
        "select doc, status from abm_lp_pages where company_id = $1 order by updated_at desc",
    )
    .bind(company)
    .fetch_all(&lp.db)
    .await?;
    let counts = sqlx::query("select page_id, status, count(*) n from abm_lp_versions where company_id = $1 group by 1, 2")
        .bind(company)
        .fetch_all(&lp.db)
        .await?;
    let mut out = vec![];
    for r in rows {
        let mut doc: Value = r.get("doc");
        let status: String = r.get("status");
        let audiences: Vec<Value> = doc["versions"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|v| {
                let mut o = Map::new();
                for k in ["id", "name", "letter", "color"] {
                    put(&mut o, k, has(v, k));
                }
                Value::Object(o)
            })
            .collect();
        let mut vs = Map::new();
        for c in counts
            .iter()
            .filter(|c| Some(c.get::<String, _>("page_id").as_str()) == doc["id"].as_str())
        {
            vs.insert(c.get("status"), json!(c.get::<i64, _>("n")));
        }
        doc["status"] = json!(status);
        doc["audiences"] = json!(audiences);
        doc["versions"] = Value::Object(vs);
        out.push(doc);
    }
    Ok(out)
}
pub async fn get_page(lp: &Lp, company: &str, id: &str) -> R<Value> {
    let r = sqlx::query(
        "select doc, status, version from abm_lp_pages where company_id = $1 and id = $2",
    )
    .bind(company)
    .bind(id)
    .fetch_optional(&lp.db)
    .await?
    .ok_or_else(|| LpError::new(404, "Page not found"))?;
    let mut doc: Value = r.get("doc");
    doc["status"] = json!(r.get::<String, _>("status"));
    doc["rev"] = json!(r.get::<i32, _>("version"));
    Ok(L::lp::migrate_page(&doc))
}
fn without_rev(page: &Value) -> Value {
    let mut d = page.clone();
    if let Some(o) = d.as_object_mut() {
        o.remove("rev");
    }
    d
}
fn stale_err() -> LpError {
    LpError::code(409, "Someone else changed this page", "stale")
}
async fn put_doc(lp: &Lp, company: &str, page: &mut Value, if_rev: &Value) -> R<()> {
    let want = is_integer(if_rev).then(|| js_number(if_rev) as i32);
    let v: Option<i32> = sqlx::query_scalar("update abm_lp_pages set doc = $3::jsonb, slug = $4, version = version + 1, updated_at = now() where company_id = $1 and id = $2 and ($5::int is null or version = $5) returning version")
        .bind(company)
        .bind(js_str(&page["id"]))
        .bind(without_rev(page))
        .bind(js_str(&page["slug"]))
        .bind(want)
        .fetch_optional(&lp.db)
        .await?;
    let v = v.ok_or_else(stale_err)?;
    page["rev"] = json!(v);
    Ok(())
}
fn stale(cur: &Value, if_rev: &Value) -> R<()> {
    if is_integer(if_rev) && cur["rev"].as_f64() != Some(js_number(if_rev)) {
        return Err(stale_err());
    }
    Ok(())
}
pub async fn slug_check(lp: &Lp, company: &str, id: &str, want: &str) -> R<Value> {
    let slug = L::lp::slugify(want);
    let hit =
        sqlx::query("select 1 from abm_lp_pages where company_id = $1 and slug = $2 and id <> $3")
            .bind(company)
            .bind(&slug)
            .bind(id)
            .fetch_optional(&lp.db)
            .await?;
    Ok(json!({ "slug": slug, "taken": hit.is_some() }))
}
async fn free_slug(lp: &Lp, company: &str, want: &str, own: &str) -> R<String> {
    let b = L::lp::slugify(want);
    let mut s = b.clone();
    let mut i = 2;
    while sqlx::query("select 1 from abm_lp_pages where company_id = $1 and slug = $2 and id <> $3")
        .bind(company)
        .bind(&s)
        .bind(own)
        .fetch_optional(&lp.db)
        .await?
        .is_some()
    {
        s = format!("{b}-{i}");
        i += 1;
    }
    Ok(s)
}
async fn insert(lp: &Lp, company: &str, p: Value) -> R<Value> {
    let id = new_id("lp");
    let slug = free_slug(lp, company, &js_str(&p["name"]), "").await?;
    let mut page = p;
    page["id"] = json!(id);
    page["slug"] = json!(slug);
    sqlx::query("insert into abm_lp_pages (id, company_id, slug, status, doc) values ($1, $2, $3, 'draft', $4::jsonb)")
        .bind(&id)
        .bind(company)
        .bind(&slug)
        .bind(&page)
        .execute(&lp.db)
        .await?;
    Ok(page)
}
/// `b.name?.trim()` as a string when given.
fn name_of(b: &Value) -> String {
    b["name"]
        .as_str()
        .map(|s| s.trim().to_owned())
        .unwrap_or_default()
}

/// A new page: from a template, a page you like (its sections, read from the link), your own site, a design, a brief.
pub async fn create_page(lp: &Lp, company: &str, b: &Value) -> R<Value> {
    let seed = seed_of(lp, company).await;
    let from = b["from"].as_str().unwrap_or("");
    if from == "link" {
        let url = js_str(&b["url"]).trim().to_owned();
        static RE: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(r"^https://[^\s/]+\.\S+").expect("re"));
        if !RE.is_match(&url) {
            return Err(LpError::new(
                400,
                "Paste a full link that starts with https://",
            ));
        }
        let tpl = b["template"]
            .as_str()
            .filter(|t| L::lp::template_keys().contains(t));
        let mut p = match structure_of(lp, company, &url).await {
            Ok(kinds) => from_kinds(&kinds, &seed),
            Err(e) if !e.is_internal() && tpl.is_some() => {
                L::lp::from_template(tpl.unwrap_or_default(), &seed, now_ms())
            }
            Err(e) => return Err(e),
        };
        let host = url::Url::parse(&url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
            .unwrap_or_default();
        let n = js_slice(&name_of(b), 80);
        p["name"] = json!(if n.is_empty() {
            format!("Like {}", host.strip_prefix("www.").unwrap_or(&host))
        } else {
            n
        });
        p["source"] = json!({ "kind": "link", "url": url });
        return insert(lp, company, p).await;
    }
    if from == "site" {
        let bad = || LpError::new(400, "Paste the full address of a page on your site");
        let u = url::Url::parse(js_str(&b["url"]).trim()).map_err(|_| bad())?;
        if u.scheme() != "https" && u.scheme() != "http" {
            return Err(bad());
        }
        let host = u.host_str().unwrap_or("");
        let host = host.strip_prefix("www.").unwrap_or(host);
        let path = u.path();
        let iso = iso_now();
        let n = name_of(b);
        let name = if n.is_empty() {
            format!("{host}{}", if path == "/" { " home page" } else { path })
        } else {
            n
        };
        let origin = u.origin().ascii_serialization();
        let p = json!({ "name": name, "template": "site", "status": "draft", "sections": [], "parts": {}, "seo": { "title": "", "description": "" },
            "source": { "kind": "site", "url": u.as_str() }, "site": { "url": format!("{origin}{path}"), "path": if path.is_empty() { "/" } else { path }, "marks": [] }, "createdAt": iso, "updatedAt": iso });
        return insert(lp, company, p).await;
    }
    if from == "design" {
        let key = b["design"].as_str().unwrap_or("");
        if !L::designs::design_keys().contains(&key) {
            return Err(LpError::new(400, "Pick a design"));
        }
        let mut p = L::designs::from_design(key, &seed, now_ms(), b["brandColors"] == json!(true));
        let n = name_of(b);
        if !n.is_empty() {
            p["name"] = json!(n);
        }
        return insert(lp, company, p).await;
    }
    let tpl = b["template"]
        .as_str()
        .filter(|t| L::lp::template_keys().contains(t))
        .unwrap_or(if from == "brief" { "demo" } else { "" });
    if tpl.is_empty() {
        return Err(LpError::new(400, "Pick a template"));
    }
    let mut p = L::lp::from_template(tpl, &seed, now_ms());
    if from == "brief" {
        let brief = js_str(&b["brief"]).trim().to_owned();
        if brief.encode_utf16().count() < 10 {
            return Err(LpError::new(
                400,
                "Say what the page is for, in a sentence or two",
            ));
        }
        p["source"] = json!({ "kind": "brief", "brief": brief });
        if b["write"] != json!(false)
            && let Err(e) = draft_from_brief(lp, company, &mut p, &brief, &seed).await
            && !e.not_connected
        {
            eprintln!("lp brief {}", e.message);
        }
    }
    let n = name_of(b);
    if !n.is_empty() {
        p["name"] = json!(n);
    }
    insert(lp, company, p).await
}

/// The person's edits: sections, parts, name, slug, SEO, holdout, recognize (Node `savePage`).
pub async fn save_page(lp: &Lp, company: &str, id: &str, patch: &Value) -> R<Value> {
    let cur = get_page(lp, company, id).await?;
    stale(&cur, &patch["rev"])?;
    let mut next = cur.clone();
    next["updatedAt"] = json!(iso_now());
    if let Some(n) = patch["name"].as_str() {
        let n = js_slice(n.trim(), 80);
        if !n.is_empty() {
            next["name"] = json!(n);
        }
    }
    if let Some(s) = patch["slug"].as_str() {
        let want = if s.is_empty() {
            js_str(&next["name"])
        } else {
            s.to_owned()
        };
        let slug = free_slug(lp, company, &want, id).await?;
        next["slug"] = json!(slug);
        if slug != js_str(&cur["slug"]) && truthy(&cur["publishedAt"]) {
            let mut old: Vec<String> = vec![js_str(&cur["slug"])];
            for x in cur["oldSlugs"].as_array().into_iter().flatten().map(js_str) {
                if !old.contains(&x) {
                    old.push(x);
                }
            }
            let old: Vec<String> = old.into_iter().filter(|x| *x != slug).take(20).collect();
            next["oldSlugs"] = json!(old);
        }
    }
    if let Some(ss) = patch["sections"].as_array() {
        next["sections"] = json!(ss.iter().filter_map(clean_section).collect::<Vec<_>>());
    }
    if truthy(&patch["site"]) && truthy(&next["site"]) {
        let ps = &patch["site"];
        let marks = if let Some(pm) = ps["marks"].as_array() {
            json!(
                next["site"]["marks"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|m| pm.iter().any(|x| x["id"] == m["id"]))
                    .map(|m| {
                        let mut m = m.clone();
                        let l = clean(
                            &pm.iter()
                                .find(|x| x["id"] == m["id"])
                                .map(|x| x["label"].clone())
                                .unwrap_or(Value::Null),
                            60,
                        );
                        if !l.is_empty() {
                            m["label"] = json!(l);
                        }
                        m
                    })
                    .collect::<Vec<_>>()
            )
        } else {
            next["site"]["marks"].clone()
        };
        next["site"]["ipMatch"] = json!(truthy(&ps["ipMatch"]));
        next["site"]["marks"] = marks;
    }
    if patch["parts"].is_object() {
        next["parts"] = clean_parts(&patch["parts"], &next["sections"], &next["site"]["marks"]);
    }
    if has(patch, "recognize").is_some() && !truthy(&next["site"]) {
        let a = js_number(if patch["recognize"]["after"].is_null() {
            &Value::Null
        } else {
            &patch["recognize"]["after"]
        });
        next["recognize"] = if a > 0.0 {
            json!({ "after": js_round(a).clamp(2.0, 30.0) as i64 })
        } else {
            Value::Null
        };
    }
    if truthy(&patch["seo"]) {
        let sp = &patch["seo"];
        let field = |k: &str, n: usize| match has(sp, k) {
            None => cur["seo"][k].clone(),
            Some(v) => json!(clean(v, n)),
        };
        let mut seo =
            json!({ "title": field("title", 90), "description": field("description", 200) });
        let google = has(sp, "google").unwrap_or(&cur["seo"]["google"]);
        if *google == json!(false) {
            seo["google"] = json!(false);
        }
        let img = has(sp, "image").unwrap_or(&cur["seo"]["image"]);
        if truthy(img) {
            if own_upload(company, img) {
                seo["image"] = img.clone();
            } else if has(sp, "image").is_some() {
                return Err(LpError::new(400, "Upload the picture again"));
            }
        }
        next["seo"] = seo;
    }
    if has(patch, "holdout").is_some() {
        let h = js_number(&patch["holdout"]);
        let h = if h.is_nan() { 0.0 } else { h };
        next["holdout"] = json!(js_round(h).clamp(0.0, 50.0) as i64);
    }
    let mut next = L::versions::fold_rules(next);
    let ids: Vec<String> = next["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| js_str(&s["id"]))
        .collect();
    let vs: Vec<Value> = next["versions"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|mut v| {
            if let Some(o) = v["overrides"].as_object() {
                v["overrides"] = Value::Object(
                    o.iter()
                        .filter(|(k, _)| ids.contains(k))
                        .map(|(k, x)| (k.clone(), x.clone()))
                        .collect(),
                );
            }
            v
        })
        .collect();
    next["versions"] = json!(vs);
    // A live page's edits stay a draft until "Publish changes": visitors keep the published copy.
    if cur["status"] == "live" && !truthy(&cur["site"]) && next["published"].is_null() {
        next["published"] = L::lp::live_copy(&cur);
    }
    put_doc(lp, company, &mut next, &patch["rev"]).await?;
    if cur["status"] == "live" && truthy(&cur["site"]) {
        edge(lp, company, &next, Some(js_str(&cur["slug"]))).await;
    }
    Ok(next)
}
/// What still stops a page going live: sample proof or placeholders left (`lib/lp-publish-check.ts`).
pub fn publish_problems(lp: &Lp, page: &Value) -> Vec<Value> {
    if lp.env.no_sample_check {
        vec![]
    } else {
        L::publish_check::publish_check(page)
    }
}
fn must_be_clean(lp: &Lp, page: &Value, what: &str) -> R<()> {
    let links = L::publish_check::link_problems(page);
    if !links.is_empty() {
        return Err(LpError::code(
            409,
            L::publish_check::link_line(&links),
            "link",
        ));
    }
    let ps = publish_problems(lp, page);
    if ps.is_empty() {
        return Ok(());
    }
    Err(LpError::code(
        409,
        format!("{what}: {}", L::publish_check::problem_line(&ps)),
        "sample",
    ))
}
/// Node `share.ts` `ownUpload`: a picture this company uploaded for a page.
pub fn own_upload(company: &str, key: &Value) -> bool {
    let co: String = company
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    let co = if co.is_empty() { "x".to_owned() } else { co };
    key.as_str()
        .is_some_and(|k| gtm_files::safe_key(k) && k.starts_with(&format!("lp-share/{co}/up-")))
}
/// A live page changed: its edge files and served snapshot, rebuilt by a durable job (refresh.rs).
pub async fn edge(lp: &Lp, company: &str, page: &Value, prev: Option<String>) {
    super::refresh::start_refresh(
        lp,
        json!({ "companyId": company, "what": "page", "pageId": js_str(&page["id"]), "page": page, "prev": prev }),
    )
    .await;
}
/// Rebuild a live page's served snapshot.
pub async fn recompile(lp: &Lp, company: &str, page_id: &str) {
    if let Err(e) = super::snapshot::publish_snapshot(lp, company, page_id).await {
        eprintln!("lp snapshot {e}");
    }
}
pub async fn delete_page(lp: &Lp, company: &str, id: &str) -> R<()> {
    let _ = super::snapshot::drop_snapshot(lp, company, id).await;
    sqlx::query("delete from abm_lp_versions where company_id = $1 and page_id = $2")
        .bind(company)
        .bind(id)
        .execute(&lp.db)
        .await?;
    sqlx::query("delete from abm_lp_pages where company_id = $1 and id = $2")
        .bind(company)
        .bind(id)
        .execute(&lp.db)
        .await?;
    Ok(())
}
/// Publish (or publish the changes to a live page), or unpublish. Publishing checks for sample words first.
pub async fn set_live(lp: &Lp, company: &str, id: &str, live: bool) -> R<Value> {
    let p = get_page(lp, company, id).await?;
    if live {
        must_be_clean(lp, &p, "Replace the sample words before publishing")?;
    }
    let prev_slug = p["published"]["slug"].as_str().map(str::to_owned);
    let mut doc = p.clone();
    doc["status"] = json!(if live { "live" } else { "draft" });
    if live {
        doc["publishedAt"] = json!(iso_now());
    }
    if let Some(o) = doc.as_object_mut() {
        o.shift_remove("published");
    }
    sqlx::query("update abm_lp_pages set status = $3, doc = $4::jsonb, updated_at = now() where company_id = $1 and id = $2")
        .bind(company)
        .bind(id)
        .bind(if live { "live" } else { "draft" })
        .bind(without_rev(&doc))
        .execute(&lp.db)
        .await?;
    if !live {
        super::snapshot::drop_snapshot(lp, company, id).await?;
    }
    if let Err(e) = super::edge::sync_page(lp, company, &doc, prev_slug.as_deref()).await {
        eprintln!("lp edge {e}");
    }
    if live {
        super::snapshot::publish_snapshot(lp, company, id).await?;
    }
    Ok(doc)
}

// ---- audience versions ---------------------------------------------------------------------------------------------------
async fn write_doc(lp: &Lp, company: &str, page: &mut Value, if_rev: &Value) -> R<()> {
    page["updatedAt"] = json!(iso_now());
    // Live: version changes wait for "Publish changes" too; the copy visitors see is taken before this write.
    if page["status"] == "live" && !truthy(&page["site"]) && page["published"].is_null() {
        page["published"] = L::lp::live_copy(&get_page(lp, company, &js_str(&page["id"])).await?);
    }
    put_doc(lp, company, page, if_rev).await?;
    if page["status"] == "live" && truthy(&page["site"]) {
        recompile(lp, company, &js_str(&page["id"])).await;
    }
    Ok(())
}
fn kind_fields(kind: &str) -> Vec<Value> {
    L::lp::fields()[kind]
        .as_array()
        .cloned()
        .unwrap_or_default()
}
fn picks(kind: &str) -> &'static [&'static str] {
    if kind == "asset" {
        &L::ebook::ASSET_PICKS
    } else {
        &[]
    }
}
fn clean_overrides(page: &Value, o: &Value) -> Value {
    let mut out = Map::new();
    let Some(o) = o.as_object() else {
        return json!({});
    };
    for (sid, v) in o {
        let Some(sec) = page["sections"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|x| x["id"] == json!(sid))
        else {
            continue;
        };
        if v.is_null() {
            out.insert(sid.clone(), Value::Null);
            continue;
        }
        let kind = js_str(&sec["kind"]);
        let fs = kind_fields(&kind);
        let mut keys: Vec<String> = fs.iter().map(|f| js_str(&f["key"])).collect();
        keys.extend(picks(&kind).iter().map(|s| (*s).to_owned()));
        let links: Vec<String> = fs
            .iter()
            .filter(|f| truthy(&f["link"]))
            .map(|f| js_str(&f["key"]))
            .collect();
        let mut x = Map::new();
        if let Some(fm) = v["fields"].as_object() {
            let mut f = Map::new();
            for (k, val) in fm.iter().filter(|(k, _)| keys.contains(k)) {
                let nv = if val.is_null() {
                    Value::Null
                } else if links.contains(k) {
                    json!(ok_link(val))
                } else {
                    json!(strip_tags(&js_str(val)))
                };
                f.insert(k.clone(), nv);
            }
            x.insert("fields".into(), Value::Object(f));
        }
        if has(v, "hidden").is_some() {
            let h = if v["hidden"] == json!(true) {
                json!(true)
            } else if v["hidden"] == json!(false) && truthy(&sec["hidden"]) {
                json!(false)
            } else {
                Value::Null
            };
            x.insert("hidden".into(), h);
        }
        if has(v, "proof").is_some() {
            let p: Vec<String> = v["proof"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .map(|x| clean(x, 60))
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            x.insert("proof".into(), json!(p));
        }
        if has(v, "image").is_some() && truthy(&v["image"]) {
            let mut im = Map::new();
            let u = ok_link(&v["image"]["url"]);
            if !u.is_empty() {
                im.insert("url".into(), json!(u));
            }
            let il = clean(&v["image"]["illo"], 20);
            if !il.is_empty() {
                im.insert("illo".into(), json!(il));
            }
            x.insert("image".into(), Value::Object(im));
        }
        out.insert(sid.clone(), Value::Object(x));
    }
    Value::Object(out)
}
fn hex6(v: &Value) -> Option<String> {
    let s = js_str(v);
    (s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|c| c.is_ascii_hexdigit()))
        .then_some(s)
}
/// Add an audience version (Node `createVersion`).
pub async fn create_version(lp: &Lp, company: &str, page_id: &str, b: &Value) -> R<Value> {
    let mut page = get_page(lp, company, page_id).await?;
    stale(&page, &b["rev"])?;
    let vs = page["versions"].as_array().cloned().unwrap_or_default();
    if vs.len() >= 20 {
        return Err(LpError::new(400, "A page can have up to 20 versions"));
    }
    let name = clean(&b["name"], 40);
    if name.is_empty() {
        return Err(LpError::new(400, "Name the version"));
    }
    let now = iso_now();
    let from = if truthy(&b["copyFrom"]) {
        vs.iter().find(|x| x["id"] == b["copyFrom"]).cloned()
    } else {
        None
    };
    let taken: Vec<String> = vs.iter().map(|x| js_str(&x["letter"])).collect();
    let id = new_id("v");
    let mut v = Map::new();
    v.insert("id".into(), json!(id));
    v.insert("name".into(), json!(name));
    v.insert(
        "letter".into(),
        json!(L::versions::letter_for(&name, &taken)),
    );
    v.insert(
        "color".into(),
        json!(
            hex6(&b["color"])
                .map_or_else(|| L::versions::color_for(&json!(vs)), |c| c.to_lowercase())
        ),
    );
    if let Some(a) = hex6(&b["accent"]) {
        v.insert("accent".into(), json!(a));
    }
    let ed = if b["edition"].is_null() {
        from.as_ref()
            .map(|f| f["edition"].clone())
            .unwrap_or(Value::Null)
    } else {
        b["edition"].clone()
    };
    if truthy(&ed) {
        v.insert("edition".into(), json!(clean(&ed, 60)));
    }
    v.insert(
        "audience".into(),
        L::versions::clean_audience(&b["audience"]),
    );
    v.insert("priority".into(), json!(0));
    let base_o = from
        .as_ref()
        .map(|f| f["overrides"].clone())
        .unwrap_or(json!({}));
    v.insert(
        "overrides".into(),
        L::versions::merge_overrides(&base_o, &clean_overrides(&page, &b["overrides"])),
    );
    v.insert(
        "status".into(),
        json!(if b["status"] == "ready" {
            "ready"
        } else {
            "draft"
        }),
    );
    v.insert("createdAt".into(), json!(now));
    v.insert("updatedAt".into(), json!(now));
    let at = if is_integer(&b["priority"]) {
        (js_number(&b["priority"]) - 1.0).clamp(0.0, vs.len() as f64) as usize
    } else {
        vs.len()
    };
    let mut all = vs.clone();
    all.insert(at, Value::Object(v));
    for (i, x) in all.iter_mut().enumerate() {
        x["priority"] = json!(i + 1);
    }
    page["versions"] = json!(all);
    write_doc(lp, company, &mut page, &b["rev"]).await?;
    let version = page["versions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|x| x["id"] == json!(id))
        .cloned()
        .unwrap_or(Value::Null);
    Ok(json!({ "page": page, "version": version }))
}
/// Change a version (Node `updateVersion`).
pub async fn update_version(
    lp: &Lp,
    company: &str,
    page_id: &str,
    vid: &str,
    b: &Value,
) -> R<Value> {
    let mut page = get_page(lp, company, page_id).await?;
    stale(&page, &b["rev"])?;
    let cleaned = clean_overrides(&page, &b["overrides"]);
    let vs = page["versions"]
        .as_array_mut()
        .ok_or_else(|| LpError::new(404, "Version not found"))?;
    let v = vs
        .iter_mut()
        .find(|x| x["id"] == json!(vid))
        .ok_or_else(|| LpError::new(404, "Version not found"))?;
    if has(b, "name").is_some() {
        let n = clean(&b["name"], 40);
        if !n.is_empty() {
            v["name"] = json!(n);
        }
    }
    if has(b, "color").is_some()
        && let Some(c) = hex6(&b["color"])
    {
        v["color"] = json!(c.to_lowercase());
    }
    if has(b, "accent").is_some() {
        match (truthy(&b["accent"]), hex6(&b["accent"])) {
            (true, Some(a)) => v["accent"] = json!(a.to_lowercase()),
            _ => {
                if let Some(o) = v.as_object_mut() {
                    o.remove("accent");
                }
            }
        }
    }
    if has(b, "edition").is_some() {
        if truthy(&b["edition"]) {
            v["edition"] = json!(clean(&b["edition"], 60));
        } else if let Some(o) = v.as_object_mut() {
            o.remove("edition");
        }
    }
    if has(b, "audience").is_some() {
        v["audience"] = L::versions::clean_audience(&b["audience"]);
    }
    if b["status"] == "ready" || b["status"] == "draft" {
        v["status"] = b["status"].clone();
    }
    if has(b, "overrides").is_some() {
        v["overrides"] = L::versions::merge_overrides(&v["overrides"], &cleaned);
    }
    v["updatedAt"] = json!(iso_now());
    write_doc(lp, company, &mut page, &b["rev"]).await?;
    let version = page["versions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|x| x["id"] == json!(vid))
        .cloned()
        .unwrap_or(Value::Null);
    Ok(json!({ "page": page, "version": version }))
}
pub async fn reorder_versions(
    lp: &Lp,
    company: &str,
    page_id: &str,
    order: &Value,
    rev: &Value,
) -> R<Value> {
    let mut page = get_page(lp, company, page_id).await?;
    stale(&page, rev)?;
    let vs = page["versions"].as_array().cloned().unwrap_or_default();
    let mut out: Vec<Value> = vec![];
    for id in order.as_array().into_iter().flatten() {
        if let Some(v) = vs.iter().find(|v| v["id"] == *id)
            && !out.iter().any(|x| x["id"] == v["id"])
        {
            out.push(v.clone());
        }
    }
    for v in &vs {
        if !out.iter().any(|x| x["id"] == v["id"]) {
            out.push(v.clone());
        }
    }
    for (i, x) in out.iter_mut().enumerate() {
        x["priority"] = json!(i + 1);
    }
    page["versions"] = json!(out);
    write_doc(lp, company, &mut page, rev).await?;
    Ok(json!({ "page": page }))
}
pub async fn delete_version(
    lp: &Lp,
    company: &str,
    page_id: &str,
    vid: &str,
    rev: &Value,
) -> R<Value> {
    let mut page = get_page(lp, company, page_id).await?;
    stale(&page, rev)?;
    let vs = page["versions"].as_array().cloned().unwrap_or_default();
    if !vs.iter().any(|v| v["id"] == json!(vid)) {
        return Err(LpError::new(404, "Version not found"));
    }
    let mut out: Vec<Value> = vs.into_iter().filter(|v| v["id"] != json!(vid)).collect();
    for (i, x) in out.iter_mut().enumerate() {
        x["priority"] = json!(i + 1);
    }
    page["versions"] = json!(out);
    write_doc(lp, company, &mut page, rev).await?;
    Ok(json!({ "page": page }))
}

fn valid_id(v: &Value) -> Option<String> {
    let s = js_str(v);
    (s.len() >= 2
        && s.len() <= 40
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-'))
    .then_some(s)
}
/// One section from the editor, cleaned (Node `cleanSection`).
fn clean_section(s: &Value) -> Option<Value> {
    let kind = js_str(&s["kind"]);
    let fs = L::lp::fields()[kind.as_str()].as_array()?;
    let mut f = Map::new();
    for fl in fs {
        let key = js_str(&fl["key"]);
        let v = &s["f"][key.as_str()];
        let x = if truthy(&fl["link"]) {
            ok_link(v)
        } else {
            strip_tags(&js_str(v))
        };
        let present = s["f"].as_object().is_some_and(|o| o.contains_key(&key));
        if !x.is_empty() || (truthy(&s["f"]) && present) {
            f.insert(key, json!(x));
        }
    }
    for k in picks(&kind) {
        let v = js_str(&s["f"][*k]);
        if valid_id(&json!(v)).is_some() {
            f.insert((*k).into(), json!(v));
        }
    }
    let mut o = Map::new();
    o.insert(
        "id".into(),
        json!(valid_id(&s["id"]).unwrap_or_else(|| L::lp::sid(now_ms()))),
    );
    o.insert("kind".into(), json!(kind));
    o.insert("f".into(), Value::Object(f));
    if s["hidden"] == json!(true) {
        o.insert("hidden".into(), json!(true));
    }
    if L::layouts::is_layout(&kind, &s["layout"]) {
        o.insert("layout".into(), s["layout"].clone());
    }
    Some(Value::Object(o))
}
fn clean_parts(parts: &Value, sections: &Value, marks: &Value) -> Value {
    let mut ok: Vec<String> = vec![];
    for s in sections.as_array().into_iter().flatten() {
        for f in kind_fields(&js_str(&s["kind"])) {
            if !truthy(&f["link"]) {
                ok.push(L::lp::part_id(&js_str(&s["id"]), &js_str(&f["key"])));
            }
        }
    }
    for m in marks.as_array().into_iter().flatten() {
        ok.push(format!("{}.v", js_str(&m["id"])));
    }
    let mut out = Map::new();
    for (id, r) in parts.as_object().into_iter().flatten() {
        let how = r["how"].as_str().unwrap_or("");
        if !ok.contains(id) || !["field", "claude", "rule", "stage"].contains(&how) {
            continue;
        }
        let mut x = Map::new();
        x.insert("how".into(), json!(how));
        for (k, n) in [("text", 300), ("instruction", 600), ("fallback", 300)] {
            if truthy(&r[k]) {
                x.insert(k.into(), json!(clean(&r[k], n)));
            }
        }
        if let Some(rs) = r["rules"].as_array() {
            let rules: Vec<Value> = rs
                .iter()
                .take(12)
                .map(|y| json!({ "if": clean(&y["if"], 60), "then": clean(&y["then"], 300) }))
                .filter(|y| truthy(&y["if"]) && truthy(&y["then"]))
                .collect();
            x.insert("rules".into(), json!(rules));
        }
        if truthy(&r["byStage"]) && r["byStage"].is_object() {
            let m: Map<String, Value> = r["byStage"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(k, v)| (k.clone(), clean(v, 300)))
                .filter(|(_, v)| !v.is_empty())
                .map(|(k, v)| (k, json!(v)))
                .collect();
            x.insert("byStage".into(), Value::Object(m));
        }
        let max = js_number(&r["max"]);
        if max > 0.0 {
            x.insert(
                "max".into(),
                base::jnum(if max >= 400.0 { 400.0 } else { max }),
            );
        }
        out.insert(id.clone(), Value::Object(x));
    }
    Value::Object(out)
}

// ---- a page you like: read its sections -----------------------------------------------------------------------------------
const KINDS_READ: [&str; 16] = [
    "hero",
    "logos",
    "problem",
    "benefits",
    "steps",
    "case",
    "quote",
    "compare",
    "numbers",
    "speakers",
    "takeaways",
    "form",
    "calendar",
    "tour",
    "cta",
    "faq",
];
async fn structure_of(lp: &Lp, company: &str, url: &str) -> R<Vec<String>> {
    let Some(p) = lp.providers.as_ref().filter(|_| !lp.env.mock) else {
        return Ok(["hero", "logos", "benefits", "case", "quote", "form"]
            .map(String::from)
            .to_vec());
    };
    let schema = json!({ "type": "object", "required": ["sections"], "properties": { "sections": { "type": "array", "items": { "type": "object", "required": ["kind"], "properties": { "kind": { "type": "string", "enum": KINDS_READ } } } } } });
    let input = json!({ "url": url, "schema": schema, "instruction": format!("List this landing page's sections from top to bottom, each as one kind: {}. hero is the top block with the main headline and button; logos is a strip of customer logos; form is a sign-up or contact form.", KINDS_READ.join(", ")) });
    let mut o = gtm_providers::CallOptions::new(company, format!("lp-structure:{url}"));
    o.max_cost_usd = Some(0.02);
    let mut at = gtm_providers::Attempts::default();
    let r = p
        .call("treg.web.extract.structured", &input, &o, &mut at, now_ms())
        .await
        .map_err(|e| LpError::internal(e.0))?;
    let got = if r.status < 400 {
        [
            &r.body["output"]["sections"],
            &r.body["sections"],
            &r.body["data"]["sections"],
        ]
        .into_iter()
        .find(|v| !v.is_null())
        .cloned()
    } else {
        None
    };
    let kinds: Vec<String> = got
        .and_then(|g| g.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(|x| js_str(&x["kind"]))
        .filter(|k| KINDS_READ.contains(&k.as_str()))
        .take(14)
        .collect();
    if kinds.len() < 2 {
        return Err(LpError::new(
            422,
            "Couldn’t read that page’s sections. Try another link, or start from a template.",
        ));
    }
    Ok(if kinds[0] == "hero" {
        kinds
    } else {
        std::iter::once("hero".to_owned()).chain(kinds).collect()
    })
}
fn from_kinds(kinds: &[String], seed: &Value) -> Value {
    let bank: Vec<Value> = L::lp::template_keys()
        .iter()
        .flat_map(|t| {
            L::lp::from_template(t, seed, now_ms())["sections"]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .collect();
    let mut b = L::lp::from_template("demo", seed, now_ms());
    let sections: Vec<Value> = kinds
        .iter()
        .map(|k| {
            let mut x = bank
                .iter()
                .find(|s| s["kind"] == json!(k))
                .cloned()
                .unwrap_or_else(|| {
                    let f: Map<String, Value> = kind_fields(k)
                        .iter()
                        .map(|f| (js_str(&f["key"]), json!("")))
                        .collect();
                    json!({ "kind": k, "f": f })
                });
            if let Some(o) = x.as_object_mut() {
                o.remove("layout");
                o.remove("id");
            }
            let mut o = x.as_object().cloned().unwrap_or_default();
            o.insert("id".into(), json!(L::lp::sid(now_ms())));
            Value::Object(o)
        })
        .collect();
    let hero = js_str(&sections[0]["id"]);
    b["template"] = json!("link");
    b["sections"] = json!(sections);
    b["parts"] = json!({ L::lp::part_id(&hero, "headline"): { "how": "claude", "instruction": "Name the company and the problem research found, tied to what we sell. Under 12 words.", "max": 80 } });
    b
}

// ---- a brief: the AI writes the page's words --------------------------------------------------------------------------
async fn draft_from_brief(
    lp: &Lp,
    company: &str,
    p: &mut Value,
    brief: &str,
    seed: &Value,
) -> Result<(), gtm_ai::Error> {
    if lp.env.writer_mock && !base::writer_connected(&lp.db, company).await {
        return Err(super::not_connected());
    }
    let mut want = vec![];
    for s in p["sections"].as_array().into_iter().flatten() {
        let kind = js_str(&s["kind"]);
        for f in kind_fields(&kind).iter().filter(|f| !truthy(&f["link"])) {
            let key = js_str(&f["key"]);
            want.push(json!({ "id": L::lp::part_id(&js_str(&s["id"]), &key), "label": format!("{kind} {}", js_str(&f["label"])), "now": s["f"].get(&key).cloned().unwrap_or(json!("")) }));
        }
    }
    let props: Map<String, Value> = want
        .iter()
        .map(|w| (js_str(&w["id"]), json!({ "type": "string" })))
        .collect();
    let schema = json!({ "type": "object", "properties": props });
    let out = lp.write(&format!("Write the words for a B2B landing page. Brief: {brief}. Keep the same parts; replace each [placeholder] with real words from the facts, or leave it if you don't know. Keep every {{{{tag}}}} exactly as written (it is filled per company). Lists stay one item per line, \"Title | text\" where shown. Plain words, no hype. {}", crate::b::write_in::line_for(&lp.db, company).await), &schema,
        &json!({ "we_sell": seed["offer"], "company": seed["you"], "buyer": seed["buyer"], "parts": want })).await?;
    for s in p["sections"].as_array_mut().into_iter().flatten() {
        let (id, kind) = (js_str(&s["id"]), js_str(&s["kind"]));
        for f in kind_fields(&kind) {
            let key = js_str(&f["key"]);
            if let Some(v) = out[L::lp::part_id(&id, &key)]
                .as_str()
                .filter(|v| !v.trim().is_empty())
            {
                s["f"][key.as_str()] = json!(v.trim());
            }
        }
    }
    Ok(())
}
/// New page › Describe the page: write the base page's words from its kept brief (Node `fillFromBrief`).
pub async fn fill_from_brief(lp: &Lp, company: &str, id: &str) -> R<Value> {
    let mut p = get_page(lp, company, id).await?;
    let brief = p["source"]["brief"]
        .as_str()
        .map(str::trim)
        .unwrap_or("")
        .to_owned();
    if brief.is_empty() {
        return Err(LpError::new(400, "This page has no brief to write from"));
    }
    let seed = seed_of(lp, company).await;
    if let Err(e) = draft_from_brief(lp, company, &mut p, &brief, &seed).await {
        if e.not_connected {
            return Err(LpError::code(
                409,
                "The AI will fill the words once you connect your AI in Settings › Your AI",
                "connect_ai",
            ));
        }
        return Err(e.into());
    }
    save_page(lp, company, id, &json!({ "sections": p["sections"] })).await
}

// ---- versions per company ---------------------------------------------------------------------------------------------
pub async fn list_versions(lp: &Lp, company: &str, page_id: &str) -> R<Vec<Value>> {
    let rows = sqlx::query(
        "select doc, status from abm_lp_versions where company_id = $1 and page_id = $2",
    )
    .bind(company)
    .bind(page_id)
    .fetch_all(&lp.db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let mut d: Value = r.get("doc");
            d["status"] = json!(r.get::<String, _>("status"));
            d
        })
        .collect())
}
async fn put_version(lp: &Lp, company: &str, v: &Value) -> R<()> {
    sqlx::query("insert into abm_lp_versions (page_id, company_id, account_id, status, doc) values ($1, $2, $3, $4, $5::jsonb)
    on conflict (page_id, account_id) do update set status = excluded.status, doc = excluded.doc, updated_at = now()")
        .bind(js_str(&v["pageId"]))
        .bind(company)
        .bind(js_str(&v["accountId"]))
        .bind(js_str(&v["status"]))
        .bind(v)
        .execute(&lp.db)
        .await?;
    Ok(())
}
fn fill(text: &str, a: &Value, you: &str) -> String {
    L::tags::fill_tags(text, Some(&L::lp::tag_values(a, you)), false).text
}
/// Write company versions: the ids given (Node `writeVersions`), else the first 5 / all without one.
pub async fn write_versions(
    lp: &Lp,
    company: &str,
    page_id: &str,
    sample_rest: (bool, bool),
    account_ids: Option<&[String]>,
) -> R<Value> {
    let page = get_page(lp, company, page_id).await?;
    let accs = accounts_of(lp, company).await?;
    let have = list_versions(lp, company, page_id).await?;
    let seed = seed_of(lp, company).await;
    let you = js_str(&seed["you"]);
    let competitors: Vec<String> = seed["competitors"]
        .as_array()
        .into_iter()
        .flatten()
        .map(js_str)
        .collect();
    let done: Vec<String> = have.iter().map(|v| js_str(&v["accountId"])).collect();
    let pick: Vec<&Value> = match account_ids.filter(|a| !a.is_empty()) {
        Some(ids) => accs
            .iter()
            .filter(|a| ids.contains(&js_str(&a["id"])))
            .collect(),
        None => accs
            .iter()
            .filter(|a| !done.contains(&js_str(&a["id"])))
            .take(if sample_rest.1 { 500 } else { 5 })
            .collect(),
    };
    if pick.is_empty() {
        return Ok(json!({ "written": 0 }));
    }
    let claude: Vec<(String, Value)> = page["parts"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, r)| r["how"] == "claude")
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let can_write = if claude.is_empty() {
        true
    } else {
        lp.writer_ready(company).await
    };
    // What we sell to each company: the first offer its ICPs name, else the plan's.
    let flow = crate::abm_flow::store::load(&lp.db, company)
        .await
        .ok()
        .map(|x| x.0);
    let mut written = 0;
    for a in pick {
        let offer = match flow.as_ref().and_then(|f| {
            crate::abm_flow::js::arr(&f["accounts"])
                .iter()
                .find(|x| x["id"] == a["id"])
                .map(|x| (f, x))
        }) {
            Some((f, x)) => crate::abm_flow::icps::first_offer(
                &crate::abm_flow::icps::account_icps(&lp.db, company, f, Some(x)).await,
            )
            .map_or_else(|| seed["offer"].clone(), Value::String),
            None => seed["offer"].clone(),
        };
        let (mut values, mut why) = L::lp::computed(&page, a, &you);
        let mut v = json!({ "pageId": page_id, "accountId": a["id"], "status": "draft", "values": {}, "why": {}, "flags": [], "edited": [], "at": iso_now() });
        if !claude.is_empty() && !can_write {
            v["status"] = json!("waiting");
            v["error"] = json!("Waiting for your Claude");
        } else if !claude.is_empty() {
            let props: Map<String, Value> = claude.iter().map(|(id, r)| {
                let max = if truthy(&r["max"]) { format!(" At most {} characters.", js_str(&r["max"])) } else { String::new() };
                (id.clone(), json!({ "type": "string", "description": format!("{}{max}", js_str(&r["instruction"])) }))
            }).collect();
            let parts: Vec<Value> = claude
                .iter()
                .map(|(id, r)| {
                    let mut o = Map::new();
                    o.insert("id".into(), json!(id));
                    put(&mut o, "instruction", has(r, "instruction"));
                    o.insert(
                        "now".into(),
                        json!(fill(&on_version(&page, a, id), a, &you)),
                    );
                    Value::Object(o)
                })
                .collect();
            let ctx = json!({ "company": a["name"], "industry": or_empty(&a["industry"]), "stage": or_empty(&a["stage"]), "angle": or_empty(&a["angle"]), "facts": a.get("facts").cloned().unwrap_or(json!([])), "known": a.get("tags").cloned().unwrap_or(json!({})), "we_sell": offer, "our_company": seed["you"], "parts": parts });
            match lp.write(&format!("Write the personalized parts of our landing page for {}. Use only the facts given; never invent numbers. If there's nothing to go on for a part, return an empty string for it. {}", js_str(&a["name"]), crate::b::write_in::line_for(&lp.db, company).await), &json!({ "type": "object", "properties": props }), &ctx).await {
                Ok(out) => {
                    for (id, r) in &claude {
                        let t = js_str(&out[id.as_str()]).trim().to_owned();
                        if !t.is_empty() && gtm_ai::writer::copy_problems(&t).iter().all(|p| *p == "too long") {
                            values[id.as_str()] = json!(t);
                            why[id.as_str()] = json!(source_why(&t, a));
                        } else if truthy(&r["fallback"]) {
                            values[id.as_str()] = json!(fill(&js_str(&r["fallback"]), a, &you));
                            why[id.as_str()] = json!("Fallback: nothing to go on");
                        }
                    }
                }
                Err(e) => {
                    v["status"] = json!("failed");
                    v["error"] = json!(js_slice(&e.message, 140));
                }
            }
        }
        v["flags"] = json!(L::lp::check_version(&page, a, &values, &competitors));
        v["values"] = values;
        v["why"] = why;
        put_version(lp, company, &v).await?;
        written += 1;
    }
    if written > 0 && page["status"] == "live" {
        recompile(lp, company, page_id).await;
    }
    Ok(json!({ "written": written }))
}
fn or_empty(v: &Value) -> Value {
    if v.is_null() { json!("") } else { v.clone() }
}
/// A part's words on the audience version this account sees, else the page's own.
fn on_version(page: &Value, a: &Value, id: &str) -> String {
    let (sid, key) = id.split_once('.').unwrap_or((id, ""));
    if truthy(&page["site"]) || page["versions"].as_array().is_none_or(Vec::is_empty) {
        return L::lp::original(page, id);
    }
    let r = L::versions::resolve(
        page,
        &json!({ "accountId": a["id"] }),
        &json!({ "accounts": [to_audience(a)], "fill": false }),
    );
    r["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|x| x["id"] == json!(sid))
        .and_then(|x| x["f"][key].as_str().map(str::to_owned))
        .unwrap_or_else(|| L::lp::original(page, id))
}
fn source_why(t: &str, a: &Value) -> String {
    static W: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"[a-z]{5,}").expect("re"));
    let lower = t.to_lowercase();
    let words: Vec<&str> = W.find_iter(&lower).map(|m| m.as_str()).collect();
    let mut best: Option<(&Value, usize)> = None;
    for f in a["facts"].as_array().into_iter().flatten() {
        let ft = js_str(&f["text"]).to_lowercase();
        let n = W
            .find_iter(&ft)
            .filter(|w| words.contains(&w.as_str()))
            .count();
        if best.is_none_or(|b| n > b.1) {
            best = Some((f, n));
        }
    }
    match best {
        Some((f, n)) if n >= 2 => {
            let src = js_str(&f["source"]);
            format!(
                "Research: {}{}",
                js_slice(&js_str(&f["text"]), 120),
                if src.is_empty() {
                    String::new()
                } else {
                    format!(" | {src}")
                }
            )
        }
        _ if truthy(&a["angle"]) => "Angle from research".into(),
        _ => "Written by the AI".into(),
    }
}
/// Start writing in the background: rows show "writing" at once (Node `startWriting`).
pub async fn start_writing(
    lp: &Lp,
    company: &str,
    page_id: &str,
    sample_rest: (bool, bool),
    account_ids: Option<Vec<String>>,
) -> R<Value> {
    get_page(lp, company, page_id).await?;
    let accs = accounts_of(lp, company).await?;
    let have = list_versions(lp, company, page_id).await?;
    let done: Vec<String> = have
        .iter()
        .filter(|v| v["status"] != "failed" && v["status"] != "waiting")
        .map(|v| js_str(&v["accountId"]))
        .collect();
    let ids: Vec<String> = match account_ids.as_ref().filter(|a| !a.is_empty()) {
        Some(want) => accs
            .iter()
            .map(|a| js_str(&a["id"]))
            .filter(|id| want.contains(id))
            .collect(),
        None => accs
            .iter()
            .map(|a| js_str(&a["id"]))
            .filter(|id| !done.contains(id))
            .take(if sample_rest.1 { 500 } else { 5 })
            .collect(),
    };
    let at = iso_now();
    for id in &ids {
        let cur = have.iter().find(|v| js_str(&v["accountId"]) == *id);
        let v = json!({ "pageId": page_id, "accountId": id, "status": "writing", "values": cur.map_or(json!({}), |c| c["values"].clone()), "why": cur.map_or(json!({}), |c| c["why"].clone()), "flags": [], "edited": [], "at": at });
        put_version(lp, company, &v).await?;
    }
    if !ids.is_empty() {
        // A durable job: a restart mid-way carries on the versions still being written.
        crate::durable::start(
            &lp.db,
            "lp_write_versions",
            company,
            json!({ "pageId": page_id, "accountIds": ids }),
            json!({}),
            None,
            write_versions_runner(lp.clone()),
        )
        .await
        .map_err(|e| {
            eprintln!("lp write start {e}");
            LpError::new(503, "That didn't start. Try again.")
        })?;
    }
    Ok(json!({ "started": ids.len() }))
}
/// Writes the versions still "writing" for the job's companies (safe to run again).
pub fn write_versions_runner(lp: Lp) -> crate::durable::Runner {
    crate::durable::runner(move |c: crate::durable::Ctx| {
        let lp = lp.clone();
        async move {
            let page_id = c.input["pageId"].as_str().unwrap_or("").to_owned();
            let ids: Vec<String> = c.input["accountIds"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_str().map(str::to_owned))
                .collect();
            let left: Vec<String> = sqlx::query_scalar("select account_id from abm_lp_versions where company_id = $1 and page_id = $2 and account_id = any($3::text[]) and status = 'writing'")
                .bind(&c.owner)
                .bind(&page_id)
                .bind(&ids)
                .fetch_all(&lp.db)
                .await
                .map_err(|e| format!("\u{0}{e}"))?;
            if !left.is_empty()
                && let Err(e) =
                    write_versions(&lp, &c.owner, &page_id, (false, false), Some(&left)).await
            {
                eprintln!("lp write {e}");
            }
            Ok(None)
        }
    })
}
/// One company's version: edit a part, revert it, or approve (Node `editVersion`).
pub async fn edit_version(
    lp: &Lp,
    company: &str,
    page_id: &str,
    account_id: &str,
    b: &Value,
) -> R<Value> {
    let page = get_page(lp, company, page_id).await?;
    let mut v = list_versions(lp, company, page_id)
        .await?
        .into_iter()
        .find(|x| x["accountId"] == json!(account_id))
        .ok_or_else(|| LpError::new(404, "No version for that company yet"))?;
    if let Some(vals) = b["values"].as_object() {
        for (id, t) in vals {
            if !truthy(&page["parts"][id.as_str()]) {
                continue;
            }
            v["values"][id.as_str()] = json!(clean(t, usize::MAX));
            v["why"][id.as_str()] = json!("Edited by you");
            if let Some(ed) = v["edited"].as_array_mut()
                && !ed.contains(&json!(id))
            {
                ed.push(json!(id));
            }
        }
    }
    if truthy(&b["revert"]) {
        let r = js_str(&b["revert"]);
        if let Some(o) = v["values"].as_object_mut() {
            o.remove(&r);
        }
        if let Some(o) = v["why"].as_object_mut() {
            o.remove(&r);
        }
        let ed: Vec<Value> = v["edited"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|x| **x != json!(r))
            .cloned()
            .collect();
        v["edited"] = json!(ed);
    }
    if let Some(a) = accounts_of(lp, company)
        .await?
        .into_iter()
        .find(|x| x["id"] == json!(account_id))
    {
        let comps: Vec<String> = seed_of(lp, company).await["competitors"]
            .as_array()
            .into_iter()
            .flatten()
            .map(js_str)
            .collect();
        v["flags"] = json!(L::lp::check_version(&page, &a, &v["values"], &comps));
    }
    if truthy(&b["approve"]) {
        if v["status"] == "writing" || v["status"] == "waiting" {
            return Err(LpError::new(409, "Not written yet"));
        }
        must_be_clean(
            lp,
            &L::lp::as_live(&page),
            "Replace the sample words on the page first",
        )?;
        v["status"] = json!("approved");
    } else if (truthy(&b["values"]) || truthy(&b["revert"]))
        && (v["status"] == "approved" || v["status"] == "failed")
    {
        v["status"] = json!("draft");
    }
    v["at"] = json!(iso_now());
    put_version(lp, company, &v).await?;
    if page["status"] == "live" {
        edge(lp, company, &page, None).await;
    }
    Ok(v)
}
/// Approve every written company page with nothing flagged; or those companies' pages (Node `approveAll`).
pub async fn approve_all(
    lp: &Lp,
    company: &str,
    page_id: &str,
    account_ids: Option<Vec<String>>,
) -> R<Value> {
    // Approved company pages go live with the page: never while it still has sample words.
    must_be_clean(
        lp,
        &L::lp::as_live(&get_page(lp, company, page_id).await?),
        "Replace the sample words on the page first",
    )?;
    let pick = account_ids.filter(|a| !a.is_empty());
    let vs: Vec<Value> = list_versions(lp, company, page_id)
        .await?
        .into_iter()
        .filter(|v| {
            v["status"] == "draft"
                && match &pick {
                    Some(p) => p.contains(&js_str(&v["accountId"])),
                    None => v["flags"].as_array().is_none_or(Vec::is_empty),
                }
        })
        .collect();
    for v in &vs {
        let mut x = v.clone();
        x["status"] = json!("approved");
        put_version(lp, company, &x).await?;
    }
    let page = get_page(lp, company, page_id).await?;
    if page["status"] == "live" && !vs.is_empty() {
        let _ = super::edge::sync_page(lp, company, &page, None).await;
        recompile(lp, company, page_id).await;
    }
    Ok(json!({ "approved": vs.len() }))
}

#[cfg(test)]
mod keeps_words_tests {
    use super::*;
    #[test]
    fn links_are_kept_and_unsafe_ones_are_not() {
        let long = format!("https://fernway.com/demo?utm={}", "a".repeat(900));
        for (given, kept) in [
            (long.as_str(), long.as_str()),
            ("mailto:sales@fernway.com", "mailto:sales@fernway.com"),
            ("tel:+1 (212) 555-0100", "tel:+1(212)555-0100"),
            ("fernway.com/demo", "https://fernway.com/demo"),
            ("sales@fernway.com", "mailto:sales@fernway.com"),
            ("#book", "#book"),
            // Not a link: kept as typed, and stopped at Publish.
            ("our demo page", "our demo page"),
            ("javascript:alert(1)", "javascript:alert(1)"),
        ] {
            assert_eq!(ok_link(&json!(given)), kept, "{given}");
        }
        let page = |link: &str| {
            let s = clean_section(&json!({ "id": "s1", "kind": "hero", "f": { "link": link } }))
                .expect("section");
            json!({ "sections": [s] })
        };
        for bad in ["our demo page", "javascript:alert(1)", "data:text/html,x"] {
            let p = page(bad);
            assert_eq!(p["sections"][0]["f"]["link"], bad, "kept");
            let ps = L::publish_check::link_problems(&p);
            assert_eq!(ps.len(), 1, "{bad}");
            assert!(L::publish_check::link_line(&ps).contains(bad));
            // Even if it got through, it never becomes a link.
            assert_eq!(L::render::helpers::link(bad, "#"), "#");
        }
        for good in [
            "fernway.com/demo",
            "#form",
            "/book",
            "tel:+1 (212) 555-0100",
            "https://fernway.com/{{company.name|your team}}",
            "",
        ] {
            let ps = L::publish_check::link_problems(&page(good));
            assert!(ps.is_empty(), "{good}: {ps:?}");
        }
    }
    #[test]
    fn section_text_is_kept_whole() {
        let long = "We help teams. ".repeat(300);
        let s = clean_section(
            &json!({ "id": "s1", "kind": "hero", "f": { "headline": long, "sub": long } }),
        )
        .expect("section");
        for (k, v) in s["f"].as_object().expect("f") {
            assert_eq!(v, &json!(long), "{k}");
        }
        assert!(!s["f"].as_object().expect("f").is_empty());
    }
}
