//! The ads' pages on the landing-page builder (Node `pipeline/ads/push.ts` `pages`): a draft per ad group, with the
//! agreed structure, kept off Google search; publish, delete, one change, and each page's address.

use super::{BoxFut, PageFns};
use crate::abm_lp::{Lp, make, pages, snapshot};
use serde_json::{Map, Value, json};

pub struct LpPages(pub Lp);

impl PageFns for LpPages {
    fn create<'a>(
        &'a self,
        company: &'a str,
        name: &'a str,
        brief: &'a str,
        look: Option<&'a Value>,
        headline: Option<&'a str>,
    ) -> BoxFut<'a, Result<String, String>> {
        Box::pin(async move {
            let mut b = json!({ "from": "brief", "brief": brief, "name": name, "write": true });
            if let Some(t) = look.and_then(|l| l["template"].as_str()) {
                b["template"] = json!(t);
            }
            let page = pages::create_page(&self.0, company, &b)
                .await
                .map_err(|e| e.to_string())?;
            let id = page["id"].as_str().unwrap_or_default().to_owned();
            // The agreed structure: the sections left out go, the button says what was agreed (every button on the
            // page). The headline is the agreed one (what they searched, or the promise).
            let list = page["sections"].as_array().cloned().unwrap_or_default();
            let sections: Vec<Value> = match look {
                None => list,
                Some(l) => {
                    let drop: Vec<&str> = l["drop"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                        .collect();
                    let button = l["button"].as_str().unwrap_or("");
                    list.into_iter()
                        .enumerate()
                        .filter(|(i, x)| {
                            *i == 0 || !drop.contains(&x["kind"].as_str().unwrap_or(""))
                        })
                        .map(|(_, x)| x)
                        .enumerate()
                        .map(|(i, mut x)| {
                            let mut f: Map<String, Value> =
                                x["f"].as_object().cloned().unwrap_or_default();
                            if !button.is_empty() && f.contains_key("button") {
                                f.insert("button".into(), json!(button));
                            }
                            if let Some(h) = headline.filter(|h| i == 0 && !h.is_empty()) {
                                f.insert("headline".into(), json!(h));
                            }
                            x["f"] = Value::Object(f);
                            x
                        })
                        .collect()
                }
            };
            // An ads page: kept off Google search, so a page per ad group never counts as thin pages against the site.
            let mut seo = page["seo"].as_object().cloned().unwrap_or_default();
            seo.insert("google".into(), json!(false));
            let _ = pages::save_page(
                &self.0,
                company,
                &id,
                &json!({ "sections": sections, "seo": seo }),
            )
            .await;
            Ok(id)
        })
    }
    fn url<'a>(
        &'a self,
        company: &'a str,
        page: &'a str,
    ) -> BoxFut<'a, Result<(String, String), String>> {
        Box::pin(async move {
            let p = pages::get_page(&self.0, company, page)
                .await
                .map_err(|e| e.to_string())?;
            let status = p["status"].as_str().unwrap_or_default().to_owned();
            let snap = if status == "live" {
                snapshot::snapshot_by_id(&self.0, page).await.ok().flatten()
            } else {
                None
            };
            let url = snap.map_or_else(String::new, |s| snapshot::snap_url(&self.0, &s));
            Ok((url, status))
        })
    }
    fn remove<'a>(&'a self, company: &'a str, page: &'a str) -> BoxFut<'a, Result<(), String>> {
        Box::pin(async move {
            pages::delete_page(&self.0, company, page)
                .await
                .map_err(|e| e.to_string())
        })
    }
    fn publish<'a>(&'a self, company: &'a str, page: &'a str) -> BoxFut<'a, Result<(), String>> {
        Box::pin(async move {
            pages::set_live(&self.0, company, page, true)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
    }
    fn change<'a>(
        &'a self,
        company: &'a str,
        _user: &'a str,
        page: &'a str,
        instruction: &'a str,
    ) -> BoxFut<'a, Result<(), String>> {
        Box::pin(async move {
            make::start_change(
                &self.0,
                company,
                page,
                "base",
                &json!({ "instruction": instruction }),
            )
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
        })
    }
}
