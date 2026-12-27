//! Write one format with the server's AI, following its skill (Node `pipeline/write/`), then check what came back with
//! code and ask once to fix anything that failed. The skills' words are Node's own (`skills.json`, made by
//! `vectors/gen-social.mts`). Social's comment picks and talking points and the infographics engine write through here.

pub mod format;
pub mod knowledge;
pub mod skills;

use std::future::Future;
use std::pin::Pin;

pub type BoxFut<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The AI the app writes and looks with (Node `writeFor` / `seeWithConnectedAi`: the server's own AI key). Tests pass a
/// client pointed at a fake.
pub trait Ai: Send + Sync {
    /// The server has an AI key (Node `connectedAi` is not null).
    fn ready(&self) -> bool;
    /// One writing turn: the prompt in, the reply text out.
    fn write<'a>(&'a self, prompt: &'a str) -> BoxFut<'a, Result<String, String>>;
    /// Look at pictures: the prompt plus each image.
    fn see<'a>(
        &'a self,
        prompt: &'a str,
        images: &'a [Vec<u8>],
    ) -> BoxFut<'a, Result<String, String>>;
}

/// The server's AI key (`AI_API_KEY`, `AI_MODEL`, `AI_BASE_URL`). Like Node's `writeFor`, `WRITER` and
/// `PROVIDER_MODE` don't change it.
pub struct ServerAi {
    pub client: gtm_ai::Client,
}
impl ServerAi {
    pub fn from_env() -> Self {
        Self::new(gtm_ai::Config::from_lookup(|k: &str| std::env::var(k).ok()))
    }
    pub fn new(mut c: gtm_ai::Config) -> Self {
        c.mock = false;
        c.writer_mock = false;
        let client = gtm_ai::Client::new(c.clone())
            .or_else(|_| gtm_ai::Client::new(gtm_ai::Config::default()))
            .expect("an AI client");
        Self { client }
    }
}
impl Ai for ServerAi {
    fn ready(&self) -> bool {
        self.client.config.configured()
    }
    fn write<'a>(&'a self, prompt: &'a str) -> BoxFut<'a, Result<String, String>> {
        Box::pin(async move {
            let o = gtm_ai::ChatOptions {
                timeout_ms: Some(180_000),
                ..Default::default()
            };
            self.client
                .complete(prompt, None, false, &o)
                .await
                .map_err(|e| e.message)
        })
    }
    fn see<'a>(
        &'a self,
        prompt: &'a str,
        images: &'a [Vec<u8>],
    ) -> BoxFut<'a, Result<String, String>> {
        Box::pin(async move {
            self.client
                .see(prompt, images, &gtm_ai::ChatOptions::default())
                .await
                .map_err(|e| e.message)
        })
    }
}

/// JavaScript `String(x ?? "")`.
pub fn t(v: &serde_json::Value) -> String {
    if v.is_null() {
        String::new()
    } else {
        crate::toolkit::js::string(v)
    }
}
/// UTF-16 length (JavaScript `.length`).
pub fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}
