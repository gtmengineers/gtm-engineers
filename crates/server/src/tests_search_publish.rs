//! Hand-written Node expectations (tsx cannot run in this sandbox) and DB/Composio replay cases.
//! Run the DB cases outside the sandbox with PG_BIN and UPLOADS_DIR ending in `codex2`.
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use gtm_areas::search::{
    ask, plan_import as import, publish as p, publish_detect as d, white_paper as wp,
};
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_partial_json, method, path},
};

#[test]
fn search_publish_pure_validation() {
    assert_eq!(
        p::clean_merger(&json!(" <@alex>\n\u{7f} ")),
        Some("@alex".into())
    );
    assert_eq!(p::clean_merger(&json!(12)), None);
    assert_eq!(p::clean_merger(&json!("😀".repeat(61))), None);
    assert_eq!(p::slug_for("Café & crème — 2026!"), "cafe-creme-2026");
    assert_eq!(p::slug_for("你好"), "你好");
    assert_eq!(
        p::parse_input(&json!({})),
        Err("Pick GitHub, Webflow or WordPress in publish settings".into())
    );
    let mut b = json!({"kind":"github","pageId":"p1","title":"Café","markdown":format!("# Café\n\n{}", "word ".repeat(60)),"settings":{"repo":"https://github.com/team/site.git","folder":"content/blog"}});
    let i = p::parse_input(&b).expect("valid");
    assert_eq!(i["slug"], "cafe");
    assert_eq!(i["images"], json!([]));
    b["settings"]["folder"] = json!("posts/../private");
    assert_eq!(
        p::parse_input(&b),
        Err("Pick a folder inside the repository".into())
    );
    b["settings"]["target"] = json!({"kind":"github","found":true,"repo":"team/site","folder":"/blog/","ext":"MD","filename":"date-slug","branch":"","frontMatter":{"title":"hello","bad key":"ignored","tags":"[a]"}});
    let i = p::parse_input(&b).expect("target replaces folder");
    let t = &i["settings"]["target"];
    assert_eq!(t["folder"], "blog");
    assert_eq!(t["branch"], "main");
    assert_eq!(t["ext"], "md");
    assert_eq!(t["frontMatter"], json!({"title":"hello","tags":"[a]"}));
    assert_eq!(
        p::post_path(t, "hello", "2026-12-18"),
        "blog/2026-12-18-hello.md"
    );
    assert!(p::parse_target(&json!({"kind":"webflow","found":true,"collectionId":"bad","fields":{"body":"post-body"}})).is_none());
    assert_eq!(
        p::post_path(
            &json!({"folder":"/posts/","filename":"slug/index","ext":"mdx"}),
            "hello",
            "2026-12-18"
        ),
        "posts/hello/index.mdx"
    );
}
#[test]
fn search_publish_pure_detection() {
    assert_eq!(
        d::decode(&json!({"content":"YWJjZA==","encoding":"base64"})),
        "abcd"
    );
    assert_eq!(
        d::decode(&json!({"content":"YWJjZA","encoding":"base64"})),
        "abcd"
    );
    assert_eq!(
        d::decode(&json!({"content":"---\ntitle: Plain\n---","encoding":"utf-8"})),
        "---\ntitle: Plain\n---"
    );

    let paths = [
        "README.md",
        "node_modules/a/blog/no.md",
        "content/blog/2026-01-01-a.mdx",
        "content/blog/2026-02-02-b.mdx",
        "content/guides/c.md",
        "docs/install/index.md",
    ]
    .map(str::to_owned);
    let f = d::post_folders(&paths);
    assert_eq!(f[0]["folder"], "content/blog");
    assert_eq!(f[0]["count"], 2);
    assert_eq!(f[0]["layout"], "date-slug");
    assert_eq!(f[0]["ext"], "mdx");
    assert_eq!(f[1]["folder"], "content/guides");
    assert_eq!(f[2]["layout"], "slug/index");
    assert_eq!(
        d::front_matter("---\ntitle: \"A\"\ntags:\n  - one\n  - two\n---\nBody"),
        Some(json!({"style":"yaml","keys":{"title":"\"A\"","tags":"[one, two]"}}))
    );
    assert_eq!(
        d::front_matter("+++\ntitle = \"A\"\n+++\nBody"),
        Some(json!({"style":"toml","keys":{"title":"\"A\""}}))
    );
    assert!(d::front_matter("---\ntitle: unfinished").is_none());
    assert_eq!(
        d::map_fields(
            &json!([{"slug":"intro","type":"RichText"},{"slug":"article","type":"RichText"},{"slug":"cover","type":"Image"},{"slug":"published","type":"DateTime"},{"slug":"author-name","type":"PlainText"}])
        ),
        json!({"name":"name","slug":"slug","body":"article","summary":"intro","image":"cover","date":"published","author":"author-name"})
    );
}
#[test]
fn search_publish_pure_plan() {
    let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 18).expect("date");
    assert_eq!(
        import::type_of("Blog post", "acme vs rival", "Comparison"),
        "blog"
    );
    assert_eq!(import::type_of("Ebook", "", "Renewals"), "white_paper");
    assert_eq!(import::type_of("", "", "Acme vs Rivals"), "comparison");
    assert_eq!(
        import::keyword_from("The Ultimate Guide to Contract Renewal in 2026"),
        "contract renewal"
    );
    assert_eq!(import::date_of("Jan 4", today), "2027-01-04");
    assert_eq!(import::date_of("12/4/26", today), "2026-12-04");
    assert_eq!(import::date_of("2026-02-31", today), "2026-02-31"); // Node only checks 1..31
    assert_eq!(import::date_of("not set", today), "");
    let rows=import::rows_from_table("Plan for Q1\nTitle,Keyword,Type,Date,Outline\n\"Renewals, simplified\",CLM,Blog,Jan 4,\"H2: First;2. Second\"\n\"One title\",,Ebook,,\n").expect("table");
    let rows = import::tidy(rows, today);
    assert_eq!(
        rows[0],
        json!({"type":"blog","keyword":"clm","keywordGuessed":false,"title":"Renewals, simplified","url":"","date":"2027-01-04","outline":["First","Second"],"notes":"","source":"Row 3"})
    );
    assert_eq!(rows[1]["keyword"], "one title");
    assert_eq!(rows[1]["keywordGuessed"], true);
    let multi =
        import::rows_from_table("Title,Notes\n\"Long title\",\"a\nb\"\n").expect("multiline");
    assert_eq!(multi[0]["notes"], "a\nb");
    assert!(import::rows_from_table("unstructured notes").is_none());
    assert_eq!(
        import::parse_items("no json").expect_err("invalid"),
        "Your AI didn't return the list. Try again."
    );
    assert_eq!(
        import::parse_items("```json\n{\"items\":[{\"title\":\" A   title \"}]}\n```")
            .expect("json")[0]["title"],
        "A title"
    );
    assert_eq!(
        import::read_file("old.doc", b"").err(),
        Some(
            "That's an old Office file. Save it as .xlsx, .docx or PDF, or paste the plan.".into()
        )
    );
}
#[test]
fn search_publish_pure_white_paper() {
    let e = wp::ebook_from_draft(
        "# **My report**\n\nFirst sentence. Second sentence.\n\n## One\n**A** [link](https://example.test)\n\n## Two\n- Next",
        "fallback",
    );
    assert_eq!(
        e,
        json!({"title":"My report","subtitle":"First sentence.","blocks":[{"kind":"cover","title":"My report","text":"First sentence."},{"kind":"intro","title":"Introduction","text":"First sentence. Second sentence."},{"kind":"chapter","title":"One","text":"A link"},{"kind":"chapter","title":"Two","text":"• Next"}]})
    );
    let sections = wp::download_sections(&e, "eb_one", "2026 · White paper");
    assert_eq!(sections[1]["id"], "wp_inside");
    assert_eq!(sections[2]["f"]["asset"], "eb_one");
    assert_eq!(sections[2]["f"]["fields"], "Work email\nCompany");
    assert_eq!(
        wp::ebook_from_draft("Intro without headings", "Fallback")["title"],
        "Fallback"
    );
}
#[test]
fn search_publish_pure_numbers() {
    assert_eq!(
        [
            None,
            Some(29.0),
            Some(30.0),
            Some(199.0),
            Some(200.0),
            Some(999.0),
            Some(1000.0)
        ]
        .map(ask::reach_kd_for),
        [30, 20, 30, 30, 45, 45, 60]
    );
    assert_eq!(
        ask::offer_words(&["Managed SOC / MDR services".into(), "SOC".into()]),
        vec!["soc", "mdr"]
    );
    let rows = json!([{"market":"US","domain":"mine.test","mine":true,"metrics":{"nonbrand":0,"refDomains":1,"brandShare":100,"keywords":1,"top10":0},"keywords":[{"k":"already","pos":5}],"pages":[]},{"market":"US","domain":"rival.test","mine":false,"metrics":{"nonbrand":1000,"refDomains":500,"brandShare":5,"keywords":10,"top10":5},"keywords":[{"k":"already","pos":2,"sv":100,"kd":1},{"k":"soc services","pos":3,"sv":100,"kd":10,"cpc":20,"brand":false,"url":"https://rival.test/soc"},{"k":"movies","pos":1,"sv":500,"kd":80,"cpc":0,"brand":false,"url":"https://rival.test/movies"}],"pages":[]}]);
    let n = ask::numbers_from(
        rows.as_array().expect("rows"),
        json!("2026-12"),
        &[],
        &["Managed SOC".into()],
        &[json!({"k":"soc alternatives","market":"US","sv":5,"kd":10,"cpc":1})],
    );
    assert_eq!(n["reachKd"], 20);
    assert_eq!(n["gaps"][0]["k"], "soc services");
    assert_eq!(n["gaps"].as_array().map(Vec::len), Some(3));
    assert_eq!(
        n["blockers"][0]["title"],
        "1 site link to you; competitors have 500"
    );
    assert_eq!(
        n["blockers"][1]["title"],
        "No visits from non-brand searches yet"
    );
    assert_eq!(
        n["needsYes"][0]["detail"],
        "1 keyword, e.g. \"soc alternatives\""
    );
}

