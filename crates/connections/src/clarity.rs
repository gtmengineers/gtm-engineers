//! Microsoft Clarity (visitor recordings, clicks that go nowhere, how far people scroll), read straight from Clarity's
//! MCP addresses (`clarity.microsoft.com/mcp/…`), so there's nothing to install. Microsoft's own MCP program (MIT,
//! github.com/microsoft/clarity-mcp-server) is a sign-in and one POST per question; this is those two, in the app.
//!
//! Signing in: the browser opens Clarity's page and comes back to an address on this computer, so it works only where
//! the app and the browser are on the same computer (the Mac app). Clarity knows one public client for this, its MCP
//! one, and has no way to register another. We say who we are in every request (User-Agent).
//!
//! Each company has its own sign-in and its own project, kept sealed. A refresh token works once, and using an old one
//! ends the whole sign-in: one refresh at a time per company, finished even when whoever asked has gone.
use crate::keys::secrets;
use crate::mcp::{self, CallErr, CallOut, Kind, ToolInfo};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

pub const PRESET: &str = "clarity";
pub const NAME: &str = "Microsoft Clarity";
const SITE: &str = "https://clarity.microsoft.com";
const CLIENT: &str = "clarity-mcp-client";
/// Where the company's sign-in is kept, sealed.
const SECRET: &str = "clarity:sign-in";
const SIGN_IN: Duration = Duration::from_secs(600);
const ASK: Duration = Duration::from_secs(55);
pub const ENDED: &str =
    "Microsoft Clarity's sign-in ended. Connect it again in Settings › Connections.";
const DASHBOARD: &str = "query-analytics-dashboard";
const RECORDINGS: &str = "list-session-recordings";
const SORTS: &[&str] = &[
    "SessionStart_DESC",
    "SessionStart_ASC",
    "SessionDuration_ASC",
    "SessionDuration_DESC",
    "SessionClickCount_ASC",
    "SessionClickCount_DESC",
    "PageCount_ASC",
    "PageCount_DESC",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub id: String,
    pub name: String,
}

/// A sign-in, and the project it reads for this company.
#[derive(Clone, PartialEq)]
pub struct Signed {
    refresh: String,
    access: String,
    /// Unix seconds.
    until: i64,
    project: String,
    /// Its name, as people know it.
    name: String,
    /// Read from what's kept, not just signed in.
    kept: bool,
}
/// Never the tokens.
impl std::fmt::Debug for Signed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Signed")
    }
}
impl Signed {
    /// The sign-in the company already had, not one just made.
    pub fn kept(&self) -> bool {
        self.kept
    }
    fn fresh(&self) -> bool {
        self.until - 60 > chrono::Utc::now().timestamp()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Starting,
    /// Waiting for the person to sign in on this page.
    Waiting(String),
    /// Signed in: which project is this company's.
    Pick(Vec<Project>, Signed),
    Failed(String),
}

static NOW: LazyLock<Mutex<HashMap<String, (u64, State)>>> = LazyLock::new(Default::default);
static BASE: Mutex<Option<String>> = Mutex::new(None);
/// Tests stand in a fake Clarity.
pub fn base_for_tests(base: &str) {
    if let Ok(mut b) = BASE.lock() {
        *b = Some(base.to_owned());
    }
}
fn at(path: &str) -> String {
    let base = BASE.lock().ok().and_then(|b| b.clone());
    format!("{}{path}", base.as_deref().unwrap_or(SITE))
}
/// Its address, for the company's list of tools.
pub fn address() -> String {
    format!("{SITE}/mcp")
}

pub fn state(company: &str) -> Option<State> {
    NOW.lock().ok()?.get(company).map(|x| x.1.clone())
}
pub fn forget(company: &str) {
    if let Ok(mut n) = NOW.lock() {
        n.remove(company);
    }
}
fn current(company: &str, run: u64) -> bool {
    NOW.lock()
        .is_ok_and(|n| n.get(company).is_some_and(|x| x.0 == run))
}
/// Only the newest try writes: an older one still waiting can't put its answer over it.
fn set(company: &str, run: u64, s: State) -> bool {
    NOW.lock().is_ok_and(|mut n| match n.get_mut(company) {
        Some(x) if x.0 == run => {
            x.1 = s;
            true
        }
        _ => false,
    })
}

// ---- signing in -----------------------------------------------------------------------------------------------------

/// Start (or start again) connecting: a company already signed in goes straight to its projects. `state` says how it's
/// going.
pub fn start(db: &PgPool, company: &str, other: bool) {
    static RUN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    let run = RUN.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    if let Ok(mut n) = NOW.lock() {
        n.insert(company.to_owned(), (run, State::Starting));
    }
    let (db, co) = (db.clone(), company.to_owned());
    tokio::spawn(async move {
        let end = match connect(&db, &co, run, other).await {
            Ok((p, s)) => State::Pick(p, s),
            Err(e) => State::Failed(e),
        };
        set(&co, run, end);
    });
}

async fn connect(
    db: &PgPool,
    co: &str,
    run: u64,
    other: bool,
) -> Result<(Vec<Project>, Signed), String> {
    if !other
        && let Some(s) = access(db, co, None).await?
        && let Ok(p) = projects(&s.access).await
        && !p.is_empty()
    {
        return Ok((p, s));
    }
    let s = sign_in(co, run).await?;
    let found = match projects(&s.access).await {
        Ok(p) if p.is_empty() => Err("You're signed in, but this account has no Clarity project. Add one at clarity.microsoft.com, or connect with the account that has it.".to_owned()),
        Ok(p) => Ok(p),
        Err(e) => Err(e.why()),
    };
    match found {
        Ok(p) if current(co, run) => Ok((p, s)),
        // Nobody will use it: it isn't left open at Microsoft.
        r => {
            revoke(&s.refresh).await;
            r.and(Err("Started again".into()))
        }
    }
}

fn random() -> Result<String, String> {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).map_err(|_| "Couldn't start the sign-in. Try again.".to_owned())?;
    Ok(URL_SAFE_NO_PAD.encode(b))
}

