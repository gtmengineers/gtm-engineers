//! The shared tables under Fivetran's names, on a real Postgres: a booked call finds its deal by who booked it, the
//! guest is asked for once (and once more after the call), a newsletter isn't a post, an AI answer lists the pages it
//! cites, buying signals carry the company, nobody sees another company's rows, and what is written down about each
//! table is what the table is.
use chrono::{Duration, Utc};
use gtm_areas::b::measure as M;
use gtm_areas::wh::{ask, contracts};
use gtm_db::testing::TempPg;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, Mutex};
use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};

async fn company(db: &PgPool, name: &str) -> String {
    sqlx::query_scalar("insert into workspaces (name, domain) values ($1, 'https://www.fernway.example/') returning id::text")
        .bind(name)
        .fetch_one(db)
        .await
        .expect("ws")
}
async fn sql(db: &PgPool, co: &str, q: &str) -> Vec<Value> {
    ask::query(db, co, q)
        .await
        .unwrap_or_else(|e| panic!("{q}: {e}"))["rows"]
        .as_array()
        .cloned()
        .expect("rows")
}

#[tokio::test]
async fn one_question_across_the_shared_tables() {
    let Some(pg) = TempPg::start().await else {
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let (co, other) = (company(&db, "Fernway").await, company(&db, "Other").await);
    for q in [
        "insert into entities (id, workspace_id, kind, key, attrs) values ('00000000-0000-4000-8000-00000000ac01', $1::uuid, 'company', 'acme.com', '{\"name\": \"Acme\"}')",
        "insert into wh.deals (company_id, source, external_id, name, amount, created_at, account_id) values ($1::uuid, 'hubspot', 'd1', 'Acme pilot', 9000, now(), '00000000-0000-4000-8000-00000000ac01')",
        "insert into calendar_bookings (company_id, source, external_id, event, booked_at, cancelled, status, start_time, invitee_email, no_show) values
           ($1::uuid, 'cal-com', 'b1', 'demo', now() - interval '3 days', false, 'booked', now() - interval '1 day', 'ann@acme.com', false),
           ($1::uuid, 'cal-com', 'b2', 'demo', now() - interval '3 days', false, 'booked', now() - interval '1 day', 'joe@gmail.com', true),
           ($1::uuid, 'cal-com', 'b3', 'demo', now() - interval '3 days', true, 'canceled', null, 'ann@acme.com', null)",
        "insert into own_posts (company_id, platform, post_key, body, posted_at, numbers, source) values
           ($1::uuid, 'linkedin', 'p1', 'How we cut review time', now(), '{\"views\": 900, \"reposts\": 4}', 'public'),
           ($1::uuid, 'newsletter', 'mailchimp:c9', E'Three clauses to fix\\nDecember issue', now(), '{\"sent\": 500, \"opens\": 200, \"clicks\": 40, \"unsubs\": 2}', 'connected'),
           ($1::uuid, 'substack', 's1', 'A note', now(), '{\"likes\": 3}', 'public')",
        "insert into rank_checks (company_id, week, keyword, pos, url) values ($1, '2026-12-14', 'clause library', 4, 'https://www.fernway.example/clauses/'), ($1, '2026-12-21', 'clause library', 9, 'https://www.fernway.example/clauses/')",
        "insert into ai_checks (company_id, week, prompt_id, question, engine, run, you_at, cited, text, sources) values ($1, '2026-12-21', 'q', 'best clause library', 'ChatGPT', 1, 2, true, 'Try Fernway.',
           '[{\"domain\": \"g2.com\", \"url\": \"https://www.g2.com/clm\"}, {\"domain\": \"blog.fernway.example\", \"url\": \"https://blog.fernway.example/a\"}, {\"domain\": \"notfernway.example\", \"url\": \"https://notfernway.example/\"}]')",
        "insert into abm_accounts (id, company_id, domain, name, tier, stage, score, score_7d) values ('a1', $1, 'acme.com', 'Acme', 1, 'engaged', 62, 40)",
        "insert into abm_signals (id, company_id, account_id, domain, kind, weight, at, source, detail, dedupe_key) values ('s1', $1, 'a1', 'acme.com', 'visit_high', 20, now(), 'tag', '{\"path\": \"/pricing\"}', 'k1')",
    ] {
        sqlx::query(q)
            .bind(&co)
            .execute(&db)
            .await
            .unwrap_or_else(|e| panic!("{q}: {e}"));
    }
    // Which booked calls became deals.
    let r = sql(&db, &co, "select count(*)::int as calls, count(d.id)::int as deals, sum(d.amount)::int as amount, count(*) filter (where b.is_no_show)::int as no_shows
                             from wh_mart.fct_booking b left join wh.deals d on d.account_id = b.account_id where not b.is_canceled").await;
    assert_eq!(
        r,
        [json!({ "calls": 2, "deals": 1, "amount": 9000, "no_shows": 1 })]
    );
    let r = sql(
        &db,
        &co,
        "select platform, impressions::int as n, shares::int as s from wh_mart.fct_post order by 1",
    )
    .await;
    assert_eq!(
        r,
        [
            json!({ "platform": "linkedin", "n": 900, "s": 4 }),
            json!({ "platform": "substack", "n": null, "s": null })
        ]
    );
    let r = sql(&db, &co, "select platform, campaign_id, subject_line, sends::int as sends, unique_opens::int as opens from wh_mart.fct_email_campaign").await;
    assert_eq!(
        r,
        [
            json!({ "platform": "mailchimp", "campaign_id": "c9", "subject_line": "Three clauses to fix", "sends": 500, "opens": 200 })
        ],
        "a Substack note without email numbers isn't a campaign"
    );
    let r = sql(&db, &co, "select position, best_position, url_path from wh_mart.fct_keyword_rank order by date_week desc limit 1").await;
    assert_eq!(
        r,
        [json!({ "position": 9, "best_position": 4, "url_path": "/clauses" })]
    );
    let r = sql(&db, &co, "select c.hostname, c.is_own_site, a.is_mentioned from wh_mart.fct_ai_citation c join wh_mart.fct_ai_answer a using (run_id) order by c.citation_index").await;
    assert_eq!(
        r,
        [
            json!({ "hostname": "g2.com", "is_own_site": false, "is_mentioned": true }),
            json!({ "hostname": "blog.fernway.example", "is_own_site": true, "is_mentioned": true }),
            json!({ "hostname": "notfernway.example", "is_own_site": false, "is_mentioned": true })
        ]
    );
    let r = sql(&db, &co, "select s.company_name, s.signal_type, s.url_path, c.buying_stage, c.intent_score from wh_mart.fct_buying_signal s join wh_mart.fct_company_score c using (company_domain)").await;
    assert_eq!(
        r,
        [
            json!({ "company_name": "Acme", "signal_type": "visit_high", "url_path": "/pricing", "buying_stage": "engaged", "intent_score": 62 })
        ]
    );
    // Every one of them holds nothing for another company, and is what its written contract says.
    let mut real = serde_json::Map::new();
    for t in ask::MART {
        if t.0.starts_with("fct_") && t.0 != "fct_ad_daily" {
            let n = sql(
                &db,
                &other,
                &format!("select count(*)::int as n from wh_mart.{}", t.0),
            )
            .await;
            assert_eq!(n, [json!({ "n": 0 })], "{}", t.0);
        }
        let cols: Vec<(String, String)> = sqlx::query_as(
            "select a.attname::text, format_type(a.atttypid, null) from pg_attribute a where a.attrelid = ('wh_mart.' || $1)::regclass and a.attnum > 0 and not a.attisdropped order by a.attnum",
        )
        .bind(t.0)
        .fetch_all(&db)
        .await
        .expect("columns");
        real.insert(t.0.into(), json!(cols));
    }
    if let Ok(p) = std::env::var("SHARED_COLUMNS") {
        std::fs::write(p, Value::Object(real).to_string()).expect("written");
        return;
    }
    let short = |t: &str| match t {
        "timestamp with time zone" => "timestamptz".to_owned(),
        x => x.to_owned(),
    };
    for t in ask::MART {
        let c = contracts::CONTRACTS
            .iter()
            .chain(contracts::SHARED.iter())
            .find(|c| c.table == t.0)
            .unwrap_or_else(|| panic!("{} has no written contract", t.0));
        if !contracts::SHARED.iter().any(|x| x.table == t.0) {
            continue;
        }
        let want: Vec<(String, String)> = c
            .columns
            .iter()
            .map(|x| (x.name.clone(), x.kind.clone()))
            .collect();
        let got: Vec<(String, String)> = real[t.0]
            .as_array()
            .expect("columns")
            .iter()
            .map(|x| {
                (
                    x[0].as_str().unwrap_or("").to_owned(),
                    short(x[1].as_str().unwrap_or("")),
                )
            })
            .collect();
        assert_eq!(want, got, "{}", t.0);
        assert!(
            c.key.iter().all(|k| got.iter().any(|g| g.0 == *k)),
            "{}",
            t.0
        );
        assert!(contracts::odcs(c).contains("kind: DataContract"));
        // One row is what it says: its key never repeats.
        let twice: i64 = sqlx::query_scalar(&format!(
            "select count(*) from (select 1 from wh_mart.{} group by {} having count(*) > 1) x",
            t.0,
            c.key.join(", ")
        ))
        .fetch_one(&db)
        .await
        .expect("key");
        assert_eq!(twice, 0, "{}", t.0);
    }
}

#[tokio::test]
async fn who_booked_a_calendly_call_is_asked_once_and_again_after_it() {
    let Some(pg) = TempPg::start().await else {
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co = company(&db, "Fernway").await;
    gtm_connections::keys::secrets::put(&db, &co, "key:composio", Some("ak_stand_in_123"))
        .await
        .expect("key");
    sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status) values ($1::uuid, 'calendly', 'composio', 'ca_1', 'active')")
        .bind(&co).execute(&db).await.expect("connection");
    let fake = MockServer::start().await;
    let asked: Arc<Mutex<usize>> = Arc::default();
    let n = asked.clone();
    let now = Utc::now();
    let (booked, start, end) = (
        now - Duration::days(1),
        now + Duration::hours(2),
        now + Duration::hours(3),
    );
    Mock::given(any()).respond_with(move |r: &Request| {
        let b = String::from_utf8_lossy(&r.body).into_owned();
        let data = if b.contains("/invitees") {
            *n.lock().expect("n") += 1;
            assert!(b.contains("https://api.calendly.com/scheduled_events/E1/invitees"), "{b}");
            json!({ "collection": [{ "email": "Ann@acme.com", "no_show": null, "rescheduled": false, "tracking": { "utm_source": "linkedin" } }] })
        } else if b.contains("/users/me") {
            json!({ "resource": { "uri": "https://api.calendly.com/users/U1" } })
        } else {
            json!({ "collection": [{ "uri": "https://api.calendly.com/scheduled_events/E1", "name": "Demo", "status": "active", "created_at": booked.to_rfc3339(), "start_time": start.to_rfc3339(), "end_time": end.to_rfc3339() }], "pagination": {} })
        };
        ResponseTemplate::new(200).set_body_json(json!({ "successful": true, "status": 200, "data": data }))
    }).mount(&fake).await;
    let mut search = gtm_areas::search::Search::from_env(db.clone());
    search.composio_base = fake.uri();
    for (at, want) in [
        (now, 1),
        (now + Duration::hours(1), 1),
        (now + Duration::hours(5), 2),
        (now + Duration::hours(6), 2),
    ] {
        M::read_calendars(&db, &search, Some(&co), Duration::zero(), at)
            .await
            .expect("read");
        assert_eq!(*asked.lock().expect("n"), want, "{at}");
    }
    let r = sql(&db, &co, "select status, invitee_email, invitee_domain, is_no_show, utm_source, end_time > start_time as timed from wh_mart.fct_booking").await;
    assert_eq!(
        r,
        [
            json!({ "status": "booked", "invitee_email": "ann@acme.com", "invitee_domain": "acme.com", "is_no_show": false, "utm_source": "linkedin", "timed": true })
        ]
    );
}

/// The guide's queries all run, need only tables that exist, and one company with several calls and deals isn't counted
/// twice.
#[tokio::test]
async fn every_example_in_the_guide_runs() {
    use gtm_areas::wh::guide;
    let Some(pg) = TempPg::start().await else {
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co = company(&db, "Fernway").await;
    let known = |t: &&str| *t == "deals" || ask::MART.iter().any(|m| m.0 == *t);
    for (tables, how) in guide::JOINS {
        assert!(tables.iter().all(&known), "{how}");
    }
    for q in [
        "insert into entities (id, workspace_id, kind, key, attrs) values ('00000000-0000-4000-8000-00000000ac01', $1::uuid, 'company', 'acme.com', '{\"name\": \"Acme\"}')",
        "insert into wh.deals (company_id, source, external_id, name, amount, created_at, won, account_id) values ($1::uuid, 'hubspot', 'd1', 'Pilot', 1, now(), true, '00000000-0000-4000-8000-00000000ac01'), ($1::uuid, 'hubspot', 'd2', 'More', 1, now(), null, '00000000-0000-4000-8000-00000000ac01')",
        "insert into calendar_bookings (company_id, source, external_id, event, booked_at, cancelled, status, invitee_email) values ($1::uuid, 'cal-com', 'b1', 'demo', now(), false, 'booked', 'ann@acme.com'), ($1::uuid, 'cal-com', 'b2', 'demo', now(), false, 'booked', 'bo@acme.com'), ($1::uuid, 'cal-com', 'b3', 'demo', now(), false, 'booked', 'joe@gmail.com')",
        "insert into rank_checks (company_id, week, keyword, pos, url) values ($1, '2026-12-14', 'clause library', 4, 'https://www.fernway.example/a'), ($1, '2026-12-21', 'clause library', 9, 'https://www.fernway.example/a')",
    ] {
        sqlx::query(q)
            .bind(&co)
            .execute(&db)
            .await
            .unwrap_or_else(|e| panic!("{q}: {e}"));
    }
    for (question, tables, q) in guide::EXAMPLES {
        assert!(
            tables.iter().all(|t| known(t) && q.contains(*t)),
            "{question}"
        );
        let r = sql(&db, &co, q).await;
        if *question == "How many booked calls became deals?" {
            assert_eq!(
                r,
                [json!({ "calls": 3, "companies_with_a_deal": 1, "deals": 2, "won": 1 })]
            );
        }
        if *question == "Which keywords slipped?" {
            assert_eq!(r[0]["position"], 9, "{r:?}");
        }
    }
    let t = ask::tables(&db, &co).await.expect("tables");
    let asked: Vec<&str> = t["guide"]["examples"]
        .as_array()
        .expect("examples")
        .iter()
        .filter_map(|e| e["question"].as_str())
        .collect();
    assert_eq!(
        asked,
        [
            "How are we doing across everything?",
            "How many booked calls became deals?",
            "Which keywords slipped?"
        ]
    );
    // The daily summary says what the tables it's made of say, for this company only.
    let r = sql(
        &db,
        &co,
        "select source, number_name, value::int as n from wh_mart.fct_daily_number order by 1, 2",
    )
    .await;
    assert_eq!(
        r,
        [
            json!({ "source": "cal-com", "number_name": "calls_booked", "n": 3 }),
            json!({ "source": "hubspot", "number_name": "deals_created", "n": 2 })
        ],
        "a won deal without a close date has no day"
    );
    let other = company(&db, "Other").await;
    assert_eq!(
        sql(
            &db,
            &other,
            "select count(*)::int as n from wh_mart.fct_daily_number"
        )
        .await,
        [json!({ "n": 0 })]
    );
}
