//! What the screens show for one competitor (Node `pipeline/competitors/view.ts` + `lib/competitor-presets.ts`): what's
//! tracked, exactly what each kind reads, its people, its latest move.

use super::ads::{latest_ads, library_link};
use super::net::{Comp, js_str, truthy};
use serde_json::{Map, Value, json};

/// Each tracked kind and its switch on `competitor_watch`.
pub const COL: [(&str, &str); 8] = [
    ("search", "track_search"),
    ("changes", "alerts"),
    ("linkedin", "track_linkedin"),
    ("li_ads", "track_li_ads"),
    ("g_ads", "track_g_ads"),
    ("meta_ads", "track_meta_ads"),
    ("tt_ads", "track_tiktok_ads"),
    ("people", "track_people"),
];
pub fn col(kind: &str) -> Option<&'static str> {
    COL.iter().find(|x| x.0 == kind).map(|x| x.1)
}
pub fn platform_of(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "li_ads" => "linkedin",
        "g_ads" => "google",
        "meta_ads" => "meta",
        "tt_ads" => "tiktok",
        _ => return None,
    })
}
pub const ADS: [&str; 4] = ["li_ads", "g_ads", "meta_ads", "tt_ads"];

/// The presets: how often each schedule runs (None = off), whether ads are switched on, and whether a competitor
/// passing you triggers a re-read.
pub struct Preset {
    pub every: [(&'static str, Option<&'static str>); 7],
    pub ads: bool,
    pub triggered: bool,
}
pub fn preset(key: &str) -> Option<Preset> {
    let ads = |e: Option<&'static str>| {
        [
            ("competitors.ads_linkedin", e),
            ("competitors.ads_google", e),
            ("competitors.ads_meta", e),
            ("competitors.ads_tiktok", e),
            ("competitors.people_posts", e),
        ]
    };
    let mk = |watch: &'static str, refresh: &'static str, a: Option<&'static str>| {
        let x = ads(a);
        [
            ("competitors.watch_daily", Some(watch)),
            ("search.competitor_refresh", Some(refresh)),
            x[0],
            x[1],
            x[2],
            x[3],
            x[4],
        ]
    };
    Some(match key {
        "light" => Preset {
            every: mk("week", "month", None),
            ads: false,
            triggered: false,
        },
        "standard" => Preset {
            every: mk("week", "month", Some("week")),
            ads: true,
            triggered: false,
        },
        "full" => Preset {
            every: mk("night", "2weeks", Some("week")),
            ads: true,
            triggered: true,
        },
        _ => return None,
    })
}

