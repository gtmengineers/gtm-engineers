//! Social, Write, Swipe files and Infographics routes (stage 5.2), on a real Postgres with every outside call faked
//! (the AI, the data gateway, Composio, R2): nothing leaves 127.0.0.1.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use gtm_areas::infographics::{Ig, maker::Maker};
use gtm_areas::social::{Found, Social, TrendIo, publish};
use gtm_areas::write::{Ai, BoxFut};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use tower::ServiceExt;
use wiremock::matchers::{body_partial_json, method, path, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

// What the fake AI reads back: the words only (the author's name never goes on a picture, so a picture that shows
// it fails the check).
const WORDS: [&str; 4] = [
    "Three ways to win",
    "Plan the week",
    "Ship on Friday",
    "Review on Monday",
];

/// The company's AI, answering by what it is asked.
struct FakeAi;
impl Ai for FakeAi {
    fn ready(&self) -> bool {
        true
    }
    fn write<'a>(&'a self, prompt: &'a str) -> BoxFut<'a, Result<String, String>> {
        let out = if prompt.contains("LinkedIn post ideas from trending posts") {
            let p = |o: &str| json!({ "idea": "Renewals slip", "opening": o, "format": "list", "beats": ["a", "b", "c"], "saying": "s", "evidence": "3 posts", "where": "both", "posts": [1] });
            json!({ "patterns": ["number hook"], "points": [p("Renewals slip by 30 days."), p("Most teams miss the notice date."), p("Three dates run every contract."), p("Calendars beat spreadsheets.")], "skip": [] })
        } else if prompt.contains("Posts to comment on today") {
            json!({ "picks": [{ "post": 1, "score": 40, "tier": 2, "why": "fresh", "comment": "The notice date is where most renewals are lost." }], "droppedWhy": "older" })
        } else if prompt.contains("You write the words for a LinkedIn") {
            json!({ "title": WORDS[0], "texts": &WORDS[..4], "arrangement": "Title on top, three rows below" })
        } else {
            json!({ "text": "Renewal dates hide in contracts. We put them on one calendar.", "firstComment": "" })
        };
        Box::pin(async move { Ok(out.to_string()) })
    }
    fn see<'a>(
        &'a self,
        prompt: &'a str,
        _images: &'a [Vec<u8>],
    ) -> BoxFut<'a, Result<String, String>> {
        let out = if prompt.starts_with("Transcribe") {
            json!(WORDS)
        } else {
            json!({ "score": 5, "broken": [], "notes": "on brand" })
        };
        Box::pin(async move { Ok(out.to_string()) })
    }
}

/// LinkedIn and X searches: three fresh LinkedIn posts per topic, nothing on X.
struct FakeTrends;
impl TrendIo for FakeTrends {
    fn search<'a>(
        &'a self,
        _co: &'a str,
        network: &'a str,
        topic: &'a str,
        _lang: &'a str,
        _key: &'a str,
    ) -> BoxFut<'a, Found> {
        Box::pin(async move {
            if network == "x" {
                return (true, vec![], 0.002);
            }
            let at = (chrono::Utc::now() - chrono::Duration::hours(2))
                .format("%Y-%m-%dT%H:%M:%S%.3fZ")
                .to_string();
            let els: Vec<Value> = (1..=3)
                .map(|n| json!({ "id": format!("{topic}{n}"), "content": format!("Post {n} on renewals"), "author": { "name": format!("Author {n}"), "publicIdentifier": format!("a{n}") }, "linkedinUrl": format!("https://www.linkedin.com/posts/{n}"), "postedAt": { "date": at }, "engagement": { "likes": 10 * n, "comments": n, "shares": 0 } }))
                .collect();
            (
                true,
                gtm_areas::social::trending::from_linkedin(&json!({ "elements": els }), topic),
                0.01,
            )
        })
    }
}

fn png(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
    let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(w, h, image::Rgb(rgb)));
    gtm_areas::ads::make::png(&img).expect("png")
}

