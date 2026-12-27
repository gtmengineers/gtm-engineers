//! Where the forget filter may and must be. It cleans what the AI knows about the person and company:
//! memory, recall, summaries, chat history, the chat list. It never touches the company's own records, the ways they
//! leave (lists, tables, downloads, Slack, email, MCP, posts) or what a person types. This reads the source: the filter
//! used anywhere else fails here, and so does a source of AI knowledge without it.
#![allow(clippy::expect_used)]
use std::path::{Path, PathBuf};

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("dir").flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if !["tests", "target", "examples", "benches"].contains(&name.as_str()) {
                sources(&p, out);
            }
        } else if name.ends_with(".rs") && !name.starts_with("tests") {
            out.push(p);
        }
    }
}

/// The filter's names in the code.
const FILTER: &[&str] = &[
    "forgotten_facts(",
    "gone_facts(",
    "says_gone(",
    "memory::scrub(",
    "facts::scrub(",
    "memory::restated(",
    "left_out_in(",
    "forget_gate",
];
/// The only files that use it, and for what.
const ALLOWED: &[&str] = &[
    // The matcher, and memory, recall, summaries and chat history.
    "areas/src/b/facts.rs",
    "areas/src/b/memory.rs",
    "areas/src/b/chat_index.rs",
    "areas/src/b/chat_store.rs",
    // The company tool, a saved memory result, a stopped answer carried on, the last card's title.
    "server/src/api/actions/chat_mcp.rs",
    "server/src/api/actions/chat_tools.rs",
    // What earlier steps of a plan wrote.
    "server/src/api/actions/goal.rs",
    // Asking once about a kept ask; a finished answer.
    "server/src/api/actions/runner.rs",
];
/// Every function that gives the AI what it knows, and must use the filter.
const KNOWS: &[(&str, &str)] = &[
    ("areas/src/b/memory.rs", "pub async fn conversation("),
    ("areas/src/b/memory.rs", "pub async fn team_conversation("),
    ("areas/src/b/memory.rs", "pub async fn recall_items("),
    ("areas/src/b/memory.rs", "pub async fn background("),
    ("areas/src/b/memory.rs", "pub async fn team_background("),
    ("areas/src/b/memory.rs", "async fn summarize<"),
    ("areas/src/b/memory.rs", "async fn pass("),
    ("areas/src/b/chat_index.rs", "async fn lines("),
    ("areas/src/b/chat_store.rs", "pub async fn search("),
    (
        "server/src/api/actions/chat_mcp.rs",
        "async fn stopped_answer(",
    ),
    ("server/src/api/actions/chat_mcp.rs", "async fn filtered("),
    ("server/src/api/actions/chat_tools.rs", "pub async fn read("),
];

#[test]
fn the_forget_filter_is_on_what_the_ai_knows_and_nowhere_else() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = vec![];
    sources(&crates, &mut files);
    assert!(files.len() > 100, "found only {} files", files.len());
    let mut wrong = vec![];
    for f in &files {
        let path = f.to_string_lossy().replace('\\', "/");
        let text = std::fs::read_to_string(f).expect("read");
        for (i, l) in text.lines().enumerate() {
            if !l.trim_start().starts_with("//")
                && FILTER.iter().any(|w| l.contains(w))
                && !ALLOWED.iter().any(|a| path.ends_with(a))
            {
                wrong.push(format!(
                    "{path}:{}: the forget filter on the company's own records or typed words",
                    i + 1
                ));
            }
        }
    }
    for (file, start) in KNOWS {
        let text = std::fs::read_to_string(crates.join(file)).expect("read");
        let Some(at) = text.find(start) else {
            wrong.push(format!(
                "{file}: no `{start}`, so this check is out of date"
            ));
            continue;
        };
        let end = text[at..].find("\n}\n").map_or(text.len(), |n| at + n);
        if !["gone_facts(", "forgotten_facts("]
            .iter()
            .any(|w| text[at..end].contains(w))
        {
            wrong.push(format!("{file}: `{start}` gives the AI unfiltered history"));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