/// The `competitor_watch` row as JSON (timestamps as JS ISO strings), or None.
pub async fn watch_row(
    c: &Comp,
    company: &str,
    domain: &str,
) -> Result<Option<Value>, sqlx::Error> {
    sqlx::query_scalar(&format!(
        "select {} from competitor_watch w where company_id = $1 and domain = $2",
        row_json("w")
    ))
    .bind(company)
    .bind(domain)
    .fetch_optional(&c.db)
    .await
}
/// `to_jsonb(w)` with its times as JS ISO strings.
pub fn row_json(w: &str) -> String {
    let iso = |c: &str| {
        format!("to_char({w}.{c} at time zone 'utc', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"')")
    };
    format!(
        "to_jsonb({w}) || jsonb_build_object('checked_at', {}, 'updated_at', {}, 'ads_looked_at', {})",
        iso("checked_at"),
        iso("updated_at"),
        iso("ads_looked_at")
    )
}

/// Everything the screen shows for one competitor: what's switched on, and exactly what each kind reads, with examples.
pub async fn show_for(
    c: &Comp,
    company: &str,
    domain: &str,
    r: Option<&Value>,
) -> Result<Value, sqlx::Error> {
    let nul = Value::Null;
    let rv = r.unwrap_or(&nul);
    let track: Map<String, Value> = COL
        .iter()
        .map(|(k, col)| {
            (
                (*k).to_owned(),
                json!(if r.is_some() {
                    truthy(&rv[*col])
                } else {
                    ["search", "changes", "linkedin"].contains(k)
                }),
            )
        })
        .collect();
    let people: Vec<Value> = rv["people"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| json!({ "url": p["url"], "name": p["name"], "title": if p["title"].is_null() { Value::Null } else { p["title"].clone() }, "on": truthy(&p["on"]), "source": p["source"] }))
        .collect();
    let snap: Option<(Value, Value, String)> = sqlx::query_as("select keywords, metrics, market from competitor_snapshots where company_id = $1 and domain = $2 order by period desc limit 1")
        .bind(company)
        .bind(domain)
        .fetch_optional(&c.db)
        .await?;
    let top = snap.as_ref().and_then(|s| {
        let mut ks: Vec<&Value> =
            s.0.as_array()
                .into_iter()
                .flatten()
                .filter(|k| !truthy(&k["brand"]) && truthy(&k["k"]))
                .collect();
        ks.sort_by(|a, b| {
            b["t"]
                .as_f64()
                .unwrap_or(0.0)
                .total_cmp(&a["t"].as_f64().unwrap_or(0.0))
        });
        ks.first().map(|k| (*k).clone())
    });
    let li: Option<(Option<String>, Value, Value)> = sqlx::query_as("select page_url, metrics, posts from linkedin_snapshots where company_id = $1 and domain = $2 order by period desc limit 1")
        .bind(company)
        .bind(domain)
        .fetch_optional(&c.db)
        .await?;
    let src = if truthy(&rv["sources"]) {
        rv["sources"].clone()
    } else {
        json!({})
    };
    let found = if truthy(&rv["ads_found"]) {
        rv["ads_found"].clone()
    } else {
        json!({})
    };
    let first_of = |a: &Value, b: &Value| if a.is_null() { b.clone() } else { a.clone() };
    let who = |p: &str| -> Value {
        let mut w = Map::new();
        for s in [&found[p], &src[p]] {
            if let Some(o) = s.as_object() {
                for (k, v) in o {
                    w.insert(k.clone(), v.clone());
                }
            }
        }
        let w = Value::Object(w);
        if truthy(&found[p]) || truthy(&src[p]) {
            let page = if p == "meta" {
                first_of(
                    &src["meta"]["url"],
                    &first_of(&found["meta"]["url"], &found["facebook"]["url"]),
                )
            } else {
                Value::Null
            };
            json!({ "n": found[p]["n"], "name": w["name"], "id": w["id"], "picture": found[p]["picture"], "set": truthy(&src[p]), "link": library_link(p, &w, domain), "page": page })
        } else if p == "meta" && truthy(&found["facebook"]["url"]) {
            json!({ "n": null, "name": null, "id": null, "picture": null, "set": false, "link": library_link(p, &json!({ "name": found["brand"] }), domain), "page": found["facebook"]["url"] })
        } else {
            Value::Null
        }
    };
    let latest: Option<Value> = sqlx::query_scalar(
        "select json_build_object('text', text, 'at', to_char(at at time zone 'utc', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"'), 'kind', kind) from competitor_changes where company_id = $1 and domain = $2 order by at desc limit 1",
    )
    .bind(company)
    .bind(domain)
    .fetch_optional(&c.db)
    .await?;
    let ads = if r.is_some() {
        latest_ads(c, company, domain, 1).await?
    } else {
        vec![]
    };
    // Ads we have read that still run, by channel: the one count the list, the page and Ad research share.
    let running: Vec<(String, i32)> = sqlx::query_as(
        "select platform, count(*) filter (where running)::int as n from competitor_ads where company_id = $1 and domain = $2 group by platform",
    )
    .bind(company)
    .bind(domain)
    .fetch_all(&c.db)
    .await?;
    let ads_running: serde_json::Map<String, Value> =
        running.into_iter().map(|(p, n)| (p, json!(n))).collect();
    let li_post = li.as_ref().and_then(|l| l.2.get(0)).map(|p0| {
        let t = if p0["text"].is_null() { String::new() } else { js_str(&p0["text"]) };
        json!({ "text": crate::site::read::slice16(&t, 140), "url": first_of(&p0["url"], &Value::Null) })
    });
    let (snap_kw, snap_market) = snap.as_ref().map_or((Value::Null, Value::Null), |s| {
        (first_of(&s.1["keywords"], &Value::Null), json!(s.2))
    });
    Ok(json!({
        "name": first_of(&found["brand"], &Value::Null), "latest": latest, "track": track, "people": people,
        "found": { "home": truthy(&found["brand"]) || truthy(&found["page"]) || truthy(&found["facebook"]), "people": rv["people"].is_array() },
        "lookedAt": first_of(&rv["ads_looked_at"], &Value::Null),
        "ads": ads,
        "adsRunning": ads_running,
        "show": {
            "search": { "site": format!("https://{domain}"), "keywords": snap_kw, "market": snap_market, "example": top.map(|t| json!({ "k": t["k"], "pos": t["pos"], "url": if truthy(&t["url"]) { t["url"].clone() } else { Value::Null } })) },
            "changes": { "home": format!("https://{domain}/"), "pricing": first_of(&rv["pricing_url"], &Value::Null), "headline": first_of(&rv["home"]["headline"], &Value::Null), "checkedAt": first_of(&rv["checked_at"], &Value::Null) },
            "linkedin": { "url": first_of(&src["linkedin"]["url"], &first_of(&li.as_ref().and_then(|l| l.0.clone()).map_or(Value::Null, |u| json!(u)), &found["page"]["url"])), "set": truthy(&src["linkedin"]["url"]), "followers": li.as_ref().map_or(Value::Null, |l| first_of(&l.1["followers"], &Value::Null)), "post": li_post },
            "li_ads": who("linkedin"), "g_ads": who("google"), "meta_ads": who("meta"), "tt_ads": who("tiktok"),
        },
    }))
}

/// Small checks the routes need (kept here so the server needs no extra crates).
pub fn looks_like_site(d: &str) -> bool {
    static RE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"^([a-z0-9-]+\.)+[a-z]{2,}$").expect("re"));
    RE.is_match(d)
}
/// A LinkedIn company page addressed by its number (`/company/12345`).
pub fn numeric_company(page: &str) -> bool {
    static RE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"/company/[0-9]+$").expect("re"));
    RE.is_match(page)
}
/// `new URL(u).origin`, "" when not an address.
pub fn origin_of(u: &str) -> String {
    url::Url::parse(u)
        .map(|x| x.origin().ascii_serialization())
        .unwrap_or_default()
}
/// `new URL(u).pathname`, None when not an address.
pub fn path_of(u: &str) -> Option<String> {
    url::Url::parse(u).ok().map(|x| x.path().to_owned())
}
