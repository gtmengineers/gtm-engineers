//! Agents that feel like coworkers, on a real Postgres: free syncs on by default, a paid weekly check only
//! after a yes and with a monthly cap, a follow-up card from the same agent once the data says what came of an action,
//! the morning brief once a day (never in quiet hours), the chat agents' prompt holding their open cards, and the nudge
//! after three hides (keep or mute). Everything reads only our own tables.
use chrono::{DateTime, Duration, Utc};
use gtm_areas::b::ViewQuery;
use gtm_areas::b::coworker as C;
use gtm_areas::b::suggest as S;
use gtm_db::testing::TempPg;
use serde_json::{Value, json};

const CO: &str = "00000000-0000-4000-8000-0000000000d1";

async fn db() -> Option<(TempPg, sqlx::PgPool)> {
    let pg = TempPg::start().await?;
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::query(
        "insert into workspaces (id, name, tz) values ($1::uuid, 'Fernway', 'America/New_York')",
    )
    .bind(CO)
    .execute(&db)
    .await
    .expect("company");
    Some((pg, db))
}
fn t(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .expect("time")
        .with_timezone(&Utc)
}
fn ts(t: DateTime<Utc>) -> String {
    t.to_rfc3339()
}
/// (id, kind, subject, status, title)
async fn cards(db: &sqlx::PgPool) -> Vec<(String, String, String, String, String)> {
    sqlx::query_as(
        "select id::text, kind, subject_key, status, title from suggestions where company_id = $1::uuid order by created_at, kind",
    )
    .bind(CO)
    .fetch_all(db)
    .await
    .expect("cards")
}
async fn open_of(db: &sqlx::PgPool, kind: &str) -> Option<(String, String)> {
    cards(db)
        .await
        .into_iter()
        .rev()
        .find(|c| c.1 == kind && c.3 == "open")
        .map(|c| (c.0, c.4))
}

#[tokio::test]
async fn free_syncs_on_by_default() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    sqlx::raw_sql(&format!(
        "insert into connections (company_id, tool_key, provider, status) values ('{CO}', 'search-console', 'composio', 'active');
         insert into schedules (company_id, key, enabled, next_at) values ('{CO}', 'search.page_check', false, now() + interval '1 day');
         insert into schedules (company_id, key, enabled, next_at, updated_by) values ('{CO}', 'search.competitor_refresh', false, now() + interval '1 day', null);"
    ))
    .execute(&db)
    .await
    .expect("seed");
    let n = C::fresh(&db, CO).await.expect("fresh");
    assert_eq!(n, 2, "the connected tool's sync and the free pages check");
    let (on, booked): (bool, bool) = sqlx::query_as(
        "select s.enabled, exists (select 1 from pipeline.job_queue j where j.key = 'wh:' || s.company_id || ':' || s.source)
           from wh.sources s where s.company_id = $1::uuid and s.source = 'search_console'",
    )
    .bind(CO)
    .fetch_one(&db)
    .await
    .expect("source");
    assert!(
        on && booked,
        "Search Console syncs on its own once connected"
    );
    let on: Vec<(String, bool)> =
        sqlx::query_as("select key, enabled from schedules where company_id = $1 order by key")
            .bind(CO)
            .fetch_all(&db)
            .await
            .expect("schedules");
    assert_eq!(
        on,
        vec![
            ("search.competitor_refresh".into(), false),
            ("search.page_check".into(), true)
        ],
        "only the free check starts on; a paid one waits for a yes"
    );
    // A person turned it off: it stays off.
    sqlx::query("update schedules set enabled = false, updated_by = 'Ana' where company_id = $1 and key = 'search.page_check'")
        .bind(CO)
        .execute(&db)
        .await
        .expect("off");
    assert_eq!(C::fresh(&db, CO).await.expect("again"), 0);
}

