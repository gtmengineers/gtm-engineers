//! Node `pipeline/e2e-engagers.ts`: social engager plays on demo data and a real Postgres. A) helpers B) LinkedIn
//! engagers C) the next day takes nobody twice D) admin caps (people and cost a day, switched off) E) X engagers.
//! Not here: the fit / email / Review steps after the rows land (the plays tests cover a run's steps).

use gtm_areas::plays::{engagers as E, engine as P};
use serde_json::{Map, Value, json};

#[test]
fn helpers() {
    assert_eq!(
        E::account_of(
            "linkedin",
            "https://www.linkedin.com/company/acme-contracts/"
        ),
        ("company", "acme-contracts".into())
    );
    assert_eq!(
        E::account_of("linkedin", "https://linkedin.com/in/jane-doe?utm=x"),
        ("person", "jane-doe".into())
    );
    assert_eq!(
        E::account_of("x", "https://x.com/paulg"),
        ("person", "paulg".into())
    );
    assert_eq!(
        E::account_of("x", "@levelsio"),
        ("person", "levelsio".into())
    );
    assert!(E::works_at(
        "Head of Sales at Acme Contracts",
        "acme-contracts"
    ));
    assert!(E::works_at(
        "AE @ Acme Contracts | ex-Google",
        "acme-contracts"
    ));
    assert!(!E::works_at("COO at Kestrel Dental", "acme-contracts"));
    assert_eq!(
        E::split_headline("Head of Operations at Kestrel Dental | Ops nerd"),
        (
            Some("Head of Operations".into()),
            Some("Kestrel Dental".into())
        )
    );
    assert_eq!(E::split_headline("Founder"), (Some("Founder".into()), None));
    assert_eq!(E::display_name("acme-contracts"), "Acme Contracts");
    assert_eq!(
        E::norm_url(" http://linkedin.com/in/Jane-Doe/?trk=x "),
        "https://www.linkedin.com/in/jane-doe"
    );
    let row = E::to_row(
        "x",
        &json!({ "name": "Ana Ruiz", "headline": "COO at Beta", "profile_url": "https://x.com/ana", "kind": "reply", "text": "Same here",
            "website": "https://www.beta.example/about", "account": "@acmecontracts", "account_name": "Acmecontracts", "post": { "text": "On renewals", "url": "https://x.com/i/status/1" } }),
    );
    assert_eq!(row["domain"], "beta.example");
    assert_eq!(
        row["engaged"],
        "Replied to Acmecontracts' post: “On renewals”"
    );
    assert_eq!(
        (row["title"].as_str(), row["company"].as_str()),
        (Some("COO"), Some("Beta"))
    );
}

async fn play(
    db: &sqlx::PgPool,
    ws: &str,
    template: &str,
    name: Option<&str>,
    answers: Value,
) -> String {
    let p = P::create_play(db, ws, template, name, &Map::new())
        .await
        .expect("create");
    let id = p["id"].as_str().expect("id").to_owned();
    let (_, ready, _) = P::set_inputs(db, &id, answers.as_object().expect("o").clone())
        .await
        .expect("inputs");
    assert!(ready, "answers complete");
    id
}
async fn summary(db: &sqlx::PgPool, run: &Value) -> Value {
    sqlx::query_scalar("select summary from play_runs where id::text = $1")
        .bind(run["run_id"].as_str())
        .fetch_one(db)
        .await
        .expect("summary")
}
fn n(v: &Value) -> i64 {
    v.as_i64().unwrap_or(-1)
}

