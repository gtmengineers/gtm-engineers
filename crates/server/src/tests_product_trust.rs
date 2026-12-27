//! Trust fixes from the independent review, on real Postgres: Unschedule holds against the worker, a viewer can't
//! schedule publishing through the state route, a post whose picture can't go isn't posted as text, a LinkedIn draft
//! made from chat lands in the live planner, the first run resumes from its saved progress, a sign-in started in the
//! Mac app finishes in a browser without our session (once), and agents' set-up comes from the company profile.
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use gtm_areas::social::{Social, publish};
use gtm_auth::member::Auth;
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn call(
    app: &Router,
    m: &str,
    uri: &str,
    b: Value,
    cookie: &str,
) -> (StatusCode, Value, String) {
    let r = app
        .clone()
        .oneshot(
            Request::builder()
                .method(m)
                .uri(uri)
                .header("host", "app.test")
                .header("origin", "http://app.test")
                .header("content-type", "application/json")
                .header(header::COOKIE, cookie)
                .body(if b.is_null() {
                    Body::empty()
                } else {
                    Body::from(b.to_string())
                })
                .expect("req"),
        )
        .await
        .expect("res");
    let st = r.status();
    let bytes = axum::body::to_bytes(r.into_body(), 1 << 20)
        .await
        .expect("body");
    let text = String::from_utf8_lossy(&bytes).to_string();
    (
        st,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        text,
    )
}

struct Co {
    db: gtm_db::PgPool,
    co: String,
    owner: String,
    viewer: String,
    editor: String,
    api: crate::api::Api,
    app: Router,
}

async fn company(pg: &gtm_db::testing::TempPg) -> Co {
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Trustco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let mut cookies = vec![];
    for (who, role) in [("ann", "owner"), ("vic", "viewer"), ("ed", "editor")] {
        let u = gtm_auth::own::user_by_email(&db, &format!("{who}@trust.example"), who)
            .await
            .expect("user");
        sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, $3)")
            .bind(&u.id)
            .bind(&co)
            .bind(role)
            .execute(&db)
            .await
            .expect("role");
        cookies.push(format!(
            "gtm_sid={}",
            gtm_auth::own::start_session(&db, &u.id).await.expect("sid")
        ));
    }
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    let app = crate::api::routes(api.clone(), true);
    Co {
        db,
        co,
        owner: cookies[0].clone(),
        viewer: cookies[1].clone(),
        editor: cookies[2].clone(),
        api,
        app,
    }
}

async fn gtm_doc(db: &gtm_db::PgPool, co: &str) -> (Value, i32) {
    sqlx::query_as("select doc, version from company_state where company_id = $1 and key = 'gtm'")
        .bind(co)
        .fetch_one(db)
        .await
        .expect("doc")
}

fn soon(mins: i64) -> String {
    (chrono::Utc::now() + chrono::Duration::minutes(mins))
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}

/// A LinkedIn that counts posts and refuses pictures.
async fn linkedin(db: &gtm_db::PgPool, co: &str) -> (MockServer, Social) {
    let composio = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v3/tools/execute/proxy"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "data": { "id": "urn:li:share:1" }, "status": 201 })),
        )
        .expect(0)
        .mount(&composio)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v3/files/upload/request"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&composio)
        .await;
    gtm_connections::keys::save(db, co, "test-key")
        .await
        .expect("key");
    sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status, account_info) values ($1::uuid, 'linkedin', 'composio', 'ca_1', 'active', $2)")
        .bind(co)
        .bind(json!({ "urn": "urn:li:person:AbC", "name": "Sam Rivera", "pages": [] }))
        .execute(db)
        .await
        .expect("conn");
    let s = Social {
        linkedin: Arc::new(publish::Composio {
            db: db.clone(),
            base: composio.uri(),
        }),
        ..Social::from_env(db.clone())
    };
    (composio, s)
}

