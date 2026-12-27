//! Send reviewed rows to the customer's sequencer (Node `engine/send.ts`): reviewRows and sendRows. Only the person
//! does this, from Review. Lives with Outbound because it reads Outbound's lists, plans and one-message guard.
//! `newCampaign` / `startCampaign` need the sender adapter (Outbound part 2).

use super::{Result, s, say};
use crate::plays::destinations as D;
use crate::toolkit::js;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};

/// The review list: each ready row with its contact, email and first line.
pub async fn review_rows(db: &PgPool, table: &str) -> Result<Vec<Value>> {
    let cols = gtm_engine::tables::get_columns(db, table).await?;
    let ids = gtm_engine::report::sendable_rows(db, table).await?;
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let cells: Vec<(String, String, String, Value)> = sqlx::query_as(
        "select c.row_id::text, col.key, col.kind, coalesce(c.value, 'null'::jsonb) from cells c join columns col on col.id = c.column_id
          where c.row_id = any($1) and c.status = 'done'",
    )
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let line = cols.iter().find(|c| c.kind == "ai").map(|c| c.key.clone());
    let mut by: HashMap<String, Vec<&(String, String, String, Value)>> = HashMap::new();
    for c in &cells {
        by.entry(c.0.clone()).or_default().push(c);
    }
    Ok(ids
        .iter()
        .map(|id| {
            let id = id.to_string();
            let mine = by.get(&id).cloned().unwrap_or_default();
            let get = |k: &str| mine.iter().find(|c| c.1 == k).map(|c| &c.3);
            let display = |k: &str| {
                get(k)
                    .map(|v| &v["display"])
                    .filter(|v| !v.is_null())
                    .map_or_else(String::new, s)
            };
            let person = mine
                .iter()
                .map(|c| &c.3["data"])
                .find(|d| js::truthy(&d["name"]) && js::truthy(&d["title"]));
            let em = mine
                .iter()
                .find(|c| c.2 == "waterfall" && js::truthy(&c.3["data"]["email"]))
                .map(|c| &c.3["data"]);
            let mut o = Map::new();
            o.insert("row_id".into(), json!(id));
            o.insert("company".into(), json!(display("company")));
            o.insert("domain".into(), json!(display("domain")));
            o.insert(
                "name".into(),
                person.map_or(json!(""), |p| p["name"].clone()),
            );
            o.insert(
                "title".into(),
                person.map_or(json!(""), |p| p["title"].clone()),
            );
            if let Some(em) = em {
                o.insert("email".into(), em["email"].clone());
                let status = if em["verified"] == "valid" {
                    "verified"
                } else if js::truthy(&em["verified"]) {
                    "risky"
                } else {
                    "found"
                };
                o.insert("email_status".into(), json!(status));
                let tried = em["tried"].as_array().map_or(0, |t| {
                    t.iter().filter(|x| !s(x).starts_with("verify")).count()
                });
                o.insert(
                    "email_sources".into(),
                    json!(if tried == 0 { 1 } else { tried }),
                );
                let chain: Vec<gtm_providers::names::ChainStep> = em["chain"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|c| gtm_providers::names::ChainStep {
                        provider: c["provider"].as_str().map(str::to_owned),
                        result: js::tpl(&c["result"]),
                        verify: js::truthy(&c["verify"]),
                    })
                    .collect();
                o.insert(
                    "email_chain".into(),
                    json!(gtm_providers::names::chain_text(&chain)),
                );
                if js::truthy(&em["generic"]) {
                    o.insert("no_greeting".into(), json!(true));
                }
            }
            o.insert(
                "first_line".into(),
                json!(line.as_deref().map_or_else(String::new, display)),
            );
            Value::Object(o)
        })
        .collect())
}