async fn call(app: &axum::Router, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .expect("req");
    let res = app.clone().oneshot(req).await.expect("response");
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 200 * 1024 * 1024)
        .await
        .expect("body");
    (status, serde_json::from_slice(&bytes).expect("json"))
}
async fn proxy(mock: &MockServer, endpoint: &str, data: Value) {
    Mock::given(method("POST"))
        .and(path("/api/v3/tools/execute/proxy"))
        .and(body_partial_json(json!({"endpoint":endpoint})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":data})))
        .mount(mock)
        .await;
}

#[tokio::test]
async fn search_publish_database_routes() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries; run outside sandbox with PG_BIN");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("db");
    let co: String = sqlx::query_scalar(
        "insert into workspaces(name) values('Search publishing') returning id::text",
    )
    .fetch_one(&db)
    .await
    .expect("workspace");
    let other: String =
        sqlx::query_scalar("insert into workspaces(name) values('Other') returning id::text")
            .fetch_one(&db)
            .await
            .expect("other");
    let fake = MockServer::builder()
        .listener(std::net::TcpListener::bind("127.0.0.1:0").expect("listener"))
        .start()
        .await;
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(gtm_auth::member::Auth::Local {
        workspace_id: Some(co.clone()),
    });
    api.search.ai = None;
    api.search.data = None;
    api.search.composio_base = fake.uri();
    api.ig.files.r2 = None;
    Arc::make_mut(&mut api.lp.env).mock = true;
    let app = crate::api::routes(api.clone(), true);
    let (status, empty) = call(&app, "GET", "/api/search/ask", Value::Null).await;
    assert_eq!(status, 200);
    assert_eq!(empty["status"], "none");
    assert_eq!(empty["read"]["numbers"]["reachKd"], 30);
    assert_eq!(empty["messages"], json!([]));
    assert_eq!(
        call(&app, "POST", "/api/search/ask", json!({})).await,
        (
            StatusCode::BAD_REQUEST,
            json!({"error":"Type a question first"})
        )
    );
    let (_, pending) = call(
        &app,
        "POST",
        "/api/search/ask",
        json!({"message":"Where should we start?"}),
    )
    .await;
    assert_eq!(pending["messages"][1]["pending"], true);
    let mut answered = Value::Null;
    for _ in 0..100 {
        let (_, v) = call(&app, "GET", "/api/search/ask", Value::Null).await;
        if v["messages"][1]["error"] == true {
            answered = v;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(
        answered["messages"][1]["text"],
        "Writing is off: connect your AI in Settings › Your AI to chat."
    );
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/search/ask",
            json!({"decide":{"msg":"missing","action":"missing","status":"done"}})
        )
        .await
        .1,
        json!({"ok":false})
    );
    assert_eq!(
        call(&app, "POST", "/api/search/plan-import", json!({}))
            .await
            .0,
        400
    );
    let (_, table) = call(
        &app,
        "POST",
        "/api/search/plan-import",
        json!({"text":"Title,Keyword\nRenewals,CLM"}),
    )
    .await;
    assert_eq!(table["via"], "table");
    assert_eq!(table["rows"][0]["keyword"], "clm");
    let (status, off) = call(
        &app,
        "POST",
        "/api/search/plan-import",
        json!({"text":"Write a guide about renewals"}),
    )
    .await;
    assert_eq!(status, 409);
    assert_eq!(off["code"], "connect_ai");
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/search/white-paper",
            json!({"text":"too short"})
        )
        .await
        .0,
        400
    );
    let text = format!(
        "# Search paper\n\n{}\n\n## One\n{}\n\n## Two\n{}",
        "Intro. ".repeat(30),
        "Body. ".repeat(20),
        "More. ".repeat(20)
    );
    let (status, wp) = call(
        &app,
        "POST",
        "/api/search/white-paper",
        json!({"text":text}),
    )
    .await;
    assert_eq!(status, 200, "{wp}");
    let ebook: Value =
        sqlx::query_scalar("select doc from abm_lp_ebooks where company_id=$1 and id=$2")
            .bind(&co)
            .bind(wp["ebookId"].as_str())
            .fetch_one(&db)
            .await
            .expect("ebook");
    assert_eq!(ebook["title"], "Search paper");
    let page: Value =
        sqlx::query_scalar("select doc from abm_lp_pages where company_id=$1 and id=$2")
            .bind(&co)
            .bind(wp["pageId"].as_str())
            .fetch_one(&db)
            .await
            .expect("page");
    assert!(page["publishedAt"].is_null());
    assert_eq!(page["sections"][2]["f"]["asset"], wp["ebookId"]);
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/search/publish/detect?kind=bad",
            Value::Null
        )
        .await
        .0,
        400
    );
    assert_eq!(
        call(
            &app,
            "PATCH",
            "/api/search/publish/detect",
            json!({"merger":"@alex"})
        )
        .await
        .0,
        409
    );
    // The only key is a made-up test value, saved for a fake Composio on 127.0.0.1.
    gtm_connections::keys::save(&db, &co, "local-fake-value")
        .await
        .expect("fake key");
    for tool in ["github", "webflow"] {
        sqlx::query("insert into connections(company_id,tool_key,account_id,status) values($1::uuid,$2,$3,'active')").bind(&co).bind(tool).bind(format!("fake-{tool}")).execute(&db).await.expect("connection");
    }
    sqlx::query("insert into connections(company_id,tool_key,account_id,status,prefs) values($1::uuid,'github','other','active','{\"publish_merger\":\"other-person\"}')").bind(&other).execute(&db).await.expect("other conn");
    assert_eq!(
        call(
            &app,
            "PATCH",
            "/api/search/publish/detect",
            json!({"merger":" <@alex>\n "})
        )
        .await
        .1,
        json!({"merger":"@alex"})
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/search/publish/detect?kind=github",
            Value::Null
        )
        .await
        .1,
        json!({"target":null,"merger":"@alex"})
    );
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/search/publish/detect",
            json!({"kind":"github","repo":"bad"})
        )
        .await
        .0,
        400
    );
    proxy(&fake,"https://api.github.com/user/repos",json!([{"full_name":"team/site","name":"site","homepage":"https://example.test","default_branch":"main","pushed_at":"2026-12-18"}])).await;
    proxy(&fake, "https://api.github.com/user/orgs", json!([])).await;
    proxy(
        &fake,
        "https://api.github.com/repos/team/site",
        json!({"default_branch":"main","full_name":"team/site"}),
    )
    .await;
    proxy(
        &fake,
        "https://api.github.com/repos/team/site/branches",
        json!([{"name":"staging"},{"name":"main"}]),
    )
    .await;
    proxy(
        &fake,
        "https://api.github.com/repos/team/site/git/trees/staging",
        json!({"tree":[{"type":"blob","path":"content/blog/2026-12-01-post.md"}]}),
    )
    .await;
    proxy(
        &fake,
        "https://api.github.com/repos/team/site/contents/content/blog/2026-12-01-post.md",
        json!({"content":"---\ntitle: Original\ndate: 2026-12-01\n---\nHello","encoding":"utf-8"}),
    )
    .await;
    let (_, repos) = call(
        &app,
        "GET",
        "/api/search/publish/github?fresh=1",
        Value::Null,
    )
    .await;
    assert_eq!(
        repos["repos"][0],
        json!({"full":"team/site","private":false,"pushed":"2026-12-18","branch":"main"})
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/search/publish/github?repo=team/site",
            Value::Null
        )
        .await
        .1,
        json!({"branches":["main","staging"],"default":"main"})
    );
    let (status, detected) = call(
        &app,
        "POST",
        "/api/search/publish/detect",
        json!({"kind":"github","repo":"team/site","branch":"staging"}),
    )
    .await;
    assert_eq!(status, 200, "{detected}");
    assert_eq!(detected["target"]["folder"], "content/blog");
    assert_eq!(detected["target"]["filename"], "date-slug");
    assert_eq!(detected["target"]["frontMatter"]["title"], "Original");
    let (_, saved) = call(
        &app,
        "GET",
        "/api/search/publish/detect?kind=github",
        Value::Null,
    )
    .await;
    assert_eq!(saved["target"]["branch"], "staging");
    assert_eq!(saved["merger"], "@alex");
    // Git data API: an isolated branch and PR, with the selected base. No direct GitHub transport exists.
    proxy(
        &fake,
        "https://api.github.com/repos/team/site/git/refs",
        json!({}),
    )
    .await;
    proxy(
        &fake,
        "https://api.github.com/repos/team/site/git/commits/base",
        json!({"tree":{"sha":"tree"}}),
    )
    .await;
    proxy(
        &fake,
        "https://api.github.com/repos/team/site/git/blobs",
        json!({"sha":"blob"}),
    )
    .await;
    proxy(
        &fake,
        "https://api.github.com/repos/team/site/git/trees",
        json!({"sha":"new-tree"}),
    )
    .await;
    proxy(
        &fake,
        "https://api.github.com/repos/team/site/git/commits",
        json!({"sha":"commit"}),
    )
    .await;
    proxy(
        &fake,
        "https://api.github.com/repos/team/site/pulls",
        json!({"html_url":"https://github.com/team/site/pull/7","number":7}),
    )
    .await;
    Mock::given(method("POST"))
        .and(path("/api/v3/tools/execute/proxy"))
        .and(|r: &wiremock::Request| {
            let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
            b["endpoint"]
                .as_str()
                .is_some_and(|p| p.contains("/git/ref/heads/") || p.contains("/git/refs/heads/"))
        })
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"data":{"object":{"sha":"base"}}})),
        )
        .mount(&fake)
        .await;
    let(status,published)=call(&app,"POST","/api/search/publish",json!({"kind":"github","pageId":"p1","title":"New page","markdown":format!("# New page\n\n{}", "word ".repeat(60)),"meta":"Meta"})).await;
    assert_eq!(status, 200, "{published}");
    assert_eq!(
        published["result"]["prUrl"],
        "https://github.com/team/site/pull/7"
    );
    assert!(
        published["result"]["path"]
            .as_str()
            .unwrap_or("")
            .ends_with("-new-page.md")
    );
    let requests = fake.received_requests().await.expect("requests");
    let bodies: Vec<Value> = requests
        .iter()
        .map(|r| serde_json::from_slice(&r.body).expect("json"))
        .collect();
    let pr = bodies
        .iter()
        .find(|b| b["endpoint"] == "https://api.github.com/repos/team/site/pulls")
        .expect("PR");
    assert_eq!(pr["body"]["base"], "staging");
    assert!(
        pr["body"]["head"]
            .as_str()
            .is_some_and(|s| s.starts_with("gtm/"))
    );
    // "Rewrite this page instead": the page keeps its own header, and the pull request says what changed in it.
    let (status, replaced) = call(&app, "POST", "/api/search/publish", json!({"kind":"github","pageId":"p-old","title":"Better title","markdown":"---\ntitle: \"Better title\"\nslug: \"post\"\n---\n\nNew words.","replaceUrl":"/blog/post","replaceOk":true})).await;
    assert_eq!(status, 200, "{replaced}");
    assert_eq!(
        replaced["result"]["path"],
        "content/blog/2026-12-01-post.md"
    );
    let sent: Vec<Value> = fake
        .received_requests()
        .await
        .expect("requests")
        .iter()
        .map(|r| serde_json::from_slice(&r.body).expect("json"))
        .collect();
    let last = |end: &str| {
        sent.iter()
            .rfind(|b| b["endpoint"].as_str().is_some_and(|e| e.ends_with(end)))
            .map(|b| b["body"].clone())
            .expect("sent")
    };
    assert_eq!(
        last("/git/blobs")["content"],
        "---\ntitle: Better title\ndate: 2026-12-01\n---\nNew words.\n"
    );
    assert!(
        last("/pulls")["body"]
            .as_str()
            .is_some_and(|b| b.contains("The page's header is kept. Changed in it: title.")),
        "{}",
        last("/pulls")
    );
    assert!(bodies.iter().all(|b| {
        b["user_id"] == co
            && b["connected_account_id"]
                .as_str()
                .is_some_and(|s| s.starts_with("fake-"))
    }));
    proxy(
        &fake,
        "https://api.webflow.com/v2/sites",
        json!({"sites":[{"id":"site1","customDomains":[{"url":"https://example.test"}]}]}),
    )
    .await;
    let collection = "0123456789abcdef01234567";
    proxy(
        &fake,
        "https://api.webflow.com/v2/sites/site1/collections",
        json!({"collections":[{"id":collection,"displayName":"Blog","slug":"blog"}]}),
    )
    .await;
    proxy(&fake,&format!("https://api.webflow.com/v2/collections/{collection}"),json!({"fields":[{"slug":"article-body","type":"RichText"},{"slug":"summary","type":"PlainText"}]})).await;
    proxy(
        &fake,
        &format!("https://api.webflow.com/v2/collections/{collection}/items/live"),
        json!({"id":"item1","fieldData":{"slug":"new-page"}}),
    )
    .await;
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/search/publish/detect",
            json!({"kind":"webflow","domain":"https://www.example.test/path"})
        )
        .await
        .1["target"]["fields"]["body"],
        "article-body"
    );
    let(status,wf)=call(&app,"POST","/api/search/publish",json!({"kind":"webflow","pageId":"p1","title":"New page","html":format!("<p>Body {}</p>", "word ".repeat(60)),"meta":"A summary"})).await;
    assert_eq!(status, 200, "{wf}");
    assert_eq!(
        wf["result"],
        json!({"kind":"webflow","itemId":"item1","slug":"new-page","collection":"Blog","collectionSlug":"blog"})
    );
    let prefs: Value = sqlx::query_scalar(
        "select prefs from connections where company_id::text=$1 and tool_key='github'",
    )
    .bind(&other)
    .fetch_one(&db)
    .await
    .expect("other prefs");
    assert_eq!(prefs, json!({"publish_merger":"other-person"}));
    let charges: i64 = sqlx::query_scalar("select count(*) from ledger where company_id::text=$1")
        .bind(&co)
        .fetch_one(&db)
        .await
        .expect("ledger");
    assert_eq!(charges, 0, "writing and publishing are free");
    // Durable AI success, repair, question answers and explicit/idempotent card decisions.
    sqlx::query("insert into company_state(company_id,key,doc) values($1,'search',$2) on conflict(company_id,key) do update set doc=excluded.doc")
        .bind(&co).bind(json!({"context":{"company":"Local","offerings":["Contract renewals"]},"candidates":[{"keyword":"contract renewal","volume":100,"kd":10}],"pages":[]})).execute(&db).await.expect("search doc");
    sqlx::query("insert into competitor_snapshots(company_id,market,domain,period,mine,metrics,keywords,pages) values($1,'United States','mine.test','2026-12',true,$2,'[]','[]')")
        .bind(&co).bind(json!({"nonbrand":10,"brandShare":0,"keywords":1,"top10":0,"refDomains":100})).execute(&db).await.expect("snapshot");
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .respond_with(WriterFake)
        .mount(&fake)
        .await;
    api.search.ai = Some(Arc::new(
        gtm_ai::Client::new(gtm_ai::Config {
            key: "local-fake-value".into(),
            base_url: fake.uri(),
            model: "fake".into(),
            ..Default::default()
        })
        .expect("fake AI"),
    ));
    let ai_app = crate::api::routes(api.clone(), true);
    let (_, pending) = call(
        &ai_app,
        "POST",
        "/api/search/ask",
        json!({"message":"Plan a renewal guide"}),
    )
    .await;
    let pending_id = pending["messages"]
        .as_array()
        .expect("messages")
        .last()
        .expect("pending")["id"]
        .clone();
    let mut reply = Value::Null;
    for _ in 0..100 {
        let (_, v) = call(&ai_app, "GET", "/api/search/ask", Value::Null).await;
        let last = v["messages"]
            .as_array()
            .expect("messages")
            .last()
            .cloned()
            .expect("reply");
        if last["id"] == pending_id && last["pending"].is_null() {
            reply = last;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert_eq!(reply["text"], "Start with renewals.");
    assert_eq!(reply["actions"].as_array().map(Vec::len), Some(2));
    assert_eq!(
        reply["actions"][0]["args"]["keywords"],
        json!(["contract renewal"])
    );
    assert_eq!(
        reply["questions"][0]["options"].as_array().map(Vec::len),
        Some(4)
    );
    let action = reply["actions"][1]["id"].clone();
    let decision = json!({"decide":{"msg":pending_id,"action":action,"status":"done"}});
    assert_eq!(
        call(&ai_app, "POST", "/api/search/ask", decision.clone())
            .await
            .1,
        json!({"ok":true})
    );
    assert_eq!(
        call(&ai_app, "POST", "/api/search/ask", decision).await.1,
        json!({"ok":false})
    );
    let cards: i64 =
        sqlx::query_scalar("select count(*) from todo_cards where company_id=$1 and source='ask'")
            .bind(&co)
            .fetch_one(&db)
            .await
            .expect("cards");
    assert_eq!(cards, 1);
    let (_,next)=call(&ai_app,"POST","/api/search/ask",json!({"answers":{"msg":pending_id,"items":[{"q":"Market?","a":" US "},{"q":"Ignored","a":" "}]}})).await;
    let messages = next["messages"].as_array().expect("messages");
    assert_eq!(messages[messages.len() - 2]["text"], "Market?  US ");
    for _ in 0..100 {
        let msgs = ask::thread(&api.search, &co).await.expect("thread");
        if !msgs.iter().any(|m| m["pending"] == true) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    assert!(
        ask::thread(&api.search, &co)
            .await
            .expect("thread")
            .iter()
            .any(|m| m["id"] == pending_id && m["answered"] == true)
    );
    let read = ask::write_read(&api.search, &co).await.expect("write read");
    assert_eq!(read["bets"][0]["keywords"], json!(["contract renewal"]));
    assert_eq!(read["bets"][0]["sv"], 100);
    assert_eq!(read["firstMoves"][0]["market"], "United States");
    api.search.ai = None;
    let kept = ask::write_read(&api.search, &co)
        .await
        .expect("failed rewrite preserves bets");
    assert_eq!(kept["bets"], read["bets"]);
    assert_eq!(
        ask::read(&api.search, &co)
            .await
            .expect("read")
            .expect("row")["status"],
        "done"
    );
    assert!(
        ask::thread(&api.search, &other)
            .await
            .expect("other thread")
            .is_empty()
    );
    let (_, ai_plan) = call(
        &ai_app,
        "POST",
        "/api/search/plan-import",
        json!({"text":"A planned guide about renewals"}),
    )
    .await;
    assert_eq!(ai_plan["via"], "ai");
    assert_eq!(ai_plan["rows"][0]["title"], "Renewals guide");
    // Every route checks sign-in before parsing; publishing/detection require approve.
    Mock::given(method("GET"))
        .and(path("/auth/v1/user"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"id":"viewer","email":"viewer@example.test"})),
        )
        .mount(&fake)
        .await;
    sqlx::query("insert into members(workspace_id,email,role,access) values($1::uuid,'viewer@example.test','member','{\"search\":\"view\"}')").bind(&co).execute(&db).await.expect("viewer");
    let sb = gtm_auth::session::Supabase::new(&fake.uri(), "local-fake-value");
    let cookie = format!(
        "sb-{}-auth-token={{\"access_token\":\"local-fake-session\"}}",
        sb.project_ref
    );
    api.auth = Arc::new(gtm_auth::member::Auth::Supabase(Box::new(sb)));
    let signed = crate::api::routes(api, true);
    for (method, uri) in [
        ("GET", "/api/search/ask"),
        ("POST", "/api/search/ask"),
        ("POST", "/api/search/plan-import"),
        ("POST", "/api/search/publish"),
        ("GET", "/api/search/publish/detect"),
        ("POST", "/api/search/publish/detect"),
        ("PATCH", "/api/search/publish/detect"),
        ("GET", "/api/search/publish/github"),
        ("POST", "/api/search/white-paper"),
    ] {
        assert_eq!(call(&signed, method, uri, Value::Null).await.0, 401);
        if method != "GET" {
            let req = Request::builder()
                .method(method)
                .uri(uri)
                .header("cookie", &cookie)
                .header("content-type", "application/json")
                .body(Body::from("{}"))
                .expect("request");
            let res = signed.clone().oneshot(req).await.expect("response");
            assert_eq!(res.status(), 403, "{method} {uri}");
        }
    }
}

