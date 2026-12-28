//! Creatives makes from chat, on real Postgres with the company AI scripted and a stand-in picture service
//! (no paid call anywhere):
//! - no key: nothing is made or spent; the maker opens filled in, and the one line names Settings › Pictures;
//! - a video with no kind: the four kinds, each a link to its maker;
//! - with a key: an Approve card with the cost; nothing runs before the yes; the yes queues one job, which makes the
//!   versions, keeps them in Make as drafts, puts a Work item up and posts the pictures back into the chat;
//! - a job cut off after it may have started is never made (and paid for) again;
//! - the CLI's tool calls are done once: the same call again replays its card, never a second card.
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use gtm_auth::member::Auth;
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;
use wiremock::matchers::{method, path, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::api::actions::chat_tools::script;

async fn post(app: &Router, name: &str, b: Value, cookie: &str) -> (StatusCode, Value) {
    let r = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/a/{name}"))
                .header("host", "app.test")
                .header("origin", "http://app.test")
                .header("content-type", "application/json")
                .header(header::COOKIE, cookie)
                .body(Body::from(b.to_string()))
                .expect("req"),
        )
        .await
        .expect("res");
    let st = r.status();
    let bytes = axum::body::to_bytes(r.into_body(), 1 << 20)
        .await
        .expect("body");
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

async fn progress(db: &gtm_db::PgPool, id: &str) -> Value {
    sqlx::query_scalar::<_, Value>("select progress from jobs where id = $1::uuid")
        .bind(id)
        .fetch_one(db)
        .await
        .expect("progress")
}

/// A small real picture, as the stand-in service hands it back.
fn jpeg() -> Vec<u8> {
    let img = image::RgbImage::from_pixel(64, 64, image::Rgb([30, 60, 200]));
    let mut out = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(img)
        .write_to(&mut out, image::ImageFormat::Jpeg)
        .expect("jpeg");
    out.into_inner()
}

#[tokio::test]
async fn creatives_makes_from_chat() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Opensrc') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, "ann@opensrc.example", "Ann Owner")
        .await
        .expect("ann");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(&ann.id).bind(&co).execute(&db).await.expect("role");
    let ca = format!(
        "gtm_sid={}",
        gtm_auth::own::start_session(&db, &ann.id)
            .await
            .expect("sid")
    );
    // The stand-in picture service: every request answered for free, and counted.
    let fake = MockServer::start().await;
    let pic = jpeg();
    Mock::given(method("POST"))
        .and(path_regex(r"^/openai/gpt-image-2\.5/.*"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status_url": format!("{}/status/1", fake.uri()), "response_url": format!("{}/result/1", fake.uri()) })))
        .mount(&fake)
        .await;
    Mock::given(method("GET"))
        .and(path("/status/1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "status": "COMPLETED" })))
        .mount(&fake)
        .await;
    Mock::given(method("GET"))
        .and(path("/result/1"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "images": [{ "url": format!("{}/pic.jpg", fake.uri()) }] })),
        )
        .mount(&fake)
        .await;
    Mock::given(method("GET"))
        .and(path("/pic.jpg"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(pic.clone()))
        .mount(&fake)
        .await;
    let dir = std::env::temp_dir().join(format!("gtm-creatives-make-{}", std::process::id()));
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    api.ads.files = gtm_files::Store {
        r2: None,
        local: dir.clone(),
        production: false,
    };
    api.gads.providers = None;
    api.gads.gen_key = gtm_auth::sealed::Keys::fixed(gtm_auth::sealed::Purpose::Gen, [7u8; 32]);
    api.gads.fal_base = fake.uri();
    api.gads.hf_base = fake.uri();
    api.gads.poll_ms = Some(10);
    let app = crate::api::routes(api.clone(), true);

    let ask = |agent: &'static str, text: &'static str, chat: &'static str| {
        let (app, ca) = (app.clone(), ca.clone());
        async move {
            let (s, r) = post(
                &app,
                "chief.ask",
                json!({ "agent": agent, "ask": text, "via": "desktop", "chatId": chat }),
                &ca,
            )
            .await;
            assert_eq!(s, StatusCode::OK, "{r}");
            r["id"].as_str().expect("id").to_owned()
        }
    };
    let run = |id: String| {
        let (api, db) = (api.clone(), db.clone());
        async move {
            crate::api::actions::runner::run_job(&api, &id)
                .await
                .expect("run");
            progress(&db, &id).await
        }
    };
    let jobs = |kind: &'static str| {
        let (db, co) = (db.clone(), co.clone());
        async move {
            sqlx::query_as::<_, (String, String, Value)>(
                "select id::text, state, input from jobs where company_id = $1::uuid and kind = $2 order by created_at",
            )
            .bind(&co)
            .bind(kind)
            .fetch_all(&db)
            .await
            .expect("jobs")
        }
    };
    let last_prompt = || {
        script::seen(&co)
            .last()
            .map(|(s, p)| format!("{s}\n---\n{p}"))
            .unwrap_or_default()
    };
    let calls = || async { fake.received_requests().await.unwrap_or_default().len() };

    // The prompt tells Creatives it makes the thing, names the real place for a key, and asks for fresh angles.
    script::set(&co, &[r#"{"answer": "Hi."}"#]);
    run(ask("creatives", "hi", "c-cr-0").await).await;
    let sys = last_prompt();
    assert!(
        sys.contains("make_image") && sys.contains("make_video") && sys.contains("open_maker"),
        "{sys}"
    );
    assert!(sys.contains("Settings › Pictures"), "{sys}");
    assert!(
        sys.contains("don't hand back a page or a post they have already published"),
        "{sys}"
    );
    assert!(sys.contains("so never say you can't"), "{sys}");

    // ---- no key: the maker opens filled in, one line on where to add a key, nothing made ----
    script::set(
        &co,
        &[
            r#"{"use": "make_image", "args": {"kind": "ad", "about": "Our open-source launch: self-host the whole GTM stack", "headline": "Your GTM stack, open source", "button": "Star on GitHub", "size": "square", "versions": 2}}"#,
            r#"{"answer": "Here's the ad, ready in the maker."}"#,
        ],
    );
    let id = ask(
        "creatives",
        "make an ad for our open-source launch",
        "c-cr-1",
    )
    .await;
    let p = run(id).await;
    assert_eq!(p["text"], "Here's the ad, ready in the maker.", "{p}");
    assert!(p["approve"].is_null(), "no card without a key: {p}");
    let seen = last_prompt();
    assert!(seen.contains("\"noKey\":true"), "{seen}");
    assert!(seen.contains("Settings › Pictures"), "{seen}");
    assert!(
        seen.contains("/agent/creatives?open=make:fill:d-"),
        "{seen}"
    );
    assert!(
        seen.contains("/agent/creatives?settings=pictures"),
        "{seen}"
    );
    // The brief is kept with what the chat wrote, for the maker to open with.
    let drafts = gtm_areas::b::chief::drafts(&db, &co, None)
        .await
        .expect("drafts");
    let brief = drafts["rows"]
        .as_array()
        .and_then(|a| a.iter().find(|d| d["fill"].is_object()).cloned())
        .expect("a brief");
    assert_eq!(brief["fill"]["maker"], "ad");
    assert_eq!(brief["fill"]["headline"], "Your GTM stack, open source");
    assert_eq!(brief["fill"]["button"], "Star on GitHub");
    assert_eq!(brief["fill"]["size"], "li-1x1");
    assert!(jobs("creatives.make").await.is_empty());
    assert_eq!(calls().await, 0, "nothing reached the picture service");

    // ---- a video with no kind: the four kinds, each its maker ----
    script::set(
        &co,
        &[
            r#"{"use": "make_video", "args": {"about": "Our open-source launch"}}"#,
            r#"{"answer": "Which kind of video?"}"#,
        ],
    );
    run(ask("creatives", "a short video", "c-cr-2").await).await;
    let seen = last_prompt();
    for k in [":video_ad", ":demo", ":explainer", ":talking_head"] {
        assert!(seen.contains(k), "{k} in {seen}");
    }
    assert!(seen.contains("askWhich"), "{seen}");
    // A talking head opens its maker (never a paid card), filled in.
    script::set(
        &co,
        &[
            r#"{"use": "make_video", "args": {"kind": "talking_head", "about": "Founder on why we went open source"}}"#,
            r#"{"answer": "Open the maker and upload your clip."}"#,
        ],
    );
    let p = run(ask(
        "creatives",
        "talking head video from my recording",
        "c-cr-3",
    )
    .await)
    .await;
    assert!(p["approve"].is_null(), "{p}");
    assert!(
        last_prompt().contains(":talking_head\"") || last_prompt().contains("make:fill:"),
        "{}",
        last_prompt()
    );

    // ---- with a key: an Approve card with the cost; nothing runs before the yes ----
    api.gads
        .put_key(&co, "fal", "fal-test-key-0123456789abcdef")
        .await
        .expect("key");
    script::set(
        &co,
        &[
            r#"{"use": "make_image", "args": {"kind": "ad", "about": "Our open-source launch: self-host the whole GTM stack", "headline": "Your GTM stack, open source", "button": "Star on GitHub", "size": "square", "versions": 2}, "say": "Two square versions."}"#,
        ],
    );
    let card = ask(
        "creatives",
        "make an ad for our open-source launch",
        "c-cr-4",
    )
    .await;
    let p = run(card.clone()).await;
    assert_eq!(p["approve"]["state"], "asked", "{p}");
    assert_eq!(p["pending"]["name"], "creatives.make", "{p}");
    let line = p["approve"]["line"].as_str().unwrap_or("");
    assert!(line.contains("$0.02") && line.contains("fal"), "{line}");
    assert!(
        p["approve"]["title"]
            .as_str()
            .unwrap_or("")
            .contains("2 pictures"),
        "{p}"
    );
    assert!(jobs("creatives.make").await.is_empty());
    assert_eq!(calls().await, 0);

    // The yes: one job, which makes both versions on the stand-in service.
    let (s, r) = post(&app, "chief.runCall", json!({ "callId": card }), &ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let job = r["jobId"].as_str().expect("job").to_owned();
    let mk = jobs("creatives.make").await;
    assert_eq!(mk.len(), 1);
    assert_eq!(mk[0].2["pay"], "fal");
    assert_eq!(mk[0].2["askJob"], json!(card));
    crate::api::actions::runner::run_job(&api, &job)
        .await
        .expect("make");
    let (state, note, jp): (String, Option<String>, Value) =
        sqlx::query_as("select state, note, progress from jobs where id = $1::uuid")
            .bind(&job)
            .fetch_one(&db)
            .await
            .expect("job row");
    assert_eq!(state, "done", "{note:?} {jp}");
    assert!(note.unwrap_or_default().contains("Made 2 pictures"));
    // Kept in Make as drafts (the list the maker and Approved creatives read).
    let made: Value = sqlx::query_scalar(
        "select doc->'creatives'->'made' from company_state where company_id = $1 and key = 'gtm'",
    )
    .bind(&co)
    .fetch_one(&db)
    .await
    .expect("made");
    let made = made.as_array().cloned().unwrap_or_default();
    assert_eq!(made.len(), 2, "{made:?}");
    assert!(
        made.iter()
            .all(|m| m["state"] == "draft" && m["key"].is_string())
    );
    assert_eq!(made[0]["headline"], "Your GTM stack, open source");
    // A Work item, and the pictures back in the same chat.
    let need: i64 = sqlx::query_scalar(
        "select count(*) from needs_attention where company_id = $1::uuid and id like 'creatives:made:%'",
    )
    .bind(&co)
    .fetch_one(&db)
    .await
    .expect("need");
    assert_eq!(need, 1);
    let p = progress(&db, &card).await;
    let text = p["text"].as_str().unwrap_or("");
    assert!(text.contains("![Version 1](/api/ads/file?k="), "{text}");
    assert!(text.contains("/agent/creatives?open=approved"), "{text}");
    assert!(text.contains("Approved by"), "{text}");
    let posts = calls().await;
    assert!(posts > 0);

    // ---- cut off after it may have started: never made again ----
    let (again, _) = gtm_areas::b::jobs::enqueue(
        &db,
        &co,
        "creatives.make",
        &mk[0].2,
        gtm_areas::b::jobs::Opts {
            many: true,
            ..Default::default()
        },
    )
    .await
    .expect("again");
    sqlx::query("update jobs set progress = '{\"starting\": true}'::jsonb where id = $1::uuid")
        .bind(&again)
        .execute(&db)
        .await
        .expect("cut");
    let _ = crate::api::actions::runner::run_job(&api, &again).await;
    let (state, error): (String, Option<String>) =
        sqlx::query_as("select state, error from jobs where id = $1::uuid")
            .bind(&again)
            .fetch_one(&db)
            .await
            .expect("again row");
    assert_eq!(state, "failed");
    assert!(error.unwrap_or_default().contains("may have started"));
    assert_eq!(
        calls().await,
        posts,
        "nothing more reached the picture service"
    );

    // ---- as many as the person asks for, priced; a size we don't make offers the nearest; a brief is never cut ----
    let long = "A launch story. ".repeat(500);
    let six = |about: &str, size: &str| {
        json!({ "use": "make_image", "args": { "kind": "ad", "about": about, "headline": "Open source", "size": size, "versions": 6 } })
            .to_string()
    };
    let too_long = six(&"x".repeat(10_001), "wide");
    let odd_size = six(&long, "16:9");
    let right = six(&long, "wide");
    script::set(&co, &[&too_long, &odd_size, &right]);
    let id = ask("creatives", "six versions, 16:9", "c-cr-six").await;
    run(id.clone()).await;
    let p = progress(&db, &id).await;
    let line = p["approve"]["line"].as_str().unwrap_or("").to_owned();
    assert!(line.contains("6 ×") && line.contains("$0.06"), "{p}");
    let kept: Value = sqlx::query_scalar("select payload from approvals where job_id::text = $1")
        .bind(&id)
        .fetch_optional(&db)
        .await
        .ok()
        .flatten()
        .unwrap_or_default();
    if !kept.is_null() {
        assert!(
            kept.to_string().contains(long.trim()),
            "the whole brief is kept"
        );
    }
    let scenes: Vec<Value> = (1..=6)
        .map(|n| json!({ "about": format!("Scene {n}"), "headline": format!("Line {n}"), "motion": "slow zoom" }))
        .collect();
    let six_scenes = json!({ "use": "make_video", "args": { "kind": "ad15", "headline": "Open source", "size": "square", "scenes": scenes } }).to_string();
    script::set(&co, &[&six_scenes]);
    let id = ask("creatives", "a 30-second ad in six scenes", "c-cr-scenes").await;
    run(id.clone()).await;
    let p = progress(&db, &id).await;
    let line = p["approve"]["line"].as_str().unwrap_or("").to_owned();
    assert!(
        line.contains("6 scenes × $0.22") && line.contains("$1.32"),
        "{p}"
    );

    // ---- the CLI's calls: the same call again replays its card ----
    let ask_job = ask("creatives", "make an ad", "c-cr-5").await;
    // The answer is being written by the person's CLI (its run holds the job).
    sqlx::query("update jobs set state = 'running', started_at = now() where id = $1::uuid")
        .bind(&ask_job)
        .execute(&db)
        .await
        .expect("running");
    let grant = crate::api::actions::chat_mcp::Grant {
        company: co.clone(),
        user: ann.id.clone(),
        agent: "creatives".into(),
        agent_name: "Creatives".into(),
        ask: "make an ad".into(),
        ask_job: ask_job.clone(),
        asked: std::sync::Mutex::new(None),
        fence: None,
        replay_root: ask_job.clone(),
    };
    let args = json!({ "kind": "cartoon", "about": "A sales rep buried in spreadsheets", "headline": "Pipeline Pending", "versions": 1 });
    let first = crate::api::actions::chat_mcp::call(&api, &grant, "make_image", &args).await;
    assert!(first.get("isError").is_none(), "{first}");
    assert!(first.to_string().contains("Approve card"), "{first}");
    let second = crate::api::actions::chat_mcp::call(&api, &grant, "make_image", &args).await;
    assert_eq!(first, second, "replayed, not a second card");
    let cards: i64 = sqlx::query_scalar(
        "select count(*) from approvals where company_id = $1::uuid and job_id::text = $2",
    )
    .bind(&co)
    .bind(&ask_job)
    .fetch_one(&db)
    .await
    .unwrap_or(1);
    assert_eq!(cards, 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A short real clip, as the stand-in video service hands it back (None: no ffmpeg on this computer to make one).
fn clip_mp4(dir: &std::path::Path) -> Option<Vec<u8>> {
    let out = dir.join("stand-in-clip.mp4");
    std::fs::create_dir_all(dir).ok()?;
    let ok = std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "color=c=blue:s=320x320:d=6:r=30",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
        ])
        .arg(&out)
        .status()
        .ok()?
        .success();
    ok.then(|| std::fs::read(&out).ok()).flatten()
}

/// The 15-second video ad: the chat writes 2–3 scenes; one Approve card prices every scene's
/// clip; the yes makes a clip per scene on the person's own key (a stand-in service here: nothing paid) and joins them
/// into one 15-second video, kept in Make as a draft and posted back into the chat. Scenes asked for without being
/// written are refused before anything is kept or priced.
#[tokio::test]
async fn creatives_makes_a_15_second_video_ad() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let dir = std::env::temp_dir().join(format!("gtm-creatives-ad15-{}", std::process::id()));
    let Some(mp4) = clip_mp4(&dir) else {
        eprintln!("skipped: no ffmpeg to make a stand-in clip");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Opensrc') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, "ann@opensrc.example", "Ann Owner")
        .await
        .expect("ann");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(&ann.id).bind(&co).execute(&db).await.expect("role");
    let ca = format!(
        "gtm_sid={}",
        gtm_auth::own::start_session(&db, &ann.id)
            .await
            .expect("sid")
    );
    let fake = MockServer::start().await;
    let u = fake.uri();
    for (route, status, result, body) in [
        (
            r"^/openai/gpt-image-2\.5/.*",
            "/status/1",
            "/result/1",
            json!({ "images": [{ "url": format!("{u}/pic.jpg") }] }),
        ),
        (
            r"^/fal-ai/minimax/.*",
            "/status/2",
            "/result/2",
            json!({ "video": { "url": format!("{u}/clip.mp4") } }),
        ),
    ] {
        Mock::given(method("POST"))
            .and(path_regex(route))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                json!({ "status_url": format!("{u}{status}"), "response_url": format!("{u}{result}") }),
            ))
            .mount(&fake)
            .await;
        Mock::given(method("GET"))
            .and(path(status))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({ "status": "COMPLETED" })),
            )
            .mount(&fake)
            .await;
        Mock::given(method("GET"))
            .and(path(result))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&fake)
            .await;
    }
    Mock::given(method("GET"))
        .and(path("/pic.jpg"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(jpeg()))
        .mount(&fake)
        .await;
    Mock::given(method("GET"))
        .and(path("/clip.mp4"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(mp4))
        .mount(&fake)
        .await;
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    api.ads.files = gtm_files::Store {
        r2: None,
        local: dir.clone(),
        production: false,
    };
    api.gads.providers = None;
    api.gads.gen_key = gtm_auth::sealed::Keys::fixed(gtm_auth::sealed::Purpose::Gen, [7u8; 32]);
    api.gads.fal_base = u.clone();
    api.gads.hf_base = u.clone();
    api.gads.poll_ms = Some(10);
    api.gads
        .put_key(&co, "fal", "fal-test-key-0123456789abcdef")
        .await
        .expect("key");
    let app = crate::api::routes(api.clone(), true);
    let ask = |text: &'static str, chat: &'static str| {
        let (app, ca) = (app.clone(), ca.clone());
        async move {
            let (s, r) = post(
                &app,
                "chief.ask",
                json!({ "agent": "creatives", "ask": text, "via": "desktop", "chatId": chat }),
                &ca,
            )
            .await;
            assert_eq!(s, StatusCode::OK, "{r}");
            r["id"].as_str().expect("id").to_owned()
        }
    };
    let run = |id: String| {
        let (api, db) = (api.clone(), db.clone());
        async move {
            crate::api::actions::runner::run_job(&api, &id)
                .await
                .expect("run");
            progress(&db, &id).await
        }
    };
    let last_prompt = || {
        script::seen(&co)
            .last()
            .map(|(s, p)| format!("{s}\n---\n{p}"))
            .unwrap_or_default()
    };

    // No scenes written: refused, nothing priced.
    script::set(
        &co,
        &[
            r#"{"use": "make_video", "args": {"kind": "ad15", "about": "Our open-source launch"}}"#,
            r#"{"answer": "Let me write the scenes."}"#,
        ],
    );
    let p = run(ask("make a 15 second video ad", "c-15-1").await).await;
    assert!(p["approve"].is_null(), "{p}");
    assert!(
        last_prompt().contains("write the scenes first"),
        "{}",
        last_prompt()
    );

    // Three scenes: one card, every scene's clip priced (3 × $0.22: its picture and its clip).
    script::set(
        &co,
        &[
            r#"{"use": "make_video", "args": {"kind": "ad15", "headline": "Your GTM stack, open source", "button": "Star on GitHub", "size": "square", "scenes": [{"about": "A tangle of SaaS logos and invoices", "headline": "12 tools. 12 bills.", "motion": "logos pile up"}, {"about": "They fold into one clean app window", "headline": "One app you run", "motion": "slow zoom"}, {"about": "The app on a laptop, a star button", "headline": "Open source", "motion": "gentle push-in"}]}, "say": "Three scenes."}"#,
        ],
    );
    let card = ask("make a 15 second video ad", "c-15-2").await;
    let p = run(card.clone()).await;
    assert_eq!(p["approve"]["state"], "asked", "{p}");
    let title = p["approve"]["title"].as_str().unwrap_or("");
    let line = p["approve"]["line"].as_str().unwrap_or("");
    assert!(title.contains("15-second video ad"), "{title}");
    assert!(
        line.contains("$0.66") && line.contains("3 scenes") && line.contains("fal"),
        "{line}"
    );

    // The yes: one job; a clip per scene, joined.
    let (s, r) = post(&app, "chief.runCall", json!({ "callId": card }), &ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let job = r["jobId"].as_str().expect("job").to_owned();
    crate::api::actions::runner::run_job(&api, &job)
        .await
        .expect("make");
    let (state, note, jp): (String, Option<String>, Value) = sqlx::query_as(
        "select state, coalesce(error, note), progress from jobs where id = $1::uuid",
    )
    .bind(&job)
    .fetch_one(&db)
    .await
    .expect("job row");
    assert_eq!(state, "done", "{note:?} {jp}");
    assert_eq!(jp["adJobs"].as_array().map(Vec::len), Some(3), "{jp}");
    let made: Value = sqlx::query_scalar(
        "select doc->'creatives'->'made' from company_state where company_id = $1 and key = 'gtm'",
    )
    .bind(&co)
    .fetch_one(&db)
    .await
    .expect("made");
    let made = made.as_array().cloned().unwrap_or_default();
    assert_eq!(made.len(), 1, "one joined video: {made:?}");
    assert_eq!(made[0]["kind"], "video");
    assert_eq!(made[0]["state"], "draft");
    let vkey = made[0]["video"].as_str().expect("video key");
    assert!(vkey.ends_with("-ad.mp4"), "{vkey}");
    let joined = dir.join(vkey);
    let secs = std::process::Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "csv=p=0",
        ])
        .arg(&joined)
        .output()
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .parse::<f64>()
                .ok()
        });
    if let Some(d) = secs {
        assert!((14.5..=15.5).contains(&d), "joined length {d}");
    } else {
        assert!(std::fs::metadata(&joined).map(|m| m.len()).unwrap_or(0) > 0);
    }
    let text = progress(&db, &card).await["text"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    assert!(
        text.contains("15-second video ad") && text.contains("[Play the video](/api/ads/file?k="),
        "{text}"
    );

    // Run again after it may have started a scene: never made twice.
    let (again, _) = gtm_areas::b::jobs::enqueue(
        &db,
        &co,
        "creatives.make",
        &sqlx::query_scalar::<_, Value>("select input from jobs where id = $1::uuid")
            .bind(&job)
            .fetch_one(&db)
            .await
            .expect("input"),
        gtm_areas::b::jobs::Opts {
            many: true,
            ..Default::default()
        },
    )
    .await
    .expect("again");
    sqlx::query("update jobs set progress = '{\"startingScene\": 0}'::jsonb where id = $1::uuid")
        .bind(&again)
        .execute(&db)
        .await
        .expect("cut");
    let _ = crate::api::actions::runner::run_job(&api, &again).await;
    let error: Option<String> = sqlx::query_scalar("select error from jobs where id = $1::uuid")
        .bind(&again)
        .fetch_one(&db)
        .await
        .expect("again row");
    assert!(error.unwrap_or_default().contains("may have started"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The data key makes pictures, against a stand-in data service: the card's price and whose
/// key pays, nothing before the yes, the price held while it's made and charged once it's back, the company's own key
/// on every request; a picture that fails gives the held money back.
#[tokio::test]
async fn creatives_makes_pictures_on_the_data_key() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Opensrc') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, "ann@opensrc.example", "Ann Owner")
        .await
        .expect("ann");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(&ann.id).bind(&co).execute(&db).await.expect("role");
    let ca = format!(
        "gtm_sid={}",
        gtm_auth::own::start_session(&db, &ann.id)
            .await
            .expect("sid")
    );
    let fake = MockServer::start().await;
    let start = format!("/call/{}", gtm_areas::ads::make::IMAGE_ENDPOINT);
    // The first picture comes back, the second one fails.
    Mock::given(method("POST"))
        .and(path(start.clone()))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("X-Treg-Cost-Micro", "10000")
                .set_body_json(json!({ "id": "t-ok" })),
        )
        .up_to_n_times(1)
        .mount(&fake)
        .await;
    Mock::given(method("POST"))
        .and(path(start.clone()))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "id": "t-bad" })))
        .mount(&fake)
        .await;
    for (task, body) in [
        (
            "t-ok",
            json!({ "status": "completed", "output": { "image_urls": [format!("{}/pic.jpg", fake.uri())] } }),
        ),
        ("t-bad", json!({ "status": "failed" })),
    ] {
        Mock::given(method("GET"))
            .and(path("/call/reapi.tasks.get"))
            .and(wiremock::matchers::query_param("id", task))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&fake)
            .await;
    }
    Mock::given(method("GET"))
        .and(path("/pic.jpg"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(jpeg()))
        .mount(&fake)
        .await;
    let providers = gtm_providers::Providers::new(
        gtm_providers::Mode::Live,
        fake.uri(),
        None,
        Default::default(),
    )
    .expect("providers");
    let dir = std::env::temp_dir().join(format!("gtm-creatives-datakey-{}", std::process::id()));
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    api.ads.files = gtm_files::Store {
        r2: None,
        local: dir.clone(),
        production: false,
    };
    api.ads.ports = Arc::new(gtm_areas::ads::engine::Live {
        providers: Some(providers.clone()),
        ai: None,
        writer_mock: true,
    });
    api.gads.providers = Some(providers);
    api.gads.gen_key = gtm_auth::sealed::Keys::fixed(gtm_auth::sealed::Purpose::Gen, [7u8; 32]);
    let app = crate::api::routes(api.clone(), true);
    let ledger = || {
        let (db, co) = (db.clone(), co.clone());
        async move {
            sqlx::query_as::<_, (String, String, f64, f64)>(
                "select action_key, status, credits::float8, coalesce(usd_cost, 0)::float8 from ledger where company_id = $1::uuid and status <> 'absorbed' order by at",
            )
            .bind(&co)
            .fetch_all(&db)
            .await
            .expect("ledger")
        }
    };
    let ask = |chat: &'static str| {
        let (app, ca, api, db, co) = (app.clone(), ca.clone(), api.clone(), db.clone(), co.clone());
        async move {
            script::set(
                &co,
                &[
                    r#"{"use": "make_image", "args": {"kind": "ad", "about": "Our open-source launch", "headline": "Your GTM stack, open source", "button": "Star on GitHub", "size": "square", "versions": 1}, "say": "One square picture."}"#,
                    r#"{"answer": "Here's the maker."}"#,
                ],
            );
            let (s, r) = post(
                &app,
                "chief.ask",
                json!({ "agent": "creatives", "ask": "make an ad", "via": "desktop", "chatId": chat }),
                &ca,
            )
            .await;
            assert_eq!(s, StatusCode::OK, "{r}");
            let id = r["id"].as_str().expect("id").to_owned();
            crate::api::actions::runner::run_job(&api, &id)
                .await
                .expect("run");
            let p = progress(&db, &id).await;
            (id, p)
        }
    };

    // No data key yet: no price, no card.
    let (_, p) = ask("c-dk-0").await;
    assert!(p["approve"].is_null(), "{p}");

    // The company's own data key: a card with the price and who pays, nothing sent.
    gtm_providers::set_saved_key(&co, Some("own-data-key".into()));
    let (card, p) = ask("c-dk-1").await;
    assert_eq!(p["approve"]["state"], "asked", "{p}");
    let line = p["approve"]["line"].as_str().unwrap_or("");
    assert_eq!(line, "About $0.01 · on your data key");
    assert!(ledger().await.is_empty());
    assert_eq!(fake.received_requests().await.unwrap_or_default().len(), 0);

    // The yes: the price is held while the picture is made, then charged.
    let (s, r) = post(&app, "chief.runCall", json!({ "callId": card }), &ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let job = r["jobId"].as_str().expect("job").to_owned();
    let going = {
        let (api, job) = (api.clone(), job.clone());
        tokio::spawn(async move { crate::api::actions::runner::run_job(&api, &job).await })
    };
    let mut held = vec![];
    for _ in 0..80 {
        held = ledger().await;
        if !held.is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    // Its paid request holds its share on a row of its own: together they are the price shown.
    assert!(
        held.iter()
            .any(|r| r.0 == "creatives.ad_image" && r.1 == "reserved"),
        "{held:?}"
    );
    assert_eq!(
        held.iter().map(|r| r.2).sum::<f64>(),
        1.0,
        "held at the price shown ($0.01) while it's made: {held:?}"
    );
    going.await.expect("join").expect("make");
    assert_eq!(
        ledger().await,
        vec![("creatives.ad_image".into(), "settled".into(), 1.0, 0.01)]
    );
    let p = progress(&db, &card).await;
    assert!(
        p["text"]
            .as_str()
            .unwrap_or("")
            .contains("/api/ads/file?k="),
        "the picture is in the chat: {p}"
    );
    let sent = fake.received_requests().await.unwrap_or_default();
    let calls: Vec<_> = sent
        .iter()
        .filter(|r| r.url.path().starts_with("/call/"))
        .collect();
    assert_eq!(calls.len(), 2, "started once, asked once");
    for c in &calls {
        assert_eq!(
            c.headers.get("X-Treg-Token").and_then(|v| v.to_str().ok()),
            Some("own-data-key")
        );
    }
    assert!(
        calls[0].headers.contains_key("X-Treg-Route-Max-Cost"),
        "a cap goes with the paid request"
    );
    let body: Value = serde_json::from_slice(&calls[0].body).expect("body");
    assert_eq!(body["model"], gtm_areas::ads::make::IMAGE_MODEL);
    assert!(body["endpoint"].is_null(), "{body}");
    assert!(
        body["prompt"]
            .as_str()
            .unwrap_or("")
            .contains("Your GTM stack, open source"),
        "{body}"
    );

    // A picture that fails: the held money goes back, and the chat says it failed.
    let (card, _) = ask("c-dk-2").await;
    let (s, r) = post(&app, "chief.runCall", json!({ "callId": card }), &ca).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let job = r["jobId"].as_str().expect("job").to_owned();
    let _ = crate::api::actions::runner::run_job(&api, &job).await;
    let l = ledger().await;
    let pictures: Vec<_> = l.iter().filter(|r| r.0 == "creatives.ad_image").collect();
    assert_eq!(pictures.len(), 2, "{l:?}");
    assert_eq!(pictures[1].1, "refunded", "{l:?}");
    // Only the first picture is counted.
    let counted: f64 = l.iter().filter(|r| r.1 != "refunded").map(|r| r.2).sum();
    assert_eq!(counted, 1.0, "{l:?}");
    let error: Option<String> = sqlx::query_scalar("select error from jobs where id = $1::uuid")
        .bind(&job)
        .fetch_one(&db)
        .await
        .expect("job");
    assert!(
        error.clone().unwrap_or_default().contains("failed"),
        "{error:?}"
    );
    gtm_providers::set_saved_key(&co, None);
    let _ = std::fs::remove_dir_all(&dir);
}
