//! Private stays private; forgetting takes the fact, and only the fact, out of what
//! the AI knows. Its own test binary: it points every AI provider at a stand-in (process-wide).
#![allow(clippy::unwrap_used, clippy::expect_used)]
use gtm_areas::b::memory::{self, AiFut};
use gtm_areas::b::{ai, chat_index, chat_store as store};
use gtm_db::testing::TempPg;
use serde_json::json;
use sqlx::PgPool;
use std::sync::{Arc, Mutex};
use wiremock::{Mock, MockServer, ResponseTemplate, matchers::method};

const CO: &str = "00000000-0000-4000-8000-0000000006c1";
const ME: &str = "00000000-0000-4000-8000-0000000006a1";
const MATE: &str = "00000000-0000-4000-8000-0000000006a2";

async fn setup() -> Option<(TempPg, PgPool)> {
    let Some(pg) = TempPg::start().await else {
        assert!(
            std::env::var_os("PG_BIN").is_none(),
            "Postgres didn't start or a migration failed"
        );
        eprintln!("skipped: no Postgres binaries");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let here = std::env::var("CARGO_MANIFEST_DIR").expect("run by cargo");
    gtm_db::migrate::migrate(
        &db,
        &std::path::Path::new(&here).join("../../migrations"),
        |_| {},
    )
    .await
    .expect("migrations");
    sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'Brightloom')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("workspace");
    for (u, e) in [(ME, "me@brightloom.test"), (MATE, "mate@brightloom.test")] {
        sqlx::query("insert into users (id, email) values ($1::uuid, $2)")
            .bind(u)
            .bind(e)
            .execute(&db)
            .await
            .expect("user");
        sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
            .bind(u)
            .bind(CO)
            .execute(&db)
            .await
            .expect("member");
    }
    Some((pg, db))
}

async fn forget(db: &PgPool, text: &str) {
    sqlx::query("insert into memory_notes (company_id, text, kind, forgotten_at) values ($1::uuid, $2, 'fact', now())")
        .bind(CO)
        .bind(text)
        .execute(db)
        .await
        .expect("forgotten");
}

/// #1: the owner talks about confidential acquisition talks in their private chat; the memory pass rightly calls it
/// a company fact (`personal: false`), and offers a correction of a company note. Teammates' memory, prompts and the
/// Memory screen's history never get either; the owner keeps both as their own notes.
#[tokio::test]
async fn area1_private_chat_facts_never_become_company_memory() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    // A company note everyone reads, and the owner's private chat.
    let src = memory::Source {
        user: MATE,
        agent: "chief",
        chat: None,
    };
    let company_note = memory::save_note(
        &db,
        CO,
        "We sell only to US companies",
        "fact",
        None,
        false,
        None,
        &src,
    )
    .await
    .expect("note")
    .expect("id");
    let job: String = sqlx::query_scalar("insert into jobs (company_id, kind, input, state, progress, created_by, done_at) values ($1::uuid, 'chief.ask', $2, 'done', $3, $4::uuid, now() - interval '10 minutes') returning id::text")
        .bind(CO)
        .bind(json!({ "agent": "chief", "ask": "We're in acquisition talks with Tallyspring, keep it quiet", "chatId": "c-private" }))
        .bind(json!({ "text": "Understood." }))
        .bind(ME)
        .fetch_one(&db)
        .await
        .expect("job");
    memory::record_ask(
        &db,
        CO,
        ME,
        "chief",
        "c-private",
        &json!([]),
        "We're in acquisition talks with Tallyspring, keep it quiet",
        Some(&job),
        None,
    )
    .await
    .expect("record");
    sqlx::query("update chat set updated_at = now() - interval '5 minutes'")
        .execute(&db)
        .await
        .expect("quiet");
    let replaces = company_note.clone();
    let ai: Box<memory::Ai> = Box::new(move |_, _, system: String, _| -> AiFut {
        let replaces = replaces.clone();
        Box::pin(async move {
            Ok(if system.contains("keep the memory") {
                json!({ "notes": [
                    { "text": "Brightloom is in acquisition talks with Tallyspring", "kind": "fact", "personal": false, "core": true },
                    { "text": "We now sell to US and Canadian companies", "kind": "correction", "personal": false, "replaces": replaces },
                ], "summary": "Acquisition talks." })
                .to_string()
            } else {
                "SUMMARY".into()
            })
        })
    });
    memory::tick(&db, &*ai).await.expect("tick");
    let mate = memory::notes(&db, CO, MATE, "chief").await.expect("notes");
    let mate_texts: Vec<&str> = mate.iter().map(|n| n.text.as_str()).collect();
    assert!(
        !mate_texts.iter().any(|t| t.contains("Tallyspring")),
        "a teammate reads the private fact: {mate_texts:?}"
    );
    assert!(
        !mate_texts.iter().any(|t| t.contains("Canadian")),
        "a teammate reads the private correction: {mate_texts:?}"
    );
    assert!(
        mate.iter().any(|n| n.id == company_note),
        "the company note was replaced from a private chat: {mate_texts:?}"
    );
    let history = memory::history(&db, CO, MATE).await.expect("history");
    assert!(
        !history.to_string().contains("Canadian"),
        "history: {history}"
    );
    let mine = memory::notes(&db, CO, ME, "chief").await.expect("notes");
    assert!(
        mine.iter()
            .any(|n| n.text.contains("Tallyspring") && n.personal),
        "the owner keeps it as their own: {:?}",
        mine.iter().map(|n| &n.text).collect::<Vec<_>>()
    );
    // A teammate's new chat gets none of it either.
    let bg = memory::background(&db, CO, MATE, "chief", "c-mate")
        .await
        .expect("background");
    assert!(!bg.contains("Tallyspring"), "{bg}");
}

