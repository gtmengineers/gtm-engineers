//! `/api/search/*` against a real Postgres, every outside call a fake on 127.0.0.1 (Node `tools.check.ts`, the route
//! halves of `e2e-search.ts`): sign-in checks, Node's messages and statuses, the three Tools held → settled or
//! refunded with no cost or supplier in the reply, a job run to the end, the audit, tracking, AI visibility, competitors,
//! suggestions and the domain checks on performance, Bing and readiness.
use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{Value, json};
use std::sync::LazyLock;
use tower::ServiceExt;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

static V: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../areas/vectors/search.json")).expect("vectors")
});
fn fx(n: &str) -> Value {
    V["tracking"]["fixtures"][n].clone()
}
fn priced(body: Value, usd: f64) -> ResponseTemplate {
    ResponseTemplate::new(200)
        .set_body_json(body)
        .insert_header(
            "X-Treg-Cost-Micro",
            ((usd * 1e6).round() as i64).to_string().as_str(),
        )
}
fn env_rows(rows: Vec<Value>) -> Value {
    let n = rows.len();
    json!({ "id": "1", "result": { "data": rows, "summary_info": { "page": 1, "total": n } } })
}
/// The page reader: the four pages we have, an empty read for the rest.
struct Extract;
impl wiremock::Respond for Extract {
    fn respond(&self, r: &wiremock::Request) -> ResponseTemplate {
        let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
        let host = gtm_areas::search::tracking::host_of(b["url"].as_str().unwrap_or(""));
        match ["larkfield", "quillsign", "tallowby", "marrowell"]
            .iter()
            .find(|n| host == format!("{n}.example"))
        {
            Some(n) => priced(fx(&format!("serp-page-{n}.json")), 0.00015),
            None => priced(json!({ "output": { "pages": [], "count": 0 } }), 0.),
        }
    }
}
struct Ideas;
impl wiremock::Respond for Ideas {
    fn respond(&self, r: &wiremock::Request) -> ResponseTemplate {
        let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
        let n = b["params"]["size"].as_u64().unwrap_or(100) as usize;
        let rows: Vec<Value> = fx("kw-related.json")["result"]["data"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .take(n)
            .collect();
        let usd = rows.len() as f64 * 0.0005;
        priced(env_rows(rows), usd)
    }
}
struct Volumes;
impl wiremock::Respond for Volumes {
    fn respond(&self, r: &wiremock::Request) -> ResponseTemplate {
        let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
        let want: Vec<String> = b["params"]["keywords"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|k| k.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let rows: Vec<Value> = fx("kw-keywords-info.json")["result"]["data"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|r| want.iter().any(|k| r["keyword"] == k.as_str()))
            .collect();
        priced(env_rows(rows), 0.0005)
    }
}
/// No cost and no supplier in what the browser gets.
fn clean(v: &Value) -> bool {
    let t = v.to_string().to_lowercase();
    ![
        "costusd",
        "treg",
        "serpstat",
        "cloro",
        "dataforseo",
        "anyapi",
    ]
    .iter()
    .any(|w| t.contains(w))
}

#[tokio::test(flavor = "multi_thread")]
async fn search_routes() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Larkfield') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let data = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/call/cloro.google.serp.organic"))
        .respond_with(priced(fx("serp-cloro.json"), 0.0028))
        .mount(&data)
        .await;
    Mock::given(method("POST"))
        .and(path("/call/treg.web.extract"))
        .respond_with(Extract)
        .mount(&data)
        .await;
    Mock::given(method("POST"))
        .and(path("/call/serpstat.google.keywords.ideas"))
        .respond_with(Ideas)
        .mount(&data)
        .await;
    Mock::given(method("POST"))
        .and(path("/call/serpstat.google.keywords.volume"))
        .respond_with(Volumes)
        .mount(&data)
        .await;
    Mock::given(method("POST"))
        .and(path("/call/anyapi.google.keywords.ideas"))
        .respond_with(priced(fx("kw-autocomplete.json"), 0.00099))
        .mount(&data)
        .await;

