//! 1:1 ads (Node `pipeline/abm-ads/ads.ts`). A master (brief, words with {company} and {industry}, sizes) gets one
//! wordless picture per size from the ads picture path (the server's image gateway; a stand-in in mock mode). Each
//! company's words are drawn on top (`gtm_lp_render::draw::draw_ad`), so there's no image model call per company. An
//! approved ad becomes the account's 1:1 creative in the ABM document.

use super::base::{self, b64u, js_str, random_bytes, truthy};
use super::pages::{accounts_of, js_slice, seed_of};
use super::{Lp, LpError, R, iso_now};
use crate::ads::make::{self, AdIn, BrandLook, Fonts};
use gtm_engine::ledger::{self, Credits, Reserve};
use gtm_lp_render as L;
use gtm_lp_render::abm_ad::{BUTTON_MAX, HEADLINE_MAX, LINE_MAX};
use serde_json::{Map, Value, json};
use sqlx::Row;
use std::sync::LazyLock;

fn new_id() -> String {
    let s: String = b64u(&random_bytes(6))
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { 'x' })
        .collect();
    format!("ad_{s}")
}
static TAG: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"<[^>]*>").expect("re"));
static SP: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"\s+").expect("re"));
fn clean(v: &Value, n: usize) -> String {
    let s = TAG.replace_all(&js_str(v), "").into_owned();
    let s: String = s
        .chars()
        .map(|c| {
            if (c as u32) < 0x20 || c == '\u{7f}' {
                ' '
            } else {
                c
            }
        })
        .collect();
    js_slice(SP.replace_all(&s, " ").trim(), n)
}
fn s_or(v: &Value, d: &str) -> String {
    if v.is_null() { d.to_owned() } else { js_str(v) }
}

