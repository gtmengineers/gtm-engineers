//! External actions the person must check: an action that may already have gone out (a lost answer, a
//! timeout, the app stopped mid-call) is never retried; its Work card asks "Check this first", and the person says
//! "It went out" or "It didn't go out" (`effects.resolve`). Standing rules (`effects.rules`, `effects.setRule`) are
//! the switches a person turns on to let the app do one kind of external write on its own, e.g. background CRM
//! writes (`crm.write`); every rule is off until a person switches it on.
use super::{AR, Cx, bad, g, sv};
use serde_json::{Value, json};

/// The standing rules a person can switch on (each off by default).
pub const RULES: &[&str] = &["crm.write"];

pub async fn resolve(cx: &Cx<'_>, b: &Value) -> AR {
    let id = sv(g(b, "id"));
    let went_out = match g(b, "outcome").as_str() {
        Some("done") => true,
        Some("not_sent") => false,
        _ => return Err(bad("Say whether it went out")),
    };
    let group = sv(g(b, "group"));
    if !group.is_empty() {
        let n = gtm_db::effects::resolve_group(
            cx.db(),
            cx.co(),
            &sv(g(b, "kind")),
            &group,
            went_out,
            Some(cx.s.user.id.as_str()),
        )
        .await?;
        return Ok(json!({ "ok": true, "resolved": n > 0 }));
    }
    let did =
        gtm_db::effects::resolve(cx.db(), cx.co(), &id, went_out, Some(cx.s.user.id.as_str()))
            .await?;
    // The draft, item or post it belongs to follows: sent, or waiting for a new yes.
    if let Some((kind, target)) = &did {
        gtm_areas::sent::resolved(cx.db(), cx.co(), kind, target, went_out).await?;
    }
    Ok(json!({ "ok": true, "resolved": did.is_some() }))
}

/// After a restore, what couldn't be held is tried again. `paused`: still not.
pub async fn hold_again(cx: &Cx<'_>, _b: &Value) -> AR {
    let ok = gtm_areas::restored::try_again(cx.db()).await;
    Ok(json!({ "ok": true, "paused": !ok }))
}

/// One thing held after a restore: "It went out" or "Send it now". `item` "*": everything still open.
pub async fn restored(cx: &Cx<'_>, b: &Value) -> AR {
    let went = match g(b, "outcome").as_str() {
        Some("done") => true,
        Some("now") => false,
        _ => return Err(bad("Say whether it went out")),
    };
    let card = sv(g(b, "card"));
    let now = chrono::Utc::now();
    let who = cx.who();
    let r =
        gtm_areas::restored::answer(cx.db(), cx.co(), &card, &sv(g(b, "item")), went, &who, now)
            .await?;
    let Some((said, closed)) = r else {
        return Ok(json!({ "ok": true, "said": "Already answered" }));
    };
    if closed {
        crate::slack::to_slack(cx.db(), cx.co(), "slack.needDone", &card).await;
    }
    Ok(json!({ "ok": true, "said": said }))
}

pub async fn open(cx: &Cx<'_>, _b: &Value) -> AR {
    Ok(json!({ "ok": true, "open": gtm_db::effects::open_list(cx.db(), cx.co()).await? }))
}

pub async fn rules(cx: &Cx<'_>, _b: &Value) -> AR {
    let mut out = serde_json::Map::new();
    for r in RULES {
        out.insert(
            (*r).into(),
            json!(gtm_db::effects::rule_on(cx.db(), cx.co(), r).await?),
        );
    }
    Ok(json!({ "ok": true, "rules": out }))
}

pub async fn set_rule(cx: &Cx<'_>, b: &Value) -> AR {
    let rule = sv(g(b, "rule"));
    if !RULES.contains(&rule.as_str()) {
        return Err(bad("That isn't a rule you can switch"));
    }
    let on = g(b, "on").as_bool().unwrap_or(false);
    gtm_db::effects::set_rule(cx.db(), cx.co(), &rule, on, Some(cx.s.user.id.as_str())).await?;
    if on {
        gtm_areas::sent::allowed(cx.db(), cx.co(), g(b, "run")).await?;
    }
    Ok(json!({ "ok": true, "rule": rule, "on": on }))
}

