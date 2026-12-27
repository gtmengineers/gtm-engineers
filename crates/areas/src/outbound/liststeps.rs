//! Plan a list, steps on the plan's own table (Node `pipeline/outbound/liststeps.ts`): 4. fit criteria from the AI,
//! judged on a 1% sample, then the rest; 5. 2–4 suggested fact columns; 7. people by two paths (LinkedIn → decision
//! maker + email waterfall; otherwise names from their own site + a built, verified address; local plans may use info@,
//! flagged "No greeting").

use super::listplan::{raw, think};
use super::tbl::{cfu, cols, jnum, row_count, s, truthy};
use super::{Result, say};
use crate::toolkit::js;
use gtm_engine::ColumnRecord;
use gtm_engine::credits::{JUDGE_USD, RESEARCH_USD};
use gtm_engine::tables::{ColumnSpec, add_column, update_column};
use serde_json::{Map, Value, json};
use sha1::{Digest, Sha1};
use sqlx::PgPool;
use std::collections::HashSet;

fn sid(x: &str) -> String {
    hex::encode(Sha1::digest(x.as_bytes()))[..8].to_string()
}
/// Node `slug`: a column key from a name.
pub fn slug(x: &str) -> String {
    let k = js::slice(&super::tbl::snake(x), 30);
    if k.is_empty() { "fact".into() } else { k }
}
fn lower1(x: &str) -> String {
    let mut c = x.chars();
    match c.next() {
        Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}
/// Node `lines(xs, max)`: a list (or text, one per line) without bullets or numbers, each at most 160 characters.
pub fn lines(xs: &Value, max: usize) -> Vec<String> {
    let items: Vec<String> = match xs.as_array() {
        Some(a) => a.iter().map(s).collect(),
        None => s(xs).split('\n').map(str::to_owned).collect(),
    };
    let ws = js::WS;
    let bullet = regex::Regex::new(&format!(r"^[{ws}]*(?:[-*•]|[0-9]+[.)])[{ws}]*")).expect("re");
    items
        .iter()
        .map(|x| js::trim(&bullet.replace(x, "")).to_string())
        .filter(|x| !x.is_empty())
        .map(|x| js::slice(&x, 160))
        .take(max)
        .collect()
}
async fn save_steps(db: &PgPool, id: &str, steps: &Value) -> Result<()> {
    sqlx::query("update list_plans set steps = $2, updated_at = now() where id::text = $1")
        .bind(id)
        .bind(steps)
        .execute(db)
        .await?;
    Ok(())
}
struct Loaded {
    p: Value,
    b: Value,
    steps: Value,
    t: Option<String>,
}
async fn load(db: &PgPool, ws: &str, id: &str) -> Result<Loaded> {
    let p = raw(db, ws, id).await?;
    let b = p["breakdown"].clone();
    let steps = if p["steps"].is_object() {
        p["steps"].clone()
    } else {
        json!({})
    };
    let t = p["table_id"].as_str().map(str::to_owned);
    Ok(Loaded { p, b, steps, t })
}
fn need(t: Option<String>) -> Result<String> {
    match t {
        Some(t) => Ok(t),
        None => say("Pull a source first"),
    }
}
fn with(steps: &Value, k: &str, v: Value) -> Value {
    let mut o = steps.as_object().cloned().unwrap_or_default();
    o.insert(k.into(), v);
    Value::Object(o)
}
fn spec(
    key: &str,
    name: &str,
    kind: &str,
    config: Value,
    run_condition: Option<String>,
) -> ColumnSpec {
    ColumnSpec {
        key: key.into(),
        name: name.into(),
        kind: kind.into(),
        config,
        run_condition,
    }
}
fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().map(js::string).collect())
        .unwrap_or_default()
}

/// 1% of the list, at least 20 and at most 100 rows (never more than the list).
pub fn sample_size(rows: i64) -> i64 {
    rows.min(20.max(100.min((rows as f64 / 100.).ceil() as i64)))
}

// ---- 4. Fit ------------------------------------------------------------------------------------------------------------
/// The stand-in criteria from the plan's breakdown.
pub fn mock_criteria(b: &Value) -> Vec<String> {
    let inds = strs(&b["industries"]).join(" or ");
    let mut out = vec![format!(
        "Is one of: {}, not a supplier, school, association or directory",
        if inds.is_empty() {
            js::tpl(&b["niche"])
        } else {
            inds
        }
    )];
    out.push(if truthy(&b["local"]) {
        "An independent business or small group, not a national chain or franchise".into()
    } else if truthy(&b["size_min"]) || truthy(&b["size_max"]) {
        format!(
            "About {} to {} people",
            if b["size_min"].is_null() {
                "1".into()
            } else {
                js::string(&b["size_min"])
            },
            if b["size_max"].is_null() {
                "any number of".into()
            } else {
                js::string(&b["size_max"])
            }
        )
    } else {
        "A business of its own, not part of a large group".into()
    });
    let locs = strs(&b["locations"]);
    if !locs.is_empty() {
        out.push(format!("Based in {}", locs.join(", ")));
    }
    out.push("Open and trading: a working website or listing".into());
    if truthy(&b["pain"]) {
        out.push(format!(
            "Likely to feel this: {}",
            lower1(&js::string(&b["pain"]))
        ));
    }
    out.truncate(6);
    out
}

