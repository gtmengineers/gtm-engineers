//! LinkedIn campaigns: one per tier, created on LinkedIn as DRAFT, launched only by someone who can approve ABM
//! (Node `linkedin/campaigns.ts`). Spend is on the customer's own ad account.

use super::Li;
use super::util::{
    DAY, Fail, R, cut, id_of, iso, iso_sql, js_num, js_str, new_id, now_iso, now_ms, num, num_str,
    parse_ms, rli, s_or, sha_hex, truthy,
};
use gtm_db::effects::Key;
use serde_json::{Map, Value, json};
use sqlx::Row;

/// LinkedIn's own limit on companies picked by name in one campaign: "The exceptions are employers, employersPast,
/// employersAll, geos, and profileGeos which are capped to 200" (Marketing API, Ad Targeting).
pub const MAX_COMPANIES: usize = 200;
/// The refusal for more than that, with how many are over.
pub fn too_many(n: usize) -> Fail {
    Fail::abm(
        422,
        format!(
            "LinkedIn takes up to {MAX_COMPANIES} companies in one campaign and this has {n} · take out {}, or put them in a second campaign",
            n.saturating_sub(MAX_COMPANIES)
        ),
    )
}
pub const MIN_AUDIENCE: i64 = 300;
pub const MIN_DAILY: f64 = 10.0;
pub const SENIORITIES: &[(&str, &str)] = &[
    ("urn:li:seniority:1", "Unpaid"),
    ("urn:li:seniority:2", "Training"),
    ("urn:li:seniority:3", "Entry"),
    ("urn:li:seniority:4", "Senior"),
    ("urn:li:seniority:5", "Manager"),
    ("urn:li:seniority:6", "Director"),
    ("urn:li:seniority:7", "VP"),
    ("urn:li:seniority:8", "CXO"),
    ("urn:li:seniority:9", "Partner"),
    ("urn:li:seniority:10", "Owner"),
];
const ON_LINKEDIN: &[&str] = &["pushed", "active", "paused"];

/// One row of abm_li_campaigns.
#[derive(Debug, Clone, Default)]
pub struct Campaign {
    pub id: String,
    pub tier: i64,
    pub name: String,
    pub status: String,
    pub account_ids: Vec<String>,
    pub titles: Vec<Value>,
    pub seniorities: Vec<String>,
    pub locations: Vec<Value>,
    pub objective: String,
    pub daily_budget: f64,
    pub total_budget: f64,
    pub start_at: Option<String>,
    pub end_at: Option<String>,
    pub landing_url: String,
    pub creative: Value,
    pub not_political: bool,
    pub audience_total: Option<i64>,
    pub audience_targeting: Option<String>,
    pub audience_checked_at: Option<String>,
    pub li_group_urn: Option<String>,
    pub li_campaign_urn: Option<String>,
    pub li_post_urn: Option<String>,
    pub li_creative_urn: Option<String>,
    pub tla_state: Option<String>,
    pub error: Option<String>,
    pub approved_by: Option<String>,
    pub launched_at: Option<String>,
    pub spend: f64,
    pub impressions: i64,
    pub clicks: i64,
    pub last_sync_at: Option<String>,
    pub kind: String,
    pub cluster_key: Option<String>,
}

pub fn campaign_cols() -> String {
    format!(
        "id, tier::int8 as tier, name, status, account_ids, titles, seniorities, locations, objective, daily_budget::float8 as daily_budget,
         total_budget::float8 as total_budget, {} as start_at, {} as end_at, landing_url, creative, not_political, audience_total::int8 as audience_total,
         audience_targeting, {} as audience_checked_at, li_group_urn, li_campaign_urn, li_post_urn, li_creative_urn, tla_state, error, approved_by,
         {} as launched_at, spend::float8 as spend, impressions::int8 as impressions, clicks::int8 as clicks, {} as last_sync_at, kind, cluster_key",
        iso_sql("start_at"),
        iso_sql("end_at"),
        iso_sql("audience_checked_at"),
        iso_sql("launched_at"),
        iso_sql("last_sync_at"),
    )
}
fn strs(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| a.iter().map(js_str).collect())
        .unwrap_or_default()
}
pub fn campaign_of(r: &sqlx::postgres::PgRow) -> Campaign {
    let arr = |k: &str| -> Vec<Value> {
        r.get::<Option<Value>, _>(k)
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
    };
    Campaign {
        id: r.get("id"),
        tier: r.get("tier"),
        name: r.get("name"),
        status: r.get("status"),
        account_ids: strs(&r.get::<Value, _>("account_ids")),
        titles: arr("titles"),
        seniorities: strs(&r.get::<Value, _>("seniorities")),
        locations: arr("locations"),
        objective: r.get("objective"),
        daily_budget: r.get("daily_budget"),
        total_budget: r.get("total_budget"),
        start_at: r.get("start_at"),
        end_at: r.get("end_at"),
        landing_url: r.get("landing_url"),
        creative: r.get("creative"),
        not_political: r.get("not_political"),
        audience_total: r.get("audience_total"),
        audience_targeting: r.get("audience_targeting"),
        audience_checked_at: r.get("audience_checked_at"),
        li_group_urn: r.get("li_group_urn"),
        li_campaign_urn: r.get("li_campaign_urn"),
        li_post_urn: r.get("li_post_urn"),
        li_creative_urn: r.get("li_creative_urn"),
        tla_state: r.get("tla_state"),
        error: r.get("error"),
        approved_by: r.get("approved_by"),
        launched_at: r.get("launched_at"),
        spend: r.get("spend"),
        impressions: r.get("impressions"),
        clicks: r.get("clicks"),
        last_sync_at: r.get("last_sync_at"),
        kind: r.get("kind"),
        cluster_key: r.get("cluster_key"),
    }
}

/// An account with its LinkedIn organization (only these can go in the employers facet).
#[derive(Debug, Clone)]
pub struct Org {
    pub json: Value,
    pub urn: Option<String>,
    pub status: Option<String>,
}

/// targetingCriteria: (their companies) AND (titles OR seniorities) AND (locations). No language filter: LinkedIn's one
/// is the language of a person's own LinkedIn screen, so "English" silently left out everyone else in the companies picked.
pub fn targeting_of(
    titles: &[Value],
    seniorities: &[String],
    locations: &[Value],
    orgs: &[String],
) -> Value {
    let mut and: Vec<Value> = vec![json!({ "urn:li:adTargetingFacet:employers": orgs })];
    let mut people = Map::new();
    if !titles.is_empty() {
        people.insert(
            "urn:li:adTargetingFacet:titles".into(),
            Value::Array(titles.iter().map(|t| t["urn"].clone()).collect()),
        );
    }
    if !seniorities.is_empty() {
        people.insert(
            "urn:li:adTargetingFacet:seniorities".into(),
            json!(seniorities),
        );
    }
    if !people.is_empty() {
        and.push(Value::Object(people));
    }
    if !locations.is_empty() {
        and.push(json!({ "urn:li:adTargetingFacet:locations": locations.iter().map(|l| l["urn"].clone()).collect::<Vec<_>>() }));
    }
    json!({ "include": { "and": and.into_iter().map(|or| json!({ "or": or })).collect::<Vec<_>>() } })
}
pub fn hash_of(t: &Value) -> String {
    sha_hex(&t.to_string())[..16].to_owned()
}

