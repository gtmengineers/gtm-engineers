//! Expectations hand-written from the Node sources: this sandbox cannot run tsx or Postgres.
//! Database tests intentionally fail, rather than skip, if PG_BIN cannot start real Postgres.
use gtm_areas::{
    outbound::{
        ownkeys,
        sender::{self, Out},
        tableio,
    },
    toolkit::{self as tk, to_table as tt},
};
use gtm_engine::{executor::Engine, tables};
use gtm_providers::{HttpPolicy, Mode, Providers};
use serde_json::{Value, json};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, header, method, path, query_param},
};

fn keys(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}
#[test]
fn hand_written_node_feeds_and_actor_inputs() {
    // Exact keys take priority over substring matches, and the regexes are case-sensitive.
    assert_eq!(
        tt::feeds_for(
            "companies-enrich",
            &keys(&["other_domain", "website", "domain"])
        )
        .expect("test value"),
        json!({"domain":"domain","website":"domain"})
            .as_object()
            .expect("test value")
            .clone()
    );
    assert_eq!(
        tt::feeds_for(
            "people-enrich",
            &keys(&["profile_url", "other_linkedin", "linkedin"])
        )
        .expect("test value"),
        json!({"linkedin_url":"linkedin"})
            .as_object()
            .expect("test value")
            .clone()
    );
    assert!(
        tt::feeds_for("companies-enrich", &keys(&["Domain", "Website"]))
            .expect("test value")
            .is_empty()
    );
    assert_eq!(
        tt::feeds_for(
            "people-search",
            &keys(&["company_website", "domain", "company_name"])
        )
        .expect("test value"),
        json!({"company_domain":"domain"})
            .as_object()
            .expect("test value")
            .clone()
    );
    assert_eq!(
        tt::feeds_for("missing", &[])
            .expect_err("expected error")
            .message,
        "No such tool"
    );
    assert_eq!(
        ownkeys::actor_input(
            "count: 007\nactive: true\nnegative: -2\nfloat: 1.5\nlist: a,b\nwords: a, b\nurl: https://example.test/a:b\nempty:\n:ignored\n   : accepted\ncount: 12\nno colon"
        ),
        json!({"count":12,"active":true,"negative":"-2","float":"1.5","list":["a","b"],"words":"a, b","url":"https://example.test/a:b","empty":"","":"accepted"})
    );
    assert_eq!(
        tableio::rows_from(
            &json!({"rows":[null, [], {"x":null,"nested":{"a":1},"list":[2],"_source":{"hidden":true}}]})
        ),
        vec![json!({"x":null,"nested":"{\"a\":1}","list":"[2]"})]
    );
}

#[test]
fn engine_catalog_uses_the_same_requests_and_rows() {
    // Protect the engine's independent cell-worker boundary against drift from the toolkit catalog.
    let inputs = [
        json!({}),
        json!({"domain":" Example.test ","linkedin_url":"https://www.linkedin.com/in/example","email":"a@example.test","country":"USA","limit":101}),
        json!({"q":"freight","target":"example.test","company_domain":"example.test","name":"Jane","full_name":"Jane Doe","post_urn":"https://www.linkedin.com/feed/update/urn:li:activity:1234567890123456"}),
    ];
    for t in tk::TOOLS.iter() {
        let engine_tool = gtm_engine::toolkit::get(&t.id).expect("same catalog");
        for input in &inputs {
            let a = tk::request(t, input)
                .map(|v| json!({"body":v.body,"query":v.query}))
                .map_err(|e| e.message);
            let b = gtm_engine::toolkit::request(engine_tool, input)
                .map(|v| json!({"body":v.body,"query":v.query}))
                .map_err(|e| e.to_string());
            assert_eq!(a, b, "{}", t.id);
        }
        let payload = json!({"items":[{"name":"A","details":{"x":1},"tags":["x","y"],"_secret":"omit"},{"name":"B"}]});
        assert_eq!(
            tk::rows_of(t, &payload),
            gtm_engine::toolkit::rows_of(engine_tool, &payload)
        );
        assert!(gtm_engine::registry::get_operation(&format!("tool.{}", t.id)).is_ok());
    }
}