/// Node `writeCriteria`: the AI writes its own criteria from the plan; the user edits or agrees before anything runs.
pub async fn write_criteria(db: &PgPool, ws: &str, mock_ai: bool, id: &str) -> Result<Value> {
    let Loaded { p, b, steps, .. } = load(db, ws, id).await?;
    let locs = strs(&b["locations"]).join(", ");
    let prompt = format!(
        r#"You check whether a company in a prospect list is a real fit for this offer, the way a careful outbound agency would before emailing anyone.
Offer: {}
Buyer: {}. Pain: {}. Why now: {}. Local businesses: {}. Locations: {}.
Write 3 to 6 short fit criteria, each one plain line a person could check from the company's listing and website (what kind of business it is, size, place, signs it's open and would feel the pain). Not titles of people, not guesses about intent.
Return {{"criteria": ["...", ...]}}"#,
        js::tpl(&p["offer"]),
        js::tpl(&b["who"]),
        js::tpl(&b["pain"]),
        js::tpl(&b["why_now"]),
        if truthy(&b["local"]) { "yes" } else { "no" },
        if locs.is_empty() { "any".into() } else { locs }
    );
    let out = think(
        mock_ai,
        &prompt,
        || json!({ "criteria": mock_criteria(&b) }),
    )
    .await?;
    let criteria = lines(&out["criteria"], 6);
    if criteria.len() < 2 {
        return say("The AI didn't write criteria; try again");
    }
    let mut fit = steps["fit"].as_object().cloned().unwrap_or_default();
    fit.insert("criteria".into(), json!(criteria));
    fit.insert("agreed".into(), json!(false));
    save_steps(db, id, &with(&steps, "fit", Value::Object(fit))).await?;
    Ok(json!(criteria))
}

/// Node `fitQuestion`: the judge's question from the agreed criteria.
pub fn fit_question(b: &Value, criteria: &[String], has_company: bool) -> String {
    let who = if has_company {
        "{{company}}"
    } else {
        "{{domain}}"
    };
    let parts: Vec<String> = criteria
        .iter()
        .enumerate()
        .map(|(i, c)| format!("({}) {}", i + 1, c.strip_suffix('.').unwrap_or(c)))
        .collect();
    format!(
        "Is {who} a fit for this list ({})? It must meet all of these: {}.",
        js::tpl(&b["who"]),
        parts.join("; ")
    )
}
fn has_company(cs: &[ColumnRecord]) -> bool {
    cs.iter().any(|c| c.key == "company")
}

/// Node `saveCriteria`: edited or agreed criteria. Changing them after a check marks the old verdicts out of date.
pub async fn save_criteria(db: &PgPool, ws: &str, id: &str, criteria: &Value) -> Result<Value> {
    let Loaded { b, steps, t, .. } = load(db, ws, id).await?;
    let c = lines(criteria, 8);
    if c.is_empty() {
        return say("Keep at least one criterion");
    }
    let mut fit = match steps["fit"].as_object() {
        Some(f) => f.clone(),
        None => {
            let mut m = Map::new();
            m.insert("criteria".into(), json!(c));
            m
        }
    };
    fit.insert("criteria".into(), json!(c));
    fit.insert("agreed".into(), json!(true));
    if let (Some(key), Some(t)) = (fit.get("key").filter(|k| truthy(k)).map(s), &t) {
        let cs = cols(db, t).await?;
        if let Some(col) = cs.iter().find(|x| x.key == key) {
            let question = fit_question(&b, &c, has_company(&cs));
            if col.config["question"].as_str() != Some(question.as_str()) {
                let mut cfg = col.config.as_object().cloned().unwrap_or_default();
                cfg.insert("question".into(), json!(question));
                update_column(db, t, &col.key, &json!({ "config": cfg }), false).await?;
            }
        }
    }
    let fit = Value::Object(fit);
    save_steps(db, id, &with(&steps, "fit", fit.clone())).await?;
    Ok(fit)
}

const CONTEXT: [&str; 12] = [
    "company",
    "domain",
    "category",
    "listed_in",
    "industry",
    "employees",
    "city",
    "region",
    "country",
    "rating",
    "reviews",
    "address",
];
fn fit_col_of<'a>(cs: &'a [ColumnRecord], plan: &str) -> Option<&'a ColumnRecord> {
    cs.iter()
        .find(|c| c.kind == "judge" && c.config["plan_fit"].as_str() == Some(plan))
}

async fn ensure_fit_column(
    db: &PgPool,
    t: &str,
    plan: &str,
    b: &Value,
    criteria: &[String],
) -> Result<String> {
    let cs = cols(db, t).await?;
    let question = fit_question(b, criteria, has_company(&cs));
    if let Some(have) = fit_col_of(&cs, plan) {
        if have.config["question"].as_str() != Some(question.as_str()) {
            let mut cfg = have.config.as_object().cloned().unwrap_or_default();
            cfg.insert("question".into(), json!(question));
            update_column(db, t, &have.key, &json!({ "config": cfg }), false).await?;
        }
        return Ok(have.key.clone());
    }
    if !cs.iter().any(|c| c.key == "company" || c.key == "domain") {
        return say("Fit needs a company or domain column");
    }
    let keys: HashSet<&str> = cs.iter().map(|c| c.key.as_str()).collect();
    let context: Map<String, Value> = CONTEXT
        .iter()
        .filter(|k| keys.contains(*k))
        .map(|k| ((*k).to_string(), json!(format!("{{{{{k}}}}}"))))
        .collect();
    let key = if keys.contains("fit") {
        "plan_fit"
    } else {
        "fit"
    };
    add_column(
        db,
        t,
        &spec(
            key,
            "Fit",
            "judge",
            json!({ "question": question, "context": context, "accept_above": 0.65, "reject_below": 0.4, "plan_fit": plan }),
            None,
        ),
    )
    .await?;
    Ok(key.into())
}

