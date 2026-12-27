//! Node `pipeline/e2e-abm.ts` steps 7–12 on a real Postgres: account plays fire once (tier 2 ignored, "Already in a
//! sequence", "Ran in the last 30 days"), the weekly cap per account, open deals and customers left out, a draft with
//! no customer result can't be approved, a signed-out AI makes the draft wait, approve sends once from the account
//! owner's own Outlook (through Composio, faked) with the opt-out line, and a reply stops everything else for that
//! person and counts as a signal.

use gtm_areas::abm::{ctx::Ctx, plays as PL, settings as SET, signals as SIG};
use gtm_areas::pr::{BoxFut, Writer};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const PROOF: &str = "Northwind cut contract review from 5 days to 2 days";

struct FakeWriter(Mutex<Result<String, gtm_ai::Error>>);
impl Writer for FakeWriter {
    fn write<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: &'a str,
        _: &'a str,
        _: u64,
    ) -> BoxFut<'a, Result<String, gtm_ai::Error>> {
        let r = self.0.lock().expect("lock").clone();
        Box::pin(async move { r })
    }
}

async fn signal(db: &PgPool, co: &str, account: &str, kind: &str, key: &str, path: &str) {
    SIG::add_signal(
        db,
        co,
        SIG::NewSignal {
            account: Some(account),
            domain: None,
            person: None,
            kind,
            at: None,
            source: "tag",
            detail: json!({ "path": path }),
            dedupe_key: key.into(),
        },
        true,
    )
    .await
    .expect("signal");
}
async fn actions(db: &PgPool, co: &str, account: &str) -> Vec<Value> {
    sqlx::query_scalar("select to_jsonb(x) || jsonb_build_object('person', p.name) from abm_actions x left join abm_people p on p.id = x.person_id where x.company_id = $1 and x.account_id = $2 order by x.created_at")
        .bind(co).bind(account).fetch_all(db).await.expect("actions")
}
async fn runs(db: &PgPool, co: &str) -> Vec<Value> {
    sqlx::query_scalar("select to_jsonb(r) from abm_runs r where company_id = $1 order by at")
        .bind(co)
        .fetch_all(db)
        .await
        .expect("runs")
}
fn has_run(runs: &[Value], account: &str, play: Option<&str>, reason: &str) -> bool {
    runs.iter().any(|r| {
        r["account_id"] == account && play.is_none_or(|p| r["play"] == p) && r["reason"] == reason
    })
}
fn err(e: &gtm_areas::abm::Error) -> String {
    format!("{e:?}")
}

