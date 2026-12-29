//! Rust handlers for `/api/*`. A route is served here only when `contracts/routes.csv` says `rust`; everything else
//! still goes through the gateway to Node. One sign-in check for all (`Api::member`).

pub mod abm;
pub mod abm_flow;
pub mod abm_linkedin;
pub mod abm_lp;
pub mod abm_plays;
pub mod abm_tag;
pub mod access;
pub mod account;
pub mod actions;
pub mod ads;
pub mod ads_google;
pub mod ads_keys;
pub mod ads_new;
pub mod agent;
pub mod ai_conn;
pub mod always_on;
pub mod b_mcp;
pub mod budgets;
pub mod chat_attach;
pub mod competitors;
pub mod connections;
pub mod connections_pages;
pub mod data;
pub mod data_areas;
pub mod data_source;
pub mod data_sources;
pub(crate) mod desktop_signin;
pub mod icon;
pub mod infographics;
pub mod install;
pub mod lp_pictures;
pub mod mcp;
pub mod mcp_tools;
pub mod meta;
pub mod misc;
pub mod newsletter_live;
pub mod oauth;
pub mod origin;
pub mod outbound;
pub mod outbound_ops;
pub mod outbound_plan;
pub mod outbound_send;
pub mod outbound_tables;
pub mod own_signin;
pub mod pr;
pub mod price;
pub mod public;
pub mod results;
pub mod routes_more;
pub mod routes_small;
pub mod running;
pub mod schedules;
pub mod search;
pub mod search_publish;
pub mod search_routes;
pub mod settings;
pub mod signin;
pub mod site;
pub mod skills;
mod slack;
pub mod social;
pub mod state;
pub mod swipe;
pub mod usage;
pub mod v1;
pub mod video;
pub mod wh;

use axum::{
    Router,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use gtm_auth::member::{Auth, Member};
use std::sync::Arc;

#[derive(Clone)]
pub struct Api {
    pub db: gtm_db::PgPool,
    pub auth: Arc<Auth>,
    /// Our own address (`APP_URL`), for sign-in returns and redirects.
    pub app_url: String,
    /// Supabase Auth for the sign-in routes (None when sign-in is off).
    pub gotrue: Option<gtm_auth::gotrue::GoTrue>,
    /// Connect / disconnect turns warehouse syncs on or off at once.
    pub wh_link: gtm_areas::wh::link::Link,
    /// Composio's address (`COMPOSIO_BASE_URL`).
    pub composio_base: String,
    /// The data service (treg) for checking a pasted data key (`TREG_BASE_URL`).
    pub data_base: String,
    /// Meta on the company's own key (Graph address, sealing key, file storage), read from the environment once.
    pub meta: gtm_areas::meta::publish::Meta,
    /// Creatives' ad engine (file storage, the picture model, the company's AI).
    pub ads: gtm_areas::ads::engine::Ads,
    /// Competitors and the website read (outside calls, credits, file storage).
    pub comp: gtm_areas::competitors::Comp,
    /// Social: the trending feed, talking points, comment picks, LinkedIn posting, and the writer.
    pub social: gtm_areas::social::Social,
    /// Infographics: the image model, the checks, file storage.
    pub ig: gtm_areas::infographics::Ig,
    /// Google Ads (connection, keyword plans, pushes) and Make an ad's own keys and jobs.
    pub gads: gtm_areas::gads::Gads,
    /// PR & Media: the data gateway, the company's AI, the press-desk mail service, the clock.
    pub pr: gtm_areas::pr::Pr,
    /// Search & AI answers (paid data, the company's AI, Search Console and Bing on its own connections).
    pub search: gtm_areas::search::Search,
    /// ABM's LinkedIn Ads connection (LINKEDIN_REST_URL / LINKEDIN_OAUTH_URL point it at a fake in tests).
    pub abm_li: gtm_areas::abm_linkedin::Li,
    /// ABM mail and gifts on the customer's own Lob / PostGrid / Thanks.io / Goody / Snappy.
    pub abm_mail: gtm_areas::abm_flow::mail::Mail,
    /// ABM landing pages and 1:1 ads (database, storage, the company's AI, hosted pages).
    pub lp: gtm_areas::abm_lp::Lp,
    /// ABM's website tag and personalized pages (the data gateway, the company's AI, the tag secret, our address).
    pub abm_tag: gtm_areas::abm::tag::TagIo,
    /// ABM plays, programs, assets, visitor-ID products and signal plays (the company's AI, Slack, the gateway).
    pub abm: gtm_areas::abm::ctx::Ctx,
}

impl Api {
    /// Sign-in on when the Supabase URL and anon key are set (Node: `authOn`), else the one local owner.
    pub fn from_env(db: gtm_db::PgPool) -> Self {
        // Every paid provider request is held and settled in this database's ledger (spend guard).
        gtm_engine::spend::install(&db);
        let wh_link = gtm_areas::wh::link::Link { db: db.clone() };
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let auth = if get("AUTH_MODE").as_deref() == Some("local") {
            Auth::Own
        } else {
            match (
                get("NEXT_PUBLIC_SUPABASE_URL"),
                get("NEXT_PUBLIC_SUPABASE_ANON_KEY"),
            ) {
                (Some(url), Some(anon)) => {
                    Auth::Supabase(Box::new(gtm_auth::session::Supabase::new(&url, &anon)))
                }
                _ => Auth::Local {
                    workspace_id: get("WORKSPACE_ID"),
                },
            }
        };
        let app_url = get("APP_URL")
            .unwrap_or_else(|| "http://localhost:3300".into())
            .trim_end_matches('/')
            .to_owned();
        let meta = gtm_areas::meta::publish::Meta::from_env(db.clone());
        let ads = gtm_areas::ads::engine::Ads::from_env(db.clone());
        let comp = gtm_areas::competitors::Comp::from_env(db.clone());
        let social = gtm_areas::social::Social::from_env(db.clone());
        let ig = gtm_areas::infographics::Ig::from_env(db.clone());
        let mut gads = gtm_areas::gads::Gads::from_env(db.clone());
        // Picking or dropping Google Ads accounts turns its warehouse sync on or off (Node wh/link syncWarehouse).
        gads.conn.after = Arc::new(gtm_areas::wh::link::Link { db: db.clone() });
        let pr = gtm_areas::pr::Pr::from_env(db.clone());
        let search = gtm_areas::search::Search::from_env(db.clone());
        let abm_li = gtm_areas::abm_linkedin::Li::from_env(db.clone());
        let abm_mail = gtm_areas::abm_flow::mail::Mail::from_env(db.clone());
        let lp = gtm_areas::abm_lp::Lp::from_env(db.clone());
        // The ads' pages are built on the landing-page builder (Node pipeline/ads/push.ts pages).
        gads.pages = Arc::new(gtm_areas::gads::lp_pages::LpPages(lp.clone()));
        let abm_tag = gtm_areas::abm::tag::TagIo::from_env(db.clone());
        let abm = gtm_areas::abm::ctx::Ctx::from_env(db.clone());
        Api {
            db,
            auth: Arc::new(auth),
            app_url,
            gotrue: gtm_auth::gotrue::GoTrue::from_env(),
            wh_link,
            composio_base: gtm_connections::composio::Client::base_from_env(),
            data_base: std::env::var("TREG_BASE_URL")
                .ok()
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "https://treg.to".into()),
            meta,
            ads,
            comp,
            social,
            ig,
            gads,
            pr,
            search,
            abm_li,
            abm_mail,
            lp,
            abm_tag,
            abm,
        }
    }

    /// The signed-in member, or Node's 401/403 `{"error": …}`.
    pub async fn member(&self, headers: &HeaderMap) -> Result<Member, Response> {
        let cookie = headers
            .get("cookie")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let m = self
            .auth
            .member(&self.db, cookie, None)
            .await
            .map_err(|e| {
                let status = StatusCode::from_u16(e.status).unwrap_or(StatusCode::UNAUTHORIZED);
                (status, [("content-type", "application/json")], e.body()).into_response()
            })?;
        // Paid AI calls this request makes are this company's (spend guard).
        gtm_providers::spend::note_company(&m.company_id);
        // And this person's: whose budget pays.
        gtm_providers::spend::note_person(&m.user.id);
        Ok(m)
    }
}

