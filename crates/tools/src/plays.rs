//! Plays and Audiences tools (Node `tools.ts` "Plays and Audiences" block) on the Rust plays engine.

use crate::Ctx;
use gtm_areas::plays::{audiences, engine as P, templates};
use serde_json::{Map, Value, json};

pub const NAMES: &[&str] = &[
    "list_play_templates",
    "create_play",
    "set_play_inputs",
    "describe_play",
    "list_plays",
    "update_play_steps",
    "test_play",
    "list_segments",
    "query_audience",
];

fn err(e: P::Error) -> String {
    match e {
        P::Error::Say(s) => s,
        P::Error::Db(d) => crate::engine_err(d.into()),
    }
}

fn s<'a>(a: &'a Value, k: &str) -> Result<&'a str, String> {
    a.get(k)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("Missing or bad input: {k}"))
}

/// The play, if it is this workspace's (Node `ownPlay`).
pub(crate) async fn own(ctx: &Ctx<'_>, id: &str) -> Result<Value, String> {
    let bad = || format!("No play with id \"{id}\" · list_plays shows yours");
    if uuid::Uuid::parse_str(id).is_err() {
        return Err(bad());
    }
    let p = P::get_play(ctx.db, id).await.map_err(|_| bad())?;
    if p["workspace_id"].as_str() != Some(ctx.workspace_id.as_str()) {
        return Err(bad());
    }
    Ok(p)
}
fn play_url(id: &str) -> String {
    crate::app_link(&format!("/outbound/plays/{id}"))
}

pub async fn run(name: &str, a: &Value, ctx: &Ctx<'_>) -> Option<Result<Value, String>> {
    Some(match name {
        "list_play_templates" => Ok(list_templates()),
        "create_play" => create(a, ctx).await,
        "set_play_inputs" => set_inputs(a, ctx).await,
        "describe_play" => describe(a, ctx).await,
        "list_plays" => list(ctx).await,
        "update_play_steps" => update_steps(a, ctx).await,
        "test_play" => test(a, ctx).await,
        "list_segments" => segments(ctx).await,
        "query_audience" => query(a, ctx).await,
        _ => return None,
    })
}

fn list_templates() -> Value {
    templates::all()
        .iter()
        .filter(|t| t.needs.is_none() && !t.hidden)
        .map(|t| {
            let qs: Vec<Value> = t.questions.iter().map(|q| json!({ "field": q["field"], "question": q["question"], "options": q["options"] })).collect();
            json!({ "key": t.key, "name": t.name, "job": t.job, "description": t.description, "trigger": P::trigger_label(&t.trigger, Some(&t.key)), "questions": qs })
        })
        .collect()
}

async fn create(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let p = P::create_play(
        ctx.db,
        &ctx.workspace_id,
        s(a, "template")?,
        a.get("name").and_then(Value::as_str),
        &Map::new(),
    )
    .await
    .map_err(err)?;
    let next = P::next_question(&p).map(|q| {
        json!({ "field": q["field"], "question": q["question"], "options": q["options"], "multi": q["multi"].as_bool().unwrap_or(false) })
    });
    Ok(
        json!({ "play_id": p["id"], "name": p["name"], "url": play_url(p["id"].as_str().unwrap_or("")), "next_question": next }),
    )
}

async fn set_inputs(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let id = s(a, "play_id")?;
    own(ctx, id).await?;
    let inputs = a
        .get("inputs")
        .and_then(Value::as_object)
        .cloned()
        .ok_or("Missing or bad input: inputs")?;
    // As the screen's set-up: answers normalised ("51 to 200", "US and Canada", comma lists) and a new ICP's values
    // applied (the app's setInputs).
    let (play, ready, summary) = gtm_areas::plays::answers::set_answers(ctx.db, id, inputs)
        .await
        .map_err(|e| match e {
            gtm_areas::outbound::Error::Db(d) => {
                eprintln!("set_play_inputs: {d}");
                "Something went wrong · try again".to_owned()
            }
            gtm_areas::outbound::Error::Say(s) | gtm_areas::outbound::Error::NotConnected(s) => s,
        })?;
    let next = P::next_question(&play).map(|q| {
        json!({ "field": q["field"], "question": q["question"], "options": q["options"], "multi": q["multi"].as_bool().unwrap_or(false), "why": q["why"] })
    });
    Ok(json!({ "ready": ready, "summary": summary, "url": play_url(id), "next_question": next }))
}

