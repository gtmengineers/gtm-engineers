//! The competitor routes (`/api/competitors/*`) against real Postgres, every outside call faked: adding a competitor
//! (their own site, ad libraries, people), what's tracked and the presets, pasted links and people, the ad / people /
//! website checks and the changes they record, competitor research (ad reads, search ads, landing page screenshots),
//! site structure, one competitor's page, and the screenshot file route.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use gtm_areas::competitors::net::{BoxFut, DataCall, DataResponse, Fetched, Net};
use gtm_areas::competitors::{ads, people, watch};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

/// A tiny valid PNG (signature + padding), over 200 bytes so the screenshot check keeps it.
fn png(seed: u8) -> Vec<u8> {
    let mut b = vec![0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
    b.extend(std::iter::repeat_n(seed, 300));
    b
}

struct Fake {
    /// Bumped to make the next look find something new.
    round: AtomicUsize,
    calls: Mutex<Vec<String>>,
}
fn ok(body: Value) -> DataResponse {
    DataResponse {
        status: 200,
        body,
        cost_usd: 0.002,
        call_id: Some("call-1".into()),
        treg_error: false,
        pending: false,
        served_by: None,
        metered: false,
    }
}
fn page(url: &str, ct: &str, body: Vec<u8>) -> Option<Fetched> {
    Some(Fetched {
        status: 200,
        body,
        content_type: ct.into(),
        url: url.into(),
    })
}
const HOME: &str = r#"<html><head><meta property="og:site_name" content="Rival"></head><body>
<a href="https://www.linkedin.com/company/rival-inc/">in</a> <a href="https://www.facebook.com/rivalco/">fb</a>
<a href="https://www.linkedin.com/in/jane-doe-1a2b3c">Jane Doe</a></body></html>"#;

impl Net for Fake {
    fn fetch<'a>(&'a self, url: &'a str, _accept: &'a str, _t: u64) -> BoxFut<'a, Option<Fetched>> {
        Box::pin(async move {
            self.calls.lock().expect("lock").push(format!("GET {url}"));
            let r = self.round.load(Ordering::SeqCst);
            match url {
                "https://rival.com/" => page(url, "text/html", HOME.as_bytes().to_vec()),
                "https://rival.com/sitemap.xml" => {
                    let extra = if r > 0 {
                        "<url><loc>https://rival.com/blog/how-to-close-faster</loc></url>"
                    } else {
                        ""
                    };
                    page(url, "application/xml", format!("<urlset><url><loc>https://rival.com/</loc></url><url><loc>https://rival.com/pricing</loc></url>{extra}</urlset>").into_bytes())
                }
                u if u.starts_with("https://img.test/") => page(url, "image/png", png(r as u8)),
                _ => None,
            }
        })
    }
    fn data_connected(&self, _company: &str) -> bool {
        true
    }
    fn data(&self, c: DataCall) -> BoxFut<'_, Result<DataResponse, String>> {
        Box::pin(async move {
            self.calls
                .lock()
                .expect("lock")
                .push(format!("{} {}", c.endpoint, c.key));
            let r = self.round.load(Ordering::SeqCst);
            Ok(match c.endpoint.as_str() {
                "scrapecreators.x.v1-linkedin-ads-search" => {
                    let mut list = vec![
                        json!({ "id": "L1", "advertiser": "Rival", "headline": "Close in a day", "description": "Stop the spreadsheet close", "image": "https://img.test/l1.png", "url": "https://li/ad/L1", "adType": "Single Image", "advertiserId": "999", "clickUrl": "https://rival.com/demo?utm_source=li" }),
                    ];
                    if r > 0 {
                        list.push(json!({ "id": "L2", "advertiser": "Rival", "headline": "New: AI close", "url": "https://li/ad/L2", "clickUrl": "https://rival.com/ai" }));
                    }
                    ok(json!({ "ads": list }))
                }
                "scrapecreators.x.v1-google-company-ads" => ok(
                    json!({ "ads": [{ "creativeId": "G1", "advertiserName": "Rival Inc", "advertiserId": "AR77", "adUrl": "https://g/ad/G1", "format": "TEXT" }] }),
                ),
                "scrapecreators.x.v1-facebook-adlibrary-company-ads" => {
                    ok(json!({ "results": [] }))
                }
                "treg.people.search" => ok(
                    json!({ "people": [{ "name": "Sam Lee", "title": "CEO", "linkedin_url": "https://www.linkedin.com/in/sam-lee" }] }),
                ),
                "treg.linkedin.user.posts" => {
                    let mut posts =
                        vec![json!({ "shareUrl": "https://li/p/1", "content": "Old   post" })];
                    if r > 1 {
                        posts.push(
                            json!({ "shareUrl": "https://li/p/2", "content": "Big launch today" }),
                        );
                    }
                    if r > 2 {
                        posts.extend((3..=7).map(|n| json!({ "shareUrl": format!("https://li/p/{n}"), "content": format!("Post {n}") })));
                    }
                    ok(json!({ "posts": posts }))
                }
                "treg.web.extract" => {
                    let url = c.body["url"].as_str().unwrap_or("");
                    let md = if url.ends_with("/pricing") {
                        if r > 0 {
                            "# Pricing\n## Starter\n$59 /month\n- 3 users\n## Pro\n$99 /month\n- 10 users\n"
                        } else {
                            "# Pricing\n## Starter\n$49 /month\n- 3 users\n## Pro\n$99 /month\n- 10 users\n"
                        }
                    } else {
                        "# Close your books faster\nThe close software for finance teams that hate spreadsheets.\n[Book a demo](/demo) [Pricing](/pricing)\n"
                    };
                    ok(json!({ "output": { "pages": [{ "markdown": md }] } }))
                }
                "openrouter.ai-judge.decide" => ok(
                    json!({ "model": "typesafe/jev-1.13", "answers": { "angle0": { "choice": "pain" }, "offer0": { "choice": "demo" } } }),
                ),
                "spyfu.google.domain.paid_keywords" => {
                    assert!(c.get, "paid keywords is a GET");
                    ok(
                        json!({ "results": [{ "keyword": "Close Software", "searchVolume": 900, "exactCostPerClick": 12.5, "exactMonthlyCost": 400 }, { "keyword": "fernway alternative", "searchVolume": 50, "broadCostPerClick": 3 }] }),
                    )
                }
                "anyapi.web.screenshot" => ok(
                    json!({ "output": { "data": { "items": [{ "image": "https://img.test/shot.png" }] } } }),
                ),
                e => return Err(format!("unexpected {e}")),
            })
        })
    }
    fn write<'a>(
        &'a self,
        _u: &'a str,
        _c: &'a str,
        _p: &'a str,
        _s: Option<&'a str>,
        _t: u64,
    ) -> BoxFut<'a, Result<String, gtm_ai::Error>> {
        Box::pin(async { Err(gtm_ai::Error::new("no")) })
    }
    fn see<'a>(
        &'a self,
        _u: &'a str,
        _c: &'a str,
        _p: &'a str,
        _i: Vec<Vec<u8>>,
    ) -> BoxFut<'a, Result<(String, String), String>> {
        Box::pin(async {
            Ok((r#"Sure: {"words":"Close in a day","format":"single image","angle":"outcome","offer":"demo","audience":"Controllers","hook":"Close in a day"}"#.into(), "your-ai".into()))
        })
    }
}

