//! "Find more like these" on a good segment (Node `pipeline/outbound/more.ts`): the price first, then new rows that
//! match the segment's filters, skipping known rows and never-contact, with the table's columns run on them; Undo works
//! until anything is sent. Planned lists (`list_plans`) pull from their own sources (then new pages found the way the
//! plan found its first ones) through the list planner.

use super::tbl::{cfu, cols, jnum, js_string, s, truthy, ts};
use super::{Result, say};
use crate::toolkit::js;
use gtm_engine::ColumnRecord;
use gtm_providers::Providers;
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::collections::{HashMap, HashSet};

pub const MORE: i64 = 200;
type ViewRow = (
    String,
    Value,
    String,
    String,
    Option<Value>,
    Option<uuid::Uuid>,
);
type BatchRow = (
    String,
    String,
    Option<uuid::Uuid>,
    Option<Value>,
    Option<Value>,
);
const PER_PAGE: f64 = 12.;

fn norm(v: &Value) -> String {
    js::trim(&s(v)).to_lowercase()
}
/// `num(v)`: digits, dot and minus kept; a plain number or null.
fn numv(v: &Value) -> Option<f64> {
    let x: String = s(v)
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
        .collect();
    let ok = regex::Regex::new(r"^-?[0-9]+(\.[0-9]+)?$").expect("re");
    if ok.is_match(&x) {
        x.parse().ok()
    } else {
        None
    }
}
fn host(d: &Value) -> String {
    let x = norm(d);
    let x = x
        .strip_prefix("https://")
        .or_else(|| x.strip_prefix("http://"))
        .unwrap_or(&x)
        .to_string();
    let x = x.strip_prefix("www.").unwrap_or(&x).to_string();
    x.split('/').next().unwrap_or("").to_string()
}

/// Node `passes(values, filters)`: one filter on one value, the way a saved view reads a cell.
pub fn passes(values: &Value, filters: &Value) -> bool {
    for f in filters.as_array().into_iter().flatten() {
        let col = s(&f["col"]);
        let v = norm(&values[&col]);
        let want = norm(&f["value"]);
        let fails = match s(&f["op"]).as_str() {
            "contains" => !want.is_empty() && !v.contains(&want),
            "is" => v != want,
            "not" => v == want,
            "filled" => v.is_empty(),
            "empty" => !v.is_empty(),
            op @ ("gt" | "lt") => {
                let w = js::to_number(&json!(want));
                !want.is_empty()
                    && !w.is_nan()
                    && numv(&values[&col])
                        .is_none_or(|x| (op == "gt" && x <= w) || (op == "lt" && x >= w))
            }
            _ => false,
        };
        if fails {
            return false;
        }
    }
    true
}

/// Node `searchPatch(filters)`: a segment's filters as search filters.
pub fn search_patch(filters: &Value) -> Value {
    let size = regex::Regex::new("employ|headcount|size").expect("re");
    let place = regex::Regex::new("country|region|city|state|location").expect("re");
    let ind = regex::Regex::new("industry|category").expect("re");
    let mut out = Map::new();
    for f in filters.as_array().into_iter().flatten() {
        let k = s(&f["col"]).to_lowercase();
        let v = js::trim(&s(&f["value"])).to_string();
        let op = s(&f["op"]);
        let n = js::to_number(&json!(v));
        if size.is_match(&k) && (op == "gt" || op == "lt") && !v.is_empty() && !n.is_nan() {
            if op == "gt" {
                out.insert("size_min".into(), jnum(n + 1.));
            } else {
                out.insert("size_max".into(), jnum(n - 1.));
            }
        } else if place.is_match(&k) && op == "is" && !v.is_empty() {
            out.insert("locations".into(), json!([v]));
        } else if ind.is_match(&k) && op == "is" && !v.is_empty() {
            out.insert("industries".into(), json!([v]));
        }
    }
    Value::Object(out)
}

struct Target {
    name: String,
    table_id: String,
    table_name: String,
    pre: Value,
    post: Vec<String>,
    plan: Option<Value>,
    play: Option<(Value, f64)>,
}