async fn describe(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let id = s(a, "play_id")?;
    let p = own(ctx, id).await?;
    let runs = P::play_runs(ctx.db, id).await.map_err(err)?;
    let steps: Vec<Value> = p["spec"]["columns"].as_array().into_iter().flatten()
        .map(|c| json!({ "key": c["key"], "name": c["name"], "kind": c["kind"], "run_condition": c["run_condition"] }))
        .collect();
    let dest: Vec<Value> = p["spec"]["destinations"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|d| d["label"].clone())
        .collect();
    let runs: Vec<Value> = runs.iter().take(5).map(|r| json!({ "run_id": r["id"], "test": r["test"], "status": r["status"], "records": r["records_in"], "at": r["created_at"] })).collect();
    Ok(
        json!({ "play_id": id, "name": p["name"], "url": play_url(id), "status": p["status"], "version": p["version"], "trigger": P::trigger_label(&p["trigger"], p["template"].as_str()),
               "inputs": p["inputs"], "steps": steps, "destinations": dest, "runs": runs }),
    )
}

async fn update_steps(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let id = s(a, "play_id")?;
    let p = own(ctx, id).await?;
    let mut spec = p["spec"].as_object().cloned().unwrap_or_default();
    for k in ["columns", "destinations"] {
        if let Some(v) = a.get(k).filter(|v| v.is_array()) {
            spec.insert(k.into(), v.clone());
        }
    }
    let spec = Value::Object(spec);
    P::update_play(ctx.db, id, None, None, Some(&spec))
        .await
        .map_err(err)?;
    let n = |k: &str| spec[k].as_array().map_or(0, Vec::len);
    Ok(json!({ "steps": n("columns"), "destinations": n("destinations") }))
}

async fn test(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let id = s(a, "play_id")?;
    own(ctx, id).await?;
    let mut r = P::start_run(ctx.db, id, true, "test", None)
        .await
        .map_err(err)?;
    if r.is_object() {
        r["url"] = json!(play_url(id));
    }
    Ok(r)
}

/// Your plays: name, status, when each runs, and its last run (Node `list_plays`).
async fn list(ctx: &Ctx<'_>) -> Result<Value, String> {
    type PlayRow = (String, String, String, Option<String>, Value, Option<Value>);
    let rows: Vec<PlayRow> = sqlx::query_as(
        "select p.id::text, p.name, p.status, p.template, coalesce(p.trigger, 'null'::jsonb),
           (select jsonb_build_object('run_id', r.id, 'status', r.status, 'test', r.test, 'at', r.created_at) from play_runs r where r.play_id = p.id order by r.created_at desc limit 1)
         from plays p where p.workspace_id::text = $1 order by p.updated_at desc",
    )
    .bind(&ctx.workspace_id)
    .fetch_all(ctx.db)
    .await
    .map_err(|e| crate::engine_err(e.into()))?;
    Ok(rows
        .into_iter()
        .map(|(id, name, status, template, trigger, last)| {
            json!({ "play_id": id, "name": name, "status": status, "runs": P::trigger_label(&trigger, template.as_deref()),
                "last_run": last, "url": play_url(&id) })
        })
        .collect())
}

async fn segments(ctx: &Ctx<'_>) -> Result<Value, String> {
    let segs = audiences::list_segments(ctx.db, &ctx.workspace_id)
        .await
        .map_err(|e| crate::engine_err(e.into()))?;
    Ok(segs.iter().map(|x| json!({ "id": x["id"], "kind": x["kind"], "name": x["name"], "filters": x["filters"], "count": x["count"] })).collect())
}

async fn query(a: &Value, ctx: &Ctx<'_>) -> Result<Value, String> {
    let kind = s(a, "kind")?;
    if !["company", "person"].contains(&kind) {
        return Err("Missing or bad input: kind".into());
    }
    let limit = a.get("limit").and_then(Value::as_i64).unwrap_or(50);
    if limit > 200 {
        return Err("Missing or bad input: limit".into());
    }
    let filters = a
        .get("filters")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let r = audiences::list_records(ctx.db, &ctx.workspace_id, kind, &filters, limit)
        .await
        .map_err(|e| crate::engine_err(e.into()))?;
    let records: Vec<Value> = r
        .rows
        .iter()
        .map(|x| {
            let mut o = Map::new();
            o.insert("name".into(), x["name"].clone());
            o.insert("key".into(), x["key"].clone());
            if let Some(attrs) = x["attrs"].as_object() {
                o.extend(attrs.clone());
            }
            Value::Object(o)
        })
        .collect();
    Ok(json!({ "total": r.total, "records": records }))
}
