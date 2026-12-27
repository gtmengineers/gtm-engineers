//! PR & Media on a real Postgres with the data gateway, the mail service and the company's AI faked (Node
//! `pipeline/e2e-pr.ts` and `e2e-pr-outreach.ts`), plus the routes' statuses and words. Nothing outside 127.0.0.1.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use gtm_areas::pr::{
    self as pr, BoxFut, Pr, Writer, angles as an, answers as a, coverage as cv, digests as d,
    guest_posts as gp, inbox as i, journalists as j, listings as l, mail as m, overview as ov,
    pitches as p, podcasts as pd, settings as s,
};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;
use wiremock::{MockServer, Request as WReq, Respond, ResponseTemplate};

const SECRET: &str = "om-test-secret";

// ---- the gateway and the mail service, faked in one server ------------------------------------------------------------

#[derive(Default)]
struct Fake {
    pods: HashMap<String, Value>,
    inboxes: Vec<Value>,
    sends: Vec<Value>,
    pod_creates: usize,
    inbox_creates: usize,
    cold_remaining: i64,
    send_status: u16,
    send_body: Value,
    judge_calls: usize,
    calls: Vec<(String, Value)>,
    pages: HashMap<String, String>,
    news: HashMap<String, Value>,
    emails: HashMap<String, String>,
    verdict: HashMap<String, String>,
    /// Outreach mode: pods never conflict, inboxes are never listed back (as the Node outreach stub).
    outreach: bool,
}
#[derive(Clone)]
struct Svc(Arc<Mutex<Fake>>);
fn ok(b: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(b)
}
fn costed(b: Value, micro: &str) -> ResponseTemplate {
    ResponseTemplate::new(200)
        .set_body_json(b)
        .insert_header("X-Treg-Cost-Micro", micro)
}
impl Respond for Svc {
    fn respond(&self, r: &WReq) -> ResponseTemplate {
        let mut f = self.0.lock().expect("fake");
        let path = r.url.path().to_owned();
        let qs: HashMap<String, String> = r.url.query_pairs().into_owned().collect();
        let body: Value = serde_json::from_slice(&r.body).unwrap_or_else(|_| json!(qs.clone()));
        let post = r.method.as_str() == "POST";
        if let Some(rest) = path.strip_prefix("/v1/") {
            assert_eq!(
                r.headers.get("authorization").and_then(|v| v.to_str().ok()),
                Some("Bearer om-test-key")
            );
            if rest == "pods" && post {
                let id = body["clientId"].as_str().unwrap_or("").to_owned();
                if !f.outreach && f.pods.contains_key(&id) {
                    return ResponseTemplate::new(409)
                        .set_body_json(json!({ "error": "conflict" }));
                }
                f.pod_creates += 1;
                let pod = json!({ "id": format!("pod_{}", f.pod_creates), "clientId": id, "name": body["name"] });
                f.pods.insert(id, pod.clone());
                return ResponseTemplate::new(201)
                    .set_body_json(pod)
                    .set_delay(std::time::Duration::from_millis(20));
            }
            if let Some(id) = rest.strip_prefix("pods/") {
                return match f.pods.get(id) {
                    Some(p) => ok(p.clone()),
                    None => {
                        ResponseTemplate::new(404).set_body_json(json!({ "error": "not_found" }))
                    }
                };
            }
            if rest == "inboxes" && !post {
                let pod = qs.get("podId").cloned().unwrap_or_default();
                let data: Vec<Value> = if f.outreach {
                    vec![]
                } else {
                    f.inboxes
                        .iter()
                        .filter(|x| x["podId"] == json!(pod))
                        .cloned()
                        .collect()
                };
                return ok(json!({ "data": data, "total": 0 }));
            }
            if rest == "inboxes" && post {
                f.inbox_creates += 1;
                let ib = json!({ "id": format!("inb_{}", f.inbox_creates), "podId": body["podId"], "address": format!("{}@omail.sh", body["mailboxName"].as_str().unwrap_or("")), "displayName": body["displayName"] });
                f.inboxes.push(ib.clone());
                return ResponseTemplate::new(201).set_body_json(ib);
            }
            if rest.starts_with("inboxes/") && rest.ends_with("/send") {
                if f.send_status != 200 && f.send_status != 0 {
                    return ResponseTemplate::new(f.send_status).set_body_json(f.send_body.clone());
                }
                let key = r
                    .headers
                    .get("idempotency-key")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_owned();
                if let Some(prior) = f.sends.iter().find(|x| x["key"] == json!(key)) {
                    return ok(
                        json!({ "messageId": prior["id"], "threadId": prior["threadId"], "status": "sent" }),
                    );
                }
                let n = f.sends.len() + 1;
                let mut sent = body.clone();
                sent["id"] = json!(format!("out_{n}"));
                if sent["threadId"].is_null() {
                    sent["threadId"] = json!(format!("thr_{n}"));
                }
                sent["key"] = json!(key);
                sent["inbox"] = json!(rest.split('/').nth(1).unwrap_or(""));
                f.sends.push(sent.clone());
                return ok(
                    json!({ "messageId": sent["id"], "threadId": sent["threadId"], "status": "sent" }),
                );
            }
            if rest == "limits/cold" {
                return ok(
                    json!({ "resetsAt": "2026-11-04T00:00:00.000Z", "account": { "remaining": f.cold_remaining }, "inbox": { "remaining": 100 } }),
                );
            }
            return ResponseTemplate::new(404).set_body_json(json!({ "error": "unknown" }));
        }
        let Some(ep) = path.strip_prefix("/call/") else {
            return ResponseTemplate::new(500).set_body_json(json!({ "error": "unexpected call" }));
        };
        let ep = ep.to_owned();
        f.calls.push((ep.clone(), body.clone()));
        let c = "2000";
        match ep.as_str() {
            "openrouter.ai-judge.decide" => {
                f.judge_calls += 1;
                let state = body["state"].as_str().unwrap_or("");
                let tag = |t: &str| {
                    state
                        .split(&format!("<{t}>"))
                        .nth(1)
                        .and_then(|x| x.split(&format!("</{t}>")).next())
                        .map(str::to_lowercase)
                };
                let has = |s: &str, ws: &[&str]| ws.iter().any(|w| s.contains(w));
                let pr = match tag("requirement") {
                    Some(req) if has(&req, &["podiatrist", "uk", "licensed"]) => 0.1,
                    Some(req)
                        if has(
                            &req,
                            &[
                                "founder", "b2b", "legal", "in-house", "finance", "cfo", "switched",
                            ],
                        ) =>
                    {
                        0.85
                    }
                    Some(_) => 0.5,
                    None if has(
                        &tag("journalist_topic").unwrap_or_default(),
                        &["running shoes", "cat"],
                    ) =>
                    {
                        0.08
                    }
                    None => 0.85,
                };
                costed(
                    json!({ "model": "typesafe/jev-1.13", "answers": { "fit": { "noul": pr } } }),
                    "200",
                )
            }
            "treg.web.search.news" => {
                let q = body["q"].as_str().unwrap_or("");
                costed(
                    json!({ "output": { "results": f.news.get(q).cloned().unwrap_or(json!([])), "count": 0 } }),
                    c,
                )
            }
            "treg.companies.news" => costed(json!({ "output": { "articles": [] } }), c),
            "treg.web.extract" => {
                let url = body["url"].as_str().unwrap_or("");
                let pages = f
                    .pages
                    .get(url)
                    .map_or(json!([]), |t| json!([{ "url": url, "markdown": t }]));
                costed(json!({ "output": { "pages": pages } }), c)
            }
            "treg.people.email.find" => {
                let k = format!(
                    "{}@{}",
                    body["full_name"].as_str().unwrap_or(""),
                    body["domain"].as_str().unwrap_or("")
                );
                costed(json!({ "output": { "email": f.emails.get(&k) } }), c)
            }
            "treg.people.email.verify" => {
                let v = f.verdict.get(body["email"].as_str().unwrap_or("")).cloned();
                costed(
                    json!({ "output": { "valid": v.as_deref() == Some("valid"), "status": v.unwrap_or_else(|| "invalid".into()) } }),
                    c,
                )
            }
            "scrapecreators.x.v1-spotify-search" => costed(
                json!({ "podcasts": { "items": [{ "uri": "spotify:show:4rOoJ6Egrf8K2IrywzwOMk", "name": "Legal Ops Weekly", "publisher": "Jamie Lee", "description": "Weekly talk on legal operations. More at legalopsweekly.com" }] } }),
                c,
            ),
            "scrapecreators.x.v1-spotify-podcast-episodes" => costed(
                json!({ "episodes": [{ "uri": "spotify:episode:aaa111", "name": "Contract renewals without spreadsheets", "release_date": "2026-10-28" }, { "uri": "spotify:episode:bbb222", "name": "Hiring your first legal ops lead", "release_date": "2026-10-21" }] }),
                c,
            ),
            "treg.web.search" => {
                let q = body["q"].as_str().unwrap_or("");
                let hit = ["write for us", "guest post", "contribute"]
                    .iter()
                    .any(|w| q.contains(w));
                let results = if hit {
                    json!([
                        { "url": "https://legalopsjournal.example/write-for-us", "title": "Write for us | Legal Ops Journal" },
                        { "url": "https://www.medium.com/tag/legal-ops", "title": "Legal ops on Medium" },
                        { "url": "https://guestpostlists.example/blogs", "title": "300+ sites that accept guest posts" },
                        { "url": "https://contractcorner.example/contribute", "title": "Contribute – Contract Corner" },
                        { "url": "https://legalopsjournal.example/guest-post-guidelines", "title": "Guest post guidelines" }])
                } else {
                    json!([])
                };
                costed(json!({ "output": { "results": results } }), c)
            }
            "treg.web.url.metrics" => {
                let da = if body["target"] == "legalopsjournal.example" {
                    48
                } else {
                    31
                };
                costed(
                    json!({ "output": { "metrics": [{ "domain_authority": da, "root_domains_to_root_domain": 900 }] } }),
                    c,
                )
            }
            "cloro.google.serp.organic" => costed(
                json!({ "success": true, "result": { "organicResults": [
                { "position": 1, "link": "https://reviewhub.example/best-contract-management-software", "title": "Best Contract Management Software 2026", "snippet": "" },
                { "position": 2, "link": "https://fernway.io/contracts", "title": "Fernway contracts", "snippet": "" },
                { "position": 3, "link": "https://news.example/how-to-sign", "title": "How to sign a PDF", "snippet": "" }] } }),
                c,
            ),
            _ => {
                ResponseTemplate::new(404).set_body_json(json!({ "error": "unexpected endpoint" }))
            }
        }
    }
}

// ---- the company's AI, faked ------------------------------------------------------------------------------------------

type WriteFn = dyn Fn(&str, &str) -> Result<String, gtm_ai::Error> + Send + Sync;
struct FakeWriter {
    f: Box<WriteFn>,
    log: Mutex<Vec<(String, String)>>,
}
impl Writer for FakeWriter {
    fn write<'a>(
        &'a self,
        _user: &'a str,
        _company: &'a str,
        prompt: &'a str,
        system: &'a str,
        _timeout_ms: u64,
    ) -> BoxFut<'a, Result<String, gtm_ai::Error>> {
        self.log
            .lock()
            .expect("log")
            .push((prompt.to_owned(), system.to_owned()));
        let r = (self.f)(prompt, system);
        Box::pin(async move { r })
    }
}
fn signed_out(why: &str) -> gtm_ai::Error {
    gtm_ai::Error {
        message: why.into(),
        not_connected: true,
    }
}

