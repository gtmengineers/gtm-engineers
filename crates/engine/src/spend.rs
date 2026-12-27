//! The spending guard: the one place every paid provider request asks "may this
//! owner spend $N now?" before it is sent, and records what it cost after.
//!
//! - [`may_spend`]: the question alone, for the job charges are made for now (`ledger::current_job`). It is
//!   [`crate::work_graph::allow_in`]: the job's approved maximum and every owning plan's state and monthly limit.
//! - [`Guard`] (installed for the process by [`install`]): the data gateway's client ([`gtm_providers::Providers::call`])
//!   and every other paid client ([`gtm_providers::spend::paid`]: pictures, video, voice, metered AI) hold the
//!   request's enforceable ceiling through it, in a committed ledger row, before the request goes out, and settle it to
//!   the actual cost after. A request that may have been sent but never answered keeps its hold; only a request that
//!   never went out gives it back.
//! - An operation's own hold (`ledger::reserve`, e.g. a PR scan at its listed price) is the requests' parent: they use
//!   what it reserved first, and when it settles their settled costs are taken into it (`ledger::settle`), so a cost is
//!   never counted twice and a refund never erases a cost already incurred.
//! - The monthly budgets a person sets ([`crate::budgets`]) are asked in the same transaction, after the job
//!   and its plans: every hold keeps the budget that pays for it (`ledger.budget_id`), and the tightest limit wins.
use crate::{
    Result,
    budgets::{self, Charge, Pick},
    credits::Credits,
    ledger::current_job,
    work_graph::{self, allow_as, allow_in},
};
use gtm_providers::spend::{Ask, BoxFut, Granted};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, Instant},
};
use uuid::Uuid;

/// The databases this process keeps accounts in (one in the app; tests start several). A company's ledger is the one
/// whose `workspaces` has it.
static POOLS: LazyLock<Mutex<Vec<PgPool>>> = LazyLock::new(Default::default);

/// Keep `db` as a place companies' spending is recorded, and install the guard for this process (once).
pub fn install(db: &PgPool) {
    if let Ok(mut pools) = POOLS.lock() {
        let opts = format!("{:?}", db.connect_options());
        if !pools
            .iter()
            .any(|p| !p.is_closed() && format!("{:?}", p.connect_options()) == opts)
        {
            pools.retain(|p| !p.is_closed());
            // A few connections of its own: a hold commits while the caller's transaction is open, so it must never
            // wait for a connection of the pool that caller came from.
            pools.push(gtm_db::beside(db, 3));
        }
    }
    gtm_providers::spend::install(Arc::new(Guard));
    // Work put on the queue spends for the same job, operation hold and company as the work that queued it.
    gtm_jobs::set_carry(gtm_jobs::Carry {
        pack: pack_for,
        run: run_packed,
    });
}

/// The guard's own connections to `db` (see [`install`]), or `db` when it has none.
pub(crate) fn beside(db: &PgPool) -> PgPool {
    let opts = format!("{:?}", db.connect_options());
    POOLS
        .lock()
        .ok()
        .and_then(|p| {
            p.iter()
                .find(|p| !p.is_closed() && format!("{:?}", p.connect_options()) == opts)
                .cloned()
        })
        .unwrap_or_else(|| db.clone())
}

