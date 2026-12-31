//! Reading a website that turns apps away (a bot check that only a real browser passes): the site is opened in its own
//! window here, as the person would open it, and its pages are read from there. The window stays out of sight; when the
//! site wants a person's click it comes up for them, and it closes itself when the reading stops. We never answer such
//! a check ourselves. The window keeps nothing (private), can't download or open others, and has none of the app's own
//! commands (no capability names it).
use std::{
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use gtm_areas::b::site_first::{self, Fetched};
use tauri::{
    AppHandle, Manager, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    webview::NewWindowResponse,
};

pub const LABEL: &str = "reader";
/// A page is cut at this many characters.
const MOST: usize = 5_000_000;
/// How long the check may take by itself before the window is shown, and then how long the person has.
const ALONE: Duration = Duration::from_secs(12);
const SHOWN: Duration = Duration::from_secs(60);
/// Closed when nothing was read for this long.
const IDLE: Duration = Duration::from_secs(45);

/// The site that is open (its origin) and when it was last read. One site at a time.
struct Open {
    origin: String,
    /// Where that site really is (it may send us on to www. or a new name): pages are asked for there.
    at: String,
    /// The check couldn't be passed: not tried again on every page of this read.
    gave_up: Option<Instant>,
}
fn open() -> &'static tokio::sync::Mutex<Open> {
    static O: OnceLock<tokio::sync::Mutex<Open>> = OnceLock::new();
    O.get_or_init(|| {
        tokio::sync::Mutex::new(Open {
            origin: String::new(),
            at: String::new(),
            gave_up: None,
        })
    })
}
static USED: AtomicU64 = AtomicU64::new(0);
fn now() -> u64 {
    chrono::Utc::now().timestamp().unsigned_abs()
}

/// Lets the site reader use this window for a site that refuses it.
pub fn start(app: &AppHandle) {
    let h = app.clone();
    site_first::use_browser(Arc::new(move |url: String| {
        let h = h.clone();
        Box::pin(async move { read(&h, &url).await })
    }));
    let h = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(10)).await;
            let Some(w) = h.get_webview_window(LABEL) else {
                continue;
            };
            let mut o = open().lock().await;
            if now().saturating_sub(USED.load(Ordering::Relaxed)) > IDLE.as_secs() {
                o.origin.clear();
                let _ = w.destroy();
            }
        }
    });
}

/// One value from the page, as JSON.
async fn eval(w: &WebviewWindow, js: String) -> Option<serde_json::Value> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let tx = std::sync::Mutex::new(Some(tx));
    w.eval_with_callback(js, move |s| {
        if let Some(t) = tx.lock().ok().and_then(|mut t| t.take()) {
            let _ = t.send(s);
        }
    })
    .ok()?;
    let s = tokio::time::timeout(Duration::from_secs(10), rx)
        .await
        .ok()?
        .ok()?;
    serde_json::from_str(&s).ok()
}

/// Asks for `url` from inside the site's own page (so its check counts as passed): (status, address, text).
async fn ask(w: &WebviewWindow, url: &str, wait: Duration) -> Option<(u64, String, String)> {
    static N: AtomicU64 = AtomicU64::new(0);
    let id = N.fetch_add(1, Ordering::Relaxed);
    let at = serde_json::to_string(url).ok()?;
    let go = format!(
        "(()=>{{const k='__gtm{id}';if(k in window)return 0;window[k]=null;\
         fetch({at},{{credentials:'include'}}).then(async r=>{{window[k]=[r.status,r.url,(await r.text()).slice(0,{MOST})]}})\
         .catch(()=>{{window[k]=[0,'','']}});return 0}})()"
    );
    let take = format!(
        "(()=>{{const k='__gtm{id}',v=window[k];if(v)window[k]=0;return v===undefined?'gone':v||null}})()"
    );
    let end = Instant::now() + wait;
    eval(w, go.clone()).await;
    while Instant::now() < end {
        tokio::time::sleep(Duration::from_millis(120)).await;
        match eval(w, take.clone()).await {
            Some(serde_json::Value::Array(v)) => {
                return Some((
                    v.first()?.as_u64()?,
                    v.get(1)?.as_str()?.to_owned(),
                    v.get(2)?.as_str()?.to_owned(),
                ));
            }
            // The page moved on (a passed check reloads it): asked again there.
            Some(serde_json::Value::String(_)) => {
                eval(w, go.clone()).await;
            }
            _ => {}
        }
    }
    None
}

/// Only ordinary web addresses, never this computer or its network.
fn web(u: &Url) -> bool {
    if u.scheme() == "about" || u.scheme() == "blob" {
        return true;
    }
    matches!(u.scheme(), "http" | "https")
        && u.host_str().is_some_and(|d| {
            let last = d.rsplit('.').next().unwrap_or("");
            // A name ends in letters; an address of numbers (or [::1]) is never a public site's.
            d.contains('.')
                && last.starts_with(|c: char| c.is_ascii_alphabetic())
                && !["local", "localhost", "internal"].contains(&last)
        })
}

