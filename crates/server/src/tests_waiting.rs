//! Coming back days later on real Postgres: a card made overnight is approved in the morning or ten days
//! on; a late yes is checked first (the price, the draft, the plan, the tool) and never runs on stale terms; many
//! missed runs give one line; a card nobody answered comes back in one click; a schedule missed while the app was
//! closed says so once, with Run it now. A child of tests_goal.rs, for its world.
use super::*;

impl W {
    /// A chat answer (no plan's) that proposes `tool` through MCP and ends waiting for the yes. Its id.
    pub(super) async fn card(&self, chat: &str, tool: &str, args: Value) -> String {
        let mut g = self.grant(chat).await;
        g.agent = "chief".into();
        let id = g.ask_job.clone();
        sqlx::query("update jobs set created_by = $2::uuid where id::text = $1")
            .bind(&id)
            .bind(&self.ann)
            .execute(&self.db)
            .await
            .expect("by");
        let r = crate::api::actions::chat_mcp::call(&self.api, &g, tool, &args).await;
        assert!(
            self.progress(&id).await["pending"].is_object(),
            "{tool} made a card: {r}"
        );
        sqlx::query("update jobs set state = 'done', done_at = now(), lease_expires_at = null where id::text = $1")
            .bind(&id)
            .execute(&self.db)
            .await
            .expect("done");
        id
    }
    /// The card is `hours` older, and the minute sweep ran.
    pub(super) async fn wait(&self, id: &str, hours: f64) {
        for sql in [
            "update approvals set created_at = created_at - $2 * interval '1 hour', expires_at = expires_at - $2 * interval '1 hour' where id = $1",
            "update jobs set created_at = created_at - $2 * interval '1 hour' where id::text = $1",
        ] {
            sqlx::query(sql)
                .bind(id)
                .bind(hours)
                .execute(&self.db)
                .await
                .expect("age");
        }
        crate::api::actions::runs::sweep(&self.db, false)
            .await
            .expect("sweep");
    }
    pub(super) async fn yes(&self, id: &str, seen: i64) -> (StatusCode, Value) {
        post(
            &self.app,
            "chief.runCall",
            json!({ "callId": id, "seen": seen }),
            &self.ca,
        )
        .await
    }
    /// Jobs the card's yes started.
    pub(super) async fn started_by(&self, id: &str) -> i64 {
        sqlx::query_scalar(
            "select count(*) from job_links where parent_job = $1::uuid and kind = 'approved'",
        )
        .bind(id)
        .fetch_one(&self.db)
        .await
        .expect("started")
    }
    async fn approval(&self, id: &str) -> String {
        sqlx::query_scalar("select state from approvals where id = $1")
            .bind(id)
            .fetch_one(&self.db)
            .await
            .expect("approval")
    }
}

