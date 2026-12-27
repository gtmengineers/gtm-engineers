//! Stateful HTTP contract replay. Recordings are never modified.
use crate::Result;
use base64::{Engine, engine::general_purpose::STANDARD};
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::Read;
use std::sync::LazyLock;
use std::{
    collections::BTreeMap,
    env, fs,
    net::TcpListener,
    os::unix::process::CommandExt,
    path::Path,
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
static ID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}|[a-z]{1,6}_[A-Za-z0-9_-]{6,}|[A-Za-z0-9_-]{16,}|[a-fA-F0-9]{20,})$").expect("id regex")
});
static KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(id|key|token|slug|ref|current|uid)$|(_id|Id|_key|_token|_slug)$")
        .expect("key regex")
});
static TIME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\d{4}-\d\d-\d\d(?:T\d\d:\d\d:\d\d(?:\.\d+)?(?:Z|[+-]\d\d:\d\d))?$")
        .expect("time regex")
});
static EMBED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[A-Za-z0-9_-]+").expect("token regex"));
static ISO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?(?:Z|[+-]\d\d:\d\d)").expect("iso regex")
});
type Headers = BTreeMap<String, String>;
#[derive(Deserialize)]
struct Request {
    method: String,
    path: String,
    #[serde(default)]
    headers: Headers,
    #[serde(default)]
    body: String,
    #[serde(default)]
    body_base64: Option<String>,
}
#[derive(Deserialize)]
struct Response {
    status: u16,
    #[serde(default)]
    headers: Headers,
}
#[derive(Deserialize)]
struct Case {
    request: Request,
    response: Response,
}
#[derive(Deserialize, Default)]
struct Rules {
    #[serde(default)]
    rules: Vec<Rule>,
}
#[derive(Deserialize)]
struct Rule {
    route: String,
    path: String,
    rule: String,
}
#[derive(Deserialize, Default)]
struct KnownDiffs {
    #[serde(default)]
    differences: Vec<KnownDiff>,
}
#[derive(Deserialize)]
struct KnownDiff {
    route: String,
    method: String,
    /// A JSON path, or for headers the header name; ending in `*` covers everything that starts with it.
    path: String,
    /// body (default), status or header.
    #[serde(default = "body_kind")]
    kind: String,
    /// Only these recorded cases (empty: every case of the route). Timing differences are scoped this way.
    #[serde(default)]
    cases: Vec<u64>,
    reason: String,
    approved_by: String,
    approved_on: String,
}
fn body_kind() -> String {
    "body".into()
}
impl KnownDiff {
    fn covers(&self, route: &str, method: &str, case: u64, d: &Difference) -> bool {
        let path = match self.path.strip_suffix('*') {
            Some(start) => d.path.starts_with(start),
            None => self.path == d.path,
        };
        self.route == route
            && self.method == method
            && self.kind == d.kind
            && path
            && (self.cases.is_empty() || self.cases.contains(&case))
    }
}
impl KnownDiffs {
    fn apply(
        &self,
        route: &str,
        method: &str,
        case: u64,
        differences: &mut Vec<Difference>,
        counts: &mut [usize],
    ) {
        differences.retain(|d| {
            let matched = self
                .differences
                .iter()
                .position(|k| k.covers(route, method, case, d));
            if let Some(i) = matched {
                counts[i] += 1;
                self.differences[i].approved_by.trim().is_empty()
            } else {
                true
            }
        });
    }
    fn report(&self, counts: &[usize]) -> String {
        let mut out = String::new();
        for (heading, approved) in [
            ("Known differences waiting for approval", false),
            ("Approved known differences", true),
        ] {
            out.push_str(&format!("\n## {heading}\n\n"));
            for (k, count) in self
                .differences
                .iter()
                .zip(counts)
                .filter(|(k, _)| !k.approved_by.trim().is_empty() == approved)
            {
                out.push_str(&format!(
                    "- {} {} `{}`: {count} cases. {}",
                    k.method, k.route, k.path, k.reason
                ));
                if approved {
                    out.push_str(&format!(
                        " Approved by {} on {}.",
                        k.approved_by, k.approved_on
                    ));
                }
                out.push('\n');
            }
        }
        out
    }
}
fn generated_id(s: &str) -> bool {
    ID.is_match(s)
        || ((8..=14).contains(&s.len())
            && s.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            && s.bytes().filter(u8::is_ascii_digit).count() >= 2)
}
/// Object keys made up per run (landing-page parts are keyed like `smxsfjrnqh`). Looser than `generated_id`
/// because it is only used when the two sides' keys differ and everything else about the object matches.
fn generated_key(s: &str) -> bool {
    generated_id(s)
        || ((8..=14).contains(&s.len())
            && s.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
}
/// Short random ids as values (11-character video/asset ids like `7vy84WvF0ik`): mixed case and a digit,
/// so ordinary words never match. Only used when both sides differ and both have this shape.
fn short_random(s: &str) -> bool {
    (10..=15).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
        && s.bytes().any(|c| c.is_ascii_uppercase())
        && s.bytes().any(|c| c.is_ascii_lowercase())
        && s.bytes().any(|c| c.is_ascii_digit())
}
#[derive(Serialize, Clone, Debug)]
struct Difference {
    kind: String,
    path: String,
    recorded: String,
    live: String,
}
#[derive(Serialize)]
struct Failure {
    case: u64,
    route: String,
    method: String,
    differences: Vec<Difference>,
}
fn diff(kind: &str, path: &str, a: impl ToString, b: impl ToString) -> Difference {
    Difference {
        kind: kind.into(),
        path: path.into(),
        recorded: a.to_string(),
        live: b.to_string(),
    }
}
#[derive(Default, Clone)]
struct Ids(BTreeMap<String, String>);
impl Ids {
    fn replace(&self, s: &str) -> String {
        let mut entries: Vec<_> = self.0.iter().filter(|(a, _)| a.len() >= 6).collect();
        entries.sort_by_key(|(a, _)| std::cmp::Reverse(a.len()));
        let mut out = String::new();
        let mut i = 0;
        while i < s.len() {
            if let Some((a, b)) = entries.iter().find(|(a, _)| s[i..].starts_with(a.as_str())) {
                out.push_str(b);
                i += a.len();
            } else {
                let c = s[i..].chars().next().expect("character boundary");
                out.push(c);
                i += c.len_utf8();
            }
        }
        out
    }
    fn learn(&mut self, a: &str, b: &str, key: &str, force: bool) -> bool {
        if a == b || self.replace(a) == b {
            return true;
        }
        if force || KEY.is_match(key) || generated_id(a) {
            self.0.insert(a.into(), b.into());
            return true;
        }
        let aa: Vec<_> = EMBED.find_iter(a).collect();
        let bb: Vec<_> = EMBED.find_iter(b).collect();
        if aa.len() == bb.len() {
            let mut trial = self.clone();
            let mut changed = false;
            for (x, y) in aa.iter().zip(&bb) {
                if x.as_str() != y.as_str()
                    && ((generated_id(x.as_str()) && generated_id(y.as_str()))
                        || (short_random(x.as_str()) && short_random(y.as_str())))
                {
                    trial.0.insert(x.as_str().into(), y.as_str().into());
                    changed = true;
                }
            }
            if changed && trial.replace(a) == b {
                *self = trial;
                return true;
            }
        }
        false
    }
}
fn time_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::String(a), Value::String(b)) => {
            TIME.is_match(a) && TIME.is_match(b) && a.contains('T') == b.contains('T')
        }
        (Value::Number(a), Value::Number(b)) => {
            let a = a.as_f64().unwrap_or(0.);
            let b = b.as_f64().unwrap_or(0.);
            [(1577836800., 2082758400.), (1577836800000., 2082758400000.)]
                .iter()
                .any(|(lo, hi)| (*lo..*hi).contains(&a) && (*lo..*hi).contains(&b))
        }
        _ => false,
    }
}
fn rule_at<'a>(rules: &'a Rules, route: &str, path: &str) -> Option<&'a str> {
    rules
        .rules
        .iter()
        .find(|r| {
            let route_ok = r.route == route
                || globset::Glob::new(&r.route).is_ok_and(|g| g.compile_matcher().is_match(route));
            let pattern = regex::escape(&r.path).replace(r"\[\*\]", r"\[\d+\]");
            route_ok && Regex::new(&format!("^{pattern}$")).is_ok_and(|re| re.is_match(path))
        })
        .map(|r| r.rule.as_str())
}
// The explicit comparison context keeps recursive paths and mapping mutations together.
#[allow(clippy::too_many_arguments)]
fn walk(
    a: &Value,
    b: &Value,
    key: &str,
    path: &str,
    route: &str,
    rules: &Rules,
    ids: &mut Ids,
    out: &mut Vec<Difference>,
) {
    let rule = rule_at(rules, route, path);
    if rule == Some("ignore") || a == b || time_equal(a, b) {
        return;
    }
    // JSON has one number type: 1 and 1.0 are the same value (JavaScript writes the first, serde the second).
    if let (Value::Number(x), Value::Number(y)) = (a, b)
        && x.as_f64() == y.as_f64()
    {
        return;
    }
    match (a, b) {
        (Value::String(a), Value::String(b)) if ids.learn(a, b, key, rule == Some("id")) => (),
        (Value::Object(a), Value::Object(b)) => {
            let missing: Vec<_> = a.keys().filter(|k| !b.contains_key(*k)).collect();
            let added: Vec<_> = b.keys().filter(|k| !a.contains_key(*k)).collect();
            // Loose keys (no digits needed) must also share a 4-character prefix: these ids start with a
            // time stamp (`smxsfjrnqh` / `smxsg3gx9h`), ordinary words don't.
            let pair_keys = a.len() == b.len()
                && missing.len() == added.len()
                && missing.iter().zip(&added).all(|(x, y)| {
                    (generated_id(x) && generated_id(y))
                        || (generated_key(x) && generated_key(y) && x.get(..4) == y.get(..4))
                });
            let paired: BTreeMap<_, _> = if pair_keys {
                missing.into_iter().zip(added).collect()
            } else {
                BTreeMap::new()
            };
            for (old, new) in &paired {
                ids.0.insert((*old).clone(), (*new).clone());
            }
            for (k, v) in a {
                if let Some(w) = b
                    .get(k)
                    .or_else(|| paired.get(k).and_then(|new| b.get(*new)))
                {
                    walk(v, w, k, &format!("{path}.{k}"), route, rules, ids, out)
                } else {
                    out.push(diff("body", &format!("{path}.{k}"), v, "<missing>"));
                }
            }
            for (k, v) in b {
                if !a.contains_key(k) && !paired.values().any(|new| *new == k) {
                    out.push(diff("body", &format!("{path}.{k}"), "<missing>", v));
                }
            }
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                out.push(diff("body", &format!("{path}.length"), a.len(), b.len()));
            }
            if rule == Some("unordered") {
                // Match complete values, retaining duplicates and trying mappings transactionally.
                let mut available: Vec<_> = b.iter().collect();
                for (i, v) in a.iter().enumerate() {
                    let item_path = format!("{path}[{i}]");
                    let matched = available.iter().enumerate().find_map(|(j, w)| {
                        let mut trial = ids.clone();
                        let mut differences = Vec::new();
                        walk(
                            v,
                            w,
                            key,
                            &item_path,
                            route,
                            rules,
                            &mut trial,
                            &mut differences,
                        );
                        differences.clear();
                        walk(
                            v,
                            w,
                            key,
                            &item_path,
                            route,
                            rules,
                            &mut trial,
                            &mut differences,
                        );
                        differences.is_empty().then_some((j, trial))
                    });
                    if let Some((j, trial)) = matched {
                        *ids = trial;
                        available.remove(j);
                    } else {
                        out.push(diff("body", &item_path, v, "<no matching unordered item>"));
                    }
                }
            } else {
                for (i, (v, w)) in a.iter().zip(b).enumerate() {
                    walk(v, w, key, &format!("{path}[{i}]"), route, rules, ids, out);
                }
            }
        }
        _ => out.push(diff("body", path, a, b)),
    }
}
fn location(s: &str) -> String {
    let parsed = url::Url::parse(s).or_else(|_| url::Url::parse("http://replay.invalid/")?.join(s));
    if let Ok(url) = parsed {
        format!(
            "{}{}{}",
            url.path(),
            url.query().map(|q| format!("?{q}")).unwrap_or_default(),
            url.fragment().map(|f| format!("#{f}")).unwrap_or_default()
        )
    } else {
        s.into()
    }
}
fn headers(a: &Headers, b: &Headers, ids: &mut Ids) -> Vec<Difference> {
    let mut out = vec![];
    for key in ["content-type", "location", "cache-control", "set-cookie"] {
        let norm = |h: &Headers| {
            h.get(key).map(|s| match key {
                "content-type" => s.chars().filter(|c| !c.is_whitespace()).collect(),
                "location" => location(s),
                "set-cookie" => "present".into(),
                _ => s.clone(),
            })
        };
        // A session cookie each side set: the recorded value stands for the live one in later requests.
        if key == "set-cookie"
            && let (Some(x), Some(y)) = (a.get(key), b.get(key))
            && let (Some((nx, vx)), Some((ny, vy))) = (cookie_pair(x), cookie_pair(y))
            && nx == ny
            && !vx.is_empty()
            && !vy.is_empty()
        {
            ids.learn(vx, vy, "", true);
        }
        let x = norm(a);
        let y = norm(b);
        if key == "location"
            && let (Some(x), Some(y)) = (&x, &y)
        {
            ids.learn(x, y, "", false);
        }
        if x.as_ref().map(|s| ids.replace(s)) != y {
            out.push(diff("header", key, format!("{x:?}"), format!("{y:?}")));
        }
    }
    out
}
/// `name=value` of a Set-Cookie header.
fn cookie_pair(h: &str) -> Option<(&str, &str)> {
    h.split(';').next()?.trim().split_once('=')
}
struct Build(Child);
impl Drop for Build {
    fn drop(&mut self) {
        let _ = crate::signal(self.0.id(), true, "-TERM");
        thread::sleep(Duration::from_secs(10));
        let _ = crate::signal(self.0.id(), true, "-KILL");
        let _ = self.0.wait();
    }
}
fn send(
    agent: &ureq::Agent,
    base: &str,
    req: &Request,
    ids: &Ids,
) -> Result<(u16, Headers, Vec<u8>)> {
    let mut r = agent.request(
        &req.method,
        &format!("{}{}", base.trim_end_matches('/'), ids.replace(&req.path)),
    );
    for (k, v) in &req.headers {
        if ![
            "host",
            "content-length",
            "accept-encoding",
            "connection",
            "transfer-encoding",
            "te",
            "trailer",
            "upgrade",
            "keep-alive",
            "proxy-connection",
        ]
        .contains(&k.to_lowercase().as_str())
        {
            r = r.set(k, &ids.replace(v));
        }
    }
    let body = match &req.body_base64 {
        Some(encoded) => STANDARD.decode(encoded)?,
        None => ids.replace(&req.body).into_bytes(),
    };
    let response = match r.set("accept-encoding", "identity").send_bytes(&body) {
        Ok(r) => r,
        Err(ureq::Error::Status(_, r)) => r,
        Err(e) => return Err(e.into()),
    };
    let h = response
        .headers_names()
        .into_iter()
        .filter_map(|k| response.header(&k).map(|v| (k, v.into())))
        .collect();
    let status = response.status();
    let mut body = vec![];
    response.into_reader().read_to_end(&mut body)?;
    Ok((status, h, body))
}
fn route_regex(pattern: &str) -> Result<Regex> {
    let mut out = String::from("^");
    for segment in pattern.split('/').skip(1) {
        if segment.starts_with("[[...") {
            out.push_str("(?:/.*)?");
        } else if segment.starts_with("[...") {
            out.push_str("/.+");
        } else if segment.starts_with('[') {
            out.push_str("/[^/]+");
        } else {
            out.push('/');
            out.push_str(&regex::escape(segment));
        }
    }
    out.push('$');
    Ok(Regex::new(&out)?)
}

