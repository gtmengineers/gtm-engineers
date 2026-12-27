//! The company's schedules on screen (Node: `cards`, `update`, `addSchedule`, `removeSchedule`, `estimateFor`,
//! `ADDABLE` and the registry's titles, covers and estimates in `pipeline/schedules/engine.ts`, plus `elsewhere` in
//! `app/api/schedules/route.ts`). The tick and the runs live in `tick.rs` and the `schedule_run` job.

use super::tick::{cadence_of, clean, js_string, list, live_pages, truthy};
use super::timing::{Cadence, DEFAULT_TZ, Every, describe, next_at};
use crate::search::weekly;
use chrono::Datelike;
use gtm_jobs::{NewJob, route::enqueue};
use jiff::tz::TimeZone;
use serde_json::{Value, json};
use sqlx::PgPool;

const ISO: &str = r#"'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"'"#;

#[derive(Debug)]
pub enum Error {
    /// Shown to the person as is.
    Say(String),
    Db(sqlx::Error),
}
impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        Self::Db(e)
    }
}
fn say<T>(m: &str) -> Result<T, Error> {
    Err(Error::Say(m.into()))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Timed,
    Rule,
}

/// One schedule: a built-in, or one the company added (`added` = its type and params).
#[derive(Clone)]
pub struct Def {
    key: String,
    agent: &'static str,
    title: String,
    kind: Kind,
    every: Vec<Every>,
    dflt: Value,
    dflt_max: Option<i64>,
    starts_on: bool,
    added: Option<(String, Value)>,
}

use Every::*;

fn builtin(key: &str, agent: &'static str, title: &str, every: &[Every], dflt: Value) -> Def {
    Def {
        key: key.into(),
        agent,
        title: title.into(),
        kind: Kind::Timed,
        every: every.to_vec(),
        dflt,
        dflt_max: None,
        starts_on: false,
        added: None,
    }
}

const PLATFORMS: [(&str, &str, &str); 4] = [
    ("linkedin", "LinkedIn", "track_li_ads"),
    ("google", "Google", "track_g_ads"),
    ("meta", "Meta", "track_meta_ads"),
    ("tiktok", "TikTok", "track_tiktok_ads"),
];

fn registry() -> Vec<Def> {
    let mut v = vec![
        builtin(
            "search.competitor_refresh",
            "search",
            "Competitor data refresh",
            &[TwoWeeks, Month, ThreeMonths],
            json!({"every":"month","weekday":1,"nth":1,"time":"10:30"}),
        ),
        builtin(
            "search.new_fill",
            "search",
            "Read competitors you added",
            &[Week, TwoWeeks, Month],
            json!({"every":"week","weekday":1,"time":"10:00"}),
        ),
        builtin(
            "search.rank_check",
            "search",
            "Rank check",
            &[Week, TwoWeeks],
            json!({"every":"week","weekday":1,"time":"11:30"}),
        ),
        // The published pages' live copies, read for free; changes Google cares about become cards.
        builtin(
            "search.page_check",
            "search",
            "Published pages check",
            &[Week, TwoWeeks],
            json!({"every":"week","weekday":1,"time":"11:45"}),
        ),
        builtin(
            "search.ai_check",
            "search",
            "AI answers check",
            &[Week, TwoWeeks],
            json!({"every":"week","weekday":1,"time":"12:30"}),
        ),
        builtin(
            "workspace.site_reread",
            "workspace",
            "Website re-read",
            &[Week, TwoWeeks, Month],
            json!({"every":"week","weekday":3,"time":"09:00"}),
        ),
        builtin(
            "competitors.watch_daily",
            "workspace",
            "Competitor change checks",
            &[Night, TwiceAWeek, Week, TwoWeeks],
            json!({"every":"night","weekday":1,"time":"07:00"}),
        ),
    ];
    for (p, name, _) in PLATFORMS {
        let mut d = builtin(
            &format!("competitors.ads_{p}"),
            "workspace",
            &format!("{name} ads check"),
            &[Week, TwoWeeks, Month],
            json!({"every":"week","weekday":1,"time":"09:00"}),
        );
        d.starts_on = true;
        v.push(d);
    }
    v.push(builtin(
        "competitors.people_posts",
        "workspace",
        "Competitor people's LinkedIn posts",
        &[Week, TwoWeeks, Month],
        json!({"every":"week","weekday":1,"time":"09:30"}),
    ));
    v.push(builtin(
        "social.trending",
        "social",
        "Trending posts (LinkedIn and X)",
        &[Night, TwiceAWeek, Week],
        json!({"every":"night","time":"07:00"}),
    ));
    let mut rule = builtin(
        "search.triggered",
        "search",
        "Re-read a competitor when it moves above you",
        &[],
        json!({"every":"week","time":"00:00"}),
    );
    rule.kind = Kind::Rule;
    rule.dflt_max = Some(5);
    v.push(rule);
    v
}

/// What people can add (Node `ADDABLE`): type, agent, title, desc, choices, default timing, form fields.
pub struct Addable {
    pub kind: &'static str,
    pub agent: &'static str,
    pub title: &'static str,
    pub desc: &'static str,
    pub every: &'static [Every],
    pub dflt: fn() -> Value,
    pub fields: &'static [&'static str],
}

pub const ADDABLE: &[Addable] = &[
    Addable {
        kind: "search.watch_competitor",
        agent: "search",
        title: "Watch a competitor",
        desc: "Re-read one competitor more often than the monthly refresh: its Google keywords and LinkedIn posts",
        every: &[Week, TwoWeeks, Month],
        dflt: || json!({"every":"week","weekday":1,"time":"10:00"}),
        fields: &["domain", "market"],
    },
    Addable {
        kind: "search.rank_market",
        agent: "search",
        title: "Rank check for another market",
        desc: "Your plan's keywords, or a list you choose, checked in another country's Google",
        every: &[Week, TwoWeeks, Month],
        dflt: || json!({"every":"week","weekday":1,"time":"11:30"}),
        fields: &["market", "keywords"],
    },
    Addable {
        kind: "search.ai_questions",
        agent: "search",
        title: "AI answers check for chosen questions",
        desc: "Ask ChatGPT, Gemini and Google's AI Overview your questions and see who gets named",
        every: &[Week, TwoWeeks, Month],
        dflt: || json!({"every":"week","weekday":1,"time":"12:30"}),
        fields: &["questions"],
    },
    Addable {
        kind: "social.linkedin_read",
        agent: "social",
        title: "Competitors' LinkedIn read",
        desc: "Re-read every competitor's LinkedIn page on its own timing",
        every: &[Week, TwoWeeks, Month],
        dflt: || json!({"every":"week","weekday":1,"time":"09:30"}),
        fields: &[],
    },
    Addable {
        kind: "workspace.cmo_email",
        agent: "workspace",
        title: "CMO review by email",
        desc: "Ask CMO writes this month's review on your AI and emails it",
        every: &[Week, TwoWeeks, Month],
        dflt: || json!({"every":"month","weekday":1,"nth":1,"time":"09:00"}),
        fields: &["recipients"],
    },
];