/// The database where `sql` (a `select exists (…)` on `$1`) is true for `key`. None: this process keeps no accounts for
/// it. An error: a database couldn't answer, so it isn't known (paid work is refused then, never let through).
async fn find_pool(sql: &str, key: Uuid) -> std::result::Result<Option<PgPool>, String> {
    use futures_util::stream::{FuturesUnordered, StreamExt};
    let pools: Vec<PgPool> = POOLS
        .lock()
        .map(|p| p.iter().filter(|p| !p.is_closed()).cloned().collect())
        .unwrap_or_default();
    let one = pools.len() == 1;
    let mut asks: FuturesUnordered<_> = pools
        .into_iter()
        .map(|p| async move {
            let has = tokio::time::timeout(
                Duration::from_secs(20),
                sqlx::query_scalar::<_, bool>(sql).bind(key).fetch_one(&p),
            )
            .await;
            (p, has)
        })
        .collect();
    let mut silent = vec![];
    while let Some((p, has)) = asks.next().await {
        match has {
            Ok(Ok(true)) => return Ok(Some(p)),
            Ok(Ok(false)) => {}
            _ => silent.push(p),
        }
    }
    // Only tests keep several databases, and stop them: one that is gone holds no one's accounts.
    let mut unsure = false;
    for p in silent {
        let o = p.connect_options();
        let gone = !one
            && tokio::net::TcpStream::connect((o.get_host(), o.get_port()))
                .await
                .is_err();
        if gone {
            let opts = format!("{o:?}");
            if let Ok(mut all) = POOLS.lock() {
                all.retain(|x| format!("{:?}", x.connect_options()) != opts);
            }
        } else {
            unsure = true;
        }
    }
    if unsure {
        return Err("Spending couldn't be checked just now, so this didn't run. Try again.".into());
    }
    Ok(None)
}
async fn pool_where(sql: &str, key: Uuid) -> Option<PgPool> {
    find_pool(sql, key).await.ok().flatten()
}

const HAS_COMPANY: &str = "select exists (select 1 from workspaces where id = $1)";
/// The database that keeps `company`'s accounts, if this process knows it.
async fn pool_for(company: Uuid) -> Option<PgPool> {
    pool_where(HAS_COMPANY, company).await
}