#[tokio::test]
async fn paid_weekly_check_needs_a_yes_and_has_a_cap() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let doc = json!({ "context": { "site": "https://fernway.com" }, "pages": [
        { "keyword": "contract ai", "state": "live" }, { "keyword": "clause library", "state": "draft" },
        { "keyword": "nda template", "state": "live" }, { "keyword": "x", "state": "proposed" } ] });
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'search', $2)")
        .bind(CO)
        .bind(&doc)
        .execute(&db)
        .await
        .expect("plan");
    // A rank check that already ran (asked for once): $0.002 a keyword.
    sqlx::query("insert into ledger (company_id, agent, action_key, credits, usd_cost, units, why, status) values ($1::uuid, 'search', 'search.rank_check', 1, 0.006, 3, 'asked', 'settled')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("ledger");
    let now = Utc::now();
    let p = S::run(&db, CO, now).await.expect("pass");
    assert!(p.failed.is_empty(), "{:?}", p.failed);
    let (id, title) = open_of(&db, "search.weeklyRanks").await.expect("the offer");
    // 3 keywords × $0.002 × 52/12 = $0.026 → $0.03 a month; the cap a quarter more, in whole dollars: $1.
    assert_eq!(
        title,
        "Check your rankings every Monday · about $0.03/month"
    );
    let v = S::view(&db, CO, &ViewQuery::default()).await.expect("view");
    let it = v["summary"]["items"]
        .as_array()
        .expect("items")
        .iter()
        .find(|i| i["kind"] == "search.weeklyRanks")
        .expect("on screen")
        .clone();
    assert_eq!(it["paid"]["cents"], 3);
    assert_eq!(it["paid"]["monthly"], true);
    assert_eq!(it["paid"]["cap"], 100);
    assert_eq!(it["action"]["run"]["schedule"], "search.rank_check");
    let on: Option<bool> = sqlx::query_scalar(
        "select enabled from schedules where company_id = $1 and key = 'search.rank_check'",
    )
    .bind(CO)
    .fetch_optional(&db)
    .await
    .expect("row");
    assert_ne!(on, Some(true), "nothing paid runs before the yes");
    assert!(
        S::done(&db, CO, &id, "Ana").await.is_err(),
        "Done can't skip the price"
    );
    assert!(
        S::spend(&db, CO, None, "Ana", &id, 2).await.is_err(),
        "the price shown only"
    );

    let (job, said) = S::spend(&db, CO, None, "Ana", &id, 3).await.expect("yes");
    assert!(job.is_none(), "a schedule, not a run now");
    assert_eq!(
        S::en(&said),
        "Rank check is on: every Monday, up to $1.00 a month"
    );
    let (on, cap, next): (bool, Option<f64>, Option<DateTime<Utc>>) = sqlx::query_as(
        "select enabled, cap_usd::float8, next_at from schedules where company_id = $1 and key = 'search.rank_check'",
    )
    .bind(CO)
    .fetch_one(&db)
    .await
    .expect("schedule");
    assert!(on && next.is_some());
    assert_eq!(cap, Some(1.0));
    // Turned on: the offer doesn't come back.
    S::run(&db, CO, now + Duration::days(8))
        .await
        .expect("pass");
    assert!(open_of(&db, "search.weeklyRanks").await.is_none());

    // The cap: this month's weekly runs plus one more over $1 → the run waits for next month.
    use gtm_areas::schedules::run::over_cap;
    assert!(
        over_cap(&db, CO, "search.rank_check", 1.0)
            .await
            .expect("cap")
            .is_none()
    );
    sqlx::query("insert into ledger (company_id, agent, action_key, credits, usd_cost, units, why, status) values ($1::uuid, 'search', 'search.rank_check', 99, 0.995, 3, 'weekly', 'settled')")
        .bind(CO)
        .execute(&db)
        .await
        .expect("spent");
    let r = over_cap(&db, CO, "search.rank_check", 1.0)
        .await
        .expect("cap")
        .expect("over the cap");
    assert_eq!(r.status, "nothing");
    assert!(r.note.contains("$1.00"), "{}", r.note);

    // A person who turned it off isn't asked again.
    sqlx::query("update schedules set enabled = false, updated_by = 'Ana' where company_id = $1 and key = 'search.rank_check'")
        .bind(CO)
        .execute(&db)
        .await
        .expect("off");
    S::run(&db, CO, now + Duration::days(9))
        .await
        .expect("pass");
    assert!(open_of(&db, "search.weeklyRanks").await.is_none());
}

