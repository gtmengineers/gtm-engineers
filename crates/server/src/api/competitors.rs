//! Competitors (Node `app/api/competitors/*`): one competitor's page, tracking (what's read for each and how often),
//! daily change alerts, site structure, competitor research (ads, messages, search ads, landing pages) and the landing
//! page screenshots.

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_areas::competitors::{
    Comp, ads, diff, host_of, landing, market,
    net::{js_str, truthy},
    people, research, sched, structure, view, watch,
};
use gtm_auth::member::{Access, Member};
use serde_json::{Map, Value, json};
use std::collections::HashMap;

type Q = Query<HashMap<String, String>>;

async fn member(
    api: &Api,
    headers: &HeaderMap,
    agent: Option<(&str, Access)>,
) -> Result<Member, Response> {
    let m = api.member(headers).await?;
    if let Some((a, need)) = agent {
        m.require(a, need).map_err(|e| {
            let status = StatusCode::from_u16(e.status).unwrap_or(StatusCode::FORBIDDEN);
            (status, [("content-type", "application/json")], e.body()).into_response()
        })?;
    }
    Ok(m)
}
macro_rules! signed_in {
    ($api:expr, $h:expr, $need:expr) => {
        match member(&$api, &$h, $need).await {
            Ok(m) => m,
            Err(r) => return r,
        }
    };
}
/// Node `await req.json().catch(() => ({}))`.
fn body_json(b: &Bytes) -> Value {
    serde_json::from_slice(b).unwrap_or_else(|_| json!({}))
}
/// JSON as Node sends it: whole numbers without ".0".
fn ok(mut v: Value) -> Response {
    gtm_areas::competitors::net::js_numbers(&mut v);
    Json(v).into_response()
}
fn bad(msg: &str) -> Response {
    error(StatusCode::BAD_REQUEST, msg)
}
/// Node `{ ...a, ...b }` for two objects.
fn spread(a: Value, b: Value) -> Value {
    let mut o = a.as_object().cloned().unwrap_or_default();
    if let Value::Object(x) = b {
        for (k, v) in x {
            o.insert(k, v);
        }
    }
    Value::Object(o)
}
fn text(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js_str(v)
    }
}
/// Node `allowedOrigin`: no Origin → only GET; else our own address or the request's own origin.
fn allowed_origin(api: &Api, headers: &HeaderMap, method: &str) -> bool {
    let Some(o) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) else {
        return method == "GET";
    };
    let app = view::origin_of(&api.app_url);
    let host = headers
        .get("x-forwarded-host")
        .or_else(|| headers.get(header::HOST))
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let proto = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("http");
    o == app || (!host.is_empty() && o == format!("{proto}://{host}"))
}
async fn found_of(c: &Comp, co: &str, d: &str) -> Result<Value, sqlx::Error> {
    Ok(sqlx::query_scalar::<_, Option<Value>>(
        "select ads_found from competitor_watch where company_id = $1 and domain = $2",
    )
    .bind(co)
    .bind(d)
    .fetch_optional(&c.db)
    .await?
    .flatten()
    .unwrap_or_else(|| json!({})))
}

// ---- /api/competitors/one -------------------------------------------------------------------------------------------

pub async fn one(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = signed_in!(api, headers, None);
    let d = host_of(q.get("domain").map_or("", String::as_str));
    if d.is_empty() {
        return bad("Pick a competitor");
    }
    match one_view(&api.comp, &m.company_id, &d).await {
        Ok(v) => ok(v),
        Err(e) => {
            eprintln!("competitor one {e}");
            error(
                StatusCode::SERVICE_UNAVAILABLE,
                "Couldn't load this competitor. Try again.",
            )
        }
    }
}

