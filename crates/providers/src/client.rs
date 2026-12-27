use crate::{Attempt, Attempts, Outcome, names::attempt_name, what_of};
use reqwest::{Method, header::HeaderMap};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fmt, time::Duration};

#[derive(Debug)]
pub struct Error(pub String);
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
impl std::error::Error for Error {}
impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        Self(e.to_string())
    }
}
/// Explicit configuration; never consults HOME or sign-in files (treg.ts:31-43).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Mode {
    #[default]
    Live,
    Mock,
}
impl Mode {
    pub fn from_provider_mode(value: Option<&str>) -> Self {
        // A live app never uses the sample answers.
        if value == Some("mock") && !app_live() {
            Self::Mock
        } else {
            Self::Live
        }
    }
}
#[derive(Clone, Debug)]
pub struct HttpPolicy {
    pub timeout: Duration,
    pub max_attempts: usize,
    pub backoff: Duration,
}
impl Default for HttpPolicy {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(60),
            max_attempts: 3,
            backoff: Duration::from_millis(250),
        }
    }
}
/// Data keys a company saved in Settings › Data source (company id → key), used when the server has no key of its
/// own (`TREG_TOKEN`): the desktop app and self-hosted installs. The server keeps this in step with the database.
static SAVED: std::sync::LazyLock<std::sync::RwLock<BTreeMap<String, String>>> =
    std::sync::LazyLock::new(Default::default);

/// Replace every saved key (the server's periodic load).
pub fn set_saved_keys(keys: BTreeMap<String, String>) {
    if let Ok(mut m) = SAVED.write() {
        *m = keys;
    }
}
/// One company's saved key changed (None: removed).
pub fn set_saved_key(company: &str, key: Option<String>) {
    if let Ok(mut m) = SAVED.write() {
        match key.filter(|k| !k.is_empty()) {
            Some(k) => m.insert(company.to_owned(), k),
            None => m.remove(company),
        };
    }
}
/// This company saved a data key of its own.
pub fn has_saved_key(company: &str) -> bool {
    !company.is_empty() && SAVED.read().is_ok_and(|m| m.contains_key(company))
}
/// Some company saved a data key.
pub fn any_saved_key() -> bool {
    SAVED.read().is_ok_and(|m| !m.is_empty())
}
/// A company's own saved key. No company: none (a call is never made on some other company's key).
fn saved_key(company: &str) -> Option<String> {
    if company.is_empty() {
        return None;
    }
    SAVED.read().ok()?.get(company).cloned()
}
/// The free reads without a company (the catalog, the balance): the one saved key when there is exactly one.
fn only_saved_key() -> Option<String> {
    let m = SAVED.read().ok()?;
    (m.len() == 1).then(|| m.values().next().cloned()).flatten()
}

/// What a call without any data key says (the app's `NeedDataKey`).
pub const NEED_DATA_KEY: &str = "Add your data key first: Settings › Where data comes from.";

/// The app is live (`APP_MODE`, else `NEXT_PUBLIC_APP_MODE`, is "live"; the Mac app always is). A live app never
/// answers from samples, recordings or `PROVIDER_MODE=mock`: without a key it says [`NEED_DATA_KEY`].
pub fn app_live() -> bool {
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    var("APP_MODE")
        .or_else(|| var("NEXT_PUBLIC_APP_MODE"))
        .as_deref()
        == Some("live")
}

/// A live app refuses the sample switches: `PROVIDER_MODE=mock` (made-up data) and `WRITER=mock` (made-up writing).
/// `env` reads a setting. Some(words) when they're set together: the server and the worker won't start that way.
pub fn live_mock_refusal(env: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let live = env("APP_MODE")
        .or_else(|| env("NEXT_PUBLIC_APP_MODE"))
        .as_deref()
        == Some("live");
    let on: Vec<&str> = ["PROVIDER_MODE", "WRITER"]
        .into_iter()
        .filter(|k| env(k).as_deref() == Some("mock"))
        .collect();
    (live && !on.is_empty()).then(|| {
        format!(
            "APP_MODE=live can't run with {}: a live app never shows sample or recorded answers. Remove {} (or run without APP_MODE=live).",
            on.iter().map(|k| format!("{k}=mock")).collect::<Vec<_>>().join(" and "),
            if on.len() == 1 { "it" } else { "them" }
        )
    })
}