// ---- masters -------------------------------------------------------------------------------------------------------------
pub async fn list_masters(lp: &Lp, company: &str) -> R<Vec<Value>> {
    let ms: Vec<Value> = sqlx::query_scalar(
        "select doc from abm_ad_masters where company_id = $1 order by updated_at desc",
    )
    .bind(company)
    .fetch_all(&lp.db)
    .await?;
    let counts = sqlx::query("select master_id, status, count(*)::bigint n from abm_ad_versions where company_id = $1 group by 1, 2")
        .bind(company)
        .fetch_all(&lp.db)
        .await?;
    Ok(ms
        .into_iter()
        .map(|mut m| {
            let mut vs = Map::new();
            for c in counts
                .iter()
                .filter(|c| json!(c.get::<String, _>("master_id")) == m["id"])
            {
                vs.insert(c.get("status"), json!(c.get::<i64, _>("n")));
            }
            if let Some(o) = m.as_object_mut() {
                o.insert("versions".into(), Value::Object(vs));
            }
            m
        })
        .collect())
}
pub async fn get_master(lp: &Lp, company: &str, id: &str) -> R<Value> {
    sqlx::query_scalar::<_, Value>(
        "select doc from abm_ad_masters where company_id = $1 and id = $2",
    )
    .bind(company)
    .bind(id)
    .fetch_optional(&lp.db)
    .await?
    .ok_or_else(|| LpError::new(404, "Ad not found"))
}
async fn put(lp: &Lp, company: &str, m: &Value) -> R<()> {
    sqlx::query("insert into abm_ad_masters (id, company_id, doc) values ($1, $2, $3::jsonb) on conflict (id) do update set doc = excluded.doc, updated_at = now()")
        .bind(js_str(&m["id"]))
        .bind(company)
        .bind(m)
        .execute(&lp.db)
        .await?;
    Ok(())
}
pub async fn create_master(lp: &Lp, company: &str, b: &Value) -> R<Value> {
    let seed = seed_of(lp, company).await;
    let now = iso_now();
    let offer = js_str(&seed["offer"]);
    let buyer = js_str(&seed["buyer"]);
    let name = clean(&b["name"], 60);
    let mut brief = json!({ "goal": "Get them to the page", "who": seed["buyer"], "message": format!("{offer}, without the busywork"),
        "proof": s_or(&seed["proofTitle"], ""), "cta": "Learn more", "picture": "", "layout": "left",
        "never": "Competitor names, prices, stock photos of people shaking hands" });
    if truthy(&b["stage"]) {
        brief["stage"] = b["stage"].clone();
    }
    let m = json!({
        "id": new_id(), "name": if name.is_empty() { "1:1 ad".to_owned() } else { name }, "createdAt": now, "updatedAt": now,
        "sizes": ["wide", "square"], "pictures": {}, "pay": "credits", "brief": brief,
        "slots": { "name": true, "industry": false, "problem": true, "logo": false,
            "problemInstruction": "One short line on the problem research found at this company, tied to what we sell. Under 80 characters. No numbers that aren't in the research." },
        "text": { "headline": format!("{{company}}, {} that runs itself", offer.to_lowercase()), "line": format!("{offer} for {}.", if buyer.is_empty() { "your team" } else { &buyer }), "button": "Learn more" },
    });
    put(lp, company, &m).await?;
    Ok(m)
}
pub async fn save_master(lp: &Lp, company: &str, id: &str, p: &Value) -> R<Value> {
    let mut m = get_master(lp, company, id).await?;
    if p["name"].is_string() {
        let n = clean(&p["name"], 60);
        if !n.is_empty() {
            m["name"] = json!(n);
        }
    }
    if truthy(&p["brief"]) {
        for k in ["goal", "who", "message", "proof", "cta", "picture", "never"] {
            if p["brief"][k].is_string() {
                m["brief"][k] = json!(clean(
                    &p["brief"][k],
                    if k == "picture" { 600 } else { 200 }
                ));
            }
        }
        if let Some(l) = p["brief"]["layout"]
            .as_str()
            .filter(|l| ["left", "over", "number", "quote"].contains(l))
        {
            m["brief"]["layout"] = json!(l);
        }
    }
    if truthy(&p["slots"]) {
        for k in ["name", "industry", "problem", "logo"] {
            if p["slots"][k].is_boolean() {
                m["slots"][k] = p["slots"][k].clone();
            }
        }
        if p["slots"]["problemInstruction"].is_string() {
            m["slots"]["problemInstruction"] = json!(clean(&p["slots"]["problemInstruction"], 400));
        }
    }
    if truthy(&p["text"]) {
        let t = &p["text"];
        let pick = |k: &str| {
            if t[k].is_null() {
                m["text"][k].clone()
            } else {
                t[k].clone()
            }
        };
        m["text"] = json!({ "headline": clean(&pick("headline"), HEADLINE_MAX + 20), "line": clean(&pick("line"), LINE_MAX + 20), "button": clean(&pick("button"), BUTTON_MAX) });
    }
    if let Some(a) = p["sizes"].as_array() {
        let s: Vec<&Value> = a
            .iter()
            .filter(|x| *x == "wide" || *x == "square")
            .collect();
        if !s.is_empty() {
            m["sizes"] = json!(s);
        }
    }
    if let Some(pay) = p["pay"]
        .as_str()
        .filter(|x| ["credits", "fal", "higgsfield"].contains(x))
    {
        m["pay"] = json!(pay);
    }
    m["updatedAt"] = json!(iso_now());
    put(lp, company, &m).await?;
    Ok(m)
}

/// One size's picture, set in place: the sizes finish at the same time, so each must not overwrite the other's.
async fn set_picture(lp: &Lp, company: &str, id: &str, s: &str, p: &Value) {
    let _ = sqlx::query("update abm_ad_masters set doc = jsonb_set(jsonb_set(doc, '{pictures}', coalesce(doc->'pictures', '{}'::jsonb)), array['pictures', $3::text], $4::jsonb), updated_at = now() where company_id = $1 and id = $2")
        .bind(company)
        .bind(id)
        .bind(s)
        .bind(p)
        .execute(&lp.db)
        .await;
}

