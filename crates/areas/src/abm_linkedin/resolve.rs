//! Each target account → its LinkedIn organization URN, so campaigns can target it by company (Node `resolve.ts`).
//! 1. Our data backend: domain → LinkedIn page → the page's numeric company id (cost key `abm.linkedin_resolve` per
//!    account, held first, settled at the real cost when found, refunded on a miss).
//! 2. LinkedIn confirms it (adTargetingEntities by URN).
//! 3. Not found → LinkedIn's own typeahead by name; an exact match is taken, anything else waits for a person.
//!    Without a LinkedIn connection the URN is kept as "unconfirmed" and confirmed later.

use super::Li;
use super::connection::is_org_urn;
use super::util::{Fail, R, cut, enc, encode_uri_component, js_str, now_iso, rli, s_or, urn_list};
use gtm_engine::ledger::{self, Reserve};
use serde_json::{Value, json};
use sqlx::Row;
use std::collections::HashMap;

pub fn facet(name: &str) -> Option<&'static str> {
    match name {
        "employers" => Some("urn:li:adTargetingFacet:employers"),
        "titles" => Some("urn:li:adTargetingFacet:titles"),
        "locations" => Some("urn:li:adTargetingFacet:locations"),
        _ => None,
    }
}

/// Company-name match: lower-case, legal suffixes dropped, letters and digits only.
pub fn norm(s: &str) -> String {
    static RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"\b(inc|llc|ltd|limited|gmbh|corp|corporation|co|plc|sa|bv|ag)\b\.?")
            .expect("re")
    });
    RE.replace_all(&s.to_lowercase(), "")
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        .collect()
}

fn locale() -> String {
    rli(&json!({ "language": "en", "country": "US" }))
}

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct ResolveResult {
    pub checked: i64,
    pub found: i64,
    pub unconfirmed: i64,
    #[serde(rename = "notFound")]
    pub not_found: i64,
    /// The wallet ran out part way (the rest wait). The ledger here never refuses a hold, so this stays false.
    #[serde(rename = "outOfCredits")]
    pub out_of_credits: bool,
    /// Accounts still to look up: one press checks up to 200.
    pub left: i64,
}

