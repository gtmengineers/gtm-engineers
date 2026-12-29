//! `/api/meta` (Node `app/api/meta/route.ts`): publish to Meta with the company's own key. GET: the connection,
//! what can be picked (`?options`, `?account=`), rules, Conversions API settings, what won and recent changes.
//! POST {action}: connect | choose | disconnect | rules | buyer_run | capi (admins), decide | undo (admins and approvers).

use super::{Api, error};
use axum::{
    Json,
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_areas::meta::{buyer, capi, publish::MetaError};
use gtm_auth::member::{Access, Member, Role};
use serde_json::{Value, json};
use std::collections::HashMap;

fn can_decide(m: &Member) -> bool {
    m.role != Role::Member || m.access.values().any(|a| *a == Access::Approve)
}

/// Meta's message as a 400, as Node; a database failure is a 500.
fn fail(e: MetaError) -> Response {
    if e.message.starts_with("Database error") {
        eprintln!("/api/meta: {}", e.message);
        return error(StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong");
    }
    error(StatusCode::BAD_REQUEST, &e.message)
}

pub async fn get(
    State(api): State<Api>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let meta = &api.meta;
    let co = m.company_id.as_str();
    let run = async {
        let mut v = meta.view(co).await?;
        let connected = v["connected"] == true;
        let pick = if connected && q.contains_key("options") {
            let account = q
                .get("account")
                .map(String::as_str)
                .filter(|a| !a.is_empty());
            Some(
                meta.options(co, account)
                    .await
                    .unwrap_or_else(|e| {
                        json!({ "error": super::public::public_message(&e.message, super::public::PLAIN_ERROR) })
                    }),
            )
        } else {
            None
        };
        if connected {
            v["rules"] = buyer::rules(meta, co).await?;
            v["capi"] = capi::settings(meta, co).await?;
            v["conversions"] = json!(capi::recent(meta, co, 8).await?);
            v["won"] = json!(buyer::what_won(meta, co, 4).await?);
        }
        if let Some(p) = pick {
            v["options"] = p;
        }
        v["writes"] = if connected {
            json!(meta.writes(co, 30).await?)
        } else {
            json!([])
        };
        v["admin"] = json!(m.role != Role::Member);
        v["canDecide"] = json!(can_decide(&m));
        Ok::<_, MetaError>(v)
    };
    match run.await {
        Ok(v) => Json(v).into_response(),
        Err(e) => fail(e),
    }
}

fn s(b: &Value, k: &str) -> String {
    match &b[k] {
        Value::String(s) => s.clone(),
        Value::Null => {
            if k == "token" {
                String::new()
            } else {
                "undefined".into()
            }
        }
        v => v.to_string(),
    }
}

pub async fn post(State(api): State<Api>, headers: HeaderMap, body: Bytes) -> Response {
    let m = match api.member(&headers).await {
        Ok(m) => m,
        Err(r) => return r,
    };
    let b: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
    let meta = &api.meta;
    let co = m.company_id.as_str();
    let who = m.user.email.as_str();
    let admin = || {
        if m.role == Role::Member {
            Err(MetaError::say("Ask an admin to connect Meta"))
        } else {
            Ok(())
        }
    };
    let decider = |what: &str| {
        if can_decide(&m) {
            Ok(())
        } else {
            Err(MetaError::say(format!(
                "Only an admin or an approver can {what}"
            )))
        }
    };
    let truthy = |v: &Value| match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0. && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    };
    let action = b["action"].as_str().unwrap_or("");
    let r = match action {
        "connect" => {
            async {
                admin()?;
                meta.connect(co, &s(&b, "token"), who).await
            }
            .await
        }
        "choose" => {
            async {
                admin()?;
                let pixel = Some(&b["pixelId"])
                    .filter(|p| truthy(p))
                    .map(|_| s(&b, "pixelId"));
                let cap = match &b["dailyCapUsd"] {
                    Value::Null => None,
                    Value::String(x) if x.is_empty() => None,
                    Value::String(x) => Some(x.trim().parse::<f64>().unwrap_or(f64::NAN)),
                    Value::Number(n) => n.as_f64(),
                    Value::Bool(t) => Some(if *t { 1. } else { 0. }),
                    _ => Some(f64::NAN),
                };
                if cap.is_some_and(f64::is_nan) {
                    return Err(MetaError::say("Daily cap must be a number"));
                }
                meta.choose(
                    co,
                    &s(&b, "adAccountId"),
                    &s(&b, "pageId"),
                    pixel.as_deref(),
                    cap,
                )
                .await
            }
            .await
        }
        "disconnect" => {
            async {
                admin()?;
                // One click in, one click out: the sign-in itself ends too.
                if meta.view(co).await?["signedIn"] == true {
                    super::connections::service(&api)
                        .disconnect(co, "meta-ads")
                        .await
                        .map_err(|e| {
                            eprintln!("/api/meta: {e}");
                            MetaError::say("Couldn't sign out of Meta. Try again in a minute.")
                        })?;
                }
                meta.disconnect(co).await
            }
            .await
        }
        "decide" => {
            async {
                decider("turn ads on")?;
                meta.decide(co, &s(&b, "id"), truthy(&b["approve"]), who)
                    .await
            }
            .await
        }
        "undo" => {
            async {
                decider("undo changes")?;
                meta.undo(co, &s(&b, "id"), who).await
            }
            .await
        }
        "rules" => {
            async {
                admin()?;
                let rules = if b["rules"].is_null() {
                    json!({})
                } else {
                    b["rules"].clone()
                };
                buyer::set_rules(meta, co, &rules, who).await
            }
            .await
        }
        "buyer_run" => {
            async {
                admin()?;
                Ok(json!({ "suggested": buyer::evaluate(meta, co).await? }))
            }
            .await
        }
        "capi" => {
            async {
                admin()?;
                let enabled = match &b["enabled"] {
                    Value::Null => None,
                    v => Some(truthy(v)),
                };
                let map = Some(&b["map"]).filter(|v| !v.is_null());
                capi::set_settings(meta, co, enabled, map).await
            }
            .await
        }
        _ => return error(StatusCode::BAD_REQUEST, "Unknown request"),
    };
    match r {
        Ok(v) => Json(v).into_response(),
        Err(e) => fail(e),
    }
}
