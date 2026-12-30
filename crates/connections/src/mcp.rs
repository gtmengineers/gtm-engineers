//! A small MCP client for tools a company adds itself (Settings › Connections › Add a tool): start a
//! session (initialize), list its tools (tools/list), call one (tools/call). Remote servers over streamable HTTP, with
//! the older SSE transport as a fallback; local commands over stdio (the Mac app only). Every step has a time limit
//! and a size limit, and every failure is said in plain words.
//!
//! Written here rather than pulling in an SDK: three JSON-RPC calls over the HTTP client we already use, and no new
//! runtime to keep in step with.

use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// The protocol version we ask for (servers answer with the one they speak).
pub const PROTOCOL: &str = "2025-06-18";
/// Longest wait for listing tools, and for one call.
pub const LIST_TIMEOUT: Duration = Duration::from_secs(30);
pub const CALL_TIMEOUT: Duration = Duration::from_secs(60);
/// The most we read from a server for one answer.
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
/// The most of a tool's answer we keep (for the chat and the AI).
pub const MAX_TEXT: usize = 20_000;

/// How to reach a server.
#[derive(Clone, Debug)]
pub enum Transport {
    Http {
        url: String,
        headers: Vec<(String, String)>,
    },
    Stdio {
        command: String,
        args: Vec<String>,
        env: Vec<(String, String)>,
    },
    /// A tool the company signed in to (`apps.rs`).
    App(crate::apps::App),
    /// Microsoft Clarity, by the company's sign-in (`clarity.rs`).
    Clarity(crate::clarity::Clarity),
}

/// Read or change: a read tool runs freely, a change asks first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Read,
    Change,
}
impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Read => "read",
            Kind::Change => "change",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "read" => Some(Kind::Read),
            "change" => Some(Kind::Change),
            _ => None,
        }
    }
}

/// One tool a server offers.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolInfo {
    pub name: String,
    pub title: String,
    pub description: String,
    pub schema: Value,
    pub kind: Kind,
}

/// What a call gave back.
#[derive(Clone, Debug, PartialEq)]
pub struct CallOut {
    pub text: String,
    /// The tool itself said it failed.
    pub is_error: bool,
}

/// Why a call gave nothing back.
#[derive(Clone, Debug, PartialEq)]
pub struct CallErr {
    pub why: String,
    /// It was sent and its answer never came: it may have run there.
    pub unsure: bool,
}

/// Read or change, from the server's own label and nothing else: only a tool it marks read-only is a read. A tool with
/// no label may do anything whatever its name says (`get_and_pause`), so it is a change and asks first.
pub fn classify(annotations: &Value) -> Kind {
    if annotations["readOnlyHint"] == json!(true) && annotations["destructiveHint"] != json!(true) {
        Kind::Read
    } else {
        Kind::Change
    }
}

// ---- where a server may be ------------------------------------------------------------------------------------------

static ALLOW_LOCAL: AtomicBool = AtomicBool::new(false);
static ALLOW_STDIO: AtomicBool = AtomicBool::new(false);
/// Tests run their fake servers on this machine: let a hosted server reach them.
pub fn allow_local_for_tests(on: bool) {
    ALLOW_LOCAL.store(on, Ordering::SeqCst);
}
/// Tests start a fake local tool as the Mac app would.
pub fn allow_stdio_for_tests(on: bool) {
    ALLOW_STDIO.store(on, Ordering::SeqCst);
}
/// A local command may run here: the Mac app only.
pub fn stdio_allowed() -> bool {
    desktop() || ALLOW_STDIO.load(Ordering::SeqCst)
}
/// The Mac app runs the server on the person's own computer.
pub fn desktop() -> bool {
    std::env::var("GTM_DESKTOP").as_deref() == Ok("1")
}