/// `{"error": msg}` with a status, as Node's `NextResponse.json`.
pub fn error(status: StatusCode, msg: &str) -> Response {
    (status, axum::Json(serde_json::json!({ "error": msg }))).into_response()
}

/// Paths `contracts/routes.csv` gives to Rust.
pub fn rust_paths() -> Vec<&'static str> {
    include_str!("../../../../contracts/routes.csv")
        .lines()
        .skip(1)
        .filter_map(|l| {
            let f: Vec<&str> = l.split(',').collect();
            (f.get(7) == Some(&"rust")).then(|| f[0])
        })
        .collect()
}

/// The handlers whose route is switched to Rust. Tests mount them all with `every = true`.
pub fn routes(api: Api, every: bool) -> Router {
    let on = rust_paths();
    let mut r = Router::new();
    for (csv, path, handler) in [
        (
            "/api/tools",
            "/api/tools",
            axum::routing::get(misc::tools_get).post(misc::tools_post),
        ),
        (
            "/api/todo",
            "/api/todo",
            axum::routing::get(misc::todo_get).post(misc::todo_post),
        ),
        (
            "/api/alerts",
            "/api/alerts",
            axum::routing::get(misc::alerts),
        ),
        (
            "/api/ask/[agent]",
            "/api/ask/{agent}",
            axum::routing::get(misc::ask_get).post(misc::ask_post),
        ),
        (
            "/api/content/image",
            "/api/content/image",
            axum::routing::post(misc::image)
                .layer(axum::extract::DefaultBodyLimit::max(12 * 1024 * 1024)),
        ),
        (
            "/api/imports/x/start",
            "/api/imports/x/start",
            axum::routing::get(misc::x_start),
        ),
        (
            "/api/imports/x/callback",
            "/api/imports/x/callback",
            axum::routing::get(misc::x_callback),
        ),
        (
            "/api/imports/x/status",
            "/api/imports/x/status",
            axum::routing::get(misc::x_status),
        ),
        (
            "/api/imports/x/sync",
            "/api/imports/x/sync",
            axum::routing::post(misc::x_sync)
                .patch(misc::x_patch)
                .delete(misc::x_delete),
        ),
        (
            "/api/oauth/meta/[kind]",
            "/api/oauth/meta/{kind}",
            axum::routing::get(misc::discovery),
        ),
    ] {
        if every || on.contains(&csv) {
            r = r.route(path, handler);
        }
    }

    if every || on.contains(&"/api/state") {
        r = r.route("/api/state", axum::routing::get(state::get).put(state::put));
    }
    // The Outbound AI panel: switched with plays (5.3), whose panels and play requests go through it too.
    if every || on.contains(&"/api/outbound/agent/[threadId]") {
        r = r.route(
            "/api/outbound/agent/{thread}",
            axum::routing::get(agent::get).post(agent::post),
        );
    }
    // Remote MCP: switched with the tools (routes.csv), since a half-ported tool list would confuse an AI.
    if every || on.contains(&"/api/mcp") {
        r = r.route("/api/mcp", axum::routing::any(mcp::handle));
    }
    if every || on.contains(&"/api/meta") {
        r = r.route("/api/meta", axum::routing::get(meta::get).post(meta::post));
    }
    if every || on.contains(&"/api/ads/engine") {
        r = r.route(
            "/api/ads/engine",
            axum::routing::get(ads::get).post(ads::post),
        );
    }
    if every || on.contains(&"/api/ads/file") {
        r = r.route("/api/ads/file", axum::routing::get(ads::file));
    }
    if every || on.contains(&"/api/usage") {
        r = r.route("/api/usage", axum::routing::get(usage::month));
        r = r.route("/api/credits/me", axum::routing::get(usage::me));
    }
    if every || on.contains(&"/api/usage/daily") {
        r = r.route("/api/usage/daily", axum::routing::get(usage::daily));
    }
    if every || on.contains(&"/api/usage/history") {
        r = r.route("/api/usage/history", axum::routing::get(usage::history));
        // The app moved it here (Settings › Plan & usage, wallet.tsx); same answer.
        r = r.route("/api/credits/history", axum::routing::get(usage::history));
    }
    if every || on.contains(&"/api/access/companies") {
        r = r.route(
            "/api/access/companies",
            axum::routing::get(access::companies_get).post(access::companies_post),
        );
    }
    if every || on.contains(&"/api/access/members") {
        r = r.route(
            "/api/access/members",
            axum::routing::get(access::get).post(access::post),
        );
    }
    if every || on.contains(&"/api/skills") {
        r = r.route(
            "/api/skills",
            axum::routing::get(skills::get).post(skills::post),
        );
    }
    if every || on.contains(&"/api/plays/requests") {
        r = r.route(
            "/api/plays/requests",
            axum::routing::get(skills::requests_get).post(skills::requests_post),
        );
    }
    if every || on.contains(&"/api/plays/who") {
        r = r.route(
            "/api/plays/who",
            axum::routing::get(outbound_ops::plays_who_get).post(outbound_ops::plays_who_post),
        );
    }
    if every || on.contains(&"/api/v1/tables") {
        r = r.route("/api/v1/tables", axum::routing::get(v1::tables));
    }
    if every || on.contains(&"/api/v1/tables/[id]/rows") {
        r = r.route(
            "/api/v1/tables/{id}/rows",
            axum::routing::get(v1::rows_get).post(v1::rows_post),
        );
    }
    if every || on.contains(&"/api/v1/tables/[id]/run") {
        r = r.route("/api/v1/tables/{id}/run", axum::routing::post(v1::run));
    }
    if every || on.contains(&"/api/oauth/register") {
        r = r.route(
            "/api/oauth/register",
            axum::routing::post(oauth::register).options(oauth::register_options),
        );
    }
    if every || on.contains(&"/api/oauth/token") {
        r = r.route(
            "/api/oauth/token",
            axum::routing::post(oauth::token).options(oauth::token_options),
        );
    }
    if every || on.contains(&"/api/oauth/authorize") {
        r = r.route(
            "/api/oauth/authorize",
            axum::routing::post(oauth::authorize),
        );
    }
    if every || on.contains(&"/api/auth/email") {
        use axum::routing::{get, post};
        r = r
            .route("/api/auth/email", post(own_signin::email))
            .route(
                "/api/auth/link",
                get(own_signin::link_get).post(own_signin::link_post),
            )
            .route(
                "/api/auth/companies",
                get(own_signin::companies_get).post(own_signin::companies_post),
            )
            .route("/api/auth/options", get(own_signin::options))
            .route("/api/auth/signout", post(own_signin::signout))
            .route("/api/auth/pair", post(own_signin::pair))
            .route("/api/desktop/token", post(own_signin::desktop_token))
            .route("/api/desktop/handoff", post(own_signin::desktop_handoff))
            .route("/api/b/phone-link", post(own_signin::phone_link))
            .route("/api/slack", get(slack::view).post(slack::act))
            .route("/api/slack/oauth", get(slack::oauth))
            .route("/api/slack/events", post(slack::events))
            .route("/api/slack/interact", post(slack::interact))
            .route(
                "/api/chat/attach",
                post(chat_attach::attach).layer(axum::extract::DefaultBodyLimit::max(
                    chat_attach::MAX_BYTES + 1024,
                )),
            )
            .route("/api/chat/attach/{id}", get(chat_attach::show))
            .route("/api/video", get(video::list).post(video::create))
            .route(
                "/api/video/keys",
                get(video::keys_get)
                    .post(video::keys_post)
                    .delete(video::keys_delete),
            )
            .route("/api/video/{id}", get(video::one).post(video::act))
            .route(
                "/api/video/{id}/upload",
                post(video::upload).layer(axum::extract::DefaultBodyLimit::max(
                    gtm_areas::video::PART_BYTES as usize + 1024,
                )),
            )
            .route("/api/video/{id}/file", get(video::file))
            .route(
                "/api/ads/presenter",
                get(video::presenter_get)
                    .post(video::presenter_post)
                    .layer(axum::extract::DefaultBodyLimit::max(13_000_000)),
            )
            .route("/api/account/password", post(account::password));
    }
    if every || on.contains(&"/api/v") {
        use axum::routing::{get, post};
        r = r
            .route("/api/v/{id}", get(data::view))
            .route("/api/l/{id}", get(data::list))
            .route("/api/t/{kind}/{id}", get(data::thing))
            .route("/api/a/{name}", post(data::action))
            .route("/api/hooks/{token}", post(actions::triggers::hook))
            .route("/api/live", get(data::live));
        if matches!(*api.auth, Auth::Own) {
            r = r.route("/api/access/me", get(data::access_me));
        }
    }
    if every || on.contains(&"/api/price") {
        r = r.route("/api/price/{token}", axum::routing::post(price::answer));
    }
    if every || on.contains(&"/api/account") {
        r = r.route(
            "/api/account",
            axum::routing::get(account::account_get).post(account::account_post),
        );
    }
    if every || on.contains(&"/api/org") {
        r = r.route(
            "/api/org",
            axum::routing::get(account::org_get).post(account::org_post),
        );
    }
    if every || on.contains(&"/api/agent-access") {
        r = r.route(
            "/api/agent-access",
            axum::routing::get(account::agent_access_get).post(account::agent_access_post),
        );
    }
    if every || on.contains(&"/api/running") {
        r = r.route(
            "/api/running",
            axum::routing::get(running::get).post(running::post),
        );
    }
    if every || on.contains(&"/api/budgets") {
        r = r.route(
            "/api/budgets",
            axum::routing::get(budgets::get).post(budgets::post),
        );
    }
    // Routes the chat-first app added (the changed routes).
    {
        use axum::routing::{get, post};
        use routes_more as rm;
        for (csv, path, handler) in [
            ("/api/public-url", "/api/public-url", get(rm::public_url)),
            (
                "/api/abm/demo",
                "/api/abm/demo",
                get(rm::abm_demo_get).post(rm::abm_demo_post),
            ),
            (
                "/api/modules/request",
                "/api/modules/request",
                post(rm::modules_request),
            ),
            (
                "/api/access/code",
                "/api/access/code",
                post(rm::access_code),
            ),
            (
                "/api/access/request",
                "/api/access/request",
                post(rm::access_request).options(rm::access_request_options),
            ),
            (
                "/api/access/session",
                "/api/access/session",
                post(rm::access_session),
            ),
            (
                "/api/install",
                "/api/install",
                get(install::get).post(install::post),
            ),
            (
                "/api/b/always-on",
                "/api/b/always-on",
                get(always_on::get).post(always_on::post),
            ),
            ("/health", "/health", get(routes_small::health)),
            (
                "/api/v1/openapi.json",
                "/api/v1/openapi.json",
                get(routes_small::openapi),
            ),
            (
                "/api/extension/me",
                "/api/extension/me",
                get(routes_small::extension_me),
            ),
            (
                "/api/b/connections/return",
                "/api/b/connections/return",
                get(routes_small::connections_return),
            ),
            (
                "/api/abm/lp/pictures",
                "/api/abm/lp/pictures",
                get(lp_pictures::get)
                    .post(lp_pictures::post)
                    .delete(lp_pictures::delete),
            ),
            (
                "/api/newsletter",
                "/api/newsletter",
                get(newsletter_live::get).post(newsletter_live::post),
            ),
            (
                "/api/b/mcp",
                "/api/b/mcp",
                axum::routing::any(b_mcp::handle),
            ),
            (
                "/api/b/chat-mcp",
                "/api/b/chat-mcp",
                axum::routing::any(actions::chat_mcp::handle),
            ),
            (
                "/api/abm/mailbox/callback",
                "/api/abm/mailbox/callback",
                get(abm_flow::mailbox_callback),
            ),
        ] {
            if every || on.contains(&csv) {
                r = r.route(path, handler);
            }
        }
    }
    if every || on.contains(&"/api/ai") {
        r = r.route(
            "/api/ai",
            axum::routing::get(ai_conn::get).post(ai_conn::post),
        );
    }
    if every || on.contains(&"/api/schedules") {
        r = r.route(
            "/api/schedules",
            axum::routing::get(schedules::get).post(schedules::post),
        );
    }
    if every || on.contains(&"/api/activity") {
        r = r.route("/api/activity", axum::routing::get(schedules::activity));
    }
    if every || on.contains(&"/api/providers") {
        r = r.route(
            "/api/providers",
            axum::routing::get(settings::providers_get).post(settings::providers_post),
        );
    }
    if every || on.contains(&"/api/brand/logo") {
        r = r.route(
            "/api/brand/logo",
            axum::routing::get(settings::logo_get).post(settings::logo_post),
        );
    }
    if every || on.contains(&"/api/icon") {
        r = r.route("/api/icon", axum::routing::get(icon::get));
    }
    if every || on.contains(&"/api/brand/logo/public") {
        r = r.route(
            "/api/brand/logo/public",
            axum::routing::get(settings::logo_public),
        );
    }
    if every || on.contains(&"/api/results") {
        r = r.route("/api/results", axum::routing::get(results::get));
    }
    if every || on.contains(&"/api/wh/schedule") {
        r = r.route(
            "/api/wh/schedule",
            axum::routing::get(wh::get).post(wh::post),
        );
    }
    // Competitors and the website read (5.1).
    for (path, m) in [
        ("/api/competitors/one", axum::routing::get(competitors::one)),
        (
            "/api/competitors/research",
            axum::routing::get(competitors::research_get).post(competitors::research_post),
        ),
        (
            "/api/competitors/research/shot",
            axum::routing::get(competitors::shot),
        ),
        (
            "/api/competitors/structure",
            axum::routing::get(competitors::structure_get).post(competitors::structure_post),
        ),
        (
            "/api/competitors/track",
            axum::routing::get(competitors::track_get).post(competitors::track_post),
        ),
        (
            "/api/competitors/watch",
            axum::routing::get(competitors::watch_get).post(competitors::watch_post),
        ),
        (
            "/api/site/changes",
            axum::routing::get(site::changes_get).post(site::changes_post),
        ),
        (
            "/api/site/read",
            axum::routing::get(site::read_get).post(site::read_post),
        ),
        ("/api/site/reread", axum::routing::post(site::reread)),
        ("/api/site/style", axum::routing::get(site::style)),
    ] {
        if every || on.contains(&path) {
            r = r.route(path, m);
        }
    }
    // Social, Write, Swipe files, Infographics (stage 5.2).
    for (path, h) in [
        (
            "/api/social/comments",
            axum::routing::get(social::comments_get).post(social::comments_post),
        ),
        (
            "/api/social/trending",
            axum::routing::get(social::trending_get).post(social::trending_post),
        ),
        (
            "/api/social/unschedule",
            axum::routing::post(social::unschedule),
        ),
        (
            "/api/social/trending/points",
            axum::routing::get(social::points_get).post(social::points_post),
        ),
        (
            "/api/write",
            axum::routing::get(social::write_get).post(social::write_post),
        ),
        ("/api/swipe/file", axum::routing::get(swipe::file)),
        (
            "/api/swipe/inbox",
            axum::routing::get(swipe::inbox_get).post(swipe::inbox_post),
        ),
        ("/api/swipe/save", axum::routing::post(swipe::save)),
        (
            "/api/infographics/file",
            axum::routing::get(infographics::file),
        ),
        (
            "/api/infographics/illustrate",
            axum::routing::get(infographics::illustrate_get).post(infographics::illustrate_post),
        ),
        (
            "/api/infographics/make",
            axum::routing::get(infographics::make_get).post(infographics::make_post),
        ),
    ] {
        if every || on.contains(&path) {
            r = r.route(path, h);
        }
    }
    // Google Ads and the rest of Ads (stage 5.6).
    for (path, route) in [
        (
            "/api/connections/google-ads",
            axum::routing::get(ads_google::conn_get).post(ads_google::conn_post),
        ),
        (
            "/api/connections/google-ads/start",
            axum::routing::get(ads_google::start),
        ),
        (
            "/api/connections/google-ads/callback",
            axum::routing::get(ads_google::callback),
        ),
        (
            "/api/ads/overview",
            axum::routing::get(ads_google::overview),
        ),
        (
            "/api/ads/campaign",
            axum::routing::get(ads_google::campaign),
        ),
        (
            "/api/ads/keyword-plan",
            axum::routing::get(ads_google::plan_get).post(ads_google::plan_post),
        ),
        (
            "/api/ads/keyword-plan/export",
            axum::routing::get(ads_google::plan_export),
        ),
        (
            "/api/ads/keys",
            axum::routing::get(ads_keys::keys_get)
                .post(ads_keys::keys_post)
                .patch(ads_keys::keys_patch)
                .delete(ads_keys::keys_delete),
        ),
        (
            "/api/ads/make",
            axum::routing::get(ads_keys::make_get).post(ads_keys::make_post),
        ),
        ("/api/ads/library", axum::routing::get(ads_new::library)),
        ("/api/ads/meta", axum::routing::get(ads_new::meta)),
        (
            "/api/ads/brand",
            axum::routing::get(ads_new::brand_get).post(ads_new::brand_post),
        ),
        ("/api/ads/set", axum::routing::post(ads_new::set_post)),
    ] {
        if every || on.contains(&path) {
            r = r.route(path, route);
        }
    }
    // Outbound's core (5.4 part 1): settings, ICPs, offer, context, segments, Review, Results, Home, plays.
    {
        use axum::routing::{get, post};
        use outbound as o;
        let both = |p: &str| every || on.contains(&p);
        if both("/api/outbound/setup") {
            r = r.route("/api/outbound/setup", get(o::setup_get).post(o::setup_post));
        }
        if both("/api/outbound/icps") {
            r = r.route("/api/outbound/icps", get(o::icps_get).post(o::icps_post));
        }
        if both("/api/outbound/offer") {
            r = r.route("/api/outbound/offer", get(o::offer_get).post(o::offer_post));
        }
        if both("/api/outbound/contexts") {
            r = r.route(
                "/api/outbound/contexts",
                get(o::contexts_get).post(o::contexts_post),
            );
        }
        if both("/api/outbound/segments") {
            r = r.route("/api/outbound/segments", post(o::segments_post));
        }
        if both("/api/outbound/review") {
            r = r.route(
                "/api/outbound/review",
                get(o::review_get).post(o::review_post),
            );
        }
        if both("/api/outbound/results") {
            r = r.route("/api/outbound/results", get(o::results_get));
        }
        if both("/api/outbound/summary") {
            r = r.route("/api/outbound/summary", get(o::summary_get));
        }
        if both("/api/outbound/records/[id]") {
            r = r.route("/api/outbound/records/{id}", get(o::record_get));
        }
        if both("/api/outbound/plays") {
            r = r.route("/api/outbound/plays", get(o::plays_get).post(o::plays_post));
        }
        if both("/api/outbound/plays/[id]") {
            r = r.route(
                "/api/outbound/plays/{id}",
                // A whole file's rows come in here.
                get(o::play_get)
                    .post(o::play_post)
                    .delete(o::play_delete)
                    .layer(axum::extract::DefaultBodyLimit::max(64 * 1024 * 1024)),
            );
        }
        if both("/api/outbound/plays/[id]/trace") {
            r = r.route("/api/outbound/plays/{id}/trace", get(o::play_trace));
        }
        if both("/api/outbound/runs") {
            r = r.route(
                "/api/outbound/runs",
                post(o::runs_post).delete(o::runs_delete),
            );
        }
        if both("/api/outbound/actions") {
            r = r.route("/api/outbound/actions", post(o::actions_post));
        }
        if both("/api/outbound/cards") {
            r = r.route("/api/outbound/cards", get(o::cards_get).post(o::cards_post));
        }
        // Sending, inbox and meetings (5.4 part 3), and the public webhooks.
        use outbound_send as os;
        if both("/api/outbound/send") {
            r = r.route("/api/outbound/send", get(os::send_get).post(os::send_post));
        }
        if both("/api/outbound/sender") {
            r = r.route(
                "/api/outbound/sender",
                get(os::sender_get).post(os::sender_post),
            );
        }
        if both("/api/outbound/sending") {
            r = r.route(
                "/api/outbound/sending",
                get(os::sending_get).post(os::sending_post),
            );
        }
        if both("/api/outbound/inbox") {
            r = r.route(
                "/api/outbound/inbox",
                get(os::inbox_get).post(os::inbox_post),
            );
        }
        if both("/api/outbound/bookings") {
            r = r.route(
                "/api/outbound/bookings",
                get(os::bookings_get).post(os::bookings_post),
            );
        }
        if both("/api/outbound/apikeys") {
            r = r.route(
                "/api/outbound/apikeys",
                get(os::apikeys_get).post(os::apikeys_post),
            );
        }
        if both("/api/outbound/ownkeys") {
            r = r.route(
                "/api/outbound/ownkeys",
                get(os::ownkeys_get).post(os::ownkeys_post),
            );
        }
        if both("/api/outbound/operator") {
            r = r.route(
                "/api/outbound/operator",
                get(outbound_ops::operator_get).post(outbound_ops::operator_post),
            );
        }
        if both("/api/outbound/hooks/[token]") {
            r = r.route("/api/outbound/hooks/{token}", post(os::hook_play));
        }
        if both("/api/outbound/hooks/booking/[token]") {
            r = r.route(
                "/api/outbound/hooks/booking/{token}",
                post(os::hook_booking),
            );
        }
        if both("/api/outbound/hooks/sender/[token]") {
            r = r.route("/api/outbound/hooks/sender/{token}", post(os::hook_sender));
        }
    }
    // Outbound's tables, columns, finding and enriching (5.4 part 3).
    r = outbound_tables::mount(r, &on, every);
    // Outbound's list planner (Plan a list).
    if every || on.contains(&"/api/outbound/plan") {
        r = r.route(
            "/api/outbound/plan",
            axum::routing::get(outbound_plan::plan_get).post(outbound_plan::plan_post),
        );
    }
    // PR & Media (5.5): each route as routes.csv switches it.
    r = pr::mount(r, &on, every);
    // ABM plays, programs, assets, visitor-ID products, tables, signal plays.
    r = abm_plays::mount(r, &on, every);
    // ABM website tag and personalized pages.
    r = abm_tag::mount(r, &on, every);
    // ABM core (5.3): accounts, committee, settings, refresh, reports, overview.
    for (path, h) in [
        (
            "/api/abm/accounts",
            axum::routing::get(abm::accounts_get).post(abm::accounts_post),
        ),
        (
            "/api/abm/accounts/suggestions",
            axum::routing::get(abm::suggestions),
        ),
        (
            "/api/abm/accounts/[id]",
            axum::routing::get(abm::account_get)
                .patch(abm::account_patch)
                .delete(abm::account_delete),
        ),
        (
            "/api/abm/accounts/[id]/find-people",
            axum::routing::post(abm::find_people),
        ),
        (
            "/api/abm/accounts/[id]/people",
            axum::routing::post(abm::add_person),
        ),
        (
            "/api/abm/people/[id]",
            axum::routing::patch(abm::person_patch),
        ),
        (
            "/api/abm/settings",
            axum::routing::get(abm::settings_get).post(abm::settings_post),
        ),
        ("/api/abm/refresh", axum::routing::post(abm::refresh)),
        ("/api/abm/reports", axum::routing::get(abm::reports_get)),
        ("/api/abm/overview", axum::routing::get(abm::overview)),
    ] {
        if every || on.contains(&path) {
            r = r.route(&path.replace("[id]", "{id}"), h);
        }
    }
    // Search & AI answers (5.1). Each path stays gated by the route contract.
    {
        use axum::routing::{get, post};
        let s = |p: &str| every || on.contains(&p);
        if s("/api/search/ask") {
            r = r.route(
                "/api/search/ask",
                get(search_publish::ask_get)
                    .post(search_publish::ask_post)
                    .layer(axum::extract::DefaultBodyLimit::max(16 * 1024 * 1024)),
            );
        }
        if s("/api/search/plan-import") {
            r = r.route(
                "/api/search/plan-import",
                post(search_publish::plan_import).layer(axum::extract::DefaultBodyLimit::max(
                    search_publish::PLAN_IMPORT_MAX,
                )),
            );
        }
        if s("/api/search/publish") {
            r = r.route(
                "/api/search/publish",
                post(search_publish::publish)
                    .layer(axum::extract::DefaultBodyLimit::max(8 * 1024 * 1024)),
            );
        }
        if s("/api/search/publish/detect") {
            r = r.route(
                "/api/search/publish/detect",
                get(search_publish::detect_get)
                    .post(search_publish::detect_post)
                    .patch(search_publish::detect_patch)
                    .layer(axum::extract::DefaultBodyLimit::max(8 * 1024 * 1024)),
            );
        }
        if s("/api/search/publish/github") {
            r = r.route("/api/search/publish/github", get(search_publish::github));
        }
        if s("/api/search/white-paper") {
            r = r.route(
                "/api/search/white-paper",
                post(search_publish::white_paper)
                    .layer(axum::extract::DefaultBodyLimit::max(16 * 1024 * 1024)),
            );
        }
        if s("/api/search/jobs") {
            r = r.route(
                "/api/search/jobs",
                get(search::jobs_get).post(search::jobs_post),
            );
        }
        if s("/api/search/keywords") {
            r = r.route("/api/search/keywords", post(search::keywords));
        }
        if s("/api/search/serp") {
            r = r.route("/api/search/serp", post(search::serp));
        }
        if s("/api/search/page-check") {
            r = r.route("/api/search/page-check", post(search::page_check));
        }
        if s("/api/search/audit") {
            r = r.route("/api/search/audit", get(search::audit));
        }
        if s("/api/search/tracking") {
            r = r.route("/api/search/tracking", get(search::tracking));
        }
        if s("/api/search/ai-visibility") {
            r = r.route(
                "/api/search/ai-visibility",
                get(search::ai_visibility_get).post(search::ai_visibility_post),
            );
        }
        if s("/api/search/performance") {
            r = r.route("/api/search/performance", get(search::performance));
        }
        if s("/api/search/bing") {
            r = r.route("/api/search/bing", get(search::bing));
        }
        if s("/api/search/readiness") {
            r = r.route(
                "/api/search/readiness",
                get(search::readiness_get).post(search::readiness_post),
            );
        }
        if s("/api/search/suggest") {
            r = r.route(
                "/api/search/suggest",
                get(search::suggest_get).post(search::suggest_post),
            );
        }
        if s("/api/search/ai-probe") {
            r = r.route(
                "/api/search/ai-probe",
                get(search_routes::ai_probe_get).post(search_routes::ai_probe_post),
            );
        }
        if s("/api/search/publish/pr") {
            r = r.route("/api/search/publish/pr", get(search_routes::publish_pr));
        }
        if s("/api/search/publish/test") {
            r = r.route(
                "/api/search/publish/test",
                post(search_routes::publish_test),
            );
        }
        if s("/api/search/review-ask") {
            r = r.route("/api/search/review-ask", post(search_routes::review_ask));
        }
        if s("/api/search/wordpress") {
            r = r.route(
                "/api/search/wordpress",
                get(search_routes::wordpress_get)
                    .post(search_routes::wordpress_post)
                    .delete(search_routes::wordpress_delete),
            );
        }
        if s("/api/search/competitors") {
            r = r.route(
                "/api/search/competitors",
                get(search::competitors_get).post(search::competitors_post),
            );
        }
    }
    abm_routes(&mut r, &on, every);
    r = abm_lp::routes(r, &on, every);
    // Sign-in (Supabase Auth; the session cookie as @supabase/ssr writes it).
    {
        use axum::routing::{get, post};
        let s = |p: &str| every || on.contains(&p);
        if s("/api/access/join") {
            r = r.route("/api/access/join", post(signin::join));
        }
        if s("/api/access/link") {
            r = r.route("/api/access/link", post(signin::link));
        }
        if s("/api/access/otp") {
            r = r.route("/api/access/otp", post(signin::otp));
        }
        if s("/api/access/password") {
            r = r.route("/api/access/password", post(signin::password));
        }
        if s("/auth/callback") {
            r = r.route("/auth/callback", get(signin::callback));
        }
        if s("/join/accept") {
            r = r.route("/join/accept", get(signin::join_accept));
        }
        if s("/signout") {
            r = r.route("/signout", get(signin::signout).post(signin::signout));
        }
    }
    // New routes (no Node version): always Rust.
    r = r.route(
        "/api/oauth/authorize/context",
        axum::routing::get(oauth::context),
    );
    r = r
        .route(
            "/api/share/t/{token}",
            axum::routing::get(outbound_tables::shared_table),
        )
        .route(
            "/api/outbound/tables/{id}/context",
            axum::routing::get(outbound_tables::table_context),
        );
    // The Connections screens and the teammate LinkedIn invite (api/connections_pages.rs).
    {
        use axum::routing::{get, post};
        use connections_pages as cp;
        for (csv, path, handler) in [
            (
                "/api/connections",
                "/api/connections",
                get(cp::list_get).post(cp::list_post),
            ),
            (
                "/api/connections/crm",
                "/api/connections/crm",
                get(cp::crm_get).post(cp::crm_post),
            ),
            (
                "/api/connections/bing",
                "/api/connections/bing",
                get(cp::bing_get).post(cp::bing_post),
            ),
            (
                "/api/connections/search-console",
                "/api/connections/search-console",
                get(cp::gsc_get).post(cp::gsc_post),
            ),
            (
                "/api/connections/linkedin/people",
                "/api/connections/linkedin/people",
                get(cp::people_get).post(cp::people_post),
            ),
            (
                "/api/connections/nango",
                "/api/connections/nango",
                post(cp::nango_post),
            ),
            (
                "/api/connections/nango/webhook",
                "/api/connections/nango/webhook",
                post(cp::nango_webhook),
            ),
            (
                "/api/connect/linkedin/[token]",
                "/api/connect/linkedin/{token}",
                get(cp::invite_view).post(cp::invite_start),
            ),
            (
                "/api/connect/linkedin/[token]/done",
                "/api/connect/linkedin/{token}/done",
                get(cp::invite_done),
            ),
        ] {
            if every || on.contains(&csv) {
                r = r.route(path, handler);
            }
        }
    }
    // Connections on Composio. Nango is gone, so these replace Node's connect and disconnect.
    use axum::routing::{get, post};
    r = r
        .route("/api/connections/connect", post(connections::connect))
        .route("/api/connections/disconnect", post(connections::disconnect))
        .route("/api/connections/callback", get(connections::callback))
        .route("/api/connections/webhook", post(connections::webhook))
        .route(
            "/api/connections/key",
            get(connections::key_get)
                .put(connections::key_put)
                .delete(connections::key_delete),
        )
        .route(
            "/api/settings/data-source",
            get(data_source::get)
                .put(data_source::put)
                .delete(data_source::delete),
        )
        .route(
            "/api/b/data-sources",
            get(data_sources::get).post(data_sources::post),
        );
    // Each request has a place to note the company it is for, once its member is read: paid work done in it is
    // counted for that company.
    r.layer(axum::middleware::from_fn(
        |req: axum::extract::Request, next: axum::middleware::Next| {
            gtm_providers::spend::fresh();
            gtm_providers::spend::for_company(None, next.run(req))
        },
    ))
    .with_state(api)
}

