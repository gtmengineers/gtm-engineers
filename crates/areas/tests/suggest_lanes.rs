//! Proactive suggestions that keep reading but speak rarely, on a real Postgres with fixed clocks: the noise rules
//! (tiny numbers never fire, far outside the usual swing, settled days only, two weeks for a drop, silence during a
//! re-sync or a known change), lanes, caps, cool-downs, quiet hours, weekends and the "while you were away" roll-up,
//! each answer's effect, the CRM / Search Console / site / newsletter watchers, one story per account, the AI step's
//! number check, the 90-day preview, steering in words, a failing watcher pausing, and demotion after 3 dismissals.
use chrono::{DateTime, Duration, NaiveDate, Utc};
use gtm_areas::b::ViewQuery;
use gtm_areas::b::suggest as S;
use gtm_areas::b::suggest_deliver::{self as D, Ai, Writer};
use gtm_areas::b::suggest_learn as L;
use gtm_areas::b::suggest_more as M;
use gtm_db::testing::TempPg;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

const CO: &str = "00000000-0000-4000-8000-0000000000e1";

async fn db() -> Option<(TempPg, sqlx::PgPool)> {
    let pg = TempPg::start().await?;
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    gtm_areas::wh::store::ensure_partitions(&db, 13, 3)
        .await
        .expect("partitions");
    company(&db, CO).await;
    Some((pg, db))
}
async fn company(db: &sqlx::PgPool, id: &str) {
    sqlx::query(
        "insert into workspaces (id, name, tz) values ($1::uuid, 'Fernway', 'America/New_York')",
    )
    .bind(id)
    .execute(db)
    .await
    .expect("company");
}
fn t(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .expect("time")
        .with_timezone(&Utc)
}
/// Wednesday Dec 23, 10:00 in New York.
fn wed() -> DateTime<Utc> {
    t("2026-12-23T15:00:00Z")
}
async fn w<'a>(db: &'a sqlx::PgPool, co: &'a str, now: DateTime<Utc>) -> S::W<'a> {
    let p = D::prefs(db, co).await.expect("prefs");
    S::W {
        db,
        co,
        now,
        tz: "America/New_York".into(),
        watchers: p.watchers,
        known: p.known,
    }
}
/// An open card, as a watcher would have left it.
async fn card(
    db: &sqlx::PgPool,
    co: &str,
    kind: &str,
    subject: &str,
    urgent: bool,
    title: &str,
    at: DateTime<Utc>,
) -> String {
    let agent = kind.split('.').next().unwrap_or("abm");
    sqlx::query_scalar(
        "insert into suggestions (company_id, agent, kind, subject_key, title, why, source, action, urgent, day, created_at, updated_at)
         values ($1::uuid, $2, $3, $4, $5, 'Seen in your data on Dec 22.', '', $6, $7, $8, $9, $9) returning id::text",
    )
    .bind(co)
    .bind(agent)
    .bind(kind)
    .bind(subject)
    .bind(title)
    .bind(json!({ "label": "Open it", "open": { "agent": agent, "panel": "", "params": {} } }))
    .bind(urgent)
    .bind(at.date_naive())
    .bind(at)
    .fetch_one(db)
    .await
    .expect("card")
}
async fn deliver(
    db: &sqlx::PgPool,
    co: &str,
    now: DateTime<Utc>,
    prev: Option<DateTime<Utc>>,
) -> D::Delivered {
    deliver_with(db, co, now, prev, &D::Sizes::new(), None).await
}
async fn deliver_with(
    db: &sqlx::PgPool,
    co: &str,
    now: DateTime<Utc>,
    prev: Option<DateTime<Utc>>,
    sizes: &D::Sizes,
    wr: Option<&Writer>,
) -> D::Delivered {
    let p = D::prefs(db, co).await.expect("prefs");
    let w = w(db, co, now).await;
    D::deliver(&w, &p, prev, sizes, 6, false, wr)
        .await
        .expect("deliver")
}
/// (kind, lane, held, notify, text)
async fn inbox(db: &sqlx::PgPool, co: &str) -> Vec<(String, String, bool, bool, String)> {
    sqlx::query_as(
        "select kind, lane, held, notify, (texts->'text')::text from suggest_inbox where company_id = $1::uuid order by at, created_at, kind",
    )
    .bind(co)
    .fetch_all(db)
    .await
    .expect("inbox")
}
async fn metric(
    db: &sqlx::PgPool,
    source: &str,
    metric: &str,
    dims: Value,
    day: NaiveDate,
    v: f64,
) {
    let key = gtm_areas::wh::store::dims_key(dims.as_object().expect("dims"));
    sqlx::query(
        "insert into wh.metrics_daily (company_id, day, source, metric, dims, dims_key, value) values ($1::uuid, $2, $3, $4, $5, $6, $7)
         on conflict (company_id, day, source, metric, dims_key) do update set value = excluded.value",
    )
    .bind(CO)
    .bind(day)
    .bind(source)
    .bind(metric)
    .bind(&dims)
    .bind(key)
    .bind(v)
    .execute(db)
    .await
    .expect("metric");
}

// ---- noise rules -----------------------------------------------------------------------------------------------

/// Search Console: 10 weeks of daily clicks for two pages; `recent(d)` gives the clicks `d` days back from the last
/// settled day for the busy page.
async fn gsc(db: &sqlx::PgPool, end: NaiveDate, recent: impl Fn(i64) -> f64) {
    sqlx::query("insert into wh.sources (company_id, source, status, cursor) values ($1::uuid, 'search_console', 'ok', '{\"done_until\":\"x\"}')")
        .bind(CO)
        .execute(db)
        .await
        .expect("source");
    for d in -3..70 {
        let day = end - Duration::days(d);
        let busy = recent(d);
        // Some daily wobble, as real traffic has.
        let busy = busy + [0.0, 2.0, -1.0, 1.0, -2.0, 0.0, 1.0][(d.rem_euclid(7)) as usize];
        metric(db, "search_console", "clicks", json!({}), day, busy + 1.0).await;
        metric(
            db,
            "search_console",
            "clicks",
            json!({ "page": "https://fernway.com/pricing" }),
            day,
            busy,
        )
        .await;
        metric(
            db,
            "search_console",
            "impressions",
            json!({ "page": "https://fernway.com/pricing" }),
            day,
            busy * 20.0,
        )
        .await;
        // A tiny page: 1 click a day, then none.
        metric(
            db,
            "search_console",
            "clicks",
            json!({ "page": "https://fernway.com/tiny" }),
            day,
            if d < 14 { 0.0 } else { 1.0 },
        )
        .await;
        metric(
            db,
            "search_console",
            "impressions",
            json!({ "page": "https://fernway.com/tiny" }),
            day,
            5.0,
        )
        .await;
    }
}
async fn gsc_kinds(db: &sqlx::PgPool, now: DateTime<Utc>) -> Vec<(String, String)> {
    let w = w(db, CO, now).await;
    M::search_console_watch(&w)
        .await
        .expect("watch")
        .into_iter()
        .map(|s| (s.card.kind.to_owned(), s.card.subject))
        .collect()
}

