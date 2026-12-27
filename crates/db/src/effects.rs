//! External actions happen at most once, and only after a yes. The ONE primitive every
//! send, post, publish, schedule, create, update or delete outside the app goes through.
//!
//! ```text
//! let key = Key::new(company, "instantly.reply", &reply_id, &approved_revision);
//! match effects::claim(db, &key, &Who::person(user), "Reply to jane@acme", &input).await? {
//!     Claim::Go(t) => {
//!         // the provider call, with t.idem as its idempotency key where the provider takes one
//!         match call(&t.idem).await {
//!             Ok(id) => effects::done(db, &t, Some(&id), &json!({..})).await?,
//!             Err(e) => effects::failed(db, &t, Fail::from_http(status, &why)).await?, // refused, or uncertain
//!         }
//!     }
//!     Claim::Done(s) => /* it already went: answer with s.result_id / s.result */,
//!     Claim::Busy(_) => /* another window is sending it right now */,
//!     Claim::Uncertain(s) => /* it may have gone: reconcile with the provider, else "check this first" */,
//! }
//! ```
//!
//! - **Claim before anything leaves:** one row per (company, kind, target, revision) in `external_actions`. The
//!   revision is the approved revision of what goes out (or a caller's idempotency key), so an edited and re-approved
//!   draft is a new action, and the same approval is never a second one.
//! - **Provider idempotency:** `Ticket::idem` is stable for the action (it changes only after a definite refusal), so
//!   a provider that takes an idempotency key drops a repeat.
//! - **The provider's id is saved server-side** (`done`), and every later claim answers with it.
//! - **Uncertain is its own state:** a lost response, a timeout, a 5xx, a crash between the call and its record. It is
//!   never retried by the app. The caller reconciles with the provider where it can (`settle_found` /
//!   `settle_not_found`), otherwise the person gets a Work card, "Check this first", with "It went out" and "It didn't
//!   go out" (`resolve`).
//! - **A definite refusal** (4xx, connection refused before sending, a check that failed before the call) is `failed`:
//!   nothing happened, so the next explicit yes may claim it again (`Ticket::tries` + 1, a new idempotency key).
//! - **Abandoned claims** (the app stopped mid-call) become uncertain in `sweep`, never claimed again silently.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{Postgres, Row, Transaction};

/// How long a claim may stay `claimed` before it counts as abandoned (the app stopped while it was going out).
pub const LEASE_MINUTES: i64 = 15;

/// What one action is: the company, its kind (`gmail.send`, `instantly.campaign.create`, `linkedin.post`…), its target
/// (the draft, page, campaign or row it acts on) and the approved revision or idempotency key.
#[derive(Clone, Debug)]
pub struct Key {
    pub company: String,
    pub kind: String,
    pub target: String,
    pub revision: String,
}
impl Key {
    pub fn new(
        company: impl Into<String>,
        kind: impl Into<String>,
        target: impl Into<String>,
        revision: impl Into<String>,
    ) -> Self {
        Self {
            company: company.into(),
            kind: kind.into(),
            target: target.into(),
            revision: revision.into(),
        }
    }
    /// A revision made from the exact content that was approved (a hash of it), for callers with no revision number.
    pub fn content_revision(v: &Value) -> String {
        let mut h = Sha256::new();
        h.update(v.to_string().as_bytes());
        hex::encode(&h.finalize()[..12])
    }
}

/// Who said yes, and to what (an approval card id, a Work card, "rule:crm.write"…). `None` user = the app on its own,
/// which only a standing rule a person switched on may do.
#[derive(Clone, Debug, Default)]
pub struct Who {
    pub user: Option<String>,
    pub approval: Option<String>,
}
/// A signed-in person's account id; `None` for "local-owner" (no sign-in on this computer), which isn't one.
fn account(user: Option<&str>) -> Option<String> {
    user.filter(|u| {
        u.len() == 36
            && u.bytes().enumerate().all(|(i, b)| {
                if matches!(i, 8 | 13 | 18 | 23) {
                    b == b'-'
                } else {
                    b.is_ascii_hexdigit()
                }
            })
    })
    .map(str::to_owned)
}

