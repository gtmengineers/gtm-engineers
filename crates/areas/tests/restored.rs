//! A backup is put back, and with it work that was waiting to go out. What was due by now
//! waits on one card, what a receipt shows as finished asks nothing, and later things keep their time.
use gtm_areas::restored;
use serde_json::{Value, json};
use sqlx::PgPool;

struct World {
    _pg: gtm_db::testing::TempPg,
    db: PgPool,
    co: String,
}
async fn world() -> Option<World> {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        assert!(
            std::env::var_os("PG_BIN").is_none(),
            "Postgres didn't start or a migration failed"
        );
        eprintln!("skipped: no Postgres binaries");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    Some(World { _pg: pg, db, co })
}
const MADE: &str = "2026-12-01T09:00:00.000Z";
fn ago(h: i64) -> String {
    (chrono::Utc::now() - chrono::Duration::hours(h))
        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}
impl World {
    async fn run(&self, sql: &str) {
        sqlx::raw_sql(&sql.replace("$CO", &format!("'{}'", self.co)))
            .execute(&self.db)
            .await
            .unwrap_or_else(|e| panic!("{sql}: {e}"));
    }
    async fn one(&self, sql: &str) -> String {
        sqlx::query_scalar::<_, Option<String>>(&sql.replace("$CO", &format!("'{}'", self.co)))
            .fetch_one(&self.db)
            .await
            .unwrap_or_else(|e| panic!("{sql}: {e}"))
            .unwrap_or_default()
    }
    /// Everything as the backup had it: one of each kind that sends or buys, due by now, and later ones.
    async fn seed(&self) {
        let posts = json!({ "social": { "posts": [
            { "id": "p-due", "state": "scheduled", "slot": ago(24), "account": "profile", "text": "Hello from the backup", "log": [] },
            { "id": "p-later", "state": "scheduled", "slot": ago(-72), "account": "profile", "text": "Later", "log": [] },
            { "id": "p-draft", "state": "review", "slot": ago(24), "account": "profile", "text": "Draft", "log": [] } ] } });
        sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'gtm', $2)")
            .bind(&self.co)
            .bind(posts)
            .execute(&self.db)
            .await
            .expect("posts");
        let flow = json!({
            "mail": [ { "id": "ml-1", "kind": "postcard", "to": { "name": "Pat Lee" }, "status": "approved" },
                      { "id": "ml-2", "kind": "card", "to": { "name": "Kim" }, "status": "waiting" } ],
            "asks": [ { "id": "k-1", "kind": "email", "status": "approved", "to": { "name": "Hana" } } ] });
        sqlx::query("insert into abm_flow (company_id, doc) values ($1, $2)")
            .bind(&self.co)
            .bind(flow)
            .execute(&self.db)
            .await
            .expect("flow");
        self.run(
            "insert into outbound_bookings (id, workspace_id, source, external_id, email, name, starts_at) values
                ('00000000-0000-4000-8000-0000000000b1', $CO, 'manual', 'b1', 'pat@acme.com', 'Pat', now() + interval '3 hours'),
                ('00000000-0000-4000-8000-0000000000b2', $CO, 'manual', 'b2', 'kim@acme.com', 'Kim', now() - interval '3 hours');
             insert into outbound_reminders (booking_id, kind, due_at) values
                ('00000000-0000-4000-8000-0000000000b1', 'day', now() - interval '20 hours'),
                ('00000000-0000-4000-8000-0000000000b1', 'hour', now() + interval '2 hours'),
                ('00000000-0000-4000-8000-0000000000b2', 'hour', now() - interval '4 hours');
             insert into ad_writes (company_id, platform, kind, payload, requested_by) values ($CO, 'meta', 'set_status', '{}', 'ana@fernway.io');
             insert into jobs (id, company_id, kind, state, input) values
                ('00000000-0000-4000-8000-0000000000c1', $CO, 'newsletter.send', 'queued', '{}'),
                ('00000000-0000-4000-8000-0000000000c2', $CO, 'search.publish', 'running', '{}'),
                ('00000000-0000-4000-8000-0000000000c3', $CO, 'linkedin.writePost', 'queued', '{}');
             insert into pipeline.job_queue (task, payload, key, max_attempts) values
                ('b_run', '{\"id\":\"00000000-0000-4000-8000-0000000000c1\"}', '00000000-0000-4000-8000-0000000000c1', 1),
                ('b_run', '{\"id\":\"00000000-0000-4000-8000-0000000000c3\"}', '00000000-0000-4000-8000-0000000000c3', 1);
             insert into side_effects (key, company_id, what, state) values ('approval:x', $CO, 'Email Pat', 'queued');
             insert into durable_jobs (id, kind, owner) values ('d-1', 'video', $CO), ('d-2', 'write', $CO);
             insert into agent_schedules (company_id, id, agent, name, job, frequency, time, enabled, next_at) values
                ($CO, 's-due', 'linkedin', 'Weekly pictures', 'creatives.make', 'weekly', '09:00', true, now() - interval '2 hours'),
                ($CO, 's-later', 'linkedin', 'Later', 'creatives.make', 'weekly', '09:00', true, now() + interval '2 days');
             insert into plays (id, workspace_id, name, status, live_trigger, next_run_at) values
                ('00000000-0000-4000-8000-0000000000f1', $CO, 'New hires', 'live', '{\"type\":\"schedule\",\"every\":\"weekly\"}', now() - interval '1 hour');
             insert into goal_plans (id, company_id, goal, title, state, auto_spend, round, steps) values
                ('00000000-0000-4000-8000-0000000000e1', $CO, 'g', 'Ten demos', 'running', true, 1, '[{\"agent\":\"outbound\",\"what\":\"Buy a list\"},{\"agent\":\"outbound\",\"what\":\"Write\"}]')",
        )
        .await;
    }
    async fn items(&self) -> Vec<Value> {
        let v: Option<Option<Value>> = sqlx::query_scalar("select primary_action from needs_attention where company_id::text = $1 and action->>'kind' = 'restored' and grp = 'needs'")
            .bind(&self.co).fetch_optional(&self.db).await.expect("card");
        v.flatten()
            .and_then(|p| p["items"].as_array().cloned())
            .unwrap_or_default()
    }
    async fn card(&self) -> String {
        self.one("select max(id) from needs_attention where company_id::text = $CO and action->>'kind' = 'restored'")
            .await
    }
    async fn post(&self, id: &str) -> Value {
        let d: Value = sqlx::query_scalar(
            "select doc from company_state where company_id = $1 and key = 'gtm'",
        )
        .bind(&self.co)
        .fetch_one(&self.db)
        .await
        .expect("doc");
        d["social"]["posts"]
            .as_array()
            .and_then(|a| a.iter().find(|p| p["id"] == id))
            .cloned()
            .unwrap_or_default()
    }
    async fn hold(&self, id: &str, receipts: &Value) -> usize {
        let h = restored::hold(&self.db, id, MADE, receipts, chrono::Utc::now()).await;
        assert!(h.failed.is_empty(), "{h:?}");
        h.n
    }
    async fn answer(&self, item: &str, went: bool) {
        let r = restored::answer(
            &self.db,
            &self.co,
            &self.card().await,
            item,
            went,
            "Ana",
            chrono::Utc::now(),
        )
        .await
        .expect("answer");
        assert!(r.is_some(), "{item}: on the card");
    }
}
const DUE_JOB: &str = "select case when run_at > now() + interval '1 year' then 'held' else 'due' end from pipeline.job_queue where key = ";

