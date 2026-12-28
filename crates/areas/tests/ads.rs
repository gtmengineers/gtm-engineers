//! The ad engine end to end on fakes (no paid call): research a site, the AI's findings (an invented quote dropped),
//! approval before pictures, pictures in each size with their cost logged, an edit of one area, a remix, approve,
//! placement, stand-ins without live data, and a picture cut off by a restart.
use gtm_areas::ads::engine::{
    Ads, Box01, BoxFut, CreativeFilter, MakeIn, MakeText, Ports, ResearchIn,
};
use gtm_areas::site::style::{Home, SiteStyle};
use image::{DynamicImage, ImageFormat, RgbImage};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::Cursor;
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Fake {
    live: bool,
    pictures: Mutex<Vec<Value>>,
}
fn png(w: u32, h: u32) -> Vec<u8> {
    let mut out = Cursor::new(vec![]);
    DynamicImage::ImageRgb8(RgbImage::from_pixel(w, h, image::Rgb([20, 90, 200])))
        .write_to(&mut out, ImageFormat::Png)
        .expect("png");
    out.into_inner()
}
impl Ports for Fake {
    fn live(&self, _company: &str) -> bool {
        self.live
    }
    fn data<'a>(
        &'a self,
        endpoint: &'a str,
        q: BTreeMap<String, String>,
        _c: &'a str,
        _k: &'a str,
    ) -> BoxFut<'a, Result<(Value, f64), String>> {
        Box::pin(async move {
            Ok(if endpoint.contains("reddit") {
                (
                    json!({ "posts": [{ "title": "Month-end close takes us two weeks", "selftext": "We still reconcile in spreadsheets", "subreddit": "Accounting", "score": 41, "num_comments": 12, "permalink": "/r/Accounting/1" }] }),
                    0.003,
                )
            } else if endpoint.contains("facebook") {
                if q["companyName"] == "Brokenco" {
                    return Err("A research source didn't answer (502)".into());
                }
                (
                    json!({ "results": [{ "page_name": q["companyName"], "snapshot": { "title": "Close faster", "body": { "text": "Close in 3 days" }, "cta_text": "Learn more" } }] }),
                    0.002,
                )
            } else {
                (
                    json!({ "ads": [{ "advertiser": q["company"], "headline": "Close in days", "description": "Automate reconciliation", "adType": "single_image" }] }),
                    0.001,
                )
            })
        })
    }
    fn write<'a>(
        &'a self,
        _u: &'a str,
        _c: &'a str,
        prompt: &'a str,
    ) -> BoxFut<'a, Result<Option<String>, String>> {
        assert!(prompt.contains("exactly 2 ideas") && prompt.contains("RESEARCH:"));
        Box::pin(async move {
            let found = json!({
                "pains": [
                    { "text": "Close is slow", "quote": "Month-end close takes us two weeks", "source_url": "https://www.reddit.com/r/Accounting/1", "source": "reddit" },
                    { "text": "Made up", "quote": "Nobody said this anywhere at all", "source_url": "https://x.com", "source": "reddit" },
                ],
                "outcomes": [{ "text": "Close in days" }],
                "style_guide": { "colors": ["#1a5fd0", "blue", "#ff8800"], "fonts": { "head": "Sora", "body": "Inter" }, "imagery": "Clean desks", "voice": "Plain", "do": ["one idea"], "dont": ["handshakes"] },
                "ideas": [
                    { "headline": "Close the books in 3 days", "sub": "Not two weeks", "cta": "See how", "picture_idea": "A calendar with 3 days circled", "hook": "number" },
                    { "headline": "Spreadsheets end here", "picture_idea": "A spreadsheet folding away", "hook": "bold claim" },
                    { "headline": "", "picture_idea": "skipped: no headline" },
                ],
            });
            Ok(Some(format!(
                "Here are the findings:\n{found}\nThat is all."
            )))
        })
    }
    fn home<'a>(&'a self, origin: &'a str, _d: &'a str) -> BoxFut<'a, Option<Home>> {
        Box::pin(async move {
            Some(Home {
                html: r#"<html><head><title>Rival Ledger | Close software</title><meta property="og:site_name" content="Rival Ledger"><meta name="description" content="Close &amp; reconcile &#8217;fast&#8217;"></head><body><h1>Close in <b>3 days</b></h1><h2>Reconcile automatically</h2></body></html>"#.into(),
                css: vec![".a{color:#1a5fd0}.b{color:#1a5fd0}.c{color:#1A5FD0}.d{color:#eeeeee}.e{color:#eee}.f{color:#eee}".into()],
                url: format!("{origin}/"),
            })
        })
    }
    fn style<'a>(&'a self, _o: &'a str, _d: &'a str) -> BoxFut<'a, Option<SiteStyle>> {
        Box::pin(async { None })
    }
    fn picture<'a>(
        &'a self,
        _c: &'a str,
        body: Value,
        _k: &'a str,
    ) -> BoxFut<'a, Result<Vec<u8>, String>> {
        Box::pin(async move {
            let (w, h) = match body["size"].as_str() {
                Some("1536x1024") => (1536, 1024),
                Some("1024x1536") => (1024, 1536),
                _ => (1024, 1024),
            };
            self.pictures.lock().expect("lock").push(body);
            Ok(png(w, h))
        })
    }
}