/// Send what the person approved: `picked` is `[{row_id, first_line, email?: {subject, body, followup}}]`.
pub async fn send_rows(
    db: &PgPool,
    ws: &str,
    table: &str,
    app: &str,
    campaign: &Value,
    picked: &[Value],
) -> Result<Value> {
    let Some(dest) = D::list_destinations(db, ws)
        .await
        .into_iter()
        .find(|d| d.app == app)
    else {
        return say(format!("{} isn't connected", D::app_name(app)));
    };
    let ready: HashMap<String, Value> = review_rows(db, table)
        .await?
        .into_iter()
        .map(|r| (s(&r["row_id"]), r))
        .collect();
    let mut rows: Vec<Value> = picked
        .iter()
        .filter_map(|p| {
            let mut r = ready.get(&s(&p["row_id"]))?.clone();
            r["first_line"] = json!(js::trim(&s(&p["first_line"])));
            r["full"] = p["email"].clone();
            Some(r)
        })
        .collect();
    if rows.is_empty() {
        return say("Nothing to send");
    }
    let ids: Vec<String> = rows.iter().map(|r| s(&r["row_id"])).collect();
    let full_rows: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('row_id', e.row_id, 'plan_id', e.plan_id, 'variant', e.variant, 'subject', e.subject, 'body', e.body, 'followup', e.followup, 'status', e.status, 'checks', e.checks)
           from outbound_emails e join campaign_plans p on p.id = e.plan_id where e.row_id::text = any($1) and p.status = 'approved'",
    )
    .bind(&ids)
    .fetch_all(db)
    .await?;
    let mut full: HashMap<String, Value> = full_rows
        .into_iter()
        .map(|r| (s(&r["row_id"]), r))
        .collect();
    let mut needs_edit = 0;
    if !full.is_empty() {
        let mut kept = vec![];
        for r in rows {
            let id = s(&r["row_id"]);
            let Some(f) = full.get_mut(&id) else {
                kept.push(r);
                continue;
            };
            if f["status"] != "ready" {
                needs_edit += 1;
                continue;
            }
            let mut checks = f["checks"].clone();
            if r["full"].is_object() {
                checks = super::campaign::save_email_edit(db, ws, &id, &r["full"]).await?["checks"]
                    .clone();
                for k in ["subject", "body", "followup"] {
                    f[k] = json!(js::trim(&s(&r["full"][k])));
                }
            }
            if checks
                .as_array()
                .is_some_and(|c| c.iter().any(|c| c["level"] == "block"))
            {
                needs_edit += 1;
                continue;
            }
            kept.push(r);
        }
        rows = kept;
        if rows.is_empty() {
            return say(format!(
                "Nothing to send: {needs_edit} need an edit first (red tags)"
            ));
        }
    }
    // Save the person's edits to the first line before anything leaves.
    let cols = gtm_engine::tables::get_columns(db, table).await?;
    if let Some(line) = cols.iter().find(|c| c.kind == "ai") {
        let mut tx = db.begin().await?;
        for r in &rows {
            sqlx::query(
                "update cells set value = jsonb_build_object('display', $3::text, 'data', jsonb_build_object('text', $3::text, 'edited', true)), updated_at = now()
                  where row_id::text = $1 and column_id = $2 and value->>'display' is distinct from $3::text",
            )
            .bind(s(&r["row_id"]))
            .bind(line.id)
            .bind(s(&r["first_line"]))
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
    }
    // Never twice, never to never-contact. Each skip is counted and said.
    let blocked = super::settings::excluded_domains(db, ws).await?;
    let from: Option<String> =
        sqlx::query_scalar("select brief->'circle_back'->>'from' from tables where id::text = $1")
            .bind(table)
            .fetch_optional(db)
            .await?
            .flatten();
    let lows: Vec<String> = rows.iter().map(|r| s(&r["email"]).to_lowercase()).collect();
    let already: HashSet<String> = sqlx::query_scalar::<_, String>(
        "select lower(s.email) from sends s join tables t on t.id = s.table_id where t.workspace_id::text = $1 and lower(s.email) = any($2) and s.table_id::text is distinct from $3",
    )
    .bind(ws)
    .bind(&lows)
    .bind(&from)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();
    let row_ids: Vec<String> = rows.iter().map(|r| s(&r["row_id"])).collect();
    let segs = super::r#loop::segments_for(db, table, &row_ids).await?;
    let paused = super::r#loop::paused_refs(db, ws).await?;
    let play_stopped = sqlx::query_scalar::<_, i32>(
        "select 1 from tables t join play_runs r on r.id = t.play_run_id join plays p on p.id = r.play_id where t.id::text = $1 and p.status = 'paused'",
    )
    .bind(table)
    .fetch_optional(db)
    .await?
    .is_some();
    let threads = super::onemessage::threads_for(
        db,
        ws,
        &rows.iter().map(|r| s(&r["email"])).collect::<Vec<_>>(),
        None,
    )
    .await?;
    let (mut already_n, mut never_n, mut seg_paused, mut play_paused, mut in_thread) =
        (0, 0, 0, 0, 0);
    let mut go: Vec<Value> = vec![];
    for r in rows {
        let em = s(&r["email"]).to_lowercase();
        if already.contains(&em) {
            already_n += 1;
            continue;
        }
        if blocked.contains(&em)
            || blocked.contains(&s(&r["domain"]).to_lowercase())
            || blocked.contains(em.split('@').nth(1).unwrap_or(""))
        {
            never_n += 1;
            continue;
        }
        if play_stopped {
            play_paused += 1;
            continue;
        }
        if segs
            .get(&s(&r["row_id"]))
            .is_some_and(|sg| paused.contains(&sg.1))
        {
            seg_paused += 1;
            continue;
        }
        if threads.contains_key(&em) {
            in_thread += 1;
            continue;
        }
        go.push(r);
    }
    // Emails checked longer ago than the re-check age are checked again now; any that no longer pass stay back.
    let prefs: Option<Value> =
        sqlx::query_scalar("select prefs from outbound_waterfall where workspace_id::text = $1")
            .bind(ws)
            .fetch_optional(db)
            .await?;
    let prefs = prefs.unwrap_or_default();
    let days = js::round(prefs.get("recheck_days").map_or(30., js::to_number));
    let days = if days.is_finite() {
        days.clamp(1., 365.)
    } else {
        30.
    };
    const VERIFIERS: [&str; 8] = [
        "millionverifier",
        "trykitt",
        "dropleads",
        "enrow",
        "bounceban",
        "anymailfinder",
        "leadmagic",
        "zerobounce",
    ];
    let verifier = prefs["verifier"]
        .as_str()
        .filter(|v| VERIFIERS.contains(v))
        .unwrap_or("millionverifier")
        .to_owned();
    let go_ids: Vec<String> = go.iter().map(|r| s(&r["row_id"])).collect();
    let old: HashSet<String> = sqlx::query_scalar::<_, String>(
        "select c.row_id::text from cells c join columns col on col.id = c.column_id where c.row_id::text = any($1) and col.kind = 'waterfall' and c.status = 'done'
           and c.updated_at < now() - make_interval(secs => $2)",
    )
    .bind(&go_ids)
    .bind(days * 86_400.)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();
    let mut stale = 0;
    if !old.is_empty() {
        let mut fresh = vec![];
        for r in go {
            let id = s(&r["row_id"]);
            if old.contains(&id) {
                let v = super::call_op(
                    db,
                    ws,
                    "email.verify.via",
                    &json!({ "provider": verifier, "email": r["email"] }),
                    Some(&id),
                    "recheck",
                )
                .await?;
                if !(v.kind == "hit" && v.data.as_ref().is_some_and(|d| d["status"] == "valid")) {
                    stale += 1;
                    continue;
                }
            }
            fresh.push(r);
        }
        go = fresh;
    }
    let mut skipped =
        json!({ "already_emailed": already_n, "never_contact": never_n, "no_longer_valid": stale });
    if seg_paused > 0 {
        skipped["segment_paused"] = json!(seg_paused);
    }
    if play_paused > 0 {
        skipped["play_paused"] = json!(play_paused);
    }
    if in_thread > 0 {
        skipped["in_thread"] = json!(in_thread);
    }
    if go.is_empty() {
        let why: Vec<String> = [
            (already_n > 0).then(|| format!("{already_n} already emailed")),
            (never_n > 0).then(|| format!("{never_n} on your never-contact list")),
            (play_paused > 0).then(|| "the play is paused".to_owned()),
            (seg_paused > 0).then(|| format!("{seg_paused} in a paused segment")),
            (in_thread > 0).then(|| format!("{in_thread} already in a reply thread")),
            (stale > 0).then(|| format!("{stale} no longer pass the email check")),
        ]
        .into_iter()
        .flatten()
        .collect();
        return say(format!("Nothing new to send: {}", why.join(", ")));
    }
    let leads: Vec<Value> = go
        .iter()
        .map(|r| {
            let name = s(&r["name"]);
            let mut parts = name.split(' ');
            let first = parts.next().unwrap_or("").to_owned();
            let rest = parts.collect::<Vec<_>>().join(" ");
            let mut l = Map::new();
            l.insert("email".into(), r["email"].clone());
            let mut opt = |k: &str, v: String| {
                if !v.is_empty() {
                    l.insert(k.into(), json!(v));
                }
            };
            opt("first_name", first);
            opt("last_name", rest);
            opt("company_name", s(&r["company"]));
            opt("website", s(&r["domain"]));
            opt("job_title", s(&r["title"]));
            opt("first_line", s(&r["first_line"]));
            if let Some(f) = full.get(&s(&r["row_id"])) {
                l.insert("custom".into(), json!({ "subject": f["subject"], "body": f["body"], "followup": f["followup"], "variant": f["variant"] }));
            }
            Value::Object(l)
        })
        .collect();
    let cid = s(&campaign["id"]);
    let cname = campaign["name"].clone();
    let out = super::goes::push(
        db,
        &dest,
        &cid,
        &leads,
        &format!("table:{table}"),
        &gtm_db::effects::Who::approval(None, "review"),
        &format!(
            "{} people to “{}” in {}",
            leads.len(),
            js::tpl(&cname),
            D::app_name(app)
        ),
    )
    .await?;
    let took: Vec<&Value> = match &out.ids {
        Some(ids) => go
            .iter()
            .filter(|r| ids.contains_key(&s(&r["email"]).to_lowercase()))
            .collect(),
        None => go.iter().collect(),
    };
    let mut tx = db.begin().await?;
    for r in &took {
        let f = full.get(&s(&r["row_id"]));
        let sg = segs.get(&s(&r["row_id"]));
        let lead = out
            .ids
            .as_ref()
            .and_then(|ids| ids.get(&s(&r["email"]).to_lowercase()).cloned());
        let fv = |k: &str| {
            f.map(|f| f[k].clone())
                .filter(|v| !v.is_null())
                .map(|v| s(&v))
        };
        sqlx::query(
            "insert into sends (table_id, row_id, app, campaign_id, campaign_name, email, first_line, external_lead_id, workspace_id, subject, body, followup, variant, plan_id, segment, segment_ref)
             values ($1::uuid,$2::uuid,$3,$4,$5,$6,$7,$8,$9::uuid,$10,$11,$12,$13,$14::uuid,$15,$16) on conflict do nothing",
        )
        .bind(table)
        .bind(s(&r["row_id"]))
        .bind(app)
        .bind(&cid)
        .bind(cname.as_str())
        .bind(s(&r["email"]))
        .bind(s(&r["first_line"]))
        .bind(lead)
        .bind(ws)
        .bind(fv("subject"))
        .bind(fv("body"))
        .bind(fv("followup"))
        .bind(fv("variant"))
        .bind(fv("plan_id"))
        .bind(sg.map(|x| x.0.clone()))
        .bind(sg.map(|x| x.1.clone()))
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    let theirs = out.skipped.map_or(0, |k| k.iter().sum::<usize>());
    let total =
        already_n + never_n + seg_paused + play_paused + in_thread + stale + theirs + needs_edit;
    let active = D::list_campaigns(db, &dest)
        .await
        .ok()
        .and_then(|cs| cs.into_iter().find(|c| s(&c["id"]) == cid))
        .and_then(|c| c["active"].as_bool());
    let note = format!(
        "Sent {} to {}, campaign “{}”{}{}.",
        out.added,
        D::app_name(app),
        js::tpl(&cname),
        if total > 0 {
            format!(" · {total} skipped")
        } else {
            String::new()
        },
        if active == Some(false) {
            " · the campaign is paused"
        } else {
            ""
        }
    );
    let thread: Option<uuid::Uuid> = sqlx::query_scalar(
        "select id from agent_threads where table_id::text = $1 order by created_at desc limit 1",
    )
    .bind(table)
    .fetch_optional(db)
    .await?;
    if let Some(t) = thread {
        sqlx::query(
            "insert into agent_messages (thread_id, role, content) values ($1, 'assistant', $2)",
        )
        .bind(t)
        .bind(json!([{ "type": "text", "text": note }]))
        .execute(db)
        .await?;
    }
    skipped["in_tool"] = json!(theirs);
    if !full.is_empty() {
        skipped["needs_edit"] = json!(needs_edit);
    }
    let mut res = json!({ "sent": out.added, "skipped": skipped });
    if let Some(a) = active {
        res["campaign_active"] = json!(a);
    }
    Ok(res)
}

/// What was sent per row: "Smartlead · Q4 outbound".
pub async fn sent_by_row(db: &PgPool, table: &str) -> Result<Map<String, Value>> {
    let rows: Vec<(String, String, Option<String>)> = sqlx::query_as("select row_id::text, app, campaign_name from sends where table_id::text = $1 order by created_at")
        .bind(table)
        .fetch_all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|(r, app, c)| {
            let name = match app.as_str() {
                "smartlead" | "instantly" => D::app_name(&app).to_owned(),
                _ => app.clone(),
            };
            (r, json!(format!("{name} · {}", c.unwrap_or_default())))
        })
        .collect())
}

