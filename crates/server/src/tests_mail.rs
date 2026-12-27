//! Email the app sends (lib/server/email.ts + pipeline/b/mail.ts) against a fake SMTP server on this machine: the
//! install's saved server (Settings › Email and files) carries invites, review asks, budget mails and reports; an
//! SMTP_URL server carries sign-in links and invites; the server's words come back in plain English; nothing set up
//! keeps the link on screen. Never a real mail server.

use axum::{
    body::Body,
    http::{Request, StatusCode, header},
};
use base64::Engine;
use gtm_areas::b::mail;
use gtm_auth::member::Auth;
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tower::ServiceExt;

#[derive(Debug, Default, Clone)]
struct Got {
    user: String,
    from: String,
    rcpt: Vec<String>,
    data: String,
}

/// A fake SMTP server: greets, offers AUTH, checks the password ("right"), takes one message per connection.
async fn fake_smtp() -> (u16, Arc<Mutex<Vec<Got>>>) {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind");
    let port = l.local_addr().expect("addr").port();
    let got: Arc<Mutex<Vec<Got>>> = Arc::default();
    let g2 = got.clone();
    tokio::spawn(async move {
        while let Ok((sock, _)) = l.accept().await {
            let got = g2.clone();
            tokio::spawn(async move {
                let (r, mut w) = sock.into_split();
                let mut r = BufReader::new(r);
                let dec = |s: &str| {
                    String::from_utf8(
                        base64::engine::general_purpose::STANDARD
                            .decode(s.trim())
                            .unwrap_or_default(),
                    )
                    .unwrap_or_default()
                };
                let _ = w.write_all(b"220 fake.test ESMTP\r\n").await;
                let mut cur = Got::default();
                let mut auth_step = 0;
                let mut line = String::new();
                loop {
                    line.clear();
                    if r.read_line(&mut line).await.unwrap_or(0) == 0 {
                        break;
                    }
                    let l = line.trim_end().to_owned();
                    let say: String = if auth_step == 1 {
                        cur.user = dec(&l);
                        auth_step = 2;
                        "334 UGFzc3dvcmQ6".into()
                    } else if auth_step == 2 {
                        auth_step = 0;
                        if dec(&l) == "right" {
                            "235 2.7.0 Accepted".into()
                        } else {
                            "535 5.7.8 Username and Password not accepted".into()
                        }
                    } else if l.starts_with("EHLO") {
                        "250-fake.test\r\n250-SIZE 1000000\r\n250 AUTH LOGIN PLAIN".into()
                    } else if l == "AUTH LOGIN" {
                        auth_step = 1;
                        "334 VXNlcm5hbWU6".into()
                    } else if let Some(f) = l.strip_prefix("MAIL FROM:") {
                        cur.from = f.into();
                        "250 OK".into()
                    } else if let Some(t) = l.strip_prefix("RCPT TO:") {
                        cur.rcpt.push(t.into());
                        "250 OK".into()
                    } else if l == "DATA" {
                        let _ = w.write_all(b"354 go ahead\r\n").await;
                        let mut data = String::new();
                        loop {
                            line.clear();
                            if r.read_line(&mut line).await.unwrap_or(0) == 0 || line == ".\r\n" {
                                break;
                            }
                            data.push_str(&line);
                        }
                        cur.data = data;
                        got.lock().expect("lock").push(cur.clone());
                        // Taken, and its answer lost.
                        if cur.rcpt.iter().any(|t| t.contains("lost@")) {
                            break;
                        }
                        "250 2.0.0 queued".into()
                    } else if l == "QUIT" {
                        let _ = w.write_all(b"221 bye\r\n").await;
                        break;
                    } else {
                        "502 not here".into()
                    };
                    let _ = w.write_all(format!("{say}\r\n").as_bytes()).await;
                }
            });
        }
    });
    (port, got)
}

/// The base64 body of a message, read back.
fn body_of(data: &str) -> String {
    let b = data
        .split("\r\n\r\n")
        .nth(1)
        .unwrap_or("")
        .replace("\r\n", "");
    String::from_utf8(
        base64::engine::general_purpose::STANDARD
            .decode(b)
            .unwrap_or_default(),
    )
    .unwrap_or_default()
}

