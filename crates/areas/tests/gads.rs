//! Google Ads end to end on a real database with the outside world faked (Node `keyword-plan.check.ts` and
//! `make-charge.check.ts`): the keyword plan (merge, junk cut, piles, warehouse, picks, grouping, the Editor file),
//! ads, pages, the connection (sign-in on a fake Google), paused drafts, the forecast, edits; Make an ad's charges and
//! the customer's own key. No network beyond 127.0.0.1, no spend.

use gtm_areas::ads::engine::{Ads, BoxFut, Ports};
use gtm_areas::gads::plan::{self, GroupEdit, Inputs, Kw, Plan};
use gtm_areas::gads::{Gads, Got, Memory, PageFns, PlanIo, Row, WriteOut, Writer, make::MakeAd};
use gtm_areas::site::style::{Home, SiteStyle};
use image::{DynamicImage, ImageFormat, RgbImage};
use regex::Regex;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Cursor;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use wiremock::matchers::{body_partial_json, method, path};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

fn r(text: &str, volume: Option<f64>, low: Option<f64>, high: Option<f64>) -> Row {
    Row {
        text: text.into(),
        volume,
        low,
        high,
        competition: None,
        cost: None,
        trend: None,
    }
}
fn got(rows: Vec<Row>, usd: f64, id: &str) -> Got {
    Got {
        rows,
        usd,
        call_id: Some(id.into()),
        free: false,
    }
}

#[derive(Default)]
struct Io {
    judged: AtomicUsize,
    grouped: Mutex<String>,
    /// "plan": the check's judge; "g0": every keyword to g0; "first": the first option.
    judge_mode: Mutex<String>,
    asked: AtomicUsize,
}
impl PlanIo for Io {
    fn competitor_bids<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: &'a Inputs,
    ) -> BoxFut<'a, Result<Got, String>> {
        Box::pin(async {
            let mut a = r(
                "contract management software",
                Some(2400.),
                Some(12.),
                Some(40.),
            );
            a.cost = Some(900.);
            let mut b = r("stonehelm pricing", Some(300.), Some(8.), Some(20.));
            b.cost = Some(100.);
            Ok(got(vec![a, b], 0.3, "c1"))
        })
    }
    fn planner_site<'a>(
        &'a self,
        _: &'a str,
        site: &'a str,
        _: &'a Inputs,
    ) -> BoxFut<'a, Result<Got, String>> {
        Box::pin(async move {
            Ok(got(
                if site == "fernway.com" {
                    vec![
                        r(
                            "contracts management software",
                            Some(1900.),
                            Some(10.),
                            Some(35.),
                        ),
                        r("software contract management", Some(300.), None, None),
                        r("contract manager jobs", Some(5000.), None, None),
                        r("free contract template", Some(9000.), None, None),
                        r("legal ops tools", Some(400.), Some(5.), Some(15.)),
                        r("obscure clause thing", Some(0.), None, None),
                    ]
                } else {
                    vec![
                        r("clm software", Some(1600.), Some(15.), Some(45.)),
                        r(
                            "what is contract lifecycle management",
                            Some(2000.),
                            None,
                            None,
                        ),
                    ]
                },
                0.09,
                &format!("p:{site}"),
            ))
        })
    }
    fn planner_seeds<'a>(
        &'a self,
        _: &'a str,
        _: &'a [String],
        _: &'a Inputs,
    ) -> BoxFut<'a, Result<Option<Got>, String>> {
        Box::pin(async { Ok(None) })
    }
    fn autocomplete<'a>(
        &'a self,
        _: &'a str,
        q: &'a str,
        _: &'a Inputs,
    ) -> BoxFut<'a, Result<Got, String>> {
        Box::pin(async move {
            Ok(got(
                if q.starts_with("Contract repository") {
                    vec![r("contract repository for agencies", None, None, None)]
                } else {
                    vec![]
                },
                0.001,
                "a",
            ))
        })
    }
    fn volumes<'a>(
        &'a self,
        _: &'a str,
        words: &'a [String],
        _: &'a Inputs,
    ) -> BoxFut<'a, Result<Got, String>> {
        Box::pin(async move {
            Ok(got(
                words
                    .iter()
                    .map(|w| {
                        r(
                            w,
                            Some(if w.contains("agencies") { 90. } else { 0. }),
                            None,
                            None,
                        )
                    })
                    .collect(),
                0.09,
                "v",
            ))
        })
    }
    fn judge<'a>(
        &'a self,
        _: &'a str,
        state: &'a str,
        qs: &'a Value,
    ) -> BoxFut<'a, Result<(Value, f64, String), String>> {
        Box::pin(async move {
            let mode = self.judge_mode.lock().expect("test").clone();
            let mut a = serde_json::Map::new();
            if mode == "plan" {
                self.judged.fetch_add(1, Ordering::SeqCst);
                assert!(state.contains("<buyers>Legal ops at mid-size companies</buyers>"));
                assert!(
                    !Regex::new(r"<keyword[^>]*>free")
                        .expect("test")
                        .is_match(state),
                    "junk never reaches the judge"
                );
                let words: Vec<String> = Regex::new(r#"<keyword id="(\d+)">([^<]+)</keyword>"#)
                    .expect("test")
                    .captures_iter(state)
                    .map(|c| c[2].to_owned())
                    .collect();
                for (j, w) in words.iter().enumerate() {
                    let p = if w.contains("legal ops") {
                        0.5
                    } else if w.starts_with("what is") {
                        0.1
                    } else {
                        0.9
                    };
                    a.insert(format!("icp{j}"), json!({ "type": "noul", "noul": p }));
                    let rung = if w.contains("stonehelm") {
                        "competitor"
                    } else if w.starts_with("what is") {
                        "research"
                    } else {
                        "high_intent"
                    };
                    a.insert(
                        format!("rung{j}"),
                        json!({ "type": "choice", "choice": rung }),
                    );
                }
                assert_eq!(qs.as_object().expect("test").len(), words.len() * 2);
                return Ok((
                    Value::Object(a),
                    0.0001,
                    "typesafe/jev-1.13-20260917".into(),
                ));
            }
            self.asked.fetch_add(1, Ordering::SeqCst);
            for (k, q) in qs.as_object().expect("test") {
                let choice = if mode == "g0" {
                    assert!(state.contains("ad group whose searches"));
                    "g0".to_owned()
                } else {
                    q["criteria"]
                        .as_object()
                        .expect("test")
                        .keys()
                        .next()
                        .expect("test")
                        .clone()
                };
                a.insert(k.clone(), json!({ "choice": choice }));
            }
            Ok((Value::Object(a), 0.0001, "typesafe/jev-1.13-x".into()))
        })
    }
    fn name<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        text: &'a str,
    ) -> BoxFut<'a, Result<Option<WriteOut>, String>> {
        Box::pin(async move {
            *self.grouped.lock().expect("test") = text.to_owned();
            let re = Regex::new(r"(?m)^### (\S+) \| (Search - [^|]+) \|").expect("test");
            let groups: Vec<Value> = re
                .captures_iter(text)
                .map(|c| {
                    let (id, camp) = (c[1].to_owned(), c[2].trim().to_owned());
                    if camp.contains("Competitors") {
                        json!({ "id": id, "name": "Stonehelm", "promise": "The Stonehelm alternative for mid-size teams", "landing": "", "needsPage": "Fernway vs Stonehelm" })
                    } else {
                        json!({ "id": id, "name": "Contract management", "promise": "Every contract in one place", "landing": "https://fernway.com/product", "needsPage": "" })
                    }
                })
                .collect();
            Ok(Some(WriteOut {
                out: json!({ "groups": groups, "negatives": [{ "text": "jobs", "match": "phrase", "level": "account", "why": "job seekers" }] }),
                failed: vec![],
            }))
        })
    }
    fn pages<'a>(&'a self, _: &'a str, _: &'a str) -> BoxFut<'a, Vec<String>> {
        Box::pin(async {
            vec![
                "https://fernway.com/product".into(),
                "https://fernway.com/pricing".into(),
            ]
        })
    }
}