/// What a segment ref (`view:<id>`) points at, when more can be found for it.
async fn resolve(db: &PgPool, ws: &str, rf: &str) -> Result<Option<Target>> {
    let Some(vid) = rf.strip_prefix("view:") else {
        return Ok(None);
    };
    let v: Option<ViewRow> = sqlx::query_as("select v.name, v.spec, v.table_id::text, t.name, t.brief, t.play_run_id from table_views v join tables t on t.id = v.table_id where v.id::text = $1 and t.workspace_id::text = $2")
        .bind(vid).bind(ws).fetch_optional(db).await?;
    let Some((name, spec, table_id, table_name, brief, run)) = v else {
        return Ok(None);
    };
    let filters: Vec<Value> = spec["filters"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| truthy(&f["col"]) && truthy(&f["op"]))
        .cloned()
        .collect();
    let all = cols(db, &table_id).await?;
    let input: HashSet<String> = all
        .iter()
        .filter(|c| c.kind == "input")
        .map(|c| c.key.clone())
        .collect();
    let pre: Vec<Value> = filters
        .iter()
        .filter(|f| input.contains(&s(&f["col"])))
        .cloned()
        .collect();
    let post: Vec<String> = filters
        .iter()
        .filter(|f| !input.contains(&s(&f["col"])))
        .map(|f| s(&f["col"]))
        .collect();
    let mut t = Target {
        name,
        table_id: table_id.clone(),
        table_name,
        pre: json!(pre),
        post,
        plan: None,
        play: None,
    };
    let plan_id = brief.as_ref().map(|b| s(&b["plan_id"])).unwrap_or_default();
    let plan: Option<Value> = sqlx::query_scalar("select to_jsonb(p) from list_plans p where workspace_id::text = $1 and (table_id::text = $2 or id::text = $3) order by created_at desc limit 1")
        .bind(ws).bind(&table_id).bind(&plan_id).fetch_optional(db).await?;
    if plan.is_some() {
        t.plan = plan;
        return Ok(Some(t));
    }
    if let Some(run) = run {
        let live: Option<Option<Value>> = sqlx::query_scalar(
            "select p.live_spec from play_runs r join plays p on p.id = r.play_id where r.id = $1",
        )
        .bind(run)
        .fetch_optional(db)
        .await?;
        let src = live
            .flatten()
            .map(|l| l["source"].clone())
            .unwrap_or(Value::Null);
        if src["type"] == "search" && truthy(&src["search"]) {
            t.play = Some((src["search"].clone(), super::tbl::numd(&src["limit"], 25.)));
            return Ok(Some(t));
        }
    }
    Ok(None)
}

/// The table's rows as plain values (input columns).
async fn table_values(db: &PgPool, table: &str) -> Result<Vec<Value>> {
    Ok(sqlx::query_scalar("select coalesce(jsonb_object_agg(col.key, c.value->>'display') filter (where col.key is not null), '{}'::jsonb) from rows r left join cells c on c.row_id = r.id and c.status = 'done' left join columns col on col.id = c.column_id and col.kind = 'input' where r.table_id::text = $1 group by r.id")
        .bind(table).fetch_all(db).await?)
}
fn name_key(v: &Value) -> String {
    let n = if !v["company"].is_null() {
        &v["company"]
    } else if !v["company_name"].is_null() {
        &v["company_name"]
    } else {
        &v["name"]
    };
    norm(n)
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect()
}
/// Which columns new rows get: the ones already run on this table (and any the segment filters on). Never sends.
async fn columns_to_run(db: &PgPool, table: &str, post: &[String]) -> Result<Vec<ColumnRecord>> {
    let all: Vec<ColumnRecord> = cols(db, table)
        .await?
        .into_iter()
        .filter(|c| {
            !["input", "action", "link", "api"].contains(&c.kind.as_str())
                && !truthy(&c.config["auto_run"])
        })
        .collect();
    let ran: Vec<uuid::Uuid> = sqlx::query_scalar("select distinct column_id from cells where table_id::text = $1 and status in ('done','no_result','skipped','on_hold')").bind(table).fetch_all(db).await?;
    Ok(all
        .into_iter()
        .filter(|c| ran.contains(&c.id) || post.contains(&c.key))
        .collect())
}
fn op_usd(op: &Value) -> f64 {
    gtm_engine::registry::get_operation(&s(op)).map_or(0., |o| o.usd)
}
fn usual_usd(c: &ColumnRecord) -> f64 {
    let cfg = &c.config;
    let usd = if c.kind == "waterfall" {
        (if cfg["steps"][0].is_object() {
            op_usd(&cfg["steps"][0]["op"])
        } else {
            0.
        }) + if truthy(&cfg["verify"]) {
            op_usd(&cfg["verify"]["op"])
        } else {
            0.
        }
    } else {
        gtm_engine::credits::step_usd_per_row(&c.kind, cfg).unwrap_or(0.)
    };
    if c.run_condition.as_deref().is_some_and(|x| !x.is_empty()) {
        usd / 2.
    } else {
        usd
    }
}