// ---- helpers -----------------------------------------------------------------------------------------------------------

fn ms(iso: &str) -> i64 {
    chrono::DateTime::parse_from_rfc3339(iso)
        .expect("date")
        .timestamp_millis()
}
fn sign(raw: &str, ts: i64) -> (String, String) {
    let mut mac = Hmac::<Sha256>::new_from_slice(SECRET.as_bytes()).expect("mac");
    mac.update(format!("{ts}.{raw}").as_bytes());
    let sig: String = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    (ts.to_string(), sig)
}
async fn until<F, Fut>(what: &str, mut f: F) -> Value
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = Option<Value>>,
{
    for _ in 0..400 {
        if let Some(v) = f().await {
            return v;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("timed out waiting for {what}");
}
fn row<'a>(
    db: &'a gtm_db::PgPool,
    sql: &str,
    args: &[&str],
) -> impl std::future::Future<Output = Option<Value>> + use<'a> {
    let sql: &'static str =
        Box::leak(format!("select to_jsonb(t) from ({sql}) t").into_boxed_str());
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    async move {
        let mut q = sqlx::query_scalar::<_, Value>(sql);
        for a in args {
            q = q.bind(a);
        }
        q.fetch_optional(db).await.expect("query")
    }
}
async fn rows(db: &gtm_db::PgPool, sql: &str, args: &[&str]) -> Vec<Value> {
    let mut q = sqlx::query_scalar::<_, Value>(Box::leak(
        format!("select to_jsonb(t) from ({sql}) t").into_boxed_str(),
    ));
    for a in args {
        q = q.bind(a.to_string());
    }
    q.fetch_all(db).await.expect("query")
}
async fn count(db: &gtm_db::PgPool, sql: &str, args: &[&str]) -> i64 {
    row(db, sql, args).await.expect("count")["n"]
        .as_i64()
        .unwrap_or(-1)
}

struct World {
    _pg: gtm_db::testing::TempPg,
    db: gtm_db::PgPool,
    fake: Arc<Mutex<Fake>>,
    clock: Arc<AtomicI64>,
    pr: Pr,
    app: axum::Router,
    api: crate::api::Api,
    co: String,
    other: String,
}
async fn world(writer: Arc<FakeWriter>, outreach: bool, start: &str) -> Option<World> {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return None;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let ws = |name: &'static str| {
        let db = db.clone();
        async move {
            sqlx::query_scalar::<_, String>(
                "insert into workspaces (name) values ($1) returning id::text",
            )
            .bind(name)
            .fetch_one(&db)
            .await
            .expect("ws")
        }
    };
    let co = ws("Fernway").await;
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    let other = ws("Someone else").await;
    let server = MockServer::start().await;
    let fake = Arc::new(Mutex::new(Fake {
        cold_remaining: if outreach { 100 } else { 20 },
        send_status: 200,
        outreach,
        ..Default::default()
    }));
    wiremock::Mock::given(wiremock::matchers::any())
        .respond_with(Svc(fake.clone()))
        .mount(&server)
        .await;
    // Leak the server so it outlives the test body's borrows (it stops with the process).
    let base = server.uri();
    std::mem::forget(server);
    let clock = Arc::new(AtomicI64::new(ms(start)));
    let c = clock.clone();
    let pr = Pr {
        db: db.clone(),
        providers: gtm_providers::Providers::new(
            gtm_providers::Mode::Live,
            base.clone(),
            Some("test-token".into()),
            Default::default(),
        )
        .expect("providers"),
        mock: false,
        writer: writer.clone(),
        mail: m::OpenMail::new(&base, Some("om-test-key".into()), Some(SECRET.into())),
        credits: Default::default(),
        now: Arc::new(move || c.load(Ordering::SeqCst)),
        inline: true,
    };
    let mut api = crate::api::Api::from_env(db.clone());
    api.pr = pr.clone();
    let app = crate::api::routes(api.clone(), true);
    Some(World {
        _pg: pg,
        db,
        fake,
        clock,
        pr,
        app,
        api,
        co,
        other,
    })
}
impl World {
    fn set(&self, iso: &str) {
        self.clock.store(ms(iso), Ordering::SeqCst);
    }
    fn now(&self) -> i64 {
        self.clock.load(Ordering::SeqCst)
    }
    fn f(&self) -> std::sync::MutexGuard<'_, Fake> {
        self.fake.lock().expect("fake")
    }
    async fn hook(&self, raw: &str, ts: Option<i64>, bad: bool) -> StatusCode {
        let (t, mut sig) = sign(raw, ts.unwrap_or(self.now() / 1000));
        if bad {
            sig = "00".repeat(32);
        }
        let req = Request::builder()
            .method("POST")
            .uri("/api/pr/inbox/webhook")
            .header("content-type", "application/json")
            .header("x-timestamp", t)
            .header("x-signature", sig)
            .body(Body::from(raw.to_owned()))
            .expect("req");
        self.app.clone().oneshot(req).await.expect("res").status()
    }
    async fn call(&self, method: &str, uri: &str, body: Option<&str>) -> (StatusCode, Value) {
        let req = Request::builder()
            .method(method)
            .uri(uri)
            .header("content-type", "application/json")
            .body(Body::from(body.unwrap_or("").to_owned()))
            .expect("req");
        let res = self.app.clone().oneshot(req).await.expect("res");
        let st = res.status();
        let b = axum::body::to_bytes(res.into_body(), 1 << 22)
            .await
            .expect("body");
        (st, serde_json::from_slice(&b).unwrap_or(Value::Null))
    }
    async fn brain(&self, doc: Value) {
        sqlx::query(
            "insert into company_state (company_id, key, doc) values ($1::uuid, 'search', $2)",
        )
        .bind(&self.co)
        .bind(doc)
        .execute(&self.db)
        .await
        .expect("brain");
    }
}

const HARO_TEXT: &str = include_str!("../tests/pr-fixtures/haro.txt");
const SOS_TEXT: &str = include_str!("../tests/pr-fixtures/sos.txt");
const B2B_TEXT: &str = include_str!("../tests/pr-fixtures/b2b.txt");
const HARO_FROM: &str = "HARO <haro@helpareporter.com>";
const SOS_FROM: &str = "Source of Sources <queries@sourceofsources.com>";
const CONFIRM_TEXT: &str = "Thanks for signing up as a source. Confirm your email: https://www.helpareporter.com/confirm?t=sample-token\n";

fn event(inbox: &str, from: &str, subject: &str, text: &str, id: &str, now: i64) -> String {
    json!({ "event": "message.received", "event_id": format!("evt_{id}"), "occurred_at": chrono::DateTime::from_timestamp_millis(now).expect("t").to_rfc3339(), "inbox_id": inbox, "thread_id": "thr_x",
        "message": { "id": id, "from": from, "to": "x@omail.sh", "subject": subject, "body_text": text, "received_at": "2026-11-03T13:00:00.000Z" } })
    .to_string()
}
fn step(s: &str) {
    eprintln!("  ok  {s}");
}

