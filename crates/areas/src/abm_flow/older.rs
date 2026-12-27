//! Moves the older ABM account plays onto the canvas, once per company (Node `abm-flow/older.ts`): live ones keep
//! running, the rest are paused. Their history (enrollments, run log, emails, tasks, alerts) becomes canvas `past`
//! runs marked "Before the move". The older tables are read only (except to end what was still open), so nothing
//! runs twice.
use super::graph::{graph_from_template, play_templates};
use super::js::{arr, iso, s, st, truthy};
use super::run::{go_live, random_ids, step_keys};
use super::store::{load, mutate};
use crate::abm_linkedin::R;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::{BTreeMap, HashMap, HashSet};

const LEGACY: [&str; 4] = ["pricing", "champion", "multi", "ads"];
const MAX_PAST: usize = 300;
pub const BEFORE: &str = "Before the move";

fn legacy_name(k: &str) -> &'static str {
    match k {
        "pricing" => "Tier 1 visits pricing",
        "champion" => "Champion changed jobs",
        "multi" => "Several people this week",
        _ => "Engaged on ads",
    }
}
fn by_legacy(k: &str) -> &'static str {
    match k {
        "pricing" => "tier1_pricing",
        "champion" => "champion_moved",
        "multi" => "buying_group",
        "ads" => "ads_engaged",
        _ => "",
    }
}
fn outcome(k: &str) -> String {
    match k {
        "entered" => "Entered",
        "drafted" => "Email drafted",
        "task" => "Task for the owner",
        "alert" => "Owner told",
        "skipped" => "Skipped",
        "stopped" => "Stopped",
        "done" => "Done",
        "sent" => "Email sent",
        "waiting" => "Waiting",
        x => x,
    }
    .to_owned()
}
fn act_status(k: &str) -> String {
    match k {
        "writing" => "being written",
        "waiting_ai" => "waiting for the AI",
        "failed" => "couldn't be written",
        "review" => "waiting in Review",
        "sending" => "sending",
        "sent" => "sent",
        "skipped" => "not sent",
        "stopped" => "stopped",
        "open" => "open",
        "done" => "done",
        x => x,
    }
    .to_owned()
}
fn ms(t: &Value) -> f64 {
    chrono::DateTime::parse_from_rfc3339(st(t)).map_or(0.0, |d| d.timestamp_millis() as f64)
}
fn dom(d: &Value) -> String {
    let x = if d.is_null() {
        String::new()
    } else {
        s(d).to_lowercase()
    };
    let x = x
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let x = x.strip_prefix("www.").unwrap_or(x);
    x.split('/').next().unwrap_or("").to_owned()
}

/// The canvas play an older one becomes: its template's graph (or an empty Start for a blank one).
fn canvas_play(old: &Value) -> Value {
    let ts = play_templates();
    let t = ts.iter().find(|x| {
        x["key"] == old["template"]
            || (truthy(&old["legacy"]) && x["key"] == by_legacy(st(&old["legacy"])))
    });
    let mut ids = random_ids();
    let g = match t {
        Some(t) => graph_from_template(t, &mut ids),
        None => {
            json!({ "nodes": [{ "id": "start", "kind": "start", "x": 40, "y": 260, "start": { "stage": false, "picked": [], "only": "all", "leaveDays": 45 } }], "edges": [] })
        }
    };
    let stage = t.map_or("target".to_owned(), |t| s(&t["stage"]));
    let keys = step_keys(&g);
    let steps: Vec<Value> = arr(&g["nodes"])
        .iter()
        .filter(|x| x["kind"] == "do")
        .map(|x| {
            let id = s(&x["id"]);
            let key = keys.get(&id).cloned().unwrap_or_else(|| if truthy(&x["tpl"]) { s(&x["tpl"]) } else { id });
            json!({ "key": key, "name": if truthy(&x["tpl"]) { s(&x["tpl"]) } else { "Step".into() }, "kind": "to", "sub": "" })
        })
        .collect();
    json!({ "id": format!("play-{}", s(&old["id"])), "name": old["name"], "stage": stage, "stops": format!("it moves on from {stage}"), "on": false,
        "steps": steps, "cells": {}, "version": 1, "flow": [], "graph": g, "graphs": { "1": g } })
}

