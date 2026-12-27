//! The content security policy for a served landing page (the app's `pageCsp` in pipeline/abm-lp/http.ts).
//!
//! A sandbox would break the page's own scripts (the beacon's lpvid cookie, recognition swapping the page in), so
//! instead a strict policy where only the scripts we rendered run. Ours are the run of inline scripts the renderer
//! puts last, right before `</body></html>`: those are allowed by exact hash. Page words sit inside the page's wrapper
//! before them, so anything injected there is never hashed and can't run. The one inline handler (the font
//! stylesheet's onload) is allowed by its exact text. External scripts only from our app (the website tag).

use base64::Engine;
use sha2::{Digest, Sha256};

/// The not-found page's policy: nothing runs.
pub const NOT_FOUND_CSP: &str = "default-src 'none'; style-src 'unsafe-inline'";

const HANDLERS: [&str; 1] = ["this.media='all'"];

fn sha(s: &str) -> String {
    format!(
        "'sha256-{}'",
        base64::engine::general_purpose::STANDARD.encode(Sha256::digest(s.as_bytes()))
    )
}

/// One `<script …>…</script>` found in the page: where it starts and ends, its attributes and its text.
struct Script<'a> {
    start: usize,
    end: usize,
    attrs: &'a str,
    body: &'a str,
}

/// Every script element, front to back, as `<script\b([^>]*)>([\s\S]*?)</script\s*>` (case ignored) finds them.
fn scripts(html: &str) -> Vec<Script<'_>> {
    let lower = html.to_ascii_lowercase();
    let mut out = vec![];
    let mut at = 0;
    while let Some(i) = lower[at..].find("<script").map(|i| i + at) {
        let after = i + "<script".len();
        // `\b`: the tag name ends here.
        if lower[after..]
            .chars()
            .next()
            .is_some_and(|c| c.is_alphanumeric() || c == '_')
        {
            at = after;
            continue;
        }
        let Some(gt) = lower[after..].find('>').map(|g| g + after) else {
            break;
        };
        // The first `</script` followed by optional spaces and `>`.
        let mut search = gt + 1;
        let mut found = None;
        while let Some(c) = lower[search..].find("</script").map(|c| c + search) {
            let rest = &lower[c + "</script".len()..];
            let ws = rest.len() - rest.trim_start().len();
            if rest[ws..].starts_with('>') {
                found = Some((c, c + "</script".len() + ws + 1));
                break;
            }
            search = c + "</script".len();
        }
        let Some((close, end)) = found else {
            break;
        };
        out.push(Script {
            start: i,
            end,
            attrs: &html[after..gt],
            body: &html[gt + 1..close],
        });
        at = end;
    }
    out
}

/// The scripts that make up the page's tail: a run of script elements with only spaces between them, then
/// `</body>`, `</html>` and nothing else.
fn tail<'a>(html: &str, all: &'a [Script<'a>]) -> &'a [Script<'a>] {
    let Some(last) = all.last() else {
        return &[];
    };
    let rest = html[last.end..].trim_start().to_ascii_lowercase();
    let Some(rest) = rest.strip_prefix("</body") else {
        return &[];
    };
    let rest = rest.trim_start();
    let Some(rest) = rest.strip_prefix('>') else {
        return &[];
    };
    let rest = rest.trim_start();
    let Some(rest) = rest.strip_prefix("</html") else {
        return &[];
    };
    let rest = rest.trim_start();
    if rest.strip_prefix('>').is_none_or(|r| !r.trim().is_empty()) {
        return &[];
    }
    let mut first = all.len() - 1;
    while first > 0 && html[all[first - 1].end..all[first].start].trim().is_empty() {
        first -= 1;
    }
    &all[first..]
}

/// The policy for one page's HTML.
pub fn page_csp(html: &str, app: &str) -> String {
    let all = scripts(html);
    let mut hashes: Vec<String> = vec![];
    for s in tail(html, &all) {
        if regex_src(s.attrs) {
            continue;
        }
        let h = sha(s.body);
        if !hashes.contains(&h) {
            hashes.push(h);
        }
    }
    let handlers: Vec<String> = HANDLERS
        .iter()
        .filter(|x| html.contains(&format!("onload=\"{x}\"")))
        .map(|x| sha(x))
        .collect();
    let mut script = format!("script-src 'self' {app} {}", hashes.join(" "));
    if !handlers.is_empty() {
        script.push_str(&format!(" 'unsafe-hashes' {}", handlers.join(" ")));
    }
    let script = script.split_whitespace().collect::<Vec<_>>().join(" ");
    [
        "default-src 'self'".to_owned(),
        script,
        "style-src 'self' 'unsafe-inline' https://fonts.googleapis.com".into(),
        "font-src 'self' https://fonts.gstatic.com data:".into(),
        "img-src * data: blob:".into(),
        "media-src * data: blob:".into(),
        format!("connect-src 'self' {app}"),
        "frame-src https:".into(),
        "object-src 'none'".into(),
        "base-uri 'none'".into(),
        "form-action 'self'".into(),
    ]
    .join("; ")
}

/// `/\bsrc\s*=/` on a tag's attributes.
fn regex_src(attrs: &str) -> bool {
    let b = attrs.as_bytes();
    let word = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut i = 0;
    while let Some(j) = attrs[i..].find("src").map(|j| j + i) {
        let before_ok = j == 0 || !word(b[j - 1]);
        let rest = attrs[j + 3..].trim_start();
        if before_ok && rest.starts_with('=') {
            return true;
        }
        i = j + 3;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_tail_scripts_are_hashed() {
        let html = "<html><body><div><script>alert(1)</script></div>\n<script src=\"https://app/x.js\"></script><script>ok()</script>\n</body></html>\n";
        let csp = page_csp(html, "https://app");
        assert!(csp.contains(&sha("ok()")));
        assert!(!csp.contains(&sha("alert(1)")));
        assert!(csp.starts_with("default-src 'self'; script-src 'self' https://app 'sha256-"));
        // Nothing after the scripts but </body></html>, or no hashes at all.
        let csp = page_csp(
            "<body><script>a()</script><p>x</p></body></html>",
            "https://app",
        );
        assert!(csp.contains("script-src 'self' https://app;"));
        let font = "<link onload=\"this.media='all'\"><script>b()</script></body></html>";
        assert!(page_csp(font, "x").contains("'unsafe-hashes'"));
    }
}
