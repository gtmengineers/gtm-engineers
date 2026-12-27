//! An article asked for in chat is the editor's own page: written, opened, approved and ready to publish
//! from it; the plan board, Work and the chat say the same; articles kept the old way open too; an update approved
//! late runs; nothing a person saved meanwhile is lost. A child of tests_goal.rs, for its world.
use super::*;
use crate::api::actions::{articles, runner, search_act};
use gtm_areas::b::frame_company::DEMO_COMPANY_ID as DEMO;

const KW: &str = "contract lifecycle software";

/// The world as the demo company: its recorded results and writing stand in for the data key and the AI.
async fn demo(name: &str) -> Option<W> {
    let mut w = world(name).await?;
    sqlx::query(
        "insert into workspaces (id, name) values ($1::uuid, 'Demo') on conflict do nothing",
    )
    .bind(DEMO)
    .execute(&w.db)
    .await
    .expect("demo");
    sqlx::query("update memberships set scope_id = $1::uuid where scope_id = $2::uuid")
        .bind(DEMO)
        .bind(&w.co)
        .execute(&w.db)
        .await
        .expect("members");
    sqlx::query("update sessions set company_id = $1::uuid")
        .bind(DEMO)
        .execute(&w.db)
        .await
        .expect("sessions");
    w.co = DEMO.into();
    Some(w)
}
impl W {
    async fn stored(&self) -> Value {
        sqlx::query_scalar("select doc from company_state where company_id = $1 and key = 'search'")
            .bind(&self.co)
            .fetch_optional(&self.db)
            .await
            .expect("doc")
            .unwrap_or(Value::Null)
    }
    async fn article(&self, id: &str) -> Value {
        articles::page(&self.db, &self.co, id)
            .await
            .map_err(|_| "refused")
            .expect("read")
            .expect("page")
    }
    async fn need(&self, id: &str) -> Value {
        sqlx::query_scalar(
            "select to_jsonb(n) from needs_attention n where company_id = $1::uuid and id = $2",
        )
        .bind(&self.co)
        .bind(id)
        .fetch_optional(&self.db)
        .await
        .expect("need")
        .unwrap_or(Value::Null)
    }
    async fn run_queued(&self, kind: &str) -> String {
        let q = self.queued(kind).await;
        assert_eq!(q.len(), 1, "{kind}: one job");
        runner::run_job(&self.api, &q[0].0).await.expect("run");
        let (state, error): (String, Option<String>) =
            sqlx::query_as("select state, error from jobs where id::text = $1")
                .bind(&q[0].0)
                .fetch_one(&self.db)
                .await
                .expect("row");
        assert_eq!(state, "done", "{kind}: {error:?}");
        q[0].0.clone()
    }
    async fn old_plan(&self, doc: Value) {
        sqlx::query("insert into wh.records (company_id, area, kind, key, doc, sort) values ($1::uuid, 'search', 'plan', $2, $3, 0)")
            .bind(&self.co)
            .bind(doc["id"].as_str().expect("id"))
            .bind(&doc)
            .execute(&self.db)
            .await
            .expect("plan");
    }
    async fn plan_stage(&self, id: &str) -> Value {
        let v = view(&self.app, "search.plan", "", &self.ca).await;
        let mut all = vec![];
        rows(&v, id, &mut all);
        assert!(!all.is_empty(), "on the plan board: {v}");
        all[0]["stage"].clone()
    }
}
/// Every object with this id and a stage, wherever the view keeps its rows.
fn rows(v: &Value, id: &str, out: &mut Vec<Value>) {
    match v {
        Value::Array(a) => a.iter().for_each(|x| rows(x, id, out)),
        Value::Object(m) => {
            if m.get("id").and_then(Value::as_str) == Some(id)
                && let Some(c) = m.get("cells").filter(|c| !c["stage"].is_null())
            {
                out.push(c.clone());
            }
            m.values().for_each(|x| rows(x, id, out));
        }
        _ => {}
    }
}