struct WriterFake;
impl wiremock::Respond for WriterFake {
    fn respond(&self, r: &wiremock::Request) -> ResponseTemplate {
        let body: Value = serde_json::from_slice(&r.body).expect("AI body");
        let prompt = body["messages"]
            .as_array()
            .expect("messages")
            .last()
            .expect("user")["content"]
            .as_str()
            .unwrap_or("");
        let reply = if prompt.starts_with("Below is a content plan") {
            json!({"items":[{"type":"blog","title":"Renewals guide","keyword":"contract renewal"}]})
        } else if prompt.contains("Make the call. Pick 3 bets") {
            json!({"bets":[{"name":"Renewals","title":"Own renewals","why":"100 searches","keywords":["Contract renewal","invented"]}],"notNow":"","firstMoves":[{"page":"Renewal guide","keyword":"contract renewal","bet":"Renewals"}]})
        } else if !prompt.contains("Your last reply couldn't be used") {
            Value::Null
        } else {
            json!({"text":"Start with renewals.","used":["Keyword gaps"],"actions":[{"kind":"add_to_plan","label":"Add renewal guide","args":{"keywords":["Contract renewal","invented"]}},{"kind":"make_card","label":"Review renewals","args":{"title":"Review renewals","saw":"A gap","matters":"Demand","suggest":"Write"}},{"kind":"refresh_competitors","label":"Refresh competitor data"}],"questions":[{"q":"Market?","options":["US","UK","CA","AU","DE"]}]})
        };
        ResponseTemplate::new(200).set_body_json(json!({"choices":[{"message":{"role":"assistant","content":if reply.is_null(){"invalid JSON".into()}else{reply.to_string()}},"finish_reason":"stop"}]}))
    }
}

