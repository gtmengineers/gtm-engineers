//! POST /api/a/<name>: the chat-first app's actions (its `pipeline/actions`), for the signed-in person's company. Each
//! names the least role it needs; names not here answer 404 "Not wired yet" before sign-in is checked, as the app does.
//! A refusal (400) says the app's own words, unless they'd show a supplier, the database or the network; anything else
//! is a 500 "That didn't work · try again".
mod abm;
mod abm_jobs;
pub mod added_tools;
mod areas;
pub mod articles;
pub mod auto_spend;
mod chat;
pub mod chat_mcp;
pub mod chat_tools;
pub mod creatives_make;
pub mod data;
pub mod data_list;
pub mod delegate;
pub mod effects;
pub mod first_run;
pub mod follow_up;
pub mod goal;
pub mod goal_skip;
pub mod loops;
mod outbound;
pub(crate) mod outbound_jobs;
pub mod playbook_jobs;
mod playbooks;
pub mod posts;
mod profile;
pub(crate) mod recheck;
pub mod runner;
pub mod runs;
pub(crate) mod search;
pub mod search_act;
mod search_jobs;
mod setup;
pub mod slack_jobs;
mod suggest;
mod team;
pub mod triggers;
mod welcome;
pub(crate) mod work;

use super::Api;
use axum::http::HeaderMap;
use gtm_areas::b::{CompanySession, Role};
use gtm_areas::toolkit::js;
use gtm_auth::own::SessionError;
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;
use std::sync::LazyLock;

#[derive(Debug)]
pub enum AErr {
    Bad(String),
    Session(SessionError),
    Other(String),
}
impl From<sqlx::Error> for AErr {
    fn from(e: sqlx::Error) -> Self {
        AErr::Other(e.to_string())
    }
}
impl From<gtm_areas::b::Error> for AErr {
    fn from(e: gtm_areas::b::Error) -> Self {
        match e {
            gtm_areas::b::Error::Bad(m) => AErr::Bad(m),
            other => AErr::Other(other.to_string()),
        }
    }
}
impl From<SessionError> for AErr {
    fn from(e: SessionError) -> Self {
        AErr::Session(e)
    }
}
pub type AR = Result<Value, AErr>;
pub fn bad(m: impl Into<String>) -> AErr {
    AErr::Bad(m.into())
}

/// What an action runs with: the server, the person and company, and the request's headers (an action run for a Work
/// card or a chat approval gets none of the click's own, as the app's `new Request("http://local/…")`).
pub struct Cx<'a> {
    pub api: &'a Api,
    pub s: &'a CompanySession,
    pub h: &'a HeaderMap,
}
impl Cx<'_> {
    pub fn db(&self) -> &gtm_db::PgPool {
        &self.api.db
    }
    pub fn co(&self) -> &str {
        &self.s.company_id
    }
    /// `s.user.name || s.user.email`.
    pub fn who(&self) -> String {
        if self.s.user.name.is_empty() {
            self.s.user.email.clone()
        } else {
            self.s.user.name.clone()
        }
    }
    /// The person's id, or None for the demo stand-in.
    pub fn user_id(&self) -> Option<&str> {
        Some(self.s.user.id.as_str()).filter(|u| *u != "demo")
    }
    /// The language the app asked in (`x-gtm-lang`; English when missing): pass it to `gtm_core::i18n::tr`.
    pub fn lang(&self) -> &'static str {
        gtm_core::i18n::lang_from(self.h.get("x-gtm-lang").and_then(|v| v.to_str().ok()))
    }
    /// `tr(cx.lang(), …)`: customer-facing text in the person's language.
    pub fn tr(&self, english: &str, vars: &[(&str, &str)]) -> String {
        gtm_core::i18n::tr(self.lang(), english, vars)
    }
}

// ---- body helpers: the app's `b?.x`, `str()`, `String(x ?? "")`, `arr()` -------------------------------------------