/// The site's window, its check passed; None when it can't be.
async fn window(app: &AppHandle, home: &Url, o: &mut Open) -> Option<WebviewWindow> {
    let origin = home.origin().ascii_serialization();
    if let Some(w) = app.get_webview_window(LABEL) {
        if o.origin == origin {
            return Some(w);
        }
        let _ = w.destroy();
        for _ in 0..20 {
            if app.get_webview_window(LABEL).is_none() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
    if o.origin == origin
        && o.gave_up
            .is_some_and(|t| t.elapsed() < Duration::from_secs(60))
    {
        return None;
    }
    let host = home.host_str()?.to_owned();
    let w = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::External(home.clone()))
        .title(format!("Opening {host} for your Chief of staff"))
        .inner_size(980.0, 720.0)
        .center()
        .visible(false)
        .focused(false)
        .incognito(true)
        .on_navigation(web)
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .on_download(|_, _| false)
        .build()
        .map_err(|e| eprintln!("gtm desktop: site window: {e}"))
        .ok()?;
    o.origin = origin;
    o.gave_up = None;
    let t = Instant::now();
    let mut shown = false;
    let mut asked: Option<Instant> = None;
    while t.elapsed() < ALONE + SHOWN {
        tokio::time::sleep(Duration::from_millis(500)).await;
        app.get_webview_window(LABEL)?; // the person closed it
        if !shown && t.elapsed() > ALONE {
            shown = true;
            let _ = w.show();
            let _ = w.set_focus();
        }
        // Where it ended up (www., a new name). Asking while its check still runs would start the check over.
        let at = eval(
            &w,
            "document.readyState==='complete'?location.href:''".into(),
        )
        .await
        .and_then(|v| v.as_str().and_then(|s| Url::parse(s).ok()))
        .filter(|u| matches!(u.scheme(), "http" | "https"));
        let Some(at) = at else { continue };
        if asked.is_some_and(|t: Instant| t.elapsed() < Duration::from_secs(3)) {
            continue;
        }
        asked = Some(Instant::now());
        if let Some((s, _, _)) = ask(&w, at.as_str(), Duration::from_secs(8)).await
            && (200..300).contains(&s)
        {
            o.at = at.origin().ascii_serialization();
            eprintln!(
                "gtm desktop: {host} opened in a browser window after {} ms",
                t.elapsed().as_millis()
            );
            if shown {
                let _ = w.hide();
            }
            return Some(w);
        }
    }
    eprintln!("gtm desktop: {host} didn't let the browser window in");
    o.gave_up = Some(Instant::now());
    let _ = w.destroy();
    None
}

async fn read(app: &AppHandle, url: &str) -> Option<Fetched> {
    let u = Url::parse(url).ok().filter(web)?;
    let mut home = u.clone();
    home.set_path("/");
    home.set_query(None);
    home.set_fragment(None);
    let (w, at) = {
        let mut o = open().lock().await;
        USED.store(now(), Ordering::Relaxed);
        let w = window(app, &home, &mut o).await?;
        // The person's click may have taken a minute: counted from now, or the window would close as unused.
        USED.store(now(), Ordering::Relaxed);
        (w, o.at.clone())
    };
    let path = match u.query() {
        Some(q) => format!("{}?{q}", u.path()),
        None => u.path().to_owned(),
    };
    let got = ask(&w, &format!("{at}{path}"), Duration::from_secs(20)).await;
    USED.store(now(), Ordering::Relaxed);
    let (status, came_from, html) = got?;
    match status {
        200..300 => Some(Fetched {
            url: came_from,
            html,
            refused: false,
        }),
        404 | 410 => Some(Fetched {
            url: url.to_owned(),
            html: String::new(),
            refused: false,
        }),
        _ => None,
    }
}

/// Test builds only: set-up's whole read of GTM_READ_SITE with this computer's AI, printed, then the app quits.
pub fn check(app: &AppHandle, db: String) {
    if !cfg!(debug_assertions) {
        return;
    }
    let Ok(site) = std::env::var("GTM_READ_SITE") else {
        return;
    };
    let h = app.clone();
    tauri::async_runtime::spawn(async move {
        // How far down the sidebar starts, in a window and in full screen (the room for the window's buttons).
        tokio::time::sleep(Duration::from_secs(5)).await;
        if let Some(w) = h.get_webview_window("main") {
            let top = "(()=>{const c=document.documentElement.classList,y=()=>Math.round(document.querySelector('aside').getBoundingClientRect().top),had=c.contains('gtm-full');c.remove('gtm-full');const a=y();c.add('gtm-full');const b=y();c.toggle('gtm-full',had);return [a,b,had]})()";
            eprintln!("read check: sidebar top {:?}", eval(&w, top.into()).await);
        }
        let r = read_whole(&db, &site).await;
        eprintln!(
            "read check: {}",
            r.unwrap_or_else(|e| format!("failed: {e}"))
        );
        h.exit(0);
    });
}

async fn read_whole(db: &str, site: &str) -> Result<String, String> {
    let db = gtm_db::connect(db, 4).await.map_err(|e| e.to_string())?;
    let company: String =
        sqlx::query_scalar("select id::text from workspaces order by created_at limit 1")
            .fetch_one(&db)
            .await
            .map_err(|e| e.to_string())?;
    let deps = site_first::live_deps(&db, &company, None).await;
    let t = Instant::now();
    let id = site_first::start(db.clone(), &company, site, deps)
        .await
        .map_err(|e| e.to_string())?;
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let v = site_first::view(&db, &company, &id)
            .await
            .map_err(|e| e.to_string())?;
        if v["state"] != "reading" {
            return Ok(format!("{} s {v:#}", t.elapsed().as_secs()));
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_public_web_addresses_open() {
        let ok = |u: &str| super::web(&u.parse().expect("url"));
        assert!(ok("https://fernway.io/pricing") && ok("about:blank"));
        for u in [
            "http://127.0.0.1:3471/",
            "http://localhost/",
            "http://printer.local/",
            "http://192.168.1.1/",
            "http://[::1]/",
            "file:///etc/passwd",
            "tauri://localhost/",
        ] {
            assert!(!ok(u), "{u}");
        }
    }
}
