//! List score (Node `pipeline/outbound/listscore.ts`): one number before sending, from five parts (fit, how niche,
//! segments, emails, mode). `score_list` is pure (stats + plan in, score out); `list_score` reads the table,
//! `fix_list` does the two fixes that spend.

use super::tbl::{cfu, cols, jnum, s, truthy};
use super::{Result, say};
use crate::toolkit::js;
use gtm_engine::ColumnRecord;
use regex::Regex;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::collections::HashMap;

fn weight(id: &str) -> f64 {
    match id {
        "fit" => 0.25,
        "niche" => 0.2,
        "segments" => 0.15,
        "email" => 0.25,
        _ => 0.15,
    }
}
fn seg(mode: &str) -> (f64, f64) {
    match mode {
        "wide" => (2000., 10000.),
        "focused" => (1000., 5000.),
        _ => (50., 500.),
    }
}
fn round(x: f64) -> f64 {
    (x + 0.5).floor()
}
fn pc(x: f64) -> String {
    format!("{}%", js::num_str(round(x * 100.)))
}
fn n(x: f64) -> String {
    js::locale(x)
}
fn clamp(x: f64) -> f64 {
    round(x).clamp(0., 100.)
}
fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.)
}
/// A fix with its keys in Node's order; `None` values are left out (undefined).
fn fix(pairs: &[(&str, Option<Value>)]) -> Value {
    let mut o = Map::new();
    for (k, v) in pairs {
        if let Some(v) = v {
            o.insert((*k).into(), v.clone());
        }
    }
    Value::Object(o)
}
fn part(id: &str, label: &str, score: Option<f64>, reason: String, fx: Option<Value>) -> Value {
    let mut o = json!({ "id": id, "label": label, "score": score.map(jnum), "reason": reason });
    if let Some(x) = fx {
        o["fix"] = x;
    }
    o
}
static BROAD: std::sync::LazyLock<Regex> = std::sync::LazyLock::new(|| {
    Regex::new(r"(?i)^(software|computer software|saas|technology|information technology( (and|&) services)?|it services|internet|services|business services|retail|healthcare|health care|manufacturing|financial services|finance|consulting|education|marketing|other|n/a|unknown)$").expect("re")
});

