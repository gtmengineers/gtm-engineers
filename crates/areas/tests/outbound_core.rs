//! Outbound's core end to end on mock data, after Node's `pipeline/e2e-outbound.ts`: setup (ICP, Instantly, customers,
//! never-contact), three recommended plays set up with no questions and tested on 10, Home's "test finished", publish,
//! a live cold run that never reaches customers or never-contact, the Review inbox (skip, approve to Instantly, the
//! campaign remembered), Home, Results and a record page; nothing customer-facing names a cost or supplier.
use gtm_areas::outbound::{self as O, settings as S, views as V};
use gtm_areas::plays::{engine as P, engine::BoxFut, engine::Destinations};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};

struct Quiet;
impl Destinations for Quiet {
    fn slack<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: &'a str,
    ) -> BoxFut<'a, Result<String, String>> {
        Box::pin(async { Ok("Posted".into()) })
    }
    fn crm<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        p: Vec<Value>,
    ) -> BoxFut<'a, Result<String, String>> {
        Box::pin(async move { Ok(format!("{} added", p.len())) })
    }
    fn webhook<'a>(&'a self, _: &'a str, _: Value) -> BoxFut<'a, Result<String, String>> {
        Box::pin(async { Ok("Sent".into()) })
    }
}

/// Runs the mock cell worker until the play run behind `run` is done.
async fn finish(db: &sqlx::PgPool, run: &str) {
    let d = db.clone();
    let hook: gtm_engine::executor::OnFinish = Arc::new(move |db, t| {
        Box::pin(async move { P::finish_play_run(&db, &Quiet, &t).await.ok().flatten() })
    });
    // The AI writer is connected (Node's e2e connects it in setup), so first lines are written, not held.
    let mut e = gtm_engine::executor::Engine::mock(d.clone()).with_finish(hook);
    e.writer_connected = true;
    let runner = gtm_jobs::Runner::new(d.clone(), e.tasks(), 16, "outbound-test");
    let stop = runner.stopper();
    let h = tokio::spawn(async move { runner.run().await });
    let done = tokio::time::timeout(Duration::from_secs(120), async {
        loop {
            let s: String = sqlx::query_scalar("select status from play_runs where id::text = $1")
                .bind(run)
                .fetch_one(&d)
                .await
                .expect("status");
            if s != "running" {
                return s;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await;
    stop();
    h.await.expect("join").expect("runner");
    assert_eq!(done.expect("play run finished"), "done");
}

/// Node's LEAK check: no prices, suppliers or gateways in what the customer sees.
fn no_leak(what: &str, x: &Value) {
    let re = regex::Regex::new(
        r"(?i)\$\d|treg|apollo|credit|cost\b|price|supplier|we provide|managed|nango|exa\b|jev",
    )
    .expect("re");
    let text = x.to_string();
    assert!(
        re.find(&text).is_none(),
        "{what} leaks {:?}",
        re.find(&text).map(|m| m.as_str())
    );
}

#[tokio::test]
async fn outbound_end_to_end() {
    O::force_mock();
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

    // A1–A3: who they sell to, Instantly connected, customers from the CRM and a never-contact entry.
    S::save_icp(&db, &ws, &json!({ "offer": "Contract management software", "industries": ["Software", "Professional services"], "employees_min": 10, "employees_max": 200,
        "countries": ["United States"], "titles": ["Head of Operations", "Legal Counsel"], "never": ["Competitors", "Existing customers"] }))
    .await
    .expect("icp");
    S::set_connection(&db, &ws, "claude", true)
        .await
        .expect("claude");
    S::set_connection(&db, &ws, "instantly", true)
        .await
        .expect("instantly");
    let rows: Vec<Value> = (0..6)
        .map(|i| json!({ "Company": format!("Customer {i}"), "Website": format!("https://www.customer{i}.com"), "Email": format!("ops{i}@customer{i}.com"), "Name": format!("Pat Lee{i}") }))
        .collect();
    let imp = S::import_customers(&db, &ws, &rows)
        .await
        .expect("customers");
    assert_eq!(
        (imp["companies"].as_i64(), imp["people"].as_i64()),
        (Some(6), Some(6)),
        "{imp}"
    );
    S::add_do_not_contact(&db, &ws, &[json!("rival.com")])
        .await
        .expect("dnc");

    // A4: three plays picked for them, each set up with no questions and tested on 10.
    let rec = S::recommend_plays(&db, &ws).await.expect("recommend");
    assert_eq!(
        rec.iter()
            .map(|r| r["template"].as_str().unwrap_or(""))
            .collect::<Vec<_>>(),
        ["tam", "hiring", "champions"]
    );
    let mut ids = vec![];
    for r in &rec {
        let t = r["template"].as_str().expect("t");
        let answers = S::auto_answers(&db, &ws, t).await.expect("answers");
        let p = P::create_play(&db, &ws, t, None, &answers)
            .await
            .expect("create");
        assert!(
            P::next_question(&p).is_none(),
            "{t} still asks {:?}",
            P::next_question(&p)
        );
        if t != "champions" {
            assert_eq!(p["inputs"]["industry"], "Software or Professional services");
        }
        let id = p["id"].as_str().expect("id").to_owned();
        O::agent::create_play_thread(&db, &ws, &id, None)
            .await
            .expect("thread");
        let run = P::start_run(&db, &id, true, "test", None)
            .await
            .expect("test run");
        finish(&db, run["run_id"].as_str().expect("run")).await;
        ids.push(id);
    }
    let sum1 = V::summary(&db, &ws).await.expect("summary");
    let tested = sum1["needs"]
        .as_array()
        .expect("needs")
        .iter()
        .filter(|n| n["text"].as_str().unwrap_or("").contains("test finished"))
        .count();
    assert_eq!(tested, 3, "{}", sum1["needs"]);

    // A5: publish; a live run of the cold play never reaches customers or never-contact.
    for id in &ids {
        P::publish_play(&db, id, Some("First version"))
            .await
            .expect("publish");
    }
    let tam = P::start_run(&db, &ids[0], false, "manual", None)
        .await
        .expect("live run");
    finish(&db, tam["run_id"].as_str().expect("run")).await;
    let blocked = S::excluded_domains(&db, &ws).await.expect("blocked");
    let domains: Vec<Option<String>> =
        sqlx::query_scalar("select lower(data->>'domain') from rows where table_id::text = $1")
            .bind(tam["table_id"].as_str())
            .fetch_all(&db)
            .await
            .expect("domains");
    assert!(!domains.is_empty() && domains.iter().flatten().all(|d| !blocked.contains(d)));

    // Review inbox: every play's messages in one place, with why each person is here.
    let inbox = V::review_inbox(&db, &ws).await.expect("inbox");
    let groups = inbox["groups"].as_array().expect("groups").clone();
    assert!(inbox["count"].as_u64().unwrap_or(0) > 0, "{inbox}");
    assert!(groups.iter().all(|g| g["connected"] == true
        && g["app"] == "instantly"
        && g["app_name"] == "Instantly"));
    assert!(
        groups
            .iter()
            .flat_map(|g| g["rows"].as_array().cloned().unwrap_or_default())
            .all(|r| r["email"].is_string() && r["first_line"].is_string())
    );
    no_leak("review inbox", &inbox);
    let g = &groups[0];
    let grow = g["rows"].as_array().expect("rows");
    V::skip(
        &db,
        grow[0]["row_id"].as_str().expect("row"),
        Some("Not this person"),
    )
    .await
    .expect("skip");
    let picked: Vec<Value> = grow[1..]
        .iter()
        .map(|r| json!({ "row_id": r["row_id"], "first_line": r["first_line"] }))
        .collect();
    let camp = g["campaigns"][0].clone();
    assert_eq!(camp["name"], "Q4 outbound");
    let sent = V::approve(
        &db,
        &ws,
        g["table_id"].as_str().expect("t"),
        "instantly",
        &camp,
        &picked,
    )
    .await
    .expect("approve");
    let n_sent = sent["sent"].as_i64().expect("sent");
    assert!(n_sent > 0, "{sent}");
    assert_eq!(sent["campaign_active"], true);
    let inbox2 = V::review_inbox(&db, &ws).await.expect("inbox");
    assert!(
        !inbox2["groups"]
            .as_array()
            .expect("g")
            .iter()
            .any(|x| x["table_id"] == g["table_id"])
    );
    let spec: Value = sqlx::query_scalar("select live_spec from plays where id = (select play_id from play_runs where table_id::text = $1)")
        .bind(g["table_id"].as_str())
        .fetch_one(&db)
        .await
        .expect("spec");
    let seq = spec["destinations"]
        .as_array()
        .expect("d")
        .iter()
        .find(|d| d["type"] == "sequencer")
        .expect("seq")
        .clone();
    assert_eq!(seq["config"]["campaign_id"], camp["id"]);
    // Sending the same rows again: nothing new.
    let again = V::approve(
        &db,
        &ws,
        g["table_id"].as_str().expect("t"),
        "instantly",
        &camp,
        &picked,
    )
    .await;
    assert!(again.is_err());

    // Home, Results, a record page.
    let sum3 = V::summary(&db, &ws).await.expect("summary");
    assert_eq!(sum3["week"]["sent"].as_i64(), Some(n_sent));
    assert!(
        sum3["week"]["accounts"].as_i64().unwrap_or(0) > 0,
        "{}",
        sum3["week"]
    );
    assert_eq!(sum3["review"], inbox2["count"]);
    no_leak("home", &sum3);
    let res = V::results(&db, &ws).await.expect("results");
    assert_eq!(res["total"].as_i64(), Some(n_sent));
    assert_eq!(res["weeks"].as_array().map(Vec::len), Some(8));
    assert_eq!(res["weeks"][7]["sent"].as_i64(), Some(n_sent));
    no_leak("results", &res);
    let acct: String = sqlx::query_scalar("select id::text from entities where workspace_id::text = $1 and kind = 'company' and attrs ? 'last_play' limit 1")
        .bind(&ws)
        .fetch_one(&db)
        .await
        .expect("acct");
    let page = V::record_page(&db, &ws, &acct)
        .await
        .expect("page")
        .expect("found");
    assert!(!page["timeline"].as_array().expect("tl").is_empty());
    no_leak("record page", &page);
    assert!(
        V::record_page(&db, &ws, "00000000-0000-0000-0000-000000000000")
            .await
            .expect("page")
            .is_none()
    );
}

#[tokio::test]
async fn settings_icps_offer_contexts() {
    O::force_mock();
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let ws: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");

    // ICPs: one is made from settings; a second can't be archived away below one.
    S::save_icp(&db, &ws, &json!({ "industries": ["Software"], "titles": ["Head of Operations"], "countries": ["United States"] })).await.expect("icp");
    let icps = O::icps::list_icps(&db, &ws, true).await.expect("icps");
    assert_eq!(icps.len(), 1);
    let id = icps[0]["id"].as_str().expect("id").to_owned();
    assert_eq!(
        O::icps::archive_icp(&db, &ws, &id, true)
            .await
            .expect_err("refused")
            .to_string(),
        "Keep at least one ICP"
    );
    assert_eq!(
        O::icps::save_icp_row(&db, &ws, &json!({ "name": " " }))
            .await
            .expect_err("refused")
            .to_string(),
        "Name the ICP"
    );
    let two = O::icps::save_icp_row(&db, &ws, &json!({ "name": "Clinics", "fields": { "industries": ["Healthcare"], "employees_min": 11, "employees_max": 50 } })).await.expect("save");
    assert_eq!(two["name"], "Clinics");
    let segs = O::icps::suggest_segments(&db, &ws, two["id"].as_str().expect("id"))
        .await
        .expect("segments");
    assert!(
        segs["segments"].as_array().is_some_and(|s| !s.is_empty()),
        "{segs}"
    );

    // Offer and proof: the same checks and messages as Node.
    let e = O::offer::save_offer(&db, &ws, &json!({ "type": "front_end", "promise": "" }))
        .await
        .expect_err("refused");
    assert_eq!(
        e.to_string(),
        "Write the promise: the outcome in the buyer's words"
    );
    let e = O::offer::save_offer(
        &db,
        &ws,
        &json!({ "type": "front_end", "promise": "Cut review time — fast" }),
    )
    .await
    .expect_err("refused");
    assert_eq!(e.to_string(), "No em or en dashes in the promise");
    let o = O::offer::save_offer(
        &db,
        &ws,
        &json!({ "type": "front_end", "promise": "Contracts signed in two days", "answers": {} }),
    )
    .await
    .expect("offer");
    assert_eq!(
        O::offer::list_offers(&db, &ws).await.expect("offers").len(),
        1
    );
    O::offer::delete_offer(&db, &ws, o["id"].as_str().expect("id"))
        .await
        .expect("delete");
    let e = O::offer::save_proof(&db, &ws, &json!({ "client": "", "result": "" }))
        .await
        .expect_err("refused");
    assert_eq!(e.to_string(), "Add the client and the result");
    let promises = O::offer::suggest_promises(&db, &ws, "front_end")
        .await
        .expect("promises");
    assert!(!promises.is_empty());

    // AI context: save, the ICP generator on the stand-in writer, use in a table.
    assert_eq!(
        O::contexts::save_context(&db, &ws, &json!({ "title": "" }), "you")
            .await
            .expect_err("refused")
            .to_string(),
        "Give it a title"
    );
    assert_eq!(
        O::contexts::save_context(
            &db,
            &ws,
            &json!({ "title": "x", "icon": "not an emoji", "body": "b" }),
            "you"
        )
        .await
        .expect_err("refused")
        .to_string(),
        "Icon: an emoji or an https:// link"
    );
    let c = O::contexts::save_context(
        &db,
        &ws,
        &json!({ "title": "Fernway", "icon": "🌐", "body": "We sell contract software." }),
        "you",
    )
    .await
    .expect("ctx");
    assert_eq!(c["source"], "manual");
    let q = O::contexts::icp_questions(
        &db,
        &ws,
        &json!({ "description": "Contract software for legal teams" }),
    )
    .await
    .expect("questions");
    assert_eq!(q["questions"].as_array().map(Vec::len), Some(5));
    assert_eq!(q["questions"][0]["id"], "q1");
    let g = O::contexts::icp_generate(&db, &ws, &json!({ "website": "https://www.fernway.io/about", "answers": [{ "question": "Which industries buy most today?", "answer": "Software, Healthcare" }, { "question": "How big are the companies that buy most?", "answer": "11–50, 51–200" }] }))
        .await
        .expect("generate");
    // Node's stand-in reads the buyer from the first question that mentions "buy": here the industries one.
    assert_eq!(g["title"], "Software · Software");
    assert_eq!(g["fields"]["employees_min"], 11);
    assert_eq!(g["fields"]["employees_max"], 200);
    assert!(
        g["body"]
            .as_str()
            .unwrap_or("")
            .contains("Work Fernway takes off their plate")
    );
    let saved = O::contexts::icp_save(&db, &ws, &g, "you")
        .await
        .expect("icp save");
    assert!(saved["icp_id"].is_string());
    let table = gtm_engine::tables::create_table(&db, &ws, "Clinics", "company")
        .await
        .expect("t")
        .to_string();
    let used = O::contexts::use_in_table(&db, &ws, c["id"].as_str().expect("id"), &table)
        .await
        .expect("use");
    assert_eq!(
        (used["column"].as_str(), used["credits_per_row"].as_f64()),
        (Some("fit_fernway"), Some(0.05))
    );
    let col = gtm_engine::tables::get_columns(&db, &table)
        .await
        .expect("cols")
        .into_iter()
        .find(|c| c.key == "fit_fernway")
        .expect("col");
    assert_eq!(
        (
            col.kind.as_str(),
            col.name.as_str(),
            col.config["context"]["profile"].as_str()
        ),
        ("judge", "Fit · Fernway", Some("We sell contract software."))
    );
    assert_eq!(
        O::contexts::use_in_table(&db, &ws, c["id"].as_str().expect("id"), &table)
            .await
            .expect("again")["column"],
        "fit_fernway_2"
    );
    assert_eq!(
        O::contexts::delete_context(&db, &ws, c["id"].as_str().expect("id"))
            .await
            .expect("delete"),
        json!({ "ok": true })
    );

    // Shared figures: sharing on by default, off deletes this workspace's records.
    assert!(O::shared::sharing(&db, &ws).await.expect("sharing"));
    assert_eq!(
        O::shared::set_sharing(&db, &ws, false).await.expect("off"),
        json!({ "shared": false, "sources": 0, "markets": 0 })
    );
    assert!(!O::shared::sharing(&db, &ws).await.expect("sharing"));

    // Cards: thresholds keep the defaults for what's left out.
    let t = O::rules::save_thresholds(&db, &ws, &json!({ "bounce_stop": 0.2, "nope": 1 }))
        .await
        .expect("thresholds");
    assert_eq!(t["bounce_stop"], 0.2);
    assert_eq!(t["bounce_warn"], 0.03);
    assert!(t.get("nope").is_none());
}
