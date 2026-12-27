//! Every agent chat remembers: one row per message, appended only (two windows both kept, a repeated send
//! returns the first), old transcripts moved into rows, paging for the screen, dated summaries built from the original
//! messages of recorded ranges, search_chat over every message, notes as items (a pinned core plus the most relevant),
//! corrections kept as history, forgetting that sticks, and clear remember / forget commands only. The AI here is a
//! fake.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use gtm_areas::b::chat_store as store;
use gtm_areas::b::memory::{self, AiFut, Cmd, Source};
use gtm_areas::b::profile;
use gtm_db::testing::TempPg;
use serde_json::json;
use sqlx::PgPool;
use std::sync::{Arc, Mutex};

const CO: &str = "00000000-0000-4000-8000-0000000000c1";
const ME: &str = "00000000-0000-4000-8000-0000000000a1";
const OTHER: &str = "00000000-0000-4000-8000-0000000000a2";

async fn setup() -> Option<(TempPg, PgPool)> {
    let Some(pg) = TempPg::start().await else {
        // With PG_BIN set, a database that didn't start (or a migration that failed) is a failure, never a skip.
        assert!(
            std::env::var_os("PG_BIN").is_none(),
            "Postgres didn't start or a migration failed"
        );
        eprintln!("skipped: no Postgres binaries");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    // This worktree's migrations, found at run time: with a target folder shared between checkouts, gtm-db's
    // compiled-in path can be another checkout's (one without the newest files).
    let here = std::env::var("CARGO_MANIFEST_DIR").expect("run by cargo");
    gtm_db::migrate::migrate(
        &db,
        &std::path::Path::new(&here).join("../../migrations"),
        |_| {},
    )
    .await
    .expect("migrations");
    sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'GTM Engineers')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("workspace");
    sqlx::query("insert into users (id, email) values ($1::uuid, 'me@example.com')")
        .bind(ME)
        .execute(&db)
        .await
        .expect("user");
    Some((pg, db))
}

/// One question in a chat, answered `ago` minutes back.
async fn asked(
    db: &PgPool,
    chat: &str,
    history: serde_json::Value,
    ask: &str,
    answer: &str,
    ago: i32,
) {
    let id: String = sqlx::query_scalar("insert into jobs (company_id, kind, input, state, progress, created_by, done_at) values ($1::uuid, 'chief.ask', $2, 'done', $3, $4::uuid, now() - make_interval(mins => $5)) returning id::text")
        .bind(CO)
        .bind(json!({ "agent": "chief", "ask": ask, "chatId": chat }))
        .bind(json!({ "text": answer }))
        .bind(ME)
        .bind(ago)
        .fetch_one(db)
        .await
        .expect("job");
    memory::record_ask(db, CO, ME, "chief", chat, &history, ask, Some(&id), None)
        .await
        .expect("record");
}

async fn quiet(db: &PgPool) {
    sqlx::query("update chat set updated_at = now() - interval '5 minutes'")
        .execute(db)
        .await
        .expect("quiet");
}

fn src(chat: Option<&'static str>) -> Source<'static> {
    Source {
        user: ME,
        agent: "chief",
        chat,
    }
}

/// The AI: summaries say which messages they read; the notes pass keeps notes and replaces the agencies one.
fn fake_ai(seen: Arc<Mutex<Vec<String>>>) -> Box<memory::Ai> {
    Box::new(
        move |_: String, _: Option<String>, system: String, prompt: String| -> AiFut {
            let seen = seen.clone();
            Box::pin(async move {
                seen.lock().unwrap().push(prompt.clone());
                if system.contains("keep the memory") {
                    let old = prompt
                        .lines()
                        .find(|l| l.contains("agencies"))
                        .and_then(|l| l.split(" | ").next())
                        .unwrap_or("")
                        .to_owned();
                    Ok(json!({
                        "notes": [
                            { "text": "The person runs GTM Engineers", "kind": "fact", "core": true },
                            { "text": "We never sell to agencies, only independent companies", "kind": "correction", "replaces": old },
                            { "text": "The login password is hunter2", "kind": "fact" },
                            { "text": "The person runs GTM Engineers.", "kind": "fact" },
                        ],
                        "summary": "They run GTM Engineers and sell AI agents to marketing teams.",
                    })
                    .to_string())
                } else {
                    let range = prompt.lines().next().unwrap_or("").to_owned();
                    Ok(format!("SUMMARY[{range}]"))
                }
            })
        },
    )
}

#[tokio::test]
async fn chats_remember_everything() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    profile::confirm_a(&db, CO, &json!({
        "name": "GTM Engineers", "site": "gtmengineers.si", "sell": "AI agents that do a company's marketing",
        "buyers": [{ "name": "Marketing leads", "titles": ["Head of Marketing"], "industry": "B2B software" }],
        "competitors": [{ "name": "Clay", "site": "clay.com" }], "topics": ["GTM engineering"], "tone": "Plain",
    }), &[]).await.expect("profile");

    // The screen's words before the first question are kept; the question now goes last, on its own.
    asked(
        &db,
        "chat-a",
        json!([{ "role": "assistant", "text": "Are GTM engineers your buyers or the service you sell?" }]),
        "i run gtm engineers",
        "Got it, you run GTM Engineers.",
        10,
    )
    .await;
    memory::record_ask(
        &db,
        CO,
        ME,
        "chief",
        "chat-a",
        &json!([]),
        "I just told you",
        None,
        None,
    )
    .await
    .expect("record");
    let said = memory::conversation(&db, CO, "chat-a", None, "I just told you")
        .await
        .expect("conv");
    let (q, a) = (
        said.find("Are GTM engineers").expect("question"),
        said.find("Person: i run gtm engineers").expect("answer"),
    );
    assert!(
        q < a && said.contains("You: Got it, you run GTM Engineers."),
        "{said}"
    );
    assert!(!said.contains("I just told you"), "{said}");
    let bg = memory::background(&db, CO, ME, "chief", "chat-a")
        .await
        .expect("background");
    assert!(
        bg.contains("GTM Engineers (gtmengineers.si)") && bg.contains("I don't know"),
        "{bg}"
    );

    // No cap: 30 questions in one chat, the first still there.
    for i in 0..30 {
        asked(
            &db,
            "chat-b",
            json!([]),
            &format!("question {i}"),
            &format!("answer {i}"),
            10,
        )
        .await;
    }
    let said = memory::conversation(&db, CO, "chat-b", None, "")
        .await
        .expect("conv");
    assert!(
        said.contains("Person: question 0\n")
            && said.contains("You: answer 0\n")
            && said.contains("Person: question 29"),
        "{said}"
    );

    // Notes after quiet: kept, a duplicate skipped, the contradiction replaced (the old one kept as history), the
    // secret dropped, the core flag kept.
    let old = memory::save_note(
        &db,
        CO,
        "We sell to agencies",
        "fact",
        None,
        false,
        None,
        &src(None),
    )
    .await
    .expect("note")
    .expect("id");
    quiet(&db).await;
    let seen = Arc::new(Mutex::new(vec![]));
    let ai = fake_ai(seen.clone());
    memory::tick(&db, &*ai).await.expect("tick");
    let notes = memory::notes(&db, CO, ME, "chief").await.expect("notes");
    let texts: Vec<&str> = notes.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(
        texts
            .iter()
            .filter(|t| t.contains("runs GTM Engineers"))
            .count(),
        1,
        "{texts:?}"
    );
    assert!(!texts.iter().any(|t| t.contains("hunter2")), "{texts:?}");
    // Learned in a private chat: the correction is the person's own note, and the company's
    // note stays for the team (a private chat never replaces a company note).
    assert!(texts.contains(&"We sell to agencies"), "{texts:?}");
    assert!(
        notes
            .iter()
            .any(|n| n.text.contains("never sell to agencies") && n.personal),
        "{texts:?}"
    );
    assert!(
        notes
            .iter()
            .find(|n| n.text.contains("runs GTM"))
            .expect("core")
            .pinned
    );
    assert!(
        notes.iter().any(|n| n.id == old),
        "the company note isn't replaced from a private chat"
    );
    // Once per stretch of messages: a second pass changes nothing.
    assert_eq!(memory::tick(&db, &*ai).await.expect("tick"), 0);

    // A NEW chat sees the notes and the earlier chats' summaries (the list of every chat).
    let bg = memory::background(&db, CO, ME, "chief", "chat-new")
        .await
        .expect("background");
    let bg = gtm_areas::b::chat_index::with_index(
        bg,
        &gtm_areas::b::chat_index::block(&db, CO, ME, "chat-new").await,
    );
    assert!(bg.contains("The person runs GTM Engineers"), "{bg}");
    assert!(
        bg.contains("Every chat this person had")
            && bg.contains("They run GTM Engineers and sell AI agents"),
        "{bg}"
    );

    // Remember / what do you remember, before any AI.
    let s = Source {
        user: ME,
        agent: "search",
        chat: Some("chat-d"),
    };
    let cmd = memory::command("Remember that our launch is in May").expect("cmd");
    let r = memory::handle(&db, CO, &cmd, &s).await.expect("remember");
    assert_eq!(r, "Got it. I'll remember: our launch is in May");
    let r = memory::handle(&db, CO, &Cmd::List, &s).await.expect("list");
    assert!(
        r.starts_with("Here's what I remember:") && r.contains("launch is in May"),
        "{r}"
    );
    let cmd =
        memory::command(concat!("remember my api key is sk", "-abcdefghijklmnop")).expect("cmd");
    let r = memory::handle(&db, CO, &cmd, &s).await.expect("secret");
    assert!(r.starts_with("I don't keep"), "{r}");

    // Company › Memory: each note with where it came from, the replaced one under History.
    let v = memory::view(&db, CO, ME).await.expect("view");
    let rows = v["rows"].as_array().expect("rows");
    assert!(
        rows.iter().any(|r| r["source"]["label"]
            .as_str()
            .is_some_and(|l| l.starts_with("From your chat with Chief · "))),
        "{v}"
    );
    let hist = v["summary"]["history"].as_array().expect("history");
    assert!(
        hist.iter()
            .any(|h| h["why"] == "replaced" && h["replacedBy"].is_string()),
        "{v}"
    );
    // Not replaced from a private chat: still in use for the team.
    assert!(
        !hist.iter().any(|h| h["text"] == "We sell to agencies"),
        "{v}"
    );

    // No AI: the pass skips quietly and tries again later; nothing is written.
    asked(&db, "chat-e", json!([]), "we launch in March", "Noted.", 10).await;
    quiet(&db).await;
    let none: Box<memory::Ai> = Box::new(
        |_: String, _: Option<String>, _: String, _: String| -> AiFut {
            Box::pin(async { Err("Connect your AI first".to_owned()) })
        },
    );
    memory::tick(&db, &*none).await.expect("tick");
    let (noted, tried): (i32, bool) =
        sqlx::query_as("select noted_seq, tried_at is not null from chat where id = 'chat-e'")
            .fetch_one(&db)
            .await
            .expect("row");
    assert_eq!((noted, tried), (0, true));
}