#[derive(Default)]
struct AdWriter {
    prompts: Mutex<Vec<String>>,
}
impl Writer for AdWriter {
    fn write<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        format: &'a str,
        title: &'a str,
        text: &'a str,
    ) -> BoxFut<'a, Result<Option<WriteOut>, String>> {
        Box::pin(async move {
            assert_eq!((format, title), ("rsa", "Ad groups to write ads for"));
            self.prompts.lock().expect("test").push(text.to_owned());
            let mut hs: Vec<String> = (0..16)
                .map(|n| {
                    if n == 2 {
                        "Too long a headline for Google ads".into()
                    } else {
                        format!("Headline number {n}")
                    }
                })
                .collect();
            hs.push("Fast setup!".into());
            Ok(Some(WriteOut {
                out: json!({ "ads": [
                    { "adGroup": "contract management", "headlines": hs, "descriptions": ["One.", "Two.", "Three.", "Four.", "x".repeat(95)], "path1": "contract mgmt", "path2": "software" },
                    { "adGroup": "Stonehelm", "headlines": ["A", "B"], "descriptions": ["C", "D"], "path1": "", "path2": "" }] }),
                failed: vec![],
            }))
        })
    }
}

#[derive(Default)]
struct Pages {
    briefs: Mutex<Vec<String>>,
}
impl PageFns for Pages {
    fn create<'a>(
        &'a self,
        _: &'a str,
        name: &'a str,
        brief: &'a str,
        _: Option<&'a Value>,
        _: Option<&'a str>,
    ) -> BoxFut<'a, Result<String, String>> {
        Box::pin(async move {
            let mut b = self.briefs.lock().expect("test");
            b.push(format!("{name} :: {brief}"));
            Ok(format!("pg{}", b.len()))
        })
    }
    fn url<'a>(
        &'a self,
        _: &'a str,
        page: &'a str,
    ) -> BoxFut<'a, Result<(String, String), String>> {
        Box::pin(async move {
            Ok(if page == "pg1" {
                ("https://go.fernway.com/stonehelm".into(), "live".into())
            } else {
                (String::new(), "draft".into())
            })
        })
    }
}

fn names(p: &Plan) -> Vec<(String, String)> {
    p.campaigns
        .iter()
        .flat_map(|c| {
            c.ad_groups
                .iter()
                .map(|g| (g.name.clone(), g.keywords.join("+")))
        })
        .collect()
}
fn kw(t: &str, v: f64, rung: &str) -> Kw {
    Kw {
        k: t.into(),
        text: t.into(),
        volume: Some(v),
        low: Some(1.),
        high: Some(2.),
        rung: Some(rung.into()),
        pile: "keep".into(),
        ..Default::default()
    }
}

async fn gads_for(
    db: &sqlx::PgPool,
    google: &MockServer,
    io: Arc<Io>,
    writer: Arc<AdWriter>,
    pages: Arc<Pages>,
) -> Gads {
    let mut g = Gads::from_env(db.clone());
    g.conn.client_id = Some("cid".into());
    g.conn.client_secret = Some("secret".into());
    g.conn.developer_token = Some("dev".into());
    g.conn.token_url = format!("{}/token", google.uri());
    g.conn.revoke_url = format!("{}/revoke", google.uri());
    g.conn.api = google.uri();
    g.io = io;
    g.writer = writer;
    g.pages = pages;
    g.providers = None;
    g.gen_key = gtm_auth::sealed::Keys::fixed(gtm_auth::sealed::Purpose::Gen, [7u8; 32]);
    g.fal_base = google.uri();
    g.hf_base = google.uri();
    g.poll_ms = Some(10);
    g.mem = Arc::new(Mutex::new(Memory::default()));
    g
}

