//! Video as recipes: the whole job with a stand-in for the customer's Claude Code / Codex (a script that runs the
//! recipe's fixed commands) and stand-ins for the fetched tools. No internet, no real AI, no paid model.
use gtm_areas::video::{self, Video, cli, cli::Engine, paid, plan};
use gtm_db::testing::TempPg;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::Duration;

thread_local! {
    static MINE: &'static str = Box::leak(uuid::Uuid::new_v4().to_string().into_boxed_str());
}
/// This test's company: its own, as every test here has its own database in one process.
fn co() -> &'static str {
    MINE.with(|c| *c)
}

fn exe(p: &Path, body: &str) {
    std::fs::create_dir_all(p.parent().expect("parent")).expect("dir");
    std::fs::write(p, body).expect("write");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).expect("chmod");
    }
}

/// The tools folder as it is after the first video: stand-ins that write the files the real tools would.
fn fake_tools(tools: &Path) {
    let plat = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "darwin-arm64",
        ("macos", _) => "darwin-x64",
        ("windows", _) => "win-x64",
        _ => "other",
    };
    let bin = tools.join(plat);
    exe(
        &bin.join("ffmpeg"),
        "#!/bin/sh\nfor a in \"$@\"; do last=$a; done\ncase \"$last\" in -) exit 0;; *%*) f=$(printf \"$last\" 1); echo fake > \"$f\";; *) echo \"$*\" > \"$last\";; esac\n",
    );
    exe(
        &bin.join("ffprobe"),
        "#!/bin/sh\ncase \"$*\" in *csv=p=0*) echo 12.0;; *) printf 'width=1920\\nheight=1080\\nduration=12.0\\n';; esac\n",
    );
    exe(
        &bin.join("speech"),
        "#!/bin/sh\nfor a in \"$@\"; do case \"$a\" in *.wav) echo '{\"text\":\"x\",\"timestamps\": [0.50, 1.50, 2.50, 3.50, 3.90, 5.00, 6.00, 7.00, 8.00, 9.00, 10.00, 10.40],\"durations\": [0.3, 0.3, 0.3, 0.3, 0.1, 0.3, 0.3, 0.3, 0.3, 0.3, 0.3, 0.1],\"tokens\":[\" Good\", \" light\", \" beats\", \" cam\", \"era.\", \" Use\", \" a\", \" skill\", \" light\", \" every\", \" time\", \".\"]}';; esac; done\n",
    );
    std::fs::create_dir_all(tools.join("any/speech-model")).expect("model");
    for (p, name, _, sum) in video::pinned() {
        if p == plat || p == "any" {
            std::fs::write(tools.join(&p).join(format!(".ok-{name}-{sum}")), "").expect("mark");
        }
    }
}

/// The stand-in CLI: reads which recipe it was given and runs its fixed commands, as the real one is told to.
fn fake_cli(dir: &Path) -> PathBuf {
    let p = dir.join("fake-cli");
    exe(
        &p,
        r#"#!/bin/sh
cat > /dev/null
echo "$@" > tmp/args.txt 2>/dev/null
if grep -q "^# Make the clips" RECIPE.md; then
  for n in $(sh recipe/step.sh list); do sh recipe/step.sh cut "$n" > /dev/null || exit 1; sh recipe/step.sh ok "$n" ok > /dev/null || exit 1; done
elif grep -q "plan one like it" RECIPE.md; then
  sh recipe/step.sh listen > /dev/null || exit 1
  echo '{"reference":{"seconds":12,"hook":"A bold claim","why":"Fast and concrete"},"shots":[{"seconds":5,"shows":"A founder at a desk talking to the camera","says":"Contracts should not take a week.","onscreen":"One day"},{"seconds":4,"shows":"A laptop screen with a signed contract","says":"Ours take a day.","onscreen":""}]}' > plan.json
else
  if grep -q "^# Finish a made video" RECIPE.md; then sh recipe/step.sh join > /dev/null || exit 1; fi
  sh recipe/step.sh listen > /dev/null || exit 1
  if grep -q badfirst in/brief.json && [ ! -f in/fix.txt ]; then
    echo '{"clips":[{"title":"Too long","start":0,"end":99}]}' > plan.json
  else
    echo '{"clips":[{"title":"Light beats camera","hook":"Light first","why":"One clear idea","start":0.4,"end":10.6,"drop":[],"speaker_x":0.42}],"fixes":[{"heard":"skill light","meant":"sky light"}],"notes":""}' > plan.json
  fi
fi
echo '{"type":"result","is_error":false,"result":"DONE","usage":{"input_tokens":120,"output_tokens":30},"total_cost_usd":0.02}'
"#,
    );
    p
}

