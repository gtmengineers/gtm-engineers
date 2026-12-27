//! The Ads → pages board (Node `pipeline/abm-lp/ads.ts`): each ad points at one page version; campaigns are read from
//! their own landing link (ads_link.rs). Hand-added ads live on the page doc (`page.ads`), written with `jsonb_set` so
//! the canvas editor's revision check isn't disturbed.

use super::ads_link::{self, CampaignRef, LIVE_NOTE};
use super::base::{jnum, js_str, new_id, truthy};
use super::pages::{self, js_number, js_round, js_slice};
use super::{Lp, LpError, R, iso_now};
use gtm_lp_render as L;
use serde_json::{Map, Value, json};

fn ads_of(page: &Value) -> Vec<Value> {
    page["ads"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|a| a["kind"] != "linkedin" && a["kind"] != "abm")
        .cloned()
        .collect()
}
async fn write_ads(lp: &Lp, company: &str, page_id: &str, ads: &[Value]) -> R<()> {
    let keep: Vec<&Value> = ads
        .iter()
        .filter(|a| a["kind"] != "linkedin" && a["kind"] != "abm")
        .take(100)
        .collect();
    sqlx::query("update abm_lp_pages set doc = jsonb_set(doc, '{ads}', $3::jsonb), updated_at = now() where company_id = $1 and id = $2")
        .bind(company)
        .bind(page_id)
        .bind(json!(keep))
        .execute(&lp.db)
        .await?;
    Ok(())
}
fn cam_id(r: &Value) -> String {
    format!("{}:{}", js_str(&r["kind"]), js_str(&r["id"]))
}
/// `linkedin:<id>` or `abm:<id>` (1–60 characters, one line).
fn cam_ref(id: &Value) -> Option<CampaignRef> {
    let s = js_str(id);
    let (k, rest) = s.split_once(':')?;
    let n = rest.encode_utf16().count();
    ((k == "linkedin" || k == "abm")
        && (1..=60).contains(&n)
        && !rest.contains(['\n', '\r', '\u{2028}', '\u{2029}']))
    .then(|| CampaignRef {
        kind: k.into(),
        id: rest.into(),
    })
}
fn find_version<'a>(page: &'a Value, id: &Value) -> Option<&'a Value> {
    page["versions"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|x| x["id"] == *id)
}
fn base_name(page: &Value, v: &str) -> String {
    match v {
        "base" => "Base".into(),
        "company" => "Their company page".into(),
        _ => find_version(page, &json!(v))
            .map_or_else(|| "another version".into(), |x| js_str(&x["name"])),
    }
}
/// Where a campaign lands now, in a few words.
fn lands_text(l: &Value, choices: &[Value]) -> String {
    match l["kind"].as_str() {
        Some("none") => return "No landing page".into(),
        Some("url") => {
            let u = js_str(&l["url"]);
            let u = u
                .strip_prefix("https://")
                .or_else(|| u.strip_prefix("http://"))
                .unwrap_or(&u)
                .to_owned();
            return js_slice(&u, 60);
        }
        _ => {}
    }
    let p = choices.iter().find(|x| x["id"] == l["pageId"]);
    let v = if l["kind"] == "company" {
        "Their company page".to_owned()
    } else if l["versionId"] == "base" {
        "Base".to_owned()
    } else {
        p.and_then(|p| {
            p["versions"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|x| x["id"] == l["versionId"])
                .map(|x| js_str(&x["name"]))
        })
        .unwrap_or_else(|| "a deleted version".into())
    };
    format!(
        "{v} · {}",
        p.map_or_else(|| "a page".to_owned(), |p| js_str(&p["name"]))
    )
}