#[tokio::test]
async fn everything_due_is_held_on_one_card_and_later_things_keep_their_time() {
    let Some(w) = world().await else { return };
    w.seed().await;
    let later = w
        .one("select next_at::text from agent_schedules where id = 's-later'")
        .await;
    let n = w.hold("r1", &Value::Null).await;
    let items = w.items().await;
    let mut kinds: Vec<&str> = items
        .iter()
        .filter_map(|i| i["id"].as_str()?.split('|').next())
        .collect();
    kinds.sort_unstable();
    assert_eq!(
        kinds,
        [
            "adwrite", "approval", "ask", "durable", "job", "job", "mail", "plan", "play", "post",
            "reminder", "schedule"
        ],
        "{items:#?}"
    );
    assert_eq!(n, items.len());
    // Nothing held can start.
    assert_eq!(w.post("p-due").await["state"], "review");
    for k in ["c1", "c2"] {
        assert_eq!(
            w.one(&format!("{DUE_JOB}'00000000-0000-4000-8000-0000000000{k}'"))
                .await,
            "held"
        );
    }
    assert_eq!(
        w.one("select string_agg(status, ',' order by due_at) from outbound_reminders")
            .await,
        "held,skipped,due",
        "the day-before one is asked, the past meeting's is dropped, the later one stays"
    );
    assert_eq!(w.one("select status from ad_writes").await, "unknown");
    assert_eq!(w.one("select state from side_effects").await, "unknown");
    assert_eq!(w.one("select state from goal_plans").await, "paused");
    assert_eq!(
        w.one("select count(*)::text from agent_schedules where id like 's-%' and next_at > now()")
            .await,
        "2"
    );
    assert_eq!(w.one("select doc#>>'{mail,0,status}' || ',' || (doc#>>'{mail,1,status}') from abm_flow where company_id = $CO").await, "unknown,waiting");
    // Untouched: later, drafts, and work that sends and buys nothing.
    assert_eq!(w.post("p-later").await["state"], "scheduled");
    assert_eq!(w.post("p-draft").await["log"], json!([]));
    assert_eq!(
        w.one("select next_at::text from agent_schedules where id = 's-later'")
            .await,
        later
    );
    assert_eq!(
        w.one(&format!("{DUE_JOB}'00000000-0000-4000-8000-0000000000c3'"))
            .await,
        "due"
    );
    // The minute's recovery leaves held work alone.
    gtm_areas::recovery::sweep(&w.db).await;
    assert_eq!(
        w.one(&format!("{DUE_JOB}'00000000-0000-4000-8000-0000000000c2'"))
            .await,
        "held"
    );
    // The app stopped before it cleared its note: the same restore again changes nothing.
    let cards = "select count(*)::text from needs_attention where action->>'kind' = 'restored'";
    assert_eq!(w.hold("r1", &Value::Null).await, 0);
    assert_eq!(w.one(cards).await, "1");
}