fn find_step<'a>(spec: Option<&'a Value>, id: &str) -> Option<&'a Value> {
    fn walk<'a>(xs: Vec<&'a Value>, id: &str) -> Option<&'a Value> {
        for x in xs {
            if st(&x["id"]) == id {
                return Some(x);
            }
            let kids: Vec<&Value> = arr(&x["then"]).iter().chain(arr(&x["else"])).collect();
            if let Some(f) = walk(kids, id) {
                return Some(f);
            }
        }
        None
    }
    let spec = spec?;
    let all: Vec<&Value> = arr(&spec["steps"])
        .iter()
        .chain(
            arr(&spec["people"]["routes"])
                .iter()
                .flat_map(|r| arr(&r["steps"])),
        )
        .collect();
    walk(all, id)
}

struct G {
    key: String,
    account: Value,
    signal: Value,
    rows: Vec<Value>,
    ens: Vec<Value>,
    acts: Vec<Value>,
    start: f64,
}

/// The rows an older play's history comes from.
pub struct History<'a> {
    pub runs: &'a [Value],
    pub ens: &'a [Value],
    pub acts: &'a [Value],
    /// "{play}:{version}" → spec
    pub specs: &'a HashMap<String, Value>,
    pub accs: &'a HashMap<String, Value>,
}