async fn until(v: &Video, id: &str, want: &[&str]) -> Value {
    for _ in 0..600 {
        let j = v.get(co(), id).await.expect("job");
        let s = j["stage"].as_str().unwrap_or("").to_owned();
        if want.contains(&s.as_str()) {
            return j;
        }
        assert_ne!(s, "failed", "failed: {}", j["error"]);
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("video {id} never reached {want:?}");
}

async fn setup(tag: &str) -> Option<(TempPg, Video, PathBuf)> {
    if cfg!(windows) {
        return None;
    }
    let pg = TempPg::start().await?;
    let db = gtm_db::connect(&pg.url, 4).await.expect("connect");
    sqlx::query("insert into workspaces (id, name) values ($1::uuid, 'Fernway')")
        .bind(co())
        .execute(&db)
        .await
        .expect("workspace");
    // Paid requests are held and counted in this database, as in the app.
    let _ = gtm_engine::executor::Engine::mock(db.clone());
    let dir = std::env::temp_dir().join(format!("gtm-video-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    // A space in the path, as the Mac's "Application Support" has.
    let tools = dir.join("video tools");
    fake_tools(&tools);
    let v = Video {
        db,
        root: dir.join("up loads/video"),
        tools,
        cli: Some((Engine::Claude, fake_cli(&dir))),
        detect: false,
        test_pay: None,
        hear_at: None,
        paid: paid::Gen::from_env(),
        files: gtm_files::Store::from_env(),
    };
    Some((pg, v, dir))
}

#[tokio::test]
async fn talking_head_plan_then_clip_two_reviews() {
    let Some((_pg, v, dir)) = setup("talk").await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    // No AI on this computer: nothing starts, the screen is told what to connect.
    let none = Video {
        cli: None,
        ..v.clone()
    };
    let e = none
        .create(
            co(),
            "p1",
            &json!({ "kind": "talk", "name": "a.mp4", "size": 10 }),
        )
        .await
        .expect_err("refused");
    assert_eq!(e, (409, video::NEED_AI.to_owned()));
    assert_eq!(none.ai().await["ready"], false);

    let big = vec![7u8; video::PART_BYTES as usize];
    let r = v.create(co(), "p1", &json!({ "kind": "talk", "name": "My talk.MP4", "size": big.len() + 5, "brand": { "name": "Fernway", "color": "#E4572E" }, "topic": "badfirst" })).await.expect("create");
    let id = r["id"].as_str().expect("id").to_owned();
    assert_eq!(r["partBytes"], video::PART_BYTES);
    assert!(
        v.create(
            co(),
            "p1",
            &json!({ "kind": "talk", "name": "notes.txt", "size": 10 })
        )
        .await
        .is_err(),
        "not a video"
    );
    // Pieces in order; a repeated piece is ignored; the last one starts the plan.
    assert_eq!(
        v.upload(co(), &id, 0, &big).await.expect("part 0")["done"],
        false
    );
    assert_eq!(
        v.upload(co(), &id, 0, &big).await.expect("again")["received"],
        big.len()
    );
    assert!(
        v.upload(co(), &id, 1, &[1u8; 9]).await.is_err(),
        "too many bytes"
    );
    assert_eq!(
        v.upload(co(), &id, 1, &[1u8; 5]).await.expect("part 1")["done"],
        true
    );
    assert!(
        v.get("00000000-0000-4000-8000-0000000000c2", &id)
            .await
            .is_none(),
        "another company"
    );

    // Review 1: the plan (the first answer was wrong and was sent back once).
    let j = until(&v, &id, &["plan"]).await;
    assert_eq!(j["waiting"], "plan");
    let c = &j["plan"]["clips"][0];
    assert_eq!(c["title"], "Light beats camera");
    assert_eq!(
        c["text"],
        "Good light beats camera. Use a skill light every time."
    );
    assert_eq!(
        j["used"].as_array().map(Vec::len),
        Some(2),
        "two runs: the plan, then its fix"
    );
    let work = v.root.join(co()).join(&id).join("work");
    assert!(work.join("in/fix.txt").is_file());
    assert!(work.join("in/source.mp4").is_file());
    // The CLI was started confined: restricted, one shell command allowed, no other tools.
    let args = std::fs::read_to_string(work.join("tmp/args.txt")).expect("args");
    assert!(
        args.contains("--restricted") && args.contains(cli::STEP_RULE) && args.contains("dontAsk"),
        "{args}"
    );
    assert!(
        v.act(co(), &id, &json!({ "action": "approve_clip", "n": 1 }))
            .await
            .is_err(),
        "no clip yet"
    );

    // The customer edits the hook and approves; the clip is made from fixed instructions.
    let j = v.act(co(), &id, &json!({ "action": "approve_plan", "clips": [{ "hook": "Light beats gear", "keep": true }] })).await.expect("approve");
    assert_eq!(j["stage"], "making");
    let j = until(&v, &id, &["review"]).await;
    assert_eq!(j["waiting"], "clips");
    assert_eq!(j["clips"][0]["state"], "ready");
    assert!(
        j["clips"][0]["video"]
            .as_str()
            .expect("url")
            .starts_with(&format!("/api/video/{id}/file?f=clip-1.mp4"))
    );
    let ass = std::fs::read_to_string(work.join("make/clip-1.ass")).expect("ass");
    assert!(ass.contains("Light beats gear"), "the edited hook");
    assert!(
        ass.contains("sky") && !ass.contains("skill"),
        "the misheard word is corrected"
    );
    assert!(
        ass.contains("&H2E57E4&"),
        "the said word in the brand colour"
    );
    assert_eq!(
        std::fs::read_to_string(work.join("make/clip-1.env")).expect("env"),
        "W=1080\nH=1920\nCX=0.42\n"
    );
    let filter = std::fs::read_to_string(work.join("tmp/filter-1.txt")).expect("filter");
    assert!(
        filter.contains("ass=make/clip-1.ass") && filter.contains("loudnorm"),
        "{filter}"
    );
    // Only finished files are served, by name.
    assert!(v.file(co(), &id, "clip-1.mp4").is_some());
    for bad in [
        "../job.json",
        "clip-1.mp4/../../job.json",
        "recipe/env",
        "clip-1.ass",
    ] {
        assert!(v.file(co(), &id, bad).is_none(), "{bad}");
    }

    // Review 2: the clip.
    let j = v
        .act(co(), &id, &json!({ "action": "approve_clip", "n": 1 }))
        .await
        .expect("approve clip");
    assert_eq!(
        (j["stage"].as_str(), j["waiting"].as_str()),
        (Some("approved"), Some(""))
    );
    let l = v.list(co(), Some("talk")).await;
    assert_eq!(l.len(), 1);
    assert!(v.list(co(), Some("webinar")).await.is_empty());
    // "Ask for a change" plans again with the note.
    v.act(
        co(),
        &id,
        &json!({ "action": "change", "note": "Shorter, start at the tip" }),
    )
    .await
    .expect("change");
    let j = until(&v, &id, &["plan"]).await;
    assert_eq!(j["said"][0], "Shorter, start at the tip");
    let brief: Value =
        serde_json::from_str(&std::fs::read_to_string(work.join("in/brief.json")).expect("brief"))
            .expect("json");
    assert_eq!(brief["asked_to_change"][0], "Shorter, start at the tip");
    assert_eq!(
        v.act(co(), &id, &json!({ "action": "delete" }))
            .await
            .expect("delete")["ok"],
        true
    );
    assert!(v.get(co(), &id).await.is_none());
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn recreate_storyboard_then_shots_on_own_key() {
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};
    let Some((_pg, mut v, dir)) = setup("recreate").await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let fal = MockServer::start().await;
    let u = fal.uri();
    Mock::given(method("POST"))
        .and(path("/bytedance/seedance-2.5/us/text-to-video"))
        .and(header("authorization", "Key fal-test"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({ "status_url": format!("{u}/status"), "response_url": format!("{u}/response") }),
        ))
        .expect(2)
        .mount(&fal)
        .await;
    Mock::given(method("GET"))
        .and(path("/status"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "status": "COMPLETED" })))
        .mount(&fal)
        .await;
    Mock::given(method("GET"))
        .and(path("/response"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "video": { "url": format!("{u}/shot.mp4") } })),
        )
        .mount(&fal)
        .await;
    Mock::given(method("GET"))
        .and(path("/shot.mp4"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![3u8; 4000]))
        .mount(&fal)
        .await;
    v.paid = paid::Gen {
        fal: u.clone(),
        higgsfield: u.clone(),
        eleven: u,
        poll: Duration::from_millis(1),
    };

    let r = v.create(co(), "p1", &json!({ "kind": "recreate", "name": "their-ad.mov", "size": 4, "product": "Contract software for small legal teams" })).await.expect("create");
    let id = r["id"].as_str().expect("id").to_owned();
    v.upload(co(), &id, 0, &[1u8; 4]).await.expect("upload");
    let j = until(&v, &id, &["plan"]).await;
    assert_eq!(j["plan"]["shots"].as_array().map(Vec::len), Some(2));
    // No key: the storyboard stays, nothing is filmed.
    let e = v
        .act(co(), &id, &json!({ "action": "approve_plan" }))
        .await
        .expect_err("refused");
    assert_eq!(e, (409, video::NEED_KEY.to_owned()));
    v.test_pay = Some(("fal".into(), "fal-test".into()));
    v.act(co(), &id, &json!({ "action": "approve_plan", "shots": [{ "says": "Contracts shouldn't take a week." }] })).await.expect("approve");
    // Filmed on their key, joined, captioned: one finished video to review.
    let j = until(&v, &id, &["review"]).await;
    assert_eq!(j["clips"].as_array().map(Vec::len), Some(1));
    let work = v.root.join(co()).join(&id).join("work");
    assert!(work.join("in/piece-01.mp4").is_file() && work.join("in/piece-02.mp4").is_file());
    assert!(
        !work.join("in/source.mov").exists(),
        "the reference isn't kept"
    );
    assert!(work.join("out/clip-1.mp4").is_file());
    // Area-spend review #9: both shots are in the ledger, at their listed price.
    let l = counted(&v).await;
    assert_eq!(l.len(), 2, "{l:?}");
    assert!(l.iter().all(|x| x.0 == "settled" && x.1 > 0.), "{l:?}");
    let _ = std::fs::remove_dir_all(dir);
}