fn addable(kind: &str) -> Option<&'static Addable> {
    ADDABLE.iter().find(|a| a.kind == kind)
}

fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

fn s(v: &Value) -> String {
    match v {
        Value::Null => "undefined".into(),
        v => js_string(v),
    }
}

/// The title an added schedule gets from its params (Node: `make(p).title`).
fn added_title(kind: &str, p: &Value) -> String {
    match kind {
        "search.watch_competitor" => format!("Watch {}", s(&p["domain"])),
        "search.rank_market" => format!("Rank check · {}", s(&p["market"])),
        "search.ai_questions" => format!(
            "AI answers · {}",
            plural(clean(&p["questions"], 25).len(), "question")
        ),
        "social.linkedin_read" => "Competitors' LinkedIn read".into(),
        _ => "CMO review by email".into(),
    }
}

/// Built-ins plus what this company added.
pub async fn defs_for(db: &PgPool, company: &str) -> Result<Vec<Def>, sqlx::Error> {
    let added: Vec<(String, String, Value, Option<String>)> = sqlx::query_as(
        "select key, type, params, title from schedules where company_id = $1 and type is not null order by updated_at",
    )
    .bind(company)
    .fetch_all(db)
    .await?;
    let mut out = registry();
    for (key, kind, params, title) in added {
        let Some(a) = addable(&kind) else { continue };
        out.push(Def {
            key,
            agent: a.agent,
            title: title.unwrap_or_else(|| added_title(&kind, &params)),
            kind: Kind::Timed,
            every: a.every.to_vec(),
            dflt: (a.dflt)(),
            dflt_max: None,
            starts_on: false,
            added: Some((kind, params)),
        });
    }
    Ok(out)
}

/// Node's `hostOf` (search/tracking.ts): the host without "www.", lower case; "" when it isn't an address.
pub fn host_of(u: &str) -> String {
    let full = if u.starts_with("http://") || u.starts_with("https://") {
        u.to_owned()
    } else {
        format!("https://{u}")
    };
    url::Url::parse(&full)
        .ok()
        .and_then(|x| x.host_str().map(str::to_lowercase))
        .map(|h| h.strip_prefix("www.").map_or(h.clone(), str::to_owned))
        .unwrap_or_default()
}

fn on_competitors(doc: &Value) -> impl Iterator<Item = &Value> {
    list(doc, "competitors")
        .iter()
        .filter(|c| c.get("domain").is_some_and(truthy) && c.get("on") != Some(&Value::Bool(false)))
}
fn sites_of(doc: &Value) -> usize {
    1 + on_competitors(doc).count()
}
fn sites_line(doc: &Value) -> String {
    match sites_of(doc) - 1 {
        0 => "Your site (no competitors yet)".into(),
        k => format!("Your site and {}", plural(k, "competitor")),
    }
}
fn market_of(doc: &Value) -> String {
    crate::competitors::search_research::competitor_market(doc)
        .unwrap_or_else(|_| "a country you pick".into())
}
fn has_site(doc: &Value) -> bool {
    doc.pointer("/context/site").is_some_and(truthy)
}

