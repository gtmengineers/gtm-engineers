//! Agent chats as rows: a header row per chat (`chat`) and one row per message (`chat_message`), appended
//! only. A message's seq is handed out under the chat row's lock, so two windows sending at once both keep their
//! message; a send's client key is unique per chat, so a double click gets the first message back. Long chats get dated
//! summaries (`chat_summary`), each built from the original messages of one recorded range. Past chats (list, rename,
//! archive, delete), paging, and full-text search over the person's messages (`search_chat`) live here too.
use super::{Error, R};
use crate::toolkit::js;
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};

/// Messages per page on screen.
pub const PAGE: i64 = 50;
/// The longest message a person can send (a pasted brief fits many times over). Longer: refused with [`too_long`],
/// never cut.
pub const ASK_MAX: usize = 200_000;

/// The refusal for a message over [`ASK_MAX`] characters, or None when it fits.
pub fn too_long(text: &str) -> Option<String> {
    let n = text.chars().count();
    (n > ASK_MAX).then(|| {
        format!(
            "That message is {} characters; one message can take up to {}. Nothing was sent: split it into parts and send them one after another.",
            group(n),
            group(ASK_MAX)
        )
    })
}

/// 200000 → "200,000".
fn group(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[derive(Clone, Debug, PartialEq)]
pub struct Msg {
    pub seq: i32,
    /// "user", "assistant" or "tool".
    pub role: String,
    pub text: String,
    pub job: Option<String>,
    pub at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Appended {
    pub seq: i32,
    pub job: Option<String>,
    /// The client key was seen before: this is the first message, nothing new was written.
    pub dup: bool,
}

fn msg_of(r: &sqlx::postgres::PgRow) -> Msg {
    Msg {
        seq: r.get("seq"),
        role: r.get("role"),
        text: r.get("text"),
        job: r.get("job_id"),
        at: r.get("created_at"),
    }
}

/// The chat's header row, made on first use. True when it was just made.
pub async fn ensure(db: &PgPool, co: &str, chat: &str, user: Option<&str>, agent: &str) -> R<bool> {
    let mut c = db.acquire().await?;
    ensure_in(&mut c, co, chat, user, agent).await
}

/// `ensure` inside the caller's transaction.
pub async fn ensure_in(
    c: &mut sqlx::PgConnection,
    co: &str,
    chat: &str,
    user: Option<&str>,
    agent: &str,
) -> R<bool> {
    let r = sqlx::query(
        "insert into chat (company_id, id, user_id, agent) values ($1::uuid, $2, $3::uuid, $4) on conflict do nothing",
    )
    .bind(co)
    .bind(chat)
    .bind(user)
    .bind(agent)
    .execute(&mut *c)
    .await?;
    Ok(r.rows_affected() > 0)
}

/// May `user` use this chat (ask in it, read its transcript, resume its session)? A chat is private to the person who
/// started it; a chat id no one has used yet is free.
pub async fn may_use(db: &PgPool, co: &str, chat: &str, user: &str) -> R<bool> {
    let owner: Option<String> = sqlx::query_scalar(
        "select coalesce(user_id::text, '') from chat where company_id = $1::uuid and id = $2",
    )
    .bind(co)
    .bind(chat)
    .fetch_optional(db)
    .await?;
    Ok(owner.is_none_or(|o| o == who(user)))
}
/// `may_use` on the caller's connection (inside its transaction).
pub async fn may_use_in(c: &mut sqlx::PgConnection, co: &str, chat: &str, user: &str) -> R<bool> {
    let owner: Option<String> = sqlx::query_scalar(
        "select coalesce(user_id::text, '') from chat where company_id = $1::uuid and id = $2",
    )
    .bind(co)
    .bind(chat)
    .fetch_optional(&mut *c)
    .await?;
    Ok(owner.is_none_or(|o| o == who(user)))
}

/// May `user` see a job's events, state and reads? A job of a chat (its answer streams there) only when the chat is
/// theirs: the chat's owner, or, before the chat has a row, the job's creator. Jobs outside any chat stay
/// company-wide.
pub async fn may_see_job(
    db: &PgPool,
    co: &str,
    chat: Option<&str>,
    created_by: Option<&str>,
    user: &str,
) -> R<bool> {
    let Some(chat) = chat.filter(|c| !c.is_empty()) else {
        return Ok(true);
    };
    let owner: Option<String> = sqlx::query_scalar(
        "select coalesce(user_id::text, '') from chat where company_id = $1::uuid and id = $2",
    )
    .bind(co)
    .bind(chat)
    .fetch_optional(db)
    .await?;
    Ok(match owner {
        Some(o) => o.is_empty() || o == who(user),
        None => created_by.is_none_or(|b| b == who(user)),
    })
}

/// Append one message. `key`: the screen's one-time id for the send; a repeat returns the first message. `at`: when
/// it was said (an answer: when its job finished), else now.
#[allow(clippy::too_many_arguments)]
pub async fn append(
    db: &PgPool,
    co: &str,
    chat: &str,
    role: &str,
    text: &str,
    job: Option<&str>,
    key: Option<&str>,
    at: Option<DateTime<Utc>>,
) -> R<Appended> {
    let mut tx = db.begin().await?;
    let a = append_in(&mut tx, co, chat, role, text, job, key, at).await?;
    if a.dup {
        tx.rollback().await?;
    } else {
        tx.commit().await?;
    }
    Ok(a)
}

/// `append` inside the caller's transaction: a message already there leaves nothing behind (its own savepoint).
#[allow(clippy::too_many_arguments)]
pub async fn append_once_in(
    c: &mut sqlx::PgConnection,
    co: &str,
    chat: &str,
    role: &str,
    text: &str,
    job: Option<&str>,
    key: Option<&str>,
    at: Option<DateTime<Utc>>,
) -> R<Appended> {
    let mut sp = sqlx::Connection::begin(c).await?;
    let a = append_in(&mut sp, co, chat, role, text, job, key, at).await?;
    if a.dup {
        sp.rollback().await?;
    } else {
        sp.commit().await?;
    }
    Ok(a)
}

/// `append` inside the caller's transaction: a send keeps its question, its job, the job's queue entry and the link
/// between them in one commit. On `dup` nothing new was written, but the chat row's counter moved: roll back.
#[allow(clippy::too_many_arguments)]
pub async fn append_in(
    c: &mut sqlx::PgConnection,
    co: &str,
    chat: &str,
    role: &str,
    text: &str,
    job: Option<&str>,
    key: Option<&str>,
    at: Option<DateTime<Utc>>,
) -> R<Appended> {
    // The chat row's lock orders every append of this chat; the seq comes from it.
    let seq: Option<i32> = sqlx::query_scalar(
        "update chat set next_seq = next_seq + 1, version = version + 1, archived_at = null,
                updated_at = greatest(updated_at, coalesce($3, now())),
                title = case when title is null and $4 = 'user' then left(btrim($5), 80) else title end
          where company_id = $1::uuid and id = $2 returning next_seq - 1",
    )
    .bind(co)
    .bind(chat)
    .bind(at)
    .bind(role)
    .bind(without_files(text))
    .fetch_optional(&mut *c)
    .await?;
    let Some(seq) = seq else {
        return Err(Error::Bad("That chat is gone".into()));
    };
    if let Some(k) = key {
        let had = sqlx::query(
            "select seq, job_id from chat_message where company_id = $1::uuid and chat_id = $2 and client_key = $3",
        )
        .bind(co)
        .bind(chat)
        .bind(k)
        .fetch_optional(&mut *c)
        .await?;
        if let Some(r) = had {
            return Ok(Appended {
                seq: r.get("seq"),
                job: r.get("job_id"),
                dup: true,
            });
        }
    }
    sqlx::query(
        "insert into chat_message (company_id, chat_id, seq, role, text, job_id, client_key, created_at)
         values ($1::uuid, $2, $3, $4, $5, $6, $7, coalesce($8, now()))",
    )
    .bind(co)
    .bind(chat)
    .bind(seq)
    .bind(role)
    .bind(text)
    .bind(job)
    .bind(key)
    .bind(at)
    .execute(&mut *c)
    .await?;
    Ok(Appended {
        seq,
        job: job.map(str::to_owned),
        dup: false,
    })
}

/// A question's job, once it has one (the question is kept before its job is queued).
pub async fn attach_job(db: &PgPool, co: &str, chat: &str, seq: i32, job: &str) -> R<()> {
    let mut c = db.acquire().await?;
    attach_job_in(&mut c, co, chat, seq, job).await.map(|_| ())
}

/// `attach_job` inside the caller's transaction: true when the question took this job (false: it already had one).
pub async fn attach_job_in(
    c: &mut sqlx::PgConnection,
    co: &str,
    chat: &str,
    seq: i32,
    job: &str,
) -> R<bool> {
    let r = sqlx::query(
        "update chat_message set job_id = $4 where company_id = $1::uuid and chat_id = $2 and seq = $3 and job_id is null",
    )
    .bind(co)
    .bind(chat)
    .bind(seq)
    .bind(job)
    .execute(&mut *c)
    .await?;
    Ok(r.rows_affected() > 0)
}

/// A send's question by its client key, locked for the rest of the caller's transaction: (seq, job). A question
/// with no job is a send that broke off before its job was kept (an older version kept them apart): the caller
/// repairs it under this lock, so two retries can't both queue one.
pub async fn sent_in(
    c: &mut sqlx::PgConnection,
    co: &str,
    chat: &str,
    key: &str,
) -> R<Option<(i32, Option<String>)>> {
    let r = sqlx::query(
        "select seq, job_id from chat_message where company_id = $1::uuid and chat_id = $2 and client_key = $3 for update",
    )
    .bind(co)
    .bind(chat)
    .bind(key)
    .fetch_optional(&mut *c)
    .await?;
    Ok(r.map(|r| (r.get("seq"), r.get("job_id"))))
}

fn uuid_like(s: &str) -> bool {
    s.len() == 36 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

/// Where the chat's open questions are: answers that came in are appended as messages (once: their key is the job),
/// and each question still open is returned with its job's state ("queued" | "running" | "failed") and error.
pub async fn settle(db: &PgPool, co: &str, chat: &str) -> R<Vec<(String, String, Option<String>)>> {
    let mut tx = db.begin().await?;
    let waiting = settle_in(&mut tx, co, chat).await?;
    tx.commit().await?;
    Ok(waiting)
}

/// `settle` inside the caller's transaction.
pub async fn settle_in(
    c: &mut sqlx::PgConnection,
    co: &str,
    chat: &str,
) -> R<Vec<(String, String, Option<String>)>> {
    let open: Vec<String> = sqlx::query_scalar(
        "select m.job_id from chat_message m
          where m.company_id = $1::uuid and m.chat_id = $2 and m.role = 'user' and m.job_id is not null
            and not exists (select 1 from chat_message a where a.company_id = m.company_id and a.chat_id = m.chat_id
                              and a.role = 'assistant' and a.job_id = m.job_id)
          order by m.seq",
    )
    .bind(co)
    .bind(chat)
    .fetch_all(&mut *c)
    .await?;
    let open: Vec<String> = open.into_iter().filter(|j| uuid_like(j)).collect();
    if open.is_empty() {
        return Ok(vec![]);
    }
    let rows = sqlx::query(
        "select id::text as id, state, progress->>'text' as text, error, done_at from jobs
          where company_id = $1::uuid and id = any($2::text[]::uuid[])",
    )
    .bind(co)
    .bind(&open)
    .fetch_all(&mut *c)
    .await?;
    let mut waiting = vec![];
    for j in &open {
        let Some(r) = rows.iter().find(|r| r.get::<String, _>("id") == *j) else {
            continue;
        };
        let state: String = r.get("state");
        let text: Option<String> = r.get("text");
        match text.filter(|t| !t.trim().is_empty() && state == "done") {
            Some(t) => {
                let at: Option<DateTime<Utc>> = r.get("done_at");
                append_once_in(
                    &mut *c,
                    co,
                    chat,
                    "assistant",
                    t.trim(),
                    Some(j),
                    Some(&format!("answer:{j}")),
                    at,
                )
                .await?;
            }
            None => waiting.push((j.clone(), state, r.get("error"))),
        }
    }
    Ok(waiting)
}

/// Messages after `after`, oldest first, at most `limit` (the newest ones when there are more), and how many were left
/// out at the start.
pub async fn tail(db: &PgPool, co: &str, chat: &str, after: i32, limit: i64) -> R<(Vec<Msg>, i64)> {
    let rows = sqlx::query(
        "select seq, role, text, job_id, created_at from chat_message
          where company_id = $1::uuid and chat_id = $2 and seq > $3 order by seq desc limit $4",
    )
    .bind(co)
    .bind(chat)
    .bind(after)
    .bind(limit)
    .fetch_all(db)
    .await?;
    let mut out: Vec<Msg> = rows.iter().map(msg_of).collect();
    out.reverse();
    let left: i64 = match out.first() {
        Some(first) if out.len() as i64 == limit => sqlx::query_scalar(
            "select count(*) from chat_message where company_id = $1::uuid and chat_id = $2 and seq > $3 and seq < $4",
        )
        .bind(co)
        .bind(chat)
        .bind(after)
        .bind(first.seq)
        .fetch_one(db)
        .await?,
        _ => 0,
    };
    Ok((out, left))
}

/// Messages as they read: an answer that came in after a later question goes right after its own question.
pub fn in_order(msgs: Vec<Msg>) -> Vec<Msg> {
    let asked: Vec<String> = msgs
        .iter()
        .filter(|m| m.role == "user")
        .filter_map(|m| m.job.clone())
        .collect();
    let mut out = Vec::with_capacity(msgs.len());
    for m in &msgs {
        if m.role == "assistant" && m.job.as_ref().is_some_and(|j| asked.contains(j)) {
            continue;
        }
        out.push(m.clone());
        if m.role == "user"
            && let Some(j) = &m.job
            && let Some(a) = msgs
                .iter()
                .find(|a| a.role == "assistant" && a.job.as_deref() == Some(j))
        {
            out.push(a.clone());
        }
    }
    out
}

/// Messages from `from` to `to` (seq, both ends kept), oldest first.
pub async fn range(db: &PgPool, co: &str, chat: &str, from: i32, to: i32) -> R<Vec<Msg>> {
    let rows = sqlx::query(
        "select seq, role, text, job_id, created_at from chat_message
          where company_id = $1::uuid and chat_id = $2 and seq between $3 and $4 order by seq",
    )
    .bind(co)
    .bind(chat)
    .bind(from)
    .bind(to)
    .fetch_all(db)
    .await?;
    Ok(rows.iter().map(msg_of).collect())
}

/// One page for the screen: the newest `PAGE` messages before `before` (none: the newest), oldest first, and whether
/// there are earlier ones.
pub async fn page(db: &PgPool, co: &str, chat: &str, before: Option<i32>) -> R<(Vec<Msg>, bool)> {
    let rows = sqlx::query(
        "select seq, role, text, job_id, created_at from chat_message
          where company_id = $1::uuid and chat_id = $2 and seq < $3 order by seq desc limit $4",
    )
    .bind(co)
    .bind(chat)
    .bind(before.unwrap_or(i32::MAX))
    .bind(PAGE + 1)
    .fetch_all(db)
    .await?;
    let more = rows.len() as i64 > PAGE;
    let mut out: Vec<Msg> = rows.iter().take(PAGE as usize).map(msg_of).collect();
    out.reverse();
    Ok((out, more))
}

#[derive(Clone, Debug)]
pub struct Summary {
    pub from_seq: i32,
    pub to_seq: i32,
    pub from_at: Option<DateTime<Utc>>,
    pub to_at: Option<DateTime<Utc>>,
    pub text: String,
}

/// The chat's summaries, oldest range first.
pub async fn summaries(db: &PgPool, co: &str, chat: &str) -> R<Vec<Summary>> {
    let rows = sqlx::query(
        "select from_seq, to_seq, from_at, to_at, text from chat_summary
          where company_id = $1::uuid and chat_id = $2 order by from_seq",
    )
    .bind(co)
    .bind(chat)
    .fetch_all(db)
    .await?;
    Ok(rows
        .iter()
        .map(|r| Summary {
            from_seq: r.get("from_seq"),
            to_seq: r.get("to_seq"),
            from_at: r.get("from_at"),
            to_at: r.get("to_at"),
            text: r.get("text"),
        })
        .collect())
}

pub async fn add_summary(db: &PgPool, co: &str, chat: &str, s: &Summary) -> R<()> {
    let mut c = db.acquire().await?;
    add_summary_in(&mut c, co, chat, s).await
}

/// `add_summary`, on a connection (inside the caller's transaction).
pub async fn add_summary_in(
    c: &mut sqlx::PgConnection,
    co: &str,
    chat: &str,
    s: &Summary,
) -> R<()> {
    sqlx::query(
        "insert into chat_summary (company_id, chat_id, from_seq, to_seq, from_at, to_at, text)
         values ($1::uuid, $2, $3, $4, $5, $6, $7) on conflict do nothing",
    )
    .bind(co)
    .bind(chat)
    .bind(s.from_seq)
    .bind(s.to_seq)
    .bind(s.from_at)
    .bind(s.to_at)
    .bind(&s.text)
    .execute(&mut *c)
    .await?;
    Ok(())
}

// ---- the CLI's own session (a cache; our rows stay the record) -------------------------------------------------------

/// The Claude Code / Codex session this chat last ran in, and which CLI: (cli, session id). None when there is none,
/// or when it was made before the company's latest forget (`memory::generation`): it may have heard the forgotten fact
/// (said in the chat, or only through the standing notes every prompt gets), so the next run starts a new session
/// seeded from our record, which leaves the fact out.
pub async fn cli_session(db: &PgPool, co: &str, chat: &str) -> R<Option<(String, String)>> {
    // A note that ended since counts as a forget (`memory::end_notes_in`).
    super::memory::end_notes_in(&mut *db.acquire().await?, co).await?;
    let r = sqlx::query(
        "select c.cli, c.cli_session_id from chat c
          where c.company_id = $1::uuid and c.id = $2 and c.cli_session_id is not null
            and c.cli_session_gen >= coalesce((select g.gen from memory_generation g where g.company_id = c.company_id), 0)",
    )
    .bind(co)
    .bind(chat)
    .fetch_optional(db)
    .await?;
    Ok(r.map(|r| {
        (
            r.get::<Option<String>, _>("cli").unwrap_or_default(),
            r.get("cli_session_id"),
        )
    }))
}

/// SQL: the memory generation a session saved now for chat `c` was made at: the chat's live answer's (stamped on its
/// job when it was queued, so a run that started before a forget counts as old), else the company's current one.
const SESSION_GEN: &str = "coalesce(
    (select min(coalesce((j.input->>'memGen')::bigint, 0)) from jobs j
      where j.company_id = c.company_id and j.chat_id = c.id and j.kind = 'chief.ask' and j.state in ('queued', 'running')),
    (select g.gen from memory_generation g where g.company_id = c.company_id), 0)";

/// Keep the session a run used (None: forget it, the next run starts a new one seeded from our record). It carries
/// the memory generation of the run that made it (see `SESSION_GEN`).
pub async fn set_cli_session(
    db: &PgPool,
    co: &str,
    chat: &str,
    cli: &str,
    session: Option<&str>,
) -> R<()> {
    sqlx::query(&format!(
        "update chat c set cli = $3, cli_session_id = $4, cli_session_gen = {SESSION_GEN}
          where c.company_id = $1::uuid and c.id = $2"
    ))
    .bind(co)
    .bind(chat)
    .bind(cli)
    .bind(session)
    .execute(db)
    .await?;
    Ok(())
}

// ---- past chats ----------------------------------------------------------------------------------------------------

pub fn who(user: &str) -> &str {
    if user.is_empty() || user == "demo" {
        ""
    } else {
        user
    }
}

/// Chats in one page of Past chats.
pub const CHATS_PAGE: i64 = 100;

/// A person's chats with one agent, newest first: title, when, how many messages, the last line (or, when searching,
/// the line that matched). `q` matches the title or any message's words. The first page (`before` None), or the page
/// after the cursor `before` ("<updated_at>|<id>", the `next` of the page before): no chat is ever out of reach (the list stopped at 100). `next`: the cursor of the following page, None at the end.
pub async fn list_page(
    db: &PgPool,
    co: &str,
    user: &str,
    agent: &str,
    q: &str,
    archived: bool,
    before: Option<&str>,
) -> R<(Vec<Value>, Option<String>)> {
    let q = js::slice(js::trim(q), 120);
    let words = tsquery(&q);
    let (b_at, b_id) = match before.and_then(|b| b.split_once('|')) {
        Some((at, id)) => (
            DateTime::parse_from_rfc3339(at)
                .ok()
                .map(|d| d.with_timezone(&Utc)),
            id.to_owned(),
        ),
        None => (None, String::new()),
    };
    let rows = sqlx::query(
        "select c.id, c.title, c.agent, c.updated_at, c.created_at, c.archived_at is not null as archived,
                (select count(*) from chat_message m where m.company_id = c.company_id and m.chat_id = c.id) as count,
                case when $5 = '' then
                  (select text from chat_message m where m.company_id = c.company_id and m.chat_id = c.id order by seq desc limit 1)
                else
                  (select text from chat_message m where m.company_id = c.company_id and m.chat_id = c.id
                      and ($6 <> '' and m.tsv @@ to_tsquery('english', $6) or m.text ilike '%' || $5 || '%')
                    order by seq desc limit 1)
                end as line
           from chat c
          where c.company_id = $1::uuid and coalesce(c.user_id::text, '') = $2 and c.agent = $3
            and (c.archived_at is not null) = $4
            and exists (select 1 from chat_message m where m.company_id = c.company_id and m.chat_id = c.id)
            and ($5 = '' or c.title ilike '%' || $5 || '%'
                 or exists (select 1 from chat_message m where m.company_id = c.company_id and m.chat_id = c.id
                              and ($6 <> '' and m.tsv @@ to_tsquery('english', $6) or m.text ilike '%' || $5 || '%')))
            and ($7::timestamptz is null or (date_trunc('milliseconds', c.updated_at), c.id) < ($7::timestamptz, $8))
          order by date_trunc('milliseconds', c.updated_at) desc, c.id desc limit $9",
    )
    .bind(co)
    .bind(who(user))
    .bind(agent)
    .bind(archived)
    .bind(&q)
    .bind(&words)
    .bind(b_at)
    .bind(&b_id)
    .bind(CHATS_PAGE + 1)
    .fetch_all(db)
    .await?;
    let more = rows.len() as i64 > CHATS_PAGE;
    let rows = &rows[..rows.len().min(CHATS_PAGE as usize)];
    let next = more.then(|| rows.last()).flatten().map(|r| {
        format!(
            "{}|{}",
            r.get::<DateTime<Utc>, _>("updated_at")
                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            r.get::<String, _>("id")
        )
    });
    let out = rows
        .iter()
        .map(|r| {
            let line: Option<String> = r.get("line");
            let title: Option<String> = r.get("title");
            json!({
                "id": r.get::<String, _>("id"),
                "title": title.filter(|t| !t.trim().is_empty()).unwrap_or_else(|| js::slice(line.as_deref().unwrap_or(""), 80)),
                "agent": r.get::<String, _>("agent"),
                "count": r.get::<i64, _>("count"),
                "line": js::slice(line.as_deref().unwrap_or("").trim(), 160),
                "archived": r.get::<bool, _>("archived"),
                "updatedAt": r.get::<DateTime<Utc>, _>("updated_at").to_rfc3339(),
                "createdAt": r.get::<DateTime<Utc>, _>("created_at").to_rfc3339(),
            })
        })
        .collect();
    Ok((out, next))
}

/// Every chat with one agent matching `q`, newest first (all pages: the app's own search over chats).
pub async fn list(
    db: &PgPool,
    co: &str,
    user: &str,
    agent: &str,
    q: &str,
    archived: bool,
) -> R<Vec<Value>> {
    let mut all = vec![];
    let mut before: Option<String> = None;
    loop {
        let (rows, next) = list_page(db, co, user, agent, q, archived, before.as_deref()).await?;
        all.extend(rows);
        match next {
            Some(n) => before = Some(n),
            None => return Ok(all),
        }
    }
}

async fn own(db: &PgPool, co: &str, user: &str, chat: &str) -> R<()> {
    let ok: Option<i32> = sqlx::query_scalar(
        "select 1 from chat where company_id = $1::uuid and id = $2 and coalesce(user_id::text, '') = $3",
    )
    .bind(co)
    .bind(chat)
    .bind(who(user))
    .fetch_optional(db)
    .await?;
    ok.map(|_| ())
        .ok_or_else(|| Error::Bad("That chat is gone".into()))
}

pub async fn rename(db: &PgPool, co: &str, user: &str, chat: &str, title: &str) -> R<()> {
    let title = js::slice(js::trim(title), 80);
    if title.is_empty() {
        return Err(Error::Bad("Give the chat a name".into()));
    }
    own(db, co, user, chat).await?;
    sqlx::query(
        "update chat set title = $3, version = version + 1 where company_id = $1::uuid and id = $2",
    )
    .bind(co)
    .bind(chat)
    .bind(&title)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn archive(db: &PgPool, co: &str, user: &str, chat: &str, on: bool) -> R<()> {
    own(db, co, user, chat).await?;
    sqlx::query(
        "update chat set archived_at = case when $3 then now() else null end, version = version + 1
          where company_id = $1::uuid and id = $2",
    )
    .bind(co)
    .bind(chat)
    .bind(on)
    .execute(db)
    .await?;
    Ok(())
}

/// Delete a chat and its messages for good (notes kept from it stay; they say which chat they came from).
pub async fn delete(db: &PgPool, co: &str, user: &str, chat: &str) -> R<()> {
    own(db, co, user, chat).await?;
    sqlx::query("delete from chat where company_id = $1::uuid and id = $2")
        .bind(co)
        .bind(chat)
        .execute(db)
        .await?;
    Ok(())
}

// ---- the screen ------------------------------------------------------------------------------------------------------

/// The Approve cards answers showed after their first (`runs::put_proposal`: a row each, `input.cardOf`), with what each
/// came to (`said`), by answer.
pub async fn more_cards(db: &PgPool, co: &str, answers: &[String]) -> R<Vec<(String, Value)>> {
    if answers.is_empty() {
        return Ok(vec![]);
    }
    let rows: Vec<(String, Value, String)> = sqlx::query_as(
        "select input->>'cardOf', progress->'approve', coalesce(progress->>'text', '') from jobs
          where company_id = $1::uuid and kind = 'chief.ask' and input->>'cardOf' = any($2::text[]) and progress ? 'approve'
          order by created_at",
    )
    .bind(co)
    .bind(answers)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(of, mut card, said)| {
            if !said.trim().is_empty() {
                card["said"] = json!(said.trim());
            }
            (of, card)
        })
        .collect())
}

/// `more_cards` onto the rows whose `id_key` names the answer, as `cards`.
pub fn with_cards(rows: &mut [Value], id_key: &str, more: &[(String, Value)]) {
    for v in rows {
        let cards: Vec<&Value> = more
            .iter()
            .filter(|(of, _)| v[id_key] == **of && v["role"] != "user")
            .map(|(_, c)| c)
            .collect();
        if !cards.is_empty() {
            v["cards"] = json!(cards);
        }
    }
}

/// GET chief.chat (params chatId, before): one page of a chat, oldest first, each answer right after its question.
/// A question still open carries its job's state ("thinking" | "failed", with the reason); answers that came in are
/// kept as messages first, so an old answer never turns back into "Thinking".
pub async fn view_chat(
    db: &PgPool,
    co: &str,
    user: &str,
    chat: &str,
    before: Option<i32>,
) -> R<Value> {
    let head = sqlx::query(
        "select title, agent from chat where company_id = $1::uuid and id = $2 and coalesce(user_id::text, '') = $3",
    )
    .bind(co)
    .bind(chat)
    .bind(who(user))
    .fetch_optional(db)
    .await?;
    let Some(head) = head else {
        return Ok(
            json!({ "version": 0, "summary": { "chatId": chat, "more": false }, "rows": [], "nextCursor": null, "updatedAt": Utc::now().to_rfc3339() }),
        );
    };
    let waiting = settle(db, co, chat).await?;
    let (msgs, more) = page(db, co, chat, before).await?;
    // A settled answer still carries what its job left for the person: an Approve card, or a Stop with Continue.
    // Without these a reload showed the words only, and the card was gone while the approval still waited.
    let answered: Vec<String> = msgs
        .iter()
        .filter(|m| m.role == "assistant")
        .filter_map(|m| m.job.clone())
        .filter(|j| uuid_like(j))
        .collect();
    let cards: Vec<(String, Value)> = if answered.is_empty() {
        vec![]
    } else {
        sqlx::query_as(
            "select id::text, coalesce(progress, '{}'::jsonb) from jobs where company_id = $1::uuid and id = any($2::text[]::uuid[])",
        )
        .bind(co)
        .bind(&answered)
        .fetch_all(db)
        .await?
    };
    let row = |m: &Msg| {
        let mut v =
            json!({ "seq": m.seq, "role": m.role, "text": m.text, "at": m.at.to_rfc3339() });
        if let Some(j) = &m.job {
            v["job"] = json!(j);
            if m.role == "user"
                && let Some((_, state, error)) = waiting.iter().find(|(w, _, _)| w == j)
            {
                v["state"] = json!(if state == "failed" {
                    "failed"
                } else {
                    "thinking"
                });
                if state == "failed" {
                    v["error"] = json!(error.clone().unwrap_or_else(|| "It stopped".into()));
                }
            }
            if m.role == "assistant"
                && let Some((_, p)) = cards.iter().find(|(id, _)| id == j)
            {
                if p["approve"].is_object() {
                    v["approve"] = p["approve"].clone();
                }
                if p["question"].is_object() {
                    v["question"] = p["question"].clone();
                }
                if p["noted"].as_array().is_some_and(|n| !n.is_empty()) {
                    v["noted"] = p["noted"].clone();
                }
                // A budget stopped something in it: its ways on stay too.
                if p["budgetStop"] == json!(true) {
                    v["budgetStop"] = json!(true);
                }
                if p["stopped"] == json!(true) {
                    v["stopped"] = json!(true);
                    v["canContinue"] = json!(p["session"].is_object());
                }
                if let Some(u) = super::claude_usage::of_answer(p, &m.text) {
                    v["usage"] = json!(u);
                    // Which AI answered: the card says so when it wasn't Claude.
                    if p["by"].is_string() {
                        v["by"] = p["by"].clone();
                    }
                }
            }
        }
        v
    };
    let first = msgs.first().map(|m| m.seq);
    // Lines with no job: a plan's skipped run among them carries its card (below).
    let seqs: Vec<i32> = msgs
        .iter()
        .filter(|m| m.role == "assistant" && m.job.is_none())
        .map(|m| m.seq)
        .collect();
    let mut rows: Vec<Value> = in_order(msgs).iter().map(row).collect();
    with_cards(&mut rows, "job", &more_cards(db, co, &answered).await?);
    // An answer that showed a plan carries its card as it stands now.
    for v in &mut rows {
        let Some(j) = v["job"].as_str().map(str::to_owned) else {
            continue;
        };
        if v["role"] != "assistant" {
            continue;
        }
        if let Some((_, p)) = cards.iter().find(|(id, _)| *id == j)
            && let Some(c) = super::goal_plans::card_of_progress(db, co, p).await
        {
            v["plan"] = c;
        }
    }
    // A line saying a plan's run was skipped carries its skip card: what happened and the choices.
    if !seqs.is_empty() {
        let keyed: Vec<(i32, String)> = sqlx::query_as(
            "select seq, client_key from chat_message where company_id = $1::uuid and chat_id = $2 and seq = any($3)
                and client_key like 'plan:%:skip:%'",
        )
        .bind(co)
        .bind(chat)
        .bind(&seqs)
        .fetch_all(db)
        .await?;
        for (seq, key) in keyed {
            let Some((plan, occ)) = super::goal_plans::parse_skip_key(&key) else {
                continue;
            };
            if let Some(card) = super::goal_plans::skip_card(db, co, &plan, &occ).await?
                && let Some(v) = rows.iter_mut().find(|v| v["seq"] == json!(seq))
            {
                v["skip"] = card;
            }
        }
    }
    let version = i64::from(super::js_hash(&Value::Array(rows.clone()).to_string()));
    let title: Option<String> = head.get("title");
    Ok(json!({
        "version": version,
        "summary": { "chatId": chat, "title": title, "agent": head.get::<String, _>("agent"), "more": more },
        "rows": rows,
        "nextCursor": if more { first.map(|f| json!(f)).unwrap_or(Value::Null) } else { Value::Null },
        "updatedAt": Utc::now().to_rfc3339(),
    }))
}

/// GET chief.chats (params agent, q, archived, before): the person's past chats with one agent, newest first, a page at
/// a time; `nextCursor` reads the next page.
pub async fn view_chats(
    db: &PgPool,
    co: &str,
    user: &str,
    agent: &str,
    q: &str,
    archived: bool,
    before: Option<&str>,
) -> R<Value> {
    let (rows, next) = list_page(db, co, user, agent, q, archived, before).await?;
    let version = i64::from(super::js_hash(&format!(
        "{}|{}",
        Value::Array(rows.clone()),
        next.as_deref().unwrap_or("")
    )));
    Ok(
        json!({ "version": version, "summary": { "total": rows.len(), "agent": agent }, "rows": rows, "nextCursor": next, "updatedAt": Utc::now().to_rfc3339() }),
    )
}

// ---- search ----------------------------------------------------------------------------------------------------------

/// Words that carry no meaning in a search.
const STOP: &[&str] = &[
    "the", "a", "an", "and", "or", "of", "to", "in", "on", "for", "is", "are", "was", "were", "be",
    "what", "which", "who", "when", "where", "how", "did", "do", "does", "we", "you", "i", "me",
    "my", "our", "us", "it", "that", "this", "said", "say", "told", "tell", "about", "earlier",
    "before", "again", "with", "from", "remember",
];

/// A query any words of which may match ("acme | pricing"), or empty.
pub fn tsquery(q: &str) -> String {
    let mut words: Vec<String> = q
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 2 && !STOP.contains(w))
        .map(str::to_owned)
        .collect();
    words.dedup();
    words.truncate(12);
    words.join(" | ")
}

