//! One landing link per ad (Node `pipeline/abm-lp/ads-link.ts`). The campaign's own link (`abm_li_campaigns.landing_url`,
//! or `li.ad.url` in the ABM document) is the only source of truth. A campaign running on LinkedIn keeps its link.
//! LinkedIn campaign reads and the landing-link save are small private queries (Node `abm/linkedin/campaigns.ts`).

use super::base::{self, js_str, truthy};
use super::pages::js_slice;
use super::{Lp, LpError, R};
use gtm_lp_render as L;
use serde_json::{Value, json};
use sqlx::Row;

pub const LIVE_NOTE: &str =
    "Running on LinkedIn · its link can't change. Make a new campaign to use this page";
const LIVE: [&str; 2] = ["active", "paused"];

/// A campaign: `kind` is "linkedin" (abm_li_campaigns) or "abm" (the ABM document).
#[derive(Clone, Debug, PartialEq)]
pub struct CampaignRef {
    pub kind: String,
    pub id: String,
}

static HTTPS: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| regex::Regex::new(r"^https://\S+\.\S+").expect("re"));

fn url_of(lp: &Lp, page: &Value, d: &Value) -> String {
    if truthy(&page["site"]) {
        js_str(&page["site"]["url"])
    } else if d["status"] == "active" {
        format!("https://{}/{}", js_str(&d["host"]), js_str(&page["slug"]))
    } else {
        format!("{}/lp/{}", lp.origin(), js_str(&page["id"]))
    }
}

/// Every page with its versions, for the picker; live pages first (Node `landingChoices`).
pub async fn landing_choices(lp: &Lp, company: &str) -> R<Vec<Value>> {
    let rows = sqlx::query(
        "select doc, status from abm_lp_pages where company_id = $1 order by (status = 'live') desc, updated_at desc limit 100",
    )
    .bind(company)
    .fetch_all(&lp.db)
    .await?;
    let d = super::serve::domain_of(lp, company).await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let mut doc: Value = r.get("doc");
            doc["status"] = json!(r.get::<String, _>("status"));
            let p = L::lp::migrate_page(&doc);
            let versions: Vec<Value> = p["versions"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|v| {
                    json!({ "id": v["id"], "name": v["name"], "letter": v["letter"], "color": v["color"], "status": v["status"],
                        "industries": L::ads::industries_of(v.get("audience").filter(|a| !a.is_null())) })
                })
                .collect();
            json!({ "id": p["id"], "name": p["name"], "status": p["status"], "url": url_of(lp, &p, &d), "versions": versions })
        })
        .collect())
}

/// The link for a target (Node `linkFor`). `target`: null, `{ url }` or `{ pageId, versionId }`; `c`: `{ name, id, accountId? }`.
pub async fn link_for(
    lp: &Lp,
    company: &str,
    target: &Value,
    c: &Value,
    choices: Option<&[Value]>,
) -> R<String> {
    if !truthy(target) {
        return Ok(String::new());
    }
    if target.get("url").is_some() {
        let u = js_str(&target["url"]).trim().to_owned();
        if !u.is_empty() && !HTTPS.is_match(&u) {
            return Err(LpError::new(400, "Use an https:// page"));
        }
        return Ok(js_slice(&u, 500));
    }
    let own;
    let all = match choices {
        Some(c) => c,
        None => {
            own = landing_choices(lp, company).await?;
            &own[..]
        }
    };
    let p = all
        .iter()
        .find(|x| x["id"] == target["pageId"])
        .ok_or_else(|| LpError::new(404, "Page not found"))?;
    let v = if target["versionId"].is_null() {
        "base".to_owned()
    } else {
        js_str(&target["versionId"])
    };
    let url = js_str(&p["url"]);
    if v == "company" {
        let acc = c["accountId"]
            .as_str()
            .filter(|a| !a.is_empty())
            .ok_or_else(|| LpError::new(400, "Their company page is for 1:1 campaigns"))?;
        let toks = base::tokens_for(&lp.db, &lp.env.tag_secret, company, &[acc.to_owned()]).await?;
        return Ok(L::ads::campaign_link(
            &url,
            "company",
            c,
            Some(&js_str(&toks[acc])),
        ));
    }
    if v != "base"
        && !p["versions"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|x| x["id"] == json!(v))
    {
        return Err(LpError::new(400, "That version isn't on this page"));
    }
    Ok(L::ads::campaign_link(&url, &v, c, None))
}

