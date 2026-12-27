//! Outbound's, LinkedIn's, Newsletter's and PR's background jobs (the app's `pipeline/b/outbound-jobs.ts`,
//! `next-jobs.ts` and `media-jobs.ts`), writing the company's records (`outbound.LEADS`, `outbound.FOUND`,
//! `outbound.REPLIES`, `linkedin.WEEK`, `pr.IDEAS` …) that the area screens read, and a Work card for what a person does
//! next. Outward and paid calls are off here: finding answers from the providers' recorded shapes
//! (`gtm_areas::b::outbound_data`), sending and posting as dry runs that keep the requests they would send, writing
//! from the company AI (its recorded answers while AI calls are off).
//!   outbound.enrich        work emails for a list's people or ABM people (the table cells' real email waterfall; the
//!                          demo company's stand-in only while the app isn't live)
//!   outbound.send          the approved drafts to the company's Instantly (make the campaign, add leads, start): for
//!                          real on the company's own Instantly key, only when a person pressed Send; the demo
//!                          company's as a dry run
//!   outbound.pollReplies   new replies from the company's own Instantly into the reply inbox; each lands on Work to
//!                          answer and can start a playbook (the demo company's recorded replies only)
//!   outbound.find          people (or companies) matching the saved ICP → outbound.FOUND (the Find people search on
//!                          the company's data key; the demo company's stand-in only while the app isn't live)
//!   linkedin.planWeek      next week's posts; linkedin.writePost one post's text; linkedin.publishDue the scheduled posts
//!   pr.findIdeas / pr.findJournalists / pr.findPodcasts / pr.checkCoverage, newsletter.plan / newsletter.send:
//!                          the demo company's stores only (a real company does these in its own panels)
use super::outbound::refuse_real;
use super::runner::{Done, JobCtx};
use super::work::put_need_db;
use gtm_areas::b::ai::{self, Ask, live_for};
use gtm_areas::b::outbound_data as od;
use gtm_areas::b::records::{self, Rec};
use gtm_areas::toolkit::js;
use gtm_areas::wh::store::stringify;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

type E = String;
fn e<T: std::fmt::Display>(x: T) -> E {
    let m = x.to_string();
    m.strip_prefix("error returned from database: ")
        .map_or(m.clone(), str::to_owned)
}

/// Whether this runner can run the kind.
pub fn runs(kind: &str) -> bool {
    KINDS.contains(&kind)
}
pub const KINDS: &[&str] = &[
    "outbound.enrich",
    "outbound.send",
    "outbound.pollReplies",
    "outbound.find",
    "linkedin.planWeek",
    "linkedin.writePost",
    "linkedin.publishDue",
    "newsletter.plan",
    "newsletter.send",
    "pr.findIdeas",
    "pr.findJournalists",
    "pr.findPodcasts",
    "pr.checkCoverage",
];

pub async fn run(ctx: &JobCtx<'_>, kind: &str) -> Result<Done, E> {
    match kind {
        "outbound.enrich" => enrich(ctx).await,
        "outbound.send" => send(ctx).await,
        "outbound.pollReplies" => poll_replies(ctx).await,
        "outbound.find" => find(ctx).await,
        "linkedin.planWeek" => plan_week(ctx).await,
        "linkedin.writePost" => write_post(ctx).await,
        "linkedin.publishDue" => publish_due(ctx).await,
        "newsletter.plan" => newsletter_plan(ctx).await,
        "newsletter.send" => newsletter_send(ctx).await,
        "pr.findIdeas" => find_ideas(ctx).await,
        "pr.findJournalists" => find_journalists(ctx).await,
        "pr.findPodcasts" => find_podcasts(ctx).await,
        "pr.checkCoverage" => check_coverage(ctx).await,
        _ => Err(format!("No job called {kind}")),
    }
}

// ---- helpers ------------------------------------------------------------------------------------------------------

fn db<'a>(ctx: &'a JobCtx<'_>) -> &'a gtm_db::PgPool {
    &ctx.api.db
}
async fn recs(ctx: &JobCtx<'_>, kind: &str) -> Result<Vec<Rec>, E> {
    records::of_kind(db(ctx), &ctx.company, kind)
        .await
        .map_err(e)
}
/// Every record's `doc.value` of a kind, in order.
async fn values(ctx: &JobCtx<'_>, kind: &str) -> Result<Vec<Value>, E> {
    Ok(recs(ctx, kind)
        .await?
        .into_iter()
        .map(|r| r.doc.get("value").cloned().unwrap_or(Value::Null))
        .collect())
}
/// The one record (key "=") of a kind: its `doc.value`, None when there is none.
async fn one(ctx: &JobCtx<'_>, kind: &str) -> Result<Option<Value>, E> {
    Ok(recs(ctx, kind)
        .await?
        .into_iter()
        .find(|r| r.key == "=")
        .and_then(|r| r.doc.get("value").cloned()))
}
async fn put(
    ctx: &JobCtx<'_>,
    area: &str,
    kind: &str,
    recs: &[Rec],
    replace: bool,
) -> Result<(), E> {
    records::put(db(ctx), &ctx.company, area, kind, recs, replace)
        .await
        .map_err(e)
}
/// Records in place order (`sort` = their place).
fn listed(rows: &[Value], key: impl Fn(&Value) -> String) -> Vec<Rec> {
    rows.iter()
        .enumerate()
        .map(|(i, v)| Rec {
            key: key(v),
            doc: json!({ "value": v }),
            sort: i as i32,
        })
        .collect()
}
async fn need(ctx: &JobCtx<'_>, n: Value) -> Result<(), E> {
    put_need_db(db(ctx), &ctx.company, &n).await.map_err(e)
}
fn source(ctx: &JobCtx<'_>) -> String {
    format!("job:{}", ctx.id)
}
/// `a === b` for two fields read off JSON objects, where a missing field is `undefined` (so two missing ones match).
fn js_eq(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(x), Some(y)) => js::strict_eq(x, y),
        _ => false,
    }
}
/// `{ ...a, k1: v1, … }` (a missing value leaves its key out, as JSON does with `undefined`).
fn spread_with(a: &Value, kv: Vec<(&str, Value)>) -> Value {
    let mut m = Map::new();
    super::spread(&mut m, a);
    for (k, v) in kv {
        m.insert(k.into(), v);
    }
    Value::Object(m)
}
/// An object with the keys whose values aren't missing (Null stands for `undefined` here).
fn obj(kv: Vec<(&str, Value)>) -> Value {
    Value::Object(
        kv.into_iter()
            .filter(|(_, v)| !v.is_null())
            .map(|(k, v)| (k.to_owned(), v))
            .collect(),
    )
}
fn money(n: f64) -> String {
    format!("${}", js::to_fixed(n, 2))
}
/// Who answered: "Your company AI" when AI calls are on, else the recorded answers.
fn ai_note() -> &'static str {
    // A live app never answers from recordings (crates/areas/src/b/ai.rs): an answer there is always an AI's.
    if live_for("ai") || gtm_areas::outbound::wf::app_live() {
        "Your company AI"
    } else {
        "Recorded answers"
    }
}
async fn ask(
    ctx: &JobCtx<'_>,
    system: &str,
    prompt: &str,
    effort: &str,
    max_tokens: u32,
    fixture: &'static str,
    fill: Vec<(&'static str, String)>,
) -> Result<String, E> {
    // The company's "Write in" language (and its formality) on every Outbound draft.
    let system = gtm_areas::b::write_in::with_line(db(ctx), &ctx.company, system).await;
    let a = ai::ask(
        db(ctx),
        &ctx.company,
        ctx.user.as_deref(),
        Ask {
            system: Some(system.as_str()),
            prompt,
            max_tokens: Some(max_tokens),
            effort: Some(effort),
            model: None,
            fixture: Some((fixture, fill)),
        },
    )
    .await
    .map_err(|x| match x {
        gtm_areas::b::Error::Bad(m) | gtm_areas::b::Error::Other(m) => m,
        x => x.to_string(),
    })?;
    Ok(a.text)
}
/// The JSON array in an AI answer (it may come wrapped in words or a code fence); empty when there's none.
fn json_list(text: &str) -> Vec<Value> {
    static RE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(?s)\[.*\]").expect("re"));
    RE.find(text)
        .and_then(|m| serde_json::from_str::<Value>(m.as_str()).ok())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}
/// `p.x` on an item of the AI's list: JavaScript throws on `null` (other non-objects read as undefined).
fn field<'a>(p: &'a Value, k: &str) -> Result<&'a Value, E> {
    static NULL: Value = Value::Null;
    match p {
        Value::Null => Err(format!("Cannot read properties of null (reading '{k}')")),
        Value::Object(m) => Ok(m.get(k).unwrap_or(&NULL)),
        _ => Ok(&NULL),
    }
}
/// `String(x ?? "")`.
fn sv(v: &Value) -> String {
    super::sv(v)
}

/// The company's name and the topic its AI writes about: PR's saved topics, else its pitch, else its name.
struct Company {
    name: String,
    topics: Vec<String>,
    topic: String,
}
async fn company(ctx: &JobCtx<'_>) -> Result<Company, E> {
    let w: Option<String> = sqlx::query_scalar("select name from workspaces where id = $1::uuid")
        .bind(&ctx.company)
        .fetch_optional(db(ctx))
        .await
        .map_err(e)?;
    let facts = one(ctx, "frame.COMPANY").await?.unwrap_or(Value::Null);
    // Topics as the PR set-up saved them: a list, or one line with commas.
    let saved = one(ctx, "setup.pr.topics").await?.unwrap_or(Value::Null);
    let raw: Vec<String> = match &saved {
        Value::Array(a) => a.iter().map(js::string).collect(),
        Value::String(s) => s.split([',', '\n']).map(str::to_owned).collect(),
        _ => vec![],
    };
    let topics: Vec<String> = raw
        .iter()
        .map(|x| js::trim(x).to_owned())
        .filter(|x| !x.is_empty())
        .collect();
    let fname = &facts["name"];
    let name = if js::truthy(fname) {
        js::string(fname)
    } else {
        w.filter(|x| !x.is_empty())
            .unwrap_or_else(|| "your company".into())
    };
    let pitch = &facts["pitch"];
    let topic = match topics.first() {
        Some(t) => t.clone(),
        None if js::truthy(pitch) => js::string(pitch),
        None => name.clone(),
    };
    Ok(Company {
        name,
        topics,
        topic,
    })
}

// ---- outbound.enrich ------------------------------------------------------------------------------------------------

/// What one person's work email came to on the real email waterfall.
struct Email {
    /// The address, only when the waterfall accepted it (its verifier said valid, or catch-all as a Work email cell keeps).
    email: Option<String>,
    /// "valid" or "catch_all" when found.
    verified: String,
    /// The finder that found it.
    provider: Option<String>,
    cost: f64,
    /// It stopped and waits (no data key, out of money): why. The rest of the people aren't tried.
    held: Option<String>,
}

/// One person's work email through the table cells' own waterfall (`gtm_engine::executor`, a Work email column's
/// config from `columns::work_email_config`): the company's order of finders for `agent`, its verifier, catch-all check,
/// role and free-mail filters, cap, data key and refusals; every call and its spend recorded as a cell's are. Nothing is
/// made up: an address comes back only when the waterfall found and accepted it.
async fn find_email_real(
    engine: &gtm_engine::executor::Engine,
    company: &str,
    agent: &str,
    name: &str,
    domain: &str,
) -> Result<Email, E> {
    let ws = uuid::Uuid::parse_str(company).map_err(e)?;
    let mut config = gtm_areas::outbound::columns::work_email_config(
        json!({ "full_name": "{{full_name}}", "domain": "{{domain}}" }),
    );
    config["agent"] = json!(agent);
    let col = gtm_engine::ColumnRecord {
        id: uuid::Uuid::nil(),
        table_id: uuid::Uuid::nil(),
        key: "work_email".into(),
        name: "Work email".into(),
        kind: "waterfall".into(),
        config,
        run_condition: None,
        depends_on: vec![],
        position: 0,
        version: 1,
    };
    let mut values = Map::new();
    values.insert("full_name".into(), json!(name));
    values.insert("domain".into(), json!(domain));
    let mut opts = gtm_engine::data::CallOptions::new(ws);
    opts.column_key = Some("work_email".into());
    let out = match engine.execute(&col, &values, &opts).await {
        Ok(o) => o,
        Err(gtm_engine::Error::Database(x)) => return Err(e(x)),
        Err(x) => gtm_engine::Outcome::error(x.to_string()),
    };
    let data = out.data.clone().unwrap_or(Value::Null);
    let verified = sv(&data["verified"]);
    let email = js::trim(&sv(&data["email"])).to_owned();
    let accepted = out.status == "done"
        && email.contains('@')
        && ["valid", "catch_all"].contains(&verified.as_str());
    let provider = data["chain"]
        .as_array()
        .and_then(|c| c.iter().find(|x| x["result"] == "found"))
        .and_then(|x| x["provider"].as_str())
        .map(str::to_owned);
    Ok(Email {
        email: accepted.then_some(email),
        verified,
        provider,
        cost: out.cost,
        held: (out.status == "on_hold")
            .then(|| out.error.clone().unwrap_or_else(|| "On hold".into())),
    })
}

/// Email finding can run for this company on this engine: set up (`wf::email_finding_ready`), and a live app never on
/// samples.
async fn email_ready(
    db: &gtm_db::PgPool,
    engine: &gtm_engine::executor::Engine,
    company: &str,
) -> Result<bool, E> {
    let set_up = gtm_areas::outbound::wf::email_finding_ready(db, company)
        .await
        .map_err(e)?;
    Ok(may_find(
        set_up,
        gtm_areas::outbound::wf::app_live(),
        engine.providers.is_some(),
    ))
}
/// Set up, and never on samples (no data client) in a live app.
fn may_find(set_up: bool, live: bool, real_data: bool) -> bool {
    set_up && (real_data || !live)
}

/// Work emails for people in an ABM buying group (a suggestion's "Find N emails" after a yes): each person through the
/// real email waterfall on ABM's own order, one at a time; only addresses it accepted are written. Only people still
/// without an email. No email finding set up: it says so and spends nothing.
async fn enrich_abm(ctx: &JobCtx<'_>, ids: &[Value]) -> Result<Done, E> {
    let engine = crate::engine_from_env(ctx.api.db.clone());
    enrich_abm_with(&ctx.api.db, &engine, &ctx.company, ids).await
}

