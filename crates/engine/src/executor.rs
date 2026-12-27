//! Cell task: transactional result/accounting, dependency release, retries and history.
use crate::{
    CellJob, ColumnRecord, Outcome, Result, RowValues,
    data::{self, CallOptions},
    template, text,
};
use chrono::{DateTime, Duration, Utc};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, Row};
use std::sync::Arc;
use uuid::Uuid;

/// Called once a table's run is done, before the run report: a play run writes back and sends on here and returns
/// lines for the report (Node: `finishPlayRun`). The plays area sets it; the engine doesn't know about plays.
pub type OnFinish = Arc<
    dyn Fn(
            PgPool,
            String,
        )
            -> std::pin::Pin<Box<dyn std::future::Future<Output = Option<Vec<String>>> + Send>>
        + Send
        + Sync,
>;

/// What the company's own AI said for one AI cell (the app's `askCompanyAi` on the customer's key).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Written {
    /// No key in this company: the cell falls back to the connected writer (or waits for one).
    NoKey,
    Text(String),
    /// The key was refused or its account is out of credit (already marked on the key): the cell waits, with why.
    Refused(String),
    /// Busy, or the provider's own words: the cell is an error the person can retry.
    Failed(String),
}
/// Writes one AI cell on the company's own key: `(db, company id, prompt)`. The areas set it; the engine doesn't
/// know about keys.
pub type Writer = Arc<
    dyn Fn(
            PgPool,
            String,
            String,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Written> + Send>>
        + Send
        + Sync,
>;
/// How AI cells write in this process.
#[derive(Clone, Copy)]
struct Writing<'a> {
    connected: bool,
    writer: Option<&'a Writer>,
    db: &'a PgPool,
}