/// "May this owner spend `usd` now?" For the job charges are made for now (none: anything outside a job and a plan is
/// allowed). Refused in words: the job's approved maximum, a plan that isn't running, or a plan's monthly limit.
pub async fn may_spend(db: &PgPool, company: Uuid, usd: f64) -> Result<()> {
    let mut tx = db.begin().await?;
    allow_in(
        &mut tx,
        company,
        current_job(),
        usd,
        Credits::default().credit_usd,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// May `usd` be charged now: by the job and its plans ([`allow_in`]), then by the budget that pays. Asked in the
/// transaction that makes the charge; returns that budget's id, to keep on the charge's row.
pub async fn charge_in(
    c: &mut sqlx::PgConnection,
    o: &Charge<'_>,
    usd: f64,
    credit_usd: f64,
) -> Result<Option<String>> {
    allow_in(&mut *c, o.company, o.job, usd, credit_usd).await?;
    let Some(mut pick) = budgets::pick_in(&mut *c, o).await? else {
        return Ok(None);
    };
    pick.allow_in(c, o.company, usd, credit_usd).await?;
    Ok(Some(pick.budget.id))
}

/// The guard installed for the process: holds in the ledger of the company's database.
pub struct Guard;

/// Hold `ask.ceiling_usd` for `ask.company` in `db`: checked by [`allow_in`] (for the job charges are made for now, else
/// the parent hold's job), then kept as a committed `reserved` row. Returns its id.
///
/// `whole`: other requests of the same job are still out, so rather than a sliver of what was asked, say no (the
/// caller waits for them to settle and asks again).
pub async fn hold_in(db: &PgPool, ask: &Ask, whole: bool) -> Result<(Uuid, f64)> {
    let company = crate::id(&ask.company)?;
    let c = Credits::default();
    let ceiling = if ask.ceiling_usd.is_finite() {
        ask.ceiling_usd.max(0.)
    } else {
        gtm_providers::spend::DEFAULT_CEILING_USD
    };
    if ceiling > 0. && gtm_db::paused::on() {
        return Err(crate::bad(gtm_db::paused::SAYS));
    }
    let writing = ask
        .spend_as
        .as_ref()
        .is_some_and(|s| s.1 == gtm_providers::spend::WRITING);
    let mut tx = db.begin().await?;
    let parent = ask.parent.as_deref().and_then(|p| Uuid::parse_str(p).ok());
    let mut job = current_job();
    let mut agent = ask.spend_as.as_ref().map(|s| s.0.clone());
    let mut env = 0.;
    let mut parent_ok = false;
    let mut parent_budget: Option<String> = None;
    if let Some(p) = parent {
        let row = sqlx::query(
            "select job_id, agent, credits::float8 as credits, status, budget_id from ledger where id = $1 and company_id = $2 for update",
        )
        .bind(p)
        .bind(company)
        .fetch_optional(&mut *tx)
        .await?;
        // A hold of another job's operation is not this request's parent.
        let row = match row {
            Some(r) => {
                let pj: Option<Uuid> = r.try_get("job_id")?;
                (job.is_none() || pj.is_none() || pj == job).then_some(r)
            }
            None => None,
        };
        parent_ok = row.is_some();
        if let Some(row) = row {
            job = job.or(row.try_get::<Option<Uuid>, _>("job_id")?);
            agent = agent.or(Some(row.try_get("agent")?));
            parent_budget = row.try_get("budget_id")?;
            if row.try_get::<String, _>("status")? == "reserved" {
                env = (row.try_get::<f64, _>("credits")? * c.credit_usd).max(0.);
            }
        }
    }
    let parent = parent.filter(|_| parent_ok);
    let agent = agent.unwrap_or_else(|| "data".into());
    // The budget that pays: its operation's, else the one this work pays from.
    let charge = Charge {
        company,
        job,
        user: "engine",
        agent: &agent,
    };
    let mut pick: Option<Pick> = match &parent_budget {
        Some(b) => budgets::of_id_in(&mut tx, &charge, b).await?,
        None => budgets::pick_in(&mut tx, &charge).await?,
    };
    // The request may cost no more than is left (its job's maximum, its plans' limits): a provider that takes a cost
    // cap is given the rest; one that doesn't must fit whole. What its operation reserved is used first.
    let mut ceiling = ceiling;
    if ask.can_shrink {
        let mut room = crate::work_graph::headroom_in(&mut tx, company, job, c.credit_usd).await?;
        if let Some(p) = &mut pick
            && let Some(left) = p.room_in(&mut tx, c.credit_usd).await?
        {
            room = Some(room.map_or(left, |r| r.min(left)));
        }
        if let Some(room) = room
            && ceiling > room + env
        {
            ceiling = room + env;
            if whole && ceiling < ask.ceiling_usd * 0.5 {
                return Err(crate::bad("Other requests of this job are still out"));
            }
        }
    }
    let borrow = env.min(ceiling);
    if ceiling <= 1e-9 && ask.ceiling_usd > 0. {
        // Nothing left: say why, in words.
        allow_as(
            &mut tx,
            company,
            job,
            ask.ceiling_usd.max(1e-6),
            c.credit_usd,
            writing,
        )
        .await?;
        if let Some(p) = &mut pick {
            p.allow_in(&mut tx, company, ask.ceiling_usd.max(1e-6), c.credit_usd)
                .await?;
        }
        return Err(crate::bad(
            "Nothing is left to spend for this, so it didn't run",
        ));
    }
    // What its operation holds was let through before: the plans and the budget may have been stopped or lowered since,
    // so they are asked again before any of it is used (nothing is added for it, it is counted already).
    if borrow > 0. {
        work_graph::still_in(&mut tx, company, job, c.credit_usd).await?;
    }
    allow_as(
        &mut tx,
        company,
        job,
        ceiling - borrow,
        c.credit_usd,
        writing,
    )
    .await?;
    if let Some(p) = &mut pick {
        p.still_in(&mut tx, company, ceiling - borrow, borrow, c.credit_usd)
            .await?;
    }
    if let (Some(p), true) = (parent, borrow > 0.) {
        sqlx::query("update ledger set credits = greatest(credits - $2, 0) where id = $1")
            .bind(p)
            .bind(borrow / c.credit_usd)
            .execute(&mut *tx)
            .await?;
    }
    let action = match (&ask.spend_as, parent) {
        (_, Some(_)) | (None, None) => "data.call".to_owned(),
        (Some((_, a)), None) => a.clone(),
    };
    let id: Uuid = sqlx::query_scalar(
        "insert into ledger (company_id, user_id, agent, action_key, credits, units, ref, status, job_id, parent_id, own_key, note, budget_id)
         values ($1, 'engine', $2, $3, $4, 1, $5, 'reserved', $6, $7, $8, '', $9) returning id",
    )
    .bind(company)
    .bind(agent)
    .bind(action)
    .bind(ceiling / c.credit_usd)
    .bind(ask.what.chars().take(200).collect::<String>())
    .bind(job)
    .bind(parent)
    .bind(ask.own_key)
    .bind(pick.map(|p| p.budget.id))
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((id, ceiling))
}

/// A request's hold → what it actually cost.
pub async fn settle_in(db: &PgPool, hold: Uuid, usd: f64, provider: Option<&str>) -> Result<()> {
    let c = Credits::default();
    sqlx::query(
        "update ledger set status = 'settled', settled_at = now(), usd_cost = $2, credits = $3,
                provider = coalesce($4, provider) where id = $1 and status = 'reserved'",
    )
    .bind(hold)
    .bind(usd.max(0.))
    .bind(c.credits_for_usd(usd.max(0.)))
    .bind(provider.map(|p| p.chars().take(60).collect::<String>()))
    .execute(db)
    .await?;
    Ok(())
}

/// A request that never went out: its hold back.
pub async fn release_in(db: &PgPool, hold: Uuid) -> Result<()> {
    sqlx::query("update ledger set status = 'refunded' where id = $1 and status = 'reserved'")
        .bind(hold)
        .execute(db)
        .await?;
    Ok(())
}

/// A cost already incurred by a read of work bought before (no hold): one settled row.
async fn record_in(db: &PgPool, company: Uuid, ask: &Ask, usd: f64) -> Result<()> {
    let (agent, action) = ask
        .spend_as
        .clone()
        .unwrap_or_else(|| ("data".into(), "data.call".into()));
    // Bought already: never refused, kept on the budget that pays (its operation's first).
    let mut conn = db.acquire().await?;
    let budget = budgets::pick_in(
        &mut conn,
        &Charge {
            company,
            job: current_job(),
            user: "engine",
            agent: &agent,
        },
    )
    .await?
    .map(|p| p.budget.id);
    sqlx::query(
        "insert into ledger (company_id, user_id, agent, action_key, credits, usd_cost, units, ref, status, job_id, parent_id, note, settled_at, budget_id)
         select $1, 'engine', $2, $3, $4, $5, 1, $6, 'settled', coalesce($7, (select job_id from ledger where id = $8)),
                (select id from ledger where id = $8 and company_id = $1), '', now(),
                coalesce((select budget_id from ledger where id = $8 and company_id = $1), $9)",
    )
    .bind(company)
    .bind(agent)
    .bind(action)
    .bind(Credits::default().credits_for_usd(usd))
    .bind(usd)
    .bind(&ask.what)
    .bind(current_job())
    .bind(ask.parent.as_deref().and_then(uuid_of))
    .bind(budget)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// How long a request waits for the others of its job to settle when nothing is left to it.
const WAIT_FOR_OTHERS: Duration = Duration::from_secs(60);
/// Requests this process has out now: hold → (its job, else its company; since when).
static OUT: LazyLock<Mutex<HashMap<Uuid, (Uuid, Instant)>>> = LazyLock::new(Default::default);
/// Another request for `owner` is out (one that never answered stops counting after two minutes).
fn out_for(owner: Uuid) -> bool {
    OUT.lock()
        .map(|mut m| {
            m.retain(|_, (_, at)| at.elapsed() < Duration::from_secs(120));
            m.values().any(|(o, _)| *o == owner)
        })
        .unwrap_or(false)
}
/// The turn requests of one job take to hold (forgotten once none is waiting).
type Turn = Arc<tokio::sync::Mutex<()>>;
static TURNS: LazyLock<Mutex<HashMap<Uuid, std::sync::Weak<tokio::sync::Mutex<()>>>>> =
    LazyLock::new(Default::default);
fn turn_of(job: Uuid) -> Turn {
    let Ok(mut m) = TURNS.lock() else {
        return Turn::default();
    };
    m.retain(|_, t| t.strong_count() > 0);
    if let Some(t) = m.get(&job).and_then(std::sync::Weak::upgrade) {
        return t;
    }
    let t = Turn::default();
    m.insert(job, Arc::downgrade(&t));
    t
}
fn back(hold: Uuid) {
    if let Ok(mut m) = OUT.lock() {
        m.remove(&hold);
    }
}

/// The company the work in scope is for when a request didn't say: noted by the request or job it runs in, else its
/// job's, else the only company there is.
async fn company_now() -> Option<Uuid> {
    if let Some(c) = gtm_providers::spend::company()
        && let Some(id) = uuid_of(&c)
    {
        return Some(id);
    }
    if let Some(job) = current_job()
        && let Some(db) = pool_where("select exists (select 1 from jobs where id = $1)", job).await
        && let Ok(Some(c)) =
            sqlx::query_scalar::<_, String>("select company_id::text from jobs where id = $1")
                .bind(job)
                .fetch_optional(&db)
                .await
    {
        return uuid_of(&c);
    }
    let pools: Vec<PgPool> = POOLS.lock().map(|p| p.clone()).unwrap_or_default();
    let [only] = pools.as_slice() else {
        return None;
    };
    let ids: Vec<Uuid> = sqlx::query_scalar("select id from workspaces limit 2")
        .fetch_all(only)
        .await
        .ok()?;
    (ids.len() == 1).then(|| ids[0])
}

fn uuid_of(s: &str) -> Option<Uuid> {
    Uuid::parse_str(s).ok()
}

impl gtm_providers::spend::Guard for Guard {
    fn hold(&self, ask: Ask) -> BoxFut<'_, std::result::Result<Granted, String>> {
        Box::pin(async move {
            let mut ask = ask;
            if uuid_of(&ask.company).is_none()
                && let Some(c) = company_now().await
            {
                ask.company = c.to_string();
            }
            let Some(company) = uuid_of(&ask.company) else {
                return Err(
                    "Paid work needs to know which company it's for, so it wasn't sent".into(),
                );
            };
            // A company this process keeps no accounts for (only in tests that never set one up): nothing to hold.
            let Some(db) = find_pool(HAS_COMPANY, company).await? else {
                return Ok(Granted {
                    id: String::new(),
                    ceiling_usd: ask.ceiling_usd,
                });
            };
            // Requests made side by side for one job share what is left to it: when it is all held by the others, wait
            // for them to settle (they usually cost less than their ceilings) before saying there is nothing left.
            let owner = current_job().unwrap_or(company);
            // One at a time per job, so two that start together see each other instead of one taking a sliver.
            let turn = current_job().map(turn_of);
            let until = Instant::now() + WAIT_FOR_OTHERS;
            loop {
                let mine = match &turn {
                    Some(t) => Some(t.lock().await),
                    None => None,
                };
                let others = out_for(owner);
                match hold_in(&db, &ask, others).await {
                    Ok((id, ceiling_usd)) => {
                        if let Ok(mut m) = OUT.lock() {
                            m.insert(id, (owner, Instant::now()));
                        }
                        return Ok(Granted {
                            id: id.to_string(),
                            ceiling_usd,
                        });
                    }
                    Err(crate::Error::Database(e)) => return Err(e.to_string()),
                    // Only a budget turned off or a plan stopped says no whatever the others end up costing.
                    Err(e)
                        if others
                            && (budgets::is_paused(&e.to_string())
                                || work_graph::is_stopped(&e.to_string())) =>
                    {
                        return Err(e.to_string());
                    }
                    Err(_) if others && Instant::now() < until => {
                        drop(mine);
                        tokio::time::sleep(Duration::from_millis(200)).await;
                    }
                    // Waited long enough: take what is left, or the refusal in words.
                    Err(_) if others => {
                        return hold_in(&db, &ask, false)
                            .await
                            .map(|(id, ceiling_usd)| Granted {
                                id: id.to_string(),
                                ceiling_usd,
                            })
                            .map_err(|e| e.to_string());
                    }
                    Err(e) => return Err(e.to_string()),
                }
            }
        })
    }
    fn record(&self, ask: Ask, usd: f64) -> BoxFut<'_, ()> {
        Box::pin(async move {
            let Some(company) = uuid_of(&ask.company) else {
                return;
            };
            if let Some(db) = pool_for(company).await
                && let Err(e) = record_in(&db, company, &ask, usd).await
            {
                eprintln!("spend: recording {} failed: {e}", ask.what);
            }
        })
    }
    fn job(&self) -> Option<String> {
        current_job().map(|j| j.to_string())
    }
    fn settle<'a>(&'a self, hold: &'a str, usd: f64, provider: Option<&'a str>) -> BoxFut<'a, ()> {
        Box::pin(async move {
            let Some(id) = uuid_of(hold) else { return };
            back(id);
            if let Some(db) = pool_of_hold(id).await
                && let Err(e) = settle_in(&db, id, usd, provider).await
            {
                eprintln!("spend: settling {id} failed: {e}");
            }
        })
    }
    fn release<'a>(&'a self, hold: &'a str) -> BoxFut<'a, ()> {
        Box::pin(async move {
            let Some(id) = uuid_of(hold) else { return };
            back(id);
            if let Some(db) = pool_of_hold(id).await
                && let Err(e) = release_in(&db, id).await
            {
                eprintln!("spend: releasing {id} failed: {e}");
            }
        })
    }
}