async fn one_view(c: &Comp, co: &str, d: &str) -> Result<Value, sqlx::Error> {
    let doc = c.search_doc(co).await?.unwrap_or_else(|| json!({}));
    let mine = host_of(&text(&doc["context"]["site"])) == d;
    let entry = doc["competitors"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|x| host_of(&text(&x["domain"])) == d)
        .cloned();
    let row = view::watch_row(c, co, d).await?;
    let snaps: Vec<Value> = sqlx::query_scalar(
        "select json_build_object('period', period, 'market', market, 'metrics', metrics, 'keywords', keywords, 'pages', pages, 'at', to_char(at, 'YYYY-MM-DD')) from competitor_snapshots where company_id = $1 and domain = $2 order by period desc limit 2",
    )
    .bind(co)
    .bind(d)
    .fetch_all(&c.db)
    .await?;
    let li: Option<Value> = sqlx::query_scalar(
        "select json_build_object('page_url', page_url, 'metrics', metrics, 'posts', posts) from linkedin_snapshots where company_id = $1 and domain = $2 order by period desc limit 1",
    )
    .bind(co)
    .bind(d)
    .fetch_optional(&c.db)
    .await?;
    let ads: Vec<Value> = sqlx::query_scalar(
        "select json_build_object('platform', platform, 'headline', headline, 'body', body, 'picture', picture, 'url', url, 'format', format, 'running', running, 'first_seen', to_char(first_seen, 'YYYY-MM-DD'), 'last_seen', to_char(last_seen, 'YYYY-MM-DD'))
         from competitor_ads where company_id = $1 and domain = $2 order by running desc, first_seen desc limit 150",
    )
    .bind(co)
    .bind(d)
    .fetch_all(&c.db)
    .await?;
    // Blank ads (no words, no picture) and unfilled templates ({{product.name}}) aren't shown.
    static TEMPLATE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\{\{[^}]*\}\}").expect("re"));
    let ads: Vec<Value> = ads
        .into_iter()
        .filter(|a| {
            let t = |k: &str| a[k].as_str().unwrap_or("").to_owned();
            (truthy(&a["headline"]) || truthy(&a["body"]) || truthy(&a["picture"]))
                && !TEMPLATE.is_match(&format!("{} {}", t("headline"), t("body")))
        })
        .take(60)
        .collect();
    // One count source for the Ads tile, tabs and Ad research: the ads still seen running, by channel.
    let counts: Vec<(String, i32)> = sqlx::query_as(
        "select platform, (count(*) filter (where running))::int from competitor_ads where company_id = $1 and domain = $2 group by platform",
    )
    .bind(co)
    .bind(d)
    .fetch_all(&c.db)
    .await?;
    let ad_counts: serde_json::Map<String, Value> =
        counts.into_iter().map(|(p, n)| (p, json!(n))).collect();
    let changes: Vec<Value> = sqlx::query_scalar(
        "select json_build_object('kind', kind, 'text', text, 'before', before, 'after', after, 'url', url, 'at', to_char(at at time zone 'utc', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"')) from competitor_changes where company_id = $1 and domain = $2 order by at desc limit 50",
    )
    .bind(co)
    .bind(d)
    .fetch_all(&c.db)
    .await?;
    let paused = entry.as_ref().is_some_and(|e| e["on"] == false);
    let comp = if mine {
        Value::Null
    } else {
        let show = view::show_for(c, co, d, row.as_ref()).await?;
        spread(json!({ "domain": d, "paused": paused }), show)
    };
    let or_null = |v: &Value| if v.is_null() { Value::Null } else { v.clone() };
    let google = snaps.first().map(|now| {
        let mut ks: Vec<Value> = now["keywords"].as_array().into_iter().flatten().filter(|k| !truthy(&k["brand"])).cloned().collect();
        ks.sort_by(|a, b| b["t"].as_f64().unwrap_or(0.0).total_cmp(&a["t"].as_f64().unwrap_or(0.0)));
        ks.truncate(100);
        json!({ "period": now["period"], "market": now["market"], "at": now["at"], "metrics": now["metrics"], "prev": snaps.get(1).map_or(Value::Null, |p| or_null(&p["metrics"])),
            "pages": if now["pages"].is_null() { json!([]) } else { now["pages"].clone() }, "keywords": ks })
    });
    let linkedin = li.map(|l| {
        let posts: Vec<Value> = l["posts"].as_array().into_iter().flatten().take(12).cloned().collect();
        json!({ "url": l["page_url"], "followers": or_null(&l["metrics"]["followers"]), "perWeek": or_null(&l["metrics"]["perWeek"]), "avgEng": or_null(&l["metrics"]["avgEng"]), "posts": posts })
    });
    Ok(
        json!({ "domain": d, "mine": mine, "onList": entry.is_some(), "paused": paused, "comp": comp, "google": google, "linkedin": linkedin, "ads": ads, "adCounts": ad_counts, "changes": changes }),
    )
}

// ---- /api/competitors/track -----------------------------------------------------------------------------------------

const SCHEDULE_KEYS: [&str; 7] = [
    "competitors.watch_daily",
    "search.competitor_refresh",
    "competitors.ads_linkedin",
    "competitors.ads_google",
    "competitors.ads_meta",
    "competitors.people_posts",
    "search.triggered",
];

pub async fn track_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = signed_in!(api, headers, None);
    match track_view(&api.comp, &m.company_id).await {
        Ok(v) => ok(v),
        Err(e) => {
            eprintln!("competitor track {e}");
            error(
                StatusCode::SERVICE_UNAVAILABLE,
                "Couldn't load tracking. Try again.",
            )
        }
    }
}