/// Node `scoreSample`: judge the 1% sample against the agreed criteria (the same rows again if the criteria change).
pub async fn score_sample(db: &PgPool, ws: &str, id: &str) -> Result<Value> {
    let Loaded { b, steps, t, .. } = load(db, ws, id).await?;
    let t = need(t)?;
    let fit = steps["fit"].clone();
    let criteria: Vec<String> = fit["criteria"]
        .as_array()
        .map(|a| a.iter().map(s).collect())
        .unwrap_or_default();
    if criteria.is_empty() {
        return say("Write the fit criteria first");
    }
    let key = ensure_fit_column(db, &t, id, &b, &criteria).await?;
    let size = sample_size(row_count(db, &t).await?);
    let sample = super::tbl::uuids(&strs(&fit["sample"]));
    let mut ids: Vec<String> = if fit["sample"].as_array().is_some_and(|a| !a.is_empty()) {
        sqlx::query_scalar("select id::text from rows where table_id::text = $1 and id = any($2)")
            .bind(&t)
            .bind(&sample)
            .fetch_all(db)
            .await?
    } else {
        vec![]
    };
    // A spread across the whole list, not the first page of one source.
    if (ids.len() as i64) < size {
        ids = sqlx::query_scalar(
            "select id::text from rows where table_id::text = $1 order by md5(id::text) limit $2",
        )
        .bind(&t)
        .bind(size)
        .fetch_all(db)
        .await?;
    }
    if ids.is_empty() {
        return say("The list is empty");
    }
    let (run, _) = super::tbl::run(db, &t, std::slice::from_ref(&key), "ui", Some(&ids)).await?;
    let mut f = fit.as_object().cloned().unwrap_or_default();
    f.insert("agreed".into(), json!(true));
    f.insert("key".into(), json!(key));
    f.insert("sample".into(), json!(ids));
    save_steps(db, id, &with(&steps, "fit", Value::Object(f))).await?;
    Ok(json!({ "ran": ids.len(), "key": key, "run_id": run }))
}

/// Node `scoreRest`: judge every row the sample didn't cover.
pub async fn score_rest(db: &PgPool, ws: &str, id: &str) -> Result<Value> {
    let Loaded { steps, t, .. } = load(db, ws, id).await?;
    let t = need(t)?;
    let key = s(&steps["fit"]["key"]);
    let col = if truthy(&steps["fit"]["key"]) {
        cols(db, &t).await?.into_iter().find(|c| c.key == key)
    } else {
        None
    };
    let Some(col) = col else {
        return say("Score the sample first");
    };
    let ids: Vec<String> = sqlx::query_scalar("select r.id::text from rows r left join cells c on c.row_id = r.id and c.column_id = $2 where r.table_id::text = $1 and (c.row_id is null or c.status <> 'done' or c.column_version <> $3) order by r.position")
        .bind(&t).bind(col.id).bind(col.version).fetch_all(db).await?;
    if ids.is_empty() {
        return Ok(json!({ "ran": 0, "key": col.key }));
    }
    let (run, _) =
        super::tbl::run(db, &t, std::slice::from_ref(&col.key), "ui", Some(&ids)).await?;
    Ok(json!({ "ran": ids.len(), "key": col.key, "run_id": run }))
}

struct Verdict {
    status: Option<String>,
    verdict: Option<String>,
    reason: Option<String>,
    p: Option<f64>,
    name: Option<String>,
    fresh: bool,
}
type VerdictRow = (
    Option<String>,
    Option<i32>,
    Option<String>,
    Option<String>,
    Option<f64>,
    Option<String>,
);
async fn verdicts(
    db: &PgPool,
    t: &str,
    col: &ColumnRecord,
    only: Option<&[String]>,
) -> Result<Vec<Verdict>> {
    let cs = cols(db, t).await?;
    let name = cs
        .iter()
        .find(|c| c.key == "company")
        .or_else(|| cs.iter().find(|c| c.key == "domain"))
        .map(|c| c.id);
    let sql = format!(
        "select c.status, c.column_version, c.value->'data'->>'verdict', c.value->'data'->>'reason', (c.value->'data'->>'probability')::float8, n.value->>'display'
           from rows r left join cells c on c.row_id = r.id and c.column_id = $2 left join cells n on n.row_id = r.id and n.column_id = $3
          where r.table_id::text = $1 {} order by r.position",
        if only.is_some() { "and r.id = any($4)" } else { "" }
    );
    let mut q = sqlx::query_as::<_, VerdictRow>(&sql)
        .bind(t)
        .bind(col.id)
        .bind(name);
    if let Some(o) = only {
        q = q.bind(super::tbl::uuids(o));
    }
    Ok(q.fetch_all(db)
        .await?
        .into_iter()
        .map(|(status, v, verdict, reason, p, name)| Verdict {
            fresh: status.as_deref() == Some("done") && v == Some(col.version),
            status,
            verdict,
            reason,
            p,
            name,
        })
        .collect())
}
#[derive(Default)]
struct Tally {
    done: i64,
    running: i64,
    keep: i64,
    unsure: i64,
    drop: i64,
}
fn tally(rows: &[Verdict]) -> Tally {
    let mut o = Tally::default();
    for r in rows {
        let v = r.verdict.as_deref().unwrap_or("");
        if r.fresh && ["keep", "unsure", "drop"].contains(&v) {
            o.done += 1;
            match v {
                "keep" => o.keep += 1,
                "unsure" => o.unsure += 1,
                _ => o.drop += 1,
            }
        } else if matches!(r.status.as_deref(), Some("queued" | "running")) {
            o.running += 1;
        }
    }
    o
}
fn tally_into(m: &mut Map<String, Value>, t: &Tally) {
    for (k, v) in [
        ("done", t.done),
        ("running", t.running),
        ("keep", t.keep),
        ("unsure", t.unsure),
        ("drop", t.drop),
    ] {
        m.insert(k.into(), json!(v));
    }
}