// ---- plan sources ------------------------------------------------------------------------------------------------------
fn listed_as(src: &Value) -> Value {
    let k = s(&src["kind"]);
    json!({ "listed_in": if k == "maps" { "Google Maps".into() } else if k == "database" { String::new() } else { s(&src["name"]) },
        "source": if k == "maps" { "Google Maps" } else if k == "database" { "Shared database" } else if truthy(&src["registry"]) { "Public registry" } else { "Directory" } })
}
fn fits(src: &Value, pre: &Value) -> bool {
    let only: Vec<Value> = pre
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| f["col"] == "listed_in" || f["col"] == "source")
        .cloned()
        .collect();
    passes(&listed_as(src), &json!(only))
}
fn used_up(x: &Value) -> bool {
    x["status"] == "error"
        || (x["kind"] == "directory" && x["status"] == "pulled" && !truthy(&x["note"]))
        || (x["kind"] == "maps" && x["status"] == "pulled")
}
/// Plan sources in the order they're tried (indices): ones it pulled with more left, then ones it didn't pull, shared
/// databases last unless the plan used them.
fn order_idx(sources: &[Value], pre: &Value) -> (Vec<usize>, Vec<usize>) {
    let ok: Vec<usize> = (0..sources.len())
        .filter(|i| !used_up(&sources[*i]) && fits(&sources[*i], pre))
        .collect();
    let is_db = |i: &usize| sources[*i]["kind"] == "database";
    let pulled = |i: &usize| sources[*i]["status"] == "pulled";
    let mut first: Vec<usize> = ok
        .iter()
        .copied()
        .filter(|i| !is_db(i) && pulled(i))
        .collect();
    first.extend(ok.iter().copied().filter(|i| is_db(i) && pulled(i)));
    first.extend(ok.iter().copied().filter(|i| !is_db(i) && !pulled(i)));
    let last = ok
        .iter()
        .copied()
        .filter(|i| is_db(i) && !pulled(i))
        .collect();
    (first, last)
}
fn order(sources: &[Value], pre: &Value) -> (Vec<Value>, Vec<Value>) {
    let (a, b) = order_idx(sources, pre);
    (
        a.into_iter().map(|i| sources[i].clone()).collect(),
        b.into_iter().map(|i| sources[i].clone()).collect(),
    )
}

pub fn line_of(added: i64, already: i64, blocked: i64) -> String {
    let mut p = vec![if added > 0 {
        format!("Added {}", js::locale(added as f64))
    } else {
        "Nothing new found".into()
    }];
    if already > 0 {
        p.push(format!(
            "{} already on your list",
            js::locale(already as f64)
        ));
    }
    if blocked > 0 {
        p.push(format!("{} on never-contact", js::locale(blocked as f64)));
    }
    p.join(" · ")
}

/// Node `quote(ws, ref)`: the price, before anything runs.
/// The Outbound loop's "Find more" button shows only on a segment that points somewhere (Node `resolve(...) != null`).
pub async fn can_find_more(db: &PgPool, ws: &str, rf: &str) -> bool {
    matches!(resolve(db, ws, rf).await, Ok(Some(_)))
}

