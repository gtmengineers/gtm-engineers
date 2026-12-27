//! Plan a list (api/outbound_plan.rs) over HTTP on a real database: statuses, keys and Node's messages. There is no data
//! token or AI key in tests, so look-ups answer "not connected" (never the network) and AI steps say to set the key; the
//! full demo flow is in areas/tests/listplan_flow.rs.
use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{Value, json};
use tower::ServiceExt;

fn keys(v: &Value) -> Vec<&str> {
    v.as_object()
        .map(|o| o.keys().map(String::as_str).collect())
        .unwrap_or_default()
}

#[tokio::test]
async fn outbound_plan_routes() {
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
        let app = app.clone();
        async move {
            let res = app.oneshot(req).await.expect("response");
            let status = res.status();
            let bytes = axum::body::to_bytes(res.into_body(), 1 << 24)
                .await
                .expect("body");
            (
                status,
                serde_json::from_slice::<Value>(&bytes).unwrap_or_default(),
            )
        }
    };
    let bad = |m: &str| (StatusCode::BAD_REQUEST, json!({ "error": m }));
    let url = "/api/outbound/plan";

    // ---- The list: no plans yet, the ICPs to start from.
    let (s, d) = call("GET", url, Value::Null).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!(keys(&d), ["plans", "icps"]);
    assert_eq!(d["plans"], json!([]));
    for i in d["icps"].as_array().expect("icps") {
        assert_eq!(keys(i), ["id", "name", "offer"]);
    }
    assert_eq!(
        call("GET", &format!("{url}?id=nope"), Value::Null).await,
        bad("That plan isn't here")
    );

    // ---- Create: nothing to sell; then the AI isn't set up on this server.
    assert_eq!(
        call("POST", url, json!({ "action": "create", "offer": " " })).await,
        bad("Say what you sell, or pick an ICP")
    );
    assert_eq!(
        call(
            "POST",
            url,
            json!({ "action": "create", "offer": "Contract software for law firms" })
        )
        .await,
        bad("Connect your Claude in Settings to plan a list")
    );
    assert_eq!(
        call("POST", url, json!({ "action": "nope" })).await,
        bad("Unknown action")
    );
    assert_eq!(call("POST", url, Value::Null).await, bad("Unknown action"));

    // ---- A plan as the planner stores it.
    let b = json!({ "who": "COO at law firms", "niche": "Law firms", "industries": ["Legal"], "titles": ["COO"], "locations": ["United States"], "pain": "Lost contracts",
        "why_now": "Audit", "words": [], "local": false, "too_broad": null, "source_queries": ["law firm directory"], "maps_query": null, "places": [] });
    let sources = json!([
        { "id": "abc", "kind": "directory", "name": "Law Directory", "url": "https://lawdir.org/members", "why": "x", "uniq": "few", "unit": "page", "unit_credits": 1, "est": null, "status": "new" },
        { "id": "database", "kind": "database", "name": "Shared databases", "why": "y", "uniq": "most", "unit": "row", "unit_credits": 1, "est": 800, "status": "new" }
    ]);
    let id: String = sqlx::query_scalar("insert into list_plans (workspace_id, offer, breakdown, market, sources) values ($1::uuid, 'Contract software', $2, $3, $4) returning id::text")
        .bind(&ws).bind(&b).bind(json!({ "about": 800, "mode": "few" })).bind(&sources).fetch_one(&db).await.expect("plan");
    let (s, d) = call("GET", &format!("{url}?id={id}"), Value::Null).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!(keys(&d), ["plan", "missing_domains", "steps"]);
    assert_eq!(
        keys(&d["plan"]),
        [
            "id",
            "offer",
            "icp_id",
            "breakdown",
            "market",
            "sources",
            "table_id",
            "created_at",
            "shared"
        ]
    );
    assert_eq!(d["missing_domains"], 0);
    assert_eq!(
        d["steps"],
        json!({ "fit": null, "facts": null, "people": null })
    );
    let (_, l) = call("GET", url, Value::Null).await;
    assert_eq!(l["plans"][0]["id"], json!(id));
    assert_eq!(l["plans"][0]["niche"], "Law firms");
    assert_eq!(l["plans"][0]["about"], 800);

    // ---- Sources: by hand, a preview that can't be read, a pull that finds nothing (yet makes the table).
    assert_eq!(
        call(
            "POST",
            url,
            json!({ "action": "add_source", "id": id, "url": "lawdir" })
        )
        .await,
        bad("Paste the page's full link, starting with https://")
    );
    let (s, d) = call("POST", url, json!({ "action": "add_source", "id": id, "url": "https://www.cpa.org/find", "name": "CPA finder" })).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!(keys(&d), ["plan"]);
    let names: Vec<&str> = d["plan"]["sources"]
        .as_array()
        .expect("s")
        .iter()
        .map(|s| s["name"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(names.last(), Some(&"Shared databases"));
    assert!(names.contains(&"CPA finder"));
    let (s, d) = call(
        "POST",
        url,
        json!({ "action": "preview", "id": id, "source": "abc" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{d}");
    let src = d["plan"]["sources"]
        .as_array()
        .expect("s")
        .iter()
        .find(|s| s["id"] == "abc")
        .expect("abc")
        .clone();
    assert_eq!(src["status"], "error");
    assert_eq!(src["note"], "Couldn't read this page");
    assert_eq!(
        call(
            "POST",
            url,
            json!({ "action": "preview", "id": id, "source": "database" })
        )
        .await,
        bad("Only directory pages have a preview")
    );
    assert_eq!(
        call(
            "POST",
            url,
            json!({ "action": "pull", "id": id, "source": "zzz" })
        )
        .await,
        bad("That source isn't in the plan")
    );
    assert_eq!(
        call("POST", url, json!({ "action": "domains", "id": id })).await,
        bad("Pull a source first")
    );
    let (s, d) = call(
        "POST",
        url,
        json!({ "action": "pull", "id": id, "source": "database", "limit": 10 }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!(
        keys(&d),
        ["plan", "added", "found", "table_id", "missing_domains"]
    );
    assert_eq!(
        (d["added"].clone(), d["found"].clone()),
        (json!(0), json!(0))
    );
    assert!(d["table_id"].is_string());
    assert_eq!(d["plan"]["table_id"], d["table_id"]);
    assert_eq!(
        call("POST", url, json!({ "action": "domains", "id": id })).await,
        (StatusCode::OK, json!({ "ran": 0 }))
    );

    // ---- Steps: AI ones need the key; the rest say what's missing and answer with the steps.
    assert_eq!(
        call("POST", url, json!({ "action": "criteria", "id": id })).await,
        bad("Connect your Claude in Settings to plan a list")
    );
    assert_eq!(
        call("POST", url, json!({ "action": "suggest_facts", "id": id })).await,
        bad("Connect your Claude in Settings to plan a list")
    );
    assert_eq!(
        call("POST", url, json!({ "action": "sample", "id": id })).await,
        bad("Write the fit criteria first")
    );
    assert_eq!(
        call(
            "POST",
            url,
            json!({ "action": "save_criteria", "id": id, "criteria": [] })
        )
        .await,
        bad("Keep at least one criterion")
    );
    let (s, d) = call("POST", url, json!({ "action": "save_criteria", "id": id, "criteria": ["- A law firm", "2. In the US"] })).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!(keys(&d), ["fit", "steps"]);
    assert_eq!(
        d["fit"],
        json!({ "criteria": ["A law firm", "In the US"], "agreed": true })
    );
    assert_eq!(
        d["steps"]["fit"],
        json!({ "criteria": ["A law firm", "In the US"], "agreed": true, "key": null, "sample": { "size": 0, "credits": 0, "ran": false }, "rest": null })
    );
    assert_eq!(
        keys(&d["steps"]["people"])[..3],
        ["rows", "linkedin", "site"]
    );
    assert_eq!(d["steps"]["people"]["ran"], false);
    assert_eq!(
        call("POST", url, json!({ "action": "sample", "id": id })).await,
        bad("The list is empty")
    );
    assert_eq!(
        call("POST", url, json!({ "action": "rest", "id": id })).await,
        bad("Score the sample first")
    );
    assert_eq!(
        call(
            "POST",
            url,
            json!({ "action": "add_fact", "id": id, "fact": "x" })
        )
        .await,
        bad("That fact isn't in the plan")
    );
    assert_eq!(
        call(
            "POST",
            url,
            json!({ "action": "people", "id": id, "generic": true })
        )
        .await,
        bad("No rows with a website to find people for")
    );
    // Another workspace's plan isn't here.
    let other: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Other') returning id::text")
            .fetch_one(&db)
            .await
            .expect("other");
    let theirs: String = sqlx::query_scalar(
        "insert into list_plans (workspace_id, offer) values ($1::uuid, 'x') returning id::text",
    )
    .bind(&other)
    .fetch_one(&db)
    .await
    .expect("theirs");
    assert_eq!(
        call("GET", &format!("{url}?id={theirs}"), Value::Null).await,
        bad("That plan isn't here")
    );
    assert_eq!(
        call("POST", url, json!({ "action": "domains", "id": theirs })).await,
        bad("That plan isn't here")
    );
}
