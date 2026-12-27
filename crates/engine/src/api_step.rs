//! API steps use injected responses in mock mode and never open a socket.
use crate::{Result, RowValues, template, text};
use serde_json::{Value, json};
pub fn call_api(cfg: &Value, values: &RowValues, response: Option<&Value>) -> Result<Value> {
    let url = text(&template::render(&cfg["url"], values));
    let Some(rest) = url.strip_prefix("https://") else {
        return Ok(json!({"error":"The URL must be a valid https:// address"}));
    };
    let host = rest
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("");
    if host.is_empty() || host.chars().any(char::is_whitespace) {
        return Ok(json!({"error":"The URL must be a valid https:// address"}));
    }
    let private=regex::Regex::new(r"(?i)^(localhost|127\.|10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.|169\.254\.|0\.|\[?::1\]?|metadata\.google)").expect("constant regex");
    if private.is_match(host) {
        return Ok(json!({"error":"Private and local addresses aren't allowed"}));
    }
    let Some(body) = response else {
        return Ok(json!({"error":format!("Couldn't reach {host}"),"retry":true}));
    };
    let data = pick(body, &cfg["pick"]);
    let first = if cfg["pick"].is_object() {
        data.as_object()
            .and_then(|o| o.values().find(|v| !v.is_null()))
            .unwrap_or(&Value::Null)
    } else {
        &data
    };
    let display = if first.is_object() || first.is_array() {
        first.to_string().chars().take(200).collect()
    } else {
        text(first)
    };
    Ok(json!({"data":data,"display":display}))
}
pub(crate) fn pick(body: &Value, pick: &Value) -> Value {
    pick.as_object().map_or_else(
        || body.clone(),
        |o| {
            Value::Object(
                o.iter()
                    .map(|(k, p)| {
                        (
                            k.clone(),
                            template::lookup(body, p.as_str().unwrap_or(""))
                                .cloned()
                                .unwrap_or(Value::Null),
                        )
                    })
                    .collect(),
            )
        },
    )
}

/// The HTTP method a step uses: its own, else POST when it has a body.
pub(crate) fn method_of(cfg: &Value) -> String {
    cfg["method"]
        .as_str()
        .unwrap_or(if template::is_truthy(&cfg["body"]) {
            "POST"
        } else {
            "GET"
        })
        .to_uppercase()
}
/// Can this step change something in the tool it calls? Anything but a GET or HEAD can: it needs a yes,
/// goes once per row and run, and a lost answer is never tried again on its own.
pub fn changes(cfg: &Value) -> bool {
    !matches!(method_of(cfg).as_str(), "GET" | "HEAD" | "OPTIONS")
}
/// The same request with an `Idempotency-Key`, for tools that take one (the step's own header wins).
pub(crate) fn with_idem(cfg: &Value, idem: &str) -> Value {
    let mut cfg = cfg.clone();
    let has = cfg["headers"]
        .as_object()
        .is_some_and(|o| o.keys().any(|k| k.eq_ignore_ascii_case("idempotency-key")));
    if !has {
        if !cfg["headers"].is_object() {
            cfg["headers"] = json!({});
        }
        cfg["headers"]["Idempotency-Key"] = json!(idem);
    }
    cfg
}

/// Read secrets only for the live request; never include them in diagnostics.
pub async fn call_live(
    db: &mut sqlx::PgConnection,
    workspace_id: uuid::Uuid,
    cfg: &Value,
    values: &RowValues,
) -> Result<Value> {
    let secrets: Vec<(String, String)> =
        sqlx::query_as("select name,value from client_secrets where workspace_id=$1")
            .bind(workspace_id)
            .fetch_all(db)
            .await?;
    let mut values = values.clone();
    values.insert(
        "secret".into(),
        Value::Object(
            secrets
                .into_iter()
                .map(|(k, v)| {
                    // UPPER_CASE names are the ones a step may use (`{{secret.NAME}}`): sealed now (v2), opened here
                    // for this request only. Other names pass as stored, as before.
                    let upper = k
                        .bytes()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_');
                    let v = if upper {
                        gtm_connections::keys::secrets::read(&workspace_id.to_string(), &k, &v)
                            .unwrap_or(v)
                    } else {
                        v
                    };
                    (k, Value::String(v))
                })
                .collect(),
        ),
    );
    // Unit tests may call their own fake on 127.0.0.1; a real build never does.
    let mut result = request(cfg, &values, cfg!(test)).await?;
    let secrets = values["secret"]
        .as_object()
        .into_iter()
        .flat_map(|o| o.values())
        .filter_map(Value::as_str)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>();
    redact(&mut result, &secrets);
    Ok(result)
}
fn redact(value: &mut Value, secrets: &[&str]) {
    match value {
        Value::String(s) => {
            for secret in secrets {
                *s = s.replace(secret, "[redacted]");
            }
        }
        Value::Array(a) => {
            for v in a {
                redact(v, secrets);
            }
        }
        Value::Object(o) => {
            for v in o.values_mut() {
                redact(v, secrets);
            }
        }
        _ => (),
    }
}

