use regex::{Captures, Regex};
use std::sync::LazyLock;
static WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[A-Za-z&][A-Za-z0-9&'’.-]*").expect("constant regex"));
const SMALL: &[&str] = &[
    "of", "and", "the", "for", "to", "in", "at", "on", "a", "an", "by", "with", "or", "&",
];
const UPPER: &[&str] = &[
    "ceo", "cto", "coo", "cfo", "cmo", "cro", "cio", "ciso", "cpo", "cso", "vp", "svp", "evp",
    "avp", "gm", "hr", "it", "pr", "ux", "ui", "qa", "seo", "gtm", "b2b", "saas", "smb", "emea",
    "apac", "us", "uk", "ai", "ml", "bd", "sdr", "bdr", "ae", "csm", "revops", "pmm",
];
pub fn job_title(t: &str) -> String {
    let t = t
        .split(crate::js::whitespace)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let mut first = true;
    WORD.replace_all(&t, |c: &Captures<'_>| {
        let w = &c[0];
        let low = w.to_lowercase();
        let is_first = first;
        first = false;
        if low == "saas" {
            return "SaaS".to_owned();
        }
        if low == "revops" {
            return "RevOps".to_owned();
        }
        if UPPER.contains(&low.as_str()) {
            return low.to_uppercase();
        }
        if !is_first && SMALL.contains(&low.as_str()) {
            return low;
        }
        if w.bytes().any(|b| b.is_ascii_lowercase())
            && w.bytes().skip(1).any(|b| b.is_ascii_uppercase())
        {
            return w.to_owned();
        }
        let mut s = low;
        s[..1].make_ascii_uppercase();
        s
    })
    .into_owned()
}
