//! A chat message answered by the person's own Claude Code / Codex on the desktop: ONE CLI run per message that does
//! its own tool loop over our chat tools, served here as an MCP endpoint (`/api/b/chat-mcp`) for that run only (a
//! token minted for the run, gone when it ends; 127.0.0.1). The CLI keeps the chat as its own session (resumed on the
//! next message, so earlier tool results stay with it); its built-in tools are all off. A tool that sends or spends
//! doesn't run: it shows an Approve card, as in the step loop. The server keeps the API-key path's own loop
//! (`chat_tools::turn`) for when there is no CLI.
use super::added_tools;
use super::chat_tools::{self, At, Out, Used};
use super::{Cx, runner::JobCtx};
use crate::api::Api;
use axum::{
    Json,
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use gtm_areas::b::CompanySession;
use gtm_areas::b::facts::Fact;
use gtm_areas::b::runs;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

/// What a run's token may do: this company, as this person, for this agent and this ask.
pub struct Grant {
    pub company: String,
    pub user: String,
    pub agent: String,
    pub agent_name: String,
    pub ask: String,
    pub ask_job: String,
    /// The first Approve card a tool asked for in this run.
    pub asked: Mutex<Option<Out>>,
    /// The job's lease fence when the run started: a tool call is refused once the job was stopped or handed on.
    pub fence: Option<i64>,
    /// Whose tool calls these are for replay: the job itself, or for a Continue the job it carries on (its
    /// `continueOf`), so a Continue gets the stopped run's saved results instead of doing the work again.
    pub replay_root: String,
}

static GRANTS: LazyLock<Mutex<HashMap<String, Arc<Grant>>>> = LazyLock::new(Mutex::default);

/// The token's life: taken off when dropped.
pub struct Minted {
    pub token: String,
    pub grant: Arc<Grant>,
}
impl Drop for Minted {
    fn drop(&mut self) {
        if let Ok(mut m) = GRANTS.lock() {
            m.remove(&self.token);
        }
    }
}

pub fn mint(g: Grant) -> Minted {
    let token = format!(
        "run_{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    let grant = Arc::new(g);
    if let Ok(mut m) = GRANTS.lock() {
        m.insert(token.clone(), grant.clone());
    }
    Minted { token, grant }
}

pub(crate) fn grant_of(h: &HeaderMap) -> Option<Arc<Grant>> {
    let t = h
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")?;
    GRANTS.lock().ok()?.get(t).cloned()
}

fn text(t: String) -> Value {
    json!({ "content": [{ "type": "text", "text": t }] })
}
fn fail(t: &str) -> Value {
    json!({ "content": [{ "type": "text", "text": t }], "isError": true })
}

fn tools(agent: &str, company: &str) -> Value {
    let mut out: Vec<Value> = chat_tools::for_company(agent, company)
        .into_iter()
        .map(|t| {
            let how = match t.kind {
                chat_tools::Kind::Read => "Looks only.",
                chat_tools::Kind::Do => "Does it now.",
                chat_tools::Kind::Ask => "Asks first: shows the person an Approve card and waits; nothing runs until their yes.",
            };
            json!({ "name": t.name, "description": format!("{} {how} Arguments: {}", t.about, t.args),
                    "inputSchema": chat_tools::input_schema(t) })
        })
        .collect();
    // Claude Code's permission prompts come here: anything that isn't one of our tools is refused.
    out.push(json!({ "name": "approve", "description": "Permission check for tools outside this app (always refused).",
        "inputSchema": { "type": "object", "properties": { "tool_name": { "type": "string" }, "input": { "type": "object" } }, "additionalProperties": true } }));
    json!(out)
}

/// The same value with every object's keys in order (so equal arguments hash the same).
fn canonical(v: &Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            Value::Object(
                keys.into_iter()
                    .map(|k| (k.clone(), canonical(&m[k])))
                    .collect(),
            )
        }
        Value::Array(a) => Value::Array(a.iter().map(canonical).collect()),
        x => x.clone(),
    }
}

/// A tool call's lasting key: this job, this tool, these arguments.
fn call_key(job: &str, name: &str, args: &Value) -> String {
    use sha2::{Digest, Sha256};
    let h = Sha256::digest(format!("{job}\n{name}\n{}", canonical(args)).as_bytes());
    h.iter().map(|b| format!("{b:02x}")).collect()
}

/// Is the job still running under this run's fence, and not asked to stop? (No fence: not inside a run, e.g. a test.)
async fn still_ours(db: &gtm_db::PgPool, job: &str, fence: Option<i64>) -> bool {
    let Some(f) = fence else { return true };
    sqlx::query_scalar::<_, bool>(
        "select exists (select 1 from jobs where id::text = $1 and state = 'running' and lease_fence = $2
            and not coalesce((progress->>'stopAsked')::boolean, false))",
    )
    .bind(job)
    .bind(f)
    .fetch_one(db)
    .await
    .unwrap_or(false)
}

/// Resolves once the run no longer holds its job (Stop asked, lease handed on): the tool's handler is dropped then,
/// so a handler waiting on the AI or the network never writes after it (its writes also check, in their transaction).
async fn lost(db: &gtm_db::PgPool, job: &str, fence: Option<i64>) {
    if fence.is_none() {
        return std::future::pending().await;
    }
    loop {
        tokio::time::sleep(Duration::from_millis(150)).await;
        if !still_ours(db, job, fence).await {
            return;
        }
    }
}

