//! PR & Media (Node `pipeline/pr/`): the press desk (journalist requests from HARO-style digests, answered from the
//! desk), and outreach (angles from the news, journalists by byline, pitch campaigns with one follow-up, podcasts,
//! guest posts, listings, coverage). Paid data goes through the data gateway (`gtm_providers`), the company's AI writes
//! every draft (`Writer`), mail goes out from the company's own press-desk inbox (`mail::OpenMail`).
//!
//! Every time check uses `Pr::now` (tests set it), as Node used `Date.now()`.

pub mod angles;
pub mod answers;
pub mod coverage;
pub mod data;
pub mod digests;
pub mod guest_posts;
pub mod inbox;
pub mod jobs;
pub mod journalists;
pub mod knowledge;
pub mod listings;
pub mod mail;
pub mod overview;
pub mod pitches;
pub mod podcasts;
pub mod settings;
pub mod util;

use gtm_engine::ledger::{self, Credits, Reserve};
use serde_json::Value;
use sqlx::{PgPool, Postgres, postgres::PgArguments, query::QueryScalar};
use std::{future::Future, pin::Pin, sync::Arc};

pub type BoxFut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The user id Node used for scheduled work.
pub const SYSTEM_USER: &str = "system";

/// Node's `PrError`: a status, the words the screen shows, and an optional code. Status 0 is "something else broke"
/// (a database error): the route answers with its own generic words, as Node's catch-all did.
#[derive(Debug, Clone)]
pub struct PrError {
    pub status: u16,
    pub message: String,
    pub code: String,
}
impl PrError {
    pub fn new(status: u16, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            code: String::new(),
        }
    }
    pub fn code(status: u16, message: impl Into<String>, code: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            code: code.into(),
        }
    }
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(0, message)
    }
}
impl std::fmt::Display for PrError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.message.fmt(f)
    }
}
impl From<sqlx::Error> for PrError {
    fn from(e: sqlx::Error) -> Self {
        Self::internal(format!("Database error: {e}"))
    }
}
impl From<gtm_engine::Error> for PrError {
    fn from(e: gtm_engine::Error) -> Self {
        Self::internal(e.to_string())
    }
}
pub type R<T> = Result<T, PrError>;

/// The company's AI (Node `prWrite` → `writeFor`): one hook so tests can follow the prompt's instructions.
pub trait Writer: Send + Sync {
    fn write<'a>(
        &'a self,
        user: &'a str,
        company: &'a str,
        prompt: &'a str,
        system: &'a str,
        timeout_ms: u64,
    ) -> BoxFut<'a, Result<String, gtm_ai::Error>>;
}

/// The server's AI (`AI_API_KEY` + `AI_MODEL`); without them every draft waits ("waiting_ai"), never made up.
pub struct LiveWriter(pub Option<gtm_ai::Client>);
impl LiveWriter {
    pub fn from_env() -> Self {
        Self(gtm_ai::Client::new(gtm_ai::Config::from_lookup(|k: &str| std::env::var(k).ok())).ok())
    }
}
impl Writer for LiveWriter {
    fn write<'a>(
        &'a self,
        _user: &'a str,
        company: &'a str,
        prompt: &'a str,
        system: &'a str,
        timeout_ms: u64,
    ) -> BoxFut<'a, Result<String, gtm_ai::Error>> {
        Box::pin(async move {
            let ai = self.0.as_ref().ok_or_else(|| gtm_ai::Error {
                message: gtm_ai::NOT_CONFIGURED.into(),
                not_connected: true,
            })?;
            let o = gtm_ai::ChatOptions {
                timeout_ms: Some(timeout_ms),
                company: Some(company.to_owned()),
                ..Default::default()
            };
            ai.complete(prompt, Some(system), false, &o).await
        })
    }
}