/// Two windows sending into one chat at the same moment: both messages kept, each with its own seq. The same send
/// twice (a double click, a retry after a lost reply): one message, the first one back.
#[tokio::test]
async fn appends_are_safe_and_repeat_safe() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    store::ensure(&db, CO, "chat-x", Some(ME), "chief")
        .await
        .expect("chat");
    let mut all = vec![];
    for i in 0..20 {
        let db = db.clone();
        all.push(tokio::spawn(async move {
            store::append(
                &db,
                CO,
                "chat-x",
                "user",
                &format!("window {i}"),
                None,
                None,
                None,
            )
            .await
            .expect("append")
        }));
    }
    let mut seqs: Vec<i32> = vec![];
    for h in all {
        seqs.push(h.await.expect("join").seq);
    }
    seqs.sort();
    assert_eq!(seqs, (1..=20).collect::<Vec<_>>());
    let n: i64 = sqlx::query_scalar("select count(*) from chat_message where chat_id = 'chat-x'")
        .fetch_one(&db)
        .await
        .expect("count");
    assert_eq!(n, 20);

    // Idempotent client key, also when the two arrive together.
    let job = "00000000-0000-4000-8000-0000000000b1";
    let a = memory::record_ask(
        &db,
        CO,
        ME,
        "chief",
        "chat-y",
        &json!([]),
        "find 50 leads",
        None,
        Some("send-1"),
    )
    .await
    .expect("first");
    memory::attach_job(&db, CO, "chat-y", a.seq, job)
        .await
        .expect("attach");
    let b = memory::record_ask(
        &db,
        CO,
        ME,
        "chief",
        "chat-y",
        &json!([]),
        "find 50 leads",
        None,
        Some("send-1"),
    )
    .await
    .expect("again");
    assert!(!a.dup && b.dup && a.seq == b.seq, "{a:?} {b:?}");
    assert_eq!(b.job.as_deref(), Some(job));
    let (x, y) = tokio::join!(
        store::append(
            &db,
            CO,
            "chat-y",
            "user",
            "twice",
            None,
            Some("send-2"),
            None
        ),
        store::append(
            &db,
            CO,
            "chat-y",
            "user",
            "twice",
            None,
            Some("send-2"),
            None
        )
    );
    let (x, y) = (x.expect("x"), y.expect("y"));
    assert_eq!(x.seq, y.seq);
    assert!(x.dup != y.dup);
    let n: i64 = sqlx::query_scalar("select count(*) from chat_message where chat_id = 'chat-y'")
        .fetch_one(&db)
        .await
        .expect("count");
    assert_eq!(n, 2);
    // The chat's title is its first question.
    let t: String = sqlx::query_scalar("select title from chat where id = 'chat-y'")
        .fetch_one(&db)
        .await
        .expect("title");
    assert_eq!(t, "find 50 leads");
}

/// Chats kept before rows (chat_memory.turns) move into rows, in order, with their jobs; the notes pass carries on.
#[tokio::test]
async fn old_transcripts_move_into_rows() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    sqlx::query("insert into chat_memory (company_id, chat_id, user_id, agent, turns, summary, noted_turns, created_at, last_at) values ($1::uuid, 'old-1', $2::uuid, 'search', $3, 'Talked keywords.', 2, now() - interval '2 days', now() - interval '1 day')")
        .bind(CO)
        .bind(ME)
        .bind(json!([
            { "role": "assistant", "text": "Hi" },
            { "role": "user", "text": "Track 'contract software'", "job": "00000000-0000-4000-8000-0000000000f1" },
            { "role": "user", "text": "   " },
            { "role": "assistant", "text": "Tracking it." },
        ]))
        .execute(&db)
        .await
        .expect("old row");
    let sql = include_str!("../../../migrations/0089_chat_rows_from_memory.sql");
    sqlx::raw_sql(sql)
        .execute(&db)
        .await
        .expect("migration 0089");
    let (title, agent, next, noted, summary): (String, String, i32, i32, String) = sqlx::query_as(
        "select title, agent, next_seq, noted_seq, summary from chat where id = 'old-1'",
    )
    .fetch_one(&db)
    .await
    .expect("chat");
    assert_eq!(
        (
            title.as_str(),
            agent.as_str(),
            next,
            noted,
            summary.as_str()
        ),
        (
            "Track 'contract software'",
            "search",
            5,
            2,
            "Talked keywords."
        )
    );
    let msgs = store::range(&db, CO, "old-1", 1, 100).await.expect("msgs");
    let shape: Vec<(i32, &str, &str)> = msgs
        .iter()
        .map(|m| (m.seq, m.role.as_str(), m.text.as_str()))
        .collect();
    assert_eq!(
        shape,
        vec![
            (1, "assistant", "Hi"),
            (2, "user", "Track 'contract software'"),
            (4, "assistant", "Tracking it.")
        ]
    );
    assert_eq!(
        msgs[1].job.as_deref(),
        Some("00000000-0000-4000-8000-0000000000f1")
    );
    assert!(msgs[0].at < msgs[2].at);
    // New messages go after the old ones; running it again changes nothing.
    let a = store::append(&db, CO, "old-1", "user", "and more", None, None, None)
        .await
        .expect("append");
    assert_eq!(a.seq, 5);
    sqlx::raw_sql(sql).execute(&db).await.expect("again");
    assert_eq!(
        store::range(&db, CO, "old-1", 1, 100)
            .await
            .expect("msgs")
            .len(),
        4
    );
}