/// (ok, why, covers), as each schedule's `applies`.
fn applies(d: &Def, doc: &Value, email_ready: bool) -> (bool, Option<String>, String) {
    let site_why = Some("Starts once your website is read".to_owned());
    let comp_why = Some("Starts when you add a competitor".to_owned());
    let k = sites_of(doc) - 1;
    if let Some((kind, p)) = &d.added {
        return match kind.as_str() {
            "search.watch_competitor" => (
                truthy(&p["domain"]),
                None,
                format!(
                    "{} · {} · Google and LinkedIn",
                    s(&p["domain"]),
                    s(&p["market"])
                ),
            ),
            "search.rank_market" => {
                let n = match clean(&p["keywords"], 25).len() {
                    0 => live_pages(doc),
                    n => n,
                };
                (
                    n > 0,
                    Some("Starts when your plan has pages".into()),
                    format!("{} · {}", plural(n, "keyword"), s(&p["market"])),
                )
            }
            "search.ai_questions" => {
                let n = clean(&p["questions"], 25).len();
                let covers = if n > 0 {
                    format!(
                        "{} · ChatGPT, Gemini and Google's AI Overview",
                        plural(n, "question")
                    )
                } else {
                    "No questions yet".into()
                };
                (n > 0, Some("Add at least one question".into()), covers)
            }
            "social.linkedin_read" => (
                has_site(doc),
                site_why,
                format!("{} · LinkedIn pages", sites_line(doc)),
            ),
            _ => {
                let to = clean(&p["recipients"], 20);
                let why = if email_ready {
                    "Add who it goes to"
                } else {
                    "Email isn't set up yet · set it up in the server settings"
                };
                (
                    email_ready && !to.is_empty(),
                    Some(why.into()),
                    format!("To {}", to.join(", ")),
                )
            }
        };
    }
    match d.key.as_str() {
        "search.competitor_refresh" => (
            has_site(doc),
            site_why,
            [
                sites_line(doc),
                format!("Google in {}", market_of(doc)),
                "their LinkedIn pages".into(),
                "competitors' site structure".into(),
            ]
            .join(" · "),
        ),
        "search.new_fill" => (
            has_site(doc),
            site_why,
            "Only competitors or markets added since the last read".into(),
        ),
        "search.rank_check" => {
            let n = live_pages(doc);
            (
                n > 0,
                Some("Starts when your plan has pages".into()),
                if n > 0 {
                    format!("{} from your plan", plural(n, "keyword"))
                } else {
                    "No keywords in your plan yet".into()
                },
            )
        }
        "search.page_check" => {
            let n = crate::search::page_check::published(doc).len();
            (
                n > 0,
                Some("Starts when a page is published".into()),
                if n > 0 {
                    plural(n, "published page")
                } else {
                    String::new()
                },
            )
        }
        "search.ai_check" => {
            let n = list(doc, "prompts")
                .iter()
                .filter(|p| {
                    p.get("text")
                        .and_then(Value::as_str)
                        .is_some_and(|t| !t.trim().is_empty())
                })
                .count();
            let covers = if n > 0 {
                format!(
                    "{} · ChatGPT, Gemini and Google's AI Overview",
                    plural(n, "question")
                )
            } else {
                "No questions yet".into()
            };
            (n > 0, Some("Starts when you add questions".into()), covers)
        }
        "workspace.site_reread" => {
            let covers = match doc.pointer("/context/site").filter(|v| truthy(v)) {
                Some(site) => {
                    let t = js_string(site);
                    let t = t
                        .strip_prefix("https://")
                        .or_else(|| t.strip_prefix("http://"))
                        .unwrap_or(&t);
                    format!("{} · changed pages only", t.strip_suffix('/').unwrap_or(t))
                }
                None => "No website yet".into(),
            };
            (has_site(doc), site_why, covers)
        }
        "competitors.watch_daily" => (
            k > 0,
            comp_why,
            "Competitors you watch · home page, pricing, new pages".into(),
        ),
        "competitors.people_posts" => (
            k > 0,
            comp_why,
            "People you switched on at your competitors · their new LinkedIn posts".into(),
        ),
        "social.trending" => (
            true,
            None,
            "Your Viral posts topics · LinkedIn and X · then Comment today".into(),
        ),
        "search.triggered" => (
            true,
            None,
            "After the rank check · once a week per competitor".into(),
        ),
        key => {
            let p = key.strip_prefix("competitors.ads_").unwrap_or("");
            let name = PLATFORMS.iter().find(|x| x.0 == p).map_or("", |x| x.1);
            let extra = if p == "tiktok" {
                " · TikTok's library shows ads seen in Europe"
            } else {
                ""
            };
            (
                k > 0,
                comp_why,
                format!(
                    "Competitors with {name} ads switched on in What to track · new and stopped ads{extra}"
                ),
            )
        }
    }
}

fn credit_usd() -> f64 {
    std::env::var("CREDIT_USD")
        .ok()
        .and_then(|v| v.trim().parse().ok())
        .filter(|v: &f64| *v > 0.)
        .unwrap_or(0.01)
}

/// Node's `estimateFor`: units × (what it really cost over 90 days, else the list's estimate).
async fn estimate_for(db: &PgPool, action: &str, units: usize) -> Result<(f64, f64), sqlx::Error> {
    let _ = gtm_engine::ledger::ensure_prices(db).await;
    let est: f64 = sqlx::query_scalar::<_, Option<f64>>(
        "select est_usd::float8 from price_list where action_key = $1",
    )
    .bind(action)
    .fetch_optional(db)
    .await?
    .flatten()
    .unwrap_or(0.);
    let measured: f64 = sqlx::query_scalar::<_, Option<f64>>(
        "select (sum(usd_cost) / nullif(sum(units), 0))::float8 from ledger where action_key = $1 and status = 'settled' and usd_cost > 0 and at > now() - interval '90 days'",
    )
    .bind(action)
    .fetch_one(db)
    .await?
    .unwrap_or(0.);
    let usd = units as f64 * if measured > 0. { measured } else { est };
    let credits = if usd > 0. {
        (usd / credit_usd() * 1e4 + 0.5).floor() / 1e4
    } else {
        0.
    };
    Ok((usd, credits))
}

fn sum(parts: &[(f64, f64)]) -> (f64, f64) {
    parts.iter().fold((0., 0.), |a, b| (a.0 + b.0, a.1 + b.1))
}

/// The keywords the weekly rank check reads (Node `planFor(...).keywords`): the plan's, then tracked ones; at most 100.
fn plan_keywords(doc: &Value) -> usize {
    if host_of(
        doc.pointer("/context/site")
            .and_then(Value::as_str)
            .unwrap_or(""),
    )
    .is_empty()
    {
        return 0;
    }
    let mut seen = std::collections::HashSet::new();
    let pages = list(doc, "pages").iter().filter(|p| {
        p.get("keyword").is_some_and(truthy)
            && !matches!(
                p.get("state").and_then(Value::as_str),
                Some("proposed" | "stopped")
            )
    });
    let tracked = list(doc, "trackedKeywords").iter();
    pages
        .map(|p| js_string(&p["keyword"]))
        .chain(tracked.map(|t| {
            if t["keyword"].is_null() {
                String::new()
            } else {
                js_string(&t["keyword"])
            }
        }))
        .filter(|k| {
            let k = k.trim();
            !k.is_empty() && seen.insert(k.to_lowercase())
        })
        .count()
}
fn plan_prompts(doc: &Value) -> usize {
    if host_of(
        doc.pointer("/context/site")
            .and_then(Value::as_str)
            .unwrap_or(""),
    )
    .is_empty()
    {
        return 0;
    }
    list(doc, "prompts")
        .iter()
        .filter(|p| {
            p.get("id").is_some_and(truthy)
                && p.get("text")
                    .and_then(Value::as_str)
                    .is_some_and(|t| !t.trim().is_empty())
        })
        .count()
}

