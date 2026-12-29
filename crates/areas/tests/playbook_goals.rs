//! A playbook's goal and its number, on a real Postgres: a place that is certain is used without asking, an
//! unclear one is asked once, booked calls count and cancelled ones don't, a number is never compared with a time
//! nothing was read for, and posts are judged by views when that is what a playbook is for.
use chrono::{DateTime, Duration, Utc};
use gtm_areas::b::{measure as M, posts as P};
use gtm_db::testing::TempPg;
use serde_json::{Value, json};
use sqlx::PgPool;

const CO: &str = "00000000-0000-4000-8000-0000000000e1";
const OTHER: &str = "00000000-0000-4000-8000-0000000000e2";
const PLAN: &str = "00000000-0000-4000-8000-0000000000f1";

async fn db() -> Option<(TempPg, PgPool)> {
    let pg = TempPg::start().await?;
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    for id in [CO, OTHER] {
        sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'Fernway')")
            .bind(id)
            .execute(&db)
            .await
            .expect("company");
    }
    Some((pg, db))
}
async fn connect(db: &PgPool, co: &str, tool: &str) {
    sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status) values ($1::uuid, $2, 'composio', 'ca_1', 'active')")
        .bind(co).bind(tool).execute(db).await.expect("connection");
}
async fn plan(db: &PgPool, measure: Value, started: DateTime<Utc>) {
    sqlx::query(
        "insert into goal_plans (id, company_id, chat_id, goal, title, steps, state, approved_at, measure)
         values ($1::uuid, $2::uuid, gen_random_uuid(), 'g', 't', '[]'::jsonb, 'running', $3, $4::jsonb)
         on conflict (id) do update set measure = excluded.measure, approved_at = excluded.approved_at",
    )
    .bind(PLAN).bind(CO).bind(started).bind(measure.to_string()).execute(db).await.expect("plan");
}
async fn booked(
    db: &PgPool,
    co: &str,
    source: &str,
    id: &str,
    event: &str,
    at: DateTime<Utc>,
    off: bool,
) {
    sqlx::query("insert into calendar_bookings values ($1::uuid, $2, $3, $4, $5, $6)")
        .bind(co)
        .bind(source)
        .bind(id)
        .bind(event)
        .bind(at)
        .bind(off)
        .execute(db)
        .await
        .expect("booking");
}
async fn read(db: &PgPool, source: &str, from: DateTime<Utc>) {
    sqlx::query("insert into calendar_reads (company_id, source, covers_from) values ($1::uuid, $2, $3) on conflict (company_id, source) do update set covers_from = excluded.covers_from")
        .bind(CO).bind(source).bind(from).execute(db).await.expect("read");
}
async fn state(db: &PgPool, m: &Value, started: Option<DateTime<Utc>>) -> Value {
    M::state(db, CO, PLAN, Some(m), started, Utc::now())
        .await
        .expect("state")
}