/// `b?.[k]` (Null when missing or `b` isn't an object).
pub fn g<'a>(b: &'a Value, k: &str) -> &'a Value {
    static NULL: Value = Value::Null;
    match b {
        Value::Object(m) => m.get(k).unwrap_or(&NULL),
        _ => &NULL,
    }
}
/// `typeof v === "string" ? v.trim().slice(0, max) : ""`.
pub fn str_(v: &Value, max: usize) -> String {
    v.as_str()
        .map_or_else(String::new, |s| js::slice(js::trim(s), max))
}
/// `String(v ?? "")`.
pub fn sv(v: &Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        js::string(v)
    }
}
/// `Array.isArray(v) ? v : null`.
pub fn arr(v: &Value) -> Option<&Vec<Value>> {
    v.as_array()
}
/// `JSON.stringify(v ?? null).length` (UTF-16 units).
pub fn size(v: &Value) -> usize {
    gtm_areas::wh::store::stringify(v).encode_utf16().count()
}
/// UTF-16 length, as `s.length`.
pub fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}
/// `{ ...a, ...b }` for JSON objects (anything else spreads to nothing; a string to its characters).
pub fn spread(into: &mut serde_json::Map<String, Value>, v: &Value) {
    match v {
        Value::Object(m) => {
            for (k, x) in m {
                into.insert(k.clone(), x.clone());
            }
        }
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                into.insert(i.to_string(), x.clone());
            }
        }
        Value::String(s) => {
            for (i, c) in s.chars().enumerate() {
                into.insert(i.to_string(), Value::String(c.to_string()));
            }
        }
        _ => {}
    }
}

// ---- the list ----------------------------------------------------------------------------------------------------