impl Who {
    pub fn person(user: impl Into<String>) -> Self {
        let user = user.into();
        let id = account(Some(&user));
        Self {
            // The one person on a computer without sign-in has no account to point at: their yes is kept in words.
            approval: (id.is_none() && !user.is_empty()).then(|| format!("person:{user}")),
            user: id,
        }
    }
    pub fn approval(user: Option<&str>, approval: impl Into<String>) -> Self {
        Self {
            user: account(user),
            approval: Some(approval.into()),
        }
    }
    pub fn rule(rule: &str) -> Self {
        Self {
            user: None,
            approval: Some(format!("rule:{rule}")),
        }
    }
}

/// Go ahead: the claim is yours. Call the provider with `idem` as its idempotency key where it takes one.
#[derive(Clone, Debug)]
pub struct Ticket {
    pub id: String,
    pub company: String,
    pub kind: String,
    pub idem: String,
    pub tries: i32,
    pub what: String,
}

/// What an earlier claim saved.
#[derive(Clone, Debug)]
pub struct Saved {
    pub id: String,
    pub state: String,
    pub result_id: Option<String>,
    pub result: Value,
    pub error: Option<String>,
    pub idem: String,
    pub input: Value,
    /// Seconds since it was claimed: a call may still be on its way for a while after its answer was lost.
    pub age: i64,
}

#[derive(Clone, Debug)]
pub enum Claim {
    /// Nobody did it yet: do it now.
    Go(Ticket),
    /// It went out already: answer with what was saved.
    Done(Saved),
    /// Another window (or the worker) is doing it right now.
    Busy(Saved),
    /// It may have gone out: never again on its own. Reconcile with the provider, else ask the person.
    Uncertain(Saved),
}
impl Claim {
    pub fn ticket(self) -> Option<Ticket> {
        match self {
            Claim::Go(t) => Some(t),
            _ => None,
        }
    }
    /// A plain line for a claim that didn't go ahead (the screen shows it).
    pub fn said(&self) -> &'static str {
        match self {
            Claim::Go(_) => "",
            Claim::Done(_) => "Already done: it went out once.",
            Claim::Busy(_) => "It's going out right now.",
            Claim::Uncertain(_) => {
                "This may already have gone out. Check first: Work has the card to say what happened."
            }
        }
    }
}

/// How an attempt ended when it didn't succeed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fail {
    /// Definitely not done (a 4xx, a connection that never opened, a check before the call): a new yes may retry.
    Refused(String),
    /// May have been done (a timeout, a lost response, a 5xx, the result couldn't be saved): never retried.
    Uncertain(String),
}
impl Fail {
    /// A provider's HTTP answer: 4xx is a definite no (429 too: it was not taken), 5xx and anything else unsure.
    pub fn from_http(status: u16, why: impl Into<String>) -> Self {
        let why = why.into();
        if (400..500).contains(&status) && status != 408 {
            Fail::Refused(why)
        } else {
            Fail::Uncertain(why)
        }
    }
    /// A transport error: one that never connected is a definite no; a timeout or a dropped answer is unsure.
    pub fn from_transport(connected: bool, why: impl Into<String>) -> Self {
        if connected {
            Fail::Uncertain(why.into())
        } else {
            Fail::Refused(why.into())
        }
    }
    /// An error a caller only has as text ("hubspot refused: 502: …", "502 bad gateway", "refused: channel_not_found",
    /// "fetch failed"): an HTTP status in it decides; a tool's own "no" is a no; anything unclear is unsure.
    pub fn from_text(why: impl Into<String>) -> Self {
        let why = why.into();
        let low = why.to_lowercase();
        let status = low[..low.find("http").unwrap_or(low.len())]
            .split(|c: char| !c.is_ascii_alphanumeric())
            .take(8)
            .filter(|w| w.len() == 3)
            .find_map(|w| w.parse::<u16>().ok())
            .filter(|n| (400..600).contains(n));
        if let Some(st) = status {
            return Fail::from_http(st, why);
        }
        const UNSURE: &[&str] = &[
            "timed out",
            "timeout",
            "unreachable",
            "no answer",
            "internal_error",
            "fatal_error",
            "service_unavailable",
            "connection closed",
            "connection reset",
        ];
        const SURE: &[&str] = &[
            "refused",
            "not connected",
            "unknown action",
            "couldn't connect",
            "connect first",
            "isn't connected",
        ];
        if !UNSURE.iter().any(|w| low.contains(w)) && SURE.iter().any(|w| low.contains(w)) {
            Fail::Refused(why)
        } else {
            Fail::Uncertain(why)
        }
    }
    pub fn why(&self) -> &str {
        match self {
            Fail::Refused(w) | Fail::Uncertain(w) => w,
        }
    }
    pub fn is_uncertain(&self) -> bool {
        matches!(self, Fail::Uncertain(_))
    }
}