/// What a weekly paid check reads (keywords for the rank check, questions for AI answers): how many, from the plan.
pub fn units_for(doc: &Value, key: &str) -> usize {
    match key {
        "search.rank_check" => plan_keywords(doc),
        "search.ai_check" => plan_prompts(doc),
        _ => 0,
    }
}
/// The price list key a weekly paid check is charged under.
pub fn action_key_of(key: &str) -> Option<&'static str> {
    match key {
        "search.rank_check" => Some("search.rank_check"),
        "search.ai_check" => Some("search.ai_visibility"),
        _ => None,
    }
}
/// One run of a weekly paid check in dollars, as its schedule card shows it (what it really cost over 90 days, else
/// the price list's estimate, times what it reads).
pub async fn run_usd(db: &PgPool, company: &str, key: &str) -> f64 {
    let Some(action) = action_key_of(key) else {
        return 0.;
    };
    let doc = search_doc(db, company).await;
    estimate_for(db, action, units_for(&doc, key))
        .await
        .map_or(0., |e| e.0)
}
/// More keywords (questions) than the company said yes to: how many are checked now, how many there are, and what
/// checking all of them costs. `upTo`: what a yes covers, a quarter more, so one more keyword doesn't ask again.
async fn ask_for_all(
    db: &PgPool,
    company: &str,
    key: &str,
    doc: &Value,
    cap: Option<f64>,
) -> Result<Option<Value>, sqlx::Error> {
    let Some(action) = action_key_of(key) else {
        return Ok(None);
    };
    let all = units_for(doc, key);
    let now = weekly::covered(db, company, key == "search.rank_check", all).await?;
    if now >= all {
        return Ok(None);
    }
    let up_to = weekly_most(all);
    let run = estimate_for(db, action, all).await?;
    let most = estimate_for(db, action, up_to).await?;
    // Every Monday: 52 runs a year. A monthly limit too low for all of them goes up with the yes, and says so.
    let month = (most.0 * 52. / 12.).ceil().max(1.);
    Ok(Some(json!({
        "now": now, "all": all, "upTo": up_to, "credits": run.1, "usd": run.0,
        "capUsd": cap.filter(|c| *c < month).map(|_| month),
    })))
}
/// What a yes to `all` covers.
pub fn weekly_most(all: usize) -> usize {
    (all * 5).div_ceil(4)
}

fn on_hosts(doc: &Value) -> std::collections::HashSet<String> {
    on_competitors(doc)
        .map(|c| host_of(&js_string(&c["domain"])))
        .collect()
}

async fn estimate(
    db: &PgPool,
    company: &str,
    d: &Def,
    doc: &Value,
) -> Result<(f64, f64), sqlx::Error> {
    let sites = sites_of(doc);
    if let Some((kind, p)) = &d.added {
        return estimate_added(db, kind, p, doc).await;
    }
    Ok(match d.key.as_str() {
        "search.competitor_refresh" => sum(&[
            estimate_for(db, "search.competitor_research", sites).await?,
            estimate_for(db, "social.competitor_research", sites).await?,
            estimate_for(db, "search.competitor_structure", sites - 1).await?,
        ]),
        "search.new_fill" => {
            let site = host_of(
                doc.pointer("/context/site")
                    .and_then(Value::as_str)
                    .unwrap_or(""),
            );
            if site.is_empty() {
                return Ok((0., 0.));
            }
            let mut domains = vec![site];
            domains.extend(on_competitors(doc).map(|c| host_of(&js_string(&c["domain"]))));
            let now = chrono::Utc::now();
            let this = now.format("%Y-%m").to_string();
            let prev = (now.date_naive().with_day(1).expect("first") - chrono::Duration::days(1))
                .format("%Y-%m")
                .to_string();
            let per = vec![this, prev];
            let have: Vec<String> = sqlx::query_scalar("select market || '|' || domain from competitor_snapshots where company_id = $1 and period = any($2::text[])")
                .bind(company).bind(&per).fetch_all(db).await?;
            let li: Vec<String> = sqlx::query_scalar("select domain from linkedin_snapshots where company_id = $1 and period = any($2::text[])")
                .bind(company).bind(&per).fetch_all(db).await?;
            let m = market_of(doc);
            let pairs = domains
                .iter()
                .filter(|d| !have.contains(&format!("{m}|{d}")))
                .count();
            let pages = domains.iter().filter(|d| !li.contains(d)).count();
            sum(&[
                estimate_for(db, "search.competitor_research", pairs).await?,
                estimate_for(db, "social.competitor_research", pages).await?,
            ])
        }
        "search.rank_check" => {
            let n = weekly::covered(db, company, true, plan_keywords(doc)).await?;
            estimate_for(db, "search.rank_check", n).await?
        }
        "search.ai_check" => {
            let n = weekly::covered(db, company, false, plan_prompts(doc)).await?;
            estimate_for(db, "search.ai_visibility", n).await?
        }
        "workspace.site_reread" => estimate_for(db, "brain.reread", 1).await?,
        "competitors.watch_daily" => {
            let on = on_hosts(doc);
            let rows: Vec<String> = sqlx::query_scalar(
                "select domain from competitor_watch where company_id = $1 and alerts",
            )
            .bind(company)
            .fetch_all(db)
            .await?;
            estimate_for(
                db,
                "competitors.watch_daily",
                rows.iter().filter(|d| on.contains(*d)).count(),
            )
            .await?
        }
        "competitors.people_posts" => {
            let on = on_hosts(doc);
            let rows: Vec<(String, Option<Value>)> = sqlx::query_as("select domain, people from competitor_watch where company_id = $1 and track_people")
                .bind(company).fetch_all(db).await?;
            let n: usize = rows
                .iter()
                .filter(|r| on.contains(&r.0))
                .map(|r| {
                    r.1.as_ref()
                        .and_then(Value::as_array)
                        .map_or(0, |a| a.iter().filter(|p| truthy(&p["on"])).count())
                })
                .sum();
            estimate_for(db, "competitors.people_posts", n).await?
        }
        "social.trending" => {
            let g: Option<Value> = sqlx::query_scalar(
                "select doc from company_state where company_id = $1 and key = 'gtm'",
            )
            .bind(company)
            .fetch_optional(db)
            .await
            .ok()
            .flatten();
            let g = g.unwrap_or(Value::Null);
            let topics = g
                .pointer("/social/topics")
                .and_then(Value::as_array)
                .filter(|a| !a.is_empty())
                .or_else(|| g.pointer("/social/voice/pillars").and_then(Value::as_array));
            let mut seen = std::collections::HashSet::new();
            let n = topics.map_or(0, |t| {
                t.iter()
                    .map(|x| {
                        if x.is_null() {
                            String::new()
                        } else {
                            js_string(x).trim().to_owned()
                        }
                    })
                    .filter(|x| !x.is_empty() && seen.insert(x.clone()))
                    .take(10)
                    .count()
            });
            estimate_for(db, "social.viral_search", n.max(1)).await?
        }
        "search.triggered" => estimate_for(db, "search.competitor_research", 1).await?,
        key => {
            let p = key.strip_prefix("competitors.ads_").unwrap_or("");
            let Some((_, _, col)) = PLATFORMS.iter().find(|x| x.0 == p) else {
                return Ok((0., 0.));
            };
            let on = on_hosts(doc);
            let rows: Vec<String> = sqlx::query_scalar(&format!(
                "select domain from competitor_watch where company_id = $1 and {col}"
            ))
            .bind(company)
            .fetch_all(db)
            .await?;
            estimate_for(db, key, rows.iter().filter(|d| on.contains(*d)).count()).await?
        }
    })
}

