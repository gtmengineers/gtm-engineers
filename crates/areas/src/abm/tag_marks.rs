//! Pages on the customer's own site, through the website tag: the parts the tag routes need from Node
//! `pipeline/abm-lp/site.ts`. Marks: the tag loads our editor on ?gtme_edit=<token> and we keep a CSS selector plus
//! the part's words (its fingerprint). Swaps: the tag applies a company's approved values by selector, as text; a part
//! whose words no longer match is left alone and reported.
//! The landing-page document (`abm_lp_pages.doc`) is read and written as JSON here; ABM landing pages own its shape.
//! Differences from Node: the page isn't passed through `migratePage` on read (old rule/stage parts aren't folded into
//! versions before a mark is written). `{{tag|fallback}}` left in an approved value is filled with the account's own
//! value, else its fallback, as Node does.

use super::tag::{self, TagIo};
use super::{Result, say};
use crate::toolkit::js;
use regex::Regex;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::sync::LazyLock;

/// Node `getPage`: the document with its row's status and version (`rev`). 404 "Page not found".
async fn get_page(db: &PgPool, company: &str, id: &str) -> Result<Value> {
    let r: Option<(Value, String, i32)> = sqlx::query_as(
        "select doc, status, version from abm_lp_pages where company_id = $1 and id = $2",
    )
    .bind(company)
    .bind(id)
    .fetch_optional(db)
    .await?;
    let Some((mut doc, status, rev)) = r else {
        return say(404, "Page not found");
    };
    if let Some(o) = doc.as_object_mut() {
        o.insert("status".into(), json!(status));
        o.insert("rev".into(), json!(rev));
    }
    Ok(doc)
}
/// Node `writeSite`: the whole page (with `updatedAt`) back into the row, version + 1.
async fn write_site(db: &PgPool, company: &str, p: &mut Value) -> Result<()> {
    p["updatedAt"] = json!(
        chrono::Utc::now()
            .format("%Y-%m-%dT%H:%M:%S%.3fZ")
            .to_string()
    );
    sqlx::query("update abm_lp_pages set doc = $3::jsonb, version = version + 1, updated_at = now() where company_id = $1 and id = $2")
        .bind(company).bind(p["id"].as_str().unwrap_or("")).bind(&*p).execute(db).await?;
    Ok(())
}
fn has_site(p: &Value) -> bool {
    js::truthy(&p["site"])
}

const KINDS: [&str; 4] = ["text", "image", "link", "block"];
static BAD_SEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)[{};]|</?script").expect("re"));
fn clean_sel(v: &Value) -> Option<String> {
    let s = if v.is_null() {
        String::new()
    } else {
        js::string(v)
    };
    let s = js::trim(&s);
    let n = s.encode_utf16().count();
    (n <= 400 && n > 0 && !BAD_SEL.is_match(s)).then(|| s.to_owned())
}
static WS_RUN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!("[{}]+", js::WS)).expect("re"));
static HTML: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]*>").expect("re"));
/// LP's `newId("m").replace("_", "")`: "m" + 8 random bytes in base64url.
fn mark_id() -> String {
    let mut b = [0u8; 8];
    getrandom::fill(&mut b).expect("random");
    format!("m_{}", tag::b64u(&b)).replacen('_', "", 1)
}
fn marks_of(p: &Value) -> Vec<Value> {
    p["site"]["marks"].as_array().cloned().unwrap_or_default()
}

