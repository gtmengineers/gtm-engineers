//! Cold offers and the proof library (Node `outbound/offer.ts`), set once per ICP and used by every campaign. The
//! strength check asks three questions and gives an offer score, a market score and the contacts-per-lead bracket.

use super::settings::get_settings;
use super::{Result, n, s, say, st, writer_mock};
use crate::toolkit::js;
use serde_json::{Value, json};
use sqlx::PgPool;

pub const OFFER_TYPES: [(&str, &str, &str); 3] = [
    (
        "asset",
        "Sales asset",
        "A case-study deck, playbook or demo video they can look at",
    ),
    (
        "front_end",
        "Front-end offer",
        "A free or cheap first step: a free campaign, a $500 setup, a pilot",
    ),
    (
        "free_sample",
        "Free sample",
        "Do a piece of the work and send them the result",
    ),
];
pub(crate) fn offer_type(t: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    OFFER_TYPES.iter().find(|x| x.0 == t)
}

/// Offer and market out of 10, then the bracket, assuming sending is set up right.
pub fn score(kind: &str, a: &Value) -> (Option<f64>, Option<f64>, Option<&'static str>) {
    let (sat, dem, dif) = (&a["saturation"], &a["demand"], &a["different"]);
    if !js::truthy(sat) || !js::truthy(dem) || !js::truthy(dif) {
        return (None, None, None);
    }
    let market = match sat.as_str() {
        Some("low") => 8.,
        Some("some") => 5.,
        Some("high") => 2.,
        _ => f64::NAN,
    };
    let t = match kind {
        "free_sample" | "front_end" => 3.,
        "asset" => 2.,
        _ => f64::NAN,
    };
    let d = match dem.as_str() {
        Some("generation") => 3.,
        Some("capture") => 1.,
        _ => f64::NAN,
    };
    let f = match dif.as_str() {
        Some("clearly") => 4.,
        Some("somewhat") => 2.,
        Some("same") => 0.,
        _ => f64::NAN,
    };
    let g = if js::truthy(&a["guarantee"]) { 1. } else { 0. };
    let sum = t + d + f + g;
    let offer = if sum.is_nan() { f64::NAN } else { sum.min(10.) };
    let total = offer + market;
    let bracket = if total >= 15. {
        "better than 1 per 750"
    } else if total >= 11. {
        "1 per 750–1,500"
    } else if total >= 7. {
        "1 per 1,500–3,000"
    } else {
        "1 per 3,000+"
    };
    (Some(offer), Some(market), Some(bracket))
}
pub fn score_json(kind: &str, a: &Value) -> Value {
    let (o, m, b) = score(kind, a);
    json!({ "offer": o.map_or(Value::Null, n), "market": m.map_or(Value::Null, n), "bracket": b })
}

fn row(r: &Value) -> Value {
    let answers = if r["answers"].is_null() {
        json!({})
    } else {
        r["answers"].clone()
    };
    json!({
        "id": r["id"], "icp": r["icp"], "icp_id": r["icp_id"], "type": r["type"], "promise": r["promise"], "asset_url": r["asset_url"],
        "answers": answers, "offer_score": r["offer_score"], "market_score": r["market_score"],
        "bracket": score(r["type"].as_str().unwrap_or(""), &answers).2,
    })
}

pub async fn list_offers(db: &PgPool, ws: &str) -> Result<Vec<Value>> {
    let rows: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(o) from outbound_offers o where workspace_id::text = $1 order by created_at",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    Ok(rows.iter().map(row).collect())
}
pub async fn get_offer(db: &PgPool, ws: &str, id: &str) -> Result<Option<Value>> {
    let r: Option<Value> = sqlx::query_scalar(
        "select to_jsonb(o) from outbound_offers o where workspace_id::text = $1 and id::text = $2",
    )
    .bind(ws)
    .bind(id)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    Ok(r.as_ref().map(row))
}

