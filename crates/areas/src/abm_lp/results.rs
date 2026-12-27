//! Results per version of a landing page (Node `pipeline/abm-lp/results.ts`): one aggregated query per (page, range) on
//! abm_lp_views, one more for CRM deals, meetings and bookings when the page has target companies, cached in memory for
//! 5 minutes. The math is `gtm_lp_render::results`; meetings and deal matching are `results_more`.

use super::base::{js_str, truthy};
use super::{Lp, R, iso};
use gtm_lp_render::results_more::{
    Matcher, account_matcher, booking_matcher, meeting_label, read_to,
};
use serde_json::{Map, Value, json};
use sqlx::Row;

const TTL_MS: i64 = 5 * 60_000;
pub const CRM_SOURCES: [&str; 4] = ["hubspot", "zoho_crm", "salesforce", "pipedrive"];

/// `?range=` → 7 | 30 | 90 (default 30).
pub fn range_of(s: Option<&str>) -> i64 {
    let n = super::pages::js_number(&json!(s.unwrap_or("")));
    let n = if s.is_none() { 0.0 } else { n };
    if gtm_lp_render::results::RANGES
        .iter()
        .any(|r| *r as f64 == n)
    {
        n as i64
    } else {
        30
    }
}
fn pg_iso(v: &Value) -> Value {
    v.as_str()
        .and_then(|s| {
            chrono::DateTime::parse_from_rfc3339(s)
                .ok()
                .or_else(|| chrono::DateTime::parse_from_str(s, "%Y-%m-%dT%H:%M:%S%.f%#z").ok())
        })
        .map_or(Value::Null, |d| json!(iso(d.with_timezone(&chrono::Utc))))
}
/// The one query: everything the Results screen needs from abm_lp_views for one page and window.
pub async fn aggregate_views(
    lp: &Lp,
    company: &str,
    page_id: &str,
    from: chrono::DateTime<chrono::Utc>,
    to: chrono::DateTime<chrono::Utc>,
) -> R<Value> {
    let r = sqlx::query(
        "
    with v as (
      select id, version_id, holdout, would_be, account_id, visitor, kind, at, reach, seen, booked from abm_lp_views
      where company_id = $1 and page_id = $2 and at >= $3 and at < $4
    ), by_version as (
      select version_id, holdout, would_be,
        count(distinct coalesce(visitor, 'r' || id)) filter (where kind = 'view')::int as visitors,
        count(*) filter (where kind = 'view')::int as views,
        count(*) filter (where kind = 'form')::int as fills
      from v where kind <> 'depth' group by 1, 2, 3
    ), by_account as (
      select account_id, min(at) filter (where kind = 'view') as first_view, coalesce(max(at) filter (where kind <> 'depth'), max(at)) as last_at,
        count(*) filter (where kind = 'view')::int as views, count(*) filter (where kind = 'form')::int as fills,
        coalesce((array_agg(version_id order by at desc) filter (where kind <> 'depth'))[1], (array_agg(version_id order by at desc))[1]) as version_id,
        coalesce((array_agg(json_build_array(extract(epoch from at)::bigint, kind, version_id) order by at desc) filter (where kind <> 'depth'))[1:30], '{}') as events,
        (array_agg(reach order by at desc) filter (where kind = 'depth' and reach is not null))[1:50] as reaches,
        (array_agg(to_jsonb(seen) order by at desc) filter (where kind = 'depth' and seen is not null))[1:20] as seens,
        min(at) filter (where kind = 'depth' and booked) as clicked_at
      from v where account_id is not null group by 1 order by 3 desc limit 500
    )
    select (select json_agg(b) from by_version b) as versions,
      (select count(distinct coalesce(visitor, 'r' || id)) from v where kind = 'view') as total,
      (select json_agg(a) from by_account a) as companies",
    )
    .bind(company)
    .bind(page_id)
    .bind(from)
    .bind(to)
    .fetch_one(&lp.db)
    .await?;
    let versions: Option<Value> = r.get("versions");
    let total: Option<i64> = r.get("total");
    let companies: Option<Value> = r.get("companies");
    let rows: Vec<Value> = versions
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default();
    let companies: Vec<Value> = companies
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .map(|mut c| {
            c["first_view"] = pg_iso(&c["first_view"]);
            c["last_at"] = pg_iso(&c["last_at"]);
            c["clicked_at"] = pg_iso(&c["clicked_at"]);
            c
        })
        .collect();
    Ok(json!({ "rows": rows, "totalVisitors": total.unwrap_or(0), "companies": companies }))
}

