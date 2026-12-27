//! Chat runs start Claude Code without the person's own setup: their global CLAUDE.md,
//! a CLAUDE.md in a folder above the app's, and Claude Code's auto-memory never reach the model. The real Claude Code
//! runs against a stand-in for the model's API on 127.0.0.1 (a fake key; nothing leaves this computer), with a fake
//! HOME holding marker files; the request it sends is read back. The same run with the person's setup on shows the
//! markers do arrive then (so the test can see a leak). Skipped when Claude Code isn't installed.
use super::*;
use std::io::{Read, Write};

const HOME_MD: &str = "MARKER-HOME-CLAUDE-MD-4417";
const PARENT_MD: &str = "MARKER-PARENT-CLAUDE-MD-4418";
const AUTO_MEMORY: &str = "MARKER-AUTO-MEMORY-4419";

/// A stand-in for the model's API: every request's body is kept; each gets a one-word answer.
fn stub_api() -> (String, Arc<Mutex<String>>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let url = format!("http://127.0.0.1:{}", l.local_addr().expect("addr").port());
    let seen = Arc::new(Mutex::new(String::new()));
    let keep = seen.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            let keep = keep.clone();
            std::thread::spawn(move || {
                let mut buf = vec![];
                let mut chunk = [0u8; 65536];
                let body_at = loop {
                    let Ok(n) = s.read(&mut chunk) else { return };
                    if n == 0 {
                        return;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                    if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        break i + 4;
                    }
                };
                let head = String::from_utf8_lossy(&buf[..body_at]).to_lowercase();
                let len = head
                    .lines()
                    .find_map(|l| l.strip_prefix("content-length:"))
                    .and_then(|v| v.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                while buf.len() < body_at + len {
                    let Ok(n) = s.read(&mut chunk) else { break };
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                }
                if let Ok(mut k) = keep.lock() {
                    k.push_str(&String::from_utf8_lossy(&buf[body_at..]));
                    k.push('\n');
                }
                let answer = r#"{"id":"msg_1","type":"message","role":"assistant","model":"claude-sonnet-4-5","content":[{"type":"text","text":"ok"}],"stop_reason":"end_turn","stop_sequence":null,"usage":{"input_tokens":1,"output_tokens":1}}"#;
                let _ = write!(
                    s,
                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}",
                    answer.len()
                );
            });
        }
    });
    (url, seen)
}

