//! A test run: a scheduled post goes out as whoever it was approved for, and
//! pictures sent along to a picture or video model reach it from a person's own computer (local storage) too.
use gtm_areas::ads::engine::{Ads, Live};
use gtm_areas::infographics::maker::{Maker, Meter, Own};
use gtm_areas::social::{Social, publish as P};
use gtm_areas::write::BoxFut;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use wiremock::matchers::{method, path, path_regex};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

async fn world() -> Option<(gtm_db::testing::TempPg, sqlx::PgPool, String)> {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Fernway') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    Some((pg, db, co))
}

/// LinkedIn that takes everything and remembers who each post went out as.
#[derive(Default, Clone)]
struct Fake(Arc<Mutex<Vec<String>>>);
impl P::LinkedIn for Fake {
    fn execute<'a>(&'a self, _: &'a str, a: Value) -> BoxFut<'a, Result<Value, String>> {
        self.0
            .lock()
            .expect("lock")
            .push(a["author"].as_str().unwrap_or("").to_owned());
        Box::pin(async { Ok(json!({ "id": "urn:li:share:1" })) })
    }
    fn upload_image<'a>(
        &'a self,
        _: Vec<u8>,
        _: String,
        _: String,
        _: String,
    ) -> BoxFut<'a, Result<Value, String>> {
        Box::pin(async { Ok(json!({ "id": "urn:li:image:1" })) })
    }
}
impl P::LinkedInFor for Fake {
    fn client(&self, _: &str, _: &P::LiConn) -> Arc<dyn P::LinkedIn> {
        Arc::new(self.clone())
    }
}

const SAM: &str = "urn:li:person:Sam";
const ACME: &str = "urn:li:organization:1";
const BETA: &str = "urn:li:organization:2";

/// Changing Post as moves no post already scheduled, also one scheduled before each post kept its author.
#[tokio::test]
async fn a_scheduled_post_goes_out_as_who_it_was_approved_for() {
    let Some((_pg, db, co)) = world().await else {
        return;
    };
    let li = Fake::default();
    let s = Social {
        linkedin: Arc::new(li.clone()),
        ..Social::from_env(db.clone())
    };
    let connect = |pages: Value| {
        let (db, co) = (db.clone(), co.clone());
        async move {
            sqlx::query("insert into connections (company_id, tool_key, provider, account_id, status, account_info) values ($1::uuid, 'linkedin', 'composio', 'ca_1', 'active', $2)
                         on conflict (company_id, tool_key) do update set account_info = excluded.account_info")
                .bind(&co)
                .bind(json!({ "urn": SAM, "name": "Sam Rivera", "pages": pages }))
                .execute(&db)
                .await
                .expect("conn");
        }
    };
    let both = json!([{ "urn": ACME, "name": "Acme" }, { "urn": BETA, "name": "Beta" }]);
    connect(both.clone()).await;
    let conns = gtm_areas::connections::Conns::new(db.clone(), "http://127.0.0.1:9", "http://x");
    let post_as = |urn: &'static str| {
        let (conns, co) = (&conns, &co);
        async move {
            assert!(
                gtm_areas::connections::linkedin::set_post_as(conns, co, urn)
                    .await
                    .expect("set")
            );
        }
    };
    let schedule = |posts: Value| {
        let (db, co) = (db.clone(), co.clone());
        async move {
            sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'gtm', $2) on conflict (company_id, key) do update set doc = excluded.doc")
                .bind(&co)
                .bind(json!({ "social": { "posts": posts } }))
                .execute(&db)
                .await
                .expect("doc");
        }
    };
    let slot = (chrono::Utc::now() - chrono::Duration::minutes(1))
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string();
    let post = |id: &str, post_as: Value| {
        let mut p = json!({ "id": id, "state": "scheduled", "slot": slot, "account": "profile", "kind": "text", "text": format!("Hello {id}"), "log": [] });
        if !post_as.is_null() {
            p["postAs"] = post_as;
        }
        p
    };
    let sent = || std::mem::take(&mut *li.0.lock().expect("lock"));
    let go = || async {
        P::publish_due(&s, &co, chrono::Utc::now())
            .await
            .expect("publish")
    };

    // Scheduled while Post as was Acme, before posts kept their author. Then Post as changes to Beta.
    post_as(ACME).await;
    schedule(json!([post("old", Value::Null)])).await;
    post_as(BETA).await;
    assert!(go().await[0].ok);
    assert_eq!(sent(), [ACME], "it went out as the one it was approved for");

    // A new post follows the new choice; one approved for the person stays the person's.
    schedule(json!([
        post("new", Value::Null),
        post("mine", json!({ "urn": SAM, "name": "Sam Rivera" }))
    ]))
    .await;
    go().await;
    assert_eq!(sent(), [BETA, SAM]);

    // The page it was approved for isn't connected any more: never sent as anyone else, and it says what to do.
    connect(json!([{ "urn": BETA, "name": "Beta" }])).await;
    let acme = json!({ "urn": ACME, "name": "Acme" });
    schedule(json!([post("gone", acme.clone())])).await;
    let o = go().await.remove(0);
    assert!(!o.ok && sent().is_empty(), "{o:?}");
    assert!(
        o.reason.contains("as Acme")
            && o.reason.contains("reconnect")
            && o.reason.contains("choose"),
        "{}",
        o.reason
    );
    let doc: Value =
        sqlx::query_scalar("select doc from company_state where company_id = $1 and key = 'gtm'")
            .bind(&co)
            .fetch_one(&db)
            .await
            .expect("doc");
    let p = &doc["social"]["posts"][0];
    assert_eq!((&p["state"], &p["postAs"]), (&json!("review"), &acme));

    // The worker's minute writes it down once for older posts; later changes leave it.
    connect(both).await;
    schedule(json!([post("minute", Value::Null)])).await;
    let author = || async {
        sqlx::query_scalar::<_, Value>(
            "select doc #> '{social,posts,0,postAs}' from company_state where company_id = $1 and key = 'gtm'",
        )
        .bind(&co)
        .fetch_one(&db)
        .await
        .expect("author")
    };
    P::keep_all_authors(&db).await.expect("minute");
    assert_eq!(author().await, json!({ "urn": BETA, "name": "Beta" }));
    post_as(ACME).await;
    P::keep_all_authors(&db).await.expect("minute");
    assert_eq!(author().await["urn"], BETA);
}