/// The board: ads with their tracked links, campaigns landing elsewhere, each version's fill rate (Node `adsBoard`).
pub async fn ads_board(lp: &Lp, company: &str, page_id: &str) -> R<Value> {
    let page = pages::get_page(lp, company, page_id).await?;
    let url = super::serve::base_url(lp, company, &page).await?;
    let brand = super::serve::brand_of(lp, company).await;
    let campaigns = ads_link::ad_campaigns(lp, company).await;
    let choices = ads_link::landing_choices(lp, company).await?;
    let ch = json!(choices);
    let results = super::results::page_results(lp, company, &page, 30, false).await?;
    let mut rates = Map::new();
    for r in results["rows"].as_array().into_iter().flatten() {
        rates.insert(
            js_str(&r["id"]),
            json!({ "visitors": r["visitors"], "fills": r["fills"], "rate": r["rate"] }),
        );
    }
    let here: Vec<(Value, Value)> = campaigns
        .into_iter()
        .map(|c| {
            let l = L::ads::read_landing(c["landing"].as_str(), &ch);
            (c, l)
        })
        .collect();
    let on_page =
        |l: &Value| (l["kind"] == "page" || l["kind"] == "company") && l["pageId"] == page["id"];
    let mut out_ads = vec![];
    for (c, l) in here.iter().filter(|(_, l)| on_page(l)) {
        let version_id = if l["kind"] == "company" {
            "company".to_owned()
        } else {
            js_str(&l["versionId"])
        };
        let landing = js_str(&c["landing"]);
        let utm = L::ads::read_link(&landing)["utm"].clone();
        let mut ad = Map::new();
        ad.insert("id".into(), json!(cam_id(&c["ref"])));
        ad.insert("kind".into(), c["ref"]["kind"].clone());
        ad.insert("ref".into(), c["ref"]["id"].clone());
        ad.insert("name".into(), c["name"].clone());
        ad.insert("platform".into(), json!("linkedin"));
        ad.insert("versionId".into(), json!(version_id));
        ad.insert(
            "campaign".into(),
            if utm["campaign"].is_null() {
                json!("")
            } else {
                utm["campaign"].clone()
            },
        );
        if truthy(&c["headline"]) {
            ad.insert("headline".into(), c["headline"].clone());
        }
        ad.insert("clicks".into(), c["clicks"].clone());
        ad.insert("impressions".into(), c["impressions"].clone());
        ad.insert("createdAt".into(), json!(""));
        let adv = Value::Object(ad.clone());
        let mut warn: Vec<String> = L::ads::landing_warnings(l, &ch)
            .into_iter()
            .filter(|p| p != "Page not published")
            .collect();
        let v = find_version(&page, &json!(version_id));
        let plain = l["kind"] == "page" && !truthy(&l["gone"]) && warn.is_empty();
        let at = if plain {
            L::ads::lands_on(&page, &landing)
        } else {
            version_id.clone()
        };
        if plain && at != version_id {
            warn.push(format!("Lands on {}", base_name(&page, &at)));
        }
        let mut problems: Vec<String> = if page["status"] != "live" {
            vec!["Page isn't live yet".into()]
        } else {
            vec![]
        };
        problems.extend(warn);
        ad.insert("link".into(), json!(landing));
        ad.insert("problems".into(), json!(problems));
        ad.insert(
            "alsoByUtm".into(),
            json!(v.is_some_and(|v| L::ads::utm_catches(v, &adv))),
        );
        ad.insert("campaignStatus".into(), c["status"].clone());
        ad.insert("live".into(), c["live"].clone());
        ad.insert("accountId".into(), c["accountId"].clone());
        out_ads.push(Value::Object(ad));
    }
    for a in ads_of(&page) {
        let link = L::ads::tracked_link(&url, &a);
        let v = find_version(&page, &a["versionId"]);
        let mut o = a.as_object().cloned().unwrap_or_default();
        o.insert("link".into(), json!(link));
        o.insert(
            "problems".into(),
            json!(L::ads::link_problems(&page, &a, &link)),
        );
        o.insert(
            "alsoByUtm".into(),
            json!(v.is_some_and(|v| L::ads::utm_catches(v, &a))),
        );
        o.remove("campaignStatus");
        o.insert("live".into(), json!(false));
        o.insert("accountId".into(), Value::Null);
        out_ads.push(Value::Object(o));
    }
    let mine = json!({ "versions": choices.iter().find(|p| p["id"] == page["id"]).map_or(json!([]), |p| p["versions"].clone()) });
    let others: Vec<Value> = here
        .iter()
        .filter(|(_, l)| !on_page(l))
        .take(60)
        .map(|(c, l)| {
            let suggest = if truthy(&c["accountId"]) { "company".to_owned() } else { L::ads::version_for_industry(&mine, c["industry"].as_str()) };
            json!({ "id": cam_id(&c["ref"]), "kind": c["ref"]["kind"], "name": c["name"], "status": c["status"], "live": c["live"], "headline": c["headline"],
                "clicks": c["clicks"], "impressions": c["impressions"], "accountId": c["accountId"], "lands": lands_text(l, &choices),
                "warnings": L::ads::landing_warnings(l, &ch), "suggest": suggest })
        })
        .collect();
    let mut pv = Map::new();
    for k in ["id", "name", "status", "sections", "parts"] {
        pv.insert(k.into(), page[k].clone());
    }
    pv.insert(
        "versions".into(),
        if page["versions"].is_null() {
            json!([])
        } else {
            page["versions"].clone()
        },
    );
    if let Some(h) = page.get("holdout") {
        pv.insert("holdout".into(), h.clone());
    }
    pv.insert("seo".into(), page["seo"].clone());
    Ok(
        json!({ "page": pv, "brand": brand, "url": url, "rates": rates, "ads": out_ads, "campaigns": others }),
    )
}