pub async fn quote(db: &PgPool, ws: &str, rf: &str) -> Result<Value> {
    let Some(t) = resolve(db, ws, rf).await? else {
        return Ok(
            json!({ "ok": false, "why": "Only segments of a planned list or a search play can find more" }),
        );
    };
    let vals = table_values(db, &t.table_id).await?;
    let rate = if vals.is_empty() {
        1.
    } else {
        vals.iter().filter(|v| passes(v, &t.pre)).count() as f64 / vals.len() as f64
    }
    .max(0.1);
    let need = ((MORE as f64 * 1.15) / rate).ceil();
    let mut pull = 0.;
    if let Some(plan) = &t.plan {
        let sources = plan["sources"].as_array().cloned().unwrap_or_default();
        let (first, last) = order(&sources, &t.pre);
        let mut left = need;
        for x in first.iter().chain(last.iter()) {
            if left <= 0. {
                break;
            }
            let unit = js::to_number(&x["unit_credits"]);
            match s(&x["kind"]).as_str() {
                "directory" => {
                    let est = js::to_number(&x["est"]);
                    let cap = if truthy(&x["est"]) {
                        PER_PAGE.max(est - super::tbl::numd(&x["pulled"], 0.))
                    } else {
                        left
                    };
                    let pages = 30f64.min((left.min(cap) / PER_PAGE).ceil());
                    pull += pages * unit;
                    left -= pages * PER_PAGE;
                }
                "maps" => {
                    let n = x["places"].as_array().map_or(0., |a| a.len() as f64);
                    pull += n * unit;
                    left -= n * 20.;
                }
                _ => {
                    pull += left * unit;
                    left = 0.;
                }
            }
        }
    }
    let run = columns_to_run(db, &t.table_id, &t.post).await?;
    let per_row: f64 = run.iter().map(usual_usd).sum();
    let credits = ((pull + cfu(per_row * MORE as f64)) * 1e4).round() / 1e4;
    let last: Option<Value> = sqlx::query_scalar(&format!("select jsonb_build_object('id', id, 'added', added, 'already', already, 'blocked', blocked, 'status', status, 'created_at', {}) from outbound_more where workspace_id::text = $1 and ref = $2 and created_at > now() - interval '7 days' order by created_at desc limit 1", ts("created_at")))
        .bind(ws).bind(rf).fetch_optional(db).await?;
    let last = match last {
        Some(mut l) if l["status"] == "done" => {
            l["line"] = json!(line_of(
                l["added"].as_i64().unwrap_or(0),
                l["already"].as_i64().unwrap_or(0),
                l["blocked"].as_i64().unwrap_or(0)
            ));
            l
        }
        _ => Value::Null,
    };
    Ok(
        json!({ "ok": true, "ref": rf, "name": t.name, "table_id": t.table_id, "table_name": t.table_name, "want": MORE, "credits": jnum(credits),
        "steps": run.iter().map(|c| c.name.clone()).collect::<Vec<_>>(), "last": last }),
    )
}

struct Picker {
    want: usize,
    pre: Value,
    have_domain: HashSet<String>,
    have_name: HashSet<String>,
    never: HashSet<String>,
    picked: Vec<Value>,
    mine: HashSet<String>,
    already: i64,
    blocked: i64,
}
impl Picker {
    /// Node `consider(recs)`: the segment's new rows, skipping known ones and never-contact.
    fn consider(&mut self, recs: &[Value]) {
        for r in recs {
            if self.picked.len() >= self.want {
                return;
            }
            if !passes(r, &self.pre) {
                continue;
            }
            let (d, nm) = (host(&r["domain"]), name_key(r));
            if (!d.is_empty() && self.have_domain.contains(&d))
                || (!nm.is_empty() && self.have_name.contains(&nm))
            {
                self.already += 1;
                continue;
            }
            if !d.is_empty() && self.never.contains(&d) {
                self.blocked += 1;
                continue;
            }
            let k = if d.is_empty() { nm } else { d };
            if k.is_empty() || self.mine.contains(&k) {
                continue;
            }
            self.mine.insert(k);
            self.picked.push(r.clone());
        }
    }
}

