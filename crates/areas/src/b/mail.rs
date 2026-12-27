//! Email the app itself sends (never outreach: that goes through the customer's own Instantly or Smartlead). Two
//! front doors, as in the app:
//!
//! * `send_email` (the app's lib/server/email.ts): the install's own mail server, set in Settings › Email and files
//!   (install setting `email.smtp`: host, port, user, pass, from), else Resend (RESEND_API_KEY, from EMAIL_FROM or
//!   MAIL_FROM). Nothing set up: "Email isn't set up yet: Settings › Email and files", and callers keep the item in the
//!   app. Invites from Team, review asks, budget mails, table mentions, scheduled reports, the Send test email button.
//! * `send_mail` (the app's pipeline/b/mail.ts): MAIL_MODE=live + RESEND_API_KEY (Resend) or SMTP_URL
//!   (smtp://user:pass@host:587 with STARTTLS, smtps://…:465), from MAIL_FROM. Anything else is off: nothing is sent,
//!   sign-in and invite links print to the server log and the screen offers the link to copy. Sign-in links, the chat
//!   invite, a Chief mention, health alerts.
//!
//! A failed send never breaks the caller: it answers the reason. One small SMTP client below (EHLO, STARTTLS or
//! implicit TLS, AUTH, one plain-text message) serves both.
use gtm_db::effects::{self, Act, Fail, Key, Who};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::{Arc, LazyLock};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;

pub const EMAIL_KEY: &str = "email.smtp";
const NOT_SET_UP: &str = "Email isn't set up yet: Settings › Email and files";

/// An email server (Settings › Email and files).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Smtp {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub pass: String,
    pub from: String,
    /// Implicit TLS; None means "when the port is 465".
    pub secure: Option<bool>,
}
impl Smtp {
    pub fn from_value(v: &Value) -> Option<Smtp> {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_owned();
        let host = s("host");
        if host.is_empty() {
            return None;
        }
        Some(Smtp {
            host,
            port: v["port"]
                .as_f64()
                .filter(|p| *p > 0.0 && *p < 65536.0)
                .map_or(465, |p| p as u16),
            user: s("user"),
            pass: s("pass"),
            from: s("from"),
            secure: v["secure"].as_bool(),
        })
    }
    fn implicit_tls(&self) -> bool {
        self.secure.unwrap_or(self.port == 465)
    }
}

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

/// What an install setting's seal is tied to (its row).
pub fn install_ctx(key: &str) -> String {
    format!("install_settings|{key}")
}

/// One saved install setting, opened (None when missing or it won't open). Sealed the old way: written back as v2.
pub async fn install_get(db: &PgPool, key: &str) -> Option<Value> {
    let v: Option<String> = sqlx::query_scalar("select value from install_settings where key = $1")
        .bind(key)
        .fetch_optional(db)
        .await
        .ok()
        .flatten();
    let v = v.filter(|v| !v.is_empty())?;
    let keys = crate::abm_linkedin::util::abm_key_from_env();
    let o = keys.open(&install_ctx(key), &v)?;
    let out: Value = serde_json::from_slice(&o.plain).ok()?;
    if o.stale
        && let Ok(now) = keys.seal(&install_ctx(key), out.to_string().as_bytes())
    {
        let _ = sqlx::query("update install_settings set value = $3 where key = $1 and value = $2")
            .bind(key)
            .bind(&v)
            .bind(now)
            .execute(db)
            .await;
    }
    Some(out)
}

/// The install's saved email server, opened (None when there's none or it won't open).
pub async fn saved_smtp(db: &PgPool) -> Option<Smtp> {
    install_get(db, EMAIL_KEY)
        .await
        .as_ref()
        .and_then(Smtp::from_value)
}

/// The app's `emailReady()`: a saved email server, or RESEND_API_KEY.
pub async fn email_ready(db: &PgPool) -> bool {
    env("RESEND_API_KEY").is_some() || saved_smtp(db).await.is_some()
}

/// Up to 20 distinct, lower-cased addresses that look like addresses.
pub fn clean(to: &[String]) -> Vec<String> {
    static OK: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"^[^@\s]+@[^@\s]+\.[^@\s]+$").expect("re"));
    let mut out: Vec<String> = vec![];
    for x in to {
        let x = x.trim().to_lowercase();
        if OK.is_match(&x) && !out.contains(&x) {
            out.push(x);
        }
    }
    out.truncate(20);
    out
}
fn cut(s: &str, n: usize) -> String {
    crate::toolkit::js::slice(s, n)
}

