//! A backup is made while an Approve card waits, the card is answered, and the backup is put back on the same Mac
//!: the card, its approval, its record and its plan's step end up saying the same thing. What finished
//! without its result in the backup asks again and never runs by itself. A child of tests_goal.rs, for its world.
use super::*;
use gtm_areas::restored::{CUT_OFF, LOST, hold, receipts};

const MADE: &str = "2026-12-01T09:00:00.000Z";
const SEED: &str = "contract software";

impl W {
    async fn sql(&self, sql: &str) {
        sqlx::raw_sql(sql)
            .execute(&self.db)
            .await
            .unwrap_or_else(|e| panic!("{sql}: {e}"));
    }
    /// Every table as it is now, kept aside.
    async fn backup(&self) {
        self.sql(
            "create schema snap;
             do $$ declare t record; begin
               for t in select n.nspname s, c.relname r from pg_class c join pg_namespace n on n.oid = c.relnamespace
                         where c.relkind = 'r' and n.nspname in ('public', 'pipeline') loop
                 execute format('create table snap.%I as table %I.%I', t.s || '.' || t.r, t.s, t.r);
               end loop; end $$",
        )
        .await;
    }
    /// The backup put back over what happened since, with the receipts, then the start-up and minute sweeps.
    async fn restore(&self) {
        let r = receipts(&self.db, MADE).await;
        self.sql(
            "begin; set local session_replication_role = replica;
             do $$ declare t record; cols text; begin
               for t in select n.nspname s, c.relname r, c.oid o from pg_class c join pg_namespace n on n.oid = c.relnamespace
                         where c.relkind = 'r' and n.nspname in ('public', 'pipeline') loop
                 select string_agg(quote_ident(attname), ', ') into cols from pg_attribute
                  where attrelid = t.o and attnum > 0 and not attisdropped and attgenerated = '';
                 execute format('delete from %I.%I', t.s, t.r);
                 execute format('insert into %I.%I (%s) overriding system value select %s from snap.%I', t.s, t.r, cols, cols, t.s || '.' || t.r);
               end loop; end $$; commit; drop schema snap cascade",
        )
        .await;
        let h = hold(&self.db, "r1", MADE, &r, chrono::Utc::now()).await;
        assert!(h.failed.is_empty(), "{h:?}");
        self.sweeps().await;
    }
    async fn sweeps(&self) {
        crate::api::actions::runs::sweep(&self.db, true)
            .await
            .expect("sweep");
        crate::api::actions::chat_tools::recover_dispatches(&self.api, true).await;
        crate::api::actions::goal::sweep(&self.db).await;
    }
    async fn card_of(&self, id: &str) -> Value {
        self.progress(id).await["approve"].clone()
    }
    /// Yes, on the card as it is now.
    async fn approve(&self, id: &str) -> i64 {
        let seen = self.card_of(id).await["rev"].as_i64().unwrap_or(0);
        let (st, r) = post(
            &self.app,
            "chief.runCall",
            json!({ "callId": id, "seen": seen }),
            &self.ca,
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert!(r["changed"].is_null(), "{r}");
        self.works(id).await
    }
    async fn no(&self, id: &str) {
        let (st, r) = post(
            &self.app,
            "chief.declineCall",
            json!({ "callId": id }),
            &self.ca,
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
    }
    /// Jobs the card's yes started.
    async fn works(&self, id: &str) -> i64 {
        sqlx::query_scalar(
            "select count(*) from job_links where parent_job = $1::uuid and kind = 'approved'",
        )
        .bind(id)
        .fetch_one(&self.db)
        .await
        .expect("works")
    }
    /// The work the card's yes queued ends well.
    async fn work_ends(&self, id: &str) {
        let j: String = sqlx::query_scalar(
            "update jobs set state = 'done', done_at = now(), note = 'Found 20 keywords' where state in ('queued', 'running')
                and id in (select child_job from job_links where parent_job = $1::uuid and kind = 'approved') returning id::text",
        )
        .bind(id)
        .fetch_one(&self.db)
        .await
        .expect("its work");
        crate::api::actions::goal::finished(&self.db, &j).await;
    }
    async fn approval_of(&self, id: &str) -> String {
        sqlx::query_scalar("select state from approvals where id = $1")
            .bind(id)
            .fetch_one(&self.db)
            .await
            .expect("approval")
    }
    async fn asks_again(&self, id: &str, why: &str) {
        let a = self.card_of(id).await;
        assert_eq!(a["state"], "asked", "{a}");
        assert_eq!(a["changed"], why, "{a}");
        assert_eq!(self.approval_of(id).await, "pending");
        assert_eq!(self.works(id).await, 0, "nothing ran by itself");
    }
    async fn research_card(&self, plan: &str) -> String {
        self.sql("update goal_plans set limit_usd = 5").await;
        self.step_card(plan, "search_keyword_research", json!({ "seed": SEED }))
            .await
    }
    /// An answer outside any plan with `n` cards; the ids, first the answer's own.
    async fn loose_cards(&self, chat: &str, n: usize) -> Vec<String> {
        let g = self.grant(chat).await;
        for i in 0..n {
            crate::api::actions::chat_mcp::call(
                &self.api,
                &g,
                "search_keyword_research",
                &json!({ "seed": format!("{SEED} {i}") }),
            )
            .await;
        }
        sqlx::query("update jobs set state = 'done', done_at = now(), lease_expires_at = null, created_by = $2::uuid where id::text = $1")
            .bind(&g.ask_job).bind(&self.ann).execute(&self.db).await.expect("done");
        let mut ids = vec![g.ask_job.clone()];
        ids.extend(
            sqlx::query_scalar::<_, String>(
                "select id::text from jobs where input->>'cardOf' = $1 order by created_at",
            )
            .bind(&g.ask_job)
            .fetch_all(&self.db)
            .await
            .expect("cards"),
        );
        assert_eq!(ids.len(), n);
        ids
    }
}

/// The finding: approved and finished after the backup. The step waits on a card that can be answered: a yes runs it
/// once more and the plan goes on; nothing runs before that, not even with "spend without asking" on.
#[tokio::test]
async fn restored_a_finished_step_asks_again_and_the_plan_goes_on() {
    let Some(w) = world("restoredyes").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-r-yes", TWO_STEPS).await;
    let id = w.research_card(&plan).await;
    sqlx::query("update goal_plans set auto_spend = true, auto_usd = 5, auto_by = $2::uuid where id::text = $1")
        .bind(&plan).bind(&w.ann).execute(&w.db).await.expect("switch");
    w.backup().await;
    assert_eq!(w.approve(&id).await, 1);
    w.work_ends(&id).await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("done"));
    w.restore().await;
    w.asks_again(&id, LOST).await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("waiting"));
    assert!(
        crate::api::actions::auto_spend::try_card(&w.api, &w.co, &id)
            .await
            .is_none(),
        "the switch never runs it again"
    );
    w.sweeps().await;
    w.asks_again(&id, LOST).await;
    // A window still showing the old card runs nothing.
    let (_, r) = post(
        &w.app,
        "chief.runCall",
        json!({ "callId": id, "seen": 0 }),
        &w.ca,
    )
    .await;
    assert!(r["changed"].is_string(), "{r}");
    assert_eq!(w.approve(&id).await, 1, "it runs, once");
    w.work_ends(&id).await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("done"));
    assert_eq!(w.queued("plan.advance").await.len(), 1, "on to step 2");
}

