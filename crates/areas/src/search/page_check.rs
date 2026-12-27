//! After a page is published, and every week (Node `pipeline/search/page-check.ts`): read its live copy
//! (a free fetch) and compare the parts Google reads with the first good look. A CMS, a theme change or a plugin can
//! quietly add noindex, point the canonical elsewhere, drop the description or the structured data; this says so in
//! plain words and leaves one card per page in Search to fix it.
use super::Search;
use super::readiness::{canonical_of, json_ld_types, meta, title_of, visible_text, word_count};
use super::sitemap::{self, GetOpts};
use super::tracking::host_of;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::LazyLock;

/// What Google reads on a page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    pub status: u16,
    pub final_url: String,
    pub title: Option<String>,
    pub description: Option<String>,
    pub canonical: Option<String>,
    pub noindex: bool,
    pub h1: Option<String>,
    pub h1s: usize,
    pub schema: Vec<String>,
    pub words: usize,
    pub at: String,
}
/// One change for the worse, in plain words.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Issue {
    pub part: String,
    pub level: String,
    pub was: String,
    pub now: String,
    pub say: String,
}
fn issue(
    part: &str,
    level: &str,
    was: impl Into<String>,
    now: impl Into<String>,
    say: impl Into<String>,
) -> Issue {
    Issue {
        part: part.into(),
        level: level.into(),
        was: was.into(),
        now: now.into(),
        say: say.into(),
    }
}

fn strip(s: &str) -> String {
    static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").expect("re"));
    static WS: LazyLock<Regex> = LazyLock::new(|| super::jre(r"\s+", ""));
    let t = TAG.replace_all(s, " ").replace("&nbsp;", " ");
    WS.replace_all(&t, " ").trim().to_owned()
}
/// What Google reads on a page, from its HTML.
pub fn look_of(html: &str, status: u16, final_url: &str, at: &str) -> Look {
    static H1: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?is)<h1\b[^>]*>(.*?)</h1>").expect("re"));
    static NOINDEX: LazyLock<Regex> = LazyLock::new(|| super::jre(r"\bnoindex\b", ""));
    let h1s: Vec<String> = H1
        .captures_iter(html)
        .map(|m| strip(&m[1]))
        .filter(|x| !x.is_empty())
        .collect();
    let robots = format!(
        "{} {}",
        meta(html, "robots").unwrap_or_default(),
        meta(html, "googlebot").unwrap_or_default()
    )
    .to_lowercase();
    let mut schema = json_ld_types(html).0;
    schema.sort();
    schema.dedup();
    Look {
        status,
        final_url: final_url.into(),
        title: title_of(html),
        description: meta(html, "description"),
        canonical: canonical_of(html),
        noindex: NOINDEX.is_match(&robots),
        h1: h1s.first().cloned(),
        h1s: h1s.len(),
        schema,
        words: word_count(&visible_text(html)),
        at: at.into(),
    }
}

