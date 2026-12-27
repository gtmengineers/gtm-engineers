//! A test run: what a chat or the site read wrote shows on the screens, from one source, and a new company
//! never sees made-up numbers. Real Postgres, through the app's own view endpoints.
//! -: Chief › Dashboard on a company with no CRM is an empty state ("crm"), never the demo's $1.24M.
//! - One competitor list: Library, Search › Competitors and Settings › Competitors count the same ones.
//! - Major 6 / Library: a draft written in a chat lands on its agent's tab (`place`) and in the Library's Drafts; chat
//!   added ABM accounts and LinkedIn drafts are in the Library too.
use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use gtm_auth::member::Auth;
use serde_json::{Value, json};
use std::sync::Arc;
use tower::ServiceExt;

async fn get(app: &Router, url: &str, cookie: &str) -> (StatusCode, Value) {
    let r = app
        .clone()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(url)
                .header("host", "app.test")
                .header(header::COOKIE, cookie)
                .body(Body::empty())
                .expect("req"),
        )
        .await
        .expect("res");
    let st = r.status();
    let bytes = axum::body::to_bytes(r.into_body(), 4 << 20)
        .await
        .expect("body");
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

fn of_kind<'a>(lib: &'a Value, kind: &str) -> Vec<&'a Value> {
    lib["rows"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["kind"] == kind)
        .collect()
}

#[tokio::test]
async fn screens_read_what_the_chat_wrote_and_nothing_made_up() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Uxco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let ann = gtm_auth::own::user_by_email(&db, "ann@uxco.example", "Ann Owner")
        .await
        .expect("ann");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(&ann.id)
        .bind(&co)
        .execute(&db)
        .await
        .expect("role");
    let ca = format!(
        "gtm_sid={}",
        gtm_auth::own::start_session(&db, &ann.id)
            .await
            .expect("sid")
    );
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    let app = crate::api::routes(api.clone(), true);

    // no CRM → the honest empty state, no figures.
    let (s, d) = get(&app, "/api/v/chief.dashboard", &ca).await;
    assert_eq!(s, StatusCode::OK, "{d}");
    assert_eq!(d["summary"]["empty"], "crm", "{d}");
    assert_eq!(
        d["summary"]["stats"].as_array().map(Vec::len),
        Some(0),
        "{d}"
    );
    let text = d.to_string();
    for demo in ["1.24M", "310K", "HubSpot", "$412"] {
        assert!(!text.contains(demo), "demo figure {demo}: {text}");
    }

    // The site read's records hold a heading that isn't a company; Search's list (what Settings edits) holds
    // three real ones, one paused. Every screen counts the three.
    gtm_areas::b::records::put_list(
        &db,
        &co,
        "frame",
        "frame.COMPETITORS",
        &[json!({ "id": "x", "name": "Your infrastructure, set up", "domain": "" })],
    )
    .await
    .expect("frame competitors");
    let search = json!({ "competitors": [
        { "domain": "semrush.com", "name": "Semrush", "on": true },
        { "domain": "https://www.ahrefs.com/", "name": "Ahrefs", "on": true },
        { "domain": "peec.ai", "name": "Peec", "on": false },
    ] });
    sqlx::query(
        "insert into company_state (company_id, key, doc, version) values ($1, 'search', $2, 1)",
    )
    .bind(&co)
    .bind(&search)
    .execute(&db)
    .await
    .expect("search doc");
    let list = gtm_areas::b::search::competitor_list(&db, &co).await;
    assert_eq!(list.len(), 3, "{list:?}");
    assert_eq!(list[1]["domain"], "ahrefs.com");
    let (s, sc) = get(&app, "/api/v/search.competitors", &ca).await;
    assert_eq!(s, StatusCode::OK, "{sc}");
    assert_eq!(sc["summary"]["total"], 3, "{sc}");
    assert_eq!(sc["summary"]["watched"], 2, "{sc}");
    let (_, fc) = get(&app, "/api/v/frame.competitors", &ca).await;
    assert!(
        !fc.to_string().contains("Your infrastructure"),
        "a heading isn't a competitor: {fc}"
    );

    // A newsletter the Chief wrote in a chat belongs on Newsletter's tab.
    let now = chrono::Utc::now();
    gtm_areas::b::records::put(
        &db,
        &co,
        "chief",
        "frame.DRAFT",
        &[gtm_areas::b::records::Rec {
            key: "d-ux1".into(),
            doc: json!({ "value": { "id": "d-ux1", "agent": "chief", "kind": "email", "title": "Newsletter, Jan 7: Do this math before you renew", "body": "Hi all", "at": now.to_rfc3339(), "by": "ann" } }),
            sort: -(now.timestamp() as i32),
        }],
        false,
    )
    .await
    .expect("draft");
    let (_, drafts) = get(&app, "/api/v/chief.drafts", &ca).await;
    assert_eq!(drafts["rows"][0]["place"], "newsletter", "{drafts}");

    // ABM accounts a chat added (the table) and a LinkedIn draft (the gtm document) are in the Library.
    sqlx::query("insert into abm_accounts (id, company_id, domain, name, tier) values ('u1', $1, 'acme.com', 'Acme', 1), ('u2', $1, 'globex.com', 'Globex', 2)")
        .bind(&co)
        .execute(&db)
        .await
        .expect("accounts");
    let gtm = json!({ "social": { "posts": [{ "id": "p1", "title": "Seat or per call?", "state": "review", "text": "x" }] }, "newsletter": { "issues": [] } });
    sqlx::query(
        "insert into company_state (company_id, key, doc, version) values ($1, 'gtm', $2, 1)",
    )
    .bind(&co)
    .bind(&gtm)
    .execute(&db)
    .await
    .expect("gtm doc");

    let (s, lib) = get(&app, "/api/v/frame.library", &ca).await;
    assert_eq!(s, StatusCode::OK, "{lib}");
    assert_eq!(of_kind(&lib, "Competitors").len(), 3, "{lib}");
    assert_eq!(
        lib["summary"]["competitors"].as_array().map(Vec::len),
        Some(3),
        "{lib}"
    );
    let drafts = of_kind(&lib, "Drafts");
    assert!(
        drafts
            .iter()
            .any(|r| r["open"] == "draft:d-ux1" && r["by"] == "Newsletter"),
        "{lib}"
    );
    assert!(
        drafts
            .iter()
            .any(|r| r["name"] == "LinkedIn posts" && r["rows"] == 1),
        "{lib}"
    );
    let acc = of_kind(&lib, "Accounts");
    assert_eq!(
        acc.first().map(|a| a["rows"].clone()),
        Some(json!(2)),
        "{lib}"
    );
    // An empty landing-pages row isn't a "saved thing".
    assert!(of_kind(&lib, "Pages").is_empty(), "{lib}");
    // A change outside the frame's records is a new version (the screen doesn't keep a stale copy).
    let v1 = lib["version"].clone();
    sqlx::query("update company_state set doc = jsonb_set(doc, '{competitors,2,on}', 'true') where company_id = $1 and key = 'search'")
        .bind(&co)
        .execute(&db)
        .await
        .expect("switch on");
    let (_, lib2) = get(&app, &format!("/api/v/frame.library?since={v1}"), &ca).await;
    assert!(lib2.get("same").is_none(), "{lib2}");
}
