//! Node `pipeline/e2e-results.ts` B–D on a real Postgres with the demo sending tool: 2,600 people's events once,
//! numbers by campaign / variant / mailbox / week, the nine rules once each (bounce over 10% pauses by itself, undo
//! resumes; stop variant A and undo; pause the burned mailbox), the reply inbox (drafts + alerts for hot replies, "no"
//! closed and on never-contact), Send in the thread once, wrong person, opt-out, out of office, Not now snoozes, the
//! reply clock alerts once, Results and Home. Part A (40 sample replies, slots, snooze) is in `obsend_vectors.rs`.

use chrono::{Datelike, Duration, Utc};
use gtm_areas::outbound::sender::{
    self as SND, CampaignSpec, ReceivedEmail, SenderEvent, events as EV, mock as DEMO,
};
use gtm_areas::outbound::{metrics as M, replies as RP, rules as R, settings as S, views as V};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::HashSet;

struct P {
    email: String,
    camp: String,
    variant: Option<&'static str>,
    bx: String,
}
fn rnd(i: usize, salt: u64) -> f64 {
    let mut x = (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ salt.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 31;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 29;
    (x % 1000) as f64 / 1000.
}
fn ev(n: &mut usize, kind: &str, p: &P, at: chrono::DateTime<Utc>) -> SenderEvent {
    *n += 1;
    SenderEvent {
        external_id: Some(format!("e{n}")),
        kind: kind.into(),
        campaign_id: Some(p.camp.clone()),
        email: Some(p.email.clone()),
        mailbox: Some(p.bx.clone()),
        step: Some(1.),
        variant: None,
        at: at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        payload: json!({}),
    }
}
async fn one(db: &PgPool, sql: &str, binds: &[&str]) -> Value {
    let mut q = sqlx::query_scalar::<_, Value>(sql);
    for b in binds {
        q = q.bind(*b);
    }
    q.fetch_one(db).await.expect(sql)
}
fn get<'a>(v: &'a [(String, M::Numbers)], k: &str) -> &'a M::Numbers {
    &v.iter()
        .find(|(a, _)| a == k)
        .unwrap_or_else(|| panic!("no group {k}"))
        .1
}