/// The screen: a reopened chat loads its newest page, "Load earlier" pages back, each answer right after its
/// question (also an old one: never back to Thinking), past chats listed, renamed, searched, archived and deleted.
#[tokio::test]
async fn pages_and_past_chats() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    for i in 0..60 {
        asked(
            &db,
            "chat-p",
            json!([]),
            &format!("question {i}"),
            &format!("answer {i}"),
            60 - i,
        )
        .await;
    }
    let v = store::view_chat(&db, CO, ME, "chat-p", None)
        .await
        .expect("page");
    let rows = v["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 50);
    assert_eq!(v["summary"]["more"], true);
    assert_eq!(rows.last().unwrap()["text"], "answer 59");
    assert!(
        rows.iter().all(|r| r.get("state").is_none()),
        "every answer in place"
    );
    let before = v["nextCursor"].as_i64().expect("cursor") as i32;
    let v2 = store::view_chat(&db, CO, ME, "chat-p", Some(before))
        .await
        .expect("earlier");
    let rows2 = v2["rows"].as_array().expect("rows");
    assert_eq!(rows2.len(), 50);
    let v3 = store::view_chat(
        &db,
        CO,
        ME,
        "chat-p",
        v2["nextCursor"].as_i64().map(|c| c as i32),
    )
    .await
    .expect("last");
    assert_eq!(v3["summary"]["more"], false);
    let rows3 = v3["rows"].as_array().unwrap();
    assert_eq!(rows3[0]["text"], "question 0");
    assert_eq!(
        rows3[1]["text"], "answer 0",
        "answer right after its question"
    );
    assert_eq!(rows.len() + rows2.len() + rows3.len(), 120);
    // A question still waiting says so.
    let wait: String = sqlx::query_scalar("insert into jobs (company_id, kind, input, state, created_by) values ($1::uuid, 'chief.ask', '{}', 'running', $2::uuid) returning id::text")
        .bind(CO)
        .bind(ME)
        .fetch_one(&db)
        .await
        .expect("job");
    memory::record_ask(
        &db,
        CO,
        ME,
        "chief",
        "chat-p",
        &json!([]),
        "still going?",
        Some(&wait),
        None,
    )
    .await
    .expect("ask");
    let v = store::view_chat(&db, CO, ME, "chat-p", None)
        .await
        .expect("page");
    assert_eq!(
        v["rows"].as_array().unwrap().last().unwrap()["state"],
        "thinking"
    );
    // Someone else's chat is not theirs to read.
    let other = store::view_chat(&db, CO, OTHER, "chat-p", None)
        .await
        .expect("other");
    assert_eq!(other["rows"].as_array().unwrap().len(), 0);

    asked(
        &db,
        "chat-q",
        json!([]),
        "plan the Zephyr launch",
        "Here's the plan.",
        1,
    )
    .await;
    let list = store::list(&db, CO, ME, "chief", "", false)
        .await
        .expect("list");
    assert_eq!(list[0]["id"], "chat-q", "newest first");
    assert_eq!(list.len(), 2);
    let found = store::list(&db, CO, ME, "chief", "question 7", false)
        .await
        .expect("search");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["id"], "chat-p");
    store::rename(&db, CO, ME, "chat-q", "Zephyr launch")
        .await
        .expect("rename");
    let found = store::list(&db, CO, ME, "chief", "zephyr", false)
        .await
        .expect("search");
    assert_eq!(found[0]["title"], "Zephyr launch");
    store::archive(&db, CO, ME, "chat-q", true)
        .await
        .expect("archive");
    assert_eq!(
        store::list(&db, CO, ME, "chief", "", false)
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        store::list(&db, CO, ME, "chief", "", true)
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(store::delete(&db, CO, OTHER, "chat-q").await.is_err());
    store::delete(&db, CO, ME, "chat-q").await.expect("delete");
    let n: i64 = sqlx::query_scalar("select count(*) from chat_message where chat_id = 'chat-q'")
        .fetch_one(&db)
        .await
        .expect("n");
    assert_eq!(n, 0);
}

/// A long chat: dated summaries, each of one recorded range and built only from that range's original messages
/// (never from an earlier summary), never splitting a question from its answer, never the last 30 messages.
#[tokio::test]
async fn summaries_come_from_originals() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    let long = "x".repeat(1500);
    for i in 0..60 {
        asked(
            &db,
            "chat-c",
            json!([]),
            &format!("long {i} {long}"),
            &format!("reply {i}"),
            10,
        )
        .await;
    }
    quiet(&db).await;
    let seen = Arc::new(Mutex::new(vec![]));
    let ai = fake_ai(seen.clone());
    for _ in 0..10 {
        if memory::tick(&db, &*ai).await.expect("tick") == 0 {
            break;
        }
    }
    let sums = store::summaries(&db, CO, "chat-c").await.expect("sums");
    assert!(sums.len() >= 2, "{}", sums.len());
    let msgs = store::range(&db, CO, "chat-c", 1, 1000)
        .await
        .expect("msgs");
    let mut next = 1;
    for s in &sums {
        assert_eq!(s.from_seq, next, "ranges follow each other");
        assert!(s.from_at.is_some() && s.to_at.is_some(), "dated");
        let after = msgs.iter().find(|m| m.seq == s.to_seq + 1).expect("after");
        assert_eq!(
            after.role, "user",
            "a question and its answer stay together"
        );
        assert!(
            s.text
                .starts_with(&format!("SUMMARY[Messages {}–{} ", s.from_seq, s.to_seq)),
            "{}",
            s.text
        );
        next = s.to_seq + 1;
    }
    assert!(
        next <= 120 - 30 + 1,
        "the last 30 messages stay word for word"
    );
    let prompts = seen.lock().unwrap().clone();
    let sum_prompts: Vec<&String> = prompts
        .iter()
        .filter(|p| p.starts_with("Messages "))
        .collect();
    assert_eq!(sum_prompts.len(), sums.len());
    for (p, s) in sum_prompts.iter().zip(&sums) {
        assert!(!p.contains("SUMMARY["), "never a summary of a summary");
        let first = msgs.iter().find(|m| m.seq == s.from_seq).unwrap();
        assert!(p.contains(&first.text), "built from the originals");
    }
    let said = memory::conversation(&db, CO, "chat-c", None, "")
        .await
        .expect("conv");
    assert!(said.contains("Summary of messages 1–"), "{}", &said[..300]);
    assert!(
        said.contains(&format!("long 59 {long}")),
        "recent part word for word"
    );
    assert!(said.chars().count() < memory::FULL + 2000);
    // A new CLI session for this chat starts from the same record.
    let seed = memory::session_seed(&db, CO, "chat-c").await.expect("seed");
    assert_eq!(seed, said);
}

