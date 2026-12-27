//! What the Outbound screens read (Node `outbound/views.ts`): Home's "Needs you" and "This week", the Review inbox
//! across every play, Results by week, and one account's or person's page. Customer-facing: no costs or suppliers.

use super::metrics::{self as M, Numbers};
use super::settings::{APPS, excluded_domains, get_settings, is_connected, writer_connected};
use super::{Result, s};
use crate::plays::destinations as D;
use crate::toolkit::js;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};

const WEEK_MS: i64 = 7 * 86_400_000;

/// Why this person is here, in one line: the signal or the fit reason.
pub fn why_here(cells: &Map<String, Value>) -> String {
    let g = |k: &str| cells.get(k).cloned().unwrap_or(Value::Null);
    let mut parts: Vec<String> = vec![];
    let hiring = g("hiring");
    if js::truthy(&hiring["title"]) {
        let t = js::string(&hiring["title"]);
        let an = t.chars().next().is_some_and(|c| "aeiouAEIOU".contains(c));
        parts.push(format!(
            "Hiring {} {}{}",
            if an { "an" } else { "a" },
            t.to_lowercase(),
            if js::truthy(&hiring["posted"]) {
                format!(", posted {}", js::tpl(&hiring["posted"]))
            } else {
                String::new()
            }
        ));
    }
    let funding = g("funding");
    if js::truthy(&funding["round"]) {
        parts.push(format!(
            "Raised {}{}",
            js::tpl(&funding["round"]),
            if js::truthy(&funding["date"]) {
                format!(" ({})", js::tpl(&funding["date"]))
            } else {
                String::new()
            }
        ));
    }
    let news = g("news");
    if js::truthy(&news["title"]) {
        parts.push(js::tpl(&news["title"]));
    }
    let job = g("job");
    if js::truthy(&job["changed"]) {
        parts.push(format!("Moved to {}", js::tpl(&job["new_company"])));
    }
    let fit = g("fit");
    if parts.is_empty() && js::truthy(&fit["reason"]) {
        parts.push(js::tpl(&fit["reason"]));
    }
    let about = g("about");
    if js::truthy(&about["answer"]) || about.is_string() {
        let a = if about["answer"].is_null() {
            &about
        } else {
            &about["answer"]
        };
        parts.push(js::string(a));
    }
    parts.join(" · ")
}

/// Tables whose messages wait for review: live play runs and hand-built tables, newest first (tests never send).
async fn review_tables(db: &PgPool, ws: &str) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar(
        "select to_jsonb(x) from (select t.id as table_id, t.name as table_name, t.created_at, r.id as run_id, p.id as play_id, p.name as play_name, p.live_spec
           from tables t left join play_runs r on r.id = t.play_run_id left join plays p on p.id = r.play_id
          where t.workspace_id::text = $1 and (r.id is null or not r.test) order by t.created_at desc limit 60) x",
    )
    .bind(ws)
    .fetch_all(db)
    .await?)
}

struct Held {
    kind: &'static str,
    key: String,
    name: String,
    why: String,
    can_undo: bool,
    rows: Vec<Value>,
}