#[tokio::test]
async fn noise_rules_two_settled_weeks_far_outside_usual() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let now = wed();
    let end = NaiveDate::from_ymd_opt(2026, 12, 20).expect("d"); // 3 days back: the last settled day
    // 60 a day for 8 weeks, 35 a day for the last 2 settled weeks.
    gsc(&db, end, |d| if d < 14 { 35.0 } else { 60.0 }).await;
    let k = gsc_kinds(&db, now).await;
    assert_eq!(
        k,
        vec![(
            "search.pageClicks".to_owned(),
            "page:https://fernway.com/pricing".to_owned()
        )],
        "the busy page fires, the tiny one never"
    );
    let w0 = w(&db, CO, now).await;
    let s = M::search_console_watch(&w0).await.expect("watch");
    let title = S::en(&s[0].card.title);
    assert!(
        title.contains("fell 42%") && title.contains("the second week down"),
        "{title}"
    );
    assert_eq!(s[0].dir, "down");

    // Known change over those weeks (a site move): silent.
    L::prefs_set(&db, CO, &json!({ "knownChanges": [{ "from": "2026-12-14", "to": "2026-12-15", "label": "Site move" }] })).await.expect("known");
    assert!(
        gsc_kinds(&db, now).await.is_empty(),
        "a known change keeps it quiet"
    );
    L::prefs_set(&db, CO, &json!({ "knownChanges": [] }))
        .await
        .expect("clear");

    // A re-sync loading history: silent for a day.
    sqlx::query("insert into wh.sync_runs (company_id, source, started_at, full_load, status) values ($1::uuid, 'search_console', $2, true, 'done')")
        .bind(CO)
        .bind(now - Duration::hours(3))
        .execute(&db)
        .await
        .expect("run");
    assert!(gsc_kinds(&db, now).await.is_empty(), "never from a re-sync");
    assert_eq!(
        gsc_kinds(&db, now + Duration::days(2)).await.len(),
        1,
        "back after a day"
    );
}

#[tokio::test]
async fn noise_rules_one_week_or_unsettled_days_stay_quiet() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let end = NaiveDate::from_ymd_opt(2026, 12, 20).expect("d");
    // Only the last settled week is down, and the 3 unsettled days are at zero.
    gsc(&db, end, |d| {
        if d < 0 {
            0.0
        } else if d < 7 {
            30.0
        } else {
            60.0
        }
    })
    .await;
    assert!(
        gsc_kinds(&db, wed()).await.is_empty(),
        "one bad week and unsettled days don't count"
    );
}

// ---- lanes, caps, cool-downs --------------------------------------------------------------------------------------

#[tokio::test]
async fn lanes_caps_and_digests() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let now = wed();
    let before = now - Duration::minutes(10);
    card(
        &db,
        CO,
        "abm.pricingVisits",
        "account:brightline.com",
        true,
        "Brightline viewed pricing 3 times.",
        before,
    )
    .await;
    card(
        &db,
        CO,
        "abm.pricingVisits",
        "account:ardentbank.com",
        true,
        "Ardent viewed pricing twice.",
        before,
    )
    .await;
    card(
        &db,
        CO,
        "search.pageClicks",
        "page:/pricing",
        false,
        "Clicks to /pricing fell 38%.",
        before,
    )
    .await;
    card(
        &db,
        CO,
        "outbound.replyWaiting",
        "account:kestrel.com",
        false,
        "Jo at Kestrel replied.",
        before,
    )
    .await;
    card(
        &db,
        CO,
        "search.nearPage1",
        "query:contract ai",
        false,
        "contract ai sits at #12.",
        before,
    )
    .await;
    let d = deliver(&db, CO, now, Some(before)).await;
    assert_eq!(
        (d.shown, d.held, d.notified),
        (3, 2, 1),
        "3 a day; the 2nd urgent one waits 2 hours for its notification"
    );
    let rows = inbox(&db, CO).await;
    let now_rows: Vec<_> = rows.iter().filter(|r| r.1 == "now").collect();
    assert_eq!(now_rows.len(), 1, "one notification");
    assert!(now_rows[0].3, "it notifies");
    assert!(
        rows.iter().any(|r| r.0 == "search.nearPage1" && r.2),
        "a digest kind waits for the digest"
    );
    // Said once: the next pass says nothing new, and logs that it looked.
    let d = deliver(&db, CO, now + Duration::minutes(10), Some(now)).await;
    assert_eq!((d.shown, d.held), (0, 0));
    let line: String = sqlx::query_scalar("select texts::text from suggest_activity where company_id = $1::uuid order by at desc limit 1")
        .bind(CO)
        .fetch_one(&db)
        .await
        .expect("activity");
    assert!(line.contains("Nothing unusual"), "{line}");
    // 13:05: the "since this morning" digest rolls up what waited.
    let d = deliver(
        &db,
        CO,
        t("2026-12-23T18:05:00Z"),
        Some(now + Duration::minutes(10)),
    )
    .await;
    assert!(d.digest);
    let (n, ids): (i64, Option<i32>) = sqlx::query_as(
        "select count(*), max(cardinality(ids)) from suggest_inbox where company_id = $1::uuid and kind = 'chief.digest'",
    )
    .bind(CO)
    .fetch_one(&db)
    .await
    .expect("digest");
    assert_eq!((n, ids), (1, Some(2)));
    // Nothing new by 17:00: no second digest.
    assert!(
        !deliver(&db, CO, t("2026-12-23T22:10:00Z"), Some(now))
            .await
            .digest
    );
    // The view: what to say in the chats; seen marks it.
    let v = D::view(&db, CO, &ViewQuery::default()).await.expect("view");
    let rows = v["rows"].as_array().expect("rows");
    assert!(rows.iter().all(|r| r["delivered"] == false));
    assert!(
        rows.iter()
            .any(|r| r["notify"] == true && r["lane"] == "now")
    );
    assert_eq!(rows[0]["button"]["action"], "chief.suggestionDone");
    let ids: Vec<Value> = rows.iter().map(|r| r["id"].clone()).collect();
    // The chat posted every row and raised the one notification.
    let rang: Vec<Value> = rows
        .iter()
        .filter(|r| r["notify"] == true)
        .map(|r| r["id"].clone())
        .collect();
    D::seen(&db, CO, &Value::Array(ids), &Value::Array(rang))
        .await
        .expect("seen");
    let v = D::view(&db, CO, &ViewQuery::default()).await.expect("view");
    assert!(
        v["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .all(|r| r["delivered"] == true && r["notify"] == false)
    );
}