/// One older play's history as canvas runs: per enrollment batch or per signal, newest first.
pub fn past_runs(old: &Value, h: &History, doc: &Value) -> Vec<Value> {
    let keys: Vec<String> = [&old["id"], &old["legacy"]]
        .iter()
        .filter(|v| truthy(v))
        .map(|v| s(v))
        .collect();
    let en_by: BTreeMap<String, &Value> = h
        .ens
        .iter()
        .filter(|e| e["play_id"] == old["id"])
        .map(|e| (s(&e["id"]), e))
        .collect();
    let mut groups: Vec<G> = vec![];
    fn group<'g>(
        groups: &'g mut Vec<G>,
        key: String,
        account: &Value,
        signal: &Value,
        at: f64,
    ) -> &'g mut G {
        let i = match groups.iter().position(|g| g.key == key) {
            Some(i) => i,
            None => {
                groups.push(G {
                    key,
                    account: account.clone(),
                    signal: signal.clone(),
                    rows: vec![],
                    ens: vec![],
                    acts: vec![],
                    start: at,
                });
                groups.len() - 1
            }
        };
        let g = &mut groups[i];
        g.start = g.start.min(at);
        g
    }
    // Node inserts enrolments in Map order (query order); keep that order.
    for e in h.ens.iter().filter(|e| e["play_id"] == old["id"]) {
        group(
            &mut groups,
            format!("b:{}", s(&e["batch"])),
            &e["account_id"],
            &Value::Null,
            ms(&e["started_at"]),
        )
        .ens
        .push(e.clone());
    }
    for r in h.runs.iter().filter(|x| keys.contains(&s(&x["play"]))) {
        let e = if truthy(&r["enrolment_id"]) {
            en_by.get(&s(&r["enrolment_id"])).copied()
        } else {
            None
        };
        let key = match e {
            Some(e) => format!("b:{}", s(&e["batch"])),
            None if truthy(&r["signal_id"]) => format!("s:{}", s(&r["signal_id"])),
            None => format!("r:{}", s(&r["id"])),
        };
        let acc = if r["account_id"].is_null() {
            e.map_or(Value::Null, |e| e["account_id"].clone())
        } else {
            r["account_id"].clone()
        };
        group(&mut groups, key, &acc, &r["signal_id"], ms(&r["at"]))
            .rows
            .push(r.clone());
    }
    for x in h.acts.iter().filter(|y| keys.contains(&s(&y["play"]))) {
        // An email, task or alert belongs to the start it came from: its signal, else the latest start on that account before it.
        let t = ms(&x["created_at"]);
        let by_signal = if truthy(&x["signal_id"]) {
            groups.iter().position(|y| y.signal == x["signal_id"])
        } else {
            None
        };
        let i = by_signal.or_else(|| {
            groups
                .iter()
                .enumerate()
                .filter(|(_, y)| y.account == x["account_id"] && y.start <= t + 60_000.0)
                .max_by(|a, b| a.1.start.total_cmp(&b.1.start))
                .map(|(i, _)| i)
        });
        match i {
            Some(i) => groups[i].acts.push(x.clone()),
            None => group(
                &mut groups,
                format!("a:{}", s(&x["id"])),
                &x["account_id"],
                &x["signal_id"],
                t,
            )
            .acts
            .push(x.clone()),
        }
    }
    let mut out: Vec<Value> = vec![];
    for g in &groups {
        let acc = if truthy(&g.account) {
            h.accs.get(&s(&g.account))
        } else {
            None
        };
        let on = acc.and_then(|acc| {
            arr(&doc["accounts"]).iter().find(|a| {
                (truthy(&acc["domain"]) && dom(&a["domain"]) == dom(&acc["domain"]))
                    || s(&a["name"]).to_lowercase() == s(&acc["name"]).to_lowercase()
            })
        });
        let version = g
            .ens
            .first()
            .and_then(|e| e["version"].as_i64())
            .unwrap_or(1);
        let spec = h.specs.get(&format!("{}:{version}", s(&old["id"])));
        let mut steps: Vec<(Value, f64)> = vec![];
        for r in &g.rows {
            let st_ = if truthy(&r["step"]) {
                find_step(spec, st(&r["step"]))
            } else {
                None
            };
            let oc = s(&r["outcome"]);
            let label = st_.map_or_else(|| outcome(&oc), crate::abm::play_model::step_text);
            let who = if truthy(&r["person_name"]) {
                s(&r["person_name"])
            } else if st(&r["person_id"]).starts_with("job:") {
                "Past champion".into()
            } else {
                String::new()
            };
            let joined = [
                if st_.is_some() {
                    outcome(&oc)
                } else {
                    String::new()
                },
                who,
                s(&r["reason"]),
            ]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
            let t = ms(&r["at"]);
            steps.push((json!({ "node": "", "label": label, "at": iso(t), "out": if joined.is_empty() { label.clone() } else { joined }, "ok": !["skipped", "stopped", "failed"].contains(&oc.as_str()) }), t));
        }
        for x in &g.acts {
            let at = [&x["sent_at"], &x["done_at"], &x["created_at"]]
                .into_iter()
                .find(|v| !v.is_null())
                .cloned()
                .unwrap_or(Value::Null);
            let label = match st(&x["kind"]) {
                "email" => format!(
                    "Email{}",
                    if truthy(&x["person_name"]) {
                        format!(" to {}", s(&x["person_name"]))
                    } else if truthy(&x["to_email"]) {
                        format!(" to {}", s(&x["to_email"]))
                    } else {
                        String::new()
                    }
                ),
                "alert" => "Owner told".into(),
                _ => "Task".into(),
            };
            let o = [s(&x["subject"]), act_status(st(&x["status"]))]
                .into_iter()
                .filter(|x| !x.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
            let t = ms(&at);
            steps.push((json!({ "node": "", "label": label, "at": iso(t), "out": o, "ok": !["failed", "skipped", "stopped"].contains(&st(&x["status"])) }), t));
        }
        steps.sort_by(|a, b| a.1.total_cmp(&b.1));
        if steps.is_empty() && g.ens.is_empty() {
            continue;
        }
        let en_status: Vec<String> = g.ens.iter().map(|e| s(&e["status"])).collect();
        let open = en_status
            .iter()
            .any(|x| ["active", "waiting", "paused"].contains(&x.as_str()));
        let mut sorted = g.rows.clone();
        sorted.sort_by(|a, b| ms(&a["at"]).total_cmp(&ms(&b["at"])));
        let last = sorted.last();
        let ended = g
            .ens
            .iter()
            .find(|e| e["status"] == "stopped" || e["status"] == "removed");
        let status = if open {
            "stopped"
        } else if !g.ens.is_empty() {
            if en_status.iter().all(|x| x == "done") {
                "done"
            } else {
                "stopped"
            }
        } else if last.is_some_and(|l| l["outcome"] == "stopped")
            || (!g.rows.is_empty() && g.rows.iter().all(|r| r["outcome"] == "skipped"))
        {
            "stopped"
        } else {
            "done"
        };
        let note = if open {
            format!("{BEFORE} · ended when the play moved")
        } else if status == "stopped" {
            let why = ended
                .map(|e| s(&e["reason"]))
                .filter(|x| !x.is_empty())
                .or_else(|| last.map(|l| s(&l["reason"])).filter(|x| !x.is_empty()))
                .unwrap_or_else(|| "stopped".into());
            format!("{BEFORE} · {why}")
        } else {
            BEFORE.to_owned()
        };
        let updated = steps
            .iter()
            .map(|x| x.1)
            .chain(g.ens.iter().map(|e| ms(&e["updated_at"])))
            .fold(g.start, f64::max);
        let mut seen = HashSet::new();
        let path: Vec<String> = steps
            .iter()
            .map(|x| s(&x.0["label"]))
            .filter(|l| l != "Entered" && seen.insert(l.clone()))
            .collect();
        let id: String = g
            .key
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        let account_id = on.map_or_else(
            || {
                json!(format!(
                    "old:{}",
                    if truthy(&g.account) {
                        s(&g.account)
                    } else {
                        "none".into()
                    }
                ))
            },
            |a| a["id"].clone(),
        );
        let account_name = on
            .map(|a| a["name"].clone())
            .or_else(|| acc.map(|a| a["name"].clone()))
            .unwrap_or_else(|| json!("An account"));
        out.push(json!({ "id": format!("old-{id}"), "accountId": account_id, "accountName": account_name, "version": version, "status": status,
            "queue": [], "seen": [], "path": path, "steps": steps.into_iter().map(|x| x.0).collect::<Vec<_>>(),
            "started": iso(g.start), "updated": iso(updated), "note": note, "before": true,
            "by": if g.ens.first().is_some_and(|e| e["source"] == "manual") { "hand" } else { "trigger" } }));
    }
    out.sort_by(|a, b| st(&b["started"]).cmp(st(&a["started"])));
    out.truncate(MAX_PAST);
    out
}

