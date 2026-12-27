//! gtme: GTM Engineers from a terminal (stage 7.1, port of Node `cli/gtme.ts`). Talks to the same remote MCP as Claude
//! Code / Cursor / ChatGPT, so anything those can do, this can do, with the same sign-in rules (read only, or read +
//! make drafts).
//!   gtme login --app https://your-app.example.com [--no-open]   sign in once in the browser; saved on this computer
//!                                                               (or set GTME_APP instead of --app)
//!   gtme whoami | gtme logout
//!   gtme tools                                                   what you can do
//!   gtme run <tool> ['{"json":"args"}'] [--name value ...]       do it (prints JSON)
//!   gtme skills pull                                             every skill into .claude/skills/<name>/SKILL.md
//! A workspace API key in GTME_API_KEY (gtm_…) skips the sign-in, e.g. for scripts. Same credentials file as the
//! Node CLI (`$XDG_CONFIG_HOME/gtme/credentials.json`, else `~/.config/gtme/…`), so existing sign-ins keep working.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn die(m: &str) -> ! {
    eprintln!("gtme: {m}");
    std::process::exit(1);
}
fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_millis() as f64)
}
fn dir() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let home = std::env::var_os("HOME")
                .or_else(|| std::env::var_os("USERPROFILE"))
                .unwrap_or_default();
            PathBuf::from(home).join(".config")
        });
    base.join("gtme")
}
fn file() -> PathBuf {
    dir().join("credentials.json")
}
fn load() -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(file()).ok()?).ok()
}
fn save(s: &Value) {
    let d = dir();
    let _ = std::fs::create_dir_all(&d);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700));
    }
    let text = serde_json::to_string_pretty(s).unwrap_or_default();
    if std::fs::write(file(), text).is_err() {
        die("couldn't save the sign-in");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(file(), std::fs::Permissions::from_mode(0o600));
    }
}
fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}
fn rand_b64(n: usize) -> String {
    let mut b = vec![0u8; n];
    if getrandom::fill(&mut b).is_err() {
        die("no random numbers on this computer");
    }
    B64.encode(b)
}
fn scope_words(scope: &str) -> &'static str {
    if scope.contains("draft") {
        "read + make drafts"
    } else {
        "read only"
    }
}
fn form(pairs: &[(&str, &str)]) -> String {
    let mut f = form_urlencoded::Serializer::new(String::new());
    for (k, v) in pairs {
        f.append_pair(k, v);
    }
    f.finish()
}

