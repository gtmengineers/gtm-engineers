//! gtm-server: the HTTP server. Rust handlers first, then the screens; what's left (the routes still on Node in
//! `contracts/routes.csv`) goes through the gateway to Node (`UPSTREAM`, default http://127.0.0.1:3600; `off`: none).

pub mod access;
pub mod api;
mod asleep;
mod gateway;
pub mod guard;
mod health;
mod live;
mod mail;
pub mod reseal;
mod screens;
pub mod slack;
pub mod worker;

/// Anonymous usage counts (the desktop's switch is `telemetry::set_enabled`).
pub use gtm_telemetry as telemetry;

use axum::{Router, routing::get};
use std::{net::SocketAddr, time::Instant};

pub fn app(upstream: &str, db: Option<gtm_db::PgPool>) -> Router {
    let api = db.clone().map(api::Api::from_env);
    let verify = api.clone().map(guard_verifier);
    let screens_db = db.clone();
    let health = health::Health {
        started: Instant::now(),
        upstream: upstream.to_owned(),
        db,
    };
    // RUST_ROUTES=all mounts every Rust handler, not only the ones switched in routes.csv (replay of the whole port).
    let every = std::env::var("RUST_ROUTES").is_ok_and(|v| v == "all");
    // Each call to a Rust route counts once by its pattern (anonymous usage counts, `gtm_telemetry`).
    let rust = api.map_or_else(Router::new, |a| {
        api::routes(a, every)
            .route_layer(axum::middleware::from_fn(finish))
            .route_layer(axum::middleware::from_fn(count_route))
    });
    let base = Router::new()
        .route("/api/health", get(health::ok))
        .route("/api/desktop/asleep", get(asleep::get))
        .route("/_gateway/health", get(health::details).with_state(health))
        .fallback(front)
        .with_state(Front {
            // UPSTREAM=off: no Node behind this server (the Docker image); what no Rust route takes is a 404.
            up: (upstream != "off").then(|| gateway::Upstream::new(upstream)),
            screens: screens::Screens::from_env()
                .map(|sc| std::sync::Arc::new(sc.with_db(screens_db))),
        });
    // Only the app's own addresses, and writes only from its own pages (security hole 4).
    let g = guard::Guard::from_env();
    let g = match verify {
        Some(v) => g.verifier(v),
        None => g,
    };
    g.layer(rust.merge(base))
}

/// How the guard checks the credentials of the routes that may skip the desktop launch token: the same checks those
/// routes make themselves.
pub(crate) fn guard_verifier(api: api::Api) -> guard::Verify {
    use guard::Exempt;
    std::sync::Arc::new(move |kind, h| {
        let api = api.clone();
        Box::pin(async move {
            match kind {
                Exempt::Mcp => api::mcp::caller(&api, &h).await.is_some(),
                Exempt::V1 => api::v1::key_valid(&api, &h).await,
                Exempt::BMcp => api::data::company_session(&api, &h, gtm_areas::b::Role::Viewer)
                    .await
                    .is_ok(),
                Exempt::ChatMcp => api::actions::chat_mcp::grant_of(&h).is_some(),
                Exempt::Extension => api.member(&h).await.is_ok(),
            }
        })
    })
}

/// Why the server must not start (security hole 12), or None: listening on every address (HOST=0.0.0.0, ::) with no
/// sign-in makes every caller on the network the owner. `env` reads a setting.
pub fn open_bind_refusal(host: &str, env: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let get = |k: &str| env(k).filter(|v| !v.trim().is_empty());
    let every = host
        .trim_matches(|c| c == '[' || c == ']')
        .parse::<std::net::IpAddr>()
        .is_ok_and(|ip| ip.is_unspecified());
    let signin = get("AUTH_MODE").as_deref() == Some("local")
        || (get("NEXT_PUBLIC_SUPABASE_URL").is_some()
            && get("NEXT_PUBLIC_SUPABASE_ANON_KEY").is_some());
    (every && !signin).then(|| {
        format!(
            "refusing to start: HOST={host} listens on every address, but sign-in is off, so anyone who can reach it \
             would be the owner. Set AUTH_MODE=local (the app's own sign-in; OWNER_EMAILS become the owners), or \
             NEXT_PUBLIC_SUPABASE_URL and NEXT_PUBLIC_SUPABASE_ANON_KEY (Supabase sign-in). Or set HOST=127.0.0.1 to \
             keep it on this computer."
        )
    })
}