async fn track_view(c: &Comp, co: &str) -> Result<Value, String> {
    let e = |e: sqlx::Error| e.to_string();
    let doc = c
        .search_doc(co)
        .await
        .map_err(e)?
        .unwrap_or_else(|| json!({}));
    // Tracking covers the watched ones; names and the count come from the one list every screen reads (Settings said "10 of 10" and "Surferseo" while Search and Library said 37 and "Surfer").
    let all = gtm_areas::b::search::competitor_list(&c.db, co).await;
    let name_of = |d: &str| {
        all.iter()
            .find(|x| js_str(&x["domain"]) == d)
            .map(|x| js_str(&x["name"]))
            .unwrap_or_default()
    };
    let list: Vec<(String, bool, String)> = doc["competitors"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| truthy(&x["domain"]) && (x["on"] != false || truthy(&x["mine"])))
        .map(|x| {
            let d = host_of(&js_str(&x["domain"]));
            let n = name_of(&d);
            (d, x["on"] == false, n)
        })
        .collect();
    let rows: Vec<Value> = sqlx::query_scalar(&format!(
        "select {} from competitor_watch w where company_id = $1",
        view::row_json("w")
    ))
    .bind(co)
    .fetch_all(&c.db)
    .await
    .map_err(e)?;
    let mut competitors = vec![];
    for (d, paused, name) in &list {
        let row = rows.iter().find(|r| r["domain"] == d.as_str());
        let show = view::show_for(c, co, d, row).await.map_err(e)?;
        let mut one = spread(json!({ "domain": d, "paused": paused }), show);
        if !truthy(&one["name"]) && !name.is_empty() {
            one["name"] = json!(name);
        }
        competitors.push(one);
    }
    let usd = |k: &'static str| async move {
        sched::estimate_for(&c.db, c.credits, k, 1.0)
            .await
            .map(|x| x.0)
    };
    let num = ads::num;
    let per_check = json!({
        "people": num(usd("competitors.people_posts").await?),
        "search": num(usd("search.competitor_research").await? + usd("search.competitor_structure").await?),
        "linkedin": num(usd("social.competitor_research").await?),
        "changes": num(usd("competitors.watch_daily").await?),
        "li_ads": num(usd("competitors.ads_linkedin").await?),
        "g_ads": num(usd("competitors.ads_google").await?),
        "meta_ads": num(usd("competitors.ads_meta").await?),
        "tt_ads": num(usd("competitors.ads_tiktok").await?),
    });
    let tz = sched::ensure_all(&c.db, co).await.map_err(e)?;
    // Shown before one more is added (`addCompetitor` sends it back as what the person agreed to).
    let (month_now, month_next) = gtm_areas::schedules::cards::competitor_month(&c.db, co)
        .await
        .map_err(e)?;
    let mut schedules = Map::new();
    for k in SCHEDULE_KEYS {
        let card = sched::card(&c.db, co, k, &tz).await.map_err(e)?;
        schedules.insert(
            k.into(),
            card.map_or(Value::Null, |x| {
                json!({ "key": x["key"], "on": x["enabled"], "locked": x["locked"], "cadence": x["cadence"], "describe": x["describe"], "nextAt": x["nextAt"], "maxPerMonth": x["maxPerMonth"] })
            }),
        );
    }
    let tz_raw: Option<Option<String>> =
        sqlx::query_scalar("select tz from workspaces where id::text = $1")
            .bind(co)
            .fetch_optional(&c.db)
            .await
            .map_err(e)?;
    let site = &doc["context"]["site"];
    Ok(
        json!({ "competitors": competitors, "total": all.len().max(competitors.len()), "perCheck": per_check, "addMonth": { "now": num(month_now), "next": num(month_next) }, "schedules": schedules, "tz": tz_raw.flatten(), "site": if site.is_null() { Value::Null } else { site.clone() } }),
    )
}

pub async fn track_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed_in!(api, headers, Some(("search", Access::Edit)));
    let b = body_json(&body);
    match track_change(&api.comp, &m, &b).await {
        Ok(r) => r,
        Err(e) => bad(&super::public::public_message(
            &e,
            "That didn't work. Try again.",
        )),
    }
}

async fn row_show(c: &Comp, co: &str, d: &str) -> Result<Value, String> {
    let row = view::watch_row(c, co, d).await.map_err(|e| e.to_string())?;
    view::show_for(c, co, d, row.as_ref())
        .await
        .map_err(|e| e.to_string())
}