/// What the paid competitor checks that are switched on cost a month, in dollars: (now, with one more competitor).
/// Rounded up to a cent. An ads check counts the new one only where it already reads others (that's when it's added).
pub async fn competitor_month(db: &PgPool, company: &str) -> Result<(f64, f64), sqlx::Error> {
    let tz = tz_of(db, company).await;
    let doc = search_doc(db, company).await;
    let mut more = doc.clone();
    if more.is_object() {
        if !more["competitors"].is_array() {
            more["competitors"] = json!([]);
        }
        if let Some(a) = more["competitors"].as_array_mut() {
            a.push(json!({ "domain": "one-more.example", "on": true }));
        }
    }
    let rows: Vec<(String, bool, Option<Value>)> =
        sqlx::query_as("select key, enabled, cadence from schedules where company_id = $1")
            .bind(company)
            .fetch_all(db)
            .await?;
    let (mut now, mut next) = (0., 0.);
    for d in defs_for(db, company).await? {
        let by_list = d.key == "search.competitor_refresh"
            || d.added
                .as_ref()
                .is_some_and(|a| a.0 == "social.linkedin_read");
        let by_watch = d.key == "competitors.watch_daily";
        let by_ads = d.key.starts_with("competitors.ads_");
        if !(by_list || by_watch || by_ads) {
            continue;
        }
        let row = rows.iter().find(|r| r.0 == d.key);
        if !row.map_or(d.starts_on, |r| r.1) {
            continue;
        }
        let saved = row.and_then(|r| r.2.as_ref()).filter(|c| c.is_object());
        let runs = match cadence_of(&d.dflt, saved, &tz).every {
            Night => 30.,
            TwiceAWeek => 8.7,
            Week => 4.33,
            TwoWeeks => 2.17,
            Month => 1.,
            ThreeMonths => 1. / 3.,
        };
        let a = estimate(db, company, &d, &doc).await?.0;
        let b = if by_list {
            estimate(db, company, &d, &more).await?.0
        } else if by_watch || a > 0. {
            a + estimate_for(db, &d.key, 1).await?.0
        } else {
            a
        };
        now += a * runs;
        next += b * runs;
    }
    let cents = |x: f64| (x * 100. - 1e-6).ceil().max(0.) / 100.;
    Ok((cents(now), cents(next)))
}

async fn estimate_added(
    db: &PgPool,
    kind: &str,
    p: &Value,
    doc: &Value,
) -> Result<(f64, f64), sqlx::Error> {
    Ok(match kind {
        "search.watch_competitor" => sum(&[
            estimate_for(db, "search.competitor_research", 1).await?,
            estimate_for(db, "social.competitor_research", 1).await?,
        ]),
        "search.rank_market" => {
            let n = match clean(&p["keywords"], 25).len() {
                0 => plan_keywords(doc),
                n => n,
            };
            estimate_for(db, "search.rank_check", n).await?
        }
        "search.ai_questions" => {
            estimate_for(db, "search.ai_visibility", clean(&p["questions"], 25).len()).await?
        }
        "social.linkedin_read" => {
            estimate_for(db, "social.competitor_research", sites_of(doc)).await?
        }
        _ => (0., 0.),
    })
}

/// The credits a schedule not added yet would cost (the add form shows it before saving).
pub async fn estimate_new(db: &PgPool, company: &str, kind: &str, params: &Value) -> f64 {
    if addable(kind).is_none() {
        return 0.;
    }
    let doc = search_doc(db, company).await;
    estimate_added(db, kind, params, &doc)
        .await
        .map_or(0., |e| e.1)
}

pub async fn search_doc(db: &PgPool, company: &str) -> Value {
    sqlx::query_scalar::<_, Value>(
        "select doc from company_state where company_id = $1 and key = 'search'",
    )
    .bind(company)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .unwrap_or(Value::Null)
}

/// The company's zone name if it's a real one, else New York.
pub async fn tz_of(db: &PgPool, company: &str) -> String {
    let tz: Option<String> =
        sqlx::query_scalar::<_, Option<String>>("select tz from workspaces where id::text = $1")
            .bind(company)
            .fetch_optional(db)
            .await
            .ok()
            .flatten()
            .flatten();
    valid_tz(tz.as_deref())
}
/// The zone one of the agents' schedules runs in: its own when it's saved already, else the company's.
pub async fn schedule_tz(db: &PgPool, company: &str, id: &str) -> String {
    let own: Option<String> = sqlx::query_scalar(
        "select tz from agent_schedules where company_id::text = $1 and id = $2",
    )
    .bind(company)
    .bind(id)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    match own {
        Some(tz) => tz,
        None => tz_of(db, company).await,
    }
}
pub fn valid_tz(tz: Option<&str>) -> String {
    tz.filter(|t| !t.is_empty() && TimeZone::get(t).is_ok())
        .unwrap_or(DEFAULT_TZ)
        .to_owned()
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
fn iso(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|t| t.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string())
        .unwrap_or_default()
}
fn at(ms: i64) -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::from_timestamp_millis(ms).unwrap_or_default()
}

