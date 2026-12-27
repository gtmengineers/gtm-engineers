//! LinkedIn › Ask AI (Node `pipeline/ask/linkedin.ts`). Numbers (ours): your posting (from the LinkedIn plan: posted
//! posts and their stats, what's planned, who posts) against competitors' company pages (followers, posts a week,
//! engagement per 1,000 followers, formats, their best posts). The AI writes the bets, the cadence call and the
//! first posts; it may offer to add a post to the plan or re-read competitor data. Nothing runs until pressed.
use super::schema::{self, Sch};
use super::{Context, arr, join, nf_or, or, plural, state_doc, t};
use crate::competitors::Comp;
use crate::search::Fail;
use crate::toolkit::js;
use serde_json::{Map, Value, json};

const FORMATS: [&str; 4] = ["text", "image", "carousel", "poll"];
pub const SYSTEM: &str = "You are the head of marketing for this company, looking at LinkedIn. Plain English, short, marketers' words. Use only the numbers you are given; never invent figures, clients or claims. Reply with one JSON object only.";
pub const STEPS: [&str; 4] = [
    "Looking at competitors' posts",
    "Going through your plan and posts",
    "Thinking it through",
    "Double-checking the numbers",
];
pub const ACTIONS: &[(&str, &str)] = &[
    (
        "add_post",
        r#"{"title":"working title","format":"text|image|carousel|poll","account":"profile|page"} = add a post to their LinkedIn plan"#,
    ),
    (
        "refresh_linkedin",
        r#"{} = re-read competitors' LinkedIn pages (costs a few cents; only if the data looks stale or they ask; label it "Refresh competitor data")"#,
    ),
];

pub fn valid_action(kind: &str, args: &Value) -> bool {
    if kind == "add_post" {
        return !js::trim(&t(&args["title"])).is_empty();
    }
    kind == "refresh_linkedin"
}
pub fn has_numbers(n: &Value) -> bool {
    !arr(&n["stand"]).is_empty() || js::to_number(&n["you"]["posted90"]) > 0.
}

/// `{ ...stats }` engagement: reactions + comments + reposts (missing = 0), or None without stats.
fn stat_eng(p: &Value) -> Option<f64> {
    js::truthy(&p["stats"]).then(|| {
        let s = &p["stats"];
        ["reactions", "comments", "reposts"]
            .iter()
            .map(|k| js::to_number(&s[*k]))
            .sum()
    })
}
fn put(m: &mut Map<String, Value>, k: &str, v: Option<&Value>) {
    if let Some(v) = v {
        m.insert(k.into(), v.clone());
    }
}
/// A number, or null (as `x ?? null` keeps it in JSON).
fn num(v: f64) -> Value {
    js::jnum(v)
}

