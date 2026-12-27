use crate::{Error, Mode, Providers, client::js_string};
use serde_json::{Value, json};
use std::time::Duration;
impl Providers {
    /// Direct own-key Apollo adapter replacing `pipeline/engine/providers/apollo.ts:7-53`.
    /// Base is explicit so tests use loopback and callers choose their configured API origin.
    pub async fn apollo_company_search(
        &self,
        base: &str,
        key: &str,
        input: &Value,
    ) -> Result<Value, Error> {
        if self.mode == Mode::Mock {
            return self.mock_apollo("apollo.company.search");
        }
        let mut body = json!({"page":1,"per_page":input.get("limit").and_then(Value::as_f64).unwrap_or(25.).min(100.)});
        for (src, dst) in [
            ("keywords", "q_organization_keyword_tags"),
            ("countries", "organization_locations"),
        ] {
            if let Some(v) = input.get(src) {
                body[dst] = v.clone();
            }
        }
        if input.get("employees_min").is_some_and(|v| v != 0)
            || input.get("employees_max").is_some_and(|v| v != 0)
        {
            body["organization_num_employees_ranges"] = json!([format!(
                "{},{}",
                input
                    .get("employees_min")
                    .map(js_string)
                    .unwrap_or_else(|| "1".into()),
                input
                    .get("employees_max")
                    .map(js_string)
                    .unwrap_or_else(|| "100000".into())
            )]);
        }
        let (status, raw) = self
            .apollo(base, "/mixed_companies/search", key, &body)
            .await?;
        if status >= 400 {
            return Ok(fail(status, &raw));
        }
        let rows=raw.get("organizations").or_else(||raw.get("accounts")).and_then(Value::as_array).into_iter().flatten().map(|o|{
   let domain=o.get("primary_domain").or_else(||o.get("website_url")).and_then(Value::as_str).unwrap_or("");let domain=domain.strip_prefix("https://").or_else(||domain.strip_prefix("http://")).unwrap_or(domain);let domain=domain.strip_prefix("www.").unwrap_or(domain).split('/').next().unwrap_or("");
   let mut row=json!({"domain":domain,"employees":o["estimated_num_employees"],"country":o["country"],"linkedin_url":o["linkedin_url"]});if let Some(name)=o.get("name"){row["company"]=name.clone();}row
  }).collect::<Vec<_>>();
        Ok(
            json!({"kind":if rows.is_empty(){"miss"}else{"hit"},"data":rows,"raw":raw,"costUsd":0,"provider":"apollo"}),
        )
    }
    /// One decision maker replacing apollo.ts:40-53.
    pub async fn apollo_decision_maker(
        &self,
        base: &str,
        key: &str,
        input: &Value,
    ) -> Result<Value, Error> {
        if self.mode == Mode::Mock {
            return self.mock_apollo("apollo.decision_maker");
        }
        let body = json!({"q_organization_domains_list":[input["domain"]],"person_titles":input.get("titles").cloned().unwrap_or_else(||json!([])),"page":1,"per_page":1});
        let (status, raw) = self
            .apollo(base, "/mixed_people/search", key, &body)
            .await?;
        if status >= 400 {
            return Ok(fail(status, &raw));
        }
        let p = raw
            .get("people")
            .or_else(|| raw.get("contacts"))
            .and_then(Value::as_array)
            .and_then(|a| a.first());
        let mut out = json!({"kind":"miss","costUsd":0,"provider":"apollo","raw":raw});
        if let Some(p) = p {
            let name = p
                .get("name")
                .filter(|v| !v.is_null())
                .cloned()
                .unwrap_or_else(|| {
                    json!(
                        ["first_name", "last_name"]
                            .iter()
                            .filter_map(|k| p[*k].as_str())
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join(" ")
                    )
                });
            let mut data = json!({"name":name});
            for k in ["first_name", "title", "linkedin_url"] {
                if let Some(v) = p.get(k) {
                    data[k] = v.clone();
                }
            }
            out["kind"] = json!("hit");
            out["data"] = data;
        }
        Ok(out)
    }
    async fn apollo(
        &self,
        base: &str,
        path: &str,
        key: &str,
        body: &Value,
    ) -> Result<(u16, Value), Error> {
        let r = self
            .send(
                self.post(&format!("{base}{path}"))
                    .header("x-api-key", key)
                    .header("cache-control", "no-cache")
                    .json(body)
                    .timeout(Duration::from_secs(30)),
            )
            .await?;
        let status = r.status().as_u16();
        Ok((status, r.json().await.unwrap_or_else(|_| json!({}))))
    }
    fn mock_apollo(&self, endpoint: &str) -> Result<Value, Error> {
        self.mock_result(endpoint)
    }
}
fn fail(status: u16, body: &Value) -> Value {
    json!({"kind":"error","costUsd":0,"retryable":status==429 || status>=500,"message":format!("Apollo {status}: {}",body.get("error").filter(|v|!v.is_null()).map(js_string).unwrap_or_else(||"request failed".into())),"provider":"apollo"})
}
