//! Search Console → warehouse (Node `connectors/search-console.ts`), on the company's own connection. The property
//! is the one picked on Connections, else the one matching the website. Per day: the site total (no query dimension,
//! so it matches Search Console's own chart), each page's total, and the top page × query rows. History: 16 months,
//! 7 days a run; after that, daily, re-reading the last 2 days (Google revises recent numbers).

use super::super::store::{Metric, dims, put_metrics};
use super::super::{
    Connector, Meta, RunCtx, RunResult, SR, SyncError, Wh, cur_str, iso, round2, window,
};
use crate::search::gsc::{self, Row};
use chrono::{Duration, NaiveDate};
use futures::future::BoxFuture;
use serde_json::json;

pub const HISTORY_CHUNK_DAYS: i64 = 7;
pub const REVISE_DAYS: i64 = 2;

pub struct SearchConsole;

fn failed(e: gsc::ToolError) -> SyncError {
    SyncError::Failed(e.message)
}

async fn site_for(w: &Wh, company: &str) -> SR<String> {
    let domain = super::super::site_of(&w.db, company).await;
    let list = gsc::sites(&w.search, company).await.map_err(failed)?;
    let chosen = gsc::chosen_site(&w.search, company).await;
    gsc::pick_site(&list, &domain, chosen.as_deref())
        .map(|s| s.site_url)
        .ok_or_else(|| {
            SyncError::Failed(format!(
                "No Search Console property matches {} · pick one on Connections",
                if domain.is_empty() {
                    "your website"
                } else {
                    &domain
                }
            ))
        })
}

fn metrics_of(day: &str, r: &Row, d: &[(&str, &str)]) -> [Metric; 3] {
    let d = dims(d);
    [
        Metric::new(day, "clicks", &d, r.clicks),
        Metric::new(day, "impressions", &d, r.impressions),
        Metric::new(day, "position", &d, round2(r.position)),
    ]
}
fn key(r: &Row, i: usize) -> &str {
    r.keys.get(i).map_or("", String::as_str)
}

/// One day's rows: site total, pages, page × query.
pub async fn read_day(w: &Wh, company: &str, site: &str, d: NaiveDate) -> SR<Vec<Metric>> {
    let s = &w.search;
    let (total, pages, pq) = futures::join!(
        gsc::query(s, company, site, d, d, &["date"], 10, &[], false),
        gsc::query(s, company, site, d, d, &["page"], 5000, &[], false),
        gsc::query(
            s,
            company,
            site,
            d,
            d,
            &["page", "query"],
            25000,
            &[],
            false
        ),
    );
    let (total, pages, pq) = (
        total.map_err(failed)?,
        pages.map_err(failed)?,
        pq.map_err(failed)?,
    );
    let day = iso(d);
    let mut out = vec![];
    for r in &total {
        out.extend(metrics_of(&day, r, &[]));
    }
    for r in &pages {
        out.extend(metrics_of(&day, r, &[("page", key(r, 0))]));
    }
    for r in &pq {
        out.extend(metrics_of(
            &day,
            r,
            &[("page", key(r, 0)), ("query", key(r, 1))],
        ));
    }
    Ok(out)
}

impl Connector for SearchConsole {
    fn meta(&self) -> Meta {
        super::meta("search_console")
    }
    fn run<'a>(&'a self, w: &'a Wh, mut c: RunCtx) -> BoxFuture<'a, SR<RunResult>> {
        Box::pin(async move {
            let site = site_for(w, &c.company).await?;
            if cur_str(&c.cursor, "site").is_some_and(|was| was != site) {
                super::super::store::start_over(&w.db, &c.company, "search_console").await?;
                c.cursor.clear();
            }
            let end = gsc::last_day(c.now);
            let (from, to, more) = window(
                end,
                cur_str(&c.cursor, "done_until"),
                &c.history_from,
                REVISE_DAYS,
                HISTORY_CHUNK_DAYS,
            );
            let mut rows = 0;
            let mut d = from;
            while d <= to {
                let m = read_day(w, &c.company, &site, d).await?;
                rows += put_metrics(&w.db, &c.company, "search_console", &m).await?;
                d += Duration::days(1);
            }
            Ok(RunResult {
                rows,
                cursor: json!({ "done_until": iso(to), "site": site }),
                more,
            })
        })
    }
}