#[tokio::test]
async fn it_went_out_settles_it_and_send_it_now_puts_it_back_due() {
    let Some(w) = world().await else { return };
    w.seed().await;
    w.hold("r1", &Value::Null).await;
    w.answer("post|p-due", false).await;
    let p = w.post("p-due").await;
    assert_eq!(p["state"], "scheduled");
    assert!(
        p["slot"].as_str() > Some(ago(1).as_str()),
        "due now, not a day late: {p}"
    );
    w.answer("job|00000000-0000-4000-8000-0000000000c1", false)
        .await;
    assert_eq!(
        w.one(&format!("{DUE_JOB}'00000000-0000-4000-8000-0000000000c1'"))
            .await,
        "due"
    );
    w.answer("job|00000000-0000-4000-8000-0000000000c2", true)
        .await;
    assert_eq!(
        w.one("select state from jobs where kind = 'search.publish'")
            .await,
        "done"
    );
    w.answer("mail|ml-1", false).await;
    w.answer("ask|k-1", true).await;
    assert_eq!(w.one("select doc#>>'{mail,0,status}' || ',' || (doc#>>'{asks,0,sentAt}' is not null)::text || ',' || coalesce(doc#>>'{asks,0,sendError}', '-') from abm_flow where company_id = $CO").await, "approved,true,-");
    w.answer("schedule|s-due", false).await;
    assert_eq!(
        w.one("select count(*)::text from jobs where kind = 'creatives.make' and state = 'queued'")
            .await,
        "1"
    );
    w.answer("plan|00000000-0000-4000-8000-0000000000e1", true)
        .await;
    assert_eq!(w.one("select p.state || ',' || r.n || ',' || r.state from goal_plans p join goal_plan_runs r on r.plan_id = p.id").await, "running,1,done");
    // Twice is once.
    w.answer("schedule|s-due", false).await;
    assert_eq!(
        w.one("select count(*)::text from jobs where kind = 'creatives.make'")
            .await,
        "1"
    );
    // The rest went out: the card is done.
    w.answer("*", true).await;
    assert_eq!(
        w.one("select grp from needs_attention where action->>'kind' = 'restored'")
            .await,
        "done"
    );
    assert_eq!(w.one("select status from ad_writes").await, "done");
    assert_eq!(
        w.one("select string_agg(state, ',') from side_effects")
            .await,
        "done"
    );
    assert_eq!(
        w.one("select state from durable_jobs where id = 'd-1'")
            .await,
        "failed",
        "its result isn't in the backup"
    );
    assert_eq!(
        w.post("p-due").await["state"],
        "scheduled",
        "answered before: kept"
    );
}