#[tokio::test]
async fn demos_are_counted_where_they_are_booked() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let (now, demos) = (
        Utc::now(),
        json!({ "kind": "demos", "name": "Demos booked", "target": 10 }),
    );
    let start = now - Duration::days(20);
    plan(&db, demos.clone(), start).await;
    // Nothing connected: one question, with what could be connected and the way out.
    let g = state(&db, &demos, Some(start)).await;
    assert_eq!(g["ask"]["why"], "nowhere", "{g}");
    let has = |g: &Value, k: &str, v: &str| {
        g["choices"]
            .as_array()
            .expect("choices")
            .iter()
            .any(|c| c[k] == v)
    };
    assert!(
        has(&g, "connect", "calendly")
            && has(&g, "connect", "cal-com")
            && has(&g, "connect", "analytics")
            && has(&g, "source", "told")
    );
    assert!(M::check_line(&g).contains("Where do you see that number"));
    // A CRM: a new deal may not be a demo, so it is asked.
    connect(&db, CO, "hubspot").await;
    let g = state(&db, &demos, Some(start)).await;
    assert_eq!(g["ask"]["why"], "which", "{g}");
    // A calendar: no question. Nothing is claimed before it was read.
    connect(&db, CO, "calendly").await;
    let g = state(&db, &demos, Some(start)).await;
    assert!(
        g["ask"].is_null() && g["source"] == "calendly" && g["now"].is_null(),
        "{g}"
    );
    booked(
        &db,
        CO,
        "calendly",
        "a",
        "Demo",
        now - Duration::days(1),
        false,
    )
    .await;
    booked(
        &db,
        CO,
        "calendly",
        "b",
        "Demo",
        now - Duration::days(3),
        false,
    )
    .await;
    booked(
        &db,
        CO,
        "calendly",
        "c",
        "Demo",
        now - Duration::days(3),
        true,
    )
    .await;
    booked(
        &db,
        CO,
        "calendly",
        "d",
        "Demo",
        now - Duration::days(30),
        false,
    )
    .await;
    booked(
        &db,
        OTHER,
        "calendly",
        "e",
        "Demo",
        now - Duration::days(2),
        false,
    )
    .await;
    // Read only since it started: no "before".
    read(&db, "calendly", start - Duration::hours(1)).await;
    let g = state(&db, &demos, Some(start)).await;
    assert!(g["now"] == 2.0 && g["before"].is_null(), "{g}");
    read(&db, "calendly", now - Duration::days(90)).await;
    let g = state(&db, &demos, Some(start)).await;
    assert!(g["now"] == 2.0 && g["before"] == 1.0, "{g}");
    assert_eq!(
        M::check_line(&g),
        " Demos booked since it started: 2 of 10 (the same time before: 1)."
    );
    // Another kind of call on the same calendar: the demo one is plain.
    booked(
        &db,
        CO,
        "calendly",
        "f",
        "Support call",
        now - Duration::days(1),
        false,
    )
    .await;
    let g = state(&db, &demos, Some(start)).await;
    assert!(g["source"] == "calendly|Demo" && g["now"] == 2.0, "{g}");
    // Two that could be it: theirs to pick, and the pick holds.
    booked(
        &db,
        CO,
        "calendly",
        "g",
        "Intro call",
        now - Duration::days(1),
        false,
    )
    .await;
    let g = state(&db, &demos, Some(start)).await;
    assert_eq!(g["ask"]["why"], "which", "{g}");
    let picked = M::norm(&json!({ "source": "calendly" }), Some(&demos))
        .expect("a goal")
        .expect("said");
    assert_eq!(state(&db, &picked, Some(start)).await["now"], 4.0);
    // Signed out: said, never a zero.
    sqlx::query("update connections set status = 'expired' where tool_key = 'calendly'")
        .execute(&db)
        .await
        .expect("out");
    let g = state(&db, &picked, Some(start)).await;
    assert!(
        g["ask"]["why"] == "out" && g["ask"]["tool"] == "Calendly" && g["now"].is_null(),
        "{g}"
    );
}

async fn ga(db: &PgPool, metric: &str, event: Option<&str>, days_ago: i64, v: f64) {
    let dims = event.map_or(json!({}), |e| json!({ "event": e }));
    let key = event.map_or(String::new(), |e| format!("event={e}"));
    sqlx::query("insert into wh.metrics_daily (company_id, source, day, metric, dims, dims_key, value) values ($1::uuid, 'google_analytics', current_date - $2::int, $3, $4::jsonb, $5, $6)")
        .bind(CO).bind(days_ago as i32).bind(metric).bind(dims.to_string()).bind(key).bind(v).execute(db).await.expect("ga");
}
#[tokio::test]
async fn analytics_counts_visits_and_a_conversion_by_its_name() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let start = Utc::now() - Duration::days(10);
    connect(&db, CO, "analytics").await;
    for d in 1..=40 {
        ga(&db, "sessions", None, d, if d <= 10 { 20.0 } else { 10.0 }).await;
        ga(&db, "key_events", Some("demo_booked"), d, 1.0).await;
        ga(&db, "key_events", Some("file_download"), d, 5.0).await;
    }
    // Visitors with Analytics connected: never asked.
    let g = state(
        &db,
        &json!({ "kind": "visits", "name": "Website visits" }),
        Some(start),
    )
    .await;
    assert!(
        g["ask"].is_null() && g["source"] == "ga" && g["now"] == 200.0 && g["before"] == 100.0,
        "{g}"
    );
    // The one conversion that is plainly a demo counts demos, by its own name only.
    let g = state(
        &db,
        &json!({ "kind": "demos", "name": "Demos booked" }),
        Some(start),
    )
    .await;
    assert!(g["source"] == "ga|demo_booked" && g["now"] == 10.0, "{g}");
    // No conversion that fits: asked, with theirs as answers.
    let g = state(
        &db,
        &json!({ "kind": "signups", "name": "Sign-ups" }),
        Some(start),
    )
    .await;
    assert_eq!(g["ask"]["why"], "which", "{g}");
}

