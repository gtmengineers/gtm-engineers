//! The monthly budgets a person sets (Settings › Spend), as the spending guard holds money to them.
//!
//! Every charge pays from one budget, kept on its ledger row (`ledger.budget_id`). Which one, in this order:
//! 1. the one named by what started the work: the schedule, the trigger or the API key ([`paying_from`], what the work
//!    in scope was handed, else the job's own schedule or trigger or that of the jobs above it);
//! 2. the person's own: what they picked for the area ("Pay from"), else their default, else the most specific that
//!    covers them and the area ([`ranked`], the order the Spend screen shows);
//! 3. Everything else.
//!
//! A paid request of an operation pays from the operation's budget and uses what it held first. A budget that is
//! paused, or whose month (New York time) would pass its limit plus what an admin gave once, refuses in words that name
//! it. No limit: never refused. A company that never set up budgets has none, so nothing is checked.
//!
//! Limits, extras, the month and what counts as spent are read by the Spend screen from the same functions here.
use crate::Result;
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::{PgConnection, Row};
use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};
use uuid::Uuid;

// ---- the month (New York) ---------------------------------------------------------------------------------------------

fn nyz() -> jiff::tz::TimeZone {
    jiff::tz::TimeZone::get("America/New_York").unwrap_or(jiff::tz::TimeZone::UTC)
}
/// The New York wall-clock year and month at an instant.
fn ny(at: DateTime<Utc>) -> (i16, i8) {
    let ts = jiff::Timestamp::from_millisecond(at.timestamp_millis()).unwrap_or_default();
    let d = nyz().to_datetime(ts);
    (d.year(), d.month())
}
/// "2026-11": the month it is in New York.
pub fn ny_period(at: DateTime<Utc>) -> String {
    let (y, m) = ny(at);
    format!("{y:04}-{m:02}")
}
/// When this New York month began, as an instant.
pub fn ny_month_start(at: DateTime<Utc>) -> DateTime<Utc> {
    let (y, m) = ny(at);
    let first = nyz()
        .to_timestamp(jiff::civil::date(y, m, 1).at(0, 0, 0, 0))
        .map(|t| t.as_millisecond())
        .unwrap_or(0);
    DateTime::from_timestamp_millis(first).unwrap_or(at)
}
/// The same instant in SQL. Every monthly limit (budgets, plans, a feature's own cap) starts its month here.
pub const MONTH_START_SQL: &str = "date_trunc('month', now(), 'America/New_York')";
/// A `ledger` row that counts this month: a hold still open, whatever month it was made in (work resumed after the
/// month turned still pays from it), or a charge settled this month. A request taken into its operation (`absorbed`)
/// counts there, when the operation settles.
pub const THIS_MONTH_SQL: &str = "(status = 'reserved' or status = 'settled' and coalesce(settled_at, at) >= date_trunc('month', now(), 'America/New_York'))";
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
/// "Dec 1": when the limits reset (the 1st of next New York month).
pub fn resets_on(at: DateTime<Utc>) -> String {
    let (_, m) = ny(at);
    let next = if m == 12 { 0 } else { m as usize };
    format!("{} 1", &MONTHS[next][..3])
}
/// "December": this New York month's name.
pub fn month_name(at: DateTime<Utc>) -> String {
    MONTHS[(ny(at).1 - 1) as usize].to_owned()
}

// ---- who pays ---------------------------------------------------------------------------------------------------------

/// Who pays for the charges made inside a run: a schedule's, a trigger's or an API key's budget, and who set it (said
/// when that budget stops the run).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payer {
    pub budget_id: String,
    pub by: String,
}
tokio::task_local! {
    static PAYER: Option<Payer>;
}
/// Run `f` with every charge inside it paid from `budget` (when one is named).
pub async fn paying_from<F: std::future::Future>(
    budget: Option<&str>,
    by: &str,
    f: F,
) -> F::Output {
    let p = budget
        .filter(|b| !b.is_empty())
        .map(|b| Payer {
            budget_id: b.to_owned(),
            by: by.to_owned(),
        })
        // None named here: what the work around it named still stands.
        .or_else(payer);
    PAYER.scope(p, f).await
}
/// The budget named for the work in scope, if any: by [`paying_from`], else noted on the request or handed on with it.
pub fn payer() -> Option<Payer> {
    PAYER.try_with(Clone::clone).ok().flatten().or_else(|| {
        gtm_providers::spend::pays_from().map(|(budget_id, by)| Payer { budget_id, by })
    })
}

