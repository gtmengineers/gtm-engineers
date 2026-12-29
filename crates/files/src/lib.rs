//! File storage (Node `pipeline/files.ts`). Live: Cloudflare R2 through its S3 API (R2_ACCOUNT_ID, R2_ACCESS_KEY_ID,
//! R2_SECRET_ACCESS_KEY, R2_BUCKET); the bucket stays private and pictures are shown through short signed links.
//! Without R2 (local and tests): a folder on this machine, `.uploads/` (or UPLOADS_DIR). The app keeps only the key.

use std::path::{Component, Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct R2 {
    pub account: String,
    pub id: String,
    pub secret: String,
    pub bucket: String,
    /// Tests point this at a fake; live it's `https://<account>.r2.cloudflarestorage.com`.
    pub endpoint: String,
}

#[derive(Clone, Debug)]
pub struct Store {
    pub r2: Option<R2>,
    pub local: PathBuf,
    pub production: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Bad key")]
    BadKey,
    #[error("{0}")]
    Say(String),
}

/// A key is a/b/c.ext made of safe characters only.
pub fn safe_key(k: &str) -> bool {
    let Some((path, ext)) = k.rsplit_once('.') else {
        return false;
    };
    let mut parts = path.split('/');
    let first = parts.next().unwrap_or("");
    let rest: Vec<&str> = parts.collect();
    ["jpg", "png", "webp", "pdf", "mp4"].contains(&ext)
        && !first.is_empty()
        && first
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !rest.is_empty()
        && rest.iter().all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        })
}

/// A hosted page's own files for the edge Worker (`lp-sites/<host>/<slug>/default.html`, routes, sitemap, robots). Only
/// our page writer makes these keys; anything that takes a key from a request checks `safe_key`, which refuses them.
fn page_key(k: &str) -> bool {
    let Some(rest) = k.strip_prefix("lp-sites/") else {
        return false;
    };
    let typed = [".html", ".json", ".xml", ".txt"]
        .iter()
        .any(|e| rest.ends_with(e));
    typed
        && rest.split('/').count() >= 2
        && rest.split('/').all(|p| {
            !p.is_empty()
                && !p.starts_with('.')
                && !p.contains("..")
                && p.bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
        })
}

/// What the bytes really are (never trust the declared type): JPEG, PNG or WebP only.
pub fn sniff_image(b: &[u8]) -> Option<(&'static str, &'static str)> {
    if b.starts_with(&[0xff, 0xd8, 0xff]) {
        return Some(("jpg", "image/jpeg"));
    }
    if b.starts_with(&[0x89, 0x50, 0x4e, 0x47]) {
        return Some(("png", "image/png"));
    }
    if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        return Some(("webp", "image/webp"));
    }
    None
}

impl Store {
    pub fn from_env() -> Self {
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let r2 = match (
            get("R2_ACCOUNT_ID"),
            get("R2_ACCESS_KEY_ID"),
            get("R2_SECRET_ACCESS_KEY"),
            get("R2_BUCKET"),
        ) {
            (Some(account), Some(id), Some(secret), Some(bucket)) => {
                let endpoint = get("R2_ENDPOINT")
                    .unwrap_or_else(|| format!("https://{account}.r2.cloudflarestorage.com"));
                Some(R2 {
                    account,
                    id,
                    secret,
                    bucket,
                    endpoint,
                })
            }
            _ => None,
        };
        let local = get("UPLOADS_DIR").map_or_else(
            || std::env::current_dir().unwrap_or_default().join(".uploads"),
            PathBuf::from,
        );
        Store {
            r2,
            local,
            // The Mac/Windows app is one computer with its own data folder (UPLOADS_DIR inside it): files stay on its disk.
            // Before it counted as production with no R2, so every picture it made failed to save.
            production: (get("NODE_ENV").as_deref() == Some("production")
                || get("APP_ENV").as_deref() == Some("production"))
                && get("DESKTOP_LOCAL").as_deref() != Some("1"),
        }
    }
    /// Production needs R2 (separate machines don't share disks); local development uses the folder.
    pub fn ready(&self) -> bool {
        self.r2.is_some() || !self.production
    }
    fn local_path(&self, key: &str) -> Result<PathBuf, Error> {
        let p = Path::new(key);
        if p.is_absolute() || p.components().any(|c| !matches!(c, Component::Normal(_))) {
            return Err(Error::BadKey);
        }
        Ok(self.local.join(p))
    }
    fn object_url(r: &R2, key: &str) -> String {
        let enc: Vec<String> = key.split('/').map(sigv4::uri_encode).collect();
        format!(
            "{}/{}/{}",
            r.endpoint.trim_end_matches('/'),
            r.bucket,
            enc.join("/")
        )
    }

