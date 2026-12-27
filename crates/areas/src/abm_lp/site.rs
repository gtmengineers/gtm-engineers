//! Pages on the customer's own site, through the website tag (Node `pipeline/abm-lp/site.ts`): signed edit tokens and
//! "Mark parts on your page", marks from the editor, swaps for the tag, and the company behind a visitor's network.
//! (The click-to-mark editor script, `editor-js.ts`, is served by the tag routes and isn't ported here.)

use super::base::{self, b64u, js_str, truthy};
use super::pages::{self, js_slice};
use super::{Lp, LpError, R, iso_now};
use base64::Engine;
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;

fn sig(lp: &Lp, body: &str) -> String {
    let mut m = Hmac::<Sha256>::new_from_slice(lp.env.tag_secret.as_bytes()).expect("hmac");
    m.update(format!("lp-edit|{body}").as_bytes());
    b64u(&m.finalize().into_bytes())[..22].to_owned()
}
/// A 2-hour token that lets the editor on the customer's page add marks to one page.
pub fn edit_token(lp: &Lp, company: &str, page_id: &str, now_ms: i64) -> String {
    let body = format!("{company}.{page_id}.{}", now_ms.div_euclid(1000) + 7200);
    format!("{}.{}", b64u(body.as_bytes()), sig(lp, &body))
}
/// (company, page) for a valid, unexpired token.
pub fn read_edit_token(lp: &Lp, t: &str, now_ms: i64) -> Option<(String, String)> {
    let mut it = t.split('.');
    let (b, s) = (
        it.next().filter(|x| !x.is_empty())?,
        it.next().filter(|x| !x.is_empty())?,
    );
    let raw = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(b.trim_end_matches('='))
        .ok()?;
    let body = String::from_utf8_lossy(&raw).into_owned();
    if !base::same(sig(lp, &body).as_bytes(), s.as_bytes()) {
        return None;
    }
    let p: Vec<&str> = body.split('.').collect();
    let exp: f64 = p.get(2).and_then(|e| e.parse().ok()).unwrap_or(f64::NAN);
    match (p.first(), p.get(1)) {
        (Some(c), Some(pg)) if !c.is_empty() && !pg.is_empty() && exp * 1000.0 > now_ms as f64 => {
            Some(((*c).to_owned(), (*pg).to_owned()))
        }
        _ => None,
    }
}
/// "Mark parts on your page": the page's own address with a signed 2-hour editing token.
pub async fn mark_url(lp: &Lp, company: &str, page_id: &str) -> R<Value> {
    let p = pages::get_page(lp, company, page_id).await?;
    if !truthy(&p["site"]) {
        return Err(LpError::new(
            400,
            "Only pages on your own site are marked this way",
        ));
    }
    let mut u = url::Url::parse(&js_str(&p["site"]["url"]))
        .map_err(|e| LpError::internal(e.to_string()))?;
    let tok = edit_token(lp, company, page_id, chrono::Utc::now().timestamp_millis());
    let pairs: Vec<(String, String)> = u
        .query_pairs()
        .filter(|(k, _)| k != "gtme_edit")
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    {
        let mut q = u.query_pairs_mut();
        q.clear();
        for (k, v) in &pairs {
            q.append_pair(k, v);
        }
        q.append_pair("gtme_edit", &tok);
    }
    Ok(json!({ "url": u.as_str() }))
}

