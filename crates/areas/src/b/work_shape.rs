//! Work, shaped for a person ("fails the 5-second test"). The rows come from `wh_mart.work`; this adds
//! what each item is and what to do with it, the right agent's face, the chat (project) it came from, a title without a
//! doubled "Draft ready: Guide: …" prefix, and folds older versions of the same piece under the newest one, so 27
//! "need you" items with v1 / v2 / final side by side read as the pieces that actually need a look.
use crate::toolkit::js;
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use std::collections::{HashMap, HashSet};

/// "Draft ready: Guide: How to…" → ("Guide: How to…", Some("draft")). Only the leading "<What> ready:" goes.
pub fn clean_title(title: &str) -> (String, Option<String>) {
    let t = title.trim();
    // "Approve post: Mon: …": the line under it already says what to do (doubled prefixes).
    for verb in ["Approve post:", "Review post:", "Approve:", "Review:"] {
        if let Some(rest) = t.strip_prefix(verb)
            && !rest.trim().is_empty()
        {
            return clean_title(rest);
        }
    }
    if let Some((head, rest)) = t.split_once(':') {
        let head = head.trim();
        let mut words = head.split_whitespace();
        if let (Some(what), Some("ready"), None) = (words.next(), words.next(), words.next())
            && !rest.trim().is_empty()
        {
            return (rest.trim().to_owned(), Some(what.to_lowercase()));
        }
    }
    (t.to_owned(), None)
}

/// What it is, in a marketer's words, from the draft's kind (or the title's "<What> ready") and the agent.
pub fn kind_label(kind: Option<&str>, agent: &str) -> &'static str {
    match (kind.unwrap_or(""), agent) {
        ("post", _) | (_, "linkedin") => "LinkedIn post",
        ("email", "newsletter") => "Newsletter",
        ("email", _) => "Email",
        ("plan", _) => "Plan",
        ("article", _) => "Article",
        (_, "newsletter") => "Newsletter",
        (_, "outbound") => "Email sequence",
        (_, "abm") => "ABM",
        (_, "creatives") => "Creative",
        (_, "pr") => "Pitch",
        (_, "ads") => "Ad",
        _ => "Draft",
    }
}

/// The one thing to do with it, after "<Kind> · ".
pub fn todo_line(kind: &str) -> &'static str {
    match kind {
        "LinkedIn post" => "Read it, then approve it to schedule",
        "Plan" => "Read it, then say go in the chat",
        "Email" | "Newsletter" | "Email sequence" => "Read it, then approve or copy it",
        _ => "Read it, edit it or copy it",
    }
}

const VERSION_WORDS: [&str; 12] = [
    "v1", "v2", "v3", "v4", "final", "draft", "updated", "revised", "version", "new", "latest",
    "copy",
];
const STOP: [&str; 22] = [
    "a", "an", "the", "of", "for", "to", "and", "or", "in", "on", "with", "our", "your", "we",
    "you", "is", "it", "at", "by", "from", "this", "that",
];

/// The words that name the piece: lower case, no version words or small words.
fn words(name: &str) -> Vec<String> {
    name.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '-')
        .filter(|w| !w.is_empty())
        .filter(|w| !VERSION_WORDS.contains(w) && !STOP.contains(w))
        .filter(|w| {
            !(w.len() > 1 && w.starts_with('v') && w[1..].chars().all(|c| c.is_ascii_digit()))
        })
        .map(str::to_owned)
        .collect()
}

/// Two titles name the same piece: most of the shorter one's words are in the longer one, and their numbers agree
/// (a "Jan 5" post and a "Jan 7" post are two posts). `loose`: both came from the same chat, as the same kind.
pub fn same_piece(a: &str, b: &str, loose: bool) -> bool {
    let (wa, wb) = (words(a), words(b));
    let (sa, sb): (HashSet<&str>, HashSet<&str>) = (
        wa.iter().map(String::as_str).collect(),
        wb.iter().map(String::as_str).collect(),
    );
    let (small, big) = if sa.len() <= sb.len() {
        (&sa, &sb)
    } else {
        (&sb, &sa)
    };
    if small.len() < 2 {
        return false;
    }
    let num = |w: &str| w.chars().all(|c| c.is_ascii_digit());
    if !small.iter().filter(|w| num(w)).all(|n| big.contains(n)) {
        return false;
    }
    let shared = small.iter().filter(|w| big.contains(*w)).count() as f64;
    shared / small.len() as f64 >= if loose { 0.5 } else { 0.75 }
}

