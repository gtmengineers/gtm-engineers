//! Which ICP a list or play is for, and the set-up forms that save onto ICP rows (the chat-first app's additions to
//! `pipeline/outbound/icps.ts`; and `shortIcpName` from `lib/icp-split.ts`).

use super::icps::{ensure_icps, mirror_primary, save_icp_row};
use super::{Result, s, say, st};
use crate::toolkit::js;
use serde_json::{Map, Value, json};
use sqlx::PgPool;

/// The person chose "No ICP": the filters or the source decide who, and nothing is borrowed from an ICP.
pub const NO_ICP: &str = "none";

const ROW: &str = "jsonb_build_object('id', id, 'name', name, 'fields', fields, 'archived', archived, 'position', position, 'updated_at', to_char(updated_at at time zone 'utc', 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"'))";

/// One ICP of this company, or None (an id that isn't one is None too).
pub async fn icp_by_id(db: &PgPool, ws: &str, id: &str) -> Result<Option<Value>> {
    Ok(sqlx::query_scalar(&format!(
        "select {ROW} from outbound_icps where id::text = $1 and workspace_id::text = $2"
    ))
    .bind(id)
    .bind(ws)
    .fetch_optional(db)
    .await
    .ok()
    .flatten())
}

/// The ICP for an icp_id as saved on a list or play: "none" → None; unset (or not found) → the first active ICP.
pub async fn resolve_icp(db: &PgPool, ws: &str, icp_id: Option<&str>) -> Result<Option<Value>> {
    if icp_id == Some(NO_ICP) {
        return Ok(None);
    }
    if let Some(id) = icp_id.filter(|x| !x.is_empty())
        && let Some(r) = icp_by_id(db, ws, id).await?
    {
        return Ok(Some(r));
    }
    let _ = ensure_icps(db, ws).await;
    Ok(sqlx::query_scalar(&format!(
        "select {ROW} from outbound_icps where workspace_id::text = $1 and not archived order by position, created_at limit 1"
    ))
    .bind(ws)
    .fetch_optional(db)
    .await
    .ok()
    .flatten())
}

/// The ICP a table is for (tables.brief.icp_id; a play run's table takes its play's): `(icp, chosen)`.
pub async fn table_icp(db: &PgPool, table: &str) -> Result<(Option<Value>, bool)> {
    let t: Option<(String, Option<String>, Option<String>)> = sqlx::query_as(
        "select t.workspace_id::text, t.brief->>'icp_id', p.spec->>'icp_id' from tables t left join play_runs r on r.id = t.play_run_id
          left join plays p on p.id = r.play_id where t.id::text = $1",
    )
    .bind(table)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    let Some((ws, icp_id, play_icp)) = t else {
        return Ok((None, false));
    };
    let id = icp_id.or(play_icp);
    Ok((resolve_icp(db, &ws, id.as_deref()).await?, id.is_some()))
}

/// Save which ICP a table is for ("none" for No ICP).
pub async fn set_table_icp(db: &PgPool, table: &str, icp_id: &str) -> Result<()> {
    sqlx::query("update tables set brief = coalesce(brief, '{}'::jsonb) || jsonb_build_object('icp_id', $2::text, 'icp_at', now()) where id::text = $1")
        .bind(table)
        .bind(icp_id)
        .execute(db)
        .await?;
    Ok(())
}

fn has_items(v: Option<&Value>) -> bool {
    match v {
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::String(x)) => !x.is_empty(),
        _ => false,
    }
}

/// A short name from an ICP's titles and size: "Legal ops and Founders, mid-market".
pub fn short_icp_name(titles: &[Value], min: Option<&Value>, max: Option<&Value>) -> String {
    let who = titles
        .iter()
        .take(2)
        .map(s)
        .collect::<Vec<_>>()
        .join(" and ");
    let who = if who.is_empty() {
        "Buyers".to_owned()
    } else {
        who
    };
    let num = |v: &Value| v.as_f64().unwrap_or(f64::NAN);
    let size = match min {
        None => String::new(),
        Some(m) if num(m) >= 1000. => "enterprise".into(),
        Some(m) if num(m) >= 201. => "mid-market".into(),
        Some(_) if max.is_some_and(|x| num(x) <= 50.) => "small companies".into(),
        Some(m) => format!(
            "{}–{} people",
            js::string(m),
            max.map_or_else(|| "undefined".into(), js::string)
        ),
    };
    let name = [who, size]
        .into_iter()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    js::slice(&name, 80)
}

/// A card's or form's fields: offer (first 200), then titles, countries, industries and size where given.
pub(crate) fn fields_from_draft(d: &Value, offer: Option<&str>) -> Map<String, Value> {
    let mut f = Map::new();
    if let Some(o) = offer.filter(|o| !o.is_empty()) {
        f.insert("offer".into(), json!(js::slice(o, 200)));
    }
    for k in ["titles", "countries", "industries"] {
        if has_items(d.get(k)) {
            f.insert(k.into(), d[k].clone());
        }
    }
    for k in ["employees_min", "employees_max"] {
        if let Some(v) = d.get(k) {
            f.insert(k.into(), v.clone());
        }
    }
    f
}