async fn send(
    app: &axum::Router,
    m: &str,
    uri: &str,
    b: Value,
    cookie: &str,
) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(m)
        .uri(uri)
        .header("host", "app.test")
        .header("content-type", "application/json")
        .header(header::COOKIE, cookie)
        .body(if b.is_null() {
            Body::empty()
        } else {
            Body::from(b.to_string())
        })
        .expect("req");
    let r = app.clone().oneshot(req).await.expect("res");
    let st = r.status();
    let bytes = axum::body::to_bytes(r.into_body(), 1 << 20)
        .await
        .expect("body");
    (st, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn smtp_settings_send_and_fall_back() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let (port, got) = fake_smtp().await;
    let ws: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Mailco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let me = gtm_auth::own::user_by_email(&db, "owner@mailco.example", "Olive Owner")
        .await
        .expect("me");
    sqlx::query("insert into memberships (user_id, scope, scope_id, role) values ($1::uuid, 'company', $2::uuid, 'owner')")
        .bind(&me.id).bind(&ws).execute(&db).await.expect("role");
    let cookie = format!(
        "gtm_sid={}",
        gtm_auth::own::start_session(&db, &me.id)
            .await
            .expect("sid")
    );
    let mut api = crate::api::Api::from_env(db.clone());
    api.auth = Arc::new(Auth::Own);
    let app = crate::api::routes(api, true);
    let save = |v: Value| {
        let db = db.clone();
        async move {
            let sealed = gtm_areas::abm_linkedin::util::seal(
                &gtm_areas::abm_linkedin::util::abm_key_from_env(),
                &gtm_areas::b::mail::install_ctx("email.smtp"),
                &v,
            )
            .expect("seal");
            sqlx::query("insert into install_settings (key, value, updated_by) values ('email.smtp', $1, 'test') on conflict (key) do update set value = excluded.value")
                .bind(sealed).execute(&db).await.expect("save");
        }
    };

    // Nothing set up: callers keep it in the app, in the app's words.
    if std::env::var("RESEND_API_KEY").is_err() {
        assert_eq!(
            mail::send_email(&db, &["a@b.co".into()], "x", "y").await,
            Err("Email isn't set up yet: Settings › Email and files".into())
        );
        assert!(!mail::email_ready(&db).await);
    }

    // Settings › Email and files: the form's checks, as the app's.
    let (st, v) = send(&app, "POST", "/api/install", json!({ "action": "email.test", "host": "smtp.gmail.com", "port": 2526, "user": "", "from": "a@b.co" }), &cookie).await;
    assert_eq!(
        (st, v["error"].as_str()),
        (
            StatusCode::BAD_REQUEST,
            Some("The port is usually 465 or 587")
        ),
        "{v}"
    );
    let (_, v) = send(&app, "POST", "/api/install", json!({ "action": "email.test", "host": "smtp.gmail.com", "port": 465, "user": "me", "from": "a@b.co" }), &cookie).await;
    assert_eq!(v["error"], "Paste the password again for this server");

    // The saved server carries the app's sendEmail: AUTH, From, each address once and lower-cased, the text intact.
    save(json!({ "host": "127.0.0.1", "port": port, "user": "olive", "pass": "right", "from": "Mailco <hello@mailco.example>" })).await;
    assert!(mail::email_ready(&db).await);
    let (_, v) = send(&app, "GET", "/api/install", Value::Null, &cookie).await;
    assert_eq!(
        (
            v["email"]["ready"].clone(),
            v["email"]["how"].clone(),
            v["email"]["hasPass"].clone()
        ),
        (json!(true), json!("smtp"), json!(true)),
        "{v}"
    );
    let r = mail::send_email(
        &db,
        &[
            "Ann@Example.com".into(),
            "ann@example.com".into(),
            "not an address".into(),
            "bo@example.com".into(),
        ],
        "Your weekly review ✓",
        "Line one\n.dot line\nCafé",
    )
    .await;
    assert_eq!(r, Ok(()));
    let g = got
        .lock()
        .expect("lock")
        .last()
        .cloned()
        .expect("a message");
    assert_eq!(g.user, "olive");
    assert_eq!(g.from, "<hello@mailco.example>");
    assert_eq!(g.rcpt, vec!["<ann@example.com>", "<bo@example.com>"]);
    assert!(
        g.data.contains("From: Mailco <hello@mailco.example>\r\n"),
        "{}",
        g.data
    );
    assert!(g.data.contains("To: ann@example.com, bo@example.com\r\n"));
    assert!(g.data.contains("Subject: =?UTF-8?B?"));
    assert_eq!(body_of(&g.data), "Line one\n.dot line\nCafé");

    // A table mention and a scheduled report go the same way.
    assert!(
        gtm_areas::outbound::tabletools::send_email(
            &db,
            &["bo@example.com".into()],
            "Olive mentioned you on Leads",
            "Hi"
        )
        .await
    );
    assert_eq!(
        body_of(&got.lock().expect("lock").last().expect("msg").data),
        "Hi"
    );

    // The server's refusals in plain words, with its own message.
    save(json!({ "host": "127.0.0.1", "port": port, "user": "olive", "pass": "wrong", "from": "hello@mailco.example" })).await;
    let e = mail::send_email(&db, &["a@b.co".into()], "x", "y")
        .await
        .expect_err("refused");
    assert_eq!(
        e,
        "The email server didn't accept the user or password (Invalid login: 535 5.7.8 Username and Password not accepted)"
    );
    let closed = std::net::TcpListener::bind("127.0.0.1:0")
        .expect("bind")
        .local_addr()
        .expect("addr")
        .port();
    let e = mail::send_via(
        &mail::Smtp {
            host: "127.0.0.1".into(),
            port: closed,
            from: "a@b.co".into(),
            ..Default::default()
        },
        &["a@b.co".into()],
        "x",
        "y",
    )
    .await
    .expect_err("nobody there");
    assert!(
        e.starts_with("Couldn't reach the email server: check the host and port ("),
        "{e}"
    );

    // SMTP_URL (pipeline/b/mail.ts): user and password from the address, a reply-to, the same conversation.
    let n = got.lock().expect("lock").len();
    let server = mail::Server::from_url(&format!(
        "smtp://ops%40mailco.example:right@127.0.0.1:{port}"
    ))
    .expect("url");
    mail::talk(
        &server,
        "GTM Engineers <noreply@mailco.example>",
        &["ann@example.com".into()],
        &mail::Mail {
            to: vec!["ann@example.com".into()],
            subject: "Your GTM Engineers sign-in link".into(),
            text: "Sign in to GTM Engineers:\n\nhttps://app.test/auth/local/link?token=abc".into(),
            reply_to: Some("help@mailco.example".into()),
        },
    )
    .await
    .expect("sent");
    let g = got.lock().expect("lock")[n].clone();
    assert_eq!(
        (g.user.as_str(), g.from.as_str()),
        ("ops@mailco.example", "<noreply@mailco.example>")
    );
    assert!(g.data.contains("Reply-To: help@mailco.example\r\n"));
    assert!(body_of(&g.data).ends_with("token=abc"));

    // The app's mail off (no MAIL_MODE=live here): an invite goes through the company's own server; with none, the
    // link stays on screen to copy and the note says where to set email up (never a setting name).
    if std::env::var("MAIL_MODE").as_deref() != Ok("live") {
        let invite = |who: &'static str| {
            let app = app.clone();
            let cookie = cookie.clone();
            async move {
                let (st, v) = send(
                    &app,
                    "POST",
                    "/api/a/frame.invite",
                    json!({ "email": who, "role": "editor" }),
                    &cookie,
                )
                .await;
                assert_eq!(st, StatusCode::OK, "{v}");
                v
            }
        };
        save(json!({ "host": "127.0.0.1", "port": port, "user": "olive", "pass": "right", "from": "hello@mailco.example" })).await;
        let v = invite("new@mailco.example").await;
        assert_eq!(
            (v["emailed"].clone(), v.get("link")),
            (json!(true), None),
            "{v}"
        );
        let g = got.lock().expect("lock").last().cloned().expect("invite");
        assert_eq!(g.rcpt, vec!["<new@mailco.example>"]);
        assert!(
            body_of(&g.data).contains("/auth/local/link?token="),
            "{}",
            g.data
        );
        sqlx::query("delete from install_settings where key = 'email.smtp'")
            .execute(&db)
            .await
            .expect("forget");
        if std::env::var("RESEND_API_KEY").is_err() {
            let v = invite("two@mailco.example").await;
            assert_eq!(
                (v["emailed"].clone(), v["note"].clone()),
                (
                    json!(false),
                    json!("Email isn't set up yet: Settings › Email and files")
                )
            );
            assert!(
                v["link"]
                    .as_str()
                    .is_some_and(|l| l.contains("/auth/local/link?token=")),
                "{v}"
            );
        }
    }
}

