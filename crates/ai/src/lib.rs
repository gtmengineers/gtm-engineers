//! AI transport and judgment contracts replacing pipeline/ai/chat.ts and engine/ai.ts.
//! Configuration is explicit: no credential files, SDKs, or subprocesses.
use futures_util::{Stream, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fmt, pin::Pin, time::Duration};

mod hash;
pub mod judgments;
pub mod metered;
pub mod writer;

pub const DEFAULT_BASE_URL: &str = "https://openrouter.ai/api/v1";
pub const NOT_CONFIGURED: &str = "Connect your AI in Settings › Your AI";
pub const NOT_SET: &str = "Connect your AI in Settings › Your AI to turn writing on.";

#[derive(Clone, Default)]
pub struct Config {
    pub key: String,
    pub base_url: String,
    pub model: String,
    pub fast_model: String,
    pub mock: bool,
    pub writer_mock: bool,
}
impl Config {
    /// Pass the application's environment reader; never consults HOME or sign-in files.
    pub fn from_lookup(mut get: impl FnMut(&str) -> Option<String>) -> Self {
        let model = get("AI_MODEL").unwrap_or_default();
        // A live app never writes with the stand-in.
        let live = get("APP_MODE")
            .or_else(|| get("NEXT_PUBLIC_APP_MODE"))
            .as_deref()
            == Some("live");
        Self {
            key: get("AI_API_KEY").unwrap_or_default(),
            base_url: get("AI_BASE_URL")
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| DEFAULT_BASE_URL.into())
                .trim_end_matches('/')
                .into(),
            fast_model: get("AI_MODEL_FAST")
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| model.clone()),
            model,
            mock: !live && get("PROVIDER_MODE").as_deref() == Some("mock"),
            writer_mock: !live && get("WRITER").as_deref() == Some("mock"),
        }
    }
    pub fn configured(&self) -> bool {
        !self.key.is_empty() && !self.model.is_empty()
    }
    pub fn status(&self) -> Result<Value, Error> {
        let url = reqwest::Url::parse(self.base()).map_err(|e| Error::new(e.to_string()))?;
        let base = match url.port() {
            Some(p) => format!("{}:{p}", url.host_str().unwrap_or_default()),
            None => url.host_str().unwrap_or_default().into(),
        };
        Ok(
            json!({"ready":self.configured(),"model":if self.model.is_empty(){Value::Null}else{json!(self.model)},"base":base,"error":if self.configured(){Value::Null}else{json!(NOT_SET)}}),
        )
    }
    fn base(&self) -> &str {
        if self.base_url.is_empty() {
            DEFAULT_BASE_URL
        } else {
            self.base_url.trim_end_matches('/')
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub message: String,
    pub not_connected: bool,
}
impl Error {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            not_connected: false,
        }
    }
    fn disconnected(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            not_connected: true,
        }
    }
    pub fn name(&self) -> &str {
        if self.not_connected {
            "WriterNotConnected"
        } else {
            "Error"
        }
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.message.fmt(f)
    }
}
impl std::error::Error for Error {}
fn transport_error(e: reqwest::Error) -> Error {
    Error::new(if e.is_timeout() {
        "The AI took too long to answer".into()
    } else {
        e.to_string()
    })
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatOptions {
    pub model: Option<String>,
    pub tools: Option<Vec<Value>>,
    pub timeout_ms: Option<u64>,
    pub max_tokens: Option<u64>,
    pub temperature: Option<f64>,
    pub json: bool,
    /// The company a metered call (an API key) is counted for; else [`metered::company`], else its job's. A metered
    /// call for no known company isn't sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub company: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatResult {
    pub text: String,
    pub tool_calls: Vec<Value>,
    pub finish: Option<String>,
    pub model: Option<String>,
}
/// Node discards usage/cost for writer calls. Keep raw metadata separately, without estimating prices.
#[derive(Debug, Clone)]
pub struct Reply {
    pub answer: ChatResult,
    pub usage: Option<Value>,
}
pub type TextStream = Pin<Box<dyn Stream<Item = Result<String, Error>> + Send>>;

pub struct Client {
    http: reqwest::Client,
    pub config: Config,
    retry_delay: Duration,
}
impl Client {
    pub fn new(config: Config) -> Result<Self, Error> {
        let http = gtm_providers::http_builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .build()
            .map_err(transport_error)?;
        Ok(Self {
            http,
            config,
            retry_delay: Duration::from_secs(1),
        })
    }
    /// Injectable backoff for deterministic tests; production delays are 2s and 4s, as in Node.
    pub fn with_retry_delay(mut self, delay: Duration) -> Self {
        self.retry_delay = delay;
        self
    }
    pub fn request_body(&self, messages: &[Value], o: &ChatOptions) -> Value {
        let model = o
            .model
            .as_deref()
            .filter(|s| !s.is_empty())
            .unwrap_or(&self.config.model);
        let mut b = json!({"model":model,"messages":messages});
        if let Some(t) = &o.tools
            && !t.is_empty()
        {
            b["tools"] = json!(t);
        }
        if let Some(n) = o.max_tokens
            && n != 0
        {
            b["max_tokens"] = json!(n);
        }
        if let Some(t) = o.temperature {
            b["temperature"] = if t.fract() == 0. && t.abs() < 9_007_199_254_740_992. {
                json!(t as i64)
            } else {
                json!(t)
            };
        }
        if o.json {
            b["response_format"] = json!({"type":"json_object"});
        }
        b
    }
    async fn send(&self, body: &Value, o: &ChatOptions) -> Result<reqwest::Response, Error> {
        if !self.config.configured() {
            return Err(Error::disconnected(NOT_CONFIGURED));
        }
        // Demo (mock) data or not, a set AI key and model is used, as Node's chat: the key is the company's own, set on purpose.
        let mut last = Error::new("The AI API didn't answer");
        for attempt in 0..3 {
            if attempt > 0 {
                tokio::time::sleep(self.retry_delay.saturating_mul(1 << attempt)).await;
            }
            let r = self
                .http
                .post(format!("{}/chat/completions", self.config.base()))
                .bearer_auth(&self.config.key)
                .headers(self.who(o))
                .json(body)
                .timeout(Duration::from_millis(o.timeout_ms.unwrap_or(300_000)))
                .send()
                .await;
            let r = match r {
                Ok(r) => r,
                Err(e) if e.is_timeout() => return Err(transport_error(e)),
                Err(e) => {
                    last = transport_error(e);
                    continue;
                }
            };
            let status = r.status().as_u16();
            if (200..300).contains(&status) {
                return Ok(r);
            }
            let raw = r.text().await.map_err(transport_error)?;
            if status == 401 || status == 403 {
                // The desktop's AI bridge says why in its own words (a CLI to sign in to again, not a key to fix).
                let said = serde_json::from_str::<Value>(&raw)
                    .ok()
                    .and_then(|j| {
                        j.pointer("/error/message")
                            .and_then(Value::as_str)
                            .map(str::to_owned)
                    })
                    .filter(|m| m.contains("sign in") || m.contains("No AI on this computer"));
                return Err(Error::disconnected(said.unwrap_or_else(|| {
                    format!("The AI API refused the key ({status}). Check the key in Settings › Your AI.")
                })));
            }
            let retry = status == 429 || status >= 500;
            last = api_error(status, &raw, if retry { 200 } else { 300 });
            if !retry {
                return Err(last);
            }
        }
        Err(last)
    }
    /// To this computer's AI bridge only: who the ask is for, so a paid key it may use is counted for them there.
    fn who(&self, o: &ChatOptions) -> reqwest::header::HeaderMap {
        let mut h = reqwest::header::HeaderMap::new();
        if !metered::is_local(self.config.base()) {
            return h;
        }
        let job = gtm_providers::spend::guard().and_then(|g| g.job());
        for (k, v) in [
            (
                metered::COMPANY_HEADER,
                o.company.clone().or_else(metered::company),
            ),
            (metered::JOB_HEADER, job),
        ] {
            if let Some(v) = v.and_then(|v| v.parse().ok()) {
                h.insert(k, v);
            }
        }
        h
    }
    /// A call on a paid API (anything but this computer's AI bridge) holds its ceiling through the spending guard
    /// before it is sent. None: not metered.
    async fn hold_for(
        &self,
        body: &mut Value,
        o: &ChatOptions,
    ) -> Result<Option<gtm_providers::spend::Held>, Error> {
        if !self.config.configured() || metered::is_local(self.config.base()) {
            return Ok(None);
        }
        if gtm_providers::spend::guard().is_some() && o.max_tokens.is_none_or(|n| n == 0) {
            // OpenAI's own newer models only take the longer name.
            let k = if self.config.base().contains("api.openai.com") {
                "max_completion_tokens"
            } else {
                "max_tokens"
            };
            body[k] = json!(metered::MAX_OUTPUT);
        }
        // Not named: the guard finds it (the job's, else the only company), or refuses.
        let company = o
            .company
            .clone()
            .or_else(metered::company)
            .unwrap_or_default();
        let model = body["model"].as_str().unwrap_or_default().to_owned();
        let ceiling = metered::ceiling_usd(
            &model,
            metered::input_tokens(&body["messages"]) + metered::input_tokens(&body["tools"]),
            o.max_tokens
                .filter(|n| *n > 0)
                .unwrap_or(metered::MAX_OUTPUT),
        );
        metered::hold(&company, &format!("ai:{model}"), ceiling, false, None)
            .await
            .map_err(Error::new)
    }
    pub async fn chat_with_usage(
        &self,
        messages: &[Value],
        o: &ChatOptions,
    ) -> Result<Reply, Error> {
        if !self.config.configured() {
            return Err(Error::disconnected(NOT_CONFIGURED));
        }
        // Its ceiling is held before it is sent.
        let mut body = self.request_body(messages, o);
        let held = self.hold_for(&mut body, o).await?;
        let r = match self.send(&body, o).await {
            Ok(r) => r,
            Err(e) => {
                // A timeout may have been charged: its hold stays. Anything else wasn't answered, so wasn't billed.
                if let Some(h) = held
                    && !e.message.contains("took too long")
                {
                    h.release().await;
                }
                return Err(e);
            }
        };
        let reply = self.read_reply(r).await;
        if let Some(h) = held {
            match &reply {
                Ok(x) => {
                    let model =
                        x.answer.model.clone().unwrap_or_else(|| {
                            body["model"].as_str().unwrap_or_default().to_owned()
                        });
                    match x.usage.as_ref().and_then(|u| metered::usage_usd(&model, u)) {
                        Some(usd) => h.settle(usd, Some("ai")).await,
                        // No usage given: counted at its ceiling.
                        None => drop(h),
                    }
                }
                Err(_) => drop(h),
            }
        }
        reply
    }
    async fn read_reply(&self, r: reqwest::Response) -> Result<Reply, Error> {
        let status = r.status().as_u16();
        let raw = r.text().await.map_err(transport_error)?;
        let j: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);
        if j.get("error").is_some_and(|e| !e.is_null() && e != false) {
            return Err(api_error(status, &raw, 300));
        }
        let c = j
            .pointer("/choices/0")
            .ok_or_else(|| Error::new("The AI API returned no answer"))?;
        let content = &c["message"]["content"];
        let text = content.as_str().map(str::to_owned).unwrap_or_else(|| {
            content
                .as_array()
                .map(|a| a.iter().filter_map(|p| p["text"].as_str()).collect())
                .unwrap_or_default()
        });
        Ok(Reply {
            answer: ChatResult {
                text,
                tool_calls: c["message"]["tool_calls"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default(),
                finish: c["finish_reason"].as_str().map(str::to_owned),
                model: j["model"].as_str().map(str::to_owned),
            },
            usage: j.get("usage").cloned(),
        })
    }
    pub async fn chat(&self, messages: &[Value], o: &ChatOptions) -> Result<ChatResult, Error> {
        Ok(self.chat_with_usage(messages, o).await?.answer)
    }
    pub async fn complete(
        &self,
        prompt: &str,
        system: Option<&str>,
        fast: bool,
        o: &ChatOptions,
    ) -> Result<String, Error> {
        let mut messages = vec![];
        if let Some(s) = system.filter(|s| !s.is_empty()) {
            messages.push(json!({"role":"system","content":s}));
        }
        messages.push(json!({"role":"user","content":prompt}));
        let mut o = o.clone();
        if o.model.as_ref().is_none_or(String::is_empty) && fast {
            o.model = Some(if self.config.fast_model.is_empty() {
                self.config.model.clone()
            } else {
                self.config.fast_model.clone()
            });
        }
        Ok(self.chat(&messages, &o).await?.text)
    }
    /// Incremental SSE decoding; handles split UTF-8, CRLF, multiple events, and [DONE].
    /// Streaming is an extension: the frozen OSS writer only implements buffered completions.
    pub async fn stream(&self, messages: &[Value], o: &ChatOptions) -> Result<TextStream, Error> {
        let mut body = self.request_body(messages, o);
        body["stream"] = json!(true);
        // A metered stream keeps its whole hold (its usage isn't read from the stream).
        let held = self.hold_for(&mut body, o).await?;
        let response = match self.send(&body, o).await {
            Ok(r) => r,
            Err(e) => {
                if let Some(h) = held
                    && !e.message.contains("took too long")
                {
                    h.release().await;
                }
                return Err(e);
            }
        };
        drop(held);
        Ok(decode_stream(
            response
                .bytes_stream()
                .map(|r| r.map(|b| b.to_vec()).map_err(transport_error))
                .boxed(),
        ))
    }
}
fn decode_stream(bytes: Pin<Box<dyn Stream<Item = Result<Vec<u8>, Error>> + Send>>) -> TextStream {
    let state = (bytes, Vec::<u8>::new());
    Box::pin(futures_util::stream::try_unfold(
        state,
        |(mut bytes, mut pending)| async move {
            loop {
                if let Some(pos) = pending.iter().position(|b| *b == b'\n') {
                    let line: Vec<u8> = pending.drain(..=pos).collect();
                    let line = std::str::from_utf8(&line)
                        .map_err(|e| Error::new(e.to_string()))?
                        .trim_end_matches(['\r', '\n']);
                    if let Some(data) = line.strip_prefix("data:") {
                        let data = data.trim_start();
                        if data == "[DONE]" {
                            return Ok(None);
                        }
                        if data.is_empty() {
                            continue;
                        }
                        let j: Value =
                            serde_json::from_str(data).map_err(|e| Error::new(e.to_string()))?;
                        if j.get("error").is_some() {
                            return Err(api_error(200, data, 300));
                        }
                        if let Some(text) = j
                            .pointer("/choices/0/delta/content")
                            .and_then(Value::as_str)
                        {
                            return Ok(Some((text.to_owned(), (bytes, pending))));
                        }
                    }
                    continue;
                }
                match bytes.next().await {
                    Some(Ok(chunk)) => pending.extend(chunk),
                    Some(Err(e)) => return Err(e),
                    None => {
                        if pending.is_empty() {
                            return Ok(None);
                        }
                        pending.push(b'\n');
                    }
                }
            }
        },
    ))
}

fn api_error(status: u16, raw: &str, max: usize) -> Error {
    let j: Value = serde_json::from_str(raw).unwrap_or(Value::Null);
    let msg = j
        .pointer("/error/message")
        .and_then(Value::as_str)
        .unwrap_or(raw);
    Error::new(format!(
        "The AI API answered {status}: {}",
        msg.chars().take(max).collect::<String>()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn fragmented_stream() {
        let input = ":keepalive\r\ndata: {\"choices\":[{\"delta\":{\"role\":\"assistant\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"hé🙂\"}}]}\r\n\r\ndata: [DONE]\n\ndata: broken\n";
        let chunks = input
            .as_bytes()
            .iter()
            .map(|b| Ok(vec![*b]))
            .collect::<Vec<_>>();
        let values = decode_stream(futures_util::stream::iter(chunks).boxed())
            .collect::<Vec<_>>()
            .await;
        assert_eq!(values, vec![Ok("hé🙂".into())]);
        let errors = decode_stream(
            futures_util::stream::iter(vec![Ok(
                b"data: {\"error\":{\"message\":\"refused\"}}\n".to_vec()
            )])
            .boxed(),
        )
        .collect::<Vec<_>>()
        .await;
        assert_eq!(
            errors,
            vec![Err(Error::new("The AI API answered 200: refused"))]
        );
    }
}