pub async fn review_inbox(db: &PgPool, ws: &str) -> Result<Value> {
    let skipped: HashSet<String> = sqlx::query_scalar::<_, String>(
        "select row_id::text from skips s join rows r on r.id = s.row_id join tables t on t.id = r.table_id where t.workspace_id::text = $1",
    )
    .bind(ws)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();
    let blocked = excluded_domains(db, ws).await?;
    let dests = D::list_destinations(db, ws).await;
    let mut campaigns: HashMap<String, Vec<Value>> = HashMap::new();
    for d in &dests {
        campaigns.insert(
            d.app.clone(),
            D::list_campaigns(db, d).await.unwrap_or_default(),
        );
    }
    let ours: HashSet<String> = sqlx::query_scalar::<_, String>(
        "select external_id from outbound_campaigns where workspace_id::text = $1",
    )
    .bind(ws)
    .fetch_all(db)
    .await?
    .into_iter()
    .collect();
    let mut plans: HashMap<String, Option<(Value, Value)>> = HashMap::new();
    let mut seen: HashSet<String> = HashSet::new();
    let person_key = |r: &Value| {
        let e = s(&r["email"]);
        if e.is_empty() {
            format!("{}|{}", s(&r["name"]), s(&r["company"]))
        } else {
            e
        }
        .to_lowercase()
    };
    let holds = super::r#loop::paused_holds(db, ws).await?;
    let mut held_order: Vec<String> = vec![];
    let mut held: HashMap<String, Held> = HashMap::new();
    let mut hold =
        |kind: &'static str, key: &str, h: &super::r#loop::Hold, rs: &[Value]| {
            let id = format!("{kind}:{key}");
            if !held.contains_key(&id) {
                held_order.push(id.clone());
            }
            let g = held.entry(id).or_insert_with(|| Held {
                kind,
                key: key.into(),
                name: h.name.clone(),
                why: h.why.clone(),
                can_undo: h.card_id.is_some(),
                rows: vec![],
            });
            g.rows.extend(rs.iter().map(
                |r| json!({ "row_id": r["row_id"], "name": r["name"], "company": r["company"] }),
            ));
        };
    let mut groups: Vec<Value> = vec![];
    let mut waiting = 0;
    for t in review_tables(db, ws).await? {
        let Some(play) = t["play_id"].as_str().map(str::to_owned) else {
            continue;
        };
        let spec = &t["live_spec"];
        if !spec.is_null() {
            let has_ai = spec["columns"]
                .as_array()
                .is_some_and(|c| c.iter().any(|c| c["kind"] == "ai"));
            let has_dest = spec["destinations"]
                .as_array()
                .is_some_and(|d| !d.is_empty());
            if !has_ai && !has_dest {
                continue;
            }
        }
        let table = s(&t["table_id"]);
        let mut rows: Vec<Value> = super::send::review_rows(db, &table)
            .await?
            .into_iter()
            .filter(|r| {
                let k = person_key(r);
                if skipped.contains(&s(&r["row_id"]))
                    || blocked.contains(&s(&r["email"]).to_lowercase())
                    || blocked.contains(&s(&r["domain"]).to_lowercase())
                    || seen.contains(&k)
                {
                    return false;
                }
                seen.insert(k);
                true
            })
            .collect();
        if rows.is_empty() {
            continue;
        }
        if let Some(hp) = holds.plays.get(&play) {
            hold("play", &play, hp, &rows);
            continue;
        }
        if !holds.segs.is_empty() {
            let segs = super::r#loop::segments_for(
                db,
                &table,
                &rows.iter().map(|r| s(&r["row_id"])).collect::<Vec<_>>(),
            )
            .await?;
            let mut keep = vec![];
            for r in rows {
                match segs
                    .get(&s(&r["row_id"]))
                    .and_then(|sg| holds.segs.get(&sg.1).map(|h| (sg, h)))
                {
                    Some((sg, hs)) => hold("segment", &sg.1, hs, std::slice::from_ref(&r)),
                    None => keep.push(r),
                }
            }
            rows = keep;
            if rows.is_empty() {
                continue;
            }
        }
        let threads = super::onemessage::threads_for(
            db,
            ws,
            &rows.iter().map(|r| s(&r["email"])).collect::<Vec<_>>(),
            None,
        )
        .await?;
        for r in rows.iter_mut() {
            if let Some(th) = threads.get(&s(&r["email"]).to_lowercase()) {
                r["in_thread"] = json!(format!("/outbound/inbox?r={th}"));
            }
        }
        waiting += rows.len();
        let ids: Vec<String> = rows.iter().map(|r| s(&r["row_id"])).collect();
        let by_row = super::campaign::cells_by_row(db, &ids).await?;
        let scope = format!("play:{play}");
        if !plans.contains_key(&scope) {
            let plan = super::campaign::get_plan(db, ws, &scope).await?;
            let v = match plan {
                Some(plan) => {
                    if plan["status"] == "approved" {
                        super::campaign::ensure_emails(db, ws, &s(&plan["id"])).await?;
                    }
                    let view = super::campaign::plan_view(db, &plan).await?;
                    Some((plan, view))
                }
                None => None,
            };
            plans.insert(scope.clone(), v);
        }
        let pl = plans.get(&scope).cloned().flatten();
        let emails = match &pl {
            Some((plan, _)) if plan["status"] == "approved" => {
                Some(super::campaign::emails_for(db, &s(&plan["id"]), &ids).await?)
            }
            _ => None,
        };
        let seq = spec["destinations"]
            .as_array()
            .and_then(|d| d.iter().find(|d| d["type"] == "sequencer"))
            .cloned();
        let want = seq
            .as_ref()
            .and_then(|q| q["config"]["app"].as_str().map(str::to_owned))
            .or_else(|| dests.first().map(|d| d.app.clone()))
            .unwrap_or_else(|| "smartlead".into());
        let dest = dests.iter().find(|d| d.app == want);
        let empty = Map::new();
        groups.push(json!({
            "table_id": t["table_id"], "play_id": t["play_id"], "name": if t["play_name"].is_null() { t["table_name"].clone() } else { t["play_name"].clone() }, "at": t["created_at"],
            "app": want, "app_name": app_name_json(&want), "connected": dest.is_some(),
            "campaigns": campaigns.get(&want).cloned().unwrap_or_default().into_iter().map(|mut c| { c["ours"] = json!(ours.contains(&s(&c["id"]))); c }).collect::<Vec<_>>(),
            "campaign_id": seq.as_ref().map_or(Value::Null, |q| q["config"].get("campaign_id").cloned().unwrap_or(Value::Null)),
            "native": dest.is_some_and(|d| d.native),
            "plan": pl.as_ref().map_or(Value::Null, |p| p.1.clone()),
            "rows": rows.iter().map(|r| {
                let mut o = r.clone();
                let id = s(&r["row_id"]);
                o["why"] = json!(why_here(by_row.get(&id).unwrap_or(&empty)));
                o["full"] = emails.as_ref().and_then(|e| e.get(&id).cloned()).unwrap_or(Value::Null);
                o
            }).collect::<Vec<_>>(),
        }));
    }
    // One-off lists are sent from the list itself; Review names the ones with rows ready, so it never says "all caught
    // up" over them.
    let mut lists: Vec<Value> = vec![];
    let tables: Vec<(String, String)> = sqlx::query_as(
        "select id::text, name from tables where workspace_id::text = $1 and play_run_id is null and deleted_at is null and coalesce(entity_type, '') not like 'abm%' order by created_at desc limit 30",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    for (id, name) in tables {
        let n = gtm_engine::report::sendable_rows(db, &id)
            .await
            .map(|r| r.len())
            .unwrap_or(0);
        if n > 0 {
            lists.push(json!({ "table_id": id, "name": name, "n": n }));
        }
    }
    let has_offer = !super::offer::list_offers(db, ws).await?.is_empty();
    let held: Vec<Value> = held_order
        .iter()
        .map(|k| {
            let g = &held[k];
            json!({ "kind": g.kind, "key": g.key, "name": g.name, "why": g.why, "can_undo": g.can_undo, "rows": g.rows, "n": g.rows.len() })
        })
        .collect();
    Ok(
        json!({ "groups": groups, "count": waiting, "lists": lists, "held": held, "has_offer": has_offer }),
    )
}