/// How one `act` ended.
#[derive(Clone, Debug)]
pub enum Act {
    /// It went out now: the provider's id and answer (saved).
    Did(Option<String>, Value),
    /// It went out before: what was saved then.
    Already(Saved),
    /// Another window is doing it right now.
    Busy,
    /// The provider definitely said no: nothing happened, a new yes may try again.
    Refused(String),
    /// It may have gone out (now or earlier): nothing repeats it, Work has the "Check this first" card.
    Uncertain(String),
}
impl Act {
    /// It's out: sent now or before.
    pub fn out(&self) -> Option<(Option<&str>, &Value)> {
        match self {
            Act::Did(id, v) => Some((id.as_deref(), v)),
            Act::Already(s) => Some((s.result_id.as_deref(), &s.result)),
            _ => None,
        }
    }
    /// The plain line when it isn't out.
    pub fn why(&self) -> String {
        match self {
            Act::Did(..) | Act::Already(_) => String::new(),
            Act::Busy => "It's going out right now.".into(),
            Act::Refused(w) => w.clone(),
            Act::Uncertain(_) => {
                "This may already have gone out. Check first: Work has the card to say what happened.".into()
            }
        }
    }
}

/// The whole life of one external action: claim it, call the provider once with the ticket's idempotency key, and
/// record how it ended. `call` answers the provider's id and what to save. The one way in for simple sends; paths that
/// claim inside their own transaction use `claim_in`, `done` and `failed`.
pub async fn act<F, Fut>(
    db: &sqlx::PgPool,
    key: &Key,
    who: &Who,
    what: &str,
    input: &Value,
    call: F,
) -> Result<Act, sqlx::Error>
where
    F: FnOnce(Ticket) -> Fut,
    Fut: Future<Output = Result<(Option<String>, Value), Fail>>,
{
    let mut tx = db.begin().await?;
    // One target at a time: two windows with different words for it can't both go.
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1, 67))")
        .bind(format!("{}|{}|{}", key.company, key.kind, key.target))
        .execute(&mut *tx)
        .await?;
    // An older revision that may still have gone out stops a newer one: the person says what happened first.
    let other: Option<(String, Option<String>)> = sqlx::query_as(
        "select state, error from external_actions where company_id = $1::uuid and kind = $2 and target = $3 and revision <> $4
           and (state = 'uncertain' or (state = 'claimed' and claimed_at > now() - make_interval(mins => $5)))
          order by state desc limit 1",
    )
    .bind(&key.company)
    .bind(&key.kind)
    .bind(&key.target)
    .bind(&key.revision)
    .bind(LEASE_MINUTES as i32)
    .fetch_optional(&mut *tx)
    .await?;
    match other {
        Some((st, e)) if st == "uncertain" => return Ok(Act::Uncertain(e.unwrap_or_default())),
        Some(_) => return Ok(Act::Busy),
        None => {}
    }
    let claimed = claim_in(&mut tx, key, who, what, input).await?;
    tx.commit().await?;
    match claimed {
        Claim::Go(t) => finish(db, &t.clone(), call(t).await).await,
        Claim::Done(s) => Ok(Act::Already(s)),
        Claim::Busy(_) => Ok(Act::Busy),
        Claim::Uncertain(s) => Ok(Act::Uncertain(s.error.unwrap_or_default())),
    }
}

/// Record how a claimed call ended.
pub async fn finish(
    db: &sqlx::PgPool,
    t: &Ticket,
    r: Result<(Option<String>, Value), Fail>,
) -> Result<Act, sqlx::Error> {
    match r {
        Ok((id, v)) => {
            // It went out: a record that can't be saved leaves the claim open (swept to uncertain), never "failed".
            if let Err(e) = done(db, t, id.as_deref(), &v).await {
                eprintln!(
                    "external action {} went out but wasn't recorded: {e}",
                    t.kind
                );
            }
            Ok(Act::Did(id, v))
        }
        Err(f) => {
            if let Err(e) = failed(db, t, &f).await {
                eprintln!("external action {} couldn't record its end: {e}", t.kind);
            }
            Ok(match f {
                Fail::Refused(w) => Act::Refused(w),
                Fail::Uncertain(w) => Act::Uncertain(w),
            })
        }
    }
}