/// Everything PR needs from outside, made once per process (`from_env`) or by tests.
#[derive(Clone)]
pub struct Pr {
    pub db: PgPool,
    /// The data gateway (always built: without a token every call fails and the screens say so).
    pub providers: gtm_providers::Providers,
    /// `PROVIDER_MODE=mock`: judgments are the stand-in ones (Node `isMock()`).
    pub mock: bool,
    pub writer: Arc<dyn Writer>,
    pub mail: mail::OpenMail,
    pub credits: Credits,
    /// Milliseconds since 1970 (Node `Date.now()`).
    pub now: Arc<dyn Fn() -> i64 + Send + Sync>,
    /// `QUEUE_MODE=inline`: background work runs in this process (tests, local), else it goes on the job queue.
    pub inline: bool,
}

impl Pr {
    pub fn from_env(db: PgPool) -> Self {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let mock = get("PROVIDER_MODE").as_deref() == Some("mock") && !gtm_providers::app_live();
        let providers = gtm_providers::Providers::new(
            gtm_providers::Mode::from_provider_mode(get("PROVIDER_MODE").as_deref()),
            get("TREG_BASE_URL").unwrap_or_else(|| "https://treg.to".into()),
            get("TREG_TOKEN"),
            Default::default(),
        )
        .expect("providers");
        let credits = get("CREDIT_USD")
            .and_then(|v| v.parse().ok())
            .and_then(|v| Credits::new(v).ok())
            .unwrap_or_default();
        Self {
            db,
            providers,
            mock,
            writer: Arc::new(LiveWriter::from_env()),
            mail: mail::OpenMail::from_env(),
            credits,
            now: Arc::new(|| chrono::Utc::now().timestamp_millis()),
            inline: get("QUEUE_MODE").as_deref() == Some("inline"),
        }
    }
    pub fn now_ms(&self) -> i64 {
        (self.now)()
    }
    pub fn now_iso(&self) -> String {
        util::iso_ms(self.now_ms())
    }
    pub fn today(&self) -> String {
        self.now_iso()[..10].to_owned()
    }

    // ---- money ------------------------------------------------------------------------------------------------------
    pub async fn reserve(
        &self,
        company: &str,
        user: &str,
        action: &str,
        reference: &str,
    ) -> R<String> {
        self.reserve_units(company, user, action, reference, 1.)
            .await
    }
    /// The same action done `units` times over (a scan of every topic, say).
    pub async fn reserve_units(
        &self,
        company: &str,
        user: &str,
        action: &str,
        reference: &str,
        units: f64,
    ) -> R<String> {
        let r = ledger::reserve(
            &self.db,
            Reserve {
                company,
                user,
                agent: "pr",
                action_key: action,
                units,
                reference,
                credits: None,
                why: "",
            },
            self.credits,
        )
        .await?;
        Ok(r.id.to_string())
    }
    pub async fn settle(&self, hold: &str, usd: f64) -> R<()> {
        ledger::settle(&self.db, hold, usd, None, None, None, self.credits).await?;
        Ok(())
    }
    pub async fn refund(&self, hold: &str) -> R<()> {
        ledger::refund(&self.db, hold).await?;
        Ok(())
    }

    /// One writing turn with the company's Knowledge facts in it (Node `writeWithKnowledge(prWrite, "search", …)`).
    pub async fn write(
        &self,
        user: &str,
        company: &str,
        prompt: &str,
        system: &str,
        timeout_ms: u64,
    ) -> Result<(String, Vec<String>), gtm_ai::Error> {
        let k = knowledge::knowledge_for(&self.db, company, "search", self.now_ms()).await;
        // PR's writing is the company's own content (pitches, guest posts, review asks): in its "Write in" language.
        let system = crate::b::write_in::with_line(&self.db, company, system).await;
        let reply = self
            .writer
            .write(
                user,
                company,
                &knowledge::with_knowledge(prompt, &k),
                &system,
                timeout_ms,
            )
            .await?;
        Ok(knowledge::take_used(&reply, &k))
    }