/// The same, and the person goes on without it.
#[tokio::test]
async fn restored_a_finished_step_can_be_skipped() {
    let Some(w) = world("restoredskip").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-r-skip", TWO_STEPS).await;
    let id = w.research_card(&plan).await;
    w.backup().await;
    w.approve(&id).await;
    w.work_ends(&id).await;
    w.restore().await;
    w.no(&id).await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("done"));
    assert_eq!(w.queued("plan.advance").await.len(), 1, "on to step 2");
    assert_eq!(w.works(&id).await, 0, "nothing ran");
}

/// Declined after the backup: still declined, and the plan goes on without it.
#[tokio::test]
async fn restored_a_declined_step_stays_declined() {
    let Some(w) = world("restoredno").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-r-no", TWO_STEPS).await;
    let id = w.research_card(&plan).await;
    w.backup().await;
    w.no(&id).await;
    w.restore().await;
    assert_eq!(w.card_of(&id).await["state"], "declined");
    assert_eq!(w.approval_of(&id).await, "denied");
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("done"));
    assert_eq!(w.queued("plan.advance").await.len(), 1, "on to step 2");
}

/// Approved after the backup and still going at the restore: it may have been charged, so it asks.
#[tokio::test]
async fn restored_work_still_running_asks_again() {
    let Some(w) = world("restoredrun").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-r-run", TWO_STEPS).await;
    let id = w.research_card(&plan).await;
    w.backup().await;
    assert_eq!(w.approve(&id).await, 1);
    w.restore().await;
    w.asks_again(&id, CUT_OFF).await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("waiting"));
    assert_eq!(w.approve(&id).await, 1);
}

/// Approved before the backup, its work still queued in it, finished after: the yes was given, but the result is gone.
#[tokio::test]
async fn restored_work_queued_in_the_backup_asks_again_when_it_finished() {
    let Some(w) = world("restoredqueue").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-r-queue", TWO_STEPS).await;
    let id = w.research_card(&plan).await;
    w.approve(&id).await;
    w.backup().await;
    w.work_ends(&id).await;
    w.restore().await;
    let a = w.card_of(&id).await;
    assert_eq!(
        (&a["state"], &a["changed"]),
        (&json!("asked"), &json!(LOST))
    );
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("waiting"));
    assert!(w.queued("search.keywordResearch").await.is_empty());
    assert_eq!(w.approve(&id).await, 2, "a new job beside the old one");
    w.work_ends(&id).await;
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("done"));
}

