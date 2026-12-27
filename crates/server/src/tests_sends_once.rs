//!, the server's own sends: a published page, a newsletter and a hosted page each leave at most once, whatever
//! happens to the answer. The tool on the other side is a fake that takes the request and loses its answer (a 5xx).
//! These use only what the app had before the fix, so the same file runs on the old code, where each of them fails.
//! (Slack is in tests_slack, added tools in tests_added_tools, LinkedIn Ads in tests_abm_flow, areas in sends_once.)
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode},
};
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{any, body_partial_json, path},
};

pub(crate) async fn post(app: &Router, uri: &str, body: &Value) -> (StatusCode, Value) {
    let req = Request::builder()
        .method("POST")
        .uri(uri)
        .header("host", "app.test")
        .header("origin", "http://app.test")
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .expect("req");
    let r = app.clone().oneshot(req).await.expect("res");
    let st = r.status();
    let b = axum::body::to_bytes(r.into_body(), 1 << 22)
        .await
        .expect("body");
    (st, serde_json::from_slice(&b).unwrap_or(Value::Null))
}
pub(crate) fn lost() -> ResponseTemplate {
    ResponseTemplate::new(503).set_body_json(json!({ "message": "upstream timed out" }))
}
pub(crate) struct World {
    _pg: gtm_db::testing::TempPg,
    pub net: MockServer,
    pub app: Router,
}
pub(crate) async fn world(tool: &str) -> Option<World> {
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
    let net = MockServer::start().await;
    gtm_connections::keys::save(&db, &co, "ck_test")
        .await
        .expect("key");
    sqlx::query("insert into connections (company_id, tool_key, account_id, status) values ($1::uuid, $2, 'ca_1', 'active')")
        .bind(&co).bind(tool).execute(&db).await.expect("conn");
    let mut api = crate::api::Api::from_env(db);
    api.auth = Arc::new(gtm_auth::member::Auth::Local {
        workspace_id: Some(co),
    });
    api.search.ai = None;
    api.search.data = None;
    api.search.composio_base = net.uri();
    Some(World {
        _pg: pg,
        net,
        app: crate::api::routes(api, true),
    })
}
impl World {
    pub(crate) async fn hits(&self, f: impl Fn(&wiremock::Request, &Value) -> bool) -> usize {
        self.net
            .received_requests()
            .await
            .expect("requests")
            .iter()
            .filter(|r| f(r, &serde_json::from_slice(&r.body).unwrap_or(Value::Null)))
            .count()
    }
}