async fn count_route(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let method = req.method().as_str().to_owned();
    let pattern = req
        .extensions()
        .get::<axum::extract::MatchedPath>()
        .map(|m| m.as_str().to_owned());
    let res = next.run(req).await;
    if let Some(p) = pattern {
        gtm_telemetry::count_route(&method, &p, res.status().is_server_error());
    }
    res
}

/// A change runs to its end even when the page that asked for it is left or reloaded: dropped half-way, a save could stop
/// between two of its steps. Reads stop with the page, and so does anything streamed (its body is dropped as before). The
/// AI's own tool calls (MCP) aren't a page's: Stop still ends them.
pub(crate) async fn finish(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    use axum::{http::Method, response::IntoResponse};
    let p = req.uri().path();
    if matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS)
        || p == "/api/mcp"
        || p == "/api/b/chat-mcp"
    {
        return next.run(req).await;
    }
    match tokio::spawn(next.run(req)).await {
        Ok(r) => r,
        Err(e) if e.is_panic() => std::panic::resume_unwind(e.into_panic()),
        Err(_) => axum::http::StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

/// Everything no Rust route took: the screens (unless `SCREENS=node`), else the gateway to Node.
#[derive(Clone)]
struct Front {
    up: Option<gateway::Upstream>,
    screens: Option<std::sync::Arc<screens::Screens>>,
}

async fn front(
    axum::extract::State(f): axum::extract::State<Front>,
    peer: axum::extract::ConnectInfo<SocketAddr>,
    req: axum::extract::Request,
) -> axum::response::Response {
    if let Some(s) = &f.screens {
        let served = s.serve(&req);
        if let Some(r) = served.await {
            return r;
        }
    }
    match f.up {
        Some(up) => gateway::proxy(axum::extract::State(up), peer, req).await,
        None => axum::response::IntoResponse::into_response((
            axum::http::StatusCode::NOT_FOUND,
            axum::Json(serde_json::json!({ "error": "Not found" })),
        )),
    }
}

/// The server is stopping: the endless answers (live updates) end now, so the rest can finish and it can close.
#[derive(Clone)]
pub struct Closing(tokio::sync::watch::Receiver<bool>);
impl Closing {
    /// `stop`, passed on, and what tells the live streams about it.
    fn on(
        stop: impl std::future::Future<Output = ()> + Send + 'static,
    ) -> (
        Closing,
        impl std::future::Future<Output = ()> + Send + 'static,
    ) {
        let (tx, rx) = tokio::sync::watch::channel(false);
        (Closing(rx), async move {
            stop.await;
            let _ = tx.send(true);
        })
    }
    /// Until the server stops (never, without one).
    pub async fn wait(c: Option<&Closing>) {
        match c {
            Some(c) => {
                let _ = c.0.clone().wait_for(|v| *v).await;
            }
            None => std::future::pending().await,
        }
    }
}

/// `app` on `listener` until `stop` resolves; then open requests finish and the endless ones end.
async fn until(
    listener: tokio::net::TcpListener,
    app: Router,
    stop: impl std::future::Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    let (closing, stop) = Closing::on(stop);
    axum::serve(
        listener,
        app.layer(axum::Extension(closing))
            .into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(stop)
    .await
}

/// The HTTP server on `listener` until `stop` resolves (the binary and the desktop app both run it this way).
pub async fn serve(
    listener: tokio::net::TcpListener,
    upstream: &str,
    db: Option<gtm_db::PgPool>,
    stop: impl std::future::Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    gtm_telemetry::start(db.clone());
    asleep::watch();
    if let Some(d) = &db {
        api::data_source::keep_loaded(d.clone());
        // Sealed secrets v2: anything still sealed the old way is sealed again (once; logs a count).
        reseal::start(d.clone());
    }
    let keep = db.clone();
    until(listener, app(upstream, db), stop).await?;
    // What was counted since the last hourly send goes now.
    gtm_telemetry::flush(keep.as_ref()).await;
    Ok(())
}

/// The desktop's public port (stage 7.3f): the same app, but only what `access::outside` lets through; a sign-in coming
/// back is sent to `local_base` (this computer's own address), the rest is a 404. Serve until `stop` resolves.
pub async fn serve_public(
    listener: tokio::net::TcpListener,
    db: Option<gtm_db::PgPool>,
    local_base: String,
    stop: impl std::future::Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    until(listener, public_app(db, local_base), stop).await
}

pub fn public_app(db: Option<gtm_db::PgPool>, local_base: String) -> Router {
    app("off", db).layer(axum::middleware::from_fn_with_state(
        local_base,
        public_gate,
    ))
}

async fn public_gate(
    axum::extract::State(local): axum::extract::State<String>,
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    match access::outside(req.uri().path()) {
        access::Outside::Pass => next.run(req).await,
        access::Outside::Back => {
            let pq = req.uri().path_and_query().map_or("/", |p| p.as_str());
            (
                axum::http::StatusCode::FOUND,
                [(
                    axum::http::header::LOCATION,
                    format!("{}{pq}", local.trim_end_matches('/')),
                )],
            )
                .into_response()
        }
        access::Outside::No => (
            axum::http::StatusCode::NOT_FOUND,
            axum::Json(serde_json::json!({ "error": "Not found" })),
        )
            .into_response(),
    }
}

/// `gtm-server migrate` (the app's `pipeline/migrate.ts`, then `pipeline/b/bootstrap.ts` with its own sign-in): the new
/// numbered files in MIGRATIONS_DIR (default ./migrations), then the first company and its owners (ADMIN_EMAILS, or
/// the older name OWNER_EMAILS).
pub async fn migrate() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let url = std::env::var("DATABASE_URL").map_err(|_| "DATABASE_URL is not set")?;
    let dir = std::path::PathBuf::from(
        std::env::var("MIGRATIONS_DIR").unwrap_or_else(|_| "migrations".into()),
    );
    let pool = gtm_db::connect(&url, 2).await?;
    let done = gtm_db::migrate::migrate(&pool, &dir, |l| println!("{l}")).await?;
    if done.is_empty() {
        println!("Migrations: nothing new");
    }
    let n = bootstrap_team(&pool).await?;
    if n > 0 {
        println!("{n} admin(s) on the GTM Engineers team");
    }
    if std::env::var("AUTH_MODE").as_deref() == Ok("local")
        && bootstrap_install(&pool).await?.is_some()
    {
        println!("First company ready: {n} owner(s) can sign in");
    }
    Ok(())
}

/// ADMIN_EMAILS (or OWNER_EMAILS), lower case.
pub fn admin_emails() -> Vec<String> {
    let v = std::env::var("ADMIN_EMAILS")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| std::env::var("OWNER_EMAILS").ok())
        .unwrap_or_default();
    v.split(',')
        .map(|x| x.trim().to_lowercase())
        .filter(|x| !x.is_empty())
        .collect()
}