const NEEDS: &[(&str, Role)] = &[
    // Work (pipeline/actions/work.ts)
    ("frame.decideWork", Role::Editor),
    // Chief hands an ask to an agent (chief.ts, pipeline/b/delegate.ts)
    ("chief.delegate", Role::Editor),
    // Set-up (setup.ts)
    ("frame.saveCompany", Role::Editor),
    ("frame.saveCompetitors", Role::Editor),
    ("frame.saveConnection", Role::Editor),
    ("frame.removeConnection", Role::Editor),
    ("frame.saveKey", Role::Owner),
    ("frame.saveAdApp", Role::Owner),
    ("frame.removeKey", Role::Owner),
    ("frame.saveSetup", Role::Editor),
    ("frame.saveBoard", Role::Editor),
    ("frame.addCustomAgent", Role::Editor),
    ("frame.updateCustomAgent", Role::Editor),
    ("frame.removeCustomAgent", Role::Editor),
    // First open (welcome.ts)
    ("frame.peekSite", Role::Viewer),
    ("frame.saveMe", Role::Viewer),
    // The first run's site read and the shared company profile (profile.rs)
    ("frame.readSite", Role::Editor),
    ("frame.confirmProfile", Role::Editor),
    // Chats (chief.ts)
    ("frame.editChatMessage", Role::Viewer),
    ("frame.deleteChatMessage", Role::Viewer),
    ("frame.chatSignal", Role::Viewer),
    ("chief.ask", Role::Viewer),
    ("chief.askDone", Role::Viewer),
    ("chief.stopAsk", Role::Viewer),
    ("chief.runEvents", Role::Viewer),
    ("chief.memoryEdit", Role::Viewer),
    ("chief.memoryForget", Role::Viewer),
    ("chief.memoryAdd", Role::Viewer),
    ("chief.memoryPin", Role::Viewer),
    ("chief.renameChat", Role::Viewer),
    ("chief.archiveChat", Role::Viewer),
    ("chief.deleteChat", Role::Viewer),
    ("frame.createTeamChat", Role::Editor),
    ("frame.postInChat", Role::Editor),
    ("frame.updateChat", Role::Editor),
    ("frame.approveInChat", Role::Editor),
    ("frame.markChatRead", Role::Viewer),
    ("frame.askInChat", Role::Editor),
    // Team and schedules (index.ts)
    ("frame.invite", Role::Owner),
    ("frame.setRole", Role::Owner),
    ("frame.removeMember", Role::Owner),
    ("frame.switchCompany", Role::Viewer),
    ("search.readCompetitors", Role::Editor),
    ("frame.updateSchedule", Role::Editor),
    ("frame.scheduleBudget", Role::Editor),
    ("frame.skipSchedule", Role::Editor),
    ("frame.runSchedule", Role::Editor),
    ("frame.saveSchedule", Role::Editor),
    // Playbooks, goals and the influencer finder (playbooks.ts)
    ("chief.draftPlaybook", Role::Editor),
    ("chief.logGoal", Role::Editor),
    ("chief.pickPlays", Role::Editor),
    ("chief.updatePlaybook", Role::Editor),
    ("chief.testPlaybook", Role::Editor),
    ("chief.editSteps", Role::Editor),
    ("chief.planGoal", Role::Editor),
    ("chief.finderStep", Role::Editor),
    ("chief.approvePlan", Role::Editor),
    ("chief.askForStep", Role::Editor),
    ("chief.deletePlaybook", Role::Editor),
    // ABM's older entry points, Creatives, tables, a tool's sign-in (outbound.ts, next-steps.ts, media.ts, table.ts)
    ("abm.buildAccounts", Role::Editor),
    ("abm.importHubspot", Role::Editor),
    ("abm.uploadAccounts", Role::Editor),
    ("abm.findBuyingGroup", Role::Editor),
    ("creatives.approve", Role::Editor),
    ("table.save", Role::Editor),
    ("frame.connectTool", Role::Editor),
    // Outbound, LinkedIn, Newsletter and PR (outbound.ts, media.ts, next-steps.ts)
    ("outbound.enrich", Role::Editor),
    ("outbound.approveDrafts", Role::Editor),
    ("outbound.send", Role::Editor),
    ("outbound.pollReplies", Role::Editor),
    ("outbound.saveCampaignPlan", Role::Editor),
    ("outbound.approveCampaignPlan", Role::Editor),
    ("outbound.findLeads", Role::Editor),
    ("outbound.saveFound", Role::Editor),
    ("linkedin.planWeek", Role::Editor),
    ("linkedin.writePost", Role::Editor),
    ("linkedin.approvePost", Role::Editor),
    ("linkedin.savePost", Role::Editor),
    ("linkedin.publishDue", Role::Editor),
    ("newsletter.plan", Role::Editor),
    ("newsletter.send", Role::Editor),
    ("pr.findIdeas", Role::Editor),
    ("pr.findJournalists", Role::Editor),
    ("pr.findPodcasts", Role::Editor),
    ("pr.dismissIdea", Role::Editor),
    ("pr.restoreIdea", Role::Editor),
    ("pr.checkCoverage", Role::Editor),
    // Search (search.ts)
    ("search.act", Role::Editor),
    ("search.track", Role::Editor),
    ("search.untrack", Role::Editor),
    ("search.addPrompts", Role::Editor),
    ("search.removePrompts", Role::Editor),
    ("search.run", Role::Editor),
    ("search.write", Role::Editor),
    ("search.tool.keywords", Role::Editor),
    ("search.tool.serp", Role::Editor),
    ("search.tool.topicalMap", Role::Editor),
    ("search.tool.cannibalisation", Role::Editor),
    // Agent triggers (playbooks.ts, pipeline/b/triggers.ts)
    ("chief.setPlaybookTrigger", Role::Editor),
    ("chief.testPlaybookTrigger", Role::Editor),
    ("chief.checkPlaybookPage", Role::Editor),
    ("chief.sendTestHook", Role::Editor),
    ("chief.newHookAddress", Role::Editor),
    ("chief.removePlaybookTrigger", Role::Editor),
    ("chief.saveAgentTrigger", Role::Editor),
    ("chief.setTriggerOn", Role::Editor),
    // Proactive suggestions (suggest.rs, pipeline/b/suggest)
    // Their own posts, what works, and the playbooks' order (posts.rs)
    ("chief.postAccountAdd", Role::Editor),
    ("chief.postAccountSet", Role::Editor),
    ("chief.postAccountRemove", Role::Editor),
    ("frame.dataUpdate", Role::Editor),
    ("frame.dataEvery", Role::Editor),
    ("frame.dataAll", Role::Editor),
    ("chief.postsRead", Role::Editor),
    ("chief.postsReview", Role::Editor),
    ("chief.postResults", Role::Editor),
    ("chief.lessonDecide", Role::Editor),
    ("chief.playbookOrder", Role::Editor),
    ("chief.suggestionDone", Role::Editor),
    ("chief.suggestionHide", Role::Editor),
    ("chief.suggestionUndo", Role::Editor),
    ("chief.suggestionSpend", Role::Editor),
    ("chief.suggestionsMute", Role::Editor),
    ("chief.suggestionsQuiet", Role::Editor),
    ("chief.suggestionsBrief", Role::Editor),
    ("chief.suggestionsKeep", Role::Editor),
    ("chief.suggestionsRun", Role::Editor),
    ("chief.inboxSeen", Role::Viewer),
    ("chief.suggestionAnswer", Role::Editor),
    ("chief.watcherSet", Role::Editor),
    ("chief.watcherPreview", Role::Viewer),
    ("chief.steer", Role::Editor),
    ("chief.suggestionPrefsSet", Role::Editor),
    ("chief.pauseToday", Role::Editor),
    // Tools a company adds itself (added_tools.rs): keys are an owner's; a change in chat needs an editor's yes.
    ("tools.added", Role::Viewer),
    ("tools.test", Role::Owner),
    ("tools.add", Role::Owner),
    ("tools.remove", Role::Owner),
    ("tools.setAgents", Role::Editor),
    ("tools.setKind", Role::Owner),
    ("tools.runCall", Role::Editor),
    ("tools.declineCall", Role::Editor),
    ("tools.run", Role::Editor),
    ("tools.directory", Role::Viewer),
    ("tools.connectApp", Role::Owner),
    ("tools.clarity", Role::Owner),
    // External actions (effects.rs): an uncertain send is resolved by a person; standing rules are switched by an owner.
    ("effects.resolve", Role::Editor),
    ("effects.restored", Role::Editor),
    ("effects.holdAgain", Role::Editor),
    ("effects.open", Role::Viewer),
    ("effects.rules", Role::Viewer),
    ("effects.setRule", Role::Owner),
    ("effects.allowCrm", Role::Editor),
    ("effects.lateTrigger", Role::Editor),
    ("effects.moreVisitors", Role::Editor),
    ("effects.runApi", Role::Editor),
    ("effects.sendWaiting", Role::Editor),
    ("effects.resumeCampaign", Role::Editor),
    ("effects.adsOn", Role::Editor),
    ("effects.adRules", Role::Owner),
    // A chat turn's Approve card, and the work it can start (chat_tools.rs): the card's action still checks its own role.
    ("chief.runCall", Role::Editor),
    ("chief.declineCall", Role::Editor),
    ("chief.runAsWritten", Role::Editor),
    // A card nobody answered in 30 days, back for a yes (recheck.rs).
    ("chief.prepareAgain", Role::Editor),
    ("chief.addAccounts", Role::Editor),
    ("chief.brandCheck", Role::Editor),
    // Searches blocked in Google Ads, and put back (loops.rs): after a yes in chat.
    ("ads.blockSearches", Role::Editor),
    ("ads.unblockSearches", Role::Editor),
    // Creatives makes pictures and videos from a chat's Approve card (creatives_make.rs).
    ("creatives.make", Role::Editor),
    // The Chief runs a goal (goal.rs): the plan card's Approve.
    ("chief.startPlan", Role::Editor),
    ("chief.planGoalSet", Role::Editor),
    ("chief.goalNumber", Role::Editor),
    // The yes to a higher monthly limit for a running plan.
    ("chief.raisePlanLimit", Role::Editor),
    // A plan's "spend up to $X a month without asking" switch (auto_spend.rs): the yes it gives is an editor's.
    ("chief.planAutoSpend", Role::Editor),
    // A skipped repeating run's choice (goal_skip.rs).
    ("chief.skipChoice", Role::Editor),
    // The Chief's first message in a new company's first chat, and a second company from the company menu
    // (first_run.rs): adding one makes the person its owner, whatever their role here.
    ("frame.addCompany", Role::Viewer),
];

