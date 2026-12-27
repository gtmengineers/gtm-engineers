//! Node `pipeline/e2e-sending.ts` on a real Postgres with the demo sending tool: A) the planner's exact numbers and
//! the ramp schedule B) the ramp tick (caps set in the tool, the reserve left out, same day / skip / pause change
//! nothing, step-back by itself when replies fall, Undo) C) domain checks D) ICPs, won deals → pattern, segments
//! E) bookings (Calendly and Cal.com bodies, confirmation and reminders in the reply thread, cancel, show rate).

use chrono::{Duration, NaiveDate, Utc};
use gtm_areas::outbound::sender::{
    self as SND, ReceivedEmail, SenderEvent, events as EV, mock as DEMO,
};
use gtm_areas::outbound::{
    bookings as B, health as H, icps as I, planner as PL, ramp as RA, replies as RP, rules as R,
    send, settings as S,
};
use serde_json::{Value, json};

fn d(s: &str) -> NaiveDate {
    s.parse().expect("date")
}

#[test]
fn planner_numbers() {
    let p200 = PL::plan_sending(
        &json!({ "perDay": 200, "mix": "google", "reserve": false, "prewarmed": true, "start": "2026-11-09" }),
        d("2026-11-09"),
    );
    assert_eq!(
        (&p200["mailboxes"]["total"], &p200["domains"]["total"]),
        (&json!(14), &json!(5))
    );
    assert_eq!(
        p200["ready"], "2026-11-20",
        "1 day to settle + the ramp to 15 a mailbox"
    );
    let p1000 = PL::plan_sending(
        &json!({ "perDay": 1000, "mix": "google", "reserve": false, "prewarmed": true }),
        d("2026-11-09"),
    );
    assert_eq!(
        (&p1000["mailboxes"]["total"], &p1000["domains"]["total"]),
        (&json!(67), &json!(23))
    );
    assert_eq!(
        (&p1000["cost"][0]["monthly"], &p1000["cost"][0]["yearly"]),
        (&json!(670), &json!(345))
    );
    let fresh = PL::plan_sending(
        &json!({ "perDay": 200, "mix": "google", "reserve": true, "prewarmed": false, "start": "2026-11-09" }),
        d("2026-11-09"),
    );
    assert_eq!(
        (&fresh["mailboxes"]["reserve"], &fresh["ready"]),
        (&json!(14), &json!("2026-12-04"))
    );
    let mixed = PL::plan_sending(
        &json!({ "perDay": 200, "mix": "mixed", "reserve": false, "prewarmed": true }),
        d("2026-11-09"),
    );
    assert_eq!(
        (
            &mixed["mailboxes"]["microsoft"],
            &mixed["mailboxes"]["google"]
        ),
        (&json!(34), &json!(7))
    );
    let r = json!({ "start_date": "2026-11-01", "warmup_days": 15, "start_cap": 5, "step": 1, "target": 15 });
    assert_eq!(
        [
            RA::planned_cap(&r, d("2026-11-10")),
            RA::planned_cap(&r, d("2026-11-18")),
            RA::planned_cap(&r, d("2026-12-30"))
        ],
        [0., 7., 15.]
    );
}