/// The default link for a new ABM campaign (Node `defaultLanding`); "" when no page is live.
pub async fn default_landing(lp: &Lp, company: &str, c: &Value) -> R<String> {
    let all = landing_choices(lp, company).await?;
    let live: Vec<&Value> = all.iter().filter(|p| p["status"] == "live").collect();
    let Some(first) = live.first() else {
        return Ok(String::new());
    };
    if truthy(&c["accountId"]) {
        return link_for(
            lp,
            company,
            &json!({ "pageId": first["id"], "versionId": "company" }),
            c,
            Some(&all),
        )
        .await;
    }
    let ind = js_str(&c["industry"]).trim().to_owned();
    let hit = if ind.is_empty() {
        None
    } else {
        live.iter()
            .find(|p| L::ads::version_for_industry(p, Some(&ind)) != "base")
    };
    let p = hit.unwrap_or(first);
    let v = L::ads::version_for_industry(p, Some(&ind));
    link_for(
        lp,
        company,
        &json!({ "pageId": p["id"], "versionId": v }),
        c,
        Some(&all),
    )
    .await
}

/// Every ABM campaign with its landing link: LinkedIn campaigns and ABM campaigns (Node `adCampaigns`).
pub async fn ad_campaigns(lp: &Lp, company: &str) -> Vec<Value> {
    let li = sqlx::query("select id, name, status, kind, cluster_key, account_ids, landing_url, creative, clicks, impressions from abm_li_campaigns where company_id = $1 and status <> 'deleted' order by created_at desc limit 100")
        .bind(company)
        .fetch_all(&lp.db)
        .await
        .unwrap_or_default();
    let mut out: Vec<Value> = li
        .into_iter()
        .map(|r| {
            let status: String = r.get("status");
            let kind: String = r.try_get("kind").unwrap_or_default();
            let ids: Value = r.try_get("account_ids").unwrap_or(json!([]));
            let creative: Option<Value> = r.try_get("creative").ok().flatten();
            let ck: Option<String> = r.try_get("cluster_key").ok().flatten();
            let headline = creative.map(|c| c["headline"].clone()).filter(|h| !h.is_null()).unwrap_or(json!(""));
            let industry = if kind == "cluster" {
                ck.unwrap_or_default().split('|').nth(1).map_or(Value::Null, |s| json!(s))
            } else {
                Value::Null
            };
            json!({ "ref": { "kind": "linkedin", "id": r.get::<String, _>("id") }, "name": r.get::<String, _>("name"), "status": status,
                "live": LIVE.contains(&status.as_str()), "headline": headline,
                "clicks": r.try_get::<i32, _>("clicks").unwrap_or(0), "impressions": r.try_get::<i32, _>("impressions").unwrap_or(0),
                "landing": r.try_get::<Option<String>, _>("landing_url").ok().flatten().unwrap_or_default(),
                "accountId": if kind == "one" { if ids[0].is_null() { Value::Null } else { ids[0].clone() } } else { Value::Null },
                "industry": industry })
        })
        .collect();
    if let Ok((doc, _)) = base::flow_load(&lp.db, company).await {
        for c in doc["campaigns"].as_array().into_iter().flatten() {
            let url = &c["li"]["ad"]["url"];
            let state = &c["linkedin"]["state"];
            let or = |v: &Value, d: Value| if v.is_null() { d } else { v.clone() };
            out.push(json!({ "ref": { "kind": "abm", "id": c["id"] }, "name": c["name"], "status": or(state, c["status"].clone()),
                "live": state.as_str().is_some_and(|s| LIVE.contains(&s)),
                "headline": if c["li"]["ad"]["headline"].is_null() { String::new() } else { js_str(&c["li"]["ad"]["headline"]) },
                "clicks": or(&c["clicks"], json!(0)), "impressions": or(&c["impressions"], json!(0)), "landing": url.as_str().unwrap_or(""),
                "accountId": or(&c["accountId"], Value::Null), "industry": or(&c["industry"], Value::Null) }));
        }
    }
    out
}

/// Load the ABM document, change it, save it unless the change failed; retried on a clash (Node `mutate`, whose
/// thrown error saves nothing). None when no document is stored.
async fn mutate_try(lp: &Lp, company: &str, f: impl Fn(&mut Value) -> R<()>) -> R<Option<()>> {
    for _ in 0..4 {
        let (mut doc, version) = base::flow_load(&lp.db, company).await?;
        if version == 0 {
            return Ok(None);
        }
        f(&mut doc)?;
        let n = sqlx::query("update abm_flow set doc = $2, version = version + 1, updated_at = now() where company_id = $1 and version = $3")
            .bind(company)
            .bind(&doc)
            .bind(version)
            .execute(&lp.db)
            .await?
            .rows_affected();
        if n > 0 {
            return Ok(Some(()));
        }
    }
    Err(LpError::internal("Changed somewhere else"))
}