// ---- the budgets ------------------------------------------------------------------------------------------------------

/// One budget as stored.
#[derive(Debug, Clone)]
pub struct Budget {
    pub id: String,
    pub name: String,
    pub limit_usd: Option<f64>,
    pub alert_pct: f64,
    pub everyone: bool,
    /// Lower-case emails.
    pub people: Vec<String>,
    pub areas: Vec<String>,
    pub is_default: bool,
    pub ad_cap_usd: Option<f64>,
    pub paused: bool,
    pub catch_all: bool,
}
/// LinkedIn's agent is `social` on the ledger and `linkedin` on the screens: one area.
pub fn area_key(area: &str) -> &str {
    match area {
        "social" => "linkedin",
        a => a,
    }
}
impl Budget {
    /// It pays for this area.
    pub fn covers(&self, area: &str) -> bool {
        self.areas.is_empty() || self.areas.iter().any(|a| area_key(a) == area_key(area))
    }
    /// This person may pay from it for this area (paused or not).
    pub fn is_for(&self, email: Option<&str>, area: &str) -> bool {
        (self.everyone || email.is_some_and(|e| self.people.iter().any(|p| p == e)))
            && self.covers(area)
    }
}

/// The company's budgets (not deleted), named ones first by age, Everything else last.
pub async fn budgets_in(c: &mut PgConnection, company: Uuid) -> Result<Vec<Budget>> {
    let rows = sqlx::query(
        "select b.id, b.name, b.limit_usd::float8 as limit_usd, b.alert_pct, b.everyone, b.areas, b.is_default,
                b.ad_cap_usd::float8 as ad_cap_usd, b.paused, b.catch_all,
                array(select lower(p.email) from budget_people p where p.budget_id = b.id order by 1) as people
           from spend_budgets b where b.company_id = $1 and b.deleted_at is null order by b.catch_all, b.created_at",
    )
    .bind(company)
    .fetch_all(&mut *c)
    .await?;
    rows.iter()
        .map(|r| {
            Ok(Budget {
                id: r.try_get("id")?,
                name: r.try_get("name")?,
                limit_usd: r.try_get("limit_usd")?,
                alert_pct: r.try_get::<i32, _>("alert_pct")? as f64,
                everyone: r.try_get("everyone")?,
                people: r.try_get("people")?,
                areas: r.try_get("areas")?,
                is_default: r.try_get("is_default")?,
                ad_cap_usd: r.try_get("ad_cap_usd")?,
                paused: r.try_get("paused")?,
                catch_all: r.try_get("catch_all")?,
            })
        })
        .collect()
}

/// `all`, those this person may pay from for an area, best first: their pick, their default, the most specific,
/// Everything else last. Paused ones keep their place (work that pays from one stops until it is turned on again or
/// the person picks another).
pub async fn ranked(
    c: &mut PgConnection,
    company: Uuid,
    all: &[Budget],
    email: Option<&str>,
    area: &str,
) -> Result<Vec<Budget>> {
    let mut fit: Vec<Budget> = all
        .iter()
        .filter(|b| b.is_for(email, area))
        .cloned()
        .collect();
    let pref: Option<String> = match email {
        Some(e) => {
            sqlx::query_scalar(
                "select budget_id from budget_prefs where company_id = $1 and lower(email) = $2 and area = any($3)
                  order by (area = $4) desc limit 1",
            )
            .bind(company)
            .bind(e)
            .bind(match area_key(area) {
                "linkedin" => vec!["linkedin".to_owned(), "social".to_owned()],
                a => vec![a.to_owned()],
            })
            .bind(area_key(area))
            .fetch_optional(&mut *c)
            .await?
        }
        None => None,
    };
    fit.sort_by_key(|b| {
        if Some(&b.id) == pref.as_ref() {
            return 0;
        }
        if b.catch_all {
            return 9;
        }
        let d = match (b.is_default, b.everyone) {
            (true, false) => 1,
            (true, true) => 2,
            _ => 3,
        };
        d + if b.everyone { 2 } else { 0 } + i32::from(b.areas.is_empty())
    });
    Ok(fit)
}