#[tokio::test]
async fn ramp_domains_icps_bookings() {
    gtm_areas::outbound::force_mock();
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let db = &db;
    let ws = gtm_engine::tables::create_workspace(db, "Fernway")
        .await
        .expect("ws")
        .to_string();
    let ws = ws.as_str();
    SND::connect_sender(db, ws, "instantly", "test-key", "owner@test")
        .await
        .expect("connect");
    let s = SND::sender_for(db, ws, "instantly")
        .await
        .expect("sender")
        .expect("connected");
    let boxes: Vec<String> = s
        .mailboxes()
        .await
        .expect("boxes")
        .into_iter()
        .map(|m| m.email)
        .collect();
    let now = Utc::now();
    let iso = |t: chrono::DateTime<Utc>| t.format("%Y-%m-%d").to_string();
    let today = iso(now);
    let ago = |n: i64| iso(now - Duration::days(n));
    let limit = |b: &str| DEMO::mock_mailbox_state(ws).1.get(b).copied();

    // ---- B) ramp ----
    let ramp = RA::save_ramp(db, ws, &json!({ "name": "All mailboxes", "mailboxes": boxes, "start_date": ago(2), "warmup_days": 0, "reserve": [boxes[11]] })).await.expect("ramp");
    // Over 30 a day: said once, then the person's number stands, up to what a mailbox can send.
    let over = |n: i64, ok: bool| {
        let r = json!({ "id": ramp["id"], "name": "All mailboxes", "mailboxes": boxes, "start_date": ago(2), "warmup_days": 0, "reserve": [boxes[11]], "target": n, "over_ok": ok });
        async move { RA::save_ramp(db, ws, &r).await }
    };
    let e = over(45, false).await.expect_err("asks");
    assert!(e.to_string().contains("often lands in spam"), "{e}");
    assert_eq!(over(45, true).await.expect("their number")["target"], 45);
    assert!(over(5000, true).await.is_err());
    over(15, false).await.expect("back");
    let with = |extra: Value| {
        let mut r = ramp.clone();
        for (k, v) in extra.as_object().expect("obj") {
            r[k] = v.clone();
        }
        r["mailboxes"] = json!(boxes);
        r["reserve"] = json!([boxes[11]]);
        r
    };
    let ch = RA::ramp_tick(db, Some(ws), now).await.expect("tick");
    assert_eq!(ch.len(), 11, "11 caps changed, the reserve left alone");
    assert!(ch.iter().all(|c| c["to"] == 7), "{}", json!(ch));
    assert_eq!((limit(&boxes[0]), limit(&boxes[11])), (Some(7.), None));
    assert_eq!(
        RA::ramp_tick(db, Some(ws), now).await.expect("again").len(),
        0,
        "same day again changes nothing"
    );
    RA::save_ramp(
        db,
        ws,
        &with(json!({ "start_date": ago(3), "skip_until": today })),
    )
    .await
    .expect("skip");
    assert_eq!(
        RA::ramp_tick(db, Some(ws), now)
            .await
            .expect("skipped")
            .len(),
        0,
        "skipped today"
    );
    RA::save_ramp(
        db,
        ws,
        &with(json!({ "start_date": ago(3), "skip_until": null, "paused": true })),
    )
    .await
    .expect("pause");
    assert_eq!(
        RA::ramp_tick(db, Some(ws), now)
            .await
            .expect("paused")
            .len(),
        0,
        "paused"
    );
    RA::save_ramp(
        db,
        ws,
        &with(json!({ "start_date": ago(3), "skip_until": null, "paused": false })),
    )
    .await
    .expect("resume");
    let ch = RA::ramp_tick(db, Some(ws), now).await.expect("step");
    assert!(ch.len() == 11 && ch[0]["to"] == 8, "{}", json!(ch));
    assert!(
        !send::new_campaign(db, ws, "instantly", "Ramp test")
            .await
            .expect("campaign")["id"]
            .is_null()
    );

    // Step-back: the step up 3 days ago, then the group's reply rate falls from 10% to under 2%.
    sqlx::query("update outbound_ramp_log set day = $2::date, from_cap = 7, to_cap = 8 where ramp_id::text = $1")
        .bind(ramp["id"].as_str().expect("id")).bind(ago(3)).execute(db).await.expect("log");
    let mut evs: Vec<SenderEvent> = vec![];
    let mut n = 0;
    for i in 0..220 {
        let before = i < 110;
        let at = (now - Duration::days(if before { 6 } else { 1 })).to_rfc3339();
        let mk = |id: String, kind: &str| SenderEvent {
            external_id: Some(id),
            kind: kind.into(),
            campaign_id: Some("c1".into()),
            email: Some(format!("x{i}@co.com")),
            mailbox: Some(boxes[i % 11].clone()),
            step: Some(1.),
            variant: None,
            at: at.clone(),
            payload: json!({}),
        };
        evs.push(mk(format!("s{n}"), "sent"));
        n += 1;
        if if before { i % 10 == 0 } else { i % 60 == 0 } {
            evs.push(mk(format!("r{n}"), "reply"));
            n += 1;
        }
    }
    EV::record_events(db, ws, "instantly", &evs)
        .await
        .expect("events");
    let ch = RA::ramp_tick(db, Some(ws), now).await.expect("step back");
    assert!(
        !ch.is_empty()
            && ch
                .iter()
                .all(|c| c["to"] == 7 && c["reason"] == "step_back"),
        "{}",
        json!(ch.iter().take(2).collect::<Vec<_>>())
    );
    let card: Value = sqlx::query_scalar("select to_jsonb(c) from outbound_cards c where workspace_id::text = $1 and rule = 'ramp_back'").bind(ws).fetch_one(db).await.expect("card");
    assert!(card["auto"] == true && !card["undo"].is_null(), "{card}");
    R::act_on_card(db, ws, card["id"].as_str().expect("id"), "undo")
        .await
        .expect("undo");
    assert_eq!(
        limit(&boxes[0]),
        Some(8.),
        "undo: back on the planned schedule"
    );

    // ---- C) domain checks ----
    let hl = H::check_workspace(db, ws).await.expect("health");
    assert_eq!(hl.len(), 3);
    let bad: Vec<&Value> = hl
        .iter()
        .filter(|x| x["ok"] != true)
        .map(|x| &x["domain"])
        .collect();
    assert_eq!(bad, vec![&json!("fernwayhq.com")]);
    let n: i64 = sqlx::query_scalar(
        "select count(*) from outbound_cards where workspace_id::text = $1 and rule = 'domain'",
    )
    .bind(ws)
    .fetch_one(db)
    .await
    .expect("domain card");
    assert!(n > 0);

    // ---- D) ICPs ----
    S::save_icp(db, ws, &json!({ "offer": "contract management", "industries": ["Professional services", "Software"], "employees_min": 11, "employees_max": 200, "countries": ["United States"], "titles": ["Head of Operations"] })).await.expect("icp");
    let icps = I::list_icps(db, ws, false).await.expect("icps");
    assert_eq!(icps.len(), 1);
    let first = icps[0]["id"].as_str().expect("id").to_owned();
    let second = I::save_icp_row(db, ws, &json!({ "name": "Legal ops at law firms", "fields": { "industries": ["Legal"], "employees_min": 20, "employees_max": 500, "countries": ["United States", "Canada"], "titles": ["Director of Legal Ops"], "pains": ["Missed renewals"] } }))
        .await.expect("second")["id"].as_str().expect("id").to_owned();
    let dup = I::duplicate_icp(db, ws, &second).await.expect("dup");
    assert_eq!(dup["name"], "Legal ops at law firms (copy)");
    I::archive_icp(db, ws, dup["id"].as_str().expect("id"), true)
        .await
        .expect("archive dup");
    assert_eq!(I::list_icps(db, ws, false).await.expect("icps").len(), 2);
    I::archive_icp(db, ws, &first, true)
        .await
        .expect("archive first");
    assert_eq!(
        S::get_settings(db, ws).await.expect("settings")["icp"]["industries"],
        json!(["Legal"]),
        "the first active ICP is mirrored for plays"
    );
    I::archive_icp(db, ws, &first, false)
        .await
        .expect("restore first");
    I::archive_icp(db, ws, &second, true)
        .await
        .expect("archive second");
    let e = I::archive_icp(db, ws, &first, true)
        .await
        .expect_err("last");
    assert!(e.to_string().contains("at least one"), "{e}");
    I::archive_icp(db, ws, &second, false)
        .await
        .expect("restore second");

    let mut deals = vec![
        [
            "Northwind Legal",
            "northwind.com",
            "Professional services",
            "45",
            "United States",
            "14000",
            "Head of Operations",
        ]
        .map(String::from),
        [
            "Marlow Health",
            "marlow.com",
            "Healthcare",
            "300",
            "United States",
            "22000",
            "COO",
        ]
        .map(String::from),
    ];
    for i in 0..10 {
        deals.push([
            format!("Firm {i}"),
            format!("firm{i}.com"),
            (if i % 4 == 0 {
                "Software"
            } else {
                "Professional services"
            })
            .into(),
            (30 + i * 15).to_string(),
            (if i % 5 == 0 {
                "Canada"
            } else {
                "United States"
            })
            .into(),
            (10000 + i * 1000).to_string(),
            (if i % 3 == 0 {
                "COO"
            } else {
                "Head of Operations"
            })
            .into(),
        ]);
    }
    let deals: Vec<Value> = deals.iter().map(|[c, dm, ind, emp, co, amt, t]| json!({ "Company": c, "Domain": dm, "Industry": ind, "Employees": emp, "Country": co, "Amount": amt, "Buyer title": t })).collect();
    assert_eq!(I::import_deals(db, ws, &deals).await.expect("deals"), 12);
    let pat = I::deal_pattern(db, ws).await.expect("pattern");
    assert_eq!(
        (&pat["deals"], &pat["industries"][0]["name"]),
        (&json!(12), &json!("Professional services"))
    );
    let has = |k: &str, v: &str| {
        pat["proposal"][k]
            .as_array()
            .is_some_and(|a| a.contains(&json!(v)))
    };
    assert!(
        has("industries", "Professional services") && has("titles", "Head of Operations"),
        "{}",
        pat["proposal"]
    );

    let seg = I::suggest_segments(db, ws, &first).await.expect("segments");
    let segs = seg["segments"].as_array().expect("segments");
    assert!(
        segs.len() >= 4
            && segs
                .iter()
                .all(|x| x["contacts"].as_f64().is_some_and(|c| c > 0.)),
        "{}",
        json!(segs)
    );
    I::pick_segment(db, ws, segs[0]["id"].as_str().expect("id"), true)
        .await
        .expect("pick 0");
    I::pick_segment(db, ws, segs[1]["id"].as_str().expect("id"), true)
        .await
        .expect("pick 1");
    let seg2 = I::list_segments(db, ws, &first).await.expect("list");
    assert_eq!(seg2["picked"], 2);
    assert_eq!(
        seg2["per_day_quarter"].as_f64(),
        seg2["contacts"].as_f64().map(|c| (c / 63.).ceil())
    );
    let again = I::suggest_segments(db, ws, &first).await.expect("again");
    assert_eq!(
        again["segments"]
            .as_array()
            .expect("segs")
            .iter()
            .filter(|x| x["picked"] == true)
            .count(),
        2,
        "picked segments survive a new suggestion"
    );
    let other = I::suggest_segments(db, ws, &second).await.expect("other");
    assert!(
        other["segments"]
            .as_array()
            .expect("segs")
            .iter()
            .all(|x| x["name"].as_str().unwrap_or("").contains("Legal"))
            && other["picked"] == 0,
        "the second ICP keeps its own segments"
    );

    // ---- E) bookings ----
    let (src, cal) = B::parse_booking(&json!({ "event": "invitee.created", "payload": { "email": "Ana@Acme.com", "name": "Ana Ruiz", "uri": "https://api.calendly.com/x/1", "scheduled_event": { "start_time": "2026-12-01T15:00:00Z" } } })).expect("calendly");
    assert_eq!(
        (src, cal.email.as_str(), cal.cancelled),
        ("calendly", "ana@acme.com", false)
    );
    let (src, cc) = B::parse_booking(&json!({ "triggerEvent": "BOOKING_CANCELLED", "payload": { "uid": "u1", "startTime": "2026-12-01T15:00:00Z", "attendees": [{ "email": "b@b.com" }] } })).expect("cal");
    assert_eq!((src, cc.cancelled), ("cal", true));

    // A reply thread to answer in.
    DEMO::mock_receive(
        ws,
        ReceivedEmail {
            id: "m1".into(),
            thread_id: Some("t1".into()),
            mailbox: boxes[0].clone(),
            from: "ana@acme.com".into(),
            subject: "quick idea".into(),
            text: "Thursday 10am works".into(),
            campaign_id: Some("c1".into()),
            at: now.to_rfc3339(),
            auto_reply: false,
            interest: None,
        },
    );
    RP::intake(db, ws, "instantly", &["ana@acme.com".into()], None)
        .await
        .expect("intake");
    let start = now + Duration::days(2);
    let bin = |id: &str, email: &str, name: Option<&str>, at: chrono::DateTime<Utc>| B::BookingIn {
        external_id: id.into(),
        email: email.into(),
        name: name.map(String::from),
        starts_at: at.to_rfc3339(),
        cancelled: false,
        company: None,
    };
    let bk = B::record_booking(
        db,
        ws,
        "calendly",
        &bin("ev1", "ana@acme.com", Some("Ana Ruiz"), start),
    )
    .await
    .expect("booking")
    .expect("booked");
    let bid = bk["id"].as_str().expect("id").to_owned();
    let kinds: Vec<String> = sqlx::query_scalar(
        "select kind from outbound_reminders where booking_id::text = $1 order by due_at",
    )
    .bind(&bid)
    .fetch_all(db)
    .await
    .expect("reminders");
    assert_eq!(kinds, ["confirm", "24h", "4h", "1h", "10m"]);
    assert_eq!(
        B::reminders_tick(db, Utc::now()).await.expect("tick")["sent"],
        1
    );
    let conf = DEMO::mock_replies(ws)
        .last()
        .cloned()
        .expect("confirmation");
    assert_eq!(
        (conf.reply_to.as_str(), conf.mailbox.as_str()),
        ("m1", boxes[0].as_str())
    );
    assert!(conf.text.contains("you're booked for"), "{}", conf.text);
    assert_eq!(
        B::reminders_tick(db, start - Duration::hours(23))
            .await
            .expect("tick 24h")["sent"],
        1
    );
    assert!(
        DEMO::mock_replies(ws)
            .last()
            .expect("24h")
            .text
            .contains("tomorrow")
    );
    let intent: String = sqlx::query_scalar("select intent from outbound_replies where workspace_id::text = $1 and email = 'ana@acme.com'").bind(ws).fetch_one(db).await.expect("intent");
    assert_eq!(intent, "meeting");

    B::cancel_booking(db, ws, &bid).await.expect("cancel");
    let left: Vec<String> = sqlx::query_scalar("select status from outbound_reminders where booking_id::text = $1 and kind in ('4h','1h','10m')").bind(&bid).fetch_all(db).await.expect("left");
    assert_eq!(left, ["cancelled", "cancelled", "cancelled"]);
    assert_eq!(
        B::reminders_tick(db, start).await.expect("tick at start")["sent"],
        0
    );

    for i in 0..5 {
        let b = B::record_booking(
            db,
            ws,
            "manual",
            &bin(
                &format!("p{i}"),
                &format!("p{i}@x.com"),
                None,
                now - Duration::days(1),
            ),
        )
        .await
        .expect("past")
        .expect("booked");
        B::mark_show(db, ws, b["id"].as_str().expect("id"), i < 4)
            .await
            .expect("show");
    }
    assert_eq!(B::show_rate(db, ws).await.expect("rate").0, Some(0.8));
}