/// The database a hold was made in.
async fn pool_of_hold(hold: Uuid) -> Option<PgPool> {
    pool_where("select exists (select 1 from ledger where id = $1)", hold).await
}

/// Paid requests through `p` are held and settled by the guard (so callers don't record their cost again).
pub fn metered(p: Option<&gtm_providers::Providers>) -> bool {
    p.is_some() && gtm_providers::spend::guard().is_some()
}

/// `f`, to be run in another task (`tokio::spawn`), carrying what spending needs from this one: the job charges are
/// made for, and the operation holds this task has open (so the paid requests made there are part of them, and are
/// checked against the job's maximum and its plans). Work handed on without it spent for no one.
pub fn carry<F>(f: F) -> impl std::future::Future<Output = F::Output> + Send + 'static
where
    F: std::future::Future + Send + 'static,
    F::Output: Send,
{
    let ctx = pack();
    async move {
        match ctx {
            Some(c) => within(c, f).await,
            None => f.await,
        }
    }
}

/// What spending needs from the work in scope, to hand on: its job, its open operation holds, its company, who asked for
/// it and the budget it was told to pay from.
fn pack() -> Option<Value> {
    let job = current_job().map(|u| u.to_string());
    let open = gtm_providers::spend::open_here();
    let who = gtm_providers::spend::who();
    let mut ctx = json!({ "job": job, "open": open, "company": who.company });
    // Only when there is one, so work with neither travels as before.
    if let Some(p) = &who.person {
        ctx["person"] = json!(p);
    }
    let pays = budgets::payer();
    if let Some(p) = &pays {
        ctx["pays"] = json!([p.budget_id, p.by]);
    }
    (job.is_some()
        || !open.is_empty()
        || who.company.is_some()
        || who.person.is_some()
        || pays.is_some())
    .then_some(ctx)
}