/// One lock per reservation key in this process: identical calls here run one after the other (the second then finds
/// the first's result), for the whole of reserving and running.
type KeyLock = Arc<tokio::sync::Mutex<()>>;
static KEY_LOCKS: LazyLock<Mutex<HashMap<String, KeyLock>>> = LazyLock::new(Mutex::default);

/// This process's hold on a reservation key, however the call ends (a dropped request too).
struct Held {
    key: String,
    lock: KeyLock,
    _guard: tokio::sync::OwnedMutexGuard<()>,
}
impl Drop for Held {
    fn drop(&mut self) {
        // The map's copy and this one: nobody else waits for it.
        if Arc::strong_count(&self.lock) <= 2
            && let Ok(mut m) = KEY_LOCKS.lock()
        {
            m.remove(&self.key);
        }
    }
}

async fn hold(key: &str) -> Held {
    let lock = KEY_LOCKS
        .lock()
        .map(|mut m| m.entry(key.to_owned()).or_default().clone())
        .unwrap_or_default();
    let guard = lock.clone().lock_owned().await;
    Held {
        key: key.to_owned(),
        lock,
        _guard: guard,
    }
}

/// What reserving a tool call came to.
enum Reserved {
    /// Ours to run.
    Run(Held),
    /// Done before (a retry, a Continue, the identical call beside it): its saved result.
    Replay(Value),
    /// A run that died part way had already changed something, and its result was never saved: not done again.
    Unknown,
    /// Couldn't be reserved (the database): nothing was done.
    Failed(String),
}

/// How long an identical call waits for the one running beside it.
const WAIT_FOR_TWIN: Duration = Duration::from_secs(15 * 60);