async fn setup() -> (gtm_db::testing::TempPg, sqlx::PgPool, String) {
    let pg = gtm_db::testing::TempPg::start()
        .await
        .expect("PG_BIN must start real Postgres");
    let db = gtm_db::connect(&pg.url, 12).await.expect("test value");
    let ws = tables::create_workspace(&db, "Tools tables")
        .await
        .expect("test value")
        .to_string();
    (pg, db, ws)
}
async fn source(db: &sqlx::PgPool, table: &str, kind: &str, params: Value) -> Value {
    tableio::save_source(
        db,
        table,
        &json!({"kind":kind,"params":params,"every":"daily"}),
    )
    .await
    .expect("test value")
}
#[tokio::test]
async fn database_tool_tables_columns_and_spawning() {
    let (_pg, db, ws) = setup().await;
    let input = json!({"company_domain":"example.test","limit":3});
    let r = tt::tool_to_table(
        &db,
        None,
        &ws,
        "people-search",
        &input,
        tt::TableOptions {
            every: Some("weekly"),
            who: Some("u1"),
            ..Default::default()
        },
    )
    .await
    .expect("test value");
    let table = r["tableId"].as_str().expect("test value");
    assert_eq!(r["kind"], "person");
    assert_eq!(r["every"], "weekly");
    assert_eq!(r["note"], "3 new (0 already here)");
    let t = tables::get_table(&db, table).await.expect("test value");
    assert_eq!(t["brief"]["things"], "person");
    assert_eq!(t["brief"]["dedupe_key"], "linkedin");
    let cols = tables::get_columns(&db, table).await.expect("test value");
    let yours = cols.iter().find(|c| c.key == "yours").expect("test value");
    assert_eq!(yours.name, "Already in People");
    assert_eq!(yours.config["auto_run"], true);
    let src = &tableio::list_sources(&db, table).await.expect("test value")[0];
    assert!(src["last_at"].is_string() && src["next_at"].is_string());
    assert_eq!(
        tableio::run_source(&db, None, src["id"].as_str().expect("test value"))
            .await
            .expect("test value")["note"],
        "0 new (3 already here)"
    );
    let kept: Value =
        sqlx::query_scalar("select to_jsonb(r) from wh.tool_runs r where table_id::text=$1")
            .bind(table)
            .fetch_one(&db)
            .await
            .expect("test value");
    assert_eq!(kept["sample"], true);
    assert_eq!(kept["by_who"], "u1");
    assert_eq!(kept["row_count"], 3);
    assert!(
        tableio::save_source(
            &db,
            table,
            &json!({"kind":"tool","params":{"tool":"companies-enrich"}})
        )
        .await
        .expect_err("expected error")
        .to_string()
        .contains("Fill in one of:")
    );
    assert_eq!(
        tt::tables_for(&db, &ws, "people-enrich")
            .await
            .expect("test value")[0]["id"],
        table
    );
    let empty = tables::create_table(&db, &ws, "Empty", "person")
        .await
        .expect("test value")
        .to_string();
    tables::add_rows(&db, &empty, &[json!({"title":"No link or name"})], "test")
        .await
        .expect("test value");
    assert!(
        !tt::tables_for(&db, &ws, "people-enrich")
            .await
            .expect("test value")
            .iter()
            .any(|t| t["id"] == empty)
    );
    // Generic tool columns queue the existing rows; catalog-column reuse is checked below.
    let mapped = tt::tool_to_column(&db, &ws, "people-enrich", table)
        .await
        .expect("test value");
    assert_eq!(mapped["ran"], 3);
    let generic = tt::tool_to_column(&db, &ws, "linkedin-user-posts", table)
        .await
        .expect("test value");
    assert_eq!(generic["ran"], 3);
    let again = tt::tool_to_column(&db, &ws, "linkedin-user-posts", table)
        .await
        .expect("test value");
    assert_ne!(generic["key"], again["key"]);
    let other = tables::create_workspace(&db, "Other")
        .await
        .expect("test value")
        .to_string();
    assert_eq!(
        tt::tool_to_column(&db, &other, "linkedin-user-posts", table)
            .await
            .expect_err("expected error")
            .message,
        "That table is gone"
    );
    let col = tables::get_columns(&db, table)
        .await
        .expect("test value")
        .into_iter()
        .find(|c| c.key == generic["key"].as_str().expect("test value"))
        .expect("test value");
    let row: String = sqlx::query_scalar(
        "select id::text from rows where table_id::text=$1 order by position limit 1",
    )
    .bind(table)
    .fetch_one(&db)
    .await
    .expect("test value");
    let ctx = gtm_engine::data::CallOptions::new(ws.parse().expect("test value"));
    let result = Engine::mock(db.clone())
        .execute(
            &col,
            &tables::row_values(&db, &row).await.expect("test value"),
            &ctx,
        )
        .await
        .expect("test value");
    assert_eq!(result.status, "done");
    assert!(result.display.contains("posts"));
    let reused = tt::tool_to_column(&db, &ws, "companies-enrich", table)
        .await
        .expect("test value");
    assert_eq!(reused["ran"], 3);
    let reused_col = tables::get_columns(&db, table)
        .await
        .expect("test value")
        .into_iter()
        .find(|c| c.key == reused["key"].as_str().expect("test value"))
        .expect("test value");
    assert_ne!(reused_col.config["op"], "tool.companies-enrich");
    let child = tt::prepare_table(&db, &ws, "Engagers", "engager", &json!({}))
        .await
        .expect("test value");
    let items = vec![
        json!({"full_name":"Jane","linkedin":"https://www.linkedin.com/in/jane/","how":"Liked"}),
        json!({"full_name":"Jane","linkedin":"https://www.linkedin.com/in/jane/","how":"Commented","said":"First"}),
    ];
    assert_eq!(
        tt::spawn_things(&db, table, &row, &child, "engager", &items)
            .await
            .expect("test value"),
        json!({"added":1,"bumped":0})
    );
    let more = vec![
        json!({"full_name":"Jane","linkedin":"linkedin.com/in/jane","said":"Later","how":"Commented"}),
    ];
    let (a, b) = tokio::join!(
        tt::spawn_things(&db, table, &row, &child, "engager", &more),
        tt::spawn_things(&db, table, &row, &child, "engager", &more)
    );
    assert_eq!(a.expect("test value")["bumped"], 1);
    assert_eq!(b.expect("test value")["bumped"], 1);
    let child_row: String = sqlx::query_scalar("select id::text from rows where table_id::text=$1")
        .bind(&child)
        .fetch_one(&db)
        .await
        .expect("test value");
    let v = tables::row_values(&db, &child_row)
        .await
        .expect("test value");
    assert_eq!(v["engagements"], 4);
    assert_eq!(v["said"], "First");
    assert_eq!(v["_source"]["parent_row"], row);
    // Person results carry the parent company/domain without changing the provenance payload.
    let people = tt::prepare_table(&db, &ws, "Contacts", "person", &json!({}))
        .await
        .expect("test value");
    tt::spawn_things(
        &db,
        table,
        &row,
        &people,
        "person",
        &[json!({"full_name":"New","linkedin":"linkedin.com/in/new"})],
    )
    .await
    .expect("test value");
    let data: Value = sqlx::query_scalar("select data from rows where table_id::text=$1")
        .bind(&people)
        .fetch_one(&db)
        .await
        .expect("test value");
    assert!(data.get("domain").is_none());
    assert_eq!(data["parent_table"], table);
}