/// The part of a message around the first word that matched, word for word.
pub(crate) fn snippet(text: &str, q: &str) -> String {
    const AROUND: usize = 300;
    let n = text.chars().count();
    if n <= AROUND * 2 {
        return text.to_owned();
    }
    let lower = text.to_lowercase();
    let at = q
        .split(" | ")
        .filter_map(|w| lower.find(w))
        .min()
        .map(|b| lower[..b].chars().count())
        .unwrap_or(0);
    let start = at.saturating_sub(AROUND);
    let end = (at + AROUND).min(n);
    let body: String = text.chars().skip(start).take(end - start).collect();
    format!(
        "{}{}{}",
        if start > 0 { "…" } else { "" },
        body.trim(),
        if end < n { "…" } else { "" }
    )
}

/// Found messages: this chat's first, then the person's other chats, best match and newest first. Each has the exact
/// words (or the part around the match), when it was said, by whom, and the chat's title.
pub async fn search(
    db: &PgPool,
    co: &str,
    user: &str,
    chat: Option<&str>,
    query: &str,
    limit: i64,
) -> R<Vec<Value>> {
    let q = tsquery(query);
    if q.is_empty() {
        return Ok(vec![]);
    }
    let rows = sqlx::query(
        "select m.chat_id, c.title, c.agent, m.seq, m.role, m.text, m.created_at, m.chat_id = $4 as here
           from chat_message m join chat c on c.company_id = m.company_id and c.id = m.chat_id
          where m.company_id = $1::uuid and coalesce(c.user_id::text, '') = $2
            and m.tsv @@ to_tsquery('english', $3)
          order by here desc, ts_rank(m.tsv, to_tsquery('english', $3)) desc, m.created_at desc
          limit $5",
    )
    .bind(co)
    .bind(who(user))
    .bind(&q)
    .bind(chat.unwrap_or(""))
    .bind(limit.clamp(1, 20))
    .fetch_all(db)
    .await?;
    // Without the sentences that say a forgotten note again; a message that was only that isn't
    // found, and a chat titled with it is named "an earlier chat".
    let gone = super::memory::gone_facts(db, co).await?;
    Ok(rows
        .iter()
        .filter_map(|r| {
            let t = super::memory::scrub(&gone, &r.get::<String, _>("text"));
            (!t.trim().is_empty()).then_some((r, t))
        })
        .map(|(r, text)| {
            let at: DateTime<Utc> = r.get("created_at");
            let role: String = r.get("role");
            let title: Option<String> = r
                .get::<Option<String>, _>("title")
                .filter(|t| !super::memory::says_gone(&gone, t));
            json!({
                "chat": if r.get::<bool, _>("here") { "this chat".to_owned() } else { title.unwrap_or_else(|| "an earlier chat".into()) },
                "chatId": r.get::<String, _>("chat_id"),
                "agent": r.get::<String, _>("agent"),
                "message": r.get::<i32, _>("seq"),
                "said_by": if role == "user" { "the person" } else { "you" },
                "date": at.format("%b %-d, %Y %H:%M UTC").to_string(),
                "text": snippet(&text, &q),
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn queries_and_snippets() {
        assert_eq!(
            tsquery("What did we say about Acme's pricing?"),
            "acme | pricing"
        );
        assert_eq!(tsquery("the"), "");
        let long = format!(
            "{} Zephyr costs $4,200 {}",
            "a ".repeat(400),
            "b ".repeat(400)
        );
        let s = snippet(&long, "zephyr");
        assert!(s.contains("Zephyr costs $4,200") && s.starts_with('…') && s.ends_with('…'));
    }
}

/// What the person typed, without the lines naming the files that went with it ("Attached: photo.jpg · att-…", there for
/// the agent): a chat's title and Activity never show them.
pub fn without_files(text: &str) -> String {
    text.lines()
        .filter(|l| {
            !l.rsplit_once(" · att-").is_some_and(|(_, id)| {
                let id = id.trim_end();
                id.len() == 12 && id.bytes().all(|b| b.is_ascii_hexdigit())
            })
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_owned()
}

#[cfg(test)]
mod files_tests {
    #[test]
    fn a_title_never_names_the_file_lines() {
        let q = "Plan this out\n\nAttached: IMG_1.jpg · att-aabfcc7a9c32\nAttached: b.csv · att-000000000001";
        assert_eq!(super::without_files(q), "Plan this out");
        assert_eq!(super::without_files("a · att-b\nc"), "a · att-b\nc");
    }
}
