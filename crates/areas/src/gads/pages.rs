//! Pages for ad groups (Node `pipeline/ads/push.ts`, "create multiple landing pages just by chatting with the ads
//! agent"): one agreed structure every ad group's page is built from, the person's yes on each page, publishing the
//! approved drafts, and one change made on every draft.

use super::{Gads, Plan};
use crate::toolkit::js;
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;

static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("re"));

impl Gads {
    /// Saves the one structure every ad group's page is built from (Node `setPageLook`).
    pub async fn set_page_look(
        &self,
        company: &str,
        id: &str,
        look: &Value,
    ) -> Result<Plan, String> {
        let template = look["template"].as_str().unwrap_or("");
        if !gtm_lp_render::lp::template_keys().contains(&template) {
            return Err("Pick a layout".into());
        }
        let (mut p, _) = self.load_plan(company, id).await?;
        let drop: Vec<String> = look["drop"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .map(js::string)
            .filter(|k| k != "hero")
            .take(12)
            .collect();
        let button = if look["button"].is_null() {
            String::new()
        } else {
            js::string(&look["button"])
        };
        let button = js::slice(js::trim(&WS.replace_all(&button, " ")), 40);
        p.extra.insert(
            "pageLook".into(),
            json!({ "template": template, "drop": drop, "button": button,
                "headline": if look["headline"] == "promise" { "promise" } else { "keyword" } }),
        );
        self.store_plan(id, &p).await?;
        Ok(p)
    }

    /// The person's yes (or no) on ad groups' pages: only approved pages get published (Node `approvePages`).
    pub async fn approve_pages(
        &self,
        company: &str,
        id: &str,
        names: &[String],
        on: bool,
    ) -> Result<Plan, String> {
        let (mut p, _) = self.load_plan(company, id).await?;
        if let Some(pages) = p.pages.as_mut() {
            for n in names {
                if let Some(x) = pages.get_mut(n).and_then(Value::as_object_mut) {
                    x.insert("approved".into(), json!(on));
                }
            }
        }
        self.store_plan(id, &p).await?;
        Ok(p)
    }

    /// Publishes the approved drafts and reads back each address (Node `publishApproved`): `{ result, failed }`.
    pub async fn publish_approved(&self, company: &str, id: &str) -> Result<Value, String> {
        let (p, _) = self.load_plan(company, id).await?;
        let mut failed = vec![];
        for (name, x) in p.pages.iter().flatten() {
            if x["approved"] == true
                && x["status"] != "live"
                && let Err(e) = self.pages.publish(company, &js::tpl(&x["id"])).await
            {
                failed.push(json!({ "group": name, "error": if e.is_empty() { "Couldn't publish".to_owned() } else { e } }));
            }
        }
        let result = self.refresh_pages(company, id).await?;
        Ok(json!({ "result": result.json(), "failed": failed }))
    }

    /// One change on every draft page (or only the named groups'), each rewritten by the company's AI (Node
    /// `changeAll`): `{ started, failed }`.
    pub async fn change_all(
        &self,
        company: &str,
        user: &str,
        id: &str,
        instruction: &str,
        only: &[String],
    ) -> Result<Value, String> {
        let text = js::slice(js::trim(instruction), 600);
        if text.encode_utf16().count() < 3 {
            return Err("Say what to change".into());
        }
        let (p, _) = self.load_plan(company, id).await?;
        let (mut started, mut failed) = (0, Vec::<String>::new());
        for (name, x) in p.pages.iter().flatten() {
            if x["status"] != "live" && (only.is_empty() || only.contains(name)) {
                match self
                    .pages
                    .change(company, user, &js::tpl(&x["id"]), &text)
                    .await
                {
                    Ok(()) => started += 1,
                    Err(_) => failed.push(name.clone()),
                }
            }
        }
        Ok(json!({ "started": started, "failed": failed }))
    }
}