/// Actions only a person may run: each one says yes to, or carries out, a change in the company's other
/// tools (a send, a post, a publish, a resolved "check this first", a standing rule). An AI acting over MCP
/// (`/api/b/mcp`'s do_action) is refused them and told to ask the person; the chat's own tools ask through Approve cards.
pub const PERSON_ONLY: &[&str] = &[
    "frame.decideWork",
    "frame.approveInChat",
    "chief.approvePlan",
    "chief.startPlan",
    "chief.runCall",
    "tools.runCall",
    "tools.run",
    "tools.setKind",
    "outbound.approveDrafts",
    "outbound.approveCampaignPlan",
    "outbound.send",
    "linkedin.approvePost",
    "linkedin.publishDue",
    "newsletter.send",
    "ads.blockSearches",
    "ads.unblockSearches",
    "creatives.approve",
    "chief.sendTestHook",
    "chief.suggestionSpend",
    "chief.skipChoice",
    // Switching an account on is the yes to what its daily reads cost.
    "chief.postAccountAdd",
    "chief.postAccountSet",
    "chief.postsRead",
];
/// Is this an action only a person may run? Every `effects.*` action is one too.
pub fn person_only(name: &str) -> bool {
    name.starts_with("effects.") || PERSON_ONLY.contains(&name)
}