async fn fit_status(db: &PgPool, steps: &Value, t: Option<&str>) -> Result<Value> {
    let fit = &steps["fit"];
    if !truthy(fit) {
        return Ok(Value::Null);
    }
    let total = match t {
        Some(t) => row_count(db, t).await?,
        None => 0,
    };
    let sample: Vec<String> = strs(&fit["sample"]);
    let size = if sample.is_empty() {
        sample_size(total)
    } else {
        sample.len() as i64
    };
    let mut out = Map::new();
    if let Some(c) = fit.get("criteria") {
        out.insert("criteria".into(), c.clone());
    }
    if let Some(a) = fit.get("agreed") {
        out.insert("agreed".into(), a.clone());
    }
    out.insert("key".into(), fit.get("key").cloned().unwrap_or(Value::Null));
    let mut smp = Map::new();
    smp.insert("size".into(), json!(size));
    smp.insert("credits".into(), jnum(cfu(JUDGE_USD * size as f64)));
    smp.insert("ran".into(), json!(false));
    out.insert("sample".into(), Value::Object(smp.clone()));
    out.insert("rest".into(), Value::Null);
    let col = match (t, truthy(&fit["key"])) {
        (Some(t), true) => cols(db, t)
            .await?
            .into_iter()
            .find(|c| c.key == s(&fit["key"])),
        _ => None,
    };
    let (Some(t), Some(col)) = (t, col) else {
        return Ok(Value::Object(out));
    };
    if sample.is_empty() {
        return Ok(Value::Object(out));
    }
    let sv = verdicts(db, t, &col, Some(&sample)).await?;
    let ex = |v: &str| -> Value {
        json!(sv.iter().filter(|r| r.fresh && r.verdict.as_deref() == Some(v)).take(3)
            .map(|r| json!({ "name": r.name.clone().unwrap_or_default(), "reason": r.reason.clone().unwrap_or_default(), "p": r.p.map_or(Value::Null, jnum) }))
            .collect::<Vec<_>>())
    };
    smp.insert("ran".into(), json!(true));
    tally_into(&mut smp, &tally(&sv));
    smp.insert(
        "stale".into(),
        json!(
            sv.iter()
                .any(|r| r.status.as_deref() == Some("done") && !r.fresh)
        ),
    );
    smp.insert(
        "examples".into(),
        json!({ "keep": ex("keep"), "unsure": ex("unsure"), "drop": ex("drop") }),
    );
    out.insert("sample".into(), Value::Object(smp));
    let all = tally(&verdicts(db, t, &col, None).await?);
    let left = total - all.done - all.running;
    let mut rest = Map::new();
    tally_into(&mut rest, &all);
    rest.insert("total".into(), json!(total));
    rest.insert("left".into(), json!(left));
    rest.insert("credits".into(), jnum(cfu(JUDGE_USD * left.max(0) as f64)));
    out.insert("rest".into(), Value::Object(rest));
    Ok(Value::Object(out))
}

// ---- 5. Facts ----------------------------------------------------------------------------------------------------------
/// The stand-in facts: `[{ name, kind, question, roles? }]`.
pub fn mock_facts(b: &Value) -> Vec<Value> {
    if truthy(&b["local"]) {
        return vec![
            json!({ "name": "Books online", "kind": "yesno", "question": "Can customers book an appointment online on their website?" }),
            json!({ "name": "Locations", "kind": "band", "question": "How many locations or offices do they have?" }),
            json!({ "name": "Replies to reviews", "kind": "yesno", "question": "Does the business reply to its Google reviews?" }),
        ];
    }
    let role = b["titles"]
        .get(0)
        .filter(|v| !v.is_null())
        .map_or_else(|| "Operations".to_string(), js::string);
    vec![
        json!({ "name": js::slice(&format!("Hiring {role}"), 40), "kind": "hiring", "question": format!("Are they hiring for {role}?"), "roles": [role] }),
        json!({ "name": "Pricing page", "kind": "yesno", "question": "Does their website have a public pricing page?" }),
        json!({ "name": "Case studies", "kind": "yesno", "question": "Does their website show customer case studies or testimonials?" }),
    ]
}

/// The AI's facts, cleaned: `[{ id, name, kind, question, roles? }]`, at most 4.
pub fn normalize_facts(raw: &Value, b: &Value) -> Vec<Value> {
    raw["facts"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|f| {
            let kind = f["kind"]
                .as_str()
                .filter(|k| ["yesno", "band", "hiring"].contains(k))
                .unwrap_or("yesno");
            let name = js::slice(js::trim(&s(&f["name"])), 40);
            let question = js::slice(js::trim(&s(&f["question"])), 200);
            let mut o = json!({ "id": sid(&format!("{kind}:{name}")), "name": name, "kind": kind, "question": question });
            if kind == "hiring" {
                let role = if !f["role"].is_null() {
                    js::string(&f["role"])
                } else if let Some(t) = b["titles"].get(0).filter(|v| !v.is_null()) {
                    js::string(t)
                } else {
                    "Operations".into()
                };
                o["roles"] = json!([js::slice(&role, 60)]);
            }
            o
        })
        .filter(|f| truthy(&f["name"]) && truthy(&f["question"]))
        .take(4)
        .collect()
}

