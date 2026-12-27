//! The one external-action primitive on real Postgres: claim before anything leaves, a second claim gets
//! the saved result, an unsure end is never claimed again until a person (or the provider) says what happened, a
//! definite refusal frees it for the next yes with a new idempotency key, an abandoned claim becomes uncertain.
use gtm_db::effects::{self, Claim, Fail, Key, Who};
use serde_json::json;

async fn start() -> Option<(gtm_db::testing::TempPg, gtm_db::PgPool, String)> {
    let pg = gtm_db::testing::TempPg::start().await?;
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fx') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    Some((pg, db, co))
}

#[tokio::test]
async fn an_external_action_happens_at_most_once() {
    let Some((_pg, db, co)) = start().await else {
        return;
    };
    let k = Key::new(&co, "gmail.send", "action-1", "rev-1");
    let t = effects::claim(
        &db,
        &k,
        &Who::default(),
        "Email to jane",
        &json!({"to": "jane"}),
    )
    .await
    .expect("claim")
    .ticket()
    .expect("go");
    // Another window while it's going out.
    assert!(matches!(
        effects::claim(&db, &k, &Who::default(), "Email to jane", &json!({}))
            .await
            .expect("c2"),
        Claim::Busy(_)
    ));
    effects::done(&db, &t, Some("msg-1"), &json!({"id": "msg-1"}))
        .await
        .expect("done");
    match effects::claim(&db, &k, &Who::default(), "Email to jane", &json!({}))
        .await
        .expect("c3")
    {
        Claim::Done(s) => assert_eq!(s.result_id.as_deref(), Some("msg-1")),
        c => panic!("expected done, got {c:?}"),
    }

    // An unsure end: kept uncertain, a Work card, never Go again until resolved.
    let k2 = Key::new(&co, "gmail.send", "action-2", "rev-1");
    let t2 = effects::claim(&db, &k2, &Who::default(), "Email to sam", &json!({}))
        .await
        .expect("claim")
        .ticket()
        .expect("go");
    effects::failed(&db, &t2, &Fail::from_http(502, "bad gateway"))
        .await
        .expect("fail");
    assert!(matches!(
        effects::claim(&db, &k2, &Who::default(), "Email to sam", &json!({}))
            .await
            .expect("c"),
        Claim::Uncertain(_)
    ));
    let card: (String, String) = sqlx::query_as(
        "select grp, title from needs_attention where company_id = $1::uuid and id = $2",
    )
    .bind(&co)
    .bind(format!("effect:{}", t2.id))
    .fetch_one(&db)
    .await
    .expect("card");
    assert_eq!(card.0, "needs");
    assert!(card.1.starts_with("Check this first"), "{}", card.1);
    // The person says it didn't go out: the next yes may send it, with a fresh key only after a refusal.
    assert!(
        effects::resolve(&db, &co, &t2.id, false, None)
            .await
            .expect("resolve")
            .is_some()
    );
    let t3 = effects::claim(&db, &k2, &Who::default(), "Email to sam", &json!({}))
        .await
        .expect("c")
        .ticket()
        .expect("go again");
    assert_eq!(t3.id, t2.id);
    assert_ne!(t3.idem, t2.idem);
    // A definite refusal frees it too.
    effects::failed(&db, &t3, &Fail::from_http(422, "bad address"))
        .await
        .expect("refuse");
    assert!(matches!(
        effects::claim(&db, &k2, &Who::default(), "Email to sam", &json!({}))
            .await
            .expect("c"),
        Claim::Go(_)
    ));

    // An abandoned claim (the app stopped mid-call) becomes uncertain at a desktop start.
    let k4 = Key::new(&co, "linkedin.post", "post-1", "rev-1");
    effects::claim(&db, &k4, &Who::default(), "Post", &json!({}))
        .await
        .expect("claim");
    assert!(effects::sweep(&db, true).await.expect("sweep") >= 1);
    assert!(matches!(
        effects::claim(&db, &k4, &Who::default(), "Post", &json!({}))
            .await
            .expect("c"),
        Claim::Uncertain(_)
    ));

    // Standing rules: off until a person switches them on.
    assert!(!effects::rule_on(&db, &co, "crm.write").await.expect("rule"));
    effects::set_rule(&db, &co, "crm.write", true, None)
        .await
        .expect("set");
    assert!(effects::rule_on(&db, &co, "crm.write").await.expect("rule"));
    effects::set_rule(&db, &co, "crm.write", false, None)
        .await
        .expect("set");
    assert!(!effects::rule_on(&db, &co, "crm.write").await.expect("rule"));
}

/// Without sign-in there is one person, "local-owner", who has no account id: their yes, their switch and their answer
/// on a "check this first" card all work, and the yes is kept in words.
#[tokio::test]
async fn the_owner_of_a_computer_without_sign_in_can_say_yes() {
    let Some((_pg, db, co)) = start().await else {
        return;
    };
    let k = Key::new(&co, "newsletter.push", "issue-1", "rev-1");
    let who = Who::person("local-owner");
    let t = effects::claim(&db, &k, &who, "December issue", &json!({}))
        .await
        .expect("claim")
        .ticket()
        .expect("go");
    let kept: (Option<String>, Option<String>) = sqlx::query_as(
        "select approved_by::text, approval from external_actions where id::text = $1",
    )
    .bind(&t.id)
    .fetch_one(&db)
    .await
    .expect("row");
    assert_eq!(kept, (None, Some("person:local-owner".into())));
    effects::failed(&db, &t, &Fail::Uncertain("no answer".into()))
        .await
        .expect("uncertain");
    let done = effects::resolve(&db, &co, &t.id, true, Some("local-owner"))
        .await
        .expect("resolve");
    assert!(done.is_some());
    effects::set_rule(&db, &co, "crm.write", true, Some("local-owner"))
        .await
        .expect("rule");
    assert!(effects::rule_on(&db, &co, "crm.write").await.expect("on"));
}
