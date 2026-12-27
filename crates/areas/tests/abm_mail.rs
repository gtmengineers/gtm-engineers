//! Node `pipeline/e2e-abm-mail.ts`: ABM mail on the customer's own tools, every outside call faked. Which tool sends
//! each kind, PostGrid / Thanks.io / Snappy request shapes and key checks, delivery webhooks (tokens, signatures,
//! never stepping back), and nothing sent without a person's yes. Lob and Goody sends are in `tests_abm_flow.rs`.

use base64::Engine as _;
use gtm_areas::abm_flow::{mail as M, run, store};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::sync::{Arc, Mutex};
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate, matchers::any};

#[derive(Clone, Debug)]
struct Call {
    url: String,
    headers: Vec<(String, String)>,
    body: Value,
}
impl Call {
    fn h(&self, k: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(a, _)| a == k)
            .map(|(_, v)| v.as_str())
    }
}
#[derive(Clone, Default)]
struct Net {
    calls: Arc<Mutex<Vec<Call>>>,
    /// "", "no_design", "budget", "refuse"
    mode: Arc<Mutex<&'static str>>,
}
impl Net {
    fn take(&self) -> Vec<Call> {
        std::mem::take(&mut *self.calls.lock().expect("calls"))
    }
    fn set(&self, m: &'static str) {
        *self.mode.lock().expect("mode") = m;
    }
}
impl Respond for Net {
    fn respond(&self, r: &Request) -> ResponseTemplate {
        let url = match r.url.query() {
            Some(q) => format!("{}?{q}", r.url.path()),
            None => r.url.path().to_owned(),
        };
        self.calls.lock().expect("calls").push(Call {
            url: url.clone(),
            headers: r
                .headers
                .iter()
                .map(|(k, v)| {
                    (
                        k.as_str().to_lowercase(),
                        v.to_str().unwrap_or("").to_owned(),
                    )
                })
                .collect(),
            body: serde_json::from_slice(&r.body).unwrap_or(Value::Null),
        });
        let mode = *self.mode.lock().expect("mode");
        let ok = |j: Value| ResponseTemplate::new(200).set_body_json(j);
        if mode == "refuse" {
            return ResponseTemplate::new(401).set_body_json(json!({}));
        }
        let p = r.url.path();
        if p.ends_with("/image-templates") {
            return ok(if mode == "no_design" {
                json!({ "data": [] })
            } else {
                json!({ "data": [{ "id": 6, "type": "notecard" }] })
            });
        }
        if p.contains("/thanks/send/") {
            return ok(json!({ "id": 42664, "type": "notecard" }));
        }
        if p.ends_with("/postgrid/postcards") {
            return ok(json!({ "id": "postcard_1", "live": false, "status": "ready" }));
        }
        if p.ends_with("/snappy/campaigns") {
            return ok(json!({ "data": [{ "id": "camp12345", "name": "Thanks" }] }));
        }
        if p.ends_with("/snappy/gifts") {
            return ok(if mode == "budget" {
                json!({ "results": [{ "success": false, "message": "Budget exceeded" }] })
            } else {
                json!({ "message": "ok", "metadata": {}, "results": [{ "success": true, "link": "https://snappy/claim", "id": "gift_1", "experienceId": "x", "message": "", "errorCode": null }] })
            });
        }
        ok(json!({ "data": [] }))
    }
}