/// "Write an article about X" in chat, the yes, the draft in the editor, Approve on the card.
#[tokio::test]
async fn articles_from_chat_open_in_the_editor_and_are_approved_from_work() {
    let Some(w) = demo("artchat").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let card = w
        .card("c-art", "search_write", json!({ "title": KW }))
        .await;
    let (s, r) = w.yes(&card, 0).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let id: String =
        sqlx::query_scalar("select input->>'id' from jobs where kind = 'search.brief'")
            .fetch_one(&w.db)
            .await
            .expect("page id");
    // Taken by the job from the yes on: the engine's own clock never starts a second paid run of it.
    assert!(w.article(&id).await["byJob"].is_object());
    w.run_queued("search.brief").await;
    assert_eq!(w.article(&id).await["state"], "writing");
    assert_eq!(w.plan_stage(&id).await, "Writing");
    // The person works on another page's plan while it's written.
    articles::edit(&w.api, &w.co, |_, s| {
        s["draftNote"] = json!("typed meanwhile");
        Ok(())
    })
    .await
    .map_err(|_| "refused")
    .expect("edit");
    let draft = w.run_queued("search.draft").await;

    // The editor's page has it: a version, its research to score against, waiting for the person.
    let p = w.article(&id).await;
    assert_eq!(p["state"], "review", "{p}");
    assert_eq!(p["versions"].as_array().map(Vec::len), Some(1), "{p}");
    assert!(
        p["research"]["serp"]
            .as_array()
            .is_some_and(|r| !r.is_empty())
    );
    assert!(p["byJob"].is_null());
    let doc = w.stored().await;
    assert_eq!(doc["draftNote"], "typed meanwhile");
    // The plan board, Work and the chat say the same, and open it.
    assert_eq!(w.plan_stage(&id).await, "Your turn");
    // Something in it needs putting right first: the card says so, and only opens it.
    let n = w.need(&format!("review:{id}")).await;
    assert_eq!(n["primary_action"]["open"], format!("page:{id}"), "{n}");
    assert!(
        n["sub"]
            .as_str()
            .is_some_and(|t| t.contains("to fix first")),
        "{n}"
    );
    // The chat reads the same: which draft, a link to it, and what to put right.
    let all = crate::api::actions::chat_tools::waiting(&w.db, &w.co, "").await;
    let it = all
        .as_array()
        .into_iter()
        .flatten()
        .find(|x| x["link"] == json!(format!("/agent/search?open=page:{id}")));
    assert!(
        it.is_some_and(|x| x["toFix"].as_array().is_some_and(|f| !f.is_empty())),
        "{all}"
    );
    // Put right in the editor: the card follows.
    articles::edit(&w.api, &w.co, |_, s| {
        for p in s["pages"].as_array_mut().into_iter().flatten() {
            for f in p["flags"].as_array_mut().into_iter().flatten() {
                f["state"] = json!("fixed");
            }
        }
        Ok(())
    })
    .await
    .map_err(|_| "refused")
    .expect("fixed");
    let n = w.need(&format!("review:{id}")).await;
    assert_eq!(n["primary_action"]["label"], "Approve", "{n}");
    assert_eq!(n["secondary_action"]["open"], format!("page:{id}"), "{n}");
    let line: String =
        sqlx::query_scalar("select progress->>'chatLine' from jobs where id::text = $1")
            .bind(&draft)
            .fetch_one(&w.db)
            .await
            .expect("line");
    assert!(
        line.contains(&format!("/agent/search?open=page:{id}")),
        "{line}"
    );
    let told: i64 = sqlx::query_scalar(
        "select count(*) from jobs where kind = 'search.draft' and input->>'tellAsk' = $1",
    )
    .bind(&card)
    .fetch_one(&w.db)
    .await
    .expect("told");
    assert_eq!(told, 1, "the chat that asked hears the draft's end");

    // Open: the page, and the card stays.
    let decide = |choice: &'static str| {
        post(
            &w.app,
            "frame.decideWork",
            json!({ "id": format!("review:{id}"), "choice": choice }),
            &w.ca,
        )
    };
    let (s, r) = decide("secondary").await;
    assert_eq!(
        (s, &r["open"]),
        (StatusCode::OK, &json!(format!("page:{id}"))),
        "{r}"
    );
    assert_ne!(w.need(&format!("review:{id}")).await["grp"], "done");
    // Approve: approved everywhere, and what's next is on Work.
    let (s, r) = decide("primary").await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let doc = w.stored().await;
    let p = doc["pages"]
        .as_array()
        .and_then(|l| l.iter().find(|p| p["id"] == json!(id)))
        .expect("stored");
    assert_eq!(p["state"], "approved", "the publish gate reads this: {p}");
    assert_eq!(w.plan_stage(&id).await, "Approved");
    assert_eq!(w.need(&format!("review:{id}")).await["grp"], "done");
    assert_eq!(
        w.need(&format!("publish:{id}")).await["primary_action"]["open"],
        format!("page:{id}")
    );
    // Published from the page: its card goes.
    articles::edit(&w.api, &w.co, |_, s| {
        for p in s["pages"].as_array_mut().into_iter().flatten() {
            p["state"] = json!("published");
        }
        Ok(())
    })
    .await
    .map_err(|_| "refused")
    .expect("publish");
    assert_eq!(w.need(&format!("publish:{id}")).await["grp"], "done");
}

