//! A question about the numbers is answered from what is saved, at once; old tools are read again behind the answer; and
//! the chat gets one line when their numbers changed. A stand-in for Google Ads with its own speed, numbers and
//! failures; the queue's jobs are run here as the worker runs them.
use super::{W, post, view, world};
use crate::api::actions::chat_tools::script;
use crate::api::actions::{data, follow_up};
use chrono::{Duration, Utc};
use gtm_areas::wh::store;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

const SPEND: &str = r#"{"use": "ask_data", "args": {"sql": "select sum(spend)::int as spend from wh_mart.fct_ad_daily"}}"#;

struct Google {
    spend: i64,
    slow: std::time::Duration,
    down: bool,
    asked: usize,
}
struct G {
    w: W,
    google: Arc<Mutex<Google>>,
    _server: MockServer,
}

/// A company with Google Ads connected, last read two hours ago with $50 saved, or (`saved` false) never read.
async fn desk(name: &str, saved: bool) -> Option<G> {
    let mut w = world(name).await?;
    let google = Arc::new(Mutex::new(Google {
        spend: 50,
        slow: std::time::Duration::ZERO,
        down: false,
        asked: 0,
    }));
    let yesterday = (Utc::now() - Duration::days(1))
        .format("%Y-%m-%d")
        .to_string();
    let server = MockServer::start().await;
    let (g, day) = (google.clone(), yesterday.clone());
    Mock::given(any())
        .respond_with(move |r: &Request| {
            let mut g = g.lock().expect("google");
            g.asked += 1;
            if g.down {
                return ResponseTemplate::new(400)
                    .set_body_json(json!({ "error": { "message": "The account is closed" } }));
            }
            let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
            let rows = if b["query"].as_str().is_some_and(|q| q.contains("metrics.conversions_value")) {
                json!([{ "segments": { "date": day }, "campaign": { "id": "1" }, "metrics": { "costMicros": g.spend * 1_000_000, "impressions": 10, "clicks": 1 } }])
            } else {
                json!([])
            };
            ResponseTemplate::new(200)
                .set_body_json(json!([{ "results": rows }]))
                .set_delay(g.slow)
        })
        .mount(&server)
        .await;
    w.api.gads.conn.api = server.uri();
    w.api.gads.conn.key = gtm_auth::sealed::Keys::fixed(gtm_auth::sealed::Purpose::Abm, [7u8; 32]);
    let mut iv = [0u8; 12];
    iv[0] = 1;
    let token = json!({ "access": "t", "refresh": "r", "expires": (Utc::now() + Duration::hours(2)).timestamp_millis(), "email": "a@b.co" });
    let sealed =
        gtm_auth::compat::seal(&[7u8; 32], &iv, token.to_string().as_bytes()).expect("seal");
    sqlx::query("insert into client_secrets (workspace_id, name, value) values ($1::uuid, 'google_ads_oauth', $2)")
        .bind(&w.co).bind(sealed).execute(&w.db).await.expect("token");
    sqlx::query("insert into connections (company_id, tool_key, provider, status, prefs) values ($1::uuid, 'google-ads', 'native', 'active', $2)")
        .bind(&w.co).bind(json!({ "accounts": [{ "id": "123", "name": "Main", "via": "", "manager": false, "currency": "USD", "test": false }] }))
        .execute(&w.db).await.expect("conn");
    let cursor = json!({ "key": "123", "done_until": yesterday, "terms_until": yesterday, "names_at": Utc::now().to_rfc3339(), "currency": "USD" });
    sqlx::query("insert into wh.sources (company_id, source, status, cursor, history_from, last_sync_at) values ($1::uuid, 'google_ads', $2, $3, current_date - 30, case when $4 then now() - interval '2 hours' end)")
        .bind(&w.co).bind(if saved { "ok" } else { "new" }).bind(if saved { cursor } else { json!({}) }).bind(saved)
        .execute(&w.db).await.expect("source");
    if saved {
        put(&w, &w.co, &yesterday, 50.).await;
    }
    Some(G {
        w,
        google,
        _server: server,
    })
}
async fn put(w: &W, co: &str, day: &str, spend: f64) {
    let d = store::dims(&[("account", "123"), ("campaign", "1")]);
    store::put_metrics(
        &w.db,
        co,
        "google_ads",
        &[store::Metric::new(day, "spend", &d, spend)],
    )
    .await
    .expect("saved");
}