/// One email through a given server (the Send test email button) or the saved one. Err is in plain words.
pub async fn send_via(s: &Smtp, to: &[String], subject: &str, text: &str) -> Result<(), String> {
    via(s, to, subject, text).await.map_err(|e| smtp_why(&e))
}
async fn via(s: &Smtp, to: &[String], subject: &str, text: &str) -> Result<(), SmtpError> {
    let m = Mail {
        to: to.to_vec(),
        subject: cut(subject, 160),
        text: cut(text, 20000),
        reply_to: None,
    };
    talk(&Server::from_smtp(s), &s.from, to, &m).await
}

/// One email to the team, at most once: `kind` + `target` say what it is, `rev` which one of it (an invite's
/// token, the ask it reminds of, the run it reports). A lost answer is unsure: it isn't sent again, Work asks a person
/// to look. The ledger keeps who and the subject, never the text (it can hold a sign-in link).
pub struct Once<'a> {
    pub company: &'a str,
    pub kind: &'a str,
    pub target: &'a str,
    pub rev: &'a str,
    pub who: Who,
}
pub async fn send_once(
    db: &PgPool,
    once: &Once<'_>,
    to: &[String],
    subject: &str,
    text: &str,
) -> Result<Act, sqlx::Error> {
    effects::act(
        db,
        &Key::new(once.company, once.kind, once.target, once.rev),
        &once.who,
        &format!("Email: {}", cut(subject, 120)),
        &json!({ "to": clean(to), "subject": subject }),
        |_| async {
            leave(db, to, subject, text).await?;
            Ok((None, Value::Null))
        },
    )
    .await
}
/// `send_once` for a screen: Err says why it isn't out.
pub async fn send_once_said(
    db: &PgPool,
    once: &Once<'_>,
    to: &[String],
    subject: &str,
    text: &str,
) -> Result<(), String> {
    match send_once(db, once, to, subject, text).await {
        Ok(a) if a.out().is_some() => Ok(()),
        Ok(a) => Err(a.why()),
        Err(e) => {
            eprintln!("email {}: {e}", once.kind);
            Err("Couldn't send".into())
        }
    }
}

/// The app's `sendEmail`: the saved email server, else Resend, else not set up. The raw send: callers go through
/// `send_once`.
pub async fn send_email(
    db: &PgPool,
    to: &[String],
    subject: &str,
    text: &str,
) -> Result<(), String> {
    leave(db, to, subject, text)
        .await
        .map_err(|e| e.why().to_owned())
}
async fn leave(db: &PgPool, to: &[String], subject: &str, text: &str) -> Result<(), Fail> {
    let no = |w: &str| Err(Fail::Refused(w.into()));
    let smtp = saved_smtp(db).await;
    let resend = env("RESEND_API_KEY");
    if smtp.is_none() && resend.is_none() {
        return no(NOT_SET_UP);
    }
    let list = clean(to);
    if list.is_empty() {
        return no("No one to send it to");
    }
    if let Some(s) = smtp {
        return via(&s, &list, subject, text).await.map_err(|e| {
            let why = smtp_why(&e);
            if e.unsure {
                Fail::Uncertain(why)
            } else {
                Fail::Refused(why)
            }
        });
    }
    let from = env("EMAIL_FROM")
        .or_else(|| env("MAIL_FROM"))
        .unwrap_or_else(|| "GTM Engineers <noreply@localhost>".into());
    let body =
        json!({ "from": from, "to": list, "subject": cut(subject, 160), "text": cut(text, 20000) });
    match resend_post(&body).await {
        Ok(200..=299) => Ok(()),
        Ok(st) => Err(Fail::from_http(st, format!("Couldn't send ({st})"))),
        Err(e) => Err(Fail::from_transport(!e.is_connect(), "Couldn't send")),
    }
}

async fn resend_post(body: &Value) -> Result<u16, reqwest::Error> {
    let base = env("RESEND_BASE_URL").unwrap_or_else(|| "https://api.resend.com".into());
    let r = gtm_providers::http()
        .post(format!("{base}/emails"))
        .bearer_auth(env("RESEND_API_KEY").unwrap_or_default())
        .json(body)
        .timeout(Duration::from_secs(15))
        .send()
        .await?;
    Ok(r.status().as_u16())
}