    /// Hand work to the worker (or run it here when inline). `key` de-duplicates waiting jobs, as graphile's jobKey.
    pub async fn enqueue(&self, task: &str, payload: Value, key: Option<String>) -> R<()> {
        if self.inline {
            let me = self.clone();
            let task = task.to_owned();
            tokio::spawn(gtm_engine::spend::carry(async move {
                if let Err(e) = jobs::run_task(&me, &task, &payload).await {
                    eprintln!("{task}: {e}");
                }
            }));
            return Ok(());
        }
        let mut job = gtm_jobs::NewJob::new(task, payload).max_attempts(2);
        if let Some(k) = key {
            job = job.key(k);
        }
        gtm_jobs::route::enqueue_many(&self.db, vec![job]).await?;
        Ok(())
    }
}

// ---- database helpers: rows come back as JSON objects, as node-pg gave them ------------------------------------------

/// A bound value. Timestamps and dates are passed as text and cast in the SQL (`$2::timestamptz`), as Node did.
#[derive(Debug, Clone)]
pub enum A {
    S(String),
    O(Option<String>),
    I(i64),
    OI(Option<i64>),
    B(bool),
    OB(Option<bool>),
    J(Value),
    V(Vec<String>),
    F(f64),
}
impl From<&str> for A {
    fn from(s: &str) -> Self {
        A::S(s.to_owned())
    }
}
impl From<String> for A {
    fn from(s: String) -> Self {
        A::S(s)
    }
}
impl From<&String> for A {
    fn from(s: &String) -> Self {
        A::S(s.clone())
    }
}
impl From<Option<String>> for A {
    fn from(s: Option<String>) -> Self {
        A::O(s)
    }
}
impl From<i64> for A {
    fn from(n: i64) -> Self {
        A::I(n)
    }
}
impl From<bool> for A {
    fn from(b: bool) -> Self {
        A::B(b)
    }
}
impl From<Value> for A {
    fn from(v: Value) -> Self {
        A::J(v)
    }
}
impl From<Vec<String>> for A {
    fn from(v: Vec<String>) -> Self {
        A::V(v)
    }
}

fn bind<'q>(
    mut q: QueryScalar<'q, Postgres, Value, PgArguments>,
    args: &[A],
) -> QueryScalar<'q, Postgres, Value, PgArguments> {
    for a in args {
        q = match a.clone() {
            A::S(s) => q.bind(s),
            A::O(s) => q.bind(s),
            A::I(n) => q.bind(n),
            A::OI(n) => q.bind(n),
            A::B(b) => q.bind(b),
            A::OB(b) => q.bind(b),
            A::J(v) => q.bind(v),
            A::V(v) => q.bind(v),
            A::F(f) => q.bind(f),
        };
    }
    q
}

/// Every row of a select (or of an insert/update … returning), each as a JSON object.
pub async fn rows<'e, E: sqlx::PgExecutor<'e>>(ex: E, sql: &str, args: &[A]) -> R<Vec<Value>> {
    let sql = format!("with t as ({sql}) select to_jsonb(t) from t");
    Ok(bind(sqlx::query_scalar::<_, Value>(&sql), args)
        .fetch_all(ex)
        .await?)
}
/// The first row, if any.
pub async fn one<'e, E: sqlx::PgExecutor<'e>>(ex: E, sql: &str, args: &[A]) -> R<Option<Value>> {
    Ok(rows(ex, sql, args).await?.into_iter().next())
}
/// A statement whose rows aren't needed.
pub async fn exec<'e, E: sqlx::PgExecutor<'e>>(ex: E, sql: &str, args: &[A]) -> R<u64> {
    let mut q = sqlx::query(sql);
    for a in args {
        q = match a.clone() {
            A::S(s) => q.bind(s),
            A::O(s) => q.bind(s),
            A::I(n) => q.bind(n),
            A::OI(n) => q.bind(n),
            A::B(b) => q.bind(b),
            A::OB(b) => q.bind(b),
            A::J(v) => q.bind(v),
            A::V(v) => q.bind(v),
            A::F(f) => q.bind(f),
        };
    }
    Ok(q.execute(ex).await?.rows_affected())
}
