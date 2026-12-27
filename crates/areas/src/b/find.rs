//! Find (the sidebar's search, ⌘K) over the company's own work ("cartoon" found nothing though four
//! cartoon drafts and a cartoon chat were on file; it searched only screen names). One view, `frame.find?q=`: the
//! person's chats in every agent (title and every word said), drafts, Work items, notes, ABM accounts and competitors.
//! Each hit says what it is and where it opens. A forgotten note's words never come back through it.
use super::{CompanySession, R, ViewQuery, chief::AGENT_KEYS, now_iso};
use crate::toolkit::js;
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

const EACH: usize = 6;

fn hit(kind: &str, id: String, title: &str, line: &str, agent: &str, href: String) -> Value {
    json!({ "kind": kind, "id": id, "title": js::slice(title.trim(), 90), "line": js::slice(line.trim(), 140), "agent": agent, "href": href })
}

/// Text as a person reads it: no Markdown marks, a link shows its words (re-test: "# Per My…", "[title](/agent?…)").
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("](") {
        let Some(close) = rest[i + 2..].find(')') else {
            break;
        };
        out.push_str(&rest[..i]);
        rest = &rest[i + 2 + close + 1..];
    }
    out.push_str(rest);
    out.split_whitespace()
        .map(|w| {
            w.trim_start_matches(['#', '>', '['])
                .replace(['*', '`', '[', ']'], "")
        })
        .filter(|w| !w.is_empty() && !w.chars().all(|c| matches!(c, '|' | '-' | ':')))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A few words around the first match, on one line.
fn around(text: &str, q: &str) -> String {
    let flat = plain(text);
    let low = flat.to_lowercase();
    let Some(at) = low.find(&q.to_lowercase()) else {
        return js::slice(&flat, 140);
    };
    let start = flat[..at]
        .char_indices()
        .rev()
        .nth(50)
        .map_or(0, |(i, _)| i);
    let cut = &flat[start..];
    format!(
        "{}{}",
        if start > 0 { "…" } else { "" },
        js::slice(cut, 140)
    )
}

pub async fn view(db: &PgPool, s: &CompanySession, q: &ViewQuery) -> R<Value> {
    let co = s.company_id.as_str();
    let query = js::slice(js::trim(q.param("q").unwrap_or("")), 80);
    let mut rows: Vec<Value> = vec![];
    if query.chars().count() >= 2 {
        rows = find(db, co, &s.user.id, &query).await?;
    }
    let version = i64::from(super::js_hash(&format!(
        "{query}{}",
        Value::Array(rows.clone())
    )));
    Ok(
        json!({ "version": version, "summary": { "q": query, "total": rows.len() }, "rows": rows, "nextCursor": null, "updatedAt": now_iso() }),
    )
}

