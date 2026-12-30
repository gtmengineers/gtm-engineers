//! A tool from the directory the app has never seen: what it lists is kept once and kept up to date, what an agent read
//! live is kept too, and the agents answer from that. On a real Postgres, with a stand-in for the sign-in service.
use chrono::{Duration, Utc};
use gtm_areas::b::data_page;
use gtm_areas::wh::{Wh, ask, connectors::apps, link};
use gtm_db::testing::TempPg;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};
use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

#[derive(Default)]
struct Crm {
    deals: Vec<Value>,
    asked: Vec<(String, Value)>,
    slow: bool,
}

async fn sql(db: &PgPool, co: &str, q: &str) -> Vec<Value> {
    ask::query(db, co, q)
        .await
        .unwrap_or_else(|e| panic!("{q}: {e}"))["rows"]
        .as_array()
        .cloned()
        .expect("rows")
}
fn deal(i: usize) -> Value {
    json!({ "id": i, "title": format!("Deal {i}"), "status": if i.is_multiple_of(2) { "won" } else { "open" }, "amount": i * 100, "add_time": "2026-12-01T10:00:00Z",
            "update_time": (Utc::now() - Duration::minutes(i as i64)).to_rfc3339(), "api_token": "never-kept" })
}
async fn runs(w: &Wh, co: &str) -> usize {
    for n in 1..60 {
        w.run_sync(co, "app:acmecrm").await.expect("run");
        let s: String = sqlx::query_scalar(
            "select status from wh.sources where company_id::text = $1 and source = 'app:acmecrm'",
        )
        .bind(co)
        .fetch_one(&w.db)
        .await
        .expect("status");
        if s != "loading_history" {
            return n;
        }
    }
    panic!("it never finished");
}