// ---- pipeline/b/mail.ts: MAIL_MODE, Resend or SMTP_URL ------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct Mail {
    pub to: Vec<String>,
    pub subject: String,
    pub text: String,
    pub reply_to: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    pub sent: bool,
    /// resend | smtp | off
    pub via: &'static str,
    pub error: Option<String>,
}
#[derive(Debug, Clone)]
pub struct Mode {
    pub live: bool,
    pub via: &'static str,
    pub from: String,
    pub why: Option<&'static str>,
}
pub fn mode() -> Mode {
    let from = env("MAIL_FROM")
        .or_else(|| env("EMAIL_FROM"))
        .unwrap_or_else(|| "GTM Engineers <noreply@localhost>".into());
    let off = |why| Mode {
        live: false,
        via: "off",
        from: from.clone(),
        why: Some(why),
    };
    if env("MAIL_MODE").as_deref() != Some("live") {
        return off("Email is off (MAIL_MODE isn't live): links print to the server console");
    }
    if env("RESEND_API_KEY").is_some() {
        return Mode {
            live: true,
            via: "resend",
            from,
            why: None,
        };
    }
    if env("SMTP_URL").is_some() {
        return Mode {
            live: true,
            via: "smtp",
            from,
            why: None,
        };
    }
    off("MAIL_MODE=live but there's no RESEND_API_KEY or SMTP_URL: nothing can be sent")
}

/// The app's `sendMail`.
pub async fn send_mail(m: &Mail) -> Sent {
    let md = mode();
    if !md.live {
        return Sent {
            sent: false,
            via: "off",
            error: md.why.map(str::to_owned),
        };
    }
    let to = clean(&m.to);
    let fail = |e: String| Sent {
        sent: false,
        via: md.via,
        error: Some(cut(&e, 200)),
    };
    if to.is_empty() {
        return fail("No one to send it to".into());
    }
    if md.via == "resend" {
        let mut body = json!({ "from": md.from, "to": to, "subject": cut(&m.subject, 160), "text": cut(&m.text, 20000) });
        if let Some(r) = &m.reply_to {
            body["reply_to"] = json!(r);
        }
        return match resend_post(&body).await {
            Ok(200..=299) => Sent {
                sent: true,
                via: "resend",
                error: None,
            },
            Ok(st) => fail(format!("Resend answered {st}")),
            Err(e) => fail(e.to_string()),
        };
    }
    let server = match Server::from_url(&env("SMTP_URL").unwrap_or_default()) {
        Some(s) => s,
        None => return fail("SMTP_URL isn't an smtp:// or smtps:// address".into()),
    };
    match talk(&server, &md.from, &to, m).await {
        Ok(()) => Sent {
            sent: true,
            via: "smtp",
            error: None,
        },
        Err(e) => fail(e.message),
    }
}

/// A one-use sign-in link (15 minutes). Off: printed to the server's log.
pub async fn send_login_link(email: &str, url: &str) -> bool {
    if !mode().live {
        println!("\n[mail off] Sign-in link for {email} (15 minutes, one use):\n  {url}\n");
        return false;
    }
    let r = send_mail(&Mail {
        to: vec![email.to_owned()],
        subject: "Your GTM Engineers sign-in link".into(),
        text: format!("Sign in to GTM Engineers:\n\n{url}\n\nThe link works once, for 15 minutes. If you didn't ask for it, ignore this email."),
        reply_to: None,
    })
    .await;
    if !r.sent {
        eprintln!(
            "[mail] sign-in link not sent: {}",
            r.error.as_deref().unwrap_or("")
        );
    }
    r.sent
}

/// An invite to a company (7 days): the app's mail when it's on, else the company's own email server (Settings ›
/// Email and files). Neither: printed to the server's log and the screen offers the link to copy. Err is in plain
/// words for the screen (never a setting name).
pub async fn send_invite(
    db: &PgPool,
    company_id: &str,
    email: &str,
    url: &str,
    company: &str,
    by: &str,
) -> Result<(), String> {
    let by = if by.is_empty() { "Your team" } else { by };
    let subject = format!("{by} invited you to {company} on GTM Engineers");
    let text = format!(
        "{by} invited you to work with {company}'s marketing agents on GTM Engineers.\n\nJoin:\n\n{url}\n\nThe link works once, for 7 days."
    );
    if !mode().live {
        if saved_smtp(db).await.is_some() {
            // Each invite has its own link, so its own email.
            let once = Once {
                company: company_id,
                kind: "email.invite",
                target: &email.to_lowercase(),
                rev: &Key::content_revision(&json!(url)),
                who: Who::approval(None, "team.invite"),
            };
            return send_once_said(db, &once, &[email.to_owned()], &subject, &text).await;
        }
        println!("\n[mail off] Invite for {email} to {company} (7 days):\n  {url}\n");
        return Err(NOT_SET_UP.into());
    }
    let r = send_mail(&Mail {
        to: vec![email.to_owned()],
        subject,
        text,
        reply_to: None,
    })
    .await;
    if r.sent {
        Ok(())
    } else {
        Err(r.error.unwrap_or_else(|| "Couldn't send".into()))
    }
}