// ---- marks from the editor -----------------------------------------------------------------------------------------------
fn clean_sel(s: &Value) -> Option<String> {
    let v = js_str(s).trim().to_owned();
    let low = v.to_lowercase();
    (v.encode_utf16().count() <= 400
        && !v.is_empty()
        && !v.contains(['{', '}', ';'])
        && !low.contains("<script")
        && !low.contains("</script"))
    .then_some(v)
}
async fn write_site(lp: &Lp, company: &str, p: &Value) -> R<()> {
    let mut d = p.clone();
    if let Some(o) = d.as_object_mut() {
        o.remove("rev");
    }
    d["updatedAt"] = json!(iso_now());
    sqlx::query("update abm_lp_pages set doc = $3::jsonb, version = version + 1, updated_at = now() where company_id = $1 and id = $2")
        .bind(company)
        .bind(js_str(&p["id"]))
        .bind(&d)
        .execute(&lp.db)
        .await?;
    Ok(())
}
fn ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
/// The editor adds (or replaces) a mark (Node `addMark`).
pub async fn add_mark(lp: &Lp, token: &str, origin: Option<&str>, b: &Value) -> R<Value> {
    let (co, pid) =
        read_edit_token(lp, token, chrono::Utc::now().timestamp_millis()).ok_or_else(|| {
            LpError::new(
                401,
                "This editing link has expired. Open it again from GTM Engineers.",
            )
        })?;
    let tag = base::get_tag(&lp.db, &co).await?;
    if !base::origin_allowed(&tag, origin) {
        return Err(LpError::new(
            403,
            "This site isn’t allowed on your website tag",
        ));
    }
    let mut p = pages::get_page(lp, &co, &pid).await?;
    if !truthy(&p["site"]) {
        return Err(LpError::new(400, "Not a page on your site"));
    }
    let sel =
        clean_sel(&b["sel"]).ok_or_else(|| LpError::new(400, "Couldn’t point to that part"))?;
    let kind = b["kind"]
        .as_str()
        .filter(|k| ["text", "image", "link", "block"].contains(k))
        .unwrap_or("text");
    let fp = js_slice(&ws(&js_str(&b["fp"])), 80);
    static TAGS: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"<[^>]*>").expect("re"));
    let l = js_slice(TAGS.replace_all(&js_str(&b["label"]), "").trim(), 60);
    let label = if !l.is_empty() {
        l
    } else {
        match kind {
            "text" => {
                let f = js_slice(&fp, 40);
                if f.is_empty() { "Text".into() } else { f }
            }
            "image" => "Picture".into(),
            "link" => "Link".into(),
            _ => "Section".into(),
        }
    };
    let marks = p["site"]["marks"].as_array().cloned().unwrap_or_default();
    let id = marks
        .iter()
        .find(|m| m["sel"] == json!(sel))
        .map(|m| js_str(&m["id"]))
        .unwrap_or_else(|| base::new_id("m").replacen('_', "", 1));
    let mark = json!({ "id": id, "label": label, "sel": sel, "fp": fp, "kind": kind });
    let mut next: Vec<Value> = marks
        .into_iter()
        .filter(|m| m["sel"] != json!(sel))
        .collect();
    next.push(mark);
    next.truncate(30);
    p["site"]["marks"] = json!(next);
    let pk = format!("{id}.v");
    if !truthy(&p["parts"][pk.as_str()]) {
        p["parts"][pk.as_str()] = if kind == "text" {
            let n = fp.encode_utf16().count() as f64 * 1.3;
            json!({ "how": "claude", "instruction": format!("Rewrite “{}” for this company, from its research. Keep it about as long.", js_slice(&fp, 60)), "max": (n + 0.5).floor().max(40.0) as i64 })
        } else {
            json!({ "how": "rule", "rules": [] })
        };
    }
    write_site(lp, &co, &p).await?;
    Ok(json!({ "marks": p["site"]["marks"] }))
}
pub async fn list_marks(lp: &Lp, token: &str) -> R<Value> {
    let (co, pid) = read_edit_token(lp, token, chrono::Utc::now().timestamp_millis())
        .ok_or_else(|| LpError::new(401, "This editing link has expired."))?;
    let p = pages::get_page(lp, &co, &pid).await?;
    Ok(
        json!({ "name": p["name"], "marks": if p["site"]["marks"].is_array() { p["site"]["marks"].clone() } else { json!([]) } }),
    )
}
pub async fn remove_mark(lp: &Lp, token: &str, origin: Option<&str>, id: &str) -> R<Value> {
    let (co, pid) = read_edit_token(lp, token, chrono::Utc::now().timestamp_millis())
        .ok_or_else(|| LpError::new(401, "This editing link has expired."))?;
    if !base::origin_allowed(&base::get_tag(&lp.db, &co).await?, origin) {
        return Err(LpError::new(403, "Not allowed"));
    }
    let mut p = pages::get_page(lp, &co, &pid).await?;
    if !truthy(&p["site"]) {
        return Ok(json!({ "marks": [] }));
    }
    let marks: Vec<Value> = p["site"]["marks"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|m| m["id"] != json!(id))
        .cloned()
        .collect();
    p["site"]["marks"] = json!(marks);
    if let Some(o) = p["parts"].as_object_mut() {
        o.remove(&format!("{id}.v"));
    }
    write_site(lp, &co, &p).await?;
    Ok(json!({ "marks": p["site"]["marks"] }))
}