// ---- the master's picture: once per size, no words ------------------------------------------------------------------------
fn layout_space(l: &str) -> &'static str {
    match l {
        "over" => "Keep the bottom third darker and calm: words will be set there later.",
        "number" => {
            "Keep the left half plain: a big number will be set there later. Subject on the right."
        }
        "quote" => "A soft, calm background: a quote card will be laid over the middle later.",
        _ => {
            "Keep the left half calm and plain (a soft brand-colour area): words will be set there later. Put the subject on the right."
        }
    }
}
fn credits() -> Credits {
    std::env::var("CREDIT_USD")
        .ok()
        .and_then(|v| v.parse().ok())
        .and_then(|v| Credits::new(v).ok())
        .unwrap_or_default()
}
/// Is the customer's own fal / Higgsfield key stored (Node `getKey`, table gen_keys)?
async fn has_own_key(lp: &Lp, company: &str, provider: &str) -> bool {
    let doc: Option<String> =
        sqlx::query_scalar("select doc::text from gen_keys where company_id = $1")
            .bind(company)
            .fetch_optional(&lp.db)
            .await
            .ok()
            .flatten();
    doc.and_then(|d| serde_json::from_str::<Value>(&d).ok())
        .and_then(|d| {
            d["keys"][provider]["sealed"]
                .as_str()
                .map(|s| !s.is_empty())
        })
        .unwrap_or(false)
}

/// Start the picture for every size (background); the master with each size "making" (Node `startPicture`).
pub async fn start_picture(lp: &Lp, company: &str, user: &str, id: &str) -> R<Value> {
    let mut m = get_master(lp, company, id).await?;
    if js_str(&m["brief"]["picture"]).trim().is_empty() {
        return Err(LpError::new(400, "Describe the picture first"));
    }
    let pay = s_or(&m["pay"], "credits");
    let own = pay != "credits" && has_own_key(lp, company, &pay).await;
    if pay != "credits" && !own {
        return Err(LpError::new(
            400,
            format!(
                "Add your {} key in Settings › Pictures first",
                if pay == "fal" { "fal" } else { "Higgsfield" }
            ),
        ));
    }
    let sizes: Vec<String> = m["sizes"]
        .as_array()
        .into_iter()
        .flatten()
        .map(js_str)
        .collect();
    if !m["pictures"].is_object() {
        m["pictures"] = json!({});
    }
    for s in &sizes {
        m["pictures"][s.as_str()] = json!({ "state": "making", "at": iso_now() });
    }
    put(lp, company, &m).await?;
    let brand = super::serve::brand_of(lp, company).await;
    for s in sizes {
        let (lp2, company, user, id, m, brand) = (
            lp.clone(),
            company.to_owned(),
            user.to_owned(),
            id.to_owned(),
            m.clone(),
            brand.clone(),
        );
        tokio::spawn(gtm_engine::spend::carry(async move {
            picture_one(&lp2, &company, &user, &id, &m, &brand, &s, own).await
        }));
    }
    get_master(lp, company, id).await
}

