//! Waterfall settings (Node `pipeline/outbound/providers.ts` and the settings half of `waterfalls.ts`): the email
//! finders and checkers with their price and found rate, and the order each workspace keeps per agent; the other
//! waterfall types (phone, personal email, LinkedIn, domain, company) with theirs. The data backend is never named.

use super::tbl::{cfu, num, s, truthy};
use super::{Result, say};
use serde_json::{Value, json};
use sqlx::PgPool;

// One list for the settings screens and the cell runner.
pub use gtm_engine::email_prefs::{
    CATCH_ALL_NAME, CATCH_ALL_USD, FINDERS, Finder, VERIFIERS, Verifier,
};

/// `Math.round(x)` for a finite number.
fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}
/// `x ?? d` on json.
fn or<'a>(x: &'a Value, d: &'a Value) -> &'a Value {
    if x.is_null() { d } else { x }
}

/// Node `normalisePrefs`: gaps filled (a provider added later lands at the end, on), unknown keys dropped.
pub fn normalise(p: &Value) -> Value {
    let listed: Vec<&Value> = p["finders"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| FINDERS.iter().any(|x| f["key"] == x.key))
        .collect();
    let mut finders: Vec<Value> = listed
        .iter()
        .map(|f| {
            let removed = truthy(&f["removed"]);
            let mut o = json!({ "key": f["key"], "on": truthy(&f["on"]) && !removed });
            if removed {
                o["removed"] = json!(true);
            }
            o
        })
        .collect();
    for x in FINDERS {
        if !listed.iter().any(|f| f["key"] == x.key) {
            finders.push(json!({ "key": x.key, "on": true }));
        }
    }
    let verifier = if VERIFIERS.iter().any(|v| p["verifier"] == v.key) {
        p["verifier"].clone()
    } else {
        json!("millionverifier")
    };
    let days = round(num(or(&p["recheck_days"], &json!(30))));
    let cap = num(or(&p["cap_usd"], &json!(0.06)));
    json!({
        "mode": if p["mode"] == "custom" { "custom" } else { "automatic" },
        "finders": finders, "verifier": verifier,
        "catch_all": or(&p["catch_all"], &json!(true)), "drop_role": or(&p["drop_role"], &json!(true)), "drop_free": or(&p["drop_free"], &json!(true)),
        "recheck_days": if days.is_finite() { super::tbl::jnum(days.clamp(1., 365.)) } else { json!(30) },
        "cap_usd": if cap.is_finite() { super::tbl::jnum(cap.clamp(0.005, 1.)) } else { json!(0.06) },
    })
}

/// Node `explicitPrefs`: a column's own order lists exactly what it wants (providers it leaves out are off).
pub fn explicit(p: &Value, base: Option<&Value>) -> Value {
    let mut merged = base.cloned().unwrap_or_else(|| json!({}));
    if let (Some(m), Some(o)) = (merged.as_object_mut(), p.as_object()) {
        for (k, v) in o {
            m.insert(k.clone(), v.clone());
        }
    }
    if let Some(list) = p["finders"].as_array() {
        let mut finders = list.clone();
        for x in FINDERS {
            if !list.iter().any(|f| f["key"] == x.key) {
                finders.push(json!({ "key": x.key, "on": false }));
            }
        }
        merged["finders"] = json!(finders);
    }
    normalise(&merged)
}

/// The email order for an agent: Outbound's lives in outbound_waterfall; ABM keeps its own.
pub async fn email_prefs(db: &PgPool, ws: &str, agent: &str) -> Result<Value> {
    let row: Option<Value> = if agent == "abm" {
        sqlx::query_scalar("select prefs from waterfall_prefs where workspace_id::text = $1 and agent = 'abm' and type = 'email'")
            .bind(ws)
            .fetch_optional(db)
            .await?
    } else {
        sqlx::query_scalar("select prefs from outbound_waterfall where workspace_id::text = $1")
            .bind(ws)
            .fetch_optional(db)
            .await?
    };
    Ok(normalise(&row.unwrap_or(Value::Null)))
}
pub async fn save_email_prefs(db: &PgPool, ws: &str, prefs: &Value, agent: &str) -> Result<Value> {
    let p = normalise(prefs);
    if p["mode"] == "custom"
        && !p["finders"]
            .as_array()
            .is_some_and(|a| a.iter().any(|f| f["on"] == true))
    {
        return say("Switch on at least one provider, or choose Automatic");
    }
    if agent == "abm" {
        sqlx::query("insert into waterfall_prefs (workspace_id, agent, type, prefs) values ($1::uuid, 'abm', 'email', $2) on conflict (workspace_id, agent, type) do update set prefs = excluded.prefs, updated_at = now()")
            .bind(ws).bind(&p).execute(db).await?;
    } else {
        sqlx::query("insert into outbound_waterfall (workspace_id, prefs) values ($1::uuid, $2) on conflict (workspace_id) do update set prefs = excluded.prefs, updated_at = now()")
            .bind(ws).bind(&p).execute(db).await?;
    }
    Ok(p)
}