/// UTM tags on the landing page (only those not there yet).
pub fn landing_with_utm(url: &str, id: &str, tier: i64, kind: &str) -> String {
    let Ok(mut u) = url::Url::parse(url) else {
        return url.to_owned();
    };
    let camp = match kind {
        "one" => "abm-1to1".to_owned(),
        "cluster" => format!("abm-cluster-tier-{tier}"),
        _ => format!("abm-tier-{tier}"),
    };
    let have: Vec<String> = u.query_pairs().map(|(k, _)| k.into_owned()).collect();
    for (k, v) in [
        ("utm_source", "linkedin"),
        ("utm_medium", "paid_social"),
        ("utm_campaign", camp.as_str()),
        ("utm_content", id),
    ] {
        if !have.iter().any(|h| h == k) {
            u.query_pairs_mut().append_pair(k, v);
        }
    }
    u.to_string()
}

/// JS `decodeURIComponent`; None when malformed.
pub fn decode_uri_component(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = s.get(i + 1..i + 3)?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// A Thought Leader post from what the person pasted: a share or ugcPost URN. Err when the text can't be decoded.
pub fn post_urn_from(text: &str) -> R<Option<String>> {
    let t = decode_uri_component(text).ok_or_else(|| Fail::Other("URI malformed".into()))?;
    static RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"urn:li:(share|ugcPost):(\d{6,})").expect("re")
    });
    Ok(RE
        .captures(&t)
        .map(|c| format!("urn:li:{}:{}", &c[1], &c[2])))
}

