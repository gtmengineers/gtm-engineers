//! Node `pipeline/e2e-listplan4.ts` B–F, the running loop, on a real Postgres with the demo sending tool, the stand-in
//! writer and the cell worker: segments on sends and a paused segment held back; contacts mined from replies into
//! Review ("From a reply"); cost-per-lead rules (scale it, automatic pause with Undo, auto-pause off asks first);
//! Results by segment; circle back (who's left out, the card, one click and Undo, rewritten first lines, sent past
//! "already emailed"); paused plays and segments held in Review; one message per person.
//! Part A (reply text → contact, scale knobs) is in `obsend_vectors.rs`.

use chrono::Utc;
use gtm_areas::outbound::sender::{
    self as SND, CampaignSpec, ReceivedEmail, SenderEvent, events as EV, mock as DEMO,
};
use gtm_areas::outbound::{
    r#loop as LP, replies as RP, rules as R, send, settings as S, views as V,
};
use gtm_engine::tables::{self as T, ColumnSpec};
use serde_json::{Map, Value, json};
use sqlx::PgPool;
use std::time::Duration;

const Q4: &str = "c1a7e2d0-0000-4000-8000-000000000001";

struct Tb {
    t: String,
    person: uuid::Uuid,
    email: uuid::Uuid,
    line: uuid::Uuid,
}