#[tokio::test]
async fn quiet_hours_weekends_pause_and_away() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    // 20:30 on a Wednesday: quiet hours by default. Held for the brief, never notified.
    let night = t("2026-12-24T01:30:00Z");
    card(
        &db,
        CO,
        "abm.bigDealLost",
        "account:globex.com",
        true,
        "Globex's $90,000.00 deal was lost.",
        night,
    )
    .await;
    let d = deliver(&db, CO, night, Some(night - Duration::minutes(10))).await;
    assert_eq!((d.shown, d.held, d.notified), (0, 1, 0));
    // Urgent can break through, when allowed.
    L::prefs_set(&db, CO, &json!({ "urgentBreaksThrough": true }))
        .await
        .expect("set");
    card(
        &db,
        CO,
        "abm.bigDealLost",
        "account:initech.com",
        true,
        "Initech's $80,000.00 deal was lost.",
        night,
    )
    .await;
    let d = deliver(&db, CO, night + Duration::minutes(10), Some(night)).await;
    assert_eq!((d.shown, d.notified), (1, 1));
    // The morning brief rolls up what waited overnight.
    let p = D::prefs(&db, CO).await.expect("prefs");
    let morning = t("2026-12-24T14:05:00Z");
    let w0 = w(&db, CO, morning).await;
    let d = D::deliver(
        &w0,
        &p,
        Some(morning - Duration::minutes(10)),
        &D::Sizes::new(),
        6,
        true,
        None,
    )
    .await
    .expect("deliver");
    assert!(d.digest);
    let briefs: i64 = sqlx::query_scalar("select count(*) from suggest_inbox where company_id = $1::uuid and kind = 'chief.brief' and cardinality(ids) = 1")
        .bind(CO)
        .fetch_one(&db)
        .await
        .expect("brief");
    assert_eq!(briefs, 1);

    // A Saturday morning: weekends off holds even a normal card.
    let co2 = "00000000-0000-4000-8000-0000000000e2";
    company(&db, co2).await;
    let sat = t("2026-12-26T15:00:00Z");
    card(
        &db,
        co2,
        "search.pageClicks",
        "page:/a",
        false,
        "Clicks to /a fell 30%.",
        sat,
    )
    .await;
    assert_eq!(
        deliver(&db, co2, sat, Some(sat - Duration::minutes(10)))
            .await
            .held,
        1
    );

    // Paused for today: held.
    let co3 = "00000000-0000-4000-8000-0000000000e3";
    company(&db, co3).await;
    sqlx::query("insert into suggestion_prefs (company_id, paused_until) values ($1::uuid, $2)")
        .bind(co3)
        .bind(wed() + Duration::hours(20))
        .execute(&db)
        .await
        .expect("pause");
    card(
        &db,
        co3,
        "search.pageClicks",
        "page:/a",
        false,
        "Clicks to /a fell 30%.",
        wed(),
    )
    .await;
    assert_eq!(
        deliver(&db, co3, wed(), Some(wed() - Duration::minutes(10)))
            .await
            .held,
        1
    );

    // Back after 14 hours away: one roll-up, nothing notified.
    let co4 = "00000000-0000-4000-8000-0000000000e4";
    company(&db, co4).await;
    card(
        &db,
        co4,
        "abm.pricingVisits",
        "account:a.com",
        true,
        "A viewed pricing.",
        wed(),
    )
    .await;
    card(
        &db,
        co4,
        "search.pageClicks",
        "page:/b",
        false,
        "Clicks to /b fell 30%.",
        wed(),
    )
    .await;
    let d = deliver(&db, co4, wed(), Some(wed() - Duration::hours(14))).await;
    assert!(d.away);
    assert_eq!(
        (d.shown, d.notified),
        (2, 0),
        "never a burst of notifications"
    );
    let v = D::view(&db, co4, &ViewQuery::default())
        .await
        .expect("view");
    assert_eq!(
        v["summary"]["away"]["ids"].as_array().map(Vec::len),
        Some(2)
    );
    assert!(
        v["summary"]["away"]["text"]
            .as_str()
            .unwrap_or("")
            .starts_with("While you were away: 2 things")
    );

    // New data landed 5 minutes ago: wait for the rest.
    let co5 = "00000000-0000-4000-8000-0000000000e5";
    company(&db, co5).await;
    sqlx::query("insert into wh.sync_runs (company_id, source, started_at, finished_at, rows_in, status) values ($1::uuid, 'hubspot', $2, $3, 40, 'done')")
        .bind(co5)
        .bind(wed() - Duration::minutes(6))
        .bind(wed() - Duration::minutes(5))
        .execute(&db)
        .await
        .expect("run");
    card(
        &db,
        co5,
        "search.pageClicks",
        "page:/c",
        false,
        "Clicks to /c fell 30%.",
        wed(),
    )
    .await;
    assert_eq!(
        deliver(&db, co5, wed(), None).await.waited,
        Some("settling")
    );
    assert_eq!(
        deliver(&db, co5, wed() + Duration::minutes(6), None)
            .await
            .shown,
        1
    );
}

#[tokio::test]
async fn cool_down_worse_and_since_last_time() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let now = wed();
    let key = ("abm.dealQuiet".to_owned(), "account:globex.com".to_owned());
    let mut sizes = D::Sizes::new();
    sizes.insert(key.clone(), ("quiet", 8.0));
    let a = card(
        &db,
        CO,
        "abm.dealQuiet",
        "account:globex.com",
        false,
        "Globex's deal has had no email or call for 8 days.",
        now,
    )
    .await;
    assert_eq!(
        deliver_with(&db, CO, now, Some(now), &sizes, None)
            .await
            .shown,
        1
    );
    // The card goes and comes back 3 days later, the same size: the cool-down keeps it quiet.
    sqlx::query("update suggestions set status = 'expired' where id = $1::uuid")
        .bind(&a)
        .execute(&db)
        .await
        .expect("x");
    let later = now + Duration::days(3);
    let b = card(
        &db,
        CO,
        "abm.dealQuiet",
        "account:globex.com",
        false,
        "Globex's deal has had no email or call for 11 days.",
        later,
    )
    .await;
    sizes.insert(key.clone(), ("quiet", 11.0));
    assert_eq!(
        deliver_with(&db, CO, later, Some(later), &sizes, None)
            .await
            .shown,
        0
    );
    // Twice the size: "It got worse".
    sqlx::query("update suggestions set status = 'expired' where id = $1::uuid")
        .bind(&b)
        .execute(&db)
        .await
        .expect("x");
    let later2 = now + Duration::days(5);
    let c = card(
        &db,
        CO,
        "abm.dealQuiet",
        "account:globex.com",
        false,
        "Globex's deal has had no email or call for 17 days.",
        later2,
    )
    .await;
    sizes.insert(key.clone(), ("quiet", 17.0));
    assert_eq!(
        deliver_with(&db, CO, later2, Some(later2), &sizes, None)
            .await
            .shown,
        1
    );
    assert!(
        inbox(&db, CO)
            .await
            .last()
            .expect("row")
            .4
            .contains("It got worse")
    );
    // Ten days on: said again, with when it was last mentioned.
    sqlx::query("update suggestions set status = 'expired' where id = $1::uuid")
        .bind(&c)
        .execute(&db)
        .await
        .expect("x");
    let later3 = later2 + Duration::days(10);
    card(
        &db,
        CO,
        "abm.dealQuiet",
        "account:globex.com",
        false,
        "Globex's deal has had no email or call for 27 days.",
        later3,
    )
    .await;
    sizes.insert(key, ("quiet", 27.0));
    assert_eq!(
        deliver_with(&db, CO, later3, Some(later3), &sizes, None)
            .await
            .shown,
        1
    );
    let why: String = sqlx::query_scalar("select (texts->'why')::text from suggest_inbox where company_id = $1::uuid order by at desc limit 1")
        .bind(CO)
        .fetch_one(&db)
        .await
        .expect("why");
    assert!(why.contains("Last time I mentioned this was"), "{why}");
}