/// The app is live (`APP_MODE`, else `NEXT_PUBLIC_APP_MODE`, is "live").
pub fn app_live() -> bool {
    gtm_providers::app_live()
}
/// The data runs on samples in this process (`PROVIDER_MODE=mock`, the tables' explicit sample runtime).
pub fn samples_only() -> bool {
    std::env::var("PROVIDER_MODE").as_deref() == Ok("mock") && !gtm_providers::app_live()
}
/// Email finding can run for this company: a data key it saved (Settings › Where data comes from) or the server's own
/// (`TREG_TOKEN`). On samples it runs only when the app isn't live, so a live app never writes a made-up address. A
/// paid "Find N emails" card is posted, and its job runs, only when this says yes.
pub async fn email_finding_ready(db: &PgPool, ws: &str) -> Result<bool> {
    if samples_only() {
        return Ok(!app_live());
    }
    if std::env::var("TREG_TOKEN").is_ok_and(|t| !t.trim().is_empty()) {
        return Ok(true);
    }
    Ok(gtm_connections::keys::data::get(db, ws)
        .await?
        .is_some_and(|k| !k.trim().is_empty()))
}

// ---- Typed waterfalls --------------------------------------------------------------------------------------------------
pub const WTYPES: &[&str] = &["phone", "personal_email", "linkedin", "domain", "company"];
/// The phone number checks (the only type with one).
pub const PHONE_CHECKS: &[(&str, &str, f64)] =
    &[("tomba", "Tomba", 0.0089), ("trestleiq", "Trestle", 0.015)];