/// Sends, posts, publishes or buys (or queues what does). Anything missed here is still refused where it is claimed or
/// charged.
fn goes_out(name: &str) -> bool {
    PERSON_ONLY.contains(&name)
        || matches!(
            name,
            "frame.runSchedule"
                | "creatives.make"
                | "outbound.enrich"
                | "outbound.findLeads"
                | "abm.findBuyingGroup"
                | "search.run"
                | "chief.runAsWritten"
                | "chief.suggestionsRun"
                | "effects.sendWaiting"
                | "effects.resumeCampaign"
                | "effects.runApi"
                | "effects.lateTrigger"
        )
}

/// The least role an action needs; None when it isn't wired.
pub fn need(name: &str) -> Option<Role> {
    NEEDS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, r)| *r)
        .or_else(|| gtm_areas::b::areas::is_tool(name).then_some(Role::Editor))
}
/// Every wired action with the role it needs (for /api/b/mcp's list_endpoints).
pub fn all() -> &'static [(&'static str, Role)] {
    NEEDS
}

pub type Fut<'a> = Pin<Box<dyn Future<Output = AR> + Send + 'a>>;

/// Run one action (its role already checked).
pub fn run<'a>(cx: &'a Cx<'a>, name: &'a str, b: &'a Value) -> Fut<'a> {
    Box::pin(async move {
        // After a restore, until what may have gone out is held: refused before anything is written down.
        if gtm_db::paused::on() && goes_out(name) {
            return Err(bad(gtm_db::paused::SAYS));
        }
        match name {
            "frame.decideWork" => work::decide_work(cx, b).await,
            "effects.resolve" => effects::resolve(cx, b).await,
            "effects.restored" => effects::restored(cx, b).await,
            "effects.holdAgain" => effects::hold_again(cx, b).await,
            "effects.open" => effects::open(cx, b).await,
            "effects.rules" => effects::rules(cx, b).await,
            "effects.setRule" => effects::set_rule(cx, b).await,
            "effects.allowCrm" => effects::allow_crm(cx, b).await,
            "effects.lateTrigger" => effects::late_trigger(cx, b).await,
            "effects.moreVisitors" => effects::more_visitors(cx, b).await,
            "effects.runApi" => effects::run_api(cx, b).await,
            "effects.sendWaiting" => effects::send_waiting(cx, b).await,
            "effects.resumeCampaign" => effects::resume_campaign(cx, b).await,
            "effects.adsOn" => effects::ads_on(cx, b).await,
            "effects.adRules" => effects::ad_rules(cx, b).await,
            "chief.delegate" => delegate::chief_delegate(cx, b).await,
            "frame.peekSite" => welcome::peek_site(b).await,
            "frame.saveMe" => welcome::save_me(cx, b).await,
            n if profile::NAMES.contains(&n) => profile::run(cx, name, b).await,
            "frame.saveCompany"
            | "frame.saveCompetitors"
            | "frame.saveConnection"
            | "frame.removeConnection"
            | "frame.saveKey"
            | "frame.saveAdApp"
            | "frame.removeKey"
            | "frame.saveSetup"
            | "frame.saveBoard"
            | "frame.addCustomAgent"
            | "frame.updateCustomAgent"
            | "frame.removeCustomAgent" => setup::run(cx, name, b).await,
            "frame.invite"
            | "frame.setRole"
            | "frame.removeMember"
            | "frame.switchCompany"
            | "search.readCompetitors"
            | "frame.updateSchedule"
            | "frame.scheduleBudget"
            | "frame.skipSchedule"
            | "frame.runSchedule"
            | "frame.saveSchedule" => team::run(cx, name, b).await,
            "chief.setPlaybookTrigger"
            | "chief.testPlaybookTrigger"
            | "chief.checkPlaybookPage"
            | "chief.sendTestHook"
            | "chief.newHookAddress"
            | "chief.removePlaybookTrigger"
            | "chief.saveAgentTrigger"
            | "chief.setTriggerOn" => triggers::run(cx, name, b).await,
            n if suggest::NAMES.contains(&n) => suggest::run(cx, name, b).await,
            n if added_tools::NAMES.contains(&n) => added_tools::run(cx, name, b).await,
            n if chat_tools::NAMES.contains(&n) => chat_tools::run(cx, name, b).await,
            n if goal::NAMES.contains(&n) => goal::run(cx, name, b).await,
            n if auto_spend::NAMES.contains(&n) => auto_spend::run(cx, name, b).await,
            n if recheck::NAMES.contains(&n) => recheck::run(cx, name, b).await,
            n if posts::NAMES.contains(&n) => posts::run(cx, name, b).await,
            n if data::NAMES.contains(&n) => data::run(cx, n, b).await,
            n if loops::NAMES.contains(&n) => loops::run(cx, name, b).await,
            n if goal_skip::NAMES.contains(&n) => goal_skip::run(cx, name, b).await,
            n if first_run::NAMES.contains(&n) => first_run::run(cx, name, b).await,
            n if runs::NAMES.contains(&n) => runs::run(cx, name, b).await,
            n if playbooks::NAMES.contains(&n) => playbooks::run(cx, name, b).await,
            "abm.buildAccounts"
            | "abm.importHubspot"
            | "abm.uploadAccounts"
            | "abm.findBuyingGroup"
            | "creatives.approve"
            | "table.save"
            | "frame.connectTool" => abm::run(cx, name, b).await,
            n if outbound::NAMES.contains(&n) => outbound::run(cx, name, b).await,
            "search.act" => search_act::act(cx, b).await,
            n if n.starts_with("search.") => search::run(cx, name, b).await,
            n if gtm_areas::b::areas::is_tool(n) => areas::run(cx, n, b).await,
            _ => chat::run(cx, name, b).await,
        }
    })
}

