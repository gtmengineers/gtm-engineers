//! Running a tool for a company (Node `runCharged`, `run`, `saveRun`, `recentRuns`, `savedRun`, `listFor`): inputs checked
//! first, the same question within 7 days reused for free, the provider route from the company's picks, a wallet hold
//! for the usual cost settled at the real cost (refunded when nothing came back or on an error), every provider tried
//! kept on the charge and the result, and every run kept in `wh.tool_runs` (the AI can read it).
use super::{
    ToolDef, ToolError, columns_of, find, get, input_key, js, later, payload_of, providers,
    public_tool, request, rows_of,
    shapes::{self, View},
    things,
};
use gtm_engine::ledger::{self, Credits, Reserve};
use gtm_providers::{Attempts, CallOptions, Providers, Step, backup_line, steps};
use serde::Serialize;
use serde_json::{Map, Value};
use sqlx::PgPool;
use std::time::{Duration, Instant};

/// A run's choices: `fresh` skips the 7-day reuse; `table_id` is the Outbound table it opened as; `provider` is this
/// run's provider pick ("best" = the router's own choice).
#[derive(Clone, Debug, Default)]
pub struct RunOpts {
    pub fresh: bool,
    pub table_id: Option<String>,
    pub provider: Option<String>,
}

/// A run's answer. `rows`/`columns`: plain columns (CSV, tables); `items`: the same results as readable rows.
/// `asked`: for a sample, what the real example was asked. Double options are fields Node sets to null or leaves out.
#[derive(Clone, Debug, Serialize)]
pub struct RunResult {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tried: Option<Vec<Step>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<Option<String>>,
    pub tool: String,
    pub name: String,
    pub kind: String,
    pub home: String,
    pub names: Map<String, Value>,
    pub sample: bool,
    pub rows: Vec<Map<String, Value>>,
    pub columns: Vec<String>,
    #[serde(serialize_with = "js::ser_num")]
    pub credits: f64,
    pub ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reused: Option<Option<String>>,
    pub items: Vec<View>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asked: Option<Option<String>>,
}
impl RunResult {
    fn new(t: &ToolDef, sample: bool) -> Self {
        Self::named(&t.id, &t.name, sample)
    }
    fn named(tool: &str, name: &str, sample: bool) -> Self {
        let kind = things::kind_of(tool);
        RunResult {
            tried: None,
            backup: None,
            provider: None,
            tool: tool.into(),
            name: name.into(),
            kind: kind.into(),
            home: things::home_of(kind).into(),
            names: things::column_names(kind),
            sample,
            rows: vec![],
            columns: vec![],
            credits: 0.,
            ms: 0,
            run_id: None,
            reused: None,
            items: vec![],
            asked: None,
        }
    }
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}

fn internal(e: impl std::fmt::Display) -> ToolError {
    ToolError::new(500, e.to_string())
}
fn unreachable_source() -> ToolError {
    ToolError::new(503, "Couldn't reach the source · try again")
}

/// The tools for an agent (or all) matching a query, less-used ones last, as customers see them.
pub async fn list_for(
    db: &PgPool,
    company: &str,
    agent: Option<&str>,
    query: Option<&str>,
    credits: Credits,
) -> Result<Vec<Value>, ToolError> {
    let prefs = providers::prefs_of(db, company).await;
    let mut tools = find(agent, query);
    tools.sort_by_key(|t| later(&t.id));
    Ok(tools
        .into_iter()
        .map(|t| {
            public_tool(
                t,
                credits,
                providers::job_of(&t.endpoint).and_then(|j| prefs.get(j)),
            )
        })
        .collect())
}

/// A live app with no data key: the plain refusal (Settings › Where data comes from), never sample rows.
pub fn needs_data_key() -> ToolError {
    ToolError::new(409, gtm_providers::NEED_DATA_KEY)
}

