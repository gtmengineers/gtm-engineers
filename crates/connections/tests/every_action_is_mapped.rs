//! Every action name the code uses has a mapping in `actions.rs`: one without fails with "Unknown action" before it
//! reaches the customer's tool, and only a real click would find it.
use gtm_connections::tools::{ROUTES, Via};
use regex::Regex;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

/// Names that look like an action and don't go through the map: settings, and calls that leave another way.
const NOT_MAPPED: &[(&str, &str)] = &[
    ("SLACK_CLIENT_ID", "setting"),
    ("SLACK_CLIENT_SECRET", "setting"),
    ("SLACK_SIGNING_SECRET", "setting"),
    ("INSTANTLY_API_KEY", "setting"),
    ("HUBSPOT_BASE_URL", "setting"),
    ("INSTANTLY_BASE_URL", "setting"),
    ("SMARTLEAD_API_KEY", "setting"),
    ("SMARTLEAD_BASE_URL", "setting"),
    ("GITHUB_ACTIONS", "setting"),
    ("CAL_COM", "setting"),
    ("LINKEDIN_SCOPES", "setting"),
    ("LINKEDIN_API_TIER", "setting"),
    ("LINKEDIN_API_VERSION", "setting"),
    ("LINKEDIN_CLIENT_ID", "setting"),
    ("LINKEDIN_CLIENT_SECRET", "setting"),
    ("LINKEDIN_MATCHED_AUDIENCES", "setting"),
    ("LINKEDIN_OAUTH_URL", "setting"),
    ("LINKEDIN_REDIRECT_URI", "setting"),
    ("LINKEDIN_REST_URL", "setting"),
    ("LINKEDIN_GET_MY_INFO", "mapped in areas social/publish.rs"),
    (
        "LINKEDIN_CREATE_LINKED_IN_POST",
        "mapped in areas social/publish.rs",
    ),
    (
        "LINKEDIN_CREATE_COMMENT_ON_POST",
        "mapped in areas social/publish.rs",
    ),
    (
        "LINKEDIN_UPLOAD_IMAGE",
        "run by name in areas social/publish.rs",
    ),
    (
        "GITHUB_CREATE_OR_UPDATE_FILE_CONTENTS",
        "dry run only; refused when live (areas b/search.rs)",
    ),
    (
        "MAILCHIMP_SEND_CAMPAIGN",
        "dry run only; refused when live (server outbound_jobs.rs)",
    ),
];

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("folder").flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.file_name().is_none_or(|n| n != "target") {
                rust_files(&p, out);
            }
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

#[test]
fn every_action_name_in_code_has_a_mapping() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let map = std::fs::read_to_string(root.join("crates/connections/src/actions.rs")).expect("map");
    let arms = map
        .split_once("match slug {")
        .and_then(|(_, x)| x.split_once("other => Err("))
        .expect("the map's match")
        .0;
    let arm = Regex::new(r#""([A-Z0-9_]+)"\s*(?:\||=>)"#).expect("re");
    let mapped: BTreeSet<&str> = arm
        .captures_iter(arms)
        .map(|c| c.get(1).expect("name").as_str())
        .collect();
    assert!(mapped.len() > 50, "the map reads as {}", mapped.len());

    let tools: Vec<String> = ROUTES
        .iter()
        .filter_map(|(_, v)| match v {
            Via::Composio(slug) => Some(format!("{}_", slug.to_uppercase())),
            _ => None,
        })
        .collect();
    let mut files = vec![];
    for e in std::fs::read_dir(root.join("crates"))
        .expect("crates")
        .flatten()
    {
        if e.path().join("src").is_dir() {
            rust_files(&e.path().join("src"), &mut files);
        }
    }
    rust_files(&root.join("desktop/src-tauri/src"), &mut files);
    assert!(files.len() > 100, "only {} files read", files.len());

    let name = Regex::new(r#""([A-Z][A-Z0-9]*(?:_[A-Z0-9]+)+)""#).expect("re");
    let mut missing = BTreeSet::new();
    for f in &files {
        let code = std::fs::read_to_string(f).expect("file");
        for c in name.captures_iter(&code) {
            let n = c.get(1).expect("name").as_str();
            if tools.iter().any(|t| n.starts_with(t.as_str()))
                && !mapped.contains(n)
                && !NOT_MAPPED.iter().any(|(x, _)| *x == n)
            {
                missing.insert(format!("{n} in {}", f.display()));
            }
        }
        // Composio's proxy reads where a parameter goes from `type`; an `in` is not its field.
        if code.contains("/tools/execute/proxy") {
            for wrong in [r#""in": "header""#, r#""in": "query""#] {
                assert!(!code.contains(wrong), "{wrong} in {}", f.display());
            }
        }
    }
    assert!(missing.is_empty(), "no mapping for: {missing:#?}");
}
