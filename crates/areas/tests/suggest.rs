//! Proactive suggestions on a real Postgres: each watcher makes its card from seeded rows (and only then), one card per
//! thing a day, Chief folds what 2+ agents saw, Not now and Undo, a card whose reason went away expires, a paid card
//! only runs after Spend (price checked again, the wallet must hold it), a muted kind stays quiet, and a pass writes
//! nothing but suggestions: no provider call, no AI call, no charge.
use chrono::{DateTime, Duration, Utc};
use gtm_areas::b::ViewQuery;
use gtm_areas::b::suggest as S;
use gtm_db::testing::TempPg;
use serde_json::Value;

/// (id, kind, subject, status, paid, urgent)
type Row = (String, String, String, String, Option<Value>, bool);

const CO: &str = "00000000-0000-4000-8000-0000000000c1";

fn now() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-12-23T15:00:00Z")
        .expect("time")
        .with_timezone(&Utc)
}

async fn seed(db: &sqlx::PgPool) {
    sqlx::raw_sql(&format!(
        "insert into workspaces (id, name, tz) values ('{CO}', 'Fernway', 'America/New_York');
         -- search: one query fell 4 → 9, one sits at #12, one steady
         insert into rank_checks (company_id, week, keyword, pos, url, checked_at) values
           ('{CO}', '2026-12-14', 'clause library software', 4, 'https://fernway.com/blog/clause-library', '2026-12-14T10:00:00Z'),
           ('{CO}', '2026-12-21', 'clause library software', 9, 'https://fernway.com/blog/clause-library', '2026-12-21T10:00:00Z'),
           ('{CO}', '2026-12-14', 'contract ai', 14, 'https://fernway.com/ai', '2026-12-14T10:00:00Z'),
           ('{CO}', '2026-12-21', 'contract ai', 12, 'https://fernway.com/ai', '2026-12-21T10:00:00Z'),
           ('{CO}', '2026-12-14', 'nda template', 3, 'https://fernway.com/nda', '2026-12-14T10:00:00Z'),
           ('{CO}', '2026-12-21', 'nda template', 3, 'https://fernway.com/nda', '2026-12-21T10:00:00Z');
         -- outbound: a reply from Brightline waiting 14 hours; one from an hour ago (too new); an out-of-office (not hot)
         insert into outbound_replies (workspace_id, app, external_id, email, name, company, body, intent, received_at) values
           ('{CO}', 'instantly', 'r1', 'dana@brightline.com', 'Dana Lee', 'Brightline Health', 'Can we talk next week about pricing?', 'interested', '2026-12-23T01:00:00Z'),
           ('{CO}', 'instantly', 'r2', 'sam@ardentbank.com', 'Sam Ortiz', 'Ardent Bank', 'Sounds good', 'interested', '2026-12-23T14:00:00Z'),
           ('{CO}', 'instantly', 'r3', 'jo@kestrel.com', 'Jo', 'Kestrel', 'I am away', 'ooo', '2026-12-20T14:00:00Z');
         -- abm: Brightline on pricing 3 times this week, 2 people without email; Ardent moved up; Orchard engaged and quiet
         insert into abm_accounts (id, company_id, domain, name, tier, stage, stage_since) values
           ('a-bright', '{CO}', 'brightline.com', 'Brightline Health', 1, 'aware', '2026-12-01T00:00:00Z'),
           ('a-ardent', '{CO}', 'ardentbank.com', 'Ardent Bank', 1, 'engaged', '2026-12-21T00:00:00Z'),
           ('a-orch', '{CO}', 'orchardlane.com', 'Orchard Lane Bank', 2, 'engaged', '2026-12-05T00:00:00Z'),
           ('a-old', '{CO}', 'oldco.com', 'Old Co', 3, 'aware', '2026-11-01T00:00:00Z');
         insert into abm_signals (id, company_id, account_id, domain, kind, at, source, detail, dedupe_key) values
           ('s1', '{CO}', 'a-bright', 'brightline.com', 'visit_high', '2026-12-19T15:00:00Z', 'tag', '{{\"path\":\"/pricing\"}}', 'k1'),
           ('s2', '{CO}', 'a-bright', 'brightline.com', 'visit_high', '2026-12-21T15:00:00Z', 'tag', '{{\"path\":\"/pricing\"}}', 'k2'),
           ('s3', '{CO}', 'a-bright', 'brightline.com', 'visit_high', '2026-12-22T15:00:00Z', 'tag', '{{\"path\":\"/pricing\"}}', 'k3'),
           ('s4', '{CO}', 'a-old', 'oldco.com', 'visit_high', '2026-12-01T15:00:00Z', 'tag', '{{\"path\":\"/pricing\"}}', 'k4'),
           ('s5', '{CO}', 'a-old', 'oldco.com', 'visit_high', '2026-12-02T15:00:00Z', 'tag', '{{\"path\":\"/pricing\"}}', 'k5');
         insert into abm_people (id, company_id, account_id, name, title, email) values
           ('p1', '{CO}', 'a-bright', 'Jo Rivera', 'Head of Legal Ops', null),
           ('p2', '{CO}', 'a-bright', 'Rae Thompson', 'Paralegal Lead', ''),
           ('p3', '{CO}', 'a-bright', 'Owen Hart', 'Director, Legal Operations', 'owen@brightline.com');
         insert into abm_stage_history (company_id, account_id, stage, at) values
           ('{CO}', 'a-ardent', 'aware', '2026-12-01T00:00:00Z'),
           ('{CO}', 'a-ardent', 'engaged', '2026-12-21T00:00:00Z');
         -- competitors: Clauseworks changed pricing and started 2 LinkedIn ads this week
         insert into competitor_changes (company_id, domain, kind, text, at) values
           ('{CO}', 'clauseworks.com', 'pricing', 'Pro plan went from $49 to $59', '2026-12-21T09:00:00Z'),
           ('{CO}', 'clauseworks.com', 'ads', '2 new LinkedIn ads', '2026-12-21T09:00:00Z');
         insert into competitor_ads (company_id, domain, platform, ad_id, headline, first_seen) values
           ('{CO}', 'clauseworks.com', 'linkedin', 'ad1', 'Contracts in half the time', '2026-12-20T09:00:00Z'),
           ('{CO}', 'clauseworks.com', 'linkedin', 'ad2', 'Stop losing renewals', '2026-12-22T09:00:00Z'),
           ('{CO}', 'clauseworks.com', 'linkedin', 'ad0', 'Old ad', '2026-11-01T09:00:00Z');
         -- linkedin: five own posts, one with 20 comments (median 3); nothing scheduled
         insert into linkedin_snapshots (company_id, domain, period, mine, posts) values
           ('{CO}', 'fernway.com', '2026-12', true, '[
              {{\"text\":\"Renewals are where contracts go to die\",\"url\":\"https://linkedin.com/p/1\",\"at\":\"2026-12-18T14:00:00Z\",\"comments\":20}},
              {{\"text\":\"a\",\"url\":\"https://linkedin.com/p/2\",\"at\":\"2026-12-10T14:00:00Z\",\"comments\":3}},
              {{\"text\":\"b\",\"url\":\"https://linkedin.com/p/3\",\"at\":\"2026-12-05T14:00:00Z\",\"comments\":2}},
              {{\"text\":\"c\",\"url\":\"https://linkedin.com/p/4\",\"at\":\"2026-11-28T14:00:00Z\",\"comments\":4}},
              {{\"text\":\"d\",\"url\":\"https://linkedin.com/p/5\",\"at\":\"2026-11-20T14:00:00Z\",\"comments\":3}}]');"
    ))
    .execute(db)
    .await
    .expect("seed");
}

async fn rows(db: &sqlx::PgPool) -> Vec<Row> {
    sqlx::query_as(
        "select id::text, kind, subject_key, status, paid, urgent from suggestions where company_id = $1::uuid order by kind, subject_key, created_at",
    )
    .bind(CO)
    .fetch_all(db)
    .await
    .expect("rows")
}
fn find<'a>(r: &'a [Row], kind: &str, subject: &str) -> Option<&'a Row> {
    r.iter()
        .find(|x| x.1 == kind && x.2 == subject && x.3 != "expired")
}
async fn view(db: &sqlx::PgPool) -> Value {
    S::view(db, CO, &ViewQuery::default()).await.expect("view")
}
async fn nothing_paid(db: &sqlx::PgPool) {
    for t in ["provider_calls", "spend", "ledger", "ai_checks"] {
        let n: i64 = sqlx::query_scalar(&format!("select count(*) from {t}"))
            .fetch_one(db)
            .await
            .expect(t);
        assert_eq!(n, 0, "{t} must stay empty: a pass reads only");
    }
}

/// "Nothing is scheduled on LinkedIn · Plan next week" showed while LinkedIn posts the
/// chat wrote were waiting for review; pressing it would add more drafts. With posts waiting, no card.
#[tokio::test]
async fn no_plan_next_week_while_posts_wait_for_review() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co = "00000000-0000-4000-8000-0000000000c7";
    sqlx::query(
        "insert into workspaces (id, name, tz) values ($1::uuid, 'Fernway', 'America/New_York')",
    )
    .bind(co)
    .execute(&db)
    .await
    .expect("co");
    let put = |state: &'static str| {
        let db = db.clone();
        async move {
            let doc = serde_json::json!({ "social": { "posts": [{ "id": "p1", "title": "Why we went open source", "state": state, "slot": "2026-12-28T15:00:00Z" }] } });
            sqlx::query(
                "insert into company_state (company_id, key, doc, version) values ($1, 'gtm', $2, 1)
                 on conflict (company_id, key) do update set doc = excluded.doc, version = company_state.version + 1",
            )
            .bind(co)
            .bind(doc)
            .execute(&db)
            .await
            .expect("gtm");
        }
    };
    let card = |db: sqlx::PgPool| async move {
        let n: i64 = sqlx::query_scalar(
            "select count(*) from suggestions where company_id = $1::uuid and kind = 'linkedin.nothingScheduled' and status = 'open'",
        )
        .bind(co)
        .fetch_one(&db)
        .await
        .expect("count");
        n
    };
    put("review").await;
    let p = S::run(&db, co, now()).await.expect("pass");
    assert!(p.failed.is_empty(), "{:?}", p.failed);
    assert_eq!(
        card(db.clone()).await,
        0,
        "a post waits for review: no Plan next week"
    );
    // The same company with only a posted (old) post: the card still comes.
    put("posted").await;
    S::run(&db, co, now()).await.expect("pass");
    assert_eq!(
        card(db.clone()).await,
        1,
        "nothing waiting, nothing scheduled: the card"
    );
}

#[tokio::test]
async fn suggestions_from_stored_data() {
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");

    // Nothing stored: nothing to say.
    sqlx::query("insert into workspaces (id, name) values ('00000000-0000-4000-8000-0000000000e0', 'Empty')")
        .execute(&db)
        .await
        .expect("empty co");
    let p = S::run(&db, "00000000-0000-4000-8000-0000000000e0", now())
        .await
        .expect("empty pass");
    assert!(p.failed.is_empty(), "{:?}", p.failed);
    assert_eq!(p.posted, 0);

    seed(&db).await;
    // Email finding set up: the company's own data key (nothing is called with it here).
    gtm_connections::keys::data::save(&db, CO, "test-data-key")
        .await
        .expect("data key");
    let p = S::run(&db, CO, now()).await.expect("pass");
    assert!(p.failed.is_empty(), "watchers failed: {:?}", p.failed);
    let r = rows(&db).await;

    // search
    assert_eq!(
        find(&r, "search.rankDrop", "query:clause library software").map(|x| x.3.as_str()),
        Some("open")
    );
    assert!(find(&r, "search.nearPage1", "query:contract ai").is_some());
    assert!(find(&r, "search.rankDrop", "query:nda template").is_none());
    assert!(find(&r, "search.nearPage1", "query:nda template").is_none());
    // outbound: only the reply waiting over 12 hours, not the new one or the out-of-office
    let rep = find(&r, "outbound.replyWaiting", "account:brightline.com").expect("reply card");
    assert!(rep.5, "a waiting reply is urgent");
    assert!(find(&r, "outbound.replyWaiting", "account:ardentbank.com").is_none());
    assert!(find(&r, "outbound.replyWaiting", "account:kestrel.com").is_none());
    // abm
    assert!(find(&r, "abm.pricingVisits", "account:brightline.com").is_some());
    assert!(
        find(&r, "abm.pricingVisits", "account:oldco.com").is_none(),
        "visits older than 7 days"
    );
    assert_eq!(
        find(&r, "abm.stageUp", "account:ardentbank.com").map(|x| x.3.as_str()),
        Some("open")
    );
    assert_eq!(
        find(&r, "abm.noTouch", "account:orchardlane.com").map(|x| x.3.as_str()),
        Some("open")
    );
    assert!(
        find(&r, "abm.noTouch", "account:ardentbank.com").is_none(),
        "engaged 2 days ago"
    );
    let emails = find(&r, "abm.findEmails", "account:brightline.com").expect("paid card");
    let paid = emails.4.clone().expect("paid");
    // The price per email is the email waterfall's own (a Work email column's per-row most, on ABM's order).
    let each = S::email_cents(&db, CO).await.expect("price");
    assert_eq!(each, waterfall_cents(&db).await, "the waterfall's price");
    assert_eq!(paid["cents"], 2 * each, "2 people without email");
    assert!(find(&r, "abm.emailSetup", "account:brightline.com").is_none());
    assert_eq!(S::en(&paid["label"]), "Find 2 emails");
    // linkedin
    assert!(find(&r, "linkedin.hotPost", "post:https://linkedin.com/p/1").is_some());
    assert!(find(&r, "linkedin.nothingScheduled", "linkedin:calendar").is_some());
    // pr / ads (the 'ads' change row isn't counted twice as a site change)
    assert!(find(&r, "pr.competitorChanges", "competitor:clauseworks.com").is_some());
    assert!(find(&r, "ads.competitorAds", "competitor:clauseworks.com").is_some());

    // Chief: Brightline (ABM + Outbound) and Clauseworks (PR + Ads); the agents' cards are folded into Chief's.
    let chief = find(&r, "chief.together", "account:brightline.com").expect("chief card");
    assert_eq!(chief.3, "open");
    assert!(chief.5, "urgent: a reply is waiting");
    assert_eq!(
        chief.4.as_ref().expect("chief carries the paid follow-up")["cents"],
        paid["cents"]
    );
    for k in [
        "outbound.replyWaiting",
        "abm.pricingVisits",
        "abm.findEmails",
    ] {
        assert_eq!(
            find(&r, k, "account:brightline.com").map(|x| x.3.as_str()),
            Some("folded"),
            "{k}"
        );
    }
    assert!(find(&r, "chief.together", "competitor:clauseworks.com").is_some());
    assert!(
        find(&r, "chief.together", "account:ardentbank.com").is_none(),
        "only ABM saw Ardent"
    );

    // The view: at most 6 open, urgent first, Chief's card holds the folded ones, never the same thing twice.
    let v = view(&db).await;
    assert_eq!(
        v["rows"], v["summary"]["items"],
        "the Page shape: rows and summary.items"
    );
    let v = v["summary"].clone();
    let items = v["items"].as_array().expect("items");
    let open_count = v["open_count"].as_u64().expect("open_count") as usize;
    assert!(open_count > 6, "more open than shown: {open_count}");
    assert_eq!(items.len(), 6);
    assert_eq!(items[0]["kind"], "chief.together");
    assert_eq!(items[0]["urgent"], true);
    assert_eq!(
        items[0]["title"],
        "Brightline Health is your hottest account this week. 2 agents saw it."
    );
    assert_eq!(items[0]["when"], "from 2 agents");
    assert!(
        items[0]["why"]
            .as_str()
            .unwrap_or("")
            .contains("Outbound: Dana Lee replied")
    );
    assert!(
        items[0]["why"]
            .as_str()
            .unwrap_or("")
            .contains("ABM: 3 visits on pricing")
    );
    assert_eq!(items[0]["folded"].as_array().map(Vec::len), Some(3));
    assert_eq!(items[0]["action"]["run"]["job"], "outbound.enrich");
    assert!(
        items[0]["action"]["run"].get("input").is_none(),
        "a paid run's input stays on the server"
    );
    let ids: Vec<&str> = items.iter().filter_map(|i| i["id"].as_str()).collect();
    let subjects: Vec<String> = items
        .iter()
        .map(|i| format!("{}{}", i["kind"], i["title"]))
        .collect();
    assert_eq!(subjects.len(), ids.len());
    assert!(
        !items.iter().any(|i| i["status"] == "folded"),
        "folded cards only inside Chief's"
    );
    assert!(v["checked_at"].is_string());
    assert_eq!(
        items[0]["paid"]["label"], "Find 2 emails",
        "the screen adds the price"
    );
    assert_eq!(items[0]["done"], "Finding 2 emails · it's on Work");

    // The same cards in German (the screen sent x-gtm-lang: de): made once in English, shown in the reader's language.
    let de = S::view(
        &db,
        CO,
        &ViewQuery {
            lang: "de",
            ..Default::default()
        },
    )
    .await
    .expect("view de");
    let d0 = &de["summary"]["items"][0];
    let want = gtm_core::i18n::trn(
        "de",
        2,
        "{name} is your hottest account this week. {count} agent saw it.",
        "{name} is your hottest account this week. {count} agents saw it.",
        &[("name", "Brightline Health")],
    );
    assert_eq!(d0["title"], want.as_str());
    assert!(
        want.contains("heißester Account"),
        "German from the catalog: {want}"
    );
    assert_eq!(d0["when"], "von 2 Agenten");
    assert_eq!(
        d0["done"],
        "2 E-Mails werden gesucht · steht unter Aufgaben"
    );
    assert_eq!(d0["paid"]["label"], "2 E-Mails finden");
    assert!(
        d0["why"].as_str().unwrap_or("").contains("Dana Lee hat am"),
        "{}",
        d0["why"]
    );
    assert!(
        d0["folded"][0]["title"]
            .as_str()
            .is_some_and(|t| t != items[0]["folded"][0]["title"].as_str().unwrap_or("")),
        "folded cards are translated too"
    );
    assert_ne!(
        de["summary"]["items"], v["items"],
        "a language switch changes what the screen gets"
    );

    // Again, same time: nothing new. The next day: the same cards, refreshed, not duplicated.
    let before = rows(&db).await.len();
    S::run(&db, CO, now()).await.expect("again");
    assert_eq!(rows(&db).await.len(), before, "no duplicates");
    S::run(&db, CO, now() + Duration::hours(20))
        .await
        .expect("next day");
    let r2 = rows(&db).await;
    // (Ardent's reply is now over 12 hours old: a new card, and Chief's, since ABM saw Ardent move up.)
    let mut keys: Vec<(&str, &str)> = r2.iter().map(|x| (x.1.as_str(), x.2.as_str())).collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(
        keys.len(),
        r2.len(),
        "an open card is refreshed, not made again"
    );
    assert_eq!(r2.len(), before + 2);
    assert!(find(&r2, "chief.together", "account:ardentbank.com").is_some());

    // Not now: hidden, stays hidden through a pass, back with Undo.
    let drop_id = find(&r2, "search.rankDrop", "query:clause library software")
        .expect("drop")
        .0
        .clone();
    S::hide(&db, CO, &drop_id, "Ana", now())
        .await
        .expect("hide");
    S::run(&db, CO, now() + Duration::hours(1))
        .await
        .expect("pass");
    let st: String = sqlx::query_scalar("select status from suggestions where id::text = $1")
        .bind(&drop_id)
        .fetch_one(&db)
        .await
        .expect("status");
    assert_eq!(st, "hidden");
    let v = view(&db).await;
    let it = v["summary"]["items"]
        .as_array()
        .expect("items")
        .iter()
        .find(|i| i["id"] == drop_id.as_str())
        .expect("a hidden card stays a day for Undo");
    assert_eq!(it["status"], "hidden");
    assert!(
        S::hide(&db, CO, &drop_id, "Ana", now()).await.is_err(),
        "already handled"
    );
    S::undo(&db, CO, &drop_id).await.expect("undo");
    let st: String = sqlx::query_scalar("select status from suggestions where id::text = $1")
        .bind(&drop_id)
        .fetch_one(&db)
        .await
        .expect("status");
    assert_eq!(st, "open");
    assert!(S::undo(&db, CO, &drop_id).await.is_err(), "nothing to undo");

    // Done on a free card: marked done, says where to open.
    let near_id = find(&rows(&db).await, "search.nearPage1", "query:contract ai")
        .expect("near")
        .0
        .clone();
    match S::done(&db, CO, &near_id, "Ana").await.expect("done") {
        S::Next::Open(o, said) => {
            assert_eq!(o["agent"], "search");
            assert_eq!(S::en(&said), "Opened in Search");
        }
        S::Next::Run { .. } => panic!("an open card"),
    }
    S::undo(&db, CO, &near_id).await.expect("undo done");

    // Chief's card hidden: the cards inside it go with it, and come back inside it with Undo.
    let r3 = rows(&db).await;
    let chief_id = find(&r3, "chief.together", "account:brightline.com")
        .expect("chief")
        .0
        .clone();
    S::hide(&db, CO, &chief_id, "Ana", now())
        .await
        .expect("hide chief");
    let r3 = rows(&db).await;
    assert_eq!(
        find(&r3, "abm.pricingVisits", "account:brightline.com").map(|x| x.3.as_str()),
        Some("hidden")
    );
    S::run(&db, CO, now() + Duration::hours(1))
        .await
        .expect("pass");
    assert_eq!(
        find(
            &rows(&db).await,
            "abm.pricingVisits",
            "account:brightline.com"
        )
        .map(|x| x.3.as_str()),
        Some("hidden"),
        "never back on its own"
    );
    S::undo(&db, CO, &chief_id).await.expect("undo chief");
    assert_eq!(
        find(
            &rows(&db).await,
            "abm.pricingVisits",
            "account:brightline.com"
        )
        .map(|x| x.3.as_str()),
        Some("folded")
    );

    // The reply got answered: Outbound's card and Chief's Brightline card expire; ABM's cards are open on their own.
    sqlx::query("update outbound_replies set status = 'answered', answered_at = now() where external_id = 'r1'")
        .execute(&db)
        .await
        .expect("answer");
    let p = S::run(&db, CO, now() + Duration::hours(22))
        .await
        .expect("pass");
    assert!(p.expired >= 2, "{p:?}");
    let r4 = rows(&db).await;
    assert!(find(&r4, "outbound.replyWaiting", "account:brightline.com").is_none());
    assert!(find(&r4, "chief.together", "account:brightline.com").is_none());
    assert_eq!(
        find(&r4, "abm.pricingVisits", "account:brightline.com").map(|x| x.3.as_str()),
        Some("open"),
        "on its own again"
    );
    assert!(find(&r4, "chief.together", "competitor:clauseworks.com").is_some());

    // Paid: Done refuses; Spend with the wrong price refuses and shows the new one; no money refuses; then it runs.
    let r3 = rows(&db).await;
    let chief_id = find(&r3, "abm.findEmails", "account:brightline.com")
        .expect("paid card")
        .0
        .clone();
    assert_eq!(
        find(&r3, "abm.findEmails", "account:brightline.com").map(|x| x.3.as_str()),
        Some("open")
    );
    let cents = 2 * S::email_cents(&db, CO).await.expect("price");
    assert!(
        S::done(&db, CO, &chief_id, "Ana").await.is_err(),
        "paid needs Spend"
    );
    let e = S::spend(&db, CO, None, "Ana", &chief_id, cents + 1)
        .await
        .expect_err("wrong price");
    assert!(e.to_string().contains("Look again"), "{e}");
    sqlx::query("insert into wallets (company_id, balance_credits) values ($1::uuid, 0)")
        .bind(CO)
        .execute(&db)
        .await
        .expect("empty wallet");
    let e = S::spend(&db, CO, None, "Ana", &chief_id, cents)
        .await
        .expect_err("no money");
    assert!(e.to_string().contains("Add money"), "{e}");
    nothing_paid(&db).await;
    sqlx::query("update wallets set balance_credits = 500 where company_id = $1::uuid")
        .bind(CO)
        .execute(&db)
        .await
        .expect("top up");
    let (job, said) = S::spend(&db, CO, None, "Ana", &chief_id, cents)
        .await
        .expect("spend");
    let job = job.expect("a paid run starts a job");
    assert_eq!(S::en(&said), "Finding 2 emails · it's on Work");
    let (kind, input): (String, Value) =
        sqlx::query_as("select kind, input from jobs where id::text = $1")
            .bind(&job)
            .fetch_one(&db)
            .await
            .expect("job");
    assert_eq!(kind, "outbound.enrich");
    assert_eq!(input["abmPeople"], serde_json::json!(["p1", "p2"]));
    assert!(
        S::undo(&db, CO, &chief_id).await.is_err(),
        "a started paid job can't be undone"
    );
    assert!(
        S::spend(&db, CO, None, "Ana", &chief_id, cents)
            .await
            .is_err(),
        "only once"
    );

    // Mute a kind: gone from the view and not made again.
    S::mute(&db, CO, "search.nearPage1", true)
        .await
        .expect("mute");
    S::run(&db, CO, now() + Duration::days(2))
        .await
        .expect("pass");
    let v = view(&db).await;
    assert!(
        !v["summary"]["items"]
            .as_array()
            .expect("items")
            .iter()
            .any(|i| i["kind"] == "search.nearPage1")
    );
    assert!(S::mute(&db, CO, "nope", true).await.is_err());
    let m = S::mute(&db, CO, "search.nearPage1", false)
        .await
        .expect("unmute");
    assert!(m.is_empty());

    // Hidden 3 times in 14 days: the next card of that kind asks whether to stop suggesting it. Not now lasts the day.
    for d in 3..6 {
        let at = now() + Duration::days(d);
        S::run(&db, CO, at).await.expect("pass");
        let r = rows(&db).await;
        let id = r
            .iter()
            .rev()
            .find(|x| x.1 == "search.rankDrop" && x.3 == "open")
            .expect("a new card the next day")
            .0
            .clone();
        S::hide(&db, CO, &id, "Ana", at).await.expect("hide");
        S::run(&db, CO, at + Duration::hours(1))
            .await
            .expect("same day");
        assert!(
            !rows(&db)
                .await
                .iter()
                .any(|x| x.1 == "search.rankDrop" && x.3 == "open"),
            "hidden for the rest of the day"
        );
    }
    S::run(&db, CO, now() + Duration::days(6))
        .await
        .expect("pass");
    let v = view(&db).await;
    let it = v["summary"]["items"]
        .as_array()
        .expect("items")
        .iter()
        .find(|i| i["kind"] == "search.rankDrop" && i["status"] == "open")
        .expect("back the next day");
    assert_eq!(it["ask_mute"], true);

    // Through all of it: no provider call, no AI, no charge.
    nothing_paid(&db).await;
}

/// What a Work email column on ABM's order costs a row at most, in cents, read straight off the table pricing.
async fn waterfall_cents(db: &sqlx::PgPool) -> i64 {
    use gtm_areas::outbound::{columns, wf};
    let cfg =
        columns::work_email_config(serde_json::json!({ "full_name": "{{n}}", "domain": "{{d}}" }));
    let prefs = wf::email_prefs(db, CO, "abm").await.expect("prefs");
    let (most, _) = columns::per_row_usd("waterfall", &cfg, &prefs).expect("price");
    ((most * 100.0) - 1e-9).ceil() as i64
}

#[tokio::test]
async fn no_email_finding_no_paid_card() {
    if std::env::var("TREG_TOKEN").is_ok_and(|t| !t.is_empty())
        || std::env::var("PROVIDER_MODE").as_deref() == Ok("mock")
    {
        eprintln!("skipped: this process has a server data key or runs on samples");
        return;
    }
    let Some(pg) = TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    seed(&db).await;
    let p = S::run(&db, CO, now()).await.expect("pass");
    assert!(p.failed.is_empty(), "watchers failed: {:?}", p.failed);
    let r = rows(&db).await;
    // No data key: no paid card anywhere (not ABM's, not Chief's), a free set-up card instead.
    assert!(find(&r, "abm.findEmails", "account:brightline.com").is_none());
    assert!(r.iter().all(|x| x.4.is_none()), "nothing to pay for");
    let setup = find(&r, "abm.emailSetup", "account:brightline.com").expect("set-up card");
    assert!(setup.4.is_none());
    let (title, action): (String, Value) =
        sqlx::query_as("select title, action from suggestions where id::text = $1")
            .bind(&setup.0)
            .fetch_one(&db)
            .await
            .expect("card");
    assert_eq!(
        title,
        "Set up email finding to reach 2 people at Brightline Health."
    );
    // Email finding runs on the data key: the card opens Settings › Where data comes from.
    assert_eq!(action["open"]["agent"], "chief");
    assert_eq!(action["open"]["params"]["settings"], "providers");
    // A price asked for anyway refuses, plainly.
    let ask = serde_json::json!({ "run": { "job": "outbound.enrich", "input": { "abmPeople": ["p1", "p2"], "account": "a-bright" } } });
    let e = S::price_now(&db, CO, "abm.findEmails", &ask)
        .await
        .expect_err("not set up");
    assert!(e.to_string().contains("Set up email finding"), "{e}");
    nothing_paid(&db).await;

    // The key saved: the next pass posts the paid card and the set-up card goes away.
    gtm_connections::keys::data::save(&db, CO, "test-data-key")
        .await
        .expect("data key");
    S::run(&db, CO, now() + Duration::hours(1))
        .await
        .expect("pass");
    let r = rows(&db).await;
    assert!(find(&r, "abm.findEmails", "account:brightline.com").is_some());
    assert_ne!(
        find(&r, "abm.emailSetup", "account:brightline.com").map(|x| x.3.as_str()),
        Some("open")
    );
    nothing_paid(&db).await;
}

#[test]
fn chief_folds_only_what_two_agents_saw() {
    let card = |agent: &'static str, kind: &'static str, subject: &str| S::Card {
        agent,
        kind,
        subject: subject.into(),
        name: "Brightline Health".into(),
        title: "t".into(),
        why: format!("{agent} saw it.").into(),
        source: "from x".into(),
        action: serde_json::json!({ "label": "Open", "open": { "agent": agent } }),
        paid: None,
        urgent: false,
        evidence: vec![],
    };
    let cs = vec![
        card("abm", "abm.pricingVisits", "account:b.com"),
        card("abm", "abm.stageUp", "account:b.com"),
        card("search", "search.rankDrop", "query:x"),
        card("search", "search.nearPage1", "query:x"),
    ];
    assert!(S::fold(&cs).is_empty(), "one agent, however many cards");
    let mut cs = cs;
    cs.push(card("outbound", "outbound.replyWaiting", "account:b.com"));
    let f = S::fold(&cs);
    assert_eq!(f.len(), 1);
    assert_eq!(f[0].agent, "chief");
    assert_eq!(
        S::en(&f[0].title),
        "Brightline Health is your hottest account this week. 2 agents saw it."
    );
    assert_eq!(S::en(&f[0].why).lines().count(), 3);
    assert_eq!(f[0].action["open"]["agent"], "abm");
}