/// Several cards on one answer, no plan: each ends as its own answer says.
#[tokio::test]
async fn restored_each_of_several_cards_keeps_its_own_answer() {
    let Some(w) = world("restoredmany").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let ids = w.loose_cards("c-r-many", 3).await;
    w.backup().await;
    w.no(&ids[0]).await;
    w.approve(&ids[1]).await;
    w.work_ends(&ids[1]).await;
    w.restore().await;
    assert_eq!(w.card_of(&ids[0]).await["state"], "declined");
    w.asks_again(&ids[1], LOST).await;
    let third = w.card_of(&ids[2]).await;
    assert_eq!(third["state"], "asked");
    assert!(third["changed"].is_null(), "never answered: as it was");
    assert_eq!(w.approve(&ids[1]).await, 1);
    assert_eq!(w.approve(&ids[2]).await, 1);
}

/// What sends: gone out is done and never offered again; cut off while going out says to check.
#[tokio::test]
async fn restored_a_send_is_never_offered_again() {
    let Some(w) = world("restoredsend").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let ids = w.loose_cards("c-r-send", 3).await;
    let set = "update jobs set progress = jsonb_set(progress, '{pending}', '{\"name\": \"newsletter.send\", \"body\": {}}') where id::text = any($1)";
    sqlx::query(set)
        .bind(&ids)
        .execute(&w.db)
        .await
        .expect("send");
    w.backup().await;
    for (id, state) in ids.iter().zip(["done", "started", "queued"]) {
        w.sql(&format!(
            "update approvals set state = 'approved', answered_at = now() where id = '{id}';
             insert into side_effects (key, company_id, job_id, what, state, done_at) values ('approval:{id}', '{}', '{id}', 'Send it', '{state}', case when '{state}' = 'done' then now() end)",
            w.co
        ))
        .await;
    }
    w.restore().await;
    assert_eq!(w.card_of(&ids[0]).await["state"], "done");
    assert_eq!(w.card_of(&ids[1]).await["state"], "unknown");
    // Never dispatched: held on Work, where the person says if it went.
    assert_eq!(w.card_of(&ids[2]).await["state"], "running");
    let held: i64 = sqlx::query_scalar("select count(*) from needs_attention where action->>'kind' = 'restored' and primary_action::text like '%' || $1 || '%'")
        .bind(&ids[2]).fetch_one(&w.db).await.expect("held");
    assert_eq!(held, 1);
}

/// An added tool's card, and team chats' cards.
#[tokio::test]
async fn restored_added_tools_and_team_chats_follow_too() {
    let Some(w) = world("restoredtools").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let plan = w.started("c-r-tool", TWO_STEPS).await;
    let s1 = waiting_step(&w, &plan, "tool").await;
    sqlx::query("insert into added_tool_calls (company_id, server_name, tool, agent, kind, state, ask_id) values ($1::uuid, 'Acme', 'create_ticket', 'chief', 'change', 'asked', $2)")
        .bind(&w.co).bind(&s1).execute(&w.db).await.expect("call");
    w.sql(&format!(
        "insert into team_chats (company_id, id, name) values ('{}', 'team', 'Team')",
        w.co
    ))
    .await;
    for (id, name) in [
        ("m-paid", "search.run"),
        ("m-send", "newsletter.send"),
        ("m-open", "search.run"),
    ] {
        sqlx::query("insert into chat_messages (company_id, chat_id, id, author, text, event) values ($1::uuid, 'team', $2, 'chief', '', $3)")
            .bind(&w.co).bind(id)
            .bind(json!({ "k": "approve", "title": "Do it", "line": "$0.40", "action": { "name": name, "body": {} } }))
            .execute(&w.db).await.expect("message");
    }
    w.backup().await;
    w.sql(&format!(
        "update added_tool_calls set state = 'done', done_at = now(), result = 'Ticket 7';
         update chat_messages set event = event || '{{\"done\": \"Approved by Ann\", \"claimed\": \"x\"}}' where id in ('m-paid', 'm-send');
         insert into side_effects (key, company_id, what, state, done_at) values
            ('chat:team:m-paid', '{0}', 'search.run', 'done', now()), ('chat:team:m-send', '{0}', 'newsletter.send', 'done', now())",
        w.co
    ))
    .await;
    w.restore().await;
    assert_eq!(
        w.card_of(&s1).await["state"],
        "done",
        "the ticket was made: not made twice"
    );
    assert_eq!(w.step_state(&plan, 1, 1).await.as_deref(), Some("done"));
    let ev = |id: &'static str| {
        let db = w.db.clone();
        async move {
            sqlx::query_scalar::<_, Value>("select event from chat_messages where id = $1")
                .bind(id)
                .fetch_one(&db)
                .await
                .expect("event")
        }
    };
    let paid = ev("m-paid").await;
    assert!(
        paid["done"].is_null() && paid["claimed"].is_null(),
        "{paid}"
    );
    assert_eq!(paid["line"], format!("$0.40 · {LOST}"));
    assert_eq!(ev("m-send").await["done"], "Approved by Ann");
    let open = ev("m-open").await;
    assert!(open["done"].is_null() && open["line"] == "$0.40", "{open}");
}