/// This month's spend on a budget ([`THIS_MONTH_SQL`]), holds counted. Everything else also counts charges with no budget of their own
/// (made before budgets existed). A request's cost taken into its operation (`absorbed`) is the operation's.
pub async fn spent_in(c: &mut PgConnection, b: &Budget, credit_usd: f64) -> Result<f64> {
    let whose = if b.catch_all {
        "company_id = (select company_id from spend_budgets where id = $1) and (budget_id = $1 or budget_id is null)"
    } else {
        "budget_id = $1"
    };
    let n: f64 = sqlx::query_scalar(&format!(
        "select coalesce(sum(credits), 0)::float8 from ledger where {whose} and {THIS_MONTH_SQL}"
    ))
    .bind(&b.id)
    .fetch_one(&mut *c)
    .await?;
    Ok(n * credit_usd)
}
/// What an admin gave this budget once, for this month.
pub async fn extra_in(c: &mut PgConnection, id: &str) -> Result<f64> {
    Ok(sqlx::query_scalar::<_, f64>(
        "select extra_usd::float8 from budget_extras where budget_id = $1 and period = $2",
    )
    .bind(id)
    .bind(ny_period(Utc::now()))
    .fetch_optional(&mut *c)
    .await?
    .unwrap_or(0.))
}

/// The email a ledger user id belongs to in this company, or None for the engine and the system.
pub async fn email_in(c: &mut PgConnection, company: Uuid, user: &str) -> Result<Option<String>> {
    let low = user.to_lowercase();
    if user.is_empty() || ["engine", "system", "tools", "ai"].contains(&low.as_str()) {
        return Ok(None);
    }
    // The app on one computer without sign-in: its owner (`gtm_auth`'s own email for them).
    if user == "local-owner" {
        return Ok(Some("owner@localhost".into()));
    }
    if user.contains('@') {
        return Ok(Some(match low.find('(') {
            Some(i) if low.ends_with(')') => low[..i].trim_end().to_owned(),
            _ => low,
        }));
    }
    Ok(sqlx::query_scalar(
        "select email from (
           select lower(email) as email, 1 as pri from members where workspace_id = $1 and user_id::text = $2
           union all select lower(u.email), 2 from users u join memberships m on m.user_id = u.id
             where u.id::text = $2 and m.scope = 'company' and m.scope_id = $1) x order by pri limit 1",
    )
    .bind(company)
    .bind(user)
    .fetch_optional(&mut *c)
    .await?)
}

/// What the job charges are made for says about who pays: its own, else the nearest job above it (one tried again:
/// what the one that stopped said).
#[derive(Default)]
struct JobSays {
    user: Option<String>,
    pays: Option<Payer>,
    area: Option<String>,
}
/// The agents budgets are made for, and the ones only a budget for every agent covers.
const AREAS: [&str; 13] = [
    "search",
    "abm",
    "outbound",
    "linkedin",
    "newsletter",
    "creatives",
    "pr",
    "ads",
    "chief",
    "competitors",
    "swipe",
    "brain",
    "workspace",
];
fn known(area: &str) -> Option<String> {
    let a = area_key(area);
    AREAS.contains(&a).then(|| a.to_owned())
}
async fn job_says(c: &mut PgConnection, company: Uuid, job: Uuid) -> Result<JobSays> {
    let rows = sqlx::query(
        "with recursive up (id, d) as (
           select $1::uuid, 0
           union select p.id, up.d + 1 from up cross join lateral (
             select l.parent_job as id from job_links l where l.child_job = up.id
             union all select (r.input->>'retryOf')::uuid from jobs r
               where r.id = up.id and r.input->>'retryOf' ~* '^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$') p
            where up.d < 20)
         select j.kind, coalesce(nullif(j.input->>'userId', ''), j.created_by::text) as person, j.input->>'agent' as agent,
                s.budget_id as sched_budget, s.name as sched_name,
                nullif(j.input->>'payFrom', '') as pay_from, coalesce(j.input->>'startedBy', '') as started_by
           from (select id, min(d) as d from up group by id) u join jobs j on j.id = u.id
           left join agent_schedules s on s.company_id = j.company_id and s.id = j.schedule_id
          where j.company_id = $2 order by u.d, j.created_at",
    )
    .bind(job)
    .bind(company)
    .fetch_all(&mut *c)
    .await?;
    let mut out = JobSays::default();
    for r in &rows {
        out.user = out.user.or(r.try_get("person")?);
        if out.pays.is_none() {
            let (sched, trig): (Option<String>, Option<String>) =
                (r.try_get("sched_budget")?, r.try_get("pay_from")?);
            out.pays = match (sched, trig) {
                (Some(budget_id), _) => Some(Payer {
                    budget_id,
                    by: format!("The schedule “{}”", r.try_get::<String, _>("sched_name")?),
                }),
                (None, Some(budget_id)) => Some(Payer {
                    budget_id,
                    by: format!(
                        "The trigger “{}”",
                        r.try_get::<String, _>("started_by")?
                            .split(':')
                            .next()
                            .unwrap_or("")
                    ),
                }),
                (None, None) => None,
            };
        }
        if out.area.is_none() {
            let kind: String = r.try_get("kind")?;
            let head = kind.split('.').next().unwrap_or("");
            out.area = if head == "chief" {
                r.try_get::<Option<String>, _>("agent")?
                    .and_then(|a| known(&a))
                    .or_else(|| known(head))
            } else {
                known(head)
            };
        }
    }
    Ok(out)
}

