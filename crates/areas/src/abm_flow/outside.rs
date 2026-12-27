//! What the ABM flow worker reaches outside for (Node's `deps` in `fits.ts` and `research.ts`): company search and
//! facts, the fit judge, the research report, the company's AI for the angle, and the credit ledger. `Live` is the
//! real thing (the data gateway when live, the deterministic stand-ins on mock data); tests pass their own.
use crate::write::BoxFut;
use serde_json::{Value, json};
use sqlx::PgPool;

pub trait Outside: Send + Sync {
    /// Who you sell to (`outbound_settings.icp`).
    fn icp<'a>(&'a self, company: &'a str) -> BoxFut<'a, Value>;
    /// The ICPs the plan covers (`{ id, name, fields }`, the app's `planIcps`). By default the one ICP of [`Self::icp`].
    fn icps<'a>(&'a self, company: &'a str, _doc: &'a Value) -> BoxFut<'a, Vec<Value>> {
        Box::pin(async move {
            let i = self.icp(company).await;
            if i.is_object() {
                vec![json!({ "id": "icp", "name": "ICP", "fields": i })]
            } else {
                vec![]
            }
        })
    }
    /// The offer for an account's research angle: its ICPs' first offer, else the company's first offering (the app's
    /// `accountIcps` + `brainOf`). By default the offer of [`Self::icp`].
    fn account_offer<'a>(
        &'a self,
        company: &'a str,
        _doc: &'a Value,
        _a: &'a Value,
    ) -> BoxFut<'a, Option<String>> {
        Box::pin(async move {
            self.icp(company).await["offer"]
                .as_str()
                .filter(|o| !o.is_empty())
                .map(str::to_owned)
        })
    }
    /// Companies matching the ICP (25 at most) and what the search cost us.
    fn search<'a>(
        &'a self,
        company: &'a str,
        icp: &'a Value,
    ) -> BoxFut<'a, Result<(Vec<Value>, f64), String>>;
    /// Size, industry and what they do, when the search row lacks them.
    fn facts<'a>(&'a self, company: &'a str, row: Value) -> BoxFut<'a, (Value, f64)>;
    /// The fit judgment: (probability, reason, cost).
    fn judge<'a>(
        &'a self,
        company: &'a str,
        question: &'a str,
        context: Value,
    ) -> BoxFut<'a, Result<(f64, String, f64), String>>;
    fn charge<'a>(&'a self, company: &'a str, usd: f64, op: &'a str) -> BoxFut<'a, ()>;
    /// The research report for one account: (report, cost).
    fn report<'a>(
        &'a self,
        company: &'a str,
        name: &'a str,
        domain: &'a str,
        now_ms: f64,
    ) -> BoxFut<'a, Result<(Value, f64), String>>;
    /// The company's AI is set up for writing.
    fn writer_ready<'a>(&'a self, company: &'a str) -> BoxFut<'a, bool>;
    /// One piece of writing; Err(None) when the AI isn't connected, Err(Some(why)) when it failed.
    fn write<'a>(
        &'a self,
        company: &'a str,
        prompt: &'a str,
        context: Value,
    ) -> BoxFut<'a, Result<String, Option<String>>>;
}

/// The real outside: the data gateway (None on mock data), the server's AI, the ledger.
pub struct Live {
    pub db: PgPool,
    pub providers: Option<gtm_providers::Providers>,
}
impl Live {
    pub fn from_env(db: PgPool) -> Self {
        Self {
            db,
            providers: crate::outbound::providers_from_env(),
        }
    }
}

