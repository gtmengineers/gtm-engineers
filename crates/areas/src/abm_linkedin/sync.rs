//! Daily LinkedIn results job (Node `linkedin/sync.ts`). Per launched campaign: totals (pivot CAMPAIGN) and per
//! company (pivot MEMBER_COMPANY). What grew since the last sync becomes ABM signals: ad_impression (once a week per
//! campaign), ad_click and ad_engaged (once a day). Free to the customer; spend stays on their own ad account.

use super::Li;
use super::util::{
    Fail, R, iso, iso_sql, js_num, new_id, now_iso, now_ms, parse_ms, rli, urn_list,
};
use serde_json::{Value, json};
use sqlx::Row;

const FIELDS: &str = "impressions,clicks,landingPageClicks,reactions,comments,shares,costInLocalCurrency,pivotValues";
pub const RESULTS_NOTE: &str =
    "Companies with fewer than 3 events don't show · data is 12–24 h late";

fn n(v: &Value) -> i64 {
    let x = js_num(v).round();
    if x.is_nan() { 0 } else { (x as i64).max(0) }
}
fn money(v: &Value) -> f64 {
    let x = js_num(v);
    if x.is_nan() || x == 0.0 { 0.0 } else { x }
}

/// ISO week like "2026-W51" (Node `signals.ts` isoWeek).
pub fn iso_week(ms: i64) -> String {
    use chrono::Datelike;
    let d = chrono::DateTime::from_timestamp_millis(ms)
        .unwrap_or_default()
        .date_naive();
    let w = d.iso_week();
    format!("{}-W{:02}", w.year(), w.week())
}

/// The ABM weight for a signal kind, from the company's ABM settings (defaults as Node `settings.ts`).
async fn weight(db: &sqlx::PgPool, company: &str, kind: &str) -> i64 {
    let key = match kind {
        "ad_impression" => "adSeen",
        "ad_click" => "adClick",
        _ => "ad",
    };
    let default = match key {
        "adSeen" => 2,
        "adClick" => 12,
        _ => 8,
    };
    let doc: Option<Value> =
        sqlx::query_scalar("select doc from abm_settings where company_id = $1")
            .bind(company)
            .fetch_optional(db)
            .await
            .ok()
            .flatten();
    doc.and_then(|d| d["weights"][key].as_f64())
        .map_or(default, |f| f as i64)
}

impl Li {
    /// A new signal (Node `addSignal`, quiet): Some(id) when new, None when the dedupe key was seen.
    async fn add_signal(
        &self,
        company: &str,
        account: &str,
        domain: &str,
        kind: &str,
        detail: &Value,
        key: &str,
    ) -> R<bool> {
        let w = weight(&self.db, company, kind).await;
        let r: Option<String> = sqlx::query_scalar(
            "insert into abm_signals (id, company_id, account_id, domain, person_id, kind, weight, at, source, detail, dedupe_key, evaluated)
             values ($1,$2,$3,$4,null,$5,$6,$7::timestamptz,'linkedin_ads',$8::jsonb,$9,false) on conflict (company_id, dedupe_key) do nothing returning id",
        )
        .bind(new_id("sg"))
        .bind(company)
        .bind(account)
        .bind(domain)
        .bind(kind)
        .bind(w as i32)
        .bind(now_iso())
        .bind(detail.to_string())
        .bind(super::util::cut(key, 300))
        .fetch_optional(&self.db)
        .await?;
        Ok(r.is_some())
    }