pub fn needs_label(id: &str) -> &'static str {
    match id {
        "linkedin_url" => "LinkedIn link",
        "email" => "Email",
        "name_domain" => "Name + domain",
        "name_company" => "Name + company",
        "company" => "Company name",
        "domain" => "Domain",
        "company_linkedin" => "Company LinkedIn",
        _ => "",
    }
}
/// A type's providers: `{ key, name, usd, rate, accepts, bills_miss }` in catalog order.
pub fn providers(t: &str) -> Vec<Value> {
    gtm_engine::waterfall::TYPES[t]["providers"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}
pub fn cap(t: &str) -> f64 {
    gtm_engine::waterfall::TYPES[t]["cap"]
        .as_f64()
        .unwrap_or(0.3)
}

/// Node `normaliseW`: with `exact`, providers the list leaves out are off.
pub fn normalise_w(t: &str, p: &Value, exact: bool) -> Value {
    let all = providers(t);
    let listed: Vec<&Value> = p["providers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|x| all.iter().any(|a| a["key"] == x["key"]))
        .collect();
    let mut list: Vec<Value> = listed
        .iter()
        .map(|x| {
            let removed = truthy(&x["removed"]);
            let mut o = json!({ "key": x["key"], "on": truthy(&x["on"]) && !removed });
            if removed {
                o["removed"] = json!(true);
            }
            o
        })
        .collect();
    let given = !p["providers"].is_null();
    for a in &all {
        if !listed.iter().any(|x| x["key"] == a["key"]) {
            list.push(json!({ "key": a["key"], "on": !(exact && given) }));
        }
    }
    let c = num(or(&p["cap_usd"], &json!(cap(t))));
    let check = if t == "phone" && PHONE_CHECKS.iter().any(|c| p["check"] == c.0) {
        p["check"].clone()
    } else {
        Value::Null
    };
    json!({
        "mode": if p["mode"] == "custom" { "custom" } else { "automatic" }, "providers": list, "check": check,
        "mobile_only": t == "phone" && truthy(&p["mobile_only"]),
        "cap_usd": if c.is_finite() { super::tbl::jnum(c.clamp(0.001, 2.)) } else { super::tbl::jnum(cap(t)) },
    })
}
pub async fn get_prefs(db: &PgPool, ws: &str, t: &str, agent: &str) -> Result<Value> {
    let r: Option<Value> = sqlx::query_scalar(
        "select prefs from waterfall_prefs where workspace_id::text = $1 and agent = $2 and type = $3",
    )
    .bind(ws)
    .bind(agent)
    .bind(t)
    .fetch_optional(db)
    .await?;
    Ok(normalise_w(t, &r.unwrap_or(Value::Null), false))
}
pub async fn save_prefs(db: &PgPool, ws: &str, t: &str, p: &Value, agent: &str) -> Result<Value> {
    let n = normalise_w(t, p, true);
    if n["mode"] == "custom"
        && !n["providers"]
            .as_array()
            .is_some_and(|a| a.iter().any(|x| x["on"] == true))
    {
        return say("Switch on at least one provider, or choose Automatic");
    }
    sqlx::query("insert into waterfall_prefs (workspace_id, agent, type, prefs) values ($1::uuid,$2,$3,$4) on conflict (workspace_id, agent, type) do update set prefs = excluded.prefs, updated_at = now()")
        .bind(ws).bind(agent).bind(t).bind(&n).execute(db).await?;
    Ok(n)
}
/// Node `order(t, p)`: the providers a typed waterfall tries, in order.
pub fn order(t: &str, p: &Value) -> Vec<Value> {
    let all = providers(t);
    if p["mode"] == "custom" {
        p["providers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|x| x["on"] == true)
            .filter_map(|x| all.iter().find(|a| a["key"] == x["key"]).cloned())
            .collect()
    } else {
        let mut a = all;
        a.sort_by(|x, y| {
            x["usd"]
                .as_f64()
                .unwrap_or(0.)
                .total_cmp(&y["usd"].as_f64().unwrap_or(0.))
        });
        a
    }
}
/// Node `effectiveOrder`: the email finders a waterfall tries.
pub fn effective_order(p: &Value) -> Vec<&'static Finder> {
    if p["mode"] == "custom" {
        p["finders"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|x| x["on"] == true)
            .filter_map(|x| FINDERS.iter().find(|f| x["key"] == f.key))
            .collect()
    } else {
        let mut a: Vec<&Finder> = FINDERS.iter().collect();
        a.sort_by(|x, y| x.usd.total_cmp(&y.usd));
        a
    }
}

/// Node `typedProviders`: a type's providers as the customer sees them.
pub async fn typed_providers(db: &PgPool, ws: &str, t: &str, agent: &str) -> Result<Value> {
    let workspace = get_prefs(db, ws, t, agent).await?;
    let per100 = |usd: f64| super::tbl::jnum(cfu(usd * 100.));
    let finders: Vec<Value> = providers(t)
        .iter()
        .map(|p| {
            let needs: Vec<&str> = p["accepts"].as_array().into_iter().flatten().map(|a| needs_label(a.as_str().unwrap_or(""))).collect();
            json!({ "key": p["key"], "name": p["name"], "credits_per_100": per100(p["usd"].as_f64().unwrap_or(0.)), "found_rate": p["rate"], "needs": needs.join(" or "), "bills_miss": p["bills_miss"] == true })
        })
        .collect();
    let checks: Vec<Value> = if t == "phone" {
        PHONE_CHECKS
            .iter()
            .map(|c| json!({ "key": c.0, "name": c.1, "credits_per_100": per100(c.2) }))
            .collect()
    } else {
        vec![]
    };
    Ok(
        json!({ "workspace": workspace, "finders": finders, "checks": checks, "cap_credits": super::tbl::jnum(cfu(workspace["cap_usd"].as_f64().unwrap_or(0.))) }),
    )
}

/// The finder list for the screens (`{ key, name, credits_per_100, found_rate, needs }`).
pub fn finders_json() -> Vec<Value> {
    FINDERS
        .iter()
        .map(|f| json!({ "key": f.key, "name": f.name, "credits_per_100": super::tbl::jnum(cfu(f.usd * 100.)), "found_rate": f.rate, "needs": f.needs }))
        .collect()
}
pub fn is_wtype(v: &Value) -> Option<&'static str> {
    WTYPES.iter().copied().find(|t| *v == **t)
}
pub fn agent_of(v: &Value) -> &'static str {
    if *v == "abm" { "abm" } else { "outbound" }
}
#[allow(dead_code)]
fn _s(v: &Value) -> String {
    s(v)
}