/// Health alerts to ADMIN_EMAILS. Off: nothing is sent (Admin still shows them).
pub async fn send_alert_mail(subject: &str, text: &str) -> Sent {
    let to: Vec<String> = env("ADMIN_EMAILS")
        .unwrap_or_default()
        .split(',')
        .map(|x| x.trim().to_owned())
        .filter(|x| !x.is_empty())
        .collect();
    if to.is_empty() {
        return Sent {
            sent: false,
            via: "off",
            error: Some("No ADMIN_EMAILS".into()),
        };
    }
    send_mail(&Mail {
        to,
        subject: subject.into(),
        text: text.into(),
        reply_to: None,
    })
    .await
}

// ---- SMTP ---------------------------------------------------------------------------------------------------------

/// Where to send and how.
#[derive(Debug, Clone)]
pub struct Server {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub pass: String,
    pub implicit_tls: bool,
}
impl Server {
    fn from_smtp(s: &Smtp) -> Server {
        Server {
            host: s.host.clone(),
            port: s.port,
            user: s.user.clone(),
            pass: s.pass.clone(),
            implicit_tls: s.implicit_tls(),
        }
    }
    /// smtp://user:pass@host:587 (STARTTLS when offered) or smtps://…:465 (TLS from the start).
    pub fn from_url(u: &str) -> Option<Server> {
        let u = url::Url::parse(u).ok()?;
        let smtps = match u.scheme() {
            "smtps" => true,
            "smtp" => false,
            _ => return None,
        };
        let dec = |s: &str| {
            percent_encoding::percent_decode_str(s)
                .decode_utf8_lossy()
                .into_owned()
        };
        let port = u.port().unwrap_or(if smtps { 465 } else { 587 });
        Some(Server {
            host: u.host_str()?.to_owned(),
            port,
            user: dec(u.username()),
            pass: dec(u.password().unwrap_or("")),
            implicit_tls: smtps || port == 465,
        })
    }
}

/// What went wrong talking to the server: a nodemailer-style code (EAUTH, ENOTFOUND, ETIMEDOUT, ECONNREFUSED or the
/// server's reply code) and its words.
#[derive(Debug, Clone)]
pub struct SmtpError {
    pub code: String,
    pub message: String,
    /// The whole message was handed over and no clear answer came back: it may have been sent.
    pub unsure: bool,
}
fn err(code: &str, message: impl Into<String>) -> SmtpError {
    SmtpError {
        code: code.into(),
        message: message.into(),
        unsure: false,
    }
}

/// Plain words for the server's answer; the server's own message follows so the person can act on it.
pub fn smtp_why(e: &SmtpError) -> String {
    let all = format!("{} {}", e.code, e.message);
    let re = |p: &str| {
        regex::RegexBuilder::new(p)
            .case_insensitive(true)
            .build()
            .expect("re")
    };
    let head = if e.code == "ENOTLS" {
        "The email server doesn't offer encryption, so the password wasn't sent"
    } else if re(r"EAUTH|535|534|Invalid login|not accepted|authentication").is_match(&all) {
        "The email server didn't accept the user or password"
    } else if re(r"ENOTFOUND|EAI_AGAIN").is_match(&all) {
        "Couldn't find that email server: check the host"
    } else if re(r"ETIMEDOUT|ECONNREFUSED|ESOCKET|ECONNECTION|timeout").is_match(&all) {
        "Couldn't reach the email server: check the host and port"
    } else if re(r"sender|from address|not owned|verif|550|553|554").is_match(&e.message) {
        "The server refused the From address"
    } else {
        "The email server refused it"
    };
    let m = e.message.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("{head} ({})", cut(&m, 160))
}