fn clean(v: &Value, n: usize) -> String {
    static TAG: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"<[^>]*>").expect("re"));
    static SP: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\s+").expect("re"));
    let s = TAG.replace_all(&js_str(v), "").into_owned();
    js_slice(SP.replace_all(&s, " ").trim(), n)
}
fn ok_version(page: &Value, v: &Value) -> Option<String> {
    (*v == "base" || find_version(page, v).is_some()).then(|| js_str(v))
}
fn ok_image(v: &Value) -> Option<String> {
    let s = js_str(v);
    let bad = |c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>');
    let ok = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("/api/"))
        .is_some_and(|r| !r.is_empty() && !r.contains(bad))
        && s.encode_utf16().count() < 600;
    ok.then_some(s)
}
fn ok_num(v: &Value) -> Option<Value> {
    if v.is_null() || *v == json!("") {
        return None;
    }
    let n = js_number(v);
    (n.is_finite() && n >= 0.0).then(|| jnum(js_round(n)))
}
fn platform_ok(p: &Value) -> bool {
    p.as_str()
        .is_some_and(|p| L::ads::PLATFORMS.iter().any(|x| x.0 == p))
}
fn with_made(mut board: Value, made: Option<String>) -> Value {
    if let Some(m) = made {
        board["made"] = json!(m);
    }
    board
}

