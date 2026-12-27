//! The gateway (PLAN step 2.6): every request no Rust handler answers is streamed to the Node app unchanged:
//! method, path, query, headers (Host kept, so customer-subdomain landing pages still work), cookies, and the body
//! both ways without buffering (server-sent events and big uploads included). Only hop-by-hop headers are dropped.

use axum::{
    body::Body,
    extract::{Request, State},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode, Uri, header},
    response::{IntoResponse, Response},
};
use hyper_util::{
    client::legacy::{Client, connect::HttpConnector},
    rt::TokioExecutor,
};
use std::{net::SocketAddr, sync::Arc};

#[derive(Clone)]
pub struct Upstream {
    client: Client<HttpConnector, Body>,
    /// `http://127.0.0.1:3600`, no trailing slash.
    base: Arc<str>,
}

impl Upstream {
    pub fn new(base: &str) -> Self {
        let mut http = HttpConnector::new();
        http.set_nodelay(true);
        let client = Client::builder(TokioExecutor::new())
            .pool_idle_timeout(std::time::Duration::from_secs(30))
            .pool_max_idle_per_host(32)
            .build(http);
        Upstream {
            client,
            base: base.trim_end_matches('/').into(),
        }
    }
}

/// Connection-level headers (RFC 9110 §7.6.1): they describe this hop, not the message.
const HOP: [&str; 8] = [
    "connection",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "te",
    "trailer",
    "transfer-encoding",
    "upgrade",
];

fn strip_hop(h: &mut HeaderMap) {
    // Headers named in `Connection` are hop-by-hop too.
    let named: Vec<HeaderName> = h
        .get_all(header::CONNECTION)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(','))
        .filter_map(|n| HeaderName::try_from(n.trim()).ok())
        .collect();
    for n in named {
        h.remove(n);
    }
    for n in HOP {
        h.remove(n);
    }
}

pub async fn proxy(
    State(up): State<Upstream>,
    axum::extract::ConnectInfo(peer): axum::extract::ConnectInfo<SocketAddr>,
    mut req: Request,
) -> Response {
    let pq = req.uri().path_and_query().map_or("/", |p| p.as_str());
    let Ok(uri) = format!("{}{pq}", up.base).parse::<Uri>() else {
        return (StatusCode::BAD_REQUEST, "bad request path").into_response();
    };
    *req.uri_mut() = uri;
    let h = req.headers_mut();
    strip_hop(h);
    let ip = peer.ip().to_string();
    let xff = match h.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
        Some(prev) => format!("{prev}, {ip}"),
        None => ip,
    };
    if let Ok(v) = HeaderValue::from_str(&xff) {
        h.insert("x-forwarded-for", v);
    }
    if !h.contains_key("x-forwarded-proto") {
        h.insert("x-forwarded-proto", HeaderValue::from_static("http"));
    }
    if let Some(host) = h.get(header::HOST).cloned() {
        h.entry("x-forwarded-host").or_insert(host);
    }
    match up.client.request(req).await {
        Ok(res) => {
            let (mut parts, body) = res.into_parts();
            strip_hop(&mut parts.headers);
            Response::from_parts(parts, Body::new(body))
        }
        Err(e) => {
            eprintln!("gateway: upstream {}: {e}", up.base);
            (
                StatusCode::BAD_GATEWAY,
                "The app is starting or stopped. Try again in a moment.",
            )
                .into_response()
        }
    }
}