/// Node `suggestFacts`: 2–4 facts worth a column for this plan (things you can see on a site or listing).
pub async fn suggest_facts(db: &PgPool, ws: &str, mock_ai: bool, id: &str) -> Result<Value> {
    let Loaded { p, b, steps, .. } = load(db, ws, id).await?;
    let prompt = format!(
        r#"You plan a B2B prospect list for this offer: {}. Buyer: {}. Pain: {}. Local businesses: {}.
Suggest 2 to 4 facts worth adding as columns: things anyone can see on the company's website, listings or job posts that would make an email specific or show who needs this now (online booking, number of locations, a pricing page, case studies, running ads, hiring for a role). Each is either a yes/no ("yesno"), a count answered as 1, 2–5 or 6+ ("band"), or a job post for one role ("hiring", give the role).
Return {{"facts": [{{"name": 2-3 word column name, "kind": "yesno"|"band"|"hiring", "question": one plain question, "role": only for hiring}}]}}"#,
        js::tpl(&p["offer"]),
        js::tpl(&b["who"]),
        js::tpl(&b["pain"]),
        if truthy(&b["local"]) { "yes" } else { "no" }
    );
    let raw0 = think(mock_ai, &prompt, || {
        json!({ "facts": mock_facts(&b).into_iter().map(|f| {
            let mut o = json!({ "name": f["name"], "kind": f["kind"], "question": f["question"] });
            if let Some(r) = f["roles"].get(0) { o["role"] = r.clone(); }
            o
        }).collect::<Vec<_>>() })
    })
    .await?;
    let facts = normalize_facts(&raw0, &b);
    if facts.is_empty() {
        return say("The AI didn't suggest any facts; try again");
    }
    // Facts already added keep their column.
    let kept: Vec<Value> = steps["facts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|f| truthy(&f["key"]))
        .cloned()
        .collect();
    let mut seen: Vec<Value> = vec![];
    let mut all: Vec<Value> = vec![];
    for f in &kept {
        if let Some(i) = seen.iter().position(|x| *x == f["id"]) {
            all[i] = f.clone();
        } else {
            seen.push(f["id"].clone());
            all.push(f.clone());
        }
    }
    all.extend(facts.iter().filter(|f| !seen.contains(&f["id"])).cloned());
    all.truncate(6);
    save_steps(db, id, &with(&steps, "facts", json!(all))).await?;
    Ok(json!(facts))
}

fn fact_usd(f: &Value) -> f64 {
    if f["kind"] == "hiring" {
        gtm_engine::registry::get_operation("hiring.signals").map_or(0.02, |o| o.usd)
    } else {
        RESEARCH_USD
    }
}
/// Node `factSpec`: the column for a fact, on a key not taken yet.
pub fn fact_spec(f: &Value, keys: &HashSet<String>) -> Value {
    let base = slug(&s(&f["name"]));
    let mut key = base.clone();
    let mut i = 2;
    while keys.contains(&key) {
        key = format!("{base}_{i}");
        i += 1;
    }
    let about = if keys.contains("company") {
        " About {{company}} ({{domain}})."
    } else {
        " About {{domain}}."
    };
    if f["kind"] == "hiring" {
        let roles = if f["roles"].is_null() {
            json!([])
        } else {
            f["roles"].clone()
        };
        let mut config =
            json!({ "op": "hiring.signals", "input": { "domain": "{{domain}}", "roles": roles } });
        if !f["id"].is_null() {
            config["fact"] = f["id"].clone();
        }
        return json!({ "key": key, "name": f["name"], "kind": "enrichment", "config": config, "run_condition": "!!{{domain}}" });
    }
    let fields =
        json!({ "value": if f["kind"] == "band" { "One of: 1, 2–5, 6+" } else { "Yes or No" } });
    let mut config = json!({ "question": format!("{}{about} Answer from their website and listings.", js::tpl(&f["question"])), "fields": fields, "pick": "value" });
    if !f["id"].is_null() {
        config["fact"] = f["id"].clone();
    }
    json!({ "key": key, "name": f["name"], "kind": "research", "config": config, "run_condition": null })
}
fn spec_of(v: &Value) -> ColumnSpec {
    spec(
        &s(&v["key"]),
        &s(&v["name"]),
        &s(&v["kind"]),
        v["config"].clone(),
        v["run_condition"].as_str().map(str::to_owned),
    )
}

/// Rows still in play: not dropped by the plan's fit check (all rows when there's none).
async fn kept_rows(db: &PgPool, t: &str, plan: &str) -> Result<Vec<String>> {
    let cs = cols(db, t).await?;
    Ok(match fit_col_of(&cs, plan) {
        Some(fc) => sqlx::query_scalar("select r.id::text from rows r where r.table_id::text = $1 and not exists (select 1 from cells c where c.row_id = r.id and c.column_id = $2 and c.status = 'done' and c.value->'data'->>'verdict' = 'drop') order by r.position")
            .bind(t).bind(fc.id).fetch_all(db).await?,
        None => sqlx::query_scalar("select r.id::text from rows r where r.table_id::text = $1 order by r.position")
            .bind(t).fetch_all(db).await?,
    })
}

/// Node `addFact`: one suggested fact as a column, run on the rows still in play.
pub async fn add_fact(db: &PgPool, ws: &str, id: &str, fact: &Value) -> Result<Value> {
    let Loaded { steps, t, .. } = load(db, ws, id).await?;
    let t = need(t)?;
    let facts = steps["facts"].as_array().cloned().unwrap_or_default();
    let Some(f) = facts.iter().find(|x| x["id"] == *fact).cloned() else {
        return say("That fact isn't in the plan");
    };
    let cs = cols(db, &t).await?;
    if !cs.iter().any(|c| c.key == "domain") {
        return say("Facts need a website column");
    }
    let key = match f["key"]
        .as_str()
        .filter(|k| !k.is_empty() && cs.iter().any(|c| c.key == *k))
    {
        Some(k) => k.to_string(),
        None => {
            let sp = fact_spec(&f, &cs.iter().map(|c| c.key.clone()).collect());
            add_column(db, &t, &spec_of(&sp)).await?;
            s(&sp["key"])
        }
    };
    let ids = kept_rows(db, &t, id).await?;
    let run = if ids.is_empty() {
        Value::Null
    } else {
        json!(
            super::tbl::run(db, &t, std::slice::from_ref(&key), "ui", Some(&ids))
                .await?
                .0
        )
    };
    let facts: Vec<Value> = facts
        .into_iter()
        .map(|mut x| {
            if x["id"] == f["id"] {
                x["key"] = json!(key);
            }
            x
        })
        .collect();
    save_steps(db, id, &with(&steps, "facts", json!(facts))).await?;
    Ok(json!({ "key": key, "ran": ids.len(), "run_id": run }))
}

async fn facts_status(db: &PgPool, id: &str, steps: &Value, t: Option<&str>) -> Result<Value> {
    let Some(facts) = steps["facts"].as_array() else {
        return Ok(Value::Null);
    };
    let rows = match t {
        Some(t) => kept_rows(db, t, id).await?.len(),
        None => 0,
    };
    let cs = match t {
        Some(t) => cols(db, t).await?,
        None => vec![],
    };
    let mut out = vec![];
    for f in facts {
        let col = if truthy(&f["key"]) {
            cs.iter().find(|c| c.key == s(&f["key"]))
        } else {
            None
        };
        let mut o = Map::new();
        for k in ["id", "name", "kind", "question"] {
            if let Some(v) = f.get(k) {
                o.insert(k.into(), v.clone());
            }
        }
        o.insert("key".into(), col.map_or(Value::Null, |c| json!(c.key)));
        o.insert("rows".into(), json!(rows));
        o.insert("credits".into(), jnum(cfu(fact_usd(f) * rows as f64)));
        if let Some(c) = col {
            let st: Value = sqlx::query_scalar("select json_build_object('filled', count(*) filter (where status = 'done' and coalesce(value->>'display','') not in ('', 'No result'))::int, 'running', count(*) filter (where status in ('queued','running'))::int, 'done', count(*) filter (where status in ('done','no_result','skipped','error'))::int) from cells where column_id = $1")
                .bind(c.id).fetch_one(db).await?;
            for (k, v) in st.as_object().into_iter().flatten() {
                o.insert(k.clone(), v.clone());
            }
        }
        out.push(Value::Object(o));
    }
    Ok(json!(out))
}

// ---- 7. People, two paths ----------------------------------------------------------------------------------------------
const SMALL: i64 = 10;
const SITE: &str = "Their site";
const LI: &str = "LinkedIn";
type PathRow = (String, Option<String>, Option<String>, Option<String>);
struct Paths {
    linkedin: Vec<String>,
    site: Vec<String>,
    no_domain: i64,
}
/// Which path each row takes, before anything runs: local plans, Maps rows and companies under 10 people go to their
/// site.
async fn paths(db: &PgPool, t: &str, plan: &str, local: bool) -> Result<Paths> {
    let ids = kept_rows(db, t, plan).await?;
    let mut out = Paths {
        linkedin: vec![],
        site: vec![],
        no_domain: 0,
    };
    if ids.is_empty() {
        return Ok(out);
    }
    let vals: Vec<PathRow> = sqlx::query_as(
        "select r.id::text, max(case when col.key = 'domain' then c.value->>'display' end), max(case when col.key = 'source' then c.value->>'display' end),
                max(case when col.key = 'employees' then c.value->>'display' end)
           from rows r left join cells c on c.row_id = r.id and c.status = 'done' left join columns col on col.id = c.column_id and col.key in ('domain','source','employees')
          where r.id = any($1) group by r.id")
        .bind(super::tbl::uuids(&ids)).fetch_all(db).await?;
    for (id, domain, source, employees) in vals {
        if js::trim(domain.as_deref().unwrap_or("")).is_empty() {
            out.no_domain += 1;
            continue;
        }
        let emp = js::to_number(&json!(employees.unwrap_or_default().replace(',', "")));
        if local || source.as_deref() == Some("Google Maps") || (emp > 0. && emp < SMALL as f64) {
            out.site.push(id);
        } else {
            out.linkedin.push(id);
        }
    }
    Ok(out)
}
/// Node `pathExpr`: the "People from" formula.
pub fn path_expr(local: bool, keys: &HashSet<String>) -> String {
    if local {
        return format!("!!{{{{domain}}}} ? '{SITE}' : ''");
    }
    let mut tests = vec![];
    if keys.contains("source") {
        tests.push("{{source}} === 'Google Maps'".to_string());
    }
    if keys.contains("employees") {
        tests.push(format!("between({{{{employees}}}}, 1, {})", SMALL - 1));
    }
    let mid = if tests.is_empty() {
        String::new()
    } else {
        format!("({}) ? '{SITE}' : ", tests.join(" || "))
    };
    format!("!{{{{domain}}}} ? '' : {mid}'{LI}'")
}

fn is_email_wf(c: &ColumnRecord) -> bool {
    c.kind == "waterfall"
        && !truthy(&c.config["wtype"])
        && c.config["steps"]
            .as_array()
            .is_some_and(|a| a.iter().any(|x| x["op"] == "email.find"))
}
const VERIFY_USD: f64 = 0.005;
const DM_USD: f64 = 0.02;
const SHAPES: [&str; 4] = ["first.last", "first", "flast", "firstlast"];
/// Node `siteEmailConfig`.
pub fn site_email_config(site: &str, generic: bool) -> Value {
    let mut steps = vec![
        json!({ "op": "email.guess", "input": { "domain": "{{domain}}", "shape": "given", "email": format!("{{{{{site}.email}}}}") } }),
    ];
    for shape in SHAPES {
        steps.push(json!({ "op": "email.guess", "input": { "domain": "{{domain}}", "shape": shape, "full_name": format!("{{{{{site}.name}}}}") } }));
    }
    // The generic inbox: the one shown on their site, else info@. Kept on a catch-all domain too (owners read it).
    if generic {
        steps.push(json!({ "op": "email.guess", "input": { "domain": "{{domain}}", "shape": "generic", "email": format!("{{{{{site}.generic_email}}}}") }, "accept": ["valid", "catch_all"] }));
    }
    json!({ "steps": steps, "verify": { "op": "email.verify", "input": { "email": "{{__value.email}}" }, "accept": ["valid"] }, "max_cost_usd": 0.04, "people_path": "site" })
}
/// Node `siteUsd`.
pub fn site_usd(generic: bool) -> f64 {
    let web = gtm_engine::registry::get_operation("web.people").map_or(0.02, |o| o.usd);
    web + VERIFY_USD * (SHAPES.len() as f64 + 1. + if generic { 1. } else { 0. })
}

/// Node `findPeople`: the two paths' columns (made or reused), run on the rows still in play that have a website.
pub async fn find_people(db: &PgPool, ws: &str, id: &str, generic: Option<bool>) -> Result<Value> {
    let Loaded { b, steps, t, .. } = load(db, ws, id).await?;
    let t = need(t)?;
    let local = truthy(&b["local"]);
    let generic = generic
        .or_else(|| steps["people"]["generic"].as_bool())
        .unwrap_or(local);
    let mut cs = cols(db, &t).await?;
    if !cs.iter().any(|c| c.key == "domain") {
        return say("People need a website column: find the websites first");
    }
    let keys =
        |cs: &[ColumnRecord]| -> HashSet<String> { cs.iter().map(|c| c.key.clone()).collect() };
    let free = |cs: &[ColumnRecord], k: &str| -> String {
        let ks = keys(cs);
        let mut key = k.to_string();
        let mut i = 2;
        while ks.contains(&key) {
            key = format!("{k}_{i}");
            i += 1;
        }
        key
    };
    let titles: Vec<String> = {
        let ts = strs(&b["titles"]);
        if !ts.is_empty() {
            ts.into_iter().take(3).collect()
        } else if local {
            vec!["Owner".into(), "Practice Manager".into()]
        } else {
            vec!["Founder".into(), "CEO".into()]
        }
    };
    let prev = steps["people"]["keys"].clone();
    let pk = |k: &str| {
        prev[k]
            .as_str()
            .filter(|x| !x.is_empty())
            .map(str::to_owned)
    };
    macro_rules! add {
        ($sp:expr) => {{
            let sp: ColumnSpec = $sp;
            add_column(db, &t, &sp).await?;
            cs = cols(db, &t).await?;
            sp.key
        }};
    }

    // Which path: a formula anyone can read in the table.
    let path = match pk("path").filter(|k| keys(&cs).contains(k)) {
        Some(k) => k,
        None => {
            let key = free(&cs, "people_from");
            let expr = path_expr(local, &keys(&cs));
            add!(spec(
                &key,
                "People from",
                "formula",
                json!({ "expr": expr }),
                None
            ))
        }
    };
    // On LinkedIn: the decision maker, then the work email waterfall (an existing one is reused).
    let dm_col = cs
        .iter()
        .find(|c| Some(&c.key) == pk("dm").as_ref())
        .or_else(|| {
            cs.iter()
                .find(|c| c.kind == "enrichment" && c.config["op"] == "decision_maker")
        })
        .cloned();
    let dm_cond = format!("{{{{{path}}}}} === '{LI}'");
    let dm = match dm_col {
        Some(c) => {
            if c.run_condition.as_deref() != Some(dm_cond.as_str()) {
                update_column(db, &t, &c.key, &json!({ "run_condition": dm_cond }), true).await?;
            }
            c.key
        }
        None => {
            let key = free(&cs, "decision_maker");
            add!(spec(
                &key,
                "Decision maker",
                "enrichment",
                json!({ "op": "decision_maker", "input": { "domain": "{{domain}}", "titles": titles } }),
                Some(dm_cond.clone())
            ))
        }
    };
    let em_col = cs
        .iter()
        .find(|c| Some(&c.key) == pk("email").as_ref())
        .or_else(|| cs.iter().find(|c| is_email_wf(c)))
        .map(|c| c.key.clone());
    let email = match em_col {
        Some(k) => k,
        None => {
            let key = free(&cs, "work_email");
            add!(spec(
                &key,
                "Work email",
                "waterfall",
                json!({ "steps": [{ "op": "email.find", "input": { "full_name": format!("{{{{{dm}.name}}}}"), "domain": "{{domain}}" } }],
                    "verify": { "op": "email.verify", "input": { "email": "{{__value.email}}" }, "accept": ["valid", "catch_all"] } }),
                Some(format!("!!{{{{{dm}.name}}}}"))
            ))
        }
    };
    // Not on LinkedIn (or no match there): names from their own site, then an address built from the name.
    let site = match pk("site").filter(|k| keys(&cs).contains(k)) {
        Some(k) => k,
        None => {
            let key = free(&cs, "site_contact");
            add!(spec(
                &key,
                "From their site",
                "enrichment",
                json!({ "op": "web.people", "input": { "domain": "{{domain}}", "titles": titles } }),
                Some(format!("!{{{{{dm}.name}}}}"))
            ))
        }
    };
    let se_col = cs
        .iter()
        .find(|c| Some(&c.key) == pk("site_email").as_ref())
        .cloned();
    let site_email = match se_col {
        Some(c) => {
            let has_generic = c.config["steps"]
                .as_array()
                .is_some_and(|a| a.iter().any(|x| x["input"]["shape"] == "generic"));
            if has_generic != generic {
                update_column(
                    db,
                    &t,
                    &c.key,
                    &json!({ "config": site_email_config(&site, generic) }),
                    false,
                )
                .await?;
            }
            c.key
        }
        None => {
            let key = free(&cs, "site_email");
            add!(spec(
                &key,
                "Email from their site",
                "waterfall",
                site_email_config(&site, generic),
                Some(format!("!{{{{{email}.email}}}}"))
            ))
        }
    };
    // The copy variant: a generic inbox gets the no-greeting email.
    let greeting = match pk("greeting").filter(|k| keys(&cs).contains(k)) {
        Some(k) => k,
        None => {
            let key = free(&cs, "greeting");
            let expr = format!(
                "{{{{{site_email}.generic}}}} ? 'No greeting' : (({{{{{email}.email}}}} || {{{{{site_email}.email}}}}) ? 'By name' : '')"
            );
            add_column(
                db,
                &t,
                &spec(&key, "Greeting", "formula", json!({ "expr": expr }), None),
            )
            .await?;
            key
        }
    };

    let p = paths(db, &t, id, local).await?;
    let ids: Vec<String> = p.linkedin.iter().chain(p.site.iter()).cloned().collect();
    if ids.is_empty() {
        return say("No rows with a website to find people for");
    }
    let run_keys = [
        path.clone(),
        dm.clone(),
        email.clone(),
        site.clone(),
        site_email.clone(),
        greeting.clone(),
    ];
    let (run, _) = super::tbl::run(db, &t, &run_keys, "ui", Some(&ids)).await?;
    let k = json!({ "path": path, "dm": dm, "email": email, "site": site, "site_email": site_email, "greeting": greeting });
    let at = chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string();
    let people = json!({ "generic": generic, "keys": k, "at": at });
    save_steps(db, id, &with(&steps, "people", people)).await?;
    Ok(
        json!({ "ran": ids.len(), "linkedin": p.linkedin.len(), "site": p.site.len(), "run_id": run, "keys": k }),
    )
}

type PeopleRow = (i32, i32, i32, i32, i32, i32);
async fn people_status(
    db: &PgPool,
    ws: &str,
    id: &str,
    b: &Value,
    steps: &Value,
    t: Option<&str>,
) -> Result<Value> {
    let Some(t) = t else {
        return Ok(Value::Null);
    };
    let local = truthy(&b["local"]);
    let generic = steps["people"]["generic"].as_bool().unwrap_or(local);
    let p = paths(db, t, id, local).await?;
    let rows = p.linkedin.len() + p.site.len();
    let cs = cols(db, t).await?;
    let em = cs.iter().find(|c| is_email_wf(c));
    let prefs = super::columns::column_prefs(db, ws, em.map_or(&json!({}), |c| &c.config)).await?;
    let cap = if prefs["cap_usd"].is_null() {
        0.05
    } else {
        js::to_number(&prefs["cap_usd"])
    };
    // Up to: a LinkedIn row can still fall through to its site when LinkedIn has no match.
    let usd = p.linkedin.len() as f64 * (DM_USD + cap + site_usd(generic))
        + p.site.len() as f64 * site_usd(generic);
    let off_pct = if rows > 0 {
        p.site.len() as f64 / rows as f64
    } else {
        0.
    };
    let mut out = Map::new();
    out.insert("rows".into(), json!(rows));
    out.insert("linkedin".into(), json!(p.linkedin.len()));
    out.insert("site".into(), json!(p.site.len()));
    out.insert("no_domain".into(), json!(p.no_domain));
    out.insert("off_pct".into(), jnum(off_pct));
    out.insert("generic".into(), json!(generic));
    out.insert("generic_default".into(), json!(local));
    out.insert("local".into(), json!(local));
    out.insert("credits".into(), jnum(cfu(usd)));
    out.insert("ran".into(), json!(false));
    let k = &steps["people"]["keys"];
    if !truthy(k) {
        return Ok(Value::Object(out));
    }
    let c = |key: &str| cs.iter().find(|x| x.key == s(&k[key])).map(|x| x.id);
    let r: PeopleRow = sqlx::query_as(
        "select count(*) filter (where e.status = 'done')::int,
                count(*) filter (where s.status = 'done' and coalesce(s.value->'data'->>'generic','false') <> 'true')::int,
                count(*) filter (where s.status = 'done' and s.value->'data'->>'generic' = 'true')::int,
                count(*) filter (where pa.value->>'display' = $6 or d.status in ('no_result','error'))::int,
                count(*) filter (where pa.status = 'done' and coalesce(pa.value->>'display','') <> '')::int,
                count(*) filter (where e.status in ('queued','running') or s.status in ('queued','running') or d.status in ('queued','running') or st.status in ('queued','running') or pa.status in ('queued','running'))::int
           from rows r left join cells pa on pa.row_id = r.id and pa.column_id = $2 left join cells d on d.row_id = r.id and d.column_id = $3
                left join cells e on e.row_id = r.id and e.column_id = $4 left join cells st on st.row_id = r.id and st.column_id = $5 left join cells s on s.row_id = r.id and s.column_id = $7
          where r.table_id::text = $1")
        .bind(t).bind(c("path")).bind(c("dm")).bind(c("email")).bind(c("site")).bind(SITE).bind(c("site_email"))
        .fetch_one(db).await?;
    let (from_linkedin, from_site, generic_found, off, routed, running) = r;
    let found = from_linkedin + from_site + generic_found;
    out.insert("ran".into(), json!(true));
    out.insert(
        "generic".into(),
        steps["people"]
            .get("generic")
            .cloned()
            .unwrap_or(Value::Null),
    );
    out.insert("keys".into(), k.clone());
    out.insert("from_linkedin".into(), json!(from_linkedin));
    out.insert("from_site".into(), json!(from_site));
    out.insert("generic_found".into(), json!(generic_found));
    out.insert("found".into(), json!(found));
    out.insert("routed".into(), json!(routed));
    out.insert("off".into(), json!(off));
    out.insert(
        "off_pct".into(),
        if routed > 0 {
            jnum(f64::from(off) / f64::from(routed))
        } else {
            jnum(off_pct)
        },
    );
    out.insert("running".into(), json!(running));
    out.insert("none".into(), json!((routed - found - running).max(0)));
    Ok(Value::Object(out))
}

/// Node `planSteps`: everything the plan page shows for steps 4, 5 and 7.
pub async fn plan_steps(db: &PgPool, ws: &str, id: &str) -> Result<Value> {
    let Loaded { b, steps, t, .. } = load(db, ws, id).await?;
    let t = t.as_deref();
    Ok(json!({
        "fit": fit_status(db, &steps, t).await?,
        "facts": facts_status(db, id, &steps, t).await?,
        "people": people_status(db, ws, id, &b, &steps, t).await?,
    }))
}
