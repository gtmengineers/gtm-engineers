//! Inventories the frozen Next.js source without modifying it.
use crate::Result;
use regex::Regex;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

const METHODS: [&str; 7] = ["GET", "HEAD", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"];

fn url(file: &Path) -> String {
    let parts: Vec<_> = file
        .parent()
        .into_iter()
        .flat_map(Path::iter)
        .filter_map(|s| s.to_str())
        .skip(1)
        .filter(|s| !(s.starts_with('(') && s.ends_with(')')))
        .collect();
    format!("/{}", parts.join("/"))
}

fn convert(path: &str, sample: Option<&str>) -> String {
    path.split('/')
        .map(|s| {
            let catch = s
                .strip_prefix("[[...")
                .and_then(|s| s.strip_suffix("]]"))
                .or_else(|| s.strip_prefix("[...").and_then(|s| s.strip_suffix(']')));
            if let Some(name) = catch {
                return sample.map_or_else(|| format!("{{*{name}}}"), |_| "a/b".into());
            }
            if let Some(name) = s.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                return sample.map_or_else(|| format!("{{{name}}}"), str::to_owned);
            }
            s.to_owned()
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn methods(source: &str) -> Result<String> {
    let direct = Regex::new(
        r"\bexport\s+(?:(?:async\s+)?function\s+|const\s+)(GET|HEAD|POST|PUT|PATCH|DELETE|OPTIONS)\b",
    )?;
    let exports = Regex::new(r"(?s)\bexport\s*\{([^}]+)\}")?;
    let mut found: Vec<_> = direct
        .captures_iter(source)
        .map(|c| c[1].to_owned())
        .collect();
    for block in exports.captures_iter(source) {
        for item in block[1].split(',') {
            if let Some(name) = item.split_whitespace().last() {
                found.push(name.to_owned());
            }
        }
    }
    Ok(METHODS
        .into_iter()
        .filter(|m| found.iter().any(|f| f == m))
        .collect::<Vec<_>>()
        .join("|"))
}

/// Read slash literals with escapes and character classes (whose slashes aren't delimiters).
fn literals(value: &str) -> Result<Vec<Regex>> {
    let mut chars = value.chars().peekable();
    let mut result = Vec::new();
    while let Some(c) = chars.next() {
        if c != '/' {
            continue;
        }
        let mut pattern = String::new();
        let mut class = false;
        let mut closed = false;
        while let Some(c) = chars.next() {
            match c {
                '\\' => {
                    let next = chars.next().ok_or("unfinished regex escape")?;
                    if next != '/' {
                        pattern.push('\\');
                    }
                    pattern.push(next);
                }
                '[' => {
                    class = true;
                    pattern.push(c);
                }
                ']' => {
                    class = false;
                    pattern.push(c);
                }
                '/' if !class => {
                    closed = true;
                    break;
                }
                _ => pattern.push(c),
            }
        }
        if !closed {
            return Err("unterminated regex literal".into());
        }
        let mut flags = String::new();
        while chars.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            flags.push(chars.next().ok_or("missing regex flag")?);
        }
        if !flags.is_empty() {
            pattern = format!("(?{flags}){pattern}");
        }
        result.push(Regex::new(&pattern)?);
    }
    Ok(result)
}

fn allowlists(source: &str) -> Result<Vec<(String, Vec<Regex>)>> {
    let declarations = Regex::new(r"(?m)^const\s+(\w+)\s*=\s*([/\[][^;]*);")?;
    let proxy = source
        .split("function proxy(")
        .nth(1)
        .ok_or("proxy function not found")?;
    let mut values = BTreeMap::new();
    for c in declarations.captures_iter(source) {
        values.insert(c[1].to_owned(), c[2].to_owned());
    }
    let identifier = Regex::new(r"\b[A-Za-z_]\w*\b")?;
    let mut used: Vec<String> = values
        .keys()
        .filter(|name| {
            Regex::new(&format!(
                r"\b{}\s*\.(?:some|test)\s*\(",
                regex::escape(name)
            ))
            .is_ok_and(|r| r.is_match(proxy))
        })
        .cloned()
        .collect();
    let mut index = 0;
    while index < used.len() {
        let value = &values[&used[index]];
        for token in identifier.find_iter(value) {
            if values.contains_key(token.as_str()) && !used.iter().any(|n| n == token.as_str()) {
                used.push(token.as_str().to_owned());
            }
        }
        index += 1;
    }
    // Specific lists precede PUBLIC, so notes retain the useful original list name.
    used.sort_by_key(|n| (n == "PUBLIC", n.clone()));
    used.into_iter()
        .map(|name| {
            let patterns =
                literals(&values[&name]).map_err(|e| format!("proxy allowlist {name}: {e}"))?;
            Ok((name, patterns))
        })
        .collect()
}

fn access<'a>(path: &str, lists: &'a [(String, Vec<Regex>)]) -> (&'static str, Option<&'a str>) {
    let sample = convert(path, Some("abc-123"));
    for (name, patterns) in lists {
        if patterns.iter().any(|r| r.is_match(&sample)) {
            return ("public", Some(name));
        }
    }
    ("signed-in", None)
}
fn quote(value: &str) -> String {
    if value.contains([',', '"', '\r', '\n']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}
fn csv(rows: &[Vec<String>]) -> String {
    rows.iter()
        .map(|r| r.iter().map(|s| quote(s)).collect::<Vec<_>>().join(",") + "\r\n")
        .collect()
}
fn walk(dir: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            walk(&entry.path(), files)?;
        } else if entry.file_type()?.is_file() {
            files.push(entry.path());
        }
    }
    Ok(())
}
fn summary(kind: &str, rows: &[Vec<String>], area: usize, access: usize, expected: usize) {
    println!("{} {kind} (expected {expected})", rows.len());
    for (label, column) in [("area", area), ("access", access)] {
        let mut counts = BTreeMap::new();
        for row in rows {
            *counts.entry(&row[column]).or_insert(0) += 1;
        }
        println!(
            "  {label}: {}",
            counts
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    if rows.len() != expected {
        println!("  Count differs: inventory includes every matching source file in .oss-ref/app.");
    }
}

pub(crate) fn run(root: &Path) -> Result<()> {
    let reference = root.join(".oss-ref");
    let lists = allowlists(&fs::read_to_string(reference.join("proxy.ts"))?)?;
    let mut files = Vec::new();
    walk(&reference.join("app"), &mut files)?;
    let mut routes = Vec::new();
    let mut pages = Vec::new();
    let mut unknown = Vec::new();
    let client_directive = Regex::new(r#"^\s*[\"']use client[\"']\s*(?:;|\r?\n|$)"#)?;
    for file in files {
        let relative = file.strip_prefix(&reference)?;
        let route = file.file_name().is_some_and(|n| n == "route.ts");
        let page =
            file.file_name().is_some_and(|n| n == "page.tsx") && !relative.starts_with("app/api");
        if !route && !page {
            continue;
        }
        let path = url(relative);
        let source = fs::read_to_string(&file)?;
        let (access, matched) = access(&path, &lists);
        let filename = relative.to_str().ok_or("non-UTF-8 source path")?.to_owned();
        let lines = source.lines().count().to_string();
        if route {
            let methods = methods(&source)?;
            if methods.is_empty() {
                unknown.push(filename.clone());
            }
            let area = if relative.starts_with("app/api") {
                path.strip_prefix("/api/")
                    .and_then(|s| s.split('/').next())
                    .ok_or("API route missing area")?
            } else {
                "pages-routes"
            };
            let mut notes = Vec::new();
            if let Some(name) = matched {
                notes.push(format!("public:{name}"));
            }
            if path.contains("[[...") {
                notes.push("optional catch-all".into());
            }
            routes.push(vec![
                path.clone(),
                convert(&path, None),
                methods,
                access.into(),
                area.into(),
                filename,
                lines,
                "node".into(),
                notes.join("; "),
            ]);
        } else {
            let client = client_directive.is_match(&source);
            let area = path
                .trim_start_matches('/')
                .split('/')
                .next()
                .filter(|s| !s.is_empty())
                .unwrap_or("home");
            pages.push(vec![
                path.clone(),
                convert(&path, Some("sample-id")),
                if client { "yes" } else { "no" }.into(),
                access.into(),
                area.into(),
                filename,
                lines,
            ]);
        }
    }
    routes.sort_by(|a, b| a[0].cmp(&b[0]));
    pages.sort_by(|a, b| a[0].cmp(&b[0]));
    summary("route handlers", &routes, 4, 3, 276);
    summary("pages", &pages, 4, 3, 190);
    println!(
        "Methods not detected: {}",
        if unknown.is_empty() {
            "none".into()
        } else {
            unknown.join(", ")
        }
    );
    routes.insert(
        0,
        [
            "path",
            "axum_path",
            "methods",
            "access",
            "area",
            "file",
            "lines",
            "status",
            "notes",
        ]
        .map(String::from)
        .to_vec(),
    );
    pages.insert(
        0,
        [
            "path",
            "sample_url",
            "client",
            "access",
            "area",
            "file",
            "lines",
        ]
        .map(String::from)
        .to_vec(),
    );
    fs::create_dir_all(root.join("contracts"))?;
    fs::write(root.join("contracts/routes.csv"), csv(&routes))?;
    fs::write(root.join("contracts/pages.csv"), csv(&pages))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths() {
        assert_eq!(url(Path::new("app/(group)/page.tsx")), "/");
        assert_eq!(url(Path::new("app/(group)/api/[id]/route.ts")), "/api/[id]");
        for (path, axum, sample) in [
            ("/[id]", "/{id}", "/sample-id"),
            ("/[...slug]", "/{*slug}", "/a/b"),
            ("/[[...slug]]", "/{*slug}", "/a/b"),
        ] {
            assert_eq!(convert(path, None), axum);
            assert_eq!(convert(path, Some("sample-id")), sample);
        }
    }
    #[test]
    fn exported_methods() -> Result<()> {
        assert_eq!(
            methods(
                "export async function GET() {} export function POST() {} export const HEAD = handler; export { handler as DELETE, handler as OPTIONS, PUT, patch as PATCH }; "
            )?,
            "GET|HEAD|POST|PUT|PATCH|DELETE|OPTIONS"
        );
        Ok(())
    }
    #[test]
    fn proxy_regexes() -> Result<()> {
        let source = r"const TAG = [/^\/api\/tag\/[^/]+$/, /^\/x$/];
const CALLBACK = /^\/callback$/;
const UNUSED = /^\/private$/;
const PUBLIC = [...TAG, CALLBACK, /^\/signin$/];
export function proxy(req) { if (PUBLIC.some((r) => r.test(path))) return res; }";
        let lists = allowlists(source)?;
        assert_eq!(lists.len(), 3);
        assert_eq!(access("/api/tag/[id]", &lists), ("public", Some("TAG")));
        assert_eq!(access("/callback", &lists).0, "public");
        assert_eq!(access("/private", &lists).0, "signed-in");
        assert!(
            allowlists("const PUBLIC = /(/;\nfunction proxy(req) { PUBLIC.test(path) }").is_err()
        );
        Ok(())
    }
    #[test]
    fn quoting() {
        assert_eq!(quote("plain"), "plain");
        assert_eq!(quote("a,\"b\"\r\nc"), "\"a,\"\"b\"\"\r\nc\"");
        assert_eq!(csv(&[vec!["a".into(), "b".into()]]), "a,b\r\n");
    }
}