fn private_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v) => {
            v.is_loopback()
                || v.is_private()
                || v.is_link_local()
                || v.is_unspecified()
                || v.is_broadcast()
                || v.octets()[0] == 100 && (64..128).contains(&v.octets()[1]) // carrier-grade NAT
        }
        std::net::IpAddr::V6(v) => {
            v.is_loopback()
                || v.is_unspecified()
                || (v.segments()[0] & 0xfe00) == 0xfc00
                || (v.segments()[0] & 0xffc0) == 0xfe80
                || v.to_ipv4_mapped()
                    .is_some_and(|m| private_ip(std::net::IpAddr::V4(m)))
        }
    }
}

/// A server address we'll call: http(s), no key in it for the screen to show, and (on a hosted server) a public
/// address over https only. The Mac app may reach this computer and its network.
pub async fn check_url(raw: &str) -> Result<url::Url, String> {
    let u = url::Url::parse(raw.trim())
        .map_err(|_| "That address doesn't look right. It starts with https://".to_owned())?;
    let local_ok = desktop() || ALLOW_LOCAL.load(Ordering::SeqCst);
    match u.scheme() {
        "https" => {}
        "http" if local_ok => {}
        "http" => return Err("Use an https:// address".into()),
        _ => return Err("That address doesn't look right. It starts with https://".into()),
    }
    let host = u
        .host_str()
        .ok_or("That address has no server name")?
        .to_owned();
    if !local_ok {
        let port = u.port_or_known_default().unwrap_or(443);
        let addrs: Vec<_> = tokio::net::lookup_host((host.as_str(), port))
            .await
            .map_err(|_| format!("Couldn't find {host}. Check the address."))?
            .collect();
        if addrs.is_empty() || addrs.iter().any(|a| private_ip(a.ip())) {
            return Err(
                "That address is on a private network. Only the Mac app can reach tools there."
                    .into(),
            );
        }
    }
    Ok(u)
}

// ---- sessions -------------------------------------------------------------------------------------------------------

static NEXT_ID: AtomicI64 = AtomicI64::new(1);

/// List a server's tools (one short session).
pub async fn list_tools(t: &Transport) -> Result<Vec<ToolInfo>, String> {
    if let Transport::App(a) = t {
        let c = crate::composio::Client::new(&a.base, &a.key);
        return match crate::apps::account(&c, &a.company, &a.toolkit).await {
            Ok(None) if a.account.is_some() => Err("Its sign-in ended. Connect it again.".into()),
            Ok(_) => Ok(crate::apps::abilities(&a.toolkit)),
            Err(e) => Err(crate::apps::said(&e)),
        };
    }
    if let Transport::Clarity(c) = t {
        return c.list().await;
    }
    tokio::time::timeout(LIST_TIMEOUT, async {
        let mut s = Session::open(t).await?;
        let out = list_in(&mut s).await?;
        s.close().await;
        Ok(out)
    })
    .await
    .map_err(|_| "The tool took too long to answer (over 30 seconds).".to_owned())?
}

/// List what an open session offers.
pub(crate) async fn list_in(s: &mut Session) -> Result<Vec<ToolInfo>, String> {
    let mut out = Vec::new();
    let mut cursor: Option<String> = None;
    for _ in 0..20 {
        let params = cursor
            .as_ref()
            .map_or_else(|| json!({}), |c| json!({ "cursor": c }));
        let r = s.request("tools/list", params).await?;
        for t in r["tools"].as_array().into_iter().flatten() {
            let name = t["name"].as_str().unwrap_or("").to_owned();
            if name.is_empty() {
                continue;
            }
            out.push(ToolInfo {
                kind: classify(&t["annotations"]),
                title: t["title"]
                    .as_str()
                    .or_else(|| t["annotations"]["title"].as_str())
                    .unwrap_or("")
                    .to_owned(),
                description: cut(t["description"].as_str().unwrap_or(""), 1000),
                schema: t["inputSchema"].clone(),
                name,
            });
        }
        cursor = r["nextCursor"]
            .as_str()
            .filter(|c| !c.is_empty())
            .map(str::to_owned);
        if cursor.is_none() {
            break;
        }
    }
    Ok(out)
}

