//! While the computer sleeps, nothing runs: the desktop app says so afterwards. A minute tick compares the wall
//! clock; a jump of more than 5 minutes is a sleep. `GET /api/desktop/asleep` gives the last one if it ended in the
//! last 12 hours. On the desktop (`GTM_RUN_MODE=desktop`) it answers `{ desktop: true }`, plus `from`/`to` (ISO) for a
//! recent sleep; anywhere else `{}`, so the web hides its "Make your agents work 24/7" rows (Book a call) on servers.
//! Debug builds only: `GTM_FAKE_SLEEP=1` pretends the laptop slept from 7 hours ago until 1 minute ago (screen checks).
use axum::Json;
use serde_json::{Value, json};
use std::sync::Mutex;

const GAP_MS: i64 = 5 * 60_000;
const SHOW_MS: i64 = 12 * 3_600_000;
static LAST: Mutex<Option<(i64, i64)>> = Mutex::new(None);

fn desktop() -> bool {
    std::env::var("GTM_RUN_MODE").is_ok_and(|v| v == "desktop")
}

/// One tick: `prev` is the last tick's wall-clock time; a sleep is kept when the jump is too big.
pub fn tick(prev: i64, now: i64) {
    if now - prev > GAP_MS
        && let Ok(mut l) = LAST.lock()
    {
        *l = Some((prev, now));
    }
}

/// Watch for sleeps, once a minute (the desktop only).
pub fn watch() {
    static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !desktop() || ON.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    tokio::spawn(async {
        let mut prev = chrono::Utc::now().timestamp_millis();
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
            let now = chrono::Utc::now().timestamp_millis();
            tick(prev, now);
            prev = now;
        }
    });
}

pub fn last(now: i64) -> Value {
    let iso = |ms: i64| {
        chrono::DateTime::from_timestamp_millis(ms)
            .map(|d| d.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
    };
    match LAST.lock().ok().and_then(|l| *l) {
        Some((from, to)) if now - to < SHOW_MS => {
            json!({ "desktop": true, "from": iso(from), "to": iso(to) })
        }
        _ => json!({ "desktop": true }),
    }
}

/// The answer: `{}` off the desktop, else `{ desktop: true }` and the last sleep.
pub fn answer(on_desktop: bool, now: i64) -> Value {
    if on_desktop { last(now) } else { json!({}) }
}

pub async fn get() -> Json<Value> {
    let now = chrono::Utc::now().timestamp_millis();
    #[cfg(debug_assertions)]
    if desktop()
        && std::env::var("GTM_FAKE_SLEEP").is_ok_and(|v| v == "1")
        && LAST.lock().ok().is_some_and(|l| l.is_none())
    {
        tick(now - 7 * 3_600_000, now - 60_000);
    }
    let mut a = answer(desktop(), now);
    // After a restore: nothing goes out yet, and the screen says so with Try again.
    if gtm_db::paused::on() {
        a["paused"] = json!(true);
    }
    Json(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_big_clock_jump_is_a_sleep_and_shows_for_12_hours() {
        let t = 1_766_300_000_000;
        tick(t, t + 60_000);
        assert_eq!(
            last(t + 60_000),
            json!({ "desktop": true }),
            "a normal minute"
        );
        tick(t, t + 7 * 3_600_000);
        let v = last(t + 7 * 3_600_000 + 1000);
        assert_eq!(v["desktop"], json!(true), "{v}");
        assert!(v["from"].is_string() && v["to"].is_string(), "{v}");
        assert_eq!(
            last(t + 20 * 3_600_000),
            json!({ "desktop": true }),
            "gone after 12 hours"
        );
    }

    #[test]
    fn off_the_desktop_it_says_nothing() {
        assert_eq!(answer(false, 1_766_300_000_000), json!({}));
        assert_eq!(answer(true, 1_766_300_000_000)["desktop"], json!(true));
    }
}