#[tokio::test]
async fn publishing_is_what_was_approved() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let c = company(&pg).await;
    let due = soon(-1);
    let doc = json!({ "social": { "posts": [
        { "id": "p1", "state": "scheduled", "slot": due, "account": "profile", "kind": "text", "text": "Renewals slip.", "log": [] },
        { "id": "p2", "state": "scheduled", "slot": due, "account": "profile", "kind": "image", "text": "With a picture.", "log": [] },
        { "id": "p3", "state": "scheduled", "slot": due, "account": "profile", "kind": "text", "infographicId": "ig1", "text": "An infographic.", "log": [] },
        { "id": "p4", "state": "review", "account": "profile", "kind": "text", "text": "A draft.", "log": [] },
    ], "infographics": [{ "id": "ig1", "versions": [{ "keys": ["missing/slide-1.png"] }], "cur": 0 }] } });
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'gtm', $2)")
        .bind(&c.co)
        .bind(&doc)
        .execute(&c.db)
        .await
        .expect("doc");

    // A viewer can't save the document at all; an editor can save but not schedule (that's an approval).
    let (d, v) = gtm_doc(&c.db, &c.co).await;
    let mut sched = d.clone();
    sched["social"]["posts"][3]["state"] = json!("scheduled");
    sched["social"]["posts"][3]["slot"] = json!(soon(60));
    let (s, r, _) = call(
        &c.app,
        "PUT",
        "/api/state",
        json!({ "key": "gtm", "doc": sched, "version": v, "company": c.co }),
        &c.viewer,
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{r}");
    // Editors here are owners' equals (own sign-in), so a member with only edit on Social stands in for "can edit,
    // can't approve": the gate itself.
    assert_eq!(
        crate::api::state::approval_in(Some(&d), &sched).as_deref(),
        Some("p4")
    );
    let mut text_edit = d.clone();
    text_edit["social"]["posts"][0]["text"] = json!("Changed after approval.");
    assert_eq!(
        crate::api::state::approval_in(Some(&d), &text_edit).as_deref(),
        Some("p1")
    );
    // The picture kept at approval is part of it; writing it down for a post scheduled before that is not a change.
    let with = |doc: &Value, keys: Value| {
        let mut x = doc.clone();
        x["social"]["posts"][2]["picture"] = json!({ "ig": "ig1", "keys": keys });
        x
    };
    let kept = with(&d, json!(["missing/slide-1.png"]));
    assert_eq!(crate::api::state::approval_in(Some(&d), &kept), None);
    let other = with(&d, json!(["another/slide-1.png"]));
    for before in [&d, &kept] {
        assert_eq!(
            crate::api::state::approval_in(Some(before), &other).as_deref(),
            Some("p3")
        );
    }
    let mut taken_back = d.clone();
    taken_back["social"]["posts"][0]["state"] = json!("review");
    assert_eq!(crate::api::state::approval_in(Some(&d), &taken_back), None);
    let (s, r, _) = call(
        &c.app,
        "PUT",
        "/api/state",
        json!({ "key": "gtm", "doc": sched, "version": v, "company": c.co }),
        &c.editor,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "an editor (admin) may approve: {r}");
    assert_eq!(
        gtm_doc(&c.db, &c.co).await.0["social"]["posts"][3]["state"],
        "scheduled"
    );

    // Unschedule: the stored copy at once, so the worker never posts it. A viewer can't.
    let (s, _, _) = call(
        &c.app,
        "POST",
        "/api/social/unschedule",
        json!({ "id": "p1" }),
        &c.viewer,
    )
    .await;
    assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, r, _) = call(
        &c.app,
        "POST",
        "/api/social/unschedule",
        json!({ "id": "p1" }),
        &c.owner,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let (d, v2) = gtm_doc(&c.db, &c.co).await;
    assert_eq!(d["social"]["posts"][0]["state"], "review");
    assert!(v2 > v);
    let (s, r, _) = call(
        &c.app,
        "POST",
        "/api/social/unschedule",
        json!({ "id": "p1" }),
        &c.owner,
    )
    .await;
    assert_eq!(
        (s, r["code"].as_str()),
        (StatusCode::CONFLICT, Some("not-scheduled"))
    );

    // The worker: p1 is off the schedule, and the picture posts fail without anything going to LinkedIn.
    let (composio, social) = linkedin(&c.db, &c.co).await;
    let out = publish::publish_due(&social, &c.co, chrono::Utc::now())
        .await
        .expect("publish");
    assert!(out.iter().all(|o| o.post_id != "p1"), "{out:?}");
    for id in ["p2", "p3"] {
        let o = out.iter().find(|o| o.post_id == id).expect(id);
        assert!(
            !o.ok && o.reason.contains("nothing was posted"),
            "{id}: {}",
            o.reason
        );
    }
    let (d, _) = gtm_doc(&c.db, &c.co).await;
    assert_eq!(d["social"]["posts"][1]["state"], "review");
    assert_eq!(d["social"]["posts"][2]["state"], "review");
    composio.verify().await;

    // A post being posted right now can't be unscheduled (it may already be on LinkedIn).
    sqlx::query(
        "insert into social_publishes (company_id, post_id, status) values ($1, 'p4', 'posting')",
    )
    .bind(&c.co)
    .execute(&c.db)
    .await
    .expect("claim");
    let (s, r, _) = call(
        &c.app,
        "POST",
        "/api/social/unschedule",
        json!({ "id": "p4" }),
        &c.owner,
    )
    .await;
    assert_eq!(
        (s, r["code"].as_str()),
        (StatusCode::CONFLICT, Some("posting")),
        "{r}"
    );
}

