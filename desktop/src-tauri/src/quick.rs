//! The menu bar panel: a small window under the menu bar icon with
//! what Chief of staff and the agents suggest for today, made only from data already in. It shows /agent/quick from the
//! app's own address. A click on the icon (Mac) or ⌥Space anywhere opens and closes it; it hides when it loses focus or
//! on Escape. The page reports how many suggestions are open (the icon shows the count) and the urgent ones (a Mac
//! notification, once per item). Every minute the app asks the page to look again (`gtm:poll`), so the count stays
//! right while the panel is hidden; nothing paid ever runs from here without a yes on the page.

use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tauri::{
    AppHandle, Manager, PhysicalPosition, Runtime, Webview, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

pub const LABEL: &str = "quick";
const W: f64 = 420.0;
const H: f64 = 640.0;
/// The agents a suggestion can open (contracts/frame.ts AgentKey).
const AGENTS: &[&str] = &[
    "chief",
    "search",
    "abm",
    "outbound",
    "linkedin",
    "pr",
    "ads",
    "newsletter",
    "creatives",
];

/// The panel's state: where the icon is, whether the app is signed in yet, which urgent items were already shown.
pub struct Quick {
    base: String,
    /// The main window reached an app page (signed in): the panel can load without landing on the sign-in page.
    ready: AtomicBool,
    /// The icon's bottom centre, from its last click (physical pixels).
    anchor: Mutex<Option<(f64, f64)>>,
    /// When it last hid on losing focus: a click on the icon that took the focus shouldn't open it again at once.
    hid_at: Mutex<Option<Instant>>,
    notified: Mutex<HashSet<String>>,
    /// The card of the last notification shown, and when: a click on it (or the app opened within a minute of it)
    /// opens the panel on that card.
    last: Mutex<Option<(String, Instant)>>,
}

impl Quick {
    pub fn new(base: String, notified: HashSet<String>) -> Self {
        Self {
            base,
            ready: AtomicBool::new(false),
            anchor: Mutex::new(None),
            hid_at: Mutex::new(None),
            notified: Mutex::new(notified),
            last: Mutex::new(None),
        }
    }
}

/// How long after a notification opening the app (the Dock icon) still means "show me that card".
const RECENT: Duration = Duration::from_secs(60);

/// Open the panel on one card: shown, in view, its reason open (the page listens for "gtm:card").
pub fn open_card(app: &AppHandle, card: &str) {
    let Some(w) = ensure(app) else {
        crate::tray::show(app);
        return;
    };
    place(app, &w);
    let _ = w.show();
    let _ = w.set_focus();
    // The id goes in as a JSON string, never as code.
    let id = json!(clean(card, 80));
    let _ = w.eval(format!("window.dispatchEvent(new Event('gtm:poll'));window.dispatchEvent(new CustomEvent('gtm:card', {{ detail: {id} }}))"));
}

/// A click on one of our notifications (the notification plugin reports macOS's click as "tap"): open its card.
pub fn on_notification_action(app: &AppHandle, a: &tauri_plugin_notification::ActionPerformed) {
    let card = a
        .notification()
        .and_then(|n| n.extra().get("card"))
        .and_then(Value::as_str)
        .map(str::to_owned);
    let Some(card) = card else { return };
    if let Some(q) = app.try_state::<Quick>()
        && let Ok(mut l) = q.last.lock()
    {
        *l = None;
    }
    open_card(app, &card);
}

/// The app was opened (Dock icon) within a minute of a notification: open the panel on its card instead. True when
/// it did. Covers a click macOS doesn't report back (e.g. from Notification Center after the banner went).
pub fn opened_after_notification(app: &AppHandle) -> bool {
    let Some(q) = app.try_state::<Quick>() else {
        return false;
    };
    let card = q
        .last
        .lock()
        .ok()
        .and_then(|mut l| l.take())
        .filter(|(_, at)| at.elapsed() < RECENT)
        .map(|(c, _)| c);
    match card {
        Some(c) => {
            open_card(app, &c);
            true
        }
        None => false,
    }
}

/// The urgent items already shown, kept in desktop.json so a restart doesn't show them again.
pub fn notified_from(cfg: &Value) -> HashSet<String> {
    cfg["notified"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// The main window is on an app page: from now on the panel may load (and the minute check may run).
pub fn set_ready(app: &AppHandle) {
    if let Some(q) = app.try_state::<Quick>()
        && !q.ready.swap(true, Ordering::SeqCst)
    {
        let _ = ensure(app);
    }
}

/// The panel's window, made once (hidden) after sign-in.
fn ensure(app: &AppHandle) -> Option<WebviewWindow> {
    if let Some(w) = app.get_webview_window(LABEL) {
        return Some(w);
    }
    let q = app.try_state::<Quick>()?;
    if !q.ready.load(Ordering::SeqCst) {
        return None;
    }
    let url = format!("{}/agent/quick", q.base).parse().ok()?;
    let port = tauri::Url::parse(&q.base)
        .ok()
        .and_then(|u| u.port())
        .unwrap_or(0);
    let b = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::External(url))
        .title("GTM Engineers")
        .inner_size(W, H)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .focused(false)
        .initialization_script(crate::bridge::script(&q.base))
        .disable_drag_drop_handler()
        // Never another site in the panel: links open in the browser (security plan, hole 3).
        .on_navigation(move |u| crate::nav_strict(u, port))
        .on_new_window(|u, _| {
            crate::open_in_browser(u.as_str());
            tauri::webview::NewWindowResponse::Deny
        });
    #[cfg(target_os = "macos")]
    let b = b.visible_on_all_workspaces(true);
    b.build()
        .map_err(|e| eprintln!("gtm desktop: quick panel: {e}"))
        .ok()
}

/// Where the panel goes: under the icon it was opened from, else the top right of the screen with the cursor.
fn place(app: &AppHandle, w: &WebviewWindow) {
    let scale = w.scale_factor().unwrap_or(1.0);
    let anchor = app
        .try_state::<Quick>()
        .and_then(|q| q.anchor.lock().ok().and_then(|a| *a));
    let (x, y) = match anchor {
        Some((cx, bottom)) => (cx - W * scale / 2.0, bottom + 6.0 * scale),
        None => {
            let m = app
                .cursor_position()
                .ok()
                .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
                .or_else(|| app.primary_monitor().ok().flatten());
            match m {
                Some(m) => {
                    let (p, s) = (m.position(), m.size());
                    (
                        p.x as f64 + s.width as f64 - (W + 12.0) * scale,
                        p.y as f64 + 34.0 * scale,
                    )
                }
                None => (100.0, 40.0),
            }
        }
    };
    // Keep it on the screen it opened on.
    let (x, y) = match w.current_monitor().ok().flatten() {
        Some(m) => {
            let (p, s) = (m.position(), m.size());
            let max_x = p.x as f64 + s.width as f64 - W * scale - 8.0 * scale;
            (x.clamp(p.x as f64 + 8.0 * scale, max_x.max(p.x as f64)), y)
        }
        None => (x, y),
    };
    let _ = w.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
}

/// Open it if it's closed, close it if it's open. `icon`: the menu bar icon's rect (physical), when the click came from it.
pub fn toggle(app: &AppHandle, icon: Option<(f64, f64, f64, f64)>) {
    let Some(q) = app.try_state::<Quick>() else {
        return;
    };
    if let Some((x, y, w, h)) = icon
        && let Ok(mut a) = q.anchor.lock()
    {
        *a = Some((x + w / 2.0, y + h));
    }
    // Not signed in yet: the main window is where that happens.
    let Some(w) = ensure(app) else {
        crate::tray::show(app);
        return;
    };
    let just_hid = q
        .hid_at
        .lock()
        .ok()
        .and_then(|t| *t)
        .is_some_and(|t| t.elapsed() < Duration::from_millis(300));
    if w.is_visible().unwrap_or(false) || just_hid {
        hide(app);
        return;
    }
    place(app, &w);
    let _ = w.show();
    let _ = w.set_focus();
    let _ = w.eval("window.dispatchEvent(new Event('gtm:poll'))");
}

pub fn hide(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL)
        && w.is_visible().unwrap_or(false)
    {
        let _ = w.hide();
        if let Some(q) = app.try_state::<Quick>()
            && let Ok(mut t) = q.hid_at.lock()
        {
            *t = Some(Instant::now());
        }
    }
}

/// The panel lost focus: it goes, like a menu.
pub fn on_blur(app: &AppHandle) {
    hide(app);
}

/// Every minute, the page looks again (while hidden too), so the icon's count stays right.
pub fn schedule(app: &AppHandle) {
    let h = app.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(60));
            if let Some(w) = ensure(&h) {
                let _ = w.eval("window.dispatchEvent(new Event('gtm:poll'))");
            }
        }
    });
}