struct App {
    app: axum::Router,
}
impl App {
    async fn call(
        &self,
        m: &str,
        uri: &str,
        origin: Option<&str>,
        ct: &str,
        body: Vec<u8>,
    ) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
        let mut req = Request::builder()
            .method(m)
            .uri(uri)
            .header("content-type", ct);
        if let Some(o) = origin {
            req = req.header("origin", o);
        }
        let res = self
            .app
            .clone()
            .oneshot(req.body(Body::from(body)).expect("req"))
            .await
            .expect("res");
        let (st, h) = (res.status(), res.headers().clone());
        (
            st,
            h,
            axum::body::to_bytes(res.into_body(), 1 << 24)
                .await
                .expect("body")
                .to_vec(),
        )
    }
    async fn json(&self, m: &str, uri: &str, body: Value) -> (StatusCode, Value) {
        let b = if body.is_null() {
            vec![]
        } else {
            body.to_string().into_bytes()
        };
        let origin = (m != "GET").then_some("http://localhost");
        let (st, _, b) = self.call(m, uri, origin, "application/json", b).await;
        (st, serde_json::from_slice(&b).unwrap_or(Value::Null))
    }
    /// GET until `done` says so (5 s at most).
    async fn until(&self, uri: &str, done: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..250 {
            let (_, v) = self.json("GET", uri, Value::Null).await;
            if done(&v) {
                return v;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{uri} never finished");
    }
}

#[tokio::test]
async fn social_routes() {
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
    let uploads = std::env::var("UPLOADS_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::env::temp_dir())
        .join(format!("social-{}", std::process::id()));
    let local = gtm_files::Store {
        r2: None,
        local: uploads.clone(),
        production: false,
    };

    // Fakes on 127.0.0.1: the data gateway (pictures), R2, Composio.
    let gw = MockServer::start().await;
    let pic = png(64, 64, [0x1F, 0x3A, 0x5F]);
    Mock::given(method("POST"))
        .and(path("/call/reapi.image-gen.gpt-image-2-5"))
        .and(body_partial_json(json!({ "model": "gpt-image-2.5-sunburst-official", "size": "1024x1024", "quality": "medium" })))
        .respond_with(ResponseTemplate::new(200).insert_header("X-Treg-Cost-Micro", "40000").set_body_json(json!({ "id": "task1" })))
        .mount(&gw)
        .await;
    Mock::given(method("GET"))
        .and(path("/call/reapi.tasks.get"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "status": "completed", "output": { "image_urls": [format!("{}/out.png", gw.uri())] } })))
        .mount(&gw)
        .await;
    Mock::given(method("GET"))
        .and(path("/out.png"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(pic.clone()))
        .mount(&gw)
        .await;
    let r2 = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path_regex("^/bucket/"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&r2)
        .await;
    let r2_store = gtm_files::Store {
        r2: Some(gtm_files::R2 {
            account: "a".into(),
            id: "id".into(),
            secret: "s".into(),
            bucket: "bucket".into(),
            endpoint: r2.uri(),
        }),
        local: uploads.join("r2-cache"),
        production: true,
    };
    let ai: Arc<dyn Ai> = Arc::new(FakeAi);

    let mut api = crate::api::Api::from_env(db.clone());
    api.social = Social {
        db: db.clone(),
        ai: ai.clone(),
        trends: Arc::new(FakeTrends),
        credits: Default::default(),
        linkedin: Arc::new(publish::Composio {
            db: db.clone(),
            base: "http://127.0.0.1:9".into(),
        }),
        files: local.clone(),
    };
    let maker = |files: &gtm_files::Store| {
        let policy = gtm_providers::HttpPolicy {
            timeout: Duration::from_secs(5),
            max_attempts: 1,
            backoff: Duration::from_millis(1),
        };
        Arc::new(Maker {
            files: files.clone(),
            providers: Some(
                gtm_providers::Providers::new(
                    gtm_providers::Mode::Live,
                    gw.uri(),
                    Some("test-token".into()),
                    policy,
                )
                .expect("providers"),
            ),
            fal_base: "http://127.0.0.1:9".into(),
            higgsfield_base: "http://127.0.0.1:9".into(),
            poll: Duration::from_millis(5),
            own_poll: Duration::from_millis(5),
        })
    };
    api.ig = Ig {
        db: db.clone(),
        files: local.clone(),
        ai: ai.clone(),
        maker: maker(&local),
        credits: Default::default(),
        looks_dir: uploads.join("looks"),
    };
    let social = api.social.clone();
    let mut ig_r2 = api.ig.clone();
    ig_r2.files = r2_store.clone();
    ig_r2.maker = maker(&r2_store);
    let app = App {
        app: crate::api::routes(api, true),
    };

    // ---- the origin check: POST from another site (or with no Origin) is refused; GET is fine --------------------
    for o in [None, Some("https://evil.example")] {
        let (st, _, b) = app
            .call(
                "POST",
                "/api/social/trending",
                o,
                "application/json",
                b"{}".to_vec(),
            )
            .await;
        assert_eq!(
            (st, serde_json::from_slice::<Value>(&b).expect("j")),
            (
                StatusCode::FORBIDDEN,
                json!({ "error": "Not allowed from here" })
            )
        );
    }

    // ---- trending: no topics yet, then one topic read --------------------------------------------------------------
    let (st, v) = app.json("POST", "/api/social/trending", json!({})).await;
    assert_eq!(
        (st, v["status"].clone(), v["note"].clone()),
        (StatusCode::OK, json!("nothing"), json!("Pick topics first"))
    );
    let (st, v) = app
        .json(
            "POST",
            "/api/social/trending",
            json!({ "topics": ["GTM", " "] }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert_eq!(
        (v["status"].clone(), v["note"].clone()),
        (json!("done"), json!("1 topic · 3 posts"))
    );
    assert_eq!(v["posts"].as_array().map(Vec::len), Some(3));
    let (_, v) = app
        .json("GET", "/api/social/trending?network=x", Value::Null)
        .await;
    assert_eq!(v["posts"], json!([]));
    let held: (String, f64) = sqlx::query_as("select status, coalesce(usd_cost, 0)::float8 from ledger where company_id = $1::uuid and action_key = 'social.viral_search'")
        .bind(&co)
        .fetch_one(&db)
        .await
        .expect("ledger");
    assert_eq!(held.0, "settled");
    assert!(
        (held.1 - 0.012).abs() < 1e-9,
        "both searches' real cost: {}",
        held.1
    );

    // Talking points start on their own after a read.
    let v = app
        .until("/api/social/trending/points", |v| {
            v["topics"][0]["state"] != "writing" && !v["topics"][0].is_null()
        })
        .await;
    assert_eq!(v["topics"][0]["topic"], "GTM", "{v}");
    assert_eq!(v["topics"][0]["state"], "ready", "{v}");
    let (st, v) = app
        .json(
            "POST",
            "/api/social/trending/points",
            json!({ "topic": "Nothing read" }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Read posts for this topic first (at least 3)" })
        )
    );

    // ---- comments ------------------------------------------------------------------------------------------------
    let (st, v) = app
        .json(
            "POST",
            "/api/social/comments",
            json!({ "post": "x", "action": "liked" }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Unknown request" })
        )
    );
    let (st, v) = app
        .json(
            "POST",
            "/api/social/comments",
            json!({ "post": "nope", "action": "skipped" }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::NOT_FOUND,
            json!({ "error": "That post isn't in your feed any more" })
        )
    );
    let (st, v) = app.json("POST", "/api/social/comments", json!({})).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let v = app
        .until("/api/social/comments", |v| v["picks"]["state"] != "writing")
        .await;
    assert_eq!(v["picks"]["state"], "ready", "{v}");
    assert_eq!(v["picks"]["picks"].as_array().map(Vec::len), Some(1), "{v}");
    let (st, v) = app
        .json(
            "POST",
            "/api/social/comments",
            json!({ "post": "GTM1", "action": "commented" }),
        )
        .await;
    assert_eq!((st, v), (StatusCode::OK, json!({ "ok": true })));

    // ---- write ---------------------------------------------------------------------------------------------------
    let (st, v) = app
        .json("POST", "/api/write", json!({ "format": "nope" }))
        .await;
    assert_eq!(
        (st, v),
        (StatusCode::BAD_REQUEST, json!({ "error": "Bad request" }))
    );
    let (st, v) = app
        .json(
            "POST",
            "/api/write",
            json!({ "format": "linkedin-post", "source": { "text": "  " } }),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Nothing to write from" })
        )
    );
    let (st, v) = app.json("POST", "/api/write", json!({ "format": "linkedin-post", "source": { "kind": "idea", "text": "Renewal dates" } })).await;
    assert_eq!((st, v["state"].clone()), (StatusCode::OK, json!("writing")));
    let job = v["job"].as_str().expect("job").to_owned();
    let v = app
        .until(&format!("/api/write?job={job}"), |v| {
            v["state"] != "writing"
        })
        .await;
    assert_eq!(v["state"], "done", "{v}");
    assert_eq!(
        v["out"]["text"],
        "Renewal dates hide in contracts. We put them on one calendar."
    );
    assert!(v["failed"].is_array() && v["facts"].is_array(), "{v}");
    let (st, v) = app.json("GET", "/api/write?job=nope", Value::Null).await;
    assert_eq!(
        (st, v),
        (StatusCode::NOT_FOUND, json!({ "error": "Not found" }))
    );

    // ---- swipe files ---------------------------------------------------------------------------------------------
    let form = |meta: &str, shot: Option<&[u8]>| {
        let mut b =
            format!("--XX\r\nContent-Disposition: form-data; name=\"meta\"\r\n\r\n{meta}\r\n")
                .into_bytes();
        if let Some(s) = shot {
            b.extend_from_slice(b"--XX\r\nContent-Disposition: form-data; name=\"shot\"; filename=\"shot.png\"\r\nContent-Type: image/png\r\n\r\n");
            b.extend_from_slice(s);
            b.extend_from_slice(b"\r\n");
        }
        b.extend_from_slice(b"--XX--\r\n");
        b
    };
    let save = |body: Vec<u8>, origin: Option<&'static str>| {
        let app = &app;
        async move {
            let (st, _, b) = app
                .call(
                    "POST",
                    "/api/swipe/save",
                    origin,
                    "multipart/form-data; boundary=XX",
                    body,
                )
                .await;
            (
                st,
                serde_json::from_slice::<Value>(&b).unwrap_or(Value::Null),
            )
        }
    };
    let mut saves = 0;
    let (st, v) = save(form("{}", None), None).await;
    assert_eq!(
        (st, v),
        (
            StatusCode::FORBIDDEN,
            json!({ "error": "Not allowed from here" })
        )
    );
    let meta = json!({ "url": "https://www.linkedin.com/posts/abc?token=secret&x=1", "title": "3 things I learned", "selection": "3 things I learned building a company\n1. Hire slow", "w": 800, "h": 600 }).to_string();
    let (st, v) = save(form(&meta, Some(&pic)), Some("http://localhost")).await;
    saves += 1;
    assert_eq!(st, StatusCode::OK, "{v}");
    let id = v["id"].as_str().expect("id").to_owned();
    assert_eq!(
        v,
        json!({ "video": false, "ok": true, "id": id, "type": "post", "tags": ["LinkedIn", "Number hook", "List", "Founder story"], "why": "A specific number up front + a list people save.", "picture": "saved" })
    );
    for (body, want) in [
        (
            b"not a form".to_vec(),
            (StatusCode::BAD_REQUEST, "Bad request"),
        ),
        (
            form("{nope", None),
            (StatusCode::BAD_REQUEST, "Bad request"),
        ),
        (
            form(r#"{"url":"ftp://x.com"}"#, None),
            (
                StatusCode::BAD_REQUEST,
                "Only web addresses (http or https) can be saved",
            ),
        ),
        (
            form(r#"{"url":"https://a.com"}"#, Some(b"GIF89a....")),
            (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "Only JPEG, PNG or WebP pictures",
            ),
        ),
    ] {
        let (st, v) = save(body, Some("http://localhost")).await;
        saves += 1;
        assert_eq!((st, v), (want.0, json!({ "error": want.1 })));
    }
    let (st, v) = app.json("GET", "/api/swipe/inbox", Value::Null).await;
    assert_eq!(st, StatusCode::OK);
    let item = &v["items"][0];
    assert_eq!(
        (item["id"].as_str(), item["url"].as_str()),
        (
            Some(id.as_str()),
            Some("https://www.linkedin.com/posts/abc?x=1")
        ),
        "{v}"
    );
    assert_eq!(
        (
            item["shotW"].as_i64(),
            item["shotH"].as_i64(),
            item["source"].as_str()
        ),
        // Saved without meta.source "app": from the extension.
        (Some(800), Some(600), Some("extension"))
    );
    let shot = item["shot"].as_str().expect("shot").to_owned();
    assert_eq!(shot, format!("swipe/{co}/{id}.png"));
    let (st, h, b) = app
        .call(
            "GET",
            &format!("/api/swipe/file?k={shot}"),
            None,
            "",
            vec![],
        )
        .await;
    assert_eq!(
        (
            st,
            h.get("content-type").and_then(|v| v.to_str().ok()),
            b == pic
        ),
        (StatusCode::OK, Some("image/png"), true)
    );
    let (st, _, _) = app
        .call(
            "GET",
            "/api/swipe/file?k=swipe/other/x.png",
            None,
            "",
            vec![],
        )
        .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, v) = app
        .json("POST", "/api/swipe/inbox", json!({ "ack": [id, "BAD!"] }))
        .await;
    assert_eq!((st, v), (StatusCode::OK, json!({ "ok": true })));
    let (_, v) = app.json("GET", "/api/swipe/inbox", Value::Null).await;
    assert_eq!(v, json!({ "items": [] }));
    // 150 saves an hour per company; the 151st is refused.
    while saves < 150 {
        save(vec![], Some("http://localhost")).await;
        saves += 1;
    }
    let (st, v) = save(vec![], Some("http://localhost")).await;
    assert_eq!(
        (st, v),
        (
            StatusCode::TOO_MANY_REQUESTS,
            json!({ "error": "That's a lot of saves in an hour. Try again a little later." })
        )
    );

    // ---- infographics: the refusals ------------------------------------------------------------------------------
    for (body, want) in [
        (
            json!({ "look": {} }),
            "Describe the look or add an example picture",
        ),
        (json!({ "look": { "id": "pop" } }), "Say what it's about"),
        (
            json!({ "action": "edit", "look": { "id": "pop" }, "instruction": "bigger" }),
            "Say what to change",
        ),
        (
            json!({ "look": { "id": "pop" }, "source": { "text": "x" }, "pay": "fal" }),
            "Connect your fal key in Settings › Pictures first",
        ),
    ] {
        assert_eq!(
            app.json("POST", "/api/infographics/make", body).await,
            (StatusCode::BAD_REQUEST, json!({ "error": want }))
        );
    }
    let (st, v) = app
        .json(
            "POST",
            "/api/infographics/illustrate",
            json!({ "slides": [{ "blueprint": "data:image/gif;base64,AAAA" }] }),
        )
        .await;
    assert_eq!(
        (st, v),
        (StatusCode::BAD_REQUEST, json!({ "error": "Bad request" }))
    );
    let (st, v) = app
        .json("GET", "/api/infographics/make?job=nope", Value::Null)
        .await;
    assert_eq!(
        (st, v),
        (StatusCode::NOT_FOUND, json!({ "error": "Not found" }))
    );
    let (st, _, _) = app
        .call(
            "GET",
            "/api/infographics/file?k=infographics/other/x.png",
            None,
            "",
            vec![],
        )
        .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // Local storage: the example picture goes up to the gateway first. Refused there, nothing is made or taken.
    use base64::Engine;
    let data = |b: Vec<u8>| {
        format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(b)
        )
    };
    let (st, v) = app.json("POST", "/api/infographics/make", json!({ "look": { "name": "Mine", "layout": "a grid" }, "lookPicture": data(pic.clone()), "source": { "kind": "idea", "text": "Renewals" }, "who": { "name": "Ana" }, "brand": { "name": "Fernway", "colors": ["#1F3A5F"] } })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let job = v["job"].as_str().expect("job").to_owned();
    let v = app
        .until(&format!("/api/infographics/make?job={job}"), |v| {
            v["state"] == "failed" || v["state"] == "ready"
        })
        .await;
    assert_eq!(
        (v["state"].as_str(), v["error"].as_str()),
        (
            Some("failed"),
            Some("The picture couldn't be sent (404) · nothing was made or charged")
        ),
        "{v}"
    );
    let mut refunded = String::new();
    for _ in 0..100 {
        refunded = sqlx::query_scalar("select status from ledger where company_id = $1::uuid and action_key = 'social.infographic_image' order by at limit 1")
            .bind(&co)
            .fetch_one(&db)
            .await
            .expect("hold");
        if refunded != "reserved" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(refunded, "refunded", "nothing made, nothing taken");

    // ---- infographics end to end with R2 and the picture model faked --------------------------------------------
    let app2 = {
        let mut api = crate::api::Api::from_env(db.clone());
        api.social = social.clone();
        api.ig = ig_r2;
        App {
            app: crate::api::routes(api, true),
        }
    };
    let (st, v) = app2.json("POST", "/api/infographics/make", json!({ "igId": "ig1", "look": { "id": "pop" }, "source": { "kind": "idea", "text": "Renewals" }, "who": { "name": "Ana" }, "brand": { "name": "Fernway", "colors": ["#1F3A5F"] } })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let job = v["job"].as_str().expect("job").to_owned();
    let v = app2
        .until(&format!("/api/infographics/make?job={job}"), |v| {
            v["state"] == "failed" || v["state"] == "ready"
        })
        .await;
    assert_eq!(v["state"], "ready", "{v}");
    let key = v["keys"][0].as_str().expect("key");
    assert!(
        key.starts_with(&format!("infographics/{co}/ig1-")) && key.ends_with(".png"),
        "{key}"
    );
    assert_eq!(v["slides"][0]["state"], "ready", "{v}");
    assert_eq!(v["slides"][0]["by"], "your-ai");
    assert_eq!(
        v["slides"][0]["colour"],
        json!({ "ok": true, "note": "Colors match the brand" })
    );
    assert_eq!(v["plan"]["slides"][0]["texts"], json!(&WORDS[..4]));
    // The cost is settled just after the job says ready (as Node's `finally`).
    let mut row = (String::new(), 0.);
    for _ in 0..100 {
        row = sqlx::query_as("select status, coalesce(usd_cost, 0)::float8 from ledger where company_id = $1::uuid and action_key = 'social.infographic_image' and ref = 'ig1'")
            .bind(&co)
            .fetch_one(&db)
            .await
            .expect("ledger");
        if row.0 != "reserved" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let (status, usd): (String, f64) = row;
    assert_eq!(status, "settled");
    assert!((usd - 0.04).abs() < 1e-9, "the picture's real cost: {usd}");
    let (st, h, _) = app2
        .call(
            "GET",
            &format!("/api/infographics/file?k={key}"),
            None,
            "",
            vec![],
        )
        .await;
    assert_eq!(st, StatusCode::FOUND);
    assert!(
        h.get("location")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|l| l.starts_with(&r2.uri()))
    );

    // A picture the check finds fault with is kept with what it found: one picture made and paid for, not two.
    let (st, v) = app2.json("POST", "/api/infographics/make", json!({ "igId": "ig9", "look": { "id": "pop" }, "plan": { "title": "Other", "slides": [{ "role": "single", "texts": ["Entirely different words here", "Nothing like the picture", "Quoted from Ana Ruiz, CFO"] }] }, "who": { "name": "Ana" }, "brand": { "name": "Fernway", "colors": ["#1F3A5F"] } })).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let job = v["job"].as_str().expect("job").to_owned();
    let v = app2
        .until(&format!("/api/infographics/make?job={job}"), |v| {
            v["state"] == "failed" || v["state"] == "ready"
        })
        .await;
    assert_eq!(v["state"], "ready", "{v}");
    assert_eq!(
        (
            v["slides"][0]["attempts"].clone(),
            v["slides"][0]["text"]["ok"].clone()
        ),
        (json!(1), json!(false)),
        "{v}"
    );
    let mut usd = 0.;
    for _ in 0..100 {
        usd = sqlx::query_scalar::<_, f64>("select coalesce(usd_cost, 0)::float8 from ledger where company_id = $1::uuid and ref = 'ig9'")
            .bind(&co)
            .fetch_one(&db)
            .await
            .expect("ledger");
        if usd > 0. {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!((usd - 0.04).abs() < 1e-9, "one picture: {usd}");
    // More slides than LinkedIn takes: said before anything is made.
    let slide = json!({ "role": "point", "texts": ["a", "b"] });
    let (st, v) = app2.json("POST", "/api/infographics/make", json!({ "igId": "ig9", "kind": "carousel", "look": { "id": "pop" }, "plan": { "title": "Long", "slides": vec![slide; 21] } })).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    assert!(
        v["error"].as_str().is_some_and(|e| e.contains("21 slides")),
        "{v}"
    );

    let bp = data(png(40, 50, [255, 255, 255]));
    let slide = json!({ "blueprint": bp, "words": WORDS, "role": "point" });
    let (st, v) = app2.json("POST", "/api/infographics/illustrate", json!({ "igId": "c1", "slides": [slide, slide], "palette": ["#1F3A5F", "#FFFFFF"], "brand": { "name": "Fernway", "colors": ["#1F3A5F"] }, "style": { "name": "Clean", "hint": "calm" }, "template": { "name": "list", "hint": "a list" } })).await;
    assert_eq!(
        (st, v["state"].clone()),
        (StatusCode::OK, json!("making")),
        "{v}"
    );
    let job = v["job"].as_str().expect("job").to_owned();
    let v = app2
        .until(&format!("/api/infographics/illustrate?job={job}"), |v| {
            v["state"] == "failed" || v["state"] == "ready"
        })
        .await;
    assert_eq!(v["state"], "ready", "{v}");
    assert_eq!(v["keys"].as_array().map(Vec::len), Some(2));
    assert!(
        v["pdfKey"].as_str().is_some_and(|k| k.ends_with(".pdf")),
        "{v}"
    );
    assert_eq!(
        (v["slides"][1]["mode"].as_str(), v["attempts"].as_i64()),
        (Some("create"), Some(1))
    );

    // ---- LinkedIn posting (the social_publish task) through Composio's proxy ------------------------------------
    let composio = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v3/tools/execute/proxy"))
        .and(body_partial_json(json!({ "endpoint": "https://api.linkedin.com/rest/posts", "connected_account_id": "ca_1", "user_id": co, "body": { "author": "urn:li:person:AbC", "commentary": "Hello \\(world\\) \\#gtm" } })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": {}, "status": 201, "headers": { "x-restli-id": "urn:li:share:777" } })))
        .expect(1)
        .mount(&composio)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v3/tools/execute/proxy"))
        .and(body_partial_json(json!({ "endpoint": "https://api.linkedin.com/rest/socialActions/urn%3Ali%3Ashare%3A777/comments" })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": { "id": "c1" }, "status": 201 })))
        .expect(1)
        .mount(&composio)
        .await;
    gtm_connections::keys::save(&db, &co, "test-key")
        .await
        .expect("key");
    sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status, account_info) values ($1::uuid, 'linkedin', 'composio', 'ca_1', 'active', $2)")
        .bind(&co)
        .bind(json!({ "urn": "urn:li:person:AbC", "name": "Sam Rivera", "pages": [] }))
        .execute(&db)
        .await
        .expect("conn");
    let ago = |m: i64| {
        (chrono::Utc::now() - chrono::Duration::minutes(m))
            .format("%Y-%m-%dT%H:%M:%S%.3fZ")
            .to_string()
    };
    let doc = json!({ "social": { "posts": [
        { "id": "p1", "state": "scheduled", "slot": ago(1), "account": "profile", "text": "Hello (world) #gtm", "firstComment": "More below", "log": [] },
        { "id": "p2", "state": "scheduled", "slot": ago(1), "account": "profile", "text": "a".repeat(3001), "log": [] },
        { "id": "p3", "state": "scheduled", "slot": ago(1), "account": "profile", "kind": "poll", "text": "Which?", "log": [] },
        { "id": "p4", "state": "scheduled", "slot": "2026-01-01T09:00:00.000Z", "account": "profile", "text": "Late", "log": [] },
        { "id": "p5", "state": "scheduled", "slot": ago(-60), "account": "profile", "text": "Later", "log": [] },
    ] } });
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'gtm', $2)")
        .bind(&co)
        .bind(&doc)
        .execute(&db)
        .await
        .expect("doc");
    let s = Social {
        linkedin: Arc::new(publish::Composio {
            db: db.clone(),
            base: composio.uri(),
        }),
        ..social
    };
    assert_eq!(publish::tick_publish(&s).await.expect("tick"), 4);
    assert_eq!(
        publish::tick_publish(&s).await.expect("again"),
        0,
        "nothing due twice"
    );
    let doc: Value =
        sqlx::query_scalar("select doc from company_state where company_id = $1 and key = 'gtm'")
            .bind(&co)
            .fetch_one(&db)
            .await
            .expect("doc");
    let p = |n: usize| doc["social"]["posts"][n].clone();
    assert_eq!(
        (
            p(0)["state"].as_str(),
            p(0)["postUrl"].as_str(),
            p(0)["postedAs"].as_str()
        ),
        (
            Some("posted"),
            Some("https://www.linkedin.com/feed/update/urn:li:share:777/"),
            Some("Sam Rivera")
        )
    );
    assert_eq!(p(0)["log"][0]["text"], "Posted on LinkedIn as Sam Rivera");
    assert_eq!(
        (p(1)["state"].as_str(), p(1)["failed"]["reason"].as_str()),
        (
            Some("review"),
            Some("Too long for LinkedIn (3,001 of 3,000 characters)")
        )
    );
    assert_eq!(
        p(2)["failed"]["reason"],
        "Polls can't be posted for you yet · post this one on LinkedIn"
    );
    assert_eq!(
        p(3)["failed"]["reason"],
        "Missed its time (2026-01-01 09:00 UTC) · post it now or pick a new time"
    );
    assert_eq!(p(4)["state"], "scheduled");
    let rows: Vec<(String, String)> = sqlx::query_as(
        "select post_id, status from social_publishes where company_id = $1 order by post_id",
    )
    .bind(&co)
    .fetch_all(&db)
    .await
    .expect("rows");
    assert_eq!(
        rows,
        [
            ("p1", "posted"),
            ("p2", "failed"),
            ("p3", "failed"),
            ("p4", "failed")
        ]
        .map(|(a, b)| (a.to_owned(), b.to_owned()))
    );
    // ---- A post's picture through Composio's own upload -------------------------------------------
    Mock::given(method("POST"))
        .and(path("/api/v3/files/upload/request"))
        .and(body_partial_json(json!({ "toolkit_slug": "linkedin", "tool_slug": "LINKEDIN_UPLOAD_IMAGE", "filename": "a.png", "mimetype": "image/png", "md5": "900150983cd24fb0d6963f7d28e17f72" })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "id": "req_1", "key": "files/k1", "new_presigned_url": format!("{}/s3/k1", composio.uri()) })))
        .mount(&composio)
        .await;
    Mock::given(method("PUT"))
        .and(path("/s3/k1"))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(&composio)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/v3/tools/execute/LINKEDIN_UPLOAD_IMAGE"))
        .and(body_partial_json(json!({ "connected_account_id": "ca_1", "user_id": co, "arguments": { "owner": "urn:li:person:AbC", "file": { "name": "a.png", "mimetype": "image/png", "s3key": "files/k1" } } })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "successful": true, "data": { "image": "urn:li:image:C9" } })))
        .mount(&composio)
        .await;
    let li = publish::LinkedInFor::client(
        &publish::Composio {
            db: db.clone(),
            base: composio.uri(),
        },
        &co,
        &publish::LiConn {
            user: co.clone(),
            account_id: Some("ca_1".into()),
            ..Default::default()
        },
    );
    let img = li
        .upload_image(
            b"abc".to_vec(),
            "a.png".into(),
            "image/png".into(),
            "urn:li:person:AbC".into(),
        )
        .await
        .expect("uploaded");
    assert_eq!(
        img,
        json!({ "name": "a.png", "mimetype": "image/png", "id": "urn:li:image:C9" })
    );
    let put = composio
        .received_requests()
        .await
        .expect("reqs")
        .into_iter()
        .find(|r| r.method.as_str() == "PUT")
        .expect("put");
    assert_eq!(put.body, b"abc");

    let _ = std::fs::remove_dir_all(&uploads);
}

/// LinkedIn refuses the sign-in when posting (401): the post fails with the reconnect line, LinkedIn's words are kept
/// for Admin, and the connection is marked refused at once (status expired, health.ok false), so the hourly check's
/// requeue brings the post back once it's reconnected.
#[tokio::test]
async fn refused_post_marks_the_connection() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let composio = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v3/tools/execute/proxy"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": { "status": 401, "code": "EXPIRED_ACCESS_TOKEN", "message": "The token used in the request has expired" }, "status": 401 })))
        .mount(&composio)
        .await;
    gtm_connections::keys::save(&db, &co, "test-key")
        .await
        .expect("key");
    sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status, account_info) values ($1::uuid, 'linkedin', 'composio', 'ca_1', 'active', $2)")
        .bind(&co)
        .bind(json!({ "urn": "urn:li:person:AbC", "name": "Sam Rivera", "pages": [] }))
        .execute(&db)
        .await
        .expect("conn");
    let slot = (chrono::Utc::now() - chrono::Duration::minutes(1))
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string();
    let doc = json!({ "social": { "posts": [
        { "id": "p1", "state": "scheduled", "slot": slot, "account": "profile", "text": "Hello", "log": [] },
    ] } });
    sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'gtm', $2)")
        .bind(&co)
        .bind(&doc)
        .execute(&db)
        .await
        .expect("doc");
    let s = Social {
        linkedin: Arc::new(publish::Composio {
            db: db.clone(),
            base: composio.uri(),
        }),
        ..Social::from_env(db.clone())
    };
    let out = publish::publish_due(&s, &co, chrono::Utc::now())
        .await
        .expect("publish");
    assert!(!out[0].ok);
    assert!(
        out[0]
            .reason
            .starts_with("LinkedIn stopped accepting this connection on "),
        "{}",
        out[0].reason
    );
    let (status, info, err): (String, Value, Option<String>) = sqlx::query_as(
        "select c.status, c.account_info, p.error from connections c, social_publishes p where c.company_id::text = $1 and c.tool_key = 'linkedin' and p.company_id = $1",
    )
    .bind(&co)
    .fetch_one(&db)
    .await
    .expect("conn");
    assert_eq!(status, "expired");
    assert_eq!(info["health"]["ok"], false);
    assert!(
        info["health"]["raw"]
            .as_str()
            .is_some_and(|r| r.starts_with("401")),
        "{info}"
    );
    assert!(
        err.as_deref()
            .is_some_and(|e| e.contains("| LinkedIn: 401")),
        "{err:?}"
    );
}