async fn counted(v: &Video) -> Vec<(String, f64)> {
    sqlx::query_as(
        "select status, usd_cost::float8 from ledger where company_id = $1::uuid order by at",
    )
    .bind(co())
    .fetch_all(&v.db)
    .await
    .expect("ledger")
}

/// Area-spend review #9: a presenter video that stopped half way is tried again: the voices and pieces already made
/// aren't bought again.
#[tokio::test]
async fn a_retry_never_buys_a_voice_twice() {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use wiremock::{Mock, MockServer, Request, ResponseTemplate, matchers::any};
    let Some((_pg, mut v, dir)) = setup("voices").await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let s = MockServer::start().await;
    let (u, voices, shots) = (
        s.uri(),
        Arc::new(AtomicUsize::new(0)),
        Arc::new(AtomicUsize::new(0)),
    );
    let (vo, sh, at) = (voices.clone(), shots.clone(), u.clone());
    Mock::given(any())
        .respond_with(move |r: &Request| {
            let p = r.url.path();
            if p.starts_with("/v1/text-to-speech") {
                vo.fetch_add(1, Ordering::SeqCst);
                return ResponseTemplate::new(200).set_body_bytes(vec![1u8; 900]);
            }
            match p {
                "/v1/speech-to-text" => ResponseTemplate::new(200).set_body_json(heard(false)),
                "/status" => ResponseTemplate::new(200).set_body_json(json!({ "status": "COMPLETED" })),
                "/response" => ResponseTemplate::new(200)
                    .set_body_json(json!({ "video": { "url": format!("{at}/shot.mp4") } })),
                "/shot.mp4" => ResponseTemplate::new(200).set_body_bytes(vec![3u8; 4000]),
                // The second shot is refused the first time.
                _ if sh.fetch_add(1, Ordering::SeqCst) == 1 => {
                    ResponseTemplate::new(400).set_body_json(json!({ "detail": "busy" }))
                }
                _ => ResponseTemplate::new(200).set_body_json(
                    json!({ "status_url": format!("{at}/status"), "response_url": format!("{at}/response") }),
                ),
            }
        })
        .mount(&s)
        .await;
    v.paid = paid::Gen {
        fal: u.clone(),
        higgsfield: u.clone(),
        eleven: u.clone(),
        poll: Duration::from_millis(1),
    };
    v.hear_at = Some(u);
    v.test_pay = Some(("fal".into(), "fal-test".into()));
    gtm_connections::keys::secrets::put(
        &v.db,
        co(),
        "key:elevenlabs",
        Some("sk_eleven_0123456789"),
    )
    .await
    .expect("key");
    let still = format!("ads/{}/presenters/still.jpg", co());
    v.files
        .put(&still, &[0xff, 0xd8, 0xff, 1], "image/jpeg")
        .await
        .expect("still");
    let who: String = sqlx::query_scalar("insert into presenters (company_id, name, still_key, source, created_by) values ($1::uuid, 'Sam', $2, 'made', 'me@x.co') returning id::text")
        .bind(co())
        .bind(&still)
        .fetch_one(&v.db)
        .await
        .expect("presenter");
    let one = "Contracts should never take your team a whole week to read and sign again and again this quarter.";
    let two = "Now every legal team can read, change and sign the same contract in one short day with us instead.";
    let r = v
        .create(
            co(),
            "p1",
            &json!({ "kind": "presenter", "presenter": who, "script": format!("{one} {two}") }),
        )
        .await
        .expect("create");
    let id = r["id"].as_str().expect("id").to_owned();
    failed(&v, &id).await;
    assert_eq!(voices.load(Ordering::SeqCst), 2, "one voice a piece");
    v.act(co(), &id, &json!({ "action": "retry" }))
        .await
        .expect("retry");
    for _ in 0..400 {
        if shots.load(Ordering::SeqCst) >= 3 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(shots.load(Ordering::SeqCst), 3, "only the missing shot");
    assert_eq!(voices.load(Ordering::SeqCst), 2, "no voice bought twice");
    let _ = until(&v, &id, &["review"]).await;
    let _ = std::fs::remove_dir_all(
        std::env::current_dir()
            .expect("cwd")
            .join(".uploads/ads")
            .join(co()),
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn made_up_presenter_on_own_fal_key() {
    use wiremock::matchers::{body_partial_json, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};
    let Some((_pg, mut v, dir)) = setup("made").await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    // A real picture as the stand-in answers (a plain 64×96 JPEG).
    let mut jpg = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(64, 96, image::Rgb([200, 180, 160]))
        .write_to(&mut jpg, image::ImageFormat::Jpeg)
        .expect("jpeg");
    let fal = MockServer::start().await;
    let u = fal.uri();
    Mock::given(method("POST"))
        .and(path("/openai/gpt-image-2.5/sunburst/text-to-image"))
        .and(header("authorization", "Key fal-test"))
        .and(body_partial_json(
            json!({ "image_size": { "width": 1024, "height": 1536 }, "quality": "medium" }),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({ "status_url": format!("{u}/status"), "response_url": format!("{u}/response") }),
        ))
        .expect(1)
        .mount(&fal)
        .await;
    Mock::given(method("GET"))
        .and(path("/status"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "status": "COMPLETED" })))
        .mount(&fal)
        .await;
    Mock::given(method("GET"))
        .and(path("/response"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "images": [{ "url": format!("{u}/photo.jpg") }] })),
        )
        .mount(&fal)
        .await;
    Mock::given(method("GET"))
        .and(path("/photo.jpg"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(jpg.into_inner()))
        .mount(&fal)
        .await;
    v.paid = paid::Gen {
        fal: u.clone(),
        higgsfield: u.clone(),
        eleven: u,
        poll: Duration::from_millis(1),
    };
    // Too short a persona, then no key: nothing is made.
    let e = v
        .make_presenter(co(), "me@x.co", "a man", "", "")
        .await
        .expect_err("short");
    assert_eq!(e.0, 400);
    let e = v
        .make_presenter(co(), "me@x.co", "a finance manager in her 40s", "", "")
        .await
        .expect_err("no key");
    assert_eq!(e, (409, video::NEED_KEY.to_owned()));
    v.test_pay = Some(("fal".into(), "fal-test".into()));
    let p = v
        .make_presenter(co(), "me@x.co", "a finance manager in her 40s", "", "")
        .await
        .expect("made");
    assert_eq!(p["source"], "made");
    assert_eq!(p["name"], "a finance manager in");
    let id = p["id"].as_str().expect("id");
    let key = p["still_key"].as_str().expect("key");
    assert_eq!(key, format!("ads/{}/presenters/{id}.jpg", co()));
    let photo = v.files.read(key).await.expect("photo kept");
    assert!(photo.starts_with(&[0xff, 0xd8, 0xff]));
    let row: (String, Option<String>, String) = sqlx::query_as(
        "select source, persona, created_by from presenters where id::text = $1 and company_id::text = $2",
    )
    .bind(id)
    .bind(co())
    .fetch_one(&v.db)
    .await
    .expect("row");
    assert_eq!(
        row,
        (
            "made".into(),
            Some("a finance manager in her 40s".into()),
            "me@x.co".into()
        )
    );
    // Their key refused: said in plain words, nothing saved.
    let bad = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({ "detail": "bad key" })))
        .mount(&bad)
        .await;
    v.paid.fal = bad.uri();
    let e = v
        .make_presenter(co(), "me@x.co", "a founder in his 30s", "a garage", "Sam")
        .await
        .expect_err("refused");
    assert_eq!(e.1, "Your fal key was refused");
    let n: i64 = sqlx::query_scalar("select count(*) from presenters")
        .fetch_one(&v.db)
        .await
        .expect("count");
    assert_eq!(n, 1);
    // The photo went to the local file store (this crate's .uploads); the test company's folder goes again.
    let _ = std::fs::remove_dir_all(
        std::env::current_dir()
            .expect("cwd")
            .join(".uploads/ads")
            .join(co()),
    );
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn plan_checks_cuts_and_captions() {
    let words = plan::read_words(
        "0.50\t0.80\tGood\n1.50\t1.80\tlight\n2.50\t2.80\tbeats\n3.50\t4.00\tcamera.\n5.00\t5.30\tUse\n6.00\t6.30\ta\n7.00\t7.30\tskill\n8.00\t8.30\tlight\n9.00\t9.30\tevery\n10.00\t10.50\ttime.\n",
    );
    assert_eq!(words.len(), 10);
    let lim = plan::Limits {
        kind: "talk".into(),
        clip_secs: (30.0, 60.0),
        max_clips: 1,
    };
    let bad = |v: Value| plan::check_plan(&v, &words, &lim).expect_err("refused");
    assert!(bad(json!({})).contains("clips"));
    assert!(
        bad(json!({ "clips": [{ "title": "x", "start": 0, "end": 99 }] }))
            .contains("inside the recording")
    );
    assert!(bad(json!({ "clips": [{ "start": 0, "end": 9 }] })).contains("title"));
    assert!(bad(json!({ "clips": [{ "title": "a", "start": 0, "end": 9 }, { "title": "b", "start": 0, "end": 9 }] })).contains("at most 1"));
    let p = plan::check_plan(&json!({ "clips": [{ "title": " A\ttitle ", "hook": "x".repeat(90), "start": 0.4, "end": 10.6, "drop": [[4.5, 6.6]], "speaker_x": 7 }] }), &words, &lim).expect("ok");
    let c = &p["clips"][0];
    assert_eq!(
        (c["title"].as_str(), c["speaker_x"].as_f64()),
        (Some("A title"), Some(1.0))
    );
    assert_eq!(c["hook"].as_str().map(str::len), Some(48));
    assert_eq!(
        c["text"],
        "Good light beats camera. skill light every time."
    );
    // Tight closes every pause; natural keeps a breath. Dropped words are never inside a kept piece.
    let tight = plan::segments(c, &words, "tight");
    assert!(
        tight.len() >= 2 && tight.windows(2).all(|w| w[0].e <= w[1].s),
        "{tight:?}"
    );
    assert!(
        tight.iter().all(|s| !(s.s < 5.1 && s.e > 5.1)),
        "the dropped word is out: {tight:?}"
    );
    assert_eq!(tight[0].zoom, 1.0);
    assert_eq!(tight[1].zoom, 1.06);
    let webinar = plan::Limits {
        kind: "webinar".into(),
        clip_secs: (30.0, 60.0),
        max_clips: 12,
    };
    assert!(
        plan::check_plan(
            &json!({ "clips": [{ "title": "a", "start": 0.4, "end": 10.6 }] }),
            &words,
            &webinar
        )
        .expect_err("refused")
        .contains("asked for 30 to 60")
    );
    // Captions: on the clip's own clock, corrected, never past the end; text can't carry ASS codes.
    let timed = plan::timed_words(
        c,
        &words,
        &tight,
        &json!([{ "heard": "Skill light", "meant": "sky light" }]),
    );
    assert!(timed.iter().any(|w| w.w == "sky") && timed.windows(2).all(|w| w[0].s <= w[1].s));
    let total: f64 = tight.iter().map(|s| s.e - s.s).sum();
    assert!(timed.iter().all(|w| w.e <= total + 0.01));
    let ass = plan::captions_ass(&timed, "Hi {\\b1}there", "#000000", "9:16", true, total);
    assert!(
        ass.contains("PlayResX: 1080") && ass.contains("Hi b1there") && !ass.contains("{\\b1}")
    );
    assert!(
        ass.contains("&H0AD6FF&"),
        "a brand colour too dark to read gives way to yellow"
    );
    assert!(!plan::captions_ass(&timed, "", "", "1:1", false, total).contains("Dialogue"));
    assert_eq!(
        plan::pieces_of("One two three. Four five six! Seven?", 4),
        ["One two three.", "Four five six! Seven?"]
    );
    assert!(
        (plan::word_score("Good light beats camera", "good light beat camera") - 0.75).abs() < 1e-9
    );
    assert!(plan::check_board(&json!({ "shots": [{ "shows": "short" }] })).is_err());
}