// ---- answers ------------------------------------------------------------------------------------------------------

#[tokio::test]
async fn each_answer_changes_something_visible() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let now = wed();
    let a = card(
        &db,
        CO,
        "search.pageClicks",
        "page:/a",
        false,
        "Clicks to /a fell 30%.",
        now,
    )
    .await;
    let b = card(
        &db,
        CO,
        "search.pageClicks",
        "page:/b",
        false,
        "Clicks to /b fell 30%.",
        now,
    )
    .await;
    deliver(&db, CO, now, Some(now)).await;
    let msg_a: String =
        sqlx::query_scalar("select id::text from suggest_inbox where suggestion_id = $1::uuid")
            .bind(&a)
            .fetch_one(&db)
            .await
            .expect("m");
    // Not now: back at tomorrow's brief (09:00).
    let r = L::answer(&db, CO, &msg_a, "not_now", None, "Ana", now)
        .await
        .expect("not now");
    assert_eq!(S::en(&r.said), "I'll bring this back tomorrow.");
    assert_eq!(r.until, Some(t("2026-12-24T14:00:00Z")));
    let (st, until): (String, Option<DateTime<Utc>>) =
        sqlx::query_as("select status, hidden_until from suggestions where id = $1::uuid")
            .bind(&a)
            .fetch_one(&db)
            .await
            .expect("s");
    assert_eq!((st.as_str(), until), ("hidden", r.until));
    // Already done: closed, result check in 14 days.
    let r = L::answer(&db, CO, &b, "done", None, "Ana", now + Duration::hours(1))
        .await
        .expect("done");
    assert_eq!(S::en(&r.said), "Noted. I'll check how it went on Jan 6.");
    let due: DateTime<Utc> =
        sqlx::query_scalar("select due_at from suggestion_checks where suggestion_id = $1::uuid")
            .bind(&b)
            .fetch_one(&db)
            .await
            .expect("check");
    assert_eq!(due, now + Duration::hours(1) + Duration::days(14));
    // Not useful: this kind for this thing is quiet 30 days, the kind's score drops.
    let c = card(
        &db,
        CO,
        "linkedin.hotPost",
        "post:1",
        false,
        "Your post did 3× usual.",
        now,
    )
    .await;
    let r = L::answer(&db, CO, &c, "not_useful", None, "Ana", now)
        .await
        .expect("nu");
    assert_eq!(S::en(&r.said), "I'll show fewer of these.");
    let (reason, until): (String, DateTime<Utc>) = sqlx::query_as("select reason, until from suggest_mutes where kind = 'linkedin.hotPost' and subject_key = 'post:1'").fetch_one(&db).await.expect("mute");
    assert_eq!(
        (reason.as_str(), until),
        ("not_useful", now + Duration::days(30))
    );
    // Wrong: muted, evidence kept, the score drops more.
    let e = card(
        &db,
        CO,
        "linkedin.hotPost",
        "post:2",
        false,
        "Your post did 4× usual.",
        now,
    )
    .await;
    let r = L::answer(&db, CO, &e, "wrong", Some("That was an ad"), "Ana", now)
        .await
        .expect("wrong");
    assert!(S::en(&r.said).starts_with("Thanks. I've stopped this one and logged why."));
    let (note, ev): (Option<String>, Option<Value>) =
        sqlx::query_as("select note, evidence from suggest_mutes where subject_key = 'post:2'")
            .fetch_one(&db)
            .await
            .expect("wrong");
    assert_eq!(note.as_deref(), Some("That was an ad"));
    assert_eq!(ev.expect("evidence")["title"], "Your post did 4× usual.");
    let score: f64 =
        sqlx::query_scalar("select dismissed from suggest_scores where kind = 'linkedin.hotPost'")
            .fetch_one(&db)
            .await
            .expect("score");
    assert_eq!(score, 3.0);
    // A third dismissal in 14 days with nothing acted on: digest only, said once with an undo.
    let f = card(
        &db,
        CO,
        "linkedin.hotPost",
        "post:3",
        false,
        "Your post did 5× usual.",
        now,
    )
    .await;
    let r = L::answer(&db, CO, &f, "not_useful", None, "Ana", now)
        .await
        .expect("third");
    assert!(S::en(&r.said).ends_with("From now on they go in the digest."));
    let undo: Value =
        sqlx::query_scalar("select button from suggest_inbox where kind = 'chief.demoted'")
            .fetch_one(&db)
            .await
            .expect("notice");
    assert_eq!(undo["args"]["lane"], "now");
    let v = L::watchers_view(&db, CO, &ViewQuery::default())
        .await
        .expect("watchers");
    let hp = v["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .find(|r| r["kind"] == "linkedin.hotPost")
        .expect("row")
        .clone();
    assert_eq!(
        (hp["demoted"].clone(), hp["lane"].clone()),
        (json!(true), json!("digest"))
    );
    // A new hot post now waits for the digest.
    let later = now + Duration::hours(3);
    card(
        &db,
        CO,
        "linkedin.hotPost",
        "post:9",
        true,
        "Your post did 6× usual.",
        later,
    )
    .await;
    deliver(&db, CO, later, Some(later)).await;
    assert!(
        inbox(&db, CO)
            .await
            .iter()
            .any(|r| r.0 == "linkedin.hotPost" && r.2 && r.1 == "digest")
    );
    // Undo puts it back.
    L::watcher_set(&db, CO, "linkedin.hotPost", None, Some("now"), None)
        .await
        .expect("undo");
    let v = L::watchers_view(&db, CO, &ViewQuery::default())
        .await
        .expect("watchers");
    let hp = v["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .find(|r| r["kind"] == "linkedin.hotPost")
        .expect("row")
        .clone();
    assert_eq!(hp["demoted"], false);
    // Stats: per kind.
    let s = L::stats(&db, CO, later).await.expect("stats");
    let hot = s
        .iter()
        .find(|k| k["kind"] == "linkedin.hotPost")
        .expect("hot");
    assert_eq!(hot["dismissed"], 3);
}

// ---- new watchers ----------------------------------------------------------------------------------------------

async fn account(db: &sqlx::PgPool, domain: &str, name: &str) -> String {
    sqlx::query_scalar("insert into entities (workspace_id, kind, key, attrs) values ($1::uuid, 'company', $2, $3) returning id::text")
        .bind(CO)
        .bind(domain)
        .bind(json!({ "name": name }))
        .fetch_one(db)
        .await
        .expect("entity")
}
#[allow(clippy::too_many_arguments)]
async fn deal(
    db: &sqlx::PgPool,
    id: &str,
    acct: Option<&str>,
    name: &str,
    stage: &str,
    amount: f64,
    created: DateTime<Utc>,
    closed: Option<DateTime<Utc>>,
    won: Option<bool>,
) -> String {
    sqlx::query_scalar(
        "insert into wh.deals (company_id, source, external_id, account_id, name, stage, amount, created_at, closed_at, won)
         values ($1::uuid, 'hubspot', $2, $3::uuid, $4, $5, $6, $7, $8, $9) returning id::text",
    )
    .bind(CO)
    .bind(id)
    .bind(acct)
    .bind(name)
    .bind(stage)
    .bind(amount)
    .bind(created)
    .bind(closed)
    .bind(won)
    .fetch_one(db)
    .await
    .expect("deal")
}
async fn event(
    db: &sqlx::PgPool,
    id: &str,
    kind: &str,
    at: DateTime<Utc>,
    acct: Option<&str>,
    deal: Option<&str>,
    person: Option<&str>,
) {
    sqlx::query(
        "insert into wh.events (company_id, at, kind, source, external_id, account_id, deal_id, person_id) values ($1::uuid, $2, $3, 'hubspot', $4, $5::uuid, $6::uuid, $7::uuid)",
    )
    .bind(CO)
    .bind(at)
    .bind(kind)
    .bind(id)
    .bind(acct)
    .bind(deal)
    .bind(person)
    .execute(db)
    .await
    .expect("event");
}
async fn crm_kinds(db: &sqlx::PgPool, now: DateTime<Utc>) -> Vec<(String, String, String)> {
    let w = w(db, CO, now).await;
    let mut v: Vec<(String, String, String)> = M::crm_watch(&w)
        .await
        .expect("crm")
        .into_iter()
        .map(|s| {
            (
                s.card.kind.to_owned(),
                s.card.subject.clone(),
                S::en(&s.card.title),
            )
        })
        .collect();
    v.sort();
    v
}

#[tokio::test]
async fn crm_watchers_fire_and_stay_quiet() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let now = wed();
    let ago = |d: i64| now - Duration::days(d);
    let globex = account(&db, "globex.com", "Globex").await;
    let acme = account(&db, "acme.com", "Acme").await;
    let north = account(&db, "northwind.com", "Northwind Health").await;
    let initech = account(&db, "initech.com", "Initech").await;
    let hooli = account(&db, "hooli.com", "Hooli").await;
    // Globex: late stage, last call 9 days ago → quiet. Acme: emailed 2 days ago → fine.
    let g = deal(
        &db,
        "d1",
        Some(&globex),
        "Globex platform",
        "Proposal sent",
        40000.0,
        ago(60),
        None,
        None,
    )
    .await;
    event(&db, "e1", "call", ago(9), Some(&globex), Some(&g), None).await;
    let a = deal(
        &db,
        "d2",
        Some(&acme),
        "Acme pilot",
        "Discovery",
        10000.0,
        ago(30),
        None,
        None,
    )
    .await;
    event(&db, "e2", "email_sent", ago(2), Some(&acme), Some(&a), None).await;
    // Initech: replied 6 days ago, we wrote 3 days ago, nothing since → buyer quiet (late stage, 4 days).
    let i = deal(
        &db,
        "d3",
        Some(&initech),
        "Initech expansion",
        "Negotiation",
        20000.0,
        ago(40),
        None,
        None,
    )
    .await;
    event(&db, "e3", "reply", ago(6), Some(&initech), Some(&i), None).await;
    event(
        &db,
        "e4",
        "email_sent",
        ago(3),
        Some(&initech),
        Some(&i),
        None,
    )
    .await;
    // Northwind renews in 20 days (HubSpot closedate in the raw copy), last touch 19 days ago.
    deal(
        &db,
        "d4",
        Some(&north),
        "Northwind renewal 2027",
        "Renewal",
        30000.0,
        ago(300),
        None,
        None,
    )
    .await;
    sqlx::query("insert into wh.raw (company_id, source, object, external_id, data, hash) values ($1::uuid, 'hubspot', 'deals', 'd4', $2, 'h')")
        .bind(CO)
        .bind(json!({ "properties": { "closedate": (now + Duration::days(20)).to_rfc3339() } }))
        .execute(&db)
        .await
        .expect("raw");
    event(&db, "e5", "meeting", ago(19), Some(&north), None, None).await;
    // Closed this week: Hooli (big) lost, a small one lost, a win.
    deal(
        &db,
        "d5",
        Some(&hooli),
        "Hooli enterprise",
        "Closed lost",
        90000.0,
        ago(90),
        Some(ago(2)),
        Some(false),
    )
    .await;
    deal(
        &db,
        "d6",
        None,
        "Tiny deal",
        "Closed lost",
        500.0,
        ago(90),
        Some(ago(2)),
        Some(false),
    )
    .await;
    deal(
        &db,
        "d7",
        Some(&acme),
        "Acme seats",
        "Closed won",
        12000.0,
        ago(50),
        Some(ago(1)),
        Some(true),
    )
    .await;
    deal(
        &db,
        "d8",
        None,
        "Old",
        "Closed won",
        15000.0,
        ago(200),
        Some(ago(100)),
        Some(true),
    )
    .await;
    let k = crm_kinds(&db, now).await;
    let kinds: Vec<(&str, &str)> = k.iter().map(|x| (x.0.as_str(), x.1.as_str())).collect();
    assert_eq!(
        kinds,
        vec![
            ("abm.bigDealLost", "account:hooli.com"),
            ("abm.dealQuiet", "account:globex.com"),
            ("abm.newWin", "win:acme.com"),
            ("abm.renewalRisk", "account:northwind.com"),
            ("outbound.buyerQuiet", "account:initech.com"),
        ],
        "{k:?}"
    );
    assert!(k[1].2.contains("no email or call for 9 days"), "{}", k[1].2);
    // The CRM gave no currency: none is made up.
    assert!(
        k[0].2.contains("90,000") && !k[0].2.contains('$'),
        "{}",
        k[0].2
    );
    // Its own currency when there is one, and big only among deals in it: a small rupee deal isn't big for its number.
    sqlx::query("update wh.deals set currency = 'usd'")
        .execute(&db)
        .await
        .expect("usd");
    let globex: Option<String> =
        sqlx::query_scalar("select id::text from entities where key = 'globex.com'")
            .fetch_optional(&db)
            .await
            .expect("globex");
    let rupees = deal(
        &db,
        "r1",
        globex.as_deref(),
        "Rupee deal",
        "Closed lost",
        95_000.0,
        ago(90),
        Some(ago(2)),
        Some(false),
    )
    .await;
    for (i, a) in [200_000.0, 300_000.0, 400_000.0, 500_000.0, 600_000.0]
        .into_iter()
        .enumerate()
    {
        deal(
            &db,
            &format!("r{}", i + 2),
            None,
            "Old rupee deal",
            "Closed lost",
            a,
            ago(200),
            Some(ago(100)),
            Some(false),
        )
        .await;
    }
    sqlx::query("update wh.deals set currency = 'INR' where external_id like 'r_'")
        .execute(&db)
        .await
        .expect("inr");
    let big: Vec<_> = crm_kinds(&db, now)
        .await
        .into_iter()
        .filter(|x| x.0 == "abm.bigDealLost")
        .collect();
    assert!(
        big.len() == 1 && big[0].1 == "account:hooli.com" && big[0].2.contains("$90,000.00"),
        "{big:?} {rupees}"
    );
    sqlx::query("delete from wh.deals where currency = 'INR'")
        .execute(&db)
        .await
        .expect("gone");
    // Early-stage deals wait 14 days.
    sqlx::query("update wh.deals set stage = 'Discovery' where external_id = 'd1'")
        .execute(&db)
        .await
        .expect("stage");
    assert!(
        !crm_kinds(&db, now)
            .await
            .iter()
            .any(|x| x.0 == "abm.dealQuiet")
    );
    // A higher bar: only the top 5% of deals counts as big (Hooli still is).
    L::watcher_set(&db, CO, "abm.bigDealLost", None, None, Some(5.0))
        .await
        .expect("set");
    assert!(
        crm_kinds(&db, now)
            .await
            .iter()
            .any(|x| x.0 == "abm.bigDealLost")
    );
    // While the CRM loads history: nothing.
    sqlx::query("insert into wh.sources (company_id, source, status) values ($1::uuid, 'hubspot', 'loading_history')").bind(CO).execute(&db).await.expect("src");
    assert!(
        crm_kinds(&db, now).await.is_empty(),
        "never during a first load"
    );
    // The 90-day preview replays history.
    sqlx::query("update wh.sources set status = 'ok' where company_id = $1::uuid")
        .bind(CO)
        .execute(&db)
        .await
        .expect("ok");
    let (n, samples) = L::preview(&db, CO, "abm.bigDealLost", None, now)
        .await
        .expect("preview");
    assert_eq!(n, 1, "{samples:?}");
    let (n, _) = L::preview(&db, CO, "abm.dealQuiet", Some(30.0), now)
        .await
        .expect("preview");
    let (n2, _) = L::preview(&db, CO, "abm.dealQuiet", Some(3.0), now)
        .await
        .expect("preview");
    assert!(n2 > n, "a lower bar would have spoken more ({n2} vs {n})");
}

