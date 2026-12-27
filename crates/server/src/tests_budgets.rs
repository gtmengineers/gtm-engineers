//! A monthly budget stops paid work and the ways on work end to end: what the person sees, asking for more,
//! carrying on afterwards, and an API key's own budget.
use crate::tests_spend::{World, world};
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use gtm_areas::b::budgets as B;
use serde_json::{Value, json};
use tower::ServiceExt;

async fn get(w: &World, uri: &str) -> Value {
    let res = crate::api::routes(w.api.clone(), true)
        .oneshot(
            Request::get(uri)
                .header("x-forwarded-for", "9.9.9.9")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    let b = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .expect("body");
    serde_json::from_slice(&b).unwrap_or(Value::Null)
}
async fn budget(w: &World, b: Value) -> String {
    let (st, v) = w
        .post("/api/budgets", json!({ "action": "save", "budget": b }))
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    v["id"].as_str().expect("id").to_owned()
}

/// A scheduled check stopped by its budget: failed as a budget's stop (not tried again by itself), a Try again card on
/// Work with the reason, then more from an admin and the same check holds its price on that budget.
#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_scheduled_run_carries_on_after_more_is_given() {
    let Some(w) = world().await else { return };
    sqlx::query("insert into company_state (company_id, key, doc, version, updated_by) values ($1, 'search', $2::jsonb, 1, 't')")
        .bind(&w.co)
        .bind(json!({ "context": { "site": "fernway.com", "company": "Fernway", "country": "United States" } }))
        .execute(&w.db)
        .await
        .expect("profile");
    let b = budget(
        &w,
        json!({ "name": "Brand", "limitUsd": 0, "everyone": true, "areas": ["pr", "ads"] }),
    )
    .await;
    sqlx::query("insert into agent_schedules (company_id, id, agent, name, job, frequency, budget_id) values ($1::uuid, 's1', 'ads', 'Brand check', 'ads.brandCheck', 'weekly', $2)")
        .bind(&w.co).bind(&b).execute(&w.db).await.expect("schedule");
    let run = || async {
        let id: String = sqlx::query_scalar("insert into jobs (company_id, kind, state, input, schedule_id) values ($1::uuid, 'ads.brandCheck', 'queued', '{}', 's1') returning id::text")
            .bind(&w.co).fetch_one(&w.db).await.expect("job");
        crate::api::actions::runner::run_job(&w.api, &id)
            .await
            .expect("ran");
        let r: (String, Option<String>, Option<String>) = sqlx::query_as(
            "select state, error, progress->>'failKind' from jobs where id::text = $1",
        )
        .bind(&id)
        .fetch_one(&w.db)
        .await
        .expect("row");
        r
    };
    let (state, error, kind) = run().await;
    let error = error.unwrap_or_default();
    assert_eq!(
        (state.as_str(), kind.as_deref()),
        ("failed", Some("budget"))
    );
    assert!(error.contains("Brand is used up for "), "{error}");
    assert!(error.contains("The schedule “Brand check”"), "{error}");
    assert_eq!(w.fake.asked(), Vec::<String>::new(), "nothing was bought");
    let (sub, primary): (String, Value) = sqlx::query_as(
        "select sub, primary_action from needs_attention where id = 'failed:ads.brandCheck'",
    )
    .fetch_one(&w.db)
    .await
    .expect("card");
    assert_eq!((sub, &primary["label"]), (error, &json!("Try again")));
    // The screen is told which budget, and asks for more.
    let r = get(&w, "/api/budgets?refused=1").await;
    assert_eq!(r["refused"]["budget"]["name"], "Brand", "{r}");
    assert_eq!(r["admin"], json!(true), "an admin adds it, never asks: {r}");
    let (st, v) = w
        .post(
            "/api/budgets",
            json!({ "action": "ask", "budget_id": b, "amount": 5 }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let (st, d) = w
        .post(
            "/api/budgets",
            json!({ "action": "decide", "id": v["id"], "choice": "give" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{d}");
    assert!(get(&w, "/api/budgets?refused=1").await["refused"].is_null());
    // Now it gets past the budget: its hold is made there, and it stops only because this test has no data key.
    let (_, error, kind) = run().await;
    let error = error.unwrap_or_default();
    assert!(
        error.contains("Google's results didn't come back"),
        "{error}"
    );
    assert_ne!(kind.as_deref(), Some("budget"));
    let paid: Vec<Option<String>> = sqlx::query_scalar("select budget_id from ledger")
        .fetch_all(&w.db)
        .await
        .expect("ledger");
    assert_eq!(paid, vec![Some(b)]);
}

/// An admin stopped by a budget gives it more in one step; no request is left waiting for themselves.
#[tokio::test(flavor = "multi_thread")]
async fn an_admin_gives_a_budget_more_at_once() {
    let Some(w) = world().await else { return };
    let b = budget(
        &w,
        json!({ "name": "Brand", "limitUsd": 5, "everyone": true }),
    )
    .await;
    let (st, v) = w
        .post(
            "/api/budgets",
            json!({ "action": "give", "budget_id": b, "amount": 20 }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let r = get(&w, "/api/budgets").await;
    assert_eq!(r["requests"], json!([]), "{r}");
    let one = r["budgets"]
        .as_array()
        .and_then(|l| l.iter().find(|x| x["id"] == json!(b)))
        .cloned()
        .unwrap_or_default();
    assert_eq!(
        (one["extraUsd"].as_f64(), one["leftUsd"].as_f64()),
        (Some(20.), Some(25.)),
        "{one}"
    );
}

/// A web request is the person's: refused before anything is bought, in words that name the budget.
#[tokio::test(flavor = "multi_thread")]
async fn a_screens_paid_button_is_stopped_too() {
    let Some(w) = world().await else { return };
    let b = budget(&w, json!({ "name": "Setup", "everyone": true })).await;
    B::pause_budget(&w.db, &w.co, &b, true)
        .await
        .expect("paused");
    let (st, v) = w
        .post("/api/site/read", json!({ "url": "fernway.com" }))
        .await;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    assert_eq!(w.fake.asked(), Vec::<String>::new());
    assert_eq!(st, StatusCode::PAYMENT_REQUIRED, "{v}");
    let e = v["error"].as_str().unwrap_or_default();
    assert!(e.contains("Setup is paused"), "{e}");
    // What it would pay from says so before the click too.
    let p = get(&w, "/api/budgets?area=search").await;
    assert_eq!(p["budget"]["name"], "Setup", "{p}");
    assert_eq!(p["budget"]["paused"], json!(true), "{p}");
}

/// Requests made with an API key pay from the budget the key names, also the work they queue.
#[tokio::test(flavor = "multi_thread")]
async fn an_api_key_pays_from_its_budget() {
    let Some(w) = world().await else { return };
    let b = budget(
        &w,
        json!({ "name": "Partners", "limitUsd": 1, "people": ["x@fernway.io"] }),
    )
    .await;
    sqlx::query("insert into api_keys (workspace_id, name, prefix, hash, scopes, budget_id) values ($1::uuid, 'Partner', 'gtm_abc', $2, '{read}', $3)")
        .bind(&w.co).bind(gtm_auth::compat::hash_token("gtm_abcdef")).bind(&b)
        .execute(&w.db).await.expect("key");
    let mut h = axum::http::HeaderMap::new();
    h.insert(
        "authorization",
        "Bearer gtm_abcdef".parse().expect("header"),
    );
    gtm_providers::spend::for_company(None, async {
        crate::api::mcp::caller(&w.api, &h).await.expect("caller");
        let spend = || async {
            gtm_engine::ledger::charge_now(
                &w.db,
                gtm_engine::ledger::Reserve {
                    company: &w.co,
                    user: "engine",
                    agent: "outbound",
                    action_key: "outbound.data",
                    units: 1.,
                    reference: "x",
                    credits: Some(80.),
                    why: "",
                },
                0.8,
                None,
                Default::default(),
            )
            .await
            .map_err(|e| e.to_string())
        };
        // Handed to another task, as background work is.
        let queued = gtm_engine::spend::carry(async { gtm_engine::budgets::payer() });
        let p = tokio::spawn(queued).await.expect("task").expect("a payer");
        assert_eq!(p.budget_id, b);
        spend().await.expect("fits");
        let e = spend().await.expect_err("past the key's budget");
        assert!(e.contains("Partners is used up for "), "{e}");
        assert!(e.contains("The API key “Partner”"), "{e}");
    })
    .await;
}

/// The alert level and "used up" are a card on Work, once a month each; a hold alone makes none; a handled card stays
/// handled; more room closes the open one; a budget with no limit has none.
#[tokio::test(flavor = "multi_thread")]
async fn a_budget_at_its_alert_shows_on_work_once_a_month() {
    let Some(w) = world().await else { return };
    let b = budget(
        &w,
        json!({ "name": "Brand", "limitUsd": 10, "alertPct": 80, "everyone": true, "areas": ["pr"] }),
    )
    .await;
    let free = budget(
        &w,
        json!({ "name": "Free", "everyone": true, "areas": ["ads"] }),
    )
    .await;
    let spend = async |id: &str, credits: i32, status: &str| {
        sqlx::query("insert into ledger (company_id, user_id, agent, action_key, credits, status, budget_id, at) values ($1::uuid, 'u', 'pr', 'x', $2, $3, $4, now())")
            .bind(&w.co).bind(credits).bind(status).bind(id).execute(&w.db).await.expect("ledger");
    };
    let cards = async || {
        B::note_levels(&w.db).await.expect("levels");
        sqlx::query_as::<_, (String, String, String)>("select id, grp, title from needs_attention where company_id = $1::uuid and id like 'budget:%' order by created_at, id")
            .bind(&w.co).fetch_all(&w.db).await.expect("cards")
    };
    let month = B::ny_period(chrono::Utc::now());
    spend(&b, 500, "settled").await;
    spend(&free, 90_000, "settled").await;
    // Held, not spent: no card yet.
    spend(&b, 500, "reserved").await;
    assert_eq!(cards().await, vec![]);
    sqlx::query("update ledger set status = 'refunded' where status = 'reserved'")
        .execute(&w.db)
        .await
        .expect("refund");
    spend(&b, 320, "settled").await;
    let alert = format!("budget:{b}:{month}:alert");
    let c = cards().await;
    assert_eq!(c.len(), 1, "{c:?}");
    assert_eq!(
        (c[0].0.as_str(), c[0].1.as_str()),
        (alert.as_str(), "needs")
    );
    assert!(
        c[0].2
            .starts_with("Brand budget has used 82% of its limit for "),
        "{c:?}"
    );
    // It is on the Work screen; "Got it" closes it and it doesn't come back.
    let work = gtm_areas::b::chief::work_rows(&w.db, &w.co)
        .await
        .expect("work");
    assert!(
        work.iter()
            .any(|r| r["id"] == json!(alert) && r["primary"]["label"] == "Got it"),
        "{work:?}"
    );
    sqlx::query("update needs_attention set grp = 'done', done_at = now() where id = $1")
        .bind(&alert)
        .execute(&w.db)
        .await
        .expect("handled");
    let c = cards().await;
    assert_eq!((c.len(), c[0].1.as_str()), (1, "done"), "{c:?}");
    // Used up: its own card, once.
    spend(&b, 180, "settled").await;
    cards().await;
    let c = cards().await;
    assert_eq!(c.len(), 2, "{c:?}");
    assert_eq!(
        (c[1].0.clone(), c[1].1.as_str()),
        (format!("budget:{b}:{month}:used"), "needs")
    );
    // A higher limit closes it.
    sqlx::query("update spend_budgets set limit_usd = 100 where id = $1")
        .bind(&b)
        .execute(&w.db)
        .await
        .expect("raise");
    assert!(cards().await.iter().all(|c| c.1 == "done"));
    // Last month's card doesn't stop this month's, and closes once its month is over.
    sqlx::query("update needs_attention set id = replace(id, $1, '2020-01'), grp = 'needs' where id like 'budget:%:used'")
        .bind(&month).execute(&w.db).await.expect("older");
    sqlx::query("update spend_budgets set limit_usd = 10 where id = $1")
        .bind(&b)
        .execute(&w.db)
        .await
        .expect("lower");
    let c = cards().await;
    let grp = |id: String| c.iter().find(|x| x.0 == id).map(|x| x.1.clone());
    assert_eq!(
        grp(format!("budget:{b}:2020-01:used")).as_deref(),
        Some("done"),
        "{c:?}"
    );
    assert_eq!(
        grp(format!("budget:{b}:{month}:used")).as_deref(),
        Some("needs"),
        "{c:?}"
    );
}

/// Over a month change the Spend screen's total, its budget and the Work card count the same:
/// a hold from last month alone makes no card; settled now it is this month's.
#[tokio::test(flavor = "multi_thread")]
async fn the_spend_screen_and_work_agree_over_a_month_change() {
    let Some(w) = world().await else { return };
    let b = budget(
        &w,
        json!({ "name": "Brand", "limitUsd": 10, "alertPct": 80, "everyone": true, "areas": ["pr"] }),
    )
    .await;
    let last = "date_trunc('month', now(), 'America/New_York') - interval '2 minutes'";
    let id: String = sqlx::query_scalar(&format!("insert into ledger (company_id, user_id, agent, action_key, credits, status, budget_id, at) values ($1::uuid, 'u', 'pr', 'x', 900, 'reserved', $2, {last}) returning id::text"))
        .bind(&w.co).bind(&b).fetch_one(&w.db).await.expect("hold");
    // Settled last month: last month's everywhere.
    sqlx::query(&format!("insert into ledger (company_id, user_id, agent, action_key, credits, status, budget_id, at, settled_at) values ($1::uuid, 'u', 'pr', 'x', 300, 'settled', $2, {last}, {last})"))
        .bind(&w.co).bind(&b).execute(&w.db).await.expect("settled");
    let seen = async || {
        B::note_levels(&w.db).await.expect("levels");
        let cards: i64 = sqlx::query_scalar(
            "select count(*) from needs_attention where id like 'budget:%' and grp = 'needs'",
        )
        .fetch_one(&w.db)
        .await
        .expect("cards");
        let d = get(&w, "/api/budgets").await;
        let mine = d["budgets"]
            .as_array()
            .and_then(|x| x.iter().find(|x| x["id"] == json!(b)).cloned())
            .expect("budget");
        (
            cards,
            d["wallet"]["spentUsd"].as_f64(),
            d["lastMonthUsd"].as_f64(),
            mine["spentUsd"].as_f64(),
        )
    };
    assert_eq!(seen().await, (0, Some(0.), Some(3.), Some(9.)));
    gtm_engine::ledger::settle(&w.db, &id, 9., None, None, None, Default::default())
        .await
        .expect("settle");
    assert_eq!(seen().await, (1, Some(9.), Some(3.), Some(9.)));
}