async fn rows(db: &PgPool, sql: &str, company: &str, keys: &[String]) -> Vec<Value> {
    let q = format!("select coalesce(jsonb_agg(x), '[]'::jsonb) from ({sql}) x");
    let v: Option<Value> = sqlx::query_scalar(&q)
        .bind(company)
        .bind(keys)
        .fetch_one(db)
        .await
        .ok();
    v.and_then(|v| v.as_array().cloned()).unwrap_or_default()
}

/// Once per company: every older account play is on the canvas, with its history. Live older plays keep running
/// (accounts already in them don't restart); the rest come over paused. Returns how many canvas plays were made.
/// Repeats do nothing.
pub async fn move_legacy(db: &PgPool, company: &str, now_ms: i64) -> R<usize> {
    let (doc, version) = load(db, company).await?;
    if version == 0
        || !truthy(&doc["setup"]["done"])
        || (truthy(&doc["legacyMoved"]) && truthy(&doc["legacyCarried"]))
    {
        return Ok(0);
    }
    let mut defs = rows(db, "select id, name, template, legacy, status, version from abm_play_defs where company_id = $1 and $2::text[] is not null order by created_at", company, &[]).await;
    // Four older plays ran without a definition until Outbound › Plays was first opened: the ones that ran come too.
    let legacy: Vec<String> = LEGACY.iter().map(|x| (*x).to_owned()).collect();
    let ran: Vec<String> = rows(
        db,
        "select distinct play from abm_runs where company_id = $1 and play = any($2)",
        company,
        &legacy,
    )
    .await
    .iter()
    .map(|r| s(&r["play"]))
    .collect();
    let on065: Value =
        sqlx::query_scalar("select doc->'plays' from abm_settings where company_id = $1")
            .bind(company)
            .fetch_optional(db)
            .await
            .ok()
            .flatten()
            .unwrap_or(Value::Null);
    for k in LEGACY {
        if ran.iter().any(|r| r == k) && !defs.iter().any(|d| d["legacy"] == k) {
            defs.push(json!({ "id": format!("legacy-{k}"), "name": legacy_name(k), "template": by_legacy(k), "legacy": k, "status": if on065[k] == false { "paused" } else { "live" }, "version": 1 }));
        }
    }
    let keys: Vec<String> = defs
        .iter()
        .flat_map(|d| [&d["id"], &d["legacy"]])
        .filter(|v| truthy(v))
        .map(s)
        .collect();
    let ids: Vec<String> = defs.iter().map(|d| s(&d["id"])).collect();
    let (runs, ens, acts, vers) = if keys.is_empty() {
        (vec![], vec![], vec![], vec![])
    } else {
        (
            rows(db, "select r.id, r.play, r.account_id, r.person_id, r.signal_id, r.outcome, r.reason, r.at, r.step, r.enrolment_id, p.name as person_name from abm_runs r left join abm_people p on p.id = r.person_id where r.company_id = $1 and r.play = any($2) order by r.at", company, &keys).await,
            rows(db, "select id, play_id, batch, account_id, status, reason, source, version, started_at, updated_at from abm_enrolments where company_id = $1 and play_id = any($2)", company, &ids).await,
            rows(db, "select x.id, x.play, x.account_id, x.signal_id, x.kind, x.status, x.subject, x.to_email, p.name as person_name, x.created_at, x.sent_at, x.done_at from abm_actions x left join abm_people p on p.id = x.person_id where x.company_id = $1 and x.play = any($2)", company, &keys).await,
            rows(db, "select play_id, version, spec from abm_play_versions where company_id = $1 and play_id = any($2)", company, &ids).await,
        )
    };
    let acc_ids: Vec<String> = runs
        .iter()
        .map(|r| &r["account_id"])
        .chain(ens.iter().map(|e| &e["account_id"]))
        .chain(acts.iter().map(|x| &x["account_id"]))
        .filter(|v| truthy(v))
        .map(s)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let accs: HashMap<String, Value> = if acc_ids.is_empty() {
        HashMap::new()
    } else {
        rows(
            db,
            "select id, name, domain from abm_accounts where company_id = $1 and id = any($2)",
            company,
            &acc_ids,
        )
        .await
        .into_iter()
        .map(|a| (s(&a["id"]), a))
        .collect()
    };
    let specs: HashMap<String, Value> = vers
        .iter()
        .map(|v| {
            (
                format!("{}:{}", s(&v["play_id"]), v["version"]),
                v["spec"].clone(),
            )
        })
        .collect();
    let h = History {
        runs: &runs,
        ens: &ens,
        acts: &acts,
        specs: &specs,
        accs: &accs,
    };
    let at = iso(now_ms as f64);
    let made = mutate(db, company, |d| {
        let mut made = 0;
        if truthy(&d["legacyMoved"]) && truthy(&d["legacyCarried"]) {
            return 0;
        }
        let first_move = !truthy(&d["legacyMoved"]);
        if d["rules"].is_null() {
            d["rules"] = super::engine::default_rules();
        }
        for old in &defs {
            let pid = format!("play-{}", s(&old["id"]));
            let pi = match arr(&d["plays"]).iter().position(|x| st(&x["id"]) == pid) {
                Some(i) => i,
                None => {
                    let pl = canvas_play(old);
                    let nodes = arr(&pl["graph"]["nodes"]).len();
                    super::js::ensure_arr(d, "plays").push(pl);
                    made += 1;
                    let i = arr(&d["plays"]).len() - 1;
                    // A live older play keeps running on the canvas; accounts already in it don't restart.
                    if first_move
                        && old["status"] == "live"
                        && old["version"].as_i64().unwrap_or(0) > 0
                        && nodes > 1
                    {
                        d["plays"][i]["on"] = json!(true);
                        let mut ids = random_ids();
                        go_live(d, i, false, now_ms, &mut ids);
                    }
                    i
                }
            };
            if !truthy(&d["legacyCarried"]) {
                let past = past_runs(old, &h, d);
                if !past.is_empty() {
                    d["plays"][pi]["past"] = json!(past);
                }
            }
        }
        if !truthy(&d["legacyMoved"]) {
            d["legacyMoved"] = json!(at);
        }
        d["legacyCarried"] = json!(at);
        made
    })
    .await?
    .unwrap_or(0);
    // Nothing runs twice: the older plays are paused and what was still open in them ends here.
    let real: Vec<String> = ids
        .into_iter()
        .filter(|x| !x.starts_with("legacy-"))
        .collect();
    if !real.is_empty() {
        sqlx::query("update abm_play_defs set status = 'paused', updated_at = now() where company_id = $1 and id = any($2) and status = 'live'").bind(company).bind(&real).execute(db).await?;
        sqlx::query("update abm_enrolments set status = 'stopped', reason = 'Moved to ABM › Plays', updated_at = now() where company_id = $1 and play_id = any($2) and status in ('active','waiting','paused')").bind(company).bind(&real).execute(db).await?;
    }
    Ok(made)
}
