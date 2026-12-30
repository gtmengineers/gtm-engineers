//! GET /api/v/<id>: which handler answers each view (the app's `pipeline/views/index.ts`). Ids not here answer 404
//! "Not wired yet" until they're ported (the app's own unwired ids answer that too).
use super::{CompanySession, R, ViewQuery, same};
use serde_json::Value;
use sqlx::PgPool;

/// The views ported so far (others answer 404 "Not wired yet" before sign-in is checked, as the app does for ids it
/// doesn't serve).
pub const WIRED: &[&str] = &[
    "frame.session",
    "frame.company",
    "frame.siteRead",
    "frame.competitors",
    "frame.connections",
    "frame.data",
    "frame.dataRows",
    "frame.keys",
    "frame.team",
    "frame.board",
    "frame.customAgents",
    "frame.recipe",
    "frame.setup",
    "frame.library",
    "frame.work",
    "frame.find",
    "frame.agents",
    "frame.teamChats",
    "frame.chatHistory",
    "frame.schedules",
    "frame.scheduledJobs",
    "frame.activity",
    "chief.brief",
    "chief.dashboard",
    "chief.weekly",
    "chief.asks",
    "chief.chat",
    "chief.chats",
    "chief.memory",
    "chief.drafts",
    "chief.plans",
    "chief.playbooks",
    "chief.playbookList",
    "chief.posts",
    "chief.finder",
    "search.competitors",
    "search.rankings",
    "search.rankingsDetail",
    "search.ai",
    "search.pages",
    "search.plan",
    "search.profile",
    "search.workspace",
    "chief.triggers",
    "chief.suggestions",
    "chief.suggestionPrefs",
    "chief.inbox",
    "chief.watchers",
    "chief.activity",
    "chief.suggestStats",
];
pub fn wired(id: &str) -> bool {
    WIRED.contains(&id) || super::areas::serves_view(id)
}

/// What the views need from the server.
pub struct Ctx<'a> {
    pub db: &'a PgPool,
    pub comp: &'a crate::competitors::Comp,
}

/// Every view as it is stored: forgetting changes what the AI knows, never the company's own screens.
pub async fn view(cx: &Ctx<'_>, s: &CompanySession, id: &str, q: &ViewQuery) -> Option<R<Value>> {
    if id == "frame.session" {
        return Some(super::frame_session::view(cx.db, s).await.map(|r| {
            let v = r["version"].as_i64().unwrap_or(0);
            if q.since == Some(v) { same(v) } else { r }
        }));
    }
    let (db, co) = (cx.db, s.company_id.as_str());
    if super::areas::serves_view(id) {
        return Some(super::areas::view(db, s, id, q).await);
    }
    let r = match id {
        "frame.siteRead" => super::site_first::view(db, co, q.param("id").unwrap_or("")).await,
        "frame.work" => super::chief::work(db, co, q).await,
        "frame.find" => super::find::view(db, s, q).await,
        "frame.agents" => super::chief::agents(db, co, q).await,
        "frame.teamChats" => super::chief::team_chats(db, s, q).await,
        "frame.chatHistory" => super::chief::chat_history(db, co, q).await,
        "chief.brief" => super::chief::brief(db, s, q).await,
        "chief.dashboard" => super::dashboard::view(db, co, q).await,
        "chief.weekly" => super::chief::weekly(db, s, q).await,
        "chief.asks" => super::chief::asks(db, s, q).await,
        "chief.chat" => {
            super::chat_store::view_chat(
                db,
                &s.company_id,
                &s.user.id,
                q.param("chatId").unwrap_or(""),
                q.param("before").and_then(|b| b.parse().ok()),
            )
            .await
        }
        "chief.chats" => {
            super::chat_store::view_chats(
                db,
                &s.company_id,
                &s.user.id,
                q.param("agent").unwrap_or("chief"),
                q.param("q").unwrap_or(""),
                q.param("archived") == Some("true"),
                q.param("before").filter(|b| !b.is_empty()),
            )
            .await
        }
        "chief.memory" => super::memory::view(db, co, &s.user.id).await,
        "chief.drafts" => super::chief::drafts(db, co, q.param("id")).await,
        "chief.plans" => super::goal_plans::plans_view(db, co, q).await,
        "chief.playbooks" => super::playbook_data::playbooks_view(db, co, q).await,
        "chief.playbookList" => super::playbook_list::view(db, co, q).await,
        "chief.posts" => super::posts::view(db, co, q).await,
        "frame.data" => super::data_page::view(db, co, q).await,
        "frame.dataRows" => super::data_page::rows_view(db, co, q).await,
        "chief.finder" => super::playbook_data::finder_view(db, co, q).await,
        "frame.schedules" => super::schedules::schedules(db, co, q).await,
        "frame.scheduledJobs" => super::schedules::scheduled_jobs(db, co, q).await,
        "frame.activity" => super::schedules::activity(db, co, &s.user.id, q).await,
        x if super::search::VIEWS.contains(&x) => super::search::view(db, s, id, q).await,
        "chief.triggers" => super::triggers::view(db, co, q).await,
        "chief.suggestions" => super::suggest::view(db, co, q).await,
        "chief.suggestionPrefs" => super::suggest_prefs::view(db, co, q).await,
        "chief.inbox" => super::suggest_deliver::view(db, co, q).await,
        "chief.watchers" => super::suggest_learn::watchers_view(db, co, q).await,
        "chief.activity" => super::suggest_learn::activity_view(db, co, q).await,
        "chief.suggestStats" => super::suggest_learn::stats_view(db, co, q).await,
        _ => return super::frame_company::view(cx.db, cx.comp, id, co, q).await,
    };
    Some(r)
}