#[allow(clippy::too_many_arguments)]
async fn picture_one(
    lp: &Lp,
    company: &str,
    user: &str,
    id: &str,
    m: &Value,
    brand: &Value,
    s: &str,
    own: bool,
) {
    let gen_size = L::abm_ad::ad_out()[s]["gen"].as_str().unwrap_or("li-1.91");
    let Some(size) = make::size(gen_size) else {
        return;
    };
    static HEX: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"^#[0-9a-fA-F]{6}$").expect("re"));
    let a = AdIn {
        company: company.to_owned(),
        size,
        headline: String::new(),
        sub: None,
        cta: None,
        brief: format!(
            "{} {} Never: {}.",
            js_str(&m["brief"]["picture"]),
            layout_space(m["brief"]["layout"].as_str().unwrap_or("left")),
            js_str(&m["brief"]["never"])
        ),
        brand: BrandLook {
            name: Some(js_str(&brand["name"]))
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| "the brand".into()),
            colors: brand["colors"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter(|c| HEX.is_match(c))
                .map(str::to_owned)
                .collect(),
            fonts: Fonts {
                head: js_str(&brand["fonts"]["head"]),
                body: js_str(&brand["fonts"]["body"]),
            },
            tone: None,
        },
        ref_key: None,
        show_name: false,
    };
    let job = format!("abm-{}-{s}", js_str(&m["id"]));
    let mid = js_str(&m["id"]);
    let live = !own && !lp.env.mock;
    let mut hold: Option<String> = None;
    let r: Result<String, String> = async {
        if live {
            let reference = format!("{mid}:{s}");
            let h = ledger::reserve(
                &lp.db,
                Reserve {
                    company,
                    user,
                    agent: "abm",
                    action_key: "abm.ad_picture",
                    units: 1.,
                    reference: &reference,
                    credits: None,
                    why: "",
                },
                credits(),
            )
            .await
            .map_err(|e| e.to_string())?;
            hold = Some(h.id.to_string());
        }
        let bytes = if own {
            return Err("Your own picture key can't be used on this server yet".to_owned());
        } else if live {
            let ports = crate::ads::engine::Live {
                providers: lp.providers.as_ref().map(|p| (**p).clone()),
                ai: None,
                writer_mock: true,
            };
            let mut body = make::ad_request(&a, None, 0);
            if let Some(o) = body.as_object_mut() {
                o.remove("endpoint");
            }
            let raw = crate::ads::engine::Ports::picture(
                &ports,
                company,
                body,
                &format!("ad-img:{job}:0"),
            )
            .await?;
            make::fit_to(&raw, size)?
        } else {
            make::stand_in(&a, 0, None)?
        };
        let key = format!("{}{job}-0.jpg", make::ad_prefix(company));
        lp.files
            .put(&key, &bytes, "image/jpeg")
            .await
            .map_err(|e| e.to_string())?;
        Ok(key)
    }
    .await;
    match r {
        Ok(key) => {
            if let Some(h) = &hold {
                let _ = ledger::settle(&lp.db, h, 0.01, None, None, None, credits()).await;
            }
            set_picture(
                lp,
                company,
                id,
                s,
                &json!({ "state": "ready", "key": key, "at": iso_now() }),
            )
            .await;
            // A new picture: every approved company's ad is drawn again on it.
            if let Ok(cur) = get_master(lp, company, id).await {
                for mut v in list_versions(lp, company, id)
                    .await
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|v| v["status"] == "approved")
                {
                    if render_all(lp, company, &cur, &mut v).await.is_ok() {
                        let _ = put_version(lp, company, &v).await;
                    }
                }
            }
        }
        Err(e) => {
            if let Some(h) = &hold {
                let _ = ledger::refund(&lp.db, h).await;
            }
            set_picture(
                lp,
                company,
                id,
                s,
                &json!({ "state": "failed", "error": js_slice(&e, 140) }),
            )
            .await;
        }
    }
}

// ---- per company: words, checks, approval ---------------------------------------------------------------------------------
pub async fn list_versions(lp: &Lp, company: &str, master_id: &str) -> R<Vec<Value>> {
    let rows = sqlx::query(
        "select doc, status from abm_ad_versions where company_id = $1 and master_id = $2",
    )
    .bind(company)
    .bind(master_id)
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
    sqlx::query("insert into abm_ad_versions (master_id, company_id, account_id, status, doc) values ($1, $2, $3, $4, $5::jsonb) on conflict (master_id, account_id) do update set status = excluded.status, doc = excluded.doc, updated_at = now()")
        .bind(js_str(&v["masterId"]))
        .bind(company)
        .bind(js_str(&v["accountId"]))
        .bind(js_str(&v["status"]))
        .bind(v)
        .execute(&lp.db)
        .await?;
    Ok(())
}
fn facts_text(a: Option<&Value>) -> String {
    let Some(a) = a else { return " ".into() };
    let f: Vec<String> = a["facts"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| js_str(&f["text"]))
        .collect();
    format!("{} {}", f.join(" "), js_str(&a["angle"]))
}
fn competitors(seed: &Value) -> Vec<String> {
    seed["competitors"]
        .as_array()
        .into_iter()
        .flatten()
        .map(js_str)
        .collect()
}
static SLOT_GAP: LazyLock<regex::Regex> =
    LazyLock::new(|| regex::Regex::new(r"\{(company|industry)\}[,:]?\s*").expect("re"));