fn ctx_of(v: &Value) -> gtm_ai::judgments::Context {
    v.as_object()
        .into_iter()
        .flatten()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

impl Outside for Live {
    fn icps<'a>(&'a self, company: &'a str, doc: &'a Value) -> BoxFut<'a, Vec<Value>> {
        Box::pin(async move { super::icps::plan_icps(&self.db, company, doc).await })
    }
    fn account_offer<'a>(
        &'a self,
        company: &'a str,
        doc: &'a Value,
        a: &'a Value,
    ) -> BoxFut<'a, Option<String>> {
        Box::pin(async move {
            let rows = super::icps::account_icps(&self.db, company, doc, Some(a)).await;
            match super::icps::first_offer(&rows) {
                Some(o) => Some(o),
                None => crate::abm::pages::brain_of(&self.db, company)
                    .await
                    .offerings
                    .into_iter()
                    .next(),
            }
        })
    }
    fn icp<'a>(&'a self, company: &'a str) -> BoxFut<'a, Value> {
        Box::pin(async move {
            crate::outbound::settings::get_settings(&self.db, company)
                .await
                .map(|s| s["icp"].clone())
                .unwrap_or(Value::Null)
        })
    }
    fn search<'a>(
        &'a self,
        company: &'a str,
        icp: &'a Value,
    ) -> BoxFut<'a, Result<(Vec<Value>, f64), String>> {
        Box::pin(async move {
            let input = json!({ "keywords": icp["industries"], "countries": icp["countries"], "employees_min": icp["employees_min"],
                "employees_max": icp["employees_max"], "limit": 25 });
            let input = Value::Object(
                input
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter(|(_, v)| !v.is_null())
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
            );
            let op =
                gtm_engine::registry::get_operation("company.search").map_err(|e| e.to_string())?;
            let ws = uuid::Uuid::parse_str(company).map_err(|_| "Unknown workspace".to_owned())?;
            let mut o = gtm_engine::data::CallOptions::new(ws);
            o.providers = self.providers.clone();
            o.column_key = Some("_abm_fits".into());
            let r = gtm_engine::data::call_operation(&self.db, &op, &input, &o, chrono::Utc::now())
                .await
                .map_err(|e| e.to_string())?;
            if r.kind == "error" {
                return Err(r.message.clone().unwrap_or_else(|| "Search failed".into()));
            }
            // Sources ignore the limit (one returned 100), so keep the first 25.
            let mut rows = if r.kind == "hit" {
                r.data
                    .as_ref()
                    .and_then(|d| d.as_array().cloned())
                    .unwrap_or_default()
            } else {
                vec![]
            };
            rows.truncate(25);
            let usd = if r.payer == "managed" {
                r.cost_usd
            } else {
                0.0
            };
            Ok((rows, usd))
        })
    }
    fn facts<'a>(&'a self, company: &'a str, row: Value) -> BoxFut<'a, (Value, f64)> {
        Box::pin(async move {
            let Some(p) = &self.providers else {
                return (row, 0.0);
            };
            if super::js::truthy(&row["employees"]) && super::js::truthy(&row["industry"]) {
                return (row, 0.0);
            }
            let domain = super::js::s(&row["domain"]);
            let mut o = gtm_providers::CallOptions::new(company, format!("abm-fit-facts:{domain}"));
            o.max_cost_usd = Some(0.01);
            let mut attempts = gtm_providers::Attempts::default();
            let at = chrono::Utc::now().timestamp_millis();
            let Ok(t) = p
                .call(
                    "treg.companies.enrich",
                    &json!({ "domain": domain }),
                    &o,
                    &mut attempts,
                    at,
                )
                .await
            else {
                return (row, 0.0);
            };
            let out = if t.status < 400 {
                t.body["output"].clone()
            } else {
                Value::Null
            };
            if !super::js::truthy(&out["name"]) {
                return (row, t.cost_usd);
            }
            let c = gtm_engine::live::company(&out);
            let mut r = row;
            if r["employees"].is_null() {
                r["employees"] = c["employees"].clone();
            }
            if !super::js::truthy(&r["industry"]) {
                r["industry"] = c["industry"].clone();
            }
            let about: String = super::js::s(&out["description"])
                .chars()
                .take(400)
                .collect();
            if !out["description"].is_null() && !about.is_empty() {
                r["about"] = json!(about);
            }
            (r, t.cost_usd)
        })
    }
    fn judge<'a>(
        &'a self,
        company: &'a str,
        question: &'a str,
        context: Value,
    ) -> BoxFut<'a, Result<(f64, String, f64), String>> {
        Box::pin(async move {
            gtm_engine::managed::judge(
                self.providers.as_ref(),
                question,
                &ctx_of(&context),
                0.6,
                0.3,
                company,
            )
            .await
            .map(|j| (j.probability, j.reason, j.cost_usd))
            .map_err(|e| e.message)
        })
    }
    fn charge<'a>(&'a self, company: &'a str, usd: f64, op: &'a str) -> BoxFut<'a, ()> {
        Box::pin(async move {
            // Every cost here came from a paid request the spending guard already held and settled (search, facts,
            // judgments, reports): recording it again counted it twice.
            if gtm_engine::spend::metered(self.providers.as_ref()) {
                return;
            }
            if let Err(e) =
                gtm_engine::credits::charge(&self.db, company, usd, op, crate::abm::credits()).await
            {
                eprintln!("abm charge {company} {op} {e}");
            }
        })
    }
    fn report<'a>(
        &'a self,
        company: &'a str,
        name: &'a str,
        domain: &'a str,
        now_ms: f64,
    ) -> BoxFut<'a, Result<(Value, f64), String>> {
        Box::pin(async move {
            let now = chrono::DateTime::from_timestamp_millis(now_ms as i64)
                .unwrap_or_else(chrono::Utc::now);
            gtm_engine::managed::research_report(
                self.providers.as_ref(),
                name,
                domain,
                &json!({ "length": "full" }),
                company,
                now,
            )
            .await
            .map_err(|e| e.message)
        })
    }
    fn writer_ready<'a>(&'a self, company: &'a str) -> BoxFut<'a, bool> {
        Box::pin(async move {
            !crate::outbound::writer_mock()
                || crate::outbound::settings::writer_connected(&self.db, company)
                    .await
                    .unwrap_or(false)
        })
    }
    fn write<'a>(
        &'a self,
        _company: &'a str,
        prompt: &'a str,
        context: Value,
    ) -> BoxFut<'a, Result<String, Option<String>>> {
        Box::pin(async move {
            match crate::outbound::write_or_extract(prompt, None, &context).await {
                Ok(w) => Ok(if w["text"].is_null() {
                    String::new()
                } else {
                    super::js::s(&w["text"])
                }),
                Err(crate::outbound::Error::NotConnected(_)) => Err(None),
                Err(e) => Err(Some(e.to_string())),
            }
        })
    }
}