#[tokio::test]
async fn site_and_newsletter_watchers() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let now = wed();
    // Published pages: /pricing returns 404 and had clicks; /blog/a is set to noindex; /quiet had no clicks.
    sqlx::query(
        "insert into page_seo_checks (company_id, url, last, issues, checked_at) values
           ($1, 'https://fernway.com/pricing', '{\"status\":404}', '[{\"part\":\"Page\",\"level\":\"Blocker\"}]', $2),
           ($1, 'https://fernway.com/blog/a', '{\"status\":200}', '[{\"part\":\"Noindex\",\"level\":\"Blocker\"}]', $2),
           ($1, 'https://fernway.com/quiet', '{\"status\":500}', '[]', $2)",
    )
    .bind(CO)
    .bind(now - Duration::days(1))
    .execute(&db)
    .await
    .expect("checks");
    for d in 0..20 {
        let day = (now - Duration::days(d + 3)).date_naive();
        metric(
            &db,
            "search_console",
            "clicks",
            json!({ "page": "https://fernway.com/pricing" }),
            day,
            10.0,
        )
        .await;
        metric(
            &db,
            "search_console",
            "clicks",
            json!({ "page": "https://fernway.com/blog/a" }),
            day,
            2.0,
        )
        .await;
    }
    let w0 = w(&db, CO, now).await;
    let mut k: Vec<(String, String)> = M::site_watch(&w0)
        .await
        .expect("site")
        .into_iter()
        .map(|s| (s.card.kind.to_owned(), s.card.subject))
        .collect();
    k.sort();
    assert_eq!(
        k,
        vec![
            (
                "search.brokenPage".to_owned(),
                "page:https://fernway.com/pricing".to_owned()
            ),
            ("search.indexProblem".to_owned(), "index:noindex".to_owned()),
        ],
        "a broken page with no traffic stays quiet"
    );

    // Newsletter: 6 issues opened at ~40%, the latest (1,000 sends) at 25% with 14 unsubscribes.
    for (i, (days, opens, unsubs)) in [
        (35, 400.0, 3.0),
        (28, 410.0, 2.0),
        (21, 395.0, 4.0),
        (14, 405.0, 3.0),
        (7, 400.0, 3.0),
        (1, 250.0, 14.0),
    ]
    .iter()
    .enumerate()
    {
        let day = (now - Duration::days(*days)).date_naive();
        let dims = json!({ "issue": format!("i{i}") });
        metric(&db, "newsletter", "sends", dims.clone(), day, 1000.0).await;
        metric(&db, "newsletter", "opens", dims.clone(), day, *opens).await;
        metric(&db, "newsletter", "clicks", dims.clone(), day, 60.0).await;
        metric(&db, "newsletter", "unsubscribes", dims, day, *unsubs).await;
    }
    // Two people at Northwind clicked; one at Acme.
    let north = account(&db, "northwind.com", "Northwind Health").await;
    let acme = account(&db, "acme.com", "Acme").await;
    let (p1, p2, p3) = (uuid(1), uuid(2), uuid(3));
    for (i, (a, p)) in [(&north, &p1), (&north, &p2), (&acme, &p3)]
        .iter()
        .enumerate()
    {
        sqlx::query("insert into wh.events (company_id, at, kind, source, external_id, account_id, person_id) values ($1::uuid, $2, 'newsletter_click', 'newsletter', $3, $4::uuid, $5::uuid)")
            .bind(CO)
            .bind(now - Duration::days(2))
            .bind(format!("c{i}"))
            .bind(a)
            .bind(p)
            .execute(&db)
            .await
            .expect("click");
    }
    let mut k: Vec<(String, String, String)> = M::newsletter_watch(&w0)
        .await
        .expect("nl")
        .into_iter()
        .map(|s| {
            (
                s.card.kind.to_owned(),
                s.card.subject.clone(),
                S::en(&s.card.title),
            )
        })
        .collect();
    k.sort();
    let kinds: Vec<&str> = k.iter().map(|x| x.0.as_str()).collect();
    assert_eq!(
        kinds,
        vec![
            "newsletter.accountEngaged",
            "newsletter.openDrop",
            "newsletter.unsubSpike"
        ],
        "{k:?}"
    );
    assert!(
        k[1].2.contains("opened at 25%. Your usual is 40%"),
        "{}",
        k[1].2
    );
    assert_eq!(k[0].1, "account:northwind.com");
    // A small send never fires.
    sqlx::query("update wh.metrics_daily set value = 150 where source = 'newsletter' and metric = 'sends' and dims->>'issue' = 'i5'").execute(&db).await.expect("small");
    let k = M::newsletter_watch(&w0).await.expect("nl");
    assert!(!k.iter().any(|s| s.card.kind == "newsletter.openDrop"));
}
fn uuid(n: u8) -> String {
    format!("00000000-0000-4000-8000-0000000001{n:02}")
}