/// Call one tool (one short session).
pub async fn call_tool(t: &Transport, tool: &str, args: &Value) -> Result<CallOut, CallErr> {
    if let Transport::App(a) = t {
        return a.call(tool, args).await;
    }
    if let Transport::Clarity(c) = t {
        return c.call(tool, args).await;
    }
    // Set once the call itself is on its way: a failure after that may have done it there.
    let sent = AtomicBool::new(false);
    let r = tokio::time::timeout(CALL_TIMEOUT, async {
        let mut s = Session::open(t).await?;
        let args = if args.is_object() {
            args.clone()
        } else {
            json!({})
        };
        sent.store(true, Ordering::SeqCst);
        let r = s
            .request("tools/call", json!({ "name": tool, "arguments": args }))
            .await;
        if s.refused() {
            sent.store(false, Ordering::SeqCst);
        }
        // Closing never holds up (or loses) the answer.
        tokio::spawn(s.close());
        let r = r?;
        Ok(CallOut {
            text: result_text(&r),
            is_error: r["isError"] == json!(true),
        })
    })
    .await
    .unwrap_or_else(|_| Err("The tool took too long to answer (over a minute).".to_owned()));
    r.map_err(|why| CallErr {
        why,
        unsure: sent.load(Ordering::SeqCst),
    })
}

/// A call's answer as text: its text parts, else its structured answer.
pub fn result_text(r: &Value) -> String {
    let mut parts: Vec<String> = Vec::new();
    for c in r["content"].as_array().into_iter().flatten() {
        match c["type"].as_str() {
            Some("text") => parts.push(c["text"].as_str().unwrap_or("").to_owned()),
            Some("image") => parts.push("[a picture]".into()),
            Some("audio") => parts.push("[a sound clip]".into()),
            Some("resource") => parts.push(
                c["resource"]["text"]
                    .as_str()
                    .or_else(|| c["resource"]["uri"].as_str())
                    .unwrap_or("")
                    .to_owned(),
            ),
            Some("resource_link") => parts.push(c["uri"].as_str().unwrap_or("").to_owned()),
            _ => {}
        }
    }
    let text = parts.join("\n");
    let text = if text.trim().is_empty() && !r["structuredContent"].is_null() {
        r["structuredContent"].to_string()
    } else {
        text
    };
    cut(&text, MAX_TEXT)
}

pub fn cut(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_owned()
    } else {
        s.chars().take(n).collect::<String>() + "…"
    }
}

pub(crate) enum Session {
    Http(Http),
    Stdio(Stdio),
}
impl Session {
    pub(crate) async fn open(t: &Transport) -> Result<Self, String> {
        let mut s = match t {
            Transport::Http { url, headers } => Session::Http(Http::new(url, headers).await?),
            Transport::Stdio { command, args, env } => {
                Session::Stdio(Stdio::start(command, args, env)?)
            }
            Transport::App(_) | Transport::Clarity(_) => {
                return Err("That tool has no server of its own".into());
            }
        };
        let init = json!({
            "protocolVersion": PROTOCOL,
            "capabilities": {},
            "clientInfo": { "name": "gtm-engineers", "version": env!("CARGO_PKG_VERSION") },
        });
        let r = match &mut s {
            Session::Http(h) => h.initialize(init).await?,
            Session::Stdio(x) => x.request("initialize", init).await?,
        };
        if let Session::Http(h) = &mut s {
            h.proto = r["protocolVersion"].as_str().map(str::to_owned);
        }
        s.notify("notifications/initialized").await?;
        Ok(s)
    }
    pub(crate) async fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        match self {
            Session::Http(h) => h.request(method, params).await,
            Session::Stdio(x) => x.request(method, params).await,
        }
    }
    async fn notify(&mut self, method: &str) -> Result<(), String> {
        let m = json!({ "jsonrpc": "2.0", "method": method });
        match self {
            Session::Http(h) => h.notify(&m).await,
            Session::Stdio(x) => x.send(&m).await,
        }
    }
    /// The last request was turned down before it ran (never connected, a 4xx, a bad request).
    fn refused(&self) -> bool {
        match self {
            Session::Http(h) => h.refused,
            Session::Stdio(x) => x.refused,
        }
    }
    pub(crate) async fn close(self) {
        match self {
            Session::Http(h) => h.close().await,
            Session::Stdio(mut x) => {
                let _ = x.child.kill().await;
            }
        }
    }
}