fn idem_of(key: &Key, tries: i32) -> String {
    let mut h = Sha256::new();
    for p in [&key.company, &key.kind, &key.target, &key.revision] {
        h.update(p.as_bytes());
        h.update([0u8]);
    }
    let base = hex::encode(&h.finalize()[..16]);
    if tries <= 1 {
        format!("gtm-{base}")
    } else {
        format!("gtm-{base}-{tries}")
    }
}

fn saved(r: &sqlx::postgres::PgRow) -> Saved {
    Saved {
        id: r.get("id"),
        state: r.get("state"),
        result_id: r.get("result_id"),
        result: r.get::<Option<Value>, _>("result").unwrap_or(Value::Null),
        error: r.get("error"),
        idem: r.get("idem_key"),
        input: r.get::<Option<Value>, _>("input").unwrap_or(Value::Null),
        age: r.get("age"),
    }
}

const COLS: &str = "id::text as id, state, result_id, result, error, idem_key, input, tries, what, \
                    extract(epoch from now() - claimed_at)::bigint as age, \
                    claimed_at < now() - make_interval(mins => $5) as stale";

/// Claim an action before anything leaves the app (its own transaction).
pub async fn claim(
    db: &sqlx::PgPool,
    key: &Key,
    who: &Who,
    what: &str,
    input: &Value,
) -> Result<Claim, sqlx::Error> {
    let mut tx = db.begin().await?;
    let c = claim_in(&mut tx, key, who, what, input).await?;
    tx.commit().await?;
    Ok(c)
}

/// `claim` inside the caller's transaction, so the claim commits together with what it consumes (an approval, a
/// proposal's token, a draft's state). The claim is only visible to other windows once that transaction commits.
pub async fn claim_in(
    tx: &mut Transaction<'_, Postgres>,
    key: &Key,
    who: &Who,
    what: &str,
    input: &Value,
) -> Result<Claim, sqlx::Error> {
    crate::paused::check()?;
    let idem = idem_of(key, 1);
    let ins = sqlx::query(
        "insert into external_actions (company_id, kind, target, revision, idem_key, what, input, approved_by, approval)
           values ($1::uuid, $2, $3, $4, $5, $6, $7, $8::uuid, $9)
         on conflict (company_id, kind, target, revision) do nothing
         returning id::text as id, tries",
    )
    .bind(&key.company)
    .bind(&key.kind)
    .bind(&key.target)
    .bind(&key.revision)
    .bind(&idem)
    .bind(what)
    .bind(input)
    .bind(who.user.as_deref())
    .bind(who.approval.as_deref())
    .fetch_optional(&mut **tx)
    .await?;
    if let Some(r) = ins {
        return Ok(Claim::Go(Ticket {
            id: r.get("id"),
            company: key.company.clone(),
            kind: key.kind.clone(),
            idem,
            tries: r.get("tries"),
            what: what.into(),
        }));
    }
    let r = sqlx::query(&format!(
        "select {COLS} from external_actions
          where company_id = $1::uuid and kind = $2 and target = $3 and revision = $4 for update"
    ))
    .bind(&key.company)
    .bind(&key.kind)
    .bind(&key.target)
    .bind(&key.revision)
    .bind(LEASE_MINUTES as i32)
    .fetch_one(&mut **tx)
    .await?;
    let s = saved(&r);
    match s.state.as_str() {
        "done" => Ok(Claim::Done(s)),
        "uncertain" => Ok(Claim::Uncertain(s)),
        "claimed" if r.get::<Option<bool>, _>("stale").unwrap_or(false) => {
            // Left mid-call past its lease: nobody knows if it went.
            mark_uncertain_in(tx, &s.id, "The app stopped while this was going out.").await?;
            let mut s = s;
            s.state = "uncertain".into();
            Ok(Claim::Uncertain(s))
        }
        "claimed" => Ok(Claim::Busy(s)),
        _ => {
            // failed: definitely refused before. A new explicit yes may try again, with a new idempotency key.
            let tries: i32 = r.get::<i32, _>("tries") + 1;
            let idem = idem_of(key, tries);
            sqlx::query(
                "update external_actions set state = 'claimed', tries = $2, idem_key = $3, input = $4, what = $5,
                   approved_by = $6::uuid, approval = $7, error = null, claimed_at = now(), done_at = null
                 where id = $1::uuid",
            )
            .bind(&s.id)
            .bind(tries)
            .bind(&idem)
            .bind(input)
            .bind(what)
            .bind(who.user.as_deref())
            .bind(who.approval.as_deref())
            .execute(&mut **tx)
            .await?;
            Ok(Claim::Go(Ticket {
                id: s.id,
                company: key.company.clone(),
                kind: key.kind.clone(),
                idem,
                tries,
                what: what.into(),
            }))
        }
    }
}