/// The company's row for a schedule, made the first time (off, except competitor ad checks).
async fn ensure(db: &PgPool, company: &str, d: &Def, tz: &str) -> Result<Value, sqlx::Error> {
    let read = || async {
        sqlx::query_scalar::<_, Value>(&format!(
            "select jsonb_build_object('enabled', enabled, 'cadence', cadence, 'max_per_month', max_per_month, 'locked', locked, 'skip_next', skip_next,
                'next_at', (extract(epoch from next_at) * 1000)::bigint, 'last_at', (extract(epoch from last_at) * 1000)::bigint,
                'last_at_iso', to_char(last_at at time zone 'utc', {ISO}), 'last_status', last_status, 'last_note', last_note, 'attempts', attempts, 'type', type, 'cap_usd', cap_usd::float8)
               from schedules where company_id = $1 and key = $2"
        ))
        .bind(company)
        .bind(&d.key)
        .fetch_optional(db)
        .await
    };
    if let Some(r) = read().await? {
        return Ok(r);
    }
    let next = (d.kind == Kind::Timed)
        .then(|| at(next_at(&cadence_of(&d.dflt, None, tz), now_ms(), None)));
    sqlx::query("insert into schedules (company_id, key, next_at, max_per_month, enabled) values ($1, $2, $3, $4, $5) on conflict do nothing")
        .bind(company)
        .bind(&d.key)
        .bind(next)
        .bind(d.dflt_max.map(|m| m as i32))
        .bind(d.starts_on)
        .execute(db)
        .await?;
    Ok(read().await?.unwrap_or_default())
}

fn saved_cadence(r: &Value) -> Option<&Value> {
    r.get("cadence").filter(|c| c.is_object())
}

/// Every schedule's card (Activity › Schedules, and the "coming up" list).
pub async fn cards(
    db: &PgPool,
    company: &str,
    email_ready: bool,
) -> Result<Vec<Value>, sqlx::Error> {
    let tz = tz_of(db, company).await;
    let doc = search_doc(db, company).await;
    let mut out = vec![];
    let used: i64 = sqlx::query_scalar(
        "select count(*) from ledger where company_id::text = $1 and why = 'triggered' and status = 'settled' and at >= date_trunc('month', now())",
    )
    .bind(company)
    .fetch_one(db)
    .await?;
    for d in defs_for(db, company).await? {
        let r = ensure(db, company, &d, &tz).await?;
        let cad = cadence_of(&d.dflt, saved_cadence(&r), &tz);
        let (ok, why, covers) = applies(&d, &doc, email_ready);
        let (usd, credits) = estimate(db, company, &d, &doc).await.unwrap_or((0., 0.));
        let next = r["next_at"].as_i64();
        let mut next3 = vec![];
        if let (Kind::Timed, Some(mut t)) = (d.kind, next) {
            next3.push(iso(t));
            for _ in 0..2 {
                t = next_at(&cad, t, Some(t));
                next3.push(iso(t));
            }
        }
        let max = r["max_per_month"].as_i64().or(d.dflt_max);
        let mut card = json!({
            "key": d.key, "agent": d.agent, "title": d.title, "kind": if d.kind == Kind::Timed { "timed" } else { "rule" },
            "enabled": r["enabled"], "locked": r["locked"], "applies": ok,
        });
        if let Some(w) = why {
            card["why"] = json!(w);
        }
        let desc = if d.kind == Kind::Rule {
            format!(
                "Automatic · once a week per competitor · up to {} a month",
                max.map_or("undefined".into(), |m| m.to_string())
            )
        } else {
            describe(&cad)
        };
        let o = card.as_object_mut().expect("object");
        let more = ask_for_all(db, company, &d.key, &doc, r["cap_usd"].as_f64()).await?;
        let covers = match &more {
            Some(m) => format!(
                "{} of {} checked until you say yes to all · {covers}",
                m["now"], m["all"]
            ),
            None => covers,
        };
        let covers = match crate::market::guessed(&doc)
            .filter(|_| action_key_of(&d.key).is_some() && r["enabled"] != true)
        {
            Some(c) => format!("{covers} · {}", crate::market::guess_line(&c)),
            None => covers,
        };
        o.insert("covers".into(), json!(covers));
        if let Some(m) = more {
            o.insert("more".into(), m);
        }
        o.insert("cadence".into(), json!(cad));
        o.insert("describe".into(), json!(desc));
        o.insert("every".into(), json!(d.every));
        o.insert("nextAt".into(), json!(next.map(iso)));
        o.insert("next3".into(), json!(next3));
        o.insert("credits".into(), json!(credits));
        o.insert("usd".into(), json!(usd));
        o.insert("maxPerMonth".into(), json!(max));
        o.insert("capUsd".into(), r["cap_usd"].clone());
        if d.kind == Kind::Rule {
            o.insert("usedThisMonth".into(), json!(used));
        }
        o.insert("skipNext".into(), r["skip_next"].clone());
        o.insert(
            "last".into(),
            json!({ "at": r["last_at_iso"], "status": r["last_status"], "note": r["last_note"] }),
        );
        o.insert("added".into(), json!(d.added.is_some()));
        out.push(card);
    }
    Ok(out)
}

fn good_time(t: &str) -> bool {
    let b = t.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && matches!(
            (b[0], b[1]),
            (b'0' | b'1', b'0'..=b'9') | (b'2', b'0'..=b'3')
        )
        && matches!(b[3], b'0'..=b'5')
        && b[4].is_ascii_digit()
}

fn stored(c: &Value) -> Value {
    let mut o = serde_json::Map::new();
    for k in ["every", "weekday", "nth", "time"] {
        if let Some(v) = c.get(k).filter(|v| !v.is_null()) {
            o.insert(k.into(), v.clone());
        }
    }
    Value::Object(o)
}