/// No CRM facts.
pub fn no_facts() -> Value {
    json!({ "crm": false, "deals": [], "meetings": [], "bookings": [] })
}
/// ONE query: is a CRM synced; deals and CRM meetings created in the window with their company; calendar bookings in the
/// window. Empty when the workspace isn't a warehouse workspace (Node `crmFacts`).
pub async fn crm_facts(
    lp: &Lp,
    company: &str,
    from: chrono::DateTime<chrono::Utc>,
    to: chrono::DateTime<chrono::Utc>,
) -> Value {
    if uuid::Uuid::parse_str(company).is_err() || company.len() != 36 {
        return no_facts();
    }
    let r = sqlx::query(
        "
    with co as (select $1::uuid as id),
    ids as (select entity_id, array_agg(source || ':' || external_id) as ids from wh.identity where company_id = (select id from co) group by 1)
    select exists (select 1 from wh.sources where company_id = (select id from co) and source = any($4::text[]) and enabled) as crm,
      (select json_agg(x) from (
        select d.amount::float8 as amount, upper(d.currency) as currency, extract(epoch from d.created_at)::bigint as t, (d.closed_at is not null and d.won is false) as lost,
          e.key, e.attrs->>'name' as name, ids.ids
        from wh.deals d join entities e on e.id = d.account_id and e.workspace_id = (select id from co) left join ids on ids.entity_id = e.id
        where d.company_id = (select id from co) and d.created_at >= $2 and d.created_at < $3 limit 5000) x) as deals,
      (select json_agg(x) from (
        select extract(epoch from min(ev.at))::bigint as t, e.key, e.attrs->>'name' as name, ids.ids
        from wh.events ev join entities e on e.id = ev.account_id and e.workspace_id = (select id from co) left join ids on ids.entity_id = e.id
        where ev.company_id = (select id from co) and ev.kind = 'meeting' and ev.at >= $2 and ev.at < $3 group by e.id, e.key, e.attrs, ids.ids limit 5000) x) as meetings,
      (select json_agg(x) from (
        select lower(split_part(email, '@', 2)) as dom, lower(email) as email, company, extract(epoch from created_at)::bigint as t
        from outbound_bookings where workspace_id = (select id from co) and status <> 'cancelled' /* stored value */ and created_at >= $2 and created_at < $3 limit 5000) x) as bookings",
    )
    .bind(company)
    .bind(from)
    .bind(to)
    .bind(CRM_SOURCES.map(String::from).to_vec())
    .fetch_one(&lp.db)
    .await;
    match r {
        Ok(r) => {
            let arr = |k: &str| {
                r.try_get::<Option<Value>, _>(k)
                    .ok()
                    .flatten()
                    .unwrap_or(json!([]))
            };
            json!({ "crm": r.try_get::<Option<bool>, _>("crm").ok().flatten().unwrap_or(false), "deals": arr("deals"), "meetings": arr("meetings"), "bookings": arr("bookings") })
        }
        Err(e) => {
            eprintln!("lp results crm {e}");
            no_facts()
        }
    }
}

fn parse_ms(v: &Value) -> Option<f64> {
    v.as_str()
        .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.timestamp_millis() as f64)
}
/// Each engaged company's meeting: the first after its first page view, by source (Node `meetingsOf`). `rows`:
/// `{ id, domain?, firstView, clickedAt? }`. Returns (account id, `{ source, label, at }`) in first-found order.
pub fn meetings_of(
    rows: &[Value],
    facts: &Value,
    matcher: &Matcher,
    booked: Option<&Matcher>,
) -> Vec<(String, Value)> {
    let first: std::collections::HashMap<String, f64> = rows
        .iter()
        .map(|c| {
            (
                js_str(&c["id"]),
                parse_ms(&c["firstView"]).map_or(f64::INFINITY, |m| m / 1000.0),
            )
        })
        .collect();
    let own;
    let by_booking = match booked {
        Some(b) => b,
        None => {
            own = booking_matcher(
                &rows
                    .iter()
                    .map(|c| json!({ "id": c["id"], "name": "", "domain": c["domain"] }))
                    .collect::<Vec<_>>(),
            );
            &own
        }
    };
    let mut out: Map<String, Value> = Map::new();
    let mut offer = |id: Option<String>, t: f64, source: &str| {
        let Some(id) = id else { return };
        // JS `!(t >= first)`: NaN never counts.
        if t.partial_cmp(&first.get(&id).copied().unwrap_or(f64::INFINITY))
            .is_none_or(|o| o == std::cmp::Ordering::Less)
        {
            return;
        }
        if let Some(cur) = out.get(&id)
            && parse_ms(&cur["at"]).is_some_and(|c| c <= t * 1000.0)
        {
            return;
        }
        let at = chrono::DateTime::from_timestamp_millis((t * 1000.0) as i64)
            .map(iso)
            .unwrap_or_default();
        out.insert(
            id,
            json!({ "source": source, "label": meeting_label(source), "at": at }),
        );
    };
    let id_of = |v: Value| v["id"].as_str().map(str::to_owned);
    let num = |v: &Value| super::pages::js_number(v);
    for d in facts["deals"].as_array().into_iter().flatten() {
        offer(id_of(matcher.company(d)), num(&d["t"]), "deal");
    }
    for m in facts["meetings"].as_array().into_iter().flatten() {
        offer(id_of(matcher.company(m)), num(&m["t"]), "meeting");
    }
    for b in facts["bookings"].as_array().into_iter().flatten() {
        offer(id_of(by_booking.booking(b)), num(&b["t"]), "booking");
    }
    for c in rows {
        if truthy(&c["clickedAt"])
            && let Some(ms) = parse_ms(&c["clickedAt"])
        {
            offer(Some(js_str(&c["id"])), ms / 1000.0, "click");
        }
    }
    out.into_iter().collect()
}