///: what a person types and a table row's words go to the AI as they are, on the company's own key too,
/// also when they say something forgotten.
#[tokio::test]
async fn typed_words_and_records_go_to_the_ai_as_they_are() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    forget(&db, ATLAS).await;
    let keys = gtm_areas::abm_linkedin::util::abm_key_from_env();
    let sealed = gtm_areas::abm_linkedin::util::seal(
        &keys,
        &ai::key_ctx(ME, "openai"),
        &json!("sk-test-wiremock-only-0006"),
    )
    .expect("seal");
    sqlx::query("insert into ai_keys (user_id, provider, key_sealed, hint, model) values ($1, 'openai', $2, '0006', 'gpt-test')")
        .bind(ME)
        .bind(&sealed)
        .execute(&db)
        .await
        .expect("key");
    let s = MockServer::start().await;
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    let rec = seen.clone();
    Mock::given(method("POST"))
        .respond_with(move |r: &wiremock::Request| {
            rec.lock()
                .unwrap()
                .push(String::from_utf8_lossy(&r.body).into_owned());
            ResponseTemplate::new(200).set_body_json(json!({
                "choices": [{ "message": { "content": "A line." }, "finish_reason": "stop" }]
            }))
        })
        .mount(&s)
        .await;
    ai::set_test_base(Some(&s.uri()));
    let typed = "We're launching Atlas in Boston on March 14. Write the invite.";
    ai::ask(
        &db,
        CO,
        Some(ME),
        ai::Ask {
            prompt: typed,
            ..Default::default()
        },
    )
    .await
    .expect("typed");
    let write = ai::cell_writer();
    let _ = write(
        db.clone(),
        CO.into(),
        "Row: Boston Dynamics, Boston. Write one opening line.".into(),
    )
    .await;
    ai::set_test_base(None);
    let bodies = seen.lock().unwrap().clone();
    assert_eq!(bodies.len(), 2, "{bodies:?}");
    assert!(bodies[0].contains(typed), "{}", bodies[0]);
    assert!(
        bodies[1].contains("Row: Boston Dynamics, Boston."),
        "{}",
        bodies[1]
    );
}

const ATLAS: &str = "We're launching Atlas in Boston on March 14";

async fn say(db: &PgPool, chat: &str, who: &str, text: &str) {
    store::ensure(db, CO, chat, Some(ME), "chief")
        .await
        .expect("chat");
    store::append(db, CO, chat, who, text, None, None, None)
        .await
        .expect("append");
}