/// The no-data run: the catalog's real example for the tool where it can be shown, else made-up rows; cost 0.
pub fn sample_run(t: &ToolDef, input: &Value) -> RunResult {
    let mut r = RunResult::new(t, true);
    if let Some(real) = shapes::sample(&t.id) {
        let (rows, columns) = shapes::plain(&real.rows);
        r.rows = rows;
        r.columns = columns;
        r.items = real.rows;
        r.asked = Some(real.asked);
    } else {
        let rows = things::mock_rows(&t.id, input);
        r.items = rows
            .iter()
            .map(|x| shapes::from_flat(x, &r.names))
            .collect();
        r.columns = things::columns_for(&r.kind);
        r.rows = rows;
        r.asked = Some(None);
    }
    r
}

/// A saved run's rows back as a result: readable rows when it kept them, plain rows otherwise.
fn from_saved(tool: &str, name: &str, saved: &Value, sample: bool) -> RunResult {
    let mut r = RunResult::named(tool, name, sample);
    let list = saved.as_array().cloned().unwrap_or_default();
    let is_view = list
        .first()
        .is_some_and(|x| x.get("stats").is_some_and(Value::is_array));
    if is_view {
        r.items = list
            .iter()
            .filter_map(|x| serde_json::from_value(x.clone()).ok())
            .collect();
        (r.rows, r.columns) = shapes::plain(&r.items);
    } else {
        r.rows = list
            .iter()
            .map(|x| x.as_object().cloned().unwrap_or_default())
            .collect();
        r.items = r
            .rows
            .iter()
            .map(|x| shapes::from_flat(x, &r.names))
            .collect();
        r.columns = if sample {
            things::columns_for(&r.kind)
        } else {
            columns_of(&r.rows)
        };
    }
    r.asked = Some(if sample {
        shapes::sample(tool).and_then(|s| s.asked)
    } else {
        None
    });
    r
}

fn iso(at: chrono::DateTime<chrono::Utc>) -> String {
    at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Run a tool for a company, charged; every run is kept. The same question within 7 days reuses the saved answer for
/// free, unless `fresh`.
pub async fn run_charged(
    db: &PgPool,
    p: &Providers,
    company: &str,
    who: &str,
    id: &str,
    input: &Value,
    o: RunOpts,
) -> Result<Value, ToolError> {
    let t = get(id)?;
    request(t, input)?; // inputs checked before anything is reused or charged
    // A live app never runs on samples (nor reuses an old sample answer): it says a data key is needed.
    if crate::outbound::wf::app_live() && !p.data_connected_for(company) {
        return Err(needs_data_key());
    }
    let key = input_key(input);
    if !o.fresh {
        let had: Option<(String, Value, bool, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
            "select id::text, rows, sample, created_at from wh.tool_runs where company_id = $1::uuid and tool = $2 and input_key = $3
             and created_at > now() - interval '7 days' and row_count > 0 and sample = $4 order by created_at desc limit 1",
        )
        .bind(company)
        .bind(id)
        .bind(&key)
        .bind(!p.data_connected_for(company))
        .fetch_optional(db)
        .await
        .map_err(internal)?;
        if let Some((run_id, rows, sample, at)) = had {
            let mut r = from_saved(&t.id, &t.name, &rows, sample);
            r.run_id = Some(run_id);
            r.reused = Some(Some(iso(at)));
            return Ok(r.to_json());
        }
    }
    // The provider: this run's pick, else the company's default for the job, else best pick.
    let choices = providers::choices_for(p, company, &t.endpoint).await;
    let pref = match providers::job_of(&t.endpoint) {
        Some(job) => providers::prefs_of(db, company).await.remove(job),
        None => None,
    };
    let route = if choices.is_empty() {
        None
    } else {
        providers::route_for(o.provider.as_deref(), pref.as_ref(), &choices)
    };
    let picked = route
        .as_ref()
        .and_then(|r| r.prefer.as_ref())
        .and_then(|p| p.first())
        .cloned();
    let usual = providers::cost_for(picked.as_deref(), &choices)
        .map_or(t.est_usd, |c| c.usd)
        .max(t.est_usd)
        .max(0.0001);
    let credits = Credits::default();
    let mut attempts = Attempts::default();
    let mut hold: Option<String> = None;
    let mut r = run(
        db,
        p,
        company,
        who,
        t,
        input,
        route.as_ref(),
        usual,
        credits,
        &mut attempts,
        &mut hold,
    )
    .await?;
    // Every provider it tried, on the charge and on the result.
    let tried = steps(&attempts.all());
    if let Some(h) = &hold
        && !tried.is_empty()
    {
        let rows: Vec<Value> = tried
            .iter()
            .filter_map(|s| serde_json::to_value(s).ok())
            .collect();
        let _ = ledger::set_ledger_steps(db, h, &rows).await;
    }
    r.backup = Some(backup_line(&tried));
    r.tried = Some(tried);
    r.run_id = save_run(db, company, Some(who), t, input, &r, o.table_id.as_deref())
        .await
        .ok();
    r.reused = Some(None);
    Ok(r.to_json())
}

/// Run one tool: sample rows without live data, else a held, settled (or refunded) call to the data service.
#[expect(
    clippy::too_many_arguments,
    reason = "Node's run() with its charge hooks inlined"
)]
async fn run(
    db: &PgPool,
    p: &Providers,
    company: &str,
    who: &str,
    t: &ToolDef,
    input: &Value,
    route: Option<&providers::Route>,
    usual: f64,
    credits: Credits,
    attempts: &mut Attempts,
    hold: &mut Option<String>,
) -> Result<RunResult, ToolError> {
    let req = request(t, input)?;
    let t0 = Instant::now();
    if !p.data_connected_for(company) {
        if crate::outbound::wf::app_live() {
            return Err(needs_data_key());
        }
        let mut r = sample_run(t, input);
        r.ms = t0.elapsed().as_millis() as u64;
        return Ok(r);
    }
    if !t.free {
        let action = format!("tools.{}", t.id);
        let h = ledger::reserve(
            db,
            Reserve {
                company,
                user: who,
                agent: &t.agent,
                action_key: &action,
                units: 1.,
                reference: &t.id,
                credits: Some(credits.credits_for_usd(usual)),
                why: &t.name,
            },
            credits,
        )
        .await
        .map_err(internal)?;
        *hold = Some(h.id.to_string());
    }
    let out = live(
        db,
        p,
        company,
        t,
        input,
        &req,
        route,
        credits,
        attempts,
        hold.as_deref(),
    )
    .await;
    match out {
        Ok(mut r) => {
            r.ms = t0.elapsed().as_millis() as u64;
            Ok(r)
        }
        Err(e) => {
            if let Some(h) = hold.as_deref() {
                let _ = ledger::refund(db, h).await;
            }
            Err(e)
        }
    }
}

