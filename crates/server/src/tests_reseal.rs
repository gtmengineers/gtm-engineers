//! Sealed secrets v2, the one-time pass, on real Postgres: v1 values in every table (and plain-text secrets) are sealed
//! again as v2 tied to their rows, a second run changes nothing, and webhook tokens are matched on their hash.
use gtm_auth::sealed::{Keys, Purpose};
use serde_json::json;

#[tokio::test]
async fn reseal_pass_and_hashed_webhook_tokens() {
    let pg = gtm_db::testing::TempPg::start()
        .await
        .expect("PG_BIN must provide real Postgres");
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Reseal') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    // This install's settings for the pass (an own-media secret, so Meta and Gen values existed before), plus the
    // process's own for everything else.
    let get = |k: &str| match k {
        "GEN_KEYS_SECRET" => Some("gen-secret-for-reseal".to_owned()),
        // A key rotated out: values it sealed (v2) still open and are sealed again with the current one.
        "SEAL_PREVIOUS_KEYS" => Some("old-abm-secret".to_owned()),
        _ => std::env::var(k).ok(),
    };
    let keys = |p: Purpose| Keys::from_lookup(p, &get);
    let v1 = |p: Purpose, plain: &str| keys(p).seal_v1(plain.as_bytes()).expect("v1");
    let exec = |sql: &'static str, binds: Vec<String>| {
        let db = db.clone();
        async move {
            let mut q = sqlx::query(sql);
            for b in binds {
                q = q.bind(b);
            }
            q.execute(&db).await.expect(sql);
        }
    };

    // Old values everywhere.
    exec("insert into client_secrets (workspace_id, name, value) values ($1::uuid, 'key:apollo', $2)", vec![co.clone(), v1(Purpose::Abm, "\"ap\"")]).await;
    exec("insert into client_secrets (workspace_id, name, value) values ($1::uuid, 'COMPOSIO_API_KEY', $2)", vec![co.clone(), v1(Purpose::Connections, "ak")]).await;
    exec("insert into client_secrets (workspace_id, name, value) values ($1::uuid, 'LOB_API_KEY', 'lob_plain')", vec![co.clone()]).await;
    exec("insert into client_secrets (workspace_id, name, value) values ($1::uuid, 'ABM_MAIL_WEBHOOK_TOKEN', 'hook-token-0123456789')", vec![co.clone()]).await;
    exec(
        "insert into abm_linkedin (company_id, sealed, status) values ($1, $2, 'active')",
        vec![co.clone(), v1(Purpose::Abm, r#"{"access":"li"}"#)],
    )
    .await;
    exec(
        "insert into abm_providers (company_id, provider, sealed) values ($1, 'rb2b', $2)",
        vec![co.clone(), v1(Purpose::Abm, r#"{"apiKey":"k"}"#)],
    )
    .await;
    exec(
        "insert into meta_access (company_id, sealed, last4) values ($1::uuid, $2, '1234')",
        vec![co.clone(), v1(Purpose::Meta, "meta-token")],
    )
    .await;
    exec("insert into own_accounts (workspace_id, app, name, sealed, last4) values ($1::uuid, 'heyreach', 'Main', $2, 'abcd')", vec![co.clone(), v1(Purpose::Abm, "\"hr\"")]).await;
    exec("insert into agent_triggers (company_id, id, name, event, then_do, hook_sealed) values ($1::uuid, 'trg_1', 'T', 'crm.deal.won', '{}', $2)", vec![co.clone(), v1(Purpose::Abm, "\"th_x\"")]).await;
    exec(
        "insert into install_settings (key, value, updated_by) values ('email.smtp', $1, 'test')",
        vec![v1(Purpose::Abm, r#"{"host":"h"}"#)],
    )
    .await;
    exec("insert into ai_keys (user_id, provider, key_sealed, hint, model) values ('u1', 'openai', $1, 'abcd', 'm')", vec![v1(Purpose::Abm, "\"sk\"")]).await;
    exec(
        "insert into x_import_tokens (workspace_id, sealed) values ($1, $2)",
        vec![co.clone(), v1(Purpose::X, r#"{"access":"x"}"#)],
    )
    .await;
    let wp = json!({ "site": "s", "user": "u", "sealed": v1(Purpose::Wp, "wp-pass") });
    sqlx::query(
        "insert into company_state (company_id, key, doc) values ($1, 'search_wordpress', $2)",
    )
    .bind(&co)
    .bind(&wp)
    .execute(&db)
    .await
    .expect("wp");
    let gen_doc =
        json!({ "keys": { "fal": { "sealed": v1(Purpose::Gen, "fal-key"), "last4": "-key" } } });
    exec(
        "insert into gen_keys (company_id, doc) values ($1, $2)",
        vec![co.clone(), gen_doc.to_string()],
    )
    .await;

    let old = Keys::from_lookup(Purpose::Abm, &|k| {
        (k == "ABM_SECRET_KEY").then(|| "old-abm-secret".to_owned())
    });
    let rotated = old
        .seal(&gtm_connections::keys::ctx(&co, "key:rotated"), b"\"rot\"")
        .expect("old v2");
    exec("insert into client_secrets (workspace_id, name, value) values ($1::uuid, 'key:rotated', $2)", vec![co.clone(), rotated]).await;

    // Migration 0084's own statement fills the lookup hash of tokens saved before it, the same hash events use.
    sqlx::raw_sql("update client_secrets set lookup_hash = encode(sha256(convert_to(value, 'UTF8')), 'hex') where name in ('ABM_MAIL_WEBHOOK_TOKEN', 'SENDER_WEBHOOK_TOKEN') and lookup_hash is null and value <> ''")
        .execute(&db).await.expect("hash");

    let n = crate::reseal::run_with(&db, &get).await.expect("pass");
    assert_eq!(n, 15, "every old value sealed again");
    assert_eq!(
        crate::reseal::run_with(&db, &get).await.expect("again"),
        0,
        "idempotent"
    );

    // Nothing old is left, and each opens where it's kept (only there).
    let one = |sql: &'static str| {
        let db = db.clone();
        async move {
            sqlx::query_scalar::<_, String>(sql)
                .fetch_one(&db)
                .await
                .expect(sql)
        }
    };
    let abm = keys(Purpose::Abm);
    let open = |k: &Keys, ctx: &str, v: &str| k.open_text(ctx, v);
    let li = one("select sealed from abm_linkedin").await;
    assert_eq!(
        open(&abm, &format!("abm_linkedin|{co}"), &li).as_deref(),
        Some(r#"{"access":"li"}"#)
    );
    assert!(open(&abm, "abm_linkedin|other", &li).is_none());
    let pr = one("select sealed from abm_providers").await;
    assert!(open(&abm, &format!("abm_providers|{co}|rb2b"), &pr).is_some());
    let me = one("select sealed from meta_access").await;
    assert_eq!(
        open(
            &keys(Purpose::Meta),
            &gtm_areas::meta::publish::ctx(&co),
            &me
        )
        .as_deref(),
        Some("meta-token")
    );
    let oa = one("select sealed from own_accounts").await;
    assert!(open(&abm, &format!("own_accounts|{co}|heyreach|Main"), &oa).is_some());
    let tr = one("select hook_sealed from agent_triggers").await;
    assert!(open(&abm, &gtm_areas::b::triggers::hook_ctx(&co, "trg_1"), &tr).is_some());
    let ins = one("select value from install_settings").await;
    assert!(open(&abm, &gtm_areas::b::mail::install_ctx("email.smtp"), &ins).is_some());
    let ai = one("select key_sealed from ai_keys").await;
    assert!(open(&abm, &gtm_areas::b::ai::key_ctx("u1", "openai"), &ai).is_some());
    let xt = one("select sealed from x_import_tokens").await;
    assert!(open(&keys(Purpose::X), &format!("x_import_tokens|{co}"), &xt).is_some());
    let wp: serde_json::Value =
        sqlx::query_scalar("select doc from company_state where key = 'search_wordpress'")
            .fetch_one(&db)
            .await
            .expect("wp");
    assert_eq!(
        open(
            &keys(Purpose::Wp),
            &format!("company_state|{co}|search_wordpress"),
            wp["sealed"].as_str().expect("s")
        )
        .as_deref(),
        Some("wp-pass")
    );
    let gd: serde_json::Value =
        serde_json::from_str(&one("select doc from gen_keys").await).expect("gen");
    assert_eq!(
        open(
            &keys(Purpose::Gen),
            &gtm_areas::gads::keys::gen_ctx(&co, "fal"),
            gd["keys"]["fal"]["sealed"].as_str().expect("s")
        )
        .as_deref(),
        Some("fal-key")
    );
    let rows: Vec<(String, String)> =
        sqlx::query_as("select name, value from client_secrets order by name")
            .fetch_all(&db)
            .await
            .expect("rows");
    assert!(
        rows.iter().all(|(_, v)| v.starts_with("v2.")),
        "{:?}",
        rows.iter().map(|r| &r.0).collect::<Vec<_>>()
    );
    use gtm_connections::keys::{self, secrets, tokens};
    assert_eq!(
        secrets::get(&db, &co, "key:apollo")
            .await
            .expect("get")
            .as_deref(),
        Some("ap")
    );
    let rot = one("select value from client_secrets where name = 'key:rotated'").await;
    assert_eq!(
        open(&abm, &gtm_connections::keys::ctx(&co, "key:rotated"), &rot).as_deref(),
        Some("\"rot\"")
    );
    assert!(
        old.open(&gtm_connections::keys::ctx(&co, "key:rotated"), &rot)
            .is_none(),
        "the old key no longer opens it"
    );
    assert_eq!(
        secrets::get(&db, &co, "LOB_API_KEY")
            .await
            .expect("get")
            .as_deref(),
        Some("lob_plain")
    );
    assert_eq!(
        keys::for_company(&db, &co)
            .await
            .expect("key")
            .map(|k| k.value)
            .as_deref(),
        Some("ak")
    );

    // The webhook token: sealed now, still shown, and still matched (by its hash, never its text).
    assert_eq!(
        tokens::get(&db, &co, "ABM_MAIL_WEBHOOK_TOKEN")
            .await
            .expect("get")
            .as_deref(),
        Some("hook-token-0123456789")
    );
    assert_eq!(
        tokens::company_for(&db, "ABM_MAIL_WEBHOOK_TOKEN", "hook-token-0123456789")
            .await
            .expect("find"),
        Some(co.clone())
    );
    assert_eq!(
        tokens::company_for(&db, "ABM_MAIL_WEBHOOK_TOKEN", "wrong-token-0123456789")
            .await
            .expect("find"),
        None
    );
    // A new token saved now: sealed with its hash.
    tokens::put(&db, &co, "SENDER_WEBHOOK_TOKEN", "sender-token-abcdefgh")
        .await
        .expect("put");
    let (v, h): (String, Option<String>) = sqlx::query_as(
        "select value, lookup_hash from client_secrets where name = 'SENDER_WEBHOOK_TOKEN'",
    )
    .fetch_one(&db)
    .await
    .expect("row");
    assert!(v.starts_with("v2.") && !v.contains("sender-token"));
    assert_eq!(h, Some(tokens::lookup_hash("sender-token-abcdefgh")));
    assert_eq!(
        gtm_areas::outbound::sender::workspace_for_token(&db, "sender-token-abcdefgh")
            .await
            .expect("find"),
        Some(co.clone())
    );
}