/// Articles and cards made before 27 Dec: they open in the editor, and their Approve and Open work.
#[tokio::test]
async fn articles_written_the_old_way_open_and_are_approved() {
    let Some(w) = world("artold").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    w.old_plan(json!({ "id": "pl-old", "title": "CRM for law firms", "kw": "crm for law firms", "stage": "Your turn", "due": "2026-12-30",
        "brief": "Write it.", "draft": "# CRM for law firms\n\nThe text they wrote.\n\n## Pricing\n\nIt costs money." })).await;
    sqlx::query("insert into needs_attention (company_id, id, agent, grp, title, sub, primary_action, secondary_action, source) values ($1::uuid, 'review:pl-old', 'search', 'needs', 'Review the draft: CRM for law firms', '9 words', '{\"label\": \"Approve\"}', '{\"label\": \"Open\"}', 'plan:pl-old')")
        .bind(&w.co).execute(&w.db).await.expect("card");
    // At once, before anything moved it.
    let ws = view(&w.app, "search.workspace", "", &w.ca).await;
    assert!(ws.to_string().contains("The text they wrote."), "{ws}");
    let open = |choice: &'static str| {
        post(
            &w.app,
            "frame.decideWork",
            json!({ "id": "review:pl-old", "choice": choice }),
            &w.ca,
        )
    };
    let (_, r) = open("secondary").await;
    assert_eq!(r["open"], "page:pl-old", "{r}");
    // Moved in for good: the raw readers (the publish gate, an AI's tools) see it too; again does nothing.
    assert_eq!(articles::adopt(&w.api).await.expect("adopt"), 1);
    assert_eq!(articles::adopt(&w.api).await.expect("again"), 0);
    assert_eq!(w.stored().await["pages"].as_array().map(Vec::len), Some(1));
    let (s, r) = open("primary").await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(w.article("pl-old").await["state"], "approved");
    assert_eq!(w.plan_stage("pl-old").await, "Approved");
}

/// "update it" answered an hour later ended as "already written".
#[tokio::test]
async fn articles_an_update_approved_late_runs() {
    let Some(w) = world("artlate").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    for (id, stage) in [
        ("pl-a", "Your turn"),
        ("pl-b", "Approved"),
        ("pl-c", "Published"),
    ] {
        w.old_plan(json!({ "id": id, "title": format!("Page {id}"), "kw": format!("page {id}"), "stage": stage, "due": "2026-12-30", "draft": "The old text." })).await;
        let card = w
            .card(
                &format!("c-{id}"),
                "search_write",
                json!({ "title": format!("Page {id}"), "update": true, "about": "add pricing" }),
            )
            .await;
        w.wait(&card, 5.0).await;
        let (s, r) = w.yes(&card, 0).await;
        assert_eq!(s, StatusCode::OK, "{stage}: {r}");
        assert_eq!(w.started_by(&card).await, 1, "{stage}: it runs");
        let p = w.article(id).await;
        assert_eq!(p["byJob"]["about"], "add pricing", "{p}");
        assert_eq!(
            p["versions"].as_array().map(Vec::len),
            Some(1),
            "its text is kept: {p}"
        );
    }
}