/// It went out: save the provider's id and answer, server-side, before anything is returned.
pub async fn done(
    db: &sqlx::PgPool,
    t: &Ticket,
    result_id: Option<&str>,
    result: &Value,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update external_actions set state = 'done', result_id = $2, result = $3, error = null, done_at = now()
          where id = $1::uuid and state in ('claimed', 'uncertain')",
    )
    .bind(&t.id)
    .bind(result_id)
    .bind(result)
    .execute(db)
    .await?;
    close_card(db, &t.company, &t.id, "It went out").await;
    Ok(())
}

/// `done` inside the caller's transaction (the result and the caller's own record commit together).
pub async fn done_in(
    tx: &mut Transaction<'_, Postgres>,
    t: &Ticket,
    result_id: Option<&str>,
    result: &Value,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update external_actions set state = 'done', result_id = $2, result = $3, error = null, done_at = now()
          where id = $1::uuid and state in ('claimed', 'uncertain')",
    )
    .bind(&t.id)
    .bind(result_id)
    .bind(result)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// It didn't succeed: a definite refusal frees it for the next explicit yes; an unsure end is kept uncertain (a Work
/// card asks the person to check), and nothing retries it.
pub async fn failed(db: &sqlx::PgPool, t: &Ticket, f: &Fail) -> Result<(), sqlx::Error> {
    match f {
        Fail::Refused(why) => {
            sqlx::query(
                "update external_actions set state = 'failed', error = $2, done_at = now() where id = $1::uuid and state = 'claimed'",
            )
            .bind(&t.id)
            .bind(why)
            .execute(db)
            .await?;
        }
        Fail::Uncertain(why) => {
            let mut tx = db.begin().await?;
            mark_uncertain_in(&mut tx, &t.id, why).await?;
            tx.commit().await?;
        }
    }
    Ok(())
}

/// How long after a lost answer the provider may still be working on it: "not there" only counts after this.
pub const SETTLE_SECONDS: i64 = 120;

/// Shorthand: `failed(…, Fail::Uncertain(why))`.
pub async fn uncertain(db: &sqlx::PgPool, t: &Ticket, why: &str) -> Result<(), sqlx::Error> {
    failed(db, t, &Fail::Uncertain(why.into())).await
}

async fn mark_uncertain_in(
    tx: &mut Transaction<'_, Postgres>,
    id: &str,
    why: &str,
) -> Result<(), sqlx::Error> {
    let r = sqlx::query(
        "update external_actions set state = 'uncertain', error = $2, done_at = now()
          where id = $1::uuid and state in ('claimed', 'uncertain')
          returning company_id::text as co, what, kind, target",
    )
    .bind(id)
    .bind(why)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some(r) = r {
        let co: String = r.get("co");
        let what: String = r.get("what");
        let kind: String = r.get("kind");
        let target: String = r.get("target");
        put_card_in(tx, &co, id, (&kind, &target), &what, why).await?;
    }
    Ok(())
}

/// Kinds that go out one per table row: their unsure rows share one card per column (the target before its ':').
fn grouped<'a>(kind: &str, target: &'a str) -> Option<&'a str> {
    (kind == "api.column").then(|| target.split(':').next().unwrap_or(target))
}
fn card_of(id: &str, kind: &str, target: &str) -> String {
    match grouped(kind, target) {
        Some(g) => format!("effect:{kind}:{g}"),
        None => format!("effect:{id}"),
    }
}