async fn price(w: &W, usd: f64) {
    sqlx::query("insert into price_list (action_key, agent, label, credits, est_usd) values ('pr.find_journalists', 'pr', 'Find journalists', 1, $1::float8::numeric)
                 on conflict (action_key) do update set est_usd = excluded.est_usd")
        .bind(usd)
        .execute(&w.db)
        .await
        .expect("price");
}

/// Prepared overnight, answered the next morning and after ten days: it runs, once.
#[tokio::test]
async fn waiting_an_overnight_card_runs_the_next_morning_and_after_ten_days() {
    let Some(w) = world("overnightco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    // Nobody was watching when a schedule made it (it used to be gone in 30 minutes).
    crate::api::actions::runs::put_approval(&w.db, "night", &w.co, None, "Post", None, false)
        .await
        .expect("put");
    w.wait("night", 14.0).await;
    assert_eq!(
        w.approval("night").await,
        "pending",
        "still there by morning"
    );

    let seed = json!({ "seed": "contract software" });
    for (chat, hours) in [("c-w-morning", 14.0), ("c-w-ten", 240.0)] {
        let id = w.card(chat, "search_keyword_research", seed.clone()).await;
        w.wait(&id, hours).await;
        assert_eq!(w.progress(&id).await["approve"]["state"], "asked");
        let (st, r) = w.yes(&id, 0).await;
        assert_eq!(st, StatusCode::OK, "{hours} h: {r}");
        assert!(r["changed"].is_null(), "nothing changed: {r}");
        assert_eq!(w.approval(&id).await, "approved", "{hours} h: {r}");
        assert_eq!(w.started_by(&id).await, 1, "{hours} h: it runs");
        let (st, _) = w.yes(&id, 0).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "once");
        assert_eq!(w.started_by(&id).await, 1, "once");
    }
}

/// The price moved in the ten days: nothing runs on the old one. The card shows the new price, says so, and only a yes
/// from someone who saw that card runs.
#[tokio::test]
async fn waiting_a_late_yes_at_a_changed_price_asks_again() {
    let Some(w) = world("latepriceco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    price(&w, 0.01).await;
    let id = w
        .card(
            "c-w-price",
            "pr_find_journalists",
            json!({ "topic": "contract software" }),
        )
        .await;
    price(&w, 0.25).await;
    w.wait(&id, 240.0).await;
    let (st, r) = w.yes(&id, 0).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert!(
        r["changed"]
            .as_str()
            .is_some_and(|c| c.contains("$0.25") && c.contains("$0.01")),
        "{r}"
    );
    assert_eq!(w.started_by(&id).await, 0, "nothing ran");
    let a = w.progress(&id).await;
    assert_eq!(a["approve"]["state"], "asked");
    assert!(
        a["approve"]["line"]
            .as_str()
            .unwrap_or("")
            .contains("$0.25"),
        "{a}"
    );
    assert_eq!(a["pending"]["estUsd"], 0.25);
    assert_eq!(w.approval(&id).await, "pending");
    // A second window still showing the old card: not that either.
    let (_, r) = w.yes(&id, 0).await;
    assert!(r["changed"].is_string(), "{r}");
    assert_eq!(w.started_by(&id).await, 0, "a stale window starts nothing");
    let (st, r) = w.yes(&id, 1).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(
        w.started_by(&id).await,
        1,
        "the yes to the new card runs: {r}"
    );
}

/// What it acts on changed or went: emails taken out of a send, a page taken off the content plan.
#[tokio::test]
async fn waiting_a_late_yes_to_a_removed_draft_never_runs() {
    let Some(w) = world("latedraftco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    sqlx::query("insert into client_secrets (workspace_id, name, value) values ($1::uuid, 'INSTANTLY_API_KEY', 'test-instantly-key')")
        .bind(&w.co)
        .execute(&w.db)
        .await
        .expect("key");
    let recs: Vec<gtm_areas::b::records::Rec> = ["d1", "d2"]
        .iter()
        .map(|k| gtm_areas::b::records::Rec {
            key: (*k).to_owned(),
            doc: json!({ "id": k, "value": { "id": k, "to": k, "subject": "Hi", "state": "approved" } }),
            sort: 0,
        })
        .collect();
    gtm_areas::b::records::put(&w.db, &w.co, "outbound", "outbound.DRAFTS", &recs, false)
        .await
        .expect("drafts");
    let id = w.card("c-w-send", "outbound_send", json!({})).await;
    w.wait(&id, 240.0).await;
    let gone = |k: &'static str| {
        let (db, co) = (w.db.clone(), w.co.clone());
        async move {
            sqlx::query("delete from wh.records where company_id = $1::uuid and kind = 'outbound.DRAFTS' and key = $2")
                .bind(co)
                .bind(k)
                .execute(&db)
                .await
                .expect("gone");
        }
    };
    gone("d1").await;
    let (st, r) = w.yes(&id, 0).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert!(
        r["changed"]
            .as_str()
            .is_some_and(|c| c.contains("1 email was taken out")),
        "{r}"
    );
    let a = w.progress(&id).await["approve"].clone();
    assert_eq!(a["line"], "Sends 1 email from your mailboxes", "{a}");
    assert_eq!(a["state"], "asked");
    gone("d2").await;
    w.wait(&id, 0.0).await;
    sqlx::query("update jobs set progress = jsonb_set(progress, '{approve,checkedAt}', '\"2026-01-01T00:00:00Z\"') where id::text = $1")
        .bind(&id)
        .execute(&w.db)
        .await
        .expect("later still");
    let (_, r) = w.yes(&id, 1).await;
    assert_eq!(r["changed"], "No approved emails are left to send", "{r}");
    assert_eq!(w.progress(&id).await["approve"]["state"], "superseded");
    assert_eq!(w.started_by(&id).await, 0, "nothing was sent");
}

/// The plan was paused or stopped meanwhile: the card says so. Paused, it waits (and runs once the plan goes on);
/// stopped, it ends there.
#[tokio::test]
async fn waiting_a_late_yes_to_a_stopped_plan_says_so() {
    let Some(w) = world("lateplanco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-w-plan", TWO_STEPS).await;
    let id = w
        .step_card(
            &plan,
            "search_keyword_research",
            json!({ "seed": "contract software" }),
        )
        .await;
    w.wait(&id, 240.0).await;
    let state = |s: &'static str| {
        let (db, plan) = (w.db.clone(), plan.clone());
        async move {
            sqlx::query("update goal_plans set state = $2 where id::text = $1")
                .bind(plan)
                .bind(s)
                .execute(&db)
                .await
                .expect("state");
        }
    };
    state("paused").await;
    let (st, r) = w.yes(&id, 0).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert!(
        r["changed"]
            .as_str()
            .is_some_and(|c| c.contains("is paused")),
        "{r}"
    );
    let a = w.progress(&id).await["approve"].clone();
    assert_eq!(a["state"], "asked", "{a}");
    assert!(
        a["changed"]
            .as_str()
            .is_some_and(|c| c.contains("is paused"))
    );
    state("cancelled").await;
    let (_, r) = w.yes(&id, 0).await;
    assert!(
        r["changed"]
            .as_str()
            .is_some_and(|c| c.contains("is cancelled")),
        "{r}"
    );
    assert_ne!(
        w.progress(&id).await["approve"]["state"],
        "asked",
        "it ended"
    );
    assert_eq!(w.approval(&id).await, "superseded");
    assert_eq!(w.started_by(&id).await, 0, "nothing ran");
}

/// Thirty days on, nobody answered: the card says so, and one click brings it back for a yes that runs once.
#[tokio::test]
async fn waiting_an_expired_card_is_prepared_again_in_one_click() {
    let Some(w) = world("againco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let seed = json!({ "seed": "contract software" });
    let id = w.card("c-w-again", "search_keyword_research", seed).await;
    w.wait(&id, 24.0 * 29.0).await;
    assert_eq!(w.approval(&id).await, "pending", "29 days");
    w.wait(&id, 48.0).await;
    let p = w.progress(&id).await;
    assert_eq!(p["approve"]["state"], "expired");
    assert!(
        p["text"]
            .as_str()
            .unwrap_or("")
            .contains("Nobody answered in 30 days"),
        "{p}"
    );
    let (st, r) = w.yes(&id, 0).await;
    assert_eq!(
        st,
        StatusCode::BAD_REQUEST,
        "an expired card doesn't run: {r}"
    );
    let again = json!({ "callId": id });
    let (st, r) = post(&w.app, "chief.prepareAgain", again.clone(), &w.cv).await;
    assert_eq!(
        st,
        StatusCode::FORBIDDEN,
        "not a viewer's to bring back: {r}"
    );
    let (st, r) = post(&w.app, "chief.prepareAgain", again.clone(), &w.ca).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let a = w.progress(&id).await["approve"].clone();
    assert_eq!(a["state"], "asked");
    let left: f64 = sqlx::query_scalar(
        "select (extract(epoch from expires_at - now()) / 86400)::float8 from approvals where id = $1",
    )
    .bind(&id)
    .fetch_one(&w.db)
    .await
    .expect("left");
    assert!(left > 29.0, "another 30 days ({left})");
    let (st, r) = w.yes(&id, a["rev"].as_i64().expect("rev")).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(w.started_by(&id).await, 1);
    let (st, _) = post(&w.app, "chief.prepareAgain", again, &w.ca).await;
    assert_eq!(
        st,
        StatusCode::BAD_REQUEST,
        "a card that ran never comes back"
    );
}

/// An added tool's card, its tool removed meanwhile: a yes ten days on says so, and the card isn't used up.
#[tokio::test]
async fn waiting_an_added_tools_card_lasts_and_is_checked() {
    let Some(w) = world("latetoolco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let ask = w
        .card(
            "c-w-tool",
            "search_keyword_research",
            json!({ "seed": "contract software" }),
        )
        .await;
    let call: String = sqlx::query_scalar(
        "insert into added_tool_calls (company_id, server_name, tool, agent, kind, state, ask_id, created_at, expires_at)
         values ($1::uuid, 'Acme', 'create_ticket', 'chief', 'change', 'asked', $2, now() - interval '10 days', now() + interval '20 days') returning id::text",
    )
    .bind(&w.co)
    .bind(&ask)
    .fetch_one(&w.db)
    .await
    .expect("call");
    let (st, r) = post(&w.app, "tools.runCall", json!({ "callId": call }), &w.ca).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert!(
        r["changed"]
            .as_str()
            .is_some_and(|c| c.contains("Acme was removed")),
        "{r}"
    );
    let state: String =
        sqlx::query_scalar("select state from added_tool_calls where id::text = $1")
            .bind(&call)
            .fetch_one(&w.db)
            .await
            .expect("state");
    assert_eq!(state, "asked", "not used up");
}

/// A schedule that makes the same card every night leaves one card to answer, the newest. Another chat's stays.
#[tokio::test]
async fn waiting_a_nightly_card_replaces_last_nights() {
    let Some(w) = world("nightlyco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let ask = || json!({ "seed": "contract software" });
    let other = w.card("c-w-other", "search_keyword_research", ask()).await;
    let mut nights = vec![];
    for _ in 0..3 {
        let id = w
            .card("task-ab12cd34-chief", "search_keyword_research", ask())
            .await;
        w.wait(&id, 24.0).await;
        nights.push(id);
    }
    assert_eq!(w.approval(&nights[2]).await, "pending");
    for old in &nights[..2] {
        assert_eq!(w.approval(old).await, "superseded");
        assert_eq!(w.progress(old).await["approve"]["state"], "superseded");
    }
    assert_eq!(w.approval(&other).await, "pending");
}

/// A repeating plan waits a week on one yes: one line says its runs were skipped, and how many; never one a day.
#[tokio::test]
async fn waiting_many_missed_rounds_give_one_line() {
    let Some(w) = world("missedco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let chat = "c-w-missed";
    let plan = w.started(chat, WEEKLY_ONE).await;
    let s1 = waiting_step(&w, &plan, "action").await;
    let mut jobs = vec![];
    for k in 0..5 {
        let key = format!("schedule:plan:{plan}:{k}");
        let id: String = sqlx::query_scalar(
            "insert into jobs (company_id, kind, state, input, client_key) values ($1::uuid, 'plan.round', 'queued', $2, $3) returning id::text",
        )
        .bind(&w.co)
        .bind(json!({ "plan": plan, "clientKey": key }))
        .bind(&key)
        .fetch_one(&w.db)
        .await
        .expect("round");
        w.run(&id).await;
        jobs.push(id);
    }
    let said = || async {
        w.chat_lines(chat)
            .await
            .into_iter()
            .filter(|l| l.contains("skipped"))
            .collect::<Vec<_>>()
    };
    let lines = said().await;
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("The last 5 runs were skipped"),
        "{lines:?}"
    );
    // An older run's job tried again after a crash doesn't bring its line back.
    sqlx::query("update jobs set state = 'queued', progress = '{}'::jsonb, note = null, done_at = null, lease_owner = null, lease_expires_at = null where id::text = $1")
        .bind(&jobs[0])
        .execute(&w.db)
        .await
        .expect("requeued");
    w.run(&jobs[0]).await;
    assert_eq!(said().await, lines);
    assert_eq!(w.plan_row(&plan).await.1, 1, "and nothing piled up");
    assert_eq!(
        w.progress(&s1).await["approve"]["state"],
        "asked",
        "the card still waits"
    );
}

/// The app closed for three days with a daily schedule. Opened in the evening: one Work card says 3 runs were missed,
/// nothing runs by itself, and Run it now runs one. Opened just after this morning's time: this morning's runs, once.
#[tokio::test]
async fn waiting_three_days_away_from_a_daily_schedule() {
    let Some(w) = world("awayco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let at = |s: &str| s.parse::<chrono::DateTime<chrono::Utc>>().expect("at");
    let set = |due: &'static str| {
        let (db, co, due) = (w.db.clone(), w.co.clone(), at(due));
        async move {
            sqlx::query("insert into agent_schedules (company_id, id, agent, name, job, frequency, time, tz, enabled, next_at) values ($1::uuid, 'd', 'chief', 'Morning look', 'chief.weekly', 'daily', '08:00', 'UTC', true, $2)
                         on conflict (company_id, id) do update set next_at = excluded.next_at")
                .bind(co)
                .bind(due)
                .execute(&db)
                .await
                .expect("schedule");
        }
    };
    let jobs = || {
        w.count("select count(*) from jobs where company_id = $1::uuid and kind = 'chief.weekly'")
    };
    set("2026-12-22T08:00:00Z").await;
    let evening = at("2026-12-24T20:00:00Z");
    assert_eq!(
        gtm_areas::b::schedules::tick(&w.db, evening)
            .await
            .expect("tick"),
        0
    );
    assert_eq!(
        gtm_areas::b::schedules::tick(&w.db, evening)
            .await
            .expect("tick"),
        0
    );
    assert_eq!(jobs().await, 0, "nothing catches up by itself");
    let cards: Vec<(String, String, String, Value)> = sqlx::query_as(
        "select id, title, sub, primary_action from needs_attention where company_id = $1::uuid and grp = 'needs' and id like 'missed:%'",
    )
    .bind(&w.co)
    .fetch_all(&w.db)
    .await
    .expect("cards");
    assert_eq!(cards.len(), 1, "said once: {cards:?}");
    assert!(cards[0].1.contains("Morning look"), "{cards:?}");
    assert!(cards[0].2.contains("3 runs"), "{cards:?}");
    assert_eq!(cards[0].3["label"], "Run it now");
    let go = json!({ "id": cards[0].0, "choice": "primary" });
    let (st, r) = post(&w.app, "frame.decideWork", go.clone(), &w.ca).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let _ = post(&w.app, "frame.decideWork", go, &w.ca).await;
    assert_eq!(jobs().await, 1, "Run it now: one run");

    sqlx::query("update jobs set state = 'done', done_at = now() where company_id = $1::uuid and kind = 'chief.weekly'")
        .bind(&w.co)
        .execute(&w.db)
        .await
        .expect("ran");
    set("2026-12-25T08:00:00Z").await;
    let morning = at("2026-12-28T08:30:00Z");
    assert_eq!(
        gtm_areas::b::schedules::tick(&w.db, morning)
            .await
            .expect("tick"),
        1,
        "this morning's run"
    );
    assert_eq!(jobs().await, 2, "one, not four");
    let next: chrono::DateTime<chrono::Utc> = sqlx::query_scalar(
        "select next_at from agent_schedules where company_id = $1::uuid and id = 'd'",
    )
    .bind(&w.co)
    .fetch_one(&w.db)
    .await
    .expect("next");
    assert_eq!(next, at("2026-12-29T08:00:00Z"));
}

/// Cards waiting when the update comes get the new time; ones that already expired stay as they are.
#[tokio::test]
async fn waiting_cards_get_the_new_time_from_the_update() {
    let Some(w) = world("updateco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    sqlx::query("insert into approvals (id, company_id, title, state, created_at, expires_at) values
        ('open', $1::uuid, 'a', 'pending', now() - interval '10 minutes', now() + interval '20 minutes'),
        ('late', $1::uuid, 'b', 'pending', now() - interval '2 days', now() - interval '1 day'),
        ('gone', $1::uuid, 'c', 'expired', now() - interval '2 days', now() - interval '1 day')")
        .bind(&w.co)
        .execute(&w.db)
        .await
        .expect("cards");
    let sql = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../migrations/0126_cards_wait_a_month.sql"
    ))
    .expect("the update");
    sqlx::raw_sql(&sql).execute(&w.db).await.expect("runs");
    let days: Vec<(String, f64)> = sqlx::query_as(
        "select id, (extract(epoch from expires_at - now()) / 86400)::float8 from approvals where company_id = $1::uuid order by id",
    )
    .bind(&w.co)
    .fetch_all(&w.db)
    .await
    .expect("days");
    let of = |k: &str| days.iter().find(|d| d.0 == k).map_or(0.0, |d| d.1);
    assert!(of("open") > 29.0, "{days:?}");
    assert!(of("late") < 0.0 && of("gone") < 0.0, "{days:?}");
}

/// An answer's second card waits, is checked late, expires and comes back by itself, whatever happens to the first;
/// asked for again in the same chat, the newer one takes its place.
#[tokio::test]
async fn waiting_each_card_of_an_answer_is_its_own() {
    let Some(w) = world("twocardsco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    price(&w, 0.01).await;
    let two = async |chat: &str| -> (String, String) {
        let mut g = w.grant(chat).await;
        g.agent = "chief".into();
        sqlx::query("update jobs set created_by = $2::uuid where id::text = $1")
            .bind(&g.ask_job)
            .bind(&w.ann)
            .execute(&w.db)
            .await
            .expect("by");
        for (tool, args) in [
            (
                "search_keyword_research",
                json!({ "seed": "contract software" }),
            ),
            (
                "pr_find_journalists",
                json!({ "topic": "contract software" }),
            ),
        ] {
            crate::api::actions::chat_mcp::call(&w.api, &g, tool, &args).await;
        }
        sqlx::query("update jobs set state = 'done', done_at = now(), lease_expires_at = null where id::text = $1")
            .bind(&g.ask_job)
            .execute(&w.db)
            .await
            .expect("done");
        let second: String =
            sqlx::query_scalar("select id::text from jobs where input->>'cardOf' = $1")
                .bind(&g.ask_job)
                .fetch_one(&w.db)
                .await
                .expect("second");
        (g.ask_job.clone(), second)
    };
    let (first, second) = two("c-w-two").await;
    // Ten days on, only the second's price moved: its yes asks again, the first's runs.
    price(&w, 0.25).await;
    w.wait(&first, 240.0).await;
    w.wait(&second, 240.0).await;
    let (st, r) = w.yes(&second, 0).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert!(r["changed"].is_string(), "{r}");
    assert_eq!(w.started_by(&second).await, 0);
    let (st, r) = w.yes(&first, 0).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert!(r["changed"].is_null(), "{r}");
    assert_eq!(w.started_by(&first).await, 1);
    // Nobody answers the second for a month: it ends alone, and comes back in one click.
    w.wait(&second, 31.0 * 24.0).await;
    assert_eq!(w.approval(&second).await, "expired");
    assert_eq!(w.progress(&second).await["approve"]["state"], "expired");
    assert_eq!(w.approval(&first).await, "approved");
    let (st, r) = post(
        &w.app,
        "chief.prepareAgain",
        json!({ "callId": second }),
        &w.ca,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(w.approval(&second).await, "pending");
    let rev = w.progress(&second).await["approve"]["rev"]
        .as_i64()
        .expect("rev");
    // The same two asked for again in that chat: the newer second card takes the older one's place.
    let (_, newer) = two("c-w-two").await;
    assert_eq!(w.approval(&second).await, "superseded");
    assert_eq!(
        w.approval(&newer).await,
        "pending",
        "never its own answer's"
    );
    let (st, _) = w.yes(&second, rev).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, r) = w.yes(&newer, 0).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(w.started_by(&newer).await, 1);
    // A card is no run: Activity lists the answers and their work only.
    let v = gtm_areas::b::schedules::activity(&w.db, &w.co, &w.ann, &Default::default())
        .await
        .expect("activity");
    assert!(!v.to_string().contains(&second), "{v}");
}

/// "Run it as you wrote it" waits as long as every other card: a scheduled ask that says something forgotten since,
/// answered ten days on, runs once.
#[tokio::test]
async fn waiting_run_it_as_you_wrote_it_for_ten_days() {
    let Some(w) = world("aswrittenco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    const SAID: &str = "Brightloom is in acquisition talks with Tallyspring";
    let src = gtm_areas::b::memory::Source {
        user: &w.ann,
        agent: "chief",
        chat: None,
    };
    let note = gtm_areas::b::memory::save_note(&w.db, &w.co, SAID, "fact", None, false, None, &src)
        .await
        .expect("note")
        .expect("id");
    let (st, r) = post(&w.app, "chief.memoryForget", json!({ "id": note }), &w.ca).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let id: String = sqlx::query_scalar(
        "insert into jobs (company_id, kind, state, input, created_by) values ($1::uuid, 'chief.ask', 'queued', $2::jsonb, $3::uuid) returning id::text",
    )
    .bind(&w.co)
    .bind(json!({ "agent": "chief", "ask": format!("Write a post. {SAID}."), "stored": true, "userId": w.ann }).to_string())
    .bind(&w.ann)
    .fetch_one(&w.db)
    .await
    .expect("job");
    crate::api::actions::runner::run_job(&w.api, &id)
        .await
        .expect("ran");
    let p = w.progress(&id).await;
    assert_eq!(p["pending"]["name"], "chief.runAsWritten", "{p}");
    w.wait(&id, 240.0).await;
    assert_eq!(w.approval(&id).await, "pending", "still there");
    let (st, r) = w.yes(&id, 0).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(w.approval(&id).await, "approved", "{r}");
    let again = async || -> i64 {
        sqlx::query_scalar("select count(*) from jobs where company_id = $1::uuid and kind = 'chief.ask' and input->>'asWritten' = 'true'")
            .bind(&w.co)
            .fetch_one(&w.db)
            .await
            .expect("again")
    };
    assert_eq!(again().await, 1, "it runs");
    let (st, _) = w.yes(&id, 0).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "once");
    assert_eq!(again().await, 1, "once");
}

/// A yes that started a job: the card says how that job ended, so it never reads "Done" over work that stopped.
#[tokio::test]
async fn waiting_a_card_says_how_its_work_ended() {
    let Some(w) = world("cardworkco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    for (chat, end) in [("c-w-ok", "done"), ("c-w-bad", "failed")] {
        let id = w
            .card(
                chat,
                "search_keyword_research",
                json!({ "seed": format!("contracts {end}") }),
            )
            .await;
        let (st, r) = w.yes(&id, 0).await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let a = w.progress(&id).await["approve"].clone();
        let job = a["jobId"].as_str().expect("its job").to_owned();
        assert!(a["work"].is_null(), "still going: {a}");
        sqlx::query("update jobs set state = $2, done_at = now(), error = 'No data key' where id::text = $1")
            .bind(&job)
            .bind(end)
            .execute(&w.db)
            .await
            .expect("end");
        crate::api::actions::chat_tools::post_back(&w.db, &job).await;
        assert_eq!(w.progress(&id).await["approve"]["work"], end);
        if end == "done" {
            continue;
        }
        // Stopped by a budget: the ways on show under the answer, until a try again (another job) is done.
        sqlx::query("update jobs set progress = progress || '{\"failKind\": \"budget\"}' where id::text = $1")
            .bind(&job)
            .execute(&w.db)
            .await
            .expect("budget");
        crate::api::actions::chat_tools::post_back(&w.db, &job).await;
        assert_eq!(w.progress(&id).await["budgetStop"], json!(true));
        let again: String = sqlx::query_scalar("insert into jobs (company_id, kind, state, input, note) select company_id, kind, 'done', input, 'Found 5' from jobs where id::text = $1 returning id::text")
            .bind(&job)
            .fetch_one(&w.db)
            .await
            .expect("again");
        crate::api::actions::chat_tools::post_back(&w.db, &again).await;
        let p = w.progress(&id).await;
        assert_eq!(p["approve"]["work"], "done", "{p}");
        assert!(p["budgetStop"].is_null(), "{p}");
    }
}

/// The Work card of a run that stopped has a name a person knows, never the job's own.
#[test]
fn waiting_a_stopped_runs_card_is_named_in_words() {
    let title = |k: &str| {
        crate::api::actions::runs::failed_card("1", k, &Value::Null, "", false)["title"].clone()
    };
    assert_eq!(title("search.keywordResearch"), "Keyword research stopped");
    for k in crate::api::actions::runner::RUST_KINDS {
        let t = title(k);
        let t = t.as_str().expect("title");
        assert!(
            !t.split(' ')
                .any(|w| w.chars().skip(1).any(char::is_uppercase)
                    && w.chars().any(char::is_lowercase)
                    && !matches!(w, "LinkedIn" | "HubSpot" | "YouTube" | "GitHub")),
            "{k}: {t}"
        );
    }
}

/// A plan that stopped, then worked when asked for again: its card is done. Another ask's plan leaves it open.
#[tokio::test]
async fn waiting_a_stopped_plans_card_closes_when_the_same_plan_works() {
    use crate::api::actions::{runs::failed_card, work};
    let Some(w) = world("plansinceco").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let kind = "linkedin.planWeek";
    let job = uuid::Uuid::new_v4().to_string();
    let asked = json!({ "about": "contract renewals", "count": 2 });
    let card = failed_card(&job, kind, &asked, "came back empty", false);
    work::put_need_db(&w.db, &w.co, &card).await.expect("card");
    let grp = || async {
        sqlx::query_scalar::<_, String>("select grp from needs_attention where company_id = $1::uuid and id = 'failed:linkedin.planWeek'")
            .bind(&w.co)
            .fetch_one(&w.db)
            .await
            .expect("grp")
    };
    for (k, input) in [
        (kind, json!({ "about": "hiring" })),
        (
            kind,
            json!({ "about": "contract renewals", "from": "2027-01-11" }),
        ),
        ("linkedin.writePost", asked.clone()),
    ] {
        work::planned_since(&w.db, &w.co, k, &input)
            .await
            .expect("other");
        assert_eq!(grp().await, "needs", "{k} {input}");
    }
    work::planned_since(&w.db, &w.co, kind, &json!({ "about": "Contract renewals" }))
        .await
        .expect("same");
    assert_eq!(grp().await, "done");
}