/// JS `.replace(/^\w/, (c) => c.toUpperCase())`.
fn cap_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) if f.is_ascii_alphanumeric() || f == '_' => {
            f.to_ascii_uppercase().to_string() + c.as_str()
        }
        Some(f) => f.to_string() + c.as_str(),
        None => String::new(),
    }
}

/// Write the words: `sample` the first 5 companies without one, `rest` all others, or `accountIds` again (Node `writeVersions`).
pub async fn write_versions(
    lp: &Lp,
    company: &str,
    master_id: &str,
    rest: bool,
    account_ids: &[String],
) -> R<Value> {
    let m = get_master(lp, company, master_id).await?;
    let accs = accounts_of(lp, company).await?;
    let have = list_versions(lp, company, master_id).await?;
    let seed = seed_of(lp, company).await;
    let done: Vec<String> = have
        .iter()
        .filter(|v| v["status"] != "failed" && v["status"] != "waiting")
        .map(|v| js_str(&v["accountId"]))
        .collect();
    let pick: Vec<&Value> = if !account_ids.is_empty() {
        accs.iter()
            .filter(|a| account_ids.contains(&js_str(&a["id"])))
            .collect()
    } else {
        accs.iter()
            .filter(|a| !done.contains(&js_str(&a["id"])))
            .take(if rest { 500 } else { 5 })
            .collect()
    };
    let problem = truthy(&m["slots"]["problem"]);
    let can_write = if problem {
        lp.writer_ready(company).await
    } else {
        true
    };
    let headline = js_str(&m["text"]["headline"]);
    let mut n = 0;
    for a in pick {
        let images = have
            .iter()
            .find(|x| x["accountId"] == a["id"])
            .map_or(json!({}), |x| {
                if x["images"].is_null() {
                    json!({})
                } else {
                    x["images"].clone()
                }
            });
        let mut v = json!({ "masterId": master_id, "accountId": a["id"], "status": "draft", "values": m["text"].clone(), "why": {}, "flags": [], "images": images, "at": iso_now() });
        if truthy(&m["slots"]["name"]) || truthy(&m["slots"]["industry"]) {
            match L::abm_ad::fill(&headline, a) {
                Some(h) => {
                    v["values"]["headline"] = json!(h);
                    v["why"]["headline"] = json!("Field");
                }
                None => {
                    v["values"]["headline"] =
                        json!(cap_first(&SLOT_GAP.replace_all(&headline, "")));
                    v["why"]["headline"] = json!("Fallback: a field was missing");
                }
            }
            if let Some(l) = L::abm_ad::fill(&js_str(&m["text"]["line"]), a) {
                v["values"]["line"] = json!(l);
            }
        }
        if problem {
            if !can_write {
                v["status"] = json!("waiting");
                v["error"] = json!("Waiting for your Claude");
            } else {
                let ask = format!(
                    "Write one short line for a LinkedIn ad aimed at {}. {} Use only the facts given; return an empty string if there's nothing to go on. {}",
                    js_str(&a["name"]),
                    js_str(&m["slots"]["problemInstruction"]),
                    crate::b::write_in::line_for(&lp.db, company).await
                );
                let ctx = json!({ "company": a["name"], "industry": s_or(&a["industry"], ""), "angle": s_or(&a["angle"], ""),
                    "facts": a.get("facts").filter(|f| !f.is_null()).cloned().unwrap_or(json!([])),
                    "we_sell": seed["offer"], "our_message": m["brief"]["message"] });
                match lp.write(&ask, &json!({ "type": "object", "properties": { "line": { "type": "string" } } }), &ctx).await {
                    Ok(out) => {
                        let raw = if out["line"].is_null() { out["text"].clone() } else { out["line"].clone() };
                        let t = clean(&raw, LINE_MAX + 20);
                        if !t.is_empty() && gtm_ai::writer::copy_problems(&t).iter().all(|p| *p == "too long") {
                            v["values"]["line"] = json!(t);
                            let research = a["facts"].as_array().is_some_and(|f| !f.is_empty());
                            v["why"]["line"] = json!(if research { "Written by the AI from research" } else { "Written by the AI" });
                        }
                    }
                    Err(e) if e.not_connected => {
                        v["status"] = json!("waiting");
                        v["error"] = json!("Waiting for your Claude");
                    }
                    Err(e) => {
                        v["status"] = json!("failed");
                        v["error"] = json!(js_slice(&e.message, 140));
                    }
                }
            }
        }
        v["flags"] = json!(L::abm_ad::check_ad(
            &v["values"],
            &facts_text(Some(a)),
            &competitors(&seed)
        ));
        put_version(lp, company, &v).await?;
        n += 1;
    }
    Ok(json!({ "written": n }))
}

