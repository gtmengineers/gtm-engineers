//! The bits of the schedules engine (Node `pipeline/schedules/engine.ts`) the competitor screens use: a row per built-in
//! schedule (`ensure`), each schedule's card as the screens read it (`card`), a customer's change (`update`) and what a
//! run costs (`estimate_for`). The tick itself is `crate::schedules::tick`.

use crate::schedules::timing::{Cadence, DEFAULT_TZ, describe, next_at};
use gtm_engine::ledger::{Credits, ensure_prices};
use serde_json::{Value, json};
use sqlx::PgPool;

pub struct Def {
    pub key: &'static str,
    pub every: &'static [&'static str],
    pub dflt: Value,
    pub rule: bool,
    pub starts_on: bool,
    pub dflt_max: Option<i32>,
}

/// The built-in schedules, in Node's order.
pub fn registry() -> Vec<Def> {
    let d = |key, every, dflt| Def {
        key,
        every,
        dflt,
        rule: false,
        starts_on: false,
        dflt_max: None,
    };
    const ADS: &[&str] = &["week", "2weeks", "month"];
    let mut v = vec![
        d(
            "search.competitor_refresh",
            &["2weeks", "month", "3months"],
            json!({"every":"month","weekday":1,"nth":1,"time":"10:30"}),
        ),
        d(
            "search.new_fill",
            &["week", "2weeks", "month"],
            json!({"every":"week","weekday":1,"time":"10:00"}),
        ),
        d(
            "search.rank_check",
            &["week", "2weeks"],
            json!({"every":"week","weekday":1,"time":"11:30"}),
        ),
        d(
            "search.ai_check",
            &["week", "2weeks"],
            json!({"every":"week","weekday":1,"time":"12:30"}),
        ),
        d(
            "workspace.site_reread",
            &["week", "2weeks", "month"],
            json!({"every":"week","weekday":3,"time":"09:00"}),
        ),
        d(
            "competitors.watch_daily",
            &["night", "2xweek", "week", "2weeks"],
            json!({"every":"night","weekday":1,"time":"07:00"}),
        ),
    ];
    for key in [
        "competitors.ads_linkedin",
        "competitors.ads_google",
        "competitors.ads_meta",
        "competitors.ads_tiktok",
    ] {
        v.push(Def {
            starts_on: true,
            ..d(key, ADS, json!({"every":"week","weekday":1,"time":"09:00"}))
        });
    }
    v.push(d(
        "competitors.people_posts",
        ADS,
        json!({"every":"week","weekday":1,"time":"09:30"}),
    ));
    v.push(d(
        "social.trending",
        &["night", "2xweek", "week"],
        json!({"every":"night","time":"07:00"}),
    ));
    v.push(Def {
        key: "search.triggered",
        every: &[],
        dflt: json!({"every":"week","time":"00:00"}),
        rule: true,
        starts_on: false,
        dflt_max: Some(5),
    });
    v
}
pub fn def_of(key: &str) -> Option<Def> {
    registry().into_iter().find(|d| d.key == key)
}

/// The company's zone if it's a real one, else New York.
pub async fn tz_of(db: &PgPool, company: &str) -> Result<String, sqlx::Error> {
    let tz: Option<Option<String>> =
        sqlx::query_scalar("select tz from workspaces where id::text = $1")
            .bind(company)
            .fetch_optional(db)
            .await?;
    Ok(valid_tz(tz.flatten().as_deref()))
}
pub fn valid_tz(tz: Option<&str>) -> String {
    match tz {
        Some(t) if !t.is_empty() && jiff::tz::TimeZone::get(t).is_ok() => t.to_owned(),
        _ => DEFAULT_TZ.to_owned(),
    }
}

/// One schedule row, as JSON (`to_jsonb`), times as ms.
async fn row_of(db: &PgPool, company: &str, key: &str) -> Result<Option<Value>, sqlx::Error> {
    sqlx::query_scalar(
        "select to_jsonb(s) || jsonb_build_object('next_ms', (extract(epoch from next_at) * 1000)::bigint, 'last_ms', (extract(epoch from last_at) * 1000)::bigint) from schedules s where company_id = $1 and key = $2",
    )
    .bind(company)
    .bind(key)
    .fetch_optional(db)
    .await
}