/// `APP_NAME[app]`: undefined (left out of JSON in Node) for anything but the two sequencers.
fn app_name_json(app: &str) -> Value {
    match app {
        "smartlead" | "instantly" => json!(D::app_name(app)),
        _ => Value::Null,
    }
}

pub async fn approve(
    db: &PgPool,
    ws: &str,
    table: &str,
    app: &str,
    campaign: &Value,
    rows: &[Value],
) -> Result<Value> {
    let t: Option<(String, Option<Value>)> = sqlx::query_as(
        "select r.play_id::text, p.live_spec from tables t join play_runs r on r.id = t.play_run_id join plays p on p.id = r.play_id where t.id::text = $1",
    )
    .bind(table)
    .fetch_optional(db)
    .await?;
    if let Some((play, Some(mut spec))) = t {
        if let Some(ds) = spec["destinations"].as_array_mut() {
            for d in ds.iter_mut().filter(|d| d["type"] == "sequencer") {
                if !d["config"].is_object() {
                    d["config"] = json!({});
                }
                d["config"]["app"] = json!(app);
                d["config"]["campaign_id"] = campaign["id"].clone();
            }
        }
        sqlx::query("update plays set live_spec = $2, spec = case when spec->'destinations' = live_spec->'destinations' then $2 else spec end where id::text = $1")
            .bind(&play)
            .bind(&spec)
            .execute(db)
            .await?;
    }
    super::send::send_rows(db, ws, table, app, campaign, rows).await
}

/// "Skip these" on a held group in Review (and its Undo): only rows in this workspace.
pub async fn skip_many(
    db: &PgPool,
    ws: &str,
    rows: &[String],
    reason: Option<&str>,
    undo: bool,
) -> Result<Value> {
    let rows: Vec<uuid::Uuid> = rows.iter().filter_map(|r| r.parse().ok()).collect();
    let ids: Vec<uuid::Uuid> = sqlx::query_scalar("select r.id from rows r join tables t on t.id = r.table_id where r.id = any($1) and t.workspace_id::text = $2")
        .bind(&rows)
        .bind(ws)
        .fetch_all(db)
        .await?;
    if undo {
        sqlx::query("delete from skips where row_id = any($1)")
            .bind(&ids)
            .execute(db)
            .await?;
    } else {
        sqlx::query("insert into skips (row_id, reason) select x, $2 from unnest($1::uuid[]) as x on conflict (row_id) do update set reason = excluded.reason")
            .bind(&ids)
            .bind(reason)
            .execute(db)
            .await?;
    }
    Ok(json!({ "ok": true, "n": ids.len() }))
}

pub async fn skip(db: &PgPool, row: &str, reason: Option<&str>) -> Result<()> {
    sqlx::query("insert into skips (row_id, reason) values ($1::uuid, $2) on conflict (row_id) do update set reason = excluded.reason")
        .bind(row)
        .bind(reason)
        .execute(db)
        .await?;
    Ok(())
}
pub async fn unskip(db: &PgPool, row: &str) -> Result<()> {
    sqlx::query("delete from skips where row_id::text = $1")
        .bind(row)
        .execute(db)
        .await?;
    Ok(())
}

// ---- Results -------------------------------------------------------------------------------------------------------
fn n(x: f64) -> Value {
    js::jnum(x)
}
fn shape(k: &str, x: &Numbers) -> Map<String, Value> {
    json!({
        "key": k, "name": x.label, "sent": n(x.contacts), "emails": n(x.sent), "replied": n(x.replies), "positive": n(x.positive), "bounced": n(x.bounces),
        "meetings": n(x.meetings), "auto": n(x.auto), "reply_rate": n(x.reply_rate), "positive_rate": n(x.positive_rate), "bounce_rate": n(x.bounce_rate),
        "per_lead": x.per_lead.map_or(Value::Null, n),
    })
    .as_object()
    .cloned()
    .unwrap_or_default()
}
fn blank(k: &str) -> Map<String, Value> {
    json!({ "key": k, "sent": 0, "replied": 0, "positive": 0, "bounced": 0, "meetings": 0 })
        .as_object()
        .cloned()
        .unwrap_or_default()
}
fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.)
}