/// Node `scoreList(stats, plan, credits)`.
pub fn score_list(st: &Value, plan: &Value, credits: &Value) -> Value {
    let r = f(&st["rows"]).max(0.);
    let has_plan = plan.is_object();
    let plan_href = if has_plan {
        format!("/outbound/plan/{}", s(&plan["id"]))
    } else {
        "/outbound/plan".into()
    };
    let narrow = fix(&[
        ("kind", Some(json!("plan"))),
        (
            "label",
            Some(json!(if has_plan {
                "Narrow the list"
            } else {
                "Plan a list"
            })),
        ),
        ("href", Some(json!(plan_href))),
    ]);
    let cr = |k: &str| credits.get(k).filter(|v| !v.is_null()).cloned();
    let mut parts: Vec<Value> = vec![];

    // Fit
    let fit = &st["fit"];
    if !fit.is_object() || f(&fit["judged"]) == 0. {
        parts.push(part(
            "fit",
            "Fit",
            None,
            if fit.is_object() {
                "Fit check hasn't run yet".into()
            } else {
                "No fit check yet".into()
            },
            Some(fix(&[
                ("kind", Some(json!("add_fit"))),
                ("label", Some(json!("Score fit"))),
                ("credits", cr("fit")),
                ("rows", Some(jnum(r))),
            ])),
        ));
    } else {
        let (keep, judged) = (f(&fit["keep"]), f(&fit["judged"]));
        let x = (keep + 0.5 * f(&fit["unsure"])) / judged;
        let extra = if judged < r * 0.5 {
            format!(" ({} of {} checked)", n(judged), n(r))
        } else {
            String::new()
        };
        parts.push(part(
            "fit",
            "Fit",
            Some(clamp(x * 100.)),
            format!("{} of {} fit your ICP{extra}", n(keep), n(judged)),
            Some(narrow.clone()),
        ));
    }

    // How niche
    {
        let listed = if r > 0. { f(&st["listed"]) / r } else { 0. };
        let (mut bx, mut why) = (0., String::new());
        for fa in st["facts"].as_array().into_iter().flatten() {
            if r == 0. || f(&fa["filled"]) == 0. {
                continue;
            }
            let top = s(&fa["top"]);
            let broad = BROAD.is_match(js::trim(&top));
            let x = (f(&fa["topN"]) / r) * if broad { 0.5 } else { 1. };
            if x > bx {
                bx = x;
                why = if broad {
                    format!("\"{top}\" is too broad to make an email specific")
                } else {
                    format!(
                        "{} share one {}: {top}",
                        pc(f(&fa["topN"]) / r),
                        s(&fa["label"]).to_lowercase()
                    )
                };
            }
        }
        let x = listed.max(bx);
        let reason = if x == 0. {
            "No shared fact to make the email specific".to_string()
        } else if listed >= bx {
            format!("{} come from where buyers are listed", pc(listed))
        } else {
            why
        };
        parts.push(part(
            "niche",
            "How niche",
            Some(if x > 0. { clamp((x / 0.8) * 100.) } else { 25. }),
            reason,
            Some(narrow.clone()),
        ));
    }

    // Segments
    {
        let (lo, hi) = if has_plan {
            seg(&s(&plan["mode"]))
        } else if r >= 20_000. {
            seg("wide")
        } else if r >= 3_000. {
            seg("focused")
        } else {
            seg("few")
        };
        let split = json!({ "kind": "segments", "label": "Split into segments" });
        let views: Vec<&Value> = st["views"].as_array().into_iter().flatten().collect();
        let good: Vec<&&Value> = views
            .iter()
            .filter(|v| f(&v["count"]) >= lo && f(&v["count"]) <= hi)
            .collect();
        let covered = if r > 0. {
            (good.iter().map(|v| f(&v["count"])).sum::<f64>() / r).min(1.)
        } else {
            0.
        };
        let nv = views.len();
        let sfx = |k: usize| if k > 1 { "s" } else { "" };
        let p = if r <= 500. {
            part(
                "segments",
                "Segments",
                Some(if nv > 0 { 100. } else { 90. }),
                if nv > 0 {
                    format!("{nv} segment{} saved", sfx(nv))
                } else {
                    "Small enough to send as one segment".into()
                },
                Some(split),
            )
        } else if nv == 0 {
            part(
                "segments",
                "Segments",
                Some(if r <= hi { 50. } else { 15. }),
                if r <= hi {
                    format!("One segment of {}: split it to test angles", n(r))
                } else {
                    format!("{} rows in one send: split into {}–{}", n(r), n(lo), n(hi))
                },
                Some(split),
            )
        } else if good.is_empty() {
            part(
                "segments",
                "Segments",
                Some(35.),
                format!("{nv} saved, none {}–{} rows", n(lo), n(hi)),
                Some(split),
            )
        } else {
            part(
                "segments",
                "Segments",
                Some(clamp(40. + 60. * covered)),
                format!(
                    "{} segment{} of {}–{} cover {}",
                    good.len(),
                    sfx(good.len()),
                    n(lo),
                    n(hi),
                    pc(covered)
                ),
                Some(split),
            )
        };
        parts.push(p);
    }

    // Emails
    {
        let e = &st["email"];
        let col = truthy(&e["col"]);
        let (found, untried, misses) = (f(&e["found"]), f(&e["untried"]), f(&e["misses"]));
        let company_no_people = !truthy(&st["people"]) && st["entity"] == "company";
        if !col && found == 0. {
            let fx = if company_no_people {
                json!({ "kind": "open_add", "label": "Find the people to email", "item": "find_people" })
            } else {
                json!({ "kind": "open_add", "label": "Find work emails", "item": "work_email" })
            };
            parts.push(part(
                "email",
                "Emails",
                Some(0.),
                if company_no_people {
                    "No people or emails yet".into()
                } else {
                    "No work emails yet".into()
                },
                Some(fx),
            ));
        } else {
            let fx = if col && untried > 0. {
                Some(fix(&[
                    ("kind", Some(json!("run_emails"))),
                    (
                        "label",
                        Some(json!(format!(
                            "Find {} work email{}",
                            n(untried),
                            if untried > 1. { "s" } else { "" }
                        ))),
                    ),
                    ("rows", Some(jnum(untried))),
                    ("credits", cr("emails")),
                ]))
            } else if col && misses > 0. {
                Some(fix(&[
                    ("kind", Some(json!("run_emails"))),
                    (
                        "label",
                        Some(json!(format!(
                            "Retry {} missing email{}",
                            n(misses),
                            if misses > 1. { "s" } else { "" }
                        ))),
                    ),
                    ("rows", Some(jnum(misses))),
                    ("credits", cr("emails")),
                    ("retry", Some(json!(true))),
                ]))
            } else {
                None
            };
            parts.push(part(
                "email",
                "Emails",
                Some(if r > 0. {
                    clamp((found / r) * 100.)
                } else {
                    0.
                }),
                format!("{} of {} have a work email", n(found), n(r)),
                fx,
            ));
        }
    }

    // Mode match
    if !has_plan {
        parts.push(part(
            "mode",
            "Mode",
            None,
            "No list plan to compare with".into(),
            Some(json!({ "kind": "plan", "label": "Plan a list", "href": "/outbound/plan" })),
        ));
    } else {
        let a = f(&plan["about"]);
        let more = json!({ "kind": "plan", "label": "Pull more rows", "href": plan_href });
        let sig = json!({ "kind": "open_add", "label": "Add a hiring signal", "item": "hiring" });
        let (sc, reason, fx): (f64, String, Option<Value>) = match s(&plan["mode"]).as_str() {
            "few" => {
                if r > 3000f64.max(a * 1.5) {
                    (
                        20.,
                        format!("{} rows on a small market (about {}): too wide", n(r), n(a)),
                        Some(narrow.clone()),
                    )
                } else if !truthy(&st["signals"]) {
                    (
                        55.,
                        format!(
                            "Small market (about {}): add a signal so each email has a reason",
                            n(a)
                        ),
                        Some(sig),
                    )
                } else {
                    (100., "Small market, signals on".into(), None)
                }
            }
            "focused" => {
                if a > 0. && r > a * 1.5 {
                    (
                        40.,
                        format!(
                            "{} rows, more than the market (about {}): the list has drifted",
                            n(r),
                            n(a)
                        ),
                        Some(narrow.clone()),
                    )
                } else if r < 300. {
                    (
                        70.,
                        format!("Focused market of about {}: pull more of it", n(a)),
                        Some(more),
                    )
                } else {
                    (
                        100.,
                        format!(
                            "Focused market of about {}; the segment does the work",
                            n(a)
                        ),
                        None,
                    )
                }
            }
            _ => {
                if r < 2000. {
                    (
                        60.,
                        format!(
                            "Wide market (about {}): pull more and send in 2–10k segments",
                            n(a)
                        ),
                        Some(more),
                    )
                } else {
                    (100., format!("Wide market of about {}", n(a)), None)
                }
            }
        };
        parts.push(part("mode", "Mode", Some(sc), reason, fx));
    }

    // Overall: unknown fit counts as 50; no plan leaves Mode out.
    let (mut w, mut sum) = (0., 0.);
    for p in &parts {
        let id = s(&p["id"]);
        let v = p["score"]
            .as_f64()
            .or(if id == "fit" { Some(50.) } else { None });
        if let Some(v) = v {
            w += weight(&id);
            sum += weight(&id) * v;
        }
    }
    let score = if w > 0. { clamp(sum / w) } else { 0. };
    let mut cand: Vec<&Value> = parts
        .iter()
        .filter(|p| p.get("fix").is_some() && (!p["score"].is_null() || p["id"] == "fit"))
        .collect();
    let sc = |p: &Value| p["score"].as_f64().unwrap_or(50.);
    cand.sort_by(|a, b| {
        sc(a)
            .total_cmp(&sc(b))
            .then(weight(&s(&b["id"])).total_cmp(&weight(&s(&a["id"]))))
    });
    let weakest = cand.first().filter(|p| sc(p) < 80.).copied();
    json!({ "score": jnum(score), "parts": parts, "fix": weakest.map_or(Value::Null, |p| p["fix"].clone()), "weakest": weakest.map_or(Value::Null, |p| p["id"].clone()),
        "rows": jnum(r), "plan_id": if has_plan { plan["id"].clone() } else { Value::Null } })
}