#[tokio::test]
async fn plays_fire_once_and_send_once() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let db = &db;
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(db)
            .await
            .expect("ws");
    let co = co.as_str();
    let cx = MockServer::start().await;
    let writer = Arc::new(FakeWriter(Mutex::new(Ok(format!(
        "Subject: An idea for your ops team\n\nHi Hana,\n\n{PROOF}. Want the short version?"
    )))));
    let mut ctx = Ctx::from_env(db.clone());
    ctx.writer = writer.clone();
    ctx.providers = None;
    ctx.li = None;
    ctx.composio = format!("{}/composio", cx.uri());
    ctx.app_url = "http://app.test".into();
    let brain = json!({ "context": { "company": "Fernway", "site": "fernway.io", "offerings": ["Contract review"], "productFacts": ["Reviews contracts in 2 minutes"] },
        "proof": [{ "id": "pf1", "fact": PROOF, "type": "case study", "topics": ["Legal"] }] });
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'search', $2)")
        .bind(co)
        .bind(&brain)
        .execute(db)
        .await
        .expect("brain");
    for sql in [
        "insert into abm_accounts (id, company_id, domain, name, tier, owner_email) values ('ac_a', $1, 'ashtonlabs.com', 'Ashton Labs', 1, 'owner@fernway.io')",
        "insert into abm_accounts (id, company_id, domain, name, tier, owner_email) values ('ac_b', $1, 'birchco.com', 'Birch Co', 2, 'owner@fernway.io')",
        "insert into abm_accounts (id, company_id, domain, name, tier, owner_email) values ('ac_c', $1, 'cedarworks.com', 'Cedarworks', 1, 'owner@fernway.io')",
        "insert into abm_people (id, company_id, account_id, name, title, email, role) values ('pp_hana', $1, 'ac_a', 'Hana Head', 'Head of Operations', 'hana@ashtonlabs.com', 'Champion')",
        "insert into abm_people (id, company_id, account_id, name, title, email, role) values ('pp_alex', $1, 'ac_a', 'Alex Chief', 'COO', 'alex@ashtonlabs.com', 'Economic buyer')",
        "insert into abm_people (id, company_id, account_id, name, title, email, role) values ('pp_bo', $1, 'ac_b', 'Bo Birch', 'COO', 'bo@birchco.com', 'Champion')",
        "insert into abm_people (id, company_id, account_id, name, title, email, role) values ('pp_cy', $1, 'ac_c', 'Cy Cedar', 'Head of Operations', 'cy@cedarworks.com', 'Champion')",
        "insert into abm_people (id, company_id, account_id, name, title, email, role) values ('pp_cal', $1, 'ac_c', 'Cal Cedar', 'CFO', 'cal@cedarworks.com', 'Economic buyer')",
    ] {
        sqlx::query(sql).bind(co).execute(db).await.expect(sql);
    }
    let evaluate = || async { PL::evaluate(&ctx, co).await.expect("evaluate") };
    let draft_all = |account: &'static str| {
        let ctx = &ctx;
        async move {
            for a in actions(db, co, account)
                .await
                .iter()
                .filter(|x| x["kind"] == "email" && x["status"] == "writing")
            {
                PL::run_draft(ctx, a["id"].as_str().expect("id"))
                    .await
                    .expect("draft");
            }
        }
    };

    // Plays: pricing (tier 1) → alert + one draft to the champion; multi → the economic buyer (the champion is busy).
    signal(db, co, "ac_a", "visit_high", "a1", "/pricing").await;
    evaluate().await;
    signal(db, co, "ac_a", "multi_person", "a2", "/").await;
    evaluate().await;
    draft_all("ac_a").await;
    let a = actions(db, co, "ac_a").await;
    let alerts: Vec<&Value> = a.iter().filter(|x| x["kind"] == "alert").collect();
    assert_eq!(alerts.len(), 1, "{}", json!(a));
    let mut emails: Vec<(String, String)> = a
        .iter()
        .filter(|x| x["kind"] == "email")
        .map(|x| {
            (
                x["play"].as_str().unwrap_or("").into(),
                x["person"].as_str().unwrap_or("").into(),
            )
        })
        .collect();
    emails.sort();
    assert_eq!(
        emails,
        [
            ("multi".to_owned(), "Alex Chief".to_owned()),
            ("pricing".to_owned(), "Hana Head".to_owned())
        ]
    );
    assert!(
        a.iter()
            .filter(|x| x["kind"] == "email")
            .all(|x| x["status"] == "review"
                && x["subject"] == "An idea for your ops team"
                && x["owner_email"] == "owner@fernway.io")
    );
    assert!(
        a.iter()
            .filter(|x| x["kind"] == "email")
            .all(|x| !x["flags"]
                .as_array()
                .is_some_and(|f| f.iter().any(|f| f["level"] == "red"))),
        "{}",
        json!(a)
    );
    assert!(
        has_run(
            &runs(db, co).await,
            "ac_a",
            Some("multi"),
            "Already in a sequence"
        ),
        "{}",
        json!(runs(db, co).await)
    );
    // B is tier 2: its pricing visit fires nothing.
    signal(db, co, "ac_b", "visit_high", "b1", "/pricing").await;
    evaluate().await;
    assert!(actions(db, co, "ac_b").await.is_empty());
    // Re-entry: another pricing visit later → skipped with the reason, no new draft.
    signal(db, co, "ac_a", "visit_high", "a3", "/pricing").await;
    evaluate().await;
    assert!(has_run(
        &runs(db, co).await,
        "ac_a",
        Some("pricing"),
        "Ran in the last 30 days"
    ));
    assert_eq!(
        actions(db, co, "ac_a")
            .await
            .iter()
            .filter(|x| x["kind"] == "email")
            .count(),
        2
    );

    // Weekly cap: C at cap 1 → the pricing draft, then multi skipped.
    SET::save(db, co, &json!({ "weeklyCap": 1 }))
        .await
        .expect("save")
        .expect("ok");
    signal(db, co, "ac_c", "visit_high", "c1", "/pricing").await;
    evaluate().await;
    signal(db, co, "ac_c", "multi_person", "c2", "/").await;
    evaluate().await;
    assert!(
        has_run(
            &runs(db, co).await,
            "ac_c",
            Some("multi"),
            "Weekly cap (1) reached"
        ),
        "{}",
        json!(runs(db, co).await)
    );
    draft_all("ac_c").await;
    let c_draft = actions(db, co, "ac_c")
        .await
        .into_iter()
        .find(|x| x["kind"] == "email" && x["status"] == "review")
        .expect("C draft");
    SET::save(db, co, &json!({ "weeklyCap": 3 }))
        .await
        .expect("save")
        .expect("ok");

    // Open deals and customers are left out, with the reason.
    sqlx::query("update abm_accounts set stage = 'opportunity' where id = 'ac_c'")
        .execute(db)
        .await
        .expect("opp");
    signal(db, co, "ac_c", "visit_high", "c3", "/pricing").await;
    evaluate().await;
    assert!(
        has_run(
            &runs(db, co).await,
            "ac_c",
            None,
            "Open deal · the owner works it"
        ),
        "{}",
        json!(runs(db, co).await)
    );
    sqlx::query(
        "update abm_accounts set stage = 'engaged', excluded = 'customer' where id = 'ac_c'",
    )
    .execute(db)
    .await
    .expect("customer");
    signal(db, co, "ac_c", "multi_person", "c4", "/").await;
    evaluate().await;
    assert!(has_run(&runs(db, co).await, "ac_c", None, "Customer"));
    sqlx::query("update abm_accounts set excluded = null where id = 'ac_c'")
        .execute(db)
        .await
        .expect("back");

    // No customer result in the Brain → can't approve.
    sqlx::query("update company_state set doc = jsonb_set(doc, '{proof}', '[]'::jsonb) where company_id = $1").bind(co).execute(db).await.expect("no proof");
    let e = PL::approve_and_send(db, co, c_draft["id"].as_str().expect("id"), &json!({}))
        .await
        .expect_err("no proof");
    assert!(
        err(&e).contains("No customer result") && err(&e).contains("422"),
        "{e:?}"
    );
    sqlx::query("update company_state set doc = $2 where company_id = $1")
        .bind(co)
        .bind(&brain)
        .execute(db)
        .await
        .expect("proof back");
    // The AI signed out: the draft waits, never made up.
    *writer.0.lock().expect("lock") = Err(gtm_ai::Error {
        message: "signed out".into(),
        not_connected: true,
    });
    sqlx::query("insert into abm_actions (id, company_id, account_id, person_id, play, kind, status, owner_email, to_email) values ('ax_wait', $1, 'ac_c', 'pp_cal', 'multi', 'email', 'writing', 'owner@fernway.io', 'cal@cedarworks.com')")
        .bind(co).execute(db).await.expect("waiting draft");
    let _ = PL::run_draft(&ctx, "ax_wait").await;
    let w: (String, Option<String>) =
        sqlx::query_as("select status, body from abm_actions where id = 'ax_wait'")
            .fetch_one(db)
            .await
            .expect("wait");
    assert_eq!(
        (w.0.as_str(), w.1.unwrap_or_default()),
        ("waiting_ai", String::new()),
        "nothing made up"
    );
    *writer.0.lock().expect("lock") = Ok(format!("Subject: Hi\n\n{PROOF}."));

    // Approve: no mailbox → refused; with the owner's Outlook connected → sent once, with the opt-out line.
    let pricing = actions(db, co, "ac_a")
        .await
        .into_iter()
        .find(|x| x["play"] == "pricing" && x["kind"] == "email")
        .expect("pricing draft");
    let pid = pricing["id"].as_str().expect("id").to_owned();
    let e = PL::approve_and_send(db, co, &pid, &json!({}))
        .await
        .expect_err("no mailbox");
    assert!(
        err(&e).contains("Connect owner@fernway.io's Outlook"),
        "{e:?}"
    );
    gtm_areas::abm_flow::mailbox::use_base(&cx.uri());
    gtm_connections::keys::save(db, co, "ck_test")
        .await
        .expect("key");
    sqlx::query("insert into abm_mailboxes (company_id, user_email, provider, account_id, status, connected_at) values ($1, 'owner@fernway.io', 'outlook', 'ca_owner', 'active', now())")
        .bind(co).execute(db).await.expect("mailbox");
    Mock::given(method("POST"))
        .and(path("/api/v3/tools/execute/proxy"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({ "status": 202, "data": {} })),
        )
        .mount(&cx)
        .await;
    let sent = PL::approve_and_send(
        db,
        co,
        &pid,
        &json!({ "body": format!("{PROOF}. Want the short version?") }),
    )
    .await
    .expect("send");
    assert_eq!(
        (&sent["status"], &sent["via"]),
        (&json!("sent"), &json!("outlook")),
        "{sent}"
    );
    let proxied = || async {
        cx.received_requests()
            .await
            .expect("requests")
            .into_iter()
            .filter(|r| r.url.path() == "/api/v3/tools/execute/proxy")
            .map(|r| serde_json::from_slice::<Value>(&r.body).expect("json"))
            .collect::<Vec<_>>()
    };
    let p = proxied().await;
    assert_eq!(p.len(), 1);
    assert_eq!(
        (&p[0]["endpoint"], &p[0]["connected_account_id"]),
        (
            &json!("https://graph.microsoft.com/v1.0/me/sendMail"),
            &json!("ca_owner")
        )
    );
    let msg = &p[0]["body"]["message"];
    assert_eq!(
        msg["toRecipients"][0]["emailAddress"]["address"],
        "hana@ashtonlabs.com"
    );
    let text = msg["body"]["content"].as_str().unwrap_or("");
    assert!(
        text.starts_with("Hi Hana,") && text.contains(PL::OPT_OUT) && text.contains(PROOF),
        "{text}"
    );
    let none = json!({});
    let (x, y) = tokio::join!(
        PL::approve_and_send(db, co, &pid, &none),
        PL::approve_and_send(db, co, &pid, &none)
    );
    assert!(x.expect("again")["already"] == true && y.expect("again")["already"] == true);
    assert_eq!(proxied().await.len(), 1, "sent once");

    // A reply stops everything else for that person and counts as a signal.
    sqlx::query("insert into abm_actions (id, company_id, account_id, person_id, play, kind, status, subject, body, owner_email, to_email) values ('ax_extra', $1, 'ac_a', 'pp_hana', 'multi', 'email', 'review', 's', 'b', 'owner@fernway.io', 'hana@ashtonlabs.com')")
        .bind(co).execute(db).await.expect("extra");
    PL::mark_replied(db, co, &pid, "manual")
        .await
        .expect("replied");
    let st: String = sqlx::query_scalar("select status from abm_actions where id = 'ax_extra'")
        .fetch_one(db)
        .await
        .expect("extra");
    assert_eq!(st, "stopped");
    let replied: bool =
        sqlx::query_scalar("select replied_at is not null from abm_people where id = 'pp_hana'")
            .fetch_one(db)
            .await
            .expect("replied_at");
    assert!(replied);
    let e = PL::approve_and_send(db, co, "ax_extra", &json!({}))
        .await
        .expect_err("stopped");
    assert!(err(&e).contains("Stopped"), "{e:?}");
    let n: i64 = sqlx::query_scalar(
        "select count(*) from abm_signals where company_id = $1 and kind = 'email_reply'",
    )
    .bind(co)
    .fetch_one(db)
    .await
    .expect("signal");
    assert_eq!(n, 1);
    assert!(
        runs(db, co)
            .await
            .iter()
            .any(|r| r["outcome"] == "stopped" && r["reason"] == "They replied")
    );
}
