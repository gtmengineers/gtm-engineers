//! Regression tests for the AI bridge.
use super::*;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("gtm-reg-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

#[cfg(unix)]
fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let f = dir.join(name);
    std::fs::write(&f, format!("#!/bin/sh\n{body}\n")).expect("script");
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    f
}

fn claude_row(bin: PathBuf) -> Row {
    Row {
        engine: Engine::Claude,
        name: "Claude Code".into(),
        installed: true,
        signed_in: true,
        line: String::new(),
        version: "1.0.0".into(),
        models: vec![
            model("opus", "Claude Opus", "deep"),
            model("sonnet", "Claude Sonnet", "everyday"),
            model("haiku", "Claude Haiku", "quick"),
        ],
        bin: Some(bin),
        account: String::new(),
    }
}

// my question waited behind background AI writing (3 shared slots). With every background slot taken, a chat run
// must still start at once (it reaches the CLI) instead of waiting for a slot.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn chat_run_starts_while_background_work_holds_every_slot() {
    let _one = WARM_TESTS.lock().await;
    let d = temp("r82");
    let started = d.join("cli-started");
    let bin = script(
        &d,
        "claude",
        &format!(
            "touch '{}'\necho 'not logged in' >&2\nexit 1",
            started.display()
        ),
    );
    let b = Bridge::new("t".repeat(24), d.clone());
    *b.rows.lock().expect("rows") = Some((Instant::now(), vec![claude_row(bin)]));
    // Background work holds all of its slots (three long writing jobs).
    let _held = b.gate.clone().acquire_many_owned(3).await.expect("slots");
    let r = AgentRun {
        run: "r82".into(),
        system: "s".into(),
        prompt: "What needs me today?".into(),
        fresh_prompt: String::new(),
        resume: None,
        mcp_url: "http://127.0.0.1:9/mcp".into(),
        mcp_token: "x".repeat(24),
        cap: Duration::from_secs(30),
        kind: "everyday".into(),
        choice: "auto".into(),
    };
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel::<Value>();
    let out = tokio::time::timeout(
        Duration::from_secs(20),
        b.agent_inner(&r, Arc::new(Stop::default()), &tx),
    )
    .await;
    assert!(
        out.is_ok(),
        "the chat run waited behind background work (no answer in 20 s while 3 background slots were held)"
    );
    assert!(started.exists(), "the chat run never reached the CLI");
    let _ = std::fs::remove_dir_all(&d);
}

// "Which competitor should we target first and why?" went to Haiku at low effort: the word rule called it a quick
// lookup. On Auto it must be an everyday or deep job, so it never gets the quick model.
#[test]
#[ignore = "partly: on Auto, job_kind's LOOKUP rule (\"which …\" under 90 characters) still makes a judgment ask quick"]
fn auto_judgment_question_is_not_a_quick_job() {
    for ask in [
        "Which competitor should we target first and why?",
        "Who should we go after this quarter?",
        "Which channel should we spend more on?",
    ] {
        let kind = job_kind(ask);
        assert_ne!(kind, "quick", "{ask:?} is a judgment, not a quick lookup");
        let rows = [claude_row(PathBuf::from("/bin/false"))];
        let first = plan(&rows, "auto", kind);
        assert_ne!(
            first.first().map(|t| t.model.as_str()),
            Some("haiku"),
            "{ask:?} went to Haiku on Auto"
        );
    }
}

/// Child half of r202: run only in the child process the parent starts with the person's environment set.
#[cfg(unix)]
#[tokio::test]
#[ignore = "helper for proxy_and_certificates_reach_the_cli (runs in a child process)"]
async fn child() {
    let Ok(out_file) = std::env::var("TEST_OUT") else {
        return;
    };
    let d = PathBuf::from(std::env::var("TEST_DIR").expect("dir"));
    let bin = script(&d, "fake-cli", "env");
    let mut c = command(&bin, &d);
    let o = c.output().await.expect("fake CLI ran");
    std::fs::write(out_file, o.stdout).expect("written");
}

// Claude Code worked in Terminal but the app said signed out on company laptops: the CLI got no proxy,
// certificate or Bedrock settings. They must reach the CLI; the app's own secrets must not.
#[cfg(unix)]
#[test]
fn proxy_and_certificates_reach_the_cli() {
    let d = temp("r202");
    let out = d.join("env.txt");
    // A child copy of this test binary, so the environment set here never leaks into other tests.
    let st = std::process::Command::new(std::env::current_exe().expect("exe"))
        .args([
            "--exact",
            "ai::ai_regressions_test::child",
            "--ignored",
            "--quiet",
        ])
        .env("TEST_OUT", &out)
        .env("TEST_DIR", &d)
        .env("HTTPS_PROXY", "http://proxy.corp.example:8080")
        .env("NO_PROXY", "localhost,.corp.example")
        .env("NODE_EXTRA_CA_CERTS", "/etc/corp/ca.pem")
        .env("CLAUDE_CODE_USE_BEDROCK", "1")
        .env("AWS_REGION", "us-east-1")
        .env("DATABASE_URL", "postgres://secret@127.0.0.1/app")
        .env("GTM_BRIDGE_TOKEN", "r202-secret-token")
        .env("SEAL_MASTER_KEY", "r202-seal-key")
        .stdout(std::process::Stdio::null())
        .status()
        .expect("child ran");
    assert!(st.success(), "the child test failed");
    let env = std::fs::read_to_string(&out).expect("the fake CLI's environment");
    for want in [
        "HTTPS_PROXY=http://proxy.corp.example:8080",
        "NO_PROXY=localhost,.corp.example",
        "NODE_EXTRA_CA_CERTS=/etc/corp/ca.pem",
        "CLAUDE_CODE_USE_BEDROCK=1",
        "AWS_REGION=us-east-1",
    ] {
        assert!(
            env.lines().any(|l| l == want),
            "{want} didn't reach the CLI"
        );
    }
    for secret in ["DATABASE_URL", "GTM_BRIDGE_TOKEN", "SEAL_MASTER_KEY"] {
        assert!(
            !env.lines().any(|l| l.starts_with(&format!("{secret}="))),
            "the app's {secret} reached the CLI"
        );
    }
    let _ = std::fs::remove_dir_all(&d);
}