async fn identify(c: &Comp, m: &Member, b: &Value) -> Result<Response, String> {
    let e = |e: sqlx::Error| e.to_string();
    let co = m.company_id.as_str();
    let email = m.user.email.as_str();
    let d = host_of(&text(&b["identify"]));
    if !view::looks_like_site(&d) {
        return Ok(bad("That doesn't look like a website"));
    }
    sqlx::query("insert into competitor_watch (company_id, domain, alerts, track_search, track_linkedin) values ($1, $2, true, true, true) on conflict do nothing")
        .bind(co)
        .bind(&d)
        .execute(&c.db)
        .await
        .map_err(e)?;
    let step = if b["step"].is_null() {
        "all".to_owned()
    } else {
        js_str(&b["step"])
    };
    let f0 = found_of(c, co, &d).await.map_err(e)?;
    let stem = d.split('.').next().unwrap_or("").to_owned();
    let home_step = step == "home" || step == "all";
    if home_step {
        let home = ads::find_social_links(c, &d, co).await;
        let mut page = home["linkedin"].as_str().map(str::to_owned);
        if page.is_none() {
            page =
                gtm_areas::competitors::linkedin::find_linkedin_page(c, co, &d, email, true).await;
        }
        let how_li = if home["linkedin"].is_string() {
            home["how"]["linkedin"].as_str().map(str::to_owned)
        } else if page.is_some() {
            Some("their company record".into())
        } else {
            None
        };
        let name = home["name"].as_str().map_or(stem.clone(), str::to_owned);
        sqlx::query(
            "update competitor_watch set ads_found = coalesce(ads_found, '{}'::jsonb) || jsonb_build_object('page', jsonb_build_object('url', $3::text, 'how', $6::text), 'facebook', jsonb_build_object('url', $4::text, 'how', $7::text), 'brand', $5::text) where company_id = $1 and domain = $2",
        )
        .bind(co)
        .bind(&d)
        .bind(&page)
        .bind(home["facebook"].as_str())
        .bind(&name)
        .bind(how_li)
        .bind(home["how"]["facebook"].as_str())
        .execute(&c.db)
        .await
        .map_err(e)?;
    }
    let f = if home_step {
        found_of(c, co, &d).await.map_err(e)?
    } else {
        f0
    };
    let brand = if f["brand"].is_null() {
        json!(stem)
    } else {
        f["brand"].clone()
    };
    let page = f["page"]["url"].as_str().map(str::to_owned);
    let fb_slug = f["facebook"]["url"]
        .as_str()
        .and_then(|u| u.split('/').rfind(|x| !x.is_empty()).map(str::to_owned));
    let mut by = Map::new();
    by.insert(
        "linkedin".into(),
        match &page {
            Some(p) if view::numeric_company(p) => {
                json!({ "id": p.rsplit('/').next().unwrap_or("") })
            }
            _ => json!({ "name": brand }),
        },
    );
    by.insert(
        "meta".into(),
        json!({ "name": fb_slug.map_or(brand.clone(), |x| json!(x)) }),
    );
    let looks: Vec<&str> = if step == "all" {
        vec!["linkedin", "google", "meta"]
    } else {
        ["linkedin", "google", "meta"]
            .into_iter()
            .filter(|p| *p == step)
            .collect()
    };
    if !looks.is_empty()
        && let Err(err) = ads::look_for_ads(c, co, &d, email, Some(&looks), true, &by).await
    {
        eprintln!("identify ads {err}");
    }
    if (step == "people" || step == "all")
        && let Err(err) = people::find_people(c, co, &d).await
    {
        eprintln!("identify people {err}");
    }
    let show = row_show(c, co, &d).await?;
    Ok(ok(spread(json!({ "domain": d, "paused": false }), show)))
}