#[expect(clippy::too_many_arguments, reason = "one call's whole context")]
async fn live(
    db: &PgPool,
    p: &Providers,
    company: &str,
    t: &ToolDef,
    input: &Value,
    req: &super::Request,
    route: Option<&providers::Route>,
    credits: Credits,
    attempts: &mut Attempts,
    hold: Option<&str>,
) -> Result<RunResult, ToolError> {
    let get_method = t.method == "GET";
    let mut opts = CallOptions::new(company, format!("tool:{company}:{}:{}", t.id, now_ms()));
    opts.method = if get_method {
        reqwest::Method::GET
    } else {
        reqwest::Method::POST
    };
    opts.max_cost_usd = Some((t.max_usd.max(t.est_usd * 4.) + 0.01).min(1.));
    opts.timeout = Duration::from_secs(120);
    if !get_method {
        opts.query = req
            .query
            .iter()
            .map(|(k, v)| (k.clone(), js::string(v)))
            .collect();
    }
    if let Some(r) = route {
        opts.prefer = r.prefer.clone().unwrap_or_default();
        opts.waterfall = r.waterfall;
    }
    let call_input = if get_method {
        Value::Object(req.query.clone())
    } else {
        req.body.clone()
    };
    let r = p
        .call(&t.endpoint, &call_input, &opts, attempts, now_ms())
        .await
        .map_err(|_| unreachable_source())?;
    if r.treg_error {
        return Err(ToolError::new(
            503,
            "This tool can't run right now · try again later",
        ));
    }
    // A provider's own error inside a normal reply (DataForSEO's status codes): an error, refunded, never a result.
    let code = |v: &Value| js::to_number(v.get("status_code").unwrap_or(&Value::Null));
    let task = r.body.pointer("/tasks/0").cloned().unwrap_or(Value::Null);
    let dfs = if r.body.get("status_code").is_some() && code(&r.body) >= 40000. {
        Some(&r.body)
    } else if task.get("status_code").is_some() && code(&task) >= 40000. {
        Some(&task)
    } else {
        None
    };
    if let Some(d) = dfs {
        let msg = d
            .get("status_message")
            .filter(|v| !v.is_null())
            .map(js::string)
            .unwrap_or_default();
        return Err(ToolError::new(
            400,
            format!(
                "Couldn't run it with those inputs ({})",
                js::slice(&msg, 120)
            ),
        ));
    }
    if r.pending {
        return Err(ToolError::new(
            202,
            "Still working on it · run it again in a minute",
        ));
    }
    if r.status == 402 {
        return Err(ToolError::new(
            400,
            "That would cost more than this tool allows · ask for fewer rows",
        ));
    }
    if r.status == 429 || r.status >= 500 {
        return Err(ToolError::new(
            503,
            "The source is busy · try again in a minute",
        ));
    }
    if r.status >= 400 {
        let err = r.body.get("error").filter(|v| js::truthy(v));
        let why = err.map(|e| {
            let m = e.get("message").filter(|v| !v.is_null()).unwrap_or(e);
            format!(" ({})", js::slice(&js::string(m), 160))
        });
        return Err(ToolError::new(
            400,
            format!(
                "Couldn't run it with those inputs{}",
                why.unwrap_or_default()
            ),
        ));
    }
    // Tools with a reader give readable rows; routed tools in the standard shapes are read for the screen while their
    // table keeps every field the provider sent; the rest show their rows as returned.
    let payload = payload_of(&r.body);
    let own = shapes::read_own(&t.id, payload, input);
    let has_own = own.as_ref().is_some_and(|o| !o.is_empty());
    let std = if has_own {
        vec![]
    } else {
        shapes::read_standard(payload)
    };
    let read: Option<Vec<View>> = if has_own {
        own.clone()
    } else if !std.is_empty() {
        Some(std.clone())
    } else {
        own.clone()
    };
    let flat = if has_own {
        own.as_ref().map(|o| shapes::plain(o))
    } else {
        None
    };
    // A tool we know how to read that read nothing, or a provider saying so: nothing found (refunded).
    let said = read.as_ref().is_none_or(Vec::is_empty)
        && r.body.get("error").is_some_and(Value::is_string);
    let rows = match &flat {
        Some((rows, _)) => rows.clone(),
        None if !std.is_empty() => rows_of(t, &r.body),
        None if shapes::reads(&t.id) || said => vec![],
        None => rows_of(t, &r.body),
    };
    // Nothing found costs the company nothing.
    let charged = match hold {
        None => 0.,
        Some(h) if !rows.is_empty() => {
            let note = format!(
                "{} {}",
                rows.len(),
                if rows.len() == 1 { "row" } else { "rows" }
            );
            ledger::settle(db, h, r.cost_usd, None, Some(&note), None, credits)
                .await
                .map_err(|_| unreachable_source())?;
            let c: Option<f64> =
                sqlx::query_scalar("select credits::float8 from ledger where id = $1::uuid")
                    .bind(h)
                    .fetch_optional(db)
                    .await
                    .map_err(|_| unreachable_source())?;
            c.unwrap_or(0.)
        }
        Some(h) => {
            ledger::refund(db, h)
                .await
                .map_err(|_| unreachable_source())?;
            0.
        }
    };
    // Which provider answered (routed calls say so); shown in History and on the result.
    let served = r
        .body
        .pointer("/_treg/served_by")
        .filter(|v| !v.is_null())
        .map(js::string)
        .unwrap_or_default();
    let served = served.split('.').next().unwrap_or("").to_string();
    let provider = (!served.is_empty()).then(|| {
        providers::choices_now(&t.endpoint)
            .into_iter()
            .find(|c| c.provider == served)
            .map_or(served.clone(), |c| c.name)
    });
    if let (Some(h), Some(name)) = (hold, &provider) {
        ledger::set_ledger_provider(db, h, name)
            .await
            .map_err(|_| unreachable_source())?;
    }
    let mut out = RunResult::new(t, false);
    out.provider = Some(provider);
    out.credits = charged;
    out.columns = match &flat {
        Some((_, cols)) => cols.clone(),
        None => columns_of(&rows),
    };
    out.items = match read {
        Some(v) if !v.is_empty() => v,
        _ => rows
            .iter()
            .map(|x| shapes::from_flat(x, &Map::new()))
            .collect(),
    };
    out.rows = rows;
    Ok(out)
}

