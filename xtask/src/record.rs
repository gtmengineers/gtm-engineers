//! Plaintext synthetic HTTP recorder. Never use with real credentials.
use crate::Result;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    env, fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
type Headers = BTreeMap<String, String>;
#[derive(Serialize)]
struct Request {
    method: String,
    path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    body: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    body_base64: Option<String>,
    headers: Headers,
}
#[derive(Serialize)]
struct Response {
    status: u16,
    optional_headers: Vec<String>,
    headers: Headers,
}
#[derive(Serialize)]
struct Case {
    request: Request,
    response: Response,
}
struct Store {
    dir: PathBuf,
    next: u64,
    recorded: BTreeMap<u64, String>,
}
impl Store {
    fn new(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir)?;
        if fs::read_dir(dir)?.next().is_some() {
            return Err("recording output must be empty (refusing to overwrite traffic)".into());
        }
        fs::create_dir_all(dir.join("rust/app-cases/http"))?;
        fs::write(dir.join(".gitignore"), "*\n")?;
        fs::write(
            dir.join("README.md"),
            "This folder holds plaintext synthetic traffic and must not be shared.\nStop with SIGTERM or Ctrl-C; completed cases are saved before answering. --requests N drains N requests and exits.\n",
        )?;
        let store = Self {
            dir: dir.into(),
            next: 1,
            recorded: BTreeMap::new(),
        };
        store.manifest()?;
        Ok(store)
    }
    fn number(&mut self) -> u64 {
        let n = self.next;
        self.next += 1;
        n
    }
    fn manifest(&self) -> Result<()> {
        let path = self.dir.join("rust/app-cases/rust-anything.json");
        let data = serde_json::json!({"schema":"rust-anything/app-cases@1", "name":"capture", "run":[], "timeout_secs":120, "http":{}, "recorded": self.recorded.values().collect::<Vec<_>>()});
        fs::write(path.with_extension("json.tmp"), serde_json::to_vec(&data)?)?;
        fs::rename(path.with_extension("json.tmp"), path)?;
        Ok(())
    }
    fn save(&mut self, n: u64, case: &Case, body: &[u8], ms: u128) -> Result<()> {
        let name = format!("capture-{n:010}");
        let path = self.dir.join("rust/app-cases/http").join(&name);
        fs::write(path.with_extension("body"), body)?;
        fs::write(path.with_extension("toml"), toml::to_string(case)?)?;
        self.recorded.insert(n, name);
        self.manifest()?;
        let mut trace = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join("trace.jsonl"))?;
        writeln!(
            trace,
            "{}",
            serde_json::json!({"index":n,"method":case.request.method,"path":case.request.path,"status":case.response.status,"bytes":body.len(),"ms":ms})
        )?;
        Ok(())
    }
}
fn request(method: String, path: String, headers: Headers, body: Vec<u8>) -> Request {
    let (body, body_base64) = match String::from_utf8(body) {
        Ok(s) => (Some(s), None),
        Err(e) => (None, Some(STANDARD.encode(e.as_bytes()))),
    };
    Request {
        method,
        path,
        headers,
        body,
        body_base64,
    }
}
fn hop(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "connection"
            | "keep-alive"
            | "proxy-connection"
            | "transfer-encoding"
            | "te"
            | "trailer"
            | "upgrade"
            | "content-length"
    )
}
fn handle(
    mut incoming: tiny_http::Request,
    n: u64,
    upstream: &str,
    store: &Mutex<Store>,
) -> Result<()> {
    let start = Instant::now();
    let mut body = Vec::new();
    incoming.as_reader().read_to_end(&mut body)?;
    let headers: Headers = incoming
        .headers()
        .iter()
        .map(|h| {
            (
                h.field.to_string().to_ascii_lowercase(),
                h.value.to_string(),
            )
        })
        .collect();
    let recorded = request(
        incoming.method().to_string(),
        incoming.url().into(),
        headers,
        body.clone(),
    );
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(Duration::from_secs(120))
        .build();
    let mut outgoing = agent.request(
        &recorded.method,
        &format!("http://{upstream}{}", recorded.path),
    );
    for h in incoming.headers() {
        let k = h.field.to_string();
        if !hop(&k) && !k.eq_ignore_ascii_case("accept-encoding") {
            outgoing = outgoing.set(&k, h.value.as_str());
        }
    }
    outgoing = outgoing.set("accept-encoding", "identity");
    let response = match outgoing.send_bytes(&body) {
        Ok(r) | Err(ureq::Error::Status(_, r)) => r,
        Err(e) => {
            // Persist transport failures too, rather than silently dropping an arrival.
            let message = e.to_string().into_bytes();
            let case = Case {
                request: recorded,
                response: Response {
                    status: 502,
                    optional_headers: vec![],
                    headers: Headers::new(),
                },
            };
            store.lock().map_err(|_| "store poisoned")?.save(
                n,
                &case,
                &message,
                start.elapsed().as_millis(),
            )?;
            incoming.respond(tiny_http::Response::from_data(message).with_status_code(502))?;
            return Ok(());
        }
    };
    let status = response.status();
    let mut headers = Headers::new();
    let mut wire_headers = vec![];
    for name in response.headers_names() {
        for value in response.all(&name) {
            headers
                .entry(name.clone())
                .and_modify(|v: &mut String| {
                    v.push_str(", ");
                    v.push_str(value);
                })
                .or_insert_with(|| value.into());
            if !hop(&name) {
                wire_headers.push(
                    tiny_http::Header::from_bytes(name.as_bytes(), value.as_bytes())
                        .map_err(|_| "invalid upstream header")?,
                );
            }
        }
    }
    let mut bytes = vec![];
    response.into_reader().read_to_end(&mut bytes)?;
    let case = Case {
        request: recorded,
        response: Response {
            status,
            optional_headers: vec![],
            headers,
        },
    };
    store.lock().map_err(|_| "store poisoned")?.save(
        n,
        &case,
        &bytes,
        start.elapsed().as_millis(),
    )?;
    let length = bytes.len();
    incoming.respond(
        tiny_http::Response::new(
            tiny_http::StatusCode(status),
            wire_headers,
            std::io::Cursor::new(bytes),
            Some(length),
            None,
        )
        .with_chunked_threshold(usize::MAX),
    )?;
    Ok(())
}
fn serve(
    server: tiny_http::Server,
    upstream: String,
    store: Arc<Mutex<Store>>,
    stop: Arc<AtomicBool>,
    limit: u64,
) -> Result<()> {
    let mut workers = vec![];
    let mut count = 0;
    while !stop.load(Ordering::Relaxed) && count < limit {
        if let Some(incoming) = server.recv_timeout(Duration::from_millis(100))? {
            let n = store.lock().map_err(|_| "store poisoned")?.number();
            count += 1;
            let store = Arc::clone(&store);
            let upstream = upstream.clone();
            workers.push(thread::spawn(move || {
                handle(incoming, n, &upstream, &store).map_err(|e| e.to_string())
            }));
        }
        // Reap completed workers during long captures.
        let mut i = 0;
        while i < workers.len() {
            if workers[i].is_finished() {
                workers
                    .swap_remove(i)
                    .join()
                    .map_err(|_| "recorder worker panicked")?
                    .map_err(|e| format!("recording failed: {e}"))?;
            } else {
                i += 1;
            }
        }
    }
    for worker in workers {
        worker
            .join()
            .map_err(|_| "recorder worker panicked")?
            .map_err(|e| format!("recording failed: {e}"))?;
    }
    Ok(())
}
pub fn run() -> Result<()> {
    let args: Vec<_> = env::args().skip(2).collect();
    let mut opts = BTreeMap::new();
    for pair in args.chunks(2) {
        if pair.len() != 2
            || !["--upstream", "--listen", "--out", "--requests"].contains(&pair[0].as_str())
        {
            return Err(
                "usage: record --upstream HOST:PORT --listen PORT --out DIR [--requests N]".into(),
            );
        }
        opts.insert(pair[0].as_str(), pair[1].as_str());
    }
    let upstream = opts
        .get("--upstream")
        .ok_or("--upstream required")?
        .to_string();
    let listen = crate::port(opts.get("--listen").copied(), 3601)?;
    let limit = opts
        .get("--requests")
        .map(|n| n.parse::<u64>())
        .transpose()?
        .unwrap_or(u64::MAX);
    let server = tiny_http::Server::http(("127.0.0.1", listen)).map_err(|e| e.to_string())?;
    let store = Arc::new(Mutex::new(Store::new(Path::new(
        opts.get("--out").ok_or("--out required")?,
    ))?));
    let stop = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&stop);
    ctrlc::set_handler(move || flag.store(true, Ordering::Relaxed))?;
    println!("Recording http://127.0.0.1:{listen} -> {upstream}; plaintext synthetic traffic only");
    serve(server, upstream, store, stop, limit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader},
        net::{TcpListener, TcpStream},
    };
    fn temp() -> PathBuf {
        let p = env::temp_dir().join(format!(
            "xtask-record-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        fs::create_dir(&p).expect("temp");
        p
    }
    #[test]
    fn case_format_and_numbering() {
        let dir = temp();
        let mut store = Store::new(&dir).expect("store");
        assert_eq!(store.number(), 1);
        assert_eq!(store.number(), 2);
        for (n, bytes) in [(2, vec![0, 255]), (1, b"{\"token\":\"secret\"}".to_vec())] {
            let case = Case {
                request: request(
                    "POST".into(),
                    "/test?q=1".into(),
                    BTreeMap::from([("authorization".into(), "Bearer synthetic".into())]),
                    bytes.clone(),
                ),
                response: Response {
                    status: 201,
                    headers: BTreeMap::from([("set-cookie".into(), "session=synthetic".into())]),
                    optional_headers: vec![],
                },
            };
            store.save(n, &case, &bytes, 3).expect("save");
            let path = dir.join(format!("rust/app-cases/http/capture-{n:010}.toml"));
            let value: toml::Value =
                toml::from_str(&fs::read_to_string(path).expect("case")).expect("toml");
            assert_eq!(
                value["request"]["headers"]["authorization"].as_str(),
                Some("Bearer synthetic")
            );
            assert_eq!(
                value["response"]["headers"]["set-cookie"].as_str(),
                Some("session=synthetic")
            );
            if n == 2 {
                assert_eq!(value["request"]["body_base64"].as_str(), Some("AP8="));
            } else {
                assert_eq!(
                    value["request"]["body"].as_str(),
                    Some("{\"token\":\"secret\"}")
                );
            }
        }
        let manifest: serde_json::Value = serde_json::from_slice(
            &fs::read(dir.join("rust/app-cases/rust-anything.json")).expect("manifest"),
        )
        .expect("json");
        assert_eq!(
            manifest["recorded"],
            serde_json::json!(["capture-0000000001", "capture-0000000002"])
        );
        fs::remove_dir_all(dir).expect("cleanup");
    }
    #[test]
    fn proxy_chunked_keepalive_redirect_and_large_binary() {
        let origin = TcpListener::bind("127.0.0.1:0").expect("origin");
        let upstream = origin.local_addr().expect("address").to_string();
        let data = vec![255; 1024 * 1024];
        let expected = data.clone();
        let origin_worker = thread::spawn(move || {
            for i in 0..2 {
                let (mut stream, _) = origin.accept().expect("accept");
                let mut reader = BufReader::new(stream.try_clone().expect("clone"));
                let mut lines = String::new();
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).expect("header");
                    if line == "\r\n" {
                        break;
                    }
                    lines.push_str(&line);
                }
                assert!(
                    lines
                        .to_ascii_lowercase()
                        .contains("accept-encoding: identity")
                );
                assert!(lines.contains("X-Test: synthetic") || lines.contains("x-test: synthetic"));
                if i == 0 {
                    let mut body = [0; 2];
                    reader.read_exact(&mut body).expect("body");
                    assert_eq!(body, [0, 255]);
                    write!(stream, "HTTP/1.1 307 Temporary Redirect\r\nLocation: /elsewhere\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", data.len()).expect("headers");
                    stream.write_all(&data).expect("data");
                } else {
                    stream
                        .write_all(
                            b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                        )
                        .expect("response");
                }
            }
        });
        let server = tiny_http::Server::http("127.0.0.1:0").expect("proxy");
        let addr = server.server_addr().to_ip().expect("ip");
        let dir = temp();
        let store = Arc::new(Mutex::new(Store::new(&dir).expect("store")));
        let worker = thread::spawn(move || {
            serve(server, upstream, store, Arc::new(AtomicBool::new(false)), 2)
                .map_err(|e| e.to_string())
        });
        let mut client = TcpStream::connect(addr).expect("connect");
        client
            .set_read_timeout(Some(Duration::from_secs(10)))
            .expect("timeout");
        client.write_all(b"POST /upload HTTP/1.1\r\nHost: localhost\r\nX-Test: synthetic\r\nAccept-Encoding: gzip\r\nTransfer-Encoding: chunked\r\n\r\n2\r\n\x00\xff\r\n0\r\n\r\n").expect("request");
        let mut reader = BufReader::new(client.try_clone().expect("clone"));
        let mut status = String::new();
        reader.read_line(&mut status).expect("status");
        assert!(status.contains("307"));
        let mut length = 0;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line).expect("header");
            if line == "\r\n" {
                break;
            }
            if let Some(n) = line.to_lowercase().strip_prefix("content-length:") {
                length = n.trim().parse().expect("length");
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).expect("response body");
        assert_eq!(body, expected);
        client.write_all(b"GET /second HTTP/1.1\r\nHost: localhost\r\nX-Test: synthetic\r\nConnection: close\r\n\r\n").expect("second");
        let mut response = String::new();
        reader.read_to_string(&mut response).expect("response");
        assert!(response.ends_with("ok"));
        worker.join().expect("worker").expect("serve");
        origin_worker.join().expect("origin");
        assert_eq!(
            fs::read(dir.join("rust/app-cases/http/capture-0000000001.body")).expect("body"),
            expected
        );
        let case = fs::read_to_string(dir.join("rust/app-cases/http/capture-0000000001.toml"))
            .expect("case");
        assert!(case.contains("body_base64 = \"AP8=\""));
        fs::remove_dir_all(dir).expect("cleanup");
    }
}