async fn apply_preset(c: &Comp, m: &Member, b: &Value) -> Result<Response, String> {
    let e = |e: sqlx::Error| e.to_string();
    let co = m.company_id.as_str();
    let email = m.user.email.as_str();
    let key = js_str(&b["preset"]);
    if key == "off" {
        for k in SCHEDULE_KEYS {
            let _ = sched::update(
                &c.db,
                co,
                k,
                sched::Patch {
                    enabled: Some(false),
                    ..Default::default()
                },
                email,
            )
            .await;
        }
        return Ok(ok(json!({ "ok": true })));
    }
    let Some(p) = view::preset(&key) else {
        return Ok(bad("Pick Light, Standard or Full"));
    };
    let named: Vec<String> = b["domains"]
        .as_array()
        .filter(|a| !a.is_empty())
        .map(|a| a.iter().map(|x| host_of(&text(x))).collect())
        .unwrap_or_default();
    let domains = if named.is_empty() {
        let doc = c
            .search_doc(co)
            .await
            .map_err(e)?
            .unwrap_or_else(|| json!({}));
        gtm_areas::competitors::net::competitors_on(&doc)
    } else {
        named.clone()
    };
    let people_on = p
        .every
        .iter()
        .any(|(k, v)| *k == "competitors.people_posts" && v.is_some());
    for d in &domains {
        sqlx::query("insert into competitor_watch (company_id, domain) values ($1, $2) on conflict do nothing").bind(co).bind(d).execute(&c.db).await.map_err(e)?;
        let found = found_of(c, co, d).await.map_err(e)?;
        let ad = |k: &str| {
            p.ads
                && found[view::platform_of(k).unwrap_or("")]["n"]
                    .as_f64()
                    .unwrap_or(0.0)
                    > 0.0
        };
        sqlx::query(
            "update competitor_watch set alerts = true, track_search = true, track_linkedin = true, track_li_ads = $3, track_g_ads = $4, track_meta_ads = $5, track_people = $6, track_tiktok_ads = $7, updated_at = now() where company_id = $1 and domain = $2",
        )
        .bind(co)
        .bind(d)
        .bind(ad("li_ads"))
        .bind(ad("g_ads"))
        .bind(ad("meta_ads"))
        .bind(people_on)
        .bind(ad("tt_ads"))
        .execute(&c.db)
        .await
        .map_err(e)?;
    }
    if named.is_empty() {
        let tz = b["tz"].as_str().map(str::to_owned);
        for (k, every) in p.every {
            let patch = match every {
                Some(ev) => sched::Patch {
                    enabled: Some(true),
                    cadence: Some(json!({ "every": ev })),
                    tz: tz.clone(),
                },
                None => sched::Patch {
                    enabled: Some(false),
                    ..Default::default()
                },
            };
            if let Err(err) = sched::update(&c.db, co, k, patch, email).await {
                eprintln!("preset {k} {err}");
            }
        }
        let _ = sched::update(
            &c.db,
            co,
            "search.triggered",
            sched::Patch {
                enabled: Some(p.triggered),
                ..Default::default()
            },
            email,
        )
        .await;
    }
    Ok(ok(json!({ "ok": true })))
}

async fn track_change(c: &Comp, m: &Member, b: &Value) -> Result<Response, String> {
    let e = |e: sqlx::Error| e.to_string();
    let co = m.company_id.as_str();
    let email = m.user.email.as_str();
    if truthy(&b["identify"]) {
        return identify(c, m, b).await;
    }
    if truthy(&b["preset"]) {
        return apply_preset(c, m, b).await;
    }
    let d = host_of(&text(&b["domain"]));
    if d.is_empty() {
        return Ok(bad("Pick a competitor"));
    }
    if truthy(&b["source"]) {
        let kind = js_str(&b["source"]);
        if !["linkedin", "google", "meta"].contains(&kind.as_str()) {
            return Ok(bad("Pick a platform"));
        }
        let link = text(&b["link"]).trim().to_owned();
        sqlx::query("insert into competitor_watch (company_id, domain) values ($1, $2) on conflict do nothing").bind(co).bind(&d).execute(&c.db).await.map_err(e)?;
        if link.is_empty() {
            sqlx::query("update competitor_watch set sources = coalesce(sources, '{}'::jsonb) - $3::text where company_id = $1 and domain = $2")
                .bind(co)
                .bind(&d)
                .bind(&kind)
                .execute(&c.db)
                .await
                .map_err(e)?;
            return Ok(ok(json!({ "ok": true })));
        }
        let Some(src) = ads::source_from_link(&kind, &link) else {
            return Ok(bad(match kind.as_str() {
                "linkedin" => {
                    "Paste their LinkedIn company page or LinkedIn Ad Library link, like linkedin.com/company/asana"
                }
                "google" => {
                    "Paste a link from adstransparency.google.com: their advertiser page, or a search by their website"
                }
                _ => "Paste their Facebook Page, or its Ad Library link",
            }));
        };
        sqlx::query("update competitor_watch set sources = coalesce(sources, '{}'::jsonb) || jsonb_build_object($3::text, $4::jsonb) where company_id = $1 and domain = $2")
            .bind(co)
            .bind(&d)
            .bind(&kind)
            .bind(&src)
            .execute(&c.db)
            .await
            .map_err(e)?;
        if b["lookAgain"] != false {
            let _ = ads::look_for_ads(c, co, &d, email, Some(&[kind.as_str()]), false, &Map::new())
                .await;
        }
        let show = row_show(c, co, &d).await?;
        return Ok(ok(spread(json!({ "ok": true, "domain": d }), show)));
    }
    if b.get("person").is_some() || truthy(&b["addPerson"]) {
        let before: Option<Option<Value>> = sqlx::query_scalar(
            "select people from competitor_watch where company_id = $1 and domain = $2",
        )
        .bind(co)
        .bind(&d)
        .fetch_optional(&c.db)
        .await
        .map_err(e)?;
        let mut list: Vec<Value> = before
            .flatten()
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default();
        if truthy(&b["addPerson"]) {
            let Some(u) = people::profile_url(&js_str(&b["addPerson"])) else {
                return Ok(bad(
                    "Paste their LinkedIn profile, like linkedin.com/in/jane-doe",
                ));
            };
            if !list.iter().any(|p| p["url"] == u.as_str()) {
                let given = text(&b["name"]).trim().to_owned();
                let name = if given.is_empty() {
                    people::name_from_slug(u.split("/in/").nth(1).unwrap_or(""))
                } else {
                    given
                };
                list.push(
                    json!({ "url": u, "name": name, "title": null, "on": true, "source": "you" }),
                );
            }
        } else {
            let who = js_str(&b["person"]);
            for p in &mut list {
                if js_str(&p["url"]) == who {
                    p["on"] = json!(truthy(&b["on"]));
                }
            }
        }
        sqlx::query("insert into competitor_watch (company_id, domain) values ($1, $2) on conflict do nothing").bind(co).bind(&d).execute(&c.db).await.map_err(e)?;
        let any_on = list.iter().any(|p| truthy(&p["on"]));
        sqlx::query("update competitor_watch set people = $3, track_people = track_people or $4 where company_id = $1 and domain = $2")
            .bind(co)
            .bind(&d)
            .bind(json!(list))
            .bind(any_on)
            .execute(&c.db)
            .await
            .map_err(e)?;
        let show = row_show(c, co, &d).await?;
        return Ok(ok(spread(json!({ "ok": true, "domain": d }), show)));
    }
    let k = text(&b["kind"]);
    let Some(col) = view::col(&k) else {
        return Ok(bad("Pick what to track"));
    };
    sqlx::query("insert into competitor_watch (company_id, domain, alerts, track_search, track_linkedin) values ($1, $2, true, true, true) on conflict do nothing")
        .bind(co)
        .bind(&d)
        .execute(&c.db)
        .await
        .map_err(e)?;
    sqlx::query(&format!("update competitor_watch set {col} = $3, updated_at = now() where company_id = $1 and domain = $2"))
        .bind(co)
        .bind(&d)
        .bind(truthy(&b["on"]))
        .execute(&c.db)
        .await
        .map_err(e)?;
    Ok(ok(json!({ "ok": true })))
}