#[tokio::test]
async fn follow_ups_say_what_came_of_it() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let now = Utc::now();
    let wk = |d: i64| (now - Duration::days(d)).date_naive().to_string();
    sqlx::raw_sql(&format!(
        "insert into rank_checks (company_id, week, keyword, pos, url, checked_at) values
           ('{CO}', '{w9}', 'contract ai', 14, 'https://fernway.com/ai', '{t9}'),
           ('{CO}', '{w2}', 'contract ai', 12, 'https://fernway.com/ai', '{t2}');
         insert into outbound_replies (workspace_id, app, external_id, email, name, company, body, intent, received_at) values
           ('{CO}', 'instantly', 'r1', 'dana@brightline.com', 'Dana Lee', 'Brightline Health', 'Can we talk?', 'interested', '{t1}');
         insert into abm_accounts (id, company_id, domain, name, tier, stage, stage_since) values
           ('a-orch', '{CO}', 'orchardlane.com', 'Orchard Lane Bank', 2, 'engaged', '{t20}');
         insert into company_state (company_id, key, doc) values ('{CO}', 'gtm', '{{\"social\":{{\"posts\":[{{\"state\":\"posted\",\"postedAt\":\"{t20}\"}}]}}}}');",
        w9 = wk(9),
        t9 = ts(now - Duration::days(9)),
        w2 = wk(2),
        t2 = ts(now - Duration::days(2)),
        t1 = ts(now - Duration::hours(20)),
        t20 = ts(now - Duration::days(20)),
    ))
    .execute(&db)
    .await
    .expect("seed");
    let p = S::run(&db, CO, now).await.expect("pass");
    assert!(p.failed.is_empty(), "{:?}", p.failed);
    for kind in [
        "search.nearPage1",
        "outbound.replyWaiting",
        "abm.noTouch",
        "linkedin.nothingScheduled",
    ] {
        let (id, _) = open_of(&db, kind).await.unwrap_or_else(|| panic!("{kind}"));
        assert!(matches!(
            S::done(&db, CO, &id, "Ana").await.expect("done"),
            S::Next::Open(..)
        ));
    }
    let n: i64 = sqlx::query_scalar(
        "select count(*) from suggestion_checks where company_id = $1::uuid and status = 'waiting'",
    )
    .bind(CO)
    .fetch_one(&db)
    .await
    .expect("checks");
    assert_eq!(n, 4, "each card acted on books a check-back");
    // Undo takes its check-back away; Done again books it again.
    let li = open_or_done(&db, "linkedin.nothingScheduled").await;
    S::undo(&db, CO, &li).await.expect("undo");
    let dropped: String =
        sqlx::query_scalar("select status from suggestion_checks where suggestion_id = $1::uuid")
            .bind(&li)
            .fetch_one(&db)
            .await
            .expect("check");
    assert_eq!(dropped, "dropped");
    S::done(&db, CO, &li, "Ana").await.expect("done again");

    // Too early: nothing yet.
    S::run(&db, CO, now + Duration::days(1))
        .await
        .expect("pass");
    assert!(open_of(&db, "search.followUp").await.is_none());

    // Since then: we answered Dana (no word back), the page moved to #8, nobody reached Orchard, nothing posted.
    sqlx::query("update outbound_replies set answered_at = $2, status = 'answered' where workspace_id = $1::uuid")
        .bind(CO)
        .bind(now + Duration::hours(1))
        .execute(&db)
        .await
        .expect("answered");
    sqlx::query("insert into rank_checks (company_id, week, keyword, pos, url, checked_at) values ($1, $2::date, 'contract ai', 8, 'https://fernway.com/ai', $3)")
        .bind(CO)
        .bind((now + Duration::days(5)).date_naive().to_string())
        .bind(now + Duration::days(5))
        .execute(&db)
        .await
        .expect("new check");
    let later = now + Duration::days(8);
    let p = S::run(&db, CO, later).await.expect("pass");
    assert!(p.failed.is_empty(), "{:?}", p.failed);
    let (_, rank) = open_of(&db, "search.followUp")
        .await
        .expect("search follow-up");
    assert!(
        rank.starts_with("“contract ai” moved from #12 to #8 since you acted on"),
        "{rank}"
    );
    let (_, reply) = open_of(&db, "outbound.followUp")
        .await
        .expect("outbound follow-up");
    assert!(
        reply.starts_with("No reply yet from Brightline Health since you answered on"),
        "{reply}"
    );
    let (_, abm) = open_of(&db, "abm.followUp").await.expect("abm follow-up");
    assert!(
        abm.starts_with("Nobody has reached Orchard Lane Bank since"),
        "{abm}"
    );
    let (_, li) = open_of(&db, "linkedin.followUp")
        .await
        .expect("linkedin follow-up");
    assert_eq!(
        li,
        "Still nothing on the LinkedIn calendar. Want to plan next week?"
    );
    let left: i64 = sqlx::query_scalar(
        "select count(*) from suggestion_checks where company_id = $1::uuid and status = 'waiting'",
    )
    .bind(CO)
    .fetch_one(&db)
    .await
    .expect("checks");
    assert_eq!(left, 0, "each reported once");
    // Once only, and gone after a few days.
    S::run(&db, CO, later + Duration::hours(2))
        .await
        .expect("pass");
    let n = cards(&db)
        .await
        .iter()
        .filter(|c| c.1 == "search.followUp")
        .count();
    assert_eq!(n, 1);
    S::run(&db, CO, later + Duration::days(4))
        .await
        .expect("pass");
    assert!(open_of(&db, "search.followUp").await.is_none());
}