///: forgetting the launch takes the launch out of what the AI reads, and leaves every other line about
/// Boston, Atlas or March 14.
#[tokio::test]
async fn forgetting_a_launch_leaves_every_other_boston_line() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    say(
        &db,
        "c-1",
        "user",
        "We're launching Atlas in Boston on March 14.",
    )
    .await;
    say(
        &db,
        "c-1",
        "assistant",
        "Noted. Atlas launches in Boston on Mar 14.",
    )
    .await;
    say(
        &db,
        "c-1",
        "user",
        "Boston is our best city: 40 legal teams there.",
    )
    .await;
    say(&db, "c-1", "user", "The partner dinner is on March 14.").await;
    say(&db, "c-1", "user", "Atlas Copco renewed.").await;
    let src = memory::Source {
        user: ME,
        agent: "chief",
        chat: None,
    };
    let id = memory::save_note(&db, CO, ATLAS, "fact", None, false, None, &src)
        .await
        .expect("note")
        .expect("id");
    memory::save_note(
        &db,
        CO,
        "Boston prospects like short emails",
        "fact",
        None,
        false,
        None,
        &src,
    )
    .await
    .expect("kept note");
    sqlx::query("update chat set summary = 'Atlas launches in Boston on March 14. Boston has 40 legal teams.'")
        .execute(&db)
        .await
        .expect("summary");
    memory::forget_note(&db, CO, ME, &id).await.expect("forget");
    let sum: String = sqlx::query_scalar("select summary from chat where id = 'c-1'")
        .fetch_one(&db)
        .await
        .expect("summary");
    assert_eq!(sum, "Boston has 40 legal teams.");
    let seed = memory::session_seed(&db, CO, "c-1").await.expect("seed");
    let bg = memory::background(&db, CO, ME, "chief", "c-new")
        .await
        .expect("background");
    let recalled = memory::recall_items(&db, CO, ME, "c-new", "What do we know about Boston?")
        .await
        .expect("recall");
    let recalled = memory::recall_block(&recalled, "What do we know about Boston?");
    let found = serde_json::to_string(
        &store::search(&db, CO, ME, None, "Boston Atlas March", 10)
            .await
            .expect("search"),
    )
    .expect("json");
    for (what, t) in [
        ("the chat", &seed),
        ("recall", &recalled),
        ("search", &found),
    ] {
        assert!(!t.contains("aunch"), "{what} brought it back: {t}");
        assert!(
            t.contains("40 legal teams"),
            "{what} lost a Boston line: {t}"
        );
    }
    assert!(seed.contains("partner dinner is on March 14"), "{seed}");
    assert!(seed.contains("Atlas Copco renewed"), "{seed}");
    assert!(bg.contains("Boston prospects like short emails"), "{bg}");
}

///: a forgotten salary or deal doesn't come back to the AI in the same words or others, nor do the older
/// versions of the note.
#[tokio::test]
async fn a_forgotten_salary_or_deal_never_comes_back_reworded() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    for (who, t) in [
        (
            "user",
            "My salary is $150,000. Our fiscal year starts in April.",
        ),
        ("user", "Correction: my salary is $180,000."),
        ("assistant", "Got it, you earn $180k a year."),
        (
            "user",
            "Brightloom is in acquisition talks with Tallyspring.",
        ),
        (
            "assistant",
            "Understood: you're quietly talking about buying Tallyspring.",
        ),
        ("user", "Set the webinar for Jan 14."),
    ] {
        say(&db, "c-1", who, t).await;
    }
    let src = memory::Source {
        user: ME,
        agent: "chief",
        chat: None,
    };
    let old = memory::save_note(
        &db,
        CO,
        "My salary is $150,000",
        "fact",
        None,
        true,
        None,
        &src,
    )
    .await
    .expect("note")
    .expect("id");
    let new = memory::save_note(
        &db,
        CO,
        "My salary is $180,000",
        "fact",
        None,
        true,
        Some(&old),
        &src,
    )
    .await
    .expect("note")
    .expect("id");
    let deal = memory::save_note(
        &db,
        CO,
        "Brightloom is in acquisition talks with Tallyspring",
        "fact",
        None,
        true,
        None,
        &src,
    )
    .await
    .expect("note")
    .expect("id");
    memory::forget_note(&db, CO, ME, &new)
        .await
        .expect("forget");
    memory::forget_note(&db, CO, ME, &deal)
        .await
        .expect("forget");
    let bg = memory::background(&db, CO, ME, "chief", "c-new")
        .await
        .expect("background");
    let list = chat_index::block(&db, CO, ME, "c-new").await;
    let seed = memory::session_seed(&db, CO, "c-1").await.expect("seed");
    let found = store::search(&db, CO, ME, None, "salary earn Tallyspring acquisition", 10)
        .await
        .expect("search");
    let found = serde_json::to_string(&found).expect("json");
    for t in [&bg, &list, &seed, &found] {
        for w in ["180", "150", "Tallyspring"] {
            assert!(!t.contains(w), "{w} came back: {t}");
        }
    }
    assert!(seed.contains("fiscal year"), "{seed}");
    assert!(seed.contains("Jan 14"), "{seed}");
    // Asked to keep it again: it's back.
    memory::add(&db, CO, ME, "My salary is $180,000", None)
        .await
        .expect("again");
    let seed = memory::session_seed(&db, CO, "c-1").await.expect("seed");
    assert!(seed.contains("$180,000"), "{seed}");
}

///: only actual secrets are refused.
#[tokio::test]
async fn notes_about_passwords_and_cards_are_saved() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    for t in [
        "We sell password managers",
        "Buyers hate credit card forms",
        "Q1-2027-pipeline-review",
    ] {
        memory::add(&db, CO, ME, t, None).await.expect(t);
    }
    for t in [
        "The password is hunter2",
        concat!("The key is sk", "-ant-api03-abcdefghijklmnop"),
        "Card 4242 4242 4242 4242",
    ] {
        assert!(memory::add(&db, CO, ME, t, None).await.is_err(), "{t}");
    }
    assert_eq!(
        memory::notes(&db, CO, ME, "chief")
            .await
            .expect("notes")
            .len(),
        3
    );
}