/// Every picture is made and its cost is final (the cost is recorded just after the picture is).
async fn settle_all(db: &sqlx::PgPool) {
    for _ in 0..100 {
        let n: i64 = sqlx::query_scalar("select (select count(*) from creatives where status = 'making' and created_at > now() - interval '5 minutes') + (select count(*) from ledger where action_key = 'creatives.ad_image' and status = 'reserved')").fetch_one(db).await.expect("count");
        if n == 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("pictures never finished");
}

#[tokio::test]
async fn ad_engine_end_to_end() {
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
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'search', $2)")
        .bind(&co)
        .bind(json!({ "context": { "site": "https://www.fernway.com/", "company": "Fernway" }, "competitors": [{ "name": "Brokenco" }, { "domain": "rival.io" }, { "name": "Off", "on": false }] }))
        .execute(&db)
        .await
        .expect("search doc");
    let dir = std::env::temp_dir().join(format!("gtm-ads-{}", std::process::id()));
    let files = gtm_files::Store {
        r2: None,
        local: dir.clone(),
        production: false,
    };
    let fake = Arc::new(Fake {
        live: true,
        pictures: Mutex::new(vec![]),
    });
    let ads = Ads {
        db: db.clone(),
        files: files.clone(),
        ports: fake.clone(),
        credits: Default::default(),
        checks: true,
    };

    // 1. Research: a bad address never runs; another company's site gets its brand from that site.
    assert_eq!(
        ads.research(
            &co,
            "u1",
            "Ann",
            &ResearchIn {
                url: "http://10.0.0.1".into(),
                ..Default::default()
            }
        )
        .await
        .expect_err("ip")
        .message,
        "Use your website's name, not an IP address"
    );
    let r = ads
        .research(
            &co,
            "u1",
            "Ann",
            &ResearchIn {
                url: "rival-ledger.com".into(),
                ..Default::default()
            },
        )
        .await
        .expect("research");
    let ev = &r["evidence"];
    assert_eq!(ev["brand"]["name"], "Rival Ledger");
    assert_eq!(ev["brand"]["own"], false);
    assert_eq!(
        ev["brand"]["colors"],
        json!(["#1a5fd0"]),
        "the CSS's most used non-grey color"
    );
    assert_eq!(ev["site"]["description"], "Close & reconcile ’fast’");
    assert_eq!(
        ev["site"]["headings"],
        json!(["Close in 3 days", "Reconcile automatically"])
    );
    assert_eq!(ev["topics"], json!(["Rival Ledger", "Close in 3 days"]));
    assert_eq!(
        ev["reddit"][0]["url"],
        "https://www.reddit.com/r/Accounting/1"
    );
    // Rivals: the company's list (switched-off ones left out); a source that fails is just empty.
    assert_eq!(ev["ads"]["competitors"][0]["name"], "Brokenco");
    assert_eq!(
        ev["ads"]["competitors"][0]["ads"]
            .as_array()
            .expect("ads")
            .len(),
        1,
        "LinkedIn answered, Meta failed"
    );
    assert_eq!(ev["ads"]["competitors"][1]["name"], "rival.io");
    assert_eq!(ev["ads"]["brand"][0]["cta"], "Learn more");
    let cost = r["cost_usd"].as_f64().expect("cost");
    assert!(
        (cost - (2. * 0.003 + 2. * 0.002 + 3. * 0.001)).abs() < 1e-9,
        "every answered call counted: {cost}"
    );
    let (status, usd): (String, f64) = sqlx::query_as(
        "select status, usd_cost::float8 from ledger where action_key = 'creatives.ad_research'",
    )
    .fetch_one(&db)
    .await
    .expect("ledger");
    assert_eq!((status.as_str(), (usd * 1000.).round()), ("settled", 13.));
    let rid = r["id"].as_str().expect("id").to_owned();
    let list = ads.research_list(&co).await.expect("list");
    assert_eq!(
        (list.len(), &list[0]["own"], &list[0]["ideas"]),
        (1, &json!(false), &json!(0))
    );

    // 2. Findings from the customer's AI: the invented quote is dropped, a bad color too, an idea without a headline skipped.
    let saved = ads.distill(&co, "u1", &rid, 2).await.expect("distill");
    assert_eq!(
        saved["saved"],
        json!({ "pains": 2, "outcomes": 1, "objections": 0, "dropped_quotes": 1 })
    );
    assert_eq!(saved["style_guide_version"], 1);
    let idea_ids: Vec<String> = serde_json::from_value(saved["idea_ids"].clone()).expect("ids");
    assert_eq!(idea_ids.len(), 2);
    let got = ads.get_research(&co, &rid).await.expect("get");
    assert_eq!(
        got["findings"]
            .as_array()
            .expect("f")
            .iter()
            .filter(|f| f["quote"].is_null())
            .count(),
        2,
        "the made-up quote and the outcome have none"
    );
    assert_eq!(
        ads.style_guide(&co).await.expect("guide")["colors"],
        json!(["#1a5fd0", "#ff8800"])
    );
    assert_eq!(
        ads.get_research(&co, "00000000-0000-0000-0000-000000000000")
            .await
            .expect_err("none")
            .status,
        404
    );

    // 3. Pictures only from approved ideas.
    let m = MakeIn {
        concept_ids: idea_ids.clone(),
        sizes: vec![
            "li-1x1".into(),
            "meta-4x5".into(),
            "bogus".into(),
            "li-1x1".into(),
        ],
        ..Default::default()
    };
    assert!(
        ads.make(&co, "u1", "Ann", &m)
            .await
            .expect_err("unapproved")
            .message
            .starts_with("Approve the idea first: “Close the books in 3 days”")
    );
    assert_eq!(
        ads.decide_ideas(&co, &idea_ids, true)
            .await
            .expect("approve")["changed"],
        2
    );
    assert_eq!(
        ads.ideas(&co, Some("approved")).await.expect("ideas").len(),
        2
    );
    // 4. Two ideas × two sizes, made live (fake model), each cost logged.
    let made = ads.make(&co, "u1", "Ann", &m).await.expect("make");
    assert_eq!(made["creatives"].as_array().expect("c").len(), 4);
    settle_all(&db).await;
    let all = ads
        .creatives(&co, &CreativeFilter::default())
        .await
        .expect("list");
    assert!(all.iter().all(|c| c["status"] == "made"), "{all:?}");
    let sizes: Vec<(String, i64, i64)> =
        sqlx::query_as("select size, width::int8, height::int8 from creatives order by size")
            .fetch_all(&db)
            .await
            .expect("sizes");
    assert!(
        sizes.contains(&("meta-4x5".into(), 1080, 1350))
            && sizes.contains(&("li-1x1".into(), 1024, 1024)),
        "{sizes:?}"
    );
    let req = fake.pictures.lock().expect("lock")[0].clone();
    assert!(req.get("endpoint").is_none() && req["model"] == "gpt-image-2.5-sunburst-official");
    let prompt = req["prompt"].as_str().expect("prompt");
    assert!(
        prompt.contains("Use only the brand's colors: #1a5fd0, #ff8800")
            && prompt.contains("Type: Sora for the headline, Inter for the rest.")
            && prompt.contains("Brand feel: Plain Imagery: Clean desks."),
        "{prompt}"
    );
    assert!(prompt.contains("Avoid: handshakes"));
    let usd: Vec<f64> = sqlx::query_scalar("select usd_cost::float8 from ledger where action_key = 'creatives.ad_image' and status = 'settled' order by usd_cost").fetch_all(&db).await.expect("costs");
    assert_eq!(usd, vec![0.008, 0.008, 0.01, 0.01]);
    assert_eq!(ads.ideas(&co, Some("made")).await.expect("made").len(), 2);
    let first = all.iter().find(|c| c["size"] == "li-1x1").expect("square")["id"]
        .as_str()
        .expect("id")
        .to_owned();
    let one = ads.creative(&co, &first).await.expect("one");
    assert_eq!(one["checks"]["spelling"]["ok"], Value::Null);
    assert!(
        files
            .read(one["asset_key"].as_str().expect("key"))
            .await
            .is_some(),
        "the picture is stored"
    );

    // 5. Edit one area; remix into another size.
    let e = ads
        .edit(
            &co,
            "u1",
            "Ann",
            &first,
            "remove the question mark",
            Some(Box01 {
                x: 0.1,
                y: 0.1,
                w: 0.2,
                h: 0.1,
            }),
        )
        .await
        .expect("edit");
    let r2 = ads
        .remix(&co, "u1", "Ann", &first, "a wide version", Some("li-1.91"))
        .await
        .expect("remix");
    settle_all(&db).await;
    let edited = ads
        .creative(&co, e["id"].as_str().expect("id"))
        .await
        .expect("edited");
    assert_eq!(
        (
            edited["status"].as_str(),
            edited["parent_id"].as_str(),
            edited["change"].as_str()
        ),
        (
            Some("made"),
            Some(first.as_str()),
            Some("Edit: remove the question mark")
        )
    );
    assert_eq!(
        edited["request"]["box"],
        json!({ "x": 0.1, "y": 0.1, "w": 0.2, "h": 0.1 })
    );
    let sent = fake
        .pictures
        .lock()
        .expect("lock")
        .iter()
        .find(|b| b.get("mask_url").is_some())
        .cloned()
        .expect("edit request");
    assert!(sent.get("box").is_none() && sent.get("endpoint").is_none());
    // On local storage the mask travels itself; the gateway's route turns it into a link.
    use base64::Engine as _;
    let mask = base64::engine::general_purpose::STANDARD
        .decode(
            sent["mask_url"]
                .as_str()
                .and_then(|u| u.strip_prefix("data:image/png;base64,"))
                .expect("mask sent"),
        )
        .expect("mask");
    let mask = image::load_from_memory(&mask).expect("mask png").to_rgba8();
    assert_eq!(
        (mask.get_pixel(0, 0)[3], mask.get_pixel(160, 160)[3]),
        (255, 0),
        "only the box is open"
    );
    let remixed = ads
        .creative(&co, r2["id"].as_str().expect("id"))
        .await
        .expect("remixed");
    assert_eq!(
        (remixed["width"].as_i64(), remixed["height"].as_i64()),
        (Some(1536), Some(804))
    );
    assert!(
        remixed["request"]["prompt"]
            .as_str()
            .expect("p")
            .contains("This time, change one thing: a wide version")
    );
    assert_eq!(
        ads.creatives(
            &co,
            &CreativeFilter {
                parent_id: Some(first.clone()),
                ..Default::default()
            }
        )
        .await
        .expect("children")
        .len(),
        2
    );

    // 6. Approve, place, memory.
    assert_eq!(
        ads.set_creative_status(&co, &first, "approved")
            .await
            .expect("approve")["ok"],
        true
    );
    ads.place(&first, "meta", Some("act_1"), "238", Some("cr_1"))
        .await
        .expect("place");
    assert_eq!(
        ads.creative(&co, &first).await.expect("one")["placements"][0]["ad_id"],
        "238"
    );
    let making: String = sqlx::query_scalar("insert into creatives (company_id, size, request, status, created_at) values ($1::uuid, 'li-1x1', '{}', 'making', now() - interval '11 minutes') returning id::text").bind(&co).fetch_one(&db).await.expect("old");
    assert_eq!(
        ads.set_creative_status(&co, &making, "approved")
            .await
            .expect_err("unfinished")
            .message,
        "That picture isn't finished"
    );
    let old = ads.creative(&co, &making).await.expect("old");
    assert_eq!(
        (old["status"].as_str(), old["error"].as_str()),
        (Some("failed"), Some("Stopped by a restart · make it again"))
    );

    // 7. Without live data: stand-in pictures, nothing charged.
    let sample = Ads {
        ports: Arc::new(Fake {
            live: false,
            pictures: Mutex::new(vec![]),
        }),
        ..ads.clone()
    };
    let before: i64 = sqlx::query_scalar("select count(*) from ledger")
        .fetch_one(&db)
        .await
        .expect("n");
    let t = MakeIn {
        text: Some(MakeText {
            headline: "Close faster".into(),
            sub: None,
            cta: Some("Try it".into()),
            brief: "A calendar".into(),
        }),
        sizes: vec!["meta-9x16".into()],
        versions: Some(2),
        ..Default::default()
    };
    let s = sample.make(&co, "u1", "Ann", &t).await.expect("sample");
    assert_eq!(s["note"], "Sample pictures (live data isn't connected).");
    let e2 = sample
        .edit(&co, "u1", "Ann", &first, "brighter", None)
        .await
        .expect("outline");
    settle_all(&db).await;
    assert_eq!(
        sample
            .creative(&co, e2["id"].as_str().expect("id"))
            .await
            .expect("e2")["status"],
        "made"
    );
    let stand: Vec<(i32, i32)> =
        sqlx::query_as("select width, height from creatives where size = 'meta-9x16'")
            .fetch_all(&db)
            .await
            .expect("stand-ins");
    assert_eq!(stand, vec![(1080, 1920), (1080, 1920)]);
    let after: i64 = sqlx::query_scalar("select count(*) from ledger")
        .fetch_one(&db)
        .await
        .expect("n");
    assert_eq!(before, after, "stand-ins log no cost");
    // 48 pictures at once: all of them are made, 24 at a time.
    let big = MakeIn {
        concept_ids: idea_ids.clone(),
        sizes: [
            "meta-1x1",
            "meta-4x5",
            "meta-9x16",
            "li-1x1",
            "li-4x5",
            "li-1.91",
        ]
        .map(String::from)
        .to_vec(),
        versions: Some(4),
        ..Default::default()
    };
    let made = ads.make(&co, "u1", "Ann", &big).await.expect("48");
    assert_eq!(made["creatives"].as_array().map(Vec::len), Some(48));
    settle_all(&db).await;
    let ids: Vec<String> = made["creatives"]
        .as_array()
        .expect("c")
        .iter()
        .map(|c| c["id"].as_str().expect("id").to_owned())
        .collect();
    let done: i64 = sqlx::query_scalar(
        "select count(*) from creatives where status = 'made' and id::text = any($1)",
    )
    .bind(&ids)
    .fetch_one(&db)
    .await
    .expect("n");
    assert_eq!(done, 48, "every one of them");
    let _ = std::fs::remove_dir_all(dir);
}