pub async fn save_offer(db: &PgPool, ws: &str, o: &Value) -> Result<Value> {
    let kind = o["type"]
        .as_str()
        .filter(|t| offer_type(t).is_some())
        .unwrap_or("front_end");
    let promise = st(&o["promise"]);
    if promise.is_empty() {
        return say("Write the promise: the outcome in the buyer's words");
    }
    if promise.contains(['—', '–']) {
        return say("No em or en dashes in the promise");
    }
    let asset = Some(st(&o["asset_url"])).filter(|a| !a.is_empty());
    if kind == "asset" && asset.is_none() {
        return say("Add the asset link");
    }
    if let Some(a) = &asset
        && !regex::Regex::new(r"(?i)^https?://\S+$")
            .expect("re")
            .is_match(a)
    {
        return say("The asset link should start with https://");
    }
    let mut answers = serde_json::Map::new();
    for k in ["saturation", "demand", "different"] {
        let v = &o["answers"][k];
        if !v.is_null() {
            answers.insert(k.into(), v.clone());
        }
    }
    answers.insert(
        "guarantee".into(),
        json!(js::truthy(&o["answers"]["guarantee"])),
    );
    let answers = Value::Object(answers);
    let (os, ms, _) = score(kind, &answers);
    let int = |x: Option<f64>| x.filter(|x| x.is_finite()).map(|x| x as i32);
    let icp = if o["icp"].is_null() {
        None
    } else {
        Some(s(&o["icp"]))
    };
    let icp_id = Some(s(&o["icp_id"])).filter(|x| js::truthy(&o["icp_id"]) && !x.is_empty());
    let id = o["id"].as_str().filter(|x| !x.is_empty());
    let q = match id {
        Some(_) => "update outbound_offers o set icp = $2, type = $3, promise = $4, asset_url = $5, answers = $6, offer_score = $7, market_score = $8, icp_id = $9::uuid, updated_at = now()
                    where workspace_id::text = $1 and id::text = $10 returning to_jsonb(o)",
        None => "insert into outbound_offers as o (workspace_id, icp, type, promise, asset_url, answers, offer_score, market_score, icp_id)
                 values ($1::uuid,$2,$3,$4,$5,$6,$7,$8,$9::uuid) returning to_jsonb(o)",
    };
    let mut qq = sqlx::query_scalar::<_, Value>(q)
        .bind(ws)
        .bind(icp)
        .bind(kind)
        .bind(&promise)
        .bind(&asset)
        .bind(&answers)
        .bind(int(os))
        .bind(int(ms))
        .bind(icp_id);
    if let Some(id) = id {
        qq = qq.bind(id);
    }
    Ok(row(&qq.fetch_one(db).await?))
}
pub async fn delete_offer(db: &PgPool, ws: &str, id: &str) -> Result<()> {
    sqlx::query("delete from outbound_offers where workspace_id::text = $1 and id::text = $2")
        .bind(ws)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

const PROOF_COLS: &str =
    "select to_jsonb(x) from (select id, client, kind, result, timeframe, ok_to_name";
pub async fn list_proof(db: &PgPool, ws: &str) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(&format!(
        "{PROOF_COLS} from outbound_proof where workspace_id::text = $1 order by created_at) x"
    ))
    .bind(ws)
    .fetch_all(db)
    .await?)
}
pub async fn save_proof(db: &PgPool, ws: &str, p: &Value) -> Result<Value> {
    let (client, result) = (st(&p["client"]), st(&p["result"]));
    let kind = Some(st(&p["kind"])).filter(|k| !k.is_empty());
    if client.is_empty() || result.is_empty() {
        return say("Add the client and the result");
    }
    let ok = js::truthy(&p["ok_to_name"]);
    if !ok && kind.is_none() {
        return say("Add the type of company: the client isn't named without OK to name");
    }
    let timeframe = Some(st(&p["timeframe"])).filter(|k| !k.is_empty());
    let id = p["id"].as_str().filter(|x| !x.is_empty());
    let sql = match id {
        Some(_) => format!(
            "with u as (update outbound_proof set client = $2, kind = $3, result = $4, timeframe = $5, ok_to_name = $6 where workspace_id::text = $1 and id::text = $7 returning *) {PROOF_COLS} from u) x"
        ),
        None => format!(
            "with u as (insert into outbound_proof (workspace_id, client, kind, result, timeframe, ok_to_name) values ($1::uuid,$2,$3,$4,$5,$6) returning *) {PROOF_COLS} from u) x"
        ),
    };
    let mut q = sqlx::query_scalar::<_, Value>(&sql)
        .bind(ws)
        .bind(&client)
        .bind(&kind)
        .bind(&result)
        .bind(&timeframe)
        .bind(ok);
    if let Some(id) = id {
        q = q.bind(id);
    }
    Ok(q.fetch_one(db).await?)
}
pub async fn delete_proof(db: &PgPool, ws: &str, id: &str) -> Result<()> {
    sqlx::query("delete from outbound_proof where workspace_id::text = $1 and id::text = $2")
        .bind(ws)
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// How a proof line may appear in copy: named only with "OK to name", otherwise by type of company.
pub fn proof_line(p: &Value) -> Option<String> {
    if !p.is_object() {
        return None;
    }
    let kind = regex::Regex::new(r"(?i)^(a|an|the)\s+")
        .expect("re")
        .replace(js::trim(&s(&p["kind"])), "")
        .into_owned();
    let who = if js::truthy(&p["ok_to_name"]) {
        s(&p["client"])
    } else if !kind.is_empty() {
        let an = kind
            .chars()
            .next()
            .is_some_and(|c| "aeiouAEIOU".contains(c));
        format!("{} {kind}", if an { "an" } else { "a" })
    } else {
        "a client".into()
    };
    let result = s(&p["result"]);
    let result = result.strip_suffix('.').unwrap_or(&result);
    let tf = s(&p["timeframe"]);
    let tf = if js::truthy(&p["timeframe"]) {
        format!(
            " in {}",
            regex::Regex::new(r"(?i)^in\s+")
                .expect("re")
                .replace(&tf, "")
        )
    } else {
        String::new()
    };
    let line = format!("{who} {result}{tf}");
    Some(
        js::trim(
            &regex::Regex::new(&format!("[{}]+", js::WS))
                .expect("re")
                .replace_all(&line, " "),
        )
        .to_owned(),
    )
}

fn low(t: &str) -> String {
    let mut c = t.chars();
    match c.next() {
        Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Three promises in the buyer's words. The AI writes them; WRITER=mock builds them from the ICP.
pub async fn suggest_promises(db: &PgPool, ws: &str, kind: &str) -> Result<Vec<String>> {
    let icp = get_settings(db, ws).await?["icp"].clone();
    let sells = if icp["offer"].is_null() {
        "software that saves the team time".to_owned()
    } else {
        s(&icp["offer"])
    };
    let sells = sells.strip_suffix('.').unwrap_or(&sells).to_owned();
    let who = icp["titles"]
        .get(0)
        .filter(|v| !v.is_null())
        .map_or_else(|| "the team".into(), s);
    if writer_mock() {
        let base = regex::Regex::new(r"(?i)^(we )?(sell|offer|make|build)s?\s+")
            .expect("re")
            .replace(&sells, "")
            .into_owned();
        let w = low(&who);
        return Ok(match kind {
            "free_sample" => vec![
                format!("A free audit of where {w} loses time today"),
                "We map your first 20 contracts, free, before any call".into(),
                "A sample report on your own data in 48 hours".into(),
            ],
            "asset" => vec![
                format!("How a team like yours cut admin time in half with {base}"),
                format!("The 5-step playbook {w}s use to stop missed renewals"),
                format!("A 4-minute video of {base} on a real account"),
            ],
            _ => vec![
                format!("Set up {base} for your team free for 30 days"),
                "A paid pilot for $500, refunded if it doesn't save 10 hours a month".into(),
                "We move your first 50 records over for free".into(),
            ],
        });
    }
    let (label, desc) = offer_type(kind).map_or(("undefined", "undefined"), |t| (t.1, t.2));
    let out = super::write_or_extract(
            &format!("Suggest three cold-email offers of type \"{label}\" ({desc}). Each is the outcome in the buyer's words, under 14 words, concrete, no hype, no dashes."),
            Some(&json!({ "type": "object", "properties": { "promises": { "type": "array", "items": { "type": "string" } } }, "required": ["promises"] })),
            &json!({ "what_we_sell": sells, "buyers": if icp["titles"].is_null() { json!([]) } else { icp["titles"].clone() }, "industries": if icp["industries"].is_null() { json!([]) } else { icp["industries"].clone() } }),
    )
    .await?;
    Ok(out["promises"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|x| js::trim(&s(x).replace(['—', '–'], ",")).to_owned())
        .filter(|x| !x.is_empty())
        .take(3)
        .collect())
}
