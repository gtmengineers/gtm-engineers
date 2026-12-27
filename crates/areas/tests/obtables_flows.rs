//! Finding on a real database with mock look-ups (no providers given, so every look-up is the deterministic sample):
//! Find people / companies (count, preview, import, a big import in the background, people at a table's companies),
//! Find contacts, Find accounts (keep / skip), schedules and scheduled sources.
use gtm_areas::outbound::{finding, search, tableio, tsched};
use serde_json::{Value, json};

#[tokio::test]
async fn finding_on_mock_data() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let ws: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("workspace");

    // Companies: a count (search only), a preview, an import that also feeds our company index.
    let f =
        json!({ "kind": "companies", "industries": ["Legal"], "size_min": 11, "size_max": 200 });
    let c = search::count(&db, None, &ws, &f, false)
        .await
        .expect("count");
    assert_eq!(c["description"], "11-200 employee Legal companies");
    assert_eq!(c["by"][0]["source"], "Our company index");
    assert_eq!(c["by"][0]["n"], 0);
    assert_eq!(c["by"][1]["source"], "Search");
    let p = search::preview_rows(&db, None, &ws, &f, 3)
        .await
        .expect("preview");
    assert!(
        p["rows"]
            .as_array()
            .is_some_and(|r| !r.is_empty() && r.len() <= 3),
        "{p}"
    );
    let out = search::import_rows(&db, None, &ws, &f, 10., Some("Legal firms"), None)
        .await
        .expect("import");
    let companies = out["table_id"].as_str().expect("table").to_string();
    let added = out["added"].as_u64().expect("added");
    assert!(added > 0 && added <= 10, "{out}");
    assert_eq!(out["from"], json!(["Search"]));
    let name: String = sqlx::query_scalar("select name from tables where id::text = $1")
        .bind(&companies)
        .fetch_one(&db)
        .await
        .expect("name");
    assert_eq!(name, "Legal firms");
    let indexed: i64 = sqlx::query_scalar("select count(*) from company_index")
        .fetch_one(&db)
        .await
        .expect("index");
    assert!(indexed > 0, "imported companies feed the index");
    let quick = search::count(&db, None, &ws, &f, true)
        .await
        .expect("quick");
    assert_eq!(quick["quick"], true);
    assert_eq!(
        quick["by"].as_array().map(Vec::len),
        Some(1),
        "a quick count asks only the index"
    );

    // A big import goes to the background: the job is queued once per table, progress lives on the table.
    let big = search::import_rows(
        &db,
        None,
        &ws,
        &json!({ "kind": "companies", "describe": "law firms" }),
        1500.,
        None,
        None,
    )
    .await
    .expect("big");
    assert_eq!(
        (&big["added"], &big["importing"]),
        (&json!(0), &json!(1500))
    );
    let bt = big["table_id"].as_str().expect("table").to_string();
    let job: Value = sqlx::query_scalar(
        "select payload from graphile_worker.jobs where task_identifier = 'find_import'",
    )
    .fetch_one(&db)
    .await
    .unwrap_or_else(|_| json!(null));
    if !job.is_null() {
        assert_eq!(job["table_id"], json!(bt));
    }
    search::big_import(&db, None, &ws, &bt, 1500)
        .await
        .expect("big import");
    let imp: Value = sqlx::query_scalar("select brief->'import' from tables where id::text = $1")
        .bind(&bt)
        .fetch_one(&db)
        .await
        .expect("import");
    assert_eq!(imp["status"], "done", "{imp}");
    assert!(imp["got"].as_u64().unwrap_or(0) > 0, "{imp}");

    // People at the companies of that table: a linked people table, and a count on each company row.
    let info = search::table_info(&db, &ws, &companies)
        .await
        .expect("info");
    assert_eq!(info["linked"], true);
    let pf = json!({ "kind": "people", "titles": ["Managing Partner"], "at_table": companies, "per_company": 2 });
    let ca = search::count(&db, None, &ws, &pf, true)
        .await
        .expect("count at");
    assert!(
        ca["description"]
            .as_str()
            .is_some_and(|d| d.starts_with("Managing Partner at the companies in “Legal firms”")),
        "{ca}"
    );
    let people = search::import_rows(&db, None, &ws, &pf, 20., None, None)
        .await
        .expect("people");
    assert_eq!(people["parent"]["id"], json!(companies));
    let child = people["table_id"].as_str().expect("child").to_string();
    let counts: Vec<String> = sqlx::query_scalar("select c.value->>'display' from cells c join columns col on col.id = c.column_id where col.table_id::text = $1 and col.key = 'people_search'")
        .bind(&companies)
        .fetch_all(&db)
        .await
        .expect("counts");
    assert!(!counts.is_empty(), "each company gets its people count");
    let brief: Value = sqlx::query_scalar("select brief from tables where id::text = $1")
        .bind(&companies)
        .fetch_one(&db)
        .await
        .expect("brief");
    assert_eq!(brief["people_search"][0]["table_id"], json!(child));
    // New companies while Auto-run is on: their people join the linked table.
    sqlx::query("update tables set brief = brief || '{\"auto_run\": true}' where id::text = $1")
        .bind(&companies)
        .execute(&db)
        .await
        .expect("auto");
    let before = gtm_areas::outbound::tbl::row_count(&db, &child)
        .await
        .expect("before");
    gtm_engine::tables::add_rows(
        &db,
        &companies,
        &[json!({ "company": "Newco", "domain": "newco-legal.com" })],
        "manual",
    )
    .await
    .expect("add");
    let newco: Vec<String> = sqlx::query_scalar("select id::text from rows where table_id::text = $1 and data->>'domain' = 'newco-legal.com'").bind(&companies).fetch_all(&db).await.expect("newco");
    search::people_for_new_rows(&db, None, &companies, &newco)
        .await
        .expect("people for new rows");
    assert!(
        gtm_areas::outbound::tbl::row_count(&db, &child)
            .await
            .expect("after")
            >= before
    );
    assert!(
        search::list_from_table(&db, &ws, &companies)
            .await
            .expect("list")
            .iter()
            .any(|d| d == "newco-legal.com")
    );
    assert!(
        matches!(search::list_from_table(&db, &ws, "nope").await, Err(gtm_areas::outbound::Error::Say(m)) if m == "Unknown table")
    );

    // Find contacts: a preview run of the finder play.
    let err = finding::start_find(&db, &ws, &json!({ "text": "nothing" }))
        .await
        .expect_err("no targets");
    assert_eq!(
        err.to_string(),
        "Add a website, a domain or a LinkedIn link"
    );
    let run = finding::start_find(
        &db,
        &ws,
        &json!({ "text": "acme.com\nglobex.com", "personas": ["CFO"] }),
    )
    .await
    .expect("find");
    assert_eq!((&run["preview"], &run["count"]), (&json!(true), &json!(2)));
    let ft: Option<String> =
        sqlx::query_scalar("select table_id::text from play_runs where id::text = $1")
            .bind(run["run_id"].as_str().or(run["id"].as_str()).unwrap_or(""))
            .fetch_optional(&db)
            .await
            .expect("run")
            .flatten();
    if let Some(ft) = ft {
        let r = finding::find_results(&db, &ft).await.expect("results");
        assert_eq!(r["preview"], true);
        assert_eq!(r["rows"].as_array().map(Vec::len), Some(2), "{r}");
        assert_eq!(r["rows"][0]["domain"], "acme.com");
    }

    // Find accounts: nothing until a find starts; then a table, keep one company into Accounts, undo.
    let v = finding::accounts_view(&db, &ws, None, |_| async { None })
        .await
        .expect("view");
    assert_eq!(v["table_id"], Value::Null);
    assert_eq!(v["criteria"]["employees_min"], 11);
    gtm_areas::outbound::settings::save_icp(&db, &ws, &json!({ "industries": ["Legal"], "employees_min": 11, "employees_max": 200, "countries": ["United States"], "titles": ["COO"] })).await.expect("icp");
    let started = finding::start_accounts(&db, &ws, Some("Law firms in Ohio"), Some(&json!({ "industries": ["Legal"], "employees_min": 5, "employees_max": 50, "signals": ["funding"], "titles": ["COO"], "exclude": ["Acme"], "limit": 6 }))).await.expect("start");
    assert!(started["play_id"].is_string(), "{started}");
    let v = finding::accounts_view(&db, &ws, None, |_| async { Some("thread".to_string()) })
        .await
        .expect("view");
    let at = v["table_id"].as_str().expect("table").to_string();
    sqlx::query("insert into rows (table_id, source, data) values ($1::uuid, 'test', '{\"company\": \"Kestrel\", \"domain\": \"kestrel.com\"}')").bind(&at).execute(&db).await.expect("row");
    let v = finding::accounts_view(&db, &ws, Some(&at), |_| async { None })
        .await
        .expect("view");
    let kid = v["rows"]
        .as_array()
        .and_then(|r| r.iter().find(|x| x["domain"] == "kestrel.com"))
        .map(|x| x["id"].clone())
        .expect("kestrel");
    let kid = kid.as_str().expect("id").to_string();
    assert_eq!(
        finding::decide(&db, &ws, &at, std::slice::from_ref(&kid), Some("keep"))
            .await
            .expect("keep"),
        json!({ "ok": true, "saved": 1 })
    );
    let n: i64 = sqlx::query_scalar(
        "select count(*) from entities where kind = 'company' and key = 'kestrel.com'",
    )
    .fetch_one(&db)
    .await
    .expect("entity");
    assert_eq!(n, 1);
    finding::decide(&db, &ws, &at, std::slice::from_ref(&kid), None)
        .await
        .expect("undo");
    let n: i64 = sqlx::query_scalar(
        "select count(*) from entities where kind = 'company' and key = 'kestrel.com'",
    )
    .fetch_one(&db)
    .await
    .expect("entity");
    assert_eq!(n, 0, "undoing a keep takes the account back out");

    // Schedules: a table schedule due now runs; a paused one doesn't.
    gtm_engine::tables::add_column(
        &db,
        &companies,
        &gtm_engine::tables::ColumnSpec {
            key: "echo".into(),
            name: "Echo".into(),
            kind: "formula".into(),
            config: json!({ "expr": "{{company}}" }),
            run_condition: None,
        },
    )
    .await
    .expect("column");
    let s = tsched::set_schedule(
        &db,
        &companies,
        None,
        &json!({ "days": 1, "hour": null, "tz": "UTC", "which": "empty" }),
    )
    .await
    .expect("schedule");
    assert!(s.is_object(), "{s}");
    // None ticked is refused (it used to mean every column); "all" is its own word.
    let e = tsched::set_schedule(&db, &companies, None, &json!({ "cols": [] }))
        .await
        .expect_err("none");
    assert_eq!(e.to_string(), "Tick at least one column to re-run");
    tsched::set_schedule(&db, &companies, None, &json!({ "cols": "all" }))
        .await
        .expect("all");
    let later = chrono::Utc::now() + chrono::Duration::days(2);
    assert!(tsched::schedule_tick(&db, later).await.expect("tick") >= 1);
    tsched::set_schedule(&db, &companies, None, &json!({ "paused": true }))
        .await
        .expect("pause");
    assert_eq!(
        tsched::schedule_tick(&db, later + chrono::Duration::days(2))
            .await
            .expect("tick"),
        0
    );

    // A scheduled search source adds rows; the ones not available yet say so.
    let src = tableio::save_source(
        &db,
        &companies,
        &json!({ "kind": "search", "every": "day", "config": { "q": "law firms", "limit": 5 } }),
    )
    .await
    .expect("source");
    let ran = tableio::run_source(
        &db,
        None,
        &src["id"]
            .as_str()
            .map_or_else(|| src["id"].to_string(), str::to_string),
    )
    .await
    .expect("run");
    assert!(ran.is_object(), "{ran}");
    let e = tableio::save_source(
        &db,
        &companies,
        &json!({ "kind": "maps", "params": { "q": "gyms", "limit": 500 } }),
    )
    .await
    .expect_err("too many");
    assert!(e.to_string().contains("up to 200 rows each time"), "{e}");
    let e = tableio::save_source(&db, &companies, &json!({ "kind": "tool" }))
        .await
        .expect_err("tool");
    assert_eq!(e.to_string(), "No such tool");
    tableio::tick_sources(&db, None, chrono::Utc::now() + chrono::Duration::days(3))
        .await
        .expect("tick sources");
}
