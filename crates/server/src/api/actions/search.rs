//! Search's actions (the app's `pipeline/actions/search.ts`): track and untrack keywords, add and remove AI prompts,
//! run one of its checks now, the write flow on a plan item (plan, write, approve, publish: two human reviews stay),
//! and the tools' tables (Flows › Tools). Writes go to the company's warehouse records (area search).
use super::{AErr, AR, Cx, bad, g, sv};
use gtm_areas::b::jobs::{Opts, enqueue};
use gtm_areas::b::records;
use gtm_areas::b::search as sd;
use gtm_areas::toolkit::js;
use serde_json::{Value, json};

pub async fn run(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    match name {
        "search.track" => track(cx, b).await,
        "search.untrack" => untrack(cx, b).await,
        "search.addPrompts" => add_prompts(cx, b).await,
        "search.removePrompts" => remove_prompts(cx, b).await,
        "search.run" => run_now(cx, b).await,
        "search.write" => super::articles::write(cx, b).await,
        "search.tool.keywords"
        | "search.tool.serp"
        | "search.tool.topicalMap"
        | "search.tool.cannibalisation" => Box::pin(tool(cx, name, b)).await,
        _ => Err(AErr::Other(format!("no action {name}"))),
    }
}

use gtm_areas::b::search_track as tr;

async fn track(cx: &Cx<'_>, b: &Value) -> AR {
    Ok(tr::track(cx.db(), cx.co(), b).await?)
}
async fn untrack(cx: &Cx<'_>, b: &Value) -> AR {
    Ok(tr::untrack(cx.db(), cx.co(), b).await?)
}
async fn add_prompts(cx: &Cx<'_>, b: &Value) -> AR {
    Ok(tr::add_prompts(cx.db(), cx.co(), b).await?)
}
async fn remove_prompts(cx: &Cx<'_>, b: &Value) -> AR {
    Ok(tr::remove_prompts(cx.db(), cx.co(), b).await?)
}

/// Run one of Search's checks now: rankCheck, aiAnswers, gscSync or keywordResearch (with a seed).
async fn run_now(cx: &Cx<'_>, b: &Value) -> AR {
    let job = match g(b, "job").as_str() {
        Some("rankCheck") => "search.rankCheck",
        Some("aiAnswers") => "search.aiAnswers",
        Some("gscSync") => "search.gscSync",
        Some("keywordResearch") => "search.keywordResearch",
        _ => return Err(bad("No such run")),
    };
    let mut input = if js::truthy(g(b, "seed")) {
        json!({ "seed": js::string(g(b, "seed")) })
    } else {
        json!({})
    };
    // The batch an approved card priced: only those records are checked.
    if let Some(keys) = g(b, "batch").as_array() {
        input["batch"] = json!(
            keys.iter()
                .filter_map(|k| k.as_str().map(str::to_owned))
                .collect::<Vec<_>>()
        );
    }
    let (id, _) = enqueue(
        cx.db(),
        cx.co(),
        job,
        &input,
        Opts {
            user_id: cx.user_id(),
            ..Default::default()
        },
    )
    .await?;
    Ok(json!({ "ok": true, "jobId": id }))
}

/// The tools' tables (Flows › Tools), answered now from the company's own data key (a paid read, on a person's click)
/// and its own records. Only the demo company outside a live app gets the recorded answers (and their sample seed).
async fn tool(cx: &Cx<'_>, name: &str, b: &Value) -> AR {
    use super::search_jobs as sj;
    let (db, co) = (cx.db(), cx.co());
    let live = gtm_areas::outbound::wf::app_live();
    let demo = gtm_areas::b::frame_company::stand_in_ok(co, live);
    let data = if demo {
        None
    } else {
        gtm_areas::outbound::providers_from_env()
    };
    let asked = |k: &str, sample: &str, say: &str| -> Result<String, AErr> {
        let v = js::trim(&sv(g(b, k))).to_owned();
        match (v.is_empty(), demo) {
            (false, _) => Ok(v),
            (true, true) => Ok(sample.to_owned()),
            (true, false) => Err(bad(say)),
        }
    };
    let out = match name {
        "search.tool.keywords" => {
            let seed = asked("seed", "contract renewal", "Say what to research")?;
            let reads = sj::reads(db, data.as_ref(), co, live).await.map_err(bad)?;
            let (ideas, _) = sj::keyword_ideas(&reads, &seed).await.map_err(bad)?;
            sd::with_search(db, co, None, |tb| tb.tool_keywords(&seed, &ideas)).await?
        }
        "search.tool.serp" => {
            let kw = asked(
                "kw",
                "contract renewal checklist",
                "Say which keyword to check",
            )?;
            let reads = sj::reads(db, data.as_ref(), co, live).await.map_err(bad)?;
            let (items, _, _) = sj::serp_of(&reads, &kw, "search.serp_analyze")
                .await
                .map_err(bad)?;
            let ours: Vec<Value> = records::of_kind(db, co, "serp")
                .await?
                .into_iter()
                .map(|r| r.doc)
                .collect();
            // The SERP's own results; words, DR and type from our last read of each site (blank when we haven't read it).
            let rows: Vec<Value> = items
                .iter()
                .enumerate()
                .map(|(i, x)| {
                    let k = ours.iter().find(|y| y["domain"] == x["domain"]);
                    let or = |f: &str, d: Value| k.map(|k| k[f].clone()).filter(|v| !v.is_null()).unwrap_or(d);
                    json!({ "id": format!("s{}", i + 1), "pos": x["pos"], "domain": x["domain"], "title": x["title"], "words": or("words", json!(0)), "dr": or("dr", json!(0)), "score": or("score", json!(0)), "type": or("type", json!("Page")) })
                })
                .collect();
            sd::with_search(db, co, None, |tb| tb.tool_serp(&kw, &rows)).await?
        }
        "search.tool.topicalMap" => {
            sd::with_search(db, co, None, |tb| tb.tool_topical_map()).await?
        }
        _ => sd::with_search(db, co, None, |tb| tb.tool_cannibalisation()).await?,
    };
    Ok(out.unwrap_or_else(|s| s))
}