/// One shared transport replaces treg.ts:94 and apollo.ts:7-16 (cleanup.md:6.4).
#[derive(Clone)]
pub struct Providers {
    http: reqwest::Client,
    pub(crate) mode: Mode,
    base: String,
    token: Option<String>,
    policy: HttpPolicy,
    mocks: BTreeMap<String, Response>,
}
impl Providers {
    pub fn new(
        mode: Mode,
        base: impl Into<String>,
        token: Option<String>,
        policy: HttpPolicy,
    ) -> Result<Self, Error> {
        if policy.max_attempts == 0 {
            return Err(Error("max_attempts must be at least 1".into()));
        }
        Ok(Self {
            http: crate::http_builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(policy.timeout)
                .build()?,
            mode,
            base: base.into(),
            token,
            policy,
            mocks: BTreeMap::new(),
        })
    }
    /// Deterministic in-memory mock answers; checked before authentication or HTTP (registry.ts:15-16).
    pub fn with_mock(mut self, endpoint: impl Into<String>, response: Response) -> Self {
        self.mocks.insert(endpoint.into(), response);
        self
    }
    pub(crate) fn mock_result(&self, endpoint: &str) -> Result<Value, Error> {
        self.mocks
            .get(endpoint)
            .map(|r| r.body.clone())
            .ok_or_else(|| Error(format!("No mock response configured for {endpoint}")))
    }
    /// The key for a company's calls (the app's `tregTokenFor`): its own saved key, else the server's.
    /// No company: none, so nothing is ever sent or counted as connected without knowing who it's for.
    fn token_for(&self, company: &str) -> Option<String> {
        if company.is_empty() {
            return None;
        }
        saved_key(company).or_else(|| self.token.clone().filter(|s| !s.is_empty()))
    }
    /// The key for a free read (catalog, balance): the company's, else with no company the server's or the one saved
    /// key.
    fn free_read_token(&self, company: &str) -> Option<String> {
        if !company.is_empty() {
            return self.token_for(company);
        }
        self.token
            .clone()
            .filter(|s| !s.is_empty())
            .or_else(only_saved_key)
    }
    /// The same, read fresh from the company's secrets when this process can (a key saved by another process counts
    /// at once).
    async fn token_now(&self, company: &str) -> Option<String> {
        if company.is_empty() {
            return None;
        }
        let fresh = if crate::sources::has_lookup() && !company.is_empty() {
            crate::sources::secret(company, "key:treg").await
        } else {
            None
        };
        let own = fresh.or_else(|| saved_key(company));
        own.or_else(|| self.token.clone().filter(|s| !s.is_empty()))
    }
    /// The server has its own data key (then Settings › Data source can't change it).
    pub fn has_own_key(&self) -> bool {
        self.token.as_ref().is_some_and(|s| !s.is_empty())
    }
    /// Some key is set up on this install (the free catalog and balance reads only). Whether data works is asked per
    /// company: [`Self::data_connected_for`].
    fn any_key(&self) -> bool {
        self.has_own_key() || any_saved_key()
    }
    /// Data works for this company (its own key or the server's). Every "is live data on" check asks this about the
    /// company being served: one company's key never makes another look connected.
    /// A source the company picked (with its key) counts too: its calls go there without treg.
    pub fn data_connected_for(&self, company: &str) -> bool {
        self.token_for(company).is_some() || crate::sources::source_ready(company, None)
    }
    /// Data works for this company for this endpoint: its data key, or the source it picked for the endpoint's kind
    /// with that source's key.
    pub fn data_connected_for_endpoint(&self, company: &str, endpoint: &str) -> bool {
        self.token_for(company).is_some()
            || crate::sources::kind_of(endpoint)
                .is_some_and(|k| crate::sources::source_ready(company, Some(k)))
    }
    /// A key works: the data service knows it (a free check).
    pub async fn key_works(&self) -> bool {
        let Some(t) = self.token.clone().filter(|s| !s.is_empty()) else {
            return false;
        };
        let r = self
            .http
            .get(format!("{}/auth/me", self.base.trim_end_matches('/')))
            .header("X-Treg-Token", t)
            .timeout(Duration::from_secs(8))
            .send()
            .await;
        r.is_ok_and(|r| r.status().is_success())
    }
    /// Host a picture or sound for a model to fetch by link (the gateway's `/media`: free, unlisted, 7 days, 30 MB).
    pub async fn host_file(
        &self,
        company: &str,
        content_type: &str,
        bytes: Vec<u8>,
    ) -> Result<String, Error> {
        if self.mode == Mode::Mock {
            return self.mock_result("media")?["url"]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| Error("no link came back".into()));
        }
        let token = self
            .token_now(company)
            .await
            .ok_or_else(|| Error(NEED_DATA_KEY.into()))?;
        let r = self
            .send(
                self.http
                    .post(format!("{}/media", self.base.trim_end_matches('/')))
                    .header("X-Treg-Token", token)
                    .header("content-type", content_type)
                    .body(bytes),
            )
            .await
            .map_err(|_| Error("it couldn't be reached".into()))?;
        let status = r.status();
        let j: Value = r.json().await.unwrap_or(Value::Null);
        j["url"]
            .as_str()
            .filter(|_| status.is_success())
            .map(str::to_owned)
            .ok_or_else(|| Error(status.as_u16().to_string()))
    }
    pub(crate) async fn send(
        &self,
        request: reqwest::RequestBuilder,
    ) -> Result<reqwest::Response, Error> {
        self.send_observed(request, |_| {}).await
    }
    async fn send_observed(
        &self,
        request: reqwest::RequestBuilder,
        on_retry: impl FnMut(Response),
    ) -> Result<reqwest::Response, Error> {
        self.send_counted(request, on_retry, &mut false).await
    }
    /// [`Self::send_observed`], noting whether any attempt may have reached the provider (`went_out`): every attempt
    /// but one whose connection never opened.
    async fn send_counted(
        &self,
        request: reqwest::RequestBuilder,
        mut on_retry: impl FnMut(Response),
        went_out: &mut bool,
    ) -> Result<reqwest::Response, Error> {
        if self.mode == Mode::Mock {
            return Err(Error("HTTP is disabled in mock mode".into()));
        }
        for n in 0..self.policy.max_attempts {
            let req = request
                .try_clone()
                .ok_or_else(|| Error("Provider request cannot be replayed".into()))?;
            let result = req.send().await;
            if !matches!(&result, Err(e) if e.is_connect()) {
                *went_out = true;
            }
            let retry = match &result {
                Ok(r) => r.status().as_u16() == 429 || r.status().is_server_error(),
                Err(e) => e.is_connect(),
            };
            if !retry || n + 1 == self.policy.max_attempts {
                return result.map_err(Error::from);
            }
            if let Ok(response) = result {
                on_retry(Response::read(response).await?);
            }
            tokio::time::sleep(
                self.policy
                    .backoff
                    .saturating_mul(2_u32.saturating_pow(n.min(31) as u32)),
            )
            .await;
        }
        unreachable!("validated nonzero attempts")
    }
    pub(crate) fn post(&self, url: &str) -> reqwest::RequestBuilder {
        self.http.post(url)
    }
    /// Managed call headers and response semantics replacing treg.ts:67-123.
    ///
    /// Every call goes through the spending guard ([`crate::spend`]): its ceiling (`max_cost_usd`, else
    /// [`crate::spend::DEFAULT_CEILING_USD`], sent to the gateway as its cost cap) is reserved for the job it works for
    /// before anything is sent, and settled to the actual cost after. A refusal comes back as an error, in words.
    pub async fn call(
        &self,
        endpoint: &str,
        input: &Value,
        opts: &CallOptions,
        attempts: &mut Attempts,
        at_ms: i64,
    ) -> Result<Response, Error> {
        let Some(g) = crate::spend::guard() else {
            return self
                .call_unguarded(endpoint, input, opts, attempts, at_ms, &mut false)
                .await;
        };
        if crate::spend::FOLLOW_UPS.contains(&endpoint) {
            return self
                .follow_up(g, endpoint, input, opts, attempts, at_ms)
                .await;
        }
        let ceiling = opts
            .max_cost_usd
            .filter(|c| c.is_finite() && *c >= 0.)
            .unwrap_or(crate::spend::DEFAULT_CEILING_USD);
        let own_key = crate::sources::kind_of(endpoint).is_some_and(|k| {
            crate::sources::source_ready(&opts.workspace_id, Some(k))
                && self.token_for(&opts.workspace_id).is_none()
        });
        let hold = g
            .hold(crate::spend::Ask {
                company: opts.workspace_id.clone(),
                what: endpoint.to_owned(),
                ceiling_usd: ceiling,
                own_key,
                spend_as: opts.spend_as.clone().or_else(crate::spend::spend_as),
                can_shrink: true,
                parent: opts
                    .parent
                    .clone()
                    .or_else(|| crate::spend::parent_for(&opts.workspace_id)),
            })
            .await
            .map_err(Error)?;
        let mut capped = opts.clone();
        capped.max_cost_usd = Some(hold.ceiling_usd);
        let hold = hold.id;
        let mut went_out = false;
        let r = self
            .call_unguarded(endpoint, input, &capped, attempts, at_ms, &mut went_out)
            .await;
        match &r {
            Ok(x) => {
                g.settle(&hold, x.cost_usd.max(0.), x.served_by.as_deref())
                    .await
            }
            // Refused before anything went out (no key, mock without an answer, no connection): nothing spent.
            Err(_) if !went_out => g.release(&hold).await,
            // It may have gone out: the hold stays (it may have been charged).
            Err(_) => {}
        }
        r.map(|mut x| {
            x.metered = true;
            x
        })
    }
    /// A read of work already bought ([`crate::spend::FOLLOW_UPS`]): sent whatever is left to spend; what it cost, if
    /// anything, is recorded after.
    async fn follow_up(
        &self,
        g: std::sync::Arc<dyn crate::spend::Guard>,
        endpoint: &str,
        input: &Value,
        opts: &CallOptions,
        attempts: &mut Attempts,
        at_ms: i64,
    ) -> Result<Response, Error> {
        let mut x = self
            .call_unguarded(endpoint, input, opts, attempts, at_ms, &mut false)
            .await?;
        if x.cost_usd > 0. {
            g.record(
                crate::spend::Ask {
                    company: opts.workspace_id.clone(),
                    what: endpoint.to_owned(),
                    ceiling_usd: x.cost_usd,
                    own_key: false,
                    spend_as: opts.spend_as.clone().or_else(crate::spend::spend_as),
                    can_shrink: false,
                    parent: opts
                        .parent
                        .clone()
                        .or_else(|| crate::spend::parent_for(&opts.workspace_id)),
                },
                x.cost_usd,
            )
            .await;
        }
        x.metered = true;
        Ok(x)
    }
    async fn call_unguarded(
        &self,
        endpoint: &str,
        input: &Value,
        opts: &CallOptions,
        attempts: &mut Attempts,
        at_ms: i64,
        went_out: &mut bool,
    ) -> Result<Response, Error> {
        let r = if self.mode == Mode::Mock {
            self.mocks
                .get(endpoint)
                .cloned()
                .ok_or_else(|| Error(format!("No mock response configured for {endpoint}")))?
        } else {
            // Pages, web search, rankings or AI answers from another source the company picked (sources.rs), on its
            // own key, answered in treg's shape.
            *went_out = crate::sources::kind_of(endpoint).is_some();
            if let Some(alt) =
                crate::sources::via_own_source(&opts.workspace_id, endpoint, input).await?
            {
                let r = Response {
                    status: alt.status,
                    body: alt.body,
                    cost_usd: alt.cost_usd,
                    call_id: None,
                    treg_error: false,
                    pending: false,
                    served_by: Some(alt.served_by),
                    metered: false,
                };
                r.record_own_source(endpoint, &opts.workspace_id, attempts, at_ms);
                return Ok(r);
            }
            let token = self
                .token_now(&opts.workspace_id)
                .await
                .ok_or_else(|| Error(NEED_DATA_KEY.into()))?;
            let mut url = reqwest::Url::parse(&format!("{}/call/{endpoint}", self.base))
                .map_err(|e| Error(e.to_string()))?;
            {
                let mut qs = url.query_pairs_mut();
                for (k, v) in &opts.query {
                    if opts.method != Method::GET || input.get(k).is_none_or(Value::is_null) {
                        qs.append_pair(k, v);
                    }
                }
                if opts.method == Method::GET
                    && let Some(obj) = input.as_object()
                {
                    for (k, v) in obj {
                        if !v.is_null() {
                            qs.append_pair(k, &js_string(v));
                        }
                    }
                }
            }
            let mut req = self
                .http
                .request(opts.method.clone(), url)
                .header("X-Treg-Token", token)
                .header("X-Treg-Meta", format!("customer={}", opts.workspace_id))
                .header("Idempotency-Key", &opts.idempotency_key)
                .timeout(opts.timeout);
            for (name, value) in [
                (
                    "X-Treg-Route-Max-Cost",
                    opts.max_cost_usd.map(|v| v.to_string()),
                ),
                (
                    "X-Treg-Route-Strict-Filters",
                    opts.strict.then(|| "1".into()),
                ),
                (
                    "X-Treg-Route-Prefer",
                    (!opts.prefer.is_empty()).then(|| opts.prefer.join(",")),
                ),
                (
                    "X-Treg-Route-Exclude",
                    (!opts.exclude.is_empty()).then(|| opts.exclude.join(",")),
                ),
                (
                    "X-Treg-Route-Waterfall",
                    (!opts.waterfall).then(|| "0".into()),
                ),
            ] {
                if let Some(value) = value {
                    req = req.header(name, value);
                }
            }
            if opts.method != Method::GET {
                req = req.json(input);
            }
            let res = self
                .send_counted(
                    req,
                    |r| r.record(endpoint, &opts.workspace_id, attempts, at_ms),
                    went_out,
                )
                .await?;
            Response::read(res).await?
        };
        r.record(endpoint, &opts.workspace_id, attempts, at_ms);
        Ok(r)
    }
    /// Free catalog read replacing treg.ts:59-64; no token-file fallback. On the company's key (the one saved key
    /// when no company is given).
    pub async fn catalog(&self, company: &str, endpoint: &str) -> Result<Option<Value>, Error> {
        let Some(token) = self
            .free_read_token(company)
            .filter(|_| self.mode != Mode::Mock)
        else {
            return Ok(None);
        };
        let r = self
            .send(
                self.http
                    .get(format!(
                        "{}/catalog/endpoints/{endpoint}",
                        self.base.trim_end_matches('/')
                    ))
                    .header("X-Treg-Token", token)
                    .timeout(Duration::from_secs(6)),
            )
            .await;
        match r {
            Ok(r) if r.status().is_success() => Ok(r.json().await.ok()),
            _ => Ok(None),
        }
    }
    /// Balance lookup replacing treg.ts:46-54.
    pub async fn balance_usd(&self) -> Option<f64> {
        if self.mode == Mode::Mock || !self.any_key() {
            return None;
        }
        let get = |path: String| {
            self.http
                .get(format!("{}{path}", self.base.trim_end_matches('/')))
                .header("X-Treg-Token", self.free_read_token("").unwrap_or_default())
                .timeout(Duration::from_secs(5))
        };
        let me = self.send(get("/auth/me".into())).await.ok()?;
        if !me.status().is_success() {
            return None;
        }
        let me: Value = me.json().await.ok()?;
        let org = me.get("org_id")?;
        let r = self
            .send(get(format!("/orgs/{}/balance?limit=1", js_string(org))))
            .await
            .ok()?;
        if !r.status().is_success() {
            return None;
        }
        let b: Value = r.json().await.ok()?;
        Some(b.get("balance_micro")?.as_f64()? / 1e6)
    }
}
fn header(h: &HeaderMap, k: &str) -> Option<String> {
    h.get(k)?.to_str().ok().map(str::to_owned)
}
pub(crate) fn js_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Object(_) => "[object Object]".into(),
        Value::Array(a) => a
            .iter()
            .map(|x| {
                if x.is_null() {
                    String::new()
                } else {
                    js_string(x)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        _ => v.to_string(),
    }
}
/// Call configuration replacing treg.ts:17-28.
#[derive(Clone)]
pub struct CallOptions {
    pub method: Method,
    pub workspace_id: String,
    pub idempotency_key: String,
    pub max_cost_usd: Option<f64>,
    pub strict: bool,
    pub query: BTreeMap<String, String>,
    pub prefer: Vec<String>,
    pub exclude: Vec<String>,
    pub waterfall: bool,
    pub timeout: Duration,
    /// The agent and price-list action the spend is recorded under (see [`crate::spend::Ask::spend_as`]).
    pub spend_as: Option<(String, String)>,
    /// The operation hold (a ledger id) this request belongs to, else the one in scope ([`crate::spend::under`]).
    pub parent: Option<String>,
}
impl CallOptions {
    pub fn new(workspace_id: impl Into<String>, idempotency_key: impl Into<String>) -> Self {
        Self {
            method: Method::POST,
            workspace_id: workspace_id.into(),
            idempotency_key: idempotency_key.into(),
            max_cost_usd: None,
            strict: false,
            query: BTreeMap::new(),
            prefer: vec![],
            exclude: vec![],
            waterfall: true,
            timeout: Duration::from_secs(60),
            spend_as: None,
            parent: None,
        }
    }
}
/// Wire response replacing treg.ts:8-15.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Response {
    pub status: u16,
    pub body: Value,
    pub cost_usd: f64,
    pub call_id: Option<String>,
    pub treg_error: bool,
    pub pending: bool,
    #[serde(skip)]
    pub served_by: Option<String>,
    /// The spending guard held and settled this call's cost (so callers don't record it again).
    #[serde(skip)]
    pub metered: bool,
}
impl Response {
    async fn read(res: reqwest::Response) -> Result<Self, Error> {
        let status = res.status().as_u16();
        let headers = res.headers().clone();
        let text = res.text().await?;
        let body = if text.is_empty() {
            Value::Null
        } else {
            serde_json::from_str(&text).unwrap_or_else(|_| json!({"text":text}))
        };
        Ok(Self {
            status,
            body,
            cost_usd: header(&headers, "X-Treg-Cost-Micro")
                .and_then(|s| s.parse::<f64>().ok())
                .unwrap_or(0.)
                / 1e6,
            call_id: header(&headers, "X-Treg-Call-Id"),
            treg_error: header(&headers, "X-Treg-Error").as_deref() == Some("1"),
            pending: status == 202,
            served_by: header(&headers, "X-Treg-Served-By"),
            metered: false,
        })
    }

