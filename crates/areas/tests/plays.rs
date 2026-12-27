//! A play end to end on mock data: a draft from the library, answers until its steps are built, a test run on 10
//! companies (nothing sent), publish, a live run that saves to Audiences and posts to Slack, and the schedule tick.
use gtm_areas::plays::{engine as P, engine::BoxFut, engine::Destinations};
use serde_json::{Map, Value, json};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

#[derive(Default)]
struct Sent(Mutex<Vec<String>>);
impl Destinations for Sent {
    fn slack<'a>(
        &'a self,
        _ws: &'a str,
        channel: &'a str,
        text: &'a str,
    ) -> BoxFut<'a, Result<String, String>> {
        self.0
            .lock()
            .expect("lock")
            .push(format!("{channel} {text}"));
        Box::pin(async { Ok("Posted".into()) })
    }
    fn crm<'a>(
        &'a self,
        _ws: &'a str,
        _app: &'a str,
        people: Vec<Value>,
    ) -> BoxFut<'a, Result<String, String>> {
        Box::pin(async move { Ok(format!("{} added", people.len())) })
    }
    fn webhook<'a>(&'a self, _url: &'a str, _p: Value) -> BoxFut<'a, Result<String, String>> {
        Box::pin(async { Ok("Sent".into()) })
    }
}

async fn finish(db: &sqlx::PgPool, sent: Arc<Sent>, table: &str) {
    let d = db.clone();
    let hook: gtm_engine::executor::OnFinish = Arc::new(move |db, t| {
        let sent = sent.clone();
        Box::pin(async move {
            P::finish_play_run(&db, sent.as_ref(), &t)
                .await
                .ok()
                .flatten()
        })
    });
    let e = gtm_engine::executor::Engine::mock(d.clone()).with_finish(hook);
    let runner = gtm_jobs::Runner::new(d.clone(), e.tasks(), 16, "plays-test");
    let stop = runner.stopper();
    let h = tokio::spawn(async move { runner.run().await });
    let done = tokio::time::timeout(Duration::from_secs(90), async {
        loop {
            let s: Option<String> = sqlx::query_scalar("select r.status from play_runs r join tables t on t.play_run_id = r.id where t.id::text = $1")
                .bind(table).fetch_one(&d).await.expect("status");
            if s.as_deref() == Some("done") { break; }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }).await;
    stop();
    h.await.expect("join").expect("runner");
    done.expect("play run finished");
}

#[tokio::test]
async fn hiring_play() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let ws: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let p = P::create_play(&db, &ws, "hiring", None, &Map::new())
        .await
        .expect("create");
    let id = p["id"].as_str().expect("id").to_owned();
    assert_eq!(P::next_question(&p).expect("q")["field"], "industry");
    let answers = json!({ "industry": "B2B SaaS", "employees_min": 11, "employees_max": 200, "countries": ["United States"],
        "personas": ["Head of Growth"], "roles": ["Paid social"], "send": "Smartlead", "slack": "#sales" });
    let (play, ready, summary) = P::set_inputs(&db, &id, answers.as_object().expect("o").clone())
        .await
        .expect("inputs");
    assert!(ready, "next: {:?}", P::next_question(&play));
    assert!(summary.expect("summary").len() > 20);
    assert!(
        P::publish_play(&db, "00000000-0000-0000-0000-000000000000", None)
            .await
            .is_err()
    );

    let sent = Arc::new(Sent::default());
    let r = P::start_run(&db, &id, true, "test", None)
        .await
        .expect("test run");
    assert_eq!(r["records"], 10);
    finish(&db, sent.clone(), r["table_id"].as_str().expect("t")).await;
    let s: Value = sqlx::query_scalar("select summary from play_runs where id::text = $1")
        .bind(r["run_id"].as_str())
        .fetch_one(&db)
        .await
        .expect("s");
    assert!(
        s["destinations"]
            .as_array()
            .expect("d")
            .iter()
            .all(|d| !d["text"].as_str().unwrap_or("").starts_with("Failed")),
        "{s}"
    );
    assert!(
        sent.0.lock().expect("l").is_empty(),
        "a test run sends nothing"
    );

    let live = P::publish_play(&db, &id, None).await.expect("publish");
    assert_eq!(
        (live["status"].as_str(), live["version"].as_i64()),
        (Some("live"), Some(1))
    );
    assert!(
        live["next_run_at"].is_string(),
        "a weekly play is scheduled"
    );
    sqlx::query("update plays set next_run_at = now() - interval '1 minute' where id::text = $1")
        .bind(&id)
        .execute(&db)
        .await
        .expect("due");
    let started = P::tick_plays(&db, chrono::Utc::now()).await.expect("tick");
    assert_eq!(started.len(), 1);
    finish(
        &db,
        sent.clone(),
        started[0]["table_id"].as_str().expect("t"),
    )
    .await;
    let companies: i64 = sqlx::query_scalar("select count(*) from entities where kind = 'company'")
        .fetch_one(&db)
        .await
        .expect("n");
    assert!(companies > 0, "written back to Audiences");
    // Slack isn't connected: the rows wait (nothing posted), and go once it is (the app's deliverWaiting).
    let live_run: Value = sqlx::query_scalar("select summary from play_runs where id::text = $1")
        .bind(started[0]["run_id"].as_str())
        .fetch_one(&db)
        .await
        .expect("s");
    let waiting = live_run["waiting"].as_array().map_or(0, Vec::len);
    assert!(waiting > 0, "{live_run}");
    {
        assert!(
            sent.0.lock().expect("l").is_empty(),
            "nothing posted before Slack is connected"
        );
        assert!(
            live_run["destinations"]
                .as_array()
                .expect("d")
                .iter()
                .any(|d| d["text"]
                    .as_str()
                    .unwrap_or("")
                    .contains("waiting: connect Slack to post them")),
            "{live_run}"
        );
        assert_eq!(
            P::deliver_waiting(&db, sent.as_ref()).await.expect("w"),
            0,
            "still not connected"
        );
        gtm_areas::outbound::settings::set_connection(&db, &ws, "slack", true)
            .await
            .expect("connect");
        // Connected: Work asks first, and nothing old goes by itself.
        assert_eq!(P::deliver_waiting(&db, sent.as_ref()).await.expect("w"), 0);
        assert!(sent.0.lock().expect("l").is_empty(), "no yes yet");
        let cards: Vec<Value> = sqlx::query_scalar("select to_jsonb(n) from needs_attention n where company_id = $1::uuid and grp = 'needs' and id like 'waiting:%'")
            .bind(&ws).fetch_all(&db).await.expect("cards");
        assert!(!cards.is_empty(), "Work asks about them");
        let body = &cards[0]["action"]["body"];
        assert_eq!(
            (&cards[0]["action"]["name"], &body["send"]),
            (&json!("effects.sendWaiting"), &json!(true)),
            "{}",
            cards[0]
        );
        P::decide_waiting(
            &db,
            &ws,
            body["run"].as_str().expect("run"),
            body["key"].as_str().expect("key"),
            true,
        )
        .await
        .expect("yes");
        assert!(P::deliver_waiting(&db, sent.as_ref()).await.expect("w") > 0);
        assert!(
            !sent.0.lock().expect("l").is_empty(),
            "posted once connected"
        );
        assert_eq!(
            P::deliver_waiting(&db, sent.as_ref()).await.expect("w"),
            0,
            "only once"
        );
    }
    let runs = P::play_runs(&db, &id).await.expect("runs");
    assert_eq!(runs.len(), 2);
    assert_eq!(
        P::trigger_label(&live["trigger"], Some("hiring")),
        "Every week"
    );
}
