//! Ads per account (Node `linkedin/per-account.ts`). LinkedIn delivers only to 300+ matched members per campaign:
//! - reach: LinkedIn's Audience Counts for this account and the committee targeting (cached a week), else an
//!   estimate from company size;
//! - 300+ → a 1:1 campaign (this account only, its own ?a= landing link); under 300 → its 1:few cluster;
//! - the buying committee by name needs Matched Audiences (off until LINKEDIN_MATCHED_AUDIENCES=approved).
//!   Everything is created as a draft; launching is still "Approve and launch".

use super::Li;
use super::campaigns::{MAX_COMPANIES, MIN_AUDIENCE, targeting_of};
use super::util::{
    DAY, Fail, R, cut, iso_sql, js_num, js_str, new_id, now_iso, now_ms, num, parse_ms, rli, s_or,
    sha_hex,
};
use serde_json::{Value, json};
use sqlx::Row;

pub const CLUSTER_MIN: i64 = 8;
pub const CLUSTER_MAX: i64 = 30;
pub const ONE_DAILY: f64 = 20.0;
pub const ONE_TOTAL: f64 = 600.0;
pub const CLUSTER_DAILY: f64 = 30.0;
pub const CLUSTER_TOTAL: f64 = 900.0;
const DEFAULT_SENIORITIES: &[&str] = &[
    "urn:li:seniority:4",
    "urn:li:seniority:5",
    "urn:li:seniority:6",
    "urn:li:seniority:7",
    "urn:li:seniority:8",
];
const ESTIMATE_SHARE: f64 = 0.62;
pub const MATCHED_GATE: &str = "Available once LinkedIn approves Matched Audiences";

#[derive(Debug, Clone)]
pub struct AccRow {
    pub id: String,
    pub name: String,
    pub domain: String,
    pub tier: i64,
    pub entity_id: Option<String>,
    pub li_org_urn: Option<String>,
    pub li_status: Option<String>,
    pub li_reach: Option<i64>,
    pub li_reach_at: Option<String>,
    pub li_reach_source: Option<String>,
    pub industry: String,
    pub employees: Option<i64>,
}

pub fn cluster_key_of(a: &AccRow) -> String {
    format!(
        "{}|{}",
        a.tier,
        if a.industry.is_empty() {
            "Other"
        } else {
            &a.industry
        }
    )
}
pub fn cluster_label(key: &str) -> String {
    let mut p = key.split('|');
    let t = p.next().unwrap_or("");
    let ind = p.next().map_or("undefined".to_owned(), str::to_owned);
    format!("Tier {t} · {ind}")
}

/// Reach for one account: (accountId, reach, source, checkedAt, mode, clusterKey, clusterLabel).
pub fn reach_out(
    a: &AccRow,
    reach: Option<i64>,
    source: Option<&str>,
    at: Option<String>,
) -> Value {
    let key = cluster_key_of(a);
    json!({
        "accountId": a.id, "reach": reach, "source": source, "checkedAt": at,
        "mode": if reach.is_some_and(|r| r >= MIN_AUDIENCE) { "one" } else { "cluster" },
        "clusterKey": key, "clusterLabel": cluster_label(&key),
    })
}

/// The targeting a reach check uses: (titles, seniorities, locations, landing).
struct Committee {
    titles: Vec<Value>,
    seniorities: Vec<String>,
    locations: Vec<Value>,
    landing: String,
}