/// The Work card for an uncertain action: "Check this first", with "It went out" and "It didn't go out".
async fn put_card_in(
    tx: &mut Transaction<'_, Postgres>,
    co: &str,
    id: &str,
    (kind, target): (&str, &str),
    what: &str,
    why: &str,
) -> Result<(), sqlx::Error> {
    let what = if what.is_empty() { kind } else { what };
    let agent = agent_of(kind);
    let card = card_of(id, kind, target);
    let group = grouped(kind, target);
    let action = |out: &str| {
        let body = match group {
            Some(g) => json!({ "kind": kind, "group": g, "outcome": out }),
            None => json!({ "id": id, "outcome": out }),
        };
        json!({ "kind": "action", "name": "effects.resolve", "body": body,
                "say": if out == "done" { "Marked as sent" } else { "Marked as not sent: you can try again" } })
    };
    sqlx::query(
        "insert into needs_attention (company_id, id, agent, grp, urgent, title, sub, primary_action, secondary_action, source, action, alt_action)
           values ($1::uuid, $2, $3, 'needs', 'stopped', $4, $5, $6, $7, $8, $9, $10)
         on conflict (company_id, id) do update set grp = 'needs', urgent = 'stopped', title = excluded.title, sub = excluded.sub,
           primary_action = excluded.primary_action, secondary_action = excluded.secondary_action, done_at = null,
           action = excluded.action, alt_action = excluded.alt_action",
    )
    .bind(co)
    .bind(&card)
    .bind(agent)
    .bind(format!(
        "Check this first: {}{}",
        cut(what, 120),
        if group.is_some() { " (some rows)" } else { "" }
    ))
    .bind(format!(
        "It may already have gone out ({}). Nothing was retried. Check in the tool, then say what happened.",
        cut(why, 160)
    ))
    .bind(json!({ "label": "It went out" }))
    .bind(json!({ "label": "It didn't go out" }))
    .bind(&card)
    .bind(action("done"))
    .bind(action("not_sent"))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_owned()
    } else {
        let mut o: String = s.chars().take(n - 1).collect();
        o.push('…');
        o
    }
}

/// The Work agent a kind's card shows under.
fn agent_of(kind: &str) -> &'static str {
    let k = kind.split('.').next().unwrap_or("");
    match k {
        "instantly" | "smartlead" | "heyreach" | "lemlist" | "outbound" | "reply" => "outbound",
        "abm" | "mail" | "gmail" | "outlook" | "hubspot" | "crm" => "abm",
        "linkedin" | "social" => "social",
        "newsletter" | "kit" | "mailchimp" | "beehiiv" => "email",
        "github" | "webflow" | "wordpress" | "search" => "search",
        "gads" | "meta" | "liads" | "ads" => "ads",
        _ => "chief",
    }
}

async fn close_card(db: &sqlx::PgPool, co: &str, id: &str, sub: &str) {
    let Ok(Some((kind, target))) = sqlx::query_as::<_, (String, String)>(
        "select kind, target from external_actions where id::text = $1 and company_id = $2::uuid",
    )
    .bind(id)
    .bind(co)
    .fetch_optional(db)
    .await
    else {
        return;
    };
    // A shared card stays while another of its rows is still unsure.
    let _ = sqlx::query(
        "update needs_attention set grp = 'done', done_at = now(), urgent = null, primary_action = null, secondary_action = null, sub = $3
          where company_id = $1::uuid and id = $2 and grp <> 'done'
            and not exists (select 1 from external_actions x where $4::text is not null and x.company_id = $1::uuid and x.kind = $5
                              and x.state = 'uncertain' and split_part(x.target, ':', 1) = $4)",
    )
    .bind(co)
    .bind(card_of(id, &kind, &target))
    .bind(sub)
    .bind(grouped(&kind, &target))
    .bind(&kind)
    .execute(db)
    .await;
}

/// Say what happened to every unsure row that shares one card. How many it settled.
pub async fn resolve_group(
    db: &sqlx::PgPool,
    company: &str,
    kind: &str,
    group: &str,
    went_out: bool,
    user: Option<&str>,
) -> Result<usize, sqlx::Error> {
    let ids: Vec<String> = sqlx::query_scalar(
        "select id::text from external_actions where company_id = $1::uuid and kind = $2 and state = 'uncertain' and split_part(target, ':', 1) = $3",
    )
    .bind(company)
    .bind(kind)
    .bind(group)
    .fetch_all(db)
    .await?;
    for id in &ids {
        resolve(db, company, id, went_out, user).await?;
    }
    Ok(ids.len())
}