impl Li {
    /// LinkedIn's typeahead for one facet (employers, titles, locations): [{ urn, name }].
    pub async fn typeahead(
        &self,
        company: &str,
        facet_name: &str,
        query: &str,
    ) -> R<Vec<(String, String)>> {
        let Some(f) = facet(facet_name) else {
            return Err(Fail::abm(400, "Pick companies, titles or locations"));
        };
        let text = cut(query.trim(), 80);
        if text.encode_utf16().count() < 2 {
            return Ok(vec![]);
        }
        let q = format!(
            "q=typeahead&queryVersion=QUERY_USES_URNS&facet={}&query={}&locale={}",
            enc(f),
            encode_uri_component(&text),
            locale()
        );
        let r = self.get(company, "/adTargetingEntities", &q).await?;
        Ok(r.body["elements"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter(|e| super::util::truthy(&e["urn"]) && super::util::truthy(&e["name"]))
            .take(10)
            .map(|e| (js_str(&e["urn"]), js_str(&e["name"])))
            .collect())
    }

    /// LinkedIn's names for URNs it knows (missing = LinkedIn doesn't know it).
    async fn confirm(&self, company: &str, urns: &[String]) -> R<HashMap<String, String>> {
        let mut out = HashMap::new();
        for chunk in urns.chunks(50) {
            let q = format!(
                "q=urns&queryVersion=QUERY_USES_URNS&urns={}&locale={}",
                urn_list(chunk),
                locale()
            );
            let r = self.get(company, "/adTargetingEntities", &q).await?;
            for e in r.body["elements"].as_array().cloned().unwrap_or_default() {
                if super::util::truthy(&e["urn"]) {
                    out.insert(js_str(&e["urn"]), s_or(&e["name"], ""));
                }
            }
        }
        Ok(out)
    }

    async fn gateway(
        &self,
        company: &str,
        endpoint: &str,
        input: Value,
        key: String,
        max: f64,
        get: bool,
    ) -> Option<gtm_providers::Response> {
        let p = self.providers.as_ref()?;
        let mut o = gtm_providers::CallOptions::new(company, key);
        o.max_cost_usd = Some(max);
        if get {
            o.method = reqwest::Method::GET;
        }
        let mut attempts = gtm_providers::Attempts::default();
        p.call(endpoint, &input, &o, &mut attempts, super::util::now_ms())
            .await
            .ok()
    }

    /// Domain → organization URN through our data backend: (urn, name, usd). None urn on a miss.
    async fn lookup(&self, company: &str, domain: &str) -> (Option<String>, String, f64) {
        let mut usd = 0.0;
        let Some(page) = self
            .gateway(
                company,
                "blitzapi.companies.domain-to-linkedin",
                json!({ "domain": domain }),
                format!("abm-li:{domain}"),
                0.002,
                false,
            )
            .await
        else {
            return (None, String::new(), usd);
        };
        usd += page.cost_usd;
        if page.status >= 400 || page.treg_error {
            return (None, String::new(), usd);
        }
        let b = &page.body;
        let url = if !b["company_linkedin_url"].is_null() {
            js_str(&b["company_linkedin_url"])
        } else {
            s_or(&b["output"]["company_linkedin_url"], "")
        };
        static SLUG: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
            regex::Regex::new(r"(?i)linkedin\.com/company/([^/?#]+)").expect("re")
        });
        let slug = SLUG.captures(&url).map(|c| c[1].to_owned());
        let Some(slug) = slug else {
            return (None, String::new(), usd);
        };
        let decoded =
            url::form_urlencoded::parse(format!("x={}", slug.replace('+', "%2B")).as_bytes())
                .next()
                .map(|(_, v)| v.into_owned())
                .unwrap_or(slug.clone());
        let page_name = s_or(&b["company_name"], "");
        let Some(prof) = self
            .gateway(
                company,
                "fetchinio.linkedin.company.profile",
                json!({ "companyUrlOrUrn": decoded }),
                format!("abm-li-co:{slug}"),
                0.003,
                true,
            )
            .await
        else {
            return (None, page_name, usd);
        };
        usd += prof.cost_usd;
        let pb = &prof.body;
        let raw = if !pb["companyId"].is_null() {
            js_str(&pb["companyId"])
        } else {
            s_or(&pb["id"], "")
        };
        let digits: String = raw
            .chars()
            .rev()
            .take_while(char::is_ascii_digit)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let name = if !pb["name"].is_null() {
            js_str(&pb["name"])
        } else {
            page_name
        };
        let urn = (prof.status < 400 && !digits.is_empty())
            .then(|| format!("urn:li:organization:{digits}"));
        (urn, name, usd)
    }

    async fn mark(&self, id: &str, urn: Option<&str>, name: &str, status: &str) -> R<()> {
        let n = cut(name, 200);
        sqlx::query("update abm_accounts set li_org_urn = $2, li_org_name = $3, li_status = $4, li_checked_at = $5::timestamptz where id = $1")
            .bind(id)
            .bind(urn)
            .bind(if n.is_empty() { None } else { Some(n) })
            .bind(status)
            .bind(now_iso())
            .execute(&self.db)
            .await?;
        Ok(())
    }

    /// Find accounts' LinkedIn organizations. By default only accounts never checked (or found before LinkedIn was
    /// connected); `force` rechecks "not found" ones too. Picked-by-hand accounts are never touched.
    pub async fn resolve_accounts(
        &self,
        company: &str,
        user: &str,
        ids: Option<Vec<String>>,
        force: bool,
    ) -> R<ResolveResult> {
        let li_on = self
            .row(company)
            .await?
            .is_some_and(|r| r.status == "active");
        let rows = sqlx::query(
            "select id, domain, name, li_org_urn, li_status from abm_accounts where company_id = $1 and excluded is distinct from 'removed'
              and ($2::text[] is null or id = any($2)) and (li_status is null or li_status = 'unconfirmed' or ($3 and li_status = 'not_found'))
              order by tier, score desc limit 200",
        )
        .bind(company)
        .bind(ids.as_ref().filter(|v| !v.is_empty()))
        .bind(force)
        .fetch_all(&self.db)
        .await?;
        let mut res = ResolveResult::default();
        if rows.len() == 200 {
            let all: i64 = sqlx::query_scalar(
                "select count(*) from abm_accounts where company_id = $1 and excluded is distinct from 'removed'
                  and ($2::text[] is null or id = any($2)) and (li_status is null or li_status = 'unconfirmed' or ($3 and li_status = 'not_found'))",
            )
            .bind(company)
            .bind(ids.as_ref().filter(|v| !v.is_empty()))
            .bind(force)
            .fetch_one(&self.db)
            .await?;
            res.left = all - 200;
        }
        // (id, urn, name, account name)
        let mut pending: Vec<(String, String, String, String)> = vec![];
        for a in &rows {
            let id: String = a.get("id");
            let domain: String = a.get("domain");
            let acc_name: String = a.get("name");
            let urn: Option<String> = a.get("li_org_urn");
            let status: Option<String> = a.get("li_status");
            if status.as_deref() == Some("unconfirmed")
                && urn.as_deref().is_some_and(|u| !u.is_empty())
            {
                pending.push((id, urn.unwrap_or_default(), String::new(), acc_name));
                continue;
            }
            let hold = ledger::reserve(
                &self.db,
                Reserve {
                    company,
                    user,
                    agent: "abm",
                    action_key: "abm.linkedin_resolve",
                    units: 1.,
                    reference: &format!("li:{id}"),
                    credits: None,
                    why: "",
                },
                self.credits,
            )
            .await
            .map_err(|e| Fail::Other(e.to_string()))?;
            let (found, name, usd) = self.lookup(company, &domain).await;
            let hid = hold.id.to_string();
            if found.is_some() {
                let _ = ledger::settle(&self.db, &hid, usd, None, None, None, self.credits).await;
            } else {
                let _ = ledger::refund(&self.db, &hid).await;
            }
            res.checked += 1;
            if let Some(u) = found {
                pending.push((id, u, name, acc_name));
            } else if li_on {
                pending.push((id, String::new(), String::new(), acc_name));
            } else {
                self.mark(&id, None, "", "not_found").await?;
                res.not_found += 1;
            }
        }
        if pending.is_empty() {
            return Ok(res);
        }
        if !li_on {
            for (id, urn, name, _) in &pending {
                self.mark(id, Some(urn), name, "unconfirmed").await?;
                res.unconfirmed += 1;
            }
            return Ok(res);
        }
        let mut urns: Vec<String> = vec![];
        for p in &pending {
            if !p.1.is_empty() && !urns.contains(&p.1) {
                urns.push(p.1.clone());
            }
        }
        let known = self.confirm(company, &urns).await?;
        for (id, urn, name, acc_name) in &pending {
            if !urn.is_empty()
                && let Some(n) = known.get(urn)
            {
                self.mark(id, Some(urn), if n.is_empty() { name } else { n }, "found")
                    .await?;
                res.found += 1;
                continue;
            }
            let hits = self
                .typeahead(company, "employers", acc_name)
                .await
                .unwrap_or_default();
            let exact: Vec<&(String, String)> = hits
                .iter()
                .filter(|h| is_org_urn(&h.0) && norm(&h.1) == norm(acc_name))
                .collect();
            if exact.len() == 1 {
                self.mark(id, Some(&exact[0].0), &exact[0].1, "found")
                    .await?;
                res.found += 1;
            } else {
                self.mark(id, None, "", "not_found").await?;
                res.not_found += 1;
            }
        }
        Ok(res)
    }

    /// "Find on LinkedIn": the person picked the right company from the typeahead.
    pub async fn pick_org(&self, company: &str, account: &str, urn: &str, name: &str) -> R<()> {
        if !is_org_urn(urn) {
            return Err(Fail::abm(400, "Pick a company from the list"));
        }
        let r = sqlx::query("update abm_accounts set li_org_urn = $3, li_org_name = $4, li_status = 'picked', li_checked_at = $5::timestamptz where id = $1 and company_id = $2 and excluded is distinct from 'removed' returning id")
            .bind(account)
            .bind(company)
            .bind(urn)
            .bind(cut(name, 200))
            .bind(now_iso())
            .fetch_optional(&self.db)
            .await?;
        if r.is_none() {
            return Err(Fail::abm(404, "Not found"));
        }
        Ok(())
    }

    /// Every target account with where it stands on LinkedIn.
    pub async fn linkedin_accounts(&self, company: &str) -> R<Vec<Value>> {
        let rows: Vec<Value> = sqlx::query_scalar(
            "select json_build_object('id', id, 'name', name, 'domain', domain, 'tier', tier, 'li_org_urn', li_org_urn, 'li_org_name', li_org_name,
                    'li_status', li_status, 'excluded', excluded)
               from abm_accounts where company_id = $1 and excluded is distinct from 'removed' order by tier, score desc, name",
        )
        .bind(company)
        .fetch_all(&self.db)
        .await?;
        Ok(rows)
    }
}
