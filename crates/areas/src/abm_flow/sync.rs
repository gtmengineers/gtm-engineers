//! The ABM flow worker for one company (Node `abm-flow/sync.ts` + `plays.ts`): LinkedIn results, approved mail,
//! the plays (go live, one tick of the interpreter), LinkedIn drafts a play asked for, and the connected flags.
//! Then HubSpot (read and the ABM card, every 15 minutes or when asked) and Slack (hand-offs, tells, the rep email)
//! through the company's own connections (`crm.rs`).
//! Accounts that fit (`fits.rs`) and research checks (`research.rs`) run first.
//! Signal plays' readers run before the plays' tick and the two checks after it (`signals.rs`).
//! The blocks' outside work (`blocks.rs`) follows the tick; older plays move onto the canvas first (`older.rs`).

use super::crm::{self, Logs, Memo, Tools};
use super::js::{ensure_arr, iso, time};
use super::linkedin::Flow;
use super::mail::Mail;
use super::run::{go_live, random_ids, run_tick};
use super::store::{SaveError, companies, load, save};
use crate::abm_linkedin::util::{now_ms, truthy};
use crate::abm_linkedin::{Li, R};
use serde_json::json;

pub struct Sync<'a> {
    pub li: &'a Li,
    pub mail: &'a Mail,
    pub store: &'a gtm_files::Store,
    /// The Composio API (COMPOSIO_BASE_URL): HubSpot and Slack go through the company's own connections there.
    pub composio: &'a str,
    /// Search, judge, research and the AI for fits and research checks.
    pub outside: &'a dyn super::outside::Outside,
    /// The signal plays' readers and checks.
    pub signals: &'a dyn super::signals::Io,
    /// The play blocks' outside work: people searches, the AI writing, pages, play emails.
    pub blocks: &'a dyn super::blocks::Blocks,
}

/// One run's options (Node `syncCompany` opts): read HubSpot now rather than every 15 minutes; the run's clock.
#[derive(Default, Clone, Copy)]
pub struct Opts {
    pub hubspot: bool,
    pub now_ms: Option<f64>,
}

const HUBSPOT_EVERY: f64 = 15.0 * 60_000.0;

/// The connection for this tool is active (Node `tools.ts` accountFor ≠ null).
async fn connected(db: &sqlx::PgPool, company: &str, tool: &str) -> bool {
    let s: Option<String> = sqlx::query_scalar(
        "select status from connections where company_id::text = $1 and tool_key = $2",
    )
    .bind(company)
    .bind(tool)
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    s.as_deref() == Some("active")
}