fn base() -> Value {
    json!({ "id": "ml-1", "playId": "p", "runId": "", "nodeId": "mail", "accountId": "acme", "stepKey": "mail",
        "to": { "name": "Pat Lee Head", "title": "COO", "email": "pat@acme.com", "company": "Acme" },
        "address": { "line1": "1 Main St", "line2": "Floor 4", "city": "Austin", "state": "TX", "zip": "78701" },
        "via": "lob", "kind": "postcard", "message": "Pat, a small thank-you.", "status": "approved", "at": "" })
}
fn with(mut v: Value, patch: Value) -> Value {
    for (k, x) in patch.as_object().expect("patch") {
        if x.is_null() {
            v.as_object_mut().expect("obj").remove(k);
        } else {
            v[k] = x.clone();
        }
    }
    v
}
fn hmac_bytes(key: &[u8], msg: &str) -> Vec<u8> {
    let mut m = Hmac::<Sha256>::new_from_slice(key).expect("key");
    m.update(msg.as_bytes());
    m.finalize().into_bytes().to_vec()
}
fn headers(h: &[(&str, String)]) -> impl Fn(&str) -> Option<String> + Sync + use<> {
    let h: Vec<(String, String)> = h
        .iter()
        .map(|(k, v)| (k.to_lowercase(), v.clone()))
        .collect();
    move |k: &str| {
        h.iter()
            .find(|(a, _)| *a == k.to_lowercase())
            .map(|(_, v)| v.clone())
    }
}

#[test]
fn picking_a_tool() {
    let a = json!({ "id": "acme", "name": "Acme", "people": [{ "id": "p1", "name": "Pat Lee", "title": "COO", "role": "Champion", "source": "Search", "email": "pat@acme.com", "engagement": "none" }] });
    let node = |kind: &str| json!({ "id": "n", "kind": "do", "x": 0, "y": 0, "tpl": "mail", "mail": { "kind": kind, "message": "Hi {first_name} at {company}" } });
    let pick = |tools: Value, kind: &str| {
        run::mail_plan(&json!({ "setup": { "mailTools": tools } }), &a, &node(kind)).map(|m| {
            format!(
                "{}:{}",
                m["kind"].as_str().unwrap_or(""),
                m["via"].as_str().unwrap_or("")
            )
        })
    };
    assert_eq!(
        pick(
            json!({ "lob": "live", "postgrid": "live", "thanks": "live" }),
            "postcard"
        )
        .as_deref(),
        Some("postcard:lob")
    );
    assert_eq!(
        pick(json!({ "postgrid": "live", "thanks": "live" }), "postcard").as_deref(),
        Some("postcard:postgrid")
    );
    assert_eq!(
        pick(json!({ "thanks": "live" }), "postcard").as_deref(),
        Some("postcard:thanks")
    );
    assert_eq!(
        pick(json!({ "thanks": "live", "lob": "live" }), "card").as_deref(),
        Some("card:thanks")
    );
    assert_eq!(
        pick(json!({ "lob": "live" }), "card").as_deref(),
        Some("postcard:lob"),
        "no Thanks.io: a postcard goes instead"
    );
    assert_eq!(
        pick(json!({ "goody": "test", "snappy": "live" }), "gift").as_deref(),
        Some("gift:goody")
    );
    assert_eq!(
        pick(json!({ "snappy": "live" }), "gift").as_deref(),
        Some("gift:snappy")
    );
    assert_eq!(
        pick(json!({ "postgrid": "live" }), "gift").as_deref(),
        Some("postcard:postgrid"),
        "no gift tool: a postcard goes instead"
    );
    assert_eq!(
        pick(json!({ "snappy": "live" }), "postcard").as_deref(),
        Some("gift:snappy"),
        "no printer: a gift goes instead"
    );
    assert_eq!(pick(json!({}), "postcard"), None);
    let m = run::mail_plan(
        &json!({ "setup": { "mailTools": { "lob": "live" } } }),
        &a,
        &node("postcard"),
    )
    .expect("plan");
    assert!(
        !m["message"].as_str().unwrap_or("{").contains('{'),
        "placeholders filled"
    );
}

