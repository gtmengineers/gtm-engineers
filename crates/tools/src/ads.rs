//! The ad engine tools (Node `tools.ts` "The ad engine" block): research → findings (the AI writes them) → the person
//! approves ideas → pictures, edits, remixes; and the data tools catalog (tools_find, tool_run).

use crate::Ctx;
use gtm_areas::ads::engine::{
    Ads, Box01, CreativeFilter, EngineError, MakeIn, MakeText, ResearchIn,
};
use serde_json::{Value, json};

pub const NAMES: &[&str] = &[
    "ad_research",
    "ad_research_get",
    "ad_save_findings",
    "ad_ideas",
    "ad_ask_approval",
    "ad_make",
    "ad_edit",
    "ad_remix",
    "creatives_list",
    "creative_get",
    "creative_ask_approval",
    "tools_find",
    "tool_run",
];
const SIZES: &[&str] = &[
    "meta-1x1",
    "meta-4x5",
    "meta-9x16",
    "li-1x1",
    "li-4x5",
    "li-1.91",
];

fn bad(k: &str) -> String {
    format!("Missing or bad input: {k}")
}
fn s<'a>(a: &'a Value, k: &str) -> Result<&'a str, String> {
    a.get(k).and_then(Value::as_str).ok_or_else(|| bad(k))
}
fn os(a: &Value, k: &str) -> Result<Option<String>, String> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(v)) => Ok(Some(v.clone())),
        _ => Err(bad(k)),
    }
}
fn strs(a: &Value, k: &str, max: usize) -> Result<Vec<String>, String> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(vec![]),
        Some(Value::Array(v)) if v.len() <= max => v
            .iter()
            .map(|x| x.as_str().map(str::to_owned).ok_or_else(|| bad(k)))
            .collect(),
        _ => Err(bad(k)),
    }
}
fn e(x: EngineError) -> String {
    x.message
}

pub async fn run(name: &str, a: &Value, ctx: &Ctx<'_>) -> Option<Result<Value, String>> {
    if !NAMES.contains(&name) {
        return None;
    }
    let co = ctx.workspace_id.as_str();
    let who = ctx.who.clone().unwrap_or_else(|| "AI".into());
    if name == "tools_find" || name == "tool_run" {
        return Some(toolkit(name, a, ctx, co, &who).await);
    }
    let ads = Ads::from_env(ctx.db.clone());
    Some(match name {
        "ad_research" => research(&ads, a, co, &who).await,
        "ad_research_get" => match s(a, "id") {
            Ok(id) => ads.get_research(co, id).await.map_err(e),
            Err(x) => Err(x),
        },
        "ad_save_findings" => match s(a, "research_id") {
            Ok(id) => ads.save_findings(co, id, a, &who).await.map_err(e),
            Err(x) => Err(x),
        },
        "ad_ideas" => match os(a, "status") {
            Ok(st)
                if st
                    .as_deref()
                    .is_none_or(|x| ["proposed", "approved", "skipped", "made"].contains(&x)) =>
            {
                ads.ideas(co, st.as_deref())
                    .await
                    .map(
                        |ideas| json!({ "ideas": ideas, "url": crate::app_link("/creatives/ads") }),
                    )
                    .map_err(e)
            }
            _ => Err(bad("status")),
        },
        // The AI can't approve: it asks the person, on their Home (Node `ad_ask_approval`).
        "ad_ask_approval" => ask_ideas(a, ctx, co).await,
        "ad_make" => make(&ads, a, co, &who).await,
        "ad_edit" => edit(&ads, a, co, &who).await,
        "ad_remix" => match (s(a, "creative_id"), s(a, "change"), os(a, "size")) {
            (Ok(id), Ok(change), Ok(size))
                if size.as_deref().is_none_or(|z| SIZES.contains(&z)) =>
            {
                ads.remix(co, &who, &who, id, change, size.as_deref())
                    .await
                    .map_err(e)
            }
            (Err(x), _, _) | (_, Err(x), _) => Err(x),
            _ => Err(bad("size")),
        },
        "creatives_list" => {
            let limit = match a.get("limit") {
                None | Some(Value::Null) => Ok(None),
                Some(v) => v
                    .as_i64()
                    .filter(|n| *n <= 200)
                    .map(Some)
                    .ok_or_else(|| bad("limit")),
            };
            match (os(a, "status"), os(a, "idea_id"), os(a, "parent_id"), limit) {
                (Ok(status), Ok(concept_id), Ok(parent_id), Ok(limit)) => ads
                    .creatives(
                        co,
                        &CreativeFilter {
                            status,
                            concept_id,
                            parent_id,
                            limit,
                        },
                    )
                    .await
                    .map(Value::from)
                    .map_err(e),
                (Err(x), ..) | (_, Err(x), ..) | (_, _, Err(x), _) | (.., Err(x)) => Err(x),
            }
        }
        "creative_get" => match s(a, "id") {
            Ok(id) => match ads.creative(co, id).await {
                Ok(mut c) => {
                    let url = c["asset_key"]
                        .as_str()
                        .and_then(|k| ads.files.signed_url(k));
                    c["view_url"] = json!(url);
                    c["url"] = json!(crate::app_link(&format!("/creatives/c/{id}")));
                    Ok(c)
                }
                Err(x) => Err(e(x)),
            },
            Err(x) => Err(x),
        },
        _ => ask_creatives(a, ctx, co).await,
    })
}