async fn sign_in(co: &str, run: u64) -> Result<Signed, String> {
    let no = |_| "Couldn't start the sign-in. Try again.".to_owned();
    let (verifier, ours) = (random()?, random()?);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let l = TcpListener::bind("127.0.0.1:0").await.map_err(no)?;
    let back = format!(
        "http://127.0.0.1:{}/callback",
        l.local_addr().map_err(no)?.port()
    );
    let page = url::Url::parse_with_params(
        &at("/oauth/authorize"),
        [
            ("response_type", "code"),
            ("client_id", CLIENT),
            ("redirect_uri", &back),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
            ("state", &ours),
        ],
    )
    .map_err(|_| "Couldn't start the sign-in. Try again.".to_owned())?;
    if !set(co, run, State::Waiting(page.into())) {
        return Err("Started again".into());
    }
    let (mut sock, code) = tokio::select! {
        r = came_back(&l, &ours) => r,
        () = tokio::time::sleep(SIGN_IN) => return Err("Nobody signed in within 10 minutes. Connect again.".into()),
        () = given_up(co, run) => return Err("Started again".into()),
    };
    let r = match code {
        Ok(code) => tokens(&[
            ("grant_type", "authorization_code"),
            ("client_id", CLIENT),
            ("code", &code),
            ("code_verifier", &verifier),
            ("redirect_uri", &back),
        ])
        .await
        .map_err(|e| match e {
            Refused::Ended => "The sign-in didn't finish. Connect again.".to_owned(),
            Refused::Other(e) => e,
        }),
        Err(e) => Err(e),
    };
    match &r {
        Ok(_) => {
            answer(
                &mut sock,
                200,
                "Signed in to Microsoft Clarity",
                "Close this page and go back to GTM Engineers.",
            )
            .await;
        }
        Err(e) => answer(&mut sock, 200, "Not connected", e).await,
    }
    r
}