    /// A picked source's answer on the run's charge: who served it, what, and its cost (the app's tregCall).
    fn record_own_source(&self, endpoint: &str, company: &str, attempts: &mut Attempts, at: i64) {
        let outcome = if self.status >= 400 {
            Outcome::Error
        } else if count_rows(&self.body) == Some(0.) {
            Outcome::Nothing
        } else {
            Outcome::Answered
        };
        attempts.note(
            Attempt {
                provider: attempt_name(self.served_by.as_deref().unwrap_or("")),
                what: what_of(endpoint),
                outcome,
                usd: self.cost_usd,
                rows: None,
                reason: None,
            },
            Some(company),
            at,
        );
    }
    fn record(&self, endpoint: &str, company: &str, attempts: &mut Attempts, at: i64) {
        let rows = count_rows(&self.body);
        let what = what_of(endpoint);
        let mut note = |provider: String, outcome: Outcome, usd: f64, reason: Option<String>| {
            attempts.note(
                Attempt {
                    provider: attempt_name(&provider),
                    what: what.clone(),
                    outcome,
                    usd,
                    rows: if outcome == Outcome::Answered {
                        rows.filter(|n| *n != 0.)
                    } else {
                        None
                    },
                    reason,
                },
                Some(company),
                at,
            )
        };
        if let Some(tried) = self
            .body
            .pointer("/_treg/tried")
            .and_then(Value::as_array)
            .filter(|v| !v.is_empty())
        {
            for t in tried {
                let outcome = match t["outcome"].as_str() {
                    Some("hit") => Outcome::Answered,
                    Some("miss") => Outcome::Nothing,
                    _ if matches!(t["status"].as_u64(), Some(429 | 503)) => Outcome::Refused,
                    _ => Outcome::Error,
                };
                let provider = t
                    .get("provider")
                    .filter(|v| !v.is_null())
                    .map(js_string)
                    .unwrap_or_else(|| {
                        t["endpoint_id"]
                            .as_str()
                            .unwrap_or("")
                            .split('.')
                            .next()
                            .unwrap_or("")
                            .into()
                    });
                let usd = t["charged_micro"]
                    .as_f64()
                    .or_else(|| t["charged_micro"].as_str().and_then(|s| s.parse().ok()))
                    .unwrap_or(0.)
                    / 1e6;
                note(provider, outcome, usd, None);
            }
        } else {
            let own = self
                .body
                .get("error")
                .filter(|v| v.is_object() && self.status < 300);
            let msg = own.and_then(|v| v["message"].as_str()).unwrap_or("");
            let refused = matches!(self.status, 429 | 503)
                || ["limit", "capacity", "quota", "rate"]
                    .iter()
                    .any(|s| msg.to_lowercase().contains(s));
            let slug = self
                .body
                .pointer("/detail/provider")
                .map(js_string)
                .unwrap_or_else(|| {
                    if endpoint.starts_with("treg.") {
                        self.served_by
                            .as_deref()
                            .unwrap_or("routed")
                            .split('.')
                            .next()
                            .filter(|s| !s.is_empty())
                            .unwrap_or("routed")
                            .into()
                    } else {
                        endpoint.split('.').next().unwrap_or("").into()
                    }
                });
            let outcome = if refused {
                Outcome::Refused
            } else if self.status < 300 && !truthy(&self.body["error"]) {
                if rows == Some(0.) {
                    Outcome::Nothing
                } else {
                    Outcome::Answered
                }
            } else {
                Outcome::Error
            };
            let reason = refused.then(|| {
                self.body
                    .pointer("/detail/error")
                    .map(js_string)
                    .unwrap_or_else(|| msg.into())
                    .replace('_', " ")
                    .chars()
                    .take(80)
                    .collect()
            });
            note(slug, outcome, self.cost_usd, reason);
        }
    }
    /// Engine result mapping replacing treg.ts:135-150.
    pub fn into_result(&self, pick: impl FnOnce(&Value) -> Option<Value>) -> Value {
        let mut base = json!({"costUsd":self.cost_usd,"raw":self.body});
        if let Some(id) = &self.call_id {
            base["tregCallId"] = json!(id);
        }
        if let Some(p) = self.body.pointer("/_treg/served_by") {
            base["provider"] = p.clone();
        }
        let error = if self.treg_error {
            Some((
                false,
                format!(
                    "Treg refused: {}",
                    self.body
                        .get("error")
                        .filter(|v| !v.is_null())
                        .map(js_string)
                        .unwrap_or_else(|| self.status.to_string())
                ),
            ))
        } else if self.pending {
            Some((true, "Pending async result, retry".into()))
        } else if self.status == 429 || self.status >= 500 {
            Some((true, format!("Provider error {}", self.status)))
        } else if self.status == 402 {
            Some((false, "Over the per-row cost ceiling".into()))
        } else if self.status >= 400 {
            Some((false, format!("Bad request {}", self.status)))
        } else {
            None
        };
        if let Some((retry, msg)) = error {
            base["kind"] = json!("error");
            base["retryable"] = json!(retry);
            base["message"] = json!(msg);
        } else {
            let payload = if self.body.get("_treg").is_some() && self.body.get("output").is_some() {
                &self.body["output"]
            } else {
                &self.body
            };
            if let Some(data) =
                pick(payload).filter(|d| !d.is_null() && !d.as_array().is_some_and(Vec::is_empty))
            {
                base["kind"] = json!("hit");
                base["data"] = data;
            } else {
                base["kind"] = json!("miss");
            }
        }
        base
    }
}
fn truthy(v: &Value) -> bool {
    !v.is_null() && v != false && v != 0 && v != ""
}
fn count_rows(b: &Value) -> Option<f64> {
    if let Some(n) = b.pointer("/output/count").and_then(Value::as_f64) {
        return Some(n);
    }
    for p in [
        "/output/keywords",
        "/output/rows",
        "/output/results",
        "/output/items",
        "/result/data",
        "/results",
        "/data",
        "/items",
    ] {
        if let Some(a) = b.pointer(p).and_then(Value::as_array) {
            return Some(a.len() as f64);
        }
    }
    None
}
