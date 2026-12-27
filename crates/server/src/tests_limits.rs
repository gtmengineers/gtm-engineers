//! Limits that used to stop a person for no good reason, on a real Postgres with a fake Instantly: a send
//! of more than 1,000 people goes in batches and picks up where it stopped, ABM's list holds 2,000 and says when it
//! can't take more, the weekly cap is any whole number from 1 to 50, and competitors past 10 are added at the monthly
//! cost the person agreed to.
use crate::api::actions::outbound_jobs::send_with;
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use gtm_areas::b::records::{self, Rec};
use gtm_areas::outbound::{self as ob, sender::Out};
use gtm_auth::member::Auth;
use serde_json::{Value, json};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use tower::ServiceExt;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn rec(id: String, v: Value) -> Rec {
    Rec {
        key: id,
        doc: json!({ "value": v }),
        sort: 0,
    }
}
async fn people(db: &gtm_db::PgPool, ws: &str, from: usize, to: usize) {
    let (mut leads, mut drafts) = (vec![], vec![]);
    for i in from..to {
        let name = format!("Person N{i:05}");
        leads.push(rec(
            format!("l{i:05}"),
            json!({ "id": format!("l{i:05}"), "name": name, "email": format!("p{i:05}@acme.example"), "domain": "acme.example" }),
        ));
        drafts.push(rec(
            format!("d{i:05}"),
            json!({ "id": format!("d{i:05}"), "to": name, "company": "Acme", "subject": "Quick idea", "first": "Hi", "body": "Hi there", "checks": [], "state": "approved" }),
        ));
    }
    records::put(db, ws, "outbound", "outbound.LEADS", &leads, false)
        .await
        .expect("leads");
    records::put(db, ws, "outbound", "outbound.DRAFTS", &drafts, false)
        .await
        .expect("drafts");
}
async fn unsent(db: &gtm_db::PgPool, ws: &str) -> usize {
    records::of_kind(db, ws, "outbound.DRAFTS")
        .await
        .expect("drafts")
        .iter()
        .filter(|r| r.doc["value"]["sentAt"].is_null())
        .count()
}