/// + 069: an email to the team goes once per ask. A second try finds it sent, also when something it says was
/// forgotten in between; a lost answer is never sent again and Work asks a person to look; a definite no may go again.
#[tokio::test]
async fn an_email_goes_once_whatever_was_forgotten_since() {
    let Some(pg) = gtm_db::testing::TempPg::start().await else {
        eprintln!("skipped: no Postgres");
        return;
    };
    let db = gtm_db::connect(&pg.url, 6).await.expect("connect");
    let (port, got) = fake_smtp().await;
    let co: String =
        sqlx::query_scalar("insert into workspaces (name) values ('Mailco') returning id::text")
            .fetch_one(&db)
            .await
            .expect("ws");
    let save = |pass: &'static str| {
        let db = db.clone();
        async move {
            let sealed = gtm_areas::abm_linkedin::util::seal(
                &gtm_areas::abm_linkedin::util::abm_key_from_env(),
                &gtm_areas::b::mail::install_ctx("email.smtp"),
                &json!({ "host": "127.0.0.1", "port": port, "user": "olive", "pass": pass, "from": "hello@mailco.example" }),
            )
            .expect("seal");
            sqlx::query("insert into install_settings (key, value, updated_by) values ('email.smtp', $1, 'test') on conflict (key) do update set value = excluded.value")
                .bind(sealed).execute(&db).await.expect("save");
        }
    };
    let text = "2 replies today.\nTallyspring acquisition talks moved on.";
    let mail = |target: &'static str, to: &'static str| {
        let (db, co) = (db.clone(), co.clone());
        async move {
            let once = mail::Once {
                company: &co,
                kind: "email.test",
                target,
                rev: "1",
                who: gtm_db::effects::Who::approval(None, "test"),
            };
            mail::send_once(&db, &once, &[to.to_owned()], "This week", text)
                .await
                .expect("ledger")
        }
    };
    use gtm_db::effects::Act;
    let sent = || got.lock().expect("lock").len();
    // A definite no: the next try may send it.
    save("wrong").await;
    assert!(matches!(mail("a", "a@b.co").await, Act::Refused(_)));
    save("right").await;
    assert!(matches!(mail("a", "a@b.co").await, Act::Did(..)));
    assert!(matches!(mail("lost", "lost@b.co").await, Act::Uncertain(_)));
    assert_eq!(sent(), 2);
    sqlx::query("insert into memory_notes (company_id, text, kind, forgotten_at) values ($1::uuid, 'Mailco is in acquisition talks with Tallyspring', 'fact', now())")
        .bind(&co).execute(&db).await.expect("forgotten");
    assert!(matches!(mail("a", "a@b.co").await, Act::Already(_)));
    assert!(matches!(mail("lost", "lost@b.co").await, Act::Uncertain(_)));
    assert_eq!(sent(), 2, "sent again after a forget");
    // A new one goes as it was written: forgetting is about what the AI knows, never the company's own messages.
    assert!(matches!(mail("b", "a@b.co").await, Act::Did(..)));
    assert_eq!(
        body_of(&got.lock().expect("lock").last().expect("msg").data).replace("\r\n", "\n"),
        text
    );
    let card: i64 = sqlx::query_scalar("select count(*) from needs_attention where company_id = $1::uuid and title like 'Check this first: Email:%'")
        .bind(&co).fetch_one(&db).await.expect("card");
    assert_eq!(card, 1);
}
