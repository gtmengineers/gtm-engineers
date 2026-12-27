//! Replacing the text of a page that is in their repository: its own header (front matter: YAML, TOML or
//! JSON) and the imports at the top of an MDX file stay. Only the title, the description and an "updated" date change,
//! and a header we can't read safely is left exactly as it is.
use super::{jre, s};
use serde_json::Value;

/// The new file, and what the pull request says about it.
#[derive(Debug, PartialEq)]
pub struct Kept {
    pub text: String,
    pub notes: Vec<String>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Style {
    Yaml,
    Toml,
    Json,
    Unknown,
}
/// Where the header is: all of it with its fences, and the fields inside them (byte offsets).
struct Header {
    style: Style,
    inner: std::ops::Range<usize>,
    end: usize,
}

/// The page's header; None when it has none. Err when it starts like one and we can't tell where it ends.
fn header(text: &str) -> Result<Option<Header>, String> {
    let at = text.len() - text.trim_start_matches('\u{feff}').len();
    let t = &text[at..];
    let first = t.lines().next().unwrap_or("").trim_end();
    let (style, close): (Style, &[&str]) = match first {
        "---" => (Style::Yaml, &["---", "..."]),
        "+++" => (Style::Toml, &["+++"]),
        ";;;" => (Style::Json, &[";;;"]),
        f if jre("^---[a-z]+$", "").is_match(f) => (
            match &f[3..] {
                "yaml" | "yml" => Style::Yaml,
                "toml" => Style::Toml,
                "json" => Style::Json,
                _ => Style::Unknown,
            },
            &["---"],
        ),
        _ if jre(r#"^\{\s*(["}]|$)"#, "").is_match(first) => {
            // Hugo's JSON header: a bare object, then the text.
            let mut it = serde_json::Deserializer::from_str(t).into_iter::<Value>();
            return match it.next() {
                Some(Ok(_)) => {
                    let end = at + it.byte_offset();
                    Ok(Some(Header {
                        style: Style::Json,
                        inner: at..end,
                        end,
                    }))
                }
                _ => Err(NO_END.into()),
            };
        }
        _ => return Ok(None),
    };
    let mut pos = at;
    let mut start = None;
    for line in t.split_inclusive('\n') {
        let (from, to) = (pos, pos + line.len());
        pos = to;
        match start {
            None => start = Some(to),
            Some(a) if close.contains(&line.trim_end()) => {
                return Ok(Some(Header {
                    style,
                    inner: a..from,
                    end: from + line.trim_end().len(),
                }));
            }
            _ => {}
        }
    }
    Err(NO_END.into())
}
const NO_END: &str = "We couldn't tell where the header of the page ends, so nothing was sent. Download the page and put the text in place yourself";

/// `old` with its text replaced by the text of `new` (our own Markdown, whose header is dropped).
pub fn replace_text(
    old: &str,
    new: &str,
    title: &str,
    description: &str,
    mdx: bool,
    now: chrono::DateTime<chrono::Utc>,
) -> Result<Kept, String> {
    let mut body = match header(new) {
        Ok(Some(h)) => &new[h.end..],
        _ => new,
    }
    .trim_matches(['\n', '\r'])
    .to_owned()
        + "\n";
    let mut notes = vec![];
    let (head, rest) = match header(old)? {
        None => {
            notes.push("The page has no header, so none was added.".to_owned());
            ("".to_owned(), old)
        }
        Some(h) => {
            let mut head = old[..h.end].to_owned();
            if let Some((inner, changed)) =
                fields(&old[h.inner.clone()], h.style, title, description, now)
            {
                head.replace_range(h.inner, &inner);
                notes.push(if changed.is_empty() {
                    "The page's header is kept as it was.".to_owned()
                } else {
                    format!(
                        "The page's header is kept. Changed in it: {}.",
                        changed.join(", ")
                    )
                });
            } else {
                notes.push("We couldn't read the page's header safely, so it is left exactly as it was and only the text below it is new. Check its title and description.".to_owned());
            }
            (head, &old[h.end..])
        }
    };
    let gap = &rest[..rest.len() - rest.trim_start_matches(['\n', '\r', ' ']).len()];
    let gap = if head.is_empty() || gap.contains('\n') {
        gap
    } else {
        "\n\n"
    };
    let rest = &rest[rest.len() - rest.trim_start_matches(['\n', '\r', ' ']).len()..];
    let mut top = String::new();
    if mdx {
        let code = imports(rest);
        top = code.trim_end().to_owned();
        let gone = unused(code, &rest[code.len()..], &body);
        if !gone.is_empty() {
            notes.push(format!(
                "The new text no longer uses: {}. {}",
                gone.iter()
                    .map(|n| format!("`{n}`"))
                    .collect::<Vec<_>>()
                    .join(", "),
                if top.is_empty() {
                    "Check the page doesn't need them."
                } else {
                    "The imports at the top of the file are still there."
                }
            ));
        }
        if !top.is_empty() {
            top.push_str("\n\n");
        }
    }
    if old.contains("\r\n") {
        body = body.replace("\r\n", "\n").replace('\n', "\r\n");
        top = top.replace("\r\n", "\n").replace('\n', "\r\n");
    }
    Ok(Kept {
        text: format!("{head}{gap}{top}{body}"),
        notes,
    })
}

const TITLE: &str = "^title$";
const DESCRIPTION: &str = "^(description|meta_?description|seo_?description)$";
const UPDATED: &str =
    "^(updated|updated_?(at|on|date)|lastmod|modified|last_?(modified|updated)|date_?modified)$";

/// One top-level field: its name, where its value is, and the value (None: not a plain one-value field).
struct Field {
    key: String,
    at: std::ops::Range<usize>,
    raw: String,
    value: Option<String>,
}
/// The header's fields with the three we may change changed, and the names of those. None when it can't be read safely.
fn fields(
    text: &str,
    style: Style,
    title: &str,
    description: &str,
    now: chrono::DateTime<chrono::Utc>,
) -> Option<(String, Vec<String>)> {
    let all = read(text, style)?;
    let mut edits: Vec<(std::ops::Range<usize>, String, String)> = vec![];
    for (which, new) in [
        (TITLE, Some(title)),
        (DESCRIPTION, Some(description)),
        (UPDATED, None),
    ] {
        let re = jre(which, "i");
        let Some(f) = all.iter().find(|f| re.is_match(&f.key)) else {
            continue;
        };
        let Some(was) = &f.value else { continue };
        let new = match new {
            Some(n) => n.trim().to_owned(),
            None => date_like(was, now).unwrap_or_default(),
        };
        if new.is_empty() || new == *was {
            continue;
        }
        let bare = !f.raw.starts_with(['"', '\'']);
        let written = if which == UPDATED && bare {
            new
        } else {
            write(&new, &f.raw, style)
        };
        edits.push((f.at.clone(), written, f.key.clone()));
    }
    let names: Vec<String> = edits.iter().map(|e| e.2.clone()).collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.0.start));
    let mut out = text.to_owned();
    for (at, new, _) in edits {
        out.replace_range(at, &new);
    }
    // Read it back: every other field must be exactly as it was.
    let after = read(&out, style)?;
    let same = all.len() == after.len()
        && all.iter().zip(&after).all(|(a, b)| {
            a.key == b.key && (a.raw == b.raw || (names.contains(&a.key) && b.value.is_some()))
        });
    same.then_some((out, names))
}
/// A value in the way the old one was written.
fn write(v: &str, raw: &str, style: Style) -> String {
    let v = jre(r"\s+", "").replace_all(v, " ").into_owned();
    if raw.starts_with('\'') && (style == Style::Yaml || !v.contains('\'')) {
        return format!("'{}'", v.replace('\'', "''"));
    }
    let plain = style == Style::Yaml
        && !raw.starts_with(['"', '|', '>'])
        && jre(r#"^\p{L}[^:#\[\]{}&*!|>'"%@`,\\]*$"#, "").is_match(&v)
        && !jre("^(true|false|null|yes|no|on|off|y|n)$", "i").is_match(&v);
    if plain { v } else { Value::from(v).to_string() }
}

fn read(text: &str, style: Style) -> Option<Vec<Field>> {
    match style {
        Style::Yaml => yaml(text),
        Style::Toml => toml_fields(text),
        Style::Json => json_fields(text),
        Style::Unknown => None,
    }
}

/// The top-level fields of a YAML header. There's no YAML reader here, so anything out of the ordinary is a None.
fn yaml(text: &str) -> Option<Vec<Field>> {
    let key = jre(
        r#"^("[^"\\]+"|'[^']+'|[\p{L}_$][^:#"'{}\[\],&*!|>%@`]*):(?:[ ]+(.*))?$"#,
        "",
    );
    let mut out: Vec<Field> = vec![];
    // What may follow on the next lines of the field: nothing, anything indented, or more of a plain value.
    #[derive(PartialEq)]
    enum More {
        No,
        Block,
        Plain,
        Flow(String),
    }
    let mut more = More::No;
    let mut pos = 0;
    for full in text.split_inclusive('\n') {
        let start = pos;
        pos += full.len();
        let line = full.trim_end_matches(['\n', '\r']);
        let blank = line.trim().is_empty();
        if let More::Flow(so_far) = &mut more {
            so_far.push_str(line);
            so_far.push('\n');
            match flow(so_far)? {
                true => more = More::No,
                false if line.starts_with(|c: char| c.is_alphanumeric()) => return None,
                false => {}
            }
            out.last_mut()?.raw.push_str(full);
            continue;
        }
        let indented = line.starts_with([' ', '\t']) || line == "-" || line.starts_with("- ");
        if blank || (line.starts_with('#') && more != More::Plain) {
            if let Some(f) = out.last_mut().filter(|_| more == More::Block) {
                f.raw.push_str(full);
            }
            continue;
        }
        if indented {
            let f = out.last_mut()?;
            let ok = match more {
                More::Block => !line.starts_with('\t'),
                More::Plain => {
                    line.starts_with(' ') && !line.contains(": ") && !line.trim_end().ends_with(':')
                }
                _ => false,
            };
            if !ok {
                return None;
            }
            f.raw.push_str(full);
            // A value over several lines: `>` and `|` texts and long plain ones are one value, lists and maps aren't.
            if let Some(v) = &mut f.value {
                if !v.is_empty() {
                    v.push(' ');
                }
                v.push_str(line.trim());
                f.at.end = start + line.len();
            }
            continue;
        }
        let c = key.captures(line)?;
        let name = c[1].trim().trim_matches(['"', '\'']).to_owned();
        if out.iter().any(|f| f.key == name) {
            return None;
        }
        let (raw, at) = c
            .get(2)
            .map_or(("", line.len()), |m| (m.as_str(), m.start()));
        let (end, value, next) = scalar(raw)?;
        more = match next {
            'b' => More::Block,
            'p' => More::Plain,
            'f' => More::Flow(format!("{raw}\n")),
            _ => More::No,
        };
        out.push(Field {
            key: name,
            at: start + at..start + at + end,
            raw: raw.to_owned(),
            value,
        });
    }
    (!matches!(more, More::Flow(_))).then_some(out)
}
/// A YAML value on its first line: where it ends (before a comment), the value if it's one plain value, and what may
/// follow: 'b' an indented block, 'p' more of a plain value, 'f' the rest of a list or map, '-' nothing.
fn scalar(raw: &str) -> Option<(usize, Option<String>, char)> {
    let comment = |after: &str| {
        let t = after.trim_start();
        t.is_empty() || (t.starts_with('#') && t.len() < after.len())
    };
    let first = raw.chars().next();
    Some(match first {
        None | Some('#') => (0, None, 'b'),
        Some('"') => {
            let m = jre(r#"^"(?:[^"\\]|\\.)*""#, "").find(raw)?;
            // The escapes YAML shares with JSON; a value with another is kept, never changed.
            let v = serde_json::from_str::<String>(m.as_str()).ok();
            comment(&raw[m.end()..]).then_some((m.end(), v, '-'))?
        }
        Some('\'') => {
            let m = jre("^'(?:[^']|'')*'", "").find(raw)?;
            let v = m.as_str()[1..m.end() - 1].replace("''", "'");
            comment(&raw[m.end()..]).then_some((m.end(), Some(v), '-'))?
        }
        Some('|' | '>') => {
            jre(r"^[|>][0-9+-]*\s*(#.*)?$", "").find(raw)?;
            (raw.trim_end().len(), Some(String::new()), 'b')
        }
        Some('[' | '{') => (raw.len(), None, if flow(raw)? { '-' } else { 'f' }),
        Some('&' | '*' | '!') => (raw.len(), None, 'b'),
        Some('@' | '`' | '%' | ',' | ']' | '}') => return None,
        Some(_) => {
            let end = raw.find(" #").unwrap_or(raw.len());
            let v = raw[..end].trim_end();
            if v.contains(": ") || v.ends_with(':') || v.starts_with("- ") {
                return None;
            }
            (v.len(), Some(v.to_owned()), 'p')
        }
    })
}
/// A `[…]` or `{…}` value: is it whole yet? None when it can't be right.
fn flow(t: &str) -> Option<bool> {
    let (mut open, mut quote, mut skip) = (vec![], None, false);
    let mut it = t.char_indices();
    while let Some((i, c)) = it.next() {
        if std::mem::take(&mut skip) {
            continue;
        }
        match (quote, c) {
            (Some('"'), '\\') => skip = true,
            (Some(q), c) if q == c => quote = None,
            (Some(_), _) => {}
            // A quote inside a word ("don't") isn't one that opens.
            (None, '"' | '\'') if !t[..i].ends_with(|p: char| p.is_alphanumeric()) => {
                quote = Some(c);
            }
            (None, '[' | '{') => open.push(c),
            (None, ']' | '}') => {
                if open.pop() != Some(if c == ']' { '[' } else { '{' }) {
                    return None;
                }
                if open.is_empty() {
                    let after = it.as_str().trim();
                    return (after.is_empty() || after.starts_with('#')).then_some(true);
                }
            }
            _ => {}
        }
    }
    Some(false)
}

/// TOML's top-level fields: read by the real reader; the three we may change are found on their own lines.
fn toml_fields(text: &str) -> Option<Vec<Field>> {
    let all: toml::Table = text.parse().ok()?;
    let line = jre(
        r#"^([A-Za-z0-9_-]+)[ \t]*=[ \t]*("(?:[^"\\]|\\.)*"|'[^']*'|[0-9][0-9TZ:. +-]*[0-9Z])[ \t]*(?:#.*)?$"#,
        "",
    );
    let mut out: Vec<Field> = all
        .iter()
        .map(|(k, v)| Field {
            key: k.clone(),
            at: 0..0,
            raw: v.to_string(),
            value: None,
        })
        .collect();
    let mut pos = 0;
    for full in text.split_inclusive('\n') {
        let l = full.trim_end_matches(['\n', '\r']);
        if l.trim_start().starts_with('[') {
            break;
        }
        if let Some(c) = line.captures(l) {
            let (raw, at) = (c[2].to_owned(), c.get(2).expect("value").start());
            // The line is the field only if the reader found that value under that name.
            let one = format!("v = {raw}").parse::<toml::Table>().ok();
            let is = one.as_ref().and_then(|o| o.get("v"));
            if let Some(f) = out
                .iter_mut()
                .find(|f| f.key == c[1] && is.is_some() && all.get(&f.key) == is)
            {
                f.at = pos + at..pos + at + raw.len();
                f.value = is.and_then(|v| match v {
                    toml::Value::String(s) => Some(s.clone()),
                    toml::Value::Datetime(d) => Some(d.to_string()),
                    _ => None,
                });
                f.raw = raw;
            }
        }
        pos += full.len();
    }
    Some(out)
}

/// JSON's top-level fields, each with where its value is.
fn json_fields(text: &str) -> Option<Vec<Field>> {
    let all: Value = serde_json::from_str(text).ok()?;
    let all = all.as_object()?;
    let mut out: Vec<Field> = vec![];
    let mut at = text.find('{')? + 1;
    loop {
        let skip = |at: usize| {
            text.len()
                - text[at..]
                    .trim_start_matches([' ', '\t', '\r', '\n', ',', ':'])
                    .len()
        };
        at = skip(at);
        if text[at..].starts_with('}') {
            break;
        }
        let mut next = || {
            let mut it = serde_json::Deserializer::from_str(&text[at..]).into_iter::<Value>();
            let v = it.next()?.ok()?;
            let r = at..at + it.byte_offset();
            at = skip(r.end);
            Some((v, r))
        };
        let (k, _) = next()?;
        let (v, r) = next()?;
        out.push(Field {
            key: s(&k),
            raw: text[r.clone()].trim().to_owned(),
            value: v.as_str().map(str::to_owned),
            at: r,
        });
    }
    // The same name twice: we can't know which one their site reads.
    (out.len() == all.len()).then_some(out)
}

/// Now, written the way their date is; None for a way of writing it we don't know.
fn date_like(was: &str, now: chrono::DateTime<chrono::Utc>) -> Option<String> {
    let is = |re: &str| jre(re, "").is_match(was);
    let day = r"^\d{4}-\d{2}-\d{2}";
    if is(&format!("{day}$")) {
        return Some(now.format("%Y-%m-%d").to_string());
    }
    if is(r"^\d{4}/\d{2}/\d{2}$") {
        return Some(now.format("%Y/%m/%d").to_string());
    }
    if is(r"^[A-Z][a-z]+ \d{1,2}, \d{4}$") {
        let long = now.format("%B").to_string();
        let full = chrono::NaiveDate::parse_from_str(was, "%B %d, %Y")
            .is_ok_and(|d| was.starts_with(&d.format("%B ").to_string()));
        return Some(format!(
            "{} {}",
            if full { &long } else { &long[..3] },
            now.format("%-d, %Y")
        ));
    }
    let c = jre(
        &format!(r"{day}(T| )\d{{2}}:\d{{2}}(:\d{{2}})?(\.\d+)?( ?)(Z|[+-]\d{{2}}:?\d{{2}})?$"),
        "",
    );
    let c = c.captures(was)?;
    let mut f = format!("%Y-%m-%d{}%H:%M", &c[1]);
    if c.get(2).is_some() {
        f.push_str(":%S");
    }
    if c.get(3).is_some() {
        f.push_str(".000");
    }
    let zone = c.get(5).map_or("", |m| m.as_str());
    let secs = if zone.len() < 5 {
        0
    } else {
        let d: String = zone.chars().filter(char::is_ascii_digit).collect();
        let n: i32 = d.parse().ok()?;
        (n / 100 * 3600 + n % 100 * 60) * if zone.starts_with('-') { -1 } else { 1 }
    };
    let there = now.with_timezone(&chrono::FixedOffset::east_opt(secs)?);
    Some(format!("{}{}{zone}", there.format(&f), &c[4]))
}

/// The imports and exports an MDX file starts with, blank lines between them included.
fn imports(rest: &str) -> &str {
    let mut end = 0;
    let mut pos = 0;
    let mut open = false;
    let mut depth = 0i32;
    for full in rest.split_inclusive('\n') {
        let l = full.trim_end();
        pos += full.len();
        if !open && l.is_empty() {
            continue;
        }
        if !open && !jre(r"^(import|export)\b", "").is_match(l) {
            break;
        }
        for c in l.chars() {
            depth += match c {
                '{' | '(' | '[' => 1,
                '}' | ')' | ']' => -1,
                _ => 0,
            };
        }
        open = depth > 0;
        end = pos;
    }
    // Never closed: not something we can cut at.
    if open { "" } else { &rest[..end] }
}
/// Components the old text used, from the imports or the site's own, that the new text doesn't.
fn unused(code: &str, was: &str, body: &str) -> Vec<String> {
    let mut names: Vec<String> = vec![];
    let mut add = |n: &str| {
        if !n.is_empty() && !names.iter().any(|x| x == n) {
            names.push(n.to_owned());
        }
    };
    for c in jre(r"^import\s+([^'\x22]+?)\s+from\b", "m").captures_iter(code) {
        for part in c[1].split([',', '{', '}']) {
            add(part
                .trim()
                .trim_start_matches("type ")
                .rsplit(' ')
                .next()
                .unwrap_or(""));
        }
    }
    for c in jre(r"^export\s+(?:const|let|function|class)\s+(\w+)", "m").captures_iter(code) {
        add(&c[1]);
    }
    for c in jre(r"<([A-Z]\w*)", "").captures_iter(was) {
        add(&c[1]);
    }
    let uses = |t: &str, n: &str| {
        jre(&format!(r"<{0}\b|\{{[^}}]*\b{0}\b", regex::escape(n)), "").is_match(t)
    };
    names.retain(|n| uses(was, n) && !uses(body, n));
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW: &str = "---\ntitle: \"New: title\"\ndescription: \"Fresh\"\nslug: \"other\"\n---\n\n# New\n\nThe new text.\n";
    fn go(old: &str, mdx: bool) -> Kept {
        let now = "2026-12-27T10:30:00Z".parse().expect("now");
        replace_text(old, NEW, "New: title", "Fresh", mdx, now).expect("kept")
    }

    #[test]
    fn yaml_keeps_the_layout_and_custom_fields() {
        let old = "---\nlayout: pricing # theirs\ntitle: 'Old'\nslug: /plans\ndate: 2024-01-02\nupdatedAt: 2024-03-04T09:00:00+05:30\nhero:\n  image: ./hero.png\n  title: Not this one\ndescription: >-\n  An old text\n  on two lines\ntags: [a, \"b: c\"]\nfaq:\n- q: Why?\n---\n\nOld text.\n";
        let k = go(old, false);
        assert_eq!(
            k.text,
            "---\nlayout: pricing # theirs\ntitle: 'New: title'\nslug: /plans\ndate: 2024-01-02\nupdatedAt: 2026-12-27T16:00:00+05:30\nhero:\n  image: ./hero.png\n  title: Not this one\ndescription: \"Fresh\"\ntags: [a, \"b: c\"]\nfaq:\n- q: Why?\n---\n\n# New\n\nThe new text.\n"
        );
        assert_eq!(
            k.notes,
            ["The page's header is kept. Changed in it: title, description, updatedAt."]
        );
        // Nothing to update is nothing changed, Windows line ends included.
        let k = go("---\r\nlayout: a\r\n---\r\nOld\r\n", false);
        assert_eq!(
            k.text,
            "---\r\nlayout: a\r\n---\r\n# New\r\n\r\nThe new text.\r\n"
        );
        assert_eq!(k.notes, ["The page's header is kept as it was."]);
    }

    #[test]
    fn toml_and_json_keep_their_fields() {
        let old = "+++\ntitle = \"Old\"\nweight = 3\nlastmod = 2024-01-02\ndescription = 'Was'\n[params]\ntitle = \"Not this one\"\n+++\nOld\n";
        assert_eq!(
            go(old, false).text,
            "+++\ntitle = \"New: title\"\nweight = 3\nlastmod = 2026-12-27\ndescription = 'Fresh'\n[params]\ntitle = \"Not this one\"\n+++\n# New\n\nThe new text.\n"
        );
        let old = "{\n  \"layout\": \"x\",\n  \"params\": { \"title\": \"Not this one\" },\n  \"title\": \"Old\"\n}\n\nOld\n";
        assert_eq!(
            go(old, false).text,
            "{\n  \"layout\": \"x\",\n  \"params\": { \"title\": \"Not this one\" },\n  \"title\": \"New: title\"\n}\n\n# New\n\nThe new text.\n"
        );
    }

    #[test]
    fn no_header_gets_none() {
        let k = go("Old text.\n\n---\n\nMore.\n", false);
        assert_eq!(k.text, "# New\n\nThe new text.\n");
        assert_eq!(k.notes, ["The page has no header, so none was added."]);
    }

    #[test]
    fn a_header_we_cannot_read_is_left_exactly_as_it_is() {
        for head in [
            "---\ntitle: Old: and broken\nlayout: x\n---",
            "---\ntitle: Old\ntitle: Twice\n---",
            "---\ntitle: \"Old\nlayout: x\n---",
            "---\ntitle: Old\n\tlayout: x\n---",
            "---\ntags: [a, b\nlayout: x\n---",
            "+++\ntitle = Old\n+++",
            "---json\n{ \"title\": }\n---",
        ] {
            let k = go(&format!("{head}\n\nOld.\n"), false);
            assert_eq!(k.text, format!("{head}\n\n# New\n\nThe new text.\n"));
            assert!(k.notes[0].starts_with("We couldn't read"), "{head}");
        }
        // No end to it: we can't tell the header from the text.
        let now = chrono::Utc::now();
        for old in [
            "---\ntitle: Old\n\nText\n",
            "{\n  \"title\": \"Old\",\n\nText\n",
        ] {
            let e = replace_text(old, NEW, "T", "", false, now).expect_err("no end");
            assert!(e.contains("nothing was sent"), "{e}");
        }
    }

    #[test]
    fn mdx_imports_stay_and_unused_ones_are_named() {
        let old = "---\ntitle: Old\n---\nimport Chart from \"../chart\";\nimport {\n  Card,\n  Note as Tip,\n} from \"ui\";\n\nexport const price = 9;\n\nOld <Chart /> <Tip>x</Tip> {price} <Callout/>\n";
        let k = go(old, true);
        assert_eq!(
            k.text,
            "---\ntitle: \"New: title\"\n---\nimport Chart from \"../chart\";\nimport {\n  Card,\n  Note as Tip,\n} from \"ui\";\n\nexport const price = 9;\n\n# New\n\nThe new text.\n"
        );
        assert_eq!(
            k.notes[1],
            "The new text no longer uses: `Chart`, `Tip`, `price`, `Callout`. The imports at the top of the file are still there."
        );
    }
}