pub(crate) async fn enrich_abm_with(
    db: &gtm_db::PgPool,
    engine: &gtm_engine::executor::Engine,
    company: &str,
    ids: &[Value],
) -> Result<Done, E> {
    if !email_ready(db, engine, company).await? {
        return Err("Set up email finding in Settings › Where data comes from first".into());
    }
    let ids: Vec<String> = ids.iter().map(js::string).collect();
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "select p.id, p.name, a.domain from abm_people p join abm_accounts a on a.company_id = p.company_id and a.id = p.account_id
          where p.company_id = $1 and p.id = any($2) and coalesce(p.email, '') = '' order by p.added_at, p.name",
    )
    .bind(company)
    .bind(&ids)
    .fetch_all(db)
    .await
    .map_err(e)?;
    let (mut found, mut tried, mut spent) = (0, 0, 0.0);
    let mut held = None;
    for (id, name, domain) in &rows {
        if js::trim(name).is_empty() || js::trim(domain).is_empty() {
            continue;
        }
        tried += 1;
        let r = find_email_real(engine, company, "abm", name, domain).await?;
        spent += r.cost;
        if let Some(em) = r.email {
            found += 1;
            sqlx::query("update abm_people set email = $3 where company_id = $1 and id = $2 and coalesce(email, '') = ''")
                .bind(company)
                .bind(id)
                .bind(em)
                .execute(db)
                .await
                .map_err(e)?;
        }
        if r.held.is_some() {
            held = r.held;
            break;
        }
    }
    let mut note = format!("Work emails: {found} of {} found", rows.len());
    if let Some(h) = &held {
        note = format!("{note} · stopped: {h}");
    }
    Ok(Done {
        note,
        cost_usd: spent,
        provider: Some("Email waterfall".into()),
        progress: json!({ "found": found, "tried": tried, "spent": money(spent) }),
    })
}

/// The demo company's stand-in finder (`outbound_data::find_email`, made-up addresses by name) for its demo store of
/// leads. Never when the app is live, and never for a real company.
/// Why this company's approved emails can't go now (its sender isn't connected any more), before a late yes.
pub(crate) async fn send_blocked(db: &gtm_db::PgPool, company: &str) -> Result<Option<String>, E> {
    if demo_finder(company, gtm_areas::outbound::wf::app_live()) {
        return Ok(None);
    }
    let snd = gtm_areas::outbound::sender::sender_for(db, company, "instantly")
        .await
        .map_err(e)?;
    Ok(snd.is_none().then(|| {
        "Your Instantly isn't connected any more: connect it in Outbound › Settings › Connections".into()
    }))
}

fn demo_finder(company: &str, live: bool) -> bool {
    gtm_areas::b::frame_company::stand_in_ok(company, live)
}

async fn enrich(ctx: &JobCtx<'_>) -> Result<Done, E> {
    if let Some(ids) = ctx.input["abmPeople"].as_array() {
        return enrich_abm(ctx, ids).await;
    }
    let engine = crate::engine_from_env(ctx.api.db.clone());
    enrich_leads_with(&ctx.api.db, &engine, &ctx.company, &ctx.input).await
}

/// A list's people (`outbound.LEADS`): the real email waterfall on Outbound's order, as `enrich_abm_with`; the demo
/// company's stand-in only while the app isn't live.
pub(crate) async fn enrich_leads_with(
    db: &gtm_db::PgPool,
    engine: &gtm_engine::executor::Engine,
    company: &str,
    input: &Value,
) -> Result<Done, E> {
    let demo = demo_finder(company, gtm_areas::outbound::wf::app_live());
    if !demo && !email_ready(db, engine, company).await? {
        return Err("Set up email finding in Settings › Where data comes from first".into());
    }
    let want: Option<Vec<String>> = input["ids"]
        .as_array()
        .map(|a| a.iter().map(js::string).collect());
    let leads: Vec<Rec> = records::of_kind(db, company, "outbound.LEADS")
        .await
        .map_err(e)?
        .into_iter()
        .filter(|l| {
            let v = &l.doc["value"];
            want.as_ref()
                .is_none_or(|w| v["id"].as_str().is_some_and(|id| w.iter().any(|x| x == id)))
                && v["emailState"].as_str() != Some("verified")
        })
        .collect();
    let (mut found, mut spent) = (0, 0.0);
    let mut held = None;
    let mut out = vec![];
    for l in &leads {
        let v = &l.doc["value"];
        let (name, domain) = (js::tpl(&v["name"]), js::tpl(&v["domain"]));
        let changes = if demo {
            let r = od::find_email(&name, &domain);
            vec![
                ("email", json!(r.email.clone().unwrap_or_default())),
                ("emailState", json!(r.status)),
                ("emailFrom", json!(r.provider)),
            ]
        } else {
            if js::trim(&name).is_empty() || js::trim(&domain).is_empty() {
                continue;
            }
            let r = find_email_real(engine, company, "outbound", &name, &domain).await?;
            spent += r.cost;
            let stop = r.held.clone();
            let c = match r.email {
                Some(em) => vec![
                    ("email", json!(em)),
                    (
                        "emailState",
                        json!(if r.verified == "valid" {
                            "verified"
                        } else {
                            "risky"
                        }),
                    ),
                    ("emailFrom", r.provider.map_or(Value::Null, |p| json!(p))),
                ],
                // Not found: what the lead had stays; it's marked only when it had nothing.
                None if r.held.is_none() && !js::truthy(&v["email"]) => {
                    vec![("emailState", json!("none"))]
                }
                None => vec![],
            };
            if stop.is_some() {
                held = stop;
                if !c.is_empty() {
                    out.push(Rec {
                        key: l.key.clone(),
                        doc: json!({ "value": spread_with(v, c) }),
                        sort: l.sort,
                    });
                }
                break;
            }
            c
        };
        if changes.iter().any(|(k, x)| *k == "email" && js::truthy(x)) {
            found += 1;
        }
        if !changes.is_empty() {
            out.push(Rec {
                key: l.key.clone(),
                doc: json!({ "value": spread_with(v, changes) }),
                sort: l.sort,
            });
        }
    }
    records::put(db, company, "outbound", "outbound.LEADS", &out, false)
        .await
        .map_err(e)?;
    let mut note = format!("Work emails: {found} of {} found", leads.len());
    if let Some(h) = &held {
        note = format!("{note} · stopped: {h}");
    }
    Ok(if demo {
        Done {
            note,
            cost_usd: 0.0,
            provider: Some("Recorded answers".into()),
            progress: json!({ "found": found, "tried": leads.len(), "price": format!("{} when live", money(f64::from(found) * od::PRICE_EMAIL)) }),
        }
    } else {
        Done {
            note,
            cost_usd: spent,
            provider: Some("Email waterfall".into()),
            progress: json!({ "found": found, "tried": leads.len(), "spent": money(spent) }),
        }
    })
}

// ---- outbound.send ----------------------------------------------------------------------------------------------

/// Every record's `doc.value` of a kind, in order (for the jobs' testable parts, which take the pool).
async fn values_db(db: &gtm_db::PgPool, company: &str, kind: &str) -> Result<Vec<Value>, E> {
    Ok(records::of_kind(db, company, kind)
        .await
        .map_err(e)?
        .into_iter()
        .map(|r| r.doc.get("value").cloned().unwrap_or(Value::Null))
        .collect())
}

/// Whether a person asked for this job (a click, or their own AI on their behalf), not a schedule or an event. A real
/// send needs one: approved drafts never leave on their own.
pub(crate) async fn asked_by_person(db: &gtm_db::PgPool, job: &str) -> Result<bool, E> {
    let r: Option<bool> = sqlx::query_scalar(
        "select why = 'asked' and created_by is not null from jobs where id::text = $1",
    )
    .bind(job)
    .fetch_optional(db)
    .await
    .map_err(e)?;
    Ok(r.unwrap_or(false))
}

async fn send(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let asked = asked_by_person(db(ctx), &ctx.id).await?;
    send_with(db(ctx), &ctx.company, &ctx.input, &source(ctx), asked).await
}

/// What `outbound.send` says when nobody pressed Send (a schedule or an event queued it): nothing goes.
pub(crate) const SEND_NEEDS_PERSON: &str =
    "Sending needs your click: press Send in Outbound. Nothing went to Instantly";
/// What `outbound.send` says when the company hasn't connected Instantly with its own key.
pub(crate) const SEND_NO_KEY: &str = "Connect your Instantly first (Outbound › Settings › Connections, your own API key). Nothing went";

/// The approved drafts to the company's Instantly: the demo company's as a dry run that keeps the requests; any other
/// company's for real, on its own Instantly key, only when a person asked (`asked`), and never to anyone removed from
/// the list, on Never contact, already sent, or in a reply thread; only from inboxes that are active and not warming up
/// or kept in reserve, at each inbox's daily cap.
pub(crate) async fn send_with(
    db: &gtm_db::PgPool,
    company: &str,
    input: &Value,
    source: &str,
    asked: bool,
) -> Result<Done, E> {
    if demo_finder(company, gtm_areas::outbound::wf::app_live()) {
        return send_locked(db, company, input, source, asked).await;
    }
    // One hand-off at a time per company, so a second press never resumes one that is still going, and two cards approved
    // together (each its own yes) go one after the other: the second sees who the first wrote to. Let go of on every
    // exit, a quit or a time limit included.
    let t0 = std::time::Instant::now();
    let held = loop {
        let l = gtm_db::lock::SessionLock::try_take(db, format!("outbound_handoff:{company}"))
            .await
            .map_err(e)?;
        match l {
            Some(l) => break l,
            None if t0.elapsed().as_secs() >= 600 => return Err(SEND_BUSY.into()),
            None => tokio::time::sleep(std::time::Duration::from_millis(200)).await,
        }
    };
    let r = send_locked(db, company, input, source, asked).await;
    held.release().await;
    r
}