// ---- Reading the table ------------------------------------------------------------------------------------------------
fn is_email_col(c: &ColumnRecord) -> bool {
    c.kind == "waterfall" && !truthy(&c.config["wtype"])
}
fn fit_col(cols: &[ColumnRecord]) -> Option<&ColumnRecord> {
    cols.iter()
        .find(|c| c.kind == "judge" && truthy(&c.config["plan_fit"]))
        .or_else(|| cols.iter().find(|c| c.kind == "judge"))
        .or_else(|| cols.iter().find(|c| c.kind == "input" && c.key == "fit"))
}

/// Node `listStats(table)`.
pub async fn list_stats(db: &PgPool, table: &str) -> Result<Value> {
    let entity_type: Option<Option<String>> =
        sqlx::query_scalar("select entity_type from tables where id::text = $1")
            .bind(table)
            .fetch_optional(db)
            .await?;
    let all = cols(db, table).await?;
    let rows = super::tbl::row_count(db, table).await?;
    let entity = if entity_type.flatten().unwrap_or_default().contains("person")
        || all.iter().any(|c| c.key == "full_name")
    {
        "person"
    } else {
        "company"
    };

    let mut fit = Value::Null;
    if let Some(fc) = fit_col(&all) {
        let (mut judged, mut keep, mut unsure, mut drop) = (0i64, 0i64, 0i64, 0i64);
        let expr = if fc.kind == "judge" {
            "c.value->'data'->>'verdict'"
        } else {
            "lower(c.value->>'display')"
        };
        let got: Vec<(Option<String>, i64)> = sqlx::query_as(&format!("select {expr}, count(*) from cells c where c.column_id = $1 and c.status = 'done' group by 1")).bind(fc.id).fetch_all(db).await?;
        for (v, k) in got {
            let v = v.unwrap_or_default();
            let slot = if (v.contains("keep") || v.contains("fit") || v.contains("yes"))
                && !v.contains("un")
            {
                Some(&mut keep)
            } else if v.contains("drop") || v.contains("no") {
                Some(&mut drop)
            } else if v.contains("unsure") {
                Some(&mut unsure)
            } else {
                None
            };
            if let Some(x) = slot {
                *x += k;
                judged += k;
            }
        }
        fit = json!({ "judged": judged, "keep": keep, "unsure": unsure, "drop": drop });
    }

    let fact =
        Regex::new(r"listed_in|categor|industry|niche|vertical|sub_?industry|^type$|business_type")
            .expect("re");
    let mut facts = vec![];
    for c in all
        .iter()
        .filter(|c| fact.is_match(&c.key) && c.kind != "action")
    {
        let (filled, d): (i64, i64) = sqlx::query_as("select count(*), count(distinct lower(trim(value->>'display'))) from cells where column_id = $1 and status = 'done' and trim(coalesce(value->>'display','')) <> ''").bind(c.id).fetch_one(db).await?;
        if filled == 0 {
            continue;
        }
        let top: Option<(Option<String>, i64)> = sqlx::query_as("select min(trim(value->>'display')), count(*) from cells where column_id = $1 and status = 'done' and trim(coalesce(value->>'display','')) <> '' group by lower(trim(value->>'display')) order by 2 desc limit 1").bind(c.id).fetch_optional(db).await?;
        let (tv, tn) = top.unwrap_or((None, 0));
        facts.push(json!({ "key": c.key, "label": c.name, "filled": filled, "top": tv.unwrap_or_default(), "topN": tn, "distinct": d }));
    }

    let lc = all.iter().find(|c| c.key == "listed_in");
    let sc = all.iter().find(|c| c.key == "source");
    let listed: i64 = match lc {
        Some(lc) => sqlx::query_scalar("select count(*) from rows r join cells l on l.row_id = r.id and l.column_id = $2 and l.status = 'done' and trim(coalesce(l.value->>'display','')) <> '' left join cells s on s.row_id = r.id and s.column_id = $3 where r.table_id::text = $1 and coalesce(s.value->>'display','') <> 'Shared database'")
            .bind(table).bind(lc.id).bind(sc.map(|c| c.id)).fetch_one(db).await?,
        None => 0,
    };

    let mut views = vec![];
    let vs: Vec<(String, Value)> = sqlx::query_as(
        "select name, spec from table_views where table_id::text = $1 order by created_at limit 20",
    )
    .bind(table)
    .fetch_all(db)
    .await?;
    for (name, spec) in vs {
        let filters = spec["filters"].as_array().cloned().unwrap_or_default();
        if filters.is_empty() {
            continue;
        }
        let vq = gtm_engine::tables::ViewQuery {
            filters,
            sort: None,
            sorts: vec![],
            search: Some(String::new()),
            ids: None,
            archived: None,
        };
        if let Ok(m) = gtm_engine::tables::table_view(db, table, 0, 1, Some(&vq)).await {
            views.push(json!({ "name": name, "count": js::to_number(&m["matching"]) }));
        }
    }

    let ec = all.iter().find(|c| is_email_col(c));
    let mut email =
        json!({ "col": ec.map(|c| c.key.clone()), "found": 0, "untried": 0, "misses": 0 });
    if let Some(ec) = ec {
        let (found, misses, untried): (i64, i64, i64) = sqlx::query_as("select count(*) filter (where c.status = 'done'), count(*) filter (where c.status in ('no_result','error')), count(*) filter (where c.row_id is null or c.status in ('empty')) from rows r left join cells c on c.row_id = r.id and c.column_id = $2 where r.table_id::text = $1")
            .bind(table).bind(ec.id).fetch_one(db).await?;
        email["found"] = json!(found);
        email["misses"] = json!(misses);
        email["untried"] = json!(untried);
        let ids: Vec<uuid::Uuid> = all
            .iter()
            .filter(|c| is_email_col(c))
            .map(|c| c.id)
            .collect();
        if ids.len() > 1 {
            let n: i64 = sqlx::query_scalar("select count(distinct row_id) from cells where column_id = any($1) and status = 'done'").bind(&ids).fetch_one(db).await?;
            email["found"] = json!(n);
        }
    }
    if let Some(ic) = all
        .iter()
        .find(|c| c.kind == "input" && (c.key == "email" || c.key == "work_email"))
    {
        let n: i64 = sqlx::query_scalar("select count(*) from cells where column_id = $1 and status = 'done' and value->>'display' like '%@%'").bind(ic.id).fetch_one(db).await?;
        email["found"] = json!(email["found"].as_i64().unwrap_or(0).max(n));
    }

    let people = entity == "person"
        || all.iter().any(|c| {
            c.config["op"] == "decision_maker"
                || c.config["op"] == "people.at_company"
                || c.key == "contact"
        });
    let sigk = Regex::new("hiring|signal|funding|news|job_change").expect("re");
    let signals = all.iter().any(|c| {
        [
            "hiring.signals",
            "signal.news",
            "signal.funding",
            "job_change",
        ]
        .iter()
        .any(|o| c.config["op"] == *o)
            || (c.kind != "input" && sigk.is_match(&c.key))
    });
    Ok(
        json!({ "rows": rows, "entity": entity, "fit": fit, "facts": facts, "listed": listed, "views": views, "email": email, "people": people, "signals": signals }),
    )
}