/// Keep a run: what was asked and what came back, in the warehouse (the AI can read it). Returns its id.
pub async fn save_run(
    db: &PgPool,
    company: &str,
    who: Option<&str>,
    t: &ToolDef,
    input: &Value,
    r: &RunResult,
    table_id: Option<&str>,
) -> Result<String, ToolError> {
    let kept: Vec<Value> = if r.items.is_empty() {
        r.rows
            .iter()
            .take(500)
            .map(|x| Value::Object(x.clone()))
            .collect()
    } else {
        r.items
            .iter()
            .take(500)
            .filter_map(|x| serde_json::to_value(x).ok())
            .collect()
    };
    let input = if input.is_null() {
        Value::Object(Map::new())
    } else {
        input.clone()
    };
    sqlx::query_scalar(
        "insert into wh.tool_runs (company_id, tool, name, agent, kind, input, input_key, rows, row_count, sample, credits, table_id, by_who)
         values ($1::uuid,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12::uuid,$13) returning id::text",
    )
    .bind(company)
    .bind(&t.id)
    .bind(&t.name)
    .bind(&t.agent)
    .bind(&r.kind)
    .bind(&input)
    .bind(input_key(&input))
    .bind(Value::Array(kept))
    .bind(r.rows.len() as i32)
    .bind(r.sample)
    .bind(r.credits)
    .bind(table_id)
    .bind(who)
    .fetch_one(db)
    .await
    .map_err(internal)
}