/// Yes to exactly the CRM writes a Work card listed (their content hashes), once. `run` names what waited for it.
pub async fn allow_crm(cx: &Cx<'_>, b: &Value) -> AR {
    for w in g(b, "writes").as_array().into_iter().flatten().take(1000) {
        let h = w.as_str().unwrap_or("");
        if !h.is_empty() && h.len() <= 64 && h.bytes().all(|c| c.is_ascii_hexdigit()) {
            gtm_db::effects::set_rule(
                cx.db(),
                cx.co(),
                &gtm_areas::sent::once_rule(h),
                true,
                Some(cx.s.user.id.as_str()),
            )
            .await?;
        }
    }
    gtm_areas::sent::allowed(cx.db(), cx.co(), g(b, "run")).await?;
    Ok(json!({ "ok": true }))
}

/// The answer to "N came in while the app was closed": run them all, or leave them.
pub async fn late_trigger(cx: &Cx<'_>, b: &Value) -> AR {
    let n = gtm_areas::b::triggers::answer_late(
        cx.db(),
        cx.co(),
        &sv(g(b, "trigger")),
        &sv(g(b, "upTo")),
        g(b, "run").as_bool() == Some(true),
    )
    .await
    .map_err(|e| bad(e.to_string()))?;
    Ok(json!({ "ok": true, "count": n }))
}

/// Yes to another helping of this month's visitor recognition (its Work card named the amount). Saying it twice
/// allows it once.
pub async fn more_visitors(cx: &Cx<'_>, b: &Value) -> AR {
    let month = sv(g(b, "month"));
    let n = g(b, "n").as_i64().unwrap_or(0);
    if month.len() != 7
        || !month.bytes().all(|c| c.is_ascii_digit() || c == b'-')
        || !(1..=1000).contains(&n)
    {
        return Err(bad("Open the card again"));
    }
    gtm_db::effects::set_rule(
        cx.db(),
        cx.co(),
        &gtm_areas::abm::tag::more_visitors_rule(&month, n),
        true,
        Some(cx.s.user.id.as_str()),
    )
    .await?;
    Ok(json!({ "ok": true }))
}

/// Yes to an API column's waiting rows (this time, or from now on for exactly this request).
pub async fn run_api(cx: &Cx<'_>, b: &Value) -> AR {
    let table = sv(g(b, "table"));
    let key = sv(g(b, "column"));
    let mine: bool = sqlx::query_scalar(
        "select exists(select 1 from tables where id::text = $1 and workspace_id = $2::uuid)",
    )
    .bind(&table)
    .bind(cx.co())
    .fetch_one(cx.db())
    .await?;
    if !mine {
        return Err(bad("That table is gone"));
    }
    if let Some(rule) = g(b, "always")
        .as_str()
        .filter(|r| r.starts_with("api.column:"))
    {
        gtm_db::effects::set_rule(cx.db(), cx.co(), rule, true, Some(cx.s.user.id.as_str()))
            .await?;
    }
    gtm_engine::executor::run_held_api(cx.db(), &table, &key)
        .await
        .map_err(|e| bad(e.to_string()))?;
    Ok(json!({ "ok": true }))
}

/// Results that waited for a tool to be connected: send them, or drop them.
pub async fn send_waiting(cx: &Cx<'_>, b: &Value) -> AR {
    let n = gtm_areas::plays::engine::decide_waiting(
        cx.db(),
        cx.co(),
        &sv(g(b, "run")),
        &sv(g(b, "key")),
        g(b, "send").as_bool() == Some(true),
    )
    .await
    .map_err(|e| bad(e.to_string()))?;
    Ok(json!({ "ok": true, "rows": n }))
}

/// Resume a campaign the app paused to protect the domain.
pub async fn resume_campaign(cx: &Cx<'_>, b: &Value) -> AR {
    gtm_areas::outbound::rules::resume_campaign(cx.db(), cx.co(), &sv(g(b, "campaign")))
        .await
        .map_err(|e| bad(e.to_string()))?;
    Ok(json!({ "ok": true }))
}

/// Turn an ad the media buyer paused back on.
pub async fn ads_on(cx: &Cx<'_>, b: &Value) -> AR {
    cx.api
        .meta
        .ask_status(cx.co(), &sv(g(b, "ad")), "ACTIVE", &cx.s.user.email, "app")
        .await
        .map_err(|e| bad(e.message))
}

/// Yes to the media buyer rules an AI asked for.
pub async fn ad_rules(cx: &Cx<'_>, b: &Value) -> AR {
    gtm_areas::meta::buyer::set_rules(&cx.api.meta, cx.co(), g(b, "rules"), &cx.s.user.email)
        .await
        .map_err(|e| bad(e.message))
}
