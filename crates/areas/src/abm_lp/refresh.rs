//! After a change to a live landing page or the proof library, the served page is rebuilt (edge files, snapshot). Each
//! rebuild is a durable job (Node `pipeline/abm-lp/refresh.ts`, kind `lp_refresh`), so a restart right after an edit
//! can't leave the live page showing the old version: the worker carries it on.
//!
//! Input: `{ companyId, what: "page", pageId, page, prev? }` (one page), `{ companyId, what: "company" }` (proof, brand:
//! every live page) or `{ companyId, what: "domain" }` (a domain just went live: edge + every page).
use super::Lp;
use crate::durable;
use serde_json::{Value, json};

/// Start a rebuild (saved first); it runs on in the background.
pub async fn start_refresh(lp: &Lp, input: Value) {
    let company = input["companyId"].as_str().unwrap_or("").to_owned();
    if let Err(e) = durable::start(
        &lp.db,
        "lp_refresh",
        &company,
        input,
        json!({}),
        None,
        refresh_runner(lp.clone()),
    )
    .await
    {
        eprintln!("lp refresh start {e}");
    }
}

/// The runner the worker registers (a job started here runs the same).
pub fn refresh_runner(lp: Lp) -> durable::Runner {
    durable::runner(move |c: durable::Ctx| {
        let lp = lp.clone();
        async move {
            run(&lp, &c.owner, &c.input).await;
            Ok(None)
        }
    })
}

async fn run(lp: &Lp, company: &str, i: &Value) {
    match i["what"].as_str().unwrap_or("") {
        "page" => {
            if let Err(e) =
                super::edge::sync_page(lp, company, &i["page"], i["prev"].as_str()).await
            {
                eprintln!("lp edge {e}");
            }
            super::pages::recompile(lp, company, i["pageId"].as_str().unwrap_or("")).await;
        }
        "company" => {
            if let Err(e) = super::snapshot::recompile_company(lp, company).await {
                eprintln!("lp recompile {e}");
            }
        }
        "domain" => {
            let live: Vec<Value> = sqlx::query_scalar::<_, Value>(
                "select doc from abm_lp_pages where company_id = $1 and status = 'live'",
            )
            .bind(company)
            .fetch_all(&lp.db)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|mut d| {
                d["status"] = json!("live");
                d
            })
            .collect();
            let _ = super::edge::sync_company(lp, company, &live).await;
            let _ = super::snapshot::recompile_company(lp, company).await;
        }
        _ => {}
    }
}
