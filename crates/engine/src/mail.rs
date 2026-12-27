//! Local name patterns and bounded MX queries (no data provider charge).
use crate::{OpResult, Result, live::host};
use serde_json::{Value, json};
use std::time::Duration;
use unicode_normalization::UnicodeNormalization;

pub(crate) fn parts(name: &str, honorifics: bool) -> Vec<String> {
    let s = name
        .to_lowercase()
        .nfkd()
        .filter(|c| c.is_ascii_lowercase() || c.is_whitespace() || *c == '-')
        .collect::<String>();
    let re = regex::Regex::new(r"\b(dr|mr|mrs|ms|dds|dmd|md|jr|sr|phd)\b").expect("constant regex");
    let s = if honorifics {
        re.replace_all(&s, "").into_owned()
    } else {
        s
    };
    s.split_whitespace().map(str::to_owned).collect()
}
pub(crate) fn guess(i: &Value) -> Option<String> {
    let dom = host(&i["domain"]);
    if dom.is_empty() {
        return None;
    }
    let shape = i["shape"].as_str().unwrap_or("");
    if shape == "given" || shape == "generic" {
        let e = i["email"].as_str().unwrap_or("").trim().to_lowercase();
        return if !e.is_empty() && e.ends_with(&format!("@{dom}")) {
            Some(e)
        } else if shape == "generic" {
            Some(format!("info@{dom}"))
        } else {
            None
        };
    }
    let parts = parts(i["full_name"].as_str().unwrap_or(""), true);
    if parts.len() < 2 {
        return None;
    }
    let f = parts[0].replace('-', "");
    let l = parts[parts.len() - 1].replace('-', "");
    let local = match shape {
        "first.last" => format!("{f}.{l}"),
        "first" => f.clone(),
        "flast" => format!("{}{l}", f.chars().next()?),
        _ => format!("{f}{l}"),
    };
    Some(format!("{local}@{dom}"))
}
pub(crate) async fn operation(i: &Value) -> Result<OpResult> {
    let shape = i["shape"].as_str().unwrap_or("");
    let provider = match shape {
        "given" => "site-email",
        "generic" => "generic-inbox",
        _ => "name-pattern",
    };
    let re = regex::Regex::new(r"^[a-z0-9._%+-]+@[a-z0-9-]+(\.[a-z0-9-]+)*\.[a-z]{2,}$")
        .expect("constant regex");
    let Some(email) = guess(i).filter(|e| re.is_match(e)) else {
        return Ok(OpResult::new("miss", None, 0., provider));
    };
    let dom = email.split('@').nth(1).unwrap_or("");
    let ok = tokio::time::timeout(Duration::from_secs(4), mx(dom))
        .await
        .unwrap_or(true);
    if !ok {
        let mut r = OpResult::new("miss", None, 0., provider);
        r.message = Some("The domain takes no mail".into());
        return Ok(r);
    }
    Ok(OpResult::new(
        "hit",
        Some(
            json!({"email":email,"shape":shape,"built":shape!="given","generic":shape=="generic","no_greeting":shape=="generic","checks":["syntax","mail server"]}),
        ),
        0.,
        provider,
    ))
}
async fn mx(domain: &str) -> bool {
    // Use the machine's configured resolver, never a hard-coded public service.
    let Ok(config) = tokio::fs::read_to_string("/etc/resolv.conf").await else {
        return false;
    };
    let Some(server) = config.lines().find_map(|line| {
        let mut fields = line.split_whitespace();
        (fields.next() == Some("nameserver"))
            .then(|| fields.next())
            .flatten()
            .and_then(|s| s.parse::<std::net::IpAddr>().ok())
    }) else {
        return false;
    };
    let bind = if server.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let Ok(socket) = tokio::net::UdpSocket::bind(bind).await else {
        return false;
    };
    if socket.connect((server, 53)).await.is_err() {
        return false;
    }
    let id = uuid::Uuid::new_v4();
    let id = &id.as_bytes()[..2];
    let mut query = vec![id[0], id[1], 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in domain.split('.') {
        if label.is_empty() || label.len() > 63 {
            return false;
        }
        query.push(label.len() as u8);
        query.extend_from_slice(label.as_bytes());
    }
    query.extend_from_slice(&[0, 0, 15, 0, 1]);
    if socket.send(&query).await.is_err() {
        return false;
    }
    let mut response = [0u8; 4096];
    let Ok(n) = socket.recv(&mut response).await else {
        return false;
    };
    let b = &response[..n];
    if b.len() < 12 || b[..2] != *id || b[3] & 15 != 0 {
        return false;
    }
    let skip_name = |pos: &mut usize| -> Option<()> {
        for _ in 0..128 {
            let len = *b.get(*pos)?;
            *pos += 1;
            if len == 0 {
                return Some(());
            }
            if len & 0xc0 == 0xc0 {
                b.get(*pos)?;
                *pos += 1;
                return Some(());
            }
            if len > 63 {
                return None;
            }
            *pos += usize::from(len);
            if *pos > b.len() {
                return None;
            }
        }
        None
    };
    let mut pos = 12;
    for _ in 0..u16::from_be_bytes([b[4], b[5]]) {
        if skip_name(&mut pos).is_none() {
            return false;
        }
        pos += 4;
        if pos > b.len() {
            return false;
        }
    }
    for _ in 0..u16::from_be_bytes([b[6], b[7]]) {
        if skip_name(&mut pos).is_none() {
            return false;
        }
        let Some(header) = b.get(pos..pos + 10) else {
            return false;
        };
        let kind = u16::from_be_bytes([header[0], header[1]]);
        let len = usize::from(u16::from_be_bytes([header[8], header[9]]));
        pos += 10;
        if pos + len > b.len() {
            return false;
        }
        if kind == 15 {
            return true;
        }
        pos += len;
    }
    false
}