/// Results: the four outbound numbers, from the events the sending tool reports back; until then only what was sent.
pub async fn results(db: &PgPool, ws: &str) -> Result<Value> {
    use super::diagnose::{Group, Input, diagnose, limits_of};
    let settings = get_settings(db, ws).await.ok();
    let limits = limits_of(
        settings
            .as_ref()
            .map_or(&Value::Null, |s| &s["setup"]["diag_limits"]),
    );
    let now = chrono::Utc::now();
    let keys: Vec<String> = (0..=7)
        .rev()
        .map(|i| M::monday(now - chrono::Duration::milliseconds(i * WEEK_MS)))
        .collect();
    let cards = super::rules::list_cards(db, ws, false).await?;
    let (_, auto_pause) = super::r#loop::loop_settings(db, ws).await;
    let mut paused: Vec<String> = super::r#loop::paused_refs(db, ws)
        .await?
        .into_iter()
        .collect();
    paused.sort();
    let reply_contacts = super::r#loop::reply_contact_counts(db, ws).await?;
    super::shared::contribute_quietly(db, ws).await;
    let benchmark = super::shared::results_benchmark(db, ws)
        .await
        .ok()
        .flatten();
    let others = benchmark
        .as_ref()
        .map(|b| (b["others"]["pcpl"].as_f64(), f(&b["senders"])));
    let mut out = Map::new();
    if M::has_real_events(db, ws).await? {
        let ev = M::load_events(db, ws, 56).await?;
        let weeks = M::numbers_by(db, ws, "week", &ev).await?;
        let plays = M::numbers_by(db, ws, "play", &ev).await?;
        let camps = M::numbers_by(db, ws, "campaign", &ev).await?;
        let vars = M::numbers_by(db, ws, "variant", &ev).await?;
        let boxes = M::numbers_by(db, ws, "mailbox", &ev).await?;
        let segs = M::numbers_by(db, ws, "segment", &ev).await?;
        let tmpl: HashMap<String, Option<String>> = sqlx::query_as::<_, (String, Option<String>)>(
            "select id::text, template from plays where workspace_id::text = $1",
        )
        .bind(ws)
        .fetch_all(db)
        .await?
        .into_iter()
        .collect();
        let mut series: HashMap<String, HashMap<String, i64>> = HashMap::new();
        let mut seen = HashSet::new();
        for e in &ev {
            if e["kind"] != "sent" || !js::truthy(&e["email"]) {
                continue;
            }
            let k = if e["play_id"].is_null() {
                "other".to_owned()
            } else {
                s(&e["play_id"])
            };
            if !seen.insert(format!("{k}|{}", s(&e["email"]))) {
                continue;
            }
            let Some(at) = M::parse_at(&e["at"]) else {
                continue;
            };
            *series
                .entry(k)
                .or_default()
                .entry(M::monday(at))
                .or_insert(0) += 1;
        }
        let play_rows: Vec<Map<String, Value>> = plays
            .iter()
            .map(|(k, x)| {
                let mut o = shape(k, x);
                o.insert(
                    "template".into(),
                    tmpl.get(k)
                        .cloned()
                        .flatten()
                        .map_or(Value::Null, Value::String),
                );
                o.insert(
                    "series".into(),
                    json!(
                        keys.iter()
                            .map(|w| series.get(k).and_then(|m| m.get(w)).copied().unwrap_or(0))
                            .collect::<Vec<_>>()
                    ),
                );
                o
            })
            .collect();
        let mut plan_of: HashMap<String, String> = HashMap::new();
        for e in &ev {
            if js::truthy(&e["campaign_id"]) && js::truthy(&e["plan_id"]) {
                plan_of.insert(s(&e["campaign_id"]), s(&e["plan_id"]));
            }
        }
        let brackets: HashMap<String, (String, Value)> = sqlx::query_as::<_, (String, String, Option<Value>)>(
            "select p.id::text, o.type, o.answers from campaign_plans p join outbound_offers o on o.id = p.offer_id where p.workspace_id::text = $1",
        )
        .bind(ws)
        .fetch_all(db)
        .await?
        .into_iter()
        .map(|(id, t, a)| (id, (t, a.unwrap_or_else(|| json!({})))))
        .collect();
        let campaigns: Vec<Map<String, Value>> = camps
            .iter()
            .map(|(k, x)| {
                let mut o = shape(k, x);
                let plan = plan_of.get(k);
                let b = plan.and_then(|p| brackets.get(p));
                o.insert(
                    "bracket".into(),
                    b.and_then(|(t, a)| super::offer::score(t, a).2)
                        .map_or(Value::Null, |b| json!(b)),
                );
                o.insert(
                    "variants".into(),
                    json!(match plan {
                        Some(p) => vars
                            .iter()
                            .filter(|(vk, _)| vk.starts_with(&format!("{p}|")))
                            .map(|(vk, vn)| Value::Object(shape(vk, vn)))
                            .collect::<Vec<_>>(),
                        None => vec![],
                    }),
                );
                o
            })
            .collect();
        let replies: Vec<Value> = sqlx::query_scalar(
            "select to_jsonb(x) from (select id, email, company, name, intent, received_at as at, status from outbound_replies where workspace_id::text = $1 order by received_at desc limit 8) x",
        )
        .bind(ws)
        .fetch_all(db)
        .await?;
        let meetings_total: i32 = sqlx::query_scalar(
            "select count(*)::int from outbound_bookings where workspace_id::text = $1 and status <> 'cancelled' and created_at > now() - interval '56 days'",
        )
        .bind(ws)
        .fetch_one(db)
        .await?;
        let median_min = M::median_reply_minutes(db, ws).await?;
        let all: Vec<&Numbers> = plays.iter().map(|x| &x.1).collect();
        let tot = |g: fn(&Numbers) -> f64| all.iter().map(|x| g(x)).sum::<f64>();
        let mut groups: Vec<Group> = play_rows
            .iter()
            .map(|r| Group {
                key: s(&r["key"]),
                name: s(&r["name"]),
                contacts: f(&r["sent"]),
                positive: f(&r["positive"]),
                bounces: Some(f(&r["bounced"])),
                emails: Some(f(&r["emails"])),
                href: (r["key"] != "other" && !r["template"].is_null())
                    .then(|| format!("/outbound/plays/{}", s(&r["key"]))),
            })
            .collect();
        groups.extend(campaigns.iter().map(|c| Group {
            key: s(&c["key"]),
            name: s(&c["name"]),
            contacts: f(&c["sent"]),
            positive: f(&c["positive"]),
            bounces: Some(f(&c["bounced"])),
            emails: Some(f(&c["emails"])),
            href: None,
        }));
        let diagnosis = diagnose(
            &Input {
                contacts: tot(|x| x.contacts),
                emails: Some(tot(|x| x.sent)),
                replies: tot(|x| x.replies),
                positive: tot(|x| x.positive),
                bounces: tot(|x| x.bounces),
                meetings: f64::from(meetings_total),
                fit: sent_fit(db, ws).await?,
                median_reply_minutes: median_min,
                groups,
                others,
            },
            &limits,
        );
        let weeks_map: HashMap<&str, &Numbers> =
            weeks.iter().map(|(k, x)| (k.as_str(), x)).collect();
        let mut pl: Vec<&Map<String, Value>> =
            play_rows.iter().filter(|r| r["key"] != "other").collect();
        pl.sort_by(|a, b| {
            f(&b["positive"])
                .total_cmp(&f(&a["positive"]))
                .then(f(&b["sent"]).total_cmp(&f(&a["sent"])))
        });
        let mut mailboxes: Vec<Map<String, Value>> =
            boxes.iter().map(|(k, x)| shape(k, x)).collect();
        mailboxes.sort_by(|a, b| f(&a["reply_rate"]).total_cmp(&f(&b["reply_rate"])));
        let mut segments: Vec<Map<String, Value>> = segs.iter().map(|(k, x)| shape(k, x)).collect();
        segments.sort_by(|a, b| {
            f(&b["positive"])
                .total_cmp(&f(&a["positive"]))
                .then(f(&b["sent"]).total_cmp(&f(&a["sent"])))
        });
        out.insert("diagnosis".into(), diagnosis);
        out.insert("limits".into(), limits.json());
        out.insert("benchmark".into(), benchmark.clone().unwrap_or(Value::Null));
        out.insert(
            "weeks".into(),
            json!(
                keys.iter()
                    .map(|k| Value::Object(
                        weeks_map
                            .get(k.as_str())
                            .map_or_else(|| blank(k), |x| shape(k, x))
                    ))
                    .collect::<Vec<_>>()
            ),
        );
        out.insert("plays".into(), json!(pl));
        out.insert(
            "other".into(),
            json!(
                play_rows
                    .iter()
                    .filter(|r| r["key"] == "other")
                    .collect::<Vec<_>>()
            ),
        );
        out.insert("campaigns".into(), json!(campaigns));
        out.insert("mailboxes".into(), json!(mailboxes));
        out.insert("segments".into(), json!(segments));
        out.insert("reply_contacts".into(), reply_contacts);
        out.insert("paused".into(), json!(paused));
        out.insert("auto_pause".into(), json!(auto_pause));
        out.insert("replies".into(), json!(replies));
        out.insert("cards".into(), json!(cards));
        out.insert(
            "median_reply_minutes".into(),
            median_min.map_or(Value::Null, n),
        );
        out.insert("meetings_total".into(), json!(meetings_total));
        out.insert(
            "show_rate".into(),
            super::bookings::show_rate(db, ws)
                .await?
                .0
                .map_or(Value::Null, n),
        );
        out.insert("total".into(), n(tot(|x| x.contacts)));
        return Ok(Value::Object(out));
    }
    // Until the sending tool reports back: what was sent, and nothing else.
    let sends: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(x) from (select s.id, s.created_at, s.app, s.campaign_name, s.email, s.segment, s.segment_ref, r0.data->>'company' as company, r0.data->>'domain' as domain,
                p.id as play_id, p.name as play_name, p.template, t.name as table_name
           from sends s join tables t on t.id = s.table_id join rows r0 on r0.id = s.row_id
           left join play_runs r on r.id = t.play_run_id left join plays p on p.id = r.play_id
          where t.workspace_id::text = $1 order by s.created_at) x",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    static TAIL: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r" · \d+ \w+( · test)?$").expect("re"));
    let mut weeks: Vec<(String, Map<String, Value>)> =
        keys.iter().map(|k| (k.clone(), blank(k))).collect();
    let mut plays: Vec<(String, Map<String, Value>)> = vec![];
    let mut other: Vec<(String, Map<String, Value>)> = vec![];
    let mut segm: Vec<(String, Map<String, Value>)> = vec![];
    let bump = |x: &mut Map<String, Value>| {
        x["sent"] = json!(x["sent"].as_i64().unwrap_or(0) + 1);
    };
    fn get<'a>(
        v: &'a mut Vec<(String, Map<String, Value>)>,
        k: &str,
        init: impl FnOnce() -> Map<String, Value>,
    ) -> &'a mut Map<String, Value> {
        let i = match v.iter().position(|x| x.0 == k) {
            Some(i) => i,
            None => {
                v.push((k.to_owned(), init()));
                v.len() - 1
            }
        };
        &mut v[i].1
    }
    for sd in &sends {
        let Some(at) = M::parse_at(&sd["created_at"]) else {
            continue;
        };
        let wk = M::monday(at);
        if let Some(w) = weeks.iter_mut().find(|w| w.0 == wk) {
            bump(&mut w.1);
        }
        if js::truthy(&sd["segment_ref"]) {
            let r = s(&sd["segment_ref"]);
            let g = get(&mut segm, &r, || {
                let mut b = blank(&r);
                b.insert(
                    "name".into(),
                    if sd["segment"].is_null() {
                        json!("Segment")
                    } else {
                        sd["segment"].clone()
                    },
                );
                b
            });
            bump(g);
        }
        let is_play = !sd["play_id"].is_null();
        let k = if is_play {
            s(&sd["play_id"])
        } else {
            s(&sd["table_name"])
        };
        let m = if is_play { &mut plays } else { &mut other };
        let x = get(m, &k, || {
            let mut o = Map::new();
            o.insert(
                "name".into(),
                if sd["play_name"].is_null() {
                    json!(TAIL.replace(&s(&sd["table_name"]), "").into_owned())
                } else {
                    sd["play_name"].clone()
                },
            );
            o.insert("template".into(), sd["template"].clone());
            o.extend(blank(&k));
            o.insert(
                "series".into(),
                Value::Object(keys.iter().map(|w| (w.clone(), json!(0))).collect()),
            );
            o
        });
        bump(x);
        if let Some(c) = x["series"].get_mut(&wk) {
            *c = json!(c.as_i64().unwrap_or(0) + 1);
        }
    }
    let fin = |mut x: Map<String, Value>| {
        let sent = f(&x["sent"]);
        let r = |k: &str| if sent != 0. { f(&x[k]) / sent } else { 0. };
        let (rr, pr, br) = (r("replied"), r("positive"), r("bounced"));
        let pos = f(&x["positive"]);
        x.insert("reply_rate".into(), n(rr));
        x.insert("positive_rate".into(), n(pr));
        x.insert("bounce_rate".into(), n(br));
        x.insert(
            "per_lead".into(),
            if pos != 0. {
                n(js::round(sent / pos))
            } else {
                Value::Null
            },
        );
        x
    };
    let list = |m: Vec<(String, Map<String, Value>)>| {
        let mut v: Vec<Map<String, Value>> = m
            .into_iter()
            .map(|(_, mut x)| {
                let sr = keys
                    .iter()
                    .map(|w| x["series"][w].clone())
                    .collect::<Vec<_>>();
                x.insert("series".into(), json!(sr));
                fin(x)
            })
            .collect();
        v.sort_by(|a, b| {
            f(&b["positive"])
                .total_cmp(&f(&a["positive"]))
                .then(f(&b["replied"]).total_cmp(&f(&a["replied"])))
                .then(f(&b["sent"]).total_cmp(&f(&a["sent"])))
        });
        v
    };
    let (pl, ot) = (list(plays), list(other));
    let total_sent: f64 = pl.iter().chain(ot.iter()).map(|x| f(&x["sent"])).sum();
    let mut groups: Vec<Group> = pl
        .iter()
        .map(|x| Group {
            key: s(&x["key"]),
            name: s(&x["name"]),
            contacts: f(&x["sent"]),
            positive: f(&x["positive"]),
            bounces: Some(f(&x["bounced"])),
            emails: None,
            href: js::truthy(&x["template"]).then(|| format!("/outbound/plays/{}", s(&x["key"]))),
        })
        .collect();
    groups.extend(ot.iter().map(|x| Group {
        key: s(&x["key"]),
        name: s(&x["name"]),
        contacts: f(&x["sent"]),
        positive: f(&x["positive"]),
        bounces: Some(f(&x["bounced"])),
        emails: None,
        href: None,
    }));
    let diagnosis = diagnose(
        &Input {
            contacts: total_sent,
            emails: None,
            replies: 0.,
            positive: 0.,
            bounces: 0.,
            meetings: 0.,
            fit: sent_fit(db, ws).await?,
            median_reply_minutes: None,
            groups,
            others,
        },
        &limits,
    );
    let mut segments: Vec<Map<String, Value>> = segm.into_iter().map(|(_, x)| fin(x)).collect();
    segments.sort_by(|a, b| {
        f(&b["positive"])
            .total_cmp(&f(&a["positive"]))
            .then(f(&b["sent"]).total_cmp(&f(&a["sent"])))
    });
    out.insert("diagnosis".into(), diagnosis);
    out.insert("limits".into(), limits.json());
    out.insert("benchmark".into(), benchmark.unwrap_or(Value::Null));
    out.insert("reply_contacts".into(), reply_contacts);
    out.insert("paused".into(), json!(paused));
    out.insert("auto_pause".into(), json!(auto_pause));
    out.insert("segments".into(), json!(segments));
    out.insert(
        "weeks".into(),
        json!(
            weeks
                .into_iter()
                .map(|w| Value::Object(w.1))
                .collect::<Vec<_>>()
        ),
    );
    out.insert("plays".into(), json!(pl));
    out.insert("other".into(), json!(ot));
    out.insert("campaigns".into(), json!([]));
    out.insert("mailboxes".into(), json!([]));
    out.insert("replies".into(), json!([]));
    out.insert("cards".into(), json!(cards));
    out.insert("median_reply_minutes".into(), Value::Null);
    out.insert("show_rate".into(), Value::Null);
    out.insert("total".into(), json!(sends.len()));
    Ok(Value::Object(out))
}