async fn send_locked(
    db: &gtm_db::PgPool,
    company: &str,
    input: &Value,
    source: &str,
    asked: bool,
) -> Result<Done, E> {
    let all: Vec<Value> = values_db(db, company, "outbound.DRAFTS")
        .await?
        .into_iter()
        .filter(|d| d["state"].as_str() == Some("approved"))
        .collect();
    if all.is_empty() {
        return Err("No approved drafts to send".into());
    }
    // Never to a lead you removed from the list, or anyone on Never contact.
    let removed: Vec<String> = records::get(db, company, "table:outbound.leads", "=")
        .await
        .map_err(e)?
        .and_then(|d| d["value"]["removed"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(js::string)
        .collect();
    let leads: Vec<Value> = values_db(db, company, "outbound.LEADS")
        .await?
        .into_iter()
        .filter(|l| {
            !l["id"]
                .as_str()
                .is_some_and(|id| removed.iter().any(|r| r == id))
        })
        .collect();
    let never = gtm_areas::outbound::settings::excluded_domains(db, company)
        .await
        .unwrap_or_default();
    let by_name = leads_by_name(&leads);
    let lead_of =
        |d: &Value| -> Option<&Value> { d["to"].as_str().and_then(|n| by_name.get(n).copied()) };
    let blocked = |l: Option<&Value>| match l {
        None => true,
        Some(l) => {
            let email = sv(&l["email"]).to_lowercase();
            let host = email.split('@').nth(1).unwrap_or("").to_lowercase();
            never.contains(&email)
                || never.contains(&sv(&l["domain"]).to_lowercase())
                || never.contains(&host)
        }
    };
    let drafts: Vec<&Value> = all.iter().filter(|d| !blocked(lead_of(d))).collect();
    if drafts.is_empty() {
        return Err(format!(
            "None of the {} approved emails can go: their people were removed from the list or are on Never contact",
            all.len()
        ));
    }
    let asked_name = js::trim(&sv(&input["campaign"])).to_owned();
    let name = if asked_name.is_empty() {
        format!("Outbound · {}", local_day(chrono::Local::now()))
    } else {
        asked_name
    };
    let asked_boxes: Vec<String> = input["mailboxes"]
        .as_array()
        .map(|a| a.iter().map(js::string).collect())
        .unwrap_or_default();
    if !demo_finder(company, gtm_areas::outbound::wf::app_live()) {
        return send_real(
            db,
            company,
            source,
            asked,
            &name,
            &asked_boxes,
            &drafts,
            &leads,
        )
        .await;
    }
    // The demo company: a dry run that keeps the requests it would send (its mailboxes are its records).
    let boxes: Vec<String> = if asked_boxes.is_empty() {
        values_db(db, company, "outbound.MAILBOXES")
            .await?
            .iter()
            .filter(|m| !sv(&m["status"]).to_lowercase().contains("paused"))
            .map(|m| sv(&m["who"]))
            .collect()
    } else {
        asked_boxes
    };
    let mailboxes: Vec<String> = boxes.into_iter().filter(|m| m.contains('@')).collect();
    if mailboxes.is_empty() {
        return Err("Connect a sending mailbox first".into());
    }
    let hours = gtm_areas::outbound::rules::send_hours(db, company)
        .await
        .map_err(e)?;
    let spec = hours.on(gtm_areas::outbound::sender::CampaignSpec {
        name: name.clone(),
        mailboxes,
        ..Default::default()
    });
    let create = od::instantly_create(gtm_areas::outbound::sender::instantly::campaign_body(&spec));
    let campaign = "dry-run-campaign";
    let to_send: Vec<Value> = drafts
        .iter()
        .map(|d| {
            let l = lead_of(d);
            let email = l
                .and_then(|l| l.get("email"))
                .filter(|v| !v.is_null())
                .cloned()
                .unwrap_or_else(|| json!(""));
            let first = d["to"]
                .as_str()
                .unwrap_or("")
                .split(' ')
                .next()
                .unwrap_or("");
            let custom = obj(vec![
                ("subject", d["subject"].clone()),
                ("body", d["body"].clone()),
            ]);
            obj(vec![
                ("email", email),
                ("first_name", json!(first)),
                ("company_name", d["company"].clone()),
                ("personalization", d["first"].clone()),
                ("custom_variables", custom),
            ])
        })
        .collect();
    let mut asks = vec![create];
    asks.extend(
        to_send
            .chunks(BATCH)
            .map(|c| od::instantly_add_leads(campaign, c.to_vec())),
    );
    asks.push(od::instantly_activate(campaign));
    put_need_db(
        db,
        company,
        &json!({
            "id": format!("sent:{name}"), "agent": "outbound", "grp": "done",
            "title": format!("Ready to send (dry run): {} emails · {name}", drafts.len()),
            "sub": "Sending is off: nothing went to Instantly", "source": source,
        }),
    )
    .await
    .map_err(e)?;
    Ok(Done {
        note: format!("Dry run: {} emails to Instantly · {name}", drafts.len()),
        cost_usd: 0.0,
        provider: Some("Dry run".into()),
        progress: json!({ "requests": asks }),
    })
}

/// The most people Instantly takes in one request; a bigger send goes in batches of this.
const BATCH: usize = 1000;

/// People by name, first one wins (a draft names who it's to).
fn leads_by_name(leads: &[Value]) -> std::collections::HashMap<&str, &Value> {
    let mut m = std::collections::HashMap::new();
    for l in leads {
        if let Some(n) = l["name"].as_str() {
            m.entry(n).or_insert(l);
        }
    }
    m
}

/// The real send (the app's live branch of `outbound.send`, on the company's own Instantly key): make the campaign
/// from the ready inboxes, add the people, start it, and mark each draft sent so it never goes twice.
#[allow(clippy::too_many_arguments)]
async fn send_real(
    db: &gtm_db::PgPool,
    company: &str,
    source: &str,
    asked: bool,
    name: &str,
    asked_boxes: &[String],
    drafts: &[&Value],
    leads: &[Value],
) -> Result<Done, E> {
    use gtm_areas::outbound::goes;
    use gtm_areas::outbound::sender::{SenderLead, sender_for};
    use gtm_db::effects::Key;
    if !asked {
        return Err(SEND_NEEDS_PERSON.into());
    }
    let Some(snd) = sender_for(db, company, "instantly").await.map_err(e)? else {
        return Err(SEND_NO_KEY.into());
    };
    let by_name = leads_by_name(leads);
    let lead_of =
        |d: &Value| -> Option<&Value> { d["to"].as_str().and_then(|n| by_name.get(n).copied()) };
    let email_of = |d: &Value| -> String {
        lead_of(d)
            .map(|l| js::trim(&sv(&l["email"])).to_lowercase())
            .unwrap_or_default()
    };
    // An earlier send of some of these that stopped part way (a quit, a failed step): finished first, on its own
    // campaign, never a second one for the same people. Each goes with its words as they are now.
    let asked_ids: Vec<Value> = drafts.iter().map(|d| d["id"].clone()).collect();
    if let Some((run, plan)) = goes::unfinished(db, company, &asked_ids).await.map_err(e)? {
        let of_plan = |d: &Value| {
            plan["drafts"]
                .as_array()
                .is_some_and(|a| a.iter().any(|x| x["id"] == d["id"]))
        };
        let emails: Vec<String> = drafts.iter().map(|d| email_of(d)).collect();
        // Someone who wrote back meanwhile gets no new campaign.
        let threads = gtm_areas::outbound::onemessage::threads_for(db, company, &emails, None)
            .await
            .map_err(e)?;
        let to_send: Vec<SenderLead> = drafts
            .iter()
            .filter(|d| {
                let em = email_of(d);
                of_plan(d) && em.contains('@') && !threads.contains_key(&em)
            })
            .map(|d| lead_for(d, email_of(d)))
            .collect();
        let mut done = handoff(db, company, &snd, &run, &plan, &to_send, true).await?;
        let left = drafts
            .iter()
            .filter(|d| !of_plan(d) && !js::truthy(&d["sentAt"]))
            .count();
        if left > 0 {
            done.note = format!("{} · {left} more to send: press Send again", done.note);
        }
        return Ok(done);
    }
    // Never twice: a draft already sent, an address already emailed from Outbound, or someone in a reply thread.
    let emails: Vec<String> = drafts.iter().map(|d| email_of(d)).collect();
    let already: std::collections::HashSet<String> = sqlx::query_scalar::<_, String>(
        "select lower(email) from sends where workspace_id::text = $1 and lower(email) = any($2)",
    )
    .bind(company)
    .bind(&emails)
    .fetch_all(db)
    .await
    .map_err(e)?
    .into_iter()
    .collect();
    let threads = gtm_areas::outbound::onemessage::threads_for(db, company, &emails, None)
        .await
        .map_err(e)?;
    let (mut no_email, mut sent_before, mut in_thread) = (0, 0, 0);
    let mut go: Vec<&Value> = vec![];
    let mut seen = std::collections::HashSet::new();
    for d in drafts {
        let em = email_of(d);
        if !em.contains('@') {
            no_email += 1;
        } else if js::truthy(&d["sentAt"]) || already.contains(&em) || seen.contains(&em) {
            sent_before += 1;
        } else if threads.contains_key(&em) {
            in_thread += 1;
        } else {
            seen.insert(em);
            go.push(d);
        }
    }
    if go.is_empty() {
        return Err(format!(
            "Nothing new to send: {}",
            skipped_line(no_email, sent_before, in_thread, 0)
        ));
    }
    // Inboxes: active in Instantly (paused ones never), not kept in reserve or still warming up on a ramp, and only
    // the ones asked for when some were. Each sends at most its cap a day: the lowest of Instantly's limit, the ramp's
    // step for today and the company's "Emails a day per inbox".
    let ramps = gtm_areas::outbound::ramp::list_ramps(db, company)
        .await
        .map_err(e)?;
    let list = |v: &Value| -> Vec<String> {
        v.as_array()
            .map(|a| a.iter().map(|x| js::string(x).to_lowercase()).collect())
            .unwrap_or_default()
    };
    let own_cap = records::get(db, company, "setup.outbound.sending", "=")
        .await
        .map_err(e)?
        .map(|d| js::to_number(&d["value"]["cap"]))
        .filter(|n| n.is_finite() && *n > 0.);
    let want: Vec<String> = asked_boxes.iter().map(|m| m.to_lowercase()).collect();
    let mut boxes: Vec<(String, f64)> = vec![];
    for m in snd.mailboxes().await.map_err(e)? {
        let low = m.email.to_lowercase();
        if m.status != "Active" || !(want.is_empty() || want.contains(&low)) {
            continue;
        }
        let mut cap = m.daily_limit.unwrap_or(30.);
        if let Some(c) = own_cap {
            cap = cap.min(c);
        }
        let mut out = false;
        for r in ramps
            .iter()
            .filter(|r| !r["paused"].as_bool().unwrap_or(false))
        {
            if list(&r["reserve"]).contains(&low) {
                out = true;
            } else if list(&r["mailboxes"]).contains(&low) {
                cap = cap.min(js::to_number(&r["today"]));
            }
        }
        if !out && cap >= 1. {
            boxes.push((m.email, cap.floor()));
        }
    }
    if boxes.is_empty() {
        return Err("No inbox in your Instantly can send cold email today (paused, warming up or kept in reserve). Nothing went".into());
    }
    let per_day: f64 = boxes.iter().map(|b| b.1).sum();
    let ids: Vec<Value> = go.iter().map(|d| d["id"].clone()).collect();
    let run = format!("drafts:{}", Key::content_revision(&json!([name, ids])));
    // What this send is, kept with its first step: a quit or a failed step leaves it to finish ([`handoff`]).
    let plan = json!({
        "name": name,
        "mailboxes": boxes.iter().map(|b| b.0.clone()).collect::<Vec<_>>(),
        "perDay": per_day,
        "boxes": boxes.iter().map(|b| json!({ "email": b.0, "cap": b.1 })).collect::<Vec<_>>(),
        "drafts": go.iter().map(|d| json!({ "id": d["id"], "email": email_of(d) })).collect::<Vec<_>>(),
        "skipped": { "noEmail": no_email, "alreadySent": sent_before, "inThread": in_thread },
        "source": source,
    });
    let to_send: Vec<SenderLead> = go.iter().map(|d| lead_for(d, email_of(d))).collect();
    handoff(db, company, &snd, &run, &plan, &to_send, false).await
}

/// What `outbound.send` says when another send to Instantly is under way for the company.
pub(crate) const SEND_BUSY: &str =
    "Another send to Instantly is still going. Try again in a minute";

/// One draft as Instantly takes it: the whole email, its own subject and body.
fn lead_for(d: &Value, email: String) -> gtm_areas::outbound::sender::SenderLead {
    let to = sv(&d["to"]);
    let mut parts = to.split(' ');
    let first = parts.next().unwrap_or("").to_owned();
    let last = parts.collect::<Vec<_>>().join(" ");
    let opt = |s: String| (!s.is_empty()).then_some(s);
    gtm_areas::outbound::sender::SenderLead {
        email,
        first_name: opt(first),
        last_name: opt(last),
        company_name: opt(sv(&d["company"])),
        personalization: opt(sv(&d["first"])),
        custom: vec![
            ("subject".into(), sv(&d["subject"])),
            ("body".into(), sv(&d["body"])),
        ],
        ..Default::default()
    }
}

/// Mark drafts sent (never twice).
async fn mark_sent(
    db: &gtm_db::PgPool,
    company: &str,
    ids: &std::collections::HashSet<String>,
    campaign: &str,
) -> Result<(), E> {
    let now = chrono::Utc::now().to_rfc3339();
    let rows: Vec<Rec> = records::of_kind(db, company, "outbound.DRAFTS")
        .await
        .map_err(e)?
        .into_iter()
        .filter(|r| {
            ids.contains(&sv(&r.doc["value"]["id"])) && !js::truthy(&r.doc["value"]["sentAt"])
        })
        .map(|r| Rec {
            key: r.key,
            doc: json!({ "value": spread_with(&r.doc["value"], vec![
                ("sentAt", json!(now)),
                ("campaign", json!(campaign)),
            ]) }),
            sort: r.sort,
        })
        .collect();
    records::put(db, company, "outbound", "outbound.DRAFTS", &rows, false)
        .await
        .map_err(e)
}

/// Carry a send through its steps, each claimed and saved (`goes`): make the campaign, add the people, start it, then
/// mark each draft that went sent. More than 1,000 people go in batches, each its own claim. Pressed again after a quit
/// or a failed step (`resumed`), it carries on: the campaign made before (found by its name when its answer was lost),
/// only the people it doesn't have yet, never a second campaign for the same drafts.
async fn handoff(
    db: &gtm_db::PgPool,
    company: &str,
    snd: &gtm_areas::outbound::sender::Sender,
    run: &str,
    plan: &Value,
    to_send: &[gtm_areas::outbound::sender::SenderLead],
    resumed: bool,
) -> Result<Done, E> {
    use gtm_areas::outbound::goes;
    use gtm_areas::outbound::sender::CampaignSpec;
    let name = sv(&plan["name"]);
    let who = gtm_db::effects::Who::approval(None, sv(&plan["source"]));
    let hours = gtm_areas::outbound::rules::send_hours(db, company)
        .await
        .map_err(e)?;
    let spec = hours.on(CampaignSpec {
        name: name.clone(),
        mailboxes: plan["mailboxes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(sv)
            .collect(),
        // Each draft is one whole email: its own subject and body, no follow-up step.
        steps: Some(vec![("{{subject}}".into(), "{{body}}".into(), 0)]),
        daily_limit: Some(js::to_number(&plan["perDay"]) as i64),
        ..Default::default()
    });
    let late = |x: gtm_areas::outbound::Error| -> E {
        if resumed {
            format!("Couldn't finish the earlier send to Instantly ({name}): {x}")
        } else {
            e(x)
        }
    };
    let (campaign, cname) = goes::make_campaign(db, company, snd, run, &who, &spec, Some(plan))
        .await
        .map_err(&late)?;
    let what = format!("{} emails in “{cname}”", to_send.len());
    // The batches are cut from the plan, not from who is left: each person stays in the same batch on every try, so what
    // that batch's claims already took is never sent again.
    let planned: Vec<(Value, String)> = plan["drafts"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|x| (x["id"].clone(), sv(&x["email"])))
        .collect();
    let mut pushed = gtm_areas::outbound::sender::PushResult::default();
    let mut went = std::collections::HashSet::new();
    for (i, batch) in planned.chunks(BATCH).enumerate() {
        let target = if i == 0 {
            run.to_owned()
        } else {
            format!("{run}:{i}")
        };
        let here: std::collections::HashSet<&str> = batch.iter().map(|x| x.1.as_str()).collect();
        let now: Vec<_> = to_send
            .iter()
            .filter(|l| here.contains(l.email.as_str()))
            .cloned()
            .collect();
        let r = match goes::add_rest(db, company, snd, &campaign, &now, &target, &who, &what).await
        {
            Ok(r) => r,
            Err(x) if pushed.added > 0 => {
                return Err(format!(
                    "{} of {} people are in “{}” in Instantly, not started yet. {} Then press Send again for the rest",
                    pushed.added,
                    planned.len(),
                    js::slice(&cname, 40),
                    js::slice(&format!("{}.", x.to_string().trim_end_matches('.')), 110),
                ));
            }
            Err(x) => return Err(late(x)),
        };
        went.extend(
            batch
                .iter()
                .filter(|x| r.ids.contains_key(&x.1))
                .map(|x| sv(&x.0)),
        );
        pushed.added += r.added;
        for (a, b) in pushed.skipped.iter_mut().zip(r.skipped) {
            *a += b;
        }
    }
    goes::switch(db, company, snd, &campaign, true, None, &who, &what)
        .await
        .map_err(&late)?;
    // Started: each draft that went is marked sent (never twice); one Instantly refused stays approved and is said.
    mark_sent(db, company, &went, &cname).await?;
    let n = pushed.added;
    let theirs: usize = pushed.skipped.iter().sum();
    let count = |k: &str| js::to_number(&plan["skipped"][k]).max(0.) as usize;
    let skipped = skipped_line(
        count("noEmail"),
        count("alreadySent"),
        count("inThread"),
        theirs,
    );
    put_need_db(
        db,
        company,
        &json!({
            "id": format!("sent:{name}"), "agent": "outbound", "grp": "done",
            "title": format!("Sending: {n} {} · {cname}", if n == 1 { "email" } else { "emails" }),
            "sub": if skipped.is_empty() { "In your Instantly".to_owned() } else { format!("In your Instantly · {skipped}") },
            "source": plan["source"],
        }),
    )
    .await
    .map_err(e)?;
    goes::finished(db, company, run).await.map_err(e)?;
    Ok(Done {
        note: format!(
            "{}{n} {} to Instantly · {cname}{}",
            if resumed {
                "Finished the earlier send: "
            } else {
                ""
            },
            if n == 1 { "email" } else { "emails" },
            if !skipped.is_empty() {
                format!(" · {skipped}")
            } else {
                String::new()
            }
        ),
        cost_usd: 0.0,
        provider: Some("Instantly".into()),
        progress: json!({
            "campaign": { "id": campaign, "name": cname }, "added": n, "perDay": plan["perDay"],
            "inboxes": plan["boxes"],
            "skipped": { "noEmail": count("noEmail"), "alreadySent": count("alreadySent"), "inThread": count("inThread"), "inInstantly": theirs },
            "resumed": resumed,
        }),
    })
}
/// Who didn't go, in words.
fn skipped_line(no_email: usize, sent_before: usize, in_thread: usize, theirs: usize) -> String {
    [
        (no_email > 0).then(|| format!("{no_email} without an email")),
        (sent_before > 0).then(|| format!("{sent_before} already sent")),
        (in_thread > 0).then(|| format!("{in_thread} already in a reply thread")),
        (theirs > 0)
            .then(|| format!("{theirs} skipped by Instantly (block list or already there)")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(", ")
}
/// `toLocaleDateString("en-US", { month: "short", day: "numeric" })` in the server's own zone: "Dec 21".
fn local_day(t: chrono::DateTime<chrono::Local>) -> String {
    t.format("%b %-d").to_string()
}

// ---- outbound.pollReplies -------------------------------------------------------------------------------------------

/// The trigger words a reply's kind has (the app's REPLY_KINDS keys).
const REPLY_KINDS: &[&str] = &[
    "interested",
    "meeting",
    "more_info",
    "price",
    "wrong_person",
    "not_now",
    "no",
    "opt_out",
    "ooo",
    "left",
    "other",
];
static FREE: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::RegexBuilder::new(
        r"^(gmail|googlemail|yahoo|hotmail|outlook|live|icloud|me|aol|proton|protonmail|gmx|mail|yandex|zoho)\.",
    )
    .case_insensitive(true)
    .build()
    .expect("re")
});
/// A reply's text as a playbook reads it: no tags, no quoted thread, one line.
fn clean_text(t: &str) -> String {
    static TAG: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"<[^>]+>").expect("re"));
    static QUOTE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(?s)\n>.*$").expect("re"));
    static WROTE: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(?is)On [^\n\r]{5,80} wrote:.*$").expect("re"));
    static WS: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"\s+").expect("re"));
    let s = TAG.replace_all(t, " ");
    let s = QUOTE.replace(&s, "");
    let s = WROTE.replace(&s, "");
    let s = WS.replace_all(&s, " ");
    js::trim(&s).to_owned()
}
/// A reply came in (the app's `replyEvent` in `pipeline/b/triggers.ts`): kept as a trigger event, and the playbooks'
/// matcher queued when the company has a trigger on.
struct ReplyIn<'a> {
    app: &'a str,
    reference: &'a str,
    email: &'a str,
    name: &'a Value,
    company: &'a Value,
    intent: &'a str,
    text: &'a str,
}
async fn reply_event(ctx: &JobCtx<'_>, r: ReplyIn<'_>) -> Result<(), E> {
    let email = js::trim(r.email).to_lowercase();
    let host = email.split('@').nth(1).unwrap_or("").to_owned();
    let mut subject = Map::new();
    subject.insert("email".into(), json!(email));
    if js::truthy(r.name) {
        subject.insert("name".into(), r.name.clone());
    }
    if js::truthy(r.company) {
        subject.insert("company".into(), r.company.clone());
    }
    if !host.is_empty() && !FREE.is_match(&host) {
        subject.insert("domain".into(), json!(host));
    }
    let intent = if REPLY_KINDS.contains(&r.intent) {
        r.intent
    } else {
        "other"
    };
    let data =
        json!({ "subject": subject, "intent": intent, "text": clean_text(r.text), "app": r.app });
    sqlx::query("insert into trigger_events (company_id, kind, source, ref, data) values ($1::uuid, 'reply', $2, $3, $4::jsonb)")
        .bind(&ctx.company)
        .bind(r.app)
        .bind(r.reference)
        .bind(stringify(&data))
        .execute(db(ctx))
        .await
        .map_err(e)?;
    let on: Option<i32> = sqlx::query_scalar(
        "select 1 from agent_triggers where company_id = $1::uuid and enabled limit 1",
    )
    .bind(&ctx.company)
    .fetch_optional(db(ctx))
    .await
    .map_err(e)?;
    if on.is_some() {
        sqlx::query("select pipeline.queue_trigger_match($1::uuid)")
            .bind(&ctx.company)
            .execute(db(ctx))
            .await
            .map_err(e)?;
    }
    Ok(())
}