#[tokio::test]
async fn a_send_over_a_thousand_goes_in_batches_and_picks_up_where_it_stopped() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let ws: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let server = MockServer::start().await;
    ob::sender::set_out(&ws, Out::fake(&server.uri()));
    sqlx::query("insert into client_secrets (workspace_id, name, value) values ($1::uuid, 'INSTANTLY_API_KEY', 'test-instantly-key')")
        .bind(&ws).execute(&db).await.expect("key");
    people(&db, &ws, 0, 2100).await;

    Mock::given(method("GET")).and(path("/instantly/accounts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [{ "email": "ana@fernway.io", "status": 1, "warmup_status": 1, "daily_limit": 40 }] })))
        .mount(&server).await;
    // No campaign the first time; it's there from then on.
    Mock::given(method("GET"))
        .and(path("/instantly/campaigns"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "items": [] })))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/instantly/campaigns"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(
                json!({ "items": [{ "id": "c-big", "name": "Big one", "status": 0 }] }),
            ),
        )
        .with_priority(2)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/instantly/campaigns"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({ "id": "c-big", "name": "Big one" })),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/instantly/campaigns/c-big/activate"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({})))
        .mount(&server)
        .await;
    // Who Instantly has: it can't say at first, then it can (everyone it took, in the campaign).
    let can_say = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let says = can_say.clone();
    Mock::given(method("POST"))
        .and(path("/instantly/leads/list"))
        .respond_with(move |r: &wiremock::Request| {
            if !says.load(Ordering::SeqCst) {
                return ResponseTemplate::new(400).set_body_json(json!({ "message": "Not now" }));
            }
            let b: Value = serde_json::from_slice(&r.body).expect("json");
            ResponseTemplate::new(200).set_body_json(
                json!({ "items": [{ "id": b["contacts"][0], "status": 1, "campaign": "c-big" }] }),
            )
        })
        .mount(&server)
        .await;
    // The 2nd request is refused, the 3rd never gets a clear answer; the others work.
    let n = Arc::new(AtomicUsize::new(0));
    let seen = n.clone();
    Mock::given(method("POST"))
        .and(path("/instantly/leads/add"))
        .respond_with(move |r: &wiremock::Request| {
            let b: Value = serde_json::from_slice(&r.body).expect("json");
            let leads = b["leads"].as_array().expect("leads");
            match seen.fetch_add(1, Ordering::SeqCst) {
                1 => ResponseTemplate::new(400).set_body_json(json!({ "message": "List too busy" })),
                2 => ResponseTemplate::new(502),
                _ => ResponseTemplate::new(200).set_body_json(json!({
                    "leads_uploaded": leads.len(),
                    "created_leads": leads.iter().map(|l| json!({ "id": l["email"], "email": l["email"] })).collect::<Vec<_>>(),
                })),
            }
        })
        .mount(&server)
        .await;
    let sent = || async {
        server
            .received_requests()
            .await
            .unwrap_or_default()
            .iter()
            .filter(|r| r.url.path() == "/instantly/leads/add")
            .map(|r| {
                let b: Value = serde_json::from_slice(&r.body).expect("json");
                let l = b["leads"].as_array().expect("leads").clone();
                (l.len(), l[0]["email"].as_str().unwrap_or("").to_owned())
            })
            .collect::<Vec<_>>()
    };
    let hits = |p: &'static str| {
        let server = &server;
        async move {
            server
                .received_requests()
                .await
                .unwrap_or_default()
                .iter()
                .filter(|r| r.method.as_str() == "POST" && r.url.path() == p)
                .count()
        }
    };
    let input = json!({ "campaign": "Big one" });
    // The company is in Chicago and saved its own days and hours: the campaign is made with them.
    sqlx::query("update workspaces set tz = 'America/Chicago' where id = $1::uuid")
        .bind(&ws)
        .execute(&db)
        .await
        .expect("tz");
    let h = ob::rules::send_hours(&db, &ws).await.expect("hours");
    assert_eq!(h.words(), "Monday to Friday, 9 AM to 5 PM Chicago time");
    ob::rules::save_thresholds(&db, &ws, &json!({ "days": [2, 3], "hours_from": "10:00" }))
        .await
        .expect("saved");
    assert!(
        ob::rules::save_thresholds(&db, &ws, &json!({ "hours_to": "07:00" }))
            .await
            .is_err()
    );

    // The first 1,000 go; the second batch is refused: said plainly, and the campaign isn't started.
    let e = send_with(&db, &ws, &input, "job:t", true)
        .await
        .err()
        .expect("stopped");
    assert!(
        e.starts_with("1000 of 2100 people are in “Big one” in Instantly, not started yet.")
            && e.ends_with("press Send again for the rest"),
        "{e}"
    );
    assert!(
        e.encode_utf16().count() <= 240,
        "short enough to be shown: {e}"
    );
    assert_eq!(
        unsent(&db, &ws).await,
        2100,
        "nothing is sent until it starts"
    );
    assert_eq!(hits("/instantly/campaigns/c-big/activate").await, 0);

    // One more is approved meanwhile, and the campaign box says something else: Send finishes the send it was.
    people(&db, &ws, 2100, 2101).await;
    let other = json!({ "campaign": "Another name" });
    let e = send_with(&db, &ws, &other, "job:t", true)
        .await
        .err()
        .expect("unclear");
    assert!(e.contains("may already have gone out"), "{e}");
    // Unclear, and Instantly can't say who it has: nothing more goes.
    send_with(&db, &ws, &other, "job:t", true)
        .await
        .err()
        .expect("still unclear");
    assert_eq!(n.load(Ordering::SeqCst), 3, "not asked again");

    // Instantly says it has them. That batch isn't sent again; the last 100 go and the campaign starts, once.
    can_say.store(true, Ordering::SeqCst);
    let d = send_with(&db, &ws, &other, "job:t", true)
        .await
        .expect("finished");
    assert!(
        d.note
            .starts_with("Finished the earlier send: 2100 emails to Instantly · Big one")
            && d.note.contains("1 more to send"),
        "{}",
        d.note
    );
    let went = sent().await;
    assert_eq!(
        went.iter().map(|x| x.0).collect::<Vec<_>>(),
        [1000, 1000, 1000, 100]
    );
    assert_eq!(went[1].1, went[2].1, "the refused batch, the same people");
    assert_eq!(hits("/instantly/campaigns").await, 1, "one campaign");
    let made = server
        .received_requests()
        .await
        .unwrap_or_default()
        .into_iter()
        .find(|r| r.method.as_str() == "POST" && r.url.path() == "/instantly/campaigns")
        .expect("made");
    let made: Value = serde_json::from_slice(&made.body).expect("json");
    let sched = &made["campaign_schedule"]["schedules"][0];
    assert_eq!(sched["timezone"], "America/Chicago");
    assert_eq!(sched["timing"], json!({ "from": "10:00", "to": "17:00" }));
    assert_eq!(
        sched["days"],
        json!({ "0": false, "1": false, "2": true, "3": true, "4": false, "5": false, "6": false })
    );
    assert_eq!(hits("/instantly/campaigns/c-big/activate").await, 1);
    assert_eq!(unsent(&db, &ws).await, 1, "only the one approved later");

    // Two cards approved together, under different names: one goes, the other finds nobody new. Nobody is written to twice.
    let (one, two) = (
        json!({ "campaign": "Card one" }),
        json!({ "campaign": "Card two" }),
    );
    let (a, b) = tokio::join!(
        send_with(&db, &ws, &one, "job:a", true),
        send_with(&db, &ws, &two, "job:b", true),
    );
    assert_eq!(u8::from(a.is_ok()) + u8::from(b.is_ok()), 1);
    let other = a.err().or(b.err()).expect("the other card");
    assert!(other.starts_with("Nothing new to send"), "{other}");
    assert_eq!(sent().await.len(), 5, "one more request, one person");
    assert_eq!(unsent(&db, &ws).await, 0);
}