/// Reserve a tool call before it runs: one `started` row per key. Taken already: wait for the call running it (here,
/// or in another live launch) and replay its result; one a dead run left behind is run again only if it changed
/// nothing (`applied_at` is set in the same transaction as the work's first change), else reported truthfully.
async fn reserve(db: &gtm_db::PgPool, key: &str, g: &Grant, tool: &str) -> Reserved {
    let me = super::runs::owner();
    let begun = std::time::Instant::now();
    // Nobody else in this process runs this key while we hold it.
    let held = hold(key).await;
    loop {
        let won = sqlx::query_scalar::<_, String>(
            "insert into chat_tool_calls (key, company_id, job_id, tool, result, state, holder)
             values ($1, $2::uuid, $3::uuid, $4, null, 'started', $5) on conflict (key) do nothing returning key",
        )
        .bind(key)
        .bind(&g.company)
        .bind(&g.ask_job)
        .bind(tool)
        .bind(me)
        .fetch_optional(db)
        .await;
        match won {
            Err(e) => return Reserved::Failed(e.to_string()),
            Ok(Some(_)) => return Reserved::Run(held),
            Ok(None) => {}
        }
        type Row = (String, Option<Value>, bool, Option<String>, bool);
        let row: Result<Option<Row>, _> = sqlx::query_as(
            "select c.state, c.result, c.applied_at is not null, c.holder,
                    exists (select 1 from jobs j where j.id = c.job_id and j.state = 'running' and j.lease_owner = c.holder
                              and j.lease_expires_at > now())
               from chat_tool_calls c where c.key = $1",
        )
        .bind(key)
        .fetch_optional(db)
        .await;
        let (state, result, applied, holder, holder_live) = match row {
            Err(e) => return Reserved::Failed(e.to_string()),
            Ok(None) => continue, // taken off in between (a stopped call that changed nothing): try again
            Ok(Some(r)) => r,
        };
        if state == "done" {
            return Reserved::Replay(result.unwrap_or_else(|| json!(null)));
        }
        // Started here and not held (we hold the key): left by a call that ended without finishing. Started by
        // another live launch: it is running there.
        let running = holder.as_deref() != Some(me) && holder_live;
        if running {
            if begun.elapsed() > WAIT_FOR_TWIN {
                return Reserved::Failed("the same call is still running".into());
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        }
        if applied {
            return Reserved::Unknown;
        }
        // Left by a run that died before changing anything: ours now (one taker).
        let took = sqlx::query(
            "update chat_tool_calls set holder = $2, job_id = $3::uuid, at = now()
              where key = $1 and state = 'started' and applied_at is null and holder is not distinct from $4",
        )
        .bind(key)
        .bind(me)
        .bind(&g.ask_job)
        .bind(&holder)
        .execute(db)
        .await;
        match took {
            Err(e) => return Reserved::Failed(e.to_string()),
            Ok(r) if r.rows_affected() == 1 => return Reserved::Run(held),
            Ok(_) => {}
        }
    }
}

/// A saved tool result for a replay, every text in it filtered of notes forgotten since it was saved. Can't check: an
/// error that says so, never the raw result.
async fn replayed(db: &gtm_db::PgPool, co: &str, v: Value) -> Value {
    filtered(db, co, v).await.unwrap_or_else(|()| {
        fail(
            "This was done earlier in this answer; its result couldn't be shown again just now. Don't do it again.",
        )
    })
}

/// Every text in a tool result without what the person asked to forget (`memory::scrub`, the one forget filter;
/// a test run), for a saved memory result shown again. Fresh results are clean where they are read (the `company`
/// and `search_chat` tools). `Err`: the forgotten notes couldn't be read.
async fn filtered(db: &gtm_db::PgPool, co: &str, v: Value) -> Result<Value, ()> {
    fn walk(gone: &[Fact], v: Value) -> Value {
        match v {
            // A result is often JSON in a text: filtered inside, so it stays JSON.
            Value::String(s) => match serde_json::from_str::<Value>(&s) {
                Ok(j @ (Value::Object(_) | Value::Array(_))) => {
                    Value::String(walk(gone, j).to_string())
                }
                _ => Value::String(gtm_areas::b::memory::scrub(gone, &s)),
            },
            Value::Array(a) => Value::Array(a.into_iter().map(|x| walk(gone, x)).collect()),
            Value::Object(m) => {
                Value::Object(m.into_iter().map(|(k, x)| (k, walk(gone, x))).collect())
            }
            x => x,
        }
    }
    match gtm_areas::b::memory::forgotten_facts(db, co).await {
        Ok(gone) if gone.is_empty() => Ok(v),
        Ok(gone) => Ok(walk(&gone, v)),
        Err(_) => Err(()),
    }
}

/// Test-only fault injection at the tool-call boundaries (`GTM_FAULT=<point>` in a test child process): the process
/// ends right there, as a crash or a power cut would.
fn fault(point: &str) {
    if cfg!(debug_assertions) && std::env::var("GTM_FAULT").as_deref() == Ok(point) {
        std::process::abort();
    }
}

pub(crate) async fn call(api: &Api, g: &Grant, name: &str, args: &Value) -> Value {
    if name == "approve" {
        return text(
            json!({ "behavior": "deny", "message": "Only this app's own tools can be used here." })
                .to_string(),
        );
    }
    if name.starts_with("t_") {
        return call_added(api, g, name, args).await;
    }
    // Only what this agent is offered in this company (tools/list).
    let Some(tool) = chat_tools::for_company(&g.agent, &g.company)
        .into_iter()
        .find(|t| t.name == name)
    else {
        return fail("That tool isn't available here");
    };
    // In the types the schema says (a list sent as JSON text, a number as a string).
    let args = &chat_tools::coerce_args(tool, args);
    // Stopped, or the job was handed to another run (its lease ran out): nothing more is done for this one.
    if !still_ours(&api.db, &g.ask_job, g.fence).await {
        return fail("This answer was stopped: nothing was done");
    }
    // Work a tool does at once: reserved before it runs, done once per job (and per Continue of it), whatever retries
    // or identical calls follow.
    let root = if g.replay_root.len() == 36 {
        g.replay_root.as_str()
    } else {
        g.ask_job.as_str()
    };
    let once =
        (tool.kind == chat_tools::Kind::Do && root.len() == 36).then(|| call_key(root, name, args));
    let mut held = None;
    if let Some(k) = &once {
        match reserve(&api.db, k, g, name).await {
            Reserved::Run(h) => {
                fault("tool-after-reserve");
                held = Some(h);
            }
            // A saved memory result goes back in without anything forgotten since.
            Reserved::Replay(v) if matches!(name, "remember" | "forget") => {
                return replayed(&api.db, &g.company, v).await;
            }
            Reserved::Replay(v) => return v,
            Reserved::Unknown => {
                return fail(
                    "This was started earlier in this answer, but the app stopped before it could record the outcome, so it \
                     may have gone through. It was not done again. Tell the person it may have gone through and to check \
                     (Work, or the screen it changes) before asking for it again.",
                );
            }
            Reserved::Failed(e) => {
                return fail(&format!(
                    "That couldn't start ({}): nothing was done. Try again in a moment.",
                    super::public_message(&e)
                ));
            }
        }
    }
    let Ok(Some((user, role))) = super::runner::person(&api.db, &json!(g.user), &g.company).await
    else {
        release(&api.db, once.as_deref()).await;
        return fail("No access to this company");
    };
    let s = CompanySession {
        user,
        company_id: g.company.clone(),
        role,
        session_id: None,
    };
    let h = chat_tools::local_headers();
    let cx = Cx { api, s: &s, h: &h };
    let at = At {
        api,
        company: &g.company,
        user: &g.user,
        agent: &g.agent,
        agent_name: &g.agent_name,
        ask: &g.ask,
        said: "",
        background: "",
        write_in: "",
        ask_job: Some(&g.ask_job),
        team: false,
    };
    // "_offset": reading on in a long result (the cut says where).
    let offset = args["_offset"]
        .as_u64()
        .map_or(0, |o| usize::try_from(o).unwrap_or(0));
    let mut args = args.clone();
    if let Some(m) = args.as_object_mut() {
        m.remove("_offset");
    }
    // The handler runs under the run's guard (every write it makes checks the run still holds the job, in the write's
    // own transaction) and is dropped the moment Stop is asked or the lease moves on.
    let guard = gtm_areas::b::runs::Guard {
        job: g.ask_job.clone(),
        fence: g.fence,
        op: once.clone(),
    };
    let work = gtm_areas::b::runs::guarded(
        guard,
        chat_tools::WHOLE.scope(true, Box::pin(chat_tools::use_tool(&at, &cx, name, &args))),
    );
    let used = tokio::select! {
        u = work => u,
        () = lost(&api.db, &g.ask_job, g.fence) => {
            let changed = release(&api.db, once.as_deref()).await;
            drop(held);
            return fail(if changed {
                "This answer was stopped while that was running: what it had already saved stays, nothing more was done. Say so."
            } else {
                "This answer was stopped while that was running: nothing was done."
            });
        }
    };
    match used {
        // An attached picture goes as a picture (never its base64 as text, which would be cut).
        Used::Got(v) if name == "attachment" && v["picture"].is_string() => {
            let label = text(json!({ "name": v["name"], "picture": "shown below" }).to_string());
            let mut out = filtered(&api.db, &g.company, label)
                .await
                .unwrap_or_else(|()| text("The attached picture".into()));
            if let Some(c) = out["content"].as_array_mut() {
                c.push(json!({ "type": "image", "data": v["picture"], "mimeType": v["mime"] }));
            }
            out
        }
        Used::Got(v) => {
            let out = text(chat_tools::whole(&v, offset));
            // What the run read of the company's site, kept on its answer: a price "from the site" can be checked
            // against the text the AI actually saw in this run.
            if matches!(name, "site_page" | "search_site") && g.ask_job.len() == 36 {
                let _ = sqlx::query(
                    "update jobs set progress = jsonb_set(coalesce(progress, '{}'::jsonb), '{reads}',
                        coalesce(progress->'reads', '[]'::jsonb) || jsonb_build_array(jsonb_build_object('tool', $2::text, 'text', $3::text)))
                      where id::text = $1",
                )
                .bind(&g.ask_job)
                .bind(name)
                .bind(chat_tools::whole(&v, offset))
                .execute(&api.db)
                .await;
            }
            if let Some(k) = &once {
                fault("tool-before-result");
                let failed = v.get("failed").is_some();
                // A failure that changed nothing may be tried again; anything else is kept for every retry.
                if failed && !release(&api.db, Some(k)).await {
                    drop(held);
                    return out;
                }
                let saved = sqlx::query(
                    "update chat_tool_calls set state = 'done', result = $2, at = now() where key = $1",
                )
                .bind(k)
                .bind(&out)
                .execute(&api.db)
                .await;
                drop(held);
                if let Err(e) = saved {
                    return fail(&format!(
                        "It was done, but its result couldn't be saved ({}). Don't do it again: tell the person it went \
                         through and that the app couldn't record it. What it said: {}",
                        super::public_message(&e.to_string()),
                        chat_tools::whole(&v, offset)
                    ));
                }
            }
            out
        }
        Used::Failed(m) => {
            release(&api.db, once.as_deref()).await;
            fail(&m)
        }
        Used::NoTool => {
            release(&api.db, once.as_deref()).await;
            fail("No such tool here")
        }
        Used::Ask(out) => {
            let r = propose(api, g, out).await;
            // A Do tool that stopped at an Approve card (paid data, a picture that costs): the card it proposed is
            // its result, kept for every retry (the same call again replays it, never a second card or "may have
            // gone through"). A card that couldn't be shown is let go, like a failure.
            if let Some(k) = &once {
                if r.get("isError").is_some() {
                    release(&api.db, Some(k)).await;
                } else {
                    let _ = sqlx::query(
                        "update chat_tool_calls set state = 'done', result = $2, at = now() where key = $1",
                    )
                    .bind(k)
                    .bind(&r)
                    .execute(&api.db)
                    .await;
                }
            }
            drop(held);
            r
        }
    }
}