#[cfg(unix)]
#[tokio::test]
async fn personal_setup_never_reaches_the_prompt() {
    let Some(bin) = find(Engine::Claude) else {
        eprintln!("skipped: Claude Code isn't installed");
        return;
    };
    let root = std::env::temp_dir().join(format!(
        "gtm-privacy-{}-{:x}",
        std::process::id(),
        rand_u64()
    ));
    let home = root.join("home");
    let data = root.join("data");
    std::fs::create_dir_all(home.join(".claude")).expect("home");
    std::fs::write(
        home.join(".claude/CLAUDE.md"),
        format!("{HOME_MD}: the person's email is someone@example.com"),
    )
    .expect("home md");
    // A CLAUDE.md in a folder above the app's data folder.
    std::fs::write(root.join("CLAUDE.md"), PARENT_MD).expect("parent md");
    let dir = private_dir(&data.join("ai"), "claude");
    let real = std::fs::canonicalize(&dir).expect("real path");
    let key = real.to_string_lossy().replace(['/', '.'], "-");
    let mem = home.join(".claude/projects").join(key).join("memory");
    std::fs::create_dir_all(&mem).expect("memory dir");
    std::fs::write(mem.join("MEMORY.md"), AUTO_MEMORY).expect("memory");

    let (url, seen) = stub_api();
    let run = |personal: bool| {
        let (bin, dir, home, url, seen) = (
            bin.clone(),
            dir.clone(),
            home.clone(),
            url.clone(),
            seen.clone(),
        );
        async move {
            if let Ok(mut s) = seen.lock() {
                s.clear();
            }
            let mut c = if personal {
                command(&bin, &dir)
            } else {
                claude_command(&bin, &dir)
            };
            // Only this test's sign-in and HOME (none from a Claude Code session the test may run inside).
            for (k, _) in std::env::vars() {
                if (k.starts_with("CLAUDE_CODE_") && k != "CLAUDE_CODE_DISABLE_AUTO_MEMORY")
                    || k.starts_with("ANTHROPIC_")
                    || k == "CLAUDECODE"
                    || k == "CLAUDE_CONFIG_DIR"
                {
                    c.env_remove(&k);
                }
            }
            if personal {
                c.env_remove("CLAUDE_CODE_DISABLE_AUTO_MEMORY");
            }
            c.env("HOME", &home)
                .env("ANTHROPIC_API_KEY", "sk-ant-test-not-a-key")
                .env("ANTHROPIC_BASE_URL", &url);
            let mut args = claude_args(None);
            if personal {
                args.retain(|a| a != CLAUDE_NO_PERSONAL_SETUP);
            }
            c.args(args);
            let input = claude_input(
                "",
                "SYSTEM-FROM-THE-APP",
                "http://127.0.0.1:9/mcp",
                "t",
                "hello there",
            );
            let live = Live {
                cap: Duration::from_secs(120),
                ..Live::default()
            };
            let ran = run_live(c, input.as_bytes(), &live, |_| Line::Go)
                .await
                .expect("ran");
            let s = seen.lock().map(|s| s.clone()).unwrap_or_default();
            assert!(
                !s.is_empty(),
                "Claude Code never asked the model: {}\n{}",
                ran.err,
                ran.out
            );
            s
        }
    };
    // The person's setup on: the markers arrive (so a leak would be seen).
    let on = run(true).await;
    for m in [HOME_MD, PARENT_MD, AUTO_MEMORY] {
        assert!(
            on.contains(m),
            "control run: {m} should reach the model with the person's setup on"
        );
    }
    // A chat run: none of them; the app's own instructions and the message do.
    let chat = run(false).await;
    for m in [HOME_MD, PARENT_MD, AUTO_MEMORY, "someone@example.com"] {
        assert!(!chat.contains(m), "{m} reached the model in a chat run");
    }
    assert!(
        chat.contains("SYSTEM-FROM-THE-APP") && chat.contains("hello there"),
        "{chat}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_run_says_everything_per_message_on_stdin() {
    let input = claude_input("haiku", "sys", "http://127.0.0.1:5/mcp", "tok-1", "hi");
    let lines: Vec<Value> = input
        .lines()
        .map(|l| serde_json::from_str(l).expect("json"))
        .collect();
    let subs: Vec<&str> = lines
        .iter()
        .filter_map(|l| l["request"]["subtype"].as_str())
        .collect();
    assert_eq!(subs, ["initialize", "set_model", "mcp_set_servers"]);
    assert_eq!(lines[0]["request"]["systemPrompt"], "sys");
    assert_eq!(lines[1]["request"]["model"], "haiku");
    let gtm = &lines[2]["request"]["servers"]["gtm"];
    assert_eq!(gtm["url"], "http://127.0.0.1:5/mcp");
    assert_eq!(gtm["headers"]["Authorization"], "Bearer tok-1");
    assert_eq!(lines[3]["type"], "user");
    assert_eq!(lines[3]["message"]["content"][0]["text"], "hi");
    // No model picked: Claude Code's own default, no set_model.
    let none = claude_input("", "s", "u", "t", "p");
    assert!(!none.contains("set_model"));
}

/// A warm Claude Code is used once, for its own session only; a dead one is never handed out.
#[cfg(unix)]
#[tokio::test]
async fn a_warm_one_is_used_once_and_only_for_its_session() {
    let _one = WARM_TESTS.lock().await;
    let key = |r: Option<&str>| WarmKey {
        bin: PathBuf::from("/bin/cat"),
        dir: std::env::temp_dir(),
        resume: r.map(str::to_owned),
        account: String::new(),
    };
    let spawn = |k: &WarmKey, cmd: &str| Warm {
        key: k.clone(),
        child: spawn_piped({
            let mut c = tokio::process::Command::new("/bin/sh");
            c.args(["-c", cmd]);
            c
        })
        .expect("spawn"),
        born: Instant::now(),
    };
    let (a, b) = (key(Some("warm-test-a")), key(Some("warm-test-b")));
    WARM.lock().expect("lock").push(spawn(&a, "cat"));
    assert!(
        take_warm(&b).is_none(),
        "another chat's session is never used"
    );
    let got = take_warm(&a);
    assert!(got.is_some(), "its own session's warm one");
    assert!(take_warm(&a).is_none(), "used once");
    drop(got);
    // One that died while waiting isn't handed out.
    WARM.lock().expect("lock").push(spawn(&b, "exit 0"));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(take_warm(&b).is_none(), "a dead warm one");
}
