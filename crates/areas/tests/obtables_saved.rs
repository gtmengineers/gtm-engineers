//! Saved AI, saved steps and recipes (Node `pipeline/outbound/saved.ts` + `app/api/outbound/saved`): the golden vectors
//! for `inputsOf`, `renderWith` and `cleanMeta`, then a few route actions end to end on a real Postgres.
use gtm_areas::outbound::saved as SV;
use serde_json::{Value, json};
use std::collections::HashMap;

fn vectors() -> Value {
    serde_json::from_str(include_str!("../vectors/obtables.json")).expect("vectors")
}

#[test]
fn inputs_of_and_render_match_node() {
    let v = vectors();
    let ctx =
        json!({ "domain": "{{website}}", "company": "{{co_name }}", "contact": "{{person}}" });
    let cases = v["inputsOf"].as_array().expect("inputsOf");
    assert!(!cases.is_empty());
    for c in cases {
        let input = c["in"].as_str().expect("in");
        assert_eq!(json!(SV::inputs_of(input)), c["out"], "inputsOf {input}");
        assert_eq!(
            SV::render_with(input, &ctx),
            c["render"].as_str().expect("render"),
            "renderWith {input}"
        );
    }
}

#[test]
fn clean_meta_matches_node() {
    let v = vectors();
    for c in v["meta"].as_array().expect("meta") {
        assert_eq!(SV::clean_meta(&c["in"]), c["out"], "cleanMeta {}", c["in"]);
    }
}

#[test]
fn post_levels() {
    for a in [
        "draft",
        "rewrite",
        "docs",
        "recipe",
        "recent_inputs",
        "review",
        "runs",
    ] {
        assert_eq!(SV::post_level(&json!({ "action": a })), "view", "{a}");
    }
    for a in [
        "save_ai",
        "delete",
        "use_ai",
        "publish_draft",
        "doc_text",
        "mcp_tools",
        "nope",
    ] {
        assert_eq!(SV::post_level(&json!({ "action": a })), "edit", "{a}");
    }
}

#[test]
fn mcp_links_and_pdfs_say_what_node_says() {
    assert_eq!(
        SV::mcp_url("not a link").expect_err("an error").to_string(),
        "Paste the server's full link, starting with https://"
    );
    assert_eq!(
        SV::mcp_url("http://example.com/mcp")
            .expect_err("an error")
            .to_string(),
        "The server's link must start with https://"
    );
    assert!(SV::mcp_url("https://example.com/mcp").is_ok());
    assert_eq!(
        SV::pdf_text(b"hello").expect_err("an error").to_string(),
        "That isn't a PDF"
    );
    let t = SV::mask_tools(&json!({ "mcp": { "url": "https://x.dev", "header_value": "secret" } }));
    assert_eq!(
        (
            t["mcp"]["has_header"].as_bool(),
            t["mcp"].get("header_value")
        ),
        (Some(true), None)
    );
}

async fn post(db: &sqlx::PgPool, ws: &str, b: Value) -> Result<Value, String> {
    SV::saved_post(db, None, ws, "ana@fernway.com", &b)
        .await
        .map_err(|e| e.to_string())
}