/// One of the team's own tools (added_tools.rs): the same checks as the app's own, a change is an Approve card.
async fn call_added(api: &Api, g: &Grant, name: &str, args: &Value) -> Value {
    let Some(o) = added_tools::offered(&api.db, &g.company, &g.agent)
        .await
        .into_iter()
        .find(|o| o.name == name)
    else {
        return fail("That tool isn't available here any more");
    };
    if !still_ours(&api.db, &g.ask_job, g.fence).await {
        return fail("This answer was stopped: nothing was done");
    }
    if !matches!(
        super::runner::person(&api.db, &json!(g.user), &g.company).await,
        Ok(Some(_))
    ) {
        return fail("No access to this company");
    }
    let offset = args["_offset"]
        .as_u64()
        .map_or(0, |o| usize::try_from(o).unwrap_or(0));
    let mut args = args.clone();
    if let Some(m) = args.as_object_mut() {
        m.remove("_offset");
    }
    let used = tokio::select! {
        u = added_tools::use_offered(&api.db, &g.company, &g.user, &g.agent, &g.ask_job, &o, &args) => u,
        () = lost(&api.db, &g.ask_job, g.fence) => return fail("This answer was stopped while that was running."),
    };
    match used {
        Used::Got(v) => text(chat_tools::whole(&v, offset)),
        Used::Ask(out) => propose(api, g, out).await,
        Used::Failed(m) => fail(&m),
        Used::NoTool => fail("No such tool here"),
    }
}

