//! Find more, list score and enrich (Node `pipeline/outbound/more.ts`, `listscore.ts`, `enrich.ts`): the pure parts
//! against vectors from Node, then the routes on a real database with mock look-ups (no providers).
use gtm_areas::outbound::{Error, enrich as E, listscore as L, more as M, settings as S};
use serde_json::{Value, json};
use std::collections::HashMap;

fn vectors() -> Value {
    serde_json::from_str(include_str!("../vectors/obtables.json")).expect("vectors")
}

#[test]
fn score_list_matches_node() {
    let v = vectors();
    let credits = json!({ "emails": 12.5, "fit": 0.6 });
    let cases = v["score"].as_array().expect("score");
    assert!(!cases.is_empty());
    for (i, c) in cases.iter().enumerate() {
        assert_eq!(
            L::score_list(&c["s"], &c["p"], &credits),
            c["out"],
            "score case {i}"
        );
    }
}

#[test]
fn passes_matches_node() {
    let v = vectors();
    for (i, c) in v["passes"].as_array().expect("passes").iter().enumerate() {
        assert_eq!(
            M::passes(&c["v"], &c["f"]),
            c["out"].as_bool().expect("bool"),
            "passes case {i}: {c}"
        );
    }
}

#[test]
fn search_patch_matches_node() {
    let v = vectors();
    for (i, c) in v["patch"].as_array().expect("patch").iter().enumerate() {
        assert_eq!(M::search_patch(&c["f"]), c["out"], "patch case {i}");
    }
}

fn said(r: Result<Value, Error>) -> String {
    match r {
        Err(Error::Say(m)) => m,
        other => panic!("expected a message, got {other:?}"),
    }
}

