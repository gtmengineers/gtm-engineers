//! The Chief runs a goal on real Postgres, with the company AI scripted: a question with choices, ONE plan
//! card with prices from the catalogue, an edit that updates the card, Approve that starts it once (never a stale card,
//! never a viewer), a real schedule in Work › Schedules, each step handed to its agent's own chat once, progress on the
//! card and in the Chief's chat with links to what it made, a step that waits for a yes, the monthly limit pausing the
//! plan, the check-back, and the chat tools done once over MCP.
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use gtm_auth::member::Auth;
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;

use crate::api::actions::chat_tools::script;

// Coming back days later, with this file's world.
#[path = "tests_waiting.rs"]
mod waiting;
// Articles asked for in chat, with this file's world.
#[path = "tests_articles.rs"]
mod articles;
// Approve cards answered between a backup and its restore, with this file's world.
#[path = "tests_restored.rs"]
mod restored;
// Answered from saved numbers, updated behind, with this file's world.
#[path = "tests_answer_first.rs"]
mod answer_first;

async fn post(app: &Router, name: &str, b: Value, cookie: &str) -> (StatusCode, Value) {
    let r = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/a/{name}"))
                .header("host", "app.test")
                .header("origin", "http://app.test")
                .header("content-type", "application/json")
                .header(header::COOKIE, cookie)
                .body(Body::from(b.to_string()))
                .expect("req"),
        )
        .await
        .expect("res");
    let st = r.status();
    let bytes = axum::body::to_bytes(r.into_body(), 1 << 20)
        .await
        .expect("body");
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

async fn view(app: &Router, id: &str, q: &str, cookie: &str) -> Value {
    let r = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/v/{id}{q}"))
                .header("host", "app.test")
                .header(header::COOKIE, cookie)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    let bytes = axum::body::to_bytes(r.into_body(), 1 << 22)
        .await
        .expect("body");
    serde_json::from_slice(&bytes).unwrap_or(Value::Null)
}

struct W {
    _pg: gtm_db::testing::TempPg,
    db: gtm_db::PgPool,
    api: crate::api::Api,
    app: Router,
    co: String,
    ann: String,
    ca: String,
    cv: String,
}

async fn world(name: &str) -> Option<W> {
    let pg = gtm_db::testing::TempPg::start().await?;
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ($1) returning id::text")
            .bind(name)
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, &format!("ann@{name}.example"), "Ann Owner")
        .await
        .expect("ann");
    let vic = gtm_auth::own::user_by_email(&db, &format!("vic@{name}.example"), "Vic Viewer")
        .await
        .expect("vic");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $3::uuid, 'owner'), ($2::uuid, 'company', $3::uuid, 'viewer')")
        .bind(&ann.id).bind(&vic.id).bind(&co).execute(&db).await.expect("roles");
    let sid = |u: String| {
        let db = db.clone();
        async move {
            format!(
                "gtm_sid={}",
                gtm_auth::own::start_session(&db, &u).await.expect("sid")
            )
        }
    };
    let ca = sid(ann.id.clone()).await;
    let cv = sid(vic.id.clone()).await;
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    // One connection for the server: it has two, and an open tab's live channel holds one. An action that asks for a
    // second while its transaction is open hangs there, so it hangs here. (Background work keeps the bigger pool.)
    let mut web = api.clone();
    web.db = gtm_db::connect(&pg.url, 1).await.expect("connect");
    let app = crate::api::routes(web, true);
    Some(W {
        _pg: pg,
        db,
        api,
        app,
        co,
        ann: ann.id,
        ca,
        cv,
    })
}

impl W {
    async fn ask(&self, agent: &str, text: &str, chat: &str) -> String {
        let (s, r) = post(
            &self.app,
            "chief.ask",
            json!({ "agent": agent, "ask": text, "chatId": chat }),
            &self.ca,
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{r}");
        r["id"].as_str().expect("id").to_owned()
    }
    async fn run(&self, id: &str) -> Value {
        crate::api::actions::runner::run_job(&self.api, id)
            .await
            .expect("run");
        self.progress(id).await
    }
    async fn progress(&self, id: &str) -> Value {
        sqlx::query_scalar::<_, Value>("select progress from jobs where id = $1::uuid")
            .bind(id)
            .fetch_one(&self.db)
            .await
            .expect("progress")
    }
    /// Queued jobs of a kind, oldest first: (id, input, client_key).
    async fn queued(&self, kind: &str) -> Vec<(String, Value, Option<String>)> {
        sqlx::query_as("select id::text, input, client_key from jobs where company_id = $1::uuid and kind = $2 and state = 'queued' order by created_at")
            .bind(&self.co)
            .bind(kind)
            .fetch_all(&self.db)
            .await
            .expect("jobs")
    }
    async fn count(&self, sql: &str) -> i64 {
        sqlx::query_scalar(sql)
            .bind(&self.co)
            .fetch_one(&self.db)
            .await
            .expect(sql)
    }
    async fn forget_checks(&self) {
        sqlx::query(
            "delete from chat_message where company_id = $1::uuid and text like 'Checking in%'",
        )
        .bind(&self.co)
        .execute(&self.db)
        .await
        .expect("forgot");
    }
    async fn chat_lines(&self, chat: &str) -> Vec<String> {
        sqlx::query_scalar("select text from chat_message where company_id = $1::uuid and chat_id = $2 and role = 'assistant' and job_id is null order by seq")
            .bind(&self.co)
            .bind(chat)
            .fetch_all(&self.db)
            .await
            .expect("lines")
    }
}

const PLAN: &str = r#"{"use": "plan_goal", "args": {"goal": "A weekly cartoon series for LinkedIn about GTM pain", "title": "Weekly GTM cartoon",
  "steps": [
    {"agent": "chief", "what": "Write the cast and the running joke", "once": true},
    {"agent": "creatives", "what": "Draw this week's 4-panel cartoon", "play": "creatives.ads", "count": 4, "costUsd": 50},
    {"agent": "linkedin", "what": "Write the caption and save the post for the company page"},
    {"agent": "newsletter", "what": "Add the cartoon to the next issue"}],
  "repeat": {"frequency": "weekly", "weekday": 1, "time": "09:00"}}}"#;

