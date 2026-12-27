//! Claude Code gets the message only after it took this chat's instructions and the app's tools
//! (a refusal is a failed turn: the process group is stopped and no warm one is started off it), and a sign-in or
//! another account never reuses a warm Claude Code started under the old one. Fake CLIs (shell scripts); no AI.
use super::*;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "gtm-warm-{name}-{}-{:x}",
        std::process::id(),
        rand_u64()
    ));
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

/// A fake Claude Code: answers the settings (`init` / `mcp` lines override the answer to those two), notes a message
/// that reaches it, and answers it saying which account it started under.
#[cfg(unix)]
fn fake_claude(d: &Path, init: &str, mcp: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let ok = r#"echo "{\"type\":\"control_response\",\"response\":{\"subtype\":\"success\",\"request_id\":\"$id\",\"response\":{}}}""#;
    let init = if init.is_empty() { ok } else { init };
    let mcp = if mcp.is_empty() { ok } else { mcp };
    let script = format!(
        r#"#!/bin/sh
D='{d}'
if [ "$1" = "auth" ] && [ "$2" = "status" ]; then echo "{{\"loggedIn\":true,\"authMethod\":\"claude.ai\",\"email\":\"$(cat "$D/account")@example.com\"}}"; exit 0; fi
if [ "$1" = "auth" ] && [ "$2" = "login" ]; then echo B > "$D/account"; exit 0; fi
ACC=$(cat "$D/account" 2>/dev/null)
sleep 300 >/dev/null 2>&1 &
echo $! > "$D/h.$$"
while IFS= read -r line; do
  case "$line" in
    *'"control_request"'*)
      id=$(printf '%s' "$line" | sed -n 's/.*"request_id":"\([^"]*\)".*/\1/p')
      case "$line" in
        *'"subtype":"initialize"'*) cat "$D/h.$$" > "$D/run-helper.pid"; {init};;
        *'"subtype":"mcp_set_servers"'*) {mcp};;
        *) {ok};;
      esac;;
    *'"type":"user"'*)
      touch "$D/user.seen"
      echo '{{"type":"system","subtype":"init","session_id":"sess-1"}}'
      echo "{{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"answered by $ACC\",\"session_id\":\"sess-1\"}}"
      kill $(cat "$D/h.$$") 2>/dev/null
      exit 0;;
  esac
done
"#,
        d = d.display()
    );
    let bins = d.join("bin");
    std::fs::create_dir_all(&bins).expect("bin");
    let f = bins.join("claude");
    std::fs::write(&f, script).expect("fake");
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    f
}

fn run(prompt: &str, resume: Option<&str>) -> AgentRun {
    AgentRun {
        run: format!("warm-{:x}", rand_u64()),
        system: "COMPANY RULES: never name a competitor.".into(),
        prompt: prompt.into(),
        fresh_prompt: String::new(),
        resume: resume.map(|s| ("claude".to_owned(), s.to_owned())),
        mcp_url: "http://127.0.0.1:9/mcp".into(),
        mcp_token: "x".repeat(24),
        cap: Duration::from_secs(30),
        kind: "everyday".into(),
        choice: "claude:sonnet".into(),
    }
}

async fn go(bin: &Path, account: &str, work: &Path, r: &AgentRun) -> Outcome {
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<Value>();
    tokio::time::timeout(
        Duration::from_secs(30),
        claude_run(
            bin,
            account,
            work,
            r,
            "sonnet",
            Arc::new(Stop::default()),
            &tx,
        ),
    )
    .await
    .expect("the run ended")
}

#[cfg(unix)]
fn alive(pid_file: &Path) -> bool {
    let Ok(pid) = std::fs::read_to_string(pid_file) else {
        return false;
    };
    std::process::Command::new("/bin/kill")
        .args(["-0", pid.trim()])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(unix)]
fn warm_for(dir: &Path, resume: bool) -> bool {
    WARM.lock()
        .expect("warm")
        .iter()
        .any(|w| w.key.dir.starts_with(dir) && w.key.resume.is_some() == resume)
}