/// Of the people emailed in the last 8 weeks, how many had a fit verdict on their table and how many fit.
async fn sent_fit(db: &PgPool, ws: &str) -> Result<Option<(f64, f64)>> {
    let (judged, keep): (i32, i32) = sqlx::query_as(
        "select count(c.row_id)::int, count(*) filter (where c.value->'data'->>'verdict' = 'keep')::int
           from sends s join tables t on t.id = s.table_id
           join lateral (select id from columns where table_id = s.table_id and kind = 'judge' order by position limit 1) col on true
           left join cells c on c.row_id = s.row_id and c.column_id = col.id and c.status = 'done'
          where t.workspace_id::text = $1 and s.created_at > now() - interval '56 days'",
    )
    .bind(ws)
    .fetch_one(db)
    .await?;
    Ok((judged != 0).then(|| (f64::from(judged), f64::from(keep))))
}

// ---- Home ----------------------------------------------------------------------------------------------------------
fn need(text: String, href: &str, button: String) -> Value {
    json!({ "text": text, "href": href, "button": button })
}

pub async fn summary(db: &PgPool, ws: &str) -> Result<Value> {
    let st = get_settings(db, ws).await?;
    let inbox = review_inbox(db, ws).await?;
    let since = chrono::Utc::now() - chrono::Duration::milliseconds(WEEK_MS);
    let mut needs: Vec<Value> = vec![];
    let count = inbox["count"].as_u64().unwrap_or(0);
    if count > 0 {
        needs.push(need(
            format!(
                "{count} message{} to review before they're sent",
                if count > 1 { "s" } else { "" }
            ),
            "/outbound/review",
            "Review".into(),
        ));
    }
    let tested: Vec<(String, String)> = sqlx::query_as(
        "select p.id::text, p.name from plays p where p.workspace_id::text = $1 and (p.status = 'draft' or (p.spec is distinct from p.live_spec and p.version > 0))
           and exists (select 1 from play_runs r where r.play_id = p.id and r.test and r.status = 'done' and r.created_at > p.updated_at - interval '1 minute')",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    for (id, name) in tested {
        needs.push(need(
            format!("“{name}” test finished: publish it?"),
            &format!("/outbound/plays/{id}"),
            "Check and publish".into(),
        ));
    }
    let held: i32 = sqlx::query_scalar("select count(*)::int from cells c join tables t on t.id = c.table_id where t.workspace_id::text = $1 and c.status = 'on_hold'")
        .bind(ws)
        .fetch_one(db)
        .await?;
    if held > 0 && !writer_connected(db, ws).await? {
        needs.push(need(
            format!("{held} first lines are waiting: connect your AI in Settings › Your AI to write them"),
            "/outbound/connections",
            "Connect".into(),
        ));
    }
    let hot: i32 = sqlx::query_scalar(
        "select count(*)::int from outbound_replies where workspace_id::text = $1 and status = 'open' and intent in ('interested','meeting','more_info','price','wrong_person','other')",
    )
    .bind(ws)
    .fetch_one(db)
    .await?;
    if hot > 0 {
        needs.insert(
            0,
            need(
                format!("{hot} repl{} to answer", if hot > 1 { "ies" } else { "y" }),
                "/outbound/inbox",
                "Answer".into(),
            ),
        );
    }
    let cards_open: i32 = sqlx::query_scalar("select count(*)::int from outbound_cards where workspace_id::text = $1 and status = 'open' and rule not in ('circle_back','pcpl_scale')")
        .bind(ws)
        .fetch_one(db)
        .await?;
    if cards_open > 0 {
        needs.push(need(
            format!(
                "{cards_open} campaign alert{}",
                if cards_open > 1 { "s" } else { "" }
            ),
            "/outbound/results",
            "Open".into(),
        ));
    }
    let rc = super::r#loop::reply_contact_counts(db, ws).await?;
    let w = rc["waiting"].as_i64().unwrap_or(0);
    if w > 0 {
        needs.push(need(
            format!(
                "{w} new contact{} from replies",
                if w > 1 { "s" } else { "" }
            ),
            "/outbound/review",
            "Review".into(),
        ));
    }
    if let Some(g) = inbox["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|g| g["connected"] != true)
    {
        let an = js::tpl(&g["app_name"]);
        needs.push(need(
            format!(
                "{an} isn't connected: {} messages from “{}” are waiting",
                g["rows"].as_array().map_or(0, Vec::len),
                js::tpl(&g["name"])
            ),
            "/outbound/connections",
            format!("Connect {an}"),
        ));
    }
    let signals: Vec<Option<Value>> = sqlx::query_scalar(
        "select r.summary from play_runs r join plays p on p.id = r.play_id where p.workspace_id::text = $1 and not r.test and r.created_at > $2 and p.template in ('hiring','funding_news','champions','scoring','crm_jobs')",
    )
    .bind(ws)
    .bind(since)
    .fetch_all(db)
    .await?;
    static QUIET: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new("^(Not now|Same job|Nothing new|Tier 3|Other)$").expect("re")
    });
    let mut fired = Map::new();
    for r in signals.into_iter().flatten() {
        for b in r["by_branch"]
            .as_object()
            .into_iter()
            .flat_map(|m| m.values())
        {
            for (k, v) in b.as_object().into_iter().flatten() {
                if !QUIET.is_match(k) {
                    let cur = fired.get(k).map_or(0., f);
                    fired.insert(k.clone(), n(cur + js::to_number(v)));
                }
            }
        }
    }
    let res = results(db, ws).await?;
    let this_week = res["weeks"]
        .as_array()
        .and_then(|w| w.last())
        .cloned()
        .unwrap_or(Value::Null);
    let running: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(x) from (select p.id as play_id, p.name, r.table_id, (select count(*)::int from rows x where x.table_id = r.table_id) as total,
                (select count(distinct c.row_id)::int from cells c where c.table_id = r.table_id and c.status not in ('queued','running','empty')
                   and not exists (select 1 from cells c2 where c2.row_id = c.row_id and c2.status in ('queued','running','empty'))) as done
           from play_runs r join plays p on p.id = r.play_id where p.workspace_id::text = $1 and r.status = 'running' and not r.test order by r.created_at desc limit 5) x",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    let next: Option<Value> = sqlx::query_scalar(
        "select jsonb_build_object('name', name, 'at', next_run_at) from plays where workspace_id::text = $1 and status = 'live' and next_run_at is not null order by next_run_at limit 1",
    )
    .bind(ws)
    .fetch_optional(db)
    .await?;
    let loop_cards: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(x) from (select id, rule, title, why, next, action, auto, undo, status from outbound_cards where workspace_id::text = $1 and rule in ('circle_back','pcpl_scale','pcpl_pause')
           and (status = 'open' or (status = 'done' and (auto or undo is not null) and coalesce(resolved_at, created_at) > now() - interval '7 days')) order by created_at desc limit 10) x",
    )
    .bind(ws)
    .fetch_all(db)
    .await?;
    let cnt = |sql: &'static str| async move {
        sqlx::query_scalar::<_, i32>(sql)
            .bind(ws)
            .bind(since)
            .fetch_one(db)
            .await
    };
    let accounts = cnt("select count(*)::int from entities where workspace_id::text = $1 and kind = 'company' and created_at > $2 and attrs ? 'last_play'").await?;
    let people = cnt("select count(*)::int from entities where workspace_id::text = $1 and kind = 'person' and created_at > $2 and attrs ? 'last_play'").await?;
    let sent = cnt("select count(*)::int from sends s join tables t on t.id = s.table_id where t.workspace_id::text = $1 and s.created_at > $2").await?;
    let mut connections = Map::new();
    for app in APPS {
        connections.insert(app.into(), json!(is_connected(db, ws, app).await?));
    }
    Ok(json!({
        "loop": { "cards": loop_cards, "reply_contacts": rc },
        "setup": st["setup"], "icp": st["icp"], "needs": needs, "review": inbox["count"], "inbox_hot": hot, "running": running, "next_run": next,
        "week": {
            "accounts": accounts, "people": people, "signals": fired, "sent": sent,
            "replied": if this_week["replied"].is_null() { json!(0) } else { this_week["replied"].clone() },
            "meetings": if this_week["meetings"].is_null() { json!(0) } else { this_week["meetings"].clone() },
        },
        "connections": connections,
    }))
}