/// search_chat finds a fact said at message 10 of a 5,000-message chat, word for word, with its date and chat.
#[tokio::test]
async fn search_finds_old_words() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    store::ensure(&db, CO, "chat-big", Some(ME), "chief")
        .await
        .expect("chat");
    sqlx::query(
        "insert into chat_message (company_id, chat_id, seq, role, text, created_at)
         select $1::uuid, 'chat-big', g, case when g % 2 = 1 then 'user' else 'assistant' end,
                case when g = 10 then 'We agreed Zephyr pricing is $4,200 per seat for the first year'
                     else 'Message ' || g || ' about weekly pipeline numbers and next steps' end,
                now() - make_interval(mins => 5000 - g)
           from generate_series(1, 5000) g",
    )
    .bind(CO)
    .execute(&db)
    .await
    .expect("5000 messages");
    sqlx::query(
        "update chat set next_seq = 5001, title = 'Pricing and pipeline' where id = 'chat-big'",
    )
    .execute(&db)
    .await
    .expect("seq");
    store::ensure(&db, CO, "chat-other", Some(ME), "search")
        .await
        .expect("chat");
    store::append(
        &db,
        CO,
        "chat-other",
        "user",
        "Zephyr is a competitor of ours",
        None,
        None,
        None,
    )
    .await
    .expect("append");
    let t = std::time::Instant::now();
    let hits = memory::search_chat(
        &db,
        CO,
        ME,
        Some("chat-other"),
        "what was the Zephyr pricing we agreed",
    )
    .await
    .expect("search");
    assert!(t.elapsed().as_secs() < 5);
    assert_eq!(hits[0]["chat"], "this chat", "this chat first");
    let hit = hits
        .iter()
        .find(|h| h["message"] == 10)
        .expect("message 10 found");
    assert_eq!(
        hit["text"],
        "We agreed Zephyr pricing is $4,200 per seat for the first year"
    );
    assert_eq!(hit["chat"], "Pricing and pipeline");
    assert!(hit["date"].as_str().is_some_and(|d| d.contains("UTC")));
    // A teammate's search never sees this person's chats.
    let none = memory::search_chat(&db, CO, OTHER, None, "Zephyr pricing")
        .await
        .expect("search");
    assert!(none.is_empty());
    // The prompt of the 5,000-message chat stays in budget and says where the rest is.
    let said = memory::conversation(&db, CO, "chat-big", None, "")
        .await
        .expect("conv");
    assert!(said.chars().count() < memory::FULL + 2000 && said.contains("search_chat"));
    assert!(said.contains("Message 5000 about"));
}

/// Notes as items: the pinned core always goes in; for the question, an old related note beats newer unrelated ones.
/// A correction keeps the old note as history. Forget sticks: out of summaries, search and future learning.
#[tokio::test]
async fn notes_by_relevance_history_and_forgetting() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    let s = src(Some("chat-n"));
    let core = memory::save_note_as(
        &db,
        CO,
        "We only sell to companies in the US",
        "fact",
        None,
        false,
        None,
        true,
        &s,
    )
    .await
    .unwrap()
    .unwrap();
    let icp = memory::save_note(
        &db,
        CO,
        "Our ICP is heads of legal operations at mid-size law firms",
        "fact",
        None,
        false,
        None,
        &s,
    )
    .await
    .unwrap()
    .unwrap();
    sqlx::query(
        "update memory_notes set updated_at = now() - interval '200 days' where id::text = any($1)",
    )
    .bind(vec![core.clone(), icp.clone()])
    .execute(&db)
    .await
    .expect("old");
    for i in 0..30 {
        memory::save_note(
            &db,
            CO,
            &format!("Webinar number {i} had {} sign-ups", i * 7 + 3),
            "fact",
            None,
            false,
            None,
            &s,
        )
        .await
        .unwrap();
    }
    let (c, related) = memory::pick(&db, CO, ME, "chief", "Who is our ICP in legal?")
        .await
        .expect("pick");
    assert!(c.iter().any(|n| n.id == core), "the core always goes in");
    assert!(related.iter().take(3).any(|n| n.id == icp), "{related:?}");
    assert!(related.len() <= memory::RELATED);
    store::ensure(&db, CO, "chat-n", Some(ME), "chief")
        .await
        .unwrap();
    store::append(
        &db,
        CO,
        "chat-n",
        "user",
        "Who is our ICP in legal?",
        None,
        None,
        None,
    )
    .await
    .unwrap();
    let bg = memory::background(&db, CO, ME, "chief", "chat-n")
        .await
        .expect("background");
    assert!(
        bg.contains("heads of legal operations") && bg.contains("only sell to companies in the US"),
        "{bg}"
    );
    assert!(
        !bg.contains("Webinar number 0 "),
        "old unrelated notes stay out"
    );

    // A correction: a new note, the old one kept as history.
    let cmd =
        memory::command("Remember that our ICP is actually heads of legal at enterprise companies")
            .expect("cmd");
    let r = memory::handle(&db, CO, &cmd, &s).await.expect("correct");
    assert!(
        r.starts_with("Updated.") && r.contains("was: Our ICP is heads of legal operations"),
        "{r}"
    );
    let live = memory::notes(&db, CO, ME, "chief").await.unwrap();
    assert!(live.iter().all(|n| n.id != icp));
    assert!(live.iter().any(|n| n.text.contains("enterprise companies")));
    let (at, by): (Option<chrono::DateTime<chrono::Utc>>, Option<String>) = sqlx::query_as(
        "select replaced_at, replaced_by::text from memory_notes where id::text = $1",
    )
    .bind(&icp)
    .fetch_one(&db)
    .await
    .unwrap();
    assert!(at.is_some() && by.is_some(), "kept, marked replaced");

    // Forget: everywhere it could come back from.
    memory::save_note(
        &db,
        CO,
        "We never email prospects on weekends",
        "preference",
        None,
        false,
        None,
        &s,
    )
    .await
    .unwrap();
    store::ensure(&db, CO, "chat-w", Some(ME), "chief")
        .await
        .unwrap();
    store::append(
        &db,
        CO,
        "chat-w",
        "user",
        "We never email prospects on weekends, remember",
        None,
        None,
        None,
    )
    .await
    .unwrap();
    sqlx::query(
        "update chat set summary = 'They never email prospects on weekends.' where id = 'chat-w'",
    )
    .execute(&db)
    .await
    .unwrap();
    store::add_summary(
        &db,
        CO,
        "chat-w",
        &store::Summary {
            from_seq: 1,
            to_seq: 1,
            from_at: None,
            to_at: None,
            text: "They never email prospects on weekends.".into(),
        },
    )
    .await
    .unwrap();
    let cmd = memory::command("forget the weekends rule").expect("cmd");
    let r = memory::handle(&db, CO, &cmd, &s).await.expect("forget");
    assert!(
        r.starts_with("Forgotten: We never email prospects on weekends"),
        "{r}"
    );
    let sum: Option<String> = sqlx::query_scalar("select summary from chat where id = 'chat-w'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(sum.is_none(), "earlier-chat summary dropped");
    assert!(
        store::summaries(&db, CO, "chat-w")
            .await
            .unwrap()
            .is_empty(),
        "range summary dropped"
    );
    let hits = memory::search_chat(&db, CO, ME, None, "email prospects weekends")
        .await
        .unwrap();
    assert!(hits.is_empty(), "{hits:?}");
    let bg = memory::background(&db, CO, ME, "chief", "chat-new")
        .await
        .expect("background");
    assert!(!bg.contains("weekends"), "{bg}");
    // The quiet pass doesn't learn it again.
    asked(
        &db,
        "chat-r",
        json!([]),
        "we never email prospects on weekends",
        "ok",
        10,
    )
    .await;
    quiet(&db).await;
    let relearn: Box<memory::Ai> = Box::new(
        |_: String, _: Option<String>, system: String, prompt: String| -> AiFut {
            Box::pin(async move {
                if system.contains("keep the memory") {
                    // Never named to the AI, not even as "don't keep".
                    assert!(!prompt.contains("weekends"), "{prompt}");
                    Ok(json!({ "notes": [{ "text": "We never email prospects on weekends", "kind": "preference" }], "summary": "Email rules." }).to_string())
                } else {
                    Ok("summary".into())
                }
            })
        },
    );
    memory::tick(&db, &*relearn).await.expect("tick");
    let live = memory::notes(&db, CO, ME, "chief").await.unwrap();
    assert!(
        !live.iter().any(|n| n.text.contains("weekends")),
        "not learned again"
    );
    // History shows it; saying "remember" again brings it back on purpose.
    let v = memory::view(&db, CO, ME).await.unwrap();
    assert!(
        v["summary"]["history"]
            .as_array()
            .unwrap()
            .iter()
            .any(|h| h["why"] == "forgotten")
    );
    let cmd = memory::command("Remember that we never email prospects on weekends").expect("cmd");
    memory::handle(&db, CO, &cmd, &s).await.expect("again");
    assert!(
        !memory::search_chat(&db, CO, ME, None, "email prospects weekends")
            .await
            .unwrap()
            .is_empty()
    );
}