/// What `outbound.pollReplies` says when the company hasn't connected Instantly with its own key: nothing read.
pub(crate) const POLL_NO_KEY: &str = "Connect your Instantly first (Outbound › Settings › Connections, your own API key). Nothing was read";
/// Where the last read got to (`since` for the next one). The first read looks back this many days.
const REPLY_CURSOR: &str = "outbound.REPLY_CURSOR";
const FIRST_LOOK_DAYS: i64 = 7;

/// A reply's kind in the inbox's words (the reply records' labels); None for the ones nobody answers here
/// (out-of-office, left the company).
fn reply_label(intent: &str) -> Option<&'static str> {
    Some(match intent {
        "interested" => "Interested",
        "meeting" => "Meeting",
        "more_info" | "price" => "More info",
        "not_now" => "Not now",
        "wrong_person" => "Wrong person",
        "no" | "opt_out" => "No",
        "ooo" | "left" => return None,
        _ => "Needs a look",
    })
}

/// New replies in the company's own Instantly (the app's live branch of `outbound.pollReplies`): received emails since
/// the last read go into the reply inbox (`outbound_replies`, one per Instantly email id, so a second read adds
/// nothing), where each is sorted, drafted and acted on as the inbox always does (auto-replies and out-of-office are
/// closed there). Each reply the inbox hasn't shown yet (the 10-minute background read's too) becomes a reply record
/// for Outbound's screens, a "When a reply comes in" event, and a Work card when it's open. Reading costs nothing.
pub(crate) async fn poll_with(db: &gtm_db::PgPool, company: &str, source: &str) -> Result<Done, E> {
    use gtm_areas::outbound::{replies, sender::sender_for};
    if sender_for(db, company, "instantly")
        .await
        .map_err(e)?
        .is_none()
    {
        return Err(POLL_NO_KEY.into());
    }
    let iso = |t: chrono::DateTime<chrono::Utc>| t.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
    let started = chrono::Utc::now();
    let since = records::get(db, company, REPLY_CURSOR, "=")
        .await
        .map_err(e)?
        .and_then(|d| d["value"]["since"].as_str().map(str::to_owned))
        .unwrap_or_else(|| iso(started - chrono::Duration::days(FIRST_LOOK_DAYS)));
    let read = replies::intake(db, company, "instantly", &[], Some(&since))
        .await
        .map_err(e)?;
    // Next time from a little before this read started: an email Instantly stored late still comes in, once.
    records::put_one(
        db,
        company,
        "outbound",
        REPLY_CURSOR,
        json!({ "since": iso(started - chrono::Duration::minutes(5)) }),
    )
    .await
    .map_err(e)?;
    let shown: Vec<String> = records::of_kind(db, company, "outbound.REPLIES")
        .await
        .map_err(e)?
        .into_iter()
        .map(|r| r.key)
        .collect();
    let rows: Vec<Value> = sqlx::query_scalar(
        "select to_jsonb(r) from outbound_replies r where workspace_id::text = $1 and app = 'instantly'
            and received_at > now() - interval '30 days' order by received_at desc limit 200",
    )
    .bind(company)
    .fetch_all(db)
    .await
    .map_err(e)?;
    let mut add: Vec<(Rec, Value)> = vec![];
    for r in rows {
        let key = format!("in-{}", sv(&r["external_id"]));
        let intent = sv(&r["intent"]);
        let Some(label) = reply_label(&intent) else {
            continue;
        };
        if shown.contains(&key) || add.iter().any(|(a, _)| a.key == key) {
            continue;
        }
        let email = sv(&r["email"]);
        let name = Some(sv(&r["name"]))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| email.clone());
        let company_name = Some(sv(&r["company"]))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| email.split('@').nth(1).unwrap_or("").to_owned());
        let first = name.split(' ').next().unwrap_or("").to_owned();
        let draft = Some(sv(&r["draft"]))
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| format!("Hi {first},\n\nThanks for getting back to me. "));
        let v = json!({
            "id": key, "name": name, "company": company_name, "intent": label, "age": "just now",
            "text": clean_text(&sv(&r["body"])), "draft": draft,
        });
        add.push((
            Rec {
                key,
                doc: json!({ "value": v }),
                sort: -1 - add.len() as i32,
            },
            r,
        ));
    }
    let recs: Vec<Rec> = add.iter().map(|(a, _)| a.clone()).collect();
    records::put(db, company, "outbound", "outbound.REPLIES", &recs, false)
        .await
        .map_err(e)?;
    for (a, r) in &add {
        let v = &a.doc["value"];
        let opt = |k: &str| r[k].as_str().filter(|s| !s.is_empty());
        gtm_areas::b::triggers::reply_event(
            db,
            company,
            &gtm_areas::b::triggers::ReplyIn {
                app: "instantly",
                r#ref: &a.key,
                email: r["email"].as_str().unwrap_or(""),
                name: opt("name"),
                title: opt("title"),
                company: opt("company"),
                intent: r["intent"].as_str().unwrap_or("other"),
                text: r["body"].as_str(),
            },
        )
        .await
        .map_err(e)?;
        if r["status"] == "open" {
            put_need_db(db, company, &json!({
                "id": format!("reply:{}", a.key), "agent": "outbound", "grp": "needs", "urgent": "reply",
                "title": format!("Answer {} · {}", js::tpl(&v["name"]), js::tpl(&v["company"])),
                "sub": format!("{} · “{}”", js::tpl(&v["intent"]), js::slice(v["text"].as_str().unwrap_or(""), 60)),
                "primary": { "label": "Answer" }, "source": source,
            }))
            .await
            .map_err(e)?;
        }
    }
    let n = add.len();
    Ok(Done {
        note: format!(
            "{n} new {} from Instantly",
            if n == 1 { "reply" } else { "replies" }
        ),
        cost_usd: 0.0,
        provider: Some("Instantly".into()),
        progress: json!({ "read": read, "shown": n, "since": since }),
    })
}

async fn poll_replies(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let replies = values(ctx, "outbound.REPLIES").await?;
    let leads = values(ctx, "outbound.LEADS").await?;
    let sent: Vec<&Value> = values(ctx, "outbound.DRAFTS")
        .await?
        .iter()
        .filter(|d| d["state"].as_str() == Some("approved"))
        .filter_map(|d| leads.iter().find(|l| js_eq(l.get("name"), d.get("to"))))
        .filter(|l| js::truthy(&l["email"]))
        .collect();
    let fresh: Vec<(String, String)> = sent
        .iter()
        .filter(|l| !replies.iter().any(|r| js_eq(r.get("name"), l.get("name"))))
        .take(2)
        .map(|l| (js::string(&l["email"]), js::tpl(&l["name"])))
        .collect();
    // The recorded replies are the demo company's alone, and never in a live app: any other company reads its own
    // Instantly.
    if !demo_finder(&ctx.company, gtm_areas::outbound::wf::app_live()) {
        return poll_with(db(ctx), &ctx.company, &source(ctx)).await;
    }
    let (emails, request) = od::poll_replies(&fresh);
    let mut add: Vec<Rec> = vec![];
    for (i, m) in emails.iter().enumerate() {
        let Some(l) = leads
            .iter()
            .find(|x| x["email"].as_str() == Some(m.from.as_str()))
        else {
            return Err("Cannot read properties of undefined (reading 'name')".into());
        };
        let name = js::tpl(&l["name"]);
        let first = name.split(' ').next().unwrap_or("").to_owned();
        let key = format!("in-{}", m.id);
        let v = obj(vec![
            ("id", json!(key)),
            ("name", l["name"].clone()),
            ("company", l["company"].clone()),
            ("intent", json!(od::reply_intent(&m.text))),
            ("age", json!("just now")),
            ("text", json!(m.text)),
            (
                "draft",
                json!(format!("Hi {first},\n\nThanks for getting back to me. ")),
            ),
        ]);
        add.push(Rec {
            key,
            doc: json!({ "value": v }),
            sort: -1 - i as i32,
        });
    }
    // The app writes every reply in one statement and fails when two approved drafts go to the same person (the same
    // key twice). One reply per key here, the last one winning, so the run succeeds and each reply lands once.
    let add: Vec<Rec> = add
        .iter()
        .enumerate()
        .filter(|(i, a)| !add[i + 1..].iter().any(|b| b.key == a.key))
        .map(|(_, a)| a.clone())
        .collect();
    put(ctx, "outbound", "outbound.REPLIES", &add, false).await?;
    // Each one can start a playbook ("When a reply comes in").
    for a in &add {
        let v = &a.doc["value"];
        let l = leads.iter().find(|x| js_eq(x.get("name"), v.get("name")));
        if let Some(l) = l.filter(|l| js::truthy(&l["email"])) {
            let intent = match v["intent"].as_str() {
                Some("Interested") => "interested",
                Some("More info") => "more_info",
                Some("Not now") => "not_now",
                _ => "other",
            };
            reply_event(
                ctx,
                ReplyIn {
                    app: "outbound",
                    reference: &a.key,
                    email: &js::string(&l["email"]),
                    name: &l["name"],
                    company: &l["company"],
                    intent,
                    text: v["text"].as_str().unwrap_or(""),
                },
            )
            .await?;
        }
    }
    for a in &add {
        let v = &a.doc["value"];
        need(ctx, json!({
            "id": format!("reply:{}", a.key), "agent": "outbound", "grp": "needs", "urgent": "reply",
            "title": format!("Answer {} · {}", js::tpl(&v["name"]), js::tpl(&v["company"])),
            "sub": format!("{} · “{}”", js::tpl(&v["intent"]), js::slice(v["text"].as_str().unwrap_or(""), 60)),
            "primary": { "label": "Answer" }, "source": source(ctx),
        }))
        .await?;
    }
    let n = add.len();
    Ok(Done {
        note: format!(
            "{n} new {} (Instantly off: recorded answers)",
            if n == 1 { "reply" } else { "replies" }
        ),
        cost_usd: 0.0,
        provider: Some("Recorded answers".into()),
        progress: json!({ "request": request }),
    })
}

// ---- outbound.find ----------------------------------------------------------------------------------------------

async fn find(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let data = gtm_areas::outbound::providers_from_env();
    find_with(
        db(ctx),
        data.as_ref(),
        &ctx.company,
        &ctx.input,
        gtm_areas::outbound::wf::app_live(),
        &source(ctx),
    )
    .await
}

/// What `outbound.find` says when the company can't search for people yet. Nothing is called or charged.
pub(crate) const FIND_NOT_SET_UP: &str =
    "Set up a data key in Settings › Where data comes from first";

/// The saved ICP as the Find people screen's filters (`outbound::search::describe` reads them): titles, industries,
/// where, and the size band ("50–500 people").
pub(crate) fn icp_filters(icp: &Value, companies: bool) -> Value {
    let split = |k: &str| -> Vec<String> {
        js::tpl(&icp[k])
            .split([',', '·', ';', '\n'])
            .map(|x| js::trim(x).to_owned())
            .filter(|x| !x.is_empty())
            .collect()
    };
    let mut f = json!({
        "kind": if companies { "companies" } else { "people" },
        "titles": split("titles"),
        "industries": split("industry"),
        "locations": split("where"),
    });
    let nums: Vec<f64> = regex::Regex::new(r"\d[\d,]*")
        .expect("re")
        .find_iter(&js::tpl(&icp["size"]))
        .filter_map(|m| m.as_str().replace(',', "").parse().ok())
        .collect();
    if let Some(lo) = nums.first() {
        f["size_min"] = json!(lo);
        f["size_max"] = json!(nums.get(1).copied().unwrap_or(100_000.0));
    }
    f
}