fn open_browser(url: &str) {
    let (cmd, args): (&str, Vec<&str>) = if cfg!(target_os = "macos") {
        ("open", vec![url])
    } else if cfg!(windows) {
        ("cmd", vec!["/c", "start", "", url])
    } else {
        ("xdg-open", vec![url])
    };
    let _ = std::process::Command::new(cmd)
        .args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

/// The one-time local address catches the browser's answer (RFC 8252): `(code)` or the error.
async fn wait_for_code(listener: tokio::net::TcpListener, state: String) -> Result<String, String> {
    loop {
        let Ok((mut sock, _)) = listener.accept().await else {
            continue;
        };
        let mut buf = vec![0u8; 8192];
        let n = sock.read(&mut buf).await.unwrap_or(0);
        let head = String::from_utf8_lossy(&buf[..n]).to_string();
        let target = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
        let (path, query) = target.split_once('?').unwrap_or((&target, ""));
        if path != "/callback" {
            let _ = sock
                .write_all(
                    b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
                )
                .await;
            continue;
        }
        let q: Map<String, Value> = form_urlencoded::parse(query.as_bytes())
            .map(|(k, v)| (k.into_owned(), json!(v)))
            .collect();
        let ok = q.get("state").map(s).as_deref() == Some(state.as_str())
            && q.get("code").is_some_and(|c| !s(c).is_empty());
        let body = format!(
            "<p style=\"font:16px system-ui\">{}</p>",
            if ok {
                "Signed in. You can close this tab."
            } else {
                "Sign-in was cancelled."
            }
        );
        let _ = sock
            .write_all(format!("HTTP/1.1 200 OK\r\ncontent-type: text/html\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).as_bytes())
            .await;
        return if ok {
            Ok(q.get("code").map(s).unwrap_or_default())
        } else {
            Err(q
                .get("error")
                .map(s)
                .filter(|e| !e.is_empty())
                .unwrap_or_else(|| "sign-in cancelled".into()))
        };
    }
}

async fn login(http: &reqwest::Client, args: &[String]) {
    let app = flag(args, "app")
        .or_else(|| std::env::var("GTME_APP").ok().filter(|v| !v.is_empty()))
        .unwrap_or_else(|| {
            die("which app? run: gtme login --app https://your-app.example.com (or set GTME_APP)")
        });
    let app = app.trim_end_matches('/').to_owned();
    let verifier = rand_b64(32);
    let challenge = B64.encode(Sha256::digest(verifier.as_bytes()));
    let state = rand_b64(16);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .unwrap_or_else(|_| die("couldn't open a local port"));
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
    let redirect = format!("http://127.0.0.1:{port}/callback");
    let reg = http
        .post(format!("{app}/api/oauth/register"))
        .json(&json!({ "client_name": "gtme CLI", "redirect_uris": [redirect], "token_endpoint_auth_method": "none" }))
        .send()
        .await
        .unwrap_or_else(|e| die(&format!("couldn't reach {app} · {e}")));
    if !reg.status().is_success() {
        die(&format!(
            "couldn't register with {app} ({})",
            reg.status().as_u16()
        ));
    }
    let client_id = s(&reg.json::<Value>().await.unwrap_or_default()["client_id"]);
    let url = format!(
        "{app}/oauth/authorize?{}",
        form(&[
            ("response_type", "code"),
            ("client_id", &client_id),
            ("redirect_uri", &redirect),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
            ("state", &state),
            ("scope", "read draft"),
        ])
    );
    println!("Approve gtme in your browser:\n  {url}");
    if !args.iter().any(|a| a == "--no-open") {
        open_browser(&url);
    }
    let code = match tokio::time::timeout(Duration::from_secs(300), wait_for_code(listener, state))
        .await
    {
        Ok(Ok(c)) => c,
        Ok(Err(e)) => die(&e),
        Err(_) => die("no answer in 5 minutes"),
    };
    let t = http
        .post(format!("{app}/api/oauth/token"))
        .header("content-type", "application/x-www-form-urlencoded")
        .body(form(&[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("code_verifier", &verifier),
            ("client_id", &client_id),
            ("redirect_uri", &redirect),
        ]))
        .send()
        .await
        .unwrap_or_else(|e| die(&format!("couldn't reach {app} · {e}")));
    let ok = t.status().is_success();
    let j: Value = t.json().await.unwrap_or_default();
    if !ok {
        die(j["error_description"].as_str().unwrap_or("sign-in failed"));
    }
    let scope = s(&j["scope"]);
    save(&json!({
        "app": app, "client_id": client_id, "access_token": j["access_token"], "refresh_token": j["refresh_token"],
        "expires_at": now_ms() + j["expires_in"].as_f64().unwrap_or(0.0) * 1000.0, "scope": scope,
    }));
    println!("Signed in to {app} ({}).", scope_words(&scope));
}

/// A usable bearer: GTME_API_KEY, or the saved sign-in (refreshed when it's within a minute of expiring).
async fn bearer(http: &reqwest::Client) -> (String, String) {
    if let Some(key) = std::env::var("GTME_API_KEY").ok().filter(|v| !v.is_empty()) {
        let app = std::env::var("GTME_APP")
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| die("GTME_API_KEY needs GTME_APP, your app's address (e.g. https://your-app.example.com)"));
        return (app.trim_end_matches('/').to_owned(), key);
    }
    let mut saved = load().unwrap_or_else(|| die("not signed in · run: gtme login"));
    let app = s(&saved["app"]);
    if saved["expires_at"].as_f64().unwrap_or(0.0) - now_ms() > 60_000.0 {
        return (app, s(&saved["access_token"]));
    }
    let r = http
        .post(format!("{app}/api/oauth/token"))
        .header("content-type", "application/x-www-form-urlencoded")
        .body(form(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", &s(&saved["refresh_token"])),
            ("client_id", &s(&saved["client_id"])),
        ]))
        .send()
        .await
        .unwrap_or_else(|_| die("your sign-in ended · run: gtme login"));
    if !r.status().is_success() {
        die("your sign-in ended · run: gtme login");
    }
    let j: Value = r.json().await.unwrap_or_default();
    saved["access_token"] = j["access_token"].clone();
    saved["refresh_token"] = j["refresh_token"].clone();
    saved["expires_at"] = json!(now_ms() + j["expires_in"].as_f64().unwrap_or(0.0) * 1000.0);
    saved["scope"] = j["scope"].clone();
    save(&saved);
    (app, s(&j["access_token"]))
}

/// The app's MCP over Streamable HTTP: JSON-RPC posts, answers as JSON or as an event stream, the session id kept.
struct Mcp {
    http: reqwest::Client,
    url: String,
    token: String,
    session: Option<String>,
    next: u64,
}
impl Mcp {
    async fn connect(http: &reqwest::Client) -> Mcp {
        let (app, token) = bearer(http).await;
        let mut m = Mcp {
            http: http.clone(),
            url: format!("{app}/api/mcp"),
            token,
            session: None,
            next: 1,
        };
        if let Err(e) = m
            .request("initialize", json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "gtme", "version": env!("CARGO_PKG_VERSION") } }))
            .await
        {
            die(&format!("couldn't reach {app} · {e}"));
        }
        let _ = m
            .post(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .await;
        m
    }
    async fn post(&mut self, body: &Value) -> Result<Option<Value>, String> {
        let mut req = self
            .http
            .post(&self.url)
            .bearer_auth(&self.token)
            .header("accept", "application/json, text/event-stream")
            .json(body);
        if let Some(sid) = &self.session {
            req = req.header("mcp-session-id", sid);
        }
        let r = req.send().await.map_err(|e| e.to_string())?;
        if let Some(sid) = r
            .headers()
            .get("mcp-session-id")
            .and_then(|v| v.to_str().ok())
        {
            self.session = Some(sid.to_owned());
        }
        let status = r.status();
        let stream = r
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .starts_with("text/event-stream");
        let text = r.text().await.map_err(|e| e.to_string())?;
        if !status.is_success() {
            let j: Value = serde_json::from_str(&text).unwrap_or_default();
            let msg = j["error_description"]
                .as_str()
                .or(j["error"].as_str())
                .or(j["error"]["message"].as_str())
                .unwrap_or("");
            return Err(format!("{} {msg}", status.as_u16()).trim().to_owned());
        }
        if text.trim().is_empty() {
            return Ok(None);
        }
        if stream {
            // The last JSON-RPC answer among the stream's data lines.
            let mut last = None;
            for line in text.lines() {
                if let Some(d) = line.strip_prefix("data:")
                    && let Ok(v) = serde_json::from_str::<Value>(d.trim())
                    && v.get("id").is_some()
                {
                    last = Some(v);
                }
            }
            return Ok(last);
        }
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|e| e.to_string())
    }
    async fn request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next;
        self.next += 1;
        let r = self
            .post(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
            .await?;
        let r = r.ok_or_else(|| "no answer".to_owned())?;
        if let Some(e) = r.get("error") {
            return Err(e["message"].as_str().unwrap_or("error").to_owned());
        }
        Ok(r["result"].clone())
    }
    async fn call(&mut self, name: &str, args: Value) -> (bool, String) {
        match self
            .request("tools/call", json!({ "name": name, "arguments": args }))
            .await
        {
            Ok(r) => {
                let text = r["content"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .map(|x| x["text"].as_str().unwrap_or(""))
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .unwrap_or_default();
                (r["isError"].as_bool().unwrap_or(false), text)
            }
            Err(e) => (true, e),
        }
    }
    async fn close(&mut self) {
        if let Some(sid) = self.session.take() {
            let _ = self
                .http
                .delete(&self.url)
                .bearer_auth(&self.token)
                .header("mcp-session-id", sid)
                .send()
                .await;
        }
    }
}