/// Pipeline from engaged companies (Node `pipelineOf`).
fn pipeline_of(deals: &[(Value, Option<String>)], engaged: &[String], targets: usize) -> Value {
    let ds0: Vec<&(Value, Option<String>)> = deals
        .iter()
        .filter(|(d, acc)| acc.is_some() && d["lost"] != json!(true) && !d["amount"].is_null())
        .collect();
    if ds0.is_empty() {
        return Value::Null;
    }
    let mut counts: Vec<(String, usize)> = vec![];
    for (d, _) in &ds0 {
        let c = js_str(&d["currency"]).to_uppercase();
        match counts.iter_mut().find(|x| x.0 == c) {
            Some(x) => x.1 += 1,
            None => counts.push((c, 1)),
        }
    }
    let mut best = counts[0].clone();
    for c in &counts {
        if c.1 > best.1 {
            best = c.clone();
        }
    }
    let cur = best.0;
    let ds: Vec<&&(Value, Option<String>)> = ds0
        .iter()
        .filter(|(d, _)| js_str(&d["currency"]).to_uppercase() == cur)
        .collect();
    let amt = |d: &Value| super::pages::js_number(&d["amount"]);
    let is_e = |a: &Option<String>| a.as_ref().is_some_and(|a| engaged.contains(a));
    let e: f64 = ds
        .iter()
        .filter(|(_, a)| is_e(a))
        .map(|(d, _)| amt(d))
        .sum();
    let r: f64 = ds
        .iter()
        .filter(|(_, a)| !is_e(a))
        .map(|(d, _)| amt(d))
        .sum();
    let rest_n = targets.saturating_sub(engaged.len());
    let per_e = if engaged.is_empty() {
        0.0
    } else {
        e / engaged.len() as f64
    };
    let per_r = if rest_n > 0 { r / rest_n as f64 } else { 0.0 };
    let n = super::base::jnum;
    if e > 0.0 || r > 0.0 {
        json!({ "engaged": n(e), "rest": n(r), "currency": cur, "perEngaged": n(per_e), "perRest": n(per_r), "ratio": if per_r > 0.0 && per_e > 0.0 { n(per_e / per_r) } else { Value::Null }, "deals": ds.len() })
    } else {
        Value::Null
    }
}