/// A reserved call that ended without a result: taken off when it changed nothing (it may run again), else kept as
/// started (a retry then says it may have gone through). True when it had changed something.
async fn release(db: &gtm_db::PgPool, key: Option<&str>) -> bool {
    let Some(k) = key else { return false };
    let gone = sqlx::query(
        "delete from chat_tool_calls where key = $1 and state = 'started' and applied_at is null",
    )
    .bind(k)
    .execute(db)
    .await;
    !matches!(gone, Ok(r) if r.rows_affected() == 1)
}

/// An Approve card a tool asks for: kept the moment it is proposed, the approval row and the answer's visible card in
/// one commit (only while the run still holds its job), so a Stop, a crash or a failed run after
/// this keeps it. A card that can't be kept is an error for the AI, never a card it announces.
/// An answer may show several, each with its own yes (`put_proposal`).
async fn propose(api: &Api, g: &Grant, out: Out) -> Value {
    let Out::Asked {
        title,
        line,
        action,
        ..
    } = &out
    else {
        return match out {
            Out::Answer(t) => text(t),
            Out::Asked { .. } => fail("Try again"),
        };
    };
    // The card's own row: the answer for its first, a row below it for each one after.
    let mut card = None;
    if g.ask_job.len() == 36 {
        use super::runs::Proposal;
        match super::runs::put_proposal(
            &api.db, &g.company, &g.ask_job, g.fence, title, line, action,
        )
        .await
        {
            Ok(Proposal::Kept(id)) => card = Some(id),
            Ok(Proposal::AlreadyOne) => {
                return text(format!(
                    "This Approve card is already shown to the person ({title}: {line}) and waits for their yes. Nothing has run, and no second card was made."
                ));
            }
            Ok(Proposal::Stopped) => {
                return fail(
                    "This answer was stopped: no Approve card was shown and nothing will run.",
                );
            }
            Err(e) => {
                return fail(&format!(
                    "The Approve card couldn't be saved ({}), so it isn't shown and nothing will run. Tell the person, and \
                     offer to try again.",
                    super::public_message(&e.to_string())
                ));
            }
        }
    }
    let shown = format!("{title}: {line}");
    if let Ok(mut a) = g.asked.lock()
        && a.is_none()
    {
        *a = Some(out);
    }
    // The plan's "spend up to $X a month without asking" switch: a paid card inside its work that fits is
    // approved at once, as the person who switched it on.
    if let Some(id) = &card
        && let Some(x) = super::auto_spend::try_card(api, &g.company, id).await
    {
        return text(format!(
            "Approved automatically: this plan may spend up to {}/month without asking, and this fits ({shown}). It has started; it's in Work. Tell the person in a line what it is doing and that it was approved automatically within that amount.",
            super::auto_spend::dollars(x)
        ));
    }
    text(format!(
        "Nothing has run yet: this is waiting for the person's yes. An Approve card is shown to them ({shown}); it starts only if they click Approve. Tell them in a line what it will do once they approve and that it is waiting for their yes. Never say it ran, started or is running, and never call it something you started or did (not \"the search I started\"). If they asked for more than one thing that needs a yes, propose the others too: each gets its own card and its own yes."
    ))
}

/// POST /api/b/chat-mcp: the run's tools (Streamable HTTP, JSON answers). Bearer = the run's token.
pub async fn handle(
    State(api): State<Api>,
    method: axum::http::Method,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(g) = grant_of(&headers) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "error": "invalid_token" })),
        )
            .into_response();
    };
    if method == axum::http::Method::DELETE {
        return StatusCode::OK.into_response();
    }
    if method != axum::http::Method::POST {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let Ok(msg) = serde_json::from_slice::<Value>(&body) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "jsonrpc": "2.0", "error": { "code": -32700, "message": "Parse error" }, "id": null })),
        )
            .into_response();
    };
    let list = match msg {
        Value::Array(a) => a,
        m => vec![m],
    };
    let mut answers = vec![];
    for m in &list {
        let Some(id) = m.get("id").cloned() else {
            continue;
        };
        let ok = |result: Value| json!({ "jsonrpc": "2.0", "id": id, "result": result });
        answers.push(match m["method"].as_str().unwrap_or("") {
            "initialize" => ok(json!({
                "protocolVersion": m.pointer("/params/protocolVersion").and_then(Value::as_str).unwrap_or(gtm_mcp::PROTOCOL),
                "capabilities": { "tools": {} }, "serverInfo": { "name": "gtm", "version": "0.1.0" } })),
            "ping" => ok(json!({})),
            "tools/list" => {
                let mut l = tools(&g.agent, &g.company);
                if let Some(l) = l.as_array_mut() {
                    l.extend(added_tools::offered(&api.db, &g.company, &g.agent).await.iter().map(added_tools::Offered::listed));
                }
                ok(json!({ "tools": l }))
            },
            "tools/call" => {
                let name = m
                    .pointer("/params/name")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let args = m
                    .pointer("/params/arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                ok(call(&api, &g, name, &args).await)
            }
            _ => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": "Method not found" } }),
        });
    }
    if answers.is_empty() {
        return StatusCode::ACCEPTED.into_response();
    }
    if answers.len() == 1 && list.len() == 1 {
        Json(answers.remove(0)).into_response()
    } else {
        Json(Value::Array(answers)).into_response()
    }
}

