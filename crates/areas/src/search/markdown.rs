//! Articles as Markdown and as the editor's blocks, both ways: what an AI writes becomes blocks (the app's
//! `markdownToBlocks`), and a written article goes back to the AI as Markdown when it is asked to update it.

use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

fn re(p: &str) -> Regex {
    Regex::new(p).expect("pattern")
}
static PARAS: LazyLock<Regex> = LazyLock::new(|| re(r"\n{2,}"));

/// Markdown from the AI → the Search editor's blocks (# title, ## sections, lists, tables, Q:/A: FAQs, paragraphs).
pub fn markdown_to_blocks(md: &str, title: &str, id: &mut dyn FnMut() -> String) -> Vec<Value> {
    static H1: LazyLock<Regex> = LazyLock::new(|| re(r"^#\s"));
    static HN: LazyLock<Regex> = LazyLock::new(|| re(r"^#{2,6}\s"));
    static HASHES: LazyLock<Regex> = LazyLock::new(|| re(r"^#+\s*"));
    static ITEM: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*([-*•]|\d+[.)])\s+"));
    static Q: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^Q:"));
    static A: LazyLock<Regex> = LazyLock::new(|| re(r"(?m)^A:"));
    let mut out = vec![json!({ "id": id(), "kind": "h1", "text": title })];
    let md = md.replace('\r', "");
    for chunk in PARAS.split(&md) {
        let t = chunk.trim();
        if t.is_empty() || H1.is_match(t) {
            continue;
        }
        if HN.is_match(t) {
            let mut lines = t.split('\n');
            let head = lines.next().unwrap_or("");
            let rest = lines.collect::<Vec<_>>().join("\n");
            out.push(json!({ "id": id(), "kind": "h2", "text": HASHES.replace(head, "").trim() }));
            if !rest.trim().is_empty() {
                out.extend(markdown_to_blocks(&rest, "", id).into_iter().skip(1));
            }
            continue;
        }
        let lines: Vec<&str> = t.split('\n').collect();
        let block = if lines.iter().all(|l| ITEM.is_match(l)) {
            // Numbered steps stay numbered; bullets are plain lines, as the editor keeps them.
            let steps = lines
                .iter()
                .all(|l| l.trim_start().starts_with(|c: char| c.is_ascii_digit()));
            let text = lines
                .iter()
                .enumerate()
                .map(|(i, l)| {
                    let item = ITEM.replace(l, "");
                    if steps {
                        format!("{}. {item}", i + 1)
                    } else {
                        item.into_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join("\n");
            ("list", text)
        } else if lines.len() > 1 && lines.iter().all(|l| l.trim().starts_with('|')) {
            ("table", t.to_owned())
        } else if Q.is_match(t) && A.is_match(t) {
            ("faq", t.to_owned())
        } else {
            ("p", lines.join(" "))
        };
        out.push(json!({ "id": id(), "kind": block.0, "text": block.1 }));
    }
    out
}

/// The editor's text is plain, as an imported article's is: bold and italic marks go, and each link becomes its words
/// with where it goes, for the page's links (publishing puts them back).
pub fn plain_text(md: &str) -> (String, Vec<(String, String)>) {
    static LINK: LazyLock<Regex> = LazyLock::new(|| {
        re(r"\[([^\]\[]+)\]\(\s*<?([^\s()<>]+(?:\([^\s()]*\)[^\s()<>]*)*)>?[^()]*\)")
    });
    static BOLD: LazyLock<Regex> = LazyLock::new(|| re(r"\*\*([^*\n]+?)\*\*|__([^_\n]+?)__"));
    static ITALIC: LazyLock<Regex> =
        LazyLock::new(|| re(r"(^|[^\w*])\*([^*\s][^*\n]*?)\*([^\w*]|$)"));
    static CODE: LazyLock<Regex> = LazyLock::new(|| re(r"`([^`\n]+)`"));
    let t = BOLD.replace_all(md, "$1$2");
    let t = ITALIC.replace_all(&t, "$1$2$3");
    let t = CODE.replace_all(&t, "$1");
    let mut links = vec![];
    let t = LINK.replace_all(&t, |c: &regex::Captures| {
        // A picture stays as it's written.
        if c.get(0).is_some_and(|m| t[..m.start()].ends_with('!')) {
            return c[0].to_owned();
        }
        links.push((c[1].trim().to_owned(), c[2].to_owned()));
        c[1].to_owned()
    });
    (t.into_owned(), links)
}

/// The title an article gives itself: its first `# ` line.
pub fn title_in(md: &str) -> Option<String> {
    md.lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .and_then(|l| l.strip_prefix("# "))
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
}

/// The editor's blocks as Markdown, for the AI that updates the article. Pictures and videos aren't text: they are
/// put back by [`keep_media`].
pub fn blocks_to_markdown(blocks: &[Value]) -> String {
    blocks
        .iter()
        .filter_map(|b| {
            let t = b["text"].as_str().unwrap_or("").trim();
            if t.is_empty() {
                return None;
            }
            match b["kind"].as_str().unwrap_or("") {
                "h1" => Some(format!("# {t}")),
                "h2" => Some(format!("## {t}")),
                "image" | "video" => None,
                // Bullets carry no mark of their own in the editor; steps carry their number.
                "list" => Some(
                    t.lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .map(|l| {
                            let marked =
                                l.starts_with(|c: char| c.is_ascii_digit() || "-*".contains(c));
                            if let Some(item) = l.strip_prefix('•') {
                                format!("- {}", item.trim_start())
                            } else if marked {
                                l.to_owned()
                            } else {
                                format!("- {l}")
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                _ => Some(t.to_owned()),
            }
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// The pictures and videos of the text an update started from, put back where they were (after the same heading, else
/// at the end): the AI rewrites words, it never takes a picture out.
pub fn keep_media(old: &[Value], new: &mut Vec<Value>) {
    let is = |b: &Value, k: &str| b["kind"].as_str() == Some(k);
    let mut under: Option<&str> = None;
    for b in old {
        if is(b, "h2") {
            under = b["text"].as_str();
        }
        if !(is(b, "image") || is(b, "video")) {
            continue;
        }
        let head = under.and_then(|h| {
            new.iter()
                .position(|n| is(n, "h2") && n["text"].as_str() == Some(h))
        });
        // The end of that section; the next picture of the same section goes after this one.
        let at = head.map_or(new.len(), |i| {
            new.iter()
                .skip(i + 1)
                .position(|n| is(n, "h2"))
                .map_or(new.len(), |n| i + 1 + n)
        });
        new.insert(at, b.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pasted article keeps its bullets as "• one": they go to the AI and come back as bullets.
    #[test]
    fn pasted_bullets_stay_bullets() {
        let mut id = || "x".to_owned();
        let old = [json!({ "id": "a", "kind": "list", "text": "• one\n• two" })];
        assert_eq!(blocks_to_markdown(&old), "- one\n- two");
        let b = markdown_to_blocks("• one\n• two", "T", &mut id);
        assert_eq!(
            (&b[1]["kind"], &b[1]["text"]),
            (&json!("list"), &json!("one\ntwo"))
        );
    }

    #[test]
    fn marks_go_and_links_are_kept_apart() {
        let (t, l) = plain_text(
            "- **End date:** the *last* day\n- Read [notice periods](/blog/notice) and [this](https://a.com/x_(y))\n2 * 3 * 4",
        );
        assert_eq!(
            t,
            "- End date: the last day\n- Read notice periods and this\n2 * 3 * 4"
        );
        assert_eq!(
            l,
            [
                ("notice periods".to_owned(), "/blog/notice".to_owned()),
                ("this".to_owned(), "https://a.com/x_(y)".to_owned())
            ]
        );
    }

    #[test]
    fn an_article_goes_there_and_back_with_its_pictures() {
        let mut n = 0;
        let mut id = || {
            n += 1;
            format!("b{n}")
        };
        let md = "# Contract renewals\n\nFirst words.\n\n## Dates\n\n1. One\n2. Two\n\n- First\n- Second\n\n## Owners\n\nWho does it.";
        let mut old = markdown_to_blocks(md, "Contract renewals", &mut id);
        assert_eq!(blocks_to_markdown(&old), md);
        assert_eq!(title_in(md).as_deref(), Some("Contract renewals"));
        assert_eq!(title_in("No title"), None);
        assert_eq!(
            old[4]["text"], "First\nSecond",
            "bullets don't become steps"
        );
        old.insert(
            5,
            json!({ "id": "pic", "kind": "image", "text": "A calendar", "img": { "key": "k" } }),
        );
        let mut new = markdown_to_blocks("## Dates\n\nNew.\n\n## Owners\n\nNew too.", "T", &mut id);
        keep_media(&old, &mut new);
        let kinds: Vec<&str> = new
            .iter()
            .map(|b| b["kind"].as_str().expect("a kind"))
            .collect();
        assert_eq!(kinds, ["h1", "h2", "p", "image", "h2", "p"]);
        assert_eq!(new[3]["img"]["key"], "k");
    }
}