fn same_url(a: &str, b: &str) -> bool {
    static SCHEME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^https?://(www\.)?").expect("re"));
    static TAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[?#].*$").expect("re"));
    let n = |x: &str| {
        let x = SCHEME.replace(x, "");
        let x = TAIL.replace(&x, "");
        x.trim_end_matches('/').to_lowercase()
    };
    n(a) == n(b)
}
fn q2(s: Option<&str>) -> String {
    match s {
        Some(s) if !s.is_empty() => {
            let n = s.encode_utf16().count();
            if n > 90 {
                format!(
                    "“{}…”",
                    String::from_utf16_lossy(&s.encode_utf16().take(90).collect::<Vec<_>>())
                )
            } else {
                format!("“{s}”")
            }
        }
        _ => "none".into(),
    }
}
fn some(s: &Option<String>) -> Option<&str> {
    s.as_deref().filter(|x| !x.is_empty())
}

/// What changed for the worse since the first look, in plain words. Wording changes to title/description are Minor.
pub fn compare(base: Option<&Look>, now: &Look, url: &str) -> Vec<Issue> {
    let mut out = vec![];
    if now.status == 0 {
        return vec![issue(
            "Page",
            "Blocker",
            "online",
            "no answer",
            "The page didn't answer. Check that it's still published.",
        )];
    }
    if now.status >= 400 {
        return vec![issue(
            "Page",
            "Blocker",
            base.map_or(200, |b| b.status).to_string(),
            now.status.to_string(),
            format!("The page returns {}: Google will drop it.", now.status),
        )];
    }
    if now.noindex && !base.is_some_and(|b| b.noindex) {
        out.push(issue(
            "Noindex",
            "Blocker",
            "indexable",
            "noindex",
            "The page now tells Google not to show it (noindex).",
        ));
    }
    if let Some(c) = some(&now.canonical)
        && !same_url(c, &now.final_url)
        && !same_url(c, url)
        && base.is_none_or(|b| match some(&b.canonical) {
            None => true,
            Some(bc) => same_url(bc, &b.final_url) || same_url(bc, url),
        })
    {
        out.push(issue(
            "Canonical",
            "Blocker",
            base.and_then(|b| b.canonical.clone())
                .unwrap_or_else(|| "this page".into()),
            c,
            format!("The page now points Google to another address ({c}), so this one won't rank."),
        ));
    }
    if !same_url(&now.final_url, url) && base.is_none_or(|b| same_url(&b.final_url, url)) {
        out.push(issue(
            "Address",
            "Major",
            url,
            now.final_url.clone(),
            format!("The page now redirects to {}.", now.final_url),
        ));
    }
    let Some(base) = base else {
        return out;
    };
    match (some(&base.title), some(&now.title)) {
        (Some(b), None) => out.push(issue(
            "Title",
            "Major",
            q2(Some(b)),
            "none",
            "The page lost its title.",
        )),
        (Some(b), Some(n)) if b != n => out.push(issue(
            "Title",
            "Minor",
            q2(Some(b)),
            q2(Some(n)),
            "The title changed.",
        )),
        _ => {}
    }
    match (some(&base.description), some(&now.description)) {
        (Some(b), None) => out.push(issue(
            "Description",
            "Major",
            q2(Some(b)),
            "none",
            "The page lost its description (the text under the link in Google).",
        )),
        (Some(b), Some(n)) if b != n => out.push(issue(
            "Description",
            "Minor",
            q2(Some(b)),
            q2(Some(n)),
            "The description changed.",
        )),
        _ => {}
    }
    if let Some(b) = some(&base.h1)
        && some(&now.h1).is_none()
    {
        out.push(issue(
            "H1",
            "Major",
            q2(Some(b)),
            "none",
            "The page lost its main heading (H1).",
        ));
    }
    if now.h1s > 1 && base.h1s <= 1 {
        out.push(issue(
            "H1",
            "Minor",
            "1",
            now.h1s.to_string(),
            format!("The page now has {} main headings (H1).", now.h1s),
        ));
    }
    let lost: Vec<&String> = base
        .schema
        .iter()
        .filter(|t| !now.schema.contains(t))
        .collect();
    if !lost.is_empty() {
        out.push(issue(
            "Structured data",
            "Major",
            base.schema.join(", "),
            if now.schema.is_empty() {
                "none".into()
            } else {
                now.schema.join(", ")
            },
            format!(
                "Structured data is gone: {}.",
                lost.iter()
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        ));
    }
    if base.words >= 300 && (now.words as f64) < base.words as f64 * 0.5 {
        out.push(issue(
            "Text",
            "Major",
            format!("{} words", base.words),
            format!("{} words", now.words),
            format!(
                "Most of the text is gone ({} → {} words).",
                base.words, now.words
            ),
        ));
    }
    out
}

/// What [`check_page`] found.
pub struct Checked {
    pub look: Look,
    pub issues: Vec<Issue>,
    pub first: bool,
}
/// Reads one live page and records the result: the first good look is the baseline. Changes Google cares about
/// leave a card in Search.
pub async fn check_page(
    s: &Search,
    company: &str,
    url: &str,
    page_id: Option<&str>,
) -> Result<Checked, sqlx::Error> {
    let site = host_of(url);
    let g = sitemap::get(s, url, &site, &GetOpts::default()).await;
    let at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let look = look_of(
        &g.text,
        g.status,
        if g.url.is_empty() { url } else { &g.url },
        &at,
    );
    let base: Option<Look> = sqlx::query_scalar::<_, Option<Value>>(
        "select baseline from page_seo_checks where company_id = $1 and url = $2",
    )
    .bind(company)
    .bind(url)
    .fetch_optional(&s.db)
    .await?
    .flatten()
    .and_then(|v| serde_json::from_value(v).ok());
    let issues = compare(base.as_ref(), &look, url);
    // The baseline is the first look that loaded without blockers (a 404 on the first try doesn't become "normal").
    let new_base = match &base {
        Some(b) => Some(b.clone()),
        None if (200..300).contains(&g.status) && !issues.iter().any(|i| i.level == "Blocker") => {
            Some(look.clone())
        }
        None => None,
    };
    sqlx::query(
        "insert into page_seo_checks (company_id, url, page_id, baseline, last, issues, checked_at) values ($1, $2, $3, $4, $5, $6, now())
         on conflict (company_id, url) do update set page_id = coalesce(excluded.page_id, page_seo_checks.page_id), baseline = coalesce(page_seo_checks.baseline, excluded.baseline), last = excluded.last, issues = excluded.issues, checked_at = now()",
    )
    .bind(company)
    .bind(url)
    .bind(page_id)
    .bind(new_base.as_ref().map(|b| json!(b)))
    .bind(json!(look))
    .bind(json!(issues))
    .execute(&s.db)
    .await?;
    let serious: Vec<&Issue> = issues.iter().filter(|i| i.level != "Minor").collect();
    if let Some(first) = serious.first() {
        let more = if serious.len() > 1 {
            format!(" and {} more", serious.len() - 1)
        } else {
            String::new()
        };
        let title: String = format!(
            "Published page changed: {}{more}",
            first.part.to_lowercase()
        )
        .chars()
        .take(160)
        .collect();
        let reasoning = json!({
            "saw": serious.iter().map(|i| i.say.as_str()).collect::<Vec<_>>().join(" "),
            "matters": "Google reads these parts to decide whether and how to show the page.",
            "suggest": "Fix it in your website's editor, then check again.",
            "ifYes": "We check it again next week, or press Check now.",
            "ifNo": "The page may drop out of Google or show the wrong text.",
            "source": "Published pages check",
            "href": url,
        });
        let mut b = [0u8; 8];
        getrandom::fill(&mut b).expect("the system random number source failed");
        let id: String = b.iter().map(|x| format!("{x:02x}")).collect();
        sqlx::query(
            "insert into todo_cards (id, company_id, agent, kind, title, reasoning, action, source, ref) values ($1, $2, 'search', 'fix', $3, $4::jsonb, null, 'Published pages check', $5) on conflict do nothing",
        )
        .bind(format!("td_{id}"))
        .bind(company)
        .bind(title)
        .bind(reasoning)
        .bind(format!("seo:{url}:{}", &look.at[..10]))
        .execute(&s.db)
        .await?;
    }
    let first = base.is_none() && new_base.is_some();
    Ok(Checked {
        look,
        issues,
        first,
    })
}

/// Published pages of the company's Search plan with a live address: (live url, page id).
pub fn published(doc: &Value) -> Vec<(String, String)> {
    doc["pages"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter(|p| p["state"] == "published")
                .filter_map(|p| {
                    let u = p["publish"]["liveUrl"].as_str().filter(|u| !u.is_empty())?;
                    Some((u.to_owned(), p["id"].as_str().unwrap_or("").to_owned()))
                })
                .collect()
        })
        .unwrap_or_default()
}
/// Every published page of the company's Search plan (up to 200). Free (plain page reads). (checked, with issues).
pub async fn check_published(s: &Search, company: &str) -> (usize, usize) {
    let doc = s.doc(company).await.unwrap_or(Value::Null);
    let pages = published(&doc);
    let mut with_issues = 0;
    for (url, id) in pages.iter().take(200) {
        match check_page(
            s,
            company,
            url,
            Some(id).filter(|x| !x.is_empty()).map(|x| x.as_str()),
        )
        .await
        {
            Ok(r) if r.issues.iter().any(|i| i.level != "Minor") => with_issues += 1,
            Ok(_) => {}
            Err(e) => eprintln!("page check {company}: {e}"),
        }
    }
    (pages.len(), with_issues)
}