/// Node `liNumbers`.
pub async fn numbers(c: &Comp, company: &str) -> Result<Value, Fail> {
    numbers_at(c, company, chrono::Utc::now().timestamp_millis() as f64).await
}
pub async fn numbers_at(c: &Comp, company: &str, now_ms: f64) -> Result<Value, Fail> {
    let s = crate::competitors::linkedin::li_snapshots(c, company).await?;
    let g = state_doc(&c.db, company, "gtm").await?;
    let social = &g["social"];
    let posts = arr(&social["posts"]);
    let since = now_ms - 90. * 864e5;
    let posted: Vec<&Value> = posts
        .iter()
        .filter(|p| {
            p["state"] == "posted"
                && (!js::truthy(&p["postedAt"])
                    || js::parse_date(&t(&p["postedAt"])).is_none_or(|d| d > since))
        })
        .collect();
    let engs: Vec<f64> = posted.iter().filter_map(|p| stat_eng(p)).collect();
    let planned = posts
        .iter()
        .filter(|p| {
            [
                "planned",
                "writing",
                "review",
                "scheduled",
                "waiting_claude",
            ]
            .contains(&p["state"].as_str().unwrap_or("\u{0}"))
        })
        .count();
    let recent: Vec<Value> = posts[posts.len().saturating_sub(12)..]
        .iter()
        .map(|p| {
            let mut m = Map::new();
            m.insert("title".into(), json!(js::slice(&t(&p["title"]), 90)));
            put(&mut m, "state", p.get("state"));
            put(&mut m, "kind", p.get("kind"));
            m.insert("eng".into(), stat_eng(p).map_or(Value::Null, num));
            Value::Object(m)
        })
        .collect();
    let per_week = (!posted.is_empty())
        .then(|| js::round(posted.len() as f64 / 13. * 10.) / 10.)
        .map_or(Value::Null, num);
    let you = json!({
        "connected": js::truthy(&social["accounts"]["profile"]["connected"]) || js::truthy(&social["accounts"]["page"]["connected"]),
        "posted90": posted.len(),
        "perWeek": per_week,
        "avgEng": if engs.is_empty() { Value::Null } else { num(js::round(engs.iter().sum::<f64>() / engs.len() as f64)) },
        "planned": planned,
        "people": 1 + social["people"].as_array().map_or(0, Vec::len),
        "pillars": social["voice"]["pillars"].as_array().map(|a| a.iter().take(8).cloned().collect::<Vec<_>>()).unwrap_or_default(),
        "recent": recent,
    });
    let rows = arr(&s["rows"]);
    let mut stand: Vec<Value> = rows
        .iter()
        .map(|r| {
            let m = &r["metrics"];
            let mut formats: Vec<(String, f64)> = m["formats"]
                .as_object()
                .map(|o| {
                    o.iter()
                        .map(|(k, v)| (k.clone(), js::to_number(v)))
                        .collect()
                })
                .unwrap_or_default();
            formats.sort_by(|a, b| b.1.total_cmp(&a.1));
            let mut x = Map::new();
            x.insert("domain".into(), r["domain"].clone());
            x.insert("mine".into(), r["mine"].clone());
            x.insert("page".into(), r["page_url"].clone());
            put(&mut x, "followers", m.get("followers"));
            put(&mut x, "perWeek", m.get("perWeek"));
            put(&mut x, "avgEng", m.get("avgEng"));
            put(&mut x, "engPer1k", m.get("engPer1k"));
            x.insert(
                "topFormat".into(),
                formats.first().map_or(Value::Null, |f| json!(f.0)),
            );
            Value::Object(x)
        })
        .collect();
    let mine = |x: &Value| f64::from(u8::from(js::truthy(&x["mine"])));
    let per1k = |x: &Value| {
        if x["engPer1k"].is_null() {
            -1.
        } else {
            js::to_number(&x["engPer1k"])
        }
    };
    stand.sort_by(|a, b| {
        (mine(b) - mine(a))
            .total_cmp(&0.)
            .then((per1k(b) - per1k(a)).total_cmp(&0.))
    });
    let ws = crate::search::jre(r"\s+", "");
    let mut top: Vec<(f64, Value)> = rows
        .iter()
        .filter(|r| !js::truthy(&r["mine"]))
        .flat_map(|r| {
            arr(&r["posts"])
                .into_iter()
                .map(|p| {
                    let eng = js::to_number(&p["likes"])
                        + js::to_number(&p["comments"])
                        + js::to_number(&p["shares"]);
                    let text = crate::competitors::linkedin::clip(
                        &ws.replace_all(&t(&p["text"]), " "),
                        160,
                    );
                    (
                        eng,
                        json!({ "domain": r["domain"], "format": p["format"], "eng": num(eng), "text": text, "url": p["url"], "at": js::slice(&t(&p["at"]), 10) }),
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect();
    top.sort_by(|a, b| b.0.total_cmp(&a.0));
    let top: Vec<Value> = top.into_iter().take(10).map(|x| x.1).collect();
    let mut blockers = vec![];
    if you["connected"] != true {
        blockers.push(json!({ "level": "Blocker", "title": "LinkedIn isn't connected", "detail": "Posts can be planned and written, but not scheduled or measured" }));
    }
    let mut their: Vec<f64> = stand
        .iter()
        .filter(|x| !js::truthy(&x["mine"]) && js::truthy(&x["perWeek"]))
        .map(|x| js::to_number(&x["perWeek"]))
        .collect();
    their.sort_by(f64::total_cmp);
    let median = their.get(their.len() / 2).copied();
    let you_week = you["perWeek"].as_f64().unwrap_or(0.);
    if let Some(m) = median.filter(|m| *m != 0. && you_week < m / 2.) {
        blockers.push(json!({ "level": "Major", "title": format!("You post {} a week; competitors post {}", js::num_str(you_week), js::num_str(m)), "detail": "Cadence decides reach on LinkedIn more than any single post" }));
    }
    if you["people"].as_u64().unwrap_or(1) <= 1 {
        blockers.push(json!({ "level": "Major", "title": "Only one account posts", "detail": "Founder and team posts usually reach far more than the company page" }));
    }
    Ok(
        json!({ "period": s["period"], "stand": stand, "top": top, "you": you, "blockers": blockers }),
    )
}

async fn company_lines(db: &sqlx::PgPool, company: &str) -> Result<Vec<String>, Fail> {
    let d = state_doc(db, company, "search").await?;
    let c = &d["context"];
    Ok(vec![
        format!("Company: {} ({})", t(&c["company"]), t(&c["site"])),
        format!("Sells: {}", join(&c["offerings"], "; ")),
        format!("Buyers: {}", t(&c["buyers"])),
        format!(
            "Facts: {}",
            arr(&c["productFacts"])
                .iter()
                .take(12)
                .map(t)
                .collect::<Vec<_>>()
                .join("; ")
        ),
    ])
}
fn stand_lines(n: &Value) -> Vec<String> {
    let mut out = vec![
        "LINKEDIN COMPANY PAGES (followers | posts a week | avg engagement per post | per 1,000 followers | main format):".to_owned(),
    ];
    out.extend(arr(&n["stand"]).iter().map(|x| {
        format!(
            "  {}{}: {}",
            t(&x["domain"]),
            if js::truthy(&x["mine"]) { " (you)" } else { "" },
            if js::truthy(&x["page"]) {
                format!(
                    "{} | {} | {} | {} | {}",
                    nf_or(&x["followers"]),
                    or(&x["perWeek"], "?"),
                    or(&x["avgEng"], "?"),
                    or(&x["engPer1k"], "?"),
                    or(&x["topFormat"], "?")
                )
            } else {
                "no company page found".into()
            }
        )
    }));
    out.push("THEIR BEST RECENT POSTS (who | format | engagement | text):".into());
    out.extend(arr(&n["top"]).iter().map(|x| {
        format!(
            "  {} | {} | {} | {}",
            t(&x["domain"]),
            js::tpl(&x["format"]),
            t(&x["eng"]),
            t(&x["text"])
        )
    }));
    let y = &n["you"];
    let pillars = join(&y["pillars"], ", ");
    out.push(format!(
        "YOU: {}, {} posts in 90 days ({}/week), avg engagement {}, {} planned, {} account(s) posting, pillars: {}",
        if js::truthy(&y["connected"]) {
            "connected"
        } else {
            "LinkedIn not connected"
        },
        t(&y["posted90"]),
        or(&y["perWeek"], "0"),
        or(&y["avgEng"], "?"),
        t(&y["planned"]),
        t(&y["people"]),
        if pillars.is_empty() {
            "none set".into()
        } else {
            pillars
        }
    ));
    out.push("BLOCKERS:".into());
    out.extend(
        arr(&n["blockers"])
            .iter()
            .map(|b| format!("- {}", t(&b["title"]))),
    );
    out
}

pub fn read_schema() -> Sch {
    use schema::*;
    obj(vec![
        (
            "bets",
            arr(
                obj(vec![
                    ("name", s(1, 40)),
                    ("title", s(1, 90)),
                    ("why", s(1, 320)),
                    ("format", s_or(30, "")),
                ]),
                1,
                3,
            ),
        ),
        ("cadence", s_or(240, "")),
        ("notNow", s_or(300, "")),
        (
            "firstPosts",
            arr_or(
                obj(vec![
                    ("title", s(1, 110)),
                    ("pillar", s_or(40, "")),
                    ("format", s_or(usize::MAX, "text")),
                    ("account", s_or(usize::MAX, "profile")),
                    ("why", s_or(200, "")),
                ]),
                6,
            ),
        ),
    ])
}
pub async fn read_prompt(db: &sqlx::PgPool, n: &Value, company: &str) -> Result<String, Fail> {
    let mut l = company_lines(db, company).await?;
    l.push(String::new());
    l.extend(stand_lines(n));
    l.extend([
        String::new(),
        "Make the call for LinkedIn. Pick up to 3 bets: themes or formats where competitors are weak or where their best posts show demand, that fit what this company sells and can prove. Say the cadence (who posts, how often) and what to leave for later.".into(),
        "Then up to 6 first posts: a working title, its pillar, format (text, image, carousel or poll) and account (profile = the founder, page = the company page), with one line on why.".into(),
        r#"JSON: {"bets":[{"name":"2-3 words","title":"what to own","why":"with the numbers","format":"text|image|carousel|poll|mixed"}],"cadence":"…","notNow":"…","firstPosts":[{"title":"…","pillar":"…","format":"text","account":"profile","why":"…"}]}"#.into(),
    ]);
    Ok(l.join("\n"))
}
/// Formats outside the four become text; any account but the page is the founder's profile.
pub fn clean_read(mut r: Value) -> Value {
    if let Some(ps) = r["firstPosts"].as_array_mut() {
        for p in ps {
            if !FORMATS.contains(&p["format"].as_str().unwrap_or("")) {
                p["format"] = json!("text");
            }
            p["account"] = json!(if p["account"] == "page" {
                "page"
            } else {
                "profile"
            });
        }
    }
    r
}
pub async fn context(c: &Comp, company: &str, read: &Value) -> Result<Context, Fail> {
    let n = &read["numbers"];
    let acts: Vec<String> = super::activity(&c.db, company, 8, Some("social"))
        .await?
        .iter()
        .map(|a| {
            format!(
                "{} {} [{}] {}",
                js::slice(&t(&a["at"]), 10),
                t(&a["label"]),
                t(&a["why"]),
                t(&a["note"])
            )
        })
        .collect();
    let mut lines = company_lines(&c.db, company).await?;
    lines.push(String::new());
    lines.extend(stand_lines(n));
    lines.push("THE BETS:".into());
    lines.extend(
        arr(&read["ai"]["bets"])
            .iter()
            .map(|b| format!("- {}: {}", t(&b["name"]), t(&b["title"]))),
    );
    lines.push(format!("CADENCE: {}", t(&read["ai"]["cadence"])));
    lines.push("THEIR LINKEDIN PLAN (latest):".into());
    let recent = arr(&n["you"]["recent"]);
    if recent.is_empty() {
        lines.push("(empty)".into());
    } else {
        lines.extend(recent.iter().map(|p| {
            format!(
                "- {} ({}, {}{})",
                t(&p["title"]),
                js::tpl(&p["kind"]),
                js::tpl(&p["state"]),
                if p["eng"].is_null() {
                    String::new()
                } else {
                    format!(", {} engagement", t(&p["eng"]))
                }
            )
        }));
    }
    lines.push("RECENT ACTIVITY:".into());
    if acts.is_empty() {
        lines.push("(none)".into());
    } else {
        lines.extend(acts.iter().cloned());
    }
    let stand = arr(&n["stand"]);
    let people = js::to_number(&n["you"]["people"]);
    Ok(Context {
        lines,
        sources: vec![
            json!({ "label": "Competitors' LinkedIn", "detail": if js::truthy(&n["period"]) { format!("{} · {} pages · {} top posts", t(&n["period"]), stand.iter().filter(|x| js::truthy(&x["page"])).count(), arr(&n["top"]).len()) } else { "not read yet".into() } }),
            json!({ "label": "Your posts", "detail": format!("{} in 90 days · {} planned", t(&n["you"]["posted90"]), t(&n["you"]["planned"])) }),
            json!({ "label": "Your plan", "detail": format!("{} account{} posting", t(&n["you"]["people"]), if people == 1. { "" } else { "s" }) }),
            json!({ "label": "Activity", "detail": format!("last {} run{}", acts.len(), plural(acts.len())) }),
        ],
    })
}