impl G {
    /// A question answered with these replies: its job and how long it took.
    async fn asked(
        &self,
        text: &str,
        chat: &str,
        replies: &[&str],
    ) -> (String, std::time::Duration) {
        script::set(&self.w.co, replies);
        let id = self.w.ask("chief", text, chat).await;
        let t = Instant::now();
        let p = self.w.run(&id).await;
        assert!(p["text"].is_string(), "{p}");
        (id, t.elapsed())
    }
    /// What the last tool gave the AI.
    fn gave(&self) -> String {
        script::seen(&self.w.co).last().expect("asked").1.clone()
    }
    /// The queue's work that is due, as the worker does it: the tools' reads, then the look at what came of them.
    async fn work(&self) {
        for _ in 0..10 {
            let due: Vec<(String, Value)> = sqlx::query_as(
                "delete from pipeline.job_queue where task in ('wh_sync', 'data_again') and run_at < now() + interval '40 seconds' returning task, payload",
            )
            .fetch_all(&self.w.db)
            .await
            .expect("due");
            if due.is_empty() {
                return;
            }
            for (_, p) in due.iter().filter(|d| d.0 == "wh_sync") {
                data::wh_of(&self.w.api)
                    .run_sync(
                        p["companyId"].as_str().expect("co"),
                        p["source"].as_str().expect("source"),
                    )
                    .await
                    .expect("read");
            }
            for (_, p) in due.iter().filter(|d| d.0 == "data_again") {
                follow_up::run(&self.w.api, p).await.expect("looked");
            }
        }
    }
    /// The chat as the screen reads it: what the agent said.
    async fn said(&self, chat: &str) -> Vec<String> {
        let v = view(
            &self.w.app,
            "chief.chat",
            &format!("?chatId={chat}"),
            &self.w.ca,
        )
        .await;
        v["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .filter(|r| r["role"] == "assistant")
            .map(|r| r["text"].as_str().unwrap_or("").to_owned())
            .collect()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn saved_numbers_answer_without_waiting() {
    let Some(g) = desk("quickco", true).await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    g.google.lock().expect("g").slow = std::time::Duration::from_secs(8);
    let (_, took) = g
        .asked(
            "What did we spend?",
            "c-quick",
            &[SPEND, r#"{"answer": "You spent $50."}"#],
        )
        .await;
    assert!(took.as_secs() < 5, "waited for the tool: {took:?}");
    let gave = g.gave();
    assert!(gave.contains(r#""spend":50"#), "{gave}");
    assert!(
        gave.contains(r#""updating":true"#) && gave.contains(r#""lastUpdated":""#),
        "{gave}"
    );
    // The time is the company's own, not UTC's.
    let ny = gtm_areas::wh::fresh::local(Utc::now() - Duration::hours(2), "America/New_York")
        .expect("time");
    assert!(gave.contains(&ny[..ny.len() - 6]), "{ny}: {gave}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tool_with_nothing_saved_is_waited_for() {
    let Some(g) = desk("newco", false).await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    g.google.lock().expect("g").slow = std::time::Duration::from_secs(1);
    let (_, took) = g
        .asked(
            "What did we spend?",
            "c-new",
            &[SPEND, r#"{"answer": "You spent $50."}"#],
        )
        .await;
    assert!(took.as_secs() >= 1, "didn't wait: {took:?}");
    let gave = g.gave();
    assert!(gave.contains(r#""spend":50"#), "{gave}");
    assert!(!gave.contains(r#""updating""#), "{gave}");
    g.google.lock().expect("g").spend = 70;
    g.work().await;
    assert_eq!(
        g.said("c-new").await,
        ["You spent $50."],
        "nothing ran behind"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn one_line_when_the_numbers_changed() {
    let Some(g) = desk("changeco", true).await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    g.google.lock().expect("g").spend = 1240;
    // Two queries of one answer, both changed: still one line, about the number the answer gave.
    let days = r#"{"use": "ask_data", "args": {"sql": "select date_day, sum(impressions)::int as impressions from wh_mart.fct_ad_daily group by 1"}}"#;
    let (job, _) = g
        .asked(
            "What did we spend?",
            "c-change",
            &[SPEND, days, r#"{"answer": "You spent $50."}"#],
        )
        .await;
    // While the answer is still being written nothing is said.
    let state = async |s: &str| {
        sqlx::query("update jobs set state = $2 where id::text = $1")
            .bind(&job)
            .bind(s)
            .execute(&g.w.db)
            .await
            .expect("state");
    };
    state("running").await;
    let look = json!({ "companyId": g.w.co, "job": job });
    follow_up::run(&g.w.api, &look).await.expect("looked");
    let lines = async || g.w.chat_lines("c-change").await;
    assert!(lines().await.is_empty());
    state("done").await;
    // Nobody has the chat open: the queue does it.
    g.work().await;
    let said = lines().await;
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("New numbers: spend 1,240 (was 50). Google Ads, updated ")
            && said[0].ends_with("M."),
        "{said:?}"
    );
    let shown = g.said("c-change").await;
    assert_eq!(shown.len(), 2, "{shown:?}");
    assert_eq!((shown[0].as_str(), &shown[1]), ("You spent $50.", &said[0]));
    // Looked at again (a second worker, a retry): not said twice.
    follow_up::run(&g.w.api, &look).await.expect("looked");
    g.work().await;
    assert_eq!(lines().await.len(), 1);
    // The next answer knows what the person was told.
    let (next, _) = g
        .asked(
            "Why did it go up?",
            "c-change",
            &[r#"{"answer": "More clicks."}"#],
        )
        .await;
    let since =
        crate::api::actions::chat_tools::since_last(&g.w.db, &g.w.co, "c-change", &next).await;
    assert!(since.contains("spend 1,240 (was 50)"), "{since}");
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_said_when_nothing_changed() {
    let Some(g) = desk("sameco", true).await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let answer = r#"{"answer": "You spent $50."}"#;
    let (job, _) = g
        .asked("What did we spend?", "c-same", &[SPEND, answer])
        .await;
    g.work().await;
    assert!(g.google.lock().expect("g").asked > 0, "it was read again");
    assert_eq!(g.said("c-same").await, ["You spent $50."]);
    assert!(g.w.progress(&job).await.get("behind").is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_update_says_so_and_the_answer_still_comes() {
    let Some(g) = desk("downco", true).await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    g.google.lock().expect("g").down = true;
    let answer = r#"{"answer": "You spent $50."}"#;
    g.asked("What did we spend?", "c-down", &[SPEND, answer])
        .await;
    g.work().await;
    assert_eq!(g.said("c-down").await, ["You spent $50."]);
    // Asked again: still answered, and the tool says it couldn't be updated.
    g.asked("And now?", "c-down", &[SPEND, answer]).await;
    let gave = g.gave();
    assert!(
        gave.contains(r#""spend":50"#) && gave.contains("Couldn't be updated now"),
        "{gave}"
    );
    assert!(!gave.contains(r#""updating""#), "{gave}");
    // The same for one with nothing saved.
    let Some(g) = desk("downnewco", false).await else {
        return;
    };
    g.google.lock().expect("g").down = true;
    g.asked("What did we spend?", "c-down", &[SPEND, answer])
        .await;
    let gave = g.gave();
    assert!(gave.contains("Couldn't be updated now"), "{gave}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_line_goes_to_its_own_chat_and_company() {
    let Some(g) = desk("ownco", true).await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let w = &g.w;
    // Another company has a chat with the same id, and its own ad numbers.
    let other: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Other') returning id::text")
            .fetch_one(&w.db)
            .await
            .expect("other");
    gtm_areas::b::chat_store::ensure(&w.db, &other, "c-own", Some(&w.ann), "chief")
        .await
        .expect("chat");
    let day = (Utc::now() - Duration::days(1))
        .format("%Y-%m-%d")
        .to_string();
    put(w, &other, &day, 9999.).await;
    g.google.lock().expect("g").spend = 80;
    let (job, _) = g
        .asked(
            "What did we spend?",
            "c-own",
            &[SPEND, r#"{"answer": "You spent $50."}"#],
        )
        .await;
    // The person goes on in this chat and in another one.
    g.asked("Thanks, next topic", "c-own", &[r#"{"answer": "Sure."}"#])
        .await;
    g.asked("Something else", "c-other", &[r#"{"answer": "Sure."}"#])
        .await;
    // The other company's name on the job: nothing happens.
    follow_up::run(&w.api, &json!({ "companyId": other, "job": job }))
        .await
        .expect("looked");
    g.work().await;
    let all: Vec<(String, String, String)> = sqlx::query_as(
        "select company_id::text, chat_id, text from chat_message where text like 'New numbers%'",
    )
    .fetch_all(&w.db)
    .await
    .expect("lines");
    assert_eq!(all.len(), 1, "{all:?}");
    assert_eq!((&all[0].0, all[0].1.as_str()), (&w.co, "c-own"));
    assert!(
        all[0]
            .2
            .starts_with("New numbers for “What did we spend?”: spend 80 (was 50)."),
        "{all:?}"
    );

    // The chat is deleted before the update ends: nowhere to say it, and nothing breaks.
    sqlx::query("update wh.sources set last_sync_at = now() - interval '2 hours'")
        .execute(&w.db)
        .await
        .expect("old");
    sqlx::query("update wh.sync_runs set started_at = now() - interval '1 hour', finished_at = now() - interval '1 hour'")
        .execute(&w.db)
        .await
        .expect("old runs");
    g.google.lock().expect("g").spend = 90;
    g.asked(
        "What did we spend?",
        "c-gone",
        &[SPEND, r#"{"answer": "You spent $80."}"#],
    )
    .await;
    let (s, r) = post(
        &w.app,
        "chief.deleteChat",
        json!({ "chatId": "c-gone" }),
        &w.ca,
    )
    .await;
    assert_eq!(s, 200, "{r}");
    g.work().await;
    let n = w
        .count("select count(*) from chat_message where company_id = $1::uuid and text like 'New numbers%'")
        .await;
    assert_eq!(n, 1);
}

/// A team chat's answer is one message: the line goes under it. A scheduled task has nobody to tell afterwards, so it
/// waits for the tools and answers from the new numbers.
#[tokio::test(flavor = "multi_thread")]
async fn team_chats_and_scheduled_tasks() {
    let Some(g) = desk("teamco", true).await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let w = &g.w;
    g.google.lock().expect("g").spend = 80;
    sqlx::query("insert into team_chats (company_id, id, name, people, agents) values ($1::uuid, 'team', 'Team', array[$2], array['chief'])")
        .bind(&w.co)
        .bind(&w.ann)
        .execute(&w.db)
        .await
        .expect("team chat");
    for (id, text) in [("m1", ""), ("m2", "Something else")] {
        sqlx::query("insert into chat_messages (company_id, chat_id, id, author, text, thinking) values ($1::uuid, 'team', $2, 'chief', $3, $3 = '')")
            .bind(&w.co).bind(id).bind(text).execute(&w.db).await.expect("message");
    }
    let job = async |kind: &str, input: Value| {
        script::set(&w.co, &[SPEND, r#"{"answer": "You spent $50."}"#]);
        let id: String = sqlx::query_scalar("insert into jobs (company_id, kind, input, created_by) values ($1::uuid, $2, $3, $4::uuid) returning id::text")
            .bind(&w.co).bind(kind).bind(input).bind(&w.ann).fetch_one(&w.db).await.expect("job");
        w.run(&id).await
    };
    job(
        "chief.chatAnswer",
        json!({ "chatId": "team", "msgId": "m1", "agent": "chief", "ask": "What did we spend?", "userId": w.ann }),
    )
    .await;
    assert!(g.gave().contains(r#""updating":true"#), "{}", g.gave());
    g.work().await;
    let texts: Vec<String> = sqlx::query_scalar(
        "select text from chat_messages where company_id = $1::uuid order by id",
    )
    .bind(&w.co)
    .fetch_all(&w.db)
    .await
    .expect("texts");
    assert!(
        texts[0]
            .starts_with("You spent $50.\n\nNew numbers: spend 80 (was 50). Google Ads, updated "),
        "{texts:?}"
    );
    assert_eq!(texts[1], "Something else");

    sqlx::query("update wh.sources set last_sync_at = now() - interval '2 hours'")
        .execute(&w.db)
        .await
        .expect("old");
    sqlx::query("update wh.sync_runs set started_at = now() - interval '1 hour'")
        .execute(&w.db)
        .await
        .expect("old runs");
    g.google.lock().expect("g").spend = 95;
    job(
        "chief.ask",
        json!({ "chatId": "c-task", "agent": "chief", "ask": "Report the spend", "userId": w.ann, "clientKey": "schedule:s1:1" }),
    )
    .await;
    let gave = g.gave();
    assert!(
        gave.contains(r#""spend":95"#) && gave.contains(r#""upToDate":true"#),
        "{gave}"
    );
}

/// The tables that hold something are in the prompt from the start: only this company's, never the empty ones.
#[tokio::test(flavor = "multi_thread")]
async fn the_prompt_lists_the_tables() {
    let Some(g) = desk("listco", true).await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let w = &g.w;
    g.asked("Hello", "c-list", &[r#"{"answer": "Hi."}"#]).await;
    let system = script::seen(&w.co).last().expect("asked").0.clone();
    let day = (Utc::now() - Duration::days(1))
        .format("%Y-%m-%d")
        .to_string();
    assert!(
        system.contains(&format!(
            "- wh_mart.fct_ad_daily ({day} to {day}): one ad campaign on one day"
        )),
        "{system}"
    );
    assert!(
        system.contains("spend") && !system.contains("- wh_mart.fct_booking"),
        "{system}"
    );
    // The same words go to the Mac app's prompt.
    let list = crate::api::actions::data_list::block(&w.db, &w.co).await;
    assert!(system.contains(&list));
    let at = crate::api::actions::chat_tools::At {
        api: &w.api,
        company: &w.co,
        user: &w.ann,
        agent: "chief",
        agent_name: "Chief",
        ask: "",
        said: "",
        background: &list,
        write_in: "",
        ask_job: None,
        team: false,
    };
    assert!(crate::api::actions::chat_tools::cli_system(&at).contains(&list));
    // Kept: not counted again for the next chat.
    sqlx::query("delete from wh.metrics_daily")
        .execute(&w.db)
        .await
        .expect("gone");
    assert_eq!(
        crate::api::actions::data_list::block(&w.db, &w.co).await,
        list
    );
    // A tool updated since: counted again. Another company has nothing of it.
    sqlx::query("update wh.sources set last_sync_at = now()")
        .execute(&w.db)
        .await
        .expect("read");
    let now = crate::api::actions::data_list::block(&w.db, &w.co).await;
    assert!(!now.contains("- wh_mart.fct_ad_daily"), "{now}");
    let other: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Other') returning id::text")
            .fetch_one(&w.db)
            .await
            .expect("other");
    let theirs = crate::api::actions::data_list::block(&w.db, &other).await;
    assert!(!theirs.contains("fct_ad_daily ("), "{theirs}");
    eprintln!("list: {} characters", list.chars().count());
}

/// Booked calls too: counted from what is saved, the calendar read again behind the answer.
#[tokio::test(flavor = "multi_thread")]
async fn booked_calls_are_updated_behind_too() {
    let Some(mut g) = desk("callco", true).await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let calendar = MockServer::start().await;
    let at = (Utc::now() - Duration::days(3)).to_rfc3339();
    let data: Vec<Value> = ["a", "b", "c"]
        .iter()
        .map(|id| json!({ "uid": id, "status": "accepted", "createdAt": at, "start": at, "eventType": { "slug": "demo" } }))
        .collect();
    let body = json!({ "successful": true, "status": 200, "data": { "status": "success", "data": data, "pagination": {} } });
    Mock::given(any())
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(body)
                .set_delay(std::time::Duration::from_secs(6)),
        )
        .mount(&calendar)
        .await;
    g.w.api.search.composio_base = calendar.uri();
    let w = &g.w;
    gtm_connections::keys::secrets::put(&w.db, &w.co, "key:composio", Some("ak_stand_in_123"))
        .await
        .expect("key");
    for q in [
        "insert into connections (company_id, tool_key, provider, account_id, status) values ($1::uuid, 'cal-com', 'composio', 'ca_1', 'active')",
        "insert into calendar_reads (company_id, source, last_at, covers_from) values ($1::uuid, 'cal-com', now() - interval '3 hours', now() - interval '90 days')",
        "insert into calendar_bookings (company_id, source, external_id, event, booked_at, cancelled) values ($1::uuid, 'cal-com', 'a', 'demo', now() - interval '3 days', false)",
    ] {
        sqlx::query(q).bind(&w.co).execute(&w.db).await.expect(q);
    }
    let calls = r#"{"use": "ask_data", "args": {"sql": "select count(*)::int as calls from wh_mart.fct_booking"}}"#;
    let (_, took) = g
        .asked(
            "How many calls were booked?",
            "c-calls",
            &[calls, r#"{"answer": "1 call."}"#],
        )
        .await;
    assert!(took.as_secs() < 4, "waited for the calendar: {took:?}");
    let gave = g.gave();
    assert!(
        gave.contains(r#""calls":1"#) && gave.contains(r#""updating":true"#),
        "{gave}"
    );
    g.work().await;
    let said = g.said("c-calls").await;
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(
        said[1].starts_with("New numbers: calls 3 (was 1). Cal.com, updated "),
        "{said:?}"
    );
}
