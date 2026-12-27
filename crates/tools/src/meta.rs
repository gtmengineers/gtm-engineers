//! Meta ads tools (Node `tools.ts` "Meta ads" + "The media buyer" blocks): uploads are paused; turning on waits for a
//! person; the buyer suggests with its numbers.

use crate::{Actor, Ctx};
use gtm_areas::meta::{buyer, publish::Meta};
use serde_json::{Value, json};

pub const NAMES: &[&str] = &[
    "meta_ad_sets",
    "meta_upload_paused_ad",
    "meta_ask_to_turn_on",
    "meta_change_status",
    "media_buyer_rules",
    "media_buyer_set_rules",
    "media_buyer_run",
    "ads_what_won",
];

fn s<'a>(a: &'a Value, k: &str) -> Result<&'a str, String> {
    a.get(k)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Missing or bad input: {k}"))
}

pub async fn run(name: &str, a: &Value, ctx: &Ctx<'_>) -> Option<Result<Value, String>> {
    if !NAMES.contains(&name) {
        return None;
    }
    let m = Meta::from_env(ctx.db.clone());
    let co = ctx.workspace_id.as_str();
    let who = ctx.who.clone().unwrap_or_else(|| "AI".into());
    let e = |x: gtm_areas::meta::publish::MetaError| x.message;
    Some(match name {
        "meta_ad_sets" => m.ad_sets(co).await.map_err(e),
        "meta_upload_paused_ad" => upload(&m, a, co, &who, ctx).await,
        "meta_ask_to_turn_on" => match s(a, "ad_id") {
            Ok(ad) => m.ask_status(co, ad, "ACTIVE", &who, "mcp").await.map_err(e),
            Err(x) => Err(x),
        },
        "meta_change_status" => match s(a, "id") {
            Ok(id) => m.write_status(co, id).await.map_err(e),
            Err(x) => Err(x),
        },
        "media_buyer_rules" => buyer::rules(&m, co).await.map_err(e),
        "media_buyer_set_rules" => set_rules(&m, a, co, &who, ctx).await,
        "media_buyer_run" => buyer::evaluate(&m, co)
            .await
            .map(|v| json!({ "suggested": v }))
            .map_err(e),
        _ => {
            let weeks = a["weeks"].as_i64().unwrap_or(6);
            if !(1..=26).contains(&weeks) {
                return Some(Err("Missing or bad input: weeks".into()));
            }
            buyer::what_won(&m, co, weeks as usize)
                .await
                .map(Value::from)
                .map_err(e)
        }
    })
}

async fn upload(m: &Meta, a: &Value, co: &str, who: &str, ctx: &Ctx<'_>) -> Result<Value, String> {
    for k in ["ad_set_id", "headline", "primary_text", "link"] {
        s(a, k)?;
    }
    if s(a, "headline")?.chars().count() > 255 || s(a, "primary_text")?.chars().count() > 2000 {
        return Err("Missing or bad input: headline or primary_text is too long".into());
    }
    if let Some(c) = a["cta"].as_str()
        && !gtm_areas::meta::publish::CTAS.contains(&c)
    {
        return Err("Missing or bad input: cta".into());
    }
    let input = json!({ "adSetId": a["ad_set_id"], "imageKey": a["image_key"].as_str().unwrap_or(""), "creativeId": a["creative_id"], "headline": a["headline"],
        "primaryText": a["primary_text"], "link": a["link"], "cta": a["cta"], "name": a["name"] });
    // Anyone but a person in the app waits for a person's yes.
    let via = if matches!(ctx.actor, Actor::Ui) {
        "app"
    } else {
        "mcp"
    };
    m.ask_upload(co, &input, who, via)
        .await
        .map_err(|x| x.message)
}

async fn set_rules(
    m: &Meta,
    a: &Value,
    co: &str,
    who: &str,
    ctx: &Ctx<'_>,
) -> Result<Value, String> {
    let bad = |k: &str, lo: f64, hi: f64| {
        a.get(k)
            .and_then(Value::as_f64)
            .is_some_and(|v| v < lo || v > hi)
    };
    let positive = a
        .get("target_cpl_usd")
        .and_then(Value::as_f64)
        .is_some_and(|v| v <= 0.);
    if positive
        || bad("pause_after_x", 1., 10.)
        || bad("pause_cpl_x", 1., 10.)
        || bad("min_spend_usd", 0., f64::MAX)
        || bad("raise_min_leads", 1., f64::MAX)
        || bad("raise_pct", 5., 50.)
    {
        return Err("Missing or bad input: a rule is out of range".into());
    }
    // Rules under which ads are paused without asking are a standing yes: only a person gives one.
    if !matches!(ctx.actor, Actor::Ui) {
        let now = buyer::rules(m, co).await.map_err(|x| x.message)?;
        let auto = a
            .get("auto_pause")
            .filter(|v| !v.is_null())
            .unwrap_or(&now["auto_pause"]);
        if auto == true {
            gtm_areas::sent::ask(
                ctx.db,
                co,
                &gtm_areas::sent::Ask {
                    id: "meta-rules",
                    agent: "ads",
                    title: "Let the media buyer pause Meta ads on its own?",
                    sub: &format!("{who} asked: {}", said(a)),
                    yes: ("Allow", "effects.adRules", json!({ "rules": a }), "Allowed"),
                    other: ("Don't allow", "", Value::Null, "Not allowed"),
                },
            )
            .await
            .map_err(|e| e.to_string())?;
            return Ok(
                json!({ "status": "needs_approval", "note": "Nothing changed yet: a person decides on the card in Work." }),
            );
        }
    }
    buyer::set_rules(m, co, a, who).await.map_err(|x| x.message)
}

/// The asked-for rules in a few words, for the card.
fn said(a: &Value) -> String {
    a.as_object()
        .into_iter()
        .flatten()
        .filter(|(_, v)| !v.is_null())
        .map(|(k, v)| format!("{} {}", k.replace('_', " "), v))
        .collect::<Vec<_>>()
        .join(", ")
}