/// Run an action for a Work card or a chat approval: the person's role must allow it (as for a click).
pub async fn run_as_click(cx: &Cx<'_>, name: &str, body: &Value, what: &str) -> AR {
    let Some(need) = need(name) else {
        return Err(bad(if what == "work" {
            format!("{name} isn't wired yet")
        } else {
            format!("{name} can't be done in this version yet.")
        }));
    };
    if cx.s.role < need {
        return Err(bad(if need == Role::Owner {
            "Only an owner can approve this"
        } else if what == "work" {
            "You can look but not change things here"
        } else {
            "You can look but not approve this"
        }));
    }
    // The app runs it with `new Request("http://local/…")`: no cookie, and links on http://local.
    let mut h = HeaderMap::new();
    h.insert(
        axum::http::header::HOST,
        axum::http::HeaderValue::from_static("local"),
    );
    let inner = Cx {
        api: cx.api,
        s: cx.s,
        h: &h,
    };
    run(&inner, name, body).await
}

// ---- what a refusal may say (the app's publicMessage) --------------------------------------------------------------

static NOT_FOR_CUSTOMERS: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::RegexBuilder::new(include_str!("not_for_customers.txt").trim_end())
        .case_insensitive(true)
        .build()
        .expect("not-for-customers pattern")
});
pub const FAILED: &str = "That didn't work · try again";
/// The supplier names in the pattern above (its first group): they come out of a reason, the reason stays.
static SUPPLIERS: LazyLock<regex::Regex> = LazyLock::new(|| {
    let all = include_str!("not_for_customers.txt").trim_end();
    let names = all.split_once(r")\b|").map_or(all, |(a, _)| a);
    regex::RegexBuilder::new(&format!(r"{names})\b"))
        .case_insensitive(true)
        .build()
        .expect("supplier names")
});
pub fn public_message(m: &str) -> String {
    let m = &*SUPPLIERS.replace_all(m, "the provider");
    if !m.is_empty() && len16(m) <= 240 && !NOT_FOR_CUSTOMERS.is_match(m) {
        m.to_owned()
    } else {
        eprintln!("[api/a] {m}");
        FAILED.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refusals_keep_our_words_only() {
        assert_eq!(public_message("Name the agent"), "Name the agent");
        assert_eq!(
            public_message("duplicate key value violates unique constraint"),
            FAILED
        );
        assert_eq!(
            public_message("Couldn't read it: DataForSEO is out of credit"),
            "Couldn't read it: the provider is out of credit"
        );
        assert_eq!(public_message("Composio: HTTP 500 from it"), FAILED);
        assert_eq!(public_message(""), FAILED);
    }
    #[test]
    fn every_listed_action_is_routed() {
        // Each name lands in a module that knows it (the module's own fallthrough would answer a 500).
        for (n, _) in NEEDS {
            assert!(need(n).is_some());
        }
    }
}