async fn given_up(co: &str, run: u64) {
    while current(co, run) {
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

/// The browser coming back with our `state`: its code, or why there's none. Anything else that knocks is turned away,
/// and a connection that says nothing (browsers open spare ones) holds nobody up.
async fn came_back(l: &TcpListener, ours: &str) -> (TcpStream, Result<String, String>) {
    let mut knocks = tokio::task::JoinSet::new();
    loop {
        let (mut sock, path) = tokio::select! {
            Ok((s, _)) = l.accept() => { knocks.spawn(asked(s)); continue; }
            Some(Ok(Some(x))) = knocks.join_next(), if !knocks.is_empty() => x,
            else => { tokio::time::sleep(Duration::from_millis(50)).await; continue; }
        };
        let u = url::Url::parse(&format!("http://127.0.0.1{path}")).ok();
        let of = |k: &str| {
            u.as_ref()?
                .query_pairs()
                .find(|(n, _)| n == k)
                .map(|(_, v)| v.into_owned())
        };
        let known = u.as_ref().is_some_and(|u| u.path() == "/callback")
            && of("state").is_some_and(|s| {
                use subtle::ConstantTimeEq;
                bool::from(s.as_bytes().ct_eq(ours.as_bytes()))
            });
        if !known {
            answer(
                &mut sock,
                404,
                "Not found",
                "This address only finishes the Microsoft Clarity sign-in.",
            )
            .await;
            continue;
        }
        let r = match (of("code").filter(|c| !c.is_empty()), of("error")) {
            (_, Some(e)) if e == "access_denied" => {
                Err("You said no on Microsoft Clarity's page. Connect again to change that.".into())
            }
            (_, Some(e)) => Err(format!("The sign-in didn't finish: {}", mcp::cut(&e, 200))),
            (Some(c), None) => Ok(c),
            (None, None) => Err("The sign-in didn't finish. Connect again.".into()),
        };
        return (sock, r);
    }
}
/// A request's path, from its first line.
async fn asked(mut s: TcpStream) -> Option<(TcpStream, String)> {
    let mut buf = Vec::new();
    tokio::time::timeout(Duration::from_secs(20), async {
        let mut b = [0u8; 2048];
        while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = s.read(&mut b).await.ok().filter(|n| *n > 0)?;
            buf.extend_from_slice(&b[..n]);
            if buf.len() > 32_768 {
                return None;
            }
        }
        Some(())
    })
    .await
    .ok()??;
    let head = String::from_utf8_lossy(&buf);
    let mut line = head.lines().next()?.split(' ');
    (line.next()? == "GET").then_some(())?;
    let path = line.next()?.to_owned();
    Some((s, path))
}
async fn answer(s: &mut TcpStream, status: u16, title: &str, say: &str) {
    let safe = |x: &str| {
        x.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    };
    let (title, say) = (safe(title), safe(say));
    let page = format!(
        "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>{title}</title><body style=\"font-family:system-ui,sans-serif;max-width:480px;margin:15vh auto;padding:0 16px\"><h1 style=\"font-size:20px\">{title}</h1><p>{say}</p></body></html>"
    );
    let r = format!(
        "HTTP/1.1 {status} OK\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\ncache-control: no-store\r\ncontent-security-policy: default-src 'none'; style-src 'unsafe-inline'\r\nconnection: close\r\n\r\n{page}",
        page.len()
    );
    let _ = s.write_all(r.as_bytes()).await;
    let _ = s.shutdown().await;
}

// ---- tokens ---------------------------------------------------------------------------------------------------------

enum Refused {
    /// The sign-in is over there: signed out, taken away or too old.
    Ended,
    Other(String),
}
const AWAY: &str = "Couldn't reach Microsoft Clarity. Check your connection and try again.";

fn http() -> Result<reqwest::Client, String> {
    gtm_providers::http_builder()
        .timeout(ASK)
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(concat!("gtm-engineers/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| AWAY.to_owned())
}
async fn tokens(form: &[(&str, &str)]) -> Result<Signed, Refused> {
    let body: String = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(form)
        .finish();
    let r = http()
        .map_err(Refused::Other)?
        .post(at("/oauth/token"))
        .header("content-type", "application/x-www-form-urlencoded")
        .header("accept", "application/json")
        .body(body)
        .send()
        .await
        .map_err(|_| Refused::Other(AWAY.into()))?;
    let status = r.status();
    let v: Value = r.json().await.unwrap_or(Value::Null);
    if v["error"] == "invalid_grant" {
        return Err(Refused::Ended);
    }
    match (
        v["access_token"].as_str(),
        v["refresh_token"].as_str(),
        v["expires_in"].as_f64(),
    ) {
        (Some(a), Some(f), Some(s)) if status.is_success() => Ok(Signed {
            refresh: f.to_owned(),
            access: a.to_owned(),
            until: chrono::Utc::now().timestamp() + s as i64,
            project: String::new(),
            name: String::new(),
            kept: false,
        }),
        _ => {
            eprintln!("[clarity] token: {status} {}", v["error"]);
            Err(Refused::Other(
                "Microsoft Clarity didn't accept the sign-in. Try again in a few minutes.".into(),
            ))
        }
    }
}
async fn revoke(refresh: &str) {
    let body: String = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs([
            ("token", refresh),
            ("token_type_hint", "refresh_token"),
            ("client_id", CLIENT),
        ])
        .finish();
    if let Ok(h) = http() {
        let _ = h
            .post(at("/oauth/revoke"))
            .header("content-type", "application/x-www-form-urlencoded")
            .body(body)
            .send()
            .await;
    }
}

fn db_said(e: &sqlx::Error) -> String {
    eprintln!("[clarity] {e}");
    "Couldn't read the sign-in. Try again.".to_owned()
}
async fn load(db: &PgPool, co: &str) -> Result<Option<Signed>, String> {
    let raw = secrets::get(db, co, SECRET)
        .await
        .map_err(|e| db_said(&e))?;
    Ok(raw
        .and_then(|r| serde_json::from_str::<Value>(&r).ok())
        .and_then(|v| {
            let s = |k: &str| v[k].as_str().map(str::to_owned);
            Some(Signed {
                refresh: s("refresh").filter(|x| !x.is_empty())?,
                access: s("access").unwrap_or_default(),
                until: v["until"].as_i64().unwrap_or(0),
                project: s("project").unwrap_or_default(),
                name: s("name").unwrap_or_default(),
                kept: true,
            })
        }))
}
async fn keep(db: &PgPool, co: &str, s: &Signed) -> Result<(), sqlx::Error> {
    let v = json!({ "refresh": s.refresh, "access": s.access, "until": s.until, "project": s.project, "name": s.name });
    secrets::put(db, co, SECRET, Some(&v.to_string())).await
}

/// One at a time per company, in every process on this database, until the returned transaction is dropped.
async fn alone(
    db: &PgPool,
    co: &str,
) -> Result<sqlx::Transaction<'static, sqlx::Postgres>, sqlx::Error> {
    let mut tx = db.begin().await?;
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("clarity:{co}"))
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

/// The company's sign-in with a working access token, refreshed when it's old or was just turned down. None: not
/// signed in (any more).
async fn access(
    db: &PgPool,
    co: &str,
    turned_down: Option<&str>,
) -> Result<Option<Signed>, String> {
    let good = |s: &Signed| s.fresh() && Some(s.access.as_str()) != turned_down;
    match load(db, co).await? {
        None => return Ok(None),
        Some(s) if good(&s) => return Ok(Some(s)),
        Some(_) => {}
    }
    let (db, co, down) = (db.clone(), co.to_owned(), turned_down.map(str::to_owned));
    // Its own task: a call that's given up half-way must not lose the new token.
    tokio::spawn(async move {
        let _one = alone(&db, &co).await.map_err(|e| db_said(&e))?;
        let Some(was) = load(&db, &co).await? else {
            return Ok(None);
        };
        if was.fresh() && Some(&was.access) != down.as_ref() {
            return Ok(Some(was));
        }
        let r = tokens(&[
            ("grant_type", "refresh_token"),
            ("client_id", CLIENT),
            ("refresh_token", &was.refresh),
        ])
        .await;
        match r {
            Ok(mut s) => {
                s.project = was.project;
                s.name = was.name;
                s.kept = true;
                keep(&db, &co, &s).await.map_err(|e| db_said(&e))?;
                Ok(Some(s))
            }
            Err(Refused::Ended) => {
                secrets::put(&db, &co, SECRET, None)
                    .await
                    .map_err(|e| db_said(&e))?;
                Ok(None)
            }
            Err(Refused::Other(e)) => Err(e),
        }
    })
    .await
    .unwrap_or_else(|_| Err(AWAY.into()))
}

/// The project the kept sign-in reads, once there is one.
pub async fn chosen(db: &PgPool, co: &str) -> Option<Project> {
    let s = load(db, co).await.ok().flatten()?;
    (!s.project.is_empty()).then_some(Project {
        id: s.project,
        name: s.name,
    })
}
/// Still signed in here (Microsoft may have ended it; the next question finds out).
pub async fn signed_in(db: &PgPool, co: &str) -> bool {
    load(db, co).await.ok().flatten().is_some()
}
/// The company's project, picked: the sign-in is kept from here on. One it replaces is ended at Microsoft. False: the
/// sign-in ended while the question was open.
pub async fn pick(
    db: &PgPool,
    co: &str,
    signed: &Signed,
    project: &Project,
) -> Result<bool, sqlx::Error> {
    let one = alone(db, co).await?;
    let was = load(db, co).await.ok().flatten();
    // The kept one may have been refreshed since: today's tokens, never the ones the question was opened with.
    let (mut s, over) = match (signed.kept, was) {
        (true, None) => return Ok(false),
        (true, Some(w)) => (w, None),
        (false, w) => (signed.clone(), w),
    };
    s.project = project.id.clone();
    s.name = project.name.clone();
    keep(db, co, &s).await?;
    drop(one);
    if let Some(w) = over {
        tokio::spawn(async move { revoke(&w.refresh).await });
    }
    Ok(true)
}
/// Removed in Settings: forgotten here and ended at Microsoft.
pub async fn sign_out(db: &PgPool, co: &str) -> Result<(), sqlx::Error> {
    forget(co);
    let one = alone(db, co).await?;
    let was = load(db, co).await.ok().flatten();
    secrets::put(db, co, SECRET, None).await?;
    drop(one);
    if let Some(w) = was {
        tokio::spawn(async move { revoke(&w.refresh).await });
    }
    Ok(())
}

// ---- asking ---------------------------------------------------------------------------------------------------------

enum No {
    Status(u16),
    Said(String),
}
impl No {
    fn why(self) -> String {
        match self {
            No::Status(401) => ENDED.into(),
            No::Status(403) => "Microsoft Clarity says this account can't open that project. Check it's an admin or a member there, or pick another project in Settings › Connections.".into(),
            No::Status(429) => "Microsoft Clarity has had enough questions for now. Try again later.".into(),
            No::Status(400) => "Microsoft Clarity didn't understand that question. Ask one thing at a time, with its dates.".into(),
            No::Status(s) if s >= 500 => "Microsoft Clarity is having trouble. Try again in a few minutes.".into(),
            No::Status(s) => format!("Microsoft Clarity didn't answer ({s}). Try again."),
            No::Said(e) => e,
        }
    }
}
async fn post(access: &str, path: &str, project: Option<&str>, body: &Value) -> Result<Value, No> {
    let mut q = http()
        .map_err(No::Said)?
        .post(at(path))
        .bearer_auth(access)
        .json(body);
    if let Some(p) = project {
        q = q.header("x-clarity-project-id", p);
    }
    let r = q.send().await.map_err(|e| {
        No::Said(if e.is_timeout() {
            "Microsoft Clarity took too long to answer. Try a shorter time or one page.".into()
        } else {
            AWAY.into()
        })
    })?;
    let status = r.status().as_u16();
    if status != 200 {
        eprintln!("[clarity] {path}: {status}");
        return Err(No::Status(status));
    }
    r.json()
        .await
        .map_err(|_| No::Said("Microsoft Clarity's answer couldn't be read. Try again.".into()))
}
async fn projects(access: &str) -> Result<Vec<Project>, No> {
    match post(access, "/mcp/projects/list", None, &json!({})).await {
        Ok(v) => Ok(named(&v)),
        // How it says "none".
        Err(No::Status(404)) => Ok(vec![]),
        Err(e) => Err(e),
    }
}
fn named(v: &Value) -> Vec<Project> {
    v["projects"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let id = p["projectId"].as_str().filter(|x| !x.is_empty())?;
            let s = |k: &str| p[k].as_str().filter(|x| !x.is_empty());
            let name = match (s("name"), s("hostname")) {
                (Some(n), Some(h)) if n != h => format!("{n} · {h}"),
                (n, h) => n.or(h).unwrap_or(id).to_owned(),
            };
            Some(Project {
                id: id.to_owned(),
                name,
            })
        })
        .collect()
}

/// The company's Clarity as one of its tools.
#[derive(Clone)]
pub struct Clarity {
    pub db: PgPool,
    pub company: String,
}
impl std::fmt::Debug for Clarity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Clarity")
    }
}
impl Clarity {
    /// Its tools, once the sign-in and the project are known to work.
    pub async fn list(&self) -> Result<Vec<ToolInfo>, String> {
        let s = access(&self.db, &self.company, None).await?.ok_or(ENDED)?;
        let p = projects(&s.access).await.map_err(No::why)?;
        if p.iter().any(|p| p.id.eq_ignore_ascii_case(&s.project)) {
            Ok(tools())
        } else {
            Err(No::Status(403).why())
        }
    }
    pub async fn call(&self, tool: &str, args: &Value) -> Result<CallOut, CallErr> {
        // Both only read: trying again is always safe.
        let said = |why: String| CallErr { why, unsure: false };
        let Some((path, body)) = question(tool, args) else {
            return Err(said("Microsoft Clarity has no such tool".into()));
        };
        let v = self.ask(path, &body).await.map_err(|e| said(e.why()))?;
        Ok(CallOut {
            text: mcp::cut(&v.to_string(), mcp::MAX_TEXT),
            is_error: false,
        })
    }
    async fn ask(&self, path: &str, body: &Value) -> Result<Value, No> {
        let (db, co) = (&self.db, self.company.as_str());
        let mut s = access(db, co, None)
            .await
            .map_err(No::Said)?
            .ok_or(No::Status(401))?;
        let mut r = post(&s.access, path, Some(&s.project), body).await;
        if matches!(r, Err(No::Status(401))) {
            s = access(db, co, Some(&s.access))
                .await
                .map_err(No::Said)?
                .ok_or(No::Status(401))?;
            r = post(&s.access, path, Some(&s.project), body).await;
        }
        r
    }

