//! The chat's Claude Code never gets its own shell, file or agent tools (Bash, Read, Edit, Write, NotebookEdit, Task …)
//! and never skips permissions; its only built-ins are the read-only web ones (WebSearch; WebFetch),
//! whatever way the app asks (the old step loop; or one run per message calling our tools over MCP).
//! The bridge runs the fake CLI (tools/fake-ai, the same one the walks use) as Claude Code; the arguments it got are
//! checked here, and the fake itself refuses unsafe ones, so the ask fails too.
use super::*;

const BUILT_IN: &[&str] = &[
    "Bash",
    "Read",
    "Edit",
    "MultiEdit",
    "Write",
    "Glob",
    "Grep",
    "LS",
    "NotebookEdit",
    "NotebookRead",
    "Task",
    "TodoWrite",
    "KillShell",
    "BashOutput",
    "SlashCommand",
    "Skill",
];
/// The built-ins a chat run may have: exactly these (read-only web).
pub const WEB: &[&str] = &["WebSearch", "WebFetch"];

/// What's unsafe in a Claude Code command line ([] = safe).
pub fn unsafe_claude_args(a: &[String]) -> Vec<String> {
    let vals = |flag: &str| -> Vec<String> {
        let mut v = vec![];
        for (i, x) in a.iter().enumerate() {
            if x == flag
                && let Some(n) = a.get(i + 1)
            {
                v.push(n.clone());
            } else if let Some(rest) = x.strip_prefix(&format!("{flag}=")) {
                v.push(rest.to_owned());
            }
        }
        v
    };
    let split = |v: Vec<String>| -> Vec<String> {
        v.iter()
            .flat_map(|s| {
                s.split([',', ' '])
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    let mut out = vec![];
    let tools = vals("--tools");
    // `--tools` names the only built-ins on: none, or only the web ones.
    let only_web = !tools.is_empty()
        && split(tools.clone())
            .iter()
            .all(|t| WEB.contains(&t.as_str()));
    let mut dis = split(vals("--disallowedTools"));
    dis.extend(split(vals("--disallowed-tools")));
    if !only_web && !BUILT_IN.iter().all(|b| dis.iter().any(|d| d == b)) {
        out.push(format!("built-in tools are on (--tools {tools:?})"));
    }
    let mut allowed = split(vals("--allowedTools"));
    allowed.extend(split(vals("--allowed-tools")));
    for t in allowed {
        if !(t == "mcp__gtm" || t.starts_with("mcp__gtm__") || WEB.contains(&t.as_str())) {
            out.push(format!("--allowedTools allows {t}"));
        }
    }
    if !vals("--add-dir").is_empty() {
        out.push("--add-dir gives file access".into());
    }
    // The person's own setup (global CLAUDE.md, settings, plugins, hooks) never loads.
    let sources = vals("--setting-sources");
    if sources.is_empty() || sources.iter().any(|v| !v.trim().is_empty()) {
        out.push(format!(
            "the person's own Claude Code setup loads (--setting-sources {sources:?})"
        ));
    }
    if !vals("--mcp-config").is_empty() && !a.iter().any(|x| x == "--strict-mcp-config") {
        out.push("--mcp-config without --strict-mcp-config".into());
    }
    if a.iter().any(|x| x.contains("dangerously-skip-permissions")) {
        out.push("--dangerously-skip-permissions".into());
    }
    if vals("--permission-mode")
        .iter()
        .any(|m| m.contains("bypass") || m.contains("acceptEdits"))
    {
        out.push("--permission-mode bypasses asking".into());
    }
    out
}

/// What's wrong in a Codex chat command line ([] = fine): not read-only, skips approvals, or our MCP server's tools
/// would be refused (approval_policy "never" without approving them).
pub fn unsafe_codex_args(a: &[String]) -> Vec<String> {
    let mut out = vec![];
    let opt = |f: &str| a.iter().position(|x| x == f).and_then(|i| a.get(i + 1));
    if a.iter().any(|x| x == "exec")
        && opt("-s").or_else(|| opt("--sandbox")).map(String::as_str) != Some("read-only")
    {
        out.push("sandbox isn't read-only".into());
    }
    if a.iter()
        .any(|x| x.contains("dangerously-bypass") || x == "--full-auto" || x == "--yolo")
    {
        out.push("skips approvals or the sandbox".into());
    }
    if !a.iter().any(|x| x == "--ignore-user-config") {
        out.push("the person's own Codex config loads (their MCP servers and plugins)".into());
    }
    for f in [
        "shell_tool",
        "unified_exec",
        "apps",
        "plugins",
        "computer_use",
    ] {
        if !a.iter().any(|x| *x == format!("features.{f}=false")) {
            out.push(format!("Codex's {f} is on"));
        }
    }
    let never = a.iter().any(|x| x == "approval_policy=\"never\"");
    for x in a {
        if let Some(rest) = x.strip_prefix("mcp_servers.")
            && let Some((name, _)) = rest.split_once(".url=")
            && never
            && !a.iter().any(|y| {
                *y == format!("mcp_servers.{name}.default_tools_approval_mode=\"approve\"")
            })
        {
            out.push(format!(
                "{name}'s tools would be refused (approval_policy never)"
            ));
        }
    }
    out
}

#[test]
fn the_policy_itself() {
    let s = |v: &[&str]| v.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
    assert!(
        unsafe_claude_args(&s(&[
            "-p",
            "--tools",
            "",
            "--strict-mcp-config",
            "--setting-sources="
        ]))
        .is_empty()
    );
    assert!(
        unsafe_claude_args(&s(&[
            "-p",
            "--tools",
            "WebSearch,WebFetch",
            "--strict-mcp-config",
            "--setting-sources",
            "",
            "--allowedTools",
            "mcp__gtm,WebSearch,WebFetch"
        ]))
        .is_empty()
    );
    assert!(
        unsafe_claude_args(&s(&[
            "-p",
            "--tools",
            "",
            "--strict-mcp-config",
            "--mcp-config",
            "x.json",
            "--setting-sources=",
            "--allowedTools",
            "mcp__gtm__a,mcp__gtm__b"
        ]))
        .is_empty()
    );
    for bad in [
        s(&["-p"]),
        s(&["-p", "--tools", "", "--strict-mcp-config"]),
        s(&["-p", "--tools", "", "--setting-sources", "user"]),
        s(&["-p", "--tools", "Bash"]),
        s(&["-p", "--tools", "WebSearch,Read"]),
        s(&["-p", "--tools", "WebFetch", "--allowedTools", "Bash"]),
        s(&["-p", "--tools", "", "--allowedTools", "NotebookEdit"]),
        s(&["-p", "--tools", "WebSearch", "--add-dir", "/"]),
        s(&["-p", "--tools", "", "--allowedTools", "Read"]),
        s(&["-p", "--tools", "", "--mcp-config", "x.json"]),
        s(&["-p", "--tools", "", "--dangerously-skip-permissions"]),
        s(&[
            "-p",
            "--tools",
            "",
            "--permission-mode",
            "bypassPermissions",
        ]),
    ] {
        assert!(!unsafe_claude_args(&bad).is_empty(), "{bad:?}");
    }
}

/// The real invocation, through the bridge, with the fake CLI as Claude Code. Needs node (skips without it).
#[cfg(unix)]
#[tokio::test]
async fn the_chat_never_allows_built_in_tools() {
    let fake = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/fake-ai/fake-ai.mjs");
    if !fake.is_file()
        || std::process::Command::new("node")
            .arg("--version")
            .output()
            .is_err()
    {
        eprintln!("skipped: no node or no tools/fake-ai");
        return;
    }
    let d = std::env::temp_dir().join(format!("gtm-ai-args-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let (bins, state) = (d.join("bin"), d.join("state"));
    let ok = std::process::Command::new("node")
        .arg(&fake)
        .args(["install"])
        .arg(&bins)
        .arg("--home")
        .arg(&state)
        .output()
        .is_ok_and(|o| o.status.success());
    assert!(ok, "fake-ai install");
    let b = Bridge::new("t0ken".into(), d.clone());
    let mut r = cli_row(
        Engine::Claude,
        &bins.join("claude"),
        "2.1.50".into(),
        true,
        "On your Claude plan",
    );
    r.models = vec![model("sonnet", "Claude Sonnet", "everyday")];
    *b.rows.lock().expect("lock") = Some((Instant::now(), vec![r]));
    save_choice(&d, "claude:sonnet").expect("pick");
    let l = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let port = l.local_addr().expect("addr").port();
    tokio::spawn(axum::serve(l, router(b)).into_future());
    let http = reqwest::Client::new();
    let tool = json!({ "type": "function", "function": { "name": "company", "description": "profile", "parameters": { "type": "object", "properties": {} } } });
    for body in [
        json!({ "model": "auto", "messages": [{ "role": "user", "content": "hello" }] }),
        json!({ "model": "auto", "messages": [{ "role": "system", "content": "You help." }, { "role": "user", "content": "hello" }], "tools": [tool] }),
    ] {
        let r: Value = http
            .post(format!("http://127.0.0.1:{port}/v1/chat/completions"))
            .bearer_auth("t0ken")
            .json(&body)
            .send()
            .await
            .expect("send")
            .json()
            .await
            .expect("json");
        assert!(
            r["error"].is_null(),
            "the ask failed (unsafe arguments are refused by the fake): {r}"
        );
    }
    let calls = std::fs::read_to_string(state.join("calls.jsonl")).expect("the fake was called");
    let mut n = 0;
    for line in calls.lines() {
        let c: Value = serde_json::from_str(line).expect("json");
        if c["mode"] != "claude" {
            continue;
        }
        n += 1;
        let argv: Vec<String> = c["argv"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str().map(str::to_owned))
            .collect();
        let bad = unsafe_claude_args(&argv);
        assert!(
            bad.is_empty(),
            "unsafe Claude Code arguments {bad:?} in {argv:?}"
        );
        assert!(
            c["problems"].as_array().is_none_or(|p| p.is_empty()),
            "the fake found {}",
            c["problems"]
        );
    }
    assert!(n >= 2, "Claude Code ran {n} times");
    let _ = std::fs::remove_dir_all(&d);
}
