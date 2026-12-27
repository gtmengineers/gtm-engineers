//! Every chat the person had lately, one line each (day, agent, what it was about and what was decided): so an agent
//! asked "what have I started?" or "where are we on X?" sees all of their work, not only the last few chats and the
//! messages a keyword search happens to find (with 60 chats, the prompt held 2 of the 8
//! projects the person had started). The line is the chat's own summary from the memory upkeep; a chat not summed up
//! yet shows its first ask and its last answer. Nothing the person asked to forget goes in (`memory::scrub`).
use super::memory;
use chrono::{DateTime, Utc};

use sqlx::{PgPool, Row};

/// How far back the list goes.
pub const DAYS: i32 = 120;
/// Its size in the prompt; when the list is longer the prompt says how many older chats are left out (never silent).
pub const BUDGET: usize = 24_000;

fn one_line(s: &str, max: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= max {
        return s;
    }
    let cut: String = s.chars().take(max).collect();
    format!("{}…", cut.trim_end())
}

/// The list as a prompt block ("" when the person has no other chats).
pub async fn block(db: &PgPool, co: &str, user: &str, chat: &str) -> String {
    match lines(db, co, user, chat).await {
        Ok(b) => b,
        Err(e) => {
            eprintln!("chat index: {e}");
            String::new()
        }
    }
}

async fn lines(db: &PgPool, co: &str, user: &str, chat: &str) -> Result<String, super::Error> {
    if user.is_empty() {
        return Ok(String::new());
    }
    let rows = sqlx::query(
        "select c.id, c.agent, c.title, c.summary, c.updated_at,
                (select text from chat_message m where m.company_id = c.company_id and m.chat_id = c.id and m.role = 'user'
                  order by seq limit 1) as first_ask,
                (select text from chat_message m where m.company_id = c.company_id and m.chat_id = c.id and m.role = 'assistant'
                  order by seq desc limit 1) as last_answer
           from chat c
          where c.company_id = $1::uuid and c.user_id::text = $2 and c.id <> $3 and c.archived_at is null
            and c.updated_at > now() - make_interval(days => $4)
            and exists (select 1 from chat_message m where m.company_id = c.company_id and m.chat_id = c.id)
          order by c.updated_at desc",
    )
    .bind(co)
    .bind(user)
    .bind(chat)
    .bind(DAYS)
    .fetch_all(db)
    .await?;
    if rows.is_empty() {
        return Ok(String::new());
    }
    // Without what the person asked to forget (`memory::forgotten_facts`). Unread: no list at all (`block` leaves it
    // out), never one with the forgotten facts in it.
    let gone = memory::forgotten_facts(db, co).await?;
    let scrub = |t: &str| memory::scrub(&gone, t);
    let total = rows.len();
    let mut out = vec![];
    let mut used = 0;
    for r in &rows {
        let agent: String = r.get("agent");
        let at: DateTime<Utc> = r.get("updated_at");
        let title: Option<String> = r.get("title");
        // Cleaned before anything is shortened, so a sentence is never judged by half of it.
        let summary = r.get::<Option<String>, _>("summary").map(|t| scrub(&t));
        let body = match summary.filter(|s| !s.trim().is_empty()) {
            Some(s) => one_line(&s, 320),
            None => {
                let said = |k: &str| {
                    r.get::<Option<String>, _>(k)
                        .map(|t| scrub(&t))
                        .filter(|t| !t.trim().is_empty())
                };
                let (first, last) = (said("first_ask"), said("last_answer"));
                [
                    first.map(|f| format!("asked: {}", one_line(&f, 160))),
                    last.map(|l| format!("last answer: {}", one_line(&l, 220))),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · ")
            }
        };
        if body.trim().is_empty() {
            continue;
        }
        let title = title
            .filter(|t| !t.trim().is_empty())
            .map(|t| scrub(&t))
            .filter(|t| !t.trim().is_empty())
            .map(|t| format!(" \"{}\"", one_line(&t, 80)))
            .unwrap_or_default();
        let l = format!(
            "- {} · {}{title}: {body}",
            at.format("%b %-d"),
            memory::agent_name(&agent)
        );
        if used + l.chars().count() + 1 > BUDGET {
            break;
        }
        used += l.chars().count() + 1;
        out.push(l);
    }
    if out.is_empty() {
        return Ok(String::new());
    }
    let left = total - out.len();
    let more = if left > 0 {
        format!("\n({left} older chats not listed: search_chat finds them.)")
    } else {
        String::new()
    };
    Ok(format!(
        "Every chat this person had with you and the other agents in the last {DAYS} days ({total}, newest first; one \
         line each). When they ask what they started, what's open or where something stands, go through ALL of these, \
         not only the newest; a later line about the same thing is the current state; use search_chat for the details:\n{}{more}",
        out.join("\n")
    ))
}

/// `background` with the chat list put in before its closing rules (so "use everything above" covers it).
pub fn with_index(background: String, index: &str) -> String {
    if index.is_empty() {
        return background;
    }
    match background.strip_suffix(memory::RULES) {
        Some(head) => format!("{}\n\n{index}\n\n{}", head.trim_end(), memory::RULES),
        None => format!("{background}\n\n{index}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn index_goes_before_the_rules() {
        let bg = format!("Company: X.\n\n{}", memory::RULES);
        let out = with_index(bg, "Every chat …");
        assert!(out.ends_with(memory::RULES));
        assert!(out.contains("Every chat") && out.find("Every chat") < out.find(memory::RULES));
        assert_eq!(with_index("A".into(), ""), "A");
        assert_eq!(one_line("a\n b   c", 10), "a b c");
        assert_eq!(one_line("abcdefghijkl", 5), "abcde…");
    }
}