fn uuids(a: &Value) -> Result<Vec<uuid::Uuid>, String> {
    let ids = strs(a, "ids", usize::MAX)?;
    if ids.is_empty() {
        return Err(bad("ids"));
    }
    Ok(ids
        .iter()
        .filter_map(|x| uuid::Uuid::parse_str(x).ok())
        .collect())
}

async fn ask_ideas(a: &Value, ctx: &Ctx<'_>, co: &str) -> Result<Value, String> {
    let ids = uuids(a)?;
    let why = os(a, "why")?;
    let ideas: Vec<(String, String)> = sqlx::query_as("select id::text, coalesce(headline, '') from ad_concepts where company_id::text = $1 and id = any($2::uuid[]) and status = 'proposed'")
        .bind(co)
        .bind(&ids)
        .fetch_all(ctx.db)
        .await
        .map_err(|x| crate::engine_err(x.into()))?;
    if ideas.is_empty() {
        return Err("None of those ideas are waiting for approval · ad_ideas with status proposed lists them".into());
    }
    let mut keys: Vec<&str> = ideas.iter().map(|(id, _)| id.as_str()).collect();
    keys.sort_unstable();
    let title = if ideas.len() == 1 {
        "Approve an ad idea your AI picked".to_owned()
    } else {
        format!("Approve {} ad ideas your AI picked", ideas.len())
    };
    let saw: Vec<String> = ideas.iter().map(|(_, h)| format!("“{h}”")).collect();
    crate::ask_yes(
        ctx,
        "creatives",
        &title,
        "/creatives/ads",
        &format!("ideas:{}", keys.join(",")),
        &saw.join(", "),
        why.as_deref()
            .unwrap_or("Approve the ones you like; pictures are made only from approved ideas."),
        "Your AI makes pictures from the approved ideas (at cost).",
        "Nothing is made.",
    )
    .await
}

async fn ask_creatives(a: &Value, ctx: &Ctx<'_>, co: &str) -> Result<Value, String> {
    let ids = uuids(a)?;
    let why = os(a, "why")?;
    let cs: Vec<String> = sqlx::query_scalar("select id::text from creatives where company_id::text = $1 and id = any($2::uuid[]) and status = 'made'")
        .bind(co)
        .bind(&ids)
        .fetch_all(ctx.db)
        .await
        .map_err(|x| crate::engine_err(x.into()))?;
    if cs.is_empty() {
        return Err(
            "None of those are made and waiting · creatives_list with status made lists them"
                .into(),
        );
    }
    let mut keys = cs.clone();
    keys.sort_unstable();
    let title = if cs.len() == 1 {
        "Approve a creative for ads".to_owned()
    } else {
        format!("Approve {} creatives for ads", cs.len())
    };
    let href = if cs.len() == 1 {
        format!("/creatives/c/{}", cs[0])
    } else {
        "/creatives/library".into()
    };
    crate::ask_yes(
        ctx,
        "creatives",
        &title,
        &href,
        &format!("creatives:{}", keys.join(",")),
        &format!("{} made and checked", cs.len()),
        why.as_deref().unwrap_or("Approve the ones you'd run."),
        "They can go into ads (uploaded paused).",
        "They stay unused.",
    )
    .await
}