#[tokio::test]
async fn keyword_plan_end_to_end() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("test");
    sqlx::query("insert into company_state (company_id, key, doc, version, updated_by) values ($1, 'search', $2::jsonb, 1, 't')")
        .bind(&co)
        .bind(json!({ "context": { "site": "fernway.com", "company": "Fernway", "country": "United States", "language": "English", "buyers": "Legal ops at mid-size companies", "offerings": [{ "name": "Contract repository" }] } }))
        .execute(&db)
        .await
        .expect("test");
    sqlx::query("insert into competitor_watch (company_id, domain) values ($1, 'stonehelm.com')")
        .bind(&co)
        .execute(&db)
        .await
        .expect("test");
    let google = MockServer::start().await;
    let (io, writer, pages) = (
        Arc::new(Io::default()),
        Arc::new(AdWriter::default()),
        Arc::new(Pages::default()),
    );
    *io.judge_mode.lock().expect("test") = "plan".into();
    let g = gads_for(&db, &google, io.clone(), writer.clone(), pages.clone()).await;

    let i = g.defaults(&co).await.expect("test");
    assert_eq!(
        (
            i.site.as_str(),
            i.competitors.clone(),
            i.location,
            i.lang.as_str()
        ),
        ("fernway.com", vec!["stonehelm.com".to_owned()], 2840., "en")
    );

    let id = "00000000-0000-4000-8000-000000000001";
    sqlx::query(
        "insert into ads_keyword_plans (id, company_id, inputs) values ($1::uuid, $2, $3::jsonb)",
    )
    .bind(id)
    .bind(&co)
    .bind(serde_json::to_value(&i).expect("test"))
    .execute(&db)
    .await
    .expect("test");
    let usd = g.run(id, &co, "u1", &i).await.expect("test");
    let row = g.latest(&co).await.expect("test");
    assert_eq!(row["state"], "ready");
    let mut p = Plan::from_json(&row["result"]).expect("test");
    let by = |k: &str| p.keywords.iter().find(|x| x.k == k).cloned();
    assert!(
        by("contract management software").is_some()
            && by("contracts management software").is_none()
            && by("software contract management").is_none()
    );
    assert!(
        by("contract management software")
            .expect("test")
            .bidders
            .contains(&"stonehelm.com".to_owned())
    );
    let fct = by("free contract template").expect("test");
    assert_eq!(fct.pile, "drop");
    assert!(fct.why.expect("test").contains("Junk"));
    assert_eq!(by("contract manager jobs").expect("test").pile, "drop");
    assert!(
        by("obscure clause thing")
            .expect("test")
            .why
            .expect("test")
            .contains("nobody searches")
    );
    assert_eq!(by("legal ops tools").expect("test").pile, "check");
    assert_eq!(by("clm software").expect("test").pile, "keep");
    let wi = by("what is contract lifecycle management").expect("test");
    assert_eq!(wi.pile, "drop");
    assert!(wi.why.expect("test").contains("information"));
    assert_eq!(
        by("contract repository for agencies").expect("test").volume,
        Some(90.)
    );
    assert!(io.judged.load(Ordering::SeqCst) >= 1);
    assert!(usd > 0.4 && usd < 0.6, "run cost {usd}");
    assert!(
        p.spent
            .iter()
            .any(|s| s.what == "What competitors bid on" && s.usd == 0.3)
    );

    let dim: i64 = sqlx::query_scalar("select count(*) from wh.dim_keyword")
        .fetch_one(&db)
        .await
        .expect("test");
    let srcs: Vec<String> =
        sqlx::query_scalar("select distinct source from wh.fct_keyword_month order by 1")
            .fetch_all(&db)
            .await
            .expect("test");
    let bids: Vec<(String, String, f64)> = sqlx::query_as("select domain, keyword_norm, est_monthly_cost_usd::float8 from wh.fct_advertiser_keyword_month order by 2").fetch_all(&db).await.expect("test");
    let (jn, jm): (i64, Option<String>) = sqlx::query_as(
        "select count(*), min(model) from wh.fct_keyword_judgment where company_id = $1",
    )
    .bind(&co)
    .fetch_one(&db)
    .await
    .expect("test");
    assert!(dim >= 8);
    assert!(
        srcs.contains(&"competitor_ads".into()) && srcs.contains(&"keyword_data".into()),
        "{srcs:?}"
    );
    assert_eq!(
        bids,
        vec![
            (
                "stonehelm.com".into(),
                "contract management software".into(),
                900.
            ),
            ("stonehelm.com".into(), "stonehelm pricing".into(), 100.)
        ]
    );
    assert!(jn >= 5);
    assert!(jm.expect("test").starts_with("typesafe/jev-1.13"));
    g.run("00000000-0000-4000-8000-000000000002", &co, "u1", &i)
        .await
        .expect("test");
    let n: i64 = sqlx::query_scalar("select count(*) from wh.fct_advertiser_keyword_month")
        .fetch_one(&db)
        .await
        .expect("test");
    assert_eq!(n, 2);

    assert_eq!(p.grouped, "not_yet");
    assert!(p.campaigns.is_empty());
    assert_eq!(
        *io.grouped.lock().expect("test"),
        "",
        "nothing is grouped before the person picks"
    );
    let empty = g.regroup(&co, "u1", id).await.expect("test");
    assert_eq!(empty.grouped, "failed");
    assert!(empty.group_error.expect("test").contains("Add keywords"));
    let keep: Vec<String> = p
        .keywords
        .iter()
        .filter(|x| x.pile == "keep")
        .map(|x| x.k.clone())
        .collect();
    g.decide(&co, id, &keep, "keep").await.expect("test");
    p = g.regroup(&co, "u1", id).await.expect("test");
    let grouped = io.grouped.lock().expect("test").clone();
    assert!(
        Regex::new(r"(?m)^site: fernway\.com")
            .expect("test")
            .is_match(&grouped)
    );
    assert!(Regex::new(r"(?m)^### g\d+ \| Search - High intent - US \| contract management software, clm software, contract repository for agencies$").expect("test").is_match(&grouped), "{grouped}");
    assert!(!grouped.contains("legal ops tools"));
    assert!(
        grouped.contains("https://fernway.com/pricing")
            && grouped.contains("* free contract template")
    );
    assert_eq!(
        p.campaigns
            .iter()
            .map(|c| c.name.as_str())
            .collect::<Vec<_>>(),
        ["Search - High intent - US", "Search - Competitors - US"]
    );
    assert_eq!(p.grouped, "done");
    let g0 = &p.campaigns[0].ad_groups[0];
    assert_eq!(
        g0.keywords,
        [
            "contract management software",
            "clm software",
            "contract repository for agencies"
        ]
    );
    assert_eq!(
        (g0.name.as_str(), g0.landing.as_str()),
        ("Contract management", "https://fernway.com/product")
    );
    assert_eq!(
        p.campaigns[1].ad_groups[0].needs_page,
        "Fernway vs Stonehelm"
    );
    assert_eq!(p.negatives[0].text, "jobs");

    let after = g
        .decide(&co, id, &["legal ops tools".into()], "keep")
        .await
        .expect("test");
    assert_eq!(after.decided["legal ops tools"], "keep");
    g.regroup(&co, "u1", id).await.expect("test");
    assert!(io.grouped.lock().expect("test").contains("legal ops tools"));

    let csv = plan::editor_csv(&p, &i);
    assert!(csv.starts_with("Campaign,Campaign Type,Campaign Status"));
    for want in [
        "Search - High intent - US,Search,Paused,Google search",
        "Contract management,,contract management software,Phrase,https://fernway.com/product",
        "Contract management,,contract management software,Exact",
        "Stonehelm,Enabled,,,https://fernway.com",
        ",jobs,Campaign Negative Phrase,",
    ] {
        assert!(csv.contains(want), "{want}");
    }

    // ---- ads, pages, paused drafts in Google Ads ----
    let (wa, _) = g.write_ads(&co, "u1", id).await.expect("test");
    let prompts = writer.prompts.lock().expect("test").clone();
    assert!(
        prompts[0]
            .lines()
            .any(|l| l == "## Ad group: Contract management")
            && prompts[0]
                .lines()
                .any(|l| l == "landing page: https://fernway.com/product")
    );
    let ads = wa.ads.clone().expect("test");
    let ad = ads
        .iter()
        .find(|a| a.ad_group == "Contract management")
        .expect("test");
    assert_eq!(ad.headlines.len(), 15);
    assert!(
        ad.headlines
            .iter()
            .all(|h| h.len() <= 30 && !h.contains('!'))
    );
    assert_eq!(
        (ad.descriptions.len(), ad.path1.as_str()),
        (4, "contract-mgmt")
    );
    assert!(!ads.iter().any(|a| a.ad_group == "Stonehelm"));
    assert_eq!(prompts.len(), 2);
    assert!(
        prompts[1].lines().any(|l| l == "## Ad group: Stonehelm")
            && !prompts[1]
                .lines()
                .any(|l| l == "## Ad group: Contract management")
    );
    let rsa_bad = gtm_areas::gads::write::check(
        "rsa",
        &json!({ "ads": [{ "adGroup": "Contract management", "headlines": ["Only one!"], "descriptions": ["x".repeat(95)], "path1": "far too long a path", "path2": "" }] }),
        "## Ad group: Contract management\n## Ad group: Stonehelm",
    )
    .join(" | ");
    for want in [
        "no ad for: stonehelm",
        "1 headlines",
        "over 90",
        "exclamation",
        "path over 15",
    ] {
        assert!(rsa_bad.contains(want), "{want} in {rsa_bad}");
    }

    let (_, made) = g
        .make_pages(&co, id, None, false, false)
        .await
        .expect("test");
    assert_eq!(made, 1);
    let b0 = pages.briefs.lock().expect("test")[0].clone();
    assert!(b0.starts_with("Stonehelm · Google Ads :: A Google Ads landing page for people searching: stonehelm pricing"), "{b0}");
    assert!(b0.contains("without naming the competitor"));
    assert_eq!(
        g.make_pages(&co, id, None, false, false)
            .await
            .expect("test")
            .1,
        0
    );
    let rp = g.refresh_pages(&co, id).await.expect("test");
    assert_eq!(
        rp.pages.expect("test")["Stonehelm"],
        json!({ "id": "pg1", "url": "https://go.fernway.com/stonehelm", "status": "live" })
    );

    // The connection: sign in on a fake Google; the one ad account under the manager is picked.
    Mock::given(method("POST")).and(path("/token")).respond_with(ResponseTemplate::new(200).set_body_json(json!({ "access_token": "at1", "refresh_token": "rt1", "expires_in": 3600, "scope": "https://www.googleapis.com/auth/adwords openid email" }))).mount(&google).await;
    Mock::given(method("GET"))
        .and(path("/customers:listAccessibleCustomers"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "resourceNames": ["customers/9990001111"] })),
        )
        .mount(&google)
        .await;
    Mock::given(method("POST")).and(path("/customers/9990001111/googleAds:searchStream")).respond_with(ResponseTemplate::new(200).set_body_json(json!([{ "results": [
        { "customerClient": { "id": "9990001111", "descriptiveName": "Fernway MCC", "manager": true, "level": "0" } },
        { "customerClient": { "id": "1234567890", "descriptiveName": "Fernway US", "manager": false, "currencyCode": "USD", "testAccount": false, "level": "1" } }] }]))).mount(&google).await;
    let now = chrono::Utc::now().timestamp_millis();
    let (url, cookie) = g.conn.start_auth(&co, "u1", now, None).await.expect("test");
    let state = reqwest::Url::parse(&url)
        .expect("test")
        .query_pairs()
        .find(|(k, _)| k == "state")
        .expect("test")
        .1
        .into_owned();
    let (c2, picked, seen) = g
        .conn
        .callback(Some("code1"), Some(&state), None, Some(&cookie), now)
        .await
        .expect("test");
    assert_eq!((c2.as_str(), picked, seen), (co.as_str(), true, 2));
    let st = g.conn.status(&co, false).await;
    assert_eq!(st["state"], "ready", "{st}");
    assert_eq!(st["picked"][0]["via"], "9990001111");

    let pushes = Arc::new(Mutex::new(Vec::<Value>::new()));
    let seen_push = pushes.clone();
    let lost = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let losing = lost.clone();
    Mock::given(method("POST"))
        .and(path("/customers/1234567890/googleAds:mutate"))
        .respond_with(move |req: &Request| {
            let b: Value = serde_json::from_slice(&req.body).expect("test");
            let login = req.headers.get("login-customer-id").map(|v| v.to_str().expect("test").to_owned());
            seen_push.lock().expect("test").push(json!({ "body": b, "login": login }));
            if b["validateOnly"] == true {
                return ResponseTemplate::new(200).set_body_json(json!({}));
            }
            if losing.load(Ordering::SeqCst) {
                return ResponseTemplate::new(503).set_body_json(json!({ "error": { "code": 503, "message": "timed out" } }));
            }
            let res: Vec<Value> = b["mutateOperations"].as_array().expect("test").iter().map(|x| if x.get("campaignOperation").is_some() { json!({ "campaignResult": { "resourceName": "customers/1234567890/campaigns/555" } }) } else { json!({}) }).collect();
            ResponseTemplate::new(200).set_body_json(json!({ "mutateOperationResponses": res }))
        })
        .mount(&google)
        .await;
    assert_eq!(
        g.push_to_google(&co, id, "999", 20., false, None, None)
            .await
            .expect_err("test"),
        "Pick one of your ad accounts"
    );
    assert!(
        g.push_to_google(&co, id, "1234567890", 0., false, None, None)
            .await
            .expect_err("test")
            .contains("1 or more")
    );
    // Any amount from 1 up: 50,000 a day (rupees, yen, or a big account) is checked with Google, not refused.
    let big = g
        .push_to_google(&co, id, "1234567890", 50_000., true, None, None)
        .await
        .expect("no maximum");
    assert_eq!(big["proposal"]["dailyBudget"], 50000);
    assert_eq!(big["proposal"]["currency"], "USD");
    pushes.lock().expect("test").clear();
    let dry = g
        .push_to_google(&co, id, "1234567890", 25., true, None, None)
        .await
        .expect("test");
    let sent = pushes.lock().expect("test").clone();
    assert_eq!(sent.len(), 1);
    assert_eq!(
        (
            sent[0]["body"]["validateOnly"].clone(),
            dry["dryRun"].clone()
        ),
        (json!(true), json!(true))
    );
    assert_eq!(
        (
            sent[0]["login"].as_str(),
            sent[0]["body"]["partialFailure"].clone()
        ),
        (Some("9990001111"), json!(false))
    );
    let ops = sent[0]["body"]["mutateOperations"]
        .as_array()
        .expect("test")
        .clone();
    let camps: Vec<&Value> = ops
        .iter()
        .filter_map(|x| x.get("campaignOperation"))
        .map(|x| &x["create"])
        .collect();
    assert!(camps.iter().all(|c| c["status"] == "PAUSED"
        && c["advertisingChannelType"] == "SEARCH"
        && c["networkSettings"]["targetSearchNetwork"] == false
        && c["networkSettings"]["targetContentNetwork"] == false
        && c["geoTargetTypeSetting"]["positiveGeoTargetType"] == "PRESENCE"));
    assert!(camps.iter().all(|c| {
        Regex::new(r"^customers/1234567890/campaigns/-\d+$")
            .expect("test")
            .is_match(c["resourceName"].as_str().expect("test"))
    }));
    assert_eq!(
        ops.iter()
            .find_map(|x| x.get("campaignBudgetOperation"))
            .expect("test")["create"]["amountMicros"],
        "25000000"
    );
    assert!(ops.iter().any(
        |x| x["campaignCriterionOperation"]["create"]["location"]["geoTargetConstant"]
            == "geoTargetConstants/2840"
    ));
    let kws: Vec<String> = ops
        .iter()
        .filter_map(|x| x.get("adGroupCriterionOperation"))
        .map(|x| {
            format!(
                "{}/{}",
                x["create"]["keyword"]["text"].as_str().expect("test"),
                x["create"]["keyword"]["matchType"].as_str().expect("test")
            )
        })
        .collect();
    assert!(
        kws.contains(&"clm software/PHRASE".into()) && kws.contains(&"clm software/EXACT".into())
    );
    assert!(
        ops.iter()
            .any(|x| x["sharedCriterionOperation"]["create"]["keyword"]["text"] == "jobs")
    );
    let ad_op = &ops
        .iter()
        .find_map(|x| x.get("adGroupAdOperation"))
        .expect("test")["create"];
    assert_eq!(
        ad_op["ad"]["responsiveSearchAd"]["headlines"]
            .as_array()
            .expect("test")
            .len(),
        15
    );
    assert_eq!(
        ad_op["ad"]["finalUrls"],
        json!(["https://fernway.com/product"])
    );
    let no_check = g
        .push_to_google(
            &co,
            id,
            "1234567890",
            25.,
            false,
            None,
            Some("owner@fernway.com"),
        )
        .await
        .expect_err("test");
    assert_eq!(no_check, "Check the changes first, then create them");
    let token = dry["proposal"]["token"].as_str().expect("test").to_owned();
    let real = g
        .push_to_google(
            &co,
            id,
            "1234567890",
            25.,
            false,
            Some(&token),
            Some("owner@fernway.com"),
        )
        .await
        .expect("test");
    let sent = pushes.lock().expect("test").clone();
    assert_eq!(
        (
            sent.len(),
            sent[1]["body"]["validateOnly"].clone(),
            sent[2]["body"]["validateOnly"].clone()
        ),
        (3, json!(true), json!(false))
    );
    assert_eq!(real["result"]["pushed"].as_array().expect("test").len(), 1);
    assert_eq!(
        real["result"]["pushed"][0]["campaigns"][0]["resource"],
        "customers/1234567890/campaigns/555"
    );
    assert_eq!(
        (
            real["counts"]["campaigns"].clone(),
            real["counts"]["ads"].clone()
        ),
        (json!(2), json!(1))
    );
    let audits: i64 = sqlx::query_scalar("select count(*) from action_audit where tool = 'google_ads.create_paused_drafts' and actor = 'owner@fernway.com'").fetch_one(&db).await.expect("test");
    assert_eq!(audits, 1);

    // #7: Google made the batch and its answer was lost: the same confirmation doesn't make another.
    let dry = g
        .push_to_google(&co, id, "1234567890", 25., true, None, None)
        .await
        .expect("checked again");
    let token = dry["proposal"]["token"].as_str().expect("test").to_owned();
    lost.store(true, Ordering::SeqCst);
    let made = || {
        pushes
            .lock()
            .expect("test")
            .iter()
            .filter(|p| p["body"]["validateOnly"] == false)
            .count()
    };
    for _ in 0..2 {
        g.push_to_google(
            &co,
            id,
            "1234567890",
            25.,
            false,
            Some(&token),
            Some("o@f.com"),
        )
        .await
        .expect_err("no clear answer");
    }
    assert_eq!(made(), 2, "one before, and this batch sent once, not twice");
    lost.store(false, Ordering::SeqCst);

    let fc = Arc::new(Mutex::new(Vec::<Value>::new()));
    let fc2 = fc.clone();
    Mock::given(method("POST"))
        .and(path("/customers/1234567890:generateKeywordForecastMetrics"))
        .respond_with(move |req: &Request| {
            let mut l = fc2.lock().expect("test");
            l.push(serde_json::from_slice(&req.body).expect("test"));
            if l.len() == 2 {
                return ResponseTemplate::new(400).set_body_json(json!({ "error": { "code": 400, "message": "INVALID_ARGUMENT: keyword too long", "status": "INVALID_ARGUMENT" } }));
            }
            ResponseTemplate::new(200).set_body_json(json!({ "campaignForecastMetrics": { "clicks": 120.4, "costMicros": "450000000", "averageCpcMicros": "3750000" } }))
        })
        .mount(&google)
        .await;
    let f = g
        .forecast_plan(&co, id, None, 30.)
        .await
        .expect("test")
        .extra["forecast"]
        .clone();
    let b0 = fc.lock().expect("test")[0].clone();
    assert_eq!(
        b0["campaign"]["biddingStrategy"]["maximizeClicksBiddingStrategy"]["dailyTargetSpendMicros"],
        "30000000"
    );
    assert!(
        b0["campaign"]["adGroups"][0]["keywords"]
            .as_array()
            .expect("test")
            .iter()
            .any(|k| k["matchType"] == "EXACT")
    );
    assert!(
        Regex::new(r"^\d{4}-\d{2}-\d{2}$")
            .expect("test")
            .is_match(b0["forecastPeriod"]["startDate"].as_str().expect("test"))
    );
    assert_eq!(
        (
            f["campaigns"][0]["clicks"].clone(),
            f["campaigns"][0]["cost"].clone(),
            f["campaigns"][0]["cpc"].clone()
        ),
        (json!(120), json!(450), json!(3.75))
    );
    assert!(
        f["campaigns"][1]["error"]
            .as_str()
            .expect("test")
            .contains("Google said")
    );
    assert_eq!(f["total"]["clicks"], 120);
    assert!(
        g.forecast_plan(&co, id, None, 0.)
            .await
            .expect_err("test")
            .contains("1 or more")
    );

    // ---- the person's edits ----
    let mv = |keys: &[&str], to: &str, new_group: Option<&str>| GroupEdit::Move {
        keys: keys.iter().map(|s| s.to_string()).collect(),
        to: to.into(),
        new_group: new_group.map(str::to_owned),
    };
    let e = g
        .edit_groups(&co, id, &mv(&["clm software"], "Stonehelm", None))
        .await
        .expect("test");
    assert!(
        names(&e)
            .iter()
            .any(|(n, k)| n == "Stonehelm" && k == "stonehelm pricing+clm software")
    );
    assert!(
        !names(&e)
            .iter()
            .any(|(n, k)| n == "Contract management" && k.contains("clm software"))
    );
    let e = g
        .edit_groups(
            &co,
            id,
            &mv(
                &["stonehelm pricing", "clm software"],
                "Stonehelm switchers",
                Some("Search - Competitors - US"),
            ),
        )
        .await
        .expect("test");
    assert!(
        !names(&e).iter().any(|(n, _)| n == "Stonehelm"),
        "an ad group left empty goes"
    );
    assert!(names(&e).iter().any(|(n, _)| n == "Stonehelm switchers"));
    let e = g
        .edit_groups(
            &co,
            id,
            &GroupEdit::Rename {
                group: "Stonehelm switchers".into(),
                name: "Switch from Stonehelm".into(),
            },
        )
        .await
        .expect("test");
    assert!(names(&e).iter().any(|(n, _)| n == "Switch from Stonehelm"));
    assert!(
        g.edit_groups(
            &co,
            id,
            &GroupEdit::Rename {
                group: "Switch from Stonehelm".into(),
                name: "contract management".into()
            }
        )
        .await
        .expect_err("test")
        .contains("Another ad group")
    );
    let e = g
        .decide(
            &co,
            id,
            &["contract repository for agencies".into()],
            "drop",
        )
        .await
        .expect("test");
    assert!(
        !names(&e)
            .iter()
            .any(|(_, k)| k.contains("contract repository for agencies")),
        "unpicking takes it out of its ad group"
    );
    let e = g
        .decide(&co, id, &["clm software".into()], "check")
        .await
        .expect("test");
    assert!(e.decided.get("clm software").is_none());

    // ---- the draft by code, Jev only for the unsure ones ----
    *io.judge_mode.lock().expect("test") = "g0".into();
    let mut i2 = i.clone();
    i2.brand = "Fernway".into();
    i2.competitors = vec!["stonehelm.com".into(), "quillsign.com".into()];
    let ks = vec![
        kw("contract renewal software", 900., "high_intent"),
        kw("contract renewal tracking", 300., "high_intent"),
        kw("renewal reminders for contracts", 100., "high_intent"),
        kw("clause library software", 500., "high_intent"),
        kw("clause library tool", 200., "high_intent"),
        kw("legal intake software", 400., "high_intent"),
        kw("legal intake form", 150., "high_intent"),
        kw("contract tools for lawyers", 80., "high_intent"),
        kw("fernway login", 50., "brand"),
        kw("stonehelm vs quillsign", 700., "competitor"),
        kw("quillsign alternative", 600., "competitor"),
    ];
    let (dg, _) = plan::draft_groups(io.as_ref(), &co, &i2, &ks).await;
    assert_eq!(
        dg.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
        [
            "Search - Brand - US",
            "Search - High intent - US",
            "Search - Competitors - US"
        ]
    );
    let hi = &dg[1].ad_groups;
    let wh = |t: &str| {
        hi.iter()
            .find(|g| g.keywords.iter().any(|k| k == t))
            .map(|g| g.id.clone())
    };
    assert_eq!(
        wh("contract renewal tracking"),
        wh("contract renewal software")
    );
    assert_eq!(wh("clause library tool"), wh("clause library software"));
    assert_ne!(wh("clause library tool"), wh("contract renewal software"));
    assert_eq!(wh("legal intake form"), wh("legal intake software"));
    let comp: Vec<(String, String)> = dg[2]
        .ad_groups
        .iter()
        .map(|g| (g.name.clone(), g.keywords.join("+")))
        .collect();
    assert_eq!(
        comp,
        [
            (
                "Stonehelm Alternative".to_owned(),
                "stonehelm vs quillsign".to_owned()
            ),
            (
                "Quillsign Alternative".into(),
                "quillsign alternative".into()
            )
        ]
    );
    assert!(
        io.asked.load(Ordering::SeqCst) <= 1,
        "Jev only for the keywords code can't place"
    );

    // 1,000 keywords: groups stay small enough for one ad, every keyword placed once.
    *io.judge_mode.lock().expect("test") = "first".into();
    let topics = [
        "contract",
        "invoice",
        "renewal",
        "clause",
        "signature",
        "approval",
        "vendor",
        "procurement",
        "nda",
        "obligation",
        "compliance",
        "audit",
        "playbook",
        "redline",
        "template",
        "workflow",
        "repository",
        "intake",
        "matter",
        "spend",
    ];
    let cats = ["software", "tool", "management", "tracking", "automation"];
    let quals = [
        "for lawyers",
        "for startups",
        "for enterprise",
        "pricing",
        "ai",
        "online",
        "best",
        "reviews",
        "for small business",
        "cloud",
    ];
    let mut big = vec![];
    let mut v = 0;
    for t in topics {
        for c in cats {
            for q in quals {
                let text = if q.starts_with("for") {
                    format!("{t} {c} {q}")
                } else {
                    format!("{q} {t} {c}")
                };
                big.push(kw(&text, (5000 - (v % 4900)) as f64, "high_intent"));
                v += 1;
            }
        }
    }
    i2.competitors = vec![];
    let t0 = std::time::Instant::now();
    let (bg, _) = plan::draft_groups(io.as_ref(), &co, &i2, &big).await;
    let all: Vec<_> = bg.iter().flat_map(|c| c.ad_groups.iter()).collect();
    let mut sizes: Vec<usize> = all.iter().map(|g| g.keywords.len()).collect();
    sizes.sort_by(|a, b| b.cmp(a));
    assert_eq!(sizes.iter().sum::<usize>(), 1000);
    let uniq: std::collections::HashSet<&String> =
        all.iter().flat_map(|g| g.keywords.iter()).collect();
    assert_eq!(uniq.len(), 1000);
    assert!((50..=200).contains(&all.len()), "{} ad groups", all.len());
    assert!(sizes.iter().filter(|n| **n > 25).count() as f64 <= all.len() as f64 * 0.05);
    assert!(t0.elapsed().as_millis() < 5000);
}