fn flag(args: &[String], name: &str) -> Option<String> {
    let i = args.iter().position(|a| a == &format!("--{name}"))?;
    args.get(i + 1).cloned()
}

/// Tool arguments from a JSON object and/or --name value pairs (numbers and true/false parsed), as Node's `args`.
fn tool_args(rest: &[String]) -> Value {
    let mut out = Map::new();
    let mut i = 0;
    while i < rest.len() {
        let a = &rest[i];
        if a.starts_with('{') {
            match serde_json::from_str::<Value>(a) {
                Ok(Value::Object(o)) => out.extend(o),
                _ => die("that JSON didn't parse"),
            }
        } else if let Some(k) = a.strip_prefix("--") {
            i += 1;
            let v = rest.get(i).cloned().unwrap_or_default();
            let num = {
                let t = v.strip_prefix('-').unwrap_or(&v);
                let (int, frac) = t.split_once('.').unwrap_or((t, "x"));
                !int.is_empty()
                    && int.bytes().all(|b| b.is_ascii_digit())
                    && (frac == "x"
                        || (!frac.is_empty() && frac.bytes().all(|b| b.is_ascii_digit())))
            };
            let val = if num {
                v.parse::<f64>()
                    .map(|n| {
                        if n.fract() == 0.0 && n.abs() < 9e15 {
                            json!(n as i64)
                        } else {
                            json!(n)
                        }
                    })
                    .unwrap_or(json!(v))
            } else if v == "true" {
                json!(true)
            } else if v == "false" {
                json!(false)
            } else {
                json!(v)
            };
            out.insert(k.to_owned(), val);
        }
        i += 1;
    }
    Value::Object(out)
}