/// Node `findMore(ws, ref)`.
pub async fn find_more(
    db: &PgPool,
    data: Option<&Providers>,
    ws: &str,
    rf: &str,
    want: Option<f64>,
) -> Result<Value> {
    let Some(t) = resolve(db, ws, rf).await? else {
        return say("This segment can't find more: open its table instead");
    };
    let want = (want.unwrap_or(MORE as f64) + 0.5).floor().clamp(1., 1000.) as usize;
    let vals = table_values(db, &t.table_id).await?;
    let rate = if vals.is_empty() {
        1.
    } else {
        vals.iter().filter(|v| passes(v, &t.pre)).count() as f64 / vals.len() as f64
    }
    .max(0.1);
    let mut pk = Picker {
        want,
        pre: t.pre.clone(),
        have_domain: vals
            .iter()
            .map(|v| host(&v["domain"]))
            .filter(|x| !x.is_empty())
            .collect(),
        have_name: vals
            .iter()
            .map(name_key)
            .filter(|x| !x.is_empty())
            .collect(),
        never: super::settings::excluded_domains(db, ws).await?,
        picked: vec![],
        mine: HashSet::new(),
        already: 0,
        blocked: 0,
    };
    let mut usd = 0f64;
    let mut next_offset: Option<i64> = None;
    let before: Option<Value> = t.plan.as_ref().map(|p| {
        if p["sources"].is_null() {
            json!([])
        } else {
            p["sources"].clone()
        }
    });
    if let Some(plan) = &t.plan {
        use super::listplan as lp;
        let b = plan["breakdown"].clone();
        let mut sources: Vec<Value> = plan["sources"].as_array().cloned().unwrap_or_default();
        let extra = search_patch(&t.pre);
        let pid = s(&plan["id"]);
        let (first, last) = order_idx(&sources, &t.pre);
        // One source: read it, keep what's new for the segment, and note what it gave.
        macro_rules! pull_from {
            ($i:expr) => {{
                let i: usize = $i;
                let left = (want - pk.picked.len()) as f64;
                let had = pk.picked.len();
                let prior: i64 = sqlx::query_scalar("select coalesce(max(next_offset), 0)::int8 from outbound_more where workspace_id::text = $1 and table_id::text = $2").bind(ws).bind(&t.table_id).fetch_one(db).await?;
                let is_db = sources[i]["kind"] == "database";
                let offset = if is_db {
                    Some((prior as f64).max(super::tbl::numd(&sources[i]["pulled"], 0.)))
                } else {
                    None
                };
                let o = lp::Gather {
                    pages: jnum(30f64.min((left / rate / PER_PAGE).ceil() + 1.)),
                    limit: jnum(1000f64.min((left / rate).ceil() + 20.)),
                    offset: offset.map_or(Value::Null, jnum),
                    extra: if is_db { Some(extra.clone()) } else { None },
                };
                let (rows, u) = lp::gather_from(&lp::Live { db, data, ws }, &b, &mut sources[i], &o).await?;
                usd += u;
                pk.consider(&rows);
                if is_db {
                    next_offset = Some((offset.unwrap_or(0.) + rows.len() as f64) as i64);
                }
                let x = &mut sources[i];
                x["status"] = json!("pulled");
                x["pulled"] = jnum(super::tbl::numd(&x["pulled"], 0.) + (pk.picked.len() - had) as f64);
                let spent = if x["credits_used"].is_null() { 0. } else { js::to_number(&x["credits_used"]) };
                x["credits_used"] = jnum(spent + cfu(u));
            }};
        }
        for i in first {
            if pk.picked.len() >= want {
                break;
            }
            pull_from!(i);
        }
        // The plan's sources are used up: look for new pages the way the plan found its first ones.
        let mut shift = (0usize, 0usize);
        if pk.picked.len() < want {
            let known: HashSet<String> = sources.iter().map(|x| js_string(&x["id"])).collect();
            let found: Vec<Value> =
                lp::find_sources(db, data, ws, super::writer_mock(), &b, &plan["market"])
                    .await?
                    .into_iter()
                    .filter(|x| {
                        x["kind"] == "directory"
                            && !known.contains(&js_string(&x["id"]))
                            && fits(x, &t.pre)
                    })
                    .collect();
            let at = sources
                .iter()
                .position(|x| x["kind"] != "directory")
                .unwrap_or(sources.len());
            let n = found.len();
            for (k, x) in found.into_iter().enumerate() {
                sources.insert(at + k, x);
            }
            shift = (at, n);
            for i in at..at + n {
                if pk.picked.len() >= want {
                    break;
                }
                pull_from!(i);
            }
        }
        for i in last {
            if pk.picked.len() >= want {
                break;
            }
            pull_from!(if i >= shift.0 { i + shift.1 } else { i });
        }
        lp::save_sources(db, &pid, &sources).await?;
    } else if let Some((search, limit)) = &t.play {
        let patch = search_patch(&t.pre);
        let mut q = search.clone();
        if truthy(&patch["size_min"]) {
            q["employees_min"] = patch["size_min"].clone();
        }
        if truthy(&patch["size_max"]) {
            q["employees_max"] = patch["size_max"].clone();
        }
        if !patch["locations"].is_null() {
            q["countries"] = patch["locations"].clone();
        }
        if let Some(i) = patch["industries"].as_array() {
            let mut k = search["keywords"].as_array().cloned().unwrap_or_default();
            k.extend(i.iter().cloned());
            q["keywords"] = json!(k);
        }
        let prior: i64 = sqlx::query_scalar("select coalesce(max(next_offset), 0)::int8 from outbound_more where workspace_id::text = $1 and table_id::text = $2").bind(ws).bind(&t.table_id).fetch_one(db).await?;
        let mut offset = prior.max(*limit as i64).max(vals.len() as i64);
        for _ in 0..8 {
            if pk.picked.len() >= want {
                break;
            }
            let mut input = q.clone();
            input["limit"] = json!(100);
            input["offset"] = json!(offset);
            let r = super::tbl::call(db, data, ws, "company.search", &input, "_more").await?;
            if r.kind == "error" {
                return say(r.message.unwrap_or_else(|| "Search failed".into()));
            }
            usd += r.cost_usd;
            let items = if r.kind == "hit" {
                r.data
                    .and_then(|d| d.as_array().cloned())
                    .unwrap_or_default()
            } else {
                vec![]
            };
            offset += 100;
            if items.is_empty() {
                break;
            }
            let had = pk.picked.len();
            let recs: Vec<Value> = items
                .iter()
                .map(|i| json!({ "company": i["company"], "domain": i["domain"], "employees": i["employees"], "country": i["country"] }))
                .collect();
            pk.consider(&recs);
            if pk.picked.len() == had {
                break;
            }
        }
        next_offset = Some(offset);
    }
    let credits = cfu(usd);
    let after: Option<Value> = match &t.plan {
        Some(p) => {
            sqlx::query_scalar("select sources from list_plans where id::text = $1")
                .bind(s(&p["id"]))
                .fetch_optional(db)
                .await?
        }
        None => None,
    };
    let plan_id: Option<String> = t.plan.as_ref().map(|p| s(&p["id"]));
    let (picked, mut already, blocked) = (pk.picked, pk.already, pk.blocked);
    let batch: String = sqlx::query_scalar("insert into outbound_more (workspace_id, ref, table_id, added, already, blocked, credits, next_offset, plan_id, sources_before, sources_after) values ($1::uuid,$2,$3::uuid,0,$4,$5,$6,$7,$8::uuid,$9,$10) returning id::text")
        .bind(ws).bind(rf).bind(&t.table_id).bind(already as i32).bind(blocked as i32).bind(credits).bind(next_offset.map(|o| o as i32))
        .bind(plan_id).bind(before).bind(after).fetch_one(db).await?;
    let mut added = 0i64;
    if !picked.is_empty() {
        let src = format!("more:{batch}");
        let with_domain: Vec<Value> = picked
            .iter()
            .filter(|r| truthy(&r["domain"]))
            .cloned()
            .collect();
        let _ = super::search::index_companies(db, &with_domain).await;
        gtm_engine::tables::add_rows(db, &t.table_id, &picked, &src).await?;
        let ids: Vec<String> = sqlx::query_scalar(
            "select id::text from rows where table_id::text = $1 and source = $2",
        )
        .bind(&t.table_id)
        .bind(&src)
        .fetch_all(db)
        .await?;
        added = ids.len() as i64;
        already += picked.len() as i64 - added;
        let keys: Vec<String> = columns_to_run(db, &t.table_id, &t.post)
            .await?
            .into_iter()
            .map(|c| c.key)
            .collect();
        if added > 0 && !keys.is_empty() {
            super::tbl::run(db, &t.table_id, &keys, "more", Some(&ids)).await?;
        }
    }
    sqlx::query("update outbound_more set added = $2, already = $3 where id::text = $1")
        .bind(&batch)
        .bind(added as i32)
        .bind(already as i32)
        .execute(db)
        .await?;
    Ok(
        json!({ "id": batch, "ref": rf, "table_id": t.table_id, "added": added, "already": already, "blocked": blocked, "credits": jnum(credits), "checking": !t.post.is_empty(), "line": line_of(added, already, blocked) }),
    )
}