/// The editor adds (or replaces) a mark. Its origin must be one the tag allows.
pub async fn add_mark(io: &TagIo, token: &str, origin: Option<&str>, b: &Value) -> Result<Value> {
    let Some((co, page)) = super::tag_loader::read_edit_token(&io.secret, token, now_ms()) else {
        return say(
            401,
            "This editing link has expired. Open it again from GTM Engineers.",
        );
    };
    let t = tag::get_tag(&io.db, &co).await?;
    if !tag::origin_allowed(&t.domains, origin) {
        return say(403, "This site isn’t allowed on your website tag");
    }
    let mut p = get_page(&io.db, &co, &page).await?;
    if !has_site(&p) {
        return say(400, "Not a page on your site");
    }
    let Some(sel) = clean_sel(&b["sel"]) else {
        return say(400, "Couldn’t point to that part");
    };
    let kind = b["kind"]
        .as_str()
        .filter(|k| KINDS.contains(k))
        .unwrap_or("text");
    let fp_raw = if b["fp"].is_null() {
        String::new()
    } else {
        js::string(&b["fp"])
    };
    let fp = js::slice(js::trim(&WS_RUN.replace_all(&fp_raw, " ")), 80);
    let label_raw = if b["label"].is_null() {
        String::new()
    } else {
        js::string(&b["label"])
    };
    let label = js::slice(js::trim(&HTML.replace_all(&label_raw, "")), 60);
    let label = if !label.is_empty() {
        label
    } else {
        match kind {
            "text" => {
                let f = js::slice(&fp, 40);
                if f.is_empty() { "Text".into() } else { f }
            }
            "image" => "Picture".into(),
            "link" => "Link".into(),
            _ => "Section".into(),
        }
    };
    let marks = marks_of(&p);
    let cur_id = marks
        .iter()
        .find(|m| m["sel"].as_str() == Some(&sel))
        .map(|m| m["id"].clone());
    let id = cur_id.unwrap_or_else(|| json!(mark_id()));
    let mark = json!({ "id": id, "label": label, "sel": sel, "fp": fp, "kind": kind });
    let mut next: Vec<Value> = marks
        .into_iter()
        .filter(|m| m["sel"].as_str() != Some(&sel))
        .collect();
    next.push(mark);
    next.truncate(30);
    p["site"]["marks"] = Value::Array(next);
    let key = format!("{}.v", js::string(&id));
    if !p["parts"].is_object() {
        p["parts"] = json!({});
    }
    if !js::truthy(&p["parts"][&key]) {
        p["parts"][&key] = if kind == "text" {
            let n = fp.encode_utf16().count() as f64;
            json!({ "how": "claude", "instruction": format!("Rewrite “{}” for this company, from its research. Keep it about as long.", js::slice(&fp, 60)), "max": (40f64).max(js::round(n * 1.3)) as i64 })
        } else {
            json!({ "how": "rule", "rules": [] })
        };
    }
    write_site(&io.db, &co, &mut p).await?;
    Ok(json!({ "marks": p["site"]["marks"] }))
}
pub async fn list_marks(io: &TagIo, token: &str) -> Result<Value> {
    let Some((co, page)) = super::tag_loader::read_edit_token(&io.secret, token, now_ms()) else {
        return say(401, "This editing link has expired.");
    };
    let p = get_page(&io.db, &co, &page).await?;
    let marks = if p["site"]["marks"].is_null() {
        json!([])
    } else {
        p["site"]["marks"].clone()
    };
    Ok(json!({ "name": p["name"], "marks": marks }))
}
pub async fn remove_mark(io: &TagIo, token: &str, origin: Option<&str>, id: &str) -> Result<Value> {
    let Some((co, page)) = super::tag_loader::read_edit_token(&io.secret, token, now_ms()) else {
        return say(401, "This editing link has expired.");
    };
    if !tag::origin_allowed(&tag::get_tag(&io.db, &co).await?.domains, origin) {
        return say(403, "Not allowed");
    }
    let mut p = get_page(&io.db, &co, &page).await?;
    if !has_site(&p) {
        return Ok(json!({ "marks": [] }));
    }
    let next: Vec<Value> = marks_of(&p)
        .into_iter()
        .filter(|m| m["id"].as_str() != Some(id))
        .collect();
    p["site"]["marks"] = Value::Array(next);
    if let Some(parts) = p["parts"].as_object_mut() {
        parts.remove(&format!("{id}.v"));
    }
    write_site(&io.db, &co, &mut p).await?;
    Ok(json!({ "marks": p["site"]["marks"] }))
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
fn path_ok(a: &str, b: &str) -> bool {
    a.trim_end_matches('/') == b.trim_end_matches('/')
}
async fn live_site_pages(db: &PgPool, company: &str) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar("select doc from abm_lp_pages where company_id = $1 and status = 'live' and doc->>'template' = 'site'")
        .bind(company).fetch_all(db).await?)
}
/// Live site pages and their selectors (Node `liveMarks`), with `i: true` on paths matched by network (the tag js
/// route's `siteMarks`). For the loader to hide while it asks.
pub async fn site_marks(db: &PgPool, company: &str) -> Vec<Value> {
    let lm: Vec<(String, Vec<Value>)> = live_site_pages(db, company)
        .await
        .unwrap_or_default()
        .iter()
        .map(|d| {
            (
                js::tpl(&d["site"]["path"]),
                marks_of(d)
                    .iter()
                    .map(|m| m["sel"].clone())
                    .collect::<Vec<_>>(),
            )
        })
        .filter(|x| !x.1.is_empty())
        .take(20)
        .collect();
    if lm.is_empty() {
        return vec![];
    }
    let ip: Vec<Option<String>> = sqlx::query_scalar("select doc->'site'->>'path' as path from abm_lp_pages where company_id = $1 and status = 'live' and (doc->'site'->>'ipMatch')::boolean is true")
        .bind(company).fetch_all(db).await.unwrap_or_default();
    lm.into_iter()
        .map(|(p, s)| {
            let mut o = json!({ "p": p, "s": s });
            if ip.iter().any(|x| x.as_deref() == Some(&p)) {
                o["i"] = json!(true);
            }
            o
        })
        .collect()
}