impl Li {
    pub async fn acc_rows(&self, company: &str, ids: &[String]) -> R<Vec<AccRow>> {
        if ids.is_empty() {
            return Ok(vec![]);
        }
        let mut uniq: Vec<String> = vec![];
        for i in ids {
            if !uniq.contains(i) {
                uniq.push(i.clone());
            }
        }
        let rows = sqlx::query(&format!(
            "select a.id, a.name, a.domain, a.tier::int8 as tier, a.entity_id, a.li_org_urn, a.li_status, a.li_reach::int8 as li_reach, {} as li_reach_at, a.li_reach_source,
                    coalesce(nullif(e.attrs->>'industry', ''), 'Other') as industry,
                    nullif(regexp_replace(coalesce(e.attrs->>'employees', ''), '[^0-9]', '', 'g'), '')::int8 as employees
               from abm_accounts a left join entities e on e.id::text = a.entity_id where a.company_id = $1 and a.id = any($2) and a.excluded is null",
            iso_sql("a.li_reach_at")
        ))
        .bind(company)
        .bind(&uniq)
        .fetch_all(&self.db)
        .await?;
        Ok(rows
            .iter()
            .map(|r| AccRow {
                id: r.get("id"),
                name: r.get("name"),
                domain: r.get("domain"),
                tier: r.get("tier"),
                entity_id: r.get("entity_id"),
                li_org_urn: r.get("li_org_urn"),
                li_status: r.get("li_status"),
                li_reach: r.get("li_reach"),
                li_reach_at: r.get("li_reach_at"),
                li_reach_source: r.get("li_reach_source"),
                industry: r.get("industry"),
                employees: r.get("employees"),
            })
            .collect())
    }