const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
fn blocked(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v) => {
            v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_unspecified()
                || v.is_broadcast()
                || v.is_multicast()
                || v.octets()[0] == 0
                || v.octets()[0] >= 240
                || (v.octets()[0] == 100 && (64..=127).contains(&v.octets()[1]))
        }
        std::net::IpAddr::V6(v) => {
            v.to_ipv4_mapped().is_some_and(|v| blocked(v.into()))
                || v.is_loopback()
                || v.is_unspecified()
                || v.is_unique_local()
                || v.is_unicast_link_local()
                || v.is_multicast()
        }
    }
}
async fn request(cfg: &Value, values: &RowValues, allow_test_loopback: bool) -> Result<Value> {
    let raw = text(&template::render(&cfg["url"], values));
    let Ok(url) = reqwest::Url::parse(&raw) else {
        return Ok(json!({"error":"The URL must be a valid https:// address"}));
    };
    let test_loopback = cfg!(test) && allow_test_loopback && url.host_str() == Some("127.0.0.1");
    if url.scheme() != "https" && !(test_loopback && url.scheme() == "http")
        || url.host_str().is_none()
    {
        return Ok(json!({"error":"The URL must be a valid https:// address"}));
    }
    let host = url.host_str().unwrap_or_default().to_owned();
    let private=regex::Regex::new(r"(?i)^(localhost|127\.|10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.|169\.254\.|0\.|\[?::1\]?|metadata\.google)").expect("constant regex");
    let denied = || json!({"error":"Private and local addresses aren't allowed"});
    if private.is_match(&host) && !test_loopback {
        return Ok(denied());
    }
    // Nothing was sent; `lost` is a request that left and whose answer never came (it may have gone through).
    let reach = || json!({"error":format!("Couldn't reach {host}"),"retry":true});
    let lost = || json!({"error":format!("No answer from {host}"),"retry":true,"unsure":true});
    let deadline = std::time::Duration::from_secs(20);
    let result = tokio::time::timeout(deadline, async {
        let addresses = match tokio::net::lookup_host((
            host.trim_matches(['[', ']']),
            url.port_or_known_default().unwrap_or(443),
        ))
        .await
        {
            Ok(a) => a.collect::<Vec<_>>(),
            Err(_) => return reach(),
        };
        if addresses.is_empty() {
            return reach();
        }
        if addresses
            .iter()
            .any(|a| blocked(a.ip()) && !(test_loopback && a.ip() == std::net::Ipv4Addr::LOCALHOST))
        {
            return denied();
        }
        // Pin validated DNS answers to prevent a second lookup from rebinding the hostname.
        let client = match gtm_providers::http_builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(deadline)
            .resolve_to_addrs(&host, &addresses)
            .build()
        {
            Ok(c) => c,
            Err(_) => return reach(),
        };
        let method = method_of(cfg);
        let Ok(method) = reqwest::Method::from_bytes(method.as_bytes()) else {
            return json!({"error":"Invalid HTTP method"});
        };
        let mut req = client
            .request(method.clone(), url)
            .header("content-type", "application/json");
        if let Some(headers) = template::render(&cfg["headers"], values).as_object() {
            for (k, v) in headers {
                req = req.header(k, text(v));
            }
        }
        if method != reqwest::Method::GET && crate::template::is_truthy(&cfg["body"]) {
            req = req.json(&template::render(&cfg["body"], values));
        }
        let mut response = match req.send().await {
            Ok(r) => r,
            Err(e) if e.is_connect() => return reach(),
            Err(_) => return lost(),
        };
        let status = response.status().as_u16();
        if (300..400).contains(&status) {
            return reach();
        }
        if status == 429 || status >= 500 {
            return json!({"error":format!("{host} answered {status}"),"retry":true,"unsure":status != 429});
        }
        if response
            .content_length()
            .is_some_and(|n| n > MAX_RESPONSE_BYTES as u64)
        {
            return json!({"error":"Response exceeds the size limit","went":status < 300});
        }
        let mut bytes = Vec::new();
        loop {
            match response.chunk().await {
                Ok(Some(chunk)) => {
                    if chunk.len() > MAX_RESPONSE_BYTES - bytes.len() {
                        return json!({"error":"Response exceeds the size limit","went":status < 300});
                    }
                    bytes.extend_from_slice(&chunk)
                }
                Ok(None) => break,
                Err(_) => return lost(),
            }
        }
        let content = String::from_utf8_lossy(&bytes);
        if status >= 400 {
            let mut content = Value::String(content.into_owned());
            let secrets = values.get("secret").and_then(Value::as_object).into_iter().flat_map(|o| o.values()).filter_map(Value::as_str).filter(|s| !s.is_empty()).collect::<Vec<_>>();
            redact(&mut content, &secrets);
            return json!({"error":format!("{host} answered {status}: {}", text(&content).chars().take(120).collect::<String>())});
        }
        let body = serde_json::from_str(&content).unwrap_or_else(|_| json!(content));
        // Reuse the mock formatter after transport validation with a safe placeholder URL.
        let mut formatter = cfg.clone();
        formatter["url"] = json!("https://example.com");
        call_api(&formatter, values, Some(&body)).unwrap_or_else(|_| reach())
    })
    .await;
    Ok(result.unwrap_or_else(|_| lost()))
}