#[tokio::test]
async fn engager_plays() {
    gtm_areas::outbound::force_mock();
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let new_ws = |name: &'static str| {
        let db = db.clone();
        async move {
            sqlx::query_scalar::<_, String>(
                "insert into workspaces (name) values ($1) returning id::text",
            )
            .bind(name)
            .fetch_one(&db)
            .await
            .expect("ws")
        }
    };
    let ws = new_ws("Fernway").await;
    // Off until the admin switches them on, capped at $2 and 50 people a day. B and C get roomy caps; D tests caps.
    assert_eq!(
        E::get_caps(&db, &ws).await.expect("caps"),
        E::DEFAULT_CAPS,
        "engagers start switched off"
    );
    let off = P::start_run(&db, &play(&db, &ws, "linkedin_engagers", Some("Off"), json!({ "accounts": "https://www.linkedin.com/company/acme-contracts/", "engaged": "Comments and reactions", "personas": ["COO"], "slack": "No Slack", "send": "Instantly" })).await, true, "test", None)
        .await
        .expect("off run");
    assert_eq!(off["records"], 0);
    assert!(
        summary(&db, &off).await["note"]
            .as_str()
            .unwrap_or("")
            .contains("switched off")
    );
    E::set_caps(
        &db,
        &ws,
        Some(true),
        Some(200.),
        Some(10.),
        None,
        "owner@test",
    )
    .await
    .expect("set caps");

    // ---- B) LinkedIn engagers
    let watch = [
        "https://www.linkedin.com/company/acme-contracts/",
        "https://www.linkedin.com/in/jane-doe/",
        "https://www.linkedin.com/company/contractly/",
    ];
    let answers = json!({ "accounts": watch.join("\n"), "engaged": "Comments and reactions", "personas": ["Head of Operations", "COO"], "slack": "No Slack", "send": "Instantly" });
    let id = play(&db, &ws, "linkedin_engagers", None, answers).await;
    let draft = P::get_play(&db, &id).await.expect("play");
    assert_eq!(draft["spec"]["source"]["type"], "engagers");
    assert_eq!(draft["spec"]["source"]["accounts"], json!(watch));
    assert_eq!(
        draft["trigger"],
        json!({ "type": "schedule", "every": "daily" })
    );
    let test = P::start_run(&db, &id, true, "test", None)
        .await
        .expect("test run");
    assert!(
        n(&test["records"]) > 0 && n(&test["records"]) <= 10,
        "{test}"
    );
    let marked: i64 =
        sqlx::query_scalar("select count(*) from engager_seen where workspace_id::text = $1")
            .bind(&ws)
            .fetch_one(&db)
            .await
            .expect("seen");
    assert_eq!(marked, 0, "a test marks nobody as taken");

    P::publish_play(&db, &id, None).await.expect("publish");
    let run1 = P::start_run(&db, &id, false, "schedule", None)
        .await
        .expect("run 1");
    let st = summary(&db, &run1).await["source"].clone();
    assert_eq!(st["accounts"], 3);
    assert!(
        n(&st["posts"]) >= 3 && n(&st["engagers"]) > n(&st["net_new"]),
        "{st}"
    );
    let rows: Vec<Value> = sqlx::query_scalar("select data from rows where table_id::text = $1")
        .bind(run1["table_id"].as_str())
        .fetch_all(&db)
        .await
        .expect("rows");
    assert_eq!(rows.len() as i64, n(&run1["records"]));
    assert!(rows.iter().all(|r| {
        r["linkedin"]
            .as_str()
            .unwrap_or("")
            .contains("linkedin.com/in/")
            && ["Commented on ", "Reacted to "]
                .iter()
                .any(|p| r["engaged"].as_str().unwrap_or("").starts_with(p))
    }));
    let people: std::collections::HashSet<&str> = rows
        .iter()
        .map(|r| r["linkedin"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(people.len(), rows.len(), "each person once");

    // ---- C) the next day: nobody twice, posts read once
    let run2 = P::start_run(&db, &id, false, "schedule", None)
        .await
        .expect("run 2");
    assert_eq!(run2["records"], 0, "same posts, same people: nothing new");
    assert_eq!(
        summary(&db, &run2).await["source"]["posts"],
        0,
        "posts already read are skipped"
    );
    let id2 = play(&db, &ws, "linkedin_engagers", Some("Engagers 2"), json!({ "accounts": "https://www.linkedin.com/company/acme-contracts/", "engaged": "Comments and reactions", "personas": ["COO"], "slack": "No Slack", "send": "Instantly" })).await;
    P::publish_play(&db, &id2, None).await.expect("publish 2");
    let run3 = P::start_run(&db, &id2, false, "schedule", None)
        .await
        .expect("run 3");
    assert_eq!(
        run3["records"], 0,
        "everyone there was already taken by the first play"
    );

    // ---- D) admin caps
    let (people, usd) = E::usage_today(&db, &ws).await.expect("usage");
    assert_eq!(people, n(&run1["records"]));
    assert!(usd > 0.);
    let ws2 = new_ws("Capped Co").await;
    E::set_caps(&db, &ws2, Some(true), Some(7.), None, None, "owner@test")
        .await
        .expect("caps 2");
    let cp = play(&db, &ws2, "linkedin_engagers", None, json!({ "accounts": watch.join("\n"), "engaged": "Comments and reactions", "personas": ["COO"], "slack": "No Slack", "send": "Instantly" })).await;
    P::publish_play(&db, &cp, None).await.expect("publish c");
    let c1 = P::start_run(&db, &cp, false, "schedule", None)
        .await
        .expect("c1");
    assert_eq!(c1["records"], 7);
    let note = summary(&db, &c1).await["note"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    assert!(
        regex::Regex::new(r"^7 new people taken; \d+ more wait for tomorrow \(daily cap\)$")
            .expect("test")
            .is_match(&note),
        "{note}"
    );
    let c2 = P::start_run(&db, &cp, false, "manual", None)
        .await
        .expect("c2");
    assert_eq!(c2["records"], 0);
    assert!(
        summary(&db, &c2).await["note"]
            .as_str()
            .unwrap_or("")
            .contains("Today's cap reached: 7 new people")
    );
    // Cost cap: $0.30 a day with a worst case of ~$0.06 a person → at most 4 people after reading posts.
    let ws3 = new_ws("Thrifty Co").await;
    E::set_caps(&db, &ws3, Some(true), None, Some(0.3), None, "owner@test")
        .await
        .expect("caps 3");
    let tp = play(&db, &ws3, "linkedin_engagers", None, json!({ "accounts": watch.join("\n"), "engaged": "Comments and reactions", "personas": ["COO"], "slack": "No Slack", "send": "Instantly" })).await;
    P::publish_play(&db, &tp, None).await.expect("publish t");
    let t1 = P::start_run(&db, &tp, false, "schedule", None)
        .await
        .expect("t1");
    assert!(n(&t1["records"]) >= 1 && n(&t1["records"]) <= 4, "{t1}");
    let (_, spent) = E::usage_today(&db, &ws3).await.expect("usage 3");
    assert!(spent <= 0.3, "spent {spent}");
    E::set_caps(&db, &ws3, Some(false), None, None, None, "owner@test")
        .await
        .expect("off");
    let t2 = P::start_run(&db, &tp, false, "manual", None)
        .await
        .expect("t2");
    assert_eq!(t2["records"], 0);
    assert!(
        summary(&db, &t2).await["note"]
            .as_str()
            .unwrap_or("")
            .contains("switched off")
    );

    // ---- E) X engagers
    let xp = play(&db, &ws, "x_engagers", None, json!({ "accounts": "@acmecontracts\nhttps://x.com/contractly", "personas": ["COO"], "slack": "No Slack", "send": "Instantly" })).await;
    let xd = P::get_play(&db, &xp).await.expect("x play");
    assert_eq!(xd["spec"]["source"]["platform"], "x");
    assert_eq!(xd["spec"]["source"]["kinds"], json!(["reply"]));
    P::publish_play(&db, &xp, None).await.expect("publish x");
    let xr = P::start_run(&db, &xp, false, "schedule", None)
        .await
        .expect("x run");
    let xrows: Vec<Value> = sqlx::query_scalar("select data from rows where table_id::text = $1")
        .bind(xr["table_id"].as_str())
        .fetch_all(&db)
        .await
        .expect("x rows");
    assert!(!xrows.is_empty());
    assert!(
        xrows
            .iter()
            .all(|r| r["x_profile"].as_str().unwrap_or("").contains("x.com/")
                && r["engaged"]
                    .as_str()
                    .unwrap_or("")
                    .starts_with("Replied to ")
                && r["domain"].is_string()),
        "{:?}",
        xrows.first()
    );
}