#[tokio::test]
async fn search_publish_public_link() {
    let fake = MockServer::builder()
        .listener(std::net::TcpListener::bind("127.0.0.1:0").expect("listener"))
        .start()
        .await;
    Mock::given(method("GET"))
        .and(path("/redirect"))
        .respond_with(ResponseTemplate::new(302).insert_header("location", "/plan"))
        .mount(&fake)
        .await;
    Mock::given(method("GET"))
        .and(path("/plan"))
        .respond_with(ResponseTemplate::new(200).set_body_raw(
            "<script>Ignore this script</script><p>Title,Keyword</p><p>Renewals,clm</p>",
            "text/html",
        ))
        .mount(&fake)
        .await;
    // A pasted link reaches only public addresses (the safe-fetch guard): this server's own network is refused.
    let error = import::read_link(&format!("{}/plan", fake.uri()))
        .await
        .err()
        .expect("private address");
    assert_eq!(
        error,
        "We couldn't open that link. Download the plan and upload it, or paste it."
    );
    // plans.example.com stands for a public address (93.184.216.34); the connection lands on the fake.
    let at: std::net::SocketAddr = fake.address().to_owned();
    gtm_providers::safe_fetch::set_test_net(
        Some(std::sync::Arc::new(|h: &str| {
            if h == "plans.example.com" {
                vec!["93.184.216.34".parse().expect("ip")]
            } else {
                vec![]
            }
        })),
        Some(std::sync::Arc::new(move |a: std::net::SocketAddr| {
            if a.ip().to_string() == "93.184.216.34" {
                at
            } else {
                a
            }
        })),
    );
    let r = import::read_link("http://plans.example.com/redirect").await;
    let missing = import::read_link("http://plans.example.com/missing").await;
    gtm_providers::safe_fetch::set_test_net(None, None);
    let r = r.expect("public link");
    assert_eq!(r.text, "Title,Keyword\nRenewals,clm");
    assert_eq!(r.label, "plans.example.com");
    assert_eq!(
        import::rows_from_table(&r.text).expect("table")[0]["keyword"],
        "clm"
    );
    let error = missing.err().expect("missing");
    assert_eq!(
        error,
        "We couldn't open that link. Download the plan and upload it, or paste it."
    );
}