/// Folds older versions under the newest one, among items that need a person. Rows are newest first within a group
/// (`work_rows` order), so the first of a family stays and the rest go into its `older` list.
pub fn fold_versions(rows: Vec<Value>) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::with_capacity(rows.len());
    for r in rows {
        let foldable = r["group"] == json!("needs")
            && r["name"].is_string()
            && r["primary"]["open"].is_string();
        // The same thing twice (a post's "draft" and "approve" items both open post:X): one line, no "older version".
        let open = r["primary"]["open"].as_str().unwrap_or("");
        if foldable
            && out.iter().any(|k| {
                k["group"] == json!("needs") && k["primary"]["open"].as_str() == Some(open)
            })
        {
            continue;
        }
        // Two pages are two pages, however alike their titles.
        let into = (foldable && !open.starts_with("page:"))
            .then(|| {
                out.iter().position(|k| {
                    k["group"] == json!("needs")
                        && k["primary"]["open"].is_string()
                        && k["kind"] == r["kind"]
                        && same_piece(
                            k["name"].as_str().unwrap_or(""),
                            r["name"].as_str().unwrap_or(""),
                            k["chat"].is_string() && k["chat"] == r["chat"],
                        )
                })
            })
            .flatten();
        match into {
            Some(i) => {
                let old = json!({ "id": r["id"], "name": r["name"], "open": r["primary"]["open"] });
                match out[i]["older"].as_array_mut() {
                    Some(a) => a.push(old),
                    None => out[i]["older"] = json!([old]),
                }
            }
            None => out.push(r),
        }
    }
    out
}