const ISO: &str = r#"to_char(created_at at time zone 'utc', 'YYYY-MM-DD"T"HH24:MI:SS.MS"Z"')"#;

/// Recent runs for an agent (or all): one line each, newest first.
pub async fn recent_runs(
    db: &PgPool,
    company: &str,
    agent: Option<&str>,
    limit: i64,
) -> Result<Vec<Value>, ToolError> {
    let sql = format!(
        "select jsonb_build_object('id', id, 'tool', tool, 'name', name, 'agent', agent, 'kind', kind, 'input', input, 'row_count', row_count,
           'sample', sample, 'credits', credits::float8, 'table_id', table_id, 'created_at', {ISO})
         from wh.tool_runs where company_id = $1::uuid and ($2::text is null or agent = $2) order by created_at desc limit $3"
    );
    sqlx::query_scalar(&sql)
        .bind(company)
        .bind(agent)
        .bind(limit)
        .fetch_all(db)
        .await
        .map_err(internal)
}

/// A saved run as read back: id, tool, name, rows, sample, input, table, when.
type SavedRow = (
    String,
    String,
    String,
    Value,
    bool,
    Value,
    Option<String>,
    chrono::DateTime<chrono::Utc>,
);

/// One saved run, as a result the side panel shows (no charge).
pub async fn saved_run(db: &PgPool, company: &str, run_id: &str) -> Result<Value, ToolError> {
    let row: Option<SavedRow> = sqlx::query_as(
        "select id::text, tool, name, rows, sample, input, table_id::text, created_at from wh.tool_runs where company_id = $1::uuid and id::text = $2",
    )
    .bind(company)
    .bind(run_id)
    .fetch_optional(db)
    .await
    .map_err(internal)?;
    let (id, tool, name, rows, sample, input, table_id, at) =
        row.ok_or_else(|| ToolError::new(404, "That run is gone"))?;
    let mut r = from_saved(&tool, &name, &rows, sample);
    r.run_id = Some(id);
    r.reused = Some(Some(iso(at)));
    let mut v = r.to_json();
    if let Some(m) = v.as_object_mut() {
        m.insert("input".into(), input);
        m.insert(
            "table_id".into(),
            table_id.map_or(Value::Null, Value::String),
        );
        m.insert("created_at".into(), Value::String(iso(at)));
    }
    Ok(v)
}