#[test]
fn the_cli_is_confined_and_tools_are_pinned() {
    let (work, tools) = (Path::new("/w/job"), Path::new("/t"));
    let a = cli::args(
        Engine::Claude,
        work,
        tools,
        true,
        Path::new("/w/job/tmp/last"),
    );
    let allowed: Vec<&String> = a
        .iter()
        .skip_while(|x| *x != "--allowedTools")
        .skip(1)
        .take_while(|x| !x.starts_with("--"))
        .collect();
    assert_eq!(
        allowed,
        [
            "Bash(sh recipe/step.sh:*)",
            "Read",
            "Write",
            "Edit",
            "Glob",
            "Grep"
        ]
    );
    assert!(
        a.contains(&"--restricted".to_owned())
            && a.contains(&"--strict-mcp-config".to_owned())
            && a.contains(&"--no-session-persistence".to_owned())
    );
    assert!(
        !a.iter()
            .any(|x| x.contains("dangerously") || x == "bypassPermissions" || x == "--add-dir")
    );
    // Codex: its own sandbox on the job folder; the internet only while the tools are still to be fetched.
    let c = cli::args(
        Engine::Codex,
        work,
        tools,
        false,
        Path::new("/w/job/tmp/last"),
    );
    assert!(
        c.windows(2)
            .any(|w| w[0] == "-s" && w[1] == "workspace-write")
    );
    assert!(c.contains(&"sandbox_workspace_write.network_access=false".to_owned()));
    assert!(c.windows(2).any(|w| w[0] == "-C" && w[1] == "/w/job"));
    assert!(
        cli::args(Engine::Codex, work, tools, true, Path::new("/x"))
            .contains(&"sandbox_workspace_write.network_access=true".to_owned())
    );
    assert!(!c.iter().any(|x| x.contains("dangerously")));
    // Every tool comes from a pinned https address with a full sha256, for both Macs and Windows.
    let pins = video::pinned();
    for plat in ["darwin-arm64", "darwin-x64", "win-x64"] {
        assert_eq!(pins.iter().filter(|p| p.0 == plat).count(), 3, "{plat}");
    }
    for (_, name, url, sum) in &pins {
        assert!(url.starts_with("https://github.com/"), "{name}");
        assert!(
            sum.len() == 64 && sum.chars().all(|c| c.is_ascii_hexdigit()),
            "{name}"
        );
    }
    assert!(
        cli::failure(Engine::Claude, "Invalid API key · Please run /login").contains("signed out")
    );
    assert!(cli::failure(Engine::Codex, "exit 1").contains("Codex stopped"));
}

