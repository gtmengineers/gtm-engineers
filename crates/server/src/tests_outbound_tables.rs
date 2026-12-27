//! Outbound's tables, columns, finding and enriching (api/outbound_tables.rs) over HTTP on a real database: statuses,
//! keys and Node's messages. Paid look-ups never leave the machine: there is no data token in tests, so a live call
//! answers "not connected"; the mock flows themselves are tested in areas/tests/obtables_*.rs.
use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{Value, json};
use tower::ServiceExt;

fn keys(v: &Value) -> Vec<String> {
    v.as_object()
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default()
}

#[tokio::test]
async fn outbound_tables_routes() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let ws: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("workspace");
    let app = crate::api::routes(crate::api::Api::from_env(db.clone()), true);
    let send = |req: Request<Body>| {
        let app = app.clone();
        async move {
            let res = app.oneshot(req).await.expect("response");
            let status = res.status();
            let headers = res.headers().clone();
            let bytes = axum::body::to_bytes(res.into_body(), 1 << 24)
                .await
                .expect("body");
            (status, headers, bytes.to_vec())
        }
    };
    let call = |method: &str, uri: &str, body: Value| {
        let req = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .body(if body.is_null() {
                Body::empty()
            } else {
                Body::from(body.to_string())
            })
            .expect("request");
        async move {
            let (s, _, b) = send(req).await;
            (s, serde_json::from_slice::<Value>(&b).unwrap_or_default())
        }
    };
    let err = |m: &str| json!({ "error": m });
    let bad = |m: &str| (StatusCode::BAD_REQUEST, json!({ "error": m }));

    // ---- Tables: a draft (reused while empty), a new one, the list. ----
    let (s, d) = call("POST", "/api/outbound/tables", json!({ "draft": true })).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!(keys(&d), ["table_id", "thread_id", "starters", "icp_ask"]);
    assert_eq!(d["starters"].as_array().map(Vec::len), Some(4));
    assert_eq!(
        d["icp_ask"],
        "Find companies with 11 to 200 people in the US, and get me their decision maker to email."
    );
    let again = call("POST", "/api/outbound/tables", json!({ "draft": true }))
        .await
        .1;
    assert_eq!(
        (&again["table_id"], &again["thread_id"]),
        (&d["table_id"], &d["thread_id"]),
        "an empty draft is reused"
    );
    let (s, v) = call("POST", "/api/outbound/tables", json!({})).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(keys(&v), ["table_id"]);
    let t = v["table_id"].as_str().expect("id").to_string();
    let (s, list) = call("GET", "/api/outbound/tables", Value::Null).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(keys(&list), ["own", "trash", "runs", "workbooks"]);
    assert_eq!(list["own"], json!([]), "empty drafts aren't listed");

    // ---- Rows in: by hand, from a file; the table view. ----
    let ops = "/api/outbound/tableops";
    assert_eq!(
        call(
            "POST",
            ops,
            json!({ "table_id": t, "action": "add_rows", "n": 2 })
        )
        .await,
        (StatusCode::OK, json!({ "added": 2 }))
    );
    let rows = json!([{ "company": "Acme", "domain": "acme.com" }, { "company": "Globex", "domain": "globex.com" }, { "company": "Acme again", "domain": "acme.com" }, 5]);
    assert_eq!(
        call(
            "POST",
            ops,
            json!({ "table_id": t, "action": "add_rows", "rows": rows })
        )
        .await,
        (StatusCode::OK, json!({ "added": 3 }))
    );
    let (s, view) = call("GET", &format!("/api/outbound/tables/{t}"), Value::Null).await;
    assert_eq!(s, StatusCode::OK, "{view}");
    assert!(
        view["labels"].is_object() && view["sent"].is_object(),
        "{view}"
    );
    assert_eq!(view["rows"].as_array().map(Vec::len), Some(5));
    let (s, paged) = call(
        "GET",
        &format!("/api/outbound/tables/{t}?offset=0&limit=2&q=acme"),
        Value::Null,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{paged}");
    assert_eq!(paged["rows"].as_array().map(Vec::len), Some(2));
    assert_eq!(
        call(
            "GET",
            "/api/outbound/tables/00000000-0000-0000-0000-000000000000",
            Value::Null
        )
        .await,
        (StatusCode::NOT_FOUND, err("Not found"))
    );
    let list = call("GET", "/api/outbound/tables", Value::Null).await.1;
    assert_eq!(list["own"][0]["id"], json!(t));
    assert_eq!(list["own"][0]["row_count"], 5);
    assert!(
        list["own"][0]["created_at"]
            .as_str()
            .is_some_and(|x| x.ends_with('Z'))
    );

    // ---- Manage. ----
    let manage = "/api/outbound/tables/manage";
    assert_eq!(
        call("POST", manage, json!({ "id": "x", "action": "rename" })).await,
        bad("Unknown table")
    );
    assert_eq!(
        call(
            "POST",
            manage,
            json!({ "id": t, "action": "rename", "name": "  " })
        )
        .await,
        bad("Name the table")
    );
    assert_eq!(
        call(
            "POST",
            manage,
            json!({ "id": t, "action": "rename", "name": "Targets" })
        )
        .await,
        (StatusCode::OK, json!({ "ok": true }))
    );
    assert_eq!(
        call(
            "POST",
            manage,
            json!({ "id": t, "action": "favorite", "on": true })
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        call("POST", manage, json!({ "id": t, "action": "purge" })).await,
        bad("Move it to the trash first")
    );
    assert_eq!(
        call("POST", manage, json!({ "id": t, "action": "nope" })).await,
        bad("Unknown action")
    );
    assert_eq!(
        call("POST", manage, json!({ "id": t, "action": "trash" }))
            .await
            .0,
        StatusCode::OK
    );
    assert_eq!(
        call("GET", "/api/outbound/tables", Value::Null).await.1["trash"][0]["name"],
        "Targets"
    );
    assert_eq!(
        call("POST", manage, json!({ "id": t, "action": "restore" }))
            .await
            .0,
        StatusCode::OK
    );

    // ---- Table tools. ----
    assert_eq!(
        call("GET", &format!("{ops}?table_id=nope"), Value::Null).await,
        bad("Unknown table")
    );
    let (s, v) = call("GET", &format!("{ops}?table_id={t}"), Value::Null).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(keys(&v), ["views", "comment_counts", "share"]);
    let (s, v) = call("POST", ops, json!({ "table_id": t, "action": "view", "name": "Acme only", "spec": { "search": "acme" } })).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let row: String = sqlx::query_scalar(
        "select id::text from rows where table_id::text = $1 and data->>'company' = 'Acme'",
    )
    .bind(&t)
    .fetch_one(&db)
    .await
    .expect("row");
    let (s, c) = call(
        "POST",
        ops,
        json!({ "table_id": t, "action": "comment", "row_id": row, "body": "Looks right" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{c}");
    let (s, v) = call(
        "GET",
        &format!("{ops}?table_id={t}&comments={row}"),
        Value::Null,
    )
    .await;
    assert_eq!(
        (s, v["comments"].as_array().map(Vec::len)),
        (StatusCode::OK, Some(1))
    );
    assert_eq!(
        call(
            "POST",
            ops,
            json!({ "table_id": t, "action": "lock", "row_id": row, "col": "nope" })
        )
        .await,
        bad("That column is gone")
    );
    assert_eq!(call("POST", ops, json!({ "table_id": t, "action": "lock", "row_id": row, "col": "company", "locked": true })).await, (StatusCode::OK, json!({ "locked": true })));
    let (s, h) = call(
        "GET",
        &format!("{ops}?table_id={t}&row={row}&col=company"),
        Value::Null,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{h}");
    assert_eq!(h["cell"]["locked"], true);
    assert_eq!(h["cell"]["credits"], 0);
    let (s, v) = call(
        "POST",
        ops,
        json!({ "table_id": t, "action": "dedupe", "keys": ["domain"], "dry": true }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = call(
        "GET",
        &format!("{ops}?table_id={t}&col_values=company"),
        Value::Null,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = call("POST", ops, json!({ "table_id": t, "action": "schedules" })).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = call("POST", ops, json!({ "table_id": t, "action": "schedule", "patch": { "days": 7, "hour": 9, "tz": "America/New_York" } })).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = call("POST", ops, json!({ "table_id": t, "action": "settings" })).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = call("POST", ops, json!({ "table_id": t, "action": "runs" })).await;
    assert_eq!((s, v), (StatusCode::OK, json!({ "runs": [] })));
    assert_eq!(
        call(
            "POST",
            ops,
            json!({ "table_id": t, "action": "archive_rows", "row_ids": [row] })
        )
        .await,
        (StatusCode::OK, json!({ "archived": 1 }))
    );
    assert_eq!(
        call(
            "POST",
            ops,
            json!({ "table_id": t, "action": "archive_rows", "row_ids": [row], "restore": true })
        )
        .await,
        (StatusCode::OK, json!({ "restored": 1 }))
    );
    assert_eq!(
        call(
            "POST",
            ops,
            json!({ "table_id": t, "action": "stop_import" })
        )
        .await,
        (StatusCode::OK, json!({ "ok": true }))
    );
    let (s, v) = call(
        "POST",
        ops,
        json!({ "table_id": t, "action": "share", "on": true }),
    )
    .await;
    assert!(s == StatusCode::OK && v["token"].as_str().is_some(), "{v}");
    // The read-only share page's data, and the table page's context (new for the screens move).
    let share = v["token"].as_str().unwrap_or("").to_owned();
    let (s, sh) = call("GET", &format!("/api/share/t/{share}"), Value::Null).await;
    assert_eq!(s, StatusCode::OK, "{sh}");
    assert!(
        sh["name"].is_string()
            && sh["total"].is_number()
            && sh["columns"].is_array()
            && sh["rows"].is_array(),
        "{sh}"
    );
    assert!(
        sh["columns"].as_array().is_some_and(|c| c
            .iter()
            .all(|c| c["id"].is_string() && c["name"].is_string())),
        "{sh}"
    );
    assert_eq!(
        call(
            "GET",
            "/api/share/t/sh_not-a-real-share-token-at-all",
            Value::Null
        )
        .await,
        (StatusCode::NOT_FOUND, Value::Null)
    );
    assert_eq!(
        call("GET", "/api/share/t/nope", Value::Null).await,
        (StatusCode::NOT_FOUND, Value::Null)
    );
    let (s, c1) = call(
        "GET",
        &format!("/api/outbound/tables/{t}/context"),
        Value::Null,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{c1}");
    assert_eq!(
        (c1["id"].clone(), c1["play"].clone()),
        (json!(t.clone()), Value::Null)
    );
    let (_, c2) = call(
        "GET",
        &format!("/api/outbound/tables/{t}/context"),
        Value::Null,
    )
    .await;
    assert_eq!(
        c1["threadId"], c2["threadId"],
        "the same thread the second time"
    );
    let opened: bool =
        sqlx::query_scalar("select opened_at is not null from tables where id::text = $1")
            .bind(&t)
            .fetch_one(&db)
            .await
            .expect("opened");
    assert!(opened);
    assert_eq!(
        call(
            "GET",
            "/api/outbound/tables/00000000-0000-4000-8000-000000000000/context",
            Value::Null
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    let (s, sb) = call(
        "POST",
        ops,
        json!({ "table_id": t, "action": "sandbox", "rows": 2 }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{sb}");
    assert_eq!(
        call("POST", ops, json!({ "table_id": t, "action": "nope" })).await,
        bad("Unknown action")
    );
    assert_eq!(
        call(
            "POST",
            ops,
            json!({ "table_id": t, "action": "add_rows", "rows": vec![json!({}); 20001] })
        )
        .await,
        bad("Up to 20,000 rows at a time")
    );

    // ---- Columns. ----
    let cols = "/api/outbound/columns";
    let (s, p) = call("GET", &format!("{cols}?table_id={t}"), Value::Null).await;
    assert_eq!(s, StatusCode::OK, "{p}");
    let (s, v) = call("POST", cols, json!({ "table_id": t, "action": "add_manual", "name": "Stage", "type": "select", "options": ["New", "New", "Won"] })).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = call(
        "POST",
        cols,
        json!({ "table_id": t, "action": "rename", "key": "stage", "name": "Deal stage" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(
        call(
            "POST",
            cols,
            json!({ "table_id": t, "action": "estimate", "key": "nope" })
        )
        .await,
        bad("Unknown column")
    );
    let (s, e) = call("POST", cols, json!({ "table_id": t, "action": "estimate", "item": "work_email", "mapping": { "full_name": "company", "domain": "domain" } })).await;
    assert_eq!(s, StatusCode::OK, "{e}");
    assert_eq!(keys(&e), ["first10", "all"]);
    assert_eq!(keys(&e["all"]), ["rows", "up", "usual", "free"]);
    let (s, v) = call(
        "POST",
        cols,
        json!({ "table_id": t, "action": "formula_preview", "expr": "{{company}}" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(
        call("POST", cols, json!({ "table_id": t, "action": "nope" })).await,
        bad("Unknown action")
    );
    let (s, v) = call("POST", cols, json!({ "table_id": t, "action": "add", "item": "formula", "text": "{{company}}", "name": "Echo" })).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = call("DELETE", cols, json!({ "table_id": t, "key": "stage" })).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = call(
        "DELETE",
        "/api/outbound/rows",
        json!({ "table_id": t, "row_ids": [row] }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");

    // ---- Webhook and API by the table's key; sources. ----
    let (s, src) = call(
        "GET",
        &format!("/api/outbound/sources?table_id={t}"),
        Value::Null,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{src}");
    assert_eq!(
        keys(&src),
        [
            "key",
            "dedupe_key",
            "sources",
            "labels",
            "audiences",
            "costs"
        ]
    );
    let key = src["key"].as_str().expect("key").to_string();
    assert_eq!(
        call(
            "POST",
            "/api/outbound/sources",
            json!({ "table_id": t, "action": "dedupe_key", "key": "domain" })
        )
        .await,
        (StatusCode::OK, json!({ "ok": true }))
    );
    assert_eq!(
        call(
            "POST",
            "/api/outbound/sources",
            json!({ "table_id": t, "action": "run_source", "id": "x" })
        )
        .await,
        bad("Unknown source")
    );
    assert_eq!(
        call(
            "POST",
            "/api/outbound/sources",
            json!({ "table_id": t, "action": "nope" })
        )
        .await,
        bad("Unknown action")
    );
    let hook = format!("/api/outbound/hooks/table/{key}");
    assert_eq!(
        call("POST", "/api/outbound/hooks/table/nope", json!({ "a": 1 })).await,
        (StatusCode::NOT_FOUND, err("Unknown table key"))
    );
    assert_eq!(
        call("POST", &hook, json!([])).await,
        bad("Send a JSON record, a list of records, or {\"rows\": [...]}")
    );
    assert_eq!(
        call("POST", &hook, json!({ "rows": [{ "company": "Initech", "domain": "initech.io" }, { "company": "Globex", "domain": "globex.com" }] })).await,
        (StatusCode::OK, json!({ "received": 2, "added": 1, "skipped": 1 }))
    );
    let (s, r) = call("GET", &format!("{hook}?limit=2"), Value::Null).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let rotated = call(
        "POST",
        "/api/outbound/sources",
        json!({ "table_id": t, "action": "rotate" }),
    )
    .await
    .1;
    assert_ne!(rotated["key"], json!(key));
    assert_eq!(
        call("GET", &hook, Value::Null).await.0,
        StatusCode::NOT_FOUND
    );

    // ---- Templates. ----
    let (s, v) = call(
        "POST",
        ops,
        json!({ "table_id": t, "action": "template", "name": "Target list" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, tl) = call("GET", "/api/outbound/templates", Value::Null).await;
    assert_eq!(s, StatusCode::OK);
    let tid = tl["templates"][0]["id"]
        .as_str()
        .expect("template")
        .to_string();
    let (s, v) = call("POST", "/api/outbound/templates", json!({ "id": tid })).await;
    assert!(s == StatusCode::OK && v["table_id"].is_string(), "{v}");
    assert_eq!(
        call(
            "POST",
            "/api/outbound/templates",
            json!({ "action": "delete", "id": tid })
        )
        .await,
        (StatusCode::OK, json!({ "ok": true }))
    );

    // ---- Waterfall settings. ----
    let (s, w) = call("GET", "/api/outbound/waterfall", Value::Null).await;
    assert_eq!(s, StatusCode::OK, "{w}");
    assert_eq!(
        keys(&w),
        [
            "agent",
            "prefs",
            "finders",
            "verifiers",
            "catch_all",
            "cap_credits",
            "as_of"
        ]
    );
    assert_eq!(w["catch_all"]["name"], "Filtrat");
    let (s, w) = call(
        "GET",
        "/api/outbound/waterfall?type=phone&agent=abm",
        Value::Null,
    )
    .await;
    assert_eq!(
        (s, &w["type"], &w["agent"], &w["as_of"]),
        (
            StatusCode::OK,
            &json!("phone"),
            &json!("abm"),
            &json!("Nov 8, 2026")
        )
    );
    let (s, v) = call(
        "POST",
        "/api/outbound/waterfall",
        json!({ "prefs": { "mode": "custom" }, "cap_credits": 5 }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["cap_credits"], 5);
    assert_eq!(
        call(
            "POST",
            "/api/outbound/waterfall",
            json!({ "copy": "outbound", "agent": "abm" })
        )
        .await,
        (StatusCode::OK, json!({ "ok": true, "copied": 6 }))
    );

    // ---- Import. ----
    assert_eq!(
        call("POST", "/api/outbound/import", json!({ "rows": [] })).await,
        bad("The file has no rows")
    );
    assert_eq!(
        call(
            "POST",
            "/api/outbound/import",
            json!({ "rows": vec![json!({ "a": 1 }); 5001] })
        )
        .await,
        bad("Up to 5,000 rows per file")
    );
    let (s, v) = call(
        "POST",
        "/api/outbound/import",
        json!({ "name": "Leads", "rows": [{ "Full name": "Ann Lee", "Company": "Acme" }] }),
    )
    .await;
    assert!(s == StatusCode::OK && v["table_id"].is_string(), "{v}");

    // ---- Find: errors, a count without a data token (answers 0, nothing leaves the machine). ----
    let search = "/api/outbound/search";
    assert_eq!(
        call("POST", search, json!({ "action": "count", "filters": {} })).await,
        bad("Add a filter or describe who you want")
    );
    assert_eq!(
        call(
            "POST",
            search,
            json!({ "action": "to_filters", "words": " " })
        )
        .await,
        bad("Describe who you want")
    );
    assert_eq!(
        call(
            "POST",
            search,
            json!({ "action": "nope", "filters": { "titles": ["CFO"] } })
        )
        .await,
        bad("Unknown action")
    );
    let (s, c) = call("POST", search, json!({ "action": "count", "filters": { "kind": "companies", "industries": ["Legal"], "size_min": 11, "size_max": 200 } })).await;
    assert_eq!(s, StatusCode::OK, "{c}");
    assert_eq!(
        keys(&c),
        [
            "about",
            "by",
            "description",
            "preview",
            "quick",
            "cap",
            "estimate"
        ]
    );
    assert_eq!(c["description"], "11-200 employee Legal companies");
    assert_eq!(c["cap"], 50000);
    let (s, i) = call(
        "POST",
        search,
        json!({ "action": "table_info", "table_id": t }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{i}");
    assert_eq!(keys(&i), ["id", "name", "companies", "linked"]);
    assert_eq!(i["linked"], true);
    let (s, l) = call(
        "POST",
        search,
        json!({ "action": "list_from_table", "table_id": t }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{l}");
    assert!(
        l["list"]
            .as_array()
            .is_some_and(|a| a.iter().any(|x| x == "globex.com")),
        "{l}"
    );

    // Find contacts and Find accounts.
    assert_eq!(
        call(
            "POST",
            "/api/outbound/find",
            json!({ "text": "nothing here" })
        )
        .await,
        bad("Add a website, a domain or a LinkedIn link")
    );
    assert_eq!(
        call("GET", "/api/outbound/find", Value::Null).await,
        bad("table")
    );
    let (s, a) = call("GET", "/api/outbound/find-accounts", Value::Null).await;
    assert_eq!(s, StatusCode::OK, "{a}");
    assert_eq!(
        keys(&a),
        [
            "ask", "criteria", "table_id", "running", "total", "checked", "fit", "rows", "past"
        ]
    );
    assert_eq!(a["criteria"]["limit"], 40);
    assert_eq!(
        call(
            "POST",
            "/api/outbound/find-accounts",
            json!({ "action": "decide", "table_id": "00000000-0000-0000-0000-000000000000" })
        )
        .await,
        bad("Not found")
    );

    // ---- Records as a table; audiences. ----
    gtm_areas::plays::audiences::upsert_record(
        &db,
        &ws,
        "company",
        "acme.com",
        Some("acme.com"),
        &serde_json::from_value(json!({ "domain": "acme.com", "employees": 40 })).expect("map"),
    )
    .await
    .expect("record");
    let (s, r) = call("GET", "/api/outbound/recordtable", Value::Null).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(
        keys(&r),
        [
            "table_id",
            "added",
            "refreshed",
            "removed",
            "thread_id",
            "segments"
        ]
    );
    assert_eq!(r["added"], 1);
    assert_eq!(
        call("GET", "/api/outbound/recordtable", Value::Null)
            .await
            .1["added"],
        0
    );
    let (s, a) = call("GET", "/api/outbound/audiences?kind=company", Value::Null).await;
    assert_eq!((s, &a["total"]), (StatusCode::OK, &json!(1)), "{a}");
    assert_eq!(
        call(
            "POST",
            "/api/outbound/audiences",
            json!({ "kind": "company", "name": " " })
        )
        .await,
        bad("Name the segment")
    );
    let (s, seg) = call(
        "POST",
        "/api/outbound/audiences",
        json!({ "kind": "company", "name": "Big", "filters": [] }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{seg}");

    // ---- A file in a cell. ----
    let png = b"\x89PNG\r\n\x1a\nrest-of-a-picture".to_vec();
    let real_row: String =
        sqlx::query_scalar("select id::text from rows where table_id::text = $1 limit 1")
            .bind(&t)
            .fetch_one(&db)
            .await
            .expect("row");
    let form = |file: &[u8], name: &str| {
        let mut b: Vec<u8> = vec![];
        for (k, v) in [
            ("table_id", t.as_str()),
            ("row_id", real_row.as_str()),
            ("col", "company"),
        ] {
            b.extend(
                format!("--X\r\ncontent-disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n")
                    .as_bytes(),
            );
        }
        b.extend(format!("--X\r\ncontent-disposition: form-data; name=\"file\"; filename=\"{name}\"\r\ncontent-type: application/octet-stream\r\n\r\n").as_bytes());
        b.extend(file);
        b.extend(b"\r\n--X--\r\n");
        Request::builder()
            .method("POST")
            .uri("/api/outbound/cellfile")
            .header("content-type", "multipart/form-data; boundary=X")
            .body(Body::from(b))
            .expect("form")
    };
    let (s, _, b) = send(form(b"hello", "a.txt")).await;
    assert_eq!(
        (s, serde_json::from_slice::<Value>(&b).unwrap_or_default()),
        bad("PDF, JPG, PNG or WebP only")
    );
    let (s, _, b) = send(form(&png, "logo.png")).await;
    let cell = serde_json::from_slice::<Value>(&b).unwrap_or_default();
    assert_eq!(s, StatusCode::OK, "{cell}");
    let file_key: String = sqlx::query_scalar("select c.value->'data'->>'key' from cells c join columns col on col.id = c.column_id where c.row_id::text = $1 and col.key = 'company'")
        .bind(&real_row)
        .fetch_one(&db)
        .await
        .expect("file key");
    assert!(
        file_key.starts_with(&format!("tablefiles/{ws}/")) && file_key.ends_with(".png"),
        "{file_key}"
    );
    let (s, h, b) = send(
        Request::builder()
            .uri(format!("/api/outbound/cellfile?k={file_key}"))
            .body(Body::empty())
            .expect("get"),
    )
    .await;
    assert_eq!(
        (s, h.get("content-type").and_then(|v| v.to_str().ok())),
        (StatusCode::OK, Some("image/png"))
    );
    assert_eq!(b, png);
    assert_eq!(
        call(
            "GET",
            "/api/outbound/cellfile?k=tablefiles/other/x.png",
            Value::Null
        )
        .await,
        (StatusCode::NOT_FOUND, err("Not found"))
    );

    // ---- Saved look-ups, find more, list score, enrich answer. ----
    let (s, v) = call("GET", "/api/outbound/saved", Value::Null).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(
        call("POST", "/api/outbound/saved", json!({ "action": "nope" })).await,
        bad("Unknown action")
    );
    let (s, v) = call("GET", "/api/outbound/more?ref=nope", Value::Null).await;
    assert_eq!((s, &v["ok"]), (StatusCode::OK, &json!(false)), "{v}");
    let (s, v) = call(
        "GET",
        &format!("/api/outbound/listscore?table_id={t}"),
        Value::Null,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = call("GET", "/api/outbound/enrich", Value::Null).await;
    assert_eq!(
        (s, keys(&v)),
        (StatusCode::OK, vec!["enrichments".to_string()])
    );
}