/// The same computer: the database being replaced still says what went out, so those ask nothing and never go again.
#[tokio::test]
async fn what_a_receipt_shows_as_finished_asks_nothing() {
    let Some(w) = world().await else { return };
    w.seed().await;
    // In the database being replaced, since the backup: the post, the postcard, the newsletter and the reminder went.
    w.run(
        "insert into social_publishes (company_id, post_id, status, post_urn) values ($CO, 'p-due', 'posted', 'urn:li:share:1');
         insert into external_actions (company_id, kind, target, idem_key, state, done_at, result) values
            ($CO, 'linkedin.post', 'p-due', 'k1', 'done', now(), '{\"urn\":\"urn:li:share:1\"}');
         update jobs set state = 'done', done_at = now() where kind = 'newsletter.send';
         update outbound_reminders set status = 'sent', sent_at = now() where kind = 'day';
         update agent_schedules set next_at = now() + interval '5 days' where id = 's-due'",
    )
    .await;
    sqlx::query("insert into external_actions (company_id, kind, target, idem_key, state, done_at) values ($1::uuid, $2, 'ml-1', 'k2', 'done', now())")
        .bind(&w.co).bind(gtm_areas::abm_flow::mail::MAIL_KIND).execute(&w.db).await.expect("mail receipt");
    let r = restored::receipts(&w.db, MADE).await;
    // The backup is back: none of it happened yet.
    w.run(
        "delete from social_publishes; delete from external_actions;
         update jobs set state = 'queued', done_at = null where kind = 'newsletter.send';
         update outbound_reminders set status = 'due', sent_at = null where kind = 'day';
         update agent_schedules set next_at = now() - interval '2 hours' where id = 's-due'",
    )
    .await;
    w.hold("r2", &r).await;
    let ids: Vec<String> = w
        .items()
        .await
        .iter()
        .map(|i| i["id"].as_str().unwrap_or("").to_owned())
        .collect();
    for gone in [
        "post|p-due",
        "mail|ml-1",
        "job|00000000-0000-4000-8000-0000000000c1",
        "schedule|s-due",
    ] {
        assert!(!ids.iter().any(|i| i == gone), "{gone} asks: {ids:?}");
    }
    assert!(!ids.iter().any(|i| i.starts_with("reminder|")), "{ids:?}");
    assert!(ids.contains(&"job|00000000-0000-4000-8000-0000000000c2".to_owned()));
    assert_eq!(
        w.one("select state from jobs where kind = 'newsletter.send'")
            .await,
        "done"
    );
    assert_eq!(
        w.one("select status from outbound_reminders where kind = 'day'")
            .await,
        "sent"
    );
    assert_eq!(
        w.one("select status || ',' || post_urn from social_publishes")
            .await,
        "posted,urn:li:share:1"
    );
    // The worker's next minute: the post is written back as posted, LinkedIn is never called.
    let net = wiremock::MockServer::start().await;
    let s = gtm_areas::social::Social {
        linkedin: std::sync::Arc::new(gtm_areas::social::publish::Composio {
            db: w.db.clone(),
            base: net.uri(),
        }),
        ..gtm_areas::social::Social::from_env(w.db.clone())
    };
    gtm_areas::social::publish::publish_due(&s, &w.co, chrono::Utc::now())
        .await
        .expect("publish");
    assert_eq!(w.post("p-due").await["state"], "posted");
    assert_eq!(net.received_requests().await.expect("requests").len(), 0);
}

/// LinkedIn that takes everything and remembers who each post went out as.
#[derive(Default, Clone)]
struct Fake(std::sync::Arc<std::sync::Mutex<Vec<String>>>);
impl gtm_areas::social::publish::LinkedIn for Fake {
    fn execute<'a>(
        &'a self,
        _: &'a str,
        a: Value,
    ) -> gtm_areas::write::BoxFut<'a, Result<Value, String>> {
        self.0
            .lock()
            .expect("lock")
            .push(a["author"].as_str().unwrap_or("").to_owned());
        Box::pin(async { Ok(json!({ "id": "urn:li:share:1" })) })
    }
    fn upload_image<'a>(
        &'a self,
        _: Vec<u8>,
        _: String,
        _: String,
        _: String,
    ) -> gtm_areas::write::BoxFut<'a, Result<Value, String>> {
        Box::pin(async { Err("no pictures here".into()) })
    }
}
impl gtm_areas::social::publish::LinkedInFor for Fake {
    fn client(
        &self,
        _: &str,
        _: &gtm_areas::social::publish::LiConn,
    ) -> std::sync::Arc<dyn gtm_areas::social::publish::LinkedIn> {
        std::sync::Arc::new(self.clone())
    }
}