/// `{ ...dflt, ...saved, tz }`.
pub fn cadence_json(d: &Def, saved: &Value, tz: &str) -> Value {
    let mut c = d.dflt.clone();
    if let (Some(o), Some(s)) = (c.as_object_mut(), saved.as_object()) {
        for (k, v) in s {
            o.insert(k.clone(), v.clone());
        }
    }
    c["tz"] = json!(tz);
    c
}
fn cadence(v: &Value) -> Option<Cadence> {
    serde_json::from_value(v.clone()).ok()
}
fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
fn iso_ms(ms: i64) -> Value {
    chrono::DateTime::from_timestamp_millis(ms).map_or(Value::Null, |t| json!(super::net::iso(t)))
}

/// Make sure the company has a row (with its next time) for this schedule.
pub async fn ensure(db: &PgPool, company: &str, d: &Def, tz: &str) -> Result<Value, sqlx::Error> {
    if let Some(r) = row_of(db, company, d.key).await? {
        return Ok(r);
    }
    let next = if d.rule {
        None
    } else {
        cadence(&cadence_json(d, &Value::Null, tz)).map(|c| next_at(&c, now_ms(), None))
    };
    sqlx::query("insert into schedules (company_id, key, next_at, max_per_month, enabled) values ($1, $2, to_timestamp($3::float8 / 1000), $4, $5) on conflict do nothing")
        .bind(company)
        .bind(d.key)
        .bind(next.map(|n| n as f64))
        .bind(d.dflt_max)
        .bind(d.starts_on)
        .execute(db)
        .await?;
    Ok(row_of(db, company, d.key).await?.unwrap_or(Value::Null))
}

/// Node's `cards()` makes a row for every schedule; the competitor screens read only a few fields of each.
pub async fn ensure_all(db: &PgPool, company: &str) -> Result<String, sqlx::Error> {
    let tz = tz_of(db, company).await?;
    for d in registry() {
        ensure(db, company, &d, &tz).await?;
    }
    Ok(tz)
}

/// What the screens read of one schedule's card: `{ key, enabled, locked, cadence, describe, nextAt, maxPerMonth,
/// lastAt }`.
pub async fn card(
    db: &PgPool,
    company: &str,
    key: &str,
    tz: &str,
) -> Result<Option<Value>, sqlx::Error> {
    let Some(d) = def_of(key) else {
        return Ok(None);
    };
    let r = ensure(db, company, &d, tz).await?;
    let cad = cadence_json(&d, &r["cadence"], tz);
    let max = if r["max_per_month"].is_null() {
        d.dflt_max.map_or(Value::Null, |m| json!(m))
    } else {
        r["max_per_month"].clone()
    };
    let describe = if d.rule {
        format!(
            "Automatic · once a week per competitor · up to {} a month",
            super::net::js_str(&max)
        )
    } else {
        cadence(&cad).map(|c| describe(&c)).unwrap_or_default()
    };
    Ok(Some(json!({
        "key": key, "enabled": r["enabled"].as_bool().unwrap_or(false), "locked": r["locked"].as_bool().unwrap_or(false), "cadence": cad, "describe": describe,
        "nextAt": r["next_ms"].as_i64().map_or(Value::Null, iso_ms), "maxPerMonth": max, "lastAt": r["last_ms"].as_i64().map_or(Value::Null, iso_ms),
    })))
}

#[derive(Default)]
pub struct Patch {
    pub enabled: Option<bool>,
    /// Fields to change on the cadence (every, weekday, nth, time).
    pub cadence: Option<Value>,
    pub tz: Option<String>,
}