async fn open_or_done(db: &sqlx::PgPool, kind: &str) -> String {
    cards(db)
        .await
        .into_iter()
        .rev()
        .find(|c| c.1 == kind && c.3 != "expired")
        .expect(kind)
        .0
}

#[tokio::test]
async fn morning_brief_once_a_day_never_in_quiet_hours() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    // Quiet 7–9 in New York; the brief at the default 09:00.
    S::quiet(&db, CO, Some(7), Some(9)).await.expect("quiet");
    let briefs = || async {
        sqlx::query_scalar::<_, i64>(
            "select count(*) from suggestion_briefs where company_id = $1::uuid",
        )
        .bind(CO)
        .fetch_one(&db)
        .await
        .expect("briefs")
    };
    // 08:00 EST: before its time. 08:45: quiet hours. 09:10: made. 10:00: not again.
    for (at, made) in [
        ("2027-01-05T13:00:00Z", false),
        ("2027-01-05T13:45:00Z", false),
        ("2027-01-05T14:10:00Z", true),
        ("2027-01-05T15:00:00Z", false),
        // The next day, once.
        ("2027-01-06T14:30:00Z", true),
        ("2027-01-06T20:30:00Z", false),
    ] {
        let p = S::run(&db, CO, t(at)).await.expect("pass");
        assert!(p.failed.is_empty(), "{:?}", p.failed);
        assert_eq!(p.brief, made, "{at}");
    }
    assert_eq!(briefs().await, 2);
    // A later time: not before it. Off: none.
    gtm_areas::b::suggest_prefs::set_brief(&db, CO, "11:00")
        .await
        .expect("11:00");
    assert!(
        !S::run(&db, CO, t("2027-01-07T15:30:00Z"))
            .await
            .expect("pass")
            .brief
    );
    assert!(
        S::run(&db, CO, t("2027-01-07T16:05:00Z"))
            .await
            .expect("pass")
            .brief
    );
    gtm_areas::b::suggest_prefs::set_brief(&db, CO, "off")
        .await
        .expect("off");
    assert!(
        !S::run(&db, CO, t("2027-01-08T17:00:00Z"))
            .await
            .expect("pass")
            .brief
    );
    assert_eq!(briefs().await, 3);
}

#[tokio::test]
async fn brief_and_chat_know_the_cards() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let now = Utc::now();
    sqlx::raw_sql(&format!(
        "insert into outbound_replies (workspace_id, app, external_id, email, name, company, body, intent, received_at) values
           ('{CO}', 'instantly', 'r1', 'dana@brightline.com', 'Dana Lee', 'Brightline Health', 'Can we talk?', 'interested', '{t}');
         insert into jobs (company_id, kind, state, done_at, note) values ('{CO}', 'search.rankCheck', 'done', '{t}', 'Checked 3 keywords');",
        t = ts(now - Duration::hours(14)),
    ))
    .execute(&db)
    .await
    .expect("seed");
    gtm_areas::b::suggest_prefs::set_brief(&db, CO, "00:00")
        .await
        .expect("time");
    let p = S::run(&db, CO, now).await.expect("pass");
    assert!(p.failed.is_empty(), "{:?}", p.failed);
    assert!(p.brief);
    let v = S::view(&db, CO, &ViewQuery::default()).await.expect("view");
    let b = &v["summary"]["brief"];
    assert_eq!(b["title"], "Your morning brief");
    let happened: Vec<&str> = b["happened"]
        .as_array()
        .expect("happened")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        happened.contains(&"1 new reply came in, 1 interested."),
        "{happened:?}"
    );
    assert!(happened.contains(&"1 task finished."), "{happened:?}");
    assert_eq!(b["open"], 1);
    assert!(
        b["needs"][0]
            .as_str()
            .is_some_and(|n| n.starts_with("Dana Lee at Brightline Health replied")),
        "{b}"
    );
    assert_eq!(v["summary"]["brief_at"], "00:00");
    // In German too (the words are kept as messages).
    let de = S::view(
        &db,
        CO,
        &ViewQuery {
            lang: "de",
            ..ViewQuery::default()
        },
    )
    .await
    .expect("view de");
    assert!(de["summary"]["brief"]["title"].is_string());

    // Chat: Outbound and Chief see the waiting reply (Chief with the brief); Search doesn't.
    let id = open_of(&db, "outbound.replyWaiting").await.expect("card").0;
    let ob = C::chat_cards(&db, CO, "outbound", "").await;
    assert!(
        ob.contains(&id) && ob.contains("Dana Lee") && ob.contains("Before that"),
        "{ob}"
    );
    assert!(C::chat_cards(&db, CO, "search", "").await.is_empty());
    let chief = C::chat_cards(&db, CO, "chief", "").await;
    assert!(
        chief.contains("Outbound:") && chief.contains("Today's morning brief: 1 new reply"),
        "{chief}"
    );
}