/// Run `f` with what [`pack`] kept.
async fn within<F: std::future::Future>(ctx: Value, f: F) -> F::Output {
    let open: Vec<(String, String)> =
        serde_json::from_value(ctx["open"].clone()).unwrap_or_default();
    gtm_providers::spend::adopt(&open);
    let who = gtm_providers::spend::Who {
        company: ctx["company"].as_str().map(str::to_owned),
        person: ctx["person"].as_str().map(str::to_owned),
        pays_from: serde_json::from_value(ctx["pays"].clone()).ok(),
    };
    let f = gtm_providers::spend::for_who(who, f);
    match ctx["job"].as_str() {
        Some(j) => crate::ledger::for_job(j, f).await,
        None => f.await,
    }
}

/// The company a job's payload names.
fn payload_company(payload: &Value) -> Option<&Value> {
    [
        "companyId",
        "company",
        "company_id",
        "workspace_id",
        "workspaceId",
    ]
    .iter()
    .map(|k| &payload[*k])
    .find(|v| v.is_string())
}

/// [`pack`] for a queued job: nothing when all it would say is the company its payload already names.
fn pack_for(payload: &Value) -> Option<Value> {
    let mut ctx = pack()?;
    // The payload names who asked already.
    if payload["userId"].as_str().is_some_and(|u| !u.is_empty())
        && let Some(o) = ctx.as_object_mut()
    {
        o.remove("person");
    }
    let only_company = ctx["job"].is_null()
        && ctx["open"].as_array().is_none_or(Vec::is_empty)
        && ctx["person"].is_null()
        && ctx["pays"].is_null();
    (!only_company || payload_company(payload) != Some(&ctx["company"])).then_some(ctx)
}