/// Forget matches loosely: shared words first, then the company AI picks the note.
#[tokio::test]
async fn forget_and_correct_loosely() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    let s = src(Some("chat-f"));
    let say = |t: &str| memory::command(t).expect("cmd");
    for t in [
        "Remember that we are pausing all outreach to Ireland until March.",
        "Remember that our fiscal year starts in April",
        "Remember that we never email on weekends",
    ] {
        memory::handle(&db, CO, &say(t), &s).await.expect("keep");
    }
    let r = memory::handle(&db, CO, &say("Forget the Ireland thing."), &s)
        .await
        .expect("forget");
    assert_eq!(
        r,
        "Forgotten: we are pausing all outreach to Ireland until March."
    );
    let list = memory::handle(&db, CO, &Cmd::List, &s).await.expect("list");
    assert!(
        !list.contains("Ireland") && list.contains("fiscal year"),
        "{list}"
    );
    let picker: Box<memory::Ai> = Box::new(
        |_: String, _: Option<String>, system: String, prompt: String| -> AiFut {
            Box::pin(async move {
                assert!(system.contains("drop one note"), "{system}");
                let id = prompt
                    .lines()
                    .find(|l| l.contains("weekends"))
                    .and_then(|l| l.split(": ").next())
                    .unwrap_or("")
                    .to_owned();
                Ok(json!({ "id": id }).to_string())
            })
        },
    );
    let r = memory::handle_with(
        &db,
        CO,
        &say("forget the Saturday rule"),
        &s,
        Some(&*picker),
    )
    .await
    .expect("forget");
    assert_eq!(r, "Forgotten: we never email on weekends.");
    let r = memory::handle(&db, CO, &say("forget the Sunday thing"), &s)
        .await
        .expect("forget");
    assert!(r.starts_with("I couldn't find that"), "{r}");
    let r = memory::handle(
        &db,
        CO,
        &say("Remember that our fiscal year actually starts in July"),
        &s,
    )
    .await
    .expect("correct");
    assert!(
        r.starts_with("Updated.") && r.contains("was: our fiscal year starts in April"),
        "{r}"
    );
    let list = memory::handle(&db, CO, &Cmd::List, &s).await.expect("list");
    assert!(list.contains("July") && !list.contains("April"), "{list}");
}

#[tokio::test]
async fn recall_puts_old_facts_in_every_run() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    store::ensure(&db, CO, "chat-long", Some(ME), "chief")
        .await
        .expect("chat");
    sqlx::query(
        "insert into chat_message (company_id, chat_id, seq, role, text, created_at)
         select $1::uuid, 'chat-long', g, case when g % 2 = 1 then 'user' else 'assistant' end,
                case when g = 11 then 'Our internal codename for the rebrand is BLUE HERON.'
                     when g = 1201 then 'For context, our headquarters is in Pune.'
                     when g = 3801 then 'Update: we moved our headquarters from Pune to Austin last week.'
                     when g = 4999 then 'Can you tighten the sales deck outline?'
                     else 'Message ' || g || ' about the sales deck outline and next steps' end,
                now() - make_interval(mins => 5000 - g)
           from generate_series(1, 5000) g",
    )
    .bind(CO)
    .execute(&db)
    .await
    .expect("5000 messages");
    sqlx::query("update chat set next_seq = 5001 where id = 'chat-long'")
        .execute(&db)
        .await
        .expect("seq");

    // No tool call needed: the fact is in the run's background.
    let b = memory::recall(&db, CO, ME, "chat-long", "Where is our headquarters now?").await;
    assert!(b.starts_with("From earlier"), "{b}");
    let austin = b
        .lines()
        .find(|l| l.contains("Pune to Austin"))
        .expect("newer fact");
    let pune = b
        .lines()
        .find(|l| l.contains("is in Pune"))
        .expect("older fact");
    assert!(
        austin.contains("[current]") && pune.contains("[older]"),
        "{b}"
    );
    assert!(
        b.find("Pune to Austin") < b.find("is in Pune"),
        "newest first: {b}"
    );

    // A vague follow-up is widened with what the person said just before.
    store::append(
        &db,
        CO,
        "chat-long",
        "user",
        "Back to the rebrand codename question.",
        None,
        None,
        None,
    )
    .await
    .expect("append");
    store::append(
        &db,
        CO,
        "chat-long",
        "user",
        "What was it again?",
        None,
        None,
        None,
    )
    .await
    .expect("append");
    let b = memory::recall(&db, CO, ME, "chat-long", "What was it again?").await;
    assert!(b.contains("BLUE HERON"), "{b}");

    // Forgotten facts never come back through recall.
    let s = src(Some("chat-long"));
    memory::handle(
        &db,
        CO,
        &memory::command("Remember that the rebrand codename is BLUE HERON").expect("cmd"),
        &s,
    )
    .await
    .expect("keep");
    memory::handle(
        &db,
        CO,
        &memory::command("Forget the codename thing.").expect("cmd"),
        &s,
    )
    .await
    .expect("forget");
    let b = memory::recall(&db, CO, ME, "chat-long", "What is the rebrand codename?").await;
    assert!(!b.contains("BLUE HERON"), "{b}");
}

/// A note the person asked to keep, and a standing rule the quiet pass learns, are pinned: every prompt has them,
/// whatever the question, even behind dozens of newer notes; "what do you remember about me?" lists them.
#[tokio::test]
async fn asked_notes_and_rules_are_always_in() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    let s = src(Some("chat-pin"));
    let cmd = memory::command("Remember that we are pausing all outreach to Ireland until March.")
        .expect("cmd");
    memory::handle(&db, CO, &cmd, &s).await.expect("remember");
    let kept = memory::notes(&db, CO, ME, "chief").await.unwrap();
    let ireland = kept
        .iter()
        .find(|n| n.text.contains("Ireland"))
        .expect("kept");
    assert!(ireland.pinned, "asked to remember = pinned");
    for i in 0..40 {
        memory::save_note(
            &db,
            CO,
            &format!("About you: webinar {i} drew {} people", i * 3 + 1),
            "fact",
            None,
            false,
            None,
            &s,
        )
        .await
        .unwrap();
    }
    for ask in [
        "What do you know about me?",
        "Plan outreach for next week",
        "hi",
    ] {
        let (core, _) = memory::pick(&db, CO, ME, "outbound", ask).await.unwrap();
        assert!(
            core.iter().any(|n| n.text.contains("Ireland")),
            "{ask}: {core:?}"
        );
    }
    store::ensure(&db, CO, "chat-pin", Some(ME), "chief")
        .await
        .unwrap();
    store::append(
        &db,
        CO,
        "chat-pin",
        "user",
        "What do you know about me?",
        None,
        None,
        None,
    )
    .await
    .unwrap();
    let bg = memory::background(&db, CO, ME, "chief", "chat-pin")
        .await
        .expect("background");
    assert!(
        bg.contains("Ireland until March") && bg.contains("asked you to remember"),
        "{bg}"
    );
    // Asked in other words, still the list (not left to the model).
    for q in [
        "What do you remember about me?",
        "what do you know about me",
        "What do you remember?",
        "What have you noted about us?",
        "What do you remember about our company?",
    ] {
        assert_eq!(memory::command(q), Some(Cmd::List), "{q}");
    }
    // A question about the company is for the AI (it uses the profile), not the notes list (walk me-1).
    for q in [
        "What do you know about my company?",
        "What do you know about our ICP?",
    ] {
        assert_eq!(memory::command(q), None, "{q}");
    }
    let list = memory::handle(&db, CO, &Cmd::List, &s).await.unwrap();
    assert!(list.contains("Ireland"), "{list}");

    // The quiet pass: a decision or a standing rule is pinned even when the model didn't say core.
    asked(
        &db,
        "chat-q",
        json!([]),
        "we decided to stop emailing on Fridays",
        "ok",
        10,
    )
    .await;
    quiet(&db).await;
    let ai: Box<memory::Ai> = Box::new(
        |_: String, _: Option<String>, system: String, _: String| -> AiFut {
            Box::pin(async move {
                if system.contains("keep the memory") {
                    Ok(json!({ "notes": [
                        { "text": "We never email prospects on Fridays", "kind": "preference" },
                        { "text": "Launch date moved to May", "kind": "decision" },
                        { "text": "The person likes short answers", "kind": "fact" },
                        // Asked to remember in Spanish: no English keyword, pinned because the model says asked.
                        { "text": "Nuestro año fiscal empieza en febrero", "kind": "fact", "asked": true },
                        { "text": "Wir schreiben auf Deutsch an Kunden in Österreich", "kind": "preference", "core": true },
                        { "text": "Le client préfère les appels le matin", "kind": "preference" }
                    ], "summary": "Email rules." })
                    .to_string())
                } else {
                    Ok("summary".into())
                }
            })
        },
    );
    memory::tick(&db, &*ai).await.expect("tick");
    let live = memory::notes(&db, CO, ME, "chief").await.unwrap();
    let pinned = |t: &str| live.iter().find(|n| n.text.contains(t)).map(|n| n.pinned);
    assert_eq!(pinned("Fridays"), Some(true));
    assert_eq!(pinned("Launch date"), Some(true));
    assert_eq!(pinned("short answers"), Some(false));
    assert_eq!(
        pinned("año fiscal"),
        Some(true),
        "asked to remember in Spanish = pinned"
    );
    assert_eq!(pinned("Österreich"), Some(true), "core in German = pinned");
    assert_eq!(
        pinned("appels le matin"),
        Some(false),
        "neither asked nor core"
    );
    // The remember tool (what the chat AI calls for "recuerda que …"): always pinned, whatever the language.
    let tool = Cmd::Remember("Recuerda: nunca enviamos correos los domingos".into());
    memory::handle(&db, CO, &tool, &s)
        .await
        .expect("remember es");
    let live = memory::notes(&db, CO, ME, "chief").await.unwrap();
    assert_eq!(
        live.iter()
            .find(|n| n.text.contains("domingos"))
            .map(|n| n.pinned),
        Some(true),
        "the remember tool in Spanish = pinned"
    );
}