/// Edit a company's words and/or approve them (Node `editVersion`); approving draws the ad and makes it the account's
/// 1:1 creative.
pub async fn edit_version(
    lp: &Lp,
    company: &str,
    master_id: &str,
    account_id: &str,
    b: &Value,
) -> R<Value> {
    let m = get_master(lp, company, master_id).await?;
    let mut v = list_versions(lp, company, master_id)
        .await?
        .into_iter()
        .find(|x| x["accountId"] == json!(account_id))
        .ok_or_else(|| LpError::new(404, "Not written yet"))?;
    let has_values = truthy(&b["values"]);
    if has_values {
        for k in ["headline", "line", "button"] {
            if b["values"][k].is_string() {
                v["values"][k] = json!(clean(&b["values"][k], usize::MAX));
                if !v["why"].is_object() {
                    v["why"] = json!({});
                }
                v["why"][k] = json!("Edited by you");
            }
        }
    }
    let accs = accounts_of(lp, company).await?;
    let a = accs.iter().find(|x| x["id"] == json!(account_id));
    let seed = seed_of(lp, company).await;
    v["flags"] = json!(L::abm_ad::check_ad(
        &v["values"],
        &facts_text(a),
        &competitors(&seed)
    ));
    if truthy(&b["approve"]) {
        if v["status"] == "waiting" {
            return Err(LpError::new(409, "Waiting for your Claude"));
        }
        v["status"] = json!("approved");
    } else if has_values && v["status"] == "approved" {
        v["status"] = json!("draft");
    }
    v["at"] = json!(iso_now());
    if v["status"] == "approved" {
        render_all(lp, company, &m, &mut v).await?;
    }
    put_version(lp, company, &v).await?;
    if v["status"] == "approved"
        && let Some(a) = a
    {
        to_creative(lp, company, &m, &v, a).await?;
    }
    Ok(v)
}
pub async fn approve_all(lp: &Lp, company: &str, master_id: &str) -> R<Value> {
    let vs: Vec<Value> = list_versions(lp, company, master_id)
        .await?
        .into_iter()
        .filter(|v| v["status"] == "draft" && v["flags"].as_array().is_none_or(Vec::is_empty))
        .collect();
    for v in &vs {
        edit_version(
            lp,
            company,
            master_id,
            &js_str(&v["accountId"]),
            &json!({ "approve": true }),
        )
        .await?;
    }
    Ok(json!({ "approved": vs.len() }))
}