#[tokio::test]
async fn saved_route_end_to_end() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let ws: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let table = gtm_engine::tables::create_table(&db, &ws, "Accounts", "company")
        .await
        .expect("table")
        .to_string();
    for (key, name) in [("domain", "Domain"), ("company_name", "Company name")] {
        gtm_engine::tables::add_column(
            &db,
            &table,
            &gtm_engine::tables::ColumnSpec {
                key: key.into(),
                name: name.into(),
                kind: "input".into(),
                config: json!({}),
                run_condition: None,
            },
        )
        .await
        .ok();
    }
    gtm_engine::tables::add_rows(
        &db,
        &table,
        &[
            json!({ "domain": "acme.com", "company_name": "Acme" }),
            json!({ "domain": "globex.com", "company_name": "Globex" }),
        ],
        "test",
    )
    .await
    .expect("rows");

    // The errors Node gives, word for word.
    assert_eq!(
        post(&db, &ws, json!({ "action": "save_ai", "name": " " }))
            .await
            .expect_err("an error"),
        "Name it"
    );
    assert_eq!(
        post(&db, &ws, json!({ "action": "save_ai", "name": "X" }))
            .await
            .expect_err("an error"),
        "Say what it should do"
    );
    assert_eq!(
        post(&db, &ws, json!({ "action": "zzz" }))
            .await
            .expect_err("an error"),
        "Unknown action"
    );
    assert_eq!(
        post(
            &db,
            &ws,
            json!({ "action": "detach", "table_id": "00000000-0000-4000-8000-000000000009" })
        )
        .await
        .expect_err("an error"),
        "Unknown table"
    );

    // Save an agent, use it in the table with one input fixed, try to delete it while it's used.
    let ai = post(&db, &ws, json!({ "action": "save_ai", "name": "Account research", "prompt": "Using {{domain}}, say what {{company}} sells.", "outputs": [{ "name": "Summary!", "type": "text" }, { "name": "", "type": "x" }], "web": false, "meta": { "inputs": { "company": { "required": false } } } })).await.expect("save_ai");
    let id = ai["id"].as_str().expect("id").to_string();
    assert_eq!(
        post(
            &db,
            &ws,
            json!({ "action": "use_ai", "table_id": table, "id": id, "inputs": {} })
        )
        .await
        .expect_err("an error"),
        "Map domain to a column or give a fixed value"
    );
    let used = post(&db, &ws, json!({ "action": "use_ai", "table_id": table, "id": id, "inputs": { "domain": "domain" }, "fixed": { "company": "{Acme}" }, "run": "none" })).await.expect("use_ai");
    assert_eq!(
        used,
        json!({ "key": "account_research", "name": "Account research", "ran": 0 })
    );
    let col = gtm_engine::tables::get_columns(&db, &table)
        .await
        .expect("cols")
        .into_iter()
        .find(|c| c.key == "account_research")
        .expect("col");
    assert_eq!(
        col.config["prompt"],
        "Using {{domain}}, say what Acme sells."
    );
    assert_eq!(
        col.config["output_schema"]["properties"],
        json!({ "summary": { "type": "string" }, "field": { "type": "string" } }) // Node: slug("") is "field"
    );
    assert_eq!(
        post(&db, &ws, json!({ "action": "delete", "id": id }))
            .await
            .expect_err("an error"),
        "Used in 1 column: detach or delete those first"
    );
    assert_eq!(
        post(
            &db,
            &ws,
            json!({ "action": "detach", "table_id": table, "key": "account_research" })
        )
        .await
        .expect("detach"),
        json!({ "ok": true })
    );
    assert_eq!(
        post(&db, &ws, json!({ "action": "delete", "id": id }))
            .await
            .expect("delete"),
        json!({ "ok": true })
    );

    // Save the column as a step, then a recipe from scratch through its draft.
    let step = post(&db, &ws, json!({ "action": "save_step", "table_id": table, "keys": ["account_research"], "name": "", "description": " Research " })).await.expect("save_step");
    assert_eq!(
        (step["name"].as_str(), step["inputs"].as_i64()),
        (Some("Account research"), Some(1))
    );
    let r = post(
        &db,
        &ws,
        json!({ "action": "new_recipe", "name": "Qualify", "description": "Fit check" }),
    )
    .await
    .expect("new_recipe");
    let rid = r["id"].as_str().expect("rid").to_string();
    assert_eq!(post(&db, &ws, json!({ "action": "save_draft", "id": rid, "spec": { "columns": [{ "name": "Fit", "kind": "ai", "config": {} }] } })).await.expect_err("an error"), "Fit: say what the AI should do");
    let d = post(&db, &ws, json!({ "action": "save_draft", "id": rid, "spec": { "inputs": [{ "name": "Website" }], "columns": [{ "name": "Fit", "kind": "ai", "config": { "prompt": "Is {{website}} a fit?" } }] } })).await.expect("save_draft");
    assert_eq!(
        d["draft"]["spec"]["inputs"],
        json!([{ "key": "website", "name": "Website", "type": "text", "required": true }])
    );
    assert_eq!(d["draft"]["spec"]["outputs"], json!(["fit"]));
    let review = post(&db, &ws, json!({ "action": "review", "id": rid }))
        .await
        .expect("review");
    assert_eq!(
        review["changes"],
        json!([
            "First publish: tables can call it from Add column",
            "Input added: Website (required)",
            "Step added: Fit",
            "Sends back: Fit"
        ])
    );
    assert_eq!(
        post(
            &db,
            &ws,
            json!({ "action": "test_draft", "id": rid, "rows": [{ "inputs": {} }] })
        )
        .await
        .expect_err("an error"),
        "Type a value for Website"
    );
    let tested = post(&db, &ws, json!({ "action": "test_draft", "id": rid, "rows": [{ "inputs": { "website": "acme.com" } }] }))
        .await
        .expect("test_draft");
    let t0 = &tested["tests"][0];
    assert_eq!(
        (
            t0["source"].as_str(),
            t0["inputs"].clone(),
            t0["steps"][0]["key"].as_str()
        ),
        (Some("test"), json!({ "website": "acme.com" }), Some("fit"))
    );
    assert!(t0["steps"][0]["status"].is_string() && tested["credits"].is_number());
    assert_eq!(
        post(&db, &ws, json!({ "action": "publish_draft", "id": rid }))
            .await
            .expect("publish"),
        json!({ "ok": true, "updated": 0 })
    );
    let used = post(&db, &ws, json!({ "action": "use_step", "table_id": table, "id": rid, "inputs": { "website": "domain" }, "as_one": true })).await.expect("use_step");
    assert_eq!(used, json!({ "added": ["qualify"], "ran": 0 }));
    let rec = post(&db, &ws, json!({ "action": "recipe", "id": rid }))
        .await
        .expect("recipe");
    assert_eq!(
        (
            rec["status"].as_str(),
            rec["version"].as_i64(),
            rec["used_in"].as_array().map(Vec::len)
        ),
        (Some("live"), Some(2), Some(1))
    );
    assert!(rec["created_at"].as_str().is_some_and(|t| t.ends_with('Z')));
    let recent = post(
        &db,
        &ws,
        json!({ "action": "recent_inputs", "id": rid, "n": 1 }),
    )
    .await
    .expect("recent");
    assert_eq!(
        recent["rows"],
        json!([{ "inputs": { "website": "globex.com" }, "table": "Accounts" }])
    );

    // GET: the list with where each is used, the starters and the connections.
    let q = HashMap::from([("__who".to_string(), "ana@fernway.com".to_string())]);
    let got = SV::saved_get(&db, &ws, &q).await.expect("get");
    let items = got["items"].as_array().expect("items");
    assert_eq!(items.len(), 3);
    let recipe = items
        .iter()
        .find(|i| i["id"] == rid.as_str())
        .expect("recipe item");
    assert_eq!(
        (recipe["editing"].as_bool(), recipe["inputs"].clone()),
        (Some(false), json!(["website"]))
    );
    assert!(recipe["opened_by_me"].is_string() && recipe.get("draft").is_none());
    let agent = items
        .iter()
        .find(|i| i["id"] == id.as_str())
        .expect("agent");
    assert!(agent["deleted_at"].is_string() && agent.get("editing").is_none());
    assert_eq!(got["starters"][0]["inputs"], json!(["domain", "company"]));
    assert_eq!(
        got["connections"],
        json!({ "hubspot": false, "salesforce": false })
    );
    assert!(got["page_credits"].is_number());
}