/// "Forget" reaches every way a fact could come back: the chat's Claude Code / Codex session that heard it is dropped
/// (the next message starts a new one), and the seed that new session starts from leaves out the messages that said it.
#[tokio::test]
async fn forget_drops_sessions_and_the_seed() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    store::ensure(&db, CO, "chat-s", Some(ME), "chief")
        .await
        .expect("chat");
    store::ensure(&db, CO, "chat-t", Some(ME), "chief")
        .await
        .expect("chat");
    for (chat, seq, role, text) in [
        (
            "chat-s",
            1,
            "user",
            "We are pausing all outreach to Ireland until March",
        ),
        (
            "chat-s",
            2,
            "assistant",
            "Got it, no Ireland outreach until March.",
        ),
        ("chat-s", 3, "user", "Our fiscal year starts in April"),
        ("chat-t", 1, "user", "What should we post this week?"),
    ] {
        sqlx::query("insert into chat_message (company_id, chat_id, seq, role, text) values ($1::uuid, $2, $3, $4, $5)")
            .bind(CO)
            .bind(chat)
            .bind(seq)
            .bind(role)
            .bind(text)
            .execute(&db)
            .await
            .expect("msg");
    }
    for chat in ["chat-s", "chat-t"] {
        store::set_cli_session(&db, CO, chat, "claude", Some("sess-1"))
            .await
            .expect("sess");
    }
    let s = src(Some("chat-s"));
    let say = |t: &str| memory::command(t).expect("cmd");
    memory::handle(
        &db,
        CO,
        &say("Remember that we are pausing all outreach to Ireland until March."),
        &s,
    )
    .await
    .expect("keep");
    let before = memory::session_seed(&db, CO, "chat-s").await.expect("seed");
    assert!(before.contains("Ireland"), "{before}");
    memory::handle(&db, CO, &say("Forget the Ireland thing."), &s)
        .await
        .expect("forget");
    assert_eq!(
        store::cli_session(&db, CO, "chat-s").await.expect("s"),
        None,
        "the session that heard it isn't resumed"
    );
    // chat-t never said it, but every prompt it got carried the standing note: its session heard the fact too
    //, so it isn't resumed either.
    assert_eq!(
        store::cli_session(&db, CO, "chat-t").await.expect("t"),
        None,
        "a chat that only got it through the standing notes isn't resumed"
    );
    let seed = memory::session_seed(&db, CO, "chat-s").await.expect("seed");
    assert!(!seed.contains("Ireland"), "{seed:?}");
    assert!(
        seed.contains("fiscal year"),
        "{seed:?} / before: {before:?}"
    );
}

/// A session is as old as the run that made it: one saved after a forget by a run queued before it still counts as
/// made before (its prompt carried the fact); one made after the forget is resumed; a forget that touches no note
/// changes nothing.
#[tokio::test]
async fn sessions_carry_the_memory_generation() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    for chat in ["chat-g1", "chat-g2"] {
        store::ensure(&db, CO, chat, Some(ME), "chief")
            .await
            .expect("chat");
    }
    assert_eq!(memory::generation(&db, CO).await.unwrap(), 0);
    memory::add(&db, CO, ME, "Our codename for the launch is Bluebird", None)
        .await
        .unwrap();
    // chat-g1's answer was queued at generation 0 and is still running when the fact is forgotten in another chat.
    sqlx::query("insert into jobs (company_id, kind, state, input, created_by, chat_id, started_at) values ($1::uuid, 'chief.ask', 'running', $2, $3::uuid, 'chat-g1', now())")
        .bind(CO)
        .bind(json!({ "agent": "chief", "ask": "hi", "chatId": "chat-g1", "memGen": 0 }))
        .bind(ME)
        .execute(&db)
        .await
        .expect("job");
    let s = src(Some("chat-other"));
    let said = memory::handle(
        &db,
        CO,
        &memory::command("Forget the codename note").expect("cmd"),
        &s,
    )
    .await
    .unwrap();
    assert!(said.starts_with("Forgotten"), "{said}");
    assert_eq!(memory::generation(&db, CO).await.unwrap(), 1);
    // Its session event comes in after the forget: still old.
    store::set_cli_session(&db, CO, "chat-g1", "claude", Some("sess-g1"))
        .await
        .unwrap();
    assert_eq!(
        store::cli_session(&db, CO, "chat-g1").await.unwrap(),
        None,
        "a run that started before the forget made an old session"
    );
    // A run after the forget (no answer queued before it): resumed.
    store::set_cli_session(&db, CO, "chat-g2", "codex", Some("sess-g2"))
        .await
        .unwrap();
    assert_eq!(
        store::cli_session(&db, CO, "chat-g2").await.unwrap(),
        Some(("codex".into(), "sess-g2".into()))
    );
    // Nothing found to forget: no new generation, the session stays.
    memory::handle(
        &db,
        CO,
        &memory::command("Forget the zanzibar note").expect("cmd"),
        &s,
    )
    .await
    .unwrap();
    assert_eq!(memory::generation(&db, CO).await.unwrap(), 1);
    assert!(
        store::cli_session(&db, CO, "chat-g2")
            .await
            .unwrap()
            .is_some()
    );
}

/// A test run (open 6): a note true only for a while ("we're at a trade show this week") ends, and the Claude Code
/// session that heard it (a kept-warm or resumed one) is not resumed after; the ended note shows in Memory history.
#[tokio::test]
async fn an_ended_note_drops_the_session_and_shows_in_history() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    store::ensure(&db, CO, "chat-end", Some(ME), "chief")
        .await
        .expect("chat");
    memory::add(&db, CO, ME, "We're at a trade show this week", None)
        .await
        .unwrap();
    store::set_cli_session(&db, CO, "chat-end", "claude", Some("sess-end"))
        .await
        .unwrap();
    assert!(
        store::cli_session(&db, CO, "chat-end")
            .await
            .unwrap()
            .is_some(),
        "the note is still in force: the session is resumed"
    );
    // Its last day passed.
    sqlx::query("update memory_notes set until = current_date - 1 where company_id = $1::uuid")
        .bind(CO)
        .execute(&db)
        .await
        .expect("end");
    assert_eq!(
        store::cli_session(&db, CO, "chat-end").await.unwrap(),
        None,
        "a session made while the note was in force isn't resumed after it ended"
    );
    // Once: a session made after it ended is resumed.
    store::set_cli_session(&db, CO, "chat-end", "claude", Some("sess-new"))
        .await
        .unwrap();
    assert_eq!(
        store::cli_session(&db, CO, "chat-end").await.unwrap(),
        Some(("claude".into(), "sess-new".into()))
    );
    let h = memory::history(&db, CO, ME).await.unwrap();
    assert!(
        h.as_array().unwrap().iter().any(|n| n["why"] == "ended"
            && n["text"].as_str().unwrap_or("").contains("trade show")),
        "{h}"
    );
}