// ---- Make an ad ------------------------------------------------------------------------------------------------

struct Pics {
    live: bool,
    fail: Mutex<Option<usize>>,
}
fn png(w: u32, h: u32) -> Vec<u8> {
    let mut out = Cursor::new(vec![]);
    DynamicImage::ImageRgb8(RgbImage::from_pixel(w, h, image::Rgb([20, 90, 200])))
        .write_to(&mut out, ImageFormat::Png)
        .expect("test");
    out.into_inner()
}
impl Ports for Pics {
    fn live(&self, _company: &str) -> bool {
        self.live
    }
    fn data<'a>(
        &'a self,
        _: &'a str,
        _: BTreeMap<String, String>,
        _: &'a str,
        _: &'a str,
    ) -> BoxFut<'a, Result<(Value, f64), String>> {
        Box::pin(async { Err("no".into()) })
    }
    fn write<'a>(
        &'a self,
        _: &'a str,
        _: &'a str,
        _: &'a str,
    ) -> BoxFut<'a, Result<Option<String>, String>> {
        Box::pin(async { Ok(None) })
    }
    fn home<'a>(&'a self, _: &'a str, _: &'a str) -> BoxFut<'a, Option<Home>> {
        Box::pin(async { None })
    }
    fn style<'a>(&'a self, _: &'a str, _: &'a str) -> BoxFut<'a, Option<SiteStyle>> {
        Box::pin(async { None })
    }
    fn picture<'a>(
        &'a self,
        _: &'a str,
        _: Value,
        key: &'a str,
    ) -> BoxFut<'a, Result<Vec<u8>, String>> {
        Box::pin(async move {
            let fail = *self.fail.lock().expect("test");
            if fail.is_some_and(|f| key.ends_with(&format!(":{f}"))) {
                return Err("The picture failed".into());
            }
            Ok(png(1024, 1536))
        })
    }
}