fn from_quick<R: Runtime>(w: &Webview<R>) -> Result<(), String> {
    if w.label() == LABEL {
        Ok(())
    } else {
        Err("Not from this window".into())
    }
}

fn clean(s: &str, n: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(n).collect()
}

/// The page's count of open suggestions (the icon shows it) and the urgent ones (a notification, once each).
#[tauri::command]
pub fn desk_quick_report(
    app: AppHandle,
    webview: Webview,
    open: u32,
    urgent: Vec<Value>,
) -> Result<Value, String> {
    from_quick(&webview)?;
    crate::bridge::guard_app(&app, &webview)?;
    if let Some(t) = app.tray_by_id("main") {
        let _ = t.set_title(if open > 0 {
            Some(open.min(99).to_string())
        } else {
            None
        });
        let _ = t.set_tooltip(Some(if open > 0 {
            format!("GTM Engineers · {open} for today")
        } else {
            "GTM Engineers".into()
        }));
    }
    let Some(q) = app.try_state::<Quick>() else {
        return Ok(json!({ "ok": true }));
    };
    let mut shown = 0;
    let mut fresh = vec![];
    if let Ok(mut seen) = q.notified.lock() {
        for u in urgent.iter().take(5) {
            let id = clean(u["id"].as_str().unwrap_or_default(), 80);
            if id.is_empty() || seen.contains(&id) {
                continue;
            }
            seen.insert(id.clone());
            fresh.push((
                id,
                clean(u["title"].as_str().unwrap_or_default(), 120),
                clean(u["body"].as_str().unwrap_or_default(), 240),
            ));
        }
        if !fresh.is_empty() {
            let mut cfg = crate::tray::config(&app);
            let mut list: Vec<String> = seen.iter().cloned().collect();
            list.sort();
            let keep = list.len().saturating_sub(300);
            cfg["notified"] = json!(list[keep..]);
            crate::tray::write_config(&app, &cfg);
        }
    }
    // Only while the panel isn't open: it already shows them.
    let open_now = app
        .get_webview_window(LABEL)
        .is_some_and(|w| w.is_visible().unwrap_or(false));
    if !open_now {
        use tauri_plugin_notification::NotificationExt;
        for (id, title, body) in fresh {
            // The card's id rides along, so a click opens that card (main.rs on_action → on_notification_action).
            if app
                .notification()
                .builder()
                .title(title)
                .body(body)
                .extra("card", &id)
                .show()
                .is_ok()
            {
                shown += 1;
                if let Ok(mut l) = q.last.lock() {
                    *l = Some((id, Instant::now()));
                }
            }
        }
    }
    Ok(json!({ "ok": true, "notified": shown }))
}