/// Outbound and ABM set-up's ICP form: saves the form's fields onto an ICP row (the one named by id, a new one for
/// "new", else the first active ICP). Fields the form doesn't show are kept.
pub async fn save_icp_fields(
    db: &PgPool,
    ws: &str,
    icp_id: Option<&str>,
    icp: &Value,
    name: &Value,
) -> Result<Value> {
    let _ = ensure_icps(db, ws).await;
    let cur = match icp_id {
        Some("new") => None,
        Some(id) => icp_by_id(db, ws, id).await?,
        None => resolve_icp(db, ws, None).await?,
    };
    if icp_id.is_some_and(|x| x != "new") && cur.is_none() {
        return say("ICP not found");
    }
    let mut fields = cur
        .as_ref()
        .and_then(|c| c["fields"].as_object().cloned())
        .unwrap_or_default();
    if let Some(o) = icp.as_object() {
        for (k, v) in o {
            fields.insert(k.clone(), v.clone());
        }
    }
    let mut nm = st(name);
    if nm.is_empty() {
        nm = cur.as_ref().map(|c| s(&c["name"])).unwrap_or_default();
    }
    if nm.is_empty() {
        let titles = icp["titles"].as_array().cloned().unwrap_or_default();
        nm = short_icp_name(&titles, icp.get("employees_min"), icp.get("employees_max"));
    }
    let mut row = json!({ "name": nm, "fields": fields });
    if let Some(c) = &cur {
        row["id"] = c["id"].clone();
    }
    save_icp_row(db, ws, &row).await
}

/// The setup chat's "Looks right": each card saved as an ICP row (updated by id when it has one), in the order shown,
/// ahead of any older ICPs, so the first card is the one mirrored to Settings. The ids in card order.
pub async fn save_setup_icps(
    db: &PgPool,
    ws: &str,
    cards: &Value,
    offer: Option<&str>,
) -> Result<Vec<String>> {
    let list: Vec<&Value> = cards
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|c| !st(&c["name"]).is_empty() || has_items(c.get("titles")))
                .take(12)
                .collect()
        })
        .unwrap_or_default();
    if list.is_empty() {
        return say("Add at least one ICP");
    }
    let mut ids = vec![];
    for c in list {
        let had = match c.get("id").filter(|v| js::truthy(v)) {
            Some(id) => icp_by_id(db, ws, &s(id)).await?,
            None => None,
        };
        let had_offer = had.as_ref().map(|h| s(&h["fields"]["offer"]));
        let had_offer = had
            .as_ref()
            .filter(|h| !h["fields"]["offer"].is_null())
            .and(had_offer);
        let mut fields = had
            .as_ref()
            .and_then(|h| h["fields"].as_object().cloned())
            .unwrap_or_default();
        for (k, v) in fields_from_draft(c, offer.or(had_offer.as_deref())) {
            fields.insert(k, v);
        }
        // Cleared in the card: cleared here too.
        for k in ["titles", "countries", "industries"] {
            if !has_items(c.get(k)) {
                fields.shift_remove(k);
            }
        }
        if c.get("employees_min").is_none() {
            fields.shift_remove("employees_min");
            fields.shift_remove("employees_max");
        }
        let mut name = st(&c["name"]);
        if name.is_empty() {
            let titles = c["titles"].as_array().cloned().unwrap_or_default();
            name = short_icp_name(&titles, c.get("employees_min"), c.get("employees_max"));
        }
        let mut row = json!({ "name": name, "fields": fields });
        if let Some(h) = &had {
            row["id"] = h["id"].clone();
        }
        let saved = save_icp_row(db, ws, &row).await?;
        ids.push(s(&saved["id"]));
    }
    let mut tx = db.begin().await?;
    let rest: Vec<String> = sqlx::query_scalar("select id::text from outbound_icps where workspace_id::text = $1 and not (id::text = any($2)) order by position, created_at")
        .bind(ws)
        .bind(&ids)
        .fetch_all(&mut *tx)
        .await?;
    for (i, id) in ids.iter().chain(rest.iter()).enumerate() {
        sqlx::query("update outbound_icps set position = $3, archived = case when id::text = any($4) then false else archived end where id::text = $1 and workspace_id::text = $2")
            .bind(id)
            .bind(ws)
            .bind(i as i32)
            .bind(&ids)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    mirror_primary(db, ws).await?;
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_names_say_who_and_size() {
        let t = [json!("Legal ops"), json!("Founders"), json!("CEO")];
        assert_eq!(
            short_icp_name(&t, Some(&json!(201)), None),
            "Legal ops and Founders, mid-market"
        );
        assert_eq!(short_icp_name(&[], None, None), "Buyers");
        assert_eq!(
            short_icp_name(&t[..1], Some(&json!(51)), Some(&json!(200))),
            "Legal ops, 51–200 people"
        );
        assert_eq!(
            short_icp_name(&t[..1], Some(&json!(1)), Some(&json!(10))),
            "Legal ops, small companies"
        );
    }
}