fn png(w: u32, h: u32) -> Vec<u8> {
    let mut out = std::io::Cursor::new(vec![]);
    image::RgbImage::from_pixel(w, h, image::Rgb([20, 90, 200]))
        .write_to(&mut out, image::ImageFormat::Png)
        .expect("png");
    out.into_inner()
}

/// One server standing in for the gateway, fal and Higgsfield, each strict about what it documents: the wallet's model
/// and Higgsfield refuse `data:` addresses.
async fn providers() -> MockServer {
    let s = MockServer::start().await;
    let u = s.uri();
    let links_only = |r: &Request| String::from_utf8_lossy(&r.body).contains("data:image");
    Mock::given(method("POST"))
        .and(path("/media"))
        .respond_with({
            let u = u.clone();
            move |r: &Request| {
                assert_eq!(r.headers["x-treg-token"], "wallet");
                let n = r.body.len();
                ResponseTemplate::new(201)
                    .set_body_json(json!({ "url": format!("{u}/hosted/{n}") }))
            }
        })
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path_regex("^/call/reapi.image-gen"))
        .respond_with(move |r: &Request| {
            if links_only(r) {
                return ResponseTemplate::new(400).set_body_json(json!({ "error": "links only" }));
            }
            ResponseTemplate::new(200).set_body_json(json!({ "id": "t1" }))
        })
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/call/reapi.tasks.get"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({ "status": "completed", "output": { "image_urls": [format!("{u}/out.png")] } }),
        ))
        .mount(&s)
        .await;
    Mock::given(method("POST")).and(path("/files/generate-upload-url")).respond_with(ResponseTemplate::new(200).set_body_json(json!({ "public_url": format!("{u}/public/1"), "upload_url": format!("{u}/put/1"), "upload_headers": { "x-signed": "yes" } }))).mount(&s).await;
    Mock::given(method("PUT"))
        .and(path("/put/1"))
        .respond_with(ResponseTemplate::new(200))
        .mount(&s)
        .await;
    let queued =
        json!({ "status_url": format!("{u}/q/status"), "response_url": format!("{u}/q/result") });
    Mock::given(method("POST"))
        .and(path_regex("^/(xai|minimax)/"))
        .respond_with({
            // Higgsfield says "completed" in lower case, with the result on the status itself.
            let queued = json!({ "status_url": format!("{u}/q/result") });
            move |r: &Request| {
                if links_only(r) {
                    return ResponseTemplate::new(422)
                        .set_body_json(json!({ "detail": "links only" }));
                }
                ResponseTemplate::new(200).set_body_json(queued.clone())
            }
        })
        .mount(&s)
        .await;
    Mock::given(method("POST"))
        .and(path_regex("^/openai/.*/edit$"))
        .respond_with(ResponseTemplate::new(200).set_body_json(queued))
        .mount(&s)
        .await;
    let done = json!({ "images": [{ "url": format!("{u}/out.png") }], "video": { "url": format!("{u}/out.png") } });
    let mut finished = done.clone();
    finished["status"] = json!("completed");
    for (p, b) in [
        (
            "/q/status",
            json!({ "status": "COMPLETED", "images": done["images"], "video": done["video"] }),
        ),
        ("/q/result", finished),
    ] {
        Mock::given(method("GET"))
            .and(path(p))
            .respond_with(ResponseTemplate::new(200).set_body_json(b))
            .mount(&s)
            .await;
    }
    Mock::given(method("GET"))
        .and(path("/out.png"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(png(1024, 1536)))
        .mount(&s)
        .await;
    s
}
async fn asked(s: &MockServer, part: &str) -> Vec<Value> {
    s.received_requests()
        .await
        .expect("requests")
        .iter()
        .filter(|r| r.method.as_str() == "POST" && r.url.path().contains(part))
        .map(|r| serde_json::from_slice(&r.body).unwrap_or(Value::Null))
        .collect()
}
fn wallet(s: &MockServer) -> gtm_providers::Providers {
    gtm_providers::Providers::new(
        gtm_providers::Mode::Live,
        s.uri(),
        Some("wallet".into()),
        Default::default(),
    )
    .expect("providers")
}
fn local() -> gtm_files::Store {
    gtm_files::Store {
        r2: None,
        local: std::env::temp_dir().join(format!("gtm-final-{}", uuid::Uuid::new_v4().simple())),
        production: false,
    }
}