/// JSON-RPC's own refusals: the request never ran (not JSON, not a request, no such method, bad inputs).
fn turned_down(m: &Value) -> bool {
    m["error"]["code"]
        .as_i64()
        .is_some_and(|c| c == -32700 || (-32602..=-32600).contains(&c))
}
/// A JSON-RPC answer: its result, or the server's error in plain words.
fn answer_of(m: &Value) -> Result<Value, String> {
    if let Some(e) = m.get("error").filter(|e| !e.is_null()) {
        let msg = e["message"].as_str().unwrap_or("it refused");
        return Err(format!("The tool said: {}", cut(msg, 200)));
    }
    Ok(m["result"].clone())
}

// ---- remote: streamable HTTP, SSE fallback ---------------------------------------------------------------------------

struct Legacy {
    post: String,
    stream: reqwest::Response,
    buf: String,
}

pub(crate) struct Http {
    client: reqwest::Client,
    url: String,
    headers: reqwest::header::HeaderMap,
    session: Option<String>,
    proto: Option<String>,
    legacy: Option<Legacy>,
    host: String,
    refused: bool,
}

fn status_words(status: u16, host: &str) -> String {
    match status {
        401 | 403 => "The tool said no to the key. Check the key or header.".into(),
        404 => format!(
            "Nothing answers at that address on {host}. Check the URL (it often ends in /mcp)."
        ),
        429 => "The tool is busy (too many requests). Try again in a minute.".into(),
        s if s >= 500 => format!("{host} had a problem ({s}). Try again later."),
        s => format!("{host} answered {s}. Check the address."),
    }
}

/// Pull whole SSE events out of a buffer: (event name, data).
fn take_events(buf: &mut String) -> Vec<(String, String)> {
    let mut out = Vec::new();
    loop {
        let norm = buf.replace("\r\n", "\n");
        if norm.len() != buf.len() {
            *buf = norm;
        }
        let Some(end) = buf.find("\n\n") else { break };
        let block: String = buf.drain(..end + 2).collect();
        let (mut event, mut data) = (String::from("message"), Vec::new());
        for line in block.lines() {
            if let Some(v) = line.strip_prefix("event:") {
                event = v.trim().to_owned();
            } else if let Some(v) = line.strip_prefix("data:") {
                data.push(v.strip_prefix(' ').unwrap_or(v).to_owned());
            }
        }
        if !data.is_empty() {
            out.push((event, data.join("\n")));
        }
    }
    out
}

/// Read the next chunk into a buffer, minding the size limit. None: the stream ended.
async fn more(
    resp: &mut reqwest::Response,
    buf: &mut String,
    read: &mut usize,
) -> Result<Option<()>, String> {
    match resp.chunk().await {
        Ok(Some(b)) => {
            *read += b.len();
            if *read > MAX_BYTES {
                return Err("The tool's answer was too big (over 4 MB).".into());
            }
            buf.push_str(&String::from_utf8_lossy(&b));
            Ok(Some(()))
        }
        Ok(None) => Ok(None),
        Err(_) => Err("The tool stopped answering part way.".into()),
    }
}

/// The message answering `id` from a list or single JSON-RPC body.
fn find_id(v: &Value, id: i64) -> Option<Value> {
    match v {
        Value::Array(a) => a.iter().find(|m| m["id"] == json!(id)).cloned(),
        m if m["id"] == json!(id) => Some(m.clone()),
        _ => None,
    }
}

