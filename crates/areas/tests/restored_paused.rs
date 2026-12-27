//! After a restore, something can't be held: the app opens, nothing goes out, the rest is held all the same, and Try
//! again finishes it. Its own file: the pause is for the whole process.
use gtm_areas::restored;
use gtm_db::{effects, paused};
use serde_json::json;
use sqlx::PgPool;

async fn one(db: &PgPool, sql: &str) -> String {
    sqlx::query_scalar::<_, Option<String>>(sql)
        .fetch_one(db)
        .await
        .unwrap_or_else(|e| panic!("{sql}: {e}"))
        .unwrap_or_default()
}
async fn run(db: &PgPool, sql: &str) {
    sqlx::raw_sql(sql).execute(db).await.expect(sql);
}

#[tokio::test]
async fn one_kind_or_every_kind_fails_then_try_again_works() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        assert!(
            std::env::var_os("PG_BIN").is_none(),
            "Postgres didn't start"
        );
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let co = one(
        &db,
        "insert into workspaces (name) values ('Fernway') returning id::text",
    )
    .await;
    run(&db, &format!(
        "insert into ad_writes (company_id, platform, kind, payload, requested_by) values ('{co}', 'meta', 'set_status', '{{}}', 'ana@fernway.io');
         insert into side_effects (key, company_id, what, state) values ('approval:x', '{co}', 'Email Pat', 'queued')")).await;
    let dir = std::env::temp_dir().join(format!("gtm-restored-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("note.json");
    let note = |id: &str| {
        std::fs::write(
            &file,
            json!({ "id": id, "made": "2026-12-01T09:00:00.000Z", "receipts": null }).to_string(),
        )
        .expect("note");
    };
    let send = |target: &'static str| {
        let (db, co) = (db.clone(), co.clone());
        async move {
            let key = effects::Key {
                company: co,
                kind: "test.send".into(),
                target: target.into(),
                revision: String::new(),
            };
            effects::claim(
                &db,
                &key,
                &effects::Who::approval(None, "x".to_owned()),
                "a send",
                &json!({}),
            )
            .await
        }
    };
    let cards = "select count(*)::text || ':' || coalesce(sum(jsonb_array_length(primary_action->'items')), 0)::text from needs_attention where action->>'kind' = 'restored'";

    // One kind's query fails: the others are held, and nothing goes out.
    note("2026-12-27T10:00:00Z");
    run(&db, "alter table ad_writes rename to ad_writes_away").await;
    assert!(!restored::open(&db, &file).await);
    assert!(paused::on() && file.exists());
    assert_eq!(
        one(&db, "select state from side_effects").await,
        "unknown",
        "the rest is held"
    );
    assert_eq!(one(&db, cards).await, "1:1");
    let e = send("a").await.expect_err("refused").to_string();
    assert!(e.contains("Nothing is being sent yet"), "{e}");
    let waits = tokio::time::timeout(std::time::Duration::from_millis(200), paused::lifted()).await;
    assert!(waits.is_err(), "the worker waits");
    assert!(!restored::try_again(&db).await, "still broken");
    // Answered while it waits: not asked again.
    let card = one(
        &db,
        "select id from needs_attention where action->>'kind' = 'restored'",
    )
    .await;
    restored::answer(
        &db,
        &co,
        &card,
        "approval|approval:x",
        false,
        "Ana",
        chrono::Utc::now(),
    )
    .await
    .expect("answer");
    run(&db, "alter table ad_writes_away rename to ad_writes").await;
    assert!(restored::try_again(&db).await);
    assert!(!paused::on() && !file.exists());
    paused::lifted().await;
    assert_eq!(one(&db, "select status from ad_writes").await, "unknown");
    assert_eq!(
        one(&db, "select state from side_effects").await,
        "queued",
        "the answer stands"
    );
    assert_eq!(
        one(
            &db,
            "select grp from needs_attention where action->>'kind' = 'restored'"
        )
        .await,
        "needs",
        "one card, open again for the ad"
    );
    assert!(matches!(send("a").await, Ok(effects::Claim::Go(_))));

    // Every query fails.
    note("2026-12-27T11:00:00Z");
    run(&db, "alter table install_settings rename to settings_away").await;
    assert!(!restored::open(&db, &file).await);
    assert!(paused::on() && send("b").await.is_err());
    assert_eq!(
        one(&db, "select state from side_effects").await,
        "queued",
        "nothing half done"
    );
    run(&db, "alter table settings_away rename to install_settings").await;
    assert!(restored::try_again(&db).await);
    assert!(!paused::on());
    assert_eq!(one(&db, "select state from side_effects").await, "unknown");
    assert!(send("b").await.is_ok());
    let _ = std::fs::remove_dir_all(&dir);
}