    let mut api = crate::api::Api::from_env(db.clone());
    api.search.data = None;
    api.search.ai = None;
    api.search.composio_base = format!("{}/composio", data.uri());
    api.search.bing_api = format!("{}/bing", data.uri());
    api.search.inline = true;
    let off = crate::api::routes(api.clone(), true);
    api.search.data = Some(
        gtm_providers::Providers::new(
            gtm_providers::Mode::Live,
            data.uri(),
            Some("t".into()),
            Default::default(),
        )
        .expect("providers"),
    );
    let app = crate::api::routes(api, true);
    let call = |app: &axum::Router, m: &str, uri: &str, body: Option<&str>| {
        let app = app.clone();
        let req = Request::builder()
            .method(m)
            .uri(uri)
            .header("content-type", "application/json")
            .body(Body::from(body.unwrap_or("").to_owned()))
            .expect("req");
        async move {
            // In a task of its own, as the server runs it: the open holds of a request are kept by its task, and
            // tests outside one clear each other's.
            let res = tokio::spawn(app.oneshot(req))
                .await
                .expect("task")
                .expect("res");
            let st = res.status();
            let b = axum::body::to_bytes(res.into_body(), 1 << 22)
                .await
                .expect("body");
            (st, serde_json::from_slice::<Value>(&b).unwrap_or_default())
        }
    };
    let err = |s: u16, m: &str| {
        (
            StatusCode::from_u16(s).expect("status"),
            json!({ "error": m }),
        )
    };
    let ledger = || async {
        sqlx::query_as::<_, (String, String)>(
            "select action_key, status from ledger where company_id = $1::uuid and parent_id is null order by at",
        )
        .bind(&co)
        .fetch_all(&db)
        .await
        .expect("ledger")
    };
    let market = json!({ "country": "United States", "language": "English" });