/// ABM's LinkedIn Ads connection and ABM flows (api/abm_linkedin.rs, api/abm_flow.rs).
fn abm_routes(r: &mut Router<Api>, on: &[&str], every: bool) {
    use axum::{
        extract::DefaultBodyLimit,
        routing::{delete, get, post, put},
    };
    let mut add = |csv: &str, path: &str, m: axum::routing::MethodRouter<Api>| {
        if every || on.contains(&csv) {
            *r = std::mem::take(r).route(path, m);
        }
    };
    add(
        "/api/abm/linkedin",
        "/api/abm/linkedin",
        get(abm_linkedin::status_get).post(abm_linkedin::status_post),
    );
    add(
        "/api/abm/linkedin/start",
        "/api/abm/linkedin/start",
        get(abm_linkedin::start),
    );
    add(
        "/api/abm/linkedin/callback",
        "/api/abm/linkedin/callback",
        get(abm_linkedin::callback),
    );
    add(
        "/api/abm/linkedin/accounts",
        "/api/abm/linkedin/accounts",
        get(abm_linkedin::accounts_get).post(abm_linkedin::accounts_post),
    );
    add(
        "/api/abm/linkedin/campaigns",
        "/api/abm/linkedin/campaigns",
        get(abm_linkedin::campaigns_get).post(abm_linkedin::campaigns_post),
    );
    add(
        "/api/abm/linkedin/campaigns/[id]",
        "/api/abm/linkedin/campaigns/{id}",
        get(abm_linkedin::campaign_get)
            .post(abm_linkedin::campaign_post)
            .merge(delete(abm_linkedin::campaign_delete)),
    );
    add(
        "/api/abm/linkedin/campaigns/[id]/launch",
        "/api/abm/linkedin/campaigns/{id}/launch",
        post(abm_linkedin::campaign_launch),
    );
    add(
        "/api/abm/linkedin/campaigns/[id]/image",
        "/api/abm/linkedin/campaigns/{id}/image",
        post(abm_linkedin::campaign_image).layer(DefaultBodyLimit::max(6 * 1024 * 1024)),
    );
    add(
        "/api/abm/linkedin/account/[id]",
        "/api/abm/linkedin/account/{id}",
        get(abm_linkedin::account_get).post(abm_linkedin::account_post),
    );
    add(
        "/api/abm/linkedin/reach",
        "/api/abm/linkedin/reach",
        post(abm_linkedin::reach),
    );
    add(
        "/api/abm/linkedin/sync",
        "/api/abm/linkedin/sync",
        post(abm_linkedin::sync),
    );
    add(
        "/api/abm/linkedin/typeahead",
        "/api/abm/linkedin/typeahead",
        get(abm_linkedin::typeahead),
    );
    add(
        "/api/abm/flow",
        "/api/abm/flow",
        get(abm_flow::flow_get)
            .merge(put(abm_flow::flow_put).layer(DefaultBodyLimit::max(8 * 1024 * 1024))),
    );
    add(
        "/api/abm/flow/upload",
        "/api/abm/flow/upload",
        post(abm_flow::flow_upload).layer(DefaultBodyLimit::max(6 * 1024 * 1024)),
    );
    add(
        "/api/abm/flow/campaigns/[id]/linkedin",
        "/api/abm/flow/campaigns/{id}/linkedin",
        post(abm_flow::flow_campaign_linkedin),
    );
    add(
        "/api/abm/mailbox",
        "/api/abm/mailbox",
        get(abm_flow::mailbox_get).post(abm_flow::mailbox_post),
    );
    add(
        "/api/abm/email-campaigns",
        "/api/abm/email-campaigns",
        get(abm_flow::email_campaigns),
    );
    add(
        "/api/abm/mail",
        "/api/abm/mail",
        get(abm_flow::mail_get).post(abm_flow::mail_post),
    );
    add(
        "/api/abm/hooks/mail/[app]/[token]",
        "/api/abm/hooks/mail/{app}/{token}",
        post(abm_flow::mail_hook),
    );
}