// ---- one story per account ---------------------------------------------------------------------------------------

#[tokio::test]
async fn one_story_per_account_across_sources() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let now = wed();
    // The CRM says the deal went quiet; the site says they looked at pricing; the newsletter says 2 people clicked.
    let globex = account(&db, "globex.com", "Globex").await;
    let g = deal(
        &db,
        "d1",
        Some(&globex),
        "Globex platform",
        "Proposal",
        40000.0,
        now - Duration::days(60),
        None,
        None,
    )
    .await;
    event(
        &db,
        "e1",
        "call",
        now - Duration::days(9),
        Some(&globex),
        Some(&g),
        None,
    )
    .await;
    for (i, p) in [uuid(1), uuid(2)].iter().enumerate() {
        sqlx::query("insert into wh.events (company_id, at, kind, source, external_id, account_id, person_id) values ($1::uuid, $2, 'newsletter_click', 'newsletter', $3, $4::uuid, $5::uuid)")
            .bind(CO)
            .bind(now - Duration::days(1))
            .bind(format!("c{i}"))
            .bind(&globex)
            .bind(p)
            .execute(&db)
            .await
            .expect("click");
    }
    let p = S::run_with(&db, CO, now, Ai::Off).await.expect("pass");
    assert!(p.failed.is_empty(), "{:?}", p.failed);
    let (title, status): (String, String) = sqlx::query_as("select title, status from suggestions where kind = 'chief.together' and subject_key = 'account:globex.com'")
        .fetch_one(&db)
        .await
        .expect("chief");
    assert_eq!(status, "open");
    assert!(
        title.contains("Globex showed up in 2 sources this week: CRM, Newsletter")
            || title.contains("2 agents saw it"),
        "{title}"
    );
    let folded: i64 = sqlx::query_scalar("select count(*) from suggestions where status = 'folded' and subject_key = 'account:globex.com'")
        .fetch_one(&db)
        .await
        .expect("folded");
    assert_eq!(folded, 2);
    let story: Value =
        sqlx::query_scalar("select story from suggest_inbox where kind = 'chief.together'")
            .fetch_one(&db)
            .await
            .expect("story");
    assert_eq!(story["account"], "Globex");
    assert_eq!(story["sources"], json!(["CRM", "Newsletter"]));
}