/// Results for one page and range, cached 5 minutes (Node `pageResults`). `accounts` is only loaded on a miss.
pub async fn page_results(
    lp: &Lp,
    company: &str,
    page: &Value,
    range: i64,
    fresh: bool,
) -> R<Value> {
    let page_id = js_str(&page["id"]);
    let vkey: Vec<String> = page["versions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| {
            format!(
                "{}:{}:{}:{}:{}",
                js_str(&v["id"]),
                js_str(&v["status"]),
                js_str(&v["name"]),
                js_str(&v["color"]),
                js_str(&v["letter"])
            )
        })
        .collect();
    let skey: Vec<String> = page["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|s| js_str(&s["id"]))
        .collect();
    let key = format!(
        "results|{company}|{page_id}|{range}|{}|{}|{}",
        js_str(&page["holdout"]),
        vkey.join(","),
        skey.join(",")
    );
    let now = chrono::Utc::now();
    if !fresh
        && let Some(hit) = lp.mem.other.lock().expect("other").get(&key)
        && now.timestamp_millis() - hit["at"].as_i64().unwrap_or(0) < TTL_MS
    {
        return Ok(hit["data"].clone());
    }
    let from = now - chrono::Duration::milliseconds(range * 86_400_000);
    let agg = aggregate_views(lp, company, &page_id, from, now).await?;
    let accounts = super::pages::accounts_of(lp, company).await?;
    let versions: Vec<Value> = page["versions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|v| json!({ "id": v["id"], "name": v["name"], "letter": v["letter"], "color": v["color"], "status": v["status"] }))
        .collect();
    let sections: Vec<Value> = page["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| !truthy(&s["hidden"]) && s["kind"] != "nav")
        .cloned()
        .collect();
    let metas: Vec<Value> = accounts
        .iter()
        .map(|a| {
            let mut m = json!({ "id": a["id"], "name": a["name"] });
            if !a["domain"].is_null() {
                m["domain"] = a["domain"].clone();
            }
            if !a["tags"]["company.logo"].is_null() {
                m["logo"] = a["tags"]["company.logo"].clone();
            }
            m
        })
        .collect();
    let facts = if accounts.is_empty() {
        no_facts()
    } else {
        crm_facts(lp, company, from, now).await
    };
    let holdout = if page["holdout"].is_null() {
        json!(gtm_lp_render::versions::DEFAULT_HOLDOUT)
    } else {
        page["holdout"].clone()
    };
    let input = json!({ "range": range, "holdout": holdout, "versions": versions, "rows": agg["rows"], "totalVisitors": agg["totalVisitors"], "companies": agg["companies"], "accounts": metas, "deals": [] });
    let mut data = gtm_lp_render::results::build_results(&input, now.timestamp_millis());
    let matcher = account_matcher(&accounts);
    let aggs: Vec<&Value> = agg["companies"]
        .as_array()
        .map(|a| a.iter().collect())
        .unwrap_or_default();
    let agg_of = |id: &Value| aggs.iter().find(|c| c["account_id"] == *id).copied();
    let mut rows: Vec<Value> = data["companyRows"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|mut c| {
            let a = agg_of(&c["id"]);
            let reaches = a
                .and_then(|a| a["reaches"].as_array().cloned())
                .unwrap_or_default();
            let seens = a
                .and_then(|a| a["seens"].as_array().cloned())
                .unwrap_or_default();
            if let (Some(o), Value::Object(x)) =
                (c.as_object_mut(), read_to(&sections, &reaches, &seens))
            {
                o.extend(x);
            }
            c
        })
        .collect();
    let engaged: Vec<Value> = rows
        .iter()
        .map(|c| {
            let mut e = c.clone();
            e["clickedAt"] = agg_of(&c["id"]).map_or(Value::Null, |a| a["clicked_at"].clone());
            e
        })
        .collect();
    let meet = meetings_of(
        &engaged,
        &facts,
        &matcher,
        Some(&booking_matcher(&accounts)),
    );
    for c in rows.iter_mut() {
        if let Some((_, m)) = meet.iter().find(|(id, _)| c["id"] == json!(id)) {
            c["meeting"] = m.clone();
        }
    }
    let mut by = Map::new();
    for (_, m) in &meet {
        let s = js_str(&m["source"]);
        let n = by.get(&s).and_then(Value::as_i64).unwrap_or(0) + 1;
        by.insert(s, json!(n));
    }
    let deals: Vec<(Value, Option<String>)> = facts["deals"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|d| {
            (
                d.clone(),
                matcher.company(d)["id"].as_str().map(str::to_owned),
            )
        })
        .collect();
    let row_ids: Vec<String> = rows.iter().map(|c| js_str(&c["id"])).collect();
    let pipeline = pipeline_of(&deals, &row_ids, accounts.len());
    let fills = rows.iter().filter(|c| truthy(&c["booked"])).count();
    data["pipeline"] = pipeline;
    data["companyRows"] = json!(rows);
    data["meetings"] = json!({ "crm": facts["crm"], "n": meet.len(), "by": by, "fills": fills });
    let mut o = lp.mem.other.lock().expect("other");
    o.insert(key, json!({ "at": now.timestamp_millis(), "data": data }));
    let n = o.keys().filter(|k| k.starts_with("results|")).count();
    if n > 300
        && let Some(k) = o.keys().find(|k| k.starts_with("results|")).cloned()
    {
        o.remove(&k);
    }
    Ok(data)
}