pub fn run(root: &Path) -> Result<()> {
    let args: Vec<_> = env::args().skip(2).collect();
    let mut opts = BTreeMap::new();
    for pair in args.chunks(2) {
        if pair.len() != 2
            || ![
                "--cases",
                "--base",
                "--build",
                "--label",
                "--from",
                "--to",
                "--settle-ms",
            ]
            .contains(&pair[0].as_str())
        {
            return Err("usage: replay --cases DIR (--base URL | --build COMMAND) [--label NAME] [--from N] [--to N] [--settle-ms N]".into());
        }
        opts.insert(pair[0].as_str(), pair[1].as_str());
    }
    let cases = opts.get("--cases").ok_or("--cases required")?;
    if opts.contains_key("--base") == opts.contains_key("--build") {
        return Err("exactly one of --base or --build required".into());
    }
    let label = opts.get("--label").copied().unwrap_or("replay");
    if label.is_empty()
        || !label
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("invalid label".into());
    }
    let number = |k: &str, default: u64| -> Result<u64> {
        Ok(opts
            .get(k)
            .map(|s| s.parse())
            .transpose()?
            .unwrap_or(default))
    };
    let from = number("--from", 0)?;
    let to = number("--to", u64::MAX)?;
    let settle = number("--settle-ms", 0)?;
    let rules: Rules = toml::from_str(&fs::read_to_string(
        root.join("contracts/replay-rules.toml"),
    )?)?;
    for r in &rules.rules {
        if !["ignore", "time", "id", "unordered"].contains(&r.rule.as_str()) {
            return Err(format!("unknown rule {}", r.rule).into());
        }
    }
    let known: KnownDiffs = toml::from_str(&fs::read_to_string(
        root.join("contracts/known-diffs.toml"),
    )?)?;
    let mut known_counts = vec![0; known.differences.len()];
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(Duration::from_secs(60))
        .build();
    let mut owned = None;
    let base = if let Some(cmd) = opts.get("--build") {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let port = listener.local_addr()?.port();
        drop(listener);
        fs::create_dir_all(root.join("contracts/replay").join(label))?;
        let log = fs::File::create(root.join("contracts/replay").join(label).join("build.log"))?;
        owned = Some(Build(
            Command::new("sh")
                .args(["-c", cmd])
                .env("PORT", port.to_string())
                .process_group(0)
                .stdout(Stdio::from(log.try_clone()?))
                .stderr(Stdio::from(log))
                .spawn()?,
        ));
        let base = format!("http://127.0.0.1:{port}");
        let deadline = Instant::now() + Duration::from_secs(180);
        loop {
            if agent
                .get(&format!("{base}/api/health"))
                .timeout(Duration::from_secs(1))
                .call()
                .is_ok_and(|r| r.status() == 200)
            {
                break;
            }
            if owned.as_mut().expect("build").0.try_wait()?.is_some() {
                fs::write(
                    root.join("contracts/replay").join(label).join("report.md"),
                    format!(
                        "# Replay {label}\n\nNot run: build exited before GET /api/health returned 200. No cases were replayed; no pass rate or failure groups are available. See build.log.\n"
                    ),
                )?;
                return Err("build exited before health check; see build.log".into());
            }
            if Instant::now() > deadline {
                return Err("health check timed out".into());
            }
            thread::sleep(Duration::from_millis(200));
        }
        base
    } else {
        opts["--base"].into()
    };
    let dir = root.join(cases);
    let dir = if dir.join("rust/app-cases/http").is_dir() {
        dir.join("rust/app-cases/http")
    } else {
        dir
    };
    let mut files = vec![];
    for e in fs::read_dir(dir)? {
        let p = e?.path();
        if p.extension().and_then(|s| s.to_str()) == Some("toml")
            && let Some(n) = p
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| s.strip_prefix("capture-"))
                .and_then(|s| s.parse::<u64>().ok())
            && n >= from
            && n <= to
        {
            files.push((n, p));
        }
    }
    files.sort_by_key(|(n, _)| *n);
    if files.is_empty() {
        return Err("no cases selected".into());
    }
    let mut routes = vec![];
    let title = Regex::new(r"(?is)<title[^>]*>(.*?)</title>")?;
    for row in csv::Reader::from_path(root.join("contracts/routes.csv"))?.records() {
        let row = row?;
        let pattern = row[0].to_string();
        let re = route_regex(&pattern)?;
        routes.push((pattern, row[4].to_string(), re));
    }
    routes.sort_by_key(|(p, _, _)| {
        (
            p.contains("..."),
            p.matches('[').count(),
            std::cmp::Reverse(p.len()),
        )
    });
    let mut ids = Ids::default();
    let mut failures = vec![];
    // Every recorded→live pair taken as an id, with the case that taught it (a wrong pair hides a real difference).
    let mut learned: Vec<String> = vec![];
    let mut areas: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let total = files.len();
    for (index, (n, p)) in files.into_iter().enumerate() {
        let known_before = ids.0.clone();
        let c: Case = toml::from_str(&fs::read_to_string(&p)?)?;
        let path = c.request.path.split('?').next().unwrap_or("");
        let route = routes.iter().find(|(_, _, re)| re.is_match(path));
        let pattern = route.map(|r| r.0.as_str()).unwrap_or(path);
        let area = route.map(|r| r.1.as_str()).unwrap_or("pages");
        let mut differences = vec![];
        // Links an app builds from the request's address name the recorder's host: they stand for this server's.
        if let (Some(h), Some(live)) = (
            c.request.headers.get("host"),
            base.split("://").nth(1).map(|x| x.trim_end_matches('/')),
        ) && h != live
        {
            ids.0
                .insert(format!("http://{h}"), format!("http://{live}"));
        }
        match send(&agent, &base, &c.request, &ids) {
            Ok((status, h, body)) => {
                if status != c.response.status {
                    differences.push(diff("status", "$", c.response.status, status));
                }
                differences.extend(headers(&c.response.headers, &h, &mut ids));
                let recorded = fs::read(p.with_extension("body"))?;
                let text = std::str::from_utf8(&recorded)
                    .ok()
                    .zip(std::str::from_utf8(&body).ok());
                if let Some((recorded, body)) = text {
                    if c.response
                        .headers
                        .get("content-type")
                        // Pages and React page payloads: checked by screenshots in stage 6, not byte for byte
                        // (they carry build file names).
                        .is_some_and(|s| {
                            s.starts_with("text/html") || s.starts_with("text/x-component")
                        })
                    {
                        let get = |s: &str| title.captures(s).map(|c| c[1].to_string());
                        if get(recorded) != get(body) {
                            differences.push(diff(
                                "body",
                                "title",
                                format!("{:?}", get(recorded)),
                                format!("{:?}", get(body)),
                            ));
                        }
                    } else if let (Ok(a), Ok(b)) = (
                        serde_json::from_str::<Value>(recorded),
                        serde_json::from_str::<Value>(body),
                    ) {
                        // Learn first, then compare: references can precede their defining ID.
                        walk(&a, &b, "", "$", pattern, &rules, &mut ids, &mut Vec::new());
                        walk(&a, &b, "", "$", pattern, &rules, &mut ids, &mut differences);
                    } else {
                        let a = ISO
                            .replace_all(&ids.replace(recorded), "<time>")
                            .into_owned();
                        let b = ISO.replace_all(body, "<time>").into_owned();
                        if a != b {
                            differences.push(diff("body", "$", a, b));
                        }
                    }
                } else if recorded != body {
                    differences.push(diff(
                        "body",
                        "$",
                        STANDARD.encode(&recorded),
                        STANDARD.encode(&body),
                    ));
                }
            }
            Err(e) => differences.push(diff("status", "$", c.response.status, e)),
        }
        known.apply(
            pattern,
            &c.request.method,
            n,
            &mut differences,
            &mut known_counts,
        );
        for (k, v) in &ids.0 {
            if known_before.get(k) != Some(v) {
                learned.push(
                    serde_json::json!({ "case": n, "route": pattern, "recorded": k, "live": v })
                        .to_string(),
                );
            }
        }
        let counts = areas.entry(area.into()).or_default();
        counts.1 += 1;
        if differences.is_empty() {
            counts.0 += 1;
        } else {
            failures.push(Failure {
                case: n,
                route: pattern.into(),
                method: c.request.method,
                differences,
            });
        }
        if settle > 0 {
            thread::sleep(Duration::from_millis(settle));
        }
        if index % 500 == 0 {
            println!(
                "replayed {}/{total}, {} failures, {} ids",
                index + 1,
                failures.len(),
                ids.0.len()
            );
        }
    }
    let passed = total - failures.len();
    let summary = format!(
        "{passed}/{total} passed ({:.2}%)",
        passed as f64 * 100. / total as f64
    );
    let mut report =
        format!("# Replay {label}\n\n{summary}\n\n| Area | Passed | Total |\n|---|---:|---:|\n");
    for (area, (pass, total)) in areas {
        report.push_str(&format!("| {area} | {pass} | {total} |\n"));
    }
    report.push_str(&known.report(&known_counts));
    type GroupKey = (String, String, String, String);
    type GroupExample = (usize, u64, String, String);
    let mut groups: BTreeMap<GroupKey, GroupExample> = BTreeMap::new();
    for f in &failures {
        for d in &f.differences {
            let entry = groups
                .entry((
                    f.route.clone(),
                    f.method.clone(),
                    d.kind.clone(),
                    d.path.clone(),
                ))
                .or_insert((0, f.case, d.recorded.clone(), d.live.clone()));
            entry.0 += 1;
        }
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    groups.sort_by_key(|(_, v)| std::cmp::Reverse(v.0));
    for ((route, method, kind, path), (count, n, a, b)) in groups {
        let snippet = |s: String| s.chars().take(600).collect::<String>().replace('`', "'");
        report.push_str(&format!("\n## {count}: {method} {route} — {kind} {path}\n\nCase {n}\n\nRecorded: `{}`\n\nLive: `{}`\n",snippet(a),snippet(b)));
    }
    let out = root.join("contracts/replay").join(label);
    fs::create_dir_all(&out)?;
    fs::write(out.join("report.md"), report)?;
    fs::write(out.join("learned-ids.jsonl"), learned.join("\n"))?;
    fs::write(
        out.join("failures.jsonl"),
        failures
            .iter()
            .map(serde_json::to_string)
            .collect::<std::result::Result<Vec<_>, _>>()?
            .join("\n"),
    )?;
    println!("{summary}; report: {}", out.display());
    drop(owned);
    if failures.is_empty() {
        Ok(())
    } else {
        Err(summary.into())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn generated_object_keys_preserve_original_order_and_values() {
        let a: Value = serde_json::from_str(r#"{"page":{"parts":{"zz12aaaaaa":{"headline":"First"},"fixed":true,"aa34bbbbbb":{"headline":"Second"}}}}"#).expect("json");
        let b: Value = serde_json::from_str(r#"{"page":{"parts":{"bb56cccccc":{"headline":"First"},"fixed":true,"yy78dddddd":{"headline":"Second"}}}}"#).expect("json");
        let mut ids = Ids::default();
        let mut out = vec![];
        walk(&a, &b, "", "$", "/x", &Rules::default(), &mut ids, &mut out);
        assert!(out.is_empty());
        assert_eq!(ids.replace("/parts/zz12aaaaaa"), "/parts/bb56cccccc");
        assert_eq!(
            ids.replace(r#"{"part":"aa34bbbbbb"}"#),
            r#"{"part":"yy78dddddd"}"#
        );
        let mut changed = b.clone();
        changed["page"]["parts"]["yy78dddddd"]["headline"] = json!("Changed");
        walk(
            &a,
            &changed,
            "",
            "$",
            "/x",
            &Rules::default(),
            &mut ids,
            &mut out,
        );
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].path, "$.page.parts.aa34bbbbbb.headline");
    }
    #[test]
    fn object_key_pairing_requires_equal_size_and_all_generated_keys() {
        for (a, b) in [
            (json!({"aa12bbbb":1}), json!({"cc34dddd":1,"extra":2})),
            (
                json!({"aa12bbbb":1,"business":2}),
                json!({"cc34dddd":1,"renamed":2}),
            ),
            (json!({"abcdefgh":1}), json!({"ijklmnop":1})),
        ] {
            let mut ids = Ids::default();
            let mut out = vec![];
            walk(&a, &b, "", "$", "/x", &Rules::default(), &mut ids, &mut out);
            assert!(!out.is_empty());
            assert!(ids.0.is_empty());
        }
        assert!(generated_key("smxsfjrnqh"));
        let (mut ids, mut out) = (Ids::default(), vec![]);
        let (x, y) = (json!({"smxsfjrnqh":{"h":1}}), json!({"smxsg3gx9h":{"h":1}}));
        walk(&x, &y, "", "$", "/x", &Rules::default(), &mut ids, &mut out);
        assert!(out.is_empty(), "{out:?}");
        assert!(!generated_key("headline-x"));
        assert!(short_random("7vy84WvF0ik"));
        assert!(!short_random("Headline"));
        assert!(!short_random("helloworld1"));
        assert!(generated_id("ab12cdef"));
        assert!(generated_id("abcdef12345678"));
        for key in ["abcdefg1", "ABC12345", "ab12cde", "abcdef123456789"] {
            assert!(!generated_id(key));
        }
    }
    #[test]
    fn known_differences_require_owner_and_match_exact_scope() {
        let mut known: KnownDiffs = toml::from_str(
            r#"[[differences]]
route = "/api/outbound/summary"
method = "GET"
path = "$.connections.instantly"
reason = "test"
approved_by = ""
approved_on = ""
"#,
        )
        .expect("known differences");
        let mut counts = vec![0; known.differences.len()];
        let original = vec![diff("body", "$.connections.instantly", true, false)];
        let mut differences = original.clone();
        known.apply(
            "/api/outbound/summary",
            "GET",
            1,
            &mut differences,
            &mut counts,
        );
        assert_eq!(differences.len(), 1);
        assert_eq!(counts[0], 1);
        assert!(
            known
                .report(&counts)
                .contains("Known differences waiting for approval")
        );
        known.differences[0].approved_by = "Owner".into();
        known.differences[0].approved_on = "2026-12-18".into();
        for (route, method, kind, path) in [
            ("/other", "GET", "body", "$.connections.instantly"),
            (
                "/api/outbound/summary",
                "POST",
                "body",
                "$.connections.instantly",
            ),
            (
                "/api/outbound/summary",
                "GET",
                "header",
                "$.connections.instantly",
            ),
            (
                "/api/outbound/summary",
                "GET",
                "body",
                "$.connections.other",
            ),
        ] {
            let mut differences = vec![diff(kind, path, true, false)];
            known.apply(route, method, 1, &mut differences, &mut counts);
            assert_eq!(differences.len(), 1);
        }
        known.apply(
            "/api/outbound/summary",
            "GET",
            1,
            &mut differences,
            &mut counts,
        );
        assert!(differences.is_empty());
        let report = known.report(&counts);
        assert!(report.contains("2 cases."));
        assert!(report.contains("Approved by Owner on 2026-12-18"));
        let mut mixed = vec![original[0].clone(), diff("body", "$.other", 1, 2)];
        known.apply("/api/outbound/summary", "GET", 1, &mut mixed, &mut counts);
        assert_eq!(mixed.len(), 1);
        assert_eq!(mixed[0].path, "$.other");
    }
    #[test]
    fn known_differences_scoped_to_cases_kinds_and_path_starts() {
        let known: KnownDiffs = toml::from_str(
            r#"[[differences]]
route = "/t"
method = "GET"
path = "$*"
cases = [418]
reason = "timing"
approved_by = "Owner"
approved_on = "2026-12-19"

[[differences]]
route = "/p"
method = "GET"
kind = "status"
path = "$"
reason = "node 503"
approved_by = "Owner"
approved_on = "2026-12-19"
"#,
        )
        .expect("known differences");
        let mut counts = vec![0; 2];
        let mut d = vec![diff("body", "$.rows[0].x", 1, 2), diff("status", "$", 1, 2)];
        known.apply("/t", "GET", 418, &mut d, &mut counts);
        assert_eq!(
            d.len(),
            1,
            "body under $ covered for case 418, status is not"
        );
        let mut d = vec![diff("body", "$.rows[0].x", 1, 2)];
        known.apply("/t", "GET", 500, &mut d, &mut counts);
        assert_eq!(d.len(), 1, "another case of the route is still checked");
        let mut d = vec![diff("status", "$", 503, 200), diff("body", "$", 1, 2)];
        known.apply("/p", "GET", 7, &mut d, &mut counts);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].kind, "body");
    }
    #[test]
    fn unordered_preserves_values_and_duplicates() {
        let rules: Rules =
            toml::from_str("[[rules]]\nroute='/x'\npath='$.items'\nrule='unordered'")
                .expect("rules");
        let mut out = vec![];
        let mut ids = Ids::default();
        walk(
            &json!({"items":[{"id":"ac_abc123","score":1},{"id":"ac_def456","score":2}]}),
            &json!({"items":[{"id":"ac_live22","score":2},{"id":"ac_live11","score":1}]}),
            "",
            "$",
            "/x",
            &rules,
            &mut ids,
            &mut out,
        );
        assert!(out.is_empty());
        assert_eq!(ids.replace("ac_abc123"), "ac_live11");
        walk(
            &json!({"items":[1,1]}),
            &json!({"items":[1,2]}),
            "",
            "$",
            "/x",
            &rules,
            &mut ids,
            &mut out,
        );
        assert!(!out.is_empty());
    }
    #[test]
    fn substitution_is_longest_first_and_not_cascading() {
        let ids = Ids(BTreeMap::from([
            ("abcdef".into(), "ghijkl".into()),
            ("abcdefghi".into(), "longest".into()),
            ("ghijkl".into(), "mnopqr".into()),
        ]));
        assert_eq!(ids.replace("/abcdefghi?q=abcdef"), "/longest?q=ghijkl");
        assert_eq!(
            location("//example.com:123/path?q=1#part"),
            "/path?q=1#part"
        );
    }
    #[test]
    fn route_patterns() {
        for (pattern, path) in [
            ("/api/abm/accounts/[id]", "/api/abm/accounts/ac_abc123"),
            ("/lp-host/[[...path]]", "/lp-host"),
            ("/lp-host/[[...path]]", "/lp-host/a/b"),
            ("/lp-site/[host]/[[...path]]", "/lp-site/example.com/a/b"),
        ] {
            assert!(route_regex(pattern).expect("route").is_match(path));
        }
        assert!(
            !route_regex("/api/abm/accounts/[id]")
                .expect("route")
                .is_match("/api/abm/accounts/a/b")
        );
    }
    #[test]
    fn preserves_business_differences() {
        let mut out = vec![];
        walk(
            &json!({"score":42,"name":"Hello","items":[1]}),
            &json!({"score":43,"name":"World","items":[]}),
            "",
            "$",
            "/x",
            &Rules::default(),
            &mut Ids::default(),
            &mut out,
        );
        assert_eq!(out.len(), 3);
    }
    #[test]
    fn header_ids_and_cookie_presence() {
        let a = Headers::from([
            ("location".into(), "http://old:123/lp/lp_abc123".into()),
            ("set-cookie".into(), "secret-a".into()),
        ]);
        let b = Headers::from([
            ("location".into(), "http://new:456/lp/lp_def456".into()),
            ("set-cookie".into(), "secret-b".into()),
        ]);
        let mut ids = Ids::default();
        assert!(headers(&a, &b, &mut ids).is_empty());
        assert_eq!(ids.replace("/lp/lp_abc123"), "/lp/lp_def456");
    }
    #[test]
    fn id_shapes() {
        for s in [
            "ac_abc123",
            "0123456789abcdef01234567",
            "123e4567-e89b-12d3-a456-426614174000",
        ] {
            assert!(ID.is_match(s));
        }
        assert!(!ID.is_match("hello"));
    }
    #[test]
    fn mapping_walk() {
        let mut ids = Ids::default();
        let mut out = vec![];
        walk(
            &json!({"id":"ac_abc123","url":"/lp/lp_abc123"}),
            &json!({"id":"ac_def456","url":"/lp/lp_def456"}),
            "",
            "$",
            "/x",
            &Rules::default(),
            &mut ids,
            &mut out,
        );
        assert!(out.is_empty());
        assert_eq!(
            ids.replace("/ac_abc123?q=ac_abc123"),
            "/ac_def456?q=ac_def456"
        );
        assert_eq!(
            ids.replace(r#"{"id":"ac_abc123"}"#),
            r#"{"id":"ac_def456"}"#
        );
    }
    #[test]
    fn timestamps() {
        assert!(time_equal(&json!("2026-12-18"), &json!("2026-12-19")));
        assert!(time_equal(&json!(1800000000), &json!(1800000010)));
        assert!(!time_equal(&json!(1800000000), &json!(1800000000000u64)));
    }
    #[test]
    fn header_comparison() {
        let a = Headers::from([(
            "content-type".into(),
            "application/json; charset=utf-8".into(),
        )]);
        let b = Headers::from([(
            "content-type".into(),
            "application/json;charset=utf-8".into(),
        )]);
        assert!(headers(&a, &b, &mut Ids::default()).is_empty());
        assert!(!headers(&a, &Headers::new(), &mut Ids::default()).is_empty());
    }
    #[test]
    fn parsing_rules() {
        let r: Rules =
            toml::from_str("[[rules]]\nroute='/api/*'\npath='$.items[*].score'\nrule='ignore'")
                .expect("rules");
        assert_eq!(rule_at(&r, "/api/foo", "$.items[2].score"), Some("ignore"));
    }
}
