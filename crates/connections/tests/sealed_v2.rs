//! Sealed secrets v2 on a real database (security plan item 15): a value saved before (v1 or plain text) opens and is
//! written back as v2 the first time it's read; a v2 value copied to another company or another name doesn't open.
use gtm_connections::keys::{self, secrets};

#[tokio::test]
async fn old_values_resealed_and_moved_values_refused() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let ws = |name: &'static str| {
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
    let (a, b) = (ws("A").await, ws("B").await);
    let row = |co: String, name: &'static str| {
        let db = db.clone();
        async move {
            sqlx::query_scalar::<_, String>(
                "select value from client_secrets where workspace_id::text = $1 and name = $2",
            )
            .bind(co)
            .bind(name)
            .fetch_one(&db)
            .await
            .expect("row")
        }
    };
    let insert = |co: String, name: &'static str, v: String| {
        let db = db.clone();
        async move {
            sqlx::query("insert into client_secrets (workspace_id, name, value) values ($1::uuid, $2, $3) on conflict (workspace_id, name) do update set value = excluded.value")
                .bind(co).bind(name).bind(v).execute(&db).await.expect("insert");
        }
    };

    // Saved now: v2, tied to its row.
    secrets::put(&db, &a, "key:apollo", Some("ap_secret"))
        .await
        .expect("put");
    let sealed = row(a.clone(), "key:apollo").await;
    assert!(sealed.starts_with("v2.") && !sealed.contains("ap_secret"));
    assert_eq!(
        secrets::get(&db, &a, "key:apollo")
            .await
            .expect("get")
            .as_deref(),
        Some("ap_secret")
    );

    // Copied into another company, or under another name: doesn't open.
    insert(b.clone(), "key:apollo", sealed.clone()).await;
    assert_eq!(
        secrets::get(&db, &b, "key:apollo").await.expect("get"),
        None
    );
    insert(a.clone(), "key:hunter", sealed.clone()).await;
    assert_eq!(
        secrets::get(&db, &a, "key:hunter").await.expect("get"),
        None
    );

    // Plain text from before sealing: read, then sealed (v2) in place.
    insert(a.clone(), "INSTANTLY_API_KEY", "inst_plain".into()).await;
    assert_eq!(
        secrets::get(&db, &a, "INSTANTLY_API_KEY")
            .await
            .expect("get")
            .as_deref(),
        Some("inst_plain")
    );
    let now = row(a.clone(), "INSTANTLY_API_KEY").await;
    assert!(now.starts_with("v2.") && !now.contains("inst_plain"));

    // Sealed the v1 way (the old key derivation): opens, and is written back as v2.
    let old = gtm_auth::sealed::Keys::from_env(gtm_auth::sealed::Purpose::Abm)
        .seal_v1(br#""v1_value""#)
        .expect("v1");
    assert!(!old.starts_with("v2."));
    insert(a.clone(), "key:old", old).await;
    assert_eq!(
        secrets::get(&db, &a, "key:old")
            .await
            .expect("get")
            .as_deref(),
        Some("v1_value")
    );
    assert!(row(a.clone(), "key:old").await.starts_with("v2."));

    // The company's Composio key (its own key family): v2, and an old row still opens and is resealed.
    keys::save(&db, &a, "ak_company").await.expect("save");
    assert!(row(a.clone(), keys::NAME).await.starts_with("v2."));
    assert_eq!(
        keys::for_company(&db, &a)
            .await
            .expect("key")
            .map(|k| k.value)
            .as_deref(),
        Some("ak_company")
    );
    let old = keys::data::seal_old("ak_old").expect("v1");
    insert(b.clone(), keys::NAME, old).await;
    assert_eq!(
        keys::for_company(&db, &b)
            .await
            .expect("key")
            .map(|k| k.value)
            .as_deref(),
        Some("ak_old")
    );
    assert!(row(b.clone(), keys::NAME).await.starts_with("v2."));
}
