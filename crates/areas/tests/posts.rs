//! The learning loop, on a real Postgres: posts come in once each and their numbers move, too few posts say
//! "too early to tell" without asking the AI, a review keeps only lessons that stand on real posts, each is a card, a
//! yes reaches the next draft's prompt, and later posts say whether it helped. Playbooks keep the person's order.
use chrono::{DateTime, Duration, Utc};
use gtm_areas::b::suggest as S;
use gtm_areas::b::{ViewQuery, memory, playbook_list as L, posts as P};
use gtm_db::testing::TempPg;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

const CO: &str = "00000000-0000-4000-8000-0000000000e1";
const OTHER: &str = "00000000-0000-4000-8000-0000000000e2";

async fn db() -> Option<(TempPg, sqlx::PgPool)> {
    let pg = TempPg::start().await?;
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    for (id, n) in [(CO, "Fernway"), (OTHER, "Other")] {
        sqlx::query(
            "insert into workspaces (id, name, tz) values ($1::uuid, $2, 'America/New_York')",
        )
        .bind(id)
        .bind(n)
        .execute(&db)
        .await
        .expect("company");
    }
    Some((pg, db))
}
/// An AI that always says `answer`, and keeps every prompt it got.
fn ai(answer: Value) -> (Box<memory::Ai>, Arc<Mutex<Vec<String>>>) {
    let seen = Arc::new(Mutex::new(vec![]));
    let s = seen.clone();
    (
        Box::new(move |_, _, _, prompt| {
            s.lock().expect("lock").push(prompt);
            let a = answer.to_string();
            Box::pin(async move { Ok(a) })
        }),
        seen,
    )
}
fn post(i: i64, likes: i64, first: &str, at: DateTime<Utc>) -> Value {
    json!({ "url": format!("https://www.linkedin.com/posts/dana_{i}?utm=1"), "text": format!("{first}\nPost {i}"),
            "posted": at.format("%Y-%m-%d").to_string(), "likes": likes, "comments": 0 })
}
/// Seven posts: three opening with a number did much better.
async fn seven(db: &sqlx::PgPool, now: DateTime<Utc>) {
    let rows: Vec<Value> = [40, 9, 44, 11, 38, 10, 12]
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let i = i as i64;
            post(
                i,
                *l,
                if *l > 30 {
                    "41% of renewals slip."
                } else {
                    "Thinking about renewals."
                },
                now - Duration::days(5 + i * 3),
            )
        })
        .collect();
    assert_eq!(
        P::give(db, CO, "linkedin", &rows, now).await.expect("give"),
        (7, 0)
    );
}
async fn page(db: &sqlx::PgPool, co: &str) -> Value {
    P::view(db, co, &ViewQuery::default()).await.expect("view")
}

#[tokio::test]
async fn posts_come_in_once_and_their_numbers_move() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let now = Utc::now();
    let give = |rows: Vec<Value>, at: DateTime<Utc>| {
        let db = db.clone();
        async move { P::give(&db, CO, "substack", &rows, at).await.expect("give") }
    };
    let day = (now - Duration::days(4)).format("%Y-%m-%d").to_string();
    assert_eq!(
        give(
            vec![
                json!({ "url": "https://dana.substack.com/p/one", "text": "One", "posted": day, "likes": "1.2K", "opens": "" }),
                json!({ "text": "No numbers at all" }),
                json!({ "likes": 4 }),
            ],
            now - Duration::days(1)
        )
        .await,
        (1, 2)
    );
    // The same post again, another number of it: one row, both numbers, the newest of each.
    give(vec![json!({ "url": "https://dana.substack.com/p/one/?r=abc", "text": "One", "likes": 1300 })], now).await;
    // And by its first line only.
    give(vec![json!({ "text": "One", "opens": 900 })], now).await;
    let v = page(&db, CO).await;
    assert_eq!(v["rows"].as_array().expect("rows").len(), 1, "{v}");
    assert_eq!(
        v["rows"][0]["numbers"],
        json!({ "likes": 1300, "opens": 900 })
    );
    let days: i64 = sqlx::query_scalar("select count(*) from own_post_reads")
        .fetch_one(&db)
        .await
        .expect("reads");
    assert_eq!(days, 2, "a row a day, so a post can be seen moving");
    // Another company sees none of it.
    assert_eq!(page(&db, OTHER).await["rows"], json!([]));
    assert!(
        P::give(&db, CO, "myspace", &[json!({})], now)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn too_few_posts_say_so_and_ask_nothing() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let now = Utc::now();
    let rows: Vec<Value> = (0..5)
        .map(|i| post(i, 10 + i, "Hello", now - Duration::days(4 + i)))
        // Yesterday's post isn't settled: it doesn't count yet.
        .chain([post(9, 400, "Fresh", now)])
        .collect();
    P::give(&db, CO, "linkedin", &rows, now)
        .await
        .expect("give");
    let (ai, seen) = ai(json!({ "said": "x", "lessons": [] }));
    assert_eq!(
        P::review_due(&db, &*ai, now, 5).await.expect("due"),
        0,
        "nothing to review by itself"
    );
    let r = P::review(&db, CO, &*ai, now).await.expect("review");
    assert!(
        r.said.contains("Too early to tell") && r.said.contains("LinkedIn (5 of 6)"),
        "{}",
        r.said
    );
    assert!(seen.lock().expect("lock").is_empty(), "no AI was asked");
}