/// Run a queued job as part of the work that queued it (its payload's company when nothing was handed on).
fn run_packed(ctx: Option<Value>, payload: &Value, f: gtm_jobs::Work) -> gtm_jobs::Work {
    let mut ctx = ctx.unwrap_or_else(|| json!({}));
    if ctx["company"].is_null() {
        ctx["company"] = payload_company(payload).cloned().unwrap_or(Value::Null);
    }
    if ctx["person"].is_null()
        && let Some(u) = payload["userId"].as_str().filter(|u| !u.is_empty())
    {
        ctx["person"] = json!(u);
    }
    Box::pin(within(ctx, f))
}

/// An operation hold made before this process (or task) took the work over: its paid requests are part of it.
pub fn resume(company: &str, hold: &str) {
    gtm_providers::spend::opened(company, hold);
}

/// What is left of `cap_usd` this month for `company`'s paid requests recorded under price-list `action` (held or
/// settled). For work no one asked for each time (a site visitor being recognised): its own monthly budget.
pub async fn monthly_room(db: &PgPool, company: &str, action: &str, cap_usd: f64) -> Result<f64> {
    let used: f64 = sqlx::query_scalar(&format!(
        "select coalesce(sum(case when usd_cost > 0 then usd_cost else credits * $3 end), 0)::float8 from ledger
          where company_id = $1::uuid and action_key = $2 and {}",
        budgets::THIS_MONTH_SQL
    ))
    .bind(company)
    .bind(action)
    .bind(Credits::default().credit_usd)
    .fetch_one(db)
    .await?;
    Ok((cap_usd - used).max(0.))
}