/// The stand-in speech services' answer for the recording: ElevenLabs words (with the spacing and a sound tag it also
/// sends), or OpenAI's.
fn heard(openai: bool) -> Value {
    let w = [
        ("Great", 0.5, 0.8),
        ("light", 1.5, 1.8),
        ("beats", 2.5, 2.8),
        ("camera.", 3.5, 3.95),
        ("Use", 5.0, 5.3),
        ("a", 6.0, 6.3),
        ("skill", 7.0, 7.3),
        ("light", 8.0, 8.3),
        ("every", 9.0, 9.3),
        ("time.", 10.0, 10.4),
    ];
    if openai {
        return json!({ "task": "transcribe", "text": "x", "words": w.iter().map(|(t, s, e)| json!({ "word": t.trim_end_matches('.'), "start": s, "end": e })).collect::<Vec<_>>() });
    }
    let mut out =
        vec![json!({ "text": "(music)", "start": 0.0, "end": 0.4, "type": "audio_event" })];
    for (t, s, e) in w {
        out.push(json!({ "text": t, "start": s, "end": e, "type": "word", "speaker_id": "speaker_0", "logprob": -0.05 }));
        out.push(json!({ "text": " ", "start": e, "end": e, "type": "spacing" }));
    }
    json!({ "language_code": "en", "text": "Great light, beats camera.", "words": out })
}