#[tokio::test]
async fn a_number_they_tell_us_and_views() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let now = Utc::now();
    let start = now - Duration::days(8);
    let told = json!({ "kind": "demos", "name": "Demos booked", "source": "told" });
    plan(&db, told.clone(), start).await;
    let g = state(&db, &told, Some(start)).await;
    assert!(g["due"] == true && g["now"].is_null(), "{g}");
    M::tell(&db, CO, PLAN, 4.0, None, None).await.expect("told");
    M::tell(&db, CO, PLAN, 3.0, None, None)
        .await
        .expect("three more");
    assert_eq!(state(&db, &told, Some(start)).await["now"], 7.0);
    let two_ago = (now - Duration::days(2)).format("%Y-%m-%d").to_string();
    M::tell(&db, CO, PLAN, 2.0, Some(&two_ago), None)
        .await
        .expect("earlier");
    M::tell_total(&db, CO, PLAN, 10.0, None)
        .await
        .expect("total");
    assert_eq!(state(&db, &told, Some(start)).await["now"], 10.0);
    M::tell_total(&db, CO, PLAN, 1.0, None)
        .await
        .expect("corrected down");
    let g = state(&db, &told, Some(start)).await;
    assert!(
        g["due"] == false && g["now"] == 1.0 && g["before"].is_null(),
        "{g}"
    );
    assert!(M::tell(&db, CO, PLAN, -1.0, None, None).await.is_err());

    // Posts that say their views: judged by responses until a playbook is for views.
    for i in 0..7i64 {
        P::give(&db, CO, "instagram", &[json!({ "url": format!("https://www.instagram.com/p/a{i}"), "text": format!("Post {i}"),
            "posted": (now - Duration::days(3 + i)).format("%Y-%m-%d").to_string(), "likes": 2, "comments": 0, "views": 100 * (i + 1) })], now).await.expect("post");
    }
    let score = |v: &Value| v["posts"][0]["score"].as_f64().expect("score");
    assert_eq!(
        score(
            &P::view(&db, CO, &Default::default())
                .await
                .map(|v| json!({ "posts": v["rows"] }))
                .expect("v")
        ),
        2.0
    );
    let views = json!({ "kind": "views", "name": "Post views" });
    plan(&db, views.clone(), start).await;
    assert_eq!(
        score(
            &P::view(&db, CO, &Default::default())
                .await
                .map(|v| json!({ "posts": v["rows"] }))
                .expect("v")
        ),
        100.0
    );
    let g = state(&db, &views, Some(start)).await;
    // The five that went out since: 100 to 500 or 600, by the hour of the day; never an "earlier" from two stray posts.
    assert!(
        g["source"] == "posts" && g["now"].as_f64().is_some_and(|n| n >= 1500.0),
        "{g}"
    );
}

/// A LinkedIn plan for views was offered "Connect Instagram": only a plan that posts there is.
#[tokio::test]
async fn instagram_is_offered_only_to_a_plan_that_posts_there() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let views = json!({ "kind": "views", "name": "Post views" });
    plan(&db, views.clone(), Utc::now()).await;
    let names = |g: &Value| {
        g["choices"]
            .as_array()
            .expect("choices")
            .iter()
            .map(|c| c["name"].as_str().expect("name").to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names(&state(&db, &views, None).await),
        [
            "Count likes and comments instead",
            "I'll tell you the number"
        ]
    );
    let g = state(
        &db,
        &json!({ "kind": "responses", "name": "Likes and comments" }),
        None,
    )
    .await;
    assert_eq!(
        names(&g),
        ["Add the account you post from", "I'll tell you the number"]
    );
    sqlx::query("update goal_plans set goal = 'A daily Instagram post'")
        .execute(&db)
        .await
        .expect("goal");
    assert_eq!(
        names(&state(&db, &views, None).await)[0],
        "Connect Instagram"
    );
}

/// "We booked 3 this week already", said before the yes: the starting point, never the playbook's result.
#[tokio::test]
async fn a_number_from_before_the_yes_is_not_its_doing() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let told = json!({ "kind": "demos", "name": "Demos booked", "source": "told" });
    plan(&db, told.clone(), Utc::now()).await;
    sqlx::query("update goal_plans set approved_at = null, state = 'draft'")
        .execute(&db)
        .await
        .expect("draft");
    M::tell(&db, CO, PLAN, 3.0, None, None).await.expect("told");
    assert_eq!(state(&db, &told, None).await["lately"], 3.0);
    let now = Utc::now();
    sqlx::query("update goal_plans set approved_at = $1, state = 'running'")
        .bind(now)
        .execute(&db)
        .await
        .expect("yes");
    assert!(state(&db, &told, Some(now)).await["now"].is_null());
    M::tell(&db, CO, PLAN, 2.0, None, None).await.expect("told");
    assert_eq!(state(&db, &told, Some(now)).await["now"], 2.0);
}