// ---- drawing: the picture with the company's words on top ------------------------------------------------------------------
fn logo_url(m: &Value, a: Option<&Value>) -> Option<String> {
    let d = a.map(|a| js_str(&a["domain"])).filter(|d| !d.is_empty())?;
    truthy(&m["slots"]["logo"]).then(|| {
        format!(
            "https://www.google.com/s2/favicons?domain={}&sz=128",
            super::serve::enc(&d)
        )
    })
}
async fn render_ad(
    lp: &Lp,
    m: &Value,
    text: &Value,
    size: &str,
    brand: &Value,
    logo: Option<String>,
) -> Vec<u8> {
    let pic = match m["pictures"][size]["key"]
        .as_str()
        .filter(|k| !k.is_empty())
    {
        Some(k) => lp.files.read(k).await,
        None => None,
    };
    let logo = match logo {
        Some(u) => super::fetch_bytes(lp, &u, 2_000_000).await,
        None => None,
    };
    L::draw::draw_ad(m, text, size, brand, pic.as_deref(), logo.as_deref())
}
async fn render_all(lp: &Lp, company: &str, m: &Value, v: &mut Value) -> R<()> {
    let brand = super::serve::brand_of(lp, company).await;
    let accs = accounts_of(lp, company).await?;
    let a = accs.iter().find(|x| x["id"] == v["accountId"]);
    let logo = logo_url(m, a);
    let acc_key: String = js_str(&v["accountId"])
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
        .collect();
    for s in m["sizes"].as_array().into_iter().flatten().map(js_str) {
        let bytes = render_ad(lp, m, &v["values"], &s, &brand, logo.clone()).await;
        let key = format!(
            "{}abm-{}-{acc_key}-{s}.jpg",
            make::ad_prefix(company),
            js_str(&m["id"])
        );
        lp.files
            .put(&key, &bytes, "image/jpeg")
            .await
            .map_err(|e| LpError::internal(e.to_string()))?;
        if !v["images"].is_object() {
            v["images"] = json!({});
        }
        v["images"][s.as_str()] = json!(key);
    }
    Ok(())
}
/// The approved ad becomes the account's 1:1 creative in the ABM document (its campaign picks it).
async fn to_creative(lp: &Lp, company: &str, m: &Value, v: &Value, a: &Value) -> R<()> {
    let img = [&v["images"]["wide"], &v["images"]["square"]]
        .into_iter()
        .find(|x| !x.is_null())
        .map(js_str);
    let id = format!("ad-{}-{}", js_str(&m["id"]), js_str(&a["id"]));
    base::flow_mutate(&lp.db, company, |d| {
        let Some(acc) = d["accounts"].as_array().and_then(|x| x.iter().find(|x| x["id"] == a["id"])) else { return };
        let mut c = json!({ "id": id, "name": format!("{} · 1:1", js_str(&a["name"])), "stage": acc["stage"], "accountId": a["id"],
            "headline": v["values"]["headline"], "sub": v["values"]["line"], "tint": "linear-gradient(135deg,#1e3a8a,#3d4ee6)", "status": "approved" });
        if let Some(i) = &img {
            c["img"] = json!(format!("/api/ads/file?k={}", super::serve::enc(i)));
        }
        if !d["creatives"].is_array() {
            d["creatives"] = json!([]);
        }
        if let Some(list) = d["creatives"].as_array_mut() {
            match list.iter().position(|x| x["id"] == json!(id)) {
                Some(i) => list[i] = c,
                None => list.push(c),
            }
        }
    })
    .await?;
    Ok(())
}
/// The ad as a JPEG: a company's words when written, else the master's with a sample company (Node `preview`).
pub async fn preview(
    lp: &Lp,
    company: &str,
    master_id: &str,
    account_id: Option<&str>,
    size: &str,
) -> R<Vec<u8>> {
    let m = get_master(lp, company, master_id).await?;
    let (v, a) = match account_id {
        Some(id) => (
            list_versions(lp, company, master_id)
                .await?
                .into_iter()
                .find(|x| x["accountId"] == json!(id)),
            accounts_of(lp, company)
                .await?
                .into_iter()
                .find(|x| x["id"] == json!(id)),
        ),
        None => (None, None),
    };
    let text = match &v {
        Some(v) => v["values"].clone(),
        None => {
            let mut t = m["text"].clone();
            let h = js_str(&m["text"]["headline"]);
            t["headline"] = json!(
                L::abm_ad::fill(&h, &json!({ "name": "Acme", "industry": "Software" }))
                    .unwrap_or(h)
            );
            t
        }
    };
    let brand = super::serve::brand_of(lp, company).await;
    Ok(render_ad(lp, &m, &text, size, &brand, logo_url(&m, a.as_ref())).await)
}