/// Recognising a site visitor's company: paid lookups no one asks for each time, recorded under this action.
pub const VISITOR_ACTION: &str = "abm.visitor_lookup";
/// What visitor recognition may spend per company in a month before the app asks (its own budget); each yes
/// that month allows the same again.
pub const VISITOR_MONTHLY_USD: f64 = 5.0;

/// Take over the hold an interrupted run left: true when it is still open (its work carries on under it, so nothing is
/// held or counted twice). False: settled or given back meanwhile, so hold again.
pub async fn take_over(db: &PgPool, company: &str, hold: &str) -> bool {
    let open = sqlx::query_scalar::<_, bool>(
        "select status = 'reserved' from ledger where id::text = $1 and company_id::text = $2",
    )
    .bind(hold)
    .bind(company)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
    .unwrap_or(false);
    if open {
        resume(company, hold);
    }
    open
}

/// The gateway's task a paid submission was given (a picture or clip being made), kept under a stable `key` so a
/// restart asks for its result instead of buying it again.
pub async fn task_of(company: &str, key: &str) -> Option<String> {
    let id = uuid_of(company)?;
    let db = pool_for(id).await?;
    sqlx::query_scalar::<_, Option<String>>(
        "select handle->>'task' from paid_requests where key = $1 and company_id = $2 and state = 'submitted'",
    )
    .bind(key)
    .bind(id)
    .fetch_optional(&db)
    .await
    .ok()
    .flatten()
    .flatten()
}

/// Keep a submission's task (see [`task_of`]).
pub async fn keep_task(company: &str, key: &str, task: &str) {
    let Some(id) = uuid_of(company) else { return };
    let Some(db) = pool_for(id).await else { return };
    let r = sqlx::query(
        "insert into paid_requests (key, company_id, provider, handle, state) values ($1, $2, 'gateway', jsonb_build_object('task', $3::text), 'submitted')
         on conflict (key) do update set handle = excluded.handle, state = 'submitted', updated_at = now()",
    )
    .bind(key)
    .bind(id)
    .bind(task)
    .execute(&db)
    .await;
    if let Err(e) = r {
        eprintln!("spend: keeping task {key} failed: {e}");
    }
}

/// The task failed at the provider: a new try submits again.
pub async fn forget_task(company: &str, key: &str) {
    if let Some(id) = uuid_of(company)
        && let Some(db) = pool_for(id).await
    {
        let _ = sqlx::query(
            "update paid_requests set state = 'failed', updated_at = now() where key = $1",
        )
        .bind(key)
        .execute(&db)
        .await;
    }
}