#[tokio::test]
async fn the_loop_end_to_end() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let now = Utc::now();
    seven(&db, now).await;
    // The AI's answer: a real lesson, one standing on a post that isn't there, one that did worse, and a made-up number.
    let (ai, seen) = ai(
        json!({ "said": "Posts with a number got 900 percent more.", "lessons": [
        { "platform": "linkedin", "rule": "Open with a number you measured.", "why": "Each of these opens with one.", "posts": [1, 3, 5] },
        { "platform": "linkedin", "rule": "Post at night", "why": "", "posts": [1, 3, 77] },
        { "platform": "linkedin", "rule": "Think out loud", "why": "", "posts": [2, 4, 6] },
    ] }),
    );
    assert_eq!(P::review_due(&db, &*ai, now, 5).await.expect("due"), 1);
    assert!(
        seen.lock().expect("lock")[0].contains("[1]")
            && seen.lock().expect("lock")[0].contains("41% of renewals")
    );
    let v = page(&db, CO).await;
    let l = &v["summary"]["lessons"];
    assert_eq!(l.as_array().expect("lessons").len(), 1, "{l}");
    assert_eq!(
        (&l[0]["with"], &l[0]["without"]),
        (&json!(40.0), &json!(10.5))
    );
    assert!(
        !v["summary"]["review"]["said"]
            .as_str()
            .expect("said")
            .contains("900"),
        "a number nobody gave it isn't shown: {}",
        v["summary"]["review"]
    );
    // Once a week, not every pass.
    assert_eq!(P::review_due(&db, &*ai, now, 5).await.expect("again"), 0);

    // It is a card, from data alone (no AI, no provider), and nothing is told to the writers before a yes.
    S::run(&db, CO, now).await.expect("pass");
    let (sid, title, why): (String, String, String) = sqlx::query_as(
        "select id::text, title, why from suggestions where company_id = $1::uuid and kind = 'chief.lesson' and status = 'open'",
    )
    .bind(CO)
    .fetch_one(&db)
    .await
    .expect("the card");
    assert_eq!(title, "LinkedIn: Open with a number you measured");
    assert!(
        why.contains("3 posts like this got 40 responses, the others 10.5"),
        "{why}"
    );
    let told = |agent: &'static str| {
        let db = db.clone();
        async move { P::chat_block(&db, CO, agent).await.expect("block") }
    };
    assert!(!told("linkedin").await.contains("Open with a number"));
    let S::Next::Run { action, args, .. } = S::done(&db, CO, &sid, "Ann").await.expect("done")
    else {
        panic!("a free one-tap yes")
    };
    assert_eq!(
        (action.as_str(), &args["state"]),
        ("chief.lessonDecide", &json!("on"))
    );
    P::decide(&db, CO, args["id"].as_str().expect("id"), "on", None, None)
        .await
        .expect("yes");
    // Its card is answered, and every writing agent's prompt has it.
    let open: i64 = sqlx::query_scalar(
        "select count(*) from suggestions where kind = 'chief.lesson' and status = 'open'",
    )
    .fetch_one(&db)
    .await
    .expect("open");
    assert_eq!(open, 0);
    for a in ["linkedin", "newsletter", "chief", "creatives"] {
        assert!(
            told(a)
                .await
                .contains("LinkedIn: Open with a number you measured"),
            "{a}"
        );
    }
    assert_eq!(told("ads").await, "");
    let user = uuid_user(&db).await;
    let whole = memory::background(&db, CO, &user, "linkedin", "c1")
        .await
        .expect("background");
    assert!(
        whole.contains("Open with a number you measured"),
        "in the prompt itself"
    );

    // Three weeks on, six posts since the yes got less: it says so, and offers to look.
    let later = now + Duration::days(24);
    let rows: Vec<Value> = (0..6)
        .map(|i| post(100 + i, 3, "42% of deals", now + Duration::days(3 + i * 3)))
        .collect();
    P::give(&db, CO, "linkedin", &rows, later)
        .await
        .expect("later");
    S::run(&db, CO, later).await.expect("pass");
    let why: String = sqlx::query_scalar(
        "select why from suggestions where kind = 'chief.lessonCheck' and status = 'open'",
    )
    .fetch_one(&db)
    .await
    .expect("the check card");
    assert!(why.contains("Since you said yes: 3. Before: 12"), "{why}");
    // Off: no longer told.
    P::decide(&db, CO, args["id"].as_str().expect("id"), "off", None, None)
        .await
        .expect("off");
    assert!(!told("linkedin").await.contains("Open with a number"));
    assert!(
        P::decide(
            &db,
            OTHER,
            args["id"].as_str().expect("id"),
            "on",
            None,
            None
        )
        .await
        .is_err()
    );
}
async fn uuid_user(db: &sqlx::PgPool) -> String {
    sqlx::query_scalar(
        "insert into users (email, name) values ('ann@fernway.example', 'Ann') returning id::text",
    )
    .fetch_one(db)
    .await
    .expect("user")
}