/// Add, change or remove an ad, or make a version for it; the board again, `made` after "make" (Node `changeAds`).
pub async fn change_ads(lp: &Lp, company: &str, page_id: &str, b: &Value) -> R<Value> {
    let page = pages::get_page(lp, company, page_id).await?;
    let mut ads = ads_of(&page);
    let mut made: Option<String> = None;
    let action = b["action"].as_str().unwrap_or("");
    let cref = if action == "add" && (b["kind"] == "linkedin" || b["kind"] == "abm") {
        Some(cam_ref(&b["ref"]).unwrap_or(CampaignRef {
            kind: js_str(&b["kind"]),
            id: clean(&b["ref"], 60),
        }))
    } else {
        cam_ref(&b["id"])
    };
    if let Some(cref) = cref {
        match action {
            "add" | "update" => {
                let want = if b["versionId"].is_null() {
                    json!("base")
                } else {
                    b["versionId"].clone()
                };
                let v = if want == "company" {
                    "company".to_owned()
                } else {
                    ok_version(&page, &want)
                        .ok_or_else(|| LpError::new(400, "That version isn't on this page"))?
                };
                ads_link::set_landing(
                    lp,
                    company,
                    &cref,
                    &json!({ "pageId": page_id, "versionId": v }),
                )
                .await?;
            }
            "make" => {
                let c = ads_link::ad_campaigns(lp, company)
                    .await
                    .into_iter()
                    .find(|x| {
                        x["ref"]["kind"] == json!(cref.kind) && x["ref"]["id"] == json!(cref.id)
                    })
                    .ok_or_else(|| LpError::new(404, "Campaign not found"))?;
                if truthy(&c["live"]) {
                    return Err(LpError::code(409, LIVE_NOTE, "live_ad"));
                }
                let name = clean(
                    if truthy(&c["headline"]) {
                        &c["headline"]
                    } else {
                        &c["name"]
                    },
                    40,
                );
                let aud =
                    L::ads::ad_audience(&json!({ "campaign": L::ads::slug(&js_str(&c["name"])) }));
                let r = pages::create_version(
                    lp,
                    company,
                    page_id,
                    &json!({ "name": name, "audience": aud, "status": "draft" }),
                )
                .await?;
                let vid = js_str(&r["version"]["id"]);
                ads_link::set_landing(
                    lp,
                    company,
                    &cref,
                    &json!({ "pageId": page_id, "versionId": vid }),
                )
                .await?;
                made = Some(vid);
            }
            "remove" => return Err(LpError::new(400, "Change where it lands in the campaign")),
            _ => return Err(LpError::new(400, "Unknown change")),
        }
        return Ok(with_made(ads_board(lp, company, page_id).await?, made));
    }
    match action {
        "add" => {
            if ads.len() >= 100 {
                return Err(LpError::new(400, "A page can have up to 100 ads"));
            }
            let kind = if b["kind"] == "creative" || b["kind"] == "link" {
                js_str(&b["kind"])
            } else {
                "link".into()
            };
            let r = if kind == "link" {
                None
            } else {
                Some(clean(&b["ref"], 80)).filter(|s| !s.is_empty())
            };
            if kind != "link" && r.is_none() {
                return Err(LpError::new(400, "Pick the ad"));
            }
            if let Some(r) = &r
                && ads
                    .iter()
                    .any(|a| a["kind"] == json!(kind) && a["ref"] == json!(r))
            {
                return Err(LpError::new(409, "That ad is already on the board"));
            }
            let name = clean(&b["name"], 80);
            let headline = Some(clean(&b["headline"], 120)).filter(|s| !s.is_empty());
            let (clicks, impressions) = (ok_num(&b["clicks"]), ok_num(&b["impressions"]));
            let platform = if platform_ok(&b["platform"]) {
                js_str(&b["platform"])
            } else if kind == "creative" {
                "linkedin".into()
            } else {
                "other".into()
            };
            if name.is_empty() {
                return Err(LpError::new(400, "Name the ad"));
            }
            let id = new_id("ad");
            let want = clean(&b["campaign"], 40);
            let campaign = L::ads::free_campaign(
                if want.is_empty() { &name } else { &want },
                &json!(ads),
                None,
            );
            let mut a = Map::new();
            a.insert("id".into(), json!(id));
            a.insert("kind".into(), json!(kind));
            if let Some(r) = r {
                a.insert("ref".into(), json!(r));
            }
            a.insert("name".into(), json!(name));
            a.insert("platform".into(), json!(platform));
            a.insert(
                "versionId".into(),
                json!(ok_version(&page, &b["versionId"]).unwrap_or_else(|| "base".into())),
            );
            a.insert("campaign".into(), json!(campaign));
            a.insert(
                "content".into(),
                json!(id.chars().skip(3).take(12).collect::<String>()),
            );
            if let Some(i) = ok_image(&b["image"]) {
                a.insert("image".into(), json!(i));
            }
            if let Some(h) = headline {
                a.insert("headline".into(), json!(h));
            }
            if let Some(c) = clicks {
                a.insert("clicks".into(), c);
            }
            if let Some(i) = impressions {
                a.insert("impressions".into(), i);
            }
            a.insert("createdAt".into(), json!(iso_now()));
            ads.push(Value::Object(a));
        }
        "update" | "make" => {
            let all = json!(ads.clone());
            let i = ads
                .iter()
                .position(|x| x["id"] == b["id"])
                .ok_or_else(|| LpError::new(404, "Ad not found"))?;
            if action == "make" {
                let a = &ads[i];
                let name = clean(
                    if truthy(&a["headline"]) {
                        &a["headline"]
                    } else {
                        &a["name"]
                    },
                    40,
                );
                let r = pages::create_version(
                    lp,
                    company,
                    page_id,
                    &json!({ "name": name, "audience": L::ads::ad_audience(a), "status": "draft" }),
                )
                .await?;
                let vid = js_str(&r["version"]["id"]);
                ads[i]["versionId"] = json!(vid);
                made = Some(vid);
            } else {
                let a = &mut ads[i];
                if b.get("versionId").is_some() {
                    let v = ok_version(&page, &b["versionId"])
                        .ok_or_else(|| LpError::new(400, "That version isn't on this page"))?;
                    a["versionId"] = json!(v);
                }
                if b.get("name").is_some() {
                    let n = clean(&b["name"], 80);
                    if !n.is_empty() {
                        a["name"] = json!(n);
                    }
                }
                if b.get("platform").is_some() && platform_ok(&b["platform"]) {
                    a["platform"] = b["platform"].clone();
                }
                if b.get("campaign").is_some() {
                    let c = clean(&b["campaign"], 40);
                    if !c.is_empty() {
                        let own = js_str(&a["id"]);
                        a["campaign"] = json!(L::ads::free_campaign(&c, &all, Some(&own)));
                    }
                }
                if a["kind"] == "link" {
                    for k in ["clicks", "impressions"] {
                        if b.get(k).is_some() {
                            match ok_num(&b[k]) {
                                Some(n) => a[k] = n,
                                None => {
                                    if let Some(o) = a.as_object_mut() {
                                        o.remove(k);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        "remove" => ads.retain(|x| x["id"] != b["id"]),
        _ => return Err(LpError::new(400, "Unknown change")),
    }
    write_ads(lp, company, page_id, &ads).await?;
    Ok(with_made(ads_board(lp, company, page_id).await?, made))
}