/// The address inside "Name <a@b.c>".
fn addr(s: &str) -> String {
    match (s.find('<'), s.rfind('>')) {
        (Some(a), Some(b)) if b > a => s[a + 1..b].trim().to_owned(),
        _ => s.trim().to_owned(),
    }
}
fn b64(s: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(s)
}

/// The message as sent after DATA (the app's `smtpMessage`): plain text, UTF-8, base64 body in 76-character lines.
pub fn message(from: &str, to: &[String], m: &Mail, date: chrono::DateTime<chrono::Utc>) -> String {
    let enc = |s: &str| {
        if s.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
            s.to_owned()
        } else {
            format!("=?UTF-8?B?{}?=", b64(s.as_bytes()))
        }
    };
    let domain = addr(from)
        .rsplit_once('@')
        .map_or_else(|| "localhost".to_owned(), |(_, d)| d.to_owned());
    let mut head = vec![
        format!("From: {from}"),
        format!("To: {}", to.join(", ")),
        format!("Subject: {}", enc(&cut(&m.subject, 160))),
        format!("Date: {}", date.format("%a, %d %b %Y %H:%M:%S GMT")),
        format!("Message-ID: <{}@{domain}>", uuid::Uuid::new_v4()),
        "MIME-Version: 1.0".into(),
        "Content-Type: text/plain; charset=utf-8".into(),
        "Content-Transfer-Encoding: base64".into(),
    ];
    if let Some(r) = &m.reply_to {
        head.push(format!("Reply-To: {r}"));
    }
    let body = b64(cut(&m.text, 20000).as_bytes());
    let lines: Vec<&str> = body
        .as_bytes()
        .chunks(76)
        .map(|c| std::str::from_utf8(c).unwrap_or(""))
        .collect();
    format!("{}\r\n\r\n{}\r\n", head.join("\r\n"), lines.join("\r\n"))
}

trait Io: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Io for T {}

struct Conn {
    io: Box<dyn Io>,
    buf: Vec<u8>,
}
const STEP: Duration = Duration::from_secs(30);
impl Conn {
    /// One reply (all its lines): (code, the lines joined).
    async fn reply(&mut self) -> Result<(u16, String), SmtpError> {
        let mut lines: Vec<String> = vec![];
        loop {
            while let Some(i) = self.buf.windows(2).position(|w| w == b"\r\n") {
                let line = String::from_utf8_lossy(&self.buf[..i]).into_owned();
                self.buf.drain(..i + 2);
                let done = line.len() < 4 || line.as_bytes()[3] == b' ';
                lines.push(line);
                if done {
                    let last = lines.last().cloned().unwrap_or_default();
                    let code = last.get(..3).and_then(|c| c.parse().ok()).unwrap_or(0);
                    return Ok((code, lines.join("\n")));
                }
            }
            let mut chunk = [0u8; 4096];
            let n = tokio::time::timeout(STEP, self.io.read(&mut chunk))
                .await
                .map_err(|_| err("ETIMEDOUT", "SMTP timed out"))?
                .map_err(|e| err("ESOCKET", e.to_string()))?;
            if n == 0 {
                return Err(err("ECONNECTION", "The server closed the connection"));
            }
            self.buf.extend_from_slice(&chunk[..n]);
        }
    }
    async fn cmd(&mut self, line: Option<&str>, want: u16) -> Result<String, SmtpError> {
        if let Some(l) = line {
            tokio::time::timeout(STEP, self.io.write_all(format!("{l}\r\n").as_bytes()))
                .await
                .map_err(|_| err("ETIMEDOUT", "SMTP timed out"))?
                .map_err(|e| err("ESOCKET", e.to_string()))?;
        }
        let (code, text) = self.reply().await?;
        if code != want {
            return Err(err(&code.to_string(), cut(&text.replace('\n', " "), 200)));
        }
        Ok(text)
    }
}