/// Makes a campaign in the customer's own sending tool (Instantly today), on its healthy, non-reserve mailboxes.
pub async fn new_campaign(db: &PgPool, ws: &str, app: &str, name: &str) -> Result<Value> {
    let label = D::app_name(app);
    let native = D::list_destinations(db, ws)
        .await
        .into_iter()
        .any(|d| d.app == app && d.native);
    if !native {
        return say(format!("Make the campaign in {label}"));
    }
    let Some(snd) = super::sender::sender_for(db, ws, "instantly").await? else {
        return say(format!("{label} isn't connected"));
    };
    let reserve: HashSet<String> = sqlx::query_scalar(
        "select unnest(reserve) from outbound_ramp where workspace_id::text = $1",
    )
    .bind(ws)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();
    let boxes: Vec<String> = snd
        .mailboxes()
        .await?
        .into_iter()
        .filter(|m| m.status == "Active" && !reserve.contains(&m.email))
        .map(|m| m.email)
        .collect();
    if boxes.is_empty() {
        return say(format!("No healthy mailboxes in {label} yet"));
    }
    let clean = js::slice(js::trim(name), 120);
    let clean = if clean.is_empty() {
        "Outbound".to_owned()
    } else {
        clean
    };
    let hours = super::rules::send_hours(db, ws).await?;
    let spec = hours.on(super::sender::CampaignSpec {
        name: clean.clone(),
        mailboxes: boxes,
        unsubscribe_header: true,
        ..Default::default()
    });
    let (id, _) = super::goes::make_campaign(
        db,
        ws,
        &snd,
        &format!("name:{clean}"),
        &gtm_db::effects::Who::approval(None, "new campaign"),
        &spec,
        None,
    )
    .await?;
    sqlx::query("insert into outbound_campaigns (workspace_id, app, external_id, name, settings) values ($1::uuid,$2,$3,$4,$5) on conflict (workspace_id, app, external_id) do update set name = excluded.name")
        .bind(ws)
        .bind(app)
        .bind(&id)
        .bind(&clean)
        .bind(spec.json())
        .execute(db)
        .await?;
    Ok(json!({ "id": id, "name": clean }))
}

/// Starts (or resumes) a campaign in the customer's tool, after the person saw the push count.
pub async fn start_campaign(db: &PgPool, ws: &str, app: &str, campaign: &str) -> Result<Value> {
    let label = D::app_name(app);
    let native = D::list_destinations(db, ws)
        .await
        .into_iter()
        .any(|d| d.app == app && d.native);
    if !native {
        return say(format!("Start it in {label}"));
    }
    let Some(snd) = super::sender::sender_for(db, ws, "instantly").await? else {
        return say(format!("{label} isn't connected"));
    };
    super::goes::switch(
        db,
        ws,
        &snd,
        campaign,
        true,
        None,
        &gtm_db::effects::Who::approval(None, "start"),
        "Started by a person",
    )
    .await?;
    Ok(json!({ "started": true }))
}