/// A charge about to be made, as far as budgets go.
pub struct Charge<'a> {
    pub company: Uuid,
    pub job: Option<Uuid>,
    /// Who it is recorded under (a ledger user id; "engine" for the engine's own requests).
    pub user: &'a str,
    /// The agent it is recorded under.
    pub agent: &'a str,
}
/// The budget a charge pays from, and what else its person could use.
#[derive(Debug, Clone)]
pub struct Pick {
    pub budget: Budget,
    job: Option<Uuid>,
    email: Option<String>,
    area: String,
    /// Named by a schedule, a trigger or a key: who.
    by: Option<String>,
    others: Vec<Budget>,
}

/// The budget this charge pays from. None: the company has no budgets.
pub async fn pick_in(c: &mut PgConnection, o: &Charge<'_>) -> Result<Option<Pick>> {
    let all = budgets_in(c, o.company).await?;
    if all.is_empty() {
        return Ok(None);
    }
    let says = match o.job {
        Some(j) => job_says(c, o.company, j).await?,
        None => JobSays::default(),
    };
    let area = known(o.agent)
        .or(says.area)
        .unwrap_or_else(|| o.agent.to_owned());
    let mut email = email_in(c, o.company, o.user).await?;
    if email.is_none()
        && let Some(u) = gtm_providers::spend::person().or(says.user)
    {
        email = email_in(c, o.company, &u).await?;
    }
    if let Some(p) = payer().or(says.pays)
        && let Some(b) = all.iter().find(|b| b.id == p.budget_id && b.covers(&area))
    {
        return Ok(Some(Pick {
            budget: b.clone(),
            job: o.job,
            email,
            area,
            by: Some(p.by),
            others: vec![],
        }));
    }
    let mut fit = ranked(c, o.company, &all, email.as_deref(), &area).await?;
    if fit.is_empty() {
        return Ok(None);
    }
    let budget = fit.remove(0);
    Ok(Some(Pick {
        budget,
        job: o.job,
        email,
        area,
        by: None,
        others: fit,
    }))
}

/// [`pick_in`] for a request of an operation that pays from budget `id`: that one (deleted since: the choice anew).
pub async fn of_id_in(c: &mut PgConnection, o: &Charge<'_>, id: &str) -> Result<Option<Pick>> {
    // What else its person could use comes from the same choice; only the budget is the operation's.
    let Some(mut p) = pick_in(c, o).await? else {
        return Ok(None);
    };
    if p.budget.id != id {
        let Some(b) = budgets_in(c, o.company)
            .await?
            .into_iter()
            .find(|b| b.id == id)
        else {
            return Ok(Some(p));
        };
        let was = std::mem::replace(&mut p.budget, b);
        p.others.retain(|x| x.id != id);
        if p.by.take().is_none() {
            p.others.insert(0, was);
        }
    }
    Ok(Some(p))
}

fn money(x: f64) -> String {
    if x > 0. && x < 0.01 {
        format!("${x:.3}")
    } else if x.fract() == 0. {
        format!("${x:.0}")
    } else {
        format!("${x:.2}")
    }
}