pub async fn plan_for(db: &PgPool, table: &str) -> Result<Value> {
    let r: Option<(uuid::Uuid, Value)> = sqlx::query_as("select id, market from list_plans where table_id::text = $1 order by created_at desc limit 1").bind(table).fetch_optional(db).await?;
    Ok(match r {
        Some((id, m)) => {
            json!({ "id": id.to_string(), "mode": if m["mode"].is_null() { json!("focused") } else { m["mode"].clone() }, "about": jnum(super::tbl::numd(&m["about"], 0.)) })
        }
        None => Value::Null,
    })
}

/// Node `listScore(ws, table)`.
pub async fn list_score(db: &PgPool, ws: &str, table: &str) -> Result<Value> {
    let st = list_stats(db, table).await?;
    let mut credits = json!({ "fit": jnum(cfu(gtm_engine::credits::JUDGE_USD * f(&st["rows"]))) });
    let e = &st["email"];
    if truthy(&e["col"]) && (truthy(&e["untried"]) || truthy(&e["misses"])) {
        let key = s(&e["col"]);
        if let Some(c) = cols(db, table).await?.into_iter().find(|c| c.key == key) {
            let rows = if truthy(&e["untried"]) {
                e["untried"].as_i64().unwrap_or(0)
            } else {
                e["misses"].as_i64().unwrap_or(0)
            };
            credits["emails"] =
                super::columns::estimate(db, ws, &c.kind, &c.config, rows).await?["up"].clone();
        }
    }
    Ok(score_list(&st, &plan_for(db, table).await?, &credits))
}