    /// The newest visits between two moments (at most 250, all Clarity gives at once), as Clarity sends them.
    pub async fn visits(
        &self,
        from: chrono::DateTime<chrono::Utc>,
        to: chrono::DateTime<chrono::Utc>,
    ) -> Result<Vec<Value>, ReadErr> {
        let args = json!({ "count": MOST_VISITS, "filters": { "date": { "start": from.to_rfc3339(), "end": to.to_rfc3339() } } });
        let (path, body) = question(RECORDINGS, &args).ok_or(ReadErr::Later)?;
        match self.ask(path, &body).await? {
            Value::Array(a) => Ok(a),
            _ => Err(ReadErr::Said(
                "Microsoft Clarity's answer couldn't be read. Try again.".into(),
            )),
        }
    }
    /// One question about numbers, its days in UTC: the rows it answers with. None: Clarity couldn't work it out
    /// (it says so in the answer, not with an error).
    pub async fn numbers(&self, query: &str) -> Result<Option<Vec<Value>>, ReadErr> {
        let v = self
            .ask(
                "/mcp/dashboard/query",
                &json!({ "query": query, "timezone": "UTC" }),
            )
            .await?;
        let failed = !matches!(&v["dataErrorType"], Value::Null)
            && v["dataErrorType"] != 0
            && v["dataErrorType"] != "None";
        Ok(match &v["data"] {
            _ if failed => None,
            Value::Array(a) => Some(a.clone()),
            Value::Object(_) => Some(vec![v["data"].clone()]),
            _ => None,
        })
    }
}
pub const MOST_VISITS: usize = 250;
/// Why the warehouse couldn't read.
#[derive(Debug)]
pub enum ReadErr {
    /// Enough questions for now.
    Later,
    /// Signed out.
    Ended,
    Said(String),
}
impl From<No> for ReadErr {
    fn from(n: No) -> Self {
        match n {
            No::Status(429) => ReadErr::Later,
            No::Status(401) => ReadErr::Ended,
            n => ReadErr::Said(n.why()),
        }
    }
}