// ---- swaps for the tag ---------------------------------------------------------------------------------------------------
fn path_ok(a: &str, b: &str) -> bool {
    a.trim_end_matches('/') == b.trim_end_matches('/')
}
async fn live_site_pages(lp: &Lp, company: &str) -> R<Vec<Value>> {
    Ok(sqlx::query_scalar::<_, Value>("select doc from abm_lp_pages where company_id = $1 and status = 'live' and doc->>'template' = 'site'")
        .bind(company)
        .fetch_all(&lp.db)
        .await?)
}
/// Live site pages and their selectors, for the loader to hide while it asks.
pub async fn live_marks(lp: &Lp, company: &str) -> R<Value> {
    let out: Vec<Value> = live_site_pages(lp, company)
        .await?
        .iter()
        .map(|d| json!({ "p": d["site"]["path"], "s": d["site"]["marks"].as_array().into_iter().flatten().map(|m| m["sel"].clone()).collect::<Vec<_>>() }))
        .filter(|x| x["s"].as_array().is_some_and(|a| !a.is_empty()))
        .take(20)
        .collect();
    Ok(json!(out))
}
/// Words a visitor may see: every tag filled (value, else its fallback), and no brace left behind.
pub fn no_braces(text: &str, vals: &Value) -> String {
    static T: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\{\{([^{}]*)\}\}").expect("re"));
    static SP: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\s{2,}").expect("re"));
    static PU: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\s+([,.!?:;])").expect("re"));
    let f = gtm_lp_render::tags::fill_tags(text, Some(vals), false).text;
    let f = T.replace_all(&f, |c: &regex::Captures| {
        let inner = &c[1];
        inner
            .find('|')
            .map(|i| inner[i + 1..].trim().to_owned())
            .unwrap_or_default()
    });
    let f = f.replace(['{', '}'], "");
    let f = SP.replace_all(&f, " ");
    PU.replace_all(&f, "$1").trim().to_owned()
}
/// The values to swap on this path for this visitor (Node `markSwaps`): (status, body, headers).
pub async fn mark_swaps(
    lp: &Lp,
    key: &str,
    token: Option<&str>,
    path: &str,
    origin: Option<&str>,
    ip: &str,
) -> R<(u16, Value, Vec<(String, String)>)> {
    let Some(tag) = base::tag_by_key(&lp.db, key).await? else {
        return Ok((404, json!({ "error": "Unknown key" }), vec![]));
    };
    if !base::origin_allowed(&tag, origin) {
        return Ok((403, json!({ "error": "Not allowed" }), vec![]));
    }
    let h = vec![
        (
            "Access-Control-Allow-Origin".to_owned(),
            origin.unwrap_or("").to_owned(),
        ),
        ("Vary".to_owned(), "Origin".to_owned()),
        (
            "Cache-Control".to_owned(),
            "private, max-age=120".to_owned(),
        ),
    ];
    let none = (200, json!({ "marks": [] }), h.clone());
    if tag["personalize"] != json!(true) {
        return Ok(none);
    }
    let co = js_str(&tag["companyId"]);
    let page = live_site_pages(lp, &co)
        .await?
        .into_iter()
        .find(|p| truthy(&p["site"]) && path_ok(&js_str(&p["site"]["path"]), path));
    let Some(page) = page.filter(|p| p["site"]["marks"].as_array().is_some_and(|m| !m.is_empty()))
    else {
        return Ok(none);
    };
    let mut account = match token {
        Some(t) if !t.is_empty() => base::resolve_token(&lp.db, &lp.env.tag_secret, &co, t).await?,
        _ => None,
    };
    if account.is_none()
        && truthy(&page["site"]["ipMatch"])
        && let Some(domain) = identify_visitor(lp, ip, &co).await
    {
        let (doc, _) = base::flow_load(&lp.db, &co).await?;
        account = doc["accounts"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|a| a["domain"] == json!(domain))
            .map(|a| js_str(&a["id"]));
    }
    let Some(account) = account else {
        return Ok(none);
    };
    let v = pages::list_versions(lp, &co, &js_str(&page["id"]))
        .await?
        .into_iter()
        .find(|x| x["accountId"] == json!(account) && x["status"] == "approved");
    let Some(v) = v else { return Ok(none) };
    let mut vals: Option<Value> = None;
    let mut marks = vec![];
    for m in page["site"]["marks"].as_array().into_iter().flatten() {
        let Some(raw) = v["values"]
            .get(format!("{}.v", js_str(&m["id"])))
            .filter(|r| !r.is_null())
        else {
            continue;
        };
        let raw = js_str(raw);
        let val = if raw.contains(['{', '}']) {
            if vals.is_none() {
                let accs = pages::accounts_of(lp, &co).await.unwrap_or_default();
                let seed = pages::seed_of(lp, &co).await;
                vals = Some(
                    accs.iter()
                        .find(|a| a["id"] == json!(account))
                        .map_or(json!({}), |a| {
                            gtm_lp_render::lp::tag_values(a, &js_str(&seed["you"]))
                        }),
                );
            }
            no_braces(&raw, vals.as_ref().unwrap_or(&Value::Null))
        } else {
            raw
        };
        if val.is_empty() && m["kind"] != "block" {
            continue;
        }
        marks.push(json!({ "i": m["id"], "s": m["sel"], "f": js_slice(&js_str(&m["fp"]), 24), "k": m["kind"], "v": val }));
    }
    Ok((200, json!({ "marks": marks, "pg": page["id"] }), h))
}
/// The tag couldn't find these parts: mark them so the page shows a warning.
pub async fn report_miss(
    lp: &Lp,
    key: &str,
    origin: Option<&str>,
    page_id: &str,
    ids: &[String],
) -> R<()> {
    let Some(tag) = base::tag_by_key(&lp.db, key).await? else {
        return Ok(());
    };
    if !base::origin_allowed(&tag, origin) {
        return Ok(());
    }
    let co = js_str(&tag["companyId"]);
    let Ok(mut p) = pages::get_page(lp, &co, page_id).await else {
        return Ok(());
    };
    if !truthy(&p["site"]) {
        return Ok(());
    }
    let at = iso_now();
    let mut changed = false;
    for m in p["site"]["marks"].as_array_mut().into_iter().flatten() {
        if ids.contains(&js_str(&m["id"])) && !truthy(&m["missAt"]) {
            m["missAt"] = json!(at);
            changed = true;
        }
    }
    if changed {
        write_site(lp, &co, &p).await?;
    }
    Ok(())
}

