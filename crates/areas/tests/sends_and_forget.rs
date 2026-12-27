//! Where meet: forgetting is about what the AI knows, so a forget between two tries of one message
//! never makes it a "different" message that goes out again, and what goes out is exactly what was approved.
use gtm_areas::abm::{ctx::Ctx, plays};
use gtm_areas::competitors::watch;
use gtm_areas::plays::engine::{self as P, BoxFut, Destinations};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::Mutex;
use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::path};

const NOTE: &str = "Brightloom is in acquisition talks with Tallyspring";
const TEXT: &str = "• rival.com: new pricing page\n• Tallyspring acquisition talks moved on.";

struct World {
    _pg: gtm_db::testing::TempPg,
    db: PgPool,
    co: String,
    net: MockServer,
}
/// Slack is connected; a post to #lost is taken and its answer lost.
async fn world() -> Option<World> {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String = sqlx::query_scalar(
        "insert into workspaces (name) values ('Brightloom') returning id::text",
    )
    .fetch_one(&db)
    .await
    .expect("ws");
    let net = MockServer::start().await;
    gtm_connections::keys::save(&db, &co, "ck_test")
        .await
        .expect("key");
    sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status) values ($1::uuid, 'slack', 'composio', 'ca_slack', 'active')")
        .bind(&co).execute(&db).await.expect("connection");
    Mock::given(path("/api/v3/tools/execute/proxy"))
        .respond_with(|r: &Request| {
            if String::from_utf8_lossy(&r.body).contains("#lost") {
                return ResponseTemplate::new(503)
                    .set_body_json(json!({ "message": "upstream timed out" }));
            }
            ResponseTemplate::new(200).set_body_json(
                json!({ "status": 200, "data": { "ok": true, "ts": "1.1", "channel": "C1" } }),
            )
        })
        .mount(&net)
        .await;
    Some(World {
        _pg: pg,
        db,
        co,
        net,
    })
}
impl World {
    async fn forget(&self) {
        sqlx::query("insert into memory_notes (company_id, text, kind, forgotten_at) values ($1::uuid, $2, 'fact', now())")
            .bind(&self.co).bind(NOTE).execute(&self.db).await.expect("forgotten");
    }
    /// What reached Slack for one channel.
    async fn posts(&self, channel: &str) -> Vec<String> {
        self.net
            .received_requests()
            .await
            .expect("requests")
            .iter()
            .map(|r| String::from_utf8_lossy(&r.body).into_owned())
            .filter(|b| b.contains("chat.postMessage") && b.contains(channel))
            .collect()
    }
    async fn states(&self, kind: &str) -> Vec<String> {
        sqlx::query_scalar(
            "select state from external_actions where company_id = $1::uuid and kind = $2 order by claimed_at",
        )
        .bind(&self.co)
        .bind(kind)
        .fetch_all(&self.db)
        .await
        .expect("states")
    }
}

/// The competitor alert and the ABM alert, whose key is made from their words: posted (or posted with the answer
/// lost), then a forget, then the same run again. Each reached Slack once.
#[tokio::test]
async fn a_forget_between_two_tries_never_sends_it_again() {
    let Some(w) = world().await else { return };
    sqlx::query("insert into abm_accounts (id, company_id, name, domain) values ('a1', $1, 'Acme', 'acme.com')")
        .bind(&w.co).execute(&w.db).await.expect("account");
    let mut c = Ctx::from_env(w.db.clone());
    c.composio = w.net.uri();
    let tries = || async {
        for ch in ["#watch", "#lost"] {
            watch::post(&w.db, &w.net.uri(), &w.co, ch, TEXT).await;
        }
        for (ch, play) in [("#abm", "pricing"), ("#lost-abm", "champion")] {
            let st = json!({ "slackChannel": ch });
            plays::alert_owner(&c, &w.co, &st, play, "a1", TEXT, None, None)
                .await
                .expect("alert");
        }
    };
    tries().await;
    assert!(w.posts("#watch").await[0].contains("Tallyspring"));
    w.forget().await;
    tries().await;
    let n = [
        w.posts("#watch").await.len(),
        w.posts("\"#lost\"").await.len(),
        w.posts("#abm").await.len(),
        w.posts("#lost-abm").await.len(),
    ];
    assert_eq!(n, [1, 1, 1, 1], "(posted, lost) for each alert");
}