    async fn committee_targeting(&self, company: &str, tier: i64) -> R<Committee> {
        let c = sqlx::query("select titles, seniorities, locations, landing_url from abm_li_campaigns
              where company_id = $1 and tier = $2 and kind = 'tier' and status <> 'deleted' order by (jsonb_array_length(titles) + jsonb_array_length(seniorities)) desc, created_at desc limit 1")
            .bind(company)
            .bind(tier as i32)
            .fetch_optional(&self.db)
            .await?;
        let arr = |v: Value| v.as_array().cloned().unwrap_or_default();
        Ok(match c {
            None => Committee {
                titles: vec![],
                seniorities: DEFAULT_SENIORITIES
                    .iter()
                    .map(|s| (*s).to_owned())
                    .collect(),
                locations: vec![],
                landing: String::new(),
            },
            Some(r) => {
                let titles = arr(r.get("titles"));
                let sen: Vec<String> = arr(r.get("seniorities")).iter().map(js_str).collect();
                Committee {
                    seniorities: if !sen.is_empty() || !titles.is_empty() {
                        sen
                    } else {
                        DEFAULT_SENIORITIES
                            .iter()
                            .map(|s| (*s).to_owned())
                            .collect()
                    },
                    titles,
                    locations: arr(r.get("locations")),
                    landing: r.get("landing_url"),
                }
            }
        })
    }

    /// One account's reach on LinkedIn for the committee targeting (cached a week).
    async fn reach_of(&self, company: &str, a: &AccRow, force: bool) -> R<Value> {
        if !force
            && a.li_reach.is_some()
            && a.li_reach_source.as_deref() == Some("linkedin")
            && a.li_reach_at
                .as_deref()
                .and_then(parse_ms)
                .is_some_and(|t| now_ms() - t < 7 * DAY)
        {
            return Ok(reach_out(
                a,
                a.li_reach,
                Some("linkedin"),
                a.li_reach_at.clone(),
            ));
        }
        let li = self.row(company).await?;
        if li
            .as_ref()
            .is_some_and(|l| l.status == "active" && l.ad_account_id.is_some())
            && let Some(org) = a.li_org_urn.clone().filter(|o| !o.is_empty())
            && a.li_status.as_deref() != Some("not_found")
        {
            let t = self.committee_targeting(company, a.tier).await?;
            let q = format!(
                "q=targetingCriteriaV2&targetingCriteria={}",
                rli(&targeting_of(
                    &t.titles,
                    &t.seniorities,
                    &t.locations,
                    &[org]
                ))
            );
            match self.get(company, "/audienceCounts", &q).await {
                Ok(r) => {
                    let total = js_num(&r.body["elements"][0]["total"]);
                    let total = if total.is_nan() { 0 } else { total as i64 };
                    let at = now_iso();
                    sqlx::query("update abm_accounts set li_reach = $2, li_reach_at = $3::timestamptz, li_reach_source = 'linkedin' where id = $1")
                        .bind(&a.id)
                        .bind(total as i32)
                        .bind(&at)
                        .execute(&self.db)
                        .await?;
                    return Ok(reach_out(a, Some(total), Some("linkedin"), Some(at)));
                }
                Err(e) if e.is_abm() || e.is_li() => {}
                Err(e) => return Err(e),
            }
        }
        let est = a
            .employees
            .filter(|e| *e != 0)
            .map(|e| (e as f64 * ESTIMATE_SHARE).round() as i64);
        Ok(reach_out(a, est, est.map(|_| "estimate"), None))
    }

    /// Reach for several accounts (Add to ads, New campaign, the account's Ads tab).
    pub async fn reach(&self, company: &str, ids: &[String], force: bool) -> R<Vec<Value>> {
        let rows = self.acc_rows(company, ids).await?;
        let mut out = vec![];
        for a in &rows {
            out.push(self.reach_of(company, a, force).await?);
        }
        Ok(out)
    }

    async fn offering(&self, company: &str) -> String {
        let doc: Option<Value> = sqlx::query_scalar(
            "select doc from company_state where company_id = $1 and key = 'search'",
        )
        .bind(company)
        .fetch_optional(&self.db)
        .await
        .ok()
        .flatten();
        doc.map(|d| s_or(&d["context"]["offerings"][0], "").trim().to_owned())
            .unwrap_or_default()
    }
    async fn site_of(&self, company: &str, fallback: &str) -> String {
        let t: Option<Value> =
            sqlx::query_scalar("select allowed_domains from abm_tags where company_id = $1")
                .bind(company)
                .fetch_optional(&self.db)
                .await
                .ok()
                .flatten();
        match t.as_ref().map(|v| &v[0]).filter(|d| super::util::truthy(d)) {
            Some(d) => {
                static SCHEME: std::sync::LazyLock<regex::Regex> =
                    std::sync::LazyLock::new(|| regex::Regex::new(r"^https?://").expect("re"));
                let host = SCHEME.replace(&js_str(d), "").into_owned();
                let host = host.split('/').next().unwrap_or("").to_owned();
                format!("https://{host}/")
            }
            None => fallback.to_owned(),
        }
    }
    /// The committee's job titles as LinkedIn title URNs (first typeahead match each), else the fallback.
    async fn committee_titles(
        &self,
        company: &str,
        account: &str,
        fallback: Vec<Value>,
    ) -> R<Vec<Value>> {
        let li = self.row(company).await?;
        if !li.is_some_and(|l| l.status == "active") {
            return Ok(fallback);
        }
        let titles: Vec<String> = sqlx::query_scalar("select distinct title from abm_people where company_id = $1 and account_id = $2 and coalesce(title, '') <> '' and not dnc and left_at is null limit 5")
            .bind(company)
            .bind(account)
            .fetch_all(&self.db)
            .await?;
        let mut out: Vec<Value> = vec![];
        for t in titles {
            if let Ok(hits) = self.typeahead(company, "titles", &t).await
                && let Some((urn, name)) = hits.into_iter().next()
                && !out.iter().any(|y| y["urn"] == urn)
            {
                out.push(json!({ "urn": urn, "name": name }));
            }
        }
        Ok(if out.is_empty() { fallback } else { out })
    }
    /// A link token for one account (Node `tag.ts` tokenFor): the newest unrevoked one, else a new one.
    pub async fn token_for(&self, company: &str, account: &str) -> R<String> {
        let cur: Option<String> = sqlx::query_scalar("select id from abm_account_tokens where company_id = $1 and account_id = $2 and revoked_at is null order by created_at desc limit 1")
            .bind(company)
            .bind(account)
            .fetch_optional(&self.db)
            .await?;
        let id = match cur {
            Some(id) => id,
            None => {
                let id = base64::Engine::encode(
                    &base64::engine::general_purpose::URL_SAFE_NO_PAD,
                    super::util::rand_bytes::<9>(),
                );
                sqlx::query("insert into abm_account_tokens (id, company_id, account_id) values ($1, $2, $3)")
                    .bind(&id)
                    .bind(company)
                    .bind(account)
                    .execute(&self.db)
                    .await?;
                id
            }
        };
        Ok(gtm_auth::compat::account_token(
            &self.tag_secret,
            company,
            &id,
        ))
    }
    async fn land_on_page(
        &self,
        company: &str,
        name: &str,
        id: &str,
        account: Option<&str>,
        industry: Option<&str>,
    ) -> R<()> {
        let Some(hook) = self.landing.as_ref() else {
            return Ok(());
        };
        let url = hook(
            company.to_owned(),
            name.to_owned(),
            id.to_owned(),
            account.map(str::to_owned),
            industry.map(str::to_owned),
        )
        .await;
        if !url.is_empty() {
            sqlx::query("update abm_li_campaigns set landing_url = $3, updated_at = now() where company_id = $1 and id = $2")
                .bind(company)
                .bind(id)
                .bind(url)
                .execute(&self.db)
                .await?;
        }
        Ok(())
    }

    /// Run 1:1 campaign: a draft for this account alone. Refused under 300. Returns the campaign view.
    pub async fn start_one_to_one(&self, company: &str, by: &str, account: &str) -> R<Value> {
        let Some(a) = self
            .acc_rows(company, &[account.to_owned()])
            .await?
            .into_iter()
            .next()
        else {
            return Err(Fail::abm(404, "That account isn't in ABM"));
        };
        let cur: Option<String> = sqlx::query_scalar("select id from abm_li_campaigns where company_id = $1 and kind = 'one' and cluster_key = $2 and status not in ('deleted') order by created_at desc limit 1")
            .bind(company)
            .bind(&a.id)
            .fetch_optional(&self.db)
            .await?;
        if let Some(id) = cur {
            return self.view_campaign(company, &id).await;
        }
        let r = self.reach_of(company, &a, false).await?;
        if r["reach"].as_i64().is_some_and(|n| n < MIN_AUDIENCE) {
            return Err(Fail::code(
                409,
                format!("Under {MIN_AUDIENCE} on LinkedIn · add it to a cluster instead"),
                "under_300",
            ));
        }
        let t = self.committee_targeting(company, a.tier).await?;
        let own = self.committee_titles(company, &a.id, vec![]).await?;
        let mut titles = t.titles.clone();
        for x in own {
            if !t.titles.iter().any(|y| y["urn"] == x["urn"]) {
                titles.push(x);
            }
        }
        titles.truncate(20);
        let off = self.offering(company).await;
        let base = self.site_of(company, &t.landing).await;
        let mut landing = String::new();
        if !base.is_empty()
            && let Ok(mut u) = url::Url::parse(&base)
        {
            let tok = self.token_for(company, &a.id).await?;
            let rest: Vec<(String, String)> = u
                .query_pairs()
                .filter(|(k, _)| k != "a")
                .map(|(k, v)| (k.into_owned(), v.into_owned()))
                .collect();
            u.query_pairs_mut()
                .clear()
                .extend_pairs(rest)
                .append_pair("a", &tok);
            landing = u.to_string();
        }
        let name = format!("1:1 · {}", a.name);
        let creative = json!({
            "kind": "image", "named": a.id,
            "headline": cut(&format!("{}: {}", a.name, if off.is_empty() { "built for your team" } else { &off }), 200),
            "text": cut(&format!("For {}'s team{}, without the busywork.", a.name, if off.is_empty() { String::new() } else { format!(": {}", off.to_lowercase()) }), 600),
        });
        let id = self
            .create_for(
                company,
                by,
                "one",
                &a.id,
                a.tier,
                &name,
                std::slice::from_ref(&a.id),
                &titles,
                &t.seniorities,
                &t.locations,
                &creative,
                &landing,
                ONE_DAILY,
                ONE_TOTAL,
            )
            .await?;
        self.land_on_page(company, &name, &id, Some(&a.id), None)
            .await?;
        self.view_campaign(company, &id).await
    }

    /// Add accounts to their 1:few cluster ("Tier N · <industry>"): the cluster's draft, made if there's none.
    /// Returns [{ id, name, added, companies, leftOut }]: `leftOut` = over LinkedIn's limit, so not in it.
    pub async fn add_to_cluster(&self, company: &str, by: &str, ids: &[String]) -> R<Vec<Value>> {
        let rows = self.acc_rows(company, ids).await?;
        let mut groups: Vec<(String, Vec<AccRow>)> = vec![];
        for a in rows {
            let k = cluster_key_of(&a);
            match groups.iter_mut().find(|g| g.0 == k) {
                Some(g) => g.1.push(a),
                None => groups.push((k, vec![a])),
            }
        }
        let mut out = vec![];
        let off = self.offering(company).await;
        for (key, accs) in groups {
            let draft = sqlx::query("select id, name, account_ids from abm_li_campaigns where company_id = $1 and kind = 'cluster' and cluster_key = $2 and status in ('draft','on_hold','pushed') order by created_at desc limit 1")
                .bind(company)
                .bind(&key)
                .fetch_optional(&self.db)
                .await?;
            if let Some(d) = draft {
                let did: String = d.get("id");
                let dname: String = d.get("name");
                let had: Vec<String> = d
                    .get::<Value, _>("account_ids")
                    .as_array()
                    .map(|a| a.iter().map(js_str).collect())
                    .unwrap_or_default();
                let mut all = had.clone();
                for a in &accs {
                    if !all.contains(&a.id) {
                        all.push(a.id.clone());
                    }
                }
                let left_out = all.len().saturating_sub(MAX_COMPANIES);
                all.truncate(MAX_COMPANIES);
                self.save_campaign(company, &did, &json!({ "accountIds": all }))
                    .await?;
                out.push(json!({ "id": did, "name": dname, "added": all.len() as i64 - had.len() as i64, "companies": all.len(), "leftOut": left_out }));
                continue;
            }
            let mut parts = key.split('|');
            let tier: i64 = parts.next().unwrap_or("").parse().unwrap_or(0);
            let industry = parts.next().unwrap_or("undefined").to_owned();
            let t = self.committee_targeting(company, tier).await?;
            let live: i64 = sqlx::query_scalar("select count(*)::int8 from abm_li_campaigns where company_id = $1 and kind = 'cluster' and cluster_key = $2 and status in ('active','paused')")
                .bind(company)
                .bind(&key)
                .fetch_one(&self.db)
                .await?;
            let name = format!(
                "{}{}",
                cluster_label(&key),
                if live > 0 {
                    format!(" · {}", live + 1)
                } else {
                    String::new()
                }
            );
            let ind = industry.to_lowercase();
            let creative = json!({
                "kind": "image",
                "headline": cut(&format!("{} for {ind} teams", if off.is_empty() { "Built" } else { &off }), 200),
                "text": cut(&format!("How {ind} teams like yours do it."), 600),
            });
            let acc_ids: Vec<String> = accs
                .iter()
                .map(|a| a.id.clone())
                .take(MAX_COMPANIES)
                .collect();
            let id = self
                .create_for(
                    company,
                    by,
                    "cluster",
                    &key,
                    tier,
                    &name,
                    &acc_ids,
                    &t.titles,
                    &t.seniorities,
                    &t.locations,
                    &creative,
                    &t.landing,
                    CLUSTER_DAILY,
                    CLUSTER_TOTAL,
                )
                .await?;
            self.land_on_page(company, &name, &id, None, Some(&industry))
                .await?;
            out.push(
                json!({ "id": id, "name": name, "added": acc_ids.len(), "companies": acc_ids.len(), "leftOut": accs.len() - acc_ids.len() }),
            );
        }
        Ok(out)
    }

    /// Add to ads: per account reach → 1:1 for 300+, the cluster for the rest; what each cluster has now. Nothing written.
    pub async fn plan_ads(&self, company: &str, ids: &[String]) -> R<Value> {
        let rows = self.acc_rows(company, ids).await?;
        let rids: Vec<String> = rows.iter().map(|a| a.id.clone()).collect();
        let r = self.reach(company, &rids, false).await?;
        let in_camp = sqlx::query("select name, account_ids from abm_li_campaigns where company_id = $1 and status <> 'deleted'")
            .bind(company)
            .fetch_all(&self.db)
            .await?;
        let in_camp: Vec<(String, Vec<String>)> = in_camp
            .iter()
            .map(|x| {
                (
                    x.get("name"),
                    x.get::<Value, _>("account_ids")
                        .as_array()
                        .map(|a| a.iter().map(js_str).collect())
                        .unwrap_or_default(),
                )
            })
            .collect();
        let mut keys: Vec<String> = vec![];
        for x in &r {
            let k = js_str(&x["clusterKey"]);
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
        let mut clusters = vec![];
        for key in keys {
            let d = sqlx::query("select id, name, jsonb_array_length(account_ids)::int8 as n from abm_li_campaigns where company_id = $1 and kind = 'cluster' and cluster_key = $2 and status in ('draft','on_hold','pushed') order by created_at desc limit 1")
                .bind(company)
                .bind(&key)
                .fetch_optional(&self.db)
                .await?;
            clusters.push(json!({
                "key": key, "label": cluster_label(&key),
                "campaign": d.map(|d| json!({ "id": d.get::<String, _>("id"), "name": d.get::<String, _>("name"), "companies": d.get::<i64, _>("n") })),
            }));
        }
        let accounts: Vec<Value> = rows
            .iter()
            .map(|a| {
                let mut o = json!({ "entityId": a.entity_id, "name": a.name, "domain": a.domain, "tier": a.tier, "industry": a.industry, "employees": a.employees });
                if let (Some(m), Some(Value::Object(x))) = (o.as_object_mut(), r.iter().find(|x| x["accountId"] == a.id.as_str()))
                {
                    for (k, v) in x {
                        m.insert(k.clone(), v.clone());
                    }
                }
                o["already"] = json!(in_camp.iter().filter(|c| c.1.contains(&a.id)).map(|c| c.0.clone()).collect::<Vec<_>>());
                o
            })
            .collect();
        Ok(json!({
            "accounts": accounts, "left": ids.len() as i64 - rows.len() as i64, "clusters": clusters,
            "min": MIN_AUDIENCE, "clusterMin": CLUSTER_MIN, "clusterMax": CLUSTER_MAX,
        }))
    }

    /// Confirm Add to ads: 1:1 drafts for the big ones, cluster drafts for the rest.
    pub async fn apply_ads(&self, company: &str, by: &str, picks: &[(String, bool)]) -> R<Value> {
        let ones: Vec<String> = picks.iter().filter(|p| p.1).map(|p| p.0.clone()).collect();
        let mut rest: Vec<String> = picks.iter().filter(|p| !p.1).map(|p| p.0.clone()).collect();
        let mut made = vec![];
        let mut failed = vec![];
        for id in ones {
            match self.start_one_to_one(company, by, &id).await {
                Ok(v) => made.push(json!({ "id": v["campaign"]["id"], "name": v["campaign"]["name"], "kind": "one", "companies": 1 })),
                Err(e) if e.abm_code() == "under_300" => rest.push(id),
                Err(e) => failed.push(json!({ "accountId": id, "why": e.message() })),
            }
        }
        if !rest.is_empty() {
            for c in self.add_to_cluster(company, by, &rest).await? {
                made.push(json!({ "id": c["id"], "name": c["name"], "kind": "cluster", "companies": c["companies"], "leftOut": c["leftOut"] }));
            }
        }
        Ok(json!({ "made": made, "failed": failed }))
    }

    /// The account page's Ads tab: reach, the campaigns it's in, its own results, its cluster, the committee audience.
    pub async fn account_ads(&self, company: &str, account: &str) -> R<Value> {
        let Some(a) = self
            .acc_rows(company, &[account.to_owned()])
            .await?
            .into_iter()
            .next()
        else {
            return Err(Fail::abm(404, "That account isn't in ABM"));
        };
        let r = self
            .reach(company, std::slice::from_ref(&a.id), false)
            .await?
            .into_iter()
            .next()
            .unwrap_or(Value::Null);
        let camps = sqlx::query(&format!("select id, name, kind, tier::int8 as tier, status, tla_state, account_ids, audience_total::int8 as audience_total, creative, {} as launched_at from abm_li_campaigns where company_id = $1 and status <> 'deleted' and account_ids ? $2 order by created_at desc", iso_sql("launched_at")))
            .bind(company)
            .bind(&a.id)
            .fetch_all(&self.db)
            .await?;
        let res = sqlx::query("select campaign_id, impressions::int8 as impressions, clicks::int8 as clicks, engagements::int8 as engagements, cost::float8 as cost from abm_li_results where company_id = $1 and account_id = $2")
            .bind(company)
            .bind(&a.id)
            .fetch_all(&self.db)
            .await?;
        let res: Vec<(String, i64, i64, i64, f64)> = res
            .iter()
            .map(|x| {
                (
                    x.get("campaign_id"),
                    x.get("impressions"),
                    x.get("clicks"),
                    x.get("engagements"),
                    x.get("cost"),
                )
            })
            .collect();
        let engaged: i64 = sqlx::query_scalar("select count(distinct person_id)::int8 from abm_signals where company_id = $1 and account_id = $2 and kind in ('ad_click','ad_engaged') and person_id is not null")
            .bind(company)
            .bind(&a.id)
            .fetch_one(&self.db)
            .await?;
        let key = cluster_key_of(&a);
        let cl = sqlx::query("select id, name, status, account_ids, audience_total::int8 as audience_total from abm_li_campaigns where company_id = $1 and kind = 'cluster' and cluster_key = $2 and status <> 'deleted' order by (status in ('draft','on_hold','pushed')) desc, created_at desc limit 1")
            .bind(company)
            .bind(&key)
            .fetch_optional(&self.db)
            .await?;
        let cluster = match cl {
            None => Value::Null,
            Some(cl) => {
                let ids: Vec<String> = cl
                    .get::<Value, _>("account_ids")
                    .as_array()
                    .map(|a| a.iter().map(js_str).collect())
                    .unwrap_or_default();
                let members: Vec<Value> = sqlx::query_scalar("select json_build_object('id', id, 'entity_id', entity_id, 'name', name, 'domain', domain) from abm_accounts where company_id = $1 and id = any($2) order by name limit 40")
                    .bind(company)
                    .bind(&ids)
                    .fetch_all(&self.db)
                    .await?;
                json!({
                    "id": cl.get::<String, _>("id"), "name": cl.get::<String, _>("name"), "status": cl.get::<String, _>("status"),
                    "audience": cl.get::<Option<i64>, _>("audience_total"), "companies": ids.len(),
                    "accounts": members.into_iter().filter(|m| m["id"] != a.id.as_str()).collect::<Vec<_>>(),
                })
            }
        };
        let seg = sqlx::query("select urn, people::int8 as people, status, error from abm_li_segments where company_id = $1 and scope = $2")
            .bind(company)
            .bind(format!("tier:{}", a.tier))
            .fetch_optional(&self.db)
            .await?
            .map(|s| json!({ "urn": s.get::<Option<String>, _>("urn"), "people": s.get::<i64, _>("people"), "status": s.get::<String, _>("status"), "error": s.get::<Option<String>, _>("error") }));
        let (mut spend, mut imp, mut clk) = (0.0, 0i64, 0i64);
        for x in &res {
            spend += x.4;
            imp += x.1;
            clk += x.2;
        }
        let campaigns: Vec<Value> = camps
            .iter()
            .map(|c| {
                let id: String = c.get("id");
                let creative: Value = c.get("creative");
                let ids: Value = c.get("account_ids");
                let x = res.iter().find(|y| y.0 == id);
                json!({
                    "id": id, "name": c.get::<String, _>("name"), "kind": c.get::<String, _>("kind"), "tier": c.get::<i64, _>("tier"),
                    "status": c.get::<String, _>("status"), "tlaState": c.get::<Option<String>, _>("tla_state"),
                    "companies": ids.as_array().map_or(0, Vec::len), "audience": c.get::<Option<i64>, _>("audience_total"),
                    "creative": creative.get("kind").cloned().unwrap_or(Value::Null), "named": creative["named"] == a.id.as_str(),
                    "launchedAt": c.get::<Option<String>, _>("launched_at"),
                    "result": x.map(|x| json!({ "impressions": x.1, "clicks": x.2, "engagements": x.3, "spend": num(x.4) })),
                })
            })
            .collect();
        Ok(json!({
            "account": { "id": a.id, "entityId": a.entity_id, "name": a.name, "domain": a.domain, "tier": a.tier, "industry": a.industry, "employees": a.employees },
            "reach": r, "min": MIN_AUDIENCE,
            "campaigns": campaigns,
            "totals": { "spend": num(spend), "impressions": imp, "clicks": clk, "engagedPeople": engaged },
            "cluster": { "key": key, "label": cluster_label(&key), "campaign": cluster },
            "matched": { "available": self.matched, "gate": MATCHED_GATE, "segment": seg },
        }))
    }

    /// Ads to the buying committee by name (Matched Audiences). Gated until LinkedIn approves it.
    pub async fn committee_audience(&self, company: &str, account: &str) -> R<Value> {
        if !self.matched {
            return Err(Fail::code(409, MATCHED_GATE, "matched_audiences"));
        }
        let Some(a) = self
            .acc_rows(company, &[account.to_owned()])
            .await?
            .into_iter()
            .next()
        else {
            return Err(Fail::abm(404, "That account isn't in ABM"));
        };
        let li = self.row(company).await?;
        let Some(acct) = li
            .filter(|l| l.status == "active")
            .and_then(|l| l.ad_account_id)
        else {
            return Err(Fail::code(
                409,
                "Connect LinkedIn Ads first",
                "not_connected",
            ));
        };
        let people: Vec<String> = sqlx::query_scalar("select email from abm_people where company_id = $1 and account_id = $2 and coalesce(email, '') <> '' and not dnc and left_at is null and role is not null")
            .bind(company)
            .bind(&a.id)
            .fetch_all(&self.db)
            .await?;
        if people.is_empty() {
            return Err(Fail::abm(
                422,
                "No one in the buying committee with an email yet",
            ));
        }
        let scope = format!("tier:{}", a.tier);
        let seg = sqlx::query(
            "select id, urn, account_ids from abm_li_segments where company_id = $1 and scope = $2",
        )
        .bind(company)
        .bind(&scope)
        .fetch_optional(&self.db)
        .await?;
        let (mut seg_id, mut seg_urn, mut seg_accs): (Option<String>, Option<String>, Vec<String>) =
            match &seg {
                Some(s) => (
                    Some(s.get("id")),
                    s.get("urn"),
                    s.get::<Value, _>("account_ids")
                        .as_array()
                        .map(|a| a.iter().map(js_str).collect())
                        .unwrap_or_default(),
                ),
                None => (None, None, vec![]),
            };
        if seg_urn.is_none() {
            let r = self
                .make_once(
                    company,
                    "liads.audience",
                    &format!("{acct}:{scope}"),
                    "1",
                    &format!("LinkedIn audience for tier {}", a.tier),
                    "/dmpSegments",
                    &json!({ "name": format!("ABM · Tier {} buying committees", a.tier), "account": format!("urn:li:sponsoredAccount:{acct}"), "type": "USER", "sourcePlatform": "LIST_UPLOAD", "destinations": [{ "destination": "LINKEDIN" }] }),
                )
                .await?;
            let urn = match r.id.as_deref() {
                Some(i) if i.starts_with("urn:") => i.to_owned(),
                Some(i) => format!("urn:li:dmpSegment:{i}"),
                None => "urn:li:dmpSegment:undefined".into(),
            };
            if let Some(id) = &seg_id {
                sqlx::query("update abm_li_segments set urn = $2 where id = $1")
                    .bind(id)
                    .bind(&urn)
                    .execute(&self.db)
                    .await?;
            } else {
                let id = new_id("sg");
                sqlx::query(
                    "insert into abm_li_segments (id, company_id, scope, urn) values ($1,$2,$3,$4)",
                )
                .bind(&id)
                .bind(company)
                .bind(&scope)
                .bind(&urn)
                .execute(&self.db)
                .await?;
                seg_id = Some(id);
                seg_accs = vec![];
            }
            seg_urn = Some(urn);
        }
        let urn = seg_urn.unwrap_or_default();
        let hashed: Vec<Value> = people
            .iter()
            .map(|e| json!({ "action": "ADD", "userIds": [{ "idType": "SHA256_EMAIL", "idValue": sha_hex(&e.trim().to_lowercase()) }] }))
            .collect();
        self.call(
            company,
            "POST",
            &format!(
                "/dmpSegments/{}/users",
                super::util::encode_uri_component(&super::util::id_of(&urn))
            ),
            None,
            Some(&json!({ "elements": hashed })),
            Some("BATCH_CREATE"),
        )
        .await?;
        if !seg_accs.contains(&a.id) {
            seg_accs.push(a.id.clone());
        }
        sqlx::query("update abm_li_segments set people = people + $2, account_ids = $3::jsonb, status = 'ready' where id = $1")
            .bind(seg_id.unwrap_or_default())
            .bind(people.len() as i32)
            .bind(json!(seg_accs).to_string())
            .execute(&self.db)
            .await?;
        Ok(json!({ "added": people.len(), "segment": urn, "scope": scope }))
    }
}