impl Http {
    async fn new(url: &str, headers: &[(String, String)]) -> Result<Self, String> {
        let u = check_url(url).await?;
        let mut h = reqwest::header::HeaderMap::new();
        for (k, v) in headers {
            let name = reqwest::header::HeaderName::from_bytes(k.trim().as_bytes())
                .map_err(|_| format!("\"{}\" isn't a header name", cut(k, 40)))?;
            let value = reqwest::header::HeaderValue::from_str(v.trim()).map_err(|_| {
                format!(
                    "The value for {} has characters a header can't carry",
                    name.as_str()
                )
            })?;
            h.insert(name, value);
        }
        let client = gtm_providers::http_builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Http {
            client,
            host: u.host_str().unwrap_or("").to_owned(),
            url: u.to_string(),
            headers: h,
            session: None,
            proto: None,
            legacy: None,
            refused: false,
        })
    }

    fn post(&self, to: &str, body: &Value) -> reqwest::RequestBuilder {
        let mut r = self
            .client
            .post(to)
            .headers(self.headers.clone())
            .header("accept", "application/json, text/event-stream")
            .header("content-type", "application/json")
            .body(body.to_string());
        if let Some(s) = &self.session {
            r = r.header("mcp-session-id", s);
        }
        if let Some(p) = &self.proto {
            r = r.header("mcp-protocol-version", p);
        }
        r
    }
    fn unreachable(&self) -> String {
        format!("Couldn't reach {}. Check the address.", self.host)
    }

    async fn initialize(&mut self, params: Value) -> Result<Value, String> {
        let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": "initialize", "params": params });
        let resp = self
            .post(&self.url, &msg)
            .send()
            .await
            .map_err(|_| self.unreachable())?;
        let st = resp.status().as_u16();
        // The older SSE servers don't take a POST at their address: open the event stream instead.
        if matches!(st, 404 | 405)
            || (st == 400 && self.url.trim_end_matches('/').ends_with("/sse"))
        {
            self.open_legacy().await?;
            return self.request("initialize", params).await;
        }
        self.read_answer(resp, id).await
    }

    async fn open_legacy(&mut self) -> Result<(), String> {
        let mut stream = self
            .client
            .get(&self.url)
            .headers(self.headers.clone())
            .header("accept", "text/event-stream")
            .send()
            .await
            .map_err(|_| self.unreachable())?;
        if !stream.status().is_success() {
            return Err(status_words(stream.status().as_u16(), &self.host));
        }
        let mut buf = String::new();
        let mut read = 0;
        loop {
            for (ev, data) in take_events(&mut buf) {
                if ev == "endpoint" {
                    let base = url::Url::parse(&self.url).map_err(|e| e.to_string())?;
                    let post = base
                        .join(data.trim())
                        .map_err(|_| "The tool gave a bad address to write to".to_owned())?;
                    if post.host_str() != base.host_str() {
                        return Err(
                            "The tool asked us to write to another server; not done.".into()
                        );
                    }
                    self.legacy = Some(Legacy {
                        post: post.to_string(),
                        stream,
                        buf,
                    });
                    return Ok(());
                }
            }
            if more(&mut stream, &mut buf, &mut read).await?.is_none() {
                return Err(status_words(404, &self.host));
            }
        }
    }

    async fn read_answer(&mut self, mut resp: reqwest::Response, id: i64) -> Result<Value, String> {
        let st = resp.status().as_u16();
        if !resp.status().is_success() {
            return Err(self.no(st));
        }
        if let Some(s) = resp
            .headers()
            .get("mcp-session-id")
            .and_then(|v| v.to_str().ok())
        {
            self.session = Some(s.to_owned());
        }
        let ctype = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_owned();
        let mut buf = String::new();
        let mut read = 0;
        if ctype.contains("text/event-stream") {
            loop {
                for (_, data) in take_events(&mut buf) {
                    if let Some(m) = serde_json::from_str::<Value>(&data)
                        .ok()
                        .and_then(|v| find_id(&v, id))
                    {
                        self.refused = turned_down(&m);
                        return answer_of(&m);
                    }
                }
                if more(&mut resp, &mut buf, &mut read).await?.is_none() {
                    return Err("The tool closed the answer without replying.".into());
                }
            }
        }
        while more(&mut resp, &mut buf, &mut read).await?.is_some() {}
        let v: Value = serde_json::from_str(&buf)
            .map_err(|_| "The tool's answer wasn't readable.".to_owned())?;
        find_id(&v, id).map_or_else(
            || Err("The tool's answer didn't match the question.".into()),
            |m| {
                self.refused = turned_down(&m);
                answer_of(&m)
            },
        )
    }

    /// Never connected, or answered with a plain no.
    fn lost(&mut self, e: &reqwest::Error) -> String {
        self.refused = e.is_connect();
        self.unreachable()
    }
    fn no(&mut self, status: u16) -> String {
        self.refused = (300..500).contains(&status) && status != 408;
        status_words(status, &self.host)
    }
    async fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.refused = false;
        let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
        let msg = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        if self.legacy.is_some() {
            let to = self
                .legacy
                .as_ref()
                .map(|l| l.post.clone())
                .unwrap_or_default();
            let r = self.post(&to, &msg).send().await;
            let r = r.map_err(|e| self.lost(&e))?;
            if !r.status().is_success() {
                return Err(self.no(r.status().as_u16()));
            }
            let Some(l) = self.legacy.as_mut() else {
                return Err("lost the stream".into());
            };
            let mut read = 0;
            loop {
                for (_, data) in take_events(&mut l.buf) {
                    if let Some(m) = serde_json::from_str::<Value>(&data)
                        .ok()
                        .and_then(|v| find_id(&v, id))
                    {
                        self.refused = turned_down(&m);
                        return answer_of(&m);
                    }
                }
                if more(&mut l.stream, &mut l.buf, &mut read).await?.is_none() {
                    return Err("The tool closed the connection without replying.".into());
                }
            }
        }
        let resp = self.post(&self.url, &msg).send().await;
        let resp = resp.map_err(|e| self.lost(&e))?;
        self.read_answer(resp, id).await
    }

    async fn notify(&mut self, m: &Value) -> Result<(), String> {
        let to = self
            .legacy
            .as_ref()
            .map_or_else(|| self.url.clone(), |l| l.post.clone());
        let r = self
            .post(&to, m)
            .send()
            .await
            .map_err(|_| self.unreachable())?;
        if !r.status().is_success() {
            return Err(status_words(r.status().as_u16(), &self.host));
        }
        Ok(())
    }

    async fn close(self) {
        // Streamable HTTP: end the session (servers that don't keep sessions ignore it).
        if self.legacy.is_none()
            && let Some(s) = &self.session
        {
            let _ = self
                .client
                .delete(&self.url)
                .headers(self.headers.clone())
                .header("mcp-session-id", s)
                .timeout(Duration::from_secs(3))
                .send()
                .await;
        }
    }
}