async fn signed_in() -> Option<(
    gtm_db::testing::TempPg,
    gtm_db::PgPool,
    String,
    Router,
    String,
)> {
    let pg = gtm_db::testing::TempPg::start().await?;
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, "ann@fernway.example", "Ann Owner")
        .await
        .expect("ann");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(&ann.id).bind(&co).execute(&db).await.expect("role");
    let cookie = format!(
        "gtm_sid={}",
        gtm_auth::own::start_session(&db, &ann.id)
            .await
            .expect("sid")
    );
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    Some((pg, db, co, crate::api::routes(api, true), cookie))
}
async fn call(app: &Router, m: &str, uri: &str, b: Value, cookie: &str) -> (StatusCode, Value) {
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
                .body(if m == "GET" {
                    Body::empty()
                } else {
                    Body::from(b.to_string())
                })
                .expect("req"),
        )
        .await
        .expect("res");
    let st = r.status();
    let bytes = axum::body::to_bytes(r.into_body(), 16 << 20)
        .await
        .expect("body");
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn abm_takes_two_thousand_accounts_and_any_weekly_cap() {
    let Some((_pg, db, co, app, cookie)) = signed_in().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    for (cap, ok) in [
        (1., true),
        (4., true),
        (50., true),
        (0., false),
        (51., false),
        (2.5, false),
    ] {
        let (s, v) = call(
            &app,
            "POST",
            "/api/abm/settings",
            json!({ "weeklyCap": cap }),
            &cookie,
        )
        .await;
        assert_eq!(s == StatusCode::OK, ok, "{cap}: {v}");
        if ok {
            assert_eq!(v["settings"]["weeklyCap"].as_f64(), Some(cap));
        } else {
            assert_eq!(v["error"], "Pick a whole number from 1 to 50 a week");
        }
    }
    let picks = |from: usize, to: usize| {
        let l: Vec<Value> = (from..to)
            .map(|i| json!({ "entityId": "7b0a2f0e-6b1f-4b5e-9d2a-0c1d2e3f4a5b", "domain": format!("company-{i:05}.example"), "tier": 3 }))
            .collect();
        json!({ "picks": l })
    };
    let (s, v) = call(&app, "POST", "/api/abm/accounts", picks(0, 1990), &cookie).await;
    assert_eq!(s, StatusCode::OK, "{}", v["error"]);
    assert_eq!(v["added"], 1990);
    // 15 more don't fit: none are added, and it says by how many.
    let (s, v) = call(
        &app,
        "POST",
        "/api/abm/accounts",
        picks(1990, 2005),
        &cookie,
    )
    .await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        v["error"],
        "The list holds up to 2,000 accounts and has 1990. Pick 5 fewer; none were added"
    );
    let (s, _) = call(
        &app,
        "POST",
        "/api/abm/accounts",
        picks(1980, 2000),
        &cookie,
    )
    .await;
    assert_eq!(s, StatusCode::OK, "ones already there don't count again");
    let (_, v) = call(&app, "GET", "/api/abm/accounts", Value::Null, &cookie).await;
    assert_eq!(v["accounts"].as_array().map(Vec::len), Some(2000));
    assert_eq!(
        gtm_areas::abm::tag::targets(&db, &co)
            .await
            .expect("targets")
            .len(),
        2000
    );
}