impl Pick {
    /// What may still be paid from it now (None: no limit), on its locked row: charges of one budget are decided one
    /// after the other. Zero when it is paused.
    pub async fn room_in(&mut self, c: &mut PgConnection, credit_usd: f64) -> Result<Option<f64>> {
        Ok(self.left_in(c, credit_usd).await?.map(|x| x.max(0.)))
    }
    /// [`Pick::room_in`], below zero when more is spent and held than its limit is now (lowered since).
    async fn left_in(&mut self, c: &mut PgConnection, credit_usd: f64) -> Result<Option<f64>> {
        // Without a limit nothing has to be counted, so nothing waits.
        let r = sqlx::query(
            "select limit_usd::float8 as limit_usd, paused from spend_budgets where id = $1",
        )
        .bind(&self.budget.id)
        .fetch_optional(&mut *c)
        .await?;
        let Some(r) = r else { return Ok(None) };
        self.budget.paused = r.try_get("paused")?;
        self.budget.limit_usd = r.try_get("limit_usd")?;
        if self.budget.paused {
            return Ok(Some(0.));
        }
        if self.budget.limit_usd.is_none() {
            return Ok(None);
        }
        let limit: Option<f64> = sqlx::query_scalar(
            "select limit_usd::float8 from spend_budgets where id = $1 for no key update",
        )
        .bind(&self.budget.id)
        .fetch_one(&mut *c)
        .await?;
        self.budget.limit_usd = limit;
        let Some(limit) = limit else { return Ok(None) };
        let cap = limit + extra_in(c, &self.budget.id).await?;
        let spent = spent_in(c, &self.budget, credit_usd).await?;
        Ok(Some(cap - spent))
    }

    /// May `usd` more be paid from it now? Refused in words that name it, with the ways on; remembered for the person
    /// it stopped ([`refused_for`]).
    pub async fn allow_in(
        &mut self,
        c: &mut PgConnection,
        company: Uuid,
        usd: f64,
        credit_usd: f64,
    ) -> Result<()> {
        self.still_in(c, company, usd, 0., credit_usd).await
    }

    /// [`Pick::allow_in`] for a request that uses `held` of its operation's hold and needs `usd` on top. What was held is
    /// counted already; still refused when the budget was paused since, or its limit lowered below what is spent and
    /// held.
    pub async fn still_in(
        &mut self,
        c: &mut PgConnection,
        company: Uuid,
        usd: f64,
        held: f64,
        credit_usd: f64,
    ) -> Result<()> {
        let needs = usd + held;
        if needs <= 0. {
            return Ok(());
        }
        let room = self.left_in(c, credit_usd).await?;
        if !self.budget.paused && room.is_none_or(|r| usd <= r + 1e-9) {
            forget(company, self.email.as_deref(), &self.budget.id);
            return Ok(());
        }
        // What else this person could pay from, with room for it.
        let mut others = vec![];
        if self.email.is_some() {
            for b in self.others.iter().filter(|b| !b.paused) {
                let left = match b.limit_usd {
                    Some(l) => Some(
                        (l + extra_in(c, &b.id).await? - spent_in(c, b, credit_usd).await?).max(0.),
                    ),
                    None => None,
                };
                if left.is_none_or(|l| needs <= l + 1e-9) {
                    others.push((b.id.clone(), b.name.clone(), left));
                }
            }
        }
        let now = Utc::now();
        let name = &self.budget.name;
        let ways = match (&self.by, others.first(), self.budget.paused) {
            (Some(by), _, true) => format!(
                "{by} pays from it: pick another budget for it, or ask an admin to turn this one on again."
            ),
            (Some(by), _, false) => {
                format!("{by} pays from it: pick another budget for it or ask an admin for more.")
            }
            (None, Some((_, o, _)), true) => {
                format!("You can pay from {o} instead, or ask an admin to turn it on again.")
            }
            (None, Some((_, o, _)), false) => {
                format!("You can pay from {o} instead, or ask an admin for more.")
            }
            (None, None, true) => "Ask an admin to turn it on again.".into(),
            (None, None, false) => "Ask an admin for more.".into(),
        };
        let msg = if self.budget.paused {
            format!("{name}{PAUSED}. {ways}")
        } else {
            let cap = self.budget.limit_usd.unwrap_or(0.) + extra_in(c, &self.budget.id).await?;
            format!(
                "{name}{USED_UP}{}: {} of {} spent, and this needs up to {}. It resets {}. {ways}",
                month_name(now),
                money((cap - room.unwrap_or(0.)).max(0.)),
                money(cap),
                money(needs),
                resets_on(now),
            )
        };
        let r = json!({
            "budget": { "id": self.budget.id, "name": name, "limitUsd": self.budget.limit_usd },
            "alternatives": others.iter().map(|(id, name, left)| json!({ "id": id, "name": name, "leftUsd": left })).collect::<Vec<_>>(),
            "area": self.area, "resets": resets_on(now), "paused": self.budget.paused, "by": self.by, "job": self.job,
        });
        remember(company, self.email.as_deref(), r);
        Err(crate::bad(msg))
    }
}