#[tokio::test]
async fn nudge_after_three_hides_keep_or_mute() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    for d in 1..=3 {
        sqlx::query(
            "insert into suggestions (company_id, agent, kind, subject_key, title, why, action, status, day, acted_at, hidden_until)
             values ($1::uuid, 'search', 'search.nearPage1', $2, 't', 'w', '{}', 'hidden', current_date - $3::int, now() - make_interval(days => $3::int), now())",
        )
        .bind(CO)
        .bind(format!("query:k{d}"))
        .bind(d)
        .execute(&db)
        .await
        .expect("hidden");
    }
    assert_eq!(
        C::tired(&db, CO).await.expect("tired"),
        vec!["search.nearPage1"]
    );
    // Keep suggesting: no more asking until three more hides.
    C::keep(&db, CO, "search.nearPage1").await.expect("keep");
    assert!(C::tired(&db, CO).await.expect("tired").is_empty());
    // Stop suggesting (mute), then Undo (unmute).
    assert_eq!(
        S::mute(&db, CO, "search.nearPage1", true)
            .await
            .expect("mute"),
        vec!["search.nearPage1"]
    );
    assert!(
        S::mute(&db, CO, "search.nearPage1", false)
            .await
            .expect("undo")
            .is_empty()
    );
    // The new kinds can be muted too.
    assert!(S::mute(&db, CO, "search.followUp", true).await.is_ok());
}

/// The brief's "N tasks finished" counts only agent work, the same jobs the job log shows: never chat answers, earlier
/// briefs or trigger matching (a fresh install said "5 tasks finished" with an empty job log).
#[tokio::test]
async fn brief_counts_only_agent_work() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let job = |kind: &'static str, at: &'static str| {
        let db = db.clone();
        async move {
            sqlx::query("insert into jobs (company_id, kind, input, state, created_at, done_at) values ($1::uuid, $2, '{}'::jsonb, 'done', $3, $3)")
                .bind(CO)
                .bind(kind)
                .bind(t(at))
                .execute(&db)
                .await
                .expect("job");
        }
    };
    for k in [
        "chief.ask",
        "chief.ask",
        "chief.chatAnswer",
        "chief.brief",
        "triggers.match",
    ] {
        job(k, "2027-01-05T12:00:00Z").await;
    }
    let texts = || async {
        sqlx::query_scalar::<_, Value>(
            "select texts from suggestion_briefs where company_id = $1::uuid order by day desc limit 1",
        )
        .bind(CO)
        .fetch_one(&db)
        .await
        .expect("brief")
        .to_string()
    };
    assert!(
        S::run(&db, CO, t("2027-01-05T14:10:00Z"))
            .await
            .expect("pass")
            .brief
    );
    let b = texts().await;
    assert!(!b.contains("finished"), "{b}");
    // Real agent work counts, and the job log the chat reads holds the same jobs.
    job("linkedin.writePost", "2027-01-06T12:00:00Z").await;
    job("chief.ask", "2027-01-06T12:00:00Z").await;
    assert!(
        S::run(&db, CO, t("2027-01-06T14:10:00Z"))
            .await
            .expect("pass")
            .brief
    );
    let b = texts().await;
    assert!(
        b.contains("\"n\":1,") && b.contains("{count} task finished."),
        "{b}"
    );
    let work: i64 = sqlx::query_scalar(&format!(
        "select count(*) from jobs where company_id = $1::uuid and state = 'done' and {}",
        gtm_areas::b::jobs::is_work("kind")
    ))
    .bind(CO)
    .fetch_one(&db)
    .await
    .expect("log");
    assert_eq!(work, 1);
}