#[derive(Clone)]
pub struct Engine {
    pub on_finish: Option<OnFinish>,
    /// AI cells on the company's own key (see [`Writer`]).
    pub writer: Option<Writer>,
    pub providers: Option<gtm_providers::Providers>,
    pub db: PgPool,
    pub now: Arc<dyn Fn() -> DateTime<Utc> + Send + Sync>,
    pub writer_connected: bool,
}
impl Engine {
    /// The step run when a table's run is done (see [`OnFinish`]).
    pub fn with_finish(mut self, f: OnFinish) -> Self {
        self.on_finish = Some(f);
        self
    }
    /// AI cells write on the company's own key (see [`Writer`]).
    pub fn with_writer(mut self, w: Writer) -> Self {
        self.writer = Some(w);
        self
    }
    fn writing(&self) -> Writing<'_> {
        Writing {
            connected: self.writer_connected,
            writer: self.writer.as_ref(),
            db: &self.db,
        }
    }

    /// Explicit mock runtime: never reads credentials or makes external requests.
    pub fn mock(db: PgPool) -> Self {
        // Every paid request this process makes is held and settled in this database's ledger.
        crate::spend::install(&db);
        Self {
            on_finish: None,
            writer: None,
            providers: None,
            db,
            now: Arc::new(Utc::now),
            writer_connected: false,
        }
    }
    pub fn live(db: PgPool, providers: gtm_providers::Providers) -> Self {
        Self {
            on_finish: None,
            providers: Some(providers),
            ..Self::mock(db)
        }
    }
    pub fn with_clock(mut self, now: DateTime<Utc>) -> Self {
        self.now = Arc::new(move || now);
        self
    }
    pub fn tasks(&self) -> gtm_jobs::Tasks {
        let mut tasks = gtm_jobs::Tasks::default();
        let e = self.clone();
        tasks.add("run_cell", std::time::Duration::from_secs(300), move |j| {
            let e = e.clone();
            async move {
                let cell = serde_json::from_value(j.payload.clone()).map_err(|e| e.to_string())?;
                e.run_cell(cell, j.is_final())
                    .await
                    .map_err(|e| e.to_string())
            }
        });
        tasks
    }
    pub async fn execute(
        &self,
        col: &ColumnRecord,
        values: &RowValues,
        ctx: &CallOptions,
    ) -> Result<Outcome> {
        let mut ctx = ctx.clone();
        ctx.providers = self.providers.clone();
        let mut tx = self.db.begin().await?;
        let out = execute_in(&mut tx, col, values, &ctx, (self.now)(), self.writing()).await?;
        tx.commit().await?;
        Ok(out)
    }
    /// One queued cell. It spends for the job that started its run (restored here, so its data calls are checked
    /// against that job's approved maximum and its plans).
    pub async fn run_cell(&self, job: CellJob, final_attempt: bool) -> Result<()> {
        let (owner, budget): (Option<Uuid>, Option<String>) =
            sqlx::query_as("select owner_job, budget_id from runs where id=$1")
                .bind(job.run_id)
                .fetch_optional(&self.db)
                .await?
                .unwrap_or_default();
        // It pays from the budget its run was told to, said as what handed it on says it.
        let by = crate::budgets::payer().map_or_else(|| "This run".to_owned(), |p| p.by);
        let cell = self.run_cell_owned(job, final_attempt);
        let cell = crate::budgets::paying_from(budget.as_deref(), &by, cell);
        match owner {
            Some(o) => crate::ledger::for_job(&o.to_string(), cell).await,
            None => cell.await,
        }
    }
    async fn run_cell_owned(&self, job: CellJob, final_attempt: bool) -> Result<()> {
        let now = (self.now)();
        let mut tx = self.db.begin().await?;
        let Some(r) = sqlx::query("select * from columns where id=$1")
            .bind(job.column_id)
            .fetch_optional(&mut *tx)
            .await?
        else {
            return Ok(());
        };
        let col = ColumnRecord::read(&r)?;
        // Serializes duplicate deliveries, without holding the run lock during the operation.
        let Some(cell)=sqlx::query("select status,value,prev_status from cells where row_id=$1 and column_id=$2 for update").bind(job.row_id).bind(job.column_id).fetch_optional(&mut *tx).await?else{return Ok(())};
        let status: String = cell.try_get("status")?;
        if status != "queued" && status != "running" {
            tx.commit().await?;
            self.release_children(&job, &col).await?;
            let finished: bool = sqlx::query_scalar(
                "select exists(select 1 from runs where id=$1 and status='done')",
            )
            .bind(job.run_id)
            .fetch_one(&self.db)
            .await?;
            if finished
                && !crate::report::table_running(&self.db, &col.table_id.to_string()).await?
            {
                let lines = match &self.on_finish {
                    Some(f) => f(self.db.clone(), col.table_id.to_string()).await,
                    None => None,
                };
                crate::report::post_report(&self.db, &job.run_id.to_string(), lines.as_deref())
                    .await?;
            }
            return Ok(());
        }
        let meta=sqlx::query("select t.workspace_id,w.paused from tables t join workspaces w on w.id=t.workspace_id where t.id=$1").bind(col.table_id).fetch_one(&mut *tx).await?;
        let run_status: Option<String> = sqlx::query_scalar("select status from runs where id=$1")
            .bind(job.run_id)
            .fetch_optional(&mut *tx)
            .await?;
        if run_status.as_deref() != Some("running") {
            return Ok(());
        }
        if meta.try_get::<bool, _>("paused")? {
            tx.commit().await?;
            return self.defer(&job, now + Duration::seconds(30)).await;
        }
        if col.kind == "wait" {
            let old: Option<Value> = cell.try_get("value")?;
            let until = old
                .as_ref()
                .filter(|v| v["data"]["run"] == json!(job.run_id))
                .and_then(|v| v["data"]["until"].as_str())
                .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                .map(|t| t.with_timezone(&Utc));
            let at = until.unwrap_or_else(|| {
                now + Duration::seconds(
                    (col.config["minutes"]
                        .as_f64()
                        .unwrap_or(60.)
                        .clamp(1., 52_560_000.)
                        * 60.) as i64,
                )
            });
            if until.is_none() || now < at - Duration::seconds(1) {
                sqlx::query("update cells set value=$3,updated_at=$4 where row_id=$1 and column_id=$2").bind(job.row_id).bind(job.column_id).bind(json!({"display":format!("Waiting until {}",at.format("%Y-%m-%d %H:%M")),"data":{"until":at.to_rfc3339_opts(chrono::SecondsFormat::Millis,true),"run":job.run_id}})).bind(now).execute(&mut *tx).await?;
                tx.commit().await?;
                return self.defer(&job, at).await;
            }
        }
        let mut values = RowValues::new();
        let source: Value = sqlx::query_scalar("select data from rows where id=$1")
            .bind(job.row_id)
            .fetch_one(&mut *tx)
            .await?;
        values.insert("_source".into(), source);
        values.insert("row_id".into(), json!(job.row_id));
        for r in sqlx::query("select col.key,c.status,c.value from cells c join columns col on col.id=c.column_id where c.row_id=$1 limit 10000").bind(job.row_id).fetch_all(&mut *tx).await?{
            let v:Option<Value>=r.try_get("value")?;
            values.insert(r.try_get("key")?,if r.try_get::<String,_>("status")?=="done"{v.as_ref().and_then(|v|v.get("data").filter(|v|!v.is_null()).or_else(||v.get("display"))).cloned().unwrap_or(Value::Null)}else{Value::Null});
        }
        let ctx = CallOptions {
            managed_routes: Default::default(),
            providers: self.providers.clone(),
            workspace_id: meta.try_get("workspace_id")?,
            run_id: Some(job.run_id),
            row_id: Some(job.row_id),
            column_key: Some(col.key.clone()),
            allow_managed: col.config["fallback"] != false,
            max_cost_usd: col.config["max_cost_usd"].as_f64(),
            spend_as: None,
        };
        // Accounting shares this transaction; live requests use stable cache keys for idempotency.
        let mut out = if !template::truthy(col.run_condition.as_deref(), &values) {
            Outcome::new("skipped", "Skipped", None, 0., "included")
        } else {
            // Its share of the run's priced maximum, reserved (committed) before it runs; settled below.
            // On the guard's own connections: this cell's transaction is open, and with every worker's cell open too,
            // waiting for another connection of the same pool would leave them all waiting on each other.
            let beside = crate::spend::beside(&self.db);
            let share = crate::credits::step_usd_per_row(&col.kind, &col.config).unwrap_or(0.);
            let reserved = share > 0. && sqlx::query_scalar::<_, i32>("update runs set spent_usd=spent_usd+$2 where id=$1 and (max_usd is null or spent_usd+$2<=max_usd+1e-9) returning 1")
                .bind(job.run_id).bind(share).fetch_optional(&beside).await?.is_some();
            if share > 0. && !reserved {
                let max: Option<f64> =
                    sqlx::query_scalar("select max_usd::float8 from runs where id=$1")
                        .bind(job.run_id)
                        .fetch_one(&beside)
                        .await?;
                Outcome::error(format!(
                    "This run reached the most it was priced at (${:.2}), so this cell didn't run. Run it again for a new price.",
                    max.unwrap_or(0.)
                ))
            } else {
                let out = match execute_in(&mut tx, &col, &values, &ctx, now, self.writing()).await
                {
                    Ok(out) => out,
                    Err(e) => {
                        if reserved {
                            // A retry reserves again; its requests' own costs are kept by the spending guard.
                            sqlx::query(
                                "update runs set spent_usd=greatest(spent_usd-$2,0) where id=$1",
                            )
                            .bind(job.run_id)
                            .bind(share)
                            .execute(&beside)
                            .await?;
                        }
                        match e {
                            e @ crate::Error::Database(_) => return Err(e),
                            e @ crate::Error::Retryable(_) if !final_attempt => return Err(e),
                            e => Outcome::error(e.to_string()),
                        }
                    }
                };
                if reserved {
                    sqlx::query(
                        "update runs set spent_usd=greatest(spent_usd-$2+$3,0) where id=$1",
                    )
                    .bind(job.run_id)
                    .bind(share)
                    .bind(out.cost.max(0.))
                    .execute(&beside)
                    .await?;
                }
                out
            }
        };
        let prev: Option<Value> = cell.try_get("value")?;
        let prev_status: Option<String> = cell.try_get("prev_status")?;
        if col.config["diff"] == true && out.status == "done" {
            apply_diff(&mut out, prev.as_ref());
        }
        let was = prev
            .as_ref()
            .filter(|_| prev_status.as_deref() == Some("done"))
            .map(|v| text(&v["display"]));
        let changed = out.status == "done" && was.as_ref().is_some_and(|w| w != &out.display);
        if changed {
            sqlx::query("insert into cell_history(row_id,column_id,value) values($1,$2,$3)")
                .bind(job.row_id)
                .bind(job.column_id)
                .bind(&prev)
                .execute(&mut *tx)
                .await?;
            if let Some(d) = out.data.as_mut().and_then(Value::as_object_mut) {
                d.insert(
                    "_changed".into(),
                    json!(now.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)),
                );
                d.insert("_was".into(), json!(was));
            }
        }
        let mut value = json!({"display":out.display,"data":out.data});
        if changed {
            value["changed"] = json!(now.to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
            value["was"] = json!(was);
        }
        // Run lock makes dependency checks observe all previously completed parents.
        sqlx::query("select id from runs where id=$1 for update")
            .bind(job.run_id)
            .fetch_one(&mut *tx)
            .await?;
        sqlx::query("update cells set status=$3,value=$4,cost_usd=$5,payer=$6,error=$7,column_version=$8,updated_at=$9 where row_id=$1 and column_id=$2")
            .bind(job.row_id).bind(job.column_id).bind(&out.status).bind(value).bind(out.cost).bind(&out.payer).bind(&out.error).bind(col.version).bind(now).execute(&mut *tx).await?;
        let finished:bool=sqlx::query_scalar("update runs set done=done+1,status=case when done+1>=total and status='running' then 'done' else status end,finished_at=case when done+1>=total and status='running' then $2 else finished_at end where id=$1 returning status='done'")
            .bind(job.run_id).bind(now).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        self.release_children(&job, &col).await?;
        if finished && !crate::report::table_running(&self.db, &col.table_id.to_string()).await? {
            let lines = match &self.on_finish {
                Some(f) => f(self.db.clone(), col.table_id.to_string()).await,
                None => None,
            };
            crate::report::post_report(&self.db, &job.run_id.to_string(), lines.as_deref()).await?;
        }
        Ok(())
    }
    async fn defer(&self, job: &CellJob, at: DateTime<Utc>) -> Result<()> {
        gtm_jobs::route::enqueue_many(&self.db, vec![job.job().run_at(at)]).await?;
        Ok(())
    }
    async fn release_children(&self, job: &CellJob, col: &ColumnRecord) -> Result<()> {
        let children:Vec<Uuid>=sqlx::query_scalar("select ch.id from columns ch join runs run on run.table_id=ch.table_id join cells own on own.column_id=ch.id and own.row_id=$2 where run.id=$1 and run.status='running' and $3=any(ch.depends_on) and ch.key=any(run.column_keys) and own.status='queued' and not exists(select 1 from cells c join columns p on p.id=c.column_id where c.row_id=$2 and p.key=any(ch.depends_on) and c.status in ('queued','running')) limit 10000")
            .bind(job.run_id).bind(job.row_id).bind(&col.key).fetch_all(&self.db).await?;
        gtm_jobs::route::enqueue_many(
            &self.db,
            children
                .into_iter()
                .map(|column_id| {
                    CellJob {
                        column_id,
                        ..job.clone()
                    }
                    .job()
                })
                .collect(),
        )
        .await?;
        Ok(())
    }
}
fn hold(reason: &str) -> Outcome {
    let mut out = Outcome::new("on_hold", "On hold", None, 0., "none");
    out.error = Some(reason.into());
    out
}
fn display(v: &Value) -> String {
    if v.is_object() || v.is_array() {
        v.to_string()
    } else {
        text(v)
    }
}
fn context(v: Value) -> gtm_ai::judgments::Context {
    v.as_object()
        .map(|o| o.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default()
}
async fn charge_in(db: &mut PgConnection, ws: Uuid, usd: f64, operation: &str) -> Result<()> {
    crate::credits::charge_in(db, ws, usd, operation, crate::credits::Credits::default()).await
}

async fn execute_in(
    db: &mut PgConnection,
    col: &ColumnRecord,
    values: &RowValues,
    ctx: &CallOptions,
    now: DateTime<Utc>,
    writing: Writing<'_>,
) -> Result<Outcome> {
    let cfg = &col.config;
    let render = |v: &Value| template::render(v, values);
    match col.kind.as_str() {
        "formula" | "code" => {
            let v = if col.kind == "code" {
                template::eval_code(cfg["code"].as_str().unwrap_or(""), values)?
            } else {
                template::eval_formula(cfg["expr"].as_str().unwrap_or(""), values)?
            };
            let flat = v.as_object().filter(|o| {
                o.values()
                    .all(|v| v.is_null() || v.is_string() || v.is_number() || v.is_boolean())
            });
            let d = if col.kind == "formula" {
                flat.map_or_else(
                    || display(&v),
                    |o| {
                        o.values()
                            .filter(|v| !v.is_null() && *v != "")
                            .map(text)
                            .collect::<Vec<_>>()
                            .join(", ")
                    },
                )
            } else {
                display(&v).chars().take(200).collect()
            };
            Ok(Outcome::new("done", d, Some(v), 0., "included"))
        }
        "enrichment" | "lookup" => {
            let op = if col.kind == "lookup" {
                crate::lookup_op::lookup_operation(
                    cfg["endpoint"].as_str().unwrap_or(""),
                    cfg["method"].as_str(),
                )
            } else {
                crate::registry::get_operation(cfg["op"].as_str().unwrap_or(""))?
            };
            let r = data::call_in(db, &op, &render(&cfg["input"]), ctx, now).await?;
            if r.kind == "error" {
                if r.hold {
                    return Ok(hold(r.message.as_deref().unwrap_or("On hold")));
                }
                if r.retryable == Some(true) {
                    return Err(crate::Error::Retryable(
                        r.message.clone().unwrap_or_default(),
                    ));
                }
                let mut out = Outcome::error(r.message.clone().unwrap_or_default());
                out.payer = r.payer.clone();
                return Ok(out);
            }
            if r.kind == "miss" {
                return Ok(Outcome::new(
                    "no_result",
                    if col.kind == "lookup" {
                        "No data found"
                    } else {
                        "No result"
                    },
                    None,
                    r.cost_usd,
                    &r.payer,
                ));
            }
            let mut d = r.data.clone().unwrap_or(Value::Null);
            let label = if col.kind == "lookup" {
                d = crate::api_step::pick(&d, &cfg["pick"]);
                cfg["pick"]
                    .as_object()
                    .and_then(|_| d.as_object())
                    .and_then(|o| o.values().find(|v| !v.is_null()))
                    .map_or("Found".into(), |v| display(v).chars().take(200).collect())
            } else if let (Some(words), Some(items)) = (cfg["match_words"].as_array(), d.as_array())
            {
                let items = items
                    .iter()
                    .filter(|p| {
                        words.iter().any(|w| {
                            p.to_string()
                                .to_lowercase()
                                .contains(&text(w).to_lowercase())
                        })
                    })
                    .cloned()
                    .collect::<Vec<_>>();
                if items.is_empty() {
                    return Ok(Outcome::new(
                        "no_result",
                        "No matching posts",
                        None,
                        r.cost_usd,
                        &r.payer,
                    ));
                }
                let s = format!(
                    "{} {}",
                    items.len(),
                    if items.len() == 1 { "post" } else { "posts" }
                );
                d = json!(items);
                s
            } else {
                op.display(&d)
            };
            Ok(Outcome::new("done", label, Some(d), r.cost_usd, &r.payer))
        }
        "waterfall" => waterfall(db, cfg, values, ctx, now).await,
        "judge" => {
            let j = crate::managed::judge(
                ctx.providers.as_ref(),
                &text(&render(&cfg["question"])),
                &context(render(cfg.get("context").unwrap_or(&json!({})))),
                cfg["accept_above"].as_f64().unwrap_or(0.75),
                cfg["reject_below"].as_f64().unwrap_or(0.35),
                &ctx.workspace_id.to_string(),
            )
            .await
            .map_err(|e| crate::Error::Retryable(e.to_string()))?;
            if !crate::spend::metered(ctx.providers.as_ref()) {
                charge_in(db, ctx.workspace_id, j.cost_usd, "judge").await?;
            }
            let cost = j.cost_usd;
            let probability = j.probability;
            let verdict = j.verdict.clone();
            let mut d = serde_json::to_value(j)?;
            d.as_object_mut().map(|o| o.remove("costUsd"));
            let label = if template::is_truthy(&cfg["tiers"]) {
                let n = if cfg["tiers"] == true {
                    3.
                } else {
                    cfg["tiers"].as_f64().unwrap_or(3.).clamp(2., 5.)
                };
                let rb = cfg["reject_below"].as_f64().unwrap_or(0.35);
                let tier = if probability < rb {
                    0
                } else {
                    (n - ((probability - rb) / (1. - rb) * n).floor()).clamp(1., n) as i64
                };
                let label = if tier == 0 {
                    "Not a fit".into()
                } else {
                    format!("Tier {tier}")
                };
                d["tier"] = if tier == 0 { Value::Null } else { json!(tier) };
                d["label"] = json!(label);
                label
            } else {
                format!("{probability:.2} · {verdict}")
            };
            Ok(Outcome::new(
                "done",
                label,
                Some(d),
                cost,
                if cost > 0. { "managed" } else { "included" },
            ))
        }
        "branch" => {
            if let Some(rules) = cfg["rules"].as_array() {
                for rule in rules {
                    if template::truthy(rule["when"].as_str(), values) {
                        let label = text(&rule["label"]);
                        return Ok(Outcome::new(
                            "done",
                            &label,
                            Some(
                                json!({"label":label,"why":format!("Because {}",template::readable(rule["when"].as_str()))}),
                            ),
                            0.,
                            "included",
                        ));
                    }
                }
                let label = cfg["else"].as_str().unwrap_or("Other");
                return Ok(Outcome::new(
                    "done",
                    label,
                    Some(json!({"label":label,"why":"No rule matched"})),
                    0.,
                    "included",
                ));
            }
            let labels = cfg["ai"]["labels"]
                .as_array()
                .into_iter()
                .flatten()
                .map(text)
                .collect::<Vec<_>>();
            let c = gtm_ai::judgments::mock_classify(
                &text(&render(&cfg["ai"]["question"])),
                &labels,
                &context(render(&cfg["ai"]["context"])),
            );
            let label = text(&c["label"]);
            Ok(Outcome::new(
                "done",
                &label,
                Some(json!({"label":label,"why":format!("AI chose {label}")})),
                0.,
                "included",
            ))
        }
        "ai" => {
            let c = render(cfg.get("context").unwrap_or(&json!({})));
            // The company's own key first (the app's askCompanyAi): a refused or out-of-credit key waits with why.
            let own = match writing.writer {
                Some(w) => {
                    // Only columns marked as outreach copy (`copy_check`) start from the short cold-line length.
                    let p = gtm_ai::writer::field_prompt(
                        &text(&render(&cfg["prompt"])),
                        &c,
                        cfg.get("output_schema"),
                        cfg["copy_check"] == true,
                    );
                    w(writing.db.clone(), ctx.workspace_id.to_string(), p).await
                }
                None => Written::NoKey,
            };
            let mut out = match own {
                Written::Text(t) => {
                    let found = t.find('{').zip(t.rfind('}')).filter(|(a, b)| b >= a);
                    match found.and_then(|(a, b)| serde_json::from_str::<Value>(&t[a..=b]).ok()) {
                        Some(v) => v,
                        None => return Ok(Outcome::error("The writer did not return JSON")),
                    }
                }
                Written::Refused(why) => return Ok(hold(&why)),
                Written::Failed(why) => return Ok(Outcome::error(why)),
                Written::NoKey if !writing.connected => {
                    return Ok(hold(
                        "Waiting for your Claude or ChatGPT · reconnect it to carry on",
                    ));
                }
                Written::NoKey => gtm_ai::writer::mock_write(&c),
            };
            let d = out
                .get("text")
                .or_else(|| out.as_object().and_then(|o| o.values().next()))
                .map_or(String::new(), text);
            // A blank left in it stops the row; length and dashes are style the instruction may ask for, so they are
            // noted with the text and never throw it away.
            let mut notes = vec![];
            if cfg["copy_check"] == true {
                let problems = gtm_ai::writer::copy_problems(&d);
                if gtm_ai::writer::unfilled(&d) {
                    let mut o =
                        Outcome::new("error", "Failed post-check", Some(out), 0., "included");
                    o.error = Some(problems.join(", "));
                    return Ok(o);
                }
                notes = problems;
            }
            if out.is_object() {
                let count = c.as_object().map_or(0, |o| o.len());
                let detail = if count > 0 {
                    count.to_string()
                } else {
                    "the row's".into()
                };
                let mut steps = vec![
                    json!({"step":"The AI wrote it","detail":format!("{detail} values given"),"ms":0}),
                ];
                if cfg["copy_check"] == true {
                    let detail = if notes.is_empty() {
                        "nothing left blank, length, dashes".to_owned()
                    } else {
                        format!("kept as written: {}", notes.join(", "))
                    };
                    steps.push(json!({"step":"Checked the copy","detail":detail,"ms":0}))
                }
                out["_trace"] = json!({"steps":steps})
            }
            Ok(Outcome::new("done", d, Some(out), 0., "included"))
        }
        "research" => {
            if cfg["report"].is_object() {
                let o = render(&cfg["report"]);
                let (r, cost) = crate::managed::research_report(
                    ctx.providers.as_ref(),
                    &text(&o["company"]),
                    &text(&o["domain"]),
                    &o,
                    &ctx.workspace_id.to_string(),
                    now,
                )
                .await
                .map_err(|e| crate::Error::Retryable(e.to_string()))?;
                if !crate::spend::metered(ctx.providers.as_ref()) {
                    charge_in(db, ctx.workspace_id, cost, "research").await?;
                }
                return Ok(Outcome::new(
                    "done",
                    text(&r["summary"]),
                    Some(r),
                    cost,
                    "managed",
                ));
            }
            let asked = text(&render(&cfg["question"]));
            let fields = cfg
                .get("fields")
                .filter(|v| !v.is_null())
                .cloned()
                .map(context);
            let r = crate::managed::research(
                ctx.providers.as_ref(),
                &asked,
                fields.as_ref(),
                &ctx.workspace_id.to_string(),
            )
            .await
            .map_err(|e| crate::Error::Retryable(e.to_string()))?;
            let cost = r["costUsd"].as_f64().unwrap_or(0.);
            if !crate::spend::metered(ctx.providers.as_ref()) {
                charge_in(db, ctx.workspace_id, cost, "research").await?;
            }
            let a = &r["answer"];
            let picked = cfg["pick"]
                .as_str()
                .and_then(|k| a.get(k))
                .map(text)
                .unwrap_or_default();
            let d = if !picked.trim().is_empty() {
                let mut cs = picked.trim().chars();
                cs.next().map_or(String::new(), |c| {
                    format!("{}{}", c.to_uppercase(), cs.as_str())
                })
            } else if a.is_string() {
                text(a)
            } else {
                a.get("summary").map_or_else(|| a.to_string(), text)
            };
            let mut data = if a.is_object() {
                a.clone()
            } else {
                json!({"answer":a})
            };
            let citations = r["citations"].as_array().cloned().unwrap_or_default();
            let n = citations.len();
            let hosts = citations
                .iter()
                .take(3)
                .map(|c| {
                    text(&c["url"])
                        .trim_start_matches("https://")
                        .trim_start_matches("http://")
                        .trim_start_matches("www.")
                        .split('/')
                        .next()
                        .unwrap_or("")
                        .to_owned()
                })
                .collect::<Vec<_>>()
                .join(", ");
            data["citations"] = json!(citations);
            data["_trace"] = json!({"steps":[{"step":"Searched the web","detail":asked.chars().take(200).collect::<String>(),"ms":0},{"step":format!("Read {n} {}",if n==1{"source"}else{"sources"}),"detail":hosts,"ms":0},{"step":"Answered","detail":"","ms":0}],"confidence":if n>=3{"high"}else if n>=1{"medium"}else{"low"}});
            Ok(Outcome::new("done", d, Some(data), cost, "managed"))
        }
        "wait" => {
            let m = cfg["minutes"].as_f64().unwrap_or(60.);
            let label = if m >= 1440. {
                format!("{} d", (m / 1440. + 0.5).floor())
            } else if m >= 60. {
                format!("{} h", (m / 60. + 0.5).floor())
            } else {
                format!("{m} min")
            };
            Ok(Outcome::new(
                "done",
                format!("Waited {label}"),
                Some(json!({"waited":m})),
                0.,
                "included",
            ))
        }
        "api" if ctx.providers.is_some() && crate::api_step::changes(cfg) => {
            api_change(db, writing.db, col, values, ctx).await
        }
        "api" => {
            let r = if ctx.providers.is_some() {
                crate::api_step::call_live(db, ctx.workspace_id, cfg, values).await?
            } else {
                crate::api_step::call_api(cfg, values, None)?
            };
            if r["retry"] == true {
                return Err(crate::Error::Retryable(text(&r["error"])));
            }
            if r["error"].is_string() {
                let mut o = Outcome::error(text(&r["error"]));
                o.payer = "client".into();
                return Ok(o);
            }
            Ok(Outcome::new(
                "done",
                text(&r["display"]),
                Some(r["data"].clone()),
                0.,
                "client",
            ))
        }
        "link" => link(db, cfg, values).await,
        _ => Ok(Outcome::error(format!(
            "Cannot run column kind {}",
            col.kind
        ))),
    }
}
/// The standing yes for one API column, for exactly the request it makes now: an edited step asks again.
pub fn api_rule(col: &ColumnRecord) -> String {
    use sha2::{Digest, Sha256};
    let c = &col.config;
    let h = Sha256::digest(
        json!([c["url"], c["method"], c["headers"], c["body"]])
            .to_string()
            .as_bytes(),
    );
    format!("api.column:{}:{}", col.id, hex::encode(&h[..8]))
}
/// Run a column's rows that wait for a yes, now that a person gave it.
pub async fn run_held_api(db: &PgPool, table: &str, key: &str) -> Result<()> {
    let rows: Vec<Uuid> = sqlx::query_scalar(
        "select c.row_id from cells c join columns col on col.id=c.column_id where c.table_id=$1 and col.key=$2 and c.status='on_hold'",
    )
    .bind(crate::id(table)?)
    .bind(key)
    .fetch_all(db)
    .await?;
    if !rows.is_empty() {
        crate::runs::create_run(db, table, &[key.to_owned()], "ui", Some(&rows), false).await?;
    }
    Ok(())
}

/// The external-action kind of an API column's request that changes something.
pub const API_KIND: &str = "api.column";

/// An API step that can change something outside (POST, PUT, PATCH, DELETE): only on a run a person started, or with
/// their standing yes for this column; claimed per row and run before it leaves, on its own connection so the claim
/// survives a crash of the cell; a lost answer is unsure, never queued again.
async fn api_change(
    db: &mut PgConnection,
    pool: &PgPool,
    col: &ColumnRecord,
    values: &RowValues,
    ctx: &CallOptions,
) -> Result<Outcome> {
    use gtm_db::effects::{self, Act, Fail, Key, Who};
    // The claim's own connections: this cell's transaction is open, and with every worker's cell open too, waiting for
    // another connection of the same pool would leave them waiting on each other.
    let pool = &crate::spend::beside(pool);
    let co = ctx.workspace_id.to_string();
    let by: Option<String> = sqlx::query_scalar("select triggered_by from runs where id=$1")
        .bind(ctx.run_id)
        .fetch_optional(&mut *db)
        .await?;
    let rule = api_rule(col);
    let host = text(&col.config["url"])
        .trim_start_matches("https://")
        .split('/')
        .next()
        .unwrap_or("")
        .to_owned();
    // A person clicked run on this column: that is the yes. Runs the app or an AI started wait for one.
    if by.as_deref() != Some("ui") && !effects::rule_on(pool, &co, &rule).await? {
        ask_api(pool, &co, col, &rule, &host).await?;
        return Ok(hold(&format!(
            "“{}” sends to {host}: say yes in Work, or run it yourself",
            col.name
        )));
    }
    let row = ctx.row_id.map(|r| r.to_string()).unwrap_or_default();
    let run = ctx.run_id.map(|r| r.to_string()).unwrap_or_default();
    let method = crate::api_step::method_of(&col.config);
    let act = effects::act(
        pool,
        &Key::new(&co, API_KIND, format!("{}:{row}", col.id), &run),
        &Who::approval(None, if by.as_deref() == Some("ui") { format!("run:{run}") } else { format!("rule:{rule}") }),
        &format!("“{}” to {host}", col.name),
        // The address as the step has it: never a filled-in secret.
        &json!({ "table": col.table_id, "row": row, "column": col.key, "method": method, "url": col.config["url"] }),
        |t| async move {
            let cfg = crate::api_step::with_idem(&col.config, &t.idem);
            let r = crate::api_step::call_live(db, ctx.workspace_id, &cfg, values)
                .await
                .map_err(|e| Fail::Refused(e.to_string()))?;
            match r["error"].as_str() {
                None => Ok((None, r)),
                // It answered yes and only the reading failed.
                Some(_) if r["went"] == true => Ok((None, r)),
                Some(e) if r["unsure"] == true => Err(Fail::Uncertain(e.to_owned())),
                Some(e) => Err(Fail::Refused(e.to_owned())),
            }
        },
    )
    .await?;
    let client = |mut o: Outcome| {
        o.payer = "client".into();
        o
    };
    Ok(match act {
        Act::Did(_, r) | Act::Already(effects::Saved { result: r, .. }) => {
            if let Some(e) = r["error"].as_str() {
                client(Outcome::error(e.to_owned()))
            } else {
                let shown = text(&r["display"]);
                Outcome::new(
                    "done",
                    if shown.is_empty() {
                        "Sent".into()
                    } else {
                        shown
                    },
                    Some(r["data"].clone()),
                    0.,
                    "client",
                )
            }
        }
        Act::Busy => client(Outcome::error(format!("It's going to {host} right now"))),
        Act::Refused(e) => client(Outcome::error(e)),
        Act::Uncertain(_) => client(Outcome::error(format!(
            "It may have reached {host}: check there first. Work has the card"
        ))),
    })
}
/// One card per column: its rows wait until a person says yes.
async fn ask_api(
    pool: &PgPool,
    co: &str,
    col: &ColumnRecord,
    rule: &str,
    host: &str,
) -> Result<()> {
    sqlx::query(
        "insert into needs_attention (company_id, id, agent, grp, title, sub, primary_action, secondary_action, source, action, alt_action)
           values ($1::uuid, $2, 'outbound', 'needs', $3, $4, $5, $6, $2, $7, $8)
         on conflict (company_id, id) do update set grp = 'needs', done_at = null, title = excluded.title, sub = excluded.sub,
           primary_action = excluded.primary_action, secondary_action = excluded.secondary_action, action = excluded.action, alt_action = excluded.alt_action
         where needs_attention.grp <> 'needs' or needs_attention.action is distinct from excluded.action",
    )
    .bind(co)
    .bind(format!("api:{}", col.id))
    .bind(format!("Send “{}” to {host}?", col.name))
    .bind("This column changes something outside the app, once per row. Its rows wait for your yes.")
    .bind(json!({ "label": "Send them" }))
    .bind(json!({ "label": "Always send" }))
    .bind(json!({ "kind": "action", "name": "effects.runApi", "body": { "table": col.table_id, "column": col.key }, "say": "Sending" }))
    .bind(json!({ "kind": "action", "name": "effects.runApi", "body": { "table": col.table_id, "column": col.key, "always": rule }, "say": "Sending, and from now on" }))
    .execute(pool)
    .await?;
    Ok(())
}

/// Node `who`: the provider a step asked for, else the one that answered, else the step's usual one. A result with
/// no provider (an error before any call) says "none", which is no one.
fn who(op: &str, asked: Option<&str>, answered: Option<&str>) -> Option<String> {
    gtm_providers::names::provider_name(
        asked
            .or(answered.filter(|p| !p.is_empty() && *p != "none"))
            .or_else(|| gtm_providers::names::default_provider(op)),
    )
}
async fn waterfall(
    db: &mut PgConnection,
    cfg: &Value,
    values: &RowValues,
    ctx: &CallOptions,
    now: DateTime<Utc>,
) -> Result<Outcome> {
    if cfg["wtype"].is_string() {
        return typed_waterfall(db, cfg, values, ctx, now).await;
    }
    let mut cost = 0.;
    let mut tried = vec![];
    let mut chain = vec![];
    // Outbound's email steps follow the workspace's settings: Automatic (one routed call, cheapest first) or the
    // customer's own order of named providers; their verifier; catch-all check; role and free-mail filters; cap. A
    // column can keep its own order; otherwise the workspace's.
    let mut steps: Vec<Value> = cfg["steps"].as_array().cloned().unwrap_or_default();
    let mut verify = cfg.get("verify").filter(|v| !v.is_null()).cloned();
    let is_email = steps.iter().any(|st| st["op"] == "email.find");
    let prefs = if is_email {
        let mut p = crate::email_prefs::stored(
            db,
            ctx.workspace_id,
            cfg["agent"].as_str().unwrap_or("outbound"),
        )
        .await?;
        if let Some(own) = cfg["prefs"].as_object() {
            if !p.is_object() {
                p = json!({});
            }
            for (k, v) in own {
                p[k] = v.clone();
            }
        }
        Some(crate::email_prefs::Prefs::from_value(&p))
    } else {
        None
    };
    // Regional: with a region (fixed, or each row's country), the order that has found most there; Automatic becomes
    // that measured order of the providers switched on.
    let region = crate::regions::column_region(cfg, values);
    if let Some(p) = prefs.as_ref().filter(|p| p.custom || region.is_some()) {
        let mut out = vec![];
        for st in steps {
            if st["op"] != "email.find" {
                out.push(st);
                continue;
            }
            let inp = template::render(&st["input"], values);
            let li = inp["linkedin_url"]
                .as_str()
                .unwrap_or("")
                .to_lowercase()
                .contains("linkedin.com/in/");
            let named = !text(&inp["full_name"]).trim().is_empty()
                && !text(&inp["domain"]).trim().is_empty();
            let order = crate::regions::regional(
                db,
                p.custom_order(li, named),
                |k| gtm_providers::names::provider_name(Some(k)).unwrap_or_else(|| (*k).to_owned()),
                "email",
                region.as_deref(),
            )
            .await?;
            for provider in order {
                let mut input = st["input"].clone();
                input["provider"] = json!(provider);
                out.push(json!({ "op": "email.find.via", "input": input }));
            }
        }
        steps = out;
    }
    if let (Some(p), Some(v)) = (prefs.as_ref(), verify.as_mut())
        && (p.custom || p.verifier != "millionverifier")
    {
        v["op"] = json!("email.verify.via");
        v["input"]["provider"] = json!(p.verifier);
    }
    let cap = prefs.as_ref().map_or_else(
        || cfg["max_cost_usd"].as_f64().unwrap_or(f64::INFINITY),
        |p| p.cap_usd,
    );
    for step in &steps {
        if cost >= cap {
            chain.push(json!({"provider":null,"result":"stopped at the spend cap"}));
            break;
        }
        let op = crate::registry::get_operation(step["op"].as_str().unwrap_or(""))?;
        let mut call = ctx.clone();
        call.max_cost_usd = Some(cap - cost);
        let r = data::call_in(
            db,
            &op,
            &template::render(&step["input"], values),
            &call,
            now,
        )
        .await?;
        cost += r.cost_usd;
        if r.hold {
            return Ok(hold(r.message.as_deref().unwrap_or("On hold")));
        }
        tried.push(format!("{}:{}", op.id, r.kind));
        let provider = who(
            &op.id,
            step["input"]["provider"].as_str(),
            r.provider.as_deref(),
        );
        chain.push(json!({"provider":provider,"result":if r.kind=="hit"{"found"}else if r.kind=="miss"{"no result"}else{"error"}}));
        if r.kind != "hit" {
            continue;
        }
        let mut d = r.data.clone().unwrap_or(json!({}));
        let mut label = op.display(&d);
        if let Some(verify) = verify.as_ref() {
            let vop = crate::registry::get_operation(verify["op"].as_str().unwrap_or(""))?;
            let mut vvalues = values.clone();
            vvalues.insert("__value".into(), d.clone());
            call.max_cost_usd = Some((cap - cost).max(0.));
            let v = data::call_in(
                db,
                &vop,
                &template::render(&verify["input"], &vvalues),
                &call,
                now,
            )
            .await?;
            cost += v.cost_usd;
            let said = v
                .data
                .as_ref()
                .and_then(|d| d["status"].as_str())
                .map(str::to_owned);
            let shown = said.clone().unwrap_or_else(|| {
                if v.kind == "hit" {
                    "checked"
                } else {
                    "not checked"
                }
                .into()
            });
            chain.push(json!({"provider":who(&vop.id, verify["input"]["provider"].as_str(), v.provider.as_deref()),"result":shown.replacen('_',"-",1),"verify":true}));
            // A step may keep its own list.
            let list = step
                .get("accept")
                .or(verify.get("accept"))
                .cloned()
                .unwrap_or(json!(["valid"]));
            let mut status = said.clone();
            let mut accepted = v.kind == "hit"
                && list
                    .as_array()
                    .is_some_and(|a| status.as_deref().is_some_and(|s| a.iter().any(|x| x == s)));
            // A catch-all address checked a second way; a confirmed one is kept.
            if !accepted
                && v.kind == "hit"
                && status.as_deref() == Some("catch_all")
                && prefs.as_ref().is_some_and(|p| p.catch_all)
            {
                let cop = crate::registry::get_operation("email.verify.via")?;
                call.max_cost_usd = Some((cap - cost).max(0.));
                let c = data::call_in(
                    db,
                    &cop,
                    &json!({ "provider": crate::email_prefs::CATCH_ALL_KEY, "email": d["email"] }),
                    &call,
                    now,
                )
                .await?;
                cost += c.cost_usd;
                let ok2 =
                    c.kind == "hit" && c.data.as_ref().is_some_and(|x| x["status"] == "valid");
                chain.push(json!({
                    "provider": who(&cop.id, None, c.provider.as_deref()).unwrap_or_else(|| crate::email_prefs::CATCH_ALL_NAME.into()),
                    "result": if ok2 { "catch-all confirmed" } else { "catch-all not confirmed" },
                    "verify": true
                }));
                if ok2 {
                    accepted = true;
                    status = Some("valid".into());
                }
            }
            // Role and free-mail addresses don't go into cold campaigns, when the customer says so.
            if accepted && let Some(p) = prefs.as_ref() {
                let em = text(&d["email"]).to_lowercase();
                let vd = v.data.clone().unwrap_or(Value::Null);
                if p.drop_role
                    && (template::is_truthy(&vd["role"]) || crate::email_prefs::role_address(&em))
                {
                    chain.push(json!({"provider":null,"result":"role address, dropped"}));
                    tried.push("verify:role".into());
                    continue;
                }
                let domain = em.split_once('@').map_or("", |x| x.1);
                if p.drop_free
                    && (template::is_truthy(&vd["free"]) || crate::email_prefs::free_mail(domain))
                {
                    chain.push(json!({"provider":null,"result":"free mail, dropped"}));
                    tried.push("verify:free".into());
                    continue;
                }
            }
            if !accepted {
                tried.push(format!(
                    "verify:{}",
                    status.unwrap_or_else(|| v.kind.clone())
                ));
                continue;
            }
            let status = status.unwrap_or_default();
            d["verified"] = json!(status);
            label = format!("{label} · {status}");
        }
        d["tried"] = json!(tried);
        d["chain"] = json!(chain);
        return Ok(Outcome::new("done", label, Some(d), cost, &r.payer));
    }
    Ok(Outcome::new(
        "no_result",
        "Not found",
        Some(json!({"tried":tried,"chain":chain})),
        cost,
        "managed",
    ))
}
async fn link(db: &mut PgConnection, cfg: &Value, values: &RowValues) -> Result<Outcome> {
    let v = text(&template::render(&cfg["match"], values))
        .trim()
        .to_lowercase();
    let v = v
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.")
        .trim_end_matches('/');
    if v.is_empty() {
        return Ok(Outcome::new(
            "skipped",
            "Nothing to match",
            None,
            0.,
            "included",
        ));
    }
    let hits:Vec<Uuid>=sqlx::query_scalar("select c.row_id from cells c join columns col on col.id=c.column_id join rows r on r.id=c.row_id where col.table_id=$1 and col.key=$2 and c.status='done' and r.archived_at is null and (case when $4 then position($3 in regexp_replace(regexp_replace(lower(trim(c.value->>'display')), '^https?://(www\\.)?', ''), '/+$', ''))>0 else regexp_replace(regexp_replace(lower(trim(c.value->>'display')), '^https?://(www\\.)?', ''), '/+$', '')=$3 end) order by r.position")
        .bind(crate::id(cfg["table_id"].as_str().unwrap_or(""))?).bind(cfg["there"].as_str().unwrap_or("")).bind(v).bind(cfg["op"]=="contains").fetch_all(&mut *db).await?;
    if cfg["take"] == "__count" {
        let label = cfg["say"]
            .as_array()
            .and_then(|a| a.get(usize::from(!hits.is_empty())))
            .map_or_else(|| hits.len().to_string(), text);
        return Ok(Outcome::new(
            "done",
            label,
            Some(json!({"count":hits.len(),"rows":hits.iter().take(50).collect::<Vec<_>>()})),
            0.,
            "included",
        ));
    }
    let Some(first) = hits.first() else {
        return Ok(Outcome::new("no_result", "No match", None, 0., "included"));
    };
    if cfg["all"] == true {
        let vals:Vec<String>=sqlx::query_scalar("select c.value->>'display' from cells c join columns col on col.id=c.column_id join rows r on r.id=c.row_id where c.row_id=any($1) and col.key=$2 and c.status='done' and coalesce(c.value->>'display','')<>'' order by r.position").bind(&hits).bind(cfg["take"].as_str().unwrap_or("")).fetch_all(db).await?;
        return Ok(Outcome::new(
            if vals.is_empty() { "no_result" } else { "done" },
            if vals.is_empty() {
                "Matches have no value".into()
            } else {
                vals.join(", ")
            },
            Some(json!({"values":vals,"matches":hits.len()})),
            0.,
            "included",
        ));
    }
    let records=sqlx::query("select col.key,c.value from cells c join columns col on col.id=c.column_id where c.row_id=$1 and c.status='done' order by col.position limit 10000").bind(first).fetch_all(db).await?;
    if cfg["take"] == "__row" {
        let mut row = serde_json::Map::new();
        let mut labels = vec![];
        for (n, r) in records.iter().enumerate() {
            let val: Option<Value> = r.try_get("value")?;
            let val = val.unwrap_or(Value::Null);
            let label = text(&val["display"]);
            if n < 3 && !label.is_empty() {
                labels.push(label.clone())
            }
            row.insert(r.try_get("key")?, json!(label));
        }
        row.insert("_matches".into(), json!(hits.len()));
        return Ok(Outcome::new(
            "done",
            labels.join(" · "),
            Some(json!(row)),
            0.,
            "included",
        ));
    }
    let got = records
        .iter()
        .find(|r| r.get::<String, _>("key") == cfg["take"].as_str().unwrap_or(""));
    let Some(got) = got else {
        return Ok(Outcome::new(
            "no_result",
            "Match has no value",
            Some(json!({"rows":[first]})),
            0.,
            "included",
        ));
    };
    let val: Option<Value> = got.try_get("value")?;
    let val = val.unwrap_or(Value::Null);
    let data = val
        .get("data")
        .filter(|v| !v.is_null())
        .unwrap_or(&val["display"]);
    Ok(Outcome::new(
        "done",
        text(&val["display"]),
        Some(
            json!({"value":data,"rows":hits.iter().take(50).collect::<Vec<_>>(),"matches":hits.len()}),
        ),
        0.,
        "included",
    ))
}
fn apply_diff(out: &mut Outcome, prev: Option<&Value>) {
    let arr = out
        .data
        .as_ref()
        .and_then(|d| d.as_array().or_else(|| d["tools"].as_array()))
        .cloned()
        .unwrap_or_default();
    let list = arr.iter().map(text).collect::<Vec<_>>();
    let before = prev.and_then(|v| {
        v["data"]
            .as_array()
            .or_else(|| v["data"]["tools"].as_array())
    });
    let added = before
        .map(|b| {
            list.iter()
                .filter(|s| !b.iter().any(|v| text(v) == **s))
                .cloned()
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let removed = before
        .map(|b| {
            b.iter()
                .map(text)
                .filter(|s| !list.contains(s))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let fired = !added.is_empty() || !removed.is_empty();
    out.display = if before.is_none() {
        format!("{} tools · watching for changes", list.len())
    } else if fired {
        format!(
            "Yes · {}",
            [("added", &added), ("removed", &removed)]
                .into_iter()
                .filter(|(_, v)| !v.is_empty())
                .map(|(k, v)| format!(
                    "{k} {}",
                    v.iter().take(3).cloned().collect::<Vec<_>>().join(", ")
                ))
                .collect::<Vec<_>>()
                .join("; ")
        )
    } else {
        "No change".into()
    };
    out.data = Some(json!({"tools":list,"added":added,"removed":removed,"fired":fired}));
}

async fn typed_waterfall(
    db: &mut PgConnection,
    cfg: &Value,
    values: &RowValues,
    ctx: &CallOptions,
    now: DateTime<Utc>,
) -> Result<Outcome> {
    let t = cfg["wtype"].as_str().unwrap_or("");
    let def = &crate::waterfall::TYPES[t];
    let mut prefs: Value = sqlx::query_scalar(
        "select prefs from waterfall_prefs where workspace_id=$1 and agent=$2 and type=$3",
    )
    .bind(ctx.workspace_id)
    .bind(cfg["agent"].as_str().unwrap_or("outbound"))
    .bind(t)
    .fetch_optional(&mut *db)
    .await?
    .unwrap_or(json!({}));
    if let Some(p) = cfg["prefs"].as_object() {
        for (k, v) in p {
            prefs[k] = v.clone();
        }
    }
    let input = template::render(cfg.get("input").unwrap_or(&json!({})), values);
    let have = crate::waterfall::have(&input);
    let all = def["providers"].as_array().cloned().unwrap_or_default();
    let mut providers = if prefs["mode"] == "custom" {
        prefs["providers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|p| p["on"] == true && p["removed"] != true)
            .filter_map(|p| all.iter().find(|a| a["key"] == p["key"]).cloned())
            .collect::<Vec<_>>()
    } else {
        let mut p = all;
        p.sort_by(|a, b| {
            a["usd"]
                .as_f64()
                .unwrap_or(0.)
                .total_cmp(&b["usd"].as_f64().unwrap_or(0.))
        });
        p
    };
    providers.retain(|p| {
        p["accepts"]
            .as_array()
            .is_some_and(|a| a.iter().any(|a| have.iter().any(|h| a == h)))
    });
    // Regional: the order that has found most in this row's region (or the column's fixed region).
    let region = crate::regions::column_region(cfg, values);
    let providers =
        crate::regions::regional(db, providers, |p| text(&p["name"]), t, region.as_deref()).await?;
    let cap = prefs["cap_usd"]
        .as_f64()
        .unwrap_or(def["cap"].as_f64().unwrap_or(0.3))
        .clamp(0.001, 2.);
    let mut cost = 0.;
    let mut chain = vec![];
    let mut tried = vec![];
    if providers.is_empty() {
        return Ok(Outcome::new(
            "no_result",
            "Not enough to search with",
            Some(json!({"tried":tried,"chain":chain})),
            0.,
            "managed",
        ));
    }
    for p in providers {
        if cost >= cap {
            chain.push(json!({"provider":null,"result":"stopped at the spend cap"}));
            break;
        }
        let mut i = input.clone();
        i["type"] = json!(t);
        i["provider"] = p["key"].clone();
        let mut call = ctx.clone();
        call.max_cost_usd = Some((cap - cost).max(0.));
        let r = data::call_in(
            db,
            &crate::registry::get_operation("wf.find")?,
            &i,
            &call,
            now,
        )
        .await?;
        cost += r.cost_usd;
        if r.hold {
            return Ok(hold(r.message.as_deref().unwrap_or("On hold")));
        }
        tried.push(format!("{}:{}", text(&p["key"]), r.kind));
        chain.push(json!({"provider":p["name"],"result":if r.kind=="hit"{"found"}else if r.kind=="miss"{"no result"}else{"error"}}));
        if r.kind != "hit" {
            continue;
        }
        let mut d = r.data.clone().unwrap_or(json!({}));
        if t == "phone" && (prefs["check"].is_string() || prefs["mobile_only"] == true) {
            let mut line = d.get("line_type").cloned().unwrap_or(Value::Null);
            if let Some(check) = prefs["check"].as_str() {
                let c = data::call_in(
                    db,
                    &crate::registry::get_operation("wf.check")?,
                    &json!({"provider":check,"phone":d["phone"]}),
                    &call,
                    now,
                )
                .await?;
                cost += c.cost_usd;
                if c.kind == "hit" {
                    if let Some(l) = c.data.as_ref().and_then(|v| v.get("line_type")) {
                        line = l.clone()
                    }
                    let valid = c.data.as_ref().is_some_and(|v| v["valid"] == true);
                    chain.push(json!({"provider":gtm_providers::names::provider_name(Some(check)),"result":if valid{format!("valid{}",if line.is_null(){String::new()}else{format!(" · {}",text(&line))})}else{"invalid".into()},"verify":true}));
                    if !valid {
                        tried.push("check:invalid".into());
                        continue;
                    }
                } else {
                    chain.push(json!({"provider":gtm_providers::names::provider_name(Some(check)),"result":"not checked","verify":true}))
                }
            }
            if prefs["mobile_only"] == true && !line.is_null() && line != "mobile" {
                chain.push(json!({"provider":null,"result":format!("{}, skipped",text(&line))}));
                tried.push("check:landline".into());
                continue;
            }
            d["line_type"] = line;
        }
        let label = match t {
            "phone" => format!(
                "{}{}",
                text(&d["phone"]),
                d["line_type"]
                    .as_str()
                    .map_or(String::new(), |l| format!(" · {l}"))
            ),
            "personal_email" => text(&d["email"]),
            "linkedin" => text(&d["linkedin_url"]),
            "domain" => text(&d["domain"]),
            _ => [
                text(&d["name"]),
                text(&d["industry"]),
                d["employees"]
                    .as_str()
                    .map_or(String::new(), |e| format!("{e} people")),
            ]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" · "),
        };
        d["tried"] = json!(tried);
        d["chain"] = json!(chain);
        return Ok(Outcome::new("done", label, Some(d), cost, &r.payer));
    }
    Ok(Outcome::new(
        "no_result",
        "Not found",
        Some(json!({"tried":tried,"chain":chain})),
        cost,
        "managed",
    ))
}
