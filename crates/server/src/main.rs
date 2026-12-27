//! gtm-server: the HTTP server (`gtm-server`), the background worker (`gtm-server worker`), both in one process as the
//! desktop app runs them (`gtm-server desktop`, for the walks), the migrations (`gtm-server migrate`) and the settings
//! report (`gtm-server setup-check`). Everything is in the library (`lib.rs`), which the desktop app also runs in-process.

#[tokio::main]
async fn main() -> std::io::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("migrate") {
        if let Err(e) = gtm_server::migrate().await {
            eprintln!("gtm-server migrate: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if std::env::args().nth(1).as_deref() == Some("setup-check") {
        // Which settings are set and which are missing, in plain words (values never printed); exit 1 only when a
        // required one is missing.
        let env = |k: &str| std::env::var(k).ok();
        let (text, ok) = gtm_areas::b::setup::setup_check_text(&env);
        println!("{text}");
        std::process::exit(if ok { 0 } else { 1 });
    }
    // A live app never runs on samples or recorded answers: refuse to start that way.
    if let Some(why) = gtm_providers::live_mock_refusal(&|k| std::env::var(k).ok()) {
        eprintln!("gtm-server: {why}");
        std::process::exit(1);
    }
    // Nor without its sealing keys (sealed secrets v2): never a guessable fallback.
    if let Some(why) = gtm_auth::sealed::live_refusal(&|k| std::env::var(k).ok()) {
        eprintln!("gtm-server: {why}");
        std::process::exit(1);
    }
    if std::env::args().nth(1).as_deref() == Some("worker") {
        if let Err(e) = gtm_server::worker::run().await {
            eprintln!("gtm worker: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3500);
    let upstream = std::env::var("UPSTREAM").unwrap_or_else(|_| "http://127.0.0.1:3600".into());
    // The database is optional here: the gateway works without it.
    let db = match std::env::var("DATABASE_URL") {
        Ok(url) => gtm_db::connect(&url, gtm_db::SERVER_POOL)
            .await
            .map_err(|e| eprintln!("gtm-server: database: {e}"))
            .ok(),
        Err(_) => None,
    };
    // HOST=0.0.0.0 in a container (the image sets it); this computer only otherwise.
    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".into());
    if let Some(why) = gtm_server::open_bind_refusal(&host, &|k| std::env::var(k).ok()) {
        eprintln!("gtm-server: {why}");
        std::process::exit(1);
    }
    let listener = tokio::net::TcpListener::bind((host.as_str(), port)).await?;
    let pages = if matches!(std::env::var("SCREENS").as_deref(), Ok("node" | "off")) {
        "Node"
    } else {
        "Rust"
    };
    eprintln!(
        "gtm-server on http://{host}:{port}, screens from {pages}, other routes to {upstream}"
    );
    // The desktop app's shape: the worker in the same process as the server (a chat run's tool token, minted by the
    // worker, is checked by the server's MCP endpoint).
    let worker = (std::env::args().nth(1).as_deref() == Some("desktop")).then(|| {
        tokio::spawn(async {
            if let Err(e) =
                gtm_server::worker::supervise(gtm_server::worker::shutdown_signal()).await
            {
                eprintln!("gtm worker: {e}");
            }
        })
    });
    let r = gtm_server::serve(
        listener,
        &upstream,
        db,
        gtm_server::worker::shutdown_signal(),
    )
    .await;
    if let Some(w) = worker {
        let _ = w.await;
    }
    r
}
