//! A run's live record: numbered events in `run_events` (text as it arrives, tool steps,
//! "retrying in N s", the CLI's session id, done / failed / stopped), written in batches every 150 ms so a token
//! stream doesn't write once per token. A reload or a second window reads them back after any seq. Also the run's
//! clock: the hard cap for the whole run (60 minutes for a chat answer, 4 hours for background work) and what is left of it.
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The most a chat answer may take, start to end. An AI that stops making progress is stopped by [`SILENCE`] long
/// before; this only ends one that never finishes.
pub const CHAT_CAP: Duration = Duration::from_secs(60 * 60);
/// The most background (scheduled) work may take.
pub const WORK_CAP: Duration = Duration::from_secs(4 * 60 * 60);
/// How long the CLI may say nothing before it counts as stuck (the bridge's watchdog; an announced retry adds its delay).
pub const SILENCE: Duration = Duration::from_secs(180);
pub const FLUSH: Duration = Duration::from_millis(150);

#[derive(Default)]
struct Buf {
    next: i32,
    queued: Vec<(i32, String, Value)>,
    closed: bool,
}

/// Events for one run: `emit` buffers, a task flushes every 150 ms, `close` flushes the rest.
#[derive(Clone)]
pub struct Events {
    pub run: String,
    db: PgPool,
    buf: Arc<Mutex<Buf>>,
}

impl Events {
    /// Start writing events for `run` (numbers carry on after any it already has: a retry or a Continue).
    pub async fn open(db: &PgPool, run: &str) -> Events {
        let last: i32 = sqlx::query_scalar(
            "select coalesce(max(seq), 0) from run_events where run_id::text = $1",
        )
        .bind(run)
        .fetch_one(db)
        .await
        .unwrap_or(0);
        let e = Events {
            run: run.to_owned(),
            db: db.clone(),
            buf: Arc::new(Mutex::new(Buf {
                next: last + 1,
                ..Default::default()
            })),
        };
        let me = e.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(FLUSH).await;
                let closed = me.buf.lock().map(|b| b.closed).unwrap_or(true);
                me.flush().await;
                if closed {
                    break;
                }
            }
        });
        e
    }

    pub fn emit(&self, kind: &str, data: Value) {
        if let Ok(mut b) = self.buf.lock() {
            // Text pieces next to each other become one event (fewer rows, same replay).
            if kind == "text"
                && let Some((_, k, d)) = b.queued.last_mut()
                && k == "text"
                && let (Some(a), Some(more)) = (d["t"].as_str(), data["t"].as_str())
            {
                *d = json!({ "t": format!("{a}{more}") });
                return;
            }
            let seq = b.next;
            b.next += 1;
            b.queued.push((seq, kind.to_owned(), data));
        }
    }

    async fn flush(&self) {
        let rows = match self.buf.lock() {
            Ok(mut b) => std::mem::take(&mut b.queued),
            Err(_) => return,
        };
        if rows.is_empty() {
            return;
        }
        let r = sqlx::query(
            "insert into run_events (run_id, seq, kind, data)
             select $1::uuid, s, k, d from unnest($2::int[], $3::text[], $4::jsonb[]) as x(s, k, d)
             on conflict do nothing",
        )
        .bind(&self.run)
        .bind(rows.iter().map(|r| r.0).collect::<Vec<_>>())
        .bind(rows.iter().map(|r| r.1.clone()).collect::<Vec<_>>())
        .bind(rows.iter().map(|r| r.2.clone()).collect::<Vec<_>>())
        .execute(&self.db)
        .await;
        if let Err(e) = r {
            eprintln!("[runs] events {}: {e}", self.run);
        }
    }

    /// Write what is left and stop the flusher.
    pub async fn close(&self) {
        if let Ok(mut b) = self.buf.lock() {
            b.closed = true;
        }
        self.flush().await;
    }
}

/// What a run knows about itself while it runs (a task-local, as the payer is).
#[derive(Clone)]
pub struct Run {
    pub id: String,
    pub started: Instant,
    pub cap: Duration,
    pub chat: bool,
    pub events: Events,
    /// The job's lease fence (None outside a claimed job).
    pub fence: Option<i64>,
}

impl Run {
    /// What is left of the run's cap.
    pub fn left(&self) -> Duration {
        self.cap.saturating_sub(self.started.elapsed())
    }
}

tokio::task_local! {
    static RUN: Run;
}

