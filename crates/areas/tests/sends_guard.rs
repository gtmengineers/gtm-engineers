//!: every place that can change something outside the app goes through the one primitive
//! (`gtm_db::effects`, or a helper built on it), or is listed here with the reason it may not. A new call to a sending
//! tool that does neither fails this test, naming the file and function.
use std::path::{Path, PathBuf};

/// Calls that reach a tool and change something there.
const RAW: &str = r#"\bsnd\.reply\(|\.create_campaign\(|\bpush_leads\(|\.add_leads\(|\bsnd\.(pause|start)\(|\.set_daily_limit\(|\bsay\((?:[^()]*,)?\s*&?token\b|\bsend_email\(|\bresend_post\(|\bsend_via\(|\bleave\(|"chat\.postMessage"|\bout\.(slack|crm|webhook)\(|"(KIT_(CREATE|UPDATE|DELETE)|MAILCHIMP_(ADD|SEND|SCHEDULE|UNSCHEDULE)|SLACK_SEND)|\bH_(CREATE_PROPS|UPDATE_COMPANIES),|/me/sendMail|gmail/v1/users/me/messages/send|\bsend_from_keyed\(|\.send_keyed\(|"/rest/posts"|format!\("\{?[^"]*adCampaigns|googleAds:mutate|mcp::call_tool\(|\bmcp_call\(|\bcall_live\(|HUBSPOT_CREATE"#;
/// What puts a call behind a claim.
const GUARD: &str = r"effects::(act|claim|claim_in)\(|\bon_tool\(|goes::(push|add_leads|switch|make_campaign)\(|mail::send_once(_said)?\(|\bsay_once\(|\bonce\(|\bmake_once\(";

/// Not behind a claim of their own, and why that is right.
const REASONS: &[(&str, &str, &str)] = &[
    (
        "areas/src/abm_flow/linkedin.rs",
        "start",
        "sets a status a person clicked: the same value again changes nothing",
    ),
    (
        "areas/src/abm_flow/linkedin.rs",
        "update_companies",
        "sets the audience a person clicked: the same value again changes nothing",
    ),
    (
        "areas/src/abm_flow/linkedin.rs",
        "set_paused",
        "sets a status a person clicked",
    ),
    (
        "areas/src/abm_linkedin/campaigns.rs",
        "launch",
        "sets a status a person clicked",
    ),
    (
        "areas/src/abm_linkedin/campaigns.rs",
        "set_budget",
        "sets a budget a person typed",
    ),
    (
        "areas/src/abm_flow/mailbox.rs",
        "send_from_keyed",
        "the raw call; approve_and_send claims first",
    ),
    ("areas/src/abm_flow/mailbox.rs", "send_from", "the raw call"),
    (
        "areas/src/abm/plays.rs",
        "send_from",
        "the raw call; approve_and_send claims first",
    ),
    (
        "server/src/api/newsletter_live.rs",
        "kit_change",
        "changes the issue's one Kit broadcast; push_issue claims first",
    ),
    (
        "areas/src/b/mail.rs",
        "send_email",
        "the raw call; send_once claims first",
    ),
    (
        "areas/src/b/mail.rs",
        "leave",
        "the raw call; send_once claims first",
    ),
    (
        "areas/src/b/mail.rs",
        "send_mail",
        "a sign-in link, an invite or a mention a person just asked for, and health alerts to the server's own admins: tried once, nothing sends one again",
    ),
    (
        "areas/src/outbound/tabletools.rs",
        "send_email",
        "the raw call under Node's name; the app's own emails go through send_once",
    ),
    (
        "server/src/api/install.rs",
        "post",
        "the Send test email button: a person's click, tried once",
    ),
    (
        "areas/src/outbound/ramp.rs",
        "ramp_tick",
        "sets a daily limit on the ramp a person set up; undone from its log",
    ),
    (
        "areas/src/outbound/saved.rs",
        "extras",
        "through mcp_call: read-only tools",
    ),
    (
        "areas/src/outbound/sender/mod.rs",
        "create_campaign",
        "the raw call; goes::make_campaign claims first",
    ),
    (
        "areas/src/outbound/sender/mod.rs",
        "add_leads",
        "the raw call; goes::add_leads claims first",
    ),
    (
        "areas/src/outbound/sender/mod.rs",
        "set_daily_limit",
        "the raw call",
    ),
    (
        "areas/src/plays/destinations.rs",
        "push_leads",
        "the raw call; goes::push claims first",
    ),
    (
        "areas/src/plays/destinations.rs",
        "slack",
        "the raw call; the play engine's deliver claims first",
    ),
    (
        "areas/src/plays/engine.rs",
        "post_batch",
        "the raw call; deliver claims first",
    ),
    (
        "areas/src/social/publish.rs",
        "execute",
        "the raw call; publish_post claims first",
    ),
    (
        "areas/src/gads/block.rs",
        "mutate",
        "the raw call: a check that changes nothing, or block and unblock, which claim first",
    ),
    (
        "areas/src/wh/connectors/linkedin_ads.rs",
        "run",
        "only reads",
    ),
    (
        "connections/src/actions.rs",
        "run",
        "the table of tool addresses; callers claim",
    ),
    (
        "engine/src/executor.rs",
        "execute_in",
        "only GET and HEAD; anything else goes to api_change",
    ),
    (
        "server/src/api/abm_linkedin.rs",
        "campaigns_post",
        "makes our own row, nothing on LinkedIn",
    ),
    (
        "server/src/api/actions/added_tools.rs",
        "chat_turn",
        "tools labelled read; a change asks and goes through run_call",
    ),
    (
        "server/src/api/actions/added_tools.rs",
        "use_offered",
        "tools labelled read; a change asks and goes through run_approved to run_call",
    ),
    ("server/src/slack.rs", "say", "the raw call"),
];

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("source folder").flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if name != "tests" && !name.starts_with("tests_") {
                sources(&p, out);
            }
        } else if name.ends_with(".rs") && !name.contains("tests") && name != "mock.rs" {
            out.push(p);
        }
    }
}

