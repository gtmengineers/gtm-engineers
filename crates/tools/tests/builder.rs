//! An operator builds a play from blank over MCP: steps checked as they're added, cost before, a run, a trace,
//! saved steps, export to another client, CSV out, and the client's own key.
use gtm_tools::{Actor, Ctx, run};
use serde_json::{Value, json};

async fn call(name: &str, a: Value, c: &Ctx<'_>) -> Result<Value, String> {
    run(name, &a, c).await
}

#[tokio::test]
async fn build_a_play_from_blank() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let ws = |n: &str| {
        let db = db.clone();
        let n = n.to_owned();
        async move {
            sqlx::query_scalar::<_, String>(
                "insert into workspaces (name) values ($1) returning id::text",
            )
            .bind(n)
            .fetch_one(&db)
            .await
            .expect("ws")
        }
    };
    let (mine, other) = (ws("Fernway").await, ws("Other").await);
    let ctx = |w: &str, builder: bool| Ctx {
        db: &db,
        workspace_id: w.to_owned(),
        actor: Actor::Mcp,
        builder,
        who: None,
    };
    let me = ctx(&mine, true);

    let e = call(
        "create_custom_play",
        json!({ "name": "x", "entity": "company" }),
        &ctx(&mine, false),
    )
    .await
    .expect_err("builders only");
    assert!(e.contains("building plays"), "{e}");
    let id = call(
        "create_custom_play",
        json!({ "name": "Fit check", "entity": "company" }),
        &me,
    )
    .await
    .expect("create")["play_id"]
        .as_str()
        .expect("id")
        .to_owned();

    // A step that uses a column that doesn't exist yet is refused, with the reason.
    let fit = json!({ "key": "fit", "name": "Fit", "kind": "judge", "config": { "question": "Is {{company}} B2B SaaS?", "context": { "c": "{{about}}" }, "accept_above": 0.7, "reject_below": 0.3 } });
    let e = call("add_step", json!({ "play_id": id, "step": fit }), &me)
        .await
        .expect_err("about doesn't exist");
    assert!(e.starts_with("Not saved:") && e.contains("about"), "{e}");
    let about = json!({ "key": "about", "name": "About", "kind": "research", "config": { "question": "What does {{company}} sell?" } });
    let r = call("add_step", json!({ "play_id": id, "step": about }), &me)
        .await
        .expect("add about");
    assert_eq!(r["steps"], json!(["about"]));
    assert!(r["estimate"]["credits_per_row"].as_f64().expect("est") > 0.);
    call(
        "add_step",
        json!({ "play_id": id, "step": fit, "after": "about" }),
        &me,
    )
    .await
    .expect("add fit");
    let e = call(
        "move_step",
        json!({ "play_id": id, "key": "fit", "to": 0 }),
        &me,
    )
    .await
    .expect_err("before what it uses");
    assert!(e.contains("about"), "{e}");
    let e = call("remove_step", json!({ "play_id": id, "key": "about" }), &me)
        .await
        .expect_err("used later");
    assert!(e.starts_with("Not saved"), "{e}");
    call(
        "update_step",
        json!({ "play_id": id, "key": "fit", "name": "B2B fit", "run_condition": "!!{{about}}" }),
        &me,
    )
    .await
    .expect("update");
    assert!(
        call("update_step", json!({ "play_id": id, "key": "nope" }), &me)
            .await
            .expect_err("missing")
            .contains("No step nope")
    );
    call(
        "set_source",
        json!({ "play_id": id, "type": "search", "search": { "keywords": ["saas"] }, "limit": 10 }),
        &me,
    )
    .await
    .expect("source");
    let e = call("set_destinations", json!({ "play_id": id, "destinations": [{ "type": "slack", "label": "Post", "when": "{{tier}} === 'A'", "config": { "channel": "#s" } }] }), &me).await.expect_err("tier unknown");
    assert!(e.contains("tier"), "{e}");
    call("set_destinations", json!({ "play_id": id, "destinations": [{ "type": "slack", "label": "Post", "when": "{{fit.verdict}} === 'yes'", "config": { "channel": "#s" } }] }), &me).await.expect("dest");
    let t = call(
        "set_trigger",
        json!({ "play_id": id, "type": "schedule", "every": "weekly" }),
        &me,
    )
    .await
    .expect("trigger");
    assert_eq!(t["trigger"], "Every week");
    let est = call("estimate_play", json!({ "play_id": id }), &me)
        .await
        .expect("estimate");
    assert_eq!(est["rows"], 10);

    // Saved steps reuse across plays; export imports into another client without its segment.
    let f = call(
        "save_step",
        json!({ "play_id": id, "key": "about", "name": "What they sell" }),
        &me,
    )
    .await
    .expect("save step");
    assert_eq!(
        call("list_functions", json!({}), &me)
            .await
            .expect("list")
            .as_array()
            .map(Vec::len),
        Some(1)
    );
    let doc = call("export_play", json!({ "play_id": id }), &me)
        .await
        .expect("export");
    let other_ctx = ctx(&other, true);
    let imported = call("import_play", json!({ "play": doc }), &other_ctx)
        .await
        .expect("import");
    assert_eq!(imported["name"], "Fit check (imported)");
    let new_id = imported["id"].as_str().expect("id").to_owned();
    call(
        "use_function",
        json!({ "play_id": new_id, "function_id": f["id"], "key": "about2" }),
        &other_ctx,
    )
    .await
    .expect("use");
    assert!(
        call("export_play", json!({ "play_id": new_id }), &me)
            .await
            .expect_err("not mine")
            .starts_with("No play with id")
    );

    // Publish, run on given rows, trace, cost after, CSV out.
    let p = call(
        "publish_play",
        json!({ "play_id": id, "version_name": "v1" }),
        &me,
    )
    .await
    .expect("publish");
    assert_eq!(p["version"], 1);
    let r = call("run_play", json!({ "play_id": id, "rows": [{ "domain": "acme.com" }, { "website": "https://www.globex.io/x" }] }), &me).await.expect("run");
    let run_id = r["run_id"].as_str().expect("run id").to_owned();
    assert_eq!(
        r["records"], 10,
        "a search play searches (Node too), given rows or not"
    );
    let runs = call("list_runs", json!({ "play_id": id }), &me)
        .await
        .expect("runs");
    assert_eq!(runs[0]["run_id"], run_id.as_str());
    let g = call("get_play_run", json!({ "run_id": run_id }), &me)
        .await
        .expect("get run");
    assert_eq!(g["records"], 10);
    assert!(
        call("get_play_run", json!({ "run_id": run_id }), &other_ctx)
            .await
            .expect_err("other client")
            .starts_with("No play run with id")
    );
    let tr = call("trace_record", json!({ "run_id": run_id, "row": 1 }), &me)
        .await
        .expect("trace");
    assert_eq!(tr["steps"].as_array().map(Vec::len), Some(2));
    assert_eq!(tr["steps"][0]["result"], "Not run yet");
    assert_eq!(tr["destinations"][0]["matched"], false);
    let csv = call("export_run", json!({ "run_id": run_id }), &me)
        .await
        .expect("csv");
    assert!(
        csv["content"].as_str().expect("c").lines().count() == 11,
        "{csv}"
    );

    let k = call(
        "set_client_secret",
        json!({ "name": "HUBSPOT_KEY", "value": "x" }),
        &me,
    )
    .await
    .expect("secret");
    assert_eq!(k["use_as"], "{{secret.HUBSPOT_KEY}}");
    assert!(
        call(
            "set_client_secret",
            json!({ "name": "lower", "value": "x" }),
            &me
        )
        .await
        .is_err()
    );
    let a = call("export_audience", json!({ "kind": "company" }), &me)
        .await
        .expect("audience");
    assert_eq!(a["content"], "key,name");
}