#[tokio::test]
async fn database_own_key_sources_on_loopback() {
    let (_pg, db, ws) = setup().await;
    let mock = MockServer::start().await;
    sender::set_out(&ws, Out::fake(&mock.uri()));
    // Sealed, synthetic credentials only; validation requests are mocked too.
    for (app, endpoint, reply) in [
        ("heyreach", "/auth/CheckApiKey", json!({})),
        ("luma", "/users/get-self", json!({"name":"Fixture"})),
        ("apify", "/users/me", json!({"data":{"username":"fixture"}})),
    ] {
        Mock::given(method("GET"))
            .and(path(format!("/{app}{endpoint}")))
            .respond_with(ResponseTemplate::new(200).set_body_json(reply))
            .mount(&mock)
            .await;
        ownkeys::save_own(&db, &ws, app, "fake-fixture-token", "Main", None)
            .await
            .expect("test value");
    }
    Mock::given(method("POST")).and(path("/heyreach/list/GetLeadsFromList")).and(header("X-API-KEY","fake-fixture-token")).and(body_json(json!({"listId":42,"offset":0,"limit":2}))).respond_with(ResponseTemplate::new(200).set_body_json(json!({"items":[{"firstName":"Jane","lastName":"Doe","profileUrl":"https://linkedin.com/in/jane/","emailAddress":"jane@example.test"},{"fullName":"Jane","linkedInUrl":"linkedin.com/in/jane"}]}))).expect(2).mount(&mock).await;
    let table = tables::create_table(&db, &ws, "List", "person")
        .await
        .expect("test value")
        .to_string();
    let src = source(&db, &table, "heyreach", json!({"list":"42","limit":2})).await;
    for expected in ["1 new (1 already here)", "0 new (2 already here)"] {
        assert_eq!(
            tableio::run_source(&db, None, src["id"].as_str().expect("test value"))
                .await
                .expect("test value")["note"],
            expected
        );
    }
    Mock::given(method("GET")).and(path("/luma/events/guests/list")).and(header("x-luma-api-key","fake-fixture-token")).and(query_param("event_id","my-event")).and(query_param("pagination_limit","100")).respond_with(ResponseTemplate::new(200).set_body_json(json!({"entries":[{"guest":{"user_name":"A","user_email":"a@example.test"}}],"has_more":true,"next_cursor":"next"}))).up_to_n_times(1).mount(&mock).await;
    Mock::given(method("GET")).and(path("/luma/events/guests/list")).and(query_param("pagination_cursor","next")).respond_with(ResponseTemplate::new(200).set_body_json(json!({"entries":[{"name":"B","email":"b@example.test","approval_status":"approved","created_at":"2026-01-02"},{"name":"C","email":"c@example.test"}],"has_more":false}))).mount(&mock).await;
    let luma = tables::create_table(&db, &ws, "Guests", "person")
        .await
        .expect("test value")
        .to_string();
    let src = source(
        &db,
        &luma,
        "luma",
        json!({"event":"https://lu.ma/my-event","limit":2}),
    )
    .await;
    assert_eq!(
        tableio::run_source(&db, None, src["id"].as_str().expect("test value"))
            .await
            .expect("test value")["note"],
        "2 new (0 already here)"
    );
    let rows: Vec<Value> =
        sqlx::query_scalar("select data from rows where table_id::text=$1 order by position")
            .bind(&luma)
            .fetch_all(&db)
            .await
            .expect("test value");
    assert_eq!(
        rows[1],
        json!({"full_name":"B","email":"b@example.test","status":"approved","registered":"2026-01-02"})
    );
    Mock::given(method("POST")).and(path("/apify/acts/owner~actor/run-sync-get-dataset-items")).and(header("Authorization","Bearer fake-fixture-token")).and(query_param("limit","2")).and(body_json(json!({"count":2,"active":true,"tags":["a","b"]}))).respond_with(ResponseTemplate::new(200).set_body_json(json!([{"id":"1","name":"One","nested":{"x":1},"tags":[1],"optional":null},{"id":"1","name":"Duplicate"},{"id":"2"}]))).mount(&mock).await;
    let apify = tables::create_table(&db, &ws, "Scraper", "record")
        .await
        .expect("test value")
        .to_string();
    let src = source(&db,&apify,"apify",json!({"actor":"https://console.apify.com/store/owner/actor","input":"count: 2\nactive: true\ntags: a,b","limit":2})).await;
    assert_eq!(
        tableio::run_source(&db, None, src["id"].as_str().expect("test value"))
            .await
            .expect("test value")["note"],
        "1 new (1 already here)"
    );
    let raw: Value = sqlx::query_scalar("select data from rows where table_id::text=$1")
        .bind(&apify)
        .fetch_one(&db)
        .await
        .expect("test value");
    assert_eq!(raw, json!({"id":"1","name":"One","optional":null}));
    // Missing connections and upstream refusals become persisted source notes, with the schedule retained.
    let other = tables::create_workspace(&db, "No keys")
        .await
        .expect("test value")
        .to_string();
    let blank = tables::create_table(&db, &other, "Unconnected", "person")
        .await
        .expect("test value")
        .to_string();
    let src = source(&db, &blank, "luma", json!({"event":"event"})).await;
    assert_eq!(
        tableio::run_source(&db, None, src["id"].as_str().expect("test value"))
            .await
            .expect("test value")["note"],
        "Failed: Connect Luma first: Outbound › Settings › Connections"
    );
    Mock::given(method("POST"))
        .and(path("/heyreach/list/GetLeadsFromList"))
        .and(body_json(json!({"listId":43,"offset":0,"limit":25})))
        .respond_with(ResponseTemplate::new(403))
        .mount(&mock)
        .await;
    let src = source(&db, &table, "heyreach", json!({"list":"43"})).await;
    assert_eq!(
        tableio::run_source(&db, None, src["id"].as_str().expect("test value"))
            .await
            .expect("test value")["note"],
        "Failed: HeyReach refused the key: check it in your HeyReach settings"
    );
}

