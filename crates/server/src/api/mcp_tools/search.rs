//! Search & AI answers (the app's `pipeline/engine/search-tools.ts`): keyword research, the content plan, a page's
//! brief (the top results' targets) and saving a draft the AI wrote for the person's review. Same records the screens
//! use (company_state "search", the Search jobs, paid the same way). Publishing stays with the person.

use super::{Out, T, db, list_mut, load_doc, min_len, opt_num, opt_str, opt_strs, req_str, text};
use gtm_areas::b::search_act;
use gtm_areas::toolkit::js::{self, truthy};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

pub const NAMES: &[&str] = &[
    "search_keyword_research",
    "search_plan",
    "search_plan_add",
    "search_brief",
    "search_draft_save",
];

/// `new Date().toISOString().slice(0, 16).replace("T", " ")`.
fn stamp() -> String {
    chrono::Utc::now().format("%Y-%m-%d %H:%M").to_string()
}
fn arr(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn st(v: &Value) -> String {
    js::string(v)
}
fn or<'v>(v: &'v Value, d: &'v Value) -> &'v Value {
    if v.is_null() { d } else { v }
}

/// Change the Search document; the company must be set up first.
async fn edit<R>(
    t: &T<'_>,
    change: impl FnOnce(&mut Value) -> Result<R, String>,
) -> Result<R, String> {
    super::edit_doc(t, "search", None, |cur| {
        if !truthy(&cur["context"]["site"]) {
            return Err("Set up the company first (company_update with company, website, offerings and buyers)".into());
        }
        list_mut(cur, "pages");
        list_mut(cur, "candidates");
        if cur["cadence"].is_null() {
            cur["cadence"] = json!(4); // the app's default pace (pages a month)
        }
        change(cur)
    })
    .await
}

type JobRow = (String, Option<Value>, Option<String>, Option<f64>);

enum Job {
    Done(Value, f64),
    Running(String),
}

/// Run a Search job and wait for it (up to 50 seconds); the same jobs the screens start, paid the same way.
async fn run_job(t: &T<'_>, kind: &str, r: &str, input: &Value) -> Result<Job, String> {
    let ctx = gtm_areas::search::Ctx::new(t.co, t.who.unwrap_or("ai"));
    let (id, _) = gtm_areas::search::jobs::create_job(&t.api.search, &ctx, kind, r, input)
        .await
        .map_err(|e| e.message())?;
    let until = Instant::now() + Duration::from_secs(50);
    loop {
        let j: Option<JobRow> = sqlx::query_as(
            "select status, result, error, cost_usd::float8 from search_jobs where id = $1",
        )
        .bind(&id)
        .fetch_optional(t.db())
        .await
        .map_err(db)?;
        if let Some((status, result, error, usd)) = j {
            if status == "done" {
                let usd = js::round(usd.unwrap_or(0.0) * 1000.0) / 1000.0;
                return Ok(Job::Done(result.unwrap_or(Value::Null), usd));
            }
            if status == "failed" {
                return Err(error
                    .filter(|e| !e.is_empty())
                    .unwrap_or_else(|| "That didn't work · try again in a few minutes".into()));
            }
        }
        if Instant::now() > until {
            return Ok(Job::Running(id));
        }
        tokio::time::sleep(Duration::from_millis(1500)).await;
    }
}

fn market(c: &Value) -> Value {
    json!({ "country": or(&c["country"], &json!("")), "language": or(&c["language"], &json!("")) })
}

fn page_view(t: &T, p: &Value) -> Value {
    let v = arr(&p["versions"]).last();
    let words = v.map_or(0, |v| {
        arr(&v["blocks"])
            .iter()
            .map(|b| st(&b["text"]))
            .collect::<Vec<_>>()
            .join(" ")
            .split_whitespace()
            .count()
    });
    let title = if !p["outline"]["title"].is_null() {
        p["outline"]["title"].clone()
    } else if !p["planTitle"].is_null() {
        p["planTitle"].clone()
    } else {
        Value::Null
    };
    json!({ "page_id": p["id"], "keyword": p["keyword"], "title": title, "state": p["state"],
        "due": if truthy(&p["due"]) { p["due"].clone() } else { Value::Null }, "volume": p["volume"], "kd": p["kd"],
        "has_brief": truthy(&p["research"]), "draft_words": words, "url": t.link(&format!("/content/{}", st(&p["id"]))) })
}

async fn research(t: &T<'_>, a: &Value) -> Out {
    let seed = req_str(t, a, "seed")?.trim().to_lowercase();
    let doc = load_doc(t, "search").await?.unwrap_or(Value::Null);
    let r = js::slice(&format!("ai:{seed}"), 120);
    match run_job(
        t,
        "keywords",
        &r,
        &json!({ "seed": seed, "market": market(&doc["context"]) }),
    )
    .await?
    {
        Job::Running(id) => Ok(
            json!({ "still_running": true, "job_id": id, "next": "Call search_keyword_research again with the same seed in a minute" }),
        ),
        Job::Done(res, usd) => {
            let clusters: Vec<Value> = arr(&res["clusters"])
                .iter()
                .take(30)
                .map(|c| {
                    let cand = &c["candidate"];
                    let rel = or(&c["related"], &cand["related"]);
                    json!({ "keyword": or(&c["keyword"], &cand["keyword"]), "volume": c["volume"], "kd": or(&c["kd"], &cand["kd"]),
                        "related": arr(rel).iter().take(6).cloned().collect::<Vec<_>>() })
                })
                .collect();
            Ok(
                json!({ "seed": seed, "clusters": clusters, "cost_usd": usd, "next": "Add the ones worth writing with search_plan_add" }),
            )
        }
    }
}

async fn plan(t: &T<'_>, a: &Value) -> Out {
    let want = opt_str(t, a, "state")?;
    let doc = load_doc(t, "search").await?.unwrap_or(Value::Null);
    let mut pages: Vec<&Value> = arr(&doc["pages"])
        .iter()
        .filter(|p| p["state"] != "stopped" && want.is_none_or(|s| p["state"] == s))
        .collect();
    pages.sort_by(|x, y| {
        x["order"]
            .as_f64()
            .partial_cmp(&y["order"].as_f64())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(
        json!({ "pages": pages.iter().map(|p| page_view(t, p)).collect::<Vec<_>>(), "url": t.link("/search") }),
    )
}

/// A keyword the AI picked, as a plan idea (the live app's own-keyword shape; numbers from research when given).
fn candidate(k: &str, x: &Value) -> Value {
    let kind = if regex::Regex::new(r"\bvs\b|alternative").is_ok_and(|r| r.is_match(k)) {
        "Comparison"
    } else if regex::Regex::new(r"\bhow\b").is_ok_and(|r| r.is_match(k)) {
        "How-to guide"
    } else {
        "Explainer"
    };
    let n = |v: &Value| if v.is_null() { json!(0) } else { v.clone() };
    json!({ "id": super::uid(), "keyword": k, "related": or(&x["related"], &json!([])), "volume": n(&x["volume"]), "tp": n(&x["volume"]),
        "kd": n(&x["kd"]), "bp": 1, "bpWhy": "Your AI added this", "contentType": kind, "level": 3, "action": "new", "aiOverview": false,
        "why": or(&x["why"], &json!("Added by your AI")), "section": "new", "ticked": true, "mine": true, "ranks": {}, "gap": "missing" })
}

async fn plan_add(t: &T<'_>, a: &Value) -> Out {
    let pages = match &a["pages"] {
        Value::Array(v) if !v.is_empty() && v.len() <= 20 => v.clone(),
        Value::Array(v) if v.is_empty() => {
            return Err(super::bad(
                t,
                "pages",
                "Array must contain at least 1 element(s)",
            ));
        }
        Value::Array(_) => {
            return Err(super::bad(
                t,
                "pages",
                "Array must contain at most 20 element(s)",
            ));
        }
        Value::Null => return Err(super::bad(t, "pages", "Required")),
        _ => return Err(super::bad(t, "pages", "Expected array")),
    };
    for (i, x) in pages.iter().enumerate() {
        if !x["keyword"].is_string() {
            return Err(super::bad(t, &format!("pages.{i}.keyword"), "Required"));
        }
        opt_num(t, x, "volume")?;
        opt_num(t, x, "kd")?;
        opt_str(t, x, "why")?;
        opt_strs(t, x, "related", 0, usize::MAX)?;
    }
    let by = t.who.unwrap_or("your AI").to_owned();
    let added = edit(t, |doc| {
        let cx = search_act::Cx::new(super::now_ms(), search_act::local_zone, None).on_state(doc);
        let mut order = arr(&doc["pages"])
            .iter()
            .filter_map(|p| p["order"].as_f64())
            .fold(-1.0, f64::max)
            + 1.0;
        let (mut added, mut skipped): (Vec<String>, Vec<Value>) = (vec![], vec![]);
        for x in &pages {
            let k = st(&x["keyword"]).trim().to_lowercase();
            if k.is_empty()
                || arr(&doc["pages"])
                    .iter()
                    .any(|p| p["keyword"] == json!(k) && p["state"] != "stopped")
            {
                skipped.push(x["keyword"].clone());
                continue;
            }
            let mut p = search_act::to_page(&cx, &candidate(&k, x), order, "", "queued");
            order += 1.0;
            p["log"] = json!([{ "at": stamp(), "text": format!("Added by {by}") }]);
            added.push(st(&p["id"]));
            list_mut(doc, "pages").push(p);
            list_mut(doc, "candidates").retain(|y| y["keyword"] != json!(k));
        }
        search_act::redate(&cx, doc).map_err(|e| e.0)?;
        let views: Vec<Value> = added
            .iter()
            .filter_map(|id| arr(&doc["pages"]).iter().find(|p| p["id"] == json!(id)))
            .map(|p| page_view(t, p))
            .collect();
        Ok(json!({ "added": views, "skipped": skipped }))
    })
    .await?;
    Ok(super::merge(added, json!({ "url": t.link("/search") })))
}

async fn brief(t: &T<'_>, a: &Value) -> Out {
    let id = req_str(t, a, "page_id")?;
    let doc = load_doc(t, "search").await?.unwrap_or(Value::Null);
    let Some(page) = arr(&doc["pages"])
        .iter()
        .find(|p| p["id"] == json!(id))
        .cloned()
    else {
        return Err(format!("No page with id \"{id}\" · search_plan lists them"));
    };
    let mut research = page["research"].clone();
    let mut cost = 0.0;
    if !truthy(&research) {
        let c = &doc["context"];
        let input = json!({ "keyword": page["keyword"], "market": if page["market"].is_null() { market(c) } else { page["market"].clone() },
            "site": c["site"], "company": c["company"], "offerings": or(&c["offerings"], &json!([])), "basisTop": or(&page["basisTop"], &json!(5)) });
        match run_job(t, "research", id, &input).await? {
            Job::Running(_) => {
                return Ok(
                    json!({ "still_running": true, "next": "Call search_brief again for this page in a minute" }),
                );
            }
            Job::Done(res, usd) => {
                research = res["research"].clone();
                cost = usd;
            }
        }
        let keep = research.clone();
        edit(t, |d| {
            if let Some(p) = d["pages"]
                .as_array_mut()
                .and_then(|ps| ps.iter_mut().find(|p| p["id"] == json!(id)))
                && !truthy(&p["research"])
            {
                p["research"] = keep;
                list_mut(p, "log").insert(
                    0,
                    json!({ "at": stamp(), "text": "Brief researched by your AI" }),
                );
            }
            Ok(())
        })
        .await?;
    }
    let r = &research;
    let mut out = json!({
        "page_id": page["id"], "keyword": page["keyword"], "words": r["wordRange"],
        "sections_seen": arr(&r["headings"]).iter().take(15).map(|h| h["h"].clone()).collect::<Vec<_>>(),
        "terms": arr(&r["terms"]).iter().take(30).map(|x| json!({ "term": x["term"], "use": format!("{}-{}x", js::string(&x["min"]), js::string(&x["max"])) })).collect::<Vec<_>>(),
        "questions": arr(&r["questions"]).iter().take(10).cloned().collect::<Vec<_>>(), "content_type": r["contentType"],
        "top_pages": arr(&r["serp"]).iter().filter(|s| truthy(&s["readable"]) && !truthy(&s["excluded"])).take(5)
            .map(|s| json!({ "pos": s["pos"], "title": s["title"], "url": s["url"], "words": s["words"] })).collect::<Vec<_>>(),
    });
    if cost != 0.0 {
        out["cost_usd"] = json!(cost);
    }
    out["url"] = json!(t.link(&format!("/content/{}", st(&page["id"]))));
    out["next"] = json!(
        "Write the draft in the company's voice (company_get) and save it with search_draft_save"
    );
    Ok(out)
}

async fn draft_save(t: &T<'_>, a: &Value) -> Out {
    let id = req_str(t, a, "page_id")?.to_owned();
    let title = req_str(t, a, "title")?.to_owned();
    let meta = opt_str(t, a, "meta")?.map(str::to_owned);
    let md = req_str(t, a, "markdown")?.to_owned();
    min_len(t, "markdown", &md, 200)?;
    let by = t.who.unwrap_or("your AI").to_owned();
    let (p, v, flags, score) = edit(t, |doc| {
        let competitors: Vec<Value> = arr(&doc["competitors"]).iter().map(|c| c["domain"].clone()).collect();
        let (context, proof, rules) = (doc["context"].clone(), or(&doc["proof"], &json!([])).clone(), or(&doc["rules"], &json!([])).clone());
        let Some(p) = doc["pages"].as_array_mut().and_then(|ps| ps.iter_mut().find(|p| p["id"] == json!(id))) else {
            return Err(format!("No page with id \"{id}\" · search_plan lists them"));
        };
        if p["state"] == "published" || p["state"] == "pr" {
            return Err("That page is already published · add a new page to the plan instead".into());
        }
        let mut mk = super::uid;
        let blocks = text::markdown_to_blocks(&md, &title, &mut mk);
        let flags = if truthy(&p["research"]) {
            gtm_areas::search::write::check_draft(&json!({ "keyword": p["keyword"], "blocks": blocks, "outline": p["outline"], "research": p["research"],
                "context": context, "proof": proof, "rules": rules, "competitors": competitors }))
        } else {
            vec![]
        };
        let v = arr(&p["versions"]).len() + 1;
        list_mut(p, "versions").push(json!({ "v": v, "at": stamp(), "blocks": blocks, "by": "claude" }));
        p["flags"] = json!(flags);
        let mut outline = match &p["outline"] {
            o if o.is_object() => o.clone(),
            _ => json!({ "angle": "", "angles": [], "titles": [], "sections": [], "linksOut": [], "linksIn": [] }),
        };
        let old_meta = if p["outline"]["meta"].is_null() { json!("") } else { p["outline"]["meta"].clone() };
        outline["title"] = json!(title);
        outline["meta"] = meta.as_ref().map_or(old_meta, |m| json!(m));
        p["outline"] = outline;
        p["state"] = json!("review");
        list_mut(p, "log").insert(0, json!({ "at": stamp(), "text": format!("Draft {v} saved by {by} for review") }));
        // The full live Content Score, as the app's search tool calls it: liveScore(p, blocks, []).
        let score = gtm_areas::search::score::live_score(p, &blocks, &[], 5, None);
        Ok((p.clone(), v, flags, score))
    })
    .await?;
    let content_score = match score {
        Some(s) => {
            json!({ "total": s["total"], "words": s["words"], "word_target": s["ranges"]["words"], "headings": s["headings"],
            "missing_terms": arr(&s["terms"]).iter().filter(|x| x["state"] == "missing").take(10).map(|x| x["term"].clone()).collect::<Vec<_>>() })
        }
        None => json!("Run search_brief first to score it against the top results"),
    };
    Ok(json!({
        "page_id": p["id"], "version": v, "state": "review", "waiting_on_person": true, "content_score": content_score,
        "flags": flags.iter().map(|f| json!({ "level": f["level"], "kind": f["kind"], "text": f["text"] })).collect::<Vec<_>>(),
        "url": t.link(&format!("/content/{}", st(&p["id"]))),
        "next": "Tell the person it's in their review queue. Fix red flags with another search_draft_save if they ask.",
    }))
}

pub async fn run(t: &T<'_>, a: &Value) -> Out {
    match t.name {
        "search_keyword_research" => research(t, a).await,
        "search_plan" => plan(t, a).await,
        "search_plan_add" => plan_add(t, a).await,
        "search_brief" => brief(t, a).await,
        "search_draft_save" => draft_save(t, a).await,
        _ => Err(format!("Unknown tool {}", t.name)),
    }
}