#[tokio::test]
async fn routes_on_mock_data() {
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
    let other: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Other') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws2");
    let table = gtm_engine::tables::create_table(&db, &ws, "Clinics", "company")
        .await
        .expect("t")
        .to_string();
    let recs: Vec<Value> = (0..6).map(|i| json!({ "company": format!("Clinic {i}"), "domain": format!("clinic{i}.com"), "employees": format!("{}", 20 + i * 30), "country": "US" })).collect();
    gtm_engine::tables::add_rows(&db, &table, &recs, "csv")
        .await
        .expect("rows");
    let ids: Vec<String> =
        sqlx::query_scalar("select id::text from rows where table_id::text = $1 order by position")
            .bind(&table)
            .fetch_all(&db)
            .await
            .expect("ids");
    let q = |k: &str, v: &str| HashMap::from([(k.to_string(), v.to_string())]);

    // List score: no fit check, no emails, no plan.
    let sc = L::listscore_get(&db, None, &ws, &q("table_id", &table))
        .await
        .expect("score");
    assert_eq!(sc["rows"], json!(6));
    assert_eq!(sc["parts"][0]["reason"], json!("No fit check yet"));
    assert_eq!(sc["parts"][3]["fix"]["item"], json!("find_people"));
    assert_eq!(
        said(L::listscore_get(&db, None, &other, &q("table_id", &table)).await),
        "Unknown table"
    );
    assert_eq!(
        said(L::listscore_post(&db, None, &ws, &json!({ "table_id": table, "fix": "nope" })).await),
        "Unknown fix"
    );
    assert_eq!(
        said(
            L::listscore_post(
                &db,
                None,
                &ws,
                &json!({ "table_id": table, "fix": "run_emails" })
            )
            .await
        ),
        "Add a work email column first"
    );
    assert_eq!(
        said(
            L::listscore_post(
                &db,
                None,
                &ws,
                &json!({ "table_id": table, "fix": "add_fit" })
            )
            .await
        ),
        "Set your ICP first, in Settings"
    );
    S::save_icp(&db, &ws, &json!({ "offer": "Contract software", "industries": ["Healthcare"], "employees_min": 10, "employees_max": 200 })).await.expect("icp");
    let fx = L::listscore_post(
        &db,
        None,
        &ws,
        &json!({ "table_id": table, "fix": "add_fit" }),
    )
    .await
    .expect("fit");
    assert_eq!(
        (fx["ran"].as_i64(), fx["key"].as_str()),
        (Some(6), Some("fit"))
    );
    let q1: String = sqlx::query_scalar(
        "select config->>'question' from columns where table_id::text = $1 and key = 'fit'",
    )
    .bind(&table)
    .fetch_one(&db)
    .await
    .expect("q");
    assert_eq!(
        q1,
        "Is {{company}} a Healthcare business with 10 to 200 employees?"
    );
    assert_eq!(
        said(
            L::listscore_post(
                &db,
                None,
                &ws,
                &json!({ "table_id": table, "fix": "add_fit" })
            )
            .await
        ),
        "This table already has a fit check"
    );
    let sc = L::listscore_get(&db, None, &ws, &q("table_id", &table))
        .await
        .expect("score 2");
    assert_eq!(sc["parts"][0]["reason"], json!("Fit check hasn't run yet"));

    // Enrich.
    let g = E::enrich_get(&db, &ws, &HashMap::new()).await.expect("get");
    assert_eq!(g["enrichments"].as_array().map(Vec::len), Some(10));
    assert_eq!(
        said(
            E::enrich_post(
                &db,
                None,
                &ws,
                &json!({ "table_id": table, "row_ids": [], "kinds": ["news"] })
            )
            .await
        ),
        "Select at least one row"
    );
    assert_eq!(
        said(
            E::enrich_post(
                &db,
                None,
                &ws,
                &json!({ "table_id": table, "row_ids": [ids[0]] })
            )
            .await
        ),
        "Pick what to add"
    );
    assert_eq!(
        said(
            E::enrich_post(
                &db,
                None,
                &ws,
                &json!({ "table_id": table, "row_ids": [ids[0]], "kinds": ["email"] })
            )
            .await
        ),
        "Find the decision maker first: a work email needs a name"
    );
    assert_eq!(said(E::enrich_post(&db, None, &ws, &json!({ "table_id": table, "row_ids": [ids[0]], "kinds": ["custom"], "question": " " })).await), "Type the question to ask about each company");
    let sug = E::enrich_post(
        &db,
        None,
        &ws,
        &json!({ "action": "suggest", "table_id": table, "row_ids": [ids[0], ids[1]] }),
    )
    .await
    .expect("suggest");
    assert_eq!(
        sug["said"],
        json!("I looked at the 2 you picked: 0 fit, 0 unsure. Here's what I'd do next.")
    );
    let sids: Vec<&str> = sug["suggestions"]
        .as_array()
        .expect("s")
        .iter()
        .filter_map(|s| s["id"].as_str())
        .collect();
    assert_eq!(sids, vec!["person", "signal"]);
    let r = E::enrich_post(&db, None, &ws, &json!({ "table_id": table, "row_ids": [ids[0], ids[1]], "kinds": ["news", "decision_maker", "custom"], "question": "Do they use DocuSign today?" })).await.expect("enrich");
    assert_eq!(
        r["columns"],
        json!(["decision_maker", "news", "q_do_they_use_docusign_tod"])
    );
    assert_eq!(r["cells"], json!(6));
    let r = E::enrich_post(
        &db,
        None,
        &ws,
        &json!({ "table_id": table, "row_ids": [ids[2]], "kinds": ["email"] }),
    )
    .await
    .expect("email");
    assert_eq!(r["columns"], json!(["work_email"]));

    // Find more: a segment of a plain table can't; a planned list prices but can't pull here; a search play pulls.
    let vid: String = sqlx::query_scalar("insert into table_views (table_id, name, spec) values ($1::uuid, 'Big', $2) returning id::text")
        .bind(&table).bind(json!({ "filters": [{ "col": "employees", "op": "gt", "value": "50" }] })).fetch_one(&db).await.expect("view");
    let rf = format!("view:{vid}");
    let qt = M::more_get(&db, &ws, &q("ref", &rf)).await.expect("quote");
    assert_eq!(
        qt,
        json!({ "ok": false, "why": "Only segments of a planned list or a search play can find more" })
    );
    assert_eq!(
        said(M::more_post(&db, None, &ws, &json!({ "ref": rf })).await),
        "This segment can't find more: open its table instead"
    );
    assert_eq!(
        said(
            M::more_post(
                &db,
                None,
                &ws,
                &json!({ "action": "undo", "id": "00000000-0000-0000-0000-000000000000" })
            )
            .await
        ),
        "Nothing to undo"
    );

    let play: String = sqlx::query_scalar("insert into plays (workspace_id, name, live_spec) values ($1::uuid, 'Clinics', $2) returning id::text")
        .bind(&ws).bind(json!({ "source": { "type": "search", "search": { "keywords": ["clinic"] }, "limit": 6 } })).fetch_one(&db).await.expect("play");
    let run: String = sqlx::query_scalar("insert into play_runs (play_id, version, trigger, table_id) values ($1::uuid, 1, 'manual', $2::uuid) returning id::text").bind(&play).bind(&table).fetch_one(&db).await.expect("run");
    sqlx::query("update tables set play_run_id = $2::uuid where id::text = $1")
        .bind(&table)
        .bind(&run)
        .execute(&db)
        .await
        .expect("link");
    let qt = M::more_get(&db, &ws, &q("ref", &rf))
        .await
        .expect("quote 2");
    assert_eq!(
        (
            qt["ok"].as_bool(),
            qt["want"].as_i64(),
            qt["table_id"].as_str()
        ),
        (Some(true), Some(200), Some(table.as_str()))
    );
    assert!(qt["last"].is_null());
    let found = M::more_post(&db, None, &ws, &json!({ "ref": rf }))
        .await
        .expect("more");
    let added = found["added"].as_i64().expect("added");
    assert!(added > 0, "{found}");
    assert_eq!(
        found["line"],
        json!(M::line_of(
            added,
            found["already"].as_i64().unwrap_or(0),
            found["blocked"].as_i64().unwrap_or(0)
        ))
    );
    let n: i64 = sqlx::query_scalar("select count(*) from rows where table_id::text = $1")
        .bind(&table)
        .fetch_one(&db)
        .await
        .expect("n");
    assert_eq!(n, 6 + added);
    let qt = M::more_get(&db, &ws, &q("ref", &rf))
        .await
        .expect("quote 3");
    assert_eq!(qt["last"]["id"], found["id"]);
    let un = M::more_post(
        &db,
        None,
        &ws,
        &json!({ "action": "undo", "id": found["id"] }),
    )
    .await
    .expect("undo");
    assert_eq!(un, json!({ "ok": true, "removed": added }));
    let n: i64 = sqlx::query_scalar("select count(*) from rows where table_id::text = $1")
        .bind(&table)
        .fetch_one(&db)
        .await
        .expect("n2");
    assert_eq!(n, 6);
    let un = M::more_post(
        &db,
        None,
        &ws,
        &json!({ "action": "undo", "id": found["id"] }),
    )
    .await
    .expect("undo 2");
    assert_eq!(un, json!({ "ok": true, "removed": 0 }));

    // A planned list: priced from its sources, and more pulled from them (the shared database here).
    sqlx::query("insert into list_plans (workspace_id, offer, table_id, market, sources, breakdown) values ($1::uuid, 'x', $2::uuid, $3, $4, $5)")
        .bind(&ws).bind(&table).bind(json!({ "mode": "few", "about": 800 })).bind(json!([{ "id": "database", "kind": "database", "unit_credits": 0.01, "status": "pulled", "pulled": 0 }]))
        .bind(json!({ "industries": ["Healthcare"], "locations": ["United States"] })).execute(&db).await.expect("plan");
    let qt = M::more_get(&db, &ws, &q("ref", &rf))
        .await
        .expect("quote 4");
    assert_eq!(qt["ok"], json!(true));
    assert!(qt["credits"].as_f64().expect("credits") > 0.);
    let more = M::find_more(&db, None, &ws, &rf, Some(3.))
        .await
        .expect("more from the plan");
    assert_eq!(more["added"], json!(3), "{more}");
    let src: Value =
        sqlx::query_scalar("select sources->0 from list_plans where table_id::text = $1")
            .bind(&table)
            .fetch_one(&db)
            .await
            .expect("source");
    assert_eq!(src["status"], json!("pulled"));
    assert_eq!(src["pulled"], json!(3));
    let sc = L::listscore_get(&db, None, &ws, &q("table_id", &table))
        .await
        .expect("score 3");
    assert_eq!(sc["parts"][4]["reason"], json!("Small market, signals on"));
}
