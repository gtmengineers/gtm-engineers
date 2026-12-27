//! A trigger's events are never dropped: one from while the app was closed asks before it runs, one over the
//! daily cap waits for the next day, one from before the trigger was switched on doesn't run.
use gtm_areas::b::triggers as T;
use serde_json::{Value, json};
use sqlx::PgPool;

const CO: &str = "00000000-0000-4000-8000-0000000000aa";

async fn event(db: &PgPool, name: &str, hours_ago: i32) {
    sqlx::query("insert into trigger_events (company_id, kind, source, ref, data, at) values ($1::uuid, 'crm.deal.created', 'hubspot', $2, $3, now() - make_interval(hours => $4))")
        .bind(CO)
        .bind(name)
        .bind(json!({ "name": name }))
        .bind(hours_ago)
        .execute(db)
        .await
        .expect("event");
}
async fn count(db: &PgPool, state: &str) -> i64 {
    sqlx::query_scalar("select count(*) from trigger_runs where state = $1")
        .bind(state)
        .fetch_one(db)
        .await
        .expect("count")
}
async fn jobs(db: &PgPool) -> i64 {
    sqlx::query_scalar("select count(*) from jobs where kind = 'trigger.ask'")
        .fetch_one(db)
        .await
        .expect("jobs")
}
async fn cards(db: &PgPool) -> Vec<(String, Value, Value)> {
    sqlx::query_as("select title, action, alt_action from needs_attention where id like 'trigger.late:%' and grp <> 'done' order by created_at")
        .fetch_all(db)
        .await
        .expect("cards")
}

#[tokio::test]
async fn nothing_that_came_in_is_dropped() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'Fernway')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("ws");
    let say = format!(
        "{} And end with the renewal date.",
        "Look them up. ".repeat(80)
    );
    let id = T::save_trigger(
        &db,
        CO,
        "ana@fernway.com",
        &T::SaveIn {
            id: None,
            name: "New deals".into(),
            event: "crm.deal.created".into(),
            filters: json!({}),
            then: json!({ "kind": "ask", "agent": "outbound", "say": say }),
            daily_cap: Some(2.),
            budget_id: None,
            enabled: true,
        },
    )
    .await
    .expect("save");
    let t = T::trigger_of(&db, CO, &id).await.expect("t").expect("t");
    assert_eq!(t.then["say"], json!(say), "instructions kept whole");
    sqlx::query("update agent_triggers set enabled_at = now() - interval '5 days'")
        .execute(&db)
        .await
        .expect("on since");

    // The app was closed over a weekend: three came in, and one from before the switch.
    for (n, h) in [("Old", 24 * 6), ("Fri", 60), ("Sat", 40), ("Sun", 30)] {
        event(&db, n, h).await;
    }
    T::match_events(&db, CO).await.expect("match");
    assert_eq!((jobs(&db).await, count(&db, "asked").await), (0, 3));
    let c = cards(&db).await;
    assert_eq!(c.len(), 1, "{c:?}");
    assert_eq!(c[0].0, "3 came in for “New deals” while the app was closed");
    let sub: String =
        sqlx::query_scalar("select sub from needs_attention where id like 'trigger.late:%'")
            .fetch_one(&db)
            .await
            .expect("sub");
    assert!(
        sub.contains("Runs all 3 now, more than its usual 2 a day")
            && sub.contains("Most it can cost: $0 in searches, plus 3 questions to your own AI"),
        "{sub}"
    );
    // Shown once: another look doesn't add a card or run anything.
    T::match_events(&db, CO).await.expect("again");
    assert_eq!((jobs(&db).await, cards(&db).await.len()), (0, 1));
    let b = &c[0].1["body"];
    let n = T::answer_late(
        &db,
        CO,
        b["trigger"].as_str().expect("t"),
        b["upTo"].as_str().expect("upTo"),
        true,
    )
    .await
    .expect("yes");
    assert_eq!((n, jobs(&db).await), (3, 3));
    // A second yes starts nothing twice.
    let n = T::answer_late(&db, CO, &id, b["upTo"].as_str().expect("upTo"), true)
        .await
        .expect("yes again");
    assert_eq!((n, jobs(&db).await), (0, 3));

    // Over the daily cap (2, already used): kept for the next day, then started by the clock, still two a day.
    for n in ["A", "B", "C"] {
        event(&db, n, 0).await;
    }
    T::match_events(&db, CO).await.expect("over");
    assert_eq!((jobs(&db).await, count(&db, "waiting").await), (3, 3));
    assert_eq!(T::tick_waiting(&db).await.expect("no room"), 0);
    let next_day = || async {
        sqlx::query("update trigger_runs set at = at - interval '25 hours'")
            .execute(&db)
            .await
            .expect("a day later");
    };
    next_day().await;
    assert_eq!(T::tick_waiting(&db).await.expect("room"), 1);
    T::match_events(&db, CO).await.expect("next day");
    assert_eq!((jobs(&db).await, count(&db, "waiting").await), (5, 1));
    next_day().await;
    T::match_events(&db, CO).await.expect("day after");
    assert_eq!((jobs(&db).await, count(&db, "waiting").await), (6, 0));

    // "Leave them": nothing runs, and they don't come back.
    event(&db, "Late", 30).await;
    T::match_events(&db, CO).await.expect("late");
    let up: String =
        sqlx::query_scalar("select max(event_id)::text from trigger_runs where state = 'asked'")
            .fetch_one(&db)
            .await
            .expect("up");
    T::answer_late(&db, CO, &id, &up, false).await.expect("no");
    assert_eq!((jobs(&db).await, count(&db, "skipped").await), (6, 1));
}

#[tokio::test]
async fn a_webhooks_fields_and_long_filter_words_are_kept() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'Fernway')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("ws");
    let words = "renewal of the master services agreement "
        .repeat(8)
        .trim()
        .to_owned();
    let id = T::save_trigger(
        &db,
        CO,
        "ana@fernway.com",
        &T::SaveIn {
            id: None,
            name: "Demo form".into(),
            event: "webhook".into(),
            filters: json!({ "contains": words }),
            then: json!({ "kind": "ask", "agent": "outbound", "say": "Read it" }),
            daily_cap: None,
            budget_id: None,
            enabled: true,
        },
    )
    .await
    .expect("save");
    let t = T::trigger_of(&db, CO, &id).await.expect("t").expect("t");
    assert_eq!(t.filters["contains"], json!(words));
    for note in [words.clone(), words[..130].to_owned()] {
        sqlx::query("insert into trigger_events (company_id, kind, source, ref, data) values ($1::uuid, 'webhook', 'webhook', $2, $3)")
            .bind(CO)
            .bind(&note)
            .bind(json!({ "trigger": id, "fields": { "email": "jo@acme.com", "budget": "40k", "note": note } }))
            .execute(&db)
            .await
            .expect("event");
    }
    T::match_events(&db, CO).await.expect("match");
    let sent: Vec<Value> = sqlx::query_scalar("select input from jobs where kind = 'trigger.ask'")
        .fetch_all(&db)
        .await
        .expect("jobs");
    assert_eq!(
        sent.len(),
        1,
        "only the one with every filter word: {sent:?}"
    );
    let text = sent[0]["text"].as_str().expect("text");
    assert!(
        text.contains("budget: 40k") && text.contains(&format!("note: {words}")),
        "{text}"
    );
    assert_eq!(sent[0]["textIs"], "The fields sent");
}