async fn research(ads: &Ads, a: &Value, co: &str, who: &str) -> Result<Value, String> {
    let r = ResearchIn {
        url: s(a, "url")?.into(),
        competitors: strs(a, "competitors", 3)?,
        topics: strs(a, "topics", 3)?,
    };
    ads.research(co, who, who, &r).await.map_err(e)
}

async fn make(ads: &Ads, a: &Value, co: &str, who: &str) -> Result<Value, String> {
    let sizes = strs(a, "sizes", usize::MAX)?;
    if sizes.is_empty() || sizes.iter().any(|z| !SIZES.contains(&z.as_str())) {
        return Err(bad("sizes"));
    }
    let versions = match a.get("versions") {
        None | Some(Value::Null) => None,
        Some(v) => Some(
            v.as_i64()
                .filter(|n| (1..=4).contains(n))
                .ok_or_else(|| bad("versions"))?,
        ),
    };
    let (headline, brief) = (os(a, "headline")?, os(a, "brief")?);
    let text = match (headline, brief) {
        (Some(h), Some(b)) if !h.is_empty() && !b.is_empty() => Some(MakeText {
            headline: h,
            sub: os(a, "sub")?,
            cta: os(a, "cta")?,
            brief: b,
        }),
        _ => None,
    };
    let m = MakeIn {
        concept_ids: strs(a, "idea_ids", usize::MAX)?,
        text,
        sizes,
        versions,
        ref_key: None,
        show_name: a.get("show_name").and_then(Value::as_bool).unwrap_or(false),
    };
    ads.make(co, who, who, &m).await.map_err(e)
}

async fn edit(ads: &Ads, a: &Value, co: &str, who: &str) -> Result<Value, String> {
    let (id, instruction) = (s(a, "creative_id")?, s(a, "instruction")?);
    let b = match a.get("box") {
        None | Some(Value::Null) => None,
        Some(b) => {
            let n = |k: &str| b.get(k).and_then(Value::as_f64).ok_or_else(|| bad("box"));
            Some(Box01 {
                x: n("x")?,
                y: n("y")?,
                w: n("w")?,
                h: n("h")?,
            })
        }
    };
    ads.edit(co, who, who, id, instruction, b).await.map_err(e)
}

fn providers() -> Result<gtm_providers::Providers, String> {
    let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let mode = if get("PROVIDER_MODE").as_deref() == Some("mock") && !gtm_providers::app_live() {
        gtm_providers::Mode::Mock
    } else {
        gtm_providers::Mode::Live
    };
    gtm_providers::Providers::new(
        mode,
        get("TREG_BASE_URL").unwrap_or_else(|| "https://treg.to".into()),
        get("TREG_TOKEN"),
        Default::default(),
    )
    .map_err(|x| x.0)
}

async fn toolkit(
    name: &str,
    a: &Value,
    ctx: &Ctx<'_>,
    co: &str,
    who: &str,
) -> Result<Value, String> {
    use gtm_areas::toolkit;
    let credits = crate::builder::credit();
    if name == "tools_find" {
        let agent = os(a, "agent")?;
        if agent
            .as_deref()
            .is_some_and(|x| !["outbound", "search", "creatives", "social", "pr"].contains(&x))
        {
            return Err(bad("agent"));
        }
        let list = toolkit::list_for(
            ctx.db,
            co,
            agent.as_deref(),
            os(a, "query")?.as_deref(),
            credits,
        )
        .await
        .map_err(|x| x.message)?;
        return Ok(crate::no_credits(Value::from(
            list.into_iter().take(25).collect::<Vec<_>>(),
        )));
    }
    let id = s(a, "id")?;
    let input = a
        .get("input")
        .filter(|v| v.is_object())
        .ok_or_else(|| bad("input"))?;
    toolkit::run_charged(
        ctx.db,
        &providers()?,
        co,
        who,
        id,
        input,
        Default::default(),
    )
    .await
    .map(crate::no_credits)
    .map_err(|x| x.message)
}