/// Adds name, kind, the line of what to do, the right agent, and the chat it came from to each row, then folds versions.
pub async fn shape(db: &PgPool, co: &str, rows: Vec<Value>) -> Vec<Value> {
    // Where each needs-you item came from: its job's chat (title), and for a chat draft the agent that wrote it.
    let ids: Vec<String> = rows
        .iter()
        .filter(|r| r["group"] == json!("needs"))
        .filter_map(|r| r["id"].as_str().map(str::to_owned))
        .collect();
    let mut from: HashMap<String, (Option<String>, Option<String>)> = HashMap::new();
    if !ids.is_empty()
        && let Ok(found) = sqlx::query(
            "select n.id, c.id as chat, nullif(trim(c.title), '') as chat_title
               from needs_attention n
               left join jobs j on j.company_id = n.company_id and n.source = 'job:' || j.id::text
               left join chat c on c.company_id = n.company_id and c.id = coalesce(j.chat_id, j.input->>'chatId')
              where n.company_id = $1::uuid and n.id = any($2)",
        )
        .bind(co)
        .bind(&ids)
        .fetch_all(db)
        .await
    {
        for r in found {
            from.insert(r.get("id"), (r.get("chat"), r.get("chat_title")));
        }
    }
    let drafts: HashMap<String, (String, String)> = super::records::of_kind(db, co, "frame.DRAFT")
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|r| {
            let v = &r.doc["value"];
            Some((
                js::string(&v["id"]),
                (
                    v["agent"].as_str()?.to_owned(),
                    v["kind"].as_str().unwrap_or("other").to_owned(),
                ),
            ))
        })
        .collect();
    let rows = rows
        .into_iter()
        .map(|mut r| {
            if r["group"] != json!("needs") {
                return r;
            }
            let id = js::string(&r["id"]);
            let (name, said) = clean_title(r["title"].as_str().unwrap_or(""));
            let mut kind = said;
            if let Some(d) = id.strip_prefix("chief:draft:").and_then(|d| drafts.get(d)) {
                if super::chief::AGENT_KEYS.contains(&d.0.as_str()) {
                    r["agent"] = json!(d.0);
                }
                kind = Some(d.1.clone());
            }
            let agent = js::string(&r["agent"]);
            let label = kind_label(kind.as_deref(), &agent);
            if r["primary"]["open"].is_string() {
                // An article's card says its own line: what to fix first, or that it only needs a place to go.
                let article = ["review:", "publish:"].iter().any(|p| id.starts_with(p));
                r["kind"] = json!(if article { "Article" } else { label });
                if !article {
                    r["sub"] = json!(format!("{label} · {}", todo_line(label)));
                }
            }
            r["name"] = json!(name);
            if let Some((chat, title)) = from.get(&id) {
                if let Some(c) = chat {
                    r["chat"] = json!(c);
                }
                if let Some(t) = title {
                    r["project"] = json!(js::slice(t, 60));
                }
            }
            r
        })
        .collect();
    fold_versions(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_only_the_ready_prefix() {
        assert_eq!(
            clean_title("Draft ready: Guide: How to run a series"),
            ("Guide: How to run a series".into(), Some("draft".into()))
        );
        assert_eq!(
            clean_title("Email ready: Newsletter, Jan 7: Do this math"),
            (
                "Newsletter, Jan 7: Do this math".into(),
                Some("email".into())
            )
        );
        assert_eq!(
            clean_title("Approve 3 accounts: Acme"),
            ("Approve 3 accounts: Acme".into(), None)
        );
        assert_eq!(clean_title("Draft ready:"), ("Draft ready:".into(), None));
        assert_eq!(
            clean_title("Approve post: Wed Dec 30: Do this math"),
            ("Wed Dec 30: Do this math".into(), None)
        );
    }

    #[test]
    fn the_same_item_twice_is_one_line() {
        // A post's draft and approve items both open post:X and showed "1 older version".
        let mut a = need(
            "linkedin:approve:x",
            "Wed Dec 30: Do this math",
            "LinkedIn post",
            None,
        );
        a["primary"]["open"] = json!("post:x");
        let mut b = need(
            "linkedin:draft:x",
            "Wed Dec 30: Do this math",
            "LinkedIn post",
            None,
        );
        b["primary"]["open"] = json!("post:x");
        let out = fold_versions(vec![a, b]);
        assert_eq!(out.len(), 1);
        assert!(out[0]["older"].is_null());
    }

    #[test]
    fn versions_of_one_piece_match_and_different_pieces_dont() {
        // The report's own rows.
        assert!(same_piece(
            "Newsletter, Jan 7 v2",
            "Newsletter issue 1, Jan 7 (final)",
            false
        ));
        assert!(!same_piece(
            "Tue Jan 5: The best email finder misses 6 in 10",
            "Thu Jan 7: The break-even math on a seat",
            false
        ));
        assert!(!same_piece(
            "LinkedIn post, Jan 5",
            "LinkedIn post, Jan 7",
            true
        ));
        assert!(!same_piece(
            "Video system: short clips and ads",
            "Content system: blog and posts",
            false
        ));
        assert!(same_piece(
            "Cartoon series plan",
            "Cartoon series plan, updated",
            false
        ));
    }

    fn need(id: &str, name: &str, kind: &str, chat: Option<&str>) -> Value {
        let mut v = json!({ "id": id, "group": "needs", "name": name, "kind": kind, "primary": { "label": "Open the draft", "open": format!("draft:{id}") } });
        if let Some(c) = chat {
            v["chat"] = json!(c);
        }
        v
    }

    #[test]
    fn older_versions_fold_under_the_newest() {
        let rows = vec![
            need(
                "a",
                "Newsletter issue 1, Jan 7 (final)",
                "Newsletter",
                Some("c1"),
            ),
            need(
                "b",
                "Founder post: why we went open source",
                "LinkedIn post",
                Some("c1"),
            ),
            need("c", "Newsletter, Jan 7 v2", "Newsletter", Some("c1")),
            need("d", "Newsletter, Jan 7", "Newsletter", Some("c1")),
            need("e", "Newsletter, Jan 7", "Plan", Some("c1")),
            json!({ "id": "s", "group": "scheduled", "title": "Weekly report" }),
        ];
        let out = fold_versions(rows);
        let ids: Vec<&str> = out.iter().map(|r| r["id"].as_str().expect("str")).collect();
        assert_eq!(ids, ["a", "b", "e", "s"]);
        let older: Vec<&str> = out[0]["older"]
            .as_array()
            .expect("older")
            .iter()
            .map(|o| o["id"].as_str().expect("str"))
            .collect();
        assert_eq!(older, ["c", "d"]);
        assert_eq!(out[0]["older"][0]["open"], json!("draft:c"));
    }

    #[test]
    fn every_kind_has_a_plain_todo() {
        for k in [
            "linkedin",
            "newsletter",
            "outbound",
            "abm",
            "creatives",
            "pr",
            "ads",
            "chief",
            "search",
        ] {
            let l = kind_label(None, k);
            assert!(!todo_line(l).is_empty());
        }
        assert_eq!(kind_label(Some("post"), "chief"), "LinkedIn post");
        assert_eq!(kind_label(Some("email"), "newsletter"), "Newsletter");
    }
}