/// A carousel's or infographic's reference pictures reach every payer's provider from local storage.
#[tokio::test]
async fn an_infographic_is_made_from_local_pictures_on_every_account() {
    let Some((_pg, db, co)) = world().await else {
        return;
    };
    let s = providers().await;
    let files = local();
    let maker = Maker {
        files: files.clone(),
        providers: Some(wallet(&s)),
        fal_base: s.uri(),
        higgsfield_base: s.uri(),
        poll: Duration::from_millis(5),
        own_poll: Duration::from_millis(5),
    };
    let refs = [png(40, 40), png(50, 50)];
    for provider in ["", "fal", "higgsfield"] {
        let own = (!provider.is_empty()).then(|| Own {
            provider: provider.into(),
            key: "id:secret".into(),
        });
        let meter = Arc::new(Mutex::new(Meter {
            db: Some(db.clone()),
            job: format!("ig-{provider}"),
            slot: "1:1".into(),
            ..Default::default()
        }));
        let got = maker
            .picture(
                &co,
                "ig1",
                &refs,
                "Change the title",
                own.as_ref(),
                Some(&meter),
            )
            .await;
        assert_eq!(
            got.map(|b| b.len()),
            Ok(png(1024, 1536).len()),
            "{provider}"
        );
    }
    let sent = |v: &[Value]| -> Vec<String> {
        v[0]["image_urls"]
            .as_array()
            .expect("urls")
            .iter()
            .map(|x| x.as_str().unwrap_or("").to_owned())
            .collect()
    };
    let w = sent(&asked(&s, "/call/reapi.image-gen").await);
    let want: Vec<String> = refs
        .iter()
        .map(|b| format!("{}/hosted/{}", s.uri(), b.len()))
        .collect();
    assert_eq!(w, want, "both, in order");
    let f = sent(&asked(&s, "/edit").await);
    assert!(f.len() == 2 && f.iter().all(|u| u.starts_with("data:image/png;base64,")));
    let h = sent(&asked(&s, "/xai/").await);
    assert_eq!(h, vec![format!("{}/public/1", s.uri()); 2]);
    // The upload itself never carries the account's key.
    for r in s.received_requests().await.expect("requests") {
        if r.method.as_str() == "PUT" {
            assert!(!r.headers.contains_key("authorization"));
            assert_eq!(r.headers["x-signed"], "yes");
            assert_eq!(r.headers["content-type"], "image/png");
        }
    }
    let _ = std::fs::remove_dir_all(&files.local);
}