/// A change to one schedule (Node `update`); a locked one changes only by an owner or admin. Returns the new next time.
pub async fn update(
    db: &PgPool,
    company: &str,
    key: &str,
    b: &Value,
    by: &str,
    staff: bool,
) -> Result<Option<String>, Error> {
    let defs = defs_for(db, company).await?;
    let Some(d) = defs.into_iter().find(|d| d.key == key) else {
        return say("Unknown schedule");
    };
    if let Some(tz) = b.get("tz").filter(|v| truthy(v)) {
        sqlx::query("update workspaces set tz = $2 where id::text = $1")
            .bind(company)
            .bind(valid_tz(tz.as_str()))
            .execute(db)
            .await?;
    }
    let tz = tz_of(db, company).await;
    let r = ensure(db, company, &d, &tz).await?;
    if r["locked"] == true && !staff {
        return say("Locked by an owner or admin");
    }
    let patch = b.get("cadence").filter(|v| truthy(v));
    let cadence: Option<Value> = match patch {
        Some(p) => {
            let mut c = serde_json::to_value(cadence_of(&d.dflt, saved_cadence(&r), &tz))
                .unwrap_or_default();
            if let (Some(o), Some(p)) = (c.as_object_mut(), p.as_object()) {
                for (k, v) in p {
                    o.insert(k.clone(), v.clone());
                }
            }
            Some(c)
        }
        None => saved_cadence(&r).cloned(),
    };
    if let Some(c) = &cadence {
        let every: Option<Every> = serde_json::from_value(c["every"].clone()).ok();
        if d.kind == Kind::Timed && !every.is_some_and(|e| d.every.contains(&e)) {
            return say("Not a choice for this schedule");
        }
        if !c["time"].as_str().is_some_and(good_time) {
            return say("Pick a time like 10:30");
        }
    }
    let next = if d.kind == Kind::Timed {
        let mut c = cadence.clone().unwrap_or_else(|| d.dflt.clone());
        c["tz"] = json!(tz);
        let cad: Cadence = serde_json::from_value(c)
            .map_err(|_| Error::Say("Not a choice for this schedule".into()))?;
        Some(next_at(&cad, now_ms(), r["last_at"].as_i64()))
    } else {
        None
    };
    let max = b.get("maxPerMonth");
    sqlx::query(
        "update schedules set enabled = coalesce($3, enabled), cadence = coalesce($4::jsonb, cadence), max_per_month = case when $5::boolean then $6 else max_per_month end,
             skip_next = coalesce($7, skip_next), locked = case when $8::boolean then $9 else locked end, next_at = $10, updated_by = $11, updated_at = now(),
             cap_usd = case when $12::boolean then $13::numeric else cap_usd end
           where company_id = $1 and key = $2",
    )
    .bind(company)
    .bind(key)
    .bind(b.get("enabled").and_then(Value::as_bool))
    .bind(patch.and(cadence.as_ref()).map(stored))
    .bind(max.is_some())
    .bind(max.and_then(Value::as_f64).map(|m| m as i32))
    .bind(b.get("skipNext").and_then(Value::as_bool))
    .bind(staff && b.get("locked").is_some())
    .bind(b.get("locked").and_then(Value::as_bool).unwrap_or(false))
    .bind(next.map(at))
    .bind(by)
    .bind(b.get("capUsd").is_some())
    .bind(b.get("capUsd").and_then(Value::as_f64).filter(|c| *c > 0.))
    .execute(db)
    .await?;
    // A yes to the price of all their keywords (questions): the number shown with it. Turning a check on is a yes to
    // the price on its card, which was for all of them.
    if action_key_of(key).is_some() {
        let on = b["enabled"] == true && r["enabled"] != true;
        if on {
            // Its card named the country we guessed: a yes to it.
            crate::market::chosen(db, company).await?;
        }
        let yes = b["checkAll"]
            .as_u64()
            .map(|n| n as usize)
            .or_else(|| on.then_some(0));
        if let Some(n) = yes {
            let ranks = key == "search.rank_check";
            let least = if ranks {
                weekly::AGREED_KEYWORDS
            } else {
                weekly::AGREED_PROMPTS
            };
            let all = if on {
                units_for(&search_doc(db, company).await, key)
            } else {
                0
            };
            sqlx::query("update schedules set params = coalesce(params, '{}'::jsonb) || jsonb_build_object('agreed', $3::int8) where company_id = $1 and key = $2")
                .bind(company)
                .bind(key)
                .bind(n.max(all).max(least).min(1_000_000) as i64)
                .execute(db)
                .await?;
        }
    }
    Ok(next.map(iso))
}

fn good_email(e: &str) -> bool {
    let Some((a, b)) = e.split_once('@') else {
        return false;
    };
    let ok = |s: &str| !s.is_empty() && !s.contains('@') && !s.chars().any(char::is_whitespace);
    ok(a)
        && b.split_once('.').is_some_and(|_| {
            ok(b)
                && b.rsplit_once('.')
                    .is_some_and(|(x, y)| !x.is_empty() && !y.is_empty())
                && !b.starts_with('.')
        })
}

/// Add a schedule; returns its key (`<type>#<id>`).
pub async fn add(
    db: &PgPool,
    company: &str,
    kind: &str,
    params: &Value,
    cadence: Option<&Value>,
    by: &str,
) -> Result<String, Error> {
    let Some(a) = addable(kind) else {
        return say("Not a schedule you can add");
    };
    let mut p = serde_json::Map::new();
    if a.fields.contains(&"domain") {
        let d = host_of(&if params["domain"].is_null() {
            String::new()
        } else {
            js_string(&params["domain"])
        });
        if d.is_empty() {
            return say("Pick a competitor");
        }
        p.insert("domain".into(), json!(d));
    }
    if a.fields.contains(&"market") {
        let m = if params["market"].is_null() {
            String::new()
        } else {
            js_string(&params["market"])
        };
        if crate::market::country(&m).is_none() {
            return say("Pick a market");
        }
        p.insert("market".into(), json!(m));
    }
    if a.fields.contains(&"keywords") {
        p.insert("keywords".into(), json!(clean(&params["keywords"], 100)));
    }
    if a.fields.contains(&"questions") {
        let q = clean(&params["questions"], 25);
        if q.is_empty() {
            return say("Add at least one question");
        }
        p.insert("questions".into(), json!(q));
    }
    if a.fields.contains(&"recipients") {
        let r: Vec<String> = clean(&params["recipients"], 20)
            .into_iter()
            .filter(|x| good_email(x))
            .collect();
        if r.is_empty() {
            return say("Add who it goes to");
        }
        p.insert("recipients".into(), json!(r));
    }
    let p = Value::Object(p);
    let mut cad = (a.dflt)();
    if let (Some(o), Some(Value::Object(c))) = (cad.as_object_mut(), cadence) {
        for (k, v) in c {
            o.insert(k.clone(), v.clone());
        }
    }
    let every: Option<Every> = serde_json::from_value(cad["every"].clone()).ok();
    if !every.is_some_and(|e| a.every.contains(&e)) {
        return say("Not a choice for this schedule");
    }
    if !cad["time"].as_str().is_some_and(good_time) {
        return say("Pick a time like 10:30");
    }
    let tz = tz_of(db, company).await;
    let mut full = cad.clone();
    full["tz"] = json!(tz);
    let c: Cadence = serde_json::from_value(full)
        .map_err(|_| Error::Say("Not a choice for this schedule".into()))?;
    let mut raw = [0u8; 8];
    getrandom::fill(&mut raw).expect("random bytes");
    let id: String = raw
        .iter()
        .map(|b| char::from_digit(u32::from(*b % 36), 36).unwrap_or('0'))
        .collect();
    let key = format!("{kind}#{id}");
    sqlx::query(
        "insert into schedules (company_id, key, type, params, title, cadence, next_at, added_by, updated_by, enabled) values ($1,$2,$3,$4,$5,$6,$7,$8,$8,true)",
    )
    .bind(company)
    .bind(&key)
    .bind(kind)
    .bind(&p)
    .bind(added_title(kind, &p))
    .bind(stored(&cad))
    .bind(at(next_at(&c, now_ms(), None)))
    .bind(by)
    .execute(db)
    .await?;
    Ok(key)
}