/// A customer's change. Locked schedules don't change. Errors are Node's messages.
pub async fn update(
    db: &PgPool,
    company: &str,
    key: &str,
    p: Patch,
    by: &str,
) -> Result<(), String> {
    let e = |e: sqlx::Error| e.to_string();
    let d = def_of(key).ok_or("Unknown schedule")?;
    if let Some(tz) = p.tz.as_deref().filter(|t| !t.is_empty()) {
        sqlx::query("update workspaces set tz = $2 where id::text = $1")
            .bind(company)
            .bind(valid_tz(Some(tz)))
            .execute(db)
            .await
            .map_err(e)?;
    }
    let tz = tz_of(db, company).await.map_err(e)?;
    let r = ensure(db, company, &d, &tz).await.map_err(e)?;
    if r["locked"].as_bool().unwrap_or(false) {
        return Err("Locked by an owner or admin".into());
    }
    let cad: Value = match &p.cadence {
        Some(patch) => {
            let mut c = cadence_json(&d, &r["cadence"], &tz);
            if let (Some(o), Some(s)) = (c.as_object_mut(), patch.as_object()) {
                for (k, v) in s {
                    o.insert(k.clone(), v.clone());
                }
            }
            c
        }
        None => r["cadence"].clone(),
    };
    if !cad.is_null() {
        if !d.rule && !cad["every"].as_str().is_some_and(|x| d.every.contains(&x)) {
            return Err("Not a choice for this schedule".into());
        }
        let t = cad["time"].as_str().unwrap_or("");
        let b = t.as_bytes();
        let ok = b.len() == 5
            && b[2] == b':'
            && t[..2]
                .parse::<u8>()
                .is_ok_and(|h| h < 24 && b[0].is_ascii_digit() && b[1].is_ascii_digit())
            && b[3] <= b'5'
            && b[3].is_ascii_digit()
            && b[4].is_ascii_digit();
        if !ok {
            return Err("Pick a time like 10:30".into());
        }
    }
    let next = if d.rule {
        None
    } else {
        let mut c = if cad.is_null() {
            d.dflt.clone()
        } else {
            cad.clone()
        };
        c["tz"] = json!(tz);
        cadence(&c).map(|c| next_at(&c, now_ms(), r["last_ms"].as_i64()))
    };
    let saved = p.cadence.as_ref().map(|_| {
        let mut o = serde_json::Map::new();
        o.insert("every".into(), cad["every"].clone());
        for k in ["weekday", "nth"] {
            if !cad[k].is_null() {
                o.insert(k.into(), cad[k].clone());
            }
        }
        o.insert("time".into(), cad["time"].clone());
        Value::Object(o)
    });
    sqlx::query("update schedules set enabled = coalesce($3, enabled), cadence = coalesce($4::jsonb, cadence), next_at = to_timestamp($5::float8 / 1000), updated_by = $6, updated_at = now() where company_id = $1 and key = $2")
        .bind(company)
        .bind(key)
        .bind(p.enabled)
        .bind(saved)
        .bind(next.map(|n| n as f64))
        .bind(by)
        .execute(db)
        .await
        .map_err(e)?;
    Ok(())
}

/// What `units` of an action cost: the real cost seen in the last 90 days, else the price list's guess. (usd, credits)
pub async fn estimate_for(
    db: &PgPool,
    credits: Credits,
    action: &str,
    units: f64,
) -> Result<(f64, f64), String> {
    ensure_prices(db).await.map_err(|e| e.to_string())?;
    let est: Option<f64> =
        sqlx::query_scalar("select est_usd::float8 from price_list where action_key = $1")
            .bind(action)
            .fetch_optional(db)
            .await
            .map_err(|e| e.to_string())?;
    let measured: Option<f64> = sqlx::query_scalar(
        "select (sum(usd_cost) / nullif(sum(units), 0))::float8 from ledger where action_key = $1 and status = 'settled' and usd_cost > 0 and at > now() - interval '90 days'",
    )
    .bind(action)
    .fetch_one(db)
    .await
    .map_err(|e| e.to_string())?;
    let m = measured.unwrap_or(0.0);
    let usd = units * if m > 0.0 { m } else { est.unwrap_or(0.0) };
    Ok((usd, credits.credits_for_usd(usd)))
}
