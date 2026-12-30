//! The Data page: read a tool again now, and how often it is read.
use super::Cx;
use crate::api::Api;
use gtm_areas::wh::{BUILTIN, Wh, fresh, sync};
use serde_json::{Value, json};

pub const NAMES: &[&str] = &["frame.dataUpdate", "frame.dataEvery", "frame.dataAll"];

/// The warehouse on the app's own connections.
pub fn wh_of(api: &Api) -> Wh {
    let mut w = Wh::from_env(api.db.clone());
    w.search = api.search.clone();
    w.composio_base = api.composio_base.clone();
    w.gads = api.gads.conn.clone();
    w.li = api.abm_li.clone();
    w
}

/// How often one tool is read: every hour, 6, 12 or 24 hours.
async fn every(cx: &Cx<'_>, b: &Value) -> Result<Value, super::AErr> {
    let (db, co, id) = (cx.db(), cx.co(), b["id"].as_str().unwrap_or(""));
    let minutes = b["minutes"].as_i64().unwrap_or(0);
    if ![60, 360, 720, 1440].contains(&minutes) {
        return Err(super::AErr::Other(
            "Pick every hour, 6 hours, 12 hours or 24 hours".into(),
        ));
    }
    if matches!(id, "calendly" | "cal-com") {
        let on = sqlx::query("update calendar_reads set every_minutes = $3 where company_id = $1::uuid and source = $2")
            .bind(co)
            .bind(id)
            .bind(minutes as i32)
            .execute(db)
            .await?
            .rows_affected();
        if on == 0 {
            return Err(super::AErr::Other("That tool isn't connected".into()));
        }
    } else {
        sync::set_every(db, BUILTIN, co, id, Some(minutes as f64))
            .await
            .map_err(|e| super::AErr::Other(e.to_string()))?;
    }
    Ok(json!({ "ok": true }))
}

pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> Result<Value, super::AErr> {
    if name == "frame.dataEvery" {
        return every(cx, b).await;
    }
    let (db, co) = (cx.db(), cx.co());
    let id = b["id"].as_str().unwrap_or("");
    if name == "frame.dataAll" {
        // "all": past half of Composio's free calls too, because the person said so.
        let n = sqlx::query("update wh.sources set older = $3 where company_id::text = $1 and source = $2 and enabled")
            .bind(co)
            .bind(id)
            .bind(if b["keep"] == true { "recent" } else { "all" })
            .execute(db)
            .await
            .map_err(|e| super::AErr::Other(e.to_string()))?
            .rows_affected();
        if n == 0 {
            return Err(super::AErr::Other("That tool isn't connected".into()));
        }
        gtm_areas::wh::sync::book(db, co, id, chrono::Utc::now())
            .await
            .map_err(|e| super::AErr::Other(e.to_string()))?;
        return Ok(json!({ "ok": true }));
    }
    let tz = gtm_areas::b::schedules::company_tz(db, co).await;
    let said = if matches!(id, "calendly" | "cal-com") {
        super::posts::calendars(cx.api, co, chrono::Duration::minutes(1)).await;
        fresh::calendars_and_posts(db, co, &tz, "fct_booking")
            .await
            .into_iter()
            .find(|v| (v["tool"] == "Calendly") == (id == "calendly"))
    } else {
        fresh::now(&wh_of(cx.api), co, &tz, id).await
    };
    let Some(v) = said else {
        return Err(super::AErr::Other("That tool isn't connected".into()));
    };
    Ok(json!({ "ok": true, "upToDate": v["upToDate"], "note": v["note"] }))
}