pub async fn find(db: &PgPool, co: &str, user: &str, q: &str) -> R<Vec<Value>> {
    let ql = q.to_lowercase();
    let like = format!(
        "%{}%",
        q.replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    );
    let mut out: Vec<Value> = vec![];

    // Chats, every agent (Past chats' own search: title, then any message).
    let mut chats: Vec<Value> = vec![];
    for agent in AGENT_KEYS {
        for c in super::chat_store::list(db, co, user, agent, q, false)
            .await
            .unwrap_or_default()
        {
            chats.push(c);
        }
    }
    chats.sort_by(|a, b| js::string(&b["updatedAt"]).cmp(&js::string(&a["updatedAt"])));
    for c in chats.into_iter().take(EACH) {
        let (title, line) = (js::string(&c["title"]), js::string(&c["line"]));
        if title.trim().is_empty() {
            continue;
        }
        let agent = js::string(&c["agent"]);
        out.push(hit(
            "chat",
            js::string(&c["id"]),
            &title,
            &around(&line, q),
            &agent,
            format!("/agent/{agent}"),
        ));
    }

    // Drafts written in chats (title or text).
    let drafts = super::records::of_kind(db, co, "frame.DRAFT")
        .await
        .unwrap_or_default();
    let mut n = 0;
    for r in drafts {
        let v = &r.doc["value"];
        let (title, body) = (js::string(&v["title"]), js::string(&v["body"]));
        if !title.to_lowercase().contains(&ql) && !body.to_lowercase().contains(&ql) {
            continue;
        }
        let agent = v["agent"]
            .as_str()
            .filter(|a| AGENT_KEYS.contains(a))
            .unwrap_or("chief");
        let id = js::string(&v["id"]);
        out.push(hit(
            "draft",
            id.clone(),
            &title,
            &around(&body, q),
            agent,
            format!("/agent/{agent}?open=draft:{id}"),
        ));
        n += 1;
        if n >= EACH {
            break;
        }
    }

    // Work: what needs a person or is waiting (drafts saved to an agent's own tab, like LinkedIn posts, are here too).
    let work = sqlx::query(
        "select id, agent, title, sub, primary_action->>'open' as open from needs_attention
          where company_id = $1::uuid and grp <> 'done' and (title ilike $2 or sub ilike $2)
          order by created_at desc limit $3",
    )
    .bind(co)
    .bind(&like)
    .bind(EACH as i64)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    for r in work {
        let id: String = r.get("id");
        // A chat draft is already listed above.
        if id.starts_with("chief:draft:") {
            continue;
        }
        let agent: String = r.get("agent");
        let agent = if AGENT_KEYS.contains(&agent.as_str()) {
            agent
        } else {
            "chief".into()
        };
        let open: Option<String> = r.get("open");
        let href = match open {
            Some(o) => format!("/agent/{agent}?open={}", urlencoding(&o)),
            None => "/agent?open=work".to_owned(),
        };
        let title: String = r.get("title");
        let sub: Option<String> = r.get("sub");
        out.push(hit(
            "work",
            id,
            &super::work_shape::clean_title(&title).0,
            &sub.unwrap_or_default(),
            &agent,
            href,
        ));
    }

    // Notes the agents keep (Settings › Memory), never a forgotten or replaced one.
    let notes = sqlx::query(
        "select id::text as id, text from memory_notes
          where company_id = $1::uuid and (user_id is null or user_id::text = $2) and forgotten_at is null and replaced_at is null
            and text ilike $3 order by updated_at desc limit $4",
    )
    .bind(co)
    .bind(super::chat_store::who(user))
    .bind(&like)
    .bind(EACH as i64)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    for r in notes {
        let text: String = r.get("text");
        out.push(hit(
            "note",
            r.get("id"),
            &around(&text, q),
            "",
            "chief",
            "/agent?open=company:memory".into(),
        ));
    }

    // ABM accounts.
    let accounts = sqlx::query(
        "select id, name, domain from abm_accounts where company_id = $1 and excluded is null
            and (name ilike $2 or domain ilike $2) order by score desc, name limit $3",
    )
    .bind(co)
    .bind(&like)
    .bind(EACH as i64)
    .fetch_all(db)
    .await
    .unwrap_or_default();
    for r in accounts {
        let (id, name, domain): (String, String, String) =
            (r.get("id"), r.get("name"), r.get("domain"));
        out.push(hit(
            "account",
            id,
            if name.trim().is_empty() {
                &domain
            } else {
                &name
            },
            &domain,
            "abm",
            // By website: ABM's own list keeps its own ids, so this one's said "isn't on your list".
            format!("/agent/abm?open=account:{}", urlencoding(&domain)),
        ));
    }

    // Competitors: the one list every screen reads (Settings › Competitors, Search, Library).
    for c in super::search::competitor_list(db, co)
        .await
        .into_iter()
        .filter(|c| {
            js::string(&c["name"]).to_lowercase().contains(&ql)
                || js::string(&c["domain"]).to_lowercase().contains(&ql)
        })
        .take(EACH)
    {
        let (name, domain) = (js::string(&c["name"]), js::string(&c["domain"]));
        out.push(hit(
            "competitor",
            domain.clone(),
            &name,
            &domain,
            "search",
            format!("/agent/search?open=report:{}", urlencoding(&domain)),
        ));
    }
    Ok(out)
}

/// The few characters a panel id can carry that a link can't.
fn urlencoding(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b':' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn around_shows_the_match() {
        let long = format!(
            "{} cartoon series plan {}",
            "word ".repeat(40),
            "more ".repeat(40)
        );
        assert_eq!(
            plain(
                "## The idea\nThe plan is saved: [Per My Last Sync](/agent?open=draft:d-1). **Bold** `x`"
            ),
            "The idea The plan is saved: Per My Last Sync. Bold x"
        );
        assert_eq!(plain("Day | Post\n|---|---|\nMon | Hi"), "Day Post Mon Hi");
        let a = around(&long, "Cartoon");
        assert!(a.starts_with('…') && a.contains("cartoon series"));
        assert_eq!(around("A short line", "zzz"), "A short line");
    }

    #[test]
    fn links_keep_panel_ids() {
        assert_eq!(urlencoding("draft:d-1 2"), "draft:d-1%202");
        assert_eq!(urlencoding("é"), "%C3%A9");
    }
}
