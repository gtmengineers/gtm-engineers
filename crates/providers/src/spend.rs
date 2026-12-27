//! The one spending guard every paid provider request goes through.
//!
//! Before a paid request is sent, its enforceable ceiling (the most the provider may charge for it, also sent to the
//! gateway as its cost cap) is reserved durably, for the job it works for, after the work graph agreed that its owner
//! may spend that much now (`gtm_engine::work_graph::allow_in`). After the request, the hold is settled to the actual
//! cost. A request that may have gone out but gave no answer keeps its hold (it may have been charged); only a request
//! that was never sent gives its hold back.
//!
//! The guard itself lives in the engine (it needs the database); this crate only knows the trait, so every provider
//! client (the data gateway here, the picture, video, voice and AI clients elsewhere) can ask it. [`install`] sets the
//! process's guard once, at start-up.
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, OnceLock};

pub type BoxFut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The ceiling used when a caller gave none: the gateway is told this as its cost cap, so it is enforceable.
pub const DEFAULT_CEILING_USD: f64 = 0.5;

/// One paid request about to be sent.
#[derive(Clone, Debug)]
pub struct Ask {
    pub company: String,
    /// What is bought: the gateway endpoint, or e.g. `fal:veo3`, `elevenlabs:tts`, `anthropic:messages`.
    pub what: String,
    /// The most this request may cost, in dollars (sent to the provider as its cap where it takes one).
    pub ceiling_usd: f64,
    /// Paid on the company's own key with that provider (counted at the listed price, billed by the provider).
    pub own_key: bool,
    /// The agent and price-list action to record it under; None = the operation hold's, else the data agent's.
    pub spend_as: Option<(String, String)>,
    /// The operation hold this request belongs to (a ledger id): the request first uses what that hold reserved, and
    /// the hold takes the request's cost in when it settles (no cost is counted twice).
    pub parent: Option<String>,
    /// The provider takes a cost cap with the request (the data gateway does), so a smaller ceiling than asked may be
    /// granted when less is left; else the whole ceiling must fit or the request is refused.
    pub can_shrink: bool,
}

/// The price-list action metered AI calls are recorded under. A card's maximum is the price of the work it offered
/// (data, pictures), which never included the person's own AI: these count against a plan's monthly limit, not
/// against the card's maximum.
pub const WRITING: &str = "writing.ai";

/// Reads of work already bought (is the picture ready?): never refused, whatever is left to spend, since the purchase
/// was agreed when it was made. If one costs anything it is recorded after.
pub const FOLLOW_UPS: &[&str] = &[
    "reapi.tasks.get",
    "minimax.video-gen.task.status",
    "minimax.video-gen.result.retrieve",
];

/// A hold the guard granted: its id and the ceiling the request may cost at most (what to send as its cost cap).
#[derive(Clone, Debug)]
pub struct Granted {
    pub id: String,
    pub ceiling_usd: f64,
}

/// The guard: "may this owner spend `ceiling` now?", reserved durably; then settled.
pub trait Guard: Send + Sync {
    /// Reserve the request's ceiling for the job it works for, or refuse (in words). Returns the hold's id.
    fn hold(&self, ask: Ask) -> BoxFut<'_, Result<Granted, String>>;
    /// The request answered: keep what it actually cost (`provider`: who served it, for Activity).
    fn settle<'a>(&'a self, hold: &'a str, usd: f64, provider: Option<&'a str>) -> BoxFut<'a, ()>;
    /// The request was never sent: give the hold back.
    fn release<'a>(&'a self, hold: &'a str) -> BoxFut<'a, ()>;
    /// A cost already incurred by a request that needed no hold ([`FOLLOW_UPS`]): keep it.
    fn record(&self, ask: Ask, usd: f64) -> BoxFut<'_, ()>;
    /// The job charges are made for now, if any (to pass along with a request to this computer's AI bridge).
    fn job(&self) -> Option<String> {
        None
    }
}