// ---- the AI step -------------------------------------------------------------------------------------------------

#[tokio::test]
async fn ai_words_are_checked_and_cached() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let now = wed();
    let a = card(
        &db,
        CO,
        "search.pageClicks",
        "page:/pricing",
        false,
        "Clicks to /pricing fell 38% this week (412 → 255).",
        now,
    )
    .await;
    let b = card(
        &db,
        CO,
        "search.pageClicks",
        "page:/demo",
        false,
        "Clicks to /demo fell 25% this week (200 → 150).",
        now,
    )
    .await;
    let calls = Arc::new(AtomicUsize::new(0));
    let (aa, bb, c2) = (a.clone(), b.clone(), calls.clone());
    let wr = Writer {
        ai: Arc::new(move |_s: String, prompt: String| {
            let (aa, bb, c2) = (aa.clone(), bb.clone(), c2.clone());
            Box::pin(async move {
                c2.fetch_add(1, Ordering::SeqCst);
                assert!(prompt.contains("412 → 255"), "the facts go in");
                Ok(json!({ "items": [
                    { "id": aa, "headline": "/pricing lost 38% of its clicks (412 to 255).", "why": "Two weeks down.", "next": "Refresh it.", "facts_used": ["f1"] },
                    { "id": bb, "headline": "/demo lost 40% of its clicks.", "why": "", "next": "", "facts_used": ["f1"] },
                ]})
                .to_string())
            })
        }),
        by: Some("Claude".into()),
    };
    deliver_with(&db, CO, now, Some(now), &D::Sizes::new(), Some(&wr)).await;
    assert_eq!(calls.load(Ordering::SeqCst), 1, "one ask for the pass");
    let v = D::view(&db, CO, &ViewQuery::default()).await.expect("view");
    let rows = v["rows"].as_array().expect("rows");
    let pr = rows
        .iter()
        .find(|r| r["text"].as_str().unwrap_or("").contains("/pricing"))
        .expect("pricing");
    assert_eq!(pr["text"], "/pricing lost 38% of its clicks (412 to 255).");
    assert_eq!(pr["wordsBy"], "Claude");
    let demo = rows
        .iter()
        .find(|r| r["text"].as_str().unwrap_or("").contains("/demo"))
        .expect("demo");
    assert_eq!(
        demo["text"], "Clicks to /demo fell 25% this week (200 → 150).",
        "40 isn't in the facts: the template stays"
    );
    assert!(demo["wordsBy"].is_null());
    // The same evidence again: the cached words, no new ask.
    let n: i64 = sqlx::query_scalar("select count(*) from suggest_words")
        .fetch_one(&db)
        .await
        .expect("cache");
    assert_eq!(n, 1);
    // A plan limit: wait 5 minutes before asking again.
    let busy = Writer {
        ai: Arc::new(|_s: String, _p: String| {
            Box::pin(async { Err("Claude usage limit reached".to_owned()) })
        }),
        by: Some("Claude".into()),
    };
    card(
        &db,
        CO,
        "search.pageClicks",
        "page:/c",
        false,
        "Clicks to /c fell 30% (100 → 70).",
        now,
    )
    .await;
    deliver_with(
        &db,
        CO,
        now + Duration::minutes(10),
        Some(now),
        &D::Sizes::new(),
        Some(&busy),
    )
    .await;
    let until: Option<DateTime<Utc>> = sqlx::query_scalar(
        "select ai_wait_until from suggestion_prefs where company_id = $1::uuid",
    )
    .bind(CO)
    .fetch_one(&db)
    .await
    .expect("wait");
    assert_eq!(until, Some(now + Duration::minutes(15)));
    // The template went out anyway.
    assert!(
        inbox(&db, CO)
            .await
            .iter()
            .any(|r| r.4.contains("/c fell 30%"))
    );
}

// ---- controls ----------------------------------------------------------------------------------------------------