#[tokio::test]
async fn make_an_ad_charges() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Ledgerly') returning id::text")
            .fetch_one(&db)
            .await
            .expect("test");
    let fal = MockServer::start().await;
    let g = gads_for(
        &db,
        &fal,
        Arc::new(Io::default()),
        Arc::new(AdWriter::default()),
        Arc::new(Pages::default()),
    )
    .await;
    let dir = std::env::temp_dir().join(format!("gtm-gads-{}", std::process::id()));
    let files = gtm_files::Store {
        r2: None,
        local: dir.clone(),
        production: false,
    };
    let pics = |live: bool| {
        Arc::new(Pics {
            live,
            fail: Mutex::new(None),
        })
    };
    let ads_with = |p: Arc<Pics>| Ads {
        db: db.clone(),
        files: files.clone(),
        ports: p,
        credits: Default::default(),
        checks: true,
    };
    let base = |own: Option<(String, String)>| MakeAd {
        company: co.clone(),
        video: false,
        size: gtm_areas::ads::make::size("meta-4x5").expect("test"),
        versions: 2.,
        headline: "Close in 3 days".into(),
        sub: None,
        cta: None,
        brief: "A calendar".into(),
        motion: None,
        brand: gtm_areas::ads::make::BrandLook {
            name: "Ledgerly".into(),
            colors: vec!["#0f5132".into()],
            fonts: gtm_areas::ads::make::Fonts {
                head: "Inter".into(),
                body: "Inter".into(),
            },
            tone: None,
        },
        ref_key: None,
        show_name: false,
        own,
        user: Some("u1".into()),
    };
    let wait = |id: String| {
        let g = g.clone();
        async move {
            for _ in 0..100 {
                if let Some(j) = g.get_ad_job(&id).await
                    && j.state != "making"
                {
                    return j;
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
            panic!("still making");
        }
    };
    let ledger = |id: String| {
        let db = db.clone();
        let co = co.clone();
        async move {
            let r: Vec<(String, f64)> = sqlx::query_as("select status, credits::float8 from ledger where company_id = $1::uuid and action_key = 'creatives.ad_image' and ref like $2 order by ref")
                .bind(co)
                .bind(format!("ad:{id}%"))
                .fetch_all(&db)
                .await
                .expect("test");
            r
        }
    };

    // No live data: stand-ins, nothing charged.
    let ads = ads_with(pics(false));
    let j = wait(g.start_ad(&ads, base(None)).await.id).await;
    assert_eq!(j.state, "ready");
    assert!(ledger(j.id.clone()).await.is_empty());
    assert!(
        dir.join(format!(
            "{}{}-0.jpg",
            gtm_areas::ads::make::ad_prefix(&co),
            j.id
        ))
        .exists()
    );

    // Live on the gateway: each version held, then settled at its cost.
    let live = pics(true);
    let ads = ads_with(live.clone());
    let j = wait(g.start_ad(&ads, base(None)).await.id).await;
    let l = ledger(j.id.clone()).await;
    assert_eq!((j.state.as_str(), l.len()), ("ready", 2));
    assert!(l.iter().all(|x| x.0 == "settled" && x.1 > 0.), "{l:?}");

    // A failed version is refunded; the other is charged.
    *live.fail.lock().expect("test") = Some(1);
    let j = wait(g.start_ad(&ads, base(None)).await.id).await;
    assert_eq!(j.versions[1]["state"], "failed");
    assert_eq!(j.versions[1]["error"], "The picture failed");
    let mut st: Vec<String> = ledger(j.id.clone())
        .await
        .into_iter()
        .map(|x| x.0)
        .collect();
    st.sort();
    assert_eq!(st, ["refunded", "settled"]);

    // The customer's own fal key: runs on fal (faked here), nothing logged.
    *live.fail.lock().expect("test") = None;
    Mock::given(method("POST")).and(path("/openai/gpt-image-2.5/sunburst/text-to-image")).and(body_partial_json(json!({ "quality": "medium", "output_format": "jpeg" })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "status_url": format!("{}/q/status", fal.uri()), "response_url": format!("{}/q/result", fal.uri()) })))
        .mount(&fal)
        .await;
    Mock::given(method("GET"))
        .and(path("/q/status"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "status": "COMPLETED" })))
        .mount(&fal)
        .await;
    Mock::given(method("GET"))
        .and(path("/q/result"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "images": [{ "url": format!("{}/img.png", fal.uri()) }] })),
        )
        .mount(&fal)
        .await;
    Mock::given(method("GET"))
        .and(path("/img.png"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(png(1024, 1536)))
        .mount(&fal)
        .await;
    let j = wait(
        g.start_ad(&ads, base(Some(("fal".into(), "fal-test".into()))))
            .await
            .id,
    )
    .await;
    assert_eq!(
        (j.state.as_str(), j.pay.as_str()),
        ("ready", "fal"),
        "{:?}",
        j.versions
    );
    assert!(ledger(j.id.clone()).await.is_empty());
    let auth: Vec<String> = fal
        .received_requests()
        .await
        .expect("test")
        .iter()
        .filter_map(|r| {
            r.headers
                .get("authorization")
                .map(|v| v.to_str().expect("test").to_owned())
        })
        .collect();
    assert!(auth.iter().all(|a| a == "Key fal-test"));

    // A job cut off by a restart: its unfinished versions are marked, and their holds given back.
    let hold = gtm_engine::ledger::reserve(
        &db,
        gtm_engine::ledger::Reserve {
            company: &co,
            user: "app",
            agent: "creatives",
            action_key: "creatives.ad_image",
            units: 1.,
            reference: "ad:cutoff1:1",
            credits: None,
            why: "",
        },
        Default::default(),
    )
    .await
    .expect("hold");
    sqlx::query("insert into ad_jobs (id, company_id, kind, size, pay, state, versions, started_at) values ('cutoff1', $1, 'image', 'meta-4x5', 'credits', 'making', $2, now())")
        .bind(&co)
        .bind(json!([{ "state": "ready", "key": "x" }, { "state": "making", "hold": hold.id.to_string() }]))
        .execute(&db)
        .await
        .expect("test");
    let j = g.get_ad_job("cutoff1").await.expect("test");
    assert_eq!(
        (j.state.as_str(), j.versions[1]["error"].as_str()),
        ("ready", Some("Stopped · make it again"))
    );
    assert!(
        j.versions[1].get("hold").is_none(),
        "the hold is never shown"
    );
    assert_eq!(ledger("cutoff1".into()).await[0].0, "refunded");

    // A durable job whose process was replaced: the worker carries it on with the versions not made yet (the cut-off
    // version's hold given back first), and the screen keeps saying "making" meanwhile.
    let hold = gtm_engine::ledger::reserve(
        &db,
        gtm_engine::ledger::Reserve {
            company: &co,
            user: "app",
            agent: "creatives",
            action_key: "creatives.ad_image",
            units: 1.,
            reference: "ad:resume1:1",
            credits: None,
            why: "",
        },
        Default::default(),
    )
    .await
    .expect("hold");
    sqlx::query("insert into ad_jobs (id, company_id, kind, size, pay, state, versions, started_at) values ('resume1', $1, 'image', 'meta-4x5', 'credits', 'making', $2, now())")
        .bind(&co)
        .bind(json!([{ "state": "ready", "key": "x" }, { "state": "making", "hold": hold.id.to_string() }]))
        .execute(&db)
        .await
        .expect("test");
    let input = json!({ "companyId": co, "video": false, "size": "meta-4x5", "versions": 2, "headline": "Close in 3 days", "brief": "A calendar",
        "brand": { "name": "Ledgerly", "colors": ["#0f5132"] }, "showName": false, "userId": "u1" });
    sqlx::query("insert into durable_jobs (id, kind, owner, input, progress, beat) values ('resume1', 'ad', $1, $2, '{}'::jsonb, now() - interval '10 minutes')")
        .bind(&co)
        .bind(&input)
        .execute(&db)
        .await
        .expect("test");
    assert_eq!(g.get_ad_job("resume1").await.expect("test").state, "making");
    gtm_areas::durable::define(
        "ad",
        gtm_areas::gads::make::ad_runner(g.clone(), ads_with(pics(false))),
    );
    assert_eq!(gtm_areas::durable::resume(&db).await.expect("resume"), 1);
    let j = wait("resume1".into()).await;
    assert_eq!(
        (
            j.state.as_str(),
            j.versions[0]["key"].as_str(),
            j.versions[1]["state"].as_str()
        ),
        ("ready", Some("x"), Some("ready")),
        "{:?}",
        j.versions
    );
    assert_eq!(ledger("resume1".into()).await[0].0, "refunded");

    // The customer's own keys: sealed, last 4 only, pay default.
    g.put_key(&co, "fal", "fal-key-abcdefgh-1234")
        .await
        .expect("test");
    assert_eq!(
        g.key_status(&co).await.expect("test")["keys"]["fal"]["last4"],
        "1234"
    );
    assert_eq!(g.key_status(&co).await.expect("test")["pay"], "fal");
    assert_eq!(
        g.get_key(&co, "fal").await.expect("test").as_deref(),
        Some("fal-key-abcdefgh-1234")
    );
    assert_eq!(
        g.set_pay(&co, "higgsfield").await.expect_err("test"),
        "Connect that account first"
    );
    g.remove_key(&co, "fal").await.expect("test");
    assert_eq!(
        g.key_status(&co).await.expect("test"),
        json!({ "keys": {}, "pay": "credits" })
    );
    let _ = std::fs::remove_dir_all(&dir);
}