    pub async fn put(&self, key: &str, body: &[u8], content_type: &str) -> Result<(), Error> {
        if !safe_key(key) && !page_key(key) {
            return Err(Error::BadKey);
        }
        if let Some(r) = &self.r2 {
            let url = Self::object_url(r, key);
            let headers = [
                ("content-type", content_type),
                ("cache-control", "private, max-age=31536000, immutable"),
            ];
            let signed = sigv4::sign_headers(r, "PUT", &url, &headers, body, chrono::Utc::now());
            let mut req = client().put(&url).body(body.to_vec());
            for (k, v) in signed {
                req = req.header(k, v);
            }
            let res = req
                .send()
                .await
                .map_err(|e| Error::Say(format!("Storage couldn't be reached ({e})")))?;
            if !res.status().is_success() {
                return Err(Error::Say(format!(
                    "Storage refused the file ({})",
                    res.status().as_u16()
                )));
            }
            return Ok(());
        }
        if !self.ready() {
            return Err(Error::Say("Picture storage isn't set up yet".into()));
        }
        let p = self.local_path(key)?;
        if let Some(d) = p.parent() {
            tokio::fs::create_dir_all(d)
                .await
                .map_err(|e| Error::Say(e.to_string()))?;
        }
        tokio::fs::write(&p, body)
            .await
            .map_err(|e| Error::Say(e.to_string()))
    }

    /// R2: a signed link, signed at the start of the hour and valid for two (the same picture keeps the same link for
    /// an hour, so browsers cache it). Local: None (stream it with `read_local`).
    pub fn signed_url(&self, key: &str) -> Option<String> {
        let Some(r) = self.r2.as_ref() else {
            return library_url(key);
        };
        let now = chrono::Utc::now();
        let hour = now
            .date_naive()
            .and_hms_opt(now.format("%H").to_string().parse().unwrap_or(0), 0, 0)?
            .and_utc();
        Some(sigv4::presign(
            r,
            "GET",
            &Self::object_url(r, key),
            7200,
            hour,
        ))
    }

    /// Removes a stored file (no error when it's already gone).
    pub async fn delete(&self, key: &str) -> Result<(), Error> {
        if !safe_key(key) && !page_key(key) {
            return Err(Error::BadKey);
        }
        if let Some(r) = &self.r2 {
            let url = Self::object_url(r, key);
            let signed = sigv4::sign_headers(r, "DELETE", &url, &[], b"", chrono::Utc::now());
            let mut req = client().delete(&url);
            for (k, v) in signed {
                req = req.header(k, v);
            }
            let res = req
                .send()
                .await
                .map_err(|e| Error::Say(format!("Storage couldn't be reached ({e})")))?;
            if !res.status().is_success() && res.status().as_u16() != 404 {
                return Err(Error::Say(format!(
                    "Storage refused the delete ({})",
                    res.status().as_u16()
                )));
            }
            return Ok(());
        }
        if let Ok(p) = self.local_path(key) {
            let _ = tokio::fs::remove_file(p).await;
        }
        Ok(())
    }

    pub async fn read_local(&self, key: &str) -> Option<Vec<u8>> {
        tokio::fs::read(self.local_path(key).ok()?).await.ok()
    }

    /// The file's bytes: from the folder, else through a signed link.
    pub async fn read(&self, key: &str) -> Option<Vec<u8>> {
        if let Some(b) = self.read_local(key).await {
            return Some(b);
        }
        let u = self.signed_url(key)?;
        let r = client().get(u).send().await.ok()?;
        if !r.status().is_success() {
            return None;
        }
        r.bytes().await.ok().map(|b| b.to_vec())
    }
}

/// The Ad library's pictures and videos are the same for everybody and too big to come with the app: an install without
/// cloud storage gets them from our public copy (`ADLIB_URL` for another one, empty for none).
fn library_url(key: &str) -> Option<String> {
    if !key.starts_with("adlib/linkedin/") || !safe_key(key) {
        return None;
    }
    let base =
        std::env::var("ADLIB_URL").unwrap_or_else(|_| "https://library.gtmengineers.si".into());
    let base = base.trim_end_matches('/');
    (!base.is_empty()).then(|| format!("{base}/{key}"))
}

fn client() -> reqwest::Client {
    gtm_providers::http_builder()
        .timeout(Duration::from_secs(60))
        .build()
        .unwrap_or_default()
}

/// AWS Signature V4 for S3 (R2 signs as region "auto", service "s3").
pub mod sigv4 {
    use super::R2;
    use chrono::{DateTime, Utc};
    use hmac::{Hmac, Mac};
    use sha2::{Digest, Sha256};