#[tokio::test]
async fn steering_in_words_and_global_controls() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let now = wed();
    let (said, changed) = L::steer(&db, CO, "tell me less about rankings", None, now)
        .await
        .expect("steer");
    assert!(S::en(&said).starts_with("Done: 3 changes"));
    assert!(
        changed
            .iter()
            .any(|c| c.kind.as_deref() == Some("search.rankDrop")
                && c.what.starts_with("Digest only"))
    );
    let p = D::prefs(&db, CO).await.expect("prefs");
    assert_eq!(p.watchers["search.rankDrop"]["lane"], "digest");
    let (_, changed) = L::steer(&db, CO, "no notifications on weekends", None, now)
        .await
        .expect("steer");
    assert_eq!(changed[0].what, "Nothing on weekends");
    let (_, changed) = L::steer(&db, CO, "only big deals", None, now)
        .await
        .expect("steer");
    assert!(
        changed
            .iter()
            .any(|c| c.kind.as_deref() == Some("abm.dealQuiet"))
    );
    assert_eq!(
        D::prefs(&db, CO).await.expect("p").watchers["abm.dealQuiet"]["lane"],
        "digest"
    );
    let (_, changed) = L::steer(&db, CO, "stop telling me about competitors", None, now)
        .await
        .expect("steer");
    assert!(changed.iter().all(|c| c.what.starts_with("Off:")));
    let (said, changed) = L::steer(&db, CO, "what's the weather", None, now)
        .await
        .expect("steer");
    assert!(changed.is_empty() && S::en(&said).starts_with("I didn't find a setting"));
    // An off kind makes no card at all.
    assert!(
        D::prefs(&db, CO)
            .await
            .expect("p")
            .off_kinds()
            .contains(&"pr.competitorChanges".to_owned())
    );
    // Global controls and pause.
    L::prefs_set(
        &db,
        CO,
        &json!({ "writer": "codex", "urgentBreaksThrough": true }),
    )
    .await
    .expect("set");
    assert!(
        L::prefs_set(&db, CO, &json!({ "writer": "gemini" }))
            .await
            .is_err()
    );
    assert!(
        L::prefs_set(
            &db,
            CO,
            &json!({ "knownChanges": [{ "from": "2026-12-10", "to": "2026-12-01" }] })
        )
        .await
        .is_err()
    );
    let until = L::pause_today(&db, CO, now).await.expect("pause");
    assert_eq!(until, t("2026-12-24T14:00:00Z"));
    let p = D::prefs(&db, CO).await.expect("prefs");
    assert_eq!(
        (p.writer.as_str(), p.urgent_breaks, p.weekends_off),
        ("codex", true, true)
    );
    assert_eq!(
        D::words_by(&db, CO, &p.writer).await.as_deref(),
        Some("ChatGPT")
    );
    // Watcher settings refuse what doesn't exist.
    assert!(
        L::watcher_set(&db, CO, "search.pageClicks", None, None, Some(99.0))
            .await
            .is_err()
    );
    assert!(
        L::watcher_set(&db, CO, "nope.kind", Some(true), None, None)
            .await
            .is_err()
    );
    L::watcher_set(&db, CO, "search.pageClicks", None, None, Some(30.0))
        .await
        .expect("set");
    let v = L::watchers_view(
        &db,
        CO,
        &ViewQuery {
            params: vec![("agent".into(), "search".into())],
            ..Default::default()
        },
    )
    .await
    .expect("view");
    let row = v["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .find(|r| r["kind"] == "search.pageClicks")
        .expect("row")
        .clone();
    assert_eq!(
        row["threshold"]["label"],
        "A page loses 30% of its clicks for 2 weeks"
    );
    assert!(
        v["rows"]
            .as_array()
            .expect("rows")
            .iter()
            .all(|r| r["agent"] == "search")
    );
}

#[tokio::test]
async fn a_failing_watcher_pauses_and_says_so_once() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let now = wed();
    for i in 0..6 {
        L::ran(
            &db,
            CO,
            "newsletter",
            Some(("timeout", false)),
            now + Duration::minutes(i),
        )
        .await
        .expect("ran");
    }
    assert!(
        !L::may_run(&db, CO, "newsletter", now + Duration::hours(1))
            .await
            .expect("may")
    );
    assert!(
        L::may_run(&db, CO, "newsletter", now + Duration::days(2))
            .await
            .expect("retry a day later")
    );
    let said: i64 =
        sqlx::query_scalar("select count(*) from suggest_inbox where kind = 'chief.paused'")
            .fetch_one(&db)
            .await
            .expect("said");
    assert_eq!(said, 1, "said once");
    // An expired sign-in pauses at once, through a pass.
    sqlx::query("insert into wh.sources (company_id, source, status, last_error) values ($1::uuid, 'hubspot', 'failing', 'HubSpot sign-in expired · connect it again')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("src");
    let p = S::run_with(&db, CO, now, Ai::Off).await.expect("pass");
    assert!(p.failed.iter().any(|f| f.0 == "crm"));
    assert!(
        !L::may_run(&db, CO, "crm", now + Duration::minutes(5))
            .await
            .expect("may")
    );
    let v = L::watchers_view(&db, CO, &ViewQuery::default())
        .await
        .expect("view");
    let row = v["rows"]
        .as_array()
        .expect("rows")
        .iter()
        .find(|r| r["kind"] == "abm.dealQuiet")
        .expect("row")
        .clone();
    assert!(
        row["paused"]
            .as_str()
            .unwrap_or("")
            .contains("sign-in expired"),
        "{row}"
    );
    // Turning it back on wakes it.
    L::watcher_set(&db, CO, "abm.dealQuiet", Some(true), None, None)
        .await
        .expect("on");
    assert!(
        L::may_run(&db, CO, "crm", now + Duration::minutes(5))
            .await
            .expect("may")
    );
}

/// 3 messages a day and 2 notifications held back even what a person asked to be told as it happens.
#[tokio::test]
async fn what_a_person_asked_for_is_told_each_time() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let now = wed();
    L::watcher_set(&db, CO, "outbound.replyWaiting", None, Some("now"), None)
        .await
        .expect("asked");
    for i in 0..6 {
        card(
            &db,
            CO,
            "outbound.replyWaiting",
            &format!("account:a{i}.com"),
            false,
            "They replied.",
            now - Duration::minutes(10),
        )
        .await;
    }
    for i in 0..5 {
        card(
            &db,
            CO,
            "search.pageClicks",
            &format!("page:/p{i}"),
            false,
            "Clicks fell.",
            now - Duration::minutes(10),
        )
        .await;
    }
    let d = deliver(&db, CO, now, Some(now - Duration::minutes(10))).await;
    assert_eq!(
        (d.shown, d.held, d.notified),
        (9, 2, 6),
        "all 6 asked for, and the 3 a day of the rest"
    );
    // Taken back: the caps are for it again.
    L::watcher_set(&db, CO, "outbound.replyWaiting", None, Some("digest"), None)
        .await
        .expect("digest");
    card(
        &db,
        CO,
        "outbound.replyWaiting",
        "account:b.com",
        false,
        "They replied.",
        now,
    )
    .await;
    let d = deliver(
        &db,
        CO,
        now + Duration::minutes(30),
        Some(now + Duration::minutes(20)),
    )
    .await;
    assert_eq!((d.shown, d.notified), (0, 0));
}