#[cfg(test)]
mod live_tests {
    use super::*;
    use std::io::{Read, Write};
    #[tokio::test]
    async fn local_http_pick_and_guards() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("address").port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut buf = [0; 4096];
            let n = stream.read(&mut buf).expect("read");
            let req = String::from_utf8_lossy(&buf[..n]);
            assert!(req.starts_with("POST /test"));
            assert!(req.contains("x-test: value"));
            let body = r#"{"answer":{"count":7}}"#;
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .expect("write");
        });
        let cfg = json!({"url":format!("http://127.0.0.1:{port}/test"),"headers":{"x-test":"{{name}}"},"body":{"name":"{{name}}"},"pick":{"count":"answer.count"}});
        let values = serde_json::from_value(json!({"name":"value"})).expect("values");
        assert!(request(&cfg, &values, false).await.expect("guard")["error"].is_string());
        let r = request(&cfg, &values, true).await.expect("request");
        assert_eq!(r, json!({"data":{"count":7},"display":"7"}));
        server.join().expect("server");
        for url in [
            "https://127.0.0.1/",
            "https://10.1.2.3/",
            "https://[::1]/",
            "https://[::ffff:127.0.0.1]/",
        ] {
            assert!(
                request(&json!({"url":url}), &RowValues::new(), false)
                    .await
                    .expect("guard")["error"]
                    .is_string()
            );
        }
    }
}

#[cfg(test)]
mod guard_tests {
    use super::*;
    #[tokio::test]
    async fn private_literals_are_rejected_without_sockets() {
        for url in [
            "https://127.0.0.1/",
            "https://10.0.0.1/",
            "https://192.168.1.1/",
            "https://[::1]/",
            "https://[::ffff:127.0.0.1]/",
            "https://[fc00::1]/",
            "https://169.254.169.254/",
            "https://100.100.100.100/",
        ] {
            assert_eq!(
                request(&json!({"url":url}), &RowValues::new(), false)
                    .await
                    .expect("guard")["error"],
                "Private and local addresses aren't allowed"
            );
        }
        assert_eq!(
            request(
                &json!({"url":"http://example.com/"}),
                &RowValues::new(),
                false
            )
            .await
            .expect("scheme")["error"],
            "The URL must be a valid https:// address"
        );
    }
}

/// POST a JSON payload to an outside https address (a play's webhook destination; Node `callWebhook`): never this
/// machine or a private network, DNS answers pinned, no redirects, 20 s. `Ok("Sent to host")` or the reason.
pub async fn post_json(url: &str, payload: &Value) -> std::result::Result<String, String> {
    let Ok(u) = reqwest::Url::parse(url) else {
        return Err("That isn't a link".into());
    };
    if u.scheme() != "https" {
        return Err("The URL must start with https://".into());
    }
    let host = u.host_str().unwrap_or_default().to_lowercase();
    let unreachable = || "That address isn't reachable from here".to_owned();
    if host.is_empty()
        || host == "localhost"
        || host.ends_with(".internal")
        || host.ends_with(".local")
    {
        return Err(unreachable());
    }
    let deadline = std::time::Duration::from_secs(20);
    let addrs: Vec<std::net::SocketAddr> = tokio::time::timeout(
        deadline,
        tokio::net::lookup_host((
            host.trim_matches(['[', ']']),
            u.port_or_known_default().unwrap_or(443),
        )),
    )
    .await
    .map_err(|_| format!("Couldn't reach {host}"))?
    .map_err(|_| format!("Couldn't reach {host}"))?
    .collect();
    if addrs.is_empty() {
        return Err(format!("Couldn't reach {host}"));
    }
    if addrs.iter().any(|a| blocked(a.ip())) {
        return Err(unreachable());
    }
    let client = gtm_providers::http_builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(deadline)
        .resolve_to_addrs(&host, &addrs)
        .build()
        .map_err(|_| format!("Couldn't reach {host}"))?;
    let r = client
        .post(u)
        .json(payload)
        .send()
        .await
        .map_err(|_| format!("Couldn't reach {host}"))?;
    if !r.status().is_success() {
        return Err(format!("Webhook returned {}", r.status().as_u16()));
    }
    Ok(format!("Sent to {host}"))
}
