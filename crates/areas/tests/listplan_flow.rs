//! Plan a list end to end on a real database with demo look-ups (no providers) and the stand-in AI: make a plan, read
//! and pull sources, find missing websites, fit criteria → sample → rest, facts, people on two paths, and "Find more"
//! pulling from the plan's sources.
use gtm_areas::outbound::{Error, listplan as LP, liststeps as LS, more as M};
use serde_json::{Value, json};

fn said(r: Result<Value, Error>) -> String {
    match r {
        Err(Error::Say(m)) => m,
        other => panic!("expected a message, got {other:?}"),
    }
}
fn keys(v: &Value) -> Vec<&str> {
    v.as_object()
        .map(|o| o.keys().map(String::as_str).collect())
        .unwrap_or_default()
}

#[tokio::test]
async fn plan_a_list_on_demo_data() {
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

    // ---- Create: nothing to sell → the message; then a plan from the offer.
    assert_eq!(
        said(LP::create_plan(&db, None, &ws, true, &json!("  "), None, None).await),
        "Say what you sell, or pick an ICP"
    );
    let plan = LP::create_plan(
        &db,
        None,
        &ws,
        true,
        &json!("Contract management software for law firms"),
        None,
        None,
    )
    .await
    .expect("plan");
    assert_eq!(
        keys(&plan),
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
    assert_eq!(
        keys(&plan["shared"]),
        ["market", "senders", "suggested", "benchmark"]
    );
    let id = plan["id"].as_str().expect("id").to_string();
    assert_eq!(plan["table_id"], Value::Null);
    let sources = plan["sources"].as_array().expect("sources");
    assert!(sources.len() >= 2, "{plan}");
    assert_eq!(sources.last().expect("db")["id"], "database");
    assert!(
        sources.iter().all(|s| s.get("shared").is_some()),
        "labelled on read"
    );
    let dir = sources
        .iter()
        .find(|s| s["kind"] == "directory")
        .expect("a directory")["id"]
        .clone();

    // ---- The list of plans.
    let list = LP::list_plans(&db, &ws).await.expect("list");
    assert_eq!(list.len(), 1);
    assert_eq!(
        keys(&list[0]),
        [
            "id",
            "offer",
            "niche",
            "mode",
            "about",
            "table_id",
            "created_at",
            "rows"
        ]
    );

    // ---- Add a page by hand: before the shared databases; a bad link and a repeat say so.
    assert_eq!(
        said(LP::add_source(&db, &ws, &id, &json!("d.org"), &Value::Null).await),
        "Paste the page's full link, starting with https://"
    );
    let p = LP::add_source(
        &db,
        &ws,
        &id,
        &json!("https://www.lawdir.org/members"),
        &Value::Null,
    )
    .await
    .expect("add");
    let added = p["sources"]
        .as_array()
        .expect("s")
        .iter()
        .find(|s| s["url"] == "https://www.lawdir.org/members")
        .expect("added")
        .clone();
    assert_eq!(added["name"], "lawdir.org");
    assert_eq!(added["why"], "Added by you");
    assert_eq!(
        said(
            LP::add_source(
                &db,
                &ws,
                &id,
                &json!("https://www.lawdir.org/members"),
                &Value::Null
            )
            .await
        ),
        "That page is already in the plan"
    );
    assert_eq!(
        said(
            LP::add_source(
                &db,
                &ws,
                "00000000-0000-0000-0000-000000000000",
                &json!("https://x.org/a"),
                &Value::Null
            )
            .await
        ),
        "That plan isn't here"
    );

    // ---- Preview a directory: a sample and a count; the shared database has none.
    let p = LP::preview_source(&db, None, &ws, &id, &dir)
        .await
        .expect("preview");
    let s = p["sources"]
        .as_array()
        .expect("s")
        .iter()
        .find(|s| s["id"] == dir)
        .expect("dir")
        .clone();
    assert_eq!(s["status"], "previewed", "{s}");
    assert_eq!(s["preview"].as_array().map(Vec::len), Some(5));
    assert_eq!(s["est"], 36);
    assert!(
        s.get("page1").is_none(),
        "the first page stays on the server"
    );
    assert_eq!(
        said(LP::preview_source(&db, None, &ws, &id, &json!("database")).await),
        "Only directory pages have a preview"
    );
    assert_eq!(
        said(LP::preview_source(&db, None, &ws, &id, &json!("nope")).await),
        "That source isn't in the plan"
    );

    // ---- Steps before a table.
    assert_eq!(
        said(LS::score_sample(&db, &ws, &id).await),
        "Pull a source first"
    );
    assert_eq!(
        said(LP::find_missing_domains(&db, &ws, &id).await),
        "Pull a source first"
    );
    let st = LS::plan_steps(&db, &ws, &id).await.expect("steps");
    assert_eq!(st, json!({ "fit": null, "facts": null, "people": null }));

    // ---- Pull the directory (2 pages; the first from the preview) and the shared database.
    let r = LP::pull_source(
        &db,
        None,
        &ws,
        &id,
        &dir,
        &LP::Gather {
            pages: json!(2),
            ..Default::default()
        },
    )
    .await
    .expect("pull");
    assert_eq!(keys(&r), ["plan", "added", "found", "table_id"]);
    let table = r["table_id"].as_str().expect("table").to_string();
    assert!(r["added"].as_i64().expect("added") > 0, "{r}");
    let s = r["plan"]["sources"]
        .as_array()
        .expect("s")
        .iter()
        .find(|s| s["id"] == dir)
        .expect("dir")
        .clone();
    assert_eq!(s["status"], "pulled");
    assert_eq!(s["pulls"], 1);
    assert_eq!(s["note"], "More pages left: pull again for the next ones");
    assert!(s["url"].as_str().expect("url").contains("page=3"), "{s}");
    let brief: Value = sqlx::query_scalar("select brief from tables where id::text = $1")
        .bind(&table)
        .fetch_one(&db)
        .await
        .expect("brief");
    assert_eq!(brief["dedupe_key"], "domain");
    assert_eq!(brief["plan_id"], json!(id));
    let r2 = LP::pull_source(
        &db,
        None,
        &ws,
        &id,
        &json!("database"),
        &LP::Gather {
            limit: json!(30),
            ..Default::default()
        },
    )
    .await
    .expect("pull db");
    assert_eq!(r2["table_id"], json!(table));
    assert!(r2["found"].as_i64().expect("found") > 0, "{r2}");
    let missing = LP::missing_domains(&db, &json!(table))
        .await
        .expect("missing");
    assert!(missing > 0, "demo directories list some without a website");

    // ---- Missing websites: the Domain column, run on those rows only.
    let d = LP::find_missing_domains(&db, &ws, &id)
        .await
        .expect("domains");
    assert_eq!(d["ran"], missing);
    assert!(d["key"].is_string());

    // ---- Fit: criteria (stand-in), edited, the sample, the rest.
    let c = LS::write_criteria(&db, &ws, true, &id)
        .await
        .expect("criteria");
    assert!(c.as_array().expect("c").len() >= 2);
    assert_eq!(
        said(LS::save_criteria(&db, &ws, &id, &json!([" ", ""])).await),
        "Keep at least one criterion"
    );
    let fit = LS::save_criteria(&db, &ws, &id, &json!("1. A law firm\n- In the US.\n"))
        .await
        .expect("save");
    assert_eq!(fit["criteria"], json!(["A law firm", "In the US."]));
    assert_eq!(fit["agreed"], true);
    let smp = LS::score_sample(&db, &ws, &id).await.expect("sample");
    assert_eq!(keys(&smp), ["ran", "key", "run_id"]);
    assert_eq!(smp["key"], "fit");
    let st = LS::plan_steps(&db, &ws, &id).await.expect("steps");
    assert_eq!(
        keys(&st["fit"]),
        ["criteria", "agreed", "key", "sample", "rest"]
    );
    assert_eq!(st["fit"]["sample"]["ran"], true);
    assert_eq!(st["fit"]["sample"]["size"], smp["ran"]);
    assert_eq!(
        keys(&st["fit"]["rest"]),
        [
            "done", "running", "keep", "unsure", "drop", "total", "left", "credits"
        ]
    );
    let col: Value =
        sqlx::query_scalar("select config from columns where table_id::text = $1 and key = 'fit'")
            .bind(&table)
            .fetch_one(&db)
            .await
            .expect("fit col");
    assert_eq!(col["plan_fit"], json!(id));
    assert!(
        col["question"]
            .as_str()
            .expect("q")
            .ends_with("(1) A law firm; (2) In the US."),
        "{col}"
    );
    // Changed criteria re-word the judge's question.
    LS::save_criteria(&db, &ws, &id, &json!(["A law firm", "Has a website"]))
        .await
        .expect("resave");
    let q: String = sqlx::query_scalar(
        "select config->>'question' from columns where table_id::text = $1 and key = 'fit'",
    )
    .bind(&table)
    .fetch_one(&db)
    .await
    .expect("q");
    assert!(q.ends_with("(2) Has a website."), "{q}");
    let rest = LS::score_rest(&db, &ws, &id).await.expect("rest");
    assert_eq!(rest["key"], "fit");

    // ---- Facts: suggested (stand-in), one added as a column.
    let facts = LS::suggest_facts(&db, &ws, true, &id).await.expect("facts");
    let f0 = facts[0].clone();
    assert_eq!(keys(&f0)[..4], ["id", "name", "kind", "question"]);
    assert_eq!(
        said(LS::add_fact(&db, &ws, &id, &json!("nope")).await),
        "That fact isn't in the plan"
    );
    let af = LS::add_fact(&db, &ws, &id, &f0["id"])
        .await
        .expect("add fact");
    assert_eq!(keys(&af), ["key", "ran", "run_id"]);
    let st = LS::plan_steps(&db, &ws, &id).await.expect("steps");
    let fs = st["facts"].as_array().expect("facts");
    assert_eq!(fs[0]["key"], af["key"]);
    assert_eq!(
        keys(&fs[0]),
        [
            "id", "name", "kind", "question", "key", "rows", "credits", "filled", "running", "done"
        ]
    );
    // Suggesting again keeps the added fact and its column.
    LS::suggest_facts(&db, &ws, true, &id).await.expect("again");
    let st = LS::plan_steps(&db, &ws, &id).await.expect("steps");
    assert_eq!(st["facts"][0]["key"], af["key"]);

    // ---- People: two paths; reruns reuse the columns.
    let st0 = LS::plan_steps(&db, &ws, &id).await.expect("steps");
    assert_eq!(st0["people"]["ran"], false);
    let pp = LS::find_people(&db, &ws, &id, None).await.expect("people");
    assert_eq!(keys(&pp), ["ran", "linkedin", "site", "run_id", "keys"]);
    assert_eq!(
        keys(&pp["keys"]),
        ["path", "dm", "email", "site", "site_email", "greeting"]
    );
    let n_cols: i64 = sqlx::query_scalar("select count(*) from columns where table_id::text = $1")
        .bind(&table)
        .fetch_one(&db)
        .await
        .expect("n");
    let pp2 = LS::find_people(&db, &ws, &id, Some(true))
        .await
        .expect("people 2");
    assert_eq!(pp2["keys"], pp["keys"]);
    let n_cols2: i64 = sqlx::query_scalar("select count(*) from columns where table_id::text = $1")
        .bind(&table)
        .fetch_one(&db)
        .await
        .expect("n");
    assert_eq!(n_cols, n_cols2, "columns reused");
    let generic: bool = sqlx::query_scalar("select config->'steps' @> '[{\"input\":{\"shape\":\"generic\"}}]' from columns where table_id::text = $1 and key = $2")
        .bind(&table)
        .bind(pp["keys"]["site_email"].as_str().expect("k"))
        .fetch_one(&db)
        .await
        .expect("g");
    assert!(generic, "the generic inbox step was switched on");
    let st = LS::plan_steps(&db, &ws, &id).await.expect("steps");
    assert_eq!(st["people"]["ran"], true);
    assert_eq!(st["people"]["generic"], true);
    for k in [
        "from_linkedin",
        "from_site",
        "generic_found",
        "found",
        "routed",
        "off",
        "running",
        "none",
    ] {
        assert!(st["people"][k].is_number(), "{k}: {}", st["people"]);
    }

    // ---- Find more on a segment of the plan's table pulls from the plan's sources.
    let view: String = sqlx::query_scalar("insert into table_views (table_id, name, spec) values ($1::uuid, 'All', '{}') returning id::text")
        .bind(&table)
        .fetch_one(&db)
        .await
        .expect("view");
    let rf = format!("view:{view}");
    let before = gtm_areas::outbound::tbl::row_count(&db, &table)
        .await
        .expect("n");
    let more = M::find_more(&db, None, &ws, &rf, Some(5.))
        .await
        .expect("more");
    assert_eq!(more["added"], 5, "{more}");
    assert_eq!(
        gtm_areas::outbound::tbl::row_count(&db, &table)
            .await
            .expect("n"),
        before + 5
    );
    let pl: Value =
        sqlx::query_scalar("select plan_id::text from outbound_more where id::text = $1")
            .bind(more["id"].as_str().expect("id"))
            .fetch_one(&db)
            .await
            .map(|x: String| json!(x))
            .expect("plan id");
    assert_eq!(pl, json!(id));
    let un = M::more_post(
        &db,
        None,
        &ws,
        &json!({ "action": "undo", "id": more["id"] }),
    )
    .await
    .expect("undo");
    assert_eq!(un["removed"], 5, "{un}");

    // ---- A plan started from a table fills that table and renames an untitled one.
    let t2 = gtm_engine::tables::create_table(&db, &ws, "Untitled table", "company")
        .await
        .expect("t2")
        .to_string();
    let p2 = LP::create_plan(
        &db,
        None,
        &ws,
        true,
        &json!("Patient scheduling for dental clinics"),
        None,
        Some(&t2),
    )
    .await
    .expect("plan 2");
    assert_eq!(p2["table_id"], json!(t2));
    assert!(p2["breakdown"]["local"].as_bool().expect("local"));
    assert!(
        p2["sources"]
            .as_array()
            .expect("s")
            .iter()
            .any(|s| s["kind"] == "maps")
    );
    let name: String = sqlx::query_scalar("select name from tables where id::text = $1")
        .bind(&t2)
        .fetch_one(&db)
        .await
        .expect("name");
    assert!(name.starts_with("List · "), "{name}");
    assert_eq!(
        said(
            LP::create_plan(
                &db,
                None,
                &ws,
                true,
                &json!("x"),
                None,
                Some("00000000-0000-0000-0000-000000000000")
            )
            .await
        ),
        "Unknown table"
    );
}