/// Open the main window at an agent (and one of its panels), or on Chief of staff's chat with a message to send.
#[tauri::command]
pub fn desk_open_main(
    app: AppHandle,
    webview: Webview,
    agent: String,
    panel: Option<String>,
    params: Option<Value>,
    ask: Option<String>,
    attach: Option<bool>,
) -> Result<Value, String> {
    from_quick(&webview)?;
    crate::bridge::guard_app(&app, &webview)?;
    if !AGENTS.contains(&agent.as_str()) {
        return Err("Unknown agent".into());
    }
    let word = |s: &str| {
        !s.is_empty()
            && s.len() <= 120
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_:.".contains(c))
    };
    let panel = panel.filter(|p| word(p));
    let params: serde_json::Map<String, Value> = params
        .and_then(|p| p.as_object().cloned())
        .map(|m| {
            m.into_iter()
                .filter_map(|(k, v)| {
                    let v = match v {
                        Value::String(s) => s,
                        Value::Number(n) => n.to_string(),
                        Value::Bool(b) => b.to_string(),
                        _ => return None,
                    };
                    (word(&k) && v.len() <= 200).then(|| (k, Value::String(clean(&v, 200))))
                })
                .take(8)
                .collect()
        })
        .unwrap_or_default();
    let ask = ask.map(|a| clean(a.trim(), 4000)).filter(|a| !a.is_empty());
    let detail = json!({ "agent": agent, "panel": panel, "params": params, "ask": ask, "attach": attach.unwrap_or(false) });
    hide(&app);
    crate::tray::show(&app);
    if let Some(w) = app.get_webview_window("main") {
        // The detail goes in as JSON, never as code.
        let _ = w.eval(format!(
            "window.dispatchEvent(new CustomEvent('gtm:open', {{ detail: {detail} }}))"
        ));
    }
    Ok(json!({ "ok": true }))
}

/// Escape on the panel.
#[tauri::command]
pub fn desk_quick_hide(app: AppHandle, webview: Webview) -> Result<Value, String> {
    from_quick(&webview)?;
    hide(&app);
    Ok(json!({ "ok": true }))
}

/// For the smoke check (GTM_SMOKE_QUICK): is the panel showing, what does it say (first words), which items were
/// notified and which notification is the last one.
pub fn smoke_state(app: &AppHandle) -> (bool, String, Vec<String>, Option<String>) {
    let w = app.get_webview_window(LABEL);
    let visible = w.as_ref().is_some_and(|w| w.is_visible().unwrap_or(false));
    let text = w
        .and_then(|w| w.url().ok())
        .and_then(|u| u.fragment().map(urlencoding_decode))
        .unwrap_or_default();
    let (notified, last) = app
        .try_state::<Quick>()
        .map(|q| {
            let mut n: Vec<String> = q
                .notified
                .lock()
                .map(|s| s.iter().cloned().collect())
                .unwrap_or_default();
            n.sort();
            (
                n,
                q.last
                    .lock()
                    .ok()
                    .and_then(|l| l.as_ref().map(|x| x.0.clone())),
            )
        })
        .unwrap_or_default();
    (visible, text, notified, last)
}
/// The smoke check asks the panel page to put its first words (and the card it was asked to open) in its address.
pub fn smoke_read(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.eval("history.replaceState(null, '', '#' + encodeURIComponent('FOCUS: ' + ((document.activeElement && document.activeElement !== document.body && document.activeElement.innerText) || '-').slice(0, 60) + ' | ' + document.body.innerText.replace(/\\s+/g, ' ').slice(0, 300)))");
    }
}
fn urlencoding_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
#[path = "quick_regressions_test.rs"]
mod regressions_test;