/// #6: GitHub opened the pull request and its answer was lost: publishing the same page again doesn't open another.
#[tokio::test]
async fn f06_a_page_is_published_once() {
    let Some(w) = world("github").await else {
        return;
    };
    let gh = "https://api.github.com/repos/team/site";
    for (end, data) in [
        ("/git/commits/base", json!({ "tree": { "sha": "tree" } })),
        ("/git/refs", json!({})),
        ("/git/blobs", json!({ "sha": "blob" })),
        ("/git/trees", json!({ "sha": "new-tree" })),
        ("/git/commits", json!({ "sha": "commit" })),
        (
            "",
            json!({ "default_branch": "main", "full_name": "team/site" }),
        ),
    ] {
        Mock::given(path("/api/v3/tools/execute/proxy"))
            .and(body_partial_json(
                json!({ "endpoint": format!("{gh}{end}") }),
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": data })))
            .mount(&w.net)
            .await;
    }
    Mock::given(path("/api/v3/tools/execute/proxy"))
        .and(body_partial_json(
            json!({ "endpoint": format!("{gh}/pulls"), "method": "POST" }),
        ))
        .respond_with(lost())
        .mount(&w.net)
        .await;
    Mock::given(path("/api/v3/tools/execute/proxy"))
        .respond_with(|r: &wiremock::Request| {
            let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
            let ep = b["endpoint"].as_str().unwrap_or("");
            if ep.contains("/git/ref/heads/") || ep.contains("/git/refs/heads/") {
                ResponseTemplate::new(200)
                    .set_body_json(json!({ "data": { "object": { "sha": "base" } } }))
            } else if ep.contains("/git/trees/") {
                // What's in the repository, read first so a page there is never written over.
                ResponseTemplate::new(200).set_body_json(
                    json!({ "data": { "tree": [{ "type": "blob", "path": "README.md" }] } }),
                )
            } else {
                lost()
            }
        })
        .with_priority(9)
        .mount(&w.net)
        .await;
    let b = json!({ "kind": "github", "pageId": "p1", "title": "New page", "markdown": format!("# New page\n\n{}", "word ".repeat(60)), "meta": "Meta",
        "settings": { "target": { "kind": "github", "found": true, "repo": "team/site", "folder": "content/blog", "branch": "main", "ext": "md", "filename": "slug", "frontMatter": { "title": "x" } } } });
    let prs = || {
        w.hits(|_, b| {
            b["method"] == "POST"
                && b["endpoint"]
                    .as_str()
                    .is_some_and(|e| e.ends_with("/pulls"))
        })
    };
    let (_, first) = post(&w.app, "/api/search/publish", &b).await;
    assert_eq!(prs().await, 1, "it reached GitHub: {first}");
    post(&w.app, "/api/search/publish", &b).await;
    assert_eq!(prs().await, 1, "a second pull request");
}

/// Kit took the scheduled broadcast and its answer was lost. The browser has no campaign id and says try
/// again: there is still one broadcast.
#[tokio::test]
async fn review12_4_a_newsletter_is_scheduled_once() {
    let Some(w) = world("kit").await else { return };
    Mock::given(any())
        .respond_with(|r: &wiremock::Request| {
            let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
            if b["method"] == "POST" {
                return lost();
            }
            ResponseTemplate::new(200)
                .set_body_json(json!({ "status": 200, "data": { "broadcasts": [] } }))
        })
        .mount(&w.net)
        .await;
    let at = (chrono::Utc::now() + chrono::Duration::hours(3)).to_rfc3339();
    let b = json!({ "action": "push", "tool": "kit", "issueId": "iss_1", "campaignId": "", "listId": "all", "subject": "December", "title": "December issue", "html": "<p>Hello</p>", "sendAt": at });
    let made = || {
        w.hits(|_, b| b["method"] == "POST" && b["endpoint"] == "https://api.kit.com/v4/broadcasts")
    };
    let (s, v) = post(&w.app, "/api/newsletter", &b).await;
    assert_ne!(s, StatusCode::OK, "{v}");
    assert_eq!(made().await, 1, "it reached Kit: {v}");
    let (s, v) = post(&w.app, "/api/newsletter", &b).await;
    assert_ne!(s, StatusCode::OK, "{v}");
    assert_eq!(
        made().await,
        1,
        "a second broadcast for the same issue: {v}"
    );
}

/// #20: Publish starts an upload to slow storage, the page is unpublished, then the old upload carries on: the page
/// stays gone.
#[tokio::test]
async fn f20_an_old_upload_never_brings_a_page_back() {
    use gtm_areas::abm_lp::{edge, snapshot};
    let Some(t) = crate::tests_abm_lp::start_with("edge-once", |lp| {
        let mut env = (*lp.env).clone();
        env.edge = "cloudflare".into();
        lp.env = Arc::new(env);
    })
    .await
    else {
        return;
    };
    let lp = &t.api.lp;
    sqlx::query("insert into abm_lp_domains (company_id, host, status) values ($1, 'go.fernway.com', 'active')")
        .bind(&t.co).execute(&t.db).await.expect("host");
    let (st, v) = t
        .call(
            "POST",
            "/api/abm/lp/pages",
            json!({ "from": "template", "template": "report" }),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let id = v["page"]["id"].as_str().expect("id").to_owned();
    let live = |on: bool| {
        let (t, uri) = (&t, format!("/api/abm/lp/pages/{id}/publish"));
        async move { t.call("POST", &uri, json!({ "live": on })).await }
    };
    let (st, v) = live(true).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    let old = snapshot::snapshot_by_id(lp, &id)
        .await
        .expect("read")
        .expect("published");
    let key = edge::edge_key(
        "go.fernway.com",
        old["slug"].as_str().expect("slug"),
        "default",
    )
    .expect("key");
    let until = |want: bool| {
        let key = key.clone();
        async move {
            for _ in 0..100 {
                if edge::read_edge(lp, &key).await.is_some() == want {
                    return;
                }
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
            panic!("the page's file never became {want}");
        }
    };
    until(true).await;
    let (st, v) = live(false).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    until(false).await;
    // The upload that began before the unpublish gets its turn only now.
    edge::sync_snapshot(lp, &t.co, &old).await.expect("sync");
    assert!(
        edge::read_edge(lp, &key).await.is_none(),
        "the unpublished page is public again"
    );
}

/// A page sent to the site says so for everyone, not only in the tab that asked: it stayed "Publishing…" with its pull
/// request open. One that couldn't go says why.
#[tokio::test]
async fn a_published_page_keeps_what_the_site_answered() {
    let Some(w) = world("github").await else {
        return;
    };
    Mock::given(path("/api/v3/tools/execute/proxy"))
        .respond_with(|r: &wiremock::Request| {
            let b: Value = serde_json::from_slice(&r.body).unwrap_or_default();
            let ep = b["endpoint"].as_str().unwrap_or("");
            let data = if ep.ends_with("/pulls") && b["method"] == "POST" {
                if b["body"]["title"] == "Lost page" {
                    return lost();
                }
                json!({ "html_url": "https://github.com/team/site/pull/7", "number": 7 })
            } else if ep.contains("/pulls") {
                json!([])
            } else if ep.contains("/git/ref/heads/") || ep.contains("/git/refs/heads/") {
                json!({ "object": { "sha": "base" } })
            } else if ep.contains("/git/trees/") {
                json!({ "tree": [{ "type": "blob", "path": "README.md" }] })
            } else {
                json!({ "sha": "made", "tree": { "sha": "tree" }, "default_branch": "main", "full_name": "team/site" })
            };
            ResponseTemplate::new(200).set_body_json(json!({ "data": data }))
        })
        .mount(&w.net)
        .await;
    let db = gtm_db::connect(&w._pg.url, 1).await.expect("connect");
    let page = |id: &str| json!({ "id": id, "keyword": id, "state": "approved", "publish": { "kind": "github", "publishing": 1 }, "log": [], "versions": [] });
    sqlx::query("insert into company_state (company_id, key, doc) select id::text, 'search', $1 from workspaces")
        .bind(json!({ "context": { "site": "acme.com" }, "pages": [page("p1"), page("p2")] }))
        .execute(&db)
        .await
        .expect("state");
    for (id, title) in [("p1", "New page"), ("p2", "Lost page")] {
        let b = json!({ "kind": "github", "pageId": id, "title": title, "markdown": format!("# {title}\n\n{}", "word ".repeat(60)), "meta": "Meta",
            "settings": { "repo": "team/site", "target": { "kind": "github", "found": true, "repo": "team/site", "folder": "content/blog", "branch": "main", "ext": "md", "filename": "slug", "frontMatter": { "title": "x" } } } });
        post(&w.app, "/api/search/publish", &b).await;
    }
    let doc: Value = sqlx::query_scalar("select doc from company_state where key = 'search'")
        .fetch_one(&db)
        .await
        .expect("doc");
    let (sent, lost) = (&doc["pages"][0], &doc["pages"][1]);
    assert_eq!(
        (&sent["state"], &sent["publish"]["prNumber"]),
        (&json!("pr"), &json!(7)),
        "{sent}"
    );
    assert_eq!(lost["state"], "approved");
    assert!(lost["publish"]["publishing"].is_null(), "{lost}");
    assert!(lost["publish"]["checkError"].is_string(), "{lost}");
}