#[tokio::test]
async fn tool_operation_fake_live_errors_and_raw_rows() {
    let mock = MockServer::start().await;
    let provider = Providers::new(
        Mode::Live,
        mock.uri(),
        Some("fixture-token".into()),
        HttpPolicy {
            max_attempts: 1,
            ..Default::default()
        },
    )
    .expect("test value");
    Mock::given(method("POST"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"items":[{"domain":"example.test","name":"Example"}]})),
        )
        .mount(&mock)
        .await;
    let tool = gtm_engine::toolkit::get("companies-enrich").expect("test value");
    let r = gtm_engine::toolkit::run(
        Some(&provider),
        tool,
        &json!({"domain":"example.test","__list":true}),
        "workspace",
        "fixture",
    )
    .await
    .expect("test value");
    assert_eq!(r.kind, "hit");
    assert_eq!(
        r.data,
        Some(json!([{"domain":"example.test","name":"Example"}]))
    );
    mock.reset().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(503).set_body_json(json!({"error":"busy"})))
        .mount(&mock)
        .await;
    let r = gtm_engine::toolkit::run(
        Some(&provider),
        tool,
        &json!({"domain":"example.test","__list":true}),
        "workspace",
        "error",
    )
    .await
    .expect("test value");
    assert_eq!(r.kind, "error");
    assert_eq!(r.message.as_deref(), Some("The source didn't answer"));
    assert_eq!(r.retryable, Some(true));
}