// ---- /api/competitors/watch -----------------------------------------------------------------------------------------

pub async fn watch_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = signed_in!(api, headers, None);
    match watch_view(&api.comp, &m.company_id).await {
        Ok(v) => ok(v),
        Err(e) => {
            eprintln!("competitor watch {e}");
            error(
                StatusCode::SERVICE_UNAVAILABLE,
                "Couldn't load changes. Try again.",
            )
        }
    }
}

async fn watch_view(c: &Comp, co: &str) -> Result<Value, String> {
    let e = |e: sqlx::Error| e.to_string();
    let iso = |col: &str| {
        format!("to_char({col} at time zone 'utc', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"')")
    };
    let watch: Vec<Value> = sqlx::query_scalar(&format!(
        "select json_build_object('domain', domain, 'alerts', alerts, 'checkedAt', {}, 'note', last_note, 'status', last_status, 'pricingUrl', pricing_url) from competitor_watch where company_id = $1 order by domain",
        iso("checked_at")
    ))
    .bind(co)
    .fetch_all(&c.db)
    .await
    .map_err(e)?;
    let rows: Vec<Value> = sqlx::query_scalar(&format!(
        "select json_build_object('id', id::text, 'domain', domain, 'kind', kind, 'text', text, 'before', before, 'after', after, 'url', url, 'at', {}, 'seen', seen_at is not null)
         from competitor_changes where company_id = $1 and at > now() - interval '90 days' order by at desc, id desc limit 400",
        iso("at")
    ))
    .bind(co)
    .fetch_all(&c.db)
    .await
    .map_err(e)?;
    let changes: Vec<Value> = rows
        .into_iter()
        .map(|mut x| {
            let idea = if x["kind"] == "page" && truthy(&x["url"]) {
                view::path_of(x["url"].as_str().unwrap_or(""))
                    .and_then(|p| diff::idea_of(&p))
                    .map_or(Value::Null, |i| json!(i))
            } else {
                Value::Null
            };
            x["idea"] = idea;
            x
        })
        .collect();
    let tz = sched::ensure_all(&c.db, co).await.map_err(e)?;
    let card = sched::card(&c.db, co, watch::SCHEDULE_KEY, &tz)
        .await
        .map_err(e)?;
    let per = watch::per_check_credits(c).await?;
    let schedule = card.map_or(Value::Null, |x| {
        let w = if x["cadence"]["weekday"].is_null() { json!(1) } else { x["cadence"]["weekday"].clone() };
        json!({ "on": x["enabled"], "nextAt": x["nextAt"], "every": x["cadence"]["every"], "weekday": w, "time": x["cadence"]["time"], "locked": x["locked"], "ever": !x["lastAt"].is_null() || x["enabled"] == true })
    });
    Ok(
        json!({ "watch": watch, "changes": changes, "perCheck": ads::num(per), "perMonth": ads::num(per * 30.0), "schedule": schedule }),
    )
}

pub async fn watch_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed_in!(api, headers, Some(("search", Access::Edit)));
    let b = body_json(&body);
    match watch_change(&api, &m, &b).await {
        Ok(r) => r,
        Err(e) => bad(&super::public::public_message(
            &e,
            "That didn't work. Try again.",
        )),
    }
}