#[tokio::test]
async fn an_eleventh_competitor_needs_its_monthly_cost_agreed() {
    let Some((_pg, db, co, app, cookie)) = signed_in().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let ten: Vec<Value> = (0..10)
        .map(|i| json!({ "domain": format!("rival-{i}.example"), "on": true, "mine": true }))
        .collect();
    sqlx::query("insert into company_state (company_id, key, doc, version) values ($1, 'search', $2, 1)")
        .bind(&co)
        .bind(json!({ "setup": "done", "context": { "site": "fernway.example", "company": "Fernway" }, "competitors": ten }))
        .execute(&db)
        .await
        .expect("state");
    let add = |args: Value| {
        let (app, cookie) = (app.clone(), cookie.clone());
        async move {
            let (s, v) = call(
                &app,
                "POST",
                "/api/a/search.act",
                json!({ "name": "addCompetitor", "args": args }),
                &cookie,
            )
            .await;
            assert_eq!(s, StatusCode::OK, "{v}");
            v["result"].as_str().unwrap_or("").to_owned()
        }
    };
    let month = || async {
        let (s, v) = call(&app, "GET", "/api/competitors/track", Value::Null, &cookie).await;
        assert_eq!(s, StatusCode::OK, "{v}");
        (
            v["addMonth"]["now"].as_f64().expect("now"),
            v["addMonth"]["next"].as_f64().expect("next"),
        )
    };
    // No paid check is on: one more costs nothing a month.
    assert_eq!(month().await, (0., 0.));
    assert!(
        add(json!(["free.example"]))
            .await
            .contains("the new monthly cost shows there first")
    );
    assert_eq!(add(json!(["free.example", 0])).await, "");

    // The monthly refresh is on: the new cost is shown, and adding without agreeing to it changes nothing.
    sqlx::query("insert into schedules (company_id, key, enabled, next_at) values ($1, 'search.competitor_refresh', true, now() + interval '9 days') on conflict (company_id, key) do update set enabled = true")
        .bind(&co).execute(&db).await.expect("on");
    let (now, next) = month().await;
    assert!(now > 0. && next > now, "{now} {next}");
    let said = add(json!(["paid.example", now])).await;
    assert!(
        said.contains(&format!("${next:.2} a month (now ${now:.2})")),
        "{said}"
    );
    let watched = || async {
        sqlx::query_scalar::<_, Value>(
            "select doc->'competitors' from company_state where company_id = $1 and key = 'search'",
        )
        .bind(&co)
        .fetch_one(&db)
        .await
        .expect("list")
        .as_array()
        .map_or(0, Vec::len)
    };
    assert_eq!(watched().await, 11);
    assert_eq!(add(json!(["paid.example", next])).await, "");
    assert_eq!(watched().await, 12);

    // 50 is the most.
    let fifty: Vec<Value> = (0..50)
        .map(|i| json!({ "domain": format!("rival-{i}.example"), "on": true }))
        .collect();
    sqlx::query("update company_state set doc = jsonb_set(doc, '{competitors}', $2) where company_id = $1 and key = 'search'")
        .bind(&co).bind(json!(fifty)).execute(&db).await.expect("fifty");
    assert_eq!(
        add(json!(["over.example", 999])).await,
        "50 of 50 tracked · remove one to add another"
    );
}

/// The totals leave room for real work; the silence watchdog (3 minutes) is what stops a stuck AI.
#[test]
fn long_work_gets_the_time_it_needs() {
    use gtm_areas::b::runs::{CHAT_CAP, SILENCE, WORK_CAP};
    assert_eq!(CHAT_CAP.as_secs(), 60 * 60);
    assert_eq!(WORK_CAP.as_secs(), 4 * 60 * 60);
    assert_eq!(SILENCE.as_secs(), 180);
}

#[test]
fn nothing_given_is_cut_short() {
    let many: Vec<Value> = (0..1500).map(|i| json!({ "n": i })).collect();
    assert_eq!(ob::tableio::rows_from(&json!(many)).len(), 1500);
    let text: Vec<String> = (0..1500).map(|i| format!("site{i}.example")).collect();
    assert_eq!(ob::finding::parse_targets(&text.join("\n")).len(), 1500);
}

