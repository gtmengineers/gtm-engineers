//! Regression tests for the menu bar panel's notifications.
//!
//! `desk_quick_report` needs the real Tauri app (Wry runtime) and the notification plugin, which tests can't start, so
//! this reads its source: the order of "remember as notified" and "the notification showed" is the bug.

/// The body of `desk_quick_report`.
fn report_fn() -> &'static str {
    let src = include_str!("quick.rs");
    let at = src
        .find("pub fn desk_quick_report(")
        .expect("desk_quick_report");
    let end = src[at..].find("\n}\n").expect("its end") + at;
    &src[at..end]
}

// a desktop notification that failed was recorded as delivered and never retried. A card's id may be marked
// notified (in memory and in the saved "notified" list) only after its notification showed, so a failed one is tried
// again on the next report.
#[test]
#[ignore = "open: quick.rs:316 marks the id seen (and saves it) before .show(); a failed notification is never retried"]
fn failed_notification_is_not_marked_delivered() {
    let f = report_fn();
    let show = f.find(".show()").expect("the notification is shown");
    let marked = f.find("seen.insert(").expect("ids are remembered");
    let saved = f.find("cfg[\"notified\"]").expect("the list is saved");
    assert!(
        marked > show,
        "the id is marked notified before its notification showed (a failure is never retried)"
    );
    assert!(
        saved > show,
        "the notified list is saved before the notification showed"
    );
}