#[tokio::test]
async fn chat_draft_reaches_the_live_planner() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let c = company(&pg).await;
    let (s, r, _) = call(
        &c.app,
        "POST",
        "/api/a/linkedin.writePost",
        json!({ "about": "contract renewals" }),
        &c.owner,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let job = r["jobId"].as_str().expect("job").to_owned();
    crate::api::actions::runner::run_job(&c.api, &job)
        .await
        .expect("run");
    let (d, _) = gtm_doc(&c.db, &c.co).await;
    let posts = d["social"]["posts"].as_array().cloned().unwrap_or_default();
    assert_eq!(posts.len(), 1, "{d}");
    assert_eq!(
        posts[0]["state"], "review",
        "a draft for review, never scheduled"
    );
    assert!(posts[0]["text"].as_str().is_some_and(|t| !t.is_empty()));
    assert!(posts[0]["slot"].as_str().is_some());

    // Plan the week: planned posts in the same planner.
    let (_, r, _) = call(
        &c.app,
        "POST",
        "/api/a/linkedin.planWeek",
        json!({}),
        &c.owner,
    )
    .await;
    crate::api::actions::runner::run_job(&c.api, r["jobId"].as_str().expect("job"))
        .await
        .expect("run");
    let (d, _) = gtm_doc(&c.db, &c.co).await;
    let planned = d["social"]["posts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["state"] == "planned")
        .count();
    assert!(planned >= 1, "{d}");

    // A real company's chat is never offered the demo-only tools.
    let names: Vec<&str> = crate::api::actions::chat_tools::for_company("linkedin", &c.co)
        .iter()
        .map(|t| t.name)
        .collect();
    assert!(
        names.contains(&"linkedin_write_post") && !names.contains(&"linkedin_publish_due"),
        "{names:?}"
    );
}

#[tokio::test]
async fn first_run_pass_and_profile() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let c = company(&pg).await;

    // The first run's progress is kept and read back.
    let session = json!({ "step": "card", "items": [{ "kind": "chief", "text": "Hi" }], "url": "trust.example", "readId": "r1", "facts": { "sell": "Contracts" }, "edited": ["sell"], "crm": "hubspot", "goal": null, "pitched": false });
    let (s, r, _) = call(
        &c.app,
        "POST",
        "/api/a/frame.saveSetup",
        json!({ "agent": "chief", "part": "firstRun", "value": session }),
        &c.owner,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let (_, r, _) = call(
        &c.app,
        "GET",
        "/api/v/frame.setup?agent=chief&part=firstRun",
        Value::Null,
        &c.owner,
    )
    .await;
    let got = if r["summary"].is_object() {
        &r["summary"]
    } else {
        &r
    };
    assert_eq!(got["value"]["step"], "card", "{r}");
    assert_eq!(got["value"]["facts"]["sell"], "Contracts");

    // A sign-in that comes back to a browser without our session: the one-time pass lands it, once.
    let pass =
        crate::api::routes_small::new_connect_pass(&c.db, &c.co, "slack", "ann@trust.example")
            .await
            .expect("pass");
    let uri = format!(
        "/api/b/connections/return?tool=slack&co={}&pass={pass}&status=success",
        c.co
    );
    let (s, _, html) = call(&c.app, "GET", &uri, Value::Null, "").await;
    assert_eq!(s, StatusCode::OK, "{html}");
    assert!(html.contains("Go back to GTM Engineers"), "{html}");
    let rec = gtm_areas::b::records::get(&c.db, &c.co, "frame.CONNECTIONS", "slack")
        .await
        .expect("rec")
        .expect("saved");
    assert_eq!(rec["value"]["who"], "ann@trust.example");
    let (s, _, _) = call(&c.app, "GET", &uri, Value::Null, "").await;
    assert_eq!(s, StatusCode::UNAUTHORIZED, "a pass works once");
    let wrong =
        crate::api::routes_small::new_connect_pass(&c.db, &c.co, "slack", "ann@trust.example")
            .await
            .expect("pass");
    let (s, _, _) = call(
        &c.app,
        "GET",
        &format!(
            "/api/b/connections/return?tool=github&co={}&pass={wrong}",
            c.co
        ),
        Value::Null,
        "",
    )
    .await;
    assert_eq!(s, StatusCode::UNAUTHORIZED, "a pass is for its own tool");

    // A badge follows the real account: revoked at the provider shows off.
    sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status) values ($1::uuid, 'slack', 'composio', 'ca_9', 'revoked')")
        .bind(&c.co)
        .execute(&c.db)
        .await
        .expect("conn");
    let (_, r, _) = call(
        &c.app,
        "GET",
        "/api/v/frame.connections",
        Value::Null,
        &c.owner,
    )
    .await;
    let slack = r["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|x| x["id"] == "slack")
        .cloned()
        .unwrap_or_default();
    assert_eq!(slack["state"], "off", "{r}");

    // Agents' set-up comes from the company profile until an agent saves its own.
    let facts = json!({ "name": "Trustco", "site": "trust.example", "sell": "Contract software", "buyers": [{ "name": "Legal ops", "titles": ["General Counsel"], "industry": "SaaS" }],
        "proof": [], "competitors": [], "tone": "Plain", "topics": ["Contract risk"], "keywords": [], "market": "United States", "sources": {} });
    let (s, r, _) = call(
        &c.app,
        "POST",
        "/api/a/frame.confirmProfile",
        json!({ "facts": facts, "edited": [], "crm": null }),
        &c.owner,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let (_, r, _) = call(
        &c.app,
        "GET",
        "/api/v/frame.setup?agent=outbound&part=icps",
        Value::Null,
        &c.owner,
    )
    .await;
    let got = if r["summary"].is_object() {
        &r["summary"]
    } else {
        &r
    };
    assert_eq!(got["from"], "profile", "{r}");
    assert_eq!(got["saved"], true);
    assert_eq!(got["value"][0]["name"], "Legal ops", "{r}");
    let (_, r, _) = call(
        &c.app,
        "GET",
        "/api/v/frame.setup?agent=outbound&part=offers",
        Value::Null,
        &c.owner,
    )
    .await;
    let got = if r["summary"].is_object() {
        &r["summary"]
    } else {
        &r
    };
    assert_eq!(got["value"]["offer"], "Contract software", "{r}");

    // A key nothing reads is refused with where it really connects.
    let (s, r, _) = call(
        &c.app,
        "POST",
        "/api/a/frame.saveKey",
        json!({ "tool": "Mailchimp", "key": "abcdefgh12345678" }),
        &c.owner,
    )
    .await;
    assert_eq!(s, StatusCode::BAD_REQUEST, "{r}");
}

/// Saving an approval writes down who the post goes out as; a screen that doesn't know it yet
/// never loses it, an edit elsewhere isn't an approval, and choosing someone else on one post is.
#[tokio::test]
async fn an_approval_keeps_who_the_post_goes_out_as() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let c = company(&pg).await;
    let (sam, acme) = ("urn:li:person:AbC", "urn:li:organization:1");
    sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status, account_info) values ($1::uuid, 'linkedin', 'composio', 'ca_1', 'active', $2)")
        .bind(&c.co)
        .bind(json!({ "urn": sam, "name": "Sam Rivera", "pages": [{ "urn": acme, "name": "Acme" }] }))
        .execute(&c.db)
        .await
        .expect("conn");
    let draft = json!({ "social": { "posts": [{ "id": "p1", "state": "review", "slot": soon(60), "account": "profile", "kind": "text", "text": "Hi", "log": [] }] } });
    let save = |doc: Value, v: i32| {
        let c = &c;
        async move {
            let (s, r, _) = call(
                &c.app,
                "PUT",
                "/api/state",
                json!({ "key": "gtm", "doc": doc, "version": v, "company": c.co }),
                &c.owner,
            )
            .await;
            assert_eq!(s, StatusCode::OK, "{r}");
            r
        }
    };
    let r = save(draft.clone(), 0).await;
    assert!(r.get("doc").is_none(), "nothing was added: {r}");
    let mut sched = draft.clone();
    sched["social"]["posts"][0]["state"] = json!("scheduled");
    let r = save(sched.clone(), 1).await;
    let me = json!({ "urn": sam, "name": "Sam Rivera" });
    assert_eq!(r["doc"]["social"]["posts"][0]["postAs"], me, "{r}");

    // Post as changes. The screen's older copy (no author) is saved again: it's still Sam's.
    let (s, r, _) = call(
        &c.app,
        "POST",
        "/api/connections",
        json!({ "tool": "linkedin", "postAs": acme }),
        &c.owner,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let (d, v) = gtm_doc(&c.db, &c.co).await;
    assert_eq!(d["social"]["posts"][0]["postAs"], me);
    let mut older = sched.clone();
    older["social"]["voice"] = json!({ "tone": "plain" });
    save(older, v).await;
    let (d, v) = gtm_doc(&c.db, &c.co).await;
    assert_eq!(d["social"]["posts"][0]["postAs"], me);

    // Someone else on this one post is an approval; the same person written down is not.
    let mut other = d.clone();
    other["social"]["posts"][0]["postAs"] = json!({ "urn": acme, "name": "Acme" });
    assert_eq!(crate::api::state::approval_in(Some(&d), &d), None);
    assert_eq!(
        crate::api::state::approval_in(Some(&d), &other).as_deref(),
        Some("p1")
    );
    save(other, v).await;
    assert_eq!(
        gtm_doc(&c.db, &c.co).await.0["social"]["posts"][0]["postAs"]["urn"],
        acme
    );
}