// ring is the provider this build has (as reqwest and sqlx use here); its "no post-quantum" deprecation is noted.
#[allow(deprecated)]
static TLS: LazyLock<Option<Arc<tokio_rustls::rustls::ClientConfig>>> = LazyLock::new(|| {
    use tokio_rustls::rustls;
    let mut roots = rustls::RootCertStore::empty();
    for c in rustls_native_certs::load_native_certs().certs {
        let _ = roots.add(c);
    }
    let cfg = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .ok()?
    .with_root_certificates(roots)
    .with_no_client_auth();
    Some(Arc::new(cfg))
});
async fn tls<S: AsyncRead + AsyncWrite + Unpin + Send + 'static>(
    s: S,
    host: &str,
) -> Result<Box<dyn Io>, SmtpError> {
    let cfg = TLS
        .clone()
        .ok_or_else(|| err("ESOCKET", "TLS isn't available"))?;
    let name = tokio_rustls::rustls::pki_types::ServerName::try_from(host.to_owned())
        .map_err(|_| err("ENOTFOUND", format!("getaddrinfo ENOTFOUND {host}")))?;
    let t = tokio::time::timeout(
        Duration::from_secs(15),
        tokio_rustls::TlsConnector::from(cfg).connect(name, s),
    )
    .await
    .map_err(|_| err("ETIMEDOUT", "TLS handshake timed out"))?
    .map_err(|e| err("ESOCKET", e.to_string()))?;
    Ok(Box::new(t))
}

/// On a connection with no TLS: a user or password to send, to a server that isn't on this computer.
fn refuse_plain(s: &Server) -> bool {
    !s.implicit_tls && !(s.user.is_empty() && s.pass.is_empty()) && !loopback(&s.host)
}

