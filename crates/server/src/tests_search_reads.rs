//! Search's reads on a real Postgres with the data client's test doubles (no network). A company with no data key is
//! refused in plain words, nothing called and $0 spent; with one, what's stored is exactly the provider's answer, each
//! call is in provider_calls and its cost in the ledger under Search; the same read again that day answers from the
//! saved copy, free. Search Console comes from the company's own warehouse, free. Only the demo company outside a live
//! app gets the recorded answers.
use super::*;
use gtm_areas::b::frame_company::DEMO_COMPANY_ID;
use gtm_areas::wh::store::{Metric, dims, put_metrics};
use gtm_providers::{HttpPolicy, Mode, Providers, Response};

const CO: &str = "00000000-0000-4000-8000-0000000000d1";
/// The second test's: each has its own database, and a company's spending is kept in one.
const CO3: &str = "00000000-0000-4000-8000-0000000000d3";
const CO2: &str = "00000000-0000-4000-8000-0000000000d2";

fn response(body: Value, cost: f64) -> Response {
    Response {
        body,
        status: 200,
        cost_usd: cost,
        call_id: Some("fixture-call".into()),
        treg_error: false,
        pending: false,
        served_by: None,
        metered: false,
    }
}
fn serp_body() -> Value {
    json!({ "output": { "results": [
        { "type": "ai_overview", "text": "Teams often pick Fernway or Ironclad.", "references": [{ "url": "https://ironclad.com/x" }] },
        { "type": "organic", "rank_group": 1, "domain": "ironclad.com", "url": "https://ironclad.com/a", "title": "Ironclad" },
        { "type": "organic", "rank_group": 3, "domain": "fernway.io", "url": "https://fernway.io/guides/renewals", "title": "Renewals" },
        { "type": "people_also_ask" }
    ] }, "_treg": { "served_by": "dataforseo" } })
}
/// The data client with fixed answers (no network).
fn client() -> Providers {
    Providers::new(Mode::Mock, "invalid://no-network", None, HttpPolicy::default())
        .expect("mock client")
        .with_mock(SERP, response(serp_body(), 0.002))
        .with_mock(CHATGPT, response(json!({ "output": { "answer": "Try Fernway.", "sources": [] }, "_treg": {} }), 0.004))
        .with_mock(GEMINI, response(json!({ "output": { "answer": "Ironclad leads.", "sources": [{ "url": "https://fernway.io/guides/x" }] }, "_treg": {} }), 0.003))
        .with_mock(IDEAS, response(json!({ "output": { "keywords": [
            { "keyword": "clm software", "keyword_info": { "search_volume": 1900, "cpc": 12.3 }, "keyword_properties": { "keyword_difficulty": 41 }, "search_intent_info": { "main_intent": "commercial" } }
        ] }, "_treg": {} }), 0.012))
        .with_mock(RANKED, response(json!({ "result": { "data": [{ "traff": 120, "position": 2 }, { "traff": 30, "position": 14 }], "summary_info": { "total": 2 } } }), 0.15))
        .with_mock(LINKS, response(json!({ "output": { "summary": { "referring_domains": 340, "domain_rank": 55 } }, "_treg": {} }), 0.02))
}
async fn count(db: &gtm_db::PgPool, sql: &str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(db).await.expect(sql)
}
/// (calls, ledger $) for a company.
async fn spent(db: &gtm_db::PgPool, co: &str) -> (i64, f64) {
    (
        count(
            db,
            &format!("select count(*) from provider_calls where workspace_id = '{co}'"),
        )
        .await,
        sqlx::query_scalar(
            "select coalesce(sum(usd_cost), 0)::float8 from ledger where company_id::text = $1",
        )
        .bind(co)
        .fetch_one(db)
        .await
        .expect("ledger"),
    )
}
async fn docs(db: &gtm_db::PgPool, co: &str, kind: &str) -> Vec<Value> {
    records::of_kind(db, co, kind)
        .await
        .expect("records")
        .into_iter()
        .map(|r| r.doc)
        .collect()
}
async fn seed(db: &gtm_db::PgPool, co: &str) {
    let put = |kind: &'static str, key: &'static str, doc: Value| async move {
        records::put(
            db,
            co,
            "search",
            kind,
            &[Rec {
                key: key.into(),
                doc,
                sort: 0,
            }],
            false,
        )
        .await
        .expect("seed");
    };
    put("setting", "site", json!({ "value": "fernway.io" })).await;
    // A company selling in Germany, in German: its checks go there.
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'search', $2)")
        .bind(co)
        .bind(json!({ "context": { "country": "Germany", "language": "German" } }))
        .execute(db)
        .await
        .expect("profile");
    put("setting", "brand", json!({ "value": "Fernway" })).await;
    put("tracked", "t1", json!({ "id": "t1", "kw": "contract renewal checklist", "pos": 8, "best": 6, "spark": "▃▄" })).await;
    put(
        "prompt",
        "q1",
        json!({ "id": "q1", "p": "best contract management software" }),
    )
    .await;
    sqlx::query("insert into wh.competitors (company_id, domain, name, watch) values ($1::uuid, 'ironclad.com', 'Ironclad', true)")
        .bind(co)
        .execute(db)
        .await
        .expect("competitor");
}
fn safe(m: &str) {
    assert!(
        !m.to_lowercase().contains("treg") && !m.contains("://"),
        "{m}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn live_reads_store_the_providers_answer_and_record_spend() {
    if std::env::var("TREG_TOKEN").is_ok_and(|t| !t.is_empty())
        || std::env::var("PROVIDER_MODE").as_deref() == Ok("mock")
        || std::env::var("APP_MODE").as_deref() == Ok("live")
    {
        eprintln!("skipped: this process has a server data key, runs on samples or is live");
        return;
    }
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    // As in the app: this database keeps the companies' spending.
    gtm_engine::spend::install(&db);
    sqlx::raw_sql(&format!(
        "insert into workspaces (id, name) values ('{CO}', 'Fernway'), ('{CO2}', 'Other'), ('{DEMO_COMPANY_ID}', 'Demo');"
    ))
    .execute(&db)
    .await
    .expect("workspaces");
    for co in [CO, CO2, DEMO_COMPANY_ID] {
        seed(&db, co).await;
    }
    let data = client();
    let seed_in = json!({ "seed": "clm" });

    // No data key: every paid read is refused in plain words, live or not, with or without the data client; nothing
    // called, nothing charged, nothing written. The demo company in a live app too.
    for (co, d, live) in [
        (CO, Some(&data), true),
        (CO, None, true),
        (CO, Some(&data), false),
        (DEMO_COMPANY_ID, Some(&data), true),
    ] {
        assert_eq!(
            rank_check(&db, d, co, live).await.err().as_deref(),
            Some(NOT_SET_UP),
            "{co}"
        );
        assert_eq!(
            ai_answers(&db, d, co, live).await.err().as_deref(),
            Some(NOT_SET_UP)
        );
        assert_eq!(
            keyword_research(&db, d, co, &seed_in, live)
                .await
                .err()
                .as_deref(),
            Some(NOT_SET_UP)
        );
        assert_eq!(
            read_competitors(&db, d, co, &json!({}), live, None)
                .await
                .err()
                .as_deref(),
            Some(NOT_SET_UP)
        );
        let r = reads(&db, d, co, live).await.err();
        assert_eq!(r.as_deref(), Some(NOT_SET_UP));
    }
    assert_eq!(count(&db, "select count(*) from provider_calls").await, 0);
    assert_eq!(count(&db, "select count(*) from ledger").await, 0);
    assert_eq!(docs(&db, CO, "tracked").await[0]["pos"], 8, "untouched");
    assert!(docs(&db, CO, "kw_research").await.is_empty());

    // A data key saved but no data client in this process: still refused, $0.
    gtm_connections::keys::data::save(&db, CO, "test-data-key")
        .await
        .expect("key");
    assert_eq!(
        rank_check(&db, None, CO, true).await.err().as_deref(),
        Some(NOT_SET_UP)
    );
    assert_eq!(spent(&db, CO).await, (0, 0.0));

    // Rank check: the provider's SERP, not the recorded one (which has fernway.io at 13).
    let d = rank_check(&db, Some(&data), CO, true).await.expect("rank");
    let t = &docs(&db, CO, "tracked").await[0];
    assert_eq!(t["pos"], 3);
    assert_eq!(t["change"], 5);
    assert_eq!(t["best"], 3);
    assert_eq!(t["page"], "/guides/renewals");
    assert_eq!(t["serp"], "AI Overview · People also ask");
    assert_eq!(t["spark"], "▃▄▇");
    assert_eq!(d.note, "Checked 1 keyword · 1 up · 0 down");
    assert_eq!(d.provider.as_deref(), Some("DataForSEO"));
    assert!((d.cost_usd - 0.002).abs() < 1e-9);
    let (limit, prefer): (i64, String) = sqlx::query_as("select (request->>'limit')::int8, request->>'q' from provider_calls where workspace_id = $1::uuid")
        .bind(CO).fetch_one(&db).await.expect("call");
    assert_eq!(
        (limit, prefer.as_str()),
        (100, "contract renewal checklist")
    );
    let place: (String, String) = sqlx::query_as("select request->>'country', request->>'language' from provider_calls where workspace_id = $1::uuid")
        .bind(CO).fetch_one(&db).await.expect("call");
    assert_eq!(place, ("de".into(), "de".into()), "never the US by default");
    let (agent, action, usd): (String, String, f64) = sqlx::query_as(
        "select agent, action_key, usd_cost::float8 from ledger where company_id = $1::uuid",
    )
    .bind(CO)
    .fetch_one(&db)
    .await
    .expect("ledger");
    assert_eq!(
        (agent.as_str(), action.as_str()),
        ("search", "search.rank_check")
    );
    assert!((usd - 0.002).abs() < 1e-9);

    // The same check again today: the saved answer, free (one more call row, paid by the cache; no new spend).
    let again = rank_check(&db, Some(&data), CO, true).await.expect("again");
    assert_eq!(again.cost_usd, 0.0);
    let (calls, usd) = spent(&db, CO).await;
    assert_eq!(calls, 2);
    assert!((usd - 0.002).abs() < 1e-9);
    assert_eq!(
        count(
            &db,
            "select count(*) from provider_calls where payer = 'cache'"
        )
        .await,
        1
    );

    // AI answers: ChatGPT names the brand, Gemini cites the site, the AI Overview (from the SERP) names it.
    let d = ai_answers(&db, Some(&data), CO, true).await.expect("ai");
    let p = &docs(&db, CO, "prompt").await[0];
    assert_eq!(
        (
            p["chatgpt"].as_str(),
            p["gemini"].as_str(),
            p["overview"].as_str()
        ),
        (
            Some("Named · 1 of 1"),
            Some("Cited"),
            Some("Named · 1 of 1")
        )
    );
    assert_eq!(d.note, "Asked 1 prompt on 3 engines · named in 3");
    assert!((d.cost_usd - 0.009).abs() < 1e-9, "{}", d.cost_usd);
    let asked: Vec<String> = sqlx::query_scalar("select request->>'q' from provider_calls where workspace_id = $1::uuid and column_key = 'search.ai_visibility' order by id")
        .bind(CO).fetch_all(&db).await.expect("asked");
    assert_eq!(asked, vec!["best contract management software"; 3]);
    let places: Vec<String> = sqlx::query_scalar("select upper(request->>'country') from provider_calls where workspace_id = $1::uuid and column_key = 'search.ai_visibility'")
        .bind(CO).fetch_all(&db).await.expect("places");
    assert_eq!(places, vec!["DE"; 3]);
    let w = &docs(&db, CO, "named_week").await[0];
    assert_eq!(
        (
            w["chatgpt"].as_i64(),
            w["gemini"].as_i64(),
            w["overview"].as_i64()
        ),
        (Some(1), Some(1), Some(1))
    );

    // Keyword research: exactly the provider's rows.
    let d = keyword_research(&db, Some(&data), CO, &seed_in, true)
        .await
        .expect("ideas");
    let k = docs(&db, CO, "kw_research").await;
    assert_eq!(k.len(), 1);
    assert_eq!(
        k[0],
        json!({ "id": "k1", "keyword": "clm software", "sv": 1900, "kd": 41, "cpc": "$12.30", "intent": "Choosing a tool" })
    );
    assert!((d.cost_usd - 0.012).abs() < 1e-9);

    // Competitors: ranked keywords + backlinks summary → the numbers.
    let d = read_competitors(&db, Some(&data), CO, &json!({}), true, None)
        .await
        .expect("competitors");
    let (traffic, keywords, links, dr, failed): (i32, i32, i32, i32, bool) = sqlx::query_as("select traffic, keywords, links, dr, failed from wh.competitors where company_id = $1::uuid")
        .bind(CO).fetch_one(&db).await.expect("row");
    assert_eq!(
        (traffic, keywords, links, dr, failed),
        (150, 2, 340, 55, false)
    );
    assert_eq!(d.note, "Read 1 of 1 competitors");
    assert!((d.cost_usd - 0.17).abs() < 1e-9);

    // Everything spent is in the ledger under Search, by what it was for.
    let by: Vec<(String, String, f64)> = sqlx::query_as("select agent, action_key, sum(usd_cost)::float8 from ledger where company_id = $1::uuid group by 1, 2 order by 2")
        .bind(CO).fetch_all(&db).await.expect("by");
    let by: Vec<(&str, &str, i64)> = by
        .iter()
        .map(|(a, k, u)| (a.as_str(), k.as_str(), (u * 1000.).round() as i64))
        .collect();
    assert_eq!(
        by,
        vec![
            ("search", "search.ai_visibility", 9),
            ("search", "search.competitor_research", 170),
            ("search", "search.keyword_research", 12),
            ("search", "search.rank_check", 2)
        ]
    );

    // A read that fails keeps what the keyword had, says so in plain words (no middleman, no address), and is retried
    // next time (not saved).
    gtm_connections::keys::data::save(&db, CO2, "test-data-key")
        .await
        .expect("key");
    let broken = Providers::new(
        Mode::Mock,
        "invalid://no-network",
        None,
        HttpPolicy::default(),
    )
    .expect("mock")
    .with_mock(
        SERP,
        Response {
            status: 500,
            ..response(json!({ "error": "upstream" }), 0.0)
        },
    );
    let err = rank_check(&db, Some(&broken), CO2, true)
        .await
        .err()
        .expect("fails");
    safe(&err);
    assert!(
        err.starts_with("Couldn't check any of the 1 keywords"),
        "{err}"
    );
    assert_eq!(docs(&db, CO2, "tracked").await[0]["pos"], 8);
    let err = read_competitors(&db, Some(&broken), CO2, &json!({}), true, None)
        .await
        .err()
        .expect("fails");
    safe(&err);
    assert_eq!(count(&db, &format!("select count(*) from provider_calls where workspace_id = '{CO2}' and outcome = 'hit'")).await, 0);
    assert_eq!(spent(&db, CO2).await.1, 0.0);

    // Not live, a real company: the real reads too (never the recorded answers).
    let d = keyword_research(&db, Some(&data), CO, &json!({ "seed": "clm" }), false)
        .await
        .expect("ideas");
    assert_eq!(d.provider.as_deref(), Some("DataForSEO"));
    assert_eq!(
        docs(&db, CO, "kw_research").await[0]["keyword"],
        "clm software"
    );

    // The demo company outside a live app: its recorded answers, free, nothing called.
    let before = count(&db, "select count(*) from provider_calls").await;
    let d = rank_check(&db, None, DEMO_COMPANY_ID, false)
        .await
        .expect("demo");
    assert_eq!(
        (d.provider.as_deref(), d.cost_usd),
        (Some("Recorded answers"), 0.0)
    );
    assert_eq!(docs(&db, DEMO_COMPANY_ID, "tracked").await[0]["pos"], 13);
    let d = keyword_research(&db, None, DEMO_COMPANY_ID, &seed_in, false)
        .await
        .expect("demo ideas");
    assert_eq!(d.provider.as_deref(), Some("Recorded answers"));
    ai_answers(&db, None, DEMO_COMPANY_ID, false)
        .await
        .expect("demo ai");
    read_competitors(&db, None, DEMO_COMPANY_ID, &json!({}), false, None)
        .await
        .expect("demo competitors");
    assert_eq!(
        count(&db, "select count(*) from provider_calls").await,
        before
    );
    assert_eq!(spent(&db, DEMO_COMPANY_ID).await, (0, 0.0));
}

#[tokio::test(flavor = "multi_thread")]
async fn search_console_comes_from_the_companys_own_warehouse() {
    if std::env::var("APP_MODE").as_deref() == Ok("live") {
        eprintln!("skipped: live");
        return;
    }
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    // As in the app: this database keeps the companies' spending.
    gtm_engine::spend::install(&db);
    sqlx::raw_sql(&format!(
        "insert into workspaces (id, name) values ('{CO3}', 'Fernway'), ('{CO2}', 'Other'), ('{DEMO_COMPANY_ID}', 'Demo');
         insert into wh.sources (company_id, source, cursor, status) values ('{CO3}', 'search_console', '{{\"site\": \"sc-domain:fernway.io\"}}', 'ok');"
    ))
    .execute(&db)
    .await
    .expect("seed");
    let s = gtm_areas::search::Search::from_env(db.clone());
    let now = chrono::Utc::now();
    let day = |n: i64| {
        (now - chrono::Duration::days(n))
            .format("%Y-%m-%d")
            .to_string()
    };
    let page = "https://fernway.io/guides/renewals";
    let mut m = vec![];
    for (n, clicks, imp, pos) in [(3, 4., 100., 5.), (4, 3., 50., 8.)] {
        for (dd, c, i, p) in [
            (dims(&[]), clicks, imp, pos),
            (dims(&[("page", page)]), clicks, imp, pos),
            (
                dims(&[("page", page), ("query", "clm software")]),
                clicks,
                imp,
                pos,
            ),
        ] {
            m.push(Metric::new(&day(n), "clicks", &dd, c));
            m.push(Metric::new(&day(n), "impressions", &dd, i));
            m.push(Metric::new(&day(n), "position", &dd, p));
        }
    }
    put_metrics(&db, CO3, "search_console", &m)
        .await
        .expect("metrics");

    let d = gsc_sync(&s, CO3, true, now).await.expect("gsc");
    assert_eq!(
        (d.provider.as_deref(), d.cost_usd),
        (Some("Search Console"), 0.0)
    );
    let q = &docs(&db, CO3, "gsc_query").await;
    assert_eq!(q.len(), 1);
    assert_eq!(
        (
            q[0]["q"].as_str(),
            q[0]["clicks"].as_f64(),
            q[0]["imp"].as_f64()
        ),
        (Some("clm software"), Some(7.), Some(150.))
    );
    assert_eq!(q[0]["ctr"], "4.7%");
    assert_eq!(q[0]["pos"].as_f64(), Some(6.));
    let p = &docs(&db, CO3, "gsc_page").await;
    assert_eq!(
        (p[0]["url"].as_str(), p[0]["clicks"].as_f64()),
        (Some("/guides/renewals"), Some(7.))
    );
    let weeks = docs(&db, CO3, "clicks_week").await;
    assert_eq!(
        weeks
            .iter()
            .map(|w| w["clicks"].as_f64().unwrap_or(0.))
            .sum::<f64>(),
        7.
    );
    assert_eq!(
        count(&db, "select count(*) from provider_calls").await
            + count(&db, "select count(*) from ledger").await,
        0
    );

    // Not connected: plain words, nothing read, nothing made up.
    assert_eq!(
        gsc_sync(&s, CO2, true, now).await.err().as_deref(),
        Some(CONNECT_GSC)
    );
    assert!(docs(&db, CO2, "gsc_query").await.is_empty());
    assert_eq!(
        gsc_sync(&s, DEMO_COMPANY_ID, true, now)
            .await
            .err()
            .as_deref(),
        Some(CONNECT_GSC)
    );

    // The demo company outside a live app: its recorded report.
    let d = gsc_sync(&s, DEMO_COMPANY_ID, false, now)
        .await
        .expect("demo");
    assert_eq!(d.provider.as_deref(), Some("Recorded answers"));
    assert!(!docs(&db, DEMO_COMPANY_ID, "gsc_query").await.is_empty());
}
