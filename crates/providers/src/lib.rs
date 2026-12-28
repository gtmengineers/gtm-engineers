//! Provider boundary replacing `.oss-ref/pipeline/engine/providers/treg.ts:67-123`.
mod apollo;
mod attempts;
mod client;
pub mod names;
pub mod safe_fetch;
pub mod sources;
pub mod spend;
pub use attempts::*;
pub use client::*;

/// This computer's trusted certificates, read once: reading them from macOS's keychain takes about a second each time,
/// and every new HTTP client did (11 s of the worker's start-up, and one more before every chat answer).
static ROOTS: std::sync::LazyLock<Vec<reqwest::Certificate>> = std::sync::LazyLock::new(|| {
    rustls_native_certs::load_native_certs()
        .certs
        .iter()
        .filter_map(|c| reqwest::Certificate::from_der(c.as_ref()).ok())
        .collect()
});

/// An HTTP client builder with this computer's trusted certificates (read once, see [`ROOTS`]). Use it instead of
/// `reqwest::Client::builder()`.
pub fn http_builder() -> reqwest::ClientBuilder {
    if ROOTS.is_empty() {
        return plain();
    }
    ROOTS
        .iter()
        .fold(plain().tls_built_in_root_certs(false), |b, c| {
            b.add_root_certificate(c.clone())
        })
}

/// Answers as they are sent. Only reading websites asks for compressed pages (`safe_fetch::get_bytes` in areas): anything
/// that passes an answer on needs its headers and bytes to match.
fn plain() -> reqwest::ClientBuilder {
    reqwest::Client::builder().gzip(false).brotli(false)
}

/// A shared plain HTTP client (instead of `reqwest::Client::new()`). It keeps no idle connections, like the
/// one-off clients it replaces (a kept connection to the app's own servers held their graceful stop at Quit for 20 s).
pub fn http() -> reqwest::Client {
    static C: std::sync::LazyLock<reqwest::Client> = std::sync::LazyLock::new(|| {
        http_builder()
            .pool_max_idle_per_host(0)
            .build()
            .unwrap_or_default()
    });
    C.clone()
}