/// Run `f` as `run` (the AI calls inside it stream their events into it and keep to its cap).
pub async fn within<F: std::future::Future>(run: Run, f: F) -> F::Output {
    // Its charges are kept with its job.
    let job = run.id.clone();
    RUN.scope(run, gtm_engine::ledger::for_job(&job, f)).await
}

/// The run being worked on, if any.
pub fn current() -> Option<Run> {
    RUN.try_with(Clone::clone).ok()
}

/// Add an event to the current run (nothing outside one).
pub fn emit(kind: &str, data: Value) {
    if let Some(r) = current() {
        r.events.emit(kind, data);
    }
}

/// A chat tool call's write guard (a task-local, set around the tool's handler): the run's job and lease fence, and the
/// tool call's reservation key. Every write a tool can make checks it inside its own transaction ([`owned_in`]), so a
/// Stop or a lost lease that lands while the handler is waiting (on the AI, the network) stops its later writes.
#[derive(Clone, Debug)]
pub struct Guard {
    pub job: String,
    pub fence: Option<i64>,
    /// chat_tool_calls.key: marked applied in the same transaction as the call's first change.
    pub op: Option<String>,
}

tokio::task_local! {
    static GUARD: Guard;
}

/// Run `f` under `g` (the writes inside it check the run still holds its job).
pub async fn guarded<F: std::future::Future>(g: Guard, f: F) -> F::Output {
    // A tool's charges are kept with the answer it was called in.
    let job = g.job.clone();
    GUARD.scope(g, gtm_engine::ledger::for_job(&job, f)).await
}

/// The guard in force, if any.
pub fn guard() -> Option<Guard> {
    GUARD.try_with(Clone::clone).ok()
}

/// What a write refused by the guard says.
pub const STOPPED_WRITE: &str = "This answer was stopped: nothing more was done";

/// Inside a write's transaction, before its change: the run still holds its job (running, same fence, no Stop asked;
/// the job row is share-locked until the write commits, so a Stop waits for it or wins before it), and the tool call is
/// marked applied with the change. Nothing outside a guarded tool call.
pub async fn owned_in(c: &mut sqlx::PgConnection) -> Result<(), sqlx::Error> {
    let Some(g) = guard() else { return Ok(()) };
    if let Some(f) = g.fence {
        let ok: Option<i32> = sqlx::query_scalar(
            "select 1 from jobs where id::text = $1 and state = 'running' and lease_fence = $2
                and not coalesce((progress->>'stopAsked')::boolean, false) for share",
        )
        .bind(&g.job)
        .bind(f)
        .fetch_optional(&mut *c)
        .await?;
        if ok.is_none() {
            return Err(sqlx::Error::Protocol(STOPPED_WRITE.into()));
        }
    }
    if let Some(op) = &g.op {
        sqlx::query(
            "update chat_tool_calls set applied_at = coalesce(applied_at, now()) where key = $1",
        )
        .bind(op)
        .execute(&mut *c)
        .await?;
    }
    Ok(())
}

/// Events after `after`, oldest first (at most 500).
pub async fn after(db: &PgPool, run: &str, after: i64) -> Result<Vec<Value>, sqlx::Error> {
    let rows: Vec<(i32, String, Value, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "select seq, kind, data, at from run_events where run_id::text = $1 and seq > $2 order by seq limit 500",
    )
    .bind(run)
    .bind(after)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(seq, kind, data, at)| json!({ "seq": seq, "kind": kind, "data": data, "at": at.to_rfc3339() }))
        .collect())
}

/// The answer's text so far (every text event joined), for a Stop that keeps it.
pub async fn text_so_far(db: &PgPool, run: &str) -> String {
    sqlx::query_scalar::<_, Option<String>>(
        "select string_agg(data->>'t', '' order by seq) from run_events where run_id::text = $1 and kind = 'text'",
    )
    .bind(run)
    .fetch_one(db)
    .await
    .ok()
    .flatten()
    .unwrap_or_default()
}

/// The CLI session a run reported (`{engine, id}`), for Continue.
pub async fn session_of(db: &PgPool, run: &str) -> Option<Value> {
    sqlx::query_scalar::<_, Value>(
        "select data from run_events where run_id::text = $1 and kind = 'session' order by seq desc limit 1",
    )
    .bind(run)
    .fetch_optional(db)
    .await
    .ok()
    .flatten()
}