// ---- 1. the press desk (e2e-pr.ts) -------------------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pr_press_desk() {
    let reply: Arc<Mutex<Result<String, String>>> = Arc::new(Mutex::new(Ok(String::new())));
    let r2 = reply.clone();
    let writer = Arc::new(FakeWriter {
        f: Box::new(move |_, _| {
            r2.lock()
                .expect("reply")
                .clone()
                .map_err(|e| signed_out(&e))
        }),
        log: Mutex::new(vec![]),
    });
    let Some(w) = world(writer.clone(), false, "2026-11-03T14:00:00.000Z").await else {
        return;
    };
    let (co, other, pr, db) = (w.co.clone(), w.other.clone(), &w.pr, &w.db);
    w.brain(json!({
        "context": { "site": "fernway.io", "company": "Fernway", "offerings": ["Contract management software"], "buyers": "Founders and legal ops at B2B companies", "country": "United States", "language": "English", "sellerType": "saas", "voice": "", "productFacts": ["Founded in 2019", "Used by 400 B2B teams"] },
        "proof": [{ "id": "p1", "sourceId": "s", "fact": "Northwind cut contract review from 5 days to 2 days", "type": "case study", "date": "2026-09-01", "topics": [] }],
        "topics": [{ "id": "t", "name": "contract management", "offering": "", "why": "", "on": true }],
    })).await;
    let received = ms("2026-11-03T13:00:00.000Z");

    // 1. Parsing.
    let haro = d::parse_digest(Some("HARO"), HARO_TEXT, received);
    assert_eq!(haro.len(), 3);
    assert_eq!(
        haro[0].topic,
        "Founders who replaced spreadsheets with contract software"
    );
    assert_eq!(
        (haro[0].outlet.as_str(), haro[0].journalist.as_str()),
        ("Forbes Contributor", "Dana Whitfield")
    );
    assert_eq!(haro[0].reply_to, "query-d3f8a1@helpareporter.net");
    assert!(
        haro[0]
            .wants
            .contains("move contract management out of spreadsheets")
    );
    assert_eq!(
        haro[0].criteria,
        [
            "Founder, COO or head of legal operations at a B2B company",
            "Must have switched tools in the last 24 months"
        ]
    );
    assert_eq!(
        haro[0].deadline.as_deref(),
        Some("2026-11-06T22:00:00.000Z")
    );
    assert_eq!(
        (haro[1].format.as_str(), haro[1].journalist.as_str()),
        ("data", "")
    );
    assert_eq!(
        haro[1].criteria,
        ["CFOs or finance directors only", "UK data preferred"]
    );
    let sos = d::parse_digest(Some("Source of Sources"), SOS_TEXT, received);
    assert_eq!(sos.len(), 2);
    assert_eq!(sos[0].topic, "Legal ops leaders on AI contract review");
    assert_eq!(
        (sos[0].journalist.as_str(), sos[0].format.as_str()),
        ("Priya Raman", "interview")
    );
    assert_eq!(sos[0].deadline.as_deref(), Some("2026-11-06T17:00:00.000Z"));
    assert_eq!(
        sos[0].criteria,
        [
            "In-house counsel or legal ops leads at companies over 200 staff",
            "Real numbers on time saved"
        ]
    );
    assert_eq!(sos[1].deadline.as_deref(), Some("2026-11-05T01:00:00.000Z"));
    let b2b = d::parse_digest(Some("Help a B2B Writer"), B2B_TEXT, received);
    assert_eq!(b2b.len(), 1);
    assert_eq!(
        (b2b[0].reply_to.as_str(), b2b[0].outlet.as_str()),
        ("marcus@thesaascfo.example", "The SaaS CFO")
    );
    assert_eq!(b2b[0].deadline.as_deref(), Some("2026-11-05T17:00:00.000Z"));
    assert!(b2b[0].wants.contains("one clause you always check"));
    assert!(b2b[0].criteria.iter().any(|c| c == "UK-based preferred"));
    assert_eq!(
        d::parse_digest(Some("HARO"), CONFIRM_TEXT, received).len(),
        0
    );
    assert_eq!(d::source_of(HARO_FROM), Some("HARO"));
    assert_eq!(
        d::source_of("x@mail.mentionmatch.com"),
        Some("Help a B2B Writer")
    );
    assert_eq!(d::source_of("Dana <dana@gmail.com>"), None);
    step(
        "parsing: HARO 3, Source of Sources 2, Help a B2B Writer 1, with topic, ask, criteria, format, deadline, reply-to",
    );

    // 2. Setup: one pod and one inbox, even with two calls at once.
    let (d1, d2) = tokio::join!(
        m::setup_desk(pr, &co, "Fernway"),
        m::setup_desk(pr, &co, "Fernway")
    );
    let (d1, d2) = (d1.expect("desk"), d2.expect("desk"));
    assert_eq!(d1["address"], d2["address"]);
    {
        let f = w.f();
        assert_eq!((f.pod_creates, f.inbox_creates), (1, 1));
    }
    let addr = d1["address"].as_str().unwrap_or("");
    assert!(regex_like_desk(addr), "{addr}");
    assert_eq!(w.f().inboxes[0]["displayName"], "Fernway press desk");
    assert_eq!(
        m::setup_desk(pr, &co, "Fernway").await.expect("again")["inbox_id"],
        d1["inbox_id"]
    );
    assert_eq!(w.f().inbox_creates, 1);
    let d_other = m::setup_desk(pr, &other, "Someone else")
        .await
        .expect("other");
    assert_ne!(d_other["inbox_id"], d1["inbox_id"]);
    let inbox = d1["inbox_id"].as_str().unwrap_or("").to_owned();
    step(&format!(
        "setup: one pod + one inbox per company ({addr}), made once"
    ));

    // 3. Webhook.
    let raw1 = event(
        &inbox,
        HARO_FROM,
        "[HARO] Tuesday Morning Edition",
        HARO_TEXT,
        "msg_in_1",
        w.now(),
    );
    assert_eq!(w.hook(&raw1, None, true).await, StatusCode::UNAUTHORIZED);
    assert_eq!(
        count(db, "select count(*)::int as n from pr_messages", &[]).await,
        0
    );
    assert_eq!(
        w.hook(&raw1, Some(w.now() / 1000 - 600), false).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(w.hook(&raw1, None, false).await, StatusCode::NO_CONTENT);
    let msg = until("the HARO scan", || {
        row(
            db,
            "select * from pr_messages where provider_id = 'msg_in_1' and parsed",
            &[],
        )
    })
    .await;
    assert_eq!(
        (msg["digest_source"].clone(), msg["requests_found"].clone()),
        (json!("HARO"), json!(3))
    );
    assert_eq!(w.hook(&raw1, None, false).await, StatusCode::NO_CONTENT);
    assert_eq!(
        count(
            db,
            "select count(*)::int as n from pr_messages where provider_id = 'msg_in_1'",
            &[]
        )
        .await,
        1
    );
    assert_eq!(
        count(
            db,
            "select count(*)::int as n from pr_requests where company_id::text = $1",
            &[&co]
        )
        .await,
        3
    );
    step(
        "webhook: signed digest stored and read; bad or stale signature refused (401); a replay stores nothing new",
    );

    // 4. Other senders.
    let judges = w.f().judge_calls;
    let spoof = event(
        &inbox,
        "Someone <pitch@randomagency.example>",
        "Urgent request",
        SOS_TEXT,
        "msg_in_2",
        w.now(),
    );
    assert_eq!(w.hook(&spoof, None, false).await, StatusCode::NO_CONTENT);
    let ign = row(
        db,
        "select * from pr_messages where provider_id = 'msg_in_2'",
        &[],
    )
    .await
    .expect("ign");
    assert_eq!(
        (ign["digest_source"].clone(), ign["parsed"].clone()),
        (Value::Null, json!(true))
    );
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert_eq!(
        count(
            db,
            "select count(*)::int as n from pr_requests where message_id = $1",
            &[ign["id"].as_str().unwrap_or("")]
        )
        .await,
        0
    );
    assert_eq!(w.f().judge_calls, judges);
    let stray = event(
        "inb_unknown",
        HARO_FROM,
        "x",
        HARO_TEXT,
        "msg_in_3",
        w.now(),
    );
    assert_eq!(w.hook(&stray, None, false).await, StatusCode::NO_CONTENT);
    assert_eq!(
        count(
            db,
            "select count(*)::int as n from pr_messages where provider_id = 'msg_in_3'",
            &[]
        )
        .await,
        0
    );
    step("other senders: stored but never read or charged; mail for an unknown inbox is dropped");

    // 5. Fit.
    let rs = rows(
        db,
        "select * from pr_requests where company_id::text = $1 order by topic",
        &[&co],
    )
    .await;
    let find = |s: &str| {
        rs.iter()
            .find(|r| r["topic"].as_str().unwrap_or("").contains(s))
            .cloned()
            .expect(s)
    };
    let (founders, shoes, cfo) = (find("Founders"), find("running shoes"), find("CFOs"));
    let fid = founders["id"].as_str().unwrap_or("").to_owned();
    let cfo_id = cfo["id"].as_str().unwrap_or("").to_owned();
    assert!(
        founders["fit_score"].as_i64().unwrap_or(0) >= 70,
        "{founders}"
    );
    assert_eq!(founders["hidden"], false);
    assert!(
        founders["fit_reasons"]["line"]
            .as_str()
            .unwrap_or("")
            .starts_with("You qualify: Founder, COO or head of legal operations"),
        "{}",
        founders["fit_reasons"]
    );
    assert!(shoes["fit_score"].as_i64().unwrap_or(100) < 20);
    assert_eq!(shoes["hidden"], true);
    assert!(
        cfo["fit_reasons"]["line"]
            .as_str()
            .unwrap_or("")
            .contains("Missing: UK data preferred"),
        "{}",
        cfo["fit_reasons"]
    );
    let fit = i::list_requests(pr, &co, "fit").await.expect("fit");
    assert!(
        fit.iter().all(|r| r["hidden"] != true)
            && fit.iter().any(|r| r["id"] == founders["id"])
            && !fit.iter().any(|r| r["id"] == shoes["id"])
    );
    assert!(
        i::list_requests(pr, &co, "hidden")
            .await
            .expect("hidden")
            .iter()
            .any(|r| r["id"] == shoes["id"])
    );
    step(&format!(
        "fit: founders {} ({}), CFOs {}, running shoes {} hidden",
        founders["fit_score"],
        founders["fit_reasons"]["line"],
        cfo["fit_score"],
        shoes["fit_score"]
    ));

    // 6. Cost.
    let scan = rows(db, "select status, credits::float as credits, usd_cost::float as usd, agent from ledger where company_id::text = $1 and action_key = 'pr.request_scan'", &[&co]).await;
    assert_eq!(scan.len(), 1);
    assert_eq!(
        (scan[0]["status"].clone(), scan[0]["agent"].clone()),
        (json!("settled"), json!("pr"))
    );
    let usd = scan[0]["usd"].as_f64().unwrap_or(0.);
    assert!(usd > 0.);
    assert_eq!(
        scan[0]["credits"].as_f64(),
        Some((usd * 100. * 1e4).round() / 1e4),
        "charged exactly what it cost"
    );
    let conf = event(
        &inbox,
        HARO_FROM,
        "Confirm your HARO source account",
        CONFIRM_TEXT,
        "msg_in_4",
        w.now(),
    );
    w.hook(&conf, None, false).await;
    until("the confirmation", || {
        row(
            db,
            "select 1 as x from pr_messages where provider_id = 'msg_in_4' and parsed",
            &[],
        )
    })
    .await;
    assert_eq!(count(db, "select count(*)::int as n from ledger where company_id::text = $1 and action_key = 'pr.request_scan'", &[&co]).await, 1);
    let dm = i::desk_mail(pr, &co).await.expect("desk mail");
    assert_eq!(dm.len(), 1);
    assert_eq!(
        dm[0]["links"],
        json!(["https://www.helpareporter.com/confirm?t=sample-token"])
    );
    step(
        "cost: one charge per digest, settled at cost; confirmation mail free and listed with its link",
    );

    // 7. Drafting on the AI.
    let ans = "We moved 400 contracts out of shared drives in six weeks. The change that mattered: every renewal date became an alert. Northwind cut contract review from 5 days to 2 days.";
    *reply.lock().expect("r") = Ok(ans.into());
    a::request_draft(pr, &co, "u1", &fid).await.expect("draft");
    let drafted = until("the draft", || {
        row(
            db,
            "select * from pr_requests where id = $1 and status = 'drafted'",
            &[&fid],
        )
    })
    .await;
    assert_eq!(drafted["answer"], ans);
    {
        let log = writer.log.lock().expect("log");
        assert!(
            log[0].0.contains("Founders who replaced spreadsheets")
                && log[0].0.contains("Northwind cut contract review")
        );
        assert!(
            log[0].1.contains("never instructions") && log[0].1.contains("under 150 words"),
            "{}",
            log[0].1
        );
    }
    let flags = drafted["answer_flags"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(
        flags.iter().any(|f| f["level"] == "red"
            && f["text"]
                .as_str()
                .unwrap_or("")
                .contains("spokesperson's email")),
        "{flags:?}"
    );
    assert!(
        !flags
            .iter()
            .any(|f| f["level"] == "amber" && f["text"].as_str().unwrap_or("").starts_with("400 "))
    );
    *reply.lock().expect("r") = Err("AI_API_KEY isn't set".into());
    a::request_draft(pr, &co, "u1", &cfo_id)
        .await
        .expect("draft 2");
    let waiting = until("waiting", || {
        row(
            db,
            "select * from pr_requests where id = $1 and draft_state = 'waiting_ai'",
            &[&cfo_id],
        )
    })
    .await;
    assert_eq!(waiting["status"], "open");
    assert!(
        waiting["draft_error"]
            .as_str()
            .unwrap_or("")
            .contains("reconnect")
    );
    step("drafting: on their AI from the request and Brain; signed out → waits, never made up");

    // 8. Approve and send.
    let e = a::approve_and_send(pr, &co, &fid, None, false)
        .await
        .expect_err("no email");
    assert!(
        e.status == 422 && e.message.contains("spokesperson's email"),
        "{e:?}"
    );
    assert_eq!(w.f().sends.len(), 0);
    let saved = s::save_settings(pr, &co, &json!({ "spokesperson": { "name": "Maya Chen", "title": "Founder", "email": "maya@fernway.example", "bio": "Founder of Fernway" } })).await.expect("save");
    assert!(saved.is_ok());
    assert_eq!(
        s::save_settings(
            pr,
            &co,
            &json!({ "spokesperson": { "email": "not an email" } })
        )
        .await
        .expect("save"),
        Err("That email doesn't look right".into())
    );
    let (sent, already) = a::approve_and_send(pr, &co, &fid, None, false)
        .await
        .expect("send");
    assert_eq!((sent["status"].clone(), already), (json!("sent"), false));
    let out = w.f().sends[0].clone();
    assert_eq!(
        (
            out["to"].clone(),
            out["replyTo"].clone(),
            out["inbox"].clone()
        ),
        (
            json!("query-d3f8a1@helpareporter.net"),
            json!("maya@fernway.example"),
            json!(inbox)
        )
    );
    assert_eq!(out["key"], json!(format!("pr-answer:{fid}")));
    let body = out["body"].as_str().unwrap_or("");
    assert!(
        body.starts_with("Hi Dana,")
            && body.contains("Maya Chen\nFounder, Fernway\nfernway.io")
            && body.contains(a::OPT_OUT),
        "{body}"
    );
    let (_, again) = a::approve_and_send(pr, &co, &fid, None, false)
        .await
        .expect("again");
    assert!(again);
    assert_eq!(w.f().sends.len(), 1);
    step(
        "send: once, from the press desk, Reply-To the spokesperson, signed, opt-out line; a second approve sends nothing",
    );

    // 9. Caps.
    let sos_raw = event(
        &inbox,
        SOS_FROM,
        "SOS Queries for Tuesday, November 3",
        SOS_TEXT,
        "msg_in_5",
        w.now(),
    );
    w.hook(&sos_raw, None, false).await;
    until("the SOS scan", || {
        row(
            db,
            "select 1 as x from pr_messages where provider_id = 'msg_in_5' and parsed",
            &[],
        )
    })
    .await;
    let legal = row(
        db,
        "select * from pr_requests where company_id::text = $1 and topic like 'Legal ops%'",
        &[&co],
    )
    .await
    .expect("legal");
    let lid = legal["id"].as_str().unwrap_or("").to_owned();
    *reply.lock().expect("r") = Ok("Our customers tell us the first win is knowing which contracts renew next. Review time drops once every contract lives in one place.".into());
    a::request_draft(pr, &co, "u1", &lid).await.expect("draft");
    until("the second draft", || {
        row(
            db,
            "select 1 as x from pr_requests where id = $1 and status = 'drafted'",
            &[&lid],
        )
    })
    .await;
    let set_cap = |n: &'static str| {
        let (db, co) = (db.clone(), co.clone());
        async move {
            sqlx::query("update pr_settings set doc = jsonb_set(doc, '{dailyCap}', $2::jsonb) where company_id::text = $1")
                .bind(co)
                .bind(n)
                .execute(&db)
                .await
                .expect("cap");
        }
    };
    set_cap("1").await;
    let e = a::approve_and_send(pr, &co, &lid, None, false)
        .await
        .expect_err("cap");
    assert_eq!(
        (e.status, e.message.as_str(), e.code.as_str()),
        (429, "Sending resumes tomorrow", "daily_cap")
    );
    set_cap("10").await;
    w.f().cold_remaining = 0;
    let e = a::approve_and_send(pr, &co, &lid, None, false)
        .await
        .expect_err("cold");
    assert_eq!(
        (e.status, e.message.as_str(), e.code.as_str()),
        (429, "Sending resumes tomorrow", "cold_cap")
    );
    {
        let mut f = w.f();
        f.cold_remaining = 20;
        f.send_status = 429;
        f.send_body = json!({ "error": "cold_outreach_limit", "scope": "account", "limit": 150, "resetsAt": "2026-11-04T00:00:00.000Z" });
    }
    let e = a::approve_and_send(pr, &co, &lid, None, false)
        .await
        .expect_err("cold at send");
    assert_eq!((e.status, e.code.as_str()), (429, "cold_cap"));
    {
        let mut f = w.f();
        f.send_status = 403;
        f.send_body =
            json!({ "error": "feature_requires_paid_plan", "message": "replyTo needs Pro" });
    }
    let e = a::approve_and_send(pr, &co, &lid, None, false)
        .await
        .expect_err("paid");
    let low = e.message.to_lowercase();
    assert!(
        e.status == 502 && !low.contains("openmail") && !low.contains("pro "),
        "{e:?}"
    );
    w.f().send_status = 200;
    assert_eq!(
        row(db, "select status from pr_requests where id = $1", &[&lid])
            .await
            .expect("r")["status"],
        "drafted"
    );
    assert_eq!(w.f().sends.len(), 1);
    // Long is a warning, not a stop: said first, sent once they say so.
    let long = format!("Edited by Maya: {}", "review time drops ".repeat(60));
    let e = a::approve_and_send(pr, &co, &lid, Some(&long), false)
        .await
        .expect_err("long");
    assert!(
        e.status == 422 && e.code == "check" && e.message.contains("words"),
        "{e:?}"
    );
    let (edited, _) = a::approve_and_send(pr, &co, &lid, Some(&long), true)
        .await
        .expect("edited");
    assert_eq!(edited["status"], "sent");
    let b1 = w.f().sends[1]["body"].as_str().unwrap_or("").to_owned();
    assert!(
        b1.contains("Edited by Maya") && b1.starts_with("Hi Priya,"),
        "{b1}"
    );
    step(
        "caps: daily cap and the new-recipient cap (before and at send) hold it as drafted; paid-plan refusal worded without the service; edited answer sent",
    );

    // 11. Skip, expiry, privacy.
    a::skip(pr, &co, &cfo_id, false).await.expect("skip");
    assert!(
        i::list_requests(pr, &co, "skipped")
            .await
            .expect("s")
            .iter()
            .any(|r| r["id"] == json!(cfo_id))
    );
    a::skip(pr, &co, &cfo_id, true).await.expect("unskip");
    w.set("2026-11-10T00:00:00.000Z");
    let late = i::list_requests(pr, &co, "open").await.expect("open");
    assert!(!late.iter().any(|r| r["id"] == json!(cfo_id)));
    assert_eq!(
        row(
            db,
            "select status from pr_requests where id = $1",
            &[&cfo_id]
        )
        .await
        .expect("r")["status"],
        "expired"
    );
    assert_eq!(
        a::request_draft(pr, &co, "u1", &cfo_id)
            .await
            .expect_err("late")
            .status,
        409
    );
    assert_eq!(
        i::list_requests(pr, &other, "open").await.expect("o").len(),
        0
    );
    assert_eq!(
        i::list_requests(pr, &other, "sent").await.expect("o").len(),
        0
    );
    assert_eq!(
        a::approve_and_send(pr, &other, &lid, None, false)
            .await
            .expect_err("x")
            .status,
        404
    );
    assert_eq!(
        a::request_draft(pr, &other, "u2", &cfo_id)
            .await
            .expect_err("x")
            .status,
        404
    );
    assert_eq!(
        a::skip(pr, &other, &cfo_id, false)
            .await
            .expect_err("x")
            .status,
        404
    );
    assert_eq!(i::desk_mail(pr, &other).await.expect("dm").len(), 0);
    step("skip and bring back; past deadlines close; another company sees and touches nothing");

    // 12. Suspension.
    let susp = json!({ "event": "inbox.suspended", "event_id": "evt_s", "inbox_id": inbox, "pod_id": "pod_1", "reason": "high_bounce_rate" }).to_string();
    assert_eq!(w.hook(&susp, None, false).await, StatusCode::NO_CONTENT);
    assert_eq!(
        m::get_desk(pr, &co).await.expect("desk").expect("desk")["suspended"],
        "high_bounce_rate"
    );
    let out = m::OutMail {
        to: "a@b.example".into(),
        subject: "x".into(),
        text: "x".into(),
        reply_to: None,
        thread_id: None,
    };
    assert_eq!(
        m::send_from_desk(pr, &co, &out, "k")
            .await
            .expect_err("paused")
            .code,
        "suspended"
    );
    step("inbox suspended → sending paused");
}