/// Every forgotten note stays out of the seed, recall and search, not only the newest 50.
#[tokio::test]
async fn every_forgotten_note_stays_out() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    store::ensure(&db, CO, "chat-f", Some(ME), "chief")
        .await
        .unwrap();
    let text = |i: usize| format!("Codeword kx{i}a qv{i}b");
    for i in 0..62 {
        memory::add(&db, CO, ME, &text(i), None).await.unwrap();
        let id: String = sqlx::query_scalar(
            "select id::text from memory_notes where company_id = $1::uuid and text = $2",
        )
        .bind(CO)
        .bind(text(i))
        .fetch_one(&db)
        .await
        .unwrap();
        // The first one forgotten is the oldest: past the old 50-note window.
        memory::forget_note(&db, CO, ME, &id).await.unwrap();
    }
    assert_eq!(memory::generation(&db, CO).await.unwrap(), 62);
    for (seq, t) in [
        (1, "Remember: codeword kx0a qv0b".to_owned()),
        (2, "The kx0a qv0b codeword, noted".to_owned()),
        (3, "Our fiscal year starts in April".to_owned()),
        (4, "The codeword kx61a qv61b too".to_owned()),
    ] {
        store::append(
            &db,
            CO,
            "chat-f",
            if seq % 2 == 1 { "user" } else { "assistant" },
            &t,
            None,
            None,
            None,
        )
        .await
        .unwrap();
    }
    let seed = memory::session_seed(&db, CO, "chat-f").await.unwrap();
    assert!(seed.contains("fiscal year"), "{seed}");
    assert!(!seed.contains("kx0a"), "the oldest forgotten note: {seed}");
    assert!(!seed.contains("kx61a"), "{seed}");
    let found = memory::recall_items(&db, CO, ME, "other-chat", "kx0a qv0b codeword")
        .await
        .unwrap();
    assert!(found.iter().all(|r| !r.text.contains("kx0a")), "{found:?}");
    let hits = store::search(&db, CO, ME, Some("chat-f"), "kx0a", 10)
        .await
        .unwrap();
    assert!(hits.is_empty(), "{hits:?}");
}

/// Pinned notes always go in, every one, whatever else is kept: 45 standing notes (over the usual room) behind 400
/// newer notes all reach the prompt, restrictions first, with a line saying there are more than usual; the memory
/// screen says so too.
#[tokio::test]
async fn every_pinned_note_goes_in_restrictions_first() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    let rule = |i: usize| {
        if i < 8 {
            format!("Never contact prospects in market {i} before the new contract is signed")
        } else {
            format!(
                "Fact {i}: the team office {i} sits on Main Street with parking for visitors and a big lobby"
            )
        }
    };
    for i in 0..45 {
        sqlx::query("insert into memory_notes (company_id, text, kind, pinned, updated_at) values ($1::uuid, $2, 'fact', true, now() - make_interval(days => 400 - $3))")
            .bind(CO)
            .bind(rule(i))
            .bind(i as i32)
            .execute(&db)
            .await
            .unwrap();
    }
    for i in 0..400_i32 {
        sqlx::query("insert into memory_notes (company_id, text, kind, pinned, updated_at) values ($1::uuid, $2, 'fact', false, now() - make_interval(mins => $3))")
            .bind(CO)
            .bind(format!("Webinar {i} drew {} people about market strategy", i * 3))
            .bind(i)
            .execute(&db)
            .await
            .unwrap();
    }
    store::ensure(&db, CO, "chat-p", Some(ME), "chief")
        .await
        .unwrap();
    store::append(
        &db,
        CO,
        "chat-p",
        "user",
        "Plan the webinar market strategy",
        None,
        None,
        None,
    )
    .await
    .unwrap();
    let bg = memory::background(&db, CO, ME, "chief", "chat-p")
        .await
        .expect("background");
    let at = |t: &str| {
        bg.find(t)
            .unwrap_or_else(|| panic!("missing {t:?} in {bg}"))
    };
    for i in 0..45 {
        at(&rule(i));
    }
    assert!(bg.contains(memory::CORE_OVER_LINE), "{bg}");
    let last_restriction = (0..8).map(|i| at(&rule(i))).max().unwrap();
    let first_other = (8..45).map(|i| at(&rule(i))).min().unwrap();
    assert!(last_restriction < first_other, "restrictions first: {bg}");
    let (_, related) = memory::pick(&db, CO, ME, "chief", "webinar").await.unwrap();
    assert!(!related.is_empty() && related.iter().all(|n| !n.pinned));
    let v = memory::view(&db, CO, ME).await.unwrap();
    let st = &v["summary"]["standing"];
    assert_eq!(st["over"], true, "{st}");
    assert_eq!(st["count"], 45, "{st}");
}

