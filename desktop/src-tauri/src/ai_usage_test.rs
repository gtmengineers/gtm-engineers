//!: Claude Code saying "Third-party apps now draw from your extra usage" (or out of credits, or its
//! plan limit) sends a `notice` event, so the chat shows the plain card about the person's own Claude account. Fake
//! CLIs (shell scripts); no AI.
use super::*;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "gtm-usage-{name}-{}-{:x}",
        std::process::id(),
        rand_u64()
    ));
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

/// A fake Claude Code that takes the settings, then answers the message with `lines` (and `err` on stderr).
#[cfg(unix)]
fn fake_claude(d: &Path, lines: &[&str], err: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let ok = r#"echo "{\"type\":\"control_response\",\"response\":{\"subtype\":\"success\",\"request_id\":\"$id\",\"response\":{}}}""#;
    let say: String = lines
        .iter()
        .map(|l| format!("      echo '{l}'\n"))
        .collect();
    let script = format!(
        r#"#!/bin/sh
while IFS= read -r line; do
  case "$line" in
    *'"control_request"'*)
      id=$(printf '%s' "$line" | sed -n 's/.*"request_id":"\([^"]*\)".*/\1/p')
      {ok};;
    *'"type":"user"'*)
      echo '{err}' >&2
{say}      exit 0;;
  esac
done
"#
    );
    let bins = d.join("bin");
    std::fs::create_dir_all(&bins).expect("bin");
    let f = bins.join("claude");
    std::fs::write(&f, script).expect("fake");
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    f
}

fn run() -> AgentRun {
    AgentRun {
        run: format!("usage-{:x}", rand_u64()),
        system: "s".into(),
        prompt: "What needs me today?".into(),
        fresh_prompt: String::new(),
        resume: None,
        mcp_url: "http://127.0.0.1:9/mcp".into(),
        mcp_token: "x".repeat(24),
        cap: Duration::from_secs(30),
        kind: "everyday".into(),
        choice: "claude:sonnet".into(),
    }
}

/// The run's events, and how it ended.
async fn go(bin: &Path, work: &Path) -> (Outcome, Vec<Value>) {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Value>();
    let o = tokio::time::timeout(
        Duration::from_secs(30),
        claude_run(
            bin,
            "",
            work,
            &run(),
            "sonnet",
            Arc::new(Stop::default()),
            &tx,
        ),
    )
    .await
    .expect("the run ended");
    let mut ev = vec![];
    while let Ok(v) = rx.try_recv() {
        ev.push(v);
    }
    (o, ev)
}

fn notices(ev: &[Value]) -> Vec<String> {
    ev.iter()
        .filter(|e| e["event"] == "notice")
        .map(|e| e["data"]["usage"].as_str().unwrap_or("").to_owned())
        .collect()
}

#[test]
fn usage_wordings_are_read_and_ordinary_answers_are_not() {
    assert_eq!(
        usage_notice("Third-party apps now draw from your extra usage"),
        Some("extra_usage")
    );
    assert_eq!(
        usage_notice("Credit balance is too low"),
        Some("extra_usage")
    );
    assert_eq!(
        usage_notice("Claude AI usage limit reached|1767225600"),
        Some("limit")
    );
    assert_eq!(
        usage_notice("You’ve hit your limit · resets 3pm"),
        Some("limit")
    );
    assert_eq!(usage_notice("Your keyword usage is up 12%"), None);
    assert_eq!(usage_notice("You've hit your usage limit (Codex)"), None);
}

/// The extra-usage line comes as its own message from Claude Code; the answer still comes. One notice, then the
/// answer; a tool result that quotes the words doesn't count.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn extra_usage_line_sends_one_notice_and_the_answer_still_comes() {
    let _one = WARM_TESTS.lock().await;
    let d = temp("extra");
    let bin = fake_claude(
        &d,
        &[
            r#"{"type":"system","subtype":"init","session_id":"sess-u"}"#,
            r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"a page: Third-party apps now draw from your extra usage"}]}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Third-party apps now draw from your extra usage."}]}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Third-party apps now draw from your extra usage."}]}}"#,
            r#"{"type":"result","subtype":"success","is_error":false,"result":"Here is today.","session_id":"sess-u"}"#,
        ],
        "",
    );
    let (o, ev) = go(&bin, &d).await;
    assert!(
        matches!(&o, Outcome::Done { text } if text == "Here is today."),
        "{o:?}"
    );
    assert_eq!(notices(&ev), vec!["extra_usage"], "one notice: {ev:?}");
    release_warm();
    let _ = std::fs::remove_dir_all(&d);
}

/// Said only on stderr: read at the end, still one notice.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn extra_usage_on_stderr_sends_a_notice() {
    let _one = WARM_TESTS.lock().await;
    let d = temp("stderr");
    let bin = fake_claude(
        &d,
        &[
            r#"{"type":"system","subtype":"init","session_id":"sess-e"}"#,
            r#"{"type":"result","subtype":"success","is_error":false,"result":"Done.","session_id":"sess-e"}"#,
        ],
        "Third-party apps now draw from your extra usage",
    );
    let (_, ev) = go(&bin, &d).await;
    assert_eq!(notices(&ev), vec!["extra_usage"], "{ev:?}");
    // An ordinary answer: no notice.
    let d2 = temp("plain");
    let bin2 = fake_claude(
        &d2,
        &[
            r#"{"type":"system","subtype":"init","session_id":"sess-p"}"#,
            r#"{"type":"result","subtype":"success","is_error":false,"result":"Your usage of keywords is up.","session_id":"sess-p"}"#,
        ],
        "",
    );
    let (_, ev2) = go(&bin2, &d2).await;
    assert!(notices(&ev2).is_empty(), "{ev2:?}");
    release_warm();
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_dir_all(&d2);
}