async fn upload_talk(v: &Video) -> String {
    let r = v
        .create(
            co(),
            "p1",
            &json!({ "kind": "talk", "name": "talk.mp4", "size": 5 }),
        )
        .await
        .expect("create");
    let id = r["id"].as_str().expect("id").to_owned();
    v.upload(co(), &id, 0, &[1u8; 5]).await.expect("upload");
    id
}
async fn failed(v: &Video, id: &str) -> Value {
    for _ in 0..600 {
        let j = v.get(co(), id).await.expect("job");
        if j["stage"] == "failed" {
            return j;
        }
        assert_ne!(j["stage"], "plan", "should have stopped");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("video {id} never stopped");
}
/// No file in the job's folder holds the key.
fn nowhere(dir: &Path, key: &str) {
    for e in std::fs::read_dir(dir).expect("dir").flatten() {
        let p = e.path();
        if p.is_dir() {
            nowhere(&p, key);
        } else {
            let b = std::fs::read(&p).unwrap_or_default();
            assert!(
                !String::from_utf8_lossy(&b).contains(key),
                "the key is in {}",
                p.display()
            );
        }
    }
}

#[tokio::test]
async fn own_speech_key_listens_instead_of_the_local_tool() {
    use gtm_connections::keys::secrets;
    use wiremock::matchers::{body_string_contains, header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};
    let Some((_pg, mut v, dir)) = setup("hear").await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let svc = MockServer::start().await;
    v.hear_at = Some(svc.uri());
    // Without the local speech tool: only the company's own service can hear the recording.
    let plat = std::fs::read_dir(&v.tools)
        .expect("tools")
        .flatten()
        .find(|e| e.path().join("speech").is_file())
        .expect("speech stand-in")
        .path();
    std::fs::remove_file(plat.join("speech")).expect("rm speech");

    // ElevenLabs Scribe: word times, the spacing and sound tags left out.
    let eleven = "sk_eleven_0123456789abcdef";
    secrets::put(&v.db, co(), "key:elevenlabs", Some(eleven))
        .await
        .expect("save");
    assert_eq!(
        video::hear_keys(&v.db, co()).await,
        json!({ "elevenlabs": { "last4": "cdef" }, "openai": null })
    );
    Mock::given(method("POST"))
        .and(path("/v1/speech-to-text"))
        .and(header("xi-api-key", eleven))
        .and(body_string_contains("scribe_v2"))
        .and(body_string_contains("timestamps_granularity"))
        .respond_with(ResponseTemplate::new(200).set_body_json(heard(false)))
        .expect(1)
        .mount(&svc)
        .await;
    let id = upload_talk(&v).await;
    let j = until(&v, &id, &["plan"]).await;
    assert_eq!(
        j["plan"]["clips"][0]["text"],
        "Great light beats camera. Use a skill light every time."
    );
    let work = v.root.join(co()).join(&id).join("work");
    let words = std::fs::read_to_string(work.join("words.tsv")).expect("words");
    assert!(
        words.starts_with("0.50\t0.80\tGreat\n1.50\t1.80\tlight\n"),
        "{words}"
    );
    assert_eq!(words.lines().count(), 10, "{words}");
    nowhere(&dir, eleven);
    // Heard for 12 seconds on their key: counted.
    let l = counted(&v).await;
    assert_eq!(l.len(), 1, "{l:?}");
    assert!(l[0].0 == "settled" && l[0].1 > 0. && l[0].1 < 0.01, "{l:?}");
    svc.verify().await;
    svc.reset().await;

    // OpenAI when that's the key saved: the same words.tsv.
    secrets::put(&v.db, co(), "key:elevenlabs", None)
        .await
        .expect("rm");
    let openai = concat!("sk", "-proj-OPENAI_0123456789");
    secrets::put(&v.db, co(), "key:openai", Some(openai))
        .await
        .expect("save");
    Mock::given(method("POST"))
        .and(path("/v1/audio/transcriptions"))
        .and(header("authorization", format!("Bearer {openai}").as_str()))
        .and(body_string_contains("whisper-1"))
        .and(body_string_contains("timestamp_granularities[]"))
        .respond_with(ResponseTemplate::new(200).set_body_json(heard(true)))
        .expect(1)
        .mount(&svc)
        .await;
    let id = upload_talk(&v).await;
    until(&v, &id, &["plan"]).await;
    let work = v.root.join(co()).join(&id).join("work");
    let words = std::fs::read_to_string(work.join("words.tsv")).expect("words");
    assert!(words.starts_with("0.50\t0.80\tGreat\n"), "{words}");
    assert!(
        std::fs::read_to_string(work.join("transcript.txt"))
            .expect("transcript")
            .contains("Great light beats camera Use a skill light every time"),
    );
    nowhere(&dir, openai);
    svc.verify().await;
    svc.reset().await;

    // Out of credit: the job stops with the plain words, not a second try.
    Mock::given(method("POST"))
        .and(path("/v1/audio/transcriptions"))
        .respond_with(ResponseTemplate::new(429).set_body_json(json!({ "error": { "message": "You exceeded your current quota, please check your plan and billing details.", "type": "insufficient_quota", "code": "insufficient_quota" } })))
        // curl tries a busy answer again twice
        .expect(1..=3)
        .mount(&svc)
        .await;
    let id = upload_talk(&v).await;
    let j = failed(&v, &id).await;
    assert_eq!(
        j["error"],
        "Your OpenAI account is out of credit · add credit there, then try again"
    );
    svc.verify().await;
    svc.reset().await;
    // A refused key says so.
    Mock::given(method("POST"))
        .and(path("/v1/audio/transcriptions"))
        .respond_with(ResponseTemplate::new(401).set_body_json(
            json!({ "error": { "message": "Incorrect API key provided", "code": "invalid_api_key" } }),
        ))
        .mount(&svc)
        .await;
    let id = upload_talk(&v).await;
    let j = failed(&v, &id).await;
    assert_eq!(
        j["error"],
        "OpenAI didn't accept your key · add it again in Creatives › Who pays"
    );
    nowhere(&dir, openai);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn speech_keys_are_checked_for_free() {
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};
    let svc = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .and(header("authorization", "Bearer sk-good-0123456789"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": [] })))
        .mount(&svc)
        .await;
    Mock::given(method("GET"))
        .and(path("/v1/models"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&svc)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/speech-to-text"))
        .and(header("xi-api-key", "sk_good_0123456789"))
        .respond_with(
            ResponseTemplate::new(422).set_body_json(json!({ "detail": "file is required" })),
        )
        .mount(&svc)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/speech-to-text"))
        .and(header("xi-api-key", "sk_broke_0123456789"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({ "detail": { "status": "quota_exceeded", "message": "This request exceeds your quota" } })))
        .mount(&svc)
        .await;
    let at = Some(svc.uri());
    let at = at.as_deref();
    assert!(
        video::check_hear_key("openai", "sk-good-0123456789", at)
            .await
            .is_ok()
    );
    assert_eq!(
        video::check_hear_key("openai", "sk-bad-0123456789", at).await,
        Err("OpenAI didn't accept that key".into())
    );
    assert!(
        video::check_hear_key("elevenlabs", "sk_good_0123456789", at)
            .await
            .is_ok()
    );
    assert_eq!(
        video::check_hear_key("elevenlabs", "sk_broke_0123456789", at).await,
        Err("Your ElevenLabs account is out of credit · add credit there, then try again".into())
    );
}

/// #1: a presenter video interrupted while a shot is being made (here: the shot takes longer than the wait,
/// and the person tries again). Each piece's speech is bought once, a finished shot needs no speech, and the shot
/// still being made is waited for, not paid for again.
#[tokio::test]
async fn recovery_presenter_speech_and_shots_are_never_bought_twice() {
    presenter_video_cut_off("retry").await;
}
#[tokio::test]
async fn recovery_a_video_carries_on_after_a_night_closed() {
    presenter_video_cut_off("10 hours").await;
}
#[tokio::test]
async fn recovery_a_video_carries_on_after_three_days_closed() {
    presenter_video_cut_off("3 days").await;
}
/// Three days later the provider no longer has the shot: it says so with the price, and only a person's "Try again"
/// buys it again.
#[tokio::test]
async fn recovery_a_shot_the_provider_no_longer_has_is_asked_about() {
    presenter_video_cut_off("gone").await;
}
async fn presenter_video_cut_off(how: &str) {
    use gtm_connections::keys::secrets;
    use wiremock::matchers::{method, path, path_regex};
    use wiremock::{Mock, MockServer, ResponseTemplate};
    let Some((_pg, mut v, dir)) = setup(&format!("speech-{}", how.replace(' ', "-"))).await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    secrets::put(
        &v.db,
        co(),
        "key:elevenlabs",
        Some("sk_eleven_0123456789abcdef"),
    )
    .await
    .expect("save");
    let mut jpg = std::io::Cursor::new(Vec::new());
    image::RgbImage::from_pixel(64, 96, image::Rgb([200, 180, 160]))
        .write_to(&mut jpg, image::ImageFormat::Jpeg)
        .expect("jpeg");
    let still = format!("ads/{}/presenters/recovery-test.jpg", co());
    v.files
        .put(&still, &jpg.into_inner(), "image/jpeg")
        .await
        .expect("still");
    let presenter: String = sqlx::query_scalar(
        "insert into presenters (company_id, name, still_key, source) values ($1::uuid, 'Sam', $2, 'made') returning id::text",
    )
    .bind(co())
    .bind(&still)
    .fetch_one(&v.db)
    .await
    .expect("presenter");

    let svc = MockServer::start().await;
    let u = svc.uri();
    Mock::given(method("POST"))
        .and(path_regex("^/v1/text-to-speech/.*"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![7u8; 2000]))
        .mount(&svc)
        .await;
    Mock::given(method("POST"))
        .and(path("/v1/speech-to-text"))
        .respond_with(ResponseTemplate::new(200).set_body_json(heard(false)))
        .mount(&svc)
        .await;
    // Shot 1 is made at once; shot 2 is still being made after the first wait; a third request would be made at once.
    for n in 1..=3 {
        Mock::given(method("POST"))
            .and(path("/bytedance/seedance-2.5/us/reference-to-video"))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                json!({ "status_url": format!("{u}/s{n}"), "response_url": format!("{u}/response") }),
            ))
            .up_to_n_times(1)
            .mount(&svc)
            .await;
    }
    Mock::given(method("GET"))
        .and(path("/s2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "status": "IN_PROGRESS" })))
        .up_to_n_times(120)
        .mount(&svc)
        .await;
    if how == "gone" {
        Mock::given(method("GET"))
            .and(path("/s2"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&svc)
            .await;
    }
    for p in ["/s1", "/s2", "/s3"] {
        Mock::given(method("GET"))
            .and(path(p))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(json!({ "status": "COMPLETED" })),
            )
            .mount(&svc)
            .await;
    }
    Mock::given(method("GET"))
        .and(path("/response"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "video": { "url": format!("{u}/shot.mp4") } })),
        )
        .mount(&svc)
        .await;
    Mock::given(method("GET"))
        .and(path("/shot.mp4"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![3u8; 4000]))
        .mount(&svc)
        .await;
    v.paid = paid::Gen {
        fal: u.clone(),
        higgsfield: u.clone(),
        eleven: u,
        poll: Duration::from_millis(1),
    };
    v.hear_at = Some(svc.uri());
    v.test_pay = Some(("fal".into(), "fal-test".into()));
    let script = "Contracts should not take a week to sign. Most teams lose days chasing the last signature by email. \
                  Ours take a day because every reminder goes out on its own. Try it on your next renewal and see.";
    let r = v
        .create(
            co(),
            "p1",
            &json!({ "kind": "presenter", "script": script, "presenter": presenter }),
        )
        .await
        .expect("create");
    let id = r["id"].as_str().expect("id").to_owned();
    let j = until(&v, &id, &["failed"]).await;
    assert_eq!(j["error"], "fal took too long", "{j}");
    if how != "retry" {
        // Closed in the middle of the shots: the saved job is all that's left, and the worker carries it on.
        let away = if how == "gone" { "3 days" } else { how };
        sqlx::query("insert into durable_jobs (id, kind, owner, input, beat, started_at) values ('closed-' || $1, 'video', $1, $2, now() - $3::text::interval, now() - $3::text::interval)")
            .bind(co())
            .bind(json!({ "job": id, "phase": "shoot" }))
            .bind(away)
            .execute(&v.db)
            .await
            .expect("saved job");
        {
            // One runner per kind in a process, and each test here has its own database: one resumes at a time.
            static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
            let _one = ONE.lock().await;
            gtm_areas::durable::define("video", gtm_areas::video::runner(v.clone()));
            assert_eq!(gtm_areas::durable::resume(&v.db).await.expect("resume"), 1);
        }
        let (mut state, mut error) = (String::new(), None);
        for _ in 0..600 {
            let row = gtm_areas::durable::get(&v.db, "video", &format!("closed-{}", co()), co())
                .await
                .expect("row");
            (state, error) = (row.state, row.error);
            if state != "running" {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let want = if how == "gone" { "failed" } else { "done" };
        assert_eq!(state, want, "{error:?}");
    }
    if how == "gone" {
        let j = v.get(co(), &id).await.expect("job");
        let e = j["error"].as_str().unwrap_or("");
        assert!(
            e.contains("no longer has") && e.contains("costs about $"),
            "{e}"
        );
        let n = svc.received_requests().await.expect("requests");
        let n = n
            .iter()
            .filter(|r| r.method.as_str() == "POST" && r.url.path().contains("seedance"))
            .count();
        assert_eq!(n, 2, "never bought again by itself");
    }
    if how == "gone" || how == "retry" {
        v.act(co(), &id, &json!({ "action": "retry" }))
            .await
            .expect("retry");
    }
    until(&v, &id, &["review", "failed"]).await;
    let got = svc.received_requests().await.expect("requests");
    let speech = got
        .iter()
        .filter(|r| r.url.path().starts_with("/v1/text-to-speech/"))
        .count();
    let starts = got
        .iter()
        .filter(|r| r.method.as_str() == "POST" && r.url.path().contains("seedance"))
        .count();
    assert_eq!(
        speech, 2,
        "speech bought again on the retry ({speech} times for 2 pieces)"
    );
    assert_eq!(
        starts,
        if how == "gone" { 3 } else { 2 },
        "a shot already started was paid for again ({starts} starts for 2 shots)"
    );
    let _ = std::fs::remove_dir_all(dir);
}
