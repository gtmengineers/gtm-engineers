//! The Data page's one button: read a tool again now.
use super::Cx;
use crate::api::Api;
use gtm_areas::wh::{Wh, fresh};
use serde_json::{Value, json};

pub const NAMES: &[&str] = &["frame.dataUpdate"];

/// The warehouse on the app's own connections.
pub fn wh_of(api: &Api) -> Wh {
    let mut w = Wh::from_env(api.db.clone());
    w.search = api.search.clone();
    w.composio_base = api.composio_base.clone();
    w.gads = api.gads.conn.clone();
    w.li = api.abm_li.clone();
    w
}

pub async fn run(cx: &Cx<'_>, b: &Value) -> Result<Value, super::AErr> {
    let (db, co) = (cx.db(), cx.co());
    let id = b["id"].as_str().unwrap_or("");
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