/// First try after the forget: it goes word for word, and forgetting that can't be read doesn't hold it up.
#[tokio::test]
async fn an_alert_goes_as_written_whatever_was_forgotten() {
    let Some(w) = world().await else { return };
    w.forget().await;
    sqlx::query("alter table memory_notes rename to memory_notes_away")
        .execute(&w.db)
        .await
        .expect("away");
    assert!(watch::post(&w.db, &w.net.uri(), &w.co, "#watch", TEXT).await);
    let sent = w.posts("#watch").await;
    assert_eq!(sent.len(), 1);
    assert!(
        sent[0].contains("new pricing page") && sent[0].contains("Tallyspring"),
        "{sent:?}"
    );
    assert_eq!(w.states("competitors.slack").await, ["done"]);
}

/// A play's results to a webhook: the company's own rows go as approved, and the same batch after a forget goes once.
#[tokio::test]
async fn a_plays_webhook_goes_as_approved_and_once() {
    #[derive(Default)]
    struct Hook(Mutex<Vec<Value>>);
    impl Destinations for Hook {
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
            _: Vec<Value>,
        ) -> BoxFut<'a, Result<String, String>> {
            Box::pin(async { Ok("Added".into()) })
        }
        fn webhook<'a>(&'a self, _: &'a str, v: Value) -> BoxFut<'a, Result<String, String>> {
            self.0.lock().expect("lock").push(v);
            Box::pin(async { Ok("Sent".into()) })
        }
    }
    let Some(w) = world().await else { return };
    let table = gtm_engine::tables::create_table(&w.db, &w.co, "Hiring", "company")
        .await
        .expect("table");
    gtm_engine::tables::add_rows(
        &w.db,
        &table.to_string(),
        &[json!({ "domain": "acme.com", "note": "Tallyspring acquisition talks" })],
        "test",
    )
    .await
    .expect("rows");
    let row: String = sqlx::query_scalar("select id::text from rows where table_id = $1")
        .bind(table)
        .fetch_one(&w.db)
        .await
        .expect("row");
    let play = P::create_play(&w.db, &w.co, "hiring", None, &serde_json::Map::new())
        .await
        .expect("play");
    let waiting = json!({ "waiting": [{ "yes": true, "dest": { "type": "webhook", "label": "Hook", "config": { "url": "https://hooks.example.com/x" } }, "row_ids": [row] }] });
    let run: String = sqlx::query_scalar("insert into play_runs (play_id, version, table_id, status, trigger, summary) values ($1::uuid, 1, $2, 'done', 'manual', $3) returning id::text")
        .bind(play["id"].as_str()).bind(table).bind(&waiting)
        .fetch_one(&w.db).await.expect("run");
    let out = Hook::default();
    w.forget().await;
    P::deliver_waiting(&w.db, &out).await.expect("tick");
    // The app stopped before the run said it went, and something else was forgotten since.
    sqlx::query("update play_runs set summary = $2 where id::text = $1")
        .bind(&run)
        .bind(&waiting)
        .execute(&w.db)
        .await
        .expect("again");
    sqlx::query("insert into memory_notes (company_id, text, kind, forgotten_at) values ($1::uuid, 'Hiring at acme.com', 'fact', now())")
        .bind(&w.co).execute(&w.db).await.expect("forgotten");
    P::deliver_waiting(&w.db, &out).await.expect("tick");
    let got = out.0.lock().expect("lock").clone();
    assert_eq!(got.len(), 1, "{got:?}");
    let s = got[0].to_string();
    assert!(s.contains("acme.com") && s.contains("Tallyspring"), "{s}");
}