/// Delete an added schedule (built-ins can only be switched off).
pub async fn remove(db: &PgPool, company: &str, key: &str, staff: bool) -> Result<(), Error> {
    let r: Option<(Option<String>, bool)> =
        sqlx::query_as("select type, locked from schedules where company_id = $1 and key = $2")
            .bind(company)
            .bind(key)
            .fetch_optional(db)
            .await?;
    match r {
        Some((Some(_), locked)) => {
            if locked && !staff {
                return say("Locked by an owner or admin");
            }
            sqlx::query("delete from schedules where company_id = $1 and key = $2")
                .bind(company)
                .bind(key)
                .execute(db)
                .await?;
            Ok(())
        }
        _ => say("Built-in schedules can be switched off, not deleted"),
    }
}

/// Run now: one `schedule_run` job (the same job key the tick uses, so never two at once).
pub async fn run_now(db: &PgPool, company: &str, key: &str, user: &str) -> Result<(), sqlx::Error> {
    let job = NewJob::new(
        "schedule_run",
        json!({ "companyId": company, "key": key, "userId": user }),
    )
    .key(format!("schedule:{company}:{key}"))
    .max_attempts(1);
    enqueue(db, job, false).await.map(|_| ())
}

/// Scheduled things managed on their own pages (Outbound plays, LinkedIn posts, newsletter issues), read only.
pub async fn elsewhere(db: &PgPool, company: &str) -> Vec<Value> {
    let mut out: Vec<Value> = vec![];
    let plays: Vec<Value> = sqlx::query_scalar(&format!(
        "select jsonb_build_object('id', id, 'name', name, 'when', to_char(next_run_at at time zone 'utc', {ISO}), 'trigger', trigger)
           from plays where workspace_id::text = $1 and status = 'live' and next_run_at is not null order by next_run_at limit 20"
    ))
    .bind(company)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    for p in plays {
        let every = &p["trigger"]["every"];
        out.push(json!({ "agent": "outbound", "title": p["name"], "when": p["when"], "href": format!("/outbound/plays/{}", s(&p["id"])),
            "detail": if truthy(every) { format!("Play · every {}", js_string(every)) } else { "Play".into() } }));
    }
    let g: Value =
        sqlx::query_scalar("select doc from company_state where company_id = $1 and key = 'gtm'")
            .bind(company)
            .fetch_optional(db)
            .await
            .ok()
            .flatten()
            .unwrap_or(Value::Null);
    let arr = |p: &str| {
        g.pointer(p)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    for p in arr("/social/posts")
        .iter()
        .filter(|x| x["state"] == "scheduled" && truthy(&x["slot"]))
        .take(20)
    {
        let title = if p["title"].is_null() {
            "LinkedIn post".to_owned()
        } else {
            js_string(&p["title"])
        };
        out.push(json!({ "agent": "social", "title": title.chars().take(90).collect::<String>(), "when": js_string(&p["slot"]), "href": "/social/schedule", "detail": "LinkedIn post" }));
    }
    for i in arr("/newsletter/issues")
        .iter()
        .filter(|x| x["state"] == "scheduled" && truthy(&x["sendAt"]))
        .take(10)
    {
        let no = if i["no"].is_null() {
            String::new()
        } else {
            js_string(&i["no"])
        };
        let subject = if i["subject"].is_null() {
            "Newsletter issue".to_owned()
        } else {
            js_string(&i["subject"])
        };
        out.push(json!({ "agent": "newsletter", "title": format!("#{no} {subject}").trim(), "when": js_string(&i["sendAt"]), "href": "/newsletter", "detail": "Newsletter issue" }));
    }
    out.retain(|x| {
        x["when"]
            .as_str()
            .and_then(crate::toolkit::js::parse_date)
            .is_some()
    });
    out.sort_by(|a, b| a["when"].as_str().cmp(&b["when"].as_str()));
    out
}

/// The form's lists: what can be added (CMO review by email is hidden here) and its choices.
pub async fn addable_and_choices(db: &PgPool, company: &str) -> (Value, Value) {
    let doc = search_doc(db, company).await;
    let members: Vec<String> = sqlx::query_scalar(
        "select email from members where workspace_id::text = $1 order by email",
    )
    .bind(company)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    let list: Vec<Value> = ADDABLE
        .iter()
        .filter(|a| a.kind != "workspace.cmo_email")
        .map(|a| json!({ "type": a.kind, "agent": a.agent, "title": a.title, "desc": a.desc, "every": a.every, "dflt": (a.dflt)(), "fields": a.fields }))
        .collect();
    let main = doc
        .pointer("/context/country")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or(json!(""));
    let choices = json!({
        "competitors": on_competitors(&doc).map(|c| c["domain"].clone()).collect::<Vec<_>>(),
        "markets": crate::market::names(),
        "mainMarket": main,
        "members": members,
    });
    (json!(list), choices)
}