// ---- the company behind a visitor's network ------------------------------------------------------------------------------
/// Cached a day per network (hashed, never the raw address). Only an exact single match counts (Node `realIdentify`).
pub async fn identify_visitor(lp: &Lp, ip: &str, company: &str) -> Option<String> {
    if ip.is_empty()
        || ["10.", "127.", "192.168.", "::1", "fc", "fd"]
            .iter()
            .any(|p| ip.starts_with(p))
    {
        return None;
    }
    let day = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let key = base::ip_hash(&lp.env.tag_secret, ip, company, &day);
    if let Ok(Some(hit)) = sqlx::query_scalar::<_, Option<String>>(
        "select domain from abm_lp_ipcache where key = $1 and at > now() - interval '1 day'",
    )
    .bind(&key)
    .fetch_optional(&lp.db)
    .await
    {
        return hit;
    }
    let mut domain: Option<String> = None;
    if let Some(p) = lp.providers.as_ref().filter(|_| !lp.env.mock) {
        let mut o = gtm_providers::CallOptions::new(company, format!("lp-ip:{key}"));
        o.max_cost_usd = Some(0.02);
        // Visitors trigger these lookups, so they have their own monthly budget, recorded and held like any paid
        // request: once it is used up, Work asks before going on.
        o.spend_as = Some(("abm".into(), gtm_engine::spend::VISITOR_ACTION.into()));
        let room = crate::abm::tag::visitor_room(&lp.db, company)
            .await
            .unwrap_or(0.);
        let mut at = gtm_providers::Attempts::default();
        if room < 0.02 {
            // The month's visitor budget is used up: not recognised.
        } else if let Ok(r) = p
            .call(
                "moltsets.companies.identify.ip",
                &json!({ "ip_address": ip }),
                &o,
                &mut at,
                chrono::Utc::now().timestamp_millis(),
            )
            .await
        {
            let cs = if r.status < 400 {
                [
                    &r.body["output"]["results"]["companies"],
                    &r.body["results"]["companies"],
                ]
                .into_iter()
                .find(|v| !v.is_null())
                .and_then(|v| v.as_array().cloned())
                .unwrap_or_default()
            } else {
                vec![]
            };
            if cs.len() == 1 {
                let raw = if !cs[0]["domain"].is_null() {
                    js_str(&cs[0]["domain"])
                } else {
                    js_str(&cs[0]["website"])
                };
                let mut d = raw.to_lowercase();
                for pre in ["https://", "http://"] {
                    if let Some(x) = d.strip_prefix(pre) {
                        d = x.to_owned();
                        break;
                    }
                }
                if let Some(x) = d.strip_prefix("www.") {
                    d = x.to_owned();
                }
                if let Some(i) = d.find('/') {
                    d.truncate(i);
                }
                domain = (!d.is_empty()).then_some(d);
            }
        }
    }
    let _ = sqlx::query("insert into abm_lp_ipcache (key, domain) values ($1, $2) on conflict (key) do update set domain = excluded.domain, at = now()")
        .bind(&key)
        .bind(&domain)
        .execute(&lp.db)
        .await;
    domain
}