    /// One company's launched campaigns: { campaigns, companies, signals }.
    pub async fn sync_company(&self, company: &str) -> R<Value> {
        let cs = sqlx::query(&format!(
            "select id, name, li_campaign_urn, {} as launched_at from abm_li_campaigns where company_id = $1 and li_campaign_urn is not null and launched_at is not null and status in ('active','paused')",
            iso_sql("launched_at")
        ))
        .bind(company)
        .fetch_all(&self.db)
        .await?;
        let (mut signals, mut companies) = (0i64, 0i64);
        let now = now_ms();
        let day = iso(now)[..10].to_owned();
        let week = iso_week(now);
        for c in &cs {
            let cid: String = c.get("id");
            let cname: String = c.get("name");
            let urn: String = c.get("li_campaign_urn");
            let from = c
                .get::<Option<String>, _>("launched_at")
                .as_deref()
                .and_then(parse_ms)
                .unwrap_or(now - 90 * super::util::DAY);
            let d = chrono::DateTime::from_timestamp_millis(from).unwrap_or_default();
            use chrono::Datelike;
            let range =
                rli(&json!({ "start": { "year": d.year(), "month": d.month(), "day": d.day() } }));
            let base = format!(
                "q=analytics&timeGranularity=ALL&dateRange={range}&campaigns={}&fields={FIELDS}",
                urn_list(&[urn])
            );
            let tot = self
                .get(company, "/adAnalytics", &format!("{base}&pivot=CAMPAIGN"))
                .await?;
            let t = tot.body["elements"][0].clone();
            sqlx::query("update abm_li_campaigns set spend = $3, impressions = $4, clicks = $5, last_sync_at = $6::timestamptz where id = $2 and company_id = $1")
                .bind(company)
                .bind(&cid)
                .bind(money(&t["costInLocalCurrency"]))
                .bind(n(&t["impressions"]) as i32)
                .bind(n(&t["clicks"]) as i32)
                .bind(now_iso())
                .execute(&self.db)
                .await?;
            let per = self
                .get(
                    company,
                    "/adAnalytics",
                    &format!("{base}&pivot=MEMBER_COMPANY"),
                )
                .await?;
            let orgs: Vec<Value> = per.body["elements"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
                .filter(|r| super::util::truthy(&r["pivotValues"][0]))
                .collect();
            let org_urns: Vec<String> = orgs
                .iter()
                .map(|r| super::util::js_str(&r["pivotValues"][0]))
                .collect();
            let accs = sqlx::query("select id, domain, li_org_urn from abm_accounts where company_id = $1 and li_org_urn = any($2) and excluded is distinct from 'removed'")
                .bind(company)
                .bind(&org_urns)
                .fetch_all(&self.db)
                .await?;
            for (r, org) in orgs.iter().zip(&org_urns) {
                let acc = accs.iter().find(|a| {
                    a.get::<Option<String>, _>("li_org_urn").as_deref() == Some(org.as_str())
                });
                let (imp, clk, land) = (
                    n(&r["impressions"]),
                    n(&r["clicks"]),
                    n(&r["landingPageClicks"]),
                );
                let eng = n(&r["reactions"]) + n(&r["comments"]) + n(&r["shares"]);
                let cost = money(&r["costInLocalCurrency"]);
                let prev = sqlx::query("select impressions::int8 as i, clicks::int8 as c, landing_clicks::int8 as l, engagements::int8 as e from abm_li_results where campaign_id = $1 and org_urn = $2")
                    .bind(&cid)
                    .bind(org)
                    .fetch_optional(&self.db)
                    .await?
                    .map_or((0, 0, 0, 0), |p| (p.get::<i64, _>("i"), p.get::<i64, _>("c"), p.get::<i64, _>("l"), p.get::<i64, _>("e")));
                let acc_id: Option<String> = acc.map(|a| a.get("id"));
                sqlx::query(
                    "insert into abm_li_results (company_id, campaign_id, org_urn, account_id, impressions, clicks, landing_clicks, engagements, cost, synced_at) values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10::timestamptz)
                     on conflict (campaign_id, org_urn) do update set account_id = excluded.account_id, impressions = excluded.impressions, clicks = excluded.clicks, landing_clicks = excluded.landing_clicks,
                       engagements = excluded.engagements, cost = excluded.cost, synced_at = excluded.synced_at",
                )
                .bind(company)
                .bind(&cid)
                .bind(org)
                .bind(&acc_id)
                .bind(imp as i32)
                .bind(clk as i32)
                .bind(land as i32)
                .bind(eng as i32)
                .bind(cost)
                .bind(now_iso())
                .execute(&self.db)
                .await?;
                companies += 1;
                let Some(a) = acc else { continue };
                let (aid, adom): (String, String) = (a.get("id"), a.get("domain"));
                let detail = json!({ "campaign": cname, "campaignId": cid, "impressions": imp, "clicks": clk, "engagements": eng });
                if imp > prev.0
                    && self
                        .add_signal(
                            company,
                            &aid,
                            &adom,
                            "ad_impression",
                            &detail,
                            &format!("ad_imp:{cid}:{aid}:{week}"),
                        )
                        .await?
                {
                    signals += 1;
                }
                if clk + land > prev.1 + prev.2
                    && self
                        .add_signal(
                            company,
                            &aid,
                            &adom,
                            "ad_click",
                            &detail,
                            &format!("ad_clk:{cid}:{aid}:{day}"),
                        )
                        .await?
                {
                    signals += 1;
                }
                if eng > prev.3
                    && self
                        .add_signal(
                            company,
                            &aid,
                            &adom,
                            "ad_engaged",
                            &detail,
                            &format!("ad_eng:{cid}:{aid}:{day}"),
                        )
                        .await?
                {
                    signals += 1;
                }
            }
        }
        if signals > 0 {
            match self.after_signals.as_ref() {
                Some(h) => h(company.to_owned()).await,
                // Node: rescore every account, then wake the plays (abm/signals afterSignals).
                None => {
                    if let Err(e) =
                        crate::abm::signals::after_signals(&self.db, company, None).await
                    {
                        eprintln!("abm ads sync rescore {company}: {e}");
                    }
                }
            }
        }
        Ok(json!({ "campaigns": cs.len(), "companies": companies, "signals": signals }))
    }

    /// The daily task: every company with LinkedIn connected and a launched campaign (or one company on demand).
    pub async fn sync_all(&self, company: Option<&str>) -> R<usize> {
        let cos: Vec<String> = match company {
            Some(c) => vec![c.to_owned()],
            None => sqlx::query_scalar("select distinct c.company_id from abm_li_campaigns c join abm_linkedin l on l.company_id = c.company_id
                    where l.status = 'active' and c.launched_at is not null and c.status in ('active','paused')")
                .fetch_all(&self.db)
                .await?,
        };
        for co in &cos {
            if let Err(e) = self.sync_company(co).await
                && !matches!(e, Fail::Abm { .. })
            {
                eprintln!("abm ads sync {co} {}", e.message());
            }
        }
        Ok(cos.len())
    }
}