// ---- One account or person ---------------------------------------------------------------------------------------
pub async fn record_page(db: &PgPool, ws: &str, id: &str) -> Result<Option<Value>> {
    let r: Option<Value> = sqlx::query_scalar(
        "select to_jsonb(e) from entities e where id::text = $1 and workspace_id::text = $2",
    )
    .bind(id)
    .bind(ws)
    .fetch_optional(db)
    .await?;
    let Some(r) = r else { return Ok(None) };
    let domain: Option<String> = if !r["attrs"]["domain"].is_null() {
        Some(s(&r["attrs"]["domain"]))
    } else if r["kind"] == "company" {
        Some(s(&r["key"]))
    } else {
        None
    };
    let people: Vec<Value> = match (&domain, r["kind"].as_str()) {
        (Some(d), Some("company")) if !d.is_empty() => sqlx::query_scalar(
            "select jsonb_build_object('id', id, 'name', name, 'attrs', attrs) from entities where workspace_id::text = $1 and kind = 'person' and attrs->>'domain' = $2 order by updated_at desc",
        )
        .bind(ws)
        .bind(d)
        .fetch_all(db)
        .await?,
        _ => vec![],
    };
    let company: Option<Value> = match (&domain, r["kind"].as_str()) {
        (Some(d), Some("person")) if !d.is_empty() => sqlx::query_scalar(
            "select jsonb_build_object('id', id, 'name', name) from entities where workspace_id::text = $1 and kind = 'company' and key = $2 limit 1",
        )
        .bind(ws)
        .bind(d)
        .fetch_optional(db)
        .await?,
        _ => None,
    };
    let timeline: Vec<Value> = sqlx::query_scalar(
        "select jsonb_build_object('at', at, 'what', what, 'detail', detail) from (
           select s.created_at as at, 'Sent to ' || initcap(s.app) || coalesce(' · ' || s.campaign_name, '') as what, s.first_line as detail
             from sends s join tables t on t.id = s.table_id where t.workspace_id::text = $1 and (s.email = $2 or split_part(s.email, '@', 2) = $3)
           union all
           select r.created_at, 'In “' || p.name || '”', null
             from play_runs r join plays p on p.id = r.play_id join tables t on t.id = r.table_id join rows rw on rw.table_id = t.id
            where p.workspace_id::text = $1 and not r.test and lower(rw.data->>'domain') = $3
           order by 1 desc limit 30) x",
    )
    .bind(ws)
    .bind(s(&r["attrs"]["email"]))
    .bind(domain.clone().unwrap_or_default())
    .fetch_all(db)
    .await?;
    Ok(Some(
        json!({ "record": r, "people": people, "company": company, "timeline": timeline, "app_names": { "smartlead": "Smartlead", "instantly": "Instantly" } }),
    ))
}