async fn watch_change(api: &Api, m: &Member, b: &Value) -> Result<Response, String> {
    let c = &api.comp;
    let co = m.company_id.as_str();
    let email = m.user.email.as_str();
    if truthy(&b["seen"]) {
        sqlx::query("update competitor_changes set seen_at = now() where company_id = $1 and seen_at is null").bind(co).execute(&c.db).await.map_err(|e| e.to_string())?;
        return Ok(ok(json!({ "ok": true })));
    }
    let tz = b["tz"].as_str().map(str::to_owned);
    if let Some(every) = b["every"]
        .as_str()
        .filter(|x| ["night", "2xweek", "week", "2weeks"].contains(x))
    {
        sched::update(
            &c.db,
            co,
            watch::SCHEDULE_KEY,
            sched::Patch {
                cadence: Some(json!({ "every": every })),
                tz: tz.clone(),
                ..Default::default()
            },
            email,
        )
        .await?;
    }
    if b.get("domain").is_none() {
        return Ok(ok(json!({ "ok": true })));
    }
    let on = truthy(&b["alerts"]);
    let mut schedule_on = watch::set_alerts(c, co, &text(&b["domain"]), on).await?;
    if on && truthy(&b["start"]) && !schedule_on {
        let t = sched::ensure_all(&c.db, co)
            .await
            .map_err(|e| e.to_string())?;
        let card = sched::card(&c.db, co, watch::SCHEDULE_KEY, &t)
            .await
            .map_err(|e| e.to_string())?;
        if card.is_some_and(|x| x["locked"] != true) {
            sched::update(
                &c.db,
                co,
                watch::SCHEDULE_KEY,
                sched::Patch {
                    enabled: Some(true),
                    tz,
                    ..Default::default()
                },
                email,
            )
            .await?;
            schedule_on = true;
        }
    }
    if on && schedule_on {
        let job = gtm_jobs::NewJob::new(
            "schedule_run",
            json!({ "companyId": co, "key": watch::SCHEDULE_KEY, "userId": email }),
        )
        .key(format!("schedule:{co}:{}", watch::SCHEDULE_KEY))
        .max_attempts(1);
        gtm_jobs::route::enqueue(&api.db, job, false)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(ok(json!({ "ok": true, "scheduleOn": schedule_on })))
}

// ---- /api/competitors/structure -------------------------------------------------------------------------------------

pub async fn structure_get(State(api): State<Api>, headers: HeaderMap) -> Response {
    let m = signed_in!(api, headers, Some(("search", Access::View)));
    let r: Result<Value, String> = async {
        let s = structure::structures(&api.comp, &m.company_id).await?;
        let reserved: bool = sqlx::query_scalar("select exists (select 1 from ledger where company_id::text = $1 and action_key = $2 and status = 'reserved')")
            .bind(&m.company_id)
            .bind(structure::ACTION)
            .fetch_one(&api.db)
            .await
            .map_err(|e| e.to_string())?;
        let sites = s["sites"].as_array().cloned().unwrap_or_default();
        let running = reserved || sites.iter().any(|x| x["takeawayStatus"] == "writing");
        let strip = |mut x: Value| {
            if let Some(o) = x.as_object_mut() {
                o.remove("slugs");
            }
            x
        };
        let mine = if truthy(&s["mine"]) { strip(s["mine"].clone()) } else { Value::Null };
        Ok(json!({ "period": s["period"], "running": running, "mine": mine, "sites": sites.into_iter().map(strip).collect::<Vec<_>>() }))
    }
    .await;
    match r {
        Ok(v) => ok(v),
        Err(e) => {
            eprintln!("structure {e}");
            error(
                StatusCode::SERVICE_UNAVAILABLE,
                "Couldn't load site structure. Try again.",
            )
        }
    }
}

pub async fn structure_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = signed_in!(api, headers, Some(("search", Access::Edit)));
    let b = body_json(&body);
    let domain = b["domain"]
        .as_str()
        .map(|d| gtm_areas::site::read::slice16(d, 200));
    let takeaways = truthy(&b["takeaways"]) && domain.is_some();
    let job = gtm_jobs::NewJob::new("competitor_structure", json!({ "companyId": m.company_id, "userId": m.user.email, "domain": domain, "takeaways": takeaways }))
        .key(format!("structure:{}:{}", m.company_id, domain.as_deref().unwrap_or("all")))
        .max_attempts(1);
    match gtm_jobs::route::enqueue(&api.db, job, false).await {
        Ok(_) => ok(json!({ "queued": true })),
        Err(e) => {
            eprintln!("structure start {e}");
            error(
                StatusCode::SERVICE_UNAVAILABLE,
                "Couldn't start that. Try again.",
            )
        }
    }
}