///: in a team chat, remember, forget and "which one" use the team's notes only. The AI that matches never
/// sees a personal note, none is changed or named, and the answer is the same whether or not one fits.
#[tokio::test]
async fn team_chat_memory_never_touches_or_names_a_personal_note() {
    let Some((_pg, db)) = setup().await else {
        return;
    };
    let src = memory::Source {
        user: ME,
        agent: "chief",
        chat: None,
    };
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    // An AI that always picks the first note it is shown.
    let rec = seen.clone();
    let picker: Box<memory::Ai> = Box::new(move |_, _, _, prompt: String| -> memory::AiFut {
        rec.lock().unwrap().push(prompt.clone());
        let id = prompt
            .lines()
            .nth(1)
            .and_then(|l| l.split(':').next())
            .unwrap_or("")
            .to_owned();
        Box::pin(async move { Ok(json!({ "id": id }).to_string()) })
    });
    let team = |cmd: memory::Cmd| {
        let (db, src, picker) = (&db, &src, &picker);
        async move {
            memory::handle_for(db, CO, &cmd, src, true, Some(&**picker))
                .await
                .expect("command")
        }
    };
    let remember = |t: &str| memory::Cmd::Remember(t.to_owned());
    let forget = |t: &str| memory::Cmd::Forget(t.to_owned());

    // What a team chat says when the person has no note of their own.
    let none_forget = team(forget("my Boston salary note")).await.0;
    let none_remember = team(remember("the Boston salary budget is $90,000 now")).await;
    memory::forget_note(&db, CO, ME, &none_remember.1.expect("kept"))
        .await
        .expect("clean up");
    sqlx::query("delete from memory_notes")
        .execute(&db)
        .await
        .expect("empty");

    let mine = memory::save_note(
        &db,
        CO,
        "The Boston salary budget is $180,000 and Dana is leaving",
        "fact",
        None,
        true,
        None,
        &src,
    )
    .await
    .expect("note")
    .expect("id");
    seen.lock().unwrap().clear();
    assert_eq!(team(forget("my Boston salary note")).await.0, none_forget);
    assert_eq!(none_forget, memory::TEAM_NOTES_ONLY);
    let (said, id) = team(remember("the Boston salary budget is $90,000 now")).await;
    assert_eq!(said, none_remember.0);
    // The same words as the personal note: a new team note, not the personal one freshened.
    let (said, same) = team(remember("The Boston salary budget is $180,000")).await;
    assert!(!said.contains("Dana"), "{said}");
    for i in [&id, &same] {
        assert_ne!(i.as_deref(), Some(mine.as_str()));
        let personal: bool =
            sqlx::query_scalar("select user_id is not null from memory_notes where id::text = $1")
                .bind(i.as_deref().expect("kept"))
                .fetch_one(&db)
                .await
                .expect("row");
        assert!(!personal, "a note from a team chat is the team's");
    }
    // Two team notes as close: the choice names only them.
    team(remember("Offsite in Boston on Monday")).await;
    memory::save_note(
        &db,
        CO,
        "Offsite in Boston is where I quit",
        "fact",
        None,
        true,
        None,
        &src,
    )
    .await
    .expect("note");
    team(remember("Offsite in Boston needs a venue")).await;
    let (said, _) = team(forget("the offsite")).await;
    assert!(
        said.contains("Forgotten:") || said.contains("Also close"),
        "{said}"
    );
    assert!(!said.contains("quit"), "{said}");
    let (said, _) = team(memory::Cmd::List).await;
    assert!(!said.contains("Dana") && !said.contains("quit"), "{said}");
    // One word in common isn't enough to drop a team note in a team chat.
    let (said, _) = memory::handle_for(
        &db,
        CO,
        &forget("Dana leaving salary review Friday"),
        &src,
        true,
        None,
    )
    .await
    .expect("forget");
    assert_eq!(said, memory::TEAM_NOTES_ONLY);
    let prompts = seen.lock().unwrap().join("\n");
    assert!(
        !prompts.contains("Dana") && !prompts.contains("quit"),
        "{prompts}"
    );
    // Both personal notes are as they were, and the person's own chat still finds them.
    let left: i64 = sqlx::query_scalar("select count(*) from memory_notes where user_id is not null and forgotten_at is null and replaced_at is null")
        .fetch_one(&db)
        .await
        .expect("count");
    assert_eq!(left, 2);
    let (said, _) = memory::handle_kept(&db, CO, &forget("Dana leaving"), &src, None)
        .await
        .expect("own chat");
    assert!(
        said.contains("Forgotten:") && said.contains("Dana"),
        "{said}"
    );
}
