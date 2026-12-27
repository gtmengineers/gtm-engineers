//! What ABM › Connections › Signals for plays needs (Node `pipeline/abm-flow/signal-plays.ts` `view`, `connectG2`,
//! `disconnectG2`, `addEvent`, `removeEvent`): the LinkedIn pages watched, whether the customer's own G2 key is in, the
//! events and what each reader last did. The readers themselves run with the flow (`abm_flow/signals.rs`).
//! The G2 key is kept in `client_secrets`, sealed at rest (the app's `client-secrets.ts`); a key saved in plain text
//! before still reads, and is sealed the first time it is read.
use super::ctx::Ctx;
use crate::abm_flow::store;
use crate::toolkit::js;
use serde_json::{Value, json};

pub const G2_KEY: &str = "G2_API_KEY";

/// The LinkedIn pages watched: the customer's own and each tracked competitor's (up to 12).
pub async fn watched_pages(db: &sqlx::PgPool, company: &str) -> Vec<Value> {
    let doc: Value = sqlx::query_scalar(
        "select doc from company_state where company_id = $1 and key = 'search'",
    )
    .bind(company)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .unwrap_or(Value::Null);
    let own_v = &doc["context"]["linkedinPage"];
    let own = if own_v.is_null() {
        String::new()
    } else {
        js::trim(&js::string(own_v)).to_owned()
    };
    let comps: Vec<(String, Option<String>)> = sqlx::query_as("select w.domain, coalesce(w.sources->'linkedin'->>'url', w.ads_found->'page'->>'url', (select page_url from linkedin_snapshots s where s.company_id = w.company_id and s.domain = w.domain order by period desc limit 1))
        from competitor_watch w where w.company_id = $1 and coalesce(w.track_linkedin, true)")
        .bind(company).fetch_all(db).await.unwrap_or_default();
    let mut out = vec![];
    if !own.is_empty() {
        out.push(json!({ "url": own, "whose": "you" }));
    }
    for (d, u) in comps {
        if let Some(u) = u.filter(|u| !u.is_empty()) {
            out.push(json!({ "url": u, "whose": d }));
        }
    }
    out.truncate(12);
    out
}

async fn secret(c: &Ctx, company: &str) -> Option<String> {
    gtm_connections::keys::secrets::get(&c.db, company, G2_KEY)
        .await
        .ok()
        .flatten()
}

/// Which signal plays are on: a play whose Start block (published graph) is started by these triggers.
pub fn plays_on(doc: &Value) -> Vec<String> {
    let mut on = vec![];
    for p in doc["plays"].as_array().into_iter().flatten() {
        if !js::truthy(&p["on"]) {
            continue;
        }
        for n in p["graph"]["nodes"].as_array().into_iter().flatten() {
            for k in n["start"]["signals"].as_array().into_iter().flatten() {
                let k = js::string(k);
                if !on.contains(&k) {
                    on.push(k);
                }
            }
        }
    }
    on
}

pub async fn view(c: &Ctx, company: &str) -> Result<Value, String> {
    let (doc, _) = store::load(&c.db, company).await.map_err(|e| e.message())?;
    let on = plays_on(&doc);
    let has = |k: &str| on.iter().any(|x| x == k);
    Ok(json!({
        "pages": watched_pages(&c.db, company).await, "g2": secret(c, company).await.is_some(),
        "events": if doc["events"].is_null() { json!([]) } else { doc["events"].clone() },
        "runs": if doc["signalRuns"].is_null() { json!({}) } else { doc["signalRuns"].clone() },
        "on": { "engaged_post": has("engaged_post"), "new_team": has("new_team"), "g2": has("g2"), "event": has("event") },
    }))
}

/// The customer's own G2 buyer-intent feed: one read (throws G2's refusal in plain words).
pub async fn g2_read(c: &Ctx, key: &str, since: &str) -> Result<Value, String> {
    g2_fetch(&c.http, &c.g2, key, since).await
}

/// The same read with a given client and G2 base (the flow worker's readers).
pub async fn g2_fetch(
    http: &reqwest::Client,
    base: &str,
    key: &str,
    since: &str,
) -> Result<Value, String> {
    let url = format!(
        "{}/api/v1/buyer-intent?filter[start_date]={}&page[size]=100",
        base,
        js::slice(since, 10)
    );
    let r = http
        .get(url)
        .header("authorization", format!("Token token={key}"))
        .header("accept", "application/vnd.api+json")
        .send()
        .await
        .map_err(|_| "fetch failed".to_owned())?;
    let st = r.status().as_u16();
    if st == 401 || st == 403 {
        return Err("G2 didn't accept your key".into());
    }
    if !(200..300).contains(&st) {
        return Err(format!("G2 answered {st}"));
    }
    Ok(r.json::<Value>().await.unwrap_or(json!({})))
}

/// Saves the customer's G2 key after one read with it works.
pub async fn connect_g2(c: &Ctx, company: &str, key: &str) -> Result<(), String> {
    let k = js::trim(key);
    if k.is_empty() {
        return Err("Paste your G2 API key".into());
    }
    let since =
        js::iso((chrono::Utc::now().timestamp_millis() - 86_400_000) as f64).unwrap_or_default();
    g2_read(c, k, &since).await?;
    gtm_connections::keys::secrets::put(&c.db, company, G2_KEY, Some(k))
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}
pub async fn disconnect_g2(c: &Ctx, company: &str) -> Result<(), String> {
    gtm_connections::keys::secrets::put(&c.db, company, G2_KEY, None)
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Adds an event; its list is read on the next flow run.
pub async fn add_event(c: &Ctx, company: &str, e: &Value) -> Result<Value, String> {
    static URL: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)^https?://[^\s]+\.[a-z]{2,}").expect("re")
    });
    let st = |v: &Value| {
        if v.is_null() {
            String::new()
        } else {
            js::string(v)
        }
    };
    let name = js::slice(js::trim(&st(&e["name"])), 80);
    let date = js::slice(&st(&e["date"]), 10);
    let url = js::trim(&st(&e["url"])).to_owned();
    let pasted = js::slice(&st(&e["pasted"]), 20_000);
    if name.is_empty() {
        return Err("Name the event".into());
    }
    let ok_date = date.len() == 10
        && date.bytes().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
        && js::parse_date(&date).is_some();
    if !ok_date {
        return Err("Pick the event's date".into());
    }
    if !url.is_empty() && !URL.is_match(&url) {
        return Err("Paste the exhibitor or speaker page's link".into());
    }
    if url.is_empty() && js::trim(&pasted).is_empty() {
        return Err("Paste the exhibitor page's link, or the company names".into());
    }
    let id = uuid::Uuid::new_v4().to_string();
    let mut ev = json!({ "id": format!("ev-{}", &id[..8]), "name": name, "date": date });
    if !url.is_empty() {
        ev["url"] = json!(url);
    }
    if !pasted.is_empty() {
        ev["pasted"] = json!(pasted);
    }
    ev["matched"] = json!([]);
    ev["loadAsked"] = json!(js::iso(chrono::Utc::now().timestamp_millis() as f64));
    ev["note"] = json!("Reading the list…");
    let e2 = ev.clone();
    store::mutate(&c.db, company, move |d| {
        if !d["events"].is_array() {
            d["events"] = json!([]);
        }
        if let Some(a) = d["events"].as_array_mut() {
            a.insert(0, e2.clone());
        }
    })
    .await
    .map_err(|e| e.message())?;
    Ok(ev)
}

pub async fn remove_event(c: &Ctx, company: &str, id: &str) -> Result<(), String> {
    let id = id.to_owned();
    store::mutate(&c.db, company, move |d| {
        if let Some(a) = d["events"].as_array_mut() {
            a.retain(|e| e["id"] != id.as_str());
        } else {
            d["events"] = json!([]);
        }
        let pre = format!("ev-{id}-");
        for acc in d["accounts"].as_array_mut().into_iter().flatten() {
            if let Some(s) = acc["signals"].as_array_mut() {
                s.retain(|x| {
                    !(x["tag"] == "event" && x["id"].as_str().is_some_and(|i| i.starts_with(&pre)))
                });
            } else {
                acc["signals"] = json!([]);
            }
        }
    })
    .await
    .map_err(|e| e.message())?;
    Ok(())
}