/// A post held after a restore goes out, on "Send it now", as who it was approved for, whatever Post as was changed to
/// while it waited: one whose author is saved on it, and an older one that only had Post as.
#[tokio::test]
async fn a_held_post_still_goes_out_as_its_own_author() {
    let Some(w) = world().await else { return };
    let (acme, beta) = ("urn:li:organization:1", "urn:li:organization:2");
    sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status, account_info) values ($1::uuid, 'linkedin', 'composio', 'ca_1', 'active', $2)")
        .bind(&w.co)
        .bind(json!({ "urn": "urn:li:person:Sam", "name": "Sam", "pages": [{ "urn": acme, "name": "Acme" }, { "urn": beta, "name": "Beta" }] }))
        .execute(&w.db)
        .await
        .expect("conn");
    let conns = gtm_areas::connections::Conns::new(w.db.clone(), "http://127.0.0.1:9", "http://x");
    let post_as = async |urn: &str| {
        let ok = gtm_areas::connections::linkedin::set_post_as(&conns, &w.co, urn).await;
        assert!(ok.expect("set"));
    };
    post_as(acme).await;
    let post = |id: &str| json!({ "id": id, "state": "scheduled", "slot": ago(24), "account": "profile", "kind": "text", "text": format!("Hello {id}"), "log": [] });
    let mut named = post("p-named");
    named["postAs"] = json!({ "urn": "urn:li:person:Sam", "name": "Sam" });
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'gtm', $2)")
        .bind(&w.co)
        .bind(json!({ "social": { "posts": [post("p-old"), named] } }))
        .execute(&w.db)
        .await
        .expect("posts");

    assert_eq!(w.hold("r1", &Value::Null).await, 2);
    post_as(beta).await;
    w.answer("post|p-old", false).await;
    w.answer("post|p-named", false).await;
    let li = Fake::default();
    let s = gtm_areas::social::Social {
        linkedin: std::sync::Arc::new(li.clone()),
        ..gtm_areas::social::Social::from_env(w.db.clone())
    };
    let out = gtm_areas::social::publish::publish_due(&s, &w.co, chrono::Utc::now())
        .await
        .expect("publish");
    assert!(out.len() == 2 && out.iter().all(|o| o.ok), "{out:?}");
    let sent = li.0.lock().expect("lock").clone();
    assert_eq!(sent, [acme, "urn:li:person:Sam"]);
}