/// A mail server on this computer (127.0.0.1, ::1, localhost).
fn loopback(host: &str) -> bool {
    let h = host.trim_start_matches('[').trim_end_matches(']');
    h.eq_ignore_ascii_case("localhost")
        || h.parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

/// Send one message (the app's `smtpTalk`): greeting, EHLO, STARTTLS when the server offers it on a plain port (a
/// user and password are never sent without it, except to this computer), AUTH when there's a user, MAIL FROM, each
/// RCPT TO, DATA, the message (dot-stuffed), QUIT.
pub async fn talk(s: &Server, from: &str, to: &[String], m: &Mail) -> Result<(), SmtpError> {
    let tcp = match tokio::time::timeout(
        Duration::from_secs(15),
        TcpStream::connect((s.host.as_str(), s.port)),
    )
    .await
    {
        Err(_) => return Err(err("ETIMEDOUT", "Connection timeout")),
        Ok(Err(e)) => {
            return Err(match e.kind() {
                std::io::ErrorKind::ConnectionRefused => err(
                    "ECONNREFUSED",
                    format!("connect ECONNREFUSED {}:{}", s.host, s.port),
                ),
                _ if tokio::net::lookup_host((s.host.as_str(), s.port))
                    .await
                    .is_err() =>
                {
                    err("ENOTFOUND", format!("getaddrinfo ENOTFOUND {}", s.host))
                }
                _ => err("ECONNECTION", e.to_string()),
            });
        }
        Ok(Ok(t)) => t,
    };
    let io: Box<dyn Io> = if s.implicit_tls {
        tls(tcp, &s.host).await?
    } else {
        Box::new(tcp)
    };
    let mut c = Conn { io, buf: vec![] };
    c.cmd(None, 220).await?;
    let mut ehlo = c.cmd(Some("EHLO gtmengineers"), 250).await?;
    let offers = |e: &str, what: &str| {
        e.lines().any(|l| {
            l.get(4..)
                .is_some_and(|x| x.to_uppercase().starts_with(what))
        })
    };
    if !s.implicit_tls && offers(&ehlo, "STARTTLS") {
        c.cmd(Some("STARTTLS"), 220).await?;
        // Nothing may be left over from before the handshake; the plain socket goes inside the TLS one.
        let plain = std::mem::replace(&mut c.io, Box::new(tokio::io::duplex(1).0));
        c.io = tls(plain, &s.host).await?;
        c.buf.clear();
        ehlo = c.cmd(Some("EHLO gtmengineers"), 250).await?;
    } else if refuse_plain(s) {
        // Never send a user and password unencrypted (security hole 8): no plain fallback. Only a mail server on
        // this computer (a local bridge) may take them without TLS, since they never leave the machine.
        let _ = c.io.write_all(b"QUIT\r\n").await;
        return Err(err(
            "ENOTLS",
            "The server didn't offer STARTTLS; use port 465 (TLS) or turn on STARTTLS",
        ));
    }
    if !s.user.is_empty() {
        let auth_line = ehlo
            .lines()
            .find(|l| {
                l.get(4..)
                    .is_some_and(|x| x.to_uppercase().starts_with("AUTH"))
            })
            .map(str::to_uppercase)
            .unwrap_or_default();
        let r = if auth_line.contains("PLAIN") && !auth_line.contains("LOGIN") {
            let token = b64(format!("\0{}\0{}", s.user, s.pass).as_bytes());
            c.cmd(Some(&format!("AUTH PLAIN {token}")), 235).await
        } else {
            match c.cmd(Some("AUTH LOGIN"), 334).await {
                Ok(_) => match c.cmd(Some(&b64(s.user.as_bytes())), 334).await {
                    Ok(_) => c.cmd(Some(&b64(s.pass.as_bytes())), 235).await,
                    Err(e) => Err(e),
                },
                Err(e) => Err(e),
            }
        };
        r.map_err(|e| err("EAUTH", format!("Invalid login: {}", e.message)))?;
    }
    c.cmd(Some(&format!("MAIL FROM:<{}>", addr(from))), 250)
        .await?;
    for t in to {
        c.cmd(Some(&format!("RCPT TO:<{t}>")), 250).await?;
    }
    c.cmd(Some("DATA"), 354).await?;
    let msg = message(from, to, m, chrono::Utc::now());
    let stuffed = msg
        .split("\r\n")
        .map(|l| {
            if l.starts_with('.') {
                format!(".{l}")
            } else {
                l.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\r\n");
    c.cmd(Some(&format!("{stuffed}.")), 250)
        .await
        .map_err(|e| SmtpError {
            // A reply code is the server's own no.
            unsure: e.code.parse::<u16>().is_err(),
            ..e
        })?;
    let _ = c.io.write_all(b"QUIT\r\n").await;
    let _ = c.io.shutdown().await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plain_words_and_message() {
        assert_eq!(
            smtp_why(&err("EAUTH", "Invalid login: 535 5.7.8 bad credentials")),
            "The email server didn't accept the user or password (Invalid login: 535 5.7.8 bad credentials)"
        );
        assert!(
            smtp_why(&err("ENOTFOUND", "getaddrinfo ENOTFOUND nope.invalid"))
                .starts_with("Couldn't find that email server")
        );
        assert!(
            smtp_why(&err("ECONNREFUSED", "connect ECONNREFUSED 127.0.0.1:1"))
                .starts_with("Couldn't reach the email server")
        );
        assert!(
            smtp_why(&err(
                "553",
                "553 5.7.1 Sender address rejected: not owned by user"
            ))
            .starts_with("The server refused the From address")
        );
        assert!(smtp_why(&err("451", "451 try later")).starts_with("The email server refused it"));
        assert!(
            smtp_why(&err("ENOTLS", "x")).starts_with("The email server doesn't offer encryption")
        );
        // No STARTTLS offered: a password goes nowhere unencrypted, except to a server on this computer.
        let sv = |host: &str, user: &str, tls: bool| Server {
            host: host.into(),
            port: 587,
            user: user.into(),
            pass: if user.is_empty() {
                String::new()
            } else {
                "pw".into()
            },
            implicit_tls: tls,
        };
        assert!(refuse_plain(&sv("smtp.example.com", "me", false)));
        assert!(!refuse_plain(&sv("smtp.example.com", "me", true)));
        assert!(!refuse_plain(&sv("smtp.example.com", "", false)));
        for h in ["127.0.0.1", "localhost", "::1", "[::1]"] {
            assert!(!refuse_plain(&sv(h, "me", false)), "{h}");
        }
        let m = message(
            "GTM <a@b.co>",
            &["x@y.co".into()],
            &Mail {
                subject: "Héllo".into(),
                text: "hi".into(),
                ..Default::default()
            },
            chrono::DateTime::from_timestamp(0, 0).expect("t"),
        );
        assert!(m.contains("Subject: =?UTF-8?B?SMOpbGxv?="), "{m}");
        assert!(m.contains("Date: Thu, 01 Jan 1970 00:00:00 GMT"));
        assert!(m.ends_with("\r\n\r\naGk=\r\n"));
        let s = Server::from_url("smtp://us%40er:p%3Ass@mail.example.com").expect("url");
        assert_eq!(
            (s.user.as_str(), s.pass.as_str(), s.port, s.implicit_tls),
            ("us@er", "p:ss", 587, false)
        );
        assert!(
            Server::from_url("smtps://mail.example.com")
                .expect("url")
                .implicit_tls
        );
        assert_eq!(
            clean(&[" A@B.co ".into(), "a@b.co".into(), "nope".into()]),
            vec!["a@b.co".to_owned()]
        );
    }
}