async fn email_rows(db: &PgPool, table: &str, key: &str, retry: bool) -> Result<Vec<String>> {
    let Some(col) = cols(db, table).await?.into_iter().find(|c| c.key == key) else {
        return Ok(vec![]);
    };
    let sql = if retry {
        "select r.id::text from rows r join cells c on c.row_id = r.id and c.column_id = $2 where r.table_id::text = $1 and c.status in ('no_result','error') order by r.position"
    } else {
        "select r.id::text from rows r left join cells c on c.row_id = r.id and c.column_id = $2 where r.table_id::text = $1 and (c.row_id is null or c.status = 'empty') order by r.position"
    };
    Ok(sqlx::query_scalar(sql)
        .bind(table)
        .bind(col.id)
        .fetch_all(db)
        .await?)
}

/// Node `fixList(ws, table, kind)`: find the missing work emails, or add and run an ICP fit check.
pub async fn fix_list(db: &PgPool, ws: &str, table: &str, kind: &str) -> Result<Value> {
    super::tbl::own(db, ws, table).await?;
    if kind == "run_emails" {
        let st = list_stats(db, table).await?;
        let Some(key) = st["email"]["col"].as_str().map(str::to_owned) else {
            return say("Add a work email column first");
        };
        let ids = email_rows(db, table, &key, !truthy(&st["email"]["untried"])).await?;
        if ids.is_empty() {
            return Ok(json!({ "ran": 0, "key": key }));
        }
        let (run_id, _) =
            super::tbl::run(db, table, std::slice::from_ref(&key), "ui", Some(&ids)).await?;
        return Ok(json!({ "ran": ids.len(), "key": key, "run_id": run_id }));
    }
    let all = cols(db, table).await?;
    if fit_col(&all).is_some_and(|c| c.kind == "judge") {
        return say("This table already has a fit check");
    }
    let icp = super::settings::get_settings(db, ws).await?["icp"].clone();
    let inds = super::tbl::strs(&icp["industries"]);
    if inds.is_empty() && !truthy(&icp["offer"]) {
        return say("Set your ICP first, in Settings");
    }
    let has = |k: &str| all.iter().any(|c| c.key == k);
    let who = if has("company") {
        "{{company}}"
    } else if has("domain") {
        "{{domain}}"
    } else {
        return say("Fit needs a company or domain column");
    };
    let (mn, mx) = (&icp["employees_min"], &icp["employees_max"]);
    let size = if truthy(mn) || truthy(mx) {
        let lo = if mn.is_null() { "1".to_string() } else { s(mn) };
        let hi = if truthy(mx) && js::to_number(mx) < 100000. {
            s(mx)
        } else {
            "any number of".into()
        };
        format!(" with {lo} to {hi} employees")
    } else {
        String::new()
    };
    let never = super::tbl::strs(&icp["never"]);
    let never = if never.is_empty() {
        String::new()
    } else {
        format!(", and not one of: {}", never.join(", "))
    };
    let what = if inds.is_empty() {
        format!("a business that would buy {}", s(&icp["offer"]))
    } else {
        format!("a {} business", inds.join(" or "))
    };
    let mut context = Map::new();
    for k in [
        "company",
        "domain",
        "employees",
        "industry",
        "category",
        "listed_in",
        "title",
    ] {
        if has(k) {
            context.insert(k.into(), json!(format!("{{{{{k}}}}}")));
        }
    }
    let key = if has("fit") { "icp_fit" } else { "fit" };
    gtm_engine::tables::add_column(db, table, &gtm_engine::tables::ColumnSpec {
        key: key.into(),
        name: "ICP fit".into(),
        kind: "judge".into(),
        config: json!({ "question": format!("Is {who} {what}{size}{never}?"), "context": context, "accept_above": 0.6, "reject_below": 0.3 }),
        run_condition: None,
    })
    .await?;
    let r = gtm_engine::runs::create_run(db, table, &[key.to_string()], "ui", None, false).await?;
    Ok(json!({ "ran": r.total, "key": key, "run_id": r.run_id.to_string() }))
}

// ---- Route ------------------------------------------------------------------------------------------------------------
/// GET /api/outbound/listscore?table_id= (guard: view). "Unknown table" for another workspace's table.
pub async fn listscore_get(
    db: &PgPool,
    _data: Option<&gtm_providers::Providers>,
    ws: &str,
    q: &HashMap<String, String>,
) -> Result<Value> {
    let t = q.get("table_id").cloned().unwrap_or_default();
    super::tbl::own(db, ws, &t).await?;
    list_score(db, ws, &t).await
}
/// POST /api/outbound/listscore { table_id, fix } (guard: edit).
pub async fn listscore_post(
    db: &PgPool,
    _data: Option<&gtm_providers::Providers>,
    ws: &str,
    b: &Value,
) -> Result<Value> {
    let fx = s(&b["fix"]);
    if fx != "run_emails" && fx != "add_fit" {
        return say("Unknown fix");
    }
    let t = super::tbl::js_string(&b["table_id"]);
    super::tbl::own(db, ws, &t).await?;
    fix_list(db, ws, &t, &fx).await
}