/// The company behind a visitor's network (Node `realIdentify`): cached a day per hashed address; one exact match only.
async fn identify(io: &TagIo, ip: &str, company: &str) -> Result<Option<String>> {
    if ip.is_empty()
        || ["10.", "127.", "192.168.", "::1", "fc", "fd"]
            .iter()
            .any(|p| ip.starts_with(p))
    {
        return Ok(None);
    }
    let key = tag::ip_hash(&io.secret, ip, company, &tag::today());
    let hit: Option<Option<String>> = sqlx::query_scalar(
        "select domain from abm_lp_ipcache where key = $1 and at > now() - interval '1 day'",
    )
    .bind(&key)
    .fetch_optional(&io.db)
    .await?;
    if let Some(d) = hit {
        return Ok(d);
    }
    let mut domain: Option<String> = None;
    if !crate::outbound::is_mock() {
        let mut o = gtm_providers::CallOptions::new(company, format!("lp-ip:{key}"));
        o.max_cost_usd = Some(0.02);
        let mut attempts = gtm_providers::Attempts::default();
        let r = io
            .providers
            .call(
                "moltsets.companies.identify.ip",
                &json!({ "ip_address": ip }),
                &o,
                &mut attempts,
                now_ms(),
            )
            .await
            .map_err(|e| super::Error::Other(e.0))?;
        if r.status < 400 {
            let cs = [
                &r.body["output"]["results"]["companies"],
                &r.body["results"]["companies"],
            ]
            .into_iter()
            .find(|v| !v.is_null())
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
            if cs.len() == 1 {
                let v = [&cs[0]["domain"], &cs[0]["website"]]
                    .into_iter()
                    .find(|v| !v.is_null())
                    .map(js::string)
                    .unwrap_or_default();
                domain = Some(tag::clean_host(&v.to_lowercase())).filter(|d| !d.is_empty());
            }
        }
    }
    sqlx::query("insert into abm_lp_ipcache (key, domain) values ($1, $2) on conflict (key) do update set domain = excluded.domain, at = now()")
        .bind(&key).bind(&domain).execute(&io.db).await?;
    Ok(domain)
}

static TAG_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"\{{\{{[{ws}]*([a-z_]+\.[a-z_]+)[{ws}]*(?:\|([^{{}}]*))?\}}\}}",
        ws = js::WS
    ))
    .expect("re")
});
static LEFT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{\{([^{}]*)\}\}").expect("re"));
static TWO_WS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!("[{}]{{2,}}", js::WS)).expect("re"));
static WS_PUNCT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!("[{}]+([,.!?:;])", js::WS)).expect("re"));
fn tidy(s: &str) -> String {
    let s = TWO_WS.replace_all(s, " ");
    js::trim(&WS_PUNCT.replace_all(&s, "$1")).to_owned()
}
/// Node `fillTags(s, vals).text`.
pub fn fill_tags(s: &str, vals: &Map<String, Value>) -> String {
    let mut missing = false;
    let text = TAG_RE.replace_all(s, |c: &regex::Captures| {
        if let Some(v) = vals
            .get(&c[1])
            .and_then(Value::as_str)
            .map(js::trim)
            .filter(|v| !v.is_empty())
        {
            return v.to_owned();
        }
        let f = js::trim(c.get(2).map_or("", |m| m.as_str()));
        if f.is_empty() {
            missing = true;
        }
        f.to_owned()
    });
    if missing {
        tidy(&text)
    } else {
        text.into_owned()
    }
}
/// Words a visitor may see: every tag filled (value, else its fallback), and no brace left behind.
pub fn no_braces(text: &str, vals: &Map<String, Value>) -> String {
    let t = fill_tags(text, vals);
    let t = LEFT.replace_all(&t, |c: &regex::Captures| {
        let inner = &c[1];
        inner
            .find('|')
            .map_or(String::new(), |i| js::trim(&inner[i + 1..]).to_owned())
    });
    tidy(&t.replace(['{', '}'], ""))
}