// ---- /api/competitors/research --------------------------------------------------------------------------------------

pub async fn research_get(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let m = signed_in!(api, headers, Some(("search", Access::View)));
    let co = m.company_id.as_str();
    let p = |k: &str| q.get(k).filter(|v| !v.is_empty()).cloned();
    let c = &api.comp;
    let r = match q.get("view").map_or("glance", String::as_str) {
        "ads" => {
            let f = research::AdFilter {
                platform: p("platform"),
                domain: p("domain"),
                running: match q.get("running").map(String::as_str) {
                    Some("1") => Some(true),
                    Some("0") => Some(false),
                    _ => None,
                },
                angle: p("angle"),
                offer: p("offer"),
                newest: q.get("sort").map(String::as_str) == Some("newest"),
            };
            research::ad_list(c, co, &f).await
        }
        "messages" => research::messages(c, co).await,
        "search" => research::search_ads(c, co).await,
        "pages" => landing::landing_view(c, co).await,
        _ => research::glance(c, co).await,
    };
    match r {
        Ok(v) => ok(v),
        Err(e) => {
            eprintln!("research {e}");
            error(
                StatusCode::SERVICE_UNAVAILABLE,
                "Couldn't load the research",
            )
        }
    }
}

pub async fn research_post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    if !allowed_origin(&api, &headers, "POST") {
        return error(StatusCode::FORBIDDEN, "Not allowed from here");
    }
    let m = signed_in!(api, headers, Some(("search", Access::Edit)));
    let b = body_json(&body);
    let c = &api.comp;
    let co = m.company_id.as_str();
    let uid = m.user.id.as_str();
    let r: Result<Value, String> = match b["action"].as_str() {
        Some("read_paid") => research::read_paid(c, co, uid, b["country"].as_str()).await,
        Some("read_ads") => match research::domains_of(c, co).await {
            Ok((domains, _, _)) => market::read_new(c, co, &domains, Some(uid), 60).await,
            Err(e) => Err(e.to_string()),
        },
        Some("shoot_pages") => {
            let urls = b["urls"]
                .as_array()
                .map(|a| a.iter().take(30).map(js_str).collect());
            landing::shoot_due(
                c,
                co,
                uid,
                &landing::ShootOpts {
                    urls,
                    limit: 30,
                    ..Default::default()
                },
            )
            .await
        }
        _ => return bad("Unknown request"),
    };
    match r {
        Ok(v) => ok(v),
        Err(e) => bad(&super::public::public_message(&e, "Couldn't do that")),
    }
}

// ---- /api/competitors/research/shot ---------------------------------------------------------------------------------

pub async fn shot(State(api): State<Api>, headers: HeaderMap, Query(q): Q) -> Response {
    let _m = signed_in!(api, headers, None);
    let k = q.get("k").map_or("", String::as_str);
    let not_found = || error(StatusCode::NOT_FOUND, "Not found");
    if !gtm_files::safe_key(k) || !k.starts_with("market-landing/") {
        return not_found();
    }
    if let Some(u) = api.comp.files.signed_url(k) {
        return (
            StatusCode::FOUND,
            [
                (header::LOCATION, u),
                (header::CACHE_CONTROL, "private, max-age=3000".to_owned()),
            ],
        )
            .into_response();
    }
    let Some(bytes) = api.comp.files.read_local(k).await else {
        return not_found();
    };
    let kind = match k.rsplit('.').next() {
        Some("jpg") => "image/jpeg",
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        _ => "application/octet-stream",
    };
    (
        [
            (header::CONTENT_TYPE, kind),
            (
                header::CACHE_CONTROL,
                "private, max-age=31536000, immutable",
            ),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        bytes,
    )
        .into_response()
}