/// What a tool sends. The project is never the agent's to choose: it's a header, from the company's own sign-in.
fn question(tool: &str, args: &Value) -> Option<(&'static str, Value)> {
    match tool {
        DASHBOARD => Some((
            "/mcp/dashboard/query",
            json!({
                "query": args["query"].as_str().unwrap_or("").trim(),
                "timezone": iana_time_zone::get_timezone().unwrap_or_else(|_| "UTC".into()),
            }),
        )),
        RECORDINGS => {
            let iso = |t: chrono::DateTime<chrono::Utc>| {
                t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
            };
            let when = |k: &str| {
                let s = args["filters"]["date"][k].as_str()?.trim();
                chrono::DateTime::parse_from_rfc3339(s)
                    .map(|t| t.to_utc())
                    .ok()
                    .or_else(|| {
                        // A day on its own: all of it.
                        let d = chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()?;
                        let t = if k == "end" { (23, 59, 59) } else { (0, 0, 0) };
                        Some(d.and_hms_opt(t.0, t.1, t.2)?.and_utc())
                    })
            };
            let end = when("end").unwrap_or_else(chrono::Utc::now);
            let start = when("start").unwrap_or_else(|| end - chrono::Duration::days(7));
            let (start, end) = (iso(start), iso(end));
            let mut filters = args["filters"].clone();
            if !filters.is_object() {
                filters = json!({});
            }
            filters["date"] = json!({ "start": start, "end": end });
            // A range is always both ends; an open one is null.
            for r in [
                "scrollDepth",
                "sessionDuration",
                "pageDuration",
                "pagesCount",
            ] {
                if filters[r].is_object() {
                    filters[r] = json!({ "min": filters[r]["min"], "max": filters[r]["max"] });
                } else if let Some(o) = filters.as_object_mut() {
                    o.remove(r);
                }
            }
            let sort = args["sortBy"]
                .as_str()
                .and_then(|s| SORTS.iter().position(|x| *x == s))
                .unwrap_or(0);
            let count = args["count"].as_u64().unwrap_or(20).clamp(1, 250);
            Some((
                "/mcp/recordings/sample",
                json!({ "sortBy": sort, "start": start, "end": end, "filters": filters, "count": count }),
            ))
        }
        _ => None,
    }
}