/// Node `undoMore(ws, id)`: the added rows go, unless something was sent to any of them.
pub async fn undo_more(db: &PgPool, ws: &str, id: &str) -> Result<Value> {
    let b: Option<BatchRow> = sqlx::query_as("select table_id::text, status, plan_id, sources_before, sources_after from outbound_more where id::text = $1 and workspace_id::text = $2")
        .bind(id).bind(ws).fetch_optional(db).await?;
    let Some((table, status, plan, before, after)) = b else {
        return say("Nothing to undo");
    };
    if status != "done" {
        return Ok(json!({ "ok": true, "removed": 0 }));
    }
    let src = format!("more:{id}");
    let sent: Option<i32> = sqlx::query_scalar("select 1 from sends s join rows r on r.id = s.row_id where r.table_id::text = $1 and r.source = $2 limit 1").bind(&table).bind(&src).fetch_optional(db).await?;
    if sent.is_some() {
        return say("Some were sent already");
    }
    let removed = sqlx::query("delete from rows where table_id::text = $1 and source = $2")
        .bind(&table)
        .bind(&src)
        .execute(db)
        .await?
        .rows_affected();
    if let (Some(plan), Some(before)) = (plan, before) {
        let now: Option<Value> = sqlx::query_scalar("select sources from list_plans where id = $1")
            .bind(plan)
            .fetch_optional(db)
            .await?;
        if now.is_some() && now == after {
            sqlx::query("update list_plans set sources = $2, updated_at = now() where id = $1")
                .bind(plan)
                .bind(&before)
                .execute(db)
                .await?;
        }
    }
    sqlx::query("update outbound_more set status = 'undone' where id::text = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(json!({ "ok": true, "removed": removed }))
}

// ---- Route ------------------------------------------------------------------------------------------------------------
/// GET /api/outbound/more?ref= (guard: view): the price.
pub async fn more_get(db: &PgPool, ws: &str, q: &HashMap<String, String>) -> Result<Value> {
    quote(db, ws, q.get("ref").map_or("", String::as_str)).await
}
/// POST /api/outbound/more (guard: approve): `{ ref }` finds more; `{ action: "undo", id }` takes them back.
pub async fn more_post(
    db: &PgPool,
    data: Option<&Providers>,
    ws: &str,
    b: &Value,
) -> Result<Value> {
    let str_of = |v: &Value| {
        if v.is_null() {
            String::new()
        } else {
            js_string(v)
        }
    };
    if b["action"] == "undo" {
        return undo_more(db, ws, &str_of(&b["id"])).await;
    }
    find_more(db, data, ws, &str_of(&b["ref"]), None).await
}