/// The values to swap on this path for this visitor: their link's company, else (if switched on) their network's.
pub async fn mark_swaps(
    io: &TagIo,
    key: &str,
    token: Option<&str>,
    path: &str,
    origin: Option<&str>,
    ip: &str,
) -> Result<super::pages::Served> {
    let db = &io.db;
    let Some(t) = tag::tag_by_key(db, key).await? else {
        return Ok((404, json!({ "error": "Unknown key" }), vec![]));
    };
    if !tag::origin_allowed(&t.domains, origin) {
        return Ok((403, json!({ "error": "Not allowed" }), vec![]));
    }
    let h = vec![
        (
            "Access-Control-Allow-Origin",
            origin.unwrap_or("").to_owned(),
        ),
        ("Vary", "Origin".to_owned()),
        ("Cache-Control", "private, max-age=120".to_owned()),
    ];
    let none = (200, json!({ "marks": [] }), h.clone());
    if !t.personalize {
        return Ok(none);
    }
    let pages = live_site_pages(db, &t.company).await?;
    let Some(page) = pages
        .into_iter()
        .find(|p| has_site(p) && path_ok(&js::tpl(&p["site"]["path"]), path))
    else {
        return Ok(none);
    };
    let marks = marks_of(&page);
    if marks.is_empty() {
        return Ok(none);
    }
    let mut account = match token {
        Some(tok) if !tok.is_empty() => tag::resolve_token(io, &t.company, tok).await?,
        _ => None,
    };
    if account.is_none() && js::truthy(&page["site"]["ipMatch"]) {
        let domain = identify(io, ip, &t.company).await.ok().flatten();
        if let Some(d) = domain {
            let flow: Option<Value> =
                sqlx::query_scalar("select doc from abm_flow where company_id = $1")
                    .bind(&t.company)
                    .fetch_optional(db)
                    .await?;
            account = flow
                .and_then(|f| {
                    f["accounts"].as_array().and_then(|a| {
                        a.iter()
                            .find(|x| x["domain"].as_str() == Some(&d))
                            .map(|x| x["id"].clone())
                    })
                })
                .filter(|v| !v.is_null())
                .map(|v| js::string(&v));
        }
    }
    let Some(account) = account else {
        return Ok(none);
    };
    let page_id = js::tpl(&page["id"]);
    let versions: Vec<(Value, String)> = sqlx::query_as(
        "select doc, status from abm_lp_versions where company_id = $1 and page_id = $2",
    )
    .bind(&t.company)
    .bind(&page_id)
    .fetch_all(db)
    .await?;
    let Some((v, _)) = versions
        .into_iter()
        .find(|(d, st)| d["accountId"].as_str() == Some(&account) && st == "approved")
    else {
        return Ok(none);
    };
    // The account's own values for any {{tag|fallback}} left in a value, read once and only when needed
    // (Node valsFor: accountsOf + seedOf + tagValues).
    let mut vals: Option<Map<String, Value>> = None;
    let mut out = vec![];
    for m in &marks {
        let raw = &v["values"][format!("{}.v", js::tpl(&m["id"]))];
        let Some(raw) = raw.as_str() else { continue };
        let val = if raw.contains(['{', '}']) {
            if vals.is_none() {
                let lp = crate::abm_lp::Lp::from_env(db.clone());
                let (accs, seed) = tokio::join!(
                    crate::abm_lp::pages::accounts_of(&lp, &t.company),
                    crate::abm_lp::pages::seed_of(&lp, &t.company)
                );
                let a = accs
                    .unwrap_or_default()
                    .into_iter()
                    .find(|x| x["id"].as_str() == Some(&account));
                vals = Some(
                    a.map(|a| {
                        gtm_lp_render::lp::tag_values(&a, seed["you"].as_str().unwrap_or(""))
                    })
                    .and_then(|v| v.as_object().cloned())
                    .unwrap_or_default(),
                );
            }
            no_braces(raw, vals.as_ref().expect("filled above"))
        } else {
            raw.to_owned()
        };
        let kind = js::tpl(&m["kind"]);
        if val.is_empty() && kind != "block" {
            continue;
        }
        out.push(json!({ "i": m["id"], "s": m["sel"], "f": js::slice(&js::tpl(&m["fp"]), 24), "k": kind, "v": val }));
    }
    Ok((200, json!({ "marks": out, "pg": page_id }), h))
}

/// The tag couldn't find these parts (their words changed): mark them so the page shows a warning.
pub async fn report_miss(
    io: &TagIo,
    key: &str,
    origin: Option<&str>,
    page_id: &str,
    ids: &[String],
) -> Result<()> {
    let Some(t) = tag::tag_by_key(&io.db, key).await? else {
        return Ok(());
    };
    if !tag::origin_allowed(&t.domains, origin) {
        return Ok(());
    }
    let Ok(mut p) = get_page(&io.db, &t.company, page_id).await else {
        return Ok(());
    };
    if !has_site(&p) {
        return Ok(());
    }
    let at = chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string();
    let mut changed = false;
    if let Some(ms) = p["site"]["marks"].as_array_mut() {
        for m in ms {
            let id = js::tpl(&m["id"]);
            if ids.contains(&id) && !js::truthy(&m["missAt"]) {
                m["missAt"] = json!(at);
                changed = true;
            }
        }
    }
    if changed {
        write_site(&io.db, &t.company, &mut p).await?;
    }
    Ok(())
}