// ---- local: stdio (Mac app only) -----------------------------------------------------------------------------------

pub(crate) struct Stdio {
    child: tokio::process::Child,
    stdin: tokio::process::ChildStdin,
    out: BufReader<tokio::process::ChildStdout>,
    name: String,
    refused: bool,
}

/// Where to look for a tool's program: an app opened from the Dock doesn't get the shell's PATH, so npx, uvx and the
/// like were never found there.
fn program_path() -> std::ffi::OsString {
    let mut dirs: Vec<std::path::PathBuf> = std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).collect())
        .unwrap_or_default();
    if let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) {
        dirs.extend(
            [".local/bin", ".volta/bin", ".bun/bin", ".npm-global/bin"].map(|d| home.join(d)),
        );
        if let Ok(all) = std::fs::read_dir(home.join(".nvm/versions/node")) {
            dirs.extend(all.flatten().map(|e| e.path().join("bin")));
        }
    }
    dirs.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"].map(Into::into));
    std::env::join_paths(dirs).unwrap_or_else(|_| "/usr/local/bin:/usr/bin:/bin".into())
}

impl Stdio {
    fn start(command: &str, args: &[String], env: &[(String, String)]) -> Result<Self, String> {
        if !stdio_allowed() {
            return Err("A tool that runs on this computer works only in the Mac app.".into());
        }
        let mut c = tokio::process::Command::new(command.trim());
        // Only what a command needs to run, never the server's own settings (database, keys).
        c.env_clear();
        for k in ["PATH", "HOME", "USER", "LANG", "TMPDIR", "SHELL"] {
            if let Ok(v) = std::env::var(k) {
                c.env(k, v);
            }
        }
        c.env("PATH", program_path());
        c.args(args)
            .envs(env.iter().map(|(k, v)| (k.as_str(), v.as_str())))
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .kill_on_drop(true);
        let mut child = c.spawn().map_err(|_| {
            format!(
                "Couldn't start {}. Is it installed on this computer?",
                cut(command.trim(), 60)
            )
        })?;
        let stdin = child.stdin.take().ok_or("Couldn't talk to the tool")?;
        let out = BufReader::new(child.stdout.take().ok_or("Couldn't talk to the tool")?);
        Ok(Stdio {
            child,
            stdin,
            out,
            name: cut(command.trim(), 60),
            refused: false,
        })
    }
    async fn send(&mut self, m: &Value) -> Result<(), String> {
        let mut line = m.to_string();
        line.push('\n');
        self.stdin
            .write_all(line.as_bytes())
            .await
            .map_err(|_| format!("{} stopped.", self.name))?;
        self.stdin
            .flush()
            .await
            .map_err(|_| format!("{} stopped.", self.name))
    }
    async fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        self.refused = false;
        let id = NEXT_ID.fetch_add(1, Ordering::SeqCst);
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
            .await?;
        let mut read = 0;
        loop {
            let mut line = String::new();
            let n = self
                .out
                .read_line(&mut line)
                .await
                .map_err(|_| format!("{} stopped.", self.name))?;
            if n == 0 {
                return Err(format!("{} stopped without answering.", self.name));
            }
            read += n;
            if read > MAX_BYTES {
                return Err("The tool's answer was too big (over 4 MB).".into());
            }
            if let Some(m) = serde_json::from_str::<Value>(line.trim())
                .ok()
                .and_then(|v| find_id(&v, id))
            {
                self.refused = turned_down(&m);
                return answer_of(&m);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_or_change() {
        assert_eq!(classify(&json!({ "readOnlyHint": true })), Kind::Read);
        // No label, or one that doesn't say "only reads": it asks first.
        for a in [
            Value::Null,
            json!({}),
            json!({ "title": "Get campaigns" }),
            json!({ "destructiveHint": false }),
            json!({ "readOnlyHint": "true" }),
            json!({ "readOnlyHint": false }),
            json!({ "destructiveHint": true }),
            json!({ "readOnlyHint": true, "destructiveHint": true }),
        ] {
            assert_eq!(classify(&a), Kind::Change, "{a}");
        }
    }

    #[test]
    fn sse_events() {
        let mut b =
            "event: endpoint\ndata: /messages?s=1\n\ndata: {\"a\":1}\r\n\r\ndata: part".to_owned();
        let ev = take_events(&mut b);
        assert_eq!(
            ev,
            vec![
                ("endpoint".into(), "/messages?s=1".into()),
                ("message".into(), "{\"a\":1}".into())
            ]
        );
        assert_eq!(b, "data: part");
    }

    #[test]
    fn answers_as_text() {
        let r = json!({ "content": [{ "type": "text", "text": "3 campaigns" }, { "type": "image", "data": "x" }] });
        assert_eq!(result_text(&r), "3 campaigns\n[a picture]");
        assert_eq!(
            result_text(&json!({ "content": [], "structuredContent": { "n": 3 } })),
            "{\"n\":3}"
        );
        assert_eq!(cut("abcdef", 3), "abc…");
    }

    #[test]
    fn private_addresses() {
        for ip in [
            "127.0.0.1",
            "10.0.0.2",
            "192.168.1.1",
            "169.254.169.254",
            "::1",
            "fd00::1",
            "100.64.0.1",
        ] {
            assert!(private_ip(ip.parse().expect("ip")), "{ip}");
        }
        assert!(!private_ip("1.1.1.1".parse().expect("ip")));
    }
}