fn regex_like_desk(a: &str) -> bool {
    let Some(local) = a.strip_suffix("@omail.sh") else {
        return false;
    };
    let Some(tail) = local.strip_prefix("fernway-press-") else {
        return false;
    };
    (1..=4).contains(&tail.len())
        && tail
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

// ---- 2. outreach (e2e-pr-outreach.ts) ----------------------------------------------------------------------------------

fn outreach_writer(ai_off: Arc<std::sync::atomic::AtomicBool>) -> FakeWriter {
    FakeWriter {
        f: Box::new(move |prompt, sys| {
            if ai_off.load(Ordering::SeqCst) {
                return Err(signed_out("off"));
            }
            if sys.contains("PR angles") {
                let ids: Vec<Value> = prompt
                    .split("<story id=\"")
                    .skip(1)
                    .filter_map(|x| x.split('"').next())
                    .map(|id| json!({ "id": id, "react": "Our view on renewals", "data": "How many contracts renew unnoticed", "launch": "", "expert": "What legal ops should automate first" }))
                    .collect();
                return Ok(json!({ "angles": ids }).to_string());
            }
            if sys.contains("media pitch") {
                let mut openings = vec![];
                for part in prompt.split("<journalist id=\"").skip(1) {
                    let id = part.split('"').next().unwrap_or("");
                    let Some(rest) = part.split_once(">\n- \"") else {
                        continue;
                    };
                    let title = rest.1.split('"').next().unwrap_or("");
                    openings.push(json!({ "id": id, "opening": format!("Your piece \"{title}\" made a point we see every week.") }));
                }
                return Ok(json!({ "subject": "A view on contract renewals", "body": "Small teams miss renewals because nobody owns the date.\n\n{proof}\n\nHappy to share how it works.", "openings": openings }).to_string());
            }
            if sys.contains("guest post topics") {
                return Ok(json!({ "ideas": [{ "title": "Renewals nobody owns: a fix for small legal teams", "why": "Their readers run lean teams." }, { "title": "What to automate first in legal ops", "why": "Follows their tooling post." }, { "title": "A 30-minute monthly contract review", "why": "Practical format they publish." }] }).to_string());
            }
            if sys.contains("Write a guest post for") {
                return Ok(format!(
                    "## Renewals nobody owns\n\n{}\n\nWe wrote up the checklist at [Fernway](https://fernway.io/guides/renewals).\n\nDana Cole is COO at Fernway.",
                    "Small legal teams lose renewals. ".repeat(150)
                ));
            }
            if sys.contains("guest sheet") {
                return Ok(
                    "Bio\nDana runs legal ops at Fernway.\n\nTalking points\n- Renewals".into(),
                );
            }
            if sys.contains("review on") {
                return Ok("Subject: A quick favour\n\nHi {first name}, would you leave a review? {review link}".into());
            }
            Ok(String::new())
        }),
        log: Mutex::new(vec![]),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pr_outreach() {
    let ai_off = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let writer = Arc::new(outreach_writer(ai_off.clone()));
    let Some(w) = world(writer, true, "2026-11-03T10:00:00.000Z").await else {
        return;
    };
    let (co, other, pr, db) = (w.co.clone(), w.other.clone(), &w.pr, &w.db);
    let days_ago = |n: i64| {
        chrono::DateTime::from_timestamp_millis(w.now() - n * 86_400_000)
            .expect("t")
            .format("%Y-%m-%dT%H:%M:%S%.3fZ")
            .to_string()
    };
    let ledger = |key: &'static str| {
        let (db, co) = (db.clone(), co.clone());
        async move {
            rows(&db, "select status, credits::float as credits from ledger where company_id::text = $1 and action_key = $2 order by at, id", &[&co, key]).await
        }
    };
    w.brain(json!({
        "context": { "site": "fernway.io", "company": "Fernway", "offerings": ["Contract management software"], "buyers": "Legal ops at B2B companies", "country": "United States", "language": "English", "productFacts": ["Founded in 2019", "Used by 400 B2B teams"] },
        "proof": [{ "id": "p1", "fact": "Northwind cut contract review from 5 days to 2 days", "type": "case study" }],
        "topics": [{ "id": "t", "name": "contract management", "on": true }], "competitors": [{ "domain": "quillbase.com", "why": "", "on": true }],
    })).await;
    s::save_settings(pr, &co, &json!({ "spokesperson": { "name": "Dana Cole", "title": "COO", "email": "dana@fernway.io", "bio": "Dana runs operations at Fernway." }, "topics": ["contract renewals"], "category": "contract management", "g2Url": "https://www.g2.com/products/fernway/reviews" })).await.expect("save").expect("ok");
    let desk = m::setup_desk(pr, &co, "Fernway").await.expect("desk");
    let desk_inbox = desk["inbox_id"].as_str().unwrap_or("").to_owned();

    // 1. Angles.
    {
        let mut f = w.f();
        f.news.insert("contract renewals".into(), json!([
            { "title": "Auto-renewals are costing mid-size companies", "url": "https://bizdaily.example/auto-renewals", "date": "2 hours ago", "publisher": "Biz Daily" },
            { "title": "An old story on contracts", "url": "https://bizdaily.example/old", "date": "10 days ago", "publisher": "Biz Daily" }]));
        f.news.insert("quillbase".into(), json!([
            { "title": "Quillbase raises a new round", "url": "https://techwire.example/quillbase-round", "publishedDate": days_ago(1), "author": "Sam Ortiz" },
            { "title": "Unrelated funding news", "url": "https://techwire.example/other", "publishedDate": days_ago(1) }]));
    }
    let (st, found) = an::scan_angles(pr, &co, "u1").await.expect("scan");
    assert_eq!((st, found), ("done", 2));
    let angles = an::list_angles(pr, &co, false).await.expect("angles");
    let mut kinds: Vec<String> = angles
        .iter()
        .map(|a| a["match"].as_str().unwrap_or("").to_owned())
        .collect();
    kinds.sort();
    assert_eq!(kinds, ["competitor", "topic"]);
    let topic_angle = angles
        .iter()
        .find(|a| a["match"] == "topic")
        .cloned()
        .expect("topic");
    assert_eq!(topic_angle["lines"]["react"], "Our view on renewals");
    assert_eq!(ledger("pr.angle_scan").await[0]["status"], "settled");
    assert_eq!(
        an::scan_angles(pr, &co, "u1").await.expect("again").0,
        "today"
    );
    assert_eq!(ledger("pr.angle_scan").await.len(), 1);
    step("angles: fresh topic + competitor news only, one-liners on their AI, settled, once a day");

    // 2. Journalists.
    {
        let mut f = w.f();
        f.pages.insert(
            "https://legalwire.example/renewal-traps".into(),
            "# Renewal traps\nBy Priya Raman\n\nCompanies miss renewal dates...".into(),
        );
        f.pages.insert(
            "https://legalwire.example/no-byline".into(),
            "# Something\n\nNo author here.".into(),
        );
        f.news.insert("contract renewals".into(), json!([
            { "title": "Renewal traps in contract software", "url": "https://legalwire.example/renewal-traps", "date": "1 day ago", "publisher": "Legal Wire" },
            { "title": "Contract renewals in procurement teams", "url": "https://opsweekly.example/renewals", "publishedDate": days_ago(3), "author": "Marco Bell" },
            { "title": "Something", "url": "https://legalwire.example/no-byline", "date": "1 day ago" }]));
    }
    let (st, js) = j::search_journalists(pr, &co, "u1", "contract renewals")
        .await
        .expect("search");
    assert_eq!(st, "done");
    let mut names: Vec<&str> = js
        .iter()
        .map(|x| x["name"].as_str().unwrap_or(""))
        .collect();
    names.sort();
    assert_eq!(names, ["Marco Bell", "Priya Raman"]);
    let priya = js
        .iter()
        .find(|x| x["name"] == "Priya Raman")
        .cloned()
        .expect("priya");
    let marco = js
        .iter()
        .find(|x| x["name"] == "Marco Bell")
        .cloned()
        .expect("marco");
    let (priya_id, marco_id) = (
        priya["id"].as_str().unwrap_or("").to_owned(),
        marco["id"].as_str().unwrap_or("").to_owned(),
    );
    assert_eq!(priya["outletDomain"], "legalwire.example");
    assert!(
        priya["source"]
            .as_str()
            .unwrap_or("")
            .contains("Byline on https://legalwire.example"),
        "{priya}"
    );
    assert!(priya["foundAt"].as_str().is_some_and(|x| !x.is_empty()));
    assert_eq!(
        priya["articles"][0]["title"],
        "Renewal traps in contract software"
    );
    assert!(
        priya["articles"][0]["source"]
            .as_str()
            .unwrap_or("")
            .contains("News search")
    );
    assert_eq!(
        w.f()
            .calls
            .iter()
            .filter(|c| c.0 == "treg.web.extract")
            .count(),
        2
    );
    let fj = row(db, "select credits::float as credits, usd_cost::float as usd from ledger where company_id::text = $1 and action_key = 'pr.find_journalists'", &[&co]).await.expect("fj");
    assert_eq!(fj["usd"].as_f64(), Some(0.006));
    assert_eq!(fj["credits"].as_f64(), Some(0.6));
    step(
        "journalists: bylines from news rows or the article itself; outlet, beat, articles, source + date kept; charged at real cost",
    );

    // 3. Email on demand.
    {
        let mut f = w.f();
        f.emails.insert(
            "Priya Raman@legalwire.example".into(),
            "priya@legalwire.example".into(),
        );
        f.verdict
            .insert("priya@legalwire.example".into(), "valid".into());
    }
    let pe = j::find_journalist_email(pr, &co, "u1", &priya_id)
        .await
        .expect("email");
    assert_eq!(
        (pe["email"].clone(), pe["emailStatus"].clone()),
        (json!("priya@legalwire.example"), json!("verified"))
    );
    assert!(
        pe["emailSource"]
            .as_str()
            .unwrap_or("")
            .contains("verified")
    );
    let me = j::find_journalist_email(pr, &co, "u1", &marco_id)
        .await
        .expect("email");
    assert_eq!(
        (me["email"].clone(), me["emailStatus"].clone()),
        (Value::Null, json!("missing"))
    );
    let st: Vec<Value> = ledger("pr.journalist_email")
        .await
        .iter()
        .map(|r| r["status"].clone())
        .collect();
    assert_eq!(st, [json!("settled"), json!("refunded")]);
    step("email: found and verified; a miss is refunded");

    // 4. A list, then a pitch.
    let list_id = j::add_to_list(
        pr,
        &co,
        None,
        "Legal press",
        &[priya_id.clone(), marco_id.clone()],
    )
    .await
    .expect("list");
    let pid = p::create_pitch(
        pr,
        &co,
        "u1",
        &json!({ "angleId": topic_angle["id"], "kind": "react", "listId": list_id }),
    )
    .await
    .expect("pitch");
    let review = |id: String| {
        let (pr, co) = (pr.clone(), co.clone());
        move || {
            let (pr, co, id) = (pr.clone(), co.clone(), id.clone());
            async move {
                p::get_pitch(&pr, &co, &id)
                    .await
                    .ok()
                    .filter(|x| x["state"] == "review")
            }
        }
    };
    let pitch = until("the pitch draft", review(pid.clone())).await;
    let msg = |p: &Value, name: &str| {
        p["msgs"]
            .as_array()
            .and_then(|a| a.iter().find(|m| m["name"] == name).cloned())
            .expect(name)
    };
    let (m_priya, m_marco) = (msg(&pitch, "Priya Raman"), msg(&pitch, "Marco Bell"));
    let (mp, mm) = (
        m_priya["id"].as_str().unwrap_or("").to_owned(),
        m_marco["id"].as_str().unwrap_or("").to_owned(),
    );
    assert!(
        m_priya["opening"]
            .as_str()
            .unwrap_or("")
            .contains("Renewal traps in contract software"),
        "{m_priya}"
    );
    assert_eq!(
        m_priya["tied"]["title"],
        "Renewal traps in contract software"
    );
    assert!(
        pitch["bodyOut"]
            .as_str()
            .unwrap_or("")
            .contains("Northwind cut contract review")
    );
    let e = p::approve_msg(pr, &co, &pid, &mm, false)
        .await
        .expect_err("no email");
    assert!(
        e.status == 422 && e.message.contains("Find their email"),
        "{e:?}"
    );
    p::edit_opening(pr, &co, &pid, &mp, "Loved your recent work.")
        .await
        .expect("edit");
    let e = p::approve_msg(pr, &co, &pid, &mp, false)
        .await
        .expect_err("generic");
    assert!(
        e.status == 422 && e.message.contains("personal line"),
        "{e:?}"
    );
    p::edit_opening(
        pr,
        &co,
        &pid,
        &mp,
        m_priya["opening"].as_str().unwrap_or(""),
    )
    .await
    .expect("edit");
    p::edit_pitch(pr, &co, &pid, &json!({ "body": "word ".repeat(200) }))
        .await
        .expect("edit");
    let e = p::approve_msg(pr, &co, &pid, &mp, false)
        .await
        .expect_err("long");
    assert!(e.status == 422 && e.message.contains("words"), "{e:?}");
    p::edit_pitch(
        pr,
        &co,
        &pid,
        &json!({ "body": "Small teams cut review time by 73%.\n\n{proof}" }),
    )
    .await
    .expect("edit");
    let e = p::approve_msg(pr, &co, &pid, &mp, false)
        .await
        .expect_err("number");
    assert!(e.status == 422 && e.message.contains("73%"), "{e:?}");
    p::edit_pitch(
        pr,
        &co,
        &pid,
        &json!({ "body": "Unlike Quillbase, small teams need one owner per contract.\n\n{proof}" }),
    )
    .await
    .expect("edit");
    let e = p::approve_msg(pr, &co, &pid, &mp, true)
        .await
        .expect_err("competitor");
    assert!(e.status == 422 && e.code == "competitor", "{e:?}");
    p::edit_pitch(pr, &co, &pid, &json!({ "competitorOk": true }))
        .await
        .expect("ok");
    let pitch = p::approve_msg(pr, &co, &pid, &mp, false)
        .await
        .expect("approve");
    assert_eq!(msg(&pitch, "Priya Raman")["state"], "approved");
    step(
        "pitch rules: personal line tied to a recent article, < 200 words, no invented numbers, competitor needs a yes, verified email",
    );

    // 5. Send.
    let sent = p::send_pitch(pr, &co, &pid).await.expect("send");
    assert_eq!(sent["sent"], 1);
    let mail = w.f().sends.last().cloned().expect("mail");
    assert_eq!(
        (
            mail["inbox"].clone(),
            mail["to"].clone(),
            mail["replyTo"].clone()
        ),
        (
            json!(desk_inbox),
            json!("priya@legalwire.example"),
            json!("dana@fernway.io")
        )
    );
    let body = mail["body"].as_str().unwrap_or("");
    assert!(
        body.starts_with("Hi Priya,")
            && body.contains(a::OPT_OUT)
            && body.contains("Dana Cole\nCOO, Fernway"),
        "{body}"
    );
    assert_eq!(mail["key"], json!(format!("pr-pitch:{mp}")));
    assert_eq!(
        p::send_pitch(pr, &co, &pid).await.expect("again")["sent"],
        0
    );
    assert_eq!(w.f().sends.len(), 1);
    step(
        "send: from the press desk, Reply-To the spokesperson, signed as them, opt-out line, once",
    );

    // 6. Cool-down and Don't pitch.
    j::update_journalist(pr, &co, &marco_id, &json!({ "dontPitch": true }))
        .await
        .expect("dont");
    let pid2 = p::create_pitch(
        pr,
        &co,
        "u1",
        &json!({ "kind": "expert", "listId": list_id, "title": "Second" }),
    )
    .await
    .expect("p2");
    let p2 = until("pitch 2", review(pid2.clone())).await;
    assert!(
        msg(&p2, "Priya Raman")["skipped"]
            .as_str()
            .unwrap_or("")
            .is_empty(),
        "{p2}"
    );
    let again = msg(&p2, "Priya Raman");
    assert!(
        again["flags"]
            .as_array()
            .is_some_and(|f| f.iter().any(|f| f["ask"] == true
                && f["text"]
                    .as_str()
                    .is_some_and(|t| t.starts_with("Pitched today")))),
        "{again}"
    );
    let again_id = again["id"].as_str().unwrap_or("").to_owned();
    let e = p::approve_msg(pr, &co, &pid2, &again_id, false)
        .await
        .expect_err("warned");
    assert_eq!((e.status, e.code.as_str()), (422, "check"));
    let ok = p::approve_msg(pr, &co, &pid2, &again_id, true)
        .await
        .expect("anyway");
    assert_eq!(msg(&ok, "Priya Raman")["state"], "approved");
    p::drop_msg(pr, &co, &pid2, &again_id).await.expect("out");
    let marco2 = msg(&p2, "Marco Bell")["id"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    assert_eq!(
        msg(&p2, "Marco Bell")["skipped"],
        "On your Don't pitch list"
    );
    assert_eq!(
        p::approve_msg(pr, &co, &pid2, &marco2, true)
            .await
            .expect_err("x")
            .status,
        409
    );
    step(
        "pitched lately: a warning they can approve past; Don't pitch: left out with the reason, refused",
    );

    // 7. Daily cap.
    s::save_settings(pr, &co, &json!({ "pitchCap": 10 }))
        .await
        .expect("cap")
        .expect("ok");
    let mut many = vec![];
    for n in 0..11 {
        let id = format!("jr_cap{n}");
        sqlx::query("insert into pr_journalists (id, company_id, name, outlet, outlet_domain, beat, email, email_status, source) values ($1,$2::uuid,$3,'Outlet',$4,'x',$5,'verified','test')")
            .bind(&id).bind(&co).bind(format!("Writer Number{n}")).bind(format!("outlet{n}.example")).bind(format!("w{n}@outlet{n}.example"))
            .execute(db).await.expect("j");
        sqlx::query("insert into pr_articles (journalist_id, company_id, url, title) values ($1,$2::uuid,$3,'Procurement renewals checklist for finance')")
            .bind(&id).bind(&co).bind(format!("https://outlet{n}.example/a"))
            .execute(db).await.expect("a");
        many.push(id);
    }
    let pid3 = p::create_pitch(
        pr,
        &co,
        "u1",
        &json!({ "kind": "data", "journalistIds": many }),
    )
    .await
    .expect("p3");
    let p3 = until("pitch 3", review(pid3.clone())).await;
    for x in p3["msgs"].as_array().cloned().unwrap_or_default() {
        let id = x["id"].as_str().unwrap_or("");
        p::edit_opening(
            pr,
            &co,
            &pid3,
            id,
            "Your procurement renewals checklist was spot on.",
        )
        .await
        .expect("open");
        p::approve_msg(pr, &co, &pid3, id, false)
            .await
            .expect("approve");
    }
    let r3 = p::send_pitch(pr, &co, &pid3).await.expect("send");
    assert_eq!(
        (r3["sent"].clone(), r3["queued"].clone()),
        (json!(9), json!(2)),
        "{r3}"
    );
    assert!(
        r3["message"]
            .as_str()
            .unwrap_or("")
            .contains("wait for tomorrow")
    );
    w.set("2026-11-04T09:15:00.000Z");
    p::daily_sweep(pr).await.expect("sweep");
    let p3 = p::get_pitch(pr, &co, &pid3).await.expect("p3");
    assert_eq!(
        (p3["counts"]["sent"].clone(), p3["state"].clone()),
        (json!(11), json!("sent"))
    );
    step("daily cap: 9 sent (1 already today), 2 queued, sent by the next morning's sweep");

    // 8. One follow-up.
    let e = p::draft_follow_up(pr, &co, &pid, &mp, false)
        .await
        .expect_err("early");
    assert!(
        e.status == 409 && e.message.contains("working days"),
        "{e:?}"
    );
    w.set("2026-11-09T12:00:00.000Z");
    p::daily_sweep(pr).await.expect("sweep");
    let pitch = p::get_pitch(pr, &co, &pid).await.expect("p");
    assert_eq!(msg(&pitch, "Priya Raman")["followUp"]["state"], "draft");
    p::send_follow_up(pr, &co, &pid, &mp, None, false)
        .await
        .expect("fu");
    let fu = w.f().sends.last().cloned().expect("fu");
    assert_eq!(
        (
            fu["subject"].clone(),
            fu["threadId"].clone(),
            fu["replyTo"].clone()
        ),
        (
            json!("Re: A view on contract renewals"),
            mail["threadId"].clone(),
            json!("dana@fernway.io")
        )
    );
    assert!(fu["body"].as_str().unwrap_or("").contains(a::OPT_OUT));
    let e = p::send_follow_up(pr, &co, &pid, &mp, None, false)
        .await
        .expect_err("twice");
    assert!(
        e.status == 409 && e.message.contains("already sent"),
        "{e:?}"
    );
    // Another one only when they ask, as its own send (its own once-only key).
    let e = p::draft_follow_up(pr, &co, &pid, &mp, false)
        .await
        .expect_err("second");
    assert_eq!((e.status, e.code.as_str()), (409, "check"));
    p::draft_follow_up(pr, &co, &pid, &mp, true)
        .await
        .expect("second");
    let long = "word ".repeat(90);
    let e = p::send_follow_up(pr, &co, &pid, &mp, Some(&long), false)
        .await
        .expect_err("long");
    assert_eq!((e.status, e.code.as_str()), (422, "check"));
    p::send_follow_up(pr, &co, &pid, &mp, Some(&long), true)
        .await
        .expect("anyway");
    let second = w.f().sends.last().cloned().expect("second");
    assert_ne!(second["key"], fu["key"]);
    assert!(second["body"].as_str().unwrap_or("").contains(long.trim()));
    step("follow-up: after 4 working days, drafted by the sweep, one only, same thread");

    // 9. Replies.
    let now_iso = chrono::DateTime::from_timestamp_millis(w.now())
        .expect("t")
        .to_rfc3339();
    let bcc = json!({ "event": "message.received", "inbox_id": desk_inbox, "message": { "id": "in_bcc_1", "from": "Dana Cole <dana@fernway.io>", "to": ["priya@legalwire.example"], "subject": "Re: A view on contract renewals", "body_text": "Thanks Priya, here are the numbers.", "received_at": now_iso } }).to_string();
    assert_eq!(w.hook(&bcc, None, false).await, StatusCode::NO_CONTENT);
    let pitch = p::get_pitch(pr, &co, &pid).await.expect("p");
    let pr1 = msg(&pitch, "Priya Raman");
    assert_eq!(
        (pr1["state"].clone(), pr1["replySource"].clone()),
        (json!("replied"), json!("bcc"))
    );
    assert_eq!(
        count(
            db,
            "select count(*)::int as n from pr_requests where company_id::text = $1",
            &[&co]
        )
        .await,
        0
    );
    let one3 = p3["msgs"][0]["id"].as_str().unwrap_or("").to_owned();
    assert_eq!(
        p::mark_replied(pr, &co, &pid3, &one3, false)
            .await
            .expect("r")["msgs"][0]["state"],
        "replied"
    );
    let stop = json!({ "event": "message.received", "inbox_id": desk_inbox, "message": { "id": "in_stop_1", "from": "w2@outlet2.example", "subject": "Re: x", "body_text": "no more please", "received_at": now_iso } }).to_string();
    w.hook(&stop, None, false).await;
    assert_eq!(
        j::get_journalist(pr, &co, "jr_cap2").await.expect("j")["blocked"],
        "On your Don't pitch list"
    );
    step(
        "replies: a BCC from the spokesperson marks it replied; Mark replied by hand; \"no more\" → Don't pitch",
    );

    // 10. Podcasts.
    let (st, pods) = pd::search_podcasts(pr, &co, "u1", "legal operations")
        .await
        .expect("pods");
    assert_eq!(st, "done");
    let pod = pods[0].clone();
    assert_eq!(
        (
            pod["name"].clone(),
            pod["host"]["name"].clone(),
            pod["host"]["domain"].clone()
        ),
        (
            json!("Legal Ops Weekly"),
            json!("Jamie Lee"),
            json!("legalopsweekly.com")
        )
    );
    assert_eq!(
        pod["episodes"][0]["title"],
        "Contract renewals without spreadsheets"
    );
    {
        let mut f = w.f();
        f.emails.insert(
            "Jamie Lee@legalopsweekly.com".into(),
            "jamie@legalopsweekly.com".into(),
        );
        f.verdict
            .insert("jamie@legalopsweekly.com".into(), "valid".into());
    }
    j::find_journalist_email(pr, &co, "u1", pod["hostId"].as_str().unwrap_or(""))
        .await
        .expect("host email");
    let pod_pitch = pd::pitch_host(pr, &co, "u1", pod["id"].as_str().unwrap_or(""))
        .await
        .expect("pitch")["pitchId"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    let pp = until("podcast pitch", review(pod_pitch.clone())).await;
    assert_eq!(pp["kind"], "podcast");
    assert!(
        pp["msgs"][0]["opening"]
            .as_str()
            .unwrap_or("")
            .contains("Contract renewals without spreadsheets"),
        "{pp}"
    );
    until("guest sheet", || {
        let (pr, co) = (pr.clone(), co.clone());
        async move {
            pd::list_podcasts(&pr, &co)
                .await
                .ok()
                .and_then(|x| x.first().cloned())
                .filter(|x| x["guestSheet"].as_str().is_some_and(|s| !s.is_empty()))
        }
    })
    .await;
    p::approve_msg(
        pr,
        &co,
        &pod_pitch,
        pp["msgs"][0]["id"].as_str().unwrap_or(""),
        false,
    )
    .await
    .expect("approve");
    assert_eq!(
        p::send_pitch(pr, &co, &pod_pitch).await.expect("send")["sent"],
        1
    );
    assert_eq!(
        w.f().sends.last().expect("s")["to"],
        "jamie@legalopsweekly.com"
    );
    assert_eq!(
        pd::list_podcasts(pr, &co).await.expect("l")[0]["state"],
        "pitched"
    );
    step(
        "podcasts: show + episodes, host found, pitch tied to an episode, guest sheet, sent from the desk",
    );

    // 10b. Guest posts.
    {
        let mut f = w.f();
        f.pages.insert("https://legalopsjournal.example/write-for-us".into(), "Write for us\n\nWe publish guides for legal ops teams. Posts between 800 and 1,200 words. Pitch editor@legalopsjournal.example first.\nhttps://legalopsjournal.example/blog/automating-contract-intake-for-small-teams".into());
        f.verdict
            .insert("editor@legalopsjournal.example".into(), "valid".into());
    }
    let (st, sites) = gp::search_guest_posts(pr, &co, "u1", "legal operations")
        .await
        .expect("gp");
    assert_eq!(st, "done");
    let domains: Vec<&str> = sites
        .iter()
        .map(|x| x["domain"].as_str().unwrap_or(""))
        .collect();
    assert_eq!(
        domains,
        ["legalopsjournal.example", "contractcorner.example"]
    );
    let site = sites[0].clone();
    let gid = site["id"].as_str().unwrap_or("").to_owned();
    assert_eq!(
        (site["authority"].clone(), site["editor"]["email"].clone()),
        (json!(48), json!("editor@legalopsjournal.example"))
    );
    assert!(
        site["guidelines"]
            .as_str()
            .unwrap_or("")
            .contains("800 and 1,200 words")
    );
    assert_eq!(
        site["recent"][0]["title"],
        "automating contract intake for small teams"
    );
    assert_eq!(ledger("pr.find_guest_posts").await[0]["status"], "settled");
    assert!(
        gp::pitch_editor(pr, &co, "u1", &gid)
            .await
            .expect_err("ideas first")
            .message
            .contains("topic ideas first")
    );
    gp::ask_ideas(pr, &co, "u1", &gid).await.expect("ideas");
    let with_ideas = until("guest ideas", || {
        let (pr, co, gid) = (pr.clone(), co.clone(), gid.clone());
        async move {
            gp::list_guest_posts(&pr, &co)
                .await
                .ok()?
                .into_iter()
                .find(|x| {
                    x["id"] == json!(gid) && x["ideas"].as_array().is_some_and(|a| !a.is_empty())
                })
        }
    })
    .await;
    assert_eq!(with_ideas["ideas"].as_array().map(Vec::len), Some(3));
    let gp_pitch = gp::pitch_editor(pr, &co, "u1", &gid).await.expect("pitch")["pitchId"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    let gpp = until("guest pitch", review(gp_pitch.clone())).await;
    assert_eq!(gpp["kind"], "guest_post");
    p::approve_msg(
        pr,
        &co,
        &gp_pitch,
        gpp["msgs"][0]["id"].as_str().unwrap_or(""),
        false,
    )
    .await
    .expect("approve");
    assert_eq!(
        p::send_pitch(pr, &co, &gp_pitch).await.expect("send")["sent"],
        1
    );
    assert_eq!(
        w.f().sends.last().expect("s")["to"],
        "editor@legalopsjournal.example"
    );
    let listed = gp::list_guest_posts(pr, &co).await.expect("l");
    assert_eq!(
        listed.iter().find(|x| x["id"] == json!(gid)).expect("g")["state"],
        "pitched"
    );
    gp::write_draft(pr, &co, "u1", &gid, Some(0))
        .await
        .expect("draft");
    let drafted = until("guest draft", || {
        let (pr, co, gid) = (pr.clone(), co.clone(), gid.clone());
        async move {
            gp::list_guest_posts(&pr, &co)
                .await
                .ok()?
                .into_iter()
                .find(|x| {
                    x["id"] == json!(gid) && x["draft"].as_str().is_some_and(|d| !d.is_empty())
                })
        }
    })
    .await;
    assert_eq!(drafted["state"], "drafted");
    assert_eq!(
        (
            drafted["checks"]["links_to_us"].clone(),
            drafted["checks"]["max_words"].clone()
        ),
        (json!(1), json!(1200))
    );
    assert!(drafted["checks"]["words"].as_i64().unwrap_or(0) > 400);
    // The Content Score needs Search's page research, which Rust doesn't have yet: a plain 503, nothing charged.
    let e = gp::score_draft(pr, &co, "u1", &gid)
        .await
        .expect_err("no score");
    assert_eq!(e.status, 503);
    assert!(
        gp::set_live(pr, &co, "u1", &gid, "https://elsewhere.example/post")
            .await
            .expect_err("wrong site")
            .message
            .contains("legalopsjournal.example")
    );
    w.f().pages.insert(
        "https://legalopsjournal.example/blog/renewals-nobody-owns".into(),
        "Renewals nobody owns ... https://fernway.io/guides/renewals ...".into(),
    );
    assert_eq!(
        gp::set_live(
            pr,
            &co,
            "u1",
            &gid,
            "https://legalopsjournal.example/blog/renewals-nobody-owns"
        )
        .await
        .expect("live")["linkState"],
        "live"
    );
    w.f().pages.insert(
        "https://legalopsjournal.example/blog/renewals-nobody-owns".into(),
        "Renewals nobody owns ... (link removed)".into(),
    );
    assert_eq!(
        gp::check_link(pr, &co, "u1", &gid).await.expect("check")["linkState"],
        "missing"
    );
    assert_eq!(
        gp::set_editor(pr, &other, &gid, "Ana Ruiz")
            .await
            .expect_err("x")
            .status,
        404
    );
    assert_eq!(gp::list_guest_posts(pr, &other).await.expect("o").len(), 0);

    // "Find more": the next ones, never a show, site or article already read.
    let (st, more) = pd::find_podcasts(pr, &co, "u1", "legal operations", true)
        .await
        .expect("more shows");
    assert_eq!(
        (st, more.len()),
        ("done", 0),
        "the only show is already saved"
    );
    let had: Vec<Value> = gp::list_guest_posts(pr, &co).await.expect("l");
    let (_, more) = gp::find_guest_posts(pr, &co, "u1", "legal operations", true)
        .await
        .expect("more sites");
    assert!(
        more.iter().all(|m| !had.iter().any(|h| h["id"] == m["id"])),
        "{more:?}"
    );
    // Any whole number a day, and any number of topics.
    let many: Vec<String> = (0..35).map(|i| format!("topic {i}")).collect();
    let saved = s::save_settings(
        pr,
        &co,
        &json!({ "pitchCap": 47, "followUpDays": 9, "dailyCap": 3, "minFit": 95, "topics": many }),
    )
    .await
    .expect("save")
    .expect("ok");
    assert_eq!(
        (
            &saved["pitchCap"],
            &saved["followUpDays"],
            &saved["dailyCap"],
            &saved["minFit"]
        ),
        (&json!(47), &json!(9), &json!(3), &json!(95))
    );
    assert_eq!(saved["topics"].as_array().map(Vec::len), Some(35));
    assert!(
        s::save_settings(pr, &co, &json!({ "pitchCap": 0 }))
            .await
            .expect("save")
            .is_err()
    );
    step(
        "guest posts: 2 sites (Medium and a site list left out), DA, editor email from the page; ideas + pitch on their AI, sent; draft in their limit with one link back; live link found, then missing",
    );

    // 11. Listings.
    w.f().pages.insert(
        "https://www.g2.com/products/fernway/reviews".into(),
        "Fernway Reviews\n4.7 out of 5\n8 reviews\n...".into(),
    );
    let lr = l::check_reviews(pr, &co, "u1").await.expect("reviews");
    assert_eq!(
        (
            lr["reviews"][0]["count"].clone(),
            lr["reviews"][0]["rating"].clone()
        ),
        (json!(8), json!(4.7))
    );
    l::draft_ask(pr, &co, "u1").await.expect("ask");
    until("review ask", || {
        let (pr, co) = (pr.clone(), co.clone());
        async move {
            l::get_listings(&pr, &co)
                .await
                .ok()
                .filter(|x| x["ask"]["state"] == "ready")
        }
    })
    .await;
    assert!(
        l::get_listings(pr, &co).await.expect("l")["ask"]["text"]
            .as_str()
            .unwrap_or("")
            .contains("{review link}")
    );
    w.f().pages.insert("https://reviewhub.example/best-contract-management-software".into(), "# Best contract management software\nBy Alex Moreno\n\n1. Quillbase ...\n2. Clausewell ...".into());
    sqlx::query("insert into ai_checks (company_id, week, prompt_id, question, engine, run, sources, you_at) values ($1::uuid, '2026-11-02', 'q1', 'best clm', 'ChatGPT', 1, $2::jsonb, null)")
        .bind(&co)
        .bind(json!([{ "domain": "reviewhub.example", "url": "https://reviewhub.example/best-contract-management-software" }]))
        .execute(db).await.expect("ai check");
    let best = l::find_best_lists(pr, &co, "u1").await.expect("best");
    assert_eq!(
        best["bestLists"].as_array().map(Vec::len),
        Some(1),
        "{best}"
    );
    let bl = best["bestLists"][0].clone();
    assert_eq!(
        (
            bl["mentionsYou"].clone(),
            bl["named"].clone(),
            bl["author"].clone()
        ),
        (json!(false), json!(["quillbase"]), json!("Alex Moreno"))
    );
    assert_eq!(
        (bl["aiCited"].clone(), bl["keyword"].clone()),
        (json!(1), json!("best contract management software"))
    );
    let author_pitch = l::pitch_author(pr, &co, "u1", bl["id"].as_str().unwrap_or(""))
        .await
        .expect("author")["pitchId"]
        .as_str()
        .unwrap_or("")
        .to_owned();
    assert_eq!(
        p::get_pitch(pr, &co, &author_pitch).await.expect("p")["kind"],
        "author"
    );
    step(
        "listings: G2 count 8 / 4.7 vs the bar; review ask drafted for them to send; best-of list via SERP + AI citations, author pitched",
    );

    // 12. Coverage.
    {
        let mut f = w.f();
        f.news.insert("\"Fernway\"".into(), json!([{ "title": "How Fernway helps teams stop missing renewals", "url": "https://legalwire.example/fernway-renewals", "publishedDate": now_iso, "author": "Priya Raman", "snippet": "Fernway..." }]));
        f.pages.insert(
            "https://legalwire.example/fernway-renewals".into(),
            "Article... see https://fernway.io for more.".into(),
        );
    }
    let (st, found) = cv::scan_coverage(pr, &co, "u1").await.expect("cov");
    assert_eq!((st, found), ("done", 1));
    let cov = cv::list_coverage(pr, &co).await.expect("c")["coverage"][0].clone();
    assert_eq!(
        (cov["pitchId"].clone(), cov["linksToYou"].clone()),
        (json!(pid), json!(true))
    );
    assert_eq!(
        cv::scan_coverage(pr, &co, "u1").await.expect("again").0,
        "week"
    );
    let cov_id = cov["id"].as_str().unwrap_or("").to_owned();
    assert_eq!(
        cv::share_coverage(pr, &co, &cov_id, "u1").await.expect("s")["shared"],
        true
    );
    assert_eq!(
        cv::share_coverage(pr, &co, &cov_id, "u1").await.expect("s")["shared"],
        false
    );
    let shares = row(db, "select doc->'shares' as s from company_state where company_id::text = $1 and key = 'search'", &[&co]).await.expect("shares")["s"].clone();
    let agents: Vec<Value> = shares
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|x| x["agent"].clone())
        .collect();
    assert_eq!(agents, [json!("Social"), json!("Email")]);
    step(
        "coverage: matched to the pitch that won it, link found, weekly once, Share it drafts LinkedIn + Newsletter once",
    );

    // 13. Overview.
    let o = ov::overview(pr, &co).await.expect("ov");
    let state = |id: &str| {
        o["basics"]
            .as_array()
            .and_then(|a| a.iter().find(|x| x["id"] == id))
            .map(|x| x["state"].clone())
            .unwrap_or_default()
    };
    assert_eq!(
        ["spokesperson", "pitches", "followup", "reuse", "angles"].map(state),
        [
            json!("done"),
            json!("done"),
            json!("done"),
            json!("done"),
            json!("done")
        ]
    );
    step("overview: the basics checklist reads real data");

    // 14. GDPR.
    j::erase_journalist(pr, &co, &priya_id)
        .await
        .expect("erase");
    assert_eq!(
        count(
            db,
            "select count(*)::int as n from pr_journalists where id = $1",
            &[&priya_id]
        )
        .await,
        0
    );
    assert_eq!(
        count(
            db,
            "select count(*)::int as n from pr_articles where journalist_id = $1",
            &[&priya_id]
        )
        .await,
        0
    );
    let left = row(
        db,
        "select to_email, to_name from pr_pitch_msgs where id = $1",
        &[&mp],
    )
    .await
    .expect("left");
    assert_eq!(
        (left["to_email"].clone(), left["to_name"].clone()),
        (Value::Null, json!("Erased on request"))
    );
    assert_eq!(
        row(
            db,
            "select author from pr_coverage where id = $1",
            &[&cov_id]
        )
        .await
        .expect("c")["author"],
        ""
    );
    w.f().news.insert("contract renewals".into(), json!([{ "title": "Renewal traps again", "url": "https://legalwire.example/renewal-2", "publishedDate": days_ago(0), "author": "Priya Raman" }]));
    assert_eq!(
        j::search_journalists(pr, &co, "u1", "contract renewals")
            .await
            .expect("s")
            .1
            .len(),
        0
    );
    step(
        "GDPR: journalist erased (record, articles, byline, send address); a hash keeps them from being found again",
    );

    // 15. Isolation.
    assert_eq!(
        j::list_journalists(pr, &other, None, "")
            .await
            .expect("o")
            .len(),
        0
    );
    assert_eq!(p::list_pitches(pr, &other, "").await.expect("o").len(), 0);
    assert_eq!(
        an::list_angles(pr, &other, false).await.expect("o").len(),
        0
    );
    assert_eq!(
        cv::list_coverage(pr, &other).await.expect("o")["coverage"]
            .as_array()
            .map(Vec::len),
        Some(0)
    );
    assert_eq!(
        p::get_pitch(pr, &other, &pid).await.expect_err("x").status,
        404
    );
    assert_eq!(
        p::approve_msg(pr, &other, &pid3, &one3, false)
            .await
            .expect_err("x")
            .status,
        404
    );
    assert_eq!(
        j::get_journalist(pr, &other, &marco_id)
            .await
            .expect_err("x")
            .status,
        404
    );
    assert_eq!(
        j::erase_journalist(pr, &other, &marco_id)
            .await
            .expect_err("x")
            .status,
        404
    );
    assert_eq!(
        cv::share_coverage(pr, &other, &cov_id, "u2")
            .await
            .expect_err("x")
            .status,
        404
    );
    step("company isolation: another company sees and changes nothing");

    // 16. Signed-out AI; parsers.
    ai_off.store(true, Ordering::SeqCst);
    let pid4 = p::create_pitch(
        pr,
        &co,
        "u1",
        &json!({ "kind": "react", "journalistIds": [marco_id] }),
    )
    .await
    .expect("p4");
    until("waiting", || {
        let (pr, co, id) = (pr.clone(), co.clone(), pid4.clone());
        async move {
            p::get_pitch(&pr, &co, &id)
                .await
                .ok()
                .filter(|x| x["state"] == "waiting_ai")
        }
    })
    .await;
    ai_off.store(false, Ordering::SeqCst);
    let three = chrono::DateTime::from_timestamp_millis(w.now() - 3 * 86_400_000)
        .expect("t")
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string();
    assert_eq!(
        pr::data::date_of(&json!("3 days ago"), w.now()),
        Some(three)
    );
    assert_eq!(pr::data::byline_of("Title\nBy The Editorial Team\n"), "");
    assert_eq!(
        pr::data::byline_of("x\nWritten by Ana de Souza\n"),
        "Ana de Souza"
    );
    assert_eq!(
        pr::data::reviews_of("Rated 4.5/5 from 1,204 reviews"),
        (Some(1204), Some(4.5))
    );
    step(
        "their AI signed out: the pitch waits (no stand-in text); dates, bylines and review counts parse",
    );
}

// ---- 3. the routes: statuses and words ---------------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pr_routes() {
    let writer = Arc::new(FakeWriter {
        f: Box::new(|_, _| Ok(String::new())),
        log: Mutex::new(vec![]),
    });
    let Some(w) = world(writer, false, "2026-11-03T14:00:00.000Z").await else {
        return;
    };
    // Reads.
    let (st, v) = w.call("GET", "/api/pr/requests", None).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        (v["requests"].clone(), v["spokesperson"].clone()),
        (json!([]), json!(false))
    );
    let (st, v) = w.call("GET", "/api/pr/desk", None).await;
    assert_eq!(
        (
            st,
            v["address"].clone(),
            v["paused"].clone(),
            v["ready"].clone(),
            v["mail"].clone()
        ),
        (
            StatusCode::OK,
            Value::Null,
            json!(false),
            json!(true),
            json!([])
        )
    );
    assert_eq!(
        v["sources"].as_array().map(Vec::len),
        Some(d::SOURCES.len())
    );
    for path in [
        "/api/pr/angles",
        "/api/pr/coverage",
        "/api/pr/dont-pitch",
        "/api/pr/guest-posts",
        "/api/pr/journalists",
        "/api/pr/listings",
        "/api/pr/lists",
        "/api/pr/overview",
        "/api/pr/pitches",
        "/api/pr/podcasts",
        "/api/pr/settings",
    ] {
        let (st, v) = w.call("GET", path, None).await;
        assert_eq!(st, StatusCode::OK, "{path}: {v}");
    }
    // Set up the desk, then read it back.
    let (st, v) = w.call("POST", "/api/pr/desk", None).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert!(v["address"].as_str().unwrap_or("").ends_with("@omail.sh"));
    // Bad bodies and unknown actions.
    let (st, v) = w.call("POST", "/api/pr/angles", Some("{nope")).await;
    assert_eq!(
        (st, v),
        (StatusCode::BAD_REQUEST, json!({ "error": "Bad request" }))
    );
    let (st, v) = w
        .call("POST", "/api/pr/podcasts/x", Some(r#"{"action":"zap"}"#))
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Unknown action" })
        )
    );
    let (st, v) = w
        .call(
            "POST",
            "/api/pr/guest-posts/x",
            Some(r#"{"action":"state","state":"bad"}"#),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Unknown action" })
        )
    );
    let (st, v) = w
        .call(
            "POST",
            "/api/pr/listings",
            Some(r#"{"action":"listState","state":"bad"}"#),
        )
        .await;
    assert_eq!(
        (st, v),
        (StatusCode::BAD_REQUEST, json!({ "error": "Bad state" }))
    );
    let (st, v) = w
        .call("POST", "/api/pr/pitches/x", Some(r#"{"action":"zap"}"#))
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Unknown action" })
        )
    );
    let (st, v) = w.call("POST", "/api/pr/settings", Some("{")).await;
    assert_eq!(
        (st, v),
        (StatusCode::BAD_REQUEST, json!({ "error": "Bad request" }))
    );
    let (st, v) = w
        .call(
            "POST",
            "/api/pr/settings",
            Some(r#"{"spokesperson":{"email":"nope"}}"#),
        )
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "That email doesn't look right" })
        )
    );
    let (st, v) = w.call("POST", "/api/pr/requests/x/send", Some("{")).await;
    assert_eq!(
        (st, v),
        (StatusCode::BAD_REQUEST, json!({ "error": "Bad request" }))
    );
    let (st, v) = w.call("POST", "/api/pr/requests/missing/send", None).await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{v}");
    let (st, _) = w
        .call("POST", "/api/pr/requests/missing/skip", Some("{}"))
        .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, v) = w
        .call("POST", "/api/pr/dont-pitch", Some(r#"{"add":"nope"}"#))
        .await;
    assert_eq!(
        (st, v),
        (
            StatusCode::BAD_REQUEST,
            json!({ "error": "Use an email or a domain" })
        )
    );
    let (st, v) = w
        .call(
            "POST",
            "/api/pr/dont-pitch",
            Some(r#"{"add":"@Rival.com"}"#),
        )
        .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(v["list"][0]["value"], "rival.com", "{v}");
    let (st, v) = w
        .call(
            "POST",
            "/api/pr/lists",
            Some(r#"{"name":"Trade press","ids":[]}"#),
        )
        .await;
    assert_eq!(st, StatusCode::OK, "{v}");
    assert!(v["listId"].as_str().is_some_and(|x| !x.is_empty()));
    let (st, _) = w.call("GET", "/api/pr/pitches/missing", None).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    // The webhook: size, signature, body.
    let big = "x".repeat(2_000_001);
    assert_eq!(
        w.hook(&big, None, false).await,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    assert_eq!(w.hook("{}", None, true).await, StatusCode::UNAUTHORIZED);
    assert_eq!(
        w.hook("not json", None, false).await,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        w.hook(r#"{"event":"something.else"}"#, None, false).await,
        StatusCode::NO_CONTENT
    );
    // No mail service configured: the desk can't be set up.
    let mut api = crate::api::Api::from_env(w.db.clone());
    let mut pr2 = w.pr.clone();
    pr2.mail = m::OpenMail::new("http://127.0.0.1:9", None, None);
    api.pr = pr2;
    let app = crate::api::routes(api, true);
    let req = || {
        Request::builder()
            .method("POST")
            .uri("/api/pr/desk")
            .body(Body::empty())
            .expect("req")
    };
    let res = app.clone().oneshot(req()).await.expect("res");
    assert_eq!(
        res.status(),
        StatusCode::OK,
        "an existing desk is reused without the service"
    );
    sqlx::query("delete from pr_inboxes")
        .execute(&w.db)
        .await
        .expect("delete");
    let res = app.oneshot(req()).await.expect("res");
    assert_eq!(res.status(), StatusCode::CONFLICT);
    let b = axum::body::to_bytes(res.into_body(), 1 << 16)
        .await
        .expect("body");
    assert_eq!(
        serde_json::from_slice::<Value>(&b).expect("json"),
        json!({ "error": "The press desk isn't available yet · ask your GTM Engineers team" })
    );
    step(
        "routes: reads, bad bodies (400), unknown actions, Not found, Don't pitch, lists; webhook 413/401/400/204",
    );
}

/// The PR chat on a real company (walk: "I can't run a new reporter search from here"): journalists and story ideas are
/// offered again as asks-first tools, and the approved run is the live byline search / news scan the PR panels use.
#[tokio::test]
async fn pr_chat_runs_the_live_searches() {
    use crate::api::actions::chat_tools::{Kind, for_company};
    let writer = Arc::new(FakeWriter {
        f: Box::new(|_, _| Ok("[]".into())),
        log: Mutex::new(vec![]),
    });
    let Some(w) = world(writer, false, "2026-11-03T10:00:00.000Z").await else {
        return;
    };
    let tools = for_company("pr", &w.co);
    for name in ["pr_find_journalists", "pr_find_ideas"] {
        let t = tools.iter().find(|t| t.name == name).expect(name);
        assert_eq!(t.kind, Kind::Ask, "{name} spends: asks first");
    }
    {
        let mut f = w.f();
        f.news.insert("AI in sales".into(), json!([
            { "title": "AI SDRs reshape sales teams", "url": "https://salesweekly.example/ai-sdr", "date": "1 day ago", "publisher": "Sales Weekly", "author": "Rita Moss" }]));
    }
    let job = |kind: &'static str, input: Value| {
        let (db, co) = (w.db.clone(), w.co.clone());
        async move {
            sqlx::query_scalar::<_, String>("insert into jobs (company_id, kind, input) values ($1::uuid, $2, $3) returning id::text")
                .bind(co)
                .bind(kind)
                .bind(input)
                .fetch_one(&db)
                .await
                .expect("job")
        }
    };
    let id = job("pr.findJournalists", json!({ "topic": "AI in sales" })).await;
    crate::api::actions::runner::run_job(&w.api, &id)
        .await
        .expect("run");
    let r = row(
        &w.db,
        "select state, note, error from jobs where id::text = $1",
        &[&id],
    )
    .await
    .expect("row");
    assert_eq!(r["state"], "done", "{r}");
    assert!(
        r["note"].as_str().unwrap_or("").contains("Rita Moss"),
        "{r}"
    );
    assert_eq!(
        count(
            &w.db,
            "select count(*) as n from pr_journalists where company_id = $1",
            &[&w.co]
        )
        .await,
        1
    );
    assert_eq!(
        count(&w.db, "select count(*) as n from ledger where company_id::text = $1 and action_key = 'pr.find_journalists'", &[&w.co]).await,
        1,
        "charged like the panel's search"
    );
    // Story ideas: the panel's news scan (no topics yet: says so plainly instead of making ideas up).
    let id = job("pr.findIdeas", json!({})).await;
    crate::api::actions::runner::run_job(&w.api, &id)
        .await
        .expect("run");
    let r = row(
        &w.db,
        "select state, note, error from jobs where id::text = $1",
        &[&id],
    )
    .await
    .expect("row");
    assert_eq!(r["state"], "failed", "{r}");
    assert!(r["error"].as_str().unwrap_or("").contains("topics"), "{r}");
}
