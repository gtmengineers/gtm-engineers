//! One data-call boundary: validation, payer choice, shared cache and atomic accounting.
use crate::{OpResult, Result, credits::Credits, registry::Operation};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

#[derive(Clone)]
pub struct CallOptions {
    pub managed_routes: std::collections::BTreeMap<String, ManagedRoute>,
    pub providers: Option<gtm_providers::Providers>,
    pub workspace_id: Uuid,
    pub run_id: Option<Uuid>,
    pub row_id: Option<Uuid>,
    pub column_key: Option<String>,
    pub allow_managed: bool,
    pub max_cost_usd: Option<f64>,
    /// The agent and price-list action the spend is recorded under; None = Outbound's data (`outbound.data`).
    pub spend_as: Option<(String, String)>,
}
impl CallOptions {
    pub fn new(workspace_id: Uuid) -> Self {
        Self {
            managed_routes: Default::default(),
            providers: None,
            workspace_id,
            run_id: None,
            row_id: None,
            column_key: None,
            allow_managed: true,
            max_cost_usd: None,
            spend_as: None,
        }
    }
}
/// Workspace choices for routed jobs, supplied explicitly or loaded at the data boundary.
#[derive(Clone, Debug)]
pub struct ManagedRoute {
    pub provider: Option<String>,
    pub fallback: bool,
}
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CallResult {
    #[serde(flatten)]
    pub result: OpResult,
    pub payer: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hold: bool,
}
impl std::ops::Deref for CallResult {
    type Target = OpResult;
    fn deref(&self) -> &OpResult {
        &self.result
    }
}
fn fail(message: &str, hold: bool) -> CallResult {
    CallResult {
        result: OpResult::error(message),
        payer: "none".into(),
        hold,
    }
}
/// The frozen connections source supplies these two mock operations. Real connections are step 4.6.
pub fn resolve_source(op: &Operation, allow_managed: bool) -> Option<&'static str> {
    if ["company.search", "decision_maker"].contains(&op.id.as_str()) {
        Some("client")
    } else if allow_managed {
        Some("managed")
    } else {
        None
    }
}
pub async fn call_operation(
    db: &PgPool,
    op: &Operation,
    input: &Value,
    o: &CallOptions,
    now: DateTime<Utc>,
) -> Result<CallResult> {
    let mut tx = db.begin().await?;
    let r = call_in(&mut tx, op, input, o, now).await?;
    tx.commit().await?;
    Ok(r)
}
pub(crate) async fn call_in(
    db: &mut PgConnection,
    op: &Operation,
    input: &Value,
    o: &CallOptions,
    now: DateTime<Utc>,
) -> Result<CallResult> {
    let clean = match op.validate(input) {
        Ok(v) => v,
        Err(e) => return Ok(fail(&e, false)),
    };
    let key = crate::cache::cache_key(&op.id, &clean);
    // Database lock collapses simultaneous misses and enforces a cap across worker processes.
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1,0))")
        .bind(format!("engine-data:{}", o.workspace_id))
        .execute(&mut *db)
        .await?;
    let cached: Option<(String, Value)> = sqlx::query_as("select outcome,coalesce(response,'null'::jsonb) from provider_cache where workspace_id=$1 and cache_key=$2 and expires_at>$3")
        .bind(o.workspace_id).bind(&key).bind(now).fetch_optional(&mut *db).await?;
    let (r, payer) = if let Some((kind, data)) = cached {
        let mut r = OpResult::new(&kind, Some(data), 0., "");
        r.provider = None;
        (r, "cache")
    } else {
        let source = if o.providers.is_some() {
            o.allow_managed.then_some("managed")
        } else {
            resolve_source(op, o.allow_managed)
        };
        let Some(payer) = source else {
            return Ok(fail("No source for this data", false));
        };
        if payer == "client" {
            let used:i64=sqlx::query_scalar("select count(*) from provider_calls where workspace_id=$1 and payer='client' and created_at>=date_trunc('month',$2::timestamptz)")
                .bind(o.workspace_id).bind(now).fetch_one(&mut *db).await?;
            if used >= 1000 {
                return Ok(fail("Client tool's monthly cap reached", true));
            }
        }
        // Live requests go through the spending guard: each gateway request holds its own enforceable
        // ceiling, committed before it is sent, and settles to what it cost; nothing is recorded again here.
        let metered = payer == "managed" && crate::spend::metered(o.providers.as_ref());
        // Sample answers (and a client with no guard installed) are checked here, before the call: the larger of the
        // usual price and the per-call ceiling, against the job's maximum and its plans' allowance.
        if payer == "managed" && !metered {
            let expected = op.usd_for(&clean).max(o.max_cost_usd.unwrap_or(0.));
            crate::spend::charge_in(
                db,
                &crate::budgets::Charge {
                    company: o.workspace_id,
                    job: crate::ledger::current_job(),
                    user: "engine",
                    agent: o.spend_as.as_ref().map_or("outbound", |(a, _)| a.as_str()),
                },
                expected,
                Credits::default().credit_usd,
            )
            .await?;
        }
        let (agent, action) = o
            .spend_as
            .clone()
            .unwrap_or_else(|| ("outbound".into(), "outbound.data".into()));
        let tool = op.id.strip_prefix("tool.").and_then(crate::toolkit::get);
        let mut live_options = o.clone();
        if tool.is_none() && o.providers.is_some() {
            let prefs: Vec<(String, Option<String>, bool)> = sqlx::query_as(
                "select job,provider,fallback from provider_prefs where company_id=$1",
            )
            .bind(o.workspace_id)
            .fetch_all(&mut *db)
            .await?;
            for (job, provider, fallback) in prefs {
                live_options
                    .managed_routes
                    .entry(job)
                    .or_insert(ManagedRoute { provider, fallback });
            }
        } else if tool.is_none() && gtm_providers::app_live() {
            // A live app never fills a cell with a made-up answer.
            return Ok(fail(gtm_providers::NEED_DATA_KEY, false));
        }
        let workspace = o.workspace_id.to_string();
        let mut r = gtm_providers::spend::recorded_as(&agent, &action, async {
            if let Some(tool) = tool {
                crate::toolkit::run(o.providers.as_ref(), tool, &clean, &workspace, &key).await
            } else if let Some(providers) = &o.providers {
                crate::live::operation(providers, op, &clean, &live_options, &key, now).await
            } else {
                crate::registry::mock_operation(op, &clean, now)
            }
        })
        .await?;
        if payer == "client" {
            r.cost_usd = 0.;
        }
        // Mock managed operations obey the same per-call ceiling as a routed request.
        if o.providers.is_none()
            && payer == "managed"
            && o.max_cost_usd.is_some_and(|cap| r.cost_usd > cap)
        {
            return Ok(fail("No source for this data", false));
        }
        if r.kind == "hit" || r.kind == "miss" {
            sqlx::query("insert into provider_cache(workspace_id,cache_key,operation,outcome,response,expires_at) values($1,$2,$3,$4,$5,$6+$7*interval '1 day') on conflict(workspace_id,cache_key) do update set outcome=excluded.outcome,response=excluded.response,expires_at=excluded.expires_at")
                .bind(o.workspace_id).bind(&key).bind(&op.id).bind(&r.kind).bind(r.data.clone().unwrap_or(Value::Null)).bind(now).bind(if r.kind=="miss"{op.ttl.min(14.)}else{op.ttl}).execute(&mut *db).await?;
        }
        (r, payer)
    };
    sqlx::query("insert into provider_calls(workspace_id,run_id,row_id,column_key,operation,provider,payer,cache_key,request,response,outcome,cost_usd,reserved_usd,treg_call_id,latency_ms,created_at) values($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,0,$13,0,$14)")
        .bind(o.workspace_id).bind(o.run_id).bind(o.row_id).bind(&o.column_key).bind(&op.id).bind(&r.provider).bind(payer).bind(&key).bind(&clean).bind(r.raw.as_ref().or(r.data.as_ref()).unwrap_or(&Value::Null)).bind(&r.kind).bind(r.cost_usd).bind(&r.treg_call_id).bind(now).execute(&mut *db).await?;
    if payer == "managed" && r.cost_usd > 0. && !metered_call(o) {
        let (agent, action) = o
            .spend_as
            .as_ref()
            .map_or(("outbound", "outbound.data"), |(a, k)| {
                (a.as_str(), k.as_str())
            });
        crate::ledger::record_spend_as_in(
            db,
            o.workspace_id,
            r.cost_usd,
            &op.id,
            Credits::default(),
            (agent, action),
        )
        .await?;
    }
    Ok(CallResult {
        result: r,
        payer: payer.into(),
        hold: false,
    })
}
/// This call's gateway requests were held and settled by the spending guard.
fn metered_call(o: &CallOptions) -> bool {
    crate::spend::metered(o.providers.as_ref())
}
pub fn response_json(r: &CallResult) -> Value {
    json!(r)
}
