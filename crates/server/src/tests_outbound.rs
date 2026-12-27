//! Outbound's core routes (api/outbound.rs) over HTTP on a real database: statuses, keys and Node's messages, and that
//! nothing customer-facing names a cost or supplier. The flows themselves are tested in areas/tests/outbound_core.rs.
use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{Value, json};
use tower::ServiceExt;

fn no_leak(what: &str, x: &Value) {
    let text = x.to_string().to_lowercase();
    for w in [
        "treg", "apollo", "credit", "price", "supplier", "managed", "nango", "jev",
    ] {
        assert!(!text.contains(w), "{what} leaks {w:?}: {x}");
    }
}

#[tokio::test]
async fn outbound_core_routes() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::query("insert into workspaces (name) values ('Fernway')")
        .execute(&db)
        .await
        .expect("workspace");
    let app = crate::api::routes(crate::api::Api::from_env(db.clone()), true);
    let call = |method: &str, uri: &str, body: Value| {
        let app = app.clone();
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
    let err = |m: &str| json!({ "error": m });

    // Setup and the same settings afterwards.
    let (s, v) = call("GET", "/api/outbound/setup", Value::Null).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        v.as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()),
        Some(
            [
                "icp",
                "connections",
                "setup",
                "lists",
                "recommended",
                "plays"
            ]
            .map(String::from)
            .to_vec()
        )
    );
    assert_eq!(
        v["lists"],
        json!({ "customers": 0, "contacts": 0, "dnc": 0, "targets": 0 })
    );
    let icp = json!({ "industries": ["Software"], "titles": ["Head of Operations"], "countries": ["United States"], "employees_min": 10, "employees_max": 200 });
    let (st, v) = call(
        "POST",
        "/api/outbound/setup",
        json!({ "action": "icp", "icp": icp }),
    )
    .await;
    // The ICP row it was saved onto comes back.
    assert_eq!((st, &v["ok"]), (StatusCode::OK, &json!(true)));
    assert!(v["id"].is_string(), "{v}");
    assert_eq!(
        call("GET", "/api/outbound/setup", Value::Null).await.1["setup"]["step"],
        2
    );
    assert_eq!(
        call(
            "POST",
            "/api/outbound/setup",
            json!({ "action": "connect", "app": "gmail" })
        )
        .await,
        (StatusCode::BAD_REQUEST, err("Unknown app"))
    );
    assert_eq!(
        call(
            "POST",
            "/api/outbound/setup",
            json!({ "action": "demo_lists" })
        )
        .await,
        (StatusCode::BAD_REQUEST, err("Not available"))
    );
    assert_eq!(
        call("POST", "/api/outbound/setup", json!({ "action": "nope" })).await,
        (StatusCode::BAD_REQUEST, err("Unknown action"))
    );
    assert_eq!(
        call(
            "POST",
            "/api/outbound/setup",
            json!({ "action": "dnc", "entries": ["rival.com"] })
        )
        .await,
        (StatusCode::OK, json!({ "added": 1 }))
    );
    let (s, v) = call(
        "POST",
        "/api/outbound/setup",
        json!({ "action": "diag_limits", "limits": { "pcpl_good": 300 } }),
    )
    .await;
    assert_eq!(
        (
            s,
            v["limits"]["pcpl_good"].clone(),
            v["limits"]["pcpl_broken"].clone()
        ),
        (StatusCode::OK, json!(300), json!(1000))
    );
    assert_eq!(
        call(
            "POST",
            "/api/outbound/setup",
            json!({ "action": "pcpl_auto_pause", "on": false })
        )
        .await
        .1,
        json!({ "on": false })
    );
    assert_eq!(
        call(
            "POST",
            "/api/outbound/setup",
            json!({ "action": "share_sources", "on": false })
        )
        .await
        .1,
        json!({ "on": false })
    );

    // ICPs.
    let (s, v) = call("GET", "/api/outbound/icps", Value::Null).await;
    assert_eq!(
        (
            s,
            v["icps"].as_array().map(Vec::len),
            v["segments"].clone(),
            v["pattern"].clone()
        ),
        (StatusCode::OK, Some(1), Value::Null, Value::Null)
    );
    // Saved without a name: the app's short name (first title, size).
    assert_eq!(v["icps"][0]["name"], "Head of Operations, 10–200 people");
    assert_eq!(
        call(
            "POST",
            "/api/outbound/icps",
            json!({ "action": "save", "icp": { "name": "" } })
        )
        .await,
        (StatusCode::BAD_REQUEST, err("Name the ICP"))
    );
    assert_eq!(
        call("POST", "/api/outbound/icps", json!({ "action": "x" })).await,
        (StatusCode::BAD_REQUEST, err("Unknown action"))
    );

    // Offer: the AI's suggestions need the server's AI key (409, as Node).
    assert_eq!(
        call("GET", "/api/outbound/offer", Value::Null).await,
        (StatusCode::OK, json!({ "offers": [], "proof": [] }))
    );
    assert_eq!(
        call(
            "POST",
            "/api/outbound/offer",
            json!({ "action": "suggest" })
        )
        .await,
        (
            StatusCode::CONFLICT,
            err("Connect your Claude or ChatGPT first")
        )
    );
    assert_eq!(
        call("POST", "/api/outbound/offer", json!({ "action": "score", "answers": { "saturation": "low", "demand": "generation", "different": "clearly" } })).await.1,
        json!({ "offer": 10, "market": 8, "bracket": "better than 1 per 750" })
    );
    let (s, v) = call("POST", "/api/outbound/offer", json!({ "action": "save_offer", "offer": { "type": "front_end", "promise": "Contracts signed in two days" } })).await;
    assert_eq!(
        (s, v["offer"]["promise"].clone()),
        (StatusCode::OK, json!("Contracts signed in two days"))
    );

    // AI context.
    let (s, v) = call("GET", "/api/outbound/contexts", Value::Null).await;
    assert_eq!(
        (s, v["contexts"].clone(), v["read_credits"].is_number()),
        (StatusCode::OK, json!([]), true)
    );
    assert_eq!(
        call(
            "POST",
            "/api/outbound/contexts",
            json!({ "action": "save", "context": {} })
        )
        .await,
        (StatusCode::BAD_REQUEST, err("Give it a title"))
    );
    let (s, v) = call(
        "POST",
        "/api/outbound/contexts",
        json!({ "action": "save", "context": { "title": "Fernway", "body": "Contract software" } }),
    )
    .await;
    assert_eq!(
        (s, v["created_by"].clone(), v["source"].clone()),
        (StatusCode::OK, json!("owner@localhost"), json!("manual"))
    );
    assert_eq!(
        call(
            "POST",
            "/api/outbound/contexts",
            json!({ "action": "website", "website": "not a site" })
        )
        .await,
        (
            StatusCode::BAD_REQUEST,
            err("That website doesn't look right (example.com)")
        )
    );
    assert_eq!(
        call(
            "POST",
            "/api/outbound/segments",
            json!({ "action": "propose", "table_id": "nope" })
        )
        .await,
        (StatusCode::BAD_REQUEST, err("Unknown table"))
    );

    // Review, Results, Home, a record.
    let (s, inbox) = call("GET", "/api/outbound/review", Value::Null).await;
    assert_eq!(
        (s, inbox.clone()),
        (
            StatusCode::OK,
            json!({ "groups": [], "count": 0, "lists": [], "held": [], "has_offer": true })
        )
    );
    assert_eq!(
        call(
            "POST",
            "/api/outbound/review",
            json!({ "action": "plan_make" })
        )
        .await,
        (StatusCode::BAD_REQUEST, err("Expected a row, got none"))
    );
    assert_eq!(
        call(
            "POST",
            "/api/outbound/review",
            json!({ "action": "skip", "row_id": "00000000-0000-0000-0000-000000000000" })
        )
        .await,
        (StatusCode::BAD_REQUEST, err("Expected a row, got none"))
    );
    assert_eq!(
        call(
            "POST",
            "/api/outbound/review",
            json!({ "action": "skip_many", "row_ids": ["00000000-0000-0000-0000-000000000000"] })
        )
        .await
        .1,
        json!({ "ok": true, "n": 0 })
    );
    let (s, res) = call("GET", "/api/outbound/results", Value::Null).await;
    assert_eq!(
        (
            s,
            res["total"].clone(),
            res["weeks"].as_array().map(Vec::len)
        ),
        (StatusCode::OK, json!(0), Some(8))
    );
    assert_eq!(res["diagnosis"]["step"], Value::Null);
    let (s, home) = call("GET", "/api/outbound/summary?fresh=1", Value::Null).await;
    assert_eq!(
        (s, home["review"].clone(), home["week"]["sent"].clone()),
        (StatusCode::OK, json!(0), json!(0))
    );
    assert_eq!(home["connections"].as_object().map(|o| o.len()), Some(7));
    assert_eq!(
        call("GET", "/api/outbound/summary", Value::Null).await.1,
        home,
        "the shared answer for 60 s"
    );
    assert_eq!(
        call(
            "GET",
            "/api/outbound/records/00000000-0000-0000-0000-000000000000",
            Value::Null
        )
        .await,
        (StatusCode::NOT_FOUND, err("Not found"))
    );
    for (what, x) in [("review", &inbox), ("results", &res), ("home", &home)] {
        no_leak(what, x);
    }

    // Plays: a new one from a template (with its Assistant thread), the list, one play, delete.
    assert_eq!(
        call("POST", "/api/outbound/plays", json!({ "blank": true })).await,
        (
            StatusCode::FORBIDDEN,
            err("Plays are built by your GTM Engineers team · Ask for a play")
        )
    );
    let (s, v) = call(
        "POST",
        "/api/outbound/plays",
        json!({ "describe": "Companies hiring a head of ops" }),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let id = v["play_id"].as_str().expect("play").to_owned();
    let (s, list) = call("GET", "/api/outbound/plays", Value::Null).await;
    assert_eq!(s, StatusCode::OK, "{list}");
    let p = &list[0];
    assert_eq!(
        (
            p["id"].as_str(),
            p["template"].as_str(),
            p["to_review"].clone(),
            p["finder"].clone(),
            p["history"].clone()
        ),
        (
            Some(id.as_str()),
            Some("hiring"),
            json!(0),
            json!(false),
            json!([])
        )
    );
    assert!(p["trigger_label"].is_string() && p["job"].is_string() && p["needs"].is_array());
    let (s, one) = call("GET", &format!("/api/outbound/plays/{id}"), Value::Null).await;
    assert_eq!(s, StatusCode::OK, "{one}");
    assert_eq!(
        (
            one["play"]["template"].clone(),
            one["changed"].clone(),
            one["runs"].clone()
        ),
        (json!("hiring"), json!(false), json!([]))
    );
    assert!(
        one["thread_id"].is_string()
            && one["webhook_url"]
                .as_str()
                .unwrap_or("")
                .contains("/api/outbound/hooks/")
    );
    assert!(
        one["needs"].as_array().is_some_and(|n| n
            .iter()
            .any(|n| n["app"] == "hubspot" && n["required"] == false)),
        "{}",
        one["needs"]
    );
    let msgs: i64 = sqlx::query_scalar("select count(*) from agent_messages m join agent_threads t on t.id = m.thread_id where t.play_id::text = $1").bind(&id).fetch_one(&db).await.expect("msgs");
    assert_eq!(msgs, 2, "the opening and the first question");
    assert_eq!(
        call(
            "POST",
            &format!("/api/outbound/plays/{id}"),
            json!({ "action": "x" })
        )
        .await,
        (StatusCode::BAD_REQUEST, err("Unknown action"))
    );
    assert_eq!(
        call(
            "POST",
            &format!("/api/outbound/plays/{id}"),
            json!({ "action": "edit" })
        )
        .await,
        (
            StatusCode::BAD_REQUEST,
            err("That action isn't available yet")
        )
    );
    assert_eq!(
        call(
            "GET",
            "/api/outbound/plays/00000000-0000-0000-0000-000000000000",
            Value::Null
        )
        .await,
        (StatusCode::NOT_FOUND, err("Not found"))
    );
    assert_eq!(
        call(
            "GET",
            "/api/outbound/plays/x/trace?table_id=nope&row_id=x",
            Value::Null
        )
        .await,
        (StatusCode::NOT_FOUND, err("Not found"))
    );
    assert_eq!(
        call("DELETE", &format!("/api/outbound/plays/{id}"), Value::Null).await,
        (StatusCode::OK, json!({ "ok": true }))
    );
    assert_eq!(
        call("GET", &format!("/api/outbound/plays/{id}"), Value::Null)
            .await
            .0,
        StatusCode::NOT_FOUND
    );

    // Runs, the report's buttons, cards.
    assert_eq!(
        call(
            "DELETE",
            "/api/outbound/runs",
            json!({ "table_id": "nope" })
        )
        .await,
        (StatusCode::BAD_REQUEST, err("Unknown table"))
    );
    assert_eq!(
        call(
            "POST",
            "/api/outbound/actions",
            json!({ "table_id": "nope", "action": "resume" })
        )
        .await,
        (StatusCode::NOT_FOUND, err("Not found"))
    );
    let (s, v) = call("GET", "/api/outbound/cards", Value::Null).await;
    assert_eq!(
        (
            s,
            v["cards"].clone(),
            v["thresholds"]["bounce_warn"].clone()
        ),
        (StatusCode::OK, json!([]), json!(0.03))
    );
    assert_eq!(
        call(
            "POST",
            "/api/outbound/cards",
            json!({ "action": "thresholds", "thresholds": { "min_leads": 9 } })
        )
        .await
        .1["thresholds"]["min_leads"],
        9
    );
    assert_eq!(
        call("POST", "/api/outbound/cards", json!({ "action": "check" })).await,
        (StatusCode::OK, json!({ "fired": 0 }))
    );
}