// ---- what a budget stopped ---------------------------------------------------------------------------------------------

const USED_UP: &str = " is used up for ";
const PAUSED: &str = " is paused, so this didn't run";
/// These words are a budget's refusal.
pub fn is_refusal(msg: &str) -> bool {
    msg.contains(PAUSED) || (msg.contains(USED_UP) && msg.contains("It resets "))
}

/// These words are a paused budget's refusal.
pub fn is_paused(msg: &str) -> bool {
    msg.contains(PAUSED)
}

type Refusals = HashMap<(Uuid, String), (Instant, Value)>;
/// The last refusal per person (empty: work no person started), for the "Ask for more" card.
static REFUSED: LazyLock<Mutex<Refusals>> = LazyLock::new(Default::default);
const KEPT: Duration = Duration::from_secs(600);
fn remember(company: Uuid, email: Option<&str>, r: Value) {
    if let Ok(mut m) = REFUSED.lock() {
        m.retain(|_, (at, _)| at.elapsed() < KEPT);
        m.insert(
            (company, email.unwrap_or("").to_owned()),
            (Instant::now(), r),
        );
    }
}
/// This person's work was let through on that budget: nothing of it is stopped any more.
fn forget(company: Uuid, email: Option<&str>, budget: &str) {
    if let Ok(mut m) = REFUSED.lock() {
        let k = (company, email.unwrap_or("").to_owned());
        if m.get(&k).is_some_and(|(_, r)| r["budget"]["id"] == budget) {
            m.remove(&k);
        }
    }
}
/// The budget changed (raised, more given, on again, deleted), or `email` picked another: what it stopped is over.
pub fn changed(company: &str, budget: Option<&str>, email: Option<&str>) {
    if let (Ok(co), Ok(mut m)) = (Uuid::parse_str(company), REFUSED.lock()) {
        m.retain(|(c, e), (_, r)| {
            *c != co
                || !(budget.is_some_and(|b| r["budget"]["id"] == b)
                    || email.is_some_and(|x| x == e.as_str()))
        });
    }
}
/// The budget that stopped this person's work in the last ten minutes (else work no person started), with what they
/// can do: `{ budget, alternatives, area, resets, paused, by }`.
pub fn refused_for(company: &str, email: Option<&str>) -> Option<Value> {
    let co = Uuid::parse_str(company).ok()?;
    let m = REFUSED.lock().ok()?;
    let get = |e: &str| {
        m.get(&(co, e.to_owned()))
            .filter(|(at, _)| at.elapsed() < KEPT)
            .map(|(_, r)| r.clone())
    };
    email.and_then(get).or_else(|| get(""))
}

/// Something this job wanted to pay for was refused by its budget in the last ten minutes, and nothing changed since.
pub fn stopped(job: &str) -> bool {
    REFUSED
        .lock()
        .is_ok_and(|m| m.values().any(|(_, r)| r["job"] == job))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refusals_read_as_refusals() {
        assert!(is_refusal(
            "Q1 is used up for December: $1 of $1 spent, and this needs up to $0.50. It resets Jan 1. Ask an admin for more."
        ));
        assert!(is_refusal(
            "Q1 is paused, so this didn't run. Ask an admin."
        ));
        assert!(!is_refusal(
            "“Autumn push” is paused, so nothing more is spent for it"
        ));
        assert_eq!(money(12.), "$12");
        assert_eq!(money(0.004), "$0.004");
    }
}
