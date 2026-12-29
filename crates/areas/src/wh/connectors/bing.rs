//! Bing Webmaster Tools → warehouse (Node `connectors/bing-webmaster.ts`), on the customer's own pasted key. Bing's
//! calls take no dates and return what Bing keeps (about six months), so each daily run reads everything and upserts:
//! daily site clicks/impressions and weekly rows per query and per page (`day` = the week's date as Bing gives it).
//! 3 calls a run; Bing's "slow down" waits an hour.

use super::super::store::{Metric, dims, put_metrics};
use super::super::{Connector, Meta, RunCtx, RunResult, SR, SyncError, Wh, round2};
use crate::search::bing::{self, BingError, Stat};
use futures::future::BoxFuture;
use serde_json::{Value, json};

pub struct Bing;

fn mapped(e: BingError) -> SyncError {
    match e.code {
        "not_connected" | "bad_key" => SyncError::NotConnected,
        "rate" => SyncError::RateLimited(3_600_000),
        _ => SyncError::Failed(e.message),
    }
}

fn stat_metrics(r: &Stat, k: &str, out: &mut Vec<Metric>) {
    let d = dims(&[(k, &r.key)]);
    out.push(Metric::new(&r.date, "clicks", &d, r.clicks));
    out.push(Metric::new(&r.date, "impressions", &d, r.impressions));
    if let Some(p) = r.position {
        out.push(Metric::new(&r.date, "position", &d, round2(p)));
    }
}

impl Connector for Bing {
    fn meta(&self) -> Meta {
        super::meta("bing_webmaster")
    }
    fn run<'a>(&'a self, w: &'a Wh, c: RunCtx) -> BoxFuture<'a, SR<RunResult>> {
        Box::pin(async move {
            let s = &w.search;
            let domain = super::super::site_of(&w.db, &c.company).await;
            let (key, site) = bing::bing_for(s, &c.company, &domain)
                .await
                .map_err(mapped)?;
            if super::super::cur_str(&c.cursor, "site").is_some_and(|was| was != site) {
                super::super::store::start_over(&w.db, &c.company, "bing_webmaster").await?;
            }
            let q = [("siteUrl", site.as_str())];
            let (t, qs, ps) = futures::join!(
                bing::call(s, &key, "GetRankAndTrafficStats", &q),
                bing::call(s, &key, "GetQueryStats", &q),
                bing::call(s, &key, "GetPageStats", &q),
            );
            let days = bing::days_of(&t.map_err(mapped)?);
            let qs = bing::stats(&qs.map_err(mapped)?);
            let ps = ps.map(|p| bing::stats(&p)).unwrap_or_default();
            let from = c.history_from.as_str(); // partitions exist from here; anything older is left out
            let mut out = vec![];
            for d in days.iter().filter(|d| d.date.as_str() >= from) {
                out.push(Metric::new(
                    &d.date,
                    "clicks",
                    &Default::default(),
                    d.clicks,
                ));
                out.push(Metric::new(
                    &d.date,
                    "impressions",
                    &Default::default(),
                    d.impressions,
                ));
            }
            for r in qs.iter().filter(|r| r.date.as_str() >= from) {
                stat_metrics(r, "query", &mut out);
            }
            for r in ps.iter().filter(|r| r.date.as_str() >= from) {
                stat_metrics(r, "page", &mut out);
            }
            let rows = put_metrics(&w.db, &c.company, "bing_webmaster", &out).await?;
            Ok(RunResult {
                rows,
                cursor: json!({ "site": site, "last": days.last().map_or(Value::Null, |d| json!(d.date)) }),
                more: false,
            })
        })
    }
}