#[test]
fn every_outside_change_goes_through_a_claim() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates");
    let raw = regex::Regex::new(RAW).expect("raw");
    let guard = regex::Regex::new(GUARD).expect("guard");
    let head =
        regex::Regex::new(r"^(?:    )?(?:pub(?:\([a-z]+\))? )?(?:async )?fn (\w+)").expect("head");
    let mut files = vec![];
    for c in std::fs::read_dir(crates).expect("crates").flatten() {
        let src = c.path().join("src");
        if src.is_dir() {
            sources(&src, &mut files);
        }
    }
    assert!(files.len() > 100, "found the sources");
    let (mut open, mut guarded, mut used) = (vec![], 0, std::collections::HashSet::new());
    for f in files {
        let rel = f
            .strip_prefix(crates)
            .expect("inside")
            .to_string_lossy()
            .replace('\\', "/");
        let text = std::fs::read_to_string(&f).expect("read");
        let text = text.split("#[cfg(test)]\nmod").next().unwrap_or("");
        let mut name = String::new();
        let mut body = String::new();
        let mut check = |name: &str, body: &str| {
            // The function's own first line is its name, not a call.
            let calls = body.split_once('\n').map_or("", |x| x.1);
            let Some(hit) = raw.find(calls) else { return };
            if guard.is_match(calls) {
                guarded += 1;
            } else if let Some(r) = REASONS.iter().find(|r| r.0 == rel && r.1 == name) {
                used.insert((r.0, r.1));
            } else {
                open.push(format!("{rel} › {name}: {}", hit.as_str()));
            }
        };
        for l in text.lines().filter(|l| !l.trim_start().starts_with("//")) {
            if let Some(c) = head.captures(l) {
                check(&name, &body);
                name = c[1].to_owned();
                body.clear();
            }
            // Constants between functions name tools without calling them.
            if name.is_empty() {
                continue;
            }
            body.push_str(l);
            body.push('\n');
            if l == "}" {
                check(&name, &body);
                name.clear();
                body.clear();
            }
        }
        check(&name, &body);
    }
    assert!(
        open.is_empty(),
        "these can change something outside the app without a claim (use gtm_db::effects::act):\n{}",
        open.join("\n")
    );
    assert!(
        guarded >= 15,
        "the check itself still sees the sends: {guarded}"
    );
    let gone: Vec<_> = REASONS
        .iter()
        .filter(|r| !used.contains(&(r.0, r.1)))
        .map(|r| format!("{} › {}", r.0, r.1))
        .collect();
    assert!(
        gone.is_empty(),
        "no longer needed here:\n{}",
        gone.join("\n")
    );
}