/// Point a campaign at a page version, its company page, or any link (Node `setLanding`). → `{ url, landing }`.
pub async fn set_landing(lp: &Lp, company: &str, r: &CampaignRef, target: &Value) -> R<Value> {
    let choices = landing_choices(lp, company).await?;
    let ch = json!(choices);
    if r.kind == "linkedin" {
        let id = js_slice(&r.id, 40);
        let row = sqlx::query("select id, name, status, kind, account_ids, landing_url, creative, li_post_urn, li_creative_urn from abm_li_campaigns where company_id = $1 and id = $2")
            .bind(company)
            .bind(&id)
            .fetch_optional(&lp.db)
            .await?
            .ok_or_else(|| LpError::new(404, "Not found"))?;
        let status: String = row.get("status");
        if LIVE.contains(&status.as_str()) {
            return Err(LpError::code(409, LIVE_NOTE, "live_ad"));
        }
        let kind: String = row.try_get("kind").unwrap_or_default();
        let ids: Value = row.try_get("account_ids").unwrap_or(json!([]));
        let c = json!({ "name": row.get::<String, _>("name"), "id": row.get::<String, _>("id"), "accountId": if kind == "one" { ids[0].clone() } else { Value::Null } });
        let url = link_for(lp, company, target, &c, Some(&choices)).await?;
        save_li_landing(lp, company, &row, &url).await?;
        return Ok(json!({ "url": url, "landing": L::ads::read_landing(Some(&url), &ch) }));
    }
    if r.kind == "abm" {
        let (doc, _) = base::flow_load(&lp.db, company).await?;
        let c = doc["campaigns"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|x| x["id"] == json!(r.id))
            .cloned()
            .ok_or_else(|| LpError::new(404, "Campaign not found"))?;
        let url = link_for(
            lp,
            company,
            target,
            &json!({ "name": c["name"], "id": c["id"], "accountId": c["accountId"] }),
            Some(&choices),
        )
        .await?;
        let done = mutate_try(lp, company, |d| {
            let x = d["campaigns"]
                .as_array_mut()
                .and_then(|a| a.iter_mut().find(|y| y["id"] == json!(r.id)))
                .ok_or_else(|| LpError::new(404, "Campaign not found"))?;
            if x["linkedin"]["state"]
                .as_str()
                .is_some_and(|s| LIVE.contains(&s))
            {
                return Err(LpError::code(409, LIVE_NOTE, "live_ad"));
            }
            if !truthy(&x["li"]) {
                return Err(LpError::new(
                    409,
                    "Open the campaign once, then pick its page",
                ));
            }
            if !x["li"]["ad"].is_object() {
                x["li"]["ad"] = json!({});
            }
            x["li"]["ad"]["url"] = json!(url);
            Ok(())
        })
        .await?;
        if done.is_none() {
            return Err(LpError::new(404, "Campaign not found"));
        }
        return Ok(json!({ "url": url, "landing": L::ads::read_landing(Some(&url), &ch) }));
    }
    Err(LpError::new(400, "Pick the campaign"))
}

/// Node `campaigns.ts` `save(companyId, id, { landingUrl })`: the link only, on a campaign that isn't live.
async fn save_li_landing(lp: &Lp, company: &str, c: &sqlx::postgres::PgRow, url: &str) -> R<()> {
    let u = url.trim();
    if !u.is_empty() && !HTTPS.is_match(u) {
        return Err(LpError::new(400, "Use an https:// page on your site"));
    }
    let u = js_slice(u, 500);
    let status: String = c.get("status");
    let cur: Option<String> = c.try_get("landing_url").ok().flatten();
    let creative: Option<Value> = c.try_get("creative").ok().flatten();
    let post: Option<String> = c.try_get("li_post_urn").ok().flatten();
    let made: Option<String> = c.try_get("li_creative_urn").ok().flatten();
    let mut back = if status == "pushed" || status == "on_hold" {
        ", status = 'draft'".to_owned()
    } else {
        String::new()
    };
    let tla = creative.is_some_and(|x| x["kind"] == "tla");
    if cur.as_deref() != Some(u.as_str())
        && !tla
        && (post.is_some_and(|p| !p.is_empty()) || made.is_some_and(|p| !p.is_empty()))
    {
        back.push_str(", li_post_urn = null, li_creative_urn = null");
    }
    sqlx::query(&format!("update abm_li_campaigns set landing_url = $3{back}, updated_at = now() where company_id = $1 and id = $2"))
        .bind(company)
        .bind(c.get::<String, _>("id"))
        .bind(&u)
        .execute(&lp.db)
        .await?;
    Ok(())
}