#[tokio::test]
async fn accounts_are_added_once_and_removed_with_their_posts() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let a = P::add_account(&db, CO, "x", "https://twitter.com/Dana", None)
        .await
        .expect("add");
    let b = P::add_account(&db, CO, "x", "@dana", None)
        .await
        .expect("again");
    assert_eq!(a, b);
    assert!(
        P::add_account(&db, CO, "newsletter", "x", None)
            .await
            .is_err()
    );
    let p = P::from_reader(
        "x",
        "dana",
        &[
            json!({ "text": "Hi", "url": "https://x.com/dana/status/1", "date": "2026-12-01", "stats": [["Likes", "5"]] }),
        ],
    );
    P::save(&db, CO, "x", Some(&a), "public", &p, Utc::now())
        .await
        .expect("save");
    P::set_account(&db, CO, &a, false).await.expect("off");
    assert!(
        P::set_account(&db, OTHER, &a, true).await.is_err(),
        "not another company's"
    );
    let v = page(&db, CO).await;
    assert_eq!(
        (
            &v["summary"]["accounts"][0]["on"],
            &v["summary"]["accounts"][0]["posts"]
        ),
        (&json!(false), &json!(1))
    );
    P::remove_account(&db, CO, &a).await.expect("remove");
    assert_eq!(page(&db, CO).await["rows"], json!([]));
}

#[tokio::test]
async fn playbooks_keep_the_persons_order() {
    let Some((_pg, db)) = db().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let steps = json!([{ "n": 1, "agent": "pr", "what": "a" }, { "n": 2, "agent": "linkedin", "what": "b" }]);
    let plan = |title: &'static str, state: &'static str, steps: Value, ago: i32| {
        let db = db.clone();
        async move {
            sqlx::query_scalar::<_, String>(
                "insert into goal_plans (company_id, title, goal, state, steps, limit_usd, approved_at) values ($1::uuid, $2, $2, $3, $4, 1,
                   case when $3 = 'draft' then null else now() - make_interval(days => $5) end) returning id::text",
            )
            .bind(CO).bind(title).bind(state).bind(steps).bind(ago)
            .fetch_one(&db).await.expect("plan")
        }
    };
    let a = plan("Daily content", "running", steps.clone(), 3).await;
    let b = plan("Launch week", "done", steps.clone(), 2).await;
    plan("Not approved", "draft", steps.clone(), 0).await;
    plan("Stopped", "cancelled", steps.clone(), 0).await;
    plan(
        "One thing",
        "done",
        json!([{ "n": 1, "agent": "pr", "what": "a" }]),
        0,
    )
    .await;
    sqlx::query("insert into playbooks (company_id, id, name, prompt, steps, created_at) values ($1::uuid, 'pb-1', 'Win back', 'x', '[]', now() - interval '9 days')")
        .bind(CO).execute(&db).await.expect("playbook");
    let names = || {
        let db = db.clone();
        async move {
            L::list(&db, CO)
                .await
                .expect("list")
                .iter()
                .map(|p| p["name"].as_str().expect("name").to_owned())
                .collect::<Vec<_>>()
        }
    };
    assert_eq!(names().await, ["Launch week", "Daily content", "Win back"]);
    assert_eq!(
        L::chat_line(&db, CO, "chief").await,
        "",
        "no order given yet"
    );
    // The last to the top; one that isn't theirs is ignored, one not named keeps its place after.
    L::reorder(
        &db,
        CO,
        &["pb:pb-1".into(), "plan:nope".into(), format!("plan:{a}")],
        None,
    )
    .await
    .expect("order");
    assert_eq!(names().await, ["Win back", "Daily content", "Launch week"]);
    let told = L::chat_line(&db, CO, "chief").await;
    assert!(
        told.contains("1. Win back") && told.contains("2. Daily content (running)"),
        "{told}"
    );
    // A new one goes after the ones they ordered.
    plan("New one", "running", steps, 0).await;
    assert_eq!(names().await.last().map(String::as_str), Some("New one"));
    let v = L::view(&db, CO, &ViewQuery::default()).await.expect("view");
    assert_eq!(
        v["rows"][2]["href"],
        json!(format!("/agent/playbooks/plan-{b}"))
    );
}