/// Is there a CLI on this computer to answer chats (the desktop's AI bridge), and no API key that comes first?
pub async fn desktop_cli(ctx: &JobCtx<'_>) -> bool {
    on_own_cli(&ctx.api.db, ctx.user.as_deref().unwrap_or(""), &ctx.company).await
}

/// The same, for this person's chats in this company.
pub async fn on_own_cli(db: &gtm_db::PgPool, user: &str, company: &str) -> bool {
    if std::env::var("GTM_DESKTOP").as_deref() != Ok("1")
        || std::env::var("AI_BASE_URL").unwrap_or_default().is_empty()
    {
        return false;
    }
    !matches!(
        gtm_areas::b::ai::key_for(db, user, company).await,
        Ok(Some(_))
    )
}

/// What a CLI chat run came to.
pub enum CliOut {
    Done {
        text: String,
        by: String,
        asked: Option<Out>,
    },
    /// No Claude Code or Codex ready: answer the older way.
    Fallback,
    Failed {
        message: String,
    },
}

/// The chat's CLI session (the chat row's cli / cli_session_id, a cache: our rows stay the record).
async fn chat_session(ctx: &JobCtx<'_>, chat: &str) -> Option<Value> {
    if chat.is_empty() {
        return None;
    }
    gtm_areas::b::chat_store::cli_session(&ctx.api.db, &ctx.company, chat)
        .await
        .ok()
        .flatten()
        .filter(|(cli, id)| !cli.is_empty() && !id.is_empty())
        .map(|(cli, id)| json!({ "engine": cli, "id": id }))
}

#[cfg(test)]
tokio::task_local! {
    /// A test's fake AI bridge (instead of AI_BASE_URL, which the whole test process shares).
    pub static TEST_BRIDGE: String;
}