#[tokio::test]
async fn a_tool_nobody_built_for_is_kept() {
    let Some(pg) = TempPg::start().await else {
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let crm = Arc::new(Mutex::new(Crm {
        deals: (1..=250).map(deal).collect(),
        ..Crm::default()
    }));
    let c2 = crm.clone();
    let fake = MockServer::start().await;
    Mock::given(any()).respond_with(move |r: &Request| {
        let ok = |v: Value| ResponseTemplate::new(200).set_body_json(v);
        let read = |slug: &str, props: Value, required: &[&str]| json!({ "slug": slug, "description": "List them", "tags": ["readOnlyHint"], "input_parameters": { "properties": props, "required": required } });
        if r.url.path().ends_with("/api/v3.1/tools") {
            return ok(json!({ "items": [
                read("ACMECRM_LIST_DEALS", json!({ "limit": { "type": "integer" }, "cursor": { "type": "string" } }), &[]),
                read("ACMECRM_LIST_FORMS", json!({}), &[]),
                read("ACMECRM_LIST_RESPONSES", json!({ "form_id": { "type": "string" } }), &["form_id"]),
                read("ACMECRM_LIST_INVOICES", json!({}), &[]),
                read("ACMECRM_LIST_ORDERS", json!({ "limit": { "type": "integer" }, "since_id": { "type": "integer" } }), &[]),
                read("ACMECRM_LIST_CUSTOMERS", json!({ "limit": { "type": "integer" }, "starting_after": { "type": "string" } }), &[]),
                { "slug": "ACMECRM_SEARCH_PEOPLE", "description": "Search the people database. Calls are charged.", "tags": ["readOnlyHint"], "input_parameters": { "properties": { "limit": { "type": "integer" } } } },
                read("ACMECRM_LIST_API_KEYS", json!({}), &[]),
                { "slug": "ACMECRM_LIST_AND_CLOSE_DEALS", "description": "List", "tags": [], "input_parameters": {} },
            ] }));
        }
        if r.method.as_str() == "GET" {
            let paid = r.url.path().ends_with("SEARCH_PEOPLE");
            let mut d = json!({ "slug": "x", "description": if paid { "Calls are charged." } else { "Visits to a site" }, "tags": ["readOnlyHint"] });
            // Its words don't say it costs: only the price does, and only when it is asked for.
            if r.url.path().ends_with("TOP_COMPANIES") && r.url.query().is_some_and(|q| q.contains("include_pricing=true")) {
                d["instant"] = json!({ "price": { "description": "$0.02 per call" } });
            }
            return ok(d);
        }
        let slug = r.url.path().rsplit('/').next().unwrap_or("").to_owned();
        let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
        let a = b["arguments"].clone();
        let mut c = c2.lock().expect("crm");
        c.asked.push((slug.clone(), a.clone()));
        if c.slow {
            return ok(json!({ "successful": false, "error": "Rate limit reached", "data": {} }));
        }
        let data = match slug.as_str() {
            "ACMECRM_LIST_DEALS" => {
                let from: usize = a["cursor"].as_str().and_then(|x| x.parse().ok()).unwrap_or(0);
                let page: Vec<Value> = c.deals.iter().skip(from).take(100).cloned().collect();
                let next = (from + 100 < c.deals.len()).then(|| (from + 100).to_string());
                json!({ "response_data": { "data": page, "additional_data": { "next_cursor": next } } })
            }
            "ACMECRM_LIST_FORMS" => json!({ "items": [{ "id": "f1", "title": "Book a demo" }, { "id": "f2", "title": "Newsletter" }] }),
            "ACMECRM_LIST_RESPONSES" => json!({ "items": [{ "response_id": format!("{}-1", a["form_id"].as_str().unwrap_or("")), "submitted_at": "2026-12-20T09:00:00Z", "answers": [{ "text": "Hi" }] }] }),
            "ACMECRM_LIST_INVOICES" => return ok(json!({ "successful": false, "error": "Your plan doesn't include invoices", "data": {} })),
            "ACMECRM_SITE_VISITS" => json!({ "visits": 900 }),
            // Everything after an id, 100 at a time.
            "ACMECRM_LIST_ORDERS" => {
                let from = a["since_id"].as_i64().unwrap_or(0);
                json!({ "orders": (from + 1..=230).take(100).map(|i| json!({ "id": i })).collect::<Vec<_>>() })
            }
            // At most 50 a page, and only "there is more" to go by.
            "ACMECRM_LIST_CUSTOMERS" if a["limit"].as_i64() > Some(50) => return ok(json!({ "successful": false, "error": "limit must be 50 or less", "data": {} })),
            "ACMECRM_LIST_CUSTOMERS" => {
                let from: i64 = a["starting_after"].as_str().and_then(|x| x.trim_start_matches("cus_").parse().ok()).unwrap_or(0);
                json!({ "data": (from + 1..=120).take(50).map(|i| json!({ "id": format!("cus_{i}") })).collect::<Vec<_>>(), "has_more": from + 50 < 120 })
            }
            x => panic!("{x} was never to be asked"),
        };
        ok(json!({ "successful": true, "data": data, "error": null }))
    }).mount(&fake).await;
    let mut w = Wh::from_env(db.clone());
    w.composio_base = fake.uri();
    let mut ws = vec![];
    for name in ["Fernway", "Other"] {
        let co: String =
            sqlx::query_scalar("insert into workspaces (name) values ($1) returning id::text")
                .bind(name)
                .fetch_one(&db)
                .await
                .expect("ws");
        gtm_connections::keys::secrets::put(&db, &co, "key:composio", Some("ak_stand_in_123"))
            .await
            .expect("key");
        ws.push(co);
    }
    let (co, other) = (&ws[0], &ws[1]);
    sqlx::query("insert into added_tools (company_id, name, transport, args, status) values ($1::uuid, 'Acme CRM', 'app', '[\"acmecrm\", \"ca_1\"]', 'ok')")
        .bind(co).execute(&db).await.expect("tool");
    link::sync_warehouse(&db, co).await.expect("link");

    // ---- the first load: every page, each record once, what it refuses never stops the rest ----
    runs(&w, co).await;
    let n = sql(
        &db,
        co,
        "select record_type, count(*)::int as n from wh_mart.fct_tool_record group by 1 order by 1",
    )
    .await;
    assert_eq!(
        json!(n),
        json!([{ "record_type": "customers", "n": 120 }, { "record_type": "deals", "n": 250 }, { "record_type": "forms", "n": 2 }, { "record_type": "orders", "n": 230 }, { "record_type": "responses", "n": 2 }])
    );
    let won = sql(&db, co, "select tool_name, sum((fields->>'amount')::numeric)::int as won, bool_or(is_partial) as cut from wh_mart.fct_tool_record where record_type = 'deals' and fields->>'status' = 'won' group by 1").await;
    assert_eq!(
        json!(won),
        json!([{ "tool_name": "Acme CRM", "won": 1_575_000, "cut": false }])
    );
    let form = sql(&db, co, "select f.record_name from wh_mart.fct_tool_record r join wh_mart.fct_tool_record f on f.record_type = 'forms' and f.record_id = r.fields->>'in_forms' where r.record_id = 'f1-1'").await;
    assert_eq!(
        json!(form),
        json!([{ "record_name": "Book a demo" }]),
        "an answer knows its form"
    );
    assert!(
        sql(
            &db,
            co,
            "select 1 from wh_mart.fct_tool_record where fields::text like '%never-kept%'"
        )
        .await
        .is_empty(),
        "no key is kept"
    );
    assert!(
        sql(&db, other, "select 1 from wh_mart.fct_tool_record")
            .await
            .is_empty(),
        "another company sees nothing of it"
    );

    // ---- the next day: newest first, so it stops at the first page with nothing new ----
    let first = crm.lock().expect("crm").asked.len();
    {
        let mut c = crm.lock().expect("crm");
        c.asked.clear();
        c.deals[0]["status"] = json!("won");
    }
    runs(&w, co).await;
    let asked = crm.lock().expect("crm").asked.len();
    assert!(
        asked < first && asked <= 14,
        "{asked} calls, {first} the first time"
    );
    let one = sql(&db, co, "select fields->>'status' as s, count(*) over ()::int as n from wh_mart.fct_tool_record where record_type = 'deals' and record_id = '1'").await;
    assert_eq!(
        json!(one),
        json!([{ "s": "won", "n": 1 }]),
        "changed, not added again"
    );

    // ---- once a week everything is read again: a deal deleted there goes here ----
    crm.lock().expect("crm").deals.retain(|d| d["id"] != 200);
    sqlx::query("update wh.sources set cursor = cursor || jsonb_build_object('whole_at', now() - interval '8 days') where company_id::text = $1").bind(co).execute(&db).await.expect("a week later");
    runs(&w, co).await;
    assert_eq!(
        json!(
            sql(
                &db,
                co,
                "select count(*)::int as n from wh_mart.fct_tool_record where record_type = 'deals'"
            )
            .await
        ),
        json!([{ "n": 249 }])
    );

    // ---- what an agent read live is kept, and read again with the rest ----
    let args = json!({ "site": "fernway.example" });
    apps::keep_read(
        &db,
        co,
        "acmecrm",
        "ACMECRM_SITE_VISITS",
        &args,
        &json!({ "visits": 700 }),
    )
    .await
    .expect("keep");
    let q = "select fields->>'visits' as v, fields->'asked'->>'site' as site from wh_mart.fct_tool_record where record_type = 'site_visits'";
    assert_eq!(
        json!(sql(&db, co, q).await),
        json!([{ "v": "700", "site": "fernway.example" }])
    );
    runs(&w, co).await;
    assert_eq!(
        json!(sql(&db, co, q).await),
        json!([{ "v": "900", "site": "fernway.example" }]),
        "updated in place"
    );
    // One that costs money each time is kept with its time, and never bought again by itself.
    apps::keep_read(
        &db,
        co,
        "acmecrm",
        "ACMECRM_SEARCH_PEOPLE",
        &json!({ "q": "cfo" }),
        &json!({ "people": [{ "id": "p1", "name": "Ann" }] }),
    )
    .await
    .expect("keep");
    runs(&w, co).await;
    assert!(
        crm.lock()
            .expect("crm")
            .asked
            .iter()
            .all(|a| a.0 != "ACMECRM_SEARCH_PEOPLE")
    );
    assert_eq!(json!(sql(&db, co, "select record_name from wh_mart.fct_tool_record where record_type = 'peoples' or record_type = 'people'").await), json!([{ "record_name": "Ann" }]));
    // The same when only its published price says so (asking for it would panic above: "was never to be asked").
    apps::keep_read(
        &db,
        co,
        "acmecrm",
        "ACMECRM_TOP_COMPANIES",
        &json!({ "in": "US" }),
        &json!({ "companies": [{ "id": "c1", "name": "Acme" }] }),
    )
    .await
    .expect("keep");
    runs(&w, co).await;
    let again: Option<bool> = sqlx::query_scalar("select again from wh.saved_reads where company_id::text = $1 and action = 'ACMECRM_TOP_COMPANIES'").bind(co).fetch_one(&db).await.expect("again");
    assert_eq!(
        again,
        Some(false),
        "a priced lookup is never made again by itself"
    );
    // The agents are told which kinds there are and what each holds.
    let t = ask::tables(&db, co).await.expect("tables");
    let deals = t["tool_records"]
        .as_array()
        .expect("kinds")
        .iter()
        .find(|k| k["record_type"] == "deals")
        .cloned()
        .expect("deals");
    assert!(
        deals["tool_name"] == "Acme CRM"
            && deals["n"] == 249
            && deals["fields"]
                .as_str()
                .is_some_and(|f| f.contains("amount") && f.contains("status")),
        "{deals}"
    );

    // ---- the Data page: the tool by its name, and the calls it uses ----
    let v = data_page::view(&db, co, &gtm_areas::b::ViewQuery::default())
        .await
        .expect("page");
    assert_eq!(
        (
            &v["rows"][0]["name"],
            &v["rows"][0]["every"],
            &v["rows"][0]["state"]
        ),
        (&json!("Acme CRM"), &json!(1440), &json!("ok"))
    );
    let calls = &v["summary"]["calls"];
    assert!(
        calls["sent"].as_i64() > Some(10)
            && calls["month"].as_i64() > Some(100)
            && calls["free"] == 10_000,
        "{calls}"
    );

    // ---- a question about it starts an update behind the answer; one about something else doesn't ----
    use gtm_areas::wh::fresh;
    assert_eq!(
        fresh::app_sources(
            &db,
            co,
            "select 1 from wh_mart.fct_tool_record where tool_name = 'Acme CRM'"
        )
        .await,
        ["app:acmecrm"]
    );
    assert!(
        fresh::app_sources(&db, co, "select 1 from wh_mart.fct_ad_daily")
            .await
            .is_empty()
    );
    sqlx::query("update wh.sources set last_sync_at = now() - interval '3 hours', next_run_at = now() + interval '1 day' where company_id::text = $1").bind(co).execute(&db).await.expect("old");
    sqlx::query("update wh.sync_runs set started_at = started_at - interval '3 hours' where company_id::text = $1").bind(co).execute(&db).await.expect("old");
    let (said, behind) = fresh::answer_first(&w, co, "America/New_York", &["app:acmecrm"]).await;
    assert!(
        behind == ["app:acmecrm"] && said[0]["tool"] == "Acme CRM" && said[0]["updating"] == true,
        "{said:?}"
    );

    // ---- "slow down" waits, and isn't a failure ----
    crm.lock().expect("crm").slow = true;
    w.run_sync(co, "app:acmecrm").await.expect("run");
    let (s, next): (String, f64) = sqlx::query_as("select status, extract(epoch from next_run_at - now())::float8 from wh.sources where company_id::text = $1").bind(co).fetch_one(&db).await.expect("source");
    assert!(s == "ok" && next > 500., "{s} {next}");
    crm.lock().expect("crm").slow = false;

    // ---- another account signed in: nothing of the last one stays ----
    crm.lock().expect("crm").deals = vec![deal(9001)];
    sqlx::query(
        "update added_tools set args = '[\"acmecrm\", \"ca_2\"]' where company_id::text = $1",
    )
    .bind(co)
    .execute(&db)
    .await
    .expect("again");
    sqlx::query("delete from wh.saved_reads")
        .execute(&db)
        .await
        .expect("reads");
    runs(&w, co).await;
    assert_eq!(
        json!(
            sql(
                &db,
                co,
                "select record_id from wh_mart.fct_tool_record where record_type = 'deals'"
            )
            .await
        ),
        json!([{ "record_id": "9001" }])
    );

    // ---- nothing to copy by itself: said so on the Data page, never shown as updated and empty ----
    sqlx::query("insert into wh.sources (company_id, source, status, cursor, last_sync_at) values ($1::uuid, 'app:ahrefs', 'ok', '{\"lists\": []}', now())").bind(co).execute(&db).await.expect("ahrefs");
    let v = data_page::view(&db, co, &gtm_areas::b::ViewQuery::default())
        .await
        .expect("page");
    assert_eq!(
        (&v["summary"]["asked"], v["rows"].as_array().map(Vec::len)),
        (&json!(["Ahrefs"]), Some(1))
    );
    sqlx::query("delete from wh.sources where source = 'app:ahrefs'")
        .execute(&db)
        .await
        .expect("gone");

    // ---- removed: no more updates ----
    sqlx::query("delete from added_tools")
        .execute(&db)
        .await
        .expect("remove");
    link::sync_warehouse(&db, co).await.expect("link");
    let on: bool = sqlx::query_scalar("select enabled from wh.sources where company_id::text = $1")
        .bind(co)
        .fetch_one(&db)
        .await
        .expect("on");
    assert!(!on);
}