/// The app's `bootstrapTeam`: on a fresh database nobody can sign in, so every start makes sure a first company exists
/// and each admin is an owner in its member list. The "GTM Engineers" company, else the oldest one an admin owns, else
/// a new one named COMPANY_NAME. Idempotent; never removes anyone.
async fn bootstrap_team(pool: &gtm_db::PgPool) -> Result<usize, sqlx::Error> {
    let emails = admin_emails();
    if emails.is_empty() {
        return Ok(0);
    }
    let mut id: Option<String> = sqlx::query_scalar(
        "select id::text from workspaces where name = 'GTM Engineers' order by created_at limit 1",
    )
    .fetch_optional(pool)
    .await?;
    if id.is_none() {
        id = sqlx::query_scalar(
            "select w.id::text from workspaces w where exists (select 1 from members m where m.workspace_id = w.id and m.role = 'owner' and lower(m.email) = any($1))
               or exists (select 1 from memberships ms join users u on u.id = ms.user_id where ms.scope = 'company' and ms.scope_id = w.id and ms.role = 'owner' and lower(u.email) = any($1))
             order by w.created_at limit 1",
        )
        .bind(&emails)
        .fetch_optional(pool)
        .await?;
    }
    let id = match id {
        Some(id) => id,
        None => {
            let starter = std::env::var("COMPANY_NAME")
                .ok()
                .map(|c| c.trim().to_owned())
                .filter(|c| !c.is_empty())
                .unwrap_or_else(|| "GTM Engineers".into());
            sqlx::query_scalar("insert into workspaces (name, status, approved_at, approved_by) values ($1, 'approved', now(), 'bootstrap') returning id::text")
                .bind(starter)
                .fetch_one(pool)
                .await?
        }
    };
    for e in &emails {
        sqlx::query("insert into members (workspace_id, email, role, card, invited_at) values ($1::uuid, $2, 'owner', 'admin', now()) on conflict (workspace_id, email) do nothing")
            .bind(&id)
            .bind(e)
            .execute(pool)
            .await?;
    }
    Ok(emails.len())
}