/// The company's saved ICPs: Outbound's own, else the company profile's buyers (one source; Outbound's own list is an
/// override).
pub(crate) async fn saved_icps(db: &gtm_db::PgPool, company: &str) -> Result<Vec<Value>, E> {
    let icps: Vec<Value> = records::of_kind(db, company, "outbound.ICPS")
        .await
        .map_err(e)?
        .into_iter()
        .map(|r| r.doc.get("value").cloned().unwrap_or(Value::Null))
        .filter(js::truthy)
        .collect();
    if !icps.is_empty() {
        return Ok(icps);
    }
    let a = gtm_areas::b::profile::load_a(db, company).await;
    Ok(
        match gtm_areas::b::profile::profile_default(&a, "outbound.icps") {
            Some(Value::Array(v)) => v.into_iter().filter(js::truthy).collect(),
            _ => vec![],
        },
    )
}

/// A found row's name, company, domain and the key that makes it one person (or company); None without a name.
fn found_row(x: &Value, companies: bool) -> Option<(String, String, String, String)> {
    let s = |k: &str| js::trim(&sv(&x[k])).to_owned();
    let (name, co, domain) = (s("full_name"), s("company"), s("domain"));
    if (companies && co.is_empty() && domain.is_empty()) || (!companies && name.is_empty()) {
        return None;
    }
    let key = if companies {
        if domain.is_empty() {
            co.clone()
        } else {
            domain.clone()
        }
    } else {
        let li = s("linkedin");
        if li.is_empty() {
            format!("{name}|{domain}")
        } else {
            li
        }
    };
    Some((name, co, domain, key))
}

/// The most one people or company search gives back (the data source's own limit): more is read in further searches.
const FIND_PAGE: usize = 100;
/// Searches in a row that found nobody new before a big find stops.
const FIND_DRY: usize = 20;

/// People (or companies) matching the filters the person approved (`input.filters`), else the saved ICP → `outbound.FOUND`, with a Work card to save them. A real company (or
/// any company in a live app) searches through the data gateway on its own data key, as the Find people screen does:
/// every call and its spend recorded, nothing made up, and no data key means a plain refusal that calls and charges
/// nothing. Only the demo company outside a live app gets the recorded stand-in (`outbound_data::people_by_icp`).
pub(crate) async fn find_with(
    db: &gtm_db::PgPool,
    data: Option<&gtm_providers::Providers>,
    company: &str,
    input: &Value,
    live: bool,
    source: &str,
) -> Result<Done, E> {
    let limit = super::outbound::limit_of(input.get("limit").unwrap_or(&Value::Null))? as usize;
    let icps = saved_icps(db, company).await?;
    let want = input.get("icp").filter(|v| js::truthy(v));
    let filters = input.get("filters").filter(|f| f.is_object());
    let icp = match (want, filters) {
        (Some(id), _) if let Some(i) = icps.iter().find(|i| js_eq(i.get("id"), Some(id))) => {
            i.clone()
        }
        // Words turned into filters: they are who this is for.
        (_, Some(f)) => {
            let label = Some(sv(&input["name"]))
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| js::slice(&gtm_areas::outbound::search::describe(f), 80));
            json!({ "name": label, "titles": f["titles"].as_array().map(|a| a.iter().map(sv).collect::<Vec<_>>().join(", ")) })
        }
        // Never another ICP in its place: nothing is searched or charged.
        (Some(_), None) => {
            return Err("That isn't one of your saved ICPs, so nothing was searched. Ask again, or pick one in Outbound › ICPs".into());
        }
        (None, None) => icps
            .first()
            .cloned()
            .ok_or_else(|| "Save an ICP first (Outbound › ICPs)".to_owned())?,
    };
    let companies = input["mode"].as_str() == Some("companies");
    let icp_name = js::tpl(&icp["name"]);
    let demo = demo_finder(company, live);
    if !demo {
        let set_up = gtm_areas::outbound::wf::email_finding_ready(db, company)
            .await
            .map_err(e)?;
        if !may_find(set_up, live, data.is_some()) {
            return Err(FIND_NOT_SET_UP.into());
        }
    }
    let common = |v: Vec<(&str, Value)>| {
        let mut m = Map::new();
        for (k, x) in v {
            m.insert(k.into(), x);
        }
        m
    };
    let mut spent = 0.0;
    let mut stopped: Option<String> = None;
    let rows: Vec<Value> = if demo {
        if companies {
            od::companies_by_icp(&icp, limit)
                .into_iter()
                .enumerate()
                .map(|(i, c)| {
                    let key = if c.domain.is_empty() {
                        &c.name
                    } else {
                        &c.domain
                    };
                    let mut m = common(vec![
                        ("id", json!(format!("fc-{}-{i}", od::slug(key)))),
                        ("name", json!("")),
                        ("title", json!("")),
                        ("company", json!(c.name)),
                        ("domain", json!(c.domain)),
                        ("employees", js::jnum(c.employees)),
                        ("city", json!(c.city)),
                    ]);
                    tail(&mut m, &icp, &icp_name, false);
                    Value::Object(m)
                })
                .collect()
        } else {
            od::people_by_icp(&icp, limit)
                .into_iter()
                .enumerate()
                .map(|(i, p)| {
                    let mut m = common(vec![
                        ("id", json!(format!("fp-{}-{i}", od::slug(&p.name)))),
                        ("name", json!(p.name)),
                        ("title", json!(p.title)),
                        ("company", json!(p.company)),
                        ("domain", json!(p.domain)),
                        ("employees", json!(0)),
                        ("city", json!(p.city)),
                    ]);
                    tail(&mut m, &icp, &icp_name, !p.linkedin.is_empty());
                    Value::Object(m)
                })
                .collect()
        }
    } else {
        // What the card said is what is searched: the filters kept on it, else the saved ICP's.
        let f = filters
            .cloned()
            .unwrap_or_else(|| icp_filters(&icp, companies));
        let op = gtm_engine::registry::get_operation(if companies {
            "companies.find"
        } else {
            "people.find"
        })
        .map_err(e)?;
        let ws = uuid::Uuid::parse_str(company).map_err(e)?;
        let mut o = gtm_engine::data::CallOptions::new(ws);
        o.providers = data.cloned();
        o.column_key = Some("outbound_find".into());
        let price = limit as f64
            * if companies {
                od::PRICE_COMPANY
            } else {
                od::PRICE_PERSON
            };
        let slices = if limit > FIND_PAGE {
            gtm_areas::outbound::search::slices_of(&f)
        } else {
            vec![f.clone()]
        };
        let mut seen = std::collections::HashSet::new();
        let mut rows = vec![];
        let mut dry = 0;
        for (n, slice) in slices.iter().enumerate() {
            // Everyone asked for, nobody new any more, or the approved price used up.
            if rows.len() >= limit || dry >= FIND_DRY || (n > 0 && spent >= price - 1e-9) {
                break;
            }
            let ask = (limit - rows.len()).min(FIND_PAGE);
            let q = gtm_areas::outbound::search::describe(slice);
            let r = gtm_engine::data::call_operation(
                db,
                &op,
                &json!({ "q": q, "limit": ask }),
                &o,
                chrono::Utc::now(),
            )
            .await;
            let r = match r {
                Ok(r) => r.result,
                Err(x) if rows.is_empty() => return Err(e(x)),
                Err(x) => {
                    stopped = Some(e(x));
                    break;
                }
            };
            spent += r.cost_usd;
            if !matches!(r.kind.as_str(), "hit" | "miss") {
                let why = r.message.filter(|m| !m.trim().is_empty());
                // What was already found (and paid for) is kept; only a search that found nobody fails.
                if rows.is_empty() {
                    return Err(why.map_or_else(
                        || "The search didn't work this time. Try again.".to_owned(),
                        |m| format!("The search didn't work this time: {m}"),
                    ));
                }
                stopped = Some(why.unwrap_or_else(|| "the search stopped working".into()));
                break;
            }
            let data = r.data.unwrap_or(Value::Null);
            let got = data["rows"].as_array().cloned().unwrap_or_default();
            let before = rows.len();
            for x in &got {
                if let Some((name, co, domain, key)) = found_row(x, companies)
                    && rows.len() < limit
                    && seen.insert(key.to_lowercase())
                {
                    rows.push((x.clone(), name, co, domain, key));
                }
            }
            dry = if rows.len() > before { 0 } else { dry + 1 };
            // The whole search came back in one go: narrower ones can't add anyone.
            if n == 0
                && got.len() < ask
                && data["count"].as_f64().is_none_or(|c| c <= got.len() as f64)
            {
                break;
            }
        }
        rows.into_iter()
            .enumerate()
            .map(|(i, (x, name, co, domain, key))| {
                let s = |k: &str| js::trim(&sv(&x[k])).to_owned();
                let city = [s("location"), s("city"), s("country")]
                    .into_iter()
                    .find(|v| !v.is_empty())
                    .unwrap_or_default();
                let mut m = common(vec![
                    (
                        "id",
                        json!(format!(
                            "{}-{}-{i}",
                            if companies { "fc" } else { "fp" },
                            od::slug(&key)
                        )),
                    ),
                    ("name", json!(if companies { String::new() } else { name })),
                    (
                        "title",
                        json!(if companies { String::new() } else { s("title") }),
                    ),
                    ("company", json!(co)),
                    ("domain", json!(domain)),
                    (
                        "employees",
                        if companies && x["employees"].is_number() {
                            x["employees"].clone()
                        } else {
                            json!(0)
                        },
                    ),
                    ("city", json!(city)),
                ]);
                tail(
                    &mut m,
                    &icp,
                    &icp_name,
                    !companies && !s("linkedin").is_empty(),
                );
                m.insert("linkedinUrl".into(), json!(s("linkedin")));
                Value::Object(m)
            })
            .collect()
    };
    records::put(
        db,
        company,
        "outbound",
        "outbound.FOUND",
        &listed(&rows, |v| js::string(&v["id"])),
        true,
    )
    .await
    .map_err(e)?;
    let what = if companies { "companies" } else { "people" };
    let sub = if demo {
        let price = if companies {
            od::PRICE_COMPANY
        } else {
            od::PRICE_PERSON
        };
        format!(
            "Save them to a list, or change the filters · {} to save",
            money(rows.len() as f64 * price)
        )
    } else {
        format!(
            "Save them to a list, or change the filters · search cost {}",
            money(spent)
        )
    };
    put_need_db(db, company, &json!({
        "id": "outbound:found", "agent": "outbound", "grp": "needs", "title": format!("{} {what} match {icp_name}", rows.len()),
        "sub": sub, "primary": { "label": "Save to a new list" }, "source": source,
    }))
    .await
    .map_err(e)?;
    let mut note = format!("{} {what} match {icp_name}", rows.len());
    if limit > FIND_PAGE && rows.len() < limit {
        note = format!("{note} (you asked for {limit})");
    }
    if let Some(why) = stopped {
        note = format!("{note}. It stopped early: {why}");
    }
    Ok(Done {
        note,
        cost_usd: spent,
        provider: Some(if demo {
            "Recorded answers".into()
        } else {
            if companies {
                "Company search"
            } else {
                "People search"
            }
            .into()
        }),
        progress: obj(vec![
            ("found", json!(rows.len())),
            ("icp", icp["name"].clone()),
        ]),
    })
}
/// The columns every found row starts with, after who it is.
fn tail(m: &mut Map<String, Value>, icp: &Value, icp_name: &str, linkedin: bool) {
    for (k, v) in [
        ("email", json!("")),
        ("emailState", json!("none")),
        ("fit", json!("Good")),
        ("fitWhy", json!(format!("Matches {icp_name}"))),
        ("tech", json!("")),
        ("techState", json!("notrun")),
        ("firstLine", json!("")),
        ("lineState", json!("notrun")),
        ("hiring", json!("")),
        ("segment", icp["name"].clone()),
        ("linkedin", json!(linkedin)),
    ] {
        if !v.is_null() {
            m.insert(k.into(), v);
        }
    }
}

// ---- LinkedIn -------------------------------------------------------------------------------------------------------

/// A real company's LinkedIn and newsletter live in its `gtm` document (the screens' planner and issues, the same
/// one `social_post_save` writes); the demo company's in records. True for a real company.
fn live_store(ctx: &JobCtx<'_>) -> bool {
    !gtm_areas::b::frame_company::stand_in_ok(&ctx.company, gtm_areas::outbound::wf::app_live())
}

/// Change the company's `gtm` document with its version (an open screen takes the newer copy). Retries a lost race.
pub(crate) async fn edit_gtm<R>(
    db: &gtm_db::PgPool,
    company: &str,
    by: &str,
    mut change: impl FnMut(&mut Value) -> R,
) -> Result<R, E> {
    for _ in 0..6 {
        let row: Option<(Value, i32)> = sqlx::query_as(
            "select doc, version from company_state where company_id = $1 and key = 'gtm'",
        )
        .bind(company)
        .fetch_optional(db)
        .await
        .map_err(e)?;
        let (mut doc, version) = row.unwrap_or((json!({}), 0));
        if !doc.is_object() {
            doc = json!({});
        }
        for (k, list) in [("social", "posts"), ("newsletter", "issues")] {
            if !doc[k].is_object() {
                doc[k] = json!({});
            }
            if !doc[k][list].is_array() {
                doc[k][list] = json!([]);
            }
        }
        let out = change(&mut doc);
        // Fenced inside a chat tool call: a stopped run or a lost lease saves nothing, and the save carries the call's
        // applied mark.
        let mut tx = db.begin().await.map_err(e)?;
        gtm_areas::b::runs::owned_in(&mut tx).await.map_err(e)?;
        let saved: Option<i32> = if version == 0 {
            sqlx::query_scalar(
                "insert into company_state (company_id, key, doc, version, updated_by) values ($1, 'gtm', $2::jsonb, 1, $3)
                 on conflict (company_id, key) do nothing returning version",
            )
            .bind(company)
            .bind(&doc)
            .bind(by)
            .fetch_optional(&mut *tx)
            .await
            .map_err(e)?
        } else {
            sqlx::query_scalar(
                "update company_state set doc = $2::jsonb, version = version + 1, updated_at = now(), updated_by = $4
                 where company_id = $1 and key = 'gtm' and version = $3 returning version",
            )
            .bind(company)
            .bind(&doc)
            .bind(version)
            .bind(by)
            .fetch_optional(&mut *tx)
            .await
            .map_err(e)?
        };
        if saved.is_some() {
            tx.commit().await.map_err(e)?;
            return Ok(out);
        }
    }
    Err("Your workspace was busy · try again".into())
}