const HELP: &str = "gtme: GTM Engineers from your terminal\n  gtme login [--app URL]   sign in once\n  gtme tools               what you can do\n  gtme run <tool> [json] [--name value ...]\n  gtme skills pull          your skills into .claude/skills\n  gtme whoami | gtme logout";

#[tokio::main]
async fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let (cmd, rest) = argv
        .split_first()
        .map_or(("", &[][..]), |(c, r)| (c.as_str(), r));
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(300))
        .build()
        .unwrap_or_default();
    match cmd {
        "login" => login(&http, rest).await,
        "logout" => {
            let _ = std::fs::remove_file(file());
            println!(
                "Signed out on this computer. Remove the app in Settings → Your AI to end it everywhere."
            );
        }
        "whoami" => {
            if std::env::var("GTME_API_KEY").is_ok_and(|v| !v.is_empty()) {
                println!("Using GTME_API_KEY");
            } else if let Some(sv) = load() {
                println!("{} · {}", s(&sv["app"]), scope_words(&s(&sv["scope"])));
            } else {
                println!("Not signed in · run: gtme login");
            }
        }
        "tools" => {
            let mut c = Mcp::connect(&http).await;
            let r = c
                .request("tools/list", json!({}))
                .await
                .unwrap_or_else(|e| die(&e));
            for t in r["tools"].as_array().into_iter().flatten() {
                let d: String = s(&t["description"])
                    .split('\n')
                    .next()
                    .unwrap_or("")
                    .chars()
                    .take(100)
                    .collect();
                println!("{:<22} {d}", s(&t["name"]));
            }
            c.close().await;
        }
        "run" => {
            let name = rest
                .first()
                .cloned()
                .unwrap_or_else(|| die("which tool? see: gtme tools"));
            let a = tool_args(&rest[1..]);
            let mut c = Mcp::connect(&http).await;
            let (err, text) = c.call(&name, a).await;
            c.close().await;
            if err {
                eprintln!("{text}");
                std::process::exit(1);
            }
            println!("{text}");
        }
        "skills" if rest.first().map(String::as_str) == Some("pull") => {
            // Every skill (ours and the team's) into .claude/skills/<name>/SKILL.md here, so Claude Code finds them.
            let mut c = Mcp::connect(&http).await;
            let (err, text) = c.call("skills_list", json!({})).await;
            if err {
                die(&text);
            }
            let all: Vec<Value> = serde_json::from_str(&text).unwrap_or_default();
            let cwd = std::env::current_dir().unwrap_or_default();
            for sk in &all {
                let slug = s(&sk["slug"]);
                if slug.is_empty() || slug.contains(['/', '\\']) || slug.starts_with('.') {
                    continue;
                }
                let (err, one) = c.call("skill_get", json!({ "slug": slug })).await;
                if err {
                    die(&one);
                }
                let md = s(&serde_json::from_str::<Value>(&one).unwrap_or_default()["markdown"]);
                let d = cwd.join(".claude").join("skills").join(&slug);
                if std::fs::create_dir_all(&d).is_err()
                    || std::fs::write(d.join("SKILL.md"), md).is_err()
                {
                    die("couldn't write the skills here");
                }
            }
            c.close().await;
            let team = all.iter().filter(|x| x["from"] == "team").count();
            println!(
                "{} skills in .claude/skills ({team} from your team)",
                all.len()
            );
        }
        _ => println!("{HELP}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn args_like_node() {
        let a: Vec<String> = [
            "{\"a\":1}",
            "--n",
            "5",
            "--f",
            "1.5",
            "--neg",
            "-2",
            "--t",
            "true",
            "--s",
            "hi",
            "--v",
            "1e3",
        ]
        .iter()
        .map(|x| x.to_string())
        .collect();
        assert_eq!(
            tool_args(&a),
            json!({ "a": 1, "n": 5, "f": 1.5, "neg": -2, "t": true, "s": "hi", "v": "1e3" })
        );
    }
    #[test]
    fn pkce_challenge_is_s256_base64url() {
        // RFC 7636 appendix B (the same value as Node crypto base64url).
        let v = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            B64.encode(Sha256::digest(v.as_bytes())),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }
}
