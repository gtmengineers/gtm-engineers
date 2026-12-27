use gtm_engine::{
    executor::Engine,
    runs,
    tables::{self, ColumnSpec},
};
use serde_json::{Value, json};
use sqlx::Row;
use std::time::Duration;
use uuid::Uuid;
async fn db() -> Option<(gtm_db::testing::TempPg, sqlx::PgPool)> {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("SKIP: TempPg unavailable");
        return None;
    };
    let pool = gtm_db::connect(&pg.url, 24)
        .await
        .expect("connect to TempPg");
    Some((pg, pool))
}
async fn column(
    db: &sqlx::PgPool,
    t: &str,
    key: &str,
    kind: &str,
    cfg: Value,
    condition: Option<&str>,
) {
    tables::add_column(
        db,
        t,
        &ColumnSpec {
            key: key.into(),
            name: key.into(),
            kind: kind.into(),
            config: cfg,
            run_condition: condition.map(str::to_owned),
        },
    )
    .await
    .expect("add column");
}
async fn finish(db: &sqlx::PgPool, e: &Engine, run: Uuid) {
    let runner = gtm_jobs::Runner::new(db.clone(), e.tasks(), 24, "engine-test");
    let stop = runner.stopper();
    let handle = tokio::spawn(async move { runner.run().await });
    let result = tokio::time::timeout(Duration::from_secs(90), async {
        loop {
            let r = runs::get_run(db, &run.to_string()).await.expect("get run");
            if r["status"] == "done" {
                assert_eq!(r["done"], r["total"]);
                break;
            }
            tokio::time::sleep(Duration::from_millis(30)).await
        }
    })
    .await;
    stop();
    handle.await.expect("runner join").expect("runner result");
    result.expect("run finished in time");
}
#[tokio::test]
async fn thousand_cells_mixed_providers_exactly_once() {
    let Some((_pg, db)) = db().await else { return };
    let ws = tables::create_workspace(&db, "Concurrency")
        .await
        .expect("workspace");
    let t = tables::create_table(&db, &ws.to_string(), "Mixed", "company")
        .await
        .expect("table")
        .to_string();
    column(
        &db,
        &t,
        "hiring",
        "enrichment",
        json!({"op":"hiring.signals","input":{"domain":"{{domain}}"}}),
        None,
    )
    .await;
    column(
        &db,
        &t,
        "contact",
        "enrichment",
        json!({"op":"decision_maker","input":{"domain":"{{domain}}","titles":["COO"]}}),
        None,
    )
    .await;
    column(&db,&t,"email_found","waterfall",json!({"steps":[{"op":"email.find","input":{"full_name":"{{contact.name}}","domain":"{{domain}}"}}],"verify":{"op":"email.verify","input":{"email":"{{__value.email}}"}},"max_cost_usd":0.05}),Some("!!{{contact.name}}")).await;
    column(
        &db,
        &t,
        "funding",
        "enrichment",
        json!({"op":"signal.funding","input":{"domain":"{{domain}}"}}),
        None,
    )
    .await;
    let rows = (0..250)
        .map(|i| json!({"company":format!("Company {i}"),"domain":format!("company{i}.com")}))
        .collect::<Vec<_>>();
    assert_eq!(
        tables::add_rows(&db, &t, &rows, "test")
            .await
            .expect("rows"),
        250
    );
    let keys = ["hiring", "contact", "email_found", "funding"].map(str::to_owned);
    let r = runs::create_run(&db, &t, &keys, "test", None, false)
        .await
        .expect("run");
    assert_eq!(r.total, 1000);
    let e = Engine::mock(db.clone());
    finish(&db, &e, r.run_id).await;
    let completed:i64=sqlx::query_scalar("select count(*) from cells c join columns col on col.id=c.column_id where c.table_id=$1 and col.kind<>'input' and c.status not in ('queued','running','empty')").bind(Uuid::parse_str(&t).expect("uuid")).fetch_one(&db).await.expect("count");
    assert_eq!(completed, 1000);
    let calls: i64 = sqlx::query_scalar("select count(*) from provider_calls where run_id=$1")
        .bind(r.run_id)
        .fetch_one(&db)
        .await
        .expect("calls");
    // Redelivery after success never calls a provider or increments done.
    let cell = sqlx::query("select row_id,column_id from cells where table_id=$1 limit 1")
        .bind(Uuid::parse_str(&t).expect("uuid"))
        .fetch_one(&db)
        .await
        .expect("cell");
    let job = gtm_engine::CellJob {
        run_id: r.run_id,
        row_id: cell.get("row_id"),
        column_id: cell.get("column_id"),
    };
    let mut deliveries = tokio::task::JoinSet::new();
    for _ in 0..16 {
        let e = e.clone();
        let j = job.clone();
        deliveries.spawn(async move { e.run_cell(j, false).await });
    }
    while let Some(r) = deliveries.join_next().await {
        r.expect("join").expect("redelivery")
    }
    let run = runs::get_run(&db, &r.run_id.to_string())
        .await
        .expect("run");
    assert_eq!(run["done"], 1000);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("select count(*) from provider_calls where run_id=$1")
            .bind(r.run_id)
            .fetch_one(&db)
            .await
            .expect("calls"),
        calls
    );
    let (logged,charged):(f64,f64)=sqlx::query_as("select (select coalesce(sum(cost_usd),0)::float8 from provider_calls where workspace_id=$1 and payer='managed'),(select coalesce(sum(usd_cost),0)::float8 from ledger where company_id=$1 and action_key='outbound.data')").bind(ws).fetch_one(&db).await.expect("ledger");
    assert!((logged - charged).abs() < 1e-8);
    let max:f64=sqlx::query_scalar("select coalesce(max(cost_usd),0)::float8 from cells where table_id=$1 and column_id=(select id from columns where table_id=$1 and key='email_found')").bind(Uuid::parse_str(&t).expect("uuid")).fetch_one(&db).await.expect("cap");
    assert!(max <= 0.05);
    let rerun = runs::create_run(&db, &t, &keys, "test", None, false)
        .await
        .expect("rerun");
    finish(&db, &e, rerun.run_id).await;
    let after:f64=sqlx::query_scalar("select coalesce(sum(cost_usd),0)::float8 from provider_calls where workspace_id=$1 and payer='managed'").bind(ws).fetch_one(&db).await.expect("spend");
    assert!((after - logged).abs() < 1e-8, "rerun uses cache");
    let view = tables::table_view(&db, &t, 0, 500, None)
        .await
        .expect("view");
    assert_eq!(view["rows"].as_array().expect("rows").len(), 250);
    let report = gtm_engine::report::build_report(&db, &t)
        .await
        .expect("report");
    let s = report.to_string().to_lowercase();
    for banned in ["treg", "apollo", "credits", "supplier", "managed key"] {
        assert!(!s.contains(banned), "report leaks {banned}")
    }
}
#[tokio::test]
async fn monthly_client_cap_is_atomic_and_workspace_isolated() {
    let Some((_pg, db)) = db().await else { return };
    let ws = tables::create_workspace(&db, "Cap").await.expect("ws");
    sqlx::query("insert into provider_calls(workspace_id,operation,payer,cache_key,outcome) select $1,'decision_maker','client','seed:'||n,'hit' from generate_series(1,999) n").bind(ws).execute(&db).await.expect("seed");
    let now = chrono::Utc::now();
    let mut tasks = tokio::task::JoinSet::new();
    for n in 0..20 {
        let db = db.clone();
        tasks.spawn(async move {
            gtm_engine::data::call_operation(
                &db,
                &gtm_engine::registry::get_operation("decision_maker").expect("op"),
                &json!({"domain":format!("cap{n}.com")}),
                &gtm_engine::data::CallOptions::new(ws),
                now,
            )
            .await
        });
    }
    let mut holds = 0;
    while let Some(r) = tasks.join_next().await {
        let r = r.expect("join").expect("call");
        if r.hold {
            holds += 1;
            assert_eq!(
                r.message.as_deref(),
                Some("Client tool's monthly cap reached")
            )
        }
    }
    assert_eq!(holds, 19);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "select count(*) from provider_calls where workspace_id=$1 and payer='client'"
        )
        .bind(ws)
        .fetch_one(&db)
        .await
        .expect("count"),
        1000
    );
    let ws2 = tables::create_workspace(&db, "Other").await.expect("ws2");
    let r = gtm_engine::data::call_operation(
        &db,
        &gtm_engine::registry::get_operation("decision_maker").expect("op"),
        &json!({"domain":"cap0.com"}),
        &gtm_engine::data::CallOptions::new(ws2),
        now,
    )
    .await
    .expect("other call");
    assert!(!r.hold);
}
#[tokio::test]
async fn conditions_missing_locked_cancel_history_and_report_actions() {
    let Some((_pg, db)) = db().await else { return };
    let ws = tables::create_workspace(&db, "Northwind")
        .await
        .expect("ws");
    let t = tables::create_table(&db, &ws.to_string(), "Engine e2e", "company")
        .await
        .expect("table")
        .to_string();
    column(&db,&t,"fit","judge",json!({"question":"Fits?","context":{"employees":"{{employees}}","domain":"{{domain}}"},"accept_above":0.6,"reject_below":0.35}),None).await;
    column(
        &db,
        &t,
        "contact",
        "enrichment",
        json!({"op":"decision_maker","input":{"domain":"{{domain}}"}}),
        Some("{{fit.verdict}} === 'keep'"),
    )
    .await;
    column(&db,&t,"email_found","waterfall",json!({"steps":[{"op":"email.find","input":{"full_name":"{{contact.name}}","domain":"{{domain}}"}}],"verify":{"op":"email.verify","input":{"email":"{{__value.email}}"}},"prefs":{"catch_all":false}}),Some("!!{{contact.name}}")).await;
    tables::add_rows(&db,&t,&(0..25).map(|i|json!({"company":format!("Co {i}"),"domain":format!("test{i}.com"),"employees":if i%2==0{2}else{50}})).collect::<Vec<_>>(),"test").await.expect("rows");
    let thread: Uuid = sqlx::query_scalar(
        "insert into agent_threads(workspace_id,table_id) values($1,$2) returning id",
    )
    .bind(ws)
    .bind(Uuid::parse_str(&t).expect("uuid"))
    .fetch_one(&db)
    .await
    .expect("thread");
    let keys = ["fit", "contact", "email_found"].map(str::to_owned);
    let run = runs::create_run(&db, &t, &keys, "test", None, false)
        .await
        .expect("run");
    let e = Engine::mock(db.clone());
    finish(&db, &e, run.run_id).await;
    let view = tables::table_view(&db, &t, 0, 500, None)
        .await
        .expect("view");
    for row in view["rows"].as_array().expect("rows") {
        if row["cells"]["fit"]["data"]["verdict"] == "drop" {
            assert_eq!(row["cells"]["contact"]["status"], "skipped")
        }
    }
    let client_calls: i64 = sqlx::query_scalar(
        "select count(*) from provider_calls where workspace_id=$1 and payer='client'",
    )
    .bind(ws)
    .fetch_one(&db)
    .await
    .expect("client calls");
    assert!(client_calls > 0, "client connection served contacts");
    gtm_engine::report::post_report(&db, &run.run_id.to_string(), None)
        .await
        .expect("repeat report delivery");
    let messages: i64 =
        sqlx::query_scalar("select count(*) from agent_messages where thread_id=$1")
            .bind(thread)
            .fetch_one(&db)
            .await
            .expect("report count");
    assert_eq!(messages, 1, "one report per run");
    let posted: Value = sqlx::query_scalar("select content from agent_messages where thread_id=$1")
        .bind(thread)
        .fetch_one(&db)
        .await
        .expect("posted report");
    assert_eq!(posted[0]["type"], "report");
    let actions = posted[0]["actions"].as_array().expect("actions");
    assert!(actions.iter().any(|a| a["id"] == "more_email:email_found"));
    assert!(actions.iter().any(|a| a["id"] == "send"));
    for value in [&view, &posted] {
        let text = value.to_string().to_lowercase();
        for banned in [
            "treg",
            "apollo",
            "credit",
            "supplier",
            "we provide",
            "managed key",
        ] {
            assert!(!text.contains(banned), "customer output leaks {banned}");
        }
    }
    let found = |v: &Value| {
        v["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .filter(|r| r["cells"]["email_found"]["status"] == "done")
            .count()
    };
    let action = gtm_engine::report::perform_action(&db, &t, "more_email:email_found", "test")
        .await
        .expect("find missing emails");
    let action_run = Uuid::parse_str(action["run_id"].as_str().expect("run id")).expect("uuid");
    finish(&db, &e, action_run).await;
    let after = tables::table_view(&db, &t, 0, 500, None)
        .await
        .expect("after");
    assert!(
        found(&after) > found(&view),
        "pattern step found more emails"
    );
    for before in view["rows"].as_array().expect("rows") {
        let row = after["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .find(|r| r["id"] == before["id"])
            .expect("same row");
        assert_ne!(row["cells"]["email_found"]["status"], "stale");
        if before["cells"]["email_found"]["status"] == "done" {
            assert_eq!(row["cells"]["email_found"], before["cells"]["email_found"]);
        }
    }
    let action_run = runs::get_run(&db, &action_run.to_string())
        .await
        .expect("action run");
    assert!(action_run["total"].as_u64().expect("total") < 25);
    assert!(
        runs::create_run(&db, &t, &["nope".into()], "test", None, false)
            .await
            .expect_err("unknown")
            .to_string()
            .contains("Unknown columns: nope")
    );
    assert!(
        runs::create_run(&db, &t, &["domain".into()], "test", None, false)
            .await
            .is_err()
    );
    let canceled = runs::create_run(&db, &t, &keys, "test", None, false)
        .await
        .expect("cancel run");
    runs::cancel_run(&db, &canceled.run_id.to_string())
        .await
        .expect("cancel");
    assert_eq!(
        runs::get_run(&db, &canceled.run_id.to_string())
            .await
            .expect("get")["status"],
        "cancelled"
    );
    let report = gtm_engine::report::build_report(&db, &t)
        .await
        .expect("report");
    assert!(
        report["text"]
            .as_str()
            .expect("text")
            .starts_with("25 rows")
    );
}

#[tokio::test]
async fn live_typed_waterfall_logs_failed_attempt_and_fallback() {
    use gtm_engine::{ColumnRecord, RowValues, data::CallOptions};
    use gtm_providers::{HttpPolicy, Mode, Providers, Response};
    let Some((_pg, db)) = db().await else { return };
    let ws = tables::create_workspace(&db, "Live fixture")
        .await
        .expect("workspace");
    let fixture = |status, body, cost_usd| Response {
        status,
        body,
        cost_usd,
        call_id: Some("fixture-call".into()),
        treg_error: false,
        pending: false,
        served_by: None,
        metered: false,
    };
    let p = Providers::new(
        Mode::Mock,
        "invalid://no-network",
        None,
        HttpPolicy::default(),
    )
    .expect("client")
    .with_mock("icypeas.people.profile.url", fixture(503, json!({}), 0.002))
    .with_mock(
        "treg.people.identity.resolve",
        fixture(
            200,
            json!({"linkedin_url":"https://www.linkedin.com/in/jane-doe/"}),
            0.0198,
        ),
    );
    let engine = Engine::live(db.clone(), p);
    let col = ColumnRecord {
        id: Uuid::new_v4(),
        table_id: Uuid::new_v4(),
        key: "linkedin".into(),
        name: "LinkedIn".into(),
        kind: "waterfall".into(),
        config: json!({"wtype":"linkedin","input":{"full_name":"Jane Doe","domain":"acme.example","email":"jane@acme.example"},"prefs":{"mode":"custom","providers":[{"key":"icypeas-url","on":true},{"key":"findymail","on":true}],"cap_usd":0.05}}),
        run_condition: None,
        depends_on: vec![],
        position: 0,
        version: 1,
    };
    let result = engine
        .execute(&col, &RowValues::new(), &CallOptions::new(ws))
        .await
        .expect("execute");
    assert_eq!(result.status, "done");
    assert_eq!(result.payer, "managed");
    assert!((result.cost - 0.0218).abs() < 1e-10);
    assert_eq!(
        result.data.as_ref().expect("data")["tried"],
        json!(["icypeas-url:error", "findymail:hit"])
    );
    let calls:Vec<(String,f64)>=sqlx::query_as("select outcome,cost_usd::float8 from provider_calls where workspace_id=$1 order by created_at,operation").bind(ws).fetch_all(&db).await.expect("calls");
    assert_eq!(calls.len(), 2);
    assert!(
        calls
            .iter()
            .any(|(kind, cost)| kind == "error" && *cost == 0.002)
    );
    assert!(
        calls
            .iter()
            .any(|(kind, cost)| kind == "hit" && *cost == 0.0198)
    );
    let cached = engine
        .execute(&col, &RowValues::new(), &CallOptions::new(ws))
        .await
        .expect("cached");
    // Failed steps are not cached; the successful fallback is free on a second execution.
    assert!((cached.cost - 0.002).abs() < 1e-10);
}

/// New columns come in the order their fields first appear (Node's order), not alphabetically, and numbering has no
/// gaps when some keys already have a column.
#[tokio::test]
async fn added_rows_keep_field_order() {
    let Some((_pg, db)) = db().await else { return };
    let ws = tables::create_workspace(&db, "Order")
        .await
        .expect("workspace");
    let t = tables::create_table(&db, &ws.to_string(), "People", "company")
        .await
        .expect("table")
        .to_string();
    tables::add_rows(
        &db,
        &t,
        &[json!({"full_name":"A","title":"B","list":"","customer":"yes"})],
        "test",
    )
    .await
    .expect("rows");
    tables::add_rows(
        &db,
        &t,
        &[json!({"title":"C","zeta":"1","alpha":"2"})],
        "test",
    )
    .await
    .expect("rows");
    let cols: Vec<(String, i32)> = sqlx::query_as(
        "select key, position from columns where table_id::text=$1 order by position",
    )
    .bind(&t)
    .fetch_all(&db)
    .await
    .expect("columns");
    let keys: Vec<&str> = cols.iter().map(|c| c.0.as_str()).collect();
    // A company table starts with company, domain, employees, country.
    assert_eq!(
        keys,
        [
            "company",
            "domain",
            "employees",
            "country",
            "full_name",
            "title",
            "list",
            "customer",
            "zeta",
            "alpha"
        ]
    );
    assert_eq!(
        cols.iter().map(|c| c.1).collect::<Vec<_>>(),
        (0..10).collect::<Vec<_>>()
    );
}

/// The seeded price list is the app's (lib/server/credits.ts PRICE_SEED, copied by vectors/gen-prices.mts): every key,
/// credits, est_usd, all active; and a database seeded with the older $0.005 brief is brought to $0.04 by 0077.
#[tokio::test]
async fn price_list_matches_the_app() {
    let Some((_pg, db)) = db().await else { return };
    gtm_engine::ledger::ensure_prices(&db)
        .await
        .expect("seed prices");
    let seed = &*gtm_engine::ledger::PRICE_SEED;
    let rows: Vec<(String, String, String, f64, String, f64, bool)> = sqlx::query_as(
        "select action_key, agent, label, credits::float8, unit, est_usd::float8, active from price_list order by action_key",
    )
    .fetch_all(&db)
    .await
    .expect("prices");
    assert_eq!(rows.len(), seed.len());
    for s in seed {
        let k = s[0].as_str().expect("key");
        let r = rows
            .iter()
            .find(|r| r.0 == k)
            .unwrap_or_else(|| panic!("{k} not seeded"));
        assert_eq!(
            json!([r.0, r.1, r.2, r.3, r.4, r.5]),
            json!([s[0], s[1], s[2], s[3].as_f64(), s[4], s[5].as_f64()]),
            "{k}"
        );
        assert!(r.6, "{k} active");
    }
    let est = |k: &'static str| {
        let db = db.clone();
        async move {
            sqlx::query_scalar::<_, f64>(
                "select est_usd::float8 from price_list where action_key = $1",
            )
            .bind(k)
            .fetch_one(&db)
            .await
            .expect(k)
        }
    };
    // The app's own values, the ones the older copy had wrong or lacked.
    assert_eq!(est("search.brief").await, 0.04);
    assert_eq!(est("search.ai_probe").await, 0.008);
    assert_eq!(est("search.read_page").await, 0.003);
    assert_eq!(est("ads.brand_check").await, 0.01);
    sqlx::query("update price_list set est_usd = 0.005 where action_key = 'search.brief'")
        .execute(&db)
        .await
        .expect("old brief");
    sqlx::raw_sql(include_str!(
        "../../../migrations/0077_brief_price_matches_app.sql"
    ))
    .execute(&db)
    .await
    .expect("0077");
    assert_eq!(est("search.brief").await, 0.04);
}

/// "All matches" reads every match, not the first 100, and the count isn't stopped at 500.
#[tokio::test]
async fn a_lookup_reads_every_match() {
    let Some((_pg, db)) = db().await else { return };
    let ws = tables::create_workspace(&db, "Northwind")
        .await
        .expect("ws");
    let mut t = vec![];
    for n in ["Deals", "Accounts"] {
        t.push(
            tables::create_table(&db, &ws.to_string(), n, "company")
                .await
                .expect("table")
                .to_string(),
        );
    }
    let deals: Vec<Value> = (0..620)
        .map(|i| json!({ "company": format!("Deal {i:03}"), "domain": "acme.com" }))
        .collect();
    tables::add_rows(&db, &t[0], &deals, "test")
        .await
        .expect("deals");
    tables::add_rows(
        &db,
        &t[1],
        &[json!({ "company": "Acme", "domain": "acme.com" })],
        "test",
    )
    .await
    .expect("account");
    let look = |take: &str, all: bool| json!({ "table_id": t[0], "match": "{{domain}}", "there": "domain", "take": take, "all": all });
    column(&db, &t[1], "n", "link", look("__count", false), None).await;
    column(&db, &t[1], "names", "link", look("company", true), None).await;
    let run = runs::create_run(
        &db,
        &t[1],
        &["n".to_owned(), "names".to_owned()],
        "test",
        None,
        false,
    )
    .await
    .expect("run");
    finish(&db, &Engine::mock(db.clone()), run.run_id).await;
    let v = tables::table_view(&db, &t[1], 0, 5, None)
        .await
        .expect("view");
    let c = &v["rows"][0]["cells"];
    assert_eq!(c["n"]["display"], "620");
    let names = c["names"]["display"].as_str().expect("names");
    assert_eq!(names.split(", ").count(), 620);
    assert!(names.starts_with("Deal 000, ") && names.ends_with("Deal 619"));
}