/// Initialize refused (the company's instructions) or the app's MCP server refused: a failed turn, the message never
/// reaches Claude Code, its process group is stopped, and no warm one is started off that run's session.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn refused_settings_never_send_the_message() {
    let _one = WARM_TESTS.lock().await;
    let refuse_init = r#"echo "{\"type\":\"control_response\",\"response\":{\"subtype\":\"error\",\"request_id\":\"$id\",\"error\":\"systemPrompt rejected\"}}""#;
    let refuse_mcp = r#"echo "{\"type\":\"control_response\",\"response\":{\"subtype\":\"success\",\"request_id\":\"$id\",\"response\":{\"added\":[],\"errors\":{\"gtm\":\"connection refused\"}}}}""#;
    for (what, init, mcp) in [("initialize", refuse_init, ""), ("mcp", "", refuse_mcp)] {
        let d = temp(what);
        std::fs::write(d.join("account"), "A").expect("account");
        let bin = fake_claude(&d, init, mcp);
        let out = go(
            &bin,
            "acct",
            &d,
            &run("What needs me today?", Some("sess-0")),
        )
        .await;
        let Outcome::Failed { message, .. } = &out else {
            panic!("{what}: a refused setting still gave an answer: {out:?}");
        };
        assert!(message.contains("wasn't sent"), "{what}: {message}");
        assert!(
            !d.join("user.seen").exists(),
            "{what}: the message reached Claude Code without its settings"
        );
        assert!(
            !warm_for(&d, true),
            "{what}: a warm one was started off the failed run's session"
        );
        forget_warm();
        let _ = std::fs::remove_dir_all(&d);
    }

    // Taken: the message goes, after the settings.
    let d = temp("ok");
    std::fs::write(d.join("account"), "A").expect("account");
    let bin = fake_claude(&d, "", "");
    let out = go(&bin, "acct", &d, &run("hello", None)).await;
    assert!(
        matches!(&out, Outcome::Done { text } if text == "answered by A"),
        "{out:?}"
    );
    assert!(d.join("user.seen").exists());
    forget_warm();
    let _ = std::fs::remove_dir_all(&d);
}

/// The process group of a run whose settings were refused is stopped (the CLI and what it started).
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_run_is_stopped_with_its_group() {
    let _one = WARM_TESTS.lock().await;
    let d = temp("group");
    std::fs::write(d.join("account"), "A").expect("account");
    let refuse_init = r#"echo "{\"type\":\"control_response\",\"response\":{\"subtype\":\"error\",\"request_id\":\"$id\",\"error\":\"no\"}}""#;
    let bin = fake_claude(&d, refuse_init, "");
    let out = go(&bin, "acct", &d, &run("hi", None)).await;
    assert!(matches!(out, Outcome::Failed { .. }), "{out:?}");
    // The helper of the process that got the settings (a new-chat warm one has its own, untouched here).
    assert!(
        d.join("run-helper.pid").exists(),
        "the run's Claude Code got its settings"
    );
    tokio::time::sleep(Duration::from_millis(300)).await;
    let still = alive(&d.join("run-helper.pid"));
    forget_warm();
    assert!(
        !still,
        "a helper of the refused Claude Code is still running"
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// Two accounts: a sign-in throws away the warm Claude Code started under the old account, and a list that says
/// another account never gets a warm one of the old.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn switching_accounts_never_uses_the_old_warm_one() {
    let _one = WARM_TESTS.lock().await;
    let d = temp("accounts");
    std::fs::write(d.join("account"), "A").expect("account");
    let bin = fake_claude(&d, "", "");
    let a = status_claude(&bin).await.account;
    assert!(!a.is_empty(), "the account is read from auth status");

    let out = go(&bin, &a, &d, &run("hello", None)).await;
    assert!(
        matches!(&out, Outcome::Done { text } if text == "answered by A"),
        "{out:?}"
    );
    // The new-chat one is now warm, started under A.
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(warm_for(&d, false), "a new-chat one is kept warm");

    // 1. Signed in again, to B (the list not read again yet, as after the tray's Sign in).
    assert!(
        sign_in_wait_with(Engine::Claude, &bin)
            .await
            .expect("login")
    );
    assert_eq!(
        std::fs::read_to_string(d.join("account"))
            .expect("acc")
            .trim(),
        "B"
    );
    let out = go(&bin, &a, &d, &run("hello again", None)).await;
    assert!(
        matches!(&out, Outcome::Done { text } if text == "answered by B"),
        "after signing in to B, a warm Claude Code of A answered: {out:?}"
    );
    tokio::time::sleep(Duration::from_millis(500)).await;

    // 2. Another account outside the app (C), seen when the list is read again: the warm one (B's) isn't used.
    std::fs::write(d.join("account"), "C").expect("account");
    let c = status_claude(&bin).await.account;
    assert_ne!(c, a);
    let out = go(&bin, &c, &d, &run("and again", None)).await;
    assert!(
        matches!(&out, Outcome::Done { text } if text == "answered by C"),
        "with account C, a warm Claude Code of another account answered: {out:?}"
    );
    forget_warm();
    let _ = std::fs::remove_dir_all(&d);
}