/// The provider was asked and the action is there (reconciled): it counts as done, with the found id.
pub async fn settle_found(
    db: &sqlx::PgPool,
    company: &str,
    id: &str,
    result_id: Option<&str>,
    result: &Value,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update external_actions set state = 'done', result_id = coalesce($3, result_id), result = $4, done_at = now()
          where id = $1::uuid and company_id = $2::uuid and state in ('claimed', 'uncertain')",
    )
    .bind(id)
    .bind(company)
    .bind(result_id)
    .bind(result)
    .execute(db)
    .await?;
    close_card(db, company, id, "Found it: it went out").await;
    Ok(())
}

/// The provider was asked and the action isn't there: definitely not done, so the next explicit yes may claim it.
pub async fn settle_not_found(
    db: &sqlx::PgPool,
    company: &str,
    id: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update external_actions set state = 'failed', error = 'Checked: it did not go out', done_at = now()
          where id = $1::uuid and company_id = $2::uuid and state = 'uncertain'",
    )
    .bind(id)
    .bind(company)
    .execute(db)
    .await?;
    close_card(db, company, id, "Checked: it didn't go out").await;
    Ok(())
}

/// The person checked: "done" (it went out) or "not_sent" (it didn't; the next yes may send it). Only an uncertain
/// action can be resolved. Returns its (kind, target) so its own record can follow; None when nothing was waiting.
pub async fn resolve(
    db: &sqlx::PgPool,
    company: &str,
    id: &str,
    went_out: bool,
    user: Option<&str>,
) -> Result<Option<(String, String)>, sqlx::Error> {
    let r: Option<(String, String)> = sqlx::query_as(
        "update external_actions set state = case when $3 then 'done' else 'failed' end,
           error = case when $3 then error else 'Checked by a person: it did not go out' end,
           resolved_by = $4::uuid, done_at = now()
          where id::text = $1 and company_id = $2::uuid and state = 'uncertain' returning kind, target",
    )
    .bind(id)
    .bind(company)
    .bind(went_out)
    .bind(account(user))
    .fetch_optional(db)
    .await?;
    if r.is_some() {
        close_card(
            db,
            company,
            id,
            if went_out {
                "Marked as sent"
            } else {
                "Marked as not sent"
            },
        )
        .await;
    }
    Ok(r)
}

/// The latest record of one target's action of a kind (any revision), e.g. to show "sent" on a screen.
pub async fn latest(
    db: &sqlx::PgPool,
    company: &str,
    kind: &str,
    target: &str,
) -> Result<Option<Saved>, sqlx::Error> {
    let r = sqlx::query(&format!(
        "select {COLS} from external_actions where company_id = $1::uuid and kind = $2 and target = $3 and $4::text is null
          order by claimed_at desc limit 1"
    ))
    .bind(company)
    .bind(kind)
    .bind(target)
    .bind(None::<String>)
    .bind(LEASE_MINUTES as i32)
    .fetch_optional(db)
    .await?;
    Ok(r.as_ref().map(saved))
}

/// Is any action for this target open (claimed or uncertain), whatever its revision? A new revision must not go out
/// while an older one may still be going.
pub async fn open_for(
    db: &sqlx::PgPool,
    company: &str,
    kind: &str,
    target: &str,
) -> Result<Option<Saved>, sqlx::Error> {
    let r = sqlx::query(&format!(
        "select {COLS} from external_actions where company_id = $1::uuid and kind = $2 and target = $3
           and state in ('claimed', 'uncertain') and $4::text is null order by claimed_at desc limit 1"
    ))
    .bind(company)
    .bind(kind)
    .bind(target)
    .bind(None::<String>)
    .bind(LEASE_MINUTES as i32)
    .fetch_optional(db)
    .await?;
    Ok(r.as_ref().map(saved))
}

