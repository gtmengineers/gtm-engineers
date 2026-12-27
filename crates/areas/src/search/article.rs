//! Blog workflow rules the server checks before publishing (the app's `lib/article.ts`): what counts as an
//! article page (others are rewritten only when the person picked that), and the blanks and leftover
//! filler a page can't be published with.

use regex::Regex;
use std::sync::LazyLock;

/// Folders that hold articles on most sites. A page directly inside one ("/blog/x") is an article.
static ARTICLE_DIR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^/(?:[a-z0-9-]+/)?(?:blog|blogs|guides?|articles?|insights|news|posts|learn|knowledge|knowledge-base|resources/(?:blog|articles|guides))/[^/?#]+").expect("re")
});
/// "[NEED: your result]", "[add a customer quote]", "[insert stat]", "[your scene]".
static BLANK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\[(?:NEED\b[^\]]*|(?:add|insert|your|placeholder|tbd|todo|before publish(?:ing)?|before you publish|replace with|editor.?s? note|note to (?:the )?editor)\b[^\]]*)\]")
        .expect("re")
});
/// Said when the body has nothing in it. How long an article should be is the person's call.
pub const NO_TEXT: &str = "no text yet";
/// The first blank in a text; "[Your guide](/guide)" is a link, not one.
pub fn blank_in(text: &str) -> Option<&str> {
    BLANK
        .find_iter(text)
        .find(|m| !text[m.end()..].starts_with('('))
        .map(|m| m.as_str())
}

/// The public path of a link or path ("https://x.com/a/b/?q" → "/a/b/").
pub fn path_of(u: &str) -> String {
    let u = crate::toolkit::js::trim(u);
    if u.is_empty() {
        return String::new();
    }
    let full =
        if u.to_lowercase().starts_with("http://") || u.to_lowercase().starts_with("https://") {
            u.to_owned()
        } else {
            format!(
                "https://x.invalid{}{u}",
                if u.starts_with('/') { "" } else { "/" }
            )
        };
    url::Url::parse(&full)
        .map(|x| x.path().to_owned())
        .unwrap_or_default()
}

/// The site folder their posts go in, as a public path ("resources/blog" → "/resources/blog/"); content-only roots are
/// dropped because the site doesn't serve them under that name.
pub fn public_folder(folder: &str) -> String {
    let f = folder.trim_matches('/');
    let f = Regex::new(r"(?i)^(?:src/)?(?:content|public|pages|app)/")
        .expect("re")
        .replace(f, "");
    let f = if f.eq_ignore_ascii_case("_posts") {
        "blog".to_owned()
    } else {
        f.into_owned()
    };
    if f.is_empty() {
        String::new()
    } else {
        format!("/{f}/")
    }
}

/// Is this address one of the site's articles (blog post, guide), not a service, product or company page?
pub fn is_article_path(u: &str, folder: &str) -> bool {
    let p = path_of(u);
    if p.is_empty() || p == "/" {
        return false;
    }
    let f = public_folder(folder);
    if !f.is_empty() && p.to_lowercase().starts_with(&f.to_lowercase()) && p.len() > f.len() {
        return true;
    }
    ARTICLE_DIR.is_match(&p)
}

/// The same check on finished HTML or Markdown: the first blank, no text at all, leftover filler.
pub fn leftovers_in_text(text: &str) -> Vec<String> {
    let mut out = vec![];
    if let Some(m) = blank_in(text) {
        out.push(m.to_owned());
    }
    let t = Regex::new(r"(?i)<h[1-6][^>]*>[\s\S]*?</h[1-6]>")
        .expect("re")
        .replace_all(text, " ");
    let t = Regex::new(r"<[^>]+>").expect("re").replace_all(&t, " ");
    let t = Regex::new(r"(?m)^#+\s.*$")
        .expect("re")
        .replace_all(&t, " ");
    if crate::toolkit::js::trim(&t).is_empty() {
        out.push(NO_TEXT.to_owned());
    }
    // The editor's empty list, both lines untouched.
    static STEPS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(?:(?:^|\n)1\. first step\n2\. second step(?:\n|$)|<ol>\s*<li>first step</li>\s*<li>second step</li>\s*</ol>)")
            .expect("re")
    });
    if STEPS.is_match(text) {
        out.push("First step".to_owned());
    }
    for f in ["New heading", "New paragraph", "Lorem ipsum"] {
        let re =
            Regex::new(&format!(r"(?i)(^|>|\n)\s*(?:[0-9]\.\s*)?{f}\.?\s*(<|\n|$)")).expect("re");
        if re.is_match(text) {
            out.push(f.to_owned());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A writer's note to whoever publishes it holds the draft back like any blank.
    #[test]
    fn a_note_to_the_editor_is_a_blank() {
        for t in [
            "[Before publishing: add the proof here.]",
            "Text [Note to the editor: check this] more",
            "[NEED: a result]",
        ] {
            assert!(blank_in(t).is_some(), "{t}");
        }
        for t in ["[Before publishing](/checks)", "as he said [in May]"] {
            assert!(blank_in(t).is_none(), "{t}");
        }
    }
    #[test]
    fn articles() {
        assert!(is_article_path("/blog/old-post/", ""));
        assert!(!is_article_path("/pricing/", ""));
        assert!(is_article_path(
            "https://x.com/resources/x/y",
            "content/resources"
        ));
        assert_eq!(path_of("https://x.com/a/b/?q"), "/a/b/");
        assert_eq!(public_folder("content/guides"), "/guides/");
    }
    #[test]
    fn leftovers() {
        assert_eq!(
            leftovers_in_text("# Title\n\n<h2>x</h2>"),
            vec!["no text yet"]
        );
        // A finished page isn't a placeholder: short, no spaces between words, headings that count steps, links.
        for ok in [
            "Hello [Company name] here",
            "合同续签前，请先查看通知日期。",
            "## First step\n\nFind the notice date.\n\nSecond step\n\nTell the owner.",
            "See [Your guide to renewals](/guides/renewals).",
        ] {
            assert!(leftovers_in_text(ok).is_empty(), "{ok}");
        }
        assert_eq!(
            leftovers_in_text("1. First step\n2. Second step"),
            vec!["First step"]
        );
        assert_eq!(
            leftovers_in_text("[NEED: a stat] x")[0],
            "[NEED: a stat]".to_owned()
        );
        let long = "word ".repeat(60);
        assert!(leftovers_in_text(&long).is_empty());
        assert_eq!(
            leftovers_in_text(&format!("{long}\nNew paragraph\n")),
            vec!["New paragraph"]
        );
    }
}