/// `1,234` (JS `toLocaleString("en-US")` for whole numbers).
pub fn thousands(n: i64) -> String {
    let s = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// JS `new Date(v)` for what a screen sends; None when invalid.
pub fn js_date(v: &Value) -> Option<i64> {
    match v {
        Value::Null => Some(0),
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Number(n) => n.as_f64().filter(|f| f.is_finite()).map(|f| f as i64),
        Value::String(s) => parse_ms(s),
        _ => None,
    }
}

impl Li {
    pub async fn load_campaign(&self, company: &str, id: &str) -> R<Campaign> {
        let r = sqlx::query(&format!(
            "select {} from abm_li_campaigns where company_id = $1 and id = $2",
            campaign_cols()
        ))
        .bind(company)
        .bind(cut(id, 40))
        .fetch_optional(&self.db)
        .await?;
        r.as_ref()
            .map(campaign_of)
            .ok_or_else(|| Fail::abm(404, "Not found"))
    }

    pub async fn orgs_of(&self, company: &str, ids: &[String]) -> R<Vec<Org>> {
        if ids.is_empty() {
            return Ok(vec![]);
        }
        let rows = sqlx::query(
            "select json_build_object('id', id, 'name', name, 'domain', domain, 'tier', tier, 'li_org_urn', li_org_urn, 'li_status', li_status) as j,
                    li_org_urn, li_status
               from abm_accounts where company_id = $1 and id = any($2) and excluded is distinct from 'removed'",
        )
        .bind(company)
        .bind(ids)
        .fetch_all(&self.db)
        .await?;
        Ok(rows
            .iter()
            .map(|r| Org {
                json: r.get("j"),
                urn: r.get("li_org_urn"),
                status: r.get("li_status"),
            })
            .collect())
    }

    pub async fn list_campaigns(&self, company: &str) -> R<Vec<Value>> {
        let rows = sqlx::query(&format!(
            "select {} from abm_li_campaigns where company_id = $1 and status <> 'deleted' order by tier, created_at",
            campaign_cols()
        ))
        .bind(company)
        .fetch_all(&self.db)
        .await?;
        Ok(rows
            .iter()
            .map(|r| {
                let c = campaign_of(r);
                json!({
                    "id": c.id, "name": c.name, "tier": c.tier, "kind": c.kind, "clusterKey": c.cluster_key, "accountIds": c.account_ids,
                    "status": c.status, "companies": c.account_ids.len(), "audience": c.audience_total, "daily": num(c.daily_budget),
                    "total": num(c.total_budget), "creative": c.creative.get("kind").cloned().unwrap_or(Value::Null), "tlaState": c.tla_state,
                    "spend": num(c.spend), "impressions": c.impressions, "clicks": c.clicks, "launchedAt": c.launched_at, "error": c.error,
                })
            })
            .collect())
    }

    /// Everything the campaign page shows: setup, the checks, results per company.
    pub async fn view_campaign(&self, company: &str, id: &str) -> R<Value> {
        let c = self.load_campaign(company, id).await?;
        let accounts = self.orgs_of(company, &c.account_ids).await?;
        let results: Vec<Value> = sqlx::query_scalar(&format!(
            "select json_build_object('org_urn', r.org_urn, 'account_id', r.account_id, 'impressions', r.impressions, 'clicks', r.clicks,
                    'landing_clicks', r.landing_clicks, 'engagements', r.engagements, 'cost', r.cost::float8, 'synced_at', {},
                    'name', a.name, 'domain', a.domain, 'entity_id', a.entity_id)
               from abm_li_results r left join abm_accounts a on a.id = r.account_id
              where r.company_id = $1 and r.campaign_id = $2 order by r.clicks desc, r.impressions desc",
            iso_sql("r.synced_at")
        ))
        .bind(company)
        .bind(&c.id)
        .fetch_all(&self.db)
        .await?;
        let checks = self.checks_of(company, &c, Some(&accounts)).await?;
        // A tier bigger than LinkedIn's limit: how many of its companies aren't in this campaign, said on its page.
        let left_out: i64 = if c.account_ids.len() >= MAX_COMPANIES {
            sqlx::query_scalar("select count(*)::int8 from abm_accounts where company_id = $1 and tier = $2 and excluded is null and (li_status is null or li_status <> 'not_found') and not (id = any($3))")
                .bind(company)
                .bind(c.tier as i32)
                .bind(&c.account_ids)
                .fetch_one(&self.db)
                .await?
        } else {
            0
        };
        Ok(json!({
            "leftOut": left_out,
            "campaign": shape(&c),
            "accounts": accounts.iter().map(|a| a.json.clone()).collect::<Vec<_>>(),
            "checks": checks,
            "results": results,
            "targeted": accounts.len(),
        }))
    }

    async fn checks_of(
        &self,
        company: &str,
        c: &Campaign,
        accounts: Option<&[Org]>,
    ) -> R<Vec<Value>> {
        let owned;
        let accs = match accounts {
            Some(a) => a,
            None => {
                owned = self.orgs_of(company, &c.account_ids).await?;
                &owned[..]
            }
        };
        let with_org = accs
            .iter()
            .filter(|a| {
                a.urn.as_deref().is_some_and(|u| !u.is_empty())
                    && a.status.as_deref() != Some("not_found")
            })
            .count();
        let li = self.row(company).await?;
        let orgs: Vec<String> = accs
            .iter()
            .filter_map(|a| a.urn.clone())
            .filter(|u| !u.is_empty())
            .collect();
        let t = targeting_of(&c.titles, &c.seniorities, &c.locations, &orgs);
        let fresh = c.audience_targeting.as_deref() == Some(hash_of(&t).as_str());
        let cr = &c.creative;
        let kind = cr["kind"].as_str().unwrap_or("");
        let (daily, total) = (c.daily_budget, c.total_budget);
        let li_text = match li.as_ref() {
            None => "LinkedIn Ads not connected".to_owned(),
            Some(l) if l.status == "off" => "LinkedIn Ads not connected".into(),
            Some(l) if l.status == "reconnect" => "LinkedIn needs reconnecting".into(),
            Some(l) if l.ad_account_id.is_some() => {
                format!(
                    "Ad account · {}",
                    l.ad_account_name.as_deref().unwrap_or("null")
                )
            }
            _ => "No ad account picked".into(),
        };
        let aud_text = match c.audience_total {
            _ if !fresh => "Audience not checked".to_owned(),
            None => "Audience not checked".into(),
            Some(n) if n >= MIN_AUDIENCE => format!("Audience {}", thousands(n)),
            _ => "On hold: audience under 300".into(),
        };
        let creative_ok = match kind {
            "image" => truthy(&cr["imageUrn"]) && truthy(&cr["text"]),
            "tla" => truthy(&cr["postUrn"]),
            _ => false,
        };
        let creative_text = match kind {
            "image" if truthy(&cr["imageUrn"]) => format!("Image · {}", s_or(&cr["fileName"], "")),
            "image" => "Image not uploaded".into(),
            "tla" => format!(
                "Thought Leader Ad · {}",
                if truthy(&cr["author"]) {
                    js_str(&cr["author"])
                } else {
                    "member's post".into()
                }
            ),
            _ => "No creative".into(),
        };
        let check = |key: &str, ok: bool, text: String, need: String| json!({ "key": key, "ok": ok, "text": text, "need": need });
        Ok(vec![
            check(
                "linkedin",
                li.as_ref()
                    .is_some_and(|l| l.status == "active" && l.ad_account_id.is_some()),
                li_text,
                "Settings › LinkedIn Ads".into(),
            ),
            check(
                "companies",
                with_org > 0 && c.account_ids.len() <= MAX_COMPANIES,
                format!(
                    "{with_org} of {} companies found on LinkedIn",
                    c.account_ids.len()
                ),
                format!("1 to {MAX_COMPANIES}"),
            ),
            check(
                "people",
                c.titles.len() + c.seniorities.len() > 0,
                format!(
                    "{} job titles · {} seniority levels",
                    c.titles.len(),
                    c.seniorities.len()
                ),
                "At least one title or seniority".into(),
            ),
            check(
                "locations",
                !c.locations.is_empty(),
                if c.locations.is_empty() {
                    "No location".into()
                } else {
                    c.locations
                        .iter()
                        .map(|l| s_or(&l["name"], ""))
                        .collect::<Vec<_>>()
                        .join(", ")
                },
                "Pick at least one".into(),
            ),
            check(
                "audience",
                fresh && c.audience_total.unwrap_or(0) >= MIN_AUDIENCE,
                aud_text,
                format!("LinkedIn needs {MIN_AUDIENCE}+ members"),
            ),
            check("creative", creative_ok, creative_text, "Pick one".into()),
            check(
                "landing",
                kind == "tla" || c.landing_url.starts_with("https://"),
                if c.landing_url.is_empty() {
                    "No landing page".into()
                } else {
                    c.landing_url.clone()
                },
                "An https:// page".into(),
            ),
            check(
                "budget",
                daily >= MIN_DAILY && total >= daily,
                format!("${} a day · ${} total", num_str(daily), num_str(total)),
                format!(
                    "At least ${} a day, total at least one day",
                    num_str(MIN_DAILY)
                ),
            ),
            check(
                "political",
                c.not_political,
                if c.not_political {
                    "Not political advertising".into()
                } else {
                    "Political confirmation unticked".into()
                },
                "Tick LinkedIn's confirmation".into(),
            ),
        ])
    }

    /// POST { tier, name, accountIds? }: a campaign with chosen accounts, else the tier's companies.
    pub async fn create_campaign(&self, company: &str, by: &str, input: &Value) -> R<Value> {
        let t = js_num(&input["tier"]);
        let tier: i64 = if [1.0, 2.0, 3.0].contains(&t) {
            t as i64
        } else {
            1
        };
        let chosen = input["accountIds"].as_array().filter(|a| !a.is_empty());
        let ids: Vec<String> = if let Some(a) = chosen {
            let mut uniq: Vec<String> = vec![];
            for x in a {
                let s = js_str(x);
                if !uniq.contains(&s) {
                    uniq.push(s);
                }
            }
            sqlx::query_scalar("select id from abm_accounts where company_id = $1 and id = any($2) and excluded is null")
                .bind(company)
                .bind(&uniq)
                .fetch_all(&self.db)
                .await?
        } else {
            sqlx::query_scalar("select id from abm_accounts where company_id = $1 and tier = $2 and excluded is null and (li_status is null or li_status <> 'not_found') order by score desc limit $3")
                .bind(company)
                .bind(tier as i32)
                .bind(MAX_COMPANIES as i64)
                .fetch_all(&self.db)
                .await?
        };
        if ids.len() > MAX_COMPANIES {
            return Err(too_many(ids.len()));
        }
        let id = new_id("lc");
        let name = cut(s_or(&input["name"], "").trim(), 120);
        let name = if name.is_empty() {
            format!("Tier {tier} · LinkedIn")
        } else {
            name
        };
        sqlx::query("insert into abm_li_campaigns (id, company_id, tier, name, account_ids, start_at, created_by) values ($1,$2,$3,$4,$5::jsonb,$6::timestamptz,$7)")
            .bind(&id)
            .bind(company)
            .bind(tier as i32)
            .bind(&name)
            .bind(json!(ids).to_string())
            .bind(iso(now_ms() + DAY))
            .bind(by)
            .execute(&self.db)
            .await?;
        self.view_campaign(company, &id).await
    }

    /// A 1:1 or 1:few cluster campaign, prefilled (per_account.rs). Returns its id.
    #[allow(clippy::too_many_arguments)]
    pub async fn create_for(
        &self,
        company: &str,
        by: &str,
        kind: &str,
        cluster_key: &str,
        tier: i64,
        name: &str,
        account_ids: &[String],
        titles: &[Value],
        seniorities: &[String],
        locations: &[Value],
        creative: &Value,
        landing: &str,
        daily: f64,
        total: f64,
    ) -> R<String> {
        if account_ids.len() > MAX_COMPANIES {
            return Err(too_many(account_ids.len()));
        }
        let id = new_id("lc");
        let objective = if creative["kind"] == "tla" {
            "ENGAGEMENT"
        } else {
            "WEBSITE_VISIT"
        };
        sqlx::query(
            "insert into abm_li_campaigns (id, company_id, tier, name, kind, cluster_key, account_ids, titles, seniorities, locations, creative, objective, landing_url, daily_budget, total_budget, start_at, created_by)
             values ($1,$2,$3,$4,$5,$6,$7::jsonb,$8::jsonb,$9::jsonb,$10::jsonb,$11::jsonb,$12,$13,$14,$15,$16::timestamptz,$17)",
        )
        .bind(&id)
        .bind(company)
        .bind(tier as i32)
        .bind(cut(name, 120))
        .bind(kind)
        .bind(cluster_key)
        .bind(json!(account_ids).to_string())
        .bind(json!(titles).to_string())
        .bind(json!(seniorities).to_string())
        .bind(json!(locations).to_string())
        .bind(creative.to_string())
        .bind(objective)
        .bind(landing)
        .bind(daily.max(MIN_DAILY))
        .bind(total.max(daily))
        .bind(iso(now_ms() + DAY))
        .bind(by)
        .execute(&self.db)
        .await?;
        Ok(id)
    }

    /// Save what the wizard sent. A campaign already on LinkedIn has to be pushed again after edits.
    pub async fn save_campaign(&self, company: &str, id: &str, p: &Value) -> R<Value> {
        let c = self.load_campaign(company, id).await?;
        let keys: Vec<&String> = p
            .as_object()
            .map(|o| o.keys().collect())
            .unwrap_or_default();
        if ["active", "paused"].contains(&c.status.as_str())
            && keys.iter().any(|k| k.as_str() != "name")
        {
            return Err(Fail::abm(
                409,
                "It's live · change the budget, or pause it and make a new campaign",
            ));
        }
        let has = |k: &str| p.get(k).is_some();
        // (column, value as text or null, SQL cast)
        let mut set: Vec<(&str, Option<String>, &str)> = vec![];
        let mut daily_set: Option<f64> = None;
        let mut total_set: Option<f64> = None;
        let mut landing_set: Option<String> = None;
        if let Some(n) = p["name"].as_str() {
            let n = cut(n.trim(), 120);
            set.push((
                "name",
                Some(if n.is_empty() { c.name.clone() } else { n }),
                "",
            ));
        }
        if let Some(a) = p["accountIds"].as_array() {
            let mut ids: Vec<String> = vec![];
            for x in a {
                let s = js_str(x);
                if !ids.contains(&s) {
                    ids.push(s);
                }
            }
            if ids.len() > MAX_COMPANIES {
                return Err(too_many(ids.len()));
            }
            let ok: Vec<String> = sqlx::query_scalar("select id from abm_accounts where company_id = $1 and id = any($2) and excluded is null")
                .bind(company)
                .bind(&ids)
                .fetch_all(&self.db)
                .await?;
            let keep: Vec<String> = ids.into_iter().filter(|x| ok.contains(x)).collect();
            set.push(("account_ids", Some(json!(keep).to_string()), "::jsonb"));
        }
        let clean = |v: &Value, prefix: &str, max: usize| -> Vec<Value> {
            v.as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|x| json!({ "urn": s_or(&x["urn"], ""), "name": cut(&s_or(&x["name"], ""), 120) }))
                .filter(|x| {
                    x["urn"].as_str().and_then(|u| u.strip_prefix(prefix)).is_some_and(|d| {
                        !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())
                    })
                })
                .take(max)
                .collect()
        };
        if has("titles") {
            set.push((
                "titles",
                Some(json!(clean(&p["titles"], "urn:li:title:", 100)).to_string()),
                "::jsonb",
            ));
        }
        if has("locations") {
            set.push((
                "locations",
                Some(json!(clean(&p["locations"], "urn:li:geo:", 50)).to_string()),
                "::jsonb",
            ));
        }
        if let Some(a) = p["seniorities"].as_array() {
            let mut v: Vec<String> = vec![];
            for x in a {
                let s = js_str(x);
                if !v.contains(&s) && SENIORITIES.iter().any(|(u, _)| *u == s) {
                    v.push(s);
                }
            }
            set.push(("seniorities", Some(json!(v).to_string()), "::jsonb"));
        }
        if has("daily") {
            let n = js_num(&p["daily"]);
            if !(n >= MIN_DAILY) {
                return Err(Fail::abm(
                    422,
                    format!(
                        "At least ${} a day · LinkedIn's minimum",
                        num_str(MIN_DAILY)
                    ),
                ));
            }
            let v = (n * 100.0).round() / 100.0;
            daily_set = Some(v);
            set.push(("daily_budget", Some(num_str(v)), "::numeric"));
        }
        if has("total") {
            let n = js_num(&p["total"]);
            if !(n > 0.0) {
                return Err(Fail::abm(422, "Set a total cap"));
            }
            let v = (n * 100.0).round() / 100.0;
            total_set = Some(v);
            set.push(("total_budget", Some(num_str(v)), "::numeric"));
        }
        if has("startAt") {
            let Some(t) = js_date(&p["startAt"]) else {
                return Err(Fail::abm(400, "Pick a start date"));
            };
            set.push(("start_at", Some(iso(t)), "::timestamptz"));
        }
        if has("endAt") {
            let t = if truthy(&p["endAt"]) {
                Some(js_date(&p["endAt"]).ok_or_else(|| Fail::abm(400, "Pick an end date"))?)
            } else {
                None
            };
            set.push(("end_at", t.map(iso), "::timestamptz"));
        }
        if let Some(u) = p["landingUrl"].as_str() {
            let u = u.trim();
            static RE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
                regex::Regex::new(r"^https://[^\s]+\.[^\s]+").expect("re")
            });
            if !u.is_empty() && !RE.is_match(u) {
                return Err(Fail::abm(400, "Use an https:// page on your site"));
            }
            let v = cut(u, 500);
            landing_set = Some(v.clone());
            set.push(("landing_url", Some(v), ""));
        }
        if let Some(b) = p["notPolitical"].as_bool() {
            set.push(("not_political", Some(b.to_string()), "::boolean"));
        }
        if p["creative"].is_object() {
            let pc = &p["creative"];
            match pc["kind"].as_str() {
                Some("tla") => {
                    let raw = if !pc["post"].is_null() {
                        js_str(&pc["post"])
                    } else if !pc["postUrn"].is_null() {
                        js_str(&pc["postUrn"])
                    } else {
                        String::new()
                    };
                    let Some(post) = post_urn_from(&raw)? else {
                        return Err(Fail::abm(
                            422,
                            "Paste the post's link from “Embed this post” on LinkedIn",
                        ));
                    };
                    let author = cut(s_or(&pc["author"], "").trim(), 80);
                    set.push((
                        "creative",
                        Some(
                            json!({ "kind": "tla", "postUrn": post, "author": author }).to_string(),
                        ),
                        "::jsonb",
                    ));
                    set.push(("objective", Some("ENGAGEMENT".into()), ""));
                    set.push(("tla_state", None, ""));
                }
                Some("image") => {
                    let cur = if c.creative["kind"] == "image" {
                        c.creative.clone()
                    } else {
                        json!({})
                    };
                    let pick = |k: &str| {
                        if !pc[k].is_null() {
                            js_str(&pc[k])
                        } else if !cur[k].is_null() {
                            js_str(&cur[k])
                        } else {
                            String::new()
                        }
                    };
                    let mut o = cur.as_object().cloned().unwrap_or_default();
                    o.insert("kind".into(), json!("image"));
                    o.insert("headline".into(), json!(cut(&pick("headline"), 200)));
                    o.insert("text".into(), json!(cut(&pick("text"), 600)));
                    o.insert(
                        "fromCreative".into(),
                        if !pc["fromCreative"].is_null() {
                            pc["fromCreative"].clone()
                        } else if !cur["fromCreative"].is_null() {
                            cur["fromCreative"].clone()
                        } else {
                            Value::Null
                        },
                    );
                    set.push(("creative", Some(Value::Object(o).to_string()), "::jsonb"));
                    set.push(("objective", Some("WEBSITE_VISIT".into()), ""));
                    set.push(("tla_state", None, ""));
                }
                _ => {}
            }
        }
        if set.is_empty() {
            return self.view_campaign(company, id).await;
        }
        if total_set.unwrap_or(c.total_budget) < daily_set.unwrap_or(c.daily_budget) {
            return Err(Fail::abm(422, "The total cap must cover at least one day"));
        }
        let mut back = if c.status == "pushed" || c.status == "on_hold" {
            ", status = 'draft'".to_owned()
        } else {
            String::new()
        };
        if landing_set.as_ref().is_some_and(|l| *l != c.landing_url)
            && c.creative["kind"] != "tla"
            && (c.li_post_urn.is_some() || c.li_creative_urn.is_some())
        {
            back.push_str(", li_post_urn = null, li_creative_urn = null");
        }
        let cols = set
            .iter()
            .enumerate()
            .map(|(i, (k, _, cast))| format!("{k} = ${}{cast}", i + 3))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!(
            "update abm_li_campaigns set {cols}{back}, updated_at = now() where company_id = $1 and id = $2"
        );
        let mut q = sqlx::query(&sql).bind(company).bind(&c.id);
        for (_, v, _) in &set {
            q = q.bind(v.clone());
        }
        q.execute(&self.db).await?;
        self.view_campaign(company, id).await
    }

    /// The audience count for the current targeting. Under 300 → "On hold" with the fixes we can offer.
    pub async fn check_audience(&self, company: &str, id: &str) -> R<Value> {
        let c = self.load_campaign(company, id).await?;
        let accs = self.orgs_of(company, &c.account_ids).await?;
        let orgs: Vec<String> = accs
            .iter()
            .filter_map(|a| a.urn.clone())
            .filter(|u| !u.is_empty())
            .collect();
        if orgs.is_empty() {
            return Err(Fail::abm(
                422,
                "None of these companies are found on LinkedIn yet",
            ));
        }
        if orgs.len() > MAX_COMPANIES {
            return Err(too_many(orgs.len()));
        }
        let t = targeting_of(&c.titles, &c.seniorities, &c.locations, &orgs);
        let r = self
            .get(
                company,
                "/audienceCounts",
                &format!("q=targetingCriteriaV2&targetingCriteria={}", rli(&t)),
            )
            .await?;
        let total = js_num(&r.body["elements"][0]["total"]);
        let total = if total.is_nan() { 0.0 } else { total };
        let on_hold = total < MIN_AUDIENCE as f64;
        sqlx::query("update abm_li_campaigns set audience_total = $3, audience_targeting = $4, audience_checked_at = $5::timestamptz, status = case when status in ('draft','on_hold') then $6 else status end, updated_at = now() where company_id = $1 and id = $2")
            .bind(company)
            .bind(&c.id)
            .bind(total as i32)
            .bind(hash_of(&t))
            .bind(now_iso())
            .bind(if on_hold { "on_hold" } else { "draft" })
            .execute(&self.db)
            .await?;
        let mut fixes: Vec<Value> = vec![];
        if on_hold {
            let next: Vec<String> = if c.tier < 3 {
                sqlx::query_scalar("select id from abm_accounts where company_id = $1 and tier = $2 and excluded is null and li_org_urn is not null and li_status <> 'not_found' and not (id = any($3)) order by score desc limit $4")
                    .bind(company)
                    .bind((c.tier + 1) as i32)
                    .bind(&c.account_ids)
                    .bind((MAX_COMPANIES as i64) - c.account_ids.len() as i64)
                    .fetch_all(&self.db)
                    .await?
            } else {
                vec![]
            };
            if !next.is_empty() {
                let mut all = c.account_ids.clone();
                all.extend(next.iter().cloned());
                fixes.push(json!({ "kind": "add_tier", "label": format!("Add {} tier {} companies", next.len(), c.tier + 1), "patch": { "accountIds": all } }));
            }
            let wider: Vec<&str> = [
                "urn:li:seniority:5",
                "urn:li:seniority:6",
                "urn:li:seniority:4",
            ]
            .into_iter()
            .filter(|u| !c.seniorities.iter().any(|s| s == u))
            .collect();
            if !wider.is_empty() && (!c.seniorities.is_empty() || !c.titles.is_empty()) {
                let names = wider
                    .iter()
                    .map(|u| SENIORITIES.iter().find(|(x, _)| x == u).map_or("", |s| s.1))
                    .collect::<Vec<_>>()
                    .join(", ");
                let mut all = c.seniorities.clone();
                all.extend(wider.iter().map(|s| (*s).to_owned()));
                fixes.push(json!({ "kind": "seniority", "label": format!("Add {names} seniority"), "patch": { "seniorities": all } }));
            }
            fixes.push(json!({ "kind": "titles", "label": "Add more job titles", "patch": {} }));
        }
        Ok(
            json!({ "total": num(total), "onHold": on_hold, "fixes": fixes, "view": self.view_campaign(company, id).await? }),
        )
    }

    /// Upload the ad's image to LinkedIn now (its owner is their Company Page).
    pub async fn upload_image(
        &self,
        company: &str,
        id: &str,
        bytes: &[u8],
        mime: &str,
        file_name: &str,
    ) -> R<Value> {
        let c = self.load_campaign(company, id).await?;
        if ON_LINKEDIN.contains(&c.status.as_str()) && c.status != "pushed" {
            return Err(Fail::abm(
                409,
                "It's live · make a new campaign for a new image",
            ));
        }
        static RE: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(r"^image/(png|jpe?g|gif)$").expect("re"));
        if !RE.is_match(mime) {
            return Err(Fail::abm(400, "Use a PNG, JPG or GIF"));
        }
        if bytes.len() > 5 * 1024 * 1024 {
            return Err(Fail::abm(400, "Keep the image under 5 MB"));
        }
        let li = self.row(company).await?;
        let Some(org) = li.as_ref().and_then(|l| l.org_urn.clone()) else {
            return Err(Fail::abm(
                409,
                "Your ad account isn't linked to a Company Page on LinkedIn",
            ));
        };
        let init = self
            .call(
                company,
                "POST",
                "/images",
                Some("action=initializeUpload"),
                Some(&json!({ "initializeUploadRequest": { "owner": org } })),
                None,
            )
            .await?;
        let (up, image) = (
            &init.body["value"]["uploadUrl"],
            &init.body["value"]["image"],
        );
        if !truthy(up) || !truthy(image) {
            return Err(Fail::li(502, "LinkedIn didn't take the image"));
        }
        let token = self.access_token(company).await?;
        let put = self
            .http
            .put(js_str(up))
            .header("authorization", format!("Bearer {token}"))
            .header("content-type", mime)
            .body(bytes.to_vec())
            .send()
            .await
            .map_err(|e| Fail::Other(format!("image upload: {}", e.without_url())))?;
        if !put.status().is_success() {
            return Err(Fail::li(
                put.status().as_u16(),
                "LinkedIn didn't take the image",
            ));
        }
        let mut cr = if c.creative["kind"] == "image" {
            c.creative.as_object().cloned().unwrap_or_default()
        } else {
            Map::new()
        };
        cr.insert("kind".into(), json!("image"));
        cr.insert("imageUrn".into(), image.clone());
        cr.insert("fileName".into(), json!(cut(file_name, 120)));
        sqlx::query("update abm_li_campaigns set creative = $3::jsonb, objective = 'WEBSITE_VISIT', status = case when status = 'pushed' then 'draft' else status end, updated_at = now() where company_id = $1 and id = $2")
            .bind(company)
            .bind(&c.id)
            .bind(Value::Object(cr).to_string())
            .execute(&self.db)
            .await?;
        self.view_campaign(company, id).await
    }

    fn campaign_body(
        c: &Campaign,
        acct: &str,
        currency: Option<&str>,
        org: Option<&str>,
        group: &str,
        orgs: &[String],
    ) -> Value {
        let cur = currency.filter(|c| !c.is_empty()).unwrap_or("USD");
        let now = now_ms();
        let start = c
            .start_at
            .as_deref()
            .and_then(parse_ms)
            .unwrap_or(now)
            .max(now);
        let mut run = json!({ "start": start });
        if let Some(e) = c.end_at.as_deref().and_then(parse_ms) {
            run["end"] = json!(e);
        }
        let mut o = Map::new();
        o.insert(
            "account".into(),
            json!(format!("urn:li:sponsoredAccount:{acct}")),
        );
        o.insert("campaignGroup".into(), json!(group));
        o.insert("name".into(), json!(cut(&c.name, 100)));
        o.insert("type".into(), json!("SPONSORED_UPDATES"));
        o.insert("objectiveType".into(), json!(c.objective));
        o.insert("costType".into(), json!("CPM"));
        o.insert(
            "optimizationTargetType".into(),
            json!(if c.objective == "ENGAGEMENT" {
                "MAX_IMPRESSION"
            } else {
                "MAX_CLICK"
            }),
        );
        o.insert(
            "unitCost".into(),
            json!({ "amount": "0", "currencyCode": cur }),
        );
        o.insert("creativeSelection".into(), json!("OPTIMIZED"));
        o.insert(
            "locale".into(),
            json!({ "country": "US", "language": "en" }),
        );
        o.insert("audienceExpansionEnabled".into(), json!(false));
        o.insert("offsiteDeliveryEnabled".into(), json!(false));
        o.insert(
            "politicalIntent".into(),
            json!(if c.not_political {
                "NOT_POLITICAL"
            } else {
                "NOT_DECLARED"
            }),
        );
        o.insert(
            "dailyBudget".into(),
            json!({ "amount": num_str(c.daily_budget), "currencyCode": cur }),
        );
        o.insert(
            "totalBudget".into(),
            json!({ "amount": num_str(c.total_budget), "currencyCode": cur }),
        );
        o.insert("runSchedule".into(), run);
        o.insert(
            "targetingCriteria".into(),
            targeting_of(&c.titles, &c.seniorities, &c.locations, orgs),
        );
        if let Some(org) = org {
            o.insert("associatedEntity".into(), json!(org));
        }
        o.insert("status".into(), json!("DRAFT"));
        Value::Object(o)
    }

    async fn set_error(&self, company: &str, id: &str, msg: &str) -> R<()> {
        sqlx::query("update abm_li_campaigns set error = $3, updated_at = now() where id = $2 and company_id = $1")
            .bind(company)
            .bind(id)
            .bind(msg)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    /// Create (or update) the campaign on LinkedIn as a DRAFT: the tier's campaign group, the campaign, then the ad.
    pub async fn push_campaign(&self, company: &str, id: &str) -> R<Value> {
        let c = self.load_campaign(company, id).await?;
        if ["active", "paused"].contains(&c.status.as_str()) {
            return Err(Fail::abm(409, "It's already live"));
        }
        let fails: Vec<String> = self
            .checks_of(company, &c, None)
            .await?
            .into_iter()
            .filter(|x| x["ok"] == false && x["key"] != "political")
            .map(|x| js_str(&x["text"]))
            .collect();
        if !fails.is_empty() {
            return Err(Fail::abm(422, format!("Fix first: {}", fails.join(" · "))));
        }
        let li = self.row(company).await?.unwrap_or_default();
        let acct = li.ad_account_id.clone().unwrap_or_default();
        let orgs: Vec<String> = self
            .orgs_of(company, &c.account_ids)
            .await?
            .into_iter()
            .filter_map(|a| a.urn)
            .filter(|u| !u.is_empty())
            .collect();
        let run = async {
            let mut group: Option<String> = sqlx::query_scalar("select urn from abm_li_groups where company_id = $1 and ad_account_id = $2 and tier = $3")
                .bind(company)
                .bind(&acct)
                .bind(c.tier as i32)
                .fetch_optional(&self.db)
                .await?;
            if group.is_none() {
                let g = self
                    .make_once(
                        company,
                        "liads.group",
                        &format!("{acct}:tier{}", c.tier),
                        "1",
                        &format!("LinkedIn campaign group for tier {}", c.tier),
                        &format!("/adAccounts/{acct}/adCampaignGroups"),
                        &json!({ "account": format!("urn:li:sponsoredAccount:{acct}"), "name": format!("ABM · Tier {}", c.tier), "runSchedule": { "start": now_ms() }, "status": "DRAFT" }),
                    )
                    .await?;
                let urn = urn_or(g.id.as_deref(), "urn:li:sponsoredCampaignGroup:");
                sqlx::query("insert into abm_li_groups (company_id, ad_account_id, tier, urn) values ($1,$2,$3,$4) on conflict do nothing")
                    .bind(company)
                    .bind(&acct)
                    .bind(c.tier as i32)
                    .bind(&urn)
                    .execute(&self.db)
                    .await?;
                group = Some(urn);
            }
            let group = group.unwrap_or_default();
            let body = Self::campaign_body(
                &c,
                &acct,
                li.currency.as_deref(),
                li.org_urn.as_deref(),
                &group,
                &orgs,
            );
            let campaign_urn = if let Some(u) = c.li_campaign_urn.clone() {
                let mut patch = body.as_object().cloned().unwrap_or_default();
                for k in [
                    "account",
                    "campaignGroup",
                    "type",
                    "objectiveType",
                    "status",
                ] {
                    patch.shift_remove(k);
                }
                self.patch(
                    company,
                    &format!("/adAccounts/{acct}/adCampaigns/{}", id_of(&u)),
                    Value::Object(patch),
                )
                .await?;
                u
            } else {
                let r = self
                    .make_once(
                        company,
                        "liads.campaign",
                        &format!("{acct}:{}", c.id),
                        "1",
                        &format!("LinkedIn campaign “{}”", c.name),
                        &format!("/adAccounts/{acct}/adCampaigns"),
                        &body,
                    )
                    .await?;
                urn_or(r.id.as_deref(), "urn:li:sponsoredCampaign:")
            };
            sqlx::query("update abm_li_campaigns set li_group_urn = $3, li_campaign_urn = $4, error = null, updated_at = now() where id = $2 and company_id = $1")
                .bind(company)
                .bind(&c.id)
                .bind(&group)
                .bind(&campaign_urn)
                .execute(&self.db)
                .await?;
            let c2 = self.load_campaign(company, id).await?;
            self.push_creative(company, &c2, &acct, li.org_urn.as_deref())
                .await?;
            sqlx::query("update abm_li_campaigns set status = 'pushed', updated_at = now() where id = $2 and company_id = $1")
                .bind(company)
                .bind(&c.id)
                .execute(&self.db)
                .await?;
            Ok::<_, Fail>(())
        };
        if let Err(e) = run.await {
            if let Fail::LinkedIn { message, .. } = &e {
                self.set_error(company, &c.id, &format!("LinkedIn: {message}"))
                    .await?;
                return Err(Fail::abm(422, format!("LinkedIn said: {message}")));
            }
            return Err(e);
        }
        self.view_campaign(company, id).await
    }

    async fn push_creative(
        &self,
        company: &str,
        c: &Campaign,
        acct: &str,
        org: Option<&str>,
    ) -> R<()> {
        if c.li_creative_urn.is_some() {
            return Ok(());
        }
        let cr = &c.creative;
        let tla = cr["kind"] == "tla";
        let mut reference: Option<String> = if tla {
            cr["postUrn"].as_str().map(str::to_owned)
        } else {
            c.li_post_urn.clone()
        };
        if cr["kind"] == "image" && reference.is_none() {
            let Some(org) = org else {
                return Err(Fail::abm(
                    409,
                    "Your ad account isn't linked to a Company Page on LinkedIn",
                ));
            };
            let title = if truthy(&cr["headline"]) {
                js_str(&cr["headline"])
            } else {
                c.name.clone()
            };
            let rev = Key::content_revision(&json!([cr, c.landing_url]));
            let post = self
                .make_once(
                    company,
                    "liads.post",
                    &format!("{acct}:{}", c.id),
                    &rev,
                    &format!("LinkedIn ad post for “{}”", c.name),
                    "/posts",
                    &json!({
                        "author": org, "commentary": s_or(&cr["text"], ""), "visibility": "PUBLIC",
                        "distribution": { "feedDistribution": "NONE", "targetEntities": [], "thirdPartyDistributionChannels": [] },
                        "content": { "media": { "title": title, "id": cr["imageUrn"] } },
                        "contentLandingPage": landing_with_utm(&c.landing_url, &c.id, c.tier, &c.kind),
                        "contentCallToActionLabel": "LEARN_MORE", "lifecycleState": "PUBLISHED", "isReshareDisabledByAuthor": true,
                        "adContext": { "dscAdAccount": format!("urn:li:sponsoredAccount:{acct}"), "dscStatus": "ACTIVE" },
                    }),
                )
                .await?;
            reference = post.id.clone();
            sqlx::query(
                "update abm_li_campaigns set li_post_urn = $3 where id = $2 and company_id = $1",
            )
            .bind(company)
            .bind(&c.id)
            .bind(&reference)
            .execute(&self.db)
            .await?;
        }
        let r = self
            .make_once(
                company,
                "liads.creative",
                &format!("{acct}:{}", c.id),
                &Key::content_revision(&json!([c.li_campaign_urn, reference])),
                &format!("LinkedIn ad in “{}”", c.name),
                &format!("/adAccounts/{acct}/creatives"),
                &json!({ "campaign": c.li_campaign_urn, "content": { "reference": reference }, "intendedStatus": "DRAFT", "name": cut(&c.name, 100) }),
            )
            .await;
        match r {
            Ok(r) => {
                let urn = urn_or(r.id.as_deref(), "urn:li:sponsoredCreative:");
                sqlx::query("update abm_li_campaigns set li_creative_urn = $3, tla_state = case when $4 then 'ok' else null end where id = $2 and company_id = $1")
                    .bind(company)
                    .bind(&c.id)
                    .bind(&urn)
                    .bind(tla)
                    .execute(&self.db)
                    .await?;
                Ok(())
            }
            // A member's post LinkedIn won't let us sponsor yet: the member hasn't approved it on LinkedIn.
            Err(Fail::LinkedIn {
                status, message, ..
            }) if tla && [400, 403, 422].contains(&status) => {
                sqlx::query("update abm_li_campaigns set tla_state = 'needs_approval', error = $3 where id = $2 and company_id = $1")
                    .bind(company)
                    .bind(&c.id)
                    .bind(format!("LinkedIn: {message}"))
                    .execute(&self.db)
                    .await?;
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    /// Approve and launch (the route checks approve rights): group, campaign and creative → ACTIVE.
    pub async fn launch(&self, company: &str, id: &str, by: &str) -> R<Value> {
        let c = self.load_campaign(company, id).await?;
        if c.status == "active" {
            let mut v = json!({ "already": true });
            if let (Some(o), Value::Object(w)) =
                (v.as_object_mut(), self.view_campaign(company, id).await?)
            {
                o.extend(w);
            }
            return Ok(v);
        }
        let Some(curn) = c.li_campaign_urn.clone().filter(|_| c.status == "pushed") else {
            return Err(Fail::abm(409, "Create it on LinkedIn first"));
        };
        if c.creative["kind"] == "tla"
            && (c.tla_state.as_deref() == Some("needs_approval") || c.li_creative_urn.is_none())
        {
            return Err(Fail::abm(
                409,
                "Needs LinkedIn approval · the post's author approves sponsoring it on LinkedIn",
            ));
        }
        let fails: Vec<String> = self
            .checks_of(company, &c, None)
            .await?
            .into_iter()
            .filter(|x| x["ok"] == false)
            .map(|x| js_str(&x["text"]))
            .collect();
        if !fails.is_empty() {
            return Err(Fail::abm(422, format!("Fix first: {}", fails.join(" · "))));
        }
        let acct = self
            .row(company)
            .await?
            .and_then(|r| r.ad_account_id)
            .unwrap_or_default();
        let run = async {
            if let Some(g) = &c.li_group_urn {
                self.patch(
                    company,
                    &format!("/adAccounts/{acct}/adCampaignGroups/{}", id_of(g)),
                    json!({ "status": "ACTIVE" }),
                )
                .await?;
            }
            self.patch(
                company,
                &format!("/adAccounts/{acct}/adCampaigns/{}", id_of(&curn)),
                json!({ "status": "ACTIVE", "politicalIntent": "NOT_POLITICAL" }),
            )
            .await?;
            if let Some(cr) = &c.li_creative_urn {
                self.patch(
                    company,
                    &format!(
                        "/adAccounts/{acct}/creatives/{}",
                        super::util::encode_uri_component(cr)
                    ),
                    json!({ "intendedStatus": "ACTIVE" }),
                )
                .await?;
            }
            Ok::<_, Fail>(())
        };
        if let Err(e) = run.await {
            if let Fail::LinkedIn { message, .. } = &e {
                self.set_error(company, &c.id, &format!("LinkedIn: {message}"))
                    .await?;
                return Err(Fail::abm(422, format!("LinkedIn said: {message}")));
            }
            return Err(e);
        }
        let at = now_iso();
        sqlx::query("update abm_li_campaigns set status = 'active', approved_by = $3, approved_at = $4::timestamptz, launched_at = coalesce(launched_at, $4::timestamptz), error = null, updated_at = now() where id = $2 and company_id = $1")
            .bind(company)
            .bind(&c.id)
            .bind(by)
            .bind(&at)
            .execute(&self.db)
            .await?;
        self.view_campaign(company, id).await
    }

    /// Pause or resume a live campaign.
    pub async fn set_paused(&self, company: &str, id: &str, paused: bool) -> R<Value> {
        let c = self.load_campaign(company, id).await?;
        if !["active", "paused"].contains(&c.status.as_str()) {
            return Err(Fail::abm(409, "It isn't live"));
        }
        let Some(acct) = self.row(company).await?.and_then(|r| r.ad_account_id) else {
            return Err(Fail::code(
                409,
                "Connect LinkedIn Ads first",
                "not_connected",
            ));
        };
        self.patch(
            company,
            &format!(
                "/adAccounts/{acct}/adCampaigns/{}",
                id_of(c.li_campaign_urn.as_deref().unwrap_or(""))
            ),
            json!({ "status": if paused { "PAUSED" } else { "ACTIVE" } }),
        )
        .await?;
        sqlx::query("update abm_li_campaigns set status = $3, updated_at = now() where id = $2 and company_id = $1")
            .bind(company)
            .bind(&c.id)
            .bind(if paused { "paused" } else { "active" })
            .execute(&self.db)
            .await?;
        self.view_campaign(company, id).await
    }

    /// Change the daily budget and total cap (on LinkedIn too when it's there).
    pub async fn set_budget(&self, company: &str, id: &str, daily: f64, total: f64) -> R<Value> {
        let c = self.load_campaign(company, id).await?;
        if !(daily >= MIN_DAILY) {
            return Err(Fail::abm(
                422,
                format!(
                    "At least ${} a day · LinkedIn's minimum",
                    num_str(MIN_DAILY)
                ),
            ));
        }
        if !(total >= daily) {
            return Err(Fail::abm(422, "The total cap must cover at least one day"));
        }
        let li = self.row(company).await?;
        if let (Some(u), Some(acct)) = (
            &c.li_campaign_urn,
            li.as_ref().and_then(|l| l.ad_account_id.clone()),
        ) {
            let cur = li
                .as_ref()
                .and_then(|l| l.currency.clone())
                .filter(|c| !c.is_empty())
                .unwrap_or_else(|| "USD".into());
            self.patch(
                company,
                &format!("/adAccounts/{acct}/adCampaigns/{}", id_of(u)),
                json!({ "dailyBudget": { "amount": num_str(daily), "currencyCode": cur }, "totalBudget": { "amount": num_str(total), "currencyCode": cur } }),
            )
            .await?;
        }
        sqlx::query("update abm_li_campaigns set daily_budget = $3::numeric, total_budget = $4::numeric, updated_at = now() where id = $2 and company_id = $1")
            .bind(company)
            .bind(&c.id)
            .bind(num_str(daily))
            .bind(num_str(total))
            .execute(&self.db)
            .await?;
        self.view_campaign(company, id).await
    }

    /// "Check again" for a Thought Leader Ad waiting on the member's approval.
    pub async fn recheck_tla(&self, company: &str, id: &str) -> R<Value> {
        let mut c = self.load_campaign(company, id).await?;
        if c.creative["kind"] != "tla" || c.li_campaign_urn.is_none() {
            return Err(Fail::abm(409, "Nothing to check"));
        }
        let li = self.row(company).await?.unwrap_or_default();
        c.li_creative_urn = None;
        self.push_creative(
            company,
            &c,
            li.ad_account_id.as_deref().unwrap_or("undefined"),
            li.org_urn.as_deref(),
        )
        .await?;
        self.view_campaign(company, id).await
    }

    /// Delete a campaign that never reached LinkedIn.
    pub async fn remove_draft(&self, company: &str, id: &str) -> R<()> {
        let c = self.load_campaign(company, id).await?;
        if c.li_campaign_urn.is_some() {
            return Err(Fail::abm(409, "It's on LinkedIn · pause it instead"));
        }
        sqlx::query("update abm_li_campaigns set status = 'deleted', updated_at = now() where id = $2 and company_id = $1")
            .bind(company)
            .bind(&c.id)
            .execute(&self.db)
            .await?;
        Ok(())
    }
}

/// The id header as a URN: already one, else `prefix` + its numeric id.
pub fn urn_or(id: Option<&str>, prefix: &str) -> String {
    match id {
        Some(i) if i.starts_with("urn:") => i.to_owned(),
        Some(i) => format!("{prefix}{}", id_of(i)),
        None => format!("{prefix}undefined"),
    }
}

pub fn shape(c: &Campaign) -> Value {
    json!({
        "id": c.id, "name": c.name, "tier": c.tier, "kind": c.kind, "clusterKey": c.cluster_key, "status": c.status, "accountIds": c.account_ids,
        "titles": c.titles, "seniorities": c.seniorities, "locations": c.locations, "objective": c.objective,
        "daily": num(c.daily_budget), "total": num(c.total_budget), "startAt": c.start_at, "endAt": c.end_at, "landingUrl": c.landing_url,
        "creative": c.creative, "notPolitical": c.not_political, "audience": c.audience_total, "audienceCheckedAt": c.audience_checked_at,
        "onLinkedIn": c.li_campaign_urn.is_some(), "creativeOnLinkedIn": c.li_creative_urn.is_some(), "tlaState": c.tla_state, "error": c.error,
        "approvedBy": c.approved_by, "launchedAt": c.launched_at, "spend": num(c.spend), "impressions": c.impressions, "clicks": c.clicks,
        "lastSyncAt": c.last_sync_at,
    })
}