/// One chat message, one CLI run: events stream into the run as they come; a transient failure (after the CLI's own
/// retries) gets one more try 30–60 s later, resuming the session if it had one.
pub async fn cli_turn(ctx: &JobCtx<'_>, at: &At<'_>, chat: &str, kind: &str) -> CliOut {
    let base = std::env::var("AI_BASE_URL").unwrap_or_default();
    #[cfg(test)]
    let base = TEST_BRIDGE.try_with(Clone::clone).unwrap_or(base);
    let key = std::env::var("AI_API_KEY").unwrap_or_default();
    let port = std::env::var("PORT").unwrap_or_else(|_| "3000".into());
    let minted = mint(Grant {
        company: ctx.company.clone(),
        user: at.user.to_owned(),
        agent: at.agent.to_owned(),
        agent_name: at.agent_name.to_owned(),
        ask: at.ask.to_owned(),
        ask_job: ctx.id.clone(),
        asked: Mutex::new(None),
        fence: runs::current().and_then(|r| r.fence),
        replay_root: ctx.input["continueOf"]
            .as_str()
            .filter(|r| r.len() == 36)
            .unwrap_or(&ctx.id)
            .to_owned(),
    });
    // Continue (after a Stop): that run's session; else this chat's.
    // A Continue's session only if nothing was forgotten since it was made (a forget between the Continue being queued
    // and now counts too).
    let current = gtm_areas::b::memory::generation(&ctx.api.db, &ctx.company)
        .await
        .unwrap_or(i64::MAX);
    let mut session = match &ctx.input["resume"] {
        v if v.is_object() && ctx.input["memGen"].as_i64().unwrap_or(0) >= current => {
            Some(v.clone())
        }
        v if v.is_object() => None,
        _ => chat_session(ctx, chat).await,
    };
    // What the AI knows was cleaned of what the person asked to forget where it was read (`memory::background`,
    // `conversation`, `session_seed`, `stopped_answer`); what they typed and the company's records go as they are.
    let system = chat_tools::cli_system(at);
    // A Continue: the stopped answer carries on. Its words ("Continue") aren't the task.
    let continuing = ctx.input["continued"] == true || ctx.input["resume"].is_object();
    let mut tried = 0;
    let mut fresh = false;
    // An Approve card the last answer showed, declined or approved since: said first (a resumed session only
    // remembers saying it waits for a yes).
    // Seeded from our record (filtered of what was forgotten): the prompt when there's no session to resume (a new
    // chat, it couldn't be resumed, or it was made before something was forgotten), and sent beside a resume prompt
    // too, for the bridge to use when the engine it picks can't resume this session (Claude's session on Codex, a
    // fallback after a limit). Read alongside the Approve-card line, not after it.
    let (since, seed_prompt) = tokio::join!(
        chat_tools::since_last(&ctx.api.db, &ctx.company, chat, &ctx.id),
        fresh_prompt(ctx, at, chat, continuing)
    );
    // Where the stopped words ended, so a Continue finishes that sentence instead of calling the answer complete
    // (stopped at "…change", Continue said "The answer was already complete").
    let resume_prompt = if continuing {
        continue_prompt(&stopped_answer(ctx).await.1)
    } else {
        String::new()
    };
    loop {
        let seeded = seed_prompt.clone();
        let prompt = match &session {
            // Actually resuming a session that holds the stopped answer.
            Some(_) if continuing => resume_prompt.clone(),
            Some(_) => format!("The person now says: {}", at.ask),
            None => seeded.clone(),
        };
        let with_since = |p: String| {
            if since.is_empty() || continuing {
                p
            } else {
                format!("{since}\n\n{p}")
            }
        };
        let (prompt, seeded) = (with_since(prompt), with_since(seeded));
        let left = runs::current().map_or(runs::CHAT_CAP, |r| r.left());
        let body = json!({
            "run": ctx.id, "system": system, "prompt": prompt, "resume": session, "fresh_prompt": seeded,
            "mcp_url": format!("http://127.0.0.1:{port}/api/b/chat-mcp"), "mcp_token": minted.token,
            "cap_secs": left.as_secs().max(30), "kind": kind,
        });
        let r = gtm_providers::http()
            .post(format!("{}/runs", base.trim_end_matches('/')))
            .bearer_auth(&key)
            .json(&body)
            .timeout(left + Duration::from_secs(30))
            .send()
            .await;
        let end = match r {
            Ok(r) if r.status().is_success() => read_stream(ctx, r).await,
            // A bridge without one-run answers (an older app, a stand-in): the step loop answers.
            Ok(r) if matches!(r.status().as_u16(), 404 | 405) => return CliOut::Fallback,
            Ok(r) => Err((
                format!("Your AI couldn't start ({})", r.status()),
                "transient".to_owned(),
            )),
            Err(e) => Err((
                format!("Your AI couldn't be reached: {e}"),
                "transient".to_owned(),
            )),
        };
        match end {
            Ok((v, s)) => {
                if s.is_some() {
                    session = s;
                }
                if v.get("error").is_some_and(|e| e["kind"] == "fallback") {
                    return CliOut::Fallback;
                }
                if let Some(d) = v.get("done").or_else(|| v.get("stopped")) {
                    let asked = minted.grant.asked.lock().ok().and_then(|mut a| a.take());
                    let note = d["note"].as_str().filter(|n| !n.is_empty());
                    let mut text = d["text"].as_str().unwrap_or("").trim().to_owned();
                    if let Some(n) = note {
                        text = format!("{text}\n\n({n})");
                    }
                    return CliOut::Done {
                        text,
                        by: d["by"].as_str().unwrap_or("").to_owned(),
                        asked,
                    };
                }
                let e = &v["error"];
                let message = e["message"]
                    .as_str()
                    .unwrap_or("Your AI stopped")
                    .to_owned();
                let transient = e["kind"] == "transient";
                // A session that can't be resumed (gone, another computer): once more, fresh, seeded from our rows.
                if e["kind"] == "invalid" && session.is_some() && !fresh && !chat.is_empty() {
                    fresh = true;
                    session = None;
                    let _ = gtm_areas::b::chat_store::set_cli_session(
                        &ctx.api.db,
                        &ctx.company,
                        chat,
                        "",
                        None,
                    )
                    .await;
                    continue;
                }
                if !(transient && tried == 0 && left > Duration::from_secs(120)) {
                    return CliOut::Failed { message };
                }
                let wait = super::runs::jitter();
                runs::emit("retry", json!({ "in_s": wait.as_secs(), "why": message }));
                tokio::time::sleep(wait).await;
            }
            Err((message, k)) => {
                if !(k == "transient" && tried == 0 && left > Duration::from_secs(120)) {
                    return CliOut::Failed { message };
                }
                let wait = super::runs::jitter();
                runs::emit("retry", json!({ "in_s": wait.as_secs(), "why": message }));
                tokio::time::sleep(wait).await;
            }
        }
        tried += 1;
    }
}

/// A resumed session's Continue: carry on, and when the stopped text is known, from its last words exactly.
pub(crate) fn continue_prompt(partial: &str) -> String {
    const BASE: &str = "Carry on from where you stopped and finish your answer.";
    let flat = partial.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.is_empty() {
        return BASE.to_owned();
    }
    let n = flat.chars().count();
    let tail: String = flat.chars().skip(n.saturating_sub(160)).collect();
    format!(
        "{BASE} You were stopped part way: your answer so far ends with \"{}{tail}\". Start with the very next word after that, so it reads as one answer. Don't repeat what is written, don't start over and don't say it was already complete.",
        if n > 160 { "…" } else { "" }
    )
}

/// The prompt for a new session of this chat: the conversation as our record has it, then the person's words; for a
/// Continue, the stopped answer's task and partial text instead. Nothing the person asked to forget goes in.
/// What the person now says goes as typed.
async fn fresh_prompt(ctx: &JobCtx<'_>, at: &At<'_>, chat: &str, continuing: bool) -> String {
    let seed = gtm_areas::b::memory::session_seed(&ctx.api.db, &ctx.company, chat)
        .await
        .unwrap_or_default();
    let seed = if seed.trim().is_empty() {
        at.said.to_owned()
    } else {
        seed
    };
    if continuing {
        // The stopped answer can't be resumed: the original task, the conversation and what was written so far.
        let (task, partial) = stopped_answer(ctx).await;
        format!(
            "{seed}\n\nYou were answering this and were stopped part way. The person's request: {task}\n\nWhat you had written so far:\n{partial}\n\nCarry on from there and finish the answer (don't repeat what is already written; tools already used gave their results before and give the same ones again)."
        )
    } else if seed.trim().is_empty() {
        format!("The person says: {}", at.ask)
    } else {
        format!("{seed}\n\nThe person now says: {}", at.ask)
    }
}