#[tokio::test]
async fn competitor_routes() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let doc = json!({ "context": { "site": "fernway.com", "company": "Fernway", "country": "United States" }, "competitors": [{ "domain": "rival.com" }, { "domain": "paused.io", "on": false }] });
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'search', $2)")
        .bind(&co)
        .bind(&doc)
        .execute(&db)
        .await
        .expect("doc");
    let fake = Arc::new(Fake {
        round: AtomicUsize::new(0),
        calls: Mutex::new(vec![]),
    });
    let mut api = crate::api::Api::from_env(db.clone());
    api.comp.net = fake.clone();
    let app_url = api.app_url.clone();
    let comp = api.comp.clone();
    let app = crate::api::routes(api, true);
    let call = |m: &str, uri: &str, body: Value, origin: Option<&str>| {
        let app = app.clone();
        let mut req = Request::builder()
            .method(m)
            .uri(uri)
            .header("content-type", "application/json");
        if let Some(o) = origin {
            req = req.header("origin", o);
        }
        let req = req
            .body(Body::from(if body.is_null() {
                String::new()
            } else {
                body.to_string()
            }))
            .expect("req");
        async move {
            let res = app.oneshot(req).await.expect("res");
            let st = res.status();
            let b = axum::body::to_bytes(res.into_body(), 1 << 22)
                .await
                .expect("body");
            (
                st,
                serde_json::from_slice::<Value>(&b).unwrap_or(Value::Null),
            )
        }
    };
    let bad = |m: &str| json!({ "error": m });
    let ledger = |action: &'static str| {
        let db = db.clone();
        async move {
            sqlx::query_as::<_, (String, f64)>(
                "select status, usd_cost::float8 from ledger where action_key = $1 order by at",
            )
            .bind(action)
            .fetch_all(&db)
            .await
            .expect("ledger")
        }
    };

    // ---- adding a competitor ----
    assert_eq!(
        call(
            "POST",
            "/api/competitors/track",
            json!({ "identify": "not a site" }),
            None
        )
        .await,
        (
            StatusCode::BAD_REQUEST,
            bad("That doesn't look like a website")
        )
    );
    let (st, v) = call(
        "POST",
        "/api/competitors/track",
        json!({ "identify": "https://www.Rival.com/about" }),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (v["domain"].clone(), v["paused"].clone(), v["name"].clone()),
        (json!("rival.com"), json!(false), json!("Rival"))
    );
    assert_eq!(
        v["track"],
        json!({ "search": true, "changes": true, "linkedin": true, "li_ads": false, "g_ads": false, "meta_ads": false, "tt_ads": false, "people": false })
    );
    assert_eq!(v["found"], json!({ "home": true, "people": true }));
    assert_eq!(
        v["show"]["linkedin"]["url"],
        "https://www.linkedin.com/company/rival-inc"
    );
    assert_eq!(v["show"]["li_ads"]["n"], 1);
    assert_eq!(v["show"]["li_ads"]["name"], "Rival");
    assert_eq!(
        v["show"]["g_ads"]["link"],
        "https://adstransparency.google.com/advertiser/AR77"
    );
    assert_eq!(v["show"]["meta_ads"]["n"], 0);
    assert_eq!(
        v["show"]["meta_ads"]["page"],
        "https://www.facebook.com/rivalco"
    );
    let names: Vec<&str> = v["people"]
        .as_array()
        .expect("people")
        .iter()
        .map(|p| p["name"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(names, ["Jane Doe", "Sam Lee"]);
    assert_eq!(
        v["ads"].as_array().map(Vec::len),
        Some(2),
        "one example per platform with ads"
    );
    assert!(
        ledger("competitors.ads_linkedin").await.is_empty(),
        "the first look is free"
    );
    let keys = fake.calls.lock().expect("lock").clone();
    assert!(
        keys.iter().any(
            |k| k.starts_with("scrapecreators.x.v1-linkedin-ads-search cads:")
                && k.contains(":look:linkedin:rival.com:{\"name\":\"Rival\"}")
        ),
        "{keys:?}"
    );
    assert!(
        keys.iter()
            .any(|k| k.contains(":look:meta:rival.com:{\"name\":\"rivalco\"}")),
        "{keys:?}"
    );

    // ---- one kind on or off ----
    assert_eq!(
        call(
            "POST",
            "/api/competitors/track",
            json!({ "domain": "rival.com", "kind": "nope" }),
            None
        )
        .await,
        (StatusCode::BAD_REQUEST, bad("Pick what to track"))
    );
    assert_eq!(
        call(
            "POST",
            "/api/competitors/track",
            json!({ "kind": "li_ads" }),
            None
        )
        .await,
        (StatusCode::BAD_REQUEST, bad("Pick a competitor"))
    );
    assert_eq!(
        call(
            "POST",
            "/api/competitors/track",
            json!({ "domain": "rival.com", "kind": "li_ads", "on": true }),
            None
        )
        .await,
        (StatusCode::OK, json!({ "ok": true }))
    );

    // ---- a pasted link ----
    assert_eq!(
        call(
            "POST",
            "/api/competitors/track",
            json!({ "domain": "rival.com", "source": "x" }),
            None
        )
        .await,
        (StatusCode::BAD_REQUEST, bad("Pick a platform"))
    );
    assert_eq!(
        call(
            "POST",
            "/api/competitors/track",
            json!({ "domain": "rival.com", "source": "google", "link": "https://google.com" }),
            None
        )
        .await,
        (
            StatusCode::BAD_REQUEST,
            bad(
                "Paste a link from adstransparency.google.com: their advertiser page, or a search by their website"
            )
        )
    );
    let (st, v) = call("POST", "/api/competitors/track", json!({ "domain": "rival.com", "source": "linkedin", "link": "linkedin.com/company/4242", "lookAgain": false }), None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (
            v["ok"].clone(),
            v["show"]["li_ads"]["set"].clone(),
            v["show"]["li_ads"]["id"].clone()
        ),
        (json!(true), json!(true), json!("4242"))
    );
    assert_eq!(
        call(
            "POST",
            "/api/competitors/track",
            json!({ "domain": "rival.com", "source": "linkedin", "link": "" }),
            None
        )
        .await,
        (StatusCode::OK, json!({ "ok": true }))
    );

    // ---- people ----
    assert_eq!(
        call(
            "POST",
            "/api/competitors/track",
            json!({ "domain": "rival.com", "addPerson": "jane" }),
            None
        )
        .await,
        (
            StatusCode::BAD_REQUEST,
            bad("Paste their LinkedIn profile, like linkedin.com/in/jane-doe")
        )
    );
    let (_, v) = call("POST", "/api/competitors/track", json!({ "domain": "rival.com", "person": "https://www.linkedin.com/in/sam-lee", "on": true }), None).await;
    assert_eq!(
        (v["track"]["people"].clone(), v["people"][1]["on"].clone()),
        (json!(true), json!(true))
    );
    let (_, v) = call(
        "POST",
        "/api/competitors/track",
        json!({ "domain": "rival.com", "addPerson": "https://linkedin.com/in/max-power-42/" }),
        None,
    )
    .await;
    assert_eq!(
        v["people"][2],
        json!({ "url": "https://www.linkedin.com/in/max-power-42", "name": "Max Power", "title": null, "on": true, "source": "you" })
    );

    // ---- website alerts: switching on, the first look queued ----
    let (st, v) = call(
        "POST",
        "/api/competitors/watch",
        json!({ "domain": "rival.com", "alerts": true }),
        None,
    )
    .await;
    assert_eq!(
        (st, v),
        (StatusCode::OK, json!({ "ok": true, "scheduleOn": false }))
    );
    let (st, v) = call(
        "POST",
        "/api/competitors/watch",
        json!({ "domain": "rival.com", "alerts": true, "start": true, "tz": "Europe/London" }),
        None,
    )
    .await;
    assert_eq!(
        (st, v),
        (StatusCode::OK, json!({ "ok": true, "scheduleOn": true }))
    );
    let job: Value =
        sqlx::query_scalar("select payload from pipeline.job_queue where task = 'schedule_run'")
            .fetch_one(&db)
            .await
            .expect("job");
    assert_eq!(
        job,
        json!({ "companyId": co, "key": "competitors.watch_daily", "userId": "owner@localhost" })
    );
    let tz: String = sqlx::query_scalar("select tz from workspaces where id::text = $1")
        .bind(&co)
        .fetch_one(&db)
        .await
        .expect("tz");
    assert_eq!(tz, "Europe/London");
    assert_eq!(
        call(
            "POST",
            "/api/competitors/watch",
            json!({ "every": "2weeks" }),
            None
        )
        .await,
        (StatusCode::OK, json!({ "ok": true }))
    );
    assert_eq!(
        call(
            "POST",
            "/api/competitors/watch",
            json!({ "domain": "", "alerts": true }),
            None
        )
        .await,
        (StatusCode::BAD_REQUEST, bad("Pick a competitor"))
    );

    // ---- the website check ----
    let r = watch::check_one(&comp, &co, "rival.com", Some("owner@localhost"), false)
        .await
        .expect("check");
    assert_eq!(
        (r["status"].clone(), r["note"].clone()),
        (json!("done"), json!("First look saved"))
    );
    let r = watch::check_one(&comp, &co, "rival.com", None, false)
        .await
        .expect("check");
    assert_eq!(r["note"], "Checked today already");
    fake.round.store(1, Ordering::SeqCst);
    let r = watch::run_watch(&comp, &co, None, true, None)
        .await
        .expect("run");
    assert_eq!(r["status"], "done", "{r}");
    assert_eq!(r["note"], "1 competitor checked · 2 changes", "{r}");
    let kinds: Vec<String> = r["results"][0]["found"]
        .as_array()
        .expect("found")
        .iter()
        .map(|f| f["kind"].as_str().unwrap_or("").to_owned())
        .collect();
    assert_eq!(kinds, ["pricing", "page"]);
    let w = ledger("competitors.watch_daily").await;
    assert_eq!(w.len(), 2);
    assert!(w.iter().all(|x| x.0 == "settled"), "{w:?}");
    let (st, v) = call("GET", "/api/competitors/watch", Value::Null, None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(v["watch"][0]["domain"], "rival.com");
    assert_eq!(v["watch"][0]["status"], "done");
    let page_change = v["changes"]
        .as_array()
        .expect("changes")
        .iter()
        .find(|c| c["kind"] == "page")
        .cloned()
        .expect("page");
    assert_eq!(
        (page_change["seen"].clone(), page_change["idea"].is_string()),
        (json!(false), true),
        "{page_change}"
    );
    assert_eq!(v["schedule"]["on"], true);
    assert_eq!(v["schedule"]["every"], "2weeks");
    assert_eq!(
        v["perMonth"].as_f64(),
        v["perCheck"].as_f64().map(|x| x * 30.0)
    );
    assert_eq!(
        call(
            "POST",
            "/api/competitors/watch",
            json!({ "seen": true }),
            None
        )
        .await,
        (StatusCode::OK, json!({ "ok": true }))
    );

    // ---- presets and the tracking screen ----
    assert_eq!(
        call(
            "POST",
            "/api/competitors/track",
            json!({ "preset": "huge" }),
            None
        )
        .await,
        (StatusCode::BAD_REQUEST, bad("Pick Light, Standard or Full"))
    );
    assert_eq!(
        call(
            "POST",
            "/api/competitors/track",
            json!({ "preset": "standard" }),
            None
        )
        .await,
        (StatusCode::OK, json!({ "ok": true }))
    );
    let (st, v) = call("GET", "/api/competitors/track", Value::Null, None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let doms: Vec<&str> = v["competitors"]
        .as_array()
        .expect("c")
        .iter()
        .map(|c| c["domain"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(doms, ["rival.com"], "paused competitors are left off");
    let t = &v["competitors"][0]["track"];
    assert_eq!(
        (
            t["li_ads"].clone(),
            t["g_ads"].clone(),
            t["meta_ads"].clone(),
            t["people"].clone()
        ),
        (json!(true), json!(true), json!(false), json!(true)),
        "ads only where some were found"
    );
    let s = &v["schedules"];
    assert_eq!(
        (
            s["competitors.ads_linkedin"]["on"].clone(),
            s["competitors.ads_linkedin"]["cadence"]["every"].clone()
        ),
        (json!(true), json!("week"))
    );
    assert_eq!(
        (
            s["competitors.watch_daily"]["cadence"]["every"].clone(),
            s["competitors.watch_daily"]["cadence"]["tz"].clone()
        ),
        (json!("week"), json!("Europe/London"))
    );
    assert_eq!(s["search.triggered"]["on"], false);
    assert_eq!(
        s["search.triggered"]["describe"],
        "Automatic · once a week per competitor · up to 5 a month"
    );
    assert!(s["competitors.ads_linkedin"]["nextAt"].is_string());
    let pc = v["perCheck"].as_object().expect("perCheck");
    assert_eq!(
        pc.keys().map(String::as_str).collect::<Vec<_>>(),
        [
            "people", "search", "linkedin", "changes", "li_ads", "g_ads", "meta_ads", "tt_ads"
        ]
    );
    assert_eq!(
        (v["tz"].clone(), v["site"].clone()),
        (json!("Europe/London"), json!("fernway.com"))
    );

    // ---- the weekly ad check ----
    fake.round.store(1, Ordering::SeqCst);
    let r = ads::run_ads(&comp, &co, "linkedin", None, false)
        .await
        .expect("ads");
    assert_eq!(
        r,
        json!({ "status": "done", "note": "1 competitor · 1 new ad" })
    );
    let r = ads::run_ads(&comp, &co, "meta", None, false)
        .await
        .expect("ads");
    assert_eq!(
        r,
        json!({ "status": "nothing", "note": "No competitors with Meta ads on" })
    );
    let change: (String, Option<String>) =
        sqlx::query_as("select text, after from competitor_changes where kind = 'ads'")
            .fetch_one(&db)
            .await
            .expect("change");
    assert_eq!(
        change,
        ("1 new LinkedIn ad".into(), Some("New: AI close".into()))
    );
    assert_eq!(
        ledger("competitors.ads_linkedin").await,
        vec![("settled".to_owned(), 0.002)]
    );

    // ---- the people check: the first read is a baseline ----
    let r = people::run_people(&comp, &co, None).await.expect("people");
    assert_eq!(
        r,
        json!({ "status": "done", "note": "2 people · no new posts" })
    );
    fake.round.store(2, Ordering::SeqCst);
    let r = people::run_people(&comp, &co, None).await.expect("people");
    assert_eq!(
        r,
        json!({ "status": "done", "note": "2 people · 2 new posts" })
    );
    let posts: Vec<String> =
        sqlx::query_scalar("select text from competitor_changes where kind = 'post' order by text")
            .fetch_all(&db)
            .await
            .expect("posts");
    assert_eq!(
        posts,
        [
            "Max Power posted on LinkedIn",
            "Sam Lee (CEO) posted on LinkedIn"
        ]
    );
    // Five new posts each: every one is recorded, and a longer saved list survives a new look.
    fake.round.store(3, Ordering::SeqCst);
    let r = people::run_people(&comp, &co, None).await.expect("people");
    assert_eq!(
        r,
        json!({ "status": "done", "note": "2 people · 10 new posts" })
    );
    let n: i64 = sqlx::query_scalar("select count(*) from competitor_changes where kind = 'post'")
        .fetch_one(&db)
        .await
        .expect("count");
    assert_eq!(n, 12);
    sqlx::query("delete from competitor_changes where kind = 'post' and url <> 'https://li/p/2'")
        .execute(&db)
        .await
        .expect("tidy");
    fake.round.store(2, Ordering::SeqCst);
    let had: Value =
        sqlx::query_scalar("select people from competitor_watch where domain = 'rival.com'")
            .fetch_one(&db)
            .await
            .expect("people");
    let mut many = had.as_array().cloned().unwrap_or_default();
    many.extend((0..14).map(|k| json!({ "name": format!("Person {k}"), "url": format!("https://www.linkedin.com/in/person-{k}"), "on": true })));
    let set = "update competitor_watch set people = $1 where domain = 'rival.com'";
    sqlx::query(set)
        .bind(json!(many))
        .execute(&db)
        .await
        .expect("many");
    let kept = people::find_people(&comp, &co, "rival.com")
        .await
        .expect("find");
    assert_eq!(kept.len(), many.len(), "nobody saved is dropped");
    sqlx::query(set)
        .bind(&had)
        .execute(&db)
        .await
        .expect("back");

    // ---- research ----
    assert_eq!(
        call(
            "POST",
            "/api/competitors/research",
            json!({ "action": "read_ads" }),
            None
        )
        .await,
        (StatusCode::FORBIDDEN, bad("Not allowed from here"))
    );
    assert_eq!(
        call(
            "POST",
            "/api/competitors/research",
            json!({ "action": "read_ads" }),
            Some("https://evil.test")
        )
        .await,
        (StatusCode::FORBIDDEN, bad("Not allowed from here"))
    );
    let o = Some(app_url.as_str());
    assert_eq!(
        call(
            "POST",
            "/api/competitors/research",
            json!({ "action": "zap" }),
            o
        )
        .await,
        (StatusCode::BAD_REQUEST, bad("Unknown request"))
    );
    // The weekly ad check already read the new ads (the picture by the AI's eyes, the text ad by the judge; an ad with
    // no words isn't read), so there is nothing left to read.
    let tags: Vec<(String, String)> =
        sqlx::query_as("select ad_key, model from wh.fct_market_ad_tag order by ad_key")
            .fetch_all(&db)
            .await
            .expect("tags");
    assert_eq!(
        tags,
        [
            ("linkedin:L1".to_owned(), "your-ai".to_owned()),
            ("linkedin:L2".to_owned(), "typesafe/jev-1.13".to_owned())
        ]
    );
    let (st, v) = call(
        "POST",
        "/api/competitors/research",
        json!({ "action": "read_ads" }),
        o,
    )
    .await;
    assert_eq!((st, v), (StatusCode::OK, json!({ "read": 0, "usd": 0 })));
    let (st, v) = call(
        "GET",
        "/api/competitors/research?view=glance",
        Value::Null,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (
            v["rows"][0]["domain"].clone(),
            v["rows"][0]["running"].clone(),
            v["read"].clone(),
            v["total"].clone()
        ),
        (json!("rival.com"), json!(3), json!(2), json!(3))
    );
    assert_eq!(v["weeks"].as_array().map(Vec::len), Some(12));
    let (_, v) = call(
        "GET",
        "/api/competitors/research?view=ads&platform=linkedin&sort=newest",
        Value::Null,
        None,
    )
    .await;
    assert_eq!(v["ads"].as_array().map(Vec::len), Some(2));
    assert_eq!(v["ads"][0]["tags"]["offer"], "demo");
    let (_, v) = call(
        "GET",
        "/api/competitors/research?view=ads&angle=outcome",
        Value::Null,
        None,
    )
    .await;
    assert_eq!(v["ads"][0]["key"], "linkedin:L1");
    let (_, v) = call(
        "GET",
        "/api/competitors/research?view=messages",
        Value::Null,
        None,
    )
    .await;
    assert_eq!(
        (
            v["read"].clone(),
            v["angles"][0]["by"]["outcome"].clone(),
            v["angles"][0]["by"]["pain"].clone()
        ),
        (json!(2), json!(1), json!(1))
    );
    assert!(
        v["gaps"]
            .as_array()
            .expect("gaps")
            .contains(&json!("proof"))
    );
    let (st, v) = call(
        "POST",
        "/api/competitors/research",
        json!({ "action": "read_paid" }),
        o,
    )
    .await;
    assert_eq!(
        (st, v),
        (StatusCode::OK, json!({ "usd": 0.002, "domains": 1 }))
    );
    let (_, v) = call(
        "GET",
        "/api/competitors/research?view=search",
        Value::Null,
        None,
    )
    .await;
    assert_eq!(v["read"], json!(["rival.com"]));
    assert_eq!(
        v["rows"][0],
        json!({ "domain": "rival.com", "keyword": "Close Software", "cpc": 12.5, "cost": 400, "month": v["rows"][0]["month"], "volume": 900 })
    );
    assert_eq!(v["onBrand"][0]["keyword"], "fernway alternative");
    let (_, v) = call(
        "GET",
        "/api/competitors/research?view=pages",
        Value::Null,
        None,
    )
    .await;
    assert_eq!(
        (v["due"].clone(), v["withLanding"].clone()),
        (json!(2), json!(2)),
        "{v}"
    );
    assert_eq!(v["pages"][0]["url"], "https://rival.com/demo");
    let (st, v) = call(
        "POST",
        "/api/competitors/research",
        json!({ "action": "shoot_pages", "urls": ["https://rival.com/demo"] }),
        o,
    )
    .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::OK,
            json!({ "looked": 1, "changed": 0, "failed": 0 })
        )
    );
    let (_, v) = call(
        "GET",
        "/api/competitors/research?view=pages",
        Value::Null,
        None,
    )
    .await;
    let key = v["pages"][0]["shots"]["now"]["key"]
        .as_str()
        .expect("shot key")
        .to_owned();
    assert!(
        key.starts_with("market-landing/") && key.ends_with(".png"),
        "{key}"
    );
    assert_eq!(v["due"], 1);
    assert_eq!(
        ledger("competitors.landing_shot").await,
        vec![("settled".to_owned(), 0.002)]
    );

    // ---- the screenshot file ----
    assert_eq!(
        call(
            "GET",
            "/api/competitors/research/shot?k=market-ads/x.png",
            Value::Null,
            None
        )
        .await,
        (StatusCode::NOT_FOUND, bad("Not found"))
    );
    assert_eq!(
        call(
            "GET",
            "/api/competitors/research/shot?k=market-landing/../x.png",
            Value::Null,
            None
        )
        .await,
        (StatusCode::NOT_FOUND, bad("Not found"))
    );
    assert_eq!(
        call(
            "GET",
            "/api/competitors/research/shot?k=market-landing/missing.png",
            Value::Null,
            None
        )
        .await,
        (StatusCode::NOT_FOUND, bad("Not found"))
    );
    let res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/competitors/research/shot?k={key}"))
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers()["content-type"], "image/png");
    assert_eq!(
        res.headers()["cache-control"],
        "private, max-age=31536000, immutable"
    );
    let b = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .expect("bytes");
    assert_eq!(b.to_vec(), png(2));

    // ---- site structure ----
    let (st, v) = call("GET", "/api/competitors/structure", Value::Null, None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (v["running"].clone(), v["mine"].clone(), v["sites"].clone()),
        (json!(false), Value::Null, json!([]))
    );
    assert_eq!(
        call(
            "POST",
            "/api/competitors/structure",
            json!({ "domain": "rival.com", "takeaways": true }),
            None
        )
        .await,
        (StatusCode::OK, json!({ "queued": true }))
    );
    let job: (Value, Option<String>) = sqlx::query_as(
        "select payload, key from pipeline.job_queue where task = 'competitor_structure'",
    )
    .fetch_one(&db)
    .await
    .expect("job");
    assert_eq!(
        job,
        (
            json!({ "companyId": co, "userId": "owner@localhost", "domain": "rival.com", "takeaways": true }),
            Some(format!("structure:{co}:rival.com"))
        )
    );

    // ---- one competitor's page ----
    assert_eq!(
        call("GET", "/api/competitors/one?domain=", Value::Null, None).await,
        (StatusCode::BAD_REQUEST, bad("Pick a competitor"))
    );
    let (st, v) = call(
        "GET",
        "/api/competitors/one?domain=https://www.rival.com/x",
        Value::Null,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (
            v["domain"].clone(),
            v["mine"].clone(),
            v["onList"].clone(),
            v["paused"].clone()
        ),
        (json!("rival.com"), json!(false), json!(true), json!(false))
    );
    assert_eq!(
        (v["comp"]["domain"].clone(), v["comp"]["name"].clone()),
        (json!("rival.com"), json!("Rival"))
    );
    assert_eq!(
        (v["google"].clone(), v["linkedin"].clone()),
        (Value::Null, Value::Null)
    );
    // The Google text ad has no words or picture read yet, so it isn't shown.
    assert_eq!(v["ads"].as_array().map(Vec::len), Some(2));
    assert!(
        v["changes"].as_array().is_some_and(|c| c.len() >= 5),
        "{}",
        v["changes"]
    );
    let (_, v) = call(
        "GET",
        "/api/competitors/one?domain=fernway.com",
        Value::Null,
        None,
    )
    .await;
    assert_eq!(
        (v["mine"].clone(), v["comp"].clone()),
        (json!(true), Value::Null)
    );
    let (_, v) = call(
        "GET",
        "/api/competitors/one?domain=paused.io",
        Value::Null,
        None,
    )
    .await;
    assert_eq!(
        (
            v["paused"].clone(),
            v["comp"]["paused"].clone(),
            v["comp"]["track"]["search"].clone()
        ),
        (json!(true), json!(true), json!(true))
    );

    // ---- preset off ----
    assert_eq!(
        call(
            "POST",
            "/api/competitors/track",
            json!({ "preset": "off" }),
            None
        )
        .await,
        (StatusCode::OK, json!({ "ok": true }))
    );
    let on: i64 = sqlx::query_scalar("select count(*) from schedules where company_id = $1 and enabled and key like 'competitors.%' and key <> 'competitors.ads_tiktok'").bind(&co).fetch_one(&db).await.expect("on");
    assert_eq!(on, 0);
}