/// Claims left `claimed` past the lease (or every one, at a desktop start: nothing is in flight then) become
/// uncertain with a Work card. Returns how many.
pub async fn sweep(db: &sqlx::PgPool, starting_sole: bool) -> Result<u64, sqlx::Error> {
    let ids: Vec<String> = sqlx::query_scalar(
        "select id::text from external_actions
          where state = 'claimed' and ($1 or claimed_at < now() - make_interval(mins => $2)) limit 500",
    )
    .bind(starting_sole)
    .bind(LEASE_MINUTES as i32)
    .fetch_all(db)
    .await?;
    let mut n = 0;
    for id in ids {
        let mut tx = db.begin().await?;
        mark_uncertain_in(&mut tx, &id, "The app stopped while this was going out.").await?;
        tx.commit().await?;
        n += 1;
    }
    Ok(n)
}

/// Is a standing rule on for this company (a person switched it on)? Off when there's no row.
pub async fn rule_on(db: &sqlx::PgPool, company: &str, rule: &str) -> Result<bool, sqlx::Error> {
    let on: Option<bool> = sqlx::query_scalar(
        "select on_since is not null from external_action_rules where company_id = $1::uuid and rule = $2",
    )
    .bind(company)
    .bind(rule)
    .fetch_optional(db)
    .await?;
    Ok(on.unwrap_or(false))
}

/// A person switches a standing rule on or off.
pub async fn set_rule(
    db: &sqlx::PgPool,
    company: &str,
    rule: &str,
    on: bool,
    user: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into external_action_rules (company_id, rule, on_since, set_by, set_at)
           values ($1::uuid, $2, case when $3 then now() end, $4::uuid, now())
         on conflict (company_id, rule) do update set on_since = case when $3 then coalesce(external_action_rules.on_since, now()) end,
           set_by = excluded.set_by, set_at = now()",
    )
    .bind(company)
    .bind(rule)
    .bind(on)
    .bind(account(user))
    .execute(db)
    .await?;
    Ok(())
}

/// Every external action still open for a company (claimed or uncertain), newest first: for screens and checks.
pub async fn open_list(db: &sqlx::PgPool, company: &str) -> Result<Vec<Value>, sqlx::Error> {
    let rows = sqlx::query(
        "select id::text as id, kind, target, revision, state, what, error, result_id, claimed_at::text as at
           from external_actions where company_id = $1::uuid and state in ('claimed', 'uncertain')
          order by claimed_at desc limit 200",
    )
    .bind(company)
    .fetch_all(db)
    .await?;
    Ok(rows
        .iter()
        .map(|r| {
            json!({ "id": r.get::<String, _>("id"), "kind": r.get::<String, _>("kind"), "target": r.get::<String, _>("target"),
                    "revision": r.get::<String, _>("revision"), "state": r.get::<String, _>("state"), "what": r.get::<String, _>("what"),
                    "error": r.get::<Option<String>, _>("error"), "resultId": r.get::<Option<String>, _>("result_id"),
                    "at": r.get::<String, _>("at") })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_and_transport_failures_split_into_refused_and_uncertain() {
        assert!(!Fail::from_http(400, "bad").is_uncertain());
        assert!(!Fail::from_http(429, "slow down").is_uncertain());
        assert!(Fail::from_http(408, "timeout").is_uncertain());
        assert!(Fail::from_http(500, "oops").is_uncertain());
        assert!(Fail::from_http(504, "gateway").is_uncertain());
        assert!(!Fail::from_transport(false, "refused").is_uncertain());
        assert!(Fail::from_transport(true, "timed out").is_uncertain());
    }

    #[test]
    fn errors_as_text_split_the_same_way() {
        for (t, unsure) in [
            ("hubspot refused: 502: bad gateway", true),
            ("hubspot refused: 409: exists", false),
            ("404: not connected", false),
            ("refused: channel_not_found", false),
            ("refused: internal_error", true),
            (
                "slack refused: 502: Connection service unreachable: x",
                true,
            ),
            ("something odd", true),
            ("Unknown action X", false),
        ] {
            assert_eq!(Fail::from_text(t).is_uncertain(), unsure, "{t}");
        }
    }

    #[test]
    fn the_idempotency_key_is_stable_and_changes_only_after_a_refusal() {
        let k = Key::new("c", "gmail.send", "a1", "r1");
        assert_eq!(idem_of(&k, 1), idem_of(&k, 1));
        assert_ne!(idem_of(&k, 1), idem_of(&k, 2));
        assert_ne!(
            idem_of(&k, 1),
            idem_of(&Key::new("c", "gmail.send", "a1", "r2"), 1)
        );
    }
}
