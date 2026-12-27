//! Ask CMO on Home (Node `pipeline/ask/cmo.ts`). Reads every agent at once: Search's read and plan, LinkedIn's
//! numbers, Outbound's week, the Newsletter, spend and Activity, plus the warehouse's exact numbers. Numbers are
//! ours; the AI writes, for this month: what's working and not per agent, where to put effort (3 moves), one bet
//! turned into work for each channel, and what to leave. In the chat it may make a to-do card only.
use super::schema::{self, Sch};
use super::{Context, arr, join, nf, plural, state_doc, t};
use crate::competitors::Comp;
use crate::search::{Fail, jre};
use crate::toolkit::js;
use serde_json::{Map, Value, json};

pub const AGENTS: [&str; 4] = ["search", "social", "outbound", "newsletter"];
fn agent_name(a: &str) -> String {
    match a {
        "search" => "Search & AI",
        "social" => "LinkedIn",
        "outbound" => "Outbound",
        "newsletter" => "Newsletter",
        _ => "undefined",
    }
    .into()
}
pub const SYSTEM: &str = "You are the CMO of this company, looking at every channel together. Plain English, short, marketers' words. Use only the numbers you are given; never invent figures, clients or claims. A count of 0 means it hasn't happened: never say something is posting, sending, ranking or working unless a number above zero shows it. Never contradict a fact you were given. Reply with one JSON object only.";
pub const STEPS: [&str; 4] = [
    "Looking at each agent",
    "Going through this month's numbers",
    "Thinking it through",
    "Double-checking the numbers",
];

/// The first-run rule: a review needs at least one set-up agent that has put something out.
pub fn review_ready(agents: &[Value]) -> bool {
    agents.iter().any(|a| {
        js::truthy(&a["unlocked"]) && js::truthy(&a["setUp"]) && js::to_number(&a["output"]) > 0.
    })
}

fn line(agent: &str, set_up: bool, output: Option<f64>, facts: Vec<String>) -> Value {
    let mut m = Map::new();
    m.insert("agent".into(), json!(agent));
    m.insert("unlocked".into(), json!(true));
    m.insert("setUp".into(), json!(set_up));
    if let Some(o) = output {
        m.insert("output".into(), js::jnum(o));
    }
    m.insert("facts".into(), json!(facts));
    Value::Object(m)
}