#[tokio::test]
async fn tools_webhooks_and_yes() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres binaries");
        return;
    };
    let db = gtm_db::connect(&pg.url, 8).await.expect("connect");
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Mail test') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let co = co.as_str();
    let server = MockServer::builder()
        .listener(std::net::TcpListener::bind("127.0.0.1:0").expect("listener"))
        .start()
        .await;
    let net = Net::default();
    Mock::given(any())
        .respond_with(net.clone())
        .mount(&server)
        .await;
    let u = server.uri();
    let mut mail = M::Mail::from_env(db.clone());
    mail.app_url = "https://app.example.com".into();
    mail.bases = M::Bases {
        lob: format!("{u}/lob/v1"),
        goody_live: format!("{u}/goody"),
        goody_test: format!("{u}/goody-sandbox"),
        postgrid: format!("{u}/postgrid"),
        thanks: format!("{u}/thanks"),
        snappy: format!("{u}/snappy"),
    };

    // ---- connect: keys checked first, saved only when accepted ----
    assert_eq!(
        mail.connect_mail(co, "postgrid", " test_sk_1 ")
            .await
            .expect("postgrid"),
        "test"
    );
    let c = net.take();
    assert_eq!(c[0].url, "/postgrid/contacts?limit=1");
    assert_eq!(c[0].h("x-api-key"), Some("test_sk_1"));
    assert_eq!(
        mail.connect_mail(co, "thanks", "tk").await.expect("thanks"),
        "live"
    );
    let c = net.take();
    assert_eq!(
        (c[0].url.as_str(), c[0].h("authorization")),
        (
            "/thanks/image-templates?items_per_page=1",
            Some("Bearer tk")
        )
    );
    assert_eq!(
        mail.connect_mail(co, "snappy", "sk").await.expect("snappy"),
        "live"
    );
    let c = net.take();
    assert_eq!(
        (c[0].url.as_str(), c[0].h("x-api-key")),
        ("/snappy/authentication/apiKeys", Some("sk"))
    );
    net.set("refuse");
    let e = mail
        .connect_mail(co, "snappy", "bad")
        .await
        .expect_err("refused");
    assert!(e.contains("Snappy didn't accept that key"), "{e}");
    net.set("");
    net.take();
    // Kept sealed (v2), opened here.
    let rows: Vec<(String, String)> = sqlx::query_as("select name, value from client_secrets where workspace_id::text = $1 and name like '%API_KEY' order by name").bind(co).fetch_all(&db).await.expect("keys");
    assert!(
        rows.iter().all(|(_, v)| v.starts_with("v2.")),
        "sealed: {rows:?}"
    );
    let keys: Vec<String> = rows
        .iter()
        .map(|(n, v)| {
            format!(
                "{n}={}",
                gtm_connections::keys::secrets::read(co, n, v).unwrap_or_default()
            )
        })
        .collect();
    assert_eq!(
        keys,
        [
            "POSTGRID_API_KEY=test_sk_1",
            "SNAPPY_API_KEY=sk",
            "THANKS_API_KEY=tk"
        ],
        "the refused key wasn't saved"
    );
    let e = mail
        .set_mail_signing(co, "thanks", Some("short"))
        .await
        .expect_err("thanks: too short");
    assert!(e.contains("whole signing secret"), "{e}");
    let e = mail
        .set_mail_signing(co, "goody", Some("not-a-svix-secret"))
        .await
        .expect_err("goody");
    assert!(e.contains("whsec_"), "{e}");
    let gifts = mail.gift_options(co, "snappy").await.expect("gifts");
    assert_eq!(
        gifts,
        vec![json!({ "id": "camp12345", "name": "Thanks" })],
        "Snappy's campaigns are the gift choices"
    );
    net.take();

    // ---- PostGrid ----
    let r = mail
        .send_mail(co, &with(base(), json!({ "via": "postgrid" })), "Ana R.")
        .await
        .expect("postgrid");
    assert_eq!(
        (&r["status"], &r["ref"], &r["test"]),
        (&json!("sent"), &json!("postcard_1"), &json!(true)),
        "{r:?}"
    );
    let c = &net.take()[0];
    assert_eq!(c.url, "/postgrid/postcards");
    assert_eq!(
        (c.h("x-api-key"), c.h("idempotency-key")),
        (Some("test_sk_1"), Some("ml-1"))
    );
    assert_eq!(c.body["size"], "6x4");
    assert!(
        c.body["frontHTML"].as_str().unwrap_or("").contains("Acme")
            && c.body["backHTML"].as_str().unwrap_or("").contains("Ana R.")
    );
    assert_eq!(
        c.body["to"],
        json!({ "firstName": "Pat", "lastName": "Lee Head", "companyName": "Acme", "addressLine1": "1 Main St", "addressLine2": "Floor 4", "city": "Austin", "provinceOrState": "TX", "postalOrZip": "78701", "countryCode": "US" })
    );
    assert_eq!(c.body["metadata"]["abm_mail"], "ml-1");
    let r = mail
        .send_mail(
            co,
            &with(base(), json!({ "via": "postgrid", "address": null })),
            "Ana",
        )
        .await
        .expect("no address");
    assert_eq!(r["status"], "failed", "no address refused");
    net.take();

    // ---- Thanks.io ----
    let r = mail
        .send_mail(
            co,
            &with(base(), json!({ "via": "thanks", "kind": "card" })),
            "Ana R.",
        )
        .await
        .expect("thanks");
    assert_eq!(
        (&r["status"], &r["ref"]),
        (&json!("sent"), &json!("42664")),
        "{r:?}"
    );
    let c = net.take();
    assert_eq!(
        c[0].url,
        "/thanks/image-templates?type=notecard&items_per_page=1"
    );
    assert_eq!(
        (c[1].url.as_str(), c[1].h("authorization")),
        ("/thanks/send/notecard", Some("Bearer tk"))
    );
    let b = &c[1].body;
    assert_eq!(b["image_template_id"], 6);
    assert!(
        b["message"]
            .as_str()
            .unwrap_or("")
            .starts_with("Pat, a small thank-you.")
    );
    assert!(b.get("size").is_none());
    assert_eq!(
        b["recipients"][0],
        json!({ "name": "Pat Lee Head", "company": "Acme", "address": "1 Main St", "address2": "Floor 4", "city": "Austin", "province": "TX", "postal_code": "78701", "country": "US" })
    );
    assert_eq!(b["metadata"]["abm_mail"], "ml-1");
    mail.send_mail(
        co,
        &with(base(), json!({ "via": "thanks", "kind": "postcard" })),
        "Ana R.",
    )
    .await
    .expect("thanks postcard");
    let c = net.take();
    assert_eq!(
        (c[1].url.as_str(), &c[1].body["size"]),
        ("/thanks/send/postcard", &json!("4x6"))
    );
    net.set("no_design");
    let r = mail
        .send_mail(
            co,
            &with(base(), json!({ "via": "thanks", "kind": "card" })),
            "Ana",
        )
        .await
        .expect("no design");
    assert_eq!(r["status"], "failed");
    assert!(
        r["note"]
            .as_str()
            .unwrap_or("")
            .contains("design in Thanks.io"),
        "{r:?}"
    );
    assert_eq!(net.take().len(), 1, "nothing sent without a design");
    net.set("");

    // ---- Snappy ----
    let r = mail
        .send_mail(
            co,
            &with(
                base(),
                json!({ "via": "snappy", "kind": "gift", "gift": null }),
            ),
            "",
        )
        .await
        .expect("snappy");
    assert_eq!(
        (&r["status"], &r["ref"], &r["link"]),
        (
            &json!("sent"),
            &json!("gift_1"),
            &json!("https://snappy/claim")
        ),
        "{r:?}"
    );
    let c = net.take();
    assert_eq!(c[0].url, "/snappy/campaigns?limit=1");
    assert_eq!(
        (c[1].url.as_str(), c[1].h("x-api-key")),
        ("/snappy/gifts", Some("sk"))
    );
    let b = &c[1].body;
    assert_eq!(b["campaignId"], "camp12345");
    assert_eq!(
        b["recipients"][0],
        json!({ "firstname": "Pat", "lastname": "Lee Head", "email": "pat@acme.com", "key": "ml-1", "externalId": "ml-1" })
    );
    assert_eq!(b["metadata"]["abm_mail"], "ml-1");
    let mut top: Vec<&String> = b.as_object().expect("obj").keys().collect();
    top.sort();
    assert_eq!(
        top,
        ["campaignId", "metadata", "recipients"],
        "only fields Snappy allows at the top"
    );
    mail.send_mail(co, &with(base(), json!({ "via": "snappy", "kind": "gift", "gift": { "id": "campPicked1", "name": "Big" } })), "").await.expect("picked");
    let c = net.take();
    assert_eq!(
        (c.len(), &c[0].body["campaignId"]),
        (1, &json!("campPicked1"))
    );
    net.set("budget");
    let r = mail.send_mail(co, &with(base(), json!({ "via": "snappy", "kind": "gift", "gift": { "id": "c1234567", "name": "x" } })), "").await.expect("budget");
    assert_eq!(r["status"], "failed");
    assert!(
        r["note"].as_str().unwrap_or("").contains("Budget exceeded"),
        "{r:?}"
    );
    net.set("");
    let mut no_email = with(base(), json!({ "via": "snappy", "kind": "gift" }));
    no_email["to"].as_object_mut().expect("to").remove("email");
    assert_eq!(
        mail.send_mail(co, &no_email, "").await.expect("no email")["status"],
        "failed",
        "no email refused"
    );
    net.take();

    // ---- the company's document: one sent piece per tool, one still waiting for a yes ----
    let sent = |id: &str, via: &str, kind: &str, r: &str| {
        with(
            base(),
            json!({ "id": id, "via": via, "kind": kind, "ref": r, "status": "sent", "sentAt": "2026-11-10T10:00:00Z" }),
        )
    };
    let doc = json!({
        "setup": { "done": true, "mailTools": { "lob": "live", "postgrid": "test", "thanks": "live", "snappy": "live", "goody": "test" } },
        "accounts": [{ "id": "acme", "name": "Acme", "notes": [], "people": [] }],
        "plays": [{ "id": "p", "cells": { "acme": { "mail": { "state": "ok", "v": "Sent", "s": "Arrives 2026-11-16" } } } }],
        "mail": [sent("ml-lob", "lob", "postcard", "psc_1"), sent("ml-goody", "goody", "gift", "batch_1"), sent("ml-pg", "postgrid", "postcard", "postcard_9"), sent("ml-th", "thanks", "card", "42664"), sent("ml-sn", "snappy", "gift", "gift_7"), with(base(), json!({ "id": "ml-wait", "status": "waiting" }))],
    });
    store::save(&db, co, &doc, 0).await.expect("save");
    let load = || async { store::load(&db, co).await.expect("load") };
    let mail_of = |id: &'static str| async move {
        load().await.0["mail"]
            .as_array()
            .expect("mail")
            .iter()
            .find(|m| m["id"] == id)
            .cloned()
            .expect("piece")
    };
    let none = headers(&[]);

    // Webhook link: one token per company; unknown or short tokens find no company.
    let t = mail.mail_hook_token(co).await.expect("token");
    assert_eq!(
        mail.mail_hook_token(co).await.expect("again"),
        t,
        "made once"
    );
    assert!(t.len() >= 16);
    assert_eq!(
        mail.workspace_for_token(&t).await.expect("ours").as_deref(),
        Some(co)
    );
    assert_eq!(
        mail.workspace_for_token(&"x".repeat(24))
            .await
            .expect("other"),
        None
    );
    assert_eq!(
        mail.workspace_for_token("short").await.expect("short"),
        None
    );
    assert!(
        mail.mail_hook_urls(co).await.expect("urls")["lob"]
            .as_str()
            .unwrap_or("")
            .ends_with(&format!("/api/abm/hooks/mail/lob/{t}"))
    );

    // Lob: with no secret saved every event is refused (never read unsigned); then a bad or missing signature is
    // refused and a good one read.
    let ev = |id: &str| {
        json!({ "id": format!("evt_{id}"), "event_type": { "id": id }, "body": { "id": "psc_1", "metadata": { "abm_mail": "ml-lob" } }, "date_created": "2026-11-12T09:00:00Z" }).to_string()
    };
    for app in ["lob", "postgrid", "thanks", "goody", "snappy"] {
        let (st, b) = mail
            .receive_mail_hook(co, app, &ev("postcard.in_transit"), &none)
            .await
            .expect("unsigned");
        assert_eq!(st, 401, "{app}: {b}");
        assert!(
            b["error"]
                .as_str()
                .is_some_and(|e| e.contains("signing secret")),
            "{b}"
        );
    }
    assert_eq!(
        mail_of("ml-lob").await["delivery"],
        Value::Null,
        "nothing read"
    );
    mail.set_mail_signing(co, "lob", Some("lob_webhook_secret_123"))
        .await
        .expect("lob secret");
    let now = chrono::Utc::now().timestamp_millis();
    let ts = now.to_string();
    let transit = ev("postcard.in_transit");
    let sig0 = hex::encode(hmac_bytes(
        b"lob_webhook_secret_123",
        &format!("{ts}.{transit}"),
    ));
    assert_eq!(
        mail.receive_mail_hook(
            co,
            "lob",
            &transit,
            &headers(&[
                ("lob-signature", sig0),
                ("lob-signature-timestamp", ts.clone())
            ])
        )
        .await
        .expect("lob")
        .0,
        200
    );
    assert_eq!(mail_of("ml-lob").await["delivery"], "in_transit");
    let body = ev("postcard.delivered");
    assert_eq!(
        mail.receive_mail_hook(co, "lob", &body, &none)
            .await
            .expect("unsigned")
            .0,
        401,
        "no signature"
    );
    assert_eq!(
        mail.receive_mail_hook(
            co,
            "lob",
            &body,
            &headers(&[
                ("lob-signature", "00".repeat(32)),
                ("lob-signature-timestamp", ts.clone())
            ])
        )
        .await
        .expect("bad")
        .0,
        401,
        "bad signature"
    );
    let sig = hex::encode(hmac_bytes(
        b"lob_webhook_secret_123",
        &format!("{ts}.{body}"),
    ));
    assert_eq!(
        mail.receive_mail_hook(
            co,
            "lob",
            &body,
            &headers(&[
                ("lob-signature", sig.clone()),
                ("lob-signature-timestamp", (now - 600_000).to_string())
            ])
        )
        .await
        .expect("old")
        .0,
        401,
        "old timestamp"
    );
    assert_eq!(
        mail.receive_mail_hook(
            co,
            "lob",
            &body,
            &headers(&[
                ("lob-signature", sig),
                ("lob-signature-timestamp", ts.clone())
            ])
        )
        .await
        .expect("good")
        .0,
        200
    );
    let m = mail_of("ml-lob").await;
    assert_eq!(
        (&m["delivery"], &m["deliveredAt"]),
        (&json!("delivered"), &json!("2026-11-12T09:00:00.000Z"))
    );
    assert_eq!(
        M::delivery_words(&m, "America/New_York"),
        "Delivered Nov 12"
    );
    let (d, _) = load().await;
    assert!(
        d["accounts"][0]["notes"].as_array().is_some_and(|n| n
            .iter()
            .any(|x| x["text"] == "Postcard to Pat Lee Head: Delivered Nov 12")),
        "note on the account: {}",
        d["accounts"][0]["notes"]
    );
    assert_eq!(
        d["plays"][0]["cells"]["acme"]["mail"]["s"], "Delivered Nov 12",
        "the play's step says it"
    );
    let late = ev("postcard.in_transit");
    let sig2 = hex::encode(hmac_bytes(
        b"lob_webhook_secret_123",
        &format!("{ts}.{late}"),
    ));
    let (st, b) = mail
        .receive_mail_hook(
            co,
            "lob",
            &late,
            &headers(&[("lob-signature", sig2), ("lob-signature-timestamp", ts)]),
        )
        .await
        .expect("late");
    assert_eq!((st, b), (200, json!({ "received": true, "updated": 0 })));
    assert_eq!(
        mail_of("ml-lob").await["delivery"],
        "delivered",
        "never steps back"
    );

    // Goody (Svix signature): opened, then accepted; a wrong signature is refused.
    let b64 = base64::engine::general_purpose::STANDARD;
    let sec = format!("whsec_{}", b64.encode("goody-signing-key-0123456789"));
    mail.set_mail_signing(co, "goody", Some(&sec))
        .await
        .expect("goody secret");
    let gts = chrono::Utc::now().timestamp().to_string();
    let goody = |t: &str, sig: Option<&str>| {
        let body = json!({ "event_type": t, "id": "e1", "data": { "id": "ord_1", "order_batch_id": "batch_1", "status": "accepted", "recipient_email": "pat@acme.com" } }).to_string();
        let good = b64.encode(hmac_bytes(
            &b64.decode(&sec[6..]).expect("b64"),
            &format!("msg_1.{gts}.{body}"),
        ));
        let s = sig.map_or_else(|| format!("v1,bogus v1,{good}"), String::from);
        (
            body,
            headers(&[
                ("svix-id", "msg_1".into()),
                ("svix-timestamp", gts.clone()),
                ("svix-signature", s),
            ]),
        )
    };
    let (b, h) = goody("order.gift_opened", None);
    assert_eq!(
        mail.receive_mail_hook(co, "goody", &b, &h)
            .await
            .expect("opened")
            .0,
        200
    );
    assert_eq!(mail_of("ml-goody").await["delivery"], "opened");
    let (b, h) = goody("order.gift_accepted", Some("v1,AAAA"));
    assert_eq!(
        mail.receive_mail_hook(co, "goody", &b, &h)
            .await
            .expect("wrong")
            .0,
        401
    );
    let (b, h) = goody("order.gift_accepted", None);
    assert_eq!(
        mail.receive_mail_hook(co, "goody", &b, &h)
            .await
            .expect("accepted")
            .0,
        200
    );
    let m = mail_of("ml-goody").await;
    assert_eq!(
        (&m["delivery"], M::delivery_words(&m, "America/New_York")),
        (&json!("accepted"), "Gift accepted".to_owned())
    );

    // PostGrid: only a JWT signed with the saved secret is read: returned to sender, then completed.
    mail.set_mail_signing(
        co,
        "postgrid",
        Some("webhook_secret_xkNXtQ4jHevFdkTG3mSf1Q"),
    )
    .await
    .expect("pg secret");
    let url = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let jwt_of = |secret: &str, payload: &Value| {
        let hp = format!(
            "{}.{}",
            url.encode(json!({ "alg": "HS256", "typ": "JWT" }).to_string()),
            url.encode(payload.to_string())
        );
        format!("{hp}.{}", url.encode(hmac_bytes(secret.as_bytes(), &hp)))
    };
    let returned = json!({ "id": "event_1", "type": "postcard.updated", "data": { "id": "postcard_9", "status": "processed_for_delivery", "imbStatus": "returned_to_sender", "metadata": { "abm_mail": "ml-pg" } } });
    assert_eq!(
        mail.receive_mail_hook(
            co,
            "postgrid",
            &jwt_of("webhook_secret_xkNXtQ4jHevFdkTG3mSf1Q", &returned),
            &none
        )
        .await
        .expect("pg")
        .0,
        200
    );
    let pg = mail_of("ml-pg").await;
    assert_eq!(
        (&pg["delivery"], M::delivery_words(&pg, "America/New_York")),
        (
            &json!("returned"),
            "Returned to sender · check the address".to_owned()
        )
    );
    let jwt = |secret: &str| {
        jwt_of(
            secret,
            &json!({ "type": "postcard.updated", "data": { "id": "postcard_9", "status": "completed" } }),
        )
    };
    assert_eq!(
        mail.receive_mail_hook(co, "postgrid", &jwt("wrong-secret-wrong-secret"), &none)
            .await
            .expect("wrong jwt")
            .0,
        401
    );
    assert_eq!(
        mail.receive_mail_hook(
            co,
            "postgrid",
            &json!({ "type": "postcard.updated", "data": { "id": "postcard_9" } }).to_string(),
            &none
        )
        .await
        .expect("plain")
        .0,
        401,
        "plain JSON refused once a secret is saved"
    );
    assert_eq!(
        mail.receive_mail_hook(
            co,
            "postgrid",
            &jwt("webhook_secret_xkNXtQ4jHevFdkTG3mSf1Q"),
            &none
        )
        .await
        .expect("jwt")
        .0,
        200
    );
    assert_eq!(
        mail_of("ml-pg").await["delivery"],
        "returned",
        "completed doesn't overwrite returned"
    );
    // Thanks.io: `Signature` = hex HMAC of the raw body; matched by the metadata we sent.
    mail.set_mail_signing(co, "thanks", Some("thanks-signing-secret"))
        .await
        .expect("thanks secret");
    let body = json!({ "event_type": "order_item.delivered", "event_id": "x", "data": { "order.id": 99999, "order.metadata": { "abm_mail": "ml-th" }, "order_item.current_status": "Delivered" }, "timestamp": 1 }).to_string();
    let th_sig = |b: &str| {
        headers(&[(
            "signature",
            hex::encode(hmac_bytes(b"thanks-signing-secret", b)),
        )])
    };
    assert_eq!(
        mail.receive_mail_hook(co, "thanks", &body, &none)
            .await
            .expect("thanks unsigned")
            .0,
        401
    );
    assert_eq!(
        mail.receive_mail_hook(
            co,
            "thanks",
            &body,
            &headers(&[("signature", "ab".repeat(32))])
        )
        .await
        .expect("thanks bad")
        .0,
        401
    );
    assert_eq!(
        mail.receive_mail_hook(co, "thanks", &body, &th_sig(&body))
            .await
            .expect("thanks")
            .0,
        200
    );
    assert_eq!(mail_of("ml-th").await["delivery"], "delivered");
    // Snappy: hex HMAC of the raw body.
    mail.set_mail_signing(co, "snappy", Some("snappy-token-123456"))
        .await
        .expect("snappy secret");
    let sb = json!({ "webhookData": { "eventType": "gift-status-changed" }, "eventData": { "giftId": "gift_7", "status": "claimed", "metadata": { "abm_mail": "ml-sn" } } }).to_string();
    assert_eq!(
        mail.receive_mail_hook(
            co,
            "snappy",
            &sb,
            &headers(&[("x-snappy-signature", "ab".repeat(32))])
        )
        .await
        .expect("bad")
        .0,
        401
    );
    let good = hex::encode(hmac_bytes(b"snappy-token-123456", &sb));
    assert_eq!(
        mail.receive_mail_hook(co, "snappy", &sb, &headers(&[("x-snappy-signature", good)]))
            .await
            .expect("good")
            .0,
        200
    );
    assert_eq!(mail_of("ml-sn").await["delivery"], "accepted");
    // An event about something that isn't ours changes nothing and isn't an error.
    let v0 = load().await.1;
    let nb = json!({ "event_type": "order_item.delivered", "data": { "order.id": 1, "order.metadata": null } }).to_string();
    let (st, b) = mail
        .receive_mail_hook(co, "thanks", &nb, &th_sig(&nb))
        .await
        .expect("not ours");
    assert_eq!((st, b), (200, json!({ "received": true, "updated": 0 })));
    assert_eq!(load().await.1, v0, "not saved");
    assert!(
        mail_of("ml-wait").await["delivery"].is_null(),
        "a piece that wasn't sent is never marked"
    );

    // ---- nothing goes without a yes ----
    let (mut d, _) = load().await;
    net.take();
    assert!(!mail.send_approved(co, &mut d).await);
    assert_eq!(net.take().len(), 0, "waiting and sent pieces aren't sent");
    for m in d["mail"].as_array_mut().expect("mail") {
        if m["id"] == "ml-wait" {
            m["status"] = json!("approved");
            m["via"] = json!("postgrid");
        }
    }
    assert!(mail.send_approved(co, &mut d).await);
    let c = net.take();
    assert_eq!((c.len(), c[0].url.as_str()), (1, "/postgrid/postcards"));
    let m = d["mail"]
        .as_array()
        .expect("mail")
        .iter()
        .find(|x| x["id"] == "ml-wait")
        .expect("piece");
    assert_eq!(
        (&m["status"], &m["ref"]),
        (&json!("sent"), &json!("postcard_1"))
    );
    assert!(
        d["accounts"][0]["notes"][0]["text"]
            .as_str()
            .unwrap_or("")
            .starts_with("Postcard sent to Pat Lee Head · PostGrid"),
        "{}",
        d["accounts"][0]["notes"][0]
    );
}