/// The two that read visits, with how to use them well.
pub fn tools() -> Vec<ToolInfo> {
    let tool = |name: &str, title: &str, description: &str, schema: Value| ToolInfo {
        name: name.into(),
        title: title.into(),
        description: description.into(),
        schema,
        kind: Kind::Read,
    };
    let yes = |d: &str| json!({ "type": "boolean", "description": d });
    let words =
        |d: &str| json!({ "type": "array", "items": { "type": "string" }, "description": d });
    let range = |d: &str| {
        json!({ "type": "object", "description": d,
                "properties": { "min": { "type": ["number", "null"] }, "max": { "type": ["number", "null"] } } })
    };
    let pages = |d: &str| {
        json!({ "type": "array", "description": d, "items": { "type": "object", "required": ["url", "operator"], "properties": {
            "url": { "type": "string" },
            "operator": { "type": "string", "enum": ["contains", "startsWith", "endsWith", "excludes", "isExactly", "isExactlyNot", "matchesRegex", "excludesRegex"] } } } })
    };
    vec![
        tool(
            DASHBOARD,
            "Visit numbers",
            "Numbers from visits to the company's site: one question at a time, in plain words with its dates, like \"rage clicks by page, last 7 days\". Start here to find the pages worth looking at. Not for AI bots or crawlers.",
            json!({ "type": "object", "required": ["query"], "properties": { "query": { "type": "string", "description": "One question, with its dates" } } }),
        ),
        tool(
            RECORDINGS,
            "Visitor recordings",
            "Visits as recordings, for finding where people get stuck on a page: ask for rage clicks, dead clicks, quick backs or errors on one page (visitedUrls), the last 7 days, count 20 or fewer. Then say what several visits have in common, what to change on that page, and once it's changed use watch_change.",
            json!({ "type": "object", "properties": {
                "count": { "type": "integer", "description": "How many, up to 250 (20 unless said)" },
                "sortBy": { "type": "string", "enum": SORTS },
                "filters": { "type": "object", "properties": {
                    "date": { "type": "object", "description": "The last 7 days unless said", "properties": {
                        "start": { "type": "string", "description": "UTC, like 2026-12-01T00:00:00.000Z" }, "end": { "type": "string" } } },
                    "visitedUrls": pages("Pages seen in the visit"),
                    "entryUrls": pages("The page it started on"),
                    "exitUrls": pages("The page it ended on"),
                    "referringUrl": { "type": "string" },
                    "rageClickPresent": yes("Clicked again and again in one place"),
                    "deadClickPresent": yes("Clicked something that did nothing"),
                    "quickbackClickPresent": yes("Went to a page and straight back"),
                    "excessiveScrollPresent": yes("Scrolled a lot, looking for something"),
                    "javascriptErrors": words("Error text; an empty string matches any error"),
                    "clickErrors": words("Error text after a click; an empty string matches any"),
                    "clickedText": { "type": "string", "description": "Words on what was clicked" },
                    "smartEvents": words("Like SubmitForm, SignUp, ContactUs, Book, Purchase, BeginCheckout"),
                    "sessionIntent": { "type": "string", "enum": ["Low Intention", "Medium Intention", "High Intention"] },
                    "userType": { "type": "string", "enum": ["NewUser", "ReturningUser"] },
                    "deviceType": { "type": "array", "items": { "type": "string", "enum": ["Mobile", "Tablet", "PC", "Email", "Other"] } },
                    "channel": { "type": "array", "items": { "type": "string", "enum": ["OrganicSearch", "Direct", "Email", "Display", "Social", "PaidSearch", "Other", "Affiliate", "Referral", "Video", "Audio", "SMS", "AITools", "PaidAITools"] } },
                    "source": words("UTM source"),
                    "medium": words("UTM medium"),
                    "campaign": words("UTM campaign"),
                    "country": words("Like United States"),
                    "scrollDepth": range("Percent of the page, 0 to 100"),
                    "sessionDuration": range("Minutes"),
                    "pageDuration": range("Minutes"),
                    "pagesCount": range("Pages in the visit"),
                } } } }),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projects_read_as_people_know_them() {
        let v = json!({ "projects": [
            { "projectId": "a1", "name": "Site", "hostname": "fernway.com" }, { "projectId": "b2", "name": null, "hostname": "b.com" },
            { "projectId": "c3", "name": null, "hostname": null }, { "name": "no id" }] });
        let names: Vec<String> = named(&v).into_iter().map(|p| p.name).collect();
        assert_eq!(names, ["Site · fernway.com", "b.com", "c3"]);
    }
    #[test]
    fn recordings_are_asked_for_as_clarity_wants_them() {
        let (path, b) = question(
            RECORDINGS,
            &json!({ "sortBy": "PageCount_DESC", "projectId": "theirs", "filters": {
                "rageClickPresent": true, "scrollDepth": { "max": 30 }, "date": { "start": "2026-12-01", "end": "2026-12-07T10:00:00Z" } } }),
        )
        .expect("known");
        assert_eq!(path, "/mcp/recordings/sample");
        assert_eq!(
            b,
            json!({ "sortBy": 7, "count": 20, "start": "2026-12-01T00:00:00.000Z", "end": "2026-12-07T10:00:00.000Z", "filters": {
                "rageClickPresent": true, "scrollDepth": { "min": null, "max": 30 },
                "date": { "start": "2026-12-01T00:00:00.000Z", "end": "2026-12-07T10:00:00.000Z" } } })
        );
        assert!(question(RECORDINGS, &Value::Null).is_some());
        assert!(question("delete-topic-insight", &json!({})).is_none());
    }
}