/// For a Continue that can't resume its session: the stopped job's request (the root job's, past any earlier
/// Continue) and the text it had written, from our rows.
async fn stopped_answer(ctx: &JobCtx<'_>) -> (String, String) {
    let db = &ctx.api.db;
    let root = ctx.input["continueOf"].as_str().unwrap_or("");
    let from = ctx.input["continueFrom"].as_str().unwrap_or(root);
    let q = |id: &str, sql: &'static str| {
        let id = id.to_owned();
        async move {
            sqlx::query_scalar::<_, Option<String>>(sql)
                .bind(&ctx.company)
                .bind(id)
                .fetch_optional(db)
                .await
                .ok()
                .flatten()
                .flatten()
                .unwrap_or_default()
        }
    };
    let task = q(
        root,
        "select input->>'ask' from jobs where company_id = $1::uuid and id::text = $2",
    )
    .await;
    let partial = q(
        from,
        "select progress->>'text' from jobs where company_id = $1::uuid and id::text = $2",
    )
    .await;
    let partial = partial
        .trim_end()
        .trim_end_matches("(Stopped)")
        .trim_end()
        .to_owned();
    let partial = if partial.is_empty() || partial == "Stopped." {
        "(nothing yet)".to_owned()
    } else {
        partial
    };
    let task = if task.trim().is_empty() {
        ctx.input["ask"].as_str().unwrap_or("").to_owned()
    } else {
        task
    };
    // Forgotten since: the task and the partial answer are raw rows, not chat messages, so they are filtered here
    //. Can't check: neither goes in.
    match gtm_areas::b::memory::forgotten_facts(db, &ctx.company).await {
        Ok(gone) => {
            let scrubbed = gtm_areas::b::memory::scrub(&gone, &partial);
            let partial = if scrubbed.trim().is_empty() {
                "(nothing yet)".to_owned()
            } else {
                scrubbed
            };
            (gtm_areas::b::memory::scrub(&gone, &task), partial)
        }
        Err(_) => (
            "(not shown: it couldn't be checked against what the person asked to forget)"
                .to_owned(),
            "(not shown)".to_owned(),
        ),
    }
}

/// Read the bridge's stream: events into the run (the session saved on the job at once, for Stop and Continue); the
/// end line back with the session.
async fn read_stream(
    ctx: &JobCtx<'_>,
    mut r: reqwest::Response,
) -> Result<(Value, Option<Value>), (String, String)> {
    let mut buf: Vec<u8> = vec![];
    let mut session = None;
    loop {
        let chunk = match r.chunk().await {
            Ok(Some(c)) => c,
            Ok(None) => break,
            Err(e) => {
                return Err((
                    format!("Your AI's answer broke off: {e}"),
                    "transient".into(),
                ));
            }
        };
        buf.extend_from_slice(&chunk);
        while let Some(i) = buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buf.drain(..=i).collect();
            let line = String::from_utf8_lossy(&line);
            let Some(data) = line.trim_end().strip_prefix("data: ") else {
                continue;
            };
            let Ok(v) = serde_json::from_str::<Value>(data) else {
                continue;
            };
            if let Some(k) = v["event"].as_str() {
                if k == "session" {
                    session = Some(v["data"].clone());
                    let _ = ctx.save(&json!({ "session": v["data"] })).await;
                    // Something was forgotten in this run: the session that heard it isn't resumed again.
                    let forgot = sqlx::query_scalar::<_, bool>(
                        "select coalesce((progress->>'forgot')::boolean, false) from jobs where id::text = $1",
                    )
                    .bind(&ctx.id)
                    .fetch_one(&ctx.api.db)
                    .await
                    .unwrap_or(false);
                    if forgot {
                        if let Some(chat) = ctx.input["chatId"].as_str() {
                            let _ = gtm_areas::b::chat_store::set_cli_session(
                                &ctx.api.db,
                                &ctx.company,
                                chat,
                                "",
                                None,
                            )
                            .await;
                        }
                    } else if let (Some(chat), Some(cli), Some(id)) = (
                        ctx.input["chatId"].as_str(),
                        v["data"]["engine"].as_str(),
                        v["data"]["id"].as_str(),
                    ) {
                        let _ = gtm_areas::b::chat_store::set_cli_session(
                            &ctx.api.db,
                            &ctx.company,
                            chat,
                            cli,
                            Some(id),
                        )
                        .await;
                    }
                }
                // The person's own Claude account said something about its usage (extra usage, credits, its
                // limit): kept on the job, so the answer shows the plain card.
                if k == "notice"
                    && let Some(u) = v["data"]["usage"]
                        .as_str()
                        .and_then(|u| ["extra_usage", "limit"].into_iter().find(|x| *x == u))
                {
                    let _ = ctx.save(&json!({ "usage": u })).await;
                }
                runs::emit(k, v["data"].clone());
                continue;
            }
            return Ok((v, session));
        }
    }
    Err(("Your AI's answer broke off".into(), "transient".into()))
}