/// A card for a first draft, answered late when the page was written meanwhile, still doesn't pay for it again.
#[tokio::test]
async fn articles_a_first_draft_written_meanwhile_is_not_paid_for_again() {
    let Some(w) = world("artmean").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let card = w.card("c-m", "search_write", json!({ "title": KW })).await;
    articles::edit(&w.api, &w.co, |_, s| {
        for p in s["pages"].as_array_mut().into_iter().flatten() {
            p["state"] = json!("review");
        }
        Ok(())
    })
    .await
    .map_err(|_| "refused")
    .expect("written");
    w.wait(&card, 5.0).await;
    let (_, r) = w.yes(&card, 0).await;
    assert_eq!(w.started_by(&card).await, 0, "{r}");
}

/// Another writer has the workspace open (an AI's tool call, the other window's save): both changes stay.
#[tokio::test]
async fn articles_never_write_over_another_save() {
    let Some(w) = world("artsafe").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    articles::edit(&w.api, &w.co, |_, s| {
        s["mark"] = json!("first");
        Ok(())
    })
    .await
    .map_err(|_| "refused")
    .expect("start");
    let mut tx = w.db.begin().await.expect("tx");
    sqlx::query(
        "select doc from company_state where company_id = $1 and key = 'search' for update",
    )
    .bind(&w.co)
    .fetch_one(&mut *tx)
    .await
    .expect("held");
    let (api, co) = (w.api.clone(), w.co.clone());
    let job = tokio::spawn(async move {
        articles::edit(&api, &co, |_, s| {
            s["byTheJob"] = json!(true);
            Ok(())
        })
        .await
        .is_ok()
    });
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    sqlx::query("update company_state set doc = doc || '{\"typed\": \"by the person\"}'::jsonb where company_id = $1 and key = 'search'")
        .bind(&w.co)
        .execute(&mut *tx)
        .await
        .expect("typed");
    tx.commit().await.expect("commit");
    assert!(job.await.expect("job"));
    let d = w.stored().await;
    assert_eq!(
        (&d["typed"], &d["byTheJob"]),
        (&json!("by the person"), &json!(true))
    );
}

/// Stopped halfway: the page goes back to what it was, says why, and can be started again.
#[tokio::test]
async fn articles_come_back_when_their_job_stops() {
    let Some(w) = world("artstop").await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    w.old_plan(json!({ "id": "pl-s", "title": "Kept page", "kw": "kept page", "stage": "Your turn", "due": "2026-12-30", "draft": "The old text." })).await;
    let again = json!({ "id": "pl-s", "step": "write", "again": true, "about": "add pricing" });
    let (s, r) = post(&w.app, "search.write", again.clone(), &w.ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    // Asked twice: the same job.
    let (_, r2) = post(&w.app, "search.write", again.clone(), &w.ca).await;
    assert_eq!(r2["jobId"], r["jobId"], "{r2}");
    sqlx::query("update jobs set state = 'failed', done_at = now() where kind = 'search.brief'")
        .execute(&w.db)
        .await
        .expect("stopped");
    search_act::tick(&w.api, &w.co).await.expect("tick");
    let p = w.article("pl-s").await;
    assert_eq!(p["state"], "review", "{p}");
    assert!(p["byJob"].is_null(), "{p}");
    let (s, r) = post(&w.app, "search.write", again, &w.ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(w.queued("search.brief").await.len(), 1);
    // Back in review with nothing asked: an old "Try again" doesn't pay for it a second time.
    articles::edit(&w.api, &w.co, |_, s| {
        for p in s["pages"].as_array_mut().into_iter().flatten() {
            for k in ["byJob", "askedFor"] {
                p.as_object_mut().expect("page").remove(k);
            }
            p["state"] = json!("review");
        }
        Ok(())
    })
    .await
    .map_err(|_| "refused")
    .expect("review");
    w.run_queued("search.brief").await;
    assert!(w.queued("search.draft").await.is_empty());
    assert_eq!(w.article("pl-s").await["state"], "review");
}