impl Sync<'_> {
    fn flow(&self) -> Flow<'_> {
        Flow {
            li: self.li,
            store: self.store,
        }
    }

    /// Approved mail, then plays going live and one interpreter tick; saved only when something changed.
    async fn tick(&self, company: &str) -> R<()> {
        let db = &self.li.db;
        for _ in 0..3 {
            let (mut doc, version) = load(db, company).await?;
            if version == 0 || !truthy(&doc["setup"]["done"]) {
                return Ok(());
            }
            let sent = self.mail.send_approved(company, &mut doc).await;
            let any_on = doc["plays"]
                .as_array()
                .is_some_and(|p| p.iter().any(|p| truthy(&p["on"])));
            if !sent && !any_on {
                return Ok(());
            }
            let now = now_ms();
            let mut ids = random_ids();
            let mut changed = sent;
            let n = doc["plays"].as_array().map_or(0, Vec::len);
            for i in 0..n {
                let p = &doc["plays"][i];
                if truthy(&p["on"]) && truthy(&p["graph"]) && !truthy(&p["liveAt"]) {
                    go_live(&mut doc, i, false, now, &mut ids);
                    changed = true;
                }
            }
            if run_tick(&mut doc, now, &mut ids) {
                changed = true;
            }
            if !changed {
                return Ok(());
            }
            match save(db, company, &doc, version).await {
                Ok(_) => return Ok(()),
                Err(SaveError::Conflict) => {}
                Err(SaveError::Db(e)) => return Err(e.into()),
            }
        }
        Ok(())
    }

    pub async fn sync_company(&self, company: &str) -> R<()> {
        self.sync_company_with(company, Opts::default()).await
    }

    pub async fn sync_company_with(&self, company: &str, opts: Opts) -> R<()> {
        let db = &self.li.db;
        let now = opts.now_ms.unwrap_or_else(|| now_ms() as f64);
        if let Err(e) = super::fits::find_fits(db, self.outside, company, now).await {
            eprintln!("abm fits {company} {}", e.message());
        }
        if let Err(e) = super::research::run_research(db, self.outside, company, now).await {
            eprintln!("abm research {company} {}", e.message());
        }
        if let Err(e) = self.flow().sync_results(company, false).await {
            eprintln!("abm linkedin results {company} {}", e.message());
        }
        // Once per company: the older account plays move onto the canvas first.
        if let Err(e) = super::older::move_legacy(db, company, now as i64).await {
            eprintln!("abm move plays {company} {}", e.message());
        }
        if let Err(e) = super::signals::collect(db, self.signals, company, now).await {
            eprintln!("abm signals {company} {}", e.message());
        }
        if let Err(e) = self.tick(company).await {
            eprintln!("abm plays {company} {}", e.message());
        }
        if let Err(e) = super::blocks::find_asked_people(db, self.blocks, company, now).await {
            eprintln!("abm play people {company} {}", e.message());
        }
        if let Err(e) = super::signals::check_asks(db, self.signals, company, now).await {
            eprintln!("abm checks {company} {}", e.message());
        }
        if let Err(e) = super::blocks::write_asks(db, self.blocks, company).await {
            eprintln!("abm play writing {company} {}", e.message());
        }
        if let Err(e) = super::blocks::page_asks(db, self.blocks, company).await {
            eprintln!("abm play pages {company} {}", e.message());
        }
        if let Err(e) =
            super::blocks::send_emails(db, self.blocks, self.signals, company, now).await
        {
            eprintln!("abm play emails {company} {}", e.message());
        }
        if let Err(e) = self.flow().push_asked(company).await {
            eprintln!("abm play linkedin {company} {}", e.message());
        }
        // A play asked for a research check: run it now rather than at the next slot.
        let asked = load(db, company).await.is_ok_and(|(d, _)| {
            d["accounts"]
                .as_array()
                .is_some_and(|a| a.iter().any(|a| truthy(&a["checkAsked"])))
        });
        if asked && let Err(e) = super::research::run_research(db, self.outside, company, now).await
        {
            eprintln!("abm play research {company} {}", e.message());
        }
        let (has_hub, has_slack) = (
            connected(db, company, "hubspot").await,
            connected(db, company, "slack").await,
        );
        let li = self.li.row(company).await.ok().flatten();
        if !has_hub && !has_slack && li.is_none() {
            return Ok(());
        }
        let tools = Tools {
            db,
            base: self.composio,
            company,
        };
        let mut memo = Memo::default();
        let now_iso = iso(now);
        // Load, run, save; a person's save in between reruns it, and `memo` keeps anything already sent or written.
        for _ in 0..4 {
            let (mut doc, version) = load(db, company).await?;
            if version == 0 {
                return Ok(());
            }
            if !doc["sync"].is_object() {
                doc["sync"] = json!({ "log": [] });
            }
            let mut logs: Logs = vec![];
            doc["setup"]["connected"]["hubspot"] = json!(has_hub);
            doc["setup"]["connected"]["slack"] = json!(has_slack);
            doc["setup"]["connected"]["linkedin"] = json!(
                li.as_ref()
                    .is_some_and(|l| l.status == "active" && l.ad_account_id.is_some())
            );
            if let Some(c) = li
                .as_ref()
                .and_then(|l| l.currency.clone())
                .filter(|c| !c.is_empty())
            {
                doc["setup"]["liCurrency"] = json!(c);
            }
            let due = !truthy(&doc["sync"]["hubspotAt"])
                || now - time(&doc["sync"]["hubspotAt"]) >= HUBSPOT_EVERY;
            if has_hub && (opts.hubspot || due) {
                let r = match crm::pull(&mut doc, &tools, &mut logs, &now_iso).await {
                    Ok(()) => crm::push(&mut doc, &tools, &mut logs, &mut memo, &now_iso).await,
                    Err(e) => Err(e),
                };
                match r {
                    Ok(()) => doc["sync"]["hubspotAt"] = json!(now_iso),
                    Err(e) => logs.push((
                        false,
                        format!("HubSpot: {}", e.chars().take(160).collect::<String>()),
                    )),
                }
            }
            if has_slack {
                crm::send_handoffs(&mut doc, &tools, &mut memo, &mut logs, now).await;
                crm::send_tells(&mut doc, &tools, &mut memo, &mut logs, now).await;
                crm::send_digest(&mut doc, &tools, &mut memo, &mut logs, now).await;
            }
            let log = ensure_arr(&mut doc["sync"], "log");
            for (ok, text) in logs {
                let tool = if text.starts_with("Slack") {
                    "slack"
                } else {
                    "hubspot"
                };
                log.insert(
                    0,
                    json!({ "at": now_iso, "tool": tool, "ok": ok, "text": text }),
                );
            }
            log.truncate(30);
            match save(db, company, &doc, version).await {
                Ok(_) => return Ok(()),
                Err(SaveError::Conflict) => {}
                Err(SaveError::Db(e)) => return Err(e.into()),
            }
        }
        Ok(())
    }

    /// Every company with an ABM document (or one, on demand).
    pub async fn sync_all(&self, company: Option<&str>) -> R<usize> {
        let cos = match company {
            Some(c) => vec![c.to_owned()],
            None => companies(&self.li.db).await?,
        };
        for c in &cos {
            if let Err(e) = self.sync_company(c).await {
                eprintln!("abm_flow_sync {c} {}", e.message());
            }
        }
        Ok(cos.len())
    }
}

/// A save just happened: run soon (a de-duplicated job, Node `kick`).
pub async fn kick(db: &sqlx::PgPool, company: &str) {
    let job = gtm_jobs::NewJob::new("abm_flow_sync", json!({ "companyId": company }))
        .key(format!("abm_flow_sync:{company}"))
        .run_at(chrono::Utc::now() + chrono::Duration::seconds(3))
        .max_attempts(2);
    if let Err(e) = gtm_jobs::route::enqueue_many(db, vec![job]).await {
        eprintln!("abm_flow_sync kick {}", e);
    }
}