static GUARD: OnceLock<Arc<dyn Guard>> = OnceLock::new();

/// Set the process's guard (the engine does this when it starts). Later calls keep the first.
pub fn install(g: Arc<dyn Guard>) {
    let _ = GUARD.set(g);
}

/// The process's guard, if one is installed.
pub fn guard() -> Option<Arc<dyn Guard>> {
    GUARD.get().cloned()
}

tokio::task_local! {
    static PARENT: String;
    static SPEND_AS: (String, String);
    static WHO: Arc<std::sync::Mutex<Who>>;
}

/// Who the work in scope is for: its company, the person who asked for it (a ledger user id or an email; whose budget
/// pays), and the budget it was told to pay from with who said so (an API key's).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Who {
    pub company: Option<String>,
    pub person: Option<String>,
    pub pays_from: Option<(String, String)>,
}
/// Who the work in scope is for, as far as it is known.
pub fn who() -> Who {
    WHO.try_with(|c| c.lock().map(|c| c.clone()).unwrap_or_default())
        .unwrap_or_default()
}
fn note(f: impl FnOnce(&mut Who)) {
    let _ = WHO.try_with(|c| {
        if let Ok(mut c) = c.lock() {
            f(&mut c);
        }
    });
}
/// Run `f` for `who`.
pub async fn for_who<F: Future>(who: Who, f: F) -> F::Output {
    WHO.scope(Arc::new(std::sync::Mutex::new(who)), f).await
}
/// The work in scope was asked for by `person` (known once they are read).
pub fn note_person(person: &str) {
    note(|w| w.person = Some(person.to_owned()));
}
/// The person the work in scope was asked for by, if known.
pub fn person() -> Option<String> {
    who().person
}
/// The work in scope pays from `budget`; `by`: what says so (said when that budget stops it).
pub fn note_pays_from(budget: &str, by: &str) {
    note(|w| w.pays_from = Some((budget.to_owned(), by.to_owned())));
}
/// The budget the work in scope was told to pay from, and by what.
pub fn pays_from() -> Option<(String, String)> {
    who().pays_from
}

/// Run `f` (a web request, a background job) with a place to note the company it works for. Paid AI calls that don't
/// name a company themselves are counted for it.
pub async fn for_company<F: Future>(company: Option<String>, f: F) -> F::Output {
    for_who(
        Who {
            company,
            ..Default::default()
        },
        f,
    )
    .await
}

/// The work in scope is for `company` (known once the member is read).
pub fn note_company(company: &str) {
    note(|w| w.company = Some(company.to_owned()));
}

/// The company the work in scope is for, if known.
pub fn company() -> Option<String> {
    who().company
}

/// Run `f` with paid requests inside it recorded under `agent` and price-list `action` (unless they say otherwise).
pub async fn recorded_as<F: Future>(agent: &str, action: &str, f: F) -> F::Output {
    SPEND_AS
        .scope((agent.to_owned(), action.to_owned()), f)
        .await
}

/// The agent and action in scope, if any.
pub fn spend_as() -> Option<(String, String)> {
    SPEND_AS.try_with(Clone::clone).ok()
}

/// Run `f` with `hold` (an operation's ledger reservation) as the parent of every paid request made inside it.
pub async fn under<F: Future>(hold: &str, f: F) -> F::Output {
    PARENT.scope(hold.to_owned(), f).await
}

/// (task, company) → its open operation holds, innermost last.
type OpenHolds = std::collections::HashMap<(Option<tokio::task::Id>, String), Vec<String>>;

/// Operation holds still open, by the task that made them and their company (newest last). An operation reserves its
/// hold (`ledger::reserve`) and then makes its paid requests in the same task, so a request finds its operation here
/// without every caller passing it along (outside any task, the company alone tells). Work handed to another task
/// passes it explicitly ([`under`] or `CallOptions::parent`); a request that finds none is counted on its own.
static OPEN: std::sync::LazyLock<std::sync::Mutex<OpenHolds>> =
    std::sync::LazyLock::new(Default::default);