#[tokio::test]
async fn results_rules_and_replies() {
    gtm_areas::outbound::force_mock();
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let ws = gtm_engine::tables::create_workspace(&db, "Fernway")
        .await
        .expect("ws")
        .to_string();
    SND::connect_sender(&db, &ws, "instantly", "test-key", "owner@test")
        .await
        .expect("connect");
    S::set_connection(&db, &ws, "slack", true)
        .await
        .expect("slack");
    S::set_connection(&db, &ws, "claude", true)
        .await
        .expect("claude");
    let s = SND::sender_for(&db, &ws, "instantly")
        .await
        .expect("sender")
        .expect("connected");
    let camps = s.campaigns().await.expect("camps");
    let (c1, c2) = (
        camps[0]["id"].as_str().expect("c1").to_owned(),
        camps[1]["id"].as_str().expect("c2").to_owned(),
    );
    let spec = |name: &str| CampaignSpec {
        name: name.into(),
        timezone: "America/New_York".into(),
        ..Default::default()
    };
    let c3 = s.create_campaign(&spec("Bouncy list")).await.expect("c3").0;
    s.start(&c3).await.expect("start c3");
    let c4 = s.create_campaign(&spec("Spam check")).await.expect("c4").0;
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

    // A plan with two variants, so variant numbers and the variant rules have something to read.
    let plan = one(&db, "insert into campaign_plans (workspace_id, scope, name, status, approved_at) values ($1::uuid, 'table:x', 'Ops leads', 'approved', now()) returning to_jsonb(id::text)", &[&ws]).await;
    let plan = plan.as_str().expect("plan").to_owned();
    sqlx::query("insert into campaign_variants (plan_id, key, framework, cta, status, position) values ($1::uuid,'A',2,'soft','on',0), ($1::uuid,'B',5,'soft','on',1)")
        .bind(&plan).execute(&db).await.expect("variants");

    // People and their sends: c1 1,200 (A/B), c2 600, c3 200 (very bouncy), c4 600 (no replies).
    let t = gtm_engine::tables::create_table(&db, &ws, "Ops leads", "company")
        .await
        .expect("table")
        .to_string();
    let boxes: Vec<String> = s
        .mailboxes()
        .await
        .expect("boxes")
        .into_iter()
        .map(|m| m.email)
        .collect();
    let mut people: Vec<P> = vec![];
    for (n, camp, prefix, variants) in [
        (1200, &c1, "p", true),
        (600, &c2, "q", false),
        (200, &c3, "r", false),
        (600, &c4, "s", false),
    ] {
        for i in 0..n {
            people.push(P {
                email: format!("{prefix}{i}@co{i}.com"),
                camp: camp.clone(),
                variant: variants.then_some(if i % 2 == 1 { "B" } else { "A" }),
                bx: boxes[i % boxes.len()].clone(),
            });
        }
    }
    let recs: Vec<Value> = people
        .iter()
        .map(|p| {
            let d = p.email.split('@').nth(1).unwrap_or("");
            json!({ "company": d, "domain": d })
        })
        .collect();
    gtm_engine::tables::add_rows(&db, &t, &recs, "manual")
        .await
        .expect("rows");
    let rows: Vec<String> =
        sqlx::query_scalar("select id::text from rows where table_id::text = $1 order by position")
            .bind(&t)
            .fetch_all(&db)
            .await
            .expect("ids");
    let cname = |c: &str| {
        if c == c1 {
            "Q4 outbound"
        } else if c == c2 {
            "Hiring signals"
        } else if c == c3 {
            "Bouncy list"
        } else {
            "Spam check"
        }
    };
    sqlx::query(
        "insert into sends (table_id, row_id, app, campaign_id, campaign_name, email, workspace_id, variant, plan_id)
         select $1::uuid, r::uuid, 'instantly', c, cn, e, $2::uuid, v, case when v is null then null else $3::uuid end
           from unnest($4::text[], $5::text[], $6::text[], $7::text[], $8::text[]) as x(r, c, cn, e, v)",
    )
    .bind(&t).bind(&ws).bind(&plan).bind(&rows)
    .bind(people.iter().map(|p| p.camp.clone()).collect::<Vec<_>>())
    .bind(people.iter().map(|p| cname(&p.camp).to_owned()).collect::<Vec<_>>())
    .bind(people.iter().map(|p| p.email.clone()).collect::<Vec<_>>())
    .bind(people.iter().map(|p| p.variant.map(str::to_owned)).collect::<Vec<_>>())
    .execute(&db).await.expect("sends");
    sqlx::query("insert into outbound_campaigns (workspace_id, app, external_id, name) values ($1::uuid,'instantly',$2,'Bouncy list'), ($1::uuid,'instantly',$3,'Spam check')")
        .bind(&ws).bind(&c3).bind(&c4).execute(&db).await.expect("outbound_campaigns");

    // Events over the last 18 days. c1: B replies more, one mailbox with no replies; c2 4% bounces; c3 12.5%.
    let now = Utc::now();
    let days = |d: f64| now - Duration::milliseconds((d * 86_400_000.) as i64);
    let burned = boxes[3].clone();
    let mut n = 0;
    let mut evs: Vec<SenderEvent> = vec![];
    for (i, p) in people.iter().enumerate() {
        let age = (18 - (i % 18)) as f64;
        evs.push(ev(&mut n, "sent", p, days(age)));
        if p.camp == c1 {
            if p.bx != burned && rnd(i, 1) < if p.variant == Some("B") { 0.1 } else { 0.04 } {
                evs.push(ev(&mut n, "reply", p, days(age - 0.5)));
            }
            if rnd(i, 2) < 0.012 {
                evs.push(ev(&mut n, "bounce", p, days(age)));
            }
        }
        if p.camp == c2 && i % 25 == 0 {
            evs.push(ev(&mut n, "bounce", p, days(age)));
        }
        if p.camp == c3 && i % 8 == 0 {
            evs.push(ev(&mut n, "bounce", p, days(age)));
        }
    }
    // Positive replies come from the inbox: the demo tool's received mail for c1's repliers.
    let repliers: Vec<SenderEvent> = evs.iter().filter(|e| e.kind == "reply").cloned().collect();
    for (i, e) in repliers.iter().enumerate() {
        let p = people
            .iter()
            .find(|x| Some(&x.email) == e.email.as_ref())
            .expect("person");
        let text = if p.variant == Some("B") {
            if i % 2 == 1 {
                "Sounds interesting, tell me more"
            } else {
                "Yes, interested"
            }
        } else if i % 3 == 0 {
            "Yes, interested"
        } else {
            "Not interested"
        };
        DEMO::mock_receive(
            &ws,
            ReceivedEmail {
                id: format!("m{i}"),
                thread_id: Some(format!("th{i}")),
                mailbox: e.mailbox.clone().unwrap_or_default(),
                from: e.email.clone().unwrap_or_default(),
                subject: "quick idea".into(),
                text: text.into(),
                campaign_id: e.campaign_id.clone(),
                at: e.at.clone(),
                auto_reply: false,
                interest: None,
            },
        );
    }
    for chunk in evs.chunks(500) {
        EV::record_events(&db, &ws, "instantly", chunk)
            .await
            .expect("events");
    }
    assert!(evs.len() >= 2400, "{} events", evs.len());
    assert_eq!(
        EV::record_events(&db, &ws, "instantly", &evs[..200])
            .await
            .expect("again"),
        0,
        "the same events again count once"
    );

    let ev60 = M::load_events(&db, &ws, 60).await.expect("load");
    let by_camp = M::numbers_by(&db, &ws, "campaign", &ev60)
        .await
        .expect("by campaign");
    let n1 = get(&by_camp, &c1);
    assert_eq!(n1.contacts, 1200.);
    let c1_repliers: HashSet<&String> = repliers
        .iter()
        .filter(|e| e.campaign_id.as_ref() == Some(&c1))
        .filter_map(|e| e.email.as_ref())
        .collect();
    assert_eq!(n1.replies, c1_repliers.len() as f64);
    assert!(
        n1.positive > 0. && n1.per_lead.is_some_and(|x| x > 10.),
        "{n1:?}"
    );
    assert!((get(&by_camp, &c3).bounce_rate - 0.125).abs() < 0.01);
    let by_var = M::numbers_by(&db, &ws, "variant", &ev60)
        .await
        .expect("by variant");
    let (va, vb) = (
        get(&by_var, &format!("{plan}|A")),
        get(&by_var, &format!("{plan}|B")),
    );
    assert!(
        vb.positive_rate > va.positive_rate * 1.3,
        "B {} vs A {}",
        vb.positive_rate,
        va.positive_rate
    );
    let by_box = M::numbers_by(&db, &ws, "mailbox", &ev60)
        .await
        .expect("by mailbox");
    assert_eq!(get(&by_box, &burned).replies, 0.);
    assert!(
        M::numbers_by(&db, &ws, "week", &ev60)
            .await
            .expect("weeks")
            .len()
            >= 3
    );

    // ---- C) rules ----
    // A sudden drop on c2: replies only from people sent 5–16 days ago, none in the last 3 days, and 60 more sent then.
    let c2early: Vec<&P> = people
        .iter()
        .enumerate()
        .filter(|(k, p)| {
            let age = 18 - (k % 18);
            p.camp == c2 && (5..=16).contains(&age) && k % 4 == 0
        })
        .map(|(_, p)| p)
        .collect();
    let extra: Vec<SenderEvent> = (0..60)
        .map(|i| {
            let p = P {
                email: format!("qx{i}@cox{i}.com"),
                camp: c2.clone(),
                variant: None,
                bx: boxes[i % boxes.len()].clone(),
            };
            let mut e = ev(&mut n, "sent", &p, days(1.));
            e.external_id = Some(format!("dx{i}"));
            e
        })
        .collect();
    EV::record_events(&db, &ws, "instantly", &extra)
        .await
        .expect("extra sent");
    let early: Vec<SenderEvent> = c2early
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let mut e = ev(&mut n, "reply", p, days(4.));
            e.external_id = Some(format!("d{i}"));
            e
        })
        .collect();
    EV::record_events(&db, &ws, "instantly", &early)
        .await
        .expect("early replies");
    // Segment done: the plan's emails are all sent and the last push was 12 days ago.
    sqlx::query(
        "update sends set created_at = now() - interval '12 days' where plan_id = $1::uuid",
    )
    .bind(&plan)
    .execute(&db)
    .await
    .expect("age sends");
    let monday = now - Duration::days(i64::from(now.weekday().num_days_from_monday()));
    R::evaluate(&db, &ws, now).await.expect("evaluate");
    R::evaluate(&db, &ws, monday)
        .await
        .expect("evaluate monday");
    let cards: Vec<(String, String, bool, String)> = sqlx::query_as("select rule, key, auto, status from outbound_cards where workspace_id::text = $1 order by rule")
        .bind(&ws).fetch_all(&db).await.expect("cards");
    let rules: HashSet<&str> = cards.iter().map(|c| c.0.as_str()).collect();
    for want in [
        "spam",
        "bounce",
        "bounce_stop",
        "variant_early",
        "winner",
        "mailbox",
        "segment_done",
        "weekly",
        "drop",
    ] {
        assert!(rules.contains(want), "rule {want} didn't fire: {rules:?}");
    }
    let stop = cards
        .iter()
        .find(|c| c.0 == "bounce_stop")
        .expect("bounce_stop");
    assert!(stop.2 && stop.3 == "done", "{stop:?}");
    assert!(!active(c3.clone()).await, "paused in the tool");
    R::evaluate(&db, &ws, now).await.expect("again");
    R::evaluate(&db, &ws, monday).await.expect("again monday");
    let count: i64 =
        sqlx::query_scalar("select count(*) from outbound_cards where workspace_id::text = $1")
            .bind(&ws)
            .fetch_one(&db)
            .await
            .expect("count");
    assert_eq!(count as usize, cards.len(), "each card fires once");

    let id = |rule: &'static str| {
        let (db, ws) = (db.clone(), ws.clone());
        async move {
            sqlx::query_scalar::<_, String>(
                "select id::text from outbound_cards where workspace_id::text = $1 and rule = $2",
            )
            .bind(ws)
            .bind(rule)
            .fetch_one(&db)
            .await
            .expect(rule)
        }
    };
    R::act_on_card(&db, &ws, &id("bounce_stop").await, "undo")
        .await
        .expect("undo stop");
    assert!(active(c3.clone()).await, "undo resumes");
    let variant_a = || {
        let (db, plan) = (db.clone(), plan.clone());
        async move {
            sqlx::query_scalar::<_, String>(
                "select status from campaign_variants where plan_id::text = $1 and key = 'A'",
            )
            .bind(plan)
            .fetch_one(&db)
            .await
            .expect("A")
        }
    };
    R::act_on_card(&db, &ws, &id("variant_early").await, "do")
        .await
        .expect("stop A");
    assert_eq!(variant_a().await, "stopped");
    R::act_on_card(&db, &ws, &id("variant_early").await, "undo")
        .await
        .expect("undo A");
    assert_eq!(variant_a().await, "on");
    let box_cards: Vec<(String, String)> = sqlx::query_as("select id::text, key from outbound_cards where workspace_id::text = $1 and rule = 'mailbox'").bind(&ws).fetch_all(&db).await.expect("box cards");
    assert_eq!(
        box_cards
            .iter()
            .map(|c| c.1.split(':').nth(1).unwrap_or("").to_owned())
            .collect::<Vec<_>>(),
        vec![burned.clone()],
        "only the burned mailbox"
    );
    R::act_on_card(&db, &ws, &box_cards[0].0, "do")
        .await
        .expect("pause mailbox");
    assert!(DEMO::mock_mailbox_state(&ws).0.contains(&burned));
    R::act_on_card(&db, &ws, &id("spam").await, "dismiss")
        .await
        .expect("dismiss");

    // ---- D) replies ----
    let inbox = RP::inbox(&db, &ws).await.expect("inbox");
    let replies = inbox["replies"].as_array().expect("replies").clone();
    assert_eq!(replies.len(), repliers.len());
    let hot: Vec<&Value> = replies.iter().filter(|r| r["status"] == "open").collect();
    assert!(
        !hot.is_empty()
            && hot
                .iter()
                .all(|r| r["draft"].as_str().is_some_and(|d| !d.is_empty())
                    && !r["alerted_at"].is_null()),
        "hot replies have drafts and alerts"
    );
    let noes: Vec<&Value> = replies.iter().filter(|r| r["intent"] == "no").collect();
    assert!(!noes.is_empty() && noes.iter().all(|r| r["status"] == "closed"));
    let dnc = S::excluded_domains(&db, &ws).await.expect("dnc");
    assert!(
        noes.iter()
            .all(|r| dnc.contains(r["email"].as_str().unwrap_or(""))),
        "no → never-contact"
    );

    let r1 = hot[0];
    let r1id = r1["id"].as_str().expect("id");
    RP::send_reply(&db, &ws, r1id, r1["draft"].as_str().expect("draft"))
        .await
        .expect("send");
    let sent = DEMO::mock_replies(&ws).last().cloned().expect("sent");
    let at = repliers
        .iter()
        .position(|e| e.email.as_deref() == r1["email"].as_str())
        .expect("replier");
    assert_eq!(sent.reply_to, format!("m{at}"));
    assert_eq!(Some(sent.mailbox.as_str()), r1["mailbox"].as_str());
    assert!(sent.subject.starts_with("Re: "), "{}", sent.subject);
    let again = RP::send_reply(&db, &ws, r1id, "again")
        .await
        .expect_err("twice");
    assert!(again.to_string().contains("Already answered"), "{again}");

    // Wrong person, opt-out, out of office through intake.
    let lead = |e: &str, text: &str, i: usize| {
        DEMO::mock_receive(
            &ws,
            ReceivedEmail {
                id: format!("x{i}"),
                thread_id: Some(format!("tx{i}")),
                mailbox: boxes[0].clone(),
                from: e.into(),
                subject: "quick idea".into(),
                text: text.into(),
                campaign_id: Some(c1.clone()),
                at: Utc::now().to_rfc3339(),
                auto_reply: false,
                interest: None,
            },
        );
        e.to_owned()
    };
    let w = lead(
        "p2@co2.com",
        "Not me. Talk to dana@co2.com, she handles this.",
        1,
    );
    let o = lead("p4@co4.com", "pass", 2);
    let a = lead("p6@co6.com", "I'm out of the office until Monday", 3);
    RP::intake(
        &db,
        &ws,
        "instantly",
        &[w.clone(), o.clone(), a.clone()],
        None,
    )
    .await
    .expect("intake");
    let row = |e: String| {
        let (db, ws) = (db.clone(), ws.clone());
        async move {
            sqlx::query_scalar::<_, Value>("select to_jsonb(r) from outbound_replies r where workspace_id::text = $1 and email = $2 order by received_at desc limit 1")
                .bind(ws).bind(e).fetch_one(&db).await.expect("reply row")
        }
    };
    let wr = row(w.clone()).await;
    assert_eq!(
        (&wr["intent"], &wr["named_email"]),
        (&json!("wrong_person"), &json!("dana@co2.com"))
    );
    assert!(
        wr["draft"]
            .as_str()
            .is_some_and(|d| d.starts_with("Hi Dana")),
        "{}",
        wr["draft"]
    );
    RP::send_reply(
        &db,
        &ws,
        wr["id"].as_str().expect("id"),
        wr["draft"].as_str().expect("draft"),
    )
    .await
    .expect("send wrong person");
    let ws2 = DEMO::mock_replies(&ws).last().cloned().expect("sent");
    assert_eq!(
        (ws2.to, ws2.cc),
        (
            vec!["dana@co2.com".to_owned()],
            vec!["p2@co2.com".to_owned()]
        )
    );
    let or = row(o.clone()).await;
    assert_eq!(
        (&or["intent"], &or["status"]),
        (&json!("opt_out"), &json!("closed"))
    );
    assert!(
        S::excluded_domains(&db, &ws)
            .await
            .expect("dnc")
            .contains(&o)
    );
    assert_eq!(row(a).await["intent"], "ooo");
    // "Not now" is later, not never. Unless their email's own opt-out line offered those words: then it's a stop.
    sqlx::query("update sends s set body = 'Hi. Wrong person? Reply \"not now\" and I''ll stop.' from tables t where t.id = s.table_id and t.workspace_id::text = $1 and s.email = 'p12@co12.com'")
        .bind(&ws).execute(&db).await.expect("their email");
    let later = lead("p10@co10.com", "Not now.", 4);
    let told = lead("p12@co12.com", "not now", 5);
    RP::intake(&db, &ws, "instantly", &[later.clone(), told.clone()], None)
        .await
        .expect("intake");
    let l = row(later.clone()).await;
    assert_eq!(
        (&l["intent"], &l["status"], l["snooze_until"].is_null()),
        (&json!("not_now"), &json!("snoozed"), false)
    );
    assert_eq!(row(told.clone()).await["intent"], "opt_out");
    let never = S::excluded_domains(&db, &ws).await.expect("dnc");
    assert!(!never.contains(&later) && never.contains(&told));

    // Change the intent in one click; the clock.
    let other = hot
        .iter()
        .find(|r| r["status"] == "open" && r["id"] != r1["id"])
        .expect("another");
    let changed = RP::set_intent(
        &db,
        &ws,
        other["id"].as_str().expect("id"),
        &json!("not_now"),
    )
    .await
    .expect("set intent");
    assert_eq!(
        (&changed["status"], &changed["intent_by"]),
        (&json!("snoozed"), &json!("person")),
        "{changed}"
    );
    let late = RP::reply_clock(&db, Utc::now() + Duration::minutes(6))
        .await
        .expect("clock");
    assert!(late["late"].as_u64().is_some_and(|n| n > 0), "{late}");
    assert_eq!(
        RP::reply_clock(&db, Utc::now() + Duration::minutes(7))
            .await
            .expect("clock again")["late"],
        0,
        "the second alert goes once"
    );
    assert!(
        M::median_reply_minutes(&db, &ws)
            .await
            .expect("median")
            .is_some()
    );

    // Results and Home read the same numbers.
    let res = V::results(&db, &ws).await.expect("results");
    assert!(
        res["total"].as_f64().is_some_and(|x| x > 2000.),
        "{}",
        res["total"]
    );
    assert!(res["campaigns"].as_array().is_some_and(|c| c.len() >= 4));
    assert!(res["cards"].as_array().is_some_and(|c| !c.is_empty()));
    let sum = V::summary(&db, &ws).await.expect("summary");
    assert!(
        sum["needs"].as_array().is_some_and(|n| n
            .iter()
            .any(|x| x["text"].as_str().is_some_and(|t| t.contains("to answer")))),
        "{}",
        sum["needs"]
    );
    assert!(
        sum["inbox_hot"].as_u64().is_some_and(|n| n > 0),
        "{}",
        sum["inbox_hot"]
    );
}