/// A daily playbook puts 15 to-dos on Work a run; the others wait and come in the next runs, each once.
#[tokio::test]
async fn a_playbooks_people_past_fifteen_wait_their_turn() {
    use crate::api::actions::playbook_jobs::put_todos;
    let Some((_pg, db, co, _app, _cookie)) = signed_in().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let card = |i: usize| json!({ "id": format!("pb:p1:connect:{i:02}"), "agent": "outbound", "grp": "needs", "title": format!("Connect with {i}"), "source": "playbook:p1" });
    let on_work = || async {
        sqlx::query_scalar::<_, i64>(
            "select count(*) from needs_attention where company_id = $1::uuid and id like 'pb:p1:%'",
        )
        .bind(&co)
        .fetch_one(&db)
        .await
        .expect("n")
    };
    let run = |cards: Vec<Value>, now: bool| {
        let (db, co) = (db.clone(), co.clone());
        async move {
            put_todos(&db, &co, "p1", "connect", cards, now)
                .await
                .expect("put")
        }
    };
    assert_eq!(run((0..40).map(card).collect(), false).await, (15, 25));
    assert_eq!(on_work().await, 15);
    // Next day: two seen before, one new. The oldest waiting go first.
    assert_eq!(
        run(vec![card(3), card(20), card(40)], false).await,
        (15, 11)
    );
    assert_eq!(on_work().await, 30);
    // A form fill goes straight on.
    assert_eq!(run(vec![card(90)], true).await, (1, 0));
    assert_eq!(run(vec![], false).await, (11, 0));
    assert_eq!(run(vec![card(5)], false).await, (0, 0), "never asked twice");
    assert_eq!(on_work().await, 42);
}

/// Find accounts: the number asked for, at the price shown for that number, read page by page.
#[tokio::test]
async fn find_accounts_takes_the_number_asked_for_at_its_price() {
    let Some((_pg, db, ws, app, cookie)) = signed_in().await else {
        return;
    };
    const AT: &str = "/api/outbound/find-accounts";
    let icp = json!({ "industries": ["Legal"], "employees_min": 11, "employees_max": 200, "countries": ["United States"], "titles": ["COO"] });
    ob::settings::save_icp(&db, &ws, &icp).await.expect("icp");
    let c = |n: Value| json!({ "industries": ["Legal"], "employees_min": 11, "employees_max": 200, "signals": ["funding"], "titles": ["COO"], "limit": n });
    let up = async |n: usize| {
        let b = json!({ "action": "price", "criteria": c(json!(n)) });
        let (st, v) = call(&app, "POST", AT, b, &cookie).await;
        assert_eq!((st, &v["rows"]), (StatusCode::OK, &json!(n)), "{v}");
        v["up"].as_f64().expect("a price")
    };
    let (three, forty, hundreds) = (up(3).await, up(40).await, up(250).await);
    assert!(
        three < forty && forty < hundreds,
        "{three} {forty} {hundreds}"
    );
    // Without the price for that number agreed, nothing starts.
    for b in [
        json!({ "criteria": c(json!(250)) }),
        json!({ "criteria": c(json!(250)), "agreed": forty }),
        json!({ "criteria": c(json!(0)), "agreed": forty }),
    ] {
        let (st, v) = call(&app, "POST", AT, b, &cookie).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{v}");
    }
    let runs = "select count(*) from play_runs";
    let n: i64 = sqlx::query_scalar(runs).fetch_one(&db).await.expect("runs");
    assert_eq!(n, 0, "nothing started");
    // One page, then as many as 250 need.
    let one = up(100).await;
    let b = json!({ "criteria": c(json!(100)), "agreed": one });
    let (st, page) = call(&app, "POST", AT, b, &cookie).await;
    assert_eq!(st, StatusCode::OK, "{page}");
    let b = json!({ "criteria": c(json!(250)), "agreed": hundreds });
    let (st, v) = call(&app, "POST", AT, b, &cookie).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert!(
        v["records"].as_i64() > page["records"].as_i64(),
        "past one page: {page} {v}"
    );
    let found = v["records"].as_u64();
    let (_, v) = call(&app, "GET", AT, Value::Null, &cookie).await;
    let total = v["total"].as_u64().expect("total");
    assert_eq!(Some(total), found, "{v}");
    // Fewer than asked for is said, never passed over.
    assert_eq!(v["note"].is_string(), total < 250, "{}", v["note"]);
}