/// Node `cmoNumbers`.
pub async fn numbers(c: &Comp, company: &str) -> Result<Value, Fail> {
    let db = &c.db;
    let sdoc = state_doc(db, company, "search").await?;
    let gdoc = state_doc(db, company, "gtm").await?;
    let mut agents = vec![];

    // Search
    let sr: Value = sqlx::query_scalar::<_, Value>(
        "select read from ask_reads where company_id = $1 and agent = 'search'",
    )
    .bind(company)
    .fetch_optional(db)
    .await?
    .unwrap_or(Value::Null);
    let pages = arr(&sdoc["pages"]);
    let live = pages.iter().filter(|p| p["state"] == "published").count();
    let in_plan = pages
        .iter()
        .filter(|p| p["state"] != "stopped" && p["state"] != "published")
        .count();
    let mine: Vec<Value> = arr(&sr["numbers"]["markets"])
        .iter()
        .flat_map(|m| arr(&m["stand"]))
        .filter(|x| js::truthy(&x["mine"]))
        .collect();
    let bets = arr(&sr["bets"]);
    let mut facts = vec![
        format!("{live} page{} live, {in_plan} in the plan", plural(live)),
        if mine.is_empty() {
            "no competitor research yet".into()
        } else {
            format!(
                "non-brand visits/month: {}",
                mine.iter()
                    .map(|m| nf(js::to_number(&m["nonbrand"])))
                    .collect::<Vec<_>>()
                    .join(" + ")
            )
        },
    ];
    if !bets.is_empty() {
        facts.push(format!(
            "bets: {}",
            bets.iter()
                .map(|b| t(&b["name"]))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    facts.extend(
        arr(&sr["numbers"]["blockers"])
            .iter()
            .map(|b| format!("{}: {}", t(&b["level"]), t(&b["title"]))),
    );
    agents.push(line(
        "search",
        js::truthy(&sdoc["context"]["site"]),
        Some(live as f64),
        facts,
    ));

    // LinkedIn
    match super::linkedin::numbers(c, company).await {
        Ok(li) => {
            let them: Vec<f64> = arr(&li["stand"])
                .iter()
                .filter(|x| !js::truthy(&x["mine"]) && js::truthy(&x["perWeek"]))
                .map(|x| js::to_number(&x["perWeek"]))
                .collect();
            // Plain facts only: "1 account posting" next to "0 posts" read as a contradiction.
            let y = &li["you"];
            let posted = js::to_number(&y["posted90"]);
            let mut facts = vec![
                if posted > 0. {
                    format!(
                        "{} posts in 90 days ({}/week), {} planned, from {} account(s)",
                        js::num_str(posted),
                        super::or(&y["perWeek"], "0"),
                        t(&y["planned"]),
                        t(&y["people"])
                    )
                } else {
                    format!("nothing posted yet, {} planned", t(&y["planned"]))
                },
                if js::truthy(&y["connected"]) {
                    "LinkedIn connected"
                } else {
                    "LinkedIn not connected"
                }
                .into(),
                if them.is_empty() {
                    "competitors' LinkedIn not read yet".into()
                } else {
                    format!(
                        "competitors post {}–{} a week",
                        js::num_str(them.iter().copied().fold(f64::INFINITY, f64::min)),
                        js::num_str(them.iter().copied().fold(f64::NEG_INFINITY, f64::max))
                    )
                },
            ];
            let (unconnected, one) = (jre("isn't connected", "i"), jre("only one account", "i"));
            facts.extend(
                arr(&li["blockers"])
                    .iter()
                    .filter(|b| {
                        let title = t(&b["title"]);
                        !unconnected.is_match(&title) && (posted > 0. || !one.is_match(&title))
                    })
                    .map(|b| format!("{}: {}", t(&b["level"]), t(&b["title"]))),
            );
            agents.push(line(
                "social",
                gdoc["social"]["setup"] == "done",
                Some(posted),
                facts,
            ));
        }
        Err(_) => agents.push(line("social", false, None, vec![])),
    }

    // Outbound
    match crate::outbound::views::summary(db, company).await {
        Ok(o) => {
            let icp_keys = match &o["icp"] {
                Value::Object(m) => m.len(),
                Value::Array(a) => a.len(),
                Value::String(s) => s.encode_utf16().count(),
                _ => 0,
            };
            let w = &o["week"];
            let mut facts = vec![
                format!(
                    "this week: {} sent, {} replies, {} meetings",
                    t(&w["sent"]),
                    t(&w["replied"]),
                    t(&w["meetings"])
                ),
                format!("{} message(s) waiting for review", t(&o["review"])),
            ];
            facts.extend(arr(&o["needs"]).iter().take(3).map(|n| t(&n["text"])));
            agents.push(line(
                "outbound",
                js::truthy(&o["setup"]["done"]) || icp_keys > 0,
                Some(js::to_number(&w["sent"])),
                facts,
            ));
        }
        Err(_) => agents.push(line("outbound", false, None, vec!["not set up".into()])),
    }

    // Newsletter
    let nl = &gdoc["newsletter"];
    let issues = arr(&nl["issues"]);
    let sent = issues.iter().filter(|i| i["state"] == "sent").count();
    let set_up = nl["setup"] == "done";
    agents.push(line(
        "newsletter",
        set_up,
        Some(sent as f64),
        if set_up {
            vec![
                format!("{sent} issues sent, {} in progress", issues.len() - sent),
                format!(
                    "{}{}",
                    t(&nl["cadence"]),
                    if js::truthy(&nl["tool"]["count"]) {
                        format!(", {} readers", nf(js::to_number(&nl["tool"]["count"])))
                    } else {
                        String::new()
                    }
                ),
            ]
        } else {
            vec!["not set up".into()]
        },
    ));

    let now = chrono::Utc::now();
    // The wallet's month (the app's `balance()`): used this month and what's left.
    let bal = crate::b::budgets::balance(db, company)
        .await
        .map_err(|e| sqlx::Error::Protocol(e.to_string()))?;
    let (used, left) = (bal.used, bal.available);
    let month = now.format("%Y-%m").to_string();
    let runs: Vec<Value> = super::activity(db, company, 500, None)
        .await?
        .into_iter()
        .filter(|a| js::slice(&t(&a["at"]), 7) == month)
        .collect();
    let mut by_agent = Map::new();
    for r in &runs {
        let k = t(&r["agent"]);
        let v = by_agent.get(&k).map_or(0., js::to_number) + js::to_number(&r["credits"]);
        by_agent.insert(k, js::jnum(v));
    }
    let mut yes: Vec<Value> = arr(&sr["numbers"]["needsYes"])
        .iter()
        .map(|y| y["title"].clone())
        .collect();
    let cards: Vec<String> = sqlx::query_scalar(
        "select title from todo_cards where company_id = $1 and status = 'open' and kind = 'yes'",
    )
    .bind(company)
    .fetch_all(db)
    .await?;
    yes.extend(cards.into_iter().map(Value::String));
    let cx = &sdoc["context"];
    let company_json = json!({
        "name": t(&cx["company"]),
        "site": t(&cx["site"]),
        "sells": arr(&cx["offerings"]).iter().map(js::string).filter(|s| !s.is_empty()).take(4).collect::<Vec<_>>(),
        "buyers": t(&cx["buyers"]),
    });
    let data = crate::wh::facts::warehouse_facts(db, company, None)
        .await
        .unwrap_or_default();
    let ready = review_ready(&agents) || crate::wh::facts::has_data(&data);
    Ok(json!({
        "agents": agents,
        "credits": { "used": js::jnum(used), "left": js::jnum(left), "byAgent": by_agent },
        "runs": runs.len(),
        "yes": yes,
        "searchBets": bets.iter().map(|b| format!("{}: {}", t(&b["name"]), t(&b["title"]))).collect::<Vec<_>>(),
        "company": company_json,
        "data": data.iter().map(|x| x.json()).collect::<Vec<_>>(),
        "ready": ready,
    }))
}

async fn company_lines(db: &sqlx::PgPool, company: &str) -> Result<Vec<String>, Fail> {
    let d = state_doc(db, company, "search").await?;
    let c = &d["context"];
    let markets: Vec<String> = std::iter::once(c["country"].clone())
        .chain(arr(&c["markets"]))
        .filter(js::truthy)
        .map(|v| t(&v))
        .collect();
    Ok(vec![
        format!("Company: {} ({})", t(&c["company"]), t(&c["site"])),
        format!("Sells: {}", join(&c["offerings"], "; ")),
        format!("Buyers: {}", t(&c["buyers"])),
        format!("Markets: {}", markets.join(", ")),
        format!(
            "Facts: {}",
            arr(&c["productFacts"])
                .iter()
                .take(10)
                .map(t)
                .collect::<Vec<_>>()
                .join("; ")
        ),
    ])
}
fn agent_lines(n: &Value) -> Vec<String> {
    let mut out = vec![];
    let data = arr(&n["data"]);
    if !data.is_empty() {
        for x in &data {
            out.push(format!(
                "{}{}:",
                t(&x["label"]).to_uppercase(),
                if js::truthy(&x["connected"]) {
                    ""
                } else {
                    " (not connected)"
                }
            ));
            out.extend(arr(&x["lines"]).iter().map(|l| format!("- {}", t(l))));
        }
        out.push(String::new());
    }
    out.push("EACH AGENT THIS MONTH:".into());
    out.extend(arr(&n["agents"]).iter().map(|a| {
        let facts = join(&a["facts"], "; ");
        let (unlocked, set_up) = (js::truthy(&a["unlocked"]), js::truthy(&a["setUp"]));
        format!(
            "- {}{}: {}{}",
            agent_name(&t(&a["agent"])),
            if !unlocked {
                " (locked)"
            } else if !set_up {
                " (not set up)"
            } else {
                ""
            },
            if facts.is_empty() {
                "nothing yet".into()
            } else {
                facts
            },
            if set_up && unlocked && js::to_number(&a["output"]) == 0. {
                " (nothing has gone out yet)"
            } else {
                ""
            }
        )
    }));
    let bets = join(&n["searchBets"], " | ");
    out.push(format!(
        "SEARCH BETS: {}",
        if bets.is_empty() { "none yet" } else { &bets }
    ));
    let by: Vec<String> = n["credits"]["byAgent"]
        .as_object()
        .map(|o| {
            o.iter()
                .map(|(k, v)| format!("{k} {}", nf(js::to_number(v))))
                .collect()
        })
        .unwrap_or_default();
    out.push(format!(
        "CREDITS THIS MONTH: {} used, {} left; by agent: {}",
        nf(js::to_number(&n["credits"]["used"])),
        nf(js::to_number(&n["credits"]["left"])),
        if by.is_empty() {
            "none".into()
        } else {
            by.join(", ")
        }
    ));
    let yes = join(&n["yes"], " | ");
    out.push(format!(
        "NEEDS THEIR YES: {}",
        if yes.is_empty() { "nothing" } else { &yes }
    ));
    out
}

pub fn read_schema() -> Sch {
    use schema::*;
    obj(vec![
        (
            "byAgent",
            arr_or(
                obj(vec![
                    ("agent", s(0, usize::MAX)),
                    ("working", s_or(160, "")),
                    ("notWorking", s_or(160, "")),
                    ("next", s_or(160, "")),
                ]),
                6,
            ),
        ),
        (
            "effort",
            arr(obj(vec![("title", s(1, 90)), ("why", s_or(240, ""))]), 1, 3),
        ),
        (
            "bet",
            obj(vec![
                ("name", s(1, 60)),
                (
                    "lanes",
                    arr_or(
                        obj(vec![("agent", s(0, usize::MAX)), ("move", s(1, 160))]),
                        4,
                    ),
                ),
            ]),
        ),
        ("notNow", s_or(300, "")),
    ])
}
pub async fn read_prompt(db: &sqlx::PgPool, n: &Value, company: &str) -> Result<String, Fail> {
    let mut l = company_lines(db, company).await?;
    l.push(String::new());
    l.extend(agent_lines(n));
    l.extend([
        String::new(),
        "As the CMO, write this month's review. For each agent that is unlocked: what's working, what isn't, the next move (one short line each; for agents not set up, the next move is to set them up only if it would help now).".into(),
        "Rules: say only what the lines above show. 'Working' must point to a number above zero; if there is none, leave it empty. For an agent not set up, leave 'working' and 'notWorking' empty. Don't repeat the same fact twice in different words.".into(),
        "The CRM, Search Console, Google Analytics, LinkedIn Ads and Meta Ads lines are their real results: lean on them first (deals won and where they came from, clicks, spend), quote numbers exactly as written, and never estimate a number that isn't there. If a source says it isn't connected, don't describe its results.".into(),
        "Then where to put effort this month: 3 moves, most important first, each with why. Then one bet carried across channels: its name and, for each relevant agent, the move in that channel. Then what to leave for later.".into(),
        format!("Use these agent keys: {}.", AGENTS.join(", ")),
        r#"JSON: {"byAgent":[{"agent":"search","working":"…","notWorking":"…","next":"…"}],"effort":[{"title":"…","why":"…"}],"bet":{"name":"…","lanes":[{"agent":"search","move":"…"}]},"notNow":"…"}"#.into(),
    ]);
    Ok(l.join("\n"))
}
/// Keep only what our numbers back: unlocked agents, nothing "working" for an agent that isn't set up or has put
/// nothing out.
pub fn clean_read(mut r: Value, n: &Value) -> Value {
    let agents = arr(&n["agents"]);
    let find = |a: &Value| {
        let a = t(a);
        agents.iter().find(|x| t(&x["agent"]) == a).cloned()
    };
    let ok = |a: &Value| {
        AGENTS.contains(&t(a).as_str()) && find(a).is_some_and(|l| js::truthy(&l["unlocked"]))
    };
    let by: Vec<Value> = arr(&r["byAgent"])
        .into_iter()
        .filter(|x| ok(&x["agent"]))
        .map(|mut x| {
            let l = find(&x["agent"]).unwrap_or(Value::Null);
            if !js::truthy(&l["setUp"]) {
                x["working"] = json!("");
                x["notWorking"] = json!("");
            } else if js::to_number(&l["output"]) <= 0. {
                x["working"] = json!("");
            }
            x
        })
        .collect();
    let lanes: Vec<Value> = arr(&r["bet"]["lanes"])
        .into_iter()
        .filter(|x| ok(&x["agent"]))
        .collect();
    r["byAgent"] = json!(by);
    r["bet"]["lanes"] = json!(lanes);
    r
}
pub async fn context(c: &Comp, company: &str, read: &Value) -> Result<Context, Fail> {
    // Today's numbers, not the ones saved with the last review (that may be weeks old).
    let n = match numbers(c, company).await {
        Ok(n) => n,
        Err(_) => read["numbers"].clone(),
    };
    let acts: Vec<String> = super::activity(&c.db, company, 10, None)
        .await?
        .iter()
        .map(|a| {
            let credits = js::to_number(&a["credits"]);
            format!(
                "{} {}: {} [{}] {}{}",
                js::slice(&t(&a["at"]), 10),
                t(&a["agentLabel"]),
                t(&a["label"]),
                t(&a["why"]),
                t(&a["note"]),
                if credits != 0. && !credits.is_nan() {
                    format!(" · {} credits", js::num_str(credits))
                } else {
                    String::new()
                }
            )
        })
        .collect();
    let mut lines = company_lines(&c.db, company).await?;
    lines.push(String::new());
    lines.extend(agent_lines(&n));
    // A review written before there was real activity isn't shown, so the chat doesn't lean on it either.
    let ai = &read["ai"];
    if js::truthy(&n["ready"]) && js::truthy(ai) {
        lines.push("THIS MONTH'S REVIEW:".into());
        lines.extend(
            arr(&ai["effort"])
                .iter()
                .map(|e| format!("- {}: {}", t(&e["title"]), t(&e["why"]))),
        );
        lines.push(format!(
            "BET ACROSS CHANNELS: {} — {}",
            t(&ai["bet"]["name"]),
            arr(&ai["bet"]["lanes"])
                .iter()
                .map(|l| format!("{}: {}", t(&l["agent"]), t(&l["move"])))
                .collect::<Vec<_>>()
                .join("; ")
        ));
    } else {
        lines.push("THIS MONTH'S REVIEW: none yet (nothing has gone out from any agent yet). Don't describe results that don't exist; help them get started.".into());
    }
    lines.push("RECENT ACTIVITY:".into());
    if acts.is_empty() {
        lines.push("(none)".into());
    } else {
        lines.extend(acts);
    }
    let agents = arr(&n["agents"]);
    let first = |k: &str| {
        agents
            .iter()
            .find(|a| a["agent"] == k)
            .map(|a| t(&a["facts"][0]))
            .unwrap_or_default()
    };
    let mut sources = vec![
        json!({ "label": "Search", "detail": first("search") }),
        json!({ "label": "LinkedIn", "detail": first("social") }),
        json!({ "label": "Outbound", "detail": first("outbound") }),
        json!({ "label": "Newsletter", "detail": first("newsletter") }),
    ];
    let source = jre("^Source:", "");
    for x in arr(&n["data"])
        .iter()
        .filter(|x| js::truthy(&x["connected"]))
    {
        let ls = arr(&x["lines"]);
        let detail = ls
            .iter()
            .map(t)
            .find(|l| !source.is_match(l))
            .or_else(|| ls.first().map(t))
            .unwrap_or_default();
        sources.push(json!({ "label": x["label"], "detail": detail }));
    }
    let runs = js::to_number(&n["runs"]);
    sources.push(json!({ "label": "Credits", "detail": format!("{} used · {} left", nf(js::to_number(&n["credits"]["used"])), nf(js::to_number(&n["credits"]["left"]))) }));
    sources.push(json!({ "label": "Activity", "detail": format!("{} run{} this month", t(&n["runs"]), if runs == 1. { "" } else { "s" }) }));
    Ok(Context { lines, sources })
}