fn now_iso() -> String {
    chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}

/// A post the person's AI wrote in a chat, kept as a draft for review in LinkedIn's posts (the live planner; nothing is
/// scheduled or posted), with its "Draft ready" item in Work. Its id (`/agent/linkedin?open=post:<id>`) and whether an
/// earlier draft was continued.
///
/// The same post written again is continued in place: the post whose id is
/// given, else one still waiting for review with the same title (`same_title`, as Drafts), gets the new text, its earlier
/// ones kept (`previous`, `revisions`). "write the open source post again, shorter" made a second post and the AI asked the person to
/// discard one. A new post only when the person asked for one (`fresh`).
#[allow(clippy::too_many_arguments)]
pub(crate) async fn save_linkedin_draft(
    db: &gtm_db::PgPool,
    company: &str,
    title: &str,
    text: &str,
    source: &str,
    fresh: bool,
    want: Option<&str>,
    run: Option<(String, i32)>,
) -> Result<(String, bool), E> {
    let want = want.filter(|_| !fresh);
    // The plan run a post was written for: its pictures go on it, and the next run writes its own post.
    let of_run = |p: &mut Value| {
        if let Some((plan, round)) = &run {
            p["plan"] = json!(plan);
            p["round"] = json!(round);
        }
    };
    let other_run = |p: &Value| {
        run.as_ref()
            .is_some_and(|(plan, round)| p["plan"] == json!(plan) && p["round"] != json!(round))
    };
    let (pid, continued) = edit_gtm(db, company, "linkedin", |g| {
        // The same text again (a Continue after Stop redoing the save): the post already waiting for review, once.
        let same = g["social"]["posts"].as_array().and_then(|a| {
            a.iter().find(|p| {
                p["state"] == "review" && p["text"].as_str().map(js::trim) == Some(js::trim(text))
            })
        });
        if let Some(p) = same {
            return Ok((js::string(&p["id"]), false));
        }
        if let Some(id) = want {
            let state = g["social"]["posts"]
                .as_array()
                .and_then(|a| a.iter().find(|p| p["id"] == id))
                .map(|p| sv(&p["state"]));
            match state.as_deref() {
                Some("review" | "planned") => {}
                Some(s) => {
                    return Err(format!(
                        "That post is no longer waiting for review ({s}), so it wasn't changed: save without an id to keep this as a new one"
                    ));
                }
                None => {
                    return Err("No post has that id: save without an id to keep this as a new one".into());
                }
            }
        }
        if !fresh
            && let Some(p) = g["social"]["posts"].as_array_mut().and_then(|a| {
                a.iter_mut().rev().find(|p| match want {
                    Some(id) => p["id"] == id,
                    None => {
                        p["state"] == "review"
                            && !other_run(p)
                            && super::chat_tools::same_title(
                                p["title"].as_str().unwrap_or(""),
                                title,
                            )
                    }
                })
            })
        {
            let n = p["revision"].as_i64().unwrap_or(1);
            let previous =
                json!({ "title": p["title"], "text": p["text"], "at": now_iso(), "revision": n });
            p["revisions"] = super::chat_tools::revisions_with(p, &previous);
            p["previous"] = previous;
            p["revision"] = json!(n + 1);
            p["state"] = json!("review");
            p["title"] = json!(js::slice(title, super::chat_tools::TITLE_MAX));
            p["text"] = json!(js::trim(text));
            of_run(p);
            if let Some(log) = p["log"].as_array_mut() {
                log.push(json!({ "at": now_iso(), "text": "Rewritten by Your AI · waiting for your review" }));
            }
            return Ok((js::string(&p["id"]), true));
        }
        let mut post = planner_post(g, title, js::trim(text), "text", "review", "Your AI");
        of_run(&mut post);
        let id = js::string(&post["id"]);
        if let Some(a) = g["social"]["posts"].as_array_mut() {
            a.push(post);
        }
        Ok((id, false))
    })
    .await??;
    put_need_db(db, company, &json!({
        "id": format!("linkedin:draft:{pid}"), "agent": "linkedin", "grp": "needs", "title": format!("Draft ready: {}", js::slice(title, 70)),
        "sub": "Read it, edit, then approve and schedule", "primary": { "label": "Open the draft", "open": format!("post:{pid}") }, "source": source,
    }))
    .await
    .map_err(e)?;
    Ok((pid, continued))
}

/// A LinkedIn post for the live planner, waiting for the person's review (nothing is scheduled or posted).
fn planner_post(g: &Value, title: &str, text: &str, kind: &str, state: &str, from: &str) -> Value {
    let account = "profile";
    json!({
        "id": crate::api::mcp_tools::uid(), "title": js::slice(title, super::chat_tools::TITLE_MAX), "angle": "ai", "from": from, "pillar": from,
        "kind": kind, "account": account, "text": text, "state": state,
        "slot": crate::api::mcp_tools::gtm::next_slot(g, account), "flags": [],
        "log": [{ "at": now_iso(), "text": if state == "review" { format!("Written by {from} · waiting for your review") } else { format!("Planned by {from}") } }],
    })
}

/// The planner's time on `date` for this account: its own times for that weekday (else 9:00), the first one free and still to
/// come, else the next free hour. The clock is `next_slot`'s.
fn slot_on(g: &Value, account: &str, date: chrono::NaiveDate) -> String {
    use chrono::Datelike;
    let list = |k: &str| g["social"][k].as_array().cloned().unwrap_or_default();
    let taken: Vec<String> = list("posts")
        .iter()
        .filter(|p| p["state"] != "skipped" && p["state"] != "posted")
        .map(|p| sv(&p["slot"]))
        .collect();
    let day = u64::from(date.weekday().num_days_from_sunday());
    let mut times: Vec<(i64, i64)> = list("slots")
        .iter()
        .filter(|s| s["account"] == account && s["day"].as_u64() == Some(day))
        .map(|s| {
            let t = sv(&s["time"]);
            let mut hm = t.split(':').map(|x| x.parse::<i64>().unwrap_or(0));
            (hm.next().unwrap_or(9), hm.next().unwrap_or(0))
        })
        .collect();
    times.sort_unstable();
    if times.is_empty() {
        times.push((9, 0));
    }
    times.extend((times[0].0 + 1..24).map(|h| (h, 0)));
    let now = chrono::Utc::now();
    let base = date.and_time(chrono::NaiveTime::MIN).and_utc();
    let at = |(h, m): (i64, i64)| base + chrono::Duration::minutes((h + 5) * 60 + m);
    let iso = |t: chrono::DateTime<chrono::Utc>| t.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string();
    times
        .iter()
        .map(|t| at(*t))
        .filter(|t| *t > now)
        .map(iso)
        .find(|t| !taken.contains(t))
        // A full day: still that day, a minute after the last one there.
        .unwrap_or_else(|| {
            let mut t = at((23, 1)).max(now + chrono::Duration::minutes(5));
            while taken.contains(&iso(t)) {
                t += chrono::Duration::minutes(1);
            }
            iso(t)
        })
}

/// A job's date (YYYY-MM-DD) as its action kept it.
fn input_day(ctx: &JobCtx<'_>, k: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(ctx.input[k].as_str()?, "%Y-%m-%d").ok()
}

/// The days a plan may use: from `from` (never before today) to `to`, both counted; a week when only one is said.
fn plan_days(
    from: Option<chrono::NaiveDate>,
    to: Option<chrono::NaiveDate>,
    today: chrono::NaiveDate,
) -> Result<Option<Vec<chrono::NaiveDate>>, E> {
    let week = chrono::Duration::days(6);
    let (from, to) = match (from, to) {
        (None, None) => return Ok(None),
        (Some(f), Some(t)) => (f, t),
        (Some(f), None) => (f, f + week),
        (None, Some(t)) => (today, t),
    };
    if to < from {
        return Err(format!("{to} is before {from}: check the dates"));
    }
    if to < today {
        return Err(format!("{to} has passed: pick days from today on"));
    }
    Ok(Some(
        from.max(today)
            .iter_days()
            .take_while(|d| *d <= to)
            .take(366)
            .collect(),
    ))
}

const DAY: [&str; 5] = ["Mon", "Tue", "Wed", "Thu", "Fri"];
/// Next week's Monday to Friday, "Dec 28" … (the server's own zone).
fn next_week_dates() -> Vec<String> {
    use chrono::Datelike;
    let d = chrono::Local::now();
    let wd = i64::from(d.weekday().num_days_from_sunday());
    let to_mon = match (8 - wd) % 7 {
        0 => 7,
        x => x,
    };
    (0..5)
        .map(|i| local_day(d + chrono::Duration::days(to_mon + i)))
        .collect()
}

async fn plan_week(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let c = company(ctx).await?;
    // The voice the LinkedIn screens keep (sent with the ask), else the older set-up form's.
    let voice = match ctx.input.get("voice").filter(|v| !v.is_null()) {
        Some(v) => Some(v.clone()),
        None => match one(ctx, "setup.linkedin.voice").await? {
            Some(v) => Some(v),
            None => gtm_areas::b::profile::profile_default(
                &gtm_areas::b::profile::load_a(db(ctx), &ctx.company).await,
                "linkedin.voice",
            ),
        },
    };
    let voice_text = stringify(
        voice
            .as_ref()
            .filter(|v| !v.is_null())
            .unwrap_or(&json!("plain")),
    );
    // What the person said: what about, how many, which days. Nothing said: 5 posts, next week.
    let about = sv(&ctx.input["about"]);
    let want = ctx.input["count"].as_u64().map_or(5, |n| n as usize);
    let days = plan_days(
        input_day(ctx, "from"),
        input_day(ctx, "to"),
        chrono::Local::now().date_naive(),
    )?;
    let asked = !about.is_empty() || ctx.input["count"].is_u64() || days.is_some();
    let (system, prompt) = if asked {
        let when = days.as_ref().map_or_else(
            || "Plan Monday to Friday of next week.".to_owned(),
            |d| {
                format!(
                    "They go out between {} and {}, both days counted: give each post its date in that range.",
                    d[0],
                    d[d.len() - 1]
                )
            },
        );
        (
            format!(
                "You plan a B2B company's LinkedIn posts. Answer only with a JSON array of exactly {want} posts: {{date (YYYY-MM-DD), day (Mon to Sun), format (Text|Picture|Carousel|Poll), title, why}}."
            ),
            format!(
                "Company: {}. {} Voice: {voice_text}. {when}",
                c.name,
                if about.is_empty() {
                    format!("Topic: {}.", c.topic)
                } else {
                    format!("What the person asked for, which every post is about: {about}.")
                }
            ),
        )
    } else {
        (
            "You plan a B2B company's LinkedIn week. Answer only with a JSON array of 5 posts: {day, format (Text|Picture|Carousel|Poll), title, why}.".to_owned(),
            format!(
                "Company: {}. Topic: {}. Voice: {voice_text}. Plan Monday to Friday.",
                c.name, c.topic
            ),
        )
    };
    let text = ask(
        ctx,
        &system,
        &prompt,
        "low",
        2000.max(want as u32 * 250),
        "linkedin_week",
        vec![("company", c.name.clone()), ("topic", c.topic.clone())],
    )
    .await?;
    let dates = next_week_dates();
    let mut posts = vec![];
    // The day each post goes out, when days were asked for.
    let mut on: Vec<chrono::NaiveDate> = vec![];
    for (i, p) in json_list(&text).iter().take(want).enumerate() {
        let day = field(p, "day")?;
        let format = field(p, "format")?;
        let title = sv(field(p, "title")?);
        let why = sv(field(p, "why")?);
        let format = if ["Text", "Picture", "Carousel", "Poll"].contains(&js::tpl(format).as_str())
        {
            format.clone()
        } else {
            json!("Text")
        };
        if title.is_empty() {
            continue;
        }
        let (day, date) = match &days {
            // The date the AI gave, when it is one of the days asked for; else spread over them.
            Some(d) => {
                let date = chrono::NaiveDate::parse_from_str(&sv(field(p, "date")?), "%Y-%m-%d")
                    .ok()
                    .filter(|x| d.contains(x))
                    .unwrap_or(d[(i * d.len() / want).min(d.len() - 1)]);
                on.push(date);
                (
                    json!(date.format("%a").to_string()),
                    date.format("%b %-d").to_string(),
                )
            }
            None => (
                if day.is_null() {
                    json!(DAY[i % 5])
                } else {
                    day.clone()
                },
                dates[i % 5].clone(),
            ),
        };
        posts.push(json!({
            "id": format!("w-{i}"), "day": day, "date": date,
            "time": "8:30 AM", "who": "page", "format": format, "title": title, "status": "Planned", "why": why,
        }));
    }
    if posts.is_empty() {
        return Err("The AI's plan came back empty · try again".into());
    }
    // "3 posts planned for Dec 28 to Jan 3", and said when the AI came back with fewer than asked.
    let planned = |n: usize| {
        let mut t = match &days {
            Some(d) => format!(
                "{n} {} planned for {} to {}",
                if n == 1 { "post" } else { "posts" },
                d[0].format("%b %-d"),
                d[d.len() - 1].format("%b %-d")
            ),
            None => format!("Next week planned: {n} posts"),
        };
        if asked && n < want {
            t = format!("{t} (you asked for {want})");
        }
        t
    };
    if live_store(ctx) {
        // The live planner: each idea a planned post on its own free slot, written only when the person says so.
        let n = edit_gtm(db(ctx), &ctx.company, "linkedin", |g| {
            let mut n = 0;
            for (i, p) in posts.iter().enumerate() {
                let kind = match p["format"].as_str() {
                    Some("Picture") => "image",
                    Some("Carousel") => "carousel",
                    Some("Poll") => "poll",
                    _ => "text",
                };
                let mut post = planner_post(g, &sv(&p["title"]), "", kind, "planned", "Your AI");
                post["angle"] = json!(sv(&p["why"]));
                if let Some(d) = on.get(i) {
                    post["slot"] = json!(slot_on(g, "profile", *d));
                }
                if let Some(a) = g["social"]["posts"].as_array_mut() {
                    a.push(post);
                    n += 1;
                }
            }
            n
        })
        .await?;
        need(ctx, json!({
            "id": "linkedin:week-planned", "agent": "linkedin", "grp": "needs", "title": planned(n),
            "sub": "Check the plan, then approve each post", "primary": { "label": "Review the week" }, "source": source(ctx),
        }))
        .await?;
        return Ok(Done {
            note: format!("{} · in LinkedIn › Week", planned(n)),
            cost_usd: 0.0,
            provider: Some(ai_note().into()),
            progress: json!({}),
        });
    }
    put(
        ctx,
        "linkedin",
        "linkedin.WEEK",
        &listed(&posts, |v| js::string(&v["id"])),
        true,
    )
    .await?;
    need(ctx, json!({
        "id": "linkedin:week-planned", "agent": "linkedin", "grp": "needs", "title": planned(posts.len()),
        "sub": "Check the plan, then approve each post", "primary": { "label": "Review the week" }, "source": source(ctx),
    }))
    .await?;
    Ok(Done {
        note: planned(posts.len()),
        cost_usd: 0.0,
        provider: Some(ai_note().into()),
        progress: json!({}),
    })
}

