//! Composio's webhook check (Standard Webhooks): HMAC-SHA256 of "{id}.{timestamp}.{body}", base64; the signature
//! header may hold several "v1,<sig>" parts. Live app `verifyWebhook`.

use base64::{Engine, engine::general_purpose::STANDARD};
use hmac::{Hmac, Mac};
use subtle::ConstantTimeEq;

pub fn verify(
    raw: &[u8],
    id: Option<&str>,
    timestamp: Option<&str>,
    signature: Option<&str>,
    secret: &str,
    tolerance_sec: i64,
    now_sec: i64,
) -> bool {
    let (Some(id), Some(ts), Some(sig)) = (id, timestamp, signature) else {
        return false;
    };
    if secret.is_empty() {
        return false;
    }
    let Ok(t) = ts.trim().parse::<f64>() else {
        return false;
    };
    #[allow(clippy::cast_precision_loss)]
    if tolerance_sec > 0 && (now_sec as f64 - t).abs() > tolerance_sec as f64 {
        return false;
    }
    let key = match secret.strip_prefix("whsec_") {
        Some(b) => match STANDARD.decode(b) {
            Ok(k) => k,
            Err(_) => return false,
        },
        None => secret.as_bytes().to_vec(),
    };
    let Ok(mut mac) = Hmac::<sha2::Sha256>::new_from_slice(&key) else {
        return false;
    };
    mac.update(format!("{id}.{ts}.").as_bytes());
    mac.update(raw);
    let want = STANDARD.encode(mac.finalize().into_bytes());
    sig.split(' ').any(|part| {
        let got = part.split_once(',').map_or(part, |(_, s)| s);
        got.len() == want.len() && bool::from(got.as_bytes().ct_eq(want.as_bytes()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signatures() {
        let secret = format!("whsec_{}", STANDARD.encode(b"secret-bytes"));
        let body = br#"{"type":"composio.connected_account.expired"}"#;
        let mut mac = Hmac::<sha2::Sha256>::new_from_slice(b"secret-bytes").expect("key");
        mac.update(b"msg_1.1700000000.");
        mac.update(body);
        let sig = format!("v1,{}", STANDARD.encode(mac.finalize().into_bytes()));
        assert!(verify(
            body,
            Some("msg_1"),
            Some("1700000000"),
            Some(&format!("v0,xxx {sig}")),
            &secret,
            300,
            1_700_000_100
        ));
        assert!(
            !verify(
                body,
                Some("msg_1"),
                Some("1700000000"),
                Some(&sig),
                &secret,
                300,
                1_700_001_000
            ),
            "too old"
        );
        assert!(
            !verify(
                b"{}",
                Some("msg_1"),
                Some("1700000000"),
                Some(&sig),
                &secret,
                300,
                1_700_000_100
            ),
            "other body"
        );
        assert!(!verify(
            body,
            None,
            Some("1700000000"),
            Some(&sig),
            &secret,
            300,
            1_700_000_100
        ));
    }
}