/// The app's `bootstrapInstall` (its own sign-in): each admin becomes a person and an owner of the first company (the
/// oldest one an admin owns, else the team company above, else a new one: COMPANY_NAME, COMPANY_DOMAIN).
pub async fn bootstrap_install(pool: &gtm_db::PgPool) -> Result<Option<String>, sqlx::Error> {
    let emails = admin_emails();
    if emails.is_empty() {
        return Ok(None);
    }
    let get = |k: &str| {
        std::env::var(k)
            .ok()
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
    };
    let name = get("COMPANY_NAME").unwrap_or_else(|| "My company".into());
    let domain = get("COMPANY_DOMAIN")
        .map(|d| {
            let d = d
                .trim_start_matches("https://")
                .trim_start_matches("http://");
            d.split('/').next().unwrap_or("").to_owned()
        })
        .filter(|d| !d.is_empty());
    let mut id: Option<String> = sqlx::query_scalar(
        "select w.id::text from workspaces w join memberships m on m.scope = 'company' and m.scope_id = w.id join users u on u.id = m.user_id
          where u.email = any($1) and m.role = 'owner' order by w.created_at limit 1",
    )
    .bind(&emails)
    .fetch_optional(pool)
    .await?;
    if id.is_none() {
        id = sqlx::query_scalar(
            "select w.id::text from workspaces w join members m on m.workspace_id = w.id where m.email = any($1) and m.role = 'owner' order by w.created_at limit 1",
        )
        .bind(&emails)
        .fetch_optional(pool)
        .await?;
    }
    if let (Some(id), Some(d)) = (&id, &domain) {
        sqlx::query("update workspaces set domain = coalesce(domain, $2), owner_email = coalesce(owner_email, $3) where id = $1::uuid")
            .bind(id)
            .bind(d)
            .bind(&emails[0])
            .execute(pool)
            .await?;
    }
    let id = match id {
        Some(id) => id,
        None => sqlx::query_scalar("insert into workspaces (name, domain, owner_email, agents) values ($1, $2, $3, $4) returning id::text")
            .bind(&name)
            .bind(&domain)
            .bind(&emails[0])
            .bind(gtm_auth::own::AGENT_KEYS.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>())
            .fetch_one(pool)
            .await?,
    };
    for e in &emails {
        let u = gtm_auth::own::user_by_email(pool, e, "").await?;
        sqlx::query("insert into memberships (user_id, scope, scope_id, role) select $1::uuid, 'company', $2::uuid, 'owner' where not exists (select 1 from memberships where user_id = $1::uuid and scope = 'company' and scope_id = $2::uuid)")
            .bind(&u.id)
            .bind(&id)
            .execute(pool)
            .await?;
    }
    Ok(Some(id))
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_abm;
#[cfg(test)]
mod tests_abm_flow;
#[cfg(test)]
mod tests_abm_lp;
#[cfg(test)]
mod tests_abm_plays;
#[cfg(test)]
mod tests_abm_tag;
#[cfg(test)]
mod tests_added_tools;
#[cfg(test)]
mod tests_ai_keys;
#[cfg(test)]
mod tests_any_tool;
#[cfg(test)]
mod tests_area_memory;
#[cfg(test)]
mod tests_ask;
#[cfg(test)]
mod tests_budgets;
#[cfg(test)]
mod tests_chat_tools;
#[cfg(test)]
mod tests_chats;
#[cfg(test)]
mod tests_claude_usage;
#[cfg(test)]
mod tests_comp;
#[cfg(test)]
mod tests_connections;
#[cfg(test)]
mod tests_creatives_make;
#[cfg(test)]
mod tests_data_sources;
#[cfg(test)]
mod tests_delegate;
#[cfg(test)]
mod tests_desktop_signin;
#[cfg(test)]
mod tests_email_finder;
#[cfg(test)]
mod tests_first_run;
#[cfg(test)]
mod tests_gads;
#[cfg(test)]
mod tests_goal;
#[cfg(test)]
mod tests_instantly;
#[cfg(test)]
mod tests_limits;
#[cfg(test)]
mod tests_live_no_made_up;
#[cfg(test)]
mod tests_mail;
#[cfg(test)]
mod tests_mcp_tools;
#[cfg(test)]
mod tests_misc;
#[cfg(test)]
mod tests_newsletter;
#[cfg(test)]
mod tests_outbound;
#[cfg(test)]
mod tests_outbound_find;
#[cfg(test)]
mod tests_outbound_plan;
#[cfg(test)]
mod tests_outbound_send;
#[cfg(test)]
mod tests_outbound_tables;
#[cfg(test)]
mod tests_own_signin;
#[cfg(test)]
mod tests_pr;
#[cfg(test)]
mod tests_product_trust;
#[cfg(test)]
mod tests_recovery_ob;
#[cfg(test)]
mod tests_recovery_site;
#[cfg(test)]
mod tests_regressions;
#[cfg(test)]
mod tests_reseal;
#[cfg(test)]
mod tests_review5;
#[cfg(test)]
mod tests_runs;
#[cfg(test)]
mod tests_search;
#[cfg(test)]
mod tests_search_publish;
#[cfg(test)]
mod tests_sends;
#[cfg(test)]
mod tests_sends_once;
#[cfg(test)]
mod tests_signin;
#[cfg(test)]
mod tests_site;
#[cfg(test)]
mod tests_slack;
#[cfg(test)]
mod tests_social;
#[cfg(test)]
mod tests_spend;
#[cfg(test)]
mod tests_stop;
#[cfg(test)]
mod tests_tools;
#[cfg(test)]
mod tests_tools_table;
#[cfg(test)]
mod tests_ux1;
#[cfg(test)]
mod tests_wh;

/// The table engine for this process: demo answers only when PROVIDER_MODE=mock; otherwise live data through the data
/// gateway on TREG_TOKEN (without one, data steps say the data isn't connected: a real install never shows samples).
pub(crate) fn engine_from_env(db: gtm_db::PgPool) -> gtm_engine::executor::Engine {
    engine_providers(db).with_writer(gtm_areas::b::ai::cell_writer())
}
fn engine_providers(db: gtm_db::PgPool) -> gtm_engine::executor::Engine {
    gtm_engine::spend::install(&db);
    let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let token = get("TREG_TOKEN");
    // A live app never runs tables on samples, whatever PROVIDER_MODE says.
    if get("PROVIDER_MODE").as_deref() == Some("mock") && !gtm_providers::app_live() {
        return gtm_engine::executor::Engine::mock(db);
    }
    let base = get("TREG_BASE_URL").unwrap_or_else(|| "https://treg.to".into());
    match gtm_providers::Providers::new(gtm_providers::Mode::Live, base, token, Default::default())
    {
        Ok(p) => gtm_engine::executor::Engine::live(db, p),
        Err(e) => {
            eprintln!("data providers not set up ({e}); tables run on samples");
            gtm_engine::executor::Engine::mock(db)
        }
    }
}