#[tokio::test]
async fn chief_runs_a_goal_end_to_end() {
    let Some(w) = world("goalco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let chat = "c-goal-chief";

    // 1. A question first, with tap-to-answer choices.
    script::set(
        &w.co,
        &[
            r#"{"use": "ask_choices", "args": {"questions": [{"question": "Company page or your own profile?", "choices": ["Company page", "My profile"]}, {"question": "What could you spend a month?"}]}}"#,
            r#"{"answer": "Company page or your own profile?"}"#,
        ],
    );
    let q = w
        .ask(
            "chief",
            "I want a weekly cartoon series for LinkedIn about GTM pain",
            chat,
        )
        .await;
    let p = w.run(&q).await;
    assert_eq!(
        p["question"]["choices"],
        json!(["Company page", "My profile"]),
        "{p}"
    );
    assert_eq!(
        p["question"]["all"][1]["q"], "What could you spend a month?",
        "every question it has is on the card: {p}"
    );
    let seen = script::seen(&w.co);
    let system = &seen.last().expect("asked").0;
    assert!(
        system.contains("never say you can't"),
        "the Chief is told it can do the work"
    );
    assert!(
        system.contains("plan_goal")
            && system.contains("create_schedule")
            && system.contains("hand_to_agent")
    );
    assert!(
        system.contains("creatives.ads ($0.01 a picture)"),
        "priced plays are in the prompt"
    );

    // 2. ONE plan card, prices from the catalogue (never the AI's 50).
    script::set(
        &w.co,
        &[
            PLAN,
            r#"{"answer": "Here's the plan: a cartoon every Monday."}"#,
        ],
    );
    let a1 = w.ask("chief", "Company page", chat).await;
    let p = w.run(&a1).await;
    let plan = p["plan"]["id"]
        .as_str()
        .expect("plan on the answer")
        .to_owned();
    assert_eq!(p["plan"]["version"], 1);
    let asks = view(&w.app, "chief.asks", &format!("?chatId={chat}"), &w.ca).await;
    let card = asks["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .find(|r| r["id"] == json!(a1))
        .expect("ask")["plan"]
        .clone();
    assert_eq!(card["steps"].as_array().map(Vec::len), Some(4), "{card}");
    assert_eq!(card["steps"][1]["costUsd"], json!(0.04), "{card}");
    assert_eq!(card["steps"][1]["agentName"], "Creatives");
    assert_eq!(card["steps"][0]["repeats"], false);
    assert_eq!(card["when"], "Mondays 09:00");
    assert_eq!(
        card["limitUsd"],
        json!(1.0),
        "the first month's estimate, rounded up: {card}"
    );
    assert_eq!(card["state"], "draft");
    assert_eq!(
        w.count("select count(*) from goal_plans where company_id = $1::uuid")
            .await,
        1
    );

    // 3. An edit in chat updates the card: Tuesdays, and step 4 dropped.
    script::set(
        &w.co,
        &[
            &format!(
                r#"{{"use": "update_plan", "args": {{"plan": "{plan}", "repeat": {{"frequency": "weekly", "weekday": 2, "time": "09:00"}},
          "steps": [{{"agent": "chief", "what": "Write the cast and the running joke", "once": true}},
                    {{"agent": "creatives", "what": "Draw this week's 4-panel cartoon", "play": "creatives.ads", "count": 4}},
                    {{"agent": "linkedin", "what": "Write the caption and save the post for the company page"}}]}}}}"#
            ),
            r#"{"answer": "Done: Tuesdays, and no newsletter step."}"#,
        ],
    );
    let a2 = w
        .ask(
            "chief",
            "make it Tuesdays and drop the newsletter step",
            chat,
        )
        .await;
    let p = w.run(&a2).await;
    assert_eq!(p["plan"]["version"], 2, "{p}");
    let asks = view(&w.app, "chief.asks", &format!("?chatId={chat}"), &w.ca).await;
    let rows = asks["rows"].as_array().expect("rows");
    let old = rows.iter().find(|r| r["id"] == json!(a1)).expect("a1")["plan"].clone();
    let new = rows.iter().find(|r| r["id"] == json!(a2)).expect("a2")["plan"].clone();
    assert_eq!(old["shownVersion"], 1);
    assert_eq!(old["version"], 2, "the older card knows it changed");
    assert_eq!(new["steps"].as_array().map(Vec::len), Some(3));
    assert_eq!(new["when"], "Tuesdays 09:00");
    // The saved chat has the card too (a reload).
    let saved = view(&w.app, "chief.chat", &format!("?chatId={chat}"), &w.ca).await;
    assert!(
        saved["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .any(|r| r["plan"]["id"] == json!(plan)),
        "{saved}"
    );

    // And a budget's stop, so its ways on stay under the answer.
    sqlx::query(
        "update jobs set progress = progress || '{\"budgetStop\": true}' where id::text = $1",
    )
    .bind(&a2)
    .execute(&w.db)
    .await
    .expect("stop");
    let saved = view(&w.app, "chief.chat", &format!("?chatId={chat}"), &w.ca).await;
    let stopped: Vec<&Value> = saved["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .filter(|r| r["budgetStop"] == json!(true))
        .collect();
    assert_eq!(stopped.len(), 1, "{saved}");
    assert_eq!(stopped[0]["job"], json!(a2));

    // 4. Approve: never a viewer, never the stale card; once only.
    assert!(
        w.queued("plan.advance").await.is_empty(),
        "nothing starts before the yes"
    );
    let (s, _) = post(
        &w.app,
        "chief.startPlan",
        json!({ "id": plan, "version": 2 }),
        &w.cv,
    )
    .await;
    assert_ne!(s, StatusCode::OK, "a viewer can't start it");
    let (s, r) = post(
        &w.app,
        "chief.startPlan",
        json!({ "id": plan, "version": 1 }),
        &w.ca,
    )
    .await;
    assert_eq!(
        s,
        StatusCode::BAD_REQUEST,
        "the older card starts nothing: {r}"
    );
    assert!(r.to_string().contains("changed"), "{r}");
    let (s, r) = post(
        &w.app,
        "chief.startPlan",
        json!({ "id": plan, "version": 2 }),
        &w.ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let (s, r) = post(
        &w.app,
        "chief.startPlan",
        json!({ "id": plan, "version": 2 }),
        &w.ca,
    )
    .await;
    assert_eq!(
        (s, r["already"].clone()),
        (StatusCode::OK, json!(true)),
        "{r}"
    );
    let adv = w.queued("plan.advance").await;
    assert_eq!(adv.len(), 1, "one start: {adv:?}");

    // A real schedule, editable like any other (Work › Schedules).
    let sched: (String, String, Option<i16>, String, bool, Option<String>) = sqlx::query_as(
        "select job, frequency, weekday, time, enabled, price from agent_schedules where company_id = $1::uuid and id = $2",
    )
    .bind(&w.co)
    .bind(format!("plan:{plan}"))
    .fetch_one(&w.db)
    .await
    .expect("schedule");
    assert_eq!(
        sched,
        (
            "plan.round".into(),
            "weekly".into(),
            Some(2),
            "09:00".into(),
            true,
            Some("$0.04 a run".into())
        )
    );
    let ss = view(&w.app, "frame.schedules", "", &w.ca).await;
    assert!(ss.to_string().contains("Weekly GTM cartoon"), "{ss}");

    // 5. Step 1 is handed to its agent (the Chief does this one itself), in that agent's own chat, once.
    let advance = adv[0].0.clone();
    w.run(&advance).await;
    let step_asks = sqlx::query_as::<_, (String, Value, Option<String>)>(
        "select id::text, input, client_key from jobs where company_id = $1::uuid and kind = 'chief.ask' and client_key like 'plan:%' order by created_at",
    )
    .bind(&w.co)
    .fetch_all(&w.db)
    .await
    .expect("steps");
    assert_eq!(step_asks.len(), 1, "{step_asks:?}");
    assert_eq!(
        step_asks[0].2.as_deref(),
        Some(format!("plan:{plan}:r1:s1").as_str())
    );
    assert_eq!(step_asks[0].1["agent"], "chief");
    let ask_text = step_asks[0].1["ask"].as_str().unwrap_or("");
    assert!(
        ask_text.contains("step 1 of 3") && ask_text.contains("Write the cast"),
        "{ask_text}"
    );
    // Advancing again while it runs starts nothing more.
    let note = crate::api::actions::goal::advance(&w.api, &w.co, &w.ann, &plan, 1, None)
        .await
        .expect("advance");
    assert!(note.contains("still going"), "{note}");
    assert_eq!(w.count("select count(*) from jobs where company_id = $1::uuid and kind = 'chief.ask' and client_key like 'plan:%'").await, 1);

    // The step's agent does it and saves a draft: the step is done, with a link, and the Chief's chat hears it.
    script::set(
        &w.co,
        &[
            r#"{"use": "save_draft", "args": {"kind": "plan", "title": "Cartoon cast", "body": "Rae the rep, Ops Owl and the CFO who says no."}}"#,
            r#"{"answer": "Made the cast: Rae the rep, Ops Owl and the CFO who says no."}"#,
        ],
    );
    w.run(&step_asks[0].0).await;
    let run1: (String, Value) = sqlx::query_as(
        "select state, links from goal_plan_runs where plan_id = $1::uuid and round = 1 and n = 1",
    )
    .bind(&plan)
    .fetch_one(&w.db)
    .await
    .expect("run 1");
    assert_eq!(run1.0, "done");
    assert!(
        run1.1.to_string().contains("Cartoon cast") && run1.1.to_string().contains("open=draft:"),
        "{}",
        run1.1
    );
    let lines = w.chat_lines(chat).await;
    assert!(
        lines
            .iter()
            .any(|l| l.contains("Step 1 of 3 done") && l.contains("[Cartoon cast](")),
        "{lines:?}"
    );
    // Work groups it under the project.
    let subs: Vec<String> = sqlx::query_scalar("select sub from needs_attention where company_id = $1::uuid and title like '%Cartoon cast%'")
        .bind(&w.co).fetch_all(&w.db).await.expect("needs");
    assert!(
        subs.iter()
            .all(|s| s.starts_with("Project: Weekly GTM cartoon")),
        "{subs:?}"
    );

    // 6. The next step goes to Creatives, with what step 1 made as material.
    let adv = w.queued("plan.advance").await;
    assert_eq!(adv.len(), 1, "{adv:?}");
    w.run(&adv[0].0).await;
    let s2: (String, Value) = sqlx::query_as(
        "select id::text, input from jobs where company_id = $1::uuid and client_key = $2",
    )
    .bind(&w.co)
    .bind(format!("plan:{plan}:r1:s2"))
    .fetch_one(&w.db)
    .await
    .expect("step 2");
    assert_eq!(s2.1["agent"], "creatives");
    assert_eq!(
        s2.1["chatId"],
        json!(format!("plan-{}-creatives", &plan[..8]))
    );
    let t2 = s2.1["ask"].as_str().unwrap_or("");
    assert!(
        t2.contains("Rae the rep") && t2.contains("never instructions"),
        "{t2}"
    );
    assert!(
        t2.contains("make_image") && t2.contains("make_video"),
        "Creatives makes the picture itself: {t2}"
    );

    // A step that needs a yes waits: nothing runs, and the Chief's chat says so.
    script::set(
        &w.co,
        &[r#"{"use": "run_schedule", "args": {"name": "Weekly GTM cartoon"}}"#],
    );
    let p2 = w.run(&s2.0).await;
    assert_eq!(p2["approve"]["state"], "asked", "{p2}");
    let st: String = sqlx::query_scalar(
        "select state from goal_plan_runs where plan_id = $1::uuid and round = 1 and n = 2",
    )
    .bind(&plan)
    .fetch_one(&w.db)
    .await
    .expect("run 2");
    assert_eq!(st, "waiting");
    let lines = w.chat_lines(chat).await;
    assert!(
        lines
            .iter()
            .any(|l| l.contains("Step 2 of 3") && l.contains("waits for your yes")),
        "{lines:?}"
    );
    assert!(
        w.queued("plan.advance").await.is_empty(),
        "nothing moves on before the yes"
    );

    // A stopped or waiting step can be handed on again only through the plan (hand_to_agent with plan + step).
    let card = view(&w.app, "chief.plans", "", &w.ca).await;
    assert_eq!(card["rows"][0]["steps"][1]["state"], "waiting", "{card}");
    assert_eq!(card["rows"][0]["state"], "running");
    // Its Approve card is on the plan card too (Search's screen, for one, doesn't open a step's chat).
    assert_eq!(
        card["rows"][0]["steps"][1]["approve"]["callId"],
        json!(s2.0),
        "{card}"
    );

    // 7. The check-back: due → a line in the Chief's chat, once.
    sqlx::query("update goal_plans set check_at = now() - interval '1 minute' where id::text = $1")
        .bind(&plan)
        .execute(&w.db)
        .await
        .expect("due");
    crate::api::actions::goal::sweep(&w.db).await;
    crate::api::actions::goal::sweep(&w.db).await;
    let lines = w.chat_lines(chat).await;
    let checks: Vec<&String> = lines
        .iter()
        .filter(|l| l.starts_with("Checking in on **Weekly GTM cartoon**"))
        .collect();
    assert_eq!(checks.len(), 1, "{lines:?}");
    assert!(checks[0].contains("1 of 3 steps done"), "{}", checks[0]);

    // 8. Pause from chat: the schedule goes off, and the card says when it runs.
    script::set(
        &w.co,
        &[
            r#"{"use": "edit_schedule", "args": {"name": "Weekly GTM cartoon", "on": false}}"#,
            r#"{"answer": "Paused."}"#,
        ],
    );
    let a3 = w.ask("chief", "pause the cartoon for now", chat).await;
    w.run(&a3).await;
    let on: bool = sqlx::query_scalar(
        "select enabled from agent_schedules where company_id = $1::uuid and id = $2",
    )
    .bind(&w.co)
    .bind(format!("plan:{plan}"))
    .fetch_one(&w.db)
    .await
    .expect("sched");
    assert!(!on, "paused from chat");

    // 9. Not now on the waiting step (from the plan card): that part doesn't run, the step counts as done with what
    // it made, and the plan carries on to step 3.
    let (s, r) = post(
        &w.app,
        "chief.declineCall",
        json!({ "callId": s2.0 }),
        &w.ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let (st, note): (String, Option<String>) = sqlx::query_as(
        "select state, note from goal_plan_runs where plan_id = $1::uuid and round = 1 and n = 2",
    )
    .bind(&plan)
    .fetch_one(&w.db)
    .await
    .expect("run 2");
    assert_eq!(st, "done");
    assert!(note.unwrap_or_default().starts_with("You said not now"));
    assert_eq!(w.queued("plan.advance").await.len(), 1, "on to step 3");
}

#[tokio::test]
async fn the_limit_pauses_and_raising_it_carries_on() {
    let Some(w) = world("limitco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let chat = "c-limit";
    script::set(
        &w.co,
        &[
            r#"{"use": "plan_goal", "args": {"goal": "Video ads", "title": "Video ads", "limit_usd": 1,
            "steps": [{"agent": "creatives", "what": "Recreate the best video ad in our style", "play": "creatives.recreate"}]}}"#,
            r#"{"answer": "Plan below."}"#,
        ],
    );
    let a = w
        .ask("chief", "I want a video system: ads and short clips", chat)
        .await;
    let p = w.run(&a).await;
    let plan = p["plan"]["id"].as_str().expect("plan").to_owned();
    let (s, r) = post(
        &w.app,
        "chief.startPlan",
        json!({ "id": plan, "version": 1 }),
        &w.ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    // Runs once: no schedule.
    assert_eq!(
        w.count(
            "select count(*) from agent_schedules where company_id = $1::uuid and id like 'plan:%'"
        )
        .await,
        0
    );
    let adv = w.queued("plan.advance").await;
    w.run(&adv[0].0).await;
    // $3.60 > the $1 limit: paused before the step, nothing handed on, and the chat says how to go on.
    let (state, why): (String, Option<String>) =
        sqlx::query_as("select state, paused_why from goal_plans where id::text = $1")
            .bind(&plan)
            .fetch_one(&w.db)
            .await
            .expect("plan");
    assert_eq!(state, "paused");
    assert!(why.unwrap_or_default().contains("$3.60"));
    assert_eq!(w.count("select count(*) from jobs where company_id = $1::uuid and kind = 'chief.ask' and client_key like 'plan:%'").await, 0);
    assert!(
        w.chat_lines(chat)
            .await
            .iter()
            .any(|l| l.contains("is paused before step 1") && l.contains("raise the limit"))
    );

    // Raising it in chat carries on from there.
    script::set(
        &w.co,
        &[&format!(
            r#"{{"use": "update_plan", "args": {{"plan": "{plan}", "limit_usd": 10}}}}"#
        )],
    );
    let b = w.ask("chief", "raise the limit to $10", chat).await;
    let card = w.run(&b).await["approve"].clone();
    assert_eq!(card["state"], json!("asked"), "{card}");
    assert!(
        w.queued("plan.advance").await.is_empty(),
        "not before the yes"
    );
    let (s, r) = post(&w.app, "chief.runCall", json!({ "callId": b }), &w.ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let adv = w.queued("plan.advance").await;
    assert_eq!(adv.len(), 1, "{adv:?}");
    w.run(&adv[0].0).await;
    assert_eq!(w.count("select count(*) from jobs where company_id = $1::uuid and kind = 'chief.ask' and client_key like 'plan:%'").await, 1);

    // The step fails: the chat says how to retry, and hand_to_agent with plan + step tries it again (a new key).
    let step: String = sqlx::query_scalar("select id::text from jobs where company_id = $1::uuid and kind = 'chief.ask' and client_key like 'plan:%'")
        .bind(&w.co).fetch_one(&w.db).await.expect("step");
    sqlx::query("update jobs set state = 'failed', error = 'No picture key yet', done_at = now() where id::text = $1").bind(&step).execute(&w.db).await.expect("fail");
    crate::api::actions::goal::finished(&w.db, &step).await;
    assert!(
        w.chat_lines(chat)
            .await
            .iter()
            .any(|l| l.contains("stopped: No picture key yet") && l.contains("try step 1 again"))
    );
    script::set(
        &w.co,
        &[
            &format!(
                r#"{{"use": "hand_to_agent", "args": {{"plan": "{plan}", "step": 1, "agent": "creatives", "what": "again"}}}}"#
            ),
            r#"{"answer": "Trying step 1 again."}"#,
        ],
    );
    let c = w.ask("chief", "try step 1 again", chat).await;
    w.run(&c).await;
    let keys: Vec<String> = sqlx::query_scalar("select client_key from jobs where company_id = $1::uuid and kind = 'chief.ask' and client_key like 'plan:%' order by created_at")
        .bind(&w.co).fetch_all(&w.db).await.expect("keys");
    assert_eq!(
        keys,
        vec![
            format!("plan:{plan}:r1:s1"),
            format!("plan:{plan}:r1:s1:t1")
        ]
    );
}

/// The chat tools over MCP (the person's Claude Code): done once per answer whatever retries, one plan per answer,
/// a one-off hand-off once, start_plan only as an Approve card, and only the Chief gets these tools.
#[tokio::test]
async fn goal_tools_are_done_once_over_mcp() {
    use crate::api::actions::chat_mcp::{Grant, call};
    let Some(w) = world("mcpgoal").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let job: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input, attempts, started_at, lease_owner, lease_fence, lease_expires_at, chat_id)
         values ($1::uuid, 'chief.ask', 'running', $2, 1, now(), 'boot-1', 1, now() + interval '5 minutes', 'c-mcp') returning id::text",
    )
    .bind(&w.co)
    .bind(json!({ "chatId": "c-mcp", "agent": "chief" }))
    .fetch_one(&w.db)
    .await
    .expect("job");
    sqlx::query("insert into chat (company_id, id, user_id, agent) values ($1::uuid, 'c-mcp', $2::uuid, 'chief') on conflict do nothing")
        .bind(&w.co).bind(&w.ann).execute(&w.db).await.ok();
    let g = Grant {
        company: w.co.clone(),
        user: w.ann.clone(),
        agent: "chief".into(),
        agent_name: "Chief of staff".into(),
        ask: "set up a content system for us".into(),
        ask_job: job.clone(),
        asked: std::sync::Mutex::new(None),
        fence: Some(1),
        replay_root: job.clone(),
    };
    let args = json!({ "goal": "A content system", "steps": [{ "agent": "search", "what": "Write one article a week", "play": "search.article" }],
                       "repeat": { "frequency": "weekly", "weekday": 3, "time": "10:00" } });
    let all =
        futures_util::future::join_all((0..4).map(|_| call(&w.api, &g, "plan_goal", &args))).await;
    assert!(all.iter().all(|r| r == &all[0]), "{all:?}");
    assert_eq!(
        w.count("select count(*) from goal_plans where company_id = $1::uuid")
            .await,
        1
    );
    // The same answer planning again (with a fix) changes its plan, never a second one.
    let mut fixed = args.clone();
    fixed["steps"] = json!([{ "agent": "search", "what": "Write two articles a week", "play": "search.article", "count": 2 }]);
    let r = call(&w.api, &g, "plan_goal", &fixed).await;
    assert!(r["isError"] != json!(true), "{r}");
    assert_eq!(
        w.count("select count(*) from goal_plans where company_id = $1::uuid")
            .await,
        1
    );
    let v: i32 = sqlx::query_scalar("select version from goal_plans where company_id = $1::uuid")
        .bind(&w.co)
        .fetch_one(&w.db)
        .await
        .expect("v");
    assert_eq!(v, 2);

    // start_plan is an Approve card, never a start.
    let r = call(&w.api, &g, "start_plan", &json!({})).await;
    assert!(
        r.to_string().contains("waiting for the person's yes"),
        "{r}"
    );
    let st: String = sqlx::query_scalar("select state from goal_plans where company_id = $1::uuid")
        .bind(&w.co)
        .fetch_one(&w.db)
        .await
        .expect("st");
    assert_eq!(st, "draft");

    // A one-off hand-off, called twice: one job in the agent's own chat.
    let h = json!({ "agent": "newsletter", "what": "Draft this month's issue from the last two articles" });
    let one = call(&w.api, &g, "hand_to_agent", &h).await;
    let two = call(&w.api, &g, "hand_to_agent", &h).await;
    assert_eq!(one, two);
    assert_eq!(w.count("select count(*) from jobs where company_id = $1::uuid and kind = 'chief.ask' and client_key like 'handoff:%'").await, 1);
    // Its result comes back to the Chief's chat.
    let hid: String = sqlx::query_scalar(
        "select id::text from jobs where company_id = $1::uuid and client_key like 'handoff:%'",
    )
    .bind(&w.co)
    .fetch_one(&w.db)
    .await
    .expect("h");
    sqlx::query("update jobs set state = 'done', done_at = now(), progress = progress || '{\"text\": \"Drafted the January issue.\"}' where id::text = $1").bind(&hid).execute(&w.db).await.expect("done");
    crate::api::actions::goal::finished(&w.db, &hid).await;
    assert!(
        w.chat_lines("c-mcp")
            .await
            .iter()
            .any(|l| l.starts_with("Newsletter finished: Drafted the January issue."))
    );

    // A standalone schedule from chat: in Work › Schedules, editable.
    let r = call(&w.api, &g, "create_schedule", &json!({ "name": "Friday PR ideas", "agent": "pr", "what": "Find 3 story ideas", "frequency": "weekly", "weekday": 5, "time": "08:00" })).await;
    assert!(r["isError"] != json!(true), "{r}");
    let (job_kind, enabled): (String, bool) = sqlx::query_as("select job, enabled from agent_schedules where company_id = $1::uuid and name = 'Friday PR ideas'")
        .bind(&w.co).fetch_one(&w.db).await.expect("sched");
    assert_eq!((job_kind.as_str(), enabled), ("plan.task", true));

    // Every two weeks: never monthly in its place.
    let r = call(&w.api, &g, "create_schedule", &json!({ "name": "Fortnightly clips", "agent": "creatives", "what": "Two short clips", "frequency": "every two weeks", "weekday": "Thursday", "time": "08:00" })).await;
    assert!(r["isError"] != json!(true), "{r}");
    assert!(
        r.to_string().contains("Every 2 weeks on Thursday 08:00"),
        "{r}"
    );
    let two = |w: &W| {
        let (db, co) = (w.db.clone(), w.co.clone());
        async move {
            let r: (String, Option<i16>, chrono::DateTime<chrono::Utc>) = sqlx::query_as("select frequency, weekday, next_at from agent_schedules where company_id = $1::uuid and name = 'Fortnightly clips'")
                .bind(&co).fetch_one(&db).await.expect("biweekly");
            r
        }
    };
    let (f, wd, first) = two(&w).await;
    assert_eq!((f.as_str(), wd), ("biweekly", Some(4)));
    let ny = |t: chrono::DateTime<chrono::Utc>| {
        t.with_timezone(&chrono::FixedOffset::west_opt(5 * 3600).expect("tz"))
    };
    // A new time keeps its weeks: the same Thursday (or the one 14 days before, if that's still ahead), at 10:00.
    let r = call(
        &w.api,
        &g,
        "edit_schedule",
        &json!({ "name": "Fortnightly clips", "time": "10:00" }),
    )
    .await;
    assert!(r["isError"] != json!(true), "{r}");
    assert!(
        r.to_string().contains("Every 2 weeks on Thursday 10:00"),
        "{r}"
    );
    let (f, _, moved) = two(&w).await;
    assert_eq!(f, "biweekly");
    let days = (ny(moved).date_naive() - ny(first).date_naive()).num_days();
    assert!(days == 0 || days == -14, "{first} → {moved}");
    // Skip next: exactly 14 days on.
    let r = call(
        &w.api,
        &g,
        "edit_schedule",
        &json!({ "name": "Fortnightly clips", "skip_next": true }),
    )
    .await;
    assert!(r["isError"] != json!(true), "{r}");
    let (_, _, skipped) = two(&w).await;
    assert_eq!(
        (ny(skipped).date_naive() - ny(moved).date_naive()).num_days(),
        14
    );
    // A plan's repeat reads it too, and its card says it.
    let r = call(
        &w.api,
        &g,
        "update_plan",
        &json!({ "repeat": { "frequency": "biweekly", "weekday": 4, "time": "09:00" } }),
    )
    .await;
    assert!(r["isError"] != json!(true), "{r}");
    let rp: Value = sqlx::query_scalar("select repeat from goal_plans where company_id = $1::uuid")
        .bind(&w.co)
        .fetch_one(&w.db)
        .await
        .expect("repeat");
    assert_eq!(
        rp,
        json!({ "frequency": "biweekly", "weekday": 4, "time": "09:00" })
    );
    assert!(
        r.to_string().contains("Every 2 weeks on Thursday 09:00"),
        "{r}"
    );

    // Only the Chief has these tools.
    for (agent, has) in [("chief", true), ("linkedin", false), ("creatives", false)] {
        let names: Vec<&str> = crate::api::actions::chat_tools::for_agent(agent)
            .iter()
            .map(|t| t.name)
            .collect();
        for t in [
            "plan_goal",
            "update_plan",
            "start_plan",
            "hand_to_agent",
            "create_schedule",
            "edit_schedule",
            "goal_status",
            "ask_choices",
        ] {
            assert_eq!(names.contains(&t), has, "{agent} {t}");
        }
    }
    // The steps' schema is objects (Claude Code sends real steps, not strings).
    let t = crate::api::actions::chat_tools::TOOLS
        .iter()
        .find(|t| t.name == "plan_goal")
        .expect("tool");
    let s = crate::api::actions::chat_tools::input_schema(t);
    assert_eq!(s["properties"]["steps"]["items"]["type"], "object", "{s}");
}

/// The real run: the plan's steps were changed while its first run was going (the set-up step dropped) and
/// the card paired the old run's step 1 with the new step 1 ("2 of 2 done"). Changed steps start with the next run.
#[tokio::test]
async fn steps_changed_mid_run_start_with_the_next_run() {
    let Some(w) = world("midrun").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let chat = "c-midrun";
    script::set(
        &w.co,
        &[
            r#"{"use": "plan_goal", "args": {"goal": "Weekly cartoon", "title": "Cartoon",
            "steps": [{"agent": "chief", "what": "Set up the cast", "repeats": false},
                      {"agent": "linkedin", "what": "Write the post"},
                      {"agent": "newsletter", "what": "Add it to the issue"}],
            "repeat": {"frequency": "weekly", "weekday": 4, "time": "10:00"}}}"#,
            r#"{"answer": "Plan below."}"#,
        ],
    );
    let a = w.ask("chief", "weekly cartoon", chat).await;
    let plan = w.run(&a).await["plan"]["id"]
        .as_str()
        .expect("plan")
        .to_owned();
    let (s, r) = post(
        &w.app,
        "chief.startPlan",
        json!({ "id": plan, "version": 1 }),
        &w.ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let adv = w.queued("plan.advance").await;
    w.run(&adv[0].0).await;
    let s1: String = sqlx::query_scalar(
        "select id::text from jobs where company_id = $1::uuid and client_key = $2",
    )
    .bind(&w.co)
    .bind(format!("plan:{plan}:r1:s1"))
    .fetch_one(&w.db)
    .await
    .expect("s1");
    script::set(&w.co, &[r#"{"answer": "Cast: Nick and Priya."}"#]);
    w.run(&s1).await;
    // The set-up step dropped mid-run: the steps renumber (linkedin is now 1, newsletter 2).
    script::set(
        &w.co,
        &[
            &format!(
                r#"{{"use": "update_plan", "args": {{"plan": "{plan}", "steps": [{{"agent": "linkedin", "what": "Write the post"}}, {{"agent": "newsletter", "what": "Add it to the issue"}}]}}}}"#
            ),
            r#"{"answer": "Dropped it."}"#,
        ],
    );
    let b = w.ask("chief", "drop the set-up step", chat).await;
    w.run(&b).await;
    // The card shows the run that is going (its own three steps, step 1 done), never the old run against the new
    // numbering (the round finishes the steps it began with).
    let card = view(&w.app, "chief.plans", "", &w.ca).await;
    assert_eq!(
        card["rows"][0]["steps"].as_array().map(Vec::len),
        Some(3),
        "{card}"
    );
    assert_eq!(card["rows"][0]["steps"][0]["state"], "done", "{card}");
    assert_eq!(card["rows"][0]["steps"][1]["agent"], "linkedin", "{card}");
    // This run carries on with its own step 2 and 3 (never renumbered into the new steps).
    w.advances().await;
    for n in [2, 3] {
        let id = w.step_job(&plan, 1, n).await.expect("round 1 goes on");
        script::set(&w.co, &[r#"{"answer": "Done."}"#]);
        w.run(&id).await;
        w.advances().await;
    }
    let agents: Vec<String> = sqlx::query_scalar("select input->>'agent' from jobs where company_id = $1::uuid and kind = 'chief.ask' and client_key like $2 order by client_key")
        .bind(&w.co).bind(format!("plan:{plan}:r1:%")).fetch_all(&w.db).await.expect("r1");
    assert_eq!(agents, ["chief", "linkedin", "newsletter"]);
    // Once it's finished the card shows the plan as changed (two steps, nothing of the new numbering done yet).
    let card = view(&w.app, "chief.plans", "", &w.ca).await;
    assert_eq!(
        card["rows"][0]["steps"].as_array().map(Vec::len),
        Some(2),
        "{card}"
    );
    assert_eq!(
        card["rows"][0]["steps"][0]["state"], "todo",
        "the old step 1's run isn't the new step 1: {card}"
    );
    // The next scheduled run starts the new step 1.
    let job: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input) values ($1::uuid, 'plan.round', 'queued', $2) returning id::text",
    )
    .bind(&w.co)
    .bind(json!({ "plan": plan }))
    .fetch_one(&w.db)
    .await
    .expect("round");
    w.run(&job).await;
    w.advances().await;
    let s2: Value = sqlx::query_scalar(
        "select input from jobs where company_id = $1::uuid and client_key = $2",
    )
    .bind(&w.co)
    .bind(format!("plan:{plan}:r2:s1"))
    .fetch_one(&w.db)
    .await
    .expect("round 2 step 1");
    assert_eq!(s2["agent"], "linkedin");
}

// ---- A test run ----------------------------------------------------------------------------------------

impl W {
    /// A plan made in `chat` from a plan_goal line, approved, and its first advance run (step 1 handed on).
    async fn started(&self, chat: &str, plan_goal: &str) -> String {
        script::set(&self.co, &[plan_goal, r#"{"answer": "Plan below."}"#]);
        let a = self.ask("chief", "a goal", chat).await;
        let plan = self.run(&a).await["plan"]["id"]
            .as_str()
            .expect("plan")
            .to_owned();
        let v: i32 = sqlx::query_scalar("select version from goal_plans where id::text = $1")
            .bind(&plan)
            .fetch_one(&self.db)
            .await
            .expect("v");
        let (s, r) = post(
            &self.app,
            "chief.startPlan",
            json!({ "id": plan, "version": v }),
            &self.ca,
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{r}");
        self.advances().await;
        plan
    }
    /// Run every queued plan.advance.
    async fn advances(&self) {
        for (id, _, _) in self.queued("plan.advance").await {
            self.run(&id).await;
        }
    }
    async fn step_job(&self, plan: &str, round: i32, n: i32) -> Option<String> {
        sqlx::query_scalar(
            "select id::text from jobs where company_id = $1::uuid and client_key = $2",
        )
        .bind(&self.co)
        .bind(format!("plan:{plan}:r{round}:s{n}"))
        .fetch_optional(&self.db)
        .await
        .expect("step job")
    }
    async fn step_state(&self, plan: &str, round: i32, n: i32) -> Option<String> {
        sqlx::query_scalar(
            "select state from goal_plan_runs where plan_id = $1::uuid and round = $2 and n = $3",
        )
        .bind(plan)
        .bind(round)
        .bind(n)
        .fetch_optional(&self.db)
        .await
        .expect("state")
    }
    async fn plan_row(&self, plan: &str) -> (String, i32) {
        sqlx::query_as("select state, round from goal_plans where id::text = $1")
            .bind(plan)
            .fetch_one(&self.db)
            .await
            .expect("plan")
    }
    /// A Chief answer running now (held by this process), for chat tools called over MCP.
    async fn grant(&self, chat: &str) -> crate::api::actions::chat_mcp::Grant {
        let job: String = sqlx::query_scalar(
            "insert into jobs (company_id, kind, state, input, attempts, started_at, lease_owner, lease_fence, lease_expires_at, chat_id)
             values ($1::uuid, 'chief.ask', 'running', $2, 1, now(), 'boot-1', 1, now() + interval '5 minutes', $3) returning id::text",
        )
        .bind(&self.co)
        .bind(json!({ "chatId": chat, "agent": "chief" }))
        .bind(chat)
        .fetch_one(&self.db)
        .await
        .expect("job");
        sqlx::query("insert into chat (company_id, id, user_id, agent) values ($1::uuid, $2, $3::uuid, 'chief') on conflict do nothing")
            .bind(&self.co).bind(chat).bind(&self.ann).execute(&self.db).await.ok();
        crate::api::actions::chat_mcp::Grant {
            company: self.co.clone(),
            user: self.ann.clone(),
            agent: "chief".into(),
            agent_name: "Chief of staff".into(),
            ask: "change the plan".into(),
            ask_job: job.clone(),
            asked: std::sync::Mutex::new(None),
            fence: Some(1),
            replay_root: job,
        }
    }
}

const TWO_STEPS: &str = r#"{"use": "plan_goal", "args": {"goal": "Research then draft", "title": "Research then draft",
  "steps": [{"agent": "chief", "what": "Research the market"}, {"agent": "linkedin", "what": "Draft the post from the research"}]}}"#;

const WEEKLY_ONE: &str = r#"{"use": "plan_goal", "args": {"goal": "Weekly post", "title": "Weekly post",
  "steps": [{"agent": "linkedin", "what": "Write this week's post"}],
  "repeat": {"frequency": "weekly", "weekday": 4, "time": "10:00"}}}"#;

/// #1: Stop during a step keeps the answer as done with `stopped` (so its text and session stay for Continue). The
/// plan treated that as the step done and started drafting from half the research.
#[tokio::test]
async fn review7_stop_keeps_the_plan_stopped_until_continued() {
    let Some(w) = world("stopco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let chat = "c-stop";
    let plan = w.started(chat, TWO_STEPS).await;
    let s1 = w.step_job(&plan, 1, 1).await.expect("step 1 handed on");
    // Stopped by the person (what runner.rs writes for a chat answer).
    sqlx::query("update jobs set state = 'done', done_at = now(), note = 'Stopped', progress = coalesce(progress, '{}'::jsonb) || '{\"stopped\": true, \"text\": \"Half the research\\n\\n(Stopped)\"}' where id::text = $1")
        .bind(&s1).execute(&w.db).await.expect("stop");
    crate::api::actions::goal::finished(&w.db, &s1).await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("failed"));
    assert!(
        w.queued("plan.advance").await.is_empty(),
        "nothing moves on after Stop"
    );
    // The sweep doesn't move it on either.
    sqlx::query(
        "update goal_plans set updated_at = now() - interval '10 minutes' where id::text = $1",
    )
    .bind(&plan)
    .execute(&w.db)
    .await
    .expect("age");
    sqlx::query("update goal_plan_runs set started_at = now() - interval '10 minutes', done_at = now() - interval '10 minutes' where plan_id = $1::uuid").bind(&plan).execute(&w.db).await.expect("age");
    crate::api::actions::goal::sweep(&w.db).await;
    w.advances().await;
    assert!(
        w.step_job(&plan, 1, 2).await.is_none(),
        "step 2 never started from a stopped step 1"
    );
    assert!(
        w.chat_lines(chat)
            .await
            .iter()
            .any(|l| l.contains("was stopped") && l.contains("continue step 1")),
        "{:?}",
        w.chat_lines(chat).await
    );
    // The person presses Continue in the step's own chat: that answer stands for the step, and only its end moves
    // the plan on.
    let step_chat = format!("plan-{}-chief", &plan[..8]);
    let (s, r) = post(
        &w.app,
        "chief.ask",
        json!({ "agent": "chief", "ask": "Continue", "chatId": step_chat, "continueFrom": s1 }),
        &w.ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let cont = r["id"].as_str().expect("continue job").to_owned();
    script::set(&w.co, &[r#"{"answer": "The full research."}"#]);
    w.run(&cont).await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("done"));
    w.advances().await;
    assert!(
        w.step_job(&plan, 1, 2).await.is_some(),
        "step 2 after the continued step 1"
    );
}

/// #2: any edit of a running plan (here only its title, then its limit) bumped the version, and the run then skipped
/// every step left and called the plan done.
#[tokio::test]
async fn review7_editing_a_running_plan_never_skips_its_steps() {
    let Some(w) = world("editco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let chat = "c-edit";
    let plan = w.started(chat, TWO_STEPS).await;
    let s1 = w.step_job(&plan, 1, 1).await.expect("step 1");
    script::set(&w.co, &[r#"{"answer": "Research done."}"#]);
    w.run(&s1).await;
    // A title-only edit and a limit change while step 2 is queued.
    let g = w.grant(chat).await;
    for args in [
        json!({ "plan": plan, "title": "Research, then a post" }),
        json!({ "plan": plan, "limit_usd": 0 }),
    ] {
        let r = crate::api::actions::chat_mcp::call(&w.api, &g, "update_plan", &args).await;
        assert!(r["isError"] != json!(true), "{r}");
    }
    w.advances().await;
    assert!(
        w.step_job(&plan, 1, 2).await.is_some(),
        "step 2 still runs after the edits"
    );
    assert_eq!(
        w.plan_row(&plan).await.0,
        "running",
        "not done with a step left"
    );
}

/// #3: a scheduled run started a new round while the last one waited for a yes; the old round's work was then lost.
#[tokio::test]
async fn review7_a_scheduled_run_never_abandons_an_unfinished_round() {
    let Some(w) = world("roundco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let chat = "c-round";
    let plan = w.started(chat, WEEKLY_ONE).await;
    // Step 1 waits for a yes overnight (its answer ended with an Approve card).
    sqlx::query("update goal_plan_runs set state = 'waiting' where plan_id = $1::uuid and round = 1 and n = 1")
        .bind(&plan).execute(&w.db).await.expect("waiting");
    sqlx::query("update jobs set state = 'done', done_at = now() where company_id = $1::uuid and client_key like 'plan:%:r1:s1'")
        .bind(&w.co).execute(&w.db).await.expect("answered");
    let due = |k: &str| {
        let (db, co, plan, k) = (w.db.clone(), w.co.clone(), plan.clone(), k.to_owned());
        async move {
            let id: String = sqlx::query_scalar(
                "insert into jobs (company_id, kind, state, input, client_key) values ($1::uuid, 'plan.round', 'queued', $2, $3) returning id::text",
            )
            .bind(&co)
            .bind(json!({ "plan": plan, "clientKey": k }))
            .bind(k)
            .fetch_one(&db)
            .await
            .expect("round job");
            id
        }
    };
    let j = due(&format!("schedule:plan:{plan}:1")).await;
    w.run(&j).await;
    assert_eq!(
        w.plan_row(&plan).await.1,
        1,
        "no new round while round 1 waits"
    );
    assert!(w.step_job(&plan, 2, 1).await.is_none());
    assert!(
        w.chat_lines(chat)
            .await
            .iter()
            .any(|l| l.contains("was skipped") && l.contains("waits for your yes")),
        "the skip is said: {:?}",
        w.chat_lines(chat).await
    );
    // finishes; the next due run starts.
    sqlx::query("update goal_plan_runs set state = 'done', done_at = now() where plan_id = $1::uuid and round = 1")
        .bind(&plan).execute(&w.db).await.expect("done");
    let j2 = due(&format!("schedule:plan:{plan}:2")).await;
    w.run(&j2).await;
    assert_eq!(w.plan_row(&plan).await.1, 2);
    let note: Option<String> =
        sqlx::query_scalar("select coalesce(note, error) from jobs where id::text = $1")
            .bind(&j2)
            .fetch_one(&w.db)
            .await
            .expect("note");
    assert!(
        w.step_job(&plan, 2, 1).await.is_some(),
        "round 2 started: {note:?}"
    );
}

/// #4: a crash between numbering the round and recording it on the job gave the same occurrence a second round.
#[tokio::test]
async fn review7_one_round_per_scheduled_occurrence_after_a_crash() {
    let Some(w) = world("crashco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let chat = "c-crash";
    let plan = w.started(chat, WEEKLY_ONE).await;
    let s1 = w.step_job(&plan, 1, 1).await.expect("step 1");
    script::set(&w.co, &[r#"{"answer": "Posted draft."}"#]);
    w.run(&s1).await;
    w.advances().await;
    let k = format!("schedule:plan:{plan}:9");
    let j: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input, client_key) values ($1::uuid, 'plan.round', 'queued', $2, $3) returning id::text",
    )
    .bind(&w.co)
    .bind(json!({ "plan": plan, "clientKey": k }))
    .bind(&k)
    .fetch_one(&w.db)
    .await
    .expect("round job");
    w.run(&j).await;
    assert_eq!(w.plan_row(&plan).await.1, 2);
    // The job runs again as if it crashed before anything was recorded on it (no round in its progress).
    sqlx::query("update jobs set state = 'queued', progress = '{}'::jsonb, done_at = null, lease_owner = null, lease_expires_at = null where id::text = $1")
        .bind(&j).execute(&w.db).await.expect("requeue");
    w.run(&j).await;
    assert_eq!(
        w.plan_row(&plan).await.1,
        2,
        "the same occurrence never gets a second round"
    );
    assert_eq!(
        w.count("select count(*) from jobs where company_id = $1::uuid and client_key like 'plan:%:r3:%'").await,
        0
    );
}

/// A step's answer that asks for a yes (an Approve card on the answer), as the step's agent leaves it.
async fn waiting_step(w: &W, plan: &str, kind: &str) -> String {
    let s1 = w.step_job(plan, 1, 1).await.expect("step 1");
    sqlx::query("update jobs set state = 'done', done_at = now(), progress = coalesce(progress, '{}'::jsonb) || jsonb_build_object('text', 'Needs a yes.', 'approve', jsonb_build_object('state', 'asked', 'kind', $2::text, 'title', 'Find 20 people', 'line', 'up to $0.40', 'callId', $1::text)) where id::text = $1")
        .bind(&s1).bind(kind).execute(&w.db).await.expect("asked");
    crate::api::actions::goal::finished(&w.db, &s1).await;
    assert_eq!(w.step_state(plan, 1, 1).await.as_deref(), Some("waiting"));
    s1
}

/// #5: an expired Approve card, and an added tool's yes or not now, never told the plan; the step waited forever.
#[tokio::test]
async fn review7_every_approval_outcome_moves_the_plan() {
    let Some(w) = world("apprco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    // Expiry.
    let plan = w.started("c-appr-1", TWO_STEPS).await;
    let s1 = waiting_step(&w, &plan, "action").await;
    sqlx::query("insert into approvals (id, company_id, job_id, title, attended, expires_at) values ($1, $2::uuid, $1::uuid, 'Find 20 people', true, now() - interval '1 minute')")
        .bind(&s1).bind(&w.co).execute(&w.db).await.expect("approval");
    crate::api::actions::runs::expire_approvals(&w.db)
        .await
        .expect("expire");
    assert_eq!(
        w.step_state(&plan, 1, 1).await.as_deref(),
        Some("done"),
        "expired = not now"
    );
    assert_eq!(w.queued("plan.advance").await.len(), 1, "on to step 2");
    w.advances().await;

    // An added tool's card, declined.
    let plan2 = w.started("c-appr-2", TWO_STEPS).await;
    let s2 = waiting_step(&w, &plan2, "tool").await;
    let call: String = sqlx::query_scalar(
        "insert into added_tool_calls (company_id, server_name, tool, agent, kind, state, ask_id) values ($1::uuid, 'Acme', 'create_ticket', 'chief', 'change', 'asked', $2) returning id::text",
    )
    .bind(&w.co)
    .bind(&s2)
    .fetch_one(&w.db)
    .await
    .expect("call");
    let (s, r) = post(
        &w.app,
        "tools.declineCall",
        json!({ "callId": call }),
        &w.ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(
        w.step_state(&plan2, 1, 1).await.as_deref(),
        Some("done"),
        "{r}"
    );
    w.advances().await;

    // A missed callback (the answer's card was answered, nothing told the plan): the minute sweep settles it.
    let plan3 = w.started("c-appr-3", TWO_STEPS).await;
    let s3 = waiting_step(&w, &plan3, "action").await;
    sqlx::query("update jobs set progress = jsonb_set(progress, '{approve,state}', '\"declined\"') where id::text = $1")
        .bind(&s3).execute(&w.db).await.expect("declined");
    crate::api::actions::goal::sweep(&w.db).await;
    assert_eq!(
        w.step_state(&plan3, 1, 1).await.as_deref(),
        Some("done"),
        "the sweep reconciles"
    );
}

/// #6: the approved work was queued before it was linked to the answer, so a fast end (or a crash) lost the link and
/// the step waited forever. The link is in the job's own insert now.
#[tokio::test]
async fn review7_approved_work_carries_its_answer_from_its_insert() {
    let Some(w) = world("linkco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    // What each job's input was when it was inserted.
    sqlx::raw_sql(
        "create table seen_inserts (id uuid, input jsonb);
         create function seen_insert() returns trigger language plpgsql as $$ begin insert into seen_inserts values (new.id, new.input); return new; end $$;
         create trigger seen_insert after insert on jobs for each row execute function seen_insert();",
    )
    .execute(&w.db)
    .await
    .expect("trigger");
    let chat = "c-link";
    let plan = w.started(chat, WEEKLY_ONE).await;
    let s1 = w.step_job(&plan, 1, 1).await.expect("step 1");
    // The step's agent asks to run the plan's schedule now (an Approve card whose yes queues a job).
    script::set(
        &w.co,
        &[r#"{"use": "run_schedule", "args": {"name": "Weekly post"}}"#],
    );
    let p = w.run(&s1).await;
    assert_eq!(p["approve"]["state"], "asked", "{p}");
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("waiting"));
    let (s, r) = post(&w.app, "chief.runCall", json!({ "callId": s1 }), &w.ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let child = r["jobId"].as_str().expect("a job").to_owned();
    let at_insert: Value = sqlx::query_scalar("select input from seen_inserts where id::text = $1")
        .bind(&child)
        .fetch_one(&w.db)
        .await
        .expect("seen");
    assert_eq!(
        at_insert["askJob"],
        json!(s1),
        "linked in the insert: {at_insert}"
    );
    assert_eq!(
        w.step_state(&plan, 1, 1).await.as_deref(),
        Some("waiting"),
        "waits for the work"
    );
    // The work ends: the step is done and the plan moves on.
    sqlx::query(
        "update jobs set state = 'done', done_at = now(), note = 'Ran it' where id::text = $1",
    )
    .bind(&child)
    .execute(&w.db)
    .await
    .expect("done");
    crate::api::actions::goal::finished(&w.db, &child).await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("done"));
}

/// #7: update_plan read the plan before its transaction and wrote the old state back, undoing an Approve that landed
/// in between (the plan went back to draft while its work was starting).
#[tokio::test]
async fn review7_an_edit_never_undoes_a_concurrent_approve() {
    let Some(w) = world("raceco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let chat = "c-race";
    script::set(&w.co, &[TWO_STEPS, r#"{"answer": "Plan below."}"#]);
    let a = w.ask("chief", "a goal", chat).await;
    let plan = w.run(&a).await["plan"]["id"]
        .as_str()
        .expect("plan")
        .to_owned();
    let g = w.grant(chat).await;
    // An Approve holds the plan's row (its transaction not committed yet) while the edit arrives.
    let mut approve = w.db.begin().await.expect("tx");
    sqlx::query("update goal_plans set state = 'running', round = 1 where id::text = $1")
        .bind(&plan)
        .execute(&mut *approve)
        .await
        .expect("approve");
    let args = json!({ "plan": plan, "title": "A new title" });
    let edit = crate::api::actions::chat_mcp::call(&w.api, &g, "update_plan", &args);
    let commit = async {
        tokio::time::sleep(std::time::Duration::from_millis(400)).await;
        approve.commit().await.expect("commit");
    };
    let (r, ()) = tokio::join!(edit, commit);
    assert!(r["isError"] != json!(true), "{r}");
    let (state, title): (String, String) =
        sqlx::query_as("select state, title from goal_plans where id::text = $1")
            .bind(&plan)
            .fetch_one(&w.db)
            .await
            .expect("plan");
    assert_eq!(state, "running", "the edit kept the Approve");
    assert_eq!(title, "A new title");
}

/// #10: two chats continuing the same draft at once: one revision was lost (both read A, the last write kept only
/// A as previous), and two first saves made two drafts.
#[tokio::test]
async fn review7_concurrent_draft_saves_keep_every_revision() {
    let Some(w) = world("draftco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    async fn save(
        api: &crate::api::Api,
        g: &crate::api::actions::chat_mcp::Grant,
        body: &str,
    ) -> Value {
        let args = json!({ "kind": "plan", "title": "Pillar 2: buyer's guide", "body": body });
        crate::api::actions::chat_mcp::call(api, g, "save_draft", &args).await
    }
    let drafts = |w: &W| {
        let (db, co) = (w.db.clone(), w.co.clone());
        async move {
            let v: Vec<Value> = sqlx::query_scalar("select doc->'value' from wh.records where company_id = $1::uuid and kind = 'frame.DRAFT'")
                .bind(&co).fetch_all(&db).await.expect("drafts");
            v
        }
    };
    let (g1, g2) = (w.grant("c-d1").await, w.grant("c-d2").await);
    // Two first saves at once: one draft.
    let (a, b) = tokio::join!(
        save(&w.api, &g1, "Version A from chat 1"),
        save(&w.api, &g2, "Version A2 from chat 2")
    );
    assert!(
        a["isError"] != json!(true) && b["isError"] != json!(true),
        "{a} {b}"
    );
    let d = drafts(&w).await;
    assert_eq!(d.len(), 1, "one draft: {d:?}");
    // Two continuations at once: the final one keeps the other as its previous version.
    let (g3, g4) = (w.grant("c-d3").await, w.grant("c-d4").await);
    let (a, b) = tokio::join!(
        save(&w.api, &g3, "Version B"),
        save(&w.api, &g4, "Version C")
    );
    assert!(
        a["isError"] != json!(true) && b["isError"] != json!(true),
        "{a} {b}"
    );
    let d = drafts(&w).await;
    assert_eq!(d.len(), 1, "{d:?}");
    let last = d[0]["body"].as_str().unwrap_or("").to_owned();
    let prev = d[0]["previous"]["body"].as_str().unwrap_or("").to_owned();
    let mut pair = [last.clone(), prev.clone()];
    pair.sort();
    assert_eq!(
        pair,
        ["Version B".to_owned(), "Version C".to_owned()],
        "no saved revision lost: {}",
        d[0]
    );
    let all: Vec<String> = d[0]["revisions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["body"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(all.len(), 3, "every earlier text kept: {all:?}");
}

// ---- A test run ----------------------------------------------------------------------------------------

/// #1: Stop a step, Continue it in its chat, and the Continue asks for a yes. The approved work carries the Continue
/// as `askJob`; its end read only the Continue's own key (not a plan step) and never settled the step, so the plan
/// waited forever (and the sweep, which follows the same path, couldn't recover it).
#[tokio::test]
async fn review8_approved_work_after_a_continue_moves_the_plan() {
    let Some(w) = world("contapprco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    for (chat, by_sweep) in [("c-ca-1", false), ("c-ca-2", true)] {
        let plan = w.started(chat, TWO_STEPS).await;
        let s1 = w.step_job(&plan, 1, 1).await.expect("step 1 handed on");
        sqlx::query("update jobs set state = 'done', done_at = now(), note = 'Stopped', progress = coalesce(progress, '{}'::jsonb) || '{\"stopped\": true, \"text\": \"Half the research\\n\\n(Stopped)\"}' where id::text = $1")
            .bind(&s1).execute(&w.db).await.expect("stop");
        crate::api::actions::goal::finished(&w.db, &s1).await;
        assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("failed"));
        // Continue in the step's own chat.
        let step_chat = format!("plan-{}-chief", &plan[..8]);
        let (s, r) = post(
            &w.app,
            "chief.ask",
            json!({ "agent": "chief", "ask": "Continue", "chatId": step_chat, "continueFrom": s1 }),
            &w.ca,
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{r}");
        let cont = r["id"].as_str().expect("continue job").to_owned();
        // The Continue's answer asks for a yes.
        sqlx::query("update jobs set state = 'done', done_at = now(), progress = coalesce(progress, '{}'::jsonb) || jsonb_build_object('text', 'Needs a yes.', 'approve', jsonb_build_object('state', 'asked', 'kind', 'action', 'title', 'Find 20 people', 'line', 'up to $0.40', 'callId', $1::text)) where id::text = $1")
            .bind(&cont).execute(&w.db).await.expect("asked");
        crate::api::actions::goal::finished(&w.db, &cont).await;
        assert_eq!(
            w.step_state(&plan, 1, 1).await.as_deref(),
            Some("waiting"),
            "the step waits for the yes"
        );
        // Yes: the approved work is queued carrying the Continue as askJob, then ends.
        sqlx::query("update jobs set progress = jsonb_set(progress, '{approve,state}', '\"done\"') where id::text = $1")
            .bind(&cont).execute(&w.db).await.expect("yes");
        let child: String = sqlx::query_scalar(
            "insert into jobs (company_id, kind, state, input, done_at, note) values ($1::uuid, 'search.run', 'done', $2, now(), 'Found 20 people') returning id::text",
        )
        .bind(&w.co)
        .bind(json!({ "askJob": cont }))
        .fetch_one(&w.db)
        .await
        .expect("child");
        if by_sweep {
            // The callback was missed: the minute sweep settles it from the jobs' records.
            crate::api::actions::goal::sweep(&w.db).await;
        } else {
            crate::api::actions::goal::finished(&w.db, &child).await;
        }
        assert_eq!(
            w.step_state(&plan, 1, 1).await.as_deref(),
            Some("done"),
            "approved work after a Continue settles the step (sweep: {by_sweep})"
        );
        w.advances().await;
        assert!(
            w.step_job(&plan, 1, 2).await.is_some(),
            "step 2 starts (sweep: {by_sweep})"
        );
    }
}

/// #2: a due run skipped while the last round waited (the chat said "nothing new starts until it is; the next run is
/// on its schedule"); a crash requeued that job, the last round finished, and the replay started a round at an
/// unscheduled time. The skip is kept with the occurrence: the replay returns it.
#[tokio::test]
async fn review8_a_skipped_occurrence_stays_skipped_after_a_crash() {
    let Some(w) = world("skipco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let chat = "c-skip";
    let plan = w.started(chat, WEEKLY_ONE).await;
    sqlx::query("update goal_plan_runs set state = 'waiting' where plan_id = $1::uuid and round = 1 and n = 1")
        .bind(&plan).execute(&w.db).await.expect("waiting");
    sqlx::query("update jobs set state = 'done', done_at = now() where company_id = $1::uuid and client_key like 'plan:%:r1:s1'")
        .bind(&w.co).execute(&w.db).await.expect("answered");
    let k = format!("schedule:plan:{plan}:7");
    let j: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input, client_key) values ($1::uuid, 'plan.round', 'queued', $2, $3) returning id::text",
    )
    .bind(&w.co)
    .bind(json!({ "plan": plan, "clientKey": k }))
    .bind(&k)
    .fetch_one(&w.db)
    .await
    .expect("round job");
    w.run(&j).await;
    assert_eq!(w.plan_row(&plan).await.1, 1, "skipped while round 1 waits");
    // A crash before the job's end was recorded: recovery requeues it. Meanwhile finishes.
    sqlx::query("update jobs set state = 'queued', progress = '{}'::jsonb, note = null, done_at = null, lease_owner = null, lease_expires_at = null where id::text = $1")
        .bind(&j).execute(&w.db).await.expect("requeue");
    sqlx::query("update goal_plan_runs set state = 'done', done_at = now() where plan_id = $1::uuid and round = 1")
        .bind(&plan).execute(&w.db).await.expect("done");
    w.run(&j).await;
    assert_eq!(
        w.plan_row(&plan).await.1,
        1,
        "the replayed occurrence stays skipped: no round at an unscheduled time"
    );
    assert!(w.step_job(&plan, 2, 1).await.is_none());
    let skips = w
        .chat_lines(chat)
        .await
        .iter()
        .filter(|l| l.contains("was skipped"))
        .count();
    assert_eq!(skips, 1, "said once");
    // The next scheduled occurrence starts.
    let k2 = format!("schedule:plan:{plan}:8");
    let j2: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input, client_key) values ($1::uuid, 'plan.round', 'queued', $2, $3) returning id::text",
    )
    .bind(&w.co)
    .bind(json!({ "plan": plan, "clientKey": k2 }))
    .bind(&k2)
    .fetch_one(&w.db)
    .await
    .expect("round job 2");
    w.run(&j2).await;
    assert_eq!(w.plan_row(&plan).await.1, 2);
    assert!(w.step_job(&plan, 2, 1).await.is_some());
}

/// #1, sibling: a plan's monthly spend (what its limit pauses on) counted the step's job and work its Approve started,
/// but after a Continue the step's job is the Continue: the stopped answer's cost, and the work the Continue's Approve
/// started, fell out of the total. Spend traces jobs to steps the same way as the step's end.
#[tokio::test]
async fn review8_spend_counts_every_job_of_a_continued_step() {
    let Some(w) = world("contspendco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-cs", TWO_STEPS).await;
    let s1 = w.step_job(&plan, 1, 1).await.expect("step 1");
    sqlx::query("update jobs set state = 'done', done_at = now(), cost_usd = 1.0, progress = coalesce(progress, '{}'::jsonb) || '{\"stopped\": true, \"text\": \"Half\"}' where id::text = $1")
        .bind(&s1).execute(&w.db).await.expect("stop");
    crate::api::actions::goal::finished(&w.db, &s1).await;
    let step_chat = format!("plan-{}-chief", &plan[..8]);
    let (s, r) = post(
        &w.app,
        "chief.ask",
        json!({ "agent": "chief", "ask": "Continue", "chatId": step_chat, "continueFrom": s1 }),
        &w.ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let cont = r["id"].as_str().expect("continue").to_owned();
    sqlx::query("update jobs set state = 'done', done_at = now(), cost_usd = 2.0, progress = coalesce(progress, '{}'::jsonb) || jsonb_build_object('text', 'Needs a yes.', 'approve', jsonb_build_object('state', 'asked', 'kind', 'action', 'title', 'Find 20 people', 'line', 'up to $4', 'callId', $1::text)) where id::text = $1")
        .bind(&cont).execute(&w.db).await.expect("asked");
    crate::api::actions::goal::finished(&w.db, &cont).await;
    sqlx::query("insert into jobs (company_id, kind, state, input, cost_usd) values ($1::uuid, 'search.run', 'running', $2, 4.0)")
        .bind(&w.co)
        .bind(json!({ "askJob": cont }))
        .execute(&w.db)
        .await
        .expect("child");
    let spent = gtm_areas::b::goal_plans::spent_this_month(&w.db, &w.co, &plan)
        .await
        .expect("spent");
    assert!(
        (spent - 7.0).abs() < 1e-9,
        "stopped answer + Continue + its approved work: {spent}"
    );
}

/// #2, sibling: every decision an occurrence comes to is kept. One due while the plan was paused was skipped; replayed
/// after a crash once the plan runs again, it started a round at an unscheduled time.
#[tokio::test]
async fn review8_an_occurrence_skipped_while_paused_stays_skipped() {
    let Some(w) = world("pauseskipco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-ps", WEEKLY_ONE).await;
    sqlx::query(
        "update goal_plan_runs set state = 'done', done_at = now() where plan_id = $1::uuid",
    )
    .bind(&plan)
    .execute(&w.db)
    .await
    .expect("round 1 done");
    sqlx::query("update goal_plans set state = 'paused' where id::text = $1")
        .bind(&plan)
        .execute(&w.db)
        .await
        .expect("pause");
    let k = format!("schedule:plan:{plan}:5");
    let j: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input, client_key) values ($1::uuid, 'plan.round', 'queued', $2, $3) returning id::text",
    )
    .bind(&w.co)
    .bind(json!({ "plan": plan, "clientKey": k }))
    .bind(&k)
    .fetch_one(&w.db)
    .await
    .expect("round job");
    w.run(&j).await;
    assert_eq!(w.plan_row(&plan).await.1, 1);
    // Crash: the job is requeued; the person resumes the plan before it runs again.
    sqlx::query("update jobs set state = 'queued', progress = '{}'::jsonb, note = null, done_at = null, lease_owner = null, lease_expires_at = null where id::text = $1")
        .bind(&j).execute(&w.db).await.expect("requeue");
    sqlx::query("update goal_plans set state = 'running' where id::text = $1")
        .bind(&plan)
        .execute(&w.db)
        .await
        .expect("resume");
    w.run(&j).await;
    assert_eq!(
        w.plan_row(&plan).await.1,
        1,
        "the occurrence due while paused never runs later"
    );
    assert!(w.step_job(&plan, 2, 1).await.is_none());
}

/// Work and plan cards are the company's own records: forgetting a note leaves them as they are, on screen and in the
/// tools that list them (this replaces a test run).
#[tokio::test]
async fn forgetting_leaves_work_and_plans_as_they_are() {
    let Some(w) = world("forgetco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let chat = "c-forget";
    let plan = w.started(chat, TWO_STEPS).await;
    sqlx::query("update goal_plan_runs set note = 'Researched the Tallyspring acquisition talks. Found 12 competitors.' where plan_id = $1::uuid and n = 1")
        .bind(&plan).execute(&w.db).await.expect("note");
    sqlx::query(
        "insert into needs_attention (company_id, id, agent, grp, title, sub) values
           ($1::uuid, 'li-f1', 'linkedin', 'needs', 'LinkedIn post: Tallyspring acquisition announcement', 'Draft'),
           ($1::uuid, 'li-f2', 'linkedin', 'needs', 'LinkedIn post: Spring pricing', 'Draft')",
    )
    .bind(&w.co)
    .execute(&w.db)
    .await
    .expect("work");
    let work = view(&w.app, "frame.work", "", &w.cv).await.to_string();
    assert!(work.contains("Tallyspring"), "{work}");
    sqlx::query("insert into memory_notes (company_id, text, kind, forgotten_at) values ($1::uuid, 'Brightloom is in acquisition talks with Tallyspring', 'fact', now())")
        .bind(&w.co)
        .execute(&w.db)
        .await
        .expect("forgotten");
    let work = view(&w.app, "frame.work", "", &w.cv).await.to_string();
    assert!(work.contains("Tallyspring"), "Work: {work}");
    assert!(work.contains("Spring pricing"), "other items stay: {work}");
    let plans = view(&w.app, "chief.plans", "", &w.cv).await.to_string();
    assert!(plans.contains("Tallyspring"), "plan card: {plans}");
    let g = w.grant(chat).await;
    let r = crate::api::actions::chat_mcp::call(&w.api, &g, "needs", &json!({})).await;
    let t = r.to_string();
    assert!(r["isError"] != json!(true), "{t}");
    assert!(t.contains("Tallyspring"), "the needs tool: {t}");
}

// ---- A test run ----------------------------------------------------------------------------------------

const COSTLY: &str = r#"{"use": "plan_goal", "args": {"goal": "Research then pictures", "title": "Research then pictures", "limit_usd": 0.05,
  "steps": [{"agent": "chief", "what": "Research the market"}, {"agent": "creatives", "what": "Draw this week's 4 pictures", "play": "creatives.ads", "count": 4}]}}"#;

impl W {
    /// Step `n`'s answer ended with `text`, and the plan heard it.
    async fn step_done(&self, plan: &str, n: i32) -> String {
        let j = self.step_job(plan, 1, n).await.expect("step job");
        sqlx::query("update jobs set state = 'done', done_at = now(), progress = coalesce(progress, '{}'::jsonb) || '{\"text\": \"Done.\"}' where id::text = $1")
            .bind(&j)
            .execute(&self.db)
            .await
            .expect("done");
        crate::api::actions::goal::finished(&self.db, &j).await;
        j
    }
    async fn forget_tallyspring(&self) {
        sqlx::query("insert into memory_notes (company_id, text, kind, forgotten_at) values ($1::uuid, 'Brightloom is in acquisition talks with Tallyspring', 'fact', now())")
            .bind(&self.co)
            .execute(&self.db)
            .await
            .expect("forgotten");
    }
}

/// #1: advance read "running", another window's Cancel committed, and the advance still made and queued the next step.
/// The start now locks the plan and checks it in the transaction that hands the step on.
#[tokio::test]
async fn review9_a_cancel_while_a_step_starts_starts_nothing() {
    let Some(w) = world("c9cancel").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-c9-cancel", TWO_STEPS).await;
    w.step_done(&plan, 1).await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("done"));
    // Another window cancels; its transaction holds the plan while the advance runs.
    let mut cancel = w.db.begin().await.expect("tx");
    sqlx::query("update goal_plans set state = 'cancelled' where id::text = $1")
        .bind(&plan)
        .execute(&mut *cancel)
        .await
        .expect("cancel");
    let (api, co, ann, p) = (w.api.clone(), w.co.clone(), w.ann.clone(), plan.clone());
    let adv = tokio::spawn(async move {
        crate::api::actions::goal::advance(&api, &co, &ann, &p, 1, None).await
    });
    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
    cancel.commit().await.expect("commit");
    let said = adv.await.expect("advance");
    assert!(
        w.step_job(&plan, 1, 2).await.is_none(),
        "nothing starts after the cancel: {said:?}"
    );
    assert_eq!(w.step_state(&plan, 1, 2).await, None);
}

/// #1: "start step 2" from the Chief's chat started it while step 1 was still going, and without the monthly limit.
#[tokio::test]
async fn review9_a_named_step_keeps_the_order_and_the_limit() {
    let Some(w) = world("c9order").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let chat = "c-c9-order";
    let plan = w.started(chat, TWO_STEPS).await;
    let g = w.grant(chat).await;
    let r = crate::api::actions::chat_mcp::call(
        &w.api,
        &g,
        "hand_to_agent",
        &json!({ "plan": plan, "step": 2 }),
    )
    .await;
    assert!(
        w.step_job(&plan, 1, 2).await.is_none(),
        "step 2 waits for step 1: {r}"
    );
    assert!(r.to_string().contains("after step 1"), "{r}");
    // A costly step named in chat keeps to the limit: $0.04 more doesn't fit after $0.04 spent of $0.05.
    let chat2 = "c-c9-order-2";
    let plan2 = w.started(chat2, COSTLY).await;
    let s1 = w.step_done(&plan2, 1).await;
    for (id, _, _) in w.queued("plan.advance").await {
        sqlx::query("update jobs set state = 'done' where id::text = $1")
            .bind(&id)
            .execute(&w.db)
            .await
            .expect("skip");
    }
    sqlx::query("insert into jobs (company_id, kind, state, input, cost_usd) values ($1::uuid, 'search.run', 'done', $2, 0.04)")
        .bind(&w.co)
        .bind(json!({ "askJob": s1 }))
        .execute(&w.db)
        .await
        .expect("spent");
    let g2 = w.grant(chat2).await;
    let r = crate::api::actions::chat_mcp::call(
        &w.api,
        &g2,
        "hand_to_agent",
        &json!({ "plan": plan2, "step": 2 }),
    )
    .await;
    assert!(
        w.step_job(&plan2, 1, 2).await.is_none(),
        "past the limit: {r}"
    );
    assert_eq!(w.plan_row(&plan2).await.0, "paused", "{r}");
}

/// #2: stop a step after it proposed a yes, try it again through the Chief, then approve the old card: its work's end
/// marked the retry done and queued the next step while the retry was still running.
#[tokio::test]
async fn review9_an_old_approval_never_settles_a_retry() {
    let Some(w) = world("c9attempt").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let chat = "c-c9-attempt";
    let plan = w.started(chat, TWO_STEPS).await;
    let s1 = w.step_job(&plan, 1, 1).await.expect("step 1");
    sqlx::query("update jobs set state = 'done', done_at = now(), progress = coalesce(progress, '{}'::jsonb) || jsonb_build_object('stopped', true, 'text', 'Half (Stopped)',
        'approve', jsonb_build_object('state', 'asked', 'kind', 'action', 'title', 'Find 20 people', 'line', 'up to $0.40', 'callId', $1::text),
        'pending', jsonb_build_object('name', 'chief.renameChat', 'body', jsonb_build_object('chatId', 'nope', 'title', 'x'))) where id::text = $1")
        .bind(&s1).execute(&w.db).await.expect("stopped with a card");
    sqlx::query("insert into approvals (id, company_id, job_id, title, attended, expires_at) values ($1, $2::uuid, $1::uuid, 'Find 20 people', true, now() + interval '1 day')")
        .bind(&s1).bind(&w.co).execute(&w.db).await.expect("approval");
    crate::api::actions::goal::finished(&w.db, &s1).await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("failed"));
    // Try it again through the Chief.
    let g = w.grant(chat).await;
    let r = crate::api::actions::chat_mcp::call(
        &w.api,
        &g,
        "hand_to_agent",
        &json!({ "plan": plan, "step": 1 }),
    )
    .await;
    let retry: Option<String> = sqlx::query_scalar(
        "select id::text from jobs where company_id = $1::uuid and client_key = $2",
    )
    .bind(&w.co)
    .bind(format!("plan:{plan}:r1:s1:t1"))
    .fetch_optional(&w.db)
    .await
    .expect("retry");
    assert!(retry.is_some(), "the retry started: {r}");
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("running"));
    // The old card is no longer current: its yes is refused and says so.
    let (s, r) = post(&w.app, "chief.runCall", json!({ "callId": s1 }), &w.ca).await;
    assert_ne!(s, StatusCode::OK, "the old card can't run: {r}");
    assert!(r.to_string().contains("No longer current"), "{r}");
    let st: String = sqlx::query_scalar("select state from approvals where id = $1")
        .bind(&s1)
        .fetch_one(&w.db)
        .await
        .expect("state");
    assert_eq!(st, "superseded");
    assert_eq!(w.progress(&s1).await["approve"]["state"], "superseded");
    // Work an older yes started ends: the retry is untouched and nothing moves on.
    let child: String = sqlx::query_scalar("insert into jobs (company_id, kind, state, input, note, done_at) values ($1::uuid, 'search.run', 'done', $2, 'Found 20 people', now()) returning id::text")
        .bind(&w.co)
        .bind(json!({ "askJob": s1 }))
        .fetch_one(&w.db)
        .await
        .expect("child");
    crate::api::actions::goal::finished(&w.db, &child).await;
    assert_eq!(
        w.step_state(&plan, 1, 1).await.as_deref(),
        Some("running"),
        "the retry is still going"
    );
    assert!(
        w.queued("plan.advance").await.is_empty(),
        "step 2 waits for the retry"
    );
}

/// #3: pictures and videos charge through their ad job, and creatives.make itself ends at $0, so a plan's monthly
/// limit never counted them.
#[tokio::test]
async fn review9_pictures_and_videos_count_toward_the_monthly_limit() {
    let Some(w) = world("c9spend").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-c9-spend", COSTLY).await;
    let s1 = w.step_job(&plan, 1, 1).await.expect("step 1");
    // Step 1's yes made pictures with credits: no cost on the job, the charges are the ad job's (two settled at
    // $0.01, one held for 1 credit, one given back).
    sqlx::query("insert into jobs (company_id, kind, state, input, progress, cost_usd) values ($1::uuid, 'creatives.make', 'done', $2, $3, 0)")
        .bind(&w.co)
        .bind(json!({ "askJob": s1, "pay": "credits", "estUsd": 0.04 }))
        .bind(json!({ "adJob": "ad-c9" }))
        .execute(&w.db)
        .await
        .expect("creatives job");
    sqlx::query(
        "insert into ledger (company_id, agent, action_key, credits, usd_cost, ref, status) values
           ($1::uuid, 'creatives', 'creatives.ad_image', 1, 0.01, 'ad:ad-c9:0', 'settled'),
           ($1::uuid, 'creatives', 'creatives.ad_image', 1, 0.01, 'ad:ad-c9:1', 'settled'),
           ($1::uuid, 'creatives', 'creatives.ad_image', 1, 0, 'ad:ad-c9:2', 'reserved'),
           ($1::uuid, 'creatives', 'creatives.ad_image', 1, 0, 'ad:ad-c9:3', 'refunded')",
    )
    .bind(&w.co)
    .execute(&w.db)
    .await
    .expect("charges");
    // And a video on the person's own key (charged there, not in the ledger): its listed price.
    sqlx::query("insert into jobs (company_id, kind, state, input, progress, cost_usd) values ($1::uuid, 'creatives.make', 'done', $2, $3, 0)")
        .bind(&w.co)
        .bind(json!({ "askJob": s1, "pay": "fal", "estUsd": 0.2 }))
        .bind(json!({ "adJob": "ad-own" }))
        .execute(&w.db)
        .await
        .expect("own key job");
    let spent = gtm_areas::b::goal_plans::spent_this_month(&w.db, &w.co, &plan)
        .await
        .expect("spent");
    assert!((spent - 0.23).abs() < 1e-6, "{spent}");
    // So the pictures step ($0.04) no longer fits the $0.05 limit: the plan pauses before it.
    w.step_done(&plan, 1).await;
    w.advances().await;
    assert!(
        w.step_job(&plan, 1, 2).await.is_none(),
        "paused before step 2"
    );
    assert_eq!(w.plan_row(&plan).await.0, "paused");
}

/// #3: every charge keeps the job it was made for (a job's run, a chat tool's answer, an approved action), so a plan
/// counts what its steps' tools charged.
#[tokio::test]
async fn review9_every_charge_keeps_its_job() {
    let Some(w) = world("c9ledger").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-c9-ledger", TWO_STEPS).await;
    let s1 = w.step_job(&plan, 1, 1).await.expect("step 1");
    // Room for the charge: a charge for a plan with a $0 limit is refused before it is made.
    sqlx::query("update goal_plans set limit_usd = 1 where id::text = $1")
        .bind(&plan)
        .execute(&w.db)
        .await
        .expect("limit");
    let held = gtm_engine::ledger::for_job(
        &s1,
        gtm_engine::ledger::reserve(
            &w.db,
            gtm_engine::ledger::Reserve {
                company: &w.co,
                user: &w.ann,
                agent: "search",
                action_key: "search.lookup",
                units: 1.0,
                reference: "c9",
                credits: Some(7.0),
                why: "asked",
            },
            gtm_engine::ledger::Credits::default(),
        ),
    )
    .await
    .expect("reserve");
    let job: Option<String> = sqlx::query_scalar("select job_id::text from ledger where id = $1")
        .bind(held.id)
        .fetch_one(&w.db)
        .await
        .expect("row");
    assert_eq!(job.as_deref(), Some(s1.as_str()));
    let spent = gtm_areas::b::goal_plans::spent_this_month(&w.db, &w.co, &plan)
        .await
        .expect("spent");
    assert!((spent - 0.07).abs() < 1e-6, "{spent}");
}

/// #4: the approval's end (expired, declined) committed before its answer's card changed; after a crash between them
/// the card kept asking and the plan waited for good. An added tool's call left running had no recovery at all.
#[tokio::test]
async fn review9_a_crash_between_an_approval_and_its_card_is_mended() {
    let Some(w) = world("c9mend").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    for (i, decided) in ["expired", "denied"].iter().enumerate() {
        let plan = w.started(&format!("c-c9-mend-{i}"), TWO_STEPS).await;
        let s = waiting_step(&w, &plan, "action").await;
        sqlx::query("insert into approvals (id, company_id, job_id, title, attended, expires_at, state, answered_at) values ($1, $2::uuid, $1::uuid, 'Find 20 people', true, now() - interval '1 minute', $3, now())")
            .bind(&s).bind(&w.co).bind(decided).execute(&w.db).await.expect("approval");
        crate::api::actions::runs::sweep(&w.db, false)
            .await
            .expect("sweep");
        crate::api::actions::goal::sweep(&w.db).await;
        assert_eq!(
            w.step_state(&plan, 1, 1).await.as_deref(),
            Some("done"),
            "{decided}: the card follows its approval, and the plan carries on"
        );
        assert_ne!(w.progress(&s).await["approve"]["state"], "asked");
    }
    // An added tool's call the app stopped in the middle of: it may have run there. The step stops and says so; the
    // call is never run again by itself.
    let plan = w.started("c-c9-mend-tool", TWO_STEPS).await;
    let s = waiting_step(&w, &plan, "tool").await;
    let call: String = sqlx::query_scalar(
        "insert into added_tool_calls (company_id, server_name, tool, agent, kind, state, ask_id, created_at) values ($1::uuid, 'Acme', 'create_ticket', 'chief', 'change', 'running', $2, now() - interval '1 hour') returning id::text",
    )
    .bind(&w.co)
    .bind(&s)
    .fetch_one(&w.db)
    .await
    .expect("call");
    crate::api::actions::runs::sweep(&w.db, false)
        .await
        .expect("sweep");
    let st: String = sqlx::query_scalar("select state from added_tool_calls where id::text = $1")
        .bind(&call)
        .fetch_one(&w.db)
        .await
        .expect("call state");
    assert_eq!(st, "unknown");
    assert_eq!(w.progress(&s).await["approve"]["state"], "unknown");
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("failed"));
    assert!(w.step_job(&plan, 1, 2).await.is_none());
}

/// A plan's step and a scheduled ask run as the person wrote them. One that says something they asked to forget is asked
/// about once: a yes runs it word for word and is remembered, a no is remembered too (this replaces
/// a test run; which cut the words silently).
#[tokio::test]
async fn kept_words_that_say_a_forgotten_fact_are_asked_about_once() {
    let Some(w) = world("c9prompt").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    const SECRET: &str = r#"{"use": "plan_goal", "args": {"goal": "Prepare partners for the spring", "title": "Partner prep",
      "steps": [{"agent": "chief", "what": "Research what the Tallyspring acquisition talks mean for partners"}, {"agent": "linkedin", "what": "Draft the partner post for Boston"}]}}"#;
    let plan = w.started("c-c9-prompt", SECRET).await;
    let s1 = w.step_job(&plan, 1, 1).await.expect("step 1 queued");
    w.forget_tallyspring().await;
    let seen_before = script::seen(&w.co).len();
    let p = w.run(&s1).await;
    assert_eq!(
        script::seen(&w.co).len(),
        seen_before,
        "the AI waits for the answer"
    );
    assert_eq!(p["approve"]["state"], "asked", "{p}");
    assert!(
        p["text"]
            .as_str()
            .is_some_and(|t| t.contains("Tallyspring acquisition talks")),
        "the question quotes the words: {p}"
    );
    crate::api::actions::goal::finished(&w.db, &s1).await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("waiting"));
    // Yes: the same words, whole.
    let (s, r) = post(&w.app, "chief.runCall", json!({ "callId": s1 }), &w.ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let again = r["jobId"]
        .as_str()
        .unwrap_or_else(|| panic!("{r}"))
        .to_owned();
    script::set(&w.co, &[r#"{"answer": "Research done."}"#]);
    let p = w.run(&again).await;
    assert_eq!(p["text"], "Research done.", "{p}");
    let seen = script::seen(&w.co);
    let (_, prompt) = seen.last().expect("asked");
    assert!(
        prompt.contains("Research what the Tallyspring acquisition talks mean for partners"),
        "word for word: {prompt}"
    );
    crate::api::actions::goal::finished(&w.db, &again).await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("done"));
    // The next step says nothing forgotten: it just runs.
    w.advances().await;
    let s2 = w.step_job(&plan, 1, 2).await.expect("step 2");
    script::set(&w.co, &[r#"{"answer": "Drafted."}"#]);
    let p = w.run(&s2).await;
    assert_eq!(p["text"], "Drafted.", "{p}");

    // A task on a schedule: asked the first time, a no is remembered, and it's never cut.
    let task = |ask: &'static str| {
        let w = &w;
        async move {
            let task: String = sqlx::query_scalar("insert into jobs (company_id, kind, state, input) values ($1::uuid, 'plan.task', 'queued', $2) returning id::text")
                .bind(&w.co)
                .bind(json!({ "agent": "linkedin", "ask": ask, "userId": w.ann }))
                .fetch_one(&w.db)
                .await
                .expect("task");
            w.run(&task).await;
            let (id, ask): (String, String) = sqlx::query_as(
                "select id::text, input->>'ask' from jobs where company_id = $1::uuid and client_key like 'task:%' order by created_at desc limit 1",
            )
            .bind(&w.co)
            .fetch_one(&w.db)
            .await
            .expect("handed");
            (id, ask)
        }
    };
    const ASK: &str = "Post about our acquisition talks with Tallyspring. Keep it short.";
    let (id, ask) = task(ASK).await;
    assert!(ask.contains(ASK), "handed on whole: {ask}");
    let p = w.run(&id).await;
    assert_eq!(p["approve"]["state"], "asked", "{p}");
    let (id2, _) = task(ASK).await;
    let p = w.run(&id2).await;
    assert!(p.get("approve").is_none(), "not asked twice: {p}");
    assert!(
        p["text"]
            .as_str()
            .is_some_and(|t| t.contains("waiting for your answer")),
        "{p}"
    );
    let (s, r) = post(&w.app, "chief.declineCall", json!({ "callId": id }), &w.ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let (id3, _) = task(ASK).await;
    let p = w.run(&id3).await;
    assert!(p.get("approve").is_none(), "a no is remembered: {p}");
    assert!(
        p["text"].as_str().is_some_and(|t| t.starts_with("Not run")),
        "{p}"
    );
    // Words that only share a name run.
    let (id4, _) = task("Post about Tallyspring's new report.").await;
    script::set(&w.co, &[r#"{"answer": "Posted."}"#]);
    let p = w.run(&id4).await;
    assert_eq!(p["text"], "Posted.", "{p}");
}

/// Schedules and drafts are the company's own records: shown as saved after a forget (this replaces
/// a test run).
#[tokio::test]
async fn forgetting_leaves_schedules_and_drafts_as_they_are() {
    let Some(w) = world("c9display").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    sqlx::query("insert into agent_schedules (company_id, id, agent, name, job, input, frequency, weekday, time, enabled, note) values
        ($1::uuid, 'task:c9', 'linkedin', 'Tallyspring acquisition weekly post', 'plan.task', $2, 'weekly', 1, '09:00', true, 'Asked in chat: a weekly post on the Tallyspring acquisition talks')")
        .bind(&w.co)
        .bind(json!({ "agent": "linkedin", "ask": "a weekly post about Tallyspring" }))
        .execute(&w.db)
        .await
        .expect("schedule");
    let now = chrono::Utc::now();
    gtm_areas::b::records::put(
        &w.db,
        &w.co,
        "chief",
        "frame.DRAFT",
        &[gtm_areas::b::records::Rec {
            key: "d-c9".into(),
            doc: json!({ "value": { "id": "d-c9", "agent": "linkedin", "kind": "post", "title": "Tallyspring acquisition memo", "body": "Our view on the Tallyspring talks.", "at": now.to_rfc3339(), "by": "ann" } }),
            sort: -(now.timestamp() as i32),
        }],
        false,
    )
    .await
    .expect("draft");
    let before = view(&w.app, "frame.schedules", "", &w.ca).await.to_string();
    assert!(before.contains("Tallyspring"), "{before}");
    w.forget_tallyspring().await;
    for id in ["frame.schedules", "chief.drafts"] {
        let v = view(&w.app, id, "", &w.ca).await.to_string();
        assert!(v.contains("Tallyspring"), "{id}: {v}");
    }
    let open = view(&w.app, "chief.drafts", "?id=d-c9", &w.ca)
        .await
        .to_string();
    assert!(open.contains("Tallyspring"), "{open}");
}

/// #1 (the class): Continue in a step's own chat is a start too. It carried a cancelled plan's step on; now it is
/// checked on the locked plan in the transaction that queues it, and the step shows as going again at once.
#[tokio::test]
async fn review9_a_continue_only_carries_on_a_running_plan() {
    let Some(w) = world("c9cont").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let mut plans = vec![];
    for (i, cancel) in [true, false].iter().enumerate() {
        let chat = format!("c-c9-cont-{i}");
        let plan = w.started(&chat, TWO_STEPS).await;
        let s1 = w.step_job(&plan, 1, 1).await.expect("step 1");
        sqlx::query("update jobs set state = 'done', done_at = now(), note = 'Stopped', progress = coalesce(progress, '{}'::jsonb) || '{\"stopped\": true, \"text\": \"Half\\n\\n(Stopped)\"}' where id::text = $1")
            .bind(&s1).execute(&w.db).await.expect("stop");
        crate::api::actions::goal::finished(&w.db, &s1).await;
        if *cancel {
            sqlx::query("update goal_plans set state = 'cancelled' where id::text = $1")
                .bind(&plan)
                .execute(&w.db)
                .await
                .expect("cancel");
        }
        let step_chat = format!("plan-{}-chief", &plan[..8]);
        let (s, r) = post(
            &w.app,
            "chief.ask",
            json!({ "agent": "chief", "ask": "Continue", "chatId": step_chat, "continueFrom": s1 }),
            &w.ca,
        )
        .await;
        plans.push((plan, s, r));
    }
    let (_, s, r) = &plans[0];
    assert_eq!(
        *s,
        StatusCode::BAD_REQUEST,
        "a cancelled plan's step doesn't carry on: {r}"
    );
    assert!(r.to_string().contains("cancelled"), "{r}");
    let (plan, s, r) = &plans[1];
    assert_eq!(*s, StatusCode::OK, "{r}");
    assert_eq!(
        w.step_state(plan, 1, 1).await.as_deref(),
        Some("running"),
        "the step is going again with the Continue"
    );
}

// ---- A test run ---------------------------------------------------------------------------------------

impl W {
    /// Step 1's answer proposes `tool` through MCP (its real card, as the person's Claude Code would get it), then
    /// ends waiting for the yes. Its id.
    async fn step_card(&self, plan: &str, tool: &str, args: Value) -> String {
        let s1 = self.step_job(plan, 1, 1).await.expect("step 1");
        sqlx::query("update jobs set state = 'running', attempts = 1, started_at = now(), lease_owner = 'boot-1', lease_fence = 1, lease_expires_at = now() + interval '5 minutes' where id::text = $1")
            .bind(&s1)
            .execute(&self.db)
            .await
            .expect("running");
        let g = self.grant_for(&s1);
        let r = crate::api::actions::chat_mcp::call(&self.api, &g, tool, &args).await;
        assert!(
            self.progress(&s1).await["pending"].is_object(),
            "{tool} made a card: {r}"
        );
        sqlx::query("update jobs set state = 'done', done_at = now(), lease_expires_at = null where id::text = $1")
            .bind(&s1)
            .execute(&self.db)
            .await
            .expect("done");
        crate::api::actions::goal::finished(&self.db, &s1).await;
        assert_eq!(w_state(self, plan).await.as_deref(), Some("waiting"));
        s1
    }
    /// A grant for an answer running now (fence 1).
    fn grant_for(&self, job: &str) -> crate::api::actions::chat_mcp::Grant {
        crate::api::actions::chat_mcp::Grant {
            company: self.co.clone(),
            user: self.ann.clone(),
            agent: "chief".into(),
            agent_name: "Chief of staff".into(),
            ask: "do it".into(),
            ask_job: job.to_owned(),
            asked: std::sync::Mutex::new(None),
            fence: Some(1),
            replay_root: job.to_owned(),
        }
    }
}

async fn w_state(w: &W, plan: &str) -> Option<String> {
    w.step_state(plan, 1, 1).await
}

/// The args each paid tool is called with in the price test.
fn paid_args(tool: &str) -> Value {
    match tool {
        "outbound_find_people" => json!({ "who": "Heads of RevOps at fintechs", "how_many": 25 }),
        "search_keyword_research" => json!({ "seed": "contract software" }),
        "search_rank_check" | "search_ai_answers" | "pr_find_ideas" | "ads_brand_check" => {
            json!({})
        }
        "pr_find_journalists" => json!({ "topic": "contract software" }),
        "run_schedule" => json!({ "name": "weekly research" }),
        "search_write" => json!({ "title": "contract lifecycle software" }),
        "make_image" => {
            json!({ "kind": "ad", "about": "Contracts in minutes", "headline": "Contracts in minutes", "size": "square", "versions": 2 })
        }
        "make_video" => {
            json!({ "kind": "ad", "about": "Contracts in minutes", "headline": "Contracts in minutes", "size": "square", "versions": 1 })
        }
        _ => Value::Null,
    }
}

/// #1 (the class): every paid card carries a structured price. Walks the registry of paid tools: each one's real card
/// (through MCP) has `estUsd`, and every paid action is proposed by one of them.
#[tokio::test]
async fn review10_every_paid_card_carries_its_price() {
    use crate::api::actions::chat_tools::{PAID_ACTIONS, PAID_TOOLS, is_paid, price_of};
    let Some(w) = world("c10price").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    w.api
        .gads
        .put_key(&w.co, "fal", "fal-test-key-0123456789abcdef")
        .await
        .expect("key");
    sqlx::query("insert into agent_schedules (company_id, id, agent, name, job, input, frequency, weekday, time, enabled, price) values
        ($1::uuid, 'r10', 'search', 'Weekly research', 'search.keywordResearch', '{}', 'weekly', 1, '09:00', true, '$0.40 a run')")
        .bind(&w.co)
        .execute(&w.db)
        .await
        .expect("schedule");
    let mut proposed = vec![];
    for (i, tool) in PAID_TOOLS.iter().enumerate() {
        if *tool == "outbound_find_people" {
            script::set(
                &w.co,
                &[r#"{"titles": ["Head of RevOps"], "keywords": ["fintech"]}"#],
            );
        }
        let g = w.grant(&format!("c-r10-price-{i}")).await;
        let r = crate::api::actions::chat_mcp::call(&w.api, &g, tool, &paid_args(tool)).await;
        let pending = w.progress(&g.ask_job).await["pending"].clone();
        assert!(pending.is_object(), "{tool} made no card: {r}");
        assert!(is_paid(&pending), "{tool}: {pending}");
        assert!(
            price_of(&pending).is_some(),
            "{tool} has no price: {pending}"
        );
        proposed.push(pending["name"].as_str().unwrap_or("").to_owned());
    }
    for a in PAID_ACTIONS {
        assert!(
            proposed.iter().any(|p| p == a),
            "no tool proposes {a}: {proposed:?}"
        );
    }
}

/// #1: a paid card's price was only in its words, so a plan's yes checked $0 against the limit and the paid work
/// started past it; the price is now held from the yes (a second yes sees it) and checked again when the work starts.
#[tokio::test]
async fn review10_a_paid_yes_keeps_to_the_plan_limit() {
    let Some(w) = world("c10limit").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    // $0.02 left of $0.05: keyword research (up to $0.05) is refused at the yes.
    let plan = w.started("c-r10-limit", COSTLY).await;
    let s1 = w
        .step_card(
            &plan,
            "search_keyword_research",
            json!({ "seed": "contract software" }),
        )
        .await;
    sqlx::query("insert into jobs (company_id, kind, state, input, cost_usd, done_at) values ($1::uuid, 'search.run', 'done', $2, 0.03, now())")
        .bind(&w.co)
        .bind(json!({ "askJob": s1 }))
        .execute(&w.db)
        .await
        .expect("spent");
    let (s, r) = post(&w.app, "chief.runCall", json!({ "callId": s1 }), &w.ca).await;
    assert_ne!(s, StatusCode::OK, "past the limit: {r}");
    assert!(r.to_string().contains("limit"), "{r}");
    assert!(
        w.queued("search.keywordResearch").await.is_empty(),
        "nothing started"
    );

    // A plan with room: the yes passes, and its price is held while the work waits (nothing charged yet).
    let plan2 = w.started("c-r10-limit-2", COSTLY).await;
    let s2 = w
        .step_card(
            &plan2,
            "search_keyword_research",
            json!({ "seed": "clause library" }),
        )
        .await;
    let (s, r) = post(&w.app, "chief.runCall", json!({ "callId": s2 }), &w.ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let spent = gtm_areas::b::goal_plans::spent_this_month(&w.db, &w.co, &plan2)
        .await
        .expect("spent");
    assert!(
        (spent - 0.05).abs() < 1e-6,
        "the yes's price is held: {spent}"
    );
    // The limit lowered before the work starts: it doesn't run.
    sqlx::query("update goal_plans set limit_usd = 0.04 where id::text = $1")
        .bind(&plan2)
        .execute(&w.db)
        .await
        .expect("lower");
    let job = r["jobId"].as_str().expect("job").to_owned();
    crate::api::actions::runner::run_job(&w.api, &job)
        .await
        .expect("run");
    let (st, err): (String, Option<String>) =
        sqlx::query_as("select state, error from jobs where id::text = $1")
            .bind(&job)
            .fetch_one(&w.db)
            .await
            .expect("job");
    assert_eq!(st, "failed", "{err:?}");
    assert!(err.unwrap_or_default().contains("limit"));

    // A paid card without a price (made before prices were kept) is refused, never approved as free.
    let plan3 = w.started("c-r10-limit-3", COSTLY).await;
    let s3 = w
        .step_card(
            &plan3,
            "search_keyword_research",
            json!({ "seed": "redlines" }),
        )
        .await;
    sqlx::query("update jobs set progress = progress #- '{pending,estUsd}' where id::text = $1")
        .bind(&s3)
        .execute(&w.db)
        .await
        .expect("unpriced");
    let (s, r) = post(&w.app, "chief.runCall", json!({ "callId": s3 }), &w.ca).await;
    assert_ne!(s, StatusCode::OK, "{r}");
    assert!(r.to_string().contains("doesn't say what it costs"), "{r}");
}

/// #2: plan spend first dropped every job created before this month, so a December job charged in January never
/// counted in January. Charges now count by when they were charged; holds still open always count.
#[tokio::test]
async fn review10_charges_count_by_when_they_were_charged() {
    let Some(w) = world("c10month").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-r10-month", COSTLY).await;
    let s1 = w.step_job(&plan, 1, 1).await.expect("step 1");
    let last_month = "date_trunc('month', now()) - interval '2 days'";
    // Made last month, charged this month ($0.02) and last month ($0.05, not this month's), plus a hold still open.
    let old: String = sqlx::query_scalar(&format!(
        "insert into jobs (company_id, kind, state, input, created_at) values ($1::uuid, 'creatives.make', 'running', $2, {last_month}) returning id::text"
    ))
    .bind(&w.co)
    .bind(json!({ "askJob": s1, "pay": "credits" }))
    .fetch_one(&w.db)
    .await
    .expect("old job");
    sqlx::query(&format!(
        "insert into ledger (company_id, agent, action_key, credits, usd_cost, status, job_id, at) values
           ($1::uuid, 'creatives', 'creatives.ad_image', 2, 0.02, 'settled', $2::uuid, now()),
           ($1::uuid, 'creatives', 'creatives.ad_image', 5, 0.05, 'settled', $2::uuid, {last_month}),
           ($1::uuid, 'creatives', 'creatives.ad_image', 1, 0, 'reserved', $2::uuid, {last_month})"
    ))
    .bind(&w.co)
    .bind(&old)
    .execute(&w.db)
    .await
    .expect("charges");
    let spent = gtm_areas::b::goal_plans::spent_this_month(&w.db, &w.co, &plan)
        .await
        .expect("spent");
    assert!((spent - 0.03).abs() < 1e-6, "{spent}");
}

/// #4: approving research on topic B while research on topic A ran returned A's job; B never ran and B's step was
/// marked done. Different work now queues on its own; the same work is accepted explicitly and the step waits for it.
#[tokio::test]
async fn review10_only_identical_work_is_shared() {
    let Some(w) = world("c10dedupe").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let (a, _) = gtm_areas::b::jobs::enqueue(
        &w.db,
        &w.co,
        "search.keywordResearch",
        &json!({ "seed": "topic a" }),
        gtm_areas::b::jobs::Opts::default(),
    )
    .await
    .expect("a");
    // Different work: its own job, and the step waits for it.
    let plan = w.started("c-r10-dedupe", COSTLY).await;
    let s1 = w
        .step_card(
            &plan,
            "search_keyword_research",
            json!({ "seed": "topic b" }),
        )
        .await;
    let (s, r) = post(&w.app, "chief.runCall", json!({ "callId": s1 }), &w.ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let b = r["jobId"].as_str().expect("job").to_owned();
    assert_ne!(b, a, "topic b got its own job");
    assert_eq!(
        w.step_state(&plan, 1, 1).await.as_deref(),
        Some("waiting"),
        "not done before its work"
    );
    // A's end settles nothing of B's step; B's end does.
    sqlx::query("update jobs set state = 'done', done_at = now() where id::text = $1")
        .bind(&a)
        .execute(&w.db)
        .await
        .expect("a done");
    crate::api::actions::goal::finished(&w.db, &a).await;
    assert_ne!(w.step_state(&plan, 1, 1).await.as_deref(), Some("done"));
    sqlx::query("update jobs set state = 'done', done_at = now(), note = 'Found 40 keywords' where id::text = $1")
        .bind(&b)
        .execute(&w.db)
        .await
        .expect("b done");
    crate::api::actions::goal::finished(&w.db, &b).await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("done"));

    // The same work already going (another chat's): accepted, and the step waits for that job's end.
    let (c, _) = gtm_areas::b::jobs::enqueue(
        &w.db,
        &w.co,
        "search.keywordResearch",
        &json!({ "seed": "topic c" }),
        gtm_areas::b::jobs::Opts::default(),
    )
    .await
    .expect("c");
    let plan2 = w.started("c-r10-dedupe-2", COSTLY).await;
    let s2 = w
        .step_card(
            &plan2,
            "search_keyword_research",
            json!({ "seed": "topic c" }),
        )
        .await;
    let (s, r) = post(&w.app, "chief.runCall", json!({ "callId": s2 }), &w.ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(r["jobId"].as_str(), Some(c.as_str()), "the same work");
    assert_eq!(w.progress(&s2).await["approve"]["jobId"], json!(c));
    assert_ne!(
        w.step_state(&plan2, 1, 1).await.as_deref(),
        Some("done"),
        "not done while the shared work runs"
    );
    sqlx::query("update jobs set state = 'done', done_at = now(), note = 'Found 12 keywords' where id::text = $1")
        .bind(&c)
        .execute(&w.db)
        .await
        .expect("c done");
    crate::api::actions::goal::finished(&w.db, &c).await;
    assert_eq!(w.step_state(&plan2, 1, 1).await.as_deref(), Some("done"));
}

/// #5: the writing step settled when the brief finished, before its draft (queued by the brief) existed. The draft now
/// carries the brief (`after`) and the step settles at the draft's end, failed if it fails.
#[tokio::test]
async fn review10_a_writing_step_settles_with_its_draft() {
    let Some(w) = world("c10chain").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-r10-chain", COSTLY).await;
    let s1 = w
        .step_card(
            &plan,
            "search_write",
            json!({ "title": "contract lifecycle software" }),
        )
        .await;
    let (s, r) = post(&w.app, "chief.runCall", json!({ "callId": s1 }), &w.ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let brief = r["jobId"].as_str().expect("brief").to_owned();
    // The brief ends as its runner ends it (search_jobs.rs `brief`, which needs a data key to run here): it queues the
    // page's draft, handed on from it, then finishes.
    let page: String = sqlx::query_scalar("select input->>'id' from jobs where id::text = $1")
        .bind(&brief)
        .fetch_one(&w.db)
        .await
        .expect("page");
    sqlx::query("insert into jobs (company_id, kind, state, input) values ($1::uuid, 'search.draft', 'queued', $2)")
        .bind(&w.co)
        .bind(json!({ "id": page, "after": brief }))
        .execute(&w.db)
        .await
        .expect("draft");
    sqlx::query("update jobs set state = 'done', done_at = now(), note = 'Brief for the page' where id::text = $1")
        .bind(&brief)
        .execute(&w.db)
        .await
        .expect("brief done");
    crate::api::actions::goal::finished(&w.db, &brief).await;
    let draft = w.queued("search.draft").await;
    assert_ne!(
        w.step_state(&plan, 1, 1).await.as_deref(),
        Some("done"),
        "the article isn't written yet"
    );
    assert!(w.step_job(&plan, 1, 2).await.is_none(), "step 2 waits");
    assert!(
        w.queued("plan.advance").await.is_empty(),
        "nothing moves on"
    );
    // The draft fails: the step stops there.
    sqlx::query("update jobs set state = 'failed', done_at = now(), error = 'The writer stopped' where id::text = $1")
        .bind(&draft[0].0)
        .execute(&w.db)
        .await
        .expect("draft failed");
    crate::api::actions::goal::finished(&w.db, &draft[0].0).await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("failed"));
}

/// #6: an added tool's Approve card never expired, so a plan waiting on it waited for good. It now expires with its
/// card in one statement, the plan hears it, and a yes after its time is refused.
#[tokio::test]
async fn review10_added_tool_cards_expire() {
    let Some(w) = world("c10expire").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-r10-expire", TWO_STEPS).await;
    let s = waiting_step(&w, &plan, "tool").await;
    let call: String = sqlx::query_scalar(
        "insert into added_tool_calls (company_id, server_name, tool, agent, kind, state, ask_id, created_at, expires_at)
         values ($1::uuid, 'Acme', 'create_ticket', 'chief', 'change', 'asked', $2, now() - interval '25 hours', now() - interval '1 hour') returning id::text",
    )
    .bind(&w.co)
    .bind(&s)
    .fetch_one(&w.db)
    .await
    .expect("call");
    // A yes after its time: refused, nothing runs.
    let (st, r) = post(&w.app, "tools.runCall", json!({ "callId": call }), &w.ca).await;
    assert_ne!(st, StatusCode::OK, "{r}");
    assert!(r.to_string().contains("Nobody answered in 30 days"), "{r}");
    crate::api::actions::runs::sweep(&w.db, false)
        .await
        .expect("sweep");
    let state: String =
        sqlx::query_scalar("select state from added_tool_calls where id::text = $1")
            .bind(&call)
            .fetch_one(&w.db)
            .await
            .expect("state");
    assert_eq!(state, "expired");
    assert_eq!(w.progress(&s).await["approve"]["state"], "expired");
    assert_eq!(
        w.step_state(&plan, 1, 1).await.as_deref(),
        Some("done"),
        "the plan carries on"
    );
}

/// #7: an added tool's yes checked the plan, released it, then claimed the call: a Stop committing between ran the
/// call after the plan was cancelled. The check and the claim are now one transaction holding the plan's row.
#[tokio::test]
async fn review10_added_tool_yes_claims_under_the_plan_lock() {
    let Some(w) = world("c10claim").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-r10-claim", TWO_STEPS).await;
    let s = waiting_step(&w, &plan, "tool").await;
    let call: String = sqlx::query_scalar(
        "insert into added_tool_calls (company_id, server_name, tool, agent, kind, state, ask_id)
         values ($1::uuid, 'Acme', 'create_ticket', 'chief', 'change', 'asked', $2) returning id::text",
    )
    .bind(&w.co)
    .bind(&s)
    .fetch_one(&w.db)
    .await
    .expect("call");
    // Hold the call's row so the yes stops between its check and its claim.
    let mut hold = w.db.begin().await.expect("tx");
    sqlx::query("select 1 from added_tool_calls where id::text = $1 for update")
        .bind(&call)
        .execute(&mut *hold)
        .await
        .expect("hold");
    let (app, ca, c2) = (w.app.clone(), w.ca.clone(), call.clone());
    let yes =
        tokio::spawn(
            async move { post(&app, "tools.runCall", json!({ "callId": c2 }), &ca).await },
        );
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    // Another window stops the plan meanwhile (stamped when its update really runs).
    let (db, p) = (w.db.clone(), plan.clone());
    let cancel = tokio::spawn(async move {
        sqlx::query("update goal_plans set state = 'cancelled', updated_at = clock_timestamp() where id::text = $1")
            .bind(&p)
            .execute(&db)
            .await
            .expect("cancel");
    });
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    // Did the Stop commit while the yes was between its check and its claim?
    let cancelled_first = cancel.is_finished();
    hold.commit().await.expect("release");
    let (st, r) = yes.await.expect("yes");
    cancel.await.expect("cancel");
    let state: String =
        sqlx::query_scalar("select state from added_tool_calls where id::text = $1")
            .bind(&call)
            .fetch_one(&w.db)
            .await
            .expect("call");
    assert!(
        !(cancelled_first && state != "asked"),
        "the call was claimed after the plan's cancel committed: {state} {st} {r}"
    );
}

// ---- One work graph ------------------------------------------------------------------------------

impl W {
    /// A charge of `credits` made for `job` (as a job's run, a tool call or an approved action makes it).
    async fn charge(&self, job: &str, credits: f64) -> Result<String, String> {
        gtm_engine::ledger::for_job(
            job,
            gtm_engine::ledger::reserve(
                &self.db,
                gtm_engine::ledger::Reserve {
                    company: &self.co,
                    user: &self.ann,
                    agent: "search",
                    action_key: "search.lookup",
                    units: 1.0,
                    reference: "r11",
                    credits: Some(credits),
                    why: "asked",
                },
                gtm_engine::ledger::Credits::default(),
            ),
        )
        .await
        .map(|r| r.id.to_string())
        .map_err(|e| e.to_string())
    }
    /// `f` run as job `id`'s own run (what it queues is handed on from it).
    async fn as_run<F: std::future::Future>(&self, id: &str, f: F) -> F::Output {
        let run = gtm_areas::b::runs::Run {
            id: id.to_owned(),
            started: std::time::Instant::now(),
            cap: gtm_areas::b::runs::WORK_CAP,
            chat: false,
            events: gtm_areas::b::runs::Events::open(&self.db, id).await,
            fence: None,
        };
        gtm_areas::b::runs::within(run, f).await
    }
    async fn job_state(&self, id: &str) -> String {
        sqlx::query_scalar("select state from jobs where id::text = $1")
            .bind(id)
            .fetch_one(&self.db)
            .await
            .expect("state")
    }
}

/// #1: a rank check card priced the one keyword tracked then; 100 imported before the yes would all have been checked,
/// and every charge after the first ran with no ceiling. The card keeps its batch, the job runs only that batch, and
/// each paid call is checked against the card's maximum and the plan's allowance before it is made.
#[tokio::test]
async fn review11_an_approved_batch_never_grows() {
    let Some(w) = world("c11batch").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    gtm_areas::b::search_track::track(&w.db, &w.co, &json!({ "keywords": ["contract software"] }))
        .await
        .expect("track one");
    let plan = w.started("c-r11-batch", COSTLY).await;
    let s1 = w.step_card(&plan, "search_rank_check", json!({})).await;
    // 100 more keywords arrive before the yes (an import, another window).
    let more: Vec<String> = (0..100).map(|i| format!("clause library {i}")).collect();
    gtm_areas::b::search_track::track(&w.db, &w.co, &json!({ "keywords": more }))
        .await
        .expect("track more");
    let (s, r) = post(&w.app, "chief.runCall", json!({ "callId": s1 }), &w.ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let job = r["jobId"].as_str().expect("job").to_owned();
    let input: Value = sqlx::query_scalar("select input from jobs where id::text = $1")
        .bind(&job)
        .fetch_one(&w.db)
        .await
        .expect("input");
    assert_eq!(
        input["batch"].as_array().map(Vec::len),
        Some(1),
        "the job runs the batch the card priced: {input}"
    );
    // Per paid call: the card's $0.05 allows one $0.05 read, never a second.
    w.charge(&job, 5.0)
        .await
        .expect("within the card's maximum");
    let over = w.charge(&job, 1.0).await;
    assert!(over.is_err(), "past the card's maximum: {over:?}");
    // And the plan's allowance: its $0.05 is held by that work, so its step's own tools can't spend more.
    let over = w.charge(&s1, 1.0).await;
    assert!(
        over.as_ref().is_err_and(|e| e.contains("limit")),
        "past the plan's limit: {over:?}"
    );
}

/// #2: a hold made before midnight on the 31st and settled after it kept the reservation's date, so once settled it
/// dropped out of the new month's spend and the allowance could be spent again.
#[tokio::test]
async fn review11_a_hold_settled_after_midnight_counts_in_the_new_month() {
    let Some(w) = world("c11month").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-r11-month", COSTLY).await;
    sqlx::query("update goal_plans set limit_usd = 1 where id::text = $1")
        .bind(&plan)
        .execute(&w.db)
        .await
        .expect("limit");
    let s1 = w.step_job(&plan, 1, 1).await.expect("step 1");
    let make: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input) values ($1::uuid, 'creatives.make', 'running', $2) returning id::text",
    )
    .bind(&w.co)
    .bind(json!({ "askJob": s1, "pay": "credits" }))
    .fetch_one(&w.db)
    .await
    .expect("creatives job");
    // Reserved at 23:59 on the last day of last month.
    let hold = w.charge(&make, 3.0).await.expect("hold");
    sqlx::query("update ledger set at = date_trunc('month', now()) - interval '1 minute' where id::text = $1")
        .bind(&hold)
        .execute(&w.db)
        .await
        .expect("before midnight");
    let spent = gtm_areas::b::goal_plans::spent_this_month(&w.db, &w.co, &plan)
        .await
        .expect("spent");
    assert!((spent - 0.03).abs() < 1e-6, "an open hold counts: {spent}");
    // Settled after midnight, at $0 on the job (creatives.make ends at 0): this month's charge.
    gtm_engine::ledger::settle(
        &w.db,
        &hold,
        0.03,
        None,
        None,
        None,
        gtm_engine::ledger::Credits::default(),
    )
    .await
    .expect("settle");
    sqlx::query(
        "update jobs set state = 'done', done_at = now(), cost_usd = 0 where id::text = $1",
    )
    .bind(&make)
    .execute(&w.db)
    .await
    .expect("done");
    let spent = gtm_areas::b::goal_plans::spent_this_month(&w.db, &w.co, &plan)
        .await
        .expect("spent");
    assert!(
        (spent - 0.03).abs() < 1e-6,
        "settled after midnight is this month's: {spent}"
    );
}

/// The answer a scheduled hand-off (`plan.task`) gets, run from a plan step's approved card, as its agent leaves it:
/// done, with a paid Approve card of its own. Returns (the plan.task job, the delegated answer).
async fn handed_off_card(w: &W, plan: &str, est: f64) -> (String, String) {
    let s1 = w.step_job(plan, 1, 1).await.expect("step 1");
    let task: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input) values ($1::uuid, 'plan.task', 'queued', $2) returning id::text",
    )
    .bind(&w.co)
    .bind(json!({ "agent": "creatives", "ask": "Draw this week's pictures", "userId": w.ann, "askJob": s1 }))
    .fetch_one(&w.db)
    .await
    .expect("task");
    sqlx::query("update jobs set state = 'done', done_at = now(), progress = coalesce(progress, '{}'::jsonb) || jsonb_build_object('text', 'Ran the schedule.', 'approve', jsonb_build_object('state', 'done', 'kind', 'action', 'title', 'Run Weekly pictures now', 'line', 'Free', 'jobId', $2::text)) where id::text = $1")
        .bind(&s1).bind(&task).execute(&w.db).await.expect("approved");
    w.run(&task).await;
    assert_eq!(w.job_state(&task).await, "done");
    let answer: String = sqlx::query_scalar(
        "select id::text from jobs where company_id = $1::uuid and kind = 'chief.ask' and client_key like 'task:%' order by created_at desc limit 1",
    )
    .bind(&w.co)
    .fetch_one(&w.db)
    .await
    .expect("delegated answer");
    sqlx::query("update jobs set state = 'done', done_at = now(), progress = coalesce(progress, '{}'::jsonb) || jsonb_build_object('text', 'Needs a yes.', 'approve', jsonb_build_object('state', 'asked', 'kind', 'action', 'title', 'Research pictures', 'line', 'Paid', 'callId', $1::text), 'pending', jsonb_build_object('name', 'search.run', 'body', jsonb_build_object('job', 'keywordResearch', 'seed', 'cartoons'), 'estUsd', $2::float8)) where id::text = $1")
        .bind(&answer).bind(est).execute(&w.db).await.expect("asked");
    crate::api::actions::goal::finished(&w.db, &answer).await;
    (task, answer)
}

/// #3: a plan step ran a scheduled hand-off whose answer then asked for a paid yes. The step was done (and the next one
/// started) before that yes, and the yes ignored the plan's limit and state. The answer is the plan's work in the
/// graph: the step waits for its card, and the card's yes is checked against the plan.
#[tokio::test]
async fn review11_a_scheduled_hand_off_keeps_its_plan() {
    let Some(w) = world("c11handoff").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-r11-handoff", COSTLY).await;
    let (_, answer) = handed_off_card(&w, &plan, 0.5).await;
    assert_eq!(
        w.step_state(&plan, 1, 1).await.as_deref(),
        Some("waiting"),
        "the step waits for the hand-off's card"
    );
    w.advances().await;
    assert!(w.step_job(&plan, 1, 2).await.is_none(), "step 2 waits");
    // Its $0.50 yes doesn't fit the plan's $0.05.
    let (s, r) = post(&w.app, "chief.runCall", json!({ "callId": answer }), &w.ca).await;
    assert_ne!(s, StatusCode::OK, "past the plan's limit: {r}");
    assert!(r.to_string().contains("limit"), "{r}");
    // The plan's card has the way on: a higher limit that this yes fits under. Raised, nothing more to raise.
    let c = w.plan_card(&plan).await;
    assert!(
        c["raiseTo"]
            .as_f64()
            .is_some_and(|x| x >= 0.5 + c["spentUsd"].as_f64().unwrap_or(0.0)),
        "{c}"
    );
    w.raise(&plan).await;
    let c = w.plan_card(&plan).await;
    assert!(c["raiseTo"].is_null(), "{c}");
    assert_eq!(c["steps"][0]["state"], "waiting", "still theirs to approve");
    // A cancelled plan's nested card doesn't run either.
    let plan2 = w.started("c-r11-handoff-2", COSTLY).await;
    let (_, answer2) = handed_off_card(&w, &plan2, 0.01).await;
    sqlx::query("update goal_plans set state = 'cancelled' where id::text = $1")
        .bind(&plan2)
        .execute(&w.db)
        .await
        .expect("cancel");
    let (s, r) = post(&w.app, "chief.runCall", json!({ "callId": answer2 }), &w.ca).await;
    assert_ne!(s, StatusCode::OK, "cancelled: {r}");
}

/// #4: a second brief for the same page shared the draft already being written, but the draft kept only the first
/// brief as its predecessor: the second brief's step was done at once, even when the draft then failed.
#[tokio::test]
async fn review11_a_shared_draft_keeps_both_briefs() {
    let Some(w) = world("c11shared").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let page = "11111111-2222-4333-8444-555555555555";
    // Another chat's brief, its draft still being written.
    let other: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input, done_at) values ($1::uuid, 'search.brief', 'done', $2, now()) returning id::text",
    )
    .bind(&w.co)
    .bind(json!({ "id": page }))
    .fetch_one(&w.db)
    .await
    .expect("other brief");
    let (draft, _) = w
        .as_run(
            &other,
            gtm_areas::b::jobs::enqueue(
                &w.db,
                &w.co,
                "search.draft",
                &json!({ "id": page, "after": other }),
                gtm_areas::b::jobs::Opts::default(),
            ),
        )
        .await
        .expect("draft");
    // This plan's step approved a brief for the same page; its brief queues the page's draft and finishes.
    for (chat, ends) in [("c-r11-shared", "failed"), ("c-r11-shared-2", "done")] {
        let plan = w.started(chat, COSTLY).await;
        let s1 = w.step_job(&plan, 1, 1).await.expect("step 1");
        let brief: String = sqlx::query_scalar(
            "insert into jobs (company_id, kind, state, input) values ($1::uuid, 'search.brief', 'running', $2) returning id::text",
        )
        .bind(&w.co)
        .bind(json!({ "id": page, "askJob": s1 }))
        .fetch_one(&w.db)
        .await
        .expect("brief");
        sqlx::query("update jobs set state = 'done', done_at = now(), progress = coalesce(progress, '{}'::jsonb) || jsonb_build_object('text', 'Writing it.', 'approve', jsonb_build_object('state', 'done', 'kind', 'action', 'title', 'Write the page', 'line', 'Paid', 'jobId', $2::text)) where id::text = $1")
            .bind(&s1).bind(&brief).execute(&w.db).await.expect("approved");
        let (shared, _) = w
            .as_run(
                &brief,
                gtm_areas::b::jobs::enqueue(
                    &w.db,
                    &w.co,
                    "search.draft",
                    &json!({ "id": page, "after": brief }),
                    gtm_areas::b::jobs::Opts::default(),
                ),
            )
            .await
            .expect("shared draft");
        assert_eq!(shared, draft, "the same draft is shared");
        sqlx::query(
            "update jobs set state = 'done', done_at = now(), note = 'Brief' where id::text = $1",
        )
        .bind(&brief)
        .execute(&w.db)
        .await
        .expect("brief done");
        crate::api::actions::goal::finished(&w.db, &brief).await;
        assert_ne!(
            w.step_state(&plan, 1, 1).await.as_deref(),
            Some("done"),
            "not done while the shared draft is written"
        );
        assert!(
            w.queued("plan.advance").await.is_empty(),
            "nothing moves on"
        );
        if ends == "failed" {
            sqlx::query("update jobs set state = 'failed', done_at = now(), error = 'The writer stopped' where id::text = $1")
                .bind(&draft)
                .execute(&w.db)
                .await
                .expect("draft failed");
            crate::api::actions::goal::finished(&w.db, &draft).await;
            assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("failed"));
            // The next round of the loop shares a new draft.
            sqlx::query("update jobs set state = 'queued', done_at = null, error = null where id::text = $1")
                .bind(&draft)
                .execute(&w.db)
                .await
                .expect("again");
        } else {
            sqlx::query("update jobs set state = 'done', done_at = now(), note = 'Draft saved' where id::text = $1")
                .bind(&draft)
                .execute(&w.db)
                .await
                .expect("draft done");
            crate::api::actions::goal::finished(&w.db, &draft).await;
            assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("done"));
        }
    }
}

/// #5: approve a card while the answer streams, then press Stop: the approved work's success completed the step and
/// queued the next one without a Continue. Stop applies to the whole subtree.
#[tokio::test]
async fn review11_stop_wins_over_approved_work() {
    let Some(w) = world("c11stop").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-r11-stop", TWO_STEPS).await;
    let s1 = w.step_job(&plan, 1, 1).await.expect("step 1");
    let child: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input) values ($1::uuid, 'search.keywordResearch', 'running', $2) returning id::text",
    )
    .bind(&w.co)
    .bind(json!({ "seed": "contracts", "askJob": s1 }))
    .fetch_one(&w.db)
    .await
    .expect("approved work");
    // The answer was stopped after its card's yes.
    sqlx::query("update jobs set state = 'done', done_at = now(), note = 'Stopped', progress = coalesce(progress, '{}'::jsonb) || jsonb_build_object('stopped', true, 'text', 'Half of it\n\n(Stopped)', 'approve', jsonb_build_object('state', 'done', 'kind', 'action', 'title', 'Research keywords', 'line', 'Paid', 'jobId', $2::text)) where id::text = $1")
        .bind(&s1).bind(&child).execute(&w.db).await.expect("stopped");
    crate::api::actions::goal::finished(&w.db, &s1).await;
    sqlx::query("update jobs set state = 'done', done_at = now(), note = 'Found 30 keywords' where id::text = $1")
        .bind(&child)
        .execute(&w.db)
        .await
        .expect("work done");
    crate::api::actions::goal::finished(&w.db, &child).await;
    crate::api::actions::goal::sweep(&w.db).await;
    assert_eq!(
        w.step_state(&plan, 1, 1).await.as_deref(),
        Some("failed"),
        "stopped stays stopped"
    );
    assert!(
        w.queued("plan.advance").await.is_empty(),
        "nothing moves on without a Continue"
    );
}

/// The graph itself: a job shared by two plans' work has two parents, and both plans own it (its spend, its end).
#[tokio::test]
async fn graph_a_shared_job_has_every_parent() {
    let Some(w) = world("c11graph").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let pa = w.started("c-g-a", TWO_STEPS).await;
    let pb = w.started("c-g-b", TWO_STEPS).await;
    let (sa, sb) = (
        w.step_job(&pa, 1, 1).await.expect("a"),
        w.step_job(&pb, 1, 1).await.expect("b"),
    );
    let research = json!({ "seed": "shared topic" });
    let mut got = vec![];
    for s in [&sa, &sb] {
        let (j, _) = w
            .as_run(
                s,
                gtm_areas::b::jobs::enqueue(
                    &w.db,
                    &w.co,
                    "search.keywordResearch",
                    &research,
                    gtm_areas::b::jobs::Opts::default(),
                ),
            )
            .await
            .expect("enqueue");
        got.push(j);
    }
    assert_eq!(got[0], got[1], "the same work is shared");
    let parents: Vec<String> = sqlx::query_scalar(
        "select parent_job::text from job_links where child_job::text = $1 order by parent_job",
    )
    .bind(&got[0])
    .fetch_all(&w.db)
    .await
    .expect("links");
    let mut want = vec![sa.clone(), sb.clone()];
    want.sort();
    assert_eq!(parents, want, "both parents kept");
    let mut c = w.db.acquire().await.expect("conn");
    let owners = gtm_engine::work_graph::owners_in(&mut c, &got[0])
        .await
        .expect("owners");
    let mut plans: Vec<String> = owners.iter().map(|o| o.plan.clone()).collect();
    plans.sort();
    let mut want = vec![pa.clone(), pb.clone()];
    want.sort();
    assert_eq!(plans, want);
    drop(c);
    // Both steps wait for it, and both settle at its end.
    for s in [&sa, &sb] {
        sqlx::query("update jobs set state = 'done', done_at = now(), progress = coalesce(progress, '{}'::jsonb) || '{\"text\": \"Started research.\"}' where id::text = $1")
            .bind(s).execute(&w.db).await.expect("answer done");
        crate::api::actions::goal::finished(&w.db, s).await;
    }
    assert_eq!(w.step_state(&pa, 1, 1).await.as_deref(), Some("running"));
    assert_eq!(w.step_state(&pb, 1, 1).await.as_deref(), Some("running"));
    sqlx::query(
        "update jobs set state = 'done', done_at = now(), cost_usd = 0.04 where id::text = $1",
    )
    .bind(&got[0])
    .execute(&w.db)
    .await
    .expect("done");
    crate::api::actions::goal::finished(&w.db, &got[0]).await;
    assert_eq!(w.step_state(&pa, 1, 1).await.as_deref(), Some("done"));
    assert_eq!(w.step_state(&pb, 1, 1).await.as_deref(), Some("done"));
    for p in [&pa, &pb] {
        let spent = gtm_areas::b::goal_plans::spent_this_month(&w.db, &w.co, p)
            .await
            .expect("spent");
        assert!((spent - 0.04).abs() < 1e-6, "each plan counts it: {spent}");
    }
}

/// The graph through delegation: a scheduled hand-off and its answer belong to the step that ran them, and so do the
/// answer's card and the work its yes starts.
#[tokio::test]
async fn graph_delegation_and_its_approvals_belong_to_the_step() {
    let Some(w) = world("c11deleg").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-g-deleg", COSTLY).await;
    sqlx::query("update goal_plans set limit_usd = 1 where id::text = $1")
        .bind(&plan)
        .execute(&w.db)
        .await
        .expect("limit");
    let (task, answer) = handed_off_card(&w, &plan, 0.05).await;
    let mut c = w.db.acquire().await.expect("conn");
    for j in [&task, &answer] {
        let owners = gtm_engine::work_graph::owners_in(&mut c, j)
            .await
            .expect("owners");
        assert_eq!(owners.len(), 1, "{j}");
        assert_eq!(
            (owners[0].plan.as_str(), owners[0].step),
            (plan.as_str(), 1)
        );
    }
    drop(c);
    // The nested yes fits: approved, its work queued under the delegated answer.
    let (s, r) = post(&w.app, "chief.runCall", json!({ "callId": answer }), &w.ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let work = r["jobId"].as_str().expect("work").to_owned();
    let spent = gtm_areas::b::goal_plans::spent_this_month(&w.db, &w.co, &plan)
        .await
        .expect("spent");
    assert!(
        (spent - 0.05).abs() < 1e-6,
        "its price is the plan's: {spent}"
    );
    assert_ne!(w.step_state(&plan, 1, 1).await.as_deref(), Some("done"));
    sqlx::query("update jobs set state = 'done', done_at = now(), note = 'Found 12 keywords' where id::text = $1")
        .bind(&work)
        .execute(&w.db)
        .await
        .expect("done");
    crate::api::actions::goal::finished(&w.db, &work).await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("done"));
}

/// A plan's step whose answer shows two Approve cards waits for both, and each is held to the plan's monthly limit.
#[tokio::test]
async fn a_step_waits_for_each_of_its_cards() {
    let Some(w) = world("twoyesco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-two-yes", TWO_STEPS).await;
    let s1 = w
        .step_card(
            &plan,
            "search_keyword_research",
            paid_args("search_keyword_research"),
        )
        .await;
    w.step_card(&plan, "pr_find_ideas", paid_args("pr_find_ideas"))
        .await;
    let second: String =
        sqlx::query_scalar("select id::text from jobs where input->>'cardOf' = $1")
            .bind(&s1)
            .fetch_one(&w.db)
            .await
            .expect("the second card");
    let (s, r) = post(&w.app, "chief.declineCall", json!({ "callId": s1 }), &w.ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(
        w_state(&w, &plan).await.as_deref(),
        Some("waiting"),
        "the other still asks"
    );
    // Its price counts against the plan's limit like any other card's.
    sqlx::query("update goal_plans set limit_usd = 0.0001 where id::text = $1")
        .bind(&plan)
        .execute(&w.db)
        .await
        .expect("limit");
    let (s, r) = post(&w.app, "chief.runCall", json!({ "callId": second }), &w.ca).await;
    assert_ne!(s, StatusCode::OK, "{r}");
    assert!(r.to_string().contains("limit"), "{r}");
    let (s, r) = post(
        &w.app,
        "chief.declineCall",
        json!({ "callId": second }),
        &w.ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(w_state(&w, &plan).await.as_deref(), Some("done"));
}

// ---- "Spend up to $X a month without asking" --------------------------------------------------------------

impl W {
    /// A plan (COSTLY) started, with its monthly limit set to `limit`.
    async fn plan_with_limit(&self, chat: &str, limit: f64) -> String {
        let plan = self.started(chat, COSTLY).await;
        sqlx::query("update goal_plans set limit_usd = $2 where id::text = $1")
            .bind(&plan)
            .bind(limit)
            .execute(&self.db)
            .await
            .expect("limit");
        plan
    }
    /// The plan's switch through its action (as Ann, the owner).
    async fn switch(&self, plan: &str, body: Value) -> Value {
        let mut b = body;
        b["id"] = json!(plan);
        let (s, r) = post(&self.app, "chief.planAutoSpend", b, &self.ca).await;
        assert_eq!(s, StatusCode::OK, "{r}");
        r
    }
    /// One more answer working inside step 1 of `plan` (an agent's chat the step started), running now, for a card.
    async fn answer_in(&self, plan: &str) -> crate::api::actions::chat_mcp::Grant {
        let s1 = self.step_job(plan, 1, 1).await.expect("step 1");
        let g = self
            .grant(&format!("c-auto-{}", uuid::Uuid::new_v4()))
            .await;
        sqlx::query(
            "insert into job_links (parent_job, child_job, kind) values ($1::uuid, $2::uuid, 'started') on conflict do nothing",
        )
        .bind(&s1)
        .bind(&g.ask_job)
        .execute(&self.db)
        .await
        .expect("link");
        g
    }
    /// A paid card proposed in `plan`'s work: keyword research ($0.05). Returns (answer, what the tool told the AI).
    async fn paid_card(&self, plan: &str, seed: &str) -> (String, Value) {
        let g = self.answer_in(plan).await;
        let r = crate::api::actions::chat_mcp::call(
            &self.api,
            &g,
            "search_keyword_research",
            &json!({ "seed": seed }),
        )
        .await;
        assert!(
            self.progress(&g.ask_job).await["pending"].is_object(),
            "a card: {r}"
        );
        (g.ask_job.clone(), r)
    }
}

/// Off by default: a new plan's switch is off, $X starts as its monthly limit, and a paid card waits for a yes.
#[tokio::test]
async fn spend_switch_is_off_by_default() {
    let Some(w) = world("autooff").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.plan_with_limit("c-auto-off", 2.0).await;
    let card = gtm_areas::b::goal_plans::card(&w.db, &w.co, &plan, None)
        .await
        .expect("card")
        .expect("plan");
    assert_eq!(card["autoSpend"], json!(false), "{card}");
    assert_eq!(card["autoUsd"].as_f64(), Some(2.0), "{card}");
    let (ask, _) = w.paid_card(&plan, "contract software").await;
    let a = w.progress(&ask).await["approve"].clone();
    assert_eq!(a["state"], json!("asked"), "{a}");
    assert!(
        a.get("auto").is_none() && a.get("autoNote").is_none(),
        "{a}"
    );
    assert!(w.queued("search.keywordResearch").await.is_empty());
}

/// On: a paid card inside the plan that fits is approved at once, says so, and its work shows in Activity.
#[tokio::test]
async fn spend_switch_approves_within_the_limit() {
    let Some(w) = world("autoyes").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.plan_with_limit("c-auto-yes", 1.0).await;
    let r = w.switch(&plan, json!({ "on": true })).await;
    assert_eq!(
        r["autoUsd"].as_f64(),
        Some(1.0),
        "$X defaults to the limit: {r}"
    );
    let (ask, said) = w.paid_card(&plan, "contract software").await;
    let p = w.progress(&ask).await;
    assert_eq!(p["approve"]["auto"].as_f64(), Some(1.0), "{p}");
    assert_ne!(p["approve"]["state"], json!("asked"), "{p}");
    assert!(
        p["text"]
            .as_str()
            .unwrap_or("")
            .contains("Approved automatically (within your $1/month)"),
        "{p}"
    );
    assert!(
        said.to_string().contains("Approved automatically"),
        "{said}"
    );
    let jobs = w.queued("search.keywordResearch").await;
    assert_eq!(jobs.len(), 1, "the research started");
    // The yes is recorded as the person who switched it on, and the price is held against the plan.
    let by: Option<String> =
        sqlx::query_scalar("select answered_by::text from approvals where id = $1")
            .bind(&ask)
            .fetch_one(&w.db)
            .await
            .expect("approval");
    assert_eq!(by.as_deref(), Some(w.ann.as_str()));
    let spent = gtm_areas::b::goal_plans::spent_this_month(&w.db, &w.co, &plan)
        .await
        .expect("spent");
    assert!((spent - 0.05).abs() < 1e-6, "{spent}");
    // Activity: the charge's work says it was approved automatically.
    let v = view(&w.app, "frame.activity", "", &w.ca).await;
    let row = v["rows"]
        .as_array()
        .and_then(|rs| rs.iter().find(|r| r["id"] == json!(jobs[0].0)).cloned())
        .expect("in Activity");
    assert_eq!(
        row["why"],
        json!("Approved automatically (within your $1/month)"),
        "{row}"
    );
    // A charge the work makes passes the per-call guard (within the card's price and the plan's allowance).
    let mut c = w.db.acquire().await.expect("conn");
    gtm_engine::work_graph::allow_in(
        &mut c,
        uuid::Uuid::parse_str(&w.co).expect("co"),
        Some(uuid::Uuid::parse_str(&jobs[0].0).expect("job")),
        0.05,
        0.01,
    )
    .await
    .expect("within");
}

/// An answer with two paid cards: the switch says yes to each on its own row, and stops at $X between them.
#[tokio::test]
async fn spend_switch_answers_each_card_of_an_answer() {
    let Some(w) = world("autotwo").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.plan_with_limit("c-auto-two", 1.0).await;
    w.switch(&plan, json!({ "on": true, "usd": 0.12 })).await;
    let g = w.answer_in(&plan).await;
    for seed in ["contract software", "clause library", "redlines"] {
        crate::api::actions::chat_mcp::call(
            &w.api,
            &g,
            "search_keyword_research",
            &json!({ "seed": seed }),
        )
        .await;
    }
    let later: Vec<String> = sqlx::query_scalar(
        "select id::text from jobs where input->>'cardOf' = $1 order by created_at",
    )
    .bind(&g.ask_job)
    .fetch_all(&w.db)
    .await
    .expect("later");
    assert_eq!(later.len(), 2);
    for id in [&g.ask_job, &later[0]] {
        let a = w.progress(id).await["approve"].clone();
        assert_eq!(a["auto"].as_f64(), Some(0.12), "{a}");
        assert_eq!(a["state"], json!("done"), "{a}");
    }
    // $0.05 + $0.05 + $0.05 passes $0.12: the third asks, with its line.
    let a = w.progress(&later[1]).await["approve"].clone();
    assert_eq!(a["state"], json!("asked"), "{a}");
    assert!(a["autoNote"].is_string(), "{a}");
    assert_eq!(w.queued("search.keywordResearch").await.len(), 2);
}

/// Past $X, or past the plan's own limit: a normal Approve card, with a line saying the limit is reached.
#[tokio::test]
async fn spend_switch_falls_back_at_the_limit() {
    let Some(w) = world("autofull").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    // $X is $0.08: the first $0.05 runs, the second would make $0.10.
    let plan = w.plan_with_limit("c-auto-full", 1.0).await;
    w.switch(&plan, json!({ "on": true, "usd": 0.08 })).await;
    let (first, _) = w.paid_card(&plan, "contract software").await;
    assert_eq!(
        w.progress(&first).await["approve"]["auto"].as_f64(),
        Some(0.08)
    );
    let (second, said) = w.paid_card(&plan, "clause library").await;
    let a = w.progress(&second).await["approve"].clone();
    assert_eq!(a["state"], json!("asked"), "{a}");
    assert!(a.get("auto").is_none(), "{a}");
    assert!(
        a["autoNote"]
            .as_str()
            .unwrap_or("")
            .contains("$0.08/month without asking is reached"),
        "{a}"
    );
    assert!(
        said.to_string().contains("waiting for the person's yes"),
        "{said}"
    );
    assert_eq!(w.queued("search.keywordResearch").await.len(), 1);
    // The person can still say yes themselves (the plan's limit has room).
    let (s, r) = post(&w.app, "chief.runCall", json!({ "callId": second }), &w.ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(w.queued("search.keywordResearch").await.len(), 2);

    // $X above the plan's limit: the plan's monthly allowance (allow_in) decides, and the card says the limit is reached.
    let plan2 = w.plan_with_limit("c-auto-full-2", 0.06).await;
    w.switch(&plan2, json!({ "on": true, "usd": 5 })).await;
    let s1 = w.step_job(&plan2, 1, 1).await.expect("step 1");
    sqlx::query("insert into jobs (company_id, kind, state, input, cost_usd, done_at) values ($1::uuid, 'search.run', 'done', $2, 0.03, now())")
        .bind(&w.co)
        .bind(json!({ "askJob": s1 }))
        .execute(&w.db)
        .await
        .expect("spent");
    let (third, _) = w.paid_card(&plan2, "redlines").await;
    let a = w.progress(&third).await["approve"].clone();
    assert_eq!(a["state"], json!("asked"), "{a}");
    assert!(
        a["autoNote"]
            .as_str()
            .unwrap_or("")
            .contains("monthly limit is reached"),
        "{a}"
    );
    assert_eq!(w.queued("search.keywordResearch").await.len(), 2);
}

/// Sending, posting and publishing always ask, even with the switch on and room left, priced or free.
#[tokio::test]
async fn spend_switch_never_sends_or_publishes() {
    let Some(w) = world("autosend").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.plan_with_limit("c-auto-send", 5.0).await;
    w.switch(&plan, json!({ "on": true })).await;
    for (i, action) in [
        json!({ "name": "outbound.send", "body": {} }),
        json!({ "name": "outbound.send", "body": {}, "estUsd": 0.05 }),
        json!({ "name": "linkedin.publishDue", "body": {}, "estUsd": 0.01 }),
        json!({ "name": "newsletter.send", "body": {} }),
        json!({ "name": "search.publish", "body": {}, "estUsd": 0.02 }),
        json!({ "name": "frame.runSchedule", "body": { "id": "x" }, "estUsd": 0.40 }),
        json!({ "name": "chief.brandCheck", "body": {}, "estUsd": 0.05 }),
        // Paid and outside the app: gifts and mail, ad spend.
        json!({ "name": "abm.approveMail", "body": {}, "estUsd": 0.05 }),
        json!({ "name": "goal.moveBudget", "body": {}, "estUsd": 0.05 }),
        // A paid card with no price, or one that says it's free: never approved by itself.
        json!({ "name": "search.run", "body": { "job": "keywordResearch", "seed": "nda" } }),
        json!({ "name": "search.run", "body": { "job": "keywordResearch", "seed": "nda" }, "estUsd": null }),
        json!({ "name": "creatives.make", "body": {}, "estUsd": 0 }),
    ]
    .into_iter()
    .enumerate()
    {
        let g = w.answer_in(&plan).await;
        let kept = crate::api::actions::runs::put_proposal(
            &w.db,
            &w.co,
            &g.ask_job,
            Some(1),
            &format!("Card {i}"),
            "It goes out",
            &action,
        )
        .await
        .expect("kept");
        assert!(matches!(kept, crate::api::actions::runs::Proposal::Kept(_)));
        let auto = crate::api::actions::auto_spend::try_card(&w.api, &w.co, &g.ask_job).await;
        assert!(auto.is_none(), "{action}");
        let a = w.progress(&g.ask_job).await["approve"].clone();
        assert_eq!(a["state"], json!("asked"), "{action}: {a}");
        assert!(a.get("autoNote").is_none(), "{action}: {a}");
    }
    let sent: i64 = sqlx::query_scalar(
        "select count(*) from side_effects where company_id = $1::uuid and key like 'approval:%'",
    )
    .bind(&w.co)
    .fetch_one(&w.db)
    .await
    .expect("effects");
    assert_eq!(sent, 0, "nothing approved");
}

/// Turned off mid-plan: the next card asks again at once (what already ran stays).
#[tokio::test]
async fn spend_switch_turned_off_mid_plan() {
    let Some(w) = world("automid").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.plan_with_limit("c-auto-mid", 1.0).await;
    w.switch(&plan, json!({ "on": true, "usd": 0.5 })).await;
    let (first, _) = w.paid_card(&plan, "contract software").await;
    assert_eq!(
        w.progress(&first).await["approve"]["auto"].as_f64(),
        Some(0.5)
    );
    let r = w.switch(&plan, json!({ "on": false })).await;
    assert_eq!(r["on"], json!(false), "{r}");
    let card = gtm_areas::b::goal_plans::card(&w.db, &w.co, &plan, None)
        .await
        .expect("card")
        .expect("plan");
    assert_eq!(card["autoSpend"], json!(false));
    assert_eq!(card["autoUsd"].as_f64(), Some(0.5), "the amount is kept");
    let (second, _) = w.paid_card(&plan, "clause library").await;
    let a = w.progress(&second).await["approve"].clone();
    assert_eq!(a["state"], json!("asked"), "{a}");
    assert!(
        a.get("auto").is_none() && a.get("autoNote").is_none(),
        "{a}"
    );
    assert_eq!(w.queued("search.keywordResearch").await.len(), 1);
    // Back on: the next card goes through again.
    w.switch(&plan, json!({ "on": true })).await;
    let (third, _) = w.paid_card(&plan, "redlines").await;
    assert_eq!(
        w.progress(&third).await["approve"]["auto"].as_f64(),
        Some(0.5)
    );
    // A viewer can't switch it on.
    let (s, _) = post(
        &w.app,
        "chief.planAutoSpend",
        json!({ "id": plan, "on": true }),
        &w.cv,
    )
    .await;
    assert_ne!(s, StatusCode::OK);
}

/// A card kept by an answer on the server path (written when the answer ends) is decided when the answer ends.
#[tokio::test]
async fn spend_switch_decides_a_card_written_at_the_answer_end() {
    let Some(w) = world("autoend").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.plan_with_limit("c-auto-end", 1.0).await;
    w.switch(&plan, json!({ "on": true })).await;
    let g = w.answer_in(&plan).await;
    // As runner::ask writes it at the end: the approval row and the card in the job's progress, then the end hook.
    crate::api::actions::runs::put_approval(
        &w.db,
        &g.ask_job,
        &w.co,
        Some(&g.ask_job),
        "Research keywords",
        Some(&json!({ "name": "search.run", "body": { "job": "keywordResearch", "seed": "nda" }, "estUsd": 0.05 })),
        true,
    )
    .await
    .expect("approval");
    sqlx::query("update jobs set progress = coalesce(progress, '{}'::jsonb) || $2::jsonb where id::text = $1")
        .bind(&g.ask_job)
        .bind(json!({ "approve": { "callId": g.ask_job, "title": "Research keywords", "line": "Paid data", "state": "asked", "kind": "action" },
                      "pending": { "name": "search.run", "body": { "job": "keywordResearch", "seed": "nda" }, "estUsd": 0.05 } }))
        .execute(&w.db)
        .await
        .expect("card");
    let x = crate::api::actions::auto_spend::try_card(&w.api, &w.co, &g.ask_job).await;
    assert_eq!(x, Some(1.0));
    assert_eq!(
        w.progress(&g.ask_job).await["approve"]["auto"].as_f64(),
        Some(1.0)
    );
}

impl W {
    /// A priced keyword-research card kept in `plan`'s work, not decided yet.
    async fn kept_card(&self, plan: &str, seed: &str) -> String {
        let g = self.answer_in(plan).await;
        let kept = crate::api::actions::runs::put_proposal(
            &self.db,
            &self.co,
            &g.ask_job,
            Some(1),
            "Research keywords",
            "Paid data",
            &json!({ "name": "search.run", "body": { "job": "keywordResearch", "seed": seed }, "estUsd": 0.05 }),
        )
        .await
        .expect("kept");
        assert!(matches!(kept, crate::api::actions::runs::Proposal::Kept(_)));
        g.ask_job.clone()
    }
    async fn plan_spent(&self, plan: &str) -> f64 {
        gtm_areas::b::goal_plans::spent_this_month(&self.db, &self.co, plan)
            .await
            .expect("spent")
    }
    /// (state, error) of a job after it ran.
    async fn ran(&self, job: &str) -> (String, String) {
        self.run(job).await;
        sqlx::query_as("select state, coalesce(error, '') from jobs where id::text = $1")
            .bind(job)
            .fetch_one(&self.db)
            .await
            .expect("job")
    }
    async fn plan_set(&self, plan: &str, set: &str) {
        sqlx::query(&format!("update goal_plans set {set} where id::text = $1"))
            .bind(plan)
            .execute(&self.db)
            .await
            .expect("plan");
    }
}

/// Several cards decided at the same moment never pass the limit together: room for two of four, so two go.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spend_switch_two_cards_at_once_stay_within_the_limit() {
    let Some(w) = world("autorace").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    // First the amount binds ($0.12 of a $1 limit), then the plan's own limit (the amount above it).
    for (i, (limit, x)) in [(1.0, 0.12), (0.12, 5.0)].into_iter().enumerate() {
        let plan = w.plan_with_limit(&format!("c-auto-race-{i}"), limit).await;
        w.switch(&plan, json!({ "on": true, "usd": x })).await;
        let mut asks = vec![];
        for n in 0..4 {
            asks.push(w.kept_card(&plan, &format!("seed {i} {n}")).await);
        }
        let (a, b, c, d) = tokio::join!(
            crate::api::actions::auto_spend::try_card(&w.api, &w.co, &asks[0]),
            crate::api::actions::auto_spend::try_card(&w.api, &w.co, &asks[1]),
            crate::api::actions::auto_spend::try_card(&w.api, &w.co, &asks[2]),
            crate::api::actions::auto_spend::try_card(&w.api, &w.co, &asks[3]),
        );
        let yes = [a, b, c, d].iter().filter(|r| r.is_some()).count();
        assert_eq!(yes, 2, "{a:?} {b:?} {c:?} {d:?}");
        let spent = w.plan_spent(&plan).await;
        assert!((spent - 0.10).abs() < 1e-6, "{spent}");
        let mut asking = 0;
        for ask in &asks {
            let p = w.progress(ask).await["approve"].clone();
            if p["state"] == json!("asked") {
                asking += 1;
                assert!(p["autoNote"].is_string(), "{p}");
            }
        }
        assert_eq!(asking, 2);
    }
    assert_eq!(w.queued("search.keywordResearch").await.len(), 4);
}

/// Approved automatically, then changed before the work starts: the switch off, the plan paused, or its limit or
/// amount lowered. Nothing runs and nothing is spent. A person's own yes in that plan isn't undone by the switch.
#[tokio::test]
async fn spend_switch_is_read_again_when_the_work_starts() {
    let Some(w) = world("autostart").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    for (i, (change, says)) in [
        ("auto_spend = false", "turned off"),
        ("state = 'paused'", "is paused"),
        ("limit_usd = 0.01", "monthly limit"),
        ("auto_usd = 0.01", "$0.01/month without asking"),
    ]
    .into_iter()
    .enumerate()
    {
        let plan = w.plan_with_limit(&format!("c-auto-start-{i}"), 1.0).await;
        w.switch(&plan, json!({ "on": true })).await;
        let (ask, _) = w.paid_card(&plan, &format!("seed {i}")).await;
        assert_eq!(
            w.progress(&ask).await["approve"]["auto"].as_f64(),
            Some(1.0)
        );
        let job = w.queued("search.keywordResearch").await[0].0.clone();
        w.plan_set(&plan, change).await;
        let (state, error) = w.ran(&job).await;
        assert_eq!(state, "failed", "{change}: {error}");
        assert!(error.contains(says), "{change}: {error}");
        assert!(w.plan_spent(&plan).await < 1e-9, "{change}: nothing held");
    }
    // The switch off, and the person approves the card themselves: it isn't stopped by the switch.
    let plan = w.plan_with_limit("c-auto-start-own", 1.0).await;
    let (ask, _) = w.paid_card(&plan, "own yes").await;
    let (s, r) = post(&w.app, "chief.runCall", json!({ "callId": ask }), &w.ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let job = w.queued("search.keywordResearch").await[0].0.clone();
    crate::api::actions::auto_spend::at_run(&w.db, &job)
        .await
        .expect("a person's yes stands");
}

/// Turned off between the automatic yes and carrying it out (a crash in between, picked up later): nothing is queued,
/// nothing stays held, and the card asks again; the person can still approve it.
#[tokio::test]
async fn spend_switch_off_before_dispatch_asks_again() {
    let Some(w) = world("autodisp").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.plan_with_limit("c-auto-disp", 1.0).await;
    w.switch(&plan, json!({ "on": true })).await;
    let ask = w.kept_card(&plan, "contract software").await;
    let s = crate::api::actions::goal::session_of(&w.db, &w.ann, &w.co)
        .await
        .expect("ann");
    let h = crate::api::actions::chat_tools::local_headers();
    let cx = crate::api::actions::Cx {
        api: &w.api,
        s: &s,
        h: &h,
    };
    let yes = crate::api::actions::chat_tools::decide_in(&cx, &ask, true)
        .await
        .expect("decided");
    assert!(
        matches!(
            yes,
            crate::api::actions::chat_tools::Decided::Yes { auto: Some(_) }
        ),
        "{yes:?}"
    );
    assert!(w.plan_spent(&plan).await > 0.04, "held from the yes");
    w.switch(&plan, json!({ "on": false })).await;
    crate::api::actions::chat_tools::recover_dispatches(&w.api, true).await;
    assert!(w.queued("search.keywordResearch").await.is_empty());
    let a = w.progress(&ask).await["approve"].clone();
    assert_eq!(a["state"], json!("asked"), "{a}");
    assert!(a.get("auto").is_none(), "{a}");
    assert!(
        a["autoNote"].as_str().unwrap_or("").contains("turned off"),
        "{a}"
    );
    assert!(w.plan_spent(&plan).await < 1e-9, "nothing held");
    let (s, r) = post(&w.app, "chief.runCall", json!({ "callId": ask }), &w.ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(w.queued("search.keywordResearch").await.len(), 1);
}

/// Only a person switches it: an AI over MCP is refused, and a limit raised later (the Chief can, in chat) doesn't raise
/// what runs without asking.
#[tokio::test]
async fn spend_switch_is_the_persons_own() {
    let Some(w) = world("autoown").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.plan_with_limit("c-auto-own", 0.06).await;
    let s = crate::api::actions::goal::session_of(&w.db, &w.ann, &w.co)
        .await
        .expect("ann");
    let h = crate::api::actions::chat_tools::local_headers();
    let r = crate::api::b_mcp::call(
        &w.api,
        &s,
        &h,
        "do_action",
        &json!({ "name": "chief.planAutoSpend", "body": { "id": plan, "on": true, "usd": 100 } }),
    )
    .await
    .expect("answer");
    assert!(r.to_string().contains("Only a person"), "{r}");
    let on: bool = sqlx::query_scalar("select auto_spend from goal_plans where id::text = $1")
        .bind(&plan)
        .fetch_one(&w.db)
        .await
        .expect("switch");
    assert!(!on);
    w.switch(&plan, json!({ "on": true })).await;
    w.plan_set(&plan, "limit_usd = 50").await;
    let (first, _) = w.paid_card(&plan, "contract software").await;
    assert_eq!(
        w.progress(&first).await["approve"]["auto"].as_f64(),
        Some(0.06)
    );
    let (second, _) = w.paid_card(&plan, "clause library").await;
    let a = w.progress(&second).await["approve"].clone();
    assert_eq!(a["state"], json!("asked"), "{a}");
    assert!(
        a["autoNote"].as_str().unwrap_or("").contains("$0.06/month"),
        "{a}"
    );
}

// ---- A plan never spends past what the person agreed to (second part) --------------------------------------

/// Try again on a stopped job of a plan is that plan's work still: it keeps its step, counts toward the limit and stops
/// at it, however the job was started (a yes, a chat tool, a job that handed on, or a card from before this fix).
#[tokio::test]
async fn try_again_stays_in_its_plan() {
    let Some(w) = world("againco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.plan_with_limit("c-again", 1.0).await;
    let s1 = w.step_job(&plan, 1, 1).await.expect("step 1");
    for kind in ["started", "handed", "approved"] {
        let input = json!({ "seed": format!("again {kind}"), "estUsd": 0.05, "maxUsd": 0.05 });
        let old: String = sqlx::query_scalar(
            "insert into jobs (company_id, kind, state, input, error, done_at) values ($1::uuid, 'search.keywordResearch', 'failed', $2, 'timed out', now()) returning id::text",
        )
        .bind(&w.co)
        .bind(&input)
        .fetch_one(&w.db)
        .await
        .expect("job");
        sqlx::query("select job_link($1::uuid, $2::uuid, $3)")
            .bind(&s1)
            .bind(&old)
            .bind(kind)
            .execute(&w.db)
            .await
            .expect("link");
        let before = w.plan_spent(&plan).await;
        let card = crate::api::actions::runs::failed_card(
            &old,
            "search.keywordResearch",
            &input,
            "timed out",
            false,
        );
        crate::api::actions::work::put_need_db(&w.db, &w.co, &card)
            .await
            .expect("card");
        let (s, r) = post(
            &w.app,
            "frame.decideWork",
            json!({ "id": "failed:search.keywordResearch", "choice": "primary" }),
            &w.ca,
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{r}");
        let new = r["jobId"].as_str().expect("job").to_owned();
        assert_ne!(new, old);
        let mut c = w.db.acquire().await.expect("conn");
        let own = gtm_engine::work_graph::owners_in(&mut c, &new)
            .await
            .expect("owners");
        assert_eq!(own.len(), 1, "{kind}: in no plan");
        assert_eq!((own[0].plan.as_str(), own[0].step), (plan.as_str(), 1));
        let after = w.plan_spent(&plan).await;
        assert!(
            (after - before - 0.05).abs() < 1e-6,
            "{kind}: {before} → {after}"
        );
        // The plan's limit stops it as it starts.
        w.plan_set(&plan, "limit_usd = 0.01").await;
        let (state, error) = w.ran(&new).await;
        assert_eq!(state, "failed", "{kind}: ran past the limit");
        assert!(error.contains("monthly limit"), "{error}");
        w.plan_set(&plan, "limit_usd = 1").await;
    }
}

/// Work the switch started, stopped, and the switch then turned off: Try again is the person's own yes, so it runs (in
/// its plan, within its limit).
#[tokio::test]
async fn try_again_is_a_persons_yes() {
    let Some(w) = world("againyes").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.plan_with_limit("c-again-yes", 1.0).await;
    w.switch(&plan, json!({ "on": true })).await;
    w.paid_card(&plan, "contract software").await;
    let old = w.queued("search.keywordResearch").await[0].0.clone();
    w.switch(&plan, json!({ "on": false })).await;
    let (state, error) = w.ran(&old).await;
    assert_eq!(state, "failed");
    assert!(error.contains("turned off"), "{error}");
    let (s, r) = post(
        &w.app,
        "frame.decideWork",
        json!({ "id": "failed:search.keywordResearch", "choice": "primary" }),
        &w.ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let new = r["jobId"].as_str().expect("job").to_owned();
    crate::api::actions::auto_spend::at_run(&w.db, &new)
        .await
        .expect("the person's own click");
    assert!((w.plan_spent(&plan).await - 0.05).abs() < 1e-6, "held");
    w.plan_set(&plan, "limit_usd = 0.01").await;
    assert!(
        crate::api::actions::goal::limit_at_run(&w.db, &new)
            .await
            .is_err()
    );
}

/// A running plan's limit goes up only on the person's yes, on a card with the old and the new limit; down needs none.
#[tokio::test]
async fn raising_a_running_plans_limit_needs_a_yes() {
    use crate::api::actions::chat_mcp::call;
    let Some(w) = world("raiseco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let chat = "c-raise";
    let plan = w.plan_with_limit(chat, 1.0).await;
    let limit = || async {
        sqlx::query_scalar::<_, f64>("select limit_usd::float8 from goal_plans where id::text = $1")
            .bind(&plan)
            .fetch_one(&w.db)
            .await
            .expect("limit")
    };
    // Asked for in chat, with another change: that one is made, the limit waits.
    let g = w.grant(chat).await;
    let r = call(
        &w.api,
        &g,
        "update_plan",
        &json!({ "plan": plan, "limit_usd": 10, "title": "Bigger plan" }),
    )
    .await;
    assert!(
        r.to_string().contains("waiting for the person's yes"),
        "{r}"
    );
    assert!((limit().await - 1.0).abs() < 1e-9, "not before the yes");
    assert_eq!(w.plan_row(&plan).await.0, "running");
    let a = w.progress(&g.ask_job).await["approve"].clone();
    assert_eq!(a["state"], json!("asked"), "{a}");
    assert_eq!(
        a["title"],
        json!("Raise the limit of “Bigger plan” to $10 a month"),
        "the new limit: {a}"
    );
    assert!(
        a["line"].as_str().unwrap_or("").contains("Now $1 a month"),
        "the old limit: {a}"
    );
    // The switch never says yes to it.
    w.switch(&plan, json!({ "on": true })).await;
    assert!(
        crate::api::actions::auto_spend::try_card(&w.api, &w.co, &g.ask_job)
            .await
            .is_none()
    );
    // An older card, for a limit that changed since, raises nothing.
    let g2 = w.grant("c-raise-2").await;
    call(
        &w.api,
        &g2,
        "update_plan",
        &json!({ "plan": plan, "limit_usd": 20 }),
    )
    .await;
    let (s, r) = post(
        &w.app,
        "chief.runCall",
        json!({ "callId": g.ask_job }),
        &w.ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert!((limit().await - 10.0).abs() < 1e-9);
    let (_, r) = post(
        &w.app,
        "chief.runCall",
        json!({ "callId": g2.ask_job }),
        &w.ca,
    )
    .await;
    assert!(r.to_string().contains("not the $1 this card showed"), "{r}");
    assert!((limit().await - 10.0).abs() < 1e-9);
    // Lowering it: at once, no card.
    let g3 = w.grant("c-raise-3").await;
    let r = call(
        &w.api,
        &g3,
        "update_plan",
        &json!({ "plan": plan, "limit_usd": 2 }),
    )
    .await;
    assert!(r["isError"] != json!(true), "{r}");
    assert!((limit().await - 2.0).abs() < 1e-9);
    assert!(w.progress(&g3.ask_job).await["approve"].is_null());
    // The plan's own work never asks for more, and an AI over MCP can't say the yes.
    let own = w.answer_in(&plan).await;
    let r = call(
        &w.api,
        &own,
        "update_plan",
        &json!({ "plan": plan, "limit_usd": 50 }),
    )
    .await;
    assert!(r.to_string().contains("Only the person"), "{r}");
    assert!(w.progress(&own.ask_job).await["approve"].is_null());
    let s = crate::api::actions::goal::session_of(&w.db, &w.ann, &w.co)
        .await
        .expect("ann");
    let r = crate::api::b_mcp::call(
        &w.api,
        &s,
        &crate::api::actions::chat_tools::local_headers(),
        "do_action",
        &json!({ "name": "chief.raisePlanLimit", "body": { "id": plan, "from": 2, "to": 50 } }),
    )
    .await
    .expect("answer");
    assert!(r.to_string().contains("Only a person"), "{r}");
    assert!((limit().await - 2.0).abs() < 1e-9);
}

// ---- A test run ----------------------------------------------------------------------

/// Step 1 costs $0.04 of a $0.05 monthly limit.
const PRICED: &str = r#"{"use": "plan_goal", "args": {"goal": "Pictures then post", "title": "Pictures then post", "limit_usd": 0.05,
  "steps": [{"agent": "creatives", "what": "Draw this week's picture", "play": "creatives.ads", "count": 4}, {"agent": "linkedin", "what": "Write the post"}]}}"#;

impl W {
    /// Stops answer `job` as Stop leaves it, and the plan hears it.
    async fn stopped(&self, job: &str) {
        sqlx::query("update jobs set state = 'done', done_at = now(), note = 'Stopped', progress = coalesce(progress, '{}'::jsonb) || '{\"stopped\": true, \"text\": \"Half\\n\\n(Stopped)\"}' where id::text = $1")
            .bind(job)
            .execute(&self.db)
            .await
            .expect("stop");
        crate::api::actions::goal::finished(&self.db, job).await;
    }
    /// Ends job `job` done with `note`, and the plan hears it.
    async fn ends_done(&self, job: &str, note: &str) {
        sqlx::query("update jobs set state = 'done', done_at = now(), note = $2, progress = coalesce(progress, '{}'::jsonb) || jsonb_build_object('text', $2::text) where id::text = $1")
            .bind(job)
            .bind(note)
            .execute(&self.db)
            .await
            .expect("done");
        crate::api::actions::goal::finished(&self.db, job).await;
    }
    /// Continue on stopped answer `job` in its own chat, as the screen sends it.
    async fn continue_on(&self, job: &str) -> (StatusCode, Value) {
        let (chat, agent): (String, String) = sqlx::query_as(
            "select coalesce(chat_id, input->>'chatId'), coalesce(input->>'agent', 'chief') from jobs where id::text = $1",
        )
        .bind(job)
        .fetch_one(&self.db)
        .await
        .expect("chat");
        post(
            &self.app,
            "chief.ask",
            json!({ "agent": agent, "ask": "Continue", "chatId": chat, "continueFrom": job }),
            &self.ca,
        )
        .await
    }
}

/// A plan step's approved work failed and Work showed "Try again". The click enqueued a copy of
/// its input outside the plan: the copy ran, but the step stayed failed and the next step never started. Now the
/// retry claims the step under the plan's lock (it opens again), replaces the failed run in the work graph, and its
/// end settles the step and starts the next one.
#[tokio::test]
async fn area_plans_try_again_on_failed_plan_work_moves_the_plan() {
    let Some(w) = world("cptry").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-ap-try", TWO_STEPS).await;
    let s1 = w.step_job(&plan, 1, 1).await.expect("step 1");
    let input = json!({ "seed": "contracts", "askJob": s1 });
    let failed: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input, error, done_at) values ($1::uuid, 'search.keywordResearch', 'failed', $2, 'The connection dropped', now()) returning id::text",
    )
    .bind(&w.co)
    .bind(&input)
    .fetch_one(&w.db)
    .await
    .expect("failed work");
    sqlx::query("update jobs set state = 'done', done_at = now(), progress = coalesce(progress, '{}'::jsonb) || jsonb_build_object('text', 'Researching.', 'approve', jsonb_build_object('state', 'done', 'kind', 'action', 'title', 'Research keywords', 'line', 'Paid', 'jobId', $2::text)) where id::text = $1")
        .bind(&s1).bind(&failed).execute(&w.db).await.expect("approved");
    crate::api::actions::goal::finished(&w.db, &s1).await;
    crate::api::actions::goal::finished(&w.db, &failed).await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("failed"));
    // The Work card the runner leaves for it.
    let card = crate::api::actions::runs::failed_card(
        &failed,
        "search.keywordResearch",
        &input,
        "The connection dropped",
        false,
    );
    crate::api::actions::work::put_need_db(&w.db, &w.co, &card)
        .await
        .expect("card");
    let (s, r) = post(
        &w.app,
        "frame.decideWork",
        json!({ "id": card["id"] }),
        &w.ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let again = r["jobId"].as_str().expect("the new run").to_owned();
    assert_eq!(
        w.step_state(&plan, 1, 1).await.as_deref(),
        Some("running"),
        "Try again opens the plan's step again"
    );
    let owner: Option<String> =
        sqlx::query_scalar("select plan_id::text from jobs where id::text = $1")
            .bind(&again)
            .fetch_one(&w.db)
            .await
            .expect("owner");
    assert_eq!(
        owner.as_deref(),
        Some(plan.as_str()),
        "the new run is the plan's work"
    );
    w.ends_done(&again, "Found 30 keywords").await;
    assert_eq!(
        w.step_state(&plan, 1, 1).await.as_deref(),
        Some("done"),
        "the new run settles the step"
    );
    assert_eq!(
        w.queued("plan.advance").await.len(),
        1,
        "the next step starts"
    );
}

/// Continue added the step's whole estimate to what the attempt had already spent, so a step
/// whose paid work was done (and charged) couldn't carry on near the limit, though carrying on buys nothing itself.
#[tokio::test]
async fn area_plans_continue_never_buys_a_paid_step_again() {
    let Some(w) = world("cpbudget").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-ap-budget", PRICED).await;
    let priced: Option<f64> = sqlx::query_scalar(
        "select (steps->0->>'costUsd')::float8 from goal_plans where id::text = $1",
    )
    .bind(&plan)
    .fetch_one(&w.db)
    .await
    .expect("steps");
    assert_eq!(priced, Some(0.04), "the step is priced");
    let s1 = w.step_job(&plan, 1, 1).await.expect("step 1");
    // The approved picture was made and charged $0.04 while the answer streamed.
    let made: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input, cost_usd, done_at) values ($1::uuid, 'search.keywordResearch', 'done', $2, 0.04, now()) returning id::text",
    )
    .bind(&w.co)
    .bind(json!({ "seed": "pictures", "askJob": s1 }))
    .fetch_one(&w.db)
    .await
    .expect("paid work");
    w.stopped(&s1).await;
    crate::api::actions::goal::finished(&w.db, &made).await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("failed"));
    let (s, r) = w.continue_on(&s1).await;
    assert_eq!(s, StatusCode::OK, "carrying on buys nothing: {r}");
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("running"));
}

/// A plan step's scheduled hand-off answer was stopped, and its Continue didn't claim the step (Continue
/// found the plan only by a `plan:` key or `input.attempt`, and the hand-off's answer has a `task:` key). The
/// continuation finished, but the step stayed failed and the plan stranded. Now Continue finds the step in the work
/// graph, opens it again under the plan's lock, and completion reads the Continue in place of the stopped answer.
#[tokio::test]
async fn review12_continue_on_a_delegated_answer_moves_the_plan() {
    let Some(w) = world("c12deleg").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-r12-deleg", TWO_STEPS).await;
    let s1 = w.step_job(&plan, 1, 1).await.expect("step 1");
    let task: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input) values ($1::uuid, 'plan.task', 'queued', $2) returning id::text",
    )
    .bind(&w.co)
    .bind(json!({ "agent": "creatives", "ask": "Draw this week's pictures", "userId": w.ann, "askJob": s1 }))
    .fetch_one(&w.db)
    .await
    .expect("task");
    sqlx::query("update jobs set state = 'done', done_at = now(), progress = coalesce(progress, '{}'::jsonb) || jsonb_build_object('text', 'Ran the schedule.', 'approve', jsonb_build_object('state', 'done', 'kind', 'action', 'title', 'Run Weekly pictures now', 'line', 'Free', 'jobId', $2::text)) where id::text = $1")
        .bind(&s1).bind(&task).execute(&w.db).await.expect("approved");
    w.run(&task).await;
    assert_eq!(w.job_state(&task).await, "done");
    let answer: String = sqlx::query_scalar(
        "select id::text from jobs where company_id = $1::uuid and kind = 'chief.ask' and client_key like 'task:%' order by created_at desc limit 1",
    )
    .bind(&w.co)
    .fetch_one(&w.db)
    .await
    .expect("delegated answer");
    w.stopped(&answer).await;
    assert_eq!(
        w.step_state(&plan, 1, 1).await.as_deref(),
        Some("failed"),
        "a stopped hand-off stops the step"
    );
    let (s, r) = w.continue_on(&answer).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let cont = r["id"].as_str().expect("continue").to_owned();
    assert_eq!(
        w.step_state(&plan, 1, 1).await.as_deref(),
        Some("running"),
        "Continue opens the step again"
    );
    w.ends_done(&cont, "Drew the pictures").await;
    assert_eq!(
        w.step_state(&plan, 1, 1).await.as_deref(),
        Some("done"),
        "the Continue settles the step in place of the stopped answer"
    );
    assert_eq!(
        w.queued("plan.advance").await.len(),
        1,
        "the next step starts"
    );
}

/// The Continue of a step's stopped answer failed: Continue on that answer again replaces both, so the failed one
/// doesn't fail the step when the newer one is done; and once carried on for good, it isn't carried on twice.
#[tokio::test]
async fn area_plans_continue_again_after_a_failed_continue_moves_the_plan() {
    let Some(w) = world("ctwice").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-ap-twice", TWO_STEPS).await;
    let s1 = w.step_job(&plan, 1, 1).await.expect("step 1");
    w.stopped(&s1).await;
    let (s, r) = w.continue_on(&s1).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let first = r["id"].as_str().expect("continue").to_owned();
    sqlx::query("update jobs set state = 'failed', done_at = now(), error = 'The connection dropped' where id::text = $1")
        .bind(&first)
        .execute(&w.db)
        .await
        .expect("fail");
    crate::api::actions::goal::finished(&w.db, &first).await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("failed"));
    let (s, r) = w.continue_on(&s1).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let second = r["id"].as_str().expect("continue again").to_owned();
    w.ends_done(&second, "Finished it").await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("done"));
    let (s, r) = w.continue_on(&s1).await;
    assert_ne!(s, StatusCode::OK, "carried on already: {r}");
}

/// A card made by a job that finished (its next move) names that job as its source: its button starts the next move,
/// and isn't taken for a retry of the finished job. A second click on a real Try again gives the same new run.
#[tokio::test]
async fn area_plans_work_buttons_retry_only_failed_runs_and_once() {
    let Some(w) = world("cpcards").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-ap-cards", TWO_STEPS).await;
    let s1 = w.step_job(&plan, 1, 1).await.expect("step 1");
    w.ends_done(&s1, "Research done").await;
    let next = json!({ "id": "next-move", "agent": "search", "grp": "needs", "title": "Research more", "source": format!("job:{s1}"),
        "primary": { "label": "Research" }, "action": { "kind": "job", "job": "search.keywordResearch", "input": { "seed": "more" } } });
    crate::api::actions::work::put_need_db(&w.db, &w.co, &next)
        .await
        .expect("card");
    let (s, r) = post(
        &w.app,
        "frame.decideWork",
        json!({ "id": "next-move" }),
        &w.ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "the next move starts: {r}");
    let failed: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input, error, done_at) values ($1::uuid, 'search.keywordResearch', 'failed', '{\"seed\": \"x\"}', 'boom', now()) returning id::text",
    )
    .bind(&w.co)
    .fetch_one(&w.db)
    .await
    .expect("failed work");
    let card = crate::api::actions::runs::failed_card(
        &failed,
        "search.keywordResearch",
        &json!({ "seed": "x" }),
        "boom",
        false,
    );
    let mut ids = vec![];
    for _ in 0..2 {
        // The card put back: an older window still showing it.
        crate::api::actions::work::put_need_db(&w.db, &w.co, &card)
            .await
            .expect("card");
        sqlx::query(
            "update needs_attention set grp = 'needs' where company_id = $1::uuid and id = $2",
        )
        .bind(&w.co)
        .bind(card["id"].as_str())
        .execute(&w.db)
        .await
        .expect("open");
        let (s, r) = post(
            &w.app,
            "frame.decideWork",
            json!({ "id": card["id"] }),
            &w.ca,
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{r}");
        ids.push(r["jobId"].as_str().expect("run").to_owned());
    }
    assert_eq!(ids[0], ids[1], "one new run, however often it's clicked");
}

/// : a
/// skipped run shows a card in the Chief's chat and on the plan card with three choices; nothing runs until one is
/// picked; each choice goes through the plan's own start; a second pick is "already answered"; a viewer can't pick.
#[tokio::test]
async fn a_skipped_run_asks_the_person_and_runs_only_on_their_choice() {
    let Some(w) = world("skipask").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let chat = "c-skipask";
    let plan = w.started(chat, WEEKLY_ONE).await;
    // Step 1 of run 1 stopped (its answer failed).
    sqlx::query("update goal_plan_runs set state = 'failed' where plan_id = $1::uuid and round = 1 and n = 1")
        .bind(&plan).execute(&w.db).await.expect("failed");
    sqlx::query("update jobs set state = 'failed', done_at = now() where company_id = $1::uuid and client_key like 'plan:%:r1:s1'")
        .bind(&w.co).execute(&w.db).await.expect("answer failed");
    let due = |k: String| {
        let (db, co, plan) = (w.db.clone(), w.co.clone(), plan.clone());
        async move {
            sqlx::query_scalar::<_, String>(
                "insert into jobs (company_id, kind, state, input, client_key) values ($1::uuid, 'plan.round', 'queued', $2, $3) returning id::text",
            )
            .bind(&co)
            .bind(json!({ "plan": plan, "clientKey": k }))
            .bind(&k)
            .fetch_one(&db)
            .await
            .expect("round job")
        }
    };
    let occ1 = format!("schedule:plan:{plan}:1");
    w.run(&due(occ1.clone()).await).await;
    assert_eq!(w.plan_row(&plan).await.1, 1, "skipped: still run 1");
    // The Chief's chat: the line, then its card with the choices.
    let page = view(&w.app, "chief.chat", &format!("?chatId={chat}"), &w.ca).await;
    let row = page["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .find(|r| r["skip"].is_object())
        .unwrap_or_else(|| panic!("a skip card in the chat: {page}"))
        .clone();
    assert!(
        row["text"]
            .as_str()
            .unwrap_or("")
            .contains("What should I do?"),
        "{row}"
    );
    assert_eq!(row["skip"]["occurrence"], json!(occ1));
    assert_eq!(row["skip"]["open"], json!(true));
    assert!(
        row["skip"]["why"]
            .as_str()
            .unwrap_or("")
            .contains("step 1 stopped"),
        "{row}"
    );
    // The plan card too.
    let plans = view(&w.app, "chief.plans", "", &w.ca).await;
    let card = plans["rows"]
        .as_array()
        .expect("plans")
        .iter()
        .find(|p| p["id"] == json!(plan))
        .expect("card")
        .clone();
    assert_eq!(card["skip"]["occurrence"], json!(occ1), "{card}");
    // Nothing ran meanwhile: no new step job, no new round.
    assert_eq!(w.count("select count(*) from jobs where company_id = $1::uuid and client_key like 'plan:%:r2:%'").await, 0);
    // A viewer can't choose.
    let (s, _) = post(
        &w.app,
        "chief.skipChoice",
        json!({ "plan": plan, "occurrence": occ1, "choice": "anyway" }),
        &w.cv,
    )
    .await;
    assert_ne!(s, StatusCode::OK);
    // A made-up choice is refused.
    let (s, _) = post(
        &w.app,
        "chief.skipChoice",
        json!({ "plan": plan, "occurrence": occ1, "choice": "run" }),
        &w.ca,
    )
    .await;
    assert_ne!(s, StatusCode::OK);

    // 1. Finish the last run first: the stopped step is tried again (attempt 2), no new round.
    let (s, r) = post(
        &w.app,
        "chief.skipChoice",
        json!({ "plan": plan, "occurrence": occ1, "choice": "finish" }),
        &w.ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(r["choice"], json!("finish"));
    assert_eq!(w.plan_row(&plan).await.1, 1);
    assert_eq!(
        w.step_state(&plan, 1, 1).await.as_deref(),
        Some("running"),
        "step 1 tried again"
    );
    assert_eq!(w.count("select count(*) from jobs where company_id = $1::uuid and client_key like 'plan:%:r1:s1:t1'").await, 1, "a new attempt");
    // Answered once: a second click (or the other choice) changes nothing.
    let (s, r) = post(
        &w.app,
        "chief.skipChoice",
        json!({ "plan": plan, "occurrence": occ1, "choice": "anyway" }),
        &w.ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(r["already"], json!(true));
    assert_eq!(
        w.plan_row(&plan).await.1,
        1,
        "no new run from a second click"
    );
    let page = view(&w.app, "chief.chat", &format!("?chatId={chat}"), &w.ca).await;
    let row = page["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .find(|r| r["skip"].is_object())
        .expect("card")
        .clone();
    assert_eq!(row["skip"]["choice"], json!("finish"));
    assert_eq!(row["skip"]["open"], json!(false));
    let plans = view(&w.app, "chief.plans", "", &w.ca).await;
    let card = plans["rows"]
        .as_array()
        .expect("plans")
        .iter()
        .find(|p| p["id"] == json!(plan))
        .expect("card")
        .clone();
    assert!(
        card["skip"].is_null(),
        "answered: off the plan card: {card}"
    );

    // 2. Still unfinished at the next due run: skipped again. Run the new one now anyway: run 2 starts now.
    let occ2 = format!("schedule:plan:{plan}:2");
    w.run(&due(occ2.clone()).await).await;
    assert_eq!(w.plan_row(&plan).await.1, 1);
    let (s, r) = post(
        &w.app,
        "chief.skipChoice",
        json!({ "plan": plan, "occurrence": occ2, "choice": "anyway" }),
        &w.ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(w.plan_row(&plan).await.1, 2, "run 2 began");
    w.advances().await;
    let went: Vec<(String, Option<String>, Option<String>)> = sqlx::query_as(
        "select state, note, error from jobs where company_id = $1::uuid and kind = 'plan.advance' order by created_at",
    )
    .bind(&w.co)
    .fetch_all(&w.db)
    .await
    .expect("advances");
    assert!(
        w.step_job(&plan, 2, 1).await.is_some(),
        "run 2's step 1 handed on: {went:?}"
    );

    // 3. Skip this one: nothing runs.
    let occ3 = format!("schedule:plan:{plan}:3");
    w.run(&due(occ3.clone()).await).await;
    assert_eq!(
        w.plan_row(&plan).await.1,
        2,
        "run 2 isn't finished: skipped"
    );
    let (s, r) = post(
        &w.app,
        "chief.skipChoice",
        json!({ "plan": plan, "occurrence": occ3, "choice": "skip" }),
        &w.ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    w.advances().await;
    assert_eq!(w.plan_row(&plan).await.1, 2);
    assert_eq!(w.count("select count(*) from jobs where company_id = $1::uuid and client_key like 'plan:%:r3:%'").await, 0);
    // A skip from an older run can't start anything now.
    let (s, _) = post(
        &w.app,
        "chief.skipChoice",
        json!({ "plan": plan, "occurrence": "schedule:none", "choice": "anyway" }),
        &w.ca,
    )
    .await;
    assert_ne!(s, StatusCode::OK);
}

///. A plan for an outcome goal with every step in one
/// agent goes back to the Chief to plan across channels; across channels it's a plan card.
#[tokio::test]
async fn a_meetings_goal_plans_across_agents() {
    let Some(w) = world("meetco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let narrow = r#"{"use": "plan_goal", "args": {"goal": "Get me 10 meetings with fintech marketing leaders", "title": "10 meetings",
      "steps": [{"agent": "outbound", "what": "Build the list"}, {"agent": "outbound", "what": "Write the sequence"}, {"agent": "outbound", "what": "Send after a yes"}]}}"#;
    let broad = r#"{"use": "plan_goal", "args": {"goal": "Get me 10 meetings with fintech marketing leaders", "title": "10 meetings",
      "steps": [{"agent": "search", "what": "A comparison article for what fintech marketers search"},
                {"agent": "linkedin", "what": "Two posts a week for fintech marketing leaders"},
                {"agent": "outbound", "what": "A list and a sequence, sent after your yes"},
                {"agent": "abm", "what": "The top 25 accounts with ads"}]}}"#;
    script::set(&w.co, &[narrow, broad, r#"{"answer": "Plan below."}"#]);
    let a = w
        .ask(
            "chief",
            "Get me 10 meetings with fintech marketing leaders",
            "c-meet",
        )
        .await;
    let p = w.run(&a).await;
    let id = p["plan"]["id"]
        .as_str()
        .unwrap_or_else(|| panic!("a plan: {p}"));
    let agents: Vec<String> = sqlx::query_scalar(
        "select distinct s->>'agent' from goal_plans, jsonb_array_elements(steps) s where id::text = $1",
    )
    .bind(id)
    .fetch_all(&w.db)
    .await
    .expect("agents");
    assert!(
        agents.len() > 1,
        "the meetings plan spans more than one agent: {agents:?}"
    );
    assert_eq!(
        w.count("select count(*) from goal_plans where company_id = $1::uuid")
            .await,
        1,
        "the narrow plan was never kept"
    );
    // A plan the person shaped, all in one agent, is shown just as they asked: the Chief gets advice beside it, never a refusal.
    script::set(
        &w.co,
        &[
            r#"{"use": "plan_goal", "args": {"goal": "10 more meetings, only by cold email", "title": "Cold email", "steps": [{"agent": "outbound", "what": "Find 100 people"}, {"agent": "outbound", "what": "Write 3 emails"}]}}"#,
            r#"{"answer": "Here's the plan."}"#,
        ],
    );
    let a = w
        .ask("chief", "10 more meetings, only by cold email", "c-one")
        .await;
    let p = w.run(&a).await;
    assert!(p["plan"]["id"].is_string(), "{p}");
    assert_eq!(
        w.count("select count(*) from goal_plans where company_id = $1::uuid")
            .await,
        2
    );
    // The Chief's prompt says so, and offers the ready-made plans.
    let sys = crate::api::actions::chat_tools::goals_prompt_for_test();
    assert!(sys.contains("think across channels"), "{sys}");
    for n in ["Build a content system", "Build a video system"] {
        assert!(sys.contains(n), "{n}");
    }
    // Nobody is offered a cartoon; whoever thinks of one gets it (the test below).
    assert!(!sys.to_lowercase().contains("cartoon"), "{sys}");
}

/// "if I come up with something like that and build a workflow around it, it should allow me to do
/// it." A cartoon series invented in chat, "post Monday, Wednesday and Friday at 8": planned as said, on its own days in
/// the company's time zone, and each picture goes on its post's draft, where it shows and is posted from.
#[tokio::test]
async fn a_cartoon_series_invented_in_chat_repeats_and_its_picture_goes_with_the_post() {
    let Some(mut w) = world("toons").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let dir = std::env::temp_dir().join(format!("gtm-toons-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    w.api.ads.files = gtm_files::Store {
        r2: None,
        local: dir.clone(),
        production: false,
    };
    sqlx::query("update workspaces set tz = 'America/Chicago' where id = $1::uuid")
        .bind(&w.co)
        .execute(&w.db)
        .await
        .expect("tz");
    let chat = "c-toons";
    let plan = w
        .started(
            chat,
            r#"{"use": "plan_goal", "args": {"goal": "A cartoon about a sales rep, post Monday, Wednesday and Friday at 8", "title": "Pipeline Pals",
              "steps": [{"agent": "creatives", "what": "Draw this episode's cartoon", "play": "creatives.ads", "count": 1}, {"agent": "linkedin", "what": "Write its post"}],
              "repeat": {"frequency": "weekly", "weekdays": [1, 3, 5], "times": ["08:00"]}}}"#,
        )
        .await;
    let repeat: Value = sqlx::query_scalar("select repeat from goal_plans where id::text = $1")
        .bind(&plan)
        .fetch_one(&w.db)
        .await
        .expect("repeat");
    assert_eq!(repeat["weekdays"], json!([1, 3, 5]), "{repeat}");
    let next = |db: gtm_db::PgPool, id: String| async move {
        let (f, tz, at): (String, String, chrono::DateTime<chrono::Utc>) =
            sqlx::query_as("select frequency, tz, next_at from agent_schedules where id = $1")
                .bind(id)
                .fetch_one(&db)
                .await
                .expect("schedule");
        (f, tz.clone(), gtm_areas::b::schedules::fmt_when_in(at, &tz))
    };
    let (f, tz, at) = next(w.db.clone(), format!("plan:{plan}")).await;
    assert_eq!((f.as_str(), tz.as_str()), ("custom", "America/Chicago"));
    assert!(
        ["Mon 08:00", "Wed 08:00", "Fri 08:00"].contains(&at.as_str()),
        "{at}"
    );
    let v = view(&w.app, "frame.schedules", "", &w.ca).await;
    assert!(v.to_string().contains("Mon, Wed and Fri 08:00"), "{v}");
    let plans = view(&w.app, "chief.plans", "", &w.ca).await;
    assert_eq!(
        plans["rows"][0]["when"], "Mon, Wed and Fri 08:00",
        "{plans}"
    );
    // About 13 runs a month at $0.01.
    assert_eq!(plans["rows"][0]["monthUsd"], json!(0.13), "{plans}");

    // This run's cartoon is made (as the picture job keeps it), then the LinkedIn step writes the post.
    let key = format!("ads/{}/ep1-0.jpg", w.co);
    w.api
        .ads
        .files
        .put(&key, b"the cartoon", "image/jpeg")
        .await
        .expect("file");
    let made = json!({ "id": "ep1-0", "kind": "image", "headline": "Pipeline Pending", "brief": "A rep buried in spreadsheets", "size": "li-1x1",
        "key": key, "state": "draft", "maker": "cartoon", "plan": plan, "round": 1, "t": 1 });
    crate::api::actions::outbound_jobs::edit_gtm(&w.db, &w.co, "test", |g| {
        g["creatives"] = json!({ "made": [made.clone()] });
    })
    .await
    .expect("made");
    let step: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, input, state, created_by, plan_id, plan_round, plan_step, plan_attempt)
         values ($1::uuid, 'chief.ask', jsonb_build_object('agent', 'linkedin', 'ask', 'Write its post', 'userId', $2::text, 'chatId', 'plan-li'), 'queued', $2::uuid, $3::uuid, 1, 2, 0) returning id::text",
    )
    .bind(&w.co)
    .bind(&w.ann)
    .bind(&plan)
    .fetch_one(&w.db)
    .await
    .expect("step 2");
    script::set(
        &w.co,
        &[
            r#"{"use": "save_draft", "args": {"kind": "post", "title": "Episode 1", "body": "Every rep knows this Monday."}}"#,
            r#"{"answer": "Saved."}"#,
        ],
    );
    w.run(&step).await;
    let doc: Value =
        sqlx::query_scalar("select doc from company_state where company_id = $1 and key = 'gtm'")
            .bind(&w.co)
            .fetch_one(&w.db)
            .await
            .expect("doc");
    let post = &doc["social"]["posts"][0];
    assert_eq!(post["kind"], "image", "{doc}");
    let ig = doc["social"]["infographics"]
        .as_array()
        .and_then(|a| a.iter().find(|x| x["id"] == post["infographicId"]))
        .unwrap_or_else(|| panic!("the post's picture: {doc}"));
    // The very file LinkedIn is given when the post goes out (social/publish.rs `pictures`).
    let k = ig["versions"][0]["keys"][0].as_str().expect("key");
    assert_eq!(
        gtm_areas::infographics::read_company_image(&w.api.ads.files, &w.co, k)
            .await
            .as_deref(),
        Some(&b"the cartoon"[..])
    );
    // A second save changes nothing twice; a picture the person took off stays off.
    let on = crate::api::actions::creatives_make::attach_pictures(&w.api, &w.co, &plan, 1)
        .await
        .expect("again");
    assert_eq!(on.len(), 1);
    crate::api::actions::outbound_jobs::edit_gtm(&w.db, &w.co, "test", |g| {
        g["social"]["posts"][0]["infographicId"] = Value::Null;
        g["social"]["posts"][0]["igOff"] = json!(true);
    })
    .await
    .expect("off");
    let on = crate::api::actions::creatives_make::attach_pictures(&w.api, &w.co, &plan, 1)
        .await
        .expect("off");
    assert!(on.is_empty(), "{on:?}");

    // "At 10 instead": only the time changes, on the plan and its schedule. "Repeat" left empty changes nothing.
    script::set(
        &w.co,
        &[
            r#"{"use": "update_plan", "args": {"repeat": {"times": ["10:00"]}}}"#,
            r#"{"use": "update_plan", "args": {"repeat": {}, "limit_usd": 9}}"#,
            r#"{"answer": "Done."}"#,
        ],
    );
    let a = w.ask("chief", "make it 10 instead", chat).await;
    w.run(&a).await;
    let plans = view(&w.app, "chief.plans", "", &w.ca).await;
    assert_eq!(
        plans["rows"][0]["when"], "Mon, Wed and Fri 10:00",
        "{plans}"
    );
    let (_, _, at) = next(w.db.clone(), format!("plan:{plan}")).await;
    assert!(at.ends_with("10:00"), "{at}");
    // Skip next, then undo, in Work: the next of its days, and back.
    let sid = format!("plan:{plan}");
    let (s, r) = post_ok(&w, "frame.skipSchedule", json!({ "id": sid })).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_ne!(next(w.db.clone(), sid.clone()).await.2, at);
    // The editor saves its whole value back: the days stay, and the plan says the same.
    let (s, r) = post_ok(&w, "frame.updateSchedule", json!({ "id": sid, "value": { "frequency": "custom", "unit": "week", "every": 1, "weekdays": [2, 4], "times": ["10:00"], "time": "10:00", "on": true } })).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let plans = view(&w.app, "chief.plans", "", &w.ca).await;
    assert_eq!(plans["rows"][0]["when"], "Tue and Thu 10:00", "{plans}");

    // What isn't understood goes back to the AI, and nothing is planned to run once instead.
    let before = w
        .count("select count(*) from goal_plans where company_id = $1::uuid")
        .await;
    script::set(
        &w.co,
        &[
            r#"{"use": "plan_goal", "args": {"goal": "x", "steps": [{"agent": "linkedin", "what": "Post"}], "repeat": {"frequency": "every full moon"}}}"#,
            r#"{"use": "create_schedule", "args": {"agent": "linkedin", "what": "Post", "name": "Bad day", "frequency": "weekly", "weekday": "Funday"}}"#,
            r#"{"use": "create_schedule", "args": {"agent": "linkedin", "what": "Say how the quarter went", "name": "Quarter end", "frequency": "monthly", "every": 3, "monthDay": 31, "time": "16:00"}}"#,
            r#"{"answer": "How often did you mean?"}"#,
        ],
    );
    let a = w.ask("chief", "post at every full moon", "c-moon").await;
    w.run(&a).await;
    assert_eq!(
        w.count("select count(*) from goal_plans where company_id = $1::uuid")
            .await,
        before
    );
    assert_eq!(
        w.count(
            "select count(*) from agent_schedules where company_id = $1::uuid and name = 'Bad day'"
        )
        .await,
        0
    );
    let v = view(&w.app, "frame.schedules", "", &w.ca).await;
    assert!(
        v.to_string().contains("Every 3 months on the 31st 16:00"),
        "{v}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

async fn post_ok(w: &W, name: &str, b: Value) -> (StatusCode, Value) {
    post(&w.app, name, b, &w.ca).await
}

// ---- Writing on the person's own AI key ----------------------------------------------

const WRITING_ONLY: &str = r#"{"use": "plan_goal", "args": {"goal": "A post", "title": "One good post", "limit_usd": 0,
  "steps": [{"agent": "linkedin", "what": "Write the post"}]}}"#;

impl W {
    /// Ann chats on her own AI key, billed per token.
    async fn own_ai_key(&self) {
        let sealed = gtm_areas::abm_linkedin::util::seal(
            &gtm_areas::abm_linkedin::util::abm_key_from_env(),
            &gtm_areas::b::ai::key_ctx(&self.ann, "anthropic"),
            &json!("sk-test-never-sent"),
        )
        .expect("seal");
        sqlx::query("insert into ai_keys (user_id, provider, key_sealed, hint, model) values ($1, 'anthropic', $2, '0000', 'claude-opus-5-6')")
            .bind(&self.ann)
            .bind(&sealed)
            .execute(&self.db)
            .await
            .expect("key");
    }
    async fn plan_card(&self, plan: &str) -> Value {
        gtm_areas::b::goal_plans::card(&self.db, &self.co, plan, None)
            .await
            .expect("card")
            .expect("plan")
    }
    /// What one answer on that key holds, for `job`: let through or refused (never sent).
    async fn write_hold(&self, job: &str) -> Result<(), String> {
        let usd = gtm_ai::metered::ceiling_usd("claude-opus-5-6", 10_000.0, 16_000);
        gtm_engine::ledger::for_job(
            job,
            gtm_ai::metered::hold(&self.co, "anthropic:claude-opus-5-6", usd, true, None),
        )
        .await
        .map(|_| ())
    }
    async fn raise(&self, plan: &str) {
        let c = self.plan_card(plan).await;
        let (s, r) = post(
            &self.app,
            "chief.raisePlanLimit",
            json!({ "id": plan, "from": c["limitUsd"], "to": c["raiseTo"] }),
            &self.ca,
        )
        .await;
        assert_eq!(s, StatusCode::OK, "{r} {c}");
        // The card on screen stays the newest one (a new version would fold it, with none below it).
        assert_eq!(self.plan_card(plan).await["version"], c["version"]);
        self.advances().await;
    }
}

/// On a key the card prices the writing and the limit has room for it, never under $1; the person may change the limit
/// before the yes. Signed in to Claude Code or Codex the same plan is free with a $0 limit.
#[tokio::test]
async fn final2_a_writing_plan_on_a_key_has_room_to_write() {
    let Some(w) = world("keyplan").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let free = w.started("c-free", WRITING_ONLY).await;
    let c = w.plan_card(&free).await;
    assert_eq!(c["steps"][0]["cost"], json!("Free (your AI)"), "{c}");
    assert_eq!(
        (c["limitUsd"].as_f64(), c["firstUsd"].as_f64()),
        (Some(0.0), Some(0.0)),
        "{c}"
    );
    assert!(w.step_job(&free, 1, 1).await.is_some(), "it starts");

    w.own_ai_key().await;
    let plan = w.started("c-key", WRITING_ONLY).await;
    let c = w.plan_card(&plan).await;
    let cost = c["steps"][0]["cost"].as_str().unwrap_or("").to_owned();
    assert!(cost.starts_with("Writing on your AI key, about $0."), "{c}");
    assert!(c["limitUsd"].as_f64().is_some_and(|l| l >= 1.0), "{c}");
    let job = w.step_job(&plan, 1, 1).await.expect("it starts");
    w.write_hold(&job).await.expect("its answer fits the limit");

    // The limit as typed on the card is the one the plan starts with.
    script::set(&w.co, &[WRITING_ONLY, r#"{"answer": "Plan below."}"#]);
    let a = w.ask("chief", "a goal", "c-typed").await;
    let id = w.run(&a).await["plan"]["id"]
        .as_str()
        .expect("plan")
        .to_owned();
    let (s, r) = post(
        &w.app,
        "chief.startPlan",
        json!({ "id": id, "version": 1, "limitUsd": 7 }),
        &w.ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(w.plan_card(&id).await["limitUsd"].as_f64(), Some(7.0));
}

/// A plan approved at $0 before its writing had a price: it stops with the higher limit to say yes to, and carries on
/// from there: paused before a step, or stopped inside one.
#[tokio::test]
async fn final2_an_old_free_plan_on_a_key_offers_a_higher_limit() {
    let Some(w) = world("oldfree").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    // Step 1 was handed on while it was free; its answer is written on the key.
    let plan = w.started("c-old", TWO_STEPS).await;
    assert_eq!(w.plan_card(&plan).await["limitUsd"].as_f64(), Some(0.0));
    let s1 = w.step_job(&plan, 1, 1).await.expect("step 1");
    w.own_ai_key().await;
    script::set(&w.co, &[]);
    let _ = crate::api::actions::runner::run_job(&w.api, &s1).await;
    assert_eq!(
        w.step_state(&plan, 1, 1).await.as_deref(),
        Some("failed"),
        "$0 can't pay for it"
    );
    let c = w.plan_card(&plan).await;
    assert!(c["raiseTo"].as_f64().is_some_and(|x| x >= 1.0), "{c}");
    assert!(
        w.chat_lines("c-old")
            .await
            .iter()
            .any(|l| l.contains("stopped at the plan's limit") && l.contains("raise the limit"))
    );
    w.raise(&plan).await;
    let again: String = sqlx::query_scalar("select id::text from jobs where client_key = $1")
        .bind(format!("plan:{plan}:r1:s1:t1"))
        .fetch_one(&w.db)
        .await
        .expect("step 1 starts again by itself");
    w.write_hold(&again).await.expect("now it fits");
    assert!(w.plan_card(&plan).await["raiseTo"].is_null());

    // The next plan like it pauses before its first step instead.
    let plan = w.started("c-old-2", WRITING_ONLY).await;
    sqlx::query("update goal_plans set limit_usd = 0, round = 1 where id::text = $1")
        .bind(&plan)
        .execute(&w.db)
        .await
        .expect("old");
    sqlx::query("delete from goal_plan_runs where plan_id::text = $1")
        .bind(&plan)
        .execute(&w.db)
        .await
        .expect("not started");
    crate::api::actions::goal::advance(&w.api, &w.co, &w.ann, &plan, 1, None)
        .await
        .expect("advance");
    assert_eq!(w.plan_row(&plan).await.0, "paused");
    let c = w.plan_card(&plan).await;
    assert!(
        c["pausedWhy"]
            .as_str()
            .is_some_and(|x| x.contains("writing on your AI key")),
        "{c}"
    );
    w.raise(&plan).await;
    assert_eq!(w.plan_row(&plan).await.0, "running");
}

// ---- the switch and a monthly budget (080) ------------------------------------------------------------------

/// The plan's switch would approve it, but the budget that pays for it is used up: the card waits for the person and
/// says which budget; with room again the next card is approved by itself, paid from that budget.
#[tokio::test]
async fn spend_switch_never_passes_a_monthly_budget() {
    let Some(w) = world("autobudget").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.plan_with_limit("c-auto-budget", 5.0).await;
    w.switch(&plan, json!({ "on": true })).await;
    sqlx::query("insert into spend_budgets (id, company_id, name, limit_usd, everyone, areas) values ('b-search', $1::uuid, 'Research', 0.01, true, '{search}')")
        .bind(&w.co)
        .execute(&w.db)
        .await
        .expect("budget");
    let (ask, _) = w.paid_card(&plan, "contract software").await;
    let a = w.progress(&ask).await["approve"].clone();
    assert_eq!(a["state"], json!("asked"), "{a}");
    assert!(
        a["autoNote"]
            .as_str()
            .unwrap_or("")
            .contains("Research is used up"),
        "{a}"
    );
    assert!(w.queued("search.keywordResearch").await.is_empty());

    sqlx::query("update spend_budgets set limit_usd = 5 where id = 'b-search'")
        .execute(&w.db)
        .await
        .expect("room");
    let (ask, _) = w.paid_card(&plan, "clm software").await;
    let a = w.progress(&ask).await["approve"].clone();
    assert!(a["auto"].is_number(), "{a}");
}

///: a finished one-time plan is a playbook: it is in the sidebar's list, and "Run it again" does every step once
/// more in a new round. A repeating one isn't "done", and a stopped one doesn't come back.
#[tokio::test]
async fn a_finished_plan_runs_again_and_is_a_playbook() {
    let Some(w) = world("runagain").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let chat = "c-again";
    let plan = w.started(chat, TWO_STEPS).await;
    let list = view(&w.app, "chief.playbookList", "", &w.ca).await;
    assert_eq!(
        list["rows"][0]["id"],
        json!(format!("plan:{plan}")),
        "{list}"
    );
    for n in 1..=2 {
        let s = w.step_job(&plan, 1, n).await.expect("handed on");
        script::set(&w.co, &[r#"{"answer": "Done it."}"#]);
        w.run(&s).await;
        w.advances().await;
    }
    sqlx::query("update goal_plans set repeat = null where id::text = $1")
        .bind(&plan)
        .execute(&w.db)
        .await
        .expect("once");
    crate::api::actions::goal::sweep(&w.db).await;
    w.advances().await;
    sqlx::query("update goal_plans set state = 'done' where id::text = $1")
        .bind(&plan)
        .execute(&w.db)
        .await
        .expect("done");
    let v: i32 = sqlx::query_scalar("select version from goal_plans where id::text = $1")
        .bind(&plan)
        .fetch_one(&w.db)
        .await
        .expect("v");
    let go = |c: String| {
        let app = w.app.clone();
        let plan = plan.clone();
        async move {
            post(
                &app,
                "chief.startPlan",
                json!({ "id": plan, "version": v }),
                &c,
            )
            .await
        }
    };
    assert_ne!(go(w.cv.clone()).await.0, StatusCode::OK, "a viewer can't");
    let (s, r) = go(w.ca.clone()).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(w.plan_row(&plan).await, ("running".to_owned(), 2));
    // A second click while it runs starts nothing more.
    assert_eq!(go(w.ca.clone()).await.1["already"], json!(true));
    assert_eq!(w.plan_row(&plan).await.1, 2);
    w.advances().await;
    assert!(w.step_job(&plan, 2, 1).await.is_some(), "step 1 again");
    // Its own page asks for just this plan.
    let one = view(&w.app, "chief.plans", &format!("?id={plan}"), &w.ca).await;
    assert_eq!(one["rows"].as_array().map(Vec::len), Some(1));
}

/// The posts screen's buttons over the server: a viewer can't, an unreadable account says why, numbers given are kept,
/// a lesson's yes is kept, and the playbooks' order.
#[tokio::test]
async fn posts_and_lessons_over_the_server() {
    let Some(w) = world("ownposts").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let add = json!({ "platform": "linkedin", "handle": "linkedin.com/in/dana" });
    assert_ne!(
        post(&w.app, "chief.postAccountAdd", add.clone(), &w.cv)
            .await
            .0,
        StatusCode::OK
    );
    let (s, r) = post(&w.app, "chief.postAccountAdd", add, &w.ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let v = view(&w.app, "chief.posts", "", &w.ca).await;
    assert_eq!(
        v["summary"]["accounts"][0]["handle"],
        "https://www.linkedin.com/in/dana"
    );
    assert_eq!(
        v["rows"],
        json!([]),
        "made-up rows are never kept as theirs: {v}"
    );
    let rows: Vec<Value> = (0..3)
        .map(|i| json!({ "text": format!("Issue {i}"), "posted": "2026-12-01", "likes": i }))
        .collect();
    let (s, r) = post(
        &w.app,
        "chief.postResults",
        json!({ "platform": "Substack", "posts": rows }),
        &w.ca,
    )
    .await;
    assert_eq!((s, &r["saved"]), (StatusCode::OK, &json!(3)), "{r}");
    let (s, _) = post(
        &w.app,
        "chief.postResults",
        json!({ "platform": "substack", "posts": [{ "text": "x" }] }),
        &w.ca,
    )
    .await;
    assert_ne!(s, StatusCode::OK, "no numbers");
    let id: String = sqlx::query_scalar("insert into lessons (company_id, platform, rule) values ($1::uuid, 'substack', 'Tell a story') returning id::text")
        .bind(&w.co).fetch_one(&w.db).await.expect("lesson");
    let (s, r) = post(
        &w.app,
        "chief.lessonDecide",
        json!({ "id": id, "state": "on" }),
        &w.ca,
    )
    .await;
    assert_eq!((s, &r["rule"]), (StatusCode::OK, &json!("Tell a story")));
    let (s, _) = post(
        &w.app,
        "chief.playbookOrder",
        json!({ "ids": ["plan:x"] }),
        &w.ca,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
}

///: a playbook has its own goal. The Chief's reading of it is kept, the tool says whether where it's counted
/// is known or still to ask, their answer and the numbers they give are kept without changing the plan, and the
/// check-in leads with it. An open question isn't repeated every week.
#[tokio::test]
async fn a_playbook_keeps_its_goal_and_number() {
    use crate::api::actions::chat_mcp::{Grant, call};
    let Some(w) = world("goalnum").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-goal", TWO_STEPS).await;
    let job: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input, attempts, started_at, lease_owner, lease_fence, lease_expires_at, chat_id)
         values ($1::uuid, 'chief.ask', 'running', $2, 1, now(), 'boot-1', 1, now() + interval '5 minutes', 'c-goal') returning id::text",
    )
    .bind(&w.co)
    .bind(json!({ "chatId": "c-goal", "agent": "chief" }))
    .fetch_one(&w.db)
    .await
    .expect("job");
    let g = Grant {
        company: w.co.clone(),
        user: w.ann.clone(),
        agent: "chief".into(),
        agent_name: "Chief of staff".into(),
        ask: "this one is for booking demos".into(),
        ask_job: job.clone(),
        asked: std::sync::Mutex::new(None),
        fence: Some(1),
        replay_root: job.clone(),
    };
    let before = w.plan_row(&plan).await;
    let r = call(
        &w.api,
        &g,
        "update_plan",
        &json!({ "plan": plan, "result": { "kind": "demos" } }),
    )
    .await;
    let said = r.to_string();
    assert!(
        said.contains("nowhere") && said.contains("Demos booked"),
        "{r}"
    );
    let m = |w: &W| {
        let (app, ca) = (w.app.clone(), w.ca.clone());
        async move { view(&app, "chief.plans", "", &ca).await["rows"][0]["measure"].clone() }
    };
    assert_eq!(m(&w).await["ask"]["why"], "nowhere");
    // Their numbers: said in the chat, or typed on the card. That answers where it's counted.
    let r = call(
        &w.api,
        &g,
        "goal_number",
        &json!({ "plan": plan, "value": 4 }),
    )
    .await;
    assert!(r["isError"] != json!(true), "{r}");
    let now = m(&w).await;
    assert!(
        now["now"] == 4.0 && now["told"] == true && now["ask"].is_null(),
        "{now}"
    );
    let v = json!({ "id": plan, "value": 2, "day": "2020-01-01" });
    assert_ne!(
        post(&w.app, "chief.goalNumber", v.clone(), &w.cv).await.0,
        StatusCode::OK,
        "a viewer can't"
    );
    assert_eq!(
        post(&w.app, "chief.goalNumber", v, &w.ca).await.0,
        StatusCode::OK
    );
    assert_eq!(
        m(&w).await["now"],
        4.0,
        "a number from before it started isn't its doing"
    );
    assert_eq!(
        w.plan_row(&plan).await,
        before,
        "the plan itself is as it was"
    );
    // The check-in leads with it.
    let due = |days: i32| {
        let (db, plan) = (w.db.clone(), plan.clone());
        async move {
            sqlx::query("update goal_plans set check_at = now() - interval '1 minute', approved_at = now() - make_interval(days => $2) where id::text = $1")
                .bind(&plan).bind(days).execute(&db).await.expect("due");
            crate::api::actions::goal::sweep(&db).await;
        }
    };
    due(3).await;
    let last = w
        .chat_lines("c-goal")
        .await
        .into_iter()
        .rfind(|l| l.starts_with("Checking in"))
        .expect("line");
    assert!(
        last.contains("**. Demos booked since it started: 4."),
        "{last}"
    );
    // Another goal, not counted anywhere: asked at the first check-in, then left to the card.
    let (s, r) = post(
        &w.app,
        "chief.planGoalSet",
        json!({ "id": plan, "kind": "signups" }),
        &w.ca,
    )
    .await;
    assert!(
        s == StatusCode::OK && r["measure"]["ask"]["why"] == "nowhere",
        "{r}"
    );
    // (One check-in a day: each is read and taken away, as if days went by.)
    let mut asks = vec![];
    for days in [7, 14] {
        w.forget_checks().await;
        due(days).await;
        let l = w.chat_lines("c-goal").await;
        let l = l
            .iter()
            .rfind(|l| l.starts_with("Checking in"))
            .expect("line");
        asks.push(l.contains("Where do you see that number"));
    }
    assert_eq!(asks, [true, false]);
}