/// Why a run failed, in kinds that decide what happens next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// Worth one more try in 30–60 s (a network drop, a crash, the AI busy after its own retries).
    Transient,
    /// The plan's limit: wait until it resets.
    Limit,
    /// Signed out, or billing: a person must fix it; no retry.
    Account,
    /// A monthly budget is used up or paused: ask an admin for more or pay from another, then try again.
    Budget,
    /// The request itself is wrong: no retry.
    Invalid,
}

impl Failure {
    pub fn name(self) -> &'static str {
        match self {
            Failure::Transient => "transient",
            Failure::Limit => "limit",
            Failure::Account => "account",
            Failure::Budget => "budget",
            Failure::Invalid => "invalid",
        }
    }
    pub fn parse(s: &str) -> Option<Failure> {
        Some(match s {
            "transient" => Failure::Transient,
            "limit" => Failure::Limit,
            "account" | "signin" => Failure::Account,
            "budget" => Failure::Budget,
            "invalid" => Failure::Invalid,
            _ => return None,
        })
    }
}

/// A failure's kind from its words (what the AI bridge and the key path say).
pub fn classify(msg: &str) -> Failure {
    if gtm_engine::budgets::is_refusal(msg) {
        return Failure::Budget;
    }
    // A plan's own limit or stop (its title may hold any words): not the AI's limit, never tried again by itself.
    if gtm_engine::work_graph::is_limit(msg) || gtm_engine::work_graph::is_stopped(msg) {
        return Failure::Invalid;
    }
    let s = msg.to_lowercase();
    let has = |w: &[&str]| w.iter().any(|x| s.contains(x));
    if has(&[
        "sign in again",
        "connect your ai",
        "refused the key",
        "billing",
        "account on hold",
        "out of credit",
        "no ai on this computer",
    ]) {
        Failure::Account
    } else if has(&[
        "hit its limit",
        "hit your limit",
        "limit resets",
        "usage limit",
        "plan limit",
        "limit reached",
        "limit is reached",
        "rate limit",
        "resets at",
    ]) {
        Failure::Limit
    } else if has(&[
        "couldn't reach",
        "took too long",
        "took longer",
        "timed out",
        "said nothing",
        "didn't answer",
        "overloaded",
        "interrupted",
        "connection",
        "stopped (",
        "server error",
        "terminated",
    ]) {
        Failure::Transient
    } else {
        Failure::Invalid
    }
}

/// The text of a reply written as `{"answer": "…"}` so far, unescaped (a half-written answer streams as words, not
/// JSON). Text that isn't such JSON comes back as it is.
pub fn answer_so_far(raw: &str) -> String {
    let t = raw.trim_start();
    if !t.starts_with('{') {
        return raw.to_owned();
    }
    let Some(k) = t.find("\"answer\"") else {
        return String::new();
    };
    let rest = &t[k + 8..];
    let Some(q) = rest.find('"') else {
        return String::new();
    };
    let mut out = String::new();
    let mut chars = rest[q + 1..].chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => break,
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('u') => {
                    let h: String = chars.by_ref().take(4).collect();
                    if let Some(ch) = u32::from_str_radix(&h, 16).ok().and_then(char::from_u32) {
                        out.push(ch);
                    }
                }
                Some(o) => out.push(o),
                None => break,
            },
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn half_written_answers_read_as_words() {
        assert_eq!(
            answer_so_far("{\"answer\": \"Hi \\\"you\\\"\\nthere"),
            "Hi \"you\"\nthere"
        );
        assert_eq!(answer_so_far("{\"use\": \"work\""), "");
        assert_eq!(answer_so_far("Plain words"), "Plain words");
    }
    #[test]
    fn failures_by_kind() {
        assert_eq!(classify("Claude Code hit its limit"), Failure::Limit);
        // The plan limit in Claude Code's own words and in the desktop's: the screen says when it
        // resets and offers another model or AI, never "Try again".
        for m in [
            "You've hit your limit · resets 5pm (America/New_York)",
            "Your Claude plan limit is reached; it resets at 3:45 PM",
            "Claude AI usage limit reached|1767225600",
            "5-hour limit reached ∙ resets 5pm",
        ] {
            assert_eq!(classify(m), Failure::Limit, "{m}");
        }
        assert_eq!(
            classify("Codex needs you to sign in again"),
            Failure::Account
        );
        assert_eq!(
            classify("Claude Code couldn't reach the internet"),
            Failure::Transient
        );
        assert_eq!(
            classify("Claude Code doesn't offer that model"),
            Failure::Invalid
        );
    }
}