/// The same mistake in ads: editing part of a finished ad sent the wallet's model a file name, and a reference picture
/// was left out in silence.
#[tokio::test(flavor = "multi_thread")]
async fn an_ad_edit_and_its_reference_travel_from_local_storage() {
    let Some((_pg, db, co)) = world().await else {
        return;
    };
    let s = providers().await;
    let files = local();
    let ads = Ads {
        db: db.clone(),
        files: files.clone(),
        ports: Arc::new(Live {
            providers: Some(wallet(&s)),
            ai: None,
            writer_mock: true,
        }),
        credits: Default::default(),
        checks: false,
    };
    let key = format!("{}made.jpg", gtm_areas::ads::make::ad_prefix(&co));
    let mut jpg = std::io::Cursor::new(vec![]);
    image::RgbImage::from_pixel(1080, 1350, image::Rgb([200, 90, 20]))
        .write_to(&mut jpg, image::ImageFormat::Jpeg)
        .expect("jpg");
    files
        .put(&key, jpg.get_ref(), "image/jpeg")
        .await
        .expect("put");
    let id: String = sqlx::query_scalar("insert into creatives (company_id, size, request, status, asset_key, created_by, tags) values ($1::uuid, 'meta-4x5', $2, 'made', $3, 't', '{}') returning id::text")
        .bind(&co)
        .bind(json!({ "prompt": "An ad" }))
        .bind(&key)
        .fetch_one(&db)
        .await
        .expect("creative");
    let new = ads
        .edit(&co, "u1", "Sam", &id, "a blue sky", None)
        .await
        .expect("edit");
    let row = |id: String| {
        let db = db.clone();
        async move {
            for _ in 0..200 {
                let (st, e): (String, Option<String>) =
                    sqlx::query_as("select status, error from creatives where id::text = $1")
                        .bind(&id)
                        .fetch_one(&db)
                        .await
                        .expect("row");
                if st != "making" {
                    return (st, e);
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            panic!("still making");
        }
    };
    let made = row(new["id"].as_str().expect("id").to_owned()).await;
    assert_eq!(made, ("made".into(), None));
    let a = asked(&s, "/call/reapi.image-gen").await.remove(0);
    for u in [&a["image_urls"][0], &a["mask_url"]] {
        let u = u.as_str().unwrap_or("");
        assert!(u.starts_with(&format!("{}/hosted/", s.uri())), "{u}");
    }

    // A video ad with a reference on the company's own accounts: the reference and the first frame both arrive.
    let mut g = gtm_areas::gads::Gads::from_env(db.clone());
    g.fal_base = s.uri();
    g.hf_base = s.uri();
    g.poll_ms = Some(5);
    let job = |ref_key: Option<String>| gtm_areas::gads::make::MakeAd {
        company: co.clone(),
        video: true,
        size: gtm_areas::ads::make::size("meta-4x5").expect("size"),
        versions: 1.,
        headline: "Close in 3 days".into(),
        sub: None,
        cta: None,
        brief: "A calendar".into(),
        motion: None,
        brand: gtm_areas::ads::make::BrandLook {
            name: "Fernway".into(),
            colors: vec!["#0f5132".into()],
            fonts: gtm_areas::ads::make::Fonts {
                head: "Inter".into(),
                body: "Inter".into(),
            },
            tone: None,
        },
        ref_key,
        show_name: false,
        own: Some(("higgsfield".into(), "id:secret".into())),
        user: Some("u1".into()),
    };
    let run = |a: gtm_areas::gads::make::MakeAd| {
        let (g, ads) = (g.clone(), ads.clone());
        async move {
            let id = g.start_ad(&ads, a).await.id;
            for _ in 0..200 {
                let j = g.get_ad_job(&id).await.expect("job");
                if j.state != "making" {
                    return j.versions[0].clone();
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            panic!("still making");
        }
    };
    let v = run(job(Some(key.clone()))).await;
    assert_eq!(v["state"], "ready", "{v}");
    let public = json!(format!("{}/public/1", s.uri()));
    assert_eq!(asked(&s, "/xai/").await[0]["image_urls"], json!([public]));
    assert_eq!(asked(&s, "/minimax/").await[0]["image_url"], public);
    // A reference that's gone says so; the ad isn't made without it.
    let n = asked(&s, "/xai/").await.len();
    let v = run(job(Some(format!("{key}.gone")))).await;
    assert_eq!(
        (&v["state"], &v["error"]),
        (&json!("failed"), &json!("The picture is missing"))
    );
    assert_eq!(asked(&s, "/xai/").await.len(), n, "nothing was asked for");
    let _ = std::fs::remove_dir_all(&files.local);
}
