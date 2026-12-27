//! The single ledger implementation (engine and server credits share it).
use crate::{Result, bad, id};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, Row};
use std::sync::LazyLock;
use uuid::Uuid;
pub static PRICE_SEED: LazyLock<Vec<Value>> =
    LazyLock::new(|| serde_json::from_str(include_str!("prices.json")).expect("checked-in prices"));
tokio::task_local! {
    /// The job a charge is made for: set around a job's run, a chat tool call (its answer) and an
    /// approved action (the answer said yes to), so every ledger row knows its job and a plan's limit counts it.
    static FOR_JOB: String;
}

/// Run `f` so the charges made inside it are kept with `job` (the innermost scope wins).
pub async fn for_job<F: std::future::Future>(job: &str, f: F) -> F::Output {
    FOR_JOB.scope(job.to_owned(), f).await
}

/// The job charges are made for now, if any (a uuid).
pub fn current_job() -> Option<Uuid> {
    FOR_JOB.try_with(|j| Uuid::parse_str(j).ok()).ok().flatten()
}

#[derive(Clone, Copy, Debug)]
pub struct Credits {
    pub credit_usd: f64,
}
impl Default for Credits {
    fn default() -> Self {
        Self {
            credit_usd: gtm_core::money::CENT,
        }
    }
}
impl Credits {
    pub fn new(credit_usd: f64) -> Result<Self> {
        if credit_usd.is_finite() && credit_usd > 0. {
            Ok(Self { credit_usd })
        } else {
            Err(bad("CREDIT_USD must be positive"))
        }
    }
    pub fn to_credits(self, usd: f64) -> f64 {
        (usd / self.credit_usd * 100. + 0.5).floor() / 100.
    }
    pub fn to_usd(self, credits: f64) -> f64 {
        credits * self.credit_usd
    }
    pub fn credits_for_usd(self, usd: f64) -> f64 {
        if usd > 0. {
            (usd / self.credit_usd * 1e4 + 0.5).floor() / 1e4
        } else {
            0.
        }
    }
}
pub async fn ensure_prices(db: &PgPool) -> Result<()> {
    sqlx::query("insert into price_list(action_key,agent,label,credits,unit,est_usd) select v->>0,v->>1,v->>2,(v->>3)::numeric,v->>4,(v->>5)::numeric from jsonb_array_elements($1) x(v) on conflict(action_key) do nothing").bind(json!(&*PRICE_SEED)).execute(db).await?;
    Ok(())
}
pub async fn price_row(db: &PgPool, action: &str) -> Result<Option<Value>> {
    ensure_prices(db).await?;
    Ok(sqlx::query_scalar("select jsonb_build_object('action_key',action_key,'agent',agent,'label',label,'credits',credits::float8,'unit',unit,'active',active,'est_usd',est_usd::float8) from price_list where action_key=$1").bind(action).fetch_optional(db).await?)
}
pub async fn price(db: &PgPool, action: &str, units: f64, c: Credits) -> Result<f64> {
    let Some(p) = price_row(db, action).await? else {
        return Ok(0.);
    };
    if p["active"] != true {
        return Ok(0.);
    }
    let usd = p["est_usd"].as_f64().unwrap_or(0.);
    Ok(c.credits_for_usd(if usd > 0. {
        usd * units
    } else {
        p["credits"].as_f64().unwrap_or(0.) * c.credit_usd * units
    }))
}
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reservation {
    pub id: Uuid,
    pub credits: f64,
    pub agent: String,
    pub action_key: String,
}
#[derive(Debug)]
pub struct Reserve<'a> {
    pub company: &'a str,
    pub user: &'a str,
    pub agent: &'a str,
    pub action_key: &'a str,
    pub units: f64,
    pub reference: &'a str,
    pub credits: Option<f64>,
    pub why: &'a str,
}
pub async fn reserve(db: &PgPool, o: Reserve<'_>, c: Credits) -> Result<Reservation> {
    let cost = match o.credits {
        Some(n) => n,
        None => price(db, o.action_key, o.units, c).await?,
    }
    .max(0.);
    // Checked before the paid call, in the transaction that holds the charge: the job's maximum,
    // every owning plan's monthly allowance and the budget that pays (`spend::charge_in`, the one place that decides).
    let mut tx = db.begin().await?;
    let r = hold_in(&mut tx, &o, cost, c).await?;
    tx.commit().await?;
    Ok(r)
}
/// `reserve` inside the caller's transaction, so the hold commits (or not) with the work that owns it (its hold and its queue entry are one commit).
pub async fn reserve_in(
    db: &PgPool,
    conn: &mut PgConnection,
    o: Reserve<'_>,
    c: Credits,
) -> Result<Reservation> {
    let cost = match o.credits {
        Some(n) => n,
        None => price(db, o.action_key, o.units, c).await?,
    }
    .max(0.);
    hold_in(conn, &o, cost, c).await
}
async fn hold_in(
    conn: &mut PgConnection,
    o: &Reserve<'_>,
    cost: f64,
    c: Credits,
) -> Result<Reservation> {
    if cost > 0. && gtm_db::paused::on() {
        return Err(crate::bad(gtm_db::paused::SAYS));
    }
    let company = id(o.company)?;
    let budget = crate::spend::charge_in(
        &mut *conn,
        &crate::budgets::Charge {
            company,
            job: current_job(),
            user: o.user,
            agent: o.agent,
        },
        cost * c.credit_usd,
        c.credit_usd,
    )
    .await?;
    let rid: Uuid = sqlx::query_scalar("insert into ledger(company_id,user_id,agent,action_key,credits,units,ref,status,why,job_id,settled_at,budget_id) values($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,case when $5<=0 then now() end,$11) returning id")
        .bind(company).bind(o.user).bind(o.agent).bind(o.action_key).bind(cost).bind(o.units).bind(o.reference).bind(if cost<=0.{"settled"}else{"reserved"}).bind(o.why).bind(current_job()).bind(budget).fetch_one(&mut *conn).await?;
    if cost > 0. {
        // The paid requests this operation makes next (in this task, or a job it queues in the same commit) take this
        // hold as their parent. If the caller rolls back, the row isn't there and is no one's parent.
        gtm_providers::spend::opened(o.company, &rid.to_string());
    }
    Ok(Reservation {
        id: rid,
        credits: cost,
        agent: o.agent.into(),
        action_key: o.action_key.into(),
    })
}
pub async fn settle(
    db: &PgPool,
    reservation: &str,
    usd: f64,
    actual_credits: Option<f64>,
    note: Option<&str>,
    attempts: Option<&mut gtm_providers::Attempts>,
    c: Credits,
) -> Result<()> {
    gtm_providers::spend::closed(reservation);
    let mut tx = db.begin().await?;
    let r=sqlx::query("update ledger set status='settled',settled_at=now(),credits=coalesce($2,case when $3>0 then $4 else credits end),usd_cost=$3,note=coalesce($5,note) where id=$1 and status='reserved' returning company_id,at")
        .bind(id(reservation)?).bind(actual_credits).bind(usd).bind(c.credits_for_usd(usd)).bind(note).fetch_optional(&mut *tx).await?;
    // Its paid requests (spend guard) settled on their own rows: take them into this one, so nothing counts
    // twice, and never settle below what they actually cost (a cost already incurred is kept).
    if r.is_some() {
        let kids: f64 = sqlx::query_scalar(
            "select coalesce(sum(usd_cost), 0)::float8 from ledger where parent_id = $1 and status = 'settled'",
        )
        .bind(id(reservation)?)
        .fetch_one(&mut *tx)
        .await?;
        if kids > 0. {
            sqlx::query(
                "update ledger set status = 'absorbed' where parent_id = $1 and status = 'settled'",
            )
            .bind(id(reservation)?)
            .execute(&mut *tx)
            .await?;
            sqlx::query("update ledger set usd_cost = greatest(usd_cost, $2), credits = greatest(credits, $3) where id = $1")
                .bind(id(reservation)?)
                .bind(kids)
                .bind(c.credits_for_usd(kids))
                .execute(&mut *tx)
                .await?;
        }
    }
    if let (Some(r), Some(attempts)) = (r, attempts) {
        let company: Uuid = r.try_get("company_id")?;
        let at: chrono::DateTime<chrono::Utc> = r.try_get("at")?;
        let steps =
            gtm_providers::steps(&attempts.claim(&company.to_string(), at.timestamp_millis()));
        if !steps.is_empty() {
            sqlx::query("update ledger set steps=$2 where id=$1")
                .bind(id(reservation)?)
                .bind(json!(steps.into_iter().take(40).collect::<Vec<_>>()))
                .execute(&mut *tx)
                .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}
pub async fn set_ledger_cost(db: &PgPool, reservation: &str, usd: f64, c: Credits) -> Result<()> {
    sqlx::query("update ledger set usd_cost=$2,credits=case when status='settled' and $2>0 then $3 else credits end where id=$1").bind(id(reservation)?).bind(usd).bind(c.credits_for_usd(usd)).execute(db).await?;
    Ok(())
}
pub async fn set_ledger_steps(db: &PgPool, reservation: &str, steps: &[Value]) -> Result<()> {
    if !steps.is_empty() {
        sqlx::query("update ledger set steps=$2 where id=$1")
            .bind(id(reservation)?)
            .bind(json!(&steps[..steps.len().min(40)]))
            .execute(db)
            .await?;
    }
    Ok(())
}
pub async fn set_ledger_provider(db: &PgPool, reservation: &str, provider: &str) -> Result<()> {
    sqlx::query("update ledger set provider=$2 where id=$1")
        .bind(id(reservation)?)
        .bind(provider.chars().take(60).collect::<String>())
        .execute(db)
        .await?;
    Ok(())
}
pub async fn set_ledger_note(db: &PgPool, reservation: &str, note: &str) -> Result<()> {
    sqlx::query("update ledger set note=$2 where id=$1")
        .bind(id(reservation)?)
        .bind(note.chars().take(300).collect::<String>())
        .execute(db)
        .await?;
    Ok(())
}
pub async fn refund(db: &PgPool, reservation: &str) -> Result<()> {
    gtm_providers::spend::closed(reservation);
    // What its paid requests cost stays counted, on their own rows again if a settlement had taken them in.
    sqlx::query("with back as (update ledger set status='refunded' where id=$1 and status<>'refunded' returning id)
                 update ledger set status='settled' where status='absorbed' and parent_id in (select id from back)")
        .bind(id(reservation)?)
        .execute(db)
        .await?;
    Ok(())
}
pub async fn record_engine_spend(
    db: &PgPool,
    company: &str,
    usd: f64,
    operation: &str,
    c: Credits,
) -> Result<()> {
    let mut conn = db.acquire().await?;
    record_engine_spend_in(&mut conn, id(company)?, usd, operation, c).await
}
pub(crate) async fn record_engine_spend_in(
    db: &mut sqlx::PgConnection,
    company: Uuid,
    usd: f64,
    operation: &str,
    c: Credits,
) -> Result<()> {
    record_spend_as_in(
        db,
        company,
        usd,
        operation,
        c,
        ("outbound", "outbound.data"),
    )
    .await
}
/// A data call's spend under the agent and price-list action it was for (Search's reads are Search's, not Outbound's).
pub(crate) async fn record_spend_as_in(
    db: &mut sqlx::PgConnection,
    company: Uuid,
    usd: f64,
    operation: &str,
    c: Credits,
    (agent, action): (&str, &str),
) -> Result<()> {
    if usd > 0. {
        // The time of the spend itself, not of the transaction: a lookup and its check made in one cell keep their order
        // on Activity (Node writes each on its own). Spent already: kept on the budget that pays, never refused here.
        let budget = crate::budgets::pick_in(
            &mut *db,
            &crate::budgets::Charge {
                company,
                job: current_job(),
                user: "engine",
                agent,
            },
        )
        .await?
        .map(|p| p.budget.id);
        sqlx::query("insert into ledger(company_id,user_id,agent,action_key,credits,usd_cost,units,ref,status,at,job_id,settled_at,budget_id) values($1,'engine',$5,$6,$2,$3,1,$4,'settled',clock_timestamp(),$7,clock_timestamp(),$8)").bind(company).bind(c.credits_for_usd(usd)).bind(usd).bind(operation).bind(agent).bind(action).bind(current_job()).bind(budget).execute(db).await?;
    }
    Ok(())
}

pub async fn usage_this_month(
    db: &PgPool,
    company: &str,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<Value> {
    let start = now.format("%Y-%m-01").to_string();
    let rows=sqlx::query("select agent,coalesce(sum(credits),0)::float8 as used from ledger where company_id=$1 and status in ('reserved','settled') and at >= $2::text::date group by agent").bind(id(company)?).bind(start).fetch_all(db).await?;
    let values = rows
        .iter()
        .map(|r| {
            Ok((
                r.try_get::<String, _>("agent")?,
                r.try_get::<f64, _>("used")?,
            ))
        })
        .collect::<std::result::Result<Vec<_>, sqlx::Error>>()?;
    let used: f64 = values.iter().map(|x| x.1).sum();
    let top = values.iter().map(|x| x.1).fold(1., f64::max);
    Ok(
        json!({"usedThisMonth":used,"agents":values.iter().filter(|x|x.1>0.).map(|(agent,n)|json!({"agent":agent,"used":n,"pct":(n/top*100.+0.5).floor()})).collect::<Vec<_>>()}),
    )
}
pub fn agent_label(k: &str) -> &str {
    match k {
        "search" => "Search & AI",
        "social" => "LinkedIn",
        "newsletter" => "Newsletter",
        "outbound" => "Outbound",
        "creatives" => "Creatives",
        "pr" => "PR & Media",
        "abm" => "ABM",
        "competitors" => "Competitors",
        "swipe" => "Swipe files",
        "brain" => "Brain",
        "workspace" => "Workspace",
        "ads" => "Ads",
        _ => k,
    }
}

/// Open and settle an immediate action, using the same reservation semantics as Node.
pub async fn charge_now(
    db: &PgPool,
    o: Reserve<'_>,
    usd: f64,
    note: Option<&str>,
    c: Credits,
) -> Result<Reservation> {
    let r = reserve(db, o, c).await?;
    settle(db, &r.id.to_string(), usd, None, note, None, c).await?;
    Ok(r)
}