/// a note true only for a while ends. The quiet pass keeps "we're at a trade show this week" with its last day;
/// past it the note reaches no prompt (core, related, background, the memory list); said again later it is a new live
/// note, not the ended one bumped. A newer note on the same subject replaces an older one. A lasting note said again
/// is never made to end, and a pinned note stays in every prompt however old it is (no decay); an old unpinned note
/// still comes up when it matches.
#[tokio::test]
async fn notes_true_for_a_while_end_and_pinned_never_fade() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    let s = src(Some("chat-r103"));
    // A lasting pinned rule and an unpinned fact, both two years old.
    let rule = memory::save_note_as(
        &db,
        CO,
        "We never contact companies in Ireland",
        "decision",
        None,
        false,
        None,
        true,
        &s,
    )
    .await
    .unwrap()
    .unwrap();
    let old_fact = memory::save_note(
        &db,
        CO,
        "Our webinar on renewals drew 40 people",
        "fact",
        None,
        false,
        None,
        &s,
    )
    .await
    .unwrap()
    .unwrap();
    sqlx::query("update memory_notes set updated_at = now() - interval '2 years', created_at = now() - interval '2 years' where id::text = any($1)")
        .bind(vec![rule.clone(), old_fact.clone()])
        .execute(&db)
        .await
        .unwrap();

    asked(
        &db,
        "chat-r103",
        json!([]),
        "we're at a trade show this week, keep replies short",
        "ok",
        10,
    )
    .await;
    quiet(&db).await;
    let seen = Arc::new(Mutex::new(vec![]));
    let seen2 = seen.clone();
    let sunday = (chrono::Utc::now().date_naive() + chrono::Duration::days(3)).to_string();
    let ai: Box<memory::Ai> = Box::new(
        move |_: String, _: Option<String>, system: String, prompt: String| -> AiFut {
            let sunday = sunday.clone();
            let seen = seen2.clone();
            Box::pin(async move {
                if system.contains("keep the memory") {
                    seen.lock().unwrap().push(prompt);
                    Ok(json!({ "notes": [
                    { "text": "The person is at a trade show this week", "kind": "fact", "asked": true, "until": sunday },
                    // The lasting rule said again, wrongly dated: it must not start to end.
                    { "text": "We never contact companies in Ireland", "kind": "decision", "until": sunday },
                ], "summary": "Trade show week." })
                .to_string())
                } else {
                    Ok("summary".into())
                }
            })
        },
    );
    memory::tick(&db, &*ai).await.expect("tick");
    let p = seen.lock().unwrap()[0].clone();
    assert!(
        p.starts_with("Today is "),
        "the pass knows today's date: {p}"
    );
    let live = memory::notes(&db, CO, ME, "chief").await.unwrap();
    let show = live
        .iter()
        .find(|n| n.text.contains("trade show"))
        .expect("kept")
        .clone();
    assert!(show.until.is_some(), "time-bound: {show:?}");
    let r = live.iter().find(|n| n.id == rule).expect("rule");
    assert_eq!(
        r.until, None,
        "a lasting note said again never starts to end"
    );

    // While it holds: in the prompt with its last day.
    store::ensure(&db, CO, "chat-r103b", Some(ME), "chief")
        .await
        .unwrap();
    store::append(
        &db,
        CO,
        "chat-r103b",
        "user",
        "What do you know about me?",
        None,
        None,
        None,
    )
    .await
    .unwrap();
    let bg = memory::background(&db, CO, ME, "chief", "chat-r103b")
        .await
        .unwrap();
    assert!(
        bg.contains("trade show") && bg.contains("holds until"),
        "{bg}"
    );

    // Past its last day: nowhere.
    sqlx::query("update memory_notes set until = current_date - 1 where id::text = $1")
        .bind(&show.id)
        .execute(&db)
        .await
        .unwrap();
    let bg = memory::background(&db, CO, ME, "chief", "chat-r103b")
        .await
        .unwrap();
    assert!(!bg.contains("trade show"), "{bg}");
    let (core, related) = memory::pick(&db, CO, ME, "chief", "trade show")
        .await
        .unwrap();
    assert!(
        !core
            .iter()
            .chain(&related)
            .any(|n| n.text.contains("trade show"))
    );
    let list = memory::view(&db, CO, ME).await.unwrap();
    assert!(!list["rows"].to_string().contains("trade show"), "{list}");
    // It shows in Memory's history as ended.
    assert!(
        list["summary"]["history"]
            .as_array()
            .unwrap()
            .iter()
            .any(|h| h["text"].as_str().unwrap_or("").contains("trade show") && h["why"] == "ended"),
        "{list}"
    );
    let said = memory::handle(&db, CO, &Cmd::List, &s).await.unwrap();
    assert!(!said.contains("trade show"), "{said}");

    // Pinned never fades: the two-year-old rule is in every prompt, whatever is asked.
    for q in ["hi", "plan next week", "trade show"] {
        let (core, _) = memory::pick(&db, CO, ME, "outbound", q).await.unwrap();
        assert!(core.iter().any(|n| n.id == rule), "{q}: {core:?}");
    }
    // An old unpinned note still comes up when it matches (older ones rank lower, they don't vanish).
    let (_, related) = memory::pick(&db, CO, ME, "chief", "webinar renewals")
        .await
        .unwrap();
    assert!(related.iter().any(|n| n.id == old_fact), "{related:?}");

    // Said again at the next show: a new live note, not the ended one bumped (which would stay ended).
    let again = memory::save_note(
        &db,
        CO,
        "The person is at a trade show this week",
        "fact",
        None,
        false,
        None,
        &s,
    )
    .await
    .unwrap()
    .unwrap();
    assert_ne!(again, show.id);
    let live = memory::notes(&db, CO, ME, "chief").await.unwrap();
    assert!(live.iter().any(|n| n.id == again));

    // A newer note on the same subject replaces the older one: only the newer reaches the prompt.
    let newer = memory::save_note(
        &db,
        CO,
        "Our webinar on renewals drew 85 people",
        "correction",
        None,
        false,
        Some(&old_fact),
        &s,
    )
    .await
    .unwrap()
    .unwrap();
    let (core, related) = memory::pick(&db, CO, ME, "chief", "webinar renewals")
        .await
        .unwrap();
    let all: Vec<&str> = core
        .iter()
        .chain(&related)
        .map(|n| n.text.as_str())
        .collect();
    assert!(all.iter().any(|t| t.contains("85")), "{all:?}");
    assert!(
        !core.iter().chain(&related).any(|n| n.id == old_fact),
        "{all:?}"
    );
    assert!(!newer.is_empty());
}

/// Memory upkeep (long-chat summaries, the quiet-chat notes pass) never sends a forgotten fact to
/// the AI, not even under "never keep these"; a summary the AI writes is filtered before it's saved; and a forget
/// that lands while the AI works keeps nothing of that call.
#[tokio::test]
async fn background_memory_never_sends_forgotten_facts() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    let s = src(Some("chat-f"));
    for t in [
        "Our pricing page lives at acme.com",
        "We never email prospects on weekends",
    ] {
        memory::save_note(&db, CO, t, "fact", None, false, None, &s)
            .await
            .unwrap();
    }
    for f in ["forget the acme.com note", "forget the weekends rule"] {
        memory::handle(&db, CO, &memory::command(f).expect("cmd"), &s)
            .await
            .expect("forget");
    }
    // A long chat that mentions both, mixed into lines that also carry other facts.
    let long = "x".repeat(1500);
    for i in 0..60 {
        asked(
            &db,
            "chat-f",
            json!([]),
            &format!("long {i} {long}. Our pricing page lives at acme.com. Launch is May 4."),
            &format!("reply {i}. We never email prospects on weekends."),
            10,
        )
        .await;
    }
    // A summary saved before (kept on the chat): filtered too.
    sqlx::query("update chat set summary = 'They never email prospects on weekends. Pricing at acme.com.' where id = 'chat-f'")
        .execute(&db)
        .await
        .unwrap();
    quiet(&db).await;
    let seen = Arc::new(Mutex::new(vec![]));
    let s2 = seen.clone();
    let ai: Box<memory::Ai> = Box::new(
        move |_: String, _: Option<String>, system: String, prompt: String| -> AiFut {
            let s2 = s2.clone();
            Box::pin(async move {
                s2.lock().unwrap().push(prompt);
                if system.contains("keep the memory") {
                    Ok(json!({ "notes": [], "summary": "Launch is May 4. Pricing page: acme.com." }).to_string())
                } else {
                    Ok("They launch May 4. They never email prospects on weekends.".into())
                }
            })
        },
    );
    for _ in 0..10 {
        if memory::tick(&db, &*ai).await.expect("tick") == 0 {
            break;
        }
    }
    let prompts = seen.lock().unwrap().clone();
    assert!(prompts.len() >= 2, "both passes ran: {}", prompts.len());
    for p in &prompts {
        assert!(
            !p.contains("acme.com") && !p.contains("weekends"),
            "a forgotten fact went to the AI: {}",
            &p[p.len().saturating_sub(600)..]
        );
    }
    let sums = store::summaries(&db, CO, "chat-f").await.unwrap();
    assert!(!sums.is_empty());
    for x in &sums {
        assert!(!x.text.contains("weekends"), "{}", x.text);
    }
    let sum: Option<String> = sqlx::query_scalar("select summary from chat where id = 'chat-f'")
        .fetch_one(&db)
        .await
        .unwrap();
    assert!(
        sum.as_deref().is_some_and(|t| !t.contains("acme.com")),
        "{sum:?}"
    );

    // A forget while the notes pass waits on the AI: nothing of that call is kept.
    memory::save_note(
        &db,
        CO,
        "Our launch city is Austin",
        "fact",
        None,
        false,
        None,
        &s,
    )
    .await
    .unwrap();
    asked(&db, "chat-g", json!([]), "We meet on Tuesdays", "ok", 10).await;
    quiet(&db).await;
    let db2 = db.clone();
    let forgets: Box<memory::Ai> = Box::new(
        move |_: String, _: Option<String>, system: String, _: String| -> AiFut {
            let db2 = db2.clone();
            Box::pin(async move {
                if system.contains("keep the memory") {
                    let cmd = memory::command("forget the Austin note").expect("cmd");
                    memory::handle(&db2, CO, &cmd, &src(None))
                        .await
                        .expect("forget");
                    Ok(json!({ "notes": [{ "text": "The team meets on Tuesdays", "kind": "fact" }], "summary": "Meetings." }).to_string())
                } else {
                    Ok("s".into())
                }
            })
        },
    );
    memory::tick(&db, &*forgets).await.expect("tick");
    let live = memory::notes(&db, CO, ME, "chief").await.unwrap();
    assert!(
        !live.iter().any(|n| n.text.contains("Tuesdays")),
        "kept from a call that raced a forget"
    );
}