async fn one(db: &PgPool, sql: &str, binds: &[&str]) -> Value {
    let mut q = sqlx::query_scalar::<_, Value>(sql);
    for b in binds {
        q = q.bind(*b);
    }
    q.fetch_one(db).await.expect(sql)
}
async fn maybe(db: &PgPool, sql: &str, binds: &[&str]) -> Option<Value> {
    let mut q = sqlx::query_scalar::<_, Value>(sql);
    for b in binds {
        q = q.bind(*b);
    }
    q.fetch_optional(db).await.expect(sql)
}
async fn count(db: &PgPool, sql: &str, binds: &[&str]) -> i64 {
    let mut q = sqlx::query_scalar::<_, i64>(sql);
    for b in binds {
        q = q.bind(*b);
    }
    q.fetch_one(db).await.expect(sql)
}
async fn play(db: &PgPool, ws: &str, name: &str, spec: Value) -> String {
    sqlx::query_scalar("insert into plays (workspace_id, name, template, status, trigger, spec, live_spec, live_trigger, version) values ($1::uuid,$2,'custom','live',$4,$3,$3,$4,1) returning id::text")
        .bind(ws).bind(name).bind(spec).bind(json!({ "type": "manual" })).fetch_one(db).await.expect("play")
}
async fn run_for(db: &PgPool, play: &str, t: &str, trigger: &str) {
    let r: String = sqlx::query_scalar("insert into play_runs (play_id, version, trigger, table_id, status) values ($1::uuid, 1, $3, $2::uuid, 'done') returning id::text")
        .bind(play).bind(t).bind(trigger).fetch_one(db).await.expect("run");
    sqlx::query("update tables set play_run_id = $2::uuid where id::text = $1")
        .bind(t)
        .bind(r)
        .execute(db)
        .await
        .expect("link");
}
async fn table(db: &PgPool, ws: &str, name: &str, play: &str) -> Tb {
    let t = T::create_table(db, ws, name, "company")
        .await
        .expect("table")
        .to_string();
    run_for(db, play, &t, "manual").await;
    let col = |key: &str, name: &str, kind: &str, config: Value| ColumnSpec {
        key: key.into(),
        name: name.into(),
        kind: kind.into(),
        config,
        run_condition: None,
    };
    let person = T::add_column(db, &t, &col("contact", "Contact", "input", json!({})))
        .await
        .expect("contact")
        .id;
    let email = T::add_column(
        db,
        &t,
        &col(
            "work_email",
            "Work email",
            "waterfall",
            json!({ "steps": [{ "op": "email.find", "input": {} }] }),
        ),
    )
    .await
    .expect("email")
    .id;
    let line = T::add_column(db, &t, &col("first_line", "First line", "ai", json!({ "prompt": "Write a first line to {{company}}", "context": { "company": "{{company}}" } }))).await.expect("line").id;
    Tb {
        t,
        person,
        email,
        line,
    }
}
/// name, email, company, industry → the new rows' ids.
async fn add_people(db: &PgPool, tb: &Tb, people: &[(&str, &str, &str, &str)]) -> Vec<String> {
    let recs: Vec<Value> = people.iter().map(|(_, e, c, ind)| json!({ "company": c, "domain": e.split('@').nth(1), "industry": ind })).collect();
    T::add_rows(db, &tb.t, &recs, "manual").await.expect("rows");
    let rows: Vec<String> =
        sqlx::query_scalar("select id::text from rows where table_id::text = $1 order by position")
            .bind(&tb.t)
            .fetch_all(db)
            .await
            .expect("ids");
    let fresh = rows[rows.len() - people.len()..].to_vec();
    for (i, r) in fresh.iter().enumerate() {
        let (name, email, company, _) = people[i];
        for (col, v) in [
            (
                tb.person,
                json!({ "display": name, "data": { "name": name, "title": "Practice owner" } }),
            ),
            (
                tb.email,
                json!({ "display": email, "data": { "email": email, "verified": "valid", "tried": ["email.find:hit"] } }),
            ),
            (
                tb.line,
                json!({ "display": format!("Saw {company} is growing"), "data": { "text": "x" } }),
            ),
        ] {
            sqlx::query("insert into cells (row_id, column_id, table_id, status, value, column_version) values ($1::uuid,$2,$3::uuid,'done',$4,1) on conflict (row_id, column_id) do update set value = excluded.value, status = 'done'")
                .bind(r).bind(col).bind(&tb.t).bind(v).execute(db).await.expect("cell");
        }
    }
    fresh
}
async fn picked(db: &PgPool, t: &str) -> Vec<Value> {
    send::review_rows(db, t)
        .await
        .expect("review")
        .iter()
        .map(|r| json!({ "row_id": r["row_id"], "first_line": r["first_line"] }))
        .collect()
}
async fn view(db: &PgPool, t: &str, name: &str, spec: Value) -> String {
    sqlx::query_scalar("insert into table_views (table_id, name, spec) values ($1::uuid, $2, $3) returning id::text").bind(t).bind(name).bind(spec).fetch_one(db).await.expect("view")
}
fn say(ws: &str, i: usize, from: &str, text: &str) {
    DEMO::mock_receive(
        ws,
        ReceivedEmail {
            id: format!("m{i}"),
            thread_id: Some(format!("th{i}")),
            mailbox: "a@fernway.io".into(),
            from: from.into(),
            subject: "Re: quick idea".into(),
            text: text.into(),
            campaign_id: Some(Q4.into()),
            at: Utc::now().to_rfc3339(),
            auto_reply: false,
            interest: None,
        },
    );
}
fn event(id: String, kind: &str, camp: &str, email: &str, days_ago: f64) -> SenderEvent {
    SenderEvent {
        external_id: Some(id),
        kind: kind.into(),
        campaign_id: Some(camp.into()),
        email: Some(email.into()),
        mailbox: Some("a@fernway.io".into()),
        step: Some(1.),
        variant: None,
        at: (Utc::now() - chrono::Duration::milliseconds((days_ago * 86_400_000.) as i64))
            .to_rfc3339(),
        payload: json!({}),
    }
}
async fn card(db: &PgPool, ws: &str, rule: &str, key: &str) -> Option<Value> {
    maybe(db, "select to_jsonb(c) from outbound_cards c where workspace_id::text = $1 and rule = $2 and key = $3", &[ws, rule, key]).await
}
async fn thread(db: &PgPool, ws: &str, pred: impl Fn(&Value) -> bool) -> Value {
    RP::inbox(db, ws).await.expect("inbox")["replies"]
        .as_array()
        .expect("replies")
        .iter()
        .find(|r| pred(r))
        .cloned()
        .expect("thread")
}
fn group<'a>(rv: &'a Value, play: &str) -> Option<&'a Value> {
    rv["groups"]
        .as_array()?
        .iter()
        .find(|g| g["play_id"] == play)
}
/// The cell worker until this table's cells settle.
async fn settle(db: &PgPool, t: &str) {
    let mut e = gtm_engine::executor::Engine::mock(db.clone());
    e.writer_connected = true;
    let runner = gtm_jobs::Runner::new(db.clone(), e.tasks(), 8, "loop-test");
    let stop = runner.stopper();
    let h = tokio::spawn(async move { runner.run().await });
    let done = tokio::time::timeout(Duration::from_secs(120), async {
        while count(db, "select count(*) from cells where table_id::text = $1 and status in ('queued','running')", &[t]).await > 0 {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    })
    .await;
    stop();
    h.await.expect("join").expect("runner");
    done.expect("cells settled");
}

#[tokio::test]
async fn running_loop() {
    gtm_areas::outbound::force_mock();
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let ws = T::create_workspace(&db, "Fernway")
        .await
        .expect("ws")
        .to_string();
    let ws = ws.as_str();
    let db = &db;
    SND::connect_sender(db, ws, "instantly", "test-key", "owner@test")
        .await
        .expect("connect");
    S::set_connection(db, ws, "claude", true)
        .await
        .expect("claude");
    let s = SND::sender_for(db, ws, "instantly")
        .await
        .expect("sender")
        .expect("connected");
    let q4 = json!({ "id": Q4, "name": "Q4 outbound" });
    let to_instantly = json!({ "source": { "type": "manual" }, "columns": [{ "key": "first_line", "kind": "ai" }], "destinations": [{ "type": "sequencer", "label": "Instantly", "config": { "app": "instantly" } }] });

    // ---- B) segments on sends ----
    let p = play(db, ws, "Dental owners", to_instantly.clone()).await;
    let ts = table(db, ws, "Dental owners · 9 Nov", &p).await;
    add_people(
        db,
        &ts,
        &[
            ("Ana Ruiz", "ana@acme.com", "Acme Dental", "Dental"),
            ("Ben Ode", "ben@beta.io", "Beta Dental", "Dental"),
            ("Cara Diaz", "cara@cora.com", "Cora Labs", "Software"),
            ("Dev Rao", "dev@delta.com", "Delta Soft", "Software"),
        ],
    )
    .await;
    let v = view(
        db,
        &ts.t,
        "Dental",
        json!({ "filters": [{ "col": "industry", "op": "is", "value": "Dental" }] }),
    )
    .await;
    let vref = format!("view:{v}");
    let r1 = send::send_rows(db, ws, &ts.t, "instantly", &q4, &picked(db, &ts.t).await)
        .await
        .expect("send 1");
    assert_eq!(r1["sent"], 4);
    let seg = |e: &'static str| async move {
        one(db, "select jsonb_build_object('segment', segment, 'segment_ref', segment_ref) from sends where email = $1", &[e]).await
    };
    assert_eq!(
        seg("ana@acme.com").await,
        json!({ "segment": "Dental", "segment_ref": vref })
    );
    assert_eq!(
        seg("cara@cora.com").await,
        json!({ "segment": null, "segment_ref": null }),
        "not in a saved view: no segment"
    );
    LP::do_action(
        db,
        ws,
        &json!({ "kind": "pause_segment", "ref": vref, "name": "Dental", "why": "test" }),
    )
    .await
    .expect("pause seg");
    add_people(
        db,
        &ts,
        &[
            ("Fay Moss", "fay@fox.com", "Fox Dental", "Dental"),
            ("Gil Park", "gil@gamma.com", "Gamma Soft", "Software"),
        ],
    )
    .await;
    let r2 = send::send_rows(db, ws, &ts.t, "instantly", &q4, &picked(db, &ts.t).await)
        .await
        .expect("send 2");
    assert_eq!(
        (&r2["sent"], &r2["skipped"]["segment_paused"]),
        (&json!(1), &json!(1)),
        "{r2}"
    );
    LP::do_action(db, ws, &json!({ "kind": "resume_segment", "ref": vref }))
        .await
        .expect("resume seg");
    assert!(LP::paused_refs(db, ws).await.expect("paused").is_empty());

    // ---- C) reply mining ----
    say(
        ws,
        1,
        "ana@acme.com",
        "I'm not the right person. Please reach out to Dana Lee, our Head of Operations, at dana.lee@acme.com",
    );
    say(
        ws,
        2,
        "ben@beta.io",
        "Ben is no longer with the company. Please contact mike@beta.io for anything ops.",
    );
    say(ws, 3, "cara@cora.com", "Wrong person, sorry");
    say(
        ws,
        4,
        "dev@delta.com",
        "Out of office until the 20th. In my absence contact Priya Shah (priya@delta.com).",
    );
    say(ws, 5, "gil@gamma.com", "I'm out of the office until Monday");
    let leads: Vec<String> = [
        "ana@acme.com",
        "ben@beta.io",
        "cara@cora.com",
        "dev@delta.com",
        "gil@gamma.com",
    ]
    .map(String::from)
    .to_vec();
    assert_eq!(
        RP::intake(db, ws, "instantly", &leads, None)
            .await
            .expect("intake"),
        5
    );
    let mined: Vec<Value> = sqlx::query_scalar("select to_jsonb(x) || jsonb_build_object('from_email', r.email, 'intent', r.intent, 'row_id', x.row_id::text, 'play_id', x.play_id::text, 'id', x.id::text) from outbound_reply_contacts x join outbound_replies r on r.id = x.reply_id order by r.email")
        .fetch_all(db).await.expect("mined");
    let by = |e: &str| {
        mined
            .iter()
            .find(|m| m["from_email"] == e)
            .cloned()
            .unwrap_or_else(|| panic!("mined {e}"))
    };
    assert_eq!(mined.len(), 4, "the plain out-of-office isn't mined");
    let ana = by("ana@acme.com");
    assert_eq!(
        [
            &ana["status"],
            &ana["name"],
            &ana["email"],
            &ana["title"],
            &ana["play_id"]
        ],
        [
            &json!("proposed"),
            &json!("Dana Lee"),
            &json!("dana.lee@acme.com"),
            &json!("Head of Operations"),
            &json!(p)
        ]
    );
    let ben = by("ben@beta.io");
    assert_eq!(
        [&ben["intent"], &ben["status"], &ben["name"]],
        [&json!("left"), &json!("proposed"), &json!("Mike")]
    );
    let dev = by("dev@delta.com");
    assert_eq!(
        [&dev["intent"], &dev["status"], &dev["name"]],
        [&json!("ooo"), &json!("proposed"), &json!("Priya Shah")]
    );
    let cara = by("cara@cora.com");
    assert_eq!(
        [&cara["status"], &cara["email"]],
        [&json!("none"), &Value::Null]
    );
    let ent = one(db, "select attrs from entities where workspace_id::text = $1 and kind = 'person' and key = 'dana.lee@acme.com'", &[ws]).await;
    assert_eq!(
        (&ent["source"], &ent["referred_by"]),
        (&json!("From a reply"), &json!("ana@acme.com"))
    );
    let dana_row = ana["row_id"].as_str().expect("dana row").to_owned();
    let data = one(
        db,
        "select data from rows where id::text = $1",
        &[&dana_row],
    )
    .await;
    assert_eq!(data["source"], "From a reply");
    assert_eq!(
        data["_segment"]["name"], "Dental",
        "keeps the segment of the person who named them"
    );
    let inbox = V::review_inbox(db, ws).await.expect("review");
    let g = group(&inbox, &p).expect("group");
    let rows = g["rows"].as_array().expect("rows");
    let dana = rows
        .iter()
        .find(|r| r["email"] == "dana.lee@acme.com")
        .expect("dana");
    assert_eq!(
        (&dana["name"], &dana["title"]),
        (&json!("Dana Lee"), &json!("Head of Operations"))
    );
    assert!(
        dana["first_line"]
            .as_str()
            .unwrap_or("")
            .starts_with("Hi Dana, Ana said you're the right person"),
        "{}",
        dana["first_line"]
    );
    assert!(
        rows.iter().any(|r| r["email"] == "priya@delta.com")
            && rows.iter().any(|r| r["email"] == "mike@beta.io")
    );
    let ana_reply = one(
        db,
        "select to_jsonb(id::text) from outbound_replies where email = 'ana@acme.com'",
        &[],
    )
    .await
    .as_str()
    .expect("id")
    .to_owned();
    RP::set_intent(db, ws, &ana_reply, &json!("wrong_person"))
        .await
        .expect("intent");
    assert_eq!(
        count(db, "select count(*) from outbound_reply_contacts", &[]).await,
        4
    );
    let needs = |sum: &Value, text: &str| {
        sum["needs"]
            .as_array()
            .is_some_and(|n| n.iter().any(|x| x["text"] == text))
    };
    let sum = V::summary(db, ws).await.expect("summary");
    assert!(
        needs(&sum, "3 new contacts from replies"),
        "{}",
        sum["needs"]
    );
    LP::remove_reply_contact(db, ws, ben["id"].as_str().expect("id"))
        .await
        .expect("undo mike");
    assert_eq!(
        count(
            db,
            "select count(*) from rows where id::text = $1",
            &[ben["row_id"].as_str().expect("row")]
        )
        .await,
        0
    );
    assert!(needs(
        &V::summary(db, ws).await.expect("summary"),
        "2 new contacts from replies"
    ));
    assert_eq!(
        thread(db, ws, |r| r["email"] == "ana@acme.com").await["mined"]["name"],
        "Dana Lee"
    );

    // ---- D) cost-per-lead rules ----
    let spec = |n: &str| CampaignSpec {
        name: n.into(),
        timezone: "America/New_York".into(),
        ..Default::default()
    };
    let cb = s.create_campaign(&spec("Broad SaaS")).await.expect("cB").0;
    s.start(&cb).await.expect("start");
    let cg = s
        .create_campaign(&spec("Ortho owners"))
        .await
        .expect("cG")
        .0;
    let gp = play(
        db,
        ws,
        "Ortho owners",
        json!({ "source": { "type": "search", "limit": 25 }, "columns": [], "destinations": [] }),
    )
    .await;
    let bp = play(db, ws, "Broad SaaS", json!({ "source": { "type": "search", "limit": 25 }, "columns": [], "destinations": [{ "type": "sequencer", "label": "Instantly", "config": { "app": "instantly", "campaign_id": cb } }] })).await;
    let bulk = |pl: String,
                name: &'static str,
                camp: String,
                n: usize,
                prefix: &'static str,
                seg: &'static str| async move {
        let t = T::create_table(db, ws, name, "company")
            .await
            .expect("table")
            .to_string();
        run_for(db, &pl, &t, "search").await;
        let v = view(
            db,
            &t,
            seg,
            json!({ "filters": [{ "col": "company", "op": "filled" }] }),
        )
        .await;
        let emails: Vec<String> = (0..n)
            .map(|i| format!("{prefix}{i}@{prefix}co{i}.com"))
            .collect();
        let recs: Vec<Value> = emails
            .iter()
            .map(|e| {
                let d = e.split('@').nth(1);
                json!({ "company": d, "domain": d })
            })
            .collect();
        T::add_rows(db, &t, &recs, "manual").await.expect("rows");
        let rows: Vec<String> = sqlx::query_scalar(
            "select id::text from rows where table_id::text = $1 order by position",
        )
        .bind(&t)
        .fetch_all(db)
        .await
        .expect("ids");
        sqlx::query("insert into sends (table_id, row_id, app, campaign_id, campaign_name, email, workspace_id, segment, segment_ref) select $1::uuid, r::uuid, 'instantly', $2, $3, e, $4::uuid, $5, $6 from unnest($7::text[], $8::text[]) as x(r, e)")
            .bind(&t).bind(&camp).bind(name).bind(ws).bind(seg).bind(format!("view:{v}")).bind(&rows).bind(&emails).execute(db).await.expect("sends");
        (t, emails, format!("view:{v}"))
    };
    let (gt, gemails, gref) = bulk(
        gp.clone(),
        "Ortho owners",
        cg.clone(),
        300,
        "g",
        "Ortho owners",
    )
    .await;
    let (_bt, bemails, bref) =
        bulk(bp.clone(), "Broad SaaS", cb.clone(), 2100, "b", "All SaaS").await;
    let evs = |camp: &str, emails: &[String], leads: usize| -> Vec<SenderEvent> {
        let mut v: Vec<SenderEvent> = emails
            .iter()
            .enumerate()
            .map(|(i, e)| event(format!("{camp}s{i}"), "sent", camp, e, 5.))
            .collect();
        v.extend(
            emails[..leads]
                .iter()
                .enumerate()
                .map(|(i, e)| event(format!("{camp}i{i}"), "interest", camp, e, 3.)),
        );
        v
    };
    EV::record_events(db, ws, "instantly", &evs(&cg, &gemails, 4))
        .await
        .expect("g events");
    EV::record_events(db, ws, "instantly", &evs(&cb, &bemails, 1))
        .await
        .expect("b events");
    R::evaluate(db, ws, Utc::now()).await.expect("evaluate");
    let scale = card(db, ws, "pcpl_scale", &format!("play:{gp}"))
        .await
        .expect("scale card");
    assert_eq!(
        [&scale["title"], &scale["next"], &scale["status"]],
        [
            &json!("Ortho owners: 1 lead per 75"),
            &json!("Scale it: 50 a run (now 25)"),
            &json!("open")
        ]
    );
    let pause = card(db, ws, "pcpl_pause", &format!("play:{bp}:1"))
        .await
        .expect("pause card");
    assert_eq!(
        (&pause["auto"], &pause["title"]),
        (&json!(true), &json!("Broad SaaS: paused"))
    );
    assert_eq!(
        pause["why"],
        "1 lead per 2,100 people over 2,100 sent (over 1,000 is broken)"
    );
    let play_status = |id: String| async move {
        one(
            db,
            "select to_jsonb(status) from plays where id::text = $1",
            &[&id],
        )
        .await
    };
    assert_eq!(play_status(bp.clone()).await, "paused");
    let active = |id: String| {
        let s = &s;
        async move {
            s.campaigns()
                .await
                .expect("camps")
                .into_iter()
                .find(|c| c["id"] == id.as_str())
                .expect("camp")["active"]
                == true
        }
    };
    assert!(!active(cb.clone()).await, "its own campaign paused too");
    let seg_pause = card(db, ws, "pcpl_pause", &format!("seg:{bref}:1"))
        .await
        .expect("seg pause");
    assert!(
        seg_pause["auto"] == true && seg_pause["title"] == "All SaaS: sending paused",
        "{seg_pause}"
    );
    assert!(
        LP::paused_refs(db, ws)
            .await
            .expect("paused")
            .contains(&bref)
    );
    assert_eq!(
        card(db, ws, "pcpl_scale", &format!("seg:{gref}"))
            .await
            .expect("seg scale")["action"]["href"],
        format!("/outbound/t/{gt}")
    );

    let id = |c: &Value| c["id"].as_str().expect("card id").to_owned();
    R::act_on_card(db, ws, &id(&scale), "do")
        .await
        .expect("scale");
    assert_eq!(
        one(
            db,
            "select live_spec from plays where id::text = $1",
            &[&gp]
        )
        .await["source"]["limit"],
        50
    );
    assert!(
        R::list_cards(db, ws, false)
            .await
            .expect("cards")
            .iter()
            .any(|c| c["id"] == scale["id"] && c["status"] == "done" && !c["undo"].is_null()),
        "a done card keeps its Undo"
    );
    R::act_on_card(db, ws, &id(&scale), "undo")
        .await
        .expect("undo scale");
    assert_eq!(
        one(
            db,
            "select live_spec from plays where id::text = $1",
            &[&gp]
        )
        .await["source"]["limit"],
        25
    );
    R::act_on_card(db, ws, &id(&pause), "undo")
        .await
        .expect("undo pause");
    assert_eq!(play_status(bp.clone()).await, "live");
    assert!(active(cb.clone()).await);
    R::act_on_card(db, ws, &id(&seg_pause), "undo")
        .await
        .expect("undo seg");
    assert!(
        !LP::paused_refs(db, ws)
            .await
            .expect("paused")
            .contains(&bref)
    );
    let again = R::evaluate(db, ws, Utc::now()).await.expect("again");
    assert!(
        !again
            .iter()
            .any(|c| c["rule"].as_str().unwrap_or("").starts_with("pcpl_")),
        "each card fires once"
    );

    // Auto-pause off: the same broken segment becomes a card that asks.
    let mut off = Map::new();
    off.insert("pcpl_auto_pause".into(), json!(false));
    S::save_setup(db, ws, off).await.expect("setup");
    sqlx::query("delete from outbound_cards where workspace_id::text = $1 and rule = 'pcpl_pause'")
        .bind(ws)
        .execute(db)
        .await
        .expect("delete");
    R::evaluate(db, ws, Utc::now()).await.expect("evaluate off");
    let ask = card(db, ws, "pcpl_pause", &format!("seg:{bref}:1"))
        .await
        .expect("ask");
    assert_eq!(
        (&ask["auto"], &ask["next"]),
        (&json!(false), &json!("Pause this segment"))
    );
    assert!(
        !LP::paused_refs(db, ws)
            .await
            .expect("paused")
            .contains(&bref)
    );
    assert_eq!(
        card(db, ws, "pcpl_pause", &format!("play:{bp}:1"))
            .await
            .expect("ask play")["next"],
        "Pause this play"
    );
    assert_eq!(play_status(bp.clone()).await, "live");
    R::act_on_card(db, ws, &id(&ask), "do")
        .await
        .expect("pause by hand");
    assert!(
        LP::paused_refs(db, ws)
            .await
            .expect("paused")
            .contains(&bref)
    );

    // Results: cost per lead by segment.
    let res = V::results(db, ws).await.expect("results");
    let sg = |n: &str| {
        res["segments"]
            .as_array()
            .and_then(|a| a.iter().find(|x| x["name"] == n))
            .cloned()
            .unwrap_or_else(|| panic!("segment {n}: {}", res["segments"]))
    };
    assert_eq!(sg("Ortho owners")["per_lead"], 75);
    assert_eq!(
        (&sg("All SaaS")["per_lead"], &sg("All SaaS")["sent"]),
        (&json!(2100), &json!(2100))
    );
    assert!(
        res["paused"]
            .as_array()
            .is_some_and(|a| a.contains(&json!(bref)))
    );
    assert_eq!(
        (&res["auto_pause"], &res["reply_contacts"]["found"]),
        (&json!(false), &json!(2))
    );

    // ---- E) circle back ----
    let cp = play(db, ws, "Clinic owners", to_instantly.clone()).await;
    let tc = table(db, ws, "Clinic owners · 20 Sep", &cp).await;
    let names: Vec<(String, String, String)> = (0..16)
        .map(|i| {
            (
                format!("Person {i}"),
                format!("p{i}@clinic{i}.com"),
                format!("Clinic {i}"),
            )
        })
        .collect();
    let people: Vec<(&str, &str, &str, &str)> = names
        .iter()
        .map(|(a, b, c)| (a.as_str(), b.as_str(), c.as_str(), "Dental"))
        .collect();
    let crows = add_people(db, &tc, &people).await;
    let cview = view(
        db,
        &tc.t,
        "Clinics",
        json!({ "filters": [{ "col": "company", "op": "contains", "value": "clinic" }] }),
    )
    .await;
    sqlx::query("insert into sends (table_id, row_id, app, campaign_id, campaign_name, email, workspace_id, first_line, segment, segment_ref, created_at) select $1::uuid, r::uuid, 'instantly', $2, 'Q4 outbound', e, $3::uuid, 'Saw your clinic is growing', 'Clinics', $4, now() - interval '43 days' from unnest($5::text[], $6::text[]) as x(r, e)")
        .bind(&tc.t).bind(Q4).bind(ws).bind(format!("view:{cview}")).bind(&crows).bind(names.iter().map(|n| n.1.clone()).collect::<Vec<_>>())
        .execute(db).await.expect("old sends");
    sqlx::query("insert into outbound_replies (workspace_id, app, external_id, email, intent, status, body) values ($1::uuid,'instantly','x3','p3@clinic3.com','interested','answered','Yes'), ($1::uuid,'instantly','x4','p4@clinic4.com','ooo','closed','Away')")
        .bind(ws).execute(db).await.expect("replies");
    S::add_do_not_contact(db, ws, &[json!("clinic5.com")])
        .await
        .expect("dnc");
    EV::record_events(
        db,
        ws,
        "instantly",
        &[
            event("cb1".into(), "bounce", Q4, "p0@clinic0.com", 42.),
            event("cb2".into(), "opt_out", Q4, "p1@clinic1.com", 41.),
            event("cb3".into(), "reply", Q4, "p2@clinic2.com", 41.),
        ],
    )
    .await
    .expect("cb events");
    let who = LP::circle_back_people(db, ws, &tc.t).await.expect("who");
    assert_eq!(
        who.left,
        json!({ "replied": 2, "bounced": 1, "opted_out": 2 })
    );
    assert_eq!(who.keep.len(), 11);
    assert!(
        who.keep.iter().any(|k| k.1 == "p4@clinic4.com"),
        "an out-of-office stays in"
    );
    R::evaluate(db, ws, Utc::now()).await.expect("evaluate cb");
    let cbc = card(db, ws, "circle_back", &tc.t)
        .await
        .expect("circle back card");
    assert_eq!(
        (&cbc["title"], &cbc["next"]),
        (
            &json!("Clinic owners: circle back"),
            &json!("Same list, new angle")
        )
    );
    let why = cbc["why"].as_str().unwrap_or("");
    assert!(
        regex::Regex::new(
            r"^11 people emailed .+, 6 weeks ago · 5 left out \(replied, bounced or opted out\)$"
        )
        .expect("re")
        .is_match(why),
        "{why}"
    );
    assert!(
        card(db, ws, "circle_back", &ts.t).await.is_none(),
        "a list sent today isn't due"
    );
    let sum = V::summary(db, ws).await.expect("summary");
    assert!(
        sum["loop"]["cards"]
            .as_array()
            .is_some_and(|c| c.iter().any(|x| x["id"] == cbc["id"])),
        "the card shows on Home"
    );

    let did = R::act_on_card(db, ws, &id(&cbc), "do")
        .await
        .expect("circle back");
    let nt_id = did["table_id"].as_str().expect("table_id").to_owned();
    let nt = one(db, "select jsonb_build_object('name', name, 'brief', brief, 'run', play_run_id::text) from tables where id::text = $1", &[&nt_id]).await;
    assert_eq!(nt["brief"]["circle_back"]["from"], tc.t.as_str());
    assert!(
        nt["name"]
            .as_str()
            .unwrap_or("")
            .starts_with("Clinic owners · new angle · "),
        "{}",
        nt["name"]
    );
    assert_eq!(
        one(
            db,
            "select to_jsonb(trigger) from play_runs where id::text = $1",
            &[nt["run"].as_str().expect("run")]
        )
        .await,
        "circle_back"
    );
    assert_eq!(
        count(
            db,
            "select count(*) from rows where table_id::text = $1",
            &[&nt_id]
        )
        .await,
        11
    );
    R::act_on_card(db, ws, &id(&cbc), "undo")
        .await
        .expect("undo cb");
    assert_eq!(
        count(
            db,
            "select count(*) from tables where id::text = $1",
            &[&nt_id]
        )
        .await,
        0
    );
    let cbk = LP::circle_back(db, ws, &tc.t)
        .await
        .expect("circle back again");
    let e = LP::circle_back(db, ws, &tc.t).await.expect_err("twice");
    assert!(e.to_string().contains("Already circled back"), "{e}");
    let ct = cbk["table_id"].as_str().expect("table").to_owned();
    settle(db, &ct).await;
    let ready = send::review_rows(db, &ct).await.expect("ready");
    assert_eq!(ready.len(), 11);
    let fl = ready[0]["first_line"].as_str().unwrap_or("");
    assert!(
        regex::Regex::new(r"^Hi \w+, a different thought since my last note")
            .expect("re")
            .is_match(fl),
        "{fl}"
    );
    let prev = one(db, "select c.value from cells c join columns col on col.id = c.column_id where col.table_id::text = $1 and col.key = 'previous_line' limit 1", &[&ct]).await;
    assert_eq!(prev["display"], "Saw your clinic is growing");
    let rv = V::review_inbox(db, ws).await.expect("review");
    assert!(rv["groups"].as_array().is_some_and(|g| {
        g.iter()
            .any(|x| x["table_id"] == ct.as_str() && x["play_id"] == cp.as_str())
    }));
    let picks: Vec<Value> = ready
        .iter()
        .map(|r| json!({ "row_id": r["row_id"], "first_line": r["first_line"] }))
        .collect();
    let sent = send::send_rows(db, ws, &ct, "instantly", &q4, &picks)
        .await
        .expect("send cb");
    assert_eq!(
        sent["sent"], 11,
        "emailed before only by the list it circles back: {sent}"
    );
    assert_eq!(
        one(
            db,
            "select to_jsonb(segment) from sends where table_id::text = $1 limit 1",
            &[&ct]
        )
        .await,
        "Clinics",
        "the segment carries over"
    );
    let e = LP::do_action(
        db,
        ws,
        &json!({ "kind": "drop_circle_back", "table_id": ct }),
    )
    .await
    .expect_err("drop");
    assert!(e.to_string().contains("sent already"), "{e}");

    // ---- F) paused play held in Review ----
    let hp = play(db, ws, "Held play", to_instantly.clone()).await;
    let th = table(db, ws, "Held play · 9 Nov", &hp).await;
    add_people(
        db,
        &th,
        &[
            ("Hal Ng", "hal@hco.com", "H Dental", "Dental"),
            ("Ivy Lo", "ivy@ico.com", "I Soft", "Software"),
            ("Jo Wu", "jo@jco.com", "J Dental", "Dental"),
        ],
    )
    .await;
    let before = V::review_inbox(db, ws).await.expect("review");
    assert_eq!(
        group(&before, &hp).expect("held group")["rows"]
            .as_array()
            .map(Vec::len),
        Some(3)
    );
    let (undo, _) = LP::do_action(db, ws, &json!({ "kind": "pause_play", "play_id": hp }))
        .await
        .expect("pause play");
    let pc: String = sqlx::query_scalar("insert into outbound_cards (workspace_id, rule, key, title, why, next, auto, undo, status) values ($1::uuid,'pcpl_pause',$2,'Held play: paused','1 lead per 2,400 people over 2,400 sent (over 1,000 is broken)','Rework the offer or the list, then resume',true,$3,'done') returning id::text")
        .bind(ws).bind(format!("play:{hp}:1")).bind(&undo).fetch_one(db).await.expect("card");
    let rv = V::review_inbox(db, ws).await.expect("review");
    assert!(
        group(&rv, &hp).is_none(),
        "a paused play's drafts aren't among drafts to approve"
    );
    let held = |rv: &Value, pred: &dyn Fn(&Value) -> bool| {
        rv["held"]
            .as_array()
            .and_then(|a| a.iter().find(|x| pred(x)).cloned())
    };
    let hg = held(&rv, &|x| x["kind"] == "play" && x["key"] == hp.as_str()).expect("held");
    assert_eq!(
        [&hg["name"], &hg["n"], &hg["why"]],
        [
            &json!("Held play"),
            &json!(3),
            &json!("1 lead per 2,400 people over 2,400 sent (over 1,000 is broken)")
        ]
    );
    assert_eq!(
        rv["count"].as_i64(),
        before["count"].as_i64().map(|n| n - 3),
        "held drafts leave the count"
    );
    assert_eq!(
        V::summary(db, ws).await.expect("summary")["review"],
        rv["count"],
        "the badge is the same count"
    );
    let e = send::send_rows(db, ws, &th.t, "instantly", &q4, &picked(db, &th.t).await)
        .await
        .expect_err("held send");
    assert!(e.to_string().contains("the play is paused"), "{e}");
    LP::resume_held(db, ws, "play", &hp).await.expect("resume");
    assert_eq!(play_status(hp.clone()).await, "live");
    assert_eq!(
        one(
            db,
            "select to_jsonb(status) from outbound_cards where id::text = $1",
            &[&pc]
        )
        .await,
        "undone"
    );
    let rv = V::review_inbox(db, ws).await.expect("review");
    assert_eq!(
        group(&rv, &hp).expect("back")["rows"]
            .as_array()
            .map(Vec::len),
        Some(3)
    );
    assert_eq!(rv["held"].as_array().map(Vec::len), Some(0));
    // Paused by hand (no card): "Skip these" with Undo; then resume.
    LP::do_action(db, ws, &json!({ "kind": "pause_play", "play_id": hp }))
        .await
        .expect("pause by hand");
    let hg = held(&V::review_inbox(db, ws).await.expect("review"), &|x| {
        x["key"] == hp.as_str()
    })
    .expect("held by hand");
    assert_eq!(hg["why"], "Paused");
    let ids: Vec<String> = hg["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .map(|x| x["row_id"].as_str().unwrap_or("").to_owned())
        .collect();
    V::skip_many(db, ws, &ids, Some("Paused play"), false)
        .await
        .expect("skip");
    let rv = V::review_inbox(db, ws).await.expect("review");
    assert!(
        rv["held"].as_array().is_some_and(Vec::is_empty) && group(&rv, &hp).is_none(),
        "skipped: gone from Review"
    );
    V::skip_many(db, ws, &ids, None, true)
        .await
        .expect("unskip");
    assert_eq!(
        V::review_inbox(db, ws).await.expect("review")["held"][0]["n"],
        3,
        "Undo brings them back, still held"
    );
    LP::resume_held(db, ws, "play", &hp)
        .await
        .expect("resume 2");
    // A paused segment: its drafts held, the rest of the play's drafts stay.
    let hv = view(
        db,
        &th.t,
        "Dental",
        json!({ "filters": [{ "col": "industry", "op": "is", "value": "Dental" }] }),
    )
    .await;
    LP::do_action(db, ws, &json!({ "kind": "pause_segment", "ref": format!("view:{hv}"), "name": "Dental clinics", "why": "No lead from 2,000 people sent" })).await.expect("pause seg");
    let rv = V::review_inbox(db, ws).await.expect("review");
    let hs = held(&rv, &|x| x["kind"] == "segment").expect("held seg");
    assert_eq!(
        [&hs["name"], &hs["n"], &hs["why"]],
        [
            &json!("Dental clinics"),
            &json!(2),
            &json!("No lead from 2,000 people sent")
        ]
    );
    assert_eq!(
        group(&rv, &hp).expect("rest")["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .map(|r| r["email"].clone())
            .collect::<Vec<_>>(),
        vec![json!("ivy@ico.com")]
    );
    LP::resume_held(db, ws, "segment", &format!("view:{hv}"))
        .await
        .expect("resume seg");
    assert_eq!(
        group(&V::review_inbox(db, ws).await.expect("review"), &hp).expect("all")["rows"]
            .as_array()
            .map(Vec::len),
        Some(3)
    );

    // ---- F) one message per person ----
    RP::set_named(db, ws, &ana_reply, "dana.lee@acme.com")
        .await
        .expect("named");
    let ana_t = thread(db, ws, |r| r["id"] == ana_reply.as_str()).await;
    assert_eq!(
        (&ana_t["taken"]["kind"], &ana_t["taken"]["label"]),
        (&json!("review"), &json!("Already drafted in Review"))
    );
    let e = RP::send_reply(db, ws, &ana_reply, "Hi Dana, Ana suggested I reach out.")
        .await
        .expect_err("taken");
    assert!(e.to_string().contains("Already drafted in Review"), "{e}");
    V::skip(db, &dana_row, Some("Answer in the thread"))
        .await
        .expect("skip dana");
    assert!(thread(db, ws, |r| r["id"] == ana_reply.as_str()).await["taken"].is_null());
    RP::send_reply(db, ws, &ana_reply, "Hi Dana, Ana suggested I reach out.")
        .await
        .expect("thread send");
    V::unskip(db, &dana_row).await.expect("unskip dana");
    let rv = V::review_inbox(db, ws).await.expect("review");
    let d_row = rv["groups"]
        .as_array()
        .expect("groups")
        .iter()
        .flat_map(|g| g["rows"].as_array().cloned().unwrap_or_default())
        .find(|r| r["row_id"] == dana_row.as_str())
        .expect("dana row");
    assert!(
        d_row["in_thread"]
            .as_str()
            .unwrap_or("")
            .starts_with("/outbound/inbox?r="),
        "{}",
        d_row["in_thread"]
    );
    let e = send::send_rows(
        db,
        ws,
        &ts.t,
        "instantly",
        &q4,
        &[json!({ "row_id": dana_row, "first_line": "x" })],
    )
    .await
    .expect_err("in thread");
    assert!(e.to_string().contains("already in a reply thread"), "{e}");
    // Mining: someone with a Review draft (Fay, held back earlier) doesn't get a second draft.
    say(
        ws,
        6,
        "gil@gamma.com",
        "I'm not the right person. Please reach out to Fay Moss at fay@fox.com",
    );
    RP::intake(db, ws, "instantly", &["gil@gamma.com".into()], None)
        .await
        .expect("intake fay");
    let fay = one(db, "select jsonb_build_object('status', x.status, 'play_id', x.play_id::text, 'row_id', x.row_id) from outbound_reply_contacts x join outbound_replies r on r.id = x.reply_id where r.external_id = 'm6'", &[]).await;
    assert_eq!(
        [&fay["status"], &fay["play_id"], &fay["row_id"]],
        [&json!("in_review"), &json!(p), &Value::Null]
    );
    assert_eq!(
        count(
            db,
            "select count(*) from rows where data->>'email' = 'fay@fox.com'",
            &[]
        )
        .await,
        0,
        "no second row for Fay"
    );
    assert_eq!(
        thread(db, ws, |r| r["email"] == "gil@gamma.com"
            && r["intent"] == "wrong_person")
        .await["taken"]["label"],
        "Already drafted in Review"
    );
    // Mining: someone a thread answer already went to isn't drafted again.
    let cara_reply = one(
        db,
        "select to_jsonb(id::text) from outbound_replies where email = 'cara@cora.com'",
        &[],
    )
    .await
    .as_str()
    .expect("id")
    .to_owned();
    RP::set_named(db, ws, &cara_reply, "zoe@cora.com")
        .await
        .expect("named zoe");
    RP::send_reply(db, ws, &cara_reply, "Hi Zoe, Cara suggested I reach out.")
        .await
        .expect("to zoe");
    say(
        ws,
        7,
        "dev@delta.com",
        "Not me, please contact Zoe Park at zoe@cora.com",
    );
    RP::intake(db, ws, "instantly", &["dev@delta.com".into()], None)
        .await
        .expect("intake zoe");
    let zoe = one(db, "select to_jsonb(x.status) from outbound_reply_contacts x join outbound_replies r on r.id = x.reply_id where r.external_id = 'm7'", &[]).await;
    assert_eq!(zoe, "in_thread");
    let dev_t = thread(db, ws, |r| {
        r["email"] == "dev@delta.com" && r["intent"] == "wrong_person"
    })
    .await;
    assert_eq!(dev_t["taken"]["label"], "Already in this thread");
    // Never-contact stays excluded.
    let dev_id = dev_t["id"].as_str().expect("id").to_owned();
    RP::set_named(db, ws, &dev_id, "x@clinic5.com")
        .await
        .expect("named never");
    assert_eq!(
        thread(db, ws, |r| r["id"] == dev_id.as_str()).await["taken"]["kind"],
        "never"
    );
    let e = RP::send_reply(db, ws, &dev_id, "Hi")
        .await
        .expect_err("never");
    assert!(e.to_string().contains("never-contact"), "{e}");
}