/// The chat a post was asked for in, as its agent read it: only the person's own, and nothing they asked to forget.
async fn post_chat(ctx: &JobCtx<'_>) -> String {
    let (Some(chat), Some(user)) = (ctx.input["fromChat"].as_str(), ctx.user.as_deref()) else {
        return String::new();
    };
    match gtm_areas::b::chat_store::may_use(db(ctx), &ctx.company, chat, user).await {
        Ok(true) => gtm_areas::b::memory::session_seed(db(ctx), &ctx.company, chat)
            .await
            .unwrap_or_default(),
        _ => String::new(),
    }
}

async fn write_post(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let c = company(ctx).await?;
    let week = values(ctx, "linkedin.WEEK").await?;
    let post = week
        .iter()
        .find(|p| js_eq(p.get("id"), ctx.input.get("id")));
    let brief = post
        .and_then(|p| p.get("title"))
        .filter(|v| !v.is_null())
        .or_else(|| ctx.input.get("about").filter(|v| !v.is_null()))
        .map_or_else(|| format!("A post about {}", c.topic), js::string);
    // Its name in the lists: the brief's first line, short. The writer gets all of it.
    let title = {
        let line = js::trim(
            brief
                .lines()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("Post"),
        )
        .to_owned();
        let short = js::slice(&line, 100);
        if short.len() < line.len() {
            format!("{}…", short.trim_end())
        } else {
            short
        }
    };
    let known = gtm_areas::b::profile::chat_line(db(ctx), &ctx.company).await;
    let chat = post_chat(ctx).await;
    let mut prompt = format!("Company: {}. Post: {brief}", c.name);
    if !known.is_empty() {
        prompt = format!("{prompt}\n\nWhat we know about the company:\n{known}");
    }
    if !chat.is_empty() {
        prompt = format!(
            "{prompt}\n\nThe chat this was asked in, for what they already said they want (use what bears on this post, ignore the rest):\n{chat}"
        );
    }
    let text = ask(
        ctx,
        "You write one LinkedIn post for a B2B company. Follow what the person asked for. Unless they asked otherwise: plain, short lines, under 1,300 characters, no hashtags. LinkedIn takes at most 3,000 characters. Answer with the post alone.",
        &prompt,
        "medium",
        2500,
        "linkedin_post",
        vec![
            ("title", title.clone()),
            ("company", c.name.clone()),
            ("topic", c.topic.clone()),
        ],
    )
    .await?;
    if live_store(ctx) {
        // The live planner: a draft waiting for review in LinkedIn's posts (the screen's own list), never scheduled.
        let pid = edit_gtm(db(ctx), &ctx.company, "linkedin", |g| {
            let post = planner_post(g, &title, js::trim(&text), "text", "review", "Your AI");
            let id = js::string(&post["id"]);
            if let Some(a) = g["social"]["posts"].as_array_mut() {
                a.push(post);
            }
            id
        })
        .await?;
        need(ctx, json!({
            "id": format!("linkedin:draft:{pid}"), "agent": "linkedin", "grp": "needs", "title": format!("Draft ready: {title}"),
            "sub": "Read it, edit, then approve and schedule", "primary": { "label": "Open the draft" }, "source": source(ctx),
        }))
        .await?;
        return Ok(Done {
            note: format!("Draft ready: {title} · in LinkedIn › Posts for your review"),
            cost_usd: 0.0,
            provider: Some(ai_note().into()),
            progress: json!({ "postId": pid }),
        });
    }
    let id = post
        .and_then(|p| p.get("id"))
        .filter(|v| !v.is_null())
        .map_or_else(
            || format!("new-{}", radix36(chrono::Utc::now().timestamp_millis())),
            js::string,
        );
    // Post texts are one record, by post id (the same one the post editor saves).
    let was = one(ctx, "linkedin.POST_TEXT").await?.unwrap_or(Value::Null);
    let doc = spread_with(&was, vec![(id.as_str(), json!(text))]);
    put(
        ctx,
        "linkedin",
        "linkedin.POST_TEXT",
        &[Rec {
            key: "=".into(),
            doc: json!({ "value": doc }),
            sort: 0,
        }],
        false,
    )
    .await?;
    need(ctx, json!({
        "id": format!("linkedin:draft:{id}"), "agent": "linkedin", "grp": "needs", "title": format!("Draft ready: {title}"),
        "sub": "Read it, edit, then approve and schedule", "primary": { "label": "Open the draft" }, "source": source(ctx),
    }))
    .await?;
    Ok(Done {
        note: format!("Draft ready: {title}"),
        cost_usd: 0.0,
        provider: Some(ai_note().into()),
        progress: json!({}),
    })
}
fn radix36(mut n: i64) -> String {
    const D: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = vec![];
    while n > 0 {
        out.push(D[(n % 36) as usize]);
        n /= 36;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// Post the scheduled posts, as the person (or the company page) each is for. Posting is off here: each is a dry run
/// that keeps the request it would send.
///
/// Unlike the app (which leaves a post "Scheduled", so every run posts it again), a post is marked once it's done: a
/// real post becomes "Posted" (the LinkedIn screens' word for it), and a dry run keeps "Scheduled" (the screens have no
/// state for "would have posted") with `dryRunAt`, the time of the dry run, so the next run skips it.
async fn publish_due(ctx: &JobCtx<'_>) -> Result<Done, E> {
    if live_for("connections") {
        return Err("Posting to LinkedIn isn't on in this version yet".into());
    }
    let dry = true;
    let week = recs(ctx, "linkedin.WEEK").await?;
    let due: Vec<(&Rec, &Value)> = week
        .iter()
        .map(|r| (r, r.doc.get("value").unwrap_or(&Value::Null)))
        .filter(|(_, p)| p["status"].as_str() == Some("Scheduled") && p.get("dryRunAt").is_none())
        .collect();
    let mut requests = vec![];
    for (r, p) in &due {
        let author = if p["who"].as_str() == Some("page") {
            let page = values(ctx, "linkedin.PAGE_URN")
                .await?
                .into_iter()
                .next()
                .unwrap_or(Value::Null);
            if js::truthy(&page) {
                page
            } else {
                json!("urn:li:organization:<company page>")
            }
        } else {
            json!("urn:li:person:<connected member>")
        };
        let Some(title) = p["title"].as_str() else {
            return Err("p.title.slice is not a function".into());
        };
        requests.push(od::composio_execute(
            od::LINKEDIN_POST,
            &ctx.company,
            json!({ "author": author, "commentary": js::slice(title, 3000), "visibility": "PUBLIC", "lifecycleState": "PUBLISHED" }),
        ));
        need(ctx, json!({
            "id": format!("posted:{}", js::tpl(&p["id"])), "agent": "linkedin", "grp": "done",
            "title": format!("Ready to post (dry run): {title}"), "sub": "Posting is off: nothing went to LinkedIn", "source": source(ctx),
        }))
        .await?;
        let mark = if dry {
            ("dryRunAt", json!(gtm_areas::b::now_iso()))
        } else {
            ("status", json!("Posted"))
        };
        let done = Rec {
            key: r.key.clone(),
            doc: json!({ "value": spread_with(p, vec![mark]) }),
            sort: r.sort,
        };
        put(ctx, "linkedin", "linkedin.WEEK", &[done], false).await?;
    }
    let n = due.len();
    Ok(Done {
        note: if n == 0 {
            "No posts due".into()
        } else {
            format!(
                "Dry run: {n} {} to LinkedIn",
                if n == 1 { "post" } else { "posts" }
            )
        },
        cost_usd: 0.0,
        provider: Some("Dry run".into()),
        progress: json!({ "requests": requests }),
    })
}

// ---- Newsletter -------------------------------------------------------------------------------------------------

/// Which issue a plan goes into: the one named (`which`: its id or number); the same ask again (a retry); an issue
/// planned in the app with nothing in it yet; with no topic asked, the next one waiting for its plan. None: a new issue,
/// so several asked for at once are each their own.
fn issue_to_plan(
    issues: &Value,
    which: &str,
    about: &str,
    day: Option<&str>,
) -> Result<Option<usize>, E> {
    let all = issues.as_array().map_or(&[][..], Vec::as_slice);
    let main = |x: &Value| x["nl"].as_str().is_none_or(|v| v == "main");
    if !which.is_empty() {
        let no = which.trim_start_matches('#').trim();
        let i = all
            .iter()
            .position(|x| x["id"] == which)
            .or_else(|| {
                all.iter()
                    .position(|x| main(x) && js::string(&x["no"]) == no)
            })
            .or_else(|| all.iter().position(|x| js::string(&x["no"]) == no))
            .ok_or_else(|| format!("There's no newsletter issue “{which}”"))?;
        return match all[i]["state"].as_str() {
            Some("sent") => Err(format!("Issue #{no} was already sent: plan a new one")),
            Some("scheduled") => Err(format!(
                "Issue #{no} is approved and scheduled: unschedule it on its page first, then plan it again"
            )),
            _ => Ok(Some(i)),
        };
    }
    let open = |f: &dyn Fn(&Value) -> bool| {
        all.iter()
            .position(|x| x["state"] == "plan" && main(x) && f(x))
    };
    // A day saved as a full time (before 27 Dec) starts with its day.
    let same_day = |x: &Value| {
        let at = sv(&x["sendAt"]);
        day.is_none_or(|d| at.is_empty() || at.starts_with(d))
    };
    let empty = |x: &Value| {
        !js::truthy(&x["plan"]["lead"]) && x["plan"]["items"].as_array().is_none_or(Vec::is_empty)
    };
    Ok(
        open(&|x| !about.is_empty() && x["plan"]["about"] == about && same_day(x))
            .or_else(|| open(&empty))
            .or_else(|| open(&|x| about.is_empty() && same_day(x))),
    )
}

async fn newsletter_plan(ctx: &JobCtx<'_>) -> Result<Done, E> {
    let c = company(ctx).await?;
    let about = sv(&ctx.input["about"]);
    let count = ctx.input["items"].as_u64();
    let date = input_day(ctx, "date");
    if let Some(d) = date.filter(|d| *d < chrono::Local::now().date_naive()) {
        return Err(format!("{d} has passed: pick a day from today on"));
    }
    let time = sv(&ctx.input["time"]);
    let which = sv(&ctx.input["issue"]);
    let day = date.map(|d| d.to_string());
    // Planning one issue again: what's in it now goes with the ask, so only what was asked changes.
    let now_in = if which.is_empty() || !live_store(ctx) {
        String::new()
    } else {
        let list: Option<Value> = sqlx::query_scalar(
            "select doc->'newsletter'->'issues' from company_state where company_id = $1 and key = 'gtm'",
        )
        .bind(&ctx.company)
        .fetch_optional(db(ctx))
        .await
        .map_err(e)?
        .flatten();
        let list = list.unwrap_or(Value::Null);
        let i = issue_to_plan(&list, &which, &about, day.as_deref())?;
        i.map(|i| {
            let p = &list[i]["plan"];
            format!(
                " The issue's plan now: {}. Keep every part of it the ask doesn't change.",
                json!({ "lead": p["lead"], "items": p["items"], "asked before": p["about"] })
            )
        })
        .unwrap_or_default()
    };
    let text = ask(
        ctx,
        &format!(
            "You plan a B2B newsletter issue. Answer only with a JSON array of {} items: {{t (the item), src (where it comes from), lead (true for the lead item)}}.",
            count.map_or_else(|| "3–5".to_owned(), |n| format!("exactly {n}"))
        ),
        &if about.is_empty() {
            format!("Company: {}. Topic: {}.{now_in}", c.name, c.topic)
        } else {
            format!(
                "Company: {}. What the person asked for, which the issue is about: {about}. The lead item is on it.{now_in}",
                c.name
            )
        },
        "low",
        1500.max(count.unwrap_or(0) as u32 * 150),
        "newsletter_plan",
        vec![("company", c.name.clone()), ("topic", c.topic.clone())],
    )
    .await?;
    let mut items = vec![];
    for (i, x) in json_list(&text)
        .iter()
        .take(count.map_or(usize::MAX, |n| n as usize))
        .enumerate()
    {
        let t = sv(field(x, "t")?);
        let src = sv(field(x, "src")?);
        let lead = js::truthy(field(x, "lead")?);
        if t.is_empty() {
            continue;
        }
        let mut m = json!({ "id": format!("n-{i}"), "t": t, "src": src, "on": true });
        if lead {
            m["lead"] = json!(true);
        }
        items.push(m);
    }
    if live_store(ctx) && !items.is_empty() {
        // The live newsletter: the next issue's plan in Newsletter › Issues (the open planned issue, else a new one),
        // for the person to pick what goes in. Nothing is written or sent.
        let lead = items
            .iter()
            .find(|i| js::truthy(&i["lead"]))
            .or_else(|| items.first())
            .map(|i| sv(&i["t"]))
            .unwrap_or_default();
        let rest: Vec<Value> = items
            .iter()
            .map(|i| sv(&i["t"]))
            .filter(|t| *t != lead)
            .map(Value::from)
            .collect();
        let issue = edit_gtm(db(ctx), &ctx.company, "newsletter", |g| {
            let n = &g["newsletter"];
            let i = match issue_to_plan(&n["issues"], &which, &about, day.as_deref())? {
                Some(i) => i,
                None => {
                    let no = n["issues"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|x| x["no"].as_f64())
                        .fold(0.0, f64::max)
                        + 1.0;
                    let s = |v: &Value| if v.is_null() { json!("") } else { v.clone() };
                    let count = if n["tool"]["count"].is_null() { json!(0) } else { n["tool"]["count"].clone() };
                    let issue = json!({ "id": crate::api::mcp_tools::uid(), "no": no as i64, "subject": "", "preview": "", "subjectOptions": [],
                        "to": { "segment": "Everyone", "count": count }, "from": { "name": s(&n["fromName"]), "email": s(&n["fromEmail"]) },
                        "sendAt": "", "state": "plan", "plan": { "lead": "", "items": [], "cta": "" }, "blocks": [], "flags": [], "log": [] });
                    let list = g["newsletter"]["issues"].as_array_mut();
                    match list {
                        Some(l) => {
                            l.push(issue);
                            l.len() - 1
                        }
                        None => return Err("The issue couldn't be saved: try again".to_owned()),
                    }
                }
            };
            let x = &mut g["newsletter"]["issues"][i];
            // A plan it already had is kept, not lost.
            if js::truthy(&x["plan"]["lead"]) || x["plan"]["items"].as_array().is_some_and(|a| !a.is_empty()) {
                x["previousPlan"] = x["plan"].clone();
            }
            x["plan"]["lead"] = json!(lead);
            x["plan"]["items"] = json!(rest);
            if !about.is_empty() {
                // A change asked for later goes after the first brief, which the writer still follows.
                let before = sv(&x["plan"]["about"]);
                x["plan"]["about"] = if before.is_empty() || before == about || which.is_empty() {
                    json!(about)
                } else {
                    json!(format!("{before}\n\nThen: {about}"))
                };
            }
            // An issue already written goes back to its plan, to be checked and written again.
            x["state"] = json!("plan");
            // The day only (the screen and the send add the hour), and the hour when the person said one.
            if let Some(d) = &day {
                x["sendAt"] = json!(d);
            }
            if !time.is_empty() {
                x["sendTime"] = json!(time);
            }
            if !x["log"].is_array() {
                x["log"] = json!([]);
            }
            if let Some(l) = x["log"].as_array_mut() {
                l.insert(0, json!({ "at": now_iso(), "text": "Planned by your AI · pick what goes in" }));
            }
            Ok((js::string(&x["id"]), js::string(&x["no"])))
        })
        .await??;
        // Each issue its own line and link: several can be planned at once.
        let (id, no) = issue;
        let planned = format!("Issue #{no} planned: {} items", items.len());
        need(ctx, json!({
            "id": format!("newsletter:plan:{id}"), "agent": "newsletter", "grp": "needs", "title": planned,
            "sub": "Check the plan, then write the issue", "primary": { "label": "Open the plan", "open": format!("issue:{id}") }, "source": source(ctx),
        }))
        .await?;
        return Ok(Done {
            note: format!("{planned} · in Newsletter › Issues"),
            cost_usd: 0.0,
            provider: Some(ai_note().into()),
            progress: json!({ "issueId": id, "chatLine": format!("Done: {planned}. [Open the plan](/agent/newsletter?open=issue:{id})") }),
        });
    }
    put(
        ctx,
        "newsletter",
        "newsletter.PLAN_ITEMS",
        &listed(&items, |v| js::string(&v["id"])),
        true,
    )
    .await?;
    need(ctx, json!({
        "id": "newsletter:plan", "agent": "newsletter", "grp": "needs", "title": format!("Next issue planned: {} items", items.len()),
        "sub": "Check the plan, then write the issue", "primary": { "label": "Open the plan" }, "source": source(ctx),
    }))
    .await?;
    Ok(Done {
        note: format!("Next issue planned: {} items", items.len()),
        cost_usd: 0.0,
        provider: Some(ai_note().into()),
        progress: json!({}),
    })
}

/// Send the next issue through the company's email tool (Mailchimp through Composio): a dry run here.
async fn newsletter_send(ctx: &JobCtx<'_>) -> Result<Done, E> {
    refuse_real(
        &ctx.company,
        "Newsletter › Issues (an issue goes into your own Mailchimp or Kit from its page)",
    )?;
    if live_for("connections") {
        return Err("Sending through Mailchimp isn't on in this version yet".into());
    }
    let nl = values(ctx, "newsletter.NL").await?.into_iter().next();
    let items = values(ctx, "newsletter.PLAN_ITEMS").await?;
    let lead = items
        .iter()
        .find(|i| js::truthy(&i["lead"]))
        .or_else(|| items.first())
        .map(|i| i["t"].clone())
        .filter(|t| !t.is_null())
        .unwrap_or_else(|| json!("This issue"));
    let Some(nl) = nl else {
        return Err("Set up the newsletter first".into());
    };
    let list = if nl["listId"].is_null() {
        nl["list"].clone()
    } else {
        nl["listId"].clone()
    };
    let mut args = obj(vec![
        ("type", json!("regular")),
        ("recipients__list__id", list),
        ("settings__subject__line", lead.clone()),
        ("settings__title", lead.clone()),
        ("settings__from__name", nl["name"].clone()),
    ]);
    if js::truthy(&nl["replyTo"]) {
        args["settings__reply__to"] = nl["replyTo"].clone();
    }
    let create = od::composio_execute(od::MAILCHIMP_CREATE, &ctx.company, args);
    let send_it = od::composio_execute(
        od::MAILCHIMP_SEND,
        &ctx.company,
        json!({ "campaign_id": "dry-run" }),
    );
    let lead = js::tpl(&lead);
    need(ctx, json!({
        "id": "newsletter:next", "agent": "newsletter", "grp": "done", "title": format!("Ready to send (dry run): {lead}"),
        "sub": format!("Sending is off: nothing went to {}", js::tpl(&nl["tool"])), "source": source(ctx),
    }))
    .await?;
    let size = match &nl["size"] {
        Value::Null => {
            return Err("Cannot read properties of undefined (reading 'toLocaleString')".into());
        }
        v @ Value::Number(_) => js::locale(js::to_number(v)),
        v => js::string(v),
    };
    Ok(Done {
        note: format!("Dry run: the issue to {size} subscribers"),
        cost_usd: 0.0,
        provider: Some("Dry run".into()),
        progress: json!({ "requests": [create, send_it] }),
    })
}

// ---- PR -----------------------------------------------------------------------------------------------------------

async fn find_ideas(ctx: &JobCtx<'_>) -> Result<Done, E> {
    if refuse_real(&ctx.company, "PR › Story ideas").is_err() {
        return live_ideas(ctx).await;
    }
    let c = company(ctx).await?;
    let topics = if c.topics.is_empty() {
        c.topic.clone()
    } else {
        c.topics.join(", ")
    };
    let text = ask(
        ctx,
        "You find press story ideas for a B2B company. Answer only with a JSON array of 3: {headline, why, angle}.",
        &format!("Company: {}. Topics: {topics}.", c.name),
        "low",
        1500,
        "pr_ideas",
        vec![("company", c.name.clone()), ("topic", c.topic.clone())],
    )
    .await?;
    let mut ideas = vec![];
    for (i, x) in json_list(&text).iter().enumerate() {
        let headline = sv(field(x, "headline")?);
        let why = sv(field(x, "why")?);
        let angle = sv(field(x, "angle")?);
        if headline.is_empty() {
            continue;
        }
        ideas.push(json!({ "id": format!("ai-{i}"), "headline": headline, "why": why, "angle": angle, "fresh": "Today", "source": "", "outlet": "" }));
    }
    put(
        ctx,
        "pr",
        "pr.IDEAS",
        &listed(&ideas, |v| js::string(&v["id"])),
        true,
    )
    .await?;
    need(ctx, json!({
        "id": "pr:ideas", "agent": "pr", "grp": "needs", "title": format!("{} story ideas for {}", ideas.len(), c.topic),
        "sub": "Pick one to pitch", "primary": { "label": "Open ideas" }, "source": source(ctx),
    }))
    .await?;
    Ok(Done {
        note: format!("{} story ideas", ideas.len()),
        cost_usd: 0.0,
        provider: Some(ai_note().into()),
        progress: json!({}),
    })
}

/// A real company's story ideas: the same news scan as PR › Story ideas (paid, once a day; the person said yes).
async fn live_ideas(ctx: &JobCtx<'_>) -> Result<Done, E> {
    use gtm_areas::pr::angles;
    let user = ctx.user.as_deref().unwrap_or("ai");
    let (status, found) = angles::scan_angles(&ctx.api.pr, &ctx.company, user)
        .await
        .map_err(e)?;
    let said = angles::scan_message(status, found);
    match status {
        "done" | "today" => Ok(Done {
            note: format!("{said} · in PR › Story ideas"),
            cost_usd: 0.0,
            provider: None,
            progress: json!({ "found": found }),
        }),
        "no_topics" => Err("Add your PR topics in PR › Settings first".into()),
        _ => Err(said),
    }
}

/// A real company's journalists: the same byline search as PR › Journalists, for the topic asked about.
async fn live_journalists(ctx: &JobCtx<'_>) -> Result<Done, E> {
    use gtm_areas::pr::journalists;
    let topic = js::trim(ctx.input["topic"].as_str().unwrap_or("")).to_owned();
    if topic.chars().count() < 3 {
        return Err("Say what topic the journalists should cover".into());
    }
    let user = ctx.user.as_deref().unwrap_or("ai");
    let (status, found) = journalists::search_journalists(&ctx.api.pr, &ctx.company, user, &topic)
        .await
        .map_err(e)?;
    if status != "done" {
        return Err(if status == "out_of_credits" {
            "Not enough in your wallet · add money in Settings › Plan & usage".into()
        } else {
            "The news couldn't be read this time · nothing was charged · try again in a few minutes"
                .into()
        });
    }
    let names: Vec<String> = found
        .iter()
        .take(5)
        .map(|j| format!("{} ({})", js::string(&j["name"]), js::string(&j["outlet"])))
        .collect();
    Ok(Done {
        note: if found.is_empty() {
            format!("No bylines found for “{topic}” · try a broader topic")
        } else {
            format!(
                "{} journalist{} wrote about “{topic}” lately: {} · in PR › Journalists",
                found.len(),
                if found.len() == 1 { "" } else { "s" },
                names.join(", ")
            )
        },
        cost_usd: 0.0,
        provider: None,
        progress: json!({ "found": found.len() }),
    })
}

async fn find_journalists(ctx: &JobCtx<'_>) -> Result<Done, E> {
    if refuse_real(&ctx.company, "PR › Journalists").is_err() {
        return live_journalists(ctx).await;
    }
    let c = company(ctx).await?;
    let topics: Vec<String> = if c.topics.is_empty() {
        vec![c.topic.clone()]
    } else {
        c.topics.clone()
    }
    .into_iter()
    .take(3)
    .collect();
    let mut seen: Vec<(String, Value)> = vec![];
    for t in &topics {
        for a in od::news(t) {
            if !a.author.is_empty() && !seen.iter().any(|(k, _)| *k == a.author) {
                let row = json!({
                    "id": format!("j-{}", od::slug(&a.author)), "name": a.author, "outlet": a.outlet, "beat": t,
                    "latest": a.title, "latestDate": a.date, "email": "not looked", "photo": "", "lists": [],
                });
                seen.push((a.author.clone(), row));
            }
        }
    }
    let rows: Vec<Value> = seen.into_iter().map(|(_, v)| v).collect();
    put(
        ctx,
        "pr",
        "pr.JOURNALISTS",
        &listed(&rows, |v| js::string(&v["id"])),
        false,
    )
    .await?;
    need(ctx, json!({
        "id": "pr:journalists", "agent": "pr", "grp": "needs", "title": format!("{} journalists write about {}", rows.len(), topics.join(", ")),
        "sub": "Pick who to pitch; find their emails when you're ready", "primary": { "label": "Open journalists" }, "source": source(ctx),
    }))
    .await?;
    Ok(Done {
        note: format!("{} journalists found", rows.len()),
        cost_usd: 0.0,
        provider: Some("Recorded answers".into()),
        progress: json!({}),
    })
}

async fn find_podcasts(ctx: &JobCtx<'_>) -> Result<Done, E> {
    refuse_real(&ctx.company, "PR › Podcasts")?;
    let c = company(ctx).await?;
    let shows = od::podcasts(&c.topic)
        .ok_or_else(|| "Cannot read properties of undefined (reading 'toUpperCase')".to_owned())?;
    let rows: Vec<Value> = shows
        .iter()
        .enumerate()
        .map(|(i, s)| json!({ "id": format!("pd-{}-{i}", od::slug(&s.show)), "show": s.show, "host": s.host, "eps": 0, "fit": "Check", "note": s.episode, "email": "not looked" }))
        .collect();
    put(
        ctx,
        "pr",
        "pr.PODCASTS",
        &listed(&rows, |v| js::string(&v["id"])),
        false,
    )
    .await?;
    need(ctx, json!({
        "id": "pr:podcasts", "agent": "pr", "grp": "needs", "title": format!("{} podcasts about {}", rows.len(), c.topic),
        "sub": "Pick the shows to pitch as a guest", "primary": { "label": "Open podcasts" }, "source": source(ctx),
    }))
    .await?;
    Ok(Done {
        note: format!("{} podcasts found", rows.len()),
        cost_usd: 0.0,
        provider: Some("Recorded answers".into()),
        progress: json!({}),
    })
}

/// Look for new coverage: nothing new beyond what's saved while data calls are off.
async fn check_coverage(ctx: &JobCtx<'_>) -> Result<Done, E> {
    refuse_real(&ctx.company, "PR › Coverage")?;
    let coverage = values(ctx, "pr.COVERAGE").await?;
    let sub = match coverage.first() {
        Some(c) if js::truthy(c) => format!(
            "Latest: {} · {}",
            js::tpl(&c["outlet"]),
            js::tpl(&c["date"])
        ),
        _ => "No coverage yet".into(),
    };
    need(ctx, json!({
        "id": "pr:coverage-check", "agent": "pr", "grp": "done", "title": "Coverage checked: no new mentions",
        "sub": sub, "source": source(ctx),
    }))
    .await?;
    Ok(Done {
        note: "Coverage checked: no new mentions".into(),
        cost_usd: 0.0,
        provider: Some("Recorded answers".into()),
        progress: json!({}),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_the_list_in_an_answer() {
        assert_eq!(
            json_list("Here:\n```json\n[{\"a\":1}]\n```"),
            vec![json!({ "a": 1 })]
        );
        assert!(json_list("no list").is_empty());
        assert!(json_list("[not json]").is_empty());
    }
    #[test]
    fn cleans_reply_text() {
        assert_eq!(
            clean_text("<p>Yes,  please</p>\n> old\nquoted"),
            "Yes, please"
        );
        assert_eq!(clean_text("Sure. On Mon, Dec 1 Bob wrote: hi"), "Sure.");
    }
    #[test]
    fn made_up_emails_never_when_live() {
        let demo = gtm_areas::b::frame_company::DEMO_COMPANY_ID;
        assert!(demo_finder(demo, false), "the demo store, app not live");
        assert!(
            !demo_finder(demo, true),
            "live: even the demo company goes to the real waterfall"
        );
        assert!(
            !demo_finder("00000000-0000-4000-8000-0000000000c1", false),
            "a real company never"
        );
        assert!(may_find(true, true, true));
        assert!(!may_find(true, true, false), "live on samples: refused");
        assert!(!may_find(false, false, true), "nothing set up: refused");
        assert!(may_find(true, false, false), "samples outside a live app");
    }
    #[test]
    fn next_week_is_five_weekdays() {
        assert_eq!(next_week_dates().len(), 5);
    }
}