/// Table runs, search checks, columns and tables that re-run, sources that bring new rows, and the company's checks:
/// what was due waits, "It went out" and "Send it now" each do what they say, and later ones keep their time.
#[tokio::test]
async fn tables_searches_sources_and_checks_are_held_and_answered() {
    let Some(w) = world().await else { return };
    let t = |n: u8| format!("00000000-0000-4000-8000-0000000002{n:02}");
    let sql = "
        insert into tables (id, workspace_id, name, brief) values
            ('T1', $CO, 'Leads', '{}'), ('T2', $CO, 'Buyers', '{\"schedule\":{\"days\":7}}'), ('T3', $CO, 'Fresh', '{\"schedule\":{\"days\":7}}');
        insert into columns (id, table_id, key, name, kind, config, position) values
            ('T4', 'T1', 'email', 'Email', 'enrich', '{\"refresh_days\":7}', 1), ('T5', 'T2', 'phone', 'Phone', 'enrich', '{}', 1), ('T6', 'T3', 'site', 'Site', 'enrich', '{\"refresh_days\":7}', 1);
        insert into rows (id, table_id, position) values ('T7', 'T1', 1), ('T8', 'T2', 1), ('T9', 'T3', 1);
        insert into cells (row_id, column_id, table_id, status, updated_at) values
            ('T7', 'T4', 'T1', 'queued', now() - interval '20 days'), ('T8', 'T5', 'T2', 'done', now() - interval '20 days'), ('T9', 'T6', 'T3', 'done', now());
        insert into runs (id, table_id, column_keys, triggered_by) values ('T10', 'T1', '{email}', 'ui'), ('T11', 'T2', '{phone}', 'ui');
        insert into pipeline.job_queue (task, payload, key) values
            ('run_cell', '{\"runId\":\"T10\",\"rowId\":\"T7\"}', 'cell-1'), ('run_cell', '{\"runId\":\"T11\",\"rowId\":\"T8\"}', 'cell-2'),
            ('search_job', '{\"id\":\"s-1\"}', 's-1'), ('search_job', '{\"id\":\"s-2\"}', 's-2'),
            ('find_import', jsonb_build_object('companyId', $CO), 'f-1');
        insert into search_jobs (id, company_id, user_id, kind, status) values ('s-1', $CO, 'u', 'audit', 'queued'), ('s-2', $CO, 'u', 'ranks', 'running');
        insert into table_sources (id, table_id, kind, every, next_at) values
            ('T12', 'T1', 'maps', 'weekly', now() - interval '1 hour'), ('T13', 'T1', 'jobs', 'weekly', now() + interval '3 days');
        delete from schedules where company_id = $CO;
        insert into schedules (company_id, key, title, enabled, next_at) values
            ($CO, 'x.due', 'Weekly rank check', true, now() - interval '1 hour'), ($CO, 'x.later', 'Later check', true, now() + interval '3 days')";
    let mut q = sql.to_owned();
    for n in (1..=13).rev() {
        q = q.replace(&format!("T{n}'"), &format!("{}'", t(n)));
        q = q.replace(&format!("T{n}\""), &format!("{}\"", t(n)));
    }
    w.run(&q).await;
    w.hold("r1", &Value::Null).await;
    let mut ids: Vec<String> = w
        .items()
        .await
        .iter()
        .map(|i| i["id"].as_str().unwrap_or("").to_owned())
        .collect();
    ids.sort();
    let queued = ids
        .iter()
        .find(|i| i.starts_with("queue|"))
        .cloned()
        .expect("the import");
    let mut want = vec![
        "check|x.due".to_owned(),
        format!("column|{}", t(4)),
        queued.clone(),
        format!("run|{}", t(10)),
        format!("run|{}", t(11)),
        "search|s-1".into(),
        "search|s-2".into(),
        format!("source|{}", t(12)),
        format!("table|{}", t(2)),
    ];
    want.sort();
    assert_eq!(ids, want);
    let held =
        "select count(*)::text from pipeline.job_queue where run_at > now() + interval '1 year'";
    assert_eq!(w.one(held).await, "5");
    assert_eq!(
        w.one("select count(*)::text from table_sources where next_at > now()")
            .await,
        "2"
    );
    assert_eq!(w.one("select string_agg(skip_next::text, ',' order by key) from schedules where company_id = $CO").await, "true,false");
    // The hourly re-run passes these over, and stuck cells aren't queued again.
    assert_eq!(
        gtm_areas::outbound::tsched::schedule_tick(&w.db, chrono::Utc::now())
            .await
            .expect("tick"),
        0
    );
    assert_eq!(
        gtm_engine::runs::requeue_stuck(&w.db, 10)
            .await
            .expect("stuck"),
        0
    );
    // It went out.
    for i in [
        format!("run|{}", t(10)),
        "search|s-1".into(),
        format!("source|{}", t(12)),
        "check|x.due".into(),
        format!("table|{}", t(2)),
    ] {
        w.answer(&i, true).await;
    }
    assert_eq!(
        w.one("select count(*)::text from pipeline.job_queue where key in ('cell-1', 's-1')")
            .await,
        "0"
    );
    assert_eq!(
        w.one("select status from search_jobs where id = 's-1'")
            .await,
        "failed"
    );
    assert_eq!(
        w.one("select status from runs where column_keys = '{email}'")
            .await,
        "done"
    );
    assert_eq!(
        w.one("select count(*)::text from table_sources where next_at > now()")
            .await,
        "2"
    );
    assert_eq!(
        w.one("select skip_next::text from schedules where key = 'x.due'")
            .await,
        "true"
    );
    // Send it now.
    for i in [
        format!("run|{}", t(11)),
        "search|s-2".into(),
        format!("column|{}", t(4)),
        queued,
    ] {
        w.answer(&i, false).await;
    }
    assert_eq!(w.one(held).await, "0");
    assert_eq!(w.one("select count(*)::text from pipeline.job_queue where key in ('cell-2', 's-2', 'f-1') and run_at <= now()").await, "3");
    assert_eq!(w.one("select coalesce(config#>>'{refresh_at,skip_until}', '-') from columns where key = 'email'").await, "-");
    assert_eq!(
        w.one("select grp from needs_attention where action->>'kind' = 'restored'")
            .await,
        "done"
    );
}