/// Every waiting Approve card, private chats' included, went into team chats and to other
/// people. A private chat's cards (the answer's extra ones too) reach only the person it belongs to.
#[tokio::test]
async fn private_chats_approve_cards_stay_private() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    const ANA: &str = "00000000-0000-4000-8000-0000000000a1";
    const BEN: &str = "00000000-0000-4000-8000-0000000000b1";
    let job = |n: u32| format!("00000000-0000-4000-8000-00000000e00{n}");
    sqlx::raw_sql(&format!(
        "insert into users (id, email, name) values ('{ANA}', 'ana@fernway.test', 'Ana'), ('{BEN}', 'ben@fernway.test', 'Ben');
         insert into chat (company_id, id, user_id, agent) values ('{CO}', 'c-ana', '{ANA}', 'chief'), ('{CO}', 'c-ben', '{BEN}', 'chief');
         insert into team_chats (company_id, id, name) values ('{CO}', 'team-1', 'Launch');
         insert into jobs (id, company_id, kind, state, created_by, chat_id, input) values
           ('{j1}', '{CO}', 'chief.ask', 'done', '{ANA}', 'c-ana', '{{}}'),
           ('{j2}', '{CO}', 'chief.ask', 'done', '{ANA}', null, '{{\"cardOf\": \"{j1}\"}}'),
           ('{j3}', '{CO}', 'chief.ask', 'done', '{BEN}', 'c-ben', '{{}}'),
           ('{j4}', '{CO}', 'chief.ask', 'done', '{ANA}', 'team-1', '{{}}'),
           ('{j5}', '{CO}', 'chief.ask', 'done', '{ANA}', 'c-new', '{{}}'),
           ('{j6}', '{CO}', 'chief.ask', 'done', '{BEN}', null, '{{\"cardOf\": \"{j4}\"}}');
         insert into approvals (id, company_id, job_id, title, attended, expires_at) values
           ('a1', '{CO}', '{j1}', 'Ana private', true, now() + interval '1 day'),
           ('a2', '{CO}', '{j2}', 'Ana extra', true, now() + interval '1 day'),
           ('a3', '{CO}', '{j3}', 'Ben private', true, now() + interval '1 day'),
           ('a4', '{CO}', '{j4}', 'Team card', true, now() + interval '1 day'),
           ('a5', '{CO}', '{j5}', 'Ana first message', true, now() + interval '1 day'),
           ('a6', '{CO}', '{j6}', 'Team extra', true, now() + interval '1 day'),
           ('a7', '{CO}', null, 'No chat', true, now() + interval '1 day');",
        j1 = job(1), j2 = job(2), j3 = job(3), j4 = job(4), j5 = job(5), j6 = job(6),
    ))
    .execute(&db)
    .await
    .expect("seed");
    for (reader, want) in [
        ("", vec!["a4", "a6", "a7"]),
        (ANA, vec!["a1", "a2", "a4", "a5", "a6", "a7"]),
        (BEN, vec!["a3", "a4", "a6", "a7"]),
    ] {
        let mut got: Vec<String> = C::chat_approvals(&db, CO, reader)
            .await
            .iter()
            .map(|a| a["id"].as_str().expect("id").to_owned())
            .collect();
        got.sort();
        assert_eq!(got, want, "reader {reader:?}");
    }
    use gtm_areas::b::memory as M;
    let team = M::team_background(&db, CO, ANA, "chief", "What's waiting?")
        .await
        .expect("team");
    assert!(
        team.contains("Team card") && !team.contains("Ana ") && !team.contains("Ben private"),
        "{team}"
    );
    let own = M::background(&db, CO, BEN, "chief", "c-ben")
        .await
        .expect("own");
    assert!(
        own.contains("Ben private") && !own.contains("Ana private") && !own.contains("Ana extra"),
        "{own}"
    );
}