    fn hmac(key: &[u8], data: &str) -> Vec<u8> {
        let mut m = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("any key length");
        m.update(data.as_bytes());
        m.finalize().into_bytes().to_vec()
    }
    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }
    /// RFC 3986 encoding (unreserved characters kept), as S3 wants for paths and query values.
    pub fn uri_encode(s: &str) -> String {
        let mut out = String::new();
        for b in s.bytes() {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                out.push(b as char);
            } else {
                out.push_str(&format!("%{b:02X}"));
            }
        }
        out
    }
    fn split(url: &str) -> (String, String) {
        let rest = url.split_once("://").map_or(url, |x| x.1);
        let (host, path) = rest.split_once('/').map_or((rest, ""), |(h, p)| (h, p));
        (host.to_owned(), format!("/{path}"))
    }
    fn signing_key(r: &R2, date: &str) -> Vec<u8> {
        let k = hmac(format!("AWS4{}", r.secret).as_bytes(), date);
        let k = hmac(&k, "auto");
        let k = hmac(&k, "s3");
        hmac(&k, "aws4_request")
    }

    /// Headers for a signed request (host, x-amz-date, x-amz-content-sha256, authorization, plus the given ones).
    pub fn sign_headers(
        r: &R2,
        method: &str,
        url: &str,
        extra: &[(&str, &str)],
        body: &[u8],
        now: DateTime<Utc>,
    ) -> Vec<(String, String)> {
        let (host, path) = split(url);
        let stamp = now.format("%Y%m%dT%H%M%SZ").to_string();
        let date = &stamp[..8];
        let _ = body; // S3 accepts an unsigned payload over TLS (what aws4fetch sends too)
        let payload = "UNSIGNED-PAYLOAD".to_owned();
        let mut hs: Vec<(String, String)> = vec![
            ("host".into(), host),
            ("x-amz-content-sha256".into(), payload.clone()),
            ("x-amz-date".into(), stamp.clone()),
        ];
        hs.extend(
            extra
                .iter()
                .map(|(k, v)| (k.to_lowercase(), (*v).to_owned())),
        );
        hs.sort();
        // Like aws4fetch: content-type and a few others travel unsigned.
        let unsignable = [
            "authorization",
            "content-type",
            "content-length",
            "user-agent",
            "expect",
            "range",
            "connection",
        ];
        let signed: Vec<&str> = hs
            .iter()
            .map(|h| h.0.as_str())
            .filter(|k| !unsignable.contains(k))
            .collect();
        let canon_headers: String = hs
            .iter()
            .filter(|(k, _)| signed.contains(&k.as_str()))
            .map(|(k, v)| format!("{k}:{}\n", v.trim()))
            .collect();
        let canonical = format!(
            "{method}\n{path}\n\n{canon_headers}\n{}\n{payload}",
            signed.join(";")
        );
        let scope = format!("{date}/auto/s3/aws4_request");
        let to_sign = format!(
            "AWS4-HMAC-SHA256\n{stamp}\n{scope}\n{}",
            hex(&Sha256::digest(canonical.as_bytes()))
        );
        let sig = hex(&hmac(&signing_key(r, date), &to_sign));
        let auth = format!(
            "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={}, Signature={sig}",
            r.id,
            signed.join(";")
        );
        hs.retain(|h| h.0 != "host");
        hs.push(("authorization".into(), auth));
        hs
    }

    /// A presigned link valid for `expires` seconds from `at`.
    pub fn presign(r: &R2, method: &str, url: &str, expires: u32, at: DateTime<Utc>) -> String {
        let (host, path) = split(url);
        let stamp = at.format("%Y%m%dT%H%M%SZ").to_string();
        let date = &stamp[..8];
        let scope = format!("{date}/auto/s3/aws4_request");
        let mut q = [
            ("X-Amz-Algorithm", "AWS4-HMAC-SHA256".to_owned()),
            ("X-Amz-Credential", format!("{}/{scope}", r.id)),
            ("X-Amz-Date", stamp.clone()),
            ("X-Amz-Expires", expires.to_string()),
            ("X-Amz-SignedHeaders", "host".to_owned()),
        ]
        .into_iter()
        .map(|(k, v)| (uri_encode(k), uri_encode(&v)))
        .collect::<Vec<_>>();
        q.sort();
        let query = q
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("&");
        let canonical = format!("{method}\n{path}\n{query}\nhost:{host}\n\nhost\nUNSIGNED-PAYLOAD");
        let to_sign = format!(
            "AWS4-HMAC-SHA256\n{stamp}\n{scope}\n{}",
            hex(&Sha256::digest(canonical.as_bytes()))
        );
        let sig = hex(&hmac(&signing_key(r, date), &to_sign));
        let scheme = url.split_once("://").map_or("https", |x| x.0);
        format!("{scheme}://{host}{path}?{query}&X-Amz-Signature={sig}")
    }
}

#[cfg(test)]
mod key_tests {
    use super::{page_key, safe_key};

    #[test]
    fn page_files_have_their_own_keys() {
        for k in [
            "lp-sites/go.fernway.com/report/default.html",
            "lp-sites/go.fernway.com/report/routes.json",
            "lp-sites/go.fernway.com/sitemap.xml",
        ] {
            assert!(page_key(k) && !safe_key(k), "{k}");
        }
        for k in [
            "lp-sites/../secret.html",
            "lp-sites/a/../../b.html",
            "lp-sites//x.html",
            "uploads/go/x.html",
            "lp-sites/go.fernway.com/run.sh",
        ] {
            assert!(!page_key(k), "{k}");
        }
    }
}