#[tokio::test]
async fn tool_operation_in_memory() {
    let tool = gtm_engine::toolkit::get("companies-enrich").expect("test value");
    let response = |body: Value| gtm_providers::Response {
        status: 200,
        body,
        cost_usd: 0.,
        call_id: None,
        treg_error: false,
        pending: false,
        served_by: None,
        metered: false,
    };
    let provider = Providers::new(
        Mode::Mock,
        "http://127.0.0.1:1",
        Some("synthetic-fixture".into()),
        HttpPolicy::default(),
    )
    .expect("test value")
    .with_mock(
        &tool.endpoint,
        response(
            json!({"output":{"companies":[{"name":"Example","domain":"example.test"}]},"_treg":{}}),
        ),
    );
    let r = gtm_engine::toolkit::run(
        Some(&provider),
        tool,
        &json!({"domain":"example.test","__list":true}),
        "workspace",
        "rows",
    )
    .await
    .expect("test value");
    assert_eq!(r.kind, "hit");
    assert_eq!(
        r.data,
        Some(json!([{"name":"Example","domain":"example.test"}]))
    );
    let provider = provider.with_mock(&tool.endpoint, response(Value::Null));
    let r = gtm_engine::toolkit::run(
        Some(&provider),
        tool,
        &json!({"domain":"example.test","__list":true}),
        "workspace",
        "empty",
    )
    .await
    .expect("test value");
    assert_eq!(r.kind, "miss");
    let mut pending = response(json!({}));
    pending.pending = true;
    let provider = provider.with_mock(&tool.endpoint, pending);
    let r = gtm_engine::toolkit::run(
        Some(&provider),
        tool,
        &json!({"domain":"example.test"}),
        "workspace",
        "pending",
    )
    .await
    .expect("test value");
    assert_eq!(r.kind, "error");
    assert_eq!(r.message.as_deref(), Some("The source didn't answer"));
    assert_eq!(r.retryable, Some(true));
    let r = gtm_engine::toolkit::run(Some(&provider), tool, &json!({}), "workspace", "invalid")
        .await
        .expect("test value");
    assert_eq!(r.kind, "error");
    assert!(
        r.message
            .as_deref()
            .expect("test value")
            .starts_with("Fill in one of:")
    );
    let tool = gtm_engine::toolkit::get("linkedin-user-posts").expect("test value");
    let r = gtm_engine::toolkit::run(
        None,
        tool,
        &json!({"linkedin_url":"https://linkedin.com/in/jane","limit":2}),
        "workspace",
        "sample",
    )
    .await
    .expect("test value");
    assert_eq!(r.kind, "hit");
    assert_eq!(r.cost_usd, 0.);
    assert_eq!(
        r.data.as_ref().expect("test value")["data"]["posts"]
            .as_array()
            .expect("test value")
            .len(),
        2
    );
}