/// An operation hold was reserved in this task for `company`.
pub fn opened(company: &str, hold: &str) {
    let task = tokio::task::try_id();
    if let Ok(mut m) = OPEN.lock() {
        if m.len() > 50_000 {
            m.clear();
        }
        m.entry((task, company.to_owned()))
            .or_default()
            .push(hold.to_owned());
    }
}

/// An operation hold settled or was refunded.
pub fn closed(hold: &str) {
    if let Ok(mut m) = OPEN.lock() {
        m.retain(|_, v| {
            v.retain(|h| h != hold);
            !v.is_empty()
        });
    }
}

/// The operation holds this task has open, by company (to carry into work it hands to another task).
pub fn open_here() -> Vec<(String, String)> {
    let task = tokio::task::try_id();
    OPEN.lock()
        .map(|m| {
            m.iter()
                .filter(|((t, _), _)| *t == task)
                .flat_map(|((_, c), hs)| hs.iter().map(move |h| (c.clone(), h.clone())))
                .collect()
        })
        .unwrap_or_default()
}

/// A new request on this task (a kept-alive connection serves many): it isn't part of what an earlier one opened.
pub fn fresh() {
    let task = tokio::task::try_id();
    if let Ok(mut m) = OPEN.lock() {
        m.retain(|(t, _), _| *t != task);
    }
}

/// Open these holds in this task too (work handed on from the task that reserved them).
pub fn adopt(open: &[(String, String)]) {
    for (company, hold) in open {
        opened(company, hold);
    }
}

/// The operation hold in scope, if any.
pub fn parent() -> Option<String> {
    PARENT.try_with(Clone::clone).ok()
}

/// The operation hold for a request by `company` now: the one in scope, else the newest one this task opened.
pub fn parent_for(company: &str) -> Option<String> {
    parent().or_else(|| {
        let task = tokio::task::try_id();
        OPEN.lock()
            .ok()?
            .get(&(task, company.to_owned()))?
            .last()
            .cloned()
    })
}

/// What a paid request ended as.
pub enum Ended {
    /// It answered: what it cost.
    Cost(f64),
    /// It was never sent (refused before going out, a connection that never opened): nothing was spent.
    NotSent,
    /// It may have gone out (a timeout, a dropped answer): keep the hold, it may have been charged.
    Unknown,
}

/// Run one paid request under the guard: hold its ceiling, run it, settle what it cost. `f` returns its result and
/// how it ended. With no guard installed (unit tests of a client on its own), `f` simply runs.
pub async fn paid<T, F>(ask: Ask, f: F) -> Result<T, String>
where
    F: Future<Output = (T, Ended)>,
{
    let Some(g) = guard() else {
        return Ok(f.await.0);
    };
    let hold = g.hold(ask).await?.id;
    let (out, ended) = f.await;
    match ended {
        Ended::Cost(usd) => g.settle(&hold, usd.max(0.), None).await,
        Ended::NotSent => g.release(&hold).await,
        Ended::Unknown => {}
    }
    Ok(out)
}

/// Like [`paid`], for a request that may fail: an error keeps its hold unless it says it was never sent.
pub async fn hold(ask: Ask) -> Result<Option<Held>, String> {
    let Some(g) = guard() else { return Ok(None) };
    let id = g.hold(ask).await?.id;
    Ok(Some(Held { g, id }))
}

/// A hold taken by [`hold`]. Dropping it without settling keeps it (the request may have been charged).
pub struct Held {
    g: Arc<dyn Guard>,
    pub id: String,
}
impl Held {
    pub async fn settle(self, usd: f64, provider: Option<&str>) {
        self.g.settle(&self.id, usd.max(0.), provider).await
    }
    pub async fn release(self) {
        self.g.release(&self.id).await
    }
}