    // ---- the three Tools: input checks first, then "not connected", then held → settled or refunded ----
    assert_eq!(
        call(
            &off,
            "POST",
            "/api/search/keywords",
            Some(r#"{"seed":"  "}"#)
        )
        .await,
        err(400, "Type a topic first")
    );
    assert_eq!(
        call(&off, "POST", "/api/search/keywords", Some("nope")).await,
        err(400, "Bad request")
    );
    assert_eq!(
        call(
            &off,
            "POST",
            "/api/search/keywords",
            Some(r#"{"seed":"contract renewal","market":{"country":"United States","language":"English"}}"#)
        )
        .await,
        err(503, "Live search data isn't connected yet")
    );
    assert_eq!(
        call(&off, "POST", "/api/search/serp", Some("{}")).await,
        err(400, "Type a keyword first")
    );
    assert_eq!(
        call(
            &off,
            "POST",
            "/api/search/page-check",
            Some(r#"{"url":"/a"}"#)
        )
        .await,
        err(400, "Add a page and its keyword")
    );
    assert_eq!(
        call(
            &off,
            "POST",
            "/api/search/page-check",
            Some(r#"{"url":"/a","keyword":"x"}"#)
        )
        .await,
        err(400, "Use the page's full address")
    );
    assert!(ledger().await.is_empty(), "nothing held for a refused ask");

    let (st, k) = call(
        &app,
        "POST",
        "/api/search/keywords",
        Some(&json!({ "seed": "Contract Renewal", "market": market }).to_string()),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{k}");
    let cl = k["clusters"].as_array().expect("clusters");
    assert!(
        !cl.is_empty() && cl.iter().any(|c| c["volume"].as_f64().unwrap_or(0.) > 0.),
        "{k}"
    );
    assert!(
        cl.iter().all(|c| c["candidate"]["keyword"] == c["keyword"]
            && c["candidate"]["volume"] == c["volume"]),
        "each cluster carries its plan candidate"
    );
    assert_eq!(k["seed"], "contract renewal");
    assert!(clean(&k), "no cost or supplier: {k}");
    assert_eq!(
        ledger().await.last().cloned(),
        Some(("search.keyword_research".into(), "settled".into()))
    );

    let (st, s) = call(&app, "POST", "/api/search/serp", Some(&json!({ "keyword": "contract renewal reminder", "market": market, "site": "larkfield.example" }).to_string())).await;
    assert_eq!(st, StatusCode::OK, "{s}");
    let rows = s["rows"].as_array().expect("rows");
    assert_eq!(
        (rows.len(), s["top"].as_array().map(Vec::len)),
        (8, Some(8)),
        "{s}"
    );
    assert!(
        s["mine"].is_number()
            && rows
                .iter()
                .any(|r| r["mine"] == true && r["pos"] == s["mine"])
    );
    assert!(
        s["research"]["questions"]
            .as_array()
            .is_some_and(|q| !q.is_empty())
            && s["research"]["terms"]
                .as_array()
                .is_some_and(|t| !t.is_empty())
    );
    assert!(clean(&s), "no cost or supplier");
    assert_eq!(
        ledger().await.last().cloned(),
        Some(("search.serp_analyze".into(), "settled".into()))
    );

    let pc = json!({ "url": "https://larkfield.example/learn/contract-reminder-software", "keyword": "contract renewal reminder", "market": market, "site": "larkfield.example" });
    let (st, p) = call(
        &app,
        "POST",
        "/api/search/page-check",
        Some(&pc.to_string()),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{p}");
    let sc = p["check"]["score"].as_f64().expect("score");
    assert!((0. ..=100.).contains(&sc) && p["check"]["words"]["body"].as_f64().unwrap_or(0.) > 0.);
    assert!(clean(&p));
    let miss = json!({ "url": "https://unknown.example/page", "keyword": "contract renewal reminder", "market": market, "site": "larkfield.example" });
    let (st, m) = call(
        &app,
        "POST",
        "/api/search/page-check",
        Some(&miss.to_string()),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_GATEWAY);
    assert!(
        m["error"]
            .as_str()
            .unwrap_or("")
            .to_lowercase()
            .contains("couldn't read that page"),
        "{m}"
    );
    assert_eq!(
        ledger().await.last().cloned(),
        Some(("search.page_audit".into(), "refunded".into()))
    );

    // ---- jobs: Node's checks, then a SERP job run to the end in this process ----
    assert_eq!(
        call(&app, "POST", "/api/search/jobs", Some("{")).await,
        err(400, "Bad request")
    );
    assert_eq!(
        call(&app, "POST", "/api/search/jobs", Some(r#"{"kind":"nope"}"#)).await,
        err(400, "Unknown job")
    );
    let big = format!(
        "{{\"kind\":\"serp\",\"input\":\"{}\"}}",
        "x".repeat(600_001)
    );
    assert_eq!(
        call(&app, "POST", "/api/search/jobs", Some(&big)).await,
        err(413, "Too much to send at once")
    );
    assert_eq!(
        call(&app, "GET", "/api/search/jobs?kind=draft", None).await,
        err(400, "Unknown job")
    );
    assert_eq!(
        call(&app, "GET", "/api/search/jobs?ids=bad,sj_zz", None).await,
        (StatusCode::OK, json!({ "jobs": [] }))
    );
    let job = json!({ "kind": "serp", "ref": "contract renewal reminder", "input": { "keyword": "Contract renewal reminder", "market": market, "site": "larkfield.example" } });
    let (st, j) = call(&app, "POST", "/api/search/jobs", Some(&job.to_string())).await;
    assert_eq!(st, StatusCode::OK, "{j}");
    let id = j["id"].as_str().expect("id").to_owned();
    assert_eq!(j["reused"], false);
    let mut got = Value::Null;
    for _ in 0..100 {
        let (_, r) = call(&app, "GET", &format!("/api/search/jobs?ids={id}"), None).await;
        if r["jobs"][0]["status"] == "done" || r["jobs"][0]["status"] == "failed" {
            got = r["jobs"][0].clone();
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(got["status"], "done", "{got}");
    assert_eq!(got["result"]["rows"].as_array().map(Vec::len), Some(8));
    let (_, recent) = call(&app, "GET", "/api/search/jobs?kind=serp", None).await;
    assert_eq!(
        recent["recent"].as_array().map(Vec::len),
        Some(1),
        "{recent}"
    );

    // ---- the content audit as it stands ----
    assert_eq!(
        call(&app, "GET", "/api/search/audit", None).await,
        (
            StatusCode::OK,
            json!({ "audit": null, "running": null, "error": null })
        )
    );
    sqlx::query("insert into search_jobs (id, company_id, user_id, kind, ref, input, status, error, updated_at) values ('sj_aaaaaaaaaaaaaaaaaaaa', $1, 'u', 'audit', 'a', '{}', 'failed', 'Connect Search Console first', now())")
        .bind(&co)
        .execute(&db)
        .await
        .expect("failed audit");
    assert_eq!(
        call(&app, "GET", "/api/search/audit", None).await.1["error"],
        "Connect Search Console first"
    );
    sqlx::query("insert into search_jobs (id, company_id, user_id, kind, ref, input, status, result, updated_at) values ('sj_bbbbbbbbbbbbbbbbbbbb', $1, 'u', 'audit', 'b', '{}', 'done', '{\"pages\":[]}', now() + interval '1 minute')")
        .bind(&co)
        .execute(&db)
        .await
        .expect("done audit");
    assert_eq!(
        call(&app, "GET", "/api/search/audit", None).await.1,
        json!({ "audit": { "pages": [] }, "running": null, "error": null }),
        "an older failure is hidden"
    );

    // ---- tracking and AI visibility ----
    assert_eq!(
        call(&app, "GET", "/api/search/tracking", None).await,
        (StatusCode::OK, json!({ "rows": [] }))
    );
    sqlx::query("insert into rank_checks (company_id, week, keyword, market, pos, url, features, depth, cost_usd) values ($1, date_trunc('week', now())::date, 'clm', 'us-en', 3, 'https://larkfield.example/', '[{\"name\":\"Videos\",\"you\":false}]', 20, 0.0003)")
        .bind(&co)
        .execute(&db)
        .await
        .expect("rank");
    let (_, t) = call(&app, "GET", "/api/search/tracking", None).await;
    let row = &t["rows"][0];
    assert_eq!(
        (
            row["keyword"].as_str(),
            row["pos"].as_i64(),
            row["depth"].as_i64()
        ),
        (Some("clm"), Some(3), Some(20))
    );
    assert!(
        row["checked_at"].as_str().is_some_and(|c| c.ends_with('Z')),
        "{row}"
    );
    assert!(row.get("cost_usd").is_none(), "no cost to the browser");
    let (st, a) = call(&app, "GET", "/api/search/ai-visibility", None).await;
    assert_eq!(
        (st, a["rows"].clone(), a["progress"].clone()),
        (StatusCode::OK, json!([]), json!({ "done": 0, "total": 0 }))
    );
    assert!(a["week"].as_str().is_some_and(|w| w.len() == 10));
    assert_eq!(
        call(&app, "POST", "/api/search/ai-visibility", None).await,
        err(400, "Add your website first")
    );
    let save = |doc: Value| {
        let db = db.clone();
        let co = co.clone();
        async move {
            sqlx::query("insert into company_state (company_id, key, doc) values ($1, 'search', $2) on conflict (company_id, key) do update set doc = excluded.doc")
                .bind(&co)
                .bind(doc)
                .execute(&db)
                .await
                .expect("doc");
        }
    };
    save(json!({ "context": { "site": "larkfield.example", "company": "Larkfield", "country": "United States" } })).await;
    assert_eq!(
        call(&app, "POST", "/api/search/ai-visibility", None).await,
        err(400, "Add a prompt first")
    );

    // ---- suggestions from what we know (no Search Console, no snapshots) ----
    assert_eq!(
        call(&app, "POST", "/api/search/suggest", None).await,
        err(400, "Tell us what you sell first (Company › Brand)")
    );
    save(json!({
        "context": { "site": "https://www.larkfield.example/", "company": "Larkfield", "country": "United States", "offerings": ["Contract renewal reminders"], "buyers": "finance teams" },
        "competitors": [{ "domain": "off.example", "on": false }, { "domain": "foliodesk.example" }],
        "prompts": [{ "id": "p1", "text": "Best contract renewal reminder software?" }],
        "topics": [{ "name": "Renewals", "on": true }],
    }))
    .await;
    let (st, sg) = call(&app, "GET", "/api/search/suggest", None).await;
    assert_eq!(st, StatusCode::OK, "{sg}");
    assert_eq!(sg["searchConsole"], false);
    assert!(
        sg["prompts"].as_array().is_some_and(|p| !p.is_empty()
            && p.iter()
                .all(|x| x["text"].is_string() && x["from"].is_string())),
        "{sg}"
    );
    let (_, ks) = call(&app, "GET", "/api/search/suggest?for=keywords", None).await;
    assert!(
        ks["starters"].as_array().is_some_and(|s| !s.is_empty()),
        "{ks}"
    );
    let want = gtm_areas::search::routes::suggest_input(
        &crate::api::Api::from_env(db.clone()).search,
        &co,
    )
    .await
    .expect("input");
    assert_eq!(
        want["competitors"],
        json!(["foliodesk.example", "off.example"]),
        "switched-on competitors first"
    );
    assert_eq!(want["site"], "larkfield.example");
    let (st, _) = call(&app, "POST", "/api/search/suggest", None).await;
    assert_eq!(
        st,
        StatusCode::SERVICE_UNAVAILABLE,
        "writing prompts needs the writing jobs (still Node)"
    );

    // ---- competitors: this month and the one before, our site first ----
    assert_eq!(
        call(&app, "GET", "/api/search/competitors", None).await,
        (
            StatusCode::OK,
            json!({ "period": null, "previous": null, "running": false, "progress": null, "markets": [] })
        )
    );
    for (domain, period, mine, nonbrand) in [
        ("larkfield.example", "2026-01", true, 10),
        ("foliodesk.example", "2026-01", false, 500),
        ("zephro.example", "2026-01", false, 900),
        ("foliodesk.example", "2025-12", false, 400),
    ] {
        let kws = json!([{ "k": "folio", "brand": true, "t": 99 }, { "k": "renewals", "t": 5, "sv": 50 }, { "k": "reminders", "t": 9, "sv": 90 }]);
        sqlx::query("insert into competitor_snapshots (company_id, market, domain, period, mine, metrics, keywords, pages) values ($1, 'United States', $2, $3, $4, $5, $6, '[]')")
            .bind(&co)
            .bind(domain)
            .bind(period)
            .bind(mine)
            .bind(json!({ "nonbrand": nonbrand }))
            .bind(kws)
            .execute(&db)
            .await
            .expect("snapshot");
    }
    let (_, c) = call(&app, "GET", "/api/search/competitors", None).await;
    assert_eq!(
        (c["period"].as_str(), c["previous"].as_str()),
        (Some("2026-01"), Some("2025-12"))
    );
    let sites = c["markets"][0]["sites"].as_array().expect("sites");
    let order: Vec<&str> = sites
        .iter()
        .map(|s| s["domain"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(
        order,
        ["larkfield.example", "zephro.example", "foliodesk.example"]
    );
    assert_eq!(sites[2]["prev"], json!({ "nonbrand": 400 }));
    assert_eq!(
        sites[1]["keywords"]
            .as_array()
            .map(|k| k.iter().map(|x| x["k"].clone()).collect::<Vec<_>>()),
        Some(vec![json!("reminders"), json!("renewals")]),
        "brand searches left out, by traffic"
    );
    let (_, sg) = call(&app, "GET", "/api/search/suggest?for=keywords", None).await;
    assert!(sg["starters"].is_array());
    sqlx::query("insert into pipeline.task_owner (task, owner) values ('competitor_research', 'rust') on conflict (task) do update set owner = 'rust'").execute(&db).await.expect("owner");
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/search/competitors",
            Some(r#"{"domains":["a.example",3],"markets":"x"}"#)
        )
        .await,
        (StatusCode::OK, json!({ "queued": true }))
    );
    let payload: Value = sqlx::query_scalar(
        "select payload from pipeline.job_queue where task = 'competitor_research' and key = $1",
    )
    .bind(format!("competitors:{co}"))
    .fetch_one(&db)
    .await
    .expect("job");
    assert_eq!(payload["domains"], json!(["a.example", "3"]));
    assert!(payload.get("markets").is_none() && payload["companyId"] == co.as_str());

    // ---- domain checks and empty states on the read-only views ----
    let no_site = (
        StatusCode::BAD_REQUEST,
        json!({ "error": "Add your website first", "code": "no_site" }),
    );
    assert_eq!(
        call(&app, "GET", "/api/search/performance?domain=nope", None).await,
        no_site
    );
    assert_eq!(
        call(&app, "GET", "/api/search/bing?domain=", None).await,
        no_site
    );
    assert_eq!(
        call(&app, "GET", "/api/search/readiness?domain=x", None).await,
        no_site
    );
    assert_eq!(
        call(
            &app,
            "GET",
            "/api/search/readiness?domain=https://www.larkfield.example/a&cached=1",
            None
        )
        .await,
        (StatusCode::OK, json!({ "data": null }))
    );
    assert_eq!(
        call(
            &app,
            "POST",
            "/api/search/readiness",
            Some(r#"{"domain":"larkfield.example","fix":"css"}"#)
        )
        .await,
        err(400, "Bad request")
    );
    let (st, p) = call(
        &app,
        "GET",
        "/api/search/performance?domain=larkfield.example&range=28d",
        None,
    )
    .await;
    // The chat-first app: not connected is an answer (200, connected: false), checked before the company's key.
    assert_eq!(st, StatusCode::OK, "{p}");
    assert_eq!(p["code"], "not_connected");
    assert_eq!(p["connected"], false);
    let (st, b) = call(
        &app,
        "GET",
        "/api/search/bing?domain=larkfield.example",
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{b}");
    assert_eq!(b["code"], "not_connected");
    assert_eq!(b["connected"], false);
}
